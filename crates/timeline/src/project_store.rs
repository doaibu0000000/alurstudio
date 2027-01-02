//! CapCut Desktop `10.1.0.4336`-compatible crash-safe atomic project storage (`root_meta_info.json`,
//! per-draft `draft_content.json` + `.bak`, `draft_meta_info.json` + `.bak`, `draft_cover.png`,
//! and `.recycle_bin` 30-day Trash).
//!
//! Zero external crates (`AGENTS.md` compliance): self-contained RFC 8259 UTF-8 JSON codec,
//! atomic `.tmp` + `sync_all()` + `.bak` rotation resilient to sudden power loss, self-healing
//! directory discovery, and lossless `EditorWorkspaceState` round-trip serialization.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use capcut_core::editor::{
    AudioFillChannelMode, EditorLayoutMode, ImportedMediaAsset, MediaAssetKind, ProjectDetails,
    ScalarKeyframe, TransformKeyframes, VideoBlendMode, VideoBlendSettings,
    VideoEnhanceQualityLevel, VideoOpticalFlowFps, VideoReduceNoiseLevel, VideoStabilizeLevel,
    VideoTransform,
};

use crate::ai_avatar::{AiAvatarBackground, AiAvatarFrameMode};
use crate::clip::{
    AiRemoveBrushStroke, AudioBasicSettings, CaptionBackgroundWrapMode, CaptionCaseMode,
    CaptionClip, CaptionGlowStyle, CaptionStyle, CaptionTextAlignment, ClipCropRect,
    ClipExtendedMeta, ClipFilterSpec, ClipQuickTools, ClipStickerSpec, ClipTemplateSpec,
    ClipTransitionSpec,
    RelightLightSlot, SavedTextPreset, SpeedCurvePoint, TextMotionTrackKeyframe, TextOverlayKind,
    TextTrackingDirection, TextTrackingMode, TimelineClip, VideoBasicEffects,
};
use crate::custom_removal::CustomRemovalStroke;
use crate::linkage::MainTrackLinkageSettings;
use crate::markers::TimelineMarker;
use crate::multi_timeline::{TimelineTabEntry, TimelineTabSnapshot};
use crate::text_basic_ops::TextColorKeyframe;
use crate::track::{
    AudioTrackHeaderState, AudioWaveformSize, MainTrackHeaderState, OverlayTrackHeaderState,
    TimelineSelectTool, TimelineToolState, TrackHeightMode,
};
use crate::workspace::EditorWorkspaceState;

/// CapCut `10.1.0.4336` Trash retention window (`30 days` in microseconds).
pub const TRASH_RETENTION_DAYS: u64 = 30;
pub const TRASH_RETENTION_US: u64 = TRASH_RETENTION_DAYS * 86_400 * 1_000_000;
const SCHEMA_VERSION: u32 = 1;
const RECYCLE_BIN_DIR: &str = ".recycle_bin";
const ROOT_META_FILE: &str = "root_meta_info.json";
const DRAFT_META_FILE: &str = "draft_meta_info.json";
const DRAFT_CONTENT_FILE: &str = "draft_content.json";
pub const DRAFT_COVER_FILE: &str = "draft_cover.png";

/// Summary metadata for a saved or trashed local project displayed on the Home `Projects`
/// grid/list and inside `Trash` (`RecycleBinView`), matching CapCut `root_meta_info.json`.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedProjectSummary {
    pub draft_id: String,
    pub draft_name: String,
    pub folder_name: String,
    pub folder_path: String,
    pub cover_path: Option<String>,
    pub created_at_us: u64,
    pub modified_at_us: u64,
    pub duration_secs: f64,
    pub materials_bytes: u64,
    pub deleted_at_us: Option<u64>,
}

impl SavedProjectSummary {
    /// Human-readable size matching CapCut Screenshot 5 (`10.8M`, `512K`, `0B`).
    #[must_use]
    pub fn formatted_size(&self) -> String {
        format_project_size_bytes(self.materials_bytes)
    }

    /// Human-readable duration matching CapCut Screenshot 5 (`00:54`, `1:02:15`).
    #[must_use]
    pub fn formatted_duration(&self) -> String {
        format_project_duration(self.duration_secs)
    }

    /// Exact CapCut Home grid card subtitle (`"10.8M | 00:54"`).
    #[must_use]
    pub fn card_subtitle(&self) -> String {
        format!("{} | {}", self.formatted_size(), self.formatted_duration())
    }

    /// Remaining retention days inside `Trash` (`1..=30`, clamped to `0` if expired).
    #[must_use]
    pub fn trash_days_remaining(&self, now_us: u64) -> u64 {
        let Some(del_us) = self.deleted_at_us else {
            return TRASH_RETENTION_DAYS;
        };
        let elapsed = now_us.saturating_sub(del_us);
        if elapsed >= TRASH_RETENTION_US {
            return 0;
        }
        let rem_us = TRASH_RETENTION_US - elapsed;
        let day_us = 86_400 * 1_000_000;
        rem_us.div_ceil(day_us).clamp(1, TRASH_RETENTION_DAYS)
    }
}

/// Returns current wall-clock Unix epoch microseconds (`tm_draft_create` / `tm_draft_modified`).
#[must_use]
pub fn now_unix_us() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_micros().min(u128::from(u64::MAX)) as u64)
        .unwrap_or(0)
}

/// Generates a unique uppercase UUID-like draft ID (`XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX`).
#[must_use]
pub fn generate_draft_id() -> String {
    static SEQ: AtomicU64 = AtomicU64::new(1);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = u64::from(std::process::id());
    let t_ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let a = ((t_ns >> 32) as u64) ^ pid.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let b = (t_ns as u64) ^ seq.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let h1 = splitmix64(a ^ seq);
    let h2 = splitmix64(b ^ pid.rotate_left(17));
    format!(
        "{:08X}-{:04X}-{:04X}-{:04X}-{:012X}",
        (h1 >> 32) as u32,
        ((h1 >> 16) & 0xFFFF) as u16,
        ((h1 & 0x0FFF) | 0x4000) as u16,
        (((h2 >> 48) & 0x3FFF) | 0x8000) as u16,
        h2 & 0xFFFF_FFFF_FFFF
    )
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Formats byte counts matching CapCut `10.1.0.4336` Home card badges (`0B`, `12.4K`, `10.8M`, `1.2G`).
#[must_use]
pub fn format_project_size_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if bytes < 1024 {
        format!("{bytes}B")
    } else if b < MIB {
        format!("{:.1}K", b / KIB)
    } else if b < GIB {
        format!("{:.1}M", b / MIB)
    } else {
        format!("{:.1}G", b / GIB)
    }
}

/// Formats timeline duration matching CapCut `10.1.0.4336` Home card badges (`00:54`, `1:02:15`).
#[must_use]
pub fn format_project_duration(secs: f64) -> String {
    let total = if secs.is_finite() && secs > 0.0 {
        secs.round() as u64
    } else {
        0
    };
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// Formats a Unix-microsecond timestamp as local `YYYY-MM-DD HH:MM` for the List-view `Last edited` column.
#[must_use]
pub fn format_last_edited_local(unix_us: u64) -> String {
    let secs = (unix_us / 1_000_000) as i64;
    #[cfg(target_os = "windows")]
    {
        if let Some(s) = format_unix_secs_windows_local(secs) {
            return s;
        }
    }
    // Pure UTC civil date fallback (Howard Hinnant's algorithm) for non-Windows targets.
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400);
    let hh = sod / 3600;
    let mm = (sod % 3600) / 60;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let yr = if m <= 2 { y + 1 } else { y };
    format!("{yr:04}-{m:02}-{d:02} {hh:02}:{mm:02}")
}

#[cfg(target_os = "windows")]
fn format_unix_secs_windows_local(unix_secs: i64) -> Option<String> {
    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct FileTime {
        low: u32,
        high: u32,
    }
    #[repr(C)]
    #[derive(Default)]
    struct SystemTimeWin {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn FileTimeToLocalFileTime(ft: *const FileTime, local_ft: *mut FileTime) -> i32;
        fn FileTimeToSystemTime(ft: *const FileTime, st: *mut SystemTimeWin) -> i32;
    }
    // Windows FILETIME epoch is 1601-01-01 (11_644_473_600 seconds before 1970-01-01), 100ns ticks.
    let ticks = (unix_secs.checked_add(11_644_473_600)? as u64).checked_mul(10_000_000)?;
    let utc = FileTime {
        low: (ticks & 0xFFFF_FFFF) as u32,
        high: (ticks >> 32) as u32,
    };
    let mut local = FileTime::default();
    let mut st = SystemTimeWin::default();
    // SAFETY: All pointers reference valid stack-allocated Win32 structs.
    unsafe {
        if FileTimeToLocalFileTime(&utc, &mut local) == 0 {
            return None;
        }
        if FileTimeToSystemTime(&local, &mut st) == 0 {
            return None;
        }
    }
    Some(format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        st.year, st.month, st.day, st.hour, st.minute
    ))
}

/// Sanitizes a human project title into a safe Windows/POSIX single-segment folder name.
#[must_use]
pub fn sanitize_folder_name(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.trim().chars() {
        let bad = matches!(
            ch,
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' | '\0'..='\x1f'
        );
        out.push(if bad { '_' } else { ch });
    }
    let trimmed = out.trim().trim_end_matches('.').trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        "Project".to_owned()
    } else {
        trimmed.chars().take(80).collect()
    }
}

/// Allocates a CapCut-style unique draft display name (`1229`, `1229(1)`, `1229(2)`, ... —
/// note NO space before `(` matching CapCut `10.1.0.4336`) using already-loaded active & trashed
/// project summaries so callers avoid redundant full-tree disk scans.
#[must_use]
pub fn allocate_unique_draft_name_from_lists(
    projects_root: &str,
    base_name: &str,
    saved: &[SavedProjectSummary],
    trashed: &[SavedProjectSummary],
) -> String {
    let base = {
        let t = base_name.trim();
        if t.is_empty() { "0101" } else { t }
    };
    let mut used: HashSet<String> = HashSet::with_capacity((saved.len() + trashed.len()) * 2 + 16);
    for p in saved {
        used.insert(p.draft_name.to_ascii_lowercase());
        used.insert(p.folder_name.to_ascii_lowercase());
    }
    for p in trashed {
        used.insert(p.draft_name.to_ascii_lowercase());
        used.insert(p.folder_name.to_ascii_lowercase());
    }
    if let Ok(entries) = fs::read_dir(projects_root) {
        for e in entries.flatten() {
            if let Some(name) = e.file_name().to_str() {
                used.insert(name.to_ascii_lowercase());
            }
        }
    }
    if !used.contains(&base.to_ascii_lowercase()) {
        return base.to_owned();
    }
    for n in 1..10_000u32 {
        let candidate = format!("{base}({n})");
        if !used.contains(&candidate.to_ascii_lowercase()) {
            return candidate;
        }
    }
    format!("{base}({})", now_unix_us() % 100_000)
}

/// Allocates a CapCut-style unique draft display name (`1229`, `1229(1)`, `1229(2)`, ... —
/// note NO space before `(` matching CapCut `10.1.0.4336`) that does not collide with any
/// active or trashed project name or folder on disk.
#[must_use]
pub fn allocate_unique_draft_name(projects_root: &str, base_name: &str) -> String {
    let saved = list_saved_projects(projects_root);
    let trashed = list_trashed_projects(projects_root);
    allocate_unique_draft_name_from_lists(projects_root, base_name, &saved, &trashed)
}

fn allocate_unique_folder_name(root: &Path, desired_name: &str, skip_folder: Option<&str>) -> String {
    let base = sanitize_folder_name(desired_name);
    let skip_lower = skip_folder.map(str::to_ascii_lowercase);
    let exists = |cand: &str| -> bool {
        if skip_lower.as_deref() == Some(cand.to_ascii_lowercase().as_str()) {
            return false;
        }
        root.join(cand).exists()
    };
    if !exists(&base) {
        return base;
    }
    for n in 1..10_000u32 {
        let cand = format!("{base}({n})");
        if !exists(&cand) {
            return cand;
        }
    }
    format!("{base}_{}", now_unix_us() % 1_000_000)
}

// =================================================================================================
// Workspace Persistence Helpers (Dirty Detection, Empty-Project Rule, Metrics)
// =================================================================================================

impl EditorWorkspaceState {
    /// CapCut `10.1.0.4336` empty-project rule: brand-new projects with zero imported media,
    /// zero timeline clips, zero captions/text overlays, and zero markers are discarded cleanly
    /// on `Back to home page` / `Quit` without cluttering the Home `Projects` list.
    /// Once a project has been saved on disk (`draft_folder_name.is_some()`), subsequent edits
    /// always keep it updated.
    #[must_use]
    pub fn has_persistable_content(&self) -> bool {
        self.draft_folder_name.is_some()
            || !self.imported_media.is_empty()
            || !self.timeline_clips.is_empty()
            || !self.caption_clips.is_empty()
            || !self.timeline_markers.is_empty()
            || self.project_cover.is_some()
            || self.timelines.entries.len() > 1
            || self
                .timelines
                .entries
                .iter()
                .any(|e| e.snapshot.as_ref().is_some_and(TimelineTabSnapshot::has_content))
    }

    /// Total edited timeline duration in seconds (across clips and text/caption overlays).
    #[must_use]
    pub fn project_timeline_duration_secs(&self) -> f64 {
        let clip_max = self
            .timeline_clips
            .iter()
            .map(TimelineClip::end_secs)
            .fold(0.0_f64, f64::max);
        let cap_max = self
            .caption_clips
            .iter()
            .map(|c| c.end_secs)
            .fold(0.0_f64, f64::max);
        clip_max.max(cap_max).max(0.0)
    }

    /// Computes total referenced material + draft footprint in bytes (matching CapCut's `10.8M`).
    #[must_use]
    pub fn project_materials_bytes(&self, draft_dir: Option<&Path>) -> u64 {
        let mut seen: HashSet<String> = HashSet::new();
        let mut total: u64 = 0;
        for m in &self.imported_media {
            let key = capcut_core::editor::normalize_media_path_key(&m.path);
            if !key.is_empty() && seen.insert(key) {
                if let Ok(meta) = fs::metadata(&m.path) {
                    total = total.saturating_add(meta.len());
                }
            }
        }
        if let Some(dir) = draft_dir {
            for fname in [DRAFT_CONTENT_FILE, DRAFT_META_FILE, DRAFT_COVER_FILE] {
                if let Ok(meta) = fs::metadata(dir.join(fname)) {
                    total = total.saturating_add(meta.len());
                }
            }
        }
        total
    }

    /// Fast deterministic FNV-1a fingerprint over all persistable project fields (`< 0.05 ms`),
    /// intentionally excluding ephemeral playback/clock fields (`is_playing`, `preview_time_secs`,
    /// `timeline_playhead_secs`, `auto_saved_time`) so playing or scrubbing does not spam disk
    /// writes while ANY real edit triggers debounced crash-safe auto-save automatically.
    #[must_use]
    pub fn persistence_fingerprint(&self) -> u64 {
        let mut h = Fnv1a::new();
        h.str(&self.draft_id);
        h.str(&self.details.name);
        h.str(&self.details.imported_media);
        h.bool(self.details.arrange_layers);
        h.bool(self.details.proxy_enabled);
        h.str(&self.details.aspect_ratio);
        h.str(&self.details.resolution);
        h.u32(self.details.custom_width);
        h.u32(self.details.custom_height);
        h.str(&self.details.frame_rate);
        h.str(&self.details.color_space);
        h.u8(layout_mode_to_u8(self.layout_mode));
        h.f32(self.left_column_ratio);
        h.f32(self.media_details_ratio);
        h.f32(self.top_timeline_ratio);
        h.bool(self.timeline.main_track_magnet);
        h.bool(self.timeline.auto_snapping);
        h.bool(self.timeline.linkage);
        h.bool(self.timeline.preview_axis);
        h.f32(self.timeline.zoom_level);
        h.opt_f64(self.timeline_range_in);
        h.opt_f64(self.timeline_range_out);
        h.bool(self.main_track.locked);
        h.bool(self.main_track.hidden);
        h.bool(self.main_track.muted);
        h.u8(track_height_to_u8(self.main_track.height_mode));
        h.u8(waveform_size_to_u8(self.main_track.waveform_size));
        h.usize(self.overlay_tracks.len());
        for t in &self.overlay_tracks {
            h.bool(t.locked);
            h.bool(t.hidden);
            h.bool(t.muted);
            h.u8(track_height_to_u8(t.height_mode));
            h.u8(waveform_size_to_u8(t.waveform_size));
        }
        h.usize(self.audio_tracks.len());
        for t in &self.audio_tracks {
            h.bool(t.locked);
            h.bool(t.muted);
            h.u8(track_height_to_u8(t.height_mode));
        }
        h.bool(self.caption_track_hidden);
        h.bool(self.caption_track_locked);

        h.usize(self.imported_media.len());
        for m in &self.imported_media {
            h.u64(m.id);
            h.str(&m.path);
            h.str(&m.file_name);
            h.u8(media_kind_to_u8(m.kind));
            h.f64(m.duration_secs);
            h.u32(m.width);
            h.u32(m.height);
            h.f32(m.fps);
        }
        let mut internal_ids: Vec<u64> = self.internal_media_ids.iter().copied().collect();
        internal_ids.sort_unstable();
        h.usize(internal_ids.len());
        for id in internal_ids {
            h.u64(id);
        }

        h.usize(self.timeline_clips.len());
        for c in &self.timeline_clips {
            hash_clip(&mut h, c);
        }

        hash_caption_style(&mut h, &self.caption_style);
        h.usize(self.caption_clips.len());
        for c in &self.caption_clips {
            h.u64(c.id);
            h.u8(text_overlay_kind_to_u8(c.kind));
            h.usize(c.lane_index);
            h.f64(c.start_secs);
            h.f64(c.end_secs);
            h.str(&c.text);
            h.opt_str(c.bilingual_text.as_deref());
            h.bool(c.hidden);
            if let Some(p) = c.pos_offset_norm {
                h.u8(1);
                h.f32(p[0]);
                h.f32(p[1]);
            } else {
                h.u8(0);
            }
            h.opt_f32(c.scale);
            h.opt_f32(c.fixed_width_norm);
            h.opt_f32(c.rotation_deg);
            if let Some(ts) = &c.text_style {
                h.u8(1);
                hash_caption_style(&mut h, ts);
            } else {
                h.u8(0);
            }
        }

        h.usize(self.timeline_markers.len());
        for mk in &self.timeline_markers {
            h.u64(mk.id);
            h.f64(mk.time_secs);
            h.opt_u64(mk.clip_id);
            h.u8(mk.color_idx);
            h.str(&mk.title);
            h.bool(mk.edited_title);
        }

        h.usize(self.text_presets.len());
        for pr in &self.text_presets {
            h.str(&pr.name);
            hash_caption_style(&mut h, &pr.style);
        }

        hash_project_cover(&mut h, self.project_cover.as_ref());
        for flag in self.global_edits {
            h.bool(flag);
        }
        h.opt_str(self.color_match_reference_path.as_deref());
        h.usize(self.global_volume_loudness_auto_ids.len());
        for &id in &self.global_volume_loudness_auto_ids {
            h.u64(id);
        }
        h.usize(self.global_volume_denoise_auto_ids.len());
        for &id in &self.global_volume_denoise_auto_ids {
            h.u64(id);
        }
        h.usize(self.global_voice_auto_ids.len());
        for &id in &self.global_voice_auto_ids {
            h.u64(id);
        }
        h.usize(self.global_quality_enhance_auto_ids.len());
        for &id in &self.global_quality_enhance_auto_ids {
            h.u64(id);
        }
        h.usize(self.global_quality_optical_flow_auto_ids.len());
        for &id in &self.global_quality_optical_flow_auto_ids {
            h.u64(id);
        }
        h.u64(self.timelines.active_timeline_id);
        h.usize(self.timelines.entries.len());
        for entry in &self.timelines.entries {
            h.u64(entry.id);
            h.str(&entry.name);
            h.bool(entry.is_main);
            if let Some(ref snap) = entry.snapshot {
                h.u8(1);
                hash_project_cover(&mut h, snap.project_cover.as_ref());
                for flag in snap.global_edits {
                    h.bool(flag);
                }
                h.opt_str(snap.color_match_reference_path.as_deref());
                h.usize(snap.global_volume_loudness_auto_ids.len());
                for &id in &snap.global_volume_loudness_auto_ids {
                    h.u64(id);
                }
                h.usize(snap.global_volume_denoise_auto_ids.len());
                for &id in &snap.global_volume_denoise_auto_ids {
                    h.u64(id);
                }
                h.usize(snap.global_voice_auto_ids.len());
                for &id in &snap.global_voice_auto_ids {
                    h.u64(id);
                }
                h.usize(snap.global_quality_enhance_auto_ids.len());
                for &id in &snap.global_quality_enhance_auto_ids {
                    h.u64(id);
                }
                h.usize(snap.global_quality_optical_flow_auto_ids.len());
                for &id in &snap.global_quality_optical_flow_auto_ids {
                    h.u64(id);
                }
                h.usize(snap.timeline_clips.len());
                for c in &snap.timeline_clips {
                    hash_clip(&mut h, c);
                }
                h.usize(snap.caption_clips.len());
                for c in &snap.caption_clips {
                    h.u64(c.id);
                    h.str(&c.text);
                    h.f64(c.start_secs);
                    h.f64(c.end_secs);
                }
                h.usize(snap.timeline_markers.len());
                for mk in &snap.timeline_markers {
                    h.u64(mk.id);
                    h.f64(mk.time_secs);
                    h.str(&mk.title);
                }
            } else {
                h.u8(0);
            }
        }
        h.finish()
    }
}

