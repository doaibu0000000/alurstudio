//! CapCut Desktop `10.1.0.4336` Project Cover domain model (`MainTimeLineMainTrackInnerHeader.qml`,
//! `CoverEditorView.qml`, `CoverSelectorView.qml`, `CoverDesignerView.qml`, `CoverTextEditPanel.qml`,
//! `CoverEditorViewModel.cpp`, verified via REA against `VECreator.dll`).
//!
//! Pure domain types and business rules (zero UI / graphics / OS dependencies) shared across
//! Timeline Cover tile, Player live hover preview (`showCoverPreview`), 2-step Cover Editor
//! (`Select a cover` -> `Cover design`), Export `ExportCoverPreview`, and `project_store` JSON
//! persistence.

use std::path::PathBuf;

use crate::workspace::EditorWorkspaceState;

/// Persisted custom cover PNG filename stored inside the project's draft directory.
pub const DRAFT_CUSTOM_COVER_FILE: &str = "draft_custom_cover.png";

/// Exact CapCut `10.1.0.4336` `CoverTextEditPanel.qml:204` (`readonly property int maxLength: 300`).
pub const COVER_TEXT_MAX_CHARS: usize = 300;

/// Exact CapCut `10.1.0.4336` `en.po` (`pc_cover_selection`) Step 1 dialog title.
pub const COVER_TITLE_SELECT: &str = "Select a cover";

/// Exact CapCut `10.1.0.4336` `en.po` (`pc_cover_design`) Step 2 designer dialog title.
pub const COVER_TITLE_DESIGN: &str = "Cover design";

/// Exact CapCut `10.1.0.4336` `en.po` (`pc_click_edit_cover`) tooltip on Timeline Cover tile.
pub const COVER_CLICK_EDIT_TOOLTIP: &str = "Click to edit cover";

/// Exact CapCut `10.1.0.4336` `en.po` (`pc_remove_cpver`) tooltip on Timeline Cover `×` button.
pub const COVER_REMOVE_TOOLTIP: &str = "Remove cover";

/// Exact CapCut `10.1.0.4336` `en.po` (`pc_sure_delete_the_current_cover`) modal title.
pub const COVER_DELETE_TITLE: &str = "Delete current cover?";

/// Exact CapCut `10.1.0.4336` `en.po` (`pc_current_cover_deleted_content_retained`) modal body.
pub const COVER_DELETE_BODY: &str =
    "Current cover will be deleted. Project being edited will not be retained.";

/// Exact CapCut `10.1.0.4336` `en.po` (`sure`) primary confirm button in Cover delete modal.
pub const COVER_DELETE_CONFIRM: &str = "Confirm";

/// Exact CapCut `10.1.0.4336` `en.po` (`pc_the_current_cover_has_been_deleted`) toast message.
pub const COVER_DELETED_TOAST: &str = "Current cover deleted";

/// Exact CapCut `10.1.0.4336` `en.po` (`pc_complete_setup`) commit button in Cover Designer.
pub const COVER_COMPLETE_LABEL: &str = "Complete";

/// Exact CapCut `10.1.0.4336` `en.po` (`pc_finish_crop`) inline crop confirm button.
pub const COVER_FINISHED_CROP_LABEL: &str = "Cropped";

/// Exact CapCut `10.1.0.4336` `en.po` (`pc_reselect_cover`) toolbar button tooltip.
pub const COVER_RESELECT_TOOLTIP: &str = "Reselect cover";

/// Available font families in Cover Designer (`CoverTextEditPanel.qml` `fontComboBox`).
pub const COVER_FONT_FAMILIES: [&str; 8] = [
    "Inter",
    "Impact",
    "Segoe UI",
    "Arial",
    "Georgia",
    "Trebuchet MS",
    "Consolas",
    "Comic Sans MS",
];

/// Source backing a customized project cover (`CoverSelectorView.qml`).
#[derive(Debug, Clone, PartialEq)]
pub enum CoverSourceKind {
    /// Video frame captured from the active timeline at `time_secs`.
    VideoFrame { time_secs: f64 },
    /// Local image imported from disk (`Select a cover image`).
    LocalImage { path: String },
    /// Blank canvas created via `"Create new cover"` (`make_cover_without_photo`).
    BlankCanvas,
}

impl Default for CoverSourceKind {
    fn default() -> Self {
        Self::VideoFrame { time_secs: 0.0 }
    }
}

