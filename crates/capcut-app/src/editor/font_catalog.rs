//! CapCut `10.0.0.4298` Full Font Catalog, Real `.ttf`/`.otf` Dynamic Registry & Windows
//! DirectWrite Multi-Face Discovery (`font_catalog.rs`).
//!
//! Unifies:
//! 1. `"System"` UI sans-serif default
//! 2. User custom fonts (`%LOCALAPPDATA%\AlurStudio\User Data\Fonts\Custom\*.{ttf,otf,ttc}`)
//! 3. All **4,523** official CapCut `10.0.0.4298` preset fonts in exact 29-category order
//!    (synced via zero-dep `font_sync_win.rs` with real local `.ttf`/`.otf` bytes & `fontImage`
//!    WIC previews, falling back cleanly to built-in specs on hosts without CapCut installed)
//! 4. All **250+** individual Windows DirectWrite system font faces (`Verdana`, `Verdana Bold`,
//!    `Verdana Bold Italic`, `Times New Roman Italic`, `Yu Gothic Light`, `Webdings`, etc.)
//! 5. Persistent `Recently used` & `Favorites` (`user_fonts.tsv`), live hover preview state,
//!    and LRU-bounded (`64`-face) real TrueType/OpenType loading into `egui::FontDefinitions`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, mpsc};

use eframe::egui;
use ::timeline::{
    CachedFontIndexRecord, FONT_DYNAMIC_LRU_MAX_FACES, UserFontPrefs,
    font_search_match_rank, matches_font_search_and_filter, parse_user_font_prefs_tsv,
    serialize_user_font_prefs_tsv, step_font_index,
};

use super::font_preview_wic::FontPreviewTextureCache;
use super::font_sync_win::{
    WindowsFontFaceSpec, alur_font_index_cache_path, alur_user_font_prefs_path,
    discover_custom_user_fonts, enumerate_windows_system_font_faces, is_valid_sfnt_or_ttc,
    load_or_sync_capcut_font_catalog, load_windows_font_face_bytes, read_capcut_recent_seed,
};

/// Visual preview family fallback for fonts before real `.ttf`/`.otf` or `fontImage` loads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FontPreviewStyle {
    Sans,
    BoldSans,
    Serif,
    ItalicSerif,
    Mono,
    DisplayHeavy,
}

/// A single entry in the CapCut `10.0.0.4298` `Text > Basic > Font` picker catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FontCatalogEntry {
    pub(super) name: String,
    pub(super) effect_id: String,
    pub(super) category: String,
    /// True for CapCut preset fonts (`Presets` catalog).
    pub(super) is_preset: bool,
    /// True for Pro-gated presets (displaying the purple Pro diamond badge).
    pub(super) is_pro: bool,
    /// True when cleared for commercial usage (`Commercial` filter pill).
    pub(super) commercial_free: bool,
    pub(super) preview_style: FontPreviewStyle,
    /// Verified local `.ttf` / `.otf` / `.ttc` path on disk (empty for Windows DWrite / cloud-only).
    pub(super) font_file_path: String,
    /// Verified local CapCut `Cache/fontImage/<md5(eid)>.img` preview path (PNG/WebP).
    pub(super) preview_image_path: String,
    /// Windows DirectWrite family name when representing an installed Windows font face.
    pub(super) dwrite_family: Option<String>,
    /// DirectWrite numeric weight (`100..=900`, `400` = Normal, `700` = Bold).
    pub(super) dwrite_weight: u32,
    /// DirectWrite style (`0` = Normal, `1` = Oblique, `2` = Italic).
    pub(super) dwrite_style: u32,
}

impl FontCatalogEntry {
    /// Returns `true` when this font already has real local glyph data on disk (either a local
    /// `.ttf`/`.otf` file, an installed Windows DirectWrite face, or `"System"`).
    #[must_use]
    pub(super) fn has_local_font_file(&self) -> bool {
        !self.is_preset || !self.font_file_path.is_empty()
    }
}

/// Persistent UI state for the CapCut `10.0.0.4298` `Font` picker popup (`Search for text`,
/// `All | Commercial`, collapsible `Recently used` & `Presets`, live hover preview, draggable
/// thin scrollbar, async WIC `fontImage` texture cache, favorites, and download tracking).
pub(super) struct FontPickerState {
    pub(super) open: bool,
    pub(super) search_query: String,
    pub(super) commercial_only: bool,
    pub(super) favorites_expanded: bool,
    pub(super) recently_used_expanded: bool,
    pub(super) presets_expanded: bool,
    pub(super) favorite_order: Vec<String>,
    pub(super) recently_used: Vec<String>,
    pub(super) favorites: HashSet<String>,
    pub(super) downloaded_presets: HashSet<String>,
    pub(super) catalog: Vec<FontCatalogEntry>,
    pub(super) scroll_y: f32,
    /// Live CapCut `itemHoverd()` / `itemLeaver()` preview font applied transiently to the
    /// selected Text/Caption on the Player canvas while hovering rows in the open popup.
    pub(super) hovered_preview_font: Option<String>,
    /// Keyboard highlight index inside visible rows when stepping with `Up`/`Down`.
    pub(super) keyboard_focus_name: Option<String>,
    /// True while dragging the vertical scrollbar thumb.
    pub(super) scrollbar_dragging: bool,
    /// Pointer Y grab offset relative to the scrollbar thumb top when dragging started.
    pub(super) scrollbar_drag_offset: f32,
    /// Async background WIC PNG/WebP texture cache for CapCut `fontImage` graphics.
    pub(super) preview_textures: FontPreviewTextureCache,
    /// True once user preferences (`user_fonts.tsv`) have been loaded.
    prefs_loaded: bool,
    /// Background sync channel when rebuilding `capcut_font_index_v1.tsv` on first run.
    async_catalog_rx: Option<mpsc::Receiver<Vec<FontCatalogEntry>>>,
}

