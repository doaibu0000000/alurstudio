//! CapCut Desktop 10.0.0.4298 `RecordPlaybackWindow.qml` (`Screen recording` modal):
//! - `600×731` frameless rounded modal (`#1B1B1E`, `36px` draggable title bar)
//! - Live 16:9 video preview stage with play/pause & frame-accurate scrubbing
//! - Filmstrip thumbnail bar (`height: 26`, `radius: 4`) with dimmed out-of-range masks,
//!   draggable `rangeSliderLeft` / `rangeSliderRight` (`12×28`), and `5px` white playhead
//! - Centered transport `▶`/`⏸` + `HH:MM:SS:FF / HH:MM:SS:FF`
//! - `Download` (native Windows Explorer `Select Folder` + trim export + reveal in Explorer)
//! - `Edit more` (trim export if needed + import to Media & Timeline)
//! - `✦ Recommended tools for your recording` + `Text to speech` card.

use std::path::PathBuf;
use std::sync::mpsc;

use eframe::egui::{
    self, Color32, ColorImage, CornerRadius, CursorIcon, Margin, Pos2, Rect, Sense, Stroke,
    StrokeKind, TextureOptions, Vec2, ViewportBuilder, ViewportCommand, ViewportId,
};
use media::RgbaFrame;
use timeline::{
    SCREEN_RECORD_DEFAULT_FPS, SCREEN_RECORD_DOWNLOAD_BTN, SCREEN_RECORD_EDIT_MORE_BTN,
    SCREEN_RECORD_MODAL_TITLE, SCREEN_RECORD_RECOMMENDED_TITLE, SCREEN_RECORD_TTS_SUBTITLE,
    SCREEN_RECORD_TTS_TITLE, compute_trim_range, format_playback_timecode,
};

