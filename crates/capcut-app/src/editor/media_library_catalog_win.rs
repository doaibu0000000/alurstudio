//! Zero-dependency runtime CapCut Desktop 10.0 `Media > Library` catalog & thumbnail loader.
//!
//! Reads the user's local CapCut Desktop cache strictly read-only at runtime (never ships or
//! modifies proprietary CapCut files):
//! - Catalog metadata across all 9 Library categories (`Trending`, `Christmas&NewYear`,
//!   `Green Screen`, `Background`, `Intro&End`, `Transitions`, `Scenery`, `Atmosphere`, `Life`)
//!   via dynamic `winsqlite3.dll` from `%LOCALAPPDATA%\CapCut\User Data\Cache\ressdk_db\*\rp.db`.
//! - Local stock video & photo files (`~600` `.mp4` / `.jpeg` assets) matched via pure-Rust
//!   RFC 1321 MD5 (`md5(common_attr.effect_id)`) inside `Cache\onlineMaterial\`.
//! - Asynchronous background thumbnail decoding via Windows WIC (`decode_image_rgba_fitted`)
//!   for photos and Win32 Shell / `ffmpeg` frame-0 decoding for videos, with LRU texture eviction.
//! - Graceful built-in fallback catalog when CapCut Desktop is not installed locally.

#![allow(dead_code)]

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, OnceLock};

use capcut_core::editor::{MediaAssetKind, MediaTreeChild};
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};

use super::bubble_catalog_win::{
    capcut_user_cache_root, extract_json_bool, extract_json_f32, extract_json_string,
    find_matching_brace, list_capcut_ressdk_dbs, md5_hex, query_capcut_http_cache_sqlite,
};
use super::font_preview_wic::decode_image_rgba_fitted;

/// All 9 CapCut Desktop 10.0 `Media > Library` categories paired with their exact `ressdk_db`
/// `category_id` values (`OnlineMediaPanelView.qml` / `get_panel_info_4317D60B...`).
pub const CAPCUT_LIBRARY_CATEGORIES: &[(MediaTreeChild, &str)] = &[
    (MediaTreeChild::Trending, "1306371"),
    (MediaTreeChild::ChristmasNewYear, "29184067"),
    (MediaTreeChild::GreenScreen, "5223235"),
    (MediaTreeChild::Background, "5683907"),
    (MediaTreeChild::IntroEnd, "5299651"),
    (MediaTreeChild::LibraryTransitions, "3993987"),
    (MediaTreeChild::Scenery, "5223299"),
    (MediaTreeChild::Atmosphere, "4608451"),
    (MediaTreeChild::Life, "5223363"),
];

/// Returns `true` when `child` is one of the 9 `Media > Library` categories.
#[must_use]
pub const fn is_media_library_child(child: MediaTreeChild) -> bool {
    matches!(
        child,
        MediaTreeChild::Trending
            | MediaTreeChild::ChristmasNewYear
            | MediaTreeChild::GreenScreen
            | MediaTreeChild::Background
            | MediaTreeChild::IntroEnd
            | MediaTreeChild::LibraryTransitions
            | MediaTreeChild::Scenery
            | MediaTreeChild::Atmosphere
            | MediaTreeChild::Life
    )
}

/// One CapCut Desktop 10.0 `Media > Library` stock video or photo entry.
#[derive(Clone, Debug)]
pub struct CapCutLibraryEntry {
    pub effect_id: String,
    pub category: MediaTreeChild,
    pub title: String,
    pub kind: MediaAssetKind,
    /// Natural duration in seconds (`5.0` for static photos matching CapCut `00:00:05:00`,
    /// actual clip duration for videos).
    pub duration_secs: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f32,
    pub is_vip: bool,
    pub commercial_free: bool,
    pub aspect_ratio: f32,
    /// Full path inside `%LOCALAPPDATA%\CapCut\User Data\Cache\onlineMaterial\` when present.
    pub media_path: Option<PathBuf>,
    /// Procedural fallback palette used only when CapCut's local cache is absent.
    pub fallback_colors: [[u8; 3]; 2],
}

impl CapCutLibraryEntry {
    /// Formats CapCut's `MM:SS` duration badge (`OnlineMediaInfoView.qml`).
    #[must_use]
    pub fn format_duration_badge(&self) -> String {
        let total_secs = self.duration_secs.max(0.0).round() as u64;
        let mins = total_secs / 60;
        let secs = total_secs % 60;
        format!("{mins:02}:{secs:02}")
    }
}

/// Complete cached catalog of all 9 `Media > Library` categories.
pub struct CapCutLibraryCatalog {
    by_category: HashMap<MediaTreeChild, Vec<CapCutLibraryEntry>>,
    unique_items: Vec<CapCutLibraryEntry>,
    index_by_id: HashMap<String, usize>,
    pub from_live_capcut_cache: bool,
}

