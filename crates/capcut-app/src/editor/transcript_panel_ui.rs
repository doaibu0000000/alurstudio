//! CapCut `10.1.0.4336` 1:1 Transcript-based editing (`text_cut`) Dock Panel UI.
//!
//! Matches extracted CapCut `10.1.0.4336` `VECreator.dll` QMLs pixel-for-pixel:
//! - `TranscriptEditViewContainer.qml`: `42px` header (`"Transcript"` + `16×16` `close.svg`),
//!   `1px` splitter, `#1B1B1B` `8px`-radius body docked in Panel 1 (`functionArea`).
//! - `TranscriptEditView.qml`: all 4 exact states (`Transcribing` with rotating feature tips and
//!   3-step `Upload / Recognize / Transcribe` circular rings, `TranscriptDone`, `ReTranscript`,
//!   and `TranscriptFailed`).
//! - `TranscriptEditHeader.qml`: Search input (`<current>/<total>`, Prev, Next, Clear), `Show deleted text`
//!   (`24×24`), `Edit` (`24×24`), `"Remove filler words"` & `"Auto captions"` (`24px`, cyan update dot),
//!   expandable Filler Words card (`Hesitation`, `Repetition`, `Pause`, `Minimum pause duration`
//!   `0.1s..100.0s` spinbox, cyan `72×22` `"Remove"`), `"Your video has been updated. Re-transcribe"`
//!   banner, and `352px` `"Update captions?"` confirmation modal (`LVInfoDialog`).
//! - `TranscriptEditor.qml`: interactive wrapped word/paragraph editor synced bidirectionally with
//!   the live Timeline playhead & clips, supporting click-to-seek, drag & shift range selection,
//!   double-click inline word correction, strikethrough deleted words, filler/pause highlights,
//!   floating `"Delete"` / `"Restore"` / `"Unmark"` bubble, right-click `Copy`/`Cut`/`Paste`/`Delete`
//!   context menu, and `Delete`/`Ctrl+C`/`Ctrl+X`/`Ctrl+V`/`Enter` shortcuts.

use std::collections::HashSet;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, Sense, Stroke, StrokeKind,
    Vec2,
};
use timeline::{
    EditorWorkspaceState, TranscriptWordKind, TOAST_MIN_PAUSE_DURATION_FLOOR,
    TOAST_NO_FILLER_WORDS_IDENTIFIED,
};

use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::editor_icons::EditorIconTextures;

use super::playback::start_timeline_playback_engine;
use super::transcript_worker::{
    start_transcript_mode_for_clips, TranscriptJobStage, TranscriptViewStatus, TranscriptWorkerJob,
};
use super::EditorUiState;

const CYAN: Color32 = Color32::from_rgb(0x00, 0xC1, 0xCD);
const CYAN_HOVER: Color32 = Color32::from_rgb(0x16, 0xD2, 0xDE);
const HEADER_BG: Color32 = Color32::from_rgb(0x23, 0x23, 0x25);
const BODY_BG: Color32 = Color32::from_rgb(0x1B, 0x1B, 0x1B);
const BTN_LEVEL2_BG: Color32 = Color32::from_rgb(0x2A, 0x2A, 0x2D);
const BTN_LEVEL2_HOVER: Color32 = Color32::from_rgb(0x35, 0x35, 0x39);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF0, 0xF0, 0xF2);
const TEXT_BODY: Color32 = Color32::from_rgb(0xE2, 0xE2, 0xE6);
const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x9A, 0x9A, 0xA0);
const TEXT_DISABLED: Color32 = Color32::from_rgb(0x68, 0x68, 0x6E);
const STRIKE_COLOR: Color32 = Color32::from_rgb(0x5F, 0x5F, 0x60);
const POPUP_BG: Color32 = Color32::from_rgb(0x25, 0x25, 0x28);
const POPUP_BORDER: Color32 = Color32::from_rgb(0x44, 0x43, 0x47);
const UV_FULL: Rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

/// Ephemeral UI state for the CapCut `10.1.0.4336` Transcript dock panel.
#[derive(Default)]
pub struct TranscriptUiState {
    /// True when the `Transcript` dock panel replaces Panel 1 (`functionArea`).
    pub open: bool,
    pub(super) status: TranscriptViewStatus,
    pub(super) job: Option<TranscriptWorkerJob>,
    pub search_query: String,
    pub search_active: bool,
    pub search_matches: Vec<u64>,
    pub current_search_idx: usize,
    pub selected_word_ids: Vec<u64>,
    pub selection_anchor_word_id: Option<u64>,
    pub drag_selecting: bool,
    pub editing_word_id: Option<u64>,
    pub editing_word_text: String,
    pub editing_word_focus_req: bool,
    pub floating_bar_anchor: Option<Rect>,
    pub context_menu_pos: Option<Pos2>,
    pub update_captions_modal_open: bool,
    pub scroll_to_word_id: Option<u64>,
    pub last_playing_word_id: Option<u64>,
    pub last_target_clip_ids: Vec<u64>,
}

impl TranscriptUiState {
    /// Cancels any running transcription job and resets UI state cleanly (on project switch / close).
    pub fn cancel_and_reset(&mut self) {
        if let Some(job) = self.job.take() {
            job.cancel();
        }
        self.open = false;
        self.status = TranscriptViewStatus::Closed;
        self.search_query.clear();
        self.search_active = false;
        self.search_matches.clear();
        self.current_search_idx = 0;
        self.clear_selection_and_popups();
        self.last_target_clip_ids.clear();
    }

    pub fn clear_selection_and_popups(&mut self) {
        self.selected_word_ids.clear();
        self.selection_anchor_word_id = None;
        self.drag_selecting = false;
        self.editing_word_id = None;
        self.editing_word_text.clear();
        self.editing_word_focus_req = false;
        self.floating_bar_anchor = None;
        self.context_menu_pos = None;
        self.update_captions_modal_open = false;
        self.scroll_to_word_id = None;
        self.last_playing_word_id = None;
    }

    /// Returns `true` when the Transcript dock panel is open, ready, has selected words, and is
    /// not currently focused inside a text input (so `Delete`/`Ctrl+C`/`Ctrl+X`/`Ctrl+V` act on
    /// transcript words rather than whole timeline clips).
    #[must_use]
    pub fn wants_exclusive_word_shortcuts(&self) -> bool {
        self.open
            && self.status == TranscriptViewStatus::TranscriptDone
            && !self.selected_word_ids.is_empty()
            && self.editing_word_id.is_none()
            && !self.update_captions_modal_open
    }

    /// Returns `true` when a Transcript overlay popup or modal is currently open.
    #[must_use]
    pub fn has_modal_or_menu_open(&self) -> bool {
        self.update_captions_modal_open || self.context_menu_pos.is_some()
    }
}

/// Refreshes player cache and seamlessly restarts live playback if already playing after a
/// transcript edit mutated the underlying timeline clips.
pub(super) fn sync_player_after_transcript_edit(
    ctx: &egui::Context,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
) {
    let was_playing = state.is_playing;
    ui_state.reset_player_cache();
    if was_playing && state.has_any_timeline_content() {
        state.is_playing = true;
        start_timeline_playback_engine(state, ui_state, ctx);
    }
    ctx.request_repaint();
}

/// Renders the docked CapCut `10.1.0.4336` `TranscriptEditViewContainer` inside `rect` (Panel 1).
pub(super) fn show_transcript_dock_panel(
    ui: &mut egui::Ui,
    rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let now = ui.input(|i| i.time);
    let painter = ui.painter();

    // 1. Outer rounded panel shell (`TranscriptEditViewContainer.qml`).
    let panel_radius = CornerRadius::same(8);
    painter.rect_filled(rect, panel_radius, BODY_BG);

    // 2. Top 42px title bar (`LVColor.Fill_Background_Level4`, top-left/top-right radius 8px).
    let header_h = 42.0;
    let header_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), header_h));
    painter.rect_filled(
        header_rect,
        CornerRadius {
            nw: 8,
            ne: 8,
            sw: 0,
            se: 0,
        },
        HEADER_BG,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(header_rect.min.x + 12.0, header_rect.center().y.round()),
        "Transcript",
        12.0,
        CtWeight::SemiBold,
        TEXT_PRIMARY,
        HEADER_BG,
    );

    // Close button (`16×16` `close.svg`, `rightMargin: 12`, tooltip `"Close"`).
    let close_rect = Rect::from_center_size(
        Pos2::new(header_rect.max.x - 12.0 - 8.0, header_rect.center().y),
        Vec2::splat(16.0),
    );
    let close_hit = close_rect.expand(4.0);
    let close_resp = ui.interact(
        close_hit,
        egui::Id::NULL.with("ed_tr_panel_close"),
        Sense::click(),
    );
    if close_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        painter.rect_filled(
            close_hit,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x14),
        );
    }
    painter.image(editor_icons.tr_close.id(), close_rect, UV_FULL, Color32::WHITE);
    if close_resp.clicked() {
        if let Some(job) = ui_state.transcript_ui.job.take() {
            job.cancel();
        }
        ui_state.transcript_ui.open = false;
        ui_state.transcript_ui.clear_selection_and_popups();
        if state.transcript_doc.is_none() {
            ui_state.transcript_ui.status = TranscriptViewStatus::Closed;
        }
        return;
    }
    if close_resp.hovered() {
        paint_tooltip(ui, Pos2::new(close_rect.center().x, close_rect.max.y + 16.0), "Close", cleartype_text);
    }

    // 1px dark splitter line below header.
    let split_y = header_rect.max.y;
    painter.line_segment(
        [Pos2::new(rect.min.x, split_y), Pos2::new(rect.max.x, split_y)],
        Stroke::new(1.0, Color32::from_rgb(0x14, 0x14, 0x15)),
    );

    // 3. Body rect below splitter (`bottomMargin: 8`).
    let body_rect = Rect::from_min_max(
        Pos2::new(rect.min.x, split_y + 1.0),
        Pos2::new(rect.max.x, (rect.max.y - 4.0).max(split_y + 20.0)),
    );

    let status = ui_state.transcript_ui.status.clone();
    match status {
        TranscriptViewStatus::Closed => {}
        TranscriptViewStatus::Transcribing => {
            show_transcribing_view(ui, body_rect, ui_state, editor_icons, cleartype_text, now);
        }
        TranscriptViewStatus::TranscriptDone => {
            if state.transcript_doc.is_some() {
                show_transcript_done_view(
                    ui,
                    body_rect,
                    state,
                    ui_state,
                    editor_icons,
                    cleartype_text,
                    now,
                );
            } else {
                show_error_view(
                    ui,
                    body_rect,
                    "No transcript available.",
                    true,
                    state,
                    ui_state,
                    editor_icons,
                    cleartype_text,
                    now,
                );
            }
        }
        TranscriptViewStatus::ReTranscript(msg) => {
            show_error_view(
                ui,
                body_rect,
                &msg,
                true,
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                now,
            );
        }
        TranscriptViewStatus::TranscriptFailed(msg) => {
            show_error_view(
                ui,
                body_rect,
                &msg,
                true,
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                now,
            );
        }
    }
}

