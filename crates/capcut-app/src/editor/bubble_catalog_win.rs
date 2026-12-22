//! Zero-dependency runtime CapCut Desktop 10.0 `Text > Bubble` catalog, WebP thumbnail loader,
//! and Player PNG/AutoAtlas effect package renderer (`ressdk_db` panel `2052`, `effect_type = 49`).
//!
//! Reads the user's local CapCut Desktop cache strictly read-only at runtime (never ships or
//! modifies proprietary CapCut files):
//! - Catalog metadata (`241` bubbles in exact CapCut order) via dynamic `winsqlite3.dll` from
//!   `%LOCALAPPDATA%\CapCut\User Data\Cache\ressdk_db\*\rp.db` (`http_cache` panel `2052`).
//! - Card preview thumbnails (`241/241`) via pure-Rust MD5 lookup into `Cache\image\<md5>` decoded
//!   on a background worker thread with Windows WIC (`font_preview_wic`).
//! - Live Player bubble sprites (`237/241` static PNG + TexturePacker `autoAtlas` JSON +
//!   `content.json` `textRect`) from `Cache\effect\<effect_id>\<md5>\`.

#![allow(dead_code)]

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, OnceLock};

use eframe::egui::{self, ColorImage, Pos2, Rect, TextureHandle, TextureOptions};

use super::font_preview_wic::{decode_image_rgba_fitted, decode_image_rgba_native, DecodedFontPreview};

/// One CapCut Desktop 10.0 `Text > Bubble` catalog entry (panel `2052`, `effect_type = 49`).
#[derive(Clone, Debug)]
pub struct CapCutBubbleEntry {
    pub index: usize,
    pub effect_id: String,
    pub title: String,
    pub md5: String,
    pub commercial_free: bool,
    pub thumb_path: Option<PathBuf>,
    pub effect_dir: Option<PathBuf>,
}

/// One TexturePacker frame inside an animated CapCut `autoAtlas` bubble sprite sheet.
#[derive(Clone, Copy, Debug)]
pub struct BubbleAtlasFrame {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub source_w: f32,
    pub source_h: f32,
}

/// Resolved CapCut bubble package metadata (`content.json` `textRect` + `infoSticker.lua` image/atlas).
#[derive(Clone, Debug)]
pub struct BubblePackageSpec {
    pub image_path: PathBuf,
    /// `[x, y, w, h]` inside the natural sprite dimensions (`content.json` `textRect`).
    pub text_rect: Option<[f32; 4]>,
    /// Optional 16fps TexturePacker atlas frames (empty for single static PNG bubbles).
    pub atlas_frames: Vec<BubbleAtlasFrame>,
}

/// GPU-ready decoded CapCut bubble asset for live Player compositing.
#[derive(Clone)]
pub struct LoadedBubblePlayerAsset {
    pub texture: TextureHandle,
    pub tex_size: [f32; 2],
    /// Natural single-frame sprite size (`sourceSize` for atlas, or `tex_size` for static PNG).
    pub natural_size: [f32; 2],
    /// `[x, y, w, h]` inside `natural_size` from `content.json`.
    pub text_rect: [f32; 4],
    pub atlas_frames: Vec<BubbleAtlasFrame>,
    /// True when the bubble interior behind `text_rect` is opaque and bright (`luma > 0.62`),
    /// matching CapCut's dark-ink readability on white notepad/cloud bubbles.
    pub light_interior: bool,
}

impl LoadedBubblePlayerAsset {
    /// Returns the UV rect (`0..=1`) for `clip_local_secs` (animates 16 fps for `autoAtlas` bubbles).
    #[must_use]
    pub fn uv_at(&self, clip_local_secs: f64) -> Rect {
        if self.atlas_frames.is_empty() || self.tex_size[0] <= 1.0 || self.tex_size[1] <= 1.0 {
            return Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        }
        let idx = ((clip_local_secs.max(0.0) * 16.0).floor() as usize) % self.atlas_frames.len();
        let f = self.atlas_frames[idx];
        Rect::from_min_max(
            Pos2::new(
                (f.x / self.tex_size[0]).clamp(0.0, 1.0),
                (f.y / self.tex_size[1]).clamp(0.0, 1.0),
            ),
            Pos2::new(
                ((f.x + f.w) / self.tex_size[0]).clamp(0.0, 1.0),
                ((f.y + f.h) / self.tex_size[1]).clamp(0.0, 1.0),
            ),
        )
    }

