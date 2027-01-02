//! Zero-dependency runtime CapCut Desktop `10.2.0.4372` `Effects` catalog
//! (`Video effects` panel `75BBAA0533E29226C4F3DEEB49B320D9` `effect_type = 7`,
//! `Body effects` panel `95B371032432AB21FC6B5E1E59B181EA` `effect_type = 8`)
//! and background Windows WIC WebP/aWebP rounded thumbnail loader.
//!
//! Reads the user's local CapCut Desktop cache strictly read-only at runtime (never ships or
//! modifies proprietary CapCut files):
//! - Queries `%LOCALAPPDATA%\CapCut\User Data\Cache\ressdk_db\*\rp.db` via dynamic `winsqlite3.dll`.
//! - Resolves local `Cache\image\<md5(uri_tail)>` (`static_img` / animated `small` `.awebp` frame 0).
//! - Center-crops (`PreserveAspectCrop`) to crisp `180×180` 2× Retina RGBA with anti-aliased
//!   rounded corners matching `OnlineEffectItemView.qml` (`OpacityMask { radius: 8 }`).

#![allow(dead_code)]

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};

use capcut_core::editor::{EffectsTreeChild, EffectsTreeGroup};
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use timeline::EffectsCatalogKind;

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
    DecodedFontPreview, decode_image_rgba_native, resample_rgba_area_premul,
};
use super::sticker_catalog_win::uri_tail_md5_hex;

/// One real CapCut Desktop `10.2.0.4372` `Video effects` (`effect_type = 7`) or
/// `Body effects` (`effect_type = 8`) catalog entry.
#[derive(Clone, Debug)]
pub struct CapCutEffectEntry {
    pub effect_id: String,
    pub title: String,
    pub kind: EffectsCatalogKind,
    pub pro: bool,
    pub commercial_free: bool,
    pub category_ids: Vec<String>,
    pub category_keywords: String,
    pub thumb_path: PathBuf,
    pub default_duration_secs: f64,
}

/// Deduplicated, category-indexed catalog of locally cached CapCut `10.2.0.4372` Video & Body effects.
#[derive(Default, Debug)]
pub struct CapCutEffectsCatalog {
    pub all: Vec<CapCutEffectEntry>,
    pub by_category: HashMap<String, Vec<usize>>,
    pub by_id: HashMap<String, usize>,
}

impl CapCutEffectsCatalog {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    #[must_use]
    pub fn find_by_id(&self, effect_id: &str) -> Option<&CapCutEffectEntry> {
        self.by_id.get(effect_id).and_then(|&idx| self.all.get(idx))
    }

    #[must_use]
    pub fn items_for_category(
        &self,
        child: EffectsTreeChild,
        commercial_only: bool,
    ) -> Vec<&CapCutEffectEntry> {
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
    pub fn search(
        &self,
        kind: EffectsCatalogKind,
        query: &str,
        commercial_only: bool,
    ) -> Vec<&CapCutEffectEntry> {
        let q = query.trim().to_ascii_lowercase();
        self.all
            .iter()
            .filter(|e| e.kind == kind && (!commercial_only || e.commercial_free))
            .filter(|e| {
                q.is_empty()
                    || e.title.to_ascii_lowercase().contains(&q)
                    || e.category_keywords.contains(&q)
                    || e.effect_id == q
            })
            .collect()
    }
}

static EFFECTS_CATALOG: AsyncCatalog<CapCutEffectsCatalog> = AsyncCatalog::new();

/// Non-blocking UI accessor for CapCut `10.2.0.4372` `Effects` catalog (`0.0ms` on UI thread).
pub(super) fn try_capcut_effects_catalog(
    ctx: &egui::Context,
) -> Option<&'static CapCutEffectsCatalog> {
    EFFECTS_CATALOG.try_get(ctx, "alur-effects-cat", load_capcut_effects_catalog)
}

/// Proactively warms the `Effects` catalog on the calling background worker thread.
pub(super) fn prewarm_capcut_effects_catalog_on_bg(ctx: &egui::Context) {
    EFFECTS_CATALOG.ensure_loaded_on_bg_thread(ctx, load_capcut_effects_catalog);
}

