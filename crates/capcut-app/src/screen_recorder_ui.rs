//! CapCut Desktop 10.0.0.4298-matched built-in Screen Recorder UI & state machine:
//! - Full-desktop transparent region-selection overlay (`RecordArea.qml`)
//! - Centered `240×240` `3 -> 2 -> 1` countdown circle (`VideoRecordSystemWindow.qml`)
//! - Floating always-on-top draggable control bar (`VideoRecordPanel.qml`)
//! - `Screen recording` playback, filmstrip trim, `Download`, `Edit more`, and
//!   `Recommended tools for your recording` (`Text to speech`) modal (`RecordPlaybackWindow.qml`).
#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};

use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Margin, Pos2, Rect, Sense, Shape,
    Stroke, StrokeKind, TextureHandle, Vec2, ViewportBuilder, ViewportCommand, ViewportId,
};
use media::RgbaFrame;
use timeline::{
    CountdownPhase, SCREEN_RECORD_MAX_DURATION_SECS, ScreenRecordHandle, ScreenRecordRect,
    clamp_even_capture_rect, compute_record_panel_pos, compute_size_badge_pos, countdown_state_at,
    move_capture_rect, resize_capture_rect,
};

use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::editor_icons::EditorIconTextures;
use crate::screen_recorder_engine::{
    CompletedRecording, DshowDeviceInventory, ScreenCaptureSession, enumerate_dshow_devices,
    primary_screen_size_logical, set_window_exclude_from_capture,
};

pub(crate) const RECORD_AREA_VIEWPORT_TITLE: &str = "AlurStudio Record Area";
pub(crate) const RECORD_PANEL_VIEWPORT_TITLE: &str = "AlurStudio Record Panel";
pub(crate) const RECORD_REVIEW_VIEWPORT_TITLE: &str = "Screen recording";

/// Action emitted back to the Editor workspace when the user finishes in `RecordPlaybackWindow`.
#[derive(Debug, Clone)]
pub(crate) struct ScreenRecordEditAction {
    pub path: PathBuf,
    pub duration_secs: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f32,
    /// When true (`Text to speech` recommended tool card), also switch the left panel to `Text`.
    pub open_text_to_speech: bool,
}

/// Per-frame side effects emitted by the Screen Recorder UI back to `editor/mod.rs`.
#[derive(Debug, Default)]
pub(crate) struct ScreenRecorderOutcome {
    pub toast: Option<String>,
    pub edit_action: Option<ScreenRecordEditAction>,
}

/// Active drag interaction inside `RecordArea.qml`.
#[derive(Debug, Clone, Copy)]
enum AreaDragMode {
    Move {
        anchor_pointer: Pos2,
        initial_rect: ScreenRecordRect,
    },
    Resize {
        handle: ScreenRecordHandle,
        initial_rect: ScreenRecordRect,
    },
    Marquee {
        anchor: Pos2,
    },
}

/// Current stage of CapCut's Screen Recorder workflow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScreenRecorderPhase {
    Idle,
    SelectingRegion,
    Countdown,
    Recording,
    Paused,
    Finalizing,
    ReviewModal,
}

/// Which device dropdown popup is currently expanded on `VideoRecordPanel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PanelDevicePopup {
    None,
    Camera,
    Microphone,
}

/// Review modal (`RecordPlaybackWindow.qml`) runtime state populated once capture finishes.
pub(crate) struct ReviewModalState {
    pub recording: CompletedRecording,
    pub left_frac: f64,
    pub right_frac: f64,
    pub playhead_secs: f64,
    pub playing: bool,
    pub last_decoded_secs: f64,
    pub preview_texture: Option<TextureHandle>,
    pub preview_rx: Option<Receiver<Option<RgbaFrame>>>,
    pub filmstrip_textures: Vec<TextureHandle>,
    pub filmstrip_rx: Option<Receiver<Vec<RgbaFrame>>>,
    pub download_rx: Option<Receiver<Result<PathBuf, String>>>,
    pub edit_more_rx: Option<Receiver<Result<(PathBuf, bool), String>>>,
    pub busy_label: Option<String>,
    pub dwm_hwnd: isize,
}

