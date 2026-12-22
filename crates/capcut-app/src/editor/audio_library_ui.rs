//! CapCut 10.0 Panel 1 `Audio` tab (`MediaMainTab::Audio`):
//! Left navigation tree (`Import`, `Yours`, `Generate [Seed Audio]`, `Music`,
//! `Sound effects`, `Copyright`), right-hand views, procedural WAV synthesis,
//! and real-time audio audition.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use capcut_core::editor::{
    AudioTreeChild, AudioTreeGroup, AudioTreeSelection, EditorPalette, ImportedMediaAsset,
    MediaAssetKind,
};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Pos2, Rect, Sense,
    Stroke, StrokeKind, Vec2,
};
use timeline::{
    AudioCopyrightOutcome, AudioLibraryKind, AudioLibraryTrackSpec, EditorWorkspaceState,
    MUSIC_TRACK_CATALOG, SEED_AUDIO_SHOWCASE_PROMPTS, SOUND_EFFECT_CATALOG, SeedAudioModel,
    filter_audio_catalog,
};

use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::media_playback::VideoPlaybackEngine;

use super::audio_extract_worker::{
    PendingAudioExtract, poll_audio_extract_runtime, trigger_audio_extract_dialog,
};
use super::caption_inspector_ui::paint_cyan_switch;
use super::text_effects_ui::{paint_drawer_chevron, paint_star_glyph};
use super::text_yours_ui::{
    fit_label_ellipsis, paint_brand_empty_space_panel, paint_commercial_filter_button_with_flag,
    paint_commercial_filter_popup, paint_favorites_empty_with_cta, paint_panel_search_box,
    paint_pill_tab, paint_refresh_circle_glyph, update_grid_scroll,
};
use super::tts_worker::paint_audition_equalizer;
use super::{
    media_import, paint_small_chevron, EditorIconTextures, EditorUiState, MediaDragCandidate,
};

/// Floating `48px` row snapshot metadata while dragging a row out of `Audio > Import`
/// (`MusicBaseNewItem.qml`, CapCut drag-to-timeline ghost card).
#[derive(Clone, Debug)]
pub(crate) struct AudioRowDragVisual {
    pub width: f32,
    pub title: String,
    pub duration_label: String,
}

/// Active sub-tab inside `Audio > Yours > Favorites` (`Music | Sound effects | TikTok sounds`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum AudioFavoritesSubTab {
    #[default]
    Music,
    SoundEffects,
    TikTokSounds,
}

/// Active sub-tab inside `Audio > Generate > Audio generator` (`Generate | History`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum SeedAudioSubTab {
    #[default]
    Generate,
    History,
}

/// Filter & scroll state shared by Music and Sound effects catalog browsers.
#[derive(Clone, Default)]
pub(super) struct AudioCatalogFilterState {
    pub search: String,
    pub commercial_only: bool,
    pub filter_open: bool,
    pub scroll_y: f32,
}

/// Persistent ephemeral UI state for CapCut 10.0 Panel 1 `Audio` tab.
#[derive(Clone, Default)]
pub(super) struct AudioLibraryUiState {
    pub fav_tab: AudioFavoritesSubTab,
    pub commercial_only: bool,
    pub filter_popup_open: bool,
    pub fav_scroll_y: f32,
    pub tiktok_refresh_count: u32,
    pub music_browser: AudioCatalogFilterState,
    pub sfx_browser: AudioCatalogFilterState,
    pub seed_tab: SeedAudioSubTab,
    pub seed_prompt: String,
    pub seed_model: SeedAudioModel,
    pub seed_model_menu_open: bool,
    pub seed_reference_video: bool,
    pub seed_showcase_idx: usize,
    pub seed_form_scroll_y: f32,
    pub seed_history_scroll_y: f32,
    pub seed_history_refresh_count: u32,
    pub import_scroll_y: f32,
    pub import_context_menu: Option<(u64, Pos2)>,
    pub brand_music_refresh_count: u32,
    pub no_access_modal_open: bool,
    pub preview_playing_id: Option<String>,
    pub copyright_last_outcome: Option<AudioCopyrightOutcome>,
}

/// Temp storage ID for `AudioLibraryUiState` (used by editor & deterministic UI tests).
pub(super) fn audio_library_ui_state_id() -> egui::Id {
    egui::Id::NULL.with("ed_audio_library_ui_state")
}

#[derive(Clone, Default)]
struct AudioAuditionSnapshot {
    active_track_id: Option<String>,
    is_playing: bool,
    title: String,
    author: String,
    current_secs: f64,
    duration_secs: f64,
}

#[derive(Default)]
struct AudioAuditionRuntime {
    generation: u64,
    active_track_id: Option<String>,
    active_title: String,
    active_author: String,
    active_path: Option<String>,
    duration_secs: f64,
    current_secs: f64,
    paused: bool,
    player: Option<VideoPlaybackEngine>,
    ready_wav: Option<(u64, String, String, f64)>,
}

fn audio_audition_runtime(ctx: &egui::Context) -> Arc<Mutex<AudioAuditionRuntime>> {
    let key = egui::Id::NULL.with("ed_audio_audition_runtime_arc");
    ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with(key, || Arc::new(Mutex::new(AudioAuditionRuntime::default())))
            .clone()
    })
}

fn audio_cache_dir() -> PathBuf {
    let dir = std::env::temp_dir().join("alurstudio_audio_cache");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Writes a mono 44.1 kHz 16-bit PCM WAV file for deterministic preview & timeline audio playback.
pub(super) fn write_pcm16_mono_wav(path: &Path, sample_rate: u32, samples: &[i16]) -> bool {
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36u32.saturating_add(data_bytes);
    let mut buf = Vec::with_capacity(44 + data_bytes as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&riff_size.to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&1u16.to_le_bytes()); // Mono
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes());
    buf.extend_from_slice(&16u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        buf.extend_from_slice(&s.to_le_bytes());
    }
    std::fs::write(path, &buf).is_ok()
}

/// Synthesizes or retrieves a cached real PCM WAV file representing `spec`.
pub(super) fn ensure_catalog_audio_wav(spec: &AudioLibraryTrackSpec) -> Option<(String, f64)> {
    let wav_path = audio_cache_dir().join(format!("{}.wav", spec.id));
    let render_secs = spec.duration_secs.clamp(1.2, 16.0);
    if !wav_path.is_file() {
        let sr = 44_100u32;
        let total = (render_secs * f64::from(sr)).round() as usize;
        let mut samples = Vec::with_capacity(total);
        let beat_hz = f32::from(spec.tempo_bpm.max(60)) / 60.0;
        let f0 = spec.base_freq_hz.max(80.0);
        for i in 0..total {
            let t = (i as f32) / (sr as f32);
            let fade_in = (t / 0.04).min(1.0);
            let fade_out = (((render_secs as f32) - t) / 0.08).clamp(0.0, 1.0);
            let val = match spec.kind {
                AudioLibraryKind::Music => {
                    let chord = (std::f32::consts::TAU * f0 * t).sin() * 0.36
                        + (std::f32::consts::TAU * (f0 * 1.25) * t).sin() * 0.24
                        + (std::f32::consts::TAU * (f0 * 1.5) * t).sin() * 0.20;
                    let pulse = 0.65 + 0.35 * (std::f32::consts::TAU * beat_hz * t).sin();
                    chord * pulse
                }
                AudioLibraryKind::SoundEffect => {
                    let env = (-t * 2.8).exp();
                    let sweep = f0 * (1.0 + 0.25 * (-t * 4.0).exp());
                    ((std::f32::consts::TAU * sweep * t).sin() * 0.6
                        + (std::f32::consts::TAU * (sweep * 2.0) * t).sin() * 0.25)
                        * env
                }
            };
            let amp = (val * fade_in * fade_out * 11_500.0).clamp(-32_000.0, 32_000.0) as i16;
            samples.push(amp);
        }
        if !write_pcm16_mono_wav(&wav_path, sr, &samples) {
            return None;
        }
    }
    Some((wav_path.to_string_lossy().replace('\\', "/"), render_secs))
}

fn toggle_catalog_track_audition(ctx: &egui::Context, spec: &AudioLibraryTrackSpec) {
    let arc = audio_audition_runtime(ctx);
    let epoch = {
        let Ok(mut rt) = arc.lock() else {
            return;
        };
        if let Some(mut prev) = rt.player.take() {
            prev.stop_nonblocking();
        }
        let was_same = rt.active_track_id.as_deref() == Some(spec.id);
        rt.generation += 1;
        rt.ready_wav = None;
        if was_same {
            rt.active_track_id = None;
            rt.active_path = None;
            rt.paused = false;
            rt.current_secs = 0.0;
            return;
        }
        rt.active_track_id = Some(spec.id.to_owned());
        rt.active_title = spec.title.to_owned();
        rt.active_author = spec.artist.to_owned();
        rt.active_path = None;
        rt.duration_secs = spec.duration_secs.max(0.1);
        rt.current_secs = 0.0;
        rt.paused = false;
        rt.generation
    };

    let spec_copy = *spec;
    let ctx_clone = ctx.clone();
    std::thread::spawn(move || {
        if let Some((path_str, dur)) = ensure_catalog_audio_wav(&spec_copy) {
            if let Ok(mut rt) = arc.lock() {
                if rt.generation == epoch {
                    rt.ready_wav = Some((epoch, spec_copy.id.to_owned(), path_str, dur));
                }
            }
        } else if let Ok(mut rt) = arc.lock() {
            if rt.generation == epoch {
                rt.active_track_id = None;
                rt.active_path = None;
                rt.paused = false;
            }
        }
        ctx_clone.request_repaint();
    });
}

fn local_audio_track_id(media_id: u64) -> String {
    format!("local_audio_{media_id}")
}

fn start_audition_engine_at(
    rt: &mut AudioAuditionRuntime,
    start_secs: f64,
    ctx: &egui::Context,
) {
    if let Some(mut prev) = rt.player.take() {
        prev.stop_nonblocking();
    }
    let Some(ref path) = rt.active_path else {
        return;
    };
    let clamped = start_secs.clamp(0.0, (rt.duration_secs - 0.05).max(0.0));
    let asset = ImportedMediaAsset {
        id: rt.generation,
        path: path.clone(),
        file_name: rt.active_title.clone(),
        kind: MediaAssetKind::Audio,
        duration_secs: rt.duration_secs.max(0.1),
        width: 0,
        height: 0,
        fps: 30.0,
        created_at_unix_ms: 0,
    };
    rt.current_secs = clamped;
    rt.paused = false;
    rt.player = Some(VideoPlaybackEngine::start(&asset, clamped, (16, 16), ctx.clone()));
}

fn toggle_local_audio_audition(ctx: &egui::Context, item: &ImportedMediaAsset) {
    let tid = local_audio_track_id(item.id);
    let arc = audio_audition_runtime(ctx);
    let Ok(mut rt) = arc.lock() else {
        return;
    };
    let same = rt.active_track_id.as_deref() == Some(tid.as_str());
    if same {
        if rt.paused {
            rt.generation += 1;
            let pos = rt.current_secs;
            start_audition_engine_at(&mut rt, pos, ctx);
        } else {
            if let Some(mut prev) = rt.player.take() {
                prev.stop_nonblocking();
            }
            rt.paused = true;
        }
        ctx.request_repaint();
        return;
    }

    if let Some(mut prev) = rt.player.take() {
        prev.stop_nonblocking();
    }
    rt.generation += 1;
    rt.ready_wav = None;
    rt.active_track_id = Some(tid);
    rt.active_title = item.file_name.clone();
    rt.active_author.clear();
    rt.active_path = Some(item.path.clone());
    rt.duration_secs = item.duration_secs.max(0.1);
    rt.current_secs = 0.0;
    rt.paused = false;
    if Path::new(&item.path).is_file() {
        start_audition_engine_at(&mut rt, 0.0, ctx);
    }
    ctx.request_repaint();
}

fn pause_or_resume_audition(ctx: &egui::Context) {
    let arc = audio_audition_runtime(ctx);
    let Ok(mut rt) = arc.lock() else {
        return;
    };
    if rt.active_track_id.is_none() {
        return;
    }
    if rt.paused {
        rt.generation += 1;
        let pos = rt.current_secs;
        if rt.active_path.as_deref().is_some_and(|p| Path::new(p).is_file()) {
            start_audition_engine_at(&mut rt, pos, ctx);
        } else {
            rt.paused = false;
        }
    } else {
        if let Some(mut prev) = rt.player.take() {
            prev.stop_nonblocking();
        }
        rt.paused = true;
    }
    ctx.request_repaint();
}

fn seek_audition(ctx: &egui::Context, target_secs: f64) {
    let arc = audio_audition_runtime(ctx);
    let Ok(mut rt) = arc.lock() else {
        return;
    };
    if rt.active_track_id.is_none() {
        return;
    }
    let clamped = target_secs.clamp(0.0, rt.duration_secs.max(0.1));
    rt.current_secs = clamped;
    if !rt.paused && rt.active_path.as_deref().is_some_and(|p| Path::new(p).is_file()) {
        rt.generation += 1;
        start_audition_engine_at(&mut rt, clamped, ctx);
    }
    ctx.request_repaint();
}

fn stop_audition(ctx: &egui::Context) {
    let arc = audio_audition_runtime(ctx);
    let Ok(mut rt) = arc.lock() else {
        return;
    };
    if let Some(mut prev) = rt.player.take() {
        prev.stop_nonblocking();
    }
    rt.generation += 1;
    rt.ready_wav = None;
    rt.active_track_id = None;
    rt.active_path = None;
    rt.current_secs = 0.0;
    rt.paused = false;
    ctx.request_repaint();
}

fn stop_audition_if_id(ctx: &egui::Context, target_id: &str) {
    let arc = audio_audition_runtime(ctx);
    let Ok(mut rt) = arc.lock() else {
        return;
    };
    if rt.active_track_id.as_deref() == Some(target_id) {
        if let Some(mut prev) = rt.player.take() {
            prev.stop_nonblocking();
        }
        rt.generation += 1;
        rt.ready_wav = None;
        rt.active_track_id = None;
        rt.active_path = None;
        rt.current_secs = 0.0;
        rt.paused = false;
        ctx.request_repaint();
    }
}

/// Returns `true` while any local/extracted or catalog audio track is loaded in `MusicPreviewPanel`
/// (drives CapCut 10.0's `"Previewing — Audio"` Player header, `f_022.png`).
pub(super) fn is_audio_audition_active(ctx: &egui::Context) -> bool {
    let arc = audio_audition_runtime(ctx);
    arc.lock().is_ok_and(|rt| rt.active_track_id.is_some())
}

