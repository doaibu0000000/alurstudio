//! Native Windows DirectWrite (`IDWriteFactory2`, `DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC` +
//! `DWRITE_GRID_FIT_MODE_DISABLED`) crisp 2D-antialiased subpixel text cache for sidebar labels
//! and profile card text.
//! Matches CapCut Desktop 9.9's smooth, eye-friendly `QtTextRendering` (`QSGHiQSubPixelDistanceField`
//! + `DWrite.dll` on `B8G8R8A8_UNORM` D3D11 swapchain): unhinted vertical + horizontal 2D coverage
//! with pure 3x1 RGB subpixel blending in linear sRGB framebuffer space (`gamma = 1.0`, avoiding
//! dark-mode `gamma = 1.8` stroke bloom and legacy GDI's harsh bi-level contrast).

#[cfg(target_os = "windows")]
use std::collections::HashMap;

use eframe::egui::{self, Color32, Pos2, Rect, Vec2};
#[cfg(target_os = "windows")]
use eframe::egui::TextureHandle;

/// Hard upper bound on resident DirectWrite subpixel label GPU textures so long editing sessions
/// and 30/60fps timecode playback keep VRAM tightly bounded on 2 GB GPUs.
#[cfg(target_os = "windows")]
const MAX_CLEARTYPE_ENTRIES: usize = 768;

/// Font weight matching CapCut's REA-measured `QFont::weight` (`400` Regular, `500` Medium, `600` SemiBold, `700` Bold).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CtWeight {
    Regular,
    Medium,
    #[allow(dead_code)]
    SemiBold,
    Bold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum TextFill {
    Solid(Color32),
    UltraGradient,
    AiClipperGradient,
}

#[cfg(target_os = "windows")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LabelStyleKey {
    pixel_size_tenths: u16,
    weight: CtWeight,
    tabular_digits: bool,
    fill: TextFill,
    bg: Color32,
    bg_tag: u64,
}