struct Fnv1a(u64);
impl Fnv1a {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
    fn bytes(&mut self, data: &[u8]) {
        for &b in data {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }
    fn u8(&mut self, v: u8) {
        self.bytes(&[v]);
    }
    fn i8(&mut self, v: i8) {
        self.bytes(&[v as u8]);
    }
    fn bool(&mut self, v: bool) {
        self.u8(u8::from(v));
    }
    fn u32(&mut self, v: u32) {
        self.bytes(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.bytes(&v.to_le_bytes());
    }
    fn usize(&mut self, v: usize) {
        self.u64(v as u64);
    }
    fn f32(&mut self, v: f32) {
        self.bytes(&(if v.is_finite() { v } else { 0.0 }).to_bits().to_le_bytes());
    }
    fn f64(&mut self, v: f64) {
        self.bytes(&(if v.is_finite() { v } else { 0.0 }).to_bits().to_le_bytes());
    }
    fn str(&mut self, s: &str) {
        self.usize(s.len());
        self.bytes(s.as_bytes());
    }
    fn opt_str(&mut self, s: Option<&str>) {
        match s {
            Some(v) => {
                self.u8(1);
                self.str(v);
            }
            None => self.u8(0),
        }
    }
    fn opt_u64(&mut self, v: Option<u64>) {
        match v {
            Some(x) => {
                self.u8(1);
                self.u64(x);
            }
            None => self.u8(0),
        }
    }
    fn opt_usize(&mut self, v: Option<usize>) {
        self.opt_u64(v.map(|x| x as u64));
    }
    fn opt_f32(&mut self, v: Option<f32>) {
        match v {
            Some(x) => {
                self.u8(1);
                self.f32(x);
            }
            None => self.u8(0),
        }
    }
    fn opt_f64(&mut self, v: Option<f64>) {
        match v {
            Some(x) => {
                self.u8(1);
                self.f64(x);
            }
            None => self.u8(0),
        }
    }
    fn finish(self) -> u64 {
        self.0
    }
}

fn hash_project_cover(h: &mut Fnv1a, cover: Option<&crate::cover::ProjectCoverConfig>) {
    let Some(c) = cover else {
        h.u8(0);
        return;
    };
    h.u8(1);
    match &c.source {
        crate::cover::CoverSourceKind::VideoFrame { time_secs } => {
            h.u8(0);
            h.f64(*time_secs);
        }
        crate::cover::CoverSourceKind::LocalImage { path } => {
            h.u8(1);
            h.str(path);
        }
    }
    h.f32(c.crop.left);
    h.f32(c.crop.top);
    h.f32(c.crop.right);
    h.f32(c.crop.bottom);
    h.opt_str(c.rendered_cover_path.as_deref());
    h.u64(c.updated_at_ms);
}

fn hash_scalar_kfs(h: &mut Fnv1a, kfs: &[ScalarKeyframe]) {
    h.usize(kfs.len());
    for k in kfs {
        h.f64(k.offset_secs);
        h.f32(k.value);
    }
}

fn hash_clip(h: &mut Fnv1a, c: &TimelineClip) {
    h.u64(c.id);
    h.u64(c.media_id);
    h.usize(c.track_index);
    h.f64(c.start_secs);
    h.f64(c.trim_in_secs);
    h.f64(c.trim_out_secs);
    h.f32(c.transform.scale_x);
    h.f32(c.transform.scale_y);
    h.bool(c.transform.uniform_scale);
    h.f32(c.transform.pos_x);
    h.f32(c.transform.pos_y);
    h.f32(c.transform.rotate_deg);
    hash_scalar_kfs(h, &c.transform_keyframes.scale_x);
    hash_scalar_kfs(h, &c.transform_keyframes.scale_y);
    hash_scalar_kfs(h, &c.transform_keyframes.pos_x);
    hash_scalar_kfs(h, &c.transform_keyframes.pos_y);
    hash_scalar_kfs(h, &c.transform_keyframes.rotate_deg);
    hash_scalar_kfs(h, &c.transform_keyframes.opacity);
    h.bool(c.blend.enabled);
    h.u8(blend_mode_to_u8(c.blend.mode));
    h.f32(c.blend.opacity);
    h.f32(c.volume_db);
    h.bool(c.disabled);

    let qt = &c.quick_tools;
    h.bool(qt.mirror_h);
    h.bool(qt.reversed);
    if let Some((a, b)) = qt.reversed_source_range {
        h.u8(1);
        h.f64(a);
        h.f64(b);
    } else {
        h.u8(0);
    }
    h.opt_f64(qt.frozen_frame_secs);
    h.bool(qt.auto_removal);
    h.u8(qt.auto_removal_feather);
    h.i8(qt.auto_removal_expand);
    h.bool(qt.auto_adjust);
    h.u8(qt.auto_adjust_intensity);
    h.bool(qt.color_match);
    h.u8(qt.color_match_intensity);
    h.bool(qt.stabilize);
    h.u8(qt.stabilize_level as u8);
    h.bool(qt.enhance_quality);
    h.u8(qt.enhance_quality_level as u8);
    h.bool(qt.reduce_image_noise);
    h.u8(qt.reduce_image_noise_level as u8);
    h.bool(qt.optical_flow);
    h.u8(qt.optical_flow_fps as u8);
    h.bool(qt.audio_extracted);
    h.opt_u64(qt.extracted_audio_clip_id);
    h.bool(qt.is_extracted_audio);
    h.bool(qt.vocal_isolation);
    h.bool(qt.vocal_isolation_keep);
    h.bool(qt.reduce_noise);
    h.bool(qt.enhance_voice);
    h.bool(qt.normalize_loudness);
    h.u8(qt.ai_beat_mode.unwrap_or(255));

    let m = &c.meta;
    h.opt_u64(m.group_id);
    h.opt_str(m.custom_label.as_deref());
    h.f32(m.crop.left);
    h.f32(m.crop.top);
    h.f32(m.crop.right);
    h.f32(m.crop.bottom);
    h.f32(m.crop.rotate_deg);
    h.usize(m.crop.ratio_idx);
    h.bool(m.speed_curve_enabled);
    h.usize(m.speed_curve_points.len());
    for p in &m.speed_curve_points {
        h.f32(p.t);
        h.f32(p.speed);
    }
    h.f32(m.speed_rate);
    h.opt_str(m.restore_lut.as_deref());
    h.usize(m.active_effects.len());
    for e in &m.active_effects {
        h.str(e);
    }
    if let Some(tr) = &m.in_transition {
        h.u8(1);
        h.str(&tr.preset_id);
        h.f64(tr.duration_secs);
    } else {
        h.u8(0);
    }
    if let Some(fl) = &m.active_filter {
        h.u8(1);
        h.str(&fl.preset_id);
        h.f32(fl.intensity_pct);
    } else {
        h.u8(0);
    }
    if let Some(tp) = &m.active_template {
        h.u8(1);
        h.str(&tp.template_id);
        h.str(&tp.overlay_text);
    } else {
        h.u8(0);
    }
    if let Some(sm) = &m.sticker_meta {
        h.u8(1);
        h.str(&sm.effect_id);
        h.str(&sm.title);
        h.opt_str(sm.anim_source_path.as_deref());
        h.opt_str(sm.thumb_source_path.as_deref());
        h.opt_str(sm.in_anim_id.as_deref());
        h.f32(sm.in_anim_duration_secs);
        h.opt_str(sm.out_anim_id.as_deref());
        h.f32(sm.out_anim_duration_secs);
        h.opt_str(sm.loop_anim_id.as_deref());
        h.f32(sm.loop_anim_speed_secs);
        h.bool(sm.tracking_scale);
        h.bool(sm.tracking_distance);
        if let Some(ref sh) = sm.shape {
            h.u8(1);
            h.u64(sh.content_hash());
        } else {
            h.u8(0);
        }
    } else {
        h.u8(0);
    }
    let ab = &m.audio_basic;
    h.bool(ab.basic_enabled);
    h.f32(ab.fade_in_secs);
    h.f32(ab.fade_out_secs);
    hash_scalar_kfs(h, &ab.volume_keyframes);
    h.f32(ab.normalize_gain_db);
    h.u8(ab.enhance_voice_intensity);
    h.bool(ab.audio_translator_enabled);
    h.usize(ab.audio_translator_source_idx);
    h.opt_usize(ab.audio_translator_target_idx);
    h.bool(ab.fill_channel_enabled);
    h.u8(ab.fill_channel_mode.index() as u8);
    h.bool(ab.change_audio_pitch);
    h.opt_str(ab.voice_filter_id.as_deref());
    h.f32(ab.voice_filter_param0);
    h.f32(ab.voice_filter_param1);
    h.opt_str(ab.voice_character_id.as_deref());
    h.f32(ab.voice_character_param0);
    h.f32(ab.voice_character_param1);
    h.opt_str(ab.speech_to_song_id.as_deref());

    let fx = &m.basic_fx;
    h.bool(fx.ai_remove_enabled);
    h.bool(fx.ai_remove_applied);
    h.usize(fx.ai_remove_strokes.len());
    h.bool(fx.ai_expand_enabled);
    h.bool(fx.ai_remix_enabled);
    h.bool(fx.eye_contact_enabled);
    h.bool(fx.lip_sync_enabled);
    h.bool(fx.relight_enabled);
    h.usize(fx.relight_preset_idx);
    h.usize(fx.relight_lights.len());
    for l in &fx.relight_lights {
        h.bytes(&l.color_rgb);
        h.f32(l.intensity);
        h.f32(l.radius);
        h.f32(l.distance);
        h.f32(l.pos_x);
        h.f32(l.pos_y);
        h.f32(l.highlights);
        h.f32(l.brightness);
    }
    h.bool(fx.auto_reframe_enabled);
    h.bool(fx.remove_flickers_enabled);
    h.bool(fx.ai_movement_enabled);
    h.usize(fx.ai_movement_preset_idx);
    h.bool(fx.camera_tracking_enabled);
    h.bool(fx.motion_blur_enabled);
    h.f32(fx.motion_blur_blur);
    h.f32(fx.motion_blur_blend);
    h.bool(fx.canvas_enabled);
    h.usize(fx.canvas_mode_idx);
    h.usize(fx.canvas_blur_idx);
    h.bytes(&fx.canvas_color_rgb);
    h.usize(fx.canvas_pattern_idx);
    h.opt_str(fx.canvas_brand_image_path.as_deref());
    h.bool(fx.custom_removal_enabled);
    h.bool(fx.custom_removal_applied);
    h.usize(fx.custom_removal_strokes.len());

    h.usize(m.compound_children.len());
    for ch in &m.compound_children {
        hash_clip(h, ch);
    }
    h.usize(m.multicam_angles.len());
    h.usize(m.active_multicam_idx);
    for ang in &m.multicam_angles {
        hash_clip(h, ang);
    }
}

fn hash_caption_style(h: &mut Fnv1a, s: &CaptionStyle) {
    h.bool(s.apply_to_all);
    h.str(&s.font_family);
    h.f32(s.font_size);
    h.bool(s.bold);
    h.bool(s.underline);
    h.bool(s.italic);
    h.u8(case_mode_to_u8(s.case_mode));
    h.bytes(&s.color_rgba);
    h.usize(s.color_keyframes.len());
    for kf in &s.color_keyframes {
        h.f64(kf.time_secs);
        h.bytes(&kf.rgba);
    }
    h.f32(s.char_spacing);
    h.f32(s.line_spacing);
    h.u8(alignment_to_u8(s.alignment));
    h.opt_usize(s.preset_style_index);
    h.opt_usize(s.bubble_style_index);
    h.opt_str(s.bubble_asset_id.as_deref());
    h.opt_usize(s.text_effect_index);
    h.opt_str(s.text_effect_asset_id.as_deref());
    h.opt_str(s.in_anim_id.as_deref());
    h.f32(s.in_anim_duration_secs);
    h.opt_str(s.out_anim_id.as_deref());
    h.f32(s.out_anim_duration_secs);
    h.opt_str(s.loop_anim_id.as_deref());
    h.f32(s.loop_anim_speed_secs);
    h.f32(s.pos_offset_norm[0]);
    h.f32(s.pos_offset_norm[1]);
    h.f32(s.scale);
    h.bool(s.uniform_scale);
    h.f32(s.scale_x);
    h.f32(s.scale_y);
    h.opt_f32(s.fixed_width_norm);
    h.f32(s.rotation_deg);
    h.bool(s.blend_enabled);
    h.f32(s.opacity);
    h.bool(s.stroke_enabled);
    h.bytes(&s.stroke_color_rgba);
    h.f32(s.stroke_thickness);
    h.bool(s.background_enabled);
    h.u8(bg_wrap_mode_to_u8(s.background_wrap_mode));
    h.bytes(&s.background_color_rgba);
    h.f32(s.background_opacity);
    h.f32(s.background_radius);
    h.f32(s.background_padding_w);
    h.f32(s.background_padding_h);
    h.f32(s.background_offset_y);
    h.f32(s.background_offset_x);
    h.bool(s.glow_enabled);
    h.u8(glow_style_to_u8(s.glow_style));
    h.bytes(&s.glow_color_rgba);
    h.f32(s.glow_intensity);
    h.f32(s.glow_range);
    h.f32(s.glow_offset_y);
    h.f32(s.glow_offset_x);
    h.bool(s.shadow_enabled);
    h.bytes(&s.shadow_color_rgba);
    h.f32(s.shadow_opacity);
    h.f32(s.shadow_blur);
    h.f32(s.shadow_distance);
    h.f32(s.shadow_angle_deg);
    h.bool(s.curve_enabled);
    h.f32(s.curve_strength);
    h.bool(s.tracking_applied);
    h.usize(s.tracking_keyframes.len());
}

// =================================================================================================
// Crash-Safe Atomic Disk I/O (.tmp + sync_all() + .bak rotation + automatic fallback recovery)
// =================================================================================================

/// Atomically writes `bytes` to `target` with full power-outage resilience:
/// 1. Writes complete payload to `<target>.tmp.<pid>` and calls `sync_all()` to flush disk buffers.
/// 2. Preserves any existing valid `<target>` into `<target>.bak` (atomically via `.bak.tmp`).
/// 3. Atomically swaps `<target>.tmp.<pid>` over `<target>` (`MoveFileExW(REPLACE_EXISTING)` / `rename`).
pub fn write_file_atomic_with_bak(target: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create_dir_all failed: {e}"))?;
    }
    let pid = std::process::id();
    let tmp = PathBuf::from(format!("{}.tmp.{pid}", target.display()));
    {
        let mut f = File::create(&tmp).map_err(|e| format!("create tmp failed: {e}"))?;
        f.write_all(bytes)
            .map_err(|e| format!("write tmp failed: {e}"))?;
        f.sync_all()
            .map_err(|e| format!("sync tmp failed: {e}"))?;
    }
    if target.is_file() {
        if let Ok(prev) = fs::read(target) {
            if !prev.is_empty() {
                let bak = backup_path_for(target);
                let bak_tmp = PathBuf::from(format!("{}.tmp.{pid}", bak.display()));
                if let Ok(mut bf) = File::create(&bak_tmp) {
                    if bf.write_all(&prev).is_ok() && bf.sync_all().is_ok() {
                        drop(bf);
                        let _ = fs::rename(&bak_tmp, &bak);
                    }
                }
            }
        }
    }
    fs::rename(&tmp, target).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("atomic rename failed: {e}")
    })
}

fn backup_path_for(target: &Path) -> PathBuf {
    PathBuf::from(format!("{}.bak", target.display()))
}

/// Reads and parses a JSON file, automatically recovering from `<target>.bak` if the primary file
/// is missing, truncated, or corrupted (e.g. sudden power loss mid-write).
fn read_json_with_bak_fallback(target: &Path) -> Result<JsonVal, String> {
    if let Ok(raw) = fs::read_to_string(target) {
        if !raw.trim().is_empty() {
            if let Ok(val) = parse_json(&raw) {
                return Ok(val);
            }
        }
    }
    let bak = backup_path_for(target);
    let bak_raw = fs::read_to_string(&bak)
        .map_err(|e| format!("primary and backup unavailable for {}: {e}", target.display()))?;
    let val = parse_json(&bak_raw)
        .map_err(|e| format!("backup JSON corrupted for {}: {e}", bak.display()))?;
    // Self-heal primary from known-good backup.
    let _ = fs::write(target, bak_raw.as_bytes());
    Ok(val)
}

// =================================================================================================
// Public Project Store API (Save, Load, List, Rename, Duplicate, Trash, Restore, Purge)
// =================================================================================================

/// Saves `state` atomically into `<projects_root>/<folder_name>/` (`draft_content.json` + `.bak`,
/// `draft_meta_info.json` + `.bak`, and updates `root_meta_info.json` + `.bak`), returning its
/// fresh [`SavedProjectSummary`].
pub fn save_project_atomic(state: &mut EditorWorkspaceState) -> Result<SavedProjectSummary, String> {
    let root = PathBuf::from(&state.details.projects_root);
    fs::create_dir_all(&root).map_err(|e| format!("create projects root failed: {e}"))?;

    if state.draft_id.trim().is_empty() {
        state.draft_id = generate_draft_id();
    }
    if state.draft_created_at_us == 0 {
        state.draft_created_at_us = now_unix_us();
    }

    let folder_name = match &state.draft_folder_name {
        Some(existing) if !existing.trim().is_empty() => existing.clone(),
        _ => {
            let allocated = allocate_unique_folder_name(&root, &state.details.name, None);
            state.draft_folder_name = Some(allocated.clone());
            allocated
        }
    };
    let draft_dir = root.join(&folder_name);
    fs::create_dir_all(&draft_dir).map_err(|e| format!("create draft dir failed: {e}"))?;

    let modified_at_us = now_unix_us();
    let content_json = serialize_workspace_json(state);
    write_file_atomic_with_bak(&draft_dir.join(DRAFT_CONTENT_FILE), content_json.as_bytes())?;

    let cover_file = draft_dir.join(DRAFT_COVER_FILE);
    let cover_path = cover_file
        .is_file()
        .then(|| cover_file.to_string_lossy().replace('\\', "/"));

    let summary = SavedProjectSummary {
        draft_id: state.draft_id.clone(),
        draft_name: state.details.name.clone(),
        folder_name: folder_name.clone(),
        folder_path: draft_dir.to_string_lossy().replace('\\', "/"),
        cover_path,
        created_at_us: state.draft_created_at_us,
        modified_at_us,
        duration_secs: state.project_timeline_duration_secs(),
        materials_bytes: state.project_materials_bytes(Some(&draft_dir)),
        deleted_at_us: None,
    };

    let meta_json = serialize_summary_json(&summary);
    write_file_atomic_with_bak(&draft_dir.join(DRAFT_META_FILE), meta_json.as_bytes())?;

    upsert_root_index(&root, &summary)?;
    Ok(summary)
}

/// Returns the target `draft_cover.png` path for `state` (creating the draft folder if needed
/// only once `draft_folder_name` is assigned).
#[must_use]
pub fn draft_cover_path_for(state: &EditorWorkspaceState) -> Option<PathBuf> {
    let folder = state.draft_folder_name.as_deref()?;
    Some(
        PathBuf::from(&state.details.projects_root)
            .join(folder)
            .join(DRAFT_COVER_FILE),
    )
}

/// Loads a saved project workspace by `draft_id` from `projects_root`, automatically recovering
/// from `draft_content.json.bak` if primary JSON was interrupted by power loss.
pub fn load_project_workspace(
    projects_root: &str,
    draft_id: &str,
) -> Result<EditorWorkspaceState, String> {
    let projects = list_saved_projects(projects_root);
    let summary = projects
        .into_iter()
        .find(|p| p.draft_id == draft_id)
        .ok_or_else(|| format!("project not found: {draft_id}"))?;
    let draft_dir = PathBuf::from(&summary.folder_path);
    let val = read_json_with_bak_fallback(&draft_dir.join(DRAFT_CONTENT_FILE))?;
    let mut state = deserialize_workspace_json(&val, projects_root)?;
    state.draft_id = summary.draft_id;
    state.draft_folder_name = Some(summary.folder_name);
    state.details.name = summary.draft_name;
    state.details.projects_root = projects_root.to_owned();
    if state.draft_created_at_us == 0 {
        state.draft_created_at_us = summary.created_at_us;
    }
    Ok(state)
}

/// Lists all saved projects under `projects_root`, merging `root_meta_info.json` with a
/// self-healing directory scan so projects survive even if power failed right before index flush.
/// Sorted newest-edited first (`modified_at_us` descending).
#[must_use]
pub fn list_saved_projects(projects_root: &str) -> Vec<SavedProjectSummary> {
    let root = Path::new(projects_root);
    if !root.is_dir() {
        return Vec::new();
    }
    let mut by_id: HashMap<String, SavedProjectSummary> = HashMap::new();
    let mut seen_folders: HashSet<String> = HashSet::new();

    if let Ok(idx_entries) = read_root_index(root) {
        for mut entry in idx_entries {
            let folder_dir = root.join(&entry.folder_name);
            if !folder_dir.is_dir() {
                continue;
            }
            if !has_draft_payload(&folder_dir) {
                continue;
            }
            entry.folder_path = folder_dir.to_string_lossy().replace('\\', "/");
            let cover = folder_dir.join(DRAFT_COVER_FILE);
            entry.cover_path = cover
                .is_file()
                .then(|| cover.to_string_lossy().replace('\\', "/"));
            seen_folders.insert(entry.folder_name.to_ascii_lowercase());
            by_id.insert(entry.draft_id.clone(), entry);
        }
    }

    // Self-healing scan for any valid draft folder missing from `root_meta_info.json`.
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let Some(fname) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if fname.starts_with('.') || seen_folders.contains(&fname.to_ascii_lowercase()) {
                continue;
            }
            if let Some(recovered) = recover_summary_from_dir(&path, &fname, None) {
                by_id.entry(recovered.draft_id.clone()).or_insert(recovered);
            }
        }
    }

    let mut out: Vec<SavedProjectSummary> = by_id.into_values().collect();
    out.sort_by(|a, b| {
        b.modified_at_us
            .cmp(&a.modified_at_us)
            .then_with(|| a.draft_name.cmp(&b.draft_name))
    });
    out
}

/// Lists all projects currently inside `<projects_root>/.recycle_bin/` (`Trash`), newest-deleted first.
#[must_use]
pub fn list_trashed_projects(projects_root: &str) -> Vec<SavedProjectSummary> {
    let bin = Path::new(projects_root).join(RECYCLE_BIN_DIR);
    if !bin.is_dir() {
        return Vec::new();
    }
    let mut by_id: HashMap<String, SavedProjectSummary> = HashMap::new();
    let mut seen_folders: HashSet<String> = HashSet::new();

    if let Ok(idx_entries) = read_root_index(&bin) {
        for mut entry in idx_entries {
            let folder_dir = bin.join(&entry.folder_name);
            if !folder_dir.is_dir() || !has_draft_payload(&folder_dir) {
                continue;
            }
            entry.folder_path = folder_dir.to_string_lossy().replace('\\', "/");
            let cover = folder_dir.join(DRAFT_COVER_FILE);
            entry.cover_path = cover
                .is_file()
                .then(|| cover.to_string_lossy().replace('\\', "/"));
            if entry.deleted_at_us.is_none() {
                entry.deleted_at_us = Some(entry.modified_at_us);
            }
            seen_folders.insert(entry.folder_name.to_ascii_lowercase());
            by_id.insert(entry.draft_id.clone(), entry);
        }
    }

    if let Ok(entries) = fs::read_dir(&bin) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let Some(fname) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if fname.starts_with('.') || seen_folders.contains(&fname.to_ascii_lowercase()) {
                continue;
            }
            if let Some(recovered) = recover_summary_from_dir(&path, &fname, Some(now_unix_us())) {
                by_id.entry(recovered.draft_id.clone()).or_insert(recovered);
            }
        }
    }

    let mut out: Vec<SavedProjectSummary> = by_id.into_values().collect();
    out.sort_by(|a, b| {
        b.deleted_at_us
            .unwrap_or(0)
            .cmp(&a.deleted_at_us.unwrap_or(0))
            .then_with(|| a.draft_name.cmp(&b.draft_name))
    });
    out
}

/// Renames a saved project cleanly across `draft_content.json`, `draft_meta_info.json`, and
/// `root_meta_info.json`.
pub fn rename_saved_project(
    projects_root: &str,
    draft_id: &str,
    new_name: &str,
) -> Result<SavedProjectSummary, String> {
    let trimmed = new_name.trim();
    if trimmed.is_empty() {
        return Err("Project name cannot be empty".to_owned());
    }
    let mut state = load_project_workspace(projects_root, draft_id)?;
    state.details.name = trimmed.to_owned();
    save_project_atomic(&mut state)
}

/// Duplicates an existing saved project into a brand-new draft ID and unique `name(1)` folder,
/// copying `draft_cover.png` if present.
pub fn duplicate_saved_project(
    projects_root: &str,
    draft_id: &str,
) -> Result<SavedProjectSummary, String> {
    let src_list = list_saved_projects(projects_root);
    let src_summary = src_list
        .into_iter()
        .find(|p| p.draft_id == draft_id)
        .ok_or_else(|| format!("project not found: {draft_id}"))?;
    let mut state = load_project_workspace(projects_root, draft_id)?;
    let new_name = allocate_unique_draft_name(projects_root, &state.details.name);
    state.draft_id = generate_draft_id();
    state.draft_created_at_us = now_unix_us();
    state.draft_folder_name = None;
    state.details.name = new_name;
    let mut summary = save_project_atomic(&mut state)?;

    // Preserve cover thumbnail if present on the source draft.
    if let Some(src_cover) = src_summary.cover_path {
        let dst_cover = Path::new(&summary.folder_path).join(DRAFT_COVER_FILE);
        if fs::copy(&src_cover, &dst_cover).is_ok() {
            summary.cover_path = Some(dst_cover.to_string_lossy().replace('\\', "/"));
            let root = Path::new(projects_root);
            let _ = write_file_atomic_with_bak(
                &Path::new(&summary.folder_path).join(DRAFT_META_FILE),
                serialize_summary_json(&summary).as_bytes(),
            );
            let _ = upsert_root_index(root, &summary);
        }
    }
    Ok(summary)
}

/// Moves a saved project folder into `<projects_root>/.recycle_bin/` (`Trash`, 30-day retention).
pub fn move_project_to_trash(projects_root: &str, draft_id: &str) -> Result<(), String> {
    let root = Path::new(projects_root);
    let bin = root.join(RECYCLE_BIN_DIR);
    fs::create_dir_all(&bin).map_err(|e| format!("create recycle_bin failed: {e}"))?;

    let projects = list_saved_projects(projects_root);
    let mut summary = projects
        .into_iter()
        .find(|p| p.draft_id == draft_id)
        .ok_or_else(|| format!("project not found: {draft_id}"))?;

    let src_dir = root.join(&summary.folder_name);
    let dst_folder = allocate_unique_folder_name(&bin, &summary.folder_name, None);
    let dst_dir = bin.join(&dst_folder);
    move_dir_robust(&src_dir, &dst_dir)?;

    summary.folder_name = dst_folder;
    summary.folder_path = dst_dir.to_string_lossy().replace('\\', "/");
    summary.deleted_at_us = Some(now_unix_us());
    let cover = dst_dir.join(DRAFT_COVER_FILE);
    summary.cover_path = cover
        .is_file()
        .then(|| cover.to_string_lossy().replace('\\', "/"));

    let _ = write_file_atomic_with_bak(
        &dst_dir.join(DRAFT_META_FILE),
        serialize_summary_json(&summary).as_bytes(),
    );
    remove_from_root_index(root, draft_id)?;
    upsert_root_index(&bin, &summary)?;
    Ok(())
}

/// Restores a trashed project from `.recycle_bin` back into `projects_root`.
pub fn restore_project_from_trash(
    projects_root: &str,
    draft_id: &str,
) -> Result<SavedProjectSummary, String> {
    let root = Path::new(projects_root);
    let bin = root.join(RECYCLE_BIN_DIR);
    let trashed = list_trashed_projects(projects_root);
    let mut summary = trashed
        .into_iter()
        .find(|p| p.draft_id == draft_id)
        .ok_or_else(|| format!("trashed project not found: {draft_id}"))?;

    let src_dir = bin.join(&summary.folder_name);
    let dst_folder = allocate_unique_folder_name(root, &summary.draft_name, None);
    let dst_dir = root.join(&dst_folder);
    move_dir_robust(&src_dir, &dst_dir)?;

    summary.folder_name = dst_folder;
    summary.folder_path = dst_dir.to_string_lossy().replace('\\', "/");
    summary.deleted_at_us = None;
    let cover = dst_dir.join(DRAFT_COVER_FILE);
    summary.cover_path = cover
        .is_file()
        .then(|| cover.to_string_lossy().replace('\\', "/"));

    let _ = write_file_atomic_with_bak(
        &dst_dir.join(DRAFT_META_FILE),
        serialize_summary_json(&summary).as_bytes(),
    );
    remove_from_root_index(&bin, draft_id)?;
    upsert_root_index(root, &summary)?;
    Ok(summary)
}

/// Permanently deletes a single project from `.recycle_bin`.
pub fn permanently_delete_trashed_project(
    projects_root: &str,
    draft_id: &str,
) -> Result<(), String> {
    let bin = Path::new(projects_root).join(RECYCLE_BIN_DIR);
    let trashed = list_trashed_projects(projects_root);
    if let Some(item) = trashed.into_iter().find(|p| p.draft_id == draft_id) {
        let dir = bin.join(&item.folder_name);
        if dir.is_dir() {
            fs::remove_dir_all(&dir).map_err(|e| format!("remove trashed dir failed: {e}"))?;
        }
    }
    remove_from_root_index(&bin, draft_id)
}

/// Permanently deletes every project inside `.recycle_bin` (`Clear all` button in `Trash`).
pub fn empty_trash(projects_root: &str) -> Result<(), String> {
    let bin = Path::new(projects_root).join(RECYCLE_BIN_DIR);
    if !bin.is_dir() {
        return Ok(());
    }
    for item in list_trashed_projects(projects_root) {
        let dir = bin.join(&item.folder_name);
        if dir.is_dir() {
            let _ = fs::remove_dir_all(&dir);
        }
    }
    write_root_index(&bin, &[])
}

/// Purges Trash entries older than 30 days (`TRASH_RETENTION_US`) and returns the remaining
/// trashed projects in a single directory pass (eliminating redundant startup rescans).
#[must_use]
pub fn purge_and_list_trashed_projects(
    projects_root: &str,
    now_us: u64,
) -> Vec<SavedProjectSummary> {
    let mut surviving = Vec::new();
    for item in list_trashed_projects(projects_root) {
        if item.trash_days_remaining(now_us) == 0 {
            if permanently_delete_trashed_project(projects_root, &item.draft_id).is_err() {
                surviving.push(item);
            }
        } else {
            surviving.push(item);
        }
    }
    surviving
}

/// Purges Trash entries older than 30 days (`TRASH_RETENTION_US`). Returns count purged.
pub fn purge_expired_trash(projects_root: &str, now_us: u64) -> usize {
    let mut purged = 0;
    for item in list_trashed_projects(projects_root) {
        if item.trash_days_remaining(now_us) == 0
            && permanently_delete_trashed_project(projects_root, &item.draft_id).is_ok()
        {
            purged += 1;
        }
    }
    purged
}

fn move_dir_robust(src: &Path, dst: &Path) -> Result<(), String> {
    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    copy_dir_recursive(src, dst)?;
    fs::remove_dir_all(src).map_err(|e| format!("cleanup after move failed: {e}"))
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("create_dir_all failed: {e}"))?;
    let entries = fs::read_dir(src).map_err(|e| format!("read_dir failed: {e}"))?;
    for entry in entries.flatten() {
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_dir_recursive(&from, &to)?;
        } else {
            fs::copy(&from, &to).map_err(|e| format!("copy failed: {e}"))?;
        }
    }
    Ok(())
}

fn has_draft_payload(dir: &Path) -> bool {
    dir.join(DRAFT_CONTENT_FILE).is_file()
        || backup_path_for(&dir.join(DRAFT_CONTENT_FILE)).is_file()
}

fn recover_summary_from_dir(
    dir: &Path,
    folder_name: &str,
    default_deleted_us: Option<u64>,
) -> Option<SavedProjectSummary> {
    if !has_draft_payload(dir) {
        return None;
    }
    let cover = dir.join(DRAFT_COVER_FILE);
    let cover_path = cover
        .is_file()
        .then(|| cover.to_string_lossy().replace('\\', "/"));
    if let Ok(meta_val) = read_json_with_bak_fallback(&dir.join(DRAFT_META_FILE)) {
        if let Some(mut s) = parse_summary_json(&meta_val) {
            s.folder_name = folder_name.to_owned();
            s.folder_path = dir.to_string_lossy().replace('\\', "/");
            s.cover_path = cover_path;
            if s.deleted_at_us.is_none() {
                s.deleted_at_us = default_deleted_us;
            }
            return Some(s);
        }
    }
    // Fallback: synthesize summary directly from `draft_content.json` / `.bak`.
    let content_val = read_json_with_bak_fallback(&dir.join(DRAFT_CONTENT_FILE)).ok()?;
    let root_str = dir
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let ws = deserialize_workspace_json(&content_val, &root_str).ok()?;
    let mtime_us = fs::metadata(dir.join(DRAFT_CONTENT_FILE))
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_micros().min(u128::from(u64::MAX)) as u64)
        .unwrap_or_else(now_unix_us);
    Some(SavedProjectSummary {
        draft_id: if ws.draft_id.is_empty() {
            generate_draft_id()
        } else {
            ws.draft_id.clone()
        },
        draft_name: ws.details.name.clone(),
        folder_name: folder_name.to_owned(),
        folder_path: dir.to_string_lossy().replace('\\', "/"),
        cover_path,
        created_at_us: if ws.draft_created_at_us > 0 {
            ws.draft_created_at_us
        } else {
            mtime_us
        },
        modified_at_us: mtime_us,
        duration_secs: ws.project_timeline_duration_secs(),
        materials_bytes: ws.project_materials_bytes(Some(dir)),
        deleted_at_us: default_deleted_us,
    })
}

fn read_root_index(dir: &Path) -> Result<Vec<SavedProjectSummary>, String> {
    let val = read_json_with_bak_fallback(&dir.join(ROOT_META_FILE))?;
    let mut out = Vec::new();
    if let Some(arr) = obj_arr(&val, "all_draft_store") {
        for item in arr {
            if let Some(s) = parse_summary_json(item) {
                out.push(s);
            }
        }
    }
    Ok(out)
}