    /// Computes CapCut's natural outer bubble rect around a laid-out text content box `(content_w, content_h)`
    /// centered at `center`, preserving `textRect` margins without excessive aspect distortion.
    #[must_use]
    pub fn compute_outer_rect(&self, content_w: f32, content_h: f32, center: Pos2) -> (Rect, Pos2) {
        let sw = self.natural_size[0].max(16.0);
        let sh = self.natural_size[1].max(16.0);
        let [tx, ty, tw, th] = self.text_rect;
        let tw = tw.clamp(sw * 0.20, sw);
        let th = th.clamp(sh * 0.20, sh);

        let want_w = (content_w + 14.0).max(28.0);
        let want_h = (content_h + 10.0).max(18.0);
        let mut sx = want_w / tw;
        let mut sy = want_h / th;

        // Keep bubble proportions natural (prevent extreme squashing on circular/cloud/tall bubbles
        // while allowing wide news bars and long single-line captions to stretch cleanly).
        let max_ratio = 1.65_f32;
        if sx > sy * max_ratio {
            sy = sx / max_ratio;
        } else if sy > sx * max_ratio {
            sx = sy / max_ratio;
        }

        let outer_w = (sw * sx).clamp(content_w + 16.0, 1400.0);
        let outer_h = (sh * sy).clamp(content_h + 12.0, 1000.0);
        let rect = Rect::from_center_size(center, egui::Vec2::new(outer_w, outer_h));

        // Text center sits at the center of `textRect` inside the outer bubble sprite.
        let tr_cx_frac = (tx + tw * 0.5) / sw;
        let tr_cy_frac = (ty + th * 0.5) / sh;
        let text_center = Pos2::new(
            rect.min.x + outer_w * tr_cx_frac,
            rect.min.y + outer_h * tr_cy_frac,
        );
        (rect, text_center)
    }
}

/// Returns the cached CapCut Desktop 10.0 `Text > Bubble` catalog (up to `241` real bubbles when
/// CapCut Desktop is installed locally; empty slice otherwise so callers fall back to vector presets).
pub fn capcut_bubble_catalog() -> &'static [CapCutBubbleEntry] {
    static CATALOG: OnceLock<Vec<CapCutBubbleEntry>> = OnceLock::new();
    CATALOG.get_or_init(load_capcut_bubble_catalog).as_slice()
}

/// Finds a live CapCut bubble entry by `effect_id`.
#[must_use]
pub fn find_capcut_bubble_by_id(effect_id: &str) -> Option<&'static CapCutBubbleEntry> {
    capcut_bubble_catalog()
        .iter()
        .find(|e| e.effect_id == effect_id)
}

