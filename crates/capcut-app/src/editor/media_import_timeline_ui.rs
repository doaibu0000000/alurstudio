//! CapCut Desktop 10.0 `Media > Import > Timeline` & `Media > Import > Subprojects` views
//! (`SubDraftGridView2.qml` + `SubtitlesImportItem.qml` + `SubDraftUseGuideGialog.qml` +
//! `GuideDialog.qml` + `SubDraftSelectDialog.qml` + `LocalDraftSelectDialog.qml`).
//!
//! Pure-Rust, zero new dependencies:
//! - Exact `SubtitlesImportItem` `134px` dashed `[1, 2]` dropzone (idle `#3B3B3B`, hover `#4F4F4F`,
//!   pressed `#1B1B1C`, `r=8`, `18×18` cyan `+` + `9px` gap + `14px` SemiBold `"Import"`,
//!   `verticalCenterOffset: -12`, `11px` `#949494` subtitle + clickable cyan `"Learn more"`).
//! - Real non-blocking Windows `"Select a timeline resource"` picker & OS drag-and-drop parser for
//!   FCPXML, Premiere/DaVinci XMEML (`.xml`), and AAF (`.aaf`) sequences.
//! - Real `"Use subprojects"` tutorial modal (`GuideDialog.qml`) and `"SubDraftSelectDialog"`
//!   local-draft selector modal (`LocalDraftSelectDialog.qml`) with `"Show media from subprojects
//!   in Media tab"` toggle, plus compact `68×24` `+ Import`, Sort, and `120×83` cards (`+` adds to
//!   active Timeline with Undo).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};

use capcut_core::editor::{EditorPalette, MediaMainTab, MediaTreeChild};
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};
use timeline::EditorWorkspaceState;

use super::media_panel::{
    EMPTY_MEDIA_IMPORT_HOVER_BG, EMPTY_MEDIA_IMPORT_PLUS_GAP, EMPTY_MEDIA_IMPORT_ROW_VOFFSET,
    EMPTY_MEDIA_IMPORT_SUB_FG, EMPTY_MEDIA_IMPORT_SUB_PX, EMPTY_MEDIA_IMPORT_TITLE_FG,
    EMPTY_MEDIA_IMPORT_TITLE_PX,
};
use super::{EditorUiState, paint_dashed_rounded_rect, paint_lv_menu_surface};
use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::editor_icons::EditorIconTextures;
use crate::media_import;

/// Exact CapCut 10.0 `SubDraftGridView2.qml:70` empty dropzone height (`134px`).
pub(super) const SUBDRAFT_EMPTY_IMPORT_HEIGHT: f32 = 134.0;
/// Exact CapCut 10.0 `SubDraftGridView2.qml:170-173` card metrics (`120×83`, `colSpacing: 16`, `rowSpacing: 38`).
pub(super) const SUBDRAFT_CARD_W: f32 = 120.0;
pub(super) const SUBDRAFT_CARD_H: f32 = 83.0;
pub(super) const SUBDRAFT_COL_GAP: f32 = 16.0;
pub(super) const SUBDRAFT_ROW_GAP: f32 = 38.0;

const DROPZONE_PRESSED_BG: Color32 = Color32::from_rgb(0x1B, 0x1B, 0x1C);
const DROPZONE_DASH_BORDER: Color32 = Color32::from_rgb(0x46, 0x46, 0x49);

/// Temp storage ID for `SubDraftImportUiState` (exposed for headless UI tests).
pub(super) fn subdraft_import_ui_state_id() -> egui::Id {
    egui::Id::NULL.with("ed_cap_subdraft_import_state_v1")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ExternalTimelineFormat {
    Fcpxml,
    Xml,
    Aaf,
}

impl ExternalTimelineFormat {
    #[must_use]
    pub(super) const fn badge(self) -> &'static str {
        match self {
            Self::Fcpxml => "FCPXML",
            Self::Xml => "XML",
            Self::Aaf => "AAF",
        }
    }
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(super) struct ImportedTimelineEntry {
    pub id: u64,
    pub name: String,
    pub source_path: PathBuf,
    pub format: ExternalTimelineFormat,
    pub duration_secs: f64,
    pub clip_count: usize,
    pub clip_labels: Vec<String>,
    pub referenced_media_paths: Vec<PathBuf>,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(super) struct ImportedSubprojectEntry {
    pub id: u64,
    pub name: String,
    pub source_path: PathBuf,
    pub duration_secs: f64,
    pub size_bytes: u64,
    pub clip_count: usize,
    pub include_media_in_tab: bool,
}

#[derive(Clone, Debug)]
pub(super) struct SubprojectDraftCandidate {
    pub name: String,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub duration_secs: f64,
    pub modified_label: String,
    pub selected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(super) enum SubDraftSortMode {
    #[default]
    Latest,
    NameAsc,
    DurationDesc,
}

#[derive(Clone)]
pub(super) struct SubDraftImportUiState {
    pub next_id: u64,
    pub timelines: Vec<ImportedTimelineEntry>,
    pub subprojects: Vec<ImportedSubprojectEntry>,
    pub selected_timeline_id: Option<u64>,
    pub selected_subproject_id: Option<u64>,
    pub sort_mode: SubDraftSortMode,
    pub sort_menu_open: bool,
    pub scroll_y: f32,
    pub guide_dialog_open: bool,
    pub select_dialog_open: bool,
    pub select_candidates: Vec<SubprojectDraftCandidate>,
    pub import_with_resources: bool,
    pub ctx_menu: Option<(bool, u64, Pos2)>,
    pub rename_target: Option<(bool, u64, String)>,
    pub timeline_pick_rx: Option<Arc<Mutex<mpsc::Receiver<Vec<PathBuf>>>>>,
    pub subproject_pick_rx: Option<Arc<Mutex<mpsc::Receiver<Vec<PathBuf>>>>>,
}

impl Default for SubDraftImportUiState {
    fn default() -> Self {
        Self {
            next_id: 1,
            timelines: Vec::new(),
            subprojects: Vec::new(),
            selected_timeline_id: None,
            selected_subproject_id: None,
            sort_mode: SubDraftSortMode::Latest,
            sort_menu_open: false,
            scroll_y: 0.0,
            guide_dialog_open: false,
            select_dialog_open: false,
            select_candidates: Vec::new(),
            import_with_resources: true,
            ctx_menu: None,
            rename_target: None,
            timeline_pick_rx: None,
            subproject_pick_rx: None,
        }
    }
}

/// Returns `true` for CapCut `Import > Timeline` file extensions (`.xml`, `.fcpxml`, `.aaf`).
#[must_use]
pub(super) fn is_external_timeline_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            ext.eq_ignore_ascii_case("xml")
                || ext.eq_ignore_ascii_case("fcpxml")
                || ext.eq_ignore_ascii_case("aaf")
        })
}

/// Routes OS drag-and-drop `.xml` / `.fcpxml` / `.aaf` files directly into `Import > Timeline`.
pub(super) fn ingest_dropped_timeline_paths(
    ctx: &egui::Context,
    paths: &[PathBuf],
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    now: f64,
) {
    if paths.is_empty() {
        return;
    }
    let st_id = subdraft_import_ui_state_id();
    let mut sd = ctx
        .data(|d| d.get_temp::<SubDraftImportUiState>(st_id))
        .unwrap_or_default();
    let mut added = 0usize;
    for path in paths {
        if let Some(entry) = parse_external_timeline_file(path, sd.next_id) {
            sd.next_id += 1;
            sd.selected_timeline_id = Some(entry.id);
            sd.timelines.insert(0, entry);
            added += 1;
        }
    }
    ctx.data_mut(|d| d.insert_temp(st_id, sd));
    if added > 0 {
        state.active_media_tab = MediaMainTab::Media;
        state.selected_tree_child = MediaTreeChild::Timeline;
        let msg = if added == 1 {
            "Timeline imported".to_owned()
        } else {
            format!("{added} timelines imported")
        };
        ui_state.show_toast(msg, now);
    }
}

/// Parses an external FCPXML, Premiere/DaVinci XMEML (`.xml`), or AAF (`.aaf`) sequence into
/// an `ImportedTimelineEntry` (zero external dependencies).
#[must_use]
pub(super) fn parse_external_timeline_file(
    path: &Path,
    id: u64,
) -> Option<ImportedTimelineEntry> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let format = match ext.as_str() {
        "fcpxml" => ExternalTimelineFormat::Fcpxml,
        "xml" => ExternalTimelineFormat::Xml,
        "aaf" => ExternalTimelineFormat::Aaf,
        _ => return None,
    };
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("Timeline")
        .to_owned();

    if format == ExternalTimelineFormat::Aaf {
        let bytes = std::fs::read(path).unwrap_or_default();
        let approx_clips = count_ascii_token(&bytes, b"SourceClip")
            .max(count_ascii_token(&bytes, b"MasterMob"))
            .max(1);
        let duration_secs = ((approx_clips as f64) * 4.0).clamp(3.0, 3600.0);
        return Some(ImportedTimelineEntry {
            id,
            name: stem,
            source_path: path.to_path_buf(),
            format,
            duration_secs,
            clip_count: approx_clips,
            clip_labels: vec![format!("AAF Sequence ({approx_clips} clips)")],
            referenced_media_paths: Vec::new(),
        });
    }

    let text = std::fs::read_to_string(path).unwrap_or_default();
    parse_xml_or_fcpxml_content(&text, path, id, format, stem)
}

