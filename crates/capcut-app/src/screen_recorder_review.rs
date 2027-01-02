//! CapCut Desktop 10.2.0.4372 `RecordPlaybackWindow.qml` (`Screen recording` modal):
//! - `600×731` frameless rounded modal (`LVColor.Black1` `#1B1B1C`, `36px` draggable title bar)
//! - Live 16:9 video preview stage with in-process MF frame decode + synchronized audio playback
//! - Filmstrip thumbnail bar (`height: 26`, `radius: 4`) with dimmed out-of-range masks,
//!   draggable `rangeSliderLeft` / `rangeSliderRight` (`12×28`), and `5px` white playhead
//! - Centered transport `▶`/`⏸` + `HH:MM:SS:FF / HH:MM:SS:FF`
//! - `Download` (native Windows Explorer `Select Folder` + trim export + reveal in Explorer)
//! - `Edit more` (`#00C1CD`, trim export if needed + single-track or dual-track Timeline import)
//! - `✦ Recommended tools for your recording` dynamic 4-bucket row (`Auto captions`, `Retouch`,
//!   `Enhance voice`, `Change voice`, `Text to speech`).

use std::path::PathBuf;
use std::sync::mpsc;

use capcut_core::editor::{ImportedMediaAsset, MediaAssetKind};
use eframe::egui::{
    self, Color32, ColorImage, CornerRadius, CursorIcon, Margin, Pos2, Rect, Sense, Stroke,
    StrokeKind, TextureOptions, Vec2, ViewportBuilder, ViewportCommand, ViewportId,
};
use media::RgbaFrame;
use timeline::{
    SCREEN_RECORD_DEFAULT_FPS, SCREEN_RECORD_DOWNLOAD_BTN, SCREEN_RECORD_EDIT_MORE_BTN,
    SCREEN_RECORD_MODAL_TITLE, SCREEN_RECORD_RECOMMENDED_TITLE, ScreenRecordRecommendedTool,
    compute_trim_range, format_playback_timecode, recommended_tools_for_recording,
};

use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::editor_icons::EditorIconTextures;
use crate::media_playback::VideoPlaybackEngine;
use crate::screen_recorder_engine::{
    decode_review_preview_frame, default_download_dir, download_subfolder_name,
    export_trimmed_recording, extract_filmstrip_thumbnails, next_recording_filename,
    reveal_recording_in_explorer,
};
use crate::screen_recorder_ui::{
    RECORD_REVIEW_VIEWPORT_TITLE, ReviewModalState, ScreenRecordEditAction, ScreenRecorderOutcome,
    ScreenRecorderState,
};

/// Result emitted from rendering `RecordPlaybackWindow` contents.
#[derive(Default)]
pub(crate) struct ReviewUiFrameAction {
    pub close_modal: bool,
    pub toast: Option<String>,
    pub edit_action: Option<ScreenRecordEditAction>,
}

/// Starts async filmstrip thumbnail decoding & frame-0 preview decode when a recording finishes.
pub(crate) fn kick_off_review_decoders(review: &mut ReviewModalState, ctx: &egui::Context) {
    let path = review.recording.path.clone();
    let dur = review.recording.duration_secs;
    let src_w = review.recording.width;
    let src_h = review.recording.height;

    if review.filmstrip_rx.is_none() && review.filmstrip_textures.is_empty() {
        let (tx, rx) = mpsc::channel();
        review.filmstrip_rx = Some(rx);
        let repaint = ctx.clone();
        let p = path.clone();
        std::thread::spawn(move || {
            let tiles = extract_filmstrip_thumbnails(&p, dur, 10);
            let _ = tx.send(tiles);
            repaint.request_repaint();
        });
    }

    if review.last_decoded_secs < 0.0 && review.preview_texture.is_none() {
        request_preview_frame_decode(review, ctx, 0.0, src_w, src_h);
    }
}

fn request_preview_frame_decode(
    review: &mut ReviewModalState,
    ctx: &egui::Context,
    time_secs: f64,
    src_w: u32,
    src_h: u32,
) {
    if review.preview_rx.is_some() {
        return;
    }
    let path = review.recording.path.clone();
    let (tx, rx) = mpsc::channel();
    review.preview_rx = Some(rx);
    review.last_decoded_secs = time_secs;
    let repaint = ctx.clone();
    std::thread::spawn(move || {
        let frame = decode_review_preview_frame(&path, time_secs, src_w, src_h);
        let _ = tx.send(frame);
        repaint.request_repaint();
    });
}

fn rgba_frame_to_color_image(frame: &RgbaFrame) -> ColorImage {
    ColorImage::from_rgba_unmultiplied([frame.width as usize, frame.height as usize], &frame.rgba)
}