impl CapCutLibraryCatalog {
    /// Ordered entries for one `Media > Library` category.
    #[must_use]
    pub fn entries_for(&self, category: MediaTreeChild) -> &[CapCutLibraryEntry] {
        self.by_category.get(&category).map_or(&[], Vec::as_slice)
    }

    /// Deduplicated entries across all 9 categories (for search & `Media > Yours > Favorites`).
    #[must_use]
    pub fn all_unique(&self) -> &[CapCutLibraryEntry] {
        &self.unique_items
    }

    /// Looks up an entry by `effect_id`.
    #[must_use]
    pub fn find_by_id(&self, effect_id: &str) -> Option<&CapCutLibraryEntry> {
        let &idx = self.index_by_id.get(effect_id)?;
        self.unique_items.get(idx)
    }

    /// Total number of category-scoped entries across all 9 categories.
    #[must_use]
    pub fn total_category_entries(&self) -> usize {
        self.by_category.values().map(Vec::len).sum()
    }
}

/// Returns the process-wide cached CapCut Desktop 10.0 `Media > Library` catalog.
pub fn capcut_library_catalog() -> &'static CapCutLibraryCatalog {
    static CATALOG: OnceLock<CapCutLibraryCatalog> = OnceLock::new();
    CATALOG.get_or_init(load_capcut_library_catalog)
}

// ============================================================================
// Asynchronous LRU Thumbnail Cache (Photos via WIC, Videos via Shell / FFmpeg)
// ============================================================================

const LIBRARY_THUMB_LRU_MAX: usize = 220;
const LIBRARY_THUMB_MAX_EDGE: usize = 288;

struct DecodedLibraryThumb {
    effect_id: String,
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

pub struct LibraryThumbCache {
    textures: HashMap<String, TextureHandle>,
    lru: VecDeque<String>,
    in_flight: HashSet<String>,
    failed: HashSet<String>,
    req_tx: mpsc::Sender<(String, PathBuf, MediaAssetKind, egui::Context)>,
    res_rx: mpsc::Receiver<(String, Option<DecodedLibraryThumb>)>,
}

impl LibraryThumbCache {
    fn new() -> Self {
        let (req_tx, req_rx) =
            mpsc::channel::<(String, PathBuf, MediaAssetKind, egui::Context)>();
        let (res_tx, res_rx) = mpsc::channel::<(String, Option<DecodedLibraryThumb>)>();

        std::thread::Builder::new()
            .name("alur-library-thumb-worker".into())
            .spawn(move || {
                while let Ok((effect_id, path, kind, ctx)) = req_rx.recv() {
                    let decoded = decode_library_thumbnail(&effect_id, &path, kind);
                    let _ = res_tx.send((effect_id, decoded));
                    ctx.request_repaint();
                }
            })
            .ok();

        Self {
            textures: HashMap::new(),
            lru: VecDeque::new(),
            in_flight: HashSet::new(),
            failed: HashSet::new(),
            req_tx,
            res_rx,
        }
    }

    /// Drains ready thumbnails from the background decoder and uploads them to GPU textures.
    pub fn poll_ready(&mut self, ctx: &egui::Context) {
        let mut uploaded = 0usize;
        while uploaded < 16 {
            let Ok((effect_id, decoded)) = self.res_rx.try_recv() else {
                break;
            };
            self.in_flight.remove(&effect_id);
            if let Some(img) = decoded {
                let color_img =
                    ColorImage::from_rgba_unmultiplied([img.width, img.height], &img.rgba);
                let tex = ctx.load_texture(
                    format!("ed_lib_thumb_{effect_id}"),
                    color_img,
                    TextureOptions::LINEAR,
                );
                self.textures.insert(effect_id.clone(), tex);
                self.touch_lru(&effect_id);
                self.evict_if_needed();
                uploaded += 1;
            } else {
                self.failed.insert(effect_id);
            }
        }
        if !self.in_flight.is_empty() {
            ctx.request_repaint();
        }
    }

    /// Returns the cached GPU thumbnail for `entry` or enqueues a background decode.
    pub fn get_or_request(
        &mut self,
        ctx: &egui::Context,
        entry: &CapCutLibraryEntry,
    ) -> Option<TextureHandle> {
        if let Some(tex) = self.textures.get(&entry.effect_id).cloned() {
            self.touch_lru(&entry.effect_id);
            return Some(tex);
        }
        let path = entry.media_path.as_ref()?;
        if !self.in_flight.contains(&entry.effect_id) && !self.failed.contains(&entry.effect_id) {
            self.in_flight.insert(entry.effect_id.clone());
            let _ = self.req_tx.send((
                entry.effect_id.clone(),
                path.clone(),
                entry.kind,
                ctx.clone(),
            ));
        }
        None
    }