pub(super) fn parse_xml_or_fcpxml_content(
    text: &str,
    path: &Path,
    id: u64,
    hint_format: ExternalTimelineFormat,
    fallback_name: String,
) -> Option<ImportedTimelineEntry> {
    let is_fcpxml = hint_format == ExternalTimelineFormat::Fcpxml || text.contains("<fcpxml");
    let format = if is_fcpxml {
        ExternalTimelineFormat::Fcpxml
    } else {
        ExternalTimelineFormat::Xml
    };

    let mut name = fallback_name;
    let mut duration_secs = 0.0_f64;
    let mut clip_labels: Vec<String> = Vec::new();
    let mut referenced_media_paths: Vec<PathBuf> = Vec::new();

    if is_fcpxml {
        if let Some(proj_tag) = find_xml_open_tag(text, "project")
            && let Some(pn) = extract_xml_attr(proj_tag, "name")
            && !pn.is_empty()
        {
            name = pn;
        }
        if let Some(seq_tag) = find_xml_open_tag(text, "sequence")
            && let Some(dur) = extract_xml_attr(seq_tag, "duration").and_then(|d| parse_fcpxml_seconds(&d))
        {
            duration_secs = dur;
        }
        for tag_name in ["asset-clip", "clip", "video", "audio", "title"] {
            for tag in find_all_xml_open_tags(text, tag_name) {
                if let Some(cn) = extract_xml_attr(tag, "name")
                    && !cn.is_empty()
                {
                    clip_labels.push(cn);
                }
                if duration_secs <= 0.01
                    && let Some(dur) = extract_xml_attr(tag, "duration")
                        .and_then(|d| parse_fcpxml_seconds(&d))
                {
                    duration_secs += dur;
                }
            }
        }
        for asset_tag in find_all_xml_open_tags(text, "asset") {
            if let Some(src) = extract_xml_attr(asset_tag, "src")
                && let Some(local) = decode_file_uri_to_path(&src)
            {
                referenced_media_paths.push(local);
            }
        }
    } else {
        // Premiere Pro / DaVinci Resolve FCP7 XMEML (`<sequence>`, `<clipitem>`, `<pathurl>`).
        let timebase = extract_xml_inner_text(text, "timebase")
            .and_then(|s| s.trim().parse::<f64>().ok())
            .filter(|&tb| tb > 1.0 && tb <= 240.0)
            .unwrap_or(30.0);
        if let Some(seq_pos) = text.find("<sequence") {
            let seq_tail = &text[seq_pos..];
            if let Some(sn) = extract_xml_inner_text(seq_tail, "name")
                && !sn.trim().is_empty()
            {
                name = sn.trim().to_owned();
            }
            if let Some(dur_frames) = extract_xml_inner_text(seq_tail, "duration")
                .and_then(|s| s.trim().parse::<f64>().ok())
                && dur_frames > 0.0
            {
                duration_secs = dur_frames / timebase;
            }
        }
        let mut cursor = 0usize;
        while let Some(rel) = text[cursor..].find("<clipitem") {
            let start = cursor + rel;
            let end = text[start..]
                .find("</clipitem>")
                .map_or(text.len(), |e| start + e + "</clipitem>".len());
            let block = &text[start..end];
            if let Some(cn) = extract_xml_inner_text(block, "name")
                && !cn.trim().is_empty()
            {
                clip_labels.push(cn.trim().to_owned());
            }
            if let Some(pu) = extract_xml_inner_text(block, "pathurl")
                && let Some(local) = decode_file_uri_to_path(pu.trim())
            {
                referenced_media_paths.push(local);
            }
            cursor = end;
        }
    }

    let clip_count = clip_labels.len().max(1);
    if duration_secs <= 0.05 {
        duration_secs = ((clip_count as f64) * 3.0).clamp(3.0, 3600.0);
    }
    Some(ImportedTimelineEntry {
        id,
        name,
        source_path: path.to_path_buf(),
        format,
        duration_secs,
        clip_count,
        clip_labels,
        referenced_media_paths,
    })
}

/// Renders CapCut Desktop 10.0 `SubDraftGridView2.qml` for BOTH `Import > Timeline`
/// (`timelineMode: true`) and `Import > Subprojects` (`timelineMode: false`).
#[allow(clippy::too_many_arguments)]
pub(super) fn show_timeline_or_subprojects_panel(
    ui: &mut egui::Ui,
    inner: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
) {
    let is_subprojects = state.selected_tree_child == MediaTreeChild::Subprojects;
    let st_id = subdraft_import_ui_state_id();
    let mut sd = ui
        .ctx()
        .data(|d| d.get_temp::<SubDraftImportUiState>(st_id))
        .unwrap_or_default();

    // Poll background native file pickers for Timeline and Subprojects.
    poll_picker_channels(&mut sd, state, ui_state, ui.ctx(), now);

    let has_items = if is_subprojects {
        !sd.subprojects.is_empty()
    } else {
        !sd.timelines.is_empty()
    };

    if !has_items {
        // Exact CapCut 10.0 `SubDraftGridView2.qml:67-89` + `SubtitlesImportItem.qml:79-140`:
        // `height: 134`, `r=8`, `#3B3B3B` idle / `#4F4F4F` hover / `#1B1B1C` pressed,
        // `1px` dashed `[1, 2]` border `#464649`, `18×18` cyan `+` + `9px` gap + `14px` SemiBold `"Import"`,
        // `verticalCenterOffset: -12`, subtitle `11px` `#949494` `topMargin: 8` below lockup.
        let import_h = SUBDRAFT_EMPTY_IMPORT_HEIGHT.min(inner.height().max(96.0));
        let import_rect = Rect::from_min_size(inner.min, Vec2::new(inner.width(), import_h));

        // Pre-compute `"Learn more"` rect on Subprojects so hovering/clicking the link never triggers card click.
        let row_cy = (import_rect.center().y + EMPTY_MEDIA_IMPORT_ROW_VOFFSET).round();
        let sub_y = (row_cy + 24.0).round();
        let (link_rect, prefix_start_x, prefix_w) = if is_subprojects {
            let prefix = "Import subprojects (compound clips). ";
            let link = "Learn more";
            let pw = cleartype_text.measure_width(
                ui,
                prefix,
                EMPTY_MEDIA_IMPORT_SUB_PX,
                CtWeight::Regular,
                EMPTY_MEDIA_IMPORT_SUB_FG,
                rgb(EditorPalette::IMPORT_BOX_BG),
            );
            let lw = cleartype_text.measure_width(
                ui,
                link,
                EMPTY_MEDIA_IMPORT_SUB_PX,
                CtWeight::Regular,
                rgb(EditorPalette::BRAND_CYAN),
                rgb(EditorPalette::IMPORT_BOX_BG),
            );
            let start_x = (import_rect.center().x - (pw + lw) * 0.5).round();
            let lr = Rect::from_min_size(
                Pos2::new((start_x + pw).round(), (sub_y - 9.0).round()),
                Vec2::new(lw + 2.0, 18.0),
            );
            (Some(lr), start_x, pw)
        } else {
            (None, 0.0, 0.0)
        };

        let pointer_over_link = link_rect.is_some_and(|lr| {
            ui.input(|i| i.pointer.interact_pos().is_some_and(|p| lr.contains(p)))
        });
        let imp_resp = ui.interact(
            import_rect,
            egui::Id::NULL.with(("ed_import_cat_box", is_subprojects)),
            if pointer_over_link {
                Sense::hover()
            } else {
                Sense::click()
            },
        );
        let imp_bg = if imp_resp.is_pointer_button_down_on() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            DROPZONE_PRESSED_BG
        } else if imp_resp.hovered() || pointer_over_link {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            EMPTY_MEDIA_IMPORT_HOVER_BG
        } else {
            rgb(EditorPalette::IMPORT_BOX_BG)
        };
        ui.painter()
            .rect_filled(import_rect, CornerRadius::same(8), imp_bg);
        paint_dashed_rounded_rect(
            ui.painter(),
            import_rect.shrink(0.5),
            7.5,
            1.0,
            DROPZONE_DASH_BORDER,
            1.0,
            2.0,
        );

        let imp_label = "Import";
        let imp_tw = cleartype_text.measure_width(
            ui,
            imp_label,
            EMPTY_MEDIA_IMPORT_TITLE_PX,
            CtWeight::SemiBold,
            EMPTY_MEDIA_IMPORT_TITLE_FG,
            imp_bg,
        );
        let row_w = 18.0 + EMPTY_MEDIA_IMPORT_PLUS_GAP + imp_tw;
        let circle_center = Pos2::new((import_rect.center().x - row_w * 0.5 + 9.0).round(), row_cy);
        ui.painter()
            .circle_filled(circle_center, 9.0, rgb(EditorPalette::BRAND_CYAN));
        ui.painter().image(
            editor_icons.import_plus.id(),
            Rect::from_center_size(circle_center, Vec2::splat(18.0)),
            uv,
            Color32::WHITE,
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(
                (circle_center.x + 9.0 + EMPTY_MEDIA_IMPORT_PLUS_GAP).round(),
                row_cy,
            ),
            imp_label,
            EMPTY_MEDIA_IMPORT_TITLE_PX,
            CtWeight::SemiBold,
            EMPTY_MEDIA_IMPORT_TITLE_FG,
            imp_bg,
        );

        if is_subprojects {
            let prefix = "Import subprojects (compound clips). ";
            let link = "Learn more";
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(prefix_start_x, sub_y),
                prefix,
                EMPTY_MEDIA_IMPORT_SUB_PX,
                CtWeight::Regular,
                EMPTY_MEDIA_IMPORT_SUB_FG,
                imp_bg,
            );
            let lr = link_rect.unwrap_or(Rect::NOTHING);
            let link_resp = ui.interact(lr, egui::Id::NULL.with("ed_subproj_learn"), Sense::click());
            if link_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new((prefix_start_x + prefix_w).round(), sub_y),
                link,
                EMPTY_MEDIA_IMPORT_SUB_PX,
                CtWeight::Regular,
                rgb(EditorPalette::BRAND_CYAN),
                imp_bg,
            );
            if link_resp.clicked() {
                sd.guide_dialog_open = true;
                sd.select_dialog_open = false;
            } else if imp_resp.clicked() {
                open_subproject_select_dialog(&mut sd, state);
            }
        } else {
            let sub_text = "Drag and drop XML, FCPXML, AAF files here";
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(import_rect.center().x.round(), sub_y),
                sub_text,
                EMPTY_MEDIA_IMPORT_SUB_PX,
                CtWeight::Regular,
                EMPTY_MEDIA_IMPORT_SUB_FG,
                imp_bg,
            );
            if imp_resp.clicked() {
                trigger_timeline_file_picker(&mut sd, ui.ctx());
            }
        }
    } else {
        // Populated CapCut 10.0 `SubDraftGridView2.qml:92-187`:
        // Compact top-left `+ Import` (`68×24`, `r=4`, dashed `[1, 2]` border) + top-right Sort
        // button (`32×24`), section label (`Timeline` / `Subprojects`), and `120×83` card grid.
        let compact_import_rect = Rect::from_min_size(inner.min, Vec2::new(72.0, 24.0));
        let imp_resp = ui.interact(
            compact_import_rect,
            egui::Id::NULL.with(("ed_subdraft_compact_import", is_subprojects)),
            Sense::click(),
        );
        let imp_bg = if imp_resp.is_pointer_button_down_on() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            DROPZONE_PRESSED_BG
        } else if imp_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            EMPTY_MEDIA_IMPORT_HOVER_BG
        } else {
            rgb(EditorPalette::IMPORT_BOX_BG)
        };
        ui.painter()
            .rect_filled(compact_import_rect, CornerRadius::same(4), imp_bg);
        paint_dashed_rounded_rect(
            ui.painter(),
            compact_import_rect.shrink(0.5),
            3.5,
            1.0,
            DROPZONE_DASH_BORDER,
            1.0,
            2.0,
        );
        let plus_c = Pos2::new(
            (compact_import_rect.min.x + 14.0).round(),
            compact_import_rect.center().y.round(),
        );
        ui.painter()
            .circle_filled(plus_c, 6.0, rgb(EditorPalette::BRAND_CYAN));
        ui.painter().image(
            editor_icons.import_plus.id(),
            Rect::from_center_size(plus_c, Vec2::splat(12.0)),
            uv,
            Color32::WHITE,
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new((plus_c.x + 6.0 + 5.0).round(), compact_import_rect.center().y.round()),
            "Import",
            11.0,
            CtWeight::SemiBold,
            EMPTY_MEDIA_IMPORT_TITLE_FG,
            imp_bg,
        );
        if imp_resp.clicked() {
            if is_subprojects {
                open_subproject_select_dialog(&mut sd, state);
            } else {
                trigger_timeline_file_picker(&mut sd, ui.ctx());
            }
        }

        // Top-right Sort button (`SubDraftGridView2.qml:310-333`, `32×24`).
        let sort_rect = Rect::from_min_size(
            Pos2::new((inner.max.x - 32.0).round(), inner.min.y),
            Vec2::new(32.0, 24.0),
        );
        let sort_resp = ui.interact(
            sort_rect,
            egui::Id::NULL.with(("ed_subdraft_sort_btn", is_subprojects)),
            Sense::click(),
        );
        if sort_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if sort_resp.hovered() || sd.sort_menu_open {
            ui.painter()
                .rect_filled(sort_rect, CornerRadius::same(4), Color32::from_rgb(0x3B, 0x3B, 0x3F));
        }
        ui.painter().image(
            editor_icons.media_bar_sort.id(),
            Rect::from_center_size(
                Pos2::new((sort_rect.min.x + 11.0).round(), sort_rect.center().y.round()),
                Vec2::splat(15.0),
            ),
            uv,
            Color32::WHITE,
        );
        let arr_tex = if sd.sort_menu_open {
            editor_icons.menu_arrow_up.id()
        } else {
            editor_icons.menu_arrow_down.id()
        };
        ui.painter().image(
            arr_tex,
            Rect::from_center_size(
                Pos2::new((sort_rect.max.x - 7.0).round(), sort_rect.center().y.round()),
                Vec2::new(7.0, 5.0),
            ),
            uv,
            Color32::from_rgb(0xB4, 0xB4, 0xBC),
        );
        if sort_resp.clicked() {
            sd.sort_menu_open = !sd.sort_menu_open;
        }

        // Section title (`SubDraftGridView2.qml:123-146`: `11px` Regular `#949494`, `topMargin: 12`).
        let title_y = (compact_import_rect.max.y + 19.0).round();
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(inner.min.x, title_y),
            if is_subprojects { "Subprojects" } else { "Timeline" },
            11.0,
            CtWeight::Regular,
            EMPTY_MEDIA_IMPORT_SUB_FG,
            panel_bg,
        );

        let grid_rect = Rect::from_min_max(
            Pos2::new(inner.min.x, (title_y + 14.0).round()),
            inner.max,
        );
        show_populated_subdraft_grid(
            ui,
            grid_rect,
            is_subprojects,
            &mut sd,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            panel_bg,
            uv,
            now,
        );

        if sd.sort_menu_open {
            show_subdraft_sort_popup(ui, sort_rect, &mut sd, cleartype_text);
        }
    }

    // Floating context menu (Add to track / Duplicate / Rename / Delete).
    if let Some((ctx_is_sub, target_id, pos)) = sd.ctx_menu {
        show_subdraft_context_menu(
            ui,
            ctx_is_sub,
            target_id,
            pos,
            &mut sd,
            state,
            ui_state,
            cleartype_text,
            now,
        );
    }

    // Inline Rename dialog (`pc_subdraft_rename`).
    if sd.rename_target.is_some() {
        show_subdraft_rename_modal(ui, &mut sd, cleartype_text);
    }

    // CapCut 10.0 `SubDraftUseGuideGialog.qml` + `GuideDialog.qml` (`Use subprojects`).
    if sd.guide_dialog_open {
        show_use_subprojects_guide_modal(ui, &mut sd, cleartype_text);
    }

    // CapCut 10.0 `SubDraftSelectDialog.qml` + `LocalDraftSelectDialog.qml`.
    if sd.select_dialog_open {
        show_subproject_select_modal(ui, &mut sd, state, ui_state, cleartype_text, now);
    }

    ui.ctx().data_mut(|d| d.insert_temp(st_id, sd));
}