/// Renders CapCut `10.1.0.4336`'s `transcribingComponent` (`TranscriptEditView.qml:55-330`).
fn show_transcribing_view(
    ui: &mut egui::Ui,
    body_rect: Rect,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    now: f64,
) {
    let (stage, pct, raw_frac, elapsed, total_audio_secs) = if let Some(ref job) = ui_state.transcript_ui.job {
        let p = ((job.displayed_permille / 10.0).floor() as u32).min(99);
        (
            job.stage(),
            p,
            (job.displayed_permille / 1000.0).clamp(0.0, 0.99),
            (now - job.started_at).max(0.0),
            job.total_audio_secs,
        )
    } else {
        (TranscriptJobStage::Preparing, 0, 0.0, 0.0, 0.0)
    };

    let cx = body_rect.center().x;
    let cy = body_rect.center().y;
    let painter = ui.painter();

    if stage < TranscriptJobStage::Uploading {
        // Stage 1: rotating feature tips (`3.5s` each) + bold percentage title + subtext.
        let tip_idx = ((elapsed / 3.5) as usize) % 3;
        let (tip_title, tip_sub) = match tip_idx {
            0 => (
                "Remove filler words",
                "Cut out filler words from your video in one click.",
            ),
            1 => (
                "Text-based editing",
                "Edit your video by editing the transcript. Just copy, paste, or delete.",
            ),
            _ => (
                "Auto captions",
                "Automatically transcribe your video and generate captions.",
            ),
        };

        // Animated compact progress ring (`42px`) above tip text.
        let ring_center = Pos2::new(cx, cy - 58.0);
        paint_progress_ring(painter, ring_center, 18.0, 2.5, (elapsed as f32 * 0.85) % 1.0, true);

        cleartype_text.paint_center_w(
            ui,
            Pos2::new(cx, cy - 18.0),
            tip_title,
            14.0,
            CtWeight::SemiBold,
            TEXT_PRIMARY,
            BODY_BG,
        );
        paint_centered_wrapped_text(
            ui,
            Rect::from_center_size(Pos2::new(cx, cy + 8.0), Vec2::new((body_rect.width() - 48.0).max(160.0), 36.0)),
            tip_sub,
            11.5,
            TEXT_SECONDARY,
            BODY_BG,
            cleartype_text,
        );

        let main_label = match stage {
            TranscriptJobStage::Preparing => format!("Getting things ready... {pct}%"),
            TranscriptJobStage::Extracting => format!("Extracting audio... {pct}%"),
            _ => format!("Preprocessing audio... {pct}%"),
        };
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(cx, cy + 44.0),
            &main_label,
            15.0,
            CtWeight::Bold,
            TEXT_PRIMARY,
            BODY_BG,
        );
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(cx, cy + 68.0),
            "Give it a little more time, and it will save you days of work.",
            11.0,
            CtWeight::Regular,
            TEXT_SECONDARY,
            BODY_BG,
        );
    } else {
        // Stage 2: Exact CapCut 3-step horizontal progress bar (`Upload` — `Recognize` — `Transcribe`).
        let upload_done = stage > TranscriptJobStage::Uploading;
        let recognize_done = stage > TranscriptJobStage::Recognizing;
        let transcribe_done = raw_frac >= 0.99;

        let upload_p = ((raw_frac - 0.45) * 5.0).clamp(0.0, 1.0);
        let recognize_p = ((raw_frac - 0.65) * 5.0).clamp(0.0, 1.0);
        let transcribe_p = ((raw_frac - 0.80) * 5.0).clamp(0.0, 1.0);

        let line_w = ((body_rect.width() - 120.0) * 0.5).clamp(36.0, 91.0);
        let row_y = cy - 30.0;
        let x1 = cx - line_w - 14.0;
        let x2 = cx;
        let x3 = cx + line_w + 14.0;

        let conn_col = Color32::from_rgba_unmultiplied(0x9A, 0x9A, 0xA0, 0x4D);
        painter.line_segment(
            [Pos2::new(x1 + 10.0, row_y), Pos2::new(x2 - 10.0, row_y)],
            Stroke::new(1.0, if upload_done { CYAN } else { conn_col }),
        );
        painter.line_segment(
            [Pos2::new(x2 + 10.0, row_y), Pos2::new(x3 - 10.0, row_y)],
            Stroke::new(1.0, if recognize_done { CYAN } else { conn_col }),
        );

        let steps = [
            (x1, "Upload", upload_done, stage == TranscriptJobStage::Uploading, upload_p),
            (x2, "Recognize", recognize_done, stage == TranscriptJobStage::Recognizing, recognize_p),
            (x3, "Transcribe", transcribe_done, stage == TranscriptJobStage::Transcribing, transcribe_p),
        ];
        for (sx, label, done, active, step_p) in steps {
            let center = Pos2::new(sx, row_y);
            if done {
                let icon_r = Rect::from_center_size(center, Vec2::splat(14.0));
                painter.image(editor_icons.tr_loading_done.id(), icon_r, UV_FULL, Color32::WHITE);
            } else {
                paint_progress_ring(painter, center, 6.5, 1.4, if active { step_p.max(0.12) } else { 0.0 }, false);
            }
            let lbl_col = if done {
                CYAN
            } else if active {
                Color32::from_rgba_unmultiplied(0xED, 0xF0, 0xFD, 0xB8)
            } else {
                TEXT_DISABLED
            };
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(sx, row_y + 18.0),
                label,
                11.5,
                CtWeight::Regular,
                lbl_col,
                BODY_BG,
            );
        }

        let main_label = if stage == TranscriptJobStage::Uploading {
            format!("Processing... {pct}%")
        } else {
            format!("Transcribing... {pct}%")
        };
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(cx, cy + 20.0),
            &main_label,
            15.5,
            CtWeight::Bold,
            TEXT_PRIMARY,
            BODY_BG,
        );

        let eta_text = if raw_frac > 0.12 && elapsed > 0.5 {
            let est_rem = ((elapsed * (1.0 - f64::from(raw_frac)) / f64::from(raw_frac)).ceil() as u64).max(1);
            format!("Estimated time left: {est_rem}s")
        } else if total_audio_secs > 60.0 {
            "Give it a little more time, and it will save you days of work.".to_owned()
        } else {
            "Give it a little more time, and it will save you days of work.".to_owned()
        };
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(cx, cy + 44.0),
            &eta_text,
            11.0,
            CtWeight::Regular,
            TEXT_SECONDARY,
            BODY_BG,
        );
    }

    ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
}

/// Renders CapCut `10.1.0.4336`'s `reTranscriptComponent` / `transcriptFailedComponent`.
#[allow(clippy::too_many_arguments)]
fn show_error_view(
    ui: &mut egui::Ui,
    body_rect: Rect,
    message: &str,
    show_retry_btn: bool,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    now: f64,
) {
    let cx = body_rect.center().x;
    let cy = body_rect.center().y;
    let icon_rect = Rect::from_center_size(Pos2::new(cx, cy - 32.0), Vec2::splat(48.0));
    ui.painter()
        .image(editor_icons.tr_warning.id(), icon_rect, UV_FULL, Color32::WHITE);

    paint_centered_wrapped_text(
        ui,
        Rect::from_center_size(
            Pos2::new(cx, cy + 12.0),
            Vec2::new((body_rect.width() - 40.0).max(140.0), 36.0),
        ),
        message,
        12.0,
        TEXT_SECONDARY,
        BODY_BG,
        cleartype_text,
    );

    if show_retry_btn {
        let btn_rect = Rect::from_center_size(Pos2::new(cx, cy + 48.0), Vec2::new(108.0, 24.0));
        let resp = ui.interact(btn_rect, egui::Id::NULL.with("ed_tr_retry_btn"), Sense::click());
        let bg = if resp.hovered() {
            BTN_LEVEL2_HOVER
        } else {
            BTN_LEVEL2_BG
        };
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        ui.painter().rect_filled(btn_rect, CornerRadius::same(4), bg);
        cleartype_text.paint_center_w(
            ui,
            btn_rect.center(),
            "Re-transcribe",
            12.0,
            CtWeight::Regular,
            TEXT_PRIMARY,
            bg,
        );
        if resp.clicked() {
            let targets = if !ui_state.transcript_ui.last_target_clip_ids.is_empty() {
                ui_state.transcript_ui.last_target_clip_ids.clone()
            } else {
                state.selected_timeline_clip_ids_effective()
            };
            let _ = start_transcript_mode_for_clips(
                state,
                ui_state,
                &targets,
                true,
                ui.ctx().clone(),
                now,
            );
        }
    }
}