fn poll_audio_track_audition(ctx: &egui::Context) -> AudioAuditionSnapshot {
    let arc = audio_audition_runtime(ctx);
    let Ok(mut rt) = arc.lock() else {
        return AudioAuditionSnapshot::default();
    };
    if let Some((epoch, tid, path, dur)) = rt.ready_wav.take() {
        if rt.generation == epoch {
            rt.active_track_id = Some(tid);
            rt.active_path = Some(path);
            rt.duration_secs = dur.max(0.1);
            rt.current_secs = 0.0;
            rt.paused = false;
            start_audition_engine_at(&mut rt, 0.0, ctx);
        }
    }
    if let Some(ref player) = rt.player {
        let upd = player.poll();
        rt.current_secs = upd.current_time_secs.clamp(0.0, rt.duration_secs.max(0.1));
        if upd.finished {
            if let Some(mut p) = rt.player.take() {
                p.stop_nonblocking();
            }
            rt.active_track_id = None;
            rt.active_path = None;
            rt.current_secs = 0.0;
            rt.paused = false;
        }
    }
    AudioAuditionSnapshot {
        active_track_id: rt.active_track_id.clone(),
        is_playing: rt.active_track_id.is_some() && !rt.paused,
        title: rt.active_title.clone(),
        author: rt.active_author.clone(),
        current_secs: rt.current_secs,
        duration_secs: rt.duration_secs,
    }
}

/// Places an already-imported Audio asset (`media_id`) onto the topmost free dedicated Timeline
/// Audio track at playhead without duplicating `state.imported_media` (`MusicBaseNewItem.qml:417`
/// `baseViewModel.addTimeLine()`).
pub(super) fn add_existing_audio_media_to_timeline_track(
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    media_id: u64,
    toast_title: &str,
    now: f64,
) {
    let Some(path) = state.media_by_id(media_id).map(|a| a.path.clone()) else {
        return;
    };
    let was_empty = state.timeline_clips.is_empty();
    let start = if was_empty {
        0.0
    } else {
        state.timeline_playhead_secs.max(0.0)
    };
    let ts = media_import::local_time_hms();
    // Passing `track_index = 0` lets `add_media_to_timeline_on_track` route Audio clips via
    // `find_free_audio_track(start, dur)` onto the topmost non-overlapping Audio track.
    if state
        .add_media_to_timeline_on_track(media_id, 0.0, 1.0, 0, start, false, ts)
        .is_some()
    {
        if was_empty {
            let (vp_w, left_m) = ui_state.timeline_viewport_metrics();
            state.zoom_for_first_clip_in_empty_timeline(vp_w, left_m);
            ui_state.timeline_scroll_x = 0.0;
        }
        if !ui_state.media_waveforms.contains_key(&media_id) {
            let peaks = audio::extract_audio_waveform_peaks(Path::new(&path));
            if !peaks.is_empty() {
                ui_state.media_waveforms.insert(media_id, peaks);
            }
        }
        super::sync_track_live_audio(state, ui_state);
        ui_state.reset_player_cache();
        ui_state.show_toast(format!("Added \"{toast_title}\" to track"), now);
    }
}

/// Inserts an audio WAV/file path onto the dedicated timeline Audio track at playhead.
pub(super) fn add_audio_file_to_timeline_track(
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    path: String,
    file_name: String,
    duration_secs: f64,
    toast_title: &str,
    now: f64,
) {
    let was_empty = state.timeline_clips.is_empty();
    let ts = media_import::local_time_hms();
    if let Some((mid, _cid)) = state.add_recorded_voiceover(
        path.clone(),
        file_name,
        duration_secs,
        state.timeline_playhead_secs,
        ts,
    ) {
        if was_empty {
            let (vp_w, left_m) = ui_state.timeline_viewport_metrics();
            state.zoom_for_first_clip_in_empty_timeline(vp_w, left_m);
            ui_state.timeline_scroll_x = 0.0;
        }
        let peaks = audio::extract_audio_waveform_peaks(Path::new(&path));
        if !peaks.is_empty() {
            ui_state.media_waveforms.insert(mid, peaks);
        }
        super::sync_track_live_audio(state, ui_state);
        ui_state.reset_player_cache();
        ui_state.show_toast(format!("Added \"{toast_title}\" to track"), now);
    }
}

/// Renders CapCut 10.0 Panel 1 `Audio` left navigation tree (`Import`, `Yours`,
/// `Generate` + cyan `Seed Audio` badge, `Music`, `Sound effects`, `Copyright`).
pub(super) fn show_audio_left_tree(
    ui: &mut egui::Ui,
    tree_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
) {
    if state.selected_audio_nav.is_hidden_in_audio_tree() {
        state.selected_audio_nav = AudioTreeSelection::default();
    }
    let mut tree_row_count: usize = 0;
    for g in AudioTreeGroup::VISIBLE {
        tree_row_count += 1;
        if state.is_audio_group_expanded(g) {
            tree_row_count += g.children().len();
        }
    }
    let tree_content_h = 15.0 + (tree_row_count as f32) * 32.0 + 8.0;
    let tree_max_scroll = (tree_content_h - tree_rect.height()).max(0.0);
    if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| tree_rect.contains(p))) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.1 {
            ui_state.audio_tree_scroll_y =
                (ui_state.audio_tree_scroll_y - dy).clamp(0.0, tree_max_scroll);
        }
    } else {
        ui_state.audio_tree_scroll_y = ui_state.audio_tree_scroll_y.clamp(0.0, tree_max_scroll);
    }

    ui.scope_builder(egui::UiBuilder::new().max_rect(tree_rect), |ui| {
        ui.set_clip_rect(tree_rect);
        let mut y = (tree_rect.min.y + 15.0 - ui_state.audio_tree_scroll_y).round();
        let row_x = (tree_rect.min.x + 8.0).round();
        let row_w = (tree_rect.width() - 16.0).max(40.0);

        for group in AudioTreeGroup::VISIBLE {
            let expanded = state.is_audio_group_expanded(group);
            let group_rect = Rect::from_min_size(Pos2::new(row_x, y), Vec2::new(row_w, 24.0));
            let hit = group_rect.intersect(tree_rect);
            let resp = if hit.is_positive() {
                ui.interact(
                    hit,
                    egui::Id::NULL.with(("ed_aud_grp", group as usize)),
                    Sense::click(),
                )
            } else {
                ui.interact(
                    Rect::NOTHING,
                    egui::Id::NULL.with(("ed_aud_grp", group as usize)),
                    Sense::hover(),
                )
            };
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.clicked() {
                state.click_audio_group(group);
            }
            let group_bg = if resp.hovered() {
                Color32::from_rgb(0x45, 0x45, 0x48)
            } else {
                rgb(EditorPalette::TREE_GROUP_BG)
            };
            ui.painter()
                .rect_filled(group_rect, CornerRadius::same(4), group_bg);
            let is_group_active = state.is_audio_group_active(group);
            let text_fg = if is_group_active {
                rgb(EditorPalette::BRAND_CYAN)
            } else {
                rgb(EditorPalette::TEXT_PRIMARY)
            };
            let weight = if is_group_active {
                CtWeight::Medium
            } else {
                CtWeight::Regular
            };
            let right_reserve = if group.has_children() { 22.0 } else { 10.0 };
            let max_lbl_w = (group_rect.width() - right_reserve).max(24.0);
            let disp_lbl = fit_label_ellipsis(
                ui,
                cleartype_text,
                group.label(),
                11.0,
                weight,
                text_fg,
                group_bg,
                max_lbl_w,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(group_rect.min.x + 8.0, group_rect.center().y.round()),
                &disp_lbl,
                11.0,
                weight,
                text_fg,
                group_bg,
            );

            if group.has_children() {
                paint_small_chevron(
                    ui.painter(),
                    Pos2::new(group_rect.max.x - 11.0, group_rect.center().y.round()),
                    expanded,
                    if is_group_active {
                        rgb(EditorPalette::BRAND_CYAN)
                    } else {
                        Color32::from_rgb(0xB8, 0xB8, 0xBE)
                    },
                );
            }

            if let Some(badge_txt) = group.badge_text() {
                let badge = Rect::from_min_size(
                    Pos2::new(
                        (group_rect.max.x - 45.0).round(),
                        (group_rect.min.y - 6.0).round(),
                    ),
                    Vec2::new(45.0, 11.0),
                );
                let badge_bg = Color32::from_rgb(0x00, 0xD6, 0xE2);
                ui.painter().rect_filled(badge, CornerRadius::same(3), badge_bg);
                ui.painter().text(
                    badge.center(),
                    Align2::CENTER_CENTER,
                    badge_txt,
                    FontId::new(7.5, FontFamily::Proportional),
                    Color32::from_rgb(0x0B, 0x18, 0x1A),
                );
            }

            y += 32.0;

            if expanded {
                for &child in group.children() {
                    let child_rect =
                        Rect::from_min_size(Pos2::new(row_x, y), Vec2::new(row_w, 24.0));
                    let chit = child_rect.intersect(tree_rect);
                    let cresp = if chit.is_positive() {
                        ui.interact(
                            chit,
                            egui::Id::NULL.with(("ed_aud_child", child as usize)),
                            Sense::click(),
                        )
                    } else {
                        ui.interact(
                            Rect::NOTHING,
                            egui::Id::NULL.with(("ed_aud_child", child as usize)),
                            Sense::hover(),
                        )
                    };
                    let selected =
                        state.selected_audio_nav == AudioTreeSelection::GroupChild(group, child);
                    if cresp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if cresp.clicked() {
                        state.select_audio_child(group, child);
                    }
                    let cbg = if selected {
                        let c = if cresp.hovered() {
                            Color32::from_rgb(0x45, 0x45, 0x48)
                        } else {
                            rgb(EditorPalette::TREE_ACTIVE_BG)
                        };
                        ui.painter().rect_filled(child_rect, CornerRadius::same(4), c);
                        c
                    } else if cresp.hovered() {
                        let c = Color32::from_rgb(0x2E, 0x2E, 0x32);
                        ui.painter().rect_filled(child_rect, CornerRadius::same(4), c);
                        c
                    } else {
                        panel_bg
                    };
                    let cfg = if selected {
                        rgb(EditorPalette::BRAND_CYAN)
                    } else {
                        rgb(EditorPalette::TEXT_SECONDARY)
                    };
                    let cweight = if selected {
                        CtWeight::Medium
                    } else {
                        CtWeight::Regular
                    };
                    let cmax_w = (child_rect.width() - 14.0).max(24.0);
                    let cdisp = fit_label_ellipsis(
                        ui,
                        cleartype_text,
                        child.label(),
                        11.0,
                        cweight,
                        cfg,
                        cbg,
                        cmax_w,
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(child_rect.min.x + 8.0, child_rect.center().y.round()),
                        &cdisp,
                        11.0,
                        cweight,
                        cfg,
                        cbg,
                    );
                    y += 32.0;
                }
            }
        }

        if tree_max_scroll > 0.0 {
            let track_h = (tree_rect.height() - 16.0).max(20.0);
            let thumb_h = (track_h * (tree_rect.height() / tree_content_h)).max(20.0);
            let ratio = ui_state.audio_tree_scroll_y / tree_max_scroll;
            let ty = tree_rect.min.y + 8.0 + (track_h - thumb_h) * ratio;
            let sb = Rect::from_min_size(Pos2::new(tree_rect.max.x - 4.0, ty), Vec2::new(2.5, thumb_h));
            ui.painter()
                .rect_filled(sb, CornerRadius::same(2), Color32::from_rgb(0x4C, 0x4C, 0x52));
        }
    });
}

/// Renders the active Panel 1 `Audio` view corresponding to `state.selected_audio_nav`.
#[allow(clippy::too_many_arguments)]
pub(super) fn show_audio_panel_content(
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
    let pending_extracts = poll_audio_extract_runtime(ui.ctx(), state, ui_state, now);
    let audition = poll_audio_track_audition(ui.ctx());
    let st_id = audio_library_ui_state_id();
    ui.ctx().data_mut(|d| {
        let mut ast = d.get_temp::<AudioLibraryUiState>(st_id).unwrap_or_default();
        ast.preview_playing_id = if audition.is_playing {
            audition.active_track_id.clone()
        } else {
            None
        };
        d.insert_temp(st_id, ast);
    });

    // CapCut `NewSoundInspector.qml` lines 686-708: dock `MusicPreviewPanel` (`height: 56` + `1px`
    // top split line) at the bottom of the right Audio pane whenever audio audition is active.
    let show_preview_bar = audition.active_track_id.is_some() && content_rect.height() >= 140.0;
    let body_content_rect = if show_preview_bar {
        Rect::from_min_max(
            content_rect.min,
            Pos2::new(content_rect.max.x, (content_rect.max.y - 57.0).round()),
        )
    } else {
        content_rect
    };

    match state.selected_audio_nav {
        AudioTreeSelection::Import => {
            show_audio_import_panel(
                ui,
                body_content_rect,
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                panel_bg,
                uv,
                now,
                &pending_extracts,
                &audition,
            );
        }
        AudioTreeSelection::GroupChild(AudioTreeGroup::Yours, AudioTreeChild::Favorites) => {
            show_audio_yours_favorites_panel(
                ui,
                body_content_rect,
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                panel_bg,
                uv,
                now,
            );
        }
        AudioTreeSelection::GroupChild(AudioTreeGroup::Yours, AudioTreeChild::BrandMusic) => {
            show_audio_brand_music_panel(
                ui,
                body_content_rect,
                state,
                ui_state,
                cleartype_text,
                panel_bg,
                now,
            );
        }
        AudioTreeSelection::GroupChild(AudioTreeGroup::Generate, AudioTreeChild::AudioGenerator) => {
            show_audio_seed_generator_panel(
                ui,
                body_content_rect,
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                panel_bg,
                uv,
                now,
            );
        }
        AudioTreeSelection::GroupChild(AudioTreeGroup::Music, child) => {
            show_audio_catalog_panel(
                ui,
                body_content_rect,
                AudioLibraryKind::Music,
                child,
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                panel_bg,
                uv,
                now,
            );
        }
        AudioTreeSelection::GroupChild(AudioTreeGroup::SoundEffects, child) => {
            show_audio_catalog_panel(
                ui,
                body_content_rect,
                AudioLibraryKind::SoundEffect,
                child,
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                panel_bg,
                uv,
                now,
            );
        }
        AudioTreeSelection::Copyright => {
            show_audio_copyright_panel(
                ui,
                body_content_rect,
                state,
                ui_state,
                cleartype_text,
                panel_bg,
                now,
            );
        }
        AudioTreeSelection::GroupChild(group, child) => {
            let lbl = format!("{} · {}", group.label(), child.label());
            cleartype_text.paint_center_w(
                ui,
                body_content_rect.center(),
                &lbl,
                12.5,
                CtWeight::SemiBold,
                rgb(EditorPalette::TEXT_SECONDARY),
                panel_bg,
            );
        }
    }

    if show_preview_bar {
        let bar_rect = Rect::from_min_max(
            Pos2::new(content_rect.min.x, body_content_rect.max.y),
            content_rect.max,
        );
        paint_music_preview_bar(ui, bar_rect, &audition, cleartype_text);
    }
}