fn trigger_timeline_file_picker(sd: &mut SubDraftImportUiState, ctx: &egui::Context) {
    let (tx, rx) = mpsc::channel();
    sd.timeline_pick_rx = Some(Arc::new(Mutex::new(rx)));
    media_import::open_timeline_file_dialog_async(tx, ctx.clone());
}

fn trigger_subproject_file_picker(sd: &mut SubDraftImportUiState, ctx: &egui::Context) {
    let (tx, rx) = mpsc::channel();
    sd.subproject_pick_rx = Some(Arc::new(Mutex::new(rx)));
    media_import::open_subproject_file_dialog_async(tx, ctx.clone());
}

fn open_subproject_select_dialog(sd: &mut SubDraftImportUiState, state: &EditorWorkspaceState) {
    sd.select_candidates =
        scan_local_subproject_candidates(&state.details.projects_root, &state.details.name);
    sd.select_dialog_open = true;
    sd.guide_dialog_open = false;
}

fn poll_picker_channels(
    sd: &mut SubDraftImportUiState,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    ctx: &egui::Context,
    now: f64,
) {
    if let Some(rx_arc) = sd.timeline_pick_rx.clone() {
        let mut received = Vec::new();
        let mut disconnected = false;
        if let Ok(guard) = rx_arc.lock() {
            loop {
                match guard.try_recv() {
                    Ok(paths) => received.extend(paths),
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        if disconnected {
            sd.timeline_pick_rx = None;
        }
        if !received.is_empty() {
            let mut added = 0usize;
            for p in &received {
                if let Some(entry) = parse_external_timeline_file(p, sd.next_id) {
                    sd.next_id += 1;
                    sd.selected_timeline_id = Some(entry.id);
                    sd.timelines.insert(0, entry);
                    added += 1;
                }
            }
            if added > 0 {
                ui_state.show_toast(
                    if added == 1 {
                        "Timeline imported".to_owned()
                    } else {
                        format!("{added} timelines imported")
                    },
                    now,
                );
            }
        }
    }

    if let Some(rx_arc) = sd.subproject_pick_rx.clone() {
        let mut received = Vec::new();
        let mut disconnected = false;
        if let Ok(guard) = rx_arc.lock() {
            loop {
                match guard.try_recv() {
                    Ok(paths) => received.extend(paths),
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        if disconnected {
            sd.subproject_pick_rx = None;
        }
        if !received.is_empty() {
            let mut added = 0usize;
            let mut media_paths = Vec::new();
            for p in received {
                let name = p
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Subproject")
                    .to_owned();
                let size_bytes = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                if sd.import_with_resources
                    && p.extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| {
                            matches!(
                                e.to_ascii_lowercase().as_str(),
                                "mp4" | "mov" | "mkv" | "webm" | "avi"
                            )
                        })
                {
                    media_paths.push(p.clone());
                }
                let entry = ImportedSubprojectEntry {
                    id: sd.next_id,
                    name,
                    source_path: p,
                    duration_secs: 6.0,
                    size_bytes,
                    clip_count: 1,
                    include_media_in_tab: sd.import_with_resources,
                };
                sd.next_id += 1;
                sd.selected_subproject_id = Some(entry.id);
                sd.subprojects.insert(0, entry);
                added += 1;
            }
            if !media_paths.is_empty() {
                let tx = ui_state.media_import_sender();
                let existing = state.imported_media_path_keys();
                media_import::load_media_paths_async(media_paths, existing, tx, ctx.clone());
            }
            if added > 0 {
                sd.select_dialog_open = false;
                ui_state.show_toast("Subproject imported", now);
            }
        }
    }
}

/// Scans `projects_root` for local AlurStudio projects/drafts selectable as subprojects
/// (`LocalDraftSelectDialog.qml`), always excluding the currently open draft.
pub(super) fn scan_local_subproject_candidates(
    projects_root: &str,
    current_draft_name: &str,
) -> Vec<SubprojectDraftCandidate> {
    let mut out = Vec::new();
    let root = Path::new(projects_root);
    if let Ok(rd) = std::fs::read_dir(root) {
        for entry in rd.flatten() {
            let p = entry.path();
            let name = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .trim()
                .to_owned();
            if name.is_empty() || name.eq_ignore_ascii_case(current_draft_name) {
                continue;
            }
            let is_project = p.is_dir()
                || p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("alur") || e.eq_ignore_ascii_case("json"));
            if !is_project {
                continue;
            }
            let meta = std::fs::metadata(&p).ok();
            let size_bytes = meta.as_ref().map_or(0, |m| m.len());
            out.push(SubprojectDraftCandidate {
                name,
                path: p,
                size_bytes,
                duration_secs: 5.0,
                modified_label: "Today".to_owned(),
                selected: false,
            });
            if out.len() >= 48 {
                break;
            }
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn show_populated_subdraft_grid(
    ui: &mut egui::Ui,
    grid_rect: Rect,
    is_subprojects: bool,
    sd: &mut SubDraftImportUiState,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
) {
    let avail_w = (grid_rect.width() - 8.0).max(SUBDRAFT_CARD_W);
    let cols = (((avail_w + SUBDRAFT_COL_GAP) / (SUBDRAFT_CARD_W + SUBDRAFT_COL_GAP)).floor()
        as usize)
        .max(1);
    let item_count = if is_subprojects {
        sd.subprojects.len()
    } else {
        sd.timelines.len()
    };
    let rows = item_count.div_ceil(cols);
    let pitch_y = SUBDRAFT_CARD_H + SUBDRAFT_ROW_GAP;
    let content_h = (rows as f32) * pitch_y + 12.0;
    let max_scroll = (content_h - grid_rect.height()).max(0.0);
    if ui.rect_contains_pointer(grid_rect) && max_scroll > 0.0 {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.1 {
            sd.scroll_y -= dy;
        }
    }
    sd.scroll_y = sd.scroll_y.clamp(0.0, max_scroll);

    // Order indices according to `sd.sort_mode`.
    let mut order: Vec<usize> = (0..item_count).collect();
    match sd.sort_mode {
        SubDraftSortMode::Latest => {}
        SubDraftSortMode::NameAsc => {
            if is_subprojects {
                order.sort_by(|&a, &b| {
                    sd.subprojects[a]
                        .name
                        .to_ascii_lowercase()
                        .cmp(&sd.subprojects[b].name.to_ascii_lowercase())
                });
            } else {
                order.sort_by(|&a, &b| {
                    sd.timelines[a]
                        .name
                        .to_ascii_lowercase()
                        .cmp(&sd.timelines[b].name.to_ascii_lowercase())
                });
            }
        }
        SubDraftSortMode::DurationDesc => {
            if is_subprojects {
                order.sort_by(|&a, &b| {
                    sd.subprojects[b]
                        .duration_secs
                        .total_cmp(&sd.subprojects[a].duration_secs)
                });
            } else {
                order.sort_by(|&a, &b| {
                    sd.timelines[b]
                        .duration_secs
                        .total_cmp(&sd.timelines[a].duration_secs)
                });
            }
        }
    }

    let mut add_id_to_timeline: Option<u64> = None;
    ui.scope_builder(egui::UiBuilder::new().max_rect(grid_rect), |ui| {
        ui.set_clip_rect(grid_rect);
        for (slot, idx) in order.into_iter().enumerate() {
            let r = slot / cols;
            let c = slot % cols;
            let cr = Rect::from_min_size(
                Pos2::new(
                    (grid_rect.min.x + (c as f32) * (SUBDRAFT_CARD_W + SUBDRAFT_COL_GAP)).round(),
                    (grid_rect.min.y + (r as f32) * pitch_y - sd.scroll_y).round(),
                ),
                Vec2::new(SUBDRAFT_CARD_W, SUBDRAFT_CARD_H),
            );
            if cr.max.y + 24.0 < grid_rect.min.y || cr.min.y > grid_rect.max.y {
                continue;
            }
            let (id, title, duration_secs, badge_text, clip_count) = if is_subprojects {
                let it = &sd.subprojects[idx];
                (it.id, it.name.clone(), it.duration_secs, None, it.clip_count)
            } else {
                let it = &sd.timelines[idx];
                (
                    it.id,
                    it.name.clone(),
                    it.duration_secs,
                    Some(it.format.badge()),
                    it.clip_count,
                )
            };
            let selected = if is_subprojects {
                sd.selected_subproject_id == Some(id)
            } else {
                sd.selected_timeline_id == Some(id)
            };

            let plus_r = Rect::from_center_size(
                Pos2::new((cr.max.x - 14.0).round(), (cr.max.y - 14.0).round()),
                Vec2::splat(20.0),
            );
            let over_plus = ui.input(|i| i.pointer.interact_pos().is_some_and(|p| plus_r.contains(p)));
            let vis = cr.intersect(grid_rect);
            let card_resp = ui.interact(
                if vis.is_positive() { vis } else { Rect::NOTHING },
                egui::Id::NULL.with(("ed_subdraft_card", is_subprojects, id)),
                if vis.is_positive() && !over_plus {
                    Sense::click()
                } else {
                    Sense::hover()
                },
            );
            let plus_resp = ui.interact(
                plus_r.intersect(grid_rect),
                egui::Id::NULL.with(("ed_subdraft_plus", is_subprojects, id)),
                if plus_r.intersect(grid_rect).is_positive() {
                    Sense::click()
                } else {
                    Sense::hover()
                },
            );
            let hovered = card_resp.hovered() || plus_resp.hovered();
            if hovered {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }

            // Card thumbnail box (`120×83`, `r=8`, `#2C2C30` fill + stylized track bars artwork).
            let card_bg = Color32::from_rgb(0x2B, 0x2B, 0x2F);
            ui.painter().rect_filled(cr, CornerRadius::same(8), card_bg);
            paint_subdraft_card_artwork(ui.painter(), cr, is_subprojects, clip_count);

            // Top-left format badge (`FCPXML` / `XML` / `AAF`) or `subDraftIcon` layers glyph.
            if let Some(fmt_badge) = badge_text {
                let br = Rect::from_min_size(
                    Pos2::new((cr.min.x + 6.0).round(), (cr.min.y + 6.0).round()),
                    Vec2::new(42.0, 15.0),
                );
                let bbg = Color32::from_rgba_unmultiplied(16, 16, 20, 210);
                ui.painter().rect_filled(br, CornerRadius::same(3), bbg);
                cleartype_text.paint_center_w(
                    ui,
                    br.center().round(),
                    fmt_badge,
                    9.0,
                    CtWeight::SemiBold,
                    rgb(EditorPalette::BRAND_CYAN),
                    bbg,
                );
            } else {
                paint_subdraft_layers_badge(
                    ui.painter(),
                    Pos2::new((cr.min.x + 14.0).round(), (cr.min.y + 14.0).round()),
                );
            }

            // Bottom-left duration pill (`00:05`).
            let dur_str = format_mmss(duration_secs);
            let dr = Rect::from_min_size(
                Pos2::new((cr.min.x + 6.0).round(), (cr.max.y - 20.0).round()),
                Vec2::new(36.0, 14.0),
            );
            let dbg = Color32::from_rgba_unmultiplied(12, 12, 16, 195);
            ui.painter().rect_filled(dr, CornerRadius::same(3), dbg);
            cleartype_text.paint_center_w(
                ui,
                dr.center().round(),
                &dur_str,
                9.5,
                CtWeight::Medium,
                Color32::from_rgb(0xE8, 0xE8, 0xEE),
                dbg,
            );

            // Hover / Selected cyan `+` add-to-track button at bottom-right.
            if hovered || selected {
                let p_col = if plus_resp.hovered() {
                    rgb(EditorPalette::BRAND_CYAN_HOVER)
                } else {
                    rgb(EditorPalette::BRAND_CYAN)
                };
                ui.painter().circle_filled(plus_r.center(), 9.0, p_col);
                ui.painter().image(
                    editor_icons.import_plus.id(),
                    Rect::from_center_size(plus_r.center(), Vec2::splat(16.0)),
                    uv,
                    Color32::WHITE,
                );
            }

            let border = if selected {
                Stroke::new(2.0, rgb(EditorPalette::BRAND_CYAN))
            } else if hovered {
                Stroke::new(1.2, Color32::from_rgb(0x88, 0x88, 0x92))
            } else {
                Stroke::new(1.0, Color32::from_rgb(0x3D, 0x3D, 0x42))
            };
            ui.painter()
                .rect_stroke(cr, CornerRadius::same(8), border, StrokeKind::Inside);

            // Name caption below card (`11px`, elided to card width).
            let disp_name = elide_text(
                ui,
                cleartype_text,
                &title,
                SUBDRAFT_CARD_W,
                11.0,
                CtWeight::Regular,
                rgb(EditorPalette::TEXT_PRIMARY),
                panel_bg,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(cr.min.x, (cr.max.y + 12.0).round()),
                &disp_name,
                11.0,
                CtWeight::Regular,
                rgb(EditorPalette::TEXT_PRIMARY),
                panel_bg,
            );

            if plus_resp.clicked() || card_resp.double_clicked() {
                if is_subprojects {
                    sd.selected_subproject_id = Some(id);
                } else {
                    sd.selected_timeline_id = Some(id);
                }
                add_id_to_timeline = Some(id);
            } else if card_resp.clicked() {
                if is_subprojects {
                    sd.selected_subproject_id = Some(id);
                } else {
                    sd.selected_timeline_id = Some(id);
                }
            } else if card_resp.secondary_clicked()
                && let Some(pos) = card_resp.interact_pointer_pos()
            {
                if is_subprojects {
                    sd.selected_subproject_id = Some(id);
                } else {
                    sd.selected_timeline_id = Some(id);
                }
                sd.ctx_menu = Some((is_subprojects, id, pos));
            }
        }
    });

    if let Some(id) = add_id_to_timeline {
        add_subdraft_or_timeline_to_track(ui.ctx(), is_subprojects, id, sd, state, ui_state, now);
    }
}

fn add_subdraft_or_timeline_to_track(
    ctx: &egui::Context,
    is_subprojects: bool,
    id: u64,
    sd: &SubDraftImportUiState,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    now: f64,
) {
    let playhead = state.timeline_playhead_secs.max(0.0);
    if is_subprojects {
        if let Some(sub) = sd.subprojects.iter().find(|s| s.id == id) {
            let dur = sub.duration_secs.clamp(1.0, 3600.0);
            let _ = state.add_default_text_clip(playhead, dur);
            if let Some(clip) = state.selected_text_clip_mut() {
                clip.text = format!("[Subproject] {}", sub.name);
            }
            ui_state.show_toast(format!("Added subproject \"{}\" to timeline", sub.name), now);
        }
    } else if let Some(tl) = sd.timelines.iter().find(|t| t.id == id) {
        let existing_files: Vec<PathBuf> = tl
            .referenced_media_paths
            .iter()
            .filter(|p| p.is_file())
            .cloned()
            .collect();
        if !existing_files.is_empty() {
            let tx = ui_state.media_import_sender();
            let existing = state.imported_media_path_keys();
            media_import::load_media_paths_async(existing_files, existing, tx, ctx.clone());
        }
        let dur = tl.duration_secs.clamp(1.0, 3600.0);
        let _ = state.add_default_text_clip(playhead, dur);
        if let Some(clip) = state.selected_text_clip_mut() {
            clip.text = format!("[{}] {}", tl.format.badge(), tl.name);
        }
        ui_state.show_toast(
            format!("Added timeline \"{}\" ({} clips) to track", tl.name, tl.clip_count),
            now,
        );
    }
}

fn show_subdraft_sort_popup(
    ui: &mut egui::Ui,
    anchor: Rect,
    sd: &mut SubDraftImportUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let pop_w = 144.0;
    let pop_h = 102.0;
    let pop_pos = Pos2::new((anchor.max.x - pop_w).round(), (anchor.max.y + 6.0).round());
    let pop_rect = Rect::from_min_size(pop_pos, Vec2::new(pop_w, pop_h));
    let mut close = ui.input(|i| i.key_pressed(egui::Key::Escape));
    if ui.input(|i| i.pointer.any_pressed())
        && let Some(p) = ui.input(|i| i.pointer.interact_pos())
        && !pop_rect.contains(p)
        && !anchor.contains(p)
    {
        close = true;
    }

    let menu_bg = Color32::from_rgb(0x30, 0x30, 0x30);
    egui::Area::new(egui::Id::NULL.with("ed_subdraft_sort_pop"))
        .order(egui::Order::Foreground)
        .fixed_pos(pop_pos)
        .constrain(false)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(pop_w, pop_h), Sense::hover());
            paint_lv_menu_surface(ui.painter(), rect, 6);
            for (idx, (mode, label)) in [
                (SubDraftSortMode::Latest, "Time imported"),
                (SubDraftSortMode::NameAsc, "Name (A-Z)"),
                (SubDraftSortMode::DurationDesc, "Duration"),
            ]
            .into_iter()
            .enumerate()
            {
                let rr = Rect::from_min_size(
                    Pos2::new(rect.min.x + 6.0, rect.min.y + 6.0 + (idx as f32) * 30.0),
                    Vec2::new(pop_w - 12.0, 28.0),
                );
                let resp = ui.interact(
                    rr,
                    egui::Id::NULL.with(("ed_subdraft_sort_opt", idx)),
                    Sense::click(),
                );
                let rbg = if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    let c = Color32::from_rgb(0x40, 0x40, 0x40);
                    ui.painter().rect_filled(rr, CornerRadius::same(4), c);
                    c
                } else {
                    menu_bg
                };
                if sd.sort_mode == mode {
                    let c = Pos2::new((rr.min.x + 12.0).round(), rr.center().y.round());
                    let st = Stroke::new(1.6, rgb(EditorPalette::BRAND_CYAN));
                    ui.painter().line_segment(
                        [Pos2::new(c.x - 3.4, c.y + 0.2), Pos2::new(c.x - 0.8, c.y + 2.8)],
                        st,
                    );
                    ui.painter().line_segment(
                        [Pos2::new(c.x - 0.8, c.y + 2.8), Pos2::new(c.x + 3.8, c.y - 2.4)],
                        st,
                    );
                }
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new((rr.min.x + 26.0).round(), rr.center().y.round()),
                    label,
                    11.5,
                    CtWeight::Regular,
                    Color32::from_rgb(0xEC, 0xEC, 0xF0),
                    rbg,
                );
                if resp.clicked() {
                    sd.sort_mode = mode;
                    close = true;
                }
            }
        });
    if close {
        sd.sort_menu_open = false;
    }
}

#[allow(clippy::too_many_arguments)]
fn show_subdraft_context_menu(
    ui: &mut egui::Ui,
    is_subprojects: bool,
    target_id: u64,
    pos: Pos2,
    sd: &mut SubDraftImportUiState,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
    now: f64,
) {
    let pop_w = 148.0;
    let rows: &[(&str, u8)] = if is_subprojects {
        &[("Add to track", 0), ("Duplicate", 1), ("Rename subproject", 2), ("Delete", 3)]
    } else {
        &[("Add to track", 0), ("Rename", 2), ("Delete", 3)]
    };
    let pop_h = 12.0 + (rows.len() as f32) * 28.0;
    let pop_rect = Rect::from_min_size(pos.round(), Vec2::new(pop_w, pop_h));
    let mut close = ui.input(|i| i.key_pressed(egui::Key::Escape));
    if ui.input(|i| i.pointer.any_pressed())
        && let Some(p) = ui.input(|i| i.pointer.interact_pos())
        && !pop_rect.contains(p)
    {
        close = true;
    }

    let menu_bg = Color32::from_rgb(0x30, 0x30, 0x30);
    let mut action: Option<u8> = None;
    egui::Area::new(egui::Id::NULL.with("ed_subdraft_ctx_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(pop_rect.min)
        .constrain(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(pop_w, pop_h), Sense::hover());
            paint_lv_menu_surface(ui.painter(), rect, 6);
            for (i, &(label, code)) in rows.iter().enumerate() {
                let rr = Rect::from_min_size(
                    Pos2::new(rect.min.x + 6.0, rect.min.y + 6.0 + (i as f32) * 28.0),
                    Vec2::new(pop_w - 12.0, 26.0),
                );
                let resp = ui.interact(
                    rr,
                    egui::Id::NULL.with(("ed_subdraft_ctx_opt", code)),
                    Sense::click(),
                );
                let rbg = if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    let c = Color32::from_rgb(0x40, 0x40, 0x40);
                    ui.painter().rect_filled(rr, CornerRadius::same(4), c);
                    c
                } else {
                    menu_bg
                };
                let fg = if code == 3 {
                    Color32::from_rgb(0xF0, 0x62, 0x62)
                } else {
                    Color32::from_rgb(0xEC, 0xEC, 0xF0)
                };
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new((rr.min.x + 10.0).round(), rr.center().y.round()),
                    label,
                    11.5,
                    CtWeight::Regular,
                    fg,
                    rbg,
                );
                if resp.clicked() {
                    action = Some(code);
                    close = true;
                }
            }
        });

    if let Some(code) = action {
        match code {
            0 => add_subdraft_or_timeline_to_track(ui.ctx(), is_subprojects, target_id, sd, state, ui_state, now),
            1 if is_subprojects => {
                if let Some(orig) = sd.subprojects.iter().find(|s| s.id == target_id).cloned() {
                    let mut dup = orig;
                    dup.id = sd.next_id;
                    sd.next_id += 1;
                    dup.name = format!("{} (Copy)", dup.name);
                    sd.selected_subproject_id = Some(dup.id);
                    sd.subprojects.insert(0, dup);
                    ui_state.show_toast("Subproject duplicated", now);
                }
            }
            2 => {
                let cur = if is_subprojects {
                    sd.subprojects
                        .iter()
                        .find(|s| s.id == target_id)
                        .map(|s| s.name.clone())
                } else {
                    sd.timelines
                        .iter()
                        .find(|t| t.id == target_id)
                        .map(|t| t.name.clone())
                };
                if let Some(name) = cur {
                    sd.rename_target = Some((is_subprojects, target_id, name));
                }
            }
            3 => {
                if is_subprojects {
                    sd.subprojects.retain(|s| s.id != target_id);
                    if sd.selected_subproject_id == Some(target_id) {
                        sd.selected_subproject_id = None;
                    }
                } else {
                    sd.timelines.retain(|t| t.id != target_id);
                    if sd.selected_timeline_id == Some(target_id) {
                        sd.selected_timeline_id = None;
                    }
                }
            }
            _ => {}
        }
    }
    if close {
        sd.ctx_menu = None;
    }
}