impl Default for FontPickerState {
    fn default() -> Self {
        Self {
            open: false,
            search_query: String::new(),
            commercial_only: false,
            favorites_expanded: true,
            recently_used_expanded: true,
            presets_expanded: true,
            favorite_order: Vec::new(),
            recently_used: Vec::new(),
            favorites: HashSet::new(),
            downloaded_presets: HashSet::new(),
            catalog: Vec::new(),
            scroll_y: 0.0,
            hovered_preview_font: None,
            keyboard_focus_name: None,
            scrollbar_dragging: false,
            scrollbar_drag_offset: 0.0,
            preview_textures: FontPreviewTextureCache::default(),
            prefs_loaded: false,
            async_catalog_rx: None,
        }
    }
}

impl FontPickerState {
    /// Lazily populates `catalog` with `"System"`, custom user fonts, all synced CapCut
    /// `10.0.0.4298` preset fonts (4,500+ when installed; built-in fallback otherwise), and all
    /// individual Windows DirectWrite font faces, registering every real font path in the global
    /// dynamic TTF/OTF registry.
    pub(super) fn ensure_loaded(&mut self) {
        self.ensure_prefs_loaded();
        if !self.catalog.is_empty() {
            return;
        }
        // Fast path: if the compact TSV index is already warm on disk (or in tests), load
        // synchronously in `< 10ms`; otherwise return instant baseline + spawn non-blocking sync!
        let cache_warm = alur_font_index_cache_path().is_file();
        if cache_warm || cfg!(test) {
            self.catalog = build_default_font_catalog();
            register_catalog_font_sources(&self.catalog);
        } else {
            self.catalog = build_instant_fallback_font_catalog();
            register_catalog_font_sources(&self.catalog);
            self.spawn_async_catalog_sync();
        }
    }

    /// Spawns a one-shot background thread to sync CapCut's `rp.db` -> fast TSV index without
    /// stalling the UI thread on first launch.
    fn spawn_async_catalog_sync(&mut self) {
        if self.async_catalog_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.async_catalog_rx = Some(rx);
        std::thread::Builder::new()
            .name("alur-font-catalog-sync".to_owned())
            .spawn(move || {
                let full = build_default_font_catalog();
                let _ = tx.send(full);
            })
            .ok();
    }

    /// Polls any background catalog sync and WIC `fontImage` texture uploads.
    pub(super) fn poll_async(&mut self, ctx: &egui::Context) {
        self.preview_textures.poll_uploads(ctx);
        let mut finished: Option<Vec<FontCatalogEntry>> = None;
        if let Some(ref rx) = self.async_catalog_rx
            && let Ok(full) = rx.try_recv()
        {
            finished = Some(full);
        }
        if let Some(full) = finished {
            self.async_catalog_rx = None;
            if !full.is_empty() {
                register_catalog_font_sources(&full);
                self.catalog = full;
                ctx.request_repaint();
            }
        }
    }

    fn ensure_prefs_loaded(&mut self) {
        if self.prefs_loaded {
            return;
        }
        self.prefs_loaded = true;
        #[cfg(not(test))]
        {
            let path = alur_user_font_prefs_path();
            if let Ok(raw) = std::fs::read_to_string(&path) {
                let prefs = parse_user_font_prefs_tsv(&raw);
                self.recently_used = prefs.recently_used;
                self.favorite_order = prefs.favorites;
                self.favorites = self.favorite_order.iter().cloned().collect();
            } else {
                // First run: seed `Recently used` cleanly from CapCut's `userFontData` if present.
                let seed = read_capcut_recent_seed();
                if !seed.is_empty() {
                    self.recently_used = seed;
                }
            }
        }
        #[cfg(test)]
        {
            let _ = (
                alur_user_font_prefs_path,
                parse_user_font_prefs_tsv,
                read_capcut_recent_seed,
            );
        }
    }

    fn persist_prefs(&self) {
        #[cfg(not(test))]
        {
            let path = alur_user_font_prefs_path();
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let prefs = UserFontPrefs {
                recently_used: self.recently_used.clone(),
                favorites: self.favorite_order.clone(),
            };
            let _ = std::fs::write(path, serialize_user_font_prefs_tsv(&prefs));
        }
        #[cfg(test)]
        {
            let _ = (UserFontPrefs::default, serialize_user_font_prefs_tsv);
        }
    }

    /// Returns `true` when the font is locally ready to render (all Windows fonts, `"System"`,
    /// all locally cached CapCut `.ttf`/`.otf` fonts, or explicitly marked downloaded).
    #[must_use]
    pub(super) fn is_downloaded(&self, entry: &FontCatalogEntry) -> bool {
        entry.has_local_font_file() || self.downloaded_presets.contains(&entry.name)
    }

