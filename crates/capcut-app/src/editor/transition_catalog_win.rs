//! Zero-dependency runtime CapCut Desktop `10.2.0.4372` `Transitions` catalog
//! (panel `A0D411A71B810FC490D5BC159A9E244E`, `effect_type = 19`)
//! and background Windows WIC WebP/aWebP rounded thumbnail loader.
//!
//! Reads the user's local CapCut Desktop cache strictly read-only at runtime (never ships or
//! modifies proprietary CapCut files):
//! - Queries `%LOCALAPPDATA%\CapCut\User Data\Cache\ressdk_db\*\rp.db` via dynamic `winsqlite3.dll`.
//! - Resolves local `Cache\image\<md5(uri_tail)>` (`static_img` / animated `small` `.awebp` frame 0).
//! - Center-crops (`PreserveAspectCrop`) to crisp `176×176` 2× Retina RGBA with anti-aliased
//!   rounded corners matching `OnlineEffectItemView.qml` (`OpacityMask { radius: 8 }`).

#![allow(dead_code)]

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};

use capcut_core::editor::{TransitionTreeChild, TransitionTreeGroup};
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
use super::effect_catalog_win::decode_effect_card_thumb_rounded;
use super::font_preview_wic::DecodedFontPreview;
use super::sticker_catalog_win::uri_tail_md5_hex;

/// One real CapCut Desktop `10.2.0.4372` `Transitions` (`effect_type = 19`) catalog entry.
#[derive(Clone, Debug)]
pub struct CapCutTransitionEntry {
    pub effect_id: String,
    pub title: String,
    pub pro: bool,
    pub commercial_free: bool,
    pub category_ids: Vec<String>,
    pub category_keywords: String,
    pub thumb_path: PathBuf,
    pub default_duration_secs: f64,
}

/// Deduplicated, category-indexed catalog of locally cached CapCut `10.2.0.4372` Transitions.
#[derive(Default, Debug)]
pub struct CapCutTransitionsCatalog {
    pub all: Vec<CapCutTransitionEntry>,
    pub by_category: HashMap<String, Vec<usize>>,
    pub by_id: HashMap<String, usize>,
}

impl CapCutTransitionsCatalog {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    #[must_use]
    pub fn find_by_id(&self, effect_id: &str) -> Option<&CapCutTransitionEntry> {
        self.by_id.get(effect_id).and_then(|&idx| self.all.get(idx))
    }

    #[must_use]
    pub fn items_for_category(
        &self,
        child: TransitionTreeChild,
        commercial_only: bool,
    ) -> Vec<&CapCutTransitionEntry> {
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
    pub fn search(&self, query: &str, commercial_only: bool) -> Vec<&CapCutTransitionEntry> {
        let q = query.trim().to_ascii_lowercase();
        self.all
            .iter()
            .filter(|e| !commercial_only || e.commercial_free)
            .filter(|e| {
                q.is_empty()
                    || e.title.to_ascii_lowercase().contains(&q)
                    || e.category_keywords.contains(&q)
                    || e.effect_id == q
            })
            .collect()
    }
}

static TRANSITIONS_CATALOG: AsyncCatalog<CapCutTransitionsCatalog> = AsyncCatalog::new();

/// Non-blocking UI accessor for CapCut `10.2.0.4372` `Transitions` catalog (`0.0ms` on UI thread).
pub(super) fn try_capcut_transitions_catalog(
    ctx: &egui::Context,
) -> Option<&'static CapCutTransitionsCatalog> {
    TRANSITIONS_CATALOG.try_get(ctx, "alur-transitions-cat", load_capcut_transitions_catalog)
}

/// Proactively warms the `Transitions` catalog on the calling background worker thread.
pub(super) fn prewarm_capcut_transitions_catalog_on_bg(ctx: &egui::Context) {
    TRANSITIONS_CATALOG.ensure_loaded_on_bg_thread(ctx, load_capcut_transitions_catalog);
}

/// Returns the cached CapCut Desktop `10.2.0.4372` `Transitions` catalog (empty on hosts without
/// local CapCut Desktop cache so callers gracefully fall back to built-in `TRANSITION_CATALOG`).
pub fn capcut_transitions_catalog() -> &'static CapCutTransitionsCatalog {
    TRANSITIONS_CATALOG.get_blocking(load_capcut_transitions_catalog)
}

/// Finds a live CapCut `10.2.0.4372` transition entry by `effect_id`.
#[must_use]
pub fn find_capcut_transition_by_id(effect_id: &str) -> Option<&'static CapCutTransitionEntry> {
    capcut_transitions_catalog().find_by_id(effect_id)
}

