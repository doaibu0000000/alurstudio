//! CapCut Desktop 10.2.0.4372-matched built-in Screen Recorder UI & state machine:
//! - Full-desktop transparent region-selection overlay (`RecordArea.qml`)
//! - Centered `240×240` `3 -> 2 -> 1` countdown circle (`VideoRecordSystemWindow.qml`)
//! - Floating always-on-top draggable control bar (`VideoRecordPanel.qml`) with live WinMM
//!   microphone level meter and CapCut `Camera` (`Recording mode`) / `Microphone` popup menus
//! - Floating `HeadFrameWindow.qml` webcam PiP overlay with Circle/Rectangle shape switcher,
//!   4-corner square resize handles, and Close button
//! - `Screen recording` playback, filmstrip trim, `Download`, `Edit more`, and dynamic 4-bucket
//!   `Recommended tools for your recording` modal (`RecordPlaybackWindow.qml`).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver};

use eframe::egui::{
    self, Align2, Color32, ColorImage, CornerRadius, CursorIcon, FontId, Margin, Pos2, Rect, Sense,
    Shape, Stroke, StrokeKind, TextureHandle, TextureOptions, Vec2, ViewportBuilder,
    ViewportCommand, ViewportId,
};
use media::RgbaFrame;
use timeline::{
    CountdownPhase, HeadFrameShape, SCREEN_RECORD_CAMERA_LABEL, SCREEN_RECORD_CAMERA_OFF_TIP,
    SCREEN_RECORD_MAX_DURATION_LABEL, SCREEN_RECORD_MAX_DURATION_SECS, SCREEN_RECORD_MIC_LABEL,
    SCREEN_RECORD_MIC_OFF_TIP, SCREEN_RECORD_MODE_HEADER, SCREEN_RECORD_MODE_SEPARATE,
    SCREEN_RECORD_MODE_SINGLE, SCREEN_RECORD_PAUSE_BTN, SCREEN_RECORD_RESUME_BTN,
    SCREEN_RECORD_START_BTN, SCREEN_RECORD_STOP_BTN, ScreenRecordCameraMode, ScreenRecordHandle,
    ScreenRecordRecommendedTool, ScreenRecordRect, SelectionGestureKind,
    VE_BOX_FRAME_DOT_LENGTH_PX, VE_BOX_FRAME_DOT_WIDTH_PX, VeBoxFrameSpec, box_frame_handle_spec,
    clamp_even_capture_rect, clamp_head_frame_rect, classify_selection_gesture,
    compute_record_panel_pos, compute_size_badge_pos, countdown_state_at, default_head_frame_rect,
    format_record_elapsed, hit_test_desktop_window, move_capture_rect, record_panel_width,
    resize_capture_rect,
};

use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::editor_icons::EditorIconTextures;
use crate::media_playback::VideoPlaybackEngine;
use crate::screen_recorder_engine::{
    CompletedRecording, DshowDeviceInventory, MicLevelMonitor, ScreenCaptureOptions,
    ScreenCaptureSession, WebcamFrameSink, WebcamPreviewStream, WindowRegionShape,
    apply_window_region_by_title, capture_primary_desktop_rgba,
    configure_overlay_window_no_transitions, current_cursor_pos_logical, enumerate_dshow_devices,
    enumerate_visible_desktop_windows, primary_screen_size_logical, set_window_capture_exclusion,
    set_window_owner_above,
};

pub(crate) const RECORD_AREA_VIEWPORT_TITLE: &str = "AlurStudio Record Area";
pub(crate) const RECORD_PANEL_VIEWPORT_TITLE: &str = "AlurStudio Record Panel";
pub(crate) const RECORD_HEAD_FRAME_VIEWPORT_TITLE: &str = "AlurStudio Head Frame";
pub(crate) const RECORD_REVIEW_VIEWPORT_TITLE: &str = "Screen recording";

/// Action emitted back to the Editor workspace when the user finishes in `RecordPlaybackWindow`.
#[derive(Debug, Clone)]
pub(crate) struct ScreenRecordEditAction {
    pub path: PathBuf,
    pub duration_secs: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f32,
    /// Optional separate camera MP4 recorded in `SeparateTracks` mode.
    pub camera_path: Option<PathBuf>,
    /// Normalized `[x_norm, y_norm, w_norm, h_norm]` placement inside the capture rect.
    pub camera_rect_norm: Option<[f32; 4]>,
    /// True when `HeadFrameShape::Circle` was selected during recording.
    pub camera_is_circle: bool,
    /// Optional CapCut 10.2 `Recommended tools for your recording` card clicked by the user.
    pub recommended_tool: Option<ScreenRecordRecommendedTool>,
}

/// Per-frame side effects emitted by the Screen Recorder UI back to `editor/mod.rs`.
#[derive(Debug, Default)]
pub(crate) struct ScreenRecorderOutcome {
    pub toast: Option<String>,
    pub edit_action: Option<ScreenRecordEditAction>,
}

/// Active drag interaction inside `RecordArea.qml`.
#[derive(Debug, Clone, Copy)]
pub(crate) enum AreaDragMode {
    HoverPress {
        anchor: Pos2,
        current: Pos2,
        is_marquee: bool,
    },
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
        initial_rect: ScreenRecordRect,
    },
}

/// Current stage of CapCut's Screen Recorder workflow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScreenRecorderPhase {
    Idle,
    /// CapCut `RecordArea.qml:109-201`: live desktop window hover detection (`1px` cyan border,
    /// 60% outside mask, NO handles, NO `{w}*{h}` badge, NO floating control bar until clicked/dragged).
    HoverWindow,
    /// CapCut `RecordArea.qml:405-460`: locked `VEBoxFrame` selection with `16×16` corners,
    /// `48×16` side pills, `[1, 4]` dotted crosshair, `{w}*{h}` badge, and floating `VideoRecordPanel`.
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

/// Active drag interaction inside `HeadFrameWindow.qml`.
#[derive(Debug, Clone, Copy)]
enum HeadFrameDragMode {
    Move {
        anchor_global: Pos2,
        initial_rect: ScreenRecordRect,
    },
    Resize {
        corner: HeadFrameCorner,
        anchor_global: Pos2,
        initial_rect: ScreenRecordRect,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HeadFrameCorner {
    TopLeft,
    TopRight,
    BottomRight,
    BottomLeft,
}

/// Payload emitted when background trimming completes for `Edit more` / recommended tool cards.
pub(crate) type ReviewEditMoreResult =
    Result<(PathBuf, Option<PathBuf>, Option<ScreenRecordRecommendedTool>), String>;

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
    pub edit_more_rx: Option<Receiver<ReviewEditMoreResult>>,
    pub busy_label: Option<String>,
    pub dwm_hwnd: isize,
    pub viewport_revealed: bool,
    pub playback: Option<VideoPlaybackEngine>,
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
            viewport_revealed: false,
            playback: None,
        }
    }

    pub(crate) fn stop_audio_playback(&mut self) {
        if let Some(mut engine) = self.playback.take() {
            engine.stop_nonblocking();
        }
    }
}

impl Drop for ReviewModalState {
    fn drop(&mut self) {
        self.stop_audio_playback();
    }
}

/// Complete state of AlurStudio's built-in Screen Recorder.
pub(crate) struct ScreenRecorderState {
    pub phase: ScreenRecorderPhase,
    pub capture_rect: ScreenRecordRect,
    /// Live top-most desktop window rect under pointer during `HoverWindow` (`windowHoveredShowBox`).
    pub hovered_window_rect: ScreenRecordRect,
    /// Top-to-bottom Z-ordered visible desktop windows cached for fast hover hit-testing.
    pub desktop_windows: Vec<ScreenRecordRect>,
    last_windows_refresh_at: f64,
    pub screen_size_logical: (f32, f32),
    pub panel_pos: Pos2,
    pub panel_drag_moved: bool,
    pub camera_enabled: bool,
    pub mic_enabled: bool,
    pub selected_camera: Option<String>,
    pub selected_mic: Option<String>,
    pub camera_mode: ScreenRecordCameraMode,
    pub head_frame_shape: HeadFrameShape,
    pub head_frame_rect: ScreenRecordRect,
    pub mic_level: f32,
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
    head_frame_drag: Option<HeadFrameDragMode>,
    area_affinity_state: (isize, bool),
    panel_affinity_state: (isize, bool),
    head_frame_affinity_state: (isize, bool),
    panel_owner_bound: (isize, isize),
    head_frame_owner_bound: (isize, isize),
    area_transitions_hwnd: isize,
    panel_transitions_hwnd: isize,
    head_frame_transitions_hwnd: isize,
    pub(crate) area_viewport_revealed: bool,
    pub(crate) panel_viewport_revealed: bool,
    pub(crate) head_frame_viewport_revealed: bool,
    last_passthrough: bool,
    /// CapCut 10.2 `RecordArea.qml:85-92` `staticImage` desktop snapshot captured right before
    /// `RecordArea` opens (and refreshed before `Countdown`) so an opaque OpenGL swapchain shows
    /// the real crisp bright/dimmed desktop instead of solid black.
    static_desktop_frame: Option<RgbaFrame>,
    static_desktop_texture: Option<TextureHandle>,
    /// Cached Win32 `SetWindowRgn` states so steady frames perform zero redundant GDI calls.
    area_rgn_cache: Option<(isize, WindowRegionShape)>,
    panel_rgn_cache: Option<(isize, WindowRegionShape)>,
    head_frame_rgn_cache: Option<(isize, WindowRegionShape)>,
    /// Latest geometry-aligned hardware clipping shapes computed by `render_*` methods.
    pub(crate) desired_area_rgn: WindowRegionShape,
    pub(crate) desired_panel_rgn: WindowRegionShape,
    pub(crate) desired_head_frame_rgn: WindowRegionShape,
    webcam_sink: Arc<WebcamFrameSink>,
    webcam_preview: Option<WebcamPreviewStream>,
    webcam_texture: Option<TextureHandle>,
    webcam_texture_shape: Option<HeadFrameShape>,
    webcam_last_seq: u64,
    mic_meter: Option<MicLevelMonitor>,
    /// Shared live microphone mute/unmute toggle read by the active WASAPI capture mixer so
    /// clicking the mic button on `VideoRecordPanel` mid-recording takes effect immediately.
    live_mic_enabled: Arc<AtomicBool>,
    /// Shared live microphone VU level written by the active WASAPI capture mixer while recording.
    live_mic_level_bits: Arc<AtomicU32>,
}

impl Default for ScreenRecorderState {
    fn default() -> Self {
        let capture_rect = ScreenRecordRect::new(271, 121, 1268, 650);
        Self {
            phase: ScreenRecorderPhase::Idle,
            capture_rect,
            hovered_window_rect: capture_rect,
            desktop_windows: Vec::new(),
            last_windows_refresh_at: -10.0,
            screen_size_logical: (1920.0, 1080.0),
            panel_pos: Pos2::new(709.0, 787.0),
            panel_drag_moved: false,
            camera_enabled: false,
            mic_enabled: false,
            selected_camera: None,
            selected_mic: None,
            camera_mode: ScreenRecordCameraMode::SeparateTracks,
            head_frame_shape: HeadFrameShape::Circle,
            head_frame_rect: default_head_frame_rect(capture_rect)
                .unwrap_or_else(|| ScreenRecordRect::new(281, 521, 240, 240)),
            mic_level: 0.0,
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
            head_frame_drag: None,
            area_affinity_state: (0, false),
            panel_affinity_state: (0, false),
            head_frame_affinity_state: (0, false),
            panel_owner_bound: (0, 0),
            head_frame_owner_bound: (0, 0),
            area_transitions_hwnd: 0,
            panel_transitions_hwnd: 0,
            head_frame_transitions_hwnd: 0,
            area_viewport_revealed: false,
            panel_viewport_revealed: false,
            head_frame_viewport_revealed: false,
            last_passthrough: false,
            static_desktop_frame: None,
            static_desktop_texture: None,
            area_rgn_cache: None,
            panel_rgn_cache: None,
            head_frame_rgn_cache: None,
            desired_area_rgn: WindowRegionShape::FullRect,
            desired_panel_rgn: WindowRegionShape::FullRect,
            desired_head_frame_rgn: WindowRegionShape::FullRect,
            webcam_sink: Arc::new(WebcamFrameSink::new()),
            webcam_preview: None,
            webcam_texture: None,
            webcam_texture_shape: None,
            webcam_last_seq: 0,
            mic_meter: None,
            live_mic_enabled: Arc::new(AtomicBool::new(false)),
            live_mic_level_bits: Arc::new(AtomicU32::new(0.0_f32.to_bits())),
        }
    }
}

impl ScreenRecorderState {
    /// Returns true while any transparent Screen Recorder desktop viewport is open so
    /// `eframe::App::clear_color` returns `[0, 0, 0, 0]` for crisp per-pixel alpha transparency.
    pub(crate) fn has_transparent_overlay_open(&self) -> bool {
        matches!(
            self.phase,
            ScreenRecorderPhase::HoverWindow
                | ScreenRecorderPhase::SelectingRegion
                | ScreenRecorderPhase::Countdown
                | ScreenRecorderPhase::Recording
                | ScreenRecorderPhase::Paused
        )
    }

    /// Returns true if the Screen Recorder is in any non-idle stage.
    pub(crate) fn is_active(&self) -> bool {
        self.phase != ScreenRecorderPhase::Idle
    }

    /// Returns true ONLY while the Screen Recorder owns modal input over the Editor
    /// (`HoverWindow`, `SelectingRegion`, `Finalizing`, or CapCut's `Qt.ApplicationModal`
    /// `RecordPlaybackWindow.qml`).
    ///
    /// Matches CapCut 10.2 `RecordArea.qml:24-31` & `VideoRecordSystemWindow.qml:206`:
    /// once `recordStatus !== VideoRecordViewModel.Init` (`Countdown`, `Recording`, `Paused`),
    /// `RecordArea` sets `Qt.WindowTransparentForInput` so the Editor stays 100% interactive
    /// (Media drag-to-timeline, hover `+`, preview scrub, Timeline clip drag/trim, and shortcuts).
    pub(crate) fn blocks_editor_interaction(&self) -> bool {
        matches!(
            self.phase,
            ScreenRecorderPhase::HoverWindow
                | ScreenRecorderPhase::SelectingRegion
                | ScreenRecorderPhase::Finalizing
                | ScreenRecorderPhase::ReviewModal
        )
    }

