//! CapCut Desktop 10.1 (`VECreator.dll` REA-verified) Export preferences persistence.
//!
//! Mirrors every persisted vs. reset/derived control observed in CapCut 10.1:
//! - `[Export]`: `ExportPath`, `VideoChecked`, `Resolution`, `CodeRate`, `CustomBitRate`,
//!   `vbr`, `codec`, `Format`, `FrameRate`, `GifChecked`, `GifResolution`
//! - `[AudioExport]`: `checked`, `current_format_index` (`0=MP3, 1=WAV, 2=AAC, 3=FLAC`)
//! - `[SubtitleExport]`: `checked`, `currentIndex` (`0=SRT, 1=TXT`)
//! - `[Watermark]`: `RemoveWatermark`
//! - `[AutoBackUp]`: `uploadExportedVideos`
//!
//! Non-persisted / derived-on-open fields (exact CapCut 10.1 parity):
//! - `Name`: always re-derived from project title + `(1)..(3000)` deduplication in `ExportPath`.
//! - `Frame rate`: `ExportVideoOptionsPanelModel::defaultFrameRate` (`0x1847f97f0`) prioritizes
//!   project `draft_->fps()` first; persisted `FrameRate` is used only when project FPS is unset
//!   or non-standard.
//! - `Color space`: always derived from project color space (`Rec. 709 SDR`).
//! - `Check copyright?`: runtime-only `TTMusicDetectViewModel` state; always resets to OFF.

use std::path::Path;
#[cfg(not(test))]
use std::path::PathBuf;

use super::{
    apply_on_codec_selected, apply_resolution_codec_guard, default_export_directory,
    recommended_video_bitrate_kbps, ExportAudioFormat, ExportBitrateMode, ExportCaptionFormat,
    ExportFrameRate, ExportGifResolution, ExportResolution, ExportSettings, ExportVideoCodec,
    ExportVideoFormat,
};

/// Complete set of Export modal preferences persisted across Export / close / reopen.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportPersistedPrefs {
    pub export_path: Option<String>,
    pub video_checked: bool,
    pub remove_watermark: bool,
    pub resolution: Option<ExportResolution>,
    pub bitrate_mode: ExportBitrateMode,
    pub custom_bitrate_kbps: Option<u32>,
    pub custom_vbr: bool,
    pub codec: ExportVideoCodec,
    pub format: ExportVideoFormat,
    pub frame_rate: Option<ExportFrameRate>,
    pub sync_to_space: bool,
    pub audio_checked: bool,
    pub audio_format: ExportAudioFormat,
    pub gif_checked: bool,
    pub gif_resolution: ExportGifResolution,
    pub captions_checked: bool,
    pub caption_format: ExportCaptionFormat,
}

impl Default for ExportPersistedPrefs {
    fn default() -> Self {
        Self {
            export_path: None,
            video_checked: true,
            remove_watermark: true,
            resolution: None,
            bitrate_mode: ExportBitrateMode::Recommended,
            custom_bitrate_kbps: None,
            custom_vbr: true,
            codec: ExportVideoCodec::H264,
            format: ExportVideoFormat::Mp4,
            frame_rate: None,
            sync_to_space: true,
            audio_checked: false,
            audio_format: ExportAudioFormat::Mp3,
            gif_checked: false,
            gif_resolution: ExportGifResolution::P240,
            captions_checked: false,
            caption_format: ExportCaptionFormat::Srt,
        }
    }
}

/// Path to AlurStudio's persisted export preferences INI file.
#[cfg(not(test))]
pub fn export_prefs_config_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|base| {
        PathBuf::from(base)
            .join("AlurStudio")
            .join("User Data")
            .join("Config")
            .join("export_settings.ini")
    })
}

fn parse_bool(val: &str, default: bool) -> bool {
    let v = val.trim();
    if v.eq_ignore_ascii_case("true") || v == "1" {
        true
    } else if v.eq_ignore_ascii_case("false") || v == "0" {
        false
    } else {
        default
    }
}

fn parse_resolution(val: &str) -> Option<ExportResolution> {
    match val.trim().to_ascii_uppercase().as_str() {
        "480P" => Some(ExportResolution::P480),
        "720P" => Some(ExportResolution::P720),
        "1080P" => Some(ExportResolution::P1080),
        "2K" => Some(ExportResolution::K2),
        "4K" => Some(ExportResolution::K4),
        "8K" => Some(ExportResolution::K8),
        _ => None,
    }
}

