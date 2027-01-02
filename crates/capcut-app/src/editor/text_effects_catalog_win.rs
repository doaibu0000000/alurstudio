//! Zero-dependency runtime CapCut Desktop 10.0 `Text > Effects` catalog, WebP thumbnail loader,
//! and live Player `effectStyle.json` parser (`ressdk_db` panel `AFCC6CC257BF879B8EEAFA93FD3D08FE`,
//! `effect_type = 1`).
//!
//! Reads the user's local CapCut Desktop cache strictly read-only at runtime (never ships or
//! modifies proprietary CapCut files):
//! - Catalog metadata (`1,016` real effects across the 6 Inspector categories in exact CapCut order:
//!   `Trending` 199, `Christmas` 200, `New Year` 74, `Classic` 197, `NEW` 200, `Hits` 146) via
//!   dynamic `winsqlite3.dll` from `%LOCALAPPDATA%\CapCut\User Data\Cache\ressdk_db\*\rp.db`.
//! - Card preview thumbnails (`1,016/1,016`) via pure-Rust MD5 lookup into `Cache\image\<md5>`
//!   decoded on a background worker thread with Windows WIC (`font_preview_wic`).
//! - Live Player text styling from `Cache\effect\<effect_id>\<md5>\effectStyle.json` (fill solid /
//!   gradient / texture average, multi-pass strokes, directional 3D shadows & diffuse neon glow),
//!   with thumbnail color-sampling fallback for shader/prefab effects.

#![allow(dead_code)]

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Mutex, OnceLock};

use eframe::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions, Vec2};
use timeline::TextEffectCategory;

use super::bubble_catalog_win::{
    AsyncCatalog, capcut_user_cache_root, extract_json_bool, extract_json_f32,
    extract_json_string, find_matching_brace, md5_hex, resolve_capcut_image_cached,
};
#[cfg(windows)]
use super::bubble_catalog_win::{
    list_capcut_ressdk_dbs, query_capcut_http_cache_fast, query_capcut_http_cache_fast_sized,
};
use super::font_preview_wic::{decode_image_rgba_fitted, DecodedFontPreview};
use super::text_effects_ui::{EffectPass, TextEffectRenderPlan};

/// Exact CapCut Desktop 10.0 `Text > Effects` Inspector categories (panel `AFCC6CC257BF879B8EEAFA93FD3D08FE`).
pub const CAPCUT_TEXT_EFFECT_CATEGORIES: [(TextEffectCategory, &str); 6] = [
    (TextEffectCategory::Trending, "2037703816"),
    (TextEffectCategory::Christmas, "2037708993"),
    (TextEffectCategory::NewYear, "2037709572"),
    (TextEffectCategory::Classic, "2037709397"),
    (TextEffectCategory::New, "2037707660"),
    (TextEffectCategory::Hits, "2037708117"),
];

/// One CapCut Desktop 10.0 `Text > Effects` catalog entry (`effect_type = 1`).
#[derive(Clone, Debug)]
pub struct CapCutTextEffectEntry {
    pub index: usize,
    pub category: TextEffectCategory,
    pub category_order: usize,
    pub effect_id: String,
    pub title: String,
    pub md5: String,
    pub is_vip: bool,
    pub commercial_free: bool,
    pub thumb_path: Option<PathBuf>,
    pub static_thumb_path: Option<PathBuf>,
    pub effect_dir: Option<PathBuf>,
}

static TEXT_EFFECTS_CATALOG: AsyncCatalog<Vec<CapCutTextEffectEntry>> = AsyncCatalog::new();

/// Non-blocking UI accessor for CapCut `Text > Effects` catalog (`0.0ms` on UI thread).
pub(super) fn try_capcut_text_effects_catalog(
    ctx: &egui::Context,
) -> Option<&'static [CapCutTextEffectEntry]> {
    TEXT_EFFECTS_CATALOG
        .try_get(ctx, "alur-txtefx-cat", load_capcut_text_effects_catalog)
        .map(Vec::as_slice)
}

/// Proactively warms the `Text > Effects` catalog on the calling background worker thread.
pub(super) fn prewarm_capcut_text_effects_catalog_on_bg(ctx: &egui::Context) {
    TEXT_EFFECTS_CATALOG.ensure_loaded_on_bg_thread(ctx, load_capcut_text_effects_catalog);
}

/// Returns the cached CapCut Desktop 10.0 `Text > Effects` catalog (up to `1,016` real effects
/// across the 6 Inspector categories when CapCut Desktop is installed; empty slice otherwise so
/// callers fall back seamlessly to `TEXT_EFFECT_PRESETS`).
pub fn capcut_text_effects_catalog() -> &'static [CapCutTextEffectEntry] {
    TEXT_EFFECTS_CATALOG
        .get_blocking(load_capcut_text_effects_catalog)
        .as_slice()
}

/// Finds a live CapCut Text Effect entry by `effect_id`.
#[must_use]
pub fn find_capcut_text_effect_by_id(effect_id: &str) -> Option<&'static CapCutTextEffectEntry> {
    capcut_text_effects_catalog()
        .iter()
        .find(|e| e.effect_id == effect_id)
}

