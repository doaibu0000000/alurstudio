//! Zero-dependency runtime CapCut Desktop `10.2.0.4372` `Stickers` catalog, `Cache/image` WebP
//! thumbnail loader, and high-res transparent RGBA PNG export bridge
//! (`ressdk_db` panel `4952857189624A7B67341B4DE51BAD3E`, `effect_type = 2`).
//!
//! Reads the user's local CapCut Desktop cache strictly read-only at runtime (never ships or
//! modifies proprietary CapCut files):
//! - Catalog metadata across all cached CapCut `10.2.0.4372` sticker categories via dynamic
//!   `winsqlite3.dll` from `%LOCALAPPDATA%\CapCut\User Data\Cache\ressdk_db\*\rp.db`.
//! - Card thumbnails (`static_img` / `small` transparent WebP, typically `600×600` to `800×800`)
//!   resolved via pure-Rust RFC 1321 MD5 of the URL path tail (`md5(uri_tail)`) into
//!   `%LOCALAPPDATA%\CapCut\User Data\Cache\image\<md5>` and decoded off-thread with Windows WIC.
//! - On Timeline insertion or drag-drop, exports a cached high-res transparent RGBA PNG
//!   (up to `512px`, preserving exact aspect ratio & alpha) into AlurStudio's temp sticker cache
//!   so live Player compositing and FFmpeg Export render the exact CapCut sticker crisply.

#![allow(dead_code)]

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};

use capcut_core::editor::{StickerTreeChild, StickerTreeGroup};
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};

#[cfg(windows)]
use super::bubble_catalog_win::{
    append_by_category_tsv, capcut_ressdk_fingerprint, capcut_user_cache_root,
    list_capcut_ressdk_dbs, parse_by_category_tsv_line, query_capcut_http_cache_fast,
    read_catalog_cache_tsv, sanitize_tsv_field, write_catalog_cache_tsv,
};
use super::bubble_catalog_win::{
    AsyncCatalog, extract_json_bool, extract_json_string, find_matching_brace, md5_hex,
    resolve_capcut_image_cached,
};
use super::font_preview_wic::{
    DecodedAnimFrame, DecodedFontPreview, decode_animated_image_frames_fitted,
    decode_image_rgba_fitted,
};
use super::sticker_raster::write_rgba_png;

/// One real CapCut Desktop `10.2.0.4372` `Stickers` catalog entry (`effect_type = 2`).
#[derive(Clone, Debug)]
pub struct CapCutStickerEntry {
    pub effect_id: String,
    pub title: String,
    pub pro: bool,
    pub commercial_free: bool,
    pub category_ids: Vec<String>,
    pub category_keywords: String,
    pub thumb_path: PathBuf,
    /// Optional local animated `.awebp` (`small` cover with `ANIM`/`ANMF` chunks) for live
    /// multi-frame playback in Player preview and Timeline compositing.
    pub anim_path: Option<PathBuf>,
    pub default_duration_secs: f64,
}

/// Deduplicated, category-indexed catalog of locally cached CapCut `10.2.0.4372` stickers.
#[derive(Default, Debug)]
pub struct CapCutStickerCatalog {
    pub all: Vec<CapCutStickerEntry>,
    pub by_category: HashMap<String, Vec<usize>>,
    pub by_id: HashMap<String, usize>,
}

impl CapCutStickerCatalog {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    #[must_use]
    pub fn find_by_id(&self, effect_id: &str) -> Option<&CapCutStickerEntry> {
        self.by_id.get(effect_id).and_then(|&idx| self.all.get(idx))
    }

    #[must_use]
    pub fn items_for_category(
        &self,
        child: StickerTreeChild,
        commercial_only: bool,
    ) -> Vec<&CapCutStickerEntry> {
        let Some(cid) = child.capcut_category_id() else {
            return Vec::new();
        };
        let Some(indices) = self.by_category.get(cid) else {
            return Vec::new();
        };
        indices
            .iter()
            .filter_map(|&idx| self.all.get(idx))
            .filter(|e| !commercial_only || e.commercial_free)
            .collect()
    }

    #[must_use]
    pub fn search(&self, query: &str, commercial_only: bool) -> Vec<&CapCutStickerEntry> {
        let q = query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return self
                .all
                .iter()
                .filter(|e| !commercial_only || e.commercial_free)
                .collect();
        }
        self.all
            .iter()
            .filter(|e| {
                (!commercial_only || e.commercial_free)
                    && (e.title.to_ascii_lowercase().contains(&q)
                        || e.category_keywords.contains(&q)
                        || e.effect_id == q)
            })
            .collect()
    }
}

static STICKER_CATALOG: AsyncCatalog<CapCutStickerCatalog> = AsyncCatalog::new();

/// Non-blocking UI accessor for CapCut `10.2.0.4372` `Stickers` catalog (`0.0ms` on UI thread).
pub(super) fn try_capcut_sticker_catalog(
    ctx: &egui::Context,
) -> Option<&'static CapCutStickerCatalog> {
    STICKER_CATALOG.try_get(ctx, "alur-stickers-cat", load_capcut_sticker_catalog)
}

/// Proactively warms the `Stickers` catalog on the calling background worker thread.
pub(super) fn prewarm_capcut_sticker_catalog_on_bg(ctx: &egui::Context) {
    STICKER_CATALOG.ensure_loaded_on_bg_thread(ctx, load_capcut_sticker_catalog);
}