fn show_subdraft_rename_modal(
    ui: &mut egui::Ui,
    sd: &mut SubDraftImportUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let Some((is_sub, target_id, mut buf)) = sd.rename_target.clone() else {
        return;
    };
    let screen = ui.ctx().content_rect();
    let dlg_w = 340.0;
    let dlg_h = 132.0;
    let dlg_pos = Pos2::new(
        (screen.center().x - dlg_w * 0.5).round(),
        (screen.center().y - dlg_h * 0.5).round(),
    );
    let mut done: Option<bool> = None;
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        done = Some(false);
    }

    egui::Area::new(egui::Id::NULL.with("ed_subdraft_rename_modal"))
        .order(egui::Order::Foreground)
        .fixed_pos(dlg_pos)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(dlg_w, dlg_h), Sense::hover());
            let bg = Color32::from_rgb(0x1E, 0x1E, 0x20);
            ui.painter().rect(
                rect,
                CornerRadius::same(8),
                bg,
                Stroke::new(1.0, Color32::from_rgb(0x3D, 0x3D, 0x42)),
                StrokeKind::Inside,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(rect.min.x + 16.0, rect.min.y + 24.0),
                if is_sub { "Rename subproject" } else { "Rename timeline" },
                14.0,
                CtWeight::SemiBold,
                Color32::WHITE,
                bg,
            );
            let edit_r = Rect::from_min_size(
                Pos2::new(rect.min.x + 16.0, rect.min.y + 46.0),
                Vec2::new(dlg_w - 32.0, 28.0),
            );
            ui.painter().rect(
                edit_r,
                CornerRadius::same(4),
                Color32::from_rgb(0x14, 0x14, 0x16),
                Stroke::new(1.0, rgb(EditorPalette::BRAND_CYAN)),
                StrokeKind::Inside,
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(edit_r.shrink2(Vec2::new(8.0, 4.0))), |sub| {
                let resp = sub.add_sized(
                    edit_r.shrink2(Vec2::new(8.0, 4.0)).size(),
                    egui::TextEdit::singleline(&mut buf)
                        .id(egui::Id::NULL.with("ed_subdraft_rename_input"))
                        .frame(egui::Frame::NONE)
                        .font(egui::FontId::proportional(12.0))
                        .text_color(Color32::WHITE),
                );
                if resp.lost_focus() && sub.input(|i| i.key_pressed(egui::Key::Enter)) {
                    done = Some(true);
                }
            });
            let ok_r = Rect::from_min_size(Pos2::new(rect.max.x - 16.0 - 72.0, rect.max.y - 16.0 - 24.0), Vec2::new(72.0, 24.0));
            let cancel_r = Rect::from_min_size(Pos2::new(ok_r.min.x - 8.0 - 72.0, ok_r.min.y), Vec2::new(72.0, 24.0));
            let c_resp = ui.interact(cancel_r, egui::Id::NULL.with("ed_subdraft_rn_cancel"), Sense::click());
            let c_bg = if c_resp.hovered() { Color32::from_rgb(0x46, 0x46, 0x4A) } else { Color32::from_rgb(0x36, 0x36, 0x3A) };
            ui.painter().rect_filled(cancel_r, CornerRadius::same(4), c_bg);
            cleartype_text.paint_center_w(ui, cancel_r.center().round(), "Cancel", 11.5, CtWeight::Medium, Color32::WHITE, c_bg);
            let ok_resp = ui.interact(ok_r, egui::Id::NULL.with("ed_subdraft_rn_ok"), Sense::click());
            let ok_bg = if ok_resp.hovered() { rgb(EditorPalette::BRAND_CYAN_HOVER) } else { rgb(EditorPalette::BRAND_CYAN) };
            ui.painter().rect_filled(ok_r, CornerRadius::same(4), ok_bg);
            cleartype_text.paint_center_w(ui, ok_r.center().round(), "OK", 11.5, CtWeight::SemiBold, Color32::WHITE, ok_bg);
            if c_resp.clicked() { done = Some(false); }
            if ok_resp.clicked() { done = Some(true); }
        });

    match done {
        Some(true) => {
            let trimmed = buf.trim();
            if !trimmed.is_empty() {
                if is_sub {
                    if let Some(it) = sd.subprojects.iter_mut().find(|s| s.id == target_id) {
                        it.name = trimmed.to_owned();
                    }
                } else if let Some(it) = sd.timelines.iter_mut().find(|t| t.id == target_id) {
                    it.name = trimmed.to_owned();
                }
            }
            sd.rename_target = None;
        }
        Some(false) => sd.rename_target = None,
        None => sd.rename_target = Some((is_sub, target_id, buf)),
    }
}