fn write_root_index(dir: &Path, entries: &[SavedProjectSummary]) -> Result<(), String> {
    let mut w = JsonWriter::new();
    w.begin_obj();
    w.key("all_draft_store");
    w.begin_arr();
    for s in entries {
        w.arr_sep();
        write_summary_obj(&mut w, s);
    }
    w.end_arr();
    w.field_u64("draft_ids", entries.len() as u64);
    w.field_str("root_path", &dir.to_string_lossy().replace('\\', "/"));
    w.end_obj();
    write_file_atomic_with_bak(&dir.join(ROOT_META_FILE), w.finish().as_bytes())
}

fn upsert_root_index(dir: &Path, entry: &SavedProjectSummary) -> Result<(), String> {
    let mut entries = read_root_index(dir).unwrap_or_default();
    if let Some(existing) = entries.iter_mut().find(|e| e.draft_id == entry.draft_id) {
        *existing = entry.clone();
    } else {
        entries.push(entry.clone());
    }
    entries.sort_by(|a, b| b.modified_at_us.cmp(&a.modified_at_us));
    write_root_index(dir, &entries)
}

fn remove_from_root_index(dir: &Path, draft_id: &str) -> Result<(), String> {
    let mut entries = read_root_index(dir).unwrap_or_default();
    entries.retain(|e| e.draft_id != draft_id);
    write_root_index(dir, &entries)
}

fn serialize_summary_json(s: &SavedProjectSummary) -> String {
    let mut w = JsonWriter::new();
    write_summary_obj(&mut w, s);
    w.finish()
}

fn write_summary_obj(w: &mut JsonWriter, s: &SavedProjectSummary) {
    w.begin_obj();
    w.field_str("draft_id", &s.draft_id);
    w.field_str("draft_name", &s.draft_name);
    w.field_str("folder_name", &s.folder_name);
    w.field_str("draft_fold_path", &s.folder_path);
    w.field_str("draft_cover", s.cover_path.as_deref().unwrap_or(""));
    w.field_u64("tm_draft_create", s.created_at_us);
    w.field_u64("tm_draft_modified", s.modified_at_us);
    w.field_u64("tm_duration", (s.duration_secs.max(0.0) * 1_000_000.0).round() as u64);
    w.field_f64("duration_secs", s.duration_secs);
    w.field_u64("draft_timeline_materials_size", s.materials_bytes);
    if let Some(del) = s.deleted_at_us {
        w.field_u64("deleted_at_us", del);
    }
    w.end_obj();
}

fn parse_summary_json(v: &JsonVal) -> Option<SavedProjectSummary> {
    let draft_id = obj_str(v, "draft_id")?.to_owned();
    if draft_id.is_empty() {
        return None;
    }
    let draft_name = obj_str(v, "draft_name").unwrap_or("Untitled").to_owned();
    let folder_path = obj_str(v, "draft_fold_path").unwrap_or("").to_owned();
    let folder_name = obj_str(v, "folder_name")
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            Path::new(&folder_path)
                .file_name()
                .and_then(|n| n.to_str())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| sanitize_folder_name(&draft_name));
    let cover_path = obj_str(v, "draft_cover")
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let created_at_us = obj_u64(v, "tm_draft_create").unwrap_or(0);
    let modified_at_us = obj_u64(v, "tm_draft_modified").unwrap_or(created_at_us);
    let duration_secs = obj_f64(v, "duration_secs")
        .or_else(|| obj_u64(v, "tm_duration").map(|us| (us as f64) / 1_000_000.0))
        .unwrap_or(0.0);
    let materials_bytes = obj_u64(v, "draft_timeline_materials_size").unwrap_or(0);
    let deleted_at_us = obj_u64(v, "deleted_at_us");
    Some(SavedProjectSummary {
        draft_id,
        draft_name,
        folder_name,
        folder_path,
        cover_path,
        created_at_us,
        modified_at_us,
        duration_secs,
        materials_bytes,
        deleted_at_us,
    })
}

// =================================================================================================
// Lossless EditorWorkspaceState <-> JSON Codec
// =================================================================================================

/// Serializes all durable fields of `EditorWorkspaceState` into deterministic UTF-8 JSON.
#[must_use]
pub fn serialize_workspace_json(state: &EditorWorkspaceState) -> String {
    let mut w = JsonWriter::new();
    w.begin_obj();
    w.field_u64("schema_version", u64::from(SCHEMA_VERSION));
    w.field_str("app", "AlurStudio");
    w.field_str("draft_id", &state.draft_id);
    w.field_u64("draft_created_at_us", state.draft_created_at_us);
    w.field_opt_str("draft_folder_name", state.draft_folder_name.as_deref());
    w.field_opt_str("auto_saved_time", state.auto_saved_time.as_deref());
    w.field_u64("credits_balance", u64::from(state.credits_balance));

    // 1. Project details
    w.key("details");
    w.begin_obj();
    w.field_str("name", &state.details.name);
    w.field_str("projects_root", &state.details.projects_root);
    w.field_str("imported_media", &state.details.imported_media);
    w.field_bool("arrange_layers", state.details.arrange_layers);
    w.field_bool("proxy_enabled", state.details.proxy_enabled);
    w.field_str("aspect_ratio", &state.details.aspect_ratio);
    w.field_str("resolution", &state.details.resolution);
    w.field_u64("custom_width", u64::from(state.details.custom_width));
    w.field_u64("custom_height", u64::from(state.details.custom_height));
    w.field_str("frame_rate", &state.details.frame_rate);
    w.field_str("color_space", &state.details.color_space);
    w.end_obj();

    // 2. Layout ratios & mode
    w.key("layout");
    w.begin_obj();
    w.field_u64("mode", u64::from(layout_mode_to_u8(state.layout_mode)));
    w.field_f64("left_column_ratio", f64::from(state.left_column_ratio));
    w.field_f64("media_details_ratio", f64::from(state.media_details_ratio));
    w.field_f64("top_timeline_ratio", f64::from(state.top_timeline_ratio));
    w.end_obj();

    // 3. Timeline state, tracks, and linkage
    w.key("timeline_state");
    w.begin_obj();
    w.field_u64(
        "select_tool",
        u64::from(select_tool_to_u8(state.timeline.select_tool)),
    );
    w.field_bool("main_track_magnet", state.timeline.main_track_magnet);
    w.field_bool("auto_snapping", state.timeline.auto_snapping);
    w.field_bool("linkage", state.timeline.linkage);
    w.key("linkage_settings");
    w.begin_obj();
    let ls = state.timeline.linkage_settings;
    w.field_bool("text", ls.text);
    w.field_bool("effects", ls.effects);
    w.field_bool("stickers", ls.stickers);
    w.field_bool("filters", ls.filters);
    w.field_bool("adjust", ls.adjust);
    w.field_bool("overlay", ls.overlay);
    w.field_bool("audio", ls.audio);
    w.field_bool("sound_effects", ls.sound_effects);
    w.field_bool("text_to_speech", ls.text_to_speech);
    w.end_obj();
    w.field_bool("preview_axis", state.timeline.preview_axis);
    w.field_f64("zoom_level", f64::from(state.timeline.zoom_level));
    w.field_f64(
        "playhead_fraction",
        f64::from(state.timeline.playhead_fraction),
    );
    w.field_f64("timeline_playhead_secs", state.timeline_playhead_secs);
    w.field_opt_f64("timeline_range_in", state.timeline_range_in);
    w.field_opt_f64("timeline_range_out", state.timeline_range_out);
    w.key("main_track");
    w.begin_obj();
    w.field_bool("locked", state.main_track.locked);
    w.field_bool("hidden", state.main_track.hidden);
    w.field_bool("muted", state.main_track.muted);
    w.field_u64(
        "height_mode",
        u64::from(track_height_to_u8(state.main_track.height_mode)),
    );
    w.field_u64(
        "waveform_size",
        u64::from(waveform_size_to_u8(state.main_track.waveform_size)),
    );
    w.end_obj();
    w.key("overlay_tracks");
    w.begin_arr();
    for t in &state.overlay_tracks {
        w.arr_sep();
        w.begin_obj();
        w.field_bool("locked", t.locked);
        w.field_bool("hidden", t.hidden);
        w.field_bool("muted", t.muted);
        w.field_u64("height_mode", u64::from(track_height_to_u8(t.height_mode)));
        w.field_u64(
            "waveform_size",
            u64::from(waveform_size_to_u8(t.waveform_size)),
        );
        w.end_obj();
    }
    w.end_arr();
    w.key("audio_tracks");
    w.begin_arr();
    for t in &state.audio_tracks {
        w.arr_sep();
        w.begin_obj();
        w.field_bool("locked", t.locked);
        w.field_bool("muted", t.muted);
        w.field_u64("height_mode", u64::from(track_height_to_u8(t.height_mode)));
        w.end_obj();
    }
    w.end_arr();
    w.field_bool("caption_track_hidden", state.caption_track_hidden);
    w.field_bool("caption_track_locked", state.caption_track_locked);
    w.end_obj();

    // 4. Monotonic ID counters
    w.key("counters");
    w.begin_obj();
    w.field_u64("next_media_id", state.next_media_id);
    w.field_u64("next_timeline_clip_id", state.next_timeline_clip_id);
    w.field_u64("next_caption_clip_id", state.next_caption_clip_id);
    w.field_u64("next_marker_id", state.next_marker_id);
    w.field_u64("next_marker_number", state.next_marker_number);
    w.field_u64("next_marker_color_idx", u64::from(state.next_marker_color_idx));
    w.field_u64("next_clip_group_id", state.next_clip_group_id);
    w.field_u64("next_compound_idx", state.next_compound_idx);
    w.field_u64("next_multicam_idx", state.next_multicam_idx);
    w.end_obj();

    // 5. Imported media bin
    w.key("imported_media");
    w.begin_arr();
    for m in &state.imported_media {
        w.arr_sep();
        w.begin_obj();
        w.field_u64("id", m.id);
        w.field_str("path", &m.path);
        w.field_str("file_name", &m.file_name);
        w.field_u64("kind", u64::from(media_kind_to_u8(m.kind)));
        w.field_f64("duration_secs", m.duration_secs);
        w.field_u64("width", u64::from(m.width));
        w.field_u64("height", u64::from(m.height));
        w.field_f64("fps", f64::from(m.fps));
        w.field_i64("created_at_unix_ms", m.created_at_unix_ms);
        w.end_obj();
    }
    w.end_arr();

    if !state.internal_media_ids.is_empty() {
        let mut internal_ids: Vec<u64> = state.internal_media_ids.iter().copied().collect();
        internal_ids.sort_unstable();
        w.key("internal_media_ids");
        w.begin_arr();
        for id in internal_ids {
            w.arr_sep();
            w.u64_val(id);
        }
        w.end_arr();
    }

    // 6. Timeline clips (recursive)
    w.key("timeline_clips");
    w.begin_arr();
    for clip in &state.timeline_clips {
        w.arr_sep();
        write_timeline_clip(&mut w, clip);
    }
    w.end_arr();

    // 7. Caption / Text style & clips
    w.key("caption_style");
    write_caption_style(&mut w, &state.caption_style);
    w.key("caption_clips");
    w.begin_arr();
    for cap in &state.caption_clips {
        w.arr_sep();
        write_caption_clip(&mut w, cap);
    }
    w.end_arr();

    // 8. Timeline & Clip markers
    w.key("timeline_markers");
    w.begin_arr();
    for mk in &state.timeline_markers {
        w.arr_sep();
        w.begin_obj();
        w.field_u64("id", mk.id);
        w.field_f64("time_secs", mk.time_secs);
        w.field_opt_u64("clip_id", mk.clip_id);
        w.field_u64("color_idx", u64::from(mk.color_idx));
        w.field_str("title", &mk.title);
        w.field_bool("edited_title", mk.edited_title);
        w.end_obj();
    }
    w.end_arr();

    // 9. Saved text presets & favorites
    w.key("text_presets");
    w.begin_arr();
    for pr in &state.text_presets {
        w.arr_sep();
        w.begin_obj();
        w.field_str("name", &pr.name);
        w.key("style");
        write_caption_style(&mut w, &pr.style);
        w.end_obj();
    }
    w.end_arr();

    w.key("favorites");
    w.begin_obj();
    write_str_set_field(&mut w, "library", &state.favorite_library_ids);
    write_str_set_field(&mut w, "text_effects", &state.favorite_text_effect_ids);
    write_str_set_field(&mut w, "text_templates", &state.favorite_text_template_ids);
    write_str_set_field(&mut w, "audio_music", &state.favorite_audio_music_ids);
    write_str_set_field(&mut w, "audio_sfx", &state.favorite_audio_sfx_ids);
    write_str_set_field(&mut w, "stickers", &state.favorite_sticker_ids);
    write_str_set_field(&mut w, "effects", &state.favorite_effect_ids);
    write_str_set_field(&mut w, "transitions", &state.favorite_transition_ids);
    write_str_set_field(&mut w, "filters", &state.favorite_filter_ids);
    write_str_set_field(&mut w, "templates", &state.saved_template_ids);
    w.end_obj();

    // 10. Custom Project Cover (`CoverEditorView.qml`)
    if let Some(ref cover) = state.project_cover {
        w.key("project_cover");
        write_project_cover(&mut w, cover);
    }

    // 10b. Global edits applied state (`Project > Global edits`)
    if state.global_edits.iter().any(|&v| v) {
        w.key("global_edits");
        w.begin_arr();
        for flag in state.global_edits {
            w.arr_sep();
            w.bool_val(flag);
        }
        w.end_arr();
    }
    if let Some(ref ref_path) = state.color_match_reference_path {
        w.field_str("color_match_reference_path", ref_path);
    }
    if !state.global_volume_loudness_auto_ids.is_empty() {
        w.key("global_volume_loudness_auto_ids");
        w.begin_arr();
        for &id in &state.global_volume_loudness_auto_ids {
            w.arr_sep();
            w.u64_val(id);
        }
        w.end_arr();
    }
    if !state.global_volume_denoise_auto_ids.is_empty() {
        w.key("global_volume_denoise_auto_ids");
        w.begin_arr();
        for &id in &state.global_volume_denoise_auto_ids {
            w.arr_sep();
            w.u64_val(id);
        }
        w.end_arr();
    }
    if !state.global_voice_auto_ids.is_empty() {
        w.key("global_voice_auto_ids");
        w.begin_arr();
        for &id in &state.global_voice_auto_ids {
            w.arr_sep();
            w.u64_val(id);
        }
        w.end_arr();
    }
    if !state.global_quality_enhance_auto_ids.is_empty() {
        w.key("global_quality_enhance_auto_ids");
        w.begin_arr();
        for &id in &state.global_quality_enhance_auto_ids {
            w.arr_sep();
            w.u64_val(id);
        }
        w.end_arr();
    }
    if !state.global_quality_optical_flow_auto_ids.is_empty() {
        w.key("global_quality_optical_flow_auto_ids");
        w.begin_arr();
        for &id in &state.global_quality_optical_flow_auto_ids {
            w.arr_sep();
            w.u64_val(id);
        }
        w.end_arr();
    }

    // 11. Multi-timeline tab registry (`MainTimelineManagerModel`)
    w.key("multi_timelines");
    w.begin_obj();
    w.field_u64("active_timeline_id", state.timelines.active_timeline_id);
    w.field_u64("next_timeline_id", state.timelines.next_timeline_id);
    w.key("entries");
    w.begin_arr();
    for entry in &state.timelines.entries {
        w.arr_sep();
        w.begin_obj();
        w.field_u64("id", entry.id);
        w.field_str("name", &entry.name);
        w.field_bool("is_main", entry.is_main);
        if let Some(ref snap) = entry.snapshot {
            w.key("snapshot");
            write_timeline_tab_snapshot(&mut w, snap);
        }
        w.end_obj();
    }
    w.end_arr();
    w.end_obj();

    w.end_obj();
    w.finish()
}

fn write_timeline_tab_snapshot(w: &mut JsonWriter, snap: &TimelineTabSnapshot) {
    w.begin_obj();
    w.field_f64("playhead_secs", snap.timeline_playhead_secs);
    w.field_f64("zoom_level", f64::from(snap.zoom_level));
    w.field_opt_f64("range_in", snap.timeline_range_in);
    w.field_opt_f64("range_out", snap.timeline_range_out);
    w.field_bool("caption_track_hidden", snap.caption_track_hidden);
    w.field_bool("caption_track_locked", snap.caption_track_locked);
    w.field_u64("next_timeline_clip_id", snap.next_timeline_clip_id);
    w.field_u64("next_caption_clip_id", snap.next_caption_clip_id);
    w.field_u64("next_marker_id", snap.next_marker_id);
    w.field_u64("next_marker_number", snap.next_marker_number);
    w.field_u64("next_marker_color_idx", u64::from(snap.next_marker_color_idx));
    w.field_u64("next_clip_group_id", snap.next_clip_group_id);
    w.field_u64("next_compound_idx", snap.next_compound_idx);
    w.field_u64("next_multicam_idx", snap.next_multicam_idx);

    w.key("main_track");
    w.begin_obj();
    w.field_bool("locked", snap.main_track.locked);
    w.field_bool("hidden", snap.main_track.hidden);
    w.field_bool("muted", snap.main_track.muted);
    w.field_u64("height_mode", u64::from(track_height_to_u8(snap.main_track_height_mode)));
    w.field_u64("waveform_size", u64::from(waveform_size_to_u8(snap.main_track_waveform_size)));
    w.end_obj();

    w.key("overlay_tracks");
    w.begin_arr();
    for t in &snap.overlay_tracks {
        w.arr_sep();
        w.begin_obj();
        w.field_bool("locked", t.locked);
        w.field_bool("hidden", t.hidden);
        w.field_bool("muted", t.muted);
        w.field_u64("height_mode", u64::from(track_height_to_u8(t.height_mode)));
        w.field_u64("waveform_size", u64::from(waveform_size_to_u8(t.waveform_size)));
        w.end_obj();
    }
    w.end_arr();

    w.key("audio_tracks");
    w.begin_arr();
    for t in &snap.audio_tracks {
        w.arr_sep();
        w.begin_obj();
        w.field_bool("locked", t.locked);
        w.field_bool("muted", t.muted);
        w.field_u64("height_mode", u64::from(track_height_to_u8(t.height_mode)));
        w.end_obj();
    }
    w.end_arr();

    w.key("timeline_clips");
    w.begin_arr();
    for clip in &snap.timeline_clips {
        w.arr_sep();
        write_timeline_clip(w, clip);
    }
    w.end_arr();

    w.key("caption_style");
    write_caption_style(w, &snap.caption_style);
    w.key("caption_clips");
    w.begin_arr();
    for cap in &snap.caption_clips {
        w.arr_sep();
        write_caption_clip(w, cap);
    }
    w.end_arr();

    w.key("timeline_markers");
    w.begin_arr();
    for mk in &snap.timeline_markers {
        w.arr_sep();
        w.begin_obj();
        w.field_u64("id", mk.id);
        w.field_f64("time_secs", mk.time_secs);
        w.field_opt_u64("clip_id", mk.clip_id);
        w.field_u64("color_idx", u64::from(mk.color_idx));
        w.field_str("title", &mk.title);
        w.field_bool("edited_title", mk.edited_title);
        w.end_obj();
    }
    w.end_arr();
    if let Some(ref cover) = snap.project_cover {
        w.key("project_cover");
        write_project_cover(w, cover);
    }
    if snap.global_edits.iter().any(|&v| v) {
        w.key("global_edits");
        w.begin_arr();
        for flag in snap.global_edits {
            w.arr_sep();
            w.bool_val(flag);
        }
        w.end_arr();
    }
    if let Some(ref ref_path) = snap.color_match_reference_path {
        w.field_str("color_match_reference_path", ref_path);
    }
    if !snap.global_volume_loudness_auto_ids.is_empty() {
        w.key("global_volume_loudness_auto_ids");
        w.begin_arr();
        for &id in &snap.global_volume_loudness_auto_ids {
            w.arr_sep();
            w.u64_val(id);
        }
        w.end_arr();
    }
    if !snap.global_volume_denoise_auto_ids.is_empty() {
        w.key("global_volume_denoise_auto_ids");
        w.begin_arr();
        for &id in &snap.global_volume_denoise_auto_ids {
            w.arr_sep();
            w.u64_val(id);
        }
        w.end_arr();
    }
    if !snap.global_voice_auto_ids.is_empty() {
        w.key("global_voice_auto_ids");
        w.begin_arr();
        for &id in &snap.global_voice_auto_ids {
            w.arr_sep();
            w.u64_val(id);
        }
        w.end_arr();
    }
    if !snap.global_quality_enhance_auto_ids.is_empty() {
        w.key("global_quality_enhance_auto_ids");
        w.begin_arr();
        for &id in &snap.global_quality_enhance_auto_ids {
            w.arr_sep();
            w.u64_val(id);
        }
        w.end_arr();
    }
    if !snap.global_quality_optical_flow_auto_ids.is_empty() {
        w.key("global_quality_optical_flow_auto_ids");
        w.begin_arr();
        for &id in &snap.global_quality_optical_flow_auto_ids {
            w.arr_sep();
            w.u64_val(id);
        }
        w.end_arr();
    }
    w.end_obj();
}

fn write_project_cover(w: &mut JsonWriter, c: &crate::cover::ProjectCoverConfig) {
    w.begin_obj();
    match &c.source {
        crate::cover::CoverSourceKind::VideoFrame { time_secs } => {
            w.field_str("source_kind", "video_frame");
            w.field_f64("source_time_secs", *time_secs);
        }
        crate::cover::CoverSourceKind::LocalImage { path } => {
            w.field_str("source_kind", "local_image");
            w.field_str("source_path", path);
        }
    }
    w.field_f64("crop_left", f64::from(c.crop.left));
    w.field_f64("crop_top", f64::from(c.crop.top));
    w.field_f64("crop_right", f64::from(c.crop.right));
    w.field_f64("crop_bottom", f64::from(c.crop.bottom));
    if let Some(ref rp) = c.rendered_cover_path {
        w.field_str("rendered_cover_path", rp);
    }
    w.field_u64("updated_at_ms", c.updated_at_ms);
    w.end_obj();
}

fn write_str_set_field(w: &mut JsonWriter, key: &str, set: &HashSet<String>) {
    let mut sorted: Vec<&str> = set.iter().map(String::as_str).collect();
    sorted.sort_unstable();
    w.key(key);
    w.begin_arr();
    for s in sorted {
        w.arr_sep();
        w.str_val(s);
    }
    w.end_arr();
}

fn write_scalar_kfs(w: &mut JsonWriter, key: &str, kfs: &[ScalarKeyframe]) {
    w.key(key);
    w.begin_arr();
    for k in kfs {
        w.arr_sep();
        w.begin_arr();
        w.arr_sep();
        w.f64_val(k.offset_secs);
        w.arr_sep();
        w.f64_val(f64::from(k.value));
        w.end_arr();
    }
    w.end_arr();
}

fn write_rgba_field(w: &mut JsonWriter, key: &str, rgba: [u8; 4]) {
    w.key(key);
    w.begin_arr();
    for b in rgba {
        w.arr_sep();
        w.u64_val(u64::from(b));
    }
    w.end_arr();
}

fn write_rgb_field(w: &mut JsonWriter, key: &str, rgb: [u8; 3]) {
    w.key(key);
    w.begin_arr();
    for b in rgb {
        w.arr_sep();
        w.u64_val(u64::from(b));
    }
    w.end_arr();
}

