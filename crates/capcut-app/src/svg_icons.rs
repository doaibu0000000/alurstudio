//! Pure-Rust supersampled SVG path rasterizer for CapCut-identical sidebar icons
//! (both unselected/normal and selected/active variants measured live via REA Frida).
//! Rasterizes 1:1 to physical display pixels (`16 × pixels_per_point`) from a `128×128`
//! subpixel grid with dark-mode `2*a - a²` coverage lift so thin `1.32px` strokes match
//! CapCut's crisp, bright rendering without bilinear downscale blur.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

use eframe::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions};

const ICON_CACHE_MAGIC: &[u8; 8] = b"ALURICN1";
const ICON_CACHE_VERSION: u32 = 1;
const ICON_CACHE_HEADER_LEN: usize = 40;
const ICON_CACHE_MAX_BYTES: usize = 32 * 1024 * 1024;
static ICON_CACHE_TMP_SEQ: AtomicU64 = AtomicU64::new(1);

/// Deterministic FNV-1a 64-bit specification hasher used to version and auto-invalidate the
/// binary SSD icon cache whenever any SVG path, color, dimension, or DPI scale changes.
pub(crate) struct IconSpecHasher(u64);

impl IconSpecHasher {
    pub(crate) const fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    #[inline]
    pub(crate) fn bytes(&mut self, data: &[u8]) {
        for &b in data {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }

    #[inline]
    pub(crate) fn u8(&mut self, v: u8) {
        self.bytes(&[v]);
    }

    #[inline]
    pub(crate) fn u32(&mut self, v: u32) {
        self.bytes(&v.to_le_bytes());
    }

    #[inline]
    pub(crate) fn f32(&mut self, v: f32) {
        self.bytes(&v.to_bits().to_le_bytes());
    }

    #[inline]
    pub(crate) fn str(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.bytes(s.as_bytes());
    }

    pub(crate) fn draw_ops(&mut self, ops: &[DrawOp]) {
        self.u32(ops.len() as u32);
        for op in ops {
            match *op {
                DrawOp::FillEvenOdd { path, color } => {
                    self.u8(1);
                    self.str(path);
                    self.bytes(&color.to_array());
                }
                DrawOp::FillNonZero { path, color } => {
                    self.u8(2);
                    self.str(path);
                    self.bytes(&color.to_array());
                }
                DrawOp::FillMultiLinearGradient {
                    path,
                    x0,
                    y0,
                    x1,
                    y1,
                    stops,
                } => {
                    self.u8(3);
                    self.str(path);
                    self.f32(x0);
                    self.f32(y0);
                    self.f32(x1);
                    self.f32(y1);
                    self.u32(stops.len() as u32);
                    for &(t, rgba) in stops {
                        self.f32(t);
                        self.bytes(&rgba);
                    }
                }
                DrawOp::Stroke { path, width, color } => {
                    self.u8(4);
                    self.str(path);
                    self.f32(width);
                    self.bytes(&color.to_array());
                }
                DrawOp::Ellipse {
                    cx,
                    cy,
                    rx,
                    ry,
                    color,
                } => {
                    self.u8(5);
                    self.f32(cx);
                    self.f32(cy);
                    self.f32(rx);
                    self.f32(ry);
                    self.bytes(&color.to_array());
                }
            }
        }
    }

    #[inline]
    pub(crate) const fn finish(self) -> u64 {
        self.0
    }
}

fn fnv1a_64_bytes(data: &[u8]) -> u64 {
    let mut h = IconSpecHasher::new();
    h.bytes(data);
    h.finish()
}

pub(crate) struct CachedIconPack {
    pub(crate) images: Vec<ColorImage>,
    pub(crate) cursors: Vec<egui::CustomCursorImage>,
}

/// Returns the SSD binary icon cache path for `(kind, scale_key, spec_hash)`.
/// Disabled under `#[cfg(test)]` so unit tests never touch user profile directories.
pub(crate) fn icon_cache_path(kind: &str, scale_key: u32, spec_hash: u64) -> Option<PathBuf> {
    #[cfg(test)]
    {
        let _ = (kind, scale_key, spec_hash);
        None
    }
    #[cfg(not(test))]
    {
        let base = std::env::var_os("LOCALAPPDATA")?;
        let mut dir = PathBuf::from(base);
        dir.push("AlurStudio");
        dir.push("User Data");
        dir.push("Cache");
        dir.push("IconCache");
        dir.push(format!(
            "{kind}_v{ICON_CACHE_VERSION}_{scale_key}_{spec_hash:016x}.bin"
        ));
        Some(dir)
    }
}

/// Loads and strictly verifies a binary icon cache file. Returns `None` on any mismatch,
/// truncation, corruption, or I/O failure so callers fall back seamlessly to rasterization.
pub(crate) fn load_icon_cache_from_path(
    path: &Path,
    expected_scale: u32,
    expected_hash: u64,
    expected_image_dims: &[(usize, usize)],
    expected_cursor_count: usize,
) -> Option<CachedIconPack> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() < ICON_CACHE_HEADER_LEN || bytes.len() > ICON_CACHE_MAX_BYTES {
        return None;
    }
    if &bytes[0..8] != ICON_CACHE_MAGIC {
        return None;
    }
    let version = u32::from_le_bytes(bytes[8..12].try_into().ok()?);
    let scale_key = u32::from_le_bytes(bytes[12..16].try_into().ok()?);
    let spec_hash = u64::from_le_bytes(bytes[16..24].try_into().ok()?);
    let img_count = u32::from_le_bytes(bytes[24..28].try_into().ok()?) as usize;
    let cur_count = u32::from_le_bytes(bytes[28..32].try_into().ok()?) as usize;
    let expected_checksum = u64::from_le_bytes(bytes[32..40].try_into().ok()?);

    if version != ICON_CACHE_VERSION
        || scale_key != expected_scale
        || spec_hash != expected_hash
        || img_count != expected_image_dims.len()
        || cur_count != expected_cursor_count
    {
        return None;
    }
    if fnv1a_64_bytes(&bytes[ICON_CACHE_HEADER_LEN..]) != expected_checksum {
        return None;
    }

    let mut off = ICON_CACHE_HEADER_LEN;
    let mut images = Vec::with_capacity(img_count);
    for &(exp_w, exp_h) in expected_image_dims {
        if off + 8 > bytes.len() {
            return None;
        }
        let w = u32::from_le_bytes(bytes[off..off + 4].try_into().ok()?) as usize;
        let h = u32::from_le_bytes(bytes[off + 4..off + 8].try_into().ok()?) as usize;
        off += 8;
        if w != exp_w || h != exp_h || w == 0 || h == 0 || w > 1024 || h > 1024 {
            return None;
        }
        let px_bytes = w.checked_mul(h)?.checked_mul(4)?;
        if off.checked_add(px_bytes)? > bytes.len() {
            return None;
        }
        let raw = &bytes[off..off + px_bytes];
        off += px_bytes;
        let mut pixels = Vec::with_capacity(w * h);
        for px in raw.chunks_exact(4) {
            pixels.push(Color32::from_rgba_premultiplied(px[0], px[1], px[2], px[3]));
        }
        images.push(ColorImage::new([w, h], pixels));
    }

    let mut cursors = Vec::with_capacity(cur_count);
    for _ in 0..cur_count {
        if off + 8 > bytes.len() {
            return None;
        }
        let w = u16::from_le_bytes(bytes[off..off + 2].try_into().ok()?);
        let h = u16::from_le_bytes(bytes[off + 2..off + 4].try_into().ok()?);
        let hot_x = u16::from_le_bytes(bytes[off + 4..off + 6].try_into().ok()?);
        let hot_y = u16::from_le_bytes(bytes[off + 6..off + 8].try_into().ok()?);
        off += 8;
        if w == 0 || h == 0 || w > 128 || h > 128 || hot_x >= w || hot_y >= h {
            return None;
        }
        let px_bytes = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
        if off.checked_add(px_bytes)? > bytes.len() {
            return None;
        }
        let rgba: Arc<[u8]> = Arc::from(&bytes[off..off + px_bytes]);
        off += px_bytes;
        cursors.push(egui::CustomCursorImage {
            rgba,
            size: [w, h],
            hotspot: [hot_x, hot_y],
        });
    }

    if off != bytes.len() {
        return None;
    }
    Some(CachedIconPack { images, cursors })
}

/// Serializes premultiplied `ColorImage`s and straight-RGBA `CustomCursorImage`s into the
/// versioned checksummed binary icon cache format.
pub(crate) fn serialize_icon_cache(
    scale_key: u32,
    spec_hash: u64,
    images: &[&ColorImage],
    cursors: &[&egui::CustomCursorImage],
) -> Vec<u8> {
    let payload_est: usize = images
        .iter()
        .map(|img| 8 + img.pixels().len() * 4)
        .sum::<usize>()
        + cursors
            .iter()
            .map(|c| 8 + c.rgba.len())
            .sum::<usize>();
    let mut buf = Vec::with_capacity(ICON_CACHE_HEADER_LEN + payload_est);
    buf.resize(ICON_CACHE_HEADER_LEN, 0);

    for img in images {
        let [w, h] = img.resolution();
        buf.extend_from_slice(&(w as u32).to_le_bytes());
        buf.extend_from_slice(&(h as u32).to_le_bytes());
        for px in img.pixels() {
            buf.extend_from_slice(&px.to_array());
        }
    }
    for cur in cursors {
        buf.extend_from_slice(&cur.size[0].to_le_bytes());
        buf.extend_from_slice(&cur.size[1].to_le_bytes());
        buf.extend_from_slice(&cur.hotspot[0].to_le_bytes());
        buf.extend_from_slice(&cur.hotspot[1].to_le_bytes());
        buf.extend_from_slice(&cur.rgba);
    }

    let checksum = fnv1a_64_bytes(&buf[ICON_CACHE_HEADER_LEN..]);
    buf[0..8].copy_from_slice(ICON_CACHE_MAGIC);
    buf[8..12].copy_from_slice(&ICON_CACHE_VERSION.to_le_bytes());
    buf[12..16].copy_from_slice(&scale_key.to_le_bytes());
    buf[16..24].copy_from_slice(&spec_hash.to_le_bytes());
    buf[24..28].copy_from_slice(&(images.len() as u32).to_le_bytes());
    buf[28..32].copy_from_slice(&(cursors.len() as u32).to_le_bytes());
    buf[32..40].copy_from_slice(&checksum.to_le_bytes());
    buf
}