    fn touch_lru(&mut self, key: &str) {
        if let Some(pos) = self.lru.iter().position(|k| k == key) {
            self.lru.remove(pos);
        }
        self.lru.push_back(key.to_owned());
    }

    fn evict_if_needed(&mut self) {
        while self.lru.len() > LIBRARY_THUMB_LRU_MAX {
            if let Some(old) = self.lru.pop_front() {
                self.textures.remove(&old);
            }
        }
    }
}

/// Runs `f` with the thread-local `LibraryThumbCache`, polling newly decoded frames first.
pub fn with_library_thumb_cache<R>(
    ctx: &egui::Context,
    f: impl FnOnce(&mut LibraryThumbCache) -> R,
) -> R {
    thread_local! {
        static CACHE: std::cell::RefCell<LibraryThumbCache> =
            std::cell::RefCell::new(LibraryThumbCache::new());
    }
    CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        cache.poll_ready(ctx);
        f(&mut cache)
    })
}

fn decode_library_thumbnail(
    effect_id: &str,
    path: &Path,
    kind: MediaAssetKind,
) -> Option<DecodedLibraryThumb> {
    match kind {
        MediaAssetKind::Photo => {
            if let Some(img) = decode_image_rgba_fitted(path, LIBRARY_THUMB_MAX_EDGE) {
                return Some(DecodedLibraryThumb {
                    effect_id: effect_id.to_owned(),
                    width: img.width,
                    height: img.height,
                    rgba: img.rgba,
                });
            }
            media::extract_shell_thumbnail(path, false).map(|f| DecodedLibraryThumb {
                effect_id: effect_id.to_owned(),
                width: f.width as usize,
                height: f.height as usize,
                rgba: f.rgba,
            })
        }
        MediaAssetKind::Video => {
            if let Some(f) = media::extract_shell_thumbnail(path, false) {
                return Some(DecodedLibraryThumb {
                    effect_id: effect_id.to_owned(),
                    width: f.width as usize,
                    height: f.height as usize,
                    rgba: f.rgba,
                });
            }
            media::decode_video_frame_fast(path, LIBRARY_THUMB_MAX_EDGE as u32, 180).map(|f| {
                DecodedLibraryThumb {
                    effect_id: effect_id.to_owned(),
                    width: f.width as usize,
                    height: f.height as usize,
                    rgba: f.rgba,
                }
            })
        }
        MediaAssetKind::Audio => None,
    }
}

// ============================================================================
// Runtime Read-Only CapCut Cache Loader (`ressdk_db/*/rp.db` + `onlineMaterial`)
// ============================================================================