    /// Opens CapCut 10.0's `RecordArea.qml` in `HoverWindow` mode: enumerates visible desktop
    /// windows in Z-order and highlights whichever window sits under the mouse cursor with a
    /// crisp `1px` cyan `#00CAE0` border (keeping `VideoRecordPanel` hidden until clicked/dragged).
    pub(crate) fn open_region_selector(&mut self, ctx: &egui::Context) {
        if self.phase != ScreenRecorderPhase::Idle {
            return;
        }
        // Capture full-desktop `staticImage` (`RecordArea.qml:85-92`) BEFORE opening `RecordArea`
        // and pre-register its texture immediately so Frame 0 swaps instantaneously while hidden.
        self.static_desktop_frame = None;
        self.static_desktop_texture = capture_primary_desktop_rgba().map(|frame| {
            let img = ColorImage::from_rgba_unmultiplied(
                [frame.width as usize, frame.height as usize],
                &frame.rgba,
            );
            ctx.load_texture("screen_rec_static_desktop", img, TextureOptions::LINEAR)
        });
        self.area_rgn_cache = None;
        self.panel_rgn_cache = None;
        self.head_frame_rgn_cache = None;
        self.desired_area_rgn = WindowRegionShape::FullRect;

        let ppp = ctx.pixels_per_point().clamp(0.5, 4.0);
        let (sw, sh) = primary_screen_size_logical(ppp);
        self.screen_size_logical = (sw, sh);

        self.desktop_windows = enumerate_visible_desktop_windows(
            ppp,
            &[
                RECORD_AREA_VIEWPORT_TITLE,
                RECORD_PANEL_VIEWPORT_TITLE,
                RECORD_HEAD_FRAME_VIEWPORT_TITLE,
            ],
        );
        self.last_windows_refresh_at = ctx.input(|i| i.time);

        let fallback_rect = ctx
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
            .unwrap_or_else(|| clamp_even_capture_rect(0.0, 0.0, sw as f64, sh as f64, sw as f64, sh as f64));

        let initial_hover = current_cursor_pos_logical(ppp)
            .map(|(cx, cy)| {
                hit_test_desktop_window(&self.desktop_windows, cx as f64, cy as f64, sw as f64, sh as f64)
            })
            .unwrap_or(fallback_rect);

        self.hovered_window_rect = initial_hover;
        self.capture_rect = initial_hover;
        self.head_frame_rect = default_head_frame_rect(initial_hover)
            .unwrap_or_else(|| ScreenRecordRect::new(initial_hover.x + 10, initial_hover.y + 10, 100, 100));
        self.panel_drag_moved = false;
        self.sync_panel_pos_to_region();
        self.phase = ScreenRecorderPhase::HoverWindow;
        self.device_popup = PanelDevicePopup::None;
        self.recorded_elapsed_secs = 0.0;
        self.last_error = None;
        self.drag_mode = None;
        self.head_frame_drag = None;
        self.area_affinity_state = (0, false);
        self.panel_affinity_state = (0, false);
        self.head_frame_affinity_state = (0, false);
        self.panel_owner_bound = (0, 0);
        self.head_frame_owner_bound = (0, 0);
        self.area_transitions_hwnd = 0;
        self.panel_transitions_hwnd = 0;
        self.head_frame_transitions_hwnd = 0;
        self.area_viewport_revealed = false;
        self.panel_viewport_revealed = false;
        self.head_frame_viewport_revealed = false;
        self.last_passthrough = false;
        self.mic_level = 0.0;
        self.webcam_sink.reset();
        self.webcam_texture = None;
        self.webcam_last_seq = 0;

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

    /// Updates `hovered_window_rect` from the cached Z-order desktop window list at `pos`.
    pub(crate) fn update_hover_window_at(&mut self, pos: Pos2) {
        let (sw, sh) = self.screen_size_logical;
        self.hovered_window_rect = hit_test_desktop_window(
            &self.desktop_windows,
            pos.x as f64,
            pos.y as f64,
            sw as f64,
            sh as f64,
        );
    }

    /// Locks a hovered or drawn rect into `SelectingRegion` and positions `VideoRecordPanel`.
    pub(crate) fn lock_selection_rect(&mut self, rect: ScreenRecordRect) {
        let (sw, sh) = self.screen_size_logical;
        self.capture_rect = clamp_even_capture_rect(
            rect.x as f64,
            rect.y as f64,
            rect.w as f64,
            rect.h as f64,
            sw as f64,
            sh as f64,
        );
        self.head_frame_rect = default_head_frame_rect(self.capture_rect).unwrap_or_else(|| {
            ScreenRecordRect::new(self.capture_rect.x + 10, self.capture_rect.y + 10, 100, 100)
        });
        self.clamp_head_frame_to_capture();
        self.phase = ScreenRecorderPhase::SelectingRegion;
        self.drag_mode = None;
        self.panel_drag_moved = false;
        self.sync_panel_pos_to_region();
    }

    /// Clamps `head_frame_rect` strictly inside `capture_rect` (`10px` inset, matching CapCut 10.2
    /// `VideoRecordSystemWindow.qml:244-290`), automatically disabling camera if the capture box
    /// shrinks below `120×120`.
    pub(crate) fn clamp_head_frame_to_capture(&mut self) {
        if let Some(clamped) = clamp_head_frame_rect(self.head_frame_rect, self.capture_rect, false) {
            self.head_frame_rect = clamped;
        } else {
            self.camera_enabled = false;
        }
    }

    /// Returns `true` when CapCut 10.2's floating `HeadFrameWindow.qml` webcam PiP should render.
    pub(crate) fn is_head_frame_visible(&self) -> bool {
        self.camera_enabled
            && matches!(
                self.phase,
                ScreenRecorderPhase::SelectingRegion
                    | ScreenRecorderPhase::Countdown
                    | ScreenRecorderPhase::Recording
                    | ScreenRecorderPhase::Paused
            )
    }

    /// Keeps live WinMM `MicLevelMonitor` and pre-recording `WebcamPreviewStream` synchronized
    /// with UI toggles and recording lifecycle without ever double-opening hardware.
    pub(crate) fn sync_live_device_monitors(&mut self, ctx: &egui::Context) {
        self.live_mic_enabled
            .store(self.mic_enabled, Ordering::Release);

        // During live `Recording`, the active WASAPI audio mixer owns microphone capture and
        // publishes its live VU level into `live_mic_level_bits` directly (zero duplicate handles).
        if self.phase == ScreenRecorderPhase::Recording {
            self.mic_meter = None;
            self.mic_level = if self.mic_enabled {
                f32::from_bits(self.live_mic_level_bits.load(Ordering::Relaxed)).clamp(0.0, 1.0)
            } else {
                0.0
            };
        } else {
            let wants_mic_meter = self.mic_enabled
                && matches!(
                    self.phase,
                    ScreenRecorderPhase::SelectingRegion
                        | ScreenRecorderPhase::Countdown
                        | ScreenRecorderPhase::Paused
                );
            if wants_mic_meter {
                let need_restart = match &self.mic_meter {
                    Some(m) => m.device_name() != self.selected_mic.as_deref(),
                    None => true,
                };
                if need_restart {
                    self.mic_meter = None;
                    self.mic_meter = Some(MicLevelMonitor::start(
                        self.selected_mic.clone(),
                        Some(ctx.clone()),
                    ));
                }
                if let Some(ref meter) = self.mic_meter {
                    self.mic_level = meter.current_level();
                }
            } else {
                self.mic_meter = None;
                self.mic_level = 0.0;
            }
        }

        let wants_preview_stream = self.camera_enabled
            && matches!(
                self.phase,
                ScreenRecorderPhase::SelectingRegion
                    | ScreenRecorderPhase::Countdown
                    | ScreenRecorderPhase::Paused
            )
            && self
                .selected_camera
                .as_deref()
                .is_some_and(|c| !c.trim().is_empty());

        if wants_preview_stream {
            let target_cam = self.selected_camera.clone().unwrap_or_default();
            let need_restart = match &self.webcam_preview {
                Some(p) => p.camera_name() != target_cam.as_str(),
                None => true,
            };
            if need_restart {
                self.webcam_preview = None;
                self.webcam_sink.reset();
                self.webcam_texture = None;
                self.webcam_last_seq = 0;
                self.webcam_preview = WebcamPreviewStream::start(
                    target_cam,
                    Arc::clone(&self.webcam_sink),
                    Some(ctx.clone()),
                );
            }
        } else if !self.camera_enabled
            || matches!(
                self.phase,
                ScreenRecorderPhase::Idle
                    | ScreenRecorderPhase::HoverWindow
                    | ScreenRecorderPhase::Finalizing
                    | ScreenRecorderPhase::ReviewModal
            )
        {
            self.webcam_preview = None;
            self.webcam_sink.reset();
            self.webcam_texture = None;
            self.webcam_last_seq = 0;
        }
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

    /// Exact CapCut `VideoRecordPanel.qml:82` width (`350px` Init / `429px` Recording).
    pub(crate) fn current_panel_width(&self) -> f32 {
        record_panel_width(matches!(
            self.phase,
            ScreenRecorderPhase::Recording | ScreenRecorderPhase::Paused
        ))
    }

    /// Returns true when the floating `VideoRecordPanel.qml` control bar should be visible.
    /// Hidden during `HoverWindow`, during active box drag/resize (`adjustingArea(true)`),
    /// and during the 3-2-1 countdown (`VideoRecordSystemWindow.qml:185-188, 295`).
    pub(crate) fn is_control_panel_visible(&self) -> bool {
        match self.phase {
            ScreenRecorderPhase::SelectingRegion => self.drag_mode.is_none(),
            ScreenRecorderPhase::Recording | ScreenRecorderPhase::Paused => true,
            _ => false,
        }
    }

    /// Starts the `3 -> 2 -> 1` countdown matching `VideoRecordSystemWindow.qml:291-326`.
    /// Retains the clean unmasked desktop `static_desktop_texture` captured before `RecordArea`
    /// opened so the `240×240` translucent countdown circle shows crisp desktop pixels behind `3/2/1`.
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
    pub(crate) fn begin_live_capture(&mut self, ctx: &egui::Context, now: f64, ppp: f32) {
        // Release DirectShow camera & WinMM preview meter BEFORE capture opens hardware.
        self.webcam_preview = None;
        self.mic_meter = None;
        self.live_mic_enabled
            .store(self.mic_enabled, Ordering::Release);
        self.live_mic_level_bits
            .store(0.0_f32.to_bits(), Ordering::Relaxed);

        let mic_device = self
            .selected_mic
            .clone()
            .or_else(|| self.devices.microphones.first().cloned());
        let camera_device = if self.camera_enabled {
            self.selected_camera.clone()
        } else {
            None
        };
        let options = ScreenCaptureOptions {
            mic_device,
            mic_enabled_live: Some(Arc::clone(&self.live_mic_enabled)),
            mic_level_bits: Some(Arc::clone(&self.live_mic_level_bits)),
            camera_device: camera_device.clone(),
            camera_mode: self.camera_mode,
            head_frame_rect: Some(self.head_frame_rect),
            head_frame_shape: self.head_frame_shape,
        };
        let preview_sink = if camera_device.is_some() {
            Some(Arc::clone(&self.webcam_sink))
        } else {
            None
        };
        match ScreenCaptureSession::start_with_options(
            self.capture_rect,
            ppp,
            options,
            preview_sink,
            Some(ctx.clone()),
        ) {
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
        // Release preview camera stream before resuming capture FFmpeg.
        self.webcam_preview = None;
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
        self.webcam_preview = None;
        self.mic_meter = None;
        self.mic_level = 0.0;
        self.static_desktop_frame = None;
        self.static_desktop_texture = None;
        self.area_rgn_cache = None;
        self.panel_rgn_cache = None;
        self.head_frame_rgn_cache = None;
        self.area_transitions_hwnd = 0;
        self.panel_transitions_hwnd = 0;
        self.head_frame_transitions_hwnd = 0;
        self.area_viewport_revealed = false;
        self.panel_viewport_revealed = false;
        self.head_frame_viewport_revealed = false;
        self.desired_area_rgn = WindowRegionShape::FullRect;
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
        self.webcam_preview = None;
        self.mic_meter = None;
        self.mic_level = 0.0;
        self.webcam_sink.reset();
        self.webcam_texture = None;
        self.webcam_last_seq = 0;
        self.finalize_rx = None;
        self.review = None;
        self.drag_mode = None;
        self.head_frame_drag = None;
        self.device_popup = PanelDevicePopup::None;
        self.phase = ScreenRecorderPhase::Idle;
        self.area_affinity_state = (0, false);
        self.panel_affinity_state = (0, false);
        self.head_frame_affinity_state = (0, false);
        self.panel_owner_bound = (0, 0);
        self.head_frame_owner_bound = (0, 0);
        self.area_transitions_hwnd = 0;
        self.panel_transitions_hwnd = 0;
        self.head_frame_transitions_hwnd = 0;
        self.area_viewport_revealed = false;
        self.panel_viewport_revealed = false;
        self.head_frame_viewport_revealed = false;
        self.last_passthrough = false;
        self.static_desktop_frame = None;
        self.static_desktop_texture = None;
        self.area_rgn_cache = None;
        self.panel_rgn_cache = None;
        self.head_frame_rgn_cache = None;
        self.desired_area_rgn = WindowRegionShape::FullRect;
        self.desired_panel_rgn = WindowRegionShape::FullRect;
        self.desired_head_frame_rgn = WindowRegionShape::FullRect;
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
                self.begin_live_capture(ctx, now, ppp);
                if let Some(err) = self.last_error.take() {
                    outcome.toast = Some(err);
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(33));
            }
        }

        self.sync_live_device_monitors(ctx);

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

    /// Renders CapCut 10.0 `RecordArea.qml` full-desktop hover window detector, locked
    /// `VEBoxFrame` selection, `3-2-1` countdown circle, and live passthrough capture frame.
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
        let interactive = matches!(
            self.phase,
            ScreenRecorderPhase::HoverWindow | ScreenRecorderPhase::SelectingRegion
        );
        let passthrough = !interactive;

        // Refresh Z-ordered desktop windows periodically during `HoverWindow` so newly raised/moved apps track live.
        if self.phase == ScreenRecorderPhase::HoverWindow && now - self.last_windows_refresh_at >= 0.25 {
            let ppp = ctx.pixels_per_point().clamp(0.5, 4.0);
            self.desktop_windows = enumerate_visible_desktop_windows(
                ppp,
                &[
                    RECORD_AREA_VIEWPORT_TITLE,
                    RECORD_PANEL_VIEWPORT_TITLE,
                    RECORD_HEAD_FRAME_VIEWPORT_TITLE,
                ],
            );
            self.last_windows_refresh_at = now;
        }

        let viewport_id = ViewportId::from_hash_of("alurstudio_screen_record_area");
        // Extend height by 1px past the monitor bottom (clipped back to exact `sw×sh` via
        // `SetWindowRgn`) so NVIDIA/AMD OpenGL ICDs never promote `(0,0,sw,sh)` to Exclusive
        // Fullscreen DirectFlip (`DXGI_ERROR_ACCESS_LOST 0x887A0026`), and start hidden on Frame 0
        // until `DWMWA_TRANSITIONS_FORCEDISABLED` is applied and Frame 0 finishes `swap_buffers()`.
        let builder = ViewportBuilder::default()
            .with_title(RECORD_AREA_VIEWPORT_TITLE)
            .with_position([0.0, 0.0])
            .with_inner_size([sw, sh + 1.0])
            .with_visible(self.area_viewport_revealed)
            .with_decorations(false)
            .with_has_shadow(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_taskbar(false)
            .with_resizable(false)
            .with_mouse_passthrough(passthrough);

        let exclude_from_capture = !interactive;
        let mut affinity_state = self.area_affinity_state;
        let mut transitions_hwnd = self.area_transitions_hwnd;
        let mut area_revealed = self.area_viewport_revealed;
        let mut area_rgn_cache = self.area_rgn_cache.take();
        let need_passthrough_cmd = self.last_passthrough != passthrough;
        let mut cancel_requested = false;

        ctx.show_viewport_immediate(viewport_id, builder, |vui, _class| {
            transitions_hwnd = configure_overlay_window_no_transitions(
                RECORD_AREA_VIEWPORT_TITLE,
                transitions_hwnd,
            );
            affinity_state = set_window_capture_exclusion(
                RECORD_AREA_VIEWPORT_TITLE,
                exclude_from_capture,
                affinity_state,
            );
            if need_passthrough_cmd {
                vui.send_viewport_cmd(ViewportCommand::MousePassthrough(passthrough));
            }
            if interactive
                && vui.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Enter))
            {
                cancel_requested = true;
            }

            let frame = egui::Frame::NONE
                .fill(Color32::TRANSPARENT)
                .stroke(Stroke::NONE)
                .inner_margin(Margin::ZERO);
            egui::CentralPanel::default().frame(frame).show(vui, |ui| {
                let full = ui.max_rect();
                ui.set_min_size(full.size());
                if self.render_record_area_canvas(ui, full, now, cleartype_text) {
                    cancel_requested = true;
                }
            });

            let rgn_hwnd = apply_window_region_by_title(
                RECORD_AREA_VIEWPORT_TITLE,
                &self.desired_area_rgn,
                &mut area_rgn_cache,
            );
            // Reveal ONLY after Frame 0 has disabled DWM transitions, clipped `SetWindowRgn`,
            // painted the desktop snapshot + masks, and completed `gl_surface.swap_buffers()`.
            if !area_revealed {
                vui.send_viewport_cmd(ViewportCommand::Visible(true));
                area_revealed = true;
            }
            if affinity_state.0 == 0 || rgn_hwnd == 0 || transitions_hwnd == 0 {
                vui.request_repaint();
            }
        });

        self.area_affinity_state = affinity_state;
        self.area_transitions_hwnd = transitions_hwnd;
        self.area_viewport_revealed = area_revealed;
        self.area_rgn_cache = area_rgn_cache;
        self.last_passthrough = passthrough;
        if cancel_requested {
            self.cancel_all();
        }
    }