/// Returns the cached CapCut Desktop `10.2.0.4372` `Stickers` catalog (empty on hosts without
/// local CapCut Desktop cache so callers gracefully fall back to built-in `STICKER_CATALOG`).
pub fn capcut_sticker_catalog() -> &'static CapCutStickerCatalog {
    STICKER_CATALOG.get_blocking(load_capcut_sticker_catalog)
}

/// Finds a live CapCut `10.2.0.4372` sticker entry by `effect_id`.
#[must_use]
pub fn find_capcut_sticker_by_id(effect_id: &str) -> Option<&'static CapCutStickerEntry> {
    capcut_sticker_catalog().find_by_id(effect_id)
}

/// Computes CapCut `10.2.0.4372`'s `Cache\image\<md5>` key from a cover URL:
/// strips `?query`, takes the trailing path segment (`uri_tail`), and returns lowercase MD5 hex.
#[must_use]
pub fn uri_tail_md5_hex(url: &str) -> Option<String> {
    let base = url.split('?').next()?;
    let tail = base.rsplit('/').next()?;
    if tail.is_empty() {
        return None;
    }
    Some(md5_hex(tail.as_bytes()))
}

fn resolve_cached_url_path(image_cache_dir: &Path, url: &str) -> Option<PathBuf> {
    if url.is_empty() {
        return None;
    }
    if let Some(tail_hash) = uri_tail_md5_hex(url)
        && let Some(p) = resolve_capcut_image_cached(image_cache_dir, &tail_hash)
    {
        return Some(p);
    }
    let full_hash = md5_hex(url.as_bytes());
    resolve_capcut_image_cached(image_cache_dir, &full_hash)
}

fn is_animated_webp_file(path: &Path) -> bool {
    use std::io::Read;
    let Ok(mut f) = std::fs::File::open(path) else {
        return false;
    };
    let mut buf = [0u8; 512];
    let Ok(n) = f.read(&mut buf) else {
        return false;
    };
    let slice = &buf[..n];
    slice.len() >= 20
        && &slice[0..4] == b"RIFF"
        && &slice[8..12] == b"WEBP"
        && (slice.windows(4).any(|w| w == b"ANMF") || slice.windows(4).any(|w| w == b"ANIM"))
}

fn resolve_cached_cover_path(
    image_cache_dir: &Path,
    static_url: Option<&str>,
    small_url: Option<&str>,
) -> Option<PathBuf> {
    // Prefer `static_img` (full-resolution 600..800px transparent static WebP) over animated
    // `small` (`.awebp`) so both card thumbnails and inserted Timeline PNGs decode crisply.
    for url in [static_url, small_url].into_iter().flatten() {
        if let Some(p) = resolve_cached_url_path(image_cache_dir, url) {
            return Some(p);
        }
    }
    None
}

fn read_png_ihdr_dimensions(path: &Path) -> Option<(u32, u32)> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() < 24 || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    (w > 0 && h > 0).then_some((w, h))
}

/// Decodes a real CapCut sticker WebP (`thumb_path`) into a cached high-res transparent RGBA PNG
/// (up to `512px`, preserving exact aspect ratio and alpha) for Timeline overlay + Export.
#[must_use]
pub fn ensure_capcut_sticker_png(
    effect_id: &str,
    thumb_path: &Path,
) -> Option<(String, u32, u32)> {
    let dir = std::env::temp_dir().join("alurstudio_sticker_cache_v3");
    let _ = std::fs::create_dir_all(&dir);
    let safe_id: String = effect_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    let png_path = dir.join(format!("cc_{safe_id}.png"));
    if let Some((w, h)) = read_png_ihdr_dimensions(&png_path) {
        return Some((png_path.to_string_lossy().replace('\\', "/"), w, h));
    }
    let decoded = decode_image_rgba_fitted(thumb_path, 512)?;
    let w = decoded.width as u32;
    let h = decoded.height as u32;
    if !write_rgba_png(&png_path, w, h, &decoded.rgba) {
        return None;
    }
    Some((png_path.to_string_lossy().replace('\\', "/"), w, h))
}