/// Resolves `content.json` (`textRect`) + `infoSticker.lua` (`source` / `autoAtlas` `data`)
/// inside a cached CapCut bubble effect directory.
#[must_use]
pub fn resolve_bubble_package_spec(effect_dir: &Path) -> Option<BubblePackageSpec> {
    let lua_path = effect_dir.join("infoSticker.lua");
    let lua = std::fs::read_to_string(&lua_path).ok()?;
    let source_rel = extract_lua_quoted_field(&lua, "source")?;
    let image_path = effect_dir.join(source_rel.replace('/', std::path::MAIN_SEPARATOR_STR));
    if !image_path.is_file() {
        return None;
    }

    let text_rect = std::fs::read_to_string(effect_dir.join("content.json"))
        .ok()
        .and_then(|s| extract_json_f32_quad(&s, "textRect"));

    let mut atlas_frames = Vec::new();
    if lua.contains("autoAtlas")
        && let Some(data_rel) = extract_lua_quoted_field(&lua, "data")
    {
        let data_path = effect_dir.join(data_rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        if let Ok(atlas_json) = std::fs::read_to_string(&data_path) {
            atlas_frames = parse_texturepacker_atlas_frames(&atlas_json);
        }
    }

    Some(BubblePackageSpec {
        image_path,
        text_rect,
        atlas_frames,
    })
}

/// Background-threaded GPU texture cache for CapCut `Text > Bubble` card thumbnails (`124×124`)
/// and active Player bubble PNG/AutoAtlas sprites.
pub struct BubbleTextureCache {
    thumbs: HashMap<String, (TextureHandle, [usize; 2])>,
    thumb_lru: VecDeque<String>,
    thumb_in_flight: HashSet<String>,
    thumb_failed: HashSet<String>,
    thumb_tx: Option<mpsc::Sender<(String, PathBuf, egui::Context)>>,
    thumb_rx: Option<mpsc::Receiver<(String, Option<DecodedFontPreview>)>>,

    player_assets: HashMap<String, LoadedBubblePlayerAsset>,
    player_in_flight: HashSet<String>,
    player_failed: HashSet<String>,
    player_tx: Option<mpsc::Sender<(String, PathBuf, egui::Context)>>,
    player_rx: Option<mpsc::Receiver<(String, Option<DecodedPlayerBubblePayload>)>>,
}

struct DecodedPlayerBubblePayload {
    decoded: DecodedFontPreview,
    natural_size: [f32; 2],
    text_rect: [f32; 4],
    atlas_frames: Vec<BubbleAtlasFrame>,
    light_interior: bool,
}

const THUMB_LRU_MAX: usize = 160;
const PLAYER_CACHE_MAX: usize = 24;

impl Default for BubbleTextureCache {
    fn default() -> Self {
        Self {
            thumbs: HashMap::new(),
            thumb_lru: VecDeque::new(),
            thumb_in_flight: HashSet::new(),
            thumb_failed: HashSet::new(),
            thumb_tx: None,
            thumb_rx: None,
            player_assets: HashMap::new(),
            player_in_flight: HashSet::new(),
            player_failed: HashSet::new(),
            player_tx: None,
            player_rx: None,
        }
    }
}

impl BubbleTextureCache {
    fn ensure_thumb_worker(&mut self) {
        if self.thumb_tx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel::<(String, PathBuf, egui::Context)>();
        let (rtx, rrx) = mpsc::channel::<(String, Option<DecodedFontPreview>)>();
        std::thread::Builder::new()
            .name("alur-bubble-thumb-wic".to_owned())
            .spawn(move || {
                while let Ok((key, path, ctx)) = rx.recv() {
                    // 124px Retina max dimension matches CapCut's `62×62` @ `2×` DPI crisply.
                    let decoded = decode_image_rgba_fitted(&path, 124);
                    let _ = rtx.send((key, decoded));
                    ctx.request_repaint();
                }
            })
            .ok();
        self.thumb_tx = Some(tx);
        self.thumb_rx = Some(rrx);
    }

    fn ensure_player_worker(&mut self) {
        if self.player_tx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel::<(String, PathBuf, egui::Context)>();
        let (rtx, rrx) = mpsc::channel::<(String, Option<DecodedPlayerBubblePayload>)>();
        std::thread::Builder::new()
            .name("alur-bubble-player-wic".to_owned())
            .spawn(move || {
                while let Ok((effect_id, effect_dir, ctx)) = rx.recv() {
                    let payload = decode_player_bubble_package(&effect_dir);
                    let _ = rtx.send((effect_id, payload));
                    ctx.request_repaint();
                }
            })
            .ok();
        self.player_tx = Some(tx);
        self.player_rx = Some(rrx);
    }

    /// Drains finished background decodes and uploads textures to `ctx`.
    pub fn poll_uploads(&mut self, ctx: &egui::Context) {
        let mut uploaded = 0usize;
        if let Some(rx) = &self.thumb_rx {
            while uploaded < 24 {
                let Ok((key, decoded)) = rx.try_recv() else {
                    break;
                };
                self.thumb_in_flight.remove(&key);
                if let Some(img) = decoded {
                    let color = ColorImage::from_rgba_unmultiplied([img.width, img.height], &img.rgba);
                    let tex = ctx.load_texture(
                        format!("capcut_bubble_thumb_{key}"),
                        color,
                        TextureOptions::LINEAR,
                    );
                    self.thumbs.insert(key.clone(), (tex, [img.width, img.height]));
                    self.thumb_lru.retain(|k| k != &key);
                    self.thumb_lru.push_back(key);
                    while self.thumb_lru.len() > THUMB_LRU_MAX {
                        if let Some(old) = self.thumb_lru.pop_front() {
                            self.thumbs.remove(&old);
                        }
                    }
                    uploaded += 1;
                } else {
                    self.thumb_failed.insert(key);
                }
            }
        }
        if let Some(rx) = &self.player_rx {
            while let Ok((effect_id, payload)) = rx.try_recv() {
                self.player_in_flight.remove(&effect_id);
                if let Some(p) = payload {
                    let color = ColorImage::from_rgba_unmultiplied(
                        [p.decoded.width, p.decoded.height],
                        &p.decoded.rgba,
                    );
                    let tex = ctx.load_texture(
                        format!("capcut_bubble_player_{effect_id}"),
                        color,
                        TextureOptions::LINEAR,
                    );
                    if self.player_assets.len() >= PLAYER_CACHE_MAX
                        && let Some(first_k) = self.player_assets.keys().next().cloned()
                    {
                        self.player_assets.remove(&first_k);
                    }
                    self.player_assets.insert(
                        effect_id,
                        LoadedBubblePlayerAsset {
                            texture: tex,
                            tex_size: [p.decoded.width as f32, p.decoded.height as f32],
                            natural_size: p.natural_size,
                            text_rect: p.text_rect,
                            atlas_frames: p.atlas_frames,
                            light_interior: p.light_interior,
                        },
                    );
                } else {
                    self.player_failed.insert(effect_id);
                }
            }
        }
    }

    /// Returns cached `(TextureHandle, [w, h])` for a Bubble card thumbnail or queues async WIC decode.
    pub fn get_or_request_thumb(
        &mut self,
        ctx: &egui::Context,
        effect_id: &str,
        thumb_path: &Path,
    ) -> Option<(TextureHandle, [usize; 2])> {
        if let Some((tex, sz)) = self.thumbs.get(effect_id) {
            return Some((tex.clone(), *sz));
        }
        if self.thumb_failed.contains(effect_id) || self.thumb_in_flight.contains(effect_id) {
            return None;
        }
        self.ensure_thumb_worker();
        if let Some(tx) = &self.thumb_tx {
            self.thumb_in_flight.insert(effect_id.to_owned());
            let _ = tx.send((effect_id.to_owned(), thumb_path.to_path_buf(), ctx.clone()));
        }
        None
    }

    /// Returns the GPU-uploaded Player bubble sprite asset for `effect_id` (sync fast-path on first hit
    /// when cache is cold so clicking a bubble shows instantly in the very next Player frame!).
    pub fn get_or_load_player_asset(
        &mut self,
        ctx: &egui::Context,
        effect_id: &str,
    ) -> Option<LoadedBubblePlayerAsset> {
        if let Some(asset) = self.player_assets.get(effect_id) {
            return Some(asset.clone());
        }
        if self.player_failed.contains(effect_id) {
            return None;
        }
        let entry = find_capcut_bubble_by_id(effect_id)?;
        let eff_dir = entry.effect_dir.as_ref()?;
        if !self.player_in_flight.contains(effect_id) {
            // Decode active selected bubble immediately on first select (1 small PNG ~25-60KB = <3ms)
            // so the user never sees a blank frame when clicking a bubble card!
            if let Some(p) = decode_player_bubble_package(eff_dir) {
                let color = ColorImage::from_rgba_unmultiplied(
                    [p.decoded.width, p.decoded.height],
                    &p.decoded.rgba,
                );
                let tex = ctx.load_texture(
                    format!("capcut_bubble_player_{effect_id}"),
                    color,
                    TextureOptions::LINEAR,
                );
                if self.player_assets.len() >= PLAYER_CACHE_MAX
                    && let Some(first_k) = self.player_assets.keys().next().cloned()
                {
                    self.player_assets.remove(&first_k);
                }
                let asset = LoadedBubblePlayerAsset {
                    texture: tex,
                    tex_size: [p.decoded.width as f32, p.decoded.height as f32],
                    natural_size: p.natural_size,
                    text_rect: p.text_rect,
                    atlas_frames: p.atlas_frames,
                    light_interior: p.light_interior,
                };
                self.player_assets.insert(effect_id.to_owned(), asset.clone());
                return Some(asset);
            }
            self.player_failed.insert(effect_id.to_owned());
        }
        None
    }
}

fn decode_player_bubble_package(effect_dir: &Path) -> Option<DecodedPlayerBubblePayload> {
    let spec = resolve_bubble_package_spec(effect_dir)?;
    let decoded = decode_image_rgba_native(&spec.image_path)?;
    let (natural_w, natural_h) = if let Some(f0) = spec.atlas_frames.first() {
        (f0.source_w.max(16.0), f0.source_h.max(16.0))
    } else {
        (decoded.width as f32, decoded.height as f32)
    };
    let text_rect = spec
        .text_rect
        .unwrap_or([natural_w * 0.14, natural_h * 0.18, natural_w * 0.72, natural_h * 0.64]);

    // Sample pixel region corresponding to `textRect` (inside frame 0 for atlases) to determine
    // whether the bubble interior is bright/opaque (white notepad/cloud -> dark ink) or dark.
    let (sample_ox, sample_oy) = if let Some(f0) = spec.atlas_frames.first() {
        (f0.x, f0.y)
    } else {
        (0.0, 0.0)
    };
    let light_interior = estimate_text_rect_is_light(
        &decoded,
        sample_ox + text_rect[0],
        sample_oy + text_rect[1],
        text_rect[2],
        text_rect[3],
    );

    Some(DecodedPlayerBubblePayload {
        decoded,
        natural_size: [natural_w, natural_h],
        text_rect,
        atlas_frames: spec.atlas_frames,
        light_interior,
    })
}

fn estimate_text_rect_is_light(
    img: &DecodedFontPreview,
    rx: f32,
    ry: f32,
    rw: f32,
    rh: f32,
) -> bool {
    if img.width == 0 || img.height == 0 || rw <= 1.0 || rh <= 1.0 {
        return false;
    }
    let x0 = (rx + rw * 0.20).floor().clamp(0.0, (img.width - 1) as f32) as usize;
    let x1 = (rx + rw * 0.80).ceil().clamp((x0 + 1) as f32, img.width as f32) as usize;
    let y0 = (ry + rh * 0.20).floor().clamp(0.0, (img.height - 1) as f32) as usize;
    let y1 = (ry + rh * 0.80).ceil().clamp((y0 + 1) as f32, img.height as f32) as usize;
    let step_x = ((x1 - x0) / 12).max(1);
    let step_y = ((y1 - y0) / 12).max(1);
    let mut sum_a = 0.0_f64;
    let mut sum_luma = 0.0_f64;
    let mut count = 0usize;
    let mut y = y0;
    while y < y1 {
        let mut x = x0;
        while x < x1 {
            let p = (y * img.width + x) * 4;
            if p + 3 < img.rgba.len() {
                let r = f64::from(img.rgba[p]) / 255.0;
                let g = f64::from(img.rgba[p + 1]) / 255.0;
                let b = f64::from(img.rgba[p + 2]) / 255.0;
                let a = f64::from(img.rgba[p + 3]) / 255.0;
                sum_a += a;
                sum_luma += (0.299 * r + 0.587 * g + 0.114 * b) * a;
                count += 1;
            }
            x += step_x;
        }
        y += step_y;
    }
    if count == 0 {
        return false;
    }
    let avg_a = sum_a / (count as f64);
    if avg_a < 0.45 {
        return false;
    }
    let avg_luma = sum_luma / sum_a.max(1e-6);
    avg_luma > 0.62
}

/// Global thread-safe helper to poll/fetch CapCut bubble textures stored inside `egui::Context` temp data.
pub fn with_bubble_texture_cache<R>(
    ctx: &egui::Context,
    f: impl FnOnce(&mut BubbleTextureCache) -> R,
) -> R {
    use std::sync::{Arc, Mutex};
    let id = egui::Id::NULL.with("ed_capcut_bubble_tex_cache_v1");
    let cell = ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with::<Arc<Mutex<BubbleTextureCache>>>(id, || {
            Arc::new(Mutex::new(BubbleTextureCache::default()))
        })
        .clone()
    });
    let mut guard = cell.lock().unwrap_or_else(|e| e.into_inner());
    guard.poll_uploads(ctx);
    f(&mut guard)
}