    #[cfg(test)]
    #[must_use]
    pub(super) fn is_favorite(&self, name: &str) -> bool {
        self.favorites.contains(name)
    }

    pub(super) fn toggle_favorite(&mut self, name: &str) {
        if self.favorites.remove(name) {
            self.favorite_order.retain(|n| n != name);
        } else {
            self.favorites.insert(name.to_owned());
            self.favorite_order.retain(|n| n != name);
            self.favorite_order.insert(0, name.to_owned());
        }
        self.persist_prefs();
    }

    /// Marks `name` downloaded (if a preset), promotes it to `Recently used`, clears transient
    /// hover preview, and persists `user_fonts.tsv`.
    pub(super) fn select_font(&mut self, name: &str) {
        self.ensure_loaded();
        self.hovered_preview_font = None;
        self.keyboard_focus_name = None;
        if self
            .catalog
            .iter()
            .any(|e| e.name == name && e.is_preset)
        {
            self.downloaded_presets.insert(name.to_owned());
        }
        if name != "System" {
            self.recently_used.retain(|n| !n.eq_ignore_ascii_case(name));
            self.recently_used.insert(0, name.to_owned());
            self.recently_used.truncate(12);
        }
        self.persist_prefs();
    }

    #[must_use]
    fn matches_filters(&self, entry: &FontCatalogEntry, q: &str) -> bool {
        matches_font_search_and_filter(
            &entry.name,
            &entry.category,
            entry.commercial_free,
            self.commercial_only,
            q,
        )
    }

    /// Returns indices into `self.catalog` for `Favorites` entries (newest-favorited first,
    /// matching CapCut `VEFontSpinComboBoxEx.qml` top `Favorites ▾` section) matching active search
    /// & `Commercial` filter.
    #[must_use]
    pub(super) fn filtered_favorite_indices(&self) -> Vec<usize> {
        let q = self.search_query.trim();
        self.favorite_order
            .iter()
            .filter(|name| self.favorites.contains(name.as_str()))
            .filter_map(|name| {
                self.catalog
                    .iter()
                    .position(|e| e.name == *name)
                    .or_else(|| self.catalog.iter().position(|e| e.name.eq_ignore_ascii_case(name)))
            })
            .filter(|&idx| self.matches_filters(&self.catalog[idx], q))
            .collect()
    }

    /// Returns indices into `self.catalog` for `Recently used` entries matching the active search &
    /// `Commercial` filter (zero `FontCatalogEntry` cloning per frame).
    #[must_use]
    pub(super) fn filtered_recent_indices(&self) -> Vec<usize> {
        let q = self.search_query.trim();
        self.recently_used
            .iter()
            .filter_map(|name| {
                self.catalog
                    .iter()
                    .position(|e| e.name == *name)
                    .or_else(|| self.catalog.iter().position(|e| e.name.eq_ignore_ascii_case(name)))
            })
            .filter(|&idx| self.matches_filters(&self.catalog[idx], q))
            .collect()
    }

    /// Returns filtered `Recently used` entries matching the active search & `Commercial` filter.
    #[cfg(test)]
    #[must_use]
    pub(super) fn filtered_recent(&self) -> Vec<&FontCatalogEntry> {
        self.filtered_recent_indices()
            .into_iter()
            .map(|i| &self.catalog[i])
            .collect()
    }

    /// Returns indices into `self.catalog` for `Presets` entries (`System` + custom + ALL 10,193+
    /// CapCut font `effect_id`s + 252 Windows faces), stably ranked by CapCut search relevance
    /// when a search query is active (zero `FontCatalogEntry` cloning per frame).
    #[must_use]
    pub(super) fn filtered_preset_indices(&self) -> Vec<usize> {
        let q = self.search_query.trim();
        if q.is_empty() {
            return self
                .catalog
                .iter()
                .enumerate()
                .filter_map(|(i, e)| (!self.commercial_only || e.commercial_free).then_some(i))
                .collect();
        }
        let mut ranked: Vec<(u8, usize)> = self
            .catalog
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                font_search_match_rank(&e.name, &e.category, e.commercial_free, self.commercial_only, q)
                    .map(|rank| (rank, i))
            })
            .collect();
        // Stable sort by relevance tier (`0` exact -> `1` prefix -> `2` substring -> `3` category -> `4` fuzzy).
        ranked.sort_by_key(|&(rank, _)| rank);
        ranked.into_iter().map(|(_, i)| i).collect()
    }

    /// Returns filtered `Presets` entries (`System` + custom + ALL 10,193+ CapCut fonts + Windows faces).
    #[cfg(test)]
    #[must_use]
    pub(super) fn filtered_presets(&self) -> Vec<&FontCatalogEntry> {
        self.filtered_preset_indices()
            .into_iter()
            .map(|i| &self.catalog[i])
            .collect()
    }

    /// Steps through available local/downloaded fonts when clicking the `▲`/`▼` stepper pill.
    pub(super) fn step_font(&mut self, current: &str, dir: i32) -> String {
        self.ensure_loaded();
        let cycle: Vec<&str> = self
            .catalog
            .iter()
            .filter(|e| self.is_downloaded(e))
            .map(|e| e.name.as_str())
            .collect();
        if cycle.is_empty() {
            return "System".to_owned();
        }
        let cur_idx = cycle
            .iter()
            .position(|&n| n.eq_ignore_ascii_case(current))
            .unwrap_or(0);
        // `dir > 0` = Up chevron -> previous font; `dir < 0` = Down chevron -> next font.
        let delta = if dir > 0 { -1 } else { 1 };
        let next_idx = step_font_index(cur_idx, cycle.len(), delta);
        cycle[next_idx].to_owned()
    }
}