/// Decodes a multi-frame animated CapCut sticker (`.awebp` / GIF) into a cached raw RGBA stream
/// resampled at a uniform `20.0 fps` grid (`50ms` step) so FFmpeg Export loops animated stickers
/// with exact timing and 100% alpha transparency (bypassing FFmpeg's single-frame WebP demuxer).
/// Returns `None` for single-frame/static stickers so Export stays on the fast static PNG path.
#[must_use]
pub fn ensure_animated_sticker_export_rawvideo(
    effect_id: &str,
    anim_path: &Path,
) -> Option<(PathBuf, u32, u32, f32)> {
    if !anim_path.is_file() {
        return None;
    }
    let frames = decode_animated_image_frames_fitted(anim_path, 512, 60)?;
    if frames.len() < 2 {
        return None;
    }
    let w = (frames[0].width as u32).max(2);
    let h = (frames[0].height as u32).max(2);
    let total_ms: u32 = frames
        .iter()
        .map(|f| f.duration_ms.max(16))
        .fold(0u32, u32::saturating_add)
        .max(100);
    const EXPORT_FPS: f32 = 20.0;
    const STEP_MS: u32 = 50;
    let out_count = ((total_ms + STEP_MS / 2) / STEP_MS).clamp(2, 160) as usize;
    let frame_bytes = (w as usize) * (h as usize) * 4;
    let expected_len = (out_count * frame_bytes) as u64;

    let dir = std::env::temp_dir().join("alurstudio_sticker_export_cache_v1");
    let _ = std::fs::create_dir_all(&dir);
    let safe_id: String = effect_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    let raw_path = dir.join(format!("stk_{safe_id}_{w}x{h}_{out_count}f.rgba"));
    if std::fs::metadata(&raw_path).is_ok_and(|m| m.is_file() && m.len() == expected_len) {
        return Some((raw_path, w, h, EXPORT_FPS));
    }

    let mut buf = Vec::with_capacity(out_count * frame_bytes);
    for out_idx in 0..out_count {
        let sample_ms = ((out_idx as u32) * STEP_MS) % total_ms;
        let mut acc = 0u32;
        let mut chosen = frames.last().unwrap_or(&frames[0]);
        for fr in &frames {
            acc = acc.saturating_add(fr.duration_ms.max(16));
            if sample_ms < acc {
                chosen = fr;
                break;
            }
        }
        if chosen.rgba.len() == frame_bytes {
            buf.extend_from_slice(&chosen.rgba);
        } else {
            // Pad/truncate defensively if a malformed frame differs in size.
            let take = chosen.rgba.len().min(frame_bytes);
            buf.extend_from_slice(&chosen.rgba[..take]);
            if take < frame_bytes {
                buf.resize(buf.len() + (frame_bytes - take), 0);
            }
        }
    }

    let tmp_path = dir.join(format!("stk_{safe_id}_{}.tmp", std::process::id()));
    if std::fs::write(&tmp_path, &buf).is_ok() {
        if std::fs::rename(&tmp_path, &raw_path).is_err() {
            let _ = std::fs::write(&raw_path, &buf);
            let _ = std::fs::remove_file(&tmp_path);
        }
        if std::fs::metadata(&raw_path).is_ok_and(|m| m.is_file() && m.len() == expected_len) {
            return Some((raw_path, w, h, EXPORT_FPS));
        }
    }
    None
}

/// Background-threaded LRU GPU texture cache for live CapCut `10.2.0.4372` sticker card thumbnails
/// (`178px` = exact 2× Retina for `89×89` cards).
pub struct StickerTextureCache {
    thumbs: HashMap<String, (TextureHandle, [usize; 2])>,
    lru: VecDeque<String>,
    in_flight: HashSet<String>,
    failed: HashSet<String>,
    req_tx: Option<mpsc::Sender<(String, PathBuf, egui::Context)>>,
    res_rx: Option<mpsc::Receiver<(String, Option<DecodedFontPreview>)>>,
}

const STICKER_THUMB_LRU_MAX: usize = 360;

impl Default for StickerTextureCache {
    fn default() -> Self {
        Self {
            thumbs: HashMap::new(),
            lru: VecDeque::new(),
            in_flight: HashSet::new(),
            failed: HashSet::new(),
            req_tx: None,
            res_rx: None,
        }
    }
}

impl StickerTextureCache {
    fn ensure_worker(&mut self) {
        if self.req_tx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel::<(String, PathBuf, egui::Context)>();
        let (rtx, rrx) = mpsc::channel::<(String, Option<DecodedFontPreview>)>();
        std::thread::Builder::new()
            .name("alur-sticker-thumb-wic".to_owned())
            .spawn(move || {
                while let Ok((key, path, ctx)) = rx.recv() {
                    let decoded = decode_image_rgba_fitted(&path, 178);
                    let _ = rtx.send((key, decoded));
                    ctx.request_repaint();
                }
            })
            .ok();
        self.req_tx = Some(tx);
        self.res_rx = Some(rrx);
    }

    pub fn poll_uploads(&mut self, ctx: &egui::Context) {
        let mut uploaded = 0usize;
        if let Some(rx) = &self.res_rx {
            while uploaded < 24 {
                let Ok((key, decoded)) = rx.try_recv() else {
                    break;
                };
                self.in_flight.remove(&key);
                if let Some(img) = decoded {
                    let color = ColorImage::from_rgba_unmultiplied([img.width, img.height], &img.rgba);
                    let tex = ctx.load_texture(
                        format!("capcut_sticker_thumb_{key}"),
                        color,
                        TextureOptions::LINEAR,
                    );
                    self.thumbs.insert(key.clone(), (tex, [img.width, img.height]));
                    self.lru.retain(|k| k != &key);
                    self.lru.push_back(key);
                    while self.lru.len() > STICKER_THUMB_LRU_MAX {
                        if let Some(old) = self.lru.pop_front() {
                            self.thumbs.remove(&old);
                        }
                    }
                    uploaded += 1;
                } else {
                    self.failed.insert(key);
                }
            }
        }
    }

    pub fn get_or_request_thumb(
        &mut self,
        ctx: &egui::Context,
        effect_id: &str,
        thumb_path: &Path,
    ) -> Option<(TextureHandle, [usize; 2])> {
        if let Some((tex, sz)) = self.thumbs.get(effect_id) {
            return Some((tex.clone(), *sz));
        }
        if self.failed.contains(effect_id) || self.in_flight.contains(effect_id) {
            return None;
        }
        self.ensure_worker();
        if let Some(tx) = &self.req_tx {
            self.in_flight.insert(effect_id.to_owned());
            let _ = tx.send((effect_id.to_owned(), thumb_path.to_path_buf(), ctx.clone()));
        }
        None
    }
}