/// Atomically writes serialized icon cache bytes to `path` and prunes older hash versions of the
/// same `kind_prefix` in the same cache directory.
pub(crate) fn save_icon_cache_bytes_to_path(path: &Path, kind_prefix: &str, bytes: &[u8]) {
    let Some(parent) = path.parent() else {
        return;
    };
    if std::fs::create_dir_all(parent).is_err() {
        return;
    }
    let pid = std::process::id();
    let seq = ICON_CACHE_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_name = format!(
        "{}.tmp.{pid}.{seq}",
        path.file_name().and_then(|s| s.to_str()).unwrap_or("icon_cache")
    );
    let tmp_path = parent.join(tmp_name);
    if std::fs::write(&tmp_path, bytes).is_err() {
        let _ = std::fs::remove_file(&tmp_path);
        return;
    }
    if std::fs::rename(&tmp_path, path).is_err() {
        let _ = std::fs::remove_file(path);
        if std::fs::rename(&tmp_path, path).is_err() {
            let _ = std::fs::remove_file(&tmp_path);
            return;
        }
    }
    if let (Some(keep_name), Ok(entries)) = (path.file_name(), std::fs::read_dir(parent)) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            if name == keep_name {
                continue;
            }
            if let Some(s) = name.to_str()
                && s.starts_with(kind_prefix)
                && s.ends_with(".bin")
            {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

/// Spawns a detached background write-back of serialized icon cache bytes (no-op in tests).
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn spawn_save_icon_cache(
    kind: &'static str,
    scale_key: u32,
    spec_hash: u64,
    bytes: Vec<u8>,
) {
    let Some(path) = icon_cache_path(kind, scale_key, spec_hash) else {
        return;
    };
    let kind_prefix = format!("{kind}_v{ICON_CACHE_VERSION}_{scale_key}_");
    let _ = std::thread::Builder::new()
        .name(format!("alur-{kind}-cache-save"))
        .spawn(move || {
            save_icon_cache_bytes_to_path(&path, &kind_prefix, &bytes);
        });
}

/// Pre-rasterized physical-pixel (`16 × pixels_per_point`) sidebar icon textures.
pub struct SidebarIconTextures {
    raster_size: usize,
    pub home_normal: TextureHandle,
    pub home_selected: TextureHandle,
    pub templates_normal: TextureHandle,
    pub templates_selected: TextureHandle,
    pub video_studio_normal: TextureHandle,
    pub video_studio_selected: TextureHandle,
    pub design_studio_normal: TextureHandle,
    pub design_studio_selected: TextureHandle,
    pub more_tools_normal: TextureHandle,
    #[allow(dead_code)]
    pub more_tools_selected: TextureHandle,
    pub create_with_ai: TextureHandle,
    pub marketing_tools: TextureHandle,
    pub library_normal: TextureHandle,
    pub library_selected: TextureHandle,
    pub pro_diamond: TextureHandle,
    pub switch_edition: TextureHandle,
    pub invite_friends: TextureHandle,
    pub arrow_down: TextureHandle,
    pub start_project_hero: TextureHandle,
    pub start_project_sticky: TextureHandle,
    pub projects_search: TextureHandle,
    pub projects_search_grey: TextureHandle,
    pub projects_search_close: TextureHandle,
    pub projects_grid: TextureHandle,
    pub projects_list: TextureHandle,
    pub projects_chevron: TextureHandle,
    pub projects_chevron_up: TextureHandle,
    pub projects_menu_check: TextureHandle,
    pub projects_trash: TextureHandle,
    pub projects_empty: TextureHandle,
    pub trash_clear_all: TextureHandle,
    pub trash_empty: TextureHandle,
    pub header_share: TextureHandle,
    pub header_update: TextureHandle,
    pub header_feedback: TextureHandle,
    pub header_settings: TextureHandle,
    pub header_win_minimize: TextureHandle,
    pub header_win_maximize: TextureHandle,
    pub header_win_restore: TextureHandle,
    pub header_win_close: TextureHandle,
    pub share_files: TextureHandle,
    pub share_sort: TextureHandle,
    pub share_empty_cloud: TextureHandle,
    pub banner_left: TextureHandle,
    pub banner_right: TextureHandle,
    pub draft_more_btn: TextureHandle,
    pub shortcut_key_d: TextureHandle,
    pub draft_multi_selected: TextureHandle,
    pub draft_multi_unselected: TextureHandle,
    pub multi_cb_checked: TextureHandle,
    pub multi_cb_partial: TextureHandle,
    pub multi_bar_delete: TextureHandle,
    pub multi_bar_cancel: TextureHandle,
}

fn desired_raster_size(pixels_per_point: f32) -> usize {
    (16.0 * pixels_per_point).round().clamp(16.0, 64.0) as usize
}

/// CPU-only pre-rasterized sidebar icon images produced concurrently on background threads during
/// window/GPU initialization so `SidebarIconTextures` uploads in `< 1 ms` inside `App::new`.
pub struct PrewarmedSidebarIcons {
    pub raster_size: usize,
    images: Vec<(&'static str, ColorImage)>,
}

impl PrewarmedSidebarIcons {
    /// Rasterizes all sidebar icons in parallel across CPU cores at the predicted physical DPI.
    #[must_use]
    pub fn rasterize_parallel_for_scale(pixels_per_point: f32) -> Self {
        Self::rasterize_parallel_at_size(desired_raster_size(pixels_per_point))
    }

    #[must_use]
    pub fn rasterize_parallel_at_size(out_size: usize) -> Self {
        let sz_18 = ((out_size as f32) * (18.0 / 16.0)).round().max(18.0) as usize;
        let sz_24 = ((out_size as f32) * 1.5).round().max(24.0) as usize;
        let sz_12 = ((out_size as f32) * (12.0 / 16.0)).round().max(12.0) as usize;
        let sz_36 = ((out_size as f32) * (36.0 / 16.0)).round().max(36.0) as usize;
        let sz_26 = ((out_size as f32) * (26.0 / 16.0)).round().max(26.0) as usize;
        let sz_20 = ((out_size as f32) * (20.0 / 16.0)).round().max(20.0) as usize;
        let sz_28 = ((out_size as f32) * (28.0 / 16.0)).round().max(28.0) as usize;
        let w_8 = ((out_size as f32) * (8.0 / 16.0)).round().max(8.0) as usize;
        let w_100 = ((out_size as f32) * (100.0 / 16.0)).round().max(100.0) as usize;
        let h_66 = ((out_size as f32) * (66.0 / 16.0)).round().max(66.0) as usize;
        let w_48 = ((out_size as f32) * (48.0 / 16.0)).round().max(48.0) as usize;
        let h_49 = ((out_size as f32) * (49.0 / 16.0)).round().max(49.0) as usize;
        let w_14 = ((out_size as f32) * (14.0 / 16.0)).round().max(14.0) as usize;
        let h_12 = ((out_size as f32) * (12.0 / 16.0)).round().max(12.0) as usize;
        let h_24 = ((out_size as f32) * (24.0 / 16.0)).round().max(24.0) as usize;
        let w_22 = ((out_size as f32) * (22.0 / 16.0)).round().max(22.0) as usize;
        let h_26 = ((out_size as f32) * (26.0 / 16.0)).round().max(26.0) as usize;

        enum Spec {
            Icon(&'static str, f32, usize, &'static [DrawOp]),
            Rect(&'static str, f32, f32, usize, usize, &'static [DrawOp]),
        }

        let specs: [Spec; 53] = [
            Spec::Icon("sb_icon_home_normal", 16.0, out_size, HOME_NORMAL_OPS),
            Spec::Icon("sb_icon_home_selected", 16.0, out_size, HOME_SELECTED_OPS),
            Spec::Icon("sb_icon_templates_normal", 16.0, out_size, TEMPLATES_NORMAL_OPS),
            Spec::Icon("sb_icon_templates_selected", 16.0, out_size, TEMPLATES_SELECTED_OPS),
            Spec::Icon("sb_icon_video_studio_normal", 16.0, out_size, VIDEO_STUDIO_NORMAL_OPS),
            Spec::Icon("sb_icon_video_studio_selected", 16.0, out_size, VIDEO_STUDIO_SELECTED_OPS),
            Spec::Icon("sb_icon_design_studio_normal", 16.0, out_size, DESIGN_STUDIO_NORMAL_OPS),
            Spec::Icon("sb_icon_design_studio_selected", 16.0, out_size, DESIGN_STUDIO_SELECTED_OPS),
            Spec::Icon("sb_icon_more_tools_normal", 16.0, out_size, MORE_TOOLS_NORMAL_OPS),
            Spec::Icon("sb_icon_more_tools_selected", 16.0, out_size, MORE_TOOLS_SELECTED_OPS),
            Spec::Icon("sb_icon_create_with_ai", 16.0, out_size, CREATE_WITH_AI_OPS),
            Spec::Icon("sb_icon_marketing_tools", 16.0, out_size, MARKETING_TOOLS_OPS),
            Spec::Icon("sb_icon_library_normal", 16.0, out_size, LIBRARY_NORMAL_OPS),
            Spec::Icon("sb_icon_library_selected", 16.0, out_size, LIBRARY_SELECTED_OPS),
            Spec::Rect("sb_icon_pro_diamond", 14.0, 14.0, sz_18, sz_18, PRO_DIAMOND_OPS),
            Spec::Icon("sb_icon_switch_edition", 24.0, sz_24, SWITCH_EDITION_OPS),
            Spec::Icon("sb_icon_invite_friends", 18.0, sz_18, INVITE_FRIENDS_OPS),
            Spec::Icon("sb_icon_arrow_down", 12.0, sz_12, ARROW_DOWN_OPS),
            Spec::Rect("sb_icon_start_project_hero", 26.0, 26.0, sz_36, sz_36, START_PROJECT_OPS),
            Spec::Rect("sb_icon_start_project_sticky", 26.0, 26.0, sz_26, sz_26, START_PROJECT_OPS),
            Spec::Rect("prj_icon_search", 24.0, 24.0, sz_24, sz_24, PROJECTS_SEARCH_OPS),
            Spec::Rect("prj_icon_search_grey", 16.0, 16.0, out_size, out_size, PROJECTS_SEARCH_GREY_OPS),
            Spec::Rect("prj_icon_search_close", 12.0, 12.0, sz_12, sz_12, PROJECTS_SEARCH_CLOSE_OPS),
            Spec::Rect("prj_icon_grid", 18.0, 16.0, sz_20, sz_20, PROJECTS_GRID_OPS),
            Spec::Rect("prj_icon_list", 20.0, 20.0, sz_20, sz_20, PROJECTS_LIST_OPS),
            Spec::Rect("prj_icon_chevron", 9.0, 16.0, w_8, out_size, PROJECTS_CHEVRON_OPS),
            Spec::Rect("prj_icon_chevron_up", 8.0, 16.0, w_8, out_size, PROJECTS_CHEVRON_UP_OPS),
            Spec::Rect("prj_icon_menu_check", 28.0, 28.0, sz_28, sz_28, PROJECTS_MENU_CHECK_OPS),
            Spec::Rect("prj_icon_trash", 16.0, 16.0, out_size, out_size, PROJECTS_TRASH_OPS),
            Spec::Rect("prj_icon_empty", 100.0, 66.0, w_100, h_66, PROJECTS_EMPTY_OPS),
            Spec::Rect("trash_icon_clear_all", 24.0, 24.0, sz_24, sz_24, TRASH_CLEAR_ALL_OPS),
            Spec::Rect("trash_icon_empty", 48.0, 49.0, w_48, h_49, TRASH_EMPTY_OPS),
            Spec::Rect("hdr_icon_share", 24.0, 24.0, out_size, out_size, HEADER_SHARE_OPS),
            Spec::Rect("hdr_icon_update", 24.0, 24.0, out_size, out_size, HEADER_UPDATE_OPS),
            Spec::Rect("hdr_icon_feedback", 24.0, 24.0, out_size, out_size, HEADER_FEEDBACK_OPS),
            Spec::Rect("hdr_icon_settings", 24.0, 24.0, out_size, out_size, HEADER_SETTINGS_OPS),
            Spec::Rect("hdr_win_min", 32.0, 32.0, out_size * 2, out_size * 2, HEADER_WIN_MINIMIZE_OPS),
            Spec::Rect("hdr_win_max", 32.0, 32.0, out_size * 2, out_size * 2, HEADER_WIN_MAXIMIZE_OPS),
            Spec::Rect("hdr_win_restore", 32.0, 32.0, out_size * 2, out_size * 2, HEADER_WIN_RESTORE_OPS),
            Spec::Rect("hdr_win_close", 32.0, 32.0, out_size * 2, out_size * 2, HEADER_WIN_CLOSE_OPS),
            Spec::Rect("share_icon_files", 16.0, 16.0, out_size, out_size, SHARE_FILES_OPS),
            Spec::Rect("share_icon_sort", 14.0, 12.0, w_14, h_12, SHARE_SORT_OPS),
            Spec::Rect("share_icon_empty_cloud", 96.0, 96.0, out_size * 6, out_size * 6, SHARE_EMPTY_CLOUD_OPS),
            Spec::Rect("banner_arrow_left", 14.0, 24.0, w_14, h_24, BANNER_LEFT_OPS),
            Spec::Rect("banner_arrow_right", 14.0, 24.0, w_14, h_24, BANNER_RIGHT_OPS),
            Spec::Icon("draft_icon_more", 18.0, sz_18, DRAFT_MORE_BTN_OPS),
            Spec::Rect("menu_shortcut_d", 24.0, 28.0, w_22, h_26, MENU_SHORTCUT_D_OPS),
            Spec::Rect("draft_multi_selected", 18.0, 18.0, sz_18, sz_18, DRAFT_MULTI_SELECTED_OPS),
            Spec::Rect("draft_multi_unselected", 18.0, 18.0, sz_18, sz_18, DRAFT_MULTI_UNSELECTED_OPS),
            Spec::Rect("multi_cb_checked", 12.0, 12.0, sz_12, sz_12, MULTI_CB_CHECKED_OPS),
            Spec::Rect("multi_cb_partial", 12.0, 12.0, sz_12, sz_12, MULTI_CB_PARTIAL_OPS),
            Spec::Rect("multi_bar_delete", 24.0, 24.0, sz_24, sz_24, MULTI_BAR_DELETE_OPS),
            Spec::Rect("multi_bar_cancel", 24.0, 24.0, sz_24, sz_24, MULTI_BAR_CANCEL_OPS),
        ];
        let active = &specs[..];
        let mut hasher = IconSpecHasher::new();
        hasher.u32(out_size as u32);
        let mut expected_dims = Vec::with_capacity(active.len());
        for spec in active {
            match *spec {
                Spec::Icon(id, vb, sz, ops) => {
                    hasher.u8(1);
                    hasher.str(id);
                    hasher.f32(vb);
                    hasher.u32(sz as u32);
                    hasher.draw_ops(ops);
                    expected_dims.push((sz, sz));
                }
                Spec::Rect(id, vbw, vbh, w, h, ops) => {
                    hasher.u8(2);
                    hasher.str(id);
                    hasher.f32(vbw);
                    hasher.f32(vbh);
                    hasher.u32(w as u32);
                    hasher.u32(h as u32);
                    hasher.draw_ops(ops);
                    expected_dims.push((w, h));
                }
            }
        }
        let spec_hash = hasher.finish();
        if let Some(cache_path) = icon_cache_path("sidebar_icons", out_size as u32, spec_hash)
            && let Some(pack) =
                load_icon_cache_from_path(&cache_path, out_size as u32, spec_hash, &expected_dims, 0)
        {
            let images = active
                .iter()
                .zip(pack.images)
                .map(|(spec, img)| {
                    let id = match *spec {
                        Spec::Icon(id, ..) | Spec::Rect(id, ..) => id,
                    };
                    (id, img)
                })
                .collect();
            return Self {
                raster_size: out_size,
                images,
            };
        }

        let workers = std::thread::available_parallelism()
            .map(|n| n.get().clamp(1, 12))
            .unwrap_or(4)
            .min(active.len());
        let next_idx = AtomicUsize::new(0);
        let images: Vec<(&'static str, ColorImage)> = std::thread::scope(|s| {
            let handles: Vec<_> = (0..workers)
                .map(|_| {
                    let next_ref = &next_idx;
                    s.spawn(move || {
                        let mut local = Vec::with_capacity(active.len() / workers + 2);
                        loop {
                            let idx = next_ref.fetch_add(1, Ordering::Relaxed);
                            if idx >= active.len() {
                                break;
                            }
                            let (id, img) = match active[idx] {
                                Spec::Icon(id, vb, sz, ops) => (id, rasterize_icon(vb, sz, ops)),
                                Spec::Rect(id, vbw, vbh, w, h, ops) => {
                                    (id, rasterize_linear_rect(vbw, vbh, w, h, ops))
                                }
                            };
                            local.push((idx, id, img));
                        }
                        local
                    })
                })
                .collect();
            let mut ordered: Vec<Option<(&'static str, ColorImage)>> =
                (0..active.len()).map(|_| None).collect();
            for h in handles {
                if let Ok(part) = h.join() {
                    for (idx, id, img) in part {
                        ordered[idx] = Some((id, img));
                    }
                }
            }
            ordered
                .into_iter()
                .map(|opt| opt.expect("every sidebar icon job completed"))
                .collect()
        });
        #[cfg(not(test))]
        {
            let refs: Vec<&ColorImage> = images.iter().map(|(_, img)| img).collect();
            let bytes = serialize_icon_cache(out_size as u32, spec_hash, &refs, &[]);
            spawn_save_icon_cache("sidebar_icons", out_size as u32, spec_hash, bytes);
        }
        Self {
            raster_size: out_size,
            images,
        }
    }
}

impl SidebarIconTextures {
    /// Rasterizes all sidebar icons in parallel at the display's exact physical pixel size.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn load(ctx: &egui::Context) -> Self {
        let out_size = desired_raster_size(ctx.pixels_per_point());
        Self::from_prewarmed(ctx, PrewarmedSidebarIcons::rasterize_parallel_at_size(out_size))
    }

    /// Uploads pre-rasterized sidebar icon images directly into GPU textures (`< 1 ms`).
    pub fn from_prewarmed(ctx: &egui::Context, pre: PrewarmedSidebarIcons) -> Self {
        let target = desired_raster_size(ctx.pixels_per_point());
        let pre = if pre.raster_size == target && pre.images.len() == 53 {
            pre
        } else {
            PrewarmedSidebarIcons::rasterize_parallel_at_size(target)
        };
        let mut it = pre.images.into_iter().map(|(id, img)| {
            ctx.load_texture(id, img, TextureOptions::NEAREST)
        });
        let mut next = || it.next().expect("53 prewarmed sidebar icons");
        Self {
            raster_size: pre.raster_size,
            home_normal: next(),
            home_selected: next(),
            templates_normal: next(),
            templates_selected: next(),
            video_studio_normal: next(),
            video_studio_selected: next(),
            design_studio_normal: next(),
            design_studio_selected: next(),
            more_tools_normal: next(),
            more_tools_selected: next(),
            create_with_ai: next(),
            marketing_tools: next(),
            library_normal: next(),
            library_selected: next(),
            pro_diamond: next(),
            switch_edition: next(),
            invite_friends: next(),
            arrow_down: next(),
            start_project_hero: next(),
            start_project_sticky: next(),
            projects_search: next(),
            projects_search_grey: next(),
            projects_search_close: next(),
            projects_grid: next(),
            projects_list: next(),
            projects_chevron: next(),
            projects_chevron_up: next(),
            projects_menu_check: next(),
            projects_trash: next(),
            projects_empty: next(),
            trash_clear_all: next(),
            trash_empty: next(),
            header_share: next(),
            header_update: next(),
            header_feedback: next(),
            header_settings: next(),
            header_win_minimize: next(),
            header_win_maximize: next(),
            header_win_restore: next(),
            header_win_close: next(),
            share_files: next(),
            share_sort: next(),
            share_empty_cloud: next(),
            banner_left: next(),
            banner_right: next(),
            draft_more_btn: next(),
            shortcut_key_d: next(),
            draft_multi_selected: next(),
            draft_multi_unselected: next(),
            multi_cb_checked: next(),
            multi_cb_partial: next(),
            multi_bar_delete: next(),
            multi_bar_cancel: next(),
        }
    }

    /// Re-rasterizes icons at 1:1 physical resolution if the window DPI scale factor changes.
    pub fn ensure_scale(&mut self, ctx: &egui::Context) {
        let target = desired_raster_size(ctx.pixels_per_point());
        if self.raster_size != target {
            *self = Self::from_prewarmed(
                ctx,
                PrewarmedSidebarIcons::rasterize_parallel_at_size(target),
            );
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum DrawOp {
    FillEvenOdd { path: &'static str, color: Color32 },
    FillNonZero { path: &'static str, color: Color32 },
    FillMultiLinearGradient {
        path: &'static str,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        stops: &'static [(f32, [u8; 4])],
    },
    Stroke { path: &'static str, width: f32, color: Color32 },
    Ellipse { cx: f32, cy: f32, rx: f32, ry: f32, color: Color32 },
}

const WHITE: Color32 = Color32::WHITE;
const BLACK: Color32 = Color32::BLACK;

const HOME_NORMAL_OPS: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M2.5 6.77424C2.5 6.46597 2.64218 6.17492 2.88535 5.98544L7.38535 2.47895C7.74674 2.19735 8.25326 2.19735 8.61465 2.47895L13.1146 5.98544C13.3578 6.17492 13.5 6.46597 13.5 6.77424V13C13.5 13.5523 13.0523 14 12.5 14H3.5C2.94771 14 2.5 13.5523 2.5 13V6.77424Z",
        width: 1.32,
        color: WHITE,
    },
    DrawOp::FillEvenOdd {
        path: "M7.30078 10.7C7.30078 10.3134 7.61418 10 8.00078 10C8.38738 10 8.70078 10.3134 8.70078 10.7V13.3C8.70078 13.6866 8.38738 14 8.00078 14C7.61418 14 7.30078 13.6866 7.30078 13.3V10.7Z",
        color: WHITE,
    },
];

const HOME_SELECTED_OPS: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M7.0166 1.9336C7.59481 1.48307 8.40519 1.48307 8.9834 1.9336L13.4834 5.43946C13.8724 5.74261 14.0996 6.20894 14.0996 6.70215V12.9277C14.0996 13.8114 13.3837 14.5273 12.5 14.5273H10C9.44772 14.5273 9 14.0796 9 13.5273V10.9277C8.99998 10.3755 8.55227 9.92774 8 9.92774C7.44773 9.92774 7.00002 10.3755 7 10.9277V13.5273C7 14.0796 6.55228 14.5273 6 14.5273H3.5C2.61634 14.5273 1.90039 13.8114 1.90039 12.9277V6.70215C1.90041 6.20894 2.12755 5.74261 2.5166 5.43946L7.0166 1.9336Z",
    color: WHITE,
}];

const TEMPLATES_NORMAL_OPS: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M8 1.33984C8.91679 1.33984 9.66016 2.08321 9.66016 3V13C9.66016 13.9168 8.91679 14.6602 8 14.6602H3C2.08321 14.6602 1.33984 13.9168 1.33984 13V3C1.33984 2.08321 2.08321 1.33984 3 1.33984H8ZM3 2.66016C2.81222 2.66016 2.66016 2.81222 2.66016 3V13C2.66016 13.1878 2.81222 13.3398 3 13.3398H8C8.18778 13.3398 8.33984 13.1878 8.33984 13V3C8.33984 2.81222 8.18778 2.66016 8 2.66016H3ZM11.5 2.83984C11.8645 2.83984 12.1602 3.13549 12.1602 3.5V12.5C12.1602 12.8645 11.8645 13.1602 11.5 13.1602C11.1355 13.1602 10.8398 12.8645 10.8398 12.5V3.5C10.8398 3.13549 11.1355 2.83984 11.5 2.83984ZM14 4.33984C14.3645 4.33984 14.6602 4.63549 14.6602 5V11C14.6602 11.3645 14.3645 11.6602 14 11.6602C13.6355 11.6602 13.3398 11.3645 13.3398 11V5C13.3398 4.63549 13.6355 4.33984 14 4.33984Z",
    color: WHITE,
}];

const TEMPLATES_SELECTED_OPS: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M8.33301 1.40039C9.03257 1.40039 9.59961 1.96743 9.59961 2.66699V13.333C9.59961 14.0326 9.03257 14.5996 8.33301 14.5996H2.66699C1.96743 14.5996 1.40039 14.0326 1.40039 13.333V2.66699C1.40039 1.96743 1.96743 1.40039 2.66699 1.40039H8.33301ZM11.5 2.83984C11.8645 2.83984 12.1602 3.13549 12.1602 3.5V12.5C12.1602 12.8645 11.8645 13.1602 11.5 13.1602C11.1355 13.1602 10.8398 12.8645 10.8398 12.5V3.5C10.8398 3.13549 11.1355 2.83984 11.5 2.83984ZM14 4.83984C14.3645 4.83984 14.6602 5.13549 14.6602 5.5V10.5C14.6602 10.8645 14.3645 11.1602 14 11.1602C13.6355 11.1602 13.3398 10.8645 13.3398 10.5V5.5C13.3398 5.13549 13.6355 4.83984 14 4.83984Z",
    color: WHITE,
}];

