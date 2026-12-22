//! CapCut Desktop 10.0 `VEColorComboBox` / `ColorPropertyPanel` popup (`VECreator.dll_0x9cb8a9a.qml`).
//!
//! Pixel-matched layout (`240 × 385` px, `#262626`, `radius: 6`):
//! 1. `216 × 120` 2D Saturation-Value gradient box (`r=4`) with `14 × 14` white-ringed selector.
//! 2. `22 × 22` Eyedropper button (`pickBtn`, live Win32 screen pixel sampling) + `186 × 22` rainbow
//!    Hue capsule slider with `22 × 22` white-ringed thumb.
//! 3. `Hex` / `RGB` mode dropdown (`50 × 22` + floating menu with cyan checkmark) + Hex/RGB inputs.
//! 4. `1px #373737` divider + `216 × 22` `My colors` palette dropdown.
//! 5. Scrollable 10-column swatch grid (`18 × 18` cells, `+` custom color saver + all 81 official
//!    CapCut 10.0 preset colors + right-edge vertical scrollbar).

use capcut_core::editor::EditorPalette;
use eframe::egui::{
    self, Color32, ColorImage, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Vec2,
};

use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::editor_icons::EditorIconTextures;

/// All 81 official CapCut 10.0 `My colors` swatches (9 rows × 10 cols following the `+` button).
pub(super) const CAPCUT_MY_COLORS_PALETTE: [[u8; 4]; 81] = [
    // Row 0 (after `+`): White, grays, Black, primary accents
    [0xFF, 0xFF, 0xFF, 0xFF],
    [0xB3, 0xB3, 0xB3, 0xFF],
    [0x80, 0x80, 0x80, 0xFF],
    [0x3F, 0x3F, 0x3F, 0xFF],
    [0x00, 0x00, 0x00, 0xFF],
    [0xF4, 0xC7, 0x0F, 0xFF],
    [0xFF, 0x80, 0x00, 0xFF],
    [0xFF, 0x08, 0x55, 0xFF],
    [0xCB, 0x00, 0xFF, 0xFF],
    // Row 1: Blue, Green, Pinks/Magentas
    [0x00, 0x90, 0xFF, 0xFF],
    [0x00, 0xB2, 0x09, 0xFF],
    [0xFF, 0xD6, 0xF3, 0xFF],
    [0xFF, 0x87, 0xCE, 0xFF],
    [0xFF, 0x6E, 0xBD, 0xFF],
    [0xFF, 0x3E, 0xAA, 0xFF],
    [0xDC, 0x0C, 0x89, 0xFF],
    [0xBA, 0x00, 0x7A, 0xFF],
    [0x95, 0x00, 0x66, 0xFF],
    [0xFF, 0xB7, 0xCE, 0xFF],
    // Row 2: Corals, Reds, Peaches
    [0xFF, 0x89, 0xAE, 0xFF],
    [0xFF, 0x6E, 0x80, 0xFF],
    [0xFF, 0x4A, 0x60, 0xFF],
    [0xEC, 0x1D, 0x1D, 0xFF],
    [0xB6, 0x1B, 0x1C, 0xFF],
    [0xA2, 0x00, 0x33, 0xFF],
    [0xFF, 0xB7, 0xA5, 0xFF],
    [0xFF, 0xA8, 0x80, 0xFF],
    [0xFF, 0x8C, 0x55, 0xFF],
    [0xFF, 0x80, 0x2E, 0xFF],
    // Row 3: Oranges, Creams, Golds
    [0xFF, 0x67, 0x00, 0xFF],
    [0xC8, 0x4C, 0x00, 0xFF],
    [0xA7, 0x41, 0x00, 0xFF],
    [0xF8, 0xE4, 0xBC, 0xFF],
    [0xF6, 0xDC, 0x93, 0xFF],
    [0xFF, 0xE3, 0x73, 0xFF],
    [0xFF, 0xDC, 0x00, 0xFF],
    [0xF6, 0xC9, 0x0F, 0xFF],
    [0xD2, 0x96, 0x00, 0xFF],
    [0xC5, 0x7F, 0x00, 0xFF],
    // Row 4: Yellows, Limes, Light Greens
    [0xFF, 0xF8, 0xAF, 0xFF],
    [0xF8, 0xF2, 0x84, 0xFF],
    [0xF0, 0xFF, 0x00, 0xFF],
    [0xDA, 0xF1, 0x00, 0xFF],
    [0x99, 0xDF, 0x00, 0xFF],
    [0x7F, 0x92, 0x09, 0xFF],
    [0x77, 0x74, 0x04, 0xFF],
    [0xBB, 0xFF, 0xB4, 0xFF],
    [0x8F, 0xFB, 0x84, 0xFF],
    [0x00, 0xFF, 0x18, 0xFF],
    // Row 5: Greens, Cyans, Teals
    [0x00, 0xE2, 0x00, 0xFF],
    [0x00, 0x9D, 0x00, 0xFF],
    [0x00, 0x77, 0x00, 0xFF],
    [0x00, 0x4E, 0x09, 0xFF],
    [0xB8, 0xFF, 0xFF, 0xFF],
    [0x6A, 0xFF, 0xFA, 0xFF],
    [0x00, 0xFA, 0xEF, 0xFF],
    [0x00, 0xFF, 0xFF, 0xFF],
    [0x00, 0xCF, 0xC6, 0xFF],
    [0x00, 0x78, 0x76, 0xFF],
    // Row 6: Deep Teal, Sky Blues, Royal Blues, Lavenders
    [0x00, 0x50, 0x50, 0xFF],
    [0xCA, 0xF6, 0xFF, 0xFF],
    [0xA5, 0xDE, 0xFF, 0xFF],
    [0x64, 0xBC, 0xFF, 0xFF],
    [0x00, 0x8E, 0xFF, 0xFF],
    [0x00, 0x66, 0xC5, 0xFF],
    [0x00, 0x45, 0xC8, 0xFF],
    [0x00, 0x32, 0x88, 0xFF],
    [0xC3, 0xB8, 0xFF, 0xFF],
    [0xA2, 0x87, 0xFF, 0xFF],
    // Row 7: Purples, Warm Tans, Browns
    [0x8C, 0x6C, 0xFF, 0xFF],
    [0x8F, 0x48, 0xFF, 0xFF],
    [0x81, 0x00, 0xFF, 0xFF],
    [0x77, 0x00, 0xB2, 0xFF],
    [0x67, 0x00, 0x8C, 0xFF],
    [0xE3, 0xDA, 0xCE, 0xFF],
    [0xC5, 0xAB, 0x93, 0xFF],
    [0xAE, 0x94, 0x71, 0xFF],
    [0x92, 0x74, 0x43, 0xFF],
    [0x78, 0x56, 0x1A, 0xFF],
    // Row 8: Dark Browns
    [0x54, 0x35, 0x00, 0xFF],
    [0x3E, 0x27, 0x00, 0xFF],
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ColorInputMode {
    Hex,
    Rgb,
}

#[derive(Clone)]
struct ColorPickerPopupState {
    last_slot: u8,
    hue_deg: f32,
    sat: f32,
    val: f32,
    last_rgba: [u8; 4],
    mode: ColorInputMode,
    mode_menu_open: bool,
    palette_menu_open: bool,
    eyedropper_active: bool,
    pre_eyedropper_rgba: [u8; 4],
    grid_scroll_y: f32,
    custom_colors: Vec<[u8; 4]>,
    hex_editing: bool,
    hex_buf: String,
    rgb_editing_chan: Option<usize>,
    rgb_buf: String,
}

impl Default for ColorPickerPopupState {
    fn default() -> Self {
        Self {
            last_slot: 0,
            hue_deg: 345.0,
            sat: 0.0,
            val: 1.0,
            last_rgba: [0xFF, 0xFF, 0xFF, 0xFF],
            mode: ColorInputMode::Hex,
            mode_menu_open: false,
            palette_menu_open: false,
            eyedropper_active: false,
            pre_eyedropper_rgba: [0xFF, 0xFF, 0xFF, 0xFF],
            grid_scroll_y: 0.0,
            custom_colors: Vec::new(),
            hex_editing: false,
            hex_buf: "FFFFFF".to_owned(),
            rgb_editing_chan: None,
            rgb_buf: String::new(),
        }
    }
}

#[derive(Clone)]
struct SvTextureCache {
    hue_key: i32,
    tex: TextureHandle,
}

/// Converts sRGB `[r, g, b]` (`0..=255`) to HSV `(hue_deg [0..360), sat [0..1], val [0..1])`.
#[must_use]
pub(super) fn rgb_to_hsv(r: u8, g: u8, b: u8, fallback_hue: f32) -> (f32, f32, f32) {
    let rf = f32::from(r) / 255.0;
    let gf = f32::from(g) / 255.0;
    let bf = f32::from(b) / 255.0;
    let max_c = rf.max(gf).max(bf);
    let min_c = rf.min(gf).min(bf);
    let delta = max_c - min_c;
    let v = max_c;
    let s = if max_c > 1e-6 { delta / max_c } else { 0.0 };
    let h = if delta <= 1e-6 {
        fallback_hue.rem_euclid(360.0)
    } else if (max_c - rf).abs() <= 1e-6 {
        (60.0 * ((gf - bf) / delta)).rem_euclid(360.0)
    } else if (max_c - gf).abs() <= 1e-6 {
        (60.0 * (((bf - rf) / delta) + 2.0)).rem_euclid(360.0)
    } else {
        (60.0 * (((rf - gf) / delta) + 4.0)).rem_euclid(360.0)
    };
    (h, s.clamp(0.0, 1.0), v.clamp(0.0, 1.0))
}

/// Converts HSV `(hue_deg, sat, val)` to opaque sRGB `[r, g, b, 255]`.
#[must_use]
pub(super) fn hsv_to_rgba(hue_deg: f32, sat: f32, val: f32) -> [u8; 4] {
    let h = hue_deg.rem_euclid(360.0);
    let s = sat.clamp(0.0, 1.0);
    let v = val.clamp(0.0, 1.0);
    let c = v * s;
    let x = c * (1.0 - (((h / 60.0) % 2.0) - 1.0).abs());
    let m = v - c;
    let (r1, g1, b1) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    [
        ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        255,
    ]
}

fn parse_hex_color(raw: &str) -> Option<[u8; 4]> {
    let clean = raw.trim().trim_start_matches('#');
    if clean.len() == 6 {
        let r = u8::from_str_radix(&clean[0..2], 16).ok()?;
        let g = u8::from_str_radix(&clean[2..4], 16).ok()?;
        let b = u8::from_str_radix(&clean[4..6], 16).ok()?;
        Some([r, g, b, 255])
    } else if clean.len() == 3 {
        let r = u8::from_str_radix(&clean[0..1], 16).ok()? * 17;
        let g = u8::from_str_radix(&clean[1..2], 16).ok()? * 17;
        let b = u8::from_str_radix(&clean[2..3], 16).ok()? * 17;
        Some([r, g, b, 255])
    } else {
        None
    }
}

/// Samples the live pixel RGB directly under the OS cursor on Windows (matching CapCut's
/// live screen eyedropper in `ColorPickerViewModel`).
#[cfg(target_os = "windows")]
fn sample_screen_pixel_under_cursor() -> Option<[u8; 4]> {
    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetCursorPos(lp_point: *mut Point) -> i32;
        fn GetDC(hwnd: isize) -> isize;
        fn ReleaseDC(hwnd: isize, hdc: isize) -> i32;
    }
    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn GetPixel(hdc: isize, x: i32, y: i32) -> u32;
    }
    unsafe {
        let mut pt = Point { x: 0, y: 0 };
        if GetCursorPos(&mut pt) == 0 {
            return None;
        }
        let hdc = GetDC(0);
        if hdc == 0 {
            return None;
        }
        let colorref = GetPixel(hdc, pt.x, pt.y);
        let _ = ReleaseDC(0, hdc);
        if colorref == 0xFFFF_FFFF {
            return None;
        }
        let r = (colorref & 0xFF) as u8;
        let g = ((colorref >> 8) & 0xFF) as u8;
        let b = ((colorref >> 16) & 0xFF) as u8;
        Some([r, g, b, 255])
    }
}

