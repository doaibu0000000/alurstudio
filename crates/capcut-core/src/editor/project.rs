/// Project configuration details rendered in the `Details` inspector (`ProjectConfigView.qml`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectDetails {
    pub name: String,
    pub projects_root: String,
    pub imported_media: String,
    pub arrange_layers: bool,
    pub proxy_enabled: bool,
    pub aspect_ratio: String,
    pub resolution: String,
    /// Custom canvas width in pixels (`ProjectConfigDialog.qml`: `64..=4096`, even, default `1920`).
    pub custom_width: u32,
    /// Custom canvas height in pixels (`ProjectConfigDialog.qml`: `64..=4096`, even, default `1080`).
    pub custom_height: u32,
    pub frame_rate: String,
    pub color_space: String,
}

impl ProjectDetails {
    /// CapCut 10.0 `ProjectAttrConfigSubView.qml:14` minimum custom canvas edge (`64px`).
    pub const CUSTOM_RATIO_MIN: u32 = 64;
    /// CapCut 10.0 `ProjectConfigDialog.qml:19` + `VECreator.dll:0x181f91d10` default maximum edge (`4096px`).
    pub const CUSTOM_RATIO_MAX: u32 = 4096;
    /// CapCut 10.0 `VECreator.dll:0x1852035c0` default custom canvas width (`0x780 = 1920`).
    pub const DEFAULT_CUSTOM_WIDTH: u32 = 1920;
    /// CapCut 10.0 `VECreator.dll:0x1852035c0` default custom canvas height (`0x438 = 1080`).
    pub const DEFAULT_CUSTOM_HEIGHT: u32 = 1080;

    /// Creates a new default project matching CapCut's auto-generated `MMDD` draft metadata.
    #[must_use]
    pub fn new_draft(name: impl Into<String>, projects_root: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            projects_root: projects_root.into(),
            imported_media: "Stay in original location".to_owned(),
            arrange_layers: true,
            proxy_enabled: false,
            aspect_ratio: "Original".to_owned(),
            resolution: "Adapted".to_owned(),
            custom_width: Self::DEFAULT_CUSTOM_WIDTH,
            custom_height: Self::DEFAULT_CUSTOM_HEIGHT,
            frame_rate: "30.00fps".to_owned(),
            color_space: "Rec.709 SDR".to_owned(),
        }
    }

    /// Full draft folder path shown in the `Path:` row of `Details`.
    #[must_use]
    pub fn full_path(&self) -> String {
        let root = self.projects_root.trim_end_matches(['/', '\\']);
        format!("{root}/{}", self.name)
    }

    /// Display label for the `Resolution:` row in `ProjectConfigView.qml` (`"Adapted"` or `"1920x1080"`
    /// when `Resolution` is set to `"Custom"`).
    #[must_use]
    pub fn resolution_display_label(&self) -> String {
        if self.resolution == "Custom"
            || matches!(self.aspect_ratio.as_str(), "Custom" | "Customized")
        {
            let w = self
                .custom_width
                .clamp(Self::CUSTOM_RATIO_MIN, Self::CUSTOM_RATIO_MAX);
            let h = self
                .custom_height
                .clamp(Self::CUSTOM_RATIO_MIN, Self::CUSTOM_RATIO_MAX);
            format!("{w}x{h}")
        } else {
            self.resolution.clone()
        }
    }

    /// Explicit composition canvas dimensions `(width, height)` for a non-Original CapCut
    /// `RatioSelectMenu.qml` aspect ratio preset or `Custom` resolution (`None` for `"Original"` / `"Adapted"`).
    #[must_use]
    pub fn aspect_ratio_dimensions(&self) -> Option<(u32, u32)> {
        if self.resolution == "Custom"
            || matches!(self.aspect_ratio.as_str(), "Custom" | "Customized")
        {
            let w = self
                .custom_width
                .clamp(Self::CUSTOM_RATIO_MIN, Self::CUSTOM_RATIO_MAX);
            let h = self
                .custom_height
                .clamp(Self::CUSTOM_RATIO_MIN, Self::CUSTOM_RATIO_MAX);
            return Some((w, h));
        }
        match self.aspect_ratio.as_str() {
            "16:9" => Some((1920, 1080)),
            "4:3" => Some((1440, 1080)),
            "2.35:1" => Some((1920, 818)),
            "2:1" => Some((1920, 960)),
            "1.85:1" => Some((1920, 1038)),
            "9:16" => Some((1080, 1920)),
            "3:4" => Some((1080, 1440)),
            "5.8-inch" => Some((1124, 2436)),
            "1:1" => Some((1080, 1080)),
            _ => None,
        }
    }

    #[must_use]
    pub const fn arrange_layers_label(&self) -> &'static str {
        if self.arrange_layers {
            "Turned on"
        } else {
            "Turned off"
        }
    }

    #[must_use]
    pub const fn proxy_label(&self) -> &'static str {
        if self.proxy_enabled {
            "Turned on"
        } else {
            "Turned off"
        }
    }
}

/// Kind of imported local media asset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MediaAssetKind {
    Video,
    Photo,
    Audio,
}