// ============================================================================
// Background-threaded GPU thumbnail texture cache (124×124 Retina WebP -> GPU)
// ============================================================================

const FX_THUMB_LRU_MAX: usize = 220;

pub struct TextEffectThumbCache {
    thumbs: HashMap<String, (TextureHandle, [usize; 2])>,
    thumb_lru: VecDeque<String>,
    thumb_in_flight: HashSet<String>,
    thumb_failed: HashSet<String>,
    thumb_tx: Option<mpsc::Sender<(String, PathBuf, Option<PathBuf>, egui::Context)>>,
    thumb_rx: Option<mpsc::Receiver<(String, Option<DecodedFontPreview>)>>,
}

impl Default for TextEffectThumbCache {
    fn default() -> Self {
        Self {
            thumbs: HashMap::new(),
            thumb_lru: VecDeque::new(),
            thumb_in_flight: HashSet::new(),
            thumb_failed: HashSet::new(),
            thumb_tx: None,
            thumb_rx: None,
        }
    }
}

impl TextEffectThumbCache {
    fn ensure_worker(&mut self) {
        if self.thumb_tx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel::<(String, PathBuf, Option<PathBuf>, egui::Context)>();
        let (rtx, rrx) = mpsc::channel::<(String, Option<DecodedFontPreview>)>();
        std::thread::Builder::new()
            .name("alur-fx-thumb-wic".to_owned())
            .spawn(move || {
                while let Ok((key, path, fallback_path, ctx)) = rx.recv() {
                    // 124px Retina max dimension matches CapCut's `62×62` @ `2×` DPI crisply.
                    let decoded = decode_image_rgba_fitted(&path, 124).or_else(|| {
                        fallback_path
                            .as_deref()
                            .and_then(|p| decode_image_rgba_fitted(p, 124))
                    });
                    let _ = rtx.send((key, decoded));
                    ctx.request_repaint();
                }
            })
            .ok();
        self.thumb_tx = Some(tx);
        self.thumb_rx = Some(rrx);
    }

    pub fn poll_uploads(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.thumb_rx {
            for _ in 0..24 {
                let Ok((key, decoded)) = rx.try_recv() else {
                    break;
                };
                self.thumb_in_flight.remove(&key);
                if let Some(img) = decoded {
                    let color_img =
                        ColorImage::from_rgba_unmultiplied([img.width, img.height], &img.rgba);
                    let tex = ctx.load_texture(
                        format!("capcut_fx_thumb_{key}"),
                        color_img,
                        TextureOptions::LINEAR,
                    );
                    self.thumbs.insert(key.clone(), (tex, [img.width, img.height]));
                    self.thumb_lru.push_back(key);
                    while self.thumb_lru.len() > FX_THUMB_LRU_MAX {
                        if let Some(old) = self.thumb_lru.pop_front() {
                            self.thumbs.remove(&old);
                        }
                    }
                } else {
                    self.thumb_failed.insert(key);
                }
            }
        }
    }

    pub fn get_or_request_thumb(
        &mut self,
        ctx: &egui::Context,
        entry: &CapCutTextEffectEntry,
    ) -> Option<(egui::TextureId, [usize; 2])> {
        if let Some((tex, sz)) = self.thumbs.get(&entry.effect_id) {
            return Some((tex.id(), *sz));
        }
        let primary = entry.static_thumb_path.as_ref().or(entry.thumb_path.as_ref())?;
        let secondary = if entry.static_thumb_path.is_some() {
            entry.thumb_path.clone()
        } else {
            None
        };
        if !self.thumb_in_flight.contains(&entry.effect_id)
            && !self.thumb_failed.contains(&entry.effect_id)
        {
            self.ensure_worker();
            if let Some(tx) = &self.thumb_tx {
                self.thumb_in_flight.insert(entry.effect_id.clone());
                let _ = tx.send((
                    entry.effect_id.clone(),
                    primary.clone(),
                    secondary,
                    ctx.clone(),
                ));
            }
        }
        None
    }
}

/// Global thread-safe helper to poll/fetch CapCut Text Effect thumbnail textures stored in `egui::Context`.
pub fn with_text_effect_thumb_cache<R>(
    ctx: &egui::Context,
    f: impl FnOnce(&mut TextEffectThumbCache) -> R,
) -> R {
    use std::sync::Arc;
    let id = egui::Id::NULL.with("ed_capcut_fx_thumb_cache_v1");
    let cell = ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with::<Arc<Mutex<TextEffectThumbCache>>>(id, || {
            Arc::new(Mutex::new(TextEffectThumbCache::default()))
        })
        .clone()
    });
    let mut guard = cell.lock().unwrap_or_else(|e| e.into_inner());
    guard.poll_uploads(ctx);
    f(&mut guard)
}

// ============================================================================
// Live CapCut `effectStyle.json` parser -> Player `TextEffectRenderPlan`
// ============================================================================

#[derive(Clone, Debug)]
pub struct ParsedEffectStroke {
    pub width: f32,
    pub color: [u8; 4],
}

#[derive(Clone, Debug)]
pub struct ParsedEffectShadow {
    pub angle_deg: f32,
    pub distance: f32,
    pub diffuse: f32,
    pub color: [u8; 4],
}

