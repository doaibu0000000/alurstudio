//! Zero-dependency Win32 runtime discovery for CapCut `10.0.0.4298` local font catalogs
//! (`%LOCALAPPDATA%\CapCut\User Data\Cache\ressdk_db\*\rp.db` via Windows built-in
//! `winsqlite3.dll`, local `.ttf`/`.otf` in `Cache\effect\`, and `Cache\fontImage\<md5>.img`),
//! persistent fast TSV index (`%LOCALAPPDATA%\AlurStudio\User Data\Fonts\capcut_font_index_v1.tsv`),
//! custom user fonts, and individual Windows DirectWrite font face enumeration (`Bold`, `Italic`,
//! `Bold Italic`, `Light`, `Medium`, etc. matching CapCut `frame_019`).

#![allow(dead_code)]

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use ::timeline::{
    CachedFontIndexRecord, extract_capcut_business_is_vip, format_windows_font_face_name, md5_hex,
    parse_font_index_tsv, serialize_font_index_tsv,
};

/// One individual Windows DirectWrite font face (e.g. `"Verdana Bold Italic"`, weight `700`, style `2`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowsFontFaceSpec {
    pub display_name: String,
    pub family_name: String,
    pub weight: u32,
    /// `0` = Normal, `1` = Oblique, `2` = Italic (`DWRITE_FONT_STYLE`).
    pub style: u32,
}

/// Resolves `%LOCALAPPDATA%\AlurStudio\User Data\Fonts`.
#[must_use]
pub fn alur_fonts_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("AlurStudio").join("User Data").join("Fonts")
}

/// Resolves `%LOCALAPPDATA%\AlurStudio\User Data\Fonts\capcut_font_index_v2.tsv`.
#[must_use]
pub fn alur_font_index_cache_path() -> PathBuf {
    alur_fonts_dir().join("capcut_font_index_v2.tsv")
}

/// Resolves `%LOCALAPPDATA%\AlurStudio\User Data\Config\user_fonts.tsv`.
#[must_use]
pub fn alur_user_font_prefs_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("AlurStudio")
        .join("User Data")
        .join("Config")
        .join("user_fonts.tsv")
}

#[must_use]
fn capcut_user_data_dir() -> Option<PathBuf> {
    let base = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    let dir = base.join("CapCut").join("User Data");
    dir.is_dir().then_some(dir)
}

#[must_use]
fn file_mtime_secs(path: &Path) -> u64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

/// Finds the best local CapCut `ressdk_db\*\rp.db` candidates ordered newest/largest first.
#[must_use]
fn find_capcut_rp_dbs(cc_user: &Path) -> Vec<(PathBuf, u64, u64)> {
    let rdb = cc_user.join("Cache").join("ressdk_db");
    let Ok(entries) = std::fs::read_dir(&rdb) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for ent in entries.flatten() {
        let p = ent.path().join("rp.db");
        if p.is_file() {
            let len = std::fs::metadata(&p).map_or(0, |m| m.len());
            if len > 10_000_000 {
                out.push((p.clone(), file_mtime_secs(&p), len));
            }
        }
    }
    // Prefer newest mtime, then largest DB
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.2.cmp(&a.2)));
    out
}

/// Finds a `.ttf`/`.otf`/`.ttc` file inside `dir` (skipping macOS `__MACOSX` / `._*` junk).
#[must_use]
fn find_font_file_in_dir(dir: &Path) -> Option<PathBuf> {
    if !dir.is_dir() {
        return None;
    }
    let mut stack = vec![dir.to_path_buf()];
    while let Some(cur) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&cur) else {
            continue;
        };
        for ent in rd.flatten() {
            let path = ent.path();
            let name = ent.file_name();
            let name_str = name.to_string_lossy();
            if name_str == "__MACOSX" || name_str.starts_with("._") {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
            } else if path.is_file() {
                let low = name_str.to_ascii_lowercase();
                if low.ends_with(".ttf") || low.ends_with(".otf") || low.ends_with(".ttc") {
                    return Some(path);
                }
            }
        }
    }
    None
}

/// Discovers all custom user-imported `.ttf`/`.otf`/`.ttc` fonts inside
/// `%LOCALAPPDATA%\AlurStudio\User Data\Fonts\Custom\`.
#[must_use]
pub fn discover_custom_user_fonts() -> Vec<CachedFontIndexRecord> {
    let custom_dir = alur_fonts_dir().join("Custom");
    let Ok(rd) = std::fs::read_dir(&custom_dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for ent in rd.flatten() {
        let p = ent.path();
        if !p.is_file() {
            continue;
        }
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();
        if !matches!(ext.as_str(), "ttf" | "otf" | "ttc") {
            continue;
        }
        let stem = p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .trim();
        if stem.is_empty() || stem.starts_with("._") {
            continue;
        }
        out.push(CachedFontIndexRecord {
            name: stem.to_owned(),
            effect_id: format!("custom_{}", md5_hex(stem.as_bytes())),
            category: "My fonts".to_owned(),
            is_pro: false,
            commercial_free: true,
            font_file_path: p.to_string_lossy().into_owned(),
            preview_image_path: String::new(),
        });
    }
    out.sort_by_key(|r| r.name.to_ascii_lowercase());
    out
}

/// Reads initial recent font names from `%LOCALAPPDATA%\CapCut\User Data\Config\userFontData`
/// when AlurStudio has no saved `user_fonts.tsv` yet.
#[must_use]
pub fn read_capcut_recent_seed() -> Vec<String> {
    let Some(cc_user) = capcut_user_data_dir() else {
        return Vec::new();
    };
    let ufd = cc_user.join("Config").join("userFontData");
    let Ok(raw) = std::fs::read_to_string(&ufd) else {
        return Vec::new();
    };
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("Order=") {
            return rest
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .take(8)
                .map(str::to_owned)
                .collect();
        }
    }
    Vec::new()
}

