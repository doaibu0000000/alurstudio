//! CapCut 10.0 `Captions` & `Text > Auto captions` workspace panels (`captions_panel_ui.rs`).
//!
//! Matches CapCut 10.0 `CaptionRecognitionPanelView.qml` (`qml_0x98ec658.qml`),
//! `NewTextInspector.qml` (`qml_0x968d3d0.qml`), and `FusionUI.dll` (`LVColor.Black5` `#343337`,
//! `LVColor.Black4` `#29292D`, `LVColor.Fill_Background_Level4` `#303030`):
//! - Shared `Auto captions` view used by BOTH `Text > Auto captions` and `Captions > Auto captions`.
//! - Conditional `Identify filler words ◆` visibility (`["Auto", "en-US", "zh-CN"]`), fresh default
//!   `false` (OFF), persisted across launches in `User Data/Config/auto_caption.ini` (`filterWords`),
//!   while keeping `Bilingual captions` enabled (`CaptionRecognitionPanelView.qml:483-526`).
//! - Real background audio-to-caption recognition (`auto_captions_engine`) with cancelable
//!   `"Generating captions..."` progress dialog and real `.srt` / `.lrc` / `.ass` file import.

use capcut_core::editor::EditorPalette;
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};
use timeline::{parse_subtitle_file_content, CaptionCaseMode, EditorWorkspaceState};

use super::auto_captions_engine::{
    collect_timeline_audio_sources, compute_pre_asr_signature, spawn_auto_captions_job_with_pre,
    validate_auto_caption_sources, AutoCaptionOutcome, AutoCaptionRequest, AutoCaptionStage,
};
use super::EditorUiState;
use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::editor_icons::EditorIconTextures;

const CAPTION_NAV_ITEMS: [&str; 4] = [
    "Auto captions",
    "Templates",
    "Auto lyrics",
    "Add captions",
];

const CAPTION_TEMPLATE_CATEGORIES: [&str; 4] = ["Trending", "Basic", "Cute", "Vlog"];

/// Real CapCut-style Caption Template preset that updates [`timeline::CaptionStyle`] immediately.
#[derive(Debug, Clone, Copy)]
pub(super) struct CaptionTemplatePreset {
    pub(super) category_idx: usize,
    pub(super) name: &'static str,
    pub(super) sample: &'static str,
    pub(super) font_family: &'static str,
    pub(super) font_size: f32,
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) underline: bool,
    pub(super) case_mode: CaptionCaseMode,
    pub(super) preview_fg: Color32,
    pub(super) preview_bg: Color32,
}

pub(super) const CAPTION_TEMPLATE_PRESETS: [CaptionTemplatePreset; 16] = [
    // 0: Trending
    CaptionTemplatePreset {
        category_idx: 0,
        name: "Bold Pop",
        sample: "TRENDING",
        font_family: "Impact",
        font_size: 14.0,
        bold: true,
        italic: false,
        underline: false,
        case_mode: CaptionCaseMode::Upper,
        preview_fg: Color32::from_rgb(0xFF, 0xE1, 0x35),
        preview_bg: Color32::from_rgb(0x1E, 0x1E, 0x22),
    },
    CaptionTemplatePreset {
        category_idx: 0,
        name: "Cyan Viral",
        sample: "Caption",
        font_family: "CapCut Sans",
        font_size: 13.0,
        bold: true,
        italic: false,
        underline: false,
        case_mode: CaptionCaseMode::Title,
        preview_fg: Color32::from_rgb(0x00, 0xE5, 0xF0),
        preview_bg: Color32::from_rgb(0x1B, 0x24, 0x28),
    },
    CaptionTemplatePreset {
        category_idx: 0,
        name: "Highlight",
        sample: "FOCUS",
        font_family: "Segoe UI",
        font_size: 13.0,
        bold: true,
        italic: false,
        underline: true,
        case_mode: CaptionCaseMode::Upper,
        preview_fg: Color32::WHITE,
        preview_bg: Color32::from_rgb(0x2A, 0x24, 0x36),
    },
    CaptionTemplatePreset {
        category_idx: 0,
        name: "Reel Hook",
        sample: "Hook Line",
        font_family: "Arial",
        font_size: 15.0,
        bold: true,
        italic: true,
        underline: false,
        case_mode: CaptionCaseMode::Title,
        preview_fg: Color32::from_rgb(0xFF, 0x7A, 0x59),
        preview_bg: Color32::from_rgb(0x28, 0x1E, 0x1E),
    },
    // 1: Basic
    CaptionTemplatePreset {
        category_idx: 1,
        name: "Default",
        sample: "Subtitle",
        font_family: "System",
        font_size: 10.0,
        bold: false,
        italic: false,
        underline: false,
        case_mode: CaptionCaseMode::Original,
        preview_fg: Color32::WHITE,
        preview_bg: Color32::from_rgb(0x20, 0x20, 0x23),
    },
    CaptionTemplatePreset {
        category_idx: 1,
        name: "Clean Bold",
        sample: "Clean Sub",
        font_family: "Segoe UI",
        font_size: 11.0,
        bold: true,
        italic: false,
        underline: false,
        case_mode: CaptionCaseMode::Original,
        preview_fg: Color32::from_rgb(0xF2, 0xF2, 0xF6),
        preview_bg: Color32::from_rgb(0x20, 0x20, 0x23),
    },
    CaptionTemplatePreset {
        category_idx: 1,
        name: "Cinema Caps",
        sample: "CINEMA",
        font_family: "Georgia",
        font_size: 11.0,
        bold: false,
        italic: false,
        underline: false,
        case_mode: CaptionCaseMode::Upper,
        preview_fg: Color32::from_rgb(0xE8, 0xE2, 0xD2),
        preview_bg: Color32::from_rgb(0x1C, 0x1C, 0x1E),
    },
    CaptionTemplatePreset {
        category_idx: 1,
        name: "Mono Lower",
        sample: "minimal",
        font_family: "Consolas",
        font_size: 10.0,
        bold: false,
        italic: false,
        underline: false,
        case_mode: CaptionCaseMode::Lower,
        preview_fg: Color32::from_rgb(0xD8, 0xE6, 0xEE),
        preview_bg: Color32::from_rgb(0x1D, 0x21, 0x25),
    },
    // 2: Cute
    CaptionTemplatePreset {
        category_idx: 2,
        name: "Sweet Italic",
        sample: "Sweet Day",
        font_family: "Georgia",
        font_size: 12.0,
        bold: false,
        italic: true,
        underline: false,
        case_mode: CaptionCaseMode::Title,
        preview_fg: Color32::from_rgb(0xFF, 0xB3, 0xD9),
        preview_bg: Color32::from_rgb(0x2C, 0x1F, 0x28),
    },
    CaptionTemplatePreset {
        category_idx: 2,
        name: "Pastel Soft",
        sample: "soft note",
        font_family: "CapCut Sans",
        font_size: 11.0,
        bold: true,
        italic: false,
        underline: false,
        case_mode: CaptionCaseMode::Lower,
        preview_fg: Color32::from_rgb(0xB8, 0xF2, 0xE6),
        preview_bg: Color32::from_rgb(0x1D, 0x2A, 0x2A),
    },
    CaptionTemplatePreset {
        category_idx: 2,
        name: "Diary Line",
        sample: "My Story",
        font_family: "Segoe UI",
        font_size: 11.0,
        bold: false,
        italic: true,
        underline: true,
        case_mode: CaptionCaseMode::Title,
        preview_fg: Color32::from_rgb(0xFF, 0xDF, 0x9E),
        preview_bg: Color32::from_rgb(0x2A, 0x26, 0x1E),
    },
    CaptionTemplatePreset {
        category_idx: 2,
        name: "Bubble Pop",
        sample: "CUTE!",
        font_family: "Arial",
        font_size: 13.0,
        bold: true,
        italic: false,
        underline: false,
        case_mode: CaptionCaseMode::Upper,
        preview_fg: Color32::from_rgb(0xD4, 0xB8, 0xFF),
        preview_bg: Color32::from_rgb(0x25, 0x1E, 0x30),
    },
    // 3: Vlog
    CaptionTemplatePreset {
        category_idx: 3,
        name: "Daily Vlog",
        sample: "Daily Vlog",
        font_family: "CapCut Sans",
        font_size: 12.0,
        bold: true,
        italic: false,
        underline: false,
        case_mode: CaptionCaseMode::Original,
        preview_fg: Color32::WHITE,
        preview_bg: Color32::from_rgb(0x22, 0x26, 0x2B),
    },
    CaptionTemplatePreset {
        category_idx: 3,
        name: "Travel Note",
        sample: "JOURNEY",
        font_family: "Georgia",
        font_size: 12.0,
        bold: true,
        italic: true,
        underline: false,
        case_mode: CaptionCaseMode::Upper,
        preview_fg: Color32::from_rgb(0x98, 0xE2, 0xC6),
        preview_bg: Color32::from_rgb(0x1B, 0x26, 0x23),
    },
    CaptionTemplatePreset {
        category_idx: 3,
        name: "Creator Pro",
        sample: "Tutorial",
        font_family: "Segoe UI",
        font_size: 13.0,
        bold: true,
        italic: false,
        underline: false,
        case_mode: CaptionCaseMode::Title,
        preview_fg: Color32::from_rgb(0x7C, 0xD4, 0xFF),
        preview_bg: Color32::from_rgb(0x1B, 0x23, 0x2D),
    },
    CaptionTemplatePreset {
        category_idx: 3,
        name: "Podcast",
        sample: "speaker",
        font_family: "Arial",
        font_size: 11.0,
        bold: false,
        italic: false,
        underline: true,
        case_mode: CaptionCaseMode::Lower,
        preview_fg: Color32::from_rgb(0xF6, 0xD2, 0x8B),
        preview_bg: Color32::from_rgb(0x26, 0x23, 0x1D),
    },
];

/// Applies a [`CaptionTemplatePreset`] directly to `state.caption_style`.
pub(super) fn apply_caption_template_preset(
    state: &mut EditorWorkspaceState,
    preset: &CaptionTemplatePreset,
) {
    state.caption_style.font_family = preset.font_family.to_owned();
    state.caption_style.font_size = preset.font_size;
    state.caption_style.bold = preset.bold;
    state.caption_style.italic = preset.italic;
    state.caption_style.underline = preset.underline;
    state.caption_style.case_mode = preset.case_mode;
}

/// Exact CapCut 10.0 `Auto captions` spoken language list (50 languages matching live capture
/// `frame_006`..`frame_013` & `en.po`: `Auto detect`, `Arabic`, `Bengali`, `Burmese`, ..., `Telugu`).
const SPOKEN_LANGUAGES: [&str; 50] = [
    "Auto detect",
    "Arabic",
    "Bengali",
    "Burmese",
    "Chinese",
    "Dutch",
    "English",
    "French",
    "German",
    "Indonesian",
    "Italian",
    "Japanese",
    "Kazakh",
    "Korean",
    "Malay",
    "Filipino",
    "Polish",
    "Portuguese (Brazil)",
    "Romanian",
    "Russian",
    "Spanish (Latam)",
    "Thai",
    "Turkish",
    "Vietnamese",
    "Bulgarian",
    "Czech",
    "Hungarian",
    "Khmer",
    "Urdu",
    "Danish",
    "Finnish",
    "Hebrew",
    "Nepali",
    "Norwegian",
    "Punjabi",
    "Pashto",
    "Swedish",
    "Greek",
    "Azerbaijani",
    "Hausa",
    "Kurdish",
    "Swahili",
    "Ukrainian",
    "Sindhi",
    "Zulu",
    "Kannada",
    "Malayalam",
    "Marathi",
    "Tamil",
    "Telugu",
];

const LYRICS_LANGUAGES: [&str; 24] = [
    "English",
    "Arabic",
    "Bengali",
    "Burmese",
    "Chinese",
    "Dutch",
    "French",
    "German",
    "Indonesian",
    "Italian",
    "Japanese",
    "Kazakh",
    "Korean",
    "Malay",
    "Filipino",
    "Polish",
    "Portuguese (Brazil)",
    "Romanian",
    "Russian",
    "Spanish (Latam)",
    "Thai",
    "Turkish",
    "Vietnamese",
    "Swedish",
];