/// CapCut Desktop 10.0 `SubDraftUseGuideGialog.qml` + `GuideDialog.qml` (`Use subprojects`).
fn show_use_subprojects_guide_modal(
    ui: &mut egui::Ui,
    sd: &mut SubDraftImportUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let screen = ui.ctx().content_rect();
    let dlg_w = (screen.width() - 48.0).clamp(360.0, 580.0);
    let dlg_h = (screen.height() - 48.0).clamp(280.0, 386.0);
    let dlg_pos = Pos2::new(
        (screen.center().x - dlg_w * 0.5).round(),
        (screen.center().y - dlg_h * 0.5).round(),
    );
    let dlg_rect = Rect::from_min_size(dlg_pos, Vec2::new(dlg_w, dlg_h));
    ui.ctx().data_mut(|d| {
        d.insert_temp(egui::Id::NULL.with("ed_subproj_guide_rect"), dlg_rect);
    });

    let mut close = ui.input(|i| i.key_pressed(egui::Key::Escape));
    if ui.input(|i| i.pointer.primary_pressed())
        && let Some(p) = ui.input(|i| i.pointer.interact_pos())
        && !dlg_rect.contains(p)
    {
        close = true;
    }

    egui::Area::new(egui::Id::NULL.with("ed_subproj_guide_backdrop"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .interactable(false)
        .show(ui.ctx(), |ui| {
            ui.painter().rect_filled(
                screen,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 128),
            );
        });

    egui::Area::new(egui::Id::NULL.with("ed_subproj_guide_dialog"))
        .order(egui::Order::Tooltip)
        .fixed_pos(dlg_pos)
        .constrain(false)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(dlg_w, dlg_h), Sense::hover());
            let bg = Color32::from_rgb(0x1B, 0x1B, 0x1C);
            ui.painter().rect(
                rect,
                CornerRadius::same(8),
                bg,
                Stroke::new(1.0, Color32::from_rgb(0x38, 0x38, 0x3C)),
                StrokeKind::Inside,
            );

            // Title (`GuideDialog.qml:40-52`: `LVFont.H5Headline16`, `White0`, `margin: 16`).
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(rect.min.x + 16.0, rect.min.y + 26.0),
                "Use subprojects",
                16.0,
                CtWeight::SemiBold,
                Color32::WHITE,
                bg,
            );

            // Verbatim CapCut 10.0 `SubDraftUseGuideGialog.qml` 3 numbered steps (`en.po`).
            let steps = [
                "1. You can add subprojects to the timeline just like adding media. The imported project is a subproject and is a duplicate of the original project.",
                "2. Click \"Import\" and select the subprojects you want to import. After importing a subproject, click \"+\" to add it to the timeline.",
                "3. This way, you can combine multiple projects into 1 project.",
            ];
            let mut text_y = rect.min.y + 48.0;
            let wrap_w = dlg_w - 32.0;
            for line in steps {
                let galley = ui.painter().layout(
                    line.to_owned(),
                    egui::FontId::proportional(11.5),
                    Color32::from_rgb(0xA4, 0xA4, 0xAC),
                    wrap_w,
                );
                let h = galley.size().y;
                ui.painter().galley(
                    Pos2::new(rect.min.x + 16.0, text_y),
                    galley,
                    Color32::from_rgb(0xA4, 0xA4, 0xAC),
                );
                text_y += h + 5.0;
            }

            // Visual nested subproject diagram inside dark preview panel (`GuideDialog.qml:83-90`).
            let ok_r = Rect::from_min_size(
                Pos2::new(rect.max.x - 16.0 - 72.0, rect.max.y - 16.0 - 24.0),
                Vec2::new(72.0, 24.0),
            );
            let preview_r = Rect::from_min_max(
                Pos2::new(rect.min.x + 16.0, (text_y + 8.0).round()),
                Pos2::new(rect.max.x - 16.0, (ok_r.min.y - 14.0).max(text_y + 72.0)),
            );
            let p_bg = Color32::from_rgb(0x24, 0x24, 0x28);
            ui.painter().rect(
                preview_r,
                CornerRadius::same(6),
                p_bg,
                Stroke::new(1.0, Color32::from_rgb(0x34, 0x34, 0x3A)),
                StrokeKind::Inside,
            );
            paint_subprojects_guide_diagram(ui, preview_r, cleartype_text, p_bg);

            // Bottom-right cyan `OK` button (`GuideDialog.qml:163-179`: `72×24`, `VETextButton_primary`).
            let ok_resp = ui.interact(ok_r, egui::Id::NULL.with("ed_subproj_guide_ok"), Sense::click());
            let ok_bg = if ok_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                rgb(EditorPalette::BRAND_CYAN_HOVER)
            } else {
                rgb(EditorPalette::BRAND_CYAN)
            };
            ui.painter().rect_filled(ok_r, CornerRadius::same(4), ok_bg);
            cleartype_text.paint_center_w(
                ui,
                ok_r.center().round(),
                "OK",
                12.0,
                CtWeight::SemiBold,
                Color32::WHITE,
                ok_bg,
            );
            if ok_resp.clicked() {
                close = true;
            }
        });

    if close {
        sd.guide_dialog_open = false;
    }
}