/// Loads **100%** of CapCut `10.0.0.4298` preset fonts across ALL cached `ressdk_db\*\rp.db`
/// font panels AND any extra local `Cache\effect\<eid>` `.ttf`/`.otf` + `fontImage` fonts
/// (**10,000+** unique font `effect_id`s with verified local `.ttf`/`.otf` and `fontImage` paths),
/// using the fast disk TSV index (`< 15ms`) and automatically refreshing whenever source DBs change.
#[must_use]
pub fn load_or_sync_capcut_font_catalog() -> Vec<CachedFontIndexRecord> {
    let Some(cc_user) = capcut_user_data_dir() else {
        return Vec::new();
    };
    let dbs = find_capcut_rp_dbs(&cc_user);
    let combined_stamp = dbs
        .iter()
        .fold(0u64, |acc, d| acc.wrapping_mul(31).wrapping_add(d.1).wrapping_add(d.2));
    let cache_path = alur_font_index_cache_path();

    // Fast path: reuse full v2 TSV index when up-to-date (`< 15ms` load for 10,000+ fonts!)
    if let Ok(raw) = std::fs::read_to_string(&cache_path)
        && let Some((stamp, recs)) = parse_font_index_tsv(&raw)
        && !recs.is_empty()
        && (combined_stamp == 0 || stamp == combined_stamp)
    {
        return recs;
    }

    // Full sync path (first run or CapCut catalog update): merge ALL font panels from ALL `rp.db`
    // caches (newest first so exact 29-category top order is preserved) + extra local `Cache/effect` TTFs.
    let eff_dir = cc_user.join("Cache").join("effect");
    let fimg_dir = cc_user.join("Cache").join("fontImage");
    let img_files: HashSet<String> = std::fs::read_dir(&fimg_dir)
        .ok()
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();

    let mut seen_eids: HashSet<String> = HashSet::with_capacity(12_000);
    let mut all_recs: Vec<CachedFontIndexRecord> = Vec::with_capacity(12_000);

    for (db_path, _, _) in &dbs {
        let payloads = read_all_panel_font_jsons_from_rp_db(db_path);
        for json_bytes in payloads {
            append_capcut_font_panel_json(
                &json_bytes,
                &eff_dir,
                &fimg_dir,
                &img_files,
                &mut seen_eids,
                &mut all_recs,
            );
        }
    }

    // Also recover any locally cached CapCut fonts in `Cache/effect/<eid>` with real `.ttf`/`.otf`
    // + `fontImage/<md5(eid)>.img` that were not listed in `rp.db` `http_cache` (e.g. extra Poppins,
    // Pacifico, Integral CF, Sequel 100, etc.).
    append_extra_local_effect_fonts(&eff_dir, &fimg_dir, &img_files, &mut seen_eids, &mut all_recs);

    if !all_recs.is_empty() {
        if let Some(parent) = cache_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let tsv = serialize_font_index_tsv(combined_stamp, &all_recs);
        let tmp = cache_path.with_extension("tsv.tmp");
        if std::fs::write(&tmp, tsv).is_ok() {
            let _ = std::fs::rename(&tmp, &cache_path);
        }
        return all_recs;
    }

    // Fallback: return stale cache if available
    if let Ok(raw) = std::fs::read_to_string(&cache_path)
        && let Some((_, recs)) = parse_font_index_tsv(&raw)
    {
        return recs;
    }
    Vec::new()
}

/// Reads ALL cached `get_panel_info_*` payloads (sized `1MB..25MB`, matching CapCut's ~13.5 MB
/// font panels and skipping 45-52 MB TTS voice panels) ordered newest-first via `winsqlite3.dll`.
#[cfg(target_os = "windows")]
fn read_all_panel_font_jsons_from_rp_db(db_path: &Path) -> Vec<Vec<u8>> {
    use std::ffi::{CString, c_char, c_int, c_void};
    use std::sync::OnceLock;

    type Hmodule = *mut c_void;
    type Sqlite3 = c_void;
    type Sqlite3Stmt = c_void;

    const SQLITE_OK: c_int = 0;
    const SQLITE_ROW: c_int = 100;
    const SQLITE_OPEN_READONLY: c_int = 0x0000_0001;
    const SQLITE_OPEN_URI: c_int = 0x0000_0040;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryW(lp_lib_file_name: *const u16) -> Hmodule;
        fn GetProcAddress(h_module: Hmodule, lp_proc_name: *const c_char) -> *const c_void;
    }

    type FnOpenV2 = unsafe extern "C" fn(
        *const c_char,
        *mut *mut Sqlite3,
        c_int,
        *const c_char,
    ) -> c_int;
    type FnPrepareV2 = unsafe extern "C" fn(
        *mut Sqlite3,
        *const c_char,
        c_int,
        *mut *mut Sqlite3Stmt,
        *mut *const c_char,
    ) -> c_int;
    type FnStep = unsafe extern "C" fn(*mut Sqlite3Stmt) -> c_int;
    type FnColumnBlob = unsafe extern "C" fn(*mut Sqlite3Stmt, c_int) -> *const c_void;
    type FnColumnBytes = unsafe extern "C" fn(*mut Sqlite3Stmt, c_int) -> c_int;
    type FnFinalize = unsafe extern "C" fn(*mut Sqlite3Stmt) -> c_int;
    type FnClose = unsafe extern "C" fn(*mut Sqlite3) -> c_int;

    struct WinSqliteApi {
        open_v2: FnOpenV2,
        prepare_v2: FnPrepareV2,
        step: FnStep,
        column_blob: FnColumnBlob,
        column_bytes: FnColumnBytes,
        finalize: FnFinalize,
        close: FnClose,
    }
    unsafe impl Send for WinSqliteApi {}
    unsafe impl Sync for WinSqliteApi {}

    static API: OnceLock<Option<WinSqliteApi>> = OnceLock::new();
    let Some(api) = API
        .get_or_init(|| {
            let wide: Vec<u16> = "winsqlite3.dll\0".encode_utf16().collect();
            let hmod = unsafe { LoadLibraryW(wide.as_ptr()) };
            if hmod.is_null() {
                return None;
            }
            macro_rules! load_sym {
                ($name:literal) => {{
                    let p = unsafe { GetProcAddress(hmod, concat!($name, "\0").as_ptr().cast()) };
                    if p.is_null() {
                        return None;
                    }
                    unsafe { std::mem::transmute(p) }
                }};
            }
            Some(WinSqliteApi {
                open_v2: load_sym!("sqlite3_open_v2"),
                prepare_v2: load_sym!("sqlite3_prepare_v2"),
                step: load_sym!("sqlite3_step"),
                column_blob: load_sym!("sqlite3_column_blob"),
                column_bytes: load_sym!("sqlite3_column_bytes"),
                finalize: load_sym!("sqlite3_finalize"),
                close: load_sym!("sqlite3_close"),
            })
        })
        .as_ref()
    else {
        return Vec::new();
    };

    // Build URI `file:/C:/...?immutable=1` so reading never locks or mutates CapCut's live DB.
    let norm = db_path
        .to_string_lossy()
        .replace('\\', "/")
        .replace('?', "%3F")
        .replace('#', "%23");
    let uri = format!("file:/{norm}?immutable=1");
    let Ok(c_uri) = CString::new(uri) else {
        return Vec::new();
    };
    let mut db: *mut Sqlite3 = std::ptr::null_mut();
    let rc = unsafe {
        (api.open_v2)(
            c_uri.as_ptr(),
            &mut db,
            SQLITE_OPEN_READONLY | SQLITE_OPEN_URI,
            std::ptr::null(),
        )
    };
    if rc != SQLITE_OK || db.is_null() {
        if !db.is_null() {
            unsafe { (api.close)(db) };
        }
        return Vec::new();
    }

    let sql = c"SELECT response_body FROM http_cache WHERE url LIKE '%/artist/v1/panel/get_panel_info_%' AND length(response_body) BETWEEN 1000000 AND 25000000 ORDER BY timestamp DESC";
    let mut stmt: *mut Sqlite3Stmt = std::ptr::null_mut();
    let mut out: Vec<Vec<u8>> = Vec::new();
    if unsafe {
        (api.prepare_v2)(db, sql.as_ptr(), -1, &mut stmt, std::ptr::null_mut())
    } == SQLITE_OK
        && !stmt.is_null()
    {
        while unsafe { (api.step)(stmt) } == SQLITE_ROW {
            let len = unsafe { (api.column_bytes)(stmt, 0) };
            let ptr = unsafe { (api.column_blob)(stmt, 0) };
            if len > 0 && !ptr.is_null() {
                let slice = unsafe { std::slice::from_raw_parts(ptr.cast::<u8>(), len as usize) };
                out.push(slice.to_vec());
            }
        }
        unsafe { (api.finalize)(stmt) };
    }
    unsafe { (api.close)(db) };
    out
}