/// Exact CapCut 10.0 `Bilingual captions` target language list (24 entries matching live capture
/// `frame_017`..`frame_021`: `None`, `Arabic`, ..., `Portuguese (Brazil)`, `Romanian`, `Russian`,
/// `Spanish (Latam)`, `Thai`, `Turkish`, `Vietnamese`).
const BILINGUAL_LANGUAGES: [&str; 24] = [
    "None",
    "Arabic",
    "Bengali",
    "Burmese",
    "Chinese",
    "Dutch",
    "English",
    "French",
    "German",
    "Indonesian",
    "Italian",
    "Japanese",
    "Kazakh",
    "Korean",
    "Malay",
    "Filipino",
    "Polish",
    "Portuguese (Brazil)",
    "Romanian",
    "Russian",
    "Spanish (Latam)",
    "Thai",
    "Turkish",
    "Vietnamese",
];

/// Exact CapCut 10.0 `VEComboBox.qml` (`0x9333a6b`) + `CaptionRecognitionPanelView.qml` (`0x98ec658`)
/// metrics verified pixel-for-pixel against `media_1797378499962_d89086aa.png`:
/// `topMargin(6) + bottomMargin(6) + 6 * itemHeight(28) + 5 * spacing(4) = 200px`.
const COMBO_HEIGHT: f32 = 22.0;
const COMBO_RADIUS: u8 = 4;
const COMBO_TEXT_LEFT_MARGIN: f32 = 8.0;
const COMBO_POPUP_Y_OFFSET: f32 = 4.0;
const COMBO_POPUP_RADIUS: u8 = 6;
const COMBO_POPUP_TOP_PAD: f32 = 6.0;
const COMBO_POPUP_BOTTOM_PAD: f32 = 6.0;
const COMBO_POPUP_ITEM_HEIGHT: f32 = 28.0;
const COMBO_POPUP_ITEM_SPACING: f32 = 4.0;
const COMBO_POPUP_ITEM_PITCH: f32 = COMBO_POPUP_ITEM_HEIGHT + COMBO_POPUP_ITEM_SPACING;
const COMBO_POPUP_MAX_VISIBLE_ITEMS: usize = 6;
const COMBO_POPUP_CHECK_CENTER_X: f32 = 22.0; // `popupItemLeftMargin(8) + hook_28x28(28)/2`
const COMBO_POPUP_TEXT_LEFT_X: f32 = 36.0; // `popupItemLeftMargin(8) + hook_28x28(28)`

/// Exact CapCut 10.0 `CaptionRecognitionPanelView.qml` (`qml_0x98ec658.qml:235-303`) +
/// `VETextButton.qml` bottom bar metrics verified pixel-for-pixel against `media_1797391822905_1d85c431.png`:
/// `height = 38px`, `LVColor.Fill_Background_Level4` (`#303030`), `12×12` checkbox (`#505057` unchecked),
/// `6px` gap + `11px` label, `76×22` primary cyan `Generate` button (`topMargin = bottomMargin = 8`),
/// and flush top-right `31×12` solid `#1C1C1C` `◆ Pro` badge (`topMargin = -6`, `right = startBtn.right`).
const CAPTION_FOOTER_HEIGHT: f32 = 38.0;
const CAPTION_FOOTER_LEFT_MARGIN: f32 = 1.0;
const CAPTION_FOOTER_BG: Color32 = Color32::from_rgb(0x30, 0x30, 0x30);
const CAPTION_FOOTER_CHECKBOX_SIZE: f32 = 12.0;
const CAPTION_FOOTER_CHECKBOX_GAP: f32 = 6.0;
const CAPTION_FOOTER_CHECKBOX_UNCHECKED_BG: Color32 = Color32::from_rgb(0x50, 0x50, 0x57);
const CAPTION_GENERATE_MIN_WIDTH: f32 = 76.0;
const CAPTION_GENERATE_HEIGHT: f32 = 22.0;
const CAPTION_GENERATE_V_MARGIN: f32 = 8.0;
const CAPTION_PRO_BADGE_MIN_WIDTH: f32 = 31.0;
const CAPTION_PRO_BADGE_HEIGHT: f32 = 12.0;
const CAPTION_PRO_BADGE_TOP_OFFSET: f32 = -6.0;
const CAPTION_PRO_BADGE_BG: Color32 = Color32::from_rgb(0x1C, 0x1C, 0x1C);
const CAPTION_PRO_BADGE_BORDER: Color32 = Color32::from_rgb(0x24, 0x24, 0x24);

/// Exact CapCut 10.0 `VESwitchButton` metrics for `Identify filler words` verified pixel-for-pixel
/// against `media_1797394432248_d432b08c.png` (ON) & `media_1797391822905_1d85c431.png` (OFF),
/// plus fresh default `false` (`VECreator.dll` `0x1866f388b` + `0x1867187f6`:
/// `QSettings("auto_caption.ini").value("filterWords", false)`).
const AUTO_CAPTION_FILTER_WORDS_DEFAULT: bool = false;
const FILLER_SWITCH_WIDTH: f32 = 36.0;
const FILLER_SWITCH_HEIGHT: f32 = 16.0;
const FILLER_SWITCH_RADIUS: u8 = 8;
const FILLER_SWITCH_KNOB_RADIUS: f32 = 4.0;
const FILLER_SWITCH_KNOB_INSET: f32 = 8.0;
const FILLER_SWITCH_OFF_BG: Color32 = Color32::from_rgb(0x4F, 0x4F, 0x4F);
const FILLER_SWITCH_OFF_HOVER_BG: Color32 = Color32::from_rgb(0x5C, 0x5C, 0x5E);
const FILLER_SWITCH_ON_BG: Color32 = Color32::from_rgb(0x00, 0xC1, 0xCD);
const FILLER_SWITCH_ON_HOVER_BG: Color32 = Color32::from_rgb(0x14, 0xD2, 0xDE);

/// Path to AlurStudio's `auto_caption.ini` config file, mirroring CapCut 10.0's
/// `%LOCALAPPDATA%\CapCut\User Data\Config\auto_caption.ini` (`VECreator.dll` `0x18eaa0510`).
fn auto_caption_config_path() -> Option<std::path::PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|base| {
        std::path::PathBuf::from(base)
            .join("AlurStudio")
            .join("User Data")
            .join("Config")
            .join("auto_caption.ini")
    })
}

/// Loads `filterWords` from an INI file (`[General]\nfilterWords=true|false`), defaulting to
/// `false` (OFF) on fresh install (`VECreator.dll` `0x1867187f6`).
fn load_filter_words_from_ini(path: &std::path::Path) -> bool {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return AUTO_CAPTION_FILTER_WORDS_DEFAULT;
    };
    let mut in_general = true;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(';') || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_general = trimmed[1..trimmed.len() - 1].trim().eq_ignore_ascii_case("General");
            continue;
        }
        if !in_general {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            if k.trim().eq_ignore_ascii_case("filterWords") {
                let val = v.trim();
                return val.eq_ignore_ascii_case("true") || val == "1";
            }
        }
    }
    AUTO_CAPTION_FILTER_WORDS_DEFAULT
}

/// Persists `filterWords=true|false` under `[General]` in `auto_caption.ini`
/// (`VECreator.dll` `0x1820556e2 -> 0x1867297c0`), preserving any other keys in the file.
fn save_filter_words_to_ini(path: &std::path::Path, enabled: bool) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let val_str = if enabled { "true" } else { "false" };
    let existing = std::fs::read_to_string(path).unwrap_or_default();
    let mut lines: Vec<String> = existing.lines().map(ToOwned::to_owned).collect();
    let mut in_general = false;
    let mut has_general = false;
    let mut general_insert_idx: Option<usize> = None;
    let mut updated = false;

    for (idx, line) in lines.iter_mut().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_general && general_insert_idx.is_none() {
                general_insert_idx = Some(idx);
            }
            in_general = trimmed[1..trimmed.len() - 1].trim().eq_ignore_ascii_case("General");
            if in_general {
                has_general = true;
            }
            continue;
        }
        if in_general {
            if let Some((k, _)) = trimmed.split_once('=') {
                if k.trim().eq_ignore_ascii_case("filterWords") {
                    *line = format!("filterWords={val_str}");
                    updated = true;
                    break;
                }
            }
        }
    }

    if !updated {
        if has_general {
            let pos = general_insert_idx.unwrap_or(lines.len());
            lines.insert(pos, format!("filterWords={val_str}"));
        } else {
            if !lines.is_empty() && !lines.last().is_some_and(|l| l.trim().is_empty()) {
                lines.push(String::new());
            }
            lines.push("[General]".to_owned());
            lines.push(format!("filterWords={val_str}"));
        }
    }

    let mut out = lines.join("\n");
    out.push('\n');
    let _ = std::fs::write(path, out);
}

/// Computes exact CapCut 10.0 `VEComboBox.qml:195-198` `preparePopupHeight()` for `item_count` rows.
#[must_use]
fn compute_combo_popup_height(item_count: usize) -> f32 {
    let visible = item_count.clamp(1, COMBO_POPUP_MAX_VISIBLE_ITEMS);
    COMBO_POPUP_TOP_PAD
        + COMBO_POPUP_BOTTOM_PAD
        + (visible as f32) * COMBO_POPUP_ITEM_HEIGHT
        + (visible.saturating_sub(1) as f32) * COMBO_POPUP_ITEM_SPACING
}

/// Returns the visible `(canonical_index, label)` rows for the `Bilingual captions` dropdown,
/// matching CapCut 10.0 `updateBilingualLanguageListWhenLanguageIndexChanged`: omits the selected
/// `Spoken language` (when not `"Auto detect"`) while keeping `"None"` at index 0.
#[must_use]
fn filtered_bilingual_options(spoken_lang: &str) -> Vec<(usize, &'static str)> {
    BILINGUAL_LANGUAGES
        .iter()
        .enumerate()
        .filter(|&(idx, &lang)| idx == 0 || spoken_lang == "Auto detect" || lang != spoken_lang)
        .map(|(idx, &lang)| (idx, lang))
        .collect()
}

/// CapCut 10.0 `CaptionRecognitionPanelView.qml:678-685`:
/// `if (["Auto", "en-US", "zh-CN"].includes(viewModel.languageSelectedServerParam))`
#[must_use]
pub(super) fn spoken_language_supports_filler_words(lang: &str) -> bool {
    matches!(lang, "Auto detect" | "English" | "Chinese")
}