/// Renders CapCut `10.1.0.4336`'s `TranscriptEditHeader` + `TranscriptEditor` (`transcriptDoneComponent`).
#[allow(clippy::too_many_arguments)]
fn show_transcript_done_view(
    ui: &mut egui::Ui,
    body_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    now: f64,
) {
    let pad = 12.0;
    let inner_x0 = body_rect.min.x + pad;
    let inner_x1 = (body_rect.max.x - pad).max(inner_x0 + 80.0);
    let inner_w = inner_x1 - inner_x0;
    let mut y = body_rect.min.y + pad;

    // ------------------------------------------------------------------------
    // Header Row 1: Search bar + `Show deleted text` (24x24) + `Edit` (24x24)
    // ------------------------------------------------------------------------
    let row1_h = 24.0;
    let edit_btn_rect = Rect::from_min_size(Pos2::new(inner_x1 - 24.0, y), Vec2::splat(24.0));
    let show_cuts_rect = Rect::from_min_size(Pos2::new(edit_btn_rect.min.x - 8.0 - 24.0, y), Vec2::splat(24.0));
    let search_rect = Rect::from_min_max(
        Pos2::new(inner_x0, y),
        Pos2::new((show_cuts_rect.min.x - 8.0).max(inner_x0 + 60.0), y + row1_h),
    );

    render_search_bar(ui, search_rect, state, ui_state, editor_icons, cleartype_text);

    // Show deleted text toggle (`show_cuts.svg` / `show_cuts_active.svg`)
    let show_cuts = state.transcript_doc.as_ref().is_some_and(|d| d.show_cuts);
    let sc_resp = ui.interact(
        show_cuts_rect,
        egui::Id::NULL.with("ed_tr_show_cuts"),
        Sense::click(),
    );
    if sc_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let sc_tex = if show_cuts {
        &editor_icons.tr_show_cuts_active
    } else {
        &editor_icons.tr_show_cuts
    };
    ui.painter().image(sc_tex.id(), show_cuts_rect, UV_FULL, Color32::WHITE);
    if sc_resp.clicked() {
        if let Some(ref mut doc) = state.transcript_doc {
            doc.show_cuts = !doc.show_cuts;
            if !ui_state.transcript_ui.search_query.is_empty() {
                ui_state.transcript_ui.search_matches =
                    doc.search_word_ids(&ui_state.transcript_ui.search_query);
                ui_state.transcript_ui.current_search_idx = 0;
            }
        }
        ui_state.transcript_ui.floating_bar_anchor = None;
    }
    if sc_resp.hovered() {
        paint_tooltip(
            ui,
            Pos2::new(show_cuts_rect.center().x, show_cuts_rect.max.y + 16.0),
            if show_cuts { "Hide deleted text" } else { "Show deleted text" },
            cleartype_text,
        );
    }

    // Edit mode toggle (`edit.svg` / `edit_active.svg`)
    let edit_mode = state.transcript_doc.as_ref().is_some_and(|d| d.cursor_edit_mode);
    let ed_resp = ui.interact(
        edit_btn_rect,
        egui::Id::NULL.with("ed_tr_edit_mode"),
        Sense::click(),
    );
    if ed_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let ed_tex = if edit_mode {
        &editor_icons.tr_edit_active
    } else {
        &editor_icons.tr_edit
    };
    ui.painter().image(ed_tex.id(), edit_btn_rect, UV_FULL, Color32::WHITE);
    if ed_resp.clicked() {
        if let Some(ref mut doc) = state.transcript_doc {
            doc.cursor_edit_mode = !doc.cursor_edit_mode;
            if doc.cursor_edit_mode {
                doc.show_filler_words = false;
            } else {
                ui_state.transcript_ui.editing_word_id = None;
            }
        }
    }
    if ed_resp.hovered() {
        paint_tooltip(
            ui,
            Pos2::new(edit_btn_rect.center().x, edit_btn_rect.max.y + 16.0),
            if edit_mode { "Done" } else { "Edit" },
            cleartype_text,
        );
    }

    y += row1_h + 8.0;

    // ------------------------------------------------------------------------
    // Header Row 2 (`newFillerWordButtonComponent`): `Remove filler words` & `Auto captions`
    // ------------------------------------------------------------------------
    let (show_fillers, captions_need_update, has_gen_caps) = state
        .transcript_doc
        .as_ref()
        .map_or((false, false, false), |d| {
            (d.show_filler_words, d.captions_need_update, d.has_generated_captions)
        });
    let row2_h = 24.0;
    let btn_gap = 8.0;
    let filler_label = "Remove filler words";
    let cap_label = "Auto captions";
    let filler_w = (cleartype_text.measure_width(ui, filler_label, 11.5, CtWeight::Regular, TEXT_PRIMARY, BTN_LEVEL2_BG) + 34.0)
        .min((inner_w - btn_gap) * 0.56);
    let cap_w = (cleartype_text.measure_width(ui, cap_label, 11.5, CtWeight::Regular, TEXT_PRIMARY, BTN_LEVEL2_BG) + 34.0)
        .min(inner_w - filler_w - btn_gap);

    let filler_btn_rect = Rect::from_min_size(Pos2::new(inner_x0, y), Vec2::new(filler_w, row2_h));
    let filler_resp = ui.interact(
        filler_btn_rect,
        egui::Id::NULL.with("ed_tr_remove_fillers_btn"),
        Sense::click(),
    );
    let filler_bg = if filler_resp.hovered() {
        BTN_LEVEL2_HOVER
    } else {
        BTN_LEVEL2_BG
    };
    if filler_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    ui.painter()
        .rect_filled(filler_btn_rect, CornerRadius::same(4), filler_bg);
    let f_icon = if show_fillers {
        &editor_icons.tr_remove_fillers_active
    } else {
        &editor_icons.tr_remove_fillers
    };
    ui.painter().image(
        f_icon.id(),
        Rect::from_min_size(Pos2::new(filler_btn_rect.min.x + 7.0, filler_btn_rect.center().y - 8.0), Vec2::splat(16.0)),
        UV_FULL,
        Color32::WHITE,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(filler_btn_rect.min.x + 26.0, filler_btn_rect.center().y.round()),
        filler_label,
        11.5,
        CtWeight::Regular,
        if show_fillers { CYAN } else { TEXT_PRIMARY },
        filler_bg,
    );
    if filler_resp.clicked() {
        let toast_opt = if let Some(ref mut doc) = state.transcript_doc {
            doc.show_filler_words = !doc.show_filler_words;
            if doc.show_filler_words {
                doc.cursor_edit_mode = false;
                ui_state.transcript_ui.editing_word_id = None;
                let cnt = doc.will_deleted_count();
                if cnt > 0 {
                    Some(format!("{cnt} filler words identified"))
                } else {
                    Some(TOAST_NO_FILLER_WORDS_IDENTIFIED.to_owned())
                }
            } else {
                None
            }
        } else {
            None
        };
        if let Some(msg) = toast_opt {
            ui_state.show_timeline_toast(msg, now);
        }
    }

    // `Auto captions` button (`caption_template_cc.svg` + optional `6px` cyan dot when captions outdated)
    let cap_btn_rect = Rect::from_min_size(
        Pos2::new(filler_btn_rect.max.x + btn_gap, y),
        Vec2::new(cap_w.max(96.0), row2_h),
    );
    let cap_resp = ui.interact(
        cap_btn_rect,
        egui::Id::NULL.with("ed_tr_auto_captions_btn"),
        Sense::click(),
    );
    let cap_bg = if cap_resp.hovered() {
        BTN_LEVEL2_HOVER
    } else {
        BTN_LEVEL2_BG
    };
    if cap_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    ui.painter()
        .rect_filled(cap_btn_rect, CornerRadius::same(4), cap_bg);
    ui.painter().image(
        editor_icons.tr_auto_captions.id(),
        Rect::from_min_size(Pos2::new(cap_btn_rect.min.x + 7.0, cap_btn_rect.center().y - 8.0), Vec2::splat(16.0)),
        UV_FULL,
        Color32::WHITE,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(cap_btn_rect.min.x + 26.0, cap_btn_rect.center().y.round()),
        cap_label,
        11.5,
        CtWeight::Regular,
        TEXT_PRIMARY,
        cap_bg,
    );
    if captions_need_update {
        ui.painter().circle_filled(
            Pos2::new(cap_btn_rect.max.x - 1.0, cap_btn_rect.min.y + 1.0),
            3.0,
            CYAN,
        );
    }
    if cap_resp.clicked() {
        if captions_need_update || has_gen_caps || !state.caption_clips.is_empty() {
            ui_state.transcript_ui.update_captions_modal_open = true;
        } else {
            let added = state.transcript_sync_captions(true);
            if added > 0 {
                state.auto_saved_time = Some(crate::media_import::local_time_hms());
                ui_state.show_timeline_toast(format!("Generated {added} captions"), now);
            }
        }
    }

    y += row2_h + 10.0;

    // ------------------------------------------------------------------------
    // Optional Expandable Filler Words Card (`filterWordsComponent`)
    // ------------------------------------------------------------------------
    if show_fillers {
        y = render_filler_words_card(
            ui,
            inner_x0,
            inner_w,
            y,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            now,
        ) + 10.0;
    }

    // ------------------------------------------------------------------------
    // Optional Video Updated Banner (`reTranscriptComponent`, height: 38)
    // ------------------------------------------------------------------------
    if state.transcript_doc.as_ref().is_some_and(|d| d.draft_changed_banner) {
        let banner_rect = Rect::from_min_size(Pos2::new(inner_x0, y), Vec2::new(inner_w, 38.0));
        let banner_bg = Color32::from_rgb(0x29, 0x29, 0x2C);
        ui.painter()
            .rect_filled(banner_rect, CornerRadius::same(4), banner_bg);
        ui.painter().image(
            editor_icons.tr_warning_yellow.id(),
            Rect::from_center_size(Pos2::new(banner_rect.min.x + 16.0, banner_rect.center().y), Vec2::splat(12.0)),
            UV_FULL,
            Color32::WHITE,
        );
        let msg = "Your video has been updated.";
        let msg_x = banner_rect.min.x + 28.0;
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(msg_x, banner_rect.center().y.round()),
            msg,
            11.5,
            CtWeight::Regular,
            TEXT_PRIMARY,
            banner_bg,
        );
        let msg_w = cleartype_text.measure_width(ui, msg, 11.5, CtWeight::Regular, TEXT_PRIMARY, banner_bg);
        let link_text = "Re-transcribe";
        let link_w = cleartype_text.measure_width(ui, link_text, 11.5, CtWeight::Regular, CYAN, banner_bg);
        let link_x = msg_x + msg_w + 6.0;
        let link_rect = Rect::from_min_size(
            Pos2::new(link_x, banner_rect.min.y + 8.0),
            Vec2::new(link_w.min((banner_rect.max.x - 28.0 - link_x).max(40.0)), 22.0),
        );
        let link_resp = ui.interact(
            link_rect,
            egui::Id::NULL.with("ed_tr_banner_retranscribe"),
            Sense::click(),
        );
        if link_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(link_x, banner_rect.center().y.round()),
            link_text,
            11.5,
            CtWeight::Regular,
            if link_resp.hovered() { CYAN_HOVER } else { CYAN },
            banner_bg,
        );
        if link_resp.clicked() {
            let targets = state
                .transcript_doc
                .as_ref()
                .map(|d| d.managed_clip_ids.clone())
                .unwrap_or_default();
            let _ = start_transcript_mode_for_clips(
                state,
                ui_state,
                &targets,
                true,
                ui.ctx().clone(),
                now,
            );
            return;
        }

        let dismiss_rect = Rect::from_center_size(
            Pos2::new(banner_rect.max.x - 15.0, banner_rect.center().y),
            Vec2::splat(14.0),
        );
        let dismiss_resp = ui.interact(
            dismiss_rect.expand(4.0),
            egui::Id::NULL.with("ed_tr_banner_dismiss"),
            Sense::click(),
        );
        if dismiss_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        ui.painter()
            .image(editor_icons.tr_cancel_banner.id(), dismiss_rect, UV_FULL, Color32::WHITE);
        if dismiss_resp.clicked()
            && let Some(ref mut doc) = state.transcript_doc
        {
            doc.draft_changed_banner = false;
        }
        y += 38.0 + 10.0;
    }

    // ------------------------------------------------------------------------
    // Interactive Scrollable Transcript Editor (`TranscriptEditor.qml`)
    // ------------------------------------------------------------------------
    let editor_rect = Rect::from_min_max(
        Pos2::new(inner_x0, y),
        Pos2::new(inner_x1, (body_rect.max.y - 6.0).max(y + 40.0)),
    );
    render_transcript_word_editor(
        ui,
        editor_rect,
        state,
        ui_state,
        cleartype_text,
        now,
    );
}