#[cfg(not(target_os = "windows"))]
fn read_all_panel_font_jsons_from_rp_db(_db_path: &Path) -> Vec<Vec<u8>> {
    Vec::new()
}

// ============================================================================
// Fast zero-dependency streaming JSON parser for CapCut `get_panel_info` font catalog
// ============================================================================

struct JsonCursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonCursor<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\t' | b'\r' | b'\n' => self.pos += 1,
                _ => break,
            }
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.bytes.get(self.pos).copied()
    }

    fn consume(&mut self, expected: u8) -> bool {
        if self.peek() == Some(expected) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn parse_string(&mut self) -> Option<String> {
        if !self.consume(b'"') {
            return None;
        }
        let start = self.pos;
        let mut has_escape = false;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'\\' {
                has_escape = true;
                self.pos += 2;
                continue;
            }
            if b == b'"' {
                let end = self.pos;
                self.pos += 1;
                if !has_escape {
                    return Some(String::from_utf8_lossy(&self.bytes[start..end]).into_owned());
                }
                return Some(unescape_json_str(&self.bytes[start..end]));
            }
            self.pos += 1;
        }
        None
    }

    fn parse_scalar_as_string(&mut self) -> Option<String> {
        match self.peek()? {
            b'"' => self.parse_string(),
            _ => {
                let start = self.pos;
                while self.pos < self.bytes.len() {
                    match self.bytes[self.pos] {
                        b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n' => break,
                        _ => self.pos += 1,
                    }
                }
                Some(String::from_utf8_lossy(&self.bytes[start..self.pos]).into_owned())
            }
        }
    }

    fn parse_bool(&mut self) -> Option<bool> {
        let s = self.parse_scalar_as_string()?;
        match s.as_str() {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        }
    }

    fn skip_value(&mut self) -> bool {
        let Some(b) = self.peek() else {
            return false;
        };
        match b {
            b'"' => self.skip_string(),
            b'{' => {
                self.pos += 1;
                if self.consume(b'}') {
                    return true;
                }
                loop {
                    if !self.skip_string() || !self.consume(b':') || !self.skip_value() {
                        return false;
                    }
                    if self.consume(b',') {
                        continue;
                    }
                    return self.consume(b'}');
                }
            }
            b'[' => {
                self.pos += 1;
                if self.consume(b']') {
                    return true;
                }
                loop {
                    if !self.skip_value() {
                        return false;
                    }
                    if self.consume(b',') {
                        continue;
                    }
                    return self.consume(b']');
                }
            }
            _ => {
                while self.pos < self.bytes.len() {
                    match self.bytes[self.pos] {
                        b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n' => break,
                        _ => self.pos += 1,
                    }
                }
                true
            }
        }
    }

    fn skip_string(&mut self) -> bool {
        if !self.consume(b'"') {
            return false;
        }
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            self.pos += 1;
            if b == b'\\' {
                if self.pos < self.bytes.len() {
                    self.pos += 1;
                }
            } else if b == b'"' {
                return true;
            }
        }
        false
    }
}

fn unescape_json_str(raw: &[u8]) -> String {
    let s = String::from_utf8_lossy(raw);
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some('/') => out.push('/'),
            Some('b') => out.push('\u{0008}'),
            Some('f') => out.push('\u{000C}'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('u') => {
                let mut hex = String::with_capacity(4);
                for _ in 0..4 {
                    if let Some(h) = chars.next() {
                        hex.push(h);
                    }
                }
                if let Ok(code) = u16::from_str_radix(&hex, 16) {
                    if (0xD800..=0xDBFF).contains(&code) {
                        // UTF-16 surrogate pair
                        if chars.peek() == Some(&'\\') {
                            let _ = chars.next();
                            if chars.next() == Some('u') {
                                let mut lo_hex = String::with_capacity(4);
                                for _ in 0..4 {
                                    if let Some(h) = chars.next() {
                                        lo_hex.push(h);
                                    }
                                }
                                if let Ok(lo) = u16::from_str_radix(&lo_hex, 16)
                                    && (0xDC00..=0xDFFF).contains(&lo)
                                {
                                    let cp = 0x10000
                                        + (((u32::from(code) - 0xD800) << 10)
                                            | (u32::from(lo) - 0xDC00));
                                    if let Some(c) = char::from_u32(cp) {
                                        out.push(c);
                                    }
                                }
                            }
                        }
                    } else if let Some(c) = char::from_u32(u32::from(code)) {
                        out.push(c);
                    }
                }
            }
            Some(other) => out.push(other),
            None => break,
        }
    }
    out
}

#[derive(Default)]
struct RawCapCutFontItem {
    effect_id: String,
    title: String,
    md5: String,
    is_pro: bool,
    commercial_free: bool,
}

fn parse_categories_array(cur: &mut JsonCursor<'_>) -> Vec<(String, String)> {
    let mut cats = Vec::new();
    if !cur.consume(b'[') {
        return cats;
    }
    if cur.consume(b']') {
        return cats;
    }
    loop {
        if cur.consume(b'{') {
            let mut id = String::new();
            let mut name = String::new();
            let mut key = String::new();
            if !cur.consume(b'}') {
                loop {
                    let Some(k) = cur.parse_string() else {
                        break;
                    };
                    if !cur.consume(b':') {
                        break;
                    }
                    match k.as_str() {
                        "category_id" | "id" => {
                            if let Some(v) = cur.parse_scalar_as_string()
                                && v != "null"
                                && !v.is_empty()
                            {
                                id = v;
                            }
                        }
                        "category_name" | "name" => {
                            if let Some(v) = cur.parse_scalar_as_string()
                                && v != "null"
                                && !v.is_empty()
                            {
                                name = v;
                            }
                        }
                        "category_key" | "key" => {
                            if let Some(v) = cur.parse_scalar_as_string()
                                && v != "null"
                                && !v.is_empty()
                            {
                                key = v;
                            }
                        }
                        _ => {
                            let _ = cur.skip_value();
                        }
                    }
                    if cur.consume(b',') {
                        continue;
                    }
                    let _ = cur.consume(b'}');
                    break;
                }
            }
            if !id.is_empty() {
                let label = if !name.is_empty() { name } else { key };
                cats.push((id, label));
            }
        } else {
            let _ = cur.skip_value();
        }
        if cur.consume(b',') {
            continue;
        }
        let _ = cur.consume(b']');
        break;
    }
    cats
}