/// Formats seconds as CapCut `MM:SS` (`MusicPreviewControlViewModel::convertMsToString`).
fn format_mm_ss(secs: f64) -> String {
    let total = secs.max(0.0).floor() as u64;
    let mins = total / 60;
    let rem = total % 60;
    format!("{mins:02}:{rem:02}")
}

/// Exact CapCut `qrc:/MaterialPanel/resource/Base/music_extract_button.svg` (`16×16` music note + tray).
fn paint_music_extract_button_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let sx = rect.width() / 16.0;
    let sy = rect.height() / 16.0;
    let pt = |x: f32, y: f32| Pos2::new(rect.min.x + x * sx, rect.min.y + y * sy);
    // Open tray base (`M2 6V12.5H14V6` with top ears)
    let stroke = Stroke::new((1.15 * sx.min(sy)).max(1.0), color);
    painter.line_segment([pt(2.0, 6.0), pt(4.5, 6.0)], stroke);
    painter.line_segment([pt(11.0, 6.0), pt(14.0, 6.0)], stroke);
    painter.line_segment([pt(2.0, 6.0), pt(2.0, 12.6)], stroke);
    painter.line_segment([pt(2.0, 12.6), pt(14.0, 12.6)], stroke);
    painter.line_segment([pt(14.0, 6.0), pt(14.0, 12.6)], stroke);
    // Music note stem, flag, and notehead
    painter.line_segment([pt(9.0, 3.2), pt(9.0, 8.0)], stroke);
    painter.line_segment([pt(9.0, 3.3), pt(11.2, 4.1)], Stroke::new((1.4 * sx.min(sy)).max(1.1), color));
    painter.circle_stroke(pt(7.6, 8.1), (1.35 * sx.min(sy)).max(1.1), stroke);
}

/// Exact CapCut `qrc:/MaterialPanel/resource/Sound/sound_icon_default.png` (`32×32` `#1E1E1E` dark square + note).
pub(super) fn paint_default_sound_icon(painter: &egui::Painter, rect: Rect) {
    painter.rect_filled(rect, CornerRadius::same(4), Color32::from_rgb(0x1E, 0x1E, 0x1E));
    let cx = rect.center().x;
    let cy = rect.center().y;
    let s = (rect.width() / 32.0).max(0.75);
    let note_col = Color32::from_rgb(0xD2, 0xD2, 0xD6);
    let st = Stroke::new(1.8 * s, note_col);
    // Stem + angled flag + notehead ring matching `sound_icon_default.png`
    painter.line_segment(
        [Pos2::new(cx + 1.0 * s, cy - 6.0 * s), Pos2::new(cx + 1.0 * s, cy + 3.2 * s)],
        st,
    );
    painter.line_segment(
        [Pos2::new(cx + 0.5 * s, cy - 5.6 * s), Pos2::new(cx + 5.6 * s, cy - 3.3 * s)],
        Stroke::new(2.0 * s, note_col),
    );
    painter.circle_stroke(Pos2::new(cx - 2.4 * s, cy + 3.2 * s), 3.2 * s, st);
}

/// Exact CapCut `MusicBaseNewItem.qml` / `MusicPreviewPanel.qml` `20×20` dark circle + Play/Pause glyph.
fn paint_audio_play_pause_overlay(painter: &egui::Painter, rect: Rect, is_playing: bool) {
    let c = rect.center();
    painter.circle_filled(c, 10.0, Color32::from_rgba_unmultiplied(0x16, 0x16, 0x17, 145));
    let fg = Color32::from_rgb(0xFA, 0xFA, 0xFA);
    if is_playing {
        // `musicpause.svg`: two crisp vertical bars
        let bar_st = Stroke::new(1.8, fg);
        painter.line_segment([Pos2::new(c.x - 2.3, c.y - 3.4), Pos2::new(c.x - 2.3, c.y + 3.4)], bar_st);
        painter.line_segment([Pos2::new(c.x + 2.3, c.y - 3.4), Pos2::new(c.x + 2.3, c.y + 3.4)], bar_st);
    } else {
        // `musicresume.svg`: right-pointing triangle
        let tri = vec![
            Pos2::new(c.x - 2.3, c.y - 3.8),
            Pos2::new(c.x + 3.8, c.y),
            Pos2::new(c.x - 2.3, c.y + 3.8),
        ];
        painter.add(egui::Shape::convex_polygon(tri, fg, Stroke::NONE));
    }
}

/// Exact CapCut `MusicBaseNewItem.qml` `addBtn` (`18×18` circle + `soundadd.png` crisp white `+`).
pub(super) fn paint_audio_row_add_button(painter: &egui::Painter, rect: Rect, hovered: bool) {
    let bg = if hovered {
        Color32::from_rgb(0x00, 0xC1, 0xCD)
    } else {
        Color32::from_rgb(0x1E, 0x1E, 0x1E)
    };
    let c = rect.center();
    painter.circle_filled(c, rect.width() * 0.5, bg);
    let st = Stroke::new(1.6, Color32::WHITE);
    painter.line_segment([Pos2::new(c.x - 4.0, c.y), Pos2::new(c.x + 4.0, c.y)], st);
    painter.line_segment([Pos2::new(c.x, c.y - 4.0), Pos2::new(c.x, c.y + 4.0)], st);
}

/// Animated loading ring (`MusicBaseNewItem.qml` `loading.svg`, 1.0s rotation).
fn paint_extract_spinner(painter: &egui::Painter, center: Pos2, radius: f32, now: f64) {
    painter.circle_stroke(
        center,
        radius,
        Stroke::new(1.8, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 45)),
    );
    let base_angle = (now as f32) * std::f32::consts::TAU;
    let steps = 12usize;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let a = base_angle + (i as f32 / steps as f32) * (std::f32::consts::PI * 1.15);
        pts.push(Pos2::new(center.x + radius * a.cos(), center.y + radius * a.sin()));
    }
    painter.add(egui::Shape::line(
        pts,
        Stroke::new(2.0, rgb(EditorPalette::BRAND_CYAN)),
    ));
}

/// Exact CapCut 10.0 `MusicPreviewPanel.qml` (`height: 56` + `1px` top divider) & `playhandle.svg`
/// docked at bottom of the Audio panel while auditioning local/extracted or catalog tracks.
fn paint_music_preview_bar(
    ui: &mut egui::Ui,
    bar_rect: Rect,
    audition: &AudioAuditionSnapshot,
    cleartype_text: &mut ClearTypeTextCache,
) {
    // `NewSoundInspector.qml:702-703`: `anchors { left: leftPanel.right; leftMargin: 1 }` so the
    // `1px #070709` vertical divider between the left Audio tree and right content stays unbroken.
    let left_x = (bar_rect.min.x + 1.0).min(bar_rect.max.x);
    let divider_y = bar_rect.min.y;
    ui.painter().line_segment(
        [Pos2::new(left_x, divider_y), Pos2::new(bar_rect.max.x, divider_y)],
        Stroke::new(1.0, Color32::from_rgb(0x34, 0x33, 0x37)),
    );
    let body = Rect::from_min_max(Pos2::new(left_x, divider_y + 1.0), bar_rect.max);
    let bar_bg = Color32::from_rgb(0x30, 0x30, 0x30);
    let cyan = Color32::from_rgb(0x00, 0xC1, 0xCD);
    ui.painter().rect_filled(
        body,
        CornerRadius {
            nw: 0,
            ne: 0,
            sw: 0,
            se: 8,
        },
        bar_bg,
    );

    // Left `40×40` thumbnail + centered Play/Pause toggle (`MusicPreviewPanel.qml` lines 52-123).
    // CapCut keeps `Qt.ArrowCursor` (`CursorIcon::Default`) over the preview thumbnail and close button.
    let thumb_r = Rect::from_min_size(
        Pos2::new((body.min.x + 12.0).round(), (body.center().y - 20.0).round()),
        Vec2::splat(40.0),
    );
    ui.painter()
        .rect_filled(thumb_r, CornerRadius::same(4), Color32::from_rgb(0x22, 0x22, 0x22));
    paint_audio_play_pause_overlay(ui.painter(), thumb_r, audition.is_playing);
    let play_resp = ui.interact(
        thumb_r,
        egui::Id::NULL.with("ed_aud_preview_play_pause"),
        Sense::click(),
    );
    if play_resp.clicked() {
        pause_or_resume_audition(ui.ctx());
    }

    // Right `24×24` circular stop/close button (`MusicPreviewPanel.qml` lines 213-238, `LVColor.Indigo0`).
    let stop_r = Rect::from_min_size(
        Pos2::new((body.max.x - 12.0 - 24.0).round(), (body.center().y - 12.0).round()),
        Vec2::splat(24.0),
    );
    let stop_resp = ui.interact(
        stop_r,
        egui::Id::NULL.with("ed_aud_preview_stop_btn"),
        Sense::click(),
    );
    let stop_bg = if stop_resp.hovered() {
        Color32::from_rgb(0x60, 0x60, 0x66)
    } else {
        Color32::from_rgb(0x50, 0x50, 0x56)
    };
    ui.painter().circle_filled(stop_r.center(), 12.0, stop_bg);
    let xc = stop_r.center();
    let xst = Stroke::new(1.4, Color32::from_rgb(0xDC, 0xDC, 0xE0));
    ui.painter().line_segment([Pos2::new(xc.x - 3.5, xc.y - 3.5), Pos2::new(xc.x + 3.5, xc.y + 3.5)], xst);
    ui.painter().line_segment([Pos2::new(xc.x + 3.5, xc.y - 3.5), Pos2::new(xc.x - 3.5, xc.y + 3.5)], xst);
    if stop_resp.clicked() {
        stop_audition(ui.ctx());
    }

    // Title (`MusicPreviewPanel.qml` lines 125-149).
    let text_left = thumb_r.max.x + 8.0;
    let text_right = (stop_r.min.x - 24.0).max(text_left + 40.0);
    let title_full = if audition.author.is_empty() {
        audition.title.clone()
    } else {
        format!("{} - {}", audition.title, audition.author)
    };
    let title_disp = fit_label_ellipsis(
        ui,
        cleartype_text,
        &title_full,
        12.0,
        CtWeight::Regular,
        Color32::WHITE,
        bar_bg,
        text_right - text_left,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(text_left, (thumb_r.min.y + 10.0).round()),
        &title_disp,
        12.0,
        CtWeight::Regular,
        Color32::WHITE,
        bar_bg,
    );

    // Current time (`#00C1CD`) | Total time (`#7E7E82`) + interactive `playhandle.svg` slider.
    let time_y = (body.max.y - 14.0).round();
    let cur_str = format_mm_ss(audition.current_secs);
    let tot_str = format_mm_ss(audition.duration_secs);
    let cur_w = cleartype_text.measure_width(
        ui,
        &cur_str,
        11.5,
        CtWeight::Regular,
        cyan,
        bar_bg,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(text_left, time_y),
        &cur_str,
        11.5,
        CtWeight::Regular,
        cyan,
        bar_bg,
    );
    let sep_x = (text_left + cur_w + 4.0).round();
    ui.painter().line_segment(
        [Pos2::new(sep_x, time_y - 4.0), Pos2::new(sep_x, time_y + 4.0)],
        Stroke::new(1.0, Color32::from_rgb(0x46, 0x46, 0x4A)),
    );
    let tot_x = sep_x + 5.0;
    let tot_w = cleartype_text.measure_width(
        ui,
        &tot_str,
        11.5,
        CtWeight::Regular,
        Color32::from_rgb(0x7E, 0x7E, 0x82),
        bar_bg,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(tot_x, time_y),
        &tot_str,
        11.5,
        CtWeight::Regular,
        Color32::from_rgb(0x7E, 0x7E, 0x82),
        bar_bg,
    );

    let slider_left = (tot_x + tot_w + 10.0).round();
    let slider_right = text_right;
    if slider_right - slider_left >= 28.0 {
        let slider_r = Rect::from_min_max(
            Pos2::new(slider_left, time_y - 8.0),
            Pos2::new(slider_right, time_y + 8.0),
        );
        let sresp = ui.interact(
            slider_r,
            egui::Id::NULL.with("ed_aud_preview_seek_slider"),
            Sense::click_and_drag(),
        );
        if sresp.hovered() || sresp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let dur = audition.duration_secs.max(0.1);
        let ratio = (audition.current_secs / dur).clamp(0.0, 1.0) as f32;
        let track_r = Rect::from_min_max(
            Pos2::new(slider_left, time_y - 1.0),
            Pos2::new(slider_right, time_y + 1.0),
        );
        ui.painter().rect_filled(
            track_r,
            CornerRadius::same(1),
            Color32::from_rgb(0x4D, 0x4D, 0x4D),
        );
        let fill_x = slider_left + (slider_right - slider_left) * ratio;
        if fill_x > slider_left {
            ui.painter().rect_filled(
                Rect::from_min_max(track_r.min, Pos2::new(fill_x, track_r.max.y)),
                CornerRadius::same(1),
                cyan,
            );
        }
        // CapCut `playhandle.svg`: `<circle r="3" fill="#00C1CD" stroke="#FFF" stroke-width="2"/>`.
        let thumb_c = Pos2::new(fill_x, time_y);
        ui.painter().circle_filled(thumb_c, 4.2, Color32::WHITE);
        ui.painter().circle_filled(thumb_c, 2.3, cyan);

        if sresp.clicked() || sresp.dragged() {
            if let Some(pos) = sresp.interact_pointer_pos() {
                let frac = ((pos.x - slider_left) / (slider_right - slider_left).max(1.0))
                    .clamp(0.0, 1.0);
                seek_audition(ui.ctx(), f64::from(frac) * dur);
            }
        }
    }
}