impl MediaAssetKind {
    /// Classifies a media file by its lowercase extension (without leading dot),
    /// aligned with CapCut 10.1 (`videoeditor.dll` `lvve::supported{Image,Audio,Video}Suffix`).
    #[must_use]
    pub fn from_extension(ext: &str) -> Self {
        match ext.to_ascii_lowercase().as_str() {
            "png" | "jpg" | "jpeg" | "webp" | "bmp" | "gif" | "tif" | "tiff" | "heif" | "heic"
            | "hif" | "jfif" | "ico" | "avif" | "jxl" | "psd" | "cr2" | "cr3" | "arw" | "raf"
            | "nef" | "rw2" | "dng" => Self::Photo,
            "mp3" | "wav" | "aac" | "flac" | "m4a" | "ogg" | "wma" | "ac3" | "opus" | "spx"
            | "aif" | "aiff" | "aifc" => Self::Audio,
            _ => Self::Video,
        }
    }

    /// CapCut Player header label when previewing an item from the Media bin
    /// (`Player.qml` + `VECreator.dll`: `"Previewing — video"`, `"Previewing — Image"`, `"Previewing — Audio"`).
    #[must_use]
    pub const fn preview_header_label(self) -> &'static str {
        match self {
            Self::Video => "Previewing — video",
            Self::Photo => "Previewing — Image",
            Self::Audio => "Previewing — Audio",
        }
    }
}

/// Metadata for an imported local media item displayed in the Media bin & Player preview.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportedMediaAsset {
    pub id: u64,
    pub path: String,
    pub file_name: String,
    pub kind: MediaAssetKind,
    pub duration_secs: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f32,
    /// Source file OS creation timestamp (Unix ms, falling back to modified time or `0`)
    /// matching CapCut 10.0 `Time created` (`pc_create_time`, `VECreator.dll` `0x18206f6b5`).
    pub created_at_unix_ms: i64,
}

impl ImportedMediaAsset {
    /// Formats duration as CapCut's card badge (`MM:SS`, or `H:MM:SS` if >= 1 hour).
    #[must_use]
    pub fn format_card_duration(&self) -> String {
        let total = self.duration_secs.max(0.0).round() as u64;
        let hrs = total / 3600;
        let mins = (total % 3600) / 60;
        let secs = total % 60;
        if hrs > 0 {
            format!("{hrs}:{mins:02}:{secs:02}")
        } else {
            format!("{mins:02}:{secs:02}")
        }
    }

    /// Formats a timestamp as CapCut's `HH:MM:SS:FF` player timecode.
    #[must_use]
    pub fn format_timecode(secs: f64, fps: f32) -> String {
        let rate = if fps.is_finite() && fps >= 1.0 {
            fps.round() as u64
        } else {
            30
        };
        let total_frames = (secs.max(0.0) * (rate as f64)).floor() as u64;
        let frames = total_frames % rate;
        let total_secs = total_frames / rate;
        let hrs = total_secs / 3600;
        let mins = (total_secs % 3600) / 60;
        let s = total_secs % 60;
        format!("{hrs:02}:{mins:02}:{s:02}:{frames:02}")
    }
}

/// CapCut 10.0 `SegmentTransformViewModel::initScaleSliderInfo` (`VECreator.dll` `0x1839ee820`)
/// and `SegmentTransformView.qml` exact Transform control limits.
pub const TRANSFORM_SCALE_SLIDER_MIN: f32 = 1.0;
pub const TRANSFORM_SCALE_SLIDER_MAX: f32 = 500.0;
pub const TRANSFORM_SCALE_EDIT_MIN: f32 = 1.0;
pub const TRANSFORM_SCALE_EDIT_MAX: f32 = 9999.0;
pub const TRANSFORM_POS_MIN: f32 = -9999.0;
pub const TRANSFORM_POS_MAX: f32 = 9999.0;
pub const TRANSFORM_ROTATE_MIN: f32 = -9999.0;
pub const TRANSFORM_ROTATE_MAX: f32 = 9999.0;
/// `VERotatingDial.qml:30-31` (`min_ratation: -9720`, `max_ratation: 9720`).
pub const TRANSFORM_ROTATE_DIAL_MIN: f32 = -9720.0;
pub const TRANSFORM_ROTATE_DIAL_MAX: f32 = 9720.0;
/// `SegmentTransformView.qml` & `VECreator.dll` `0x1839efba0` toast key `pc_expand_maximum_scale_toast`.
pub const TRANSFORM_MAX_SCALE_TOAST: &str = "Maximum scale reached";

/// Video clip spatial transform properties (`SegmentTransformView.qml`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VideoTransform {
    pub scale_x: f32,
    pub scale_y: f32,
    pub uniform_scale: bool,
    pub pos_x: f32,
    pub pos_y: f32,
    pub rotate_deg: f32,
}

impl Default for VideoTransform {
    fn default() -> Self {
        Self {
            scale_x: 100.0,
            scale_y: 100.0,
            uniform_scale: true,
            pos_x: 0.0,
            pos_y: 0.0,
            rotate_deg: 0.0,
        }
    }
}