/// Polls background decode/download/edit-more channels and advances live review playback.
pub(crate) fn poll_review_modal_async(
    review: &mut ReviewModalState,
    ctx: &egui::Context,
    dt: f64,
    out: &mut ReviewUiFrameAction,
) {
    if let Some(rx) = &review.filmstrip_rx {
        if let Ok(frames) = rx.try_recv() {
            review.filmstrip_rx = None;
            review.filmstrip_textures = frames
                .iter()
                .enumerate()
                .map(|(idx, f)| {
                    ctx.load_texture(
                        format!("screen_rec_filmstrip_{idx}"),
                        rgba_frame_to_color_image(f),
                        TextureOptions::LINEAR,
                    )
                })
                .collect();
        }
    }

    if let Some(rx) = &review.preview_rx {
        if let Ok(frame_opt) = rx.try_recv() {
            review.preview_rx = None;
            if let Some(frame) = frame_opt {
                review.preview_texture = Some(ctx.load_texture(
                    "screen_rec_review_preview",
                    rgba_frame_to_color_image(&frame),
                    TextureOptions::LINEAR,
                ));
            }
        }
    }

    if let Some(rx) = &review.download_rx {
        if let Ok(res) = rx.try_recv() {
            review.download_rx = None;
            review.busy_label = None;
            match res {
                Ok(saved_path) => {
                    reveal_recording_in_explorer(&saved_path);
                    let name = saved_path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("recording.mp4");
                    out.toast = Some(format!("Saved {name}"));
                }
                Err(err) => {
                    if !err.is_empty() {
                        out.toast = Some(err);
                    }
                }
            }
        }
    }

    if let Some(rx) = &review.edit_more_rx {
        if let Ok(res) = rx.try_recv() {
            review.edit_more_rx = None;
            review.busy_label = None;
            match res {
                Ok((final_path, final_cam_path, tool)) => {
                    let trim = compute_trim_range(
                        review.left_frac,
                        review.right_frac,
                        review.recording.duration_secs,
                        0.2,
                    );
                    out.edit_action = Some(ScreenRecordEditAction {
                        path: final_path,
                        duration_secs: trim.trimmed_secs.max(0.2),
                        width: review.recording.width,
                        height: review.recording.height,
                        fps: review.recording.fps,
                        camera_path: final_cam_path,
                        camera_rect_norm: review.recording.camera_rect_norm,
                        camera_is_circle: review.recording.camera_is_circle,
                        recommended_tool: tool,
                    });
                    out.close_modal = true;
                }
                Err(err) => {
                    out.toast = Some(err);
                }
            }
        }
    }

    let trim = compute_trim_range(
        review.left_frac,
        review.right_frac,
        review.recording.duration_secs,
        0.2,
    );
    review.left_frac = trim.left_frac;
    review.right_frac = trim.right_frac;
    review.playhead_secs = review.playhead_secs.clamp(trim.start_secs, trim.end_secs);

    if review.playing {
        if review.playback.is_none() && review.recording.path.exists() {
            if review.playhead_secs >= trim.end_secs - 0.05 {
                review.playhead_secs = trim.start_secs;
            }
            start_review_playback(review, review.playhead_secs, ctx);
        }
        if let Some(ref engine) = review.playback {
            let upd = engine.poll();
            if let Some(img) = upd.frame {
                review.preview_texture = Some(ctx.load_texture(
                    "screen_rec_review_preview",
                    img,
                    TextureOptions::LINEAR,
                ));
            }
            review.playhead_secs = upd.current_time_secs.clamp(trim.start_secs, trim.end_secs);
            review.last_decoded_secs = review.playhead_secs;
            if upd.finished || upd.current_time_secs >= trim.end_secs - 0.03 {
                review.playhead_secs = trim.start_secs;
                review.stop_audio_playback();
                if review.recording.path.exists() {
                    start_review_playback(review, trim.start_secs, ctx);
                }
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        } else {
            // Fallback for headless tests with non-existent synthetic recording paths.
            review.playhead_secs += dt.clamp(0.0, 0.25);
            if review.playhead_secs >= trim.end_secs {
                review.playhead_secs = trim.start_secs;
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }
    } else {
        if review.playback.is_some() {
            review.stop_audio_playback();
        }
        if (review.playhead_secs - review.last_decoded_secs).abs() >= 0.04 {
            request_preview_frame_decode(
                review,
                ctx,
                review.playhead_secs,
                review.recording.width,
                review.recording.height,
            );
        }
    }
}

fn start_review_playback(review: &mut ReviewModalState, start_secs: f64, ctx: &egui::Context) {
    review.stop_audio_playback();
    let Some(path_str) = review.recording.path.to_str().map(ToOwned::to_owned) else {
        return;
    };
    let file_name = review
        .recording
        .path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("recording.mp4")
        .to_string();
    let asset = ImportedMediaAsset {
        id: 0x5245_4301,
        path: path_str,
        file_name,
        kind: MediaAssetKind::Video,
        duration_secs: review.recording.duration_secs.max(0.2),
        width: review.recording.width.max(2),
        height: review.recording.height.max(2),
        fps: review.recording.fps.clamp(15.0, 60.0),
        created_at_unix_ms: 0,
    };
    // CapCut `RecordPlaybackWindow` plays synchronized video + audio via in-process MF + waveOut.
    let engine = VideoPlaybackEngine::start(&asset, start_secs.max(0.0), (720, 480), ctx.clone());
    if !review.recording.has_audio_stream {
        engine.set_audio_gain(0.0);
    }
    review.playback = Some(engine);
}

/// Shows CapCut 10.0 `RecordPlaybackWindow.qml` (`600×731`) as an independent native modal window.
pub(crate) fn show_review_modal_viewport(
    recorder: &mut ScreenRecorderState,
    ctx: &egui::Context,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    outcome: &mut ScreenRecorderOutcome,
) {
    let (sw, sh) = recorder.screen_size_logical;
    let Some(review) = recorder.review.as_mut() else {
        return;
    };

    kick_off_review_decoders(review, ctx);

    let modal_w = 600.0_f32.min((sw - 40.0).max(420.0));
    let modal_h = 731.0_f32.min((sh - 48.0).max(520.0));
    let pos_x = ((sw - modal_w) * 0.5).max(0.0).round();
    let pos_y = ((sh - modal_h) * 0.5).max(0.0).round();

    let viewport_id = ViewportId::from_hash_of("alurstudio_screen_record_review_modal");
    let builder = ViewportBuilder::default()
        .with_title(RECORD_REVIEW_VIEWPORT_TITLE)
        .with_position([pos_x, pos_y])
        .with_inner_size([modal_w, modal_h])
        .with_min_inner_size([modal_w, modal_h])
        .with_visible(review.viewport_revealed)
        .with_resizable(false)
        .with_decorations(false)
        .with_transparent(false);

    let mut frame_action = ReviewUiFrameAction::default();
    let mut configured_hwnd = review.dwm_hwnd;
    let mut modal_revealed = review.viewport_revealed;

    ctx.show_viewport_immediate(viewport_id, builder, |vui, _class| {
        configured_hwnd = crate::app::configure_modal_windows_surface(
            RECORD_REVIEW_VIEWPORT_TITLE,
            configured_hwnd,
        );
        if vui.input(|i| i.viewport().close_requested() || i.key_pressed(egui::Key::Escape)) {
            frame_action.close_modal = true;
        }
        if vui.input(|i| i.key_pressed(egui::Key::Space)) {
            review.playing = !review.playing;
            if !review.playing {
                review.stop_audio_playback();
            }
        }
        let dt = vui.input(|i| i.stable_dt as f64);
        poll_review_modal_async(review, vui, dt, &mut frame_action);

        let bg = Color32::from_rgb(0x1B, 0x1B, 0x1C); // `LVColor.Black1`
        let frame = egui::Frame::NONE
            .fill(bg)
            .stroke(Stroke::NONE)
            .inner_margin(Margin::ZERO);
        egui::CentralPanel::default().frame(frame).show(vui, |ui| {
            let full = ui.max_rect();
            ui.set_min_size(full.size());
            render_review_modal_contents(
                ui,
                full,
                review,
                editor_icons,
                cleartype_text,
                true,
                &mut frame_action,
            );
        });
        if !modal_revealed {
            vui.send_viewport_cmd(eframe::egui::ViewportCommand::Visible(true));
            modal_revealed = true;
        }
    });

    review.dwm_hwnd = configured_hwnd;
    review.viewport_revealed = modal_revealed;

    if let Some(msg) = frame_action.toast {
        outcome.toast = Some(msg);
    }
    if let Some(action) = frame_action.edit_action {
        outcome.edit_action = Some(action);
    }
    if frame_action.close_modal {
        recorder.cancel_all();
    }
}

/// Renders the full interior of CapCut 10.0 `RecordPlaybackWindow.qml` inside `full`.
/// Reusable both in the live secondary viewport and in headless egui parity tests.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_review_modal_contents(
    ui: &mut egui::Ui,
    full: Rect,
    review: &mut ReviewModalState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    allow_window_drag: bool,
    out: &mut ReviewUiFrameAction,
) {
    let bg = Color32::from_rgb(0x1B, 0x1B, 0x1C); // `LVColor.Black1`
    let title_bg = Color32::from_rgb(0x30, 0x30, 0x30); // `LVColor.Fill_Background_Level4`
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let dur = review.recording.duration_secs.max(0.1);
    let fps = review
        .recording
        .fps
        .round()
        .clamp(1.0, 120.0) as u32;
    let fps = if fps == 0 { SCREEN_RECORD_DEFAULT_FPS } else { fps };

    ui.painter().rect_filled(full, CornerRadius::ZERO, bg);

    // 1. Titlebar (`LVWindow.TitleBar`, `height: 36`, `#303030` + `1px` `#000000` bottom separator)
    let title_rect = Rect::from_min_size(full.min, Vec2::new(full.width(), 36.0));
    ui.painter()
        .rect_filled(title_rect, CornerRadius::ZERO, title_bg);
    ui.painter().line_segment(
        [
            Pos2::new(title_rect.min.x, title_rect.max.y),
            Pos2::new(title_rect.max.x, title_rect.max.y),
        ],
        Stroke::new(1.0, Color32::BLACK),
    );

    let close_rect = Rect::from_min_size(
        Pos2::new(title_rect.max.x - 36.0, title_rect.min.y + 2.0),
        Vec2::splat(32.0),
    );
    if allow_window_drag {
        let drag_rect = Rect::from_min_max(
            title_rect.min,
            Pos2::new(close_rect.min.x, title_rect.max.y),
        );
        let drag_resp = ui.interact(
            drag_rect,
            egui::Id::NULL.with("screen_rec_modal_drag"),
            Sense::click_and_drag(),
        );
        if drag_resp.drag_started_by(egui::PointerButton::Primary) {
            ui.send_viewport_cmd(ViewportCommand::StartDrag);
        }
    }

    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(title_rect.min.x + 10.0, title_rect.center().y),
        SCREEN_RECORD_MODAL_TITLE,
        11.0,
        CtWeight::SemiBold,
        Color32::from_rgb(0xD4, 0xD4, 0xD4), // `LVColor.Grey5`
        title_bg,
    );

    let close_resp = ui.interact(
        close_rect,
        egui::Id::NULL.with("screen_rec_modal_close"),
        Sense::click(),
    );
    if close_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter().rect_filled(
            close_rect,
            CornerRadius::same(6),
            Color32::from_rgba_unmultiplied(255, 255, 255, 18),
        );
    }
    let cc = close_rect.center();
    let arm = 4.8;
    let close_stroke = Stroke::new(1.2, Color32::from_rgb(0x99, 0x99, 0x99));
    ui.painter()
        .line_segment([Pos2::new(cc.x - arm, cc.y - arm), Pos2::new(cc.x + arm, cc.y + arm)], close_stroke);
    ui.painter()
        .line_segment([Pos2::new(cc.x + arm, cc.y - arm), Pos2::new(cc.x - arm, cc.y + arm)], close_stroke);
    if close_resp.clicked() {
        out.close_modal = true;
    }

    // Main content column (`left/right: 22`, `top: 22`, `bottom: 20`, `RecordPlaybackWindow.qml:128-137`)
    let content = Rect::from_min_max(
        Pos2::new(full.min.x + 22.0, title_rect.max.y + 22.0),
        Pos2::new(full.max.x - 22.0, full.max.y - 20.0),
    );

    // Bottom-anchored layout matching `RecordPlaybackWindow.qml:443-608`:
    // Recommended card (`108`) <- `12` <- Guide title (`18`) <- `16` <- Divider (`1`)
    // <- `16` <- Download/Edit more (`36`) <- `16` <- Transport (`20`) <- `10` <- Filmstrip (`26`)
    // <- `14` <- Player stage (`#262626` matte fills remaining height!)
    let card_h = 108.0_f32;
    let card_rect = Rect::from_min_max(
        Pos2::new(content.min.x, content.max.y - card_h),
        content.max,
    );
    let guide_rect = Rect::from_min_size(
        Pos2::new(content.min.x, card_rect.min.y - 12.0 - 18.0),
        Vec2::new(content.width(), 18.0),
    );
    let divider_y = guide_rect.min.y - 16.0;
    let action_row_rect = Rect::from_min_size(
        Pos2::new(content.min.x, divider_y - 16.0 - 36.0),
        Vec2::new(content.width(), 36.0),
    );
    let transport_rect = Rect::from_min_size(
        Pos2::new(content.min.x, action_row_rect.min.y - 16.0 - 20.0),
        Vec2::new(content.width(), 20.0),
    );
    let filmstrip_rect = Rect::from_min_size(
        Pos2::new(content.min.x, transport_rect.min.y - 10.0 - 26.0),
        Vec2::new(content.width(), 26.0),
    );
    let player_rect = Rect::from_min_max(
        content.min,
        Pos2::new(content.max.x, (filmstrip_rect.min.y - 14.0).max(content.min.y + 120.0)),
    );

    // 2. Live Video Preview Stage (`#262626` CapCut 10.2 matte frame with fitted recording)
    let player_matte = Color32::from_rgb(0x26, 0x26, 0x26);
    ui.painter()
        .rect_filled(player_rect, CornerRadius::ZERO, player_matte);
    let player_resp = ui.interact(
        player_rect,
        egui::Id::NULL.with("screen_rec_player_stage"),
        Sense::click(),
    );
    if player_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if player_resp.clicked() {
        review.playing = !review.playing;
        if !review.playing {
            review.stop_audio_playback();
        }
    }

    if let Some(tex) = &review.preview_texture {
        let sz = tex.resolution_vec2();
        if sz.x > 0.0 && sz.y > 0.0 {
            let scale = (player_rect.width() / sz.x).min(player_rect.height() / sz.y);
            let draw_sz = Vec2::new((sz.x * scale).round(), (sz.y * scale).round());
            let draw_rect = Rect::from_center_size(player_rect.center(), draw_sz);
            ui.painter().image(tex.id(), draw_rect, uv, Color32::WHITE);
        }
    } else {
        cleartype_text.paint_center_w(
            ui,
            player_rect.center(),
            "Loading preview...",
            12.0,
            CtWeight::Regular,
            Color32::from_rgb(0x88, 0x88, 0x92),
            player_matte,
        );
    }

    // 3. Filmstrip Trim Scrubber (`height: 26`, `radius: 4`, flush `12×26` white range sliders)
    let handle_w = 12.0_f32;
    let track_rect = Rect::from_min_max(
        Pos2::new(filmstrip_rect.min.x + handle_w, filmstrip_rect.min.y),
        Pos2::new(filmstrip_rect.max.x - handle_w, filmstrip_rect.max.y),
    );
    let track_w = track_rect.width().max(24.0);
    ui.painter()
        .rect_filled(filmstrip_rect, CornerRadius::same(4), Color32::from_rgb(0x14, 0x14, 0x17));

    if !review.filmstrip_textures.is_empty() {
        let count = review.filmstrip_textures.len();
        let tile_w = track_w / count as f32;
        for (i, tex) in review.filmstrip_textures.iter().enumerate() {
            let tr = Rect::from_min_size(
                Pos2::new(track_rect.min.x + i as f32 * tile_w, track_rect.min.y),
                Vec2::new(tile_w + 0.5, track_rect.height()),
            );
            ui.painter().image(tex.id(), tr, uv, Color32::WHITE);
        }
    } else {
        ui.painter()
            .rect_filled(track_rect, CornerRadius::same(2), Color32::from_rgb(0x28, 0x28, 0x2E));
    }

    let trim = compute_trim_range(review.left_frac, review.right_frac, dur, 0.2);
    let left_x = track_rect.min.x + (trim.left_frac as f32) * track_w;
    let right_x = track_rect.min.x + (trim.right_frac as f32) * track_w;

    // Out-of-range dimmed masks (`rgba(0,0,0,153)`)
    let dim = Color32::from_rgba_unmultiplied(0, 0, 0, 153);
    if left_x > track_rect.min.x {
        ui.painter().rect_filled(
            Rect::from_min_max(track_rect.min, Pos2::new(left_x, track_rect.max.y)),
            CornerRadius::ZERO,
            dim,
        );
    }
    if right_x < track_rect.max.x {
        ui.painter().rect_filled(
            Rect::from_min_max(Pos2::new(right_x, track_rect.min.y), track_rect.max),
            CornerRadius::ZERO,
            dim,
        );
    }

    // Active range top/bottom `1px` crisp white border (`RecordPlaybackWindow.qml:300`)
    ui.painter().line_segment(
        [Pos2::new(left_x, track_rect.min.y + 0.5), Pos2::new(right_x, track_rect.min.y + 0.5)],
        Stroke::new(1.0, Color32::WHITE),
    );
    ui.painter().line_segment(
        [Pos2::new(left_x, track_rect.max.y - 0.5), Pos2::new(right_x, track_rect.max.y - 0.5)],
        Stroke::new(1.0, Color32::WHITE),
    );

    // Track scrubbing interaction (click/drag inside active filmstrip)
    let scrub_resp = ui.interact(
        track_rect,
        egui::Id::NULL.with("screen_rec_filmstrip_scrub"),
        Sense::click_and_drag(),
    );
    if scrub_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if scrub_resp.clicked() || scrub_resp.dragged() {
        if let Some(p) = ui.input(|i| i.pointer.interact_pos()) {
            let frac = ((p.x - track_rect.min.x) / track_w).clamp(0.0, 1.0) as f64;
            review.playhead_secs = (frac * dur).clamp(trim.start_secs, trim.end_secs);
            review.playing = false;
            review.stop_audio_playback();
        }
    }

    // Left trim handle (`rangeSliderLeft.svg`, flush `12×26` matching `anchors.top/bottom: parent`)
    let left_handle_rect = Rect::from_min_size(
        Pos2::new(left_x - handle_w, filmstrip_rect.min.y),
        Vec2::new(handle_w, filmstrip_rect.height()),
    );
    let left_resp = ui.interact(
        left_handle_rect.expand2(Vec2::new(3.0, 2.0)),
        egui::Id::NULL.with("screen_rec_trim_left"),
        Sense::drag(),
    );
    if left_resp.hovered() || left_resp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
    }
    if left_resp.dragged() {
        if let Some(p) = ui.input(|i| i.pointer.interact_pos()) {
            let new_l = ((p.x - track_rect.min.x) / track_w).clamp(0.0, 1.0) as f64;
            let updated = compute_trim_range(new_l, review.right_frac, dur, 0.2);
            review.left_frac = updated.left_frac;
            review.playhead_secs = updated.start_secs;
            review.playing = false;
            review.stop_audio_playback();
        }
    }
    ui.painter().image(
        editor_icons.rec_range_slider_left.id(),
        left_handle_rect,
        uv,
        Color32::WHITE,
    );

    // Right trim handle (`rangeSliderRight.svg`, flush `12×26`)
    let right_handle_rect = Rect::from_min_size(
        Pos2::new(right_x, filmstrip_rect.min.y),
        Vec2::new(handle_w, filmstrip_rect.height()),
    );
    let right_resp = ui.interact(
        right_handle_rect.expand2(Vec2::new(3.0, 2.0)),
        egui::Id::NULL.with("screen_rec_trim_right"),
        Sense::drag(),
    );
    if right_resp.hovered() || right_resp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
    }
    if right_resp.dragged() {
        if let Some(p) = ui.input(|i| i.pointer.interact_pos()) {
            let new_r = ((p.x - track_rect.min.x) / track_w).clamp(0.0, 1.0) as f64;
            let updated = compute_trim_range(review.left_frac, new_r, dur, 0.2);
            review.right_frac = updated.right_frac;
            review.playhead_secs = review.playhead_secs.min(updated.end_secs);
            review.playing = false;
            review.stop_audio_playback();
        }
    }
    ui.painter().image(
        editor_icons.rec_range_slider_right.id(),
        right_handle_rect,
        uv,
        Color32::WHITE,
    );

    // Crisp `5×26` white rounded `progressBlock` playhead (`RecordPlaybackWindow.qml:315-345`)
    let playhead_frac = (review.playhead_secs / dur).clamp(review.left_frac, review.right_frac);
    let ph_x = (track_rect.min.x + (playhead_frac as f32) * track_w)
        .clamp(left_x + 2.5, (right_x - 2.5).max(left_x + 2.5));
    let ph_rect = Rect::from_center_size(
        Pos2::new(ph_x, filmstrip_rect.center().y),
        Vec2::new(5.0, filmstrip_rect.height()),
    );
    ui.painter().rect(
        ph_rect,
        CornerRadius::same(3),
        Color32::WHITE,
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 0, 0, 128)),
        StrokeKind::Outside,
    );

    // 4. Centered Transport Row (`operation_area`, `RecordPlaybackWindow.qml:350-430`):
    //    `28×28` play/pause icon + `3px` spacing + tabular `11px` Regular `#D4D4D4` timecode
    let trim_now = compute_trim_range(review.left_frac, review.right_frac, dur, 0.2);
    let cur_tc = format_playback_timecode((review.playhead_secs - trim_now.start_secs).max(0.0), fps);
    let tot_tc = format_playback_timecode(trim_now.trimmed_secs, fps);
    let tc_text = format!("{cur_tc} / {tot_tc}");
    let tc_fg = Color32::from_rgb(0xD4, 0xD4, 0xD4); // `LVColor.Grey5_Text_Primary`
    let tc_w = cleartype_text.measure_width(
        ui,
        &tc_text,
        11.0,
        CtWeight::Regular,
        tc_fg,
        bg,
    );
    let row_total_w = 28.0 + 3.0 + tc_w;
    let row_start_x = (transport_rect.center().x - row_total_w * 0.5).round();

    let play_btn_rect = Rect::from_min_size(
        Pos2::new(row_start_x, transport_rect.center().y - 14.0),
        Vec2::splat(28.0),
    );
    let play_resp = ui.interact(
        play_btn_rect,
        egui::Id::NULL.with("screen_rec_review_play_btn"),
        Sense::click(),
    );
    if play_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let play_tex = if review.playing {
        &editor_icons.player_pause
    } else {
        &editor_icons.player_play
    };
    ui.painter().image(play_tex.id(), play_btn_rect, uv, Color32::WHITE);
    if play_resp.clicked() {
        review.playing = !review.playing;
        if !review.playing {
            review.stop_audio_playback();
        }
    }

    cleartype_text.paint_left_center_tabular_w(
        ui,
        Pos2::new(row_start_x + 31.0, transport_rect.center().y),
        &tc_text,
        11.0,
        CtWeight::Regular,
        tc_fg,
        bg,
    );

    // 5. Action Row (`saveOrEditRow`, `RecordPlaybackWindow.qml:433-478`):
    //    `spacing: 12`, `Download` (`#4F4F4F` `Fill_Button_Level3`) + `Edit more` (`#00C1CD`)
    let gap = 12.0_f32;
    let dl_w = (action_row_rect.width() / 3.0 - 5.0).round();
    let edit_w = action_row_rect.width() - gap - dl_w;
    let dl_rect = Rect::from_min_size(action_row_rect.min, Vec2::new(dl_w, 36.0));
    let edit_rect = Rect::from_min_size(
        Pos2::new(dl_rect.max.x + gap, action_row_rect.min.y),
        Vec2::new(edit_w, 36.0),
    );
    let is_busy = review.busy_label.is_some();

    let dl_resp = ui.interact(
        dl_rect,
        egui::Id::NULL.with("screen_rec_review_download"),
        Sense::click(),
    );
    let dl_bg = if is_busy {
        Color32::from_rgb(0x3A, 0x3A, 0x3A)
    } else if dl_resp.is_pointer_button_down_on() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::from_rgb(0x42, 0x42, 0x42)
    } else if dl_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::from_rgb(0x5E, 0x5E, 0x5E)
    } else {
        Color32::from_rgb(0x4F, 0x4F, 0x4F) // `LVColor.Fill_Button_Level3`
    };
    ui.painter()
        .rect_filled(dl_rect, CornerRadius::same(4), dl_bg);
    let dl_label = if review.download_rx.is_some() {
        review
            .busy_label
            .as_deref()
            .unwrap_or(SCREEN_RECORD_DOWNLOAD_BTN)
    } else {
        SCREEN_RECORD_DOWNLOAD_BTN
    };
    cleartype_text.paint_center_w(
        ui,
        dl_rect.center(),
        dl_label,
        12.0,
        CtWeight::SemiBold,
        Color32::WHITE,
        dl_bg,
    );
    if dl_resp.clicked() && !is_busy {
        start_download_flow(review, ui.ctx(), trim_now);
    }

    let edit_resp = ui.interact(
        edit_rect,
        egui::Id::NULL.with("screen_rec_review_edit_more"),
        Sense::click(),
    );
    let edit_bg = if is_busy {
        Color32::from_rgb(0x00, 0x85, 0x8E)
    } else if edit_resp.is_pointer_button_down_on() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::from_rgb(0x00, 0xAB, 0xB6)
    } else if edit_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::from_rgb(0x14, 0xD0, 0xDC)
    } else {
        Color32::from_rgb(0x00, 0xC1, 0xCD) // `LVColor.Brand_Primary_Default`
    };
    ui.painter()
        .rect_filled(edit_rect, CornerRadius::same(4), edit_bg);
    let edit_label = if review.edit_more_rx.is_some() {
        review
            .busy_label
            .as_deref()
            .unwrap_or(SCREEN_RECORD_EDIT_MORE_BTN)
    } else {
        SCREEN_RECORD_EDIT_MORE_BTN
    };
    cleartype_text.paint_center_w(
        ui,
        edit_rect.center(),
        edit_label,
        12.0,
        CtWeight::SemiBold,
        Color32::WHITE,
        edit_bg,
    );
    if edit_resp.clicked() && !is_busy {
        start_edit_more_flow(review, ui.ctx(), trim_now, None, out);
    }

    // 6. Dividing Line (`splitLine`, `1px` `LVColor.White0A` `#14FAFAFA`)
    ui.painter().line_segment(
        [Pos2::new(content.min.x, divider_y), Pos2::new(content.max.x, divider_y)],
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(0xFA, 0xFA, 0xFA, 0x14)),
    );

    // 7. `✦ Recommended tools for your recording` (`guideTitle`, `RecordPlaybackWindow.qml:497-523`)
    ui.painter().image(
        editor_icons.rec_little_star.id(),
        Rect::from_min_size(
            Pos2::new(guide_rect.min.x, guide_rect.center().y - 7.5),
            Vec2::new(14.0, 15.0),
        ),
        uv,
        Color32::WHITE,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(guide_rect.min.x + 20.0, guide_rect.center().y),
        SCREEN_RECORD_RECOMMENDED_TITLE,
        13.0,
        CtWeight::Regular,
        Color32::from_rgb(0xD4, 0xD4, 0xD4), // `LVColor.Grey5`
        bg,
    );

    // 8. Dynamic 4-Bucket Recommended Tools Row (`RecordPlaybackWindow.qml:526-608`, `0x181c07680`):
    //    Equal-width cards (`spacing: 10`, `height: 108`, `radius: 8`, `#252528` idle / `#343337` hover)
    let tools = recommended_tools_for_recording(
        review.recording.has_camera,
        review.recording.has_audio,
    );
    let n = tools.len().max(1);
    let card_gap = 10.0_f32;
    let single_card_w = (card_rect.width() - card_gap * (n.saturating_sub(1) as f32)) / n as f32;

    for (idx, &tool) in tools.iter().enumerate() {
        let cx = card_rect.min.x + idx as f32 * (single_card_w + card_gap);
        let item_rect = Rect::from_min_size(
            Pos2::new(cx, card_rect.min.y),
            Vec2::new(single_card_w, card_rect.height()),
        );
        let item_resp = ui.interact(
            item_rect,
            egui::Id::NULL.with(("screen_rec_review_tool_card", idx)),
            Sense::click(),
        );
        let item_bg = if item_resp.hovered() && !is_busy {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            Color32::from_rgb(0x34, 0x33, 0x37) // `LVColor.Black5`
        } else {
            Color32::from_rgb(0x25, 0x25, 0x28) // `LVColor.Black3`
        };
        ui.painter()
            .rect_filled(item_rect, CornerRadius::same(8), item_bg);

        let icon_tex = match tool {
            ScreenRecordRecommendedTool::AutoCaptions => &editor_icons.rec_tool_auto_captions,
            ScreenRecordRecommendedTool::Retouch => &editor_icons.rec_tool_retouch,
            ScreenRecordRecommendedTool::EnhanceVoice => &editor_icons.rec_tool_enhance_voice,
            ScreenRecordRecommendedTool::ChangeVoice => &editor_icons.rec_tool_change_voice,
            ScreenRecordRecommendedTool::TextToSpeech => &editor_icons.rec_tts_badge,
        };
        ui.painter().image(
            icon_tex.id(),
            Rect::from_min_size(
                Pos2::new(item_rect.min.x + 12.0, item_rect.min.y + 10.0),
                Vec2::splat(20.0),
            ),
            uv,
            Color32::WHITE,
        );

        let max_text_w = (item_rect.width() - 24.0).max(40.0);
        let title_fg = Color32::from_rgb(0xD4, 0xD4, 0xD4); // `LVColor.Grey5`
        let sub_fg = Color32::from_rgb(0x6C, 0x6C, 0x6C); // `LVColor.Grey1`

        // Title (`12px` SemiBold, up to 2 wrapped lines, `topMargin: 10 + 20 + 5 = 35`)
        let title_lines = wrap_text_lines(
            ui,
            cleartype_text,
            tool.title(),
            12.0,
            CtWeight::SemiBold,
            title_fg,
            item_bg,
            max_text_w,
            2,
        );
        let mut ty = item_rect.min.y + 42.0;
        for line in &title_lines {
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(item_rect.min.x + 12.0, ty),
                line,
                12.0,
                CtWeight::SemiBold,
                title_fg,
                item_bg,
            );
            ty += 15.0;
        }

        // Subtitle (`11px` Regular, wrapped to remaining card space)
        let max_sub_lines = if title_lines.len() >= 2 { 2 } else { 3 };
        let sub_lines = wrap_text_lines(
            ui,
            cleartype_text,
            tool.subtitle(),
            11.0,
            CtWeight::Regular,
            sub_fg,
            item_bg,
            max_text_w,
            max_sub_lines,
        );
        let mut sy = ty + 4.0;
        for line in &sub_lines {
            if sy + 6.0 > item_rect.max.y - 6.0 {
                break;
            }
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(item_rect.min.x + 12.0, sy),
                line,
                11.0,
                CtWeight::Regular,
                sub_fg,
                item_bg,
            );
            sy += 14.0;
        }

        if item_resp.clicked() && !is_busy {
            start_edit_more_flow(review, ui.ctx(), trim_now, Some(tool), out);
        }
    }

    // Crisp `1px` outer modal rim (`#3A3A3A`) matching CapCut 10.2 `LVModalDialog`
    ui.painter().rect_stroke(
        full,
        CornerRadius::ZERO,
        Stroke::new(1.0, Color32::from_rgb(0x3A, 0x3A, 0x3A)),
        StrokeKind::Inside,
    );
}