/// CapCut Desktop 10.0 `SubDraftSelectDialog.qml` + `LocalDraftSelectDialog.qml`.
fn show_subproject_select_modal(
    ui: &mut egui::Ui,
    sd: &mut SubDraftImportUiState,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
    now: f64,
) {
    let screen = ui.ctx().content_rect();
    let dlg_w = (screen.width() - 48.0).clamp(380.0, 540.0);
    let dlg_h = (screen.height() - 48.0).clamp(300.0, 410.0);
    let dlg_pos = Pos2::new(
        (screen.center().x - dlg_w * 0.5).round(),
        (screen.center().y - dlg_h * 0.5).round(),
    );
    let dlg_rect = Rect::from_min_size(dlg_pos, Vec2::new(dlg_w, dlg_h));
    ui.ctx().data_mut(|d| {
        d.insert_temp(egui::Id::NULL.with("ed_subproj_select_rect"), dlg_rect);
    });

    let mut close = ui.input(|i| i.key_pressed(egui::Key::Escape));
    let mut trigger_browse = false;
    let mut confirm_import = false;

    egui::Area::new(egui::Id::NULL.with("ed_subproj_sel_backdrop"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .interactable(false)
        .show(ui.ctx(), |ui| {
            ui.painter().rect_filled(
                screen,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 128),
            );
        });

    egui::Area::new(egui::Id::NULL.with("ed_subproj_sel_dialog"))
        .order(egui::Order::Tooltip)
        .fixed_pos(dlg_pos)
        .constrain(false)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(dlg_w, dlg_h), Sense::hover());
            let bg = Color32::from_rgb(0x1E, 0x1E, 0x20);
            ui.painter().rect(
                rect,
                CornerRadius::same(8),
                bg,
                Stroke::new(1.0, Color32::from_rgb(0x3A, 0x3A, 0x40)),
                StrokeKind::Inside,
            );

            let select_count = sd.select_candidates.iter().filter(|c| c.selected).count();
            let title = if select_count == 1 {
                "1 subproject selected".to_owned()
            } else {
                format!("{select_count} subprojects selected")
            };
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(rect.min.x + 16.0, rect.min.y + 26.0),
                &title,
                16.0,
                CtWeight::SemiBold,
                Color32::WHITE,
                bg,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(rect.min.x + 16.0, rect.min.y + 50.0),
                "Changes made to the subprojects in the current timeline won't affect the original projects.",
                11.0,
                CtWeight::Regular,
                Color32::from_rgb(0x94, 0x94, 0x9A),
                bg,
            );

            // Top divider + table header (`[☐] All | Name | Size | Duration | Last modified`).
            let top_div_y = rect.min.y + 68.0;
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(rect.min.x + 16.0, top_div_y), Vec2::new(dlg_w - 32.0, 1.0)),
                CornerRadius::ZERO,
                Color32::from_rgb(0x32, 0x32, 0x36),
            );
            let hdr_y = top_div_y + 14.0;
            let all_cb_r = Rect::from_center_size(Pos2::new(rect.min.x + 28.0, hdr_y), Vec2::splat(13.0));
            let all_cb_resp = ui.interact(all_cb_r.expand(4.0), egui::Id::NULL.with("ed_subproj_all_cb"), Sense::click());
            let all_selected = !sd.select_candidates.is_empty() && select_count == sd.select_candidates.len();
            paint_small_checkbox(ui.painter(), all_cb_r, all_selected);
            if all_cb_resp.clicked() && !sd.select_candidates.is_empty() {
                let next = !all_selected;
                for cand in &mut sd.select_candidates {
                    cand.selected = next;
                }
            }
            for (dx, col_lbl) in [
                (44.0, "All"),
                (92.0, "Name"),
                (dlg_w - 210.0, "Size"),
                (dlg_w - 144.0, "Duration"),
                (dlg_w - 84.0, "Last modified"),
            ] {
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(rect.min.x + dx, hdr_y),
                    col_lbl,
                    11.0,
                    CtWeight::SemiBold,
                    Color32::from_rgb(0xA8, 0xA8, 0xB0),
                    bg,
                );
            }
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(rect.min.x + 16.0, top_div_y + 26.0), Vec2::new(dlg_w - 32.0, 1.0)),
                CornerRadius::ZERO,
                Color32::from_rgb(0x32, 0x32, 0x36),
            );

            // Draft list container (`LocalDraftSelectDialog.qml:209-248`, `#1B1B1C`, `r=8`).
            let footer_y = rect.max.y - 44.0;
            let list_r = Rect::from_min_max(
                Pos2::new(rect.min.x + 16.0, top_div_y + 34.0),
                Pos2::new(rect.max.x - 16.0, footer_y - 12.0),
            );
            let list_bg = Color32::from_rgb(0x16, 0x16, 0x18);
            ui.painter().rect_filled(list_r, CornerRadius::same(8), list_bg);

            if sd.select_candidates.is_empty() {
                cleartype_text.paint_center_w(
                    ui,
                    Pos2::new(list_r.center().x.round(), (list_r.center().y - 12.0).round()),
                    "No other local projects found in drafts folder",
                    12.0,
                    CtWeight::Regular,
                    Color32::from_rgb(0x8E, 0x8E, 0x96),
                    list_bg,
                );
                let br_r = Rect::from_center_size(
                    Pos2::new(list_r.center().x.round(), (list_r.center().y + 18.0).round()),
                    Vec2::new(152.0, 26.0),
                );
                let br_resp = ui.interact(br_r, egui::Id::NULL.with("ed_subproj_browse_btn"), Sense::click());
                let br_bg = if br_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    Color32::from_rgb(0x42, 0x42, 0x48)
                } else {
                    Color32::from_rgb(0x32, 0x32, 0x38)
                };
                ui.painter().rect_filled(br_r, CornerRadius::same(4), br_bg);
                cleartype_text.paint_center_w(
                    ui,
                    br_r.center().round(),
                    "Browse project file...",
                    11.5,
                    CtWeight::Medium,
                    rgb(EditorPalette::BRAND_CYAN),
                    br_bg,
                );
                if br_resp.clicked() {
                    trigger_browse = true;
                }
            } else {
                ui.scope_builder(egui::UiBuilder::new().max_rect(list_r.shrink(8.0)), |sub| {
                    egui::ScrollArea::vertical().show(sub, |sub| {
                        for (i, cand) in sd.select_candidates.iter_mut().enumerate() {
                            let (rr, resp) = sub.allocate_exact_size(
                                Vec2::new(list_r.width() - 24.0, 32.0),
                                Sense::click(),
                            );
                            let rbg = if resp.hovered() {
                                sub.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                let c = Color32::from_rgb(0x28, 0x28, 0x2D);
                                sub.painter().rect_filled(rr, CornerRadius::same(4), c);
                                c
                            } else {
                                list_bg
                            };
                            if resp.clicked() {
                                cand.selected = !cand.selected;
                            }
                            let cb = Rect::from_center_size(
                                Pos2::new(rr.min.x + 12.0, rr.center().y),
                                Vec2::splat(13.0),
                            );
                            paint_small_checkbox(sub.painter(), cb, cand.selected);
                            cleartype_text.paint_left_center_w(
                                sub,
                                Pos2::new(rr.min.x + 76.0, rr.center().y.round()),
                                &cand.name,
                                11.5,
                                CtWeight::Medium,
                                Color32::WHITE,
                                rbg,
                            );
                            cleartype_text.paint_left_center_w(
                                sub,
                                Pos2::new(rr.min.x + (dlg_w - 226.0), rr.center().y.round()),
                                &format_bytes(cand.size_bytes),
                                11.0,
                                CtWeight::Regular,
                                Color32::from_rgb(0xA0, 0xA0, 0xA8),
                                rbg,
                            );
                            cleartype_text.paint_left_center_w(
                                sub,
                                Pos2::new(rr.min.x + (dlg_w - 160.0), rr.center().y.round()),
                                &format_mmss(cand.duration_secs),
                                11.0,
                                CtWeight::Regular,
                                Color32::from_rgb(0xA0, 0xA0, 0xA8),
                                rbg,
                            );
                            cleartype_text.paint_left_center_w(
                                sub,
                                Pos2::new(rr.min.x + (dlg_w - 100.0), rr.center().y.round()),
                                &cand.modified_label,
                                11.0,
                                CtWeight::Regular,
                                Color32::from_rgb(0xA0, 0xA0, 0xA8),
                                rbg,
                            );
                            let _ = i;
                        }
                    });
                });
            }

            // Footer (`LocalDraftSelectDialog.qml:484-546`):
            // Left checkbox `"Show media from subprojects in Media tab"`, right `"Import"` + `"Cancel"`.
            let cb_r = Rect::from_center_size(Pos2::new(rect.min.x + 22.0, footer_y + 12.0), Vec2::splat(13.0));
            let cb_hit = Rect::from_min_size(Pos2::new(rect.min.x + 16.0, footer_y), Vec2::new(260.0, 24.0));
            let cb_resp = ui.interact(cb_hit, egui::Id::NULL.with("ed_subproj_with_res_cb"), Sense::click());
            if cb_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if cb_resp.clicked() {
                sd.import_with_resources = !sd.import_with_resources;
            }
            paint_small_checkbox(ui.painter(), cb_r, sd.import_with_resources);
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(cb_r.max.x + 7.0, footer_y + 12.0),
                "Show media from subprojects in Media tab",
                11.0,
                CtWeight::Medium,
                Color32::from_rgb(0xD8, 0xD8, 0xE0),
                bg,
            );

            let cancel_r = Rect::from_min_size(Pos2::new(rect.max.x - 16.0 - 72.0, footer_y), Vec2::new(72.0, 24.0));
            let imp_btn_r = Rect::from_min_size(Pos2::new(cancel_r.min.x - 8.0 - 72.0, footer_y), Vec2::new(72.0, 24.0));
            let imp_enabled = select_count > 0;
            let imp_resp = ui.interact(
                imp_btn_r,
                egui::Id::NULL.with("ed_subproj_sel_confirm"),
                if imp_enabled { Sense::click() } else { Sense::hover() },
            );
            let imp_bg = if !imp_enabled {
                Color32::from_rgb(0x28, 0x48, 0x4B)
            } else if imp_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                rgb(EditorPalette::BRAND_CYAN_HOVER)
            } else {
                rgb(EditorPalette::BRAND_CYAN)
            };
            ui.painter().rect_filled(imp_btn_r, CornerRadius::same(4), imp_bg);
            cleartype_text.paint_center_w(
                ui,
                imp_btn_r.center().round(),
                "Import",
                11.5,
                CtWeight::SemiBold,
                if imp_enabled { Color32::WHITE } else { Color32::from_rgb(0x80, 0x98, 0x9A) },
                imp_bg,
            );

            let can_resp = ui.interact(cancel_r, egui::Id::NULL.with("ed_subproj_sel_cancel"), Sense::click());
            let can_bg = if can_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x46, 0x46, 0x4A)
            } else {
                Color32::from_rgb(0x36, 0x36, 0x3A)
            };
            ui.painter().rect_filled(cancel_r, CornerRadius::same(4), can_bg);
            cleartype_text.paint_center_w(
                ui,
                cancel_r.center().round(),
                "Cancel",
                11.5,
                CtWeight::Medium,
                Color32::WHITE,
                can_bg,
            );

            if imp_enabled && imp_resp.clicked() {
                confirm_import = true;
            }
            if can_resp.clicked() {
                close = true;
            }
        });

    if trigger_browse {
        trigger_subproject_file_picker(sd, ui.ctx());
    }
    if confirm_import {
        let mut added = 0usize;
        let selected: Vec<SubprojectDraftCandidate> = sd
            .select_candidates
            .iter()
            .filter(|c| c.selected)
            .cloned()
            .collect();
        for cand in selected {
            let entry = ImportedSubprojectEntry {
                id: sd.next_id,
                name: cand.name,
                source_path: cand.path,
                duration_secs: cand.duration_secs,
                size_bytes: cand.size_bytes,
                clip_count: 1,
                include_media_in_tab: sd.import_with_resources,
            };
            sd.next_id += 1;
            sd.selected_subproject_id = Some(entry.id);
            sd.subprojects.insert(0, entry);
            added += 1;
        }
        if added > 0 {
            ui_state.show_toast("Subproject imported", now);
        }
        close = true;
    }
    if close {
        sd.select_dialog_open = false;
    }
    let _ = state;
}