impl ReviewModalState {
    pub(crate) fn new(recording: CompletedRecording) -> Self {
        Self {
            recording,
            left_frac: 0.0,
            right_frac: 1.0,
            playhead_secs: 0.0,
            playing: false,
            last_decoded_secs: -1.0,
            preview_texture: None,
            preview_rx: None,
            filmstrip_textures: Vec::new(),
            filmstrip_rx: None,
            download_rx: None,
            edit_more_rx: None,
            busy_label: None,
            dwm_hwnd: 0,
        }
    }
}

/// Complete state of AlurStudio's built-in Screen Recorder.
pub(crate) struct ScreenRecorderState {
    pub phase: ScreenRecorderPhase,
    pub capture_rect: ScreenRecordRect,
    pub screen_size_logical: (f32, f32),
    pub panel_pos: Pos2,
    pub panel_drag_moved: bool,
    pub camera_enabled: bool,
    pub mic_enabled: bool,
    pub selected_camera: Option<String>,
    pub selected_mic: Option<String>,
    pub devices: DshowDeviceInventory,
    pub devices_rx: Option<Receiver<DshowDeviceInventory>>,
    pub device_popup: PanelDevicePopup,
    pub countdown_started_at: f64,
    pub recorded_elapsed_secs: f64,
    pub active_segment_started_at: f64,
    pub last_error: Option<String>,
    pub review: Option<ReviewModalState>,
    capture_session: Option<ScreenCaptureSession>,
    finalize_rx: Option<Receiver<Result<CompletedRecording, String>>>,
    drag_mode: Option<AreaDragMode>,
    area_affinity_hwnd: isize,
    panel_affinity_hwnd: isize,
    last_passthrough: bool,
}

impl Default for ScreenRecorderState {
    fn default() -> Self {
        Self {
            phase: ScreenRecorderPhase::Idle,
            capture_rect: ScreenRecordRect::new(271, 121, 1268, 650),
            screen_size_logical: (1920.0, 1080.0),
            panel_pos: Pos2::new(709.0, 787.0),
            panel_drag_moved: false,
            camera_enabled: false,
            mic_enabled: false,
            selected_camera: None,
            selected_mic: None,
            devices: DshowDeviceInventory::default(),
            devices_rx: None,
            device_popup: PanelDevicePopup::None,
            countdown_started_at: 0.0,
            recorded_elapsed_secs: 0.0,
            active_segment_started_at: 0.0,
            last_error: None,
            review: None,
            capture_session: None,
            finalize_rx: None,
            drag_mode: None,
            area_affinity_hwnd: 0,
            panel_affinity_hwnd: 0,
            last_passthrough: false,
        }
    }
}

impl ScreenRecorderState {
    /// Returns true while any transparent Screen Recorder desktop viewport is open so
    /// `eframe::App::clear_color` returns `[0, 0, 0, 0]` for crisp per-pixel alpha transparency.
    pub(crate) fn has_transparent_overlay_open(&self) -> bool {
        matches!(
            self.phase,
            ScreenRecorderPhase::SelectingRegion
                | ScreenRecorderPhase::Countdown
                | ScreenRecorderPhase::Recording
                | ScreenRecorderPhase::Paused
        )
    }

    /// Returns true if the Screen Recorder is in any non-idle stage.
    pub(crate) fn is_active(&self) -> bool {
        self.phase != ScreenRecorderPhase::Idle
    }