#[cfg(windows)]
fn load_capcut_library_catalog() -> CapCutLibraryCatalog {
    let Some(cache_root) = capcut_user_cache_root() else {
        return build_fallback_catalog();
    };
    let online_dir = cache_root.join("onlineMaterial");
    let online_files = index_online_material_dir(&online_dir);
    if online_files.is_empty() {
        return build_fallback_catalog();
    }

    let dbs = list_capcut_ressdk_dbs(&cache_root);
    let mut by_category: HashMap<MediaTreeChild, Vec<CapCutLibraryEntry>> = HashMap::new();
    let mut seen_per_cat: HashMap<MediaTreeChild, HashSet<String>> = HashMap::new();

    // 1. Load `Trending` page 1 (`get_panel_info_4317D60B...`, `category_resources["1306371"]`)
    //    picking the profile DB row whose effect_ids have the highest local `onlineMaterial` hit count.
    let mut best_trending_page1: Vec<CapCutLibraryEntry> = Vec::new();
    let mut best_trending_hits = 0usize;
    for db_path in &dbs {
        let bodies = query_capcut_http_cache_sqlite(
            db_path,
            "SELECT response_body FROM http_cache \
             WHERE url LIKE '/artist/v1/panel/get_panel_info_4317D60B284A81A8B4E3D4EF49ABBB12%' \
             ORDER BY CASE WHEN url LIKE '%msstore%' THEN 0 ELSE 1 END, timestamp DESC",
            |text| text.contains("\"1306371\"") && text.contains("\"effect_item_list\""),
        );
        for body in bodies {
            let parsed = parse_capcut_library_panel_trending_json(&body, &online_files);
            let hits = parsed.len();
            if hits > best_trending_hits {
                best_trending_hits = hits;
                best_trending_page1 = parsed;
            }
        }
    }
    if !best_trending_page1.is_empty() {
        let cat = MediaTreeChild::Trending;
        let seen = seen_per_cat.entry(cat).or_default();
        let list = by_category.entry(cat).or_default();
        for item in best_trending_page1 {
            if seen.insert(item.effect_id.clone()) {
                list.push(item);
            }
        }
    }

    // 2. Load all 9 categories (+ pagination pages) from `get_resources_by_category_id_%`,
    //    ordered by `msstore` preference and `timestamp ASC` so page 1 precedes page 2.
    let mut cat_batches: HashMap<MediaTreeChild, Vec<(usize, Vec<CapCutLibraryEntry>)>> =
        HashMap::new();
    for (db_idx, db_path) in dbs.iter().enumerate() {
        let bodies = query_capcut_http_cache_sqlite(
            db_path,
            "SELECT response_body FROM http_cache \
             WHERE url LIKE '/artist/v1/effect/get_resources_by_category_id_%_insert_%' \
               AND length(response_body) > 4000 \
             ORDER BY CASE WHEN url LIKE '%msstore%' THEN 0 ELSE 1 END, timestamp ASC",
            |text| {
                text.contains("\"effect_item_list\"")
                    && CAPCUT_LIBRARY_CATEGORIES
                        .iter()
                        .any(|(_, cid)| text.contains(cid))
            },
        );
        for body in bodies {
            if let Some((cat, items)) = parse_capcut_library_category_json(&body, &online_files)
                && !items.is_empty()
            {
                // Favor rows with highest local cache hit density (and earlier DB mtime/msstore order).
                cat_batches.entry(cat).or_default().push((db_idx, items));
            }
        }
    }

    // Merge batches per category: within each category, prefer the DB/row order with the richest
    // local hits first, preserving exact CapCut page-1 -> page-2 sequence.
    for &(cat, _) in CAPCUT_LIBRARY_CATEGORIES {
        if let Some(mut batches) = cat_batches.remove(&cat) {
            // Find which DB index has the most total items for this category so active profile's
            // exact page-1 + page-2 order leads, while other DBs backfill any remaining cached assets.
            let mut count_by_db: HashMap<usize, usize> = HashMap::new();
            for (db_idx, items) in &batches {
                *count_by_db.entry(*db_idx).or_default() += items.len();
            }
            let primary_db = count_by_db
                .into_iter()
                .max_by_key(|&(_, cnt)| cnt)
                .map(|(idx, _)| idx)
                .unwrap_or(0);
            batches.sort_by_key(|(db_idx, _)| if *db_idx == primary_db { 0usize } else { 1 + *db_idx });

            let seen = seen_per_cat.entry(cat).or_default();
            let list = by_category.entry(cat).or_default();
            for (_, items) in batches {
                for mut item in items {
                    item.category = cat;
                    if seen.insert(item.effect_id.clone()) {
                        list.push(item);
                    }
                }
            }
        }
    }

    let total: usize = by_category.values().map(Vec::len).sum();
    if total == 0 {
        return build_fallback_catalog();
    }

    // Ensure any category that happens to have 0 cached items locally still has fallback items
    // so no Library tab ever looks broken.
    let fallback = build_fallback_catalog();
    for &(cat, _) in CAPCUT_LIBRARY_CATEGORIES {
        if by_category.get(&cat).is_none_or(Vec::is_empty)
            && let Some(fb_items) = fallback.by_category.get(&cat)
        {
            by_category.insert(cat, fb_items.clone());
        }
    }

    finalize_catalog(by_category, true)
}

#[cfg(not(windows))]
fn load_capcut_library_catalog() -> CapCutLibraryCatalog {
    build_fallback_catalog()
}

fn finalize_catalog(
    by_category: HashMap<MediaTreeChild, Vec<CapCutLibraryEntry>>,
    from_live_capcut_cache: bool,
) -> CapCutLibraryCatalog {
    let mut unique_items = Vec::new();
    let mut index_by_id = HashMap::new();
    for &(cat, _) in CAPCUT_LIBRARY_CATEGORIES {
        if let Some(list) = by_category.get(&cat) {
            for item in list {
                if !index_by_id.contains_key(&item.effect_id) {
                    index_by_id.insert(item.effect_id.clone(), unique_items.len());
                    unique_items.push(item.clone());
                }
            }
        }
    }
    CapCutLibraryCatalog {
        by_category,
        unique_items,
        index_by_id,
        from_live_capcut_cache,
    }
}

fn index_online_material_dir(dir: &Path) -> HashMap<String, (PathBuf, MediaAssetKind)> {
    let mut map = HashMap::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return map;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if let Some(kind) = classify_plain_standard_media_file(&path) {
            map.insert(stem.to_ascii_lowercase(), (path, kind));
        }
    }
    map
}