/// Global thread-safe helper to poll/fetch CapCut sticker thumbnail textures stored in `egui::Context`.
pub fn with_sticker_texture_cache<R>(
    ctx: &egui::Context,
    f: impl FnOnce(&mut StickerTextureCache) -> R,
) -> R {
    let id = egui::Id::NULL.with("ed_capcut_sticker_tex_cache_v1");
    let cell = ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with::<Arc<Mutex<StickerTextureCache>>>(id, || {
            Arc::new(Mutex::new(StickerTextureCache::default()))
        })
        .clone()
    });
    let mut guard = cell.lock().unwrap_or_else(|e| e.into_inner());
    guard.poll_uploads(ctx);
    f(&mut guard)
}

struct CachedStickerAnim {
    frames: Vec<(TextureHandle, u32)>,
    size: [usize; 2],
    total_ms: u32,
}

const STICKER_ANIM_LRU_MAX: usize = 24;

/// Background-threaded LRU GPU animation frame cache for animated CapCut `.awebp` stickers
/// (`small` cover with `ANMF` chunks decoded natively via Windows WIC multi-frame compositor).
pub struct StickerAnimCache {
    anims: HashMap<String, CachedStickerAnim>,
    lru: VecDeque<String>,
    in_flight: HashSet<String>,
    failed: HashSet<String>,
    req_tx: Option<mpsc::Sender<(String, PathBuf, egui::Context)>>,
    res_rx: Option<mpsc::Receiver<(String, Option<Vec<DecodedAnimFrame>>)>>,
}

impl Default for StickerAnimCache {
    fn default() -> Self {
        Self {
            anims: HashMap::new(),
            lru: VecDeque::new(),
            in_flight: HashSet::new(),
            failed: HashSet::new(),
            req_tx: None,
            res_rx: None,
        }
    }
}

impl StickerAnimCache {
    fn ensure_worker(&mut self) {
        if self.req_tx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel::<(String, PathBuf, egui::Context)>();
        let (rtx, rrx) = mpsc::channel::<(String, Option<Vec<DecodedAnimFrame>>)>();
        std::thread::Builder::new()
            .name("alur-sticker-anim-wic".to_owned())
            .spawn(move || {
                while let Ok((key, path, ctx)) = rx.recv() {
                    let decoded = decode_animated_image_frames_fitted(&path, 512, 60);
                    let _ = rtx.send((key, decoded));
                    ctx.request_repaint();
                }
            })
            .ok();
        self.req_tx = Some(tx);
        self.res_rx = Some(rrx);
    }

    pub fn poll_uploads(&mut self, ctx: &egui::Context) {
        let mut uploaded = 0usize;
        if let Some(rx) = &self.res_rx {
            while uploaded < 4 {
                let Ok((key, decoded)) = rx.try_recv() else {
                    break;
                };
                self.in_flight.remove(&key);
                if let Some(raw_frames) = decoded
                    && !raw_frames.is_empty()
                {
                    let size = [raw_frames[0].width, raw_frames[0].height];
                    let mut total_ms = 0u32;
                    let mut frames = Vec::with_capacity(raw_frames.len());
                    for (idx, fr) in raw_frames.into_iter().enumerate() {
                        let color = ColorImage::from_rgba_unmultiplied(
                            [fr.width, fr.height],
                            &fr.rgba,
                        );
                        let tex = ctx.load_texture(
                            format!("capcut_sticker_anim_{key}_{idx}"),
                            color,
                            TextureOptions::LINEAR,
                        );
                        let dur = fr.duration_ms.max(16);
                        total_ms = total_ms.saturating_add(dur);
                        frames.push((tex, dur));
                    }
                    self.anims.insert(
                        key.clone(),
                        CachedStickerAnim {
                            frames,
                            size,
                            total_ms: total_ms.max(16),
                        },
                    );
                    self.lru.retain(|k| k != &key);
                    self.lru.push_back(key);
                    while self.lru.len() > STICKER_ANIM_LRU_MAX {
                        if let Some(old) = self.lru.pop_front() {
                            self.anims.remove(&old);
                        }
                    }
                    uploaded += 1;
                } else {
                    self.failed.insert(key);
                }
            }
        }
    }

    /// Samples the animated sticker frame at `elapsed_secs` (looping seamlessly across all
    /// `ANMF` frames). Returns `(texture, [width, height], is_multi_frame)` when decoded, or
    /// schedules an async WIC decode and returns `None`.
    pub fn sample_frame(
        &mut self,
        ctx: &egui::Context,
        key: &str,
        anim_path: &Path,
        elapsed_secs: f64,
    ) -> Option<(TextureHandle, [usize; 2], bool)> {
        if let Some(anim) = self.anims.get(key) {
            let total = u64::from(anim.total_ms.max(1));
            let ms = ((elapsed_secs.max(0.0) * 1000.0) as u64) % total;
            let mut acc = 0u64;
            for (tex, dur) in &anim.frames {
                acc += u64::from(*dur);
                if ms < acc {
                    return Some((tex.clone(), anim.size, anim.frames.len() > 1));
                }
            }
            return anim
                .frames
                .last()
                .map(|(tex, _)| (tex.clone(), anim.size, anim.frames.len() > 1));
        }
        if self.failed.contains(key) || self.in_flight.contains(key) {
            return None;
        }
        self.ensure_worker();
        if let Some(tx) = &self.req_tx {
            self.in_flight.insert(key.to_owned());
            let _ = tx.send((key.to_owned(), anim_path.to_path_buf(), ctx.clone()));
        }
        None
    }
}