impl VideoTransform {
    /// Restores default identity transform (`100%`, `0`, `0`, `0.00°`).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Effective horizontal and vertical scale percentages respecting `uniform_scale`.
    #[must_use]
    pub const fn effective_scales(&self) -> (f32, f32) {
        if self.uniform_scale {
            (self.scale_x, self.scale_x)
        } else {
            (self.scale_x, self.scale_y)
        }
    }
}

/// CapCut 10.0 `SettingEnum::SegmentAlignment` (`SegmentTransformView.qml:313-505` +
/// `VECreator.dll` `0x1835ddd30` jump table `0..=7`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SegmentAlignment {
    Left = 0,
    HorizontalCenter = 1,
    Right = 2,
    Top = 3,
    VerticalCenter = 4,
    Bottom = 5,
    DistributeHorizontally = 6,
    DistributeVertically = 7,
}

impl SegmentAlignment {
    pub const ALL: [Self; 8] = [
        Self::Left,
        Self::HorizontalCenter,
        Self::Right,
        Self::Top,
        Self::VerticalCenter,
        Self::Bottom,
        Self::DistributeHorizontally,
        Self::DistributeVertically,
    ];

    #[must_use]
    pub const fn code(self) -> u8 {
        self as u8
    }

    #[must_use]
    pub const fn is_distribution(self) -> bool {
        matches!(self, Self::DistributeHorizontally | Self::DistributeVertically)
    }

    /// Exact CapCut 10.0 `en.po` hover tooltip string (`SegmentTransformView.qml:350-496`).
    #[must_use]
    pub const fn tooltip(self) -> &'static str {
        match self {
            Self::Left => "Align left",
            Self::HorizontalCenter => "Align center",
            Self::Right => "Align right",
            Self::Top => "Align top",
            Self::VerticalCenter => "Align middle",
            Self::Bottom => "Align bottom",
            Self::DistributeHorizontally => "Distribute horizontally",
            Self::DistributeVertically => "Distribute vertically",
        }
    }
}

/// CapCut 10.0 `Video > Basic > Blend` compositing modes (`Resources/MixMode/MixMode.json`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VideoBlendMode {
    #[default]
    Default,
    Screen,
    Darken,
    Brighten,
    Overlay,
    HardLight,
    SoftLight,
    LinearBurn,
    ColorBurn,
    ColorDodge,
    Multiply,
}

impl VideoBlendMode {
    /// Ordered list matching CapCut 10.0 `Blend > Mode` dropdown UI.
    pub const ALL: [Self; 11] = [
        Self::Default,
        Self::Brighten,
        Self::Screen,
        Self::Darken,
        Self::Overlay,
        Self::HardLight,
        Self::SoftLight,
        Self::ColorBurn,
        Self::LinearBurn,
        Self::ColorDodge,
        Self::Multiply,
    ];

    /// Exact English display label from CapCut 10.0 `en.po` / `MixMode.json`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::Screen => "Screen",
            Self::Darken => "Darken",
            Self::Brighten => "Brighten",
            Self::Overlay => "Overlay",
            Self::HardLight => "Hard light",
            Self::SoftLight => "Soft light",
            Self::LinearBurn => "Linear burn",
            Self::ColorBurn => "Color burn",
            Self::ColorDodge => "Color dodge",
            Self::Multiply => "Multiply",
        }
    }

    /// FFmpeg `blend` filter mode name (`None` for `Default` or `LinearBurn` which uses `all_expr`).
    #[must_use]
    pub const fn ffmpeg_blend_mode(self) -> Option<&'static str> {
        match self {
            Self::Default | Self::LinearBurn => None,
            Self::Screen => Some("screen"),
            Self::Darken => Some("darken"),
            Self::Brighten => Some("lighten"),
            Self::Overlay => Some("overlay"),
            Self::HardLight => Some("hardlight"),
            Self::SoftLight => Some("softlight"),
            Self::ColorBurn => Some("burn"),
            Self::ColorDodge => Some("dodge"),
            Self::Multiply => Some("multiply"),
        }
    }

    /// Evaluates normalized `[0.0, 1.0]` RGB channel blend (`base` = bottom, `src` = top).
    #[must_use]
    pub fn blend_channel(base: f32, src: f32, mode: Self) -> f32 {
        let b = base.clamp(0.0, 1.0);
        let s = src.clamp(0.0, 1.0);
        let out = match mode {
            Self::Default => s,
            Self::Screen => 1.0 - (1.0 - b) * (1.0 - s),
            Self::Darken => b.min(s),
            Self::Brighten => b.max(s),
            Self::Overlay => {
                if b < 0.5 {
                    2.0 * b * s
                } else {
                    1.0 - 2.0 * (1.0 - b) * (1.0 - s)
                }
            }
            Self::HardLight => {
                if s < 0.5 {
                    2.0 * b * s
                } else {
                    1.0 - 2.0 * (1.0 - b) * (1.0 - s)
                }
            }
            Self::SoftLight => {
                if s <= 0.5 {
                    b - (1.0 - 2.0 * s) * b * (1.0 - b)
                } else {
                    let d = if b <= 0.25 {
                        ((16.0 * b - 12.0) * b + 4.0) * b
                    } else {
                        b.sqrt()
                    };
                    b + (2.0 * s - 1.0) * (d - b)
                }
            }
            Self::LinearBurn => (b + s - 1.0).max(0.0),
            Self::ColorBurn => {
                if s <= 0.0 {
                    0.0
                } else {
                    1.0 - ((1.0 - b) / s).min(1.0)
                }
            }
            Self::ColorDodge => {
                if s >= 1.0 {
                    1.0
                } else {
                    (b / (1.0 - s)).min(1.0)
                }
            }
            Self::Multiply => b * s,
        };
        out.clamp(0.0, 1.0)
    }
}