/// Wraps short copy text across whitespace to fit `max_w` (CapCut `OneButtonOneLine.qml` `WordWrap`).
fn wrap_copy_lines(
    ui: &egui::Ui,
    cleartype_text: &mut ClearTypeTextCache,
    text: &str,
    size: f32,
    weight: CtWeight,
    fg: Color32,
    bg: Color32,
    max_w: f32,
) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let cand = if cur.is_empty() {
            word.to_owned()
        } else {
            format!("{cur} {word}")
        };
        if !cur.is_empty() && cleartype_text.measure_width(ui, &cand, size, weight, fg, bg) > max_w {
            lines.push(cur);
            cur = word.to_owned();
        } else {
            cur = cand;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

/// CapCut 10.0 `ImportAndLocalAudioList.qml` + `OneButtonOneLine.qml` + `MusicBaseNewItem.qml`.
#[allow(clippy::too_many_arguments)]
fn show_audio_import_panel(
    ui: &mut egui::Ui,
    content_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
    pending_extracts: &[PendingAudioExtract],
    audition: &AudioAuditionSnapshot,
) {
    let st_id = audio_library_ui_state_id();
    let mut ast = ui
        .ctx()
        .data(|d| d.get_temp::<AudioLibraryUiState>(st_id))
        .unwrap_or_default();

    let pad_x = 12.0;
    let left_x = (content_rect.min.x + pad_x).round();
    let right_x = (content_rect.max.x - pad_x).round();
    let card_w = (right_x - left_x).max(120.0);
    let top_y = (content_rect.min.y + 12.0).round();

    let audio_assets: Vec<ImportedMediaAsset> = state
        .imported_media
        .iter()
        .filter(|m| m.kind == MediaAssetKind::Audio)
        .cloned()
        .collect();

    if audio_assets.is_empty() && pending_extracts.is_empty() {
        // Exact CapCut 10.0 `OneButtonOneLine.qml` empty state (`media_1797940561647_7e61f52d.png`):
        //   - Card fill `#373737` (`LVColor.White0A`), `radius: 8`, `margins: 12`
        //   - Card height `102 + tipText.implicitHeight` -> `114px` single-line (`126px` wrapped)
        //   - Inner margins `left: 20, right: 20, top: 24, bottom: 24`
        //   - Title `"Extract audio"` (`14px` SemiBold `#FFFFFF`) + VIP diamond (`+4px`, `12×12`)
        //   - Subtitle `"Extract audio from video"` (`10px` Regular `#A2A2A6`, `topMargin: 4`, WordWrap)
        //   - `LVButton` `"Import"` (`72×24`, `radius: 4`, right `-20px`, verticalCenter, `#4F4F4F`)
        let card_bg = Color32::from_rgb(0x37, 0x37, 0x37);
        let sub_fg = Color32::from_rgb(0xA2, 0xA2, 0xA6);
        let btn_w = 72.0_f32;
        let btn_h = 24.0_f32;
        let max_sub_w = (card_w - 20.0 - 20.0 - btn_w - 12.0).max(60.0);
        let sub_lines = wrap_copy_lines(
            ui,
            cleartype_text,
            "Extract audio from video",
            10.0,
            CtWeight::Regular,
            sub_fg,
            card_bg,
            max_sub_w,
        );
        let sub_implicit_h = (sub_lines.len() as f32) * 12.0;
        let card_h = (102.0 + sub_implicit_h).round();
        let card_r = Rect::from_min_size(Pos2::new(left_x, top_y), Vec2::new(card_w, card_h));
        ui.painter()
            .rect_filled(card_r, CornerRadius::same(8), card_bg);

        let inner_left = (card_r.min.x + 20.0).round();
        let inner_top = (card_r.min.y + 24.0).round();
        let title_cy = (inner_top + 7.0).round();
        let title_w = cleartype_text.measure_width(
            ui,
            "Extract audio",
            14.0,
            CtWeight::SemiBold,
            Color32::WHITE,
            card_bg,
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(inner_left, title_cy),
            "Extract audio",
            14.0,
            CtWeight::SemiBold,
            Color32::WHITE,
            card_bg,
        );
        ui.painter().image(
            editor_icons.proj_vip_diamond.id(),
            Rect::from_min_size(
                Pos2::new((inner_left + title_w + 4.0).round(), (title_cy - 6.0).round()),
                Vec2::splat(12.0),
            ),
            uv,
            Color32::WHITE,
        );

        let sub_start_y = (inner_top + 25.0).round();
        for (li, line) in sub_lines.iter().enumerate() {
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(inner_left, sub_start_y + (li as f32) * 12.0),
                line,
                10.0,
                CtWeight::Regular,
                sub_fg,
                card_bg,
            );
        }

        let imp_r = Rect::from_min_size(
            Pos2::new(
                (card_r.max.x - 20.0 - btn_w).round(),
                (card_r.center().y - btn_h * 0.5).round(),
            ),
            Vec2::new(btn_w, btn_h),
        );
        let imp_resp = ui.interact(
            imp_r,
            egui::Id::NULL.with("ed_aud_extract_import_btn"),
            Sense::click(),
        );
        if imp_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let imp_bg = if imp_resp.is_pointer_button_down_on() {
            Color32::from_rgb(0x3C, 0x3C, 0x3C)
        } else if imp_resp.hovered() {
            Color32::from_rgb(0x5A, 0x5A, 0x5A)
        } else {
            Color32::from_rgb(0x4F, 0x4F, 0x4F)
        };
        ui.painter()
            .rect_filled(imp_r, CornerRadius::same(4), imp_bg);
        cleartype_text.paint_center_w(
            ui,
            imp_r.center(),
            "Import",
            11.0,
            CtWeight::SemiBold,
            Color32::WHITE,
            imp_bg,
        );
        if imp_resp.clicked() {
            trigger_audio_extract_dialog(ui.ctx());
        }
        ast.import_context_menu = None;
        ui.ctx().data_mut(|d| d.insert_temp(st_id, ast));
        return;
    }

    // Non-empty state (`ImportAndLocalAudioList.qml` lines 116-211):
    // Compact top-left `Extract audio` button (`height: 24`, `radius: 4`, `topMargin: 12`, `leftMargin: 12`)
    let lbl_w = cleartype_text.measure_width(
        ui,
        "Extract audio",
        11.0,
        CtWeight::SemiBold,
        Color32::WHITE,
        Color32::from_rgb(0x37, 0x37, 0x37),
    );
    let icon_w = 14.0_f32;
    let vip_w = 12.0_f32;
    let small_btn_w = (12.0 + icon_w + 4.0 + lbl_w + 4.0 + vip_w + 12.0).ceil();
    let small_btn_r = Rect::from_min_size(Pos2::new(left_x, top_y), Vec2::new(small_btn_w, 24.0));
    let small_resp = ui.interact(
        small_btn_r,
        egui::Id::NULL.with("ed_aud_extract_small_btn"),
        Sense::click(),
    );
    let small_bg = if small_resp.is_pointer_button_down_on() {
        Color32::from_rgb(0x2F, 0x2F, 0x31)
    } else if small_resp.hovered() {
        Color32::from_rgb(0x47, 0x47, 0x47)
    } else {
        Color32::from_rgb(0x37, 0x37, 0x37)
    };
    ui.painter()
        .rect_filled(small_btn_r, CornerRadius::same(4), small_bg);

    let icon_x = (small_btn_r.min.x + 12.0).round();
    paint_music_extract_button_icon(
        ui.painter(),
        Rect::from_min_size(
            Pos2::new(icon_x, (small_btn_r.center().y - 7.0).round()),
            Vec2::splat(icon_w),
        ),
        Color32::from_rgb(0xD4, 0xD4, 0xD4),
    );
    let lbl_x = icon_x + icon_w + 4.0;
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(lbl_x, small_btn_r.center().y.round()),
        "Extract audio",
        11.0,
        CtWeight::SemiBold,
        Color32::WHITE,
        small_bg,
    );
    ui.painter().image(
        editor_icons.proj_vip_diamond.id(),
        Rect::from_min_size(
            Pos2::new((lbl_x + lbl_w + 4.0).round(), (small_btn_r.center().y - 6.0).round()),
            Vec2::splat(vip_w),
        ),
        uv,
        Color32::WHITE,
    );
    if small_resp.clicked() {
        ast.import_context_menu = None;
        trigger_audio_extract_dialog(ui.ctx());
    }

    // Scrollable extracted/local audio list (`ImportAndLocalAudioList.qml` lines 181-211 + `MusicBaseNewItem.qml`):
    // `itemHeight: 48`, `itemRowSpacing: 12`, `leftMargin: 12`, `rightMargin: 12`.
    let list_r = Rect::from_min_max(
        Pos2::new(left_x, (small_btn_r.max.y + 12.0).round()),
        Pos2::new(right_x, (content_rect.max.y - 8.0).max(small_btn_r.max.y + 68.0)),
    );
    let row_h = 48.0_f32;
    let row_pitch = 60.0_f32;
    let row_count = pending_extracts.len() + audio_assets.len();
    let total_h = (row_count as f32) * row_pitch;
    update_grid_scroll(ui, list_r, total_h, &mut ast.import_scroll_y);

    let mut add_item: Option<(u64, String)> = None;
    let mut add_tooltip_anchor: Option<Pos2> = None;
    let mut audition_item: Option<ImportedMediaAsset> = None;
    let mut open_ctx_menu: Option<(u64, Pos2)> = None;
    let mut pending_drag: Option<(u64, Pos2, f32, String, String)> = None;
    let mut any_row_hit = false;

    ui.scope_builder(egui::UiBuilder::new().max_rect(list_r), |ui| {
        ui.set_clip_rect(list_r);
        let mut ry = (list_r.min.y - ast.import_scroll_y).round();

        // In-flight background FFmpeg extraction rows (`Extracting audio...`).
        for pending in pending_extracts {
            let rr = Rect::from_min_size(Pos2::new(left_x, ry), Vec2::new(card_w, row_h));
            let rbg = Color32::from_rgb(0x3B, 0x3B, 0x3B);
            ui.painter().rect_filled(rr, CornerRadius::same(8), rbg);
            let icon_r = Rect::from_min_size(
                Pos2::new((rr.min.x + 8.0).round(), (rr.center().y - 16.0).round()),
                Vec2::splat(32.0),
            );
            ui.painter()
                .rect_filled(icon_r, CornerRadius::same(4), Color32::from_rgb(0x1E, 0x1E, 0x1E));
            paint_extract_spinner(ui.painter(), icon_r.center(), 7.5, now);

            let text_x = icon_r.max.x + 8.0;
            let max_name_w = (rr.max.x - text_x - 16.0).max(40.0);
            let name_disp = fit_label_ellipsis(
                ui,
                cleartype_text,
                &pending.display_name,
                11.0,
                CtWeight::SemiBold,
                Color32::WHITE,
                rbg,
                max_name_w,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(text_x, (rr.min.y + 15.0).round()),
                &name_disp,
                11.0,
                CtWeight::SemiBold,
                Color32::WHITE,
                rbg,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(text_x, (rr.min.y + 32.0).round()),
                "Extracting audio...",
                10.0,
                CtWeight::Regular,
                Color32::from_rgb(0x00, 0xC1, 0xCD),
                rbg,
            );
            ui.ctx().request_repaint();
            ry += row_pitch;
        }

        // Completed extracted / local audio items (`MusicBaseNewItem.qml` 1:1 parity):
        //   - Fill: `#3B3B3B` idle & selected (never tinted teal), subtle `#424242` hover when idle
        //   - Active selection border: `2.0px #00C1CD` (`r=8`)
        //   - Title stays `#FFFFFF` always; `32×32` `#1E1E1E` icon shows Play/Pause overlay ONLY when active
        for (idx, item) in audio_assets.iter().enumerate() {
            let rr = Rect::from_min_size(Pos2::new(left_x, ry), Vec2::new(card_w, row_h));
            let add_r = Rect::from_min_size(
                Pos2::new((rr.max.x - 8.0 - 18.0).round(), (rr.center().y - 9.0).round()),
                Vec2::splat(18.0),
            );
            let row_vis = rr.intersect(list_r);
            let add_vis = add_r.intersect(list_r);
            let over_add = ui.input(|i| {
                i.pointer
                    .hover_pos()
                    .or_else(|| i.pointer.interact_pos())
                    .is_some_and(|p| add_vis.is_positive() && add_vis.contains(p))
            });
            let row_resp = ui.interact(
                row_vis,
                egui::Id::NULL.with(("ed_aud_imp_row", idx, item.id)),
                if row_vis.is_positive() && !over_add {
                    Sense::click_and_drag()
                } else {
                    Sense::hover()
                },
            );
            let add_resp = ui.interact(
                add_vis,
                egui::Id::NULL.with(("ed_aud_imp_add", idx, item.id)),
                if add_vis.is_positive() {
                    Sense::click()
                } else {
                    Sense::hover()
                },
            );
            if row_resp.is_pointer_button_down_on()
                && !add_resp.is_pointer_button_down_on()
                && ui_state.dragging_media_id.is_none()
                && ui_state.media_drag_candidate.is_none()
            {
                if let Some(press_pos) = ui.input(|i| i.pointer.press_origin()) {
                    if !add_r.contains(press_pos) {
                        pending_drag = Some((
                            item.id,
                            press_pos,
                            rr.width(),
                            item.file_name.clone(),
                            item.format_card_duration(),
                        ));
                    }
                }
            }
            let tid = local_audio_track_id(item.id);
            let is_active = audition.active_track_id.as_deref() == Some(tid.as_str());
            let is_playing = is_active && audition.is_playing;
            let hovered = row_resp.hovered() || add_resp.hovered();
            let rbg = if is_active {
                Color32::from_rgb(0x3B, 0x3B, 0x3B)
            } else if hovered {
                Color32::from_rgb(0x42, 0x42, 0x42)
            } else {
                Color32::from_rgb(0x3B, 0x3B, 0x3B)
            };
            ui.painter().rect_filled(rr, CornerRadius::same(8), rbg);
            if is_active {
                ui.painter().rect_stroke(
                    rr,
                    CornerRadius::same(8),
                    Stroke::new(2.0, Color32::from_rgb(0x00, 0xC1, 0xCD)),
                    StrokeKind::Inside,
                );
            }

            // Left `32×32` `sound_icon_default` tile (`leftMargin: 8`, `radius: 4`, `#1E1E1E`).
            let icon_r = Rect::from_min_size(
                Pos2::new((rr.min.x + 8.0).round(), (rr.center().y - 16.0).round()),
                Vec2::splat(32.0),
            );
            paint_default_sound_icon(ui.painter(), icon_r);
            if is_active {
                paint_audio_play_pause_overlay(ui.painter(), icon_r, is_playing);
            }

            let text_x = icon_r.max.x + 8.0;
            let max_name_w = (add_r.min.x - text_x - 8.0).max(40.0);
            let name_disp = fit_label_ellipsis(
                ui,
                cleartype_text,
                &item.file_name,
                11.0,
                CtWeight::SemiBold,
                Color32::WHITE,
                rbg,
                max_name_w,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(text_x, (rr.min.y + 15.0).round()),
                &name_disp,
                11.0,
                CtWeight::SemiBold,
                Color32::WHITE,
                rbg,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(text_x, (rr.min.y + 32.0).round()),
                &item.format_card_duration(),
                10.0,
                CtWeight::Regular,
                Color32::from_rgb(0x8E, 0x8E, 0x98),
                rbg,
            );

            // CapCut 10.0 `MusicBaseNewItem.qml` (`971b559a.png`, `f_016.png`, `f_025.png`):
            // hovering anywhere on the row turns the right `+` circle cyan `#00C1CD`; hovering `+`
            // directly shows CapCut's dark `"Add to track"` tooltip while keeping `Qt.ArrowCursor`.
            paint_audio_row_add_button(ui.painter(), add_r, hovered);
            if add_resp.hovered() && ui_state.dragging_media_id.is_none() {
                add_tooltip_anchor = Some(Pos2::new(add_r.center().x, add_r.max.y + 6.0));
            }

            if add_resp.clicked() || row_resp.double_clicked() {
                any_row_hit = true;
                add_item = Some((item.id, item.file_name.clone()));
            } else if row_resp.clicked() {
                any_row_hit = true;
                audition_item = Some(item.clone());
            } else if row_resp.secondary_clicked() {
                any_row_hit = true;
                if let Some(pos) = row_resp.interact_pointer_pos() {
                    open_ctx_menu = Some((item.id, pos));
                }
            }
            ry += row_pitch;
        }
    });

    // Clicking empty background inside `Audio > Import` below all rows deselects & stops audition
    // (`MusicBaseNewItem.qml` lines 70-74: `!baseViewModel.selected => stopPlay()`).
    if !any_row_hit
        && ast.import_context_menu.is_none()
        && audition.active_track_id.as_deref().is_some_and(|id| id.starts_with("local_audio_"))
        && ui.input(|i| {
            i.pointer.primary_clicked()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| list_r.contains(p) && p.y >= list_r.min.y + total_h - ast.import_scroll_y)
        })
    {
        stop_audition(ui.ctx());
    }

    if let Some(anchor) = add_tooltip_anchor {
        super::media_library_ui::paint_small_dark_tooltip(ui, anchor, "Add to track", cleartype_text);
    }

    if let Some((mid, name)) = add_item {
        add_existing_audio_media_to_timeline_track(state, ui_state, mid, &name, now);
    }
    if let Some((mid, press_pos, width, title, duration_label)) = pending_drag {
        ui_state.media_drag_candidate = Some(MediaDragCandidate {
            media_id: mid,
            press_pos,
        });
        ui_state.dragging_library_card = None;
        ui_state.dragging_audio_row = Some(AudioRowDragVisual {
            width,
            title,
            duration_label,
        });
    }
    if let Some(item) = audition_item {
        ast.import_context_menu = None;
        toggle_local_audio_audition(ui.ctx(), &item);
    }
    if let Some((mid, pos)) = open_ctx_menu {
        ast.import_context_menu = Some((mid, pos));
    }

    // CapCut `MusicBaseNewItem.qml` right-click `LVMenu` (`Delete`).
    if let Some((menu_media_id, anchor_pos)) = ast.import_context_menu {
        let mut close_menu = false;
        let mut delete_id: Option<u64> = None;
        egui::Area::new(egui::Id::NULL.with("ed_aud_imp_ctx_menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(anchor_pos)
            .show(ui.ctx(), |ui| {
                let menu_r = Rect::from_min_size(anchor_pos, Vec2::new(104.0, 34.0));
                let mbg = Color32::from_rgb(0x2B, 0x2B, 0x2F);
                ui.painter().rect_filled(menu_r, CornerRadius::same(6), mbg);
                ui.painter().rect_stroke(
                    menu_r,
                    CornerRadius::same(6),
                    Stroke::new(1.0, Color32::from_rgb(0x42, 0x42, 0x48)),
                    StrokeKind::Inside,
                );
                let item_r = menu_r.shrink(4.0);
                let del_resp = ui.interact(
                    item_r,
                    egui::Id::NULL.with("ed_aud_imp_ctx_delete"),
                    Sense::click(),
                );
                if del_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let ibg = if del_resp.hovered() {
                    Color32::from_rgb(0x3D, 0x3D, 0x44)
                } else {
                    mbg
                };
                ui.painter().rect_filled(item_r, CornerRadius::same(4), ibg);
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(item_r.min.x + 10.0, item_r.center().y.round()),
                    "Delete",
                    11.0,
                    CtWeight::Regular,
                    Color32::from_rgb(0xF0, 0xF0, 0xF4),
                    ibg,
                );
                if del_resp.clicked() {
                    delete_id = Some(menu_media_id);
                    close_menu = true;
                } else if ui.input(|i| {
                    i.key_pressed(egui::Key::Escape)
                        || (i.pointer.primary_clicked()
                            && i.pointer
                                .interact_pos()
                                .is_none_or(|p| !menu_r.contains(p)))
                }) {
                    close_menu = true;
                }
            });
        if let Some(did) = delete_id {
            let tid = local_audio_track_id(did);
            stop_audition_if_id(ui.ctx(), &tid);
            if state.remove_imported_media(&[did], false, media_import::local_time_hms()) > 0 {
                ui_state.media_waveforms.remove(&did);
                ui_state.show_toast("Deleted extracted audio", now);
            }
        }
        if close_menu {
            ast.import_context_menu = None;
        }
    }

    let _ = panel_bg;
    ui.ctx().data_mut(|d| d.insert_temp(st_id, ast));
}