/// Normalized `[0.0, 1.0]` crop box matching `CoverSelectorView.qml` (`imageFrameCuttingBoxFrame`)
/// and `CoverDesignerView.qml` (`cropLt / cropRt / cropLb / cropRb`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoverCropRect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Default for CoverCropRect {
    fn default() -> Self {
        Self::full()
    }
}

impl CoverCropRect {
    #[must_use]
    pub const fn full() -> Self {
        Self {
            left: 0.0,
            top: 0.0,
            right: 1.0,
            bottom: 1.0,
        }
    }

    #[must_use]
    pub fn width(self) -> f32 {
        (self.right - self.left).max(0.0)
    }

    #[must_use]
    pub fn height(self) -> f32 {
        (self.bottom - self.top).max(0.0)
    }

    #[must_use]
    pub fn is_full(self) -> bool {
        self.left <= 0.002 && self.top <= 0.002 && self.right >= 0.998 && self.bottom >= 0.998
    }

    /// Clamps coordinates into `[0.0, 1.0]` while guaranteeing a non-degenerate box (`>= 0.05`).
    #[must_use]
    pub fn clamped(self) -> Self {
        let mut l = if self.left.is_finite() {
            self.left.clamp(0.0, 0.95)
        } else {
            0.0
        };
        let mut t = if self.top.is_finite() {
            self.top.clamp(0.0, 0.95)
        } else {
            0.0
        };
        let mut r = if self.right.is_finite() {
            self.right.clamp(0.05, 1.0)
        } else {
            1.0
        };
        let mut b = if self.bottom.is_finite() {
            self.bottom.clamp(0.05, 1.0)
        } else {
            1.0
        };
        if r - l < 0.05 {
            if l + 0.05 <= 1.0 {
                r = l + 0.05;
            } else {
                l = (r - 0.05).max(0.0);
            }
        }
        if b - t < 0.05 {
            if t + 0.05 <= 1.0 {
                b = t + 0.05;
            } else {
                t = (b - 0.05).max(0.0);
            }
        }
        Self {
            left: l,
            top: t,
            right: r,
            bottom: b,
        }
    }

    /// Computes the centered maximum-area normalized crop box inside `(src_w, src_h)` that
    /// matches `target_aspect` (`width / height`), matching `VEBoxFrame.reset()` in CapCut.
    #[must_use]
    pub fn fit_aspect_in_source(src_w: f32, src_h: f32, target_aspect: f32) -> Self {
        if !src_w.is_finite()
            || !src_h.is_finite()
            || !target_aspect.is_finite()
            || src_w <= 1.0
            || src_h <= 1.0
            || target_aspect <= 0.05
        {
            return Self::full();
        }
        let src_ar = src_w / src_h;
        if (src_ar - target_aspect).abs() < 0.01 {
            return Self::full();
        }
        if src_ar > target_aspect {
            let norm_w = (target_aspect / src_ar).clamp(0.05, 1.0);
            let pad = (1.0 - norm_w) * 0.5;
            Self {
                left: pad,
                top: 0.0,
                right: 1.0 - pad,
                bottom: 1.0,
            }
        } else {
            let norm_h = (src_ar / target_aspect).clamp(0.05, 1.0);
            let pad = (1.0 - norm_h) * 0.5;
            Self {
                left: 0.0,
                top: pad,
                right: 1.0,
                bottom: 1.0 - pad,
            }
        }
    }
}

/// Horizontal text alignment inside `CoverTextEditPanel.qml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CoverTextAlign {
    Left,
    #[default]
    Center,
    Right,
}

impl CoverTextAlign {
    #[must_use]
    pub const fn to_u8(self) -> u8 {
        match self {
            Self::Left => 0,
            Self::Center => 1,
            Self::Right => 2,
        }
    }

    #[must_use]
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Left,
            2 => Self::Right,
            _ => Self::Center,
        }
    }
}