/// Background-threaded LRU GPU texture cache for live CapCut `10.2.0.4372` `Transitions` thumbnails.
pub struct TransitionTextureCache {
    thumbs: HashMap<String, TextureHandle>,
    lru: VecDeque<String>,
    in_flight: HashSet<String>,
    failed: HashSet<String>,
    req_tx: Option<mpsc::Sender<(String, PathBuf, egui::Context)>>,
    res_rx: Option<mpsc::Receiver<(String, Option<DecodedFontPreview>)>>,
}

const TRANSITION_THUMB_LRU_MAX: usize = 240;

impl Default for TransitionTextureCache {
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

impl TransitionTextureCache {
    fn ensure_worker(&mut self) {
        if self.req_tx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel::<(String, PathBuf, egui::Context)>();
        let (rtx, rrx) = mpsc::channel::<(String, Option<DecodedFontPreview>)>();
        std::thread::Builder::new()
            .name("alur-transition-thumb-wic".to_owned())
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
                    let color =
                        ColorImage::from_rgba_unmultiplied([img.width, img.height], &img.rgba);
                    let tex = ctx.load_texture(
                        format!("capcut_transition_thumb_{key}"),
                        color,
                        TextureOptions::LINEAR,
                    );
                    self.thumbs.insert(key.clone(), tex);
                    self.lru.retain(|k| k != &key);
                    self.lru.push_back(key);
                    while self.lru.len() > TRANSITION_THUMB_LRU_MAX {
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

/// Global thread-safe helper to poll/fetch CapCut `Transitions` thumbnail textures in `egui::Context`.
pub fn with_transition_texture_cache<R>(
    ctx: &egui::Context,
    f: impl FnOnce(&mut TransitionTextureCache) -> R,
) -> R {
    let id = egui::Id::NULL.with("ed_capcut_transition_tex_cache_v1");
    let cell = ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with::<Arc<Mutex<TransitionTextureCache>>>(id, || {
            Arc::new(Mutex::new(TransitionTextureCache::default()))
        })
        .clone()
    });
    let mut guard = cell.lock().unwrap_or_else(|e| e.into_inner());
    guard.poll_uploads(ctx);
    f(&mut guard)
}

// ============================================================================
// Pure-Rust CapCut `10.2.0.4372` Transitions JSON parser & `rp.db` loader
// ============================================================================

fn known_transition_category_map() -> HashMap<&'static str, &'static str> {
    let mut map = HashMap::new();
    for &child in TransitionTreeGroup::Transitions.children() {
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

fn resolve_cached_transition_cover(
    image_cache_dir: &Path,
    static_url: Option<&str>,
    small_url: Option<&str>,
) -> Option<PathBuf> {
    // CapCut transitions cache `static_img` and/or animated `small` `.awebp` in
    // `Cache\image\<md5(uri_tail)>`; check both via `uri_tail` MD5 and full-URL MD5.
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

/// Parses CapCut `10.2.0.4372` `Transitions` (`effect_type == 19`) `effect_item_list` entries
/// from a `rp.db` JSON payload.
pub fn parse_capcut_transition_items_from_json(
    json: &str,
    default_category_id: Option<&str>,
    image_cache_dir: Option<&Path>,
) -> Vec<CapCutTransitionEntry> {
    let cat_map = known_transition_category_map();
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

            if extract_json_u64_field(obj, "effect_type") != Some(19) {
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
                format!("Transition {effect_id}")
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
                let Some(p) = resolve_cached_transition_cover(
                    dir,
                    static_url.as_deref(),
                    small_url.as_deref(),
                ) else {
                    continue;
                };
                p
            } else {
                PathBuf::from(static_url.or(small_url).unwrap_or_default())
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
                if let Some(&lbl) = cat_map.get(cid.as_str()) {
                    kw_parts.push(lbl.to_ascii_lowercase());
                }
            }

            out.push(CapCutTransitionEntry {
                effect_id,
                title,
                pro,
                commercial_free,
                category_ids,
                category_keywords: kw_parts.join(" "),
                thumb_path,
                default_duration_secs: 0.5,
            });
        }
        search_pos = i.min(json.len());
    }
    out
}

fn push_transition_entries(
    catalog: &mut CapCutTransitionsCatalog,
    entries: Vec<CapCutTransitionEntry>,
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
            if let Some(existing) = catalog.all.get_mut(existing_idx) {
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

#[cfg(windows)]
fn serialize_transitions_tsv(cat: &CapCutTransitionsCatalog) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(cat.all.len() * 110);
    for e in &cat.all {
        let fname = e
            .thumb_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        let _ = writeln!(
            out,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.3}",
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
fn parse_transitions_tsv(raw: &str, img_dir: &Path) -> CapCutTransitionsCatalog {
    let mut catalog = CapCutTransitionsCatalog::default();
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
        catalog.all.push(CapCutTransitionEntry {
            effect_id: id.to_owned(),
            title: title.to_owned(),
            pro: pro_s == "1",
            commercial_free: com_s == "1",
            category_ids,
            category_keywords: kws.to_owned(),
            thumb_path: img_dir.join(fname),
            default_duration_secs: dur_s.parse::<f64>().unwrap_or(0.5),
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
fn load_capcut_transitions_catalog() -> CapCutTransitionsCatalog {
    let Some(cache_root) = capcut_user_cache_root() else {
        return CapCutTransitionsCatalog::default();
    };
    let img_dir = cache_root.join("image");
    if !img_dir.is_dir() {
        return CapCutTransitionsCatalog::default();
    }
    let dbs = list_capcut_ressdk_dbs(&cache_root);
    if dbs.is_empty() {
        return CapCutTransitionsCatalog::default();
    }

    let fp = capcut_ressdk_fingerprint(&cache_root, &dbs);
    if let Some(cached_tsv) = read_catalog_cache_tsv("transitions", &fp) {
        let parsed = parse_transitions_tsv(&cached_tsv, &img_dir);
        if !parsed.is_empty() {
            return parsed;
        }
    }

    let known_cats = known_transition_category_map();
    let mut catalog = CapCutTransitionsCatalog::default();

    // 1. Primary Transitions panel (`A0D411A71B810FC490D5BC159A9E244E`, Trending `25835`, `effect_type = 19`).
    for db_path in &dbs {
        let tr_panels = query_capcut_http_cache_fast(
            db_path,
            |url| url.contains("A0D411A71B810FC490D5BC159A9E244E"),
            false,
            |text| text.contains("\"effect_item_list\""),
        );
        for body in tr_panels {
            let entries =
                parse_capcut_transition_items_from_json(&body, Some("25835"), Some(&img_dir));
            push_transition_entries(&mut catalog, entries, Some("25835"), &known_cats);
        }
    }

    // 2. Per-category `get_resources_by_category_id` caches for Transitions (`effect_type = 19`).
    for db_path in &dbs {
        let cat_jsons = query_capcut_http_cache_fast(
            db_path,
            |url| url.contains("get_resources_by_category_id"),
            false,
            |text| {
                text.contains("\"effect_item_list\"")
                    && (text.contains("\"effect_type\":19") || text.contains("\"effect_type\": 19"))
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
            let entries = parse_capcut_transition_items_from_json(
                &body,
                top_cid.as_deref(),
                Some(&img_dir),
            );
            push_transition_entries(&mut catalog, entries, top_cid.as_deref(), &known_cats);
        }
    }

    if !catalog.is_empty() {
        write_catalog_cache_tsv("transitions", &fp, &serialize_transitions_tsv(&catalog));
    }
    catalog
}

#[cfg(not(windows))]
fn load_capcut_transitions_catalog() -> CapCutTransitionsCatalog {
    CapCutTransitionsCatalog::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transition_json_parser_parses_effect_type_19_entries_cleanly() {
        let sample = r#"{"data":{"category_id":25835,"effect_item_list":[{"common_attr":{"id":"7384007623328141841","effect_id":"7384007623328141841","effect_type":19,"title":"Zoom Snap","is_business":true,"category_ids":[25835,25837],"business_info":{"json_str":"{\"is_vip\":true,\"subscribe_package\":\"Pro\"}"},"cover_url":{"small":"https://example.com/zs.awebp?x=1","static_img":"https://example.com/zs.webp?x=1"}}},{"common_attr":{"id":"999","effect_id":"999","effect_type":7,"title":"Not A Transition","is_business":false,"category_ids":[25835],"cover_url":{"small":"https://example.com/vfx.awebp"}}}]}}"#;

        let parsed = parse_capcut_transition_items_from_json(sample, Some("25835"), None);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].effect_id, "7384007623328141841");
        assert_eq!(parsed[0].title, "Zoom Snap");
        assert!(parsed[0].pro);
        assert!(parsed[0].commercial_free);
        assert!(parsed[0].category_keywords.contains("camera"));
    }

    #[test]
    fn capcut_10_2_live_transitions_catalog_and_wic_webp_decode_work_when_installed() {
        let cat = capcut_transitions_catalog();
        if cat.is_empty() {
            return;
        }
        let trending = cat.items_for_category(TransitionTreeChild::Trending, false);
        assert!(
            !trending.is_empty(),
            "Transitions > Trending (25835) must load cached CapCut 10.2 transitions"
        );
        let first = trending[0];
        assert!(first.thumb_path.is_file());
        let decoded = decode_effect_card_thumb_rounded(&first.thumb_path, 176)
            .expect("WIC must decode real CapCut transition WebP/aWebP");
        assert_eq!((decoded.width, decoded.height), (176, 176));
        assert_eq!(decoded.rgba[3], 0);
        assert_eq!(decoded.rgba[(88 * 176 + 88) * 4 + 3], 255);
    }
}