#[allow(clippy::too_many_arguments)]
fn show_audio_catalog_panel(
    ui: &mut egui::Ui,
    content_rect: Rect,
    kind: AudioLibraryKind,
    child: AudioTreeChild,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
) {
    let pad_x = 12.0;
    let left_x = (content_rect.min.x + pad_x).round();
    let right_x = (content_rect.max.x - pad_x).round();
    let top_y = (content_rect.min.y + 10.0).round();

    let st_id = audio_library_ui_state_id();
    let mut ast = ui
        .ctx()
        .data(|d| d.get_temp::<AudioLibraryUiState>(st_id))
        .unwrap_or_default();
    let playing_id = ast.preview_playing_id.clone();

    let (hint_text, empty_msg, search_salt, browser) = match kind {
        AudioLibraryKind::Music => (
            "People are searching power arabic israyanibeni",
            "No matching music tracks found",
            "ed_aud_music_search",
            &mut ast.music_browser,
        ),
        AudioLibraryKind::SoundEffect => (
            "People are searching typing",
            "No matching sound effects found",
            "ed_aud_sfx_search",
            &mut ast.sfx_browser,
        ),
    };

    let flt_r = paint_commercial_filter_button_with_flag(
        ui,
        right_x,
        top_y,
        browser.commercial_only,
        &mut browser.filter_open,
        match kind {
            AudioLibraryKind::Music => "ed_aud_music_filter_btn",
            AudioLibraryKind::SoundEffect => "ed_aud_sfx_filter_btn",
        },
    );

    let search_r = Rect::from_min_max(
        Pos2::new(left_x, top_y),
        Pos2::new((flt_r.min.x - 6.0).max(left_x + 90.0), top_y + 24.0),
    );
    paint_panel_search_box(
        ui,
        search_r,
        &mut browser.search,
        hint_text,
        editor_icons.media_bar_search.id(),
        cleartype_text,
        uv,
        search_salt,
    );

    let heading = if browser.search.trim().is_empty() {
        child.label().to_owned()
    } else {
        format!("Results ({})", browser.search.trim())
    };
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, (top_y + 36.0).round()),
        &heading,
        11.5,
        CtWeight::Medium,
        Color32::from_rgb(0xD8, 0xD8, 0xE0),
        panel_bg,
    );

    let items = filter_audio_catalog(kind, Some(child), &browser.search, browser.commercial_only);
    let body_r = Rect::from_min_max(
        Pos2::new(left_x, (top_y + 52.0).round()),
        Pos2::new(right_x, (content_rect.max.y - 6.0).max(top_y + 110.0)),
    );
    if items.is_empty() {
        cleartype_text.paint_center_w(
            ui,
            body_r.center(),
            empty_msg,
            11.0,
            CtWeight::Regular,
            rgb(EditorPalette::TEXT_MUTED),
            panel_bg,
        );
    } else {
        paint_audio_track_rows(
            ui,
            body_r,
            &items,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            panel_bg,
            uv,
            now,
            &mut browser.scroll_y,
            playing_id.as_deref(),
            match kind {
                AudioLibraryKind::Music => "ed_aud_music_row",
                AudioLibraryKind::SoundEffect => "ed_aud_sfx_row",
            },
        );
    }

    if browser.filter_open {
        paint_commercial_filter_popup(
            ui.ctx(),
            flt_r,
            &mut browser.commercial_only,
            &mut browser.filter_open,
            cleartype_text,
            match kind {
                AudioLibraryKind::Music => "ed_aud_music_filter_popup",
                AudioLibraryKind::SoundEffect => "ed_aud_sfx_filter_popup",
            },
        );
    }

    ui.ctx().data_mut(|d| d.insert_temp(st_id, ast));
}

#[allow(clippy::too_many_arguments)]
fn show_audio_yours_favorites_panel(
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
    let pad_x = 12.0;
    let left_x = (content_rect.min.x + pad_x).round();
    let right_x = (content_rect.max.x - pad_x).round();
    let top_y = (content_rect.min.y + 10.0).round();

    let st_id = audio_library_ui_state_id();
    let mut ast = ui
        .ctx()
        .data(|d| d.get_temp::<AudioLibraryUiState>(st_id))
        .unwrap_or_default();

    let pills = [
        (AudioFavoritesSubTab::Music, "Music", "ed_aud_fav_tab_music"),
        (
            AudioFavoritesSubTab::SoundEffects,
            "Sound effects",
            "ed_aud_fav_tab_sfx",
        ),
        (
            AudioFavoritesSubTab::TikTokSounds,
            "TikTok sounds",
            "ed_aud_fav_tab_tiktok",
        ),
    ];
    let mut cursor_x = left_x;
    for (tab, label, id_salt) in pills {
        let w = (cleartype_text.measure_width(ui, label, 11.0, CtWeight::SemiBold, Color32::WHITE, panel_bg)
            + 16.0)
            .ceil();
        let pr = Rect::from_min_size(Pos2::new(cursor_x, top_y), Vec2::new(w, 24.0));
        let resp = ui.interact(pr, egui::Id::NULL.with(id_salt), Sense::click());
        paint_pill_tab(ui, pr, label, ast.fav_tab == tab, resp.hovered(), cleartype_text);
        if resp.clicked() {
            ast.fav_tab = tab;
            ast.filter_popup_open = false;
        }
        cursor_x = pr.max.x + 6.0;
    }

    let mut flt_anchor: Option<Rect> = None;
    if ast.fav_tab == AudioFavoritesSubTab::TikTokSounds {
        let ref_r = Rect::from_min_size(Pos2::new((right_x - 24.0).round(), top_y), Vec2::splat(24.0));
        let ref_resp = ui.interact(ref_r, egui::Id::NULL.with("ed_aud_tiktok_refresh_btn"), Sense::click());
        if ref_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        paint_refresh_circle_glyph(
            ui.painter(),
            ref_r.center(),
            if ref_resp.hovered() {
                Color32::WHITE
            } else {
                Color32::from_rgb(0xBC, 0xBC, 0xC6)
            },
        );
        if ref_resp.clicked() {
            ast.tiktok_refresh_count += 1;
            ui_state.show_toast("TikTok sounds refreshed", now);
        }
    } else {
        flt_anchor = Some(paint_commercial_filter_button_with_flag(
            ui,
            right_x,
            top_y,
            ast.commercial_only,
            &mut ast.filter_popup_open,
            "ed_aud_fav_filter_btn",
        ));
    }

    let body_r = Rect::from_min_max(
        Pos2::new(left_x, (top_y + 34.0).round()),
        Pos2::new(right_x, (content_rect.max.y - 6.0).max(top_y + 90.0)),
    );

    match ast.fav_tab {
        AudioFavoritesSubTab::Music => {
            let items: Vec<&'static AudioLibraryTrackSpec> = MUSIC_TRACK_CATALOG
                .iter()
                .filter(|t| {
                    state.is_audio_music_favorite(t.id)
                        && (!ast.commercial_only || t.commercial_free)
                })
                .collect();
            if items.is_empty() {
                if paint_favorites_empty_with_cta(
                    ui,
                    body_r,
                    cleartype_text,
                    panel_bg,
                    "Go to Music",
                    "ed_aud_fav_go_music",
                ) {
                    state.select_audio_child(AudioTreeGroup::Music, AudioTreeChild::MusicVlog);
                }
            } else {
                paint_audio_track_rows(
                    ui,
                    body_r,
                    &items,
                    state,
                    ui_state,
                    editor_icons,
                    cleartype_text,
                    panel_bg,
                    uv,
                    now,
                    &mut ast.fav_scroll_y,
                    ast.preview_playing_id.as_deref(),
                    "ed_aud_fav_mus_row",
                );
            }
        }
        AudioFavoritesSubTab::SoundEffects => {
            let items: Vec<&'static AudioLibraryTrackSpec> = SOUND_EFFECT_CATALOG
                .iter()
                .filter(|t| {
                    state.is_audio_sfx_favorite(t.id)
                        && (!ast.commercial_only || t.commercial_free)
                })
                .collect();
            if items.is_empty() {
                if paint_favorites_empty_with_cta(
                    ui,
                    body_r,
                    cleartype_text,
                    panel_bg,
                    "Go to Sound effects",
                    "ed_aud_fav_go_sfx",
                ) {
                    state.select_audio_child(
                        AudioTreeGroup::SoundEffects,
                        AudioTreeChild::SfxTrending,
                    );
                }
            } else {
                paint_audio_track_rows(
                    ui,
                    body_r,
                    &items,
                    state,
                    ui_state,
                    editor_icons,
                    cleartype_text,
                    panel_bg,
                    uv,
                    now,
                    &mut ast.fav_scroll_y,
                    ast.preview_playing_id.as_deref(),
                    "ed_aud_fav_sfx_row",
                );
            }
        }
        AudioFavoritesSubTab::TikTokSounds => {
            paint_tiktok_link_account_card(ui, body_r, ui_state, cleartype_text, now);
        }
    }

    if ast.filter_popup_open {
        if let Some(anchor) = flt_anchor {
            paint_commercial_filter_popup(
                ui.ctx(),
                anchor,
                &mut ast.commercial_only,
                &mut ast.filter_popup_open,
                cleartype_text,
                "ed_aud_fav_filter_popup",
            );
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(st_id, ast));
}

fn paint_tiktok_link_account_card(
    ui: &mut egui::Ui,
    body_r: Rect,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
    now: f64,
) {
    let card_r = Rect::from_min_size(body_r.min, Vec2::new(body_r.width(), 92.0));
    let card_bg = Color32::from_rgb(0x2B, 0x2B, 0x2F);
    ui.painter().rect_filled(card_r, CornerRadius::same(8), card_bg);

    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(card_r.min.x + 14.0, card_r.min.y + 28.0),
        "TikTok sounds",
        13.0,
        CtWeight::SemiBold,
        Color32::WHITE,
        card_bg,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(card_r.min.x + 14.0, card_r.min.y + 50.0),
        "Sign in to view your favorite TikTok",
        10.5,
        CtWeight::Regular,
        Color32::from_rgb(0x9C, 0x9C, 0xA6),
        card_bg,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(card_r.min.x + 14.0, card_r.min.y + 65.0),
        "sounds.",
        10.5,
        CtWeight::Regular,
        Color32::from_rgb(0x9C, 0x9C, 0xA6),
        card_bg,
    );

    let btn_r = Rect::from_min_size(
        Pos2::new((card_r.max.x - 102.0).round(), (card_r.center().y - 14.0).round()),
        Vec2::new(88.0, 28.0),
    );
    let btn_resp = ui.interact(btn_r, egui::Id::NULL.with("ed_aud_tiktok_link_btn"), Sense::click());
    if btn_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let btn_bg = if btn_resp.hovered() {
        Color32::from_rgb(0x4A, 0x4A, 0x52)
    } else {
        Color32::from_rgb(0x3B, 0x3B, 0x40)
    };
    ui.painter().rect_filled(btn_r, CornerRadius::same(6), btn_bg);
    cleartype_text.paint_center_w(
        ui,
        btn_r.center(),
        "Link account",
        11.0,
        CtWeight::Medium,
        Color32::WHITE,
        btn_bg,
    );
    if btn_resp.clicked() {
        ui_state.show_toast("Sign in to link your TikTok account", now);
    }
}