fn render_search_bar(
    ui: &mut egui::Ui,
    search_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let is_searching = ui_state.transcript_ui.search_active || !ui_state.transcript_ui.search_query.is_empty();
    let bg = if is_searching {
        Color32::from_rgb(0x14, 0x14, 0x16)
    } else {
        BTN_LEVEL2_BG
    };
    ui.painter()
        .rect_filled(search_rect, CornerRadius::same(4), bg);
    if is_searching {
        ui.painter().rect_stroke(
            search_rect,
            CornerRadius::same(4),
            Stroke::new(1.0, Color32::from_rgb(0x3D, 0x3D, 0x42)),
            StrokeKind::Inside,
        );
    }

    // Search icon on left (`16×16`)
    let icon_rect = Rect::from_center_size(
        Pos2::new(search_rect.min.x + 12.0, search_rect.center().y),
        Vec2::splat(14.0),
    );
    ui.painter()
        .image(editor_icons.tr_search.id(), icon_rect, UV_FULL, Color32::WHITE);

    // Right-side search controls when active (`<cur>/<total>`, Prev, Next, Close)
    let right_controls_w = if is_searching { 92.0 } else { 4.0 };
    let text_rect = Rect::from_min_max(
        Pos2::new(search_rect.min.x + 22.0, search_rect.min.y + 2.0),
        Pos2::new((search_rect.max.x - right_controls_w).max(search_rect.min.x + 40.0), search_rect.max.y - 2.0),
    );

    let prev_query = ui_state.transcript_ui.search_query.clone();
    let mut child_ui = ui.new_child(egui::UiBuilder::new().max_rect(text_rect));
    let te_resp = child_ui.add(
        egui::TextEdit::singleline(&mut ui_state.transcript_ui.search_query)
            .id_salt("ed_tr_search_input")
            .frame(egui::Frame::NONE)
            .font(FontId::proportional(11.5))
            .text_color(TEXT_PRIMARY)
            .hint_text(egui::RichText::new("Search").color(TEXT_SECONDARY).size(11.5))
            .desired_width(text_rect.width()),
    );
    if te_resp.gained_focus() {
        ui_state.transcript_ui.search_active = true;
    }
    if ui_state.transcript_ui.search_query != prev_query {
        if let Some(ref doc) = state.transcript_doc {
            ui_state.transcript_ui.search_matches =
                doc.search_word_ids(&ui_state.transcript_ui.search_query);
            ui_state.transcript_ui.current_search_idx = 0;
            if let Some(&first_id) = ui_state.transcript_ui.search_matches.first()
                && let Some(w) = doc.word_by_id(first_id)
            {
                state.timeline_playhead_secs = w.timeline_start_secs;
                ui_state.transcript_ui.scroll_to_word_id = Some(first_id);
            }
        }
    }

    if is_searching {
        let total = ui_state.transcript_ui.search_matches.len();
        let cur = if total > 0 {
            (ui_state.transcript_ui.current_search_idx % total) + 1
        } else {
            0
        };
        let close_r = Rect::from_center_size(
            Pos2::new(search_rect.max.x - 11.0, search_rect.center().y),
            Vec2::splat(16.0),
        );
        let next_r = Rect::from_center_size(
            Pos2::new(close_r.min.x - 11.0, search_rect.center().y),
            Vec2::splat(16.0),
        );
        let prev_r = Rect::from_center_size(
            Pos2::new(next_r.min.x - 11.0, search_rect.center().y),
            Vec2::splat(16.0),
        );
        let count_str = format!("{cur}/{total}");
        let count_w = cleartype_text.measure_width(ui, &count_str, 10.5, CtWeight::Regular, TEXT_SECONDARY, bg);
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new((prev_r.min.x - 4.0 - count_w).round(), search_rect.center().y.round()),
            &count_str,
            10.5,
            CtWeight::Regular,
            TEXT_SECONDARY,
            bg,
        );

        let nav_enabled = total > 1;
        let nav_tint = if nav_enabled {
            Color32::WHITE
        } else {
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x55)
        };
        let prev_resp = ui.interact(prev_r, egui::Id::NULL.with("ed_tr_search_prev"), Sense::click());
        if prev_resp.hovered() && nav_enabled {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            ui.painter().rect_filled(prev_r, CornerRadius::same(3), Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x16));
        }
        ui.painter().image(editor_icons.tr_prev.id(), prev_r, UV_FULL, nav_tint);
        if prev_resp.clicked() && nav_enabled {
            ui_state.transcript_ui.current_search_idx =
                (ui_state.transcript_ui.current_search_idx + total - 1) % total;
            if let Some(&wid) = ui_state
                .transcript_ui
                .search_matches
                .get(ui_state.transcript_ui.current_search_idx)
                && let Some(w) = state.transcript_doc.as_ref().and_then(|d| d.word_by_id(wid))
            {
                state.timeline_playhead_secs = w.timeline_start_secs;
                ui_state.transcript_ui.scroll_to_word_id = Some(wid);
            }
        }

        let next_resp = ui.interact(next_r, egui::Id::NULL.with("ed_tr_search_next"), Sense::click());
        if next_resp.hovered() && nav_enabled {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            ui.painter().rect_filled(next_r, CornerRadius::same(3), Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x16));
        }
        ui.painter().image(editor_icons.tr_next.id(), next_r, UV_FULL, nav_tint);
        if next_resp.clicked() && nav_enabled {
            ui_state.transcript_ui.current_search_idx =
                (ui_state.transcript_ui.current_search_idx + 1) % total;
            if let Some(&wid) = ui_state
                .transcript_ui
                .search_matches
                .get(ui_state.transcript_ui.current_search_idx)
                && let Some(w) = state.transcript_doc.as_ref().and_then(|d| d.word_by_id(wid))
            {
                state.timeline_playhead_secs = w.timeline_start_secs;
                ui_state.transcript_ui.scroll_to_word_id = Some(wid);
            }
        }

        let cls_resp = ui.interact(close_r, egui::Id::NULL.with("ed_tr_search_clear"), Sense::click());
        if cls_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        ui.painter().image(editor_icons.tr_search_close.id(), close_r, UV_FULL, Color32::WHITE);
        if cls_resp.clicked() {
            ui_state.transcript_ui.search_query.clear();
            ui_state.transcript_ui.search_active = false;
            ui_state.transcript_ui.search_matches.clear();
            ui_state.transcript_ui.current_search_idx = 0;
        }
    }
}