fn write_timeline_clip(w: &mut JsonWriter, c: &TimelineClip) {
    w.begin_obj();
    w.field_u64("id", c.id);
    w.field_u64("media_id", c.media_id);
    w.field_u64("track_index", c.track_index as u64);
    w.field_f64("start_secs", c.start_secs);
    w.field_f64("trim_in_secs", c.trim_in_secs);
    w.field_f64("trim_out_secs", c.trim_out_secs);
    w.field_f64("volume_db", f64::from(c.volume_db));
    w.field_bool("disabled", c.disabled);

    w.key("transform");
    w.begin_obj();
    w.field_f64("scale_x", f64::from(c.transform.scale_x));
    w.field_f64("scale_y", f64::from(c.transform.scale_y));
    w.field_bool("uniform_scale", c.transform.uniform_scale);
    w.field_f64("pos_x", f64::from(c.transform.pos_x));
    w.field_f64("pos_y", f64::from(c.transform.pos_y));
    w.field_f64("rotate_deg", f64::from(c.transform.rotate_deg));
    w.end_obj();

    w.key("transform_keyframes");
    w.begin_obj();
    write_scalar_kfs(w, "scale_x", &c.transform_keyframes.scale_x);
    write_scalar_kfs(w, "scale_y", &c.transform_keyframes.scale_y);
    write_scalar_kfs(w, "pos_x", &c.transform_keyframes.pos_x);
    write_scalar_kfs(w, "pos_y", &c.transform_keyframes.pos_y);
    write_scalar_kfs(w, "rotate_deg", &c.transform_keyframes.rotate_deg);
    write_scalar_kfs(w, "opacity", &c.transform_keyframes.opacity);
    w.end_obj();

    w.key("blend");
    w.begin_obj();
    w.field_bool("enabled", c.blend.enabled);
    w.field_u64("mode", u64::from(blend_mode_to_u8(c.blend.mode)));
    w.field_f64("opacity", f64::from(c.blend.opacity));
    w.end_obj();

    let qt = &c.quick_tools;
    w.key("quick_tools");
    w.begin_obj();
    w.field_bool("mirror_h", qt.mirror_h);
    w.field_bool("reversed", qt.reversed);
    if let Some((a, b)) = qt.reversed_source_range {
        w.key("reversed_source_range");
        w.begin_arr();
        w.arr_sep();
        w.f64_val(a);
        w.arr_sep();
        w.f64_val(b);
        w.end_arr();
    }
    w.field_opt_f64("frozen_frame_secs", qt.frozen_frame_secs);
    w.field_bool("auto_removal", qt.auto_removal);
    w.field_u64("auto_removal_feather", u64::from(qt.auto_removal_feather));
    w.field_i64("auto_removal_expand", i64::from(qt.auto_removal_expand));
    w.field_bool("auto_adjust", qt.auto_adjust);
    w.field_u64("auto_adjust_intensity", u64::from(qt.auto_adjust_intensity));
    w.field_bool("color_match", qt.color_match);
    w.field_u64("color_match_intensity", u64::from(qt.color_match_intensity));
    w.field_bool("stabilize", qt.stabilize);
    w.field_u64("stabilize_level", u64::from(qt.stabilize_level as u8));
    w.field_bool("enhance_quality", qt.enhance_quality);
    w.field_u64(
        "enhance_quality_level",
        u64::from(qt.enhance_quality_level as u8),
    );
    w.field_bool("reduce_image_noise", qt.reduce_image_noise);
    w.field_u64(
        "reduce_image_noise_level",
        u64::from(qt.reduce_image_noise_level as u8),
    );
    w.field_bool("optical_flow", qt.optical_flow);
    w.field_u64("optical_flow_fps", u64::from(qt.optical_flow_fps as u8));
    w.field_bool("audio_extracted", qt.audio_extracted);
    w.field_opt_u64("extracted_audio_clip_id", qt.extracted_audio_clip_id);
    w.field_bool("is_extracted_audio", qt.is_extracted_audio);
    w.field_bool("vocal_isolation", qt.vocal_isolation);
    w.field_bool("vocal_isolation_keep", qt.vocal_isolation_keep);
    w.field_bool("reduce_noise", qt.reduce_noise);
    w.field_bool("enhance_voice", qt.enhance_voice);
    w.field_bool("normalize_loudness", qt.normalize_loudness);
    w.field_opt_u64("ai_beat_mode", qt.ai_beat_mode.map(u64::from));
    w.end_obj();

    let m = &c.meta;
    w.key("meta");
    w.begin_obj();
    w.field_opt_u64("group_id", m.group_id);
    w.field_opt_str("custom_label", m.custom_label.as_deref());
    w.key("crop");
    w.begin_obj();
    w.field_f64("left", f64::from(m.crop.left));
    w.field_f64("top", f64::from(m.crop.top));
    w.field_f64("right", f64::from(m.crop.right));
    w.field_f64("bottom", f64::from(m.crop.bottom));
    w.field_f64("rotate_deg", f64::from(m.crop.rotate_deg));
    w.field_u64("ratio_idx", m.crop.ratio_idx as u64);
    w.end_obj();
    w.field_bool("speed_curve_enabled", m.speed_curve_enabled);
    w.key("speed_curve_points");
    w.begin_arr();
    for pt in &m.speed_curve_points {
        w.arr_sep();
        w.begin_arr();
        w.arr_sep();
        w.f64_val(f64::from(pt.t));
        w.arr_sep();
        w.f64_val(f64::from(pt.speed));
        w.end_arr();
    }
    w.end_arr();
    w.field_f64("speed_rate", f64::from(m.speed_rate));
    w.field_opt_str("restore_lut", m.restore_lut.as_deref());
    w.key("active_effects");
    w.begin_arr();
    for ef in &m.active_effects {
        w.arr_sep();
        w.str_val(ef);
    }
    w.end_arr();
    if let Some(tr) = &m.in_transition {
        w.key("in_transition");
        w.begin_obj();
        w.field_str("preset_id", &tr.preset_id);
        w.field_str("title", &tr.title);
        w.field_f64("duration_secs", tr.duration_secs);
        w.end_obj();
    }
    if let Some(fl) = &m.active_filter {
        w.key("active_filter");
        w.begin_obj();
        w.field_str("preset_id", &fl.preset_id);
        w.field_str("title", &fl.title);
        w.field_f64("intensity_pct", f64::from(fl.intensity_pct));
        w.end_obj();
    }
    if let Some(tp) = &m.active_template {
        w.key("active_template");
        w.begin_obj();
        w.field_str("template_id", &tp.template_id);
        w.field_str("title", &tp.title);
        w.field_u64("slot_index", u64::from(tp.slot_index));
        w.field_u64("total_slots", u64::from(tp.total_slots));
        w.field_str("overlay_text", &tp.overlay_text);
        w.end_obj();
    }
    if let Some(sm) = &m.sticker_meta {
        w.key("sticker_meta");
        w.begin_obj();
        w.field_str("effect_id", &sm.effect_id);
        w.field_str("title", &sm.title);
        w.field_opt_str("anim_source_path", sm.anim_source_path.as_deref());
        w.field_opt_str("thumb_source_path", sm.thumb_source_path.as_deref());
        w.field_opt_str("in_anim_id", sm.in_anim_id.as_deref());
        w.field_f64("in_anim_duration_secs", f64::from(sm.in_anim_duration_secs));
        w.field_opt_str("out_anim_id", sm.out_anim_id.as_deref());
        w.field_f64("out_anim_duration_secs", f64::from(sm.out_anim_duration_secs));
        w.field_opt_str("loop_anim_id", sm.loop_anim_id.as_deref());
        w.field_f64("loop_anim_speed_secs", f64::from(sm.loop_anim_speed_secs));
        w.field_bool("tracking_scale", sm.tracking_scale);
        w.field_bool("tracking_distance", sm.tracking_distance);
        if let Some(ref sh) = sm.shape {
            w.key("shape");
            w.begin_obj();
            w.field_u64("kind", u64::from(crate::clip::ClipShapeSpec::shape_kind_code(sh.kind)));
            w.field_f64("width_px", f64::from(sh.width_px));
            w.field_f64("height_px", f64::from(sh.height_px));
            if sh.is_line_shape() {
                w.field_f64("line_dx", f64::from(sh.line_dx));
                w.field_f64("line_dy", f64::from(sh.line_dy));
            }
            w.field_bool("lock_aspect", sh.lock_aspect);
            w.field_f64("opacity_pct", f64::from(sh.opacity_pct));
            w.field_bool("fill_enabled", sh.fill_enabled);
            w.field_u64("fill_mode", u64::from(sh.fill_mode.code()));
            w.key("fill_color_rgb");
            w.begin_arr();
            for c in sh.fill_color_rgb {
                w.arr_sep();
                w.u64_val(u64::from(c));
            }
            w.end_arr();
            w.key("fill_gradient_end_rgb");
            w.begin_arr();
            for c in sh.fill_gradient_end_rgb {
                w.arr_sep();
                w.u64_val(u64::from(c));
            }
            w.end_arr();
            w.field_f64("fill_gradient_angle_deg", f64::from(sh.fill_gradient_angle_deg));
            w.field_f64("fill_opacity_pct", f64::from(sh.fill_opacity_pct));
            w.field_bool("stroke_enabled", sh.stroke_enabled);
            w.field_u64("stroke_style", u64::from(sh.stroke_style.code()));
            w.field_u64("stroke_start_cap", u64::from(sh.stroke_start_cap.code()));
            w.field_u64("stroke_end_cap", u64::from(sh.stroke_end_cap.code()));
            w.key("stroke_color_rgb");
            w.begin_arr();
            for c in sh.stroke_color_rgb {
                w.arr_sep();
                w.u64_val(u64::from(c));
            }
            w.end_arr();
            w.field_f64("stroke_weight", f64::from(sh.stroke_weight));
            w.field_f64("stroke_opacity_pct", f64::from(sh.stroke_opacity_pct));
            w.field_bool("radius_enabled", sh.radius_enabled);
            w.field_f64("corner_radius", f64::from(sh.corner_radius));
            w.field_bool("per_corner_enabled", sh.per_corner_enabled);
            w.key("corner_radii");
            w.begin_arr();
            for r in sh.corner_radii {
                w.arr_sep();
                w.f64_val(f64::from(r));
            }
            w.end_arr();
            w.field_bool("shadow_enabled", sh.shadow_enabled);
            w.key("shadow_color_rgb");
            w.begin_arr();
            for c in sh.shadow_color_rgb {
                w.arr_sep();
                w.u64_val(u64::from(c));
            }
            w.end_arr();
            w.field_f64("shadow_distance", f64::from(sh.shadow_distance));
            w.field_f64("shadow_angle_deg", f64::from(sh.shadow_angle_deg));
            w.field_f64("shadow_opacity_pct", f64::from(sh.shadow_opacity_pct));
            if !sh.custom_points.is_empty() {
                w.key("custom_points");
                w.begin_arr();
                for pt in &sh.custom_points {
                    w.arr_sep();
                    w.begin_arr();
                    w.arr_sep();
                    w.f64_val(f64::from(pt[0]));
                    w.arr_sep();
                    w.f64_val(f64::from(pt[1]));
                    w.end_arr();
                }
                w.end_arr();
            }
            if !sh.custom_nodes.is_empty() {
                w.field_bool("custom_closed", sh.custom_closed);
                w.key("custom_nodes");
                w.begin_arr();
                for n in &sh.custom_nodes {
                    w.arr_sep();
                    w.begin_arr();
                    for v in [
                        n.anchor[0],
                        n.anchor[1],
                        n.handle_in[0],
                        n.handle_in[1],
                        n.handle_out[0],
                        n.handle_out[1],
                    ] {
                        w.arr_sep();
                        w.f64_val(f64::from(v));
                    }
                    w.end_arr();
                }
                w.end_arr();
            }
            w.end_obj();
        }
        w.end_obj();
    }

    // AudioBasicSettings
    let ab = &m.audio_basic;
    w.key("audio_basic");
    w.begin_obj();
    w.field_bool("basic_enabled", ab.basic_enabled);
    w.field_f64("fade_in_secs", f64::from(ab.fade_in_secs));
    w.field_f64("fade_out_secs", f64::from(ab.fade_out_secs));
    write_scalar_kfs(w, "volume_keyframes", &ab.volume_keyframes);
    w.field_f64("target_loudness_lufs", f64::from(ab.target_loudness_lufs));
    w.field_opt_f64(
        "measured_loudness_lufs",
        ab.measured_loudness_lufs.map(f64::from),
    );
    w.field_f64("normalize_gain_db", f64::from(ab.normalize_gain_db));
    w.field_u64(
        "enhance_voice_intensity",
        u64::from(ab.enhance_voice_intensity),
    );
    w.field_bool("audio_translator_enabled", ab.audio_translator_enabled);
    w.field_u64(
        "audio_translator_source_idx",
        ab.audio_translator_source_idx as u64,
    );
    w.field_opt_u64(
        "audio_translator_target_idx",
        ab.audio_translator_target_idx.map(|x| x as u64),
    );
    w.field_bool("audio_translator_lip_sync", ab.audio_translator_lip_sync);
    w.field_opt_u64(
        "audio_translator_applied_source_idx",
        ab.audio_translator_applied_source_idx.map(|x| x as u64),
    );
    w.field_opt_u64(
        "audio_translator_applied_target_idx",
        ab.audio_translator_applied_target_idx.map(|x| x as u64),
    );
    w.field_bool("fill_channel_enabled", ab.fill_channel_enabled);
    w.field_u64("fill_channel_mode", ab.fill_channel_mode.index() as u64);
    w.field_bool("change_audio_pitch", ab.change_audio_pitch);
    w.field_opt_str("voice_filter_id", ab.voice_filter_id.as_deref());
    w.field_f64("voice_filter_param0", f64::from(ab.voice_filter_param0));
    w.field_f64("voice_filter_param1", f64::from(ab.voice_filter_param1));
    w.field_opt_str("voice_character_id", ab.voice_character_id.as_deref());
    w.field_f64(
        "voice_character_param0",
        f64::from(ab.voice_character_param0),
    );
    w.field_f64(
        "voice_character_param1",
        f64::from(ab.voice_character_param1),
    );
    w.field_opt_str("speech_to_song_id", ab.speech_to_song_id.as_deref());
    w.end_obj();

    // VideoBasicEffects
    let fx = &m.basic_fx;
    w.key("basic_fx");
    w.begin_obj();
    w.field_bool("ai_remove_enabled", fx.ai_remove_enabled);
    w.field_u64("ai_remove_tool", u64::from(fx.ai_remove_tool));
    w.field_f64("ai_remove_size", f64::from(fx.ai_remove_size));
    w.field_str("ai_remove_prompt", &fx.ai_remove_prompt);
    w.field_bool("ai_remove_applied", fx.ai_remove_applied);
    w.key("ai_remove_strokes");
    w.begin_arr();
    for st in &fx.ai_remove_strokes {
        w.arr_sep();
        w.begin_arr();
        w.arr_sep();
        w.f64_val(f64::from(st.x_norm));
        w.arr_sep();
        w.f64_val(f64::from(st.y_norm));
        w.arr_sep();
        w.f64_val(f64::from(st.radius_norm));
        w.end_arr();
    }
    w.end_arr();
    w.field_bool("ai_expand_enabled", fx.ai_expand_enabled);
    w.field_u64("ai_expand_aspect_idx", fx.ai_expand_aspect_idx as u64);
    w.field_bool("ai_expand_applied", fx.ai_expand_applied);
    w.field_bool("ai_remix_enabled", fx.ai_remix_enabled);
    w.field_str("ai_remix_prompt", &fx.ai_remix_prompt);
    w.field_opt_str("ai_remix_local_style", fx.ai_remix_local_style.as_deref());
    w.field_bool("eye_contact_enabled", fx.eye_contact_enabled);
    w.field_bool("lip_sync_enabled", fx.lip_sync_enabled);
    w.field_u64("lip_sync_tab", u64::from(fx.lip_sync_tab));
    w.field_str("lip_sync_text", &fx.lip_sync_text);
    w.field_u64("lip_sync_voice_idx", fx.lip_sync_voice_idx as u64);
    w.field_bool("lip_sync_keep_bg_sound", fx.lip_sync_keep_bg_sound);
    w.field_bool("relight_enabled", fx.relight_enabled);
    w.field_u64("relight_tab", u64::from(fx.relight_tab));
    w.field_u64("relight_preset_idx", fx.relight_preset_idx as u64);
    w.field_u64("relight_light_idx", fx.relight_light_idx as u64);
    w.key("relight_lights");
    w.begin_arr();
    for l in &fx.relight_lights {
        w.arr_sep();
        w.begin_obj();
        w.field_u64("type_idx", l.type_idx as u64);
        w.field_u64("object_idx", l.object_idx as u64);
        write_rgb_field(w, "color_rgb", l.color_rgb);
        w.field_f64("intensity", f64::from(l.intensity));
        w.field_f64("radius", f64::from(l.radius));
        w.field_f64("distance", f64::from(l.distance));
        w.field_f64("pos_x", f64::from(l.pos_x));
        w.field_f64("pos_y", f64::from(l.pos_y));
        w.field_f64("highlights", f64::from(l.highlights));
        w.field_f64("brightness", f64::from(l.brightness));
        write_scalar_kfs(w, "kf_intensity", &l.kf_intensity);
        write_scalar_kfs(w, "kf_radius", &l.kf_radius);
        write_scalar_kfs(w, "kf_distance", &l.kf_distance);
        write_scalar_kfs(w, "kf_pos_x", &l.kf_pos_x);
        write_scalar_kfs(w, "kf_pos_y", &l.kf_pos_y);
        write_scalar_kfs(w, "kf_highlights", &l.kf_highlights);
        w.end_obj();
    }
    w.end_arr();
    w.field_bool("auto_reframe_enabled", fx.auto_reframe_enabled);
    w.field_u64("auto_reframe_ratio_idx", fx.auto_reframe_ratio_idx as u64);
    w.field_u64("auto_reframe_stab_idx", fx.auto_reframe_stab_idx as u64);
    w.field_u64("auto_reframe_speed_idx", fx.auto_reframe_speed_idx as u64);
    w.field_bool("auto_reframe_applied", fx.auto_reframe_applied);
    w.field_bool("remove_flickers_enabled", fx.remove_flickers_enabled);
    w.field_u64("remove_flickers_mode_idx", fx.remove_flickers_mode_idx as u64);
    w.field_u64("remove_flickers_level_idx", fx.remove_flickers_level_idx as u64);
    w.field_bool("ai_movement_enabled", fx.ai_movement_enabled);
    w.field_u64("ai_movement_preset_idx", fx.ai_movement_preset_idx as u64);
    w.field_f64("ai_movement_scale", f64::from(fx.ai_movement_scale));
    w.field_f64("ai_movement_rotation", f64::from(fx.ai_movement_rotation));
    w.field_f64("ai_movement_distance", f64::from(fx.ai_movement_distance));
    w.field_bool("camera_tracking_enabled", fx.camera_tracking_enabled);
    w.field_u64(
        "camera_tracking_target_idx",
        fx.camera_tracking_target_idx as u64,
    );
    w.key("camera_tracking_roi");
    w.begin_arr();
    for v in fx.camera_tracking_roi {
        w.arr_sep();
        w.f64_val(f64::from(v));
    }
    w.end_arr();
    w.field_bool("camera_tracking_applied", fx.camera_tracking_applied);
    w.field_bool("motion_blur_enabled", fx.motion_blur_enabled);
    w.field_f64("motion_blur_blur", f64::from(fx.motion_blur_blur));
    w.field_f64("motion_blur_blend", f64::from(fx.motion_blur_blend));
    w.field_u64("motion_blur_dir_idx", fx.motion_blur_dir_idx as u64);
    w.field_u64("motion_blur_speed_idx", fx.motion_blur_speed_idx as u64);
    w.field_bool("canvas_enabled", fx.canvas_enabled);
    w.field_u64("canvas_mode_idx", fx.canvas_mode_idx as u64);
    w.field_u64("canvas_blur_idx", fx.canvas_blur_idx as u64);
    write_rgb_field(w, "canvas_color_rgb", fx.canvas_color_rgb);
    w.field_u64("canvas_pattern_idx", fx.canvas_pattern_idx as u64);
    w.field_opt_str(
        "canvas_brand_image_path",
        fx.canvas_brand_image_path.as_deref(),
    );
    w.field_bool("custom_removal_enabled", fx.custom_removal_enabled);
    w.field_bool("custom_removal_applied", fx.custom_removal_applied);
    w.field_u64("custom_removal_tool", u64::from(fx.custom_removal_tool));
    w.field_f64("custom_removal_size", f64::from(fx.custom_removal_size));
    w.field_f64("custom_removal_anchor_secs", fx.custom_removal_anchor_secs);
    w.key("custom_removal_strokes");
    w.begin_arr();
    for st in &fx.custom_removal_strokes {
        w.arr_sep();
        w.begin_obj();
        w.field_u64("tool", u64::from(st.tool));
        w.field_f64("radius_norm", f64::from(st.radius_norm));
        w.key("points");
        w.begin_arr();
        for pt in &st.points {
            w.arr_sep();
            w.begin_arr();
            w.arr_sep();
            w.f64_val(f64::from(pt[0]));
            w.arr_sep();
            w.f64_val(f64::from(pt[1]));
            w.end_arr();
        }
        w.end_arr();
        w.end_obj();
    }
    w.end_arr();
    w.end_obj();

    w.key("compound_children");
    w.begin_arr();
    for ch in &m.compound_children {
        w.arr_sep();
        write_timeline_clip(w, ch);
    }
    w.end_arr();
    w.key("multicam_angles");
    w.begin_arr();
    for ang in &m.multicam_angles {
        w.arr_sep();
        write_timeline_clip(w, ang);
    }
    w.end_arr();
    w.field_u64("active_multicam_idx", m.active_multicam_idx as u64);
    w.end_obj();
    w.end_obj();
}

fn write_caption_style(w: &mut JsonWriter, s: &CaptionStyle) {
    w.begin_obj();
    w.field_bool("apply_to_all", s.apply_to_all);
    w.field_str("font_family", &s.font_family);
    w.field_f64("font_size", f64::from(s.font_size));
    w.field_bool("bold", s.bold);
    w.field_bool("underline", s.underline);
    w.field_bool("italic", s.italic);
    w.field_u64("case_mode", u64::from(case_mode_to_u8(s.case_mode)));
    write_rgba_field(w, "color_rgba", s.color_rgba);
    w.key("color_keyframes");
    w.begin_arr();
    for kf in &s.color_keyframes {
        w.arr_sep();
        w.begin_obj();
        w.field_f64("time_secs", kf.time_secs);
        write_rgba_field(w, "rgba", kf.rgba);
        w.end_obj();
    }
    w.end_arr();
    w.field_f64("char_spacing", f64::from(s.char_spacing));
    w.field_f64("line_spacing", f64::from(s.line_spacing));
    w.field_u64("alignment", u64::from(alignment_to_u8(s.alignment)));
    w.field_opt_u64("preset_style_index", s.preset_style_index.map(|x| x as u64));
    w.field_opt_u64("bubble_style_index", s.bubble_style_index.map(|x| x as u64));
    w.field_opt_str("bubble_asset_id", s.bubble_asset_id.as_deref());
    w.field_opt_u64("text_effect_index", s.text_effect_index.map(|x| x as u64));
    w.field_opt_str("text_effect_asset_id", s.text_effect_asset_id.as_deref());
    w.field_opt_str("in_anim_id", s.in_anim_id.as_deref());
    w.field_f64("in_anim_duration_secs", f64::from(s.in_anim_duration_secs));
    w.field_opt_str("out_anim_id", s.out_anim_id.as_deref());
    w.field_f64(
        "out_anim_duration_secs",
        f64::from(s.out_anim_duration_secs),
    );
    w.field_opt_str("loop_anim_id", s.loop_anim_id.as_deref());
    w.field_f64("loop_anim_speed_secs", f64::from(s.loop_anim_speed_secs));
    w.key("pos_offset_norm");
    w.begin_arr();
    w.arr_sep();
    w.f64_val(f64::from(s.pos_offset_norm[0]));
    w.arr_sep();
    w.f64_val(f64::from(s.pos_offset_norm[1]));
    w.end_arr();
    w.field_f64("scale", f64::from(s.scale));
    w.field_bool("uniform_scale", s.uniform_scale);
    w.field_f64("scale_x", f64::from(s.scale_x));
    w.field_f64("scale_y", f64::from(s.scale_y));
    w.field_opt_f64("fixed_width_norm", s.fixed_width_norm.map(f64::from));
    w.field_f64("rotation_deg", f64::from(s.rotation_deg));
    w.field_bool("blend_enabled", s.blend_enabled);
    w.field_f64("opacity", f64::from(s.opacity));
    w.field_bool("stroke_enabled", s.stroke_enabled);
    write_rgba_field(w, "stroke_color_rgba", s.stroke_color_rgba);
    w.field_f64("stroke_thickness", f64::from(s.stroke_thickness));
    w.field_bool("background_enabled", s.background_enabled);
    w.field_u64(
        "background_wrap_mode",
        u64::from(bg_wrap_mode_to_u8(s.background_wrap_mode)),
    );
    write_rgba_field(w, "background_color_rgba", s.background_color_rgba);
    w.field_f64("background_opacity", f64::from(s.background_opacity));
    w.field_f64("background_radius", f64::from(s.background_radius));
    w.field_f64("background_padding_w", f64::from(s.background_padding_w));
    w.field_f64("background_padding_h", f64::from(s.background_padding_h));
    w.field_f64("background_offset_y", f64::from(s.background_offset_y));
    w.field_f64("background_offset_x", f64::from(s.background_offset_x));
    w.field_bool("glow_enabled", s.glow_enabled);
    w.field_u64("glow_style", u64::from(glow_style_to_u8(s.glow_style)));
    write_rgba_field(w, "glow_color_rgba", s.glow_color_rgba);
    w.field_f64("glow_intensity", f64::from(s.glow_intensity));
    w.field_f64("glow_range", f64::from(s.glow_range));
    w.field_f64("glow_offset_y", f64::from(s.glow_offset_y));
    w.field_f64("glow_offset_x", f64::from(s.glow_offset_x));
    w.field_bool("shadow_enabled", s.shadow_enabled);
    write_rgba_field(w, "shadow_color_rgba", s.shadow_color_rgba);
    w.field_f64("shadow_opacity", f64::from(s.shadow_opacity));
    w.field_f64("shadow_blur", f64::from(s.shadow_blur));
    w.field_f64("shadow_distance", f64::from(s.shadow_distance));
    w.field_f64("shadow_angle_deg", f64::from(s.shadow_angle_deg));
    w.field_bool("curve_enabled", s.curve_enabled);
    w.field_f64("curve_strength", f64::from(s.curve_strength));
    w.field_bool("tracking_enabled", s.tracking_enabled);
    w.field_u64("tracking_mode", u64::from(tracking_mode_to_u8(s.tracking_mode)));
    w.field_u64(
        "tracking_direction",
        u64::from(tracking_dir_to_u8(s.tracking_direction)),
    );
    w.field_bool("tracking_scale_enabled", s.tracking_scale_enabled);
    w.field_bool("tracking_distance_enabled", s.tracking_distance_enabled);
    w.key("tracking_roi");
    w.begin_arr();
    for v in s.tracking_roi {
        w.arr_sep();
        w.f64_val(f64::from(v));
    }
    w.end_arr();
    w.field_bool("tracking_applied", s.tracking_applied);
    w.key("tracking_keyframes");
    w.begin_arr();
    for kf in &s.tracking_keyframes {
        w.arr_sep();
        w.begin_arr();
        w.arr_sep();
        w.f64_val(kf.time_secs);
        w.arr_sep();
        w.f64_val(f64::from(kf.pos_offset_norm[0]));
        w.arr_sep();
        w.f64_val(f64::from(kf.pos_offset_norm[1]));
        w.arr_sep();
        w.f64_val(f64::from(kf.scale_mul));
        w.end_arr();
    }
    w.end_arr();
    w.field_opt_str("tts_voice_id", s.tts_voice_id.as_deref());
    w.field_opt_str("tts_custom_voice_id", s.tts_custom_voice_id.as_deref());
    w.field_opt_u64("tts_audio_clip_id", s.tts_audio_clip_id);
    w.field_opt_str("ai_avatar_id", s.ai_avatar_id.as_deref());
    w.field_opt_str("ai_avatar_custom_id", s.ai_avatar_custom_id.as_deref());
    w.field_u64(
        "ai_avatar_frame",
        u64::from(avatar_frame_to_u8(s.ai_avatar_frame)),
    );
    w.key("ai_avatar_bg");
    w.begin_obj();
    match &s.ai_avatar_bg {
        AiAvatarBackground::None => w.field_str("kind", "none"),
        AiAvatarBackground::SolidColor(rgba) => {
            w.field_str("kind", "color");
            write_rgba_field(w, "rgba", *rgba);
        }
        AiAvatarBackground::PresetImage(id) => {
            w.field_str("kind", "preset");
            w.field_str("value", id);
        }
        AiAvatarBackground::CustomImage(path) => {
            w.field_str("kind", "custom");
            w.field_str("value", path);
        }
    }
    w.end_obj();
    w.field_bool("ai_avatar_applied", s.ai_avatar_applied);
    w.end_obj();
}

fn write_caption_clip(w: &mut JsonWriter, c: &CaptionClip) {
    w.begin_obj();
    w.field_u64("id", c.id);
    w.field_u64("kind", u64::from(text_overlay_kind_to_u8(c.kind)));
    if let Some(ts) = &c.text_style {
        w.key("text_style");
        write_caption_style(w, ts);
    }
    w.field_u64("lane_index", c.lane_index as u64);
    w.field_f64("start_secs", c.start_secs);
    w.field_f64("end_secs", c.end_secs);
    w.field_str("text", &c.text);
    w.field_opt_str("bilingual_text", c.bilingual_text.as_deref());
    w.key("filler_words");
    w.begin_arr();
    for fw in &c.filler_words {
        w.arr_sep();
        w.str_val(fw);
    }
    w.end_arr();
    w.key("filler_word_indices");
    w.begin_arr();
    for &idx in &c.filler_word_indices {
        w.arr_sep();
        w.u64_val(idx as u64);
    }
    w.end_arr();
    w.field_str("spoken_language", &c.spoken_language);
    w.field_bool("hidden", c.hidden);
    if let Some(p) = c.pos_offset_norm {
        w.key("pos_offset_norm");
        w.begin_arr();
        w.arr_sep();
        w.f64_val(f64::from(p[0]));
        w.arr_sep();
        w.f64_val(f64::from(p[1]));
        w.end_arr();
    }
    w.field_opt_f64("scale", c.scale.map(f64::from));
    w.field_opt_f64("fixed_width_norm", c.fixed_width_norm.map(f64::from));
    w.field_opt_f64("rotation_deg", c.rotation_deg.map(f64::from));
    w.end_obj();
}