/// CapCut 10.0 `Video > Basic > Blend` settings (`VideoBlendGroupView.qml`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VideoBlendSettings {
    /// Section checkbox (`[✓] Blend`). When `false`, rendering uses `Default` at `100%`.
    pub enabled: bool,
    /// Selected blend mode.
    pub mode: VideoBlendMode,
    /// Opacity percentage (`0.0..=100.0`, default `100.0`).
    pub opacity: f32,
}

impl Default for VideoBlendSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            mode: VideoBlendMode::Default,
            opacity: 100.0,
        }
    }
}

impl VideoBlendSettings {
    /// Returns normalized opacity `0.0..=1.0`, or `1.0` when Blend is unchecked.
    #[must_use]
    pub fn effective_opacity(self) -> f32 {
        if self.enabled {
            (self.opacity / 100.0).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }

    /// Returns active blend mode, or `VideoBlendMode::Default` when Blend is unchecked.
    #[must_use]
    pub const fn effective_mode(self) -> VideoBlendMode {
        if self.enabled {
            self.mode
        } else {
            VideoBlendMode::Default
        }
    }

    /// Returns `true` when settings match CapCut's initial state (`enabled`, `Default`, `100%`).
    #[must_use]
    pub fn is_default(self) -> bool {
        self.enabled && self.mode == VideoBlendMode::Default && (self.opacity - 100.0).abs() < 0.05
    }
}

/// CapCut 10.0 `Video > Basic > Stabilize > Level` preset options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VideoStabilizeLevel {
    #[default]
    Recommended,
    MinimumCut,
    MostStable,
}

impl VideoStabilizeLevel {
    /// Ordered list matching CapCut 10.0 `Stabilize > Level` dropdown UI.
    pub const ALL: [Self; 3] = [Self::Recommended, Self::MinimumCut, Self::MostStable];

    /// Exact English display label in CapCut 10.0 `Stabilize > Level`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Recommended => "Recommended",
            Self::MinimumCut => "Minimum cut",
            Self::MostStable => "Most stable",
        }
    }
}

/// CapCut 10.0 `Video > Basic > Enhance quality > Level` preset options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VideoEnhanceQualityLevel {
    Hd,
    #[default]
    Uhd,
    AiHd,
}

impl VideoEnhanceQualityLevel {
    /// Ordered list matching CapCut 10.0 `Enhance quality > Level` dropdown UI.
    pub const ALL: [Self; 3] = [Self::Hd, Self::Uhd, Self::AiHd];

    /// Exact English display label in CapCut 10.0 `Enhance quality > Level`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Hd => "HD",
            Self::Uhd => "UHD",
            Self::AiHd => "AI HD",
        }
    }
}

/// CapCut 10.0 `Video > Basic > Reduce image noise > Level` preset options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VideoReduceNoiseLevel {
    #[default]
    Weak,
    Strong,
}

impl VideoReduceNoiseLevel {
    /// Ordered list matching CapCut 10.0 `Reduce image noise > Level` dropdown UI.
    pub const ALL: [Self; 2] = [Self::Weak, Self::Strong];

    /// Exact English display label in CapCut 10.0 `Reduce image noise > Level`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Weak => "Weak",
            Self::Strong => "Strong",
        }
    }
}

/// CapCut 10.0 `Video > Basic > Optical flow > Frame rate` preset options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VideoOpticalFlowFps {
    Fps30,
    #[default]
    Fps50,
    Fps60,
}

impl VideoOpticalFlowFps {
    /// Ordered list matching CapCut 10.0 `Optical flow > Frame rate` dropdown UI.
    pub const ALL: [Self; 3] = [Self::Fps30, Self::Fps50, Self::Fps60];

    /// Exact English display label in CapCut 10.0 `Optical flow > Frame rate`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fps30 => "30 fps",
            Self::Fps50 => "50 fps",
            Self::Fps60 => "60 fps",
        }
    }
}

/// Individual CapCut 10.0 Transform & Blend keyframe channels (`VECreator.dll` `KFType*` strings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransformChannel {
    ScaleX,
    ScaleY,
    PosX,
    PosY,
    RotateDeg,
    Opacity,
}

/// Logical keyframe button group in `SegmentTransformView.qml`, `VideoBlendGroupView.qml`,
/// & `VideoBasicSettingSubView.qml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransformKeyframeGroup {
    /// Section header `< ◇ >` (`KFTypeScaleX/Y`, `KFTypePositionX/Y`, `KFTypeRotation`).
    All,
    /// `Scale` row when `Uniform scale` is ON (`KFTypeScaleX` + `KFTypeScaleY`).
    ScaleUniform,
    /// `Scale width` row (`KFTypeScaleX`).
    ScaleX,
    /// `Scale height` row (`KFTypeScaleY`).
    ScaleY,
    /// `Position` row (`KFTypePositionX` + `KFTypePositionY`).
    Position,
    /// `Rotate` row (`KFTypeRotation`).
    Rotate,
    /// `Blend` / `Opacity` row (`KFTypeAlpha`).
    Opacity,
}