    /// Renders `RecordArea.qml` + `VEBoxFrame.qml` inside `full`. Returns `true` if cancelled
    /// via right-click or `Escape`. Extracted so headless egui tests exercise the exact live code.
    pub(crate) fn render_record_area_canvas(
        &mut self,
        ui: &mut egui::Ui,
        full: Rect,
        now: f64,
        cleartype_text: &mut ClearTypeTextCache,
    ) -> bool {
        let (sw, sh) = self.screen_size_logical;
        let is_hover = self.phase == ScreenRecorderPhase::HoverWindow;
        let is_selecting = self.phase == ScreenRecorderPhase::SelectingRegion;
        let interactive = is_hover || is_selecting;
        let mut cancel_requested = false;

        if interactive {
            let resp = ui.interact(
                full,
                egui::Id::NULL.with("screen_rec_area_canvas"),
                Sense::click_and_drag(),
            );
            if resp.secondary_clicked()
                || ui.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Enter))
            {
                cancel_requested = true;
            }
            let pointer_pos = ui.input(|i| i.pointer.interact_pos().or(i.pointer.hover_pos()));

            if is_hover {
                // Exact CapCut 10.2 `RecordArea.qml:124` cursor: default `Qt.ArrowCursor` (`IDC_ARROW`).
                if let Some(pos) = pointer_pos {
                    if self.drag_mode.is_none() {
                        self.update_hover_window_at(pos);
                        ui.ctx().set_cursor_icon(CursorIcon::Default);
                    }
                }
                if ui.input(|i| i.pointer.primary_pressed()) {
                    if let Some(pos) = pointer_pos {
                        self.drag_mode = Some(AreaDragMode::HoverPress {
                            anchor: pos,
                            current: pos,
                            is_marquee: false,
                        });
                    }
                }
                if ui.input(|i| i.pointer.primary_down()) {
                    if let (
                        Some(AreaDragMode::HoverPress {
                            anchor,
                            ref mut current,
                            ref mut is_marquee,
                        }),
                        Some(pos),
                    ) = (self.drag_mode, pointer_pos)
                    {
                        *current = pos;
                        if classify_selection_gesture(
                            anchor.x as f64,
                            anchor.y as f64,
                            pos.x as f64,
                            pos.y as f64,
                        ) == SelectionGestureKind::Marquee
                        {
                            *is_marquee = true;
                            let min_x = anchor.x.min(pos.x);
                            let min_y = anchor.y.min(pos.y);
                            let w = (pos.x - anchor.x).abs();
                            let h = (pos.y - anchor.y).abs();
                            self.capture_rect = clamp_even_capture_rect(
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
                if ui.input(|i| i.pointer.primary_released()) {
                    if let Some(AreaDragMode::HoverPress {
                        anchor,
                        current,
                        is_marquee,
                    }) = self.drag_mode.take()
                    {
                        let end = pointer_pos.unwrap_or(current);
                        if !is_marquee
                            && classify_selection_gesture(
                                anchor.x as f64,
                                anchor.y as f64,
                                end.x as f64,
                                end.y as f64,
                            ) == SelectionGestureKind::Click
                        {
                            self.update_hover_window_at(end);
                            let target = self.hovered_window_rect;
                            self.lock_selection_rect(target);
                        } else {
                            let min_x = anchor.x.min(end.x);
                            let min_y = anchor.y.min(end.y);
                            let w = (end.x - anchor.x).abs();
                            let h = (end.y - anchor.y).abs();
                            let drawn = clamp_even_capture_rect(
                                min_x as f64,
                                min_y as f64,
                                w as f64,
                                h as f64,
                                sw as f64,
                                sh as f64,
                            );
                            self.lock_selection_rect(drawn);
                        }
                    }
                }
            } else if is_selecting {
                let sel = Rect::from_min_size(
                    Pos2::new(self.capture_rect.x as f32, self.capture_rect.y as f32),
                    Vec2::new(self.capture_rect.w as f32, self.capture_rect.h as f32),
                );
                let spec = box_frame_handle_spec(
                    self.capture_rect.w,
                    self.capture_rect.h,
                    matches!(self.drag_mode, Some(AreaDragMode::Marquee { .. })),
                    false,
                );
                // Exact CapCut 10.2 `VEBoxFrame.qml:20` (`showCursorShape: false`):
                // keeps `Qt.ArrowCursor` (`IDC_ARROW`) inside, on handles, and outside the box.
                if pointer_pos.is_some() {
                    ui.ctx().set_cursor_icon(CursorIcon::Default);
                }

                if resp.drag_started_by(egui::PointerButton::Primary) {
                    if let Some(pos) = pointer_pos {
                        if let Some(handle) = hit_test_resize_handle(sel, pos, spec) {
                            self.drag_mode = Some(AreaDragMode::Resize {
                                handle,
                                initial_rect: self.capture_rect,
                            });
                        } else if sel.contains(pos) {
                            self.drag_mode = Some(AreaDragMode::Move {
                                anchor_pointer: pos,
                                initial_rect: self.capture_rect,
                            });
                        } else {
                            self.drag_mode = Some(AreaDragMode::Marquee {
                                anchor: pos,
                                initial_rect: self.capture_rect,
                            });
                        }
                    }
                }

                if resp.dragged_by(egui::PointerButton::Primary) {
                    if let (Some(mode), Some(pos)) = (self.drag_mode, pointer_pos) {
                        match mode {
                            AreaDragMode::Move {
                                anchor_pointer,
                                initial_rect,
                            } => {
                                ui.ctx().set_cursor_icon(CursorIcon::Default);
                                self.capture_rect = move_capture_rect(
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
                                ui.ctx().set_cursor_icon(CursorIcon::Default);
                                self.capture_rect = resize_capture_rect(
                                    handle,
                                    initial_rect,
                                    pos.x as f64,
                                    pos.y as f64,
                                    sw as f64,
                                    sh as f64,
                                );
                            }
                            AreaDragMode::Marquee { anchor, .. } => {
                                ui.ctx().set_cursor_icon(CursorIcon::Default);
                                if classify_selection_gesture(
                                    anchor.x as f64,
                                    anchor.y as f64,
                                    pos.x as f64,
                                    pos.y as f64,
                                ) == SelectionGestureKind::Marquee
                                {
                                    let min_x = anchor.x.min(pos.x);
                                    let min_y = anchor.y.min(pos.y);
                                    let w = (pos.x - anchor.x).abs();
                                    let h = (pos.y - anchor.y).abs();
                                    self.capture_rect = clamp_even_capture_rect(
                                        min_x as f64,
                                        min_y as f64,
                                        w as f64,
                                        h as f64,
                                        sw as f64,
                                        sh as f64,
                                    );
                                }
                            }
                            AreaDragMode::HoverPress { .. } => {}
                        }
                    }
                }

                if resp.drag_stopped() {
                    if let Some(AreaDragMode::Marquee {
                        anchor,
                        initial_rect,
                    }) = self.drag_mode
                    {
                        if let Some(pos) = pointer_pos {
                            if classify_selection_gesture(
                                anchor.x as f64,
                                anchor.y as f64,
                                pos.x as f64,
                                pos.y as f64,
                            ) == SelectionGestureKind::Click
                            {
                                // `RecordArea.qml:166-173`: tiny stray click outside restores previous box!
                                self.capture_rect = initial_rect;
                            }
                        }
                    }
                    self.drag_mode = None;
                    self.clamp_head_frame_to_capture();
                    self.panel_drag_moved = false;
                    self.sync_panel_pos_to_region();
                }
            }
        }

        // Determine active cutout rect & render mode (`windowHoveredShowBox` vs `operationBox`)
        let active_hover_marquee = matches!(
            self.drag_mode,
            Some(AreaDragMode::HoverPress { is_marquee: true, .. })
        );
        let pure_hover_mode = self.phase == ScreenRecorderPhase::HoverWindow && !active_hover_marquee;
        let show_masks = matches!(
            self.phase,
            ScreenRecorderPhase::HoverWindow | ScreenRecorderPhase::SelectingRegion
        );
        let active_rect = if pure_hover_mode {
            self.hovered_window_rect
        } else {
            self.capture_rect
        };
        let sel = Rect::from_min_size(
            Pos2::new(active_rect.x as f32, active_rect.y as f32),
            Vec2::new(active_rect.w as f32, active_rect.h as f32),
        );
        let ppp = ui.ctx().pixels_per_point().clamp(0.5, 4.0);
        let is_countdown = self.phase == ScreenRecorderPhase::Countdown;
        let is_recording_or_countdown = matches!(
            self.phase,
            ScreenRecorderPhase::Countdown
                | ScreenRecorderPhase::Recording
                | ScreenRecorderPhase::Paused
        );

        // Upload captured desktop `staticImage` once to GPU texture and release CPU copy immediately.
        if let Some(frame) = self.static_desktop_frame.take() {
            let img = ColorImage::from_rgba_unmultiplied(
                [frame.width as usize, frame.height as usize],
                &frame.rgba,
            );
            self.static_desktop_texture = Some(ui.ctx().load_texture(
                "screen_rec_static_desktop",
                img,
                TextureOptions::LINEAR,
            ));
        }

        let painter = ui.painter();
        // Map `static_desktop_texture` & masks to exact monitor bounds `[sw, sh]` even when the
        // live HWND carries a `+1px` anti-DirectFlip height pad (clipped off by `SetWindowRgn`).
        let screen_full = Rect::from_min_size(full.min, Vec2::new(sw, sh));
        let full_screen_rgn = if (full.height() - sh).abs() > 0.25 || (full.width() - sw).abs() > 0.25
        {
            let (sx, sy, sw_px, sh_px) = rect_to_phys(screen_full, ppp);
            WindowRegionShape::RoundedRects(vec![(sx, sy, sw_px, sh_px, 0)])
        } else {
            WindowRegionShape::FullRect
        };

        // 0. CapCut 10.2 `RecordArea.qml:85-92` `staticImage` backing:
        //    - During `HoverWindow`/`SelectingRegion`, fills the full screen beneath the 4 dark masks
        //      so the bright desktop & 60%-dimmed background stay crisp instead of opaque black.
        //    - During `Countdown`, fills beneath the `240×240` 40%-opacity circle while `SetWindowRgn`
        //      cuts away everything outside the white border, `sizeRec` pill, and countdown circle.
        if show_masks || is_countdown {
            if let Some(tex) = &self.static_desktop_texture {
                let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                painter.image(tex.id(), screen_full, uv, Color32::WHITE);
            }
        }

        // 1. 4-side dimmed mask (`opacity: 0.6` = alpha 153, `RecordArea.qml:247-299`).
        if show_masks {
            let mask = Color32::from_rgba_unmultiplied(0, 0, 0, 153);
            if sel.min.y > screen_full.min.y {
                painter.rect_filled(
                    Rect::from_min_max(screen_full.min, Pos2::new(screen_full.max.x, sel.min.y)),
                    CornerRadius::ZERO,
                    mask,
                );
            }
            if sel.max.y < screen_full.max.y {
                painter.rect_filled(
                    Rect::from_min_max(Pos2::new(screen_full.min.x, sel.max.y), screen_full.max),
                    CornerRadius::ZERO,
                    mask,
                );
            }
            if sel.min.x > screen_full.min.x {
                painter.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(screen_full.min.x, sel.min.y),
                        Pos2::new(sel.min.x, sel.max.y),
                    ),
                    CornerRadius::ZERO,
                    mask,
                );
            }
            if sel.max.x < screen_full.max.x {
                painter.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(sel.max.x, sel.min.y),
                        Pos2::new(screen_full.max.x, sel.max.y),
                    ),
                    CornerRadius::ZERO,
                    mask,
                );
            }
        }