/// Global thread-safe helper to poll/sample animated CapCut `.awebp` sticker frames in `egui::Context`.
pub fn with_sticker_anim_cache<R>(
    ctx: &egui::Context,
    f: impl FnOnce(&mut StickerAnimCache) -> R,
) -> R {
    let id = egui::Id::NULL.with("ed_capcut_sticker_anim_cache_v1");
    let cell = ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with::<Arc<Mutex<StickerAnimCache>>>(id, || {
            Arc::new(Mutex::new(StickerAnimCache::default()))
        })
        .clone()
    });
    let mut guard = cell.lock().unwrap_or_else(|e| e.into_inner());
    guard.poll_uploads(ctx);
    f(&mut guard)
}

// ============================================================================
// Pure-Rust CapCut `10.2.0.4372` Sticker JSON parser & `rp.db` loader
// ============================================================================

fn known_sticker_category_map() -> HashMap<&'static str, &'static str> {
    let mut map = HashMap::new();
    for &child in StickerTreeGroup::Stickers.children() {
        if let Some(cid) = child.capcut_category_id() {
            map.insert(cid, child.label());
        }
    }
    map
}

fn extract_json_category_ids(obj: &str) -> Vec<String> {
    let Some(pos) = obj.find("\"category_ids\"") else {
        return Vec::new();
    };
    let rest = &obj[pos + "\"category_ids\"".len()..];
    let Some(lb) = rest.find('[') else {
        return Vec::new();
    };
    let Some(rb) = rest[lb + 1..].find(']') else {
        return Vec::new();
    };
    let inner = &rest[lb + 1..lb + 1 + rb];
    inner
        .split(',')
        .filter_map(|tok| {
            let clean = tok.trim().trim_matches('"').trim();
            (!clean.is_empty() && clean.bytes().all(|b| b.is_ascii_digit()))
                .then(|| clean.to_owned())
        })
        .collect()
}

fn extract_json_u64_field(obj: &str, key: &str) -> Option<u64> {
    let needle = format!("\"{key}\"");
    let mut offset = 0usize;
    while let Some(pos) = obj[offset..].find(&needle) {
        let after = offset + pos + needle.len();
        let rest = obj[after..].trim_start();
        if let Some(after_colon) = rest.strip_prefix(':') {
            let val = after_colon.trim_start().trim_start_matches('"');
            let end = val
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(val.len());
            if end > 0
                && let Ok(num) = val[..end].parse::<u64>()
            {
                return Some(num);
            }
        }
        offset = after;
    }
    None
}

/// Parses one `effect_item_list` array inside a CapCut `10.2.0.4372` `get_panel_info` or
/// `get_resources_by_category_id` JSON response into `CapCutStickerEntry` records.
/// Only keeps `effect_type == 2` items whose local `Cache\image` cover exists (unless
/// `image_cache_dir` is `None`, used by unit tests to validate JSON extraction directly).
pub fn parse_capcut_sticker_items_from_json(
    json: &str,
    default_category_id: Option<&str>,
    image_cache_dir: Option<&Path>,
) -> Vec<CapCutStickerEntry> {
    let cat_labels = known_sticker_category_map();
    let mut out = Vec::new();
    let mut search_pos = 0usize;

    while let Some(rel) = json[search_pos..].find("\"effect_item_list\"") {
        let key_end = search_pos + rel + "\"effect_item_list\"".len();
        let after_key = &json[key_end..];
        let Some(arr_off) = after_key.find('[') else {
            break;
        };
        let arr_start = key_end + arr_off;
        let bytes = json.as_bytes();
        let mut i = arr_start + 1;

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
            let obj = &json[obj_start..=obj_end];
            i = obj_end + 1;

            // Stickers are strictly `effect_type == 2`.
            if extract_json_u64_field(obj, "effect_type") != Some(2) {
                continue;
            }
            let Some(effect_id) = extract_json_string(obj, "effect_id")
                .or_else(|| extract_json_string(obj, "id"))
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let raw_title = extract_json_string(obj, "title").unwrap_or_default();
            let title = if raw_title.trim().is_empty() {
                format!("Sticker {effect_id}")
            } else {
                raw_title.trim().to_owned()
            };
            let commercial_free = extract_json_bool(obj, "is_business").unwrap_or(false);
            let biz_str = extract_json_string(obj, "json_str").unwrap_or_default();
            let pro = biz_str.contains("\"is_vip\":true")
                || biz_str.contains("\"is_vip\": true")
                || biz_str.contains("\"subscribe_package\":\"Pro\"");

            let static_url = extract_json_string(obj, "static_img");
            let small_url = extract_json_string(obj, "small");
            let thumb_path = if let Some(dir) = image_cache_dir {
                let Some(p) = resolve_cached_cover_path(
                    dir,
                    static_url.as_deref(),
                    small_url.as_deref(),
                ) else {
                    continue;
                };
                p
            } else {
                PathBuf::from(static_url.as_deref().or(small_url.as_deref()).unwrap_or_default())
            };
            let anim_path = if let Some(dir) = image_cache_dir {
                [small_url.as_deref(), static_url.as_deref()]
                    .into_iter()
                    .flatten()
                    .find_map(|u| {
                        resolve_cached_url_path(dir, u).filter(|p| is_animated_webp_file(p))
                    })
            } else {
                small_url
                    .as_deref()
                    .filter(|u| u.split('?').next().is_some_and(|b| b.ends_with(".awebp")))
                    .map(PathBuf::from)
            };

            let mut category_ids = extract_json_category_ids(obj);
            if let Some(def_cid) = default_category_id
                && !def_cid.is_empty()
                && !category_ids.iter().any(|c| c == def_cid)
            {
                category_ids.insert(0, def_cid.to_owned());
            }

            let mut kw_parts: Vec<String> = Vec::new();
            for cid in &category_ids {
                if let Some(&lbl) = cat_labels.get(cid.as_str()) {
                    kw_parts.push(lbl.to_ascii_lowercase());
                }
            }

            out.push(CapCutStickerEntry {
                effect_id,
                title,
                pro,
                commercial_free,
                category_ids,
                category_keywords: kw_parts.join(" "),
                thumb_path,
                anim_path,
                default_duration_secs: 3.0,
            });
        }
        search_pos = i.min(json.len());
    }
    out
}