const SPARKLE_TOP_RIGHT: &str = "M13.0673 0.127184C13.1301 -0.042395 13.3699 -0.0423947 13.4327 0.127185L13.7188 0.900297C13.9555 1.54008 14.4599 2.04451 15.0997 2.28125L15.8728 2.56732C16.0424 2.63007 16.0424 2.86993 15.8728 2.93268L15.0997 3.21875C14.4599 3.45549 13.9555 3.95992 13.7188 4.5997L13.4327 5.37282C13.3699 5.54239 13.1301 5.54239 13.0673 5.37282L12.7812 4.5997C12.5445 3.95992 12.0401 3.45549 11.4003 3.21875L10.6272 2.93268C10.4576 2.86993 10.4576 2.63007 10.6272 2.56732L11.4003 2.28125C12.0401 2.04451 12.5445 1.54008 12.7812 0.900296L13.0673 0.127184Z";

const VIDEO_STUDIO_NORMAL_OPS: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: SPARKLE_TOP_RIGHT, color: WHITE },
    DrawOp::FillEvenOdd {
        path: "M8.44238 1.6001C8.80667 1.60035 9.10156 1.89688 9.10156 2.26123C9.1013 2.62536 8.80651 2.92113 8.44238 2.92139H5.74414C5.74575 2.94016 5.75 2.95884 5.75 2.97803V13.0845H6.53516C6.53841 13.0844 6.54165 13.0835 6.54492 13.0835H10.252C10.2503 13.0644 10.2461 13.0454 10.2461 13.0259V7.20459C10.2461 6.84015 10.5418 6.54454 10.9062 6.54443C11.2708 6.54443 11.5664 6.84008 11.5664 7.20459V9.50146C11.5871 9.49951 11.6077 9.49561 11.6289 9.49561H13.8086C13.8317 9.49561 13.8544 9.49914 13.877 9.50146V7.20459C13.8771 6.84028 14.1728 6.54454 14.5371 6.54443C14.9015 6.54443 15.1971 6.84022 15.1973 7.20459V12.3042C15.1968 13.4634 14.2569 14.4036 13.0977 14.4038H2.45898C1.5426 14.4037 0.799349 13.6609 0.798828 12.7446V3.26123C0.798829 2.3445 1.54228 1.6002 2.45898 1.6001H8.44238ZM4.36523 10.8159H2.18555C2.16302 10.8159 2.14109 10.8113 2.11914 10.8091V12.7446C2.11966 12.9319 2.27162 13.0844 2.45898 13.0845H4.42969V10.8091C4.40843 10.8111 4.38703 10.8159 4.36523 10.8159ZM13.8086 10.8159H11.6289C11.6077 10.8159 11.5871 10.811 11.5664 10.8091V13.0259C11.5664 13.0454 11.5622 13.0644 11.5605 13.0835H13.0977C13.5279 13.0833 13.8765 12.7344 13.877 12.3042V10.8081C13.8544 10.8104 13.8317 10.8159 13.8086 10.8159ZM4.36523 6.50928H2.18555C2.16301 6.50927 2.14109 6.50465 2.11914 6.50244V9.50146C2.14107 9.49926 2.16304 9.49561 2.18555 9.49561H4.36523C4.38701 9.49561 4.40845 9.4994 4.42969 9.50146V6.50244C4.40843 6.50451 4.38704 6.50928 4.36523 6.50928ZM2.45898 2.92139C2.2713 2.92149 2.11914 3.07352 2.11914 3.26123V5.1958C2.14109 5.19359 2.16301 5.18897 2.18555 5.18896H4.36523C4.387 5.18897 4.40846 5.19276 4.42969 5.19482V2.97803C4.42969 2.95885 4.43394 2.94015 4.43555 2.92139H2.45898Z",
        color: WHITE,
    },
];

const VIDEO_STUDIO_SELECTED_OPS: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M8.46094 1.60156H10.3564L10.2803 1.62988C9.24011 2.0148 9.2401 3.4852 10.2803 3.87012L11.0537 4.15625C11.4195 4.29172 11.7083 4.58045 11.8438 4.94629L12.1299 5.71973C12.5148 6.75989 13.9852 6.7599 14.3701 5.71973L14.6562 4.94629C14.7597 4.66688 14.9528 4.43287 15.2012 4.27734V7.80273H15.1973V12.3047C15.1965 13.4636 14.2567 14.4041 13.0977 14.4043H2.45898C1.54277 14.4042 0.799613 13.6612 0.798828 12.7451V3.26172C0.798829 2.34499 1.54228 1.59971 2.45898 1.59961H8.44238C8.4486 1.59961 8.45476 1.60139 8.46094 1.60156ZM2.11914 12.7451C2.11992 12.9322 2.27178 13.0849 2.45898 13.085H4.42969V10.8096H2.11914V12.7451ZM13.8086 10.8164H11.6289C11.6077 10.8164 11.5871 10.8115 11.5664 10.8096V13.0264C11.5664 13.0392 11.5642 13.0519 11.5625 13.0645V13.084H13.0977C13.5277 13.0838 13.8762 12.7346 13.877 12.3047V10.8086C13.8544 10.8109 13.8317 10.8164 13.8086 10.8164ZM2.11914 9.50195H4.42969V6.50781H4.38379C4.37762 6.50842 4.37147 6.50977 4.36523 6.50977H2.18555C2.16303 6.50976 2.14108 6.50514 2.11914 6.50293V9.50195ZM11.5625 7.16602C11.5632 7.17883 11.5664 7.19208 11.5664 7.20508V9.50195C11.5871 9.49999 11.6077 9.4961 11.6289 9.49609H13.8086C13.8317 9.49609 13.8544 9.49963 13.877 9.50195V7.20508C13.877 7.19869 13.8787 7.19189 13.8789 7.18555V6.50781H11.5625V7.16602ZM2.45898 2.92188C2.2713 2.92198 2.11914 3.07401 2.11914 3.26172V5.19629C2.14109 5.19408 2.16301 5.18946 2.18555 5.18945H4.07422V5.1875H4.42969V2.97852C4.42969 2.95951 4.43391 2.94047 4.43555 2.92188H2.45898Z",
        color: WHITE,
    },
    DrawOp::FillEvenOdd { path: SPARKLE_TOP_RIGHT, color: WHITE },
];

const DESIGN_STUDIO_NORMAL_OPS: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M8.52832 1C8.89274 1.0001 9.18848 1.29571 9.18848 1.66016C9.18836 2.0245 8.89267 2.32021 8.52832 2.32031H2.66016C2.47238 2.32031 2.32031 2.47238 2.32031 2.66016V10.7461L4.85156 8.21484C5.48291 7.58349 6.50097 7.56437 7.15527 8.17188L13.0859 13.6797H13.3398C13.5275 13.6796 13.6796 13.5275 13.6797 13.3398V7.47168C13.6798 7.10734 13.9755 6.81169 14.3398 6.81152C14.7042 6.81162 14.9999 7.1073 15 7.47168V13.3398C14.9999 14.2565 14.2565 14.9999 13.3398 15H2.66016C1.74344 15 1.00012 14.2565 1 13.3398V2.66016C1 1.74337 1.74336 1 2.66016 1H8.52832ZM6.25684 9.13965C6.12282 9.01521 5.91447 9.01912 5.78516 9.14844L2.32031 12.6133V13.3398C2.32043 13.5275 2.47245 13.6797 2.66016 13.6797H11.1465L6.25684 9.13965ZM10.4336 4.66699C11.0411 4.66699 11.5341 5.15913 11.5342 5.7666C11.5341 6.37409 11.0411 6.86621 10.4336 6.86621C9.82628 6.866 9.33402 6.37396 9.33398 5.7666C9.33399 5.75058 9.33526 5.73461 9.33594 5.71875C9.33506 5.70162 9.33399 5.68434 9.33398 5.66699C9.33398 5.11471 9.7817 4.66699 10.334 4.66699C10.3514 4.66699 10.3686 4.66807 10.3857 4.66895C10.4016 4.66826 10.4175 4.667 10.4336 4.66699ZM13.0674 0.126954C13.1302 -0.0423181 13.3698 -0.042318 13.4326 0.126954L13.7188 0.900392C13.9555 1.54011 14.4599 2.04451 15.0996 2.28125L15.873 2.56738C16.0423 2.63023 16.0423 2.86977 15.873 2.93262L15.0996 3.21875C14.4599 3.45549 13.9555 3.9599 13.7188 4.59961L13.4326 5.37305C13.3698 5.54234 13.1302 5.54234 13.0674 5.37305L12.7812 4.59961C12.5445 3.9599 12.0401 3.45549 11.4004 3.21875L10.627 2.93262C10.4577 2.86977 10.4577 2.63023 10.627 2.56738L11.4004 2.28125C12.0401 2.04451 12.5445 1.54011 12.7812 0.900392L13.0674 0.126954Z",
    color: WHITE,
}];

const DESIGN_STUDIO_SELECTED_OPS: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M11.5664 1C11.4257 1.15099 11.2517 1.27045 11.0537 1.34375L10.2803 1.62988C9.24011 2.0148 9.2401 3.4852 10.2803 3.87012L11.0537 4.15625C11.4195 4.29172 11.7083 4.58045 11.8438 4.94629L12.1299 5.71973C12.5148 6.75989 13.9852 6.7599 14.3701 5.71973L14.6562 4.94629C14.7296 4.74812 14.8488 4.57343 15 4.43262V13.3408C14.9999 14.2575 14.2565 15.0009 13.3398 15.001H2.66016C1.74345 15.0009 1.0001 14.2575 1 13.3408V2.66113C1.00004 1.7444 1.74342 1.00101 2.66016 1.00098H3.98145C3.98763 1.00092 3.99381 1 4 1H11.5664ZM6.65039 8.5498C6.2757 8.23276 5.72617 8.23526 5.35352 8.55469L2.84961 10.7002C2.62797 10.8902 2.5 11.168 2.5 11.46V12.5C2.5 13.0523 2.94772 13.5 3.5 13.5H11.1348C11.6005 13.5 11.8136 12.919 11.458 12.6182L6.65039 8.5498ZM10.0996 5C9.49241 5.00021 9.00021 5.49241 9 6.09961C9 6.70699 9.49228 7.19998 10.0996 7.2002C10.7071 7.2002 11.2002 6.70712 11.2002 6.09961C11.2 5.49228 10.707 5 10.0996 5Z",
        color: WHITE,
    },
    DrawOp::FillEvenOdd { path: SPARKLE_TOP_RIGHT, color: WHITE },
];

const MORE_TOOLS_NORMAL_OPS: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M4.5 8.59009C6.10715 8.59009 7.41016 9.8931 7.41016 11.5002C7.41016 13.1074 6.10715 14.4104 4.5 14.4104C2.89285 14.4104 1.58984 13.1074 1.58984 11.5002C1.58984 9.8931 2.89285 8.59009 4.5 8.59009ZM11.5 8.59009C13.1071 8.59009 14.4102 9.8931 14.4102 11.5002C14.4102 13.1074 13.1071 14.4104 11.5 14.4104C9.89285 14.4104 8.58984 13.1074 8.58984 11.5002C8.58984 9.8931 9.89285 8.59009 11.5 8.59009ZM4.5 9.9104C3.62187 9.9104 2.91016 10.6221 2.91016 11.5002C2.91016 12.3784 3.62187 13.0901 4.5 13.0901C5.37813 13.0901 6.08984 12.3784 6.08984 11.5002C6.08984 10.6221 5.37813 9.9104 4.5 9.9104ZM11.5 9.9104C10.6219 9.9104 9.91016 10.6221 9.91016 11.5002C9.91016 12.3784 10.6219 13.0901 11.5 13.0901C12.3781 13.0901 13.0898 12.3784 13.0898 11.5002C13.0898 10.6221 12.3781 9.9104 11.5 9.9104ZM4.5 1.59009C6.10715 1.59009 7.41016 2.8931 7.41016 4.50024C7.41016 6.10739 6.10715 7.4104 4.5 7.4104C2.89285 7.4104 1.58984 6.10739 1.58984 4.50024C1.58984 2.8931 2.89285 1.59009 4.5 1.59009ZM11.5 1.59009C13.1071 1.59009 14.4102 2.8931 14.4102 4.50024C14.4102 6.10739 13.1071 7.4104 11.5 7.4104C9.89285 7.4104 8.58984 6.10739 8.58984 4.50024C8.58984 2.8931 9.89285 1.59009 11.5 1.59009ZM4.5 2.9104C3.62187 2.9104 2.91016 3.62211 2.91016 4.50024C2.91016 5.37838 3.62187 6.09009 4.5 6.09009C5.37813 6.09009 6.08984 5.37838 6.08984 4.50024C6.08984 3.62211 5.37813 2.9104 4.5 2.9104ZM11.5 2.9104C10.6219 2.9104 9.91016 3.62211 9.91016 4.50024C9.91016 5.37838 10.6219 6.09009 11.5 6.09009C12.3781 6.09009 13.0898 5.37838 13.0898 4.50024C13.0898 3.62211 12.3781 2.9104 11.5 2.9104Z",
    color: WHITE,
}];

const MORE_TOOLS_SELECTED_OPS: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M4.5 8.59009C6.10715 8.59009 7.41016 9.8931 7.41016 11.5002C7.41016 13.1074 6.10715 14.4104 4.5 14.4104C2.89285 14.4104 1.58984 13.1074 1.58984 11.5002C1.58984 9.8931 2.89285 8.59009 4.5 8.59009ZM11.5 8.59009C13.1071 8.59009 14.4102 9.8931 14.4102 11.5002C14.4102 13.1074 13.1071 14.4104 11.5 14.4104C9.89285 14.4104 8.58984 13.1074 8.58984 11.5002C8.58984 9.8931 9.89285 8.59009 11.5 8.59009ZM4.5 1.59009C6.10715 1.59009 7.41016 2.8931 7.41016 4.50024C7.41016 6.10739 6.10715 7.4104 4.5 7.4104C2.89285 7.4104 1.58984 6.10739 1.58984 4.50024C1.58984 2.8931 2.89285 1.59009 4.5 1.59009ZM11.5 1.59009C13.1071 1.59009 14.4102 2.8931 14.4102 4.50024C14.4102 6.10739 13.1071 7.4104 11.5 7.4104C9.89285 7.4104 8.58984 6.10739 8.58984 4.50024C8.58984 2.8931 9.89285 1.59009 11.5 1.59009Z",
    color: WHITE,
}];

const CREATE_WITH_AI_OPS: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M8.49365 9.97955C6.56827 10.9182 4.79048 11.5629 3.71668 11.813C3.63418 11.826 3.55141 11.8434 3.4684 11.8609C3.31719 11.8927 3.1652 11.9247 3.01271 11.93C2.54419 11.8987 2.31844 11.282 2.67532 10.9637C5.06786 8.84114 5.69722 6.38243 4.3801 2.43939C4.32657 2.28024 4.39795 2.10648 4.5488 2.0334C4.69965 1.96032 4.8797 2.01067 4.97216 2.15033C7.26089 5.61916 9.70371 6.57731 12.8586 5.99592C13.0922 5.95208 13.3274 6.07062 13.4361 6.28336C13.6394 6.69055 13.3178 6.96503 13.0295 7.21108C12.9768 7.25607 12.9252 7.3001 12.8781 7.34383C12.0184 8.03727 10.4174 9.04089 8.49365 9.97955ZM8.86314 10.63C9.81853 10.1622 10.6636 9.62958 11.3611 9.09691L11.3595 9.09854C10.5728 10.2613 10.0846 11.5881 10.2776 12.9003C10.3052 13.0822 10.2127 13.2592 10.0472 13.3404C9.88017 13.4183 9.68228 13.3794 9.55414 13.2462C8.62632 12.2718 7.29461 11.8203 5.90612 11.7164C6.81772 11.4874 7.838 11.1301 8.86314 10.63Z",
    color: WHITE,
}];

const MARKETING_TOOLS_OPS: &[DrawOp] = &[
    DrawOp::Ellipse { cx: 7.70355, cy: 5.8668, rx: 2.25238, ry: 2.15, color: BLACK },
    DrawOp::FillEvenOdd {
        path: "M12.5586 2.00248C12.6887 2.00251 12.7542 2.00232 12.7842 2.02787C12.8101 2.05013 12.8241 2.08367 12.8213 2.11771C12.818 2.15701 12.7716 2.20311 12.6787 2.29447L12.1152 2.84818C11.9274 3.03293 11.8338 3.12571 11.7666 3.23393C11.707 3.32992 11.6624 3.43468 11.6357 3.54447C11.6057 3.6683 11.6055 3.80051 11.6055 4.064V8.35697C11.6055 10.3136 11.6055 11.2921 11.2256 12.0415C10.8914 12.7007 10.358 13.238 9.70117 13.5767C8.95442 13.9617 7.97609 13.9683 6.01953 13.982L3.68359 13.9986C3.6179 13.999 3.5848 13.9994 3.55957 13.9869C3.53734 13.9757 3.51918 13.9572 3.50781 13.9351C3.49489 13.9099 3.49414 13.8763 3.49414 13.8101V7.9683C3.49414 5.87928 3.49478 4.83448 3.90137 4.03666C4.25902 3.335 4.82946 2.7642 5.53125 2.40678C6.32916 2.00046 7.37398 2.00097 9.46289 2.0015L12.5586 2.00248ZM7.70215 3.71635C6.4583 3.71647 5.4502 4.6794 5.4502 5.86674C5.45024 7.05404 6.45833 8.01701 7.70215 8.01713C8.94608 8.01713 9.95503 7.05411 9.95508 5.86674C9.95508 4.67933 8.9461 3.71635 7.70215 3.71635ZM7.68555 4.54936C8.43734 4.54966 9.04672 5.13248 9.04688 5.85014C9.04661 6.5677 8.43727 7.14963 7.68555 7.14994C7.68085 7.14994 7.67559 7.14902 7.6709 7.14896V4.54936C7.67558 4.54931 7.68086 4.54936 7.68555 4.54936Z",
        color: WHITE,
    },
];