/// Editable text overlay layer inside CapCut `10.1.0.4336`'s `CoverDesignerView.qml`.
#[derive(Debug, Clone, PartialEq)]
pub struct CoverTextLayer {
    pub id: u64,
    pub text: String,
    pub font_family: String,
    pub font_size: f32,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub text_color: [u8; 4],
    pub stroke_enabled: bool,
    pub stroke_color: [u8; 4],
    /// `0.0..=100.0` matching `borderWidthSlider` in `CoverTextEditPanel.qml`.
    pub stroke_width: f32,
    pub shadow_enabled: bool,
    pub shadow_color: [u8; 4],
    /// `0.0..=100.0` (`ambiguity` / Bluriness).
    pub shadow_blur: f32,
    /// `0.0..=100.0` (`distance`).
    pub shadow_distance: f32,
    /// `-180.0..=180.0` (`angle`).
    pub shadow_angle_deg: f32,
    pub bg_enabled: bool,
    pub bg_color: [u8; 4],
    /// `0.0..=100.0` (`fillet` / Rounded rectangle).
    pub bg_radius: f32,
    /// `0.0..=100.0` (`n_width` horizontal padding).
    pub bg_pad_x: f32,
    /// `0.0..=100.0` (`n_height` vertical padding).
    pub bg_pad_y: f32,
    /// `-10.0..=100.0` (`letterSpacingSpinBox`).
    pub letter_spacing: f32,
    /// `-10.0..=100.0` (`lineSpacingSpinBox`).
    pub line_spacing: f32,
    pub align: CoverTextAlign,
    /// Normalized center position in `[0.0, 1.0]` inside the cover canvas.
    pub norm_x: f32,
    pub norm_y: f32,
    /// Uniform visual scale factor (`0.25..=4.0`).
    pub scale: f32,
    /// Rotation angle in degrees (`-180.0..=180.0`).
    pub rotation_deg: f32,
    /// Optional style preset identifier applied to this layer.
    pub preset_id: Option<String>,
}

impl CoverTextLayer {
    #[must_use]
    pub fn new_default(id: u64) -> Self {
        Self {
            id,
            text: "Default text".to_owned(),
            font_family: "Inter".to_owned(),
            font_size: 48.0,
            bold: true,
            italic: false,
            underline: false,
            text_color: [255, 255, 255, 255],
            stroke_enabled: false,
            stroke_color: [0, 0, 0, 255],
            stroke_width: 40.0,
            shadow_enabled: true,
            shadow_color: [0, 0, 0, 190],
            shadow_blur: 30.0,
            shadow_distance: 28.0,
            shadow_angle_deg: -45.0,
            bg_enabled: false,
            bg_color: [0, 0, 0, 200],
            bg_radius: 20.0,
            bg_pad_x: 45.0,
            bg_pad_y: 35.0,
            letter_spacing: 0.0,
            line_spacing: 2.0,
            align: CoverTextAlign::Center,
            norm_x: 0.5,
            norm_y: 0.5,
            scale: 1.0,
            rotation_deg: 0.0,
            preset_id: None,
        }
    }
}

/// Curated Cover Text Effect preset (`MaterialContentText.qml` -> `Text effects`).
#[derive(Debug, Clone, Copy)]
pub struct CoverTextEffectPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub preview_text: &'static str,
    pub font_family: &'static str,
    pub bold: bool,
    pub italic: bool,
    pub text_color: [u8; 4],
    pub stroke_enabled: bool,
    pub stroke_color: [u8; 4],
    pub stroke_width: f32,
    pub shadow_enabled: bool,
    pub shadow_color: [u8; 4],
    pub shadow_distance: f32,
    pub bg_enabled: bool,
    pub bg_color: [u8; 4],
    pub bg_radius: f32,
}