impl TransformKeyframeGroup {
    #[must_use]
    pub const fn channels(self) -> &'static [TransformChannel] {
        match self {
            Self::All => &[
                TransformChannel::ScaleX,
                TransformChannel::ScaleY,
                TransformChannel::PosX,
                TransformChannel::PosY,
                TransformChannel::RotateDeg,
            ],
            Self::ScaleUniform => &[TransformChannel::ScaleX, TransformChannel::ScaleY],
            Self::ScaleX => &[TransformChannel::ScaleX],
            Self::ScaleY => &[TransformChannel::ScaleY],
            Self::Position => &[TransformChannel::PosX, TransformChannel::PosY],
            Self::Rotate => &[TransformChannel::RotateDeg],
            Self::Opacity => &[TransformChannel::Opacity],
        }
    }
}

/// Single keyframe point stored in clip-local seconds (`0.0..=clip.duration_secs()`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScalarKeyframe {
    pub offset_secs: f64,
    pub value: f32,
}

/// Time-matching tolerance (~0.6 frame at 30fps) for keyframe hit/replace/jump queries.
pub const KEYFRAME_TIME_EPS_SECS: f64 = 0.02;

/// Per-clip Transform & Blend keyframe tracks (`KFTypeScaleX`, `KFTypeScaleY`, `KFTypePositionX`,
/// `KFTypePositionY`, `KFTypeRotation`, `KFTypeAlpha`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TransformKeyframes {
    pub scale_x: Vec<ScalarKeyframe>,
    pub scale_y: Vec<ScalarKeyframe>,
    pub pos_x: Vec<ScalarKeyframe>,
    pub pos_y: Vec<ScalarKeyframe>,
    pub rotate_deg: Vec<ScalarKeyframe>,
    pub opacity: Vec<ScalarKeyframe>,
}

impl TransformKeyframes {
    #[must_use]
    pub fn channel(&self, ch: TransformChannel) -> &[ScalarKeyframe] {
        match ch {
            TransformChannel::ScaleX => &self.scale_x,
            TransformChannel::ScaleY => &self.scale_y,
            TransformChannel::PosX => &self.pos_x,
            TransformChannel::PosY => &self.pos_y,
            TransformChannel::RotateDeg => &self.rotate_deg,
            TransformChannel::Opacity => &self.opacity,
        }
    }