/// Verifies `path` is a standard, unencrypted JPEG / PNG / WebP / MP4 file (strictly rejecting
/// proprietary DRM/encrypted containers such as CapCut `bdve`/`crpt` VIP packages).
fn classify_plain_standard_media_file(path: &Path) -> Option<MediaAssetKind> {
    use std::io::{Read, Seek, SeekFrom};

    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    if len < 16 {
        return None;
    }
    let mut head = [0u8; 12];
    file.read_exact(&mut head).ok()?;

    // Reject any file carrying a `bdve`/`crpt` DRM trailer at the tail.
    let tail_len = len.min(80) as usize;
    let mut tail = vec![0u8; tail_len];
    if file.seek(SeekFrom::End(-(tail_len as i64))).is_ok()
        && file.read_exact(&mut tail).is_ok()
        && tail.windows(4).any(|w| w == b"bdve")
        && tail.windows(4).any(|w| w == b"crpt")
    {
        return None;
    }

    let is_jpeg = head[0] == 0xFF && head[1] == 0xD8 && head[2] == 0xFF;
    let is_png = &head[0..4] == b"\x89PNG";
    let is_webp = &head[0..4] == b"RIFF" && &head[8..12] == b"WEBP";
    if is_jpeg || is_png || is_webp {
        return Some(MediaAssetKind::Photo);
    }
    let is_mp4 = &head[4..8] == b"ftyp";
    if is_mp4 {
        return Some(MediaAssetKind::Video);
    }
    None
}

// ============================================================================
// Pure-Rust CapCut `onlineMaterial` JSON Parsers (zero external crate deps)
// ============================================================================

/// Parses `category_resources["1306371"].effect_item_list` from `get_panel_info_4317D60B...`.
#[must_use]
pub fn parse_capcut_library_panel_trending_json(
    json: &str,
    online_files: &HashMap<String, (PathBuf, MediaAssetKind)>,
) -> Vec<CapCutLibraryEntry> {
    let Some(cat_pos) = json.find("\"1306371\"") else {
        return Vec::new();
    };
    let tail = &json[cat_pos..];
    let items = parse_effect_item_list(tail, MediaTreeChild::Trending, Some(online_files));
    items.into_iter().map(|(entry, _)| entry).collect()
}

/// Parses a `get_resources_by_category_id_*` JSON body and infers its primary `MediaTreeChild`
/// category by majority vote across every item's `common_attr.category_ids`.
#[must_use]
pub fn parse_capcut_library_category_json(
    json: &str,
    online_files: &HashMap<String, (PathBuf, MediaAssetKind)>,
) -> Option<(MediaTreeChild, Vec<CapCutLibraryEntry>)> {
    let parsed = parse_effect_item_list(json, MediaTreeChild::Trending, Some(online_files));
    if parsed.is_empty() {
        return None;
    }

    let mut votes: HashMap<MediaTreeChild, usize> = HashMap::new();
    for (_, cat_ids) in &parsed {
        for cid in cat_ids {
            if let Some(&(cat, _)) = CAPCUT_LIBRARY_CATEGORIES.iter().find(|&&(_, id)| id == cid) {
                *votes.entry(cat).or_default() += 1;
            }
        }
    }

    let best_cat = votes
        .into_iter()
        .max_by(|(ca, va), (cb, vb)| {
            // Tie-break away from Trending when a dedicated sub-category has equal votes.
            va.cmp(vb).then_with(|| {
                let pa = usize::from(*ca != MediaTreeChild::Trending);
                let pb = usize::from(*cb != MediaTreeChild::Trending);
                pa.cmp(&pb)
            })
        })
        .map(|(cat, _)| cat)?;

    let entries = parsed
        .into_iter()
        .map(|(mut entry, _)| {
            entry.category = best_cat;
            entry
        })
        .collect();
    Some((best_cat, entries))
}