#[cfg(target_os = "windows")]
#[inline]
fn hash_label_key(text: &str, style: LabelStyleKey) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    #[inline(always)]
    fn mix(h: &mut u64, bytes: &[u8]) {
        for &b in bytes {
            *h ^= u64::from(b);
            *h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    mix(&mut h, text.as_bytes());
    mix(&mut h, &[0xFF]);
    mix(&mut h, &style.pixel_size_tenths.to_le_bytes());
    mix(
        &mut h,
        &[match style.weight {
            CtWeight::Regular => 0,
            CtWeight::Medium => 1,
            CtWeight::SemiBold => 2,
            CtWeight::Bold => 3,
        }],
    );
    mix(&mut h, &[u8::from(style.tabular_digits)]);
    match style.fill {
        TextFill::Solid(c) => {
            mix(&mut h, &[1]);
            mix(&mut h, &c.to_array());
        }
        TextFill::UltraGradient => mix(&mut h, &[2]),
        TextFill::AiClipperGradient => mix(&mut h, &[3]),
    }
    mix(&mut h, &style.bg.to_array());
    mix(&mut h, &style.bg_tag.to_le_bytes());
    h
}

#[cfg(target_os = "windows")]
struct CachedLabel {
    texture: TextureHandle,
    logical_size: Vec2,
    /// Horizontal advance of the glyph run in logical pixels (for layout & centering).
    logical_advance: f32,
    /// Offset from glyph origin `(0, baseline)` to texture left-top in logical pixels.
    offset_from_baseline: Vec2,
    /// Cap height in logical pixels (used to visually center text cleanly regardless of descenders).
    cap_height_logical: f32,
}

#[cfg(target_os = "windows")]
struct CacheEntry {
    text: String,
    style: LabelStyleKey,
    label: CachedLabel,
    last_used: u64,
}

#[cfg(target_os = "windows")]
#[allow(clippy::large_enum_variant)]
enum CacheBucket {
    Single(CacheEntry),
    Multi(Vec<CacheEntry>),
}

#[cfg(target_os = "windows")]
impl CacheBucket {
    #[inline]
    fn touch_match(&mut self, text: &str, style: LabelStyleKey, stamp: u64) -> Option<usize> {
        match self {
            Self::Single(entry) => {
                if entry.style == style && entry.text == text {
                    entry.last_used = stamp;
                    Some(0)
                } else {
                    None
                }
            }
            Self::Multi(list) => {
                for (i, entry) in list.iter_mut().enumerate() {
                    if entry.style == style && entry.text == text {
                        entry.last_used = stamp;
                        return Some(i);
                    }
                }
                None
            }
        }
    }

    #[inline]
    fn get(&self, idx: usize) -> Option<&CachedLabel> {
        match self {
            Self::Single(entry) if idx == 0 => Some(&entry.label),
            Self::Single(_) => None,
            Self::Multi(list) => list.get(idx).map(|e| &e.label),
        }
    }

    fn push(&mut self, entry: CacheEntry) -> usize {
        match self {
            Self::Single(_) => {
                let placeholder = CacheBucket::Multi(Vec::with_capacity(2));
                let prev = std::mem::replace(self, placeholder);
                if let Self::Single(first) = prev
                    && let Self::Multi(list) = self
                {
                    list.push(first);
                    list.push(entry);
                    return 1;
                }
                0
            }
            Self::Multi(list) => {
                let idx = list.len();
                list.push(entry);
                idx
            }
        }
    }

    fn retain_entries(&mut self, mut pred: impl FnMut(&CacheEntry) -> bool) -> usize {
        match self {
            Self::Single(entry) => usize::from(pred(entry)),
            Self::Multi(list) => {
                list.retain(|e| pred(e));
                list.len()
            }
        }
    }
}

/// Caches pre-rendered DirectWrite subpixel label textures with zero-allocation hot lookups
/// and bounded LRU eviction so steady-state frames incur zero label heap allocations and
/// bounded VRAM usage.
#[derive(Default)]
pub struct ClearTypeTextCache {
    #[cfg(target_os = "windows")]
    scale_key: u32,
    #[cfg(target_os = "windows")]
    entries: HashMap<u64, CacheBucket>,
    #[cfg(target_os = "windows")]
    total_entries: usize,
    #[cfg(target_os = "windows")]
    access_gen: u64,
}

/// Pre-warms Windows DirectWrite COM factory & `Inter` font faces off the main thread at startup.
pub fn prewarm_directwrite() {
    #[cfg(target_os = "windows")]
    win_dwrite::prewarm();
}

impl ClearTypeTextCache {
    /// Drops all cached DirectWrite glyph textures (e.g. when returning from Editor to Home)
    /// so Editor-only labels do not remain resident in GPU/driver RAM while idle on Home.
    pub fn clear(&mut self) {
        #[cfg(target_os = "windows")]
        {
            self.entries.clear();
            self.total_entries = 0;
        }
    }

    /// Paints a smooth Medium-weight (`500`) left-centered label at `pos`.
    pub fn paint_left_center(
        &mut self,
        ui: &egui::Ui,
        pos: Pos2,
        text: &str,
        pixel_size: f32,
        fg: Color32,
        bg: Color32,
    ) {
        self.paint_left_center_w(ui, pos, text, pixel_size, CtWeight::Medium, fg, bg);
    }

    /// Paints a smooth left-centered label with explicit `weight` (`Regular` 400 or `Medium` 500).
    #[allow(clippy::too_many_arguments)]
    pub fn paint_left_center_w(
        &mut self,
        ui: &egui::Ui,
        pos: Pos2,
        text: &str,
        pixel_size: f32,
        weight: CtWeight,
        fg: Color32,
        bg: Color32,
    ) {
        self.paint_left_center_impl(ui, pos, text, pixel_size, weight, false, fg, bg);
    }

    /// Paints a smooth left-centered label with tabular equal-width ASCII digits (`0..9`),
    /// matching CapCut's non-jittering Player timecode (`ControlItem.qml`).
    #[allow(clippy::too_many_arguments)]
    pub fn paint_left_center_tabular_w(
        &mut self,
        ui: &egui::Ui,
        pos: Pos2,
        text: &str,
        pixel_size: f32,
        weight: CtWeight,
        fg: Color32,
        bg: Color32,
    ) {
        self.paint_left_center_impl(ui, pos, text, pixel_size, weight, true, fg, bg);
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_left_center_impl(
        &mut self,
        ui: &egui::Ui,
        pos: Pos2,
        text: &str,
        pixel_size: f32,
        weight: CtWeight,
        tabular_digits: bool,
        fg: Color32,
        bg: Color32,
    ) {
        #[cfg(target_os = "windows")]
        {
            if let Some(entry) = self.get_or_render_impl(
                ui.ctx(),
                text,
                pixel_size,
                weight,
                tabular_digits,
                TextFill::Solid(fg),
                bg,
            ) {
                let baseline_y = (pos.y + entry.cap_height_logical * 0.5).round();
                let left = (pos.x + entry.offset_from_baseline.x).round();
                let top = (baseline_y + entry.offset_from_baseline.y).round();
                let rect = Rect::from_min_size(Pos2::new(left, top), entry.logical_size);
                let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                ui.painter()
                    .image(entry.texture.id(), rect, uv, Color32::WHITE);
                return;
            }
        }
        #[cfg(not(target_os = "windows"))]
        let _ = (bg, tabular_digits);
        let family = match weight {
            CtWeight::Regular => crate::app::BODY_FONT_FAMILY,
            CtWeight::Medium => crate::app::MEDIUM_FONT_FAMILY,
            CtWeight::SemiBold | CtWeight::Bold => crate::app::HERO_FONT_FAMILY,
        };
        ui.painter().text(
            pos,
            egui::Align2::LEFT_CENTER,
            text,
            egui::FontId::new(pixel_size, egui::FontFamily::Name(family.into())),
            fg,
        );
    }

    /// Paints a smooth left-centered label whose DirectWrite ClearType subpixel antialiasing
    /// samples the exact per-pixel background color via `sample_bg(rel_x, rel_y)` (in coordinates
    /// relative to a container origin, with `pos_rel` giving `pos` relative to that container).
    /// Cached by `bg_tag` so gradient banners stay 100% seam-free on both idle and hover states.
    #[allow(clippy::too_many_arguments)]
    pub fn paint_left_center_w_bg_fn<F>(
        &mut self,
        ui: &egui::Ui,
        pos: Pos2,
        pos_rel: Pos2,
        text: &str,
        pixel_size: f32,
        weight: CtWeight,
        fg: Color32,
        tint_alpha: u8,
        bg_tag: u64,
        sample_bg: F,
    ) where
        F: Fn(f32, f32) -> Color32,
    {
        #[cfg(target_os = "windows")]
        {
            if let Some(entry) = self.get_or_render_bg_fn(
                ui.ctx(),
                text,
                pixel_size,
                weight,
                TextFill::Solid(fg),
                bg_tag,
                pos_rel,
                &sample_bg,
            ) {
                let baseline_y = (pos.y + entry.cap_height_logical * 0.5).round();
                let left = (pos.x + entry.offset_from_baseline.x).round();
                let top = (baseline_y + entry.offset_from_baseline.y).round();
                let rect = Rect::from_min_size(Pos2::new(left, top), entry.logical_size);
                let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                ui.painter().image(
                    entry.texture.id(),
                    rect,
                    uv,
                    Color32::from_rgba_unmultiplied(255, 255, 255, tint_alpha),
                );
                return;
            }
        }
        #[cfg(not(target_os = "windows"))]
        let _ = (pos_rel, bg_tag, sample_bg);
        let family = match weight {
            CtWeight::Regular => crate::app::BODY_FONT_FAMILY,
            CtWeight::Medium => crate::app::MEDIUM_FONT_FAMILY,
            CtWeight::SemiBold | CtWeight::Bold => crate::app::HERO_FONT_FAMILY,
        };
        let col = Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), tint_alpha);
        ui.painter().text(
            pos,
            egui::Align2::LEFT_CENTER,
            text,
            egui::FontId::new(pixel_size, egui::FontFamily::Name(family.into())),
            col,
        );
    }

    /// Paints a smooth left-centered label filled with CapCut Ultra's exact REA holographic gradient
    /// (`linear-gradient(99.15deg, #EFAEFF -2.85%, #43E0FF 43.26%, #43E0FF 76.45%, #A7FFA1 111.34%)`).
    #[allow(clippy::too_many_arguments)]
    pub fn paint_left_center_ultra(
        &mut self,
        ui: &egui::Ui,
        pos: Pos2,
        text: &str,
        pixel_size: f32,
        weight: CtWeight,
        bg: Color32,
    ) {
        #[cfg(target_os = "windows")]
        {
            if let Some(entry) = self.get_or_render(
                ui.ctx(),
                text,
                pixel_size,
                weight,
                TextFill::UltraGradient,
                bg,
            ) {
                let baseline_y = (pos.y + entry.cap_height_logical * 0.5).round();
                let left = (pos.x + entry.offset_from_baseline.x).round();
                let top = (baseline_y + entry.offset_from_baseline.y).round();
                let rect = Rect::from_min_size(Pos2::new(left, top), entry.logical_size);
                let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                ui.painter()
                    .image(entry.texture.id(), rect, uv, Color32::WHITE);
                return;
            }
        }
        #[cfg(not(target_os = "windows"))]
        let _ = bg;
        ui.painter().text(
            pos,
            egui::Align2::LEFT_CENTER,
            text,
            egui::FontId::new(pixel_size, egui::FontFamily::Name(crate::app::MEDIUM_FONT_FAMILY.into())),
            Color32::from_rgb(67, 224, 255),
        );
    }

    /// Paints a smooth left-centered label filled with CapCut 10.0 `AIClipperStatusBar.qml`
    /// `LVGradientText` horizontal 5-stop gradient (`#57D5FF` -> `#34DBF8` -> `#00E1EC` -> `#00E5DB` -> `#18E9C7`).
    /// Returns the logical horizontal advance of the rendered label.
    #[allow(clippy::too_many_arguments)]
    pub fn paint_left_center_ai_clipper(
        &mut self,
        ui: &egui::Ui,
        pos: Pos2,
        text: &str,
        pixel_size: f32,
        weight: CtWeight,
        bg: Color32,
    ) -> f32 {
        #[cfg(target_os = "windows")]
        {
            if let Some(entry) = self.get_or_render(
                ui.ctx(),
                text,
                pixel_size,
                weight,
                TextFill::AiClipperGradient,
                bg,
            ) {
                let baseline_y = (pos.y + entry.cap_height_logical * 0.5).round();
                let left = (pos.x + entry.offset_from_baseline.x).round();
                let top = (baseline_y + entry.offset_from_baseline.y).round();
                let rect = Rect::from_min_size(Pos2::new(left, top), entry.logical_size);
                let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                let adv = entry.logical_advance;
                ui.painter()
                    .image(entry.texture.id(), rect, uv, Color32::WHITE);
                return adv;
            }
        }
        #[cfg(not(target_os = "windows"))]
        let _ = bg;
        let galley = ui.painter().layout_no_wrap(
            text.to_owned(),
            egui::FontId::new(pixel_size, egui::FontFamily::Name(crate::app::MEDIUM_FONT_FAMILY.into())),
            Color32::from_rgb(0x00, 0xE1, 0xEC),
        );
        let adv = galley.size().x;
        ui.painter().text(
            pos,
            egui::Align2::LEFT_CENTER,
            text,
            egui::FontId::new(pixel_size, egui::FontFamily::Name(crate::app::MEDIUM_FONT_FAMILY.into())),
            Color32::from_rgb(0x00, 0xE1, 0xEC),
        );
        adv
    }

    /// Paints a smooth centered label at `center` whose DirectWrite ClearType subpixel antialiasing
    /// samples the exact per-pixel background color via `sample_bg(rel_x, rel_y)` relative to a
    /// container origin (with `center_rel` giving `center` relative to that container).
    #[allow(clippy::too_many_arguments)]
    pub fn paint_center_w_bg_fn<F>(
        &mut self,
        ui: &egui::Ui,
        center: Pos2,
        center_rel: Pos2,
        text: &str,
        pixel_size: f32,
        weight: CtWeight,
        fg: Color32,
        tint_alpha: u8,
        bg_tag: u64,
        sample_bg: F,
    ) where
        F: Fn(f32, f32) -> Color32,
    {
        #[cfg(target_os = "windows")]
        {
            if let Some(entry) = self.get_or_render_bg_fn(
                ui.ctx(),
                text,
                pixel_size,
                weight,
                TextFill::Solid(fg),
                bg_tag,
                center_rel,
                &sample_bg,
            ) {
                let origin_x = (center.x - entry.logical_advance * 0.5).round();
                let baseline_y = (center.y + entry.cap_height_logical * 0.5).round();
                let left = (origin_x + entry.offset_from_baseline.x).round();
                let top = (baseline_y + entry.offset_from_baseline.y).round();
                let rect = Rect::from_min_size(Pos2::new(left, top), entry.logical_size);
                let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                ui.painter().image(
                    entry.texture.id(),
                    rect,
                    uv,
                    Color32::from_rgba_unmultiplied(255, 255, 255, tint_alpha),
                );
                return;
            }
        }
        #[cfg(not(target_os = "windows"))]
        let _ = (center_rel, bg_tag, sample_bg);
        let family = match weight {
            CtWeight::Regular => crate::app::BODY_FONT_FAMILY,
            CtWeight::Medium => crate::app::MEDIUM_FONT_FAMILY,
            CtWeight::SemiBold | CtWeight::Bold => crate::app::HERO_FONT_FAMILY,
        };
        let col = Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), tint_alpha);
        ui.painter().text(
            center,
            egui::Align2::CENTER_CENTER,
            text,
            egui::FontId::new(pixel_size, egui::FontFamily::Name(family.into())),
            col,
        );
    }

    /// Paints a smooth centered label at `center` with explicit `weight`.
    #[allow(clippy::too_many_arguments)]
    pub fn paint_center_w(
        &mut self,
        ui: &egui::Ui,
        center: Pos2,
        text: &str,
        pixel_size: f32,
        weight: CtWeight,
        fg: Color32,
        bg: Color32,
    ) {
        self.paint_center_w_alpha(ui, center, text, pixel_size, weight, fg, bg, 255);
    }

    /// Paints a smooth centered label at `center` with explicit `weight` and uniform fade `alpha`
    /// (`0..=255`), reusing one cached subpixel texture across fade animations.
    #[allow(clippy::too_many_arguments)]
    pub fn paint_center_w_alpha(
        &mut self,
        ui: &egui::Ui,
        center: Pos2,
        text: &str,
        pixel_size: f32,
        weight: CtWeight,
        fg: Color32,
        bg: Color32,
        alpha: u8,
    ) {
        #[cfg(target_os = "windows")]
        {
            if let Some(entry) =
                self.get_or_render(ui.ctx(), text, pixel_size, weight, TextFill::Solid(fg), bg)
            {
                let origin_x = (center.x - entry.logical_advance * 0.5).round();
                let baseline_y = (center.y + entry.cap_height_logical * 0.5).round();
                let left = (origin_x + entry.offset_from_baseline.x).round();
                let top = (baseline_y + entry.offset_from_baseline.y).round();
                let rect = Rect::from_min_size(Pos2::new(left, top), entry.logical_size);
                let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                ui.painter().image(
                    entry.texture.id(),
                    rect,
                    uv,
                    Color32::from_white_alpha(alpha),
                );
                return;
            }
        }
        #[cfg(not(target_os = "windows"))]
        let _ = bg;
        let family = match weight {
            CtWeight::Regular => crate::app::BODY_FONT_FAMILY,
            CtWeight::Medium => crate::app::MEDIUM_FONT_FAMILY,
            CtWeight::SemiBold | CtWeight::Bold => crate::app::HERO_FONT_FAMILY,
        };
        let tinted_fg = Color32::from_rgba_unmultiplied(
            fg.r(),
            fg.g(),
            fg.b(),
            ((u16::from(fg.a()) * u16::from(alpha)) / 255) as u8,
        );
        ui.painter().text(
            center,
            egui::Align2::CENTER_CENTER,
            text,
            egui::FontId::new(pixel_size, egui::FontFamily::Name(family.into())),
            tinted_fg,
        );
    }

    /// Returns the logical advance width of a single-line label.
    pub fn measure_width(
        &mut self,
        ui: &egui::Ui,
        text: &str,
        pixel_size: f32,
        weight: CtWeight,
        fg: Color32,
        bg: Color32,
    ) -> f32 {
        self.measure_width_impl(ui, text, pixel_size, weight, false, fg, bg)
    }

    /// Returns the logical advance width of a single-line label rendered with tabular ASCII digits.
    pub fn measure_width_tabular(
        &mut self,
        ui: &egui::Ui,
        text: &str,
        pixel_size: f32,
        weight: CtWeight,
        fg: Color32,
        bg: Color32,
    ) -> f32 {
        self.measure_width_impl(ui, text, pixel_size, weight, true, fg, bg)
    }

    #[allow(clippy::too_many_arguments)]
    fn measure_width_impl(
        &mut self,
        ui: &egui::Ui,
        text: &str,
        pixel_size: f32,
        weight: CtWeight,
        tabular_digits: bool,
        fg: Color32,
        bg: Color32,
    ) -> f32 {
        #[cfg(target_os = "windows")]
        {
            if let Some(entry) = self.get_or_render_impl(
                ui.ctx(),
                text,
                pixel_size,
                weight,
                tabular_digits,
                TextFill::Solid(fg),
                bg,
            ) {
                return entry.logical_advance;
            }
        }
        let _ = (fg, bg, tabular_digits);
        let family = match weight {
            CtWeight::Regular => crate::app::BODY_FONT_FAMILY,
            CtWeight::Medium => crate::app::MEDIUM_FONT_FAMILY,
            CtWeight::SemiBold | CtWeight::Bold => crate::app::HERO_FONT_FAMILY,
        };
        let galley = ui.painter().layout_no_wrap(
            text.to_owned(),
            egui::FontId::new(pixel_size, egui::FontFamily::Name(family.into())),
            fg,
        );
        galley.size().x
    }

    /// Word-wraps `text` into smooth DirectWrite lines starting at `top_left` within `max_width`.
    #[allow(clippy::too_many_arguments)]
    pub fn paint_wrapped_top_left(
        &mut self,
        ui: &egui::Ui,
        top_left: Pos2,
        max_width: f32,
        line_height: f32,
        text: &str,
        pixel_size: f32,
        weight: CtWeight,
        fg: Color32,
        bg: Color32,
    ) {
        let mut lines: Vec<String> = Vec::new();
        let mut cur = String::new();
        for word in text.split_whitespace() {
            let candidate = if cur.is_empty() {
                word.to_owned()
            } else {
                format!("{cur} {word}")
            };
            let w = self.measure_width(ui, &candidate, pixel_size, weight, fg, bg);
            if !cur.is_empty() && w > max_width {
                lines.push(std::mem::take(&mut cur));
                cur.push_str(word);
            } else {
                cur = candidate;
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }

        for (idx, line) in lines.iter().enumerate() {
            let y_center = (top_left.y + line_height * 0.5 + (idx as f32) * line_height).round();
            self.paint_left_center_w(
                ui,
                Pos2::new(top_left.x.round(), y_center),
                line,
                pixel_size,
                weight,
                fg,
                bg,
            );
        }
    }

    #[cfg(target_os = "windows")]
    fn get_or_render(
        &mut self,
        ctx: &egui::Context,
        text: &str,
        pixel_size: f32,
        weight: CtWeight,
        fill: TextFill,
        bg: Color32,
    ) -> Option<&CachedLabel> {
        self.get_or_render_impl(ctx, text, pixel_size, weight, false, fill, bg)
    }

    #[cfg(target_os = "windows")]
    #[inline]
    fn next_gen(&mut self) -> u64 {
        self.access_gen = self.access_gen.wrapping_add(1);
        self.access_gen
    }

    #[cfg(target_os = "windows")]
    fn retain_all_entries(&mut self, mut pred: impl FnMut(&CacheEntry) -> bool) {
        let mut surviving = 0usize;
        self.entries.retain(|_, bucket| {
            let kept = bucket.retain_entries(&mut pred);
            surviving += kept;
            kept > 0
        });
        self.total_entries = surviving;
    }

    #[cfg(target_os = "windows")]
    fn evict_if_needed(&mut self, incoming_tabular: bool) {
        if self.total_entries < MAX_CLEARTYPE_ENTRIES {
            return;
        }
        // First purge ephemeral tabular timecode entries so live playback never evicts static UI labels.
        let mut tabular_count = 0usize;
        for bucket in self.entries.values() {
            match bucket {
                CacheBucket::Single(e) => {
                    if e.style.tabular_digits {
                        tabular_count += 1;
                    }
                }
                CacheBucket::Multi(list) => {
                    tabular_count += list.iter().filter(|e| e.style.tabular_digits).count();
                }
            }
        }
        if incoming_tabular || tabular_count > 128 {
            self.retain_all_entries(|e| !e.style.tabular_digits);
            if self.total_entries < MAX_CLEARTYPE_ENTRIES {
                return;
            }
        }

        // Still at cap: evict the oldest 25% of entries in O(N) via nth-element selection.
        let mut gens = Vec::with_capacity(self.total_entries);
        for bucket in self.entries.values() {
            match bucket {
                CacheBucket::Single(e) => gens.push(e.last_used),
                CacheBucket::Multi(list) => gens.extend(list.iter().map(|e| e.last_used)),
            }
        }
        if gens.is_empty() {
            self.total_entries = 0;
            return;
        }
        let evict_idx = (gens.len() / 4).clamp(1, gens.len() - 1);
        let (_, cutoff_ref, _) = gens.select_nth_unstable(evict_idx);
        let cutoff = *cutoff_ref;
        self.retain_all_entries(|e| e.last_used > cutoff);
    }

    #[cfg(target_os = "windows")]
    fn insert_entry(&mut self, hash: u64, entry: CacheEntry) -> Option<&CachedLabel> {
        self.evict_if_needed(entry.style.tabular_digits);
        let idx = match self.entries.entry(hash) {
            std::collections::hash_map::Entry::Occupied(mut occ) => occ.get_mut().push(entry),
            std::collections::hash_map::Entry::Vacant(vac) => {
                vac.insert(CacheBucket::Single(entry));
                0
            }
        };
        self.total_entries += 1;
        self.entries.get(&hash).and_then(|b| b.get(idx))
    }

    #[cfg(target_os = "windows")]
    #[allow(clippy::too_many_arguments)]
    fn get_or_render_impl(
        &mut self,
        ctx: &egui::Context,
        text: &str,
        pixel_size: f32,
        weight: CtWeight,
        tabular_digits: bool,
        fill: TextFill,
        bg: Color32,
    ) -> Option<&CachedLabel> {
        let ppp = ctx.pixels_per_point().max(0.5);
        let scale_key = (ppp * 100.0).round() as u32;
        if self.scale_key != scale_key {
            self.entries.clear();
            self.total_entries = 0;
            self.scale_key = scale_key;
        }
        // Quantize bg to even RGB steps so smooth gradient scrolling keeps cache tiny (<100 KB).
        let qbg = Color32::from_rgb(bg.r() & !1, bg.g() & !1, bg.b() & !1);
        let style = LabelStyleKey {
            pixel_size_tenths: (pixel_size * 10.0).round() as u16,
            weight,
            tabular_digits,
            fill,
            bg: qbg,
            bg_tag: 0,
        };
        let hash = hash_label_key(text, style);
        let stamp = self.next_gen();
        if let Some(hit_idx) = self
            .entries
            .get_mut(&hash)
            .and_then(|bucket| bucket.touch_match(text, style, stamp))
        {
            return self.entries.get(&hash).and_then(|b| b.get(hit_idx));
        }

        let rendered = win_dwrite::rasterize_dwrite_label(
            text,
            pixel_size,
            weight,
            tabular_digits,
            ppp,
            fill,
            Pos2::ZERO,
            &|_, _| qbg,
        )?;
        let tex_id = format!("dw_lbl_{hash:016x}_{stamp}");
        let texture = ctx.load_texture(tex_id, rendered.image, egui::TextureOptions::NEAREST);
        self.insert_entry(
            hash,
            CacheEntry {
                text: text.to_owned(),
                style,
                label: CachedLabel {
                    texture,
                    logical_size: Vec2::new(
                        rendered.phys_w as f32 / ppp,
                        rendered.phys_h as f32 / ppp,
                    ),
                    logical_advance: rendered.advance_logical,
                    offset_from_baseline: Vec2::new(
                        rendered.bounds_left_px as f32 / ppp,
                        rendered.bounds_top_px as f32 / ppp,
                    ),
                    cap_height_logical: rendered.cap_height_logical,
                },
                last_used: stamp,
            },
        )
    }

    #[cfg(target_os = "windows")]
    #[allow(clippy::too_many_arguments)]
    fn get_or_render_bg_fn(
        &mut self,
        ctx: &egui::Context,
        text: &str,
        pixel_size: f32,
        weight: CtWeight,
        fill: TextFill,
        bg_tag: u64,
        pos_rel: Pos2,
        sample_bg: &dyn Fn(f32, f32) -> Color32,
    ) -> Option<&CachedLabel> {
        let ppp = ctx.pixels_per_point().max(0.5);
        let scale_key = (ppp * 100.0).round() as u32;
        if self.scale_key != scale_key {
            self.entries.clear();
            self.total_entries = 0;
            self.scale_key = scale_key;
        }
        let style = LabelStyleKey {
            pixel_size_tenths: (pixel_size * 10.0).round() as u16,
            weight,
            tabular_digits: false,
            fill,
            bg: Color32::TRANSPARENT,
            bg_tag: bg_tag.max(1),
        };
        let hash = hash_label_key(text, style);
        let stamp = self.next_gen();
        if let Some(hit_idx) = self
            .entries
            .get_mut(&hash)
            .and_then(|bucket| bucket.touch_match(text, style, stamp))
        {
            return self.entries.get(&hash).and_then(|b| b.get(hit_idx));
        }

        let rendered = win_dwrite::rasterize_dwrite_label(
            text,
            pixel_size,
            weight,
            false,
            ppp,
            fill,
            pos_rel,
            sample_bg,
        )?;
        let tex_id = format!("dw_bgfn_{hash:016x}_{stamp}");
        let texture = ctx.load_texture(tex_id, rendered.image, egui::TextureOptions::NEAREST);
        self.insert_entry(
            hash,
            CacheEntry {
                text: text.to_owned(),
                style,
                label: CachedLabel {
                    texture,
                    logical_size: Vec2::new(
                        rendered.phys_w as f32 / ppp,
                        rendered.phys_h as f32 / ppp,
                    ),
                    logical_advance: rendered.advance_logical,
                    offset_from_baseline: Vec2::new(
                        rendered.bounds_left_px as f32 / ppp,
                        rendered.bounds_top_px as f32 / ppp,
                    ),
                    cap_height_logical: rendered.cap_height_logical,
                },
                last_used: stamp,
            },
        )
    }
}