fn push_entries_into_catalog(
    catalog: &mut CapCutStickerCatalog,
    entries: Vec<CapCutStickerEntry>,
    explicit_cat_id: Option<&str>,
    known_cats: &HashMap<&'static str, &'static str>,
) {
    for entry in entries {
        let mut target_cats: Vec<String> = entry
            .category_ids
            .iter()
            .filter(|cid| known_cats.contains_key(cid.as_str()))
            .cloned()
            .collect();
        if let Some(cid) = explicit_cat_id
            && known_cats.contains_key(cid)
            && !target_cats.iter().any(|c| c == cid)
        {
            target_cats.insert(0, cid.to_owned());
        }
        if target_cats.is_empty() {
            continue;
        }

        let idx = if let Some(&existing_idx) = catalog.by_id.get(&entry.effect_id) {
            // Merge any newly discovered category memberships + keywords + anim_path.
            if let Some(existing) = catalog.all.get_mut(existing_idx) {
                if existing.anim_path.is_none() && entry.anim_path.is_some() {
                    existing.anim_path = entry.anim_path.clone();
                }
                for cid in &target_cats {
                    if !existing.category_ids.iter().any(|c| c == cid) {
                        existing.category_ids.push(cid.clone());
                        if let Some(&lbl) = known_cats.get(cid.as_str()) {
                            if !existing.category_keywords.is_empty() {
                                existing.category_keywords.push(' ');
                            }
                            existing.category_keywords.push_str(&lbl.to_ascii_lowercase());
                        }
                    }
                }
            }
            existing_idx
        } else {
            let new_idx = catalog.all.len();
            catalog.by_id.insert(entry.effect_id.clone(), new_idx);
            catalog.all.push(entry);
            new_idx
        };

        for cid in target_cats {
            let list = catalog.by_category.entry(cid).or_default();
            if !list.contains(&idx) {
                list.push(idx);
            }
        }
    }
}

fn extract_capcut_page_meta(json: &str) -> (Option<String>, u64, Option<String>) {
    let items_pos = json.find("\"effect_item_list\"").unwrap_or(json.len());
    let head = &json[..items_pos.min(1024)];
    let tail_start = json
        .rfind(']')
        .map_or(json.len(), |i| i.saturating_sub(16));
    let tail = &json[tail_start..];
    let request_id = extract_json_string(head, "request_id")
        .or_else(|| extract_json_string(tail, "request_id"))
        .filter(|s| !s.is_empty());
    let next_offset = extract_json_u64_field(head, "next_offset")
        .or_else(|| extract_json_u64_field(tail, "next_offset"))
        .unwrap_or(0);
    let top_cid = extract_json_u64_field(head, "category_id")
        .or_else(|| extract_json_u64_field(tail, "category_id"))
        .map(|n| n.to_string());
    (request_id, next_offset, top_cid)
}

fn infer_dominant_known_category(
    entries: &[CapCutStickerEntry],
    known_cats: &HashMap<&'static str, &'static str>,
) -> Option<String> {
    if entries.is_empty() {
        return None;
    }
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for e in entries {
        for cid in &e.category_ids {
            if known_cats.contains_key(cid.as_str()) {
                *counts.entry(cid.as_str()).or_insert(0) += 1;
            }
        }
    }
    let (&best_cid, &best_cnt) = counts.iter().max_by_key(|&(_, &cnt)| cnt)?;
    if best_cnt >= 2 && best_cnt.saturating_mul(100) >= entries.len().saturating_mul(45) {
        Some(best_cid.to_owned())
    } else {
        None
    }
}

#[cfg(windows)]
fn serialize_stickers_tsv(cat: &CapCutStickerCatalog) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(cat.all.len() * 140);
    for e in &cat.all {
        let tname = e
            .thumb_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        let aname = e
            .anim_path
            .as_deref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("");
        let _ = writeln!(
            out,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.3}",
            sanitize_tsv_field(&e.effect_id),
            sanitize_tsv_field(&e.title),
            u8::from(e.pro),
            u8::from(e.commercial_free),
            e.category_ids.join(","),
            sanitize_tsv_field(&e.category_keywords),
            sanitize_tsv_field(tname),
            sanitize_tsv_field(aname),
            e.default_duration_secs
        );
    }
    append_by_category_tsv(&mut out, &cat.by_category);
    out
}