/// Returns the cached CapCut Desktop `10.2.0.4372` `Effects` catalog (empty on hosts without
/// local CapCut Desktop cache so callers gracefully fall back to built-in `VIDEO_EFFECT_CATALOG` /
/// `BODY_EFFECT_CATALOG`).
pub fn capcut_effects_catalog() -> &'static CapCutEffectsCatalog {
    EFFECTS_CATALOG.get_blocking(load_capcut_effects_catalog)
}

/// Finds a live CapCut `10.2.0.4372` effect entry by `effect_id`.
#[must_use]
pub fn find_capcut_effect_by_id(effect_id: &str) -> Option<&'static CapCutEffectEntry> {
    capcut_effects_catalog().find_by_id(effect_id)
}

/// Decodes a CapCut effect WebP/aWebP (`static_img` or frame 0 of animated `small`),
/// center-crops (`PreserveAspectCrop`) to square `target_px × target_px`, and applies smooth
/// anti-aliased rounded corners matching `OnlineEffectItemView.qml` (`radius: 8` on `86..108px`).
#[must_use]
pub fn decode_effect_card_thumb_rounded(path: &Path, target_px: usize) -> Option<DecodedFontPreview> {
    let raw = decode_image_rgba_native(path)?;
    if raw.width == 0 || raw.height == 0 {
        return None;
    }
    let side = raw.width.min(raw.height);
    let x0 = (raw.width - side) / 2;
    let y0 = (raw.height - side) / 2;
    let mut cropped = vec![0u8; side * side * 4];
    for y in 0..side {
        let src_start = ((y0 + y) * raw.width + x0) * 4;
        let dst_start = y * side * 4;
        cropped[dst_start..dst_start + side * 4]
            .copy_from_slice(&raw.rgba[src_start..src_start + side * 4]);
    }
    let sz = target_px.clamp(48, 256);
    let mut res = if side == sz {
        DecodedFontPreview {
            width: side,
            height: side,
            rgba: cropped,
        }
    } else {
        resample_rgba_area_premul(side, side, &cropped, sz, sz)
    };
    apply_rounded_corner_alpha_mask(&mut res.rgba, res.width, res.height, (res.width as f32) * 0.075);
    Some(res)
}

fn apply_rounded_corner_alpha_mask(rgba: &mut [u8], w: usize, h: usize, radius: f32) {
    if w == 0 || h == 0 || radius <= 0.5 || rgba.len() < w * h * 4 {
        return;
    }
    let r = radius.min((w.min(h) as f32) * 0.5);
    let wf = w as f32;
    let hf = h as f32;
    for y in 0..h {
        let py = y as f32 + 0.5;
        let dy = if py < r {
            r - py
        } else if py > hf - r {
            py - (hf - r)
        } else {
            continue;
        };
        for x in 0..w {
            let px = x as f32 + 0.5;
            let dx = if px < r {
                r - px
            } else if px > wf - r {
                px - (wf - r)
            } else {
                continue;
            };
            let dist = dx.hypot(dy) - r;
            if dist >= 0.5 {
                rgba[(y * w + x) * 4 + 3] = 0;
            } else if dist > -0.5 {
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                let p = (y * w + x) * 4 + 3;
                rgba[p] = ((f32::from(rgba[p])) * cov).round() as u8;
            }
        }
    }
}

/// Background-threaded LRU GPU texture cache for live CapCut `10.2.0.4372` `Effects` thumbnails.
pub struct EffectTextureCache {
    thumbs: HashMap<String, TextureHandle>,
    lru: VecDeque<String>,
    in_flight: HashSet<String>,
    failed: HashSet<String>,
    req_tx: Option<mpsc::Sender<(String, PathBuf, egui::Context)>>,
    res_rx: Option<mpsc::Receiver<(String, Option<DecodedFontPreview>)>>,
}

const EFFECT_THUMB_LRU_MAX: usize = 240;