#[cfg(target_os = "windows")]
mod win_dwrite {
    use std::ffi::{c_void, OsStr};
    use std::os::windows::ffi::OsStrExt;
    use std::sync::OnceLock;

    use eframe::egui::{Color32, ColorImage, Pos2};

    use super::{CtWeight, TextFill};

    /// Evaluates CapCut Ultra's exact REA `scrollTextColor` gradient:
    /// `linear-gradient(99.15deg, #EFAEFF -2.85%, #43E0FF 43.26%, #43E0FF 76.45%, #A7FFA1 111.34%)`.
    #[inline]
    fn sample_ultra_text_gradient(x: usize, y: usize, w: usize, h: usize) -> Color32 {
        // CSS 99.15deg direction vector: (sin 99.15°, -cos 99.15°) = (0.9873, +0.1590)
        const DX: f32 = 0.9873;
        const DY: f32 = 0.1590;
        let wf = (w.max(1) as f32) - 1.0;
        let hf = (h.max(1) as f32) - 1.0;
        let denom = (DX * wf + DY * hf).max(1.0);
        let t = (DX * (x as f32) + DY * (y as f32)) / denom;

        const STOPS: [(f32, [f32; 3]); 4] = [
            (-0.0285, [239.0, 174.0, 255.0]), // #EFAEFF
            (0.4326, [67.0, 224.0, 255.0]),   // #43E0FF
            (0.7645, [67.0, 224.0, 255.0]),   // #43E0FF
            (1.1134, [167.0, 255.0, 161.0]),  // #A7FFA1
        ];
        if t <= STOPS[0].0 {
            let c = STOPS[0].1;
            return Color32::from_rgb(c[0] as u8, c[1] as u8, c[2] as u8);
        }
        for pair in STOPS.windows(2) {
            let (t0, c0) = pair[0];
            let (t1, c1) = pair[1];
            if t <= t1 {
                let f = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
                return Color32::from_rgb(
                    (c0[0] + (c1[0] - c0[0]) * f).round() as u8,
                    (c0[1] + (c1[1] - c0[1]) * f).round() as u8,
                    (c0[2] + (c1[2] - c0[2]) * f).round() as u8,
                );
            }
        }
        let c = STOPS[STOPS.len() - 1].1;
        Color32::from_rgb(c[0] as u8, c[1] as u8, c[2] as u8)
    }