#[cfg(not(target_os = "windows"))]
fn sample_screen_pixel_under_cursor() -> Option<[u8; 4]> {
    None
}

fn rounded_rect_coverage(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let cx = x + 0.5;
    let cy = y + 0.5;
    let dx = (r - cx).max(0.0).max(cx - (w - r));
    let dy = (r - cy).max(0.0).max(cy - (h - r));
    if dx <= 0.0 || dy <= 0.0 {
        return 1.0;
    }
    let dist = (dx * dx + dy * dy).sqrt();
    (r + 0.5 - dist).clamp(0.0, 1.0)
}

fn ensure_sv_texture(ctx: &egui::Context, hue_deg: f32) -> TextureHandle {
    let key_id = egui::Id::NULL.with("ed_cap_cp_sv_tex_cache");
    let hue_key = (hue_deg.rem_euclid(360.0) * 2.0).round() as i32;
    if let Some(cache) = ctx.data(|d| d.get_temp::<SvTextureCache>(key_id))
        && cache.hue_key == hue_key
    {
        return cache.tex;
    }
    const W: usize = 128;
    const H: usize = 72;
    let radius = 4.0 * (W as f32 / 216.0);
    let mut pixels = Vec::with_capacity(W * H);
    for py in 0..H {
        let v = 1.0 - (py as f32) / ((H - 1) as f32);
        for px in 0..W {
            let s = (px as f32) / ((W - 1) as f32);
            let [r, g, b, _] = hsv_to_rgba(hue_deg, s, v);
            let cov = rounded_rect_coverage(px as f32, py as f32, W as f32, H as f32, radius);
            let a = (cov * 255.0).round() as u8;
            pixels.push(Color32::from_rgba_unmultiplied(r, g, b, a));
        }
    }
    let img = ColorImage::new([W, H], pixels);
    let tex = ctx.load_texture("ed_cap_cp_sv_grad", img, TextureOptions::LINEAR);
    ctx.data_mut(|d| {
        d.insert_temp(
            key_id,
            SvTextureCache {
                hue_key,
                tex: tex.clone(),
            },
        );
    });
    tex
}