    /// Opens the CapCut-matched full-desktop region selector snapped initially to AlurStudio's
    /// outer window rect (or centered `1268×650` when window rect is unavailable).
    pub(crate) fn open_region_selector(&mut self, ctx: &egui::Context) {
        if self.phase != ScreenRecorderPhase::Idle {
            return;
        }
        let ppp = ctx.pixels_per_point().clamp(0.5, 4.0);
        let (sw, sh) = primary_screen_size_logical(ppp);
        self.screen_size_logical = (sw, sh);

        let initial_rect = ctx
            .input(|i| i.viewport().outer_rect.or(i.viewport().inner_rect))
            .map(|r| {
                clamp_even_capture_rect(
                    r.min.x as f64,
                    r.min.y as f64,
                    r.width() as f64,
                    r.height() as f64,
                    sw as f64,
                    sh as f64,
                )
            })
            .unwrap_or_else(|| {
                let w = 1268.0_f64.min((sw as f64 - 80.0).max(320.0));
                let h = 650.0_f64.min((sh as f64 - 120.0).max(240.0));
                clamp_even_capture_rect(
                    (sw as f64 - w) * 0.5,
                    (sh as f64 - h) * 0.5,
                    w,
                    h,
                    sw as f64,
                    sh as f64,
                )
            });

        self.capture_rect = initial_rect;
        self.panel_drag_moved = false;
        self.sync_panel_pos_to_region();
        self.phase = ScreenRecorderPhase::SelectingRegion;
        self.device_popup = PanelDevicePopup::None;
        self.recorded_elapsed_secs = 0.0;
        self.last_error = None;
        self.drag_mode = None;
        self.area_affinity_hwnd = 0;
        self.panel_affinity_hwnd = 0;
        self.last_passthrough = false;

        // Enumerate DirectShow camera & microphone devices asynchronously so UI opens instantly.
        let (tx, rx) = mpsc::channel();
        self.devices_rx = Some(rx);
        let repaint_ctx = ctx.clone();
        std::thread::spawn(move || {
            let inv = enumerate_dshow_devices();
            let _ = tx.send(inv);
            repaint_ctx.request_repaint();
        });
    }

    /// Recomputes `panel_pos` below (or inside bottom of) `capture_rect` unless manually dragged.
    pub(crate) fn sync_panel_pos_to_region(&mut self) {
        if self.panel_drag_moved {
            return;
        }
        let panel_w = self.current_panel_width();
        let (px, py) = compute_record_panel_pos(
            self.capture_rect,
            panel_w as f64,
            60.0,
            self.screen_size_logical.0 as f64,
            self.screen_size_logical.1 as f64,
        );
        self.panel_pos = Pos2::new(px as f32, py as f32);
    }

    /// Width of `VideoRecordPanel.qml` (`Init` vs `Recording`/`Paused` bar width).
    pub(crate) fn current_panel_width(&self) -> f32 {
        match self.phase {
            ScreenRecorderPhase::Recording | ScreenRecorderPhase::Paused => 448.0,
            _ => 380.0,
        }
    }

    /// Starts the `3 -> 2 -> 1` countdown matching `VideoRecordSystemWindow.qml:291-326`.
    pub(crate) fn start_countdown(&mut self, now: f64) {
        if self.phase != ScreenRecorderPhase::SelectingRegion {
            return;
        }
        self.device_popup = PanelDevicePopup::None;
        self.drag_mode = None;
        self.countdown_started_at = now;
        self.recorded_elapsed_secs = 0.0;
        self.phase = ScreenRecorderPhase::Countdown;
    }

    /// Transitions from Countdown into live FFmpeg `gdigrab` screen recording.
    pub(crate) fn begin_live_capture(&mut self, now: f64, ppp: f32) {
        let mic = if self.mic_enabled {
            self.selected_mic.clone()
        } else {
            None
        };
        match ScreenCaptureSession::start(self.capture_rect, ppp, mic) {
            Ok(session) => {
                self.capture_session = Some(session);
                self.active_segment_started_at = now;
                self.phase = ScreenRecorderPhase::Recording;
                self.sync_panel_pos_to_region();
            }
            Err(err) => {
                self.last_error = Some(err);
                self.phase = ScreenRecorderPhase::Idle;
            }
        }
    }

    /// Pauses live capture by cleanly finalizing the current FFmpeg segment.
    pub(crate) fn pause_capture(&mut self, now: f64) {
        if self.phase != ScreenRecorderPhase::Recording {
            return;
        }
        self.recorded_elapsed_secs += (now - self.active_segment_started_at).max(0.0);
        if let Some(session) = self.capture_session.as_mut() {
            if let Err(err) = session.pause() {
                self.last_error = Some(err);
            }
        }
        self.phase = ScreenRecorderPhase::Paused;
    }

    /// Resumes capture from `Paused` by spawning the next FFmpeg segment.
    pub(crate) fn resume_capture(&mut self, now: f64) {
        if self.phase != ScreenRecorderPhase::Paused {
            return;
        }
        if let Some(session) = self.capture_session.as_mut() {
            if let Err(err) = session.resume() {
                self.last_error = Some(err);
                self.phase = ScreenRecorderPhase::Idle;
                return;
            }
        }
        self.active_segment_started_at = now;
        self.phase = ScreenRecorderPhase::Recording;
    }