/// Deserializes a JSON value back into a full [`EditorWorkspaceState`].
pub fn deserialize_workspace_json(
    v: &JsonVal,
    fallback_projects_root: &str,
) -> Result<EditorWorkspaceState, String> {
    let details_v = obj_get(v, "details");
    let name = details_v
        .and_then(|d| obj_str(d, "name"))
        .unwrap_or("Untitled");
    let root = details_v
        .and_then(|d| obj_str(d, "projects_root"))
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback_projects_root);
    let mut state = EditorWorkspaceState::new_project(name, root);

    if let Some(id) = obj_str(v, "draft_id").filter(|s| !s.is_empty()) {
        state.draft_id = id.to_owned();
    }
    if let Some(ts) = obj_u64(v, "draft_created_at_us") {
        state.draft_created_at_us = ts;
    }
    state.draft_folder_name = obj_str(v, "draft_folder_name")
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    state.auto_saved_time = obj_str(v, "auto_saved_time")
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    if let Some(cr) = obj_u64(v, "credits_balance") {
        state.credits_balance = cr.min(u64::from(u32::MAX)) as u32;
    }

    if let Some(d) = details_v {
        if let Some(s) = obj_str(d, "imported_media") {
            state.details.imported_media = s.to_owned();
        }
        if let Some(b) = obj_bool(d, "arrange_layers") {
            state.details.arrange_layers = b;
        }
        if let Some(b) = obj_bool(d, "proxy_enabled") {
            state.details.proxy_enabled = b;
        }
        if let Some(s) = obj_str(d, "aspect_ratio") {
            state.details.aspect_ratio = s.to_owned();
        }
        if let Some(s) = obj_str(d, "resolution") {
            state.details.resolution = s.to_owned();
        }
        if let Some(w) = obj_u64(d, "custom_width") {
            state.details.custom_width = (w as u32).clamp(
                ProjectDetails::CUSTOM_RATIO_MIN,
                ProjectDetails::CUSTOM_RATIO_MAX,
            );
        }
        if let Some(h) = obj_u64(d, "custom_height") {
            state.details.custom_height = (h as u32).clamp(
                ProjectDetails::CUSTOM_RATIO_MIN,
                ProjectDetails::CUSTOM_RATIO_MAX,
            );
        }
        if let Some(s) = obj_str(d, "frame_rate") {
            state.details.frame_rate = s.to_owned();
        }
        if let Some(s) = obj_str(d, "color_space") {
            state.details.color_space = s.to_owned();
        }
    }

    if let Some(l) = obj_get(v, "layout") {
        if let Some(m) = obj_u64(l, "mode") {
            state.layout_mode = layout_mode_from_u8(m as u8);
        }
        if let Some(r) = obj_f32(l, "left_column_ratio") {
            state.left_column_ratio = r.clamp(0.25, 0.85);
        }
        if let Some(r) = obj_f32(l, "media_details_ratio") {
            state.media_details_ratio = r.clamp(0.20, 0.85);
        }
        if let Some(r) = obj_f32(l, "top_timeline_ratio") {
            state.top_timeline_ratio = r.clamp(0.25, 0.80);
        }
    }

    if let Some(tl) = obj_get(v, "timeline_state") {
        let mut tts = TimelineToolState::default();
        if let Some(st) = obj_u64(tl, "select_tool") {
            tts.select_tool = select_tool_from_u8(st as u8);
        }
        if let Some(b) = obj_bool(tl, "main_track_magnet") {
            tts.main_track_magnet = b;
        }
        if let Some(b) = obj_bool(tl, "auto_snapping") {
            tts.auto_snapping = b;
        }
        if let Some(b) = obj_bool(tl, "linkage") {
            tts.linkage = b;
        }
        if let Some(ls) = obj_get(tl, "linkage_settings") {
            tts.linkage_settings = MainTrackLinkageSettings {
                text: obj_bool(ls, "text").unwrap_or(true),
                effects: obj_bool(ls, "effects").unwrap_or(true),
                stickers: obj_bool(ls, "stickers").unwrap_or(true),
                filters: obj_bool(ls, "filters").unwrap_or(true),
                adjust: obj_bool(ls, "adjust").unwrap_or(true),
                overlay: obj_bool(ls, "overlay").unwrap_or(false),
                audio: obj_bool(ls, "audio").unwrap_or(false),
                sound_effects: obj_bool(ls, "sound_effects").unwrap_or(true),
                text_to_speech: obj_bool(ls, "text_to_speech").unwrap_or(true),
            };
        }
        if let Some(b) = obj_bool(tl, "preview_axis") {
            tts.preview_axis = b;
        }
        if let Some(z) = obj_f32(tl, "zoom_level") {
            tts.zoom_level = z.clamp(TimelineToolState::MIN_LONG_ZOOM_LEVEL, 1.0);
        }
        if let Some(pf) = obj_f32(tl, "playhead_fraction") {
            tts.playhead_fraction = pf.clamp(0.0, 1.0);
        }
        state.timeline = tts;
        state.timeline_playhead_secs = obj_f64(tl, "timeline_playhead_secs")
            .unwrap_or(0.0)
            .max(0.0);
        state.timeline_range_in = obj_f64(tl, "timeline_range_in");
        state.timeline_range_out = obj_f64(tl, "timeline_range_out");
        if let Some(mt) = obj_get(tl, "main_track") {
            state.main_track = MainTrackHeaderState {
                locked: obj_bool(mt, "locked").unwrap_or(false),
                hidden: obj_bool(mt, "hidden").unwrap_or(false),
                muted: obj_bool(mt, "muted").unwrap_or(false),
                height_mode: track_height_from_u8(obj_u64(mt, "height_mode").unwrap_or(1) as u8),
                waveform_size: waveform_size_from_u8(
                    obj_u64(mt, "waveform_size").unwrap_or(0) as u8,
                ),
            };
        }
        if let Some(arr) = obj_arr(tl, "overlay_tracks") {
            state.overlay_tracks = arr
                .iter()
                .map(|ot| OverlayTrackHeaderState {
                    locked: obj_bool(ot, "locked").unwrap_or(false),
                    hidden: obj_bool(ot, "hidden").unwrap_or(false),
                    muted: obj_bool(ot, "muted").unwrap_or(false),
                    height_mode: track_height_from_u8(
                        obj_u64(ot, "height_mode").unwrap_or(1) as u8,
                    ),
                    waveform_size: waveform_size_from_u8(
                        obj_u64(ot, "waveform_size").unwrap_or(0) as u8,
                    ),
                })
                .collect();
        }
        if let Some(arr) = obj_arr(tl, "audio_tracks") {
            state.audio_tracks = arr
                .iter()
                .map(|at| AudioTrackHeaderState {
                    locked: obj_bool(at, "locked").unwrap_or(false),
                    muted: obj_bool(at, "muted").unwrap_or(false),
                    height_mode: track_height_from_u8(
                        obj_u64(at, "height_mode").unwrap_or(1) as u8,
                    ),
                })
                .collect();
        }
        state.caption_track_hidden = obj_bool(tl, "caption_track_hidden").unwrap_or(false);
        state.caption_track_locked = obj_bool(tl, "caption_track_locked").unwrap_or(false);
    }

    if let Some(arr) = obj_arr(v, "imported_media") {
        for item in arr {
            let id = obj_u64(item, "id").unwrap_or(0);
            let path = obj_str(item, "path").unwrap_or("").to_owned();
            if id == 0 || path.is_empty() {
                continue;
            }
            state.imported_media.push(ImportedMediaAsset {
                id,
                file_name: obj_str(item, "file_name").unwrap_or("media").to_owned(),
                path,
                kind: media_kind_from_u8(obj_u64(item, "kind").unwrap_or(0) as u8),
                duration_secs: obj_f64(item, "duration_secs").unwrap_or(5.0).max(0.05),
                width: obj_u64(item, "width").unwrap_or(1920) as u32,
                height: obj_u64(item, "height").unwrap_or(1080) as u32,
                fps: obj_f32(item, "fps").unwrap_or(30.0).max(1.0),
                created_at_unix_ms: obj_i64(item, "created_at_unix_ms").unwrap_or(0),
            });
        }
    }
    if let Some(arr) = obj_arr(v, "internal_media_ids") {
        for item in arr {
            if let Some(id) = item.as_u64() {
                if id > 0 {
                    state.internal_media_ids.insert(id);
                }
            }
        }
    }

    if let Some(arr) = obj_arr(v, "timeline_clips") {
        for item in arr {
            if let Some(clip) = parse_timeline_clip(item) {
                state.timeline_clips.push(clip);
            }
        }
    }

    if let Some(cs) = obj_get(v, "caption_style") {
        state.caption_style = parse_caption_style(cs);
    }
    if let Some(arr) = obj_arr(v, "caption_clips") {
        for item in arr {
            if let Some(cap) = parse_caption_clip(item) {
                state.caption_clips.push(cap);
            }
        }
    }

    if let Some(arr) = obj_arr(v, "timeline_markers") {
        for item in arr {
            let id = obj_u64(item, "id").unwrap_or(0);
            if id == 0 {
                continue;
            }
            state.timeline_markers.push(TimelineMarker {
                id,
                time_secs: obj_f64(item, "time_secs").unwrap_or(0.0).max(0.0),
                clip_id: obj_u64(item, "clip_id"),
                color_idx: (obj_u64(item, "color_idx").unwrap_or(0) % 5) as u8,
                title: obj_str(item, "title").unwrap_or("Marker").to_owned(),
                edited_title: obj_bool(item, "edited_title").unwrap_or(false),
            });
        }
        state.timeline_markers.sort_by(|a, b| {
            a.clip_id
                .cmp(&b.clip_id)
                .then_with(|| a.time_secs.total_cmp(&b.time_secs))
        });
    }

    if let Some(arr) = obj_arr(v, "text_presets") {
        for item in arr {
            if let (Some(name), Some(st)) = (obj_str(item, "name"), obj_get(item, "style")) {
                state.text_presets.push(SavedTextPreset {
                    name: name.to_owned(),
                    style: parse_caption_style(st),
                });
            }
        }
    }

    if let Some(fav) = obj_get(v, "favorites") {
        state.favorite_library_ids = read_str_set(fav, "library");
        state.favorite_text_effect_ids = read_str_set(fav, "text_effects");
        state.favorite_text_template_ids = read_str_set(fav, "text_templates");
        state.favorite_audio_music_ids = read_str_set(fav, "audio_music");
        state.favorite_audio_sfx_ids = read_str_set(fav, "audio_sfx");
        state.favorite_sticker_ids = read_str_set(fav, "stickers");
        state.favorite_effect_ids = read_str_set(fav, "effects");
        state.favorite_transition_ids = read_str_set(fav, "transitions");
        state.favorite_filter_ids = read_str_set(fav, "filters");
        state.saved_template_ids = read_str_set(fav, "templates");
    }

    // Restore monotonic counters safely (guaranteeing strictly greater than any existing ID).
    if let Some(ct) = obj_get(v, "counters") {
        if let Some(x) = obj_u64(ct, "next_media_id") {
            state.next_media_id = x;
        }
        if let Some(x) = obj_u64(ct, "next_timeline_clip_id") {
            state.next_timeline_clip_id = x;
        }
        if let Some(x) = obj_u64(ct, "next_caption_clip_id") {
            state.next_caption_clip_id = x;
        }
        if let Some(x) = obj_u64(ct, "next_marker_id") {
            state.next_marker_id = x;
        }
        if let Some(x) = obj_u64(ct, "next_marker_number") {
            state.next_marker_number = x;
        }
        if let Some(x) = obj_u64(ct, "next_marker_color_idx") {
            state.next_marker_color_idx = (x % 5) as u8;
        }
        if let Some(x) = obj_u64(ct, "next_clip_group_id") {
            state.next_clip_group_id = x;
        }
        if let Some(x) = obj_u64(ct, "next_compound_idx") {
            state.next_compound_idx = x;
        }
        if let Some(x) = obj_u64(ct, "next_multicam_idx") {
            state.next_multicam_idx = x;
        }
    }
    let max_media = state.imported_media.iter().map(|m| m.id).max().unwrap_or(0);
    state.next_media_id = state.next_media_id.max(max_media + 1);
    let max_clip = state.timeline_clips.iter().map(|c| c.id).max().unwrap_or(0);
    state.next_timeline_clip_id = state.next_timeline_clip_id.max(max_clip + 1);
    let max_cap = state.caption_clips.iter().map(|c| c.id).max().unwrap_or(0);
    state.next_caption_clip_id = state.next_caption_clip_id.max(max_cap + 1);
    let max_mk = state.timeline_markers.iter().map(|m| m.id).max().unwrap_or(0);
    state.next_marker_id = state.next_marker_id.max(max_mk + 1);

    // Restore custom project cover (backward compatible with legacy drafts without custom cover).
    state.project_cover = obj_get(v, "project_cover").map(parse_project_cover);
    if let Some(arr) = obj_arr(v, "global_edits") {
        for (i, item) in arr.iter().take(state.global_edits.len()).enumerate() {
            if let JsonVal::Bool(b) = item {
                state.global_edits[i] = *b;
            }
        }
    }
    state.color_match_reference_path = obj_str(v, "color_match_reference_path")
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    if let Some(arr) = obj_arr(v, "global_volume_loudness_auto_ids") {
        state.global_volume_loudness_auto_ids = arr
            .iter()
            .filter_map(|item| match item {
                JsonVal::Num(n) if *n >= 0.0 => Some(*n as u64),
                _ => None,
            })
            .collect();
    }
    if let Some(arr) = obj_arr(v, "global_volume_denoise_auto_ids") {
        state.global_volume_denoise_auto_ids = arr
            .iter()
            .filter_map(|item| match item {
                JsonVal::Num(n) if *n >= 0.0 => Some(*n as u64),
                _ => None,
            })
            .collect();
    }
    if let Some(arr) = obj_arr(v, "global_voice_auto_ids") {
        state.global_voice_auto_ids = arr
            .iter()
            .filter_map(|item| match item {
                JsonVal::Num(n) if *n >= 0.0 => Some(*n as u64),
                _ => None,
            })
            .collect();
    }
    if let Some(arr) = obj_arr(v, "global_quality_enhance_auto_ids") {
        state.global_quality_enhance_auto_ids = arr
            .iter()
            .filter_map(|item| match item {
                JsonVal::Num(n) if *n >= 0.0 => Some(*n as u64),
                _ => None,
            })
            .collect();
    }
    if let Some(arr) = obj_arr(v, "global_quality_optical_flow_auto_ids") {
        state.global_quality_optical_flow_auto_ids = arr
            .iter()
            .filter_map(|item| match item {
                JsonVal::Num(n) if *n >= 0.0 => Some(*n as u64),
                _ => None,
            })
            .collect();
    }

    // Restore multi-timeline tab registry (backward compatible with legacy single-timeline drafts).
    if let Some(mt) = obj_get(v, "multi_timelines") {
        let active_id = obj_u64(mt, "active_timeline_id").unwrap_or(1);
        let next_id = obj_u64(mt, "next_timeline_id").unwrap_or(2);
        let mut entries = Vec::new();
        if let Some(arr) = obj_arr(mt, "entries") {
            for item in arr {
                let id = obj_u64(item, "id").unwrap_or(0);
                let name = obj_str(item, "name").unwrap_or("Timeline 01").to_owned();
                let is_main = obj_bool(item, "is_main").unwrap_or(false);
                let snapshot = obj_get(item, "snapshot").map(parse_timeline_tab_snapshot);
                entries.push(TimelineTabEntry {
                    id,
                    name,
                    is_main,
                    snapshot,
                });
            }
        }
        if !entries.is_empty() {
            state.timelines.entries = entries;
            state.timelines.active_timeline_id = active_id;
            state.timelines.next_timeline_id = next_id;
        }
    }
    state.timelines.normalize_invariants();
    state.sync_player_title_with_active_timeline();

    Ok(state)
}

fn parse_timeline_tab_snapshot(v: &JsonVal) -> TimelineTabSnapshot {
    let mut snap = TimelineTabSnapshot::default();
    snap.timeline_playhead_secs = obj_f64(v, "playhead_secs").unwrap_or(0.0).max(0.0);
    snap.zoom_level = obj_f32(v, "zoom_level").unwrap_or(1.0).clamp(0.02, 50.0);
    snap.timeline_range_in = obj_f64(v, "range_in");
    snap.timeline_range_out = obj_f64(v, "range_out");
    snap.caption_track_hidden = obj_bool(v, "caption_track_hidden").unwrap_or(false);
    snap.caption_track_locked = obj_bool(v, "caption_track_locked").unwrap_or(false);
    snap.next_timeline_clip_id = obj_u64(v, "next_timeline_clip_id").unwrap_or(1).max(1);
    snap.next_caption_clip_id = obj_u64(v, "next_caption_clip_id").unwrap_or(1).max(1);
    snap.next_marker_id = obj_u64(v, "next_marker_id").unwrap_or(1).max(1);
    snap.next_marker_number = obj_u64(v, "next_marker_number").unwrap_or(1).max(1);
    snap.next_marker_color_idx = (obj_u64(v, "next_marker_color_idx").unwrap_or(0) % 5) as u8;
    snap.next_clip_group_id = obj_u64(v, "next_clip_group_id").unwrap_or(1).max(1);
    snap.next_compound_idx = obj_u64(v, "next_compound_idx").unwrap_or(1).max(1);
    snap.next_multicam_idx = obj_u64(v, "next_multicam_idx").unwrap_or(1).max(1);

    if let Some(mt) = obj_get(v, "main_track") {
        snap.main_track.locked = obj_bool(mt, "locked").unwrap_or(false);
        snap.main_track.hidden = obj_bool(mt, "hidden").unwrap_or(false);
        snap.main_track.muted = obj_bool(mt, "muted").unwrap_or(false);
        snap.main_track_height_mode =
            track_height_from_u8(obj_u64(mt, "height_mode").unwrap_or(2) as u8);
        snap.main_track_waveform_size =
            waveform_size_from_u8(obj_u64(mt, "waveform_size").unwrap_or(1) as u8);
        snap.main_track.height_mode = snap.main_track_height_mode;
        snap.main_track.waveform_size = snap.main_track_waveform_size;
    }
    if let Some(arr) = obj_arr(v, "overlay_tracks") {
        for item in arr {
            snap.overlay_tracks.push(OverlayTrackHeaderState {
                locked: obj_bool(item, "locked").unwrap_or(false),
                hidden: obj_bool(item, "hidden").unwrap_or(false),
                muted: obj_bool(item, "muted").unwrap_or(false),
                height_mode: track_height_from_u8(obj_u64(item, "height_mode").unwrap_or(2) as u8),
                waveform_size: waveform_size_from_u8(
                    obj_u64(item, "waveform_size").unwrap_or(1) as u8,
                ),
            });
        }
    }
    if let Some(arr) = obj_arr(v, "audio_tracks") {
        for item in arr {
            snap.audio_tracks.push(AudioTrackHeaderState {
                locked: obj_bool(item, "locked").unwrap_or(false),
                muted: obj_bool(item, "muted").unwrap_or(false),
                height_mode: track_height_from_u8(obj_u64(item, "height_mode").unwrap_or(2) as u8),
            });
        }
    }
    if let Some(arr) = obj_arr(v, "timeline_clips") {
        for item in arr {
            if let Some(clip) = parse_timeline_clip(item) {
                snap.timeline_clips.push(clip);
            }
        }
    }
    if let Some(cs) = obj_get(v, "caption_style") {
        snap.caption_style = parse_caption_style(cs);
    }
    if let Some(arr) = obj_arr(v, "caption_clips") {
        for item in arr {
            if let Some(cap) = parse_caption_clip(item) {
                snap.caption_clips.push(cap);
            }
        }
    }
    if let Some(arr) = obj_arr(v, "timeline_markers") {
        for item in arr {
            let id = obj_u64(item, "id").unwrap_or(0);
            if id == 0 {
                continue;
            }
            snap.timeline_markers.push(TimelineMarker {
                id,
                time_secs: obj_f64(item, "time_secs").unwrap_or(0.0).max(0.0),
                clip_id: obj_u64(item, "clip_id"),
                color_idx: (obj_u64(item, "color_idx").unwrap_or(0) % 5) as u8,
                title: obj_str(item, "title").unwrap_or("Marker").to_owned(),
                edited_title: obj_bool(item, "edited_title").unwrap_or(false),
            });
        }
    }
    snap.project_cover = obj_get(v, "project_cover").map(parse_project_cover);
    if let Some(arr) = obj_arr(v, "global_edits") {
        for (i, item) in arr.iter().take(snap.global_edits.len()).enumerate() {
            if let JsonVal::Bool(b) = item {
                snap.global_edits[i] = *b;
            }
        }
    }
    snap.color_match_reference_path = obj_str(v, "color_match_reference_path")
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    if let Some(arr) = obj_arr(v, "global_volume_loudness_auto_ids") {
        snap.global_volume_loudness_auto_ids = arr
            .iter()
            .filter_map(|item| match item {
                JsonVal::Num(n) if *n >= 0.0 => Some(*n as u64),
                _ => None,
            })
            .collect();
    }
    if let Some(arr) = obj_arr(v, "global_volume_denoise_auto_ids") {
        snap.global_volume_denoise_auto_ids = arr
            .iter()
            .filter_map(|item| match item {
                JsonVal::Num(n) if *n >= 0.0 => Some(*n as u64),
                _ => None,
            })
            .collect();
    }
    if let Some(arr) = obj_arr(v, "global_voice_auto_ids") {
        snap.global_voice_auto_ids = arr
            .iter()
            .filter_map(|item| match item {
                JsonVal::Num(n) if *n >= 0.0 => Some(*n as u64),
                _ => None,
            })
            .collect();
    }
    if let Some(arr) = obj_arr(v, "global_quality_enhance_auto_ids") {
        snap.global_quality_enhance_auto_ids = arr
            .iter()
            .filter_map(|item| match item {
                JsonVal::Num(n) if *n >= 0.0 => Some(*n as u64),
                _ => None,
            })
            .collect();
    }
    if let Some(arr) = obj_arr(v, "global_quality_optical_flow_auto_ids") {
        snap.global_quality_optical_flow_auto_ids = arr
            .iter()
            .filter_map(|item| match item {
                JsonVal::Num(n) if *n >= 0.0 => Some(*n as u64),
                _ => None,
            })
            .collect();
    }
    let max_clip = snap.timeline_clips.iter().map(|c| c.id).max().unwrap_or(0);
    snap.next_timeline_clip_id = snap.next_timeline_clip_id.max(max_clip + 1);
    let max_cap = snap.caption_clips.iter().map(|c| c.id).max().unwrap_or(0);
    snap.next_caption_clip_id = snap.next_caption_clip_id.max(max_cap + 1);
    let max_mk = snap.timeline_markers.iter().map(|m| m.id).max().unwrap_or(0);
    snap.next_marker_id = snap.next_marker_id.max(max_mk + 1);
    snap
}

fn parse_project_cover(v: &JsonVal) -> crate::cover::ProjectCoverConfig {
    let source = match obj_str(v, "source_kind").unwrap_or("video_frame") {
        "local_image" => crate::cover::CoverSourceKind::LocalImage {
            path: obj_str(v, "source_path").unwrap_or("").to_owned(),
        },
        _ => crate::cover::CoverSourceKind::VideoFrame {
            time_secs: obj_f64(v, "source_time_secs").unwrap_or(0.0).max(0.0),
        },
    };
    let crop = crate::cover::CoverCropRect {
        left: obj_f32(v, "crop_left").unwrap_or(0.0),
        top: obj_f32(v, "crop_top").unwrap_or(0.0),
        right: obj_f32(v, "crop_right").unwrap_or(1.0),
        bottom: obj_f32(v, "crop_bottom").unwrap_or(1.0),
    }
    .clamped();
    crate::cover::ProjectCoverConfig {
        source,
        crop,
        rendered_cover_path: obj_str(v, "rendered_cover_path")
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
        updated_at_ms: obj_u64(v, "updated_at_ms").unwrap_or(0),
    }
}

fn read_str_set(v: &JsonVal, key: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    if let Some(arr) = obj_arr(v, key) {
        for item in arr {
            if let JsonVal::Str(s) = item {
                out.insert(s.clone());
            }
        }
    }
    out
}

fn parse_scalar_kfs(v: &JsonVal, key: &str) -> Vec<ScalarKeyframe> {
    let mut out = Vec::new();
    if let Some(arr) = obj_arr(v, key) {
        for pair in arr {
            if let JsonVal::Arr(elems) = pair {
                if elems.len() >= 2 {
                    if let (Some(t), Some(val)) = (elems[0].as_f64(), elems[1].as_f64()) {
                        out.push(ScalarKeyframe {
                            offset_secs: t.max(0.0),
                            value: val as f32,
                        });
                    }
                }
            }
        }
    }
    out
}

fn parse_rgba(v: &JsonVal, key: &str, default: [u8; 4]) -> [u8; 4] {
    let Some(arr) = obj_arr(v, key) else {
        return default;
    };
    if arr.len() < 4 {
        return default;
    }
    [
        arr[0].as_u64().unwrap_or(u64::from(default[0])) as u8,
        arr[1].as_u64().unwrap_or(u64::from(default[1])) as u8,
        arr[2].as_u64().unwrap_or(u64::from(default[2])) as u8,
        arr[3].as_u64().unwrap_or(u64::from(default[3])) as u8,
    ]
}

fn parse_rgb(v: &JsonVal, key: &str, default: [u8; 3]) -> [u8; 3] {
    let Some(arr) = obj_arr(v, key) else {
        return default;
    };
    if arr.len() < 3 {
        return default;
    }
    [
        arr[0].as_u64().unwrap_or(u64::from(default[0])) as u8,
        arr[1].as_u64().unwrap_or(u64::from(default[1])) as u8,
        arr[2].as_u64().unwrap_or(u64::from(default[2])) as u8,
    ]
}