/// Renders the left navigation tree when `MediaMainTab::Captions` is active.
pub(super) fn render_captions_left_tree(
    ui: &mut egui::Ui,
    tree_rect: Rect,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let nav_id = egui::Id::NULL.with("ed_cap_nav_idx");
    let tpl_exp_id = egui::Id::NULL.with("ed_cap_tpl_exp");
    let tpl_sub_id = egui::Id::NULL.with("ed_cap_tpl_sub");
    let scroll_id = egui::Id::NULL.with("ed_cap_tree_scroll");

    let mut active_nav = ui.ctx().data(|d| d.get_temp::<usize>(nav_id)).unwrap_or(0).min(3);
    let mut tpl_exp = ui.ctx().data(|d| d.get_temp::<bool>(tpl_exp_id)).unwrap_or(false);
    let mut tpl_sub = ui.ctx().data(|d| d.get_temp::<usize>(tpl_sub_id)).unwrap_or(0).min(3);
    let mut scroll_y = ui.ctx().data(|d| d.get_temp::<f32>(scroll_id)).unwrap_or(0.0);

    let extra_rows = if tpl_exp { CAPTION_TEMPLATE_CATEGORIES.len() } else { 0 };
    let total_h = 15.0 + ((CAPTION_NAV_ITEMS.len() + extra_rows) as f32) * 32.0;
    let max_scroll = (total_h - tree_rect.height()).max(0.0);
    if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| tree_rect.contains(p))) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.1 {
            scroll_y = (scroll_y - dy).clamp(0.0, max_scroll);
        }
    } else {
        scroll_y = scroll_y.clamp(0.0, max_scroll);
    }
    ui.ctx().data_mut(|d| d.insert_temp(scroll_id, scroll_y));

    ui.scope_builder(egui::UiBuilder::new().max_rect(tree_rect), |ui| {
        ui.set_clip_rect(tree_rect);
        let mut y = (tree_rect.min.y + 15.0 - scroll_y).round();
        let row_x = (tree_rect.min.x + 8.0).round();
        let row_w = (tree_rect.width() - 16.0).max(40.0);

        for (idx, &label) in CAPTION_NAV_ITEMS.iter().enumerate() {
            let row_rect = Rect::from_min_size(Pos2::new(row_x, y), Vec2::new(row_w, 24.0));
            let hit = row_rect.intersect(tree_rect);
            let resp = if hit.is_positive() {
                ui.interact(hit, egui::Id::NULL.with(("ed_cap_nav", idx)), Sense::click())
            } else {
                ui.interact(Rect::NOTHING, egui::Id::NULL.with(("ed_cap_nav", idx)), Sense::hover())
            };
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.clicked() {
                if idx == 1 {
                    tpl_exp = !tpl_exp;
                    ui.ctx().data_mut(|d| d.insert_temp(tpl_exp_id, tpl_exp));
                }
                active_nav = idx;
                ui.ctx().data_mut(|d| d.insert_temp(nav_id, active_nav));
            }

            let is_active = active_nav == idx;
            let bg = if resp.hovered() {
                Color32::from_rgb(0x45, 0x45, 0x48)
            } else {
                rgb(EditorPalette::TREE_GROUP_BG)
            };
            ui.painter().rect_filled(row_rect, CornerRadius::same(4), bg);
            let fg = if is_active {
                rgb(EditorPalette::BRAND_CYAN)
            } else {
                rgb(EditorPalette::TEXT_PRIMARY)
            };
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(row_rect.min.x + 8.0, row_rect.center().y.round()),
                label,
                11.0,
                if is_active { CtWeight::Medium } else { CtWeight::Regular },
                fg,
                bg,
            );
            if idx == 1 {
                paint_chevron(
                    ui.painter(),
                    Pos2::new(row_rect.max.x - 11.0, row_rect.center().y.round()),
                    tpl_exp,
                    if is_active {
                        rgb(EditorPalette::BRAND_CYAN)
                    } else {
                        Color32::from_rgb(0x8E, 0x8E, 0x94)
                    },
                );
            }
            y += 32.0;

            if idx == 1 && tpl_exp {
                for (si, &sub) in CAPTION_TEMPLATE_CATEGORIES.iter().enumerate() {
                    let s_rect = Rect::from_min_size(Pos2::new(row_x, y), Vec2::new(row_w, 24.0));
                    let s_hit = s_rect.intersect(tree_rect);
                    let s_resp = if s_hit.is_positive() {
                        ui.interact(s_hit, egui::Id::NULL.with(("ed_cap_tpl_c", si)), Sense::click())
                    } else {
                        ui.interact(Rect::NOTHING, egui::Id::NULL.with(("ed_cap_tpl_c", si)), Sense::hover())
                    };
                    if s_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if s_resp.clicked() {
                        active_nav = 1;
                        tpl_sub = si;
                        ui.ctx().data_mut(|d| {
                            d.insert_temp(nav_id, active_nav);
                            d.insert_temp(tpl_sub_id, tpl_sub);
                        });
                    }
                    let sub_active = active_nav == 1 && tpl_sub == si;
                    let sbg = if sub_active {
                        let c = if s_resp.hovered() {
                            Color32::from_rgb(0x45, 0x45, 0x48)
                        } else {
                            rgb(EditorPalette::TREE_ACTIVE_BG)
                        };
                        ui.painter().rect_filled(s_rect, CornerRadius::same(4), c);
                        c
                    } else if s_resp.hovered() {
                        let c = Color32::from_rgb(0x2A, 0x2A, 0x2E);
                        ui.painter().rect_filled(s_rect, CornerRadius::same(4), c);
                        c
                    } else {
                        rgb(EditorPalette::PANEL_BG)
                    };
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(s_rect.min.x + 16.0, s_rect.center().y.round()),
                        sub,
                        11.0,
                        if sub_active { CtWeight::Medium } else { CtWeight::Regular },
                        if sub_active {
                            rgb(EditorPalette::BRAND_CYAN)
                        } else {
                            Color32::from_rgb(0xC0, 0xC0, 0xC6)
                        },
                        sbg,
                    );
                    y += 32.0;
                }
            }
        }
    });
}

/// Renders the right-hand `Captions` tab panel content inside `content_rect`.
#[allow(clippy::too_many_arguments)]
pub(super) fn render_captions_panel_content(
    ui: &mut egui::Ui,
    content_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
) {
    let nav_id = egui::Id::NULL.with("ed_cap_nav_idx");
    let active_nav = ui.ctx().data(|d| d.get_temp::<usize>(nav_id)).unwrap_or(0).min(3);

    if active_nav == 1 {
        render_caption_templates_panel(
            ui,
            content_rect,
            state,
            ui_state,
            cleartype_text,
            panel_bg,
            now,
        );
        return;
    }
    if active_nav == 3 {
        render_local_captions_panel(
            ui,
            content_rect,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            uv,
            now,
        );
        return;
    }

    render_auto_captions_or_lyrics_panel(
        ui,
        content_rect,
        state,
        ui_state,
        editor_icons,
        cleartype_text,
        panel_bg,
        uv,
        now,
        active_nav == 2,
    );
}

/// Renders the real interactive `Captions > Templates` preset grid filtered by the active
/// left-tree category (`Trending`, `Basic`, `Cute`, `Vlog`), applying `CaptionStyle` live.
fn render_caption_templates_panel(
    ui: &mut egui::Ui,
    content_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    now: f64,
) {
    let tpl_sub_id = egui::Id::NULL.with("ed_cap_tpl_sub");
    let active_cat = ui.ctx().data(|d| d.get_temp::<usize>(tpl_sub_id)).unwrap_or(0).min(3);
    let scroll_id = egui::Id::NULL.with(("ed_cap_tpl_scroll", active_cat));
    let mut scroll_y = ui.ctx().data(|d| d.get_temp::<f32>(scroll_id)).unwrap_or(0.0);

    let presets: Vec<&CaptionTemplatePreset> = CAPTION_TEMPLATE_PRESETS
        .iter()
        .filter(|p| p.category_idx == active_cat)
        .collect();

    let pad_x = 12.0;
    let gap = 8.0;
    let cols = 2usize;
    let inner_w = (content_rect.width() - pad_x * 2.0).max(120.0);
    let card_w = ((inner_w - gap) * 0.5).floor().max(64.0);
    let card_h = 66.0;
    let label_h = 18.0;
    let row_pitch = card_h + label_h + 10.0;
    let rows = presets.len().div_ceil(cols);
    let header_h = 26.0;
    let total_h = header_h + (rows as f32) * row_pitch + 12.0;
    let max_scroll = (total_h - content_rect.height()).max(0.0);

    if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| content_rect.contains(p))) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.1 {
            scroll_y = (scroll_y - dy).clamp(0.0, max_scroll);
        }
    } else {
        scroll_y = scroll_y.clamp(0.0, max_scroll);
    }
    ui.ctx().data_mut(|d| d.insert_temp(scroll_id, scroll_y));

    ui.scope_builder(egui::UiBuilder::new().max_rect(content_rect), |ui| {
        ui.set_clip_rect(content_rect);
        let cat_title = CAPTION_TEMPLATE_CATEGORIES[active_cat];
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new((content_rect.min.x + pad_x).round(), (content_rect.min.y + 14.0 - scroll_y).round()),
            cat_title,
            11.0,
            CtWeight::SemiBold,
            Color32::from_rgb(0xE8, 0xE8, 0xEC),
            panel_bg,
        );

        for (i, preset) in presets.iter().enumerate() {
            let col = i % cols;
            let row = i / cols;
            let x = (content_rect.min.x + pad_x + (col as f32) * (card_w + gap)).round();
            let y = (content_rect.min.y + header_h + 4.0 + (row as f32) * row_pitch - scroll_y).round();
            let card_r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(card_w, card_h));
            let hit = card_r.intersect(content_rect);
            let resp = if hit.is_positive() {
                ui.interact(
                    hit,
                    egui::Id::NULL.with(("ed_cap_tpl_card", active_cat, i)),
                    Sense::click(),
                )
            } else {
                ui.interact(
                    Rect::NOTHING,
                    egui::Id::NULL.with(("ed_cap_tpl_card", active_cat, i)),
                    Sense::hover(),
                )
            };
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let is_active = state.caption_style.font_family == preset.font_family
                && (state.caption_style.font_size - preset.font_size).abs() < 0.05
                && state.caption_style.bold == preset.bold
                && state.caption_style.italic == preset.italic
                && state.caption_style.underline == preset.underline
                && state.caption_style.case_mode == preset.case_mode;

            let border_col = if is_active {
                rgb(EditorPalette::BRAND_CYAN)
            } else if resp.hovered() {
                Color32::from_rgb(0x64, 0x64, 0x6C)
            } else {
                Color32::from_rgb(0x36, 0x36, 0x3B)
            };
            ui.painter().rect(
                card_r,
                CornerRadius::same(6),
                preset.preview_bg,
                Stroke::new(if is_active { 1.5 } else { 1.0 }, border_col),
                StrokeKind::Inside,
            );
            let weight = if preset.bold { CtWeight::SemiBold } else { CtWeight::Regular };
            cleartype_text.paint_center_w(
                ui,
                card_r.center().round(),
                preset.sample,
                12.5,
                weight,
                preset.preview_fg,
                preset.preview_bg,
            );
            if preset.underline {
                let sw = cleartype_text.measure_width(
                    ui,
                    preset.sample,
                    12.5,
                    weight,
                    preset.preview_fg,
                    preset.preview_bg,
                );
                let uy = (card_r.center().y + 7.0).round();
                ui.painter().line_segment(
                    [
                        Pos2::new((card_r.center().x - sw * 0.5).round(), uy),
                        Pos2::new((card_r.center().x + sw * 0.5).round(), uy),
                    ],
                    Stroke::new(1.2, preset.preview_fg),
                );
            }
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(x + 2.0, (card_r.max.y + 10.0).round()),
                preset.name,
                10.5,
                CtWeight::Regular,
                if is_active {
                    rgb(EditorPalette::BRAND_CYAN)
                } else {
                    Color32::from_rgb(0xC2, 0xC2, 0xC8)
                },
                panel_bg,
            );
            if resp.clicked() {
                apply_caption_template_preset(state, preset);
                ui_state.show_timeline_toast(format!("Applied template: {}", preset.name), now);
            }
        }
    });
}

/// Shared CapCut 10.0 `Local captions` / `Captions > Add captions` panel: renders the dashed
/// `Import file` dropzone (`SRT, LRC, and ASS`) and parses imported files directly onto the Timeline.
#[allow(clippy::too_many_arguments)]
pub(super) fn render_local_captions_panel(
    ui: &mut egui::Ui,
    content_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
    now: f64,
) {
    let left_x = (content_rect.min.x + 14.0).round();
    let inner_w = (content_rect.width() - 28.0).max(160.0);
    let drop_rect = Rect::from_min_size(
        Pos2::new(left_x, (content_rect.min.y + 15.0).round()),
        Vec2::new(inner_w, 138.0),
    );
    if render_import_dropzone(
        ui,
        drop_rect,
        "ed_cap_import_dropzone",
        "Import file",
        "Supported file formats: SRT, LRC, and ASS",
        editor_icons,
        cleartype_text,
        uv,
    ) {
        import_caption_file_into_state(state, ui_state, now);
    }
}

/// Opens the native Win32 caption file picker, parses `.srt`/`.lrc`/`.ass`, and adds clips to Timeline.
fn import_caption_file_into_state(
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    now: f64,
) {
    let Some(path) = super::media_context_menu::pick_single_file_win32(
        "Import caption file",
        "Caption Files (*.srt;*.lrc;*.ass)\0*.srt;*.lrc;*.ass\0All Files (*.*)\0*.*\0\0",
    ) else {
        return;
    };
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_else(|| "srt".to_owned());
    let Ok(raw) = std::fs::read_to_string(&path) else {
        ui_state.show_timeline_toast(
            "Couldn't import caption file. The format of current caption file couldn't be recognized. Check the caption file and try again.",
            now,
        );
        return;
    };
    let parsed = parse_subtitle_file_content(&ext, &raw);
    if parsed.is_empty() {
        ui_state.show_timeline_toast(
            "Couldn't import caption file. The format of current caption file couldn't be recognized. Check the caption file and try again.",
            now,
        );
        return;
    }
    let count = state.apply_generated_captions(parsed, false);
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("captions");
    ui_state.show_timeline_toast(format!("Imported {count} captions from {name}"), now);
}