/// Fallback preset list used ONLY when CapCut Desktop is not installed on the host.
const FALLBACK_CAPCUT_PRESET_SPECS: &[(&str, &str, bool, bool, FontPreviewStyle)] = &[
    // (name, category, is_pro, commercial_free, preview_style)
    ("Grainstorm", "New Year", true, false, FontPreviewStyle::ItalicSerif),
    ("Winter Night", "New Year", true, false, FontPreviewStyle::DisplayHeavy),
    ("Trapeze", "New Year", true, false, FontPreviewStyle::DisplayHeavy),
    ("Snow Elve", "New Year", false, false, FontPreviewStyle::BoldSans),
    ("Italianno", "New Year", false, true, FontPreviewStyle::ItalicSerif),
    ("Scoreboard", "New Year", true, false, FontPreviewStyle::Mono),
    ("Snowy Night", "New Year", true, false, FontPreviewStyle::Sans),
    ("ZY Kindly Breeze", "New Year", true, true, FontPreviewStyle::ItalicSerif),
    ("Wonder", "New Year", false, false, FontPreviewStyle::Serif),
    ("CC-Bubble", "New Year", false, true, FontPreviewStyle::DisplayHeavy),
    ("Poppins-Bd", "Classic", false, true, FontPreviewStyle::BoldSans),
    ("Noto Serif", "Classic", false, true, FontPreviewStyle::Serif),
    ("Montserrat", "Classic", false, true, FontPreviewStyle::Sans),
    ("Roboto-Blk", "Indonesian", false, true, FontPreviewStyle::DisplayHeavy),
    ("Musa", "Italian", false, true, FontPreviewStyle::Serif),
    ("Perla", "Italian", false, true, FontPreviewStyle::Serif),
];

fn entry_from_synced_record(r: CachedFontIndexRecord) -> FontCatalogEntry {
    let style = classify_font_preview_style(&r.name, 400, 0);
    FontCatalogEntry {
        name: r.name,
        effect_id: r.effect_id,
        category: r.category,
        is_preset: true,
        is_pro: r.is_pro,
        commercial_free: r.commercial_free,
        preview_style: style,
        font_file_path: r.font_file_path,
        preview_image_path: r.preview_image_path,
        dwrite_family: None,
        dwrite_weight: 400,
        dwrite_style: 0,
    }
}

fn entry_from_windows_face(face: WindowsFontFaceSpec) -> FontCatalogEntry {
    let style = classify_font_preview_style(&face.display_name, face.weight, face.style);
    FontCatalogEntry {
        name: face.display_name,
        effect_id: String::new(),
        category: "System".to_owned(),
        is_preset: false,
        is_pro: false,
        commercial_free: true,
        preview_style: style,
        font_file_path: String::new(),
        preview_image_path: String::new(),
        dwrite_family: Some(face.family_name),
        dwrite_weight: face.weight,
        dwrite_style: face.style,
    }
}

fn push_system_and_custom(entries: &mut Vec<FontCatalogEntry>, seen: &mut HashSet<String>) {
    entries.push(FontCatalogEntry {
        name: "System".to_owned(),
        effect_id: String::new(),
        category: "System".to_owned(),
        is_preset: false,
        is_pro: false,
        commercial_free: true,
        preview_style: FontPreviewStyle::Sans,
        font_file_path: String::new(),
        preview_image_path: String::new(),
        dwrite_family: None,
        dwrite_weight: 400,
        dwrite_style: 0,
    });
    seen.insert("system".to_owned());

    for custom in discover_custom_user_fonts() {
        let key = custom.name.to_ascii_lowercase();
        if seen.insert(key) {
            let mut e = entry_from_synced_record(custom);
            e.is_preset = false;
            entries.push(e);
        }
    }
}

/// Fast non-blocking baseline catalog used only while first-run `rp.db` sync runs on a worker thread.
#[must_use]
fn build_instant_fallback_font_catalog() -> Vec<FontCatalogEntry> {
    let mut entries = Vec::with_capacity(300);
    let mut seen = HashSet::new();
    push_system_and_custom(&mut entries, &mut seen);

    for &(name, cat, is_pro, commercial_free, preview_style) in FALLBACK_CAPCUT_PRESET_SPECS {
        if seen.insert(name.to_ascii_lowercase()) {
            entries.push(FontCatalogEntry {
                name: name.to_owned(),
                effect_id: String::new(),
                category: cat.to_owned(),
                is_preset: true,
                is_pro,
                commercial_free,
                preview_style,
                font_file_path: String::new(),
                preview_image_path: String::new(),
                dwrite_family: None,
                dwrite_weight: 400,
                dwrite_style: 0,
            });
        }
    }

    for face in enumerate_windows_system_font_faces() {
        if seen.insert(face.display_name.to_ascii_lowercase()) {
            entries.push(entry_from_windows_face(face));
        }
    }
    entries
}