use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::editor_icons::EditorIconTextures;
use crate::screen_recorder_engine::{
    decode_review_preview_frame, default_download_dir, export_trimmed_recording,
    extract_filmstrip_thumbnails, next_recording_filename, reveal_recording_in_explorer,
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

    request_preview_frame_decode(review, ctx, 0.0, src_w, src_h);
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
                Ok((final_path, open_tts)) => {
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
                        open_text_to_speech: open_tts,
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
        review.playhead_secs += dt.clamp(0.0, 0.25);
        if review.playhead_secs >= trim.end_secs {
            review.playhead_secs = trim.start_secs;
        }
        if (review.playhead_secs - review.last_decoded_secs).abs() >= 0.08 {
            request_preview_frame_decode(
                review,
                ctx,
                review.playhead_secs,
                review.recording.width,
                review.recording.height,
            );
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    } else if (review.playhead_secs - review.last_decoded_secs).abs() >= 0.04 {
        request_preview_frame_decode(
            review,
            ctx,
            review.playhead_secs,
            review.recording.width,
            review.recording.height,
        );
    }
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
        .with_resizable(false)
        .with_decorations(false)
        .with_transparent(false);

    let mut frame_action = ReviewUiFrameAction::default();
    let mut configured_hwnd = review.dwm_hwnd;

    ctx.show_viewport_immediate(viewport_id, builder, |vui, _class| {
        configured_hwnd = crate::app::configure_modal_windows_surface(
            RECORD_REVIEW_VIEWPORT_TITLE,
            configured_hwnd,
        );
        if vui.input(|i| i.viewport().close_requested() || i.key_pressed(egui::Key::Escape)) {
            frame_action.close_modal = true;
        }
        let dt = vui.input(|i| i.stable_dt as f64);
        poll_review_modal_async(review, vui, dt, &mut frame_action);

        let bg = Color32::from_rgb(0x1B, 0x1B, 0x1E);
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
    });

    review.dwm_hwnd = configured_hwnd;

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
    let bg = Color32::from_rgb(0x1B, 0x1B, 0x1E);
    let title_bg = Color32::from_rgb(0x23, 0x23, 0x27);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let dur = review.recording.duration_secs.max(0.1);
    let fps = review
        .recording
        .fps
        .round()
        .clamp(1.0, 120.0) as u32;
    let fps = if fps == 0 { SCREEN_RECORD_DEFAULT_FPS } else { fps };

    ui.painter().rect_filled(full, CornerRadius::ZERO, bg);

    // 1. Titlebar (`height: 36`, `RecordPlaybackWindow.qml:48-85`)
    let title_rect = Rect::from_min_size(full.min, Vec2::new(full.width(), 36.0));
    ui.painter()
        .rect_filled(title_rect, CornerRadius::ZERO, title_bg);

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
        Pos2::new(title_rect.min.x + 14.0, title_rect.center().y),
        SCREEN_RECORD_MODAL_TITLE,
        12.0,
        CtWeight::SemiBold,
        Color32::from_rgb(0xEA, 0xEA, 0xEE),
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
    let arm = 5.0;
    let close_stroke = Stroke::new(1.3, Color32::from_rgb(0xC8, 0xC8, 0xCE));
    ui.painter()
        .line_segment([Pos2::new(cc.x - arm, cc.y - arm), Pos2::new(cc.x + arm, cc.y + arm)], close_stroke);
    ui.painter()
        .line_segment([Pos2::new(cc.x + arm, cc.y - arm), Pos2::new(cc.x - arm, cc.y + arm)], close_stroke);
    if close_resp.clicked() {
        out.close_modal = true;
    }

    // Main content column (`left/right: 22`, `top: 22`, `bottom: 20`)
    let content = Rect::from_min_max(
        Pos2::new(full.min.x + 22.0, title_rect.max.y + 18.0),
        Pos2::new(full.max.x - 22.0, full.max.y - 20.0),
    );

    // Bottom-anchored layout matching `RecordPlaybackWindow.qml:443-608`:
    // Recommended card (`108`) <- `12` <- Guide title (`18`) <- `16` <- Divider (`1`)
    // <- `16` <- Download/Edit more (`36`) <- `16` <- Transport (`22`) <- `10` <- Filmstrip (`26`)
    // <- `14` <- Player stage (fills remaining height!)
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
        Pos2::new(content.min.x, action_row_rect.min.y - 16.0 - 22.0),
        Vec2::new(content.width(), 22.0),
    );
    let filmstrip_rect = Rect::from_min_size(
        Pos2::new(content.min.x, transport_rect.min.y - 10.0 - 26.0),
        Vec2::new(content.width(), 26.0),
    );
    let player_rect = Rect::from_min_max(
        content.min,
        Pos2::new(content.max.x, (filmstrip_rect.min.y - 14.0).max(content.min.y + 120.0)),
    );

    // 2. 16:9 Live Video Preview Stage (`#000000`)
    ui.painter()
        .rect_filled(player_rect, CornerRadius::same(4), Color32::BLACK);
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
            Color32::BLACK,
        );
    }

    // 3. Filmstrip Trim Scrubber (`height: 26`, `radius: 4`, `rangeSliderLeft`/`Right` `12×28`)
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

    // Active range top/bottom 1px crisp white border
    ui.painter().line_segment(
        [Pos2::new(left_x, track_rect.min.y), Pos2::new(right_x, track_rect.min.y)],
        Stroke::new(1.5, Color32::WHITE),
    );
    ui.painter().line_segment(
        [Pos2::new(left_x, track_rect.max.y), Pos2::new(right_x, track_rect.max.y)],
        Stroke::new(1.5, Color32::WHITE),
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
        }
    }

    // Left trim handle (`rangeSliderLeft.svg` `12×28`)
    let left_handle_rect = Rect::from_min_size(
        Pos2::new(left_x - handle_w, filmstrip_rect.center().y - 14.0),
        Vec2::new(handle_w, 28.0),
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
        }
    }
    ui.painter().image(
        editor_icons.rec_range_slider_left.id(),
        left_handle_rect,
        uv,
        Color32::WHITE,
    );

    // Right trim handle (`rangeSliderRight.svg` `12×28`)
    let right_handle_rect = Rect::from_min_size(
        Pos2::new(right_x, filmstrip_rect.center().y - 14.0),
        Vec2::new(handle_w, 28.0),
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
        }
    }
    ui.painter().image(
        editor_icons.rec_range_slider_right.id(),
        right_handle_rect,
        uv,
        Color32::WHITE,
    );

    // Crisp `5px` white rounded `progressBlock` playhead
    let playhead_frac = (review.playhead_secs / dur).clamp(review.left_frac, review.right_frac);
    let ph_x = track_rect.min.x + (playhead_frac as f32) * track_w;
    let ph_rect = Rect::from_center_size(
        Pos2::new(ph_x, filmstrip_rect.center().y),
        Vec2::new(5.0, 28.0),
    );
    ui.painter().rect(
        ph_rect,
        CornerRadius::same(3),
        Color32::WHITE,
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 0, 0, 110)),
        StrokeKind::Outside,
    );

    // 4. Centered Transport Row (`▶` / `⏸` + `00:00:00:00 / 00:00:13:04`)
    let trim_now = compute_trim_range(review.left_frac, review.right_frac, dur, 0.2);
    let cur_tc = format_playback_timecode((review.playhead_secs - trim_now.start_secs).max(0.0), fps);
    let tot_tc = format_playback_timecode(trim_now.trimmed_secs, fps);
    let tc_text = format!("{cur_tc} / {tot_tc}");
    let tc_w = cleartype_text.measure_width(
        ui,
        &tc_text,
        11.0,
        CtWeight::Regular,
        Color32::from_rgb(0xE6, 0xE6, 0xEC),
        bg,
    );
    let row_total_w = 24.0 + 6.0 + tc_w;
    let row_start_x = (transport_rect.center().x - row_total_w * 0.5).round();

    let play_btn_rect = Rect::from_min_size(
        Pos2::new(row_start_x, transport_rect.center().y - 12.0),
        Vec2::splat(24.0),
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
    }

    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(row_start_x + 28.0, transport_rect.center().y),
        &tc_text,
        11.0,
        CtWeight::Regular,
        Color32::from_rgb(0xE6, 0xE6, 0xEC),
        bg,
    );

    // 5. Action Row (`Download` 1/3 dark + `Edit more` 2/3 cyan `#00CAE0`)
    let gap = 12.0_f32;
    let dl_w = ((action_row_rect.width() - gap) / 3.0).round();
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
        Color32::from_rgb(0x32, 0x32, 0x37)
    } else if dl_resp.is_pointer_button_down_on() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::from_rgb(0x36, 0x36, 0x3C)
    } else if dl_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::from_rgb(0x4E, 0x4E, 0x55)
    } else {
        Color32::from_rgb(0x40, 0x40, 0x46)
    };
    ui.painter()
        .rect_filled(dl_rect, CornerRadius::same(4), dl_bg);
    cleartype_text.paint_center_w(
        ui,
        dl_rect.center(),
        SCREEN_RECORD_DOWNLOAD_BTN,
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
        Color32::from_rgb(0x00, 0x8E, 0x9E)
    } else if edit_resp.is_pointer_button_down_on() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::from_rgb(0x00, 0xB3, 0xC7)
    } else if edit_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::from_rgb(0x1A, 0xD8, 0xED)
    } else {
        Color32::from_rgb(0x00, 0xCA, 0xE0)
    };
    ui.painter()
        .rect_filled(edit_rect, CornerRadius::same(4), edit_bg);
    let edit_label = review
        .busy_label
        .as_deref()
        .unwrap_or(SCREEN_RECORD_EDIT_MORE_BTN);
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
        start_edit_more_flow(review, ui.ctx(), trim_now, false, out);
    }

    // 6. Dividing Line (`splitLine`, `1px` `White0A`)
    ui.painter().line_segment(
        [Pos2::new(content.min.x, divider_y), Pos2::new(content.max.x, divider_y)],
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 16)),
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
        Color32::from_rgb(0xEA, 0xEA, 0xEE),
        bg,
    );

    // 8. Recommended Tool Card: `Text to speech` (`height: 108`, `radius: 8`, `#28282C` / hover `#35353B`)
    let card_resp = ui.interact(
        card_rect,
        egui::Id::NULL.with("screen_rec_review_tts_card"),
        Sense::click(),
    );
    let card_bg = if card_resp.hovered() && !is_busy {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::from_rgb(0x34, 0x34, 0x3A)
    } else {
        Color32::from_rgb(0x28, 0x28, 0x2C)
    };
    ui.painter()
        .rect_filled(card_rect, CornerRadius::same(8), card_bg);
    ui.painter().image(
        editor_icons.rec_tts_badge.id(),
        Rect::from_min_size(
            Pos2::new(card_rect.min.x + 12.0, card_rect.min.y + 12.0),
            Vec2::splat(22.0),
        ),
        uv,
        Color32::WHITE,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(card_rect.min.x + 12.0, card_rect.min.y + 49.0),
        SCREEN_RECORD_TTS_TITLE,
        12.0,
        CtWeight::SemiBold,
        Color32::from_rgb(0xEA, 0xEA, 0xEE),
        card_bg,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(card_rect.min.x + 12.0, card_rect.min.y + 70.0),
        SCREEN_RECORD_TTS_SUBTITLE,
        11.0,
        CtWeight::Regular,
        Color32::from_rgb(0x8C, 0x8C, 0x94),
        card_bg,
    );
    if card_resp.clicked() && !is_busy {
        start_edit_more_flow(review, ui.ctx(), trim_now, true, out);
    }
}