pub const COVER_TEXT_EFFECT_PRESETS: [CoverTextEffectPreset; 8] = [
    CoverTextEffectPreset {
        id: "fx_yellow_impact",
        name: "Bold Yellow",
        preview_text: "TITLE",
        font_family: "Impact",
        bold: true,
        italic: false,
        text_color: [255, 224, 46, 255],
        stroke_enabled: true,
        stroke_color: [16, 16, 18, 255],
        stroke_width: 55.0,
        shadow_enabled: true,
        shadow_color: [0, 0, 0, 220],
        shadow_distance: 42.0,
        bg_enabled: false,
        bg_color: [0, 0, 0, 0],
        bg_radius: 0.0,
    },
    CoverTextEffectPreset {
        id: "fx_cyan_glow",
        name: "Teal Pulse",
        preview_text: "LIVE",
        font_family: "Inter",
        bold: true,
        italic: false,
        text_color: [248, 254, 255, 255],
        stroke_enabled: true,
        stroke_color: [0, 193, 205, 255],
        stroke_width: 50.0,
        shadow_enabled: true,
        shadow_color: [0, 193, 205, 210],
        shadow_distance: 20.0,
        bg_enabled: false,
        bg_color: [0, 0, 0, 0],
        bg_radius: 0.0,
    },
    CoverTextEffectPreset {
        id: "fx_red_badge",
        name: "Breaking",
        preview_text: "NEW",
        font_family: "Inter",
        bold: true,
        italic: false,
        text_color: [255, 255, 255, 255],
        stroke_enabled: false,
        stroke_color: [0, 0, 0, 0],
        stroke_width: 0.0,
        shadow_enabled: false,
        shadow_color: [0, 0, 0, 0],
        shadow_distance: 0.0,
        bg_enabled: true,
        bg_color: [226, 46, 56, 245],
        bg_radius: 26.0,
    },
    CoverTextEffectPreset {
        id: "fx_white_clean",
        name: "Pure White",
        preview_text: "VLOG",
        font_family: "Segoe UI",
        bold: true,
        italic: false,
        text_color: [255, 255, 255, 255],
        stroke_enabled: true,
        stroke_color: [20, 20, 24, 230],
        stroke_width: 35.0,
        shadow_enabled: true,
        shadow_color: [0, 0, 0, 200],
        shadow_distance: 34.0,
        bg_enabled: false,
        bg_color: [0, 0, 0, 0],
        bg_radius: 0.0,
    },
    CoverTextEffectPreset {
        id: "fx_black_pill",
        name: "Dark Label",
        preview_text: "HOW TO",
        font_family: "Inter",
        bold: true,
        italic: false,
        text_color: [255, 255, 255, 255],
        stroke_enabled: false,
        stroke_color: [0, 0, 0, 0],
        stroke_width: 0.0,
        shadow_enabled: false,
        shadow_color: [0, 0, 0, 0],
        shadow_distance: 0.0,
        bg_enabled: true,
        bg_color: [16, 16, 20, 232],
        bg_radius: 30.0,
    },
    CoverTextEffectPreset {
        id: "fx_amber_gold",
        name: "Cinema Gold",
        preview_text: "STORY",
        font_family: "Georgia",
        bold: true,
        italic: false,
        text_color: [255, 212, 128, 255],
        stroke_enabled: true,
        stroke_color: [66, 36, 12, 245],
        stroke_width: 36.0,
        shadow_enabled: true,
        shadow_color: [0, 0, 0, 220],
        shadow_distance: 32.0,
        bg_enabled: false,
        bg_color: [0, 0, 0, 0],
        bg_radius: 0.0,
    },
    CoverTextEffectPreset {
        id: "fx_lime_pop",
        name: "Neon Pop",
        preview_text: "TOP 10",
        font_family: "Impact",
        bold: true,
        italic: true,
        text_color: [184, 255, 76, 255],
        stroke_enabled: true,
        stroke_color: [12, 18, 12, 255],
        stroke_width: 58.0,
        shadow_enabled: true,
        shadow_color: [0, 0, 0, 230],
        shadow_distance: 40.0,
        bg_enabled: false,
        bg_color: [0, 0, 0, 0],
        bg_radius: 0.0,
    },
    CoverTextEffectPreset {
        id: "fx_cream_card",
        name: "Paper Tag",
        preview_text: "NOTES",
        font_family: "Trebuchet MS",
        bold: true,
        italic: false,
        text_color: [22, 22, 26, 255],
        stroke_enabled: false,
        stroke_color: [0, 0, 0, 0],
        stroke_width: 0.0,
        shadow_enabled: true,
        shadow_color: [0, 0, 0, 120],
        shadow_distance: 24.0,
        bg_enabled: true,
        bg_color: [248, 244, 234, 248],
        bg_radius: 22.0,
    },
];

/// Curated Cover Template composition (`MaterialContentTemplate.qml` -> `Templates`).
#[derive(Debug, Clone, Copy)]
pub struct CoverTemplatePreset {
    pub id: &'static str,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub accent_rgb: [u8; 3],
}