/// Word-wraps `text` into at most `max_lines` fitting within `max_width` (adding `...` on truncation).
#[allow(clippy::too_many_arguments)]
fn wrap_text_lines(
    ui: &egui::Ui,
    cleartype_text: &mut ClearTypeTextCache,
    text: &str,
    size: f32,
    weight: CtWeight,
    fg: Color32,
    bg: Color32,
    max_width: f32,
    max_lines: usize,
) -> Vec<String> {
    if max_lines == 0 {
        return Vec::new();
    }
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut i = 0;
    while i < words.len() {
        let word = words[i];
        let cand = if cur.is_empty() {
            word.to_string()
        } else {
            format!("{cur} {word}")
        };
        let w = cleartype_text.measure_width(ui, &cand, size, weight, fg, bg);
        if w <= max_width || cur.is_empty() {
            cur = cand;
            i += 1;
        } else {
            lines.push(cur);
            cur = String::new();
            if lines.len() >= max_lines {
                if let Some(last) = lines.last_mut() {
                    if !last.ends_with("...") {
                        last.push_str("...");
                    }
                }
                return lines;
            }
        }
    }
    if !cur.is_empty() && lines.len() < max_lines {
        lines.push(cur);
    }
    lines
}

fn start_download_flow(
    review: &mut ReviewModalState,
    ctx: &egui::Context,
    trim: timeline::ScreenRecordTrimRange,
) {
    let src = review.recording.path.clone();
    let cam_src = review.recording.camera_path.clone();
    let default_dir = default_download_dir();
    let folder_stamp = download_subfolder_name(&src);
    let file_name = src
        .file_name()
        .and_then(|n| n.to_str())
        .map(ToOwned::to_owned)
        .unwrap_or_else(next_recording_filename);
    let (tx, rx) = mpsc::channel();
    review.download_rx = Some(rx);
    review.busy_label = Some("Saving...".to_string());
    let repaint = ctx.clone();

    // Matches CapCut 10.2 `RecordPlaybackViewModel::saveBtn` (`VECreator.dll @ 0xc7aa284`):
    // creates `<chosen_dir>\<timestamp_ms>\` and writes `screen_<ts>.mp4` (+ `camera_<ts>.mp4`
    // in `SeparateTracks` mode) inside it, then highlights the screen recording in Explorer.
    std::thread::spawn(move || {
        let result = match crate::export_dialog::pick_folder_blocking(&default_dir) {
            Some(dir) => {
                let target_dir = PathBuf::from(dir).join(&folder_stamp);
                let dest = target_dir.join(&file_name);
                export_trimmed_recording(&src, &dest, trim).map(|saved_screen| {
                    if let Some(ref cam_path) = cam_src {
                        if cam_path.exists() {
                            let cam_name = cam_path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .map(ToOwned::to_owned)
                                .unwrap_or_else(|| format!("camera_{folder_stamp}.mp4"));
                            let _ = export_trimmed_recording(
                                cam_path,
                                &target_dir.join(cam_name),
                                trim,
                            );
                        }
                    }
                    saved_screen
                })
            }
            None => Err(String::new()),
        };
        let _ = tx.send(result);
        repaint.request_repaint();
    });
}