#[derive(Clone, Debug)]
pub struct ParsedCapCutEffectStyle {
    pub fill_color: [u8; 4],
    pub strokes: Vec<ParsedEffectStroke>,
    pub shadows: Vec<ParsedEffectShadow>,
}

/// Resolves and caches a live CapCut `Text > Effects` asset into a Player `TextEffectRenderPlan`.
#[must_use]
pub fn render_plan_for_effect_asset(
    effect_id: &str,
    scale: f32,
    opacity_mul: f32,
) -> Option<TextEffectRenderPlan> {
    let parsed = cached_parsed_effect_style(effect_id)?;
    Some(build_render_plan_from_parsed(&parsed, scale, opacity_mul))
}

fn cached_parsed_effect_style(effect_id: &str) -> Option<ParsedCapCutEffectStyle> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<ParsedCapCutEffectStyle>>>> =
        OnceLock::new();
    let map = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    {
        let guard = map.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(hit) = guard.get(effect_id) {
            return hit.clone();
        }
    }

    let entry = find_capcut_text_effect_by_id(effect_id)?;
    let parsed = entry
        .effect_dir
        .as_deref()
        .and_then(|dir| {
            let style_path = dir.join("effectStyle.json");
            let json = std::fs::read_to_string(&style_path).ok()?;
            parse_effect_style_json(&json, Some(dir))
        })
        .or_else(|| {
            let thumb = entry.static_thumb_path.as_deref().or(entry.thumb_path.as_deref())?;
            synthesize_style_from_thumbnail(thumb)
        });

    let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
    guard.insert(effect_id.to_owned(), parsed.clone());
    parsed
}

/// Pure-Rust parser for CapCut Desktop `effectStyle.json` (`fill`, `strokes[]`, `shadows[]`).
#[must_use]
pub fn parse_effect_style_json(
    json: &str,
    effect_dir: Option<&Path>,
) -> Option<ParsedCapCutEffectStyle> {
    let mut fill_color = [255u8, 255, 255, 255];
    if let Some(fill_obj) = find_top_level_object(json, "fill") {
        let layer_alpha = extract_json_f32(fill_obj, "alpha").unwrap_or(1.0).clamp(0.0, 1.0);
        if let Some(content) = find_nested_object(fill_obj, "content") {
            fill_color = resolve_content_rgba(content, layer_alpha, effect_dir);
        }
    }

    let mut strokes = Vec::new();
    if let Some(arr) = find_top_level_array(json, "strokes") {
        for item in iter_json_array_objects(arr) {
            if extract_json_bool(item, "enable") == Some(false) {
                continue;
            }
            let width = extract_json_f32(item, "width").unwrap_or(0.0);
            if width <= 0.0005 {
                continue;
            }
            let layer_alpha = extract_json_f32(item, "alpha").unwrap_or(1.0).clamp(0.0, 1.0);
            if layer_alpha <= 0.01 {
                continue;
            }
            let color = find_nested_object(item, "content")
                .map(|c| resolve_content_rgba(c, layer_alpha, effect_dir))
                .unwrap_or([0, 0, 0, (layer_alpha * 255.0).round() as u8]);
            strokes.push(ParsedEffectStroke { width, color });
        }
    }
    // Paint widest strokes first so thinner inner strokes sit crisply on top.
    strokes.sort_by(|a, b| b.width.total_cmp(&a.width));

    let mut shadows = Vec::new();
    if let Some(arr) = find_top_level_array(json, "shadows") {
        for item in iter_json_array_objects(arr) {
            if extract_json_bool(item, "enable") == Some(false) {
                continue;
            }
            let layer_alpha = extract_json_f32(item, "alpha").unwrap_or(1.0).clamp(0.0, 1.0);
            if layer_alpha <= 0.01 {
                continue;
            }
            let angle_deg = extract_json_f32(item, "angle").unwrap_or(-45.0);
            let distance = extract_json_f32(item, "distance").unwrap_or(0.0);
            let diffuse = extract_json_f32(item, "diffuse")
                .or_else(|| extract_json_f32(item, "feather"))
                .unwrap_or(0.0)
                .max(0.0);
            let color = find_nested_object(item, "content")
                .map(|c| resolve_content_rgba(c, layer_alpha, effect_dir))
                .unwrap_or([0, 0, 0, (layer_alpha * 255.0).round() as u8]);
            shadows.push(ParsedEffectShadow {
                angle_deg,
                distance,
                diffuse,
                color,
            });
        }
    }

    Some(ParsedCapCutEffectStyle {
        fill_color,
        strokes,
        shadows,
    })
}

