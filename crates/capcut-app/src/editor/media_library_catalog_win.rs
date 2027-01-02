//! Zero-dependency runtime CapCut Desktop 10.0 `Media > Library` catalog & thumbnail loader.
//!
//! Reads the user's local CapCut Desktop cache strictly read-only at runtime (never ships,
//! modifies, or decrypts proprietary CapCut files):
//! - Catalog metadata across all 9 Library categories (`Trending`, `Christmas&New Year`,
//!   `Green Screen`, `Background`, `Intro&End`, `Transitions`, `Scenery`, `Atmosphere`, `Life`)
//!   via dynamic `winsqlite3.dll` from `%LOCALAPPDATA%\CapCut\User Data\Cache\ressdk_db\*\rp.db`,
//!   preserving CapCut's exact latest-session page-1 -> page-2 sequence and integer duration badges.
//! - Plain unencrypted JPEG/PNG/WebP cover thumbnails resolved via RFC 1321 MD5 of the last path
//!   segment of `common_attr.cover_url.{static_img,small}` inside `Cache\image\`.
//! - Plain unencrypted standard MP4/JPEG/PNG/WebP stock files matched via `md5(effect_id)` inside
//!   `Cache\onlineMaterial\` (strictly skipping `bdve`/`crpt` protected cache containers).
//! - Asynchronous background thumbnail decoding via Windows WIC (`decode_image_rgba_fitted`) with
//!   FFmpeg / Win32 Shell fallback and LRU texture eviction.
//! - Graceful built-in fallback catalog when CapCut Desktop is not installed locally.

#![allow(dead_code)]

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use capcut_core::editor::{MediaAssetKind, MediaTreeChild};
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};

use super::bubble_catalog_win::{
    AsyncCatalog, capcut_user_cache_root, extract_json_bool, extract_json_f32, extract_json_string,
    find_matching_brace, list_capcut_ressdk_dbs, md5_hex, query_capcut_http_cache_fast,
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
    /// Exact clip duration in seconds (`5.0` for static photos matching CapCut `00:00:05:00`,
    /// `video.duration_ms / 1000.0` or MP4 header duration for videos).
    pub duration_secs: f64,
    /// Exact integer seconds displayed on CapCut's `OnlineMediaInfoView.qml` top-right `MM:SS`
    /// badge (`video.duration`, which equals `ceil(duration_ms / 1000.0)`).
    pub badge_duration_secs: u64,
    pub width: u32,
    pub height: u32,
    pub fps: f32,
    pub is_vip: bool,
    pub commercial_free: bool,
    pub aspect_ratio: f32,
    /// Plain unencrypted cover thumbnail inside `%LOCALAPPDATA%\CapCut\User Data\Cache\image\`.
    pub cover_path: Option<PathBuf>,
    /// Plain unencrypted standard media file inside `%LOCALAPPDATA%\CapCut\User Data\Cache\onlineMaterial\`.
    pub media_path: Option<PathBuf>,
    /// Procedural fallback palette used only when CapCut's local cache is absent.
    pub fallback_colors: [[u8; 3]; 2],
}

impl CapCutLibraryEntry {
    /// Formats CapCut's `MM:SS` duration badge (`OnlineMediaInfoView.qml`).
    #[must_use]
    pub fn format_duration_badge(&self) -> String {
        let total_secs = if self.badge_duration_secs > 0 {
            self.badge_duration_secs
        } else {
            self.duration_secs.max(0.0).ceil() as u64
        };
        let mins = total_secs / 60;
        let secs = total_secs % 60;
        format!("{mins:02}:{secs:02}")
    }

    /// Returns `true` if either a plain local cover image or plain local media file exists.
    #[must_use]
    pub fn has_local_visual(&self) -> bool {
        self.cover_path.is_some() || self.media_path.is_some()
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

static LIBRARY_CATALOG: AsyncCatalog<CapCutLibraryCatalog> = AsyncCatalog::new();

/// Non-blocking UI accessor for CapCut `Media > Library` catalog (`0.0ms` on UI thread).
pub(super) fn try_capcut_library_catalog(
    ctx: &egui::Context,
) -> Option<&'static CapCutLibraryCatalog> {
    LIBRARY_CATALOG.try_get(ctx, "alur-library-cat", load_capcut_library_catalog)
}

/// Proactively warms the `Media > Library` catalog on the calling background worker thread.
pub(super) fn prewarm_capcut_library_catalog_on_bg(ctx: &egui::Context) {
    LIBRARY_CATALOG.ensure_loaded_on_bg_thread(ctx, load_capcut_library_catalog);
}

/// Returns the process-wide cached CapCut Desktop 10.0 `Media > Library` catalog.
pub fn capcut_library_catalog() -> &'static CapCutLibraryCatalog {
    LIBRARY_CATALOG.get_blocking(load_capcut_library_catalog)
}