/// Renders the `Text > Generate AI font` panel (`AIFontGeneratorView` in `NewTextInspector.qml`).
pub(super) fn render_generate_ai_font_panel(
    ui: &mut egui::Ui,
    content_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    now: f64,
) {
    let left_x = (content_rect.min.x + 14.0).round();
    let inner_w = (content_rect.width() - 28.0).max(160.0);
    let prompt_id = egui::Id::NULL.with("ed_txt_aifont_prompt");
    let mut prompt = ui
        .ctx()
        .data(|d| d.get_temp::<String>(prompt_id))
        .unwrap_or_default();

    let mut y = (content_rect.min.y + 16.0).round();
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, (y + 8.0).round()),
        "Generate AI font",
        12.0,
        CtWeight::SemiBold,
        Color32::from_rgb(0xE8, 0xE8, 0xEC),
        panel_bg,
    );
    y += 26.0;
    let box_rect = Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(inner_w, 84.0));
    ui.painter().rect(
        box_rect,
        CornerRadius::same(6),
        Color32::from_rgb(0x28, 0x28, 0x2B),
        Stroke::new(1.0, Color32::from_rgb(0x36, 0x36, 0x3B)),
        StrokeKind::Inside,
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(box_rect.shrink(8.0)), |ui| {
        ui.add(
            egui::TextEdit::multiline(&mut prompt)
                .frame(egui::Frame::NONE)
                .desired_width(inner_w - 16.0)
                .desired_rows(3)
                .hint_text("Describe your font style (e.g. neon 3D chrome, brush calligraphy)..."),
        );
    });
    ui.ctx().data_mut(|d| d.insert_temp(prompt_id, prompt.clone()));

    let btn_r = Rect::from_min_size(Pos2::new((left_x + inner_w - 92.0).round(), y + 98.0), Vec2::new(92.0, 28.0));
    let r = ui.interact(btn_r, egui::Id::NULL.with("ed_txt_aifont_gen"), Sense::click());
    let bg = if r.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        rgb(EditorPalette::BRAND_CYAN_HOVER)
    } else {
        rgb(EditorPalette::BRAND_CYAN)
    };
    ui.painter().rect_filled(btn_r, CornerRadius::same(5), bg);
    cleartype_text.paint_center_w(
        ui,
        btn_r.center().round(),
        "Generate",
        12.0,
        CtWeight::SemiBold,
        Color32::WHITE,
        bg,
    );
    if r.clicked() {
        let trimmed = prompt.trim();
        if trimmed.is_empty() {
            ui_state.show_toast("Enter a prompt to generate an AI font", now);
        } else {
            let fid = state.add_saved_ai_font(trimmed, super::media_import::local_time_hms());
            if let Some(created_font) = state.saved_ai_fonts.iter().find(|f| f.id == fid).cloned() {
                if let Some(clip) = state.selected_text_clip_mut() {
                    super::text_yours_ui::apply_saved_ai_font_to_clip(clip, &created_font, false);
                    ui_state.reset_player_cache();
                }
            }
            ui_state.show_toast(format!("Generated AI font: {trimmed}"), now);
        }
    }
}