// ============================================================================
// CapCut `ressdk_db` discovery & read-only `winsqlite3.dll` loader
// ============================================================================

pub(super) fn capcut_user_cache_root() -> Option<PathBuf> {
    let local_app = std::env::var_os("LOCALAPPDATA")?;
    let root = PathBuf::from(local_app).join("CapCut").join("User Data").join("Cache");
    root.is_dir().then_some(root)
}

#[cfg(windows)]
pub(super) fn list_capcut_ressdk_dbs(cache_root: &Path) -> Vec<PathBuf> {
    let db_root = cache_root.join("ressdk_db");
    let Ok(rd) = std::fs::read_dir(&db_root) else {
        return Vec::new();
    };
    let mut candidates: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    for entry in rd.flatten() {
        let db_path = entry.path().join("rp.db");
        if db_path.is_file() {
            let mtime = std::fs::metadata(&db_path)
                .and_then(|m| m.modified())
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            candidates.push((mtime, db_path));
        }
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0));
    candidates.into_iter().map(|(_, p)| p).collect()
}

#[cfg(windows)]
fn load_capcut_bubble_catalog() -> Vec<CapCutBubbleEntry> {
    let Some(cache_root) = capcut_user_cache_root() else {
        return Vec::new();
    };
    let candidates = list_capcut_ressdk_dbs(&cache_root);

    let img_dir = cache_root.join("image");
    let eff_dir = cache_root.join("effect");

    // Collect all cached `2052` panel responses across CapCut profile DBs and pick the one whose
    // signed `cover_url` MD5s match the most files in `Cache\image` (backfilling any remaining
    // thumbnails from sibling rows by `effect_id`).
    let mut best: Vec<CapCutBubbleEntry> = Vec::new();
    let mut best_thumb_hits = 0usize;
    let mut thumb_by_id: HashMap<String, PathBuf> = HashMap::new();

    for db_path in candidates {
        for json_body in read_bubble_panel_jsons_from_sqlite(&db_path) {
            let entries = parse_capcut_bubble_panel_json(&json_body, Some(&img_dir), Some(&eff_dir));
            if entries.is_empty() {
                continue;
            }
            for e in &entries {
                if let Some(ref tp) = e.thumb_path {
                    thumb_by_id.entry(e.effect_id.clone()).or_insert_with(|| tp.clone());
                }
            }
            let hits = entries.iter().filter(|e| e.thumb_path.is_some()).count();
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
        if e.thumb_path.is_none()
            && let Some(tp) = thumb_by_id.get(&e.effect_id)
        {
            e.thumb_path = Some(tp.clone());
        }
    }
    best
}

#[cfg(not(windows))]
fn load_capcut_bubble_catalog() -> Vec<CapCutBubbleEntry> {
    Vec::new()
}

#[cfg(windows)]
fn read_bubble_panel_jsons_from_sqlite(db_path: &Path) -> Vec<String> {
    query_capcut_http_cache_sqlite(
        db_path,
        "SELECT response_body FROM http_cache \
         WHERE url LIKE '/artist/v1/panel/get_panel_info_%' \
         AND length(response_body) BETWEEN 150000 AND 1500000 \
         ORDER BY timestamp DESC",
        |text| {
            text.contains("\"2052\"")
                && (text.contains("\"effect_type\":49") || text.contains("\"effect_type\": 49"))
        },
    )
}

#[cfg(windows)]
pub(super) fn query_capcut_http_cache_sqlite(
    db_path: &Path,
    sql_query: &str,
    predicate: impl Fn(&str) -> bool,
) -> Vec<String> {
    use std::ffi::{c_char, c_int, c_void, CString};

    const SQLITE_OK: c_int = 0;
    const SQLITE_ROW: c_int = 100;
    const SQLITE_OPEN_READONLY: c_int = 0x0000_0001;

    type Hmodule = *mut c_void;
    type Sqlite3 = *mut c_void;
    type Sqlite3Stmt = *mut c_void;

    unsafe extern "system" {
        fn LoadLibraryW(lp_lib_file_name: *const u16) -> Hmodule;
        fn GetProcAddress(h_module: Hmodule, lp_proc_name: *const c_char) -> *const c_void;
        fn FreeLibrary(h_lib_module: Hmodule) -> c_int;
    }

    type FnOpenV2 = unsafe extern "C" fn(*const c_char, *mut Sqlite3, c_int, *const c_char) -> c_int;
    type FnPrepareV2 =
        unsafe extern "C" fn(Sqlite3, *const c_char, c_int, *mut Sqlite3Stmt, *mut *const c_char) -> c_int;
    type FnStep = unsafe extern "C" fn(Sqlite3Stmt) -> c_int;
    type FnColumnBlob = unsafe extern "C" fn(Sqlite3Stmt, c_int) -> *const u8;
    type FnColumnBytes = unsafe extern "C" fn(Sqlite3Stmt, c_int) -> c_int;
    type FnFinalize = unsafe extern "C" fn(Sqlite3Stmt) -> c_int;
    type FnClose = unsafe extern "C" fn(Sqlite3) -> c_int;

    let dll_name: Vec<u16> = "winsqlite3.dll\0".encode_utf16().collect();
    let hmod = unsafe { LoadLibraryW(dll_name.as_ptr()) };
    if hmod.is_null() {
        return Vec::new();
    }

    macro_rules! load_sym {
        ($name:literal, $ty:ty) => {{
            let Ok(sym) = CString::new($name) else {
                unsafe { FreeLibrary(hmod) };
                return Vec::new();
            };
            let ptr = unsafe { GetProcAddress(hmod, sym.as_ptr()) };
            if ptr.is_null() {
                unsafe { FreeLibrary(hmod) };
                return Vec::new();
            }
            unsafe { std::mem::transmute::<*const c_void, $ty>(ptr) }
        }};
    }

    let sqlite3_open_v2 = load_sym!("sqlite3_open_v2", FnOpenV2);
    let sqlite3_prepare_v2 = load_sym!("sqlite3_prepare_v2", FnPrepareV2);
    let sqlite3_step = load_sym!("sqlite3_step", FnStep);
    let sqlite3_column_blob = load_sym!("sqlite3_column_blob", FnColumnBlob);
    let sqlite3_column_bytes = load_sym!("sqlite3_column_bytes", FnColumnBytes);
    let sqlite3_finalize = load_sym!("sqlite3_finalize", FnFinalize);
    let sqlite3_close = load_sym!("sqlite3_close", FnClose);

    let db_utf8 = db_path.to_string_lossy();
    let Ok(c_path) = CString::new(db_utf8.as_ref()) else {
        unsafe { FreeLibrary(hmod) };
        return Vec::new();
    };
    let mut db: Sqlite3 = std::ptr::null_mut();
    let rc = unsafe { sqlite3_open_v2(c_path.as_ptr(), &mut db, SQLITE_OPEN_READONLY, std::ptr::null()) };
    if rc != SQLITE_OK || db.is_null() {
        if !db.is_null() {
            unsafe { sqlite3_close(db) };
        }
        unsafe { FreeLibrary(hmod) };
        return Vec::new();
    }

    let Ok(sql) = CString::new(sql_query) else {
        unsafe {
            sqlite3_close(db);
            FreeLibrary(hmod);
        }
        return Vec::new();
    };
    let mut stmt: Sqlite3Stmt = std::ptr::null_mut();
    let mut found: Vec<String> = Vec::new();
    if unsafe { sqlite3_prepare_v2(db, sql.as_ptr(), -1, &mut stmt, std::ptr::null_mut()) } == SQLITE_OK
        && !stmt.is_null()
    {
        while unsafe { sqlite3_step(stmt) } == SQLITE_ROW {
            let n = unsafe { sqlite3_column_bytes(stmt, 0) };
            let ptr = unsafe { sqlite3_column_blob(stmt, 0) };
            if n > 0 && !ptr.is_null() {
                let slice = unsafe { std::slice::from_raw_parts(ptr, n as usize) };
                if let Ok(text) = std::str::from_utf8(slice)
                    && predicate(text)
                {
                    found.push(text.to_owned());
                }
            }
        }
        unsafe { sqlite3_finalize(stmt) };
    }
    unsafe {
        sqlite3_close(db);
        FreeLibrary(hmod);
    }
    found
}

// ============================================================================
// Pure-Rust JSON + Lua parsers & RFC 1321 MD5 (zero external crate deps)
// ============================================================================

/// Parses CapCut's `2052` (`effect_type == 49`) `effect_item_list` JSON response into ordered
/// `CapCutBubbleEntry` records, resolving cached thumbnail and effect package paths when present.
#[must_use]
pub fn parse_capcut_bubble_panel_json(
    json: &str,
    image_cache_dir: Option<&Path>,
    effect_cache_dir: Option<&Path>,
) -> Vec<CapCutBubbleEntry> {
    let Some(cat_pos) = json.find("\"2052\"") else {
        return Vec::new();
    };
    let tail = &json[cat_pos..];
    let Some(list_key) = tail.find("\"effect_item_list\"") else {
        return Vec::new();
    };
    let after_key = &tail[list_key + "\"effect_item_list\"".len()..];
    let Some(arr_start) = after_key.find('[') else {
        return Vec::new();
    };
    let bytes = after_key.as_bytes();
    let mut i = arr_start + 1;
    let mut out = Vec::new();

    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] == b']' {
            break;
        }
        if bytes[i] != b'{' {
            break;
        }
        let obj_start = i;
        let Some(obj_end) = find_matching_brace(bytes, obj_start) else {
            break;
        };
        let obj = &after_key[obj_start..=obj_end];
        i = obj_end + 1;

        let Some(effect_id) = extract_json_string(obj, "effect_id")
            .or_else(|| extract_json_string(obj, "id"))
        else {
            continue;
        };
        let title = extract_json_string(obj, "title").unwrap_or_default();
        let md5 = extract_json_string(obj, "md5").unwrap_or_default();
        let commercial_free = extract_json_bool(obj, "is_business").unwrap_or(true);
        let small_url = extract_json_string(obj, "small");
        let static_url = extract_json_string(obj, "static_img");

        let thumb_path = image_cache_dir.and_then(|dir| {
            for url in [&small_url, &static_url].into_iter().flatten() {
                if !url.is_empty() {
                    let h = md5_hex(url.as_bytes());
                    let p = dir.join(h);
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
            None
        });
        let effect_dir = effect_cache_dir.and_then(|dir| {
            if md5.is_empty() {
                return None;
            }
            let p = dir.join(&effect_id).join(&md5);
            p.is_dir().then_some(p)
        });

        out.push(CapCutBubbleEntry {
            index: out.len(),
            effect_id,
            title,
            md5,
            commercial_free,
            thumb_path,
            effect_dir,
        });
    }
    out
}

pub(super) fn find_matching_brace(bytes: &[u8], open_idx: usize) -> Option<usize> {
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
                b'{' => depth += 1,
                b'}' => {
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

pub(super) fn extract_json_string(src: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let mut offset = 0usize;
    while let Some(pos) = src[offset..].find(&needle) {
        let after = offset + pos + needle.len();
        let rest = &src[after..];
        let trimmed = rest.trim_start();
        if let Some(after_colon) = trimmed.strip_prefix(':') {
            let val = after_colon.trim_start();
            if val.starts_with('"') {
                return decode_json_quoted_string(val).map(|(s, _)| s);
            }
        }
        offset = after;
    }
    None
}

pub(super) fn extract_json_bool(src: &str, key: &str) -> Option<bool> {
    let needle = format!("\"{key}\"");
    let mut offset = 0usize;
    while let Some(pos) = src[offset..].find(&needle) {
        let after = offset + pos + needle.len();
        let rest = src[after..].trim_start();
        if let Some(after_colon) = rest.strip_prefix(':') {
            let val = after_colon.trim_start();
            if val.starts_with("true") {
                return Some(true);
            }
            if val.starts_with("false") {
                return Some(false);
            }
        }
        offset = after;
    }
    None
}

pub(super) fn extract_json_f32(src: &str, key: &str) -> Option<f32> {
    let needle = format!("\"{key}\"");
    let mut offset = 0usize;
    while let Some(pos) = src[offset..].find(&needle) {
        let after = offset + pos + needle.len();
        let rest = src[after..].trim_start();
        if let Some(after_colon) = rest.strip_prefix(':') {
            let val = after_colon.trim_start();
            let end = val
                .find(|c: char| !matches!(c, '0'..='9' | '-' | '+' | '.' | 'e' | 'E'))
                .unwrap_or(val.len());
            if let Ok(num) = val[..end].parse::<f32>() {
                return Some(num);
            }
        }
        offset = after;
    }
    None
}

fn extract_json_f32_quad(src: &str, key: &str) -> Option<[f32; 4]> {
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
    if nums.len() >= 4 {
        Some([nums[0], nums[1], nums[2], nums[3]])
    } else {
        None
    }
}

fn decode_json_quoted_string(s: &str) -> Option<(String, usize)> {
    let bytes = s.as_bytes();
    if bytes.first().copied() != Some(b'"') {
        return None;
    }
    let mut out = String::new();
    let mut i = 1usize;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => return Some((out, i + 1)),
            b'\\' => {
                i += 1;
                if i >= bytes.len() {
                    return None;
                }
                match bytes[i] {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' if i + 4 < bytes.len() => {
                        let hex = std::str::from_utf8(&bytes[i + 1..i + 5]).ok()?;
                        if let Ok(code) = u32::from_str_radix(hex, 16)
                            && let Some(ch) = char::from_u32(code)
                        {
                            out.push(ch);
                        }
                        i += 4;
                    }
                    other => out.push(other as char),
                }
                i += 1;
            }
            _ => {
                let rest = &s[i..];
                let ch = rest.chars().next()?;
                out.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    None
}

fn extract_lua_quoted_field(lua: &str, key: &str) -> Option<String> {
    let mut offset = 0usize;
    while let Some(pos) = lua[offset..].find(key) {
        let abs = offset + pos;
        let before_ok = abs == 0
            || !lua.as_bytes()[abs - 1].is_ascii_alphanumeric() && lua.as_bytes()[abs - 1] != b'_';
        let after = abs + key.len();
        if before_ok {
            let rest = lua[after..].trim_start();
            if let Some(after_eq) = rest.strip_prefix('=') {
                let val = after_eq.trim_start();
                if val.starts_with('"') {
                    return decode_json_quoted_string(val).map(|(s, _)| s);
                }
            }
        }
        offset = after;
    }
    None
}

fn parse_texturepacker_atlas_frames(json: &str) -> Vec<BubbleAtlasFrame> {
    let Some(fpos) = json.find("\"frames\"") else {
        return Vec::new();
    };
    let tail = &json[fpos + "\"frames\"".len()..];
    let Some(arr_start) = tail.find('[') else {
        return Vec::new();
    };
    let bytes = tail.as_bytes();
    let mut i = arr_start + 1;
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
        let item = &tail[i..=end];
        i = end + 1;

        let frame_obj = item
            .find("\"frame\"")
            .and_then(|p| item[p..].find('{').map(|o| p + o))
            .and_then(|s| find_matching_brace(item.as_bytes(), s).map(|e| &item[s..=e]));
        let src_obj = item
            .find("\"sourceSize\"")
            .and_then(|p| item[p..].find('{').map(|o| p + o))
            .and_then(|s| find_matching_brace(item.as_bytes(), s).map(|e| &item[s..=e]));
        if let Some(fo) = frame_obj {
            let x = extract_json_f32(fo, "x").unwrap_or(0.0);
            let y = extract_json_f32(fo, "y").unwrap_or(0.0);
            let w = extract_json_f32(fo, "w").unwrap_or(0.0);
            let h = extract_json_f32(fo, "h").unwrap_or(0.0);
            let (sw, sh) = src_obj.map_or((w, h), |so| {
                (
                    extract_json_f32(so, "w").unwrap_or(w),
                    extract_json_f32(so, "h").unwrap_or(h),
                )
            });
            if w > 0.5 && h > 0.5 {
                out.push(BubbleAtlasFrame {
                    x,
                    y,
                    w,
                    h,
                    source_w: sw,
                    source_h: sh,
                });
            }
        }
    }
    out
}

/// Pure-Rust RFC 1321 MD5 lowercase hex digest (zero external crates).
#[must_use]
pub fn md5_hex(input: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];

    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity(input.len() + 72);
    msg.extend_from_slice(input);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());

    let mut a0: u32 = 0x6745_2301;
    let mut b0: u32 = 0xefcd_ab89;
    let mut c0: u32 = 0x98ba_dcfe;
    let mut d0: u32 = 0x1032_5476;

    for chunk in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for (idx, word) in m.iter_mut().enumerate() {
            let off = idx * 4;
            *word = u32::from_le_bytes([chunk[off], chunk[off + 1], chunk[off + 2], chunk[off + 3]]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let temp = d;
            d = c;
            c = b;
            let sum = a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]);
            b = b.wrapping_add(sum.rotate_left(S[i]));
            a = temp;
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut digest = [0u8; 16];
    digest[0..4].copy_from_slice(&a0.to_le_bytes());
    digest[4..8].copy_from_slice(&b0.to_le_bytes());
    digest[8..12].copy_from_slice(&c0.to_le_bytes());
    digest[12..16].copy_from_slice(&d0.to_le_bytes());

    let mut hex = String::with_capacity(32);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(hex, "{b:02x}");
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_and_capcut_bubble_json_and_live_cache_work() {
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");

        let sample = r#"{"data":{"category_resources":{"2052":{"effect_item_list":[{"common_attr":{"id":"7446994129516596485","effect_id":"7446994129516596485","effect_type":49,"title":"会话103","md5":"789776faf5e33ba8088b346060b21f8a","is_business":true,"cover_url":{"small":"https:\/\/example.com\/a?x=1\u0026y=2"}}}]}}}}"#;
        let parsed = parse_capcut_bubble_panel_json(sample, None, None);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].effect_id, "7446994129516596485");
        assert_eq!(parsed[0].title, "会话103");
        assert!(parsed[0].commercial_free);

        // When CapCut Desktop is installed on this Windows host, verify all 241 real bubbles load!
        let live = capcut_bubble_catalog();
        if !live.is_empty() {
            assert!(live.len() >= 200, "expected full CapCut 241 bubble catalog, got {}", live.len());
            assert_eq!(live[0].effect_id, "7446994129516596485");
            assert!(live[0].thumb_path.as_ref().is_some_and(|p| p.is_file()));
            if let Some(dir) = &live[0].effect_dir {
                let pkg = resolve_bubble_package_spec(dir).expect("bubble 0 package must resolve");
                assert!(pkg.image_path.is_file());
                assert!(pkg.text_rect.is_some());
            }
        }
    }
}