const LIBRARY_NORMAL_OPS: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M2 3.5C2 2.94771 2.44772 2.5 3 2.5H7C7.31476 2.5 7.61115 2.64819 7.8 2.9L8.7 4.1C8.88885 4.35181 9.18524 4.5 9.5 4.5H13C13.5523 4.5 14 4.94772 14 5.5V12.5C14 13.0523 13.5523 13.5 13 13.5H3C2.44772 13.5 2 13.0523 2 12.5L2 3.5Z",
        width: 1.32,
        color: WHITE,
    },
    DrawOp::FillEvenOdd {
        path: "M3.5 10.16C3.5 9.79549 3.79549 9.5 4.16 9.5L7.34 9.5C7.70451 9.5 8 9.79549 8 10.16C8 10.5245 7.70451 10.82 7.34 10.82H4.16C3.79549 10.82 3.5 10.5245 3.5 10.16Z",
        color: WHITE,
    },
];

const LIBRARY_SELECTED_OPS: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M7 1.83984C7.5225 1.83984 8.01463 2.08591 8.32812 2.50391L9.22754 3.7041C9.29175 3.78972 9.39298 3.83984 9.5 3.83984H13C13.9168 3.83984 14.6602 4.58321 14.6602 5.5V12.5C14.6602 13.4168 13.9168 14.1602 13 14.1602H3C2.08321 14.1602 1.33984 13.4168 1.33984 12.5V3.5C1.33984 2.58321 2.08321 1.83984 3 1.83984H7ZM3.16016 9.5C2.79565 9.5 2.5 9.79565 2.5 10.1602C2.50008 10.5246 2.7957 10.8203 3.16016 10.8203H7.33984C7.7043 10.8203 7.99992 10.5246 8 10.1602C8 9.79565 7.70435 9.5 7.33984 9.5H3.16016Z",
    color: WHITE,
}];

// Exact CapCut `:/VipBiz/core/component/resources/cc/ultra/ultra_subscribed.svg` (14×14, rendered at 18×18 for crisp 4-point star + white checkmark)
const ULTRA_DIAMOND_BODY_PATH: &str = "M10.6133 2.47461C10.7111 2.47485 10.8021 2.5261 10.8535 2.60938L12.6162 5.46777C12.6848 5.57911 12.6674 5.72374 12.5752 5.81641L12.4326 5.95801C12.4239 5.96161 12.4149 5.96491 12.4062 5.96875L12.2939 6.02637C10.8769 6.85291 9.75373 7.83026 9.02342 8.55078L8.291 8.04297L8.19529 7.98242C7.74376 7.72572 7.17516 7.77363 6.7744 8.10059L6.69041 8.17383C6.22617 8.62768 6.20047 9.35761 6.63279 9.84277C6.8374 10.0723 7.17217 10.4531 7.52537 10.8672L7.10252 11.291C6.99208 11.4015 6.81257 11.4015 6.70213 11.291L1.22947 5.81641C1.13696 5.72376 1.11976 5.57925 1.18846 5.46777L2.95115 2.60938C3.00263 2.52617 3.09354 2.47472 3.19139 2.47461H10.6133ZM6.90233 2.55078C6.89186 4.01974 5.70328 5.20811 4.23436 5.21875C5.70317 5.22938 6.89169 6.41791 6.90233 7.88672C6.91297 6.4178 8.10134 5.22921 9.5703 5.21875C8.10122 5.20829 6.91279 4.01985 6.90233 2.55078Z";

const ULTRA_GRADIENT_PRIMARY: &[(f32, [u8; 4])] = &[
    (0.00379232, [0xFF, 0xC8, 0xFA, 255]),
    (0.323097, [0xC8, 0xBE, 0xFF, 255]),
    (0.475793, [0x76, 0xC8, 0xFF, 255]),
    (0.639139, [0x00, 0xDD, 0xEC, 255]),
    (1.0, [0x11, 0xFF, 0x00, 255]),
];

const ULTRA_GRADIENT_SHEEN: &[(f32, [u8; 4])] = &[
    (0.0, [0xFF, 0xFF, 0xFF, 0]),
    (1.0, [0x19, 0xE9, 0xFF, 153]), // `#19E9FF` at fill-opacity="0.6"
];

const PRO_DIAMOND_OPS: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M12.9558 6.88819C12.9162 6.78925 12.7968 6.74801 12.7043 6.80243C11.1562 7.71324 9.97551 8.82407 9.32257 9.51382C9.19992 9.64338 8.99946 9.66573 8.85279 9.56318L7.73279 8.78017C7.60669 8.69201 7.4347 8.70629 7.32541 8.81401C7.20655 8.93115 7.2 9.11891 7.31051 9.24392C7.65021 9.62822 8.36361 10.4449 8.91863 11.1454C9.06837 11.3343 9.36287 11.329 9.50277 11.133C10.3483 9.94831 11.2859 8.79236 12.9398 7.13303C12.9889 7.08376 13.0046 7.00994 12.9788 6.94562L12.9558 6.88819Z",
        color: WHITE,
    },
    DrawOp::FillMultiLinearGradient {
        path: ULTRA_DIAMOND_BODY_PATH,
        x0: 2.33411,
        y0: 3.43119,
        x1: 13.0827,
        y1: 7.73081,
        stops: ULTRA_GRADIENT_PRIMARY,
    },
    DrawOp::FillMultiLinearGradient {
        path: ULTRA_DIAMOND_BODY_PATH,
        x0: 3.94639,
        y0: 6.11851,
        x1: 3.1433,
        y1: 9.61272,
        stops: ULTRA_GRADIENT_SHEEN,
    },
];

// Exact CapCut `:/HomeScene/resources/switch_edition.svg` (24×24 arrows; circle bg painted in UI)
const SWITCH_EDITION_OPS: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M7 10.1889L17 10.1889L14.2222 7.4111",
        width: 1.3,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
    DrawOp::Stroke {
        path: "M17 13.5222L7 13.5222L9.77778 16.3",
        width: 1.3,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

// Exact CapCut `:/HomeScene/resources/new_ui/arrow_down.svg` (12×12 rounded dropdown caret)
const ARROW_DOWN_OPS: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M6.73738 8.19583L9.96414 4.67572C10.5521 4.03432 10.0971 3 9.22699 3H2.77346C1.90335 3 1.44835 4.03432 2.0363 4.67573L5.26307 8.19583C5.6594 8.6282 6.34104 8.6282 6.73738 8.19583Z",
    color: WHITE,
}];

// Exact CapCut `:/HomeScene/resources/new_ui/btn_startproject.svg` (26×26 rounded square with punched-out `+`)
const START_PROJECT_OPS: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M3 5.5C3 4.11929 4.11929 3 5.5 3H20.5C21.8807 3 23 4.11929 23 5.5V20.5C23 21.8807 21.8807 23 20.5 23H5.5C4.11929 23 3 21.8807 3 20.5V5.5ZM12 14H8.5V12H12V8.5H14V12H17.5V14H14V17.5H12V14Z",
    color: WHITE,
}];

// Exact CapCut `:/HomeScene/resources/icon_fission_tab.svg` (18×18 paper plane, nonzero fill)
const INVITE_FRIENDS_OPS: &[DrawOp] = &[DrawOp::FillNonZero {
    path: "M14.1859 3.58266L14.9341 3.63358C14.9518 3.37384 14.8335 3.12351 14.6216 2.97224C14.4098 2.82098 14.1346 2.79042 13.8947 2.89151L14.1859 3.58266ZM13.3685 15.5957L12.9108 16.1898C13.13 16.3586 13.4243 16.3931 13.6765 16.2795C13.9288 16.1658 14.098 15.9226 14.1167 15.6466L13.3685 15.5957ZM1.68469 8.85002L1.39347 8.15887C1.13285 8.26868 0.956157 8.51577 0.936503 8.7979C0.916849 9.08003 1.05757 9.34923 1.30046 9.49412L1.68469 8.85002ZM6.33249 11.5334L5.7989 11.0064C5.67489 11.1319 5.59912 11.2972 5.58492 11.4731L6.33249 11.5334ZM5.28483 15.1904C5.2515 15.6033 5.55917 15.965 5.97204 15.9983C6.38491 16.0317 6.74663 15.724 6.77996 15.3111L5.28483 15.1904ZM13.4376 3.53175L12.6202 15.5447L14.1167 15.6466L14.9341 3.63358L13.4376 3.53175ZM1.97591 9.54117L14.4771 4.27382L13.8947 2.89151L1.39347 8.15887L1.97591 9.54117ZM13.8261 15.0015L9.61171 11.7553L8.69638 12.9437L12.9108 16.1898L13.8261 15.0015ZM4.60841 9.72083L2.06892 8.20592L1.30046 9.49412L3.83995 11.009L4.60841 9.72083ZM13.6523 3.05561L5.7989 11.0064L6.86608 12.0605L14.7195 4.10971L13.6523 3.05561ZM5.58492 11.4731L5.28483 15.1904L6.77996 15.3111L7.08006 11.5938L5.58492 11.4731Z",
    color: WHITE,
}];

// Exact CapCut `:/HomeScene/resources/search_grey0.svg` (16×16 inside `VESingleSearchEdit`)
const PROJECTS_SEARCH_GREY_OPS: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M11.55566 7.55566C11.55566 9.76480 9.76480 11.55566 7.55566 11.55566C5.34652 11.55566 3.55566 9.76480 3.55566 7.55566C3.55566 5.34652 5.34652 3.55566 7.55566 3.55566C9.76480 3.55566 11.55566 5.34652 11.55566 7.55566Z",
        width: 1.11111,
        color: Color32::from_rgb(0x4C, 0x4C, 0x4C),
    },
    DrawOp::Stroke {
        path: "M10.6667 10.667L12.4267 12.4269",
        width: 1.11111,
        color: Color32::from_rgb(0x4C, 0x4C, 0x4C),
    },
];

// Exact CapCut `:/GeneralBizUI/resources/search_edit/search_close_btn.svg` (12×12)
const PROJECTS_SEARCH_CLOSE_OPS: &[DrawOp] = &[
    DrawOp::Ellipse {
        cx: 6.0,
        cy: 6.0,
        rx: 6.0,
        ry: 6.0,
        color: Color32::from_rgb(0x29, 0x29, 0x2D),
    },
    DrawOp::Stroke {
        path: "M3.78931 3.79004L8.21127 8.212",
        width: 0.9,
        color: Color32::from_rgb(0x80, 0x80, 0x80),
    },
    DrawOp::Stroke {
        path: "M8.21127 3.79004L3.78931 8.212",
        width: 0.9,
        color: Color32::from_rgb(0x80, 0x80, 0x80),
    },
];

// Exact CapCut `:/HomeScene/resources/search_icon.svg` (24×24; bg painted in toolbar btn)
const PROJECTS_SEARCH_OPS: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M16 11.5C16 13.9853 13.9853 16 11.5 16C9.01472 16 7 13.9853 7 11.5C7 9.01472 9.01472 7 11.5 7C13.9853 7 16 9.01472 16 11.5Z",
        width: 1.35,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
    DrawOp::Stroke {
        path: "M15 15L16.9799 16.9799",
        width: 1.35,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

// Exact CapCut `:/HomeScene/resources/viewModeGrid.svg` (18×16; top-left cell filled, other 3 outlined)
const PROJECTS_GRID_OPS: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M3 3.5H7C7.276 3.5 7.5 3.724 7.5 4V6C7.5 6.276 7.276 6.5 7 6.5H3C2.724 6.5 2.5 6.276 2.5 6V4C2.5 3.724 2.724 3.5 3 3.5Z",
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
    DrawOp::Stroke {
        path: "M3 3.5H7C7.276 3.5 7.5 3.724 7.5 4V6C7.5 6.276 7.276 6.5 7 6.5H3C2.724 6.5 2.5 6.276 2.5 6V4C2.5 3.724 2.724 3.5 3 3.5Z",
        width: 1.0,
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
    DrawOp::Stroke {
        path: "M3 9.5H7C7.276 9.5 7.5 9.724 7.5 10V12C7.5 12.276 7.276 12.5 7 12.5H3C2.724 12.5 2.5 12.276 2.5 12V10C2.5 9.724 2.724 9.5 3 9.5Z",
        width: 1.0,
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
    DrawOp::Stroke {
        path: "M11 3.5H15C15.276 3.5 15.5 3.724 15.5 4V6C15.5 6.276 15.276 6.5 15 6.5H11C10.724 6.5 10.5 6.276 10.5 6V4C10.5 3.724 10.724 3.5 11 3.5Z",
        width: 1.0,
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
    DrawOp::Stroke {
        path: "M11 9.5H15C15.276 9.5 15.5 9.724 15.5 10V12C15.5 12.276 15.276 12.5 15 12.5H11C10.724 12.5 10.5 12.276 10.5 12V10C10.5 9.724 10.724 9.5 11 9.5Z",
        width: 1.0,
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
];

// Exact CapCut `:/HomeScene/resources/modeList.svg` (20×20; top bar filled, bottom bar outlined)
const PROJECTS_LIST_OPS: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M3 6C3 5.44772 3.44772 5 4 5H16C16.5523 5 17 5.44772 17 6V8C17 8.55228 16.5523 9 16 9H4C3.44772 9 3 8.55228 3 8V6Z",
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
    DrawOp::Stroke {
        path: "M3.5 12C3.5 11.7239 3.72386 11.5 4 11.5H16C16.2761 11.5 16.5 11.7239 16.5 12V14C16.5 14.2761 16.2761 14.5 16 14.5H4C3.72386 14.5 3.5 14.2761 3.5 14V12Z",
        width: 1.0,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

// Exact CapCut `:/HomeScene/resources/optArrowDown.svg` (9×16)
const PROJECTS_CHEVRON_OPS: &[DrawOp] = &[DrawOp::Stroke {
    path: "M1.38397 6.82782L4.2124 9.65625L7.04083 6.82782",
    width: 1.8,
    color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
}];

// Exact CapCut `:/HomeScene/resources/optArrowUp.svg` (8×16)
const PROJECTS_CHEVRON_UP_OPS: &[DrawOp] = &[DrawOp::Stroke {
    path: "M6.82843 9.17218L4 6.34375L1.17157 9.17218",
    width: 1.8,
    color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
}];

// Exact CapCut `:/FusionUI/res/controls/checkedMenuItem.svg` (28×28 cyan checkmark `#00C1CD`)
const PROJECTS_MENU_CHECK_OPS: &[DrawOp] = &[DrawOp::Stroke {
    path: "M17.7122 11.6517L12.9392 16.4246L10.2876 13.773",
    width: 1.5,
    color: Color32::from_rgb(0x00, 0xC1, 0xCD),
}];

// Exact CapCut `:/HomeScene/resources/recycle_bin_icon.svg` (16×16)
const PROJECTS_TRASH_OPS: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M6.66663 1.45825H5.91663V2.95825H6.66663H9.33329H10.0833V1.45825H9.33329H6.66663ZM13.169 5.65834H14H14.75V4.15834H14H2H1.25V5.65834H2H2.85377L2.86022 5.70833L3.77496 12.7976C3.90365 13.7949 4.75289 14.5416 5.75852 14.5416H10.3758C11.3932 14.5416 12.2485 13.7778 12.3631 12.7669L13.1633 5.70833L13.169 5.65834ZM5.26263 12.6056L4.37265 5.70833H11.6537L10.8726 12.5979C10.844 12.8507 10.6302 13.0416 10.3758 13.0416H5.75852C5.50711 13.0416 5.2948 12.8549 5.26263 12.6056ZM7.25 10.9453V10.1953V8.2084V7.4584H8.75V8.2084V10.1953V10.9453H7.25Z",
    color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
}];

// Exact CapCut `:/HomeScene/resources/recycle_bin_open_icon.svg` (24×24 glyph; the `#29292D`
// rounded background rect is painted by the caller so the disabled state can dim only the glyph).
const TRASH_CLEAR_ALL_OPS: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M16.7936 5.77687L12.2051 7.00635L11.831 5.61008L10.3821 5.99831L10.7562 7.39458L6.16846 8.62388L6.51465 9.91587L6.72856 11.3188L7.56733 16.82C7.71628 17.7969 8.55632 18.5186 9.54448 18.5186H14.4552C15.4434 18.5186 16.2834 17.7969 16.4324 16.82L17.2711 11.3188L17.4999 9.81884H15.9825H8.01719H7.50434L17.1819 7.22576L16.7936 5.77687ZM9.0502 16.5939L8.2459 11.3188H15.7538L14.9495 16.5939C14.9123 16.8381 14.7023 17.0186 14.4552 17.0186H9.54448C9.29744 17.0186 9.08743 16.8381 9.0502 16.5939Z",
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
    // `M12 14.5L12 13.5` with `stroke-linecap="square"` (extended by half the 1.5px width).
    DrawOp::Stroke { path: "M12 15.25L12 12.75", width: 1.5, color: WHITE },
];

// Exact CapCut `:/HomeScene/resources/recycle_bin_empty_icon.svg` (48×49, `#474747`).
const TRASH_EMPTY_OPS: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M14.5 17H26.5C26.7761 17 27 17.2239 27 17.5C27 17.7761 26.7761 18 26.5 18H14.5C14.2239 18 14 17.7761 14 17.5C14 17.2239 14.2239 17 14.5 17Z",
        color: Color32::from_rgb(0x47, 0x47, 0x47),
    },
    DrawOp::FillNonZero {
        path: "M14.5 23H22.5C22.7761 23 23 23.2239 23 23.5C23 23.7761 22.7761 24 22.5 24H14.5C14.2239 24 14 23.7761 14 23.5C14 23.2239 14.2239 23 14.5 23Z",
        color: Color32::from_rgb(0x47, 0x47, 0x47),
    },
    DrawOp::FillEvenOdd {
        path: "M35 23V14.7747C35 14.2316 34.7792 13.7119 34.3883 13.335L28.9182 8.06028C28.5454 7.70083 28.0478 7.49997 27.5299 7.49997H11C9.89543 7.49997 9 8.3954 9 9.49997V37.5C9 38.6045 9.89543 39.5 11 39.5H25V40.5H11C9.34315 40.5 8 39.1568 8 37.5V9.49997C8 7.84312 9.34315 6.49997 11 6.49997H27.5299C28.3067 6.49997 29.0532 6.80125 29.6123 7.34044L35.0824 12.6151C35.6688 13.1806 36 13.9601 36 14.7747V23H35Z",
        color: Color32::from_rgb(0x47, 0x47, 0x47),
    },
    DrawOp::FillEvenOdd {
        path: "M37.5 27C37.7761 27 38 26.7761 38 26.5C38 26.2239 37.7761 26 37.5 26H33.5C33.2239 26 33 26.2239 33 26.5C33 26.7761 33.2239 27 33.5 27H37.5ZM43.5 30C43.7761 30 44 29.7761 44 29.5C44 29.2239 43.7761 29 43.5 29H27.5C27.2239 29 27 29.2239 27 29.5C27 29.7761 27.2239 30 27.5 30H43.5Z",
        color: Color32::from_rgb(0x47, 0x47, 0x47),
    },
    DrawOp::Stroke {
        path: "M30 29.5H41V39C41 40.3807 39.8807 41.5 38.5 41.5H32.5C31.1193 41.5 30 40.3807 30 39V29.5Z",
        width: 1.0,
        color: Color32::from_rgb(0x47, 0x47, 0x47),
    },
];