#[cfg(windows)]
fn parse_stickers_tsv(raw: &str, img_dir: &Path) -> CapCutStickerCatalog {
    let mut catalog = CapCutStickerCatalog::default();
    let mut saw_cat_section = false;
    for line in raw.lines() {
        if parse_by_category_tsv_line(line, catalog.all.len(), &mut catalog.by_category) {
            saw_cat_section = true;
            continue;
        }
        let mut cols = line.split('\t');
        let (
            Some(id),
            Some(title),
            Some(pro_s),
            Some(com_s),
            Some(cats_s),
            Some(kws),
            Some(tname),
            Some(aname),
            Some(dur_s),
        ) = (
            cols.next(),
            cols.next(),
            cols.next(),
            cols.next(),
            cols.next(),
            cols.next(),
            cols.next(),
            cols.next(),
            cols.next(),
        )
        else {
            continue;
        };
        let category_ids: Vec<String> = cats_s
            .split(',')
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .collect();
        let idx = catalog.all.len();
        catalog.by_id.insert(id.to_owned(), idx);
        catalog.all.push(CapCutStickerEntry {
            effect_id: id.to_owned(),
            title: title.to_owned(),
            pro: pro_s == "1",
            commercial_free: com_s == "1",
            category_ids,
            category_keywords: kws.to_owned(),
            thumb_path: img_dir.join(tname),
            anim_path: (!aname.is_empty()).then(|| img_dir.join(aname)),
            default_duration_secs: dur_s.parse::<f64>().unwrap_or(3.0),
        });
    }
    if !saw_cat_section {
        for (idx, e) in catalog.all.iter().enumerate() {
            for cid in &e.category_ids {
                catalog.by_category.entry(cid.clone()).or_default().push(idx);
            }
        }
    }
    catalog
}

#[cfg(windows)]
fn load_capcut_sticker_catalog() -> CapCutStickerCatalog {
    let Some(cache_root) = capcut_user_cache_root() else {
        return CapCutStickerCatalog::default();
    };
    let img_dir = cache_root.join("image");
    if !img_dir.is_dir() {
        return CapCutStickerCatalog::default();
    }
    let dbs = list_capcut_ressdk_dbs(&cache_root);
    if dbs.is_empty() {
        return CapCutStickerCatalog::default();
    }

    let fp = capcut_ressdk_fingerprint(&cache_root, &dbs);
    if let Some(cached_tsv) = read_catalog_cache_tsv("stickers", &fp) {
        let parsed = parse_stickers_tsv(&cached_tsv, &img_dir);
        if !parsed.is_empty() {
            return parsed;
        }
    }

    let known_cats = known_sticker_category_map();
    let mut catalog = CapCutStickerCatalog::default();
    let mut rid_to_cat: HashMap<String, String> = HashMap::new();

    // 1. Primary Stickers panel (`4952857189624A7B67341B4DE51BAD3E`) carries Page 1 of Trending
    //    (`1212`, `next_offset = 50`) and its `request_id` used by paginated `Trending` pages.
    for db_path in &dbs {
        let panel_jsons = query_capcut_http_cache_fast(
            db_path,
            |url| url.contains("4952857189624A7B67341B4DE51BAD3E"),
            false,
            |text| text.contains("\"effect_item_list\""),
        );
        for body in panel_jsons {
            if let Some(res_pos) = body.find("\"category_resources\"") {
                let (rid, _, _) = extract_capcut_page_meta(&body[res_pos..]);
                if let Some(r) = rid {
                    rid_to_cat.entry(r).or_insert_with(|| "1212".to_owned());
                }
            }
            let entries = parse_capcut_sticker_items_from_json(&body, Some("1212"), Some(&img_dir));
            push_entries_into_catalog(&mut catalog, entries, Some("1212"), &known_cats);
        }
    }

    // 2. Per-category `_default_` paginated responses (`next_offset = 50, 100, 150, 200...`):
    //    sort by `next_offset ASC` (newest timestamp winning ties) so Page 1 -> Page 2 -> Page 3
    //    -> Page 4 stay in exact CapCut curated order and attach to their `request_id` category.
    let mut raw_pages: Vec<(u64, usize, Option<String>, Option<String>, String)> = Vec::new();
    let mut seq = 0usize;
    for db_path in &dbs {
        let cat_jsons = query_capcut_http_cache_fast(
            db_path,
            |url| url.contains("get_resources_by_category_id") && url.contains("_default_"),
            false,
            |text| {
                text.contains("\"effect_item_list\"")
                    && (text.contains("\"effect_type\":2") || text.contains("\"effect_type\": 2"))
            },
        );
        for body in cat_jsons {
            let (rid, next_offset, top_cid) = extract_capcut_page_meta(&body);
            raw_pages.push((next_offset, seq, rid, top_cid, body));
            seq += 1;
        }
    }
    raw_pages.sort_by_key(|(next_off, s, _, _, _)| (*next_off, *s));

    for (_, _, rid, top_cid, body) in raw_pages {
        let resolved_cid = top_cid
            .filter(|c| known_cats.contains_key(c.as_str()))
            .or_else(|| rid.as_ref().and_then(|r| rid_to_cat.get(r).cloned()));
        let entries = parse_capcut_sticker_items_from_json(
            &body,
            resolved_cid.as_deref(),
            Some(&img_dir),
        );
        let final_cid = resolved_cid.or_else(|| {
            let inferred = infer_dominant_known_category(&entries, &known_cats);
            if let (Some(r), Some(c)) = (rid.as_ref(), inferred.as_ref()) {
                rid_to_cat.entry(r.clone()).or_insert_with(|| c.clone());
            }
            inferred
        });
        push_entries_into_catalog(&mut catalog, entries, final_cid.as_deref(), &known_cats);
    }

    if !catalog.is_empty() {
        write_catalog_cache_tsv("stickers", &fp, &serialize_stickers_tsv(&catalog));
    }
    catalog
}