        if pure_hover_mode {
            // CapCut 10.2 `RecordArea.qml:110-121` `windowHoveredShowBox`:
            // `1px` `LVColor.Brand_Primary_Default` (`#00C1CD`) at `opacity: 0.4` (alpha `102`).
            painter.rect_stroke(
                sel,
                CornerRadius::ZERO,
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(0x00, 0xC1, 0xCD, 102)),
                StrokeKind::Inside,
            );
            self.desired_area_rgn = full_screen_rgn;
            return cancel_requested;
        }

        // 2. Crisp `1px` solid pure-white `operationBox` border (`RecordArea.qml:424`).
        let border_strips = compute_record_border_strips_logical(sel, screen_full, 1.0);
        if is_recording_or_countdown {
            for strip in border_strips {
                painter.rect_filled(strip, CornerRadius::ZERO, Color32::WHITE);
            }
        } else {
            painter.rect_stroke(
                sel,
                CornerRadius::ZERO,
                Stroke::new(1.0, Color32::WHITE),
                StrokeKind::Outside,
            );
        }

        // 3. Exact `VEBoxFrame.qml` dotted midline crosshair (`[1, 4]`) & pure-white `16×16` / `48×16` handles.
        let is_marquee_resizing = active_hover_marquee
            || matches!(self.drag_mode, Some(AreaDragMode::Marquee { .. }));
        let spec = box_frame_handle_spec(
            active_rect.w,
            active_rect.h,
            is_marquee_resizing,
            is_recording_or_countdown,
        );
        if spec.show_crosshair {
            paint_dotted_crosshair_line(
                painter,
                Pos2::new(sel.min.x, sel.center().y),
                Pos2::new(sel.max.x, sel.center().y),
                Color32::WHITE,
            );
            paint_dotted_crosshair_line(
                painter,
                Pos2::new(sel.center().x, sel.min.y),
                Pos2::new(sel.center().x, sel.max.y),
                Color32::WHITE,
            );
        }
        if spec.show_corners || spec.show_side_pills {
            paint_ve_box_frame_handles(painter, sel, spec);
        }

        // 4. White dimension pill (`sizeRec`, `RecordArea.qml:381-401`, `"{w}*{h}"`).
        let badge_text = active_rect.badge_label();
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
            active_rect.x as f64,
            active_rect.y as f64,
            badge_w as f64,
            badge_h as f64,
            sw as f64,
        );
        let badge_rect = Rect::from_min_size(
            Pos2::new(bx as f32, by as f32),
            Vec2::new(badge_w, badge_h),
        );
        if is_recording_or_countdown {
            // Solid `#E5E5E5` backing eliminates any 1px black corner pixel inside `CreateRoundRectRgn`.
            painter.rect_filled(badge_rect, CornerRadius::ZERO, Color32::from_rgb(0xE5, 0xE5, 0xE5));
        }
        painter.rect(
            badge_rect,
            CornerRadius::same(4),
            Color32::WHITE,
            Stroke::new(1.0, Color32::from_rgb(0xE5, 0xE5, 0xE5)), // `LVColor.Grey6`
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
        //    `RecordArea.qml:462-481` & `VideoRecordSystemWindow.qml:291-326`).
        let mut countdown_circle_phys = None;
        if is_countdown {
            let elapsed_ms = ((now - self.countdown_started_at).max(0.0) * 1000.0) as u64;
            let cd = countdown_state_at(elapsed_ms);
            if cd.visible && cd.number > 0 {
                let diameter = 240.0_f32
                    .min(sel.width() * 0.65)
                    .min(sel.height() * 0.65)
                    .max(72.0);
                let radius = diameter * 0.5;
                // Overfill by 2px so Win32 `CreateEllipticRgn` clips a crisp anti-black circular rim.
                painter.circle_filled(
                    sel.center(),
                    radius + 2.0,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 102),
                );
                painter.text(
                    sel.center(),
                    Align2::CENTER_CENTER,
                    cd.number.to_string(),
                    FontId::new(
                        (diameter * 0.5).round(),
                        egui::FontFamily::Name(crate::app::BOLD_FONT_FAMILY.into()),
                    ),
                    Color32::WHITE,
                );
                countdown_circle_phys = Some((
                    (sel.center().x * ppp).round() as i32,
                    (sel.center().y * ppp).round() as i32,
                    (radius * ppp).round() as i32,
                ));
            }
        }

        if is_recording_or_countdown {
            let (bpx, bpy, bpw, bph) = rect_to_phys(badge_rect, ppp);
            self.desired_area_rgn = WindowRegionShape::RecordFrameCutout {
                border_strips: [
                    rect_to_phys(border_strips[0], ppp),
                    rect_to_phys(border_strips[1], ppp),
                    rect_to_phys(border_strips[2], ppp),
                    rect_to_phys(border_strips[3], ppp),
                ],
                badge_rect: (bpx, bpy, bpw, bph, (4.0 * ppp).round() as i32),
                countdown_circle: countdown_circle_phys,
            };
        } else {
            self.desired_area_rgn = full_screen_rgn;
        }

        cancel_requested
    }
}

/// Actions emitted by `render_record_control_panel_contents` for a single UI frame.
#[derive(Debug, Default)]
pub(crate) struct RecordPanelFrameActions {
    pub start: bool,
    pub pause: bool,
    pub resume: bool,
    pub stop: bool,
    pub cancel: bool,
    pub dragged: bool,
}

/// Computes exact popup height for CapCut 10.2 `VideoRecordViewModel::openPopupMenu(0|1)`.
fn compute_device_popup_height(
    popup: PanelDevicePopup,
    cam_count: usize,
    mic_count: usize,
) -> f32 {
    match popup {
        PanelDevicePopup::None => 0.0,
        PanelDevicePopup::Camera => {
            let dev_rows = cam_count.clamp(1, 3) as f32;
            // padding(16) + "Camera"(24) + dev_rows(28*n) + "Camera is off"(28)
            // + divider(9) + "Recording mode"(24) + separate(28) + single(28)
            16.0 + 24.0 + dev_rows * 28.0 + 28.0 + 9.0 + 24.0 + 28.0 + 28.0
        }
        PanelDevicePopup::Microphone => {
            let dev_rows = mic_count.clamp(1, 3) as f32;
            // padding(16) + "Microphone"(24) + dev_rows(28*n) + "Microphone is off"(28)
            16.0 + 24.0 + dev_rows * 28.0 + 28.0
        }
    }
}