// Exact CapCut `:/HomeScene/resources/more_btn.svg` (`18×18`, 3 crisp `1.6×1.6` `#FAFAFA` squares).
const DRAFT_MORE_BTN_OPS: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M4.9 8.2H6.5V9.8H4.9Z",
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
    DrawOp::FillNonZero {
        path: "M8.2 8.2H9.8V9.8H8.2Z",
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
    DrawOp::FillNonZero {
        path: "M11.5 8.2H13.1V9.8H11.5Z",
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

// Exact CapCut `:/GeneralBizUI/.../D.svg` (`24×28`, rendered at `22×26` with `ColorOverlay` `#FAFAFA`).
const MENU_SHORTCUT_D_OPS: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M13.59 9.6C12.9 9.2 12.11 9 11.22 9H8.23V19.07H11.15C12.05 19.07 12.87 18.87 13.57 18.48C14.27 18.09 14.82 17.53 15.2 16.8C15.58 16.08 15.77 15.23 15.77 14.29V13.79C15.77 12.86 15.58 12.02 15.2 11.29C14.82 10.57 14.28 10 13.59 9.6ZM10.07 10.51H11.22C12.09 10.51 12.77 10.79 13.22 11.34C13.68 11.9 13.91 12.72 13.91 13.78V14.33C13.9 15.37 13.66 16.18 13.18 16.74C12.71 17.29 12.02 17.57 11.13 17.57H10.06V10.51H10.07Z",
    color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
}];

// Exact CapCut `:/HomeScene/resources/multiselected.svg` (`18×18`: `rgba(0,0,0,0.5)` outer circle +
// `#1AB5BE` inner circle `r=5.4` + `#FFFFFF` `1.35px` checkmark).
const DRAFT_MULTI_SELECTED_OPS: &[DrawOp] = &[
    DrawOp::Ellipse {
        cx: 9.0,
        cy: 9.0,
        rx: 9.0,
        ry: 9.0,
        color: Color32::from_rgba_premultiplied(0, 0, 0, 128),
    },
    DrawOp::Ellipse {
        cx: 9.0,
        cy: 9.0,
        rx: 5.4,
        ry: 5.4,
        color: Color32::from_rgb(0x1A, 0xB5, 0xBE),
    },
    DrawOp::Stroke {
        path: "M5.9 9.0L8.1 11.2L12.1 7.2",
        width: 1.35,
        color: WHITE,
    },
];

// Exact CapCut `:/HomeScene/resources/multiunselected.svg` (`18×18`: `rgba(0,0,0,0.5)` outer circle +
// hollow `#FAFAFA` `0.9px` ring `r=4.9`).
const DRAFT_MULTI_UNSELECTED_OPS: &[DrawOp] = &[
    DrawOp::Ellipse {
        cx: 9.0,
        cy: 9.0,
        rx: 9.0,
        ry: 9.0,
        color: Color32::from_rgba_premultiplied(0, 0, 0, 128),
    },
    DrawOp::Stroke {
        path: "M9.0 4.0C11.7 4.0 13.9 6.2 13.9 8.9C13.9 11.6 11.7 13.8 9.0 13.8C6.3 13.8 4.1 11.6 4.1 8.9C4.1 6.2 6.3 4.0 9.0 4.0Z",
        width: 0.9,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

// Rounded 12×12 `rx=4` checkbox path shared by `multi_selected.svg` & `part_selected.svg`.
const MULTI_CB_BG_PATH: &str = "M4 0H8C10.2091 0 12 1.79086 12 4V8C12 10.2091 10.2091 12 8 12H4C1.79086 12 0 10.2091 0 8V4C0 1.79086 1.79086 0 4 0Z";

// Exact CapCut `:/HomeScene/resources/multi_selected.svg` (`12×12`, `#00C1CD` fill + `#FAFAFA` check).
const MULTI_CB_CHECKED_OPS: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: MULTI_CB_BG_PATH,
        color: Color32::from_rgb(0x00, 0xC1, 0xCD),
    },
    DrawOp::Stroke {
        path: "M9.07377 4.54893L5.43459 8.18812L3.42472 6.17825",
        width: 1.4,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

// Exact CapCut `:/HomeScene/resources/part_selected.svg` (`12×12`, `#00C1CD` fill + `#FAFAFA` dash).
const MULTI_CB_PARTIAL_OPS: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: MULTI_CB_BG_PATH,
        color: Color32::from_rgb(0x00, 0xC1, 0xCD),
    },
    DrawOp::Stroke {
        path: "M8.5733 6L3.42672 6",
        width: 1.4,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

// Exact CapCut `:/HomeScene/resources/delete.svg` (`24×24`, `#070709` trash bin).
const MULTI_BAR_DELETE_OPS: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M12.7502 6.15509H18V7.65509H16.8964V17.3708L16.1464 18.1208H7.85363L7.10363 17.3708V7.65509H6V6.15509H11.2502V4.86719H12.7502V6.15509ZM8.60363 7.6582V16.6208H15.3964V7.6582H8.60363Z",
    color: Color32::from_rgb(0x07, 0x07, 0x09),
}];

// Exact CapCut `:/HomeScene/resources/cancel.svg` (`24×24`, `#070709` solid circle with cutout `×`).
const MULTI_BAR_CANCEL_OPS: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M12.311 19C16.177 19 19.311 15.866 19.311 12C19.311 8.13401 16.177 5 12.311 5C8.44504 5 5.31104 8.13401 5.31104 12C5.31104 15.866 8.44504 19 12.311 19ZM15.5339 9.62451L13.1609 11.9975L15.5347 14.3714L14.6862 15.2199L12.3123 12.846L9.93649 15.2219L9.08797 14.3734L11.4638 11.9975L9.08883 9.62253L9.93736 8.774L12.3123 11.149L14.6853 8.77598L15.5339 9.62451Z",
    color: Color32::from_rgb(0x07, 0x07, 0x09),
}];

// Exact CapCut `:/HomeScene/resources/empty.svg` (100×66 timeline clip + offset playhead)
const PROJECTS_EMPTY_CLIP_PATH: &str = "M9 24.75H91.5C94.2614 24.75 96.5 26.9886 96.5 29.75V50.75C96.5 53.5114 94.2614 55.75 91.5 55.75H9C6.23858 55.75 4 53.5114 4 50.75V29.75C4 26.9886 6.23858 24.75 9 24.75Z";
const PROJECTS_EMPTY_OPS: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: PROJECTS_EMPTY_CLIP_PATH,
        color: Color32::from_rgba_premultiplied(8, 8, 8, 8), // `#FFF` @ fill-opacity="0.033"
    },
    DrawOp::Stroke {
        path: PROJECTS_EMPTY_CLIP_PATH,
        width: 2.0,
        color: Color32::from_rgb(0x6C, 0x6C, 0x6C),
    },
    DrawOp::Stroke {
        path: "M44.348 3.000C44.624 3.000 44.874 3.112 45.055 3.293C45.236 3.473 45.348 3.723 45.348 4.000L45.348 12.000C45.348 13.105 44.900 14.105 44.176 14.828C43.453 15.552 42.453 16.000 41.348 16.000C40.243 16.000 39.243 15.552 38.520 14.828C37.796 14.105 37.348 13.105 37.348 12.000L37.348 4.000C37.348 3.724 37.460 3.474 37.641 3.293C37.821 3.112 38.071 3.000 38.348 3.000Z",
        width: 2.0,
        color: Color32::from_rgb(0x6C, 0x6C, 0x6C),
    },
    DrawOp::Stroke {
        path: "M41.348 16.298L41.348 64.21",
        width: 2.0,
        color: Color32::from_rgb(0x6C, 0x6C, 0x6C),
    },
];

// Exact CapCut `:/HomeScene/resources/new_ui/btn_share_new.svg` (24×24 -> 16×16)
const HEADER_SHARE_OPS: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M17.7497 4.41634C16.7372 4.41634 15.9163 5.23715 15.9163 6.24967C15.9163 7.2622 16.7372 8.08301 17.7497 8.08301C18.7622 8.08301 19.583 7.2622 19.583 6.24967C19.583 5.23715 18.7622 4.41634 17.7497 4.41634ZM14.083 6.24967C14.083 4.22463 15.7246 2.58301 17.7497 2.58301C19.7747 2.58301 21.4163 4.22463 21.4163 6.24967C21.4163 8.27472 19.7747 9.91634 17.7497 9.91634C16.6354 9.91634 15.6372 9.41931 14.9647 8.63486L9.82944 11.2025C9.88634 11.4592 9.91634 11.7259 9.91634 11.9997C9.91634 12.2733 9.88638 12.5399 9.82955 12.7964L14.9651 15.3641C15.6375 14.5799 16.6356 14.083 17.7497 14.083C19.7747 14.083 21.4163 15.7246 21.4163 17.7497C21.4163 19.7747 19.7747 21.4163 17.7497 21.4163C15.7246 21.4163 14.083 19.7747 14.083 17.7497C14.083 17.5563 14.098 17.3664 14.1268 17.1811L8.87777 14.5565C8.21164 15.2411 7.28031 15.6663 6.24967 15.6663C4.22463 15.6663 2.58301 14.0247 2.58301 11.9997C2.58301 9.97463 4.22463 8.33301 6.24967 8.33301C7.28013 8.33301 8.21131 8.75808 8.87742 9.44245L14.1268 6.81779C14.098 6.63264 14.083 6.4429 14.083 6.24967ZM4.41634 11.9997C4.41634 10.9872 5.23715 10.1663 6.24967 10.1663C7.2622 10.1663 8.08301 10.9872 8.08301 11.9997C8.08301 13.0122 7.2622 13.833 6.24967 13.833C5.23715 13.833 4.41634 13.0122 4.41634 11.9997ZM15.9163 17.7497C15.9163 16.7372 16.7372 15.9163 17.7497 15.9163C18.7622 15.9163 19.583 16.7372 19.583 17.7497C19.583 18.7622 18.7622 19.583 17.7497 19.583C16.7372 19.583 15.9163 18.7622 15.9163 17.7497Z",
    color: WHITE,
}];

// Exact CapCut `:/HomeScene/resources/new_ui/btn_update_new.svg` (24×24 -> 16×16)
const HEADER_UPDATE_OPS: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M13 10.6641L14.793 12.4571L16.2072 11.0429L12.7072 7.54289C12.3167 7.15237 11.6835 7.15237 11.293 7.54289L7.79297 11.0429L9.20718 12.4571L11 10.6643V16.75H13V10.6641Z",
        color: WHITE,
    },
    DrawOp::FillEvenOdd {
        path: "M2 12.0625C2 6.53965 6.47715 2.0625 12 2.0625C17.5228 2.0625 22 6.53965 22 12.0625C22 17.5853 17.5228 22.0625 12 22.0625C6.47715 22.0625 2 17.5853 2 12.0625ZM12 4.0625C7.58172 4.0625 4 7.64422 4 12.0625C4 16.4808 7.58172 20.0625 12 20.0625C16.4183 20.0625 20 16.4808 20 12.0625C20 7.64422 16.4183 4.0625 12 4.0625Z",
        color: WHITE,
    },
];

// Exact CapCut `:/HomeScene/resources/new_ui/btn_feedback_new.svg` (24×24 -> 16×16)
const HEADER_FEEDBACK_OPS: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M11 11V7H13V11H11Z",
        color: WHITE,
    },
    DrawOp::FillNonZero {
        path: "M12 15C12.6904 15 13.25 14.4404 13.25 13.75C13.25 13.0596 12.6904 12.5 12 12.5C11.3096 12.5 10.75 13.0596 10.75 13.75C10.75 14.4404 11.3096 15 12 15Z",
        color: WHITE,
    },
    DrawOp::FillEvenOdd {
        path: "M2 5C2 3.89543 2.89543 3 4 3H20C21.1046 3 22 3.89543 22 5V17C22 18.1046 21.1046 19 20 19H14.9684L12.7682 21.6402C12.5782 21.8682 12.2968 22 12 22C11.7032 22 11.4218 21.8682 11.2318 21.6402L9.03163 19H4C2.89543 19 2 18.1046 2 17V5ZM20 5L4 5V17H9.03163C9.62518 17 10.1881 17.2636 10.5681 17.7196L12 19.438L13.4319 17.7196C13.8119 17.2636 14.3748 17 14.9684 17H20V5Z",
        color: WHITE,
    },
];

// Exact CapCut `:/HomeScene/resources/new_ui/btn_setting_new.svg` (24×24 -> 16×16)
const HEADER_SETTINGS_OPS: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M12 8.50011C10.067 8.50011 8.5 10.0671 8.5 12.0001C8.5 13.9331 10.067 15.5001 12 15.5001C13.933 15.5001 15.5 13.9331 15.5 12.0001C15.5 10.0671 13.933 8.50011 12 8.50011ZM10.5 12.0001C10.5 11.1717 11.1716 10.5001 12 10.5001C12.8284 10.5001 13.5 11.1717 13.5 12.0001C13.5 12.8285 12.8284 13.5001 12 13.5001C11.1716 13.5001 10.5 12.8285 10.5 12.0001Z",
        color: WHITE,
    },
    DrawOp::FillEvenOdd {
        path: "M12.9159 2.09705C12.3412 1.80098 11.6588 1.80098 11.0841 2.09705L3.83409 5.8319C3.16836 6.17485 2.75 6.86098 2.75 7.60985V16.3904C2.75 17.1392 3.16836 17.8254 3.83409 18.1683L11.0841 21.9032C11.6588 22.1992 12.3412 22.1992 12.9159 21.9032L20.1659 18.1683C20.8316 17.8254 21.25 17.1392 21.25 16.3904V7.60985C21.25 6.86098 20.8316 6.17485 20.1659 5.8319L12.9159 2.09705ZM4.75 7.60985L12 3.875L19.25 7.60985V16.3904L12 20.1252L4.75 16.3904V7.60985Z",
        color: WHITE,
    },
];

// Exact CapCut `:/FusionUI/res/window/winMinimizeBtn.svg` (32×32, `#D4D4D4`)
const HEADER_WIN_MINIMIZE_OPS: &[DrawOp] = &[DrawOp::FillNonZero {
    path: "M21 15.4995V16.5005H11V15.4995H21Z",
    color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
}];

// Exact CapCut `:/FusionUI/res/window/winMaximizeBtn.svg` (32×32, `#D4D4D4`)
const HEADER_WIN_MAXIMIZE_OPS: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M21 11V21H11V11H21ZM19.999 12.001H12.001V19.999H19.999V12.001Z",
    color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
}];

// Exact CapCut `:/FusionUI/res/window/winMaximizeBtn2.svg` (32×32 restore, `#D4D4D4`)
const HEADER_WIN_RESTORE_OPS: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M19.001 12.999V18V19.001V21H11V12.999H13H14.001H19.001ZM18 14H12.001V19.999H18V14Z",
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
    DrawOp::FillNonZero {
        path: "M19.001 18V19.001H21.001V11H13V12.999H14.001V12.001H20V18H19.001Z",
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
];

// Exact CapCut `:/FusionUI/res/window/winCloseBtn.svg` (32×32, `#D4D4D4`)
const HEADER_WIN_CLOSE_OPS: &[DrawOp] = &[DrawOp::FillNonZero {
    path: "M16.708 16L21 20.292L20.292 21L16 16.708L11.708 21L11 20.292L15.292 16L11 11.708L11.708 11L16 15.292L20.292 11L21 11.708L16.708 16Z",
    color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
}];