/// Shared CapCut 10.0 `CaptionRecognitionPanelView.qml` (`qml_0x98ec658.qml`) panel used by
/// BOTH `Text > Auto captions` and `Captions > Auto captions` (plus `Captions > Auto lyrics`).
#[allow(clippy::too_many_arguments)]
pub(super) fn render_auto_captions_or_lyrics_panel(
    ui: &mut egui::Ui,
    content_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
    is_lyrics: bool,
) {
    let left_x = (content_rect.min.x + CAPTION_FOOTER_LEFT_MARGIN + 12.0).round();
    let right_x = (content_rect.max.x - 12.0).round();
    let inner_w = (right_x - left_x).max(160.0);

    let spoken_id = egui::Id::NULL.with("ed_cap_spoken_idx");
    let lyrics_id = egui::Id::NULL.with("ed_cap_lyrics_idx");
    let bilingual_id = egui::Id::NULL.with("ed_cap_bilingual_idx");
    let filler_id = egui::Id::NULL.with("ed_cap_filler");
    let filler_loaded_id = egui::Id::NULL.with("ed_cap_filler_loaded");
    let delete_id = egui::Id::NULL.with(if is_lyrics { "ed_cap_del_lyrics" } else { "ed_cap_delete_cur" });
    let open_pop_id = egui::Id::NULL.with("ed_cap_open_pop");
    let last_mode_id = egui::Id::NULL.with("ed_cap_last_mode");

    let spoken_idx = ui.ctx().data(|d| d.get_temp::<usize>(spoken_id)).unwrap_or(0).min(SPOKEN_LANGUAGES.len() - 1);
    let lyrics_idx = ui.ctx().data(|d| d.get_temp::<usize>(lyrics_id)).unwrap_or(0).min(LYRICS_LANGUAGES.len() - 1);
    let mut bilingual_idx = ui.ctx().data(|d| d.get_temp::<usize>(bilingual_id)).unwrap_or(0).min(BILINGUAL_LANGUAGES.len() - 1);
    let mut filler_on = if ui.ctx().data(|d| d.get_temp::<bool>(filler_loaded_id)).unwrap_or(false) {
        ui.ctx()
            .data(|d| d.get_temp::<bool>(filler_id))
            .unwrap_or(AUTO_CAPTION_FILTER_WORDS_DEFAULT)
    } else {
        let initial = auto_caption_config_path()
            .as_deref()
            .map_or(AUTO_CAPTION_FILTER_WORDS_DEFAULT, load_filter_words_from_ini);
        ui.ctx().data_mut(|d| {
            d.insert_temp(filler_loaded_id, true);
            d.insert_temp(filler_id, initial);
        });
        initial
    };
    let mut delete_cur = ui.ctx().data(|d| d.get_temp::<bool>(delete_id)).unwrap_or(false);
    let last_mode = ui.ctx().data(|d| d.get_temp::<bool>(last_mode_id)).unwrap_or(is_lyrics);
    let mut open_pop = if last_mode != is_lyrics {
        ui.ctx().data_mut(|d| {
            d.insert_temp(last_mode_id, is_lyrics);
            d.insert_temp(open_pop_id, 0usize);
        });
        0
    } else {
        ui.ctx().data(|d| d.get_temp::<usize>(open_pop_id)).unwrap_or(0)
    };

    // Enforce CapCut 10.0 `CaptionRecognitionPanelView.qml` invariants:
    // 1. `Identify filler words` row only shown for `Auto detect`, `English`, `Chinese`
    //    (hiding the row preserves the persisted `auto_caption.ini` toggle state when returning).
    let spoken_lang = SPOKEN_LANGUAGES[spoken_idx];
    let show_filler_row = !is_lyrics && spoken_language_supports_filler_words(spoken_lang);
    // 2. `updateBilingualLanguageListWhenLanguageIndexChanged`: bilingual cannot duplicate spoken language.
    //    Note: `Bilingual captions` stays enabled even when `Identify filler words` is ON
    //    (`CaptionRecognitionPanelView.qml:483-526` + `media_1797394432248_d432b08c.png`;
    //    `pc_caption_menu_bio_no` only applies in Panel 2 `MassEditHeaderView.qml:434,455`).
    if !is_lyrics && bilingual_idx > 0 && BILINGUAL_LANGUAGES[bilingual_idx] == spoken_lang {
        bilingual_idx = 0;
        ui.ctx().data_mut(|d| d.insert_temp(bilingual_id, 0usize));
    }

    let (lang_label, lang_opts, lang_idx, lang_state_id, chk_lbl, gen_lbl): (
        &str,
        &[&str],
        usize,
        egui::Id,
        &str,
        &str,
    ) = if is_lyrics {
        (
            "Lyrics language",
            &LYRICS_LANGUAGES,
            lyrics_idx,
            lyrics_id,
            "Delete current lyrics",
            "Generate lyrics",
        )
    } else {
        (
            "Spoken language",
            &SPOKEN_LANGUAGES,
            spoken_idx,
            spoken_id,
            "Delete current captions",
            "Generate",
        )
    };

    // Exact `CaptionRecognitionPanelView.qml:235-246`: bottom bar height `38`, `leftMargin: 1`
    // (preserves the 1px `#070709` vertical tree divider), `LVColor.Fill_Background_Level4` (`#303030`),
    // and exact `rightBottomRadius: 8` (`EditorLayoutMetrics::PANEL_RADIUS`).
    let footer_h = CAPTION_FOOTER_HEIGHT;
    let body_rect = Rect::from_min_max(
        content_rect.min,
        Pos2::new(content_rect.max.x, (content_rect.max.y - footer_h).max(content_rect.min.y)),
    );
    let footer_rect = Rect::from_min_max(
        Pos2::new((content_rect.min.x + CAPTION_FOOTER_LEFT_MARGIN).min(content_rect.max.x), body_rect.max.y),
        content_rect.max,
    );

    let mut spoken_rect = Rect::NOTHING;
    let mut bilingual_rect = Rect::NOTHING;

    // Pre-compute the active dropdown popup rect so overlapping controls underneath (`Generate`,
    // `Delete current captions`, `Identify filler words`, Timeline toolbar/ruler/clips) never
    // receive leaked clicks when the Bilingual or Spoken popup floats above them (`media_1797378990868_63f8378b.png`).
    let prev_pop_rect_id = egui::Id::NULL.with("ed_cap_open_pop_rect");
    let prev_pop_rect = if open_pop != 0 {
        ui.ctx()
            .data(|d| d.get_temp::<Rect>(prev_pop_rect_id))
            .unwrap_or(Rect::NOTHING)
    } else {
        Rect::NOTHING
    };
    let pointer_over_open_popup = prev_pop_rect.is_positive()
        && ui.input(|i| {
            i.pointer
                .interact_pos()
                .or_else(|| i.pointer.hover_pos())
                .is_some_and(|p| prev_pop_rect.contains(p))
        });
    if pointer_over_open_popup {
        ui_state.media_click_over_popup = true;
    }

    // Exact `FusionUI.dll` & `VEComboBox.qml` tokens: `LVColor.Black5` (`#343337`) combo fill
    // (`hoverColor: defaultColor`), `LVColor.Black4` (`#29292D`) 1px border.
    let combo_idle_bg = Color32::from_rgb(0x34, 0x33, 0x37);
    let combo_hover_bg = Color32::from_rgb(0x34, 0x33, 0x37);
    let combo_border = Color32::from_rgb(0x29, 0x29, 0x2D);

    let mut opened_now = false;
    ui.scope_builder(egui::UiBuilder::new().max_rect(body_rect), |ui| {
        ui.set_clip_rect(body_rect);
        let mut y = (body_rect.min.y + 16.0).round();
        let lbl_fg = Color32::from_rgb(0xE8, 0xE8, 0xEC);

        // 1. `Spoken language` / `Lyrics language` + full-width `VEComboBox` (`height: 22`, `radius: 4`).
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(left_x, (y + 7.0).round()),
            lang_label,
            11.0,
            CtWeight::SemiBold,
            lbl_fg,
            panel_bg,
        );
        y += 24.0;
        let sp_r = Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(inner_w, COMBO_HEIGHT));
        spoken_rect = sp_r;
        let sp_resp = ui.interact(sp_r, egui::Id::NULL.with(("ed_cap_sp_combo", is_lyrics)), Sense::click());
        if sp_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if sp_resp.clicked() {
            open_pop = if open_pop == 1 { 0 } else { 1 };
            opened_now = open_pop == 1;
            ui.ctx().data_mut(|d| d.insert_temp(open_pop_id, open_pop));
        }
        let sp_bg = if sp_resp.hovered() || open_pop == 1 {
            combo_hover_bg
        } else {
            combo_idle_bg
        };
        ui.painter().rect(
            sp_r,
            CornerRadius::same(COMBO_RADIUS),
            sp_bg,
            Stroke::new(1.0, combo_border),
            StrokeKind::Inside,
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new((sp_r.min.x + COMBO_TEXT_LEFT_MARGIN).round(), sp_r.center().y.round()),
            lang_opts[lang_idx],
            11.0,
            CtWeight::Regular,
            Color32::WHITE,
            sp_bg,
        );
        paint_chevron(
            ui.painter(),
            Pos2::new((sp_r.max.x - 9.0).round(), sp_r.center().y.round()),
            open_pop == 1,
            Color32::from_rgb(0xC8, 0xC8, 0xD0),
        );
        y += COMBO_HEIGHT + 24.0;

        if !is_lyrics {
            // 2. `Bilingual captions ◆` + full-width `VEComboBox` (`height: 22`, stays enabled
            //    regardless of `Identify filler words`, matching `CaptionRecognitionPanelView.qml:483-526`).
            let bi_cy = (y + 7.0).round();
            let bw = cleartype_text.measure_width(ui, "Bilingual captions", 11.0, CtWeight::SemiBold, lbl_fg, panel_bg);
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(left_x, bi_cy),
                "Bilingual captions",
                11.0,
                CtWeight::SemiBold,
                lbl_fg,
                panel_bg,
            );
            ui.painter().image(
                editor_icons.proj_vip_diamond.id(),
                Rect::from_min_size(Pos2::new((left_x + bw + 4.0).round(), (bi_cy - 6.0).round()), Vec2::splat(13.0)),
                uv,
                Color32::WHITE,
            );
            y += 30.0;
            let bi_r = Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(inner_w, COMBO_HEIGHT));
            bilingual_rect = bi_r;
            let bi_sense = if pointer_over_open_popup { Sense::hover() } else { Sense::click() };
            let bi_resp = ui.interact(bi_r, egui::Id::NULL.with("ed_cap_bi_combo"), bi_sense);
            if bi_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if bi_resp.clicked() {
                open_pop = if open_pop == 2 { 0 } else { 2 };
                opened_now = open_pop == 2;
                ui.ctx().data_mut(|d| d.insert_temp(open_pop_id, open_pop));
            }
            let bi_bg = if bi_resp.hovered() || open_pop == 2 {
                combo_hover_bg
            } else {
                combo_idle_bg
            };
            ui.painter().rect(
                bi_r,
                CornerRadius::same(COMBO_RADIUS),
                bi_bg,
                Stroke::new(1.0, combo_border),
                StrokeKind::Inside,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new((bi_r.min.x + COMBO_TEXT_LEFT_MARGIN).round(), bi_r.center().y.round()),
                BILINGUAL_LANGUAGES[bilingual_idx],
                11.0,
                CtWeight::Regular,
                Color32::WHITE,
                bi_bg,
            );
            paint_chevron(
                ui.painter(),
                Pos2::new((bi_r.max.x - 9.0).round(), bi_r.center().y.round()),
                open_pop == 2,
                Color32::from_rgb(0xC8, 0xC8, 0xD0),
            );
            y += COMBO_HEIGHT + 24.0;

            // 3. `Identify filler words ◆` + CapCut 10.0 `VESwitchButton` (`qml_0x98ec658.qml:676-749`,
            //    `36×16`, `radius: 8`, OFF `#4F4F4F` / ON `#00C1CD`, `8×8` white knob at `±8px` inset;
            //    fresh default `false`, persisted in `auto_caption.ini`; only visible for
            //    `Auto detect`, `English`, `Chinese`).
            if show_filler_row {
                let fl_cy = (y + 11.0).round();
                let fw = cleartype_text.measure_width(ui, "Identify filler words", 11.0, CtWeight::SemiBold, lbl_fg, panel_bg);
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(left_x, fl_cy),
                    "Identify filler words",
                    11.0,
                    CtWeight::SemiBold,
                    lbl_fg,
                    panel_bg,
                );
                ui.painter().image(
                    editor_icons.proj_vip_diamond.id(),
                    Rect::from_min_size(Pos2::new((left_x + fw + 4.0).round(), (fl_cy - 6.5).round()), Vec2::splat(13.0)),
                    uv,
                    Color32::WHITE,
                );
                let sw_r = Rect::from_min_size(
                    Pos2::new(
                        (right_x - FILLER_SWITCH_WIDTH).round(),
                        (fl_cy - FILLER_SWITCH_HEIGHT * 0.5).round(),
                    ),
                    Vec2::new(FILLER_SWITCH_WIDTH, FILLER_SWITCH_HEIGHT),
                );
                let sw_resp = ui.interact(
                    sw_r,
                    egui::Id::NULL.with("ed_cap_filler_sw"),
                    if pointer_over_open_popup { Sense::hover() } else { Sense::click() },
                );
                if sw_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if sw_resp.clicked() {
                    filler_on = !filler_on;
                    ui.ctx().data_mut(|d| {
                        d.insert_temp(filler_id, filler_on);
                        d.insert_temp(filler_loaded_id, true);
                    });
                    if let Some(cfg_path) = auto_caption_config_path() {
                        save_filter_words_to_ini(&cfg_path, filler_on);
                    }
                }
                let sw_bg = match (filler_on, sw_resp.hovered()) {
                    (true, true) => FILLER_SWITCH_ON_HOVER_BG,
                    (true, false) => FILLER_SWITCH_ON_BG,
                    (false, true) => FILLER_SWITCH_OFF_HOVER_BG,
                    (false, false) => FILLER_SWITCH_OFF_BG,
                };
                ui.painter().rect_filled(sw_r, CornerRadius::same(FILLER_SWITCH_RADIUS), sw_bg);
                ui.painter().circle_filled(
                    Pos2::new(
                        if filler_on {
                            sw_r.max.x - FILLER_SWITCH_KNOB_INSET
                        } else {
                            sw_r.min.x + FILLER_SWITCH_KNOB_INSET
                        },
                        sw_r.center().y,
                    ),
                    FILLER_SWITCH_KNOB_RADIUS,
                    Color32::WHITE,
                );
            }
        }
    });

    // 4. Fixed bottom bar (`CaptionRecognitionPanelView.qml:235-318`):
    //    `height: 38`, `color: LVColor.Fill_Background_Level4` (`#303030`), no top hairline,
    //    exact `rightBottomRadius: 8` matching CapCut 10.0 dock panel corners.
    let footer_bg = CAPTION_FOOTER_BG;
    ui.painter().rect_filled(
        footer_rect,
        super::panel_footer_corner_radius(false, true),
        footer_bg,
    );
    let fy = footer_rect.center().y.round();

    let chk_size = CAPTION_FOOTER_CHECKBOX_SIZE;
    let chk_r = Rect::from_min_size(
        Pos2::new(left_x, (footer_rect.min.y + (footer_h - chk_size) * 0.5).round()),
        Vec2::splat(chk_size),
    );
    let chk_fg = Color32::WHITE;
    let chk_w = cleartype_text.measure_width(ui, chk_lbl, 11.0, CtWeight::Regular, chk_fg, footer_bg);
    let chk_hit = Rect::from_min_size(
        Pos2::new(left_x, (footer_rect.min.y + 8.0).round()),
        Vec2::new(chk_size + CAPTION_FOOTER_CHECKBOX_GAP + chk_w, 22.0),
    );
    let chk_resp = ui.interact(
        chk_hit,
        egui::Id::NULL.with(("ed_cap_del_chk", is_lyrics)),
        if pointer_over_open_popup { Sense::hover() } else { Sense::click() },
    );
    if chk_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if chk_resp.clicked() {
        delete_cur = !delete_cur;
        ui.ctx().data_mut(|d| d.insert_temp(delete_id, delete_cur));
    }
    if delete_cur {
        ui.painter().rect_filled(chk_r, CornerRadius::same(3), rgb(EditorPalette::BRAND_CYAN));
        let c = chk_r.center();
        ui.painter().line_segment([Pos2::new(c.x - 2.6, c.y + 0.2), Pos2::new(c.x - 0.6, c.y + 2.2)], Stroke::new(1.4, Color32::WHITE));
        ui.painter().line_segment([Pos2::new(c.x - 0.6, c.y + 2.2), Pos2::new(c.x + 3.0, c.y - 1.6)], Stroke::new(1.4, Color32::WHITE));
    } else {
        ui.painter().rect_filled(chk_r, CornerRadius::same(3), CAPTION_FOOTER_CHECKBOX_UNCHECKED_BG);
    }
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new((chk_r.max.x + CAPTION_FOOTER_CHECKBOX_GAP).round(), fy),
        chk_lbl,
        11.0,
        CtWeight::Regular,
        chk_fg,
        footer_bg,
    );

    // Exact `CaptionRecognitionPanelView.qml:267-290` + `VETextButton.qml`:
    // `width: Math.max(76, titleText.implicitWidth + 12)`, `height: 22`, `topMargin: 8`,
    // `bottomMargin: 8`, `rightMargin: 12`, `radius: 4`, `LVFont.ButtonSemibold11`.
    let gen_tw = cleartype_text.measure_width(
        ui,
        gen_lbl,
        11.0,
        CtWeight::SemiBold,
        Color32::WHITE,
        rgb(EditorPalette::BRAND_CYAN),
    );
    let gen_w = (gen_tw + 12.0).max(CAPTION_GENERATE_MIN_WIDTH).round();
    let gen_h = CAPTION_GENERATE_HEIGHT;
    let gen_r = Rect::from_min_size(
        Pos2::new((right_x - gen_w).round(), (footer_rect.min.y + CAPTION_GENERATE_V_MARGIN).round()),
        Vec2::new(gen_w, gen_h),
    );
    let busy = ui_state.auto_caption_job.is_some();
    if !busy {
        ui_state.auto_caption_pre_recognizer.tick_panel(
            ui.ctx(),
            state,
            lang_opts[lang_idx],
            is_lyrics,
        );
    }
    let gen_resp = ui.interact(
        gen_r,
        egui::Id::NULL.with(("ed_cap_generate", is_lyrics)),
        if pointer_over_open_popup { Sense::hover() } else { Sense::click() },
    );
    let gen_bg = if busy {
        Color32::from_rgb(0x14, 0x7A, 0x80)
    } else if gen_resp.is_pointer_button_down_on() {
        Color32::from_rgb(0x00, 0x8C, 0x96)
    } else if gen_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        rgb(EditorPalette::BRAND_CYAN_HOVER)
    } else {
        rgb(EditorPalette::BRAND_CYAN)
    };
    ui.painter().rect_filled(gen_r, CornerRadius::same(4), gen_bg);
    cleartype_text.paint_center_w(
        ui,
        gen_r.center().round(),
        gen_lbl,
        11.0,
        CtWeight::SemiBold,
        Color32::WHITE,
        gen_bg,
    );
    if gen_resp.clicked() && !busy {
        let sources = collect_timeline_audio_sources(state);
        match validate_auto_caption_sources(&sources) {
            Err(toast_msg) => {
                // Exact CapCut 10.0 `VECreator.dll` (`0x185eab4c3`, `0x185ea9591`, `0x185ea95c4`):
                // white `VEToast` capsule centered over the Timeline with zero loading dialog flash.
                ui_state.show_timeline_toast(toast_msg, now);
            }
            Ok(()) => {
                let bilingual_language = if !is_lyrics && bilingual_idx > 0 {
                    Some(BILINGUAL_LANGUAGES[bilingual_idx].to_owned())
                } else {
                    None
                };
                let pre_sig = compute_pre_asr_signature(&sources, lang_opts[lang_idx], is_lyrics);
                let matched_pre = ui_state.auto_caption_pre_recognizer.take_matching(pre_sig);
                let req = AutoCaptionRequest {
                    sources,
                    spoken_language: lang_opts[lang_idx].to_owned(),
                    bilingual_language,
                    identify_filler_words: show_filler_row && filler_on,
                    delete_current_captions: delete_cur,
                    is_lyrics,
                };
                ui_state.auto_caption_job = Some(spawn_auto_captions_job_with_pre(
                    req,
                    matched_pre,
                    ui.ctx().clone(),
                    now,
                ));
                ui.ctx().data_mut(|d| d.insert_temp(open_pop_id, 0usize));
            }
        }
    }

    // Exact `CaptionRecognitionPanelView.qml:292-303` (`VipFeatureIcon` `UseScene_button`):
    // flush `right: startBtn.right`, `top: startBtn.top`, `topMargin: -6`, compact `31×12`
    // solid `#1C1C1C` pill (`radius: 3`, no outer gray border) with `9×9` purple diamond + `Pro`.
    let pro_bg = CAPTION_PRO_BADGE_BG;
    let pro_fg = Color32::from_rgb(0xEC, 0xEC, 0xF0);
    let pro_tw = cleartype_text.measure_width(ui, "Pro", 8.5, CtWeight::SemiBold, pro_fg, pro_bg);
    let pro_w = (3.0 + 9.0 + 2.0 + pro_tw + 3.0).max(CAPTION_PRO_BADGE_MIN_WIDTH).round();
    let pro_r = Rect::from_min_size(
        Pos2::new((gen_r.max.x - pro_w).round(), (gen_r.min.y + CAPTION_PRO_BADGE_TOP_OFFSET).round()),
        Vec2::new(pro_w, CAPTION_PRO_BADGE_HEIGHT),
    );
    ui.painter().rect(
        pro_r,
        CornerRadius::same(3),
        pro_bg,
        Stroke::new(1.0, CAPTION_PRO_BADGE_BORDER),
        StrokeKind::Inside,
    );
    ui.painter().image(
        editor_icons.proj_vip_diamond.id(),
        Rect::from_min_size(Pos2::new(pro_r.min.x + 3.0, (pro_r.center().y - 4.5).round()), Vec2::splat(9.0)),
        uv,
        Color32::WHITE,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new((pro_r.min.x + 13.0).round(), pro_r.center().y.round()),
        "Pro",
        8.5,
        CtWeight::SemiBold,
        pro_fg,
        pro_bg,
    );

    // 5. Exact CapCut 10.0 `VEComboBox.qml` (`0x9333a6b`) language selector popup:
    //    `popupWidth: combo.width`, `popupWindowYOffset: 4`, `maxVisibleItem: 6`, `itemHeight: 28`,
    //    `spacing: 4` -> `200px` tall (`6 + 6 + 6*28 + 5*4`), `#303030` (`Fill_Background_Level4`),
    //    `1px #272729` border, `radius: 6`, cyan hook at `x + 22`, text at `x + 36`, `AsNeeded` scrollbar.
    let (anchor_rect, opts, selected_canonical, target_id): (Rect, Vec<(usize, &'static str)>, usize, egui::Id) = match open_pop {
        1 => (
            spoken_rect,
            lang_opts.iter().enumerate().map(|(i, &s)| (i, s)).collect(),
            lang_idx,
            lang_state_id,
        ),
        2 => (
            bilingual_rect,
            filtered_bilingual_options(spoken_lang),
            bilingual_idx,
            bilingual_id,
        ),
        _ => {
            ui.ctx().data_mut(|d| d.insert_temp(prev_pop_rect_id, Rect::NOTHING));
            return;
        }
    };
    if !anchor_rect.is_positive() {
        ui.ctx().data_mut(|d| d.insert_temp(prev_pop_rect_id, Rect::NOTHING));
        return;
    }
    let pop_pos = Pos2::new(anchor_rect.min.x, (anchor_rect.max.y + COMBO_POPUP_Y_OFFSET).round());
    let pop_w = anchor_rect.width().max(180.0);
    let pop_h = compute_combo_popup_height(opts.len());
    let pop_rect = Rect::from_min_size(pop_pos, Vec2::new(pop_w, pop_h));
    ui.ctx().data_mut(|d| d.insert_temp(prev_pop_rect_id, pop_rect));
    if ui.input(|i| {
        i.pointer
            .interact_pos()
            .or_else(|| i.pointer.hover_pos())
            .is_some_and(|p| pop_rect.contains(p))
    }) {
        ui_state.media_click_over_popup = true;
    }
    let pop_bg = Color32::from_rgb(0x30, 0x30, 0x30);
    let pop_border = Color32::from_rgb(0x27, 0x27, 0x29);
    let item_hover_bg = Color32::from_rgb(0x3F, 0x3F, 0x3F);
    let item_press_bg = Color32::from_rgb(0x24, 0x24, 0x26);
    let mut close = ui.input(|i| i.key_pressed(egui::Key::Escape));

    if ui.input(|i| i.pointer.any_pressed()) {
        if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
            if !pop_rect.contains(pos) && !anchor_rect.contains(pos) {
                close = true;
            }
        }
    }

    let selected_row_pos = opts
        .iter()
        .position(|&(canon_idx, _)| canon_idx == selected_canonical)
        .unwrap_or(0);

    egui::Area::new(egui::Id::NULL.with("ed_cap_lang_popup"))
        .order(egui::Order::Foreground)
        .fixed_pos(pop_pos)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(pop_w, pop_h), Sense::click());
            ui.painter().add(
                egui::Shadow {
                    offset: [0, 4],
                    blur: 16,
                    spread: 0,
                    color: Color32::from_rgba_unmultiplied(0, 0, 0, 140),
                }
                .as_shape(rect, CornerRadius::same(COMBO_POPUP_RADIUS)),
            );
            ui.painter().rect_filled(rect, CornerRadius::same(COMBO_POPUP_RADIUS), pop_bg);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(COMBO_POPUP_RADIUS),
                Stroke::new(1.0, pop_border),
                StrokeKind::Inside,
            );

            let pop_scroll_id = egui::Id::NULL.with(("ed_cap_lang_scroll", open_pop));
            let pop_sb_wake_id = egui::Id::NULL.with(("ed_cap_lang_sb_wake", open_pop));
            let mut l_scroll = ui.ctx().data(|d| d.get_temp::<f32>(pop_scroll_id)).unwrap_or(0.0);
            let mut sb_wake = ui.ctx().data(|d| d.get_temp::<f64>(pop_sb_wake_id)).unwrap_or(-10.0);

            let list_inner_h = (pop_h - COMBO_POPUP_TOP_PAD - COMBO_POPUP_BOTTOM_PAD).max(1.0);
            let total_lh = if opts.is_empty() {
                0.0
            } else {
                (opts.len() as f32) * COMBO_POPUP_ITEM_HEIGHT
                    + (opts.len().saturating_sub(1) as f32) * COMBO_POPUP_ITEM_SPACING
            };
            let l_max = (total_lh - list_inner_h).max(0.0);

            // `onBeforeShowPopup: updatePopoupContentIndex()` — keep selected language visible when opening.
            if opened_now {
                let sel_top = (selected_row_pos as f32) * COMBO_POPUP_ITEM_PITCH;
                let sel_bot = sel_top + COMBO_POPUP_ITEM_HEIGHT;
                if sel_top < l_scroll {
                    l_scroll = sel_top;
                } else if sel_bot > l_scroll + list_inner_h {
                    l_scroll = sel_bot - list_inner_h;
                }
                l_scroll = l_scroll.clamp(0.0, l_max);
            }

            let ptr_in_pop = ui.input(|i| i.pointer.hover_pos().is_some_and(|p| rect.contains(p)));
            let pending_dy = ui
                .ctx()
                .data(|d| d.get_temp::<f32>(egui::Id::NULL.with("ed_cap_lang_pending_wheel_dy")))
                .unwrap_or(0.0);
            if ptr_in_pop {
                let dy = if pending_dy.abs() > 0.1 {
                    pending_dy
                } else {
                    ui.input(|i| i.smooth_scroll_delta.y)
                };
                if dy.abs() > 0.1 {
                    l_scroll = (l_scroll - dy).clamp(0.0, l_max);
                    sb_wake = now;
                }
            } else {
                l_scroll = l_scroll.clamp(0.0, l_max);
            }

            let list_clip = Rect::from_min_max(
                Pos2::new(rect.min.x, rect.min.y + COMBO_POPUP_TOP_PAD),
                Pos2::new(rect.max.x, rect.max.y - COMBO_POPUP_BOTTOM_PAD),
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(list_clip), |ui| {
                ui.set_clip_rect(list_clip);
                let mut ly = (list_clip.min.y - l_scroll).round();
                for (row_idx, &(canon_idx, opt)) in opts.iter().enumerate() {
                    let row_r = Rect::from_min_size(
                        Pos2::new(rect.min.x, ly),
                        Vec2::new(rect.width(), COMBO_POPUP_ITEM_HEIGHT),
                    );
                    let back_r = Rect::from_min_max(
                        Pos2::new(row_r.min.x + 6.0, row_r.min.y + 1.0),
                        Pos2::new(row_r.max.x - 6.0, row_r.max.y - 1.0),
                    );
                    let rhit = row_r.intersect(list_clip);
                    let (hov, pressed) = if rhit.is_positive() {
                        let r = ui.interact(rhit, egui::Id::NULL.with(("ed_cap_opt", open_pop, row_idx)), Sense::click());
                        if r.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if r.clicked() {
                            ui.ctx().data_mut(|d| d.insert_temp(target_id, canon_idx));
                            close = true;
                        }
                        (r.hovered(), r.is_pointer_button_down_on())
                    } else {
                        (false, false)
                    };
                    let rbg = if pressed {
                        ui.painter().rect_filled(back_r, CornerRadius::same(4), item_press_bg);
                        item_press_bg
                    } else if hov {
                        ui.painter().rect_filled(back_r, CornerRadius::same(4), item_hover_bg);
                        item_hover_bg
                    } else {
                        pop_bg
                    };
                    if canon_idx == selected_canonical {
                        let c = Pos2::new((rect.min.x + COMBO_POPUP_CHECK_CENTER_X).round(), row_r.center().y.round());
                        let cst = Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN));
                        ui.painter().line_segment([Pos2::new(c.x - 3.6, c.y + 0.1), Pos2::new(c.x - 1.0, c.y + 2.8)], cst);
                        ui.painter().line_segment([Pos2::new(c.x - 1.0, c.y + 2.8), Pos2::new(c.x + 4.0, c.y - 2.6)], cst);
                    }
                    let fg = Color32::from_rgb(0xEB, 0xEB, 0xF0);
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new((rect.min.x + COMBO_POPUP_TEXT_LEFT_X).round(), row_r.center().y.round()),
                        opt,
                        11.5,
                        CtWeight::Regular,
                        fg,
                        rbg,
                    );
                    ly += COMBO_POPUP_ITEM_PITCH;
                }
            });

            // Exact CapCut `VEListView` `ScrollBar.AsNeeded`: clean hidden at rest (`media_1797378499962_d89086aa.png`),
            // wakes cleanly on wheel scroll or right-edge drag and fades out smoothly after 0.8s.
            if l_max > 0.5 {
                let sb_track = Rect::from_min_max(
                    Pos2::new(rect.max.x - 8.0, rect.min.y + 6.0),
                    Pos2::new(rect.max.x - 2.0, rect.max.y - 6.0),
                );
                let sb_resp = ui.interact(
                    sb_track.expand2(Vec2::new(2.0, 0.0)),
                    egui::Id::NULL.with(("ed_cap_lang_sb", open_pop)),
                    Sense::click_and_drag(),
                );
                if sb_resp.hovered() || sb_resp.dragged() {
                    sb_wake = now;
                }
                let track_h = sb_track.height().max(16.0);
                let thumb_h = ((list_inner_h / total_lh.max(1.0)) * track_h).clamp(24.0, track_h);
                if sb_resp.dragged() {
                    let dy = sb_resp.drag_delta().y;
                    let usable = (track_h - thumb_h).max(1.0);
                    l_scroll = (l_scroll + (dy / usable) * l_max).clamp(0.0, l_max);
                }
                let age = (now - sb_wake).max(0.0);
                let alpha = if sb_resp.hovered() || sb_resp.dragged() || age < 0.65 {
                    1.0_f32
                } else if age < 1.05 {
                    1.0 - ((age - 0.65) / 0.40) as f32
                } else {
                    0.0
                };
                if alpha > 0.01 {
                    let thumb_y = sb_track.min.y + (l_scroll / l_max) * (track_h - thumb_h);
                    let thumb_r = Rect::from_min_size(
                        Pos2::new(rect.max.x - 6.0, thumb_y.round()),
                        Vec2::new(3.5, thumb_h.round()),
                    );
                    ui.painter().rect_filled(
                        thumb_r,
                        CornerRadius::same(2),
                        Color32::from_rgba_unmultiplied(0x78, 0x78, 0x7E, (alpha * 210.0).round() as u8),
                    );
                    if age < 1.1 {
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(32));
                    }
                }
            }

            ui.ctx().data_mut(|d| {
                d.insert_temp(pop_scroll_id, l_scroll);
                d.insert_temp(pop_sb_wake_id, sb_wake);
            });
        });

    if close {
        ui.ctx().data_mut(|d| {
            d.insert_temp(open_pop_id, 0usize);
            d.insert_temp(prev_pop_rect_id, Rect::NOTHING);
        });
    }
}