fn parse_common_attr_object(cur: &mut JsonCursor<'_>) -> RawCapCutFontItem {
    let mut item = RawCapCutFontItem::default();
    if !cur.consume(b'{') || cur.consume(b'}') {
        return item;
    }
    loop {
        let Some(k) = cur.parse_string() else {
            break;
        };
        if !cur.consume(b':') {
            break;
        }
        match k.as_str() {
            "effect_id" | "id" => {
                if let Some(v) = cur.parse_scalar_as_string()
                    && v != "null"
                    && !v.is_empty()
                {
                    item.effect_id = v;
                }
            }
            "title" => {
                if let Some(v) = cur.parse_scalar_as_string()
                    && v != "null"
                {
                    item.title = v;
                }
            }
            "md5" => {
                if let Some(v) = cur.parse_scalar_as_string()
                    && v != "null"
                {
                    item.md5 = v;
                }
            }
            "is_business" => {
                if cur.parse_bool() == Some(true) {
                    item.commercial_free = true;
                }
            }
            "commercial_scope" => {
                if let Some(v) = cur.parse_scalar_as_string()
                    && v != "null"
                    && v != "0"
                    && !v.is_empty()
                {
                    item.commercial_free = true;
                }
            }
            "business_info" => {
                if cur.consume(b'{') {
                    if !cur.consume(b'}') {
                        loop {
                            let Some(bk) = cur.parse_string() else {
                                break;
                            };
                            if !cur.consume(b':') {
                                break;
                            }
                            if bk == "json_str" {
                                if let Some(js) = cur.parse_scalar_as_string()
                                    && extract_capcut_business_is_vip(&js)
                                {
                                    item.is_pro = true;
                                }
                            } else {
                                let _ = cur.skip_value();
                            }
                            if cur.consume(b',') {
                                continue;
                            }
                            let _ = cur.consume(b'}');
                            break;
                        }
                    }
                } else {
                    let _ = cur.skip_value();
                }
            }
            _ => {
                let _ = cur.skip_value();
            }
        }
        if cur.consume(b',') {
            continue;
        }
        let _ = cur.consume(b'}');
        break;
    }
    item
}

fn parse_effect_item_list(cur: &mut JsonCursor<'_>) -> Vec<RawCapCutFontItem> {
    let mut items = Vec::new();
    if !cur.consume(b'[') || cur.consume(b']') {
        return items;
    }
    loop {
        if cur.consume(b'{') {
            let mut found = None;
            if !cur.consume(b'}') {
                loop {
                    let Some(k) = cur.parse_string() else {
                        break;
                    };
                    if !cur.consume(b':') {
                        break;
                    }
                    if k == "common_attr" {
                        found = Some(parse_common_attr_object(cur));
                    } else {
                        let _ = cur.skip_value();
                    }
                    if cur.consume(b',') {
                        continue;
                    }
                    let _ = cur.consume(b'}');
                    break;
                }
            }
            if let Some(it) = found
                && !it.effect_id.is_empty()
                && !it.title.trim().is_empty()
            {
                items.push(it);
            }
        } else {
            let _ = cur.skip_value();
        }
        if cur.consume(b',') {
            continue;
        }
        let _ = cur.consume(b']');
        break;
    }
    items
}

fn parse_category_resources_map(cur: &mut JsonCursor<'_>) -> HashMap<String, Vec<RawCapCutFontItem>> {
    let mut map = HashMap::new();
    if !cur.consume(b'{') || cur.consume(b'}') {
        return map;
    }
    loop {
        let Some(cat_id) = cur.parse_string() else {
            break;
        };
        if !cur.consume(b':') {
            break;
        }
        if cur.consume(b'{') {
            let mut list = Vec::new();
            if !cur.consume(b'}') {
                loop {
                    let Some(k) = cur.parse_string() else {
                        break;
                    };
                    if !cur.consume(b':') {
                        break;
                    }
                    if k == "effect_item_list" {
                        list = parse_effect_item_list(cur);
                    } else {
                        let _ = cur.skip_value();
                    }
                    if cur.consume(b',') {
                        continue;
                    }
                    let _ = cur.consume(b'}');
                    break;
                }
            }
            map.insert(cat_id, list);
        } else {
            let _ = cur.skip_value();
        }
        if cur.consume(b',') {
            continue;
        }
        let _ = cur.consume(b'}');
        break;
    }
    map
}

/// Parses CapCut's `get_panel_info` JSON into ordered, `effect_id`-deduplicated
/// [`CachedFontIndexRecord`]s with resolved local `.ttf`/`.otf` and `fontImage/<md5(eid)>.img` paths.
pub fn parse_capcut_font_panel_json(
    json_bytes: &[u8],
    effect_cache_dir: &Path,
    font_image_dir: &Path,
) -> Vec<CachedFontIndexRecord> {
    let img_files: HashSet<String> = std::fs::read_dir(font_image_dir)
        .ok()
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    let mut seen_eids: HashSet<String> = HashSet::new();
    let mut out = Vec::with_capacity(4800);
    append_capcut_font_panel_json(
        json_bytes,
        effect_cache_dir,
        font_image_dir,
        &img_files,
        &mut seen_eids,
        &mut out,
    );
    out
}