fn parse_timeline_clip(v: &JsonVal) -> Option<TimelineClip> {
    let id = obj_u64(v, "id")?;
    let media_id = obj_u64(v, "media_id")?;
    let mut transform = VideoTransform::default();
    if let Some(tr) = obj_get(v, "transform") {
        transform.scale_x = obj_f32(tr, "scale_x").unwrap_or(100.0);
        transform.scale_y = obj_f32(tr, "scale_y").unwrap_or(100.0);
        transform.uniform_scale = obj_bool(tr, "uniform_scale").unwrap_or(true);
        transform.pos_x = obj_f32(tr, "pos_x").unwrap_or(0.0);
        transform.pos_y = obj_f32(tr, "pos_y").unwrap_or(0.0);
        transform.rotate_deg = obj_f32(tr, "rotate_deg").unwrap_or(0.0);
    }
    let mut transform_keyframes = TransformKeyframes::default();
    if let Some(kfs) = obj_get(v, "transform_keyframes") {
        transform_keyframes.scale_x = parse_scalar_kfs(kfs, "scale_x");
        transform_keyframes.scale_y = parse_scalar_kfs(kfs, "scale_y");
        transform_keyframes.pos_x = parse_scalar_kfs(kfs, "pos_x");
        transform_keyframes.pos_y = parse_scalar_kfs(kfs, "pos_y");
        transform_keyframes.rotate_deg = parse_scalar_kfs(kfs, "rotate_deg");
        transform_keyframes.opacity = parse_scalar_kfs(kfs, "opacity");
    }
    let mut blend = VideoBlendSettings::default();
    if let Some(bl) = obj_get(v, "blend") {
        blend.enabled = obj_bool(bl, "enabled").unwrap_or(true);
        blend.mode = blend_mode_from_u8(obj_u64(bl, "mode").unwrap_or(0) as u8);
        blend.opacity = obj_f32(bl, "opacity").unwrap_or(100.0);
    }

    let mut qt = ClipQuickTools::default();
    if let Some(q) = obj_get(v, "quick_tools") {
        qt.mirror_h = obj_bool(q, "mirror_h").unwrap_or(false);
        qt.reversed = obj_bool(q, "reversed").unwrap_or(false);
        if let Some(arr) = obj_arr(q, "reversed_source_range") {
            if arr.len() >= 2 {
                if let (Some(a), Some(b)) = (arr[0].as_f64(), arr[1].as_f64()) {
                    qt.reversed_source_range = Some((a, b));
                }
            }
        }
        qt.frozen_frame_secs = obj_f64(q, "frozen_frame_secs");
        qt.auto_removal = obj_bool(q, "auto_removal").unwrap_or(false);
        qt.auto_removal_feather = obj_u64(q, "auto_removal_feather").unwrap_or(0) as u8;
        qt.auto_removal_expand = obj_i64(q, "auto_removal_expand").unwrap_or(0) as i8;
        qt.auto_adjust = obj_bool(q, "auto_adjust").unwrap_or(false);
        qt.auto_adjust_intensity = obj_u64(q, "auto_adjust_intensity")
            .unwrap_or(u64::from(crate::clip::AUTO_ADJUST_DEFAULT_INTENSITY)) as u8;
        qt.color_match = obj_bool(q, "color_match").unwrap_or(false);
        qt.color_match_intensity = obj_u64(q, "color_match_intensity")
            .unwrap_or(u64::from(crate::color_match::GLOBAL_COLOR_MATCH_DEFAULT_INTENSITY))
            as u8;
        qt.stabilize = obj_bool(q, "stabilize").unwrap_or(false);
        qt.stabilize_level =
            stabilize_level_from_u8(obj_u64(q, "stabilize_level").unwrap_or(0) as u8);
        qt.enhance_quality = obj_bool(q, "enhance_quality").unwrap_or(false);
        qt.enhance_quality_level =
            enhance_quality_from_u8(obj_u64(q, "enhance_quality_level").unwrap_or(1) as u8);
        qt.reduce_image_noise = obj_bool(q, "reduce_image_noise").unwrap_or(false);
        qt.reduce_image_noise_level =
            reduce_noise_from_u8(obj_u64(q, "reduce_image_noise_level").unwrap_or(0) as u8);
        qt.optical_flow = obj_bool(q, "optical_flow").unwrap_or(false);
        qt.optical_flow_fps =
            optical_flow_from_u8(obj_u64(q, "optical_flow_fps").unwrap_or(1) as u8);
        qt.audio_extracted = obj_bool(q, "audio_extracted").unwrap_or(false);
        qt.extracted_audio_clip_id = obj_u64(q, "extracted_audio_clip_id");
        qt.is_extracted_audio = obj_bool(q, "is_extracted_audio").unwrap_or(false);
        qt.vocal_isolation = obj_bool(q, "vocal_isolation").unwrap_or(false);
        qt.vocal_isolation_keep = obj_bool(q, "vocal_isolation_keep").unwrap_or(true);
        qt.reduce_noise = obj_bool(q, "reduce_noise").unwrap_or(false);
        qt.enhance_voice = obj_bool(q, "enhance_voice").unwrap_or(false);
        qt.normalize_loudness = obj_bool(q, "normalize_loudness").unwrap_or(false);
        qt.ai_beat_mode = obj_u64(q, "ai_beat_mode").map(|x| x as u8);
    }

    let mut meta = ClipExtendedMeta::default();
    if let Some(m) = obj_get(v, "meta") {
        meta.group_id = obj_u64(m, "group_id");
        meta.custom_label = obj_str(m, "custom_label")
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        if let Some(cr) = obj_get(m, "crop") {
            meta.crop = ClipCropRect {
                left: obj_f32(cr, "left").unwrap_or(0.0),
                top: obj_f32(cr, "top").unwrap_or(0.0),
                right: obj_f32(cr, "right").unwrap_or(1.0),
                bottom: obj_f32(cr, "bottom").unwrap_or(1.0),
                rotate_deg: obj_f32(cr, "rotate_deg").unwrap_or(0.0),
                ratio_idx: obj_u64(cr, "ratio_idx").unwrap_or(0) as usize,
            }
            .clamped();
        }
        meta.speed_curve_enabled = obj_bool(m, "speed_curve_enabled").unwrap_or(false);
        if let Some(arr) = obj_arr(m, "speed_curve_points") {
            for pair in arr {
                if let JsonVal::Arr(el) = pair {
                    if el.len() >= 2 {
                        if let (Some(t), Some(sp)) = (el[0].as_f64(), el[1].as_f64()) {
                            meta.speed_curve_points.push(SpeedCurvePoint {
                                t: t as f32,
                                speed: sp as f32,
                            });
                        }
                    }
                }
            }
        }
        meta.speed_rate = obj_f32(m, "speed_rate").unwrap_or(1.0).clamp(0.1, 100.0);
        meta.restore_lut = obj_str(m, "restore_lut")
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        if let Some(arr) = obj_arr(m, "active_effects") {
            for e in arr {
                if let JsonVal::Str(s) = e {
                    meta.active_effects.push(s.clone());
                }
            }
        }
        if let Some(tr) = obj_get(m, "in_transition") {
            if let Some(pid) = obj_str(tr, "preset_id") {
                meta.in_transition = Some(ClipTransitionSpec {
                    preset_id: pid.to_owned(),
                    title: obj_str(tr, "title").unwrap_or(pid).to_owned(),
                    duration_secs: obj_f64(tr, "duration_secs").unwrap_or(0.5),
                });
            }
        }
        if let Some(fl) = obj_get(m, "active_filter") {
            if let Some(pid) = obj_str(fl, "preset_id") {
                meta.active_filter = Some(ClipFilterSpec {
                    preset_id: pid.to_owned(),
                    title: obj_str(fl, "title").unwrap_or(pid).to_owned(),
                    intensity_pct: obj_f32(fl, "intensity_pct").unwrap_or(80.0),
                });
            }
        }
        if let Some(tp) = obj_get(m, "active_template") {
            if let Some(tid) = obj_str(tp, "template_id") {
                meta.active_template = Some(ClipTemplateSpec {
                    template_id: tid.to_owned(),
                    title: obj_str(tp, "title").unwrap_or(tid).to_owned(),
                    slot_index: obj_u64(tp, "slot_index").unwrap_or(0) as u16,
                    total_slots: obj_u64(tp, "total_slots").unwrap_or(1) as u16,
                    overlay_text: obj_str(tp, "overlay_text").unwrap_or("").to_owned(),
                });
            }
        }
        if let Some(sm) = obj_get(m, "sticker_meta") {
            if let Some(eid) = obj_str(sm, "effect_id") {
                let mut spec = ClipStickerSpec::new(
                    eid.to_owned(),
                    obj_str(sm, "title").unwrap_or(eid).to_owned(),
                    obj_str(sm, "anim_source_path")
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned),
                    obj_str(sm, "thumb_source_path")
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned),
                );
                spec.in_anim_id = obj_str(sm, "in_anim_id")
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                spec.in_anim_duration_secs = obj_f32(sm, "in_anim_duration_secs")
                    .map_or(0.5, |v| v.clamp(0.1, 5.0));
                spec.out_anim_id = obj_str(sm, "out_anim_id")
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                spec.out_anim_duration_secs = obj_f32(sm, "out_anim_duration_secs")
                    .map_or(0.5, |v| v.clamp(0.1, 5.0));
                spec.loop_anim_id = obj_str(sm, "loop_anim_id")
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                spec.loop_anim_speed_secs = obj_f32(sm, "loop_anim_speed_secs")
                    .map_or(1.0, |v| v.clamp(0.1, 5.0));
                spec.tracking_scale = obj_bool(sm, "tracking_scale").unwrap_or(true);
                spec.tracking_distance = obj_bool(sm, "tracking_distance").unwrap_or(true);
                if let Some(sh) = obj_get(sm, "shape") {
                    let kind = crate::clip::ClipShapeSpec::shape_kind_from_code(
                        obj_u64(sh, "kind").unwrap_or(0) as u8,
                    );
                    let mut shape = crate::clip::ClipShapeSpec::default_for(kind);
                    let parse_rgb = |key: &str, fallback: [u8; 3]| -> [u8; 3] {
                        obj_arr(sh, key)
                            .filter(|a| a.len() >= 3)
                            .map_or(fallback, |a| {
                                [
                                    a[0].as_u64().unwrap_or(u64::from(fallback[0])).min(255) as u8,
                                    a[1].as_u64().unwrap_or(u64::from(fallback[1])).min(255) as u8,
                                    a[2].as_u64().unwrap_or(u64::from(fallback[2])).min(255) as u8,
                                ]
                            })
                    };
                    shape.width_px = obj_f32(sh, "width_px")
                        .unwrap_or(shape.width_px)
                        .clamp(if shape.is_line_shape() { 0.0 } else { 1.0 }, 9999.0);
                    shape.height_px = obj_f32(sh, "height_px")
                        .unwrap_or(shape.height_px)
                        .clamp(if shape.is_line_shape() { 0.0 } else { 1.0 }, 9999.0);
                    shape.line_dx = obj_f32(sh, "line_dx")
                        .unwrap_or(shape.width_px)
                        .clamp(-9999.0, 9999.0);
                    shape.line_dy = obj_f32(sh, "line_dy")
                        .unwrap_or(shape.height_px)
                        .clamp(-9999.0, 9999.0);
                    shape.lock_aspect = obj_bool(sh, "lock_aspect").unwrap_or(shape.lock_aspect);
                    shape.opacity_pct = obj_f32(sh, "opacity_pct").unwrap_or(100.0).clamp(0.0, 100.0);
                    shape.fill_enabled = obj_bool(sh, "fill_enabled").unwrap_or(shape.fill_enabled);
                    shape.fill_mode = crate::clip::ShapeFillMode::from_code(
                        obj_u64(sh, "fill_mode").unwrap_or(0) as u8,
                    );
                    shape.fill_color_rgb = parse_rgb("fill_color_rgb", shape.fill_color_rgb);
                    shape.fill_gradient_end_rgb =
                        parse_rgb("fill_gradient_end_rgb", shape.fill_gradient_end_rgb);
                    shape.fill_gradient_angle_deg = obj_f32(sh, "fill_gradient_angle_deg")
                        .unwrap_or(0.0)
                        .clamp(-180.0, 180.0);
                    shape.fill_opacity_pct =
                        obj_f32(sh, "fill_opacity_pct").unwrap_or(100.0).clamp(0.0, 100.0);
                    shape.stroke_enabled =
                        obj_bool(sh, "stroke_enabled").unwrap_or(shape.stroke_enabled);
                    shape.stroke_style = crate::clip::ShapeStrokeStyle::from_code(
                        obj_u64(sh, "stroke_style").unwrap_or(0) as u8,
                    );
                    shape.stroke_start_cap = crate::clip::ShapeEndpointCap::from_code(
                        obj_u64(sh, "stroke_start_cap").unwrap_or(0) as u8,
                    );
                    shape.stroke_end_cap = crate::clip::ShapeEndpointCap::from_code(
                        obj_u64(sh, "stroke_end_cap").unwrap_or(u64::from(shape.stroke_end_cap.code()))
                            as u8,
                    );
                    shape.stroke_color_rgb = parse_rgb("stroke_color_rgb", shape.stroke_color_rgb);
                    shape.stroke_weight =
                        obj_f32(sh, "stroke_weight").unwrap_or(shape.stroke_weight).clamp(1.0, 100.0);
                    shape.stroke_opacity_pct =
                        obj_f32(sh, "stroke_opacity_pct").unwrap_or(100.0).clamp(0.0, 100.0);
                    shape.radius_enabled =
                        obj_bool(sh, "radius_enabled").unwrap_or(shape.radius_enabled);
                    shape.corner_radius =
                        obj_f32(sh, "corner_radius").unwrap_or(0.0).clamp(0.0, 100.0);
                    shape.per_corner_enabled =
                        obj_bool(sh, "per_corner_enabled").unwrap_or(false);
                    if let Some(arr) = obj_arr(sh, "corner_radii")
                        && arr.len() >= 4
                    {
                        for i in 0..4 {
                            shape.corner_radii[i] =
                                arr[i].as_f64().unwrap_or(0.0).clamp(0.0, 100.0) as f32;
                        }
                    }
                    shape.shadow_enabled = obj_bool(sh, "shadow_enabled").unwrap_or(false);
                    shape.shadow_color_rgb = parse_rgb("shadow_color_rgb", shape.shadow_color_rgb);
                    shape.shadow_distance =
                        obj_f32(sh, "shadow_distance").unwrap_or(30.0).clamp(0.0, 100.0);
                    shape.shadow_angle_deg =
                        obj_f32(sh, "shadow_angle_deg").unwrap_or(45.0).clamp(-180.0, 180.0);
                    shape.shadow_opacity_pct =
                        obj_f32(sh, "shadow_opacity_pct").unwrap_or(30.0).clamp(0.0, 100.0);
                    if let Some(pts) = obj_arr(sh, "custom_points") {
                        let parsed: Vec<[f32; 2]> = pts
                            .iter()
                            .filter_map(|p| {
                                let JsonVal::Arr(pair) = p else {
                                    return None;
                                };
                                if pair.len() < 2 {
                                    return None;
                                }
                                Some([
                                    pair[0].as_f64()?.clamp(0.0, 1.0) as f32,
                                    pair[1].as_f64()?.clamp(0.0, 1.0) as f32,
                                ])
                            })
                            .collect();
                        if parsed.len() >= 3 {
                            shape.custom_points = parsed;
                            shape.custom_drawing_active = false;
                        }
                    }
                    shape.custom_closed = obj_bool(sh, "custom_closed").unwrap_or(false);
                    if let Some(nodes) = obj_arr(sh, "custom_nodes") {
                        let parsed: Vec<crate::clip::CustomBezierNode> = nodes
                            .iter()
                            .filter_map(|entry| {
                                let JsonVal::Arr(arr) = entry else {
                                    return None;
                                };
                                if arr.len() < 6 {
                                    return None;
                                }
                                Some(crate::clip::CustomBezierNode {
                                    anchor: [arr[0].as_f64()? as f32, arr[1].as_f64()? as f32],
                                    handle_in: [arr[2].as_f64()? as f32, arr[3].as_f64()? as f32],
                                    handle_out: [arr[4].as_f64()? as f32, arr[5].as_f64()? as f32],
                                })
                            })
                            .collect();
                        if parsed.len() >= 2 {
                            shape.custom_nodes = parsed;
                            shape.custom_drawing_active = false;
                        }
                    }
                    spec.shape = Some(shape);
                }
                meta.sticker_meta = Some(spec);
            }
        }
        if let Some(ab) = obj_get(m, "audio_basic") {
            let mut a = AudioBasicSettings::default();
            a.basic_enabled = obj_bool(ab, "basic_enabled").unwrap_or(true);
            a.fade_in_secs = obj_f32(ab, "fade_in_secs").unwrap_or(0.0);
            a.fade_out_secs = obj_f32(ab, "fade_out_secs").unwrap_or(0.0);
            a.volume_keyframes = parse_scalar_kfs(ab, "volume_keyframes");
            a.target_loudness_lufs = obj_f32(ab, "target_loudness_lufs").unwrap_or(-23.0);
            a.measured_loudness_lufs = obj_f32(ab, "measured_loudness_lufs");
            a.normalize_gain_db = obj_f32(ab, "normalize_gain_db").unwrap_or(0.0);
            a.enhance_voice_intensity = obj_u64(ab, "enhance_voice_intensity").unwrap_or(75) as u8;
            a.audio_translator_enabled = obj_bool(ab, "audio_translator_enabled").unwrap_or(false);
            a.audio_translator_source_idx =
                obj_u64(ab, "audio_translator_source_idx").unwrap_or(0) as usize;
            a.audio_translator_target_idx =
                obj_u64(ab, "audio_translator_target_idx").map(|x| x as usize);
            a.audio_translator_lip_sync =
                obj_bool(ab, "audio_translator_lip_sync").unwrap_or(true);
            a.audio_translator_applied_source_idx =
                obj_u64(ab, "audio_translator_applied_source_idx").map(|x| x as usize);
            a.audio_translator_applied_target_idx =
                obj_u64(ab, "audio_translator_applied_target_idx").map(|x| x as usize);
            a.fill_channel_enabled = obj_bool(ab, "fill_channel_enabled").unwrap_or(false);
            a.fill_channel_mode = AudioFillChannelMode::from_index(
                obj_u64(ab, "fill_channel_mode").unwrap_or(0) as usize,
            );
            a.change_audio_pitch = obj_bool(ab, "change_audio_pitch").unwrap_or(false);
            a.voice_filter_id = obj_str(ab, "voice_filter_id")
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            a.voice_filter_param0 = obj_f32(ab, "voice_filter_param0").unwrap_or(100.0);
            a.voice_filter_param1 = obj_f32(ab, "voice_filter_param1").unwrap_or(100.0);
            a.voice_character_id = obj_str(ab, "voice_character_id")
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            a.voice_character_param0 = obj_f32(ab, "voice_character_param0").unwrap_or(100.0);
            a.voice_character_param1 = obj_f32(ab, "voice_character_param1").unwrap_or(100.0);
            a.speech_to_song_id = obj_str(ab, "speech_to_song_id")
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            meta.audio_basic = a;
        }
        if let Some(f) = obj_get(m, "basic_fx") {
            let mut fx = VideoBasicEffects::default();
            fx.ai_remove_enabled = obj_bool(f, "ai_remove_enabled").unwrap_or(false);
            fx.ai_remove_tool = obj_u64(f, "ai_remove_tool").unwrap_or(0) as u8;
            fx.ai_remove_size = obj_f32(f, "ai_remove_size").unwrap_or(20.0);
            fx.ai_remove_prompt = obj_str(f, "ai_remove_prompt").unwrap_or("").to_owned();
            fx.ai_remove_applied = obj_bool(f, "ai_remove_applied").unwrap_or(false);
            if let Some(arr) = obj_arr(f, "ai_remove_strokes") {
                for st in arr {
                    if let JsonVal::Arr(el) = st {
                        if el.len() >= 3 {
                            if let (Some(x), Some(y), Some(r)) =
                                (el[0].as_f64(), el[1].as_f64(), el[2].as_f64())
                            {
                                fx.ai_remove_strokes.push(AiRemoveBrushStroke {
                                    x_norm: x as f32,
                                    y_norm: y as f32,
                                    radius_norm: r as f32,
                                });
                            }
                        }
                    }
                }
            }
            fx.ai_expand_enabled = obj_bool(f, "ai_expand_enabled").unwrap_or(false);
            fx.ai_expand_aspect_idx = obj_u64(f, "ai_expand_aspect_idx").unwrap_or(0) as usize;
            fx.ai_expand_applied = obj_bool(f, "ai_expand_applied").unwrap_or(false);
            fx.ai_remix_enabled = obj_bool(f, "ai_remix_enabled").unwrap_or(false);
            fx.ai_remix_prompt = obj_str(f, "ai_remix_prompt").unwrap_or("").to_owned();
            fx.ai_remix_local_style = obj_str(f, "ai_remix_local_style")
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            fx.eye_contact_enabled = obj_bool(f, "eye_contact_enabled").unwrap_or(false);
            fx.lip_sync_enabled = obj_bool(f, "lip_sync_enabled").unwrap_or(false);
            fx.lip_sync_tab = obj_u64(f, "lip_sync_tab").unwrap_or(0) as u8;
            fx.lip_sync_text = obj_str(f, "lip_sync_text").unwrap_or("").to_owned();
            fx.lip_sync_voice_idx = obj_u64(f, "lip_sync_voice_idx").unwrap_or(0) as usize;
            fx.lip_sync_keep_bg_sound = obj_bool(f, "lip_sync_keep_bg_sound").unwrap_or(false);
            fx.relight_enabled = obj_bool(f, "relight_enabled").unwrap_or(false);
            fx.relight_tab = obj_u64(f, "relight_tab").unwrap_or(0) as u8;
            fx.relight_preset_idx = obj_u64(f, "relight_preset_idx").unwrap_or(1) as usize;
            fx.relight_light_idx = obj_u64(f, "relight_light_idx").unwrap_or(0) as usize;
            if let Some(arr) = obj_arr(f, "relight_lights") {
                if !arr.is_empty() {
                    fx.relight_lights = arr
                        .iter()
                        .map(|lv| RelightLightSlot {
                            type_idx: obj_u64(lv, "type_idx").unwrap_or(1) as usize,
                            object_idx: obj_u64(lv, "object_idx").unwrap_or(2) as usize,
                            color_rgb: parse_rgb(lv, "color_rgb", [0xC6, 0xE0, 0xF2]),
                            intensity: obj_f32(lv, "intensity").unwrap_or(35.0),
                            radius: obj_f32(lv, "radius").unwrap_or(60.0),
                            distance: obj_f32(lv, "distance").unwrap_or(60.0),
                            pos_x: obj_f32(lv, "pos_x").unwrap_or(-605.0),
                            pos_y: obj_f32(lv, "pos_y").unwrap_or(-672.0),
                            highlights: obj_f32(lv, "highlights").unwrap_or(20.0),
                            brightness: obj_f32(lv, "brightness").unwrap_or(80.0),
                            kf_intensity: parse_scalar_kfs(lv, "kf_intensity"),
                            kf_radius: parse_scalar_kfs(lv, "kf_radius"),
                            kf_distance: parse_scalar_kfs(lv, "kf_distance"),
                            kf_pos_x: parse_scalar_kfs(lv, "kf_pos_x"),
                            kf_pos_y: parse_scalar_kfs(lv, "kf_pos_y"),
                            kf_highlights: parse_scalar_kfs(lv, "kf_highlights"),
                        })
                        .collect();
                }
            }
            fx.auto_reframe_enabled = obj_bool(f, "auto_reframe_enabled").unwrap_or(false);
            fx.auto_reframe_ratio_idx = obj_u64(f, "auto_reframe_ratio_idx").unwrap_or(0) as usize;
            fx.auto_reframe_stab_idx = obj_u64(f, "auto_reframe_stab_idx").unwrap_or(0) as usize;
            fx.auto_reframe_speed_idx = obj_u64(f, "auto_reframe_speed_idx").unwrap_or(0) as usize;
            fx.auto_reframe_applied = obj_bool(f, "auto_reframe_applied").unwrap_or(false);
            fx.remove_flickers_enabled = obj_bool(f, "remove_flickers_enabled").unwrap_or(false);
            fx.remove_flickers_mode_idx =
                obj_u64(f, "remove_flickers_mode_idx").unwrap_or(0) as usize;
            fx.remove_flickers_level_idx =
                obj_u64(f, "remove_flickers_level_idx").unwrap_or(1) as usize;
            fx.ai_movement_enabled = obj_bool(f, "ai_movement_enabled").unwrap_or(false);
            fx.ai_movement_preset_idx = obj_u64(f, "ai_movement_preset_idx").unwrap_or(0) as usize;
            fx.ai_movement_scale = obj_f32(f, "ai_movement_scale").unwrap_or(50.0);
            fx.ai_movement_rotation = obj_f32(f, "ai_movement_rotation").unwrap_or(50.0);
            fx.ai_movement_distance = obj_f32(f, "ai_movement_distance").unwrap_or(50.0);
            fx.camera_tracking_enabled = obj_bool(f, "camera_tracking_enabled").unwrap_or(false);
            fx.camera_tracking_target_idx =
                obj_u64(f, "camera_tracking_target_idx").unwrap_or(0) as usize;
            if let Some(arr) = obj_arr(f, "camera_tracking_roi") {
                if arr.len() >= 4 {
                    fx.camera_tracking_roi = [
                        arr[0].as_f64().unwrap_or(0.5) as f32,
                        arr[1].as_f64().unwrap_or(0.42) as f32,
                        arr[2].as_f64().unwrap_or(0.26) as f32,
                        arr[3].as_f64().unwrap_or(0.30) as f32,
                    ];
                }
            }
            fx.camera_tracking_applied = obj_bool(f, "camera_tracking_applied").unwrap_or(false);
            fx.motion_blur_enabled = obj_bool(f, "motion_blur_enabled").unwrap_or(false);
            fx.motion_blur_blur = obj_f32(f, "motion_blur_blur").unwrap_or(100.0);
            fx.motion_blur_blend = obj_f32(f, "motion_blur_blend").unwrap_or(0.0);
            fx.motion_blur_dir_idx = obj_u64(f, "motion_blur_dir_idx").unwrap_or(0) as usize;
            fx.motion_blur_speed_idx = obj_u64(f, "motion_blur_speed_idx").unwrap_or(0) as usize;
            fx.canvas_enabled = obj_bool(f, "canvas_enabled").unwrap_or(true);
            fx.canvas_mode_idx = obj_u64(f, "canvas_mode_idx").unwrap_or(0) as usize;
            fx.canvas_blur_idx = obj_u64(f, "canvas_blur_idx").unwrap_or(1) as usize;
            fx.canvas_color_rgb = parse_rgb(f, "canvas_color_rgb", [0x1A, 0x1A, 0x1E]);
            fx.canvas_pattern_idx = obj_u64(f, "canvas_pattern_idx").unwrap_or(0) as usize;
            fx.canvas_brand_image_path = obj_str(f, "canvas_brand_image_path")
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            fx.custom_removal_enabled = obj_bool(f, "custom_removal_enabled").unwrap_or(false);
            fx.custom_removal_applied = obj_bool(f, "custom_removal_applied").unwrap_or(false);
            fx.custom_removal_tool = obj_u64(f, "custom_removal_tool").unwrap_or(0) as u8;
            fx.custom_removal_size = obj_f32(f, "custom_removal_size").unwrap_or(20.0);
            fx.custom_removal_anchor_secs = obj_f64(f, "custom_removal_anchor_secs").unwrap_or(0.0);
            if let Some(arr) = obj_arr(f, "custom_removal_strokes") {
                for sv in arr {
                    let mut pts = Vec::new();
                    if let Some(parr) = obj_arr(sv, "points") {
                        for pv in parr {
                            if let JsonVal::Arr(el) = pv {
                                if el.len() >= 2 {
                                    if let (Some(x), Some(y)) = (el[0].as_f64(), el[1].as_f64()) {
                                        pts.push([x as f32, y as f32]);
                                    }
                                }
                            }
                        }
                    }
                    fx.custom_removal_strokes.push(CustomRemovalStroke {
                        tool: obj_u64(sv, "tool").unwrap_or(0) as u8,
                        radius_norm: obj_f32(sv, "radius_norm").unwrap_or(0.05),
                        points: pts,
                    });
                }
            }
            meta.basic_fx = fx;
        }
        if let Some(arr) = obj_arr(m, "compound_children") {
            meta.compound_children = arr.iter().filter_map(parse_timeline_clip).collect();
        }
        if let Some(arr) = obj_arr(m, "multicam_angles") {
            meta.multicam_angles = arr.iter().filter_map(parse_timeline_clip).collect();
        }
        meta.active_multicam_idx = obj_u64(m, "active_multicam_idx").unwrap_or(0) as usize;
    }

    Some(TimelineClip {
        id,
        media_id,
        track_index: obj_u64(v, "track_index").unwrap_or(0) as usize,
        start_secs: obj_f64(v, "start_secs").unwrap_or(0.0).max(0.0),
        trim_in_secs: obj_f64(v, "trim_in_secs").unwrap_or(0.0).max(0.0),
        trim_out_secs: obj_f64(v, "trim_out_secs").unwrap_or(1.0).max(0.05),
        transform,
        transform_keyframes,
        blend,
        volume_db: obj_f32(v, "volume_db").unwrap_or(0.0),
        disabled: obj_bool(v, "disabled").unwrap_or(false),
        quick_tools: qt,
        meta,
    })
}