    pub fn channel_mut(&mut self, ch: TransformChannel) -> &mut Vec<ScalarKeyframe> {
        match ch {
            TransformChannel::ScaleX => &mut self.scale_x,
            TransformChannel::ScaleY => &mut self.scale_y,
            TransformChannel::PosX => &mut self.pos_x,
            TransformChannel::PosY => &mut self.pos_y,
            TransformChannel::RotateDeg => &mut self.rotate_deg,
            TransformChannel::Opacity => &mut self.opacity,
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.scale_x.is_empty()
            && self.scale_y.is_empty()
            && self.pos_x.is_empty()
            && self.pos_y.is_empty()
            && self.rotate_deg.is_empty()
            && self.opacity.is_empty()
    }

    pub fn clear_all(&mut self) {
        self.scale_x.clear();
        self.scale_y.clear();
        self.pos_x.clear();
        self.pos_y.clear();
        self.rotate_deg.clear();
        self.opacity.clear();
    }

    fn eval_channel(keys: &[ScalarKeyframe], base: f32, offset_secs: f64) -> f32 {
        let Some(first) = keys.first() else {
            return base;
        };
        if keys.len() == 1 || offset_secs <= first.offset_secs {
            return first.value;
        }
        let last = keys[keys.len() - 1];
        if offset_secs >= last.offset_secs {
            return last.value;
        }
        for pair in keys.windows(2) {
            let a = pair[0];
            let b = pair[1];
            if offset_secs >= a.offset_secs && offset_secs <= b.offset_secs {
                let span = (b.offset_secs - a.offset_secs).max(1e-9);
                let t = ((offset_secs - a.offset_secs) / span).clamp(0.0, 1.0) as f32;
                return a.value + (b.value - a.value) * t;
            }
        }
        last.value
    }

    /// Evaluates the clip's effective `VideoTransform` at clip-local `offset_secs`.
    #[must_use]
    pub fn evaluate_transform(&self, base: VideoTransform, offset_secs: f64) -> VideoTransform {
        let scale_x = Self::eval_channel(&self.scale_x, base.scale_x, offset_secs);
        let scale_y = if base.uniform_scale && self.scale_y.is_empty() {
            scale_x
        } else {
            Self::eval_channel(&self.scale_y, base.scale_y, offset_secs)
        };
        VideoTransform {
            scale_x,
            scale_y,
            uniform_scale: base.uniform_scale,
            pos_x: Self::eval_channel(&self.pos_x, base.pos_x, offset_secs),
            pos_y: Self::eval_channel(&self.pos_y, base.pos_y, offset_secs),
            rotate_deg: Self::eval_channel(&self.rotate_deg, base.rotate_deg, offset_secs),
        }
    }

    /// Evaluates animated opacity percentage (`0.0..=100.0`) at `offset_secs`.
    #[must_use]
    pub fn evaluate_opacity(&self, base_opacity: f32, offset_secs: f64) -> f32 {
        Self::eval_channel(&self.opacity, base_opacity, offset_secs).clamp(0.0, 100.0)
    }

    /// Inserts or updates a keyframe on `ch` at `offset_secs`, keeping keyframes sorted by time.
    pub fn upsert(&mut self, ch: TransformChannel, offset_secs: f64, value: f32) {
        let t = offset_secs.max(0.0);
        let keys = self.channel_mut(ch);
        if let Some(existing) = keys
            .iter_mut()
            .find(|k| (k.offset_secs - t).abs() <= KEYFRAME_TIME_EPS_SECS)
        {
            existing.value = value;
            return;
        }
        keys.push(ScalarKeyframe {
            offset_secs: t,
            value,
        });
        keys.sort_by(|a, b| a.offset_secs.total_cmp(&b.offset_secs));
    }

    /// Removes any keyframe on `ch` within `KEYFRAME_TIME_EPS_SECS` of `offset_secs`.
    pub fn remove_at(&mut self, ch: TransformChannel, offset_secs: f64) -> bool {
        let keys = self.channel_mut(ch);
        let before = keys.len();
        keys.retain(|k| (k.offset_secs - offset_secs).abs() > KEYFRAME_TIME_EPS_SECS);
        keys.len() != before
    }

    /// Returns `true` when at least one channel in `group` has a keyframe at `offset_secs`.
    #[must_use]
    pub fn has_keyframe_at(&self, group: TransformKeyframeGroup, offset_secs: f64) -> bool {
        group.channels().iter().any(|&ch| {
            self.channel(ch)
                .iter()
                .any(|k| (k.offset_secs - offset_secs).abs() <= KEYFRAME_TIME_EPS_SECS)
        })
    }

    /// Returns the nearest keyframe strictly before `offset_secs` across `group`.
    #[must_use]
    pub fn prev_keyframe_before(
        &self,
        group: TransformKeyframeGroup,
        offset_secs: f64,
    ) -> Option<f64> {
        let mut best: Option<f64> = None;
        for &ch in group.channels() {
            for k in self.channel(ch) {
                if k.offset_secs < offset_secs - KEYFRAME_TIME_EPS_SECS {
                    best = Some(best.map_or(k.offset_secs, |b| b.max(k.offset_secs)));
                }
            }
        }
        best
    }

    /// Returns the nearest keyframe strictly after `offset_secs` across `group`.
    #[must_use]
    pub fn next_keyframe_after(
        &self,
        group: TransformKeyframeGroup,
        offset_secs: f64,
    ) -> Option<f64> {
        let mut best: Option<f64> = None;
        for &ch in group.channels() {
            for k in self.channel(ch) {
                if k.offset_secs > offset_secs + KEYFRAME_TIME_EPS_SECS {
                    best = Some(best.map_or(k.offset_secs, |b| b.min(k.offset_secs)));
                }
            }
        }
        best
    }

    /// Returns deduplicated sorted clip-local timestamps of all Transform & Blend keyframes (for Timeline markers).
    #[must_use]
    pub fn all_unique_offsets(&self) -> Vec<f64> {
        const ALL_CHANNELS: [TransformChannel; 6] = [
            TransformChannel::ScaleX,
            TransformChannel::ScaleY,
            TransformChannel::PosX,
            TransformChannel::PosY,
            TransformChannel::RotateDeg,
            TransformChannel::Opacity,
        ];
        let mut all = Vec::new();
        for ch in ALL_CHANNELS {
            for k in self.channel(ch) {
                all.push(k.offset_secs);
            }
        }
        all.sort_by(f64::total_cmp);
        let mut out: Vec<f64> = Vec::with_capacity(all.len());
        for t in all {
            if out.last().is_none_or(|&prev| (t - prev).abs() > KEYFRAME_TIME_EPS_SECS) {
                out.push(t);
            }
        }
        out
    }

    /// Toggles keyframes for `group` at `offset_secs`: deletes if present, otherwise inserts evaluated values.
    /// Returns `true` if keyframes were added, `false` if deleted.
    pub fn toggle_group(
        &mut self,
        group: TransformKeyframeGroup,
        base: VideoTransform,
        offset_secs: f64,
    ) -> bool {
        if self.has_keyframe_at(group, offset_secs) {
            for &ch in group.channels() {
                self.remove_at(ch, offset_secs);
            }
            false
        } else {
            let eval = self.evaluate_transform(base, offset_secs);
            for &ch in group.channels() {
                let val = match ch {
                    TransformChannel::ScaleX => eval.scale_x,
                    TransformChannel::ScaleY => eval.scale_y,
                    TransformChannel::PosX => eval.pos_x,
                    TransformChannel::PosY => eval.pos_y,
                    TransformChannel::RotateDeg => eval.rotate_deg,
                    TransformChannel::Opacity => return false,
                };
                self.upsert(ch, offset_secs, val);
            }
            true
        }
    }

    /// Toggles `Opacity` (`KFTypeAlpha`) keyframe at `offset_secs`. Returns `true` if added.
    pub fn toggle_opacity(&mut self, base_opacity: f32, offset_secs: f64) -> bool {
        if self.has_keyframe_at(TransformKeyframeGroup::Opacity, offset_secs) {
            self.remove_at(TransformChannel::Opacity, offset_secs);
            false
        } else {
            let val = self.evaluate_opacity(base_opacity, offset_secs);
            self.upsert(TransformChannel::Opacity, offset_secs, val);
            true
        }
    }

    /// Splits keyframe tracks at `split_offset_secs` into `(left_half, right_half)`.
    #[must_use]
    pub fn slice_for_split(&self, split_offset_secs: f64) -> (Self, Self) {
        let split_vec = |src: &[ScalarKeyframe]| -> (Vec<ScalarKeyframe>, Vec<ScalarKeyframe>) {
            let left = src
                .iter()
                .copied()
                .filter(|k| k.offset_secs <= split_offset_secs + 1e-4)
                .collect();
            let right = src
                .iter()
                .copied()
                .filter(|k| k.offset_secs >= split_offset_secs - 1e-4)
                .map(|k| ScalarKeyframe {
                    offset_secs: (k.offset_secs - split_offset_secs).max(0.0),
                    value: k.value,
                })
                .collect();
            (left, right)
        };
        let (sx_l, sx_r) = split_vec(&self.scale_x);
        let (sy_l, sy_r) = split_vec(&self.scale_y);
        let (px_l, px_r) = split_vec(&self.pos_x);
        let (py_l, py_r) = split_vec(&self.pos_y);
        let (rt_l, rt_r) = split_vec(&self.rotate_deg);
        let (op_l, op_r) = split_vec(&self.opacity);
        (
            Self {
                scale_x: sx_l,
                scale_y: sy_l,
                pos_x: px_l,
                pos_y: py_l,
                rotate_deg: rt_l,
                opacity: op_l,
            },
            Self {
                scale_x: sx_r,
                scale_y: sy_r,
                pos_x: px_r,
                pos_y: py_r,
                rotate_deg: rt_r,
                opacity: op_r,
            },
        )
    }
}

/// CapCut 10.0 `Audio > Basic > Fill channel` (`SoundEditSettingSubView.qml:1016-1091`
/// `channelConfigGroup` / `channelConfigIndex`): stereo channel duplication mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AudioFillChannelMode {
    /// Original stereo channels untouched (`pc_none` = `"None"`).
    #[default]
    None = 0,
    /// Copy Left channel into Right channel (`fill_left_channel_to_right_channel` = `"Fill right with left"`).
    FillRightWithLeft = 1,
    /// Copy Right channel into Left channel (`fill_right_channel_to_left_channel` = `"Fill left with right"`).
    FillLeftWithRight = 2,
}