/// Renders CapCut `10.1.0.4336`'s expandable `filterWordsComponent` card (`height: 46` or `180`).
#[allow(clippy::too_many_arguments)]
fn render_filler_words_card(
    ui: &mut egui::Ui,
    x0: f32,
    width: f32,
    y0: f32,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    now: f64,
) -> f32 {
    let (expanded, will_del, hes_cnt, rep_cnt, pause_cnt, m_chk, r_chk, p_chk, min_pause) = state
        .transcript_doc
        .as_ref()
        .map_or((false, 0, 0, 0, 0, true, true, true, 0.5_f32), |d| {
            (
                d.filler_panel_expanded,
                d.will_deleted_count(),
                d.hesitation_count(),
                d.repetition_count(),
                d.longer_pause_count(),
                d.modal_checked,
                d.repeat_checked,
                d.pause_checked,
                d.min_pause_secs,
            )
        });

    let card_h = if expanded { 174.0 } else { 46.0 };
    let card_rect = Rect::from_min_size(Pos2::new(x0, y0), Vec2::new(width, card_h));
    let card_bg = Color32::from_rgb(0x27, 0x27, 0x2A);
    ui.painter()
        .rect_filled(card_rect, CornerRadius::same(4), card_bg);

    // Top row (`height: 22`, padding `12`)
    let top_y = card_rect.min.y + 12.0;
    let top_cy = top_y + 11.0;
    let count_str = will_del.to_string();
    let count_x = card_rect.min.x + 12.0;
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(count_x, top_cy.round()),
        &count_str,
        12.0,
        CtWeight::SemiBold,
        CYAN,
        card_bg,
    );
    let count_w = cleartype_text.measure_width(ui, &count_str, 12.0, CtWeight::SemiBold, CYAN, card_bg);
    let suffix = " filler words identified";
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(count_x + count_w, top_cy.round()),
        suffix,
        12.0,
        CtWeight::SemiBold,
        TEXT_PRIMARY,
        card_bg,
    );
    let suffix_w = cleartype_text.measure_width(ui, suffix, 12.0, CtWeight::SemiBold, TEXT_PRIMARY, card_bg);

    // Chevron toggle (`fold.svg` / `expand.svg`, `16×16`)
    let chev_rect = Rect::from_center_size(
        Pos2::new(count_x + count_w + suffix_w + 12.0, top_cy),
        Vec2::splat(16.0),
    );
    let chev_resp = ui.interact(
        Rect::from_min_max(
            Pos2::new(count_x, top_y),
            Pos2::new((chev_rect.max.x + 4.0).min(card_rect.max.x - 90.0), top_y + 22.0),
        ),
        egui::Id::NULL.with("ed_tr_filler_expand"),
        Sense::click(),
    );
    if chev_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let chev_tex = if expanded {
        &editor_icons.tr_fold
    } else {
        &editor_icons.tr_expand
    };
    ui.painter().image(chev_tex.id(), chev_rect, UV_FULL, Color32::WHITE);
    if chev_resp.clicked()
        && let Some(ref mut doc) = state.transcript_doc
    {
        doc.filler_panel_expanded = !doc.filler_panel_expanded;
    }

    // Right-aligned `72×22` cyan `Remove` button (`LVColor.Brand_Primary_Default`)
    let rm_rect = Rect::from_min_size(Pos2::new(card_rect.max.x - 12.0 - 72.0, top_y), Vec2::new(72.0, 22.0));
    let rm_enabled = will_del > 0;
    let rm_resp = ui.interact(rm_rect, egui::Id::NULL.with("ed_tr_filler_remove_btn"), Sense::click());
    let rm_bg = if !rm_enabled {
        Color32::from_rgb(0x32, 0x32, 0x36)
    } else if rm_resp.hovered() {
        CYAN_HOVER
    } else {
        CYAN
    };
    if rm_resp.hovered() && rm_enabled {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    ui.painter().rect_filled(rm_rect, CornerRadius::same(4), rm_bg);
    cleartype_text.paint_center_w(
        ui,
        rm_rect.center(),
        "Remove",
        11.5,
        CtWeight::SemiBold,
        if rm_enabled {
            Color32::from_rgb(0x0E, 0x13, 0x14)
        } else {
            TEXT_DISABLED
        },
        rm_bg,
    );
    if rm_resp.clicked() && rm_enabled {
        let removed = state.transcript_remove_checked_fillers();
        if removed > 0 {
            ui_state.transcript_ui.selected_word_ids.clear();
            ui_state.transcript_ui.floating_bar_anchor = None;
            state.auto_saved_time = Some(crate::media_import::local_time_hms());
            sync_player_after_transcript_edit(ui.ctx(), state, ui_state);
            ui_state.show_timeline_toast(
                if removed == 1 {
                    "1 filler word deleted".to_owned()
                } else {
                    format!("{removed} filler words deleted")
                },
                now,
            );
        }
    }

    // Expanded body: 3 checkboxes (`Hesitation`, `Repetition`, `Pause`) + `Minimum pause duration` spinbox.
    if expanded {
        let rows = [
            (0usize, hes_cnt, "Hesitation", m_chk),
            (1usize, rep_cnt, "Repetition", r_chk),
            (2usize, pause_cnt, "Pause", p_chk),
        ];
        let mut ry = top_y + 22.0 + 14.0;
        for (idx, num, label, checked) in rows {
            let row_rect = Rect::from_min_size(Pos2::new(card_rect.min.x + 12.0, ry), Vec2::new(width - 24.0, 20.0));
            let resp = ui.interact(
                row_rect,
                egui::Id::NULL.with(("ed_tr_filler_chk", idx)),
                Sense::click(),
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let box_rect = Rect::from_min_size(Pos2::new(row_rect.min.x, row_rect.center().y - 7.0), Vec2::splat(14.0));
            if checked {
                ui.painter().rect_filled(box_rect, CornerRadius::same(3), CYAN);
                // Crisp dark checkmark inside cyan checkbox
                let p1 = Pos2::new(box_rect.min.x + 3.2, box_rect.center().y + 0.2);
                let p2 = Pos2::new(box_rect.center().x - 0.8, box_rect.max.y - 3.6);
                let p3 = Pos2::new(box_rect.max.x - 3.0, box_rect.min.y + 3.8);
                let st = Stroke::new(1.6, Color32::from_rgb(0x10, 0x15, 0x16));
                ui.painter().line_segment([p1, p2], st);
                ui.painter().line_segment([p2, p3], st);
            } else {
                ui.painter().rect_filled(box_rect, CornerRadius::same(3), Color32::from_rgb(0x3B, 0x3B, 0x40));
                ui.painter().rect_stroke(
                    box_rect,
                    CornerRadius::same(3),
                    Stroke::new(1.0, Color32::from_rgb(0x5A, 0x5A, 0x60)),
                    StrokeKind::Inside,
                );
            }
            let nx = box_rect.max.x + 8.0;
            let nstr = num.to_string();
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(nx, row_rect.center().y.round()),
                &nstr,
                11.5,
                CtWeight::SemiBold,
                CYAN,
                card_bg,
            );
            let nw = cleartype_text.measure_width(ui, &nstr, 11.5, CtWeight::SemiBold, CYAN, card_bg);
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(nx + nw + 4.0, row_rect.center().y.round()),
                label,
                11.5,
                CtWeight::Regular,
                TEXT_PRIMARY,
                card_bg,
            );
            if resp.clicked()
                && let Some(ref mut doc) = state.transcript_doc
            {
                match idx {
                    0 => doc.modal_checked = !doc.modal_checked,
                    1 => doc.repeat_checked = !doc.repeat_checked,
                    _ => doc.pause_checked = !doc.pause_checked,
                }
            }
            ry += 26.0;
        }

        // `Minimum pause duration` + `88×22` spinbox (`0.1s..=100.0s`, step `0.1s`)
        let spin_row_y = ry + 6.0;
        let lbl = "Minimum pause duration";
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(card_rect.min.x + 12.0, (spin_row_y + 11.0).round()),
            lbl,
            11.0,
            CtWeight::Regular,
            TEXT_PRIMARY,
            card_bg,
        );
        let lbl_w = cleartype_text.measure_width(ui, lbl, 11.0, CtWeight::Regular, TEXT_PRIMARY, card_bg);
        let spin_x = (card_rect.min.x + 12.0 + lbl_w + 10.0).min(card_rect.max.x - 12.0 - 88.0);
        let spin_rect = Rect::from_min_size(Pos2::new(spin_x, spin_row_y), Vec2::new(88.0, 22.0));
        let spin_bg = Color32::from_rgb(0x16, 0x16, 0x18);
        ui.painter()
            .rect_filled(spin_rect, CornerRadius::same(4), spin_bg);

        let val_str = format!("{min_pause:.1}s");
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(spin_rect.min.x + 10.0, spin_rect.center().y.round()),
            &val_str,
            11.5,
            CtWeight::Regular,
            TEXT_PRIMARY,
            spin_bg,
        );

        let up_rect = Rect::from_min_size(Pos2::new(spin_rect.max.x - 20.0, spin_rect.min.y), Vec2::new(20.0, 11.0));
        let dn_rect = Rect::from_min_size(Pos2::new(spin_rect.max.x - 20.0, spin_rect.min.y + 11.0), Vec2::new(20.0, 11.0));
        let up_resp = ui.interact(up_rect, egui::Id::NULL.with("ed_tr_pause_up"), Sense::click());
        let dn_resp = ui.interact(dn_rect, egui::Id::NULL.with("ed_tr_pause_dn"), Sense::click());
        let arrow_bg = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x14);
        ui.painter().rect_filled(
            up_rect,
            CornerRadius { nw: 0, ne: 4, sw: 0, se: 0 },
            if up_resp.hovered() { BTN_LEVEL2_HOVER } else { arrow_bg },
        );
        ui.painter().rect_filled(
            dn_rect,
            CornerRadius { nw: 0, ne: 0, sw: 0, se: 4 },
            if dn_resp.hovered() { BTN_LEVEL2_HOVER } else { arrow_bg },
        );
        if up_resp.hovered() || dn_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        // Up triangle & down triangle
        let uc = up_rect.center();
        ui.painter().add(egui::Shape::convex_polygon(
            vec![Pos2::new(uc.x, uc.y - 2.2), Pos2::new(uc.x + 3.0, uc.y + 1.8), Pos2::new(uc.x - 3.0, uc.y + 1.8)],
            TEXT_PRIMARY,
            Stroke::NONE,
        ));
        let dc = dn_rect.center();
        ui.painter().add(egui::Shape::convex_polygon(
            vec![Pos2::new(dc.x - 3.0, dc.y - 1.8), Pos2::new(dc.x + 3.0, dc.y - 1.8), Pos2::new(dc.x, dc.y + 2.2)],
            TEXT_PRIMARY,
            Stroke::NONE,
        ));

        if up_resp.clicked()
            && let Some(ref mut doc) = state.transcript_doc
        {
            let _ = doc.set_min_pause_secs(doc.min_pause_secs + 0.1);
        }
        if dn_resp.clicked() {
            let hit_floor = state
                .transcript_doc
                .as_mut()
                .is_some_and(|doc| doc.set_min_pause_secs(doc.min_pause_secs - 0.1));
            if hit_floor {
                ui_state.show_timeline_toast(TOAST_MIN_PAUSE_DURATION_FLOOR, now);
            }
        }
    }

    card_rect.max.y
}