fn parse_caption_style(v: &JsonVal) -> CaptionStyle {
    let mut s = CaptionStyle::default();
    if let Some(b) = obj_bool(v, "apply_to_all") {
        s.apply_to_all = b;
    }
    if let Some(f) = obj_str(v, "font_family") {
        s.font_family = f.to_owned();
    }
    if let Some(sz) = obj_f32(v, "font_size") {
        s.font_size = sz;
    }
    if let Some(b) = obj_bool(v, "bold") {
        s.bold = b;
    }
    if let Some(b) = obj_bool(v, "underline") {
        s.underline = b;
    }
    if let Some(b) = obj_bool(v, "italic") {
        s.italic = b;
    }
    if let Some(cm) = obj_u64(v, "case_mode") {
        s.case_mode = case_mode_from_u8(cm as u8);
    }
    s.color_rgba = parse_rgba(v, "color_rgba", s.color_rgba);
    if let Some(arr) = obj_arr(v, "color_keyframes") {
        for kv in arr {
            if let Some(t) = obj_f64(kv, "time_secs") {
                s.color_keyframes.push(TextColorKeyframe {
                    time_secs: t.max(0.0),
                    rgba: parse_rgba(kv, "rgba", [255, 255, 255, 255]),
                });
            }
        }
    }
    if let Some(x) = obj_f32(v, "char_spacing") {
        s.char_spacing = x;
    }
    if let Some(x) = obj_f32(v, "line_spacing") {
        s.line_spacing = x;
    }
    if let Some(a) = obj_u64(v, "alignment") {
        s.alignment = alignment_from_u8(a as u8);
    }
    s.preset_style_index = obj_u64(v, "preset_style_index").map(|x| x as usize);
    s.bubble_style_index = obj_u64(v, "bubble_style_index").map(|x| x as usize);
    s.bubble_asset_id = obj_str(v, "bubble_asset_id")
        .filter(|x| !x.is_empty())
        .map(str::to_owned);
    s.text_effect_index = obj_u64(v, "text_effect_index").map(|x| x as usize);
    s.text_effect_asset_id = obj_str(v, "text_effect_asset_id")
        .filter(|x| !x.is_empty())
        .map(str::to_owned);
    s.in_anim_id = obj_str(v, "in_anim_id")
        .filter(|x| !x.is_empty())
        .map(str::to_owned);
    if let Some(x) = obj_f32(v, "in_anim_duration_secs") {
        s.in_anim_duration_secs = x;
    }
    s.out_anim_id = obj_str(v, "out_anim_id")
        .filter(|x| !x.is_empty())
        .map(str::to_owned);
    if let Some(x) = obj_f32(v, "out_anim_duration_secs") {
        s.out_anim_duration_secs = x;
    }
    s.loop_anim_id = obj_str(v, "loop_anim_id")
        .filter(|x| !x.is_empty())
        .map(str::to_owned);
    if let Some(x) = obj_f32(v, "loop_anim_speed_secs") {
        s.loop_anim_speed_secs = x;
    }
    if let Some(arr) = obj_arr(v, "pos_offset_norm") {
        if arr.len() >= 2 {
            s.pos_offset_norm = [
                arr[0].as_f64().unwrap_or(0.0) as f32,
                arr[1].as_f64().unwrap_or(0.0) as f32,
            ];
        }
    }
    if let Some(x) = obj_f32(v, "scale") {
        s.scale = x;
    }
    if let Some(b) = obj_bool(v, "uniform_scale") {
        s.uniform_scale = b;
    }
    if let Some(x) = obj_f32(v, "scale_x") {
        s.scale_x = x;
    }
    if let Some(x) = obj_f32(v, "scale_y") {
        s.scale_y = x;
    }
    s.fixed_width_norm = obj_f32(v, "fixed_width_norm");
    if let Some(x) = obj_f32(v, "rotation_deg") {
        s.rotation_deg = x;
    }
    if let Some(b) = obj_bool(v, "blend_enabled") {
        s.blend_enabled = b;
    }
    if let Some(x) = obj_f32(v, "opacity") {
        s.opacity = x;
    }
    if let Some(b) = obj_bool(v, "stroke_enabled") {
        s.stroke_enabled = b;
    }
    s.stroke_color_rgba = parse_rgba(v, "stroke_color_rgba", s.stroke_color_rgba);
    if let Some(x) = obj_f32(v, "stroke_thickness") {
        s.stroke_thickness = x;
    }
    if let Some(b) = obj_bool(v, "background_enabled") {
        s.background_enabled = b;
    }
    if let Some(m) = obj_u64(v, "background_wrap_mode") {
        s.background_wrap_mode = bg_wrap_mode_from_u8(m as u8);
    }
    s.background_color_rgba = parse_rgba(v, "background_color_rgba", s.background_color_rgba);
    if let Some(x) = obj_f32(v, "background_opacity") {
        s.background_opacity = x;
    }
    if let Some(x) = obj_f32(v, "background_radius") {
        s.background_radius = x;
    }
    if let Some(x) = obj_f32(v, "background_padding_w") {
        s.background_padding_w = x;
    }
    if let Some(x) = obj_f32(v, "background_padding_h") {
        s.background_padding_h = x;
    }
    if let Some(x) = obj_f32(v, "background_offset_y") {
        s.background_offset_y = x;
    }
    if let Some(x) = obj_f32(v, "background_offset_x") {
        s.background_offset_x = x;
    }
    if let Some(b) = obj_bool(v, "glow_enabled") {
        s.glow_enabled = b;
    }
    if let Some(g) = obj_u64(v, "glow_style") {
        s.glow_style = glow_style_from_u8(g as u8);
    }
    s.glow_color_rgba = parse_rgba(v, "glow_color_rgba", s.glow_color_rgba);
    if let Some(x) = obj_f32(v, "glow_intensity") {
        s.glow_intensity = x;
    }
    if let Some(x) = obj_f32(v, "glow_range") {
        s.glow_range = x;
    }
    if let Some(x) = obj_f32(v, "glow_offset_y") {
        s.glow_offset_y = x;
    }
    if let Some(x) = obj_f32(v, "glow_offset_x") {
        s.glow_offset_x = x;
    }
    if let Some(b) = obj_bool(v, "shadow_enabled") {
        s.shadow_enabled = b;
    }
    s.shadow_color_rgba = parse_rgba(v, "shadow_color_rgba", s.shadow_color_rgba);
    if let Some(x) = obj_f32(v, "shadow_opacity") {
        s.shadow_opacity = x;
    }
    if let Some(x) = obj_f32(v, "shadow_blur") {
        s.shadow_blur = x;
    }
    if let Some(x) = obj_f32(v, "shadow_distance") {
        s.shadow_distance = x;
    }
    if let Some(x) = obj_f32(v, "shadow_angle_deg") {
        s.shadow_angle_deg = x;
    }
    if let Some(b) = obj_bool(v, "curve_enabled") {
        s.curve_enabled = b;
    }
    if let Some(x) = obj_f32(v, "curve_strength") {
        s.curve_strength = x;
    }
    if let Some(b) = obj_bool(v, "tracking_enabled") {
        s.tracking_enabled = b;
    }
    if let Some(tm) = obj_u64(v, "tracking_mode") {
        s.tracking_mode = tracking_mode_from_u8(tm as u8);
    }
    if let Some(td) = obj_u64(v, "tracking_direction") {
        s.tracking_direction = tracking_dir_from_u8(td as u8);
    }
    if let Some(b) = obj_bool(v, "tracking_scale_enabled") {
        s.tracking_scale_enabled = b;
    }
    if let Some(b) = obj_bool(v, "tracking_distance_enabled") {
        s.tracking_distance_enabled = b;
    }
    if let Some(arr) = obj_arr(v, "tracking_roi") {
        if arr.len() >= 4 {
            s.tracking_roi = [
                arr[0].as_f64().unwrap_or(0.5) as f32,
                arr[1].as_f64().unwrap_or(0.45) as f32,
                arr[2].as_f64().unwrap_or(0.24) as f32,
                arr[3].as_f64().unwrap_or(0.28) as f32,
            ];
        }
    }
    if let Some(b) = obj_bool(v, "tracking_applied") {
        s.tracking_applied = b;
    }
    if let Some(arr) = obj_arr(v, "tracking_keyframes") {
        for kv in arr {
            if let JsonVal::Arr(el) = kv {
                if el.len() >= 4 {
                    if let (Some(t), Some(x), Some(y), Some(sc)) =
                        (el[0].as_f64(), el[1].as_f64(), el[2].as_f64(), el[3].as_f64())
                    {
                        s.tracking_keyframes.push(TextMotionTrackKeyframe {
                            time_secs: t,
                            pos_offset_norm: [x as f32, y as f32],
                            scale_mul: sc as f32,
                        });
                    }
                }
            }
        }
    }
    s.tts_voice_id = obj_str(v, "tts_voice_id")
        .filter(|x| !x.is_empty())
        .map(str::to_owned);
    s.tts_custom_voice_id = obj_str(v, "tts_custom_voice_id")
        .filter(|x| !x.is_empty())
        .map(str::to_owned);
    s.tts_audio_clip_id = obj_u64(v, "tts_audio_clip_id");
    s.ai_avatar_id = obj_str(v, "ai_avatar_id")
        .filter(|x| !x.is_empty())
        .map(str::to_owned);
    s.ai_avatar_custom_id = obj_str(v, "ai_avatar_custom_id")
        .filter(|x| !x.is_empty())
        .map(str::to_owned);
    if let Some(fr) = obj_u64(v, "ai_avatar_frame") {
        s.ai_avatar_frame = avatar_frame_from_u8(fr as u8);
    }
    if let Some(bg) = obj_get(v, "ai_avatar_bg") {
        s.ai_avatar_bg = match obj_str(bg, "kind").unwrap_or("none") {
            "color" => AiAvatarBackground::SolidColor(parse_rgba(bg, "rgba", [0, 0, 0, 255])),
            "preset" => {
                AiAvatarBackground::PresetImage(obj_str(bg, "value").unwrap_or("").to_owned())
            }
            "custom" => {
                AiAvatarBackground::CustomImage(obj_str(bg, "value").unwrap_or("").to_owned())
            }
            _ => AiAvatarBackground::None,
        };
    }
    if let Some(b) = obj_bool(v, "ai_avatar_applied") {
        s.ai_avatar_applied = b;
    }
    s
}

fn parse_caption_clip(v: &JsonVal) -> Option<CaptionClip> {
    let id = obj_u64(v, "id")?;
    let mut filler_words = Vec::new();
    if let Some(arr) = obj_arr(v, "filler_words") {
        for x in arr {
            if let JsonVal::Str(s) = x {
                filler_words.push(s.clone());
            }
        }
    }
    let mut filler_word_indices = Vec::new();
    if let Some(arr) = obj_arr(v, "filler_word_indices") {
        for x in arr {
            if let Some(n) = x.as_u64() {
                filler_word_indices.push(n as usize);
            }
        }
    }
    let pos_offset_norm = obj_arr(v, "pos_offset_norm").and_then(|arr| {
        (arr.len() >= 2).then(|| {
            [
                arr[0].as_f64().unwrap_or(0.0) as f32,
                arr[1].as_f64().unwrap_or(0.0) as f32,
            ]
        })
    });
    Some(CaptionClip {
        id,
        kind: text_overlay_kind_from_u8(obj_u64(v, "kind").unwrap_or(0) as u8),
        text_style: obj_get(v, "text_style").map(parse_caption_style),
        lane_index: obj_u64(v, "lane_index").unwrap_or(0) as usize,
        start_secs: obj_f64(v, "start_secs").unwrap_or(0.0).max(0.0),
        end_secs: obj_f64(v, "end_secs").unwrap_or(3.0).max(0.1),
        text: obj_str(v, "text").unwrap_or("").to_owned(),
        bilingual_text: obj_str(v, "bilingual_text")
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
        filler_words,
        filler_word_indices,
        spoken_language: obj_str(v, "spoken_language").unwrap_or("").to_owned(),
        hidden: obj_bool(v, "hidden").unwrap_or(false),
        pos_offset_norm,
        scale: obj_f32(v, "scale"),
        fixed_width_norm: obj_f32(v, "fixed_width_norm"),
        rotation_deg: obj_f32(v, "rotation_deg"),
    })
}

// --- Enum Discriminant Helpers ---

const fn layout_mode_to_u8(m: EditorLayoutMode) -> u8 {
    match m {
        EditorLayoutMode::Default => 0,
        EditorLayoutMode::Media => 1,
        EditorLayoutMode::Generative => 2,
        EditorLayoutMode::Attributes => 3,
        EditorLayoutMode::Vertical => 4,
    }
}
const fn layout_mode_from_u8(v: u8) -> EditorLayoutMode {
    match v {
        0 => EditorLayoutMode::Default,
        1 => EditorLayoutMode::Media,
        2 => EditorLayoutMode::Generative,
        3 => EditorLayoutMode::Attributes,
        _ => EditorLayoutMode::Vertical,
    }
}
const fn select_tool_to_u8(t: TimelineSelectTool) -> u8 {
    match t {
        TimelineSelectTool::Select => 0,
        TimelineSelectTool::Split => 1,
        TimelineSelectTool::SelectLeftward => 2,
        TimelineSelectTool::SelectRightward => 3,
    }
}
const fn select_tool_from_u8(v: u8) -> TimelineSelectTool {
    match v {
        1 => TimelineSelectTool::Split,
        2 => TimelineSelectTool::SelectLeftward,
        3 => TimelineSelectTool::SelectRightward,
        _ => TimelineSelectTool::Select,
    }
}
const fn track_height_to_u8(m: TrackHeightMode) -> u8 {
    match m {
        TrackHeightMode::Short => 0,
        TrackHeightMode::Default => 1,
        TrackHeightMode::Tall => 2,
    }
}
const fn track_height_from_u8(v: u8) -> TrackHeightMode {
    match v {
        0 => TrackHeightMode::Short,
        2 => TrackHeightMode::Tall,
        _ => TrackHeightMode::Default,
    }
}
const fn waveform_size_to_u8(s: AudioWaveformSize) -> u8 {
    match s {
        AudioWaveformSize::Pct30 => 0,
        AudioWaveformSize::Pct60 => 1,
        AudioWaveformSize::Pct100 => 2,
    }
}
const fn waveform_size_from_u8(v: u8) -> AudioWaveformSize {
    match v {
        1 => AudioWaveformSize::Pct60,
        2 => AudioWaveformSize::Pct100,
        _ => AudioWaveformSize::Pct30,
    }
}
const fn media_kind_to_u8(k: MediaAssetKind) -> u8 {
    match k {
        MediaAssetKind::Video => 0,
        MediaAssetKind::Photo => 1,
        MediaAssetKind::Audio => 2,
    }
}
const fn media_kind_from_u8(v: u8) -> MediaAssetKind {
    match v {
        1 => MediaAssetKind::Photo,
        2 => MediaAssetKind::Audio,
        _ => MediaAssetKind::Video,
    }
}
const fn blend_mode_to_u8(m: VideoBlendMode) -> u8 {
    match m {
        VideoBlendMode::Default => 0,
        VideoBlendMode::Screen => 1,
        VideoBlendMode::Darken => 2,
        VideoBlendMode::Brighten => 3,
        VideoBlendMode::Overlay => 4,
        VideoBlendMode::HardLight => 5,
        VideoBlendMode::SoftLight => 6,
        VideoBlendMode::LinearBurn => 7,
        VideoBlendMode::ColorBurn => 8,
        VideoBlendMode::ColorDodge => 9,
        VideoBlendMode::Multiply => 10,
    }
}
const fn blend_mode_from_u8(v: u8) -> VideoBlendMode {
    match v {
        1 => VideoBlendMode::Screen,
        2 => VideoBlendMode::Darken,
        3 => VideoBlendMode::Brighten,
        4 => VideoBlendMode::Overlay,
        5 => VideoBlendMode::HardLight,
        6 => VideoBlendMode::SoftLight,
        7 => VideoBlendMode::LinearBurn,
        8 => VideoBlendMode::ColorBurn,
        9 => VideoBlendMode::ColorDodge,
        10 => VideoBlendMode::Multiply,
        _ => VideoBlendMode::Default,
    }
}
const fn stabilize_level_from_u8(v: u8) -> VideoStabilizeLevel {
    match v {
        1 => VideoStabilizeLevel::MinimumCut,
        2 => VideoStabilizeLevel::MostStable,
        _ => VideoStabilizeLevel::Recommended,
    }
}
const fn enhance_quality_from_u8(v: u8) -> VideoEnhanceQualityLevel {
    match v {
        0 => VideoEnhanceQualityLevel::Hd,
        2 => VideoEnhanceQualityLevel::AiHd,
        _ => VideoEnhanceQualityLevel::Uhd,
    }
}
const fn reduce_noise_from_u8(v: u8) -> VideoReduceNoiseLevel {
    match v {
        1 => VideoReduceNoiseLevel::Strong,
        _ => VideoReduceNoiseLevel::Weak,
    }
}
const fn optical_flow_from_u8(v: u8) -> VideoOpticalFlowFps {
    match v {
        0 => VideoOpticalFlowFps::Fps30,
        2 => VideoOpticalFlowFps::Fps60,
        _ => VideoOpticalFlowFps::Fps50,
    }
}
const fn text_overlay_kind_to_u8(k: TextOverlayKind) -> u8 {
    match k {
        TextOverlayKind::Caption => 0,
        TextOverlayKind::Text => 1,
    }
}
const fn text_overlay_kind_from_u8(v: u8) -> TextOverlayKind {
    match v {
        1 => TextOverlayKind::Text,
        _ => TextOverlayKind::Caption,
    }
}
const fn case_mode_to_u8(m: CaptionCaseMode) -> u8 {
    match m {
        CaptionCaseMode::Original => 0,
        CaptionCaseMode::Upper => 1,
        CaptionCaseMode::Lower => 2,
        CaptionCaseMode::Title => 3,
    }
}
const fn case_mode_from_u8(v: u8) -> CaptionCaseMode {
    match v {
        1 => CaptionCaseMode::Upper,
        2 => CaptionCaseMode::Lower,
        3 => CaptionCaseMode::Title,
        _ => CaptionCaseMode::Original,
    }
}
const fn alignment_to_u8(a: CaptionTextAlignment) -> u8 {
    match a {
        CaptionTextAlignment::Left => 0,
        CaptionTextAlignment::Center => 1,
        CaptionTextAlignment::Right => 2,
        CaptionTextAlignment::VerticalLeft => 3,
        CaptionTextAlignment::VerticalCenter => 4,
        CaptionTextAlignment::VerticalRight => 5,
    }
}
const fn alignment_from_u8(v: u8) -> CaptionTextAlignment {
    match v {
        0 => CaptionTextAlignment::Left,
        2 => CaptionTextAlignment::Right,
        3 => CaptionTextAlignment::VerticalLeft,
        4 => CaptionTextAlignment::VerticalCenter,
        5 => CaptionTextAlignment::VerticalRight,
        _ => CaptionTextAlignment::Center,
    }
}
const fn bg_wrap_mode_to_u8(m: CaptionBackgroundWrapMode) -> u8 {
    match m {
        CaptionBackgroundWrapMode::Square => 0,
        CaptionBackgroundWrapMode::Wrap => 1,
    }
}
const fn bg_wrap_mode_from_u8(v: u8) -> CaptionBackgroundWrapMode {
    match v {
        1 => CaptionBackgroundWrapMode::Wrap,
        _ => CaptionBackgroundWrapMode::Square,
    }
}
const fn glow_style_to_u8(g: CaptionGlowStyle) -> u8 {
    match g {
        CaptionGlowStyle::Rays => 0,
        CaptionGlowStyle::Halo => 1,
    }
}
const fn glow_style_from_u8(v: u8) -> CaptionGlowStyle {
    match v {
        1 => CaptionGlowStyle::Halo,
        _ => CaptionGlowStyle::Rays,
    }
}
const fn tracking_mode_to_u8(m: TextTrackingMode) -> u8 {
    match m {
        TextTrackingMode::None => 0,
        TextTrackingMode::MotionTracking => 1,
    }
}
const fn tracking_mode_from_u8(v: u8) -> TextTrackingMode {
    match v {
        1 => TextTrackingMode::MotionTracking,
        _ => TextTrackingMode::None,
    }
}
const fn tracking_dir_to_u8(d: TextTrackingDirection) -> u8 {
    match d {
        TextTrackingDirection::Both => 0,
        TextTrackingDirection::Forward => 1,
        TextTrackingDirection::Backward => 2,
    }
}
const fn tracking_dir_from_u8(v: u8) -> TextTrackingDirection {
    match v {
        1 => TextTrackingDirection::Forward,
        2 => TextTrackingDirection::Backward,
        _ => TextTrackingDirection::Both,
    }
}
const fn avatar_frame_to_u8(f: AiAvatarFrameMode) -> u8 {
    match f {
        AiAvatarFrameMode::FullBody => 0,
        AiAvatarFrameMode::HalfBody => 1,
        AiAvatarFrameMode::CloseUp => 2,
        AiAvatarFrameMode::CircleFrame => 3,
    }
}
const fn avatar_frame_from_u8(v: u8) -> AiAvatarFrameMode {
    match v {
        1 => AiAvatarFrameMode::HalfBody,
        2 => AiAvatarFrameMode::CloseUp,
        3 => AiAvatarFrameMode::CircleFrame,
        _ => AiAvatarFrameMode::FullBody,
    }
}

// =================================================================================================
// Zero-Dependency Pure-Rust RFC 8259 JSON Writer & Parser
// =================================================================================================

struct JsonWriter {
    buf: String,
    /// `true` when the innermost container needs a `,` before the next entry.
    need_comma: Vec<bool>,
}

impl JsonWriter {
    fn new() -> Self {
        Self {
            buf: String::with_capacity(4096),
            need_comma: Vec::new(),
        }
    }
    fn finish(self) -> String {
        self.buf
    }
    fn begin_obj(&mut self) {
        self.buf.push('{');
        self.need_comma.push(false);
    }
    fn end_obj(&mut self) {
        self.need_comma.pop();
        self.buf.push('}');
    }
    fn begin_arr(&mut self) {
        self.buf.push('[');
        self.need_comma.push(false);
    }
    fn end_arr(&mut self) {
        self.need_comma.pop();
        self.buf.push(']');
    }
    fn sep(&mut self) {
        if let Some(flag) = self.need_comma.last_mut() {
            if *flag {
                self.buf.push(',');
            } else {
                *flag = true;
            }
        }
    }
    fn arr_sep(&mut self) {
        self.sep();
    }
    fn key(&mut self, k: &str) {
        self.sep();
        self.str_val(k);
        self.buf.push(':');
    }
    fn str_val(&mut self, s: &str) {
        self.buf.push('"');
        for ch in s.chars() {
            match ch {
                '"' => self.buf.push_str("\\\""),
                '\\' => self.buf.push_str("\\\\"),
                '\n' => self.buf.push_str("\\n"),
                '\r' => self.buf.push_str("\\r"),
                '\t' => self.buf.push_str("\\t"),
                '\x08' => self.buf.push_str("\\b"),
                '\x0c' => self.buf.push_str("\\f"),
                c if (c as u32) < 0x20 => {
                    use std::fmt::Write as _;
                    let _ = write!(self.buf, "\\u{:04x}", c as u32);
                }
                c => self.buf.push(c),
            }
        }
        self.buf.push('"');
    }
    fn u64_val(&mut self, v: u64) {
        use std::fmt::Write as _;
        let _ = write!(self.buf, "{v}");
    }
    fn i64_val(&mut self, v: i64) {
        use std::fmt::Write as _;
        let _ = write!(self.buf, "{v}");
    }
    fn f64_val(&mut self, v: f64) {
        use std::fmt::Write as _;
        let clean = if v.is_finite() { v } else { 0.0 };
        let _ = write!(self.buf, "{clean}");
    }
    fn bool_val(&mut self, v: bool) {
        self.buf.push_str(if v { "true" } else { "false" });
    }
    fn field_str(&mut self, k: &str, v: &str) {
        self.key(k);
        self.str_val(v);
    }
    fn field_opt_str(&mut self, k: &str, v: Option<&str>) {
        if let Some(s) = v {
            self.field_str(k, s);
        }
    }
    fn field_bool(&mut self, k: &str, v: bool) {
        self.key(k);
        self.buf.push_str(if v { "true" } else { "false" });
    }
    fn field_u64(&mut self, k: &str, v: u64) {
        self.key(k);
        self.u64_val(v);
    }
    fn field_opt_u64(&mut self, k: &str, v: Option<u64>) {
        if let Some(x) = v {
            self.field_u64(k, x);
        }
    }
    fn field_i64(&mut self, k: &str, v: i64) {
        self.key(k);
        self.i64_val(v);
    }
    fn field_f64(&mut self, k: &str, v: f64) {
        self.key(k);
        self.f64_val(v);
    }
    fn field_opt_f64(&mut self, k: &str, v: Option<f64>) {
        if let Some(x) = v {
            self.field_f64(k, x);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum JsonVal {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<JsonVal>),
    Obj(Vec<(String, JsonVal)>),
}

impl JsonVal {
    fn as_f64(&self) -> Option<f64> {
        match *self {
            Self::Num(n) if n.is_finite() => Some(n),
            _ => None,
        }
    }
    fn as_u64(&self) -> Option<u64> {
        match *self {
            Self::Num(n) if n.is_finite() && n >= 0.0 => Some(n.round() as u64),
            _ => None,
        }
    }
    fn as_i64(&self) -> Option<i64> {
        match *self {
            Self::Num(n) if n.is_finite() => Some(n.round() as i64),
            _ => None,
        }
    }
}

fn obj_get<'a>(v: &'a JsonVal, key: &str) -> Option<&'a JsonVal> {
    if let JsonVal::Obj(entries) = v {
        entries.iter().find(|(k, _)| k == key).map(|(_, val)| val)
    } else {
        None
    }
}
fn obj_str<'a>(v: &'a JsonVal, key: &str) -> Option<&'a str> {
    match obj_get(v, key) {
        Some(JsonVal::Str(s)) => Some(s.as_str()),
        _ => None,
    }
}
fn obj_bool(v: &JsonVal, key: &str) -> Option<bool> {
    match obj_get(v, key) {
        Some(JsonVal::Bool(b)) => Some(*b),
        _ => None,
    }
}
fn obj_f64(v: &JsonVal, key: &str) -> Option<f64> {
    obj_get(v, key)?.as_f64()
}
fn obj_f32(v: &JsonVal, key: &str) -> Option<f32> {
    obj_f64(v, key).map(|x| x as f32)
}
fn obj_u64(v: &JsonVal, key: &str) -> Option<u64> {
    obj_get(v, key)?.as_u64()
}
fn obj_i64(v: &JsonVal, key: &str) -> Option<i64> {
    obj_get(v, key)?.as_i64()
}
fn obj_arr<'a>(v: &'a JsonVal, key: &str) -> Option<&'a [JsonVal]> {
    match obj_get(v, key) {
        Some(JsonVal::Arr(a)) => Some(a.as_slice()),
        _ => None,
    }
}