impl AudioFillChannelMode {
    /// Ordered dropdown entries matching CapCut 10.0 `baseViewModel.channelConfigList`.
    pub const ALL: [Self; 3] = [
        Self::None,
        Self::FillRightWithLeft,
        Self::FillLeftWithRight,
    ];

    /// Exact CapCut 10.0 `en.po` dropdown label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::FillRightWithLeft => "Fill right with left",
            Self::FillLeftWithRight => "Fill left with right",
        }
    }

    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    #[must_use]
    pub const fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::FillRightWithLeft,
            2 => Self::FillLeftWithRight,
            _ => Self::None,
        }
    }

    /// Applies real-time zero-latency stereo channel fill to one `(left, right)` PCM16 frame.
    #[inline]
    #[must_use]
    pub const fn apply_stereo_i16(self, left: i16, right: i16) -> (i16, i16) {
        match self {
            Self::None => (left, right),
            Self::FillRightWithLeft => (left, left),
            Self::FillLeftWithRight => (right, right),
        }
    }

    /// FFmpeg `-af` channel-routing filter matching live stereo playback for 1:1 Export parity.
    #[must_use]
    pub const fn ffmpeg_pan_filter(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::FillRightWithLeft => Some("pan=stereo|c0=c0|c1=c0"),
            Self::FillLeftWithRight => Some("pan=stereo|c0=c1|c1=c1"),
        }
    }
}

/// CapCut 10.0 `SoundSpeedChangeSettingSubView.qml` speed bounds (`0.10x ..= 100.00x`).
pub const AUDIO_SPEED_MIN: f32 = 0.1;
pub const AUDIO_SPEED_MAX: f32 = 100.0;