fn parse_bitrate_mode(val: &str) -> Option<ExportBitrateMode> {
    let low = val.trim().to_ascii_lowercase();
    match low.as_str() {
        "lower" | "pc_lower" => Some(ExportBitrateMode::Lower),
        "recommended" | "recommend" => Some(ExportBitrateMode::Recommended),
        "higher" | "pc_higher" => Some(ExportBitrateMode::Higher),
        "custom" | "customized" | "pc_customize" | "pc_new_customize" => {
            Some(ExportBitrateMode::Custom)
        }
        _ => None,
    }
}

fn parse_codec(val: &str) -> Option<ExportVideoCodec> {
    match val.trim().to_ascii_uppercase().as_str() {
        "H.264" | "H264" | "AVC" => Some(ExportVideoCodec::H264),
        "HEVC" | "H.265" | "H265" => Some(ExportVideoCodec::Hevc),
        "AV1" => Some(ExportVideoCodec::Av1),
        "RLE" => Some(ExportVideoCodec::Rle),
        _ => None,
    }
}

fn parse_format(val: &str) -> Option<ExportVideoFormat> {
    match val.trim().to_ascii_lowercase().as_str() {
        "mov" => Some(ExportVideoFormat::Mov),
        "mp4" => Some(ExportVideoFormat::Mp4),
        _ => None,
    }
}

fn parse_frame_rate(val: &str) -> Option<ExportFrameRate> {
    let trimmed = val.trim();
    if trimmed.is_empty() {
        return None;
    }
    let cleaned = trimmed
        .trim_end_matches("fps")
        .trim_end_matches("FPS")
        .trim();
    let fps = cleaned.parse::<f64>().ok()?;
    if !fps.is_finite() || fps <= 0.0 {
        return None;
    }
    if (fps - 24.0).abs() < 0.05 {
        Some(ExportFrameRate::Fps24)
    } else if (fps - 25.0).abs() < 0.05 {
        Some(ExportFrameRate::Fps25)
    } else if (fps - 29.97).abs() < 0.05 {
        Some(ExportFrameRate::Fps2997)
    } else if (fps - 30.0).abs() < 0.05 {
        Some(ExportFrameRate::Fps30)
    } else if (fps - 50.0).abs() < 0.05 {
        Some(ExportFrameRate::Fps50)
    } else if (fps - 59.94).abs() < 0.05 {
        Some(ExportFrameRate::Fps5994)
    } else if (fps - 60.0).abs() < 0.05 {
        Some(ExportFrameRate::Fps60)
    } else {
        None
    }
}

fn format_frame_rate_value(fps: ExportFrameRate) -> &'static str {
    match fps {
        ExportFrameRate::Fps24 => "24",
        ExportFrameRate::Fps25 => "25",
        ExportFrameRate::Fps2997 => "29.97",
        ExportFrameRate::Fps30 => "30",
        ExportFrameRate::Fps50 => "50",
        ExportFrameRate::Fps5994 => "59.94",
        ExportFrameRate::Fps60 => "60",
    }
}

fn parse_audio_format(val: &str) -> ExportAudioFormat {
    match val.trim().to_ascii_uppercase().as_str() {
        "1" | "WAV" => ExportAudioFormat::Wav,
        "2" | "AAC" => ExportAudioFormat::Aac,
        "3" | "FLAC" => ExportAudioFormat::Flac,
        _ => ExportAudioFormat::Mp3,
    }
}

fn audio_format_index(fmt: ExportAudioFormat) -> u8 {
    match fmt {
        ExportAudioFormat::Mp3 => 0,
        ExportAudioFormat::Wav => 1,
        ExportAudioFormat::Aac => 2,
        ExportAudioFormat::Flac => 3,
    }
}

fn parse_gif_resolution(val: &str) -> ExportGifResolution {
    match val.trim().to_ascii_uppercase().as_str() {
        "320P" => ExportGifResolution::P320,
        "640P" => ExportGifResolution::P640,
        _ => ExportGifResolution::P240,
    }
}