fn build_render_plan_from_parsed(
    style: &ParsedCapCutEffectStyle,
    scale: f32,
    opacity_mul: f32,
) -> TextEffectRenderPlan {
    let s = scale.clamp(0.45, 5.0);
    let op = opacity_mul.clamp(0.0, 1.0);
    let mul_rgba = |rgba: [u8; 4], extra_a: f32| -> Color32 {
        let a = ((rgba[3] as f32) * op * extra_a).round().clamp(0.0, 255.0) as u8;
        Color32::from_rgba_unmultiplied(rgba[0], rgba[1], rgba[2], a)
    };

    let mut passes: Vec<EffectPass> = Vec::with_capacity(style.shadows.len() * 2 + style.strokes.len());

    // 1. Shadows & Glows (CapCut renders shadows behind strokes; furthest / widest diffuse first).
    let mut shadow_order: Vec<&ParsedEffectShadow> = style.shadows.iter().collect();
    shadow_order.sort_by(|a, b| {
        let wa = a.distance + a.diffuse * 120.0;
        let wb = b.distance + b.diffuse * 120.0;
        wb.total_cmp(&wa)
    });
    for sh in shadow_order.into_iter().take(10) {
        let rad = sh.angle_deg.to_radians();
        let dist_px = (sh.distance * 0.58 * s).clamp(0.0, 22.0 * s);
        let offset = Vec2::new(rad.cos() * dist_px, -rad.sin() * dist_px);
        if sh.diffuse > 0.004 {
            // Diffuse glow/halo pass: 3 concentric soft-alpha rings matching CapCut neon glow.
            let spread = (sh.diffuse * 115.0 * s).clamp(1.2 * s, 9.0 * s);
            passes.push(EffectPass {
                offset,
                ring_radius: spread * 1.25,
                color: mul_rgba(sh.color, 0.24),
            });
            passes.push(EffectPass {
                offset,
                ring_radius: spread * 0.72,
                color: mul_rgba(sh.color, 0.48),
            });
            passes.push(EffectPass {
                offset,
                ring_radius: spread * 0.34,
                color: mul_rgba(sh.color, 0.78),
            });
        } else if dist_px > 0.15 {
            passes.push(EffectPass {
                offset,
                ring_radius: 0.0,
                color: mul_rgba(sh.color, 1.0),
            });
        } else {
            // Zero-distance zero-diffuse shadow acts as subtle backplate outline.
            passes.push(EffectPass {
                offset: Vec2::ZERO,
                ring_radius: 1.0 * s,
                color: mul_rgba(sh.color, 0.75),
            });
        }
    }

    // 2. Multi-pass Strokes (widest outer ring first -> narrowest inner ring last).
    for st in style.strokes.iter().take(6) {
        let r = (st.width * 44.0 * s).clamp(0.8 * s, 7.5 * s);
        passes.push(EffectPass {
            offset: Vec2::ZERO,
            ring_radius: r,
            color: mul_rgba(st.color, 1.0),
        });
    }

    TextEffectRenderPlan {
        passes,
        fill_color: mul_rgba(style.fill_color, 1.0),
        ornaments: Vec::new(),
    }
}

fn resolve_content_rgba(
    content: &str,
    layer_alpha: f32,
    effect_dir: Option<&Path>,
) -> [u8; 4] {
    let render_type = extract_json_string(content, "render_type").unwrap_or_default();
    if render_type == "texture"
        && let Some(dir) = effect_dir
        && let Some(tex_obj) = find_nested_object(content, "texture")
        && let Some(rel) = extract_json_string(tex_obj, "path")
        && !rel.is_empty()
    {
        let tex_path = dir.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        if tex_path.is_file()
            && let Some(rgb) = sample_average_vivid_rgb(&tex_path)
        {
            let ta = extract_json_f32(tex_obj, "alpha").unwrap_or(1.0).clamp(0.0, 1.0);
            let a = (layer_alpha * ta * 255.0).round().clamp(0.0, 255.0) as u8;
            return [rgb[0], rgb[1], rgb[2], a];
        }
    }
    if render_type == "gradient"
        && let Some(grad_obj) = find_nested_object(content, "gradient")
        && let Some(rgb) = extract_first_vivid_gradient_rgb(grad_obj)
    {
        let a = (layer_alpha * 255.0).round().clamp(0.0, 255.0) as u8;
        return [rgb[0], rgb[1], rgb[2], a];
    }
    if let Some(solid_obj) = find_nested_object(content, "solid")
        && let Some(rgb) = extract_json_rgb_triple(solid_obj, "color")
    {
        let sa = extract_json_f32(solid_obj, "alpha").unwrap_or(1.0).clamp(0.0, 1.0);
        let a = (layer_alpha * sa * 255.0).round().clamp(0.0, 255.0) as u8;
        return [rgb[0], rgb[1], rgb[2], a];
    }
    [255, 255, 255, (layer_alpha * 255.0).round().clamp(0.0, 255.0) as u8]
}

fn sample_average_vivid_rgb(path: &Path) -> Option<[u8; 3]> {
    let img = decode_image_rgba_fitted(path, 24)?;
    let mut sum_r = 0.0f64;
    let mut sum_g = 0.0f64;
    let mut sum_b = 0.0f64;
    let mut sum_w = 0.0f64;
    for px in img.rgba.chunks_exact(4) {
        let a = (px[3] as f64) / 255.0;
        if a < 0.25 {
            continue;
        }
        let max_c = px[0].max(px[1]).max(px[2]) as f64;
        let min_c = px[0].min(px[1]).min(px[2]) as f64;
        let sat = if max_c > 1.0 { (max_c - min_c) / max_c } else { 0.0 };
        let w = a * (0.4 + sat * 1.6);
        sum_r += (px[0] as f64) * w;
        sum_g += (px[1] as f64) * w;
        sum_b += (px[2] as f64) * w;
        sum_w += w;
    }
    if sum_w <= 1e-4 {
        return None;
    }
    Some([
        (sum_r / sum_w).round().clamp(0.0, 255.0) as u8,
        (sum_g / sum_w).round().clamp(0.0, 255.0) as u8,
        (sum_b / sum_w).round().clamp(0.0, 255.0) as u8,
    ])
}

