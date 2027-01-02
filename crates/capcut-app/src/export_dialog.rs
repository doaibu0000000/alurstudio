//! CapCut Desktop 10.0 `Export` modal (`ExportWindow.qml`, `ExportHomeRightPage.qml`,
//! `ExportFileSelectorPanel.qml`, `ExportVideoOptionsPanel.qml`, `ExportCoverPreview.qml`,
//! `ExportCompileRightPanel.qml`, `ExportCompileBottom.qml`, `ExportFinishBottom.qml`)
//! paired with a real non-blocking multi-track FFmpeg export runner and modern Windows
//! Vista+ `IFileOpenDialog` (`FOS_PICKFOLDERS`) folder selector.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use capcut_core::editor::{
    EditorPalette, MediaAssetKind, VideoBlendMode, VideoOpticalFlowFps, VideoReduceNoiseLevel,
    VideoTransform,
};
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Pos2, Rect, Sense, Stroke,
    StrokeKind, Vec2,
};
use media::hidden_command;
use ::timeline::{ClipCropRect, EditorWorkspaceState, effective_relight_lights_at};

use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::cover_selector::{
    show_cover_selector_dialog, CoverSelectionResult, CoverSelectorState,
};
use crate::editor::{paint_instant_lv_tooltip, paint_lv_menu_surface};
use crate::editor_icons::EditorIconTextures;

#[path = "export_copyright.rs"]
mod copyright_ui;
#[path = "export_fast_pipeline.rs"]
mod fast_pipeline;
#[path = "export_finish_ui.rs"]
mod finish_ui;
#[path = "export_prefs.rs"]
mod prefs_store;

pub use fast_pipeline::{
    build_video_export_plan_fast, cached_hw_capabilities, compute_video_export_signature,
    probe_has_audio_stream_cached, warm_hw_encoder_probe_async, ExportHwCapabilities,
    HwVideoEncoder,
};
#[cfg(test)]
pub use fast_pipeline::{
    build_ffmpeg_video_args_fast, encoder_target_bitrate_kbps, is_direct_single_video_fast_path,
    probe_source_media_cached, ExportSpeedTier,
};
pub use prefs_store::{
    apply_persisted_prefs_on_open, sync_prefs_from_settings, ExportPersistedPrefs,
};
#[cfg(not(test))]
use prefs_store::{load_export_prefs_from_ini, save_export_prefs_to_ini};
#[cfg(test)]
pub use prefs_store::{load_export_prefs_from_ini, save_export_prefs_to_ini};

pub use copyright_ui::{
    CopyrightCheckState, CopyrightSectionAction, CopyrightStopConfirmTarget,
};
#[cfg(test)]
pub use copyright_ui::{
    collect_audible_candidate_paths, inspect_audio_clips_for_copyright, CopyrightCheckStatus,
    CAPCUT_COPYRIGHT_CARD_BG, CAPCUT_COPYRIGHT_CARD_MIN_HEIGHT, CAPCUT_COPYRIGHT_CARD_RADIUS,
    CAPCUT_COPYRIGHT_CARD_TOP_MARGIN, CAPCUT_COPYRIGHT_FAILED_TEXT, CAPCUT_COPYRIGHT_LABEL,
    CAPCUT_COPYRIGHT_PASSED_TEXT, CAPCUT_COPYRIGHT_PASS_CYAN, CAPCUT_COPYRIGHT_RECHECK_LABEL,
    CAPCUT_COPYRIGHT_SPINNER_PERIOD_SECS, CAPCUT_COPYRIGHT_STOPPED_TEXT, CAPCUT_COPYRIGHT_TOOLTIP,
    CAPCUT_COPYRIGHT_WARN_TEXT,
};
pub use finish_ui::{
    ExportFinishShareState, ExportSharePlatform, TikTokVisibility, YouTubeVisibility,
};
#[cfg(test)]
pub use finish_ui::{
    analyze_smart_crop_focus_norm, build_compiling_summary_rows, compute_smart_crop_9_16_uv,
    format_capcut_compact_duration, needs_smart_crop_9_16,
};

/// Video export resolution presets matching CapCut 10.0 (`480P`, `720P`, `1080P`, `2K`, `4K`, `8K`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportResolution {
    P480,
    P720,
    P1080,
    K2,
    K4,
    K8,
}

impl ExportResolution {
    pub const ALL: [Self; 6] = [
        Self::P480,
        Self::P720,
        Self::P1080,
        Self::K2,
        Self::K4,
        Self::K8,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::P480 => "480P",
            Self::P720 => "720P",
            Self::P1080 => "1080P",
            Self::K2 => "2K",
            Self::K4 => "4K",
            Self::K8 => "8K",
        }
    }

    #[must_use]
    pub const fn short_edge(self) -> u32 {
        match self {
            Self::P480 => 480,
            Self::P720 => 720,
            Self::P1080 => 1080,
            Self::K2 => 1440,
            Self::K4 => 2160,
            Self::K8 => 4320,
        }
    }

    /// Exact CapCut 10.0 `ExportUtils::maxBitrate` (`VECreator.dll` `0x1846342f0..0x1846343b9`):
    /// `480P=18_000`, `720P=30_000`, `1080P=50_000`, `2K=100_000`, `4K=160_000` (non-H.264), `8K=480_000`.
    #[must_use]
    pub const fn max_bitrate_kbps(self) -> u32 {
        match self {
            Self::P480 => 18_000,
            Self::P720 => 30_000,
            Self::P1080 => 50_000,
            Self::K2 => 100_000,
            Self::K4 => 160_000,
            Self::K8 => 480_000,
        }
    }

    /// Exact CapCut 10.0 `ExportUtils::maxBitrate(resolution, codec)` (`VECreator.dll`
    /// `0x1846342f0..0x1846343b9`): at `4K` (`2160`), `H.264` (`codec == 0`) permits up to
    /// `240_000` Kbps (`0x3a980`) while `HEVC`/`AV1`/`RLE` cap at `160_000` Kbps (`0x27100`).
    #[must_use]
    pub const fn max_bitrate_kbps_for_codec(self, codec: ExportVideoCodec) -> u32 {
        if matches!(self, Self::K4) && matches!(codec, ExportVideoCodec::H264) {
            240_000
        } else {
            self.max_bitrate_kbps()
        }
    }

    #[must_use]
    pub fn from_project_label(label: &str) -> Self {
        let low = label.to_ascii_lowercase();
        if low.contains("8k") || low.contains("4320") {
            Self::K8
        } else if low.contains("4k") || low.contains("2160") {
            Self::K4
        } else if low.contains("2k") || low.contains("1440") {
            Self::K2
        } else if low.contains("720") {
            Self::P720
        } else if low.contains("480") {
            Self::P480
        } else {
            Self::P1080
        }
    }
}

/// Bit rate modes matching CapCut 10.0 (`Lower`, `Recommended`, `Higher`, `Custom`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportBitrateMode {
    Lower,
    Recommended,
    Higher,
    Custom,
}

impl ExportBitrateMode {
    pub const ALL: [Self; 4] = [
        Self::Lower,
        Self::Recommended,
        Self::Higher,
        Self::Custom,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Lower => "Lower",
            Self::Recommended => "Recommended",
            Self::Higher => "Higher",
            Self::Custom => "Custom",
        }
    }
}

/// Video codecs matching CapCut 10.0 (`H.264`, `HEVC`, `AV1`, `RLE`) with exact `en.po` descriptions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportVideoCodec {
    H264,
    Hevc,
    Av1,
    Rle,
}

impl ExportVideoCodec {
    pub const ALL: [Self; 4] = [Self::H264, Self::Hevc, Self::Av1, Self::Rle];

    /// Supported codecs shown in the CapCut 10.0 `Codec` dropdown: all 4 (`H.264`, `HEVC`,
    /// `AV1`, `RLE`) remain listed even at `8K` (`VECreator.dll` `ExportVideoOptionsPanelModel`).
    #[must_use]
    pub const fn available_for_resolution(_resolution: ExportResolution) -> &'static [Self] {
        &Self::ALL
    }

    /// Per-codec container availability matching CapCut 10.0 `ExportVideoOptionsPanelModel`
    /// `formatEnableList` (`VECreator.dll` `0x1846fbe5b..0x1846fc276`):
    /// - `H.264` / `HEVC`: both `mov` and `mp4` enabled.
    /// - `AV1`: `mp4` only (`mov` disabled).
    /// - `RLE`: `mov` only (`mp4` disabled).
    #[must_use]
    pub const fn is_format_enabled(self, format: ExportVideoFormat) -> bool {
        match self {
            Self::H264 | Self::Hevc => true,
            Self::Av1 => matches!(format, ExportVideoFormat::Mp4),
            Self::Rle => matches!(format, ExportVideoFormat::Mov),
        }
    }

    /// Resolves the effective container format enforced by this codec (`AV1 -> mp4`, `RLE -> mov`).
    #[must_use]
    pub const fn effective_format(self, format: ExportVideoFormat) -> ExportVideoFormat {
        match self {
            Self::Av1 => ExportVideoFormat::Mp4,
            Self::Rle => ExportVideoFormat::Mov,
            Self::H264 | Self::Hevc => format,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::H264 => "H.264",
            Self::Hevc => "HEVC",
            Self::Av1 => "AV1",
            Self::Rle => "RLE",
        }
    }

    #[must_use]
    pub const fn description_lines(self) -> [&'static str; 2] {
        match self {
            Self::H264 => ["The most common compression", "method"],
            Self::Hevc => ["Efficient compression, saving", "space"],
            Self::Av1 => ["Efficient compression and", "compatibility, saving space"],
            Self::Rle => ["Supports alpha channel. Large", "export file."],
        }
    }

    #[must_use]
    pub const fn ffmpeg_encoder(self) -> &'static str {
        match self {
            Self::H264 => "libx264",
            Self::Hevc => "libx265",
            Self::Av1 => "libaom-av1",
            Self::Rle => "qtrle",
        }
    }
}

/// Video container formats matching CapCut 10.0 exact order & lowercase (`mov`, `mp4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportVideoFormat {
    Mov,
    Mp4,
}

impl ExportVideoFormat {
    pub const ALL: [Self; 2] = [Self::Mov, Self::Mp4];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Mov => "mov",
            Self::Mp4 => "mp4",
        }
    }

    #[must_use]
    pub const fn extension(self) -> &'static str {
        self.label()
    }

    /// Explicit FFmpeg container muxer matching CapCut Desktop 10.0 (`mov` QuickTime vs `mp4` ISO BMFF).
    #[must_use]
    pub const fn ffmpeg_muxer(self) -> &'static str {
        match self {
            Self::Mov => "mov",
            Self::Mp4 => "mp4",
        }
    }
}

/// Frame rates matching CapCut 10.0 exact 7-item list (`24fps`..`60fps`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFrameRate {
    Fps24,
    Fps25,
    Fps2997,
    Fps30,
    Fps50,
    Fps5994,
    Fps60,
}

impl ExportFrameRate {
    pub const ALL: [Self; 7] = [
        Self::Fps24,
        Self::Fps25,
        Self::Fps2997,
        Self::Fps30,
        Self::Fps50,
        Self::Fps5994,
        Self::Fps60,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fps24 => "24fps",
            Self::Fps25 => "25fps",
            Self::Fps2997 => "29.97fps",
            Self::Fps30 => "30fps",
            Self::Fps50 => "50fps",
            Self::Fps5994 => "59.94fps",
            Self::Fps60 => "60fps",
        }
    }

    #[must_use]
    pub const fn ffmpeg_rate_expr(self) -> &'static str {
        match self {
            Self::Fps24 => "24",
            Self::Fps25 => "25",
            Self::Fps2997 => "30000/1001",
            Self::Fps30 => "30",
            Self::Fps50 => "50",
            Self::Fps5994 => "60000/1001",
            Self::Fps60 => "60",
        }
    }

    #[must_use]
    pub const fn nominal_fps(self) -> f64 {
        match self {
            Self::Fps24 => 24.0,
            Self::Fps25 => 25.0,
            Self::Fps2997 => 29.97,
            Self::Fps30 => 30.0,
            Self::Fps50 => 50.0,
            Self::Fps5994 => 59.94,
            Self::Fps60 => 60.0,
        }
    }

    /// 5-second GOP (`maxGop`) for high-res HEVC (`keyint`) matching CapCut 10.0 (`maxGop=150` @ 30fps):
    /// scales proportionally across all 7 frame rates (`120`, `125`, `150`, `150`, `250`, `300`, `300`).
    #[must_use]
    pub const fn hevc_gop_keyint(self) -> u32 {
        match self {
            Self::Fps24 => 120,
            Self::Fps25 => 125,
            Self::Fps2997 | Self::Fps30 => 150,
            Self::Fps50 => 250,
            Self::Fps5994 | Self::Fps60 => 300,
        }
    }

    /// Parses a project/draft frame-rate label (`"30.00fps"`, `"29.97 fps"`, `"24.00fps"`, etc.)
    /// matching CapCut 10.0 `ExportVideoOptionsPanelModel::defaultFrameRate` (`VECreator.dll`
    /// `0x1846f5e70`: exact `draft_->fps()` lookup with `30.0` fallback at `0x18859cb78`).
    #[must_use]
    pub fn from_project_label(label: &str) -> Self {
        let low = label.to_ascii_lowercase();
        if low.contains("29.97") {
            return Self::Fps2997;
        }
        if low.contains("59.94") {
            return Self::Fps5994;
        }
        let num_str: String = low
            .chars()
            .skip_while(|c| !c.is_ascii_digit())
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        let fps = num_str.parse::<f64>().unwrap_or(30.0);
        if !fps.is_finite() || fps <= 0.0 {
            return Self::Fps30;
        }
        if (fps - 29.97).abs() < 0.015 {
            Self::Fps2997
        } else if (fps - 59.94).abs() < 0.025 {
            Self::Fps5994
        } else if fps <= 24.5 {
            Self::Fps24
        } else if fps <= 27.5 {
            Self::Fps25
        } else if fps <= 39.5 {
            Self::Fps30
        } else if fps <= 54.5 {
            Self::Fps50
        } else {
            Self::Fps60
        }
    }
}

/// Exact CapCut 10.0 audio sample rate (`44100 Hz`, `0xac44` in `VECreator.dll` `0x180cb9630`
/// and `cccreator.dll` `0x1802fab1a`).
pub const CAPCUT_AUDIO_SAMPLE_RATE: u32 = 44_100;
/// Exact CapCut 10.0 audio lowpass cutoff for `44100 Hz` (`21000 Hz`, `0x5208` in
/// `cccreator.dll` `TEMCCFMediaWriter::createAudioStream` `0x180a28e3d` and
/// `TEOnlyAudioWriter::createAudioStream` `0x18102f87b`).
pub const CAPCUT_AUDIO_CUTOFF_HZ: u32 = 21_000;

/// Audio-only export formats matching CapCut 10.0 (`MP3`, `WAV`, `AAC`, `FLAC`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportAudioFormat {
    Mp3,
    Wav,
    Aac,
    Flac,
}

impl ExportAudioFormat {
    pub const ALL: [Self; 4] = [Self::Mp3, Self::Wav, Self::Aac, Self::Flac];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Mp3 => "MP3",
            Self::Wav => "WAV",
            Self::Aac => "AAC",
            Self::Flac => "FLAC",
        }
    }

    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Mp3 => "mp3",
            Self::Wav => "wav",
            Self::Aac => "aac",
            Self::Flac => "flac",
        }
    }

    /// Exact CapCut 10.0 audio sample rate (`44100 Hz`, `VECreator.dll` `0x180cb9630`).
    #[must_use]
    pub const fn sample_rate_hz(self) -> u32 {
        CAPCUT_AUDIO_SAMPLE_RATE
    }

    /// Exact CapCut 10.0 audio channel count (`2` stereo, `VECreator.dll` `0x180cb9630`).
    #[must_use]
    pub const fn channels(self) -> u8 {
        2
    }

    /// Exact CapCut 10.0 audio bit depth (`16`-bit PCM, `0x10` in `VECreator.dll` `0x180cb9630`).
    #[must_use]
    pub const fn bit_depth(self) -> u8 {
        16
    }

    /// Exact CapCut 10.1 target bitrate in kbps for lossy audio formats (`None` for PCM/FLAC):
    /// - `MP3`: `192 kbps` CBR (verified directly on CapCut `10.1.0.4336` MP3 exports: `192000 bps`,
    ///   `44100 Hz` stereo — preserves full `14–20 kHz` studio air without `128k` LAME lowpass).
    /// - `AAC`: `192 kbps` (`cccreator.dll` `TEOnlyAudioWriter` `0x18102f84a` & `TEMediaWriter` `0x181012689` clamp `max(br, 0x2ee00)`).
    #[must_use]
    pub const fn target_bitrate_kbps(self) -> Option<u32> {
        match self {
            Self::Mp3 => Some(192),
            Self::Aac => Some(192),
            Self::Wav | Self::Flac => None,
        }
    }

    /// Exact CapCut 10.0 `ExportUtils::calcFileSize` audio bitrate in bits/sec
    /// (`VECreator.dll` `0x184634d97..0x184634df1`):
    /// - `WAV`: `44100 * 16 * 2 = 1_411_200` bps (`176_400 B/s`).
    /// - `MP3` / `AAC` / `FLAC`: `131_072` bps (`0x4100000000000000` = `16_384 B/s` = `1/64 MiB/s`).
    #[must_use]
    pub const fn estimated_bits_per_sec(self) -> f64 {
        match self {
            Self::Wav => {
                (self.sample_rate_hz() as f64)
                    * (self.bit_depth() as f64)
                    * (self.channels() as f64)
            }
            Self::Mp3 | Self::Aac | Self::Flac => 131_072.0,
        }
    }

    /// Exact CapCut 10.1 FFmpeg encoder + container muxer arguments per format:
    /// - `MP3`: `libmp3lame` `192k` CBR, `cutoff 21000`, `mp3` muxer (`TMEncodeMP3Lame` + `TEMCCFMediaWriter`).
    /// - `WAV`: `pcm_s16le` `s16` (`16`-bit), `wav` muxer (`TEOnlyAudioWriter` + `TMMuxWAV`).
    /// - `AAC`: `aac` `192k`, `cutoff 21000`, `aac_coder twoloop`, raw ADTS `adts` muxer (`TEOnlyAudioWriter` `0x18102f84a..0x18102f8a4` & `TEMediaWriter` `0x181006329`).
    /// - `FLAC`: `flac` `s16` (`16`-bit), `flac` muxer (`TEOnlyAudioWriter` `0x18102fcf7`).
    #[must_use]
    pub fn ffmpeg_encoder_args(self) -> Vec<String> {
        let cutoff = CAPCUT_AUDIO_CUTOFF_HZ.to_string();
        match self {
            Self::Mp3 => {
                let kbps = self.target_bitrate_kbps().unwrap_or(192);
                vec![
                    "-c:a".to_owned(),
                    "libmp3lame".to_owned(),
                    "-b:a".to_owned(),
                    format!("{kbps}k"),
                    "-cutoff".to_owned(),
                    cutoff,
                    "-f".to_owned(),
                    "mp3".to_owned(),
                ]
            }
            Self::Wav => vec![
                "-c:a".to_owned(),
                "pcm_s16le".to_owned(),
                "-sample_fmt".to_owned(),
                "s16".to_owned(),
                "-f".to_owned(),
                "wav".to_owned(),
            ],
            Self::Aac => {
                let kbps = self.target_bitrate_kbps().unwrap_or(192);
                vec![
                    "-c:a".to_owned(),
                    "aac".to_owned(),
                    "-b:a".to_owned(),
                    format!("{kbps}k"),
                    "-cutoff".to_owned(),
                    cutoff,
                    "-aac_coder".to_owned(),
                    "twoloop".to_owned(),
                    "-f".to_owned(),
                    "adts".to_owned(),
                ]
            }
            Self::Flac => vec![
                "-c:a".to_owned(),
                "flac".to_owned(),
                "-sample_fmt".to_owned(),
                "s16".to_owned(),
                "-f".to_owned(),
                "flac".to_owned(),
            ],
        }
    }
}

/// Exact CapCut 10.0 GIF export frame rate (`VECreator.dll` `VideoExportTask::generateExportConfig`
/// `0x184c9f25c` -> `10.0 fps` and `ExportUtils::calculatedExportFileSize` `0x184634c29` -> `0xa`).
pub const CAPCUT_GIF_FPS: u32 = 10;

/// Exact CapCut 10.0 GIF palette size (`cccreator.dll` `0x184BBB9C0` `max_colors=256`).
pub const CAPCUT_GIF_MAX_COLORS: u32 = 256;

/// Exact CapCut 10.0 GIF export maximum timeline duration (`VECreator.dll` `0x184638980` +
/// `0x18127e210` `export_gif.limittime`: `0x23c34600` us = `600.0` seconds / 10 minutes).
/// Timelines with `duration_secs >= 600.0` disable GIF export (`cmp dur_us, 600_000_000; setl`).
pub const CAPCUT_GIF_MAX_DURATION_SECS: f64 = 600.0;

/// Exact CapCut 10.0 disabled GIF hover tooltip (`Resources/po/en.po` `pc_export_gif_unsupported`).
pub const CAPCUT_GIF_UNSUPPORTED_TOOLTIP: &str = "Can't export. The video is too long.";

/// GIF export resolutions matching CapCut 10.0 exact 3-item list (`240P`, `320P [Pro]`, `640P [Pro]`,
/// `VECreator.dll` `GifExportViewModel` enum table `0x18ddaac20 = [240, 320, 640]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportGifResolution {
    P240,
    P320,
    P640,
}

impl ExportGifResolution {
    pub const ALL: [Self; 3] = [Self::P240, Self::P320, Self::P640];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::P240 => "240P",
            Self::P320 => "320P",
            Self::P640 => "640P",
        }
    }

    #[must_use]
    pub const fn short_edge(self) -> u32 {
        match self {
            Self::P240 => 240,
            Self::P320 => 320,
            Self::P640 => 640,
        }
    }

    /// Exact CapCut 10.0 GIF output frame rate (`10 fps`).
    #[must_use]
    pub const fn fps(self) -> u32 {
        CAPCUT_GIF_FPS
    }

    /// Exact CapCut 10.0 GIF adaptive palette color count (`256`).
    #[must_use]
    pub const fn max_colors(self) -> u32 {
        CAPCUT_GIF_MAX_COLORS
    }

    /// Computes exact CapCut 10.0 GIF `(width, height)` matching `VECreator.dll` `0x184634080`:
    /// truncates `short_edge * ar` (landscape) or `short_edge / ar` (portrait) toward zero via
    /// `cvttsd2si`, then rounds odd dimensions UP to even (`+1`), yielding exact CapCut sizes:
    /// - 16:9: `240P -> 426×240`, `320P -> 568×320`, `640P -> 1138×640`
    /// - 9:16: `240P -> 240×426`, `320P -> 320×568`, `640P -> 640×1138`
    /// - 1:1:  `240P -> 240×240`, `320P -> 320×320`, `640P -> 640×640`
    #[must_use]
    pub fn output_dimensions(self, aspect_ratio: f32) -> (u32, u32) {
        let ar = if aspect_ratio.is_finite() && aspect_ratio > 0.05 && aspect_ratio < 20.0 {
            f64::from(aspect_ratio)
        } else {
            16.0 / 9.0
        };
        let target = self.short_edge();
        let even_up = |v: u32| {
            let v = v.max(2);
            if v % 2 != 0 { v + 1 } else { v }
        };
        if (ar - 1.0).abs() < 1e-4 {
            let s = even_up(target);
            return (s, s);
        }
        let (raw_w, raw_h) = if ar > 1.0 {
            (((f64::from(target) * ar).trunc() as u32), target)
        } else {
            (target, ((f64::from(target) / ar).trunc() as u32))
        };
        (even_up(raw_w), even_up(raw_h))
    }

    /// Estimated GIF byte rate (bytes/sec) at CapCut 10.0's exact `10 fps` and `(w, h)` dimensions,
    /// scaling cleanly with resolution (`240P < 320P < 640P`) and aspect ratio.
    #[must_use]
    pub fn estimated_bytes_per_sec(self, aspect_ratio: f32) -> f64 {
        let (w, h) = self.output_dimensions(aspect_ratio);
        f64::from(w) * f64::from(h) * f64::from(CAPCUT_GIF_FPS) * 0.35
    }

    #[must_use]
    pub const fn is_pro(self) -> bool {
        matches!(self, Self::P320 | Self::P640)
    }
}

/// Exact CapCut 10.0 `ExportUtils::canExportGif` (`VECreator.dll` `0x184638980`):
/// returns `true` strictly when timeline duration is under `600.0` seconds (10 minutes).
#[must_use]
pub fn timeline_supports_gif_export(duration_secs: f64) -> bool {
    let dur_us = (duration_secs.max(0.0) * 1_000_000.0).round() as u64;
    dur_us < (CAPCUT_GIF_MAX_DURATION_SECS as u64) * 1_000_000
}

/// Caption export formats matching CapCut 10.0 (`SRT`, `TXT`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportCaptionFormat {
    Srt,
    Txt,
}

impl ExportCaptionFormat {
    pub const ALL: [Self; 2] = [Self::Srt, Self::Txt];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Srt => "SRT",
            Self::Txt => "TXT",
        }
    }

    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Srt => "srt",
            Self::Txt => "txt",
        }
    }
}

/// Export modal lifecycle stages matching CapCut `ExportUIStage` (`HOME`, `COMPILING`, `FINISH`).
#[derive(Debug, Clone, PartialEq)]
pub enum ExportUiStage {
    Home,
    Compiling {
        progress: f32,
        elapsed_secs: f64,
        stage_label: String,
    },
    Finished {
        exported_paths: Vec<PathBuf>,
        total_bytes: u64,
        elapsed_secs: f64,
        error: Option<String>,
    },
}

/// Which dropdown combo is currently expanded inside the Export modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportOpenCombo {
    Resolution,
    Bitrate,
    Codec,
    Format,
    FrameRate,
    AudioFormat,
    GifResolution,
    CaptionFormat,
    TikTokVisibility,
    YouTubeVisibility,
}

/// Complete user-configurable settings inside the CapCut 10.0 Export modal.
#[derive(Debug, Clone)]
pub struct ExportSettings {
    pub timeline_name: String,
    pub title: String,
    pub export_dir: String,
    pub video_enabled: bool,
    pub video_expanded: bool,
    pub remove_watermark: bool,
    pub resolution: ExportResolution,
    pub bitrate_mode: ExportBitrateMode,
    pub custom_bitrate_kbps: u32,
    pub custom_bitrate_text: String,
    pub custom_bitrate_user_modified: bool,
    pub custom_vbr: bool,
    pub codec: ExportVideoCodec,
    pub format: ExportVideoFormat,
    pub frame_rate: ExportFrameRate,
    pub color_space: String,
    pub sync_to_space: bool,
    pub audio_enabled: bool,
    pub audio_expanded: bool,
    pub audio_format: ExportAudioFormat,
    pub gif_enabled: bool,
    pub gif_expanded: bool,
    pub gif_resolution: ExportGifResolution,
    pub captions_enabled: bool,
    pub captions_expanded: bool,
    pub caption_format: ExportCaptionFormat,
    pub copyright_check: bool,
    pub project_resolution: ExportResolution,
    pub project_fps: ExportFrameRate,
    pub canvas_aspect_ratio: f32,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            timeline_name: "Timeline 01".to_owned(),
            title: "Export".to_owned(),
            export_dir: default_export_directory(),
            video_enabled: true,
            video_expanded: true,
            remove_watermark: true,
            resolution: ExportResolution::P1080,
            bitrate_mode: ExportBitrateMode::Recommended,
            custom_bitrate_kbps: 12_000,
            custom_bitrate_text: "12000".to_owned(),
            custom_bitrate_user_modified: false,
            // CapCut 10.0 `ExportVideoOptionsPanelModel::isVBR` (`VECreator.dll` `0x1846f7ad9`):
            // `"vbr"` setting defaults to `true` (`VBR (Variable Bit Rate)`) on Windows.
            custom_vbr: true,
            codec: ExportVideoCodec::H264,
            format: ExportVideoFormat::Mp4,
            frame_rate: ExportFrameRate::Fps30,
            color_space: "Rec. 709 SDR".to_owned(),
            sync_to_space: true,
            audio_enabled: false,
            audio_expanded: true,
            audio_format: ExportAudioFormat::Mp3,
            gif_enabled: false,
            gif_expanded: true,
            gif_resolution: ExportGifResolution::P240,
            captions_enabled: false,
            captions_expanded: true,
            caption_format: ExportCaptionFormat::Srt,
            copyright_check: false,
            project_resolution: ExportResolution::P1080,
            project_fps: ExportFrameRate::Fps30,
            canvas_aspect_ratio: 16.0 / 9.0,
        }
    }
}

impl ExportSettings {
    /// Exact CapCut 10.0 maximum allowed custom bitrate in Kbps for the current `(resolution, codec)`.
    #[must_use]
    pub const fn max_bitrate_kbps(&self) -> u32 {
        self.resolution.max_bitrate_kbps_for_codec(self.codec)
    }

    #[must_use]
    pub fn enabled_output_count(&self) -> usize {
        usize::from(self.video_enabled)
            + usize::from(self.audio_enabled)
            + usize::from(self.gif_enabled)
            + usize::from(self.captions_enabled)
    }

    #[must_use]
    pub fn any_output_enabled(&self) -> bool {
        self.enabled_output_count() > 0
    }

    /// Matches CapCut 10.0 `ExportFileSelectorPanel.qml:15` (`exportWithDir`):
    /// when multiple outputs are enabled (e.g. Video + Audio/GIF/Captions), CapCut exports into
    /// a `<export_dir>/<title>` folder and omits the `.mp4`/`.mov` suffix in `Export to`.
    #[must_use]
    pub fn export_with_dir(&self) -> bool {
        self.enabled_output_count() > 1
    }

    /// Primary output extension used in the `Export to` path preview when a single output is active.
    #[must_use]
    pub const fn primary_extension(&self) -> &'static str {
        if self.video_enabled {
            self.codec.effective_format(self.format).extension()
        } else if self.audio_enabled {
            self.audio_format.extension()
        } else if self.gif_enabled {
            "gif"
        } else if self.captions_enabled {
            self.caption_format.extension()
        } else {
            self.codec.effective_format(self.format).extension()
        }
    }

    /// Full target path (`<dir>/<title>.<ext>` for single output, or `<dir>/<title>` folder when
    /// multiple outputs are checked — exact `ExportFileSelectorPanel.qml:15`).
    #[must_use]
    pub fn primary_output_path(&self) -> PathBuf {
        if self.export_with_dir() {
            PathBuf::from(&self.export_dir).join(clean_export_title_on_blur(&self.title))
        } else {
            resolve_output_file_path(&self.export_dir, &self.title, self.primary_extension())
        }
    }

    /// Forward-slash display path matching CapCut Desktop Windows `ExportFileSelectorPanel.qml:15`
    /// (`C:/Users/.../<title>.<ext>`).
    #[must_use]
    pub fn display_export_path(&self) -> String {
        self.primary_output_path()
            .to_string_lossy()
            .replace('\\', "/")
    }
}

/// Immutable timeline clip snapshot passed to the background FFmpeg export thread.
#[derive(Debug, Clone)]
pub struct ExportClipItem {
    pub path: PathBuf,
    pub kind: MediaAssetKind,
    pub track_index: usize,
    pub start_secs: f64,
    pub trim_in_secs: f64,
    pub duration_secs: f64,
    pub volume_linear: f32,
    pub include_video: bool,
    pub include_audio: bool,
    pub transform: VideoTransform,
    pub mirror_h: bool,
    pub source_w: u32,
    pub source_h: u32,
}

/// Per-clip CapCut 10.0 `Video > Basic` rendering effects captured into `ExportTimelineSnapshot`
/// so Export output matches the live Player (Blend modes & opacity, Crop, Canvas backgrounds,
/// Relight color balance, AI movement, and inline FFmpeg fallbacks when cache is not warm yet).
#[derive(Debug, Clone)]
pub struct ExportClipBasicFx {
    pub blend_mode: VideoBlendMode,
    pub blend_opacity: f32,
    pub crop: ClipCropRect,
    pub canvas_enabled: bool,
    pub canvas_mode_idx: usize,
    pub canvas_blur_idx: usize,
    pub canvas_color_rgb: [u8; 3],
    pub canvas_pattern_idx: usize,
    pub canvas_brand_image_path: Option<PathBuf>,
    pub relight_color_balance: Option<(f32, f32, f32, f32)>,
    pub ai_movement_preset_idx: usize,
    pub ai_movement_scale: f32,
    pub ai_movement_distance: f32,
    pub inline_vf_filters: Vec<String>,
    pub inline_af_filters: Vec<String>,
    /// Clip playback speed multiplier (`0.1..=100.0`, default `1.0`).
    pub speed_rate: f32,
    /// CapCut `SoundSpeedChangeSettingSubView.qml` `Change audio pitch` toggle (`false` preserves
    /// pitch via `atempo`; `true` shifts pitch proportionally via `asetrate` + `aresample`).
    pub change_audio_pitch: bool,
    /// Active CapCut 10.0 `Audio > Voice changer` (Voice filters / Voice characters /
    /// Speech to song) FFmpeg filter chain compiled for 48 kHz Video export.
    pub voice_changer_af_48k: Option<String>,
    /// Active CapCut 10.0 `Audio > Voice changer` FFmpeg filter chain compiled for
    /// 44.1 kHz standalone Audio export.
    pub voice_changer_af_44k: Option<String>,
    /// Pre-rendered neural `Enhance voice` (`Kim_Vocal_2 + GTCRN`) 48 kHz WAV cache when ready
    /// on disk, ensuring Export audio matches live Timeline playback 1:1.
    pub enhanced_audio_path: Option<PathBuf>,
    /// Reusable raw grayscale alpha mask stream (`rmask_<base_sig>.gray`, `mask_w`, `mask_h`,
    /// `fps`) attached for `Auto removal` video overlays / Canvas backdrops so Export preserves
    /// true alpha transparency via FFmpeg `alphamerge`.
    pub auto_removal_mask: Option<(PathBuf, u32, u32, f32)>,
    /// Fixed source timestamp in seconds when this segment is a `Freeze` still-frame segment.
    pub frozen_frame_secs: Option<f64>,
    /// Inline FFmpeg `reverse`/`areverse` fallback when clip is reversed without a pre-cached
    /// reversed `.mp4` on disk (cached reversed clips substitute the reversed file directly).
    pub reversed: bool,
    /// `true` when this clip is a CapCut `10.2.0.4372` Sticker overlay (uses `42%` short-side
    /// `Scale = 100%` sizing + half-extent `Position X/Y` matching the live Player 1:1).
    pub is_sticker: bool,
    /// Timeline canvas dimensions `(canvas_w, canvas_h)` used for exact Sticker half-extent X/Y.
    pub sticker_canvas_dims: (f32, f32),
    /// Optional cached raw RGBA loop stream `(path, w, h, fps)` for multi-frame `.awebp` stickers.
    pub sticker_anim_raw: Option<(PathBuf, u32, u32, f32)>,
    /// Active Sticker `In` animation `(preset_id, duration_secs)`.
    pub sticker_in_anim: Option<(String, f32)>,
    /// Active Sticker `Out` animation `(preset_id, duration_secs)`.
    pub sticker_out_anim: Option<(String, f32)>,
    /// Active Sticker `Loop` animation `(preset_id, speed_secs)`.
    pub sticker_loop_anim: Option<(String, f32)>,
    /// Content hash of a parametric `ClipShapeSpec` (invalidates silent pre-export cache on shape edits).
    pub shape_content_hash: Option<u64>,
    /// Logical `(width_px, height_px)` of a `ClipShapeSpec` in project canvas pixels (`ContourVectorView` 1:1).
    pub shape_size_px: Option<(f32, f32)>,
    /// Exact canvas-pixel draw footprint `[draw_w_px, draw_h_px]` of the rendered Shape PNG
    /// (unified across closed shapes + outward stroke/shadow AND arbitrary-angle 2D `Line`/`Arrow`).
    pub shape_canvas_draw_dims: Option<[f32; 2]>,
}

impl Default for ExportClipBasicFx {
    fn default() -> Self {
        Self {
            blend_mode: VideoBlendMode::Default,
            blend_opacity: 1.0,
            crop: ClipCropRect::default(),
            canvas_enabled: false,
            canvas_mode_idx: 0,
            canvas_blur_idx: 0,
            canvas_color_rgb: [0x00, 0x00, 0x00],
            canvas_pattern_idx: 0,
            canvas_brand_image_path: None,
            relight_color_balance: None,
            ai_movement_preset_idx: 0,
            ai_movement_scale: 0.0,
            ai_movement_distance: 0.0,
            inline_vf_filters: Vec::new(),
            inline_af_filters: Vec::new(),
            speed_rate: 1.0,
            change_audio_pitch: false,
            voice_changer_af_48k: None,
            voice_changer_af_44k: None,
            enhanced_audio_path: None,
            auto_removal_mask: None,
            frozen_frame_secs: None,
            reversed: false,
            is_sticker: false,
            sticker_canvas_dims: (1920.0, 1080.0),
            sticker_anim_raw: None,
            sticker_in_anim: None,
            sticker_out_anim: None,
            sticker_loop_anim: None,
            shape_content_hash: None,
            shape_size_px: None,
            shape_canvas_draw_dims: None,
        }
    }
}

/// Immutable project snapshot captured at Export start.
#[derive(Debug, Clone)]
pub struct ExportTimelineSnapshot {
    pub clips: Vec<ExportClipItem>,
    pub clip_basic_fx: Vec<ExportClipBasicFx>,
    pub total_duration_secs: f64,
    pub canvas_aspect_ratio: f32,
}

/// Messages streamed from the background FFmpeg export worker to the UI thread.
enum ExportWorkerEvent {
    Progress {
        progress: f32,
        elapsed_secs: f64,
        stage_label: String,
    },
    Finished {
        exported_paths: Vec<PathBuf>,
        total_bytes: u64,
        elapsed_secs: f64,
        error: Option<String>,
    },
}

/// Persistent modal state owned by `EditorUiState`.
pub struct ExportDialogState {
    pub open: bool,
    pub stage: ExportUiStage,
    pub project_title: String,
    pub settings: ExportSettings,
    pub open_combo: Option<ExportOpenCombo>,
    pub cover_selector: CoverSelectorState,
    pub cover_time_secs: f64,
    pub custom_cover_path: Option<String>,
    pub cover_texture: Option<egui::TextureHandle>,
    pub finish_share: ExportFinishShareState,
    /// Persistent CapCut 10.0 `TTMusicDetectViewModel` (`Check copyright?`) runtime state shared
    /// across Export Home and Export Finish TikTok Share (`ExportPageTTMusicDetectEntry.qml`).
    pub copyright_check: CopyrightCheckState,
    /// Matches CapCut 10.0 `ExportAudioOptionsPanelModel::enableAudioExport`
    /// (`VECreator.dll` `0x18463d860`): `true` only when the timeline contains at least one
    /// unmuted, non-zero-volume audio clip or video clip with an audio stream.
    pub audio_export_available: bool,
    /// Matches CapCut 10.0 `GifExportViewModel` (`VECreator.dll` `0x184c4dbcd` -> `0x184638980`):
    /// `true` only when timeline duration is strictly under `600.0` seconds (10 minutes).
    pub gif_export_available: bool,
    /// Matches CapCut 10.0 `ExportSubtitleOptionsPanelModel::allowToExportSubtitles`
    /// (`VECreator.dll` `0x184718013` + `export_captions_qml.qml:23-26`):
    /// `true` only when the timeline contains at least one visible, non-empty caption clip.
    pub captions_export_available: bool,
    /// Optional clip ID filter set by Timeline `"Export selected clips"` (normalized to `t = 0.0`).
    /// Cleared to `None` whenever exporting the full project.
    pub selected_clip_ids: Option<Vec<u64>>,
    persisted_prefs: ExportPersistedPrefs,
    prefs_loaded: bool,
    resolution_user_modified: bool,
    frame_rate_user_modified: bool,
    title_user_modified: bool,
    last_export_duration_secs: f64,
    pre_render: fast_pipeline::ExportPreRenderManager,
    cover_rx: Option<mpsc::Receiver<egui::ColorImage>>,
    folder_rx: Option<mpsc::Receiver<String>>,
    worker_rx: Option<mpsc::Receiver<ExportWorkerEvent>>,
    cancel_flag: Option<Arc<AtomicBool>>,
    started_at: Option<Instant>,
}

impl Default for ExportDialogState {
    fn default() -> Self {
        Self {
            open: false,
            stage: ExportUiStage::Home,
            project_title: String::new(),
            settings: ExportSettings::default(),
            open_combo: None,
            cover_selector: CoverSelectorState::default(),
            cover_time_secs: 0.0,
            custom_cover_path: None,
            cover_texture: None,
            finish_share: ExportFinishShareState::default(),
            copyright_check: CopyrightCheckState::default(),
            audio_export_available: true,
            gif_export_available: true,
            captions_export_available: true,
            selected_clip_ids: None,
            persisted_prefs: ExportPersistedPrefs::default(),
            prefs_loaded: false,
            resolution_user_modified: false,
            frame_rate_user_modified: false,
            title_user_modified: false,
            last_export_duration_secs: 0.0,
            pre_render: fast_pipeline::ExportPreRenderManager::default(),
            cover_rx: None,
            folder_rx: None,
            worker_rx: None,
            cancel_flag: None,
            started_at: None,
        }
    }
}

impl ExportDialogState {
    /// Persists all CapCut 10.1 export settings immediately to `export_settings.ini` and marks
    /// the background pre-render dirty so stale temp outputs are discarded cleanly.
    pub fn persist_current_prefs(&mut self) {
        sync_prefs_from_settings(
            &mut self.persisted_prefs,
            &self.settings,
            self.resolution_user_modified,
            self.frame_rate_user_modified,
            self.audio_export_available,
            self.gif_export_available,
            self.captions_export_available,
        );
        self.pre_render.mark_settings_dirty();
        #[cfg(not(test))]
        if let Some(cfg_path) = prefs_store::export_prefs_config_path() {
            save_export_prefs_to_ini(&cfg_path, &self.persisted_prefs);
        }
    }

    /// Initializes and opens the Export modal from the current `EditorWorkspaceState`.
    /// If a background export (`Back to home`) is still compiling, brings it back cleanly.
    pub fn open_for_project(&mut self, state: &EditorWorkspaceState) {
        if matches!(self.stage, ExportUiStage::Compiling { .. }) && self.worker_rx.is_some() {
            self.open = true;
            return;
        }
        #[cfg(not(test))]
        {
            fast_pipeline::warm_hw_encoder_probe_async();
            fast_pipeline::cleanup_stale_pre_render_temps();
        }
        self.pre_render.cancel_and_clear();

        let proj_res = ExportResolution::from_project_label(&state.details.resolution);
        let aspect = resolve_project_aspect_ratio(state);
        let sanitized_name = sanitize_export_title(&state.details.name);
        let base_title = if sanitized_name.is_empty() {
            "Export".to_owned()
        } else {
            sanitized_name
        };
        self.project_title = base_title;
        self.title_user_modified = false;
        self.settings.timeline_name = "Timeline 01".to_owned();
        self.settings.color_space = normalize_color_space_label(&state.details.color_space);
        self.settings.canvas_aspect_ratio = aspect;

        // CapCut 10.1 track-availability guards (without overwriting user's saved preferences).
        self.audio_export_available = timeline_has_audible_audio(state);
        self.gif_export_available = timeline_supports_gif_export(state.timeline_duration_secs());
        self.captions_export_available = timeline_has_exportable_captions(state);

        // Load full persisted CapCut 10.1 preferences (`[Export]`, `[AudioExport]`,
        // `[SubtitleExport]`, `[Watermark]`, `[AutoBackUp]`) once per session from disk.
        if !self.prefs_loaded {
            self.prefs_loaded = true;
            #[cfg(not(test))]
            if let Some(cfg_path) = prefs_store::export_prefs_config_path() {
                self.persisted_prefs = load_export_prefs_from_ini(&cfg_path);
                if self.persisted_prefs.resolution.is_some() {
                    self.resolution_user_modified = true;
                }
                if self.persisted_prefs.frame_rate.is_some() {
                    self.frame_rate_user_modified = true;
                }
            }
        }
        // In hermetic unit tests (where disk INI is skipped), honor direct struct mutations
        // on `self.settings.*` before reopening so availability/fps guards still apply cleanly.
        #[cfg(test)]
        sync_prefs_from_settings(
            &mut self.persisted_prefs,
            &self.settings,
            self.resolution_user_modified,
            self.frame_rate_user_modified,
            true,
            true,
            true,
        );

        apply_persisted_prefs_on_open(
            &mut self.settings,
            &self.persisted_prefs,
            proj_res,
            &state.details.frame_rate,
            self.audio_export_available,
            self.gif_export_available,
            self.captions_export_available,
        );

        self.settings.title = deduplicate_export_title_for_settings(
            &self.settings.export_dir,
            &self.project_title,
            &self.settings,
        );
        self.stage = ExportUiStage::Home;
        self.open_combo = None;
        self.cover_selector.close();
        self.finish_share.reset_for_new_export(&self.settings.title);
        self.copyright_check.reset();
        self.settings.copyright_check = false;
        self.cover_time_secs = match state.project_cover.as_ref().map(|c| &c.source) {
            Some(::timeline::CoverSourceKind::VideoFrame { time_secs }) => {
                time_secs.clamp(0.0, state.timeline_duration_secs())
            }
            _ => state
                .timeline_playhead_secs
                .clamp(0.0, state.timeline_duration_secs()),
        };
        self.custom_cover_path = state
            .project_cover
            .as_ref()
            .and_then(|c| c.rendered_cover_path.clone())
            .filter(|p| Path::new(p).is_file());
        self.cover_texture = None;
        self.cover_rx = None;
        self.selected_clip_ids = None;
        self.open = true;
    }

    /// Initializes and opens the Export modal scoped strictly to `clip_ids` (`Export selected clips`).
    pub fn open_for_selected_clips(&mut self, state: &EditorWorkspaceState, clip_ids: &[u64]) {
        self.open_for_project(state);
        let valid: Vec<u64> = clip_ids
            .iter()
            .copied()
            .filter(|id| state.timeline_clips.iter().any(|c| c.id == *id))
            .collect();
        if valid.is_empty() {
            return;
        }
        let snap = build_timeline_export_snapshot_for_clips(state, Some(&valid));
        self.selected_clip_ids = Some(valid.clone());
        self.gif_export_available = timeline_supports_gif_export(snap.total_duration_secs);
        if !self.gif_export_available {
            self.settings.gif_enabled = false;
        }
        self.audio_export_available = snap.clips.iter().any(|c| c.include_audio);
        if !self.audio_export_available {
            self.settings.audio_enabled = false;
        }
        if let Some(lead) = state.timeline_clips.iter().find(|c| c.id == valid[0]) {
            if let Some(asset) = state.media_by_id(lead.media_id) {
                let stem = Path::new(&asset.file_name)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or(&asset.file_name);
                let clean = sanitize_export_title(stem);
                if !clean.is_empty() {
                    self.project_title = clean;
                    self.settings.title = deduplicate_export_title_for_settings(
                        &self.settings.export_dir,
                        &self.project_title,
                        &self.settings,
                    );
                }
            }
            self.cover_time_secs = lead.start_secs.clamp(0.0, state.timeline_duration_secs());
        }
    }

    /// Refreshes automatic filename deduplication (`1215` -> `1215(1)`) against the active output
    /// format (`.mov` / `.mp4` / folder) whenever the user has not manually renamed `Name`.
    pub fn refresh_auto_title_dedup(&mut self) {
        if self.title_user_modified || self.project_title.trim().is_empty() {
            return;
        }
        self.settings.title = deduplicate_export_title_for_settings(
            &self.settings.export_dir,
            &self.project_title,
            &self.settings,
        );
    }

    /// Hides the Export modal (`Back to home` on `ExportCompileBottom.qml`) while keeping any
    /// active FFmpeg worker running in the background (and pausing any finish preview audio).
    pub fn hide_to_background(&mut self) {
        self.finish_share.stop_all_playback();
        self.open = false;
        self.open_combo = None;
        self.cover_selector.close();
    }

    /// Returns `true` when an FFmpeg export is actively running in the background.
    #[must_use]
    pub fn is_compiling_in_background(&self) -> bool {
        !self.open && matches!(self.stage, ExportUiStage::Compiling { .. })
    }

    /// Polls background FFmpeg export completion while the modal is hidden (`Back to home`).
    pub fn poll_background_completion(&mut self, ctx: &egui::Context) -> Option<String> {
        if self.open || self.worker_rx.is_none() {
            return None;
        }
        let was_compiling = matches!(self.stage, ExportUiStage::Compiling { .. });
        self.poll_async(ctx);
        if was_compiling {
            if let ExportUiStage::Finished { ref error, .. } = self.stage {
                return Some(if let Some(err) = error {
                    format!("Export failed: {err}")
                } else {
                    format!("Exported {} successfully", self.settings.title)
                });
            }
        }
        None
    }

    /// Cancels any active FFmpeg child process and closes the Export dialog cleanly.
    pub fn cancel_and_close(&mut self) {
        if let Some(flag) = self.cancel_flag.take() {
            flag.store(true, Ordering::SeqCst);
        }
        self.pre_render.cancel_and_clear();
        self.finish_share.stop_all_playback();
        self.finish_share.cancel_smart_crop();
        self.copyright_check.reset();
        self.settings.copyright_check = false;
        self.finish_share.tiktok_copyright_check = false;
        self.worker_rx = None;
        self.started_at = None;
        self.open_combo = None;
        self.cover_selector.close();
        self.open = false;
        self.stage = ExportUiStage::Home;
    }

    fn poll_async(&mut self, ctx: &egui::Context) {
        self.finish_share.poll_smart_crop(ctx);
        self.finish_share.poll_playback(ctx);
        self.copyright_check.poll(ctx);
        let cp_checked = self.copyright_check.status.is_switch_checked();
        self.settings.copyright_check = cp_checked;
        self.finish_share.tiktok_copyright_check = cp_checked;
        if let Some(ref rx) = self.folder_rx {
            if let Ok(picked) = rx.try_recv() {
                if !picked.trim().is_empty() {
                    self.settings.export_dir = picked.replace('\\', "/");
                    self.persist_current_prefs();
                    let base = if !self.project_title.is_empty()
                        && self.settings.title.starts_with(&self.project_title)
                    {
                        self.project_title.clone()
                    } else {
                        self.settings.title.clone()
                    };
                    self.settings.title = deduplicate_export_title_for_settings(
                        &self.settings.export_dir,
                        &base,
                        &self.settings,
                    );
                }
                self.folder_rx = None;
            }
        }
        if let Some(ref rx) = self.cover_rx {
            if let Ok(img) = rx.try_recv() {
                let tex = ctx.load_texture(
                    "ed_export_cover_custom",
                    img,
                    egui::TextureOptions::LINEAR,
                );
                self.cover_texture = Some(tex);
                self.cover_rx = None;
            }
        }
        let mut finished_worker = false;
        if let Some(ref rx) = self.worker_rx {
            while let Ok(ev) = rx.try_recv() {
                match ev {
                    ExportWorkerEvent::Progress {
                        progress,
                        elapsed_secs,
                        stage_label,
                    } => {
                        self.stage = ExportUiStage::Compiling {
                            progress: progress.clamp(0.0, 1.0),
                            elapsed_secs,
                            stage_label,
                        };
                    }
                    ExportWorkerEvent::Finished {
                        exported_paths,
                        total_bytes,
                        elapsed_secs,
                        error,
                    } => {
                        if error.is_none() && self.settings.video_enabled {
                            if let Some(first_video) = exported_paths.first() {
                                let dims = resolve_output_dimensions(
                                    self.settings.resolution.short_edge(),
                                    self.settings.canvas_aspect_ratio,
                                );
                                self.finish_share.ensure_finish_media_initialized(
                                    first_video,
                                    dims,
                                    self.settings.frame_rate.nominal_fps() as f32,
                                    self.settings.canvas_aspect_ratio,
                                    self.last_export_duration_secs,
                                    self.open,
                                    ctx.clone(),
                                );
                            }
                        }
                        self.stage = ExportUiStage::Finished {
                            exported_paths,
                            total_bytes,
                            elapsed_secs,
                            error,
                        };
                        finished_worker = true;
                    }
                }
            }
        }
        if finished_worker {
            self.worker_rx = None;
            self.cancel_flag = None;
            self.started_at = None;
        }
        if matches!(self.stage, ExportUiStage::Compiling { .. }) {
            if let Some(started) = self.started_at {
                if let ExportUiStage::Compiling {
                    ref mut elapsed_secs,
                    ..
                } = self.stage
                {
                    *elapsed_secs = started.elapsed().as_secs_f64();
                }
            }
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }
}

fn normalize_color_space_label(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("SDR - Rec.709")
        || trimmed.eq_ignore_ascii_case("Rec.709")
        || trimmed.eq_ignore_ascii_case("Rec.709 SDR")
    {
        "Rec. 709 SDR".to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// Sanitizes an export title matching CapCut `ExportFileSelectorPanel.qml:104-131`
/// (removes illegal Windows filename characters and caps length to 50 chars).
#[must_use]
pub fn sanitize_export_title(raw: &str) -> String {
    raw.chars()
        .filter(|&c| {
            !matches!(
                c,
                '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\n' | '\r'
            )
        })
        .take(50)
        .collect::<String>()
}

/// Removes trailing dots on focus loss (Windows filename safety from `ExportFileSelectorPanel.qml:119-130`).
#[must_use]
pub fn clean_export_title_on_blur(raw: &str) -> String {
    let cleaned = sanitize_export_title(raw)
        .trim_end_matches('.')
        .trim()
        .to_owned();
    if cleaned.is_empty() {
        "Export".to_owned()
    } else {
        cleaned
    }
}

/// Resolves `<export_dir>/<sanitized_title>.<ext>`.
#[must_use]
pub fn resolve_output_file_path(export_dir: &str, title: &str, ext: &str) -> PathBuf {
    let base = clean_export_title_on_blur(title);
    let file_name = format!("{base}.{ext}");
    PathBuf::from(export_dir).join(file_name)
}

/// Auto-deduplicates export filename matching CapCut 10.0 `ExportFileSelectorPanelModel`
/// (`VECreator.dll` `0x184742044..0x1847421d9`: loops `1..=3000` (`0xbb8`) appending `(N)`).
#[must_use]
pub fn deduplicate_export_title(export_dir: &str, base_title: &str, ext: &str) -> String {
    let base = clean_export_title_on_blur(base_title);
    if !resolve_output_file_path(export_dir, &base, ext).exists() {
        return base;
    }
    for n in 1..=3000_u32 {
        let suffix = format!("({n})");
        let max_prefix = 50_usize.saturating_sub(suffix.len());
        let prefix: String = base.chars().take(max_prefix).collect();
        let candidate = format!("{prefix}{suffix}");
        if !resolve_output_file_path(export_dir, &candidate, ext).exists() {
            return candidate;
        }
    }
    base
}

/// Auto-deduplicates export name against either the active single-file path (`<dir>/<name>.<ext>`)
/// or the multi-output subfolder (`<dir>/<name>` when `settings.export_with_dir()` is true),
/// matching CapCut 10.0 `ExportFileSelectorPanelModel` (`VECreator.dll` `0x184742a50..0x184742c99`).
#[must_use]
pub fn deduplicate_export_title_for_settings(
    export_dir: &str,
    base_title: &str,
    settings: &ExportSettings,
) -> String {
    if !settings.export_with_dir() {
        return deduplicate_export_title(export_dir, base_title, settings.primary_extension());
    }
    let base = clean_export_title_on_blur(base_title);
    let dir_root = Path::new(export_dir);
    if !dir_root.join(&base).exists() {
        return base;
    }
    for n in 1..=3000_u32 {
        let suffix = format!("({n})");
        let max_prefix = 50_usize.saturating_sub(suffix.len());
        let prefix: String = base.chars().take(max_prefix).collect();
        let candidate = format!("{prefix}{suffix}");
        if !dir_root.join(&candidate).exists() {
            return candidate;
        }
    }
    base
}

/// Default Windows user Videos folder (`C:/Users/<user>/Videos`), formatted with forward slashes.
#[must_use]
pub fn default_export_directory() -> String {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let videos = PathBuf::from(&profile).join("Videos");
        if videos.is_dir() {
            return videos.to_string_lossy().replace('\\', "/");
        }
        let desktop = PathBuf::from(&profile).join("Desktop");
        if desktop.is_dir() {
            return desktop.to_string_lossy().replace('\\', "/");
        }
        return profile.replace('\\', "/");
    }
    std::env::current_dir()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| ".".to_owned())
}

/// Resolves canvas aspect ratio from project details or the first visual clip on the Timeline.
#[must_use]
pub fn resolve_project_aspect_ratio(state: &EditorWorkspaceState) -> f32 {
    if let Some((w, h)) = state.details.aspect_ratio_dimensions() {
        if w > 0 && h > 0 {
            return (w as f32) / (h as f32);
        }
    }
    let ar = state.details.aspect_ratio.trim();
    if let Some((a, b)) = ar.split_once(':') {
        if let (Ok(aw), Ok(ah)) = (a.trim().parse::<f32>(), b.trim().parse::<f32>()) {
            if aw > 0.0 && ah > 0.0 {
                return aw / ah;
            }
        }
    }
    for clip in &state.timeline_clips {
        if let Some(asset) = state.media_by_id(clip.media_id) {
            if asset.width > 0 && asset.height > 0 {
                return (asset.width as f32) / (asset.height as f32);
            }
        }
    }
    16.0 / 9.0
}

/// Computes even-aligned `(width, height)` for a target `short_edge` and `aspect_ratio`,
/// matching CapCut 10.0 `ExportUtils::calcExportResolution` (`VECreator.dll` `0x18463416a`:
/// caps longest edge at `7680`px / 8K UHD while preserving aspect ratio).
#[must_use]
pub fn resolve_output_dimensions(short_edge: u32, aspect_ratio: f32) -> (u32, u32) {
    const MAX_EXPORT_EDGE: f32 = 7680.0;
    let ar = if aspect_ratio.is_finite() && aspect_ratio > 0.05 && aspect_ratio < 20.0 {
        aspect_ratio
    } else {
        16.0 / 9.0
    };
    let (mut w_f, mut h_f) = if ar >= 1.0 {
        ((short_edge as f32) * ar, short_edge as f32)
    } else {
        (short_edge as f32, (short_edge as f32) / ar)
    };
    let max_edge = w_f.max(h_f);
    if max_edge > MAX_EXPORT_EDGE {
        let scale = MAX_EXPORT_EDGE / max_edge;
        w_f *= scale;
        h_f *= scale;
    }
    let even = |v: u32| (v.max(2) + 1) & !1;
    (even(w_f.round() as u32), even(h_f.round() as u32))
}

/// Exact CapCut 10.0 `ExportVideoOptionsPanelModel::isVBR()` (`VECreator.dll` `0x1846f7940..0x1846f7ba5`):
/// preset modes (`Lower`, `Recommended`, `Higher`) always encode as VBR; `Custom` follows the user's
/// `CBR (Static Bit Rate)` / `VBR (Variable Bit Rate)` radio selection (defaulting to `true` / VBR).
#[must_use]
pub const fn effective_is_vbr(settings: &ExportSettings) -> bool {
    match settings.bitrate_mode {
        ExportBitrateMode::Custom => settings.custom_vbr,
        ExportBitrateMode::Lower | ExportBitrateMode::Recommended | ExportBitrateMode::Higher => {
            true
        }
    }
}

/// Computes the `Recommended` video bitrate in Kbps for the current `(resolution, codec, frame_rate)`,
/// matching CapCut 10.0 `ExportVideoOptionsPanelModel::calcBitrate` (`VECreator.dll` `0x1846f59ca..0x1846f5a99`).
#[must_use]
pub fn recommended_video_bitrate_kbps(settings: &ExportSettings) -> u32 {
    let [_, rec, _] = capcut_online_bitrate_mbps_triple(
        settings.resolution,
        settings.codec,
        settings.frame_rate,
    );
    let rle_mul = if settings.codec == ExportVideoCodec::Rle {
        3.5
    } else {
        1.0
    };
    ((rec * rle_mul * 1000.0).round() as u32).clamp(1_000, settings.max_bitrate_kbps())
}

/// Exact CapCut 10.0 `ExportCompileRightPanel` `Bitrate:` value formatter (`VECreator.dll`
/// `0x1846f4130..0x1846f41fc`): presets display `"Lower"` / `"Recommended"` / `"Higher"`, while
/// `Custom` displays `"{kbps}Kbps"` (no space, e.g. `"12000Kbps"`).
#[must_use]
pub fn format_capcut_compiling_bitrate(settings: &ExportSettings) -> String {
    if settings.bitrate_mode == ExportBitrateMode::Custom {
        format!("{}Kbps", effective_video_bitrate_kbps(settings))
    } else {
        settings.bitrate_mode.label().to_owned()
    }
}

/// Applies CapCut 10.0 `ExportVideoOptionsPanel.qml:365-371` `bitRateInput.cleanInput()`:
/// clamps `custom_bitrate_text` / `custom_bitrate_kbps` into `[1000, settings.max_bitrate_kbps()]`.
pub fn clean_custom_bitrate_input(settings: &mut ExportSettings) {
    let max_kbps = settings.max_bitrate_kbps();
    let parsed = settings.custom_bitrate_text.parse::<u32>().unwrap_or(0);
    let clamped = parsed.clamp(1_000, max_kbps);
    settings.custom_bitrate_kbps = clamped;
    settings.custom_bitrate_text = clamped.to_string();
}

/// Applies CapCut 10.0 `ExportVideoOptionsPanel.qml:405-416` `bitRateInput.onTextEdited`:
/// strips non-digits, immediately runs `cleanInput()` when `text.len() > 4`, and updates
/// `custom_bitrate_kbps` whenever the typed value is `>= 1000` (`VECreator.dll` `0x1846f7e80`).
pub fn apply_custom_bitrate_text_edit(settings: &mut ExportSettings) {
    settings.custom_bitrate_text.retain(|c| c.is_ascii_digit());
    settings.custom_bitrate_user_modified = true;
    if settings.custom_bitrate_text.len() > 4 {
        clean_custom_bitrate_input(settings);
    } else if let Ok(v) = settings.custom_bitrate_text.parse::<u32>() {
        if v >= 1_000 {
            settings.custom_bitrate_kbps = v.clamp(1_000, settings.max_bitrate_kbps());
        }
    }
}

/// Applies CapCut 10.0 `ExportVideoOptionsPanelModel::setBitrate` + `customBitrate()`
/// (`VECreator.dll` `0x1846f5860..0x1846f5b2d`, `0x1846f7be0`): when entering `Custom` for the first
/// time, initializes the custom Kbps box from the current `Recommended` bitrate (`calcBitrate()`);
/// otherwise clamps the existing custom Kbps to `[1000, max_bitrate_kbps()]`.
pub fn apply_on_bitrate_mode_selected(settings: &mut ExportSettings, mode: ExportBitrateMode) {
    settings.bitrate_mode = mode;
    if mode == ExportBitrateMode::Custom {
        let target = if settings.custom_bitrate_user_modified {
            settings
                .custom_bitrate_kbps
                .clamp(1_000, settings.max_bitrate_kbps())
        } else {
            recommended_video_bitrate_kbps(settings)
        };
        settings.custom_bitrate_kbps = target;
        settings.custom_bitrate_text = target.to_string();
    }
}

/// Applies CapCut 10.0 `ExportVideoOptionsPanelModel::setFrameRate` (`VECreator.dll` `0x1846f59ca`):
/// updates `frame_rate`, and when `custom_bitrate_user_modified == false`, refreshes untouched
/// Custom Kbps (`custom_bitrate_kbps` / `custom_bitrate_text`) from `calcBitrate()` for the new
/// `(resolution, codec, frame_rate)` while preserving any user-entered Custom Kbps.
pub fn apply_on_frame_rate_selected(settings: &mut ExportSettings, frame_rate: ExportFrameRate) {
    settings.frame_rate = frame_rate;
    if !settings.custom_bitrate_user_modified {
        let rec = recommended_video_bitrate_kbps(settings);
        settings.custom_bitrate_kbps = rec;
        settings.custom_bitrate_text = rec.to_string();
    }
}

/// Enforces CapCut 10.0 per-codec container locks & custom-bitrate clamping when the user selects
/// a codec in the `Codec` dropdown (`VECreator.dll` `0x1846fbe5b..0x1846fc276`, `0x1846342f0`):
/// - `AV1` forces `mp4` (`mov` disabled).
/// - `RLE` forces `mov` (`mp4` disabled).
/// - Clamps `custom_bitrate_kbps` to `[1000, max_bitrate_kbps(resolution, codec)]`.
pub fn apply_on_codec_selected(settings: &mut ExportSettings) {
    settings.format = settings.codec.effective_format(settings.format);
    let clamped = settings
        .custom_bitrate_kbps
        .clamp(1_000, settings.max_bitrate_kbps());
    if clamped != settings.custom_bitrate_kbps
        || (settings.bitrate_mode == ExportBitrateMode::Custom
            && settings.custom_bitrate_text.parse::<u32>().ok() != Some(clamped))
    {
        settings.custom_bitrate_kbps = clamped;
        settings.custom_bitrate_text = clamped.to_string();
    }
}

/// Enforces CapCut 10.0 resolution/codec/container/custom-bitrate compatibility rules when
/// switching resolution or initializing a project:
/// - `VECreator.dll` `0x1846f93a0`: selecting `8K` while `H.264` auto-switches `Codec` -> `HEVC`.
/// - `VECreator.dll` `0x1846fbe5b..0x1846fc276`: `AV1` requires `.mp4`, `RLE` requires `.mov`.
/// - `ExportVideoOptionsPanel.qml:365-379`: `bitRateInput.cleanInput()` clamps custom Kbps to
///   `[1000, max_bitrate_kbps(resolution, codec)]` whenever resolution changes.
pub fn apply_resolution_codec_guard(settings: &mut ExportSettings) {
    if settings.resolution == ExportResolution::K8 && settings.codec == ExportVideoCodec::H264 {
        settings.codec = ExportVideoCodec::Hevc;
    }
    apply_on_codec_selected(settings);
}

/// Exact CapCut 10.0 `OnlineBitRateManager` local fallback `[Lower, Recommended, Higher]` Mbps table
/// (`VECreator.dll` `0x1806c24cd..0x1806c371f`, used for `8K` and codecs absent from `export_bit_rate` such as `AV1`).
#[must_use]
fn capcut_local_bitrate_mbps_triple(
    resolution: ExportResolution,
    frame_rate: ExportFrameRate,
) -> [f64; 3] {
    let fps = frame_rate.nominal_fps();
    match resolution {
        ExportResolution::P480 => {
            if fps <= 25.5 {
                [1.5, 2.0, 4.0]
            } else if fps <= 31.0 {
                [2.0, 4.0, 6.0]
            } else if fps <= 51.0 {
                [3.5, 6.0, 8.0]
            } else {
                [4.0, 7.0, 9.0]
            }
        }
        ExportResolution::P720 => {
            if fps <= 25.5 {
                [5.0, 9.0, 12.0]
            } else if fps <= 31.0 {
                [6.0, 10.0, 12.0]
            } else if fps <= 51.0 {
                [8.0, 12.0, 15.0]
            } else {
                [10.0, 14.0, 16.0]
            }
        }
        ExportResolution::P1080 => {
            if fps <= 25.5 {
                [8.0, 10.0, 12.0]
            } else if fps <= 31.0 {
                [10.0, 12.0, 15.0]
            } else if fps <= 51.0 {
                [12.0, 16.0, 20.0]
            } else {
                [14.0, 18.0, 22.0]
            }
        }
        ExportResolution::K2 => {
            if fps <= 25.5 {
                [13.0, 18.0, 23.0]
            } else if fps <= 31.0 {
                [15.0, 20.0, 25.0]
            } else if fps <= 51.0 {
                [18.0, 25.0, 32.0]
            } else {
                [21.0, 28.0, 35.0]
            }
        }
        ExportResolution::K4 => {
            if fps <= 25.5 {
                [18.0, 22.0, 28.0]
            } else if fps <= 31.0 {
                [25.0, 30.0, 35.0]
            } else if fps <= 51.0 {
                [45.0, 48.0, 55.0]
            } else {
                [50.0, 55.0, 60.0]
            }
        }
        ExportResolution::K8 => {
            if fps <= 25.5 {
                [60.0, 72.0, 84.0]
            } else if fps <= 31.0 {
                [70.0, 82.0, 94.0]
            } else if fps <= 51.0 {
                [86.0, 100.0, 114.0]
            } else {
                [102.0, 120.0, 138.0]
            }
        }
    }
}

/// Exact CapCut 10.0 live `export_bit_rate` (`MMKV/settings_json` `use_codec: true`) Mbps triples
/// for `H.264` and `HEVC` across `480P`..`4K`, falling back to `VECreator.dll` local table for `8K` & `AV1`.
#[must_use]
fn capcut_online_bitrate_mbps_triple(
    resolution: ExportResolution,
    codec: ExportVideoCodec,
    frame_rate: ExportFrameRate,
) -> [f64; 3] {
    let fps = frame_rate.nominal_fps();
    let is_hevc = codec == ExportVideoCodec::Hevc;
    if !matches!(codec, ExportVideoCodec::H264 | ExportVideoCodec::Hevc)
        || resolution == ExportResolution::K8
    {
        return capcut_local_bitrate_mbps_triple(resolution, frame_rate);
    }
    let [low, rec_h264, high] = match resolution {
        ExportResolution::P480 => {
            if fps <= 25.5 {
                [1.2, 2.0, 4.0]
            } else if fps <= 31.0 {
                [1.6, 4.0, 6.0]
            } else if fps <= 51.0 {
                [2.8, 4.0, 8.0]
            } else {
                [3.2, 5.0, 9.0]
            }
        }
        ExportResolution::P720 => {
            if fps <= 25.5 {
                [4.0, 9.0, 12.0]
            } else if fps <= 31.0 {
                [4.8, 10.0, 12.0]
            } else if fps <= 51.0 {
                [6.4, 12.0, 15.0]
            } else {
                [8.0, 14.0, 16.0]
            }
        }
        ExportResolution::P1080 => {
            if fps <= 25.5 {
                [6.4, 11.0, 12.0]
            } else if fps <= 31.0 {
                [8.0, 12.0, 15.0]
            } else if fps <= 51.0 {
                [9.6, 16.0, 20.0]
            } else {
                [11.2, 18.0, 22.0]
            }
        }
        ExportResolution::K2 => {
            if fps <= 25.5 {
                [10.4, 16.0, 23.0]
            } else if fps <= 31.0 {
                [12.0, 18.0, 25.0]
            } else if fps <= 51.0 {
                [14.4, 25.0, 32.0]
            } else {
                [16.8, 26.0, 35.0]
            }
        }
        ExportResolution::K4 => {
            if fps <= 25.5 {
                [14.4, 24.0, 28.0]
            } else if fps <= 31.0 {
                [20.0, 28.0, 35.0]
            } else if fps <= 51.0 {
                [36.0, 48.0, 55.0]
            } else {
                [40.0, 50.0, 60.0]
            }
        }
        ExportResolution::K8 => unreachable!(),
    };
    // In CapCut `export_bit_rate`, `H265` keeps identical `Lower` & `Higher` Mbps and scales `Recommended` by `0.85`.
    let rec = if is_hevc { rec_h264 * 0.85 } else { rec_h264 };
    [low, rec, high]
}

/// Computes effective video target bitrate in kbps matching CapCut Desktop 10.0
/// `ExportUtils::calcBitRate` + `OnlineBitRateManager` (`MMKV/settings_json` `export_bit_rate` &
/// `VECreator.dll` `0x1806c24cd..0x1806c371f`).
#[must_use]
pub fn effective_video_bitrate_kbps(settings: &ExportSettings) -> u32 {
    let max_kbps = settings.max_bitrate_kbps();
    if settings.bitrate_mode == ExportBitrateMode::Custom {
        return settings.custom_bitrate_kbps.clamp(1_000, max_kbps);
    }
    let [low, rec, high] = capcut_online_bitrate_mbps_triple(
        settings.resolution,
        settings.codec,
        settings.frame_rate,
    );
    let base_mbps = match settings.bitrate_mode {
        ExportBitrateMode::Lower => low,
        ExportBitrateMode::Recommended => rec,
        ExportBitrateMode::Higher => high,
        ExportBitrateMode::Custom => rec,
    };
    let rle_mul = if settings.codec == ExportVideoCodec::Rle {
        3.5
    } else {
        1.0
    };
    ((base_mbps * rle_mul * 1000.0).round() as u32).clamp(1_000, max_kbps)
}

/// Estimates combined output byte size dynamically matching CapCut Desktop 10.0
/// `ExportUtils::calculatedExportClipsFileSize` (`VECreator.dll` `0x184634620..0x18463480a`):
/// - When VBR (`0x130(%r15) != 0`, i.e. `Lower`/`Recommended`/`Higher` or `Custom + VBR`):
///   `size_mb = (video_mbps + 0.25) * duration_secs * 0.125 * codec_size_factor`
///   with exact binary codec factors (`H.264 = 0.65`, `HEVC = 0.559` (`0x3f0f1aa0`), `AV1 = 0.4875`).
/// - When CBR (`0x130(%r15) == 0`, i.e. `Custom + CBR`):
///   skips `codec_size_factor` (`factor = 1.0`, full static bitrate fill).
#[must_use]
pub fn estimate_export_size_bytes(settings: &ExportSettings, duration_secs: f64) -> u64 {
    let dur = duration_secs.max(0.1);
    let mut bytes = 0.0_f64;
    if settings.video_enabled {
        let v_mbps = f64::from(effective_video_bitrate_kbps(settings)) / 1000.0;
        let codec_size_factor = if effective_is_vbr(settings) {
            match settings.codec {
                ExportVideoCodec::H264 => 0.65,
                ExportVideoCodec::Hevc => 0.559,
                ExportVideoCodec::Av1 => 0.4875,
                ExportVideoCodec::Rle => 1.0,
            }
        } else {
            1.0
        };
        let size_mb = (v_mbps + 0.25) * dur * 0.125 * codec_size_factor;
        // Scale by `1024 * 1024` so `format_file_size()` renders CapCut's exact decimal MB integer
        // (`53 MB` @ 53.6s 1080P H.264, `39 MB` @ 53.6s 1080P HEVC, `308 MB` @ 53.6s 8K HEVC).
        bytes += size_mb * (1024.0 * 1024.0);
    }
    if settings.audio_enabled {
        // Exact CapCut 10.0 `ExportUtils::calcFileSize` (`VECreator.dll` `0x184634d97..0x184634df1`):
        // `WAV` = `44100 * 16 * 2 / 8 * dur` (`176_400 B/s`), `MP3`/`AAC`/`FLAC` = `131_072 / 8 * dur` (`16_384 B/s`).
        bytes += settings.audio_format.estimated_bits_per_sec() / 8.0 * dur;
    }
    if settings.gif_enabled {
        bytes += settings
            .gif_resolution
            .estimated_bytes_per_sec(settings.canvas_aspect_ratio)
            * dur;
    }
    if settings.captions_enabled {
        bytes += 2048.0;
    }
    bytes.max(1024.0).round() as u64
}

/// Formats a byte count cleanly (`"20 MB"`, `"640 KB"`, `"1.24 GB"`).
#[must_use]
pub fn format_file_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        let mb = b / MB;
        if mb >= 10.0 {
            format!("{:.0} MB", mb.round())
        } else {
            format!("{mb:.1} MB")
        }
    } else {
        format!("{:.0} KB", (b / KB).max(1.0))
    }
}

/// Formats CapCut 10.0 footer export info (`"Duration: 21s | Size: about 20 MB"`).
#[must_use]
pub fn format_capcut_export_footer_info(duration_secs: f64, bytes: u64) -> String {
    let total = duration_secs.max(0.0).round() as u64;
    let dur_str = if total < 60 {
        format!("{total}s")
    } else if total < 3600 {
        let m = total / 60;
        let s = total % 60;
        if s == 0 {
            format!("{m}m")
        } else {
            format!("{m}m {s}s")
        }
    } else {
        let h = total / 3600;
        let m = (total % 3600) / 60;
        let s = total % 60;
        format!("{h}h {m}m {s}s")
    };
    format!("Duration: {dur_str} | Size: about {}", format_file_size(bytes))
}

/// Formats seconds as `HH:MM:SS` matching CapCut `ExportCompileBottom.qml` & `CCProRightListView.qml`.
#[must_use]
pub fn format_hms(secs: f64) -> String {
    let total = secs.max(0.0).floor() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

/// Formats seconds as `MM:SS` (or `HH:MM:SS` if `>= 1h`).
#[must_use]
pub fn format_duration_short(secs: f64) -> String {
    let total = secs.max(0.0).round() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// Captures an immutable snapshot of all active timeline clips ready for background FFmpeg export.
#[must_use]
pub fn build_timeline_export_snapshot(state: &EditorWorkspaceState) -> ExportTimelineSnapshot {
    build_timeline_export_snapshot_for_clips(state, None)
}

/// Captures an immutable snapshot of active timeline clips — either the entire timeline (`None`)
/// or strictly the selected clip IDs (`Some(ids)`, shifted cleanly so the earliest clip starts at `0.0s`).
#[must_use]
pub fn build_timeline_export_snapshot_for_clips(
    state: &EditorWorkspaceState,
    filter_clip_ids: Option<&[u64]>,
) -> ExportTimelineSnapshot {
    let mut entries: Vec<(ExportClipItem, ExportClipBasicFx)> = Vec::new();
    let mut min_start = f64::INFINITY;
    let mut max_end = 0.0_f64;
    let fx_cache_dir = crate::editor::video_basic_workers::video_basic_cache_dir();
    let export_color_match_ref: Option<(u64, ::timeline::ColorMatchFeature)> = state
        .color_match_reference_path
        .as_deref()
        .filter(|_| {
            state.timeline_clips.iter().any(|c| {
                !c.disabled
                    && c.quick_tools.color_match
                    && c.quick_tools.color_match_intensity > 0
            })
        })
        .and_then(|ref_path| {
            let p = Path::new(ref_path);
            let sig = crate::editor::video_basic_render::file_content_signature(p);
            media::decode_video_frame_at(p, 0.0, None).map(|frame| {
                (
                    sig,
                    ::timeline::extract_color_match_feature(
                        &frame.rgba,
                        frame.width as usize,
                        frame.height as usize,
                    ),
                )
            })
        });
    for clip in &state.timeline_clips {
        if let Some(allowed) = filter_clip_ids
            && !allowed.contains(&clip.id)
        {
            continue;
        }
        if clip.disabled {
            continue;
        }
        let Some(asset) = state.media_by_id(clip.media_id) else {
            continue;
        };
        let track_hidden = state.is_track_hidden(clip.track_index);
        let track_silenced = state.is_track_audio_silenced(clip.track_index);
        let is_visual = matches!(asset.kind, MediaAssetKind::Video | MediaAssetKind::Photo)
            && !clip.quick_tools.is_extracted_audio;
        let include_video = is_visual && !track_hidden;
        let has_clip_audio = match asset.kind {
            MediaAssetKind::Audio => true,
            MediaAssetKind::Video => !clip.quick_tools.audio_extracted,
            MediaAssetKind::Photo => false,
        };
        let volume_linear = clip.effective_waveform_gain_at(clip.start_secs);
        let include_audio = has_clip_audio && !track_silenced && volume_linear > 1e-4;
        if !include_video && !include_audio {
            continue;
        }
        let s = clip.start_secs.max(0.0);
        let d = clip.duration_secs().max(0.05);
        min_start = min_start.min(s);
        max_end = max_end.max(s + d);

        // Prefer content-addressed pre-processed `Video > Basic` FFmpeg cache when already built;
        // otherwise compute inline FFmpeg fallback filters so Export never drops an enabled effect.
        let is_photo = asset.kind == MediaAssetKind::Photo;
        let mut resolved_path = PathBuf::from(&asset.path);
        let mut auto_removal_mask: Option<(PathBuf, u32, u32, f32)> = None;
        let mut inline_vf_filters = Vec::new();
        if include_video {
            let mut used_cache = false;
            if clip.meta.basic_fx.custom_removal_enabled
                && clip.meta.basic_fx.custom_removal_applied
                && !clip.meta.basic_fx.custom_removal_strokes.is_empty()
            {
                let mask_sig = clip.custom_removal_mask_signature(&asset.path);
                if is_photo {
                    let png_path =
                        crate::editor::custom_removal_engine::custom_removal_photo_path(mask_sig);
                    if crate::editor::auto_removal_engine::has_valid_auto_removal_cache(&png_path) {
                        resolved_path = png_path;
                    }
                } else if let Some((meta, gray_path)) =
                    crate::editor::custom_removal_engine::load_valid_custom_removal_mask(
                        mask_sig,
                        Path::new(&asset.path),
                    )
                {
                    // Zero-reencode lossless Export: feed compact `.gray` mask directly into
                    // FFmpeg `alphamerge` over full-resolution original RGB (CapCut parity).
                    auto_removal_mask = Some((gray_path, meta.mask_w, meta.mask_h, meta.fps));
                }
            } else if clip.quick_tools.auto_removal {
                let stroke = state.current_remove_bg_stroke_style();
                let rmbg_sig = clip.auto_removal_signature(&asset.path, stroke);
                let rmbg_cached = crate::editor::auto_removal_engine::auto_removal_cache_path(
                    rmbg_sig, is_photo,
                );
                let has_lower_visual = state.timeline_clips.iter().any(|other| {
                    other.id != clip.id
                        && !other.disabled
                        && !state.is_track_hidden(other.track_index)
                        && other.track_index < clip.track_index
                        && other.start_secs < s + d
                        && other.end_secs() > s
                        && state.media_by_id(other.media_id).is_some_and(|oa| {
                            matches!(oa.kind, MediaAssetKind::Video | MediaAssetKind::Photo)
                                && !other.quick_tools.is_extracted_audio
                        })
                });
                let has_visible_canvas = clip.meta.basic_fx.canvas_enabled
                    && clip.meta.basic_fx.canvas_mode_idx > 0;
                let needs_overlay_alpha = !is_photo && (has_lower_visual || has_visible_canvas);
                if needs_overlay_alpha
                    && !stroke.is_active()
                    && let Some((meta, gray_path)) =
                        crate::editor::auto_removal_engine::load_valid_auto_removal_mask(
                            Path::new(&asset.path),
                        )
                {
                    // Use original un-premultiplied RGB + raw alpha mask `alphamerge` for zero-halo
                    // transparent overlays over lower tracks or Canvas backdrops (CapCut parity).
                    auto_removal_mask = Some((gray_path, meta.mask_w, meta.mask_h, meta.fps));
                } else if crate::editor::auto_removal_engine::has_valid_auto_removal_cache(
                    &rmbg_cached,
                ) {
                    resolved_path = rmbg_cached;
                } else if is_photo && Path::new(&asset.path).is_file() {
                    // Synchronously materialize CapCut 10.1 Photo BiRefNet cutout if Export
                    // starts before the background worker finished writing the PNG.
                    let cancel = std::sync::atomic::AtomicBool::new(false);
                    let spec = crate::editor::auto_removal_engine::AutoRemovalJobSpec {
                        source_path: PathBuf::from(&asset.path),
                        output_path: rmbg_cached.clone(),
                        is_photo: true,
                        src_width: asset.width,
                        src_height: asset.height,
                        src_fps: asset.fps,
                        duration_secs: asset.duration_secs.max(0.2),
                        feather: clip.quick_tools.auto_removal_feather,
                        expand: clip.quick_tools.auto_removal_expand,
                        stroke,
                        max_long_edge: ::timeline::AUTO_REMOVAL_OUTPUT_MAX_LONG_EDGE,
                    };
                    if let Ok(done) = crate::editor::auto_removal_engine::execute_auto_removal_job(
                        &spec,
                        &cancel,
                        |_| {},
                    ) && crate::editor::auto_removal_engine::has_valid_auto_removal_cache(&done)
                    {
                        resolved_path = done;
                    }
                }
            }
            if resolved_path == PathBuf::from(&asset.path)
                && let Some(sig) = clip.video_fx_processing_signature(&asset.path)
            {
                let ext = if is_photo { "png" } else { "mp4" };
                let cached = fx_cache_dir.join(format!("fx_{sig:016x}.{ext}"));
                if cached.is_file() && std::fs::metadata(&cached).is_ok_and(|m| m.len() > 256) {
                    resolved_path = cached;
                    used_cache = true;
                }
            }
            if !used_cache {
                let q = &clip.quick_tools;
                let fx = &clip.meta.basic_fx;
                let enhance_only = q.enhance_quality
                    && !(q.stabilize && !is_photo)
                    && !q.reduce_image_noise
                    && !(q.optical_flow && !is_photo)
                    && !(fx.remove_flickers_enabled && !is_photo)
                    && !(fx.motion_blur_enabled && !is_photo)
                    && !(fx.ai_remove_enabled && fx.ai_remove_applied && !fx.ai_remove_strokes.is_empty())
                    && !(fx.ai_expand_enabled && fx.ai_expand_applied)
                    && !(fx.ai_remix_enabled && fx.ai_remix_local_style.is_some());
                if enhance_only {
                    let eq_sig = clip.enhance_quality_signature(&asset.path);
                    let ext = if is_photo { "png" } else { "mp4" };
                    let eq_cached = fx_cache_dir.join(format!("eq_{eq_sig:016x}.{ext}"));
                    if eq_cached.is_file()
                        && std::fs::metadata(&eq_cached).is_ok_and(|m| m.len() > 256)
                    {
                        resolved_path = eq_cached;
                        used_cache = true;
                    }
                }
            }
            if !used_cache {
                let q = &clip.quick_tools;
                let fx = &clip.meta.basic_fx;
                if q.stabilize && !is_photo {
                    let motion_sig = clip.stabilize_motion_signature(&asset.path);
                    let trf_path = fx_cache_dir.join(format!("stab_motion_{motion_sig:016x}.trf"));
                    let stab_params = ::timeline::stabilize_level_params(q.stabilize_level);
                    if trf_path.is_file() {
                        let escaped = trf_path
                            .to_string_lossy()
                            .replace('\\', "/")
                            .replace(':', "\\:")
                            .replace('\'', "\\'");
                        inline_vf_filters.push(format!(
                            "vidstabtransform=input='{escaped}':smoothing={}:zoom={}:interpol=bicubic",
                            stab_params.vidstab_smoothing, stab_params.vidstab_zoom
                        ));
                    } else {
                        inline_vf_filters.push("deshake".to_owned());
                    }
                }
                if q.enhance_quality {
                    let params = ::timeline::enhance_quality_level_params(q.enhance_quality_level);
                    inline_vf_filters.push(if is_photo {
                        params.ffmpeg_vf_chain()
                    } else {
                        params.ffmpeg_fast_video_vf_chain()
                    });
                }
                if q.reduce_image_noise {
                    inline_vf_filters.push(
                        match q.reduce_image_noise_level {
                            VideoReduceNoiseLevel::Weak => "hqdn3d=3:2:5:4",
                            VideoReduceNoiseLevel::Strong => "hqdn3d=8:6:10:8",
                        }
                        .to_owned(),
                    );
                }
                if fx.remove_flickers_enabled && !is_photo {
                    let mode = if fx.remove_flickers_mode_idx == 1 { "gm" } else { "am" };
                    let size = match fx.remove_flickers_level_idx {
                        0 => 5,
                        2 => 15,
                        _ => 9,
                    };
                    inline_vf_filters.push(format!("deflicker=mode={mode}:size={size}"));
                }
                if fx.motion_blur_enabled && !is_photo {
                    let strength =
                        (fx.motion_blur_blur.max(0.0) + fx.motion_blur_blend.max(0.0)).round() as u32;
                    let frames = ((strength / 36) + 2 + fx.motion_blur_speed_idx as u32).clamp(2, 7);
                    inline_vf_filters.push(format!("tmix=frames={frames}"));
                }
                if q.optical_flow && !is_photo {
                    let fps = match q.optical_flow_fps {
                        VideoOpticalFlowFps::Fps30 => 30,
                        VideoOpticalFlowFps::Fps50 => 50,
                        VideoOpticalFlowFps::Fps60 => 60,
                    };
                    inline_vf_filters.push(format!("minterpolate=fps={fps}:mi_mode=mci:mc_mode=aobmc"));
                }
                if fx.ai_remove_enabled && fx.ai_remove_applied && !fx.ai_remove_strokes.is_empty() {
                    let sw = asset.width.max(16) as f32;
                    let sh = asset.height.max(16) as f32;
                    let (mut min_x, mut min_y, mut max_x, mut max_y) = (1.0_f32, 1.0_f32, 0.0_f32, 0.0_f32);
                    for st in &fx.ai_remove_strokes {
                        let r = st.radius_norm.clamp(0.01, 0.25);
                        min_x = min_x.min(st.x_norm - r);
                        min_y = min_y.min(st.y_norm - r);
                        max_x = max_x.max(st.x_norm + r);
                        max_y = max_y.max(st.y_norm + r);
                    }
                    let x = ((min_x * sw).floor() as i32).clamp(2, (asset.width as i32 - 6).max(2)) as u32;
                    let y = ((min_y * sh).floor() as i32).clamp(2, (asset.height as i32 - 6).max(2)) as u32;
                    let bw = (((max_x - min_x) * sw).ceil() as u32)
                        .clamp(4, asset.width.saturating_sub(x + 2).max(4));
                    let bh = (((max_y - min_y) * sh).ceil() as u32)
                        .clamp(4, asset.height.saturating_sub(y + 2).max(4));
                    if x + bw < asset.width && y + bh < asset.height {
                        inline_vf_filters.push(format!("delogo=x={x}:y={y}:w={bw}:h={bh}"));
                    }
                }
                if fx.ai_remix_enabled
                    && let Some(ref style) = fx.ai_remix_local_style
                {
                    let f = match style.as_str() {
                        "bw" => "hue=s=0,eq=contrast=1.12",
                        "vintage" => {
                            "colorchannelmixer=.393:.769:.189:0:.349:.686:.168:0:.272:.534:.131,eq=contrast=1.05"
                        }
                        "neon" => "eq=saturation=1.45:contrast=1.12,colorbalance=bs=0.18:rm=0.14",
                        "warm" => "colorbalance=rs=0.12:gs=0.04:bs=-0.10",
                        "cool" => "colorbalance=rs=-0.10:bs=0.14",
                        "cinematic" => "eq=contrast=1.14:saturation=0.92,colorbalance=rs=-0.04:bs=0.06",
                        "vivid" => "eq=saturation=1.32:contrast=1.08:brightness=0.04",
                        "dreamy" => "gblur=sigma=1.2,eq=brightness=0.05:saturation=1.10",
                        _ => "eq=contrast=1.06:saturation=1.08",
                    };
                    inline_vf_filters.push(f.to_owned());
                }
            }
        }
        let mut photo_auto_adjust_baked = false;
        if include_video
            && is_photo
            && clip.quick_tools.auto_adjust
            && clip.quick_tools.auto_adjust_intensity > 0
            && resolved_path.is_file()
        {
            // Exact CapCut `10.1` Photo `Auto adjust` (`VideoVHDRPipelineV4`) export parity:
            // bake `apply_auto_adjust_rgba_frame` directly onto `resolved_path` (after any
            // `Custom removal`, `Remove background`, or `Enhance quality`) into a cached PNG
            // so exported Photo pixels match the Player preview 1:1 with strict alpha preservation.
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            std::hash::Hash::hash(&resolved_path.to_string_lossy().as_ref(), &mut hasher);
            if let Ok(meta) = std::fs::metadata(&resolved_path) {
                std::hash::Hash::hash(&meta.len(), &mut hasher);
                if let Ok(modified) = meta.modified()
                    && let Ok(dur) = modified.duration_since(std::time::UNIX_EPOCH)
                {
                    std::hash::Hash::hash(&dur.as_secs(), &mut hasher);
                }
            }
            std::hash::Hash::hash(&clip.quick_tools.auto_adjust_intensity, &mut hasher);
            std::hash::Hash::hash(&0x5648_4452_5634_0002_u64, &mut hasher);
            let aa_sig = std::hash::Hasher::finish(&hasher);
            let aa_cached = fx_cache_dir.join(format!("aa_{aa_sig:016x}.png"));
            let cache_ready = aa_cached.is_file()
                && std::fs::metadata(&aa_cached).is_ok_and(|m| m.len() > 256);
            if cache_ready {
                resolved_path = aa_cached;
                photo_auto_adjust_baked = true;
            } else if let Some(frame) = media::decode_video_frame_at(&resolved_path, 0.0, None) {
                let (fw, fh) = (frame.width as usize, frame.height as usize);
                let mut out_rgba = vec![0u8; frame.rgba.len()];
                ::timeline::apply_auto_adjust_rgba_frame(
                    &frame.rgba,
                    fw,
                    fh,
                    clip.quick_tools.auto_adjust_intensity,
                    &mut out_rgba,
                );
                let _ = std::fs::create_dir_all(&fx_cache_dir);
                if crate::editor::write_rgba_png(&aa_cached, frame.width, frame.height, &out_rgba) {
                    resolved_path = aa_cached;
                    photo_auto_adjust_baked = true;
                }
            }
        }
        if clip.quick_tools.auto_adjust
            && !photo_auto_adjust_baked
            && let Some(aa_vf) =
                ::timeline::build_auto_adjust_ffmpeg_filter(clip.quick_tools.auto_adjust_intensity)
        {
            inline_vf_filters.push(aa_vf);
        }

        if include_video
            && clip.quick_tools.color_match
            && clip.quick_tools.color_match_intensity > 0
            && resolved_path.is_file()
            && let Some((ref_sig, ref ref_feat)) = export_color_match_ref
        {
            let cm_intensity = clip.quick_tools.color_match_intensity;
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            std::hash::Hash::hash(&resolved_path.to_string_lossy().as_ref(), &mut hasher);
            std::hash::Hash::hash(
                &crate::editor::video_basic_render::file_content_signature(&resolved_path),
                &mut hasher,
            );
            std::hash::Hash::hash(&ref_sig, &mut hasher);
            std::hash::Hash::hash(&cm_intensity, &mut hasher);
            if !is_photo {
                std::hash::Hash::hash(&clip.trim_in_secs.to_bits(), &mut hasher);
                std::hash::Hash::hash(&d.to_bits(), &mut hasher);
                std::hash::Hash::hash(&clip.quick_tools.auto_adjust, &mut hasher);
                std::hash::Hash::hash(&clip.quick_tools.auto_adjust_intensity, &mut hasher);
            }
            std::hash::Hash::hash(&0x4C45_4E53_4949_434D_u64, &mut hasher);
            let cm_sig = std::hash::Hasher::finish(&hasher);

            if is_photo {
                let cm_png = fx_cache_dir.join(format!("cm_{cm_sig:016x}.png"));
                let cache_ready = cm_png.is_file()
                    && std::fs::metadata(&cm_png).is_ok_and(|m| m.len() > 256);
                if cache_ready {
                    resolved_path = cm_png;
                } else if let Some(frame) = media::decode_video_frame_at(&resolved_path, 0.0, None) {
                    let (fw, fh) = (frame.width as usize, frame.height as usize);
                    let src_feat = ::timeline::extract_color_match_feature(&frame.rgba, fw, fh);
                    let lut = ::timeline::build_color_match_lut(&src_feat, ref_feat);
                    let mut out_rgba = vec![0u8; frame.rgba.len()];
                    ::timeline::apply_color_match_rgba_frame(
                        &frame.rgba,
                        fw,
                        fh,
                        &lut,
                        cm_intensity,
                        &mut out_rgba,
                    );
                    let _ = std::fs::create_dir_all(&fx_cache_dir);
                    if crate::editor::write_rgba_png(&cm_png, frame.width, frame.height, &out_rgba) {
                        resolved_path = cm_png;
                    }
                }
            } else {
                let cm_cube = fx_cache_dir.join(format!("cm_{cm_sig:016x}.cube"));
                let cube_ready = cm_cube.is_file()
                    && std::fs::metadata(&cm_cube).is_ok_and(|m| m.len() > 1024);
                let have_cube = if cube_ready {
                    true
                } else {
                    let sample_t = (clip.trim_in_secs + d * 0.5)
                        .clamp(0.0, asset.duration_secs.max(0.05));
                    media::decode_video_frame_at(&resolved_path, sample_t, None)
                        .or_else(|| media::decode_video_frame_at(&resolved_path, 0.0, None))
                        .is_some_and(|frame| {
                            let (fw, fh) = (frame.width as usize, frame.height as usize);
                            let sample_rgba = if clip.quick_tools.auto_adjust
                                && clip.quick_tools.auto_adjust_intensity > 0
                            {
                                let mut aa_buf = vec![0u8; frame.rgba.len()];
                                ::timeline::apply_auto_adjust_rgba_frame(
                                    &frame.rgba,
                                    fw,
                                    fh,
                                    clip.quick_tools.auto_adjust_intensity,
                                    &mut aa_buf,
                                );
                                aa_buf
                            } else {
                                frame.rgba
                            };
                            let src_feat =
                                ::timeline::extract_color_match_feature(&sample_rgba, fw, fh);
                            let lut = ::timeline::build_color_match_lut(&src_feat, ref_feat);
                            ::timeline::write_color_match_cube_lut(&cm_cube, &lut, cm_intensity)
                                .is_ok()
                        })
                };
                if have_cube
                    && let Some(cm_vf) =
                        ::timeline::build_color_match_ffmpeg_filter(&cm_cube, cm_intensity)
                {
                    inline_vf_filters.push(cm_vf);
                }
            }
        }

        let eff_blend = clip.effective_blend_at(clip.start_secs);
        let relight_lights = effective_relight_lights_at(clip, clip.start_secs);
        let relight_color_balance = if !relight_lights.is_empty() {
            let (mut rs, mut gs, mut bs, mut br) = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32);
            for lt in &relight_lights {
                let w = (lt.intensity / 100.0).clamp(0.0, 1.0) * 0.35;
                rs += ((f32::from(lt.color_rgb[0]) / 255.0) - 0.5) * w;
                gs += ((f32::from(lt.color_rgb[1]) / 255.0) - 0.5) * w;
                bs += ((f32::from(lt.color_rgb[2]) / 255.0) - 0.5) * w;
                br += w * (0.12 + (lt.highlights / 100.0) * 0.14);
            }
            Some((
                rs.clamp(-0.6, 0.6),
                gs.clamp(-0.6, 0.6),
                bs.clamp(-0.6, 0.6),
                br.clamp(-0.3, 0.3),
            ))
        } else {
            None
        };
        let bfx = &clip.meta.basic_fx;
        let mut inline_af_filters: Vec<String> = Vec::new();
        let mut enhanced_audio_path: Option<PathBuf> = None;
        if let Some(at_sig) = clip.audio_translator_signature(&asset.path) {
            let cached_at =
                crate::editor::audio_translator_worker::audio_translator_cache_path(at_sig);
            if std::fs::metadata(&cached_at).is_ok_and(|m| m.is_file() && m.len() > 44) {
                enhanced_audio_path = Some(cached_at);
                if let Some(rn_af) = clip.active_reduce_noise_filter() {
                    inline_af_filters.push(rn_af.to_owned());
                }
            }
        }
        if enhanced_audio_path.is_none() && clip.quick_tools.vocal_isolation {
            let stem_sig = clip.isolate_voice_stem_signature(&asset.path);
            let cached_iso = crate::editor::isolate_voice_worker::isolate_voice_mode_cache_path(
                stem_sig,
                clip.quick_tools.vocal_isolation_keep,
            );
            if std::fs::metadata(&cached_iso).is_ok_and(|m| m.is_file() && m.len() > 44) {
                enhanced_audio_path = Some(cached_iso);
            } else if let Some(iso_af) = clip.active_isolate_voice_fallback_filter() {
                inline_af_filters.push(iso_af.to_owned());
            }
        }
        if enhanced_audio_path.is_none() && clip.quick_tools.reduce_noise {
            let rn_sig = clip.reduce_noise_signature(&asset.path);
            let cached_rn = crate::editor::reduce_noise_worker::reduce_noise_cache_path(rn_sig);
            if std::fs::metadata(&cached_rn).is_ok_and(|m| m.is_file() && m.len() > 44) {
                enhanced_audio_path = Some(cached_rn);
            } else {
                if let Some(enh_af) = clip.active_enhance_voice_filter() {
                    let enh_sig = clip.enhance_voice_signature(&asset.path);
                    let cached_enh =
                        crate::editor::enhance_voice_worker::enhance_voice_cache_path(enh_sig);
                    if std::fs::metadata(&cached_enh).is_ok_and(|m| m.is_file() && m.len() > 44) {
                        enhanced_audio_path = Some(cached_enh);
                    } else {
                        inline_af_filters.push(enh_af);
                    }
                }
                if let Some(rn_af) = clip.active_reduce_noise_filter() {
                    inline_af_filters.push(rn_af.to_owned());
                }
            }
        } else if let Some(enh_af) = clip.active_enhance_voice_filter() {
            let sig = clip.enhance_voice_signature(&asset.path);
            let cached_wav = crate::editor::enhance_voice_worker::enhance_voice_cache_path(sig);
            if std::fs::metadata(&cached_wav).is_ok_and(|m| m.is_file() && m.len() > 44) {
                enhanced_audio_path = Some(cached_wav);
            } else {
                inline_af_filters.push(enh_af);
            }
        }
        if let Some(fill_af) = clip.active_fill_channel_filter() {
            inline_af_filters.push(fill_af.to_owned());
        }
        let frozen_frame_secs = clip.quick_tools.frozen_frame_secs;
        let include_audio = include_audio && frozen_frame_secs.is_none();
        let mut effective_trim_in_secs = clip.trim_in_secs.max(0.0);
        let mut export_reversed = clip.quick_tools.reversed && frozen_frame_secs.is_none();
        if export_reversed && resolved_path == PathBuf::from(&asset.path) {
            let rev_sig = crate::editor::reverse_worker::compute_segment_reverse_signature(
                &resolved_path,
                clip.trim_in_secs,
                clip.trim_out_secs,
            );
            let rev_disk = crate::editor::reverse_worker::reverse_video_cache_path(rev_sig);
            if crate::editor::reverse_worker::has_valid_reverse_cache(&rev_disk) {
                resolved_path = rev_disk;
                effective_trim_in_secs = 0.0;
                export_reversed = false;
            }
        }
        let mut export_src_w = asset.width.max(2);
        let mut export_src_h = asset.height.max(2);
        let mut shape_content_hash = None;
        let mut shape_size_px = None;
        let mut shape_canvas_draw_dims = None;
        if let Some(shape) = clip.shape_spec() {
            shape_content_hash = Some(shape.content_hash());
            shape_size_px = Some(shape.effective_dimensions());
            let shape_canvas_w = state
                .timeline_canvas_dimensions()
                .map_or(1920.0, |(w, _)| w.max(1) as f32);
            if let Some((shape_png, sw, sh, draw_dims)) =
                crate::editor::shape_render::ensure_shape_export_png_for_canvas(
                    shape,
                    1024,
                    shape_canvas_w,
                )
            {
                resolved_path = shape_png;
                export_src_w = sw.max(2);
                export_src_h = sh.max(2);
                shape_canvas_draw_dims = Some(draw_dims);
            }
        }
        let (sticker_anim_raw, sticker_in_anim, sticker_out_anim, sticker_loop_anim) =
            if let Some(ref sm) = clip.meta.sticker_meta {
                let raw = sm.anim_source_path.as_deref().and_then(|ap| {
                    crate::editor::sticker_catalog_win::ensure_animated_sticker_export_rawvideo(
                        &sm.effect_id,
                        Path::new(ap),
                    )
                });
                let in_a = sm
                    .in_anim_id
                    .as_ref()
                    .map(|id| (id.clone(), sm.animation_duration(::timeline::TextAnimationKind::In)));
                let out_a = sm
                    .out_anim_id
                    .as_ref()
                    .map(|id| (id.clone(), sm.animation_duration(::timeline::TextAnimationKind::Out)));
                let loop_a = sm
                    .loop_anim_id
                    .as_ref()
                    .map(|id| (id.clone(), sm.animation_duration(::timeline::TextAnimationKind::Loop)));
                (raw, in_a, out_a, loop_a)
            } else {
                (None, None, None, None)
            };
        let export_fx = ExportClipBasicFx {
            blend_mode: eff_blend.effective_mode(),
            blend_opacity: eff_blend.effective_opacity(),
            crop: clip.meta.crop,
            canvas_enabled: bfx.canvas_enabled,
            canvas_mode_idx: bfx.canvas_mode_idx,
            canvas_blur_idx: bfx.canvas_blur_idx,
            canvas_color_rgb: bfx.canvas_color_rgb,
            canvas_pattern_idx: bfx.canvas_pattern_idx,
            canvas_brand_image_path: bfx.canvas_brand_image_path.as_ref().map(PathBuf::from),
            relight_color_balance,
            ai_movement_preset_idx: if bfx.ai_movement_enabled {
                bfx.ai_movement_preset_idx
            } else {
                0
            },
            ai_movement_scale: bfx.ai_movement_scale,
            ai_movement_distance: bfx.ai_movement_distance,
            inline_vf_filters,
            inline_af_filters,
            speed_rate: clip.meta.speed_rate.clamp(
                capcut_core::editor::AUDIO_SPEED_MIN,
                capcut_core::editor::AUDIO_SPEED_MAX,
            ),
            change_audio_pitch: clip.meta.audio_basic.change_audio_pitch,
            voice_changer_af_48k: clip.active_voice_changer_ffmpeg(48_000),
            voice_changer_af_44k: clip.active_voice_changer_ffmpeg(44_100),
            enhanced_audio_path,
            auto_removal_mask,
            frozen_frame_secs,
            reversed: export_reversed,
            is_sticker: clip.is_sticker_clip(),
            sticker_canvas_dims: state
                .timeline_canvas_dimensions()
                .map_or((1920.0, 1080.0), |(w, h)| (w.max(1) as f32, h.max(1) as f32)),
            sticker_anim_raw,
            sticker_in_anim,
            sticker_out_anim,
            sticker_loop_anim,
            shape_content_hash,
            shape_size_px,
            shape_canvas_draw_dims,
        };

        entries.push((
            ExportClipItem {
                path: resolved_path,
                kind: asset.kind,
                track_index: clip.track_index,
                start_secs: s,
                trim_in_secs: effective_trim_in_secs,
                duration_secs: d,
                volume_linear,
                include_video,
                include_audio,
                transform: clip.effective_transform_at(clip.start_secs),
                mirror_h: clip.quick_tools.mirror_h,
                source_w: export_src_w,
                source_h: export_src_h,
            },
            export_fx,
        ));
    }
    let total_duration_secs = if filter_clip_ids.is_some() && min_start.is_finite() {
        for (c, _) in &mut entries {
            c.start_secs = (c.start_secs - min_start).max(0.0);
        }
        (max_end - min_start).max(0.1)
    } else {
        state.timeline_duration_secs().max(0.1)
    };
    entries.sort_by(|(a, _), (b, _)| {
        a.track_index
            .cmp(&b.track_index)
            .then_with(|| a.start_secs.total_cmp(&b.start_secs))
    });
    let (clips, clip_basic_fx): (Vec<_>, Vec<_>) = entries.into_iter().unzip();
    ExportTimelineSnapshot {
        clips,
        clip_basic_fx,
        total_duration_secs,
        canvas_aspect_ratio: resolve_project_aspect_ratio(state),
    }
}

/// Builds the complete `ffmpeg` argument list for multi-track video (+ audio) export.
#[must_use]
/// Builds the single-pass FFmpeg filter segment implementing CapCut `10.1.0.4336`
/// `VideoCuttingDialog.qml` non-destructive crop + clockwise rotation (`rotation_cover_scale`
/// auto-zoom eliminates black corners identically to the GPU Player shader).
pub(crate) fn build_ffmpeg_crop_filter(
    crop: ClipCropRect,
    src_w: u32,
    src_h: u32,
) -> Option<String> {
    let c = crop.clamped();
    if c.is_full() {
        return None;
    }
    let (cw, ch) = c.normalized_size();
    let has_rect_crop = c.left > 1e-4 || c.top > 1e-4 || c.right < 1.0 - 1e-4 || c.bottom < 1.0 - 1e-4;
    let mut parts: Vec<String> = Vec::new();
    if c.rotate_deg.abs() > 1e-3 {
        let s = ClipCropRect::rotation_cover_scale(src_w.max(1) as f32, src_h.max(1) as f32, c.rotate_deg);
        let rad = c.rotate_deg.to_radians();
        parts.push(format!(
            "scale=max(2\\,trunc(iw*{s:.6}/2)*2):max(2\\,trunc(ih*{s:.6}/2)*2):flags=bilinear,rotate={rad:.6}:ow=max(2\\,trunc(iw/{s:.6}/2)*2):oh=max(2\\,trunc(ih/{s:.6}/2)*2):fillcolor=black"
        ));
    }
    if has_rect_crop {
        parts.push(format!(
            "crop=max(2\\,trunc(iw*{cw:.5}/2)*2):max(2\\,trunc(ih*{ch:.5}/2)*2):trunc(iw*{:.5}):trunc(ih*{:.5})",
            c.left, c.top
        ));
    }
    (!parts.is_empty()).then(|| parts.join(","))
}

pub fn build_ffmpeg_video_args(
    snapshot: &ExportTimelineSnapshot,
    settings: &ExportSettings,
    audio_stream_flags: &[bool],
    output_path: &Path,
) -> Vec<String> {
    let (out_w, out_h) = resolve_output_dimensions(
        settings.resolution.short_edge(),
        snapshot.canvas_aspect_ratio,
    );
    let fps_expr = settings.frame_rate.ffmpeg_rate_expr();
    let total_dur = snapshot.total_duration_secs.max(0.1);
    let mut args: Vec<String> = vec![
        "-y".to_owned(),
        "-v".to_owned(),
        "error".to_owned(),
        "-progress".to_owned(),
        "pipe:1".to_owned(),
        "-nostats".to_owned(),
    ];

    let visual_clips: Vec<&ExportClipItem> =
        snapshot.clips.iter().filter(|c| c.include_video).collect();
    let has_animated_sticker = snapshot
        .clips
        .iter()
        .enumerate()
        .any(|(i, c)| {
            c.include_video
                && snapshot.clip_basic_fx.get(i).is_some_and(|fx| {
                    fx.sticker_anim_raw.is_some()
                        || fx.sticker_in_anim.is_some()
                        || fx.sticker_out_anim.is_some()
                        || fx.sticker_loop_anim.is_some()
                })
        });
    let all_visual_photos = !visual_clips.is_empty()
        && !has_animated_sticker
        && visual_clips.iter().all(|c| c.kind == MediaAssetKind::Photo);
    let has_fractional_photo_cut = all_visual_photos
        && visual_clips.iter().any(|c| {
            let start_cut =
                c.start_secs > 0.05 && (c.start_secs - c.start_secs.round()).abs() > 0.05;
            let end = c.start_secs + c.duration_secs;
            let end_cut = (end + 0.05) < total_dur && (end - end.round()).abs() > 0.05;
            start_cut || end_cut
        });
    // When every visual clip is a static photo with no mid-timeline fractional cuts, generate the
    // base canvas at 1fps so `overlay` composites 30× fewer 4K/8K frames before `fps={fps_expr}`.
    let base_rate = if all_visual_photos && !has_fractional_photo_cut {
        "1"
    } else {
        fps_expr
    };

    let base_color = if settings.codec == ExportVideoCodec::Rle {
        "black@0.0"
    } else {
        "black"
    };
    args.extend([
        "-f".to_owned(),
        "lavfi".to_owned(),
        "-t".to_owned(),
        format!("{total_dur:.4}"),
        "-i".to_owned(),
        format!("color=c={base_color}:s={out_w}x{out_h}:r={base_rate}"),
    ]);
    args.extend([
        "-f".to_owned(),
        "lavfi".to_owned(),
        "-t".to_owned(),
        format!("{total_dur:.4}"),
        "-i".to_owned(),
        "anullsrc=r=48000:cl=stereo".to_owned(),
    ]);

    let use_rle_rgba = settings.codec == ExportVideoCodec::Rle;
    let base_fmt = if use_rle_rgba { "rgba" } else { "yuv420p" };
    let mut filter_parts: Vec<String> = vec![format!("[0:v]format={base_fmt}[vbase]")];
    let mut v_chain = "[vbase]".to_owned();
    let mut a_labels: Vec<String> = vec!["[1:a]".to_owned()];
    let mut next_input_idx: usize = 2;

    for (idx, clip) in snapshot.clips.iter().enumerate() {
        let clip_has_audio =
            clip.include_audio && audio_stream_flags.get(idx).copied().unwrap_or(false);
        if !clip.include_video && !clip_has_audio {
            continue;
        }
        let in_idx = next_input_idx;
        next_input_idx += 1;
        let clip_speed = snapshot.clip_basic_fx.get(idx).map_or(1.0_f32, |fx| {
            fx.speed_rate.clamp(
                capcut_core::editor::AUDIO_SPEED_MIN,
                capcut_core::editor::AUDIO_SPEED_MAX,
            )
        });
        let src_read_dur = (clip.duration_secs * f64::from(clip_speed)).max(0.05);

        let clip_frozen_secs = snapshot
            .clip_basic_fx
            .get(idx)
            .and_then(|fx| fx.frozen_frame_secs);
        let clip_reversed = snapshot
            .clip_basic_fx
            .get(idx)
            .is_some_and(|fx| fx.reversed && fx.frozen_frame_secs.is_none());

        let clip_sticker_anim_raw = snapshot
            .clip_basic_fx
            .get(idx)
            .and_then(|fx| fx.sticker_anim_raw.as_ref())
            .filter(|(p, _, _, _)| p.is_file());
        if let Some((raw_path, rw, rh, rfps)) = clip_sticker_anim_raw {
            // Multi-frame animated `.awebp` sticker resampled into raw RGBA stream: loop smoothly
            // across the clip's duration with full alpha transparency.
            args.extend([
                "-f".to_owned(),
                "rawvideo".to_owned(),
                "-pix_fmt".to_owned(),
                "rgba".to_owned(),
                "-s".to_owned(),
                format!("{rw}x{rh}"),
                "-r".to_owned(),
                format!("{rfps:.2}"),
                "-stream_loop".to_owned(),
                "-1".to_owned(),
                "-t".to_owned(),
                format!("{:.4}", clip.duration_secs),
                "-i".to_owned(),
                raw_path.to_string_lossy().into_owned(),
            ]);
        } else if clip.kind == MediaAssetKind::Photo {
            let photo_fps = if snapshot.clip_basic_fx.get(idx).is_some_and(|fx| {
                fx.sticker_in_anim.is_some()
                    || fx.sticker_out_anim.is_some()
                    || fx.sticker_loop_anim.is_some()
            }) {
                fps_expr
            } else {
                "1"
            };
            // `-framerate 1` avoids decoding & scaling static photos at 25fps before overlay/fps,
            // cutting photo-slideshow export time ~3× while keeping exact frame timing.
            args.extend([
                "-framerate".to_owned(),
                photo_fps.to_owned(),
                "-loop".to_owned(),
                "1".to_owned(),
                "-t".to_owned(),
                format!("{:.4}", clip.duration_secs),
                "-i".to_owned(),
                clip.path.to_string_lossy().into_owned(),
            ]);
        } else if let Some(frozen_t) = clip_frozen_secs {
            args.extend([
                "-ss".to_owned(),
                format!("{:.4}", frozen_t.max(0.0)),
                "-i".to_owned(),
                clip.path.to_string_lossy().into_owned(),
            ]);
        } else {
            args.extend([
                "-ss".to_owned(),
                format!("{:.4}", clip.trim_in_secs),
                "-t".to_owned(),
                format!("{src_read_dur:.4}"),
                "-i".to_owned(),
                clip.path.to_string_lossy().into_owned(),
            ]);
        }

        if clip.include_video {
            let bfx = snapshot
                .clip_basic_fx
                .get(idx)
                .cloned()
                .unwrap_or_default();
            let ai_scale_mul = if bfx.ai_movement_preset_idx > 0 {
                1.0 + (bfx.ai_movement_scale / 100.0).clamp(0.0, 0.35) * 0.25 + 0.04
            } else {
                1.0
            };
            let sx = (clip.transform.scale_x / 100.0 * ai_scale_mul).clamp(0.05, 8.0);
            let sy = if clip.transform.uniform_scale {
                sx
            } else {
                (clip.transform.scale_y / 100.0 * ai_scale_mul).clamp(0.05, 8.0)
            };
            let (eff_src_w, eff_src_h) = bfx
                .crop
                .cropped_dimensions(clip.source_w.max(1) as f32, clip.source_h.max(1) as f32);
            let src_ar = eff_src_w / eff_src_h.max(1.0);
            let out_ar = (out_w as f32) / (out_h as f32);
            let (fit_w, fit_h) = if let Some([draw_w, draw_h]) = bfx.shape_canvas_draw_dims {
                // Exact CapCut `10.2.0.4372` `Vector image` (`ContourVectorView`) 1:1 canvas-pixel
                // footprint matching `player.rs` (works for both closed shapes & 2-point `Line`/`Arrow`).
                let (cw, ch) = bfx.sticker_canvas_dims;
                (
                    ((draw_w / cw.max(1.0)) * (out_w as f32)).max(2.0),
                    ((draw_h / ch.max(1.0)) * (out_h as f32)).max(2.0),
                )
            } else if let Some((shape_w, shape_h)) = bfx.shape_size_px {
                let (cw, ch) = bfx.sticker_canvas_dims;
                (
                    ((shape_w / cw.max(1.0)) * (out_w as f32)).max(2.0),
                    ((shape_h / ch.max(1.0)) * (out_h as f32)).max(2.0),
                )
            } else if bfx.is_sticker {
                // Exact CapCut `10.2.0.4372` Sticker `Scale = 100%` sizing (`player.rs::fit_clip_base_rect_in_canvas`):
                // fits proportionally inside `42%` of the output canvas shorter edge.
                let max_side = ((out_w.min(out_h) as f32) * 0.42).max(2.0);
                if src_ar >= 1.0 {
                    (max_side, (max_side / src_ar).max(2.0))
                } else {
                    ((max_side * src_ar).max(2.0), max_side)
                }
            } else if src_ar >= out_ar {
                (out_w as f32, (out_w as f32) / src_ar)
            } else {
                ((out_h as f32) * src_ar, out_h as f32)
            };
            let scaled_w = (((fit_w * sx).round() as u32).clamp(2, out_w * 4) + 1) & !1;
            let scaled_h = (((fit_h * sy).round() as u32).clamp(2, out_h * 4) + 1) & !1;
            let (ox, oy) = if bfx.is_sticker {
                // Exact CapCut `10.2.0.4372` Sticker half-extent coordinate mapping (`player.rs::clip_transform_position_units`).
                let (cw, ch) = bfx.sticker_canvas_dims;
                let ux = (out_w as f32) / (2.0 * cw.max(1.0));
                let uy = (out_h as f32) / (2.0 * ch.max(1.0));
                (
                    (clip.transform.pos_x * ux).round() as i32,
                    (-clip.transform.pos_y * uy).round() as i32,
                )
            } else {
                let unit = fit_w / eff_src_w.max(1.0);
                (
                    (clip.transform.pos_x * unit).round() as i32,
                    (-clip.transform.pos_y * unit).round() as i32,
                )
            };

            let start = clip.start_secs;
            let end = clip.start_secs + clip.duration_secs;
            let overlay_fmt = if use_rle_rgba { ":format=rgb" } else { ":format=auto" };

            // Optional `Video > Basic > Canvas` backdrop (`Blur` / `Color` / `Pattern` / `Brand`)
            // painted onto `v_chain` behind this clip during `[start..end]`.
            let mut src_stream_label = format!("[{in_idx}:v]");
            if bfx.canvas_enabled {
                match bfx.canvas_mode_idx {
                    // 1: Blur backdrop from the clip's own video stream
                    1 => {
                        let sigma = match bfx.canvas_blur_idx {
                            0 => 6,
                            1 => 14,
                            2 => 24,
                            _ => 36,
                        };
                        filter_parts.push(format!(
                            "[{in_idx}:v]split=2[cbg_raw{idx}][cfg_raw{idx}]"
                        ));
                        filter_parts.push(format!(
                            "[cbg_raw{idx}]scale={out_w}:{out_h}:force_original_aspect_ratio=increase,crop={out_w}:{out_h},gblur=sigma={sigma},format={base_fmt},setpts=PTS-STARTPTS+{start:.4}/TB[cbg{idx}]"
                        ));
                        let next_bg = format!("[vbg{idx}]");
                        filter_parts.push(format!(
                            "{v_chain}[cbg{idx}]overlay=0:0:enable='between(t,{start:.4},{end:.4})':eof_action=pass{overlay_fmt}{next_bg}"
                        ));
                        v_chain = next_bg;
                        src_stream_label = format!("[cfg_raw{idx}]");
                    }
                    // 2: Color solid fill / 3: Pattern representative solid tint
                    2 | 3 => {
                        let [r, g, b] = if bfx.canvas_mode_idx == 2 {
                            bfx.canvas_color_rgb
                        } else {
                            match bfx.canvas_pattern_idx {
                                0 => [0x1E, 0x20, 0x25],
                                1 => [0x12, 0x62, 0x7A],
                                2 => [0xC8, 0x5A, 0x52],
                                3 => [0x28, 0x24, 0x36],
                                4 => [0x5A, 0x28, 0x8A],
                                5 => [0x2B, 0x2D, 0x34],
                                6 => [0x2E, 0x32, 0x52],
                                _ => [0xDF, 0xD9, 0xCD],
                            }
                        };
                        let next_bg = format!("[vbg{idx}]");
                        filter_parts.push(format!(
                            "color=c=#{r:02x}{g:02x}{b:02x}:s={out_w}x{out_h}:r={base_rate}:d={:.4},format={base_fmt},setpts=PTS-STARTPTS+{start:.4}/TB[cbg{idx}]",
                            clip.duration_secs
                        ));
                        filter_parts.push(format!(
                            "{v_chain}[cbg{idx}]overlay=0:0:enable='between(t,{start:.4},{end:.4})':eof_action=pass{overlay_fmt}{next_bg}"
                        ));
                        v_chain = next_bg;
                    }
                    // 4: Brand custom background image
                    4 => {
                        if let Some(ref bpath) = bfx.canvas_brand_image_path
                            && bpath.is_file()
                        {
                            let b_idx = next_input_idx;
                            next_input_idx += 1;
                            args.extend([
                                "-framerate".to_owned(),
                                "1".to_owned(),
                                "-loop".to_owned(),
                                "1".to_owned(),
                                "-t".to_owned(),
                                format!("{:.4}", clip.duration_secs),
                                "-i".to_owned(),
                                bpath.to_string_lossy().into_owned(),
                            ]);
                            let next_bg = format!("[vbg{idx}]");
                            filter_parts.push(format!(
                                "[{b_idx}:v]scale={out_w}:{out_h}:force_original_aspect_ratio=increase,crop={out_w}:{out_h},format={base_fmt},setpts=PTS-STARTPTS+{start:.4}/TB[cbg{idx}]"
                            ));
                            filter_parts.push(format!(
                                "{v_chain}[cbg{idx}]overlay=0:0:enable='between(t,{start:.4},{end:.4})':eof_action=pass{overlay_fmt}{next_bg}"
                            ));
                            v_chain = next_bg;
                        }
                    }
                    _ => {}
                }
            }

            let clip_has_alpha_ext = clip
                .path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|ext| {
                    matches!(
                        ext.to_ascii_lowercase().as_str(),
                        "png" | "webp" | "gif" | "tga" | "tif" | "tiff"
                    )
                });
            let has_opacity_alpha =
                bfx.blend_mode == VideoBlendMode::Default && bfx.blend_opacity < 0.999;
            let has_rmbg_mask = bfx.auto_removal_mask.is_some();
            let clip_needs_alpha = use_rle_rgba
                || bfx.is_sticker
                || clip.transform.rotate_deg.abs() > 0.05
                || clip_has_alpha_ext
                || has_opacity_alpha
                || has_rmbg_mask;
            let clip_fmt = if use_rle_rgba {
                "rgba"
            } else if clip_needs_alpha {
                "yuva420p"
            } else {
                "yuv420p"
            };

            let mut pre_filters: Vec<String> = Vec::new();
            if clip_frozen_secs.is_some() {
                pre_filters.push(format!(
                    "trim=start_frame=0:end_frame=1,tpad=stop_mode=clone:stop_duration={:.4},fps={fps_expr},trim=duration={:.4}",
                    clip.duration_secs, clip.duration_secs
                ));
            } else if clip_reversed {
                pre_filters.push("reverse".to_owned());
            }
            if let Some(cf) = build_ffmpeg_crop_filter(bfx.crop, clip.source_w, clip.source_h) {
                pre_filters.push(cf);
            }
            for f in &bfx.inline_vf_filters {
                pre_filters.push(f.clone());
            }
            if let Some((rs, gs, bs, br)) = bfx.relight_color_balance {
                pre_filters.push(format!(
                    "colorbalance=rs={rs:.3}:gs={gs:.3}:bs={bs:.3}:rh={rs:.3}:gh={gs:.3}:bh={bs:.3},eq=brightness={br:.3}"
                ));
            }
            let pre_chain = if pre_filters.is_empty() {
                String::new()
            } else {
                format!("{},", pre_filters.join(","))
            };
            let mut vf = if let Some((ref mask_path, mw, mh, mfps)) = bfx.auto_removal_mask {
                let mask_in = next_input_idx;
                next_input_idx += 1;
                args.extend([
                    "-f".to_owned(),
                    "rawvideo".to_owned(),
                    "-pix_fmt".to_owned(),
                    "gray".to_owned(),
                    "-s".to_owned(),
                    format!("{mw}x{mh}"),
                    "-r".to_owned(),
                    format!("{mfps:.4}"),
                    "-ss".to_owned(),
                    format!("{:.4}", clip.trim_in_secs),
                    "-t".to_owned(),
                    format!("{src_read_dur:.4}"),
                    "-i".to_owned(),
                    mask_path.to_string_lossy().into_owned(),
                ]);
                let mut mask_vf = format!("[{mask_in}:v]");
                if let Some(cf) = build_ffmpeg_crop_filter(bfx.crop, mw, mh) {
                    mask_vf.push_str(&cf);
                    mask_vf.push(',');
                }
                mask_vf.push_str(&format!(
                    "scale={scaled_w}:{scaled_h}:flags=bicubic,format=gray"
                ));
                if clip.mirror_h {
                    mask_vf.push_str(",hflip");
                }
                mask_vf.push_str(&format!("[rmm{idx}]"));
                filter_parts.push(mask_vf);

                let mut rgb_vf = format!(
                    "{src_stream_label}{pre_chain}scale={scaled_w}:{scaled_h}:flags=lanczos,format=rgba"
                );
                if clip.mirror_h {
                    rgb_vf.push_str(",hflip");
                }
                rgb_vf.push_str(&format!("[rmrgb{idx}]"));
                filter_parts.push(rgb_vf);

                format!("[rmrgb{idx}][rmm{idx}]alphamerge,format={clip_fmt}")
            } else {
                let mut base_vf = format!(
                    "{src_stream_label}{pre_chain}scale={scaled_w}:{scaled_h}:flags=lanczos,format={clip_fmt}"
                );
                if clip.mirror_h {
                    base_vf.push_str(",hflip");
                }
                base_vf
            };
            if clip.transform.rotate_deg.abs() > 0.05 {
                let rad = clip.transform.rotate_deg.to_radians();
                vf.push_str(&format!(
                    ",rotate={rad:.6}:c=none:ow=rotw({rad:.6}):oh=roth({rad:.6})"
                ));
            }
            if has_opacity_alpha {
                vf.push_str(&format!(
                    ",colorchannelmixer=aa={:.4}",
                    bfx.blend_opacity.clamp(0.0, 1.0)
                ));
            }
            if let Some((_, in_d)) = &bfx.sticker_in_anim {
                let d = f64::from(*in_d).clamp(0.05, (clip.duration_secs * 0.9).max(0.05));
                vf.push_str(&format!(",fade=t=in:st=0:d={d:.3}:alpha=1"));
            }
            if let Some((_, out_d)) = &bfx.sticker_out_anim {
                let d = f64::from(*out_d).clamp(0.05, (clip.duration_secs * 0.9).max(0.05));
                let st = (clip.duration_secs - d).max(0.0);
                vf.push_str(&format!(",fade=t=out:st={st:.3}:d={d:.3}:alpha=1"));
            }
            if (clip_speed - 1.0).abs() > 1e-3 && clip.kind == MediaAssetKind::Video {
                vf.push_str(&format!(
                    ",setpts=(PTS-STARTPTS)/{clip_speed:.5}+{:.4}/TB[vc{idx}]",
                    clip.start_secs
                ));
            } else {
                vf.push_str(&format!(
                    ",setpts=PTS-STARTPTS+{:.4}/TB[vc{idx}]",
                    clip.start_secs
                ));
            }
            filter_parts.push(vf);

            let next_v = format!("[vo{idx}]");
            let mut x_expr = if ox >= 0 {
                format!("(W-w)/2+{ox}")
            } else {
                format!("(W-w)/2{ox}")
            };
            let mut y_expr = if oy >= 0 {
                format!("(H-h)/2+{oy}")
            } else {
                format!("(H-h)/2{oy}")
            };
            if bfx.ai_movement_preset_idx > 0 {
                let amp = (8.0 + (bfx.ai_movement_distance / 100.0) * 18.0).clamp(4.0, 32.0);
                let period = match bfx.ai_movement_preset_idx {
                    1 => 2.2, // Dynamic
                    2 => 3.5, // Zoom
                    3 => 0.45, // Shake
                    _ => 4.2, // Soft
                };
                x_expr.push_str(&format!("+{amp:.1}*sin(2*PI*(t-{start:.4})/{period:.2})"));
                y_expr.push_str(&format!("+{:.1}*cos(2*PI*(t-{start:.4})/{:.2})", amp * 0.65, period * 1.15));
            }
            if let Some((ref in_id, in_d)) = bfx.sticker_in_anim
                && let Some(spec) = ::timeline::find_text_animation(in_id)
            {
                let d = f64::from(in_d).clamp(0.05, (clip.duration_secs * 0.9).max(0.05));
                let dx = (out_w as f32) * 0.28;
                let dy = (out_h as f32) * 0.18;
                let rem = format!("max(0\\,1-(t-{start:.4})/{d:.4})");
                match spec.motion {
                    ::timeline::TextAnimationMotion::SlideLeft => {
                        x_expr.push_str(&format!("-{dx:.1}*{rem}"));
                    }
                    ::timeline::TextAnimationMotion::SlideRight => {
                        x_expr.push_str(&format!("+{dx:.1}*{rem}"));
                    }
                    ::timeline::TextAnimationMotion::SlideUp => {
                        y_expr.push_str(&format!("+{dy:.1}*{rem}"));
                    }
                    ::timeline::TextAnimationMotion::SlideDown
                    | ::timeline::TextAnimationMotion::LiquidDrop => {
                        y_expr.push_str(&format!("-{dy:.1}*{rem}"));
                    }
                    ::timeline::TextAnimationMotion::Bounce => {
                        y_expr.push_str(&format!("-{:.1}*{rem}", (out_h as f32) * 0.14));
                    }
                    _ => {}
                }
            }
            if let Some((ref loop_id, speed)) = bfx.sticker_loop_anim
                && let Some(spec) = ::timeline::find_text_animation(loop_id)
            {
                let sp = f64::from(speed).clamp(0.1, 5.0);
                let ax = (out_w as f32) * 0.03;
                let ay = (out_h as f32) * 0.032;
                match spec.motion {
                    ::timeline::TextAnimationMotion::FloatDrift
                    | ::timeline::TextAnimationMotion::WaveMotion => {
                        y_expr.push_str(&format!("+{ay:.1}*sin(2*PI*(t-{start:.4})/{sp:.3})"));
                    }
                    ::timeline::TextAnimationMotion::Bounce => {
                        y_expr.push_str(&format!(
                            "-{:.1}*abs(sin(2*PI*(t-{start:.4})/{sp:.3}))",
                            (out_h as f32) * 0.045
                        ));
                    }
                    ::timeline::TextAnimationMotion::OrbitSpin
                    | ::timeline::TextAnimationMotion::SpaceFlip => {
                        x_expr.push_str(&format!("+{ax:.1}*cos(2*PI*(t-{start:.4})/{sp:.3})"));
                        y_expr.push_str(&format!("+{ax:.1}*sin(2*PI*(t-{start:.4})/{sp:.3})"));
                    }
                    _ => {}
                }
            }
            if bfx.blend_mode != VideoBlendMode::Default {
                // Full-frame composite pad ensures identical `{out_w}x{out_h}` & pixel format for FFmpeg `blend`.
                let op = bfx.blend_opacity.clamp(0.0, 1.0);
                filter_parts.push(format!(
                    "color=c=black:s={out_w}x{out_h}:r={base_rate}:d={total_dur:.4},format={base_fmt}[bpad{idx}]"
                ));
                filter_parts.push(format!(
                    "[bpad{idx}][vc{idx}]overlay=x={x_expr}:y={y_expr}:eof_action=pass:format=auto,format={base_fmt}[bsrc{idx}]"
                ));
                if let Some(ff_mode) = bfx.blend_mode.ffmpeg_blend_mode() {
                    filter_parts.push(format!(
                        "{v_chain}[bsrc{idx}]blend=all_mode={ff_mode}:all_opacity={op:.4}:enable='between(t,{start:.4},{end:.4})'{next_v}"
                    ));
                } else {
                    // `LinearBurn`: `max(A+B-255, 0)`
                    filter_parts.push(format!(
                        "{v_chain}[bsrc{idx}]blend=all_expr='max(A+B-255,0)':all_opacity={op:.4}:enable='between(t,{start:.4},{end:.4})'{next_v}"
                    ));
                }
            } else {
                filter_parts.push(format!(
                    "{v_chain}[vc{idx}]overlay=x={x_expr}:y={y_expr}:enable='between(t,{start:.4},{end:.4})':eof_action=pass{overlay_fmt}{next_v}"
                ));
            }
            v_chain = next_v;
        }

        if clip_has_audio {
            let delay_ms = (clip.start_secs * 1000.0).round().max(0.0) as u64;
            let alabel = format!("[ac{idx}]");
            let enh_wav = snapshot
                .clip_basic_fx
                .get(idx)
                .and_then(|fx| fx.enhanced_audio_path.as_ref())
                .filter(|p| p.is_file());
            let af_extra = snapshot
                .clip_basic_fx
                .get(idx)
                .filter(|fx| !fx.inline_af_filters.is_empty())
                .map(|fx| format!("{},", fx.inline_af_filters.join(",")))
                .unwrap_or_default();
            let change_pitch = snapshot
                .clip_basic_fx
                .get(idx)
                .is_some_and(|fx| fx.change_audio_pitch);
            let voice_af = snapshot
                .clip_basic_fx
                .get(idx)
                .and_then(|fx| fx.voice_changer_af_48k.as_deref())
                .map(|f| format!("{f},"))
                .unwrap_or_default();
            let speed_af =
                capcut_core::editor::audio_speed_ffmpeg_filter(clip_speed, change_pitch, 48_000)
                    .map(|f| format!("{f},"))
                    .unwrap_or_default();
            let audio_in_idx = if let Some(wav_path) = enh_wav {
                let e_idx = next_input_idx;
                next_input_idx += 1;
                args.extend([
                    "-ss".to_owned(),
                    "0.0000".to_owned(),
                    "-t".to_owned(),
                    format!("{src_read_dur:.4}"),
                    "-i".to_owned(),
                    wav_path.to_string_lossy().into_owned(),
                ]);
                e_idx
            } else {
                in_idx
            };
            let rev_af = if clip_reversed { "areverse," } else { "" };
            let boost_lim_af = if clip.volume_linear > 1.05 {
                // Exact CapCut 10.1 `audioeffect.dll` `CLimiterV2` (`0x1801a59b0` / `0x1801a6ef0` /
                // `0x1801a7280`: `threshold = -0.3 dB`, `ceiling = -0.001 dB`, `lookahead = 3.5 ms`,
                // smooth release): `limit=0.995:attack=1.5:release=180` matches CapCut's LUFS/LRA
                // dynamics without low-end intermodulation rumble.
                ",alimiter=limit=0.995:attack=1.5:release=180:level=disabled"
            } else {
                ""
            };
            filter_parts.push(format!(
                "[{audio_in_idx}:a]aresample=48000,aformat=channel_layouts=stereo,{rev_af}{af_extra}{voice_af}{speed_af}volume={:.4}{boost_lim_af},adelay={delay_ms}|{delay_ms},asetpts=PTS-STARTPTS{alabel}",
                clip.volume_linear
            ));
            a_labels.push(alabel);
        }
    }

    let pix_fmt = if settings.codec == ExportVideoCodec::Rle {
        "argb"
    } else {
        "yuv420p"
    };
    if settings.codec == ExportVideoCodec::Rle {
        filter_parts.push(format!("{v_chain}fps={fps_expr},format={pix_fmt}[vout]"));
    } else {
        // Normalize JPEG `yuvj420p` (`pc` range) into CapCut 10.0's exact Rec.709 `tv` (`yuv420p`)
        // BEFORE `fps={fps_expr}` so static-photo slideshows stay 1fps fast while emitting exact
        // `pix_fmt=yuv420p | color_range=tv | bt709` across both `.mp4` and `.mov` containers.
        filter_parts.push(format!(
            "{v_chain}scale=out_color_matrix=bt709:out_range=tv,setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709,fps={fps_expr},format={pix_fmt}[vout]"
        ));
    }

    let a_inputs = a_labels.concat();
    let a_count = a_labels.len();
    filter_parts.push(format!(
        "{a_inputs}amix=inputs={a_count}:duration=first:dropout_transition=0:normalize=0,atrim=0:{total_dur:.4},asetpts=PTS-STARTPTS[aout]"
    ));

    args.push("-filter_complex".to_owned());
    args.push(filter_parts.join(";"));
    args.extend([
        "-map".to_owned(),
        "[vout]".to_owned(),
        "-map".to_owned(),
        "[aout]".to_owned(),
        "-t".to_owned(),
        format!("{total_dur:.4}"),
        "-r".to_owned(),
        fps_expr.to_owned(),
        "-fps_mode".to_owned(),
        "cfr".to_owned(),
        "-c:v".to_owned(),
        settings.codec.ffmpeg_encoder().to_owned(),
    ]);

    let short_edge = out_w.min(out_h);
    let kbps = effective_video_bitrate_kbps(settings);
    let is_cbr = !effective_is_vbr(settings);
    let max_vbr_kbps = ((f64::from(kbps) * 1.4).round() as u32).max(kbps);
    let buf_vbr_kbps = kbps.saturating_mul(2);

    match settings.codec {
        ExportVideoCodec::H264 => {
            let preset = if short_edge >= 2160 {
                "ultrafast"
            } else if short_edge >= 1440 {
                "superfast"
            } else {
                "veryfast"
            };
            args.extend(["-preset".to_owned(), preset.to_owned()]);
            if is_cbr {
                args.extend([
                    "-x264-params".to_owned(),
                    "nal-hrd=cbr:force-cfr=1".to_owned(),
                ]);
            }
        }
        ExportVideoCodec::Hevc => {
            // CapCut 10.0 high-res HEVC output metadata (`maxGop=150`, `hasBFrames=false`):
            // `ultrafast` + `bframes=0:keyint=150` keeps 2K (~196fps), 4K (~104fps), and 8K (~30fps) fast on CPU.
            // Pass VBV + `strict-cbr=1` directly via `-x265-params` so `libx265` enforces CBR vs VBR cleanly.
            let preset = if short_edge >= 1440 {
                "ultrafast"
            } else {
                "veryfast"
            };
            let keyint = settings.frame_rate.hevc_gop_keyint();
            let base_x265 = if short_edge >= 1440 {
                format!("log-level=error:bframes=0:keyint={keyint}")
            } else {
                "log-level=error".to_owned()
            };
            let x265_params = if is_cbr {
                format!("{base_x265}:vbv-maxrate={kbps}:vbv-bufsize={kbps}:strict-cbr=1")
            } else {
                format!("{base_x265}:vbv-maxrate={max_vbr_kbps}:vbv-bufsize={buf_vbr_kbps}")
            };
            args.extend([
                "-preset".to_owned(),
                preset.to_owned(),
                "-x265-params".to_owned(),
                x265_params,
                "-tag:v".to_owned(),
                "hvc1".to_owned(),
            ]);
        }
        ExportVideoCodec::Av1 => {
            // Realtime row-multithreaded tiled AV1 (`~173fps` @ 1080P, `~70fps` @ 4K, `~28fps` @ 8K on CPU).
            let tiles = if short_edge >= 4320 {
                "4x4"
            } else if short_edge >= 1440 {
                "4x2"
            } else {
                "2x2"
            };
            args.extend([
                "-usage".to_owned(),
                "realtime".to_owned(),
                "-cpu-used".to_owned(),
                "8".to_owned(),
                "-row-mt".to_owned(),
                "1".to_owned(),
                "-tiles".to_owned(),
                tiles.to_owned(),
                "-lag-in-frames".to_owned(),
                "0".to_owned(),
            ]);
        }
        ExportVideoCodec::Rle => {}
    }

    if settings.codec != ExportVideoCodec::Rle {
        args.extend(["-b:v".to_owned(), format!("{kbps}k")]);
        if is_cbr {
            args.extend([
                "-minrate".to_owned(),
                format!("{kbps}k"),
                "-maxrate".to_owned(),
                format!("{kbps}k"),
                "-bufsize".to_owned(),
                format!("{kbps}k"),
            ]);
        } else {
            args.extend([
                "-maxrate".to_owned(),
                format!("{max_vbr_kbps}k"),
                "-bufsize".to_owned(),
                format!("{buf_vbr_kbps}k"),
            ]);
        }
    }

    let effective_fmt = settings.codec.effective_format(settings.format);
    args.extend(["-pix_fmt".to_owned(), pix_fmt.to_owned()]);
    if settings.codec != ExportVideoCodec::Rle {
        args.extend([
            "-color_range".to_owned(),
            "tv".to_owned(),
            "-colorspace".to_owned(),
            "bt709".to_owned(),
            "-color_primaries".to_owned(),
            "bt709".to_owned(),
            "-color_trc".to_owned(),
            "bt709".to_owned(),
        ]);
    }
    let movflags = if effective_fmt == ExportVideoFormat::Mov && settings.codec != ExportVideoCodec::Rle
    {
        "+faststart+write_colr"
    } else {
        "+faststart"
    };
    args.extend([
        "-c:a".to_owned(),
        "aac".to_owned(),
        "-b:a".to_owned(),
        "192k".to_owned(),
        "-ar".to_owned(),
        "48000".to_owned(),
        "-ac".to_owned(),
        "2".to_owned(),
        "-f".to_owned(),
        effective_fmt.ffmpeg_muxer().to_owned(),
        "-movflags".to_owned(),
        movflags.to_owned(),
        output_path.to_string_lossy().into_owned(),
    ]);
    args
}

/// Checks whether the timeline has at least one audible, unmuted audio source matching CapCut 10.0
/// `ExportAudioOptionsPanelModel::enableAudioExport` (`VECreator.dll` `0x18463d860`):
/// - Unmuted non-disabled `Audio` clip with `volume > 0`, OR
/// - Unmuted non-disabled `Video` clip (whose audio was not extracted away) with `volume > 0`
///   and a present audio stream (probed via `ffprobe` when the file exists on disk).
#[must_use]
pub fn timeline_has_audible_audio(state: &EditorWorkspaceState) -> bool {
    // Fast pass: pure Audio clips never require `ffprobe`.
    for clip in &state.timeline_clips {
        if clip.disabled || state.is_track_audio_silenced(clip.track_index) {
            continue;
        }
        if clip.effective_waveform_gain_at(clip.start_secs) <= 1e-4 {
            continue;
        }
        if let Some(asset) = state.media_by_id(clip.media_id) {
            if asset.kind == MediaAssetKind::Audio {
                return true;
            }
        }
    }
    // Second pass: Video clips (and extracted-audio clips backed by a Video asset).
    for clip in &state.timeline_clips {
        if clip.disabled || state.is_track_audio_silenced(clip.track_index) {
            continue;
        }
        if clip.effective_waveform_gain_at(clip.start_secs) <= 1e-4 || clip.quick_tools.audio_extracted {
            continue;
        }
        if let Some(asset) = state.media_by_id(clip.media_id) {
            if asset.kind == MediaAssetKind::Video {
                let p = Path::new(&asset.path);
                if !p.is_file() || probe_has_audio_stream(p) {
                    return true;
                }
            }
        }
    }
    false
}

/// Builds the complete `ffmpeg` argument list for standalone Audio export (`MP3`, `WAV`, `AAC`, `FLAC`)
/// matching CapCut 10.0 (`VECreator.dll` `0x180cb9630`, `cccreator.dll` `TMEncodeMP3Lame` & `TEOnlyAudioWriter`):
/// `44100 Hz`, `2ch` stereo, `16`-bit PCM / `192k` MP3 (`cutoff 21000`) / `192k` ADTS AAC (`twoloop`, `cutoff 21000`) / `s16` FLAC.
#[must_use]
pub fn build_ffmpeg_audio_args(
    snapshot: &ExportTimelineSnapshot,
    audio_format: ExportAudioFormat,
    audio_stream_flags: &[bool],
    output_path: &Path,
) -> Vec<String> {
    let total_dur = snapshot.total_duration_secs.max(0.1);
    let sample_rate = audio_format.sample_rate_hz();
    let channels = audio_format.channels();
    let mut args: Vec<String> = vec![
        "-y".to_owned(),
        "-v".to_owned(),
        "error".to_owned(),
        "-progress".to_owned(),
        "pipe:1".to_owned(),
        "-nostats".to_owned(),
        "-f".to_owned(),
        "lavfi".to_owned(),
        "-t".to_owned(),
        format!("{total_dur:.4}"),
        "-i".to_owned(),
        format!("anullsrc=r={sample_rate}:cl=stereo"),
    ];

    let mut filter_parts: Vec<String> = Vec::new();
    let mut a_labels: Vec<String> = vec!["[0:a]".to_owned()];
    let mut next_input_idx: usize = 1;

    for (idx, clip) in snapshot.clips.iter().enumerate() {
        let clip_has_audio =
            clip.include_audio && audio_stream_flags.get(idx).copied().unwrap_or(false);
        if !clip_has_audio {
            continue;
        }
        let in_idx = next_input_idx;
        next_input_idx += 1;
        let clip_speed = snapshot.clip_basic_fx.get(idx).map_or(1.0_f32, |fx| {
            fx.speed_rate.clamp(
                capcut_core::editor::AUDIO_SPEED_MIN,
                capcut_core::editor::AUDIO_SPEED_MAX,
            )
        });
        let src_read_dur = (clip.duration_secs * f64::from(clip_speed)).max(0.05);
        let enh_wav = snapshot
            .clip_basic_fx
            .get(idx)
            .and_then(|fx| fx.enhanced_audio_path.as_ref())
            .filter(|p| p.is_file());
        if let Some(wav_path) = enh_wav {
            args.extend([
                "-ss".to_owned(),
                "0.0000".to_owned(),
                "-t".to_owned(),
                format!("{src_read_dur:.4}"),
                "-i".to_owned(),
                wav_path.to_string_lossy().into_owned(),
            ]);
        } else {
            args.extend([
                "-ss".to_owned(),
                format!("{:.4}", clip.trim_in_secs),
                "-t".to_owned(),
                format!("{src_read_dur:.4}"),
                "-i".to_owned(),
                clip.path.to_string_lossy().into_owned(),
            ]);
        }
        let delay_ms = (clip.start_secs * 1000.0).round().max(0.0) as u64;
        let alabel = format!("[ac{idx}]");
        let af_extra = snapshot
            .clip_basic_fx
            .get(idx)
            .filter(|fx| !fx.inline_af_filters.is_empty())
            .map(|fx| format!("{},", fx.inline_af_filters.join(",")))
            .unwrap_or_default();
        let change_pitch = snapshot
            .clip_basic_fx
            .get(idx)
            .is_some_and(|fx| fx.change_audio_pitch);
        let voice_af = snapshot
            .clip_basic_fx
            .get(idx)
            .and_then(|fx| {
                if sample_rate >= 48_000 {
                    fx.voice_changer_af_48k.as_deref()
                } else {
                    fx.voice_changer_af_44k.as_deref()
                }
            })
            .map(|f| format!("{f},"))
            .unwrap_or_default();
        let speed_af = capcut_core::editor::audio_speed_ffmpeg_filter(
            clip_speed,
            change_pitch,
            sample_rate,
        )
        .map(|f| format!("{f},"))
        .unwrap_or_default();
        let clip_reversed = snapshot
            .clip_basic_fx
            .get(idx)
            .is_some_and(|fx| fx.reversed && fx.frozen_frame_secs.is_none());
        let rev_af = if clip_reversed { "areverse," } else { "" };
        let boost_lim_af = if clip.volume_linear > 1.05 {
            // Exact CapCut 10.1 `audioeffect.dll` `CLimiterV2` (`0x1801a59b0` / `0x1801a6ef0` /
            // `0x1801a7280`: `threshold = -0.3 dB`, `ceiling = -0.001 dB`, `lookahead = 3.5 ms`,
            // smooth release): `limit=0.995:attack=1.5:release=180` matches CapCut's LUFS/LRA
            // dynamics without low-end intermodulation rumble.
            ",alimiter=limit=0.995:attack=1.5:release=180:level=disabled"
        } else {
            ""
        };
        filter_parts.push(format!(
            "[{in_idx}:a]aresample={sample_rate},aformat=channel_layouts=stereo,{rev_af}{af_extra}{voice_af}{speed_af}volume={:.4}{boost_lim_af},adelay={delay_ms}|{delay_ms},asetpts=PTS-STARTPTS{alabel}",
            clip.volume_linear
        ));
        a_labels.push(alabel);
    }

    let a_inputs = a_labels.concat();
    let a_count = a_labels.len();
    filter_parts.push(format!(
        "{a_inputs}amix=inputs={a_count}:duration=first:dropout_transition=0:normalize=0,atrim=0:{total_dur:.4},asetpts=PTS-STARTPTS[aout]"
    ));

    args.push("-filter_complex".to_owned());
    args.push(filter_parts.join(";"));
    args.extend([
        "-map".to_owned(),
        "[aout]".to_owned(),
        "-t".to_owned(),
        format!("{total_dur:.4}"),
        "-ar".to_owned(),
        sample_rate.to_string(),
        "-ac".to_owned(),
        channels.to_string(),
    ]);
    args.extend(audio_format.ffmpeg_encoder_args());
    args.push(output_path.to_string_lossy().into_owned());
    args
}

/// Builds the complete `ffmpeg` argument list for GIF export matching CapCut Desktop 10.0
/// (`VECreator.dll` `0x184634080` + `0x184c9f25c` + `cccreator.dll` `0x184BBB9C0` + `0x180dd6c98`):
/// - Exact CapCut output dimensions (`16:9` -> `426×240` / `568×320` / `1138×640`)
/// - Exact `10 fps` frame rate (`CAPCUT_GIF_FPS`)
/// - Full clip transform compositing (`scale`, `pos_x`/`pos_y`, `rotate_deg`, `mirror_h`)
/// - Exact CapCut adaptive per-frame 256-color palette filtergraph:
///   `palettegen=max_colors=256:reserve_transparent=1:stats_mode=single` +
///   `paletteuse=new=1:dither=sierra2_4a:alpha_threshold=64`
/// - Exact CapCut GIF encoder & muxer flags: `-c:v gif -gifflags transdiff -loop 0 -f gif`.
#[must_use]
pub fn build_ffmpeg_gif_args(
    snapshot: &ExportTimelineSnapshot,
    gif_res: ExportGifResolution,
    output_path: &Path,
) -> Vec<String> {
    let (out_w, out_h) = gif_res.output_dimensions(snapshot.canvas_aspect_ratio);
    let total_dur = snapshot.total_duration_secs.max(0.1);
    let fps = gif_res.fps();
    let max_colors = gif_res.max_colors();
    let mut args: Vec<String> = vec![
        "-y".to_owned(),
        "-v".to_owned(),
        "error".to_owned(),
        "-progress".to_owned(),
        "pipe:1".to_owned(),
        "-nostats".to_owned(),
        "-f".to_owned(),
        "lavfi".to_owned(),
        "-t".to_owned(),
        format!("{total_dur:.4}"),
        "-i".to_owned(),
        format!("color=c=black:s={out_w}x{out_h}:r={fps}"),
    ];

    let mut filter_parts = vec!["[0:v]format=pix_fmts=rgba[vbase]".to_owned()];
    let mut v_chain = "[vbase]".to_owned();
    let mut next_input_idx: usize = 1;

    for (idx, clip) in snapshot.clips.iter().enumerate() {
        if !clip.include_video {
            continue;
        }
        let in_idx = next_input_idx;
        next_input_idx += 1;
        let clip_speed = snapshot.clip_basic_fx.get(idx).map_or(1.0_f32, |fx| {
            fx.speed_rate.clamp(
                capcut_core::editor::AUDIO_SPEED_MIN,
                capcut_core::editor::AUDIO_SPEED_MAX,
            )
        });
        let src_read_dur = (clip.duration_secs * f64::from(clip_speed)).max(0.05);
        let gif_bfx = snapshot.clip_basic_fx.get(idx).cloned().unwrap_or_default();
        if clip.kind == MediaAssetKind::Photo {
            args.extend([
                "-framerate".to_owned(),
                "1".to_owned(),
                "-loop".to_owned(),
                "1".to_owned(),
                "-t".to_owned(),
                format!("{:.4}", clip.duration_secs),
                "-i".to_owned(),
                clip.path.to_string_lossy().into_owned(),
            ]);
        } else if let Some(frozen_t) = gif_bfx.frozen_frame_secs {
            args.extend([
                "-ss".to_owned(),
                format!("{:.4}", frozen_t.max(0.0)),
                "-i".to_owned(),
                clip.path.to_string_lossy().into_owned(),
            ]);
        } else {
            args.extend([
                "-ss".to_owned(),
                format!("{:.4}", clip.trim_in_secs),
                "-t".to_owned(),
                format!("{src_read_dur:.4}"),
                "-i".to_owned(),
                clip.path.to_string_lossy().into_owned(),
            ]);
        }

        let mut gif_time_prefix = String::new();
        if gif_bfx.frozen_frame_secs.is_some() {
            gif_time_prefix.push_str(&format!(
                "trim=start_frame=0:end_frame=1,tpad=stop_mode=clone:stop_duration={:.4},fps={fps},trim=duration={:.4},",
                clip.duration_secs, clip.duration_secs
            ));
        } else if gif_bfx.reversed {
            gif_time_prefix.push_str("reverse,");
        }
        let gif_crop_prefix = format!(
            "{gif_time_prefix}{}",
            build_ffmpeg_crop_filter(gif_bfx.crop, clip.source_w, clip.source_h)
                .map_or_else(String::new, |cf| format!("{cf},"))
        );
        let (mut vf, ox, oy) = if clip.source_w > 0 && clip.source_h > 0 {
            let sx = (clip.transform.scale_x / 100.0).clamp(0.05, 8.0);
            let sy = if clip.transform.uniform_scale {
                sx
            } else {
                (clip.transform.scale_y / 100.0).clamp(0.05, 8.0)
            };
            let (eff_src_w, eff_src_h) = gif_bfx
                .crop
                .cropped_dimensions(clip.source_w.max(1) as f32, clip.source_h.max(1) as f32);
            let src_ar = eff_src_w / eff_src_h.max(1.0);
            let out_ar = (out_w as f32) / (out_h as f32);
            let (fit_w, fit_h) = if src_ar >= out_ar {
                (out_w as f32, (out_w as f32) / src_ar)
            } else {
                ((out_h as f32) * src_ar, out_h as f32)
            };
            let scaled_w = (((fit_w * sx).round() as u32).clamp(2, out_w * 4) + 1) & !1;
            let scaled_h = (((fit_h * sy).round() as u32).clamp(2, out_h * 4) + 1) & !1;
            let unit = fit_w / eff_src_w.max(1.0);
            let ox = (clip.transform.pos_x * unit).round() as i32;
            let oy = (-clip.transform.pos_y * unit).round() as i32;
            (
                format!("[{in_idx}:v]{gif_crop_prefix}scale={scaled_w}:{scaled_h}:flags=lanczos,format=pix_fmts=rgba"),
                ox,
                oy,
            )
        } else {
            (
                format!(
                    "[{in_idx}:v]{gif_crop_prefix}scale={out_w}:{out_h}:force_original_aspect_ratio=decrease:flags=lanczos,format=pix_fmts=rgba"
                ),
                0,
                0,
            )
        };
        if clip.mirror_h {
            vf.push_str(",hflip");
        }
        if clip.transform.rotate_deg.abs() > 0.05 {
            let rad = clip.transform.rotate_deg.to_radians();
            vf.push_str(&format!(
                ",rotate={rad:.6}:c=none:ow=rotw({rad:.6}):oh=roth({rad:.6})"
            ));
        }
        if (clip_speed - 1.0).abs() > 1e-3 && clip.kind == MediaAssetKind::Video {
            vf.push_str(&format!(
                ",setpts=(PTS-STARTPTS)/{clip_speed:.5}+{:.4}/TB[vc{idx}]",
                clip.start_secs
            ));
        } else {
            vf.push_str(&format!(
                ",setpts=PTS-STARTPTS+{:.4}/TB[vc{idx}]",
                clip.start_secs
            ));
        }
        filter_parts.push(vf);

        let x_expr = if ox >= 0 {
            format!("(W-w)/2+{ox}")
        } else {
            format!("(W-w)/2{ox}")
        };
        let y_expr = if oy >= 0 {
            format!("(H-h)/2+{oy}")
        } else {
            format!("(H-h)/2{oy}")
        };
        let next_v = format!("[vo{idx}]");
        filter_parts.push(format!(
            "{v_chain}[vc{idx}]overlay=x={x_expr}:y={y_expr}:enable='between(t,{:.4},{:.4})':eof_action=pass:format=rgb{next_v}",
            clip.start_secs,
            clip.start_secs + clip.duration_secs
        ));
        v_chain = next_v;
    }

    filter_parts.push(format!(
        "{v_chain}fps={fps},format=pix_fmts=rgba,split[ga][gb];[ga]palettegen=max_colors={max_colors}:reserve_transparent=1:stats_mode=single[pal];[gb][pal]paletteuse=new=1:dither=sierra2_4a:alpha_threshold=64[gout]"
    ));
    args.push("-filter_complex".to_owned());
    args.push(filter_parts.join(";"));
    args.extend([
        "-map".to_owned(),
        "[gout]".to_owned(),
        "-t".to_owned(),
        format!("{total_dur:.4}"),
        "-c:v".to_owned(),
        "gif".to_owned(),
        "-gifflags".to_owned(),
        "transdiff".to_owned(),
        "-loop".to_owned(),
        "0".to_owned(),
        "-f".to_owned(),
        "gif".to_owned(),
        output_path.to_string_lossy().into_owned(),
    ]);
    args
}

/// Matches CapCut 10.0 `ExportSubtitleOptionsPanelModel::allowToExportSubtitles`
/// (`VECreator.dll` `0x184718013..0x184718054` + `SubtitleManagerImpl` `0x1816271f2`):
/// returns `true` only when the caption track is visible and contains at least one visible,
/// non-empty caption clip.
#[must_use]
pub fn timeline_has_exportable_captions(state: &EditorWorkspaceState) -> bool {
    !state.caption_track_hidden
        && state
            .caption_clips
            .iter()
            .any(|c| !c.hidden && !c.text.trim().is_empty())
}

/// Formats all visible, non-empty timeline caption clips as CapCut 10.0 UTF-8 `.srt` or `.txt`
/// (`cccreator.dll` `TESrtSubtitleWriter` / `TETxtSubtitleWriter`), returning `None` if no
/// exportable captions exist.
#[must_use]
pub fn format_exportable_captions(
    state: &EditorWorkspaceState,
    format: ExportCaptionFormat,
) -> Option<String> {
    if !timeline_has_exportable_captions(state) {
        return None;
    }
    let content = match format {
        ExportCaptionFormat::Srt => timeline::format_captions_as_srt(&state.caption_clips),
        ExportCaptionFormat::Txt => timeline::format_captions_as_txt(&state.caption_clips),
    };
    (!content.is_empty()).then_some(content)
}

/// Loads `(checked, format)` for `[SubtitleExport]` from an INI file, defaulting to
/// `(false, ExportCaptionFormat::Srt)` (`VECreator.dll` `0x18471771d` & `0x184717867`).
#[cfg(test)]
fn load_subtitle_export_prefs_from_ini(path: &Path) -> (bool, ExportCaptionFormat) {
    let prefs = load_export_prefs_from_ini(path);
    (prefs.captions_checked, prefs.caption_format)
}

/// Persists `[SubtitleExport]` (`checked`, `currentIndex`: `0 = SRT`, `1 = TXT`) to `path`
/// while preserving any unrelated sections in the file.
#[cfg(test)]
fn save_subtitle_export_prefs_to_ini(path: &Path, checked: bool, format: ExportCaptionFormat) {
    let mut prefs = load_export_prefs_from_ini(path);
    prefs.captions_checked = checked;
    prefs.caption_format = format;
    save_export_prefs_to_ini(path, &prefs);
}

/// Formats a fallback UTF-8 `.srt` or `.txt` caption block (used by unit tests).
#[cfg(test)]
#[must_use]
pub fn build_caption_export_content(
    title: &str,
    duration_secs: f64,
    format: ExportCaptionFormat,
) -> String {
    let end_ms = (duration_secs.max(0.1) * 1000.0).round() as u64;
    let h = end_ms / 3_600_000;
    let m = (end_ms % 3_600_000) / 60_000;
    let s = (end_ms % 60_000) / 1_000;
    let ms = end_ms % 1_000;
    match format {
        ExportCaptionFormat::Srt => {
            format!("1\n00:00:00,000 --> {h:02}:{m:02}:{s:02},{ms:03}\n{title}\n")
        }
        ExportCaptionFormat::Txt => format!("{title}\n"),
    }
}

fn probe_has_audio_stream(path: &Path) -> bool {
    fast_pipeline::probe_has_audio_stream_cached(path)
}

#[allow(clippy::too_many_arguments)]
fn run_single_ffmpeg_task(
    args: &[String],
    total_dur_secs: f64,
    task_idx: usize,
    task_count: usize,
    stage_label: &str,
    started_at: Instant,
    cancel_flag: &Arc<AtomicBool>,
    tx: &mpsc::Sender<ExportWorkerEvent>,
    ctx: &egui::Context,
) -> Result<(), String> {
    let mut child = hidden_command("ffmpeg")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to start FFmpeg: {e}"))?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let stderr_handle = std::thread::spawn(move || {
        let mut buf = String::new();
        if let Some(err) = stderr {
            let mut r = BufReader::new(err);
            let _ = std::io::Read::read_to_string(&mut r, &mut buf);
        }
        buf
    });

    let progress_tx = tx.clone();
    let progress_ctx = ctx.clone();
    let progress_label = stage_label.to_owned();
    let progress_cancel = Arc::clone(cancel_flag);
    let stdout_handle = std::thread::spawn(move || {
        let Some(out) = stdout else {
            return;
        };
        let reader = BufReader::new(out);
        let dur_us = (total_dur_secs.max(0.1) * 1_000_000.0).max(1.0);
        let mut max_overall: f32 = 0.0;
        for line in reader.lines().map_while(Result::ok) {
            if progress_cancel.load(Ordering::Relaxed) {
                break;
            }
            if let Some(val) = line.strip_prefix("out_time_us=") {
                if let Ok(us) = val.trim().parse::<f64>() {
                    let task_frac = (us / dur_us).clamp(0.0, 0.99);
                    let overall = (((task_idx as f32) + task_frac as f32)
                        / (task_count.max(1) as f32))
                        .clamp(0.0, 0.995)
                        .max(max_overall);
                    max_overall = overall;
                    let _ = progress_tx.send(ExportWorkerEvent::Progress {
                        progress: overall,
                        elapsed_secs: started_at.elapsed().as_secs_f64(),
                        stage_label: progress_label.clone(),
                    });
                    progress_ctx.request_repaint();
                }
            }
        }
    });

    let status = loop {
        if cancel_flag.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = stdout_handle.join();
            let _ = stderr_handle.join();
            return Err("Export canceled".to_owned());
        }
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => std::thread::sleep(Duration::from_millis(25)),
            Err(e) => {
                let _ = child.kill();
                let _ = stdout_handle.join();
                let _ = stderr_handle.join();
                return Err(format!("FFmpeg wait error: {e}"));
            }
        }
    };

    let _ = stdout_handle.join();
    let err_txt = stderr_handle.join().unwrap_or_default();
    if !status.success() {
        let detail = err_txt
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("Unknown FFmpeg encoding error");
        return Err(detail.to_owned());
    }
    Ok(())
}

/// Prepares any long reversed video clips (`> EXPORT_INLINE_REVERSE_MAX_SECS`, `6.0s`) via our
/// zero-OOM all-core GOP-split parallel reverser so FFmpeg's inline `-vf reverse` never exhausts
/// RAM on long 1080p/4K footage. Short reversed clips (`<= 6.0s`) stay single-pass inline lossless.
pub(crate) fn prepare_long_reversed_clips_for_export(
    snapshot: &mut ExportTimelineSnapshot,
    cancel_flag: &Arc<AtomicBool>,
) {
    let n = snapshot.clips.len().min(snapshot.clip_basic_fx.len());
    for i in 0..n {
        if cancel_flag.load(Ordering::Relaxed) {
            return;
        }
        let fx = &snapshot.clip_basic_fx[i];
        let clip = &snapshot.clips[i];
        if !fx.reversed
            || fx.frozen_frame_secs.is_some()
            || clip.kind != MediaAssetKind::Video
        {
            continue;
        }
        let speed = f64::from(fx.speed_rate.clamp(0.1, 100.0));
        let src_span = (clip.duration_secs * speed).max(0.05);
        if src_span <= crate::editor::reverse_worker::EXPORT_INLINE_REVERSE_MAX_SECS {
            continue;
        }
        let trim_in = clip.trim_in_secs.max(0.0);
        let trim_out = trim_in + src_span;
        if let Some(rev_mp4) = crate::editor::reverse_worker::ensure_reversed_video_for_export(
            &clip.path,
            trim_in,
            trim_out,
            cancel_flag,
        ) {
            snapshot.clips[i].path = rev_mp4;
            snapshot.clips[i].trim_in_secs = 0.0;
            snapshot.clip_basic_fx[i].reversed = false;
        }
    }
}

fn start_export_job(
    dialog: &mut ExportDialogState,
    state: &EditorWorkspaceState,
    ctx: egui::Context,
) {
    dialog.settings.title = clean_export_title_on_blur(&dialog.settings.title);
    if dialog.settings.bitrate_mode == ExportBitrateMode::Custom {
        clean_custom_bitrate_input(&mut dialog.settings);
    }
    dialog.persist_current_prefs();
    let mut snapshot =
        build_timeline_export_snapshot_for_clips(state, dialog.selected_clip_ids.as_deref());
    let caption_clips: Vec<timeline::CaptionClip> = if state.caption_track_hidden {
        Vec::new()
    } else {
        state
            .caption_clips
            .iter()
            .filter(|c| !c.hidden && !c.text.trim().is_empty())
            .cloned()
            .collect()
    };
    dialog.settings.canvas_aspect_ratio = snapshot.canvas_aspect_ratio;
    let settings = dialog.settings.clone();
    let video_sig = compute_video_export_signature(&snapshot, &settings);
    let matched_pre_render = if settings.video_enabled {
        dialog.pre_render.take_matching(video_sig)
    } else {
        dialog.pre_render.cancel_and_clear();
        None
    };

    let (tx, rx) = mpsc::channel();
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let cancel_worker = Arc::clone(&cancel_flag);
    let started_at = Instant::now();

    dialog.worker_rx = Some(rx);
    dialog.cancel_flag = Some(cancel_flag);
    dialog.started_at = Some(started_at);
    dialog.last_export_duration_secs = snapshot.total_duration_secs;
    dialog.open_combo = None;
    dialog.cover_selector.close();
    dialog.finish_share.reset_for_new_export(&dialog.settings.title);
    dialog.stage = ExportUiStage::Compiling {
        progress: 0.0,
        elapsed_secs: 0.0,
        stage_label: "Exporting".to_owned(),
    };

    let cache_scope = crate::editor::active_project_cache_scope();
    std::thread::spawn(move || {
        crate::editor::pin_worker_thread_cache_scope(&cache_scope);
        let out_dir = if settings.export_with_dir() {
            PathBuf::from(&settings.export_dir).join(clean_export_title_on_blur(&settings.title))
        } else {
            PathBuf::from(&settings.export_dir)
        };
        if let Err(e) = std::fs::create_dir_all(&out_dir) {
            if let Some(pre) = matched_pre_render {
                pre.cancel();
                let _ = std::fs::remove_file(&pre.temp_path);
            }
            let _ = tx.send(ExportWorkerEvent::Finished {
                exported_paths: Vec::new(),
                total_bytes: 0,
                elapsed_secs: started_at.elapsed().as_secs_f64(),
                error: Some(format!("Cannot create export folder: {e}")),
            });
            ctx.request_repaint();
            return;
        }
        let target_dir_str = out_dir.to_string_lossy().into_owned();

        let do_captions = settings.captions_enabled && !caption_clips.is_empty();
        let video_count = usize::from(settings.video_enabled);
        let audio_count = usize::from(settings.audio_enabled);
        let gif_count = usize::from(settings.gif_enabled);
        let caption_count = usize::from(do_captions);
        let task_count = (video_count + audio_count + gif_count + caption_count).max(1);
        if settings.captions_enabled
            && !do_captions
            && video_count == 0
            && audio_count == 0
            && gif_count == 0
        {
            let _ = tx.send(ExportWorkerEvent::Finished {
                exported_paths: Vec::new(),
                total_bytes: 0,
                elapsed_secs: started_at.elapsed().as_secs_f64(),
                error: Some("No captions on timeline to export.".to_owned()),
            });
            ctx.request_repaint();
            return;
        }

        let mut exported_paths = Vec::new();
        let mut total_bytes = 0_u64;
        let mut task_idx = 0_usize;
        let mut cached_audio_flags: Option<Vec<bool>> = None;

        // 1. Video export: try CapCut `ExportSilentHelper` pre-render hit first (instant atomic
        //    move or seamless live-encode attach), then fall back to extreme-speed hardware/tuned encode.
        if settings.video_enabled {
            let ext = settings.codec.effective_format(settings.format).extension();
            let path = resolve_output_file_path(&target_dir_str, &settings.title, ext);
            let mut completed_via_pre_render = false;

            if let Some(pre_job) = matched_pre_render {
                let progress_tx = tx.clone();
                let progress_ctx = ctx.clone();
                let pre_ready = pre_job.wait_until_ready(&cancel_worker, |p| {
                    let overall = (((task_idx as f32) + p) / (task_count as f32)).clamp(0.0, 0.995);
                    let _ = progress_tx.send(ExportWorkerEvent::Progress {
                        progress: overall,
                        elapsed_secs: started_at.elapsed().as_secs_f64(),
                        stage_label: "Exporting".to_owned(),
                    });
                    progress_ctx.request_repaint();
                });
                if cancel_worker.load(Ordering::Relaxed) {
                    let _ = std::fs::remove_file(&pre_job.temp_path);
                    let _ = tx.send(ExportWorkerEvent::Finished {
                        exported_paths,
                        total_bytes,
                        elapsed_secs: started_at.elapsed().as_secs_f64(),
                        error: Some("Export canceled".to_owned()),
                    });
                    ctx.request_repaint();
                    return;
                }
                if let Some(temp_path) = pre_ready {
                    match fast_pipeline::move_pre_rendered_file(&temp_path, &path) {
                        Ok(()) => {
                            completed_via_pre_render = true;
                        }
                        Err(_) => {
                            let _ = std::fs::remove_file(&temp_path);
                        }
                    }
                }
            }

            if !completed_via_pre_render {
                let _ = tx.send(ExportWorkerEvent::Progress {
                    progress: (task_idx as f32) / (task_count as f32),
                    elapsed_secs: started_at.elapsed().as_secs_f64(),
                    stage_label: "Exporting".to_owned(),
                });
                ctx.request_repaint();

                prepare_long_reversed_clips_for_export(&mut snapshot, &cancel_worker);
                let audio_flags = cached_audio_flags.get_or_insert_with(|| {
                    snapshot
                        .clips
                        .iter()
                        .map(|c| c.include_audio && probe_has_audio_stream(&c.path))
                        .collect()
                });
                let hw_caps = fast_pipeline::get_or_probe_hw_capabilities();
                let plan = build_video_export_plan_fast(
                    &snapshot,
                    &settings,
                    audio_flags,
                    &path,
                    hw_caps,
                    true,
                );
                let mut res = run_single_ffmpeg_task(
                    &plan.args,
                    snapshot.total_duration_secs,
                    task_idx,
                    task_count,
                    "Exporting",
                    started_at,
                    &cancel_worker,
                    &tx,
                    &ctx,
                );
                // Safe automatic re-encode fallback if SmartCodec stream-copy hits an unusual container.
                let mut attempted_hw_reencode = !plan.tier.is_stream_copy();
                let was_stream_copy = plan.tier.is_stream_copy();
                drop(plan);
                if res.is_err() && !cancel_worker.load(Ordering::Relaxed) && was_stream_copy {
                    let _ = std::fs::remove_file(&path);
                    let reencode_plan = build_video_export_plan_fast(
                        &snapshot,
                        &settings,
                        audio_flags,
                        &path,
                        hw_caps,
                        false,
                    );
                    attempted_hw_reencode = true;
                    res = run_single_ffmpeg_task(
                        &reencode_plan.args,
                        snapshot.total_duration_secs,
                        task_idx,
                        task_count,
                        "Exporting",
                        started_at,
                        &cancel_worker,
                        &tx,
                        &ctx,
                    );
                }
                // Safe automatic software retry if a GPU HW encoder rejected unusual clip dimensions/format.
                if res.is_err()
                    && !cancel_worker.load(Ordering::Relaxed)
                    && attempted_hw_reencode
                    && hw_caps != ExportHwCapabilities::default()
                {
                    let _ = std::fs::remove_file(&path);
                    let sw_plan = build_video_export_plan_fast(
                        &snapshot,
                        &settings,
                        audio_flags,
                        &path,
                        ExportHwCapabilities::default(),
                        false,
                    );
                    res = run_single_ffmpeg_task(
                        &sw_plan.args,
                        snapshot.total_duration_secs,
                        task_idx,
                        task_count,
                        "Exporting",
                        started_at,
                        &cancel_worker,
                        &tx,
                        &ctx,
                    );
                }
                if let Err(err) = res {
                    let _ = std::fs::remove_file(&path);
                    let _ = tx.send(ExportWorkerEvent::Finished {
                        exported_paths,
                        total_bytes,
                        elapsed_secs: started_at.elapsed().as_secs_f64(),
                        error: Some(err),
                    });
                    ctx.request_repaint();
                    return;
                }
            }
            if let Ok(meta) = std::fs::metadata(&path) {
                total_bytes = total_bytes.saturating_add(meta.len());
            }
            exported_paths.push(path);
            task_idx += 1;
        }

        // 2. Audio-only export task
        if settings.audio_enabled {
            let path = resolve_output_file_path(
                &target_dir_str,
                &settings.title,
                settings.audio_format.extension(),
            );
            let stage_lbl = if settings.video_enabled {
                "Exporting audio"
            } else {
                "Exporting"
            };
            let _ = tx.send(ExportWorkerEvent::Progress {
                progress: (task_idx as f32) / (task_count as f32),
                elapsed_secs: started_at.elapsed().as_secs_f64(),
                stage_label: stage_lbl.to_owned(),
            });
            ctx.request_repaint();
            let audio_flags = cached_audio_flags.get_or_insert_with(|| {
                snapshot
                    .clips
                    .iter()
                    .map(|c| c.include_audio && probe_has_audio_stream(&c.path))
                    .collect()
            });
            let args =
                build_ffmpeg_audio_args(&snapshot, settings.audio_format, audio_flags, &path);
            if let Err(err) = run_single_ffmpeg_task(
                &args,
                snapshot.total_duration_secs,
                task_idx,
                task_count,
                stage_lbl,
                started_at,
                &cancel_worker,
                &tx,
                &ctx,
            ) {
                let _ = std::fs::remove_file(&path);
                let _ = tx.send(ExportWorkerEvent::Finished {
                    exported_paths,
                    total_bytes,
                    elapsed_secs: started_at.elapsed().as_secs_f64(),
                    error: Some(err),
                });
                ctx.request_repaint();
                return;
            }
            if let Ok(meta) = std::fs::metadata(&path) {
                total_bytes = total_bytes.saturating_add(meta.len());
            }
            exported_paths.push(path);
            task_idx += 1;
        }

        // 3. GIF export task
        if settings.gif_enabled {
            let path = resolve_output_file_path(&target_dir_str, &settings.title, "gif");
            let stage_lbl = if settings.video_enabled || settings.audio_enabled {
                "Exporting GIF"
            } else {
                "Exporting"
            };
            let _ = tx.send(ExportWorkerEvent::Progress {
                progress: (task_idx as f32) / (task_count as f32),
                elapsed_secs: started_at.elapsed().as_secs_f64(),
                stage_label: stage_lbl.to_owned(),
            });
            ctx.request_repaint();
            let args = build_ffmpeg_gif_args(&snapshot, settings.gif_resolution, &path);
            if let Err(err) = run_single_ffmpeg_task(
                &args,
                snapshot.total_duration_secs,
                task_idx,
                task_count,
                stage_lbl,
                started_at,
                &cancel_worker,
                &tx,
                &ctx,
            ) {
                let _ = std::fs::remove_file(&path);
                let _ = tx.send(ExportWorkerEvent::Finished {
                    exported_paths,
                    total_bytes,
                    elapsed_secs: started_at.elapsed().as_secs_f64(),
                    error: Some(err),
                });
                ctx.request_repaint();
                return;
            }
            if let Ok(meta) = std::fs::metadata(&path) {
                total_bytes = total_bytes.saturating_add(meta.len());
            }
            exported_paths.push(path);
            task_idx += 1;
        }

        // 4. Captions export task
        if do_captions {
            let stage_lbl = if task_idx > 0 {
                "Exporting captions"
            } else {
                "Exporting"
            };
            let _ = tx.send(ExportWorkerEvent::Progress {
                progress: ((task_idx as f32) + 0.5) / (task_count as f32),
                elapsed_secs: started_at.elapsed().as_secs_f64(),
                stage_label: stage_lbl.to_owned(),
            });
            ctx.request_repaint();

            let cap_path = resolve_output_file_path(
                &target_dir_str,
                &settings.title,
                settings.caption_format.extension(),
            );
            let content = match settings.caption_format {
                ExportCaptionFormat::Srt => timeline::format_captions_as_srt(&caption_clips),
                ExportCaptionFormat::Txt => timeline::format_captions_as_txt(&caption_clips),
            };
            if let Err(e) = std::fs::write(&cap_path, content.as_bytes()) {
                let _ = tx.send(ExportWorkerEvent::Finished {
                    exported_paths,
                    total_bytes,
                    elapsed_secs: started_at.elapsed().as_secs_f64(),
                    error: Some(format!("Failed writing captions: {e}")),
                });
                ctx.request_repaint();
                return;
            }
            let _ = tx.send(ExportWorkerEvent::Progress {
                progress: 1.0,
                elapsed_secs: started_at.elapsed().as_secs_f64(),
                stage_label: stage_lbl.to_owned(),
            });
            ctx.request_repaint();
            total_bytes = total_bytes.saturating_add(content.len() as u64);
            exported_paths.push(cap_path);
        }

        let _ = tx.send(ExportWorkerEvent::Finished {
            exported_paths,
            total_bytes,
            elapsed_secs: started_at.elapsed().as_secs_f64(),
            error: None,
        });
        ctx.request_repaint();
    });
}

fn spawn_cover_frame_decode(
    dialog: &mut ExportDialogState,
    state: &EditorWorkspaceState,
    secs: f64,
    ctx: egui::Context,
) {
    let mut target: Option<(PathBuf, f64, MediaAssetKind)> = None;
    for clip in state.timeline_clips.iter().rev() {
        if clip.disabled || state.is_track_hidden(clip.track_index) {
            continue;
        }
        if secs >= clip.start_secs && secs <= clip.end_secs() + 1e-4 {
            if let Some(asset) = state.media_by_id(clip.media_id) {
                if matches!(asset.kind, MediaAssetKind::Video | MediaAssetKind::Photo) {
                    let src_t = (clip.trim_in_secs + (secs - clip.start_secs)).max(0.0);
                    target = Some((PathBuf::from(&asset.path), src_t, asset.kind));
                    break;
                }
            }
        }
    }
    let Some((path, src_t, kind)) = target else {
        return;
    };
    let (tx, rx) = mpsc::channel();
    dialog.cover_rx = Some(rx);
    std::thread::spawn(move || {
        let mut cmd = hidden_command("ffmpeg");
        cmd.arg("-v").arg("error");
        if kind == MediaAssetKind::Video {
            cmd.arg("-ss").arg(format!("{src_t:.3}"));
        }
        cmd.arg("-i").arg(&path).args([
            "-frames:v",
            "1",
            "-vf",
            "scale='min(640,iw)':'min(640,ih)':force_original_aspect_ratio=decrease",
            "-f",
            "image2pipe",
            "-vcodec",
            "png",
            "-",
        ]);
        if let Ok(out) = cmd.output() {
            if out.status.success() && !out.stdout.is_empty() {
                if let Ok(icon) = eframe::icon_data::from_png_bytes(&out.stdout) {
                    let img = egui::ColorImage::from_rgba_unmultiplied(
                        [icon.width as usize, icon.height as usize],
                        &icon.rgba,
                    );
                    let _ = tx.send(img);
                    ctx.request_repaint();
                }
            }
        }
    });
}

/// Opens Windows Explorer selecting the exported file (or opening the export directory).
pub fn open_export_folder(exported_paths: &[PathBuf], fallback_dir: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        if let Some(first) = exported_paths.first() {
            if first.exists() {
                let win_path = first.to_string_lossy().replace('/', "\\");
                let arg = format!("/select,{win_path}");
                return std::process::Command::new("explorer.exe")
                    .arg(arg)
                    .spawn()
                    .is_ok();
            }
        }
        let dir_win = fallback_dir.replace('/', "\\");
        let dir = Path::new(&dir_win);
        if dir.exists() {
            return std::process::Command::new("explorer.exe")
                .arg(dir)
                .spawn()
                .is_ok();
        }
        false
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (exported_paths, fallback_dir);
        false
    }
}

/// Launches the modern Windows Explorer folder picker (`IFileOpenDialog` + `FOS_PICKFOLDERS`,
/// matching CapCut Desktop 10.0 `"Select exporting path"`) on a background thread.
fn pick_export_folder_async(dialog: &mut ExportDialogState, ctx: egui::Context) {
    if dialog.folder_rx.is_some() {
        return;
    }
    let initial_dir = dialog.settings.export_dir.clone();
    let (tx, rx) = mpsc::channel();
    dialog.folder_rx = Some(rx);
    #[cfg(target_os = "windows")]
    let owner_hwnd = current_active_hwnd_win32();

    std::thread::spawn(move || {
        #[cfg(target_os = "windows")]
        let chosen = pick_folder_vista_win32(owner_hwnd, &initial_dir);
        #[cfg(not(target_os = "windows"))]
        let chosen: Option<String> = {
            let _ = initial_dir;
            None
        };
        if let Some(dir) = chosen {
            let _ = tx.send(dir);
            ctx.request_repaint();
        }
    });
}

/// Opens the modern Windows Explorer folder picker (`IFileOpenDialog` + `FOS_PICKFOLDERS`)
/// synchronously (intended to be called from a background thread).
pub(crate) fn pick_folder_blocking(initial_dir: &str) -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        let owner_hwnd = current_active_hwnd_win32();
        pick_folder_vista_win32(owner_hwnd, initial_dir)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = initial_dir;
        None
    }
}

#[cfg(target_os = "windows")]
fn current_active_hwnd_win32() -> isize {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetActiveWindow() -> isize;
    }
    // SAFETY: `GetActiveWindow` takes no arguments and returns HWND or 0.
    unsafe { GetActiveWindow() }
}

/// Modern Windows Vista+ COM `IFileOpenDialog` (`FOS_PICKFOLDERS`) matching CapCut's
/// `"Select exporting path"` Explorer folder browser with sidebar, address bar, and `Select Folder`.
#[cfg(target_os = "windows")]
fn pick_folder_vista_win32(owner_hwnd: isize, initial_dir: &str) -> Option<String> {
    use core::ffi::c_void;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    const CLSID_FILE_OPEN_DIALOG: Guid = Guid {
        data1: 0xdc1c_5a9c,
        data2: 0xe88a,
        data3: 0x4dde,
        data4: [0xa5, 0xa1, 0x60, 0xf8, 0x2a, 0x20, 0xae, 0xf7],
    };
    const IID_IFILE_DIALOG: Guid = Guid {
        data1: 0x42f8_5136,
        data2: 0xdb7e,
        data3: 0x439c,
        data4: [0x85, 0xf1, 0xe4, 0x07, 0x5d, 0x13, 0x5f, 0xc8],
    };
    const IID_ISHELL_ITEM: Guid = Guid {
        data1: 0x4382_6d1e,
        data2: 0xe718,
        data3: 0x42ee,
        data4: [0xbc, 0x55, 0xa1, 0xe2, 0x61, 0xc3, 0x7b, 0xfe],
    };

    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    const CLSCTX_INPROC_SERVER: u32 = 0x1;
    const FOS_PICKFOLDERS: u32 = 0x0000_0020;
    const FOS_FORCEFILESYSTEM: u32 = 0x0000_0040;
    const FOS_PATHMUSTEXIST: u32 = 0x0000_0800;
    const SIGDN_FILESYSPATH: u32 = 0x8005_8000;

    #[repr(C)]
    struct ComObj {
        vtbl: *const *const c_void,
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(pv_reserved: *mut c_void, dw_coinit: u32) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(
            rclsid: *const Guid,
            p_unk_outer: *mut c_void,
            dw_cls_context: u32,
            riid: *const Guid,
            ppv: *mut *mut c_void,
        ) -> i32;
        fn CoTaskMemFree(pv: *mut c_void);
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHCreateItemFromParsingName(
            psz_path: *const u16,
            pbc: *mut c_void,
            riid: *const Guid,
            ppv: *mut *mut c_void,
        ) -> i32;
    }

    // SAFETY: Vtable indices verified against MinGW `shobjidl.h` (`IFileDialogVtbl` & `IShellItemVtbl`).
    unsafe {
        let co_hr = CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED);
        let mut raw_dlg: *mut c_void = std::ptr::null_mut();
        let hr = CoCreateInstance(
            &CLSID_FILE_OPEN_DIALOG,
            std::ptr::null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_IFILE_DIALOG,
            &mut raw_dlg,
        );
        if hr < 0 || raw_dlg.is_null() {
            if co_hr >= 0 {
                CoUninitialize();
            }
            return None;
        }
        let dlg = raw_dlg as *mut ComObj;
        let vtbl = (*dlg).vtbl;

        type ReleaseFn = unsafe extern "system" fn(*mut ComObj) -> u32;
        type ShowFn = unsafe extern "system" fn(*mut ComObj, isize) -> i32;
        type SetOptionsFn = unsafe extern "system" fn(*mut ComObj, u32) -> i32;
        type GetOptionsFn = unsafe extern "system" fn(*mut ComObj, *mut u32) -> i32;
        type SetFolderFn = unsafe extern "system" fn(*mut ComObj, *mut ComObj) -> i32;
        type SetTitleFn = unsafe extern "system" fn(*mut ComObj, *const u16) -> i32;
        type GetResultFn = unsafe extern "system" fn(*mut ComObj, *mut *mut ComObj) -> i32;
        type GetDisplayNameFn =
            unsafe extern "system" fn(*mut ComObj, u32, *mut *mut u16) -> i32;

        let release_dlg: ReleaseFn = std::mem::transmute(*vtbl.add(2));
        let show_dlg: ShowFn = std::mem::transmute(*vtbl.add(3));
        let set_opts: SetOptionsFn = std::mem::transmute(*vtbl.add(9));
        let get_opts: GetOptionsFn = std::mem::transmute(*vtbl.add(10));
        let set_folder: SetFolderFn = std::mem::transmute(*vtbl.add(12));
        let set_title: SetTitleFn = std::mem::transmute(*vtbl.add(17));
        let get_result: GetResultFn = std::mem::transmute(*vtbl.add(20));

        let mut opts: u32 = 0;
        if get_opts(dlg, &mut opts) >= 0 {
            let _ = set_opts(dlg, opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST);
        }

        let title_w: Vec<u16> = "Select exporting path\0".encode_utf16().collect();
        let _ = set_title(dlg, title_w.as_ptr());

        // Pre-navigate to `initial_dir` when it exists on disk.
        let win_init = initial_dir.replace('/', "\\");
        if !win_init.trim().is_empty() && Path::new(&win_init).is_dir() {
            let init_w: Vec<u16> = win_init.encode_utf16().chain(std::iter::once(0)).collect();
            let mut folder_raw: *mut c_void = std::ptr::null_mut();
            if SHCreateItemFromParsingName(
                init_w.as_ptr(),
                std::ptr::null_mut(),
                &IID_ISHELL_ITEM,
                &mut folder_raw,
            ) >= 0
                && !folder_raw.is_null()
            {
                let folder_item = folder_raw as *mut ComObj;
                let _ = set_folder(dlg, folder_item);
                let rel_item: ReleaseFn = std::mem::transmute(*(*folder_item).vtbl.add(2));
                rel_item(folder_item);
            }
        }

        let mut picked: Option<String> = None;
        if show_dlg(dlg, owner_hwnd) >= 0 {
            let mut item: *mut ComObj = std::ptr::null_mut();
            if get_result(dlg, &mut item) >= 0 && !item.is_null() {
                let item_vtbl = (*item).vtbl;
                let rel_item: ReleaseFn = std::mem::transmute(*item_vtbl.add(2));
                let get_name: GetDisplayNameFn = std::mem::transmute(*item_vtbl.add(5));
                let mut pwstr: *mut u16 = std::ptr::null_mut();
                if get_name(item, SIGDN_FILESYSPATH, &mut pwstr) >= 0 && !pwstr.is_null() {
                    let mut len = 0_usize;
                    while *pwstr.add(len) != 0 {
                        len += 1;
                    }
                    let slice = std::slice::from_raw_parts(pwstr, len);
                    let path_str = OsString::from_wide(slice)
                        .to_string_lossy()
                        .replace('\\', "/");
                    if !path_str.is_empty() {
                        picked = Some(path_str);
                    }
                    CoTaskMemFree(pwstr as *mut c_void);
                }
                rel_item(item);
            }
        }

        release_dlg(dlg);
        if co_hr >= 0 {
            CoUninitialize();
        }
        picked
    }
}

/// Renders the CapCut Desktop 10.0 `Export` modal (`720×667`) when `dialog.open` is true.
/// Returns an optional toast message for the Editor workspace shell.
#[allow(clippy::too_many_arguments)]
pub fn show_export_dialog(
    ui: &mut egui::Ui,
    parent_rect: Rect,
    state: &EditorWorkspaceState,
    dialog: &mut ExportDialogState,
    media_textures: &std::collections::HashMap<u64, egui::TextureHandle>,
    player_live_texture: Option<&(u64, egui::TextureHandle)>,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) -> Option<String> {
    if !dialog.open {
        return None;
    }
    dialog.poll_async(ui.ctx());
    if dialog.cover_texture.is_none() && dialog.cover_rx.is_none() {
        if let Some(ref custom_path) = dialog.custom_cover_path {
            let p = PathBuf::from(custom_path);
            if p.is_file() {
                let (tx, rx) = mpsc::channel();
                dialog.cover_rx = Some(rx);
                let ctx_c = ui.ctx().clone();
                std::thread::spawn(move || {
                    if let Ok(bytes) = std::fs::read(&p) {
                        if let Ok(icon) = eframe::icon_data::from_png_bytes(&bytes) {
                            let img = egui::ColorImage::from_rgba_unmultiplied(
                                [icon.width as usize, icon.height as usize],
                                &icon.rgba,
                            );
                            let _ = tx.send(img);
                            ctx_c.request_repaint();
                            return;
                        }
                    }
                    if let Some(img) = crate::cover_selector::decode_single_frame_png(
                        &p,
                        0.0,
                        MediaAssetKind::Photo,
                        720,
                    ) {
                        let _ = tx.send(img);
                        ctx_c.request_repaint();
                    }
                });
            }
        }
    }
    if matches!(dialog.stage, ExportUiStage::Home) {
        let clip_filter = dialog.selected_clip_ids.clone();
        dialog.pre_render.tick_home(
            ui.ctx(),
            || build_timeline_export_snapshot_for_clips(state, clip_filter.as_deref()),
            &dialog.settings,
            state.timeline_duration_secs(),
            !state.timeline_clips.is_empty(),
        );
    }
    let mut toast: Option<String> = None;

    let is_compiling = matches!(dialog.stage, ExportUiStage::Compiling { .. });
    if !dialog.cover_selector.open
        && dialog.copyright_check.stop_confirm_target.is_none()
        && ui.input(|i| i.key_pressed(egui::Key::Escape))
    {
        if dialog.open_combo.is_some() {
            dialog.open_combo = None;
        } else if !is_compiling {
            dialog.cancel_and_close();
            return None;
        }
    }

    // Dim modal backdrop (`WindowModal`)
    egui::Area::new(egui::Id::NULL.with("ed_export_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(parent_rect.min)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (brect, _) = ui.allocate_exact_size(parent_rect.size(), Sense::click());
            ui.painter().rect_filled(
                brect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 145),
            );
        });

    let modal_w = 720.0_f32.min((parent_rect.width() - 24.0).max(560.0));
    // CapCut 10.0 `ExportWindow.qml`: consistent full modal height across Home, Compiling & Finished!
    let modal_h = 640.0_f32.min((parent_rect.height() - 24.0).max(420.0));
    let modal_pos = Pos2::new(
        (parent_rect.center().x - modal_w * 0.5).round(),
        (parent_rect.center().y - modal_h * 0.5).round(),
    );
    let modal_bg = Color32::from_rgb(0x26, 0x26, 0x26);
    let divider_c = Color32::from_rgba_unmultiplied(255, 255, 255, 20);
    let label_c = Color32::from_rgb(0xD4, 0xD4, 0xDA);
    let muted_c = Color32::from_rgb(0x76, 0x76, 0x7C);
    let field_bg = Color32::from_rgb(0x34, 0x33, 0x37);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

    let mut trigger_export = false;
    let mut close_modal = false;
    let mut hide_to_bg = false;
    let mut open_folder_clicked = false;
    let mut share_clicked = false;
    let mut open_cover_selector = false;
    let mut combo_anchor_rect: Option<(ExportOpenCombo, Rect)> = None;
    let mut pending_tooltip: Option<(Pos2, &'static str)> = None;

    egui::Area::new(egui::Id::NULL.with("ed_export_modal_dialog"))
        .order(egui::Order::Foreground)
        .fixed_pos(modal_pos)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(modal_w, modal_h), Sense::hover());
            let shadow = egui::Shadow {
                offset: [0, 14],
                blur: 36,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 185),
            };
            ui.painter().add(shadow.as_shape(rect, CornerRadius::same(8)));
            ui.painter().rect_filled(rect, CornerRadius::same(8), modal_bg);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(8),
                Stroke::new(1.0, Color32::from_rgb(0x35, 0x35, 0x35)),
                StrokeKind::Inside,
            );

            // 1. Modal Title Bar (`36px`, `Export-<ProjectName>`, NO `×` button — matches CapCut 10.0).
            let title_h = 36.0;
            let title_rect = Rect::from_min_size(rect.min, Vec2::new(modal_w, title_h));
            let title_source = if !dialog.project_title.trim().is_empty() {
                dialog.project_title.trim()
            } else {
                dialog.settings.title.trim()
            };
            let win_title = if title_source.is_empty() {
                "Export".to_owned()
            } else {
                format!("Export-{title_source}")
            };
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(rect.min.x + 16.0, title_rect.center().y.round()),
                &win_title,
                12.0,
                CtWeight::Medium,
                Color32::from_rgb(0xE8, 0xE8, 0xEC),
                modal_bg,
            );
            ui.painter().hline(
                rect.min.x..=rect.max.x,
                title_rect.max.y,
                Stroke::new(1.0, divider_c),
            );

            // 2. Content area (`16px` outer margin, `320px` left cover column + `24px` gap + right panel).
            let footer_h = if is_compiling { 76.0 } else { 54.0 };
            let footer_top = rect.max.y - footer_h;
            let content_rect = Rect::from_min_max(
                Pos2::new(rect.min.x + 16.0, title_rect.max.y + 16.0),
                Pos2::new(rect.max.x - 16.0, footer_top - 12.0),
            );
            let left_w = 320.0_f32.min((content_rect.width() * 0.45).round());
            let left_rect =
                Rect::from_min_size(content_rect.min, Vec2::new(left_w, content_rect.height()));
            let right_rect = Rect::from_min_max(
                Pos2::new(left_rect.max.x + 24.0, content_rect.min.y),
                content_rect.max,
            );

            // --- LEFT PANEL: ExportCoverPreview (Home/Compiling) or ExportAICropPlayer (Finished Video) ---
            let show_finish_ai_crop = matches!(dialog.stage, ExportUiStage::Finished { error: None, .. })
                && dialog.settings.video_enabled;
            if show_finish_ai_crop {
                if !dialog.finish_share.original_playback_started
                    || !dialog.finish_share.smart_crop_started
                {
                    if let ExportUiStage::Finished {
                        ref exported_paths, ..
                    } = dialog.stage
                    {
                        if let Some(first_path) = exported_paths.first().cloned() {
                            let dur = state.timeline_duration_secs();
                            let dims = resolve_output_dimensions(
                                dialog.settings.resolution.short_edge(),
                                dialog.settings.canvas_aspect_ratio,
                            );
                            dialog.finish_share.ensure_finish_media_initialized(
                                &first_path,
                                dims,
                                dialog.settings.frame_rate.nominal_fps() as f32,
                                dialog.settings.canvas_aspect_ratio,
                                dur,
                                true,
                                ui.ctx().clone(),
                            );
                        }
                    }
                }
                let cover_tex = dialog
                    .cover_texture
                    .as_ref()
                    .or_else(|| player_live_texture.map(|(_, t)| t))
                    .or_else(|| {
                        state
                            .timeline_clips
                            .iter()
                            .find_map(|c| media_textures.get(&c.media_id))
                    });
                let cover_tex_cloned = cover_tex.cloned();
                if finish_ui::paint_export_finish_left_ai_crop_panel(
                    ui,
                    left_rect,
                    dialog,
                    state.timeline_duration_secs(),
                    cover_tex_cloned.as_ref(),
                    editor_icons,
                    cleartype_text,
                ) {
                    open_cover_selector = true;
                }
            } else {
                let cover_bounds = Rect::from_min_size(
                    left_rect.min,
                    Vec2::new(left_w, 320.0_f32.min(left_rect.height())),
                );
                let non_video_preview = !dialog.settings.video_enabled
                    && !dialog.settings.gif_enabled
                    && (dialog.settings.audio_enabled || dialog.settings.captions_enabled);

                let drawn_cover_rect = if non_video_preview {
                    let box_r = Rect::from_center_size(
                        Pos2::new(cover_bounds.center().x, cover_bounds.min.y + 120.0),
                        Vec2::splat(200.0),
                    );
                    let card_bg = Color32::from_rgb(0x1B, 0x1B, 0x1E);
                    ui.painter().rect_filled(box_r, CornerRadius::same(8), card_bg);
                    let c = box_r.center();
                    let captions_only = dialog.settings.captions_enabled && !dialog.settings.audio_enabled;
                    if captions_only {
                        // Exact CapCut 10.0 `ExportSubtitleOptionsPanelModel` (`VECreator.dll` `0x184718391`):
                        // `SRT` (`srt.jpg`) / `TXT` (`txt.jpg`) document preview card with caption lines glyph.
                        let doc_r = Rect::from_center_size(Pos2::new(c.x, c.y - 10.0), Vec2::new(56.0, 68.0));
                        ui.painter().rect(
                            doc_r,
                            CornerRadius::same(6),
                            Color32::from_rgb(0x28, 0x28, 0x2D),
                            Stroke::new(1.2, Color32::from_rgb(0x3D, 0x3D, 0x45)),
                            StrokeKind::Inside,
                        );
                        let line_col = rgb(EditorPalette::BRAND_CYAN);
                        for (row_i, w_frac) in [0.68_f32, 0.52, 0.62].iter().enumerate() {
                            let ly = doc_r.min.y + 18.0 + (row_i as f32) * 11.0;
                            let lw = (doc_r.width() - 18.0) * *w_frac;
                            ui.painter().rect_filled(
                                Rect::from_min_size(Pos2::new(doc_r.min.x + 9.0, ly), Vec2::new(lw, 3.0)),
                                CornerRadius::same(1),
                                if row_i == 0 { line_col } else { Color32::from_rgb(0x7E, 0x7E, 0x88) },
                            );
                        }
                        let pill_r = Rect::from_center_size(Pos2::new(c.x, c.y + 46.0), Vec2::new(52.0, 20.0));
                        ui.painter().rect_filled(
                            pill_r,
                            CornerRadius::same(4),
                            Color32::from_rgba_unmultiplied(0x00, 0xC1, 0xCD, 36),
                        );
                        cleartype_text.paint_center_w(
                            ui,
                            pill_r.center(),
                            dialog.settings.caption_format.label(),
                            11.5,
                            CtWeight::SemiBold,
                            line_col,
                            Color32::from_rgb(0x18, 0x30, 0x34),
                        );
                    } else {
                        ui.painter()
                            .circle_filled(c, 32.0, Color32::from_rgb(0x2A, 0x2A, 0x2E));
                        for (i, h) in [12.0_f32, 24.0, 32.0, 20.0, 28.0, 14.0].iter().enumerate() {
                            let bx = c.x - 15.0 + (i as f32) * 6.0;
                            ui.painter().rect_filled(
                                Rect::from_center_size(Pos2::new(bx, c.y), Vec2::new(3.0, *h)),
                                CornerRadius::same(1),
                                rgb(EditorPalette::BRAND_CYAN),
                            );
                        }
                        // Exact CapCut 10.0 (`0xda30d94`): `SRT+MP3`, `SRT+AAC`, `TXT+WAV`, or audio-only badge.
                        let badge_lbl = if dialog.settings.captions_enabled {
                            format!(
                                "{}+{}",
                                dialog.settings.caption_format.label(),
                                dialog.settings.audio_format.label()
                            )
                        } else {
                            dialog.settings.audio_format.label().to_owned()
                        };
                        cleartype_text.paint_center_w(
                            ui,
                            Pos2::new(c.x, c.y + 52.0),
                            &badge_lbl,
                            12.0,
                            CtWeight::SemiBold,
                            Color32::from_rgb(0xD4, 0xD4, 0xDA),
                            card_bg,
                        );
                    }
                    box_r
                } else {
                    let cover_tex = dialog
                        .cover_texture
                        .as_ref()
                        .or_else(|| player_live_texture.map(|(_, t)| t))
                        .or_else(|| {
                            state
                                .timeline_clips
                                .iter()
                                .find_map(|c| media_textures.get(&c.media_id))
                        });
                    let ar = cover_tex
                        .map(|t| {
                            let sz = t.resolution_vec2();
                            if sz.y > 0.0 {
                                sz.x / sz.y
                            } else {
                                dialog.settings.canvas_aspect_ratio
                            }
                        })
                        .unwrap_or(dialog.settings.canvas_aspect_ratio);
                    let fit = fit_cover_top_centered(cover_bounds, ar);

                    if let Some(tex) = cover_tex {
                        // Paint rounded-8 cover image directly onto `#262626` (no surrounding dark square).
                        ui.painter().add(egui::Shape::Rect(
                            egui::epaint::RectShape::filled(
                                fit,
                                CornerRadius::same(8),
                                Color32::WHITE,
                            )
                            .with_texture(tex.id(), uv),
                        ));
                    } else {
                        ui.painter().rect_filled(
                            fit,
                            CornerRadius::same(8),
                            Color32::from_rgb(0x18, 0x18, 0x1B),
                        );
                        cleartype_text.paint_center_w(
                            ui,
                            fit.center(),
                            "No preview frame",
                            11.0,
                            CtWeight::Regular,
                            muted_c,
                            Color32::from_rgb(0x18, 0x18, 0x1B),
                        );
                    }
                    fit
                };

                // Status badge on cover when Finished (non-video or error)
                if let ExportUiStage::Finished { ref error, .. } = dialog.stage {
                    let badge_c =
                        Pos2::new(drawn_cover_rect.max.x - 16.0, drawn_cover_rect.min.y + 16.0);
                    if error.is_none() {
                        ui.painter()
                            .circle_filled(badge_c, 11.0, rgb(EditorPalette::BRAND_CYAN));
                        ui.painter().line_segment(
                            [
                                Pos2::new(badge_c.x - 4.5, badge_c.y),
                                Pos2::new(badge_c.x - 1.0, badge_c.y + 3.5),
                            ],
                            Stroke::new(1.8, Color32::WHITE),
                        );
                        ui.painter().line_segment(
                            [
                                Pos2::new(badge_c.x - 1.0, badge_c.y + 3.5),
                                Pos2::new(badge_c.x + 5.0, badge_c.y - 3.5),
                            ],
                            Stroke::new(1.8, Color32::WHITE),
                        );
                    } else {
                        ui.painter().circle_filled(
                            badge_c,
                            11.0,
                            Color32::from_rgb(0xE0, 0x48, 0x52),
                        );
                        cleartype_text.paint_center_w(
                            ui,
                            badge_c,
                            "!",
                            12.0,
                            CtWeight::Bold,
                            Color32::WHITE,
                            Color32::from_rgb(0xE0, 0x48, 0x52),
                        );
                    }
                }

                // Top-left `[✎ Edit cover]` dark pill (`ExportCoverPreview.qml:274-340`,
                // visibility L298: hidden when `!exportVideo && (exportAudio || exportSubtitle)`).
                let show_edit_cover = dialog.settings.video_enabled
                    || (!dialog.settings.audio_enabled && !dialog.settings.captions_enabled);
                if matches!(dialog.stage, ExportUiStage::Home) && show_edit_cover {
                    let edit_lbl = "Edit cover";
                    let lbl_w = cleartype_text.measure_width(
                        ui,
                        edit_lbl,
                        11.0,
                        CtWeight::SemiBold,
                        Color32::from_rgb(0xEA, 0xEA, 0xEF),
                        Color32::from_rgb(0x28, 0x28, 0x2C),
                    );
                    let pill_w = (3.0 + 14.0 + 3.0 + lbl_w + 5.0).max(76.0).round();
                    let edit_btn_rect = Rect::from_min_size(
                        Pos2::new(
                            (drawn_cover_rect.min.x + 8.0).round(),
                            (drawn_cover_rect.min.y + 8.0).round(),
                        ),
                        Vec2::new(pill_w, 20.0),
                    );
                    let edit_resp = ui.interact(
                        edit_btn_rect,
                        egui::Id::NULL.with("ed_export_edit_cover"),
                        Sense::click(),
                    );
                    let edit_bg = if edit_resp.is_pointer_button_down_on() {
                        Color32::from_rgba_unmultiplied(0, 0, 0, 140)
                    } else if edit_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        Color32::from_rgba_unmultiplied(0, 0, 0, 115)
                    } else {
                        Color32::from_rgba_unmultiplied(0, 0, 0, 77)
                    };
                    ui.painter()
                        .rect_filled(edit_btn_rect, CornerRadius::same(4), edit_bg);
                    ui.painter().image(
                        editor_icons.export_cover_pencil.id(),
                        Rect::from_min_size(
                            Pos2::new(
                                edit_btn_rect.min.x + 3.0,
                                (edit_btn_rect.center().y - 7.0).round(),
                            ),
                            Vec2::splat(14.0),
                        ),
                        uv,
                        Color32::WHITE,
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(edit_btn_rect.min.x + 20.0, edit_btn_rect.center().y),
                        edit_lbl,
                        11.0,
                        CtWeight::SemiBold,
                        Color32::from_rgb(0xEA, 0xEA, 0xEF),
                        Color32::from_rgb(0x28, 0x28, 0x2C),
                    );
                    if edit_resp.clicked() {
                        open_cover_selector = true;
                    }
                }
            }

            // --- RIGHT PANEL (Home / Compiling / Finished) ---
            match &dialog.stage {
                ExportUiStage::Home => {
                    let row_label_w = 104.0;
                    let content_right = right_rect.max.x - 14.0;
                    let field_x = right_rect.min.x + row_label_w;
                    let field_w = (content_right - field_x).max(120.0);
                    let mut y = right_rect.min.y;

                    // Row 1: Export timeline (`ExportFileSelectorPanel.qml:32-50`)
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(right_rect.min.x, y + 11.0),
                        "Export timeline",
                        11.5,
                        CtWeight::Regular,
                        label_c,
                        modal_bg,
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(field_x, y + 11.0),
                        &dialog.settings.timeline_name,
                        11.5,
                        CtWeight::Regular,
                        Color32::from_rgb(0x88, 0x88, 0x90),
                        modal_bg,
                    );
                    y += 34.0;

                    // Row 2: Name (`pc_new_name = "Name"`)
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(right_rect.min.x, y + 12.0),
                        "Name",
                        11.5,
                        CtWeight::Regular,
                        label_c,
                        modal_bg,
                    );
                    let name_box =
                        Rect::from_min_size(Pos2::new(field_x, y), Vec2::new(field_w, 24.0));
                    ui.painter()
                        .rect_filled(name_box, CornerRadius::same(4), field_bg);
                    let te_resp = ui
                        .scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(name_box.shrink2(Vec2::new(8.0, 3.0))),
                            |ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut dialog.settings.title)
                                        .id(egui::Id::NULL.with("ed_export_title_input"))
                                        .frame(egui::Frame::NONE)
                                        .text_color(Color32::from_rgb(0xE8, 0xE8, 0xEC))
                                        .font(FontId::new(11.5, FontFamily::Proportional)),
                                )
                            },
                        )
                        .inner;
                    if te_resp.changed() {
                        dialog.settings.title = sanitize_export_title(&dialog.settings.title);
                        dialog.title_user_modified = true;
                    }
                    if te_resp.lost_focus() {
                        dialog.settings.title = clean_export_title_on_blur(&dialog.settings.title);
                    }
                    y += 38.0;

                    // Row 3: Export to (`pc_export_to`, forward-slash path + `#4F4F4F` 24x24 folder button)
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(right_rect.min.x, y + 12.0),
                        "Export to",
                        11.5,
                        CtWeight::Regular,
                        label_c,
                        modal_bg,
                    );
                    let folder_btn_rect = Rect::from_min_size(
                        Pos2::new(content_right - 24.0, y),
                        Vec2::splat(24.0),
                    );
                    let path_box = Rect::from_min_size(
                        Pos2::new(field_x, y),
                        Vec2::new((folder_btn_rect.min.x - 4.0 - field_x).max(80.0), 24.0),
                    );
                    let path_resp = ui.interact(
                        path_box,
                        egui::Id::NULL.with("ed_export_path_box"),
                        Sense::click(),
                    );
                    let path_bg = if path_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        Color32::from_rgb(0x3D, 0x3C, 0x41)
                    } else {
                        field_bg
                    };
                    ui.painter()
                        .rect_filled(path_box, CornerRadius::same(4), path_bg);
                    let disp_dir = dialog.settings.display_export_path();
                    let clipped_path = elide_right_text(
                        ui,
                        cleartype_text,
                        &disp_dir,
                        11.5,
                        (path_box.width() - 16.0).max(40.0),
                        Color32::from_rgb(0xE4, 0xE4, 0xE8),
                        path_bg,
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(path_box.min.x + 8.0, path_box.center().y.round()),
                        &clipped_path,
                        11.5,
                        CtWeight::Regular,
                        Color32::from_rgb(0xE4, 0xE4, 0xE8),
                        path_bg,
                    );

                    let folder_resp = ui.interact(
                        folder_btn_rect,
                        egui::Id::NULL.with("ed_export_pick_folder"),
                        Sense::click(),
                    );
                    let fbg = if folder_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        Color32::from_rgb(0x5E, 0x5E, 0x62)
                    } else {
                        Color32::from_rgb(0x4F, 0x4F, 0x4F)
                    };
                    ui.painter()
                        .rect_filled(folder_btn_rect, CornerRadius::same(4), fbg);
                    ui.painter().image(
                        editor_icons.export_edit_path.id(),
                        Rect::from_center_size(folder_btn_rect.center(), Vec2::splat(16.0)),
                        uv,
                        Color32::WHITE,
                    );
                    if path_resp.clicked() || folder_resp.clicked() {
                        pick_export_folder_async(dialog, ui.ctx().clone());
                    }
                    y += 38.0;

                    // Horizontal divider (`ExportHomeRightPage.qml:63-74`)
                    ui.painter().hline(
                        right_rect.min.x..=content_right,
                        y,
                        Stroke::new(1.0, divider_c),
                    );
                    y += 14.0;

                    // Scrollable options area with slim CapCut scrollbar always visible on right edge.
                    let scroll_rect =
                        Rect::from_min_max(Pos2::new(right_rect.min.x, y), right_rect.max);
                    ui.scope_builder(egui::UiBuilder::new().max_rect(scroll_rect), |ui| {
                        let style = ui.style_mut();
                        style.spacing.scroll = egui::style::ScrollStyle {
                            bar_width: 5.0,
                            bar_inner_margin: 4.0,
                            bar_outer_margin: 2.0,
                            handle_min_length: 28.0,
                            floating: false,
                            ..egui::style::ScrollStyle::solid()
                        };
                        style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(0x76, 0x76, 0x7B);
                        style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x90, 0x90, 0x96);
                        style.visuals.widgets.active.bg_fill = Color32::from_rgb(0xA4, 0xA4, 0xAA);
                        style.visuals.extreme_bg_color = Color32::TRANSPARENT;

                        egui::ScrollArea::vertical()
                            .id_salt("ed_export_opts_scroll")
                            .scroll_bar_visibility(
                                egui::scroll_area::ScrollBarVisibility::AlwaysVisible,
                            )
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let avail_w = (content_right - right_rect.min.x).max(200.0);
                                let opt_field_w = (avail_w - row_label_w).max(110.0);

                                // === Section 1: [✓] Video ▲ ===
                                let (v_toggled, v_exp) = paint_export_section_header(
                                    ui,
                                    avail_w,
                                    "ed_exp_sec_video",
                                    "Video",
                                    dialog.settings.video_enabled,
                                    dialog.settings.video_expanded,
                                    None,
                                    true,
                                    true,
                                    modal_bg,
                                    cleartype_text,
                                );
                                if v_toggled {
                                    dialog.settings.video_enabled = !dialog.settings.video_enabled;
                                    dialog.persist_current_prefs();
                                    dialog.refresh_auto_title_dedup();
                                }
                                if v_exp {
                                    dialog.settings.video_expanded = !dialog.settings.video_expanded;
                                }

                                if dialog.settings.video_expanded {
                                    let en = dialog.settings.video_enabled;
                                    ui.add_space(12.0);

                                    // Row 1: Remove watermark [💎]  [pill switch]
                                    let (wm_row, _) = ui.allocate_exact_size(
                                        Vec2::new(avail_w, 22.0),
                                        Sense::hover(),
                                    );
                                    let wm_col = if en { label_c } else { muted_c };
                                    cleartype_text.paint_left_center_w(
                                        ui,
                                        Pos2::new(wm_row.min.x, wm_row.center().y),
                                        "Remove watermark",
                                        11.5,
                                        CtWeight::Regular,
                                        wm_col,
                                        modal_bg,
                                    );
                                    let wm_tw = cleartype_text.measure_width(
                                        ui,
                                        "Remove watermark",
                                        11.5,
                                        CtWeight::Regular,
                                        wm_col,
                                        modal_bg,
                                    );
                                    ui.painter().image(
                                        editor_icons.proj_vip_diamond.id(),
                                        Rect::from_center_size(
                                            Pos2::new(wm_row.min.x + wm_tw + 12.0, wm_row.center().y),
                                            Vec2::splat(13.0),
                                        ),
                                        uv,
                                        if en {
                                            Color32::WHITE
                                        } else {
                                            Color32::from_white_alpha(110)
                                        },
                                    );
                                    let sw_rect = Rect::from_min_size(
                                        Pos2::new(wm_row.max.x - 36.0, (wm_row.center().y - 9.0).round()),
                                        Vec2::new(36.0, 18.0),
                                    );
                                    if paint_capcut_switch(
                                        ui,
                                        sw_rect,
                                        "ed_exp_remove_wm",
                                        dialog.settings.remove_watermark,
                                        en,
                                    ) {
                                        dialog.settings.remove_watermark =
                                            !dialog.settings.remove_watermark;
                                        dialog.persist_current_prefs();
                                    }
                                    ui.add_space(12.0);

                                    // Row 2: Resolution (`480P`..`8K`)
                                    let (res_clicked, res_rect) = paint_export_combo_row(
                                        ui,
                                        avail_w,
                                        row_label_w,
                                        opt_field_w,
                                        "Resolution",
                                        dialog.settings.resolution.label(),
                                        en,
                                        dialog.open_combo == Some(ExportOpenCombo::Resolution),
                                        "ed_exp_res",
                                        modal_bg,
                                        cleartype_text,
                                    );
                                    if res_clicked {
                                        dialog.open_combo = toggle_combo(
                                            dialog.open_combo,
                                            ExportOpenCombo::Resolution,
                                        );
                                    }
                                    if dialog.open_combo == Some(ExportOpenCombo::Resolution) {
                                        combo_anchor_rect =
                                            Some((ExportOpenCombo::Resolution, res_rect));
                                    }
                                    ui.add_space(12.0);

                                    // Row 3: Bit rate (`Lower`, `Recommended`, `Higher`, `Custom`)
                                    let (br_clicked, br_rect) = paint_export_combo_row(
                                        ui,
                                        avail_w,
                                        row_label_w,
                                        opt_field_w,
                                        "Bit rate",
                                        dialog.settings.bitrate_mode.label(),
                                        en,
                                        dialog.open_combo == Some(ExportOpenCombo::Bitrate),
                                        "ed_exp_br",
                                        modal_bg,
                                        cleartype_text,
                                    );
                                    // CapCut `ExportVideoOptionsPanel.qml:281-285` (`pc_bit_rate_details`):
                                    // show `(?)` info icon next to `"Bit rate"` when `Custom` is selected.
                                    if dialog.settings.bitrate_mode == ExportBitrateMode::Custom {
                                        let br_lbl_col = if en {
                                            Color32::from_rgb(0xD4, 0xD4, 0xDA)
                                        } else {
                                            Color32::from_rgb(0x52, 0x52, 0x58)
                                        };
                                        let br_lbl_w = cleartype_text.measure_width(
                                            ui,
                                            "Bit rate",
                                            11.5,
                                            CtWeight::Regular,
                                            br_lbl_col,
                                            modal_bg,
                                        );
                                        let br_q_c = Pos2::new(
                                            (br_rect.min.x - row_label_w) + br_lbl_w + 11.0,
                                            br_rect.center().y,
                                        );
                                        if paint_question_info_icon(
                                            ui,
                                            br_q_c,
                                            "ed_exp_br_q",
                                            modal_bg,
                                            cleartype_text,
                                        ) {
                                            pending_tooltip = Some((
                                                Pos2::new(br_q_c.x, br_q_c.y + 8.0),
                                                "Bit rate determines the quality of images. Higher quality will keep more image details. Lower quality could reduce video size.",
                                            ));
                                        }
                                    }
                                    if br_clicked {
                                        dialog.open_combo =
                                            toggle_combo(dialog.open_combo, ExportOpenCombo::Bitrate);
                                    }
                                    if dialog.open_combo == Some(ExportOpenCombo::Bitrate) {
                                        combo_anchor_rect =
                                            Some((ExportOpenCombo::Bitrate, br_rect));
                                    }

                                    // Custom Kbps + CBR/VBR (`ExportVideoOptionsPanel.qml:327-470`)
                                    if dialog.settings.bitrate_mode == ExportBitrateMode::Custom {
                                        ui.add_space(8.0);
                                        let (kb_row, _) = ui.allocate_exact_size(
                                            Vec2::new(avail_w, 24.0),
                                            Sense::hover(),
                                        );
                                        let inp_rect = Rect::from_min_size(
                                            Pos2::new(kb_row.min.x + row_label_w, kb_row.min.y),
                                            Vec2::new(120.0, 24.0),
                                        );
                                        ui.painter()
                                            .rect_filled(inp_rect, CornerRadius::same(4), field_bg);
                                        let kr = ui
                                            .scope_builder(
                                                egui::UiBuilder::new().max_rect(
                                                    inp_rect.shrink2(Vec2::new(8.0, 3.0)),
                                                ),
                                                |ui| {
                                                    ui.add_enabled(
                                                        en,
                                                        egui::TextEdit::singleline(
                                                            &mut dialog.settings.custom_bitrate_text,
                                                        )
                                                        .id(egui::Id::NULL.with("ed_exp_custom_kbps"))
                                                        .frame(egui::Frame::NONE)
                                                        .text_color(Color32::WHITE)
                                                        .font(FontId::new(
                                                            11.0,
                                                            FontFamily::Proportional,
                                                        )),
                                                    )
                                                },
                                            )
                                            .inner;
                                        if kr.changed() {
                                            apply_custom_bitrate_text_edit(&mut dialog.settings);
                                            dialog.persist_current_prefs();
                                        }
                                        if kr.lost_focus() {
                                            clean_custom_bitrate_input(&mut dialog.settings);
                                            dialog.persist_current_prefs();
                                        }
                                        let kbps_col = if en {
                                            Color32::from_rgb(0xEC, 0xEC, 0xF0)
                                        } else {
                                            muted_c
                                        };
                                        cleartype_text.paint_left_center_w(
                                            ui,
                                            Pos2::new(inp_rect.max.x + 10.0, inp_rect.center().y),
                                            "Kbps",
                                            11.0,
                                            CtWeight::Regular,
                                            kbps_col,
                                            modal_bg,
                                        );
                                        ui.add_space(16.0);
                                        let (cbr_row, _) = ui.allocate_exact_size(
                                            Vec2::new(avail_w, 16.0),
                                            Sense::hover(),
                                        );
                                        let cbr_r = Rect::from_min_size(
                                            Pos2::new(cbr_row.min.x + row_label_w, cbr_row.min.y),
                                            Vec2::new(opt_field_w, 16.0),
                                        );
                                        if paint_capcut_radio(
                                            ui,
                                            cbr_r,
                                            "ed_exp_cbr",
                                            !dialog.settings.custom_vbr,
                                            "CBR (Static Bit Rate)",
                                            en,
                                            modal_bg,
                                            cleartype_text,
                                        ) {
                                            dialog.settings.custom_vbr = false;
                                            dialog.persist_current_prefs();
                                        }
                                        ui.add_space(8.0);
                                        let (vbr_row, _) = ui.allocate_exact_size(
                                            Vec2::new(avail_w, 16.0),
                                            Sense::hover(),
                                        );
                                        let vbr_r = Rect::from_min_size(
                                            Pos2::new(vbr_row.min.x + row_label_w, vbr_row.min.y),
                                            Vec2::new(opt_field_w, 16.0),
                                        );
                                        if paint_capcut_radio(
                                            ui,
                                            vbr_r,
                                            "ed_exp_vbr",
                                            dialog.settings.custom_vbr,
                                            "VBR (Variable Bit Rate)",
                                            en,
                                            modal_bg,
                                            cleartype_text,
                                        ) {
                                            dialog.settings.custom_vbr = true;
                                            dialog.persist_current_prefs();
                                        }
                                    }
                                    ui.add_space(12.0);

                                    // Row 4: Codec (`H.264`, `HEVC`, `AV1`, `RLE`)
                                    let (cd_clicked, cd_rect) = paint_export_combo_row(
                                        ui,
                                        avail_w,
                                        row_label_w,
                                        opt_field_w,
                                        "Codec",
                                        dialog.settings.codec.label(),
                                        en,
                                        dialog.open_combo == Some(ExportOpenCombo::Codec),
                                        "ed_exp_codec",
                                        modal_bg,
                                        cleartype_text,
                                    );
                                    if cd_clicked {
                                        dialog.open_combo =
                                            toggle_combo(dialog.open_combo, ExportOpenCombo::Codec);
                                    }
                                    if dialog.open_combo == Some(ExportOpenCombo::Codec) {
                                        combo_anchor_rect = Some((ExportOpenCombo::Codec, cd_rect));
                                    }
                                    ui.add_space(12.0);

                                    // Row 5: Format (`mov`, `mp4`)
                                    let fmt_val = dialog
                                        .settings
                                        .codec
                                        .effective_format(dialog.settings.format)
                                        .label();
                                    let (fm_clicked, fm_rect) = paint_export_combo_row(
                                        ui,
                                        avail_w,
                                        row_label_w,
                                        opt_field_w,
                                        "Format",
                                        fmt_val,
                                        en,
                                        dialog.open_combo == Some(ExportOpenCombo::Format),
                                        "ed_exp_fmt",
                                        modal_bg,
                                        cleartype_text,
                                    );
                                    if fm_clicked {
                                        dialog.open_combo = toggle_combo(
                                            dialog.open_combo,
                                            ExportOpenCombo::Format,
                                        );
                                    }
                                    if dialog.open_combo == Some(ExportOpenCombo::Format) {
                                        combo_anchor_rect =
                                            Some((ExportOpenCombo::Format, fm_rect));
                                    }
                                    ui.add_space(12.0);

                                    // Row 6: Frame rate (`24fps`..`60fps`)
                                    let (fr_clicked, fr_rect) = paint_export_combo_row(
                                        ui,
                                        avail_w,
                                        row_label_w,
                                        opt_field_w,
                                        "Frame rate",
                                        dialog.settings.frame_rate.label(),
                                        en,
                                        dialog.open_combo == Some(ExportOpenCombo::FrameRate),
                                        "ed_exp_fps",
                                        modal_bg,
                                        cleartype_text,
                                    );
                                    if fr_clicked {
                                        dialog.open_combo = toggle_combo(
                                            dialog.open_combo,
                                            ExportOpenCombo::FrameRate,
                                        );
                                    }
                                    if dialog.open_combo == Some(ExportOpenCombo::FrameRate) {
                                        combo_anchor_rect =
                                            Some((ExportOpenCombo::FrameRate, fr_rect));
                                    }
                                    // CapCut `ExportVideoOptionsPanel.qml:68, 581-595` (`pc_frame_default_revise_different`):
                                    // shown whenever selected export frame rate differs from `draft_->fps()`,
                                    // dimming cleanly when `Video` is unchecked (`opacity: enabled ? 1 : 0.5`).
                                    if dialog.settings.frame_rate != dialog.settings.project_fps {
                                        ui.add_space(6.0);
                                        let warn_lines = [
                                            "The current frame rate is the same as that of the project.",
                                            "Changing it may affect your video quality.",
                                        ];
                                        let warn_col = if en {
                                            Color32::from_rgb(0x88, 0x88, 0x90)
                                        } else {
                                            muted_c
                                        };
                                        let (warn_r, _) = ui.allocate_exact_size(
                                            Vec2::new(avail_w, 30.0),
                                            Sense::hover(),
                                        );
                                        for (li, line) in warn_lines.iter().enumerate() {
                                            cleartype_text.paint_left_center_w(
                                                ui,
                                                Pos2::new(
                                                    warn_r.min.x,
                                                    warn_r.min.y + 7.0 + (li as f32) * 14.0,
                                                ),
                                                line,
                                                10.5,
                                                CtWeight::Regular,
                                                warn_col,
                                                modal_bg,
                                            );
                                        }
                                    }
                                    ui.add_space(12.0);

                                    // Row 7: Color space (`Rec. 709 SDR`, both muted)
                                    let (cs_row, _) = ui.allocate_exact_size(
                                        Vec2::new(avail_w, 20.0),
                                        Sense::hover(),
                                    );
                                    cleartype_text.paint_left_center_w(
                                        ui,
                                        Pos2::new(cs_row.min.x, cs_row.center().y),
                                        "Color space",
                                        11.5,
                                        CtWeight::Regular,
                                        Color32::from_rgb(0x66, 0x66, 0x6C),
                                        modal_bg,
                                    );
                                    cleartype_text.paint_left_center_w(
                                        ui,
                                        Pos2::new(cs_row.min.x + row_label_w, cs_row.center().y),
                                        &dialog.settings.color_space,
                                        11.5,
                                        CtWeight::Regular,
                                        Color32::from_rgb(0x88, 0x88, 0x90),
                                        modal_bg,
                                    );
                                }

                                // Divider 1
                                ui.add_space(14.0);
                                let (d1, _) = ui.allocate_exact_size(Vec2::new(avail_w, 1.0), Sense::hover());
                                ui.painter().rect_filled(d1, CornerRadius::ZERO, divider_c);
                                ui.add_space(14.0);

                                // === Section 2: [✓] Sync exported videos to space (?) ===
                                let (sync_row, _) = ui.allocate_exact_size(
                                    Vec2::new(avail_w, 22.0),
                                    Sense::hover(),
                                );
                                let sync_lbl = "Sync exported videos to space";
                                let sync_cb_r = Rect::from_min_size(
                                    Pos2::new(sync_row.min.x, (sync_row.center().y - 7.5).round()),
                                    Vec2::splat(15.0),
                                );
                                let sync_tw = cleartype_text.measure_width(
                                    ui,
                                    sync_lbl,
                                    11.5,
                                    CtWeight::Regular,
                                    Color32::from_rgb(0xE0, 0xE0, 0xE6),
                                    modal_bg,
                                );
                                let sync_hit = Rect::from_min_size(
                                    sync_row.min,
                                    Vec2::new(15.0 + 8.0 + sync_tw, 22.0),
                                );
                                let sync_resp = ui.interact(
                                    sync_hit,
                                    egui::Id::NULL.with("ed_exp_sync_space"),
                                    Sense::click(),
                                );
                                if sync_resp.hovered() {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                paint_checkbox_box(
                                    ui.painter(),
                                    sync_cb_r,
                                    dialog.settings.sync_to_space,
                                    true,
                                );
                                cleartype_text.paint_left_center_w(
                                    ui,
                                    Pos2::new(sync_cb_r.max.x + 8.0, sync_row.center().y),
                                    sync_lbl,
                                    11.5,
                                    CtWeight::Regular,
                                    Color32::from_rgb(0xE0, 0xE0, 0xE6),
                                    modal_bg,
                                );
                                if sync_resp.clicked() {
                                    dialog.settings.sync_to_space = !dialog.settings.sync_to_space;
                                    dialog.persist_current_prefs();
                                }
                                let sync_q_c =
                                    Pos2::new(sync_hit.max.x + 12.0, sync_row.center().y);
                                if paint_question_info_icon(
                                    ui,
                                    sync_q_c,
                                    "ed_exp_sync_q",
                                    modal_bg,
                                    cleartype_text,
                                ) {
                                    pending_tooltip = Some((
                                        Pos2::new(sync_q_c.x, sync_q_c.y + 8.0),
                                        "You can go to \"Settings\" to view or edit the auto sync settings",
                                    ));
                                }

                                // Divider 2
                                ui.add_space(14.0);
                                let (d2, _) = ui.allocate_exact_size(Vec2::new(avail_w, 1.0), Sense::hover());
                                ui.painter().rect_filled(d2, CornerRadius::ZERO, divider_c);
                                ui.add_space(14.0);

                                // === Section 3: [ ] Audio ▲ (`ExportAudioOptionsPanel.qml`:
                                // disabled & 0.5 dimmed when `!enableAudioExport`) ===
                                let audio_avail = dialog.audio_export_available;
                                if !audio_avail {
                                    dialog.settings.audio_enabled = false;
                                    if dialog.open_combo == Some(ExportOpenCombo::AudioFormat) {
                                        dialog.open_combo = None;
                                    }
                                }
                                let (a_toggled, a_exp) = paint_export_section_header(
                                    ui,
                                    avail_w,
                                    "ed_exp_sec_audio",
                                    "Audio",
                                    dialog.settings.audio_enabled,
                                    dialog.settings.audio_expanded,
                                    None,
                                    audio_avail,
                                    audio_avail,
                                    modal_bg,
                                    cleartype_text,
                                );
                                if a_toggled && audio_avail {
                                    dialog.settings.audio_enabled = !dialog.settings.audio_enabled;
                                    if !dialog.settings.audio_enabled
                                        && dialog.open_combo == Some(ExportOpenCombo::AudioFormat)
                                    {
                                        dialog.open_combo = None;
                                    }
                                    dialog.persist_current_prefs();
                                    dialog.refresh_auto_title_dedup();
                                }
                                if a_exp && audio_avail {
                                    dialog.settings.audio_expanded = !dialog.settings.audio_expanded;
                                }
                                if dialog.settings.audio_expanded {
                                    ui.add_space(12.0);
                                    let audio_fmt_en = audio_avail && dialog.settings.audio_enabled;
                                    let (af_clicked, af_rect) = paint_export_combo_row(
                                        ui,
                                        avail_w,
                                        row_label_w,
                                        opt_field_w,
                                        "Format",
                                        dialog.settings.audio_format.label(),
                                        audio_fmt_en,
                                        dialog.open_combo == Some(ExportOpenCombo::AudioFormat),
                                        "ed_exp_afmt",
                                        modal_bg,
                                        cleartype_text,
                                    );
                                    if af_clicked && audio_fmt_en {
                                        dialog.open_combo = toggle_combo(
                                            dialog.open_combo,
                                            ExportOpenCombo::AudioFormat,
                                        );
                                    }
                                    if dialog.open_combo == Some(ExportOpenCombo::AudioFormat) {
                                        combo_anchor_rect =
                                            Some((ExportOpenCombo::AudioFormat, af_rect));
                                    }
                                }

                                // Divider 3
                                ui.add_space(14.0);
                                let (d3, _) = ui.allocate_exact_size(Vec2::new(avail_w, 1.0), Sense::hover());
                                ui.painter().rect_filled(d3, CornerRadius::ZERO, divider_c);
                                ui.add_space(14.0);

                                // === Section 4: [ ] Export GIF ▲ (`ExportGifOptionsPanel.qml`:
                                // disabled & tooltip `"Can't export. The video is too long."` when `dur >= 600s`) ===
                                let gif_avail = dialog.gif_export_available
                                    && timeline_supports_gif_export(state.timeline_duration_secs());
                                if !gif_avail {
                                    dialog.settings.gif_enabled = false;
                                    if dialog.open_combo == Some(ExportOpenCombo::GifResolution) {
                                        dialog.open_combo = None;
                                    }
                                }
                                let gif_sec_min_x = ui.cursor().min.x;
                                let gif_sec_top = ui.cursor().min.y;
                                let (g_toggled, g_exp) = paint_export_section_header(
                                    ui,
                                    avail_w,
                                    "ed_exp_sec_gif",
                                    "Export GIF",
                                    dialog.settings.gif_enabled,
                                    dialog.settings.gif_expanded,
                                    None,
                                    gif_avail,
                                    gif_avail,
                                    modal_bg,
                                    cleartype_text,
                                );
                                if g_toggled && gif_avail {
                                    dialog.settings.gif_enabled = !dialog.settings.gif_enabled;
                                    if !dialog.settings.gif_enabled
                                        && dialog.open_combo == Some(ExportOpenCombo::GifResolution)
                                    {
                                        dialog.open_combo = None;
                                    }
                                    dialog.persist_current_prefs();
                                    dialog.refresh_auto_title_dedup();
                                }
                                if g_exp && gif_avail {
                                    dialog.settings.gif_expanded = !dialog.settings.gif_expanded;
                                }
                                if dialog.settings.gif_expanded {
                                    ui.add_space(12.0);
                                    let gif_res_en = gif_avail && dialog.settings.gif_enabled;
                                    let (gr_clicked, gr_rect) = paint_export_combo_row(
                                        ui,
                                        avail_w,
                                        row_label_w,
                                        opt_field_w,
                                        "Resolution",
                                        dialog.settings.gif_resolution.label(),
                                        gif_res_en,
                                        dialog.open_combo == Some(ExportOpenCombo::GifResolution),
                                        "ed_exp_gif_res",
                                        modal_bg,
                                        cleartype_text,
                                    );
                                    if gr_clicked && gif_res_en {
                                        dialog.open_combo = toggle_combo(
                                            dialog.open_combo,
                                            ExportOpenCombo::GifResolution,
                                        );
                                    }
                                    if dialog.open_combo == Some(ExportOpenCombo::GifResolution) {
                                        combo_anchor_rect =
                                            Some((ExportOpenCombo::GifResolution, gr_rect));
                                    }
                                }
                                if !gif_avail {
                                    let gif_sec_rect = Rect::from_min_max(
                                        Pos2::new(gif_sec_min_x, gif_sec_top),
                                        Pos2::new(gif_sec_min_x + avail_w, ui.cursor().min.y),
                                    );
                                    if let Some(p) = ui.ctx().pointer_hover_pos() {
                                        if gif_sec_rect.contains(p) && ui.clip_rect().contains(p) {
                                            pending_tooltip = Some((
                                                Pos2::new(p.x, p.y + 12.0),
                                                CAPCUT_GIF_UNSUPPORTED_TOOLTIP,
                                            ));
                                        }
                                    }
                                }

                                // Divider 4
                                ui.add_space(14.0);
                                let (d4, _) = ui.allocate_exact_size(Vec2::new(avail_w, 1.0), Sense::hover());
                                ui.painter().rect_filled(d4, CornerRadius::ZERO, divider_c);
                                ui.add_space(14.0);

                                // === Section 5: [ ] Captions [💎] ▲ (`export_captions_qml.qml` + `0x184718013`) ===
                                let cap_avail = dialog.captions_export_available
                                    && timeline_has_exportable_captions(state);
                                if !cap_avail {
                                    dialog.settings.captions_enabled = false;
                                    if dialog.open_combo == Some(ExportOpenCombo::CaptionFormat) {
                                        dialog.open_combo = None;
                                    }
                                }
                                let (c_toggled, c_exp) = paint_export_section_header(
                                    ui,
                                    avail_w,
                                    "ed_exp_sec_captions",
                                    "Captions",
                                    dialog.settings.captions_enabled,
                                    dialog.settings.captions_expanded,
                                    Some(editor_icons.proj_vip_diamond.id()),
                                    cap_avail,
                                    cap_avail,
                                    modal_bg,
                                    cleartype_text,
                                );
                                if c_toggled && cap_avail {
                                    dialog.settings.captions_enabled =
                                        !dialog.settings.captions_enabled;
                                    if !dialog.settings.captions_enabled
                                        && dialog.open_combo == Some(ExportOpenCombo::CaptionFormat)
                                    {
                                        dialog.open_combo = None;
                                    }
                                    dialog.persist_current_prefs();
                                    dialog.refresh_auto_title_dedup();
                                }
                                if c_exp && cap_avail {
                                    dialog.settings.captions_expanded =
                                        !dialog.settings.captions_expanded;
                                }
                                if dialog.settings.captions_expanded {
                                    let cen = cap_avail && dialog.settings.captions_enabled;
                                    ui.add_space(12.0);
                                    let (cf_clicked, cf_rect) = paint_export_combo_row(
                                        ui,
                                        avail_w,
                                        row_label_w,
                                        opt_field_w,
                                        "Format",
                                        dialog.settings.caption_format.label(),
                                        cen,
                                        dialog.open_combo == Some(ExportOpenCombo::CaptionFormat),
                                        "ed_exp_cap_fmt",
                                        modal_bg,
                                        cleartype_text,
                                    );
                                    if cf_clicked && cen {
                                        dialog.open_combo = toggle_combo(
                                            dialog.open_combo,
                                            ExportOpenCombo::CaptionFormat,
                                        );
                                    }
                                    if dialog.open_combo == Some(ExportOpenCombo::CaptionFormat) {
                                        combo_anchor_rect =
                                            Some((ExportOpenCombo::CaptionFormat, cf_rect));
                                    }
                                    ui.add_space(12.0);
                                    let (enc_row, _) = ui.allocate_exact_size(
                                        Vec2::new(avail_w, 20.0),
                                        Sense::hover(),
                                    );
                                    // Exact `export_captions_qml.qml:106-115`:
                                    // `LVColor.Grey2`, `LVFont.ButtonRegular11`, `opacity: enabled ? 1 : 0.5`.
                                    let enc_col = if cen {
                                        Color32::from_rgb(0x9A, 0x9A, 0xA2)
                                    } else {
                                        Color32::from_rgb(0x52, 0x52, 0x58)
                                    };
                                    cleartype_text.paint_left_center_w(
                                        ui,
                                        Pos2::new(enc_row.min.x, enc_row.center().y),
                                        "Character encoding : Unicode / UTF-8",
                                        11.0,
                                        CtWeight::Regular,
                                        enc_col,
                                        modal_bg,
                                    );
                                }

                                // Divider 5
                                ui.add_space(14.0);
                                let (d5, _) = ui.allocate_exact_size(Vec2::new(avail_w, 1.0), Sense::hover());
                                ui.painter().rect_filled(d5, CornerRadius::ZERO, divider_c);
                                ui.add_space(14.0);

                                // === Section 6: Check copyright? (?) [toggle switch] + status card ===
                                // Exact CapCut 10.0 `ExportPageTTMusicDetectEntry.qml`:
                                // toggle ON -> `#373737` card (`32px`, `r=4`, `8px` gap) showing rotating white
                                // spinner + `Processing XX%` -> cyan check circle + `Sound copyright check passed`.
                                match copyright_ui::paint_copyright_check_section(
                                    ui,
                                    avail_w,
                                    "ed_exp_copy",
                                    &mut dialog.copyright_check,
                                    Color32::from_rgb(0xE0, 0xE0, 0xE6),
                                    modal_bg,
                                    false,
                                    cleartype_text,
                                    &mut pending_tooltip,
                                ) {
                                    CopyrightSectionAction::None => {}
                                    CopyrightSectionAction::StartOrRecheck => {
                                        dialog.copyright_check.start_check(
                                            state,
                                            None,
                                            ui.ctx().clone(),
                                        );
                                        dialog.settings.copyright_check = true;
                                        dialog.finish_share.tiktok_copyright_check = true;
                                    }
                                    CopyrightSectionAction::TurnOff => {
                                        dialog.copyright_check.turn_off();
                                        dialog.settings.copyright_check = false;
                                        dialog.finish_share.tiktok_copyright_check = false;
                                    }
                                }
                                ui.add_space(12.0);
                            });
                    });
                }
                ExportUiStage::Compiling { stage_label, .. } => {
                    let stage_txt = stage_label.clone();
                    if finish_ui::paint_export_compiling_right_panel(
                        ui,
                        right_rect,
                        &stage_txt,
                        &dialog.settings,
                        state.timeline_duration_secs(),
                        editor_icons,
                        cleartype_text,
                    ) {
                        toast = Some("AlurStudio Pro features are unlocked locally".to_owned());
                    }
                }
                ExportUiStage::Finished { error: None, .. } if dialog.settings.video_enabled => {
                    let out = finish_ui::paint_export_finish_right_share_panel(
                        ui,
                        right_rect,
                        dialog,
                        cleartype_text,
                    );
                    if let Some(ca) = out.combo_anchor {
                        combo_anchor_rect = Some(ca);
                    }
                    if let Some(tp) = out.tooltip {
                        pending_tooltip = Some(tp);
                    }
                    if let Some(msg) = out.toast {
                        toast = Some(msg);
                    }
                    match out.copyright_action {
                        CopyrightSectionAction::None => {}
                        CopyrightSectionAction::StartOrRecheck => {
                            let exported_path = dialog.finish_share.original_video_path.clone();
                            dialog.copyright_check.start_check(
                                state,
                                exported_path.as_deref(),
                                ui.ctx().clone(),
                            );
                            dialog.settings.copyright_check = true;
                            dialog.finish_share.tiktok_copyright_check = true;
                        }
                        CopyrightSectionAction::TurnOff => {
                            dialog.copyright_check.turn_off();
                            dialog.settings.copyright_check = false;
                            dialog.finish_share.tiktok_copyright_check = false;
                        }
                    }
                }
                ExportUiStage::Finished {
                    exported_paths,
                    total_bytes,
                    elapsed_secs,
                    error,
                } => {
                    let card_bg = Color32::from_rgb(0x1E, 0x1E, 0x20);
                    let card_rect = Rect::from_min_size(
                        right_rect.min,
                        Vec2::new(right_rect.width(), right_rect.height().min(294.0)),
                    );
                    ui.painter()
                        .rect_filled(card_rect, CornerRadius::same(8), card_bg);
                    let mut cy = card_rect.min.y + 18.0;
                    let heading = if error.is_some() {
                        "Couldn't export".to_owned()
                    } else if dialog.settings.video_enabled {
                        "Video exported".to_owned()
                    } else {
                        format_non_video_finish_heading(&dialog.settings)
                    };
                    let head_col = if error.is_some() {
                        Color32::from_rgb(0xFF, 0x6B, 0x73)
                    } else {
                        Color32::WHITE
                    };
                    for line in heading.lines() {
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(card_rect.min.x + 16.0, cy),
                            line,
                            15.0,
                            CtWeight::SemiBold,
                            head_col,
                            card_bg,
                        );
                        cy += 22.0;
                    }
                    cy += 4.0;
                    if let Some(err) = error {
                        let clipped = elide_right_text(
                            ui,
                            cleartype_text,
                            err,
                            11.0,
                            card_rect.width() - 32.0,
                            Color32::from_rgb(0xF0, 0xA0, 0xA4),
                            card_bg,
                        );
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(card_rect.min.x + 16.0, cy),
                            &clipped,
                            11.0,
                            CtWeight::Regular,
                            Color32::from_rgb(0xF0, 0xA0, 0xA4),
                            card_bg,
                        );
                        cy += 24.0;
                    }
                    let summary_rows = build_export_summary_rows(
                        &dialog.settings,
                        state.timeline_duration_secs(),
                        Some((*total_bytes, *elapsed_secs, exported_paths)),
                    );
                    for (k, v) in summary_rows {
                        if cy + 16.0 <= card_rect.max.y - 8.0 {
                            paint_summary_kv_row(ui, card_rect, cy, &k, &v, card_bg, cleartype_text);
                            cy += 22.0;
                        }
                    }
                }
            }

            // 3. Footer divider (`1px #373737`) & controls (`ExportHomeBottom` / `ExportCompileBottom` / `ExportFinishBottom`)
            ui.painter()
                .hline(rect.min.x..=rect.max.x, footer_top, Stroke::new(1.0, Color32::from_rgb(0x37, 0x37, 0x37)));
            let foot_cy = (footer_top + footer_h * 0.5).round();

            match &dialog.stage {
                ExportUiStage::Home => {
                    let dur = state.timeline_duration_secs();
                    let mut est = estimate_export_size_bytes(&dialog.settings, dur);
                    if dialog.settings.captions_enabled {
                        if let Some(real_cap) =
                            format_exportable_captions(state, dialog.settings.caption_format)
                        {
                            let base_without_cap = est.saturating_sub(2048);
                            est = (base_without_cap + real_cap.len() as u64).max(1024);
                        }
                    }
                    let any_en = dialog.settings.any_output_enabled();

                    // CapCut `ExportHomeBottom.qml`: `20×20` `#AEAEB2` `video.svg` + `4px` gap +
                    // `Duration: 21s | Size: about 20 MB` + `12px` gap + `12×12` `#FFFFFF` `!` circle.
                    let mut fx = rect.min.x + 16.0;
                    if any_en {
                        ui.painter().image(
                            editor_icons.export_video_film.id(),
                            Rect::from_min_size(
                                Pos2::new(fx, (foot_cy - 10.0).round()),
                                Vec2::splat(20.0),
                            ),
                            uv,
                            Color32::WHITE,
                        );
                        fx += 24.0;
                    }
                    let meta = if any_en {
                        format_capcut_export_footer_info(dur, est)
                    } else {
                        "Select at least one export option".to_owned()
                    };
                    let meta_col = if any_en {
                        Color32::from_rgb(0xD6, 0xD6, 0xD8)
                    } else {
                        Color32::from_rgb(0xF5, 0xB8, 0x3D)
                    };
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(fx, foot_cy),
                        &meta,
                        11.0,
                        CtWeight::Regular,
                        meta_col,
                        modal_bg,
                    );
                    if any_en {
                        let mw = cleartype_text.measure_width(
                            ui,
                            &meta,
                            11.0,
                            CtWeight::Regular,
                            meta_col,
                            modal_bg,
                        );
                        let bang_x = (fx + mw + 12.0).round();
                        let bang_rect = Rect::from_min_size(
                            Pos2::new(bang_x, (foot_cy - 6.0).round()),
                            Vec2::splat(12.0),
                        );
                        let bresp = ui.interact(
                            bang_rect.expand(3.0),
                            egui::Id::NULL.with("ed_exp_size_info_bang"),
                            Sense::hover(),
                        );
                        ui.painter().image(
                            editor_icons.export_info_bang.id(),
                            bang_rect,
                            uv,
                            Color32::WHITE,
                        );
                        if bresp.hovered() {
                            pending_tooltip = Some((
                                Pos2::new(bang_rect.center().x, bang_rect.min.y - 22.0),
                                "Move your media from external hard drives or network shared folders to this device to speed up exporting",
                            ));
                        }
                    }

                    let cancel_rect = Rect::from_min_size(
                        Pos2::new(rect.max.x - 16.0 - 72.0, (foot_cy - 14.0).round()),
                        Vec2::new(72.0, 28.0),
                    );
                    let ok_rect = Rect::from_min_size(
                        Pos2::new(cancel_rect.min.x - 8.0 - 72.0, (foot_cy - 14.0).round()),
                        Vec2::new(72.0, 28.0),
                    );
                    let can_export = any_en
                        && (!state.timeline_clips.is_empty()
                            || (dialog.settings.captions_enabled
                                && timeline_has_exportable_captions(state)));
                    let ok_resp = ui.interact(
                        ok_rect,
                        egui::Id::NULL.with("ed_export_ok_btn"),
                        if can_export { Sense::click() } else { Sense::hover() },
                    );
                    let ok_bg = if !can_export {
                        Color32::from_rgb(0x28, 0x54, 0x58)
                    } else if ok_resp.is_pointer_button_down_on() {
                        rgb(EditorPalette::BRAND_CYAN_PRESSED)
                    } else if ok_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        rgb(EditorPalette::BRAND_CYAN_HOVER)
                    } else {
                        rgb(EditorPalette::BRAND_CYAN)
                    };
                    ui.painter()
                        .rect_filled(ok_rect, CornerRadius::same(4), ok_bg);
                    cleartype_text.paint_center_w(
                        ui,
                        ok_rect.center(),
                        "Export",
                        11.5,
                        CtWeight::SemiBold,
                        if can_export {
                            Color32::from_rgb(0xFA, 0xFA, 0xFA)
                        } else {
                            Color32::from_rgb(0x90, 0xA8, 0xAA)
                        },
                        ok_bg,
                    );
                    if can_export
                        && (ok_resp.clicked()
                            || (!dialog.cover_selector.open
                                && dialog.copyright_check.stop_confirm_target.is_none()
                                && dialog.open_combo.is_none()
                                && !ui.ctx().egui_wants_keyboard_input()
                                && ui.input(|i| i.key_pressed(egui::Key::Enter))))
                    {
                        trigger_export = true;
                    }

                    let cancel_resp = ui.interact(
                        cancel_rect,
                        egui::Id::NULL.with("ed_export_cancel_btn"),
                        Sense::click(),
                    );
                    let cancel_bg = if cancel_resp.is_pointer_button_down_on() {
                        Color32::from_rgb(0x42, 0x42, 0x42)
                    } else if cancel_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        Color32::from_rgb(0x5E, 0x5E, 0x5E)
                    } else {
                        Color32::from_rgb(0x4F, 0x4F, 0x4F)
                    };
                    ui.painter()
                        .rect_filled(cancel_rect, CornerRadius::same(4), cancel_bg);
                    cleartype_text.paint_center_w(
                        ui,
                        cancel_rect.center(),
                        "Cancel",
                        11.5,
                        CtWeight::SemiBold,
                        Color32::from_rgb(0xFA, 0xFA, 0xFA),
                        cancel_bg,
                    );
                    if cancel_resp.clicked() {
                        close_modal = true;
                    }
                }
                ExportUiStage::Compiling { progress, .. } => {
                    match finish_ui::paint_export_compiling_footer(
                        ui,
                        rect,
                        footer_top,
                        *progress,
                        modal_bg,
                        cleartype_text,
                    ) {
                        finish_ui::CompileFooterAction::None => {}
                        finish_ui::CompileFooterAction::BackToHome => {
                            hide_to_bg = true;
                            toast = Some("Exporting in background...".to_owned());
                        }
                        finish_ui::CompileFooterAction::Cancel => {
                            close_modal = true;
                            toast = Some("Export canceled".to_owned());
                        }
                    }
                }
                ExportUiStage::Finished { error, .. } => {
                    match finish_ui::paint_export_finish_footer(
                        ui,
                        rect,
                        foot_cy,
                        error.is_some(),
                        dialog.settings.video_enabled,
                        editor_icons,
                        cleartype_text,
                        &mut pending_tooltip,
                    ) {
                        finish_ui::FinishFooterAction::None => {}
                        finish_ui::FinishFooterAction::OpenFolder => {
                            open_folder_clicked = true;
                        }
                        finish_ui::FinishFooterAction::Share => {
                            share_clicked = true;
                        }
                        finish_ui::FinishFooterAction::Retry => {
                            trigger_export = true;
                        }
                        finish_ui::FinishFooterAction::Close => {
                            close_modal = true;
                        }
                    }
                }
            }
        });

    // Render active CapCut `LVMenu` combo popup on `Order::Debug` above the modal.
    if let Some((which, anchor)) = combo_anchor_rect {
        show_export_combo_popup(ui, which, anchor, dialog, editor_icons, cleartype_text);
    }

    if let Some((tip_pos, tip_text)) = pending_tooltip {
        paint_instant_lv_tooltip(ui, tip_pos, parent_rect, tip_text, cleartype_text);
    }

    // Render CapCut 10.0 `Select a cover` modal (`CoverSelectorView.qml`) above the Export modal.
    if dialog.cover_selector.open {
        let fallback_tex = dialog
            .cover_texture
            .as_ref()
            .or_else(|| player_live_texture.map(|(_, t)| t))
            .or_else(|| {
                state
                    .timeline_clips
                    .iter()
                    .find_map(|c| media_textures.get(&c.media_id))
            });
        if let Some(selection) = show_cover_selector_dialog(
            ui,
            parent_rect,
            state,
            &mut dialog.cover_selector,
            fallback_tex,
            editor_icons,
            cleartype_text,
        ) {
            match selection {
                CoverSelectionResult::VideoFrame {
                    time_secs,
                    preview_image,
                } => {
                    dialog.cover_time_secs = time_secs;
                    dialog.custom_cover_path = None;
                    if let Some(img) = preview_image {
                        dialog.cover_texture = Some(ui.ctx().load_texture(
                            "ed_export_cover_frame",
                            img,
                            egui::TextureOptions::LINEAR,
                        ));
                    } else {
                        spawn_cover_frame_decode(dialog, state, time_secs, ui.ctx().clone());
                    }
                }
                CoverSelectionResult::LocalImage { path, crop, image } => {
                    dialog.custom_cover_path = path;
                    let cropped = crate::cover_designer::crop_color_image_bilinear(
                        &image,
                        crop,
                        dialog.settings.canvas_aspect_ratio,
                        960,
                    );
                    dialog.cover_texture = Some(ui.ctx().load_texture(
                        "ed_export_cover_frame",
                        cropped,
                        egui::TextureOptions::LINEAR,
                    ));
                }
            }
        }
    }

    if open_cover_selector {
        dialog.open_combo = None;
        let existing_crop = state
            .project_cover
            .as_ref()
            .map(|c| c.crop);
        dialog.cover_selector.open_for_timeline(
            state,
            dialog.cover_time_secs,
            dialog.settings.canvas_aspect_ratio,
            dialog.settings.project_fps.nominal_fps(),
            dialog.custom_cover_path.as_deref(),
            existing_crop,
            Some(ui.ctx()),
        );
    }
    if open_folder_clicked {
        if let ExportUiStage::Finished {
            ref exported_paths, ..
        } = dialog.stage
        {
            if !open_export_folder(exported_paths, &dialog.settings.export_dir) {
                toast = Some("Export folder not found".to_owned());
            }
        }
    }
    if share_clicked {
        if dialog.finish_share.platform == ExportSharePlatform::TikTok
            && dialog.copyright_check.status.is_loading()
        {
            dialog.copyright_check.stop_confirm_target =
                Some(CopyrightStopConfirmTarget::PublishPage);
        } else {
            let (url, platform_name) = match dialog.finish_share.platform {
                ExportSharePlatform::TikTok => {
                    ("https://www.tiktok.com/tiktokstudio/upload", "TikTok")
                }
                ExportSharePlatform::YouTube => ("https://studio.youtube.com/", "YouTube"),
            };
            let _ = finish_ui::open_external_url(url);
            toast = Some(format!("Opening {platform_name} upload page..."));
        }
    }
    if trigger_export {
        if matches!(dialog.stage, ExportUiStage::Home)
            && dialog.copyright_check.status.is_loading()
        {
            dialog.copyright_check.stop_confirm_target =
                Some(CopyrightStopConfirmTarget::ExportPage);
        } else {
            start_export_job(dialog, state, ui.ctx().clone());
        }
    }

    // CapCut 10.0 `ExportPageTTMusicDetectEntry.qml:58-128` (`questionDialogStopDetect` modal):
    // interrupts Export / TikTok Share when a copyright check is still `Processing XX%`.
    if let Some(target) = dialog.copyright_check.stop_confirm_target {
        if let Some(confirmed) = copyright_ui::show_copyright_stop_confirm_dialog(
            ui,
            parent_rect,
            target,
            cleartype_text,
        ) {
            if confirmed {
                dialog.copyright_check.cancel_to_stopped();
                match target {
                    CopyrightStopConfirmTarget::ExportPage => {
                        start_export_job(dialog, state, ui.ctx().clone());
                    }
                    CopyrightStopConfirmTarget::PublishPage => {
                        let _ = finish_ui::open_external_url(
                            "https://www.tiktok.com/tiktokstudio/upload",
                        );
                        toast = Some("Opening TikTok upload page...".to_owned());
                    }
                }
            } else {
                dialog.copyright_check.stop_confirm_target = None;
            }
        }
    }
    if hide_to_bg {
        dialog.hide_to_background();
    } else if close_modal {
        dialog.cancel_and_close();
    }
    toast
}

fn toggle_combo(cur: Option<ExportOpenCombo>, target: ExportOpenCombo) -> Option<ExportOpenCombo> {
    if cur == Some(target) {
        None
    } else {
        Some(target)
    }
}

fn show_export_combo_popup(
    ui: &mut egui::Ui,
    which: ExportOpenCombo,
    anchor: Rect,
    dialog: &mut ExportDialogState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    struct ComboRow {
        title: &'static str,
        desc: Option<[&'static str; 2]>,
        selected: bool,
        is_pro: bool,
        enabled: bool,
    }

    let items: Vec<ComboRow> = match which {
        ExportOpenCombo::Resolution => ExportResolution::ALL
            .iter()
            .map(|&r| ComboRow {
                title: r.label(),
                desc: None,
                selected: r == dialog.settings.resolution,
                is_pro: false,
                enabled: true,
            })
            .collect(),
        ExportOpenCombo::Bitrate => ExportBitrateMode::ALL
            .iter()
            .map(|&b| ComboRow {
                title: b.label(),
                desc: None,
                selected: b == dialog.settings.bitrate_mode,
                is_pro: false,
                enabled: true,
            })
            .collect(),
        ExportOpenCombo::Codec => {
            ExportVideoCodec::available_for_resolution(dialog.settings.resolution)
                .iter()
                .map(|&c| ComboRow {
                    title: c.label(),
                    desc: Some(c.description_lines()),
                    selected: c == dialog.settings.codec,
                    is_pro: false,
                    enabled: true,
                })
                .collect()
        }
        ExportOpenCombo::Format => {
            let eff_fmt = dialog.settings.codec.effective_format(dialog.settings.format);
            ExportVideoFormat::ALL
                .iter()
                .map(|&f| ComboRow {
                    title: f.label(),
                    desc: None,
                    selected: f == eff_fmt,
                    is_pro: false,
                    enabled: dialog.settings.codec.is_format_enabled(f),
                })
                .collect()
        }
        ExportOpenCombo::FrameRate => ExportFrameRate::ALL
            .iter()
            .map(|&f| ComboRow {
                title: f.label(),
                desc: None,
                selected: f == dialog.settings.frame_rate,
                is_pro: false,
                enabled: true,
            })
            .collect(),
        ExportOpenCombo::AudioFormat => ExportAudioFormat::ALL
            .iter()
            .map(|&a| ComboRow {
                title: a.label(),
                desc: None,
                selected: a == dialog.settings.audio_format,
                is_pro: false,
                enabled: true,
            })
            .collect(),
        ExportOpenCombo::GifResolution => ExportGifResolution::ALL
            .iter()
            .map(|&g| ComboRow {
                title: g.label(),
                desc: None,
                selected: g == dialog.settings.gif_resolution,
                is_pro: g.is_pro(),
                enabled: true,
            })
            .collect(),
        ExportOpenCombo::CaptionFormat => ExportCaptionFormat::ALL
            .iter()
            .map(|&c| ComboRow {
                title: c.label(),
                desc: None,
                selected: c == dialog.settings.caption_format,
                is_pro: false,
                enabled: true,
            })
            .collect(),
        ExportOpenCombo::TikTokVisibility => TikTokVisibility::ALL
            .iter()
            .map(|&v| ComboRow {
                title: v.label(),
                desc: None,
                selected: v == dialog.finish_share.tiktok_visibility,
                is_pro: false,
                enabled: true,
            })
            .collect(),
        ExportOpenCombo::YouTubeVisibility => YouTubeVisibility::ALL
            .iter()
            .map(|&v| ComboRow {
                title: v.label(),
                desc: None,
                selected: v == dialog.finish_share.youtube_visibility,
                is_pro: false,
                enabled: true,
            })
            .collect(),
    };

    let row_h: f32 = if which == ExportOpenCombo::Codec { 58.0 } else { 32.0 };
    let menu_w = if which == ExportOpenCombo::Codec {
        anchor.width().max(212.0)
    } else {
        anchor.width().max(196.0)
    };
    let menu_h = (items.len() as f32) * row_h + 12.0;
    let menu_pos = Pos2::new(anchor.min.x.round(), (anchor.max.y + 4.0).round());
    let menu_rect = Rect::from_min_size(menu_pos, Vec2::new(menu_w, menu_h));
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

    let close_outside = ui.input(|i| {
        i.pointer.primary_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !menu_rect.contains(p) && !anchor.contains(p))
    });
    let mut picked: Option<usize> = None;

    egui::Area::new(egui::Id::NULL.with(("ed_export_combo_popup", which as u8)))
        .order(egui::Order::Debug)
        .fixed_pos(menu_pos)
        .constrain(true)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (mrect, _) = ui.allocate_exact_size(menu_rect.size(), Sense::hover());
            // CapCut `VEComboBox.qml:479-543` (`LVPopupWindow` + `backRect` 28px pill, radius 4, White0A hover).
            let mbg = Color32::from_rgb(0x2C, 0x2C, 0x2E);
            paint_lv_menu_surface(ui.painter(), mrect, 6);
            ui.painter()
                .rect_filled(mrect.shrink(1.0), CornerRadius::same(5), mbg);
            let mut ry = mrect.min.y + 6.0;
            for (idx, item) in items.iter().enumerate() {
                let r = Rect::from_min_size(
                    Pos2::new(mrect.min.x + 6.0, ry),
                    Vec2::new(menu_w - 12.0, row_h),
                );
                let pill_r = if item.desc.is_some() {
                    r.shrink2(Vec2::new(0.0, 2.0))
                } else {
                    Rect::from_center_size(r.center(), Vec2::new(r.width(), 28.0))
                };
                let resp = ui.interact(
                    r,
                    egui::Id::NULL.with(("ed_exp_cb_opt", which as u8, idx)),
                    if item.enabled {
                        Sense::click()
                    } else {
                        Sense::hover()
                    },
                );
                let rbg = if item.enabled && resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    let h = Color32::from_rgb(0x3D, 0x3D, 0x41);
                    ui.painter().rect_filled(pill_r, CornerRadius::same(4), h);
                    h
                } else {
                    mbg
                };

                // CapCut `VEComboBox.qml:545-556`: cyan checkmark `✓` (`hook_28x28.svg`) on left, white label text.
                if item.selected {
                    let ck = Pos2::new(r.min.x + 12.0, r.center().y.round());
                    ui.painter().line_segment(
                        [Pos2::new(ck.x - 3.5, ck.y), Pos2::new(ck.x - 1.0, ck.y + 2.6)],
                        Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN)),
                    );
                    ui.painter().line_segment(
                        [Pos2::new(ck.x - 1.0, ck.y + 2.6), Pos2::new(ck.x + 4.0, ck.y - 3.0)],
                        Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN)),
                    );
                }

                let tx = r.min.x + 28.0;
                let title_col = if item.enabled {
                    Color32::from_rgb(0xEC, 0xEC, 0xF0)
                } else {
                    Color32::from_rgb(0x66, 0x66, 0x6C)
                };
                if let Some([d1, d2]) = item.desc {
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(tx, r.min.y + 14.0),
                        item.title,
                        11.5,
                        CtWeight::SemiBold,
                        title_col,
                        rbg,
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(tx, r.min.y + 30.0),
                        d1,
                        10.5,
                        CtWeight::Regular,
                        Color32::from_rgb(0x82, 0x82, 0x8A),
                        rbg,
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(tx, r.min.y + 44.0),
                        d2,
                        10.5,
                        CtWeight::Regular,
                        Color32::from_rgb(0x82, 0x82, 0x8A),
                        rbg,
                    );
                } else {
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(tx, r.center().y),
                        item.title,
                        11.0,
                        CtWeight::Regular,
                        title_col,
                        rbg,
                    );
                    if item.is_pro {
                        let tw = cleartype_text.measure_width(
                            ui,
                            item.title,
                            11.0,
                            CtWeight::Regular,
                            title_col,
                            rbg,
                        );
                        ui.painter().image(
                            editor_icons.proj_vip_diamond.id(),
                            Rect::from_center_size(
                                Pos2::new(tx + tw + 13.0, r.center().y),
                                Vec2::splat(13.0),
                            ),
                            uv,
                            Color32::WHITE,
                        );
                    }
                }
                if item.enabled && resp.clicked() {
                    picked = Some(idx);
                }
                ry += row_h;
            }
        });

    if let Some(idx) = picked {
        match which {
            ExportOpenCombo::Resolution => {
                let picked_res = ExportResolution::ALL[idx];
                dialog.settings.resolution = picked_res;
                dialog.resolution_user_modified = true;
                apply_resolution_codec_guard(&mut dialog.settings);
                dialog.persist_current_prefs();
            }
            ExportOpenCombo::Bitrate => {
                apply_on_bitrate_mode_selected(&mut dialog.settings, ExportBitrateMode::ALL[idx]);
                dialog.persist_current_prefs();
            }
            ExportOpenCombo::Codec => {
                let codecs = ExportVideoCodec::available_for_resolution(dialog.settings.resolution);
                if let Some(&picked_codec) = codecs.get(idx) {
                    dialog.settings.codec = picked_codec;
                    apply_on_codec_selected(&mut dialog.settings);
                    dialog.persist_current_prefs();
                    dialog.refresh_auto_title_dedup();
                }
            }
            ExportOpenCombo::Format => {
                let picked_fmt = ExportVideoFormat::ALL[idx];
                if dialog.settings.codec.is_format_enabled(picked_fmt) {
                    dialog.settings.format = picked_fmt;
                    dialog.persist_current_prefs();
                    dialog.refresh_auto_title_dedup();
                }
            }
            ExportOpenCombo::FrameRate => {
                apply_on_frame_rate_selected(&mut dialog.settings, ExportFrameRate::ALL[idx]);
                dialog.frame_rate_user_modified = true;
                dialog.persist_current_prefs();
            }
            ExportOpenCombo::AudioFormat => {
                dialog.settings.audio_format = ExportAudioFormat::ALL[idx];
                dialog.persist_current_prefs();
                dialog.refresh_auto_title_dedup();
            }
            ExportOpenCombo::GifResolution => {
                dialog.settings.gif_resolution = ExportGifResolution::ALL[idx];
                dialog.persist_current_prefs();
            }
            ExportOpenCombo::CaptionFormat => {
                dialog.settings.caption_format = ExportCaptionFormat::ALL[idx];
                dialog.persist_current_prefs();
                dialog.refresh_auto_title_dedup();
            }
            ExportOpenCombo::TikTokVisibility => {
                dialog.finish_share.tiktok_visibility = TikTokVisibility::ALL[idx]
            }
            ExportOpenCombo::YouTubeVisibility => {
                dialog.finish_share.youtube_visibility = YouTubeVisibility::ALL[idx]
            }
        }
        dialog.open_combo = None;
    } else if close_outside {
        dialog.open_combo = None;
    }
}

/// Exact CapCut 10.0 `ExportFinishLocalRightPage.qml:28-32` non-video export finish heading:
/// joins all enabled non-video outputs in order (`Audio exported`, `GIF exported`, `Captions exported`)
/// separated by `\n`.
#[must_use]
pub fn format_non_video_finish_heading(settings: &ExportSettings) -> String {
    let mut lines: Vec<&'static str> = Vec::new();
    if settings.audio_enabled {
        lines.push("Audio exported");
    }
    if settings.gif_enabled {
        lines.push("GIF exported");
    }
    if settings.captions_enabled {
        lines.push("Captions exported");
    }
    if lines.is_empty() {
        "Exported".to_owned()
    } else {
        lines.join("\n")
    }
}

fn build_export_summary_rows(
    settings: &ExportSettings,
    duration_secs: f64,
    finished: Option<(u64, f64, &[PathBuf])>,
) -> Vec<(String, String)> {
    let audio_only = !settings.video_enabled
        && !settings.gif_enabled
        && settings.audio_enabled
        && !settings.captions_enabled;
    let gif_only = !settings.video_enabled
        && !settings.audio_enabled
        && settings.gif_enabled
        && !settings.captions_enabled;
    let captions_only = !settings.video_enabled
        && !settings.audio_enabled
        && !settings.gif_enabled
        && settings.captions_enabled;
    let name_key = if settings.video_enabled {
        "Video Name:"
    } else {
        "Name:"
    };
    let mut rows = vec![
        (name_key.to_owned(), settings.title.clone()),
        ("Duration:".to_owned(), format_duration_short(duration_secs)),
    ];
    if let Some((bytes, elapsed, paths)) = finished {
        if bytes > 0 {
            rows.push(("Size:".to_owned(), format_file_size(bytes)));
        }
        rows.push(("Time elapsed:".to_owned(), format!("{elapsed:.1}s")));
        if let Some(first) = paths.first() {
            rows.push(("Saved to:".to_owned(), first.to_string_lossy().replace('\\', "/")));
        }
    }
    if settings.video_enabled {
        let (w, h) = resolve_output_dimensions(
            settings.resolution.short_edge(),
            settings.canvas_aspect_ratio,
        );
        rows.push((
            "Resolution:".to_owned(),
            format!("{} ({w}×{h})", settings.resolution.label()),
        ));
        rows.push((
            "Bit rate:".to_owned(),
            format_capcut_compiling_bitrate(settings),
        ));
        rows.push(("Codec:".to_owned(), settings.codec.label().to_owned()));
        rows.push((
            "Format:".to_owned(),
            settings
                .codec
                .effective_format(settings.format)
                .label()
                .to_owned(),
        ));
        rows.push((
            "Frame rate:".to_owned(),
            settings.frame_rate.label().to_owned(),
        ));
    }
    if settings.audio_enabled {
        let key = if audio_only { "Format:" } else { "Audio:" };
        rows.push((key.to_owned(), settings.audio_format.label().to_owned()));
    }
    if settings.gif_enabled {
        if gif_only {
            let (gw, gh) = settings
                .gif_resolution
                .output_dimensions(settings.canvas_aspect_ratio);
            rows.push((
                "Resolution:".to_owned(),
                format!("{} ({gw}×{gh})", settings.gif_resolution.label()),
            ));
            rows.push(("Format:".to_owned(), "GIF".to_owned()));
            rows.push((
                "Frame rate:".to_owned(),
                format!("{}fps", settings.gif_resolution.fps()),
            ));
        } else {
            rows.push(("GIF:".to_owned(), settings.gif_resolution.label().to_owned()));
        }
    }
    if settings.captions_enabled {
        let key = if captions_only { "Format:" } else { "Captions:" };
        rows.push((key.to_owned(), settings.caption_format.label().to_owned()));
    }
    if finished.is_none() {
        rows.push((
            "Export to:".to_owned(),
            settings
                .primary_output_path()
                .to_string_lossy()
                .replace('\\', "/"),
        ));
    }
    rows
}

fn paint_summary_kv_row(
    ui: &egui::Ui,
    card_rect: Rect,
    cy: f32,
    key: &str,
    val: &str,
    card_bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) {
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(card_rect.min.x + 16.0, cy),
        key,
        11.0,
        CtWeight::Regular,
        Color32::from_rgb(0x88, 0x88, 0x90),
        card_bg,
    );
    let val_x = card_rect.min.x + 112.0;
    let max_w = (card_rect.max.x - 16.0 - val_x).max(60.0);
    let clipped = elide_right_text(
        ui,
        cleartype_text,
        val,
        11.0,
        max_w,
        Color32::from_rgb(0xDC, 0xDC, 0xE2),
        card_bg,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(val_x, cy),
        &clipped,
        11.0,
        CtWeight::Regular,
        Color32::from_rgb(0xDC, 0xDC, 0xE2),
        card_bg,
    );
}

#[allow(clippy::too_many_arguments)]
fn paint_export_section_header(
    ui: &mut egui::Ui,
    avail_w: f32,
    id_seed: &str,
    title: &str,
    checked: bool,
    expanded: bool,
    pro_badge: Option<egui::TextureId>,
    bright_title: bool,
    interactive: bool,
    bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) -> (bool, bool) {
    let (row, _) = ui.allocate_exact_size(Vec2::new(avail_w, 22.0), Sense::hover());
    let cb_rect = Rect::from_min_size(
        Pos2::new(row.min.x, (row.center().y - 7.5).round()),
        Vec2::splat(15.0),
    );
    let sense = if interactive {
        Sense::click()
    } else {
        Sense::hover()
    };
    let cb_resp = ui.interact(cb_rect, egui::Id::NULL.with((id_seed, "cb")), sense);
    if interactive && cb_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let visual_active = interactive && (bright_title || checked);
    paint_checkbox_box(ui.painter(), cb_rect, checked && interactive, visual_active);

    let lbl_rect = Rect::from_min_max(Pos2::new(cb_rect.max.x + 8.0, row.min.y), row.max);
    let lbl_resp = ui.interact(lbl_rect, egui::Id::NULL.with((id_seed, "exp")), sense);
    if interactive && lbl_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let title_col = if visual_active {
        Color32::from_rgb(0xE8, 0xE8, 0xEC)
    } else {
        Color32::from_rgb(0x6E, 0x6E, 0x74)
    };
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(lbl_rect.min.x, row.center().y),
        title,
        11.5,
        CtWeight::SemiBold,
        title_col,
        bg,
    );
    let mut cursor_x = lbl_rect.min.x
        + cleartype_text.measure_width(ui, title, 11.5, CtWeight::SemiBold, title_col, bg);
    if let Some(badge_id) = pro_badge {
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        ui.painter().image(
            badge_id,
            Rect::from_center_size(Pos2::new(cursor_x + 12.0, row.center().y), Vec2::splat(13.0)),
            uv,
            if visual_active {
                Color32::WHITE
            } else {
                Color32::from_white_alpha(130)
            },
        );
        cursor_x += 22.0;
    }
    paint_solid_triangle_caret(
        ui.painter(),
        Pos2::new(cursor_x + 10.0, row.center().y),
        expanded,
        if visual_active {
            Color32::from_rgb(0xA4, 0xA4, 0xAA)
        } else {
            Color32::from_rgb(0x68, 0x68, 0x6E)
        },
    );
    (
        interactive && cb_resp.clicked(),
        interactive && lbl_resp.clicked(),
    )
}

#[allow(clippy::too_many_arguments)]
fn paint_export_combo_row(
    ui: &mut egui::Ui,
    avail_w: f32,
    label_w: f32,
    field_w: f32,
    label: &str,
    value: &str,
    enabled: bool,
    open: bool,
    id_seed: &str,
    bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) -> (bool, Rect) {
    let (row, _) = ui.allocate_exact_size(Vec2::new(avail_w, 24.0), Sense::hover());
    let lcol = if enabled {
        Color32::from_rgb(0xD4, 0xD4, 0xDA)
    } else {
        Color32::from_rgb(0x52, 0x52, 0x58)
    };
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(row.min.x, row.center().y),
        label,
        11.5,
        CtWeight::Regular,
        lcol,
        bg,
    );

    let box_rect = Rect::from_min_size(
        Pos2::new(row.min.x + label_w, row.min.y),
        Vec2::new(field_w, 24.0),
    );
    let resp = ui.interact(
        box_rect,
        egui::Id::NULL.with(id_seed),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let fbg = if !enabled {
        Color32::from_rgb(0x2B, 0x2B, 0x2E)
    } else if resp.hovered() || open {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::from_rgb(0x3D, 0x3C, 0x41)
    } else {
        Color32::from_rgb(0x34, 0x33, 0x37)
    };
    ui.painter()
        .rect_filled(box_rect, CornerRadius::same(4), fbg);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(box_rect.min.x + 8.0, box_rect.center().y),
        value,
        11.5,
        CtWeight::SemiBold,
        if enabled {
            Color32::from_rgb(0xEC, 0xEC, 0xF0)
        } else {
            Color32::from_rgb(0x56, 0x56, 0x5C)
        },
        fbg,
    );
    paint_chevron_small(
        ui.painter(),
        Pos2::new(box_rect.max.x - 10.0, box_rect.center().y),
        open,
        if enabled {
            Color32::from_rgb(0xBC, 0xBC, 0xC2)
        } else {
            Color32::from_rgb(0x52, 0x52, 0x58)
        },
    );
    (enabled && resp.clicked(), box_rect)
}

fn paint_checkbox_box(painter: &egui::Painter, rect: Rect, checked: bool, active_style: bool) {
    if checked {
        painter.rect_filled(rect, CornerRadius::same(4), rgb(EditorPalette::BRAND_CYAN));
        let c = rect.center();
        painter.line_segment(
            [Pos2::new(c.x - 3.6, c.y), Pos2::new(c.x - 1.0, c.y + 2.6)],
            Stroke::new(1.6, Color32::WHITE),
        );
        painter.line_segment(
            [Pos2::new(c.x - 1.0, c.y + 2.6), Pos2::new(c.x + 3.8, c.y - 2.8)],
            Stroke::new(1.6, Color32::WHITE),
        );
    } else {
        let fill = if active_style {
            Color32::from_rgb(0x4E, 0x4E, 0x52)
        } else {
            Color32::from_rgb(0x36, 0x36, 0x3A)
        };
        painter.rect_filled(rect, CornerRadius::same(4), fill);
    }
}

fn paint_capcut_switch(
    ui: &mut egui::Ui,
    rect: Rect,
    id_seed: &str,
    checked: bool,
    enabled: bool,
) -> bool {
    let resp = ui.interact(
        rect,
        egui::Id::NULL.with(id_seed),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let track_bg = if checked && enabled {
        rgb(EditorPalette::BRAND_CYAN)
    } else if checked {
        Color32::from_rgb(0x28, 0x6A, 0x70)
    } else {
        Color32::from_rgb(0x48, 0x48, 0x4C)
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(9), track_bg);
    let knob_cx = if checked {
        rect.max.x - 9.0
    } else {
        rect.min.x + 9.0
    };
    ui.painter().circle_filled(
        Pos2::new(knob_cx, rect.center().y),
        6.5,
        if enabled {
            Color32::WHITE
        } else {
            Color32::from_rgb(0x90, 0x90, 0x96)
        },
    );
    enabled && resp.clicked()
}

fn paint_question_info_icon(
    ui: &mut egui::Ui,
    center: Pos2,
    id_seed: &str,
    bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) -> bool {
    let hit = Rect::from_center_size(center, Vec2::splat(16.0));
    let resp = ui.interact(hit, egui::Id::NULL.with(id_seed), Sense::hover());
    let col = if resp.hovered() {
        Color32::from_rgb(0xD4, 0xD4, 0xDA)
    } else {
        Color32::from_rgb(0x84, 0x84, 0x8A)
    };
    ui.painter().circle_stroke(center, 6.0, Stroke::new(1.0, col));
    cleartype_text.paint_center_w(ui, Pos2::new(center.x, center.y - 0.5), "?", 8.5, CtWeight::SemiBold, col, bg);
    resp.hovered()
}

#[allow(clippy::too_many_arguments)]
fn paint_capcut_radio(
    ui: &mut egui::Ui,
    rect: Rect,
    id_seed: &str,
    selected: bool,
    label: &str,
    enabled: bool,
    bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) -> bool {
    let resp = ui.interact(
        rect,
        egui::Id::NULL.with(id_seed),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let c = Pos2::new(rect.min.x + 6.5, rect.center().y);
    ui.painter().circle_stroke(
        c,
        6.0,
        Stroke::new(
            1.2,
            if selected && enabled {
                rgb(EditorPalette::BRAND_CYAN)
            } else {
                Color32::from_rgb(0x70, 0x70, 0x76)
            },
        ),
    );
    if selected {
        ui.painter().circle_filled(
            c,
            3.2,
            if enabled {
                rgb(EditorPalette::BRAND_CYAN)
            } else {
                Color32::from_rgb(0x70, 0x70, 0x76)
            },
        );
    }
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(rect.min.x + 19.0, rect.center().y),
        label,
        11.0,
        CtWeight::SemiBold,
        if enabled {
            Color32::from_rgb(0xD8, 0xD8, 0xDE)
        } else {
            Color32::from_rgb(0x70, 0x70, 0x76)
        },
        bg,
    );
    enabled && resp.clicked()
}

fn paint_solid_triangle_caret(painter: &egui::Painter, center: Pos2, up: bool, color: Color32) {
    let pts = if up {
        vec![
            Pos2::new(center.x - 3.2, center.y + 1.8),
            Pos2::new(center.x, center.y - 2.0),
            Pos2::new(center.x + 3.2, center.y + 1.8),
        ]
    } else {
        vec![
            Pos2::new(center.x - 3.2, center.y - 1.8),
            Pos2::new(center.x + 3.2, center.y - 1.8),
            Pos2::new(center.x, center.y + 2.0),
        ]
    };
    painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

fn paint_chevron_small(painter: &egui::Painter, center: Pos2, up: bool, color: Color32) {
    let pts = if up {
        vec![
            Pos2::new(center.x - 3.4, center.y + 1.6),
            Pos2::new(center.x, center.y - 1.8),
            Pos2::new(center.x + 3.4, center.y + 1.6),
        ]
    } else {
        vec![
            Pos2::new(center.x - 3.4, center.y - 1.6),
            Pos2::new(center.x, center.y + 1.8),
            Pos2::new(center.x + 3.4, center.y - 1.6),
        ]
    };
    painter.add(egui::Shape::line(pts, Stroke::new(1.4, color)));
}

/// Top-aligned, horizontally-centered aspect-ratio fit matching CapCut `ExportCoverPreview.qml`.
fn fit_cover_top_centered(bounds: Rect, aspect: f32) -> Rect {
    let ar = if aspect.is_finite() && aspect > 0.05 {
        aspect
    } else {
        16.0 / 9.0
    };
    let bw = bounds.width().max(1.0);
    let bh = bounds.height().max(1.0);
    let (w, h) = if ar >= 1.0 {
        let h_fit = (bw / ar).min(bh);
        (h_fit * ar, h_fit)
    } else {
        let w_fit = (bh * ar).min(bw);
        (w_fit, w_fit / ar)
    };
    let x = (bounds.center().x - w * 0.5).round();
    let y = bounds.min.y.round();
    Rect::from_min_size(Pos2::new(x, y), Vec2::new(w.round(), h.round()))
}

fn elide_right_text(
    ui: &egui::Ui,
    cleartype_text: &mut ClearTypeTextCache,
    text: &str,
    size: f32,
    max_w: f32,
    fg: Color32,
    bg: Color32,
) -> String {
    if cleartype_text.measure_width(ui, text, size, CtWeight::Regular, fg, bg) <= max_w {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut lo = 0_usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let cand = format!("{}...", chars[..mid].iter().collect::<String>());
        if cleartype_text.measure_width(ui, &cand, size, CtWeight::Regular, fg, bg) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    format!("{}...", chars[..lo].iter().collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_title_strips_illegal_windows_chars_and_trailing_dots() {
        assert_eq!(sanitize_export_title("my:video/clip*?\"<>|\n"), "myvideoclip");
        assert_eq!(clean_export_title_on_blur("demo..."), "demo");
        assert_eq!(clean_export_title_on_blur("..."), "Export");
        let long = "a".repeat(80);
        assert_eq!(sanitize_export_title(&long).len(), 50);
    }

    #[test]
    fn capcut_10_export_catalog_labels_order_and_dimensions_match_screenshots() {
        assert_eq!(
            ExportResolution::ALL.map(ExportResolution::label),
            ["480P", "720P", "1080P", "2K", "4K", "8K"]
        );
        assert_eq!(
            ExportBitrateMode::ALL.map(ExportBitrateMode::label),
            ["Lower", "Recommended", "Higher", "Custom"]
        );
        assert_eq!(
            ExportVideoCodec::ALL.map(ExportVideoCodec::label),
            ["H.264", "HEVC", "AV1", "RLE"]
        );
        assert_eq!(
            ExportVideoFormat::ALL.map(ExportVideoFormat::label),
            ["mov", "mp4"]
        );
        assert_eq!(
            ExportFrameRate::ALL.map(ExportFrameRate::label),
            ["24fps", "25fps", "29.97fps", "30fps", "50fps", "59.94fps", "60fps"]
        );
        assert_eq!(
            ExportAudioFormat::ALL.map(ExportAudioFormat::label),
            ["MP3", "WAV", "AAC", "FLAC"]
        );
        assert_eq!(
            ExportGifResolution::ALL.map(ExportGifResolution::label),
            ["240P", "320P", "640P"]
        );
        assert!(!ExportGifResolution::P240.is_pro());
        assert!(ExportGifResolution::P320.is_pro());
        assert!(ExportGifResolution::P640.is_pro());

        assert_eq!(resolve_output_dimensions(1080, 16.0 / 9.0), (1920, 1080));
        assert_eq!(resolve_output_dimensions(1080, 9.0 / 16.0), (1080, 1920));
        assert_eq!(resolve_output_dimensions(2160, 16.0 / 9.0), (3840, 2160));
        assert_eq!(resolve_output_dimensions(4320, 16.0 / 9.0), (7680, 4320));
    }

    #[test]
    fn export_defaults_and_draft_fps_mapping_match_capcut_10_rea() {
        // Every CapCut Modify Project Settings / `ProjectDetails` FPS format must map to its exact preset
        // (regression test: `"30.00fps"` previously concatenated digits into `3000` -> `60fps`!).
        assert_eq!(ExportFrameRate::from_project_label("24.00fps"), ExportFrameRate::Fps24);
        assert_eq!(ExportFrameRate::from_project_label("24.00 fps"), ExportFrameRate::Fps24);
        assert_eq!(ExportFrameRate::from_project_label("25.00fps"), ExportFrameRate::Fps25);
        assert_eq!(ExportFrameRate::from_project_label("29.97fps"), ExportFrameRate::Fps2997);
        assert_eq!(ExportFrameRate::from_project_label("30.00fps"), ExportFrameRate::Fps30);
        assert_eq!(ExportFrameRate::from_project_label("30.00 fps"), ExportFrameRate::Fps30);
        assert_eq!(ExportFrameRate::from_project_label("30fps"), ExportFrameRate::Fps30);
        assert_eq!(ExportFrameRate::from_project_label("50.00fps"), ExportFrameRate::Fps50);
        assert_eq!(ExportFrameRate::from_project_label("59.94fps"), ExportFrameRate::Fps5994);
        assert_eq!(ExportFrameRate::from_project_label("60.00fps"), ExportFrameRate::Fps60);
        assert_eq!(ExportFrameRate::from_project_label(""), ExportFrameRate::Fps30);

        // Fresh CapCut 10.0 project defaults when opening Export (`ExportVideoOptionsPanelModel` REA):
        // Resolution=`1080P`, Bit rate=`Recommended`, Codec=`H.264`, Format=`mp4`, Frame rate=`30fps`,
        // Color space=`Rec. 709 SDR`, Video=checked, Remove watermark=ON, Sync=checked, Audio/GIF/Captions=OFF.
        let mut ws = EditorWorkspaceState::new_project("1214", "C:/Projects");
        let mut dlg = ExportDialogState::default();
        dlg.open_for_project(&ws);
        assert_eq!(dlg.settings.resolution, ExportResolution::P1080);
        assert_eq!(dlg.settings.bitrate_mode, ExportBitrateMode::Recommended);
        assert_eq!(dlg.settings.codec, ExportVideoCodec::H264);
        assert_eq!(dlg.settings.format, ExportVideoFormat::Mp4);
        assert_eq!(dlg.settings.frame_rate, ExportFrameRate::Fps30);
        assert_eq!(dlg.settings.project_fps, ExportFrameRate::Fps30);
        assert_eq!(dlg.settings.color_space, "Rec. 709 SDR");
        assert!(dlg.settings.video_enabled);
        assert!(dlg.settings.remove_watermark);
        assert!(dlg.settings.sync_to_space);
        assert!(!dlg.settings.audio_enabled);
        assert!(!dlg.settings.gif_enabled);
        assert!(!dlg.settings.captions_enabled);
        assert!(!dlg.settings.copyright_check);

        // Changing project FPS to 24.00fps updates Export default Frame rate to 24fps;
        // overriding Frame rate inside Export resets back to draft FPS on reopen (`defaultFrameRate` 0x1846f5e70),
        // while user's Resolution/Bitrate/Codec/Format choices persist (`Modules/Export`).
        ws.details.frame_rate = "24.00fps".to_owned();
        dlg.settings.resolution = ExportResolution::K4;
        dlg.resolution_user_modified = true;
        dlg.settings.frame_rate = ExportFrameRate::Fps60;
        dlg.open_for_project(&ws);
        assert_eq!(dlg.settings.resolution, ExportResolution::K4);
        assert_eq!(dlg.settings.frame_rate, ExportFrameRate::Fps24);
        assert_eq!(dlg.settings.project_fps, ExportFrameRate::Fps24);
    }

    #[test]
    fn size_estimation_and_footer_format_match_capcut_10() {
        let mut s = ExportSettings::default();
        assert_eq!(s.color_space, "Rec. 709 SDR");
        assert!(s.remove_watermark);
        assert!(s.sync_to_space);
        assert_eq!(s.gif_resolution, ExportGifResolution::P240);

        // 21s @ 1080P Recommended H.264 30fps -> ~20 MB matching screenshot 1!
        let est_21s = estimate_export_size_bytes(&s, 21.0);
        let footer = format_capcut_export_footer_info(21.0, est_21s);
        assert!(footer.starts_with("Duration: 21s | Size: about "));
        assert!(footer.ends_with(" MB"));

        s.resolution = ExportResolution::K8;
        let sz_8k = estimate_export_size_bytes(&s, 10.0);
        s.resolution = ExportResolution::P1080;
        let sz_1080 = estimate_export_size_bytes(&s, 10.0);
        assert!(sz_8k > sz_1080 * 5);

        s.video_enabled = false;
        s.audio_enabled = true;
        s.audio_format = ExportAudioFormat::Mp3;
        let sz_mp3 = estimate_export_size_bytes(&s, 10.0);
        s.audio_format = ExportAudioFormat::Wav;
        let sz_wav = estimate_export_size_bytes(&s, 10.0);
        assert!(sz_wav > sz_mp3 * 5);
    }

    #[test]
    fn ffmpeg_video_audio_gif_and_captions_builders_support_all_capcut_10_options() {
        let snap = ExportTimelineSnapshot {
            clips: vec![ExportClipItem {
                path: PathBuf::from("C:/tmp/clip1.mp4"),
                kind: MediaAssetKind::Video,
                track_index: 0,
                start_secs: 0.0,
                trim_in_secs: 1.5,
                duration_secs: 4.0,
                volume_linear: 1.0,
                include_video: true,
                include_audio: true,
                transform: VideoTransform {
                    scale_x: 120.0,
                    scale_y: 120.0,
                    uniform_scale: true,
                    pos_x: 50.0,
                    pos_y: -30.0,
                    rotate_deg: 15.0,
                    ..VideoTransform::default()
                },
                mirror_h: true,
                source_w: 1920,
                source_h: 1080,
            }],
            total_duration_secs: 4.0,
            clip_basic_fx: Vec::new(),
            canvas_aspect_ratio: 16.0 / 9.0,
        };
        let mut s = ExportSettings::default();
        s.codec = ExportVideoCodec::Hevc;
        s.frame_rate = ExportFrameRate::Fps2997;
        s.bitrate_mode = ExportBitrateMode::Custom;
        s.custom_bitrate_kbps = 10_000;
        s.custom_vbr = false;
        let args = build_ffmpeg_video_args(&snap, &s, &[true], Path::new("C:/tmp/out.mp4"));
        let joined = args.join(" ");
        assert!(joined.contains("-progress pipe:1"));
        assert!(joined.contains("libx265"));
        assert!(joined.contains("hvc1"));
        assert!(joined.contains("30000/1001"));
        assert!(joined.contains("hflip"));
        assert!(joined.contains("-minrate 10000k"));

        s.codec = ExportVideoCodec::Rle;
        let rle_args = build_ffmpeg_video_args(&snap, &s, &[true], Path::new("C:/tmp/out.mov"));
        let rle_joined = rle_args.join(" ");
        assert!(rle_joined.contains("qtrle"));
        assert!(rle_joined.contains("argb"));

        let a_args = build_ffmpeg_audio_args(
            &snap,
            ExportAudioFormat::Flac,
            &[true],
            Path::new("C:/tmp/out.flac"),
        );
        assert!(a_args.join(" ").contains("-c:a flac"));

        let g_args = build_ffmpeg_gif_args(
            &snap,
            ExportGifResolution::P320,
            Path::new("C:/tmp/out.gif"),
        );
        assert!(g_args.join(" ").contains("palettegen"));

        let srt = build_caption_export_content("1214", 21.5, ExportCaptionFormat::Srt);
        assert!(srt.contains("00:00:00,000 --> 00:00:21,500"));
        assert!(srt.contains("1214"));
    }

    #[test]
    fn ffmpeg_e2e_renders_real_mp4_mp3_and_gif_from_timeline_snapshot() {
        if hidden_command("ffmpeg").arg("-version").output().is_err() {
            return;
        }
        let tmp_dir = std::env::temp_dir().join(format!(
            "alurstudio_export_e2e_{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&tmp_dir);
        let src_mp4 = tmp_dir.join("src.mp4");
        let src_gen = hidden_command("ffmpeg")
            .args([
                "-y",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc=duration=1.0:size=320x180:rate=24",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=1.0",
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-shortest",
            ])
            .arg(&src_mp4)
            .output()
            .expect("generate synthetic source mp4");
        assert!(
            src_gen.status.success(),
            "synthetic src generation failed: {}",
            String::from_utf8_lossy(&src_gen.stderr)
        );
        assert!(probe_has_audio_stream(&src_mp4));

        let snap = ExportTimelineSnapshot {
            clips: vec![ExportClipItem {
                path: src_mp4.clone(),
                kind: MediaAssetKind::Video,
                track_index: 0,
                start_secs: 0.0,
                trim_in_secs: 0.1,
                duration_secs: 0.6,
                volume_linear: 0.85,
                include_video: true,
                include_audio: true,
                transform: VideoTransform {
                    scale_x: 110.0,
                    scale_y: 110.0,
                    uniform_scale: true,
                    pos_x: 12.0,
                    pos_y: -8.0,
                    rotate_deg: 5.0,
                    ..VideoTransform::default()
                },
                mirror_h: true,
                source_w: 320,
                source_h: 180,
            }],
            total_duration_secs: 0.6,
            clip_basic_fx: Vec::new(),
            canvas_aspect_ratio: 16.0 / 9.0,
        };

        let mut settings = ExportSettings::default();
        settings.resolution = ExportResolution::P480;
        settings.frame_rate = ExportFrameRate::Fps2997;
        settings.codec = ExportVideoCodec::H264;
        settings.format = ExportVideoFormat::Mp4;

        let out_mp4 = tmp_dir.join("out.mp4");
        let v_args = build_ffmpeg_video_args(&snap, &settings, &[true], &out_mp4);
        let v_out = hidden_command("ffmpeg")
            .args(&v_args)
            .output()
            .expect("run video export");
        assert!(
            v_out.status.success(),
            "video export failed: {}",
            String::from_utf8_lossy(&v_out.stderr)
        );
        assert!(std::fs::metadata(&out_mp4).map(|m| m.len()).unwrap_or(0) > 2_000);

        let out_mp3 = tmp_dir.join("out.mp3");
        let a_args = build_ffmpeg_audio_args(&snap, ExportAudioFormat::Mp3, &[true], &out_mp3);
        let a_out = hidden_command("ffmpeg")
            .args(&a_args)
            .output()
            .expect("run audio export");
        assert!(
            a_out.status.success(),
            "audio export failed: {}",
            String::from_utf8_lossy(&a_out.stderr)
        );
        assert!(std::fs::metadata(&out_mp3).map(|m| m.len()).unwrap_or(0) > 1_000);

        let out_gif = tmp_dir.join("out.gif");
        let g_args = build_ffmpeg_gif_args(&snap, ExportGifResolution::P240, &out_gif);
        let g_out = hidden_command("ffmpeg")
            .args(&g_args)
            .output()
            .expect("run gif export");
        assert!(
            g_out.status.success(),
            "gif export failed: {}",
            String::from_utf8_lossy(&g_out.stderr)
        );
        assert!(std::fs::metadata(&out_gif).map(|m| m.len()).unwrap_or(0) > 500);

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn capcut_10_export_dedup_full_path_compiling_rows_smart_crop_and_fast_photo_ffmpeg_match_rea() {
        // 1. Auto-dedup filename (`1215` -> `1215(1)` -> `1215(2)`) & full `Export to` file path (`f_006`).
        let tmp_dir = std::env::temp_dir().join(format!(
            "alurstudio_export_dedup_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).expect("create temp dedup dir");
        let dir_str = tmp_dir.to_string_lossy().replace('\\', "/");

        assert_eq!(deduplicate_export_title(&dir_str, "1215", "mp4"), "1215");
        std::fs::write(tmp_dir.join("1215.mp4"), b"dummy").expect("seed 1215.mp4");
        assert_eq!(deduplicate_export_title(&dir_str, "1215", "mp4"), "1215(1)");
        std::fs::write(tmp_dir.join("1215(1).mp4"), b"dummy").expect("seed 1215(1).mp4");
        assert_eq!(deduplicate_export_title(&dir_str, "1215", "mp4"), "1215(2)");

        // Modal title keeps `project_title` (`1215`) while `Name` and `Export to` show `1215(2)` & full `.mp4`.
        let ws = EditorWorkspaceState::new_project("1215", "C:/Projects");
        let mut dlg = ExportDialogState::default();
        dlg.settings.export_dir = dir_str.clone();
        dlg.open_for_project(&ws);
        assert_eq!(dlg.project_title, "1215");
        assert_eq!(dlg.settings.title, "1215(2)");
        assert_eq!(
            dlg.settings.display_export_path(),
            format!("{dir_str}/1215(2).mp4")
        );

        let _ = std::fs::remove_dir_all(&tmp_dir);

        // 2. Exact 9 CapCut `Exporting` summary rows (`ExportCompileRightPanel.qml`, `f_018.png`).
        let mut settings = ExportSettings::default();
        settings.title = "1215(1)".to_owned();
        let rows = build_compiling_summary_rows(&settings, 54.0);
        let keys: Vec<&str> = rows.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(
            keys,
            vec![
                "Video Name:",
                "Duration:",
                "Size:",
                "Resolution:",
                "Bitrate:",
                "Codec:",
                "Format:",
                "Color space:",
                "Frame rate:",
            ]
        );
        assert_eq!(rows[0].1, "1215(1)");
        assert_eq!(rows[1].1, "54s");
        assert!(rows[2].1.ends_with("(Estimated)"));
        assert_eq!(rows[3].1, "1080P");
        assert_eq!(rows[4].1, "Recommended");
        assert_eq!(rows[5].1, "H.264");
        assert_eq!(rows[6].1, "mp4");
        assert_eq!(rows[7].1, "Rec. 709 SDR");
        assert_eq!(rows[8].1, "30fps");
        assert_eq!(format_capcut_compact_duration(54.0), "54s");
        assert_eq!(format_capcut_compact_duration(80.0), "1m 20s");

        // 3. Smart-Crop 9:16 trigger (`ExportAICropPlayer.qml:35`: only when aspect != 9:16).
        assert!(needs_smart_crop_9_16(1.0));
        assert!(needs_smart_crop_9_16(16.0 / 9.0));
        assert!(!needs_smart_crop_9_16(9.0 / 16.0));

        // 4. Optimized photo FFmpeg args (`-framerate 1 -loop 1`, `r=1` base canvas, `yuv420p` for opaque JPG, `veryfast` at 1080P).
        let photo_snap = ExportTimelineSnapshot {
            clips: vec![ExportClipItem {
                path: PathBuf::from("C:/tmp/cover.jpg"),
                kind: MediaAssetKind::Photo,
                track_index: 0,
                start_secs: 0.0,
                trim_in_secs: 0.0,
                duration_secs: 54.0,
                volume_linear: 1.0,
                include_video: true,
                include_audio: false,
                transform: VideoTransform::default(),
                mirror_h: false,
                source_w: 1080,
                source_h: 1080,
            }],
            total_duration_secs: 54.0,
            clip_basic_fx: Vec::new(),
            canvas_aspect_ratio: 1.0,
        };
        let v_args = build_ffmpeg_video_args(&photo_snap, &settings, &[false], Path::new("C:/tmp/out.mp4"));
        let joined = v_args.join(" ");
        assert!(joined.contains("-framerate 1 -loop 1"));
        assert!(joined.contains("color=c=black:s=1080x1080:r=1"));
        assert!(joined.contains("-preset veryfast"));
        assert!(joined.contains("[0:v]format=yuv420p[vbase]"));
        assert!(joined.contains("flags=lanczos,format=yuv420p"));
        assert!(joined.contains(":format=auto"));
    }

    #[test]
    fn capcut_10_8k_hevc_rea_bitrate_size_guard_and_fast_pipeline_match_recordings() {
        // 1. Exact `VECreator.dll` `ExportUtils::maxBitrate` (`0x1846342f0..0x1846343b9`).
        assert_eq!(ExportResolution::P480.max_bitrate_kbps(), 18_000);
        assert_eq!(ExportResolution::P720.max_bitrate_kbps(), 30_000);
        assert_eq!(ExportResolution::P1080.max_bitrate_kbps(), 50_000);
        assert_eq!(ExportResolution::K2.max_bitrate_kbps(), 100_000);
        assert_eq!(ExportResolution::K4.max_bitrate_kbps(), 160_000);
        assert_eq!(ExportResolution::K8.max_bitrate_kbps(), 480_000);

        // 2. Exact CapCut 10.0 `calculatedExportClipsFileSize` MB outputs matching screen recordings:
        //    - 53.6s 1080P Recommended 30fps H.264 -> `53 MB` (`f_018.png`)
        //    - 53.6s 1080P Recommended 30fps HEVC  -> `39 MB` (`f_004.png`)
        //    - 53.6s 8K    Recommended 30fps HEVC  -> `308 MB` (`f_010.png` & `Exporting` card)
        let mut s = ExportSettings::default();
        s.resolution = ExportResolution::P1080;
        s.bitrate_mode = ExportBitrateMode::Recommended;
        s.frame_rate = ExportFrameRate::Fps30;
        s.codec = ExportVideoCodec::H264;
        assert_eq!(
            format_file_size(estimate_export_size_bytes(&s, 53.6)),
            "53 MB"
        );

        s.codec = ExportVideoCodec::Hevc;
        assert_eq!(
            format_capcut_export_footer_info(53.6, estimate_export_size_bytes(&s, 53.6)),
            "Duration: 54s | Size: about 39 MB"
        );

        s.resolution = ExportResolution::K8;
        assert_eq!(
            format_capcut_export_footer_info(53.6, estimate_export_size_bytes(&s, 53.6)),
            "Duration: 54s | Size: about 308 MB"
        );
        let rows = build_compiling_summary_rows(&s, 53.6);
        assert_eq!(rows[2], ("Size:".to_owned(), "308 MB(Estimated)".to_owned()));
        assert_eq!(rows[3], ("Resolution:".to_owned(), "8K".to_owned()));
        assert_eq!(rows[5], ("Codec:".to_owned(), "HEVC".to_owned()));

        // 3. Exact 8K max-edge clamping (`7680`px) & bidirectional 8K <-> H.264 codec guard.
        assert_eq!(resolve_output_dimensions(4320, 1.0), (4320, 4320));
        assert_eq!(resolve_output_dimensions(4320, 16.0 / 9.0), (7680, 4320));
        let (uw, uh) = resolve_output_dimensions(4320, 21.0 / 9.0);
        assert_eq!(uw, 7680);
        assert!(uh <= 3300 && uh % 2 == 0);
        assert_eq!(
            ExportVideoCodec::available_for_resolution(ExportResolution::K8),
            &ExportVideoCodec::ALL
        );
        s.codec = ExportVideoCodec::H264;
        apply_resolution_codec_guard(&mut s);
        assert_eq!(s.codec, ExportVideoCodec::Hevc);

        // 4. 8K HEVC static-photo fast pipeline (`r=1`, `yuv420p`, `ultrafast`, `bframes=0:keyint=150`).
        let photo_8k = ExportTimelineSnapshot {
            clips: vec![ExportClipItem {
                path: PathBuf::from("C:/tmp/photo.jpg"),
                kind: MediaAssetKind::Photo,
                track_index: 0,
                start_secs: 0.0,
                trim_in_secs: 0.0,
                duration_secs: 53.6,
                volume_linear: 1.0,
                include_video: true,
                include_audio: false,
                transform: VideoTransform::default(),
                mirror_h: false,
                source_w: 1080,
                source_h: 1080,
            }],
            total_duration_secs: 53.6,
            clip_basic_fx: Vec::new(),
            canvas_aspect_ratio: 1.0,
        };
        let args_8k = build_ffmpeg_video_args(&photo_8k, &s, &[false], Path::new("C:/tmp/8k.mp4"));
        let joined_8k = args_8k.join(" ");
        assert!(joined_8k.contains("color=c=black:s=4320x4320:r=1"));
        assert!(joined_8k.contains("flags=lanczos,format=yuv420p"));
        assert!(joined_8k.contains("-preset ultrafast"));
        assert!(joined_8k.contains("-x265-params log-level=error:bframes=0:keyint=150"));
        assert!(joined_8k.contains("-tag:v hvc1"));
        assert!(joined_8k.contains("fps=30,format=yuv420p[vout]"));

        // 5. Transparent PNG / rotated clips preserve `yuva420p`, and fractional photo cuts keep full base FPS.
        let mut png_rot = photo_8k.clone();
        png_rot.clips[0].path = PathBuf::from("C:/tmp/sticker.png");
        png_rot.clips[0].duration_secs = 2.5;
        png_rot.clips.push(ExportClipItem {
            path: PathBuf::from("C:/tmp/photo2.jpg"),
            kind: MediaAssetKind::Photo,
            track_index: 0,
            start_secs: 2.5,
            trim_in_secs: 0.0,
            duration_secs: 2.5,
            volume_linear: 1.0,
            include_video: true,
            include_audio: false,
            transform: VideoTransform {
                rotate_deg: 12.0,
                ..VideoTransform::default()
            },
            mirror_h: false,
            source_w: 1080,
            source_h: 1080,
        });
        png_rot.total_duration_secs = 5.0;
        let args_rot = build_ffmpeg_video_args(&png_rot, &s, &[false, false], Path::new("C:/tmp/rot.mp4"));
        let joined_rot = args_rot.join(" ");
        assert!(joined_rot.contains("color=c=black:s=4320x4320:r=30"));
        assert!(joined_rot.contains("format=yuva420p"));
    }

    #[test]
    fn capcut_10_all_six_resolutions_bitrate_size_dimensions_clamp_and_presets_match_rea() {
        // 1. Exact CapCut 10.0 live `MMKV/settings_json` `export_bit_rate` + `VECreator.dll` local
        //    fallback MB outputs across ALL 6 resolutions (`480P`, `720P`, `1080P`, `2K`, `4K`, `8K`)
        //    for `53.6s @ 30fps` across `H.264`, `HEVC`, `AV1` and `Lower / Recommended / Higher`.
        let expected_30fps_mb: &[(ExportResolution, ExportVideoCodec, [&str; 3])] = &[
            (ExportResolution::P480, ExportVideoCodec::H264, ["8.1 MB", "19 MB", "27 MB"]),
            (ExportResolution::P480, ExportVideoCodec::Hevc, ["6.9 MB", "14 MB", "23 MB"]),
            (ExportResolution::P480, ExportVideoCodec::Av1, ["7.3 MB", "14 MB", "20 MB"]),
            (ExportResolution::P720, ExportVideoCodec::H264, ["22 MB", "45 MB", "53 MB"]),
            (ExportResolution::P720, ExportVideoCodec::Hevc, ["19 MB", "33 MB", "46 MB"]),
            (ExportResolution::P720, ExportVideoCodec::Av1, ["20 MB", "33 MB", "40 MB"]),
            (ExportResolution::P1080, ExportVideoCodec::H264, ["36 MB", "53 MB", "66 MB"]),
            (ExportResolution::P1080, ExportVideoCodec::Hevc, ["31 MB", "39 MB", "57 MB"]),
            (ExportResolution::P1080, ExportVideoCodec::Av1, ["33 MB", "40 MB", "50 MB"]),
            (ExportResolution::K2, ExportVideoCodec::H264, ["53 MB", "79 MB", "110 MB"]),
            (ExportResolution::K2, ExportVideoCodec::Hevc, ["46 MB", "58 MB", "95 MB"]),
            (ExportResolution::K2, ExportVideoCodec::Av1, ["50 MB", "66 MB", "82 MB"]),
            (ExportResolution::K4, ExportVideoCodec::H264, ["88 MB", "123 MB", "154 MB"]),
            (ExportResolution::K4, ExportVideoCodec::Hevc, ["76 MB", "90 MB", "132 MB"]),
            (ExportResolution::K4, ExportVideoCodec::Av1, ["82 MB", "99 MB", "115 MB"]),
            (ExportResolution::K8, ExportVideoCodec::Hevc, ["263 MB", "308 MB", "353 MB"]),
            (ExportResolution::K8, ExportVideoCodec::Av1, ["229 MB", "269 MB", "308 MB"]),
        ];
        let modes = [
            ExportBitrateMode::Lower,
            ExportBitrateMode::Recommended,
            ExportBitrateMode::Higher,
        ];
        for &(res, codec, expected_labels) in expected_30fps_mb {
            for (mi, &mode) in modes.iter().enumerate() {
                let mut s = ExportSettings::default();
                s.resolution = res;
                s.codec = codec;
                s.bitrate_mode = mode;
                s.frame_rate = ExportFrameRate::Fps30;
                assert_eq!(
                    format_file_size(estimate_export_size_bytes(&s, 53.6)),
                    expected_labels[mi],
                    "mismatch for {:?} {:?} {:?}",
                    res,
                    codec,
                    mode
                );
            }
        }

        // 2. Exact `export_bit_rate` kbps across non-30fps buckets (`24fps`, `50fps`, `60fps`).
        let mut s_fps = ExportSettings::default();
        s_fps.bitrate_mode = ExportBitrateMode::Recommended;
        s_fps.codec = ExportVideoCodec::H264;
        s_fps.resolution = ExportResolution::P480;
        s_fps.frame_rate = ExportFrameRate::Fps50;
        assert_eq!(effective_video_bitrate_kbps(&s_fps), 4_000);
        s_fps.frame_rate = ExportFrameRate::Fps60;
        assert_eq!(effective_video_bitrate_kbps(&s_fps), 5_000);
        s_fps.resolution = ExportResolution::P1080;
        s_fps.frame_rate = ExportFrameRate::Fps24;
        assert_eq!(effective_video_bitrate_kbps(&s_fps), 11_000);
        s_fps.codec = ExportVideoCodec::Hevc;
        assert_eq!(effective_video_bitrate_kbps(&s_fps), 9_350);
        s_fps.resolution = ExportResolution::K2;
        s_fps.frame_rate = ExportFrameRate::Fps60;
        assert_eq!(effective_video_bitrate_kbps(&s_fps), 22_100);
        s_fps.resolution = ExportResolution::K4;
        s_fps.frame_rate = ExportFrameRate::Fps60;
        assert_eq!(effective_video_bitrate_kbps(&s_fps), 42_500);

        // 3. Exact `resolve_output_dimensions` for all 6 resolutions (`16:9` & `1:1`).
        let expected_dims: &[(ExportResolution, (u32, u32), (u32, u32))] = &[
            (ExportResolution::P480, (854, 480), (480, 480)),
            (ExportResolution::P720, (1280, 720), (720, 720)),
            (ExportResolution::P1080, (1920, 1080), (1080, 1080)),
            (ExportResolution::K2, (2560, 1440), (1440, 1440)),
            (ExportResolution::K4, (3840, 2160), (2160, 2160)),
            (ExportResolution::K8, (7680, 4320), (4320, 4320)),
        ];
        for &(res, d169, d11) in expected_dims {
            assert_eq!(resolve_output_dimensions(res.short_edge(), 16.0 / 9.0), d169);
            assert_eq!(resolve_output_dimensions(res.short_edge(), 1.0), d11);
        }

        // 4. `ExportVideoOptionsPanel.qml:365-379` custom bitrate auto-clamp on resolution downgrade.
        let mut s_clamp = ExportSettings::default();
        s_clamp.bitrate_mode = ExportBitrateMode::Custom;
        s_clamp.resolution = ExportResolution::K4;
        s_clamp.custom_bitrate_kbps = 120_000;
        s_clamp.custom_bitrate_text = "120000".to_owned();
        s_clamp.resolution = ExportResolution::P480;
        apply_resolution_codec_guard(&mut s_clamp);
        assert_eq!(s_clamp.custom_bitrate_kbps, 18_000);
        assert_eq!(s_clamp.custom_bitrate_text, "18000");

        // 5. Fast CPU FFmpeg encoder presets across all 6 resolution tiers (`480P..8K`).
        let photo_169 = ExportTimelineSnapshot {
            clips: vec![ExportClipItem {
                path: PathBuf::from("C:/tmp/frame.jpg"),
                kind: MediaAssetKind::Photo,
                track_index: 0,
                start_secs: 0.0,
                trim_in_secs: 0.0,
                duration_secs: 10.0,
                volume_linear: 1.0,
                include_video: true,
                include_audio: false,
                transform: VideoTransform::default(),
                mirror_h: false,
                source_w: 1920,
                source_h: 1080,
            }],
            total_duration_secs: 10.0,
            clip_basic_fx: Vec::new(),
            canvas_aspect_ratio: 16.0 / 9.0,
        };
        let mut s_enc = ExportSettings::default();
        for (res, codec, expect_preset) in [
            (ExportResolution::P480, ExportVideoCodec::H264, "-preset veryfast"),
            (ExportResolution::P720, ExportVideoCodec::H264, "-preset veryfast"),
            (ExportResolution::P1080, ExportVideoCodec::H264, "-preset veryfast"),
            (ExportResolution::K2, ExportVideoCodec::H264, "-preset superfast"),
            (ExportResolution::K4, ExportVideoCodec::H264, "-preset ultrafast"),
            (ExportResolution::P1080, ExportVideoCodec::Hevc, "-preset veryfast"),
            (ExportResolution::K2, ExportVideoCodec::Hevc, "-preset ultrafast"),
            (ExportResolution::K4, ExportVideoCodec::Hevc, "-preset ultrafast"),
            (ExportResolution::K8, ExportVideoCodec::Hevc, "-preset ultrafast"),
        ] {
            s_enc.resolution = res;
            s_enc.codec = codec;
            let joined = build_ffmpeg_video_args(&photo_169, &s_enc, &[false], Path::new("C:/tmp/o.mp4")).join(" ");
            assert!(
                joined.contains(expect_preset),
                "{:?} {:?} missing `{expect_preset}`",
                res,
                codec
            );
        }
    }

    #[test]
    fn capcut_10_all_four_codecs_format_locks_realtime_av1_and_real_ffmpeg_e2e_match_rea() {
        // 1. All 4 CapCut 10.0 codecs (`H.264`, `HEVC`, `AV1`, `RLE`) remain listed even at `8K`.
        assert_eq!(
            ExportVideoCodec::available_for_resolution(ExportResolution::K8),
            &[
                ExportVideoCodec::H264,
                ExportVideoCodec::Hevc,
                ExportVideoCodec::Av1,
                ExportVideoCodec::Rle,
            ]
        );

        // 2. Exact `VECreator.dll` `0x1846fbe5b..0x1846fc276` per-codec container locks (`formatEnableList`):
        //    - `H.264` & `HEVC`: both `mov` and `mp4` enabled.
        //    - `AV1`: `mp4` only (`mov` disabled).
        //    - `RLE`: `mov` only (`mp4` disabled).
        for c in [ExportVideoCodec::H264, ExportVideoCodec::Hevc] {
            assert!(c.is_format_enabled(ExportVideoFormat::Mov));
            assert!(c.is_format_enabled(ExportVideoFormat::Mp4));
        }
        assert!(!ExportVideoCodec::Av1.is_format_enabled(ExportVideoFormat::Mov));
        assert!(ExportVideoCodec::Av1.is_format_enabled(ExportVideoFormat::Mp4));
        assert!(ExportVideoCodec::Rle.is_format_enabled(ExportVideoFormat::Mov));
        assert!(!ExportVideoCodec::Rle.is_format_enabled(ExportVideoFormat::Mp4));

        let mut s = ExportSettings::default();
        s.format = ExportVideoFormat::Mov;
        s.codec = ExportVideoCodec::Av1;
        apply_on_codec_selected(&mut s);
        assert_eq!(s.format, ExportVideoFormat::Mp4);
        assert_eq!(s.primary_extension(), "mp4");

        s.codec = ExportVideoCodec::Rle;
        apply_on_codec_selected(&mut s);
        assert_eq!(s.format, ExportVideoFormat::Mov);
        assert_eq!(s.primary_extension(), "mov");
        let rows = build_compiling_summary_rows(&s, 10.0);
        assert_eq!(rows[5], ("Codec:".to_owned(), "RLE".to_owned()));
        assert_eq!(rows[6], ("Format:".to_owned(), "mov".to_owned()));

        // Selecting `H.264` explicitly while at `8K` stays selectable; selecting `8K` while `H.264` switches to `HEVC`.
        s.resolution = ExportResolution::K8;
        s.codec = ExportVideoCodec::H264;
        apply_on_codec_selected(&mut s);
        assert_eq!(s.codec, ExportVideoCodec::H264);
        apply_resolution_codec_guard(&mut s);
        assert_eq!(s.codec, ExportVideoCodec::Hevc);

        // 3. Realtime tiled AV1 args across `1080P` (`2x2`), `4K` (`4x2`), `8K` (`4x4`).
        let snap_169 = ExportTimelineSnapshot {
            clips: vec![ExportClipItem {
                path: PathBuf::from("C:/tmp/f.jpg"),
                kind: MediaAssetKind::Photo,
                track_index: 0,
                start_secs: 0.0,
                trim_in_secs: 0.0,
                duration_secs: 2.0,
                volume_linear: 1.0,
                include_video: true,
                include_audio: false,
                transform: VideoTransform::default(),
                mirror_h: false,
                source_w: 1920,
                source_h: 1080,
            }],
            total_duration_secs: 2.0,
            clip_basic_fx: Vec::new(),
            canvas_aspect_ratio: 16.0 / 9.0,
        };
        s.codec = ExportVideoCodec::Av1;
        for (res, tiles) in [
            (ExportResolution::P1080, "-tiles 2x2"),
            (ExportResolution::K4, "-tiles 4x2"),
            (ExportResolution::K8, "-tiles 4x4"),
        ] {
            s.resolution = res;
            let joined = build_ffmpeg_video_args(&snap_169, &s, &[false], Path::new("C:/tmp/av1.mp4")).join(" ");
            assert!(joined.contains("libaom-av1"));
            assert!(joined.contains("-usage realtime -cpu-used 8 -row-mt 1"));
            assert!(joined.contains(tiles));
            assert!(joined.contains("-lag-in-frames 0"));
        }

        // 4. Real FFmpeg E2E encode for all 4 codecs (`H.264`, `HEVC`, `AV1`, `RLE`).
        if hidden_command("ffmpeg").arg("-version").output().is_err() {
            return;
        }
        let tmp_dir = std::env::temp_dir().join(format!(
            "alurstudio_4codecs_e2e_{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&tmp_dir);
        let src_jpg = tmp_dir.join("src.jpg");
        let gen_img = hidden_command("ffmpeg")
            .args([
                "-y",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=480x480:d=1",
                "-frames:v",
                "1",
            ])
            .arg(&src_jpg)
            .output()
            .expect("generate test jpg");
        assert!(gen_img.status.success());

        let snap_e2e = ExportTimelineSnapshot {
            clips: vec![ExportClipItem {
                path: src_jpg,
                kind: MediaAssetKind::Photo,
                track_index: 0,
                start_secs: 0.0,
                trim_in_secs: 0.0,
                duration_secs: 0.4,
                volume_linear: 1.0,
                include_video: true,
                include_audio: false,
                transform: VideoTransform::default(),
                mirror_h: false,
                source_w: 480,
                source_h: 480,
            }],
            total_duration_secs: 0.4,
            clip_basic_fx: Vec::new(),
            canvas_aspect_ratio: 1.0,
        };
        for codec in ExportVideoCodec::ALL {
            let mut cs = ExportSettings::default();
            cs.resolution = ExportResolution::P480;
            cs.frame_rate = ExportFrameRate::Fps24;
            cs.codec = codec;
            apply_on_codec_selected(&mut cs);
            let ext = cs.primary_extension();
            let out = tmp_dir.join(format!("out_{:?}.{ext}", codec));
            let args = build_ffmpeg_video_args(&snap_e2e, &cs, &[false], &out);
            let res = hidden_command("ffmpeg")
                .args(&args)
                .output()
                .expect("run codec export");
            assert!(
                res.status.success(),
                "{:?} export failed: {}",
                codec,
                String::from_utf8_lossy(&res.stderr)
            );
            assert!(
                std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0) > 1_000,
                "{:?} output file empty",
                codec
            );
        }
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn capcut_10_export_finish_audio_routing_and_real_mp4_autoplay_lifecycle_match_rea() {
        // 1. Exclusive audio gain routing across Original vs 9:16 Smart-Crop players (`ExportAICropPlayer.qml`).
        let mut fs = ExportFinishShareState::default();
        assert_eq!(fs.resolve_audio_gains(), (1.0, 0.0));

        // When 9:16 finishes while Original is actively playing, Original keeps audio until 9:16 takes focus.
        fs.smart_crop_finished = true;
        fs.smart_crop_playing = true;
        assert_eq!(fs.resolve_audio_gains(), (1.0, 0.0));

        // Switching audio focus to 9:16 (clicking Play/Seek/Radio on 9:16) routes audio exclusively to 9:16.
        fs.prefer_9_16_audio = true;
        assert_eq!(fs.resolve_audio_gains(), (0.0, 1.0));

        // Pausing 9:16 restores audio to Original if Original is still playing; pausing both silences both.
        fs.smart_crop_playing = false;
        assert_eq!(fs.resolve_audio_gains(), (1.0, 0.0));
        fs.original_playing = false;
        assert_eq!(fs.resolve_audio_gains(), (0.0, 0.0));

        // Scrubbing temporarily mutes audio until pointer release (`PlayerToolbarItem.qml`).
        fs.original_playing = true;
        fs.original_scrubbing = true;
        assert_eq!(fs.resolve_audio_gains(), (0.0, 0.0));
        fs.original_scrubbing = false;
        assert_eq!(fs.resolve_audio_gains(), (1.0, 0.0));

        // Collapsing Original silences Original and lets 9:16 own audio when playing.
        fs.original_collapsed = true;
        fs.smart_crop_playing = true;
        assert_eq!(fs.resolve_audio_gains(), (0.0, 1.0));

        // 2. Real exported MP4 auto-play lifecycle (skip audio when hidden via `Back to home`,
        // start live video + `waveOut` audio engine immediately when Finish modal is open, and
        // tear down cleanly on `stop_all_playback()` / `cancel_and_close()`).
        if hidden_command("ffmpeg").arg("-version").output().is_err() {
            return;
        }
        let tmp_dir = std::env::temp_dir().join(format!(
            "alurstudio_finish_audio_{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&tmp_dir);
        let sample_mp4 = tmp_dir.join("finish_sample.mp4");
        let sample_gen = hidden_command("ffmpeg")
            .args([
                "-y",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=c=black:s=160x160:d=1.0:r=24",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=1.0",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-shortest",
            ])
            .arg(&sample_mp4)
            .output()
            .expect("generate finish sample mp4");
        assert!(sample_gen.status.success());

        let ctx = egui::Context::default();
        // Hidden modal (`Back to home` / `inHomePageWindow()`): must NOT start playback audio!
        let mut hidden_fs = ExportFinishShareState::default();
        hidden_fs.ensure_finish_media_initialized(
            &sample_mp4,
            (160, 160),
            24.0,
            9.0 / 16.0,
            1.0,
            false,
            ctx.clone(),
        );
        assert!(!hidden_fs.is_original_audio_engine_running());
        assert!(!hidden_fs.original_playback_started);

        // Visible Finish modal: immediately spawns real `VideoPlaybackEngine` (video + audio)!
        let mut dlg = ExportDialogState::default();
        dlg.open = true;
        dlg.settings.canvas_aspect_ratio = 9.0 / 16.0;
        dlg.finish_share.ensure_finish_media_initialized(
            &sample_mp4,
            (160, 160),
            24.0,
            9.0 / 16.0,
            1.0,
            true,
            ctx.clone(),
        );
        assert!(dlg.finish_share.original_playback_started);
        assert!(dlg.finish_share.original_playing);
        assert!(dlg.finish_share.is_original_audio_engine_running());
        assert!(!dlg.finish_share.is_smart_crop_audio_engine_running());

        // Pausing stops the engine immediately; closing modal also guarantees zero lingering engines.
        dlg.finish_share.stop_original_playback();
        assert!(!dlg.finish_share.original_playing);
        assert!(!dlg.finish_share.is_original_audio_engine_running());

        dlg.finish_share.start_original_playback(0.0, ctx);
        assert!(dlg.finish_share.is_original_audio_engine_running());
        dlg.cancel_and_close();
        assert!(!dlg.open);
        assert!(!dlg.finish_share.is_original_audio_engine_running());

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn capcut_10_all_four_bitrate_modes_custom_cbr_vbr_and_real_ffmpeg_e2e_match_rea() {
        // 1. Exact `VECreator.dll` `ExportUtils::maxBitRate(res, codec)` (`0x1846342f0..0x1846343b9`):
        //    `4K H.264` allows `240_000` Kbps while `4K HEVC/AV1/RLE` cap at `160_000` Kbps.
        assert_eq!(
            ExportResolution::K4.max_bitrate_kbps_for_codec(ExportVideoCodec::H264),
            240_000
        );
        assert_eq!(
            ExportResolution::K4.max_bitrate_kbps_for_codec(ExportVideoCodec::Hevc),
            160_000
        );
        assert_eq!(
            ExportResolution::K4.max_bitrate_kbps_for_codec(ExportVideoCodec::Av1),
            160_000
        );
        assert_eq!(
            ExportResolution::K8.max_bitrate_kbps_for_codec(ExportVideoCodec::Hevc),
            480_000
        );

        // 2. Exact `ExportVideoOptionsPanelModel::isVBR()` (`0x1846f7ad9`) & `customBitrate()` (`0x1846f59ca`):
        //    `Custom` defaults to `VBR (Variable Bit Rate)` and initializes Kbps from `Recommended`.
        let mut s = ExportSettings::default();
        assert!(s.custom_vbr);
        assert!(effective_is_vbr(&s));
        apply_on_bitrate_mode_selected(&mut s, ExportBitrateMode::Custom);
        assert_eq!(s.custom_bitrate_kbps, 12_000);
        assert_eq!(s.custom_bitrate_text, "12000");

        let mut s_8k = ExportSettings::default();
        s_8k.resolution = ExportResolution::K8;
        s_8k.codec = ExportVideoCodec::Hevc;
        s_8k.frame_rate = ExportFrameRate::Fps30;
        apply_on_bitrate_mode_selected(&mut s_8k, ExportBitrateMode::Custom);
        assert_eq!(s_8k.custom_bitrate_kbps, 82_000);
        assert_eq!(s_8k.custom_bitrate_text, "82000");

        // 3. Exact `ExportVideoOptionsPanel.qml:365-416` live typing + `len > 4` + blur clamping,
        //    plus `4K H.264 (200000)` -> `4K HEVC (160000)` auto-clamp on codec switch.
        let mut s_edit = ExportSettings::default();
        s_edit.resolution = ExportResolution::P1080;
        apply_on_bitrate_mode_selected(&mut s_edit, ExportBitrateMode::Custom);
        s_edit.custom_bitrate_text = "50a0".to_owned();
        apply_custom_bitrate_text_edit(&mut s_edit);
        assert_eq!(s_edit.custom_bitrate_text, "500"); // `len <= 4`: user can keep typing 4th digit
        assert_eq!(s_edit.custom_bitrate_kbps, 12_000); // `< 1000` ignored until cleanInput
        clean_custom_bitrate_input(&mut s_edit);
        assert_eq!(s_edit.custom_bitrate_kbps, 1_000);
        assert_eq!(s_edit.custom_bitrate_text, "1000");

        s_edit.custom_bitrate_text = "99999".to_owned();
        apply_custom_bitrate_text_edit(&mut s_edit);
        assert_eq!(s_edit.custom_bitrate_kbps, 50_000);
        assert_eq!(s_edit.custom_bitrate_text, "50000");

        s_edit.resolution = ExportResolution::K4;
        s_edit.codec = ExportVideoCodec::H264;
        s_edit.custom_bitrate_text = "200000".to_owned();
        apply_custom_bitrate_text_edit(&mut s_edit);
        assert_eq!(s_edit.custom_bitrate_kbps, 200_000);
        s_edit.codec = ExportVideoCodec::Hevc;
        apply_on_codec_selected(&mut s_edit);
        assert_eq!(s_edit.custom_bitrate_kbps, 160_000);
        assert_eq!(s_edit.custom_bitrate_text, "160000");

        // 4. Exact `VECreator.dll` `0x18463465d` `CBR` (`1.0x`) vs `VBR` (`codec_size_factor`) size estimate
        //    and `0x1846f4130` `Exporting` card `Bitrate:` formatting (`"12000Kbps"`, no space).
        let mut s_sz = ExportSettings::default();
        s_sz.resolution = ExportResolution::P1080;
        s_sz.codec = ExportVideoCodec::H264;
        s_sz.frame_rate = ExportFrameRate::Fps30;
        apply_on_bitrate_mode_selected(&mut s_sz, ExportBitrateMode::Custom);
        assert!(s_sz.custom_vbr);
        assert_eq!(format_file_size(estimate_export_size_bytes(&s_sz, 53.6)), "53 MB");
        assert_eq!(format_capcut_compiling_bitrate(&s_sz), "12000Kbps");
        let rows_custom = build_compiling_summary_rows(&s_sz, 53.6);
        assert_eq!(rows_custom[4], ("Bitrate:".to_owned(), "12000Kbps".to_owned()));

        s_sz.custom_vbr = false;
        assert!(!effective_is_vbr(&s_sz));
        assert_eq!(format_file_size(estimate_export_size_bytes(&s_sz, 53.6)), "82 MB");

        // 5. Real FFmpeg E2E across `Lower`, `Recommended`, `Higher`, `Custom VBR`, `Custom CBR`
        //    verifying `H.264` (`nal-hrd=cbr`), `HEVC` (`strict-cbr=1`), and `AV1` succeed cleanly
        //    and CBR genuinely enforces constant bitrate fill vs VBR on static frames.
        if hidden_command("ffmpeg").arg("-version").output().is_err() {
            return;
        }
        let tmp_dir = std::env::temp_dir().join(format!(
            "alurstudio_bitrate_modes_e2e_{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&tmp_dir);
        let src_jpg = tmp_dir.join("solid.jpg");
        let gen_img = hidden_command("ffmpeg")
            .args([
                "-y",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=c=blue:s=320x180:d=1",
                "-frames:v",
                "1",
            ])
            .arg(&src_jpg)
            .output()
            .expect("generate solid test jpg");
        assert!(gen_img.status.success());

        let snap = ExportTimelineSnapshot {
            clips: vec![ExportClipItem {
                path: src_jpg,
                kind: MediaAssetKind::Photo,
                track_index: 0,
                start_secs: 0.0,
                trim_in_secs: 0.0,
                duration_secs: 1.0,
                volume_linear: 1.0,
                include_video: true,
                include_audio: false,
                transform: VideoTransform::default(),
                mirror_h: false,
                source_w: 320,
                source_h: 180,
            }],
            total_duration_secs: 1.0,
            clip_basic_fx: Vec::new(),
            canvas_aspect_ratio: 16.0 / 9.0,
        };

        let run_mode = |codec: ExportVideoCodec, mode: ExportBitrateMode, vbr: bool, name: &str| -> u64 {
            let mut cs = ExportSettings::default();
            cs.resolution = ExportResolution::P480;
            cs.frame_rate = ExportFrameRate::Fps24;
            cs.codec = codec;
            cs.bitrate_mode = mode;
            cs.custom_bitrate_kbps = 3_000;
            cs.custom_bitrate_text = "3000".to_owned();
            cs.custom_vbr = vbr;
            apply_on_codec_selected(&mut cs);
            let out = tmp_dir.join(format!("{name}.mp4"));
            let args = build_ffmpeg_video_args(&snap, &cs, &[false], &out);
            let res = hidden_command("ffmpeg")
                .args(&args)
                .output()
                .expect("run bitrate mode ffmpeg");
            assert!(
                res.status.success(),
                "{name} failed: {}",
                String::from_utf8_lossy(&res.stderr)
            );
            std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0)
        };

        for mode in [
            ExportBitrateMode::Lower,
            ExportBitrateMode::Recommended,
            ExportBitrateMode::Higher,
        ] {
            let sz = run_mode(ExportVideoCodec::H264, mode, true, &format!("h264_{mode:?}"));
            assert!(sz > 1_000, "{mode:?} output empty");
        }
        let h264_vbr = run_mode(ExportVideoCodec::H264, ExportBitrateMode::Custom, true, "h264_vbr");
        let h264_cbr = run_mode(ExportVideoCodec::H264, ExportBitrateMode::Custom, false, "h264_cbr");
        assert!(
            h264_cbr > h264_vbr * 4,
            "H.264 CBR ({h264_cbr}B) should fill constant bitrate vs VBR ({h264_vbr}B)"
        );

        let hevc_vbr = run_mode(ExportVideoCodec::Hevc, ExportBitrateMode::Custom, true, "hevc_vbr");
        let hevc_cbr = run_mode(ExportVideoCodec::Hevc, ExportBitrateMode::Custom, false, "hevc_cbr");
        assert!(
            hevc_cbr > hevc_vbr * 4,
            "HEVC strict-cbr ({hevc_cbr}B) should fill constant bitrate vs VBR ({hevc_vbr}B)"
        );

        let av1_vbr = run_mode(ExportVideoCodec::Av1, ExportBitrateMode::Custom, true, "av1_vbr");
        let av1_cbr = run_mode(ExportVideoCodec::Av1, ExportBitrateMode::Custom, false, "av1_cbr");
        assert!(av1_vbr > 1_000 && av1_cbr > 1_000);

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn capcut_10_format_mov_and_mp4_dedup_multi_output_dir_color_and_real_ffmpeg_e2e_match_rea() {
        // 1. Exact `Format` catalog order (`["mov", "mp4"]`), default (`mp4`), and muxer names.
        assert_eq!(ExportVideoFormat::ALL, [ExportVideoFormat::Mov, ExportVideoFormat::Mp4]);
        assert_eq!(ExportVideoFormat::Mov.ffmpeg_muxer(), "mov");
        assert_eq!(ExportVideoFormat::Mp4.ffmpeg_muxer(), "mp4");
        assert_eq!(ExportSettings::default().format, ExportVideoFormat::Mp4);

        // 2. Live deduplication on `Format` (`mp4` <-> `mov`) switch, `Codec` switch (`RLE -> mov`),
        //    multi-output folder (`exportWithDir`), and user-edited `Name` preservation.
        let tmp_dir = std::env::temp_dir().join(format!(
            "alurstudio_format_mov_mp4_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).expect("create temp format dir");
        let dir_str = tmp_dir.to_string_lossy().replace('\\', "/");

        std::fs::write(tmp_dir.join("1215.mp4"), b"existing mp4").expect("seed 1215.mp4");
        let ws = EditorWorkspaceState::new_project("1215", "C:/Projects");
        let mut dlg = ExportDialogState::default();
        dlg.settings.export_dir = dir_str.clone();
        dlg.open_for_project(&ws);
        assert_eq!(dlg.settings.title, "1215(1)");
        assert_eq!(dlg.settings.display_export_path(), format!("{dir_str}/1215(1).mp4"));

        // Switching `Format` -> `mov` where `1215.mov` does not exist yet cleanly uses `1215.mov`.
        dlg.settings.format = ExportVideoFormat::Mov;
        dlg.refresh_auto_title_dedup();
        assert_eq!(dlg.settings.title, "1215");
        assert_eq!(dlg.settings.display_export_path(), format!("{dir_str}/1215.mov"));

        // If `1215.mov` DOES exist on disk, switching `mp4 -> mov` auto-dedups to `1215(1).mov`.
        std::fs::write(tmp_dir.join("1215.mov"), b"existing mov").expect("seed 1215.mov");
        dlg.refresh_auto_title_dedup();
        assert_eq!(dlg.settings.title, "1215(1)");
        assert_eq!(dlg.settings.display_export_path(), format!("{dir_str}/1215(1).mov"));

        // Multi-output (`Video + Audio`) sets `export_with_dir() == true` (`ExportFileSelectorPanel.qml:15`):
        // `Export to` omits `.mov`/`.mp4` and deduplicates against folder `<dir>/<title>`.
        dlg.settings.audio_enabled = true;
        assert!(dlg.settings.export_with_dir());
        dlg.refresh_auto_title_dedup();
        assert_eq!(dlg.settings.title, "1215");
        assert_eq!(dlg.settings.display_export_path(), format!("{dir_str}/1215"));
        std::fs::create_dir_all(tmp_dir.join("1215")).expect("seed folder 1215");
        dlg.refresh_auto_title_dedup();
        assert_eq!(dlg.settings.title, "1215(1)");
        assert_eq!(dlg.settings.display_export_path(), format!("{dir_str}/1215(1)"));

        // User manually editing `Name` preserves custom title across `mov` <-> `mp4` switches.
        dlg.settings.audio_enabled = false;
        dlg.settings.title = "CustomClip".to_owned();
        dlg.title_user_modified = true;
        dlg.settings.format = ExportVideoFormat::Mp4;
        dlg.refresh_auto_title_dedup();
        assert_eq!(dlg.settings.title, "CustomClip");
        assert_eq!(dlg.settings.display_export_path(), format!("{dir_str}/CustomClip.mp4"));
        dlg.settings.format = ExportVideoFormat::Mov;
        dlg.refresh_auto_title_dedup();
        assert_eq!(dlg.settings.display_export_path(), format!("{dir_str}/CustomClip.mov"));

        // 3. Real FFmpeg + `ffprobe` E2E across ALL 6 valid CapCut 10.0 `(codec, format)` pairs
        //    proving exact `major_brand` (`isom` vs `qt`), `codec_tag_string` (`avc1`/`hvc1`/`av01`/`rle `),
        //    and Rec.709 limited-range `yuv420p` (`color_range=tv`, `bt709`) from a real JPEG source!
        if hidden_command("ffmpeg").arg("-version").output().is_err()
            || hidden_command("ffprobe").arg("-version").output().is_err()
        {
            let _ = std::fs::remove_dir_all(&tmp_dir);
            return;
        }
        let src_jpg = tmp_dir.join("photo.jpg");
        let gen_img = hidden_command("ffmpeg")
            .args([
                "-y",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=480x480:d=1",
                "-frames:v",
                "1",
            ])
            .arg(&src_jpg)
            .output()
            .expect("generate jpg");
        assert!(gen_img.status.success());

        let snap = ExportTimelineSnapshot {
            clips: vec![ExportClipItem {
                path: src_jpg,
                kind: MediaAssetKind::Photo,
                track_index: 0,
                start_secs: 0.0,
                trim_in_secs: 0.0,
                duration_secs: 0.5,
                volume_linear: 1.0,
                include_video: true,
                include_audio: false,
                transform: VideoTransform::default(),
                mirror_h: false,
                source_w: 480,
                source_h: 480,
            }],
            total_duration_secs: 0.5,
            clip_basic_fx: Vec::new(),
            canvas_aspect_ratio: 1.0,
        };

        let pairs: &[(ExportVideoCodec, ExportVideoFormat, &str, &str, &str)] = &[
            (ExportVideoCodec::H264, ExportVideoFormat::Mp4, "isom", "avc1", "yuv420p"),
            (ExportVideoCodec::H264, ExportVideoFormat::Mov, "qt", "avc1", "yuv420p"),
            (ExportVideoCodec::Hevc, ExportVideoFormat::Mp4, "isom", "hvc1", "yuv420p"),
            (ExportVideoCodec::Hevc, ExportVideoFormat::Mov, "qt", "hvc1", "yuv420p"),
            (ExportVideoCodec::Av1, ExportVideoFormat::Mp4, "isom", "av01", "yuv420p"),
            (ExportVideoCodec::Rle, ExportVideoFormat::Mov, "qt", "rle", "argb"),
        ];
        for &(codec, fmt, expect_brand, expect_tag, expect_pix) in pairs {
            let mut cs = ExportSettings::default();
            cs.resolution = ExportResolution::P480;
            cs.frame_rate = ExportFrameRate::Fps24;
            cs.codec = codec;
            cs.format = fmt;
            apply_on_codec_selected(&mut cs);
            let out = tmp_dir.join(format!("e2e_{codec:?}_{fmt:?}.{}", fmt.extension()));
            let args = build_ffmpeg_video_args(&snap, &cs, &[false], &out);
            let joined = args.join(" ");
            assert!(joined.contains(&format!("-f {}", fmt.ffmpeg_muxer())));
            if fmt == ExportVideoFormat::Mov && codec != ExportVideoCodec::Rle {
                assert!(joined.contains("-movflags +faststart+write_colr"));
            } else {
                assert!(joined.contains("-movflags +faststart"));
            }

            let enc = hidden_command("ffmpeg")
                .args(&args)
                .output()
                .expect("run mov/mp4 encode");
            assert!(
                enc.status.success(),
                "{codec:?} {fmt:?} failed: {}",
                String::from_utf8_lossy(&enc.stderr)
            );

            let probe = hidden_command("ffprobe")
                .args([
                    "-v",
                    "error",
                    "-show_entries",
                    "format_tags=major_brand:stream=codec_type,codec_tag_string,pix_fmt,color_range,color_space,color_primaries,color_transfer",
                    "-of",
                    "compact=p=0",
                ])
                .arg(&out)
                .output()
                .expect("ffprobe exported file");
            assert!(probe.status.success());
            let pout = String::from_utf8_lossy(&probe.stdout);
            assert!(
                pout.contains(&format!("tag:major_brand={expect_brand}")),
                "{codec:?} {fmt:?} expected brand `{expect_brand}`, got: {pout}"
            );
            assert!(
                pout.contains(&format!("codec_tag_string={expect_tag}")),
                "{codec:?} {fmt:?} expected tag `{expect_tag}`, got: {pout}"
            );
            assert!(
                pout.contains(&format!("pix_fmt={expect_pix}")),
                "{codec:?} {fmt:?} expected pix_fmt `{expect_pix}`, got: {pout}"
            );
            if codec != ExportVideoCodec::Rle {
                assert!(
                    pout.contains("color_range=tv")
                        && pout.contains("color_space=bt709")
                        && pout.contains("color_primaries=bt709")
                        && pout.contains("color_transfer=bt709"),
                    "{codec:?} {fmt:?} missing Rec.709 tv color metadata: {pout}"
                );
            }
        }

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn capcut_10_all_seven_frame_rates_bitrate_gop_custom_sync_and_real_ffmpeg_cfr_e2e_match_rea() {
        // 1. Exact CapCut 10.0 7-item `Frame rate` list (`ExportVideoOptionsPanel.qml:552-578`),
        //    exact rational FFmpeg expressions, proportional 5-second HEVC GOP (`hevc_gop_keyint`),
        //    and `from_project_label` round-trip.
        let expected: &[(ExportFrameRate, &str, &str, &str, u32, &str)] = &[
            (ExportFrameRate::Fps24, "24fps", "24", "24/1", 120, "24.00fps"),
            (ExportFrameRate::Fps25, "25fps", "25", "25/1", 125, "25.00fps"),
            (ExportFrameRate::Fps2997, "29.97fps", "30000/1001", "30000/1001", 150, "29.97 fps"),
            (ExportFrameRate::Fps30, "30fps", "30", "30/1", 150, "30.00fps"),
            (ExportFrameRate::Fps50, "50fps", "50", "50/1", 250, "50fps"),
            (ExportFrameRate::Fps5994, "59.94fps", "60000/1001", "60000/1001", 300, "59.94 fps"),
            (ExportFrameRate::Fps60, "60fps", "60", "60/1", 300, "60.00fps"),
        ];
        assert_eq!(ExportFrameRate::ALL.len(), expected.len());
        for (idx, &(fps, label, rate_expr, _probe_rate, keyint, proj_label)) in
            expected.iter().enumerate()
        {
            assert_eq!(ExportFrameRate::ALL[idx], fps);
            assert_eq!(fps.label(), label);
            assert_eq!(fps.ffmpeg_rate_expr(), rate_expr);
            assert_eq!(fps.hevc_gop_keyint(), keyint);
            assert_eq!(ExportFrameRate::from_project_label(proj_label), fps);
            assert_eq!(ExportFrameRate::from_project_label(label), fps);
        }

        // 2. Exact 4-bucket bitrate parity (`MMKV/settings_json` `export_bit_rate` 70 entries):
        //    `24 == 25 < 29.97 == 30 < 50 < 59.94 == 60`, plus untouched Custom Kbps sync
        //    (`VECreator.dll` `0x1846f59ca`) and user-modified Custom Kbps preservation.
        let mut s = ExportSettings::default();
        s.resolution = ExportResolution::P1080;
        s.codec = ExportVideoCodec::H264;
        apply_on_bitrate_mode_selected(&mut s, ExportBitrateMode::Custom);
        assert_eq!(s.custom_bitrate_kbps, 12_000);
        assert!(!s.custom_bitrate_user_modified);

        let expected_1080_h264: &[(ExportFrameRate, u32)] = &[
            (ExportFrameRate::Fps24, 11_000),
            (ExportFrameRate::Fps25, 11_000),
            (ExportFrameRate::Fps2997, 12_000),
            (ExportFrameRate::Fps30, 12_000),
            (ExportFrameRate::Fps50, 16_000),
            (ExportFrameRate::Fps5994, 18_000),
            (ExportFrameRate::Fps60, 18_000),
        ];
        for &(fps, expected_kbps) in expected_1080_h264 {
            apply_on_frame_rate_selected(&mut s, fps);
            assert_eq!(recommended_video_bitrate_kbps(&s), expected_kbps);
            assert_eq!(s.custom_bitrate_kbps, expected_kbps);
            assert_eq!(s.custom_bitrate_text, expected_kbps.to_string());
            let rows = build_compiling_summary_rows(&s, 10.0);
            assert_eq!(rows[8], ("Frame rate:".to_owned(), fps.label().to_owned()));
        }

        // Once the user edits Custom Kbps manually, switching FPS preserves their typed value.
        s.custom_bitrate_text = "15500".to_owned();
        apply_custom_bitrate_text_edit(&mut s);
        assert!(s.custom_bitrate_user_modified);
        assert_eq!(s.custom_bitrate_kbps, 15_500);
        apply_on_frame_rate_selected(&mut s, ExportFrameRate::Fps24);
        assert_eq!(s.frame_rate, ExportFrameRate::Fps24);
        assert_eq!(s.custom_bitrate_kbps, 15_500);
        assert_eq!(s.custom_bitrate_text, "15500");

        // 3. `build_ffmpeg_video_args` emits explicit `-r {fps_expr} -fps_mode cfr` and scaled 5s
        //    HEVC `keyint` across all 7 FPS values.
        let dummy_snap = ExportTimelineSnapshot {
            clips: vec![ExportClipItem {
                path: PathBuf::from("C:/tmp/src.mp4"),
                kind: MediaAssetKind::Video,
                track_index: 0,
                start_secs: 0.0,
                trim_in_secs: 0.0,
                duration_secs: 1.0,
                volume_linear: 1.0,
                include_video: true,
                include_audio: false,
                transform: VideoTransform::default(),
                mirror_h: false,
                source_w: 1920,
                source_h: 1080,
            }],
            total_duration_secs: 1.0,
            clip_basic_fx: Vec::new(),
            canvas_aspect_ratio: 16.0 / 9.0,
        };
        for &(fps, _label, rate_expr, _probe_rate, keyint, _proj_label) in expected {
            let mut hs = ExportSettings::default();
            hs.resolution = ExportResolution::K4;
            hs.codec = ExportVideoCodec::Hevc;
            hs.frame_rate = fps;
            let joined = build_ffmpeg_video_args(
                &dummy_snap,
                &hs,
                &[false],
                Path::new("C:/tmp/fps_4k_hevc.mp4"),
            )
            .join(" ");
            assert!(
                joined.contains(&format!("-r {rate_expr} -fps_mode cfr")),
                "{fps:?} missing explicit CFR args: {joined}"
            );
            assert!(
                joined.contains(&format!("log-level=error:bframes=0:keyint={keyint}")),
                "{fps:?} expected HEVC keyint={keyint}: {joined}"
            );
        }

        // 4. Real FFmpeg + `ffprobe` E2E verifying exact CFR (`r_frame_rate == avg_frame_rate`)
        //    for ALL 7 FPS values (`24`, `25`, `29.97`, `30`, `50`, `59.94`, `60`) on a real moving
        //    24fps video clip, plus fractional NTSC (`29.97` / `59.94`) across `.mov` (`HEVC`/`RLE`)
        //    and `.mp4` (`AV1`).
        if hidden_command("ffmpeg").arg("-version").output().is_err()
            || hidden_command("ffprobe").arg("-version").output().is_err()
        {
            return;
        }
        let tmp_dir = std::env::temp_dir().join(format!(
            "alurstudio_7fps_cfr_e2e_{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&tmp_dir);
        let src_vid = tmp_dir.join("src24.mp4");
        let gen_vid = hidden_command("ffmpeg")
            .args([
                "-y",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=320x180:r=24:d=0.6",
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
            ])
            .arg(&src_vid)
            .output()
            .expect("generate 24fps test video");
        assert!(gen_vid.status.success());

        let vid_snap = ExportTimelineSnapshot {
            clips: vec![ExportClipItem {
                path: src_vid,
                kind: MediaAssetKind::Video,
                track_index: 0,
                start_secs: 0.0,
                trim_in_secs: 0.0,
                duration_secs: 0.5,
                volume_linear: 1.0,
                include_video: true,
                include_audio: false,
                transform: VideoTransform::default(),
                mirror_h: false,
                source_w: 320,
                source_h: 180,
            }],
            total_duration_secs: 0.5,
            clip_basic_fx: Vec::new(),
            canvas_aspect_ratio: 16.0 / 9.0,
        };

        let probe_rates = |path: &Path| -> (String, String) {
            let probe = hidden_command("ffprobe")
                .args([
                    "-v",
                    "error",
                    "-select_streams",
                    "v:0",
                    "-show_entries",
                    "stream=r_frame_rate,avg_frame_rate",
                    "-of",
                    "default=noprint_wrappers=1:nokey=1",
                ])
                .arg(path)
                .output()
                .expect("ffprobe fps");
            assert!(probe.status.success());
            let lines: Vec<String> = String::from_utf8_lossy(&probe.stdout)
                .lines()
                .map(|l| l.trim().to_owned())
                .filter(|l| !l.is_empty())
                .collect();
            assert_eq!(lines.len(), 2, "unexpected ffprobe lines: {lines:?}");
            (lines[0].clone(), lines[1].clone())
        };

        for &(fps, _label, _rate_expr, expect_probe, _keyint, _proj_label) in expected {
            let mut cs = ExportSettings::default();
            cs.resolution = ExportResolution::P480;
            cs.codec = ExportVideoCodec::H264;
            cs.format = ExportVideoFormat::Mp4;
            apply_on_frame_rate_selected(&mut cs, fps);
            let out = tmp_dir.join(format!("e2e_{fps:?}.mp4"));
            let args = build_ffmpeg_video_args(&vid_snap, &cs, &[false], &out);
            let enc = hidden_command("ffmpeg")
                .args(&args)
                .output()
                .expect("encode cfr fps");
            assert!(
                enc.status.success(),
                "{fps:?} H.264 mp4 failed: {}",
                String::from_utf8_lossy(&enc.stderr)
            );
            let (r_rate, avg_rate) = probe_rates(&out);
            assert_eq!(r_rate, expect_probe, "{fps:?} r_frame_rate mismatch");
            assert_eq!(avg_rate, expect_probe, "{fps:?} avg_frame_rate mismatch");
        }

        // Spot-check fractional NTSC rates across `.mov` (`HEVC`, `RLE`) and `.mp4` (`AV1`).
        let extra_cases: &[(ExportFrameRate, ExportVideoCodec, ExportVideoFormat, &str)] = &[
            (ExportFrameRate::Fps2997, ExportVideoCodec::Hevc, ExportVideoFormat::Mov, "30000/1001"),
            (ExportFrameRate::Fps5994, ExportVideoCodec::Av1, ExportVideoFormat::Mp4, "60000/1001"),
            (ExportFrameRate::Fps2997, ExportVideoCodec::Rle, ExportVideoFormat::Mov, "30000/1001"),
        ];
        for &(fps, codec, fmt, expect_probe) in extra_cases {
            let mut cs = ExportSettings::default();
            cs.resolution = ExportResolution::P480;
            cs.codec = codec;
            cs.format = fmt;
            apply_on_codec_selected(&mut cs);
            apply_on_frame_rate_selected(&mut cs, fps);
            let out = tmp_dir.join(format!("extra_{fps:?}_{codec:?}.{}", fmt.extension()));
            let args = build_ffmpeg_video_args(&vid_snap, &cs, &[false], &out);
            let enc = hidden_command("ffmpeg")
                .args(&args)
                .output()
                .expect("encode extra cfr case");
            assert!(
                enc.status.success(),
                "{fps:?} {codec:?} {fmt:?} failed: {}",
                String::from_utf8_lossy(&enc.stderr)
            );
            let (r_rate, avg_rate) = probe_rates(&out);
            assert_eq!(r_rate, expect_probe, "{fps:?} {codec:?} r_frame_rate mismatch");
            assert_eq!(avg_rate, expect_probe, "{fps:?} {codec:?} avg_frame_rate mismatch");
        }

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn capcut_10_export_audio_all_4_formats_parity_and_e2e_match_rea() {
        // 1. Exact CapCut 10.0 Audio format list, order, labels, extensions, sample rate, channels,
        // bit depth, target bitrates, and `ExportUtils::calcFileSize` bps (`VECreator.dll`
        // `0x184c4cbc0`, `0x180cb9630`, `0x184634d97..0x184634df1`; `cccreator.dll` `0x18102f84a`,
        // `0x18409e48b`).
        let expected_formats: &[(
            ExportAudioFormat,
            &str,
            &str,
            Option<u32>,
            f64,
        )] = &[
            (ExportAudioFormat::Mp3, "MP3", "mp3", Some(192), 131_072.0),
            (
                ExportAudioFormat::Wav,
                "WAV",
                "wav",
                None,
                44_100.0 * 16.0 * 2.0,
            ),
            (ExportAudioFormat::Aac, "AAC", "aac", Some(192), 131_072.0),
            (ExportAudioFormat::Flac, "FLAC", "flac", None, 131_072.0),
        ];
        assert_eq!(ExportAudioFormat::ALL.len(), 4);
        for (idx, &(fmt, lbl, ext, target_kbps, calc_bps)) in expected_formats.iter().enumerate() {
            assert_eq!(ExportAudioFormat::ALL[idx], fmt);
            assert_eq!(fmt.label(), lbl);
            assert_eq!(fmt.extension(), ext);
            assert_eq!(fmt.sample_rate_hz(), 44_100);
            assert_eq!(fmt.channels(), 2);
            assert_eq!(fmt.bit_depth(), 16);
            assert_eq!(fmt.target_bitrate_kbps(), target_kbps);
            assert!((fmt.estimated_bits_per_sec() - calc_bps).abs() < 1e-6);
        }

        // Default settings: `Audio` unchecked, default format `MP3` (`ExportAudioOptionsPanelModel`).
        let def = ExportSettings::default();
        assert!(!def.audio_enabled);
        assert_eq!(def.audio_format, ExportAudioFormat::Mp3);

        // 2. Exact `ExportUtils::calcFileSize` byte estimation & 4-row Audio-only `Exporting` summary
        // (`VECreator.dll` `0x1847def91..0x1847dfac1`).
        for &(fmt, lbl, ext, _, calc_bps) in expected_formats {
            let mut s = ExportSettings::default();
            s.title = "1215".to_owned();
            s.export_dir = "C:/Users/agung/Downloads".to_owned();
            s.video_enabled = false;
            s.audio_enabled = true;
            s.audio_format = fmt;
            assert!(!s.export_with_dir());
            assert_eq!(s.primary_extension(), ext);
            assert_eq!(
                s.display_export_path(),
                format!("C:/Users/agung/Downloads/1215.{ext}")
            );

            let est_53_6 = estimate_export_size_bytes(&s, 53.6);
            let expected_bytes = (calc_bps / 8.0 * 53.6).round() as u64;
            assert_eq!(est_53_6, expected_bytes, "{fmt:?} calcFileSize mismatch");

            let rows = build_compiling_summary_rows(&s, 53.6);
            let keys: Vec<&str> = rows.iter().map(|(k, _)| k.as_str()).collect();
            assert_eq!(
                keys,
                vec!["Name:", "Duration:", "Size:", "Format:"],
                "{fmt:?} Audio-only Compiling card must have exact 4 rows"
            );
            assert_eq!(rows[0].1, "1215");
            assert_eq!(rows[1].1, "54s");
            assert_eq!(rows[2].1, format!("{}(Estimated)", format_file_size(est_53_6)));
            assert_eq!(rows[3].1, lbl);

            // Audio-only Finish card summary uses `"Name:"` & `"Format:"` (not `"Video Name:"`).
            let fin_rows = build_export_summary_rows(&s, 53.6, Some((est_53_6, 1.2, &[])));
            assert_eq!(fin_rows[0].0, "Name:");
            assert!(
                fin_rows.iter().any(|(k, v)| k == "Format:" && v == lbl),
                "{fmt:?} Finish summary missing Format row: {fin_rows:?}"
            );
        }

        // Exact formatted sizes at 53.6s (`858 KB` for MP3/AAC/FLAC vs `9.0 MB` for WAV).
        let mut s_size = ExportSettings::default();
        s_size.video_enabled = false;
        s_size.audio_enabled = true;
        s_size.audio_format = ExportAudioFormat::Mp3;
        assert_eq!(format_file_size(estimate_export_size_bytes(&s_size, 53.6)), "858 KB");
        s_size.audio_format = ExportAudioFormat::Aac;
        assert_eq!(format_file_size(estimate_export_size_bytes(&s_size, 53.6)), "858 KB");
        s_size.audio_format = ExportAudioFormat::Flac;
        assert_eq!(format_file_size(estimate_export_size_bytes(&s_size, 53.6)), "858 KB");
        s_size.audio_format = ExportAudioFormat::Wav;
        assert_eq!(format_file_size(estimate_export_size_bytes(&s_size, 53.6)), "9.0 MB");

        // 3. Real temp workspace + FFmpeg media for `timeline_has_audible_audio` (`enableAudioExport`)
        //    and real FFmpeg/`ffprobe` E2E encoding across ALL 4 formats (`MP3`, `WAV`, `AAC`, `FLAC`).
        let tmp_dir = std::env::temp_dir().join(format!(
            "alurstudio_export_audio_all4_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).expect("create temp audio export dir");

        // Synthesize a 2s 48kHz stereo sine WAV source AND a 1s silent video-only MP4.
        let src_wav = tmp_dir.join("src_tone_48k.wav");
        let st_wav = hidden_command("ffmpeg")
            .args([
                "-y",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-t",
                "2",
                "-i",
                "sine=frequency=440:sample_rate=48000",
                "-ac",
                "2",
                "-c:a",
                "pcm_s16le",
            ])
            .arg(&src_wav)
            .status()
            .expect("generate src wav");
        assert!(st_wav.success());

        let silent_mp4 = tmp_dir.join("silent_video.mp4");
        let st_vid = hidden_command("ffmpeg")
            .args([
                "-y",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-t",
                "1",
                "-i",
                "color=c=black:s=320x180:r=30",
                "-an",
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
            ])
            .arg(&silent_mp4)
            .status()
            .expect("generate silent mp4");
        assert!(st_vid.success());

        let av_mp4 = tmp_dir.join("av_video.mp4");
        let st_av = hidden_command("ffmpeg")
            .args([
                "-y",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-t",
                "1",
                "-i",
                "color=c=blue:s=320x180:r=30",
                "-f",
                "lavfi",
                "-t",
                "1",
                "-i",
                "sine=frequency=660:sample_rate=48000",
                "-ac",
                "2",
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-shortest",
            ])
            .arg(&av_mp4)
            .status()
            .expect("generate av mp4");
        assert!(st_av.success());

        // 3a. Verify `enableAudioExport` (`timeline_has_audible_audio`) gating:
        // Empty timeline -> false, `open_for_project` forces `audio_enabled = false`.
        let mut ws = EditorWorkspaceState::new_project("AudioTest", "C:/Projects");
        assert!(!timeline_has_audible_audio(&ws));
        let mut dlg = ExportDialogState::default();
        dlg.settings.audio_enabled = true;
        dlg.open_for_project(&ws);
        assert!(!dlg.audio_export_available);
        assert!(!dlg.settings.audio_enabled);

        // Photo-only timeline -> false.
        let photo_id = ws.add_imported_media(
            "C:/tmp/photo.png".to_owned(),
            "photo.png".to_owned(),
            MediaAssetKind::Photo,
            5.0,
            1920,
            1080,
            30.0,
            "12:00:00".to_owned(),
        );
        ws.add_media_to_timeline(photo_id, 0.0, 1.0, "12:00:00".to_owned());
        assert!(!timeline_has_audible_audio(&ws));

        // Silent video-only `.mp4` on disk -> false (`probe_has_audio_stream` detects no audio).
        let silent_id = ws.add_imported_media(
            silent_mp4.to_string_lossy().into_owned(),
            "silent_video.mp4".to_owned(),
            MediaAssetKind::Video,
            1.0,
            320,
            180,
            30.0,
            "12:00:01".to_owned(),
        );
        ws.add_media_to_timeline(silent_id, 0.0, 1.0, "12:00:01".to_owned());
        assert!(!timeline_has_audible_audio(&ws));

        // Video with real audio stream -> true!
        let av_id = ws.add_imported_media(
            av_mp4.to_string_lossy().into_owned(),
            "av_video.mp4".to_owned(),
            MediaAssetKind::Video,
            1.0,
            320,
            180,
            30.0,
            "12:00:02".to_owned(),
        );
        let av_clip_id = ws
            .add_media_to_timeline(av_id, 0.0, 1.0, "12:00:02".to_owned())
            .expect("add av clip");
        assert!(timeline_has_audible_audio(&ws));
        dlg.open_for_project(&ws);
        assert!(dlg.audio_export_available);

        // Muting the track silences it -> `enableAudioExport` becomes false!
        let av_track = ws
            .timeline_clips
            .iter()
            .find(|c| c.id == av_clip_id)
            .expect("find av clip")
            .track_index;
        ws.toggle_track_muted(av_track);
        assert!(!timeline_has_audible_audio(&ws));
        ws.toggle_track_muted(av_track);
        assert!(timeline_has_audible_audio(&ws));

        // Extracting audio away on the video clip without leaving an audio clip -> false!
        ws.timeline_clips
            .iter_mut()
            .find(|c| c.id == av_clip_id)
            .unwrap()
            .quick_tools
            .audio_extracted = true;
        assert!(!timeline_has_audible_audio(&ws));

        // Adding a pure Audio clip -> true!
        let aud_id = ws.add_imported_media(
            src_wav.to_string_lossy().into_owned(),
            "src_tone_48k.wav".to_owned(),
            MediaAssetKind::Audio,
            2.0,
            0,
            0,
            0.0,
            "12:00:03".to_owned(),
        );
        ws.add_media_to_timeline(aud_id, 0.0, 1.0, "12:00:03".to_owned());
        assert!(timeline_has_audible_audio(&ws));

        // 3b. Auto-dedup for Audio-only extensions (`.mp3`, `.wav`, `.aac`, `.flac`).
        let dir_str = tmp_dir.to_string_lossy().replace('\\', "/");
        for &(fmt, _, ext, _, _) in expected_formats {
            let mut d = ExportDialogState::default();
            d.project_title = "Mix".to_owned();
            d.settings.export_dir = dir_str.clone();
            d.settings.video_enabled = false;
            d.settings.audio_enabled = true;
            d.settings.audio_format = fmt;
            std::fs::write(tmp_dir.join(format!("Mix.{ext}")), b"seed").expect("seed audio");
            d.refresh_auto_title_dedup();
            assert_eq!(d.settings.title, "Mix(1)", "{fmt:?} dedup mismatch");
            assert_eq!(
                d.settings.display_export_path(),
                format!("{dir_str}/Mix(1).{ext}")
            );
        }

        // 4. Real FFmpeg + `ffprobe` E2E test for ALL 4 formats (`MP3`, `WAV`, `AAC`, `FLAC`)!
        let snap = ExportTimelineSnapshot {
            clips: vec![ExportClipItem {
                path: src_wav.clone(),
                kind: MediaAssetKind::Audio,
                track_index: 0,
                start_secs: 0.0,
                trim_in_secs: 0.0,
                duration_secs: 2.0,
                volume_linear: 1.0,
                include_video: false,
                include_audio: true,
                transform: VideoTransform::default(),
                mirror_h: false,
                source_w: 2,
                source_h: 2,
            }],
            total_duration_secs: 2.0,
            clip_basic_fx: Vec::new(),
            canvas_aspect_ratio: 16.0 / 9.0,
        };

        for &(fmt, _lbl, ext, _kbps, _) in expected_formats {
            let out_path = tmp_dir.join(format!("e2e_audio.{ext}"));
            let args = build_ffmpeg_audio_args(&snap, fmt, &[true], &out_path);
            let joined = args.join(" ");
            assert!(joined.contains("-ar 44100"), "{fmt:?} must resample to 44100 Hz: {joined}");
            assert!(joined.contains("-ac 2"), "{fmt:?} must output stereo: {joined}");
            match fmt {
                ExportAudioFormat::Mp3 => {
                    assert!(joined.contains("-c:a libmp3lame -b:a 192k -cutoff 21000 -f mp3"));
                }
                ExportAudioFormat::Wav => {
                    assert!(joined.contains("-c:a pcm_s16le -sample_fmt s16 -f wav"));
                }
                ExportAudioFormat::Aac => {
                    assert!(joined.contains(
                        "-c:a aac -b:a 192k -cutoff 21000 -aac_coder twoloop -f adts"
                    ));
                }
                ExportAudioFormat::Flac => {
                    assert!(joined.contains("-c:a flac -sample_fmt s16 -f flac"));
                }
            }

            let enc = hidden_command("ffmpeg")
                .args(&args)
                .output()
                .expect("run ffmpeg audio e2e");
            assert!(
                enc.status.success(),
                "{fmt:?} ffmpeg export failed: {}",
                String::from_utf8_lossy(&enc.stderr)
            );
            let file_size = std::fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
            assert!(file_size > 4_000, "{fmt:?} output unexpectedly small ({file_size} bytes)");

            let probe = hidden_command("ffprobe")
                .args([
                    "-v",
                    "error",
                    "-show_entries",
                    "format=format_name,duration:stream=codec_name,sample_rate,channels,sample_fmt,bits_per_raw_sample,bit_rate",
                    "-of",
                    "default=nw=1",
                ])
                .arg(&out_path)
                .output()
                .expect("ffprobe audio output");
            assert!(probe.status.success());
            let info = String::from_utf8_lossy(&probe.stdout);
            let get_kv = |k: &str| -> String {
                info.lines()
                    .find_map(|l| l.trim().strip_prefix(&format!("{k}=")))
                    .unwrap_or("")
                    .to_owned()
            };
            assert_eq!(get_kv("sample_rate"), "44100", "{fmt:?} sample_rate: {info}");
            assert_eq!(get_kv("channels"), "2", "{fmt:?} channels: {info}");
            let dur: f64 = get_kv("duration").parse().unwrap_or(0.0);
            assert!(
                (1.8..=2.3).contains(&dur),
                "{fmt:?} duration out of range ({dur}): {info}"
            );
            match fmt {
                ExportAudioFormat::Mp3 => {
                    assert_eq!(get_kv("codec_name"), "mp3");
                    assert_eq!(get_kv("format_name"), "mp3");
                    assert_eq!(get_kv("bit_rate"), "192000");
                }
                ExportAudioFormat::Wav => {
                    assert_eq!(get_kv("codec_name"), "pcm_s16le");
                    assert_eq!(get_kv("sample_fmt"), "s16");
                    assert_eq!(get_kv("format_name"), "wav");
                    assert_eq!(get_kv("bit_rate"), "1411200");
                }
                ExportAudioFormat::Aac => {
                    assert_eq!(get_kv("codec_name"), "aac");
                    assert_eq!(get_kv("format_name"), "aac");
                    let br: u64 = get_kv("bit_rate").parse().unwrap_or(0);
                    assert!(
                        (150_000..=230_000).contains(&br),
                        "AAC ADTS bit_rate expected ~192kbps, got {br}: {info}"
                    );
                }
                ExportAudioFormat::Flac => {
                    assert_eq!(get_kv("codec_name"), "flac");
                    assert_eq!(get_kv("sample_fmt"), "s16");
                    assert_eq!(get_kv("bits_per_raw_sample"), "16");
                    assert_eq!(get_kv("format_name"), "flac");
                }
            }
        }

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn capcut_10_export_gif_all_3_resolutions_rea_parity_and_ffmpeg_e2e() {
        // 1. Exact CapCut 10.0 3-option GIF resolution list, Pro badges, defaults & 10fps/256-color spec.
        assert_eq!(
            ExportGifResolution::ALL,
            [
                ExportGifResolution::P240,
                ExportGifResolution::P320,
                ExportGifResolution::P640,
            ]
        );
        assert_eq!(ExportSettings::default().gif_resolution, ExportGifResolution::P240);
        assert!(!ExportSettings::default().gif_enabled);

        let expected_res: &[(ExportGifResolution, &str, bool, (u32, u32), (u32, u32), (u32, u32), (u32, u32))] = &[
            // (res, label, is_pro, 16:9, 9:16, 1:1, 4:3)
            (ExportGifResolution::P240, "240P", false, (426, 240), (240, 426), (240, 240), (320, 240)),
            (ExportGifResolution::P320, "320P", true,  (568, 320), (320, 568), (320, 320), (426, 320)),
            (ExportGifResolution::P640, "640P", true,  (1138, 640), (640, 1138), (640, 640), (854, 640)),
        ];
        for &(res, lbl, is_pro, d16_9, d9_16, d1_1, d4_3) in expected_res {
            assert_eq!(res.label(), lbl);
            assert_eq!(res.is_pro(), is_pro);
            assert_eq!(res.fps(), CAPCUT_GIF_FPS);
            assert_eq!(res.fps(), 10);
            assert_eq!(res.max_colors(), 256);
            assert_eq!(res.output_dimensions(16.0 / 9.0), d16_9, "{res:?} 16:9 mismatch");
            assert_eq!(res.output_dimensions(9.0 / 16.0), d9_16, "{res:?} 9:16 mismatch");
            assert_eq!(res.output_dimensions(1.0), d1_1, "{res:?} 1:1 mismatch");
            assert_eq!(res.output_dimensions(4.0 / 3.0), d4_3, "{res:?} 4:3 mismatch");
        }

        // 2. Exact CapCut 10.0 600s (10-minute) GIF duration gating (`VECreator.dll` `0x184638980`).
        assert!(timeline_supports_gif_export(0.0));
        assert!(timeline_supports_gif_export(53.6));
        assert!(timeline_supports_gif_export(599.9));
        assert!(!timeline_supports_gif_export(600.0));
        assert!(!timeline_supports_gif_export(750.0));
        assert_eq!(CAPCUT_GIF_UNSUPPORTED_TOOLTIP, "Can't export. The video is too long.");

        let mut ws_short = EditorWorkspaceState::new_project("GifShort", "C:/tmp");
        let short_id = ws_short.add_imported_media(
            "C:/tmp/short_clip.mp4".to_owned(),
            "short_clip.mp4".to_owned(),
            MediaAssetKind::Video,
            30.0,
            1920,
            1080,
            30.0,
            "12:00:00".to_owned(),
        );
        ws_short.add_media_to_timeline(short_id, 0.0, 1.0, "12:00:00".to_owned());
        let mut dlg = ExportDialogState::default();
        dlg.settings.gif_enabled = true;
        dlg.open_for_project(&ws_short);
        assert!(dlg.gif_export_available);
        assert!(dlg.settings.gif_enabled);

        let mut ws_long = EditorWorkspaceState::new_project("GifLong", "C:/tmp");
        let long_id = ws_long.add_imported_media(
            "C:/tmp/long_clip.mp4".to_owned(),
            "long_clip.mp4".to_owned(),
            MediaAssetKind::Video,
            605.0,
            1920,
            1080,
            30.0,
            "12:00:01".to_owned(),
        );
        ws_long.add_media_to_timeline(long_id, 0.0, 1.0, "12:00:01".to_owned());
        dlg.settings.gif_enabled = true;
        dlg.open_for_project(&ws_long);
        assert!(!dlg.gif_export_available);
        assert!(
            !dlg.settings.gif_enabled,
            "opening export modal on >=600s timeline must force gif_enabled = false"
        );

        // 3. Monotonic estimated GIF file size (`240P < 320P < 640P`), Compiling 4-row summary,
        //    Finish multi-line heading, and GIF-only summary rows.
        let mut s = ExportSettings::default();
        s.title = "1215".to_owned();
        s.export_dir = "C:/Users/test/Downloads".to_owned();
        s.video_enabled = false;
        s.audio_enabled = false;
        s.gif_enabled = true;
        s.captions_enabled = false;
        s.canvas_aspect_ratio = 16.0 / 9.0;

        assert_eq!(s.primary_extension(), "gif");
        assert!(!s.export_with_dir());
        assert_eq!(s.display_export_path(), "C:/Users/test/Downloads/1215.gif");

        s.gif_resolution = ExportGifResolution::P240;
        let est_240 = estimate_export_size_bytes(&s, 20.0);
        s.gif_resolution = ExportGifResolution::P320;
        let est_320 = estimate_export_size_bytes(&s, 20.0);
        s.gif_resolution = ExportGifResolution::P640;
        let est_640 = estimate_export_size_bytes(&s, 20.0);
        assert!(est_240 < est_320 && est_320 < est_640, "GIF size estimates must be monotonic: {est_240} < {est_320} < {est_640}");

        // Exact CapCut 10.0 `ExportCompileRightPanelModel` (`0x1847def91`) 4 rows for GIF-only.
        let comp_rows = finish_ui::build_compiling_summary_rows(&s, 53.6);
        assert_eq!(comp_rows.len(), 4, "GIF-only compiling panel must have exact 4 rows");
        assert_eq!(comp_rows[0], ("Name:".to_owned(), "1215".to_owned()));
        assert_eq!(comp_rows[1], ("Duration:".to_owned(), "54s".to_owned()));
        assert_eq!(comp_rows[2].0, "Size:");
        assert!(comp_rows[2].1.ends_with("(Estimated)"));
        assert_eq!(comp_rows[3], ("Format:".to_owned(), "GIF".to_owned()));

        // Exact Finish summary rows for GIF-only (`640P (1138×640)`, `GIF`, `10fps`).
        let fin_rows = build_export_summary_rows(&s, 53.6, None);
        assert!(fin_rows.iter().any(|(k, v)| k == "Resolution:" && v == "640P (1138×640)"));
        assert!(fin_rows.iter().any(|(k, v)| k == "Format:" && v == "GIF"));
        assert!(fin_rows.iter().any(|(k, v)| k == "Frame rate:" && v == "10fps"));

        // Exact CapCut `ExportFinishLocalRightPage.qml:28-32` multi-line non-video heading.
        assert_eq!(format_non_video_finish_heading(&s), "GIF exported");
        s.audio_enabled = true;
        assert!(s.export_with_dir());
        assert_eq!(s.display_export_path(), "C:/Users/test/Downloads/1215");
        assert_eq!(format_non_video_finish_heading(&s), "Audio exported\nGIF exported");
        s.captions_enabled = true;
        assert_eq!(
            format_non_video_finish_heading(&s),
            "Audio exported\nGIF exported\nCaptions exported"
        );
        s.audio_enabled = false;
        assert_eq!(format_non_video_finish_heading(&s), "GIF exported\nCaptions exported");

        // Video + GIF compiling rows include `GIF: 640P`.
        s.video_enabled = true;
        s.captions_enabled = false;
        let v_gif_rows = finish_ui::build_compiling_summary_rows(&s, 10.0);
        assert!(v_gif_rows.iter().any(|(k, v)| k == "GIF:" && v == "640P"));

        // 4. Auto-dedup for single `.gif` output (`Clip.gif` -> `Clip(1).gif`).
        let tmp_dir = std::env::temp_dir().join(format!(
            "alurstudio_gif_3res_e2e_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).expect("create gif e2e tmp dir");
        let dir_str = tmp_dir.to_string_lossy().replace('\\', "/");

        let mut dedup_dlg = ExportDialogState::default();
        dedup_dlg.project_title = "Clip".to_owned();
        dedup_dlg.settings.export_dir = dir_str.clone();
        dedup_dlg.settings.video_enabled = false;
        dedup_dlg.settings.gif_enabled = true;
        std::fs::write(tmp_dir.join("Clip.gif"), b"GIF89a").expect("seed gif");
        dedup_dlg.refresh_auto_title_dedup();
        assert_eq!(dedup_dlg.settings.title, "Clip(1)");
        assert_eq!(dedup_dlg.settings.display_export_path(), format!("{dir_str}/Clip(1).gif"));

        // 5. Real FFmpeg + `ffprobe` E2E verification across ALL 3 GIF resolutions (`240P`, `320P`, `640P`).
        if hidden_command("ffmpeg").arg("-version").output().is_err()
            || hidden_command("ffprobe").arg("-version").output().is_err()
        {
            let _ = std::fs::remove_dir_all(&tmp_dir);
            return;
        }
        let src_mp4 = tmp_dir.join("src_16x9.mp4");
        let src_gen = hidden_command("ffmpeg")
            .args([
                "-y",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=duration=1.0:size=1280x720:rate=30",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-pix_fmt",
                "yuv420p",
            ])
            .arg(&src_mp4)
            .output()
            .expect("generate synthetic 16:9 mp4");
        assert!(
            src_gen.status.success(),
            "synthetic 16:9 mp4 failed: {}",
            String::from_utf8_lossy(&src_gen.stderr)
        );

        let snap = ExportTimelineSnapshot {
            clips: vec![ExportClipItem {
                path: src_mp4.clone(),
                kind: MediaAssetKind::Video,
                track_index: 0,
                start_secs: 0.0,
                trim_in_secs: 0.0,
                duration_secs: 1.0,
                volume_linear: 1.0,
                include_video: true,
                include_audio: false,
                transform: VideoTransform::default(),
                mirror_h: false,
                source_w: 1280,
                source_h: 720,
            }],
            total_duration_secs: 1.0,
            clip_basic_fx: Vec::new(),
            canvas_aspect_ratio: 16.0 / 9.0,
        };

        let mut prev_bytes = 0_u64;
        for &(res, lbl, _, (exp_w, exp_h), _, _, _) in expected_res {
            let out_gif = tmp_dir.join(format!("out_{lbl}.gif"));
            let args = build_ffmpeg_gif_args(&snap, res, &out_gif);
            let joined = args.join(" ");
            assert!(
                joined.contains("fps=10,format=pix_fmts=rgba,split[ga][gb];[ga]palettegen=max_colors=256:reserve_transparent=1:stats_mode=single[pal];[gb][pal]paletteuse=new=1:dither=sierra2_4a:alpha_threshold=64[gout]"),
                "{res:?} missing exact CapCut palette filtergraph: {joined}"
            );
            assert!(
                joined.contains("-c:v gif -gifflags transdiff -loop 0 -f gif"),
                "{res:?} missing exact CapCut GIF encoder/muxer flags: {joined}"
            );

            let enc = hidden_command("ffmpeg")
                .args(&args)
                .output()
                .expect("run ffmpeg gif e2e");
            assert!(
                enc.status.success(),
                "{res:?} ffmpeg gif export failed: {}",
                String::from_utf8_lossy(&enc.stderr)
            );
            let bytes = std::fs::metadata(&out_gif).map(|m| m.len()).unwrap_or(0);
            assert!(
                bytes > 5_000,
                "{res:?} GIF output unexpectedly small ({bytes} bytes)"
            );
            assert!(
                bytes > prev_bytes,
                "{res:?} GIF size should grow with resolution ({bytes} <= {prev_bytes})"
            );
            prev_bytes = bytes;

            let probe = hidden_command("ffprobe")
                .args([
                    "-v",
                    "error",
                    "-count_frames",
                    "-select_streams",
                    "v:0",
                    "-show_entries",
                    "format=format_name:stream=codec_name,width,height,avg_frame_rate,nb_read_frames",
                    "-of",
                    "default=nw=1",
                ])
                .arg(&out_gif)
                .output()
                .expect("ffprobe gif output");
            assert!(probe.status.success());
            let info = String::from_utf8_lossy(&probe.stdout);
            let get_kv = |k: &str| -> String {
                info.lines()
                    .find_map(|l| l.trim().strip_prefix(&format!("{k}=")))
                    .unwrap_or("")
                    .to_owned()
            };
            assert_eq!(get_kv("codec_name"), "gif", "{res:?} codec_name: {info}");
            assert_eq!(get_kv("format_name"), "gif", "{res:?} format_name: {info}");
            assert_eq!(get_kv("width"), exp_w.to_string(), "{res:?} width: {info}");
            assert_eq!(get_kv("height"), exp_h.to_string(), "{res:?} height: {info}");
            assert_eq!(get_kv("avg_frame_rate"), "10/1", "{res:?} avg_frame_rate: {info}");
            let frames: u32 = get_kv("nb_read_frames").parse().unwrap_or(0);
            assert!(
                (9..=11).contains(&frames),
                "{res:?} expected ~10 frames for 1s @ 10fps, got {frames}: {info}"
            );
        }

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn capcut_10_export_copyright_check_state_machine_ui_specs_and_real_worker_e2e_match_rea() {
        // 1. Exact CapCut 10.0 `ExportPageTTMusicDetectEntry.qml` metrics, colors & strings.
        assert_eq!(CAPCUT_COPYRIGHT_LABEL, "Check copyright?");
        assert_eq!(
            CAPCUT_COPYRIGHT_TOOLTIP,
            "Before sharing a video to TikTok, check whether the sounds in it have copyright issues to prevent it from being muted."
        );
        assert_eq!(CAPCUT_COPYRIGHT_PASSED_TEXT, "Sound copyright check passed");
        assert_eq!(
            CAPCUT_COPYRIGHT_FAILED_TEXT,
            "Something went wrong. Try again later."
        );
        assert_eq!(CAPCUT_COPYRIGHT_STOPPED_TEXT, "Copyright check stopped");
        assert_eq!(
            CAPCUT_COPYRIGHT_WARN_TEXT,
            "Your video will be muted on TikTok"
        );
        assert_eq!(CAPCUT_COPYRIGHT_RECHECK_LABEL, "Recheck");
        assert!((CAPCUT_COPYRIGHT_CARD_MIN_HEIGHT - 32.0).abs() < f32::EPSILON);
        assert!((CAPCUT_COPYRIGHT_CARD_TOP_MARGIN - 8.0).abs() < f32::EPSILON);
        assert_eq!(CAPCUT_COPYRIGHT_CARD_RADIUS, 4);
        assert!((CAPCUT_COPYRIGHT_SPINNER_PERIOD_SECS - 1.0).abs() < f64::EPSILON);
        assert_eq!(CAPCUT_COPYRIGHT_CARD_BG, Color32::from_rgb(0x37, 0x37, 0x37));
        assert_eq!(CAPCUT_COPYRIGHT_PASS_CYAN, Color32::from_rgb(0x00, 0xC1, 0xCD));

        // 2. Exact 6-state `CopyRightDetectProperty` state machine.
        assert!(!CopyrightCheckStatus::WaitDetect.is_switch_checked());
        assert!(!CopyrightCheckStatus::WaitDetect.is_expanded());
        assert!(!CopyrightCheckStatus::WaitDetect.is_loading());
        assert_eq!(CopyrightCheckStatus::WaitDetect.status_text(), "");

        let loading_30 = CopyrightCheckStatus::Loading { progress: 30 };
        assert!(loading_30.is_switch_checked());
        assert!(loading_30.is_expanded());
        assert!(loading_30.is_loading());
        assert!(!loading_30.shows_recheck());
        assert_eq!(loading_30.status_text(), "Processing 30%");
        assert_eq!(
            CopyrightCheckStatus::Loading { progress: 120 }.status_text(),
            "Processing 100%"
        );

        assert!(CopyrightCheckStatus::Success.is_switch_checked());
        assert!(!CopyrightCheckStatus::Success.is_loading());
        assert!(!CopyrightCheckStatus::Success.shows_recheck());
        assert_eq!(
            CopyrightCheckStatus::Success.status_text(),
            "Sound copyright check passed"
        );

        assert!(CopyrightCheckStatus::Failed.shows_recheck());
        assert_eq!(
            CopyrightCheckStatus::Failed.status_text(),
            "Something went wrong. Try again later."
        );
        assert!(CopyrightCheckStatus::Canceled.shows_recheck());
        assert_eq!(
            CopyrightCheckStatus::Canceled.status_text(),
            "Copyright check stopped"
        );
        assert!(!CopyrightCheckStatus::Warn.shows_recheck());
        assert_eq!(
            CopyrightCheckStatus::Warn.status_text(),
            "Your video will be muted on TikTok"
        );

        // 3. Exact stop-confirm modal copy for Export Home & Export Finish (`ExportPageTTMusicDetectEntry.qml:68-76`).
        assert_eq!(
            CopyrightStopConfirmTarget::ExportPage.dialog_copy(),
            (
                "Export video?",
                "Sound copyright check will be stopped if you export video now.",
                "Export",
            )
        );
        assert_eq!(
            CopyrightStopConfirmTarget::PublishPage.dialog_copy(),
            (
                "Post video?",
                "Sound copyright check will be stopped if you post video now.",
                "Post",
            )
        );

        // 4. Candidate clip collection filters out photos, muted tracks, disabled clips & extracted audio.
        let mut ws = EditorWorkspaceState::new_project("CopyrightTest", "C:/tmp");
        let photo_id = ws.add_imported_media(
            "C:/tmp/bg.png".to_owned(),
            "bg.png".to_owned(),
            MediaAssetKind::Photo,
            5.0,
            1920,
            1080,
            30.0,
            "12:00:00".to_owned(),
        );
        ws.add_media_to_timeline(photo_id, 0.0, 1.0, "12:00:00".to_owned());
        assert!(collect_audible_candidate_paths(&ws, None).is_empty());

        // Empty/photo-only timeline passes per CapCut `VECreator.dll` `0x181d43a5b`.
        assert_eq!(
            inspect_audio_clips_for_copyright(&[]),
            CopyrightCheckStatus::Success
        );

        // 5. Real FFmpeg + `ffprobe` audio inspection & async worker E2E (`0%` -> `30%` -> `Passed`).
        let tmp_dir = std::env::temp_dir().join(format!(
            "alurstudio_copyright_e2e_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).expect("create copyright tmp dir");
        let src_wav = tmp_dir.join("clip_audio.wav");
        if hidden_command("ffmpeg").arg("-version").output().is_ok() {
            let wav_gen = hidden_command("ffmpeg")
                .args([
                    "-y",
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=frequency=440:sample_rate=44100:duration=1.0",
                    "-ac",
                    "2",
                    "-c:a",
                    "pcm_s16le",
                ])
                .arg(&src_wav)
                .output()
                .expect("generate synthetic wav");
            assert!(wav_gen.status.success());

            let aud_id = ws.add_imported_media(
                src_wav.to_string_lossy().into_owned(),
                "clip_audio.wav".to_owned(),
                MediaAssetKind::Audio,
                1.0,
                0,
                0,
                0.0,
                "12:00:01".to_owned(),
            );
            ws.add_media_to_timeline(aud_id, 0.0, 1.0, "12:00:01".to_owned());
            let candidates = collect_audible_candidate_paths(&ws, None);
            assert_eq!(candidates, vec![src_wav.clone()]);
            assert_eq!(
                inspect_audio_clips_for_copyright(&candidates),
                CopyrightCheckStatus::Success
            );
        }

        // Verify real background thread lifecycle: start_check -> Loading -> progress milestones -> Success,
        // plus cancel_to_stopped -> Canceled and turn_off -> WaitDetect.
        let ctx = egui::Context::default();
        let mut cp = CopyrightCheckState::default();
        assert_eq!(cp.status, CopyrightCheckStatus::WaitDetect);
        cp.start_check(&ws, None, ctx.clone());
        assert!(cp.status.is_loading());
        let mut saw_progress = false;
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline && cp.status.is_loading() {
            cp.poll(&ctx);
            if let CopyrightCheckStatus::Loading { progress } = cp.status {
                if progress >= 15 {
                    saw_progress = true;
                }
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        assert!(saw_progress, "expected intermediate Processing XX% progress updates");
        assert_eq!(cp.status, CopyrightCheckStatus::Success);
        assert_eq!(cp.status.status_text(), "Sound copyright check passed");

        // Starting again and canceling mid-flight yields `Copyright check stopped` (`KDetectCanceled`).
        cp.start_check(&ws, None, ctx.clone());
        assert!(cp.status.is_loading());
        cp.cancel_to_stopped();
        assert_eq!(cp.status, CopyrightCheckStatus::Canceled);
        assert_eq!(cp.status.status_text(), "Copyright check stopped");
        assert!(cp.status.shows_recheck());

        // Turning off switch returns to `WaitDetect` (hidden status card).
        cp.turn_off();
        assert_eq!(cp.status, CopyrightCheckStatus::WaitDetect);
        assert!(!cp.status.is_switch_checked());
        assert!(!cp.status.is_expanded());

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn capcut_10_export_captions_srt_and_txt_full_rea_parity() {
        use timeline::CaptionClip;

        // 1. `hasSubtitleTrack` availability guard (`export_captions_qml.qml:23-26` + `0x184718013`).
        let mut ws = EditorWorkspaceState::new_project("SahamSummary", "C:/Drafts");
        assert!(!timeline_has_exportable_captions(&ws));
        assert!(format_exportable_captions(&ws, ExportCaptionFormat::Srt).is_none());

        let mut dlg = ExportDialogState::default();
        dlg.settings.captions_enabled = true;
        dlg.open_for_project(&ws);
        assert!(!dlg.captions_export_available);
        assert!(!dlg.settings.captions_enabled, "Captions must uncheck & disable when timeline has no captions");

        // Hidden or whitespace-only caption clips still count as unavailable (`SubtitleContent : zero content`).
        ws.apply_generated_captions(
            vec![
                CaptionClip {
                    start_secs: 0.0,
                    end_secs: 1.5,
                    text: "   ".to_owned(),
                    ..CaptionClip::default()
                },
                CaptionClip {
                    start_secs: 1.5,
                    end_secs: 3.0,
                    text: "Hidden line".to_owned(),
                    hidden: true,
                    ..CaptionClip::default()
                },
            ],
            true,
        );
        assert!(!timeline_has_exportable_captions(&ws));

        // 2. Visible captions (including Unicode + bilingual + unsorted + hidden/empty interspersed).
        ws.apply_generated_captions(
            vec![
                CaptionClip {
                    start_secs: 3.25,
                    end_secs: 5.5,
                    text: "  Halo dunia — tes UTF-8! ".to_owned(),
                    bilingual_text: Some("Hello world — UTF-8 test!".to_owned()),
                    ..CaptionClip::default()
                },
                CaptionClip {
                    start_secs: 0.5,
                    end_secs: 2.1,
                    text: "Baris pertama".to_owned(),
                    ..CaptionClip::default()
                },
                CaptionClip {
                    start_secs: 2.1,
                    end_secs: 3.0,
                    text: "Tersembunyi".to_owned(),
                    hidden: true,
                    ..CaptionClip::default()
                },
                CaptionClip {
                    start_secs: 3.0,
                    end_secs: 3.2,
                    text: "   ".to_owned(),
                    ..CaptionClip::default()
                },
            ],
            true,
        );
        assert!(timeline_has_exportable_captions(&ws));
        ws.caption_track_hidden = true;
        assert!(!timeline_has_exportable_captions(&ws));
        ws.caption_track_hidden = false;

        dlg.open_for_project(&ws);
        assert!(dlg.captions_export_available);
        assert_eq!(dlg.settings.caption_format, ExportCaptionFormat::Srt);

        // 3. Exact `TESrtSubtitleWriter.cpp` (`SRT`) & `TETxtSubtitleWriter.cpp` (`TXT`) output:
        //    UTF-8 (no BOM), hidden/empty skipped, chronologically sorted.
        let srt = format_exportable_captions(&ws, ExportCaptionFormat::Srt).unwrap();
        assert!(!srt.as_bytes().starts_with(&[0xEF, 0xBB, 0xBF]));
        assert_eq!(
            srt,
            "1\n00:00:00,500 --> 00:00:02,100\nBaris pertama\n\n2\n00:00:03,250 --> 00:00:05,500\nHalo dunia — tes UTF-8!\nHello world — UTF-8 test!\n\n"
        );
        let reparsed = timeline::parse_subtitle_file_content("srt", &srt);
        assert_eq!(reparsed.len(), 2);
        assert_eq!(reparsed[0].text, "Baris pertama");
        assert_eq!(reparsed[1].text, "Halo dunia — tes UTF-8!");
        assert_eq!(
            reparsed[1].bilingual_text.as_deref(),
            Some("Hello world — UTF-8 test!")
        );

        let txt = format_exportable_captions(&ws, ExportCaptionFormat::Txt).unwrap();
        assert!(!txt.as_bytes().starts_with(&[0xEF, 0xBB, 0xBF]));
        assert_eq!(
            txt,
            "Baris pertama\nHalo dunia — tes UTF-8!\nHello world — UTF-8 test!\n"
        );
        assert!(!txt.contains("-->"), "TXT export must not contain SRT timestamps");

        // 4. `Modules/SubtitleExport` INI persistence (`checked`, `currentIndex`: 0 = SRT, 1 = TXT).
        let tmp_dir = std::env::temp_dir().join(format!(
            "alurstudio_export_captions_e2e_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let ini_path = tmp_dir.join("export_settings.ini");
        assert_eq!(
            load_subtitle_export_prefs_from_ini(&ini_path),
            (false, ExportCaptionFormat::Srt)
        );
        std::fs::write(&ini_path, "[Other]\nkeep=yes\n").unwrap();
        save_subtitle_export_prefs_to_ini(&ini_path, true, ExportCaptionFormat::Txt);
        assert_eq!(
            load_subtitle_export_prefs_from_ini(&ini_path),
            (true, ExportCaptionFormat::Txt)
        );
        let ini_raw = std::fs::read_to_string(&ini_path).unwrap();
        assert!(ini_raw.contains("[Other]"));
        assert!(ini_raw.contains("keep=yes"));
        assert!(ini_raw.contains("checked=true"));
        assert!(ini_raw.contains("currentIndex=1"));

        save_subtitle_export_prefs_to_ini(&ini_path, false, ExportCaptionFormat::Srt);
        assert_eq!(
            load_subtitle_export_prefs_from_ini(&ini_path),
            (false, ExportCaptionFormat::Srt)
        );

        // 5. Captions-only single-output paths, auto-dedup (`SRT` & `TXT`), 4-row Compiling summary,
        //    Finish heading, and multi-output folder (`Video + Captions`).
        let dir_str = tmp_dir.to_string_lossy().replace('\\', "/");
        let mut cap_dlg = ExportDialogState::default();
        cap_dlg.project_title = "MyCaps".to_owned();
        cap_dlg.settings.title = "MyCaps".to_owned();
        cap_dlg.settings.export_dir = dir_str.clone();
        cap_dlg.settings.video_enabled = false;
        cap_dlg.settings.audio_enabled = false;
        cap_dlg.settings.gif_enabled = false;
        cap_dlg.settings.captions_enabled = true;
        cap_dlg.settings.caption_format = ExportCaptionFormat::Srt;
        assert_eq!(cap_dlg.settings.primary_extension(), "srt");
        assert!(!cap_dlg.settings.export_with_dir());
        assert_eq!(cap_dlg.settings.display_export_path(), format!("{dir_str}/MyCaps.srt"));
        std::fs::write(tmp_dir.join("MyCaps.srt"), srt.as_bytes()).unwrap();
        cap_dlg.refresh_auto_title_dedup();
        assert_eq!(cap_dlg.settings.title, "MyCaps(1)");

        cap_dlg.settings.caption_format = ExportCaptionFormat::Txt;
        cap_dlg.refresh_auto_title_dedup();
        assert_eq!(cap_dlg.settings.title, "MyCaps");
        assert_eq!(cap_dlg.settings.primary_extension(), "txt");
        assert_eq!(cap_dlg.settings.display_export_path(), format!("{dir_str}/MyCaps.txt"));
        std::fs::write(tmp_dir.join("MyCaps.txt"), txt.as_bytes()).unwrap();
        cap_dlg.refresh_auto_title_dedup();
        assert_eq!(cap_dlg.settings.title, "MyCaps(1)");

        // Exact CapCut 10.0 `ExportCompileRightPanelModel` (`0x1847defa1..0x1847dfac1`) 4 rows.
        let comp_rows = finish_ui::build_compiling_summary_rows(&cap_dlg.settings, 5.5);
        assert_eq!(comp_rows.len(), 4);
        assert_eq!(comp_rows[0], ("Name:".to_owned(), "MyCaps(1)".to_owned()));
        assert_eq!(comp_rows[1], ("Duration:".to_owned(), "6s".to_owned()));
        assert_eq!(comp_rows[2].0, "Size:");
        assert_eq!(comp_rows[3], ("Format:".to_owned(), "TXT".to_owned()));
        assert_eq!(format_non_video_finish_heading(&cap_dlg.settings), "Captions exported");

        let fin_rows = build_export_summary_rows(&cap_dlg.settings, 5.5, None);
        assert!(fin_rows.iter().any(|(k, v)| k == "Format:" && v == "TXT"));

        // Video + Captions exports into `<dir>/<title>` subfolder (`export_with_dir == true`).
        cap_dlg.settings.video_enabled = true;
        assert!(cap_dlg.settings.export_with_dir());

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn capcut_10_fill_channel_export_ffmpeg_e2e_fills_silent_channel_cleanly() {
        use capcut_core::editor::AudioFillChannelMode;

        let tmp_dir = std::env::temp_dir().join(format!("alur_fill_exp_e2e_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp_dir);
        let src_wav = tmp_dir.join("left_only.wav");
        let out_wav = tmp_dir.join("filled_rwl.wav");

        // Synthesize 0.5s stereo WAV with 440 Hz tone ONLY on Left channel (Right channel silent).
        let sr = 48_000_u32;
        let frames = (sr / 2) as usize;
        let data_bytes = (frames * 4) as u32;
        let mut wav_bytes = Vec::with_capacity(44 + data_bytes as usize);
        wav_bytes.extend_from_slice(b"RIFF");
        wav_bytes.extend_from_slice(&(36u32 + data_bytes).to_le_bytes());
        wav_bytes.extend_from_slice(b"WAVEfmt ");
        wav_bytes.extend_from_slice(&16u32.to_le_bytes());
        wav_bytes.extend_from_slice(&1u16.to_le_bytes());
        wav_bytes.extend_from_slice(&2u16.to_le_bytes());
        wav_bytes.extend_from_slice(&sr.to_le_bytes());
        wav_bytes.extend_from_slice(&(sr * 4).to_le_bytes());
        wav_bytes.extend_from_slice(&4u16.to_le_bytes());
        wav_bytes.extend_from_slice(&16u16.to_le_bytes());
        wav_bytes.extend_from_slice(b"data");
        wav_bytes.extend_from_slice(&data_bytes.to_le_bytes());
        for i in 0..frames {
            let t = (i as f64) / f64::from(sr);
            let l_s = ((0.5 * (2.0 * std::f64::consts::PI * 440.0 * t).sin()) * 32767.0).round() as i16;
            wav_bytes.extend_from_slice(&l_s.to_le_bytes());
            wav_bytes.extend_from_slice(&0i16.to_le_bytes());
        }
        std::fs::write(&src_wav, &wav_bytes).unwrap();

        let mut st = timeline::EditorWorkspaceState::new_project("FillChannelExport", "C:/Drafts");
        let mid = st.add_imported_media(
            src_wav.to_string_lossy().into_owned(),
            "left_only.wav".to_owned(),
            MediaAssetKind::Audio,
            0.5,
            0,
            0,
            0.0,
            "08:00:00".to_owned(),
        );
        let _ = st.add_media_to_timeline_on_track(
            mid,
            0.0,
            1.0,
            timeline::track::audio_track_index(0),
            0.0,
            false,
            "08:00:01".to_owned(),
        );
        assert!(st.set_selected_clip_fill_channel_enabled(true));
        assert!(st.set_selected_clip_fill_channel_mode(AudioFillChannelMode::FillRightWithLeft));

        let snap = build_timeline_export_snapshot(&st);
        assert!(
            snap.clip_basic_fx[0]
                .inline_af_filters
                .iter()
                .any(|f| f == "pan=stereo|c0=c0|c1=c0"),
            "export snapshot must include Fill right with left pan filter"
        );

        let args = build_ffmpeg_audio_args(&snap, ExportAudioFormat::Wav, &[true], &out_wav);
        let status = media::hidden_ffmpeg()
            .args(&args)
            .status()
            .expect("ffmpeg audio export");
        assert!(status.success(), "FFmpeg Fill channel audio export must succeed");

        let raw_out = std::fs::read(&out_wav).unwrap();
        let data_pos = raw_out
            .windows(4)
            .position(|w| w == b"data")
            .expect("exported WAV must contain data chunk")
            + 8;
        let mut peak_l = 0.0_f32;
        let mut peak_r = 0.0_f32;
        let mut max_diff = 0.0_f32;
        for c in raw_out[data_pos..].chunks_exact(4) {
            let lv = f32::from(i16::from_le_bytes([c[0], c[1]])) / 32768.0;
            let rv = f32::from(i16::from_le_bytes([c[2], c[3]])) / 32768.0;
            peak_l = peak_l.max(lv.abs());
            peak_r = peak_r.max(rv.abs());
            max_diff = max_diff.max((lv - rv).abs());
        }
        assert!(peak_l > 0.40 && peak_r > 0.40, "both channels must carry signal: L={peak_l}, R={peak_r}");
        assert!(max_diff < 1e-3, "Fill right with left must duplicate L into R identically, diff={max_diff}");

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn capcut_10_audio_speed_export_ffmpeg_e2e_preserves_and_shifts_pitch() {
        let tmp_dir =
            std::env::temp_dir().join(format!("alur_speed_exp_e2e_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp_dir);
        let src_wav = tmp_dir.join("tone_440_1s.wav");
        let out_keep_pitch = tmp_dir.join("speed_2x_keep_pitch.wav");
        let out_shift_pitch = tmp_dir.join("speed_2x_shift_pitch.wav");

        // Synthesize 1.0s 48 kHz stereo WAV with pure 440 Hz sine wave.
        let sr = 48_000_u32;
        let frames = sr as usize;
        let data_bytes = (frames * 4) as u32;
        let mut wav_bytes = Vec::with_capacity(44 + data_bytes as usize);
        wav_bytes.extend_from_slice(b"RIFF");
        wav_bytes.extend_from_slice(&(36u32 + data_bytes).to_le_bytes());
        wav_bytes.extend_from_slice(b"WAVEfmt ");
        wav_bytes.extend_from_slice(&16u32.to_le_bytes());
        wav_bytes.extend_from_slice(&1u16.to_le_bytes());
        wav_bytes.extend_from_slice(&2u16.to_le_bytes());
        wav_bytes.extend_from_slice(&sr.to_le_bytes());
        wav_bytes.extend_from_slice(&(sr * 4).to_le_bytes());
        wav_bytes.extend_from_slice(&4u16.to_le_bytes());
        wav_bytes.extend_from_slice(&16u16.to_le_bytes());
        wav_bytes.extend_from_slice(b"data");
        wav_bytes.extend_from_slice(&data_bytes.to_le_bytes());
        for i in 0..frames {
            let t = (i as f64) / f64::from(sr);
            let s = ((0.5 * (2.0 * std::f64::consts::PI * 440.0 * t).sin()) * 32767.0).round()
                as i16;
            wav_bytes.extend_from_slice(&s.to_le_bytes());
            wav_bytes.extend_from_slice(&s.to_le_bytes());
        }
        std::fs::write(&src_wav, &wav_bytes).unwrap();

        let measure_wav = |path: &Path| -> (f64, f64) {
            let raw = std::fs::read(path).unwrap();
            let out_sr = u32::from_le_bytes([raw[24], raw[25], raw[26], raw[27]]) as f64;
            let data_pos = raw
                .windows(4)
                .position(|w| w == b"data")
                .expect("WAV data chunk")
                + 8;
            let samples: Vec<f32> = raw[data_pos..]
                .chunks_exact(4)
                .map(|c| f32::from(i16::from_le_bytes([c[0], c[1]])) / 32768.0)
                .collect();
            let dur = (samples.len() as f64) / out_sr;
            let start_i = ((0.10 * out_sr) as usize).min(samples.len());
            let end_i = ((0.40 * out_sr) as usize).min(samples.len());
            let mut crossings = 0_usize;
            for w in samples[start_i..end_i].windows(2) {
                if w[0] <= 0.0 && w[1] > 0.0 {
                    crossings += 1;
                }
            }
            let freq_hz = (crossings as f64) / ((end_i.saturating_sub(start_i)) as f64 / out_sr);
            (dur, freq_hz)
        };

        let mut st = timeline::EditorWorkspaceState::new_project("AudioSpeedExport", "C:/Drafts");
        let mid = st.add_imported_media(
            src_wav.to_string_lossy().into_owned(),
            "tone_440_1s.wav".to_owned(),
            MediaAssetKind::Audio,
            1.0,
            0,
            0,
            0.0,
            "08:00:00".to_owned(),
        );
        let _ = st.add_media_to_timeline_on_track(
            mid,
            0.0,
            1.0,
            timeline::track::audio_track_index(0),
            0.0,
            false,
            "08:00:01".to_owned(),
        );

        // 1. Speed 2.00x with `Change audio pitch` OFF -> duration ~0.50s, pitch preserved (~440 Hz).
        assert!(st.set_selected_clip_speed_rate(2.0, true));
        let snap_keep = build_timeline_export_snapshot(&st);
        assert!(
            (snap_keep.total_duration_secs - 0.5).abs() < 0.02,
            "2x speed should halve timeline export duration, got {}",
            snap_keep.total_duration_secs
        );
        let args_keep =
            build_ffmpeg_audio_args(&snap_keep, ExportAudioFormat::Wav, &[true], &out_keep_pitch);
        let st_keep = media::hidden_ffmpeg()
            .args(&args_keep)
            .status()
            .expect("ffmpeg keep-pitch export");
        assert!(st_keep.success(), "FFmpeg 2x keep-pitch export must succeed");
        let (dur_keep, freq_keep) = measure_wav(&out_keep_pitch);
        assert!(
            (dur_keep - 0.50).abs() < 0.04,
            "keep-pitch 2x duration should be ~0.50s, got {dur_keep:.3}s"
        );
        assert!(
            (freq_keep - 440.0).abs() < 55.0,
            "keep-pitch 2x frequency should stay ~440 Hz, got {freq_keep:.1} Hz"
        );

        // 2. Speed 2.00x with `Change audio pitch` ON -> duration ~0.50s, pitch doubled (~880 Hz).
        assert!(st.set_selected_clip_change_audio_pitch(true));
        let snap_shift = build_timeline_export_snapshot(&st);
        let args_shift = build_ffmpeg_audio_args(
            &snap_shift,
            ExportAudioFormat::Wav,
            &[true],
            &out_shift_pitch,
        );
        let st_shift = media::hidden_ffmpeg()
            .args(&args_shift)
            .status()
            .expect("ffmpeg shift-pitch export");
        assert!(st_shift.success(), "FFmpeg 2x shift-pitch export must succeed");
        let (dur_shift, freq_shift) = measure_wav(&out_shift_pitch);
        assert!(
            (dur_shift - 0.50).abs() < 0.04,
            "shift-pitch 2x duration should be ~0.50s, got {dur_shift:.3}s"
        );
        assert!(
            (freq_shift - 880.0).abs() < 45.0,
            "shift-pitch 2x frequency should double to ~880 Hz, got {freq_shift:.1} Hz"
        );

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn capcut_10_voice_filter_export_ffmpeg_e2e_transforms_audio_cleanly() {
        use capcut_core::editor::voice_filter_by_title;

        let tmp_dir =
            std::env::temp_dir().join(format!("alur_vf_exp_e2e_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp_dir);
        let src_wav = tmp_dir.join("stereo_440_05s.wav");
        let out_left_ear = tmp_dir.join("left_ear.wav");
        let out_echo = tmp_dir.join("echo.wav");

        // Synthesize 0.5s 48 kHz balanced stereo WAV with 440 Hz tone on BOTH L & R.
        let sr = 48_000_u32;
        let frames = (sr / 2) as usize;
        let data_bytes = (frames * 4) as u32;
        let mut wav_bytes = Vec::with_capacity(44 + data_bytes as usize);
        wav_bytes.extend_from_slice(b"RIFF");
        wav_bytes.extend_from_slice(&(36u32 + data_bytes).to_le_bytes());
        wav_bytes.extend_from_slice(b"WAVEfmt ");
        wav_bytes.extend_from_slice(&16u32.to_le_bytes());
        wav_bytes.extend_from_slice(&1u16.to_le_bytes());
        wav_bytes.extend_from_slice(&2u16.to_le_bytes());
        wav_bytes.extend_from_slice(&sr.to_le_bytes());
        wav_bytes.extend_from_slice(&(sr * 4).to_le_bytes());
        wav_bytes.extend_from_slice(&4u16.to_le_bytes());
        wav_bytes.extend_from_slice(&16u16.to_le_bytes());
        wav_bytes.extend_from_slice(b"data");
        wav_bytes.extend_from_slice(&data_bytes.to_le_bytes());
        for i in 0..frames {
            let t = (i as f64) / f64::from(sr);
            let s = ((0.5 * (2.0 * std::f64::consts::PI * 440.0 * t).sin()) * 32767.0).round()
                as i16;
            wav_bytes.extend_from_slice(&s.to_le_bytes());
            wav_bytes.extend_from_slice(&s.to_le_bytes());
        }
        std::fs::write(&src_wav, &wav_bytes).unwrap();

        let mut st = timeline::EditorWorkspaceState::new_project("VoiceFilterExport", "C:/Drafts");
        let mid = st.add_imported_media(
            src_wav.to_string_lossy().into_owned(),
            "stereo_440_05s.wav".to_owned(),
            MediaAssetKind::Audio,
            0.5,
            0,
            0,
            0.0,
            "09:20:00".to_owned(),
        );
        let _ = st.add_media_to_timeline_on_track(
            mid,
            0.0,
            1.0,
            timeline::track::audio_track_index(0),
            0.0,
            false,
            "09:20:01".to_owned(),
        );

        // 1. Apply CapCut `Left Ear` Voice filter -> exported WAV must keep signal on L and silence R!
        let left_ear = voice_filter_by_title("Left Ear").expect("Left Ear preset");
        assert!(st.set_selected_clip_voice_filter(Some(left_ear.id), false));
        let snap_le = build_timeline_export_snapshot(&st);
        let args_le =
            build_ffmpeg_audio_args(&snap_le, ExportAudioFormat::Wav, &[true], &out_left_ear);
        let status_le = media::hidden_ffmpeg()
            .args(&args_le)
            .status()
            .expect("ffmpeg Left Ear export");
        assert!(status_le.success(), "FFmpeg Left Ear export must succeed");

        let raw_le = std::fs::read(&out_left_ear).unwrap();
        let data_pos = raw_le
            .windows(4)
            .position(|w| w == b"data")
            .expect("WAV data chunk")
            + 8;
        let mut peak_l = 0.0_f32;
        let mut peak_r = 0.0_f32;
        for c in raw_le[data_pos..].chunks_exact(4) {
            peak_l = peak_l.max((f32::from(i16::from_le_bytes([c[0], c[1]])) / 32768.0).abs());
            peak_r = peak_r.max((f32::from(i16::from_le_bytes([c[2], c[3]])) / 32768.0).abs());
        }
        assert!(
            peak_l > 0.35 && peak_r < 0.01,
            "Left Ear export must route audio exclusively to Left channel (L={peak_l}, R={peak_r})"
        );

        // 2. Apply CapCut `Echo` Voice filter -> exports cleanly with real audio energy.
        let echo = voice_filter_by_title("Echo").expect("Echo preset");
        assert!(st.set_selected_clip_voice_filter(Some(echo.id), false));
        let snap_ec = build_timeline_export_snapshot(&st);
        let args_ec = build_ffmpeg_audio_args(&snap_ec, ExportAudioFormat::Wav, &[true], &out_echo);
        let status_ec = media::hidden_ffmpeg()
            .args(&args_ec)
            .status()
            .expect("ffmpeg Echo export");
        assert!(status_ec.success(), "FFmpeg Echo export must succeed");
        assert!(std::fs::metadata(&out_echo).unwrap().len() > 10_000);

        // 3. Apply CapCut `Chipmunk` Voice character -> shifts 440 Hz tone up near ~660 Hz (`1.5x`) cleanly!
        let out_chipmunk = tmp_dir.join("chipmunk.wav");
        let chipmunk = capcut_core::editor::voice_character_by_title("Chipmunk")
            .expect("Chipmunk Voice character preset");
        assert!(st.set_selected_clip_voice_character(Some(chipmunk.id), false));
        let snap_ch = build_timeline_export_snapshot(&st);
        let args_ch =
            build_ffmpeg_audio_args(&snap_ch, ExportAudioFormat::Wav, &[true], &out_chipmunk);
        let status_ch = media::hidden_ffmpeg()
            .args(&args_ch)
            .status()
            .expect("ffmpeg Chipmunk export");
        assert!(status_ch.success(), "FFmpeg Chipmunk export must succeed");
        let raw_ch = std::fs::read(&out_chipmunk).unwrap();
        let ch_data_pos = raw_ch
            .windows(4)
            .position(|w| w == b"data")
            .expect("Chipmunk WAV data chunk")
            + 8;
        let ch_samples: Vec<f32> = raw_ch[ch_data_pos..]
            .chunks_exact(4)
            .map(|c| f32::from(i16::from_le_bytes([c[0], c[1]])) / 32768.0)
            .collect();
        let mid_slice = &ch_samples[ch_samples.len() / 4..(ch_samples.len() * 3) / 4];
        let zc = mid_slice
            .windows(2)
            .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
            .count();
        let est_hz = (zc as f64) / ((mid_slice.len() as f64) / 44_100.0);
        assert!(
            est_hz > 560.0 && est_hz < 820.0,
            "Chipmunk export must pitch-shift 440 Hz tone up near ~660 Hz, got {est_hz:.1} Hz"
        );

        // 4. Apply CapCut `Hip-Hop` Speech to song -> exports cleanly with real audio energy.
        let out_hiphop = tmp_dir.join("hiphop.wav");
        let hiphop = capcut_core::editor::speech_to_song_by_title("Hip-Hop")
            .expect("Hip-Hop Speech to song preset");
        assert!(st.set_selected_clip_speech_to_song(Some(hiphop.id), false));
        let snap_hh = build_timeline_export_snapshot(&st);
        let args_hh =
            build_ffmpeg_audio_args(&snap_hh, ExportAudioFormat::Wav, &[true], &out_hiphop);
        let status_hh = media::hidden_ffmpeg()
            .args(&args_hh)
            .status()
            .expect("ffmpeg Hip-Hop export");
        assert!(status_hh.success(), "FFmpeg Hip-Hop export must succeed");
        assert!(std::fs::metadata(&out_hiphop).unwrap().len() > 10_000);

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn capcut_10_1_full_export_settings_persistence_and_reset_semantics_match_rea() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "alur_export_prefs_rea_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        let export_folder = tmp_dir.join("MyExports");
        std::fs::create_dir_all(&export_folder).unwrap();
        let ini_path = tmp_dir.join("export_settings.ini");
        std::fs::write(&ini_path, "[UnrelatedSection]\nkeep_key=keep_val\n").unwrap();

        // 1. User configures every control inside Export modal and saves (simulating change/Export + app close).
        let mut settings = ExportSettings::default();
        let export_folder_str = export_folder.to_string_lossy().replace('\\', "/");
        settings.export_dir = export_folder_str.clone();
        settings.video_enabled = true;
        settings.remove_watermark = false;
        settings.resolution = ExportResolution::K4;
        settings.bitrate_mode = ExportBitrateMode::Custom;
        settings.custom_bitrate_kbps = 24_500;
        settings.custom_bitrate_text = "24500".to_owned();
        settings.custom_bitrate_user_modified = true;
        settings.custom_vbr = false; // CBR
        settings.codec = ExportVideoCodec::Hevc;
        settings.format = ExportVideoFormat::Mov;
        settings.frame_rate = ExportFrameRate::Fps60;
        settings.sync_to_space = false;
        settings.audio_enabled = true;
        settings.audio_format = ExportAudioFormat::Wav;
        settings.gif_enabled = true;
        settings.gif_resolution = ExportGifResolution::P640;
        settings.captions_enabled = true;
        settings.caption_format = ExportCaptionFormat::Txt;
        settings.copyright_check = true;

        let mut prefs = ExportPersistedPrefs::default();
        sync_prefs_from_settings(&mut prefs, &settings, true, true, true, true, true);
        save_export_prefs_to_ini(&ini_path, &prefs);

        // Verify unrelated INI section preserved alongside CapCut 10.1 sections.
        let raw_ini = std::fs::read_to_string(&ini_path).unwrap();
        assert!(raw_ini.contains("[UnrelatedSection]"));
        assert!(raw_ini.contains("keep_key=keep_val"));
        assert!(raw_ini.contains("[Export]"));
        assert!(raw_ini.contains("Resolution=4K"));
        assert!(raw_ini.contains("CodeRate=Custom"));
        assert!(raw_ini.contains("CustomBitRate=24500"));
        assert!(raw_ini.contains("vbr=false"));
        assert!(raw_ini.contains("codec=HEVC"));
        assert!(raw_ini.contains("Format=mov"));
        assert!(raw_ini.contains("FrameRate=60"));
        assert!(raw_ini.contains("GifChecked=true"));
        assert!(raw_ini.contains("GifResolution=640P"));
        assert!(raw_ini.contains("[AudioExport]"));
        assert!(raw_ini.contains("current_format_index=1"));
        assert!(raw_ini.contains("[SubtitleExport]"));
        assert!(raw_ini.contains("currentIndex=1"));
        assert!(raw_ini.contains("[Watermark]"));
        assert!(raw_ini.contains("RemoveWatermark=false"));
        assert!(raw_ini.contains("[AutoBackUp]"));
        assert!(raw_ini.contains("uploadExportedVideos=false"));

        // 2. Simulate app restart: load INI fresh into a brand-new `ExportSettings` on a 30fps project.
        let reloaded = load_export_prefs_from_ini(&ini_path);
        assert_eq!(reloaded, prefs);

        let mut reopened = ExportSettings::default();
        apply_persisted_prefs_on_open(
            &mut reopened,
            &reloaded,
            ExportResolution::P1080,
            "30.00fps",
            true,
            true,
            true,
        );
        // Every persisted control survives restart identically:
        assert_eq!(reopened.export_dir, export_folder_str);
        assert!(reopened.video_enabled);
        assert!(!reopened.remove_watermark);
        assert_eq!(reopened.resolution, ExportResolution::K4);
        assert_eq!(reopened.bitrate_mode, ExportBitrateMode::Custom);
        assert_eq!(reopened.custom_bitrate_kbps, 24_500);
        assert_eq!(reopened.custom_bitrate_text, "24500");
        assert!(reopened.custom_bitrate_user_modified);
        assert!(!reopened.custom_vbr);
        assert_eq!(reopened.codec, ExportVideoCodec::Hevc);
        assert_eq!(reopened.format, ExportVideoFormat::Mov);
        assert!(!reopened.sync_to_space);
        assert!(reopened.audio_enabled);
        assert_eq!(reopened.audio_format, ExportAudioFormat::Wav);
        assert!(reopened.gif_enabled);
        assert_eq!(reopened.gif_resolution, ExportGifResolution::P640);
        assert!(reopened.captions_enabled);
        assert_eq!(reopened.caption_format, ExportCaptionFormat::Txt);
        // Exact CapCut 10.1 `defaultFrameRate` (`0x1847f97f0`): project `draft_->fps()` wins over saved `60`!
        assert_eq!(reopened.frame_rate, ExportFrameRate::Fps30);
        assert_eq!(reopened.project_fps, ExportFrameRate::Fps30);
        // Copyright check resets to OFF on reopen.
        assert!(!reopened.copyright_check);

        // 3. When project FPS is empty/unset, `defaultFrameRate` falls back to persisted `FrameRate=60`!
        let mut no_fps_settings = ExportSettings::default();
        apply_persisted_prefs_on_open(
            &mut no_fps_settings,
            &reloaded,
            ExportResolution::P1080,
            "",
            true,
            true,
            true,
        );
        assert_eq!(no_fps_settings.frame_rate, ExportFrameRate::Fps60);

        // 4. Opening a project WITHOUT audio/captions or >= 600s masks checkboxes OFF without
        //    clobbering saved preferences on disk when another setting changes!
        let mut masked = ExportSettings::default();
        apply_persisted_prefs_on_open(
            &mut masked,
            &reloaded,
            ExportResolution::P1080,
            "30.00fps",
            false,
            false,
            false,
        );
        assert!(!masked.audio_enabled);
        assert!(!masked.gif_enabled);
        assert!(!masked.captions_enabled);
        let mut prefs_after_masked = reloaded.clone();
        sync_prefs_from_settings(
            &mut prefs_after_masked,
            &masked,
            true,
            false,
            false,
            false,
            false,
        );
        assert!(prefs_after_masked.audio_checked, "unavailable audio track must not erase saved AudioChecked");
        assert!(prefs_after_masked.gif_checked, "unavailable GIF must not erase saved GifChecked");
        assert!(prefs_after_masked.captions_checked, "unavailable captions must not erase saved CaptionsChecked");

        // 5. Name collision numbering matches CapCut 10.1 (`1228 (1)` -> `1228 (1)(1)`).
        std::fs::write(export_folder.join("1228 (1).mp4"), b"prev").unwrap();
        assert_eq!(
            deduplicate_export_title(&export_folder_str, "1228 (1)", "mp4"),
            "1228 (1)(1)"
        );

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn capcut_10_1_extreme_fast_export_pipeline_args_hw_and_real_ffmpeg_parity() {
        let snap = ExportTimelineSnapshot {
            clips: vec![ExportClipItem {
                path: PathBuf::from("C:/tmp/input_1080p.mp4"),
                kind: MediaAssetKind::Video,
                track_index: 0,
                start_secs: 0.0,
                trim_in_secs: 0.0,
                duration_secs: 5.0,
                volume_linear: 1.0,
                include_video: true,
                include_audio: true,
                transform: VideoTransform::default(),
                mirror_h: false,
                source_w: 1080,
                source_h: 1920,
            }],
            total_duration_secs: 5.0,
            clip_basic_fx: vec![ExportClipBasicFx::default()],
            canvas_aspect_ratio: 9.0 / 16.0,
        };
        let mut settings = ExportSettings::default();
        settings.resolution = ExportResolution::P1080;
        settings.bitrate_mode = ExportBitrateMode::Recommended;
        settings.codec = ExportVideoCodec::H264;
        settings.format = ExportVideoFormat::Mp4;
        settings.frame_rate = ExportFrameRate::Fps30;

        // 1. Direct single-video fast path activates cleanly (zero filter_complex / overlay / lanczos).
        assert!(is_direct_single_video_fast_path(&snap, &settings, &[true], 1080, 1920));
        let sw_args = build_ffmpeg_video_args_fast(
            &snap,
            &settings,
            &[true],
            Path::new("C:/tmp/out_sw.mp4"),
            ExportHwCapabilities::default(),
        );
        let sw_joined = sw_args.join(" ");
        assert!(!sw_joined.contains("-filter_complex"), "direct path must skip filter_complex");
        assert!(!sw_joined.contains("overlay="), "direct path must skip CPU overlay");
        assert!(sw_joined.contains("-c:v libx264 -preset ultrafast -profile:v main -level:v 4.0"));
        assert!(sw_joined.contains("cabac=1:deblock=1,0:aq-mode=1"));
        assert!(sw_joined.contains("-b:v 9600k"), "1080p30 Recommended VBR targets CapCut ~9.6Mbps");
        assert!(sw_joined.contains("-ar 44100"));
        assert!(sw_joined.contains("-cutoff 21000"));

        // 2. Runtime GPU HW encoder args use NVENC / QSV / AMF cleanly when available.
        let nv_caps = ExportHwCapabilities {
            h264: Some(HwVideoEncoder::Nvenc),
            hevc: Some(HwVideoEncoder::Nvenc),
            av1: None,
        };
        let nv_args = build_ffmpeg_video_args_fast(
            &snap,
            &settings,
            &[true],
            Path::new("C:/tmp/out_nv.mp4"),
            nv_caps,
        );
        let nv_joined = nv_args.join(" ");
        assert!(nv_joined.contains("-c:v h264_nvenc"));
        assert!(nv_joined.contains("-profile:v main"));
        assert!(nv_joined.contains("-rc vbr"));

        // 3. Signature changes whenever any export setting changes (invalidating stale pre-render).
        let sig_a = compute_video_export_signature(&snap, &settings);
        let mut settings_b = settings.clone();
        settings_b.bitrate_mode = ExportBitrateMode::Higher;
        let sig_b = compute_video_export_signature(&snap, &settings_b);
        assert_ne!(sig_a, sig_b);
        assert_eq!(encoder_target_bitrate_kbps(&settings).0, 9_600);

        // 4. Real FFmpeg + ffprobe E2E verifying CapCut 10.1 exact output stream parity:
        //    `h264` Main L4.0, `1080x1920`, `yuv420p`, `tv/bt709`, `30/1 fps`, `aac` LC `44100 Hz` stereo!
        if hidden_command("ffmpeg").arg("-version").output().is_err()
            || hidden_command("ffprobe").arg("-version").output().is_err()
        {
            return;
        }
        let tmp_dir = std::env::temp_dir().join(format!(
            "alur_fast_export_parity_e2e_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let src_mp4 = tmp_dir.join("src_1080x1920.mp4");
        let gen_src = hidden_command("ffmpeg")
            .args([
                "-y",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=1080x1920:r=30:d=1.0",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:sample_rate=44100:duration=1.0",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-shortest",
            ])
            .arg(&src_mp4)
            .output()
            .expect("generate 1080x1920 source");
        assert!(gen_src.status.success());

        let mut real_snap = snap;
        real_snap.clips[0].path = src_mp4;
        real_snap.clips[0].duration_secs = 1.0;
        real_snap.total_duration_secs = 1.0;
        let out_mp4 = tmp_dir.join("out_capcut_parity.mp4");
        let args = build_ffmpeg_video_args_fast(
            &real_snap,
            &settings,
            &[true],
            &out_mp4,
            ExportHwCapabilities::default(),
        );
        let enc = hidden_command("ffmpeg")
            .args(&args)
            .output()
            .expect("run fast export e2e");
        assert!(
            enc.status.success(),
            "fast export failed: {}",
            String::from_utf8_lossy(&enc.stderr)
        );

        let probe = hidden_command("ffprobe")
            .args([
                "-v",
                "error",
                "-show_entries",
                "stream=codec_type,codec_name,profile,level,width,height,pix_fmt,color_range,color_space,color_primaries,color_transfer,r_frame_rate,sample_rate,channels",
                "-of",
                "compact=p=0",
            ])
            .arg(&out_mp4)
            .output()
            .expect("ffprobe fast export");
        assert!(probe.status.success());
        let pout = String::from_utf8_lossy(&probe.stdout);
        assert!(pout.contains("codec_name=h264"), "missing h264: {pout}");
        assert!(pout.contains("profile=Main"), "expected Main profile: {pout}");
        assert!(pout.contains("level=40"), "expected Level 4.0: {pout}");
        assert!(pout.contains("width=1080|height=1920"), "expected 1080x1920: {pout}");
        assert!(pout.contains("pix_fmt=yuv420p"), "expected yuv420p: {pout}");
        assert!(pout.contains("color_range=tv"), "expected tv range: {pout}");
        assert!(pout.contains("color_space=bt709"), "expected bt709: {pout}");
        assert!(pout.contains("r_frame_rate=30/1"), "expected 30/1 fps: {pout}");
        assert!(pout.contains("codec_name=aac"), "expected aac audio: {pout}");
        assert!(pout.contains("profile=LC"), "expected AAC-LC: {pout}");
        assert!(pout.contains("sample_rate=44100"), "expected 44100 Hz audio: {pout}");
        assert!(pout.contains("channels=2"), "expected stereo audio: {pout}");

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn super_extreme_5tier_export_smart_copy_concat_and_overlay_e2e() {
        if hidden_command("ffmpeg").arg("-version").output().is_err()
            || hidden_command("ffprobe").arg("-version").output().is_err()
        {
            return;
        }
        let tmp_dir = std::env::temp_dir().join(format!(
            "alur_5tier_extreme_export_e2e_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();

        // Synthesize a realistic 1.0s 1080x1920 30fps h264 Main L4.0 tv/bt709 + AAC 44100 Hz stereo clip.
        let src_mp4 = tmp_dir.join("src_clip.mp4");
        let gen_src = hidden_command("ffmpeg")
            .args([
                "-y",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=1080x1920:r=30:d=1.0",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:sample_rate=44100:duration=1.0",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-profile:v",
                "main",
                "-level:v",
                "4.0",
                "-x264-params",
                "cabac=1:deblock=1,0:aq-mode=1:bframes=0:keyint=60:scenecut=0",
                "-pix_fmt",
                "yuv420p",
                "-color_range",
                "tv",
                "-colorspace",
                "bt709",
                "-color_primaries",
                "bt709",
                "-color_trc",
                "bt709",
                "-c:a",
                "aac",
                "-b:a",
                "192k",
                "-ar",
                "44100",
                "-ac",
                "2",
                "-shortest",
            ])
            .arg(&src_mp4)
            .output()
            .expect("generate synthetic 1080x1920 clip");
        assert!(
            gen_src.status.success(),
            "failed creating synthetic clip: {}",
            String::from_utf8_lossy(&gen_src.stderr)
        );

        // 0. Verify cached source media prober parses video & audio streams accurately.
        let info = probe_source_media_cached(&src_mp4).expect("probe synthetic clip");
        assert!(info.has_video && info.has_audio);
        assert_eq!(info.v_codec, "h264");
        assert_eq!((info.v_width, info.v_height), (1080, 1920));
        assert_eq!(info.v_pix_fmt, "yuv420p");
        assert_eq!(info.v_color_range, "tv");
        assert_eq!(info.v_color_space, "bt709");
        assert!((info.v_fps - 30.0).abs() < 0.05);
        assert_eq!(info.a_codec, "aac");
        assert_eq!(info.a_channels, 2);
        assert_eq!(info.a_sample_rate, 44_100);
        // Second call hits cache identically.
        assert_eq!(probe_source_media_cached(&src_mp4).as_ref(), Some(&info));

        let verify_decode_clean = |path: &Path| {
            let chk = hidden_command("ffmpeg")
                .args(["-v", "error", "-i"])
                .arg(path)
                .args(["-f", "null", "-"])
                .output()
                .expect("verify decode");
            assert!(
                chk.status.success() && chk.stderr.is_empty(),
                "decode errors on {}: {}",
                path.display(),
                String::from_utf8_lossy(&chk.stderr)
            );
        };
        let probe_compact = |path: &Path| -> String {
            let p = hidden_command("ffprobe")
                .args([
                    "-v",
                    "error",
                    "-show_entries",
                    "format=duration:stream=codec_type,codec_name,profile,level,width,height,pix_fmt,color_range,color_space,r_frame_rate,sample_rate,channels",
                    "-of",
                    "compact=p=0",
                ])
                .arg(path)
                .output()
                .expect("ffprobe output");
            assert!(p.status.success());
            String::from_utf8_lossy(&p.stdout).into_owned()
        };

        let make_clip = |start: f64, dur: f64| ExportClipItem {
            path: src_mp4.clone(),
            kind: MediaAssetKind::Video,
            track_index: 0,
            start_secs: start,
            trim_in_secs: 0.0,
            duration_secs: dur,
            volume_linear: 1.0,
            include_video: true,
            include_audio: true,
            transform: VideoTransform::default(),
            mirror_h: false,
            source_w: 1080,
            source_h: 1920,
        };

        let mut settings = ExportSettings::default();
        settings.resolution = ExportResolution::P1080;
        settings.bitrate_mode = ExportBitrateMode::Recommended;
        settings.codec = ExportVideoCodec::H264;
        settings.format = ExportVideoFormat::Mp4;
        settings.frame_rate = ExportFrameRate::Fps30;

        // 1. Tier 1 (`SmartFullCopy`): 2-clip sequential untouched timeline -> `-c copy` + RAII concat cleanup.
        let snap_t1 = ExportTimelineSnapshot {
            clips: vec![make_clip(0.0, 1.0), make_clip(1.0, 1.0)],
            clip_basic_fx: vec![ExportClipBasicFx::default(), ExportClipBasicFx::default()],
            total_duration_secs: 2.0,
            canvas_aspect_ratio: 9.0 / 16.0,
        };
        let out_t1 = tmp_dir.join("tier1_smart_full_copy.mp4");
        let plan_t1 = build_video_export_plan_fast(
            &snap_t1,
            &settings,
            &[true, true],
            &out_t1,
            ExportHwCapabilities::default(),
            true,
        );
        assert_eq!(plan_t1.tier, ExportSpeedTier::SmartFullCopy);
        let t1_joined = plan_t1.args.join(" ");
        assert!(t1_joined.contains("-c copy"), "Tier 1 must use -c copy: {t1_joined}");
        assert!(!t1_joined.contains("-filter_complex"), "Tier 1 must skip filter_complex");
        // Extract temp concat manifest path to verify RAII cleanup after drop.
        let concat_path = plan_t1
            .args
            .windows(2)
            .find(|w| w[0] == "-i")
            .map(|w| PathBuf::from(&w[1]))
            .expect("Tier 1 multi-clip concat path");
        assert!(concat_path.is_file(), "temp concat file must exist while plan is alive");
        let enc_t1 = hidden_command("ffmpeg")
            .args(&plan_t1.args)
            .output()
            .expect("run Tier 1 ffmpeg");
        assert!(
            enc_t1.status.success(),
            "Tier 1 failed: {}",
            String::from_utf8_lossy(&enc_t1.stderr)
        );
        drop(plan_t1);
        assert!(!concat_path.exists(), "temp concat file must be deleted on plan drop");
        verify_decode_clean(&out_t1);
        let p_t1 = probe_compact(&out_t1);
        assert!(p_t1.contains("codec_name=h264"), "{p_t1}");
        assert!(p_t1.contains("width=1080|height=1920"), "{p_t1}");
        assert!(p_t1.contains("color_range=tv"), "{p_t1}");
        assert!(p_t1.contains("color_space=bt709"), "{p_t1}");
        assert!(p_t1.contains("codec_name=aac"), "{p_t1}");
        assert!(p_t1.contains("sample_rate=44100"), "{p_t1}");

        // 2. Tier 2 (`SmartVideoCopy`): 2-clip untouched video + edited audio (`volume = 0.5`).
        let mut snap_t2 = snap_t1.clone();
        snap_t2.clips[0].volume_linear = 0.5;
        let out_t2 = tmp_dir.join("tier2_smart_video_copy.mp4");
        let plan_t2 = build_video_export_plan_fast(
            &snap_t2,
            &settings,
            &[true, true],
            &out_t2,
            ExportHwCapabilities::default(),
            true,
        );
        assert_eq!(plan_t2.tier, ExportSpeedTier::SmartVideoCopy);
        let t2_joined = plan_t2.args.join(" ");
        assert!(t2_joined.contains("-c:v copy"), "Tier 2 must stream-copy video: {t2_joined}");
        assert!(t2_joined.contains("-vn"), "Tier 2 must skip video decode on audio inputs: {t2_joined}");
        assert!(t2_joined.contains("-c:a aac"), "Tier 2 must re-encode audio to AAC: {t2_joined}");
        let enc_t2 = hidden_command("ffmpeg")
            .args(&plan_t2.args)
            .output()
            .expect("run Tier 2 ffmpeg");
        assert!(
            enc_t2.status.success(),
            "Tier 2 failed: {}",
            String::from_utf8_lossy(&enc_t2.stderr)
        );
        drop(plan_t2);
        verify_decode_clean(&out_t2);
        let p_t2 = probe_compact(&out_t2);
        assert!(p_t2.contains("codec_name=h264") && p_t2.contains("width=1080|height=1920"), "{p_t2}");
        assert!(p_t2.contains("codec_name=aac") && p_t2.contains("sample_rate=44100"), "{p_t2}");

        // 3. Tier 3 (`DirectConcatReencode`): 2-clip edited (mirror_h + trim_in) -> zero overlay/color/no-op scale!
        let mut snap_t3 = snap_t1.clone();
        snap_t3.clips[0].mirror_h = true;
        snap_t3.clips[1].trim_in_secs = 0.2;
        snap_t3.clips[1].duration_secs = 0.8;
        snap_t3.total_duration_secs = 1.8;
        let out_t3 = tmp_dir.join("tier3_direct_concat.mp4");
        let plan_t3 = build_video_export_plan_fast(
            &snap_t3,
            &settings,
            &[true, true],
            &out_t3,
            ExportHwCapabilities::default(),
            true,
        );
        assert_eq!(plan_t3.tier, ExportSpeedTier::DirectConcatReencode);
        let t3_joined = plan_t3.args.join(" ");
        assert!(t3_joined.contains("-filter_threads 0 -filter_complex_threads 0"), "{t3_joined}");
        assert!(t3_joined.contains("concat=n=2:v=1:a=0"), "{t3_joined}");
        assert!(t3_joined.contains("concat=n=2:v=0:a=1"), "{t3_joined}");
        assert!(!t3_joined.contains("overlay="), "Tier 3 must eliminate CPU overlay: {t3_joined}");
        assert!(!t3_joined.contains("color=c=black"), "Tier 3 must eliminate lavfi color: {t3_joined}");
        assert!(!t3_joined.contains("scale=1080:1920"), "Tier 3 must skip no-op scale: {t3_joined}");
        assert!(
            !t3_joined.contains("scale=out_color_matrix=bt709"),
            "Tier 3 must skip redundant swscale on tv/yuv420p video: {t3_joined}"
        );
        let enc_t3 = hidden_command("ffmpeg")
            .args(&plan_t3.args)
            .output()
            .expect("run Tier 3 ffmpeg");
        assert!(
            enc_t3.status.success(),
            "Tier 3 failed: {}",
            String::from_utf8_lossy(&enc_t3.stderr)
        );
        verify_decode_clean(&out_t3);
        let p_t3 = probe_compact(&out_t3);
        assert!(p_t3.contains("codec_name=h264") && p_t3.contains("profile=Main") && p_t3.contains("level=40"), "{p_t3}");
        assert!(p_t3.contains("color_range=tv") && p_t3.contains("color_space=bt709"), "{p_t3}");
        assert!(p_t3.contains("codec_name=aac") && p_t3.contains("sample_rate=44100"), "{p_t3}");

        // 4. Tier 4 (`OptimizedGeneralGraph`): overlapping PiP track -> multi-threaded bilinear + no swscale!
        let mut pip_clip = make_clip(0.0, 1.0);
        pip_clip.track_index = 1;
        pip_clip.transform.scale_x = 50.0;
        pip_clip.transform.scale_y = 50.0;
        let snap_t4 = ExportTimelineSnapshot {
            clips: vec![make_clip(0.0, 1.0), pip_clip],
            clip_basic_fx: vec![ExportClipBasicFx::default(), ExportClipBasicFx::default()],
            total_duration_secs: 1.0,
            canvas_aspect_ratio: 9.0 / 16.0,
        };
        let out_t4 = tmp_dir.join("tier4_optimized_general.mp4");
        let plan_t4 = build_video_export_plan_fast(
            &snap_t4,
            &settings,
            &[true, false],
            &out_t4,
            ExportHwCapabilities::default(),
            true,
        );
        assert_eq!(plan_t4.tier, ExportSpeedTier::OptimizedGeneralGraph);
        let t4_joined = plan_t4.args.join(" ");
        assert!(t4_joined.contains("-filter_threads 0 -filter_complex_threads 0"), "{t4_joined}");
        assert!(t4_joined.contains("overlay="), "{t4_joined}");
        assert!(t4_joined.contains("flags=bilinear"), "{t4_joined}");
        assert!(!t4_joined.contains("flags=lanczos"), "{t4_joined}");
        assert!(!t4_joined.contains("scale=out_color_matrix=bt709"), "{t4_joined}");
        let enc_t4 = hidden_command("ffmpeg")
            .args(&plan_t4.args)
            .output()
            .expect("run Tier 4 ffmpeg");
        assert!(
            enc_t4.status.success(),
            "Tier 4 failed: {}",
            String::from_utf8_lossy(&enc_t4.stderr)
        );
        verify_decode_clean(&out_t4);
        let p_t4 = probe_compact(&out_t4);
        assert!(p_t4.contains("codec_name=h264") && p_t4.contains("profile=Main") && p_t4.contains("level=40"), "{p_t4}");
        assert!(p_t4.contains("color_range=tv") && p_t4.contains("color_space=bt709"), "{p_t4}");

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn super_extreme_zero_encode_9_16_smart_crop_saliency_uv_and_real_mp4_e2e() {
        let ar_16_9 = 16.0_f32 / 9.0;

        // 1. Uniform / dark frame locks cleanly to dead-center (0.5, 0.5).
        let dark = vec![0_u8; 320 * 180 * 4];
        assert_eq!(analyze_smart_crop_focus_norm(&dark, 320, 180, ar_16_9), (0.5, 0.5));

        // 2. Pure-Rust saliency analyzer tracks a clear right-side subject and left-side subject.
        let make_subject_frame = |cx_px: usize| -> Vec<u8> {
            let (w, h) = (320_usize, 180_usize);
            let mut buf = vec![24_u8; w * h * 4];
            for y in 30..130 {
                for x in cx_px.saturating_sub(24)..(cx_px + 24).min(w) {
                    let i = (y * w + x) * 4;
                    // Alternating high-contrast warm skin-tone pattern representing a clear subject.
                    let bright = ((x + y) % 2 == 0) as u8;
                    buf[i] = if bright == 1 { 215 } else { 150 };
                    buf[i + 1] = if bright == 1 { 155 } else { 95 };
                    buf[i + 2] = if bright == 1 { 115 } else { 65 };
                    buf[i + 3] = 255;
                }
            }
            buf
        };
        let (fx_right, _) = analyze_smart_crop_focus_norm(&make_subject_frame(250), 320, 180, ar_16_9);
        assert!(fx_right > 0.62, "expected right-shifted focus, got {fx_right}");
        let (fx_left, _) = analyze_smart_crop_focus_norm(&make_subject_frame(70), 320, 180, ar_16_9);
        assert!(fx_left < 0.38, "expected left-shifted focus, got {fx_left}");

        // 3. Exact GPU UV 9:16 crop geometry for landscape and ultra-tall videos.
        let expected_w = (9.0_f32 / 16.0) / ar_16_9;
        let uv_center = compute_smart_crop_9_16_uv(ar_16_9, 0.5, 0.5);
        assert!((uv_center.width() - expected_w).abs() < 1e-4);
        assert!((uv_center.center().x - 0.5).abs() < 1e-4);
        assert_eq!(uv_center.min.y, 0.0);
        assert_eq!(uv_center.max.y, 1.0);

        let uv_clamped_right = compute_smart_crop_9_16_uv(ar_16_9, 0.99, 0.5);
        assert!((uv_clamped_right.max.x - 1.0).abs() < 1e-4);
        assert!((uv_clamped_right.width() - expected_w).abs() < 1e-4);

        let uv_tall = compute_smart_crop_9_16_uv(0.4, 0.5, 0.5);
        assert_eq!(uv_tall.min.x, 0.0);
        assert_eq!(uv_tall.max.x, 1.0);
        assert!((uv_tall.height() - (0.4 / (9.0 / 16.0))).abs() < 1e-4);

        // 4. Real 1920x1080 MP4 E2E: finishes in < 1s with zero temp re-encoded MP4!
        if hidden_command("ffmpeg").arg("-version").output().is_err() {
            return;
        }
        let tmp_dir = std::env::temp_dir().join(format!(
            "alur_sc916_e2e_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let src_mp4 = tmp_dir.join("landscape_1080p.mp4");
        let gen_sample = hidden_command("ffmpeg")
            .args([
                "-y",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=1920x1080:r=30:d=2.0",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-pix_fmt",
                "yuv420p",
            ])
            .arg(&src_mp4)
            .output()
            .expect("generate 1920x1080 sample");
        assert!(gen_sample.status.success());

        let ctx = egui::Context::default();
        let mut fs = ExportFinishShareState::default();
        let t0 = Instant::now();
        fs.ensure_smart_crop_started(&src_mp4, ar_16_9, 2.0, ctx.clone());
        let deadline = Instant::now() + Duration::from_secs(5);
        while !fs.smart_crop_finished && Instant::now() < deadline {
            fs.poll_smart_crop(&ctx);
            std::thread::sleep(Duration::from_millis(5));
        }
        let elapsed = t0.elapsed();
        assert!(fs.smart_crop_finished, "zero-encode Smart Crop must finish immediately");
        assert_eq!(fs.smart_crop_progress_pct, 100);
        assert_eq!(
            fs.smart_crop_path.as_deref(),
            Some(src_mp4.as_path()),
            "zero-encode Smart Crop must play source directly without temp MP4 re-encode"
        );
        assert!(fs.smart_crop_texture.is_some(), "poster frame must be decoded");
        assert!(
            elapsed < Duration::from_secs(2),
            "zero-encode Smart Crop should finish in ~50ms, took {elapsed:?}"
        );

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