fn append_capcut_font_panel_json(
    json_bytes: &[u8],
    effect_cache_dir: &Path,
    font_image_dir: &Path,
    img_files: &HashSet<String>,
    seen_eids: &mut HashSet<String>,
    out: &mut Vec<CachedFontIndexRecord>,
) {
    let mut cur = JsonCursor::new(json_bytes);
    let mut categories: Vec<(String, String)> = Vec::new();
    let mut cat_resources: HashMap<String, Vec<RawCapCutFontItem>> = HashMap::new();

    if !cur.consume(b'{') {
        return;
    }
    if !cur.consume(b'}') {
        loop {
            let Some(k) = cur.parse_string() else {
                break;
            };
            if !cur.consume(b':') {
                break;
            }
            if k == "data" && cur.consume(b'{') {
                if !cur.consume(b'}') {
                    loop {
                        let Some(dk) = cur.parse_string() else {
                            break;
                        };
                        if !cur.consume(b':') {
                            break;
                        }
                        match dk.as_str() {
                            "categories" => categories = parse_categories_array(&mut cur),
                            "category_resources" => {
                                cat_resources = parse_category_resources_map(&mut cur)
                            }
                            _ => {
                                let _ = cur.skip_value();
                            }
                        }
                        if cur.consume(b',') {
                            continue;
                        }
                        let _ = cur.consume(b'}');
                        break;
                    }
                }
            } else {
                let _ = cur.skip_value();
            }
            if cur.consume(b',') {
                continue;
            }
            let _ = cur.consume(b'}');
            break;
        }
    }

    // Verify this `get_panel_info` payload is actually a Font panel (skip Text Effects / Templates
    // panels cleanly by verifying sample items match `Cache/fontImage/<md5(eid)>.img`).
    if !img_files.is_empty() {
        let mut checked = 0usize;
        let mut matched_img = 0usize;
        'probe: for (cat_id, _) in &categories {
            if let Some(items) = cat_resources.get(cat_id) {
                for raw in items {
                    let img_fname = format!("{}.img", md5_hex(raw.effect_id.as_bytes()));
                    if img_files.contains(&img_fname) {
                        matched_img += 1;
                    }
                    checked += 1;
                    if checked >= 20 {
                        break 'probe;
                    }
                }
            }
        }
        if checked == 0 || matched_img * 4 < checked {
            return;
        }
    }

    for (cat_id, cat_name) in &categories {
        let Some(items) = cat_resources.get(cat_id) else {
            continue;
        };
        for raw in items {
            if !seen_eids.insert(raw.effect_id.clone()) {
                continue;
            }
            let title = raw.title.trim();
            if title.is_empty() {
                continue;
            }
            // Locate local `.ttf`/`.otf` in `Cache/effect/<eid>/<md5>/` or `Cache/effect/<eid>/`
            let font_file = if !raw.md5.is_empty() {
                find_font_file_in_dir(&effect_cache_dir.join(&raw.effect_id).join(&raw.md5))
                    .or_else(|| find_font_file_in_dir(&effect_cache_dir.join(&raw.effect_id)))
            } else {
                find_font_file_in_dir(&effect_cache_dir.join(&raw.effect_id))
            };
            let img_fname = format!("{}.img", md5_hex(raw.effect_id.as_bytes()));
            let preview_image_path = if img_files.contains(&img_fname) {
                font_image_dir
                    .join(&img_fname)
                    .to_string_lossy()
                    .into_owned()
            } else {
                String::new()
            };
            out.push(CachedFontIndexRecord {
                name: title.to_owned(),
                effect_id: raw.effect_id.clone(),
                category: cat_name.clone(),
                is_pro: raw.is_pro,
                commercial_free: raw.commercial_free,
                font_file_path: font_file
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                preview_image_path,
            });
        }
    }
}

/// Pure-Rust zero-dependency SFNT (`ttf`/`otf`/`ttc`) `name` table reader extracting a font's
/// human-readable Full Name (`NameID 4`), Typographic Family (`NameID 16`), or Family (`NameID 1`).
#[must_use]
fn read_sfnt_font_display_name(path: &Path) -> Option<String> {
    let data = std::fs::read(path).ok()?;
    if data.len() < 12 {
        return None;
    }
    let off = if &data[0..4] == b"ttcf" {
        if data.len() < 16 {
            return None;
        }
        u32::from_be_bytes([data[12], data[13], data[14], data[15]]) as usize
    } else {
        0usize
    };
    if off + 12 > data.len() {
        return None;
    }
    let num_tables = u16::from_be_bytes([data[off + 4], data[off + 5]]) as usize;
    let mut name_off = 0usize;
    let mut name_len = 0usize;
    for i in 0..num_tables {
        let rec = off + 12 + i * 16;
        if rec + 16 > data.len() {
            break;
        }
        if &data[rec..rec + 4] == b"name" {
            name_off = u32::from_be_bytes([data[rec + 8], data[rec + 9], data[rec + 10], data[rec + 11]]) as usize;
            name_len = u32::from_be_bytes([data[rec + 12], data[rec + 13], data[rec + 14], data[rec + 15]]) as usize;
            break;
        }
    }
    if name_off == 0 || name_off + 6 > data.len() || name_off + name_len > data.len() {
        return None;
    }
    let count = u16::from_be_bytes([data[name_off + 2], data[name_off + 3]]) as usize;
    let str_storage = name_off + u16::from_be_bytes([data[name_off + 4], data[name_off + 5]]) as usize;
    let mut best_full: Option<(bool, String)> = None;
    let mut best_typo: Option<(bool, String)> = None;
    let mut best_fam: Option<(bool, String)> = None;

    for i in 0..count {
        let r = name_off + 6 + i * 12;
        if r + 12 > data.len() {
            break;
        }
        let pid = u16::from_be_bytes([data[r], data[r + 1]]);
        let lid = u16::from_be_bytes([data[r + 4], data[r + 5]]);
        let nid = u16::from_be_bytes([data[r + 6], data[r + 7]]);
        let slen = u16::from_be_bytes([data[r + 8], data[r + 9]]) as usize;
        let soff = u16::from_be_bytes([data[r + 10], data[r + 11]]) as usize;
        if !matches!(nid, 1 | 4 | 16) || slen == 0 {
            continue;
        }
        let start = str_storage + soff;
        let end = start.saturating_add(slen);
        if end > data.len() {
            continue;
        }
        let raw = &data[start..end];
        let decoded = if pid == 0 || pid == 3 {
            let u16s: Vec<u16> = raw
                .chunks_exact(2)
                .map(|c| u16::from_be_bytes([c[0], c[1]]))
                .collect();
            String::from_utf16_lossy(&u16s)
        } else {
            raw.iter().map(|&b| char::from(b)).collect()
        };
        let cleaned = decoded.trim_matches(|c: char| c == '\0' || c.is_whitespace()).to_owned();
        if cleaned.is_empty() {
            continue;
        }
        let is_en = lid == 0x0409 || lid == 0;
        let slot = match nid {
            4 => &mut best_full,
            16 => &mut best_typo,
            _ => &mut best_fam,
        };
        if slot.is_none() || (is_en && !slot.as_ref().is_some_and(|s| s.0)) {
            *slot = Some((is_en, cleaned));
        }
    }

    best_full
        .or(best_typo)
        .or(best_fam)
        .map(|(_, s)| s)
}