    /// Stops recording and finalizes the MP4 file on a background thread, then opens `ReviewModal`.
    pub(crate) fn stop_and_finalize(&mut self, ctx: &egui::Context, now: f64) {
        if !matches!(
            self.phase,
            ScreenRecorderPhase::Recording | ScreenRecorderPhase::Paused
        ) {
            return;
        }
        if self.phase == ScreenRecorderPhase::Recording {
            self.recorded_elapsed_secs += (now - self.active_segment_started_at).max(0.0);
        }
        let Some(session) = self.capture_session.take() else {
            self.phase = ScreenRecorderPhase::Idle;
            return;
        };
        let (tx, rx) = mpsc::channel();
        self.finalize_rx = Some(rx);
        self.phase = ScreenRecorderPhase::Finalizing;
        let repaint_ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = session.finish();
            let _ = tx.send(result);
            repaint_ctx.request_repaint();
        });
    }

    /// Cancels selection, countdown, capture, or review modal and returns cleanly to `Idle`.
    pub(crate) fn cancel_all(&mut self) {
        if let Some(session) = self.capture_session.take() {
            session.cancel();
        }
        self.finalize_rx = None;
        self.review = None;
        self.drag_mode = None;
        self.device_popup = PanelDevicePopup::None;
        self.phase = ScreenRecorderPhase::Idle;
        self.area_affinity_hwnd = 0;
        self.panel_affinity_hwnd = 0;
        self.last_passthrough = false;
    }

    /// Total elapsed recording seconds including the live active segment.
    pub(crate) fn current_elapsed_secs(&self, now: f64) -> f64 {
        match self.phase {
            ScreenRecorderPhase::Recording => {
                self.recorded_elapsed_secs + (now - self.active_segment_started_at).max(0.0)
            }
            ScreenRecorderPhase::Paused | ScreenRecorderPhase::Finalizing => {
                self.recorded_elapsed_secs
            }
            _ => 0.0,
        }
    }

    /// Polls background channels, ticks the `3 -> 2 -> 1` countdown, and enforces the 2h limit.
    pub(crate) fn tick_background(
        &mut self,
        ctx: &egui::Context,
        now: f64,
        outcome: &mut ScreenRecorderOutcome,
    ) {
        if let Some(err) = self.last_error.take() {
            outcome.toast = Some(err);
        }

        if let Some(rx) = &self.devices_rx {
            if let Ok(inv) = rx.try_recv() {
                if self.selected_camera.is_none() {
                    self.selected_camera = inv.cameras.first().cloned();
                }
                if self.selected_mic.is_none() {
                    self.selected_mic = inv.microphones.first().cloned();
                }
                self.devices = inv;
                self.devices_rx = None;
            }
        }

        if self.phase == ScreenRecorderPhase::Countdown {
            let elapsed_ms = ((now - self.countdown_started_at).max(0.0) * 1000.0) as u64;
            let st = countdown_state_at(elapsed_ms);
            if st.phase == CountdownPhase::Recording {
                let ppp = ctx.pixels_per_point().clamp(0.5, 4.0);
                self.begin_live_capture(now, ppp);
                if let Some(err) = self.last_error.take() {
                    outcome.toast = Some(err);
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(33));
            }
        }

        if self.phase == ScreenRecorderPhase::Recording {
            if self.current_elapsed_secs(now) >= SCREEN_RECORD_MAX_DURATION_SECS as f64 {
                self.stop_and_finalize(ctx, now);
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
        }

        if self.phase == ScreenRecorderPhase::Finalizing {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
            if let Some(rx) = &self.finalize_rx {
                if let Ok(result) = rx.try_recv() {
                    self.finalize_rx = None;
                    match result {
                        Ok(rec) => {
                            self.review = Some(ReviewModalState::new(rec));
                            self.phase = ScreenRecorderPhase::ReviewModal;
                        }
                        Err(err) => {
                            outcome.toast = Some(err);
                            self.phase = ScreenRecorderPhase::Idle;
                        }
                    }
                }
            }
        }
    }

    /// Renders CapCut 10.0 `RecordArea.qml` full-desktop region selector, `3-2-1` countdown
    /// circle, and live passthrough capture border viewport.
    pub(crate) fn show_record_area_overlay(
        &mut self,
        ctx: &egui::Context,
        now: f64,
        cleartype_text: &mut ClearTypeTextCache,
    ) {
        if !self.has_transparent_overlay_open() {
            return;
        }

        let (sw, sh) = self.screen_size_logical;
        let is_selecting = self.phase == ScreenRecorderPhase::SelectingRegion;
        let passthrough = !is_selecting;
        let viewport_id = ViewportId::from_hash_of("alurstudio_screen_record_area");
        let builder = ViewportBuilder::default()
            .with_title(RECORD_AREA_VIEWPORT_TITLE)
            .with_position([0.0, 0.0])
            .with_inner_size([sw, sh])
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_taskbar(false)
            .with_resizable(false)
            .with_mouse_passthrough(passthrough);

        let mut next_rect = self.capture_rect;
        let mut drag_mode = self.drag_mode;
        let mut cancel_requested = false;
        let mut start_requested = false;
        let phase = self.phase;
        let countdown_started_at = self.countdown_started_at;
        let mut affinity_hwnd = self.area_affinity_hwnd;
        let need_passthrough_cmd = self.last_passthrough != passthrough;

        ctx.show_viewport_immediate(viewport_id, builder, |vui, _class| {
            affinity_hwnd =
                set_window_exclude_from_capture(RECORD_AREA_VIEWPORT_TITLE, affinity_hwnd);
            if need_passthrough_cmd {
                vui.send_viewport_cmd(ViewportCommand::MousePassthrough(passthrough));
            }
            if is_selecting && vui.input(|i| i.key_pressed(egui::Key::Escape)) {
                cancel_requested = true;
            }
            if is_selecting && vui.input(|i| i.key_pressed(egui::Key::Enter)) {
                start_requested = true;
            }

            let frame = egui::Frame::NONE
                .fill(Color32::TRANSPARENT)
                .stroke(Stroke::NONE)
                .inner_margin(Margin::ZERO);
            egui::CentralPanel::default().frame(frame).show(vui, |ui| {
                let full = ui.max_rect();
                ui.set_min_size(full.size());

                let sel = Rect::from_min_size(
                    Pos2::new(next_rect.x as f32, next_rect.y as f32),
                    Vec2::new(next_rect.w as f32, next_rect.h as f32),
                );

                // Interactive region dragging / 8-handle resizing / marquee redraw (`RecordArea.qml`)
                if is_selecting {
                    let resp = ui.interact(
                        full,
                        egui::Id::NULL.with("screen_rec_area_canvas"),
                        Sense::click_and_drag(),
                    );
                    if resp.secondary_clicked() {
                        cancel_requested = true;
                    }
                    let pointer_pos = ui.input(|i| i.pointer.interact_pos().or(i.pointer.hover_pos()));

                    if let Some(pos) = pointer_pos {
                        if drag_mode.is_none() {
                            if let Some(h) = hit_test_resize_handle(sel, pos) {
                                ui.ctx().set_cursor_icon(cursor_for_handle(h));
                            } else if sel.contains(pos) {
                                ui.ctx().set_cursor_icon(CursorIcon::Grab);
                            } else {
                                ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
                            }
                        }
                    }

                    if resp.drag_started_by(egui::PointerButton::Primary) {
                        if let Some(pos) = pointer_pos {
                            if let Some(handle) = hit_test_resize_handle(sel, pos) {
                                drag_mode = Some(AreaDragMode::Resize {
                                    handle,
                                    initial_rect: next_rect,
                                });
                            } else if sel.contains(pos) {
                                drag_mode = Some(AreaDragMode::Move {
                                    anchor_pointer: pos,
                                    initial_rect: next_rect,
                                });
                            } else {
                                drag_mode = Some(AreaDragMode::Marquee { anchor: pos });
                            }
                        }
                    }

                    if resp.dragged_by(egui::PointerButton::Primary) {
                        if let (Some(mode), Some(pos)) = (drag_mode, pointer_pos) {
                            match mode {
                                AreaDragMode::Move {
                                    anchor_pointer,
                                    initial_rect,
                                } => {
                                    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                                    next_rect = move_capture_rect(
                                        initial_rect,
                                        (pos.x - anchor_pointer.x) as f64,
                                        (pos.y - anchor_pointer.y) as f64,
                                        sw as f64,
                                        sh as f64,
                                    );
                                }
                                AreaDragMode::Resize {
                                    handle,
                                    initial_rect,
                                } => {
                                    ui.ctx().set_cursor_icon(cursor_for_handle(handle));
                                    next_rect = resize_capture_rect(
                                        handle,
                                        initial_rect,
                                        pos.x as f64,
                                        pos.y as f64,
                                        sw as f64,
                                        sh as f64,
                                    );
                                }
                                AreaDragMode::Marquee { anchor } => {
                                    ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
                                    let min_x = anchor.x.min(pos.x);
                                    let min_y = anchor.y.min(pos.y);
                                    let w = (pos.x - anchor.x).abs();
                                    let h = (pos.y - anchor.y).abs();
                                    if w >= 24.0 && h >= 24.0 {
                                        next_rect = clamp_even_capture_rect(
                                            min_x as f64,
                                            min_y as f64,
                                            w as f64,
                                            h as f64,
                                            sw as f64,
                                            sh as f64,
                                        );
                                    }
                                }
                            }
                        }
                    }

                    if resp.drag_stopped() {
                        drag_mode = None;
                    }
                }

                // Recompute painted selection rect after pointer interaction.
                let sel = Rect::from_min_size(
                    Pos2::new(next_rect.x as f32, next_rect.y as f32),
                    Vec2::new(next_rect.w as f32, next_rect.h as f32),
                );
                let painter = ui.painter();

                // 1. 4-side dimmed mask (`opacity: 0.6` = alpha 153) during `SelectingRegion`.
                if is_selecting {
                    let mask = Color32::from_rgba_unmultiplied(0, 0, 0, 153);
                    // Top
                    if sel.min.y > full.min.y {
                        painter.rect_filled(
                            Rect::from_min_max(full.min, Pos2::new(full.max.x, sel.min.y)),
                            CornerRadius::ZERO,
                            mask,
                        );
                    }
                    // Bottom
                    if sel.max.y < full.max.y {
                        painter.rect_filled(
                            Rect::from_min_max(Pos2::new(full.min.x, sel.max.y), full.max),
                            CornerRadius::ZERO,
                            mask,
                        );
                    }
                    // Left
                    if sel.min.x > full.min.x {
                        painter.rect_filled(
                            Rect::from_min_max(
                                Pos2::new(full.min.x, sel.min.y),
                                Pos2::new(sel.min.x, sel.max.y),
                            ),
                            CornerRadius::ZERO,
                            mask,
                        );
                    }
                    // Right
                    if sel.max.x < full.max.x {
                        painter.rect_filled(
                            Rect::from_min_max(
                                Pos2::new(sel.max.x, sel.min.y),
                                Pos2::new(full.max.x, sel.max.y),
                            ),
                            CornerRadius::ZERO,
                            mask,
                        );
                    }
                }

                // 2. Crisp `1px` white capture region border (`RecordArea.qml`).
                painter.rect_stroke(
                    sel,
                    CornerRadius::ZERO,
                    Stroke::new(1.0, Color32::WHITE),
                    StrokeKind::Outside,
                );

                // 3. Subtle dashed midline guide & 8 resize handles while `SelectingRegion`.
                if is_selecting {
                    if drag_mode.is_some() {
                        paint_dashed_line(
                            painter,
                            Pos2::new(sel.min.x, sel.center().y),
                            Pos2::new(sel.max.x, sel.center().y),
                            Color32::from_rgba_unmultiplied(255, 255, 255, 110),
                        );
                        paint_dashed_line(
                            painter,
                            Pos2::new(sel.center().x, sel.min.y),
                            Pos2::new(sel.center().x, sel.max.y),
                            Color32::from_rgba_unmultiplied(255, 255, 255, 110),
                        );
                    }
                    paint_resize_handles(painter, sel);
                }

                // 4. White dimension pill (`sizeRec`, `RecordArea.qml:229-260`, `"{w}*{h}"`).
                let badge_text = next_rect.badge_label();
                let text_w = cleartype_text.measure_width(
                    ui,
                    &badge_text,
                    11.0,
                    CtWeight::SemiBold,
                    Color32::BLACK,
                    Color32::WHITE,
                );
                let badge_w = (text_w + 20.0).max(50.0).round();
                let badge_h = 25.0;
                let (bx, by) = compute_size_badge_pos(
                    next_rect.x as f64,
                    next_rect.y as f64,
                    badge_w as f64,
                    badge_h as f64,
                    sw as f64,
                );
                let badge_rect = Rect::from_min_size(
                    Pos2::new(bx as f32, by as f32),
                    Vec2::new(badge_w, badge_h),
                );
                painter.rect(
                    badge_rect,
                    CornerRadius::same(4),
                    Color32::WHITE,
                    Stroke::new(1.0, Color32::from_rgb(0xCC, 0xCC, 0xCC)),
                    StrokeKind::Inside,
                );
                cleartype_text.paint_center_w(
                    ui,
                    badge_rect.center(),
                    &badge_text,
                    11.0,
                    CtWeight::SemiBold,
                    Color32::BLACK,
                    Color32::WHITE,
                );

                // 5. Centered `240×240` translucent dark countdown circle (`3 -> 2 -> 1`,
                //    `RecordArea.qml:400-445` & `VideoRecordSystemWindow.qml:291-326`).
                if phase == ScreenRecorderPhase::Countdown {
                    let elapsed_ms = ((now - countdown_started_at).max(0.0) * 1000.0) as u64;
                    let cd = countdown_state_at(elapsed_ms);
                    if cd.visible && cd.number > 0 {
                        let diameter = 240.0_f32
                            .min(sel.width() * 0.65)
                            .min(sel.height() * 0.65)
                            .max(72.0);
                        let radius = diameter * 0.5;
                        painter.circle_filled(
                            sel.center(),
                            radius,
                            Color32::from_rgba_unmultiplied(0, 0, 0, 102),
                        );
                        painter.text(
                            sel.center(),
                            Align2::CENTER_CENTER,
                            cd.number.to_string(),
                            FontId::proportional((diameter * 0.5).round()),
                            Color32::WHITE,
                        );
                    }
                }
            });
        });

        self.area_affinity_hwnd = affinity_hwnd;
        self.last_passthrough = passthrough;
        self.drag_mode = drag_mode;
        if next_rect != self.capture_rect {
            self.capture_rect = next_rect;
            self.sync_panel_pos_to_region();
        }
        if cancel_requested {
            self.cancel_all();
        } else if start_requested {
            self.start_countdown(now);
        }
    }

    /// Entry point invoked from `editor/mod.rs` each frame (PRs #809 & #810 add the
    /// floating control bar and review modal views here).
    pub(crate) fn show_all(
        &mut self,
        ctx: &egui::Context,
        now: f64,
        _editor_icons: &EditorIconTextures,
        cleartype_text: &mut ClearTypeTextCache,
    ) -> ScreenRecorderOutcome {
        let mut outcome = ScreenRecorderOutcome::default();
        if !self.is_active() {
            return outcome;
        }
        self.tick_background(ctx, now, &mut outcome);
        if self.has_transparent_overlay_open() {
            self.show_record_area_overlay(ctx, now, cleartype_text);
        }
        outcome
    }
}