/// Renders the interactive wrapped word/paragraph editor (`TranscriptEditor.qml`).
fn render_transcript_word_editor(
    ui: &mut egui::Ui,
    editor_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
    now: f64,
) {
    let (edit_mode, show_cuts, show_fillers, min_pause) = state
        .transcript_doc
        .as_ref()
        .map_or((false, false, false, 0.5_f32), |d| {
            (d.cursor_edit_mode, d.show_cuts, d.show_filler_words, d.min_pause_secs)
        });

    if edit_mode {
        ui.painter().rect_stroke(
            editor_rect.expand(2.0),
            CornerRadius::same(4),
            Stroke::new(1.0, CYAN),
            StrokeKind::Inside,
        );
    }

    let active_word_id = state
        .transcript_doc
        .as_ref()
        .and_then(|d| d.active_word_id_at_time(state.timeline_playhead_secs));
    if state.is_playing && active_word_id != ui_state.transcript_ui.last_playing_word_id {
        ui_state.transcript_ui.last_playing_word_id = active_word_id;
        if active_word_id.is_some() {
            ui_state.transcript_ui.scroll_to_word_id = active_word_id;
        }
    }
    let selected_set: HashSet<u64> = ui_state.transcript_ui.selected_word_ids.iter().copied().collect();
    let search_set: HashSet<u64> = ui_state.transcript_ui.search_matches.iter().copied().collect();
    let current_search_word = ui_state
        .transcript_ui
        .search_matches
        .get(ui_state.transcript_ui.current_search_idx)
        .copied();

    // Snapshot visible paragraphs & words so UI interactions can mutate `state` cleanly afterward.
    #[derive(Clone)]
    struct RenderWord {
        id: u64,
        text: String,
        kind: TranscriptWordKind,
        deleted: bool,
        checked_filler: bool,
        identifiable_filler: bool,
        timeline_start_secs: f64,
        para_idx: usize,
        word_in_para_idx: usize,
    }

    let paragraphs_snapshot: Vec<Vec<RenderWord>> = state
        .transcript_doc
        .as_ref()
        .map(|doc| {
            doc.paragraphs
                .iter()
                .enumerate()
                .map(|(pi, p)| {
                    p.words
                        .iter()
                        .enumerate()
                        .filter_map(|(wi, w)| {
                            let spd = doc.speed_rate_for(w.template_idx);
                            if !w.is_visible_in_editor(show_cuts, show_fillers, min_pause, spd) {
                                return None;
                            }
                            Some(RenderWord {
                                id: w.id,
                                text: w.text.clone(),
                                kind: w.kind,
                                deleted: w.deleted,
                                checked_filler: doc.is_word_checked_filler(w),
                                identifiable_filler: doc.is_word_any_identifiable_filler(w),
                                timeline_start_secs: w.timeline_start_secs,
                                para_idx: pi,
                                word_in_para_idx: wi,
                            })
                        })
                        .collect()
                })
                .filter(|v: &Vec<RenderWord>| !v.is_empty())
                .collect()
        })
        .unwrap_or_default();

    let mut clicked_word: Option<(u64, f64, bool)> = None;
    let mut double_clicked_word: Option<(u64, String)> = None;
    let mut hovered_drag_word: Option<u64> = None;
    let mut right_clicked_word: Option<(u64, Pos2)> = None;
    let mut commit_inline_edit: Option<(u64, String)> = None;
    let mut cancel_inline_edit = false;
    let mut selected_bounds: Option<Rect> = None;

    let mut child_ui = ui.new_child(egui::UiBuilder::new().max_rect(editor_rect));
    egui::ScrollArea::vertical()
        .id_salt("ed_tr_editor_scroll")
        .auto_shrink([false, false])
        .show(&mut child_ui, |ui| {
            let avail_w = (ui.available_width() - 8.0).max(80.0);
            let font_size = 13.0;
            let line_h = 24.0;
            let word_gap = 4.0;
            let para_gap = 12.0;

            let mut total_h = 4.0_f32;
            let mut laid_out: Vec<(RenderWord, Pos2, Vec2)> = Vec::new();

            for (p_pos, words) in paragraphs_snapshot.iter().enumerate() {
                if p_pos > 0 {
                    total_h += para_gap;
                }
                let mut cur_x = 4.0_f32;
                let mut cur_y = total_h;
                for rw in words {
                    let is_editing_this = ui_state.transcript_ui.editing_word_id == Some(rw.id);
                    let w_px = if is_editing_this {
                        (cleartype_text.measure_width(
                            ui,
                            &ui_state.transcript_ui.editing_word_text,
                            font_size,
                            CtWeight::Regular,
                            TEXT_PRIMARY,
                            BODY_BG,
                        ) + 22.0)
                            .clamp(56.0, avail_w - 8.0)
                    } else if rw.kind == TranscriptWordKind::Pause {
                        24.0
                    } else {
                        cleartype_text.measure_width(
                            ui,
                            &rw.text,
                            font_size,
                            CtWeight::Regular,
                            TEXT_BODY,
                            BODY_BG,
                        ) + 4.0
                    };
                    if cur_x > 4.0 && cur_x + w_px > avail_w {
                        cur_x = 4.0;
                        cur_y += line_h;
                    }
                    laid_out.push((rw.clone(), Pos2::new(cur_x, cur_y), Vec2::new(w_px, 20.0)));
                    cur_x += w_px + word_gap;
                }
                total_h = cur_y + line_h;
            }
            total_h = (total_h + 24.0).max(editor_rect.height());

            let (canvas_rect, canvas_resp) =
                ui.allocate_exact_size(Vec2::new(avail_w, total_h), Sense::click());
            if canvas_resp.clicked() {
                // Clicking empty space clears selection & closes menus.
                ui_state.transcript_ui.selected_word_ids.clear();
                ui_state.transcript_ui.selection_anchor_word_id = None;
                ui_state.transcript_ui.floating_bar_anchor = None;
                ui_state.transcript_ui.context_menu_pos = None;
            }

            let origin = canvas_rect.min;
            let shift_held = ui.input(|i| i.modifiers.shift);
            let primary_down = ui.input(|i| i.pointer.primary_down());
            let pointer_pos = ui.input(|i| i.pointer.latest_pos());

            for (rw, rel_pos, size) in laid_out {
                let wrect = Rect::from_min_size(origin + rel_pos.to_vec2(), size);
                if ui_state.transcript_ui.scroll_to_word_id == Some(rw.id) {
                    ui.scroll_to_rect(wrect, Some(egui::Align::Center));
                    ui_state.transcript_ui.scroll_to_word_id = None;
                }
                // Virtualize off-screen rows cleanly for 10,000+ word transcripts.
                if wrect.max.y < editor_rect.min.y - 30.0 || wrect.min.y > editor_rect.max.y + 30.0 {
                    continue;
                }

                let is_selected = selected_set.contains(&rw.id);
                if is_selected {
                    selected_bounds = Some(match selected_bounds {
                        Some(prev) => prev.union(wrect),
                        None => wrect,
                    });
                }

                // Inline word correction input (`Edit` mode / double-click)
                if ui_state.transcript_ui.editing_word_id == Some(rw.id) {
                    let box_bg = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x24);
                    ui.painter().rect_filled(wrect, CornerRadius::same(3), box_bg);
                    ui.painter().rect_stroke(
                        wrect,
                        CornerRadius::same(3),
                        Stroke::new(1.0, CYAN),
                        StrokeKind::Inside,
                    );
                    let mut edit_ui = ui.new_child(egui::UiBuilder::new().max_rect(wrect.shrink2(Vec2::new(3.0, 1.0))));
                    let resp = edit_ui.add(
                        egui::TextEdit::singleline(&mut ui_state.transcript_ui.editing_word_text)
                            .id_salt(("ed_tr_inline_edit", rw.id))
                            .frame(egui::Frame::NONE)
                            .font(FontId::proportional(font_size))
                            .text_color(TEXT_PRIMARY)
                            .desired_width(wrect.width() - 6.0),
                    );
                    if ui_state.transcript_ui.editing_word_focus_req {
                        resp.request_focus();
                        ui_state.transcript_ui.editing_word_focus_req = false;
                    }
                    if ui.input(|i| i.key_pressed(egui::Key::Enter)) || resp.lost_focus() {
                        commit_inline_edit = Some((rw.id, ui_state.transcript_ui.editing_word_text.clone()));
                    } else if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        cancel_inline_edit = true;
                    }
                    continue;
                }

                let resp = ui.interact(
                    wrect,
                    egui::Id::NULL.with(("ed_tr_word", rw.id)),
                    Sense::click_and_drag(),
                );
                let hovered = resp.hovered();
                if hovered {
                    ui.ctx().set_cursor_icon(if edit_mode {
                        CursorIcon::Text
                    } else {
                        CursorIcon::PointingHand
                    });
                }

                // Background highlight priority matching `TranscriptEditor.qml`:
                // 1. Selected (`rgba(0, 193, 205, 0.40)`)
                // 2. Active search hit (`rgba(255, 198, 46, 0.60)`) / Other search hit (`rgba(255, 152, 0, 0.35)`)
                // 3. Current playback word (`Alpha30W_White_03`)
                // 4. Hovered (`Alpha10W_White_01`)
                // 5. Pause chip (`rgba(255, 255, 255, 0.08)`)
                let word_bg = if is_selected {
                    Color32::from_rgba_unmultiplied(0x00, 0xC1, 0xCD, 0x66)
                } else if current_search_word == Some(rw.id) {
                    Color32::from_rgba_unmultiplied(0xFF, 0xC6, 0x2E, 0x99)
                } else if search_set.contains(&rw.id) {
                    Color32::from_rgba_unmultiplied(0xFF, 0x98, 0x00, 0x59)
                } else if active_word_id == Some(rw.id) {
                    Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x4D)
                } else if hovered {
                    Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x1A)
                } else if rw.kind == TranscriptWordKind::Pause {
                    Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x14)
                } else {
                    Color32::TRANSPARENT
                };

                if word_bg != Color32::TRANSPARENT {
                    ui.painter().rect_filled(wrect, CornerRadius::same(2), word_bg);
                }

                let fg = if rw.deleted {
                    TEXT_DISABLED
                } else if rw.kind == TranscriptWordKind::Pause {
                    if show_fillers && rw.checked_filler {
                        CYAN
                    } else {
                        TEXT_SECONDARY
                    }
                } else if show_fillers && rw.checked_filler {
                    Color32::from_rgb(0x9E, 0xF1, 0xF6)
                } else {
                    TEXT_BODY
                };
                let effective_bg = if word_bg == Color32::TRANSPARENT {
                    BODY_BG
                } else {
                    Color32::from_rgb(0x28, 0x2C, 0x2E)
                };

                if rw.kind == TranscriptWordKind::Pause {
                    cleartype_text.paint_center_w(
                        ui,
                        wrect.center(),
                        "...",
                        12.0,
                        CtWeight::SemiBold,
                        fg,
                        effective_bg,
                    );
                } else {
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(wrect.min.x + 2.0, wrect.center().y.round()),
                        &rw.text,
                        font_size,
                        CtWeight::Regular,
                        fg,
                        effective_bg,
                    );
                }

                // Underline detected filler words (`Hesitation`, `Repetition`, `Pause`) when `Remove filler words` is active.
                if show_fillers && !rw.deleted && rw.identifiable_filler {
                    let ul_col = if rw.checked_filler {
                        CYAN
                    } else {
                        Color32::from_rgba_unmultiplied(0x9A, 0x9A, 0xA0, 0x66)
                    };
                    let uy = wrect.max.y - 1.0;
                    ui.painter().line_segment(
                        [Pos2::new(wrect.min.x + 1.0, uy), Pos2::new(wrect.max.x - 1.0, uy)],
                        Stroke::new(1.5, ul_col),
                    );
                }

                // Exact CapCut deleted strikethrough (`#5F5F60` horizontal `1px` line through vertical center).
                if rw.deleted {
                    let sy = wrect.center().y.round();
                    ui.painter().line_segment(
                        [Pos2::new(wrect.min.x + 1.0, sy), Pos2::new(wrect.max.x - 1.0, sy)],
                        Stroke::new(1.0, STRIKE_COLOR),
                    );
                }

                if resp.double_clicked() && rw.kind != TranscriptWordKind::Pause && !rw.deleted {
                    double_clicked_word = Some((rw.id, rw.text.clone()));
                } else if resp.drag_started() {
                    ui_state.transcript_ui.drag_selecting = true;
                    ui_state.transcript_ui.selection_anchor_word_id = Some(rw.id);
                    ui_state.transcript_ui.selected_word_ids = vec![rw.id];
                    ui_state.transcript_ui.context_menu_pos = None;
                } else if resp.clicked() {
                    clicked_word = Some((rw.id, rw.timeline_start_secs, shift_held));
                }

                if ui_state.transcript_ui.drag_selecting
                    && primary_down
                    && pointer_pos.is_some_and(|p| wrect.expand(2.0).contains(p))
                {
                    hovered_drag_word = Some(rw.id);
                }

                if resp.secondary_clicked()
                    && let Some(pos) = resp.interact_pointer_pos()
                {
                    right_clicked_word = Some((rw.id, pos));
                }

                let _ = (rw.para_idx, rw.word_in_para_idx);
            }
        });

    if !ui.input(|i| i.pointer.primary_down()) {
        ui_state.transcript_ui.drag_selecting = false;
    }

    // Apply collected editor interactions cleanly.
    if let Some((wid, new_txt)) = commit_inline_edit {
        ui_state.transcript_ui.editing_word_id = None;
        if state.transcript_correct_word(wid, &new_txt) {
            state.auto_saved_time = Some(crate::media_import::local_time_hms());
        }
    } else if cancel_inline_edit {
        ui_state.transcript_ui.editing_word_id = None;
    }

    if let Some((wid, txt)) = double_clicked_word {
        ui_state.transcript_ui.editing_word_id = Some(wid);
        ui_state.transcript_ui.editing_word_text = txt;
        ui_state.transcript_ui.editing_word_focus_req = true;
        ui_state.transcript_ui.floating_bar_anchor = None;
        ui_state.transcript_ui.context_menu_pos = None;
    } else if let Some((wid, tl_start, shift)) = clicked_word {
        ui_state.transcript_ui.context_menu_pos = None;
        // Seek live Timeline playhead directly to the clicked word!
        state.timeline_playhead_secs = tl_start.max(0.0);
        if state.is_playing {
            start_timeline_playback_engine(state, ui_state, ui.ctx());
        } else {
            ui_state.clear_timeline_still_keys();
            ui_state.timeline_seek_dirty = true;
        }
        if edit_mode {
            if let Some(w) = state.transcript_doc.as_ref().and_then(|d| d.word_by_id(wid))
                && w.kind != TranscriptWordKind::Pause
                && !w.deleted
            {
                ui_state.transcript_ui.editing_word_id = Some(wid);
                ui_state.transcript_ui.editing_word_text = w.text.clone();
                ui_state.transcript_ui.editing_word_focus_req = true;
            }
        } else if shift
            && let Some(anchor) = ui_state.transcript_ui.selection_anchor_word_id
            && let Some(ref doc) = state.transcript_doc
        {
            let range = doc.visible_word_range(anchor, wid);
            if !range.is_empty() {
                ui_state.transcript_ui.selected_word_ids = range;
            }
        } else {
            ui_state.transcript_ui.selection_anchor_word_id = Some(wid);
            ui_state.transcript_ui.selected_word_ids = vec![wid];
        }
    }

    if let Some(drag_wid) = hovered_drag_word
        && let Some(anchor) = ui_state.transcript_ui.selection_anchor_word_id
        && let Some(ref doc) = state.transcript_doc
    {
        let range = doc.visible_word_range(anchor, drag_wid);
        if !range.is_empty() {
            ui_state.transcript_ui.selected_word_ids = range;
        }
    }

    if let Some((wid, pos)) = right_clicked_word {
        if !ui_state.transcript_ui.selected_word_ids.contains(&wid) {
            ui_state.transcript_ui.selected_word_ids = vec![wid];
            ui_state.transcript_ui.selection_anchor_word_id = Some(wid);
        }
        ui_state.transcript_ui.context_menu_pos = Some(pos);
        ui_state.transcript_ui.floating_bar_anchor = None;
    }

    // Track floating action bubble anchor while words are selected (and not mid-drag/editing/context-menu).
    if !ui_state.transcript_ui.selected_word_ids.is_empty()
        && !ui_state.transcript_ui.drag_selecting
        && ui_state.transcript_ui.editing_word_id.is_none()
        && ui_state.transcript_ui.context_menu_pos.is_none()
    {
        ui_state.transcript_ui.floating_bar_anchor = selected_bounds.map(|b| b.intersect(editor_rect));
    } else {
        ui_state.transcript_ui.floating_bar_anchor = None;
    }

    // Paragraph split (`Enter`) & clear (`Escape`) while words selected in Transcript editor.
    if ui_state.transcript_ui.wants_exclusive_word_shortcuts() {
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            ui_state.transcript_ui.clear_selection_and_popups();
        } else if ui.input(|i| i.key_pressed(egui::Key::Enter))
            && let Some(&first_id) = ui_state.transcript_ui.selected_word_ids.first()
            && state.transcript_split_paragraph_before_word(first_id)
        {
            state.auto_saved_time = Some(crate::media_import::local_time_hms());
        }
    }

    let _ = now;
}