/// Loads all persisted Export preferences from an INI file.
/// Missing or unreadable files cleanly return CapCut 10.1 defaults.
#[must_use]
pub fn load_export_prefs_from_ini(path: &Path) -> ExportPersistedPrefs {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return ExportPersistedPrefs::default();
    };
    let mut prefs = ExportPersistedPrefs::default();
    let mut section = String::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(';') || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            section = trimmed[1..trimmed.len() - 1].trim().to_ascii_lowercase();
            continue;
        }
        let Some((k, v)) = trimmed.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match section.as_str() {
            "export" => {
                if key.eq_ignore_ascii_case("ExportPath") {
                    if !val.is_empty() {
                        prefs.export_path = Some(val.replace('\\', "/"));
                    }
                } else if key.eq_ignore_ascii_case("VideoChecked") {
                    prefs.video_checked = parse_bool(val, true);
                } else if key.eq_ignore_ascii_case("Resolution") {
                    prefs.resolution = parse_resolution(val);
                } else if key.eq_ignore_ascii_case("CodeRate") {
                    if let Some(m) = parse_bitrate_mode(val) {
                        prefs.bitrate_mode = m;
                    }
                } else if key.eq_ignore_ascii_case("CustomBitRate") {
                    if let Ok(kbps) = val.parse::<u32>()
                        && kbps >= 1_000
                    {
                        prefs.custom_bitrate_kbps = Some(kbps);
                    }
                } else if key.eq_ignore_ascii_case("vbr") {
                    prefs.custom_vbr = parse_bool(val, true);
                } else if key.eq_ignore_ascii_case("codec") {
                    if let Some(c) = parse_codec(val) {
                        prefs.codec = c;
                    }
                } else if key.eq_ignore_ascii_case("Format") {
                    if let Some(f) = parse_format(val) {
                        prefs.format = f;
                    }
                } else if key.eq_ignore_ascii_case("FrameRate") {
                    prefs.frame_rate = parse_frame_rate(val);
                } else if key.eq_ignore_ascii_case("GifChecked") {
                    prefs.gif_checked = parse_bool(val, false);
                } else if key.eq_ignore_ascii_case("GifResolution") {
                    prefs.gif_resolution = parse_gif_resolution(val);
                }
            }
            "audioexport" => {
                if key.eq_ignore_ascii_case("checked") {
                    prefs.audio_checked = parse_bool(val, false);
                } else if key.eq_ignore_ascii_case("current_format_index") {
                    prefs.audio_format = parse_audio_format(val);
                }
            }
            "subtitleexport" => {
                if key.eq_ignore_ascii_case("checked") {
                    prefs.captions_checked = parse_bool(val, false);
                } else if key.eq_ignore_ascii_case("currentIndex") {
                    prefs.caption_format = if val == "1" || val.eq_ignore_ascii_case("TXT") {
                        ExportCaptionFormat::Txt
                    } else {
                        ExportCaptionFormat::Srt
                    };
                }
            }
            "watermark" => {
                if key.eq_ignore_ascii_case("RemoveWatermark") {
                    prefs.remove_watermark = parse_bool(val, true);
                }
            }
            "autobackup" => {
                if key.eq_ignore_ascii_case("uploadExportedVideos") {
                    prefs.sync_to_space = parse_bool(val, true);
                }
            }
            _ => {}
        }
    }
    prefs
}

fn is_managed_section(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "export" | "audioexport" | "subtitleexport" | "watermark" | "autobackup"
    )
}