pub const COVER_TEMPLATE_PRESETS: [CoverTemplatePreset; 6] = [
    CoverTemplatePreset {
        id: "tpl_vlog_bold",
        name: "Daily Vlog",
        subtitle: "Bold headline + date tag",
        accent_rgb: [255, 224, 46],
    },
    CoverTemplatePreset {
        id: "tpl_tutorial_badge",
        name: "Tutorial Guide",
        subtitle: "Step badge + clear title",
        accent_rgb: [0, 193, 205],
    },
    CoverTemplatePreset {
        id: "tpl_breaking_banner",
        name: "Headline Banner",
        subtitle: "Alert tag + high-impact bar",
        accent_rgb: [226, 46, 56],
    },
    CoverTemplatePreset {
        id: "tpl_cinema_minimal",
        name: "Cinema Minimal",
        subtitle: "Clean serif + subtle caption",
        accent_rgb: [255, 212, 128],
    },
    CoverTemplatePreset {
        id: "tpl_review_split",
        name: "Tech Review",
        subtitle: "Verdict pill + bold callout",
        accent_rgb: [184, 255, 76],
    },
    CoverTemplatePreset {
        id: "tpl_story_notes",
        name: "Editorial Card",
        subtitle: "Paper tag + centered title",
        accent_rgb: [248, 244, 234],
    },
];

/// Full persisted custom Cover configuration attached to an active timeline/project.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectCoverConfig {
    pub source: CoverSourceKind,
    pub crop: CoverCropRect,
    pub text_layers: Vec<CoverTextLayer>,
    pub next_layer_id: u64,
    /// Path to the baked custom cover PNG on disk (if saved), synced with Timeline/Export/Home.
    pub rendered_cover_path: Option<String>,
    /// Monotonic update timestamp in milliseconds used to invalidate GPU textures cleanly.
    pub updated_at_ms: u64,
}

impl Default for ProjectCoverConfig {
    fn default() -> Self {
        Self {
            source: CoverSourceKind::default(),
            crop: CoverCropRect::full(),
            text_layers: Vec::new(),
            next_layer_id: 1,
            rendered_cover_path: None,
            updated_at_ms: 0,
        }
    }
}

impl ProjectCoverConfig {
    #[must_use]
    pub fn from_video_frame(time_secs: f64) -> Self {
        Self {
            source: CoverSourceKind::VideoFrame {
                time_secs: if time_secs.is_finite() {
                    time_secs.max(0.0)
                } else {
                    0.0
                },
            },
            ..Self::default()
        }
    }