/// Shared track row painter used across `Audio > Yours > Favorites`, `Audio > Music`,
/// and `Audio > Sound effects` (`f_003.png`).
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_audio_track_rows(
    ui: &mut egui::Ui,
    body_r: Rect,
    items: &[&'static AudioLibraryTrackSpec],
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
    scroll_y: &mut f32,
    playing_id: Option<&str>,
    id_salt: &'static str,
) {
    let row_h = 54.0_f32;
    let row_pitch = 58.0_f32;
    let total_h = (items.len() as f32) * row_pitch + 6.0;
    update_grid_scroll(ui, body_r, total_h, scroll_y);

    let mut toggle_fav: Option<&'static AudioLibraryTrackSpec> = None;
    let mut audition_spec: Option<&'static AudioLibraryTrackSpec> = None;
    let mut insert_spec: Option<&'static AudioLibraryTrackSpec> = None;

    ui.scope_builder(egui::UiBuilder::new().max_rect(body_r), |ui| {
        ui.set_clip_rect(body_r);
        let mut ry = (body_r.min.y - *scroll_y).round();
        let row_w = body_r.width().max(120.0);

        for (idx, &spec) in items.iter().enumerate() {
            let rr = Rect::from_min_size(Pos2::new(body_r.min.x, ry), Vec2::new(row_w, row_h));
            let star_r = Rect::from_min_size(
                Pos2::new((rr.max.x - 54.0).round(), (rr.center().y - 11.0).round()),
                Vec2::splat(22.0),
            );
            let act_r = Rect::from_min_size(
                Pos2::new((rr.max.x - 28.0).round(), (rr.center().y - 11.0).round()),
                Vec2::splat(22.0),
            );
            let row_resp = ui.interact(
                rr.intersect(body_r),
                egui::Id::NULL.with((id_salt, "row", idx)),
                Sense::click(),
            );
            let star_resp = ui.interact(
                star_r.intersect(body_r),
                egui::Id::NULL.with((id_salt, "star", idx)),
                Sense::click(),
            );
            let act_resp = ui.interact(
                act_r.intersect(body_r),
                egui::Id::NULL.with((id_salt, "act", idx)),
                Sense::click(),
            );
            let is_playing = playing_id == Some(spec.id);
            let hovered = row_resp.hovered() || star_resp.hovered() || act_resp.hovered();
            if hovered {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let rbg = if is_playing {
                Color32::from_rgb(0x2A, 0x33, 0x38)
            } else if hovered {
                Color32::from_rgb(0x2F, 0x2F, 0x34)
            } else {
                Color32::from_rgb(0x25, 0x25, 0x29)
            };
            ui.painter().rect_filled(rr, CornerRadius::same(6), rbg);

            // Album artwork / SFX tile (`40×40`).
            let art_r = Rect::from_min_size(Pos2::new(rr.min.x + 7.0, rr.min.y + 7.0), Vec2::splat(40.0));
            let [ar, ag, ab] = spec.art_rgb;
            let [cr, cg, cb] = spec.accent_rgb;
            let art_col = Color32::from_rgb(ar, ag, ab);
            let acc_col = Color32::from_rgb(cr, cg, cb);
            ui.painter().rect_filled(art_r, CornerRadius::same(5), art_col);
            match spec.kind {
                AudioLibraryKind::Music => {
                    ui.painter().rect_filled(
                        Rect::from_min_max(
                            Pos2::new(art_r.min.x, art_r.center().y + 4.0),
                            art_r.max,
                        ),
                        CornerRadius::same(3),
                        Color32::from_rgba_unmultiplied(cr, cg, cb, 145),
                    );
                }
                AudioLibraryKind::SoundEffect => {
                    ui.painter().text(
                        art_r.center(),
                        Align2::CENTER_CENTER,
                        "♪",
                        FontId::new(16.0, FontFamily::Proportional),
                        acc_col,
                    );
                }
            }
            if is_playing {
                paint_audition_equalizer(ui.painter(), art_r, now, rgb(EditorPalette::BRAND_CYAN));
            }
            if spec.pro {
                ui.painter().image(
                    editor_icons.proj_vip_diamond.id(),
                    Rect::from_min_size(art_r.min + Vec2::splat(2.0), Vec2::splat(11.0)),
                    uv,
                    Color32::WHITE,
                );
            }

            let text_x = art_r.max.x + 10.0;
            let max_txt_w = (star_r.min.x - text_x - 6.0).max(40.0);
            let title_col = if is_playing {
                rgb(EditorPalette::BRAND_CYAN)
            } else {
                Color32::WHITE
            };
            let t_disp = fit_label_ellipsis(
                ui,
                cleartype_text,
                spec.title,
                11.5,
                CtWeight::Medium,
                title_col,
                rbg,
                max_txt_w,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(text_x, rr.min.y + 18.0),
                &t_disp,
                11.5,
                CtWeight::Medium,
                title_col,
                rbg,
            );
            let sub = format!("{} · {}", spec.artist, spec.duration_label);
            let s_disp = fit_label_ellipsis(
                ui,
                cleartype_text,
                &sub,
                10.0,
                CtWeight::Regular,
                Color32::from_rgb(0x92, 0x92, 0x9C),
                rbg,
                max_txt_w,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(text_x, rr.min.y + 36.0),
                &s_disp,
                10.0,
                CtWeight::Regular,
                Color32::from_rgb(0x92, 0x92, 0x9C),
                rbg,
            );

            let is_fav = match spec.kind {
                AudioLibraryKind::Music => state.is_audio_music_favorite(spec.id),
                AudioLibraryKind::SoundEffect => state.is_audio_sfx_favorite(spec.id),
            };
            let star_bg = if star_resp.hovered() {
                Color32::from_rgb(0x3A, 0x3A, 0x42)
            } else {
                Color32::from_rgb(0x2F, 0x2F, 0x35)
            };
            ui.painter().circle_filled(star_r.center(), 10.0, star_bg);
            paint_star_glyph(
                ui.painter(),
                star_r.center(),
                5.5,
                if is_fav {
                    Color32::from_rgb(0xFF, 0xC8, 0x3D)
                } else {
                    Color32::from_rgb(0xB8, 0xB8, 0xC4)
                },
                is_fav,
            );

            let downloaded = state.is_audio_downloaded(spec.id);
            if downloaded || hovered {
                let bcol = if act_resp.hovered() {
                    rgb(EditorPalette::BRAND_CYAN_HOVER)
                } else {
                    rgb(EditorPalette::BRAND_CYAN)
                };
                ui.painter().circle_filled(act_r.center(), 9.5, bcol);
                ui.painter()
                    .image(editor_icons.media_card_add.id(), act_r, uv, Color32::WHITE);
            } else {
                // Download tray outline `[⬇]` matching `f_003.png`.
                let dc = act_r.center();
                let dst = Stroke::new(1.4, Color32::from_rgb(0xB8, 0xB8, 0xC4));
                ui.painter().circle_stroke(dc, 9.0, dst);
                ui.painter().line_segment(
                    [Pos2::new(dc.x, dc.y - 4.0), Pos2::new(dc.x, dc.y + 3.0)],
                    dst,
                );
                ui.painter().line_segment(
                    [Pos2::new(dc.x - 3.0, dc.y + 0.5), Pos2::new(dc.x, dc.y + 3.5)],
                    dst,
                );
                ui.painter().line_segment(
                    [Pos2::new(dc.x + 3.0, dc.y + 0.5), Pos2::new(dc.x, dc.y + 3.5)],
                    dst,
                );
            }

            if star_resp.clicked() {
                toggle_fav = Some(spec);
            } else if act_resp.clicked() || row_resp.double_clicked() {
                insert_spec = Some(spec);
            } else if row_resp.clicked() {
                audition_spec = Some(spec);
            }

            ry += row_pitch;
        }
    });

    let _ = panel_bg;
    if let Some(spec) = toggle_fav {
        match spec.kind {
            AudioLibraryKind::Music => {
                state.toggle_favorite_audio_music(spec.id);
            }
            AudioLibraryKind::SoundEffect => {
                state.toggle_favorite_audio_sfx(spec.id);
            }
        }
    } else if let Some(spec) = audition_spec {
        toggle_catalog_track_audition(ui.ctx(), spec);
    } else if let Some(spec) = insert_spec {
        state.mark_audio_downloaded(spec.id);
        if let Some((path, dur)) = ensure_catalog_audio_wav(spec) {
            let fname = format!("{}.wav", spec.title);
            add_audio_file_to_timeline_track(
                state,
                ui_state,
                path,
                fname,
                dur,
                spec.title,
                now,
            );
        }
    }
}

fn show_audio_brand_music_panel(
    ui: &mut egui::Ui,
    content_rect: Rect,
    state: &EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    now: f64,
) {
    let st_id = audio_library_ui_state_id();
    let mut ast = ui
        .ctx()
        .data(|d| d.get_temp::<AudioLibraryUiState>(st_id))
        .unwrap_or_default();

    paint_brand_empty_space_panel(
        ui,
        content_rect,
        &state.brand_space_name,
        ui_state,
        cleartype_text,
        panel_bg,
        &mut ast.brand_music_refresh_count,
        &mut ast.no_access_modal_open,
        "Brand music synced",
        "ed_aud_brand_music",
        now,
    );

    ui.ctx().data_mut(|d| d.insert_temp(st_id, ast));
}

fn synthesize_seed_audio_wav(
    entry_idx: u64,
    prompt: &str,
    model: SeedAudioModel,
) -> Option<(String, f64)> {
    let wav_path = audio_cache_dir().join(format!("seed_audio_{entry_idx}.wav"));
    let dur = match model {
        SeedAudioModel::SeedAudio1_0 => 4.5,
        SeedAudioModel::SeedAudio1_5 => 6.0,
    };
    let sr = 44_100u32;
    let total = (dur * f64::from(sr)).round() as usize;
    let lower = prompt.to_ascii_lowercase();
    let f0: f32 = if lower.contains("subway") || lower.contains("tense") || lower.contains("dark") {
        110.0
    } else if lower.contains("guitar") || lower.contains("morning") || lower.contains("warm") {
        261.63
    } else {
        196.0
    };
    let third = if lower.contains("tense") || lower.contains("dark") {
        f0 * 1.189
    } else {
        f0 * 1.25
    };
    let mut samples = Vec::with_capacity(total);
    for i in 0..total {
        let t = (i as f32) / (sr as f32);
        let fade_in = (t / 0.08).min(1.0);
        let fade_out = (((dur as f32) - t) / 0.12).clamp(0.0, 1.0);
        let mod_lfo = 0.72 + 0.28 * (std::f32::consts::TAU * 1.5 * t).sin();
        let sig = ((std::f32::consts::TAU * f0 * t).sin() * 0.42
            + (std::f32::consts::TAU * third * t).sin() * 0.28
            + (std::f32::consts::TAU * (f0 * 1.5) * t).sin() * 0.22)
            * mod_lfo;
        let amp = (sig * fade_in * fade_out * 11_000.0).clamp(-32_000.0, 32_000.0) as i16;
        samples.push(amp);
    }
    if write_pcm16_mono_wav(&wav_path, sr, &samples) {
        Some((wav_path.to_string_lossy().replace('\\', "/"), dur))
    } else {
        None
    }
}

fn paint_seed_model_equalizer_badge(painter: &egui::Painter, rect: Rect) {
    painter.rect_filled(rect, CornerRadius::same(6), Color32::from_rgb(0x18, 0x26, 0x32));
    let cyan = rgb(EditorPalette::BRAND_CYAN);
    let heights = [9.0_f32, 16.0, 12.0, 7.0];
    let total_w = 4.0 * 3.0 + 3.0 * 2.0;
    let start_x = rect.center().x - total_w * 0.5;
    let bot_y = rect.center().y + 8.0;
    for (i, &h) in heights.iter().enumerate() {
        let bx = start_x + (i as f32) * 5.0;
        painter.rect_filled(
            Rect::from_min_size(Pos2::new(bx, bot_y - h), Vec2::new(3.0, h)),
            CornerRadius::same(1),
            cyan,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn show_audio_seed_generator_panel(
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
    let pad_x = 12.0;
    let left_x = (content_rect.min.x + pad_x).round();
    let right_x = (content_rect.max.x - pad_x).round();
    let inner_w = (right_x - left_x).max(120.0);
    let top_y = (content_rect.min.y + 10.0).round();

    let st_id = audio_library_ui_state_id();
    let mut ast = ui
        .ctx()
        .data(|d| d.get_temp::<AudioLibraryUiState>(st_id))
        .unwrap_or_default();

    // Segmented `Generate | History` bar (`f_020.png`).
    let seg_r = Rect::from_min_size(Pos2::new(left_x, top_y), Vec2::new(inner_w, 28.0));
    ui.painter()
        .rect_filled(seg_r, CornerRadius::same(6), Color32::from_rgb(0x21, 0x21, 0x25));
    let half_w = (inner_w * 0.5).floor();
    for (idx, (tab, label, id_salt)) in [
        (SeedAudioSubTab::Generate, "Generate", "ed_aud_seed_tab_gen"),
        (SeedAudioSubTab::History, "History", "ed_aud_seed_tab_hist"),
    ]
    .into_iter()
    .enumerate()
    {
        let tr = Rect::from_min_size(
            Pos2::new(left_x + (idx as f32) * half_w + 2.0, top_y + 2.0),
            Vec2::new(half_w - 4.0, 24.0),
        );
        let resp = ui.interact(tr, egui::Id::NULL.with(id_salt), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let active = ast.seed_tab == tab;
        let tbg = if active {
            Color32::from_rgb(0x36, 0x36, 0x3D)
        } else {
            Color32::from_rgb(0x21, 0x21, 0x25)
        };
        if active {
            ui.painter().rect_filled(tr, CornerRadius::same(5), tbg);
        }
        cleartype_text.paint_center_w(
            ui,
            tr.center(),
            label,
            11.5,
            if active { CtWeight::SemiBold } else { CtWeight::Regular },
            if active { Color32::WHITE } else { Color32::from_rgb(0xA4, 0xA4, 0xB0) },
            tbg,
        );
        if resp.clicked() {
            ast.seed_tab = tab;
            ast.seed_model_menu_open = false;
        }
    }

    let body_top = (top_y + 38.0).round();
    match ast.seed_tab {
        SeedAudioSubTab::Generate => {
            paint_seed_generate_body(
                ui,
                Rect::from_min_max(
                    Pos2::new(left_x, body_top),
                    Pos2::new(right_x, content_rect.max.y),
                ),
                &mut ast,
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                panel_bg,
                uv,
                now,
            );
        }
        SeedAudioSubTab::History => {
            paint_seed_history_body(
                ui,
                Rect::from_min_max(
                    Pos2::new(left_x, body_top),
                    Pos2::new(right_x, content_rect.max.y - 6.0),
                ),
                &mut ast,
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                panel_bg,
                uv,
                now,
            );
        }
    }

    ui.ctx().data_mut(|d| d.insert_temp(st_id, ast));
}

#[allow(clippy::too_many_arguments)]
fn paint_seed_generate_body(
    ui: &mut egui::Ui,
    area_r: Rect,
    ast: &mut AudioLibraryUiState,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
) {
    let footer_h = 44.0_f32;
    let form_r = Rect::from_min_max(
        area_r.min,
        Pos2::new(area_r.max.x, (area_r.max.y - footer_h).max(area_r.min.y + 60.0)),
    );
    let footer_r = Rect::from_min_max(
        Pos2::new(area_r.min.x, form_r.max.y),
        area_r.max,
    );

    let form_total_h = 260.0_f32;
    update_grid_scroll(ui, form_r, form_total_h, &mut ast.seed_form_scroll_y);

    let mut model_trigger_r = Rect::NOTHING;
    ui.scope_builder(egui::UiBuilder::new().max_rect(form_r), |ui| {
        ui.set_clip_rect(form_r);
        let left_x = form_r.min.x;
        let right_x = form_r.max.x;
        let inner_w = form_r.width().max(120.0);
        let mut y = (form_r.min.y - ast.seed_form_scroll_y).round();

        // `Prompt` + `Showcase`.
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(left_x, y + 10.0),
            "Prompt",
            11.5,
            CtWeight::SemiBold,
            Color32::WHITE,
            panel_bg,
        );
        let show_r = Rect::from_min_size(Pos2::new((right_x - 76.0).round(), y), Vec2::new(76.0, 20.0));
        let show_resp = ui.interact(
            show_r.intersect(form_r),
            egui::Id::NULL.with("ed_aud_seed_showcase_btn"),
            Sense::click(),
        );
        if show_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let show_col = if show_resp.hovered() {
            rgb(EditorPalette::BRAND_CYAN)
        } else {
            Color32::from_rgb(0xB8, 0xB8, 0xC4)
        };
        let show_w = cleartype_text.measure_width(ui, "⊞ Showcase", 11.0, CtWeight::Regular, show_col, panel_bg);
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new((show_r.max.x - show_w).round(), show_r.center().y),
            "⊞ Showcase",
            11.0,
            CtWeight::Regular,
            show_col,
            panel_bg,
        );
        if show_resp.clicked() && !SEED_AUDIO_SHOWCASE_PROMPTS.is_empty() {
            let idx = ast.seed_showcase_idx % SEED_AUDIO_SHOWCASE_PROMPTS.len();
            ast.seed_prompt = SEED_AUDIO_SHOWCASE_PROMPTS[idx].to_owned();
            ast.seed_showcase_idx = ast.seed_showcase_idx.wrapping_add(1);
        }
        y += 26.0;

        // Multiline Prompt textarea (`f_020.png`).
        let box_r = Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(inner_w, 102.0));
        let box_bg = Color32::from_rgb(0x25, 0x25, 0x29);
        ui.painter().rect(
            box_r,
            CornerRadius::same(6),
            box_bg,
            Stroke::new(1.0, Color32::from_rgb(0x36, 0x36, 0x3A)),
            StrokeKind::Inside,
        );
        if ast.seed_prompt.is_empty() {
            let hint_col = Color32::from_rgb(0x74, 0x76, 0x7C);
            for (li, line) in [
                "Describe the ambient sound, music, character's tone,",
                "dialogue, and more.",
                "Example: Empty subway platform at night, tense synth",
            ]
            .into_iter()
            .enumerate()
            {
                let line_disp = fit_label_ellipsis(
                    ui,
                    cleartype_text,
                    line,
                    10.5,
                    CtWeight::Regular,
                    hint_col,
                    box_bg,
                    (inner_w - 20.0).max(40.0),
                );
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(box_r.min.x + 10.0, box_r.min.y + 16.0 + (li as f32) * 16.0),
                    &line_disp,
                    10.5,
                    CtWeight::Regular,
                    hint_col,
                    box_bg,
                );
            }
        }
        let edit_r = box_r.shrink(8.0);
        ui.scope_builder(egui::UiBuilder::new().max_rect(edit_r), |ui| {
            let mut visuals = ui.style().visuals.clone();
            visuals.extreme_bg_color = Color32::TRANSPARENT;
            visuals.selection.stroke = Stroke::NONE;
            *ui.visuals_mut() = visuals;
            ui.add_sized(
                edit_r.size(),
                egui::TextEdit::multiline(&mut ast.seed_prompt)
                    .id_salt("ed_aud_seed_prompt_input")
                    .font(FontId::new(11.0, FontFamily::Proportional))
                    .text_color(Color32::WHITE)
                    .frame(egui::Frame::NONE),
            );
        });
        y += 114.0;

        // `Model` selector (`f_021.png` / `f_022.png`).
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(left_x, y + 10.0),
            "Model",
            11.5,
            CtWeight::SemiBold,
            Color32::WHITE,
            panel_bg,
        );
        y += 24.0;
        let mod_r = Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(inner_w, 54.0));
        model_trigger_r = mod_r;
        let mod_resp = ui.interact(
            mod_r.intersect(form_r),
            egui::Id::NULL.with("ed_aud_seed_model_btn"),
            Sense::click(),
        );
        if mod_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let mod_bg = if mod_resp.hovered() || ast.seed_model_menu_open {
            Color32::from_rgb(0x32, 0x32, 0x37)
        } else {
            Color32::from_rgb(0x2A, 0x2A, 0x2E)
        };
        ui.painter().rect_filled(mod_r, CornerRadius::same(6), mod_bg);
        paint_seed_model_equalizer_badge(
            ui.painter(),
            Rect::from_min_size(Pos2::new(mod_r.min.x + 10.0, mod_r.min.y + 10.0), Vec2::splat(34.0)),
        );
        let title_x = mod_r.min.x + 54.0;
        let m_lbl = ast.seed_model.label();
        let mw = cleartype_text.measure_width(ui, m_lbl, 11.5, CtWeight::SemiBold, Color32::WHITE, mod_bg);
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(title_x, mod_r.min.y + 18.0),
            m_lbl,
            11.5,
            CtWeight::SemiBold,
            Color32::WHITE,
            mod_bg,
        );
        ui.painter().image(
            editor_icons.proj_vip_diamond.id(),
            Rect::from_min_size(
                Pos2::new((title_x + mw + 6.0).round(), (mod_r.min.y + 12.0).round()),
                Vec2::splat(11.0),
            ),
            uv,
            Color32::WHITE,
        );
        let desc_disp = fit_label_ellipsis(
            ui,
            cleartype_text,
            ast.seed_model.description(),
            10.0,
            CtWeight::Regular,
            Color32::from_rgb(0x98, 0x98, 0xA4),
            mod_bg,
            (mod_r.max.x - title_x - 24.0).max(40.0),
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(title_x, mod_r.min.y + 36.0),
            &desc_disp,
            10.0,
            CtWeight::Regular,
            Color32::from_rgb(0x98, 0x98, 0xA4),
            mod_bg,
        );
        paint_drawer_chevron(
            ui.painter(),
            Pos2::new(mod_r.max.x - 14.0, mod_r.center().y),
            ast.seed_model_menu_open,
            Color32::from_rgb(0xB8, 0xB8, 0xC4),
        );
        if mod_resp.clicked() {
            ast.seed_model_menu_open = !ast.seed_model_menu_open;
        }
        y += 66.0;

        // `Reference video` switch row (`f_021.png`).
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(left_x, y + 12.0),
            "Reference video ⓘ",
            11.5,
            CtWeight::Regular,
            Color32::from_rgb(0xE0, 0xE0, 0xE8),
            panel_bg,
        );
        let sw_r = Rect::from_min_size(Pos2::new((right_x - 36.0).round(), y + 3.0), Vec2::new(36.0, 18.0));
        if sw_r.intersect(form_r).is_positive()
            && paint_cyan_switch(ui, sw_r, "ed_aud_seed_ref_video_sw", ast.seed_reference_video)
        {
            ast.seed_reference_video = !ast.seed_reference_video;
        }
    });

    // Bottom sticky footer: `Credit cost` + `✦ Generate` (`f_020.png`).
    ui.painter().line_segment(
        [Pos2::new(footer_r.min.x, footer_r.min.y), Pos2::new(footer_r.max.x, footer_r.min.y)],
        Stroke::new(1.0, Color32::from_rgb(0x2E, 0x2E, 0x32)),
    );
    let gen_r = Rect::from_min_size(
        Pos2::new((footer_r.max.x - 94.0).round(), (footer_r.center().y - 14.0).round()),
        Vec2::new(94.0, 28.0),
    );
    let cost_lbl = format!("Credit cost: {}", ast.seed_model.credit_cost());
    let cost_col = Color32::from_rgb(0x9C, 0x9C, 0xA6);
    let cost_w = cleartype_text.measure_width(ui, &cost_lbl, 10.5, CtWeight::Regular, cost_col, panel_bg);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new((gen_r.min.x - 10.0 - cost_w).round(), footer_r.center().y),
        &cost_lbl,
        10.5,
        CtWeight::Regular,
        cost_col,
        panel_bg,
    );
    let has_prompt = !ast.seed_prompt.trim().is_empty();
    let gen_resp = ui.interact(gen_r, egui::Id::NULL.with("ed_aud_seed_generate_btn"), Sense::click());
    if gen_resp.hovered() && has_prompt {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let gen_bg = if !has_prompt {
        Color32::from_rgb(0x24, 0x52, 0x56)
    } else if gen_resp.hovered() {
        rgb(EditorPalette::BRAND_CYAN_HOVER)
    } else {
        rgb(EditorPalette::BRAND_CYAN)
    };
    let gen_fg = if has_prompt {
        Color32::from_rgb(0x0B, 0x16, 0x18)
    } else {
        Color32::from_rgb(0x6D, 0x92, 0x96)
    };
    ui.painter().rect_filled(gen_r, CornerRadius::same(6), gen_bg);
    cleartype_text.paint_center_w(
        ui,
        gen_r.center(),
        "✦ Generate",
        11.5,
        CtWeight::SemiBold,
        gen_fg,
        gen_bg,
    );
    if gen_resp.clicked() {
        if !has_prompt {
            ui_state.show_toast("Enter a prompt to generate audio", now);
        } else {
            let prompt = ast.seed_prompt.trim().to_owned();
            let short_title = if prompt.chars().count() > 28 {
                let s: String = prompt.chars().take(25).collect();
                format!("{s}...")
            } else {
                prompt.clone()
            };
            let idx = state.next_generated_audio_id;
            if let Some((wav_path, dur)) = synthesize_seed_audio_wav(idx, &prompt, ast.seed_model) {
                let ts = media_import::local_time_hms();
                let cost = ast.seed_model.credit_cost();
                state.credits_balance = state.credits_balance.saturating_sub(cost);
                state.add_generated_audio_entry(
                    prompt,
                    short_title.clone(),
                    ast.seed_model,
                    ast.seed_reference_video,
                    dur,
                    wav_path.clone(),
                    ts,
                );
                add_audio_file_to_timeline_track(
                    state,
                    ui_state,
                    wav_path,
                    format!("{short_title}.wav"),
                    dur,
                    &short_title,
                    now,
                );
            }
        }
    }

    if ast.seed_model_menu_open && model_trigger_r.is_positive() {
        let pop_w = model_trigger_r.width().max(240.0);
        let pop_h = 124.0_f32;
        let pop_r = Rect::from_min_size(
            Pos2::new(model_trigger_r.min.x, model_trigger_r.max.y + 4.0),
            Vec2::new(pop_w, pop_h),
        );
        let pop_bg = Color32::from_rgb(0x28, 0x28, 0x2D);
        let cyan = rgb(EditorPalette::BRAND_CYAN);
        egui::Area::new(egui::Id::NULL.with("ed_aud_seed_model_popup"))
            .order(egui::Order::Foreground)
            .fixed_pos(pop_r.min)
            .show(ui.ctx(), |ui| {
                ui.painter().rect(
                    pop_r,
                    CornerRadius::same(8),
                    pop_bg,
                    Stroke::new(1.0, Color32::from_rgb(0x3C, 0x3C, 0x42)),
                    StrokeKind::Inside,
                );
                for (midx, &model) in SeedAudioModel::ALL.iter().enumerate() {
                    let row_r = Rect::from_min_size(
                        Pos2::new(pop_r.min.x + 6.0, pop_r.min.y + 6.0 + (midx as f32) * 56.0),
                        Vec2::new(pop_w - 12.0, 52.0),
                    );
                    let resp = ui.interact(
                        row_r,
                        egui::Id::NULL.with(("ed_aud_seed_model_opt", midx)),
                        Sense::click(),
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let selected = ast.seed_model == model;
                    let rbg = if resp.hovered() {
                        Color32::from_rgb(0x34, 0x34, 0x3B)
                    } else {
                        pop_bg
                    };
                    if resp.hovered() {
                        ui.painter().rect_filled(row_r, CornerRadius::same(6), rbg);
                    }
                    if selected {
                        let cx = row_r.min.x + 12.0;
                        let cy = row_r.center().y;
                        ui.painter().line_segment(
                            [Pos2::new(cx - 3.0, cy), Pos2::new(cx - 0.5, cy + 3.0)],
                            Stroke::new(1.6, cyan),
                        );
                        ui.painter().line_segment(
                            [Pos2::new(cx - 0.5, cy + 3.0), Pos2::new(cx + 4.0, cy - 3.0)],
                            Stroke::new(1.6, cyan),
                        );
                    }
                    paint_seed_model_equalizer_badge(
                        ui.painter(),
                        Rect::from_min_size(
                            Pos2::new(row_r.min.x + 24.0, row_r.min.y + 10.0),
                            Vec2::splat(32.0),
                        ),
                    );
                    let tx = row_r.min.x + 64.0;
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(tx, row_r.min.y + 16.0),
                        model.label(),
                        11.0,
                        if selected { CtWeight::SemiBold } else { CtWeight::Medium },
                        if selected { cyan } else { Color32::WHITE },
                        rbg,
                    );
                    let d_disp = fit_label_ellipsis(
                        ui,
                        cleartype_text,
                        model.description(),
                        9.5,
                        CtWeight::Regular,
                        Color32::from_rgb(0x98, 0x98, 0xA4),
                        rbg,
                        (row_r.max.x - tx - 8.0).max(40.0),
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(tx, row_r.min.y + 34.0),
                        &d_disp,
                        9.5,
                        CtWeight::Regular,
                        Color32::from_rgb(0x98, 0x98, 0xA4),
                        rbg,
                    );
                    if resp.clicked() {
                        ast.seed_model = model;
                        ast.seed_model_menu_open = false;
                    }
                }
            });
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_seed_history_body(
    ui: &mut egui::Ui,
    body_r: Rect,
    ast: &mut AudioLibraryUiState,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
) {
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(body_r.min.x, body_r.min.y + 10.0),
        "Generated in the last 30 days",
        11.0,
        CtWeight::Regular,
        Color32::from_rgb(0xB8, 0xB8, 0xC4),
        panel_bg,
    );
    let ref_r = Rect::from_min_size(
        Pos2::new((body_r.max.x - 20.0).round(), body_r.min.y),
        Vec2::splat(20.0),
    );
    let ref_resp = ui.interact(ref_r, egui::Id::NULL.with("ed_aud_seed_hist_refresh"), Sense::click());
    if ref_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    paint_refresh_circle_glyph(
        ui.painter(),
        ref_r.center(),
        if ref_resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xBC, 0xBC, 0xC6)
        },
    );
    if ref_resp.clicked() {
        ast.seed_history_refresh_count += 1;
        ui_state.show_toast("History refreshed", now);
    }

    let list_r = Rect::from_min_max(
        Pos2::new(body_r.min.x, body_r.min.y + 28.0),
        body_r.max,
    );
    let entries = state.generated_audio_history.clone();
    if entries.is_empty() {
        cleartype_text.paint_center_w(
            ui,
            list_r.center(),
            "Your generated audio will appear here",
            11.0,
            CtWeight::Regular,
            Color32::from_rgb(0x78, 0x78, 0x82),
            panel_bg,
        );
        return;
    }

    let row_pitch = 56.0_f32;
    let total_h = (entries.len() as f32) * row_pitch + 6.0;
    update_grid_scroll(ui, list_r, total_h, &mut ast.seed_history_scroll_y);

    let mut add_entry: Option<(String, String, f64)> = None;
    let mut del_id: Option<String> = None;
    ui.scope_builder(egui::UiBuilder::new().max_rect(list_r), |ui| {
        ui.set_clip_rect(list_r);
        let mut ry = (list_r.min.y - ast.seed_history_scroll_y).round();
        let rw = list_r.width().max(120.0);
        for (idx, entry) in entries.iter().enumerate() {
            let rr = Rect::from_min_size(Pos2::new(list_r.min.x, ry), Vec2::new(rw, 50.0));
            let del_r = Rect::from_min_size(
                Pos2::new((rr.max.x - 24.0).round(), (rr.center().y - 10.0).round()),
                Vec2::splat(20.0),
            );
            let add_r = Rect::from_min_size(
                Pos2::new((del_r.min.x - 26.0).round(), (rr.center().y - 10.0).round()),
                Vec2::splat(20.0),
            );
            let row_resp = ui.interact(
                rr.intersect(list_r),
                egui::Id::NULL.with(("ed_aud_seed_hist_row", idx)),
                Sense::click(),
            );
            let add_resp = ui.interact(
                add_r.intersect(list_r),
                egui::Id::NULL.with(("ed_aud_seed_hist_add", idx)),
                Sense::click(),
            );
            let del_resp = ui.interact(
                del_r.intersect(list_r),
                egui::Id::NULL.with(("ed_aud_seed_hist_del", idx)),
                Sense::click(),
            );
            let hovered = row_resp.hovered() || add_resp.hovered() || del_resp.hovered();
            if hovered {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let rbg = if hovered {
                Color32::from_rgb(0x2F, 0x2F, 0x35)
            } else {
                Color32::from_rgb(0x25, 0x25, 0x2A)
            };
            ui.painter().rect_filled(rr, CornerRadius::same(6), rbg);
            paint_seed_model_equalizer_badge(
                ui.painter(),
                Rect::from_min_size(Pos2::new(rr.min.x + 8.0, rr.min.y + 8.0), Vec2::splat(34.0)),
            );
            let tx = rr.min.x + 50.0;
            let max_w = (add_r.min.x - tx - 6.0).max(40.0);
            let t_disp = fit_label_ellipsis(
                ui,
                cleartype_text,
                &entry.title,
                11.0,
                CtWeight::Medium,
                Color32::WHITE,
                rbg,
                max_w,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(tx, rr.min.y + 16.0),
                &t_disp,
                11.0,
                CtWeight::Medium,
                Color32::WHITE,
                rbg,
            );
            let sub = format!("{} · {}", entry.model.label(), entry.created_label);
            let s_disp = fit_label_ellipsis(
                ui,
                cleartype_text,
                &sub,
                9.5,
                CtWeight::Regular,
                Color32::from_rgb(0x90, 0x90, 0x9C),
                rbg,
                max_w,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(tx, rr.min.y + 34.0),
                &s_disp,
                9.5,
                CtWeight::Regular,
                Color32::from_rgb(0x90, 0x90, 0x9C),
                rbg,
            );

            let bcol = if add_resp.hovered() {
                rgb(EditorPalette::BRAND_CYAN_HOVER)
            } else {
                rgb(EditorPalette::BRAND_CYAN)
            };
            ui.painter().circle_filled(add_r.center(), 9.0, bcol);
            ui.painter()
                .image(editor_icons.media_card_add.id(), add_r, uv, Color32::WHITE);

            let dc = del_r.center();
            let dst = Stroke::new(
                1.4,
                if del_resp.hovered() { Color32::WHITE } else { Color32::from_rgb(0x94, 0x94, 0xA0) },
            );
            ui.painter()
                .line_segment([Pos2::new(dc.x - 3.5, dc.y - 3.5), Pos2::new(dc.x + 3.5, dc.y + 3.5)], dst);
            ui.painter()
                .line_segment([Pos2::new(dc.x + 3.5, dc.y - 3.5), Pos2::new(dc.x - 3.5, dc.y + 3.5)], dst);

            if add_resp.clicked() || row_resp.double_clicked() {
                add_entry = Some((entry.wav_path.clone(), entry.title.clone(), entry.duration_secs));
            } else if del_resp.clicked() {
                del_id = Some(entry.id.clone());
            }
            ry += row_pitch;
        }
    });

    if let Some((path, title, dur)) = add_entry {
        add_audio_file_to_timeline_track(
            state,
            ui_state,
            path,
            format!("{title}.wav"),
            dur,
            &title,
            now,
        );
    } else if let Some(id) = del_id {
        state.remove_generated_audio_entry(&id);
    }
}