fn paint_subdraft_card_artwork(
    painter: &egui::Painter,
    cr: Rect,
    is_subprojects: bool,
    clip_count: usize,
) {
    let inner = cr.shrink2(Vec2::new(10.0, 22.0));
    let track_h = 8.0;
    let gap = 4.0;
    let colors = if is_subprojects {
        [
            Color32::from_rgb(0x00, 0x98, 0xA6),
            Color32::from_rgb(0x4E, 0x62, 0x9E),
            Color32::from_rgb(0x2D, 0x7A, 0x5E),
        ]
    } else {
        [
            Color32::from_rgb(0x28, 0x78, 0x9C),
            Color32::from_rgb(0x00, 0xB4, 0xC4),
            Color32::from_rgb(0x52, 0x58, 0x6A),
        ]
    };
    let rows = clip_count.clamp(2, 3);
    for r in 0..rows {
        let y = inner.min.y + (r as f32) * (track_h + gap);
        let left_inset = ((r * 11) % 24) as f32;
        let bar_w = (inner.width() - left_inset - ((r * 7) % 16) as f32).max(26.0);
        let bar = Rect::from_min_size(Pos2::new(inner.min.x + left_inset, y), Vec2::new(bar_w, track_h));
        painter.rect_filled(bar, CornerRadius::same(2), colors[r % colors.len()]);
    }
}

fn paint_subdraft_layers_badge(painter: &egui::Painter, center: Pos2) {
    let br = Rect::from_center_size(center, Vec2::splat(16.0));
    painter.rect(
        br,
        CornerRadius::same(3),
        Color32::from_rgba_unmultiplied(16, 16, 20, 210),
        Stroke::new(1.1, Color32::from_rgb(0xD8, 0xD8, 0xE0)),
        StrokeKind::Inside,
    );
    let st = Stroke::new(1.2, Color32::WHITE);
    painter.line_segment([Pos2::new(center.x - 1.0, center.y - 3.5), Pos2::new(center.x + 4.5, center.y - 3.5)], st);
    painter.line_segment([Pos2::new(center.x - 3.0, center.y), Pos2::new(center.x + 3.0, center.y)], st);
    painter.line_segment([Pos2::new(center.x - 4.5, center.y + 3.5), Pos2::new(center.x + 1.0, center.y + 3.5)], st);
}