/// Synthesizes a vibrant `ParsedCapCutEffectStyle` from a CapCut effect WebP thumbnail for the
/// ~5% of prefab/shader effects that do not include `effectStyle.json`.
fn synthesize_style_from_thumbnail(thumb_path: &Path) -> Option<ParsedCapCutEffectStyle> {
    let img = decode_image_rgba_fitted(thumb_path, 32)?;
    let mut bright_r = 0.0f64;
    let mut bright_g = 0.0f64;
    let mut bright_b = 0.0f64;
    let mut bright_w = 0.0f64;
    let mut accent_r = 0.0f64;
    let mut accent_g = 0.0f64;
    let mut accent_b = 0.0f64;
    let mut accent_w = 0.0f64;

    for px in img.rgba.chunks_exact(4) {
        let a = (px[3] as f64) / 255.0;
        if a < 0.3 {
            continue;
        }
        let r = px[0] as f64;
        let g = px[1] as f64;
        let b = px[2] as f64;
        let luma = 0.299 * r + 0.587 * g + 0.114 * b;
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let sat = if max_c > 1.0 { (max_c - min_c) / max_c } else { 0.0 };
        // Bright foreground pixels define the letter fill.
        if luma > 135.0 {
            let w = a * (luma / 255.0);
            bright_r += r * w;
            bright_g += g * w;
            bright_b += b * w;
            bright_w += w;
        }
        // Saturated / contrasting pixels define the accent stroke/glow.
        if sat > 0.22 {
            let w = a * sat;
            accent_r += r * w;
            accent_g += g * w;
            accent_b += b * w;
            accent_w += w;
        }
    }

    let fill_color = if bright_w > 0.5 {
        [
            (bright_r / bright_w).round().clamp(0.0, 255.0) as u8,
            (bright_g / bright_w).round().clamp(0.0, 255.0) as u8,
            (bright_b / bright_w).round().clamp(0.0, 255.0) as u8,
            255,
        ]
    } else {
        [248, 248, 252, 255]
    };

    let mut strokes = Vec::new();
    let mut shadows = Vec::new();
    if accent_w > 0.5 {
        let acc = [
            (accent_r / accent_w).round().clamp(0.0, 255.0) as u8,
            (accent_g / accent_w).round().clamp(0.0, 255.0) as u8,
            (accent_b / accent_w).round().clamp(0.0, 255.0) as u8,
            255,
        ];
        strokes.push(ParsedEffectStroke {
            width: 0.045,
            color: acc,
        });
        shadows.push(ParsedEffectShadow {
            angle_deg: -45.0,
            distance: 3.5,
            diffuse: 0.025,
            color: [acc[0], acc[1], acc[2], 210],
        });
    } else {
        strokes.push(ParsedEffectStroke {
            width: 0.04,
            color: [28, 28, 34, 240],
        });
        shadows.push(ParsedEffectShadow {
            angle_deg: -45.0,
            distance: 4.0,
            diffuse: 0.02,
            color: [0, 0, 0, 175],
        });
    }

    Some(ParsedCapCutEffectStyle {
        fill_color,
        strokes,
        shadows,
    })
}

// ============================================================================
// CapCut `ressdk_db` loader & pure-Rust `AFCC6CC257BF879B8EEAFA93FD3D08FE` parser
// ============================================================================