pub fn parse_json(input: &str) -> Result<JsonVal, String> {
    let mut p = JsonParser {
        bytes: input.as_bytes(),
        pos: 0,
    };
    p.skip_ws();
    let val = p.parse_value(0)?;
    p.skip_ws();
    if p.pos != p.bytes.len() {
        return Err(format!("trailing bytes at offset {}", p.pos));
    }
    Ok(val)
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }
    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }
    fn parse_value(&mut self, depth: usize) -> Result<JsonVal, String> {
        if depth > 64 {
            return Err("JSON nesting depth exceeded".to_owned());
        }
        self.skip_ws();
        match self.peek().ok_or_else(|| "unexpected EOF".to_owned())? {
            b'{' => self.parse_obj(depth + 1),
            b'[' => self.parse_arr(depth + 1),
            b'"' => self.parse_str().map(JsonVal::Str),
            b't' => self.expect_lit(b"true").map(|()| JsonVal::Bool(true)),
            b'f' => self.expect_lit(b"false").map(|()| JsonVal::Bool(false)),
            b'n' => self.expect_lit(b"null").map(|()| JsonVal::Null),
            b'-' | b'0'..=b'9' => self.parse_num().map(JsonVal::Num),
            other => Err(format!("unexpected byte '{}' at {}", other as char, self.pos)),
        }
    }
    fn expect_lit(&mut self, lit: &[u8]) -> Result<(), String> {
        if self.bytes[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            Ok(())
        } else {
            Err(format!("invalid literal at {}", self.pos))
        }
    }
    fn parse_obj(&mut self, depth: usize) -> Result<JsonVal, String> {
        self.pos += 1; // '{'
        self.skip_ws();
        let mut entries = Vec::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonVal::Obj(entries));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(format!("expected string key at {}", self.pos));
            }
            let key = self.parse_str()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(format!("expected ':' at {}", self.pos));
            }
            self.pos += 1;
            let val = self.parse_value(depth)?;
            entries.push((key, val));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonVal::Obj(entries));
                }
                _ => return Err(format!("expected ',' or '}}' at {}", self.pos)),
            }
        }
    }
    fn parse_arr(&mut self, depth: usize) -> Result<JsonVal, String> {
        self.pos += 1; // '['
        self.skip_ws();
        let mut elems = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonVal::Arr(elems));
        }
        loop {
            let val = self.parse_value(depth)?;
            elems.push(val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonVal::Arr(elems));
                }
                _ => return Err(format!("expected ',' or ']' at {}", self.pos)),
            }
        }
    }
    fn parse_str(&mut self) -> Result<String, String> {
        self.pos += 1; // '"'
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = *self
                    .bytes
                    .get(self.pos)
                    .ok_or_else(|| "unterminated escape".to_owned())?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\x08'),
                    b'f' => out.push('\x0c'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&code)
                            && self.bytes[self.pos..].starts_with(b"\\u")
                        {
                            self.pos += 2;
                            let low = self.parse_hex4()?;
                            let combined =
                                0x10000 + (((u32::from(code) - 0xD800) << 10) | (u32::from(low) - 0xDC00));
                            if let Some(ch) = char::from_u32(combined) {
                                out.push(ch);
                            }
                        } else if let Some(ch) = char::from_u32(u32::from(code)) {
                            out.push(ch);
                        }
                    }
                    _ => return Err(format!("invalid escape at {}", self.pos)),
                }
            } else {
                // Copy full UTF-8 sequence cleanly up to next '"' or '\'.
                let start = self.pos;
                while self.pos < self.bytes.len()
                    && self.bytes[self.pos] != b'"'
                    && self.bytes[self.pos] != b'\\'
                {
                    self.pos += 1;
                }
                let slice = std::str::from_utf8(&self.bytes[start..self.pos])
                    .map_err(|e| format!("invalid utf8: {e}"))?;
                out.push_str(slice);
            }
        }
        Err("unterminated string".to_owned())
    }
    fn parse_hex4(&mut self) -> Result<u16, String> {
        if self.pos + 4 > self.bytes.len() {
            return Err("short \\u escape".to_owned());
        }
        let s = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
            .map_err(|e| format!("hex utf8: {e}"))?;
        self.pos += 4;
        u16::from_str_radix(s, 16).map_err(|e| format!("invalid hex4: {e}"))
    }
    fn parse_num(&mut self) -> Result<f64, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-') {
                self.pos += 1;
            } else {
                break;
            }
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|e| format!("num utf8: {e}"))?;
        s.parse::<f64>()
            .map_err(|e| format!("invalid number '{s}': {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_projects_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "alurstudio_proj_store_test_{}_{}_{}",
            tag,
            std::process::id(),
            now_unix_us()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn empty_project_rule_and_unique_capcut_naming() {
        let root = temp_projects_root("empty_and_name");
        let root_str = root.to_string_lossy().replace('\\', "/");

        let mut ws = EditorWorkspaceState::new_project("1229", &root_str);
        assert!(
            !ws.has_persistable_content(),
            "fresh untouched project must NOT clutter Home Projects"
        );
        assert_eq!(allocate_unique_draft_name(&root_str, "1229"), "1229");

        // Adding a clip makes it persistable; saving allocates `1229`, next project gets `1229(1)`.
        let media_id = ws.add_imported_media(
            "C:/Videos/demo.mp4".to_owned(),
            "demo.mp4".to_owned(),
            MediaAssetKind::Video,
            54.0,
            1920,
            1080,
            30.0,
            "13:57:31".to_owned(),
        );
        ws.add_media_to_timeline(media_id, 0.0, 1.0, "13:57:31".to_owned());
        assert!(ws.has_persistable_content());

        let saved1 = save_project_atomic(&mut ws).expect("save project 1");
        assert_eq!(saved1.draft_name, "1229");
        assert_eq!(saved1.formatted_duration(), "00:54");
        assert_eq!(allocate_unique_draft_name(&root_str, "1229"), "1229(1)");

        let mut ws2 = EditorWorkspaceState::new_project("1229(1)", &root_str);
        ws2.add_default_text_clip(0.0, 3.0);
        save_project_atomic(&mut ws2).expect("save project 2");
        assert_eq!(allocate_unique_draft_name(&root_str, "1229"), "1229(2)");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn lossless_roundtrip_and_power_outage_bak_recovery() {
        let root = temp_projects_root("roundtrip_bak");
        let root_str = root.to_string_lossy().replace('\\', "/");

        // Create a real dummy media file so `materials_bytes` calculates exact file size.
        let dummy_media = root.join("sample_clip.mp4");
        fs::write(&dummy_media, vec![0u8; 2_048]).expect("write dummy media");
        let media_path = dummy_media.to_string_lossy().replace('\\', "/");

        let mut ws = EditorWorkspaceState::new_project("1229(1)", &root_str);
        ws.details.aspect_ratio = "9:16".to_owned();
        ws.details.frame_rate = "60.00fps".to_owned();
        let mid = ws.add_imported_media(
            media_path.clone(),
            "sample_clip.mp4".to_owned(),
            MediaAssetKind::Video,
            54.0,
            1080,
            1920,
            60.0,
            "13:57:31".to_owned(),
        );
        let cid = ws
            .add_media_to_timeline(mid, 0.0, 1.0, "13:57:31".to_owned())
            .expect("add clip");
        {
            let clip = ws.timeline_clips.iter_mut().find(|c| c.id == cid).unwrap();
            clip.quick_tools.reversed = true;
            clip.quick_tools.reversed_source_range = Some((0.0, 54.0));
            clip.quick_tools.mirror_h = true;
            clip.transform.rotate_deg = -90.0;
            clip.transform.scale_x = 125.0;
            clip.transform_keyframes
                .upsert(capcut_core::editor::TransformChannel::PosX, 2.5, 42.0);
            clip.meta.speed_rate = 1.5;
            clip.meta.audio_basic.fade_in_secs = 0.75;
            clip.meta.audio_basic.voice_filter_id = Some("vf_echo".to_owned());
        }
        let text_id = ws.add_default_text_clip(0.0, 3.0).expect("add text");
        if let Some(cap) = ws.caption_clips.iter_mut().find(|c| c.id == text_id) {
            cap.text = "Halo Dunia 🎬\nLine \"2\"".to_owned();
            if let Some(st) = cap.text_style.as_mut() {
                st.font_family = "DouyinSans".to_owned();
                st.color_rgba = [255, 220, 0, 255];
                st.stroke_enabled = true;
            }
        }
        ws.timeline_playhead_secs = 12.25;

        // First save creates `draft_content.json`; second save populates `draft_content.json.bak`.
        let fp1 = ws.persistence_fingerprint();
        let summary1 = save_project_atomic(&mut ws).expect("first save");
        assert!(summary1.materials_bytes >= 2_048);

        ws.timeline_playhead_secs = 18.5;
        let summary2 = save_project_atomic(&mut ws).expect("second save");
        let draft_dir = PathBuf::from(&summary2.folder_path);
        assert!(draft_dir.join(DRAFT_CONTENT_FILE).is_file());
        assert!(backup_path_for(&draft_dir.join(DRAFT_CONTENT_FILE)).is_file());

        // Simulate sudden power outage corrupting `draft_content.json` mid-write AND deleting root index!
        fs::write(draft_dir.join(DRAFT_CONTENT_FILE), "{truncated_by_power_loss")
            .expect("corrupt primary");
        let _ = fs::remove_file(root.join(ROOT_META_FILE));
        let _ = fs::remove_file(backup_path_for(&root.join(ROOT_META_FILE)));

        // Self-healing directory scan + automatic `.bak` fallback MUST recover the full project!
        let listed = list_saved_projects(&root_str);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].draft_id, ws.draft_id);

        let loaded = load_project_workspace(&root_str, &ws.draft_id).expect("recover from .bak");
        assert_eq!(loaded.persistence_fingerprint(), fp1);
        assert_eq!(loaded.details.name, "1229(1)");
        assert_eq!(loaded.details.aspect_ratio, "9:16");
        assert_eq!(loaded.imported_media.len(), 1);
        assert_eq!(loaded.timeline_clips.len(), 1);
        let rc = &loaded.timeline_clips[0];
        assert!(rc.quick_tools.reversed);
        assert!(rc.quick_tools.mirror_h);
        assert!((rc.transform.rotate_deg - (-90.0)).abs() < 1e-4);
        assert_eq!(rc.transform_keyframes.pos_x.len(), 1);
        assert_eq!(rc.meta.audio_basic.voice_filter_id.as_deref(), Some("vf_echo"));
        assert_eq!(loaded.caption_clips.len(), 1);
        assert_eq!(loaded.caption_clips[0].text, "Halo Dunia 🎬\nLine \"2\"");
        assert_eq!(
            loaded.caption_clips[0]
                .text_style
                .as_ref()
                .unwrap()
                .font_family,
            "DouyinSans"
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rename_duplicate_trash_restore_and_empty_trash() {
        let root = temp_projects_root("lifecycle_ops");
        let root_str = root.to_string_lossy().replace('\\', "/");

        let mut ws = EditorWorkspaceState::new_project("1229", &root_str);
        ws.add_default_text_clip(0.0, 3.0);
        let saved = save_project_atomic(&mut ws).expect("save");

        // Rename
        let renamed =
            rename_saved_project(&root_str, &saved.draft_id, "Vlog Bali").expect("rename");
        assert_eq!(renamed.draft_name, "Vlog Bali");

        // Duplicate
        let dup = duplicate_saved_project(&root_str, &saved.draft_id).expect("duplicate");
        assert_ne!(dup.draft_id, saved.draft_id);
        assert_eq!(dup.draft_name, "Vlog Bali(1)");
        assert_eq!(list_saved_projects(&root_str).len(), 2);

        // Move to Trash
        move_project_to_trash(&root_str, &dup.draft_id).expect("move to trash");
        assert_eq!(list_saved_projects(&root_str).len(), 1);
        let trashed = list_trashed_projects(&root_str);
        assert_eq!(trashed.len(), 1);
        assert_eq!(trashed[0].draft_id, dup.draft_id);
        assert_eq!(trashed[0].trash_days_remaining(now_unix_us()), 30);

        // Restore from Trash
        let restored = restore_project_from_trash(&root_str, &dup.draft_id).expect("restore");
        assert_eq!(restored.draft_id, dup.draft_id);
        assert_eq!(list_saved_projects(&root_str).len(), 2);
        assert!(list_trashed_projects(&root_str).is_empty());

        // Move back & Empty Trash
        move_project_to_trash(&root_str, &dup.draft_id).expect("trash again");
        empty_trash(&root_str).expect("empty trash");
        assert!(list_trashed_projects(&root_str).is_empty());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn format_size_and_duration_match_capcut_badges() {
        assert_eq!(format_project_size_bytes(0), "0B");
        assert_eq!(format_project_size_bytes(512), "512B");
        assert_eq!(format_project_size_bytes(10_240), "10.0K");
        assert_eq!(format_project_size_bytes(11_324_621), "10.8M");
        assert_eq!(format_project_duration(0.0), "00:00");
        assert_eq!(format_project_duration(54.0), "00:54");
        assert_eq!(format_project_duration(3725.0), "1:02:05");
    }

    #[test]
    fn sanitize_folder_name_badges_and_trash_retention_handle_extreme_edges() {
        // 1. Folder-name sanitization: empty, dot-only, forbidden/control chars, trailing dots, 80-char Unicode cap.
        assert_eq!(sanitize_folder_name(""), "Project");
        assert_eq!(sanitize_folder_name("   "), "Project");
        assert_eq!(sanitize_folder_name("."), "Project");
        assert_eq!(sanitize_folder_name(".."), "Project");
        assert_eq!(sanitize_folder_name("..."), "Project");
        assert_eq!(sanitize_folder_name("Vlog:Bali/2026..."), "Vlog_Bali_2026");
        assert_eq!(sanitize_folder_name("A<B>C\"D\\E|F?G*H\tI"), "A_B_C_D_E_F_G_H_I");
        let long_unicode = "🎬".repeat(100);
        assert_eq!(sanitize_folder_name(&long_unicode).chars().count(), 80);

        // 2. Empty base name allocates default `"0101"` without colliding on nonexistent root.
        let missing_root = temp_projects_root("empty_base_name");
        let root_str = missing_root.to_string_lossy().replace('\\', "/");
        assert_eq!(allocate_unique_draft_name(&root_str, "   "), "0101");
        let _ = fs::remove_dir_all(&missing_root);

        // 3. Extreme size & duration badge formatting (exact unit boundaries, non-finite, multi-hour).
        assert_eq!(format_project_size_bytes(1023), "1023B");
        assert_eq!(format_project_size_bytes(1024), "1.0K");
        assert_eq!(format_project_size_bytes(1024 * 1024), "1.0M");
        assert_eq!(format_project_size_bytes(1024 * 1024 * 1024), "1.0G");
        assert_eq!(format_project_size_bytes(2_684_354_560), "2.5G");
        assert_eq!(format_project_duration(-5.0), "00:00");
        assert_eq!(format_project_duration(f64::NAN), "00:00");
        assert_eq!(format_project_duration(f64::INFINITY), "00:00");
        assert_eq!(format_project_duration(f64::NEG_INFINITY), "00:00");
        assert_eq!(format_project_duration(59.6), "01:00");
        assert_eq!(format_project_duration(27_608.0), "7:40:08");

        // 4. `SavedProjectSummary` card subtitle, `trash_days_remaining`, and `generate_draft_id` format.
        let mut summary = SavedProjectSummary {
            draft_id: generate_draft_id(),
            draft_name: "MultiHour".to_owned(),
            folder_name: "MultiHour".to_owned(),
            folder_path: "/tmp/MultiHour".to_owned(),
            cover_path: None,
            created_at_us: 1_000,
            modified_at_us: 2_000,
            duration_secs: 27_608.0,
            materials_bytes: 1024 * 1024 * 1024,
            deleted_at_us: None,
        };
        let other_id = generate_draft_id();
        assert_eq!(summary.draft_id.len(), 36);
        assert_ne!(summary.draft_id, other_id);
        assert_eq!(summary.card_subtitle(), "1.0G | 7:40:08");
        assert_eq!(summary.trash_days_remaining(10_000), TRASH_RETENTION_DAYS);

        let deleted_at = 1_000_000_000_u64;
        summary.deleted_at_us = Some(deleted_at);
        assert_eq!(summary.trash_days_remaining(deleted_at - 500), TRASH_RETENTION_DAYS);
        assert_eq!(summary.trash_days_remaining(deleted_at + TRASH_RETENTION_US - 1), 1);
        assert_eq!(summary.trash_days_remaining(deleted_at + TRASH_RETENTION_US), 0);
        assert_eq!(summary.trash_days_remaining(deleted_at + TRASH_RETENTION_US + 99_999), 0);
    }

    #[test]
    fn invalid_corrupt_json_missing_paths_and_minimal_workspace_fallback_cleanly() {
        // 1. `parse_json` rejects malformed inputs cleanly without panicking.
        for bad in ["", "   ", "{", "{\"a\":", "\"unterminated", "\"\\q\"", "12.34.56", "[1,2"] {
            assert!(parse_json(bad).is_err(), "expected error for invalid JSON: {bad:?}");
        }

        // 2. Nonexistent root / missing draft ID fail gracefully.
        let missing = std::env::temp_dir().join("alurstudio_proj_store_definitely_missing_dir");
        let _ = fs::remove_dir_all(&missing);
        let missing_str = missing.to_string_lossy().replace('\\', "/");
        assert!(list_saved_projects(&missing_str).is_empty());
        assert!(list_trashed_projects(&missing_str).is_empty());
        assert!(load_project_workspace(&missing_str, "NO-SUCH-ID").is_err());

        // 3. Corrupt `root_meta_info.json` and corrupt draft with corrupt `.bak` fail cleanly.
        let root = temp_projects_root("corrupt_fallback");
        let root_str = root.to_string_lossy().replace('\\', "/");
        fs::write(root.join(ROOT_META_FILE), "{corrupt_root").expect("write corrupt root");
        let broken_dir = root.join("BrokenDraft");
        fs::create_dir_all(&broken_dir).expect("create broken draft dir");
        fs::write(broken_dir.join(DRAFT_CONTENT_FILE), "{corrupt_primary")
            .expect("write corrupt content");
        fs::write(backup_path_for(&broken_dir.join(DRAFT_CONTENT_FILE)), "{corrupt_bak")
            .expect("write corrupt bak");
        assert!(list_saved_projects(&root_str).is_empty());
        assert!(load_project_workspace(&root_str, "BrokenDraft").is_err());

        // 4. Minimal `{}` JSON deserializes with safe clamped defaults & fallback `projects_root`.
        let empty_obj = parse_json("{}").expect("parse empty object");
        let ws = deserialize_workspace_json(&empty_obj, &root_str).expect("fallback defaults");
        assert_eq!(ws.details.name, "Untitled");
        assert_eq!(ws.details.projects_root, root_str);
        assert!(ws.imported_media.is_empty());
        assert!(ws.timeline_clips.is_empty());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn multi_timeline_workspace_round_trips_losslessly_through_project_store() {
        let root = temp_projects_root("multi_timeline_rt");
        let root_str = root.to_string_lossy().replace('\\', "/");
        let mut ws = EditorWorkspaceState::new_project("MTLProj", &root_str);
        let (mid, _) = ws.upsert_imported_media(
            "C:/videos/demo.mp4".to_owned(),
            "demo.mp4".to_owned(),
            MediaAssetKind::Video,
            12.0,
            1920,
            1080,
            30.0,
            "14:00:00".to_owned(),
        );
        ws.add_media_to_timeline(mid, 0.0, 1.0, "14:00:01".to_owned())
            .expect("clip on Timeline 01");
        let tl2 = ws.add_new_timeline().expect("add Timeline 02");
        ws.rename_timeline(tl2, "B-Roll").expect("rename Timeline 02");
        ws.pin_timeline(tl2);

        let raw = serialize_workspace_json(&ws);
        let parsed = parse_json(&raw).expect("parse multi-timeline json");
        let mut loaded = deserialize_workspace_json(&parsed, &root_str).expect("deserialize");
        assert_eq!(loaded.timelines.entries.len(), 2);
        assert_eq!(loaded.active_timeline_name(), "B-Roll");
        assert_eq!(loaded.player_title, "Player-B-Roll");
        assert!(loaded.timeline_clips.is_empty());
        assert!(loaded.timelines.entries[1].is_main);
        assert!(!loaded.timelines.entries[0].is_main);

        assert!(loaded.switch_to_timeline(1));
        assert_eq!(loaded.active_timeline_name(), "Timeline 01");
        assert_eq!(loaded.timeline_clips.len(), 1);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn project_cover_round_trips_losslessly_through_project_store() {
        let root = temp_projects_root("project_cover_rt");
        let root_str = root.to_string_lossy().replace('\\', "/");
        let mut ws = EditorWorkspaceState::new_project("CoverProj", &root_str);
        let mut cover = crate::cover::ProjectCoverConfig::from_local_image(
            "C:/images/thumb.png".to_owned(),
            crate::cover::CoverCropRect {
                left: 0.1,
                top: 0.05,
                right: 0.9,
                bottom: 0.95,
            },
        );
        cover.rendered_cover_path = Some("C:/Projects/CoverProj/draft_custom_cover.png".to_owned());
        cover.updated_at_ms = 123_456;
        ws.set_project_cover(cover);
        assert!(ws.has_persistable_content());

        let fp1 = ws.persistence_fingerprint();
        let raw = serialize_workspace_json(&ws);
        let parsed = parse_json(&raw).expect("parse cover json");
        let loaded = deserialize_workspace_json(&parsed, &root_str).expect("deserialize cover");
        let lc = loaded.project_cover.as_ref().expect("cover restored");
        assert!(matches!(
            lc.source,
            crate::cover::CoverSourceKind::LocalImage { ref path } if path == "C:/images/thumb.png"
        ));
        assert!((lc.crop.left - 0.1).abs() < 1e-4);
        assert_eq!(
            lc.rendered_cover_path.as_deref(),
            Some("C:/Projects/CoverProj/draft_custom_cover.png")
        );
        assert_eq!(loaded.persistence_fingerprint(), fp1);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn global_make_colors_better_persists_with_modified_state_across_save_reload() {
        let root = temp_projects_root("global_colors_rt");
        let root_str = root.to_string_lossy().replace('\\', "/");
        let mut ws = EditorWorkspaceState::new_project("GlobalColorsProj", &root_str);
        let (mid, _) = ws.upsert_imported_media(
            "C:/Media/clip.mp4".to_owned(),
            "clip.mp4".to_owned(),
            MediaAssetKind::Video,
            4.0,
            1280,
            720,
            30.0,
            "12:00:00".to_owned(),
        );
        let _ = ws.add_media_to_timeline(mid, 0.0, 4.0, "12:00:00".to_owned());
        assert!(ws.apply_global_auto_adjust());
        assert!(ws.set_global_auto_adjust_intensity(68, true));
        // Add a second clip so `is_modified` (`global_edits[0] == true` + partial) persists cleanly.
        let _ = ws.add_media_to_timeline(mid, 4.0, 4.0, "12:00:01".to_owned());
        assert!(ws.global_auto_adjust_summary().is_modified);

        let fp1 = ws.persistence_fingerprint();
        let raw = serialize_workspace_json(&ws);
        let parsed = parse_json(&raw).expect("parse global colors json");
        let loaded = deserialize_workspace_json(&parsed, &root_str).expect("deserialize");
        assert!(loaded.global_edits[0]);
        let sum = loaded.global_auto_adjust_summary();
        assert!(sum.is_checked);
        assert!(sum.is_mix);
        assert!(sum.is_modified);
        assert_eq!(sum.intensity, 68);
        assert_eq!(loaded.persistence_fingerprint(), fp1);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn global_make_colors_consistent_persists_reference_and_modified_state_across_save_reload() {
        let root = temp_projects_root("global_color_match_rt");
        let root_str = root.to_string_lossy().replace('\\', "/");
        let mut ws = EditorWorkspaceState::new_project("GlobalColorMatchProj", &root_str);
        let (mid, _) = ws.upsert_imported_media(
            "C:/Media/clip.mp4".to_owned(),
            "clip.mp4".to_owned(),
            MediaAssetKind::Video,
            4.0,
            1280,
            720,
            30.0,
            "12:00:00".to_owned(),
        );
        let _ = ws.add_media_to_timeline(mid, 0.0, 4.0, "12:00:00".to_owned());
        assert!(ws.apply_global_color_match(Some("C:/Projects/color_match_999.png".to_owned())));
        assert!(ws.set_global_color_match_intensity(74, true));
        // Add a second clip so `is_modified` (`global_edits[1] == true` + partial) persists cleanly.
        let _ = ws.add_media_to_timeline(mid, 4.0, 4.0, "12:00:01".to_owned());
        assert!(ws.global_color_match_summary().is_modified);

        let fp1 = ws.persistence_fingerprint();
        let raw = serialize_workspace_json(&ws);
        let parsed = parse_json(&raw).expect("parse global color match json");
        let loaded = deserialize_workspace_json(&parsed, &root_str).expect("deserialize");
        assert!(loaded.global_edits[1]);
        assert_eq!(
            loaded.color_match_reference_path.as_deref(),
            Some("C:/Projects/color_match_999.png")
        );
        let sum = loaded.global_color_match_summary();
        assert!(sum.is_checked);
        assert!(sum.is_mix);
        assert!(sum.is_modified);
        assert_eq!(sum.intensity, 74);
        assert_eq!(loaded.persistence_fingerprint(), fp1);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn global_make_volume_consistent_persists_auto_ids_and_modified_state_across_save_reload() {
        let root = temp_projects_root("global_volume_consistent_rt");
        let root_str = root.to_string_lossy().replace('\\', "/");
        let mut ws = EditorWorkspaceState::new_project("GlobalVolumeProj", &root_str);
        let (mid, _) = ws.upsert_imported_media(
            "C:/Media/clip.mp4".to_owned(),
            "clip.mp4".to_owned(),
            MediaAssetKind::Video,
            4.0,
            1280,
            720,
            30.0,
            "12:00:00".to_owned(),
        );
        let c1 = ws
            .add_media_to_timeline(mid, 0.0, 4.0, "12:00:00".to_owned())
            .expect("add clip 1");
        assert!(ws.apply_global_volume_consistent());
        let _c2 = ws
            .add_media_to_timeline(mid, 4.0, 4.0, "12:00:01".to_owned())
            .expect("add clip 2");
        assert!(ws.global_volume_consistent_summary().is_modified);

        let fp1 = ws.persistence_fingerprint();
        let raw = serialize_workspace_json(&ws);
        let parsed = parse_json(&raw).expect("parse global volume consistent json");
        let loaded = deserialize_workspace_json(&parsed, &root_str).expect("deserialize");
        assert!(loaded.global_edits[2]);
        assert_eq!(loaded.global_volume_loudness_auto_ids, vec![c1]);
        assert_eq!(loaded.global_volume_denoise_auto_ids, vec![c1]);
        let sum = loaded.global_volume_consistent_summary();
        assert!(sum.is_checked);
        assert!(sum.is_mix);
        assert!(sum.is_modified);
        assert_eq!(loaded.persistence_fingerprint(), fp1);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn global_make_voice_clearer_persists_auto_ids_intensity_and_modified_state_across_reload() {
        let root = temp_projects_root("global_voice_clearer_rt");
        let root_str = root.to_string_lossy().replace('\\', "/");
        let mut ws = EditorWorkspaceState::new_project("GlobalVoiceProj", &root_str);
        let (mid, _) = ws.upsert_imported_media(
            "C:/Media/talk.mp4".to_owned(),
            "talk.mp4".to_owned(),
            MediaAssetKind::Video,
            4.0,
            1280,
            720,
            30.0,
            "12:00:00".to_owned(),
        );
        let c1 = ws
            .add_media_to_timeline(mid, 0.0, 4.0, "12:00:00".to_owned())
            .expect("add clip 1");
        assert!(ws.apply_global_enhance_voice());
        assert!(ws.set_global_enhance_voice_intensity(100, true));
        let _c2 = ws
            .add_media_to_timeline(mid, 4.0, 4.0, "12:00:01".to_owned())
            .expect("add clip 2");
        assert!(ws.global_enhance_voice_summary().is_modified);

        let fp1 = ws.persistence_fingerprint();
        let raw = serialize_workspace_json(&ws);
        let parsed = parse_json(&raw).expect("parse global voice clearer json");
        let loaded = deserialize_workspace_json(&parsed, &root_str).expect("deserialize");
        assert!(loaded.global_edits[3]);
        assert_eq!(loaded.global_voice_auto_ids, vec![c1]);
        let sum = loaded.global_enhance_voice_summary();
        assert!(sum.is_checked);
        assert!(sum.is_mix);
        assert!(sum.is_modified);
        assert_eq!(sum.intensity, 100);
        assert!(!sum.intensity_is_mix);
        assert_eq!(loaded.persistence_fingerprint(), fp1);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn global_make_video_clearer_persists_auto_ids_and_modified_state_across_reload() {
        let root = temp_projects_root("global_video_clearer_rt");
        let root_str = root.to_string_lossy().replace('\\', "/");
        let mut ws = EditorWorkspaceState::new_project("GlobalQualityProj", &root_str);
        ws.details.frame_rate = "60.00fps".to_owned();
        let (mid, _) = ws.upsert_imported_media(
            "C:/Media/clip.mp4".to_owned(),
            "clip.mp4".to_owned(),
            MediaAssetKind::Video,
            4.0,
            1280,
            720,
            30.0,
            "12:00:00".to_owned(),
        );
        let c1 = ws
            .add_media_to_timeline(mid, 0.0, 4.0, "12:00:00".to_owned())
            .expect("add clip 1");
        assert!(ws.apply_global_enhance_quality());
        let _c2 = ws
            .add_media_to_timeline(mid, 4.0, 4.0, "12:00:01".to_owned())
            .expect("add clip 2");
        assert!(ws.global_enhance_quality_summary().is_modified);

        let fp1 = ws.persistence_fingerprint();
        let raw = serialize_workspace_json(&ws);
        let parsed = parse_json(&raw).expect("parse global video clearer json");
        let loaded = deserialize_workspace_json(&parsed, &root_str).expect("deserialize");
        assert!(loaded.global_edits[4]);
        assert_eq!(loaded.global_quality_enhance_auto_ids, vec![c1]);
        assert_eq!(loaded.global_quality_optical_flow_auto_ids, vec![c1]);
        let sum = loaded.global_enhance_quality_summary();
        assert!(sum.is_checked);
        assert!(sum.is_mix);
        assert!(sum.is_modified);
        assert_eq!(loaded.persistence_fingerprint(), fp1);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn allocate_unique_draft_name_from_lists_and_single_pass_trash_purge_work() {
        let root = temp_projects_root("phase3_single_pass");
        let root_str = root.to_string_lossy().replace('\\', "/");
        let mut ws1 = EditorWorkspaceState::new_project("0102", &root_str);
        save_project_atomic(&mut ws1).expect("save ws1");
        let mut ws2 = EditorWorkspaceState::new_project("0102(1)", &root_str);
        save_project_atomic(&mut ws2).expect("save ws2");
        move_project_to_trash(&root_str, &ws2.draft_id).expect("trash ws2");

        let saved = list_saved_projects(&root_str);
        let trashed = list_trashed_projects(&root_str);
        let next = allocate_unique_draft_name_from_lists(&root_str, "0102", &saved, &trashed);
        assert_eq!(next, "0102(2)");

        // Active trash entry stays when `now_us` is recent, and is purged in one pass when expired.
        let kept = purge_and_list_trashed_projects(&root_str, now_unix_us());
        assert_eq!(kept.len(), 1);
        let after_31_days = now_unix_us().saturating_add(31 * 86_400 * 1_000_000);
        let remaining = purge_and_list_trashed_projects(&root_str, after_31_days);
        assert!(remaining.is_empty());

        let _ = fs::remove_dir_all(&root);
    }
}