/// Parses `"effect_item_list": [ { ... }, ... ]` into `(CapCutLibraryEntry, category_ids)` pairs.
/// When `online_files` is `Some`, filters strictly to items whose local `md5(effect_id)` file exists.
pub(super) fn parse_effect_item_list(
    src: &str,
    default_cat: MediaTreeChild,
    online_files: Option<&HashMap<String, (PathBuf, MediaAssetKind)>>,
) -> Vec<(CapCutLibraryEntry, Vec<String>)> {
    let Some(list_key) = src.find("\"effect_item_list\"") else {
        return Vec::new();
    };
    let after_key = &src[list_key + "\"effect_item_list\"".len()..];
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
            i += 1;
            continue;
        }
        let Some(obj_end) = find_matching_brace(bytes, i) else {
            break;
        };
        let obj = &after_key[i..=obj_end];
        i = obj_end + 1;

        let effect_id = extract_json_string(obj, "effect_id")
            .or_else(|| extract_json_string(obj, "id"));
        let Some(effect_id) = effect_id.filter(|s| !s.is_empty()) else {
            continue;
        };

        let (media_path, detected_kind) = if let Some(map) = online_files {
            let h = md5_hex(effect_id.as_bytes());
            let found = map.get(&h).cloned().or_else(|| {
                extract_json_string(obj, "id")
                    .filter(|alt| alt != &effect_id)
                    .and_then(|alt| map.get(&md5_hex(alt.as_bytes())).cloned())
            });
            let Some((p, k)) = found else {
                continue;
            };
            (Some(p), Some(k))
        } else {
            (None, None)
        };

        let title = extract_json_string(obj, "title")
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| format!("Stock {effect_id}"));
        let effect_type = extract_json_f32(obj, "effect_type").map(|v| v.round() as i32);
        let commercial_free = extract_json_bool(obj, "is_business").unwrap_or(false);
        let is_vip = obj.contains("\"is_vip\":true")
            || obj.contains("\\\"is_vip\\\":true")
            || obj.contains("\"is_vip\": true")
            || obj.contains("\\\"is_vip\\\": true");
        let aspect_ratio = extract_json_f32(obj, "aspect_ratio")
            .filter(|a| a.is_finite() && *a > 0.1 && *a < 10.0)
            .unwrap_or(1.5);
        let cat_ids = extract_json_id_array(obj, "category_ids");

        let kind = detected_kind.unwrap_or_else(|| match effect_type {
            Some(5) => MediaAssetKind::Video,
            _ => MediaAssetKind::Photo,
        });

        let mut duration_secs = if kind == MediaAssetKind::Photo {
            5.0
        } else {
            let raw_dur = extract_json_f32(obj, "duration_ms")
                .map(|ms| f64::from(ms) / 1000.0)
                .or_else(|| {
                    extract_json_f32(obj, "duration").map(|d| {
                        let df = f64::from(d);
                        if df > 600.0 { df / 1000.0 } else { df }
                    })
                })
                .unwrap_or(0.0);
            if raw_dur > 0.05 && raw_dur < 3600.0 {
                raw_dur
            } else {
                0.0
            }
        };

        let mut width = extract_json_f32(obj, "width").map_or(0, |v| v.max(0.0) as u32);
        let mut height = extract_json_f32(obj, "height").map_or(0, |v| v.max(0.0) as u32);
        let mut fps = 30.0_f32;

        if kind == MediaAssetKind::Video
            && let Some(ref p) = media_path
            && (duration_secs <= 0.05 || width == 0 || height == 0)
            && let Some((d, w, h, f)) = media::parse_mp4_header(p)
        {
            if d > 0.05 {
                duration_secs = d;
            }
            if w > 0 && h > 0 {
                width = w;
                height = h;
            }
            if f.is_finite() && f >= 1.0 {
                fps = f;
            }
        }
        if kind == MediaAssetKind::Video && duration_secs <= 0.05 {
            duration_secs = 5.0;
        }
        if width == 0 || height == 0 {
            if aspect_ratio >= 1.0 {
                width = 1920;
                height = (1920.0 / aspect_ratio).round().max(100.0) as u32;
            } else {
                height = 1920;
                width = (1920.0 * aspect_ratio).round().max(100.0) as u32;
            }
        }

        let palette = palette_from_id(&effect_id);
        out.push((
            CapCutLibraryEntry {
                effect_id,
                category: default_cat,
                title,
                kind,
                duration_secs,
                width,
                height,
                fps,
                is_vip,
                commercial_free,
                aspect_ratio,
                media_path,
                fallback_colors: palette,
            },
            cat_ids,
        ));
    }
    out
}