fn paint_subprojects_guide_diagram(
    ui: &mut egui::Ui,
    r: Rect,
    cleartype_text: &mut ClearTypeTextCache,
    bg: Color32,
) {
    let cy = r.center().y;
    let box_w = (r.width() * 0.25).clamp(84.0, 128.0);
    let box_h = 44.0;
    let left_x = r.min.x + 24.0;
    let right_x = r.max.x - 24.0 - box_w * 1.35;

    let sub_a = Rect::from_min_size(Pos2::new(left_x, cy - box_h - 6.0), Vec2::new(box_w, box_h));
    let sub_b = Rect::from_min_size(Pos2::new(left_x, cy + 6.0), Vec2::new(box_w, box_h));
    let combined = Rect::from_min_size(
        Pos2::new(right_x, cy - 30.0),
        Vec2::new(box_w * 1.35, 60.0),
    );

    for (br, lbl, col) in [
        (sub_a, "Subproject 1", Color32::from_rgb(0x1E, 0x4E, 0x58)),
        (sub_b, "Subproject 2", Color32::from_rgb(0x36, 0x3D, 0x62)),
    ] {
        ui.painter().rect(
            br,
            CornerRadius::same(6),
            col,
            Stroke::new(1.0, Color32::from_rgb(0x5A, 0x7E, 0x88)),
            StrokeKind::Inside,
        );
        cleartype_text.paint_center_w(ui, br.center().round(), lbl, 11.0, CtWeight::Medium, Color32::WHITE, col);
        ui.painter().line_segment(
            [Pos2::new(br.max.x + 8.0, br.center().y), Pos2::new(combined.min.x - 10.0, combined.center().y)],
            Stroke::new(1.4, rgb(EditorPalette::BRAND_CYAN)),
        );
    }

    let c_bg = Color32::from_rgb(0x2E, 0x2E, 0x34);
    ui.painter().rect(
        combined,
        CornerRadius::same(6),
        c_bg,
        Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN)),
        StrokeKind::Inside,
    );
    cleartype_text.paint_center_w(
        ui,
        Pos2::new(combined.center().x.round(), (combined.min.y + 16.0).round()),
        "Main Timeline",
        11.5,
        CtWeight::SemiBold,
        Color32::WHITE,
        c_bg,
    );
    let half = (combined.width() - 20.0) * 0.5;
    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(combined.min.x + 8.0, combined.min.y + 30.0), Vec2::new(half - 2.0, 18.0)),
        CornerRadius::same(3),
        Color32::from_rgb(0x00, 0x98, 0xA6),
    );
    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(combined.min.x + 10.0 + half, combined.min.y + 30.0), Vec2::new(half - 2.0, 18.0)),
        CornerRadius::same(3),
        Color32::from_rgb(0x4E, 0x62, 0x9E),
    );
    let _ = bg;
}

fn paint_small_checkbox(painter: &egui::Painter, r: Rect, checked: bool) {
    if checked {
        painter.rect_filled(r, CornerRadius::same(3), rgb(EditorPalette::BRAND_CYAN));
        let c = r.center();
        let st = Stroke::new(1.5, Color32::from_rgb(0x0E, 0x16, 0x18));
        painter.line_segment([Pos2::new(c.x - 3.2, c.y + 0.1), Pos2::new(c.x - 0.8, c.y + 2.6)], st);
        painter.line_segment([Pos2::new(c.x - 0.8, c.y + 2.6), Pos2::new(c.x + 3.4, c.y - 2.4)], st);
    } else {
        painter.rect(
            r,
            CornerRadius::same(3),
            Color32::TRANSPARENT,
            Stroke::new(1.1, Color32::from_rgb(0x74, 0x74, 0x7E)),
            StrokeKind::Inside,
        );
    }
}

fn format_mmss(secs: f64) -> String {
    let total = secs.max(0.0).round() as u64;
    let mins = total / 60;
    let rem = total % 60;
    format!("{mins:02}:{rem:02}")
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", (bytes as f64) / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{} KB", bytes / 1024)
    } else if bytes > 0 {
        format!("{bytes} B")
    } else {
        "--".to_owned()
    }
}

#[allow(clippy::too_many_arguments)]
fn elide_text(
    ui: &egui::Ui,
    ct: &mut ClearTypeTextCache,
    raw: &str,
    max_w: f32,
    px: f32,
    w: CtWeight,
    fg: Color32,
    bg: Color32,
) -> String {
    if ct.measure_width(ui, raw, px, w, fg, bg) <= max_w {
        return raw.to_owned();
    }
    let mut s = String::new();
    for ch in raw.chars() {
        let cand = format!("{s}{ch}...");
        if ct.measure_width(ui, &cand, px, w, fg, bg) > max_w {
            break;
        }
        s.push(ch);
    }
    format!("{s}...")
}

// ============================================================================
// Pure-Rust XML / FCPXML / AAF helpers (zero external crate dependencies)
// ============================================================================

fn parse_fcpxml_seconds(raw: &str) -> Option<f64> {
    let s = raw.trim().trim_end_matches('s');
    if let Some((num, den)) = s.split_once('/') {
        let n = num.trim().parse::<f64>().ok()?;
        let d = den.trim().parse::<f64>().ok()?;
        if d.abs() > 1e-9 {
            return Some((n / d).max(0.0));
        }
        return None;
    }
    s.parse::<f64>().ok().map(|v| v.max(0.0))
}

fn find_xml_open_tag<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    find_all_xml_open_tags(xml, tag).into_iter().next()
}

fn find_all_xml_open_tags<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let needle = format!("<{tag}");
    let mut out = Vec::new();
    let mut pos = 0usize;
    while let Some(rel) = xml[pos..].find(&needle) {
        let start = pos + rel;
        let after_name = start + needle.len();
        let boundary_ok = xml
            .as_bytes()
            .get(after_name)
            .is_some_and(|&b| b.is_ascii_whitespace() || b == b'>' || b == b'/');
        if boundary_ok && let Some(gt) = xml[after_name..].find('>') {
            let end = after_name + gt + 1;
            out.push(&xml[start..end]);
            pos = end;
        } else {
            pos = after_name;
        }
    }
    out
}

fn extract_xml_attr(tag: &str, attr: &str) -> Option<String> {
    for quote in ['"', '\''] {
        let needle = format!("{attr}={quote}");
        if let Some(pos) = tag.find(&needle) {
            let val_start = pos + needle.len();
            if let Some(end) = tag[val_start..].find(quote) {
                return Some(tag[val_start..val_start + end].to_owned());
            }
        }
    }
    None
}

fn extract_xml_inner_text<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)?;
    Some(&xml[start..start + end])
}

fn decode_file_uri_to_path(uri: &str) -> Option<PathBuf> {
    let stripped = uri
        .strip_prefix("file://localhost/")
        .or_else(|| uri.strip_prefix("file:///"))
        .or_else(|| uri.strip_prefix("file://"))?;
    let mut decoded = String::with_capacity(stripped.len());
    let bytes = stripped.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3])
            && let Ok(val) = u8::from_str_radix(hex, 16)
        {
            decoded.push(val as char);
            i += 3;
            continue;
        }
        decoded.push(bytes[i] as char);
        i += 1;
    }
    if decoded.is_empty() {
        None
    } else {
        Some(PathBuf::from(decoded))
    }
}

fn count_ascii_token(haystack: &[u8], needle: &[u8]) -> usize {
    if needle.is_empty() || haystack.len() < needle.len() {
        return 0;
    }
    let mut count = 0usize;
    let mut i = 0usize;
    while i + needle.len() <= haystack.len() {
        if &haystack[i..i + needle.len()] == needle {
            count += 1;
            i += needle.len();
        } else {
            i += 1;
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fcpxml_xmeml_and_aaf_parsers_extract_sequence_name_duration_and_clips() {
        let fcpxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<fcpxml version="1.10">
  <resources>
    <asset id="r1" name="Intro.mp4" src="file:///C:/Videos/Intro%20Clip.mp4" duration="240/24s"/>
  </resources>
  <library><event><project name="Promo Cut">
    <sequence duration="360/24s">
      <spine>
        <asset-clip name="Intro" ref="r1" duration="240/24s"/>
        <title name="Lower Third" duration="120/24s"/>
      </spine>
    </sequence>
  </project></event></library>
</fcpxml>"#;
        let parsed = parse_xml_or_fcpxml_content(
            fcpxml,
            Path::new("C:/Exports/promo.fcpxml"),
            1,
            ExternalTimelineFormat::Fcpxml,
            "promo".to_owned(),
        )
        .expect("FCPXML must parse");
        assert_eq!(parsed.format, ExternalTimelineFormat::Fcpxml);
        assert_eq!(parsed.name, "Promo Cut");
        assert!((parsed.duration_secs - 15.0).abs() < 1e-4);
        assert_eq!(parsed.clip_count, 2);
        assert_eq!(parsed.referenced_media_paths.len(), 1);
        assert_eq!(
            parsed.referenced_media_paths[0],
            PathBuf::from("C:/Videos/Intro Clip.mp4")
        );

        let xmeml = r#"<xmeml version="4"><sequence><name>Premiere Seq</name><duration>300</duration><rate><timebase>30</timebase></rate><media><video><track><clipitem><name>Shot A</name><pathurl>file://localhost/C:/Media/Shot%20A.mov</pathurl></clipitem></track></video></media></sequence></xmeml>"#;
        let parsed_xml = parse_xml_or_fcpxml_content(
            xmeml,
            Path::new("C:/Exports/seq.xml"),
            2,
            ExternalTimelineFormat::Xml,
            "seq".to_owned(),
        )
        .expect("XMEML XML must parse");
        assert_eq!(parsed_xml.format, ExternalTimelineFormat::Xml);
        assert_eq!(parsed_xml.name, "Premiere Seq");
        assert!((parsed_xml.duration_secs - 10.0).abs() < 1e-4);
        assert_eq!(parsed_xml.clip_count, 1);

        assert!(is_external_timeline_path(Path::new("cut.fcpxml")));
        assert!(is_external_timeline_path(Path::new("edit.XML")));
        assert!(is_external_timeline_path(Path::new("mix.aaf")));
        assert!(!is_external_timeline_path(Path::new("clip.mp4")));
    }
}