/// Builds the full ordered CapCut `10.0.0.4298` font catalog: `"System"`, user custom fonts,
/// ALL **10,193+** synced CapCut preset fonts deduplicated ONLY by `effect_id` (matching CapCut's
/// full unfiltered catalog so searching `"poppins"` surfaces every `Poppins`, `Poppins-Bd`, and
/// `Popin` entry without dropping variants), followed by all **250+** individual Windows
/// DirectWrite system font faces (`frame_019`).
#[must_use]
pub(super) fn build_default_font_catalog() -> Vec<FontCatalogEntry> {
    let synced = load_or_sync_capcut_font_catalog();
    let mut entries = Vec::with_capacity(synced.len() + 300);
    let mut seen_non_preset: HashSet<String> = HashSet::with_capacity(320);

    push_system_and_custom(&mut entries, &mut seen_non_preset);

    if !synced.is_empty() {
        let mut seen_eids: HashSet<String> = HashSet::with_capacity(synced.len());
        for rec in synced {
            // Deduplicate CapCut presets strictly by `effect_id` (NOT by display name!) so every
            // CapCut font variant across all categories/languages stays available identically to CapCut.
            if rec.effect_id.is_empty() || seen_eids.insert(rec.effect_id.clone()) {
                entries.push(entry_from_synced_record(rec));
            }
        }
    } else {
        let mut seen_fb: HashSet<String> = HashSet::new();
        for &(name, cat, is_pro, commercial_free, preview_style) in FALLBACK_CAPCUT_PRESET_SPECS {
            if seen_fb.insert(name.to_ascii_lowercase()) {
                entries.push(FontCatalogEntry {
                    name: name.to_owned(),
                    effect_id: String::new(),
                    category: cat.to_owned(),
                    is_preset: true,
                    is_pro,
                    commercial_free,
                    preview_style,
                    font_file_path: String::new(),
                    preview_image_path: String::new(),
                    dwrite_family: None,
                    dwrite_weight: 400,
                    dwrite_style: 0,
                });
            }
        }
    }

    for face in enumerate_windows_system_font_faces() {
        if seen_non_preset.insert(face.display_name.to_ascii_lowercase()) {
            entries.push(entry_from_windows_face(face));
        }
    }

    entries
}

#[must_use]
fn classify_font_preview_style(name: &str, weight: u32, style: u32) -> FontPreviewStyle {
    let lower = name.to_ascii_lowercase();
    if lower.contains("consolas")
        || lower.contains("courier")
        || lower.contains("mono")
        || lower.contains("scoreboard")
    {
        FontPreviewStyle::Mono
    } else if style > 0
        || lower.contains("italic")
        || lower.contains("oblique")
        || lower.contains("script")
        || lower.contains("gabriola")
        || lower.contains("italianno")
    {
        FontPreviewStyle::ItalicSerif
    } else if lower.contains("impact") || lower.contains("black") || lower.contains("-blk") {
        FontPreviewStyle::DisplayHeavy
    } else if lower.contains("georgia")
        || lower.contains("times")
        || lower.contains("cambria")
        || lower.contains("constantia")
        || lower.contains("palatino")
        || lower.contains("serif")
    {
        FontPreviewStyle::Serif
    } else if weight >= 600 || lower.contains("bold") || lower.contains("-bd") {
        FontPreviewStyle::BoldSans
    } else {
        FontPreviewStyle::Sans
    }
}

// ============================================================================
// Global LRU-Bounded Dynamic Real `.ttf` / `.otf` / DirectWrite Font Registry
// ============================================================================

#[derive(Clone)]
enum FontDataSource {
    LocalFile(PathBuf),
    DirectWrite {
        family: String,
        weight: u32,
        style: u32,
    },
}

#[derive(Clone)]
struct LoadedDynamicFace {
    data_key: String,
    egui_family_name: String,
    font_data: Arc<egui::FontData>,
}

#[derive(Default)]
struct DynamicFontRegistry {
    /// Registered real font file / DirectWrite face sources keyed by lowercase display name.
    sources: HashMap<String, FontDataSource>,
    attempted: HashSet<(String, bool)>,
    faces: HashMap<(String, bool), LoadedDynamicFace>,
    lru_order: VecDeque<(String, bool)>,
    generation: u64,
}

fn dynamic_font_registry() -> &'static Mutex<DynamicFontRegistry> {
    static REGISTRY: OnceLock<Mutex<DynamicFontRegistry>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(DynamicFontRegistry::default()))
}

fn base_font_definitions_cached() -> &'static egui::FontDefinitions {
    static BASE: OnceLock<egui::FontDefinitions> = OnceLock::new();
    BASE.get_or_init(crate::app::base_font_definitions)
}

/// Registers every discovered CapCut `.ttf`/`.otf` font file and Windows DirectWrite face into
/// the global registry so `Player` & `FontPicker` can load real glyph bytes by font name at O(1).
fn register_catalog_font_sources(entries: &[FontCatalogEntry]) {
    let mut reg = dynamic_font_registry()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let mut added_any_file = false;
    for e in entries {
        let key = e.name.to_ascii_lowercase();
        if !e.font_file_path.is_empty() {
            let new_src = FontDataSource::LocalFile(PathBuf::from(&e.font_file_path));
            if !matches!(reg.sources.get(&key), Some(FontDataSource::LocalFile(_))) {
                reg.sources.insert(key.clone(), new_src);
                // Allow re-attempt if previously missed before catalog synced!
                reg.attempted.remove(&(key.clone(), false));
                reg.attempted.remove(&(key, true));
                added_any_file = true;
            }
        } else if let Some(ref dw_fam) = e.dwrite_family {
            reg.sources.entry(key).or_insert(FontDataSource::DirectWrite {
                family: dw_fam.clone(),
                weight: e.dwrite_weight,
                style: e.dwrite_style,
            });
        }
    }
    let _ = added_any_file;
}