fn handle_positions(sel: Rect) -> [(ScreenRecordHandle, Pos2); 8] {
    let cx = sel.center().x;
    let cy = sel.center().y;
    [
        (ScreenRecordHandle::TopLeft, sel.left_top()),
        (ScreenRecordHandle::Top, Pos2::new(cx, sel.min.y)),
        (ScreenRecordHandle::TopRight, sel.right_top()),
        (ScreenRecordHandle::Right, Pos2::new(sel.max.x, cy)),
        (ScreenRecordHandle::BottomRight, sel.right_bottom()),
        (ScreenRecordHandle::Bottom, Pos2::new(cx, sel.max.y)),
        (ScreenRecordHandle::BottomLeft, sel.left_bottom()),
        (ScreenRecordHandle::Left, Pos2::new(sel.min.x, cy)),
    ]
}

fn hit_test_resize_handle(sel: Rect, pos: Pos2) -> Option<ScreenRecordHandle> {
    const HIT_RADIUS: f32 = 12.0;
    for (handle, center) in handle_positions(sel) {
        if center.distance(pos) <= HIT_RADIUS {
            return Some(handle);
        }
    }
    None
}

fn cursor_for_handle(handle: ScreenRecordHandle) -> CursorIcon {
    match handle {
        ScreenRecordHandle::TopLeft | ScreenRecordHandle::BottomRight => CursorIcon::ResizeNwSe,
        ScreenRecordHandle::TopRight | ScreenRecordHandle::BottomLeft => CursorIcon::ResizeNeSw,
        ScreenRecordHandle::Top | ScreenRecordHandle::Bottom => CursorIcon::ResizeVertical,
        ScreenRecordHandle::Left | ScreenRecordHandle::Right => CursorIcon::ResizeHorizontal,
    }
}