    /// Evaluates CapCut 10.0 `AIClipperStatusBar.qml:237-245` `LVGradientText` horizontal gradient:
    /// `#57D5FF` (0.00) -> `#34DBF8` (0.25) -> `#00E1EC` (0.50) -> `#00E5DB` (0.75) -> `#18E9C7` (1.00).
    #[inline]
    fn sample_ai_clipper_text_gradient(x: usize, w: usize) -> Color32 {
        let wf = (w.max(1) as f32) - 1.0;
        let t = if wf > 0.0 {
            (x as f32 / wf).clamp(0.0, 1.0)
        } else {
            0.0
        };
        const STOPS: [(f32, [f32; 3]); 5] = [
            (0.00, [0x57 as f32, 0xD5 as f32, 0xFF as f32]), // #57D5FF
            (0.25, [0x34 as f32, 0xDB as f32, 0xF8 as f32]), // #34DBF8
            (0.50, [0x00 as f32, 0xE1 as f32, 0xEC as f32]), // #00E1EC
            (0.75, [0x00 as f32, 0xE5 as f32, 0xDB as f32]), // #00E5DB
            (1.00, [0x18 as f32, 0xE9 as f32, 0xC7 as f32]), // #18E9C7
        ];
        for pair in STOPS.windows(2) {
            let (t0, c0) = pair[0];
            let (t1, c1) = pair[1];
            if t <= t1 {
                let f = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
                return Color32::from_rgb(
                    (c0[0] + (c1[0] - c0[0]) * f).round() as u8,
                    (c0[1] + (c1[1] - c0[1]) * f).round() as u8,
                    (c0[2] + (c1[2] - c0[2]) * f).round() as u8,
                );
            }
        }
        let c = STOPS[STOPS.len() - 1].1;
        Color32::from_rgb(c[0] as u8, c[1] as u8, c[2] as u8)
    }