/// Ensures global `sources` map is populated from fast disk index even if Player renders a saved
/// CapCut font name before the user opens the Font Picker popup.
fn ensure_global_sources_seeded() {
    static SEEDED: OnceLock<()> = OnceLock::new();
    SEEDED.get_or_init(|| {
        let mut reg_entries = Vec::new();
        // Read fast TSV index if already cached on disk (or load full synced catalog on host).
        let recs = load_or_sync_capcut_font_catalog();
        for r in recs {
            reg_entries.push(entry_from_synced_record(r));
        }
        for c in discover_custom_user_fonts() {
            reg_entries.push(entry_from_synced_record(c));
        }
        for wf in enumerate_windows_system_font_faces() {
            reg_entries.push(entry_from_windows_face(wf));
        }
        register_catalog_font_sources(&reg_entries);
    });
}

#[must_use]
fn dynamic_egui_family_name(lower_name: &str, bold: bool) -> String {
    format!("AlurFont::{lower_name}::{}", if bold { "b" } else { "r" })
}

#[must_use]
fn fallback_preset_style_by_name(name: &str) -> Option<FontPreviewStyle> {
    FALLBACK_CAPCUT_PRESET_SPECS
        .iter()
        .find(|&&(preset_name, _, _, _, _)| preset_name.eq_ignore_ascii_case(name))
        .map(|&(_, _, _, _, style)| style)
}

#[must_use]
fn representative_windows_font_for_style(style: FontPreviewStyle) -> (&'static str, bool, bool) {
    match style {
        FontPreviewStyle::Sans => ("Arial", false, false),
        FontPreviewStyle::BoldSans => ("Arial", true, false),
        FontPreviewStyle::Serif => ("Georgia", false, false),
        FontPreviewStyle::ItalicSerif => ("Georgia", false, true),
        FontPreviewStyle::Mono => ("Consolas", false, false),
        FontPreviewStyle::DisplayHeavy => ("Impact", true, false),
    }
}

#[must_use]
fn load_bytes_for_registered_or_system(name: &str, bold: bool) -> Option<(Vec<u8>, u32)> {
    let lower = name.trim().to_ascii_lowercase();
    let src = {
        let reg = dynamic_font_registry()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        reg.sources.get(&lower).cloned()
    };
    match src {
        Some(FontDataSource::LocalFile(path)) => {
            let bytes = std::fs::read(&path).ok()?;
            is_valid_sfnt_or_ttc(&bytes).then_some((bytes, 0))
        }
        Some(FontDataSource::DirectWrite {
            family,
            weight,
            style,
        }) => {
            let eff_weight = if bold { weight.max(700) } else { weight };
            load_windows_font_face_bytes(&family, eff_weight, style)
        }
        None => {
            let eff_weight = if bold { 700 } else { 400 };
            load_windows_font_face_bytes(name.trim(), eff_weight, 0)
        }
    }
}

fn ensure_single_font_loaded(ctx: &egui::Context, font_name: &str, bold: bool) -> bool {
    let trimmed = font_name.trim();
    if trimmed.is_empty() || matches!(trimmed, "System" | "Segoe UI" | "Consolas") {
        return false;
    }
    ensure_global_sources_seeded();
    let key = (trimmed.to_ascii_lowercase(), bold);
    let already_attempted = {
        let mut reg = dynamic_font_registry()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if reg.faces.contains_key(&key) {
            if let Some(pos) = reg.lru_order.iter().position(|k| k == &key) {
                reg.lru_order.remove(pos);
            }
            reg.lru_order.push_back(key.clone());
            true
        } else if reg.attempted.contains(&key) {
            true
        } else {
            reg.attempted.insert(key.clone());
            false
        }
    };

    if !already_attempted
        && let Some((bytes, face_index)) = load_bytes_for_registered_or_system(trimmed, bold)
        && has_valid_sfnt_units_per_em(&bytes, face_index)
    {
        let mut data = egui::FontData::from_owned(bytes);
        data.index = face_index;
        let data_key = format!("alurfont_{}_{}", key.0, if bold { "b" } else { "r" });
        let egui_family_name = dynamic_egui_family_name(&key.0, bold);
        let face = LoadedDynamicFace {
            data_key,
            egui_family_name,
            font_data: Arc::new(data),
        };
        let mut reg = dynamic_font_registry()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        reg.faces.insert(key.clone(), face);
        reg.lru_order.push_back(key.clone());
        while reg.faces.len() > FONT_DYNAMIC_LRU_MAX_FACES {
            if let Some(evicted) = reg.lru_order.pop_front() {
                if evicted != key {
                    reg.faces.remove(&evicted);
                    reg.attempted.remove(&evicted);
                }
            } else {
                break;
            }
        }
        reg.generation += 1;
    }

    let gen_id = egui::Id::NULL.with("ed_winfont_ctx_gen");
    let ctx_gen = ctx.data(|d| d.get_temp::<u64>(gen_id)).unwrap_or(0);
    let updated_defs: Option<(u64, egui::FontDefinitions)> = {
        let reg = dynamic_font_registry()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if reg.generation > 0 && ctx_gen != reg.generation {
            let mut defs = base_font_definitions_cached().clone();
            let prop_fallback: Vec<String> = defs
                .families
                .get(&egui::FontFamily::Proportional)
                .cloned()
                .unwrap_or_default();
            for face in reg.faces.values() {
                defs.font_data
                    .insert(face.data_key.clone(), Arc::clone(&face.font_data));
                let mut chain = vec![face.data_key.clone()];
                chain.extend(prop_fallback.iter().cloned());
                defs.families.insert(
                    egui::FontFamily::Name(face.egui_family_name.clone().into()),
                    chain,
                );
            }
            Some((reg.generation, defs))
        } else {
            None
        }
    };

    if let Some((new_gen, defs)) = updated_defs {
        ctx.set_fonts(defs);
        ctx.data_mut(|d| d.insert_temp(gen_id, new_gen));
    }

    let reg = dynamic_font_registry()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    reg.faces.contains_key(&key)
}