/// Polls active background auto-caption job completion and renders CapCut 10.0's exact
/// `"Generating captions... 45%"` centered brand-logo modal (`frame_029`/`frame_030`),
/// `"Speech recognized"` timeline toast (`frame_032`), & inline caption clip edit dialog.
pub(super) fn poll_and_show_auto_caption_overlays(
    ui: &mut egui::Ui,
    window_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    brand_mark: Option<&egui::TextureHandle>,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let now = ui.input(|i| i.time);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    ui_state
        .auto_caption_pre_recognizer
        .cancel_if_stale_or_exporting(ui_state.export_dialog.open);

    // 1. Poll background Auto Captions worker:
    //    - `Failed` / `Cancelled` close immediately.
    //    - `Completed` latches into `job.pending_completed` and advances to `100%` so the dialog
    //      NEVER vanishes prematurely at 27% or 50% before visibly reaching `100%`!
    let mut immediate_outcome: Option<AutoCaptionOutcome> = None;
    if let Some(job) = ui_state.auto_caption_job.as_mut() {
        if job.pending_completed.is_none() {
            if let Ok(outcome) = job.rx.try_recv() {
                match outcome {
                    AutoCaptionOutcome::Completed { .. } => {
                        job.progress_permille.store(1000, std::sync::atomic::Ordering::Relaxed);
                        job.pending_completed = Some(outcome);
                    }
                    other => {
                        immediate_outcome = Some(other);
                    }
                }
            }
        }
    }
    if let Some(outcome) = immediate_outcome {
        ui_state.auto_caption_job = None;
        match outcome {
            AutoCaptionOutcome::Failed(err) => {
                ui_state.show_timeline_toast(err, now);
            }
            AutoCaptionOutcome::Cancelled => {
                ui_state.show_timeline_toast("Stopped generating captions", now);
            }
            AutoCaptionOutcome::Completed { .. } => {}
        }
    }

    // 2. Render exact CapCut 10.0 `LVLoadingDialog.qml` (`FusionUI.dll` + `media_1797380456773_c400baff.png`):
    //    `320×184` `#303030` (`LVColor.Fill_Background_Level4`) card with `1px #363636` border,
    //    `64×64` AlurStudio brand logo animated with CapCut's exact `1620 ms` / `50 fps` chasing-gap
    //    trim-path ribbon motion, `16px` `#999999` (`LVColor.Text_Tertiary`, `LVFont.H5Headline16`)
    //    `"Generating captions... 45%"` label, and centered `120×22` `#4F4F4F` `Cancel` button.
    let mut cancelled_lyrics: Option<bool> = None;
    let mut commit_completed: Option<AutoCaptionOutcome> = None;
    if let Some(job) = ui_state.auto_caption_job.as_mut() {
        // Exact CapCut 10.0 `20 ms` (`50.0 fps`) frame cadence matching `new_color_table_globalLoading_en.webp`.
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(20));
        let pct = job.advance_display_progress(now);
        let is_finishing = job.pending_completed.is_some();
        let stage = job.stage();
        let is_lyrics = job.is_lyrics;
        let elapsed = (now - job.started_at).max(0.0);
        let frame_idx = crate::icons::loading_logo_frame_index(elapsed);

        if ui_state.loading_logo_frame != Some(frame_idx) || ui_state.loading_logo_tex.is_none() {
            let img = crate::icons::alur_loading_logo_frame_image(frame_idx);
            match ui_state.loading_logo_tex.as_mut() {
                Some(tex) => tex.set(img, egui::TextureOptions::LINEAR),
                None => {
                    ui_state.loading_logo_tex = Some(ui.ctx().load_texture(
                        "alur_loading_logo_anim",
                        img,
                        egui::TextureOptions::LINEAR,
                    ));
                }
            }
            ui_state.loading_logo_frame = Some(frame_idx);
        }

        let label_txt = match stage {
            AutoCaptionStage::IdentifyingFillers => format!("Identifying filler words... {pct}%"),
            AutoCaptionStage::Translating => format!("Translating... {pct}%"),
            AutoCaptionStage::Generating => {
                if is_lyrics {
                    format!("Generating lyrics... {pct}%")
                } else {
                    format!("Generating captions... {pct}%")
                }
            }
        };
        let mut cancel_clicked = !is_finishing && ui.input(|i| i.key_pressed(egui::Key::Escape));

        egui::Area::new(egui::Id::NULL.with("ed_cap_progress_modal"))
            .order(egui::Order::Foreground)
            .fixed_pos(window_rect.min)
            .show(ui.ctx(), |ui| {
                let (bg_r, _) = ui.allocate_exact_size(window_rect.size(), Sense::click());
                ui.painter().rect_filled(
                    bg_r,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 145),
                );

                let card = Rect::from_center_size(window_rect.center().round(), Vec2::new(320.0, 184.0));
                let card_bg = Color32::from_rgb(0x30, 0x30, 0x30);
                ui.painter().add(
                    egui::Shadow {
                        offset: [0, 10],
                        blur: 30,
                        spread: 0,
                        color: Color32::from_rgba_unmultiplied(0, 0, 0, 175),
                    }
                    .as_shape(card, CornerRadius::same(8)),
                );
                ui.painter().rect(
                    card,
                    CornerRadius::same(8),
                    card_bg,
                    Stroke::new(1.0, Color32::from_rgb(0x36, 0x36, 0x36)),
                    StrokeKind::Inside,
                );

                // Centered `64×64` AlurStudio animated brand mark (`LVLoadingDialog.qml:37-50`).
                let logo_rect = Rect::from_center_size(
                    Pos2::new(card.center().x.round(), (card.min.y + 56.0).round()),
                    Vec2::splat(64.0),
                );
                if let Some(tex) = &ui_state.loading_logo_tex {
                    ui.painter().image(tex.id(), logo_rect, uv, Color32::WHITE);
                } else if let Some(tex) = brand_mark {
                    ui.painter().image(tex.id(), logo_rect, uv, Color32::WHITE);
                } else {
                    crate::icons::draw_fallback_brand_mark(ui.painter(), logo_rect, Color32::WHITE);
                }

                // Centered `"Generating captions... 45%"` (`LVFont.H5Headline16` `16px` Medium,
                // `LVColor.Text_Tertiary` `#999999`, `rel_y = 114`).
                cleartype_text.paint_center_w(
                    ui,
                    Pos2::new(card.center().x.round(), (card.min.y + 114.0).round()),
                    &label_txt,
                    16.0,
                    CtWeight::Medium,
                    Color32::from_rgb(0x99, 0x99, 0x99),
                    card_bg,
                );

                // Centered `"Cancel"` button (`LVButton`, `120×22`, `radius: 4`, `#4F4F4F` idle /
                // `#5C5C5C` hover / `#424242` active, `11.5px` Medium `#FFFFFF`, `rel_y = 149`).
                let c_btn = Rect::from_center_size(
                    Pos2::new(card.center().x.round(), (card.min.y + 149.0).round()),
                    Vec2::new(120.0, 22.0),
                );
                let cr = ui.interact(
                    c_btn,
                    egui::Id::NULL.with("ed_cap_prog_cancel"),
                    if is_finishing { Sense::hover() } else { Sense::click() },
                );
                let cbg = if !is_finishing && cr.is_pointer_button_down_on() {
                    Color32::from_rgb(0x42, 0x42, 0x42)
                } else if !is_finishing && cr.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    Color32::from_rgb(0x5C, 0x5C, 0x5C)
                } else {
                    Color32::from_rgb(0x4F, 0x4F, 0x4F)
                };
                ui.painter().rect_filled(c_btn, CornerRadius::same(4), cbg);
                cleartype_text.paint_center_w(
                    ui,
                    c_btn.center().round(),
                    "Cancel",
                    11.5,
                    CtWeight::Medium,
                    Color32::WHITE,
                    cbg,
                );
                if !is_finishing && cr.clicked() {
                    cancel_clicked = true;
                }
            });

        if cancel_clicked {
            // Exact `LVLoadingDialog.qml:75-77`: `modalDialog.close(); modalDialog.abort();` —
            // dismiss modal immediately while signaling the background worker to kill child tools.
            job.cancel();
            cancelled_lyrics = Some(is_lyrics);
        } else if job.ready_to_commit_completed(now) {
            commit_completed = job.pending_completed.take();
        }
    }
    if let Some(outcome) = commit_completed {
        ui_state.auto_caption_job = None;
        if let AutoCaptionOutcome::Completed {
            clips,
            filler_count,
            delete_current,
            is_lyrics,
            identify_filler_words,
        } = outcome
        {
            let _count = state.apply_generated_captions(clips, delete_current);
            if identify_filler_words && !is_lyrics {
                // Exact CapCut 10.0 `Identify filler words` completion (`FilterWordsView.qml` +
                // `en.po`: `not_yet_mood_partical_discover`): jump Panel 2 directly to
                // `Captions > Remove filler words` so identified filler words are highlighted
                // with cyan strikethrough and ready for one-click `Remove`.
                state.caption_inspector_tab = 0;
                state.caption_filter_words_mode = true;
                let toast_msg = match filler_count {
                    0 => "No filler words identified".to_owned(),
                    1 => "1 filler word identified".to_owned(),
                    n => format!("{n} filler words identified"),
                };
                ui_state.show_timeline_toast(toast_msg, now);
            } else {
                // Match CapCut 10.0 (`frame_032.png` / `en.po`: `pc_succeed_to_identify`):
                // centered rounded pill toast `"Speech recognized"` over Timeline ruler.
                state.caption_filter_words_mode = false;
                let toast_msg = if is_lyrics {
                    "Lyrics recognized".to_owned()
                } else {
                    "Speech recognized".to_owned()
                };
                ui_state.show_timeline_toast(toast_msg, now);
            }
        }
    }
    if let Some(was_lyrics) = cancelled_lyrics {
        ui_state.auto_caption_job = None;
        let msg = if was_lyrics {
            "Stopped generating lyrics"
        } else {
            "Stopped generating captions"
        };
        ui_state.show_timeline_toast(msg, now);
    }

    // 3. Inline Caption Clip Text Editor Modal (opened via double-click on a Timeline caption clip).
    if let Some((clip_id, mut primary, mut bilingual)) = ui_state.editing_caption_clip.take() {
        let mut keep_open = true;
        let mut save = false;
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            keep_open = false;
        }
        egui::Area::new(egui::Id::NULL.with("ed_cap_edit_modal"))
            .order(egui::Order::Foreground)
            .fixed_pos(window_rect.min)
            .show(ui.ctx(), |ui| {
                let (bg_r, _) = ui.allocate_exact_size(window_rect.size(), Sense::click());
                ui.painter().rect_filled(bg_r, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(0, 0, 0, 115));

                let card = Rect::from_center_size(window_rect.center().round(), Vec2::new(360.0, 196.0));
                let card_bg = Color32::from_rgb(0x26, 0x26, 0x29);
                ui.painter().rect(card, CornerRadius::same(8), card_bg, Stroke::new(1.0, Color32::from_rgb(0x3D, 0x3D, 0x42)), StrokeKind::Inside);

                cleartype_text.paint_left_center_w(ui, Pos2::new(card.min.x + 18.0, card.min.y + 22.0), "Edit caption", 13.0, CtWeight::SemiBold, Color32::WHITE, card_bg);
                cleartype_text.paint_left_center_w(ui, Pos2::new(card.min.x + 18.0, card.min.y + 48.0), "Caption text", 11.0, CtWeight::Regular, Color32::from_rgb(0xAE, 0xAE, 0xB6), card_bg);
                let r1 = Rect::from_min_size(Pos2::new(card.min.x + 18.0, card.min.y + 58.0), Vec2::new(card.width() - 36.0, 28.0));
                ui.painter().rect(r1, CornerRadius::same(4), Color32::from_rgb(0x1C, 0x1C, 0x1F), Stroke::new(1.0, Color32::from_rgb(0x3D, 0x3D, 0x42)), StrokeKind::Inside);
                ui.scope_builder(egui::UiBuilder::new().max_rect(r1.shrink2(Vec2::new(8.0, 4.0))), |ui| {
                    let resp = ui.add(egui::TextEdit::singleline(&mut primary).frame(egui::Frame::NONE).desired_width(r1.width() - 16.0));
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        save = true;
                        keep_open = false;
                    }
                });

                cleartype_text.paint_left_center_w(ui, Pos2::new(card.min.x + 18.0, card.min.y + 104.0), "Bilingual line (optional)", 11.0, CtWeight::Regular, Color32::from_rgb(0xAE, 0xAE, 0xB6), card_bg);
                let r2 = Rect::from_min_size(Pos2::new(card.min.x + 18.0, card.min.y + 114.0), Vec2::new(card.width() - 36.0, 28.0));
                ui.painter().rect(r2, CornerRadius::same(4), Color32::from_rgb(0x1C, 0x1C, 0x1F), Stroke::new(1.0, Color32::from_rgb(0x3D, 0x3D, 0x42)), StrokeKind::Inside);
                ui.scope_builder(egui::UiBuilder::new().max_rect(r2.shrink2(Vec2::new(8.0, 4.0))), |ui| {
                    ui.add(egui::TextEdit::singleline(&mut bilingual).frame(egui::Frame::NONE).desired_width(r2.width() - 16.0));
                });

                let cancel_r = Rect::from_min_size(Pos2::new(card.max.x - 162.0, card.max.y - 38.0), Vec2::new(68.0, 24.0));
                let cr = ui.interact(cancel_r, egui::Id::NULL.with("ed_cap_ed_cancel"), Sense::click());
                let cbg = if cr.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    Color32::from_rgb(0x46, 0x46, 0x4C)
                } else {
                    Color32::from_rgb(0x38, 0x38, 0x3D)
                };
                ui.painter().rect_filled(cancel_r, CornerRadius::same(4), cbg);
                cleartype_text.paint_center_w(ui, cancel_r.center().round(), "Cancel", 11.5, CtWeight::Medium, Color32::WHITE, cbg);
                if cr.clicked() {
                    keep_open = false;
                }

                let save_r = Rect::from_min_size(Pos2::new(card.max.x - 86.0, card.max.y - 38.0), Vec2::new(68.0, 24.0));
                let sr = ui.interact(save_r, egui::Id::NULL.with("ed_cap_ed_save"), Sense::click());
                let sbg = if sr.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    rgb(EditorPalette::BRAND_CYAN_HOVER)
                } else {
                    rgb(EditorPalette::BRAND_CYAN)
                };
                ui.painter().rect_filled(save_r, CornerRadius::same(4), sbg);
                cleartype_text.paint_center_w(ui, save_r.center().round(), "Save", 11.5, CtWeight::SemiBold, Color32::WHITE, sbg);
                if sr.clicked() {
                    save = true;
                    keep_open = false;
                }
            });

        if save {
            let trimmed = primary.trim().to_owned();
            if !trimmed.is_empty() {
                state.update_caption_clip_text(clip_id, trimmed, Some(bilingual.trim().to_owned()));
                ui_state.show_timeline_toast("Caption updated", now);
            }
        } else if keep_open {
            ui_state.editing_caption_clip = Some((clip_id, primary, bilingual));
        }
    }
}