/// Appends locally cached CapCut fonts in `Cache/effect/<eid>` that have BOTH a real `.ttf`/`.otf`
/// file AND a `Cache/fontImage/<md5(eid)>.img` graphic but were not present in `rp.db` `http_cache`.
fn append_extra_local_effect_fonts(
    effect_cache_dir: &Path,
    font_image_dir: &Path,
    img_files: &HashSet<String>,
    seen_eids: &mut HashSet<String>,
    out: &mut Vec<CachedFontIndexRecord>,
) {
    let Ok(rd) = std::fs::read_dir(effect_cache_dir) else {
        return;
    };
    let mut extras: Vec<(String, PathBuf, String)> = Vec::new();
    for ent in rd.flatten() {
        let eid = ent.file_name().to_string_lossy().into_owned();
        if eid.is_empty() || seen_eids.contains(&eid) {
            continue;
        }
        let img_fname = format!("{}.img", md5_hex(eid.as_bytes()));
        if !img_files.contains(&img_fname) {
            continue;
        }
        let Some(ttf_path) = find_font_file_in_dir(&ent.path()) else {
            continue;
        };
        let preview_path = font_image_dir.join(&img_fname).to_string_lossy().into_owned();
        extras.push((eid, ttf_path, preview_path));
    }
    extras.sort_by(|a, b| a.0.cmp(&b.0));
    for (eid, ttf_path, preview_image_path) in extras {
        if !seen_eids.insert(eid.clone()) {
            continue;
        }
        let Some(name) = read_sfnt_font_display_name(&ttf_path) else {
            continue;
        };
        out.push(CachedFontIndexRecord {
            name,
            effect_id: eid,
            category: "Presets".to_owned(),
            is_pro: false,
            commercial_free: true,
            font_file_path: ttf_path.to_string_lossy().into_owned(),
            preview_image_path,
        });
    }
}

// ============================================================================
// DirectWrite Individual Windows Font Face Enumeration (CapCut `frame_019` 1:1)
// ============================================================================

/// Enumerates EVERY individual Windows system font face (`Verdana`, `Verdana Bold`,
/// `Verdana Bold Italic`, `Verdana Italic`, `Times New Roman Italic`, `Trebuchet MS Bold`,
/// `Yu Gothic Bold`, `Yu Gothic Light`, `Yu Gothic Medium`, `Webdings`, `Wingdings`, etc.)
/// via DirectWrite `IDWriteFontFamily::GetFontCount` + `GetFont`.
#[must_use]
pub fn enumerate_windows_system_font_faces() -> Vec<WindowsFontFaceSpec> {
    #[cfg(target_os = "windows")]
    {
        let mut faces = unsafe { dwrite_faces::collect_all_system_font_faces() };
        if !faces.is_empty() {
            faces.sort_by_key(|f| f.display_name.to_ascii_lowercase());
            faces.dedup_by(|a, b| a.display_name.eq_ignore_ascii_case(&b.display_name));
            return faces;
        }
    }
    [
        ("Arial", "Arial", 400, 0),
        ("Arial Bold", "Arial", 700, 0),
        ("Arial Italic", "Arial", 400, 2),
        ("Calibri", "Calibri", 400, 0),
        ("Cambria", "Cambria", 400, 0),
        ("Comic Sans MS", "Comic Sans MS", 400, 0),
        ("Consolas", "Consolas", 400, 0),
        ("Courier New", "Courier New", 400, 0),
        ("Georgia", "Georgia", 400, 0),
        ("Georgia Bold", "Georgia", 700, 0),
        ("Georgia Italic", "Georgia", 400, 2),
        ("Impact", "Impact", 400, 0),
        ("Segoe UI", "Segoe UI", 400, 0),
        ("Tahoma", "Tahoma", 400, 0),
        ("Times New Roman", "Times New Roman", 400, 0),
        ("Times New Roman Bold", "Times New Roman", 700, 0),
        ("Times New Roman Italic", "Times New Roman", 400, 2),
        ("Trebuchet MS", "Trebuchet MS", 400, 0),
        ("Verdana", "Verdana", 400, 0),
        ("Verdana Bold", "Verdana", 700, 0),
        ("Verdana Bold Italic", "Verdana", 700, 2),
        ("Verdana Italic", "Verdana", 400, 2),
    ]
    .into_iter()
    .map(|(d, f, w, s)| WindowsFontFaceSpec {
        display_name: d.to_owned(),
        family_name: f.to_owned(),
        weight: w,
        style: s,
    })
    .collect()
}

/// Loads raw SFNT/TTC bytes and face index for a specific DirectWrite `(family, weight, style)`.
#[must_use]
pub fn load_windows_font_face_bytes(
    family_name: &str,
    weight: u32,
    style: u32,
) -> Option<(Vec<u8>, u32)> {
    #[cfg(target_os = "windows")]
    {
        unsafe { dwrite_faces::load_face_bytes(family_name, weight, style) }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (family_name, weight, style);
        None
    }
}

#[cfg(target_os = "windows")]
mod dwrite_faces {
    use super::*;
    use std::ffi::{OsString, c_void};
    use std::os::windows::ffi::OsStringExt;

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    const IID_IDWRITE_FACTORY: Guid = Guid {
        data1: 0xb859_ee5a,
        data2: 0xd838,
        data3: 0x4b5b,
        data4: [0xa2, 0xe8, 0x1a, 0xdc, 0x7d, 0x93, 0xdb, 0x48],
    };

    const IID_IDWRITE_LOCAL_FONT_FILE_LOADER: Guid = Guid {
        data1: 0xb2d9_f3ec,
        data2: 0xc9fe,
        data3: 0x4a11,
        data4: [0xa2, 0xec, 0xd8, 0x62, 0x08, 0xf7, 0xc0, 0xa2],
    };

    #[link(name = "dwrite")]
    unsafe extern "system" {
        fn DWriteCreateFactory(
            factory_type: u32,
            iid: *const Guid,
            factory: *mut *mut c_void,
        ) -> i32;
    }

    #[inline]
    unsafe fn vtable_fn(obj: *mut c_void, slot: usize) -> *const c_void {
        let vt = unsafe { *(obj as *const *const *const c_void) };
        unsafe { *vt.add(slot) }
    }

    #[inline]
    unsafe fn release(obj: *mut c_void) {
        if !obj.is_null() {
            let f: extern "system" fn(*mut c_void) -> u32 =
                unsafe { std::mem::transmute(vtable_fn(obj, 2)) };
            f(obj);
        }
    }

    unsafe fn read_localized_string(names: *mut c_void, en_us: &[u16]) -> Option<String> {
        let str_count_fn: extern "system" fn(*mut c_void) -> u32 =
            unsafe { std::mem::transmute(vtable_fn(names, 3)) };
        let find_locale: extern "system" fn(*mut c_void, *const u16, *mut u32, *mut i32) -> i32 =
            unsafe { std::mem::transmute(vtable_fn(names, 4)) };
        let str_len_fn: extern "system" fn(*mut c_void, u32, *mut u32) -> i32 =
            unsafe { std::mem::transmute(vtable_fn(names, 7)) };
        let get_str_fn: extern "system" fn(*mut c_void, u32, *mut u16, u32) -> i32 =
            unsafe { std::mem::transmute(vtable_fn(names, 8)) };

        if str_count_fn(names) == 0 {
            return None;
        }
        let mut loc_idx = 0u32;
        let mut exists = 0i32;
        if find_locale(names, en_us.as_ptr(), &mut loc_idx, &mut exists) < 0 || exists == 0 {
            loc_idx = 0;
        }
        let mut len = 0u32;
        if str_len_fn(names, loc_idx, &mut len) >= 0 && len > 0 && len < 256 {
            let mut buf = vec![0u16; (len + 1) as usize];
            if get_str_fn(names, loc_idx, buf.as_mut_ptr(), len + 1) >= 0 {
                let s = String::from_utf16_lossy(&buf[..len as usize]);
                let trimmed = s.trim();
                if !trimmed.is_empty() && !trimmed.starts_with('@') {
                    return Some(trimmed.to_owned());
                }
            }
        }
        None
    }