#[cfg(windows)]
fn load_capcut_text_effects_catalog() -> Vec<CapCutTextEffectEntry> {
    let Some(cache_root) = capcut_user_cache_root() else {
        return Vec::new();
    };
    let db_paths = list_capcut_ressdk_dbs(&cache_root);
    let img_dir = cache_root.join("image");
    let eff_dir = cache_root.join("effect");

    let mut best: Vec<CapCutTextEffectEntry> = Vec::new();
    let mut best_thumb_hits = 0usize;
    let mut thumb_by_id: HashMap<String, (Option<PathBuf>, Option<PathBuf>)> = HashMap::new();
    let mut eff_by_id: HashMap<String, PathBuf> = HashMap::new();

    for db_path in db_paths {
        let mut jsons = query_capcut_http_cache_fast(
            &db_path,
            |url| url.starts_with("/artist/v1/panel/get_panel_info_AFCC6CC257BF879B8EEAFA93FD3D08FE"),
            false,
            |text| text.contains("\"2037703816\"") && text.contains("\"effect_item_list\""),
        );
        if jsons.is_empty() {
            jsons = query_capcut_http_cache_fast_sized(
                &db_path,
                |url| url.starts_with("/artist/v1/panel/get_panel_info_"),
                false,
                1_500_000,
                15_000_000,
                |text| text.contains("\"2037703816\"") && text.contains("\"2037708993\""),
            );
        }
        jsons.sort_by_key(|s| std::cmp::Reverse(s.len()));

        for json_body in jsons {
            let entries =
                parse_capcut_text_effects_panel_json(&json_body, Some(&img_dir), Some(&eff_dir));
            if entries.is_empty() {
                continue;
            }
            for e in &entries {
                if e.thumb_path.is_some() || e.static_thumb_path.is_some() {
                    let slot = thumb_by_id
                        .entry(e.effect_id.clone())
                        .or_insert((None, None));
                    if slot.0.is_none() && e.thumb_path.is_some() {
                        slot.0 = e.thumb_path.clone();
                    }
                    if slot.1.is_none() && e.static_thumb_path.is_some() {
                        slot.1 = e.static_thumb_path.clone();
                    }
                }
                if let Some(ref ed) = e.effect_dir {
                    eff_by_id.entry(e.effect_id.clone()).or_insert_with(|| ed.clone());
                }
            }
            let hits = entries
                .iter()
                .filter(|e| e.thumb_path.is_some() || e.static_thumb_path.is_some())
                .count();
            if best.is_empty()
                || hits > best_thumb_hits
                || (hits == best_thumb_hits && entries.len() > best.len())
            {
                best = entries;
                best_thumb_hits = hits;
            }
        }
    }

    for e in &mut best {
        if let Some((tp, stp)) = thumb_by_id.get(&e.effect_id) {
            if e.thumb_path.is_none() {
                e.thumb_path = tp.clone();
            }
            if e.static_thumb_path.is_none() {
                e.static_thumb_path = stp.clone();
            }
        }
        if e.effect_dir.is_none()
            && let Some(ed) = eff_by_id.get(&e.effect_id)
        {
            e.effect_dir = Some(ed.clone());
        }
    }

    best
}

#[cfg(not(windows))]
fn load_capcut_text_effects_catalog() -> Vec<CapCutTextEffectEntry> {
    Vec::new()
}

/// Parses CapCut Desktop 10.0 `AFCC6CC257BF879B8EEAFA93FD3D08FE` (`effect_type == 1`) JSON into
/// ordered `CapCutTextEffectEntry` records across all 6 Inspector categories (`Trending`,
/// `Christmas`, `New Year`, `Classic`, `NEW`, `Hits`).
#[must_use]
pub fn parse_capcut_text_effects_panel_json(
    json: &str,
    image_cache_dir: Option<&Path>,
    effect_cache_dir: Option<&Path>,
) -> Vec<CapCutTextEffectEntry> {
    let search_root = json
        .find("\"category_resources\"")
        .map(|p| &json[p..])
        .unwrap_or(json);

    let mut out = Vec::new();
    for (category, cat_id) in CAPCUT_TEXT_EFFECT_CATEGORIES {
        let Some(cat_obj) = find_category_resource_object(search_root, cat_id) else {
            continue;
        };
        let Some(list_key) = cat_obj.find("\"effect_item_list\"") else {
            continue;
        };
        let after_key = &cat_obj[list_key + "\"effect_item_list\"".len()..];
        let Some(arr_start) = after_key.find('[') else {
            continue;
        };
        let bytes = after_key.as_bytes();
        let mut i = arr_start + 1;
        let mut cat_order = 0usize;

        while i < bytes.len() {
            while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
                i += 1;
            }
            if i >= bytes.len() || bytes[i] == b']' || bytes[i] != b'{' {
                break;
            }
            let Some(obj_end) = find_matching_brace(bytes, i) else {
                break;
            };
            let item_obj = &after_key[i..=obj_end];
            i = obj_end + 1;

            let ca = find_nested_object(item_obj, "common_attr").unwrap_or(item_obj);
            let Some(effect_id) = extract_json_string(ca, "effect_id")
                .or_else(|| extract_json_string(ca, "id"))
            else {
                continue;
            };
            let title = extract_json_string(ca, "title").unwrap_or_default();
            let md5 = extract_json_string(ca, "md5").unwrap_or_default();
            let commercial_free = extract_json_bool(ca, "is_business").unwrap_or(false);
            let is_vip = extract_is_vip_from_common_attr(ca);

            let (small_url, static_url) = if let Some(cov) = find_nested_object(ca, "cover_url") {
                (
                    extract_json_string(cov, "small"),
                    extract_json_string(cov, "static_img"),
                )
            } else {
                (
                    extract_json_string(ca, "small"),
                    extract_json_string(ca, "static_img"),
                )
            };

            let resolve_img = |url: &Option<String>| -> Option<PathBuf> {
                let dir = image_cache_dir?;
                let u = url.as_deref()?;
                if u.is_empty() {
                    return None;
                }
                resolve_capcut_image_cached(dir, &md5_hex(u.as_bytes()))
            };
            let thumb_path = resolve_img(&small_url);
            let static_thumb_path = resolve_img(&static_url);

            let effect_dir = effect_cache_dir.and_then(|dir| {
                let id_dir = dir.join(&effect_id);
                if !md5.is_empty() {
                    let exact = id_dir.join(&md5);
                    if exact.is_dir() {
                        return Some(exact);
                    }
                }
                if id_dir.is_dir()
                    && let Ok(rd) = std::fs::read_dir(&id_dir)
                {
                    for sub in rd.flatten() {
                        let sp = sub.path();
                        if sp.is_dir() {
                            return Some(sp);
                        }
                    }
                }
                None
            });

            out.push(CapCutTextEffectEntry {
                index: out.len(),
                category,
                category_order: cat_order,
                effect_id,
                title,
                md5,
                is_vip,
                commercial_free,
                thumb_path,
                static_thumb_path,
                effect_dir,
            });
            cat_order += 1;
        }
    }
    out
}