fn show_audio_copyright_panel(
    ui: &mut egui::Ui,
    content_rect: Rect,
    state: &EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    now: f64,
) {
    let st_id = audio_library_ui_state_id();
    let mut ast = ui
        .ctx()
        .data(|d| d.get_temp::<AudioLibraryUiState>(st_id))
        .unwrap_or_default();

    let pad_x = 12.0;
    let left_x = (content_rect.min.x + pad_x).round();
    let right_x = (content_rect.max.x - pad_x).round();
    let card_w = (right_x - left_x).max(120.0);
    let top_y = (content_rect.min.y + 12.0).round();

    let card_r = Rect::from_min_size(Pos2::new(left_x, top_y), Vec2::new(card_w, 112.0));
    let card_bg = Color32::from_rgb(0x2B, 0x2B, 0x2F);
    ui.painter().rect_filled(card_r, CornerRadius::same(8), card_bg);

    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(card_r.min.x + 14.0, card_r.min.y + 24.0),
        "Copyright",
        13.0,
        CtWeight::SemiBold,
        Color32::WHITE,
        card_bg,
    );

    let chk_r = Rect::from_min_size(
        Pos2::new((card_r.max.x - 78.0).round(), (card_r.center().y - 14.0).round()),
        Vec2::new(64.0, 28.0),
    );
    let text_max_w = (chk_r.min.x - (card_r.min.x + 14.0) - 10.0).max(60.0);
    let desc_col = Color32::from_rgb(0x9C, 0x9C, 0xA6);
    for (li, line) in [
        "Before sharing a video to TikTok, check",
        "whether the sounds in it have copyright",
        "issues to prevent it from being muted.",
    ]
    .into_iter()
    .enumerate()
    {
        let disp = fit_label_ellipsis(
            ui,
            cleartype_text,
            line,
            10.5,
            CtWeight::Regular,
            desc_col,
            card_bg,
            text_max_w,
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(card_r.min.x + 14.0, card_r.min.y + 48.0 + (li as f32) * 16.0),
            &disp,
            10.5,
            CtWeight::Regular,
            desc_col,
            card_bg,
        );
    }

    let chk_resp = ui.interact(chk_r, egui::Id::NULL.with("ed_aud_copyright_check_btn"), Sense::click());
    if chk_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let chk_bg = if chk_resp.hovered() {
        Color32::from_rgb(0x4A, 0x4A, 0x52)
    } else {
        Color32::from_rgb(0x3B, 0x3B, 0x40)
    };
    ui.painter().rect_filled(chk_r, CornerRadius::same(6), chk_bg);
    cleartype_text.paint_center_w(
        ui,
        chk_r.center(),
        "Check",
        11.5,
        CtWeight::Medium,
        Color32::WHITE,
        chk_bg,
    );
    if chk_resp.clicked() {
        let outcome = state.check_timeline_audio_copyright();
        let msg = match &outcome {
            AudioCopyrightOutcome::NoSoundOnTimeline => {
                "Couldn't run copyright check for video without sound".to_owned()
            }
            AudioCopyrightOutcome::Passed { checked_clips } => {
                format!("No copyright issues found ({checked_clips} clip(s) checked)")
            }
            AudioCopyrightOutcome::IssuesFound { flagged_titles } => {
                format!("Commercial license required: {}", flagged_titles.join(", "))
            }
        };
        ast.copyright_last_outcome = Some(outcome);
        ui_state.show_toast(msg, now);
    }

    if let Some(outcome) = ast.copyright_last_outcome.clone() {
        let res_top = card_r.max.y + 12.0;
        let (title, sub, accent) = match outcome {
            AudioCopyrightOutcome::NoSoundOnTimeline => (
                "No sound detected on timeline".to_owned(),
                "Couldn't run copyright check for video without sound".to_owned(),
                Color32::from_rgb(0xB8, 0xB8, 0xC4),
            ),
            AudioCopyrightOutcome::Passed { checked_clips } => (
                "Passed copyright check".to_owned(),
                format!("{checked_clips} active audio clip(s) verified safe for TikTok sharing"),
                rgb(EditorPalette::BRAND_CYAN),
            ),
            AudioCopyrightOutcome::IssuesFound { flagged_titles } => (
                "Review flagged audio tracks".to_owned(),
                format!("Commercial license needed: {}", flagged_titles.join(", ")),
                Color32::from_rgb(0xFF, 0xB8, 0x3D),
            ),
        };
        let res_r = Rect::from_min_size(Pos2::new(left_x, res_top), Vec2::new(card_w, 64.0));
        let res_bg = Color32::from_rgb(0x25, 0x25, 0x29);
        ui.painter().rect(
            res_r,
            CornerRadius::same(6),
            res_bg,
            Stroke::new(1.0, Color32::from_rgb(0x34, 0x34, 0x3B)),
            StrokeKind::Inside,
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(res_r.min.x + 12.0, res_r.min.y + 20.0),
            &title,
            11.5,
            CtWeight::SemiBold,
            accent,
            res_bg,
        );
        let s_disp = fit_label_ellipsis(
            ui,
            cleartype_text,
            &sub,
            10.0,
            CtWeight::Regular,
            Color32::from_rgb(0xA4, 0xA4, 0xB0),
            res_bg,
            (res_r.width() - 24.0).max(40.0),
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(res_r.min.x + 12.0, res_r.min.y + 42.0),
            &s_disp,
            10.0,
            CtWeight::Regular,
            Color32::from_rgb(0xA4, 0xA4, 0xB0),
            res_bg,
        );
    }

    let _ = panel_bg;
    ui.ctx().data_mut(|d| d.insert_temp(st_id, ast));
}