// Exact CapCut `:/HomeScene/resources/share_files_icon.svg` (16×16, `#FAFAFA`)
const SHARE_FILES_OPS: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M3.33325 4.00033H12.6666C13.0348 4.00033 13.3333 4.2988 13.3333 4.66699V8.7223C13.8119 8.80259 14.2617 8.96789 14.6666 9.20212V4.66699C14.6666 3.56242 13.7712 2.66699 12.6666 2.66699H3.33325C2.22868 2.66699 1.33325 3.56242 1.33325 4.66699V11.3337C1.33325 12.4382 2.22868 13.3337 3.33325 13.3337H8.72189C8.68552 13.1169 8.66659 12.8941 8.66659 12.667C8.66659 12.4399 8.68552 12.2171 8.72189 12.0003H3.33325C2.96506 12.0003 2.66659 11.7018 2.66659 11.3337V4.66699C2.66659 4.2988 2.96506 4.00033 3.33325 4.00033Z",
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
    DrawOp::FillNonZero {
        path: "M13.6666 12.0003C14.2189 12.0003 14.6666 11.5526 14.6666 11.0003C14.6666 10.448 14.2189 10.0003 13.6666 10.0003C13.142 10.0003 12.7118 10.4042 12.6699 10.9179L11.1615 11.7979C11.0155 11.7146 10.8466 11.667 10.6665 11.667C10.1143 11.667 9.66659 12.1147 9.66659 12.667C9.66659 13.2193 10.1143 13.667 10.6665 13.667C10.8466 13.667 11.0155 13.6194 11.1614 13.5361L12.6699 14.4161C12.7118 14.9298 13.1421 15.3337 13.6666 15.3337C14.2189 15.3337 14.6666 14.8859 14.6666 14.3337C14.6666 13.7814 14.2189 13.3337 13.6666 13.3337C13.4832 13.3337 13.3114 13.383 13.1636 13.4692L11.7885 12.667L13.1636 11.8648C13.3114 11.951 13.4832 12.0003 13.6666 12.0003Z",
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
    DrawOp::FillNonZero {
        path: "M10.208 8.289C10.4303 8.1607 10.4303 7.83995 10.208 7.71165L7.16659 5.95567C6.94436 5.82737 6.66659 5.98774 6.66659 6.24434V9.75631C6.66659 10.0129 6.94436 10.1733 7.16659 10.045L10.208 8.289Z",
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

// Exact CapCut `:/HomeScene/resources/menu_sort.svg` (14×12, `#FAFAFA`, stroke 1.4)
const SHARE_SORT_OPS: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M10.0388 0.870086L10.0388 11.1289L13.1165 8.11764",
        width: 1.4,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
    DrawOp::Stroke {
        path: "M0.883545 2H6.88354",
        width: 1.4,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
    DrawOp::Stroke {
        path: "M0.883545 6H6.88354",
        width: 1.4,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
    DrawOp::Stroke {
        path: "M0.883545 10H6.88354",
        width: 1.4,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

// Exact CapCut `:/HomeScene/resources/no_backuped.svg` (96×96, Share history empty cloud)
const SHARE_EMPTY_CLOUD_OPS: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M19.8,13h56c3.9,0,7,3.1,7,7v56c0,3.9-3.1,7-7,7h-56c-3.9,0-7-3.1-7-7V20C12.8,16.1,15.9,13,19.8,13z",
        color: Color32::from_rgb(0x34, 0x36, 0x3B),
    },
    DrawOp::FillNonZero {
        path: "M75.8,84C75.8,84,75.8,84,75.8,84l0-2c0.6,0,1.1-0.1,1.7-0.2l0.6,1.9C77.3,83.9,76.5,84,75.8,84z M73.8,84h-2v-2h2V84z M69.8,84h-2v-2h2V84z M65.8,84h-2v-2h2V84z M61.8,84h-2v-2h2V84z M57.8,84h-2v-2h2V84z M53.8,84h-2v-2h2V84z M49.8,84h-2v-2h2V84z M45.8,84h-2v-2h2V84z M41.8,84h-2v-2h2V84z M37.8,84h-2v-2h2V84z M33.8,84h-2v-2h2V84z M29.8,84h-2v-2h2V84z M25.8,84h-2v-2h2V84z M21.8,84h-2v-2h2V84z M17.5,83.7c-0.7-0.2-1.4-0.5-2.1-0.9l1.1-1.7c0.5,0.3,1,0.5,1.6,0.7L17.5,83.7z M80.1,82.7L79,81c0.5-0.3,0.9-0.7,1.3-1.1l1.5,1.3C81.3,81.8,80.7,82.3,80.1,82.7z M13.7,81.2c-0.5-0.6-0.9-1.2-1.2-1.9l1.8-0.8c0.2,0.5,0.5,1,0.9,1.4L13.7,81.2z M83,79.3l-1.8-0.8c0.2-0.5,0.4-1.1,0.5-1.6l2,0.3C83.6,77.9,83.4,78.6,83,79.3z M11.8,77.1c-0.1-0.4-0.1-0.8-0.1-1.1v-1h2v1c0,0.3,0,0.6,0.1,0.9L11.8,77.1z M83.8,75h-2v-2h2V75z M13.8,73h-2v-2h2V73z M83.8,71h-2v-2h2V71z M13.8,69h-2v-2h2V69z M83.8,67h-2v-2h2V67z M13.8,65h-2v-2h2V65z M83.8,63h-2v-2h2V63z M13.8,61h-2v-2h2V61z M83.8,59h-2v-2h2V59z M13.8,57h-2v-2h2V57z M83.8,55h-2v-2h2V55z M13.8,53h-2v-2h2V53z M83.8,51h-2v-2h2V51z M13.8,49h-2v-2h2V49z M83.8,47h-2v-2h2V47z M13.8,45h-2v-2h2V45z M83.8,43h-2v-2h2V43z M13.8,41h-2v-2h2V41z M83.8,39h-2v-2h2V39z M13.8,37h-2v-2h2V37z M83.8,35h-2v-2h2V35z M13.8,33h-2v-2h2V33z M83.8,31h-2v-2h2V31z M13.8,29h-2v-2h2V29z M83.8,27h-2v-2h2V27z M13.8,25h-2v-2h2V25z M83.8,23h-2v-2h2V23z M13.8,21h-2v-1c0-0.4,0-0.8,0.1-1.1l2,0.3c0,0.3-0.1,0.6-0.1,0.9V21z M81.7,19.1c-0.1-0.6-0.2-1.1-0.5-1.6l1.8-0.8c0.3,0.7,0.5,1.4,0.6,2.2L81.7,19.1z M14.3,17.5l-1.8-0.8c0.3-0.7,0.7-1.3,1.2-1.9l1.5,1.3C14.8,16.5,14.5,17,14.3,17.5z M80.3,16.1c-0.4-0.4-0.8-0.8-1.3-1.1l1.1-1.7c0.6,0.4,1.2,0.9,1.7,1.5L80.3,16.1z M16.5,15l-1.1-1.7c0.6-0.4,1.3-0.7,2.1-0.9l0.6,1.9C17.5,14.4,17,14.6,16.5,15z M77.5,14.2c-0.5-0.2-1.1-0.2-1.7-0.2l0-2c0.8,0,1.5,0.1,2.3,0.3L77.5,14.2z M73.8,14h-2v-2h2V14z M69.8,14h-2v-2h2V14z M65.8,14h-2v-2h2V14z M61.8,14h-2v-2h2V14z M57.8,14h-2v-2h2V14z M53.8,14h-2v-2h2V14z M49.8,14h-2v-2h2V14z M45.8,14h-2v-2h2V14z M41.8,14h-2v-2h2V14z M37.8,14h-2v-2h2V14z M33.8,14h-2v-2h2V14z M29.8,14h-2v-2h2V14z M25.8,14h-2v-2h2V14z M21.8,14h-2v-2h2V14z",
        color: Color32::from_rgb(0x60, 0x69, 0x73),
    },
    DrawOp::FillEvenOdd {
        path: "M81.2,9.1C81.6,9,81.9,9,82.2,9s0.7,0,1,0.1V5c-0.3,0-0.7,0-1,0s-0.7,0-1,0V9.1z M88.6,7.3l-2.9,2.9c0.5,0.4,1,0.9,1.4,1.4L90,8.7C89.6,8.2,89.1,7.7,88.6,7.3z M92.2,14h-4c0.1,0.3,0.1,0.7,0.1,1s0,0.7-0.1,1h4c0-0.3,0-0.7,0-1S92.2,14.3,92.2,14z",
        color: Color32::from_rgb(0x60, 0x69, 0x73),
    },
    DrawOp::FillEvenOdd {
        path: "M58.1,42.8c0,0.1,0,0.2,0,0.3c4.5,1.1,7.8,5.2,7.8,10c0,5.7-4.6,10.3-10.3,10.3H40c-5.7,0-10.3-4.6-10.3-10.3c0-4.8,3.3-8.9,7.8-10c0-0.1,0-0.2,0-0.3c0-5.7,4.6-10.3,10.3-10.3C53.5,32.5,58.1,37.1,58.1,42.8z",
        color: Color32::from_rgb(0x66, 0x68, 0x70),
    },
    DrawOp::FillEvenOdd {
        path: "M56.1,43L56.1,43L56,44.7l1.6,0.4c0.3,0.1,0.6,0.2,0.9,0.3l0.7-1.9c-0.4-0.1-0.7-0.2-1.1-0.3c0,0,0-0.1,0-0.1L56.1,43z M57.7,39.8l-1.9,0.6c-0.2-0.5-0.4-1-0.6-1.5l1.8-0.9C57.2,38.6,57.5,39.2,57.7,39.8z M55.8,36.3l-1.5,1.3c-0.3-0.4-0.7-0.8-1.2-1.2l1.3-1.5C54.8,35.3,55.3,35.8,55.8,36.3z M52.6,33.7l-0.9,1.8c-0.5-0.3-1-0.5-1.5-0.6l0.6-1.9C51.4,33.1,52,33.4,52.6,33.7z M48.8,32.5l-0.2,2c-0.3,0-0.5,0-0.8,0c-0.3,0-0.6,0-0.8,0l-0.2-2c0.3,0,0.7,0,1,0C48.1,32.5,48.4,32.5,48.8,32.5z M44.8,32.9l0.6,1.9c-0.5,0.2-1,0.4-1.5,0.6l-0.9-1.8C43.5,33.4,44.1,33.1,44.8,32.9z M41.2,34.8l1.3,1.5c-0.4,0.3-0.8,0.7-1.2,1.2l-1.5-1.3C40.2,35.8,40.7,35.3,41.2,34.8z M38.6,38l1.8,0.9c-0.3,0.5-0.5,1-0.6,1.5l-1.9-0.6C38.1,39.2,38.3,38.6,38.6,38z M36.3,43.5l0.7,1.9c0.3-0.1,0.6-0.2,0.9-0.3l1.6-0.4l0-1.6l0-0.1l-2,0c0,0,0,0.1,0,0.1C37.1,43.3,36.7,43.4,36.3,43.5z M37.4,42.9l2,0l0-0.1c0-0.3,0-0.6,0-0.8l-2-0.2C37.4,42.2,37.4,42.5,37.4,42.9C37.4,42.9,37.4,42.9,37.4,42.9z M58,41.8l-2,0.2c0,0.3,0,0.5,0,0.8l0,0.1l2,0c0,0,0-0.1,0-0.1C58.1,42.5,58.1,42.2,58,41.8z M61.2,44.5l-1.1,1.7c0.5,0.3,1,0.7,1.4,1.2l1.4-1.4C62.4,45.4,61.8,44.9,61.2,44.5z M64.3,47.8l-1.7,1c0.3,0.5,0.6,1.1,0.8,1.7l1.9-0.6C65,49.1,64.7,48.4,64.3,47.8z M65.8,52l-2,0.2c0,0.3,0,0.6,0,0.9c0,0.3,0,0.6,0,0.8l2,0.2c0-0.3,0-0.7,0-1C65.8,52.8,65.8,52.4,65.8,52z M65.4,56.2l-1.9-0.6c-0.2,0.5-0.4,1-0.6,1.5l1.8,0.9C64.9,57.4,65.2,56.8,65.4,56.2z M63.5,59.7L62,58.5c-0.3,0.4-0.7,0.8-1.2,1.2l1.3,1.5C62.6,60.7,63.1,60.2,63.5,59.7z M60.4,62.3l-0.9-1.8c-0.5,0.3-1,0.5-1.5,0.6l0.6,1.9C59.2,62.9,59.8,62.6,60.4,62.3z M56.5,63.5l-0.2-2c-0.3,0-0.5,0-0.8,0h-1v2h1C55.9,63.5,56.2,63.5,56.5,63.5z M52.6,63.5v-2h-1.9v2H52.6z M48.7,63.5v-2h-1.9v2H48.7z M44.9,63.5v-2h-1.9v2H44.9z M41,63.5v-2h-1c-0.3,0-0.6,0-0.8,0l-0.2,2c0.3,0,0.7,0,1,0H41z M37,63.1l0.6-1.9c-0.5-0.2-1-0.4-1.5-0.6l-0.9,1.8C35.7,62.6,36.4,62.9,37,63.1z M33.5,61.2l1.3-1.5c-0.4-0.3-0.8-0.7-1.2-1.2L32,59.7C32.4,60.2,32.9,60.7,33.5,61.2z M30.9,58l1.8-0.9c-0.3-0.5-0.5-1-0.6-1.5l-1.9,0.6C30.3,56.8,30.6,57.4,30.9,58z M29.7,54.2l2-0.2c0-0.3,0-0.5,0-0.8c0-0.3,0-0.6,0-0.9l-2-0.2c0,0.4-0.1,0.8-0.1,1.1C29.7,53.5,29.7,53.8,29.7,54.2z M30.2,49.8l1.9,0.6c0.2-0.6,0.5-1.1,0.8-1.7l-1.7-1C30.8,48.4,30.5,49.1,30.2,49.8z M32.6,46l1.4,1.4c0.4-0.4,0.9-0.8,1.4-1.2l-1.1-1.7C33.7,44.9,33.1,45.4,32.6,46z",
        color: Color32::from_rgb(0x8F, 0x96, 0xA2),
    },
];

// Exact CapCut `:/HomeScene/resources/btn_banner_left.svg` (`14×24`, `rx=4`, white `0.9` + black `0.8` chevron `1.8px`)
const BANNER_PILL_PATH: &str = "M4 0H10C12.2091 0 14 1.79086 14 4V20C14 22.2091 12.2091 24 10 24H4C1.79086 24 0 22.2091 0 20V4C0 1.79086 1.79086 0 4 0Z";
const BANNER_LEFT_OPS: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: BANNER_PILL_PATH,
        color: Color32::from_rgba_premultiplied(230, 230, 230, 230),
    },
    DrawOp::Stroke {
        path: "M7.52517 9.52513L5.05029 12L7.52517 14.4749",
        width: 1.8,
        color: Color32::from_rgba_premultiplied(0, 0, 0, 204),
    },
];

// Exact CapCut `:/HomeScene/resources/btn_banner_right.svg` (`14×24`, `rx=4`, white `0.9` + black `0.8` chevron `1.8px`)
const BANNER_RIGHT_OPS: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: BANNER_PILL_PATH,
        color: Color32::from_rgba_premultiplied(230, 230, 230, 230),
    },
    DrawOp::Stroke {
        path: "M6.47483 9.52513L8.94971 12L6.47483 14.4749",
        width: 1.8,
        color: Color32::from_rgba_premultiplied(0, 0, 0, 204),
    },
];

fn rasterize_icon(viewbox: f32, out_size: usize, ops: &[DrawOp]) -> ColorImage {
    rasterize_icon_rect_impl(viewbox, viewbox, out_size, out_size, ops, false)
}

/// Rasterizes vector `ops` with pure linear antialiasing and accurate RGBA colors (no white-on-black lift).
pub(crate) fn rasterize_linear_rect(
    vb_w: f32,
    vb_h: f32,
    out_w: usize,
    out_h: usize,
    ops: &[DrawOp],
) -> ColorImage {
    rasterize_icon_rect_impl(vb_w, vb_h, out_w, out_h, ops, true)
}

struct RasterScratch {
    /// Contiguous premultiplied RGBA (`[pr, pg, pb, a]`) supersampled grid reused across icons.
    buf: Vec<[f32; 4]>,
    xs_f32: Vec<f32>,
    xs_winding: Vec<(f32, i32)>,
}

impl RasterScratch {
    fn new() -> Self {
        Self {
            buf: Vec::new(),
            xs_f32: Vec::with_capacity(64),
            xs_winding: Vec::with_capacity(64),
        }
    }
}

std::thread_local! {
    static RASTER_SCRATCH: std::cell::RefCell<RasterScratch> =
        std::cell::RefCell::new(RasterScratch::new());
}

#[derive(Clone, Copy)]
struct ScanEdge {
    y_min: f32,
    y_max: f32,
    x_at_ymin: f32,
    dx_dy: f32,
    dir: i32,
}

#[inline]
fn color_to_premul(color: Color32) -> ([f32; 4], bool) {
    let a = color.a();
    if a == 255 {
        (
            [
                color.r() as f32 * (1.0 / 255.0),
                color.g() as f32 * (1.0 / 255.0),
                color.b() as f32 * (1.0 / 255.0),
                1.0,
            ],
            true,
        )
    } else if a == 0 {
        ([0.0; 4], false)
    } else {
        let sa = a as f32 * (1.0 / 255.0);
        let [sr, sg, sb, _] = color.to_srgba_unmultiplied();
        (
            [
                sr as f32 * (1.0 / 255.0) * sa,
                sg as f32 * (1.0 / 255.0) * sa,
                sb as f32 * (1.0 / 255.0) * sa,
                sa,
            ],
            false,
        )
    }
}

#[inline]
fn blend_premul(dst: &mut [f32; 4], src: [f32; 4], opaque: bool) {
    if opaque {
        *dst = src;
    } else if src[3] > 0.0 {
        let inv = 1.0 - src[3];
        dst[0] = src[0] + dst[0] * inv;
        dst[1] = src[1] + dst[1] * inv;
        dst[2] = src[2] + dst[2] * inv;
        dst[3] = src[3] + dst[3] * inv;
    }
}

#[inline]
fn span_bounds(x0: f32, x1: f32, grid_w: usize) -> (usize, usize) {
    // Subpixel `x` has center `sx = x + 0.5`; covered iff `x0 <= x + 0.5 <= x1`
    // <=> `ceil(x0 - 0.5) <= x <= floor(x1 - 0.5)`.
    let start = (x0 - 0.5).ceil().max(0.0) as usize;
    let end_incl = (x1 - 0.5).floor();
    if end_incl < 0.0 {
        return (0, 0);
    }
    let end = ((end_incl as usize) + 1).min(grid_w);
    (start.min(grid_w), end)
}