impl Default for EffectTextureCache {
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

impl EffectTextureCache {
    fn ensure_worker(&mut self) {
        if self.req_tx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel::<(String, PathBuf, egui::Context)>();
        let (rtx, rrx) = mpsc::channel::<(String, Option<DecodedFontPreview>)>();
        std::thread::Builder::new()
            .name("alur-effect-thumb-wic".to_owned())
            .spawn(move || {
                while let Ok((key, path, ctx)) = rx.recv() {
                    let decoded = decode_effect_card_thumb_rounded(&path, 176);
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
            while uploaded < 20 {
                let Ok((key, decoded)) = rx.try_recv() else {
                    break;
                };
                self.in_flight.remove(&key);
                if let Some(img) = decoded {
                    let color = ColorImage::from_rgba_unmultiplied([img.width, img.height], &img.rgba);
                    let tex = ctx.load_texture(
                        format!("capcut_effect_thumb_{key}"),
                        color,
                        TextureOptions::LINEAR,
                    );
                    self.thumbs.insert(key.clone(), tex);
                    self.lru.retain(|k| k != &key);
                    self.lru.push_back(key);
                    while self.lru.len() > EFFECT_THUMB_LRU_MAX {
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
    ) -> Option<TextureHandle> {
        if let Some(tex) = self.thumbs.get(effect_id) {
            return Some(tex.clone());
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

/// Global thread-safe helper to poll/fetch CapCut `Effects` thumbnail textures in `egui::Context`.
pub fn with_effect_texture_cache<R>(
    ctx: &egui::Context,
    f: impl FnOnce(&mut EffectTextureCache) -> R,
) -> R {
    let id = egui::Id::NULL.with("ed_capcut_effect_tex_cache_v1");
    let cell = ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with::<Arc<Mutex<EffectTextureCache>>>(id, || {
            Arc::new(Mutex::new(EffectTextureCache::default()))
        })
        .clone()
    });
    let mut guard = cell.lock().unwrap_or_else(|e| e.into_inner());
    guard.poll_uploads(ctx);
    f(&mut guard)
}

// ============================================================================
// Pure-Rust CapCut `10.2.0.4372` Effects JSON parser & `rp.db` loader
// ============================================================================

fn known_effect_category_map() -> HashMap<&'static str, (&'static str, EffectsCatalogKind)> {
    let mut map = HashMap::new();
    for &child in EffectsTreeGroup::VideoEffects.children() {
        if let Some(cid) = child.capcut_category_id() {
            map.insert(cid, (child.label(), EffectsCatalogKind::Video));
        }
    }
    for &child in EffectsTreeGroup::BodyEffects.children() {
        if let Some(cid) = child.capcut_category_id() {
            map.insert(cid, (child.label(), EffectsCatalogKind::Body));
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

fn resolve_cached_effect_cover(
    image_cache_dir: &Path,
    static_url: Option<&str>,
    small_url: Option<&str>,
) -> Option<PathBuf> {
    // Video/Body effects primarily cache `small` (animated `.awebp`) in `Cache\image\<md5(uri_tail)>`,
    // and occasionally `static_img`; check both via `uri_tail` MD5 and full-URL MD5.
    for url in [static_url, small_url].into_iter().flatten() {
        if url.is_empty() {
            continue;
        }
        if let Some(tail_h) = uri_tail_md5_hex(url)
            && let Some(p) = resolve_capcut_image_cached(image_cache_dir, &tail_h)
        {
            return Some(p);
        }
        let full_h = md5_hex(url.as_bytes());
        if let Some(p) = resolve_capcut_image_cached(image_cache_dir, &full_h) {
            return Some(p);
        }
    }
    None
}

/// Parses CapCut `10.2.0.4372` `Video effects` (`effect_type == 7`) or `Body effects`
/// (`effect_type == 8`) `effect_item_list` entries from a `rp.db` JSON payload.
pub fn parse_capcut_effect_items_from_json(
    json: &str,
    target_effect_type: u64,
    kind: EffectsCatalogKind,
    default_category_id: Option<&str>,
    image_cache_dir: Option<&Path>,
) -> Vec<CapCutEffectEntry> {
    let cat_map = known_effect_category_map();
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
            if i >= bytes.len() || bytes[i] == b']' || bytes[i] != b'{' {
                break;
            }
            let obj_start = i;
            let Some(obj_end) = find_matching_brace(bytes, obj_start) else {
                break;
            };
            let obj = &json[obj_start..=obj_end];
            i = obj_end + 1;

            if extract_json_u64_field(obj, "effect_type") != Some(target_effect_type) {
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
                format!("Effect {effect_id}")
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
                let Some(p) = resolve_cached_effect_cover(
                    dir,
                    static_url.as_deref(),
                    small_url.as_deref(),
                ) else {
                    continue;
                };
                p
            } else {
                PathBuf::from(small_url.or(static_url).unwrap_or_default())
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
                if let Some(&(lbl, _)) = cat_map.get(cid.as_str()) {
                    kw_parts.push(lbl.to_ascii_lowercase());
                }
            }

            out.push(CapCutEffectEntry {
                effect_id,
                title,
                kind,
                pro,
                commercial_free,
                category_ids,
                category_keywords: kw_parts.join(" "),
                thumb_path,
                default_duration_secs: 3.0,
            });
        }
        search_pos = i.min(json.len());
    }
    out
}

fn push_effect_entries(
    catalog: &mut CapCutEffectsCatalog,
    entries: Vec<CapCutEffectEntry>,
    explicit_cat_id: Option<&str>,
    known_cats: &HashMap<&'static str, (&'static str, EffectsCatalogKind)>,
) {
    for entry in entries {
        let mut target_cats: Vec<String> = entry
            .category_ids
            .iter()
            .filter(|cid| {
                known_cats
                    .get(cid.as_str())
                    .is_some_and(|&(_, k)| k == entry.kind)
            })
            .cloned()
            .collect();
        if let Some(cid) = explicit_cat_id
            && known_cats
                .get(cid)
                .is_some_and(|&(_, k)| k == entry.kind)
            && !target_cats.iter().any(|c| c == cid)
        {
            target_cats.insert(0, cid.to_owned());
        }
        if target_cats.is_empty() {
            continue;
        }

        let idx = if let Some(&existing_idx) = catalog.by_id.get(&entry.effect_id) {
            if let Some(existing) = catalog.all.get_mut(existing_idx) {
                for cid in &target_cats {
                    if !existing.category_ids.iter().any(|c| c == cid) {
                        existing.category_ids.push(cid.clone());
                        if let Some(&(lbl, _)) = known_cats.get(cid.as_str()) {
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

#[cfg(windows)]
fn serialize_effects_tsv(cat: &CapCutEffectsCatalog) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(cat.all.len() * 120);
    for e in &cat.all {
        let k = match e.kind {
            EffectsCatalogKind::Video => 'V',
            EffectsCatalogKind::Body => 'B',
        };
        let fname = e
            .thumb_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        let _ = writeln!(
            out,
            "{k}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.3}",
            sanitize_tsv_field(&e.effect_id),
            sanitize_tsv_field(&e.title),
            u8::from(e.pro),
            u8::from(e.commercial_free),
            e.category_ids.join(","),
            sanitize_tsv_field(&e.category_keywords),
            sanitize_tsv_field(fname),
            e.default_duration_secs
        );
    }
    append_by_category_tsv(&mut out, &cat.by_category);
    out
}

#[cfg(windows)]
fn parse_effects_tsv(raw: &str, img_dir: &Path) -> CapCutEffectsCatalog {
    let mut catalog = CapCutEffectsCatalog::default();
    let mut saw_cat_section = false;
    for line in raw.lines() {
        if parse_by_category_tsv_line(line, catalog.all.len(), &mut catalog.by_category) {
            saw_cat_section = true;
            continue;
        }
        let mut cols = line.split('\t');
        let (
            Some(k_s),
            Some(id),
            Some(title),
            Some(pro_s),
            Some(com_s),
            Some(cats_s),
            Some(kws),
            Some(fname),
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
        let kind = if k_s == "B" {
            EffectsCatalogKind::Body
        } else {
            EffectsCatalogKind::Video
        };
        let category_ids: Vec<String> = cats_s
            .split(',')
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .collect();
        let idx = catalog.all.len();
        catalog.by_id.insert(id.to_owned(), idx);
        catalog.all.push(CapCutEffectEntry {
            effect_id: id.to_owned(),
            title: title.to_owned(),
            kind,
            pro: pro_s == "1",
            commercial_free: com_s == "1",
            category_ids,
            category_keywords: kws.to_owned(),
            thumb_path: img_dir.join(fname),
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
fn load_capcut_effects_catalog() -> CapCutEffectsCatalog {
    let Some(cache_root) = capcut_user_cache_root() else {
        return CapCutEffectsCatalog::default();
    };
    let img_dir = cache_root.join("image");
    if !img_dir.is_dir() {
        return CapCutEffectsCatalog::default();
    }
    let dbs = list_capcut_ressdk_dbs(&cache_root);
    if dbs.is_empty() {
        return CapCutEffectsCatalog::default();
    }

    let fp = capcut_ressdk_fingerprint(&cache_root, &dbs);
    if let Some(cached_tsv) = read_catalog_cache_tsv("effects", &fp) {
        let parsed = parse_effects_tsv(&cached_tsv, &img_dir);
        if !parsed.is_empty() {
            return parsed;
        }
    }

    let known_cats = known_effect_category_map();
    let mut catalog = CapCutEffectsCatalog::default();

    // 1. Primary Video effects panel (`75BBAA0533E29226C4F3DEEB49B320D9`, Trending `27296`, `effect_type = 7`).
    for db_path in &dbs {
        let vfx_panels = query_capcut_http_cache_fast(
            db_path,
            |url| url.contains("75BBAA0533E29226C4F3DEEB49B320D9"),
            false,
            |text| text.contains("\"effect_item_list\""),
        );
        for body in vfx_panels {
            let entries = parse_capcut_effect_items_from_json(
                &body,
                7,
                EffectsCatalogKind::Video,
                Some("27296"),
                Some(&img_dir),
            );
            push_effect_entries(&mut catalog, entries, Some("27296"), &known_cats);
        }
    }

    // 2. Primary Body effects panel (`95B371032432AB21FC6B5E1E59B181EA`, Trending `27343`, `effect_type = 8`).
    for db_path in &dbs {
        let bfx_panels = query_capcut_http_cache_fast(
            db_path,
            |url| url.contains("95B371032432AB21FC6B5E1E59B181EA"),
            false,
            |text| text.contains("\"effect_item_list\""),
        );
        for body in bfx_panels {
            let entries = parse_capcut_effect_items_from_json(
                &body,
                8,
                EffectsCatalogKind::Body,
                Some("27343"),
                Some(&img_dir),
            );
            push_effect_entries(&mut catalog, entries, Some("27343"), &known_cats);
        }
    }

    // 3. Per-category `get_resources_by_category_id` caches for Video effects (`et=7`) & Body effects (`et=8`).
    for db_path in &dbs {
        let cat_jsons = query_capcut_http_cache_fast(
            db_path,
            |url| url.contains("get_resources_by_category_id"),
            false,
            |text| {
                text.contains("\"effect_item_list\"")
                    && (text.contains("\"effect_type\":7")
                        || text.contains("\"effect_type\": 7")
                        || text.contains("\"effect_type\":8")
                        || text.contains("\"effect_type\": 8"))
            },
        );
        for body in cat_jsons {
            let head_end = body
                .char_indices()
                .map(|(i, _)| i)
                .take_while(|&i| i <= 512)
                .last()
                .unwrap_or(0);
            let top_cid = extract_json_u64_field(&body[..head_end], "category_id")
                .map(|n| n.to_string());
            if body.contains("\"effect_type\":7") || body.contains("\"effect_type\": 7") {
                let entries = parse_capcut_effect_items_from_json(
                    &body,
                    7,
                    EffectsCatalogKind::Video,
                    top_cid.as_deref(),
                    Some(&img_dir),
                );
                push_effect_entries(&mut catalog, entries, top_cid.as_deref(), &known_cats);
            }
            if body.contains("\"effect_type\":8") || body.contains("\"effect_type\": 8") {
                let entries = parse_capcut_effect_items_from_json(
                    &body,
                    8,
                    EffectsCatalogKind::Body,
                    top_cid.as_deref(),
                    Some(&img_dir),
                );
                push_effect_entries(&mut catalog, entries, top_cid.as_deref(), &known_cats);
            }
        }
    }

    if !catalog.is_empty() {
        write_catalog_cache_tsv("effects", &fp, &serialize_effects_tsv(&catalog));
    }
    catalog
}

#[cfg(not(windows))]
fn load_capcut_effects_catalog() -> CapCutEffectsCatalog {
    CapCutEffectsCatalog::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effect_json_parser_parses_video_and_body_effects_cleanly() {
        let sample = r#"{"data":{"category_id":27296,"effect_item_list":[{"common_attr":{"id":"7663619315467390216","effect_id":"7663619315467390216","effect_type":7,"title":"Finish Him","is_business":false,"category_ids":[27296,27304],"business_info":{"json_str":"{\"is_vip\":true,\"subscribe_package\":\"Pro\"}"},"cover_url":{"small":"https://example.com/a.awebp?x=1","static_img":""}}},{"common_attr":{"id":"7399481013707246853","effect_id":"7399481013707246853","effect_type":8,"title":"Fluid Faults","is_business":true,"category_ids":[27343],"business_info":{"json_str":"{\"is_vip\":true}"},"cover_url":{"small":"https://example.com/b.awebp?x=2"}}}]}}"#;

        let vfx = parse_capcut_effect_items_from_json(sample, 7, EffectsCatalogKind::Video, Some("27296"), None);
        assert_eq!(vfx.len(), 1);
        assert_eq!(vfx[0].effect_id, "7663619315467390216");
        assert_eq!(vfx[0].title, "Finish Him");
        assert_eq!(vfx[0].kind, EffectsCatalogKind::Video);
        assert!(vfx[0].pro);
        assert!(!vfx[0].commercial_free);
        assert!(vfx[0].category_keywords.contains("glitch"));

        let bfx = parse_capcut_effect_items_from_json(sample, 8, EffectsCatalogKind::Body, Some("27343"), None);
        assert_eq!(bfx.len(), 1);
        assert_eq!(bfx[0].effect_id, "7399481013707246853");
        assert_eq!(bfx[0].title, "Fluid Faults");
        assert_eq!(bfx[0].kind, EffectsCatalogKind::Body);
        assert!(bfx[0].commercial_free);
    }

    #[cfg(windows)]
    #[test]
    fn effects_tsv_roundtrip_preserves_exact_curated_category_order() {
        let img_dir = PathBuf::from("C:/tmp/img");
        let mut cat = CapCutEffectsCatalog::default();
        cat.all.push(CapCutEffectEntry {
            effect_id: "e1".into(),
            title: "First".into(),
            kind: EffectsCatalogKind::Video,
            pro: true,
            commercial_free: false,
            category_ids: vec!["27296".into(), "27304".into()],
            category_keywords: "trending nightclub".into(),
            thumb_path: img_dir.join("aaa"),
            default_duration_secs: 3.0,
        });
        cat.all.push(CapCutEffectEntry {
            effect_id: "e2".into(),
            title: "Second".into(),
            kind: EffectsCatalogKind::Body,
            pro: false,
            commercial_free: true,
            category_ids: vec!["27304".into()],
            category_keywords: "nightclub".into(),
            thumb_path: img_dir.join("bbb"),
            default_duration_secs: 4.5,
        });
        cat.by_id.insert("e1".into(), 0);
        cat.by_id.insert("e2".into(), 1);
        cat.by_category.insert("27296".into(), vec![0]);
        cat.by_category.insert("27304".into(), vec![1, 0]);

        let tsv = serialize_effects_tsv(&cat);
        let parsed = parse_effects_tsv(&tsv, &img_dir);
        assert_eq!(parsed.all.len(), 2);
        assert_eq!(parsed.by_category.get("27296").map(Vec::as_slice), Some(&[0][..]));
        assert_eq!(parsed.by_category.get("27304").map(Vec::as_slice), Some(&[1, 0][..]));
        assert_eq!(parsed.find_by_id("e2").map(|e| e.title.as_str()), Some("Second"));
    }

    #[test]
    fn capcut_10_2_live_effects_catalog_and_wic_awebp_decode_work_when_installed() {
        let cat = capcut_effects_catalog();
        if cat.is_empty() {
            return;
        }
        let vfx_trending = cat.items_for_category(EffectsTreeChild::VideoTrending, false);
        assert!(
            !vfx_trending.is_empty(),
            "Video effects > Trending (27296) must load cached CapCut 10.2 effects"
        );
        let first = vfx_trending[0];
        assert!(first.thumb_path.is_file());
        // Verifies Windows WIC decodes frame 0 of real CapCut animated `.awebp` + rounds corners cleanly!
        let decoded = decode_effect_card_thumb_rounded(&first.thumb_path, 176)
            .expect("WIC must decode real CapCut effect WebP/aWebP");
        assert_eq!((decoded.width, decoded.height), (176, 176));
        // Rounded top-left corner alpha is 0, center pixel is opaque.
        assert_eq!(decoded.rgba[3], 0);
        assert_eq!(decoded.rgba[(88 * 176 + 88) * 4 + 3], 255);
    }
}