/// Builds an anti-aliased circular or rounded-square masked `ColorImage` for `HeadFrameWindow`.
fn build_masked_webcam_color_image(frame: &RgbaFrame, shape: HeadFrameShape) -> ColorImage {
    let w = frame.width as usize;
    let h = frame.height as usize;
    let mut out = frame.rgba.clone();
    let wf = w as f32;
    let hf = h as f32;
    match shape {
        HeadFrameShape::Circle => {
            let cx = (wf - 1.0) * 0.5;
            let cy = (hf - 1.0) * 0.5;
            let r = wf.min(hf) * 0.5 - 0.5;
            for y in 0..h {
                let dy = y as f32 - cy;
                for x in 0..w {
                    let dx = x as f32 - cx;
                    let cov = (r + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
                    let a_idx = (y * w + x) * 4 + 3;
                    out[a_idx] = ((out[a_idx] as f32) * cov).round() as u8;
                }
            }
        }
        HeadFrameShape::Rectangle => {
            let corner_r = (wf.min(hf) * 0.06).clamp(8.0, 18.0);
            for y in 0..h {
                let py = y as f32 + 0.5;
                let dy = if py < corner_r {
                    corner_r - py
                } else if py > hf - corner_r {
                    py - (hf - corner_r)
                } else {
                    0.0
                };
                if dy <= 0.0 {
                    continue;
                }
                for x in 0..w {
                    let px = x as f32 + 0.5;
                    let dx = if px < corner_r {
                        corner_r - px
                    } else if px > wf - corner_r {
                        px - (wf - corner_r)
                    } else {
                        0.0
                    };
                    if dx > 0.0 {
                        let cov = (corner_r + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
                        let a_idx = (y * w + x) * 4 + 3;
                        out[a_idx] = ((out[a_idx] as f32) * cov).round() as u8;
                    }
                }
            }
        }
    }
    ColorImage::from_rgba_unmultiplied([w, h], &out)
}

impl ScreenRecorderState {
    /// Renders CapCut 10.2 `VideoRecordPanel.qml` contents inside `full`.
    /// Shared by both the live floating secondary viewport and headless egui parity tests.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render_record_control_panel_contents(
        &mut self,
        ui: &mut egui::Ui,
        full: Rect,
        now: f64,
        editor_icons: &EditorIconTextures,
        cleartype_text: &mut ClearTypeTextCache,
        allow_viewport_drag: bool,
    ) -> RecordPanelFrameActions {
        let mut actions = RecordPanelFrameActions::default();
        let is_init = self.phase == ScreenRecorderPhase::SelectingRegion;
        let is_recording = self.phase == ScreenRecorderPhase::Recording;
        let bar_h = 60.0_f32;
        let popup_open = is_init && self.device_popup != PanelDevicePopup::None;
        let popup_h = if popup_open {
            compute_device_popup_height(
                self.device_popup,
                self.devices.cameras.len(),
                self.devices.microphones.len(),
            )
        } else {
            0.0
        };
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        let prev_cam_enabled = self.camera_enabled;
        let ppp = ui.ctx().pixels_per_point().clamp(0.5, 4.0);
        let mut panel_rgn_rects: Vec<(i32, i32, i32, i32, i32)> = Vec::with_capacity(2);

        // 0. Optional CapCut 10.2 Camera / Microphone popup (`openPopupMenu(0|1)` `0x181c14560`)
        if popup_open {
            let is_cam = self.device_popup == PanelDevicePopup::Camera;
            let popup_w = if is_cam {
                296.0_f32.min(full.width() - 8.0)
            } else {
                244.0_f32.min(full.width() - 8.0)
            };
            let popup_x = if is_cam {
                (full.min.x + 44.0).min(full.max.x - popup_w - 4.0).max(full.min.x + 4.0)
            } else {
                (full.min.x + 104.0).min(full.max.x - popup_w - 4.0).max(full.min.x + 4.0)
            };
            let popup_rect = Rect::from_min_size(
                Pos2::new(popup_x, full.min.y),
                Vec2::new(popup_w, popup_h),
            );
            let (px, py_p, pw, ph) = rect_to_phys(popup_rect, ppp);
            panel_rgn_rects.push((px, py_p, pw, ph, (8.0 * ppp).round() as i32));
            let pop_bg = Color32::from_rgb(0x30, 0x30, 0x30); // `LVColor.Fill_Background_Level4`
            let pop_hover = Color32::from_rgb(0x3D, 0x3D, 0x42);
            let pop_border = Color32::from_rgb(0x3E, 0x3E, 0x42);
            let cyan = Color32::from_rgb(0x00, 0xC1, 0xCD);
            let text_primary = Color32::from_rgb(0xE5, 0xE5, 0xE5);
            let text_header = Color32::from_rgb(0x8E, 0x8E, 0x93);

            // Solid border-colored backing prevents any black corner pixel inside `CreateRoundRectRgn`.
            ui.painter()
                .rect_filled(popup_rect, CornerRadius::ZERO, pop_border);
            ui.painter().rect(
                popup_rect,
                CornerRadius::same(8),
                pop_bg,
                Stroke::new(1.0, pop_border),
                StrokeKind::Inside,
            );

            let mut py = popup_rect.min.y + 8.0;
            let row_x = popup_rect.min.x + 6.0;
            let row_w = popup_rect.width() - 12.0;

            // Section 1 header: `"Camera"` or `"Microphone"`
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(popup_rect.min.x + 12.0, py + 12.0),
                if is_cam {
                    SCREEN_RECORD_CAMERA_LABEL
                } else {
                    SCREEN_RECORD_MIC_LABEL
                },
                11.0,
                CtWeight::Regular,
                text_header,
                pop_bg,
            );
            py += 24.0;

            // Detected devices (up to 3) or muted hint
            let dev_list: Vec<String> = if is_cam {
                self.devices.cameras.iter().take(3).cloned().collect()
            } else {
                self.devices.microphones.iter().take(3).cloned().collect()
            };
            if dev_list.is_empty() {
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(popup_rect.min.x + 28.0, py + 14.0),
                    if is_cam {
                        "No camera detected"
                    } else {
                        "No microphone detected"
                    },
                    11.0,
                    CtWeight::Regular,
                    Color32::from_rgb(0x7A, 0x7A, 0x80),
                    pop_bg,
                );
                py += 28.0;
            } else {
                for (idx, dev_name) in dev_list.iter().enumerate() {
                    let row_rect = Rect::from_min_size(Pos2::new(row_x, py), Vec2::new(row_w, 26.0));
                    let is_sel = if is_cam {
                        self.camera_enabled && self.selected_camera.as_deref() == Some(dev_name.as_str())
                    } else {
                        self.mic_enabled && self.selected_mic.as_deref() == Some(dev_name.as_str())
                    };
                    let r = ui.interact(
                        row_rect,
                        egui::Id::NULL.with(("rec_dev_item", is_cam, idx)),
                        Sense::click(),
                    );
                    let row_bg = if r.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        pop_hover
                    } else {
                        pop_bg
                    };
                    ui.painter().rect_filled(row_rect, CornerRadius::same(5), row_bg);
                    if is_sel {
                        ui.painter().image(
                            editor_icons.menu_check_cyan.id(),
                            Rect::from_center_size(
                                Pos2::new(row_rect.min.x + 11.0, row_rect.center().y),
                                Vec2::splat(12.0),
                            ),
                            uv,
                            Color32::WHITE,
                        );
                    }
                    let short_label = truncate_label(dev_name, if is_cam { 34 } else { 28 });
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(row_rect.min.x + 22.0, row_rect.center().y),
                        &short_label,
                        11.0,
                        CtWeight::Regular,
                        if is_sel { cyan } else { text_primary },
                        row_bg,
                    );
                    if r.clicked() {
                        if is_cam {
                            self.selected_camera = Some(dev_name.clone());
                            self.camera_enabled = true;
                        } else {
                            self.selected_mic = Some(dev_name.clone());
                            self.mic_enabled = true;
                        }
                        self.device_popup = PanelDevicePopup::None;
                    }
                    py += 28.0;
                }
            }

            // Off row: `"Camera is off"` or `"Microphone is off"`
            let off_rect = Rect::from_min_size(Pos2::new(row_x, py), Vec2::new(row_w, 26.0));
            let off_selected = if is_cam { !self.camera_enabled } else { !self.mic_enabled };
            let off_resp = ui.interact(
                off_rect,
                egui::Id::NULL.with(("rec_dev_off", is_cam)),
                Sense::click(),
            );
            let off_bg = if off_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                pop_hover
            } else {
                pop_bg
            };
            ui.painter().rect_filled(off_rect, CornerRadius::same(5), off_bg);
            if off_selected {
                ui.painter().image(
                    editor_icons.menu_check_cyan.id(),
                    Rect::from_center_size(
                        Pos2::new(off_rect.min.x + 11.0, off_rect.center().y),
                        Vec2::splat(12.0),
                    ),
                    uv,
                    Color32::WHITE,
                );
            }
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(off_rect.min.x + 22.0, off_rect.center().y),
                if is_cam {
                    SCREEN_RECORD_CAMERA_OFF_TIP
                } else {
                    SCREEN_RECORD_MIC_OFF_TIP
                },
                11.0,
                CtWeight::Regular,
                if off_selected { cyan } else { text_primary },
                off_bg,
            );
            if off_resp.clicked() {
                if is_cam {
                    self.camera_enabled = false;
                } else {
                    self.mic_enabled = false;
                }
                self.device_popup = PanelDevicePopup::None;
            }
            py += 28.0;

            // CapCut 10.2 Camera popup Section 2: `Recording mode` (`openPopupMenu(0)`)
            if is_cam {
                ui.painter().line_segment(
                    [
                        Pos2::new(popup_rect.min.x + 10.0, py + 4.0),
                        Pos2::new(popup_rect.max.x - 10.0, py + 4.0),
                    ],
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(250, 250, 250, 20)),
                );
                py += 9.0;

                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(popup_rect.min.x + 12.0, py + 12.0),
                    SCREEN_RECORD_MODE_HEADER,
                    11.0,
                    CtWeight::Regular,
                    text_header,
                    pop_bg,
                );
                py += 24.0;

                for (mode, label, id_tag) in [
                    (
                        ScreenRecordCameraMode::SeparateTracks,
                        SCREEN_RECORD_MODE_SEPARATE,
                        "rec_mode_separate",
                    ),
                    (
                        ScreenRecordCameraMode::SingleTrack,
                        SCREEN_RECORD_MODE_SINGLE,
                        "rec_mode_single",
                    ),
                ] {
                    let mr = Rect::from_min_size(Pos2::new(row_x, py), Vec2::new(row_w, 26.0));
                    let is_sel = self.camera_mode == mode;
                    let resp = ui.interact(mr, egui::Id::NULL.with(id_tag), Sense::click());
                    let rbg = if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        pop_hover
                    } else {
                        pop_bg
                    };
                    ui.painter().rect_filled(mr, CornerRadius::same(5), rbg);
                    if is_sel {
                        ui.painter().image(
                            editor_icons.menu_check_cyan.id(),
                            Rect::from_center_size(
                                Pos2::new(mr.min.x + 11.0, mr.center().y),
                                Vec2::splat(12.0),
                            ),
                            uv,
                            Color32::WHITE,
                        );
                    }
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(mr.min.x + 22.0, mr.center().y),
                        label,
                        11.0,
                        CtWeight::Regular,
                        if is_sel { cyan } else { text_primary },
                        rbg,
                    );
                    if resp.clicked() {
                        self.camera_mode = mode;
                        self.device_popup = PanelDevicePopup::None;
                    }
                    py += 28.0;
                }
            }
        }

        // Main floating capsule (`VideoRecordPanel.qml:80-86`: `height: 60`, `radius: 12`, `#141414`)
        let bar_rect = Rect::from_min_size(
            Pos2::new(full.min.x, full.max.y - bar_h),
            Vec2::new(full.width(), bar_h),
        );
        let (bx, by, bw, bh) = rect_to_phys(bar_rect, ppp);
        panel_rgn_rects.push((bx, by, bw, bh, (12.0 * ppp).round() as i32));
        self.desired_panel_rgn = WindowRegionShape::RoundedRects(panel_rgn_rects);

        let panel_bg = Color32::from_rgb(0x14, 0x14, 0x14);
        let hover_bg = Color32::from_rgba_unmultiplied(255, 255, 255, 18);
        // Hardware `CreateRoundRectRgn(radius=12)` clips the outer silhouette cleanly; solid fill avoids dark corner fringes.
        ui.painter()
            .rect_filled(bar_rect, CornerRadius::ZERO, panel_bg);

        let cy = bar_rect.center().y;
        let mut x = bar_rect.min.x + 12.0;

        // 1. 6-dot drag grip (`mouseMoveItem`, `36×36`, `moveItem.svg` `24×24`)
        let move_rect = Rect::from_min_size(Pos2::new(x, cy - 18.0), Vec2::splat(36.0));
        let move_resp = ui.interact(
            move_rect,
            egui::Id::NULL.with("rec_panel_drag"),
            Sense::click_and_drag(),
        );
        if move_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }
        if move_resp.drag_started_by(egui::PointerButton::Primary) {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            if allow_viewport_drag {
                ui.send_viewport_cmd(ViewportCommand::StartDrag);
            }
            actions.dragged = true;
        }
        ui.painter().image(
            editor_icons.rec_move_grip.id(),
            Rect::from_center_size(move_rect.center(), Vec2::splat(24.0)),
            uv,
            Color32::WHITE,
        );
        x += 36.0 + 8.0;

        // 2. Camera icon (`36×36`, `radius: 4`, `24×24`) + chevron (`leftMargin: 1`, `16×36`)
        let cam_rect = Rect::from_min_size(Pos2::new(x, cy - 18.0), Vec2::splat(36.0));
        let cam_resp = ui.interact(
            cam_rect,
            egui::Id::NULL.with("rec_panel_cam"),
            Sense::click(),
        );
        if cam_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            ui.painter()
                .rect_filled(cam_rect, CornerRadius::same(4), hover_bg);
        }
        let cam_tex = if self.camera_enabled {
            &editor_icons.rec_camera_on
        } else {
            &editor_icons.rec_camera_off
        };
        ui.painter().image(
            cam_tex.id(),
            Rect::from_center_size(cam_rect.center(), Vec2::splat(24.0)),
            uv,
            Color32::WHITE,
        );
        if cam_resp.clicked() {
            if !self.camera_enabled && self.devices.cameras.is_empty() {
                self.device_popup = PanelDevicePopup::Camera;
            } else {
                self.camera_enabled = !self.camera_enabled;
            }
        }
        let cam_tip = if self.camera_enabled {
            self.selected_camera
                .as_deref()
                .unwrap_or(SCREEN_RECORD_CAMERA_LABEL)
        } else {
            SCREEN_RECORD_CAMERA_OFF_TIP
        };
        cam_resp.on_hover_text(cam_tip);
        x += 36.0;

        if is_init {
            let arr_rect = Rect::from_min_size(Pos2::new(x + 1.0, cy - 18.0), Vec2::new(16.0, 36.0));
            let arr_resp = ui.interact(
                arr_rect,
                egui::Id::NULL.with("rec_panel_cam_arr"),
                Sense::click(),
            );
            if arr_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                ui.painter()
                    .rect_filled(arr_rect, CornerRadius::same(4), hover_bg);
            }
            ui.painter().image(
                editor_icons.rec_arrow_down.id(),
                Rect::from_center_size(arr_rect.center(), Vec2::new(8.0, 16.0)),
                uv,
                Color32::WHITE,
            );
            if arr_resp.clicked() {
                self.device_popup = if self.device_popup == PanelDevicePopup::Camera {
                    PanelDevicePopup::None
                } else {
                    PanelDevicePopup::Camera
                };
            }
            x += 16.0;
        }
        x += 8.0; // `leftRow.spacing: 8`

        // 3. Microphone icon (`36×36`, `radius: 4`, `24×24`) + exact CapCut 10.2 live cyan
        //    volume level capsule (`VideoRecordPanel.qml:222-246`: `10×15`, `radius: 5`,
        //    `topMargin: 8`, `#00C1CD` masked from top by `15 - volumeLevel * 15` `#121212`)
        let mic_rect = Rect::from_min_size(Pos2::new(x, cy - 18.0), Vec2::splat(36.0));
        let mic_resp = ui.interact(
            mic_rect,
            egui::Id::NULL.with("rec_panel_mic"),
            Sense::click(),
        );
        if mic_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            ui.painter()
                .rect_filled(mic_rect, CornerRadius::same(4), hover_bg);
        }
        if self.mic_enabled {
            let cap_rect = Rect::from_min_size(
                Pos2::new(mic_rect.center().x - 5.0, mic_rect.min.y + 8.0),
                Vec2::new(10.0, 15.0),
            );
            ui.painter().rect_filled(
                cap_rect,
                CornerRadius::same(5),
                Color32::from_rgb(0x00, 0xC1, 0xCD),
            );
            let mask_h = (15.0 * (1.0 - self.mic_level.clamp(0.0, 1.0))).clamp(0.0, 15.0);
            if mask_h > 0.2 {
                let mask_rect = Rect::from_min_size(cap_rect.min, Vec2::new(10.0, mask_h));
                ui.painter().rect_filled(
                    mask_rect,
                    CornerRadius::ZERO,
                    Color32::from_rgb(0x12, 0x12, 0x12),
                );
            }
        }
        let mic_tex = if self.mic_enabled {
            &editor_icons.rec_mic_on
        } else {
            &editor_icons.rec_mic_off
        };
        ui.painter().image(
            mic_tex.id(),
            Rect::from_center_size(mic_rect.center(), Vec2::splat(24.0)),
            uv,
            Color32::WHITE,
        );
        if mic_resp.clicked() {
            if !self.mic_enabled && self.devices.microphones.is_empty() {
                self.device_popup = PanelDevicePopup::Microphone;
            } else {
                self.mic_enabled = !self.mic_enabled;
                self.live_mic_enabled
                    .store(self.mic_enabled, Ordering::Release);
            }
        }
        let mic_tip = if self.mic_enabled {
            self.selected_mic
                .as_deref()
                .unwrap_or(SCREEN_RECORD_MIC_LABEL)
        } else {
            SCREEN_RECORD_MIC_OFF_TIP
        };
        mic_resp.on_hover_text(mic_tip);
        x += 36.0;

        if is_init {
            let arr_rect = Rect::from_min_size(Pos2::new(x + 1.0, cy - 18.0), Vec2::new(16.0, 36.0));
            let arr_resp = ui.interact(
                arr_rect,
                egui::Id::NULL.with("rec_panel_mic_arr"),
                Sense::click(),
            );
            if arr_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                ui.painter()
                    .rect_filled(arr_rect, CornerRadius::same(4), hover_bg);
            }
            ui.painter().image(
                editor_icons.rec_arrow_down.id(),
                Rect::from_center_size(arr_rect.center(), Vec2::new(8.0, 16.0)),
                uv,
                Color32::WHITE,
            );
            if arr_resp.clicked() {
                self.device_popup = if self.device_popup == PanelDevicePopup::Microphone {
                    PanelDevicePopup::None
                } else {
                    PanelDevicePopup::Microphone
                };
            }
            x += 16.0;
        }

        // 4. Vertical divider (`spaceItem`: `width: 33`, centered `1×12` `White0 @ 0.08`)
        let sep_cx = x + 16.5;
        ui.painter().line_segment(
            [Pos2::new(sep_cx, cy - 6.0), Pos2::new(sep_cx, cy + 6.0)],
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
        );
        x += 33.0;

        // 5. Right action controls (`VideoRecordPanel.qml:395-517`)
        if is_init {
            // Exact CapCut 10.2 `LVColor.Track_VmRed` `#EA3223` (`height: 36`, `radius: 8`)
            let btn_w = (bar_rect.max.x - x - 12.0).max(128.0);
            let start_rect = Rect::from_min_size(Pos2::new(x, cy - 18.0), Vec2::new(btn_w, 36.0));
            let start_resp = ui.interact(
                start_rect,
                egui::Id::NULL.with("rec_panel_start_btn"),
                Sense::click(),
            );
            let start_bg = if start_resp.is_pointer_button_down_on() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0xD1, 0x28, 0x1A)
            } else if start_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0xF2, 0x44, 0x36)
            } else {
                Color32::from_rgb(0xEA, 0x32, 0x23) // `LVColor.Track_VmRed`
            };
            ui.painter()
                .rect_filled(start_rect, CornerRadius::same(8), start_bg);
            let text_w = cleartype_text.measure_width(
                ui,
                SCREEN_RECORD_START_BTN,
                12.0,
                CtWeight::Regular,
                Color32::WHITE,
                start_bg,
            );
            let content_w = 24.0 + 8.0 + text_w;
            let content_x = (start_rect.center().x - content_w * 0.5).round();
            ui.painter().image(
                editor_icons.rec_start_dot.id(),
                Rect::from_min_size(Pos2::new(content_x, cy - 12.0), Vec2::splat(24.0)),
                uv,
                Color32::WHITE,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(content_x + 32.0, cy),
                SCREEN_RECORD_START_BTN,
                12.0,
                CtWeight::Regular,
                Color32::WHITE,
                start_bg,
            );
            if start_resp.clicked() {
                actions.start = true;
            }
        } else {
            // Exact CapCut 10.2 `recordTimeItem` (`152×22`, `#D4D4D4` + `#6C6C6C` 16px Bold)
            let elapsed_secs = self.current_elapsed_secs(now);
            let elapsed_str = format_record_elapsed(elapsed_secs);
            let limit_str = format!(" / {SCREEN_RECORD_MAX_DURATION_LABEL}");
            let elapsed_w = cleartype_text.measure_width(
                ui,
                &elapsed_str,
                16.0,
                CtWeight::Bold,
                Color32::from_rgb(0xD4, 0xD4, 0xD4),
                panel_bg,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(x, cy),
                &elapsed_str,
                16.0,
                CtWeight::Bold,
                Color32::from_rgb(0xD4, 0xD4, 0xD4),
                panel_bg,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(x + elapsed_w, cy),
                &limit_str,
                16.0,
                CtWeight::Bold,
                Color32::from_rgb(0x6C, 0x6C, 0x6C),
                panel_bg,
            );

            // Pause / Resume (`36×36`, `spacing: 12`)
            let stop_x = bar_rect.max.x - 12.0 - 36.0;
            let pause_x = stop_x - 12.0 - 36.0;
            let pause_rect = Rect::from_min_size(Pos2::new(pause_x, cy - 18.0), Vec2::splat(36.0));
            let pause_resp = ui.interact(
                pause_rect,
                egui::Id::NULL.with("rec_panel_pause_btn"),
                Sense::click(),
            );
            if pause_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if is_recording {
                ui.painter().image(
                    editor_icons.rec_pause_circle.id(),
                    pause_rect,
                    uv,
                    Color32::WHITE,
                );
                if pause_resp.clicked() {
                    actions.pause = true;
                }
                pause_resp.on_hover_text(SCREEN_RECORD_PAUSE_BTN);
            } else {
                ui.painter().circle_filled(
                    pause_rect.center(),
                    18.0,
                    Color32::from_rgba_unmultiplied(255, 255, 255, 15),
                );
                ui.painter().image(
                    editor_icons.rec_resume_play.id(),
                    Rect::from_center_size(pause_rect.center(), Vec2::splat(20.0)),
                    uv,
                    Color32::WHITE,
                );
                if pause_resp.clicked() {
                    actions.resume = true;
                }
                pause_resp.on_hover_text(SCREEN_RECORD_RESUME_BTN);
            }

            // Stop recording (`36×36`, CapCut `recordStopBtn.svg` with `#AE1C1C` rounded square)
            let stop_rect = Rect::from_min_size(Pos2::new(stop_x, cy - 18.0), Vec2::splat(36.0));
            let stop_resp = ui.interact(
                stop_rect,
                egui::Id::NULL.with("rec_panel_stop_btn"),
                Sense::click(),
            );
            if stop_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            ui.painter().image(
                editor_icons.rec_stop_circle.id(),
                stop_rect,
                uv,
                Color32::WHITE,
            );
            if stop_resp.clicked() {
                actions.stop = true;
            }
            stop_resp.on_hover_text(SCREEN_RECORD_STOP_BTN);
        }

        // If camera was just enabled, position `HeadFrameWindow` cleanly inside `capture_rect`.
        if !prev_cam_enabled && self.camera_enabled {
            self.head_frame_rect = clamp_head_frame_rect(
                self.head_frame_rect,
                self.capture_rect,
                false,
            )
            .or_else(|| default_head_frame_rect(self.capture_rect))
            .unwrap_or_else(|| {
                ScreenRecordRect::new(self.capture_rect.x + 10, self.capture_rect.y + 10, 100, 100)
            });
            self.clamp_head_frame_to_capture();
        }

        actions
    }

    /// Renders CapCut 10.2 `VideoRecordPanel.qml` floating always-on-top control bar
    /// (`height: 60`, `radius: 12`, `#16161A`, `WDA_EXCLUDEFROMCAPTURE`).
    pub(crate) fn show_record_control_panel(
        &mut self,
        ctx: &egui::Context,
        now: f64,
        editor_icons: &EditorIconTextures,
        cleartype_text: &mut ClearTypeTextCache,
    ) {
        if !self.is_control_panel_visible() {
            return;
        }

        let is_init = self.phase == ScreenRecorderPhase::SelectingRegion;
        let panel_w = self.current_panel_width();
        let bar_h = 60.0_f32;
        let popup_open = is_init && self.device_popup != PanelDevicePopup::None;
        let popup_h = if popup_open {
            compute_device_popup_height(
                self.device_popup,
                self.devices.cameras.len(),
                self.devices.microphones.len(),
            )
        } else {
            0.0
        };
        let popup_gap = if popup_open { 8.0_f32 } else { 0.0_f32 };
        let total_h = bar_h + popup_gap + popup_h;

        let vp_pos = Pos2::new(self.panel_pos.x, (self.panel_pos.y - popup_h - popup_gap).max(0.0));
        let viewport_id = ViewportId::from_hash_of("alurstudio_screen_record_panel");
        let builder = ViewportBuilder::default()
            .with_title(RECORD_PANEL_VIEWPORT_TITLE)
            .with_position([vp_pos.x, vp_pos.y])
            .with_inner_size([panel_w, total_h])
            .with_visible(self.panel_viewport_revealed)
            .with_decorations(false)
            .with_has_shadow(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_taskbar(false)
            .with_resizable(false);

        let exclude_from_capture = !is_init;
        let area_owner_hwnd = self.area_affinity_state.0;
        let mut actions = RecordPanelFrameActions::default();
        let mut affinity_state = self.panel_affinity_state;
        let mut owner_bound = self.panel_owner_bound;
        let mut transitions_hwnd = self.panel_transitions_hwnd;
        let mut panel_revealed = self.panel_viewport_revealed;
        let mut panel_rgn_cache = self.panel_rgn_cache.take();
        let mut updated_outer_pos: Option<Pos2> = None;

        ctx.show_viewport_immediate(viewport_id, builder, |vui, _class| {
            transitions_hwnd = configure_overlay_window_no_transitions(
                RECORD_PANEL_VIEWPORT_TITLE,
                transitions_hwnd,
            );
            affinity_state = set_window_capture_exclusion(
                RECORD_PANEL_VIEWPORT_TITLE,
                exclude_from_capture,
                affinity_state,
            );
            owner_bound = set_window_owner_above(
                RECORD_PANEL_VIEWPORT_TITLE,
                area_owner_hwnd,
                owner_bound,
            );
            if is_init
                && vui.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Enter))
            {
                actions.cancel = true;
            }
            if let Some(outer) = vui.input(|i| i.viewport().outer_rect) {
                updated_outer_pos = Some(Pos2::new(outer.min.x, outer.min.y + popup_h + popup_gap));
            }

            let frame = egui::Frame::NONE
                .fill(Color32::TRANSPARENT)
                .stroke(Stroke::NONE)
                .inner_margin(Margin::ZERO);
            egui::CentralPanel::default().frame(frame).show(vui, |ui| {
                let full = ui.max_rect();
                ui.set_min_size(full.size());
                let sub = self.render_record_control_panel_contents(
                    ui,
                    full,
                    now,
                    editor_icons,
                    cleartype_text,
                    true,
                );
                actions.start |= sub.start;
                actions.pause |= sub.pause;
                actions.resume |= sub.resume;
                actions.stop |= sub.stop;
                actions.cancel |= sub.cancel;
                actions.dragged |= sub.dragged;
            });

            let rgn_hwnd = apply_window_region_by_title(
                RECORD_PANEL_VIEWPORT_TITLE,
                &self.desired_panel_rgn,
                &mut panel_rgn_cache,
            );
            if !panel_revealed {
                vui.send_viewport_cmd(ViewportCommand::Visible(true));
                panel_revealed = true;
            }
            if affinity_state.0 == 0
                || rgn_hwnd == 0
                || transitions_hwnd == 0
                || (area_owner_hwnd != 0 && owner_bound.0 == 0)
            {
                vui.request_repaint();
            }
        });

        self.panel_affinity_state = affinity_state;
        self.panel_owner_bound = owner_bound;
        self.panel_transitions_hwnd = transitions_hwnd;
        self.panel_viewport_revealed = panel_revealed;
        self.panel_rgn_cache = panel_rgn_cache;
        if actions.dragged {
            self.panel_drag_moved = true;
        }
        if self.panel_drag_moved {
            if let Some(pos) = updated_outer_pos {
                self.panel_pos = pos;
            }
        }

        if actions.cancel {
            self.cancel_all();
        } else if actions.start {
            self.start_countdown(now);
            ctx.request_repaint();
        } else if actions.pause {
            self.pause_capture(now);
        } else if actions.resume {
            self.resume_capture(now);
        } else if actions.stop {
            self.stop_and_finalize(ctx, now);
        }
    }

    /// Renders CapCut 10.2 `HeadFrameWindow.qml` + `controlPanelWindow` inside `full`
    /// (`full` includes `4px` margin on all sides for the `8×8` white corner resize handles).
    /// Reusable both in the live secondary viewport and in headless egui parity tests.
    pub(crate) fn render_head_frame_canvas(
        &mut self,
        ui: &mut egui::Ui,
        full: Rect,
        now: f64,
        editor_icons: &EditorIconTextures,
        force_hover_controls: bool,
    ) -> bool {
        let mut cancel_requested = false;
        let pad = 4.0_f32;
        let inner = Rect::from_min_max(
            Pos2::new(full.min.x + pad, full.min.y + pad),
            Pos2::new(full.max.x - pad, full.max.y - pad),
        );
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        let is_circle = self.head_frame_shape == HeadFrameShape::Circle;

        // Upload newest live webcam frame (or re-mask if shape switched between Circle/Rectangle)
        let shape_changed = self.webcam_texture_shape != Some(self.head_frame_shape);
        let incoming = self.webcam_sink.take_latest_if_newer(&mut self.webcam_last_seq);
        if let Some(frame) = incoming {
            let img = build_masked_webcam_color_image(&frame, self.head_frame_shape);
            self.webcam_texture = Some(ui.ctx().load_texture(
                "screen_rec_head_frame_cam",
                img,
                TextureOptions::LINEAR,
            ));
            self.webcam_texture_shape = Some(self.head_frame_shape);
        } else if shape_changed && self.webcam_sink.current_seq() > 0 {
            // Re-fetch current cached frame when user clicks Circle / Rectangle toggle
            let mut zero = 0;
            if let Some(frame) = self.webcam_sink.take_latest_if_newer(&mut zero) {
                let img = build_masked_webcam_color_image(&frame, self.head_frame_shape);
                self.webcam_texture = Some(ui.ctx().load_texture(
                    "screen_rec_head_frame_cam",
                    img,
                    TextureOptions::LINEAR,
                ));
                self.webcam_texture_shape = Some(self.head_frame_shape);
            }
        }

        // 1. Portrait surface: live masked webcam frame OR CapCut `Black3` `#252528` + rotating
        //    `24×24` `cameraLoading.svg` (`HeadFrameWindow.qml:80-100`, `1000ms` full rotation).
        //    Hardware `SetWindowRgn` clips Circle/Rectangle cleanly; solid `#252528` backing
        //    eliminates any dark 1px edge fringe on opaque OpenGL swapchains.
        let load_bg = Color32::from_rgb(0x25, 0x25, 0x28);
        ui.painter().rect_filled(inner, CornerRadius::ZERO, load_bg);
        if self.webcam_sink.is_first_frame_ready() {
            if let Some(tex) = &self.webcam_texture {
                ui.painter().image(tex.id(), inner, uv, Color32::WHITE);
            }
        } else {
            // Rotate CapCut's exact `24×24` `cameraLoading.svg` texture at 360°/sec
            let angle = (now * std::f64::consts::TAU) as f32;
            let (sin_a, cos_a) = angle.sin_cos();
            let c = inner.center();
            let half = 12.0_f32;
            let rot = |dx: f32, dy: f32| {
                Pos2::new(c.x + dx * cos_a - dy * sin_a, c.y + dx * sin_a + dy * cos_a)
            };
            let mut mesh = egui::Mesh::with_texture(editor_icons.rec_camera_loading.id());
            mesh.vertices.push(egui::epaint::Vertex {
                pos: rot(-half, -half),
                uv: Pos2::new(0.0, 0.0),
                color: Color32::WHITE,
            });
            mesh.vertices.push(egui::epaint::Vertex {
                pos: rot(half, -half),
                uv: Pos2::new(1.0, 0.0),
                color: Color32::WHITE,
            });
            mesh.vertices.push(egui::epaint::Vertex {
                pos: rot(half, half),
                uv: Pos2::new(1.0, 1.0),
                color: Color32::WHITE,
            });
            mesh.vertices.push(egui::epaint::Vertex {
                pos: rot(-half, half),
                uv: Pos2::new(0.0, 1.0),
                color: Color32::WHITE,
            });
            mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
            ui.painter().add(Shape::mesh(mesh));
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(33));
        }

        let is_countdown = self.phase == ScreenRecorderPhase::Countdown;
        let is_recording_or_paused = matches!(
            self.phase,
            ScreenRecorderPhase::Recording | ScreenRecorderPhase::Paused
        );
        if !is_recording_or_paused
            && ui.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Enter))
        {
            cancel_requested = true;
        }

        // 2. Hover-triggered `controlPanelWindow` (`VEBoxFrame` 4-corner `8×8` handles + `115×40` pill)
        let pointer_inside = ui
            .input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()))
            .is_some_and(|p| full.contains(p));
        let show_controls =
            !is_countdown && (force_hover_controls || pointer_inside || self.head_frame_drag.is_some());

        let ppp = ui.ctx().pixels_per_point().clamp(0.5, 4.0);
        let mut hover_border_strips_phys = None;
        let mut hover_corner_dots_phys = None;
        let mut hover_pill_phys = None;

        if show_controls {
            // Pill geometry (`HeadFrameWindow.qml:145-248`: `115×40`, `radius: 8`, `bottomMargin: 12`)
            let pill_rect = Rect::from_min_size(
                Pos2::new(
                    (inner.center().x - 57.5).round(),
                    (inner.max.y - 12.0 - 40.0).max(inner.min.y + 4.0),
                ),
                Vec2::new(115.0, 40.0),
            );
            let pill_y = pill_rect.center().y - 14.0;
            let row_x0 = pill_rect.center().x - (28.0 + 8.0 + 28.0 + 8.0 + 1.0 + 8.0 + 28.0) * 0.5;
            let circle_rect = Rect::from_min_size(Pos2::new(row_x0, pill_y), Vec2::splat(28.0));
            let rect_btn_rect =
                Rect::from_min_size(Pos2::new(row_x0 + 36.0, pill_y), Vec2::splat(28.0));
            let div_x = row_x0 + 36.0 + 28.0 + 8.0;
            let close_rect =
                Rect::from_min_size(Pos2::new(div_x + 9.0, pill_y), Vec2::splat(28.0));

            // 4 corner resize handles (`dotWidth: 8`, square `ratio: 1`)
            let corners = [
                (HeadFrameCorner::TopLeft, inner.left_top()),
                (HeadFrameCorner::TopRight, inner.right_top()),
                (HeadFrameCorner::BottomRight, inner.right_bottom()),
                (HeadFrameCorner::BottomLeft, inner.left_bottom()),
            ];
            let local_ptr = ui.input(|i| i.pointer.interact_pos().or(i.pointer.hover_pos()));
            let ppp = ui.ctx().pixels_per_point().clamp(0.5, 4.0);
            let global_ptr = current_cursor_pos_logical(ppp).map(|(gx, gy)| Pos2::new(gx, gy));

            let body_resp = ui.interact(
                full,
                egui::Id::NULL.with("screen_rec_head_frame_body"),
                Sense::click_and_drag(),
            );

            // Detect corner vs interior move (avoiding pill area)
            let hovered_corner = local_ptr.and_then(|p| {
                corners
                    .iter()
                    .find(|(_, c)| c.distance(p) <= 9.0)
                    .map(|(k, _)| *k)
            });

            if self.head_frame_drag.is_none() {
                if let Some(corner) = hovered_corner {
                    ui.ctx().set_cursor_icon(match corner {
                        HeadFrameCorner::TopLeft | HeadFrameCorner::BottomRight => {
                            CursorIcon::ResizeNwSe
                        }
                        HeadFrameCorner::TopRight | HeadFrameCorner::BottomLeft => {
                            CursorIcon::ResizeNeSw
                        }
                    });
                } else if local_ptr.is_some_and(|p| inner.contains(p) && !pill_rect.contains(p)) {
                    ui.ctx().set_cursor_icon(CursorIcon::Grab);
                }
            }

            if body_resp.drag_started_by(egui::PointerButton::Primary) {
                if let Some(lp) = local_ptr {
                    if !pill_rect.contains(lp) {
                        let gp = global_ptr.unwrap_or(Pos2::new(
                            self.head_frame_rect.x as f32 + lp.x - pad,
                            self.head_frame_rect.y as f32 + lp.y - pad,
                        ));
                        if let Some(corner) = hovered_corner {
                            self.head_frame_drag = Some(HeadFrameDragMode::Resize {
                                corner,
                                anchor_global: gp,
                                initial_rect: self.head_frame_rect,
                            });
                        } else {
                            self.head_frame_drag = Some(HeadFrameDragMode::Move {
                                anchor_global: gp,
                                initial_rect: self.head_frame_rect,
                            });
                        }
                    }
                }
            }

            if body_resp.dragged_by(egui::PointerButton::Primary) {
                if let Some(mode) = self.head_frame_drag {
                    let gp = global_ptr.or_else(|| {
                        local_ptr.map(|lp| {
                            Pos2::new(
                                self.head_frame_rect.x as f32 + lp.x - pad,
                                self.head_frame_rect.y as f32 + lp.y - pad,
                            )
                        })
                    });
                    if let Some(cur_g) = gp {
                        match mode {
                            HeadFrameDragMode::Move {
                                anchor_global,
                                initial_rect,
                            } => {
                                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                                let dx = (cur_g.x - anchor_global.x).round() as i32;
                                let dy = (cur_g.y - anchor_global.y).round() as i32;
                                let desired = ScreenRecordRect::new(
                                    initial_rect.x + dx,
                                    initial_rect.y + dy,
                                    initial_rect.w,
                                    initial_rect.h,
                                );
                                if let Some(clamped) =
                                    clamp_head_frame_rect(desired, self.capture_rect, false)
                                {
                                    self.head_frame_rect = clamped;
                                }
                            }
                            HeadFrameDragMode::Resize {
                                corner,
                                anchor_global,
                                initial_rect,
                            } => {
                                let dx = (cur_g.x - anchor_global.x).round() as i32;
                                let dy = (cur_g.y - anchor_global.y).round() as i32;
                                let delta = match corner {
                                    HeadFrameCorner::TopLeft => (-dx).max(-dy),
                                    HeadFrameCorner::TopRight => dx.max(-dy),
                                    HeadFrameCorner::BottomRight => dx.max(dy),
                                    HeadFrameCorner::BottomLeft => (-dx).max(dy),
                                };
                                let new_side = (initial_rect.w + delta).max(160);
                                let (nx, ny) = match corner {
                                    HeadFrameCorner::TopLeft => (
                                        initial_rect.right() - new_side,
                                        initial_rect.bottom() - new_side,
                                    ),
                                    HeadFrameCorner::TopRight => {
                                        (initial_rect.x, initial_rect.bottom() - new_side)
                                    }
                                    HeadFrameCorner::BottomRight => (initial_rect.x, initial_rect.y),
                                    HeadFrameCorner::BottomLeft => {
                                        (initial_rect.right() - new_side, initial_rect.y)
                                    }
                                };
                                let desired = ScreenRecordRect::new(nx, ny, new_side, new_side);
                                if let Some(clamped) =
                                    clamp_head_frame_rect(desired, self.capture_rect, true)
                                {
                                    self.head_frame_rect = clamped;
                                }
                            }
                        }
                    }
                }
            }
            if body_resp.drag_stopped() {
                self.head_frame_drag = None;
            }

            // Paint border + 4 `8×8` white corner circles
            let hf_border_strips = compute_record_border_strips_logical(inner, full, 1.0);
            for strip in hf_border_strips {
                ui.painter()
                    .rect_filled(strip, CornerRadius::ZERO, Color32::WHITE);
            }
            for (_, c) in corners {
                ui.painter().circle_filled(c, 4.5, Color32::WHITE);
            }

            // Paint bottom pill (`#000000 @ 0.8`, `radius: 8`) with dark backing for `CreateRoundRectRgn`
            ui.painter()
                .rect_filled(pill_rect, CornerRadius::ZERO, Color32::from_rgb(0x14, 0x14, 0x16));
            ui.painter().rect_filled(
                pill_rect,
                CornerRadius::same(8),
                Color32::from_rgba_unmultiplied(0, 0, 0, 204),
            );

            let (ppx, ppy, ppw, pph) = rect_to_phys(pill_rect, ppp);
            hover_border_strips_phys = Some([
                rect_to_phys(hf_border_strips[0], ppp),
                rect_to_phys(hf_border_strips[1], ppp),
                rect_to_phys(hf_border_strips[2], ppp),
                rect_to_phys(hf_border_strips[3], ppp),
            ]);
            let dot_r = (4.0 * ppp).round().max(2.0) as i32;
            hover_corner_dots_phys = Some([
                ((corners[0].1.x * ppp).round() as i32, (corners[0].1.y * ppp).round() as i32, dot_r),
                ((corners[1].1.x * ppp).round() as i32, (corners[1].1.y * ppp).round() as i32, dot_r),
                ((corners[2].1.x * ppp).round() as i32, (corners[2].1.y * ppp).round() as i32, dot_r),
                ((corners[3].1.x * ppp).round() as i32, (corners[3].1.y * ppp).round() as i32, dot_r),
            ]);
            hover_pill_phys = Some((ppx, ppy, ppw, pph, (8.0 * ppp).round() as i32));

            // Button 1: Circle shape toggle
            let circle_resp = ui.interact(
                circle_rect,
                egui::Id::NULL.with("screen_rec_head_circle"),
                Sense::click(),
            );
            if circle_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let circle_tex = if is_circle {
                &editor_icons.rec_head_circle_on
            } else {
                &editor_icons.rec_head_circle_off
            };
            ui.painter()
                .image(circle_tex.id(), circle_rect, uv, Color32::WHITE);
            if circle_resp.clicked() {
                self.head_frame_shape = HeadFrameShape::Circle;
            }

            // Button 2: Rectangle shape toggle
            let rect_resp = ui.interact(
                rect_btn_rect,
                egui::Id::NULL.with("screen_rec_head_rect"),
                Sense::click(),
            );
            if rect_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let rect_tex = if is_circle {
                &editor_icons.rec_head_rect_off
            } else {
                &editor_icons.rec_head_rect_on
            };
            ui.painter()
                .image(rect_tex.id(), rect_btn_rect, uv, Color32::WHITE);
            if rect_resp.clicked() {
                self.head_frame_shape = HeadFrameShape::Rectangle;
            }

            // Divider (`1×16` `#FAFAFA @ 0.8`)
            ui.painter().line_segment(
                [
                    Pos2::new(div_x, pill_rect.center().y - 8.0),
                    Pos2::new(div_x, pill_rect.center().y + 8.0),
                ],
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(0xFA, 0xFA, 0xFA, 204)),
            );

            // Button 3: Close (`attemptSetIsOnlyScreenRecord(true)`)
            let close_resp = ui.interact(
                close_rect,
                egui::Id::NULL.with("screen_rec_head_close"),
                Sense::click(),
            );
            if close_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                ui.painter().rect_filled(
                    close_rect,
                    CornerRadius::same(8),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 20),
                );
            }
            ui.painter()
                .image(editor_icons.rec_head_close.id(), close_rect, uv, Color32::WHITE);
            if close_resp.clicked() {
                self.camera_enabled = false;
            }
        }

        self.desired_head_frame_rgn = WindowRegionShape::HeadFrame {
            inner: rect_to_phys(inner, ppp),
            is_circle,
            rect_radius_px: (12.0 * ppp).round() as i32,
            hover_border_strips: hover_border_strips_phys,
            hover_corner_dots: hover_corner_dots_phys,
            hover_pill: hover_pill_phys,
        };

        cancel_requested
    }

    /// Shows CapCut 10.2's floating `HeadFrameWindow.qml` webcam PiP viewport (`WDA_EXCLUDEFROMCAPTURE`).
    pub(crate) fn show_head_frame_window(
        &mut self,
        ctx: &egui::Context,
        now: f64,
        editor_icons: &EditorIconTextures,
    ) {
        if !self.is_head_frame_visible() {
            return;
        }
        let hf = self.head_frame_rect;
        let pad = 4.0_f32;
        let vp_pos = Pos2::new((hf.x as f32 - pad).max(0.0), (hf.y as f32 - pad).max(0.0));
        let vp_size = Vec2::new(hf.w as f32 + pad * 2.0, hf.h as f32 + pad * 2.0);
        let viewport_id = ViewportId::from_hash_of("alurstudio_screen_record_head_frame");
        let builder = ViewportBuilder::default()
            .with_title(RECORD_HEAD_FRAME_VIEWPORT_TITLE)
            .with_position([vp_pos.x, vp_pos.y])
            .with_inner_size([vp_size.x, vp_size.y])
            .with_visible(self.head_frame_viewport_revealed)
            .with_decorations(false)
            .with_has_shadow(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_taskbar(false)
            .with_resizable(false);

        let exclude_from_capture = !matches!(
            self.phase,
            ScreenRecorderPhase::HoverWindow | ScreenRecorderPhase::SelectingRegion
        );
        let area_owner_hwnd = self.area_affinity_state.0;
        let mut affinity_state = self.head_frame_affinity_state;
        let mut owner_bound = self.head_frame_owner_bound;
        let mut transitions_hwnd = self.head_frame_transitions_hwnd;
        let mut head_frame_revealed = self.head_frame_viewport_revealed;
        let mut head_frame_rgn_cache = self.head_frame_rgn_cache.take();
        let mut cancel_requested = false;

        ctx.show_viewport_immediate(viewport_id, builder, |vui, _class| {
            transitions_hwnd = configure_overlay_window_no_transitions(
                RECORD_HEAD_FRAME_VIEWPORT_TITLE,
                transitions_hwnd,
            );
            affinity_state = set_window_capture_exclusion(
                RECORD_HEAD_FRAME_VIEWPORT_TITLE,
                exclude_from_capture,
                affinity_state,
            );
            owner_bound = set_window_owner_above(
                RECORD_HEAD_FRAME_VIEWPORT_TITLE,
                area_owner_hwnd,
                owner_bound,
            );
            let frame = egui::Frame::NONE
                .fill(Color32::TRANSPARENT)
                .stroke(Stroke::NONE)
                .inner_margin(Margin::ZERO);
            egui::CentralPanel::default().frame(frame).show(vui, |ui| {
                let full = ui.max_rect();
                ui.set_min_size(full.size());
                if self.render_head_frame_canvas(ui, full, now, editor_icons, false) {
                    cancel_requested = true;
                }
            });
            let rgn_hwnd = apply_window_region_by_title(
                RECORD_HEAD_FRAME_VIEWPORT_TITLE,
                &self.desired_head_frame_rgn,
                &mut head_frame_rgn_cache,
            );
            if !head_frame_revealed {
                vui.send_viewport_cmd(ViewportCommand::Visible(true));
                head_frame_revealed = true;
            }
            if affinity_state.0 == 0
                || rgn_hwnd == 0
                || transitions_hwnd == 0
                || (area_owner_hwnd != 0 && owner_bound.0 == 0)
            {
                vui.request_repaint();
            }
        });

        self.head_frame_affinity_state = affinity_state;
        self.head_frame_owner_bound = owner_bound;
        self.head_frame_transitions_hwnd = transitions_hwnd;
        self.head_frame_viewport_revealed = head_frame_revealed;
        self.head_frame_rgn_cache = head_frame_rgn_cache;
        if cancel_requested {
            self.cancel_all();
        }
    }

    /// Entry point invoked from `editor/mod.rs` each frame.
    pub(crate) fn show_all(
        &mut self,
        ctx: &egui::Context,
        now: f64,
        editor_icons: &EditorIconTextures,
        cleartype_text: &mut ClearTypeTextCache,
    ) -> ScreenRecorderOutcome {
        let mut outcome = ScreenRecorderOutcome::default();
        if !self.is_active() {
            return outcome;
        }
        self.tick_background(ctx, now, &mut outcome);
        if self.has_transparent_overlay_open() {
            self.show_record_area_overlay(ctx, now, cleartype_text);
        } else {
            self.area_affinity_state = (0, false);
            self.area_transitions_hwnd = 0;
            self.area_viewport_revealed = false;
            self.area_rgn_cache = None;
        }
        if self.is_head_frame_visible() {
            self.show_head_frame_window(ctx, now, editor_icons);
        } else {
            self.head_frame_affinity_state = (0, false);
            self.head_frame_owner_bound = (0, 0);
            self.head_frame_transitions_hwnd = 0;
            self.head_frame_viewport_revealed = false;
            self.head_frame_rgn_cache = None;
        }
        if self.is_control_panel_visible() {
            self.show_record_control_panel(ctx, now, editor_icons, cleartype_text);
        } else {
            self.panel_affinity_state = (0, false);
            self.panel_owner_bound = (0, 0);
            self.panel_transitions_hwnd = 0;
            self.panel_viewport_revealed = false;
            self.panel_rgn_cache = None;
        }
        if self.phase == ScreenRecorderPhase::ReviewModal {
            crate::screen_recorder_review::show_review_modal_viewport(
                self,
                ctx,
                editor_icons,
                cleartype_text,
                &mut outcome,
            );
        }
        outcome
    }
}