pub(super) fn paint_chevron(painter: &egui::Painter, center: Pos2, up: bool, color: Color32) {
    let st = Stroke::new(1.3, color);
    if up {
        painter.line_segment([Pos2::new(center.x - 3.2, center.y + 1.6), Pos2::new(center.x, center.y - 1.6)], st);
        painter.line_segment([Pos2::new(center.x, center.y - 1.6), Pos2::new(center.x + 3.2, center.y + 1.6)], st);
    } else {
        painter.line_segment([Pos2::new(center.x - 3.2, center.y - 1.6), Pos2::new(center.x, center.y + 1.6)], st);
        painter.line_segment([Pos2::new(center.x, center.y + 1.6), Pos2::new(center.x + 3.2, center.y - 1.6)], st);
    }
}

/// Renders the shared CapCut 10.0 dashed import dropzone card and returns `true` if clicked.
#[allow(clippy::too_many_arguments)]
pub(super) fn render_import_dropzone(
    ui: &mut egui::Ui,
    drop_rect: Rect,
    id_salt: &str,
    title: &str,
    subtitle: &str,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
) -> bool {
    let resp = ui.interact(drop_rect, egui::Id::NULL.with(id_salt), Sense::click());
    let bg = if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::from_rgb(0x4F, 0x4F, 0x4F)
    } else {
        rgb(EditorPalette::IMPORT_BOX_BG)
    };
    ui.painter().rect_filled(drop_rect, CornerRadius::same(8), bg);
    super::paint_dashed_rounded_rect(
        ui.painter(),
        drop_rect.shrink(0.5),
        7.5,
        1.0,
        Color32::from_rgb(0x46, 0x46, 0x49),
        1.0,
        2.0,
    );

    let title_fg = Color32::from_rgb(0xE0, 0xE0, 0xE0);
    let tw = cleartype_text.measure_width(ui, title, 14.0, CtWeight::SemiBold, title_fg, bg);
    let row_w = 18.0 + 9.0 + tw;
    let row_cy = (drop_rect.center().y - 12.0).round();
    let circle_c = Pos2::new((drop_rect.center().x - row_w * 0.5 + 9.0).round(), row_cy);
    ui.painter().circle_filled(circle_c, 9.0, rgb(EditorPalette::BRAND_CYAN));
    ui.painter().image(
        editor_icons.import_plus.id(),
        Rect::from_center_size(circle_c, Vec2::splat(18.0)),
        uv,
        Color32::WHITE,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new((circle_c.x + 18.0).round(), row_cy),
        title,
        14.0,
        CtWeight::SemiBold,
        title_fg,
        bg,
    );
    cleartype_text.paint_center_w(
        ui,
        Pos2::new(drop_rect.center().x.round(), (row_cy + 24.0).round()),
        subtitle,
        11.0,
        CtWeight::Regular,
        Color32::from_rgb(0x94, 0x94, 0x94),
        bg,
    );

    resp.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captions_tab_nav_and_lyrics_defaults_match_capcut_10() {
        assert_eq!(CAPTION_NAV_ITEMS, ["Auto captions", "Templates", "Auto lyrics", "Add captions"]);
        assert_eq!(SPOKEN_LANGUAGES.len(), 50);
        assert_eq!(SPOKEN_LANGUAGES[0], "Auto detect");
        assert_eq!(SPOKEN_LANGUAGES[1], "Arabic");
        assert_eq!(*SPOKEN_LANGUAGES.last().unwrap(), "Telugu");
        assert!(SPOKEN_LANGUAGES.contains(&"Portuguese (Brazil)"));
        assert!(SPOKEN_LANGUAGES.contains(&"Spanish (Latam)"));
        assert_eq!(BILINGUAL_LANGUAGES.len(), 24);
        assert_eq!(BILINGUAL_LANGUAGES[0], "None");
        assert_eq!(*BILINGUAL_LANGUAGES.last().unwrap(), "Vietnamese");
        assert!(BILINGUAL_LANGUAGES.contains(&"Portuguese (Brazil)"));
        assert!(BILINGUAL_LANGUAGES.contains(&"Spanish (Latam)"));
        assert_eq!(LYRICS_LANGUAGES[0], "English");
        // CapCut 10.0 `CaptionRecognitionPanelView.qml:678-685` filler-word language guard.
        assert!(spoken_language_supports_filler_words("Auto detect"));
        assert!(spoken_language_supports_filler_words("English"));
        assert!(spoken_language_supports_filler_words("Chinese"));
        assert!(!spoken_language_supports_filler_words("Indonesian"));
        assert!(!spoken_language_supports_filler_words("Japanese"));
        // Exact CapCut 10.0 `VEComboBox.qml` (`0x9333a6b`) + `CaptionRecognitionPanelView.qml` (`0x98ec658`) metrics:
        // 6 visible items (`Auto detect`, `Arabic`, `Bengali`, `Burmese`, `Chinese`, `Dutch`) = `200px` tall!
        assert_eq!(COMBO_HEIGHT, 22.0);
        assert_eq!(COMBO_POPUP_ITEM_HEIGHT, 28.0);
        assert_eq!(COMBO_POPUP_ITEM_SPACING, 4.0);
        assert_eq!(COMBO_POPUP_MAX_VISIBLE_ITEMS, 6);
        assert_eq!(compute_combo_popup_height(SPOKEN_LANGUAGES.len()), 200.0);
        assert_eq!(
            &SPOKEN_LANGUAGES[..6],
            ["Auto detect", "Arabic", "Bengali", "Burmese", "Chinese", "Dutch"]
        );
        // Bilingual popup matches `media_1797378990868_63f8378b.png`: 6 visible items (`200px`),
        // dynamic omission of the selected Spoken language while keeping `"None"` at index 0.
        assert_eq!(compute_combo_popup_height(BILINGUAL_LANGUAGES.len()), 200.0);
        let bi_auto = filtered_bilingual_options("Auto detect");
        assert_eq!(bi_auto.len(), 24);
        assert_eq!(
            bi_auto[..6].iter().map(|&(_, s)| s).collect::<Vec<_>>(),
            vec!["None", "Arabic", "Bengali", "Burmese", "Chinese", "Dutch"]
        );
        let bi_id = filtered_bilingual_options("Indonesian");
        assert_eq!(bi_id.len(), 23);
        assert_eq!(bi_id[0], (0, "None"));
        assert!(bi_id.iter().all(|&(_, s)| s != "Indonesian"));

        // Exact CapCut 10.0 `CaptionRecognitionPanelView.qml:235-303` + `VETextButton.qml` footer metrics:
        assert_eq!(CAPTION_FOOTER_HEIGHT, 38.0);
        assert_eq!(CAPTION_FOOTER_LEFT_MARGIN, 1.0);
        assert_eq!(capcut_core::editor::EditorLayoutMetrics::PANEL_RADIUS, 8);
        assert_eq!(
            crate::editor::panel_footer_corner_radius(false, true),
            CornerRadius { nw: 0, ne: 0, sw: 0, se: 8 }
        );
        assert_eq!(
            crate::editor::panel_footer_corner_radius(true, true),
            CornerRadius { nw: 0, ne: 0, sw: 8, se: 8 }
        );
        assert_eq!(CAPTION_FOOTER_BG, Color32::from_rgb(0x30, 0x30, 0x30));
        assert_eq!(CAPTION_FOOTER_CHECKBOX_SIZE, 12.0);
        assert_eq!(CAPTION_FOOTER_CHECKBOX_GAP, 6.0);
        assert_eq!(CAPTION_FOOTER_CHECKBOX_UNCHECKED_BG, Color32::from_rgb(0x50, 0x50, 0x57));
        assert_eq!(CAPTION_GENERATE_MIN_WIDTH, 76.0);
        assert_eq!(CAPTION_GENERATE_HEIGHT, 22.0);
        assert_eq!(CAPTION_GENERATE_V_MARGIN, 8.0);
        assert_eq!(CAPTION_PRO_BADGE_MIN_WIDTH, 31.0);
        assert_eq!(CAPTION_PRO_BADGE_HEIGHT, 12.0);
        assert_eq!(CAPTION_PRO_BADGE_TOP_OFFSET, -6.0);
        assert_eq!(CAPTION_PRO_BADGE_BG, Color32::from_rgb(0x1C, 0x1C, 0x1C));
        assert_eq!(CAPTION_PRO_BADGE_BORDER, Color32::from_rgb(0x24, 0x24, 0x24));

        // Exact CapCut 10.0 `VESwitchButton` (`media_1797394432248_d432b08c.png`) + fresh default OFF
        // (`VECreator.dll` `0x1866f388b` + `0x1867187f6`).
        assert!(!AUTO_CAPTION_FILTER_WORDS_DEFAULT);
        assert_eq!(FILLER_SWITCH_WIDTH, 36.0);
        assert_eq!(FILLER_SWITCH_HEIGHT, 16.0);
        assert_eq!(FILLER_SWITCH_RADIUS, 8);
        assert_eq!(FILLER_SWITCH_KNOB_RADIUS, 4.0);
        assert_eq!(FILLER_SWITCH_KNOB_INSET, 8.0);
        assert_eq!(FILLER_SWITCH_OFF_BG, Color32::from_rgb(0x4F, 0x4F, 0x4F));
        assert_eq!(FILLER_SWITCH_ON_BG, Color32::from_rgb(0x00, 0xC1, 0xCD));
    }

    #[test]
    fn auto_caption_ini_filter_words_default_and_roundtrip_match_capcut_10() {
        let dir = std::env::temp_dir().join(format!(
            "alurstudio_autocap_ini_test_{}",
            std::process::id()
        ));
        let path = dir.join("auto_caption.ini");
        let _ = std::fs::remove_file(&path);

        // Fresh install without `auto_caption.ini` defaults to OFF (`false`).
        assert!(!load_filter_words_from_ini(&path));

        // Saving `true` persists `[General]\nfilterWords=true\n`.
        save_filter_words_to_ini(&path, true);
        assert!(load_filter_words_from_ini(&path));
        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.contains("[General]"));
        assert!(content.contains("filterWords=true"));

        // Preserves unrelated keys in `[General]` and other sections when toggling back to `false`.
        std::fs::write(&path, "[General]\notherKey=123\nfilterWords=true\n\n[Extra]\nfoo=bar\n")
            .unwrap();
        save_filter_words_to_ini(&path, false);
        assert!(!load_filter_words_from_ini(&path));
        let updated = std::fs::read_to_string(&path).unwrap();
        assert!(updated.contains("otherKey=123"));
        assert!(updated.contains("filterWords=false"));
        assert!(updated.contains("[Extra]"));
        assert!(updated.contains("foo=bar"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