    #[must_use]
    pub fn from_local_image(path: String, crop: CoverCropRect) -> Self {
        Self {
            source: CoverSourceKind::LocalImage { path },
            crop: crop.clamped(),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn blank_canvas() -> Self {
        Self {
            source: CoverSourceKind::BlankCanvas,
            ..Self::default()
        }
    }

    /// Adds a default CapCut cover text layer and returns its new ID.
    pub fn add_default_text_layer(&mut self) -> u64 {
        let id = self.next_layer_id.max(1);
        self.next_layer_id = id.saturating_add(1);
        let offset = ((self.text_layers.len() % 5) as f32) * 0.04;
        let mut layer = CoverTextLayer::new_default(id);
        layer.norm_y = (0.50 + offset).clamp(0.15, 0.85);
        self.text_layers.push(layer);
        id
    }

    /// Adds a new cover text layer pre-styled with a `CoverTextEffectPreset`.
    pub fn add_effect_text_layer(&mut self, preset: &CoverTextEffectPreset) -> u64 {
        let id = self.add_default_text_layer();
        if let Some(layer) = self.text_layers.iter_mut().find(|l| l.id == id) {
            apply_text_effect_preset(layer, preset);
            layer.text = preset.preview_text.to_owned();
        }
        id
    }

    /// Replaces the text composition with a curated `CoverTemplatePreset` layout.
    pub fn apply_template(&mut self, template_id: &str) -> Option<u64> {
        let specs: Vec<(&str, &str, f32, f32, f32)> = match template_id {
            "tpl_vlog_bold" => vec![
                ("fx_black_pill", "EPISODE 01", 26.0, 0.50, 0.24),
                ("fx_yellow_impact", "MY DAILY VLOG", 58.0, 0.50, 0.56),
            ],
            "tpl_tutorial_badge" => vec![
                ("fx_cyan_glow", "STEP-BY-STEP", 28.0, 0.50, 0.28),
                ("fx_white_clean", "HOW TO EDIT FAST", 52.0, 0.50, 0.58),
            ],
            "tpl_breaking_banner" => vec![
                ("fx_red_badge", "MUST WATCH", 28.0, 0.50, 0.24),
                ("fx_white_clean", "BIG ANNOUNCEMENT", 54.0, 0.50, 0.58),
            ],
            "tpl_cinema_minimal" => vec![
                ("fx_amber_gold", "THE JOURNEY", 56.0, 0.50, 0.46),
                ("fx_white_clean", "SHORT FILM", 24.0, 0.50, 0.68),
            ],
            "tpl_review_split" => vec![
                ("fx_lime_pop", "WORTH IT?", 60.0, 0.50, 0.42),
                ("fx_black_pill", "HONEST REVIEW", 28.0, 0.50, 0.72),
            ],
            "tpl_story_notes" => vec![
                ("fx_cream_card", "STORY TIME", 44.0, 0.50, 0.36),
                ("fx_white_clean", "BEHIND THE SCENES", 36.0, 0.50, 0.66),
            ],
            _ => return None,
        };
        self.text_layers.clear();
        let mut first_id = None;
        for (fx_id, text, size, nx, ny) in specs {
            let id = self.next_layer_id.max(1);
            self.next_layer_id = id.saturating_add(1);
            let mut layer = CoverTextLayer::new_default(id);
            if let Some(preset) = COVER_TEXT_EFFECT_PRESETS.iter().find(|p| p.id == fx_id) {
                apply_text_effect_preset(&mut layer, preset);
            }
            layer.text = text.to_owned();
            layer.font_size = size;
            layer.norm_x = nx;
            layer.norm_y = ny;
            if first_id.is_none() {
                first_id = Some(id);
            }
            self.text_layers.push(layer);
        }
        first_id
    }

    /// Removes the text layer matching `layer_id`. Returns `true` if removed.
    pub fn delete_layer(&mut self, layer_id: u64) -> bool {
        let before = self.text_layers.len();
        self.text_layers.retain(|l| l.id != layer_id);
        self.text_layers.len() != before
    }

    /// Duplicates `layer_id` slightly offset so users can quickly build multi-line covers.
    pub fn duplicate_layer(&mut self, layer_id: u64) -> Option<u64> {
        let src = self.text_layers.iter().find(|l| l.id == layer_id)?.clone();
        let id = self.next_layer_id.max(1);
        self.next_layer_id = id.saturating_add(1);
        let mut copy = src;
        copy.id = id;
        copy.norm_x = (copy.norm_x + 0.03).clamp(0.08, 0.92);
        copy.norm_y = (copy.norm_y + 0.05).clamp(0.08, 0.92);
        self.text_layers.push(copy);
        Some(id)
    }
}

/// Applies `preset`'s typographic styling onto `layer` while preserving its text and placement.
pub fn apply_text_effect_preset(layer: &mut CoverTextLayer, preset: &CoverTextEffectPreset) {
    layer.font_family = preset.font_family.to_owned();
    layer.bold = preset.bold;
    layer.italic = preset.italic;
    layer.text_color = preset.text_color;
    layer.stroke_enabled = preset.stroke_enabled;
    layer.stroke_color = preset.stroke_color;
    layer.stroke_width = preset.stroke_width;
    layer.shadow_enabled = preset.shadow_enabled;
    layer.shadow_color = preset.shadow_color;
    layer.shadow_distance = preset.shadow_distance;
    layer.bg_enabled = preset.bg_enabled;
    layer.bg_color = preset.bg_color;
    layer.bg_radius = preset.bg_radius;
    layer.preset_id = Some(preset.id.to_owned());
}

/// Sanitizes cover text input to CapCut `10.1.0.4336`'s `300`-character limit (`CoverTextEditPanel.qml:204`).
#[must_use]
pub fn sanitize_cover_text_input(raw: &str) -> String {
    raw.chars()
        .filter(|&c| c == '\n' || !c.is_control())
        .take(COVER_TEXT_MAX_CHARS)
        .collect()
}

impl EditorWorkspaceState {
    /// Returns `true` when the active timeline has a customized project cover (`viewModel.hasCover`).
    #[must_use]
    pub fn has_custom_cover(&self) -> bool {
        self.project_cover.is_some()
    }

    /// Commits a customized project cover on the active timeline.
    pub fn set_project_cover(&mut self, mut config: ProjectCoverConfig) {
        config.crop = config.crop.clamped();
        let max_id = config.text_layers.iter().map(|l| l.id).max().unwrap_or(0);
        config.next_layer_id = config.next_layer_id.max(max_id.saturating_add(1));
        self.project_cover = Some(config);
    }

    /// Removes the active timeline's custom cover (`delCoverBtnClicked`).
    /// Returns the previously saved rendered cover path (if any) so the caller may clean it up.
    pub fn clear_project_cover(&mut self) -> Option<String> {
        self.project_cover
            .take()
            .and_then(|c| c.rendered_cover_path)
    }

    /// Target file path for the active timeline's persisted custom cover PNG inside the draft dir.
    #[must_use]
    pub fn custom_cover_file_path(&self) -> Option<PathBuf> {
        let folder = self.draft_folder_name.as_deref()?;
        if folder.trim().is_empty() {
            return None;
        }
        let tid = self.timelines.active_timeline_id;
        let fname = if tid <= 1 {
            DRAFT_CUSTOM_COVER_FILE.to_owned()
        } else {
            format!("draft_custom_cover_tl{tid}.png")
        };
        Some(PathBuf::from(&self.details.projects_root).join(folder).join(fname))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capcut_10_1_cover_domain_crop_text_presets_templates_and_multi_timeline_isolation() {
        // Aspect crop math matches CapCut `VEBoxFrame.reset()` for both landscape-in-portrait & portrait-in-landscape.
        let c_port = CoverCropRect::fit_aspect_in_source(1920.0, 1080.0, 9.0 / 16.0);
        assert!((c_port.top - 0.0).abs() < 1e-4 && (c_port.bottom - 1.0).abs() < 1e-4);
        assert!((c_port.width() - (9.0 / 16.0) / (16.0 / 9.0)).abs() < 1e-3);

        let c_land = CoverCropRect::fit_aspect_in_source(1080.0, 1920.0, 16.0 / 9.0);
        assert!((c_land.left - 0.0).abs() < 1e-4 && (c_land.right - 1.0).abs() < 1e-4);
        assert!((c_land.height() - (9.0 / 16.0) / (16.0 / 9.0)).abs() < 1e-3);

        // Degenerate / NaN crop clamps safely.
        let clamped = CoverCropRect {
            left: f32::NAN,
            top: 0.99,
            right: 0.01,
            bottom: 0.99,
        }
        .clamped();
        assert!(clamped.width() >= 0.05 && clamped.height() >= 0.05);

        // 300-char sanitization matches `CoverTextEditPanel.qml:204`.
        let long_str = format!("A\x07{}\nEnd", "x".repeat(400));
        let clean = sanitize_cover_text_input(&long_str);
        assert_eq!(clean.chars().count(), COVER_TEXT_MAX_CHARS);
        assert!(!clean.contains('\x07'));

        // Layer creation, presets, templates, duplicate, delete.
        let mut cfg = ProjectCoverConfig::from_video_frame(2.5);
        let id1 = cfg.add_effect_text_layer(&COVER_TEXT_EFFECT_PRESETS[0]);
        assert_eq!(cfg.text_layers.len(), 1);
        assert_eq!(cfg.text_layers[0].font_family, "Impact");
        let id2 = cfg.duplicate_layer(id1).expect("duplicate layer");
        assert_ne!(id1, id2);
        assert_eq!(cfg.text_layers.len(), 2);
        assert!(cfg.delete_layer(id1));
        assert_eq!(cfg.text_layers.len(), 1);

        let first_tpl_id = cfg.apply_template("tpl_tutorial_badge").expect("apply template");
        assert_eq!(cfg.text_layers.len(), 2);
        assert_eq!(cfg.text_layers[0].id, first_tpl_id);

        // Multi-timeline isolation: Timeline 01 cover does not leak into Timeline 02.
        let mut ws = EditorWorkspaceState::new_project("CoverTest", "C:/Projects");
        assert!(!ws.has_custom_cover());
        cfg.rendered_cover_path = Some("C:/Projects/CoverTest/draft_custom_cover.png".to_owned());
        ws.set_project_cover(cfg);
        assert!(ws.has_custom_cover());

        let tl2 = ws.add_new_timeline().expect("add Timeline 02");
        assert!(!ws.has_custom_cover());
        assert!(ws.switch_to_timeline(1));
        assert!(ws.has_custom_cover());
        assert_eq!(ws.project_cover.as_ref().unwrap().text_layers.len(), 2);

        let old_path = ws.clear_project_cover();
        assert_eq!(
            old_path.as_deref(),
            Some("C:/Projects/CoverTest/draft_custom_cover.png")
        );
        assert!(!ws.has_custom_cover());
        assert!(ws.switch_to_timeline(tl2));
        assert!(!ws.has_custom_cover());
    }
}