fn start_edit_more_flow(
    review: &mut ReviewModalState,
    ctx: &egui::Context,
    trim: timeline::ScreenRecordTrimRange,
    recommended_tool: Option<ScreenRecordRecommendedTool>,
    out: &mut ReviewUiFrameAction,
) {
    review.playing = false;
    review.stop_audio_playback();
    if !trim.needs_trim {
        out.edit_action = Some(ScreenRecordEditAction {
            path: review.recording.path.clone(),
            duration_secs: review.recording.duration_secs.max(0.2),
            width: review.recording.width,
            height: review.recording.height,
            fps: review.recording.fps,
            camera_path: review.recording.camera_path.clone(),
            camera_rect_norm: review.recording.camera_rect_norm,
            camera_is_circle: review.recording.camera_is_circle,
            recommended_tool,
        });
        out.close_modal = true;
        return;
    }

    let src = review.recording.path.clone();
    let cam_src = review.recording.camera_path.clone();
    let stem = src
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("screen_rec");
    let parent_dir = src.parent().unwrap_or_else(|| std::path::Path::new("."));
    let trimmed_dest = parent_dir.join(format!("{stem}_trimmed.mp4"));
    let cam_trimmed_dest = cam_src
        .as_ref()
        .map(|_| parent_dir.join(format!("{stem}_cam_trimmed.mp4")));
    let (tx, rx) = mpsc::channel();
    review.edit_more_rx = Some(rx);
    review.busy_label = Some("Trimming...".to_string());
    let repaint = ctx.clone();

    std::thread::spawn(move || {
        let res = export_trimmed_recording(&src, &trimmed_dest, trim).map(|p| {
            let trimmed_cam = match (cam_src, cam_trimmed_dest) {
                (Some(cs), Some(cd)) => export_trimmed_recording(&cs, &cd, trim).ok(),
                _ => None,
            };
            (p, trimmed_cam, recommended_tool)
        });
        let _ = tx.send(res);
        repaint.request_repaint();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen_recorder_engine::CompletedRecording;

    fn sample_recording(has_camera: bool, has_audio: bool) -> CompletedRecording {
        CompletedRecording {
            path: PathBuf::from("screen_test.mp4"),
            duration_secs: 13.133,
            width: 1268,
            height: 650,
            fps: 30.0,
            camera_path: None,
            camera_rect_norm: None,
            camera_is_circle: true,
            has_camera,
            has_audio,
            has_audio_stream: true,
        }
    }

    #[test]
    fn edit_more_untrimmed_emits_immediate_action() {
        let ctx = egui::Context::default();
        let mut review = ReviewModalState::new(sample_recording(false, false));
        let trim = compute_trim_range(0.0, 1.0, 13.133, 0.2);
        let mut out = ReviewUiFrameAction::default();
        start_edit_more_flow(&mut review, &ctx, trim, None, &mut out);
        assert!(out.close_modal);
        let act = out.edit_action.expect("immediate edit action");
        assert_eq!(act.path, PathBuf::from("screen_test.mp4"));
        assert_eq!(act.recommended_tool, None);
    }

    #[test]
    fn recommended_tool_cards_emit_exact_capcut_10_2_buckets() {
        let ctx = egui::Context::default();
        let icons = EditorIconTextures::load(&ctx);
        let mut ct = ClearTypeTextCache::default();
        let modal_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 731.0));

        // 1. Camera + Audio => 4 cards: Auto captions, Retouch, Enhance voice, Change voice
        let mut rev_all = ReviewModalState::new(sample_recording(true, true));
        let mut act = ReviewUiFrameAction::default();
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(modal_rect),
                time: Some(1.0),
                ..Default::default()
            },
            |ui| render_review_modal_contents(ui, modal_rect, &mut rev_all, &icons, &mut ct, false, &mut act),
        );
        out.textures_delta.clear();
        for idx in 0..4usize {
            assert!(
                ctx.read_response(egui::Id::NULL.with(("screen_rec_review_tool_card", idx))).is_some(),
                "Camera+Audio bucket must render card {idx}"
            );
        }
        // Click card #1 (`Retouch`)
        let retouch_rect = ctx
            .read_response(egui::Id::NULL.with(("screen_rec_review_tool_card", 1usize)))
            .expect("Retouch card")
            .rect;
        let click_ev = vec![
            egui::Event::PointerMoved(retouch_rect.center()),
            egui::Event::PointerButton {
                pos: retouch_rect.center(),
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos: retouch_rect.center(),
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ];
        let mut act2 = ReviewUiFrameAction::default();
        let mut out2 = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(modal_rect),
                time: Some(1.1),
                events: click_ev,
                ..Default::default()
            },
            |ui| render_review_modal_contents(ui, modal_rect, &mut rev_all, &icons, &mut ct, false, &mut act2),
        );
        out2.textures_delta.clear();
        assert!(act2.close_modal);
        assert_eq!(
            act2.edit_action.expect("retouch action").recommended_tool,
            Some(ScreenRecordRecommendedTool::Retouch)
        );
    }
}