/// Renders foreground Transcript overlays (`Delete`/`Restore`/`Unmark` floating bubble,
/// right-click `Copy`/`Cut`/`Paste`/`Delete` context menu, and `"Update captions?"` modal).
pub(super) fn show_transcript_overlays(
    ui: &mut egui::Ui,
    full_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    if !ui_state.transcript_ui.open {
        return;
    }
    let now = ui.input(|i| i.time);

    // 1. Floating Action Bubble (`TranscriptEditor.qml` `contextMenu`: `Delete`, `Restore`, `Unmark`)
    if let Some(anchor) = ui_state.transcript_ui.floating_bar_anchor
        && !ui_state.transcript_ui.selected_word_ids.is_empty()
        && !ui_state.transcript_ui.update_captions_modal_open
    {
        let sel_ids = ui_state.transcript_ui.selected_word_ids.clone();
        let (has_deleted, has_active, has_filler) = state.transcript_doc.as_ref().map_or(
            (false, false, false),
            |doc| {
                let mut del = false;
                let mut act = false;
                let mut fil = false;
                for &id in &sel_ids {
                    if let Some(w) = doc.word_by_id(id) {
                        if w.deleted {
                            del = true;
                        } else {
                            act = true;
                            if doc.show_filler_words && doc.is_word_any_identifiable_filler(w) {
                                fil = true;
                            }
                        }
                    }
                }
                (del, act, fil)
            },
        );

        let mut actions: Vec<(&str, egui::TextureId, u8)> = Vec::new();
        if has_deleted && !has_active {
            actions.push(("Restore", editor_icons.tr_tip_restore.id(), 1));
        } else {
            if has_filler {
                actions.push(("Unmark", editor_icons.tr_tip_unmark.id(), 2));
            }
            if has_active {
                actions.push(("Delete", editor_icons.tr_tip_delete.id(), 0));
            }
            if has_deleted {
                actions.push(("Restore", editor_icons.tr_tip_restore.id(), 1));
            }
        }

        if !actions.is_empty() {
            let item_widths: Vec<f32> = actions
                .iter()
                .map(|(lbl, _, _)| {
                    cleartype_text.measure_width(ui, lbl, 11.5, CtWeight::Regular, TEXT_PRIMARY, POPUP_BG)
                        + 34.0
                })
                .collect();
            let total_w: f32 = item_widths.iter().sum::<f32>() + (actions.len().saturating_sub(1) as f32) * 1.0 + 8.0;
            let bar_h = 30.0;
            let mut bx = (anchor.center().x - total_w * 0.5).clamp(full_rect.min.x + 8.0, full_rect.max.x - total_w - 8.0);
            let mut by = anchor.min.y - bar_h - 6.0;
            if by < full_rect.min.y + 44.0 {
                by = anchor.max.y + 6.0;
            }
            bx = bx.round();
            by = by.round();
            let bar_rect = Rect::from_min_size(Pos2::new(bx, by), Vec2::new(total_w, bar_h));

            let area_id = egui::Id::NULL.with("ed_tr_floating_action_bubble");
            egui::Area::new(area_id)
                .order(egui::Order::Foreground)
                .fixed_pos(bar_rect.min)
                .show(ui.ctx(), |ui| {
                    let (r, _) = ui.allocate_exact_size(bar_rect.size(), Sense::hover());
                    ui.painter().rect_filled(r, CornerRadius::same(8), POPUP_BG);
                    ui.painter().rect_stroke(
                        r,
                        CornerRadius::same(8),
                        Stroke::new(1.0, POPUP_BORDER),
                        StrokeKind::Inside,
                    );
                    let mut x = r.min.x + 4.0;
                    for (idx, ((lbl, tex_id, action_code), w)) in
                        actions.iter().zip(item_widths.iter()).enumerate()
                    {
                        if idx > 0 {
                            ui.painter().line_segment(
                                [Pos2::new(x, r.min.y + 7.0), Pos2::new(x, r.max.y - 7.0)],
                                Stroke::new(1.0, Color32::from_rgb(0x3A, 0x3A, 0x3E)),
                            );
                            x += 1.0;
                        }
                        let btn_r = Rect::from_min_size(Pos2::new(x, r.min.y + 3.0), Vec2::new(*w, bar_h - 6.0));
                        let resp = ui.interact(btn_r, area_id.with(idx), Sense::click());
                        let bg = if resp.hovered() {
                            BTN_LEVEL2_HOVER
                        } else {
                            POPUP_BG
                        };
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            ui.painter().rect_filled(btn_r, CornerRadius::same(4), bg);
                        }
                        ui.painter().image(
                            *tex_id,
                            Rect::from_center_size(Pos2::new(btn_r.min.x + 14.0, btn_r.center().y), Vec2::splat(16.0)),
                            UV_FULL,
                            Color32::WHITE,
                        );
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(btn_r.min.x + 26.0, btn_r.center().y.round()),
                            lbl,
                            11.5,
                            CtWeight::Regular,
                            TEXT_PRIMARY,
                            bg,
                        );
                        if resp.clicked() {
                            match *action_code {
                                0 => {
                                    let n = state.transcript_delete_words(&sel_ids);
                                    if n > 0 {
                                        ui_state.transcript_ui.selected_word_ids.clear();
                                        ui_state.transcript_ui.floating_bar_anchor = None;
                                        state.auto_saved_time = Some(crate::media_import::local_time_hms());
                                        sync_player_after_transcript_edit(ui.ctx(), state, ui_state);
                                    }
                                }
                                1 => {
                                    let n = state.transcript_restore_words(&sel_ids);
                                    if n > 0 {
                                        ui_state.transcript_ui.selected_word_ids.clear();
                                        ui_state.transcript_ui.floating_bar_anchor = None;
                                        state.auto_saved_time = Some(crate::media_import::local_time_hms());
                                        sync_player_after_transcript_edit(ui.ctx(), state, ui_state);
                                    }
                                }
                                _ => {
                                    let n = state.transcript_unmark_filler_words(&sel_ids);
                                    if n > 0 {
                                        ui_state.transcript_ui.selected_word_ids.clear();
                                        ui_state.transcript_ui.floating_bar_anchor = None;
                                        state.auto_saved_time = Some(crate::media_import::local_time_hms());
                                    }
                                }
                            }
                        }
                        x += *w;
                    }
                });
        }
    }

    // 2. Right-Click Context Menu (`Copy`, `Cut`, `Paste`, `Delete`)
    if let Some(menu_pos) = ui_state.transcript_ui.context_menu_pos {
        let menu_w = 168.0;
        let row_h = 28.0;
        let menu_h = row_h * 4.0 + 12.0;
        let mx = menu_pos.x.clamp(full_rect.min.x + 8.0, full_rect.max.x - menu_w - 8.0).round();
        let my = menu_pos.y.clamp(full_rect.min.y + 8.0, full_rect.max.y - menu_h - 8.0).round();
        let menu_rect = Rect::from_min_size(Pos2::new(mx, my), Vec2::new(menu_w, menu_h));

        let can_paste = state
            .transcript_doc
            .as_ref()
            .is_some_and(|d| !d.clipboard.is_empty());
        let has_sel = !ui_state.transcript_ui.selected_word_ids.is_empty();

        let area_id = egui::Id::NULL.with("ed_tr_context_menu");
        let mut close_menu = false;
        egui::Area::new(area_id)
            .order(egui::Order::Foreground)
            .fixed_pos(menu_rect.min)
            .show(ui.ctx(), |ui| {
                let (r, _) = ui.allocate_exact_size(menu_rect.size(), Sense::hover());
                ui.painter().rect_filled(r, CornerRadius::same(8), POPUP_BG);
                ui.painter().rect_stroke(
                    r,
                    CornerRadius::same(8),
                    Stroke::new(1.0, POPUP_BORDER),
                    StrokeKind::Inside,
                );
                let items = [
                    ("Copy", "Ctrl+C", has_sel),
                    ("Cut", "Ctrl+X", has_sel),
                    ("Paste", "Ctrl+V", can_paste),
                    ("Delete", "Del", has_sel),
                ];
                let sel_ids = ui_state.transcript_ui.selected_word_ids.clone();
                for (i, (label, shortcut, enabled)) in items.iter().enumerate() {
                    let row_r = Rect::from_min_size(
                        Pos2::new(r.min.x + 4.0, r.min.y + 6.0 + i as f32 * row_h),
                        Vec2::new(menu_w - 8.0, row_h),
                    );
                    let resp = ui.interact(row_r, area_id.with(i), Sense::click());
                    let bg = if resp.hovered() && *enabled {
                        BTN_LEVEL2_HOVER
                    } else {
                        POPUP_BG
                    };
                    if resp.hovered() && *enabled {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        ui.painter().rect_filled(row_r, CornerRadius::same(4), bg);
                    }
                    let fg = if *enabled { TEXT_PRIMARY } else { TEXT_DISABLED };
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(row_r.min.x + 10.0, row_r.center().y.round()),
                        label,
                        12.0,
                        CtWeight::Regular,
                        fg,
                        bg,
                    );
                    let sc_w = cleartype_text.measure_width(ui, shortcut, 11.0, CtWeight::Regular, TEXT_SECONDARY, bg);
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new((row_r.max.x - 10.0 - sc_w).round(), row_r.center().y.round()),
                        shortcut,
                        11.0,
                        CtWeight::Regular,
                        TEXT_SECONDARY,
                        bg,
                    );
                    if resp.clicked() && *enabled {
                        close_menu = true;
                        match i {
                            0 => match state.transcript_copy_words(&sel_ids) {
                                Ok(n) if n > 0 => ui_state.show_timeline_toast("Copied", now),
                                Err(msg) => ui_state.show_timeline_toast(msg, now),
                                _ => {}
                            },
                            1 => match state.transcript_cut_words(&sel_ids) {
                                Ok(n) if n > 0 => {
                                    ui_state.transcript_ui.selected_word_ids.clear();
                                    state.auto_saved_time = Some(crate::media_import::local_time_hms());
                                    sync_player_after_transcript_edit(ui.ctx(), state, ui_state);
                                }
                                Err(msg) => ui_state.show_timeline_toast(msg, now),
                                _ => {}
                            },
                            2 => {
                                let anchor = sel_ids.last().copied();
                                let n = state.transcript_paste_after_word(anchor);
                                if n > 0 {
                                    state.auto_saved_time = Some(crate::media_import::local_time_hms());
                                    sync_player_after_transcript_edit(ui.ctx(), state, ui_state);
                                }
                            }
                            _ => {
                                let n = state.transcript_delete_words(&sel_ids);
                                if n > 0 {
                                    ui_state.transcript_ui.selected_word_ids.clear();
                                    state.auto_saved_time = Some(crate::media_import::local_time_hms());
                                    sync_player_after_transcript_edit(ui.ctx(), state, ui_state);
                                }
                            }
                        }
                    }
                }
            });

        let clicked_outside = ui.input(|i| {
            i.pointer.primary_clicked()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !menu_rect.contains(p))
        });
        if close_menu || clicked_outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            ui_state.transcript_ui.context_menu_pos = None;
        }
    }

    // 3. Exact CapCut `10.1.0.4336` `"Update captions?"` Modal (`LVInfoDialog`, `width: 352`)
    if ui_state.transcript_ui.update_captions_modal_open {
        let modal_w = 352.0;
        let modal_h = 156.0;
        let modal_rect = Rect::from_center_size(full_rect.center(), Vec2::new(modal_w, modal_h));
        let area_id = egui::Id::NULL.with("ed_tr_update_captions_modal");
        egui::Area::new(area_id)
            .order(egui::Order::Foreground)
            .fixed_pos(full_rect.min)
            .show(ui.ctx(), |ui| {
                let _ = ui.allocate_exact_size(full_rect.size(), Sense::click());
                ui.painter().rect_filled(
                    full_rect,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 0x88),
                );
                let card_bg = Color32::from_rgb(0x24, 0x24, 0x26);
                ui.painter().rect_filled(modal_rect, CornerRadius::same(8), card_bg);
                ui.painter().rect_stroke(
                    modal_rect,
                    CornerRadius::same(8),
                    Stroke::new(1.0, Color32::from_rgb(0x3A, 0x3A, 0x3E)),
                    StrokeKind::Inside,
                );
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(modal_rect.min.x + 24.0, modal_rect.min.y + 30.0),
                    "Update captions?",
                    15.0,
                    CtWeight::SemiBold,
                    TEXT_PRIMARY,
                    card_bg,
                );
                paint_left_wrapped_text(
                    ui,
                    Rect::from_min_max(
                        Pos2::new(modal_rect.min.x + 24.0, modal_rect.min.y + 52.0),
                        Pos2::new(modal_rect.max.x - 24.0, modal_rect.max.y - 52.0),
                    ),
                    "The changes in the transcript will be synced with the captions.",
                    12.0,
                    Color32::from_rgb(0xB8, 0xB8, 0xBE),
                    card_bg,
                    cleartype_text,
                );

                let btn_y = modal_rect.max.y - 44.0;
                let update_r = Rect::from_min_size(Pos2::new(modal_rect.max.x - 24.0 - 84.0, btn_y), Vec2::new(84.0, 28.0));
                let cancel_r = Rect::from_min_size(Pos2::new(update_r.min.x - 10.0 - 84.0, btn_y), Vec2::new(84.0, 28.0));

                let c_resp = ui.interact(cancel_r, area_id.with("cancel"), Sense::click());
                let c_bg = if c_resp.hovered() { Color32::from_rgb(0x3E, 0x3E, 0x42) } else { Color32::from_rgb(0x32, 0x32, 0x36) };
                if c_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                ui.painter().rect_filled(cancel_r, CornerRadius::same(4), c_bg);
                cleartype_text.paint_center_w(ui, cancel_r.center(), "Cancel", 12.0, CtWeight::Regular, TEXT_PRIMARY, c_bg);

                let u_resp = ui.interact(update_r, area_id.with("update"), Sense::click());
                let u_bg = if u_resp.hovered() { CYAN_HOVER } else { CYAN };
                if u_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                ui.painter().rect_filled(update_r, CornerRadius::same(4), u_bg);
                cleartype_text.paint_center_w(
                    ui,
                    update_r.center(),
                    "Update",
                    12.0,
                    CtWeight::SemiBold,
                    Color32::from_rgb(0x0E, 0x13, 0x14),
                    u_bg,
                );

                if c_resp.clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    ui_state.transcript_ui.update_captions_modal_open = false;
                }
                if u_resp.clicked() {
                    ui_state.transcript_ui.update_captions_modal_open = false;
                    let synced = state.transcript_sync_captions(true);
                    state.auto_saved_time = Some(crate::media_import::local_time_hms());
                    ui_state.show_timeline_toast(format!("Updated {synced} captions"), now);
                }
            });
    }
}