fn ensure_hue_texture(ctx: &egui::Context) -> TextureHandle {
    let key_id = egui::Id::NULL.with("ed_cap_cp_hue_tex_cache");
    if let Some(tex) = ctx.data(|d| d.get_temp::<TextureHandle>(key_id)) {
        return tex;
    }
    const W: usize = 186;
    const H: usize = 22;
    let radius = (H as f32) * 0.5;
    let mut pixels = Vec::with_capacity(W * H);
    for py in 0..H {
        for px in 0..W {
            let h = ((px as f32) / ((W - 1) as f32)) * 360.0;
            let [r, g, b, _] = hsv_to_rgba(h, 1.0, 1.0);
            let cov = rounded_rect_coverage(px as f32, py as f32, W as f32, H as f32, radius);
            let a = (cov * 255.0).round() as u8;
            pixels.push(Color32::from_rgba_unmultiplied(r, g, b, a));
        }
    }
    let img = ColorImage::new([W, H], pixels);
    let tex = ctx.load_texture("ed_cap_cp_hue_bar", img, TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(key_id, tex.clone()));
    tex
}

fn paint_pipette_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let st = Stroke::new(1.3, color);
    // Angled dropper bulb (top-right) -> collar -> shaft -> tip (bottom-left).
    painter.line_segment(
        [Pos2::new(center.x - 4.8, center.y + 4.8), Pos2::new(center.x + 1.5, center.y - 1.5)],
        st,
    );
    painter.line_segment(
        [Pos2::new(center.x - 4.8, center.y + 4.8), Pos2::new(center.x - 2.6, center.y + 4.6)],
        st,
    );
    painter.line_segment(
        [Pos2::new(center.x - 4.8, center.y + 4.8), Pos2::new(center.x - 4.6, center.y + 2.6)],
        st,
    );
    // Collar crossbar.
    painter.line_segment(
        [Pos2::new(center.x - 0.5, center.y - 3.5), Pos2::new(center.x + 3.5, center.y + 0.5)],
        Stroke::new(1.4, color),
    );
    // Bulb cap.
    painter.line_segment(
        [Pos2::new(center.x + 1.5, center.y - 1.5), Pos2::new(center.x + 4.2, center.y - 4.2)],
        Stroke::new(2.4, color),
    );
}

fn paint_capcut_chevron(
    painter: &egui::Painter,
    center: Pos2,
    up: bool,
    color: Color32,
    editor_icons: &EditorIconTextures,
) {
    let tex = if up {
        editor_icons.text_spin_up.id()
    } else {
        editor_icons.text_color_chevron.id()
    };
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let r = Rect::from_center_size(center, Vec2::new(12.0, 7.0));
    painter.image(tex, r, uv, color);
}