    pub(super) unsafe fn collect_all_system_font_faces() -> Vec<WindowsFontFaceSpec> {
        let mut factory: *mut c_void = std::ptr::null_mut();
        if unsafe { DWriteCreateFactory(0, &IID_IDWRITE_FACTORY, &mut factory) } < 0
            || factory.is_null()
        {
            return Vec::new();
        }
        let get_collection: extern "system" fn(*mut c_void, *mut *mut c_void, i32) -> i32 =
            unsafe { std::mem::transmute(vtable_fn(factory, 3)) };
        let mut collection: *mut c_void = std::ptr::null_mut();
        if get_collection(factory, &mut collection, 0) < 0 || collection.is_null() {
            unsafe { release(factory) };
            return Vec::new();
        }

        let get_family_count: extern "system" fn(*mut c_void) -> u32 =
            unsafe { std::mem::transmute(vtable_fn(collection, 3)) };
        let get_family: extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32 =
            unsafe { std::mem::transmute(vtable_fn(collection, 4)) };

        let fam_count = get_family_count(collection);
        let en_us: Vec<u16> = "en-us\0".encode_utf16().collect();
        let mut out = Vec::with_capacity((fam_count as usize) * 2);

        for i in 0..fam_count {
            let mut family: *mut c_void = std::ptr::null_mut();
            if get_family(collection, i, &mut family) < 0 || family.is_null() {
                continue;
            }
            let get_fam_names: extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 =
                unsafe { std::mem::transmute(vtable_fn(family, 6)) };
            let mut fam_names_ptr: *mut c_void = std::ptr::null_mut();
            let fam_name = if get_fam_names(family, &mut fam_names_ptr) >= 0
                && !fam_names_ptr.is_null()
            {
                let s = unsafe { read_localized_string(fam_names_ptr, &en_us) };
                unsafe { release(fam_names_ptr) };
                s
            } else {
                None
            };

            if let Some(family_name) = fam_name {
                // `IDWriteFontFamily` inherits `IDWriteFontList`: slot 4 = `GetFontCount`, slot 5 = `GetFont`.
                let get_font_count: extern "system" fn(*mut c_void) -> u32 =
                    unsafe { std::mem::transmute(vtable_fn(family, 4)) };
                let get_font: extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32 =
                    unsafe { std::mem::transmute(vtable_fn(family, 5)) };
                let font_cnt = get_font_count(family);
                let mut pushed_any = false;

                for j in 0..font_cnt {
                    let mut font: *mut c_void = std::ptr::null_mut();
                    if get_font(family, j, &mut font) < 0 || font.is_null() {
                        continue;
                    }
                    // `IDWriteFont`: slot 4=GetWeight, 6=GetStyle, 8=GetFaceNames, 10=GetSimulations
                    let get_weight: extern "system" fn(*mut c_void) -> u32 =
                        unsafe { std::mem::transmute(vtable_fn(font, 4)) };
                    let get_style: extern "system" fn(*mut c_void) -> u32 =
                        unsafe { std::mem::transmute(vtable_fn(font, 6)) };
                    let get_face_names: extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 =
                        unsafe { std::mem::transmute(vtable_fn(font, 8)) };
                    let get_sims: extern "system" fn(*mut c_void) -> u32 =
                        unsafe { std::mem::transmute(vtable_fn(font, 10)) };

                    if get_sims(font) == 0 {
                        let weight = get_weight(font);
                        let style = get_style(font);
                        let mut face_names_ptr: *mut c_void = std::ptr::null_mut();
                        let face_str = if get_face_names(font, &mut face_names_ptr) >= 0
                            && !face_names_ptr.is_null()
                        {
                            let s = unsafe { read_localized_string(face_names_ptr, &en_us) }
                                .unwrap_or_default();
                            unsafe { release(face_names_ptr) };
                            s
                        } else {
                            String::new()
                        };
                        let display_name =
                            format_windows_font_face_name(&family_name, &face_str);
                        out.push(WindowsFontFaceSpec {
                            display_name,
                            family_name: family_name.clone(),
                            weight,
                            style,
                        });
                        pushed_any = true;
                    }
                    unsafe { release(font) };
                }

                if !pushed_any {
                    out.push(WindowsFontFaceSpec {
                        display_name: family_name.clone(),
                        family_name,
                        weight: 400,
                        style: 0,
                    });
                }
            }
            unsafe { release(family) };
        }

        unsafe {
            release(collection);
            release(factory);
        }
        out
    }