fn rasterize_icon_rect_impl(
    vb_w: f32,
    vb_h: f32,
    out_w: usize,
    out_h: usize,
    ops: &[DrawOp],
    linear_color: bool,
) -> ColorImage {
    let supersample = if linear_color {
        let max_dim = out_w.max(out_h);
        if max_dim <= 48 {
            8
        } else if max_dim >= 256 {
            2
        } else {
            4
        }
    } else {
        (128 / out_w.max(out_h)).max(4)
    };
    let grid_w = out_w * supersample;
    let grid_h = out_h * supersample;
    let grid_len = grid_w * grid_h;

    let scale_x = (grid_w as f32) / vb_w;
    let scale_y = (grid_h as f32) / vb_h;
    let scale = scale_x.min(scale_y);

    RASTER_SCRATCH.with(|cell| {
        let mut scratch = cell.borrow_mut();
        if scratch.buf.len() < grid_len {
            scratch.buf.resize(grid_len, [0.0; 4]);
        }
        let RasterScratch {
            buf,
            xs_f32,
            xs_winding,
        } = &mut *scratch;
        let buf = &mut buf[..grid_len];
        buf.fill([0.0; 4]);

        for &op in ops {
            match op {
                DrawOp::Ellipse {
                    cx,
                    cy,
                    rx,
                    ry,
                    color,
                } => {
                    let (src, opaque) = color_to_premul(color);
                    if src[3] <= 0.0 {
                        continue;
                    }
                    let scx = cx * scale_x;
                    let scy = cy * scale_y;
                    let srx = (rx * scale_x).max(0.5);
                    let sry = (ry * scale_y).max(0.5);
                    let inv_ry = 1.0 / sry;
                    let min_y = (scy - sry).floor().max(0.0) as usize;
                    let max_y = (scy + sry).ceil().min((grid_h - 1) as f32) as usize;
                    for y in min_y..=max_y {
                        let dy = (y as f32 + 0.5 - scy) * inv_ry;
                        let rem = 1.0 - dy * dy;
                        if rem < 0.0 {
                            continue;
                        }
                        let half_span = srx * rem.sqrt();
                        let (xs, xe) = span_bounds(scx - half_span, scx + half_span, grid_w);
                        if xs < xe {
                            let row = &mut buf[y * grid_w + xs..y * grid_w + xe];
                            if opaque {
                                row.fill(src);
                            } else {
                                for dst in row {
                                    blend_premul(dst, src, false);
                                }
                            }
                        }
                    }
                }
                DrawOp::FillEvenOdd { path, color } => {
                    let (src, opaque) = color_to_premul(color);
                    if src[3] <= 0.0 {
                        continue;
                    }
                    let subpaths = parse_and_flatten(path, scale_x, scale_y);
                    let (edges, y_lo, y_hi) = collect_edges(&subpaths);
                    if edges.is_empty() {
                        continue;
                    }
                    let y_start = (y_lo.floor().max(0.0) as usize).min(grid_h);
                    let y_end = (y_hi.ceil().max(0.0) as usize).min(grid_h);
                    for y in y_start..y_end {
                        let sy = y as f32 + 0.5;
                        xs_f32.clear();
                        for e in &edges {
                            if sy >= e.y_min && sy < e.y_max {
                                xs_f32.push(e.x_at_ymin + (sy - e.y_min) * e.dx_dy);
                            }
                        }
                        if xs_f32.len() < 2 {
                            continue;
                        }
                        xs_f32.sort_unstable_by(|a, b| a.total_cmp(b));
                        let row_off = y * grid_w;
                        for pair in xs_f32.chunks_exact(2) {
                            let (xs, xe) = span_bounds(pair[0], pair[1], grid_w);
                            if xs < xe {
                                let row = &mut buf[row_off + xs..row_off + xe];
                                if opaque {
                                    row.fill(src);
                                } else {
                                    for dst in row {
                                        blend_premul(dst, src, false);
                                    }
                                }
                            }
                        }
                    }
                }
                DrawOp::FillNonZero { path, color } => {
                    let (src, opaque) = color_to_premul(color);
                    if src[3] <= 0.0 {
                        continue;
                    }
                    let subpaths = parse_and_flatten(path, scale_x, scale_y);
                    let (edges, y_lo, y_hi) = collect_edges(&subpaths);
                    if edges.is_empty() {
                        continue;
                    }
                    let y_start = (y_lo.floor().max(0.0) as usize).min(grid_h);
                    let y_end = (y_hi.ceil().max(0.0) as usize).min(grid_h);
                    for y in y_start..y_end {
                        let sy = y as f32 + 0.5;
                        xs_winding.clear();
                        for e in &edges {
                            if sy >= e.y_min && sy < e.y_max {
                                xs_winding.push((e.x_at_ymin + (sy - e.y_min) * e.dx_dy, e.dir));
                            }
                        }
                        if xs_winding.len() < 2 {
                            continue;
                        }
                        xs_winding.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
                        let row_off = y * grid_w;
                        let mut winding = 0_i32;
                        for i in 0..xs_winding.len() - 1 {
                            winding += xs_winding[i].1;
                            if winding != 0 {
                                let (xs, xe) =
                                    span_bounds(xs_winding[i].0, xs_winding[i + 1].0, grid_w);
                                if xs < xe {
                                    let row = &mut buf[row_off + xs..row_off + xe];
                                    if opaque {
                                        row.fill(src);
                                    } else {
                                        for dst in row {
                                            blend_premul(dst, src, false);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                DrawOp::FillMultiLinearGradient {
                    path,
                    x0,
                    y0,
                    x1,
                    y1,
                    stops,
                } => {
                    let subpaths = parse_and_flatten(path, scale_x, scale_y);
                    let (edges, y_lo, y_hi) = collect_edges(&subpaths);
                    if edges.is_empty() {
                        continue;
                    }
                    let gx0 = x0 * scale_x;
                    let gy0 = y0 * scale_y;
                    let gdx = (x1 - x0) * scale_x;
                    let gdy = (y1 - y0) * scale_y;
                    let inv_glen_sq = 1.0 / (gdx * gdx + gdy * gdy).max(1e-6);
                    let y_start = (y_lo.floor().max(0.0) as usize).min(grid_h);
                    let y_end = (y_hi.ceil().max(0.0) as usize).min(grid_h);
                    for y in y_start..y_end {
                        let sy = y as f32 + 0.5;
                        xs_f32.clear();
                        for e in &edges {
                            if sy >= e.y_min && sy < e.y_max {
                                xs_f32.push(e.x_at_ymin + (sy - e.y_min) * e.dx_dy);
                            }
                        }
                        if xs_f32.len() < 2 {
                            continue;
                        }
                        xs_f32.sort_unstable_by(|a, b| a.total_cmp(b));
                        let row_off = y * grid_w;
                        let y_proj = (sy - gy0) * gdy;
                        for pair in xs_f32.chunks_exact(2) {
                            let (xs, xe) = span_bounds(pair[0], pair[1], grid_w);
                            for x in xs..xe {
                                let sx = x as f32 + 0.5;
                                let gt = (((sx - gx0) * gdx + y_proj) * inv_glen_sq).clamp(0.0, 1.0);
                                let (src, opaque) = color_to_premul(sample_gradient_stops(stops, gt));
                                blend_premul(&mut buf[row_off + x], src, opaque);
                            }
                        }
                    }
                }
                DrawOp::Stroke { path, width, color } => {
                    let (src, opaque) = color_to_premul(color);
                    if src[3] <= 0.0 {
                        continue;
                    }
                    let subpaths = parse_and_flatten(path, scale_x, scale_y);
                    let is_closed = path.trim_end().ends_with(['Z', 'z']);
                    let half_w = width * scale * 0.5;
                    let half_w_sq = half_w * half_w;
                    let mut segs: Vec<(f32, f32, f32, f32)> = Vec::new();
                    for sp in &subpaths {
                        for w in sp.windows(2) {
                            segs.push((w[0].0, w[0].1, w[1].0, w[1].1));
                        }
                        if is_closed && sp.len() >= 2 {
                            let l = *sp.last().unwrap();
                            let f = sp[0];
                            segs.push((l.0, l.1, f.0, f.1));
                        }
                    }
                    for &(x0, y0, x1, y1) in &segs {
                        let min_x = (x0.min(x1) - half_w).floor().max(0.0) as usize;
                        let max_x = (x0.max(x1) + half_w).ceil().min((grid_w - 1) as f32) as usize;
                        let min_y = (y0.min(y1) - half_w).floor().max(0.0) as usize;
                        let max_y = (y0.max(y1) + half_w).ceil().min((grid_h - 1) as f32) as usize;
                        let dx = x1 - x0;
                        let dy = y1 - y0;
                        let len_sq = dx * dx + dy * dy;
                        let inv_len_sq = if len_sq > 1e-6 { 1.0 / len_sq } else { 0.0 };
                        for y in min_y..=max_y {
                            let py_rel = y as f32 + 0.5 - y0;
                            let py_dy = py_rel * dy;
                            let row = &mut buf[y * grid_w..y * grid_w + grid_w];
                            for (x, dst) in row[min_x..=max_x].iter_mut().enumerate() {
                                let px_rel = (min_x + x) as f32 + 0.5 - x0;
                                let t = if inv_len_sq > 0.0 {
                                    ((px_rel * dx + py_dy) * inv_len_sq).clamp(0.0, 1.0)
                                } else {
                                    0.0
                                };
                                let ex = px_rel - t * dx;
                                let ey = py_rel - t * dy;
                                if ex * ex + ey * ey <= half_w_sq {
                                    blend_premul(dst, src, opaque);
                                }
                            }
                        }
                    }
                }
            }
        }

        // Box-filter down from supersampled premultiplied `[pr, pg, pb, a]` grid to exact
        // physical pixels, applying dark-mode white-on-black coverage lift (`2*c - c²`).
        let dark_mode_lift = |c: f32| -> f32 {
            let c = c.clamp(0.0, 1.0);
            2.0 * c - c * c
        };
        let mut rgba = vec![0u8; out_w * out_h * 4];
        let inv_samples = 1.0 / ((supersample * supersample) as f32);
        let keep_linear = linear_color
            || ops
                .iter()
                .any(|op| matches!(op, DrawOp::FillMultiLinearGradient { .. }));
        for oy in 0..out_h {
            let oy_base = oy * supersample;
            let dst_row = oy * out_w * 4;
            for ox in 0..out_w {
                let ox_base = ox * supersample;
                let mut pr = 0.0_f32;
                let mut pg = 0.0_f32;
                let mut pb = 0.0_f32;
                let mut pa = 0.0_f32;
                for sy in 0..supersample {
                    let row = &buf[(oy_base + sy) * grid_w + ox_base
                        ..(oy_base + sy) * grid_w + ox_base + supersample];
                    for p in row {
                        pr += p[0];
                        pg += p[1];
                        pb += p[2];
                        pa += p[3];
                    }
                }
                let avg_a = (pa * inv_samples).clamp(0.0, 1.0);
                if avg_a > 1e-4 {
                    let inv_pa = 1.0 / pa;
                    let off = dst_row + ox * 4;
                    if keep_linear {
                        rgba[off] = ((pr * inv_pa).clamp(0.0, 1.0) * 255.0).round() as u8;
                        rgba[off + 1] = ((pg * inv_pa).clamp(0.0, 1.0) * 255.0).round() as u8;
                        rgba[off + 2] = ((pb * inv_pa).clamp(0.0, 1.0) * 255.0).round() as u8;
                        rgba[off + 3] = (avg_a * 255.0).round() as u8;
                    } else {
                        rgba[off] = (dark_mode_lift(pr * inv_pa) * 255.0).round() as u8;
                        rgba[off + 1] = (dark_mode_lift(pg * inv_pa) * 255.0).round() as u8;
                        rgba[off + 2] = (dark_mode_lift(pb * inv_pa) * 255.0).round() as u8;
                        rgba[off + 3] = (dark_mode_lift(avg_a) * 255.0).round() as u8;
                    }
                }
            }
        }
        ColorImage::from_rgba_unmultiplied([out_w, out_h], &rgba)
    })
}

fn sample_gradient_stops(stops: &[(f32, [u8; 4])], t: f32) -> Color32 {
    if stops.is_empty() {
        return Color32::TRANSPARENT;
    }
    if t <= stops[0].0 {
        let c = stops[0].1;
        return Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]);
    }
    for w in stops.windows(2) {
        let (t0, c0) = w[0];
        let (t1, c1) = w[1];
        if t <= t1 {
            let f = if (t1 - t0).abs() > 1e-6 {
                ((t - t0) / (t1 - t0)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let lerp = |a: u8, b: u8| -> u8 { (a as f32 + (b as f32 - a as f32) * f).round() as u8 };
            return Color32::from_rgba_unmultiplied(
                lerp(c0[0], c1[0]),
                lerp(c0[1], c1[1]),
                lerp(c0[2], c1[2]),
                lerp(c0[3], c1[3]),
            );
        }
    }
    let c = stops.last().unwrap().1;
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

fn collect_edges(subpaths: &[Vec<(f32, f32)>]) -> (Vec<ScanEdge>, f32, f32) {
    let mut edges = Vec::new();
    let mut y_lo = f32::INFINITY;
    let mut y_hi = f32::NEG_INFINITY;
    let mut push_edge = |x0: f32, y0: f32, x1: f32, y1: f32| {
        let dy = y1 - y0;
        if dy.abs() <= 1e-6 {
            return;
        }
        let (y_min, y_max, x_at_ymin, dir) = if y1 > y0 {
            (y0, y1, x0, 1)
        } else {
            (y1, y0, x1, -1)
        };
        y_lo = y_lo.min(y_min);
        y_hi = y_hi.max(y_max);
        edges.push(ScanEdge {
            y_min,
            y_max,
            x_at_ymin,
            dx_dy: (x1 - x0) / dy,
            dir,
        });
    };
    for sp in subpaths {
        if sp.len() < 2 {
            continue;
        }
        for w in sp.windows(2) {
            push_edge(w[0].0, w[0].1, w[1].0, w[1].1);
        }
        let (lx, ly) = *sp.last().unwrap();
        let (fx, fy) = sp[0];
        push_edge(lx, ly, fx, fy);
    }
    (edges, y_lo, y_hi)
}

/// Parses an SVG path containing `M/L/H/V/C/S/Z` commands and flattens cubics to polylines.
fn parse_and_flatten(d: &str, scale_x: f32, scale_y: f32) -> Vec<Vec<(f32, f32)>> {
    let bytes = d.as_bytes();
    let mut i = 0usize;
    let mut cmd = 0u8;
    let mut cx = 0.0_f32;
    let mut cy = 0.0_f32;
    let mut sx = 0.0_f32;
    let mut sy = 0.0_f32;
    let mut last_c2x = 0.0_f32;
    let mut last_c2y = 0.0_f32;
    let mut prev_cubic = false;
    let mut subpaths: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut cur: Vec<(f32, f32)> = Vec::new();

    let skip_sep = |idx: &mut usize| {
        while *idx < bytes.len()
            && matches!(bytes[*idx], b' ' | b'\t' | b'\r' | b'\n' | b',')
        {
            *idx += 1;
        }
    };

    let read_num = |idx: &mut usize| -> Option<f32> {
        skip_sep(idx);
        let start = *idx;
        if *idx < bytes.len() && matches!(bytes[*idx], b'+' | b'-') {
            *idx += 1;
        }
        let mut saw_digit = false;
        while *idx < bytes.len() && bytes[*idx].is_ascii_digit() {
            saw_digit = true;
            *idx += 1;
        }
        if *idx < bytes.len() && bytes[*idx] == b'.' {
            *idx += 1;
            while *idx < bytes.len() && bytes[*idx].is_ascii_digit() {
                saw_digit = true;
                *idx += 1;
            }
        }
        if !saw_digit {
            *idx = start;
            return None;
        }
        if *idx < bytes.len() && matches!(bytes[*idx], b'e' | b'E') {
            let exp_start = *idx;
            *idx += 1;
            if *idx < bytes.len() && matches!(bytes[*idx], b'+' | b'-') {
                *idx += 1;
            }
            let mut exp_digits = false;
            while *idx < bytes.len() && bytes[*idx].is_ascii_digit() {
                exp_digits = true;
                *idx += 1;
            }
            if !exp_digits {
                *idx = exp_start;
            }
        }
        d[start..*idx].parse::<f32>().ok()
    };

    loop {
        skip_sep(&mut i);
        if i >= bytes.len() {
            break;
        }
        if bytes[i].is_ascii_alphabetic() {
            cmd = bytes[i];
            i += 1;
        }
        match cmd {
            b'M' | b'm' => {
                if !cur.is_empty() {
                    subpaths.push(std::mem::take(&mut cur));
                }
                let (Some(x), Some(y)) = (read_num(&mut i), read_num(&mut i)) else {
                    break;
                };
                if cmd == b'm' {
                    cx += x;
                    cy += y;
                } else {
                    cx = x;
                    cy = y;
                }
                sx = cx;
                sy = cy;
                cur.push((cx * scale_x, cy * scale_y));
                cmd = if cmd == b'm' { b'l' } else { b'L' };
                prev_cubic = false;
            }
            b'L' | b'l' => {
                let (Some(x), Some(y)) = (read_num(&mut i), read_num(&mut i)) else {
                    break;
                };
                if cmd == b'l' {
                    cx += x;
                    cy += y;
                } else {
                    cx = x;
                    cy = y;
                }
                cur.push((cx * scale_x, cy * scale_y));
                prev_cubic = false;
            }
            b'H' | b'h' => {
                let Some(x) = read_num(&mut i) else {
                    break;
                };
                cx = if cmd == b'h' { cx + x } else { x };
                cur.push((cx * scale_x, cy * scale_y));
                prev_cubic = false;
            }
            b'V' | b'v' => {
                let Some(y) = read_num(&mut i) else {
                    break;
                };
                cy = if cmd == b'v' { cy + y } else { y };
                cur.push((cx * scale_x, cy * scale_y));
                prev_cubic = false;
            }
            b'C' | b'c' => {
                let (Some(x1), Some(y1), Some(x2), Some(y2), Some(x3), Some(y3)) = (
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                ) else {
                    break;
                };
                let (p0x, p0y) = (cx, cy);
                let (p1x, p1y, p2x, p2y, p3x, p3y) = if cmd == b'c' {
                    (cx + x1, cy + y1, cx + x2, cy + y2, cx + x3, cy + y3)
                } else {
                    (x1, y1, x2, y2, x3, y3)
                };
                const STEPS: usize = 16;
                for s in 1..=STEPS {
                    let t = s as f32 / STEPS as f32;
                    let mt = 1.0 - t;
                    let mt2 = mt * mt;
                    let t2 = t * t;
                    let bx = mt2 * mt * p0x
                        + 3.0 * mt2 * t * p1x
                        + 3.0 * mt * t2 * p2x
                        + t2 * t * p3x;
                    let by = mt2 * mt * p0y
                        + 3.0 * mt2 * t * p1y
                        + 3.0 * mt * t2 * p2y
                        + t2 * t * p3y;
                    cur.push((bx * scale_x, by * scale_y));
                }
                cx = p3x;
                cy = p3y;
                last_c2x = p2x;
                last_c2y = p2y;
                prev_cubic = true;
            }
            b'S' | b's' => {
                let (Some(x2), Some(y2), Some(x3), Some(y3)) = (
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                ) else {
                    break;
                };
                let (p0x, p0y) = (cx, cy);
                let (p1x, p1y) = if prev_cubic {
                    (2.0 * cx - last_c2x, 2.0 * cy - last_c2y)
                } else {
                    (cx, cy)
                };
                let (p2x, p2y, p3x, p3y) = if cmd == b's' {
                    (cx + x2, cy + y2, cx + x3, cy + y3)
                } else {
                    (x2, y2, x3, y3)
                };
                const STEPS: usize = 16;
                for s in 1..=STEPS {
                    let t = s as f32 / STEPS as f32;
                    let mt = 1.0 - t;
                    let mt2 = mt * mt;
                    let t2 = t * t;
                    let bx = mt2 * mt * p0x
                        + 3.0 * mt2 * t * p1x
                        + 3.0 * mt * t2 * p2x
                        + t2 * t * p3x;
                    let by = mt2 * mt * p0y
                        + 3.0 * mt2 * t * p1y
                        + 3.0 * mt * t2 * p2y
                        + t2 * t * p3y;
                    cur.push((bx * scale_x, by * scale_y));
                }
                cx = p3x;
                cy = p3y;
                last_c2x = p2x;
                last_c2y = p2y;
                prev_cubic = true;
            }
            b'Z' | b'z' => {
                cx = sx;
                cy = sy;
                if !cur.is_empty() {
                    subpaths.push(std::mem::take(&mut cur));
                }
                cmd = 0;
                prev_cubic = false;
            }
            _ => break,
        }
    }
    if !cur.is_empty() {
        subpaths.push(cur);
    }
    subpaths
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha_sum(img: &ColorImage) -> u64 {
        img.pixels().iter().map(|p| p.a() as u64).sum()
    }

    fn pixel_alpha(img: &ColorImage, x: usize, y: usize) -> u8 {
        let w = img.width();
        img.pixels()[y * w + x].a()
    }

    #[test]
    fn selected_icons_are_solid_filled_and_unselected_are_outlined() {
        let home_n = rasterize_icon(16.0, 32, HOME_NORMAL_OPS);
        let home_s = rasterize_icon(16.0, 32, HOME_SELECTED_OPS);
        assert!(alpha_sum(&home_s) > alpha_sum(&home_n) * 3 / 2);
        // Hollow interior in normal Home (8, 7) -> (16, 14) in 32×32; solid in selected Home
        assert_eq!(pixel_alpha(&home_n, 16, 14), 0);
        assert_eq!(pixel_alpha(&home_s, 16, 14), 255);

        let tmpl_n = rasterize_icon(16.0, 32, TEMPLATES_NORMAL_OPS);
        let tmpl_s = rasterize_icon(16.0, 32, TEMPLATES_SELECTED_OPS);
        assert_eq!(pixel_alpha(&tmpl_n, 11, 16), 0);
        assert_eq!(pixel_alpha(&tmpl_s, 11, 16), 255);

        // At 1× (16×16) dark-mode coverage lift keeps thin 1.32px strokes bright (alpha >= 215, matching CapCut's ~199/226)
        let tmpl_1x = rasterize_icon(16.0, 16, TEMPLATES_NORMAL_OPS);
        assert!(pixel_alpha(&tmpl_1x, 1, 8) >= 215);
        assert!(pixel_alpha(&tmpl_1x, 2, 8) >= 215);
        assert_eq!(pixel_alpha(&tmpl_1x, 5, 8), 0);

        let vid_n = rasterize_icon(16.0, 32, VIDEO_STUDIO_NORMAL_OPS);
        let vid_s = rasterize_icon(16.0, 32, VIDEO_STUDIO_SELECTED_OPS);
        assert!(alpha_sum(&vid_s) > alpha_sum(&vid_n));

        let des_n = rasterize_icon(16.0, 32, DESIGN_STUDIO_NORMAL_OPS);
        let des_s = rasterize_icon(16.0, 32, DESIGN_STUDIO_SELECTED_OPS);
        assert!(alpha_sum(&des_s) > alpha_sum(&des_n));

        let lib_n = rasterize_icon(16.0, 32, LIBRARY_NORMAL_OPS);
        let lib_s = rasterize_icon(16.0, 32, LIBRARY_SELECTED_OPS);
        assert_eq!(pixel_alpha(&lib_n, 16, 14), 0);
        assert_eq!(pixel_alpha(&lib_s, 16, 14), 255);
        // Cutout pill bar at (5.5, 10.16) -> (11, 20) in 32×32 is hollow in selected Library
        assert_eq!(pixel_alpha(&lib_s, 11, 20), 0);

        let mt_n = rasterize_icon(16.0, 32, MORE_TOOLS_NORMAL_OPS);
        let mt_s = rasterize_icon(16.0, 32, MORE_TOOLS_SELECTED_OPS);
        assert_eq!(pixel_alpha(&mt_n, 9, 9), 0);
        assert_eq!(pixel_alpha(&mt_s, 9, 9), 255);
    }

    #[test]
    fn all_remaining_sidebar_icons_rasterize_cleanly() {
        for out_size in [16, 32] {
            for (vb, ops) in [
                (16.0, CREATE_WITH_AI_OPS),
                (16.0, MARKETING_TOOLS_OPS),
            ] {
                let img = rasterize_icon(vb, out_size, ops);
                let min_alpha = if out_size == 16 { 1_500 } else { 5_000 };
                assert!(alpha_sum(&img) > min_alpha, "icon rasterized unexpectedly empty");
            }
        }
        let diamond = rasterize_linear_rect(14.0, 14.0, 18, 18, PRO_DIAMOND_OPS);
        assert!(alpha_sum(&diamond) > 12_000, "diamond icon rasterized unexpectedly empty");
        // Regression guard for CapCut REA `ultra_subscribed.svg` at 18×18:
        // - pastel pink-lavender on left facet
        // - vivid cyan-green on right facet
        // - crisp transparent 4-point star cutout in center
        // - crisp white checkmark at bottom-right
        let left_pink = diamond.pixels()[6 * 18 + 4];
        assert!(left_pink.a() > 200 && left_pink.r() > 190 && left_pink.b() > 200, "expected pastel pink-lavender on left");
        let right_cyan_green = diamond.pixels()[6 * 18 + 13];
        assert!(right_cyan_green.a() > 200 && right_cyan_green.g() > 190, "expected vivid cyan-green on right");
        let star_center = diamond.pixels()[6 * 18 + 9];
        assert!(star_center.a() < 40, "expected transparent 4-point star cutout in center of Ultra diamond");
        let check_px = diamond.pixels()[13 * 18 + 12];
        assert!(check_px.a() > 160 && check_px.r() > 200 && check_px.g() > 200 && check_px.b() > 200, "expected crisp white checkmark at bottom-right");
        let sw = rasterize_icon(24.0, 24, SWITCH_EDITION_OPS);
        assert!(alpha_sum(&sw) > 3_000, "switch icon rasterized unexpectedly empty");
        let inv = rasterize_icon(18.0, 18, INVITE_FRIENDS_OPS);
        assert!(alpha_sum(&inv) > 6_000, "invite friends icon rasterized unexpectedly empty");
        let arr = rasterize_icon(12.0, 12, ARROW_DOWN_OPS);
        assert!(alpha_sum(&arr) > 4_000, "arrow_down icon rasterized unexpectedly empty");
        let sp = rasterize_linear_rect(26.0, 26.0, 26, 26, START_PROJECT_OPS);
        assert!(alpha_sum(&sp) > 60_000, "start_project icon rasterized unexpectedly empty");
        // Center of `+` cutout (13, 13) must be transparent so the cyan banner shines through
        assert_eq!(pixel_alpha(&sp, 13, 13), 0);
        // Solid corner body (6, 6) must be opaque
        assert_eq!(pixel_alpha(&sp, 6, 6), 255);
        // Projects toolbar & empty.svg icons rasterize cleanly
        assert!(alpha_sum(&rasterize_linear_rect(24.0, 24.0, 24, 24, PROJECTS_SEARCH_OPS)) > 4_000);
        assert!(alpha_sum(&rasterize_linear_rect(16.0, 16.0, 16, 16, PROJECTS_SEARCH_GREY_OPS)) > 4_000);
        assert!(alpha_sum(&rasterize_linear_rect(12.0, 12.0, 12, 12, PROJECTS_SEARCH_CLOSE_OPS)) > 15_000);
        assert!(alpha_sum(&rasterize_linear_rect(18.0, 16.0, 20, 20, PROJECTS_GRID_OPS)) > 12_000);
        assert!(alpha_sum(&rasterize_linear_rect(20.0, 20.0, 20, 20, PROJECTS_LIST_OPS)) > 15_000);
        assert!(alpha_sum(&rasterize_linear_rect(9.0, 16.0, 8, 16, PROJECTS_CHEVRON_OPS)) > 1_500);
        assert!(alpha_sum(&rasterize_linear_rect(8.0, 16.0, 8, 16, PROJECTS_CHEVRON_UP_OPS)) > 1_500);
        assert!(alpha_sum(&rasterize_linear_rect(28.0, 28.0, 28, 28, PROJECTS_MENU_CHECK_OPS)) > 2_000);
        assert!(alpha_sum(&rasterize_linear_rect(16.0, 16.0, 16, 16, PROJECTS_TRASH_OPS)) > 8_000);
        assert!(alpha_sum(&rasterize_linear_rect(100.0, 66.0, 100, 66, PROJECTS_EMPTY_OPS)) > 80_000);
        // Trash window (`RecycleBinView.qml`) clear-all + empty-state SVGs rasterize cleanly
        assert!(alpha_sum(&rasterize_linear_rect(24.0, 24.0, 24, 24, TRASH_CLEAR_ALL_OPS)) > 8_000);
        assert!(alpha_sum(&rasterize_linear_rect(48.0, 49.0, 48, 49, TRASH_EMPTY_OPS)) > 20_000);
        // Top-right header utility & window control SVGs rasterize cleanly
        assert!(alpha_sum(&rasterize_linear_rect(24.0, 24.0, 16, 16, HEADER_SHARE_OPS)) > 6_000);
        assert!(alpha_sum(&rasterize_linear_rect(24.0, 24.0, 16, 16, HEADER_UPDATE_OPS)) > 10_000);
        assert!(alpha_sum(&rasterize_linear_rect(24.0, 24.0, 16, 16, HEADER_FEEDBACK_OPS)) > 10_000);
        assert!(alpha_sum(&rasterize_linear_rect(24.0, 24.0, 16, 16, HEADER_SETTINGS_OPS)) > 10_000);
        assert!(alpha_sum(&rasterize_linear_rect(32.0, 32.0, 32, 32, HEADER_WIN_MINIMIZE_OPS)) > 2_000);
        assert!(alpha_sum(&rasterize_linear_rect(32.0, 32.0, 32, 32, HEADER_WIN_MAXIMIZE_OPS)) > 8_000);
        assert!(alpha_sum(&rasterize_linear_rect(32.0, 32.0, 32, 32, HEADER_WIN_RESTORE_OPS)) > 8_000);
        assert!(alpha_sum(&rasterize_linear_rect(32.0, 32.0, 32, 32, HEADER_WIN_CLOSE_OPS)) > 4_000);
        // Share history modal SVGs (`share_files_icon.svg`, `menu_sort.svg`, `no_backuped.svg`)
        assert!(alpha_sum(&rasterize_linear_rect(16.0, 16.0, 16, 16, SHARE_FILES_OPS)) > 12_000);
        assert!(alpha_sum(&rasterize_linear_rect(14.0, 12.0, 14, 12, SHARE_SORT_OPS)) > 4_000);
        assert!(alpha_sum(&rasterize_linear_rect(96.0, 96.0, 96, 96, SHARE_EMPTY_CLOUD_OPS)) > 1_000_000);
        // Sidebar promo carousel hover arrow pills (`btn_banner_left.svg`, `btn_banner_right.svg`)
        assert!(alpha_sum(&rasterize_linear_rect(14.0, 24.0, 14, 24, BANNER_LEFT_OPS)) > 60_000);
        assert!(alpha_sum(&rasterize_linear_rect(14.0, 24.0, 14, 24, BANNER_RIGHT_OPS)) > 60_000);
        // Home project card & context menu SVGs (`more_btn.svg`, `D.svg`)
        let more_18 = rasterize_icon(18.0, 18, DRAFT_MORE_BTN_OPS);
        assert!(alpha_sum(&more_18) > 1_200);
        assert!(pixel_alpha(&more_18, 9, 9) > 180, "center dot of more_btn.svg must be opaque");
        let key_d = rasterize_linear_rect(24.0, 28.0, 22, 26, MENU_SHORTCUT_D_OPS);
        assert!(alpha_sum(&key_d) > 6_000);
        assert_eq!(pixel_alpha(&key_d, 11, 13), 0, "inner counter of D.svg must remain transparent");
        // Home multi-select & floating action pill SVGs (`multiselected.svg`, `multiunselected.svg`,
        // `multi_selected.svg`, `part_selected.svg`, `delete.svg`, `cancel.svg`)
        let ms = rasterize_linear_rect(18.0, 18.0, 18, 18, DRAFT_MULTI_SELECTED_OPS);
        assert!(alpha_sum(&ms) > 35_000);
        let mu = rasterize_linear_rect(18.0, 18.0, 18, 18, DRAFT_MULTI_UNSELECTED_OPS);
        assert!(alpha_sum(&mu) > 25_000);
        assert!(alpha_sum(&rasterize_linear_rect(12.0, 12.0, 12, 12, MULTI_CB_CHECKED_OPS)) > 25_000);
        assert!(alpha_sum(&rasterize_linear_rect(12.0, 12.0, 12, 12, MULTI_CB_PARTIAL_OPS)) > 25_000);
        assert!(alpha_sum(&rasterize_linear_rect(24.0, 24.0, 24, 24, MULTI_BAR_DELETE_OPS)) > 8_000);
        let cancel = rasterize_linear_rect(24.0, 24.0, 24, 24, MULTI_BAR_CANCEL_OPS);
        assert!(alpha_sum(&cancel) > 25_000);
        assert!(
            pixel_alpha(&cancel, 12, 12) < 20,
            "center of X cutout in cancel.svg must be transparent"
        );
        assert!(
            pixel_alpha(&cancel, 12, 7) > 200,
            "solid dark circle body of cancel.svg must be opaque"
        );
    }

    #[test]
    fn binary_icon_cache_roundtrip_and_corruption_fallback_are_exact() {
        let img_a = rasterize_icon(16.0, 16, HOME_NORMAL_OPS);
        let img_b = rasterize_linear_rect(14.0, 14.0, 18, 18, PRO_DIAMOND_OPS);
        let cursor = egui::CustomCursorImage {
            rgba: Arc::from(vec![0x11u8, 0x22, 0x33, 0xFF, 0xAA, 0xBB, 0xCC, 0x80, 0, 0, 0, 0, 255, 255, 255, 255]),
            size: [2, 2],
            hotspot: [1, 0],
        };
        let scale_key = 100u32;
        let spec_hash = 0x1234_5678_9ABC_DEF0u64;
        let bytes = serialize_icon_cache(scale_key, spec_hash, &[&img_a, &img_b], &[&cursor]);

        let dir = std::env::temp_dir().join(format!(
            "alurstudio_icon_cache_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("test_v1_100_123456789abcdef0.bin");
        let stale = dir.join("test_v1_100_0000000000000000.bin");
        std::fs::create_dir_all(&dir).expect("create temp dir");
        std::fs::write(&stale, b"stale").expect("write stale cache");

        save_icon_cache_bytes_to_path(&path, "test_v1_100_", &bytes);
        assert!(path.is_file());
        assert!(!stale.exists(), "older cache hash with matching prefix must be pruned");

        let dims = [(16, 16), (18, 18)];
        let loaded = load_icon_cache_from_path(&path, scale_key, spec_hash, &dims, 1)
            .expect("valid cache must decode");
        assert_eq!(loaded.images[0].resolution(), img_a.resolution());
        assert_eq!(loaded.images[0].pixels(), img_a.pixels());
        assert_eq!(loaded.images[1].resolution(), img_b.resolution());
        assert_eq!(loaded.images[1].pixels(), img_b.pixels());
        assert_eq!(loaded.cursors[0].size, cursor.size);
        assert_eq!(loaded.cursors[0].hotspot, cursor.hotspot);
        assert_eq!(loaded.cursors[0].rgba.as_ref(), cursor.rgba.as_ref());

        // Mismatched hash, scale, dimensions, or cursor count must return None cleanly.
        assert!(load_icon_cache_from_path(&path, scale_key, spec_hash ^ 1, &dims, 1).is_none());
        assert!(load_icon_cache_from_path(&path, scale_key + 25, spec_hash, &dims, 1).is_none());
        assert!(load_icon_cache_from_path(&path, scale_key, spec_hash, &[(16, 16)], 1).is_none());
        assert!(load_icon_cache_from_path(&path, scale_key, spec_hash, &dims, 0).is_none());

        // Single flipped payload bit must be caught by checksum.
        let mut flipped = bytes.clone();
        let last = flipped.len() - 1;
        flipped[last] ^= 0x01;
        let bad_path = dir.join("corrupt_bit.bin");
        std::fs::write(&bad_path, &flipped).expect("write flipped cache");
        assert!(load_icon_cache_from_path(&bad_path, scale_key, spec_hash, &dims, 1).is_none());

        // Truncated file must return None cleanly without panic.
        let trunc_path = dir.join("truncated.bin");
        std::fs::write(&trunc_path, &bytes[..bytes.len() - 7]).expect("write truncated cache");
        assert!(load_icon_cache_from_path(&trunc_path, scale_key, spec_hash, &dims, 1).is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