    static INTER_REGULAR_TTF: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
    static INTER_MEDIUM_TTF: &[u8] = include_bytes!("../assets/fonts/Inter-Medium.ttf");
    static INTER_SEMIBOLD_TTF: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");
    static FONTS_REGISTERED: OnceLock<(bool, bool, bool)> = OnceLock::new();

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    // IID_IDWriteFactory: {b859ee5a-d838-4b5b-a2e8-1adc7d93db48}
    const IID_IDWRITE_FACTORY: Guid = Guid {
        data1: 0xb859_ee5a,
        data2: 0xd838,
        data3: 0x4b5b,
        data4: [0xa2, 0xe8, 0x1a, 0xdc, 0x7d, 0x93, 0xdb, 0x48],
    };

    // IID_IDWriteFactory2: {0439fc60-ca44-4994-8dee-3a9af7b732ec} (Windows 8.1+ / Win10 / Win11)
    const IID_IDWRITE_FACTORY2: Guid = Guid {
        data1: 0x0439_fc60,
        data2: 0xca44,
        data3: 0x4994,
        data4: [0x8d, 0xee, 0x3a, 0x9a, 0xf7, 0xb7, 0x32, 0xec],
    };

    #[repr(C)]
    struct DWriteMatrix {
        m11: f32,
        m12: f32,
        m21: f32,
        m22: f32,
        dx: f32,
        dy: f32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct RectWin {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct DWriteFontMetrics {
        design_units_per_em: u16,
        ascent: u16,
        descent: u16,
        line_gap: i16,
        cap_height: u16,
        x_height: u16,
        underline_position: i16,
        underline_thickness: u16,
        strikethrough_position: i16,
        strikethrough_thickness: u16,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct DWriteGlyphMetrics {
        left_side_bearing: i32,
        advance_width: u32,
        right_side_bearing: i32,
        top_side_bearing: i32,
        advance_height: u32,
        bottom_side_bearing: i32,
        vertical_origin_y: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct DWriteGlyphOffset {
        advance_offset: f32,
        ascender_offset: f32,
    }

    #[repr(C)]
    struct DWriteGlyphRun {
        font_face: *mut c_void,
        font_em_size: f32,
        glyph_count: u32,
        glyph_indices: *const u16,
        glyph_advances: *const f32,
        glyph_offsets: *const DWriteGlyphOffset,
        is_sideways: i32,
        bidi_level: u32,
    }

    #[link(name = "dwrite")]
    unsafe extern "system" {
        fn DWriteCreateFactory(
            factory_type: u32,
            iid: *const Guid,
            factory: *mut *mut c_void,
        ) -> i32;
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn AddFontMemResourceEx(
            p_file_view: *const u8,
            cj_size: u32,
            pv_resrved: *const c_void,
            p_num_fonts: *mut u32,
        ) -> isize;
        fn CreateCompatibleDC(hdc: isize) -> isize;
        fn DeleteDC(hdc: isize) -> i32;
        fn SelectObject(hdc: isize, h: isize) -> isize;
        fn DeleteObject(ho: isize) -> i32;
        fn CreateFontW(
            c_height: i32,
            c_width: i32,
            c_escapement: i32,
            c_orientation: i32,
            c_weight: i32,
            b_italic: u32,
            b_underline: u32,
            b_strike_out: u32,
            i_char_set: u32,
            i_out_precision: u32,
            i_clip_precision: u32,
            i_quality: u32,
            i_pitch_and_family: u32,
            psz_face_name: *const u16,
        ) -> isize;
    }

    #[inline]
    unsafe fn com_vtable_fn(obj: *mut c_void, slot: usize) -> *const c_void {
        unsafe {
            let vtbl = *(obj as *const *const *const c_void);
            *vtbl.add(slot)
        }
    }

    #[inline]
    unsafe fn com_release(obj: *mut c_void) {
        if !obj.is_null() {
            unsafe {
                let f: extern "system" fn(*mut c_void) -> u32 =
                    std::mem::transmute(com_vtable_fn(obj, 2));
                f(obj);
            }
        }
    }

    fn ensure_inter_fonts_registered() -> (bool, bool, bool) {
        *FONTS_REGISTERED.get_or_init(|| {
            let register = |bytes: &'static [u8]| -> bool {
                let mut count: u32 = 0;
                // SAFETY: `bytes` is `'static`; font registration lives for process duration.
                let handle = unsafe {
                    AddFontMemResourceEx(
                        bytes.as_ptr(),
                        bytes.len() as u32,
                        std::ptr::null(),
                        &mut count,
                    )
                };
                handle != 0 && count > 0
            };
            (
                register(INTER_REGULAR_TTF),
                register(INTER_MEDIUM_TTF),
                register(INTER_SEMIBOLD_TTF),
            )
        })
    }

    fn encode_wide_nul(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    /// Blends `fg` over `bg` in linear framebuffer byte space (`gamma = 1.0`), matching
    /// CapCut's Qt6 `QSGHiQSubPixelDistanceFieldTextMaterial` dual-source blend on
    /// `DXGI_FORMAT_B8G8R8A8_UNORM` without dark-mode white-stroke bloom.
    #[inline]
    fn qt_srgb_subpixel_blend(bg: u8, fg: u8, alpha: f32) -> u8 {
        let a = alpha.clamp(0.0, 1.0);
        (bg as f32 + (fg as f32 - bg as f32) * a).round() as u8
    }

    pub struct RasterizedLabel {
        pub image: ColorImage,
        pub phys_w: usize,
        pub phys_h: usize,
        pub advance_logical: f32,
        pub bounds_left_px: i32,
        pub bounds_top_px: i32,
        pub cap_height_logical: f32,
    }

    struct DWriteCachedFace {
        face: *mut c_void,
        metrics: DWriteFontMetrics,
    }

    struct DWriteCachedResources {
        factory: *mut c_void,
        has_factory2: bool,
        regular: Option<DWriteCachedFace>,
        medium: Option<DWriteCachedFace>,
        bold: Option<DWriteCachedFace>,
    }

    // SAFETY: `IDWriteFactory2` (shared) and `IDWriteFontFace` are immutable, free-threaded COM
    // objects valid for process lifetime per Microsoft DirectWrite thread-safety specification.
    unsafe impl Send for DWriteCachedResources {}
    unsafe impl Sync for DWriteCachedResources {}

    static DWRITE_CACHE: OnceLock<Option<DWriteCachedResources>> = OnceLock::new();

    unsafe fn create_cached_face(
        factory: *mut c_void,
        gdi_interop: *mut c_void,
        face_str: &str,
        gdi_weight: i32,
        simulate_bold: bool,
    ) -> Option<DWriteCachedFace> {
        const DEFAULT_CHARSET: u32 = 1;
        let face_w = encode_wide_nul(face_str);
        unsafe {
            let dc = CreateCompatibleDC(0);
            let hfont = CreateFontW(
                -16,
                0,
                0,
                0,
                gdi_weight,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                0,
                0,
                0,
                0,
                face_w.as_ptr(),
            );
            if dc == 0 || hfont == 0 {
                if hfont != 0 {
                    DeleteObject(hfont);
                }
                if dc != 0 {
                    DeleteDC(dc);
                }
                return None;
            }
            let old_font = SelectObject(dc, hfont);
            let create_ff: extern "system" fn(*mut c_void, isize, *mut *mut c_void) -> i32 =
                std::mem::transmute(com_vtable_fn(gdi_interop, 6));
            let mut font_face: *mut c_void = std::ptr::null_mut();
            let hr_ff = create_ff(gdi_interop, dc, &mut font_face);
            SelectObject(dc, old_font);
            DeleteObject(hfont);
            DeleteDC(dc);
            if hr_ff < 0 || font_face.is_null() {
                return None;
            }

            if simulate_bold {
                const DWRITE_FONT_SIMULATIONS_BOLD: u32 = 1;
                let get_type: extern "system" fn(*mut c_void) -> u32 =
                    std::mem::transmute(com_vtable_fn(font_face, 3));
                let get_files: extern "system" fn(*mut c_void, *mut u32, *mut *mut c_void) -> i32 =
                    std::mem::transmute(com_vtable_fn(font_face, 4));
                let get_index: extern "system" fn(*mut c_void) -> u32 =
                    std::mem::transmute(com_vtable_fn(font_face, 5));
                let create_font_face: extern "system" fn(
                    *mut c_void,
                    u32,
                    u32,
                    *const *mut c_void,
                    u32,
                    u32,
                    *mut *mut c_void,
                ) -> i32 = std::mem::transmute(com_vtable_fn(factory, 9));

                let mut num_files: u32 = 0;
                if get_files(font_face, &mut num_files, std::ptr::null_mut()) >= 0
                    && num_files > 0
                    && num_files <= 8
                {
                    let mut files = vec![std::ptr::null_mut::<c_void>(); num_files as usize];
                    if get_files(font_face, &mut num_files, files.as_mut_ptr()) >= 0 {
                        let ff_type = get_type(font_face);
                        let ff_index = get_index(font_face);
                        let mut bold_face: *mut c_void = std::ptr::null_mut();
                        if create_font_face(
                            factory,
                            ff_type,
                            num_files,
                            files.as_ptr(),
                            ff_index,
                            DWRITE_FONT_SIMULATIONS_BOLD,
                            &mut bold_face,
                        ) >= 0
                            && !bold_face.is_null()
                        {
                            com_release(font_face);
                            font_face = bold_face;
                        }
                    }
                    for f in files {
                        com_release(f);
                    }
                }
            }

            let get_metrics: extern "system" fn(*mut c_void, *mut DWriteFontMetrics) =
                std::mem::transmute(com_vtable_fn(font_face, 8));
            let mut metrics = DWriteFontMetrics::default();
            get_metrics(font_face, &mut metrics);
            Some(DWriteCachedFace {
                face: font_face,
                metrics,
            })
        }
    }

    fn cached_dwrite_resources() -> Option<&'static DWriteCachedResources> {
        DWRITE_CACHE
            .get_or_init(|| {
                let (_, has_med, has_semi) = ensure_inter_fonts_registered();
                const DWRITE_FACTORY_TYPE_SHARED: u32 = 0;
                unsafe {
                    let mut factory: *mut c_void = std::ptr::null_mut();
                    let mut has_factory2 = true;
                    if DWriteCreateFactory(
                        DWRITE_FACTORY_TYPE_SHARED,
                        &IID_IDWRITE_FACTORY2,
                        &mut factory,
                    ) < 0
                        || factory.is_null()
                    {
                        has_factory2 = false;
                        if DWriteCreateFactory(
                            DWRITE_FACTORY_TYPE_SHARED,
                            &IID_IDWRITE_FACTORY,
                            &mut factory,
                        ) < 0
                            || factory.is_null()
                        {
                            return None;
                        }
                    }

                    let get_gdi_interop: extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 =
                        std::mem::transmute(com_vtable_fn(factory, 17));
                    let mut gdi_interop: *mut c_void = std::ptr::null_mut();
                    if get_gdi_interop(factory, &mut gdi_interop) < 0 || gdi_interop.is_null() {
                        com_release(factory);
                        return None;
                    }

                    let regular = create_cached_face(
                        factory,
                        gdi_interop,
                        if has_med { "Inter Medium" } else { "Segoe UI" },
                        500,
                        false,
                    );
                    let medium = create_cached_face(
                        factory,
                        gdi_interop,
                        if has_semi { "Inter SemiBold" } else { "Segoe UI Semibold" },
                        600,
                        false,
                    );
                    let bold = create_cached_face(
                        factory,
                        gdi_interop,
                        if has_semi { "Inter SemiBold" } else { "Segoe UI" },
                        if has_semi { 600 } else { 700 },
                        has_semi,
                    );
                    com_release(gdi_interop);
                    Some(DWriteCachedResources {
                        factory,
                        has_factory2,
                        regular,
                        medium,
                        bold,
                    })
                }
            })
            .as_ref()
    }

    /// Pre-warms DirectWrite COM factory and `Inter` font faces on a background thread at process
    /// launch so Frame 1 label rasterization incurs zero DLL load or GDI font-face creation stall.
    pub fn prewarm() {
        let _ = cached_dwrite_resources();
    }

    #[allow(clippy::too_many_arguments)]
    pub fn rasterize_dwrite_label(
        text: &str,
        pixel_size: f32,
        weight: CtWeight,
        tabular_digits: bool,
        ppp: f32,
        fill: TextFill,
        pos_rel: Pos2,
        sample_bg: &dyn Fn(f32, f32) -> Color32,
    ) -> Option<RasterizedLabel> {
        let codepoints: Vec<u32> = text.chars().map(|c| c as u32).collect();
        if codepoints.is_empty() {
            return None;
        }
        let cached = cached_dwrite_resources()?;
        let face_entry = match weight {
            CtWeight::Regular => cached.regular.as_ref(),
            CtWeight::Medium | CtWeight::SemiBold => cached.medium.as_ref(),
            CtWeight::Bold => cached.bold.as_ref(),
        }?;
        let factory = cached.factory;
        let has_factory2 = cached.has_factory2;
        let font_face = face_entry.face;
        let fm = &face_entry.metrics;

        // Scale Inter (capHeight 0.728 em) to match CapCut's REA-measured capHeight (0.705 em).
        const CAP_HEIGHT_MATCH_SCALE: f32 = 0.705 / 0.728;
        let em_size = (pixel_size * CAP_HEIGHT_MATCH_SCALE).max(6.0);

        const DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC: u32 = 5;
        const DWRITE_MEASURING_MODE_NATURAL: u32 = 0;
        const DWRITE_GRID_FIT_MODE_DISABLED: u32 = 1;
        const DWRITE_TEXT_ANTIALIAS_MODE_CLEARTYPE: u32 = 0;
        const DWRITE_TEXTURE_CLEARTYPE_3X1: u32 = 1;

        // SAFETY: `factory` and `font_face` are process-lifetime cached COM pointers; only the
        // per-call `analysis` COM interface is released on exit.
        unsafe {
            let upem = (fm.design_units_per_em as f32).max(1.0);
            let scale_em = em_size / upem;
            let cap_height_logical = fm.cap_height as f32 * scale_em;

            // IDWriteFontFace::GetGlyphIndices (slot 11)
            let get_indices: extern "system" fn(*mut c_void, *const u32, u32, *mut u16) -> i32 =
                std::mem::transmute(com_vtable_fn(font_face, 11));
            let mut glyph_indices = vec![0u16; codepoints.len()];
            if get_indices(
                font_face,
                codepoints.as_ptr(),
                codepoints.len() as u32,
                glyph_indices.as_mut_ptr(),
            ) < 0
            {
                return None;
            }

            // IDWriteFontFace::GetDesignGlyphMetrics (slot 10)
            let get_gmetrics: extern "system" fn(
                *mut c_void,
                *const u16,
                u32,
                *mut DWriteGlyphMetrics,
                i32,
            ) -> i32 = std::mem::transmute(com_vtable_fn(font_face, 10));
            let mut gmetrics = vec![DWriteGlyphMetrics::default(); glyph_indices.len()];
            if get_gmetrics(
                font_face,
                glyph_indices.as_ptr(),
                glyph_indices.len() as u32,
                gmetrics.as_mut_ptr(),
                0,
            ) < 0
            {
                return None;
            }

            let mut advances: Vec<f32> = gmetrics
                .iter()
                .map(|m| m.advance_width as f32 * scale_em)
                .collect();
            let mut offsets: Vec<DWriteGlyphOffset> = Vec::new();
            if tabular_digits {
                let zero_cp = '0' as u32;
                let mut zero_glyph: u16 = 0;
                let mut zero_metrics = DWriteGlyphMetrics::default();
                if get_indices(font_face, &zero_cp, 1, &mut zero_glyph) >= 0
                    && get_gmetrics(font_face, &zero_glyph, 1, &mut zero_metrics, 0) >= 0
                    && zero_metrics.advance_width > 0
                {
                    let tab_adv = zero_metrics.advance_width as f32 * scale_em;
                    offsets.resize(glyph_indices.len(), DWriteGlyphOffset::default());
                    for (idx, (&cp, adv)) in codepoints.iter().zip(advances.iter_mut()).enumerate()
                    {
                        if ('0' as u32..='9' as u32).contains(&cp) {
                            let own_adv = *adv;
                            *adv = tab_adv;
                            offsets[idx].advance_offset = (tab_adv - own_adv) * 0.5;
                        }
                    }
                }
            }
            let advance_logical: f32 = advances.iter().sum();

            let run = DWriteGlyphRun {
                font_face,
                font_em_size: em_size,
                glyph_count: glyph_indices.len() as u32,
                glyph_indices: glyph_indices.as_ptr(),
                glyph_advances: advances.as_ptr(),
                glyph_offsets: if offsets.is_empty() {
                    std::ptr::null()
                } else {
                    offsets.as_ptr()
                },
                is_sideways: 0,
                bidi_level: 0,
            };

            let mut analysis: *mut c_void = std::ptr::null_mut();
            let hr_an = if has_factory2 {
                // IDWriteFactory2::CreateGlyphRunAnalysis (slot 30) with DWRITE_GRID_FIT_MODE_DISABLED
                // disables TrueType Y-hinting so Inter renders with the same smooth, unhinted 2D
                // vertical & horizontal subpixel antialiasing as CapCut's Qt6 SDF renderer.
                let transform = DWriteMatrix {
                    m11: ppp,
                    m12: 0.0,
                    m21: 0.0,
                    m22: ppp,
                    dx: 0.0,
                    dy: 0.0,
                };
                let create_analysis2: extern "system" fn(
                    *mut c_void,
                    *const DWriteGlyphRun,
                    *const DWriteMatrix,
                    u32,
                    u32,
                    u32,
                    u32,
                    f32,
                    f32,
                    *mut *mut c_void,
                ) -> i32 = std::mem::transmute(com_vtable_fn(factory, 30));
                create_analysis2(
                    factory,
                    &run,
                    &transform,
                    DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC,
                    DWRITE_MEASURING_MODE_NATURAL,
                    DWRITE_GRID_FIT_MODE_DISABLED,
                    DWRITE_TEXT_ANTIALIAS_MODE_CLEARTYPE,
                    0.0,
                    0.0,
                    &mut analysis,
                )
            } else {
                // IDWriteFactory::CreateGlyphRunAnalysis (slot 23) fallback
                let create_analysis: extern "system" fn(
                    *mut c_void,
                    *const DWriteGlyphRun,
                    f32,
                    *const c_void,
                    u32,
                    u32,
                    f32,
                    f32,
                    *mut *mut c_void,
                ) -> i32 = std::mem::transmute(com_vtable_fn(factory, 23));
                create_analysis(
                    factory,
                    &run,
                    ppp,
                    std::ptr::null(),
                    DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC,
                    DWRITE_MEASURING_MODE_NATURAL,
                    0.0,
                    0.0,
                    &mut analysis,
                )
            };

            if hr_an < 0 || analysis.is_null() {
                return None;
            }

            // IDWriteGlyphRunAnalysis::GetAlphaTextureBounds (slot 3)
            let get_bounds: extern "system" fn(*mut c_void, u32, *mut RectWin) -> i32 =
                std::mem::transmute(com_vtable_fn(analysis, 3));
            let mut bounds = RectWin::default();
            let hr_b = get_bounds(analysis, DWRITE_TEXTURE_CLEARTYPE_3X1, &mut bounds);
            let w = (bounds.right - bounds.left).max(0) as usize;
            let h = (bounds.bottom - bounds.top).max(0) as usize;
            if hr_b < 0 || w == 0 || h == 0 {
                com_release(analysis);
                return None;
            }

            // IDWriteGlyphRunAnalysis::CreateAlphaTexture (slot 4)
            let create_tex: extern "system" fn(
                *mut c_void,
                u32,
                *const RectWin,
                *mut u8,
                u32,
            ) -> i32 = std::mem::transmute(com_vtable_fn(analysis, 4));
            let mut alpha_rgb = vec![0u8; w * h * 3];
            let hr_t = create_tex(
                analysis,
                DWRITE_TEXTURE_CLEARTYPE_3X1,
                &bounds,
                alpha_rgb.as_mut_ptr(),
                alpha_rgb.len() as u32,
            );
            com_release(analysis);

            if hr_t < 0 {
                return None;
            }

            // Matches CapCut's Qt6 `QSGHiQSubPixelDistanceFieldTextMaterial` RGB fringe balance
            // (`avgFringe` ~62–67 on solid Medium labels, reduced to 0.30 on saturated multi-hue
            // Ultra gradient text so `#EFAEFF -> #43E0FF -> #A7FFA1` stays pure without brown edges).
            let subpixel_fringe_level: f32 = match fill {
                TextFill::Solid(_) => 0.85,
                TextFill::UltraGradient | TextFill::AiClipperGradient => 0.30,
            };
            let baseline_rel_y = (pos_rel.y + cap_height_logical * 0.5).round();
            let left_rel = (pos_rel.x + bounds.left as f32 / ppp).round();
            let top_rel = (baseline_rel_y + bounds.top as f32 / ppp).round();
            let mut rgba = Vec::with_capacity(w * h * 4);
            for (idx, triple) in alpha_rgb.chunks_exact(3).enumerate() {
                let ar_u = triple[0];
                let ag_u = triple[1];
                let ab_u = triple[2];
                if ar_u == 0 && ag_u == 0 && ab_u == 0 {
                    rgba.extend_from_slice(&[0, 0, 0, 0]);
                } else {
                    let px_x = idx % w;
                    let px_y = idx / w;
                    let fg = match fill {
                        TextFill::Solid(c) => c,
                        TextFill::UltraGradient => sample_ultra_text_gradient(px_x, px_y, w, h),
                        TextFill::AiClipperGradient => sample_ai_clipper_text_gradient(px_x, w),
                    };
                    let bg = sample_bg(
                        left_rel + (px_x as f32 + 0.5) / ppp,
                        top_rel + (px_y as f32 + 0.5) / ppp,
                    );
                    let ar = ar_u as f32 / 255.0;
                    let ag = ag_u as f32 / 255.0;
                    let ab = ab_u as f32 / 255.0;
                    let lum = (ar + ag + ab) / 3.0;
                    let cr = lum + (ar - lum) * subpixel_fringe_level;
                    let cg = lum + (ag - lum) * subpixel_fringe_level;
                    let cb = lum + (ab - lum) * subpixel_fringe_level;
                    let r = qt_srgb_subpixel_blend(bg.r(), fg.r(), cr);
                    let g = qt_srgb_subpixel_blend(bg.g(), fg.g(), cg);
                    let b = qt_srgb_subpixel_blend(bg.b(), fg.b(), cb);
                    rgba.extend_from_slice(&[r, g, b, 255]);
                }
            }

            Some(RasterizedLabel {
                image: ColorImage::from_rgba_unmultiplied([w, h], &rgba),
                phys_w: w,
                phys_h: h,
                advance_logical,
                bounds_left_px: bounds.left,
                bounds_top_px: bounds.top,
                cap_height_logical,
            })
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn directwrite_natural_symmetric_renders_smooth_balanced_subpixel_labels() {
            let bg = Color32::from_rgb(22, 39, 41);
            for (weight, text, sz, fg) in [
                (CtWeight::Medium, "Templates", 12.0, Color32::from_rgb(204, 204, 204)),
                (CtWeight::Medium, "Pendukung", 12.0, Color32::WHITE),
                (
                    CtWeight::Regular,
                    "Gratis selamanya. Dukunganmu",
                    10.0,
                    Color32::from_rgb(148, 148, 148),
                ),
            ] {
                let res = rasterize_dwrite_label(
                    text,
                    sz,
                    weight,
                    false,
                    1.0,
                    TextFill::Solid(fg),
                    Pos2::ZERO,
                    &|_, _| bg,
                )
                .expect("DirectWrite NATURAL_SYMMETRIC should rasterize");
                assert!(res.phys_w >= 45);
                assert!(res.phys_h >= 7 && res.phys_h <= 16);
                assert!(res.advance_logical > 45.0);

                let pixels = res.image.pixels();
                let opaque_cnt = pixels.iter().filter(|p| p.a() == 255).count();
                let subpixel_cnt = pixels
                    .iter()
                    .filter(|p| p.a() == 255 && p.r().abs_diff(p.b()) >= 6)
                    .count();
                assert!(opaque_cnt > 80);
                assert!(subpixel_cnt > 15, "expected DirectWrite subpixel antialiasing");
            }
            let ultra = rasterize_dwrite_label(
                "Pendukung",
                12.0,
                CtWeight::Medium,
                false,
                1.0,
                TextFill::UltraGradient,
                Pos2::ZERO,
                &|_, _| bg,
            )
            .expect("Ultra gradient label should rasterize");
            let px = ultra.image.pixels();
            let left_pink = px
                .iter()
                .enumerate()
                .filter(|(i, p)| (*i % ultra.phys_w) < ultra.phys_w / 4 && p.a() == 255 && p.r() > 140 && p.b() > 150)
                .count();
            let mid_cyan = px
                .iter()
                .enumerate()
                .filter(|(i, p)| {
                    let x = *i % ultra.phys_w;
                    x > ultra.phys_w / 3 && x < (ultra.phys_w * 3) / 4 && p.a() == 255 && p.g() > 130 && p.b() > 150 && p.r() < 120
                })
                .count();
            assert!(left_pink > 5, "expected #EFAEFF pink-lavender pixels on left of Ultra label");
            assert!(mid_cyan > 5, "expected #43E0FF cyan pixels in middle of Ultra label");

            // Bold 24px `Create project` lockup matching CapCut `startProjectText` (`#0D0D0D`, weight 700)
            let hero_bg = Color32::from_rgb(48, 198, 222);
            let hero = rasterize_dwrite_label(
                "Create project",
                24.0,
                CtWeight::Bold,
                false,
                1.0,
                TextFill::Solid(Color32::from_rgb(13, 13, 13)),
                Pos2::ZERO,
                &|_, _| hero_bg,
            )
            .expect("Bold 24px DirectWrite hero label should rasterize");
            assert!(
                (152.0..=176.0).contains(&hero.advance_logical),
                "unexpected Create project advance: {}",
                hero.advance_logical
            );
            assert!(
                (15.0..=19.0).contains(&hero.cap_height_logical),
                "unexpected Create project cap height: {}",
                hero.cap_height_logical
            );

            // CapCut 10.0 `AIClipperStatusBar.qml:230-246` `LVGradientText` (`"AI clipper"`, 12px Medium, `#57D5FF -> #18E9C7`)
            let clipper_bg = Color32::from_rgb(0x30, 0x30, 0x30);
            let clipper = rasterize_dwrite_label(
                "AI clipper",
                12.0,
                CtWeight::Medium,
                false,
                1.0,
                TextFill::AiClipperGradient,
                Pos2::ZERO,
                &|_, _| clipper_bg,
            )
            .expect("AI clipper gradient label should rasterize");
            let cpx = clipper.image.pixels();
            let left_sky = cpx
                .iter()
                .enumerate()
                .filter(|(i, p)| (*i % clipper.phys_w) < clipper.phys_w / 3 && p.a() == 255 && p.b() > p.g() && p.b() > 160)
                .count();
            let right_mint = cpx
                .iter()
                .enumerate()
                .filter(|(i, p)| (*i % clipper.phys_w) > (clipper.phys_w * 2) / 3 && p.a() == 255 && p.g() > p.b() && p.g() > 160)
                .count();
            assert!(left_sky > 4, "expected #57D5FF sky-cyan pixels on left of AI clipper label");
            assert!(right_mint > 4, "expected #18E9C7 mint-teal pixels on right of AI clipper label");

            // CapCut 10.0 `ControlItem.qml:124-173` Player timecode: tabular digits ensure identical
            // advance width across `00:00:16:12`, `00:01:20:24`, and `00:00:00:00` (~63px ink),
            // while default-font `/` (`12.0px`) renders taller than the `11.0px` digits.
            let tc_bg = Color32::from_rgb(0x26, 0x26, 0x26);
            let tc_cur = rasterize_dwrite_label(
                "00:00:16:12",
                11.0,
                CtWeight::Regular,
                true,
                1.0,
                TextFill::Solid(Color32::from_rgb(0x00, 0xC1, 0xCD)),
                Pos2::ZERO,
                &|_, _| tc_bg,
            )
            .expect("tabular current timecode should rasterize");
            let tc_tot = rasterize_dwrite_label(
                "00:01:20:24",
                11.0,
                CtWeight::Regular,
                true,
                1.0,
                TextFill::Solid(Color32::from_rgb(0xE0, 0xE0, 0xE0)),
                Pos2::ZERO,
                &|_, _| tc_bg,
            )
            .expect("tabular total timecode should rasterize");
            let tc_zero = rasterize_dwrite_label(
                "00:00:00:00",
                11.0,
                CtWeight::Regular,
                true,
                1.0,
                TextFill::Solid(Color32::from_rgb(0x34, 0x34, 0x35)),
                Pos2::ZERO,
                &|_, _| tc_bg,
            )
            .expect("tabular zero timecode should rasterize");
            let tc_sep = rasterize_dwrite_label(
                "/",
                12.0,
                CtWeight::Regular,
                false,
                1.0,
                TextFill::Solid(Color32::from_rgb(0x40, 0x40, 0x40)),
                Pos2::ZERO,
                &|_, _| tc_bg,
            )
            .expect("timecode slash separator should rasterize");
            assert!(
                (tc_cur.advance_logical - tc_tot.advance_logical).abs() < 1e-4,
                "tabular 00:00:16:12 ({}) and 00:01:20:24 ({}) must match exactly",
                tc_cur.advance_logical,
                tc_tot.advance_logical
            );
            assert!(
                (tc_cur.advance_logical - tc_zero.advance_logical).abs() < 1e-4,
                "tabular 00:00:16:12 ({}) and 00:00:00:00 ({}) must match exactly",
                tc_cur.advance_logical,
                tc_zero.advance_logical
            );
            assert!(
                (61..=66).contains(&tc_cur.phys_w) && (61..=66).contains(&tc_tot.phys_w),
                "CapCut timecode ink width should match ~63px: cur={} tot={}",
                tc_cur.phys_w,
                tc_tot.phys_w
            );
            assert!(
                tc_sep.phys_h > tc_cur.phys_h && (10..=12).contains(&tc_sep.phys_h),
                "ControlItem.qml default-font `/` (phys_h={}) must extend taller than 11px digits (phys_h={})",
                tc_sep.phys_h,
                tc_cur.phys_h
            );
        }

        #[test]
        fn cleartype_cache_reuses_hot_labels_and_enforces_lru_cap() {
            use crate::cleartype_text::{ClearTypeTextCache, MAX_CLEARTYPE_ENTRIES};

            let ctx = eframe::egui::Context::default();
            let mut cache = ClearTypeTextCache::default();
            let fg = Color32::WHITE;
            let bg = Color32::from_rgb(0x1C, 0x1C, 0x1C);

            let first_id = cache
                .get_or_render_impl(&ctx, "AlurStudio", 12.0, CtWeight::Medium, false, TextFill::Solid(fg), bg)
                .expect("first render")
                .texture
                .id();
            let second_id = cache
                .get_or_render_impl(&ctx, "AlurStudio", 12.0, CtWeight::Medium, false, TextFill::Solid(fg), bg)
                .expect("cached hit")
                .texture
                .id();
            assert_eq!(first_id, second_id, "identical label must reuse cached texture without re-rasterizing");
            assert_eq!(cache.total_entries, 1);

            // Fill past `MAX_CLEARTYPE_ENTRIES` while touching `"AlurStudio"` right before the
            // eviction boundary so LRU retains the hot label and drops cold entries like `"L0"`.
            let total_unique = MAX_CLEARTYPE_ENTRIES + 48;
            for i in 0..total_unique {
                if i == MAX_CLEARTYPE_ENTRIES - 5 {
                    let _ = cache.get_or_render_impl(
                        &ctx,
                        "AlurStudio",
                        12.0,
                        CtWeight::Medium,
                        false,
                        TextFill::Solid(fg),
                        bg,
                    );
                }
                let lbl = format!("L{i}");
                let _ = cache.get_or_render_impl(
                    &ctx,
                    &lbl,
                    11.0,
                    CtWeight::Regular,
                    false,
                    TextFill::Solid(fg),
                    bg,
                );
            }
            assert!(
                cache.total_entries <= MAX_CLEARTYPE_ENTRIES,
                "cache size {} exceeded hard cap {}",
                cache.total_entries,
                MAX_CLEARTYPE_ENTRIES
            );
            let after_id = cache
                .get_or_render_impl(&ctx, "AlurStudio", 12.0, CtWeight::Medium, false, TextFill::Solid(fg), bg)
                .expect("recently touched label survives LRU eviction")
                .texture
                .id();
            assert_eq!(after_id, first_id, "recently touched label must remain cached after eviction");
        }
    }
}