/// Validates that a TrueType/OpenType/TTC font face has a non-zero `head.unitsPerEm` (`>= 16`)
/// so malformed or bitmap-only font files never cause `epaint` `px_scale_factor = scale / 0 = inf`.
fn has_valid_sfnt_units_per_em(bytes: &[u8], face_index: u32) -> bool {
    let read_u16 = |off: usize| -> Option<u16> {
        let s = bytes.get(off..off + 2)?;
        Some(u16::from_be_bytes([s[0], s[1]]))
    };
    let read_u32 = |off: usize| -> Option<u32> {
        let s = bytes.get(off..off + 4)?;
        Some(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
    };
    let sfnt_off: usize = if bytes.get(0..4) == Some(b"ttcf") {
        let count = read_u32(8).unwrap_or(0);
        if face_index >= count {
            return false;
        }
        let Some(off) = read_u32(12 + (face_index as usize) * 4) else {
            return false;
        };
        off as usize
    } else {
        0
    };
    let Some(num_tables) = read_u16(sfnt_off + 4) else {
        return false;
    };
    for i in 0..(num_tables as usize) {
        let rec = sfnt_off + 12 + i * 16;
        if bytes.get(rec..rec + 4) == Some(b"head") {
            let Some(head_off) = read_u32(rec + 8).map(|v| v as usize) else {
                return false;
            };
            let Some(upem) = read_u16(head_off + 18) else {
                return false;
            };
            return upem >= 16;
        }
    }
    false
}

/// Ensures real TrueType/OpenType font bytes for `font_family` (any of the 4,523 CapCut fonts,
/// custom user fonts, or 250+ Windows system font faces) are loaded into `ctx`.
pub(super) fn ensure_caption_font_loaded(ctx: &egui::Context, font_family: &str, bold: bool) {
    if matches!(font_family, "System" | "Segoe UI" | "Consolas") || font_family.trim().is_empty() {
        return;
    }
    if ensure_single_font_loaded(ctx, font_family, bold) {
        return;
    }
    if let Some(style) = fallback_preset_style_by_name(font_family) {
        let (rep_name, rep_bold, _) = representative_windows_font_for_style(style);
        let _ = ensure_single_font_loaded(ctx, rep_name, bold || rep_bold);
    }
}

/// Resolves an already-loaded dynamic `egui::FontFamily` for any CapCut font or Windows font face.
#[must_use]
pub(super) fn resolve_loaded_egui_font_family(
    font_family: &str,
    bold: bool,
) -> Option<egui::FontFamily> {
    let lower = font_family.trim().to_ascii_lowercase();
    let reg = dynamic_font_registry()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if let Some(face) = reg
        .faces
        .get(&(lower.clone(), bold))
        .or_else(|| reg.faces.get(&(lower, false)))
    {
        return Some(egui::FontFamily::Name(face.egui_family_name.clone().into()));
    }
    if let Some(style) = fallback_preset_style_by_name(font_family) {
        let (rep_name, rep_bold, _) = representative_windows_font_for_style(style);
        if rep_name == "Consolas" {
            return Some(egui::FontFamily::Monospace);
        }
        let rep_lower = rep_name.to_ascii_lowercase();
        let target_bold = bold || rep_bold;
        if let Some(face) = reg
            .faces
            .get(&(rep_lower.clone(), target_bold))
            .or_else(|| reg.faces.get(&(rep_lower, false)))
        {
            return Some(egui::FontFamily::Name(face.egui_family_name.clone().into()));
        }
    }
    None
}

/// Resolves the visual preview font family & italic hint for a text-rendered row in the Font Picker
/// (used for Windows system font faces and any custom/fallback font without a `fontImage` graphic).
pub(super) fn resolve_picker_preview_font(
    ctx: &egui::Context,
    entry: &FontCatalogEntry,
) -> (egui::FontFamily, bool) {
    if entry.name == "System" {
        return (
            egui::FontFamily::Name(crate::app::CAPTION_SYSTEM_FONT_FAMILY.into()),
            false,
        );
    }
    if entry.name == "Consolas" {
        return (egui::FontFamily::Monospace, false);
    }
    if entry.name == "Segoe UI" {
        return (egui::FontFamily::Proportional, false);
    }
    // Load real `.ttf`/`.otf` or exact Windows DirectWrite face (`Verdana Bold Italic`, `Webdings`, etc.)
    let want_bold = entry.dwrite_weight >= 600
        || matches!(
            entry.preview_style,
            FontPreviewStyle::BoldSans | FontPreviewStyle::DisplayHeavy
        );
    ensure_caption_font_loaded(ctx, &entry.name, want_bold);
    if let Some(fam) = resolve_loaded_egui_font_family(&entry.name, want_bold) {
        // Real italic `.ttf`/DirectWrite faces already carry true italic outlines; only apply
        // synthetic slant when falling back on a non-italic family.
        let is_real_file_or_dwrite_italic =
            !entry.font_file_path.is_empty() || entry.dwrite_style > 0;
        let italic = !is_real_file_or_dwrite_italic
            && matches!(entry.preview_style, FontPreviewStyle::ItalicSerif);
        return (fam, italic);
    }
    let (rep_name, rep_bold, rep_italic) = representative_windows_font_for_style(entry.preview_style);
    if rep_name == "Consolas" {
        return (egui::FontFamily::Monospace, false);
    }
    ensure_caption_font_loaded(ctx, rep_name, rep_bold);
    let fam = resolve_loaded_egui_font_family(rep_name, rep_bold).unwrap_or_else(|| {
        if rep_bold {
            egui::FontFamily::Name(crate::app::HERO_FONT_FAMILY.into())
        } else {
            egui::FontFamily::Name(crate::app::MEDIUM_FONT_FAMILY.into())
        }
    });
    (fam, rep_italic)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_catalog_enumerates_system_fonts_filters_and_tracks_recent_and_favorites() {
        let mut picker = FontPickerState::default();
        picker.ensure_loaded();

        assert_eq!(picker.catalog[0].name, "System");
        assert!(!picker.catalog[0].is_preset);
        assert!(picker.catalog.len() > 50, "expected presets + Windows system faces");
        assert!(
            picker.catalog.iter().any(|e| e.name == "Arial" && !e.is_preset),
            "expected Arial system font in catalog"
        );
        assert!(
            picker.catalog.iter().any(|e| e.name == "Verdana Bold Italic" && !e.is_preset),
            "expected multi-face Windows font Verdana Bold Italic"
        );
        assert!(
            picker
                .catalog
                .iter()
                .any(|e| e.name.eq_ignore_ascii_case("Grainstorm") && e.is_pro && e.is_preset),
            "expected Grainstorm Pro preset in catalog"
        );

        // `Commercial` filter keeps commercial-free presets + System + Windows system fonts,
        // and hides non-commercial presets (e.g. `Trapeze` in built-in catalog or any non-commercial synced preset).
        let non_comm_name = picker
            .catalog
            .iter()
            .find(|e| e.is_preset && !e.commercial_free)
            .map(|e| e.name.clone())
            .expect("expected at least one non-commercial preset in catalog");
        picker.commercial_only = true;
        let comm = picker.filtered_presets();
        assert!(comm.iter().all(|e| e.commercial_free));
        assert!(comm.iter().any(|e| e.name == "Italianno"));
        assert!(!comm.iter().any(|e| e.name.eq_ignore_ascii_case(&non_comm_name)));

        // Search filters case-insensitively across catalog.
        picker.commercial_only = false;
        picker.search_query = "georgia".to_owned();
        let search_res = picker.filtered_presets();
        assert!(search_res.iter().any(|e| e.name.eq_ignore_ascii_case("Georgia")));

        // Selecting a preset promotes it to `Recently used`.
        picker.search_query.clear();
        picker.select_font("Italianno");
        assert_eq!(
            picker.recently_used.first().map(String::as_str),
            Some("Italianno")
        );
        assert_eq!(
            picker
                .filtered_recent()
                .iter()
                .map(|e| e.name.as_str())
                .collect::<Vec<_>>(),
            vec!["Italianno"]
        );

        // Stepping fonts wraps cleanly.
        let stepped = picker.step_font("System", -1);
        assert_ne!(stepped, "System");
        assert_eq!(picker.step_font(&stepped, 1), "System");

        // Favorites toggle cleanly, preserve newest-first ordering, and respect Commercial/search filters.
        assert!(!picker.is_favorite("System"));
        assert!(picker.filtered_favorite_indices().is_empty());
        picker.toggle_favorite("Italianno");
        picker.toggle_favorite(&non_comm_name);
        assert!(picker.is_favorite("Italianno") && picker.is_favorite(&non_comm_name));
        let fav_names: Vec<&str> = picker
            .filtered_favorite_indices()
            .into_iter()
            .map(|i| picker.catalog[i].name.as_str())
            .collect();
        assert_eq!(fav_names, vec![non_comm_name.as_str(), "Italianno"]);
        picker.commercial_only = true;
        let comm_fav_names: Vec<&str> = picker
            .filtered_favorite_indices()
            .into_iter()
            .map(|i| picker.catalog[i].name.as_str())
            .collect();
        assert_eq!(comm_fav_names, vec!["Italianno"]);
        picker.commercial_only = false;
        picker.toggle_favorite(&non_comm_name);
        picker.toggle_favorite("Italianno");
        assert!(picker.filtered_favorite_indices().is_empty());
    }
}