/// Saves all Export preferences to `path` while preserving any unrelated INI sections.
pub fn save_export_prefs_to_ini(path: &Path, prefs: &ExportPersistedPrefs) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let existing = std::fs::read_to_string(path).unwrap_or_default();
    let mut preserved: Vec<String> = Vec::new();
    let mut skip = false;
    for line in existing.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            let sec = trimmed[1..trimmed.len() - 1].trim();
            skip = is_managed_section(sec);
        }
        if !skip {
            preserved.push(line.to_owned());
        }
    }
    while preserved.last().is_some_and(|l| l.trim().is_empty()) {
        preserved.pop();
    }

    let bstr = |b: bool| if b { "true" } else { "false" };
    let mut out_lines: Vec<String> = Vec::new();
    if !preserved.is_empty() {
        out_lines.extend(preserved);
        out_lines.push(String::new());
    }

    out_lines.push("[Export]".to_owned());
    if let Some(ref dir) = prefs.export_path
        && !dir.trim().is_empty()
    {
        out_lines.push(format!("ExportPath={}", dir.replace('\\', "/")));
    }
    out_lines.push(format!("VideoChecked={}", bstr(prefs.video_checked)));
    if let Some(res) = prefs.resolution {
        out_lines.push(format!("Resolution={}", res.label()));
    }
    out_lines.push(format!("CodeRate={}", prefs.bitrate_mode.label()));
    if let Some(kbps) = prefs.custom_bitrate_kbps
        && kbps >= 1_000
    {
        out_lines.push(format!("CustomBitRate={kbps}"));
    }
    out_lines.push(format!("vbr={}", bstr(prefs.custom_vbr)));
    out_lines.push(format!("codec={}", prefs.codec.label()));
    out_lines.push(format!("Format={}", prefs.format.label()));
    if let Some(fps) = prefs.frame_rate {
        out_lines.push(format!("FrameRate={}", format_frame_rate_value(fps)));
    }
    out_lines.push(format!("GifChecked={}", bstr(prefs.gif_checked)));
    out_lines.push(format!("GifResolution={}", prefs.gif_resolution.label()));

    out_lines.push(String::new());
    out_lines.push("[AudioExport]".to_owned());
    out_lines.push(format!("checked={}", bstr(prefs.audio_checked)));
    out_lines.push(format!(
        "current_format_index={}",
        audio_format_index(prefs.audio_format)
    ));

    out_lines.push(String::new());
    out_lines.push("[SubtitleExport]".to_owned());
    out_lines.push(format!("checked={}", bstr(prefs.captions_checked)));
    out_lines.push(format!(
        "currentIndex={}",
        match prefs.caption_format {
            ExportCaptionFormat::Srt => 0,
            ExportCaptionFormat::Txt => 1,
        }
    ));

    out_lines.push(String::new());
    out_lines.push("[Watermark]".to_owned());
    out_lines.push(format!("RemoveWatermark={}", bstr(prefs.remove_watermark)));

    out_lines.push(String::new());
    out_lines.push("[AutoBackUp]".to_owned());
    out_lines.push(format!("uploadExportedVideos={}", bstr(prefs.sync_to_space)));

    let mut out = out_lines.join("\n");
    out.push('\n');
    let _ = std::fs::write(path, out);
}

/// Parses an explicit project frame-rate string strictly: returns `None` when empty/unparseable
/// so CapCut 10.1's `defaultFrameRate` (`0x1847f97f0`) falls back to saved `Modules/Export/FrameRate`
/// and then `30fps`.
#[must_use]
pub fn parse_strict_project_fps(label: &str) -> Option<ExportFrameRate> {
    let trimmed = label.trim();
    if trimmed.is_empty() {
        return None;
    }
    let has_digit = trimmed.chars().any(|c| c.is_ascii_digit());
    if !has_digit {
        return None;
    }
    Some(ExportFrameRate::from_project_label(trimmed))
}