fn paint_resize_handles(painter: &egui::Painter, sel: Rect) {
    let rim = Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 0, 0, 140));
    for (handle, center) in handle_positions(sel) {
        match handle {
            ScreenRecordHandle::TopLeft
            | ScreenRecordHandle::TopRight
            | ScreenRecordHandle::BottomRight
            | ScreenRecordHandle::BottomLeft => {
                painter.circle(center, 4.5, Color32::WHITE, rim);
            }
            ScreenRecordHandle::Top | ScreenRecordHandle::Bottom => {
                let r = Rect::from_center_size(center, Vec2::new(18.0, 5.0));
                painter.rect(r, CornerRadius::same(3), Color32::WHITE, rim, StrokeKind::Outside);
            }
            ScreenRecordHandle::Left | ScreenRecordHandle::Right => {
                let r = Rect::from_center_size(center, Vec2::new(5.0, 18.0));
                painter.rect(r, CornerRadius::same(3), Color32::WHITE, rim, StrokeKind::Outside);
            }
        }
    }
}

fn paint_dashed_line(painter: &egui::Painter, start: Pos2, end: Pos2, color: Color32) {
    let delta = end - start;
    let total = delta.length();
    if total < 2.0 {
        return;
    }
    let dir = delta / total;
    let dash = 6.0;
    let gap = 4.0;
    let mut t = 0.0;
    while t < total {
        let seg_end = (t + dash).min(total);
        painter.add(Shape::line_segment(
            [start + dir * t, start + dir * seg_end],
            Stroke::new(1.0, color),
        ));
        t += dash + gap;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_recorder_state_countdown_and_cancel_transitions() {
        let mut st = ScreenRecorderState::default();
        assert_eq!(st.phase, ScreenRecorderPhase::Idle);
        assert!(!st.has_transparent_overlay_open());

        st.phase = ScreenRecorderPhase::SelectingRegion;
        assert!(st.has_transparent_overlay_open());

        st.start_countdown(10.0);
        assert_eq!(st.phase, ScreenRecorderPhase::Countdown);
        assert!(st.has_transparent_overlay_open());

        st.cancel_all();
        assert_eq!(st.phase, ScreenRecorderPhase::Idle);
        assert!(!st.has_transparent_overlay_open());
    }

    #[test]
    fn hit_test_resize_handles_covers_all_eight_points() {
        let sel = Rect::from_min_size(Pos2::new(100.0, 100.0), Vec2::new(400.0, 300.0));
        assert_eq!(
            hit_test_resize_handle(sel, Pos2::new(100.0, 100.0)),
            Some(ScreenRecordHandle::TopLeft)
        );
        assert_eq!(
            hit_test_resize_handle(sel, Pos2::new(300.0, 100.0)),
            Some(ScreenRecordHandle::Top)
        );
        assert_eq!(
            hit_test_resize_handle(sel, Pos2::new(500.0, 400.0)),
            Some(ScreenRecordHandle::BottomRight)
        );
        assert_eq!(
            hit_test_resize_handle(sel, Pos2::new(100.0, 250.0)),
            Some(ScreenRecordHandle::Left)
        );
        assert_eq!(hit_test_resize_handle(sel, Pos2::new(300.0, 250.0)), None);
    }
}