fn extract_is_vip_from_common_attr(ca: &str) -> bool {
    if let Some(biz) = find_nested_object(ca, "business_info")
        && let Some(js) = extract_json_string(biz, "json_str")
        && let Some(v) = extract_json_bool(&js, "is_vip")
    {
        return v;
    }
    if let Some(extra) = extract_json_string(ca, "extra")
        && let Some(v) = extract_json_bool(&extra, "is_vip")
    {
        return v;
    }
    extract_json_bool(ca, "is_vip").unwrap_or(false)
}

fn find_category_resource_object<'a>(src: &'a str, cat_id: &str) -> Option<&'a str> {
    let needle = format!("\"{cat_id}\"");
    let mut offset = 0usize;
    while let Some(pos) = src[offset..].find(&needle) {
        let after = offset + pos + needle.len();
        let rest = &src[after..];
        let trimmed = rest.trim_start();
        if let Some(after_colon) = trimmed.strip_prefix(':') {
            let val = after_colon.trim_start();
            if val.starts_with('{') {
                let abs_open = src.len() - val.len();
                if let Some(end) = find_matching_brace(src.as_bytes(), abs_open) {
                    return Some(&src[abs_open..=end]);
                }
            }
        }
        offset = after;
    }
    None
}

fn find_nested_object<'a>(src: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{key}\"");
    let mut offset = 0usize;
    while let Some(pos) = src[offset..].find(&needle) {
        let after = offset + pos + needle.len();
        let rest = &src[after..];
        let trimmed = rest.trim_start();
        if let Some(after_colon) = trimmed.strip_prefix(':') {
            let val = after_colon.trim_start();
            if val.starts_with('{') {
                let abs_open = src.len() - val.len();
                if let Some(end) = find_matching_brace(src.as_bytes(), abs_open) {
                    return Some(&src[abs_open..=end]);
                }
            }
        }
        offset = after;
    }
    None
}