/// Builds the FFmpeg `-af` audio speed filter chain shared 1:1 by live playback (`44_100 Hz`)
/// and Export (`48_000 Hz`) for CapCut 10.0 `Audio > Speed` (`SoundSpeedChangeSettingSubView.qml`):
/// - Returns `None` when `speed_rate` is effectively `1.00x`.
/// - When `change_audio_pitch == false` (default): preserves original pitch via cascaded
///   `atempo` stages (`[0.5, 100.0]` per stage, cascading `0.5` factors down to `0.10x`).
/// - When `change_audio_pitch == true`: shifts pitch proportionally with playback speed via
///   `asetrate=<sr*speed>,aresample=<sr>` (cascading `atempo` only if `sr*speed` exceeds `384 kHz`).
#[must_use]
pub fn audio_speed_ffmpeg_filter(
    speed_rate: f32,
    change_audio_pitch: bool,
    sample_rate: u32,
) -> Option<String> {
    let s = if speed_rate.is_finite() {
        f64::from(speed_rate.clamp(AUDIO_SPEED_MIN, AUDIO_SPEED_MAX))
    } else {
        1.0
    };
    if (s - 1.0).abs() <= 1e-3 {
        return None;
    }
    let mut parts: Vec<String> = Vec::new();
    let mut rem_tempo = s;
    if change_audio_pitch {
        let sr = f64::from(sample_rate.max(8_000));
        let desired_sr = sr * s;
        let clamped_sr = desired_sr.clamp(4_000.0, 384_000.0);
        let pitch_ratio = clamped_sr / sr;
        parts.push(format!("asetrate={:.1}", clamped_sr));
        parts.push(format!("aresample={}", sample_rate.max(8_000)));
        rem_tempo = s / pitch_ratio;
    }
    if (rem_tempo - 1.0).abs() > 1e-3 {
        while rem_tempo < 0.5 - 1e-6 {
            parts.push("atempo=0.5".to_owned());
            rem_tempo /= 0.5;
        }
        while rem_tempo > 100.0 + 1e-6 {
            parts.push("atempo=100.0".to_owned());
            rem_tempo /= 100.0;
        }
        if (rem_tempo - 1.0).abs() > 1e-3 {
            parts.push(format!("atempo={:.5}", rem_tempo.clamp(0.5, 100.0)));
        }
    }
    (!parts.is_empty()).then(|| parts.join(","))
}

#[cfg(test)]
mod speed_filter_tests {
    use super::*;

    #[test]
    fn audio_speed_ffmpeg_filter_preserves_or_shifts_pitch_cleanly() {
        assert_eq!(audio_speed_ffmpeg_filter(1.0, false, 48_000), None);
        assert_eq!(audio_speed_ffmpeg_filter(1.0, true, 48_000), None);

        // Preserve pitch (`change_audio_pitch == false`): pure `atempo` cascade.
        assert_eq!(
            audio_speed_ffmpeg_filter(2.0, false, 48_000).as_deref(),
            Some("atempo=2.00000")
        );
        assert_eq!(
            audio_speed_ffmpeg_filter(0.5, false, 48_000).as_deref(),
            Some("atempo=0.50000")
        );
        assert_eq!(
            audio_speed_ffmpeg_filter(0.25, false, 48_000).as_deref(),
            Some("atempo=0.5,atempo=0.50000")
        );
        assert_eq!(
            audio_speed_ffmpeg_filter(0.1, false, 48_000).as_deref(),
            Some("atempo=0.5,atempo=0.5,atempo=0.5,atempo=0.80000")
        );

        // Shift pitch (`change_audio_pitch == true`): `asetrate` + `aresample` (plus extra `atempo` above 384 kHz).
        assert_eq!(
            audio_speed_ffmpeg_filter(2.0, true, 48_000).as_deref(),
            Some("asetrate=96000.0,aresample=48000")
        );
        assert_eq!(
            audio_speed_ffmpeg_filter(0.5, true, 44_100).as_deref(),
            Some("asetrate=22050.0,aresample=44100")
        );
        let fast_pitch = audio_speed_ffmpeg_filter(20.0, true, 48_000).unwrap();
        assert!(fast_pitch.starts_with("asetrate=384000.0,aresample=48000,atempo=2.5"));
    }
}

/// Normalizes a local media file path for duplicate detection, matching CapCut 10.0
/// `LocalMediaInfoGridViewModel::onSigImportFinished` (`VECreator.dll` `0x182d80b98` `QDir::cleanPath`
/// + `0x180b8df20`) and `DraftStore::importMaterial` (`videoeditor.dll` `0x181331670`):
/// converts backslashes to forward slashes, collapses duplicate separators (preserving leading UNC `//`),
/// trims trailing slashes (preserving root/drive roots), and lowercases ASCII for Windows path equality.
#[must_use]
pub fn normalize_media_path_key(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let is_unc = trimmed.starts_with("\\\\") || trimmed.starts_with("//");
    let mut out = String::with_capacity(trimmed.len());
    if is_unc {
        out.push_str("//");
    }
    let mut prev_slash = is_unc;
    for ch in trimmed.chars() {
        let c = if ch == '\\' { '/' } else { ch };
        if c == '/' {
            if !prev_slash {
                out.push('/');
                prev_slash = true;
            }
        } else {
            out.push(c.to_ascii_lowercase());
            prev_slash = false;
        }
    }
    while out.len() > 1 && out.ends_with('/') {
        let is_drive_root = out.len() == 3 && out.as_bytes()[1] == b':';
        if is_drive_root || (is_unc && out.len() == 2) {
            break;
        }
        out.pop();
    }
    out
}