fn extract_json_id_array(src: &str, key: &str) -> Vec<String> {
    let needle = format!("\"{key}\"");
    let Some(pos) = src.find(&needle) else {
        return Vec::new();
    };
    let rest = &src[pos + needle.len()..];
    let Some(lb) = rest.find('[') else {
        return Vec::new();
    };
    let Some(rb) = rest[lb + 1..].find(']') else {
        return Vec::new();
    };
    let inner = &rest[lb + 1..lb + 1 + rb];
    inner
        .split(',')
        .map(|part| part.trim().trim_matches('"').trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect()
}

fn palette_from_id(id: &str) -> [[u8; 3]; 2] {
    let mut hash = 2166136261_u32;
    for b in id.as_bytes() {
        hash ^= u32::from(*b);
        hash = hash.wrapping_mul(16777619);
    }
    let palettes: [[[u8; 3]; 2]; 8] = [
        [[0x2F, 0x5A, 0x7A], [0x6E, 0x9B, 0xB8]],
        [[0x1E, 0x62, 0x5E], [0x4B, 0xA8, 0x9E]],
        [[0x5A, 0x33, 0x4E], [0xA8, 0x68, 0x8C]],
        [[0x4E, 0x42, 0x26], [0x9E, 0x86, 0x52]],
        [[0x2B, 0x3A, 0x58], [0x5B, 0x76, 0xA8]],
        [[0x24, 0x4E, 0x32], [0x58, 0x9E, 0x6A]],
        [[0x58, 0x2E, 0x2E], [0xA4, 0x5C, 0x56]],
        [[0x34, 0x34, 0x3C], [0x64, 0x64, 0x72]],
    ];
    palettes[(hash as usize) % palettes.len()]
}

// ============================================================================
// Graceful Fallback Catalog (used when CapCut Desktop is not installed locally)
// ============================================================================

fn build_fallback_catalog() -> CapCutLibraryCatalog {
    let specs: &[(MediaTreeChild, &[(&str, &str, MediaAssetKind, f64, bool, bool, f32)])] = &[
        (
            MediaTreeChild::Trending,
            &[
                ("7340275362384874754", "Adorable asian baby boy", MediaAssetKind::Photo, 5.0, true, true, 1.50),
                ("7340275333746396418", "Whitsunday Islands", MediaAssetKind::Photo, 5.0, true, true, 1.50),
                ("7341180245124369666", "Young businessman aks for silence", MediaAssetKind::Photo, 5.0, true, true, 0.67),
                ("7340275376125512962", "sliced dry-cured venison", MediaAssetKind::Photo, 5.0, true, true, 1.50),
                ("7106436374370454811", "Black Canvas", MediaAssetKind::Photo, 5.0, false, true, 1.78),
                ("7275640858441960710", "Crepe paper texture background", MediaAssetKind::Photo, 5.0, false, false, 0.67),
            ],
        ),
        (
            MediaTreeChild::ChristmasNewYear,
            &[
                ("fb_xmas_01", "Snowy Christmas Tree", MediaAssetKind::Video, 6.0, true, true, 1.78),
                ("fb_xmas_02", "Golden Fireworks Celebration", MediaAssetKind::Video, 5.0, false, true, 1.78),
                ("fb_xmas_03", "Festive Warm Bokeh Lights", MediaAssetKind::Video, 8.0, true, false, 1.78),
                ("fb_xmas_04", "New Year Countdown Sparkles", MediaAssetKind::Video, 5.0, false, true, 1.78),
            ],
        ),
        (
            MediaTreeChild::GreenScreen,
            &[
                ("fb_gs_01", "Subscribe Bell Green Screen", MediaAssetKind::Video, 4.0, false, true, 1.78),
                ("fb_gs_02", "Explosion Smoke Chroma Key", MediaAssetKind::Video, 3.0, true, true, 1.78),
                ("fb_gs_03", "Like & Share Lower Third", MediaAssetKind::Video, 4.0, false, false, 1.78),
                ("fb_gs_04", "Confetti Burst Green Screen", MediaAssetKind::Video, 5.0, true, true, 1.78),
            ],
        ),
        (
            MediaTreeChild::Background,
            &[
                ("fb_bg_01", "Abstract Cyan Gradient Wave", MediaAssetKind::Video, 10.0, false, true, 1.78),
                ("fb_bg_02", "Minimalist Studio Backdrop", MediaAssetKind::Photo, 5.0, false, true, 1.78),
                ("fb_bg_03", "Neon Grid Tunnel Loop", MediaAssetKind::Video, 8.0, true, true, 1.78),
                ("fb_bg_04", "Soft Paper Grain Canvas", MediaAssetKind::Photo, 5.0, false, false, 1.50),
            ],
        ),
        (
            MediaTreeChild::IntroEnd,
            &[
                ("fb_ie_01", "Cinematic Film Countdown", MediaAssetKind::Video, 5.0, false, true, 1.78),
                ("fb_ie_02", "Thanks For Watching Outro", MediaAssetKind::Video, 6.0, true, true, 1.78),
                ("fb_ie_03", "Vlog Opening Glitch Flash", MediaAssetKind::Video, 4.0, false, true, 1.78),
                ("fb_ie_04", "Minimal End Screen Cards", MediaAssetKind::Video, 7.0, true, false, 1.78),
            ],
        ),
        (
            MediaTreeChild::LibraryTransitions,
            &[
                ("fb_tr_01", "Light Leak Film Burn", MediaAssetKind::Video, 2.0, false, true, 1.78),
                ("fb_tr_02", "Ink Splash Matte Wipe", MediaAssetKind::Video, 2.0, true, true, 1.78),
                ("fb_tr_03", "VHS Glitch Static Sweep", MediaAssetKind::Video, 2.0, false, true, 1.78),
                ("fb_tr_04", "Camera Flash Whip Pan", MediaAssetKind::Video, 2.0, true, false, 1.78),
            ],
        ),
        (
            MediaTreeChild::Scenery,
            &[
                ("fb_sc_01", "Sunset Ocean Aerial Drone", MediaAssetKind::Video, 8.0, true, true, 1.78),
                ("fb_sc_02", "Misty Alpine Mountain Peaks", MediaAssetKind::Photo, 5.0, false, true, 1.50),
                ("fb_sc_03", "Tokyo Night City Timelapse", MediaAssetKind::Video, 7.0, true, true, 1.78),
                ("fb_sc_04", "Golden Hour Forest Sunlight", MediaAssetKind::Video, 6.0, false, false, 1.78),
            ],
        ),
        (
            MediaTreeChild::Atmosphere,
            &[
                ("fb_at_01", "Floating Golden Dust Motes", MediaAssetKind::Video, 8.0, false, true, 1.78),
                ("fb_at_02", "Falling Rain Drops Overlay", MediaAssetKind::Video, 6.0, true, true, 1.78),
                ("fb_at_03", "Dreamy Prism Lens Flare", MediaAssetKind::Video, 5.0, false, true, 1.78),
                ("fb_at_04", "Drifting Fog Clouds Loop", MediaAssetKind::Video, 9.0, true, false, 1.78),
            ],
        ),
        (
            MediaTreeChild::Life,
            &[
                ("fb_lf_01", "Morning Coffee Pour Slowmo", MediaAssetKind::Video, 6.0, false, true, 1.78),
                ("fb_lf_02", "Creative Desk Workspace", MediaAssetKind::Photo, 5.0, true, true, 1.50),
                ("fb_lf_03", "Street Walk Golden Sunset", MediaAssetKind::Video, 7.0, false, true, 1.78),
                ("fb_lf_04", "Cooking Fresh Pasta Steam", MediaAssetKind::Video, 5.0, true, false, 1.78),
            ],
        ),
    ];

    let mut by_category: HashMap<MediaTreeChild, Vec<CapCutLibraryEntry>> = HashMap::new();
    for &(cat, rows) in specs {
        let mut list = Vec::with_capacity(rows.len());
        for &(id, title, kind, dur, vip, comm, aspect) in rows {
            let (w, h) = if aspect >= 1.0 {
                (1920, (1920.0 / aspect).round() as u32)
            } else {
                ((1920.0 * aspect).round() as u32, 1920)
            };
            list.push(CapCutLibraryEntry {
                effect_id: id.to_owned(),
                category: cat,
                title: title.to_owned(),
                kind,
                duration_secs: dur,
                width: w,
                height: h,
                fps: 30.0,
                is_vip: vip,
                commercial_free: comm,
                aspect_ratio: aspect,
                media_path: None,
                fallback_colors: palette_from_id(id),
            });
        }
        by_category.insert(cat, list);
    }
    finalize_catalog(by_category, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_json_parser_and_live_capcut_cache_load_all_9_categories() {
        let sample = r#"{"data":{"effect_item_list":[
            {"common_attr":{"id":"7340275362384874754","effect_id":"7340275362384874754","effect_type":9,"title":"Adorable asian baby boy","is_business":true,"aspect_ratio":1.5,"category_ids":["1306371","5223363"]},"business_info":{"json_str":"{\"is_vip\":true}"}},
            {"common_attr":{"id":"7275640858441960710","effect_id":"7275640858441960710","effect_type":9,"title":"Crepe paper texture background","is_business":false,"aspect_ratio":0.67,"category_ids":["1306371"]}}
        ]}}"#;
        let parsed = parse_effect_item_list(sample, MediaTreeChild::Trending, None);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].0.effect_id, "7340275362384874754");
        assert_eq!(parsed[0].0.title, "Adorable asian baby boy");
        assert!(parsed[0].0.is_vip);
        assert!(parsed[0].0.commercial_free);
        assert_eq!(parsed[0].0.kind, MediaAssetKind::Photo);
        assert!((parsed[0].0.duration_secs - 5.0).abs() < 0.01);
        assert!(!parsed[1].0.is_vip);
        assert!(!parsed[1].0.commercial_free);

        let catalog = capcut_library_catalog();
        for &(cat, _) in CAPCUT_LIBRARY_CATEGORIES {
            assert!(
                !catalog.entries_for(cat).is_empty(),
                "Media > Library category {cat:?} must not be empty"
            );
        }
        let trending = catalog.entries_for(MediaTreeChild::Trending);
        assert!(!trending.is_empty());

        if catalog.from_live_capcut_cache {
            assert!(
                catalog.total_category_entries() >= 140,
                "expected full live plain CapCut Library catalog (>=140 entries across 9 categories), got {}",
                catalog.total_category_entries()
            );
            assert!(
                trending[0].media_path.as_ref().is_some_and(|p| p.is_file()),
                "Trending[0] must resolve to a real plain file in Cache\\onlineMaterial"
            );
            for &(cat, _) in CAPCUT_LIBRARY_CATEGORIES {
                let items = catalog.entries_for(cat);
                let real_files = items
                    .iter()
                    .filter(|e| e.media_path.as_ref().is_some_and(|p| p.is_file()))
                    .count();
                assert!(
                    real_files >= 5,
                    "expected >=5 real plain local CapCut files for {cat:?}, got {real_files}"
                );
            }
        } else {
            assert_eq!(trending[0].title, "Adorable asian baby boy");
        }
    }
}