fn paint_progress_ring(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    stroke_w: f32,
    progress: f32,
    spinning: bool,
) {
    let track_col = Color32::from_rgb(0x36, 0x36, 0x3B);
    painter.circle_stroke(center, radius, Stroke::new(stroke_w, track_col));
    let (start_a, sweep) = if spinning {
        let base = progress * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        (base, std::f32::consts::TAU * 0.30)
    } else {
        (-std::f32::consts::FRAC_PI_2, progress.clamp(0.0, 1.0) * std::f32::consts::TAU)
    };
    if sweep <= 0.01 {
        return;
    }
    let segs = 28usize;
    let pts: Vec<Pos2> = (0..=segs)
        .map(|i| {
            let a = start_a + sweep * (i as f32 / segs as f32);
            Pos2::new(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect();
    let fg = if spinning { CYAN } else { Color32::from_rgb(0xD8, 0xDC, 0xE8) };
    painter.add(egui::Shape::line(pts, Stroke::new(stroke_w, fg)));
}

fn paint_tooltip(
    ui: &egui::Ui,
    anchor_center: Pos2,
    text: &str,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let bg = Color32::from_rgb(0x2B, 0x2B, 0x2E);
    let tw = cleartype_text.measure_width(ui, text, 11.0, CtWeight::Regular, TEXT_PRIMARY, bg);
    let r = Rect::from_center_size(anchor_center, Vec2::new(tw + 14.0, 22.0));
    let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::NULL.with("ed_tr_tip_layer"));
    let p = ui.ctx().layer_painter(layer);
    p.rect_filled(r, CornerRadius::same(4), bg);
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, POPUP_BORDER), StrokeKind::Inside);
    p.text(
        r.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(11.0),
        TEXT_PRIMARY,
    );
}

fn paint_centered_wrapped_text(
    ui: &egui::Ui,
    rect: Rect,
    text: &str,
    size: f32,
    color: Color32,
    bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let max_w = rect.width().max(80.0);
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let candidate = if cur.is_empty() {
            word.to_owned()
        } else {
            format!("{cur} {word}")
        };
        if !cur.is_empty()
            && cleartype_text.measure_width(ui, &candidate, size, CtWeight::Regular, color, bg) > max_w
        {
            lines.push(std::mem::take(&mut cur));
            cur.push_str(word);
        } else {
            cur = candidate;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    let line_h = size + 5.0;
    let total_h = lines.len() as f32 * line_h;
    let start_y = rect.center().y - total_h * 0.5 + line_h * 0.5;
    for (idx, line) in lines.iter().enumerate() {
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(rect.center().x, (start_y + idx as f32 * line_h).round()),
            line,
            size,
            CtWeight::Regular,
            color,
            bg,
        );
    }
}

fn paint_left_wrapped_text(
    ui: &egui::Ui,
    rect: Rect,
    text: &str,
    size: f32,
    color: Color32,
    bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let max_w = rect.width().max(80.0);
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let candidate = if cur.is_empty() {
            word.to_owned()
        } else {
            format!("{cur} {word}")
        };
        if !cur.is_empty()
            && cleartype_text.measure_width(ui, &candidate, size, CtWeight::Regular, color, bg) > max_w
        {
            lines.push(std::mem::take(&mut cur));
            cur.push_str(word);
        } else {
            cur = candidate;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    let line_h = size + 6.0;
    for (idx, line) in lines.iter().enumerate() {
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(rect.min.x, (rect.min.y + 8.0 + idx as f32 * line_h).round()),
            line,
            size,
            CtWeight::Regular,
            color,
            bg,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use capcut_core::editor::MediaAssetKind;
    use timeline::{build_transcript_document, RawTranscriptWordInput, TranscriptBaseClip};

    #[test]
    fn transcript_dock_renders_all_four_capcut_states_cleanly() {
        let ctx = egui::Context::default();
        let icons = EditorIconTextures::load(&ctx);
        let mut ct = ClearTypeTextCache::default();
        let mut st = EditorWorkspaceState::new_project("TrUi", "C:/Drafts");
        let mid = st.add_imported_media(
            "C:/tmp/a.wav".to_owned(),
            "a.wav".to_owned(),
            MediaAssetKind::Audio,
            6.0,
            0,
            0,
            30.0,
            "12:00:00".to_owned(),
        );
        let cid = st.add_media_to_timeline(mid, 0.0, 1.0, "12:00:00".to_owned()).unwrap();
        let clip = st.timeline_clips.iter().find(|c| c.id == cid).unwrap().clone();
        let doc = build_transcript_document(
            vec![TranscriptBaseClip {
                original_clip_id: clip.id,
                track_index: clip.track_index,
                orig_start_secs: 0.0,
                orig_end_secs: 6.0,
                template: clip,
            }],
            vec![
                RawTranscriptWordInput { template_idx: 0, source_start_secs: 0.1, source_end_secs: 0.6, text: "Um".to_owned() },
                RawTranscriptWordInput { template_idx: 0, source_start_secs: 0.7, source_end_secs: 1.4, text: "hello".to_owned() },
                RawTranscriptWordInput { template_idx: 0, source_start_secs: 2.2, source_end_secs: 3.0, text: "world".to_owned() },
            ],
            "English".to_owned(),
        )
        .unwrap();
        st.install_transcript_document(doc);

        let mut ui_st = EditorUiState::default();
        ui_st.transcript_ui.open = true;
        let win = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
        let panel = Rect::from_min_size(Pos2::new(8.0, 36.0), Vec2::new(420.0, 360.0));

        for status in [
            TranscriptViewStatus::Transcribing,
            TranscriptViewStatus::TranscriptDone,
            TranscriptViewStatus::ReTranscript("Try again".to_owned()),
            TranscriptViewStatus::TranscriptFailed("No speech in your video.".to_owned()),
        ] {
            ui_st.transcript_ui.status = status;
            if let Some(ref mut d) = st.transcript_doc {
                d.show_filler_words = true;
                d.filler_panel_expanded = true;
                d.draft_changed_banner = true;
            }
            ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(win),
                    time: Some(2.0),
                    ..Default::default()
                },
                |ui| {
                    show_transcript_dock_panel(ui, panel, &mut st, &mut ui_st, &icons, &mut ct);
                    show_transcript_overlays(ui, win, &mut st, &mut ui_st, &icons, &mut ct);
                },
            )
            .textures_delta
            .clear();
        }
        assert!(ui_st.transcript_ui.open);
    }
}