// ============================================================================
// Asynchronous LRU Thumbnail Cache (Plain Cache\image Covers + Media Fallback)
// ============================================================================

const LIBRARY_THUMB_LRU_MAX: usize = 360;
const LIBRARY_THUMB_MAX_EDGE: usize = 288;

struct DecodedLibraryThumb {
    effect_id: String,
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

struct LibraryThumbJob {
    effect_id: String,
    cover_path: Option<PathBuf>,
    media_path: Option<PathBuf>,
    kind: MediaAssetKind,
    ctx: egui::Context,
}

pub struct LibraryThumbCache {
    textures: HashMap<String, TextureHandle>,
    lru: VecDeque<String>,
    in_flight: HashSet<String>,
    failed: HashSet<String>,
    req_tx: mpsc::Sender<LibraryThumbJob>,
    res_rx: mpsc::Receiver<(String, Option<DecodedLibraryThumb>)>,
}

impl LibraryThumbCache {
    fn new() -> Self {
        let (req_tx, req_rx) = mpsc::channel::<LibraryThumbJob>();
        let (res_tx, res_rx) = mpsc::channel::<(String, Option<DecodedLibraryThumb>)>();

        std::thread::Builder::new()
            .name("alur-library-thumb-worker".into())
            .spawn(move || {
                while let Ok(job) = req_rx.recv() {
                    let decoded = decode_library_thumbnail(
                        &job.effect_id,
                        job.cover_path.as_deref(),
                        job.media_path.as_deref(),
                        job.kind,
                    );
                    let _ = res_tx.send((job.effect_id, decoded));
                    job.ctx.request_repaint();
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
        while uploaded < 24 {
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
        if entry.cover_path.is_none() && entry.media_path.is_none() {
            return None;
        }
        if !self.in_flight.contains(&entry.effect_id) && !self.failed.contains(&entry.effect_id) {
            self.in_flight.insert(entry.effect_id.clone());
            let _ = self.req_tx.send(LibraryThumbJob {
                effect_id: entry.effect_id.clone(),
                cover_path: entry.cover_path.clone(),
                media_path: entry.media_path.clone(),
                kind: entry.kind,
                ctx: ctx.clone(),
            });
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

/// Decodes a Library card thumbnail, strongly preferring CapCut's exact plain unencrypted
/// `Cache\image\<hash>` poster frame (via Windows WIC with FFmpeg WebP/JPEG fallback), then
/// falling back to `Cache\onlineMaterial\` when no cover is cached.
pub(super) fn decode_library_thumbnail_rgba(
    cover_path: Option<&Path>,
    media_path: Option<&Path>,
    kind: MediaAssetKind,
    max_edge: usize,
) -> Option<(usize, usize, Vec<u8>)> {
    if let Some(cov) = cover_path {
        if let Some(img) = decode_image_rgba_fitted(cov, max_edge) {
            return Some((img.width, img.height, img.rgba));
        }
        if let Some(f) = media::decode_video_frame_fast(cov, max_edge as u32, max_edge as u32) {
            return Some((f.width as usize, f.height as usize, f.rgba));
        }
    }
    let path = media_path?;
    match kind {
        MediaAssetKind::Photo => {
            if let Some(img) = decode_image_rgba_fitted(path, max_edge) {
                return Some((img.width, img.height, img.rgba));
            }
            media::extract_shell_thumbnail(path, false)
                .map(|f| (f.width as usize, f.height as usize, f.rgba))
        }
        MediaAssetKind::Video => {
            if let Some(f) = media::extract_shell_thumbnail(path, false) {
                return Some((f.width as usize, f.height as usize, f.rgba));
            }
            media::decode_video_frame_fast(path, max_edge as u32, (max_edge as u32 * 2) / 3)
                .map(|f| (f.width as usize, f.height as usize, f.rgba))
        }
        MediaAssetKind::Audio => None,
    }
}

fn decode_library_thumbnail(
    effect_id: &str,
    cover_path: Option<&Path>,
    media_path: Option<&Path>,
    kind: MediaAssetKind,
) -> Option<DecodedLibraryThumb> {
    let (width, height, rgba) =
        decode_library_thumbnail_rgba(cover_path, media_path, kind, LIBRARY_THUMB_MAX_EDGE)?;
    Some(DecodedLibraryThumb {
        effect_id: effect_id.to_owned(),
        width,
        height,
        rgba,
    })
}

// ============================================================================
// Runtime Read-Only CapCut Cache Loader (`ressdk_db/*/rp.db` + `image` + `onlineMaterial`)
// ============================================================================

/// Read-only index of CapCut's plain `Cache\image\` cover folder and plain `Cache\onlineMaterial\`
/// media folder.
pub struct LocalLibraryCacheIndex {
    pub image_dir: PathBuf,
    pub image_names: HashSet<String>,
    pub online_files: HashMap<String, (PathBuf, MediaAssetKind)>,
}

impl LocalLibraryCacheIndex {
    fn resolve_plain_cover(&self, urls: &[String]) -> Option<PathBuf> {
        for url in urls {
            let Some(seg) = extract_url_last_path_segment(url) else {
                continue;
            };
            let before_tilde = seg.split('~').next().unwrap_or(seg);
            for candidate in [seg, before_tilde] {
                if candidate.is_empty() {
                    continue;
                }
                let hash = md5_hex(candidate.as_bytes());
                if self.image_names.contains(&hash) {
                    let path = self.image_dir.join(&hash);
                    if is_plain_standard_image_file(&path) {
                        return Some(path);
                    }
                }
            }
        }
        None
    }
}

#[cfg(windows)]
fn load_capcut_library_catalog() -> CapCutLibraryCatalog {
    let Some(cache_root) = capcut_user_cache_root() else {
        return build_fallback_catalog();
    };
    let image_dir = cache_root.join("image");
    let image_names = index_filename_set(&image_dir);
    let online_dir = cache_root.join("onlineMaterial");
    let online_files = index_online_material_dir(&online_dir);
    if image_names.is_empty() && online_files.is_empty() {
        return build_fallback_catalog();
    }

    let cache_index = LocalLibraryCacheIndex {
        image_dir,
        image_names,
        online_files,
    };

    let dbs = list_capcut_ressdk_dbs(&cache_root);
    let mut db_results: Vec<HashMap<MediaTreeChild, Vec<CapCutLibraryEntry>>> = Vec::new();
    let mut best_idx = 0usize;
    let mut best_score: (usize, usize) = (0, 0);

    for db_path in &dbs {
        let candidate = load_library_from_single_db(db_path, &cache_index);
        let populated_cats = CAPCUT_LIBRARY_CATEGORIES
            .iter()
            .filter(|&&(cat, _)| candidate.get(&cat).is_some_and(|v| !v.is_empty()))
            .count();
        let total_items: usize = candidate.values().map(Vec::len).sum();
        let score = (populated_cats, total_items);
        if score > best_score {
            best_score = score;
            best_idx = db_results.len();
        }
        db_results.push(candidate);
    }

    if best_score.1 == 0 || db_results.is_empty() {
        return build_fallback_catalog();
    }

    // Lead every category with the primary active profile DB's exact page-1 -> page-2 sequence,
    // then backfill any additional unique plain playable MP4s / photos from secondary profile DBs.
    let mut by_category: HashMap<MediaTreeChild, Vec<CapCutLibraryEntry>> = HashMap::new();
    let mut seen_per_cat: HashMap<MediaTreeChild, HashSet<String>> = HashMap::new();
    let order_indices: Vec<usize> = std::iter::once(best_idx)
        .chain((0..db_results.len()).filter(|&i| i != best_idx))
        .collect();
    for db_i in order_indices {
        let map = &db_results[db_i];
        for &(cat, _) in CAPCUT_LIBRARY_CATEGORIES {
            if let Some(items) = map.get(&cat) {
                let seen = seen_per_cat.entry(cat).or_default();
                let out = by_category.entry(cat).or_default();
                for item in items {
                    if seen.insert(item.effect_id.clone()) {
                        out.push(item.clone());
                    }
                }
            }
        }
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

#[cfg(windows)]
fn load_library_from_single_db(
    db_path: &Path,
    cache_index: &LocalLibraryCacheIndex,
) -> HashMap<MediaTreeChild, Vec<CapCutLibraryEntry>> {
    // Per category: map `page_bucket -> (next_offset, entries)`. Because we iterate newest-first
    // (`timestamp DESC`), the first row seen for each `(category, page_bucket)` is CapCut's exact
    // latest live page, cleanly skipping stale historical rows from older sessions.
    let mut pages_by_cat: HashMap<MediaTreeChild, HashMap<u32, (u32, Vec<CapCutLibraryEntry>)>> =
        HashMap::new();

    // 1. `Trending` page 1 from `get_panel_info_4317D60B...` (`category_resources["1306371"]`).
    let panel_bodies = query_capcut_http_cache_fast(
        db_path,
        |url| url.starts_with("/artist/v1/panel/get_panel_info_4317D60B284A81A8B4E3D4EF49ABBB12"),
        true,
        |text| text.contains("\"1306371\"") && text.contains("\"effect_item_list\""),
    );
    for body in panel_bodies {
        let parsed = parse_capcut_library_panel_trending_json(&body, cache_index);
        if !parsed.is_empty() {
            pages_by_cat
                .entry(MediaTreeChild::Trending)
                .or_default()
                .insert(0, (0, parsed));
            break;
        }
    }

    // 2. All 9 categories (page 1 + page 2 + ...) from `get_resources_by_category_id_%`,
    //    ordered `timestamp DESC` so newest session wins every page bucket.
    let cat_bodies = query_capcut_http_cache_fast(
        db_path,
        |url| {
            url.starts_with("/artist/v1/effect/get_resources_by_category_id_")
                && url.contains("_insert_")
        },
        true,
        |text| {
            text.len() > 4000
                && text.contains("\"effect_item_list\"")
                && CAPCUT_LIBRARY_CATEGORIES
                    .iter()
                    .any(|(_, cid)| text.contains(cid))
        },
    );
    for body in cat_bodies {
        if let Some((cat, next_offset, items)) =
            parse_capcut_library_category_json(&body, cache_index)
            && !items.is_empty()
        {
            let bucket = library_page_bucket(next_offset);
            pages_by_cat
                .entry(cat)
                .or_default()
                .entry(bucket)
                .or_insert((next_offset, items));
        }
    }

    // Assemble each category strictly in ascending `next_offset` order (page 1 -> page 2 -> ...),
    // matching CapCut's exact `LoadOnDemandPanel` feed order and top/bottom card parity.
    let mut by_category: HashMap<MediaTreeChild, Vec<CapCutLibraryEntry>> = HashMap::new();
    for &(cat, _) in CAPCUT_LIBRARY_CATEGORIES {
        if let Some(buckets) = pages_by_cat.remove(&cat) {
            let mut ordered: Vec<(u32, Vec<CapCutLibraryEntry>)> = buckets.into_values().collect();
            ordered.sort_by_key(|(off, _)| *off);
            let mut merged = Vec::new();
            for (_, items) in ordered {
                for mut item in items {
                    item.category = cat;
                    merged.push(item);
                }
            }
            if !merged.is_empty() {
                by_category.insert(cat, merged);
            }
        }
    }
    by_category
}

#[cfg(not(windows))]
fn load_capcut_library_catalog() -> CapCutLibraryCatalog {
    build_fallback_catalog()
}

/// Maps CapCut's `next_offset` (`50/51` for page 1, `67/83/93/100` for page 2, `150` for page 3...)
/// into a deterministic page bucket index.
#[must_use]
pub(super) const fn library_page_bucket(next_offset: u32) -> u32 {
    if next_offset <= 55 {
        0
    } else if next_offset <= 110 {
        1
    } else {
        next_offset / 50
    }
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

fn index_filename_set(dir: &Path) -> HashSet<String> {
    let mut set = HashSet::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return set;
    };
    for entry in rd.flatten() {
        if let Some(name) = entry.file_name().to_str() {
            set.insert(name.to_ascii_lowercase());
        }
    }
    set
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

/// Verifies `path` begins with standard unencrypted JPEG, PNG, or WebP magic bytes.
fn is_plain_standard_image_file(path: &Path) -> bool {
    use std::io::Read;
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    let mut head = [0u8; 12];
    if file.read_exact(&mut head).is_err() {
        return false;
    }
    let is_jpeg = head[0] == 0xFF && head[1] == 0xD8 && head[2] == 0xFF;
    let is_png = &head[0..4] == b"\x89PNG";
    let is_webp = &head[0..4] == b"RIFF" && &head[8..12] == b"WEBP";
    is_jpeg || is_png || is_webp
}

/// Verifies `path` is a standard, unencrypted JPEG / PNG / WebP / MP4 file (strictly rejecting
/// proprietary DRM/encrypted containers such as CapCut `bdve`/`crpt` cache packages).
fn classify_plain_standard_media_file(path: &Path) -> Option<MediaAssetKind> {
    use std::io::{Read, Seek, SeekFrom};

    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    if len < 16 {
        return None;
    }
    let mut head = [0u8; 12];
    file.read_exact(&mut head).ok()?;

    // Reject any file carrying a `bdve`/`crpt` protected trailer at the tail.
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

/// Extracts the final URL path segment (after the last `/` and before `?` or `#`).
#[must_use]
pub(super) fn extract_url_last_path_segment(url: &str) -> Option<&str> {
    let before_q = url.split(['?', '#']).next()?;
    let seg = before_q.rsplit('/').next()?;
    (!seg.is_empty()).then_some(seg)
}

// ============================================================================
// Pure-Rust CapCut `onlineMaterial` JSON Parsers (zero external crate deps)
// ============================================================================

/// Parses `category_resources["1306371"].effect_item_list` from `get_panel_info_4317D60B...`.
#[must_use]
pub fn parse_capcut_library_panel_trending_json(
    json: &str,
    cache_index: &LocalLibraryCacheIndex,
) -> Vec<CapCutLibraryEntry> {
    let Some(cat_pos) = json.find("\"1306371\"") else {
        return Vec::new();
    };
    let tail = &json[cat_pos..];
    let items = parse_effect_item_list(tail, MediaTreeChild::Trending, Some(cache_index));
    items.into_iter().map(|(entry, _)| entry).collect()
}

/// Parses a `get_resources_by_category_id_*` JSON body and returns
/// `(category, next_offset, entries)` using majority vote across every item's `category_ids`.
#[must_use]
pub fn parse_capcut_library_category_json(
    json: &str,
    cache_index: &LocalLibraryCacheIndex,
) -> Option<(MediaTreeChild, u32, Vec<CapCutLibraryEntry>)> {
    let parsed = parse_effect_item_list(json, MediaTreeChild::Trending, Some(cache_index));
    if parsed.is_empty() {
        return None;
    }

    let next_offset = extract_json_f32(json, "next_offset")
        .map_or(50, |v| v.max(0.0).round() as u32);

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
    Some((best_cat, next_offset, entries))
}

/// Parses `"effect_item_list": [ { ... }, ... ]` into `(CapCutLibraryEntry, category_ids)` pairs.
/// When `cache_index` is `Some`, filters strictly to items that have either a plain local
/// `Cache\image\` cover or a plain local `Cache\onlineMaterial\` media file.
pub(super) fn parse_effect_item_list(
    src: &str,
    default_cat: MediaTreeChild,
    cache_index: Option<&LocalLibraryCacheIndex>,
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

        let effect_type = extract_json_f32(obj, "effect_type").map(|v| v.round() as i32);

        let (cover_path, media_path, kind) = if let Some(idx) = cache_index {
            let cover_urls = extract_cover_urls(obj);
            let cov = idx.resolve_plain_cover(&cover_urls);
            let h = md5_hex(effect_id.as_bytes());
            let found_media = idx.online_files.get(&h).cloned().or_else(|| {
                extract_json_string(obj, "id")
                    .filter(|alt| alt != &effect_id)
                    .and_then(|alt| idx.online_files.get(&md5_hex(alt.as_bytes())).cloned())
            });
            let (mp, dk) = match found_media {
                Some((p, k)) => (Some(p), Some(k)),
                None => (None, None),
            };
            let resolved_kind = match effect_type {
                Some(5) => MediaAssetKind::Video,
                Some(9) => MediaAssetKind::Photo,
                _ => dk.unwrap_or(MediaAssetKind::Photo),
            };
            // Strict Option-1 playability filter:
            // - Videos MUST have a real, plain, unencrypted standard `.mp4` file in
            //   `Cache\onlineMaterial\` (never substitute a static cover image for a protected
            //   `bdve`/`crpt` video container).
            // - Photos MUST have a real plain image (`Cache\onlineMaterial\` or `Cache\image\`).
            match resolved_kind {
                MediaAssetKind::Video => {
                    if dk != Some(MediaAssetKind::Video) || mp.is_none() {
                        continue;
                    }
                }
                MediaAssetKind::Photo => {
                    if mp.is_none() && cov.is_none() {
                        continue;
                    }
                }
                MediaAssetKind::Audio => continue,
            }
            (cov, mp, resolved_kind)
        } else {
            let resolved_kind = match effect_type {
                Some(5) => MediaAssetKind::Video,
                _ => MediaAssetKind::Photo,
            };
            (None, None, resolved_kind)
        };

        let title = extract_json_string(obj, "title")
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| format!("Stock {effect_id}"));
        let commercial_free = extract_json_bool(obj, "is_business").unwrap_or(false);
        let is_vip = obj.contains("\"is_vip\":true")
            || obj.contains("\\\"is_vip\\\":true")
            || obj.contains("\"is_vip\": true")
            || obj.contains("\\\"is_vip\\\": true");
        let aspect_ratio = extract_json_f32(obj, "aspect_ratio")
            .filter(|a| a.is_finite() && *a > 0.1 && *a < 10.0)
            .unwrap_or(1.5);
        let cat_ids = extract_json_id_array(obj, "category_ids");

        let video_obj = extract_json_subobject(obj, "video");
        let video_dur_int = video_obj
            .and_then(|v| extract_json_f32(v, "duration"))
            .or_else(|| extract_json_f32(obj, "duration"))
            .filter(|d| d.is_finite() && *d >= 0.5 && *d < 3600.0)
            .map(|d| d.round() as u64);
        let video_dur_ms = video_obj
            .and_then(|v| extract_json_f32(v, "duration_ms"))
            .or_else(|| extract_json_f32(obj, "duration_ms"))
            .filter(|ms| ms.is_finite() && *ms > 50.0)
            .map(|ms| f64::from(ms) / 1000.0);

        let mut duration_secs = if kind == MediaAssetKind::Photo {
            5.0
        } else {
            video_dur_ms
                .or_else(|| video_dur_int.map(|s| s as f64))
                .unwrap_or(0.0)
        };
        let mut badge_duration_secs = if kind == MediaAssetKind::Photo {
            5
        } else {
            video_dur_int.unwrap_or_else(|| {
                if duration_secs > 0.05 {
                    duration_secs.ceil() as u64
                } else {
                    0
                }
            })
        };

        let mut width = video_obj
            .and_then(|v| extract_json_f32(v, "width"))
            .or_else(|| extract_json_f32(obj, "width"))
            .map_or(0, |v| v.max(0.0) as u32);
        let mut height = video_obj
            .and_then(|v| extract_json_f32(v, "height"))
            .or_else(|| extract_json_f32(obj, "height"))
            .map_or(0, |v| v.max(0.0) as u32);
        let mut fps = 30.0_f32;

        if kind == MediaAssetKind::Video
            && let Some(ref p) = media_path
            && let Some((d, w, h, f)) = media::parse_mp4_header(p)
        {
            if d > 0.05 {
                duration_secs = d;
            }
            if badge_duration_secs == 0 && d > 0.05 {
                badge_duration_secs = d.ceil() as u64;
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
            duration_secs = if badge_duration_secs > 0 {
                badge_duration_secs as f64
            } else {
                5.0
            };
        }
        if kind == MediaAssetKind::Video && badge_duration_secs == 0 {
            badge_duration_secs = duration_secs.ceil().max(1.0) as u64;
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
                badge_duration_secs,
                width,
                height,
                fps,
                is_vip,
                commercial_free,
                aspect_ratio,
                cover_path,
                media_path,
                fallback_colors: palette,
            },
            cat_ids,
        ));
    }
    out
}

fn extract_json_subobject<'a>(src: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{key}\"");
    let pos = src.find(&needle)?;
    let rest = &src[pos + needle.len()..];
    let colon = rest.find(':')?;
    let after_colon = &rest[colon + 1..];
    let trim_offset = after_colon.len() - after_colon.trim_start().len();
    let trimmed = &after_colon[trim_offset..];
    if !trimmed.starts_with('{') {
        return None;
    }
    let end = find_matching_brace(trimmed.as_bytes(), 0)?;
    Some(&trimmed[..=end])
}

fn extract_cover_urls(obj: &str) -> Vec<String> {
    let mut urls = Vec::new();
    if let Some(cov) = extract_json_subobject(obj, "cover_url") {
        for key in ["static_img", "small", "medium", "large"] {
            if let Some(u) = extract_json_string(cov, key)
                && u.starts_with("http")
                && !urls.contains(&u)
            {
                urls.push(u);
            }
        }
    }
    urls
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
                ("fb_xmas_01", "321", MediaAssetKind::Video, 4.0, false, true, 1.78),
                ("fb_xmas_02", "4k Candles burning in the night", MediaAssetKind::Video, 15.0, false, true, 1.78),
                ("fb_xmas_03", "Happy New Year Scene", MediaAssetKind::Video, 11.0, false, false, 1.78),
                ("fb_xmas_04", "Falling down White Snowflakes", MediaAssetKind::Video, 10.0, false, true, 1.78),
            ],
        ),
        (
            MediaTreeChild::GreenScreen,
            &[
                ("fb_gs_01", "3d animation of stacks green screen", MediaAssetKind::Video, 16.0, true, true, 1.78),
                ("fb_gs_02", "Old letters on greenscreen", MediaAssetKind::Video, 9.0, true, true, 1.78),
                ("fb_gs_03", "Coin rainy animation green screen", MediaAssetKind::Video, 7.0, true, false, 1.78),
                ("fb_gs_04", "Hand holding green screen phone", MediaAssetKind::Video, 8.0, true, true, 1.78),
            ],
        ),
        (
            MediaTreeChild::Background,
            &[
                ("fb_bg_01", "4K Time lapse, beautiful clouds", MediaAssetKind::Video, 14.0, true, true, 1.78),
                ("fb_bg_02", "Abstract fire Hearts tunnel", MediaAssetKind::Video, 11.0, true, true, 1.78),
                ("fb_bg_03", "Floating pink heart background", MediaAssetKind::Video, 24.0, true, true, 1.78),
                ("fb_bg_04", "3D animation of planet Earth", MediaAssetKind::Video, 11.0, true, false, 1.78),
            ],
        ),
        (
            MediaTreeChild::IntroEnd,
            &[
                ("fb_ie_01", "Animation of welcome lined paper", MediaAssetKind::Video, 10.0, true, true, 1.78),
                ("fb_ie_02", "Smartphone on a desk", MediaAssetKind::Video, 10.0, true, true, 1.78),
                ("fb_ie_03", "Welcome circular letters", MediaAssetKind::Video, 8.0, true, true, 1.78),
                ("fb_ie_04", "Hit the like icon loop", MediaAssetKind::Video, 7.0, true, false, 1.78),
            ],
        ),
        (
            MediaTreeChild::LibraryTransitions,
            &[
                ("fb_tr_01", "Abstract transitions dark matte", MediaAssetKind::Video, 6.0, true, true, 1.78),
                ("fb_tr_02", "5 pattern circles transition", MediaAssetKind::Video, 7.0, true, true, 1.78),
                ("fb_tr_03", "Liquid drop ink transition", MediaAssetKind::Video, 13.0, true, true, 1.78),
                ("fb_tr_04", "Gold diamond matte transition", MediaAssetKind::Video, 6.0, true, false, 1.78),
            ],
        ),
        (
            MediaTreeChild::Scenery,
            &[
                ("fb_sc_01", "Little flower close-up", MediaAssetKind::Video, 6.0, false, true, 1.78),
                ("fb_sc_02", "Aerial view of a beach", MediaAssetKind::Video, 31.0, false, true, 1.78),
                ("fb_sc_03", "Aerial view of Khao Sok mountains", MediaAssetKind::Video, 56.0, false, true, 1.78),
                ("fb_sc_04", "Shoot tall buildings from below", MediaAssetKind::Video, 8.0, false, false, 1.78),
            ],
        ),
        (
            MediaTreeChild::Atmosphere,
            &[
                ("fb_at_01", "New Moon Night Sky Background", MediaAssetKind::Video, 14.0, false, true, 1.78),
                ("fb_at_02", "Warm bokeh sparks glow", MediaAssetKind::Video, 21.0, false, true, 1.78),
                ("fb_at_03", "Starlight night dust", MediaAssetKind::Video, 12.0, false, true, 1.78),
                ("fb_at_04", "A realistic fiery explosion cloud", MediaAssetKind::Video, 9.0, false, false, 1.78),
            ],
        ),
        (
            MediaTreeChild::Life,
            &[
                ("fb_lf_01", "Happy family run at sunset", MediaAssetKind::Video, 25.0, false, true, 1.78),
                ("fb_lf_02", "Camping with campfire at dusk", MediaAssetKind::Video, 14.0, false, true, 1.78),
                ("fb_lf_03", "Graduates throw caps into sky", MediaAssetKind::Video, 22.0, false, true, 1.78),
                ("fb_lf_04", "Blue camper van coastal road", MediaAssetKind::Video, 17.0, false, false, 1.78),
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
                badge_duration_secs: dur.ceil() as u64,
                width: w,
                height: h,
                fps: 30.0,
                is_vip: vip,
                commercial_free: comm,
                aspect_ratio: aspect,
                cover_path: None,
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
            {"common_attr":{"id":"7106436207264959771","effect_id":"7106436207264959771","effect_type":5,"title":"321","is_business":true,"aspect_ratio":1.775,"category_ids":["29184067"]},"video":{"duration":4,"duration_ms":3933,"origin_video":{"width":1080,"height":720}}},
            {"common_attr":{"id":"7330890575186529537","effect_id":"7330890575186529537","effect_type":5,"title":"3d animation","is_business":true,"aspect_ratio":1.778,"category_ids":["5223235"]},"business_info":{"json_str":"{\"is_vip\":true}"},"video":{"duration":16,"duration_ms":15100,"origin_video":{"width":1920,"height":1080}}}
        ]}}"#;
        let parsed = parse_effect_item_list(sample, MediaTreeChild::Trending, None);
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].0.effect_id, "7340275362384874754");
        assert_eq!(parsed[0].0.title, "Adorable asian baby boy");
        assert!(parsed[0].0.is_vip);
        assert!(parsed[0].0.commercial_free);
        assert_eq!(parsed[0].0.kind, MediaAssetKind::Photo);
        assert!((parsed[0].0.duration_secs - 5.0).abs() < 0.01);
        assert_eq!(parsed[1].0.kind, MediaAssetKind::Video);
        assert_eq!(parsed[1].0.format_duration_badge(), "00:04");
        assert!((parsed[1].0.duration_secs - 3.933).abs() < 0.01);
        assert_eq!(parsed[2].0.format_duration_badge(), "00:16");
        assert!(parsed[2].0.is_vip);

        assert_eq!(
            extract_url_last_path_segment(
                "https://p16-heycan-image-sign-sg.ibyteimg.com/tos-alisg/10aeb38b~tplv-resize:0:0.webp?x-expires=123"
            ),
            Some("10aeb38b~tplv-resize:0:0.webp")
        );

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
                catalog.total_category_entries() >= 180,
                "expected full playable CapCut Library catalog (>=180 playable videos + photos across 9 categories), got {}",
                catalog.total_category_entries()
            );
            assert_eq!(trending[0].title, "Adorable asian baby boy");
            assert!(trending[0].is_vip);
            assert!(
                trending[0].cover_path.as_ref().is_some_and(|p| p.is_file()),
                "Trending[0] must resolve to a plain local Cache\\image cover file"
            );

            // Verify Christmas&New Year lead video (`321`, `00:04`) is a real plain playable MP4
            // and decodes distinct moving frames at two different timestamps!
            let xmas = catalog.entries_for(MediaTreeChild::ChristmasNewYear);
            assert_eq!(xmas[0].kind, MediaAssetKind::Video);
            assert_eq!(xmas[0].format_duration_badge(), "00:04");
            let xmas_mp4 = xmas[0]
                .media_path
                .as_deref()
                .expect("Christmas&New Year[0] must point to a real plain MP4 file");
            assert_eq!(
                classify_plain_standard_media_file(xmas_mp4),
                Some(MediaAssetKind::Video)
            );
            let f_early = media::decode_video_frame_at(xmas_mp4, 0.2, Some((160, 90)))
                .expect("Live Library MP4 must decode frame at 0.2s");
            let f_mid = media::decode_video_frame_at(xmas_mp4, 2.0, Some((160, 90)))
                .expect("Live Library MP4 must decode frame at 2.0s");
            assert!(f_early.width > 0 && f_early.height > 0);
            assert_ne!(
                f_early.rgba, f_mid.rgba,
                "Live Library MP4 must advance moving video frames across playback timestamps"
            );

            // Verify live WebP/JPEG cover decodes cleanly via WIC/FFmpeg into non-empty RGBA.
            let decoded_cover = decode_library_thumbnail_rgba(
                xmas[0].cover_path.as_deref(),
                xmas[0].media_path.as_deref(),
                xmas[0].kind,
                LIBRARY_THUMB_MAX_EDGE,
            );
            let (cw, ch, crgba) = decoded_cover.expect("Live CapCut cover must decode to RGBA");
            assert!(cw > 0 && ch > 0 && crgba.len() == cw * ch * 4);

            // Strict Option-1 invariant: EVERY Video entry across all 9 categories MUST back onto
            // a real plain unencrypted MP4 file (zero cover-only static fake videos, zero bdve/crpt).
            let mut total_playable_videos = 0usize;
            for &(cat, _) in CAPCUT_LIBRARY_CATEGORIES {
                let items = catalog.entries_for(cat);
                for e in items {
                    assert!(
                        e.has_local_visual(),
                        "Every live entry in {cat:?} must have a real plain local visual"
                    );
                    if e.kind == MediaAssetKind::Video {
                        let mp4 = e.media_path.as_deref().unwrap_or_else(|| {
                            panic!(
                                "Library Video '{}' ({}) in {cat:?} must have a real plain MP4 path",
                                e.title, e.effect_id
                            )
                        });
                        assert_eq!(
                            classify_plain_standard_media_file(mp4),
                            Some(MediaAssetKind::Video),
                            "Library Video '{}' must be a plain unencrypted MP4",
                            e.title
                        );
                        total_playable_videos += 1;
                    }
                }
            }
            assert!(
                total_playable_videos >= 140,
                "Expected >=140 real playable MP4 videos across all 9 categories, got {total_playable_videos}"
            );
        } else {
            assert_eq!(trending[0].title, "Adorable asian baby boy");
        }
    }
}