/// Renders CapCut 10.0's full Color Picker popup (`SV gradient + Eyedropper + Rainbow Hue + Hex/RGB +
/// My colors + 81-swatch scrollable grid`) and returns `(picked_rgba, should_close, pointer_over_popup)`.
pub(super) fn show_capcut_color_picker_popup(
    ui: &mut egui::Ui,
    anchor: Rect,
    slot: u8,
    current_rgba: [u8; 4],
    cleartype_text: &mut ClearTypeTextCache,
    editor_icons: &EditorIconTextures,
) -> (Option<[u8; 4]>, bool, bool) {
    let state_id = egui::Id::NULL.with("ed_cap_cp_state");
    let mut st = ui
        .ctx()
        .data(|d| d.get_temp::<ColorPickerPopupState>(state_id))
        .unwrap_or_default();

    if st.last_slot != slot {
        st.last_slot = slot;
        st.mode_menu_open = false;
        st.palette_menu_open = false;
        st.eyedropper_active = false;
        st.hex_editing = false;
        st.rgb_editing_chan = None;
        let (h, s, v) = rgb_to_hsv(current_rgba[0], current_rgba[1], current_rgba[2], st.hue_deg);
        st.hue_deg = h;
        st.sat = s;
        st.val = v;
        st.last_rgba = current_rgba;
        st.hex_buf = format!("{:02X}{:02X}{:02X}", current_rgba[0], current_rgba[1], current_rgba[2]);
    } else if st.last_rgba != current_rgba && !st.eyedropper_active {
        // Sync HSV from external color changes while preserving persistent Hue for black/white/gray.
        let (h, s, v) = rgb_to_hsv(current_rgba[0], current_rgba[1], current_rgba[2], st.hue_deg);
        st.hue_deg = h;
        st.sat = s;
        st.val = v;
        st.last_rgba = current_rgba;
        if !st.hex_editing {
            st.hex_buf = format!("{:02X}{:02X}{:02X}", current_rgba[0], current_rgba[1], current_rgba[2]);
        }
    }

    let screen = ui.ctx().content_rect();
    let pop_w = 240.0_f32;
    let pop_h = 385.0_f32;
    let pop_x = (anchor.center().x - pop_w * 0.5)
        .clamp(screen.min.x + 6.0, (screen.max.x - pop_w - 6.0).max(screen.min.x + 6.0));
    let pop_y = if anchor.max.y + 4.0 + pop_h <= screen.max.y - 6.0 {
        anchor.max.y + 4.0
    } else {
        (anchor.min.y - 4.0 - pop_h).clamp(
            screen.min.y + 6.0,
            (screen.max.y - pop_h - 6.0).max(screen.min.y + 6.0),
        )
    };
    let pop_pos = Pos2::new(pop_x.round(), pop_y.round());
    let pop_rect = Rect::from_min_size(pop_pos, Vec2::new(pop_w, pop_h));
    ui.ctx().data_mut(|d| {
        d.insert_temp(egui::Id::NULL.with("ed_cap_color_popup_rect"), pop_rect);
    });

    let mut picked: Option<[u8; 4]> = None;
    let mut close = false;
    let mut mode_btn_rect = Rect::NOTHING;
    let mut palette_btn_rect = Rect::NOTHING;
    let mut mode_menu_rect = Rect::NOTHING;
    let mut palette_menu_rect = Rect::NOTHING;
    let eyedropper_was_active = st.eyedropper_active;

    // Live Windows screen eyedropper handling (matches CapCut recording `f_024.png` -> `f_033.png`).
    if st.eyedropper_active {
        ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        ui.ctx().request_repaint();
        if let Some(live_rgba) = sample_screen_pixel_under_cursor() {
            let (h, s, v) = rgb_to_hsv(live_rgba[0], live_rgba[1], live_rgba[2], st.hue_deg);
            st.hue_deg = h;
            st.sat = s;
            st.val = v;
            st.last_rgba = live_rgba;
            st.hex_buf = format!("{:02X}{:02X}{:02X}", live_rgba[0], live_rgba[1], live_rgba[2]);
            picked = Some(live_rgba);
        }
        let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let rclick = ui.input(|i| i.pointer.secondary_pressed());
        let lclick = ui.input(|i| i.pointer.primary_pressed());
        if esc || rclick {
            let prev = st.pre_eyedropper_rgba;
            let (h, s, v) = rgb_to_hsv(prev[0], prev[1], prev[2], st.hue_deg);
            st.hue_deg = h;
            st.sat = s;
            st.val = v;
            st.last_rgba = prev;
            st.hex_buf = format!("{:02X}{:02X}{:02X}", prev[0], prev[1], prev[2]);
            picked = Some(prev);
            st.eyedropper_active = false;
        } else if lclick {
            st.eyedropper_active = false;
        }
    }

    let pop_bg = Color32::from_rgb(0x26, 0x26, 0x26);
    let ctrl_bg = Color32::from_rgb(0x3B, 0x3B, 0x3B);
    let ctrl_hover = Color32::from_rgb(0x47, 0x47, 0x4C);
    let input_bg = Color32::from_rgb(0x1C, 0x1C, 0x1C);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let sv_tex = ensure_sv_texture(ui.ctx(), st.hue_deg);
    let hue_tex = ensure_hue_texture(ui.ctx());

    egui::Area::new(egui::Id::NULL.with("ed_cap_color_popup"))
        .order(egui::Order::Foreground)
        .fixed_pos(pop_pos)
        .constrain(false)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(pop_w, pop_h), Sense::click_and_drag());
            // Subtle outer elevation halo + `#262626` rounded card.
            ui.painter().rect_filled(
                rect.expand(2.0),
                CornerRadius::same(8),
                Color32::from_rgba_unmultiplied(0, 0, 0, 72),
            );
            ui.painter().rect(
                rect,
                CornerRadius::same(6),
                pop_bg,
                Stroke::new(1.0, Color32::from_rgb(0x36, 0x36, 0x3A)),
                StrokeKind::Inside,
            );

            let pad = 12.0_f32;
            let x0 = rect.min.x + pad;
            let inner_w = pop_w - pad * 2.0; // 216.0

            // --- 1. 2D Saturation-Value Gradient Box (`216 × 120`, `r=4`) ---
            let sv_rect = Rect::from_min_size(Pos2::new(x0, rect.min.y + pad), Vec2::new(inner_w, 120.0));
            let sv_resp = ui.interact(sv_rect, egui::Id::NULL.with("ed_cap_cp_sv"), Sense::click_and_drag());
            if (sv_resp.hovered() || sv_resp.dragged()) && !st.eyedropper_active {
                ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
            }
            if (sv_resp.clicked() || sv_resp.dragged())
                && !st.eyedropper_active
                && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
            {
                st.sat = ((pos.x - sv_rect.min.x) / sv_rect.width()).clamp(0.0, 1.0);
                st.val = (1.0 - (pos.y - sv_rect.min.y) / sv_rect.height()).clamp(0.0, 1.0);
                let rgba = hsv_to_rgba(st.hue_deg, st.sat, st.val);
                st.last_rgba = rgba;
                st.hex_buf = format!("{:02X}{:02X}{:02X}", rgba[0], rgba[1], rgba[2]);
                st.hex_editing = false;
                st.rgb_editing_chan = None;
                st.mode_menu_open = false;
                st.palette_menu_open = false;
                picked = Some(rgba);
            }
            ui.painter().image(sv_tex.id(), sv_rect, uv, Color32::WHITE);

            // `pickColorItem` (`14×14`, white `2px` border + subtle shadow ring).
            let sel_pos = Pos2::new(
                (sv_rect.min.x + st.sat * sv_rect.width()).round(),
                (sv_rect.min.y + (1.0 - st.val) * sv_rect.height()).round(),
            );
            let cur_col32 = Color32::from_rgb(st.last_rgba[0], st.last_rgba[1], st.last_rgba[2]);
            ui.painter()
                .circle_stroke(sel_pos, 7.6, Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 0, 0, 95)));
            ui.painter()
                .circle(sel_pos, 6.5, cur_col32, Stroke::new(2.0, Color32::WHITE));

            // --- 2. Eyedropper (`22×22`) + Rainbow Hue Pill (`186×22`) ---
            let row2_y = sv_rect.max.y + 12.0;
            let eye_r = Rect::from_min_size(Pos2::new(x0, row2_y), Vec2::splat(22.0));
            let eye_resp = ui
                .interact(eye_r, egui::Id::NULL.with("ed_cap_cp_eye"), Sense::click())
                .on_hover_text("Eyedropper");
            if eye_resp.hovered() && !st.eyedropper_active {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let eye_bg = if st.eyedropper_active {
                Color32::from_rgb(0x2D, 0x45, 0x48)
            } else if eye_resp.hovered() {
                ctrl_hover
            } else {
                Color32::from_rgb(0x39, 0x39, 0x39)
            };
            ui.painter().rect_filled(eye_r, CornerRadius::same(4), eye_bg);
            if st.eyedropper_active {
                ui.painter().rect_stroke(
                    eye_r,
                    CornerRadius::same(4),
                    Stroke::new(1.2, rgb(EditorPalette::BRAND_CYAN)),
                    StrokeKind::Inside,
                );
            }
            paint_pipette_icon(
                ui.painter(),
                eye_r.center(),
                if st.eyedropper_active {
                    rgb(EditorPalette::BRAND_CYAN)
                } else if eye_resp.hovered() {
                    Color32::WHITE
                } else {
                    Color32::from_rgb(0xB8, 0xB8, 0xBE)
                },
            );
            if eye_resp.clicked() && !st.eyedropper_active {
                st.eyedropper_active = true;
                st.pre_eyedropper_rgba = st.last_rgba;
                st.mode_menu_open = false;
                st.palette_menu_open = false;
                st.hex_editing = false;
                st.rgb_editing_chan = None;
            }

            let hue_r = Rect::from_min_size(Pos2::new(eye_r.max.x + 8.0, row2_y), Vec2::new(inner_w - 30.0, 22.0));
            let hue_resp = ui.interact(hue_r, egui::Id::NULL.with("ed_cap_cp_hue"), Sense::click_and_drag());
            if (hue_resp.hovered() || hue_resp.dragged()) && !st.eyedropper_active {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let h_pad = 11.0_f32;
            let h_span = (hue_r.width() - h_pad * 2.0).max(1.0);
            if (hue_resp.clicked() || hue_resp.dragged())
                && !st.eyedropper_active
                && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
            {
                let t = ((pos.x - (hue_r.min.x + h_pad)) / h_span).clamp(0.0, 1.0);
                st.hue_deg = (t * 360.0).clamp(0.0, 359.9);
                let rgba = hsv_to_rgba(st.hue_deg, st.sat, st.val);
                st.last_rgba = rgba;
                st.hex_buf = format!("{:02X}{:02X}{:02X}", rgba[0], rgba[1], rgba[2]);
                st.hex_editing = false;
                st.rgb_editing_chan = None;
                st.mode_menu_open = false;
                st.palette_menu_open = false;
                picked = Some(rgba);
            }
            ui.painter().image(hue_tex.id(), hue_r, uv, Color32::WHITE);
            let h_cx = (hue_r.min.x + h_pad + (st.hue_deg.rem_euclid(360.0) / 360.0) * h_span).round();
            let [hr, hg, hb, _] = hsv_to_rgba(st.hue_deg, 1.0, 1.0);
            ui.painter().circle(
                Pos2::new(h_cx, hue_r.center().y),
                10.0,
                Color32::from_rgb(hr, hg, hb),
                Stroke::new(2.0, Color32::WHITE),
            );

            // --- 3. `Hex`/`RGB` Mode Dropdown (`50×22`) + Value Input(s) (`160×22`) ---
            let row3_y = hue_r.max.y + 12.0;
            let mode_r = Rect::from_min_size(Pos2::new(x0, row3_y), Vec2::new(50.0, 22.0));
            mode_btn_rect = mode_r;
            let mode_resp = ui.interact(mode_r, egui::Id::NULL.with("ed_cap_cp_mode"), Sense::click());
            if mode_resp.hovered() && !st.eyedropper_active {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            ui.painter().rect_filled(
                mode_r,
                CornerRadius::same(4),
                if mode_resp.hovered() || st.mode_menu_open { ctrl_hover } else { ctrl_bg },
            );
            let mode_lbl = match st.mode {
                ColorInputMode::Hex => "Hex",
                ColorInputMode::Rgb => "RGB",
            };
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new((mode_r.min.x + 8.0).round(), mode_r.center().y.round()),
                mode_lbl,
                11.0,
                CtWeight::Regular,
                Color32::WHITE,
                if mode_resp.hovered() || st.mode_menu_open { ctrl_hover } else { ctrl_bg },
            );
            paint_capcut_chevron(
                ui.painter(),
                Pos2::new((mode_r.max.x - 10.0).round(), mode_r.center().y.round()),
                st.mode_menu_open,
                if mode_resp.hovered() || st.mode_menu_open { Color32::WHITE } else { Color32::from_rgb(0xEB, 0xEB, 0xEB) },
                editor_icons,
            );
            if mode_resp.clicked() && !st.eyedropper_active {
                st.mode_menu_open = !st.mode_menu_open;
                st.palette_menu_open = false;
            }

            let val_x = mode_r.max.x + 6.0;
            let val_w = (x0 + inner_w - val_x).max(80.0);
            match st.mode {
                ColorInputMode::Hex => {
                    let hex_r = Rect::from_min_size(Pos2::new(val_x, row3_y), Vec2::new(val_w, 22.0));
                    ui.painter().rect_filled(hex_r, CornerRadius::same(4), input_bg);
                    let hex_ed_id = egui::Id::NULL.with("ed_cap_cp_hex_edit");
                    if st.hex_editing {
                        ui.painter().rect_stroke(
                            hex_r,
                            CornerRadius::same(4),
                            Stroke::new(1.0, rgb(EditorPalette::BRAND_CYAN)),
                            StrokeKind::Inside,
                        );
                        let inner = hex_r.shrink2(Vec2::new(7.0, 2.0));
                        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
                        let te_resp = child.centered_and_justified(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut st.hex_buf)
                                    .id(hex_ed_id)
                                    .frame(egui::Frame::NONE)
                                    .font(egui::FontId::new(11.0, egui::FontFamily::Proportional))
                                    .text_color(Color32::WHITE)
                                    .desired_width(inner.width()),
                            )
                        });
                        let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
                        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if esc {
                            st.hex_editing = false;
                            st.hex_buf = format!("{:02X}{:02X}{:02X}", st.last_rgba[0], st.last_rgba[1], st.last_rgba[2]);
                        } else if enter || te_resp.inner.lost_focus() {
                            if let Some(rgba) = parse_hex_color(&st.hex_buf) {
                                let (h, s, v) = rgb_to_hsv(rgba[0], rgba[1], rgba[2], st.hue_deg);
                                st.hue_deg = h;
                                st.sat = s;
                                st.val = v;
                                st.last_rgba = rgba;
                                st.hex_buf = format!("{:02X}{:02X}{:02X}", rgba[0], rgba[1], rgba[2]);
                                picked = Some(rgba);
                            } else {
                                st.hex_buf = format!("{:02X}{:02X}{:02X}", st.last_rgba[0], st.last_rgba[1], st.last_rgba[2]);
                            }
                            st.hex_editing = false;
                        }
                    } else {
                        let hit = ui.interact(hex_r, egui::Id::NULL.with("ed_cap_cp_hex_hit"), Sense::click());
                        if hit.hovered() && !st.eyedropper_active {
                            ui.ctx().set_cursor_icon(CursorIcon::Text);
                        }
                        let disp = format!("{:02X}{:02X}{:02X}", st.last_rgba[0], st.last_rgba[1], st.last_rgba[2]);
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new((hex_r.min.x + 8.0).round(), hex_r.center().y.round()),
                            &disp,
                            11.0,
                            CtWeight::Regular,
                            Color32::WHITE,
                            input_bg,
                        );
                        if hit.clicked() && !st.eyedropper_active {
                            st.hex_buf = disp.clone();
                            st.hex_editing = true;
                            st.mode_menu_open = false;
                            st.palette_menu_open = false;
                            let mut ts = egui::TextEdit::load_state(ui.ctx(), hex_ed_id).unwrap_or_default();
                            ts.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                                egui::text::CCursor::new(0),
                                egui::text::CCursor::new(disp.len()),
                            )));
                            ts.store(ui.ctx(), hex_ed_id);
                            ui.ctx().memory_mut(|m| m.request_focus(hex_ed_id));
                        }
                    }
                }
                ColorInputMode::Rgb => {
                    let gap = 4.0_f32;
                    let ch_w = ((val_w - gap * 2.0) / 3.0).floor();
                    for ch in 0..3 {
                        let cr = Rect::from_min_size(
                            Pos2::new(val_x + (ch as f32) * (ch_w + gap), row3_y),
                            Vec2::new(if ch == 2 { (x0 + inner_w) - (val_x + 2.0 * (ch_w + gap)) } else { ch_w }, 22.0),
                        );
                        ui.painter().rect_filled(cr, CornerRadius::same(4), input_bg);
                        let ed_id = egui::Id::NULL.with(("ed_cap_cp_rgb_ed", ch));
                        if st.rgb_editing_chan == Some(ch) {
                            ui.painter().rect_stroke(
                                cr,
                                CornerRadius::same(4),
                                Stroke::new(1.0, rgb(EditorPalette::BRAND_CYAN)),
                                StrokeKind::Inside,
                            );
                            let inner = cr.shrink2(Vec2::new(4.0, 2.0));
                            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
                            let te_resp = child.centered_and_justified(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut st.rgb_buf)
                                        .id(ed_id)
                                        .frame(egui::Frame::NONE)
                                        .font(egui::FontId::new(11.0, egui::FontFamily::Proportional))
                                        .text_color(Color32::WHITE)
                                        .desired_width(inner.width()),
                                )
                            });
                            let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
                            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if esc {
                                st.rgb_editing_chan = None;
                            } else if enter || te_resp.inner.lost_focus() {
                                if let Ok(v_i32) = st.rgb_buf.trim().parse::<i32>() {
                                    let mut next = st.last_rgba;
                                    next[ch] = v_i32.clamp(0, 255) as u8;
                                    let (h, s, v) = rgb_to_hsv(next[0], next[1], next[2], st.hue_deg);
                                    st.hue_deg = h;
                                    st.sat = s;
                                    st.val = v;
                                    st.last_rgba = next;
                                    st.hex_buf = format!("{:02X}{:02X}{:02X}", next[0], next[1], next[2]);
                                    picked = Some(next);
                                }
                                st.rgb_editing_chan = None;
                            }
                        } else {
                            let hit = ui.interact(cr, egui::Id::NULL.with(("ed_cap_cp_rgb_hit", ch)), Sense::click());
                            if hit.hovered() && !st.eyedropper_active {
                                ui.ctx().set_cursor_icon(CursorIcon::Text);
                            }
                            let disp = format!("{}", st.last_rgba[ch]);
                            cleartype_text.paint_left_center_w(
                                ui,
                                Pos2::new((cr.min.x + 6.0).round(), cr.center().y.round()),
                                &disp,
                                11.0,
                                CtWeight::Regular,
                                Color32::WHITE,
                                input_bg,
                            );
                            if hit.clicked() && !st.eyedropper_active {
                                st.rgb_buf = disp.clone();
                                st.rgb_editing_chan = Some(ch);
                                st.mode_menu_open = false;
                                st.palette_menu_open = false;
                                let mut ts = egui::TextEdit::load_state(ui.ctx(), ed_id).unwrap_or_default();
                                ts.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                                    egui::text::CCursor::new(0),
                                    egui::text::CCursor::new(disp.len()),
                                )));
                                ts.store(ui.ctx(), ed_id);
                                ui.ctx().memory_mut(|m| m.request_focus(ed_id));
                            }
                        }
                    }
                }
            }

            // --- 4. Divider (`1px #373737`) + `My colors` Dropdown (`216×22`) ---
            let div_y = row3_y + 22.0 + 12.0;
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(x0, div_y), Vec2::new(inner_w, 1.0)),
                CornerRadius::ZERO,
                Color32::from_rgb(0x37, 0x37, 0x37),
            );
            let my_y = div_y + 1.0 + 12.0;
            let my_r = Rect::from_min_size(Pos2::new(x0, my_y), Vec2::new(inner_w, 22.0));
            palette_btn_rect = my_r;
            let my_resp = if st.mode_menu_open || st.eyedropper_active {
                ui.interact(Rect::NOTHING, egui::Id::NULL.with("ed_cap_cp_mycolors"), Sense::hover())
            } else {
                ui.interact(my_r, egui::Id::NULL.with("ed_cap_cp_mycolors"), Sense::click())
            };
            if my_resp.hovered() && !st.eyedropper_active {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let my_bg = if my_resp.hovered() || st.palette_menu_open { ctrl_hover } else { ctrl_bg };
            ui.painter().rect_filled(my_r, CornerRadius::same(4), my_bg);
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new((my_r.min.x + 8.0).round(), my_r.center().y.round()),
                "My colors",
                11.0,
                CtWeight::Regular,
                Color32::WHITE,
                my_bg,
            );
            paint_capcut_chevron(
                ui.painter(),
                Pos2::new((my_r.max.x - 10.0).round(), my_r.center().y.round()),
                st.palette_menu_open,
                if my_resp.hovered() || st.palette_menu_open { Color32::WHITE } else { Color32::from_rgb(0xEB, 0xEB, 0xEB) },
                editor_icons,
            );
            if my_resp.clicked() && !st.eyedropper_active {
                st.palette_menu_open = !st.palette_menu_open;
                st.mode_menu_open = false;
            }

            // --- 5. Scrollable 10-Column Swatch Grid (`+` + custom + 81 CapCut presets) ---
            let grid_y = my_r.max.y + 12.0;
            let grid_h = (rect.max.y - 12.0 - grid_y).max(88.0);
            let grid_rect = Rect::from_min_size(Pos2::new(x0, grid_y), Vec2::new(inner_w, grid_h));

            let cols = 10usize;
            let cell = 18.0_f32;
            let gap_x = 4.0_f32;
            let gap_y = 4.5_f32;
            let total_items = 1 + st.custom_colors.len() + CAPCUT_MY_COLORS_PALETTE.len();
            let total_rows = total_items.div_ceil(cols);
            let content_h = (total_rows as f32) * (cell + gap_y) - gap_y;
            let max_scroll = (content_h - grid_h).max(0.0);

            if ui.rect_contains_pointer(grid_rect) && !st.mode_menu_open && !st.palette_menu_open {
                let wheel = ui.input(|i| i.smooth_scroll_delta.y);
                if wheel.abs() > 0.1 {
                    st.grid_scroll_y = (st.grid_scroll_y - wheel).clamp(0.0, max_scroll);
                }
            }
            st.grid_scroll_y = st.grid_scroll_y.clamp(0.0, max_scroll);

            let mut delete_custom_idx: Option<usize> = None;
            ui.scope_builder(egui::UiBuilder::new().max_rect(grid_rect), |ui| {
                ui.set_clip_rect(grid_rect);
                for idx in 0..total_items {
                    let col = idx % cols;
                    let row = idx / cols;
                    let sx = (x0 + (col as f32) * (cell + gap_x)).round();
                    let sy = (grid_y + (row as f32) * (cell + gap_y) - st.grid_scroll_y).round();
                    let sr = Rect::from_min_size(Pos2::new(sx, sy), Vec2::splat(cell));
                    let vis = sr.intersect(grid_rect);
                    if !vis.is_positive() {
                        continue;
                    }
                    let resp = if st.mode_menu_open || st.palette_menu_open || st.eyedropper_active {
                        ui.interact(Rect::NOTHING, egui::Id::NULL.with(("ed_cap_cp_sw", idx)), Sense::hover())
                    } else {
                        ui.interact(vis, egui::Id::NULL.with(("ed_cap_cp_sw", idx)), Sense::click())
                    };
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if idx == 0 {
                        // `+` add custom color tile.
                        ui.painter().rect_filled(
                            sr,
                            CornerRadius::same(3),
                            if resp.hovered() { ctrl_hover } else { ctrl_bg },
                        );
                        let c = sr.center();
                        let plus_col = if resp.hovered() { Color32::WHITE } else { Color32::from_rgb(0xD4, 0xD4, 0xDA) };
                        ui.painter().line_segment(
                            [Pos2::new(c.x - 4.0, c.y), Pos2::new(c.x + 4.0, c.y)],
                            Stroke::new(1.4, plus_col),
                        );
                        ui.painter().line_segment(
                            [Pos2::new(c.x, c.y - 4.0), Pos2::new(c.x, c.y + 4.0)],
                            Stroke::new(1.4, plus_col),
                        );
                        if resp.clicked() && !st.custom_colors.contains(&st.last_rgba) {
                            st.custom_colors.insert(0, st.last_rgba);
                        }
                    } else {
                        let is_custom = idx <= st.custom_colors.len();
                        let rgba = if is_custom {
                            st.custom_colors[idx - 1]
                        } else {
                            CAPCUT_MY_COLORS_PALETTE[idx - 1 - st.custom_colors.len()]
                        };
                        ui.painter().rect_filled(
                            sr,
                            CornerRadius::same(3),
                            Color32::from_rgb(rgba[0], rgba[1], rgba[2]),
                        );
                        let selected = st.last_rgba[0] == rgba[0]
                            && st.last_rgba[1] == rgba[1]
                            && st.last_rgba[2] == rgba[2];
                        let border = if selected {
                            Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN))
                        } else if resp.hovered() {
                            Stroke::new(1.2, Color32::WHITE)
                        } else if u16::from(rgba[0]) + u16::from(rgba[1]) + u16::from(rgba[2]) < 55 {
                            Stroke::new(1.0, Color32::from_rgb(0x38, 0x38, 0x3A))
                        } else {
                            Stroke::NONE
                        };
                        if border.width > 0.0 {
                            ui.painter().rect_stroke(sr, CornerRadius::same(3), border, StrokeKind::Inside);
                        }
                        if resp.clicked() {
                            let (h, s, v) = rgb_to_hsv(rgba[0], rgba[1], rgba[2], st.hue_deg);
                            st.hue_deg = h;
                            st.sat = s;
                            st.val = v;
                            st.last_rgba = rgba;
                            st.hex_buf = format!("{:02X}{:02X}{:02X}", rgba[0], rgba[1], rgba[2]);
                            st.hex_editing = false;
                            st.rgb_editing_chan = None;
                            picked = Some(rgba);
                        } else if is_custom && resp.secondary_clicked() {
                            delete_custom_idx = Some(idx - 1);
                        }
                    }
                }
            });
            if let Some(del_i) = delete_custom_idx {
                st.custom_colors.remove(del_i);
            }

            // Interactive right-edge vertical scrollbar thumb (`0491796f.png` / `af276172.png`).
            if max_scroll > 0.5 {
                let sb_track = Rect::from_min_max(
                    Pos2::new(rect.max.x - 9.0, grid_rect.min.y),
                    Pos2::new(rect.max.x - 1.0, grid_rect.max.y),
                );
                let sb_resp = ui.interact(sb_track, egui::Id::NULL.with("ed_cap_cp_sb"), Sense::click_and_drag());
                let thumb_h = ((grid_h / content_h) * grid_h).clamp(24.0, grid_h - 4.0);
                if (sb_resp.clicked() || sb_resp.dragged())
                    && !st.mode_menu_open
                    && !st.palette_menu_open
                    && !st.eyedropper_active
                    && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
                {
                    let track_span = (grid_h - thumb_h).max(1.0);
                    let frac = ((pos.y - grid_rect.min.y - thumb_h * 0.5) / track_span).clamp(0.0, 1.0);
                    st.grid_scroll_y = frac * max_scroll;
                }
                if sb_resp.hovered() || sb_resp.dragged() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if st.grid_scroll_y > 0.5 || ui.rect_contains_pointer(grid_rect) || sb_resp.hovered() || sb_resp.dragged() {
                    let sb_x = rect.max.x - 6.0;
                    let thumb_y = grid_rect.min.y + (st.grid_scroll_y / max_scroll) * (grid_h - thumb_h);
                    let thumb_r = Rect::from_min_size(Pos2::new(sb_x, thumb_y), Vec2::new(3.5, thumb_h));
                    let thumb_col = if sb_resp.hovered() || sb_resp.dragged() {
                        Color32::from_rgb(0x88, 0x88, 0x90)
                    } else {
                        Color32::from_rgb(0x6E, 0x6E, 0x74)
                    };
                    ui.painter().rect_filled(thumb_r, CornerRadius::same(2), thumb_col);
                }
            }

            // --- Floating `Hex` / `RGB` Mode Dropdown Menu (`4b3fc1d1.png`) ---
            // Drawn last inside the same `Order::Foreground` popup layer so it always sits visually
            // and interactively above `My colors` and the swatch grid without cross-Area z-fighting.
            if st.mode_menu_open {
                let mpos = Pos2::new(mode_btn_rect.min.x, mode_btn_rect.max.y + 4.0);
                let msize = Vec2::new(66.0, 56.0);
                let mr = Rect::from_min_size(mpos, msize);
                mode_menu_rect = mr;
                let _ = ui.interact(mr, egui::Id::NULL.with("ed_cap_cp_mode_menu_bg"), Sense::click_and_drag());
                let mbg = Color32::from_rgb(0x2B, 0x2B, 0x2E);
                ui.painter().rect_filled(
                    mr.expand(2.0),
                    CornerRadius::same(8),
                    Color32::from_rgba_unmultiplied(0, 0, 0, 72),
                );
                ui.painter().rect(
                    mr,
                    CornerRadius::same(6),
                    mbg,
                    Stroke::new(1.0, Color32::from_rgb(0x3D, 0x3D, 0x42)),
                    StrokeKind::Inside,
                );
                for (mi, (opt_mode, lbl)) in
                    [(ColorInputMode::Hex, "Hex"), (ColorInputMode::Rgb, "RGB")]
                        .into_iter()
                        .enumerate()
                {
                    let rr = Rect::from_min_size(
                        Pos2::new(mr.min.x + 4.0, mr.min.y + 4.0 + (mi as f32) * 24.0),
                        Vec2::new(mr.width() - 8.0, 24.0),
                    );
                    let rresp = ui.interact(rr, egui::Id::NULL.with(("ed_cap_cp_mopt", mi)), Sense::click());
                    let active = st.mode == opt_mode;
                    let rbg = if rresp.hovered() || active { ctrl_bg } else { mbg };
                    if rresp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if rbg != mbg {
                        ui.painter().rect_filled(rr, CornerRadius::same(4), rbg);
                    }
                    if active {
                        let cy = rr.center().y;
                        let cx = rr.min.x + 9.0;
                        let chk_st = Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN));
                        ui.painter().line_segment([Pos2::new(cx - 2.8, cy + 0.2), Pos2::new(cx - 0.4, cy + 2.6)], chk_st);
                        ui.painter().line_segment([Pos2::new(cx - 0.4, cy + 2.6), Pos2::new(cx + 3.4, cy - 2.2)], chk_st);
                    }
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new((rr.min.x + 20.0).round(), rr.center().y.round()),
                        lbl,
                        11.0,
                        CtWeight::Regular,
                        Color32::WHITE,
                        rbg,
                    );
                    if rresp.clicked() {
                        st.mode = opt_mode;
                        st.mode_menu_open = false;
                        st.hex_editing = false;
                        st.rgb_editing_chan = None;
                        ui.ctx().request_repaint();
                    }
                }
            }

            // --- Floating `My colors` Dropdown Menu ---
            if st.palette_menu_open {
                let mpos = Pos2::new(palette_btn_rect.min.x, palette_btn_rect.max.y + 4.0);
                let msize = Vec2::new(palette_btn_rect.width(), 32.0);
                let mr = Rect::from_min_size(mpos, msize);
                palette_menu_rect = mr;
                let _ = ui.interact(mr, egui::Id::NULL.with("ed_cap_cp_pal_menu_bg"), Sense::click_and_drag());
                let mbg = Color32::from_rgb(0x2B, 0x2B, 0x2E);
                ui.painter().rect_filled(
                    mr.expand(2.0),
                    CornerRadius::same(8),
                    Color32::from_rgba_unmultiplied(0, 0, 0, 72),
                );
                ui.painter().rect(
                    mr,
                    CornerRadius::same(6),
                    mbg,
                    Stroke::new(1.0, Color32::from_rgb(0x3D, 0x3D, 0x42)),
                    StrokeKind::Inside,
                );
                let rr = Rect::from_min_size(
                    Pos2::new(mr.min.x + 4.0, mr.min.y + 4.0),
                    Vec2::new(mr.width() - 8.0, 24.0),
                );
                let rresp = ui.interact(rr, egui::Id::NULL.with("ed_cap_cp_pal_my"), Sense::click());
                if rresp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                ui.painter().rect_filled(rr, CornerRadius::same(4), ctrl_bg);
                let cy = rr.center().y;
                let cx = rr.min.x + 10.0;
                let chk_st = Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN));
                ui.painter().line_segment([Pos2::new(cx - 2.8, cy + 0.2), Pos2::new(cx - 0.4, cy + 2.6)], chk_st);
                ui.painter().line_segment([Pos2::new(cx - 0.4, cy + 2.6), Pos2::new(cx + 3.4, cy - 2.2)], chk_st);
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new((rr.min.x + 22.0).round(), rr.center().y.round()),
                    "My colors",
                    11.0,
                    CtWeight::Regular,
                    Color32::WHITE,
                    ctrl_bg,
                );
                if rresp.clicked() {
                    st.palette_menu_open = false;
                }
            }
        });

    let pointer_pos = ui.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
    let over_popup = eyedropper_was_active
        || st.eyedropper_active
        || pointer_pos.is_some_and(|p| {
            pop_rect.contains(p)
                || anchor.contains(p)
                || mode_menu_rect.contains(p)
                || palette_menu_rect.contains(p)
        });

    if !eyedropper_was_active && !st.eyedropper_active {
        if ui.input(|i| i.key_pressed(egui::Key::Escape))
            && !st.hex_editing
            && st.rgb_editing_chan.is_none()
        {
            if st.mode_menu_open || st.palette_menu_open {
                st.mode_menu_open = false;
                st.palette_menu_open = false;
            } else {
                close = true;
            }
        }
        if ui.input(|i| i.pointer.any_pressed())
            && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
        {
            if st.mode_menu_open && !mode_menu_rect.contains(pos) && !mode_btn_rect.contains(pos) {
                st.mode_menu_open = false;
            }
            if st.palette_menu_open && !palette_menu_rect.contains(pos) && !palette_btn_rect.contains(pos) {
                st.palette_menu_open = false;
            }
            if !pop_rect.contains(pos)
                && !anchor.contains(pos)
                && !mode_menu_rect.contains(pos)
                && !palette_menu_rect.contains(pos)
            {
                close = true;
            }
        }
    }

    if close {
        st.mode_menu_open = false;
        st.palette_menu_open = false;
        st.eyedropper_active = false;
        st.hex_editing = false;
        st.rgb_editing_chan = None;
    }
    ui.ctx().data_mut(|d| d.insert_temp(state_id, st));
    (picked, close, over_popup)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capcut_my_colors_palette_has_all_81_swatches_and_hsv_roundtrips() {
        assert_eq!(CAPCUT_MY_COLORS_PALETTE.len(), 81);
        assert_eq!(CAPCUT_MY_COLORS_PALETTE[0], [0xFF, 0xFF, 0xFF, 0xFF]);
        assert_eq!(CAPCUT_MY_COLORS_PALETTE[4], [0x00, 0x00, 0x00, 0xFF]);
        assert_eq!(CAPCUT_MY_COLORS_PALETTE[80], [0x3E, 0x27, 0x00, 0xFF]);

        for &[r, g, b, _] in &CAPCUT_MY_COLORS_PALETTE {
            let (h, s, v) = rgb_to_hsv(r, g, b, 0.0);
            let [r2, g2, b2, a2] = hsv_to_rgba(h, s, v);
            assert_eq!(a2, 255);
            assert!((i16::from(r) - i16::from(r2)).abs() <= 1);
            assert!((i16::from(g) - i16::from(g2)).abs() <= 1);
            assert!((i16::from(b) - i16::from(b2)).abs() <= 1);
        }
        assert_eq!(parse_hex_color("3B3B3B"), Some([0x3B, 0x3B, 0x3B, 0xFF]));
        assert_eq!(parse_hex_color("#262626"), Some([0x26, 0x26, 0x26, 0xFF]));
        assert_eq!(parse_hex_color("f0a"), Some([0xFF, 0x00, 0xAA, 0xFF]));
    }
}