/// Applies persisted CapCut 10.1 preferences onto `settings` when opening the Export modal,
/// matching `ExportVideoOptionsPanelModel`, `ExportFileSelectorPanelModel`, `ExportAudioOptionsPanelModel`,
/// `ExportGifOptionsPanelModel`, `ExportSubtitleOptionsPanelModel`, `ExportWatermarkModel`, and
/// `ExportCloudAutoBackupOptionsPanelModel`.
pub fn apply_persisted_prefs_on_open(
    settings: &mut ExportSettings,
    prefs: &ExportPersistedPrefs,
    proj_res: ExportResolution,
    raw_project_fps_label: &str,
    audio_available: bool,
    gif_available: bool,
    captions_available: bool,
) {
    // 1. `ExportPath` (`_checkPath` at `0x184844ce2`): use saved folder if it exists on disk.
    if let Some(ref saved_dir) = prefs.export_path
        && !saved_dir.trim().is_empty()
        && Path::new(saved_dir).is_dir()
    {
        settings.export_dir = saved_dir.replace('\\', "/");
    } else if settings.export_dir.trim().is_empty() {
        settings.export_dir = default_export_directory();
    }

    // 2. `VideoChecked`, `RemoveWatermark`, `uploadExportedVideos`.
    settings.video_enabled = prefs.video_checked;
    settings.remove_watermark = prefs.remove_watermark;
    settings.sync_to_space = prefs.sync_to_space;

    // 3. `Resolution` (`calcDefaultResolution` at `0x1847f7cea`):
    //    restores saved `Modules/Export/Resolution`, falling back to `proj_res` (`1080P` default).
    settings.resolution = prefs.resolution.unwrap_or(proj_res);
    settings.project_resolution = proj_res;

    // 4. `Codec` & `Format` (`0x1847fa274`, `0x1847f96f5`):
    //    restores saved codec & format, enforcing CapCut's `8K -> HEVC` and `AV1/RLE` container guards.
    settings.codec = prefs.codec;
    settings.format = prefs.format;
    apply_resolution_codec_guard(settings);
    apply_on_codec_selected(settings);

    // 5. `FrameRate` (`defaultFrameRate` at `0x1847f97f0..0x1847f9a0c`):
    //    project `draft_->fps()` ALWAYS wins when valid; otherwise falls back to saved `FrameRate`,
    //    then `30fps`.
    let draft_fps = parse_strict_project_fps(raw_project_fps_label);
    let resolved_fps = draft_fps
        .or(prefs.frame_rate)
        .unwrap_or(ExportFrameRate::Fps30);
    settings.project_fps = draft_fps.unwrap_or(ExportFrameRate::Fps30);
    settings.frame_rate = resolved_fps;

    // 6. `CodeRate`, `CustomBitRate`, `vbr` (`0x1847f9287`, `0x1847f9533`, `0x1847fb46a`):
    settings.bitrate_mode = prefs.bitrate_mode;
    settings.custom_vbr = prefs.custom_vbr;
    let max_kbps = settings.max_bitrate_kbps();
    if let Some(saved_kbps) = prefs.custom_bitrate_kbps
        && saved_kbps >= 1_000
    {
        let clamped = saved_kbps.clamp(1_000, max_kbps);
        settings.custom_bitrate_kbps = clamped;
        settings.custom_bitrate_text = clamped.to_string();
        settings.custom_bitrate_user_modified = true;
    } else {
        let rec = recommended_video_bitrate_kbps(settings);
        settings.custom_bitrate_kbps = rec;
        settings.custom_bitrate_text = rec.to_string();
        settings.custom_bitrate_user_modified = false;
    }

    // 7. `AudioExport`, `GifChecked`/`GifResolution`, `SubtitleExport`:
    //    restore saved state, then mask checked=false when current timeline lacks the track
    //    WITHOUT mutating `prefs` so later projects restore the user's saved choice.
    settings.audio_format = prefs.audio_format;
    settings.audio_enabled = audio_available && prefs.audio_checked;
    settings.gif_resolution = prefs.gif_resolution;
    settings.gif_enabled = gif_available && prefs.gif_checked;
    settings.caption_format = prefs.caption_format;
    settings.captions_enabled = captions_available && prefs.captions_checked;
}

/// Captures current live `ExportSettings` into `prefs` for persistence.
/// When `audio_available` / `gif_available` / `captions_available` is false, preserves the
/// previously saved checkbox bit so unavailable timelines don't clobber user preferences.
pub fn sync_prefs_from_settings(
    prefs: &mut ExportPersistedPrefs,
    settings: &ExportSettings,
    resolution_explicit: bool,
    frame_rate_explicit: bool,
    audio_available: bool,
    gif_available: bool,
    captions_available: bool,
) {
    if !settings.export_dir.trim().is_empty() {
        prefs.export_path = Some(settings.export_dir.replace('\\', "/"));
    }
    prefs.video_checked = settings.video_enabled;
    prefs.remove_watermark = settings.remove_watermark;
    if resolution_explicit {
        prefs.resolution = Some(settings.resolution);
    }
    prefs.bitrate_mode = settings.bitrate_mode;
    if settings.custom_bitrate_user_modified && settings.custom_bitrate_kbps >= 1_000 {
        prefs.custom_bitrate_kbps = Some(settings.custom_bitrate_kbps);
    }
    prefs.custom_vbr = settings.custom_vbr;
    prefs.codec = settings.codec;
    prefs.format = settings.codec.effective_format(settings.format);
    if frame_rate_explicit {
        prefs.frame_rate = Some(settings.frame_rate);
    }
    prefs.sync_to_space = settings.sync_to_space;
    if audio_available {
        prefs.audio_checked = settings.audio_enabled;
    }
    prefs.audio_format = settings.audio_format;
    if gif_available {
        prefs.gif_checked = settings.gif_enabled;
    }
    prefs.gif_resolution = settings.gif_resolution;
    if captions_available {
        prefs.captions_checked = settings.captions_enabled;
    }
    prefs.caption_format = settings.caption_format;
}