/// Converts a logical viewport-local `Rect` to physical Win32 `(x, y, w, h)` pixels for `SetWindowRgn`.
fn rect_to_phys(r: Rect, ppp: f32) -> (i32, i32, i32, i32) {
    let x1 = (r.min.x * ppp).round() as i32;
    let y1 = (r.min.y * ppp).round() as i32;
    let x2 = (r.max.x * ppp).round() as i32;
    let y2 = (r.max.y * ppp).round() as i32;
    (x1, y1, (x2 - x1).max(1), (y2 - y1).max(1))
}

/// Computes 4 exact border strips around `sel` (clamped inside `full` so fullscreen capture still
/// renders a crisp `1px` white outline along all 4 monitor edges).
fn compute_record_border_strips_logical(sel: Rect, full: Rect, thickness: f32) -> [Rect; 4] {
    let t = thickness.max(1.0);
    let x0 = (sel.min.x - t).max(full.min.x);
    let x1 = (sel.max.x + t).min(full.max.x);
    let top_y0 = (sel.min.y - t).max(full.min.y);
    let top_y1 = (top_y0 + t).min(full.max.y);
    let bot_y1 = (sel.max.y + t).min(full.max.y);
    let bot_y0 = (bot_y1 - t).max(full.min.y);
    let left_x1 = (x0 + t).min(full.max.x);
    let right_x0 = (x1 - t).max(full.min.x);
    [
        Rect::from_min_max(Pos2::new(x0, top_y0), Pos2::new(x1, top_y1)),
        Rect::from_min_max(Pos2::new(x0, bot_y0), Pos2::new(x1, bot_y1)),
        Rect::from_min_max(Pos2::new(x0, top_y1), Pos2::new(left_x1, bot_y0)),
        Rect::from_min_max(Pos2::new(right_x0, top_y1), Pos2::new(x1, bot_y0)),
    ]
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

fn hit_test_resize_handle(
    sel: Rect,
    pos: Pos2,
    spec: VeBoxFrameSpec,
) -> Option<ScreenRecordHandle> {
    let half_w = spec.dot_width * 0.5 + 3.0;
    let half_len = spec.dot_length * 0.5 + 3.0;
    for (handle, center) in handle_positions(sel) {
        let hit = match handle {
            ScreenRecordHandle::TopLeft
            | ScreenRecordHandle::TopRight
            | ScreenRecordHandle::BottomRight
            | ScreenRecordHandle::BottomLeft => {
                spec.show_corners && center.distance(pos) <= half_w
            }
            ScreenRecordHandle::Top | ScreenRecordHandle::Bottom => {
                spec.show_side_pills
                    && Rect::from_center_size(center, Vec2::new(half_len * 2.0, half_w * 2.0))
                        .contains(pos)
            }
            ScreenRecordHandle::Left | ScreenRecordHandle::Right => {
                spec.show_side_pills
                    && Rect::from_center_size(center, Vec2::new(half_w * 2.0, half_len * 2.0))
                        .contains(pos)
            }
        };
        if hit {
            return Some(handle);
        }
    }
    None
}

/// Paints exact CapCut 10.0 `VEBoxFrame.qml:32-33, 482-676` solid pure-white handles:
/// - 4 corner circles: `16×16` (`radius: 8`), zero dark border rim
/// - 4 side capsules: `48×16` horizontal (`dotT`/`dotB`) & `16×48` vertical (`dotL`/`dotR`) (`radius: 8`).
fn paint_ve_box_frame_handles(painter: &egui::Painter, sel: Rect, spec: VeBoxFrameSpec) {
    let dot_w = spec.dot_width.max(VE_BOX_FRAME_DOT_WIDTH_PX);
    let dot_l = spec.dot_length.max(VE_BOX_FRAME_DOT_LENGTH_PX);
    let radius_px = (dot_w * 0.5).round() as u8;
    for (handle, center) in handle_positions(sel) {
        match handle {
            ScreenRecordHandle::TopLeft
            | ScreenRecordHandle::TopRight
            | ScreenRecordHandle::BottomRight
            | ScreenRecordHandle::BottomLeft => {
                if spec.show_corners {
                    painter.circle_filled(center, dot_w * 0.5, Color32::WHITE);
                }
            }
            ScreenRecordHandle::Top | ScreenRecordHandle::Bottom => {
                if spec.show_side_pills {
                    let r = Rect::from_center_size(center, Vec2::new(dot_l, dot_w));
                    painter.rect_filled(r, CornerRadius::same(radius_px), Color32::WHITE);
                }
            }
            ScreenRecordHandle::Left | ScreenRecordHandle::Right => {
                if spec.show_side_pills {
                    let r = Rect::from_center_size(center, Vec2::new(dot_w, dot_l));
                    painter.rect_filled(r, CornerRadius::same(radius_px), Color32::WHITE);
                }
            }
        }
    }
}

/// Paints exact CapCut 10.0 `VEBoxFrame.qml:445-480` white `1px` dotted crosshair (`dashPattern: [1, 4]`).
fn paint_dotted_crosshair_line(painter: &egui::Painter, start: Pos2, end: Pos2, color: Color32) {
    let delta = end - start;
    let total = delta.length();
    if total < 2.0 {
        return;
    }
    let dir = delta / total;
    let dot = 1.5;
    let step = 5.0;
    let mut t = 0.0;
    while t < total {
        let seg_end = (t + dot).min(total);
        painter.add(Shape::line_segment(
            [start + dir * t, start + dir * seg_end],
            Stroke::new(1.0, color),
        ));
        t += step;
    }
}

fn truncate_label(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{collected}...")
    } else {
        collected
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
        let spec = box_frame_handle_spec(400, 300, false, false);
        assert_eq!(
            hit_test_resize_handle(sel, Pos2::new(100.0, 100.0), spec),
            Some(ScreenRecordHandle::TopLeft)
        );
        assert_eq!(
            hit_test_resize_handle(sel, Pos2::new(318.0, 100.0), spec),
            Some(ScreenRecordHandle::Top)
        );
        assert_eq!(
            hit_test_resize_handle(sel, Pos2::new(500.0, 400.0), spec),
            Some(ScreenRecordHandle::BottomRight)
        );
        assert_eq!(
            hit_test_resize_handle(sel, Pos2::new(100.0, 268.0), spec),
            Some(ScreenRecordHandle::Left)
        );
        assert_eq!(hit_test_resize_handle(sel, Pos2::new(300.0, 250.0), spec), None);
    }

    #[test]
    fn control_panel_visibility_hides_during_hover_drag_countdown_and_review() {
        let mut st = ScreenRecorderState::default();
        assert!(!st.is_control_panel_visible());
        st.phase = ScreenRecorderPhase::HoverWindow;
        assert!(st.has_transparent_overlay_open());
        assert!(!st.is_control_panel_visible());
        st.phase = ScreenRecorderPhase::SelectingRegion;
        assert!(st.is_control_panel_visible());
        assert_eq!(st.current_panel_width(), 350.0);
        st.drag_mode = Some(AreaDragMode::Move {
            anchor_pointer: Pos2::ZERO,
            initial_rect: st.capture_rect,
        });
        assert!(!st.is_control_panel_visible());
        st.drag_mode = None;
        st.start_countdown(5.0);
        assert!(!st.is_control_panel_visible());
        st.phase = ScreenRecorderPhase::Recording;
        assert!(st.is_control_panel_visible());
        assert_eq!(st.current_panel_width(), 429.0);
        st.phase = ScreenRecorderPhase::Paused;
        assert!(st.is_control_panel_visible());
        st.phase = ScreenRecorderPhase::ReviewModal;
        assert!(!st.is_control_panel_visible());
    }

    #[test]
    fn blocks_editor_interaction_matches_capcut_transparent_input_phases() {
        let mut st = ScreenRecorderState::default();
        for (phase, expected_blocked) in [
            (ScreenRecorderPhase::Idle, false),
            (ScreenRecorderPhase::HoverWindow, true),
            (ScreenRecorderPhase::SelectingRegion, true),
            (ScreenRecorderPhase::Countdown, false),
            (ScreenRecorderPhase::Recording, false),
            (ScreenRecorderPhase::Paused, false),
            (ScreenRecorderPhase::Finalizing, true),
            (ScreenRecorderPhase::ReviewModal, true),
        ] {
            st.phase = phase;
            assert_eq!(
                st.blocks_editor_interaction(),
                expected_blocked,
                "phase {phase:?} must have blocks_editor_interaction == {expected_blocked}"
            );
        }
    }

    #[test]
    fn capcut_10_2_camera_popup_recording_mode_and_head_frame_controls() {
        let ctx = egui::Context::default();
        let icons = EditorIconTextures::load(&ctx);
        let mut ct = ClearTypeTextCache::default();
        let mut st = ScreenRecorderState::default();
        st.phase = ScreenRecorderPhase::SelectingRegion;
        st.devices.cameras = vec!["HD Webcam".to_string()];
        st.selected_camera = Some("HD Webcam".to_string());
        st.device_popup = PanelDevicePopup::Camera;
        st.camera_mode = ScreenRecordCameraMode::SeparateTracks;

        // 1. Render Camera popup and click `"Camera & screen single track"`
        let pop_h = compute_device_popup_height(PanelDevicePopup::Camera, 1, 0);
        let panel_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(350.0, pop_h + 8.0 + 60.0));
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(panel_rect),
                time: Some(1.0),
                ..Default::default()
            },
            |ui| {
                let _ = st.render_record_control_panel_contents(
                    ui,
                    panel_rect,
                    1.0,
                    &icons,
                    &mut ct,
                    false,
                );
            },
        );
        out.textures_delta.clear();
        let single_rect = ctx
            .read_response(egui::Id::NULL.with("rec_mode_single"))
            .expect("single track radio row must exist")
            .rect;
        let click_single = vec![
            egui::Event::PointerMoved(single_rect.center()),
            egui::Event::PointerButton {
                pos: single_rect.center(),
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos: single_rect.center(),
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ];
        let mut out2 = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(panel_rect),
                time: Some(1.1),
                events: click_single,
                ..Default::default()
            },
            |ui| {
                let _ = st.render_record_control_panel_contents(
                    ui,
                    panel_rect,
                    1.1,
                    &icons,
                    &mut ct,
                    false,
                );
            },
        );
        out2.textures_delta.clear();
        assert_eq!(st.camera_mode, ScreenRecordCameraMode::SingleTrack);
        assert_eq!(st.device_popup, PanelDevicePopup::None);

        // 2. Render `HeadFrameWindow` hover controls: switch Circle -> Rectangle, then Close!
        st.camera_enabled = true;
        st.head_frame_shape = HeadFrameShape::Circle;
        assert!(st.is_head_frame_visible());
        let hf_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(248.0, 248.0));
        let mut out3 = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(hf_rect),
                time: Some(2.0),
                ..Default::default()
            },
            |ui| {
                let _ = st.render_head_frame_canvas(ui, hf_rect, 2.0, &icons, true);
            },
        );
        out3.textures_delta.clear();
        let rect_btn = ctx
            .read_response(egui::Id::NULL.with("screen_rec_head_rect"))
            .expect("HeadFrame Rectangle button must exist")
            .rect;
        let close_btn = ctx
            .read_response(egui::Id::NULL.with("screen_rec_head_close"))
            .expect("HeadFrame Close button must exist")
            .rect;
        let click_at = |p: Pos2| {
            vec![
                egui::Event::PointerMoved(p),
                egui::Event::PointerButton {
                    pos: p,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos: p,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        };
        let mut out4 = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(hf_rect),
                time: Some(2.1),
                events: click_at(rect_btn.center()),
                ..Default::default()
            },
            |ui| {
                let _ = st.render_head_frame_canvas(ui, hf_rect, 2.1, &icons, true);
            },
        );
        out4.textures_delta.clear();
        assert_eq!(st.head_frame_shape, HeadFrameShape::Rectangle);

        let mut out5 = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(hf_rect),
                time: Some(2.2),
                events: click_at(close_btn.center()),
                ..Default::default()
            },
            |ui| {
                let _ = st.render_head_frame_canvas(ui, hf_rect, 2.2, &icons, true);
            },
        );
        out5.textures_delta.clear();
        assert!(!st.camera_enabled);
        assert!(!st.is_head_frame_visible());
    }

    #[test]
    fn static_desktop_image_and_hardware_window_region_shapes_cover_all_phases() {
        let ctx = egui::Context::default();
        let icons = EditorIconTextures::load(&ctx);
        let mut ct = ClearTypeTextCache::default();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1920.0, 1080.0));

        let mut st = ScreenRecorderState::default();
        st.screen_size_logical = (1920.0, 1080.0);
        st.capture_rect = ScreenRecordRect::new(271, 121, 1268, 650);
        st.hovered_window_rect = st.capture_rect;
        // Seed a synthetic non-black desktop snapshot to verify `staticImage` upload + draw.
        st.static_desktop_frame = Some(RgbaFrame {
            width: 4,
            height: 4,
            rgba: vec![120, 160, 200, 255].repeat(16),
        });
        st.phase = ScreenRecorderPhase::HoverWindow;

        let run_area = |st: &mut ScreenRecorderState, ct: &mut ClearTypeTextCache, t: f64| {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    time: Some(t),
                    ..Default::default()
                },
                |ui| {
                    let _ = st.render_record_area_canvas(ui, screen, t, ct);
                },
            );
            out.textures_delta.clear();
            out.shapes
        };

        // 1. HoverWindow: uploads `static_desktop_texture`, draws full-screen textured mesh, `FullRect` region.
        let hover_shapes = run_area(&mut st, &mut ct, 1.0);
        assert!(st.static_desktop_frame.is_none(), "CPU copy must be released after GPU upload");
        assert!(st.static_desktop_texture.is_some());
        assert_eq!(st.desired_area_rgn, WindowRegionShape::FullRect);
        assert!(
            hover_shapes
                .iter()
                .any(|cs| matches!(&cs.shape, egui::Shape::Mesh(m) if m.texture_id == st.static_desktop_texture.as_ref().unwrap().id())),
            "HoverWindow must paint static desktop image underneath masks"
        );

        // 2. SelectingRegion: stays `FullRect` with `static_desktop_texture` backing.
        st.phase = ScreenRecorderPhase::SelectingRegion;
        let _ = run_area(&mut st, &mut ct, 1.5);
        assert_eq!(st.desired_area_rgn, WindowRegionShape::FullRect);

        // 3. Countdown: switches to `RecordFrameCutout` WITH centered `240×240` countdown circle!
        st.start_countdown(2.0);
        let _ = run_area(&mut st, &mut ct, 2.2);
        match &st.desired_area_rgn {
            WindowRegionShape::RecordFrameCutout {
                border_strips,
                badge_rect,
                countdown_circle,
            } => {
                assert!(border_strips.iter().all(|&(_, _, w, h)| w > 0 && h > 0));
                assert!(badge_rect.2 >= 50 && badge_rect.3 == 25);
                let (cx, cy, r) = countdown_circle.expect("countdown circle must be present at t=2.2s");
                assert_eq!((cx, cy), (905, 446));
                assert_eq!(r, 120);
            }
            other => panic!("expected RecordFrameCutout during Countdown, got {other:?}"),
        }

        // 4. Recording: switches to `RecordFrameCutout` with `countdown_circle == None` (hollow live frame!).
        st.phase = ScreenRecorderPhase::Recording;
        let _ = run_area(&mut st, &mut ct, 5.5);
        match &st.desired_area_rgn {
            WindowRegionShape::RecordFrameCutout {
                countdown_circle, ..
            } => assert!(countdown_circle.is_none()),
            other => panic!("expected RecordFrameCutout during Recording, got {other:?}"),
        }

        // 5. VideoRecordPanel: 1 rounded rect when popup closed, 2 rounded rects (gap excluded!) when Camera popup open.
        st.phase = ScreenRecorderPhase::SelectingRegion;
        st.device_popup = PanelDevicePopup::None;
        let closed_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(350.0, 60.0));
        let mut out_p1 = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(closed_rect),
                time: Some(6.0),
                ..Default::default()
            },
            |ui| {
                let _ = st.render_record_control_panel_contents(ui, closed_rect, 6.0, &icons, &mut ct, false);
            },
        );
        out_p1.textures_delta.clear();
        assert_eq!(
            st.desired_panel_rgn,
            WindowRegionShape::RoundedRects(vec![(0, 0, 350, 60, 12)])
        );

        st.device_popup = PanelDevicePopup::Camera;
        let pop_h = compute_device_popup_height(PanelDevicePopup::Camera, 0, 0);
        let open_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(350.0, pop_h + 8.0 + 60.0));
        let mut out_p2 = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(open_rect),
                time: Some(6.1),
                ..Default::default()
            },
            |ui| {
                let _ = st.render_record_control_panel_contents(ui, open_rect, 6.1, &icons, &mut ct, false);
            },
        );
        out_p2.textures_delta.clear();
        match &st.desired_panel_rgn {
            WindowRegionShape::RoundedRects(rects) => {
                assert_eq!(rects.len(), 2, "open popup must produce 2 separate rounded rects leaving 8px gap transparent");
                assert_eq!(rects[0].4, 8);
                assert_eq!(rects[1].4, 12);
            }
            other => panic!("expected RoundedRects for VideoRecordPanel, got {other:?}"),
        }

        // 6. HeadFrameWindow: unhovered Circle -> pure ellipse, hovered Circle -> ellipse + border + 4 dots + pill.
        st.camera_enabled = true;
        st.head_frame_shape = HeadFrameShape::Circle;
        let hf_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(248.0, 248.0));
        let mut out_hf1 = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(hf_rect),
                time: Some(7.0),
                ..Default::default()
            },
            |ui| {
                let _ = st.render_head_frame_canvas(ui, hf_rect, 7.0, &icons, false);
            },
        );
        out_hf1.textures_delta.clear();
        match &st.desired_head_frame_rgn {
            WindowRegionShape::HeadFrame {
                inner,
                is_circle,
                hover_border_strips,
                hover_corner_dots,
                hover_pill,
                ..
            } => {
                assert_eq!(*inner, (4, 4, 240, 240));
                assert!(*is_circle);
                assert!(hover_border_strips.is_none());
                assert!(hover_corner_dots.is_none());
                assert!(hover_pill.is_none());
            }
            other => panic!("expected HeadFrame shape, got {other:?}"),
        }

        let mut out_hf2 = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(hf_rect),
                time: Some(7.1),
                ..Default::default()
            },
            |ui| {
                let _ = st.render_head_frame_canvas(ui, hf_rect, 7.1, &icons, true);
            },
        );
        out_hf2.textures_delta.clear();
        assert!(
            matches!(
                st.desired_head_frame_rgn,
                WindowRegionShape::HeadFrame {
                    hover_border_strips: Some(_),
                    hover_corner_dots: Some(_),
                    hover_pill: Some(_),
                    ..
                }
            )
        );
    }

    #[test]
    fn zero_blink_reveal_flags_preupload_and_anti_directflip_clip_region() {
        let ctx = egui::Context::default();
        let mut ct = ClearTypeTextCache::default();
        let mut st = ScreenRecorderState::default();

        // Opening region selector keeps all overlay viewports hidden on Frame 0 until post-swap
        // reveal and pre-registers `static_desktop_texture` before `RecordArea` spawns.
        st.open_region_selector(&ctx);
        assert_eq!(st.phase, ScreenRecorderPhase::HoverWindow);
        assert!(!st.area_viewport_revealed);
        assert!(!st.panel_viewport_revealed);
        assert!(!st.head_frame_viewport_revealed);
        #[cfg(target_os = "windows")]
        assert!(
            st.static_desktop_texture.is_some(),
            "open_region_selector must pre-upload static desktop snapshot before viewport creation"
        );

        // Live `+1px` anti-DirectFlip viewport (`1920×1081`) must clip `desired_area_rgn` back to
        // exact monitor bounds `(0, 0, 1920, 1080, 0)` in both `HoverWindow` and `SelectingRegion`.
        st.screen_size_logical = (1920.0, 1080.0);
        st.hovered_window_rect = ScreenRecordRect::new(260, 180, 1268, 650);
        st.capture_rect = st.hovered_window_rect;
        let padded = Rect::from_min_size(Pos2::ZERO, Vec2::new(1920.0, 1081.0));
        let mut out1 = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(padded),
                time: Some(1.0),
                ..Default::default()
            },
            |ui| {
                let _ = st.render_record_area_canvas(ui, padded, 1.0, &mut ct);
            },
        );
        out1.textures_delta.clear();
        assert_eq!(
            st.desired_area_rgn,
            WindowRegionShape::RoundedRects(vec![(0, 0, 1920, 1080, 0)])
        );

        st.phase = ScreenRecorderPhase::SelectingRegion;
        let mut out2 = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(padded),
                time: Some(1.2),
                ..Default::default()
            },
            |ui| {
                let _ = st.render_record_area_canvas(ui, padded, 1.2, &mut ct);
            },
        );
        out2.textures_delta.clear();
        assert_eq!(
            st.desired_area_rgn,
            WindowRegionShape::RoundedRects(vec![(0, 0, 1920, 1080, 0)])
        );

        // Simulate revealed viewports, then confirm `cancel_all()` resets every reveal gate cleanly.
        st.area_viewport_revealed = true;
        st.panel_viewport_revealed = true;
        st.head_frame_viewport_revealed = true;
        st.cancel_all();
        assert_eq!(st.phase, ScreenRecorderPhase::Idle);
        assert!(!st.area_viewport_revealed);
        assert!(!st.panel_viewport_revealed);
        assert!(!st.head_frame_viewport_revealed);
        assert_eq!(
            configure_overlay_window_no_transitions("__alurstudio_nonexistent_overlay__", 0),
            0
        );
    }
}