fn find_top_level_object<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let bytes = json.as_bytes();
    let start = bytes.iter().position(|&b| b == b'{')?;
    let mut i = start + 1;
    let needle = format!("\"{key}\"");
    let mut depth = 1i32;
    let mut in_str = false;
    let mut escaped = false;
    while i < bytes.len() {
        if in_str {
            if escaped {
                escaped = false;
            } else if bytes[i] == b'\\' {
                escaped = true;
            } else if bytes[i] == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if depth == 1 && json[i..].starts_with(&needle) {
            let after = i + needle.len();
            let trimmed = json[after..].trim_start();
            if let Some(after_colon) = trimmed.strip_prefix(':') {
                let val = after_colon.trim_start();
                if val.starts_with('{') {
                    let abs_open = json.len() - val.len();
                    let end = find_matching_brace(bytes, abs_open)?;
                    return Some(&json[abs_open..=end]);
                }
            }
        }
        match bytes[i] {
            b'"' => in_str = true,
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn find_top_level_array<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let bytes = json.as_bytes();
    let start = bytes.iter().position(|&b| b == b'{')?;
    let mut i = start + 1;
    let needle = format!("\"{key}\"");
    let mut depth = 1i32;
    let mut in_str = false;
    let mut escaped = false;
    while i < bytes.len() {
        if in_str {
            if escaped {
                escaped = false;
            } else if bytes[i] == b'\\' {
                escaped = true;
            } else if bytes[i] == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if depth == 1 && json[i..].starts_with(&needle) {
            let after = i + needle.len();
            let trimmed = json[after..].trim_start();
            if let Some(after_colon) = trimmed.strip_prefix(':') {
                let val = after_colon.trim_start();
                if val.starts_with('[') {
                    let abs_open = json.len() - val.len();
                    let end = find_matching_bracket(bytes, abs_open)?;
                    return Some(&json[abs_open..=end]);
                }
            }
        }
        match bytes[i] {
            b'"' => in_str = true,
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn find_matching_bracket(bytes: &[u8], open_idx: usize) -> Option<usize> {
    let mut depth = 0i32;
    let mut in_str = false;
    let mut escaped = false;
    for (idx, &b) in bytes.iter().enumerate().skip(open_idx) {
        if in_str {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_str = false;
            }
        } else {
            match b {
                b'"' => in_str = true,
                b'[' => depth += 1,
                b']' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(idx);
                    }
                }
                _ => {}
            }
        }
    }
    None
}

fn iter_json_array_objects(arr_json: &str) -> Vec<&str> {
    let bytes = arr_json.as_bytes();
    let Some(open) = bytes.iter().position(|&b| b == b'[') else {
        return Vec::new();
    };
    let mut i = open + 1;
    let mut out = Vec::new();
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] == b']' || bytes[i] != b'{' {
            break;
        }
        let Some(end) = find_matching_brace(bytes, i) else {
            break;
        };
        out.push(&arr_json[i..=end]);
        i = end + 1;
    }
    out
}

fn extract_json_rgb_triple(src: &str, key: &str) -> Option<[u8; 3]> {
    let needle = format!("\"{key}\"");
    let pos = src.find(&needle)?;
    let rest = &src[pos + needle.len()..];
    let lb = rest.find('[')?;
    let rb = rest[lb + 1..].find(']')?;
    let inner = &rest[lb + 1..lb + 1 + rb];
    let nums: Vec<f32> = inner
        .split(',')
        .filter_map(|p| p.trim().parse::<f32>().ok())
        .collect();
    if nums.len() >= 3 {
        Some([
            (nums[0].clamp(0.0, 1.0) * 255.0).round() as u8,
            (nums[1].clamp(0.0, 1.0) * 255.0).round() as u8,
            (nums[2].clamp(0.0, 1.0) * 255.0).round() as u8,
        ])
    } else {
        None
    }
}

fn extract_first_vivid_gradient_rgb(grad_obj: &str) -> Option<[u8; 3]> {
    let pos = grad_obj.find("\"color\"")?;
    let rest = &grad_obj[pos + "\"color\"".len()..];
    let outer_lb = rest.find('[')?;
    let outer_end = find_matching_bracket(rest.as_bytes(), outer_lb)?;
    let arr = &rest[outer_lb + 1..outer_end];
    let mut best: Option<([u8; 3], f32)> = None;
    let mut i = 0usize;
    let bytes = arr.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'['
            && let Some(end) = find_matching_bracket(bytes, i)
        {
            let inner = &arr[i + 1..end];
            let nums: Vec<f32> = inner
                .split(',')
                .filter_map(|p| p.trim().parse::<f32>().ok())
                .collect();
            if nums.len() >= 3 {
                let rgb = [
                    (nums[0].clamp(0.0, 1.0) * 255.0).round() as u8,
                    (nums[1].clamp(0.0, 1.0) * 255.0).round() as u8,
                    (nums[2].clamp(0.0, 1.0) * 255.0).round() as u8,
                ];
                let max_c = nums[0].max(nums[1]).max(nums[2]);
                let min_c = nums[0].min(nums[1]).min(nums[2]);
                let score = (max_c - min_c) * 1.5 + max_c * 0.5;
                if best.is_none_or(|(_, sc)| score > sc) {
                    best = Some((rgb, score));
                }
            }
            i = end + 1;
            continue;
        }
        i += 1;
    }
    best.map(|(rgb, _)| rgb)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capcut_text_effects_panel_json_and_effect_style_and_live_cache_work() {
        let sample = r#"{"data":{"category_resources":{"2037703816":{"effect_item_list":[{"common_attr":{"id":"7551385749896039741","effect_id":"7551385749896039741","title":"ART EN GLOW M9 WHITE BLUE EFFECT","md5":"052cc121a3f8c2c2e0d5021177f1a353","is_business":false,"business_info":{"json_str":"{\"is_vip\":true}"},"cover_url":{"small":"https://example.com/a.webp","static_img":"https://example.com/a.webp"}}}]}}}}"#;
        let parsed = parse_capcut_text_effects_panel_json(sample, None, None);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].category, TextEffectCategory::Trending);
        assert_eq!(parsed[0].effect_id, "7551385749896039741");
        assert!(parsed[0].is_vip);
        assert!(!parsed[0].commercial_free);

        let style_json = r#"{"fill":{"alpha":1.0,"content":{"render_type":"solid","solid":{"alpha":1.0,"color":[1.0,1.0,1.0]}}},"strokes":[{"alpha":1.0,"width":0.06,"content":{"render_type":"solid","solid":{"alpha":1.0,"color":[0.0,0.0,0.0]}}}],"shadows":[{"alpha":1.0,"angle":0.0,"distance":0.0,"diffuse":0.042,"enable":true,"content":{"render_type":"solid","solid":{"alpha":1.0,"color":[0.0,0.85,1.0]}}}]}"#;
        let ps = parse_effect_style_json(style_json, None).expect("effectStyle must parse");
        assert_eq!(ps.fill_color, [255, 255, 255, 255]);
        assert_eq!(ps.strokes.len(), 1);
        assert_eq!(ps.shadows.len(), 1);
        let plan = build_render_plan_from_parsed(&ps, 1.5, 1.0);
        assert!(plan.passes.len() >= 4, "glow + stroke must produce layered passes");

        // When CapCut Desktop is installed on this Windows host, verify all 6 Inspector categories!
        let live = capcut_text_effects_catalog();
        if !live.is_empty() {
            assert!(
                live.len() >= 900,
                "expected full CapCut 1,016 text effects catalog, got {}",
                live.len()
            );
            assert_eq!(live[0].effect_id, "7551385749896039741");
            assert!(live[0].is_vip);
            assert!(
                live[0].thumb_path.as_ref().is_some_and(|p| p.is_file())
                    || live[0].static_thumb_path.as_ref().is_some_and(|p| p.is_file())
            );
            let live_plan = render_plan_for_effect_asset("7551385749896039741", 1.5, 1.0)
                .expect("live Trending[0] effectStyle.json must render");
            assert!(!live_plan.passes.is_empty());
        }
    }
}