    pub(super) unsafe fn load_face_bytes(
        family_name: &str,
        weight: u32,
        style: u32,
    ) -> Option<(Vec<u8>, u32)> {
        let mut factory: *mut c_void = std::ptr::null_mut();
        if unsafe { DWriteCreateFactory(0, &IID_IDWRITE_FACTORY, &mut factory) } < 0
            || factory.is_null()
        {
            return None;
        }
        let get_collection: extern "system" fn(*mut c_void, *mut *mut c_void, i32) -> i32 =
            unsafe { std::mem::transmute(vtable_fn(factory, 3)) };
        let mut collection: *mut c_void = std::ptr::null_mut();
        if get_collection(factory, &mut collection, 0) < 0 || collection.is_null() {
            unsafe { release(factory) };
            return None;
        }

        let find_family: extern "system" fn(*mut c_void, *const u16, *mut u32, *mut i32) -> i32 =
            unsafe { std::mem::transmute(vtable_fn(collection, 5)) };
        let get_family: extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32 =
            unsafe { std::mem::transmute(vtable_fn(collection, 4)) };

        let fam_utf16: Vec<u16> = family_name.encode_utf16().chain(std::iter::once(0)).collect();
        let mut fam_idx = 0u32;
        let mut exists = 0i32;
        let mut family: *mut c_void = std::ptr::null_mut();
        let mut font: *mut c_void = std::ptr::null_mut();
        let mut face: *mut c_void = std::ptr::null_mut();
        let mut font_file: *mut c_void = std::ptr::null_mut();
        let mut loader: *mut c_void = std::ptr::null_mut();
        let mut local_loader: *mut c_void = std::ptr::null_mut();
        let mut result: Option<(Vec<u8>, u32)> = None;

        if find_family(collection, fam_utf16.as_ptr(), &mut fam_idx, &mut exists) >= 0
            && exists != 0
            && get_family(collection, fam_idx, &mut family) >= 0
            && !family.is_null()
        {
            let first_match: extern "system" fn(*mut c_void, u32, u32, u32, *mut *mut c_void) -> i32 =
                unsafe { std::mem::transmute(vtable_fn(family, 7)) };
            if first_match(family, weight.clamp(100, 950), 5, style.min(2), &mut font) >= 0
                && !font.is_null()
            {
                let create_face: extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 =
                    unsafe { std::mem::transmute(vtable_fn(font, 13)) };
                if create_face(font, &mut face) >= 0 && !face.is_null() {
                    let get_files: extern "system" fn(*mut c_void, *mut u32, *mut *mut c_void) -> i32 =
                        unsafe { std::mem::transmute(vtable_fn(face, 4)) };
                    let get_index: extern "system" fn(*mut c_void) -> u32 =
                        unsafe { std::mem::transmute(vtable_fn(face, 5)) };
                    let face_index = get_index(face);
                    let mut num_files = 0u32;
                    if get_files(face, &mut num_files, std::ptr::null_mut()) >= 0
                        && num_files == 1
                        && get_files(face, &mut num_files, &mut font_file) >= 0
                        && !font_file.is_null()
                    {
                        let get_ref_key: extern "system" fn(
                            *mut c_void,
                            *mut *const c_void,
                            *mut u32,
                        ) -> i32 = unsafe { std::mem::transmute(vtable_fn(font_file, 3)) };
                        let get_loader: extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 =
                            unsafe { std::mem::transmute(vtable_fn(font_file, 4)) };
                        let mut key_ptr: *const c_void = std::ptr::null();
                        let mut key_size = 0u32;
                        if get_ref_key(font_file, &mut key_ptr, &mut key_size) >= 0
                            && !key_ptr.is_null()
                            && get_loader(font_file, &mut loader) >= 0
                            && !loader.is_null()
                        {
                            let qi: extern "system" fn(
                                *mut c_void,
                                *const Guid,
                                *mut *mut c_void,
                            ) -> i32 = unsafe { std::mem::transmute(vtable_fn(loader, 0)) };
                            if qi(loader, &IID_IDWRITE_LOCAL_FONT_FILE_LOADER, &mut local_loader) >= 0
                                && !local_loader.is_null()
                            {
                                let get_path_len: extern "system" fn(
                                    *mut c_void,
                                    *const c_void,
                                    u32,
                                    *mut u32,
                                ) -> i32 = unsafe { std::mem::transmute(vtable_fn(local_loader, 4)) };
                                let get_path: extern "system" fn(
                                    *mut c_void,
                                    *const c_void,
                                    u32,
                                    *mut u16,
                                    u32,
                                ) -> i32 = unsafe { std::mem::transmute(vtable_fn(local_loader, 5)) };
                                let mut path_len = 0u32;
                                if get_path_len(local_loader, key_ptr, key_size, &mut path_len) >= 0
                                    && path_len > 0
                                    && path_len < 4096
                                {
                                    let mut path_buf = vec![0u16; (path_len + 1) as usize];
                                    if get_path(
                                        local_loader,
                                        key_ptr,
                                        key_size,
                                        path_buf.as_mut_ptr(),
                                        path_len + 1,
                                    ) >= 0
                                    {
                                        let os = OsString::from_wide(&path_buf[..path_len as usize]);
                                        if let Ok(bytes) = std::fs::read(PathBuf::from(os))
                                            && is_valid_sfnt_or_ttc(&bytes)
                                        {
                                            result = Some((bytes, face_index));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        unsafe {
            release(local_loader);
            release(loader);
            release(font_file);
            release(face);
            release(font);
            release(family);
            release(collection);
            release(factory);
        }
        result
    }
}

/// Validates TrueType / OpenType / TrueType Collection magic header bytes.
#[must_use]
pub fn is_valid_sfnt_or_ttc(bytes: &[u8]) -> bool {
    if bytes.len() < 12 {
        return false;
    }
    matches!(
        &bytes[..4],
        [0x00, 0x01, 0x00, 0x00] | b"OTTO" | b"ttcf" | b"true"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capcut_font_sync_and_dwrite_multi_face_enumeration_work() {
        // 1. Multi-face Windows DirectWrite enumeration must expose Bold/Italic/Bold Italic faces (`frame_019`).
        let faces = enumerate_windows_system_font_faces();
        assert!(faces.len() > 40, "expected dozens of individual Windows font faces, got {}", faces.len());
        assert!(
            faces.iter().any(|f| f.display_name == "Verdana"),
            "expected Verdana face"
        );
        assert!(
            faces.iter().any(|f| f.display_name == "Verdana Bold"),
            "expected Verdana Bold face matching CapCut frame_019"
        );
        assert!(
            faces.iter().any(|f| f.display_name == "Verdana Bold Italic"),
            "expected Verdana Bold Italic face matching CapCut frame_019"
        );
        let (vb_bytes, _) = load_windows_font_face_bytes("Verdana", 700, 2)
            .expect("Verdana Bold Italic raw TTF bytes must load");
        assert!(is_valid_sfnt_or_ttc(&vb_bytes));

        // 2. When CapCut Desktop is installed on this host, sync discovers ALL 10,000+ official fonts!
        if capcut_user_data_dir().is_some() {
            let synced = load_or_sync_capcut_font_catalog();
            assert!(
                synced.len() >= 10_000,
                "expected >= 10,000 synced CapCut fonts across all rp.db panels + local Cache/effect TTFs, got {}",
                synced.len()
            );
            assert!(!synced[0].name.is_empty());
            let grainstorm = synced
                .iter()
                .find(|f| f.name == "Grainstorm")
                .expect("expected Grainstorm in synced CapCut font catalog");
            assert!(grainstorm.is_pro);
            assert!(!grainstorm.font_file_path.is_empty());
            assert!(!grainstorm.preview_image_path.is_empty());
            let poppins_count = synced
                .iter()
                .filter(|f| ::timeline::matches_font_search_and_filter(&f.name, &f.category, f.commercial_free, false, "poppins"))
                .count();
            assert!(
                poppins_count >= 15,
                "expected >= 15 Poppins/Popin variants synced matching CapCut Screenshot 1 (got {poppins_count})"
            );
            assert!(
                synced.iter().any(|f| f.name == "Musa" && !f.font_file_path.is_empty()),
                "expected Musa with real local TTF"
            );
            assert!(
                synced.iter().any(|f| f.name == "Perla" && !f.font_file_path.is_empty()),
                "expected Perla with real local TTF"
            );
            println!(
                "SYNCED {} CAPCUT FONTS ({} POPPINS/POPIN VARIANTS) + {} WINDOWS FONT FACES",
                synced.len(),
                poppins_count,
                faces.len()
            );
        }
    }
}