#[cfg(not(windows))]
fn load_capcut_sticker_catalog() -> CapCutStickerCatalog {
    CapCutStickerCatalog::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uri_tail_md5_and_sticker_json_parser_match_capcut_10_2_schema() {
        let sample_url = "https://p16-heycan-img-sign-sg.ibyteimg.com/tos-alisg-i-j6daoa426t-sg/0ffc587b04d74c71a257efd68519d043~tplv-j6daoa426t-resize:0:0.webp?x-expires=1830314324&x-signature=abc";
        let tail_h = uri_tail_md5_hex(sample_url).expect("tail hash");
        assert_eq!(
            tail_h,
            md5_hex(b"0ffc587b04d74c71a257efd68519d043~tplv-j6daoa426t-resize:0:0.webp")
        );

        let sample_json = r#"{"data":{"category_id":1212,"effect_item_list":[{"common_attr":{"id":"7609368250786532613","effect_id":"7609368250786532613","effect_type":2,"title":"Teeth Meme EN Laughing","is_business":true,"category_ids":[1212,2037714258],"business_info":{"json_str":"{\"is_vip\":true,\"subscribe_package\":\"Pro\"}"},"cover_url":{"small":"https://example.com/a.awebp?x=1","static_img":"https://example.com/b.webp?x=2"}}},{"common_attr":{"id":"999","effect_id":"999","effect_type":49,"title":"Not A Sticker"}}]}}"#;
        let items = parse_capcut_sticker_items_from_json(sample_json, Some("1212"), None);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].effect_id, "7609368250786532613");
        assert_eq!(items[0].title, "Teeth Meme EN Laughing");
        assert!(items[0].pro);
        assert!(items[0].commercial_free);
        assert!(items[0].category_ids.iter().any(|c| c == "1212"));
        assert!(items[0].category_ids.iter().any(|c| c == "2037714258"));
        assert!(items[0].category_keywords.contains("trending"));
        assert!(items[0].category_keywords.contains("animal meme"));

        let page_json = r#"{"data":{"effect_item_list":[],"has_more":true,"next_offset":150,"request_id":"20270101175512C603485DD8241039CC47"}}"#;
        let (rid, next_off, top_cid) = extract_capcut_page_meta(page_json);
        assert_eq!(rid.as_deref(), Some("20270101175512C603485DD8241039CC47"));
        assert_eq!(next_off, 150);
        assert!(top_cid.is_none());
    }

    #[test]
    fn capcut_10_2_live_sticker_catalog_and_png_export_work_when_installed() {
        let cat = capcut_sticker_catalog();
        if cat.is_empty() {
            return;
        }
        assert!(
            cat.all.len() >= 100,
            "Expected hundreds of cached CapCut 10.2 stickers, got {}",
            cat.all.len()
        );
        let trending = cat.items_for_category(StickerTreeChild::StickersTrending, false);
        assert!(
            !trending.is_empty(),
            "Trending (1212) must contain cached CapCut 10.2 stickers"
        );
        let first = trending[0];
        assert!(first.thumb_path.is_file());
        let (png_path, w, h) =
            ensure_capcut_sticker_png(&first.effect_id, &first.thumb_path).expect("PNG export");
        assert!(w >= 32 && h >= 32 && w <= 512 && h <= 512);
        let bytes = std::fs::read(&png_path).expect("PNG readable");
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
    }

    #[test]
    fn capcut_10_2_animated_awebp_sticker_decodes_multiple_frames_when_installed() {
        let cat = capcut_sticker_catalog();
        if cat.is_empty() {
            return;
        }
        let Some(anim_entry) = cat.all.iter().find(|e| e.anim_path.is_some()) else {
            return;
        };
        let anim_path = anim_entry.anim_path.as_ref().expect("anim path");
        assert!(anim_path.is_file());
        let frames = decode_animated_image_frames_fitted(anim_path, 360, 60)
            .expect("WIC animated .awebp decode");
        assert!(
            frames.len() > 1,
            "Expected multi-frame animated WebP for {}, got {} frame(s)",
            anim_entry.effect_id,
            frames.len()
        );
        for fr in &frames {
            assert!(fr.width > 0 && fr.width <= 360);
            assert!(fr.height > 0 && fr.height <= 360);
            assert_eq!(fr.rgba.len(), fr.width * fr.height * 4);
            assert!(fr.duration_ms >= 16 && fr.duration_ms <= 5000);
        }
    }
}