fn start_download_flow(
    review: &mut ReviewModalState,
    ctx: &egui::Context,
    trim: timeline::ScreenRecordTrimRange,
) {
    let src = review.recording.path.clone();
    let default_dir = default_download_dir();
    let file_name = src
        .file_name()
        .and_then(|n| n.to_str())
        .map(ToOwned::to_owned)
        .unwrap_or_else(next_recording_filename);
    let (tx, rx) = mpsc::channel();
    review.download_rx = Some(rx);
    review.busy_label = Some("Saving...".to_string());
    let repaint = ctx.clone();

    std::thread::spawn(move || {
        let result = match crate::export_dialog::pick_folder_blocking(&default_dir) {
            Some(dir) => {
                let dest = PathBuf::from(dir).join(file_name);
                export_trimmed_recording(&src, &dest, trim)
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
    open_tts: bool,
    out: &mut ReviewUiFrameAction,
) {
    if !trim.needs_trim {
        out.edit_action = Some(ScreenRecordEditAction {
            path: review.recording.path.clone(),
            duration_secs: review.recording.duration_secs.max(0.2),
            width: review.recording.width,
            height: review.recording.height,
            fps: review.recording.fps,
            open_text_to_speech: open_tts,
        });
        out.close_modal = true;
        return;
    }

    let src = review.recording.path.clone();
    let stem = src
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("screen_rec");
    let trimmed_dest = src
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join(format!("{stem}_trimmed.mp4"));
    let (tx, rx) = mpsc::channel();
    review.edit_more_rx = Some(rx);
    review.busy_label = Some("Trimming...".to_string());
    let repaint = ctx.clone();

    std::thread::spawn(move || {
        let res = export_trimmed_recording(&src, &trimmed_dest, trim).map(|p| (p, open_tts));
        let _ = tx.send(res);
        repaint.request_repaint();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen_recorder_engine::CompletedRecording;

    #[test]
    fn edit_more_untrimmed_emits_immediate_action() {
        let ctx = egui::Context::default();
        let rec = CompletedRecording {
            path: PathBuf::from("screen_test.mp4"),
            duration_secs: 13.133,
            width: 1268,
            height: 650,
            fps: 30.0,
        };
        let mut review = ReviewModalState::new(rec);
        let trim = compute_trim_range(0.0, 1.0, 13.133, 0.2);
        let mut out = ReviewUiFrameAction::default();
        start_edit_more_flow(&mut review, &ctx, trim, false, &mut out);
        assert!(out.close_modal);
        let act = out.edit_action.expect("immediate edit action");
        assert_eq!(act.path, PathBuf::from("screen_test.mp4"));
        assert!(!act.open_text_to_speech);
    }

    #[test]
    fn recommended_tts_card_sets_open_text_to_speech_flag() {
        let ctx = egui::Context::default();
        let rec = CompletedRecording {
            path: PathBuf::from("screen_tts.mp4"),
            duration_secs: 8.5,
            width: 1280,
            height: 720,
            fps: 30.0,
        };
        let mut review = ReviewModalState::new(rec);
        let trim = compute_trim_range(0.0, 1.0, 8.5, 0.2);
        let mut out = ReviewUiFrameAction::default();
        start_edit_more_flow(&mut review, &ctx, trim, true, &mut out);
        assert!(out.close_modal);
        let act = out.edit_action.expect("tts edit action");
        assert!(act.open_text_to_speech);
    }
}
