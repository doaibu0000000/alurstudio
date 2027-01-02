//! CapCut Desktop 9.9-matched Editor workspace UI (`MainWindow.qml`, `MainWindowStyleTitleBar.qml`,
//! `NewTabPanel.qml`, `LocalMediaImport2.qml`, `ProjectConfigView.qml`, `MainTimeLine.qml`,
//! `Player.qml`, and `CommonAgentCollapsedBubble.qml`).

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, mpsc};

use capcut_core::APP_NAME;
use capcut_core::editor::{
    AudioInspectorTab, EditorLayoutMetrics, EditorLayoutMode, EditorPalette, ImportedMediaAsset,
    MediaAssetKind, MediaMainTab, MediaTreeChild, MediaTreeGroup, ProjectInspectorTab,
    TextTreeChild, TextTreeGroup, TextTreeSelection, VideoBasicSubTab, VideoInspectorTab,
    VideoTransform,
};
use ::timeline::{
    AudioWaveformSize, EditorWorkspaceState, MainTrackLinkageSettings, TimelineClip,
    TimelineSelectTool, TimelineToolState, TrackHeightMode, VOLUME_DB_MAX, VOLUME_DB_MIN,
    audio_track_index, audio_track_slot, is_audio_track_index, is_overlay_track_index,
};
use capcut_core::header::WindowControlAction;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Pos2, Rect, Sense, Shape,
    Stroke, StrokeKind, Vec2, ViewportCommand,
};

use crate::app::{BRAND_FONT_FAMILY, rgb};
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::editor_icons::EditorIconTextures;
use crate::icons;
use crate::media_import::{self, MediaImportEvent};
use crate::media_playback::{
    self, ScrubCacheManager, SeekFrameWorker, SeekMode, TimelineAudioClipSpec,
    TimelinePlaybackEngine, TimelineVideoClipSpec, VideoPlaybackEngine,
};
use crate::project_inspector;
use crate::svg_icons::SidebarIconTextures;
use crate::video_inspector;


mod adjustment_panel_ui;
mod ai_avatar_panel_ui;
mod ai_avatar_thumbs;
mod audio_extract_worker;
mod audio_library_ui;
mod auto_captions_engine;
pub(crate) mod auto_removal_engine;
pub(crate) mod custom_removal_engine;
mod caption_inspector_ui;
pub(crate) mod color_picker_ui;
pub(crate) mod custom_shape_pen;
mod crop_modal;
mod text_glow_shader;
mod captions_panel_ui;
mod effect_catalog_win;
mod effect_thumbs;
mod effects_panel_ui;
pub(crate) use effects_panel_ui::render_active_effects_inspector_strip;
mod filter_catalog_win;
mod filter_thumbs;
mod filters_panel_ui;
pub(crate) use filters_panel_ui::render_active_filter_inspector_strip;
mod bubble_catalog_win;
mod text_effects_catalog_win;
mod font_catalog;
mod font_preview_wic;
mod font_sync_win;
pub(crate) mod audio_translator_worker;
pub(crate) mod enhance_voice_worker;
pub(crate) mod isolate_voice_worker;
pub(crate) mod reverse_worker;
mod loudness_normalize_worker;
mod marker_ui;
mod onnx_enhance_voice;
pub(crate) mod reduce_noise_worker;
mod thumb_canvas;
mod media_context_menu;
mod media_generate_ui;
mod media_import_timeline_ui;
mod media_library_catalog_win;
mod media_library_ui;
mod media_panel;
mod media_yours_presets_ui;
mod onnx_rvm;
mod onnx_shot_detect;
mod playback;
mod player;
mod preset_style_thumbs;
pub(crate) mod shape_render;
mod split_scenes;
pub(crate) mod sticker_catalog_win;
mod sticker_raster;
pub(crate) use sticker_raster::write_rgba_png;
mod stickers_panel_ui;
mod template_thumbs;
mod templates_panel_ui;
pub(crate) use templates_panel_ui::render_active_template_inspector_strip;
mod text_ai_avatar_ui;
mod text_animation_thumbs;
pub(crate) mod text_animation_ui;
mod text_bubble_ui;
mod text_effects_ui;
mod text_to_speech_ui;
mod text_tracking_ui;
mod text_yours_layout;
mod text_yours_ui;
mod timeline;
mod tts_worker;
mod timeline_context_menu;
mod timeline_context_modals;
mod timeline_context_workers;
mod timeline_layout;
mod timeline_tabs;
mod timeline_toolbar;
mod titlebar;
mod transcript_panel_ui;
mod transcript_worker;
mod transition_catalog_win;
mod transitions_panel_ui;
pub(crate) mod video_basic_render;
pub(crate) mod video_basic_workers;
#[cfg(test)]
mod tests;

use media_context_menu::*;
use media_panel::*;
use playback::*;
use player::*;
use timeline::*;
use timeline_context_menu::*;
use timeline_context_modals::*;
use timeline_context_workers::*;
use timeline_layout::*;
use timeline_toolbar::*;
use titlebar::*;
use video_basic_render::*;
use video_basic_workers::*;
/// Actions returned from the Editor workspace back to `AlurStudioApp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorCommand {
    BackToHome,
    NewProject,
    Quit,
}

// ============================================================================
// CapCut 10.1.0.4336 Per-Project (`draft_id`) Cache Scope Isolation
// ============================================================================
//
// CapCut Desktop `10.1.0.4336` (`VECreator.dll`) isolates every generated algorithm artifact
// per draft (`<draft>/Resources/videoAlg/`, `<draft>/Resources/audioAlg/`, `<draft>/matting/`,
// and per-draft keyed `Cache/stable/`). Every `+ Create project` / `Ctrl+N` gets a fresh
// `draft_id` with an empty cache directory so `Enhance quality`, `Stabilize`, `Auto removal`,
// `Custom removal`, `VideoFx`, `Enhance voice`, `Isolate voice`, `Reduce noise`,
// `Audio translator`, `Auto captions`, `Split scenes`, and `Render` start from 0% even for the
// exact same source media, while reopening the same saved project reuses its own saved cache.

/// Sanitizes a `draft_id` into a safe single path segment for `Cache/Projects/<draft_id>/`.
#[must_use]
pub(crate) fn sanitize_cache_scope_id(draft_id: &str) -> String {
    let trimmed = draft_id.trim();
    if trimmed.is_empty() {
        return "default".to_owned();
    }
    let mut out = String::with_capacity(trimmed.len().min(96));
    for ch in trimmed.chars() {
        if out.len() >= 96 {
            break;
        }
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() || out.chars().all(|c| c == '_') {
        "default".to_owned()
    } else {
        out
    }
}

#[cfg(not(test))]
fn active_project_cache_scope_lock() -> &'static std::sync::RwLock<String> {
    static SCOPE: std::sync::OnceLock<std::sync::RwLock<String>> = std::sync::OnceLock::new();
    SCOPE.get_or_init(|| std::sync::RwLock::new("default".to_owned()))
}

std::thread_local! {
    /// Per-thread pinned cache scope for background worker threads so a cancelled worker from
    /// an outgoing project can never read or overwrite the newly opened project's scope.
    static PINNED_THREAD_CACHE_SCOPE: std::cell::RefCell<Option<String>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
std::thread_local! {
    static TEST_PROJECT_CACHE_SCOPE: std::cell::RefCell<String> = {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT_TEST_SCOPE: AtomicU64 = AtomicU64::new(1);
        let seq = NEXT_TEST_SCOPE.fetch_add(1, Ordering::Relaxed);
        std::cell::RefCell::new(format!("test_t_{}_{}", std::process::id(), seq))
    };
}

/// Pins a spawned background worker thread to the exact project cache scope captured at spawn time.
pub(crate) fn pin_worker_thread_cache_scope(scope: &str) {
    let clean = sanitize_cache_scope_id(scope);
    PINNED_THREAD_CACHE_SCOPE.with(|cell| {
        *cell.borrow_mut() = Some(clean);
    });
}

/// Switches the active per-project cache scope to `draft_id` on the UI thread.
pub(crate) fn set_active_project_cache_scope(draft_id: &str) {
    let clean = sanitize_cache_scope_id(draft_id);
    #[cfg(not(test))]
    {
        if let Ok(mut guard) = active_project_cache_scope_lock().write()
            && *guard != clean
        {
            *guard = clean;
        }
    }
    #[cfg(test)]
    {
        TEST_PROJECT_CACHE_SCOPE.with(|cell| {
            let mut cur = cell.borrow_mut();
            if *cur != clean {
                *cur = clean;
            }
        });
    }
}

/// Returns the active sanitized per-project cache scope ID (honoring any worker thread pin first).
#[must_use]
pub(crate) fn active_project_cache_scope() -> String {
    if let Some(pinned) = PINNED_THREAD_CACHE_SCOPE.with(|cell| cell.borrow().clone()) {
        return pinned;
    }
    #[cfg(not(test))]
    {
        active_project_cache_scope_lock()
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|_| "default".to_owned())
    }
    #[cfg(test)]
    {
        TEST_PROJECT_CACHE_SCOPE.with(|cell| cell.borrow().clone())
    }
}

/// Resolves the root folder storing isolated per-project caches:
/// `%LOCALAPPDATA%\AlurStudio\User Data\Cache\Projects` (or temp dir in unit tests).
#[must_use]
pub(crate) fn project_cache_root_dir() -> std::path::PathBuf {
    #[cfg(not(test))]
    {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        base.join("AlurStudio")
            .join("User Data")
            .join("Cache")
            .join("Projects")
    }
    #[cfg(test)]
    {
        std::env::temp_dir().join("alurstudio_test_project_cache")
    }
}

/// Resolves the root cache folder for one specific `draft_id`.
#[must_use]
pub(crate) fn project_cache_dir_for(draft_id: &str) -> std::path::PathBuf {
    project_cache_root_dir().join(sanitize_cache_scope_id(draft_id))
}

/// Resolves `<project_cache_root>/<active_draft_id>/<subdir>`.
#[must_use]
pub(crate) fn project_cache_subdir(subdir: &str) -> std::path::PathBuf {
    project_cache_root_dir()
        .join(active_project_cache_scope())
        .join(subdir)
}

/// Permanently deletes all cached algorithm artifacts for `draft_id` (invoked when permanently
/// deleting a trashed project or emptying Trash) and evicts its in-memory ASR/scene entries.
pub(crate) fn delete_project_cache_dir(draft_id: &str) {
    let scope = sanitize_cache_scope_id(draft_id);
    let dir = project_cache_dir_for(&scope);
    if dir.is_dir() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    auto_captions_engine::clear_asr_cache_for_scope(&scope);
    onnx_shot_detect::clear_scene_cache_for_scope(&scope);
}

/// Non-blocking startup GC that removes:
/// 1. Orphaned `Cache/Projects/<draft_id>` directories belonging to permanently deleted, expired-trash,
///    or unsaved abandoned projects.
/// 2. Legacy global algorithm cache folders (`VideoBasic`, `Matting`, `EnhanceVoice`,
///    `IsolateVoice`, `ReduceNoise`, `AudioTranslator`, `Render`, and `asr/cache`) left over from
///    versions prior to per-project isolation.
#[cfg(not(test))]
pub(crate) fn cleanup_stale_project_caches_on_startup(
    projects_root: String,
    active_draft_id: String,
) {
    let _ = std::thread::Builder::new()
        .name("alur-proj-cache-gc".to_owned())
        .spawn(move || {
            let mut live_scopes: HashSet<String> = HashSet::new();
            live_scopes.insert(sanitize_cache_scope_id(&active_draft_id));
            for p in ::timeline::list_saved_projects(&projects_root) {
                live_scopes.insert(sanitize_cache_scope_id(&p.draft_id));
            }
            for p in ::timeline::list_trashed_projects(&projects_root) {
                live_scopes.insert(sanitize_cache_scope_id(&p.draft_id));
            }

            let root = project_cache_root_dir();
            if let Ok(entries) = std::fs::read_dir(&root) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if live_scopes.contains(&name) {
                        continue;
                    }
                    if path.is_dir() {
                        let _ = std::fs::remove_dir_all(&path);
                    } else if path.is_file() {
                        let _ = std::fs::remove_file(&path);
                    }
                }
            }

            // Reclaim legacy pre-isolation global algorithm cache folders (keep ExtractAudio,
            // TtsAudio, AiExtend, GeneratedAudio, ExportTemp, and downloaded ML models intact).
            let base = std::env::var_os("LOCALAPPDATA")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(std::env::temp_dir);
            let cache_root = base.join("AlurStudio").join("User Data").join("Cache");
            for legacy in [
                "VideoBasic",
                "Matting",
                "EnhanceVoice",
                "IsolateVoice",
                "ReduceNoise",
                "AudioTranslator",
                "Render",
            ] {
                let legacy_dir = cache_root.join(legacy);
                if legacy_dir.is_dir() {
                    let _ = std::fs::remove_dir_all(&legacy_dir);
                }
            }
            let legacy_asr_cache = base.join("AlurStudio").join("asr").join("cache");
            if legacy_asr_cache.is_dir() {
                let _ = std::fs::remove_dir_all(&legacy_asr_cache);
            }
        });
}

/// Immediately cancels every active background worker and stops playback/pre-render belonging to
/// the outgoing project (called on `Back to home page`, `+ Create project`, `Open saved project`,
/// and app exit so zero orphan FFmpeg/ONNX workers keep running or writing stale files).
pub(crate) fn cancel_all_project_workers(ui_state: &mut EditorUiState) {
    use std::sync::atomic::Ordering;

    ui_state.stop_playback();
    ui_state.export_dialog.cancel_and_close();
    if let Some(job) = ui_state.auto_caption_job.take() {
        job.cancel();
    }
    ui_state.auto_caption_pre_recognizer.cancel_and_clear();
    ui_state.transcript_ui.cancel_and_reset();
    if let Some(job) = ui_state.split_scenes_job.take() {
        job.cancel();
    }
    if let Some(job) = ui_state.reverse_clip_job.take() {
        job.cancel();
    }
    for (_, flag) in ui_state.stabilize_cancel_flags.drain() {
        flag.store(true, Ordering::Relaxed);
    }
    for (_, flag) in ui_state.enhance_quality_cancel_flags.drain() {
        flag.store(true, Ordering::Relaxed);
    }
    for (_, flag) in ui_state.auto_removal_cancel_flags.drain() {
        flag.store(true, Ordering::Relaxed);
    }
    for (_, flag) in ui_state.custom_removal_cancel_flags.drain() {
        flag.store(true, Ordering::Relaxed);
    }
    for (_, flag) in ui_state.video_fx_cancel_flags.drain() {
        flag.store(true, Ordering::Relaxed);
    }
    for (_, (_, flag)) in ui_state.enhance_voice_in_flight.drain() {
        flag.store(true, Ordering::Relaxed);
    }
    for (_, (_, flag)) in ui_state.isolate_voice_in_flight.drain() {
        flag.store(true, Ordering::Relaxed);
    }
    for (_, (_, flag)) in ui_state.reduce_noise_in_flight.drain() {
        flag.store(true, Ordering::Relaxed);
    }
    for (_, (_, flag)) in ui_state.audio_translator_in_flight.drain() {
        flag.store(true, Ordering::Relaxed);
    }
    for (_, (_, flag)) in ui_state.normalize_loudness_in_flight.drain() {
        flag.store(true, Ordering::Relaxed);
    }
    ui_state.stabilize_in_flight.clear();
    ui_state.stabilize_trf_checked.clear();
    ui_state.stabilize_trf_tx = None;
    ui_state.stabilize_trf_rx = None;
    ui_state.media_photo_image_in_flight.clear();
    ui_state.media_photo_image_failed.clear();
    ui_state.media_photo_image_tx = None;
    ui_state.media_photo_image_rx = None;
    ui_state.stabilize_progress_pct.clear();
    ui_state.stabilize_queued_clips.clear();
    ui_state.enhance_quality_in_flight.clear();
    ui_state.enhance_quality_progress.clear();
    ui_state.enhance_quality_queued_clips.clear();
    ui_state.enhance_quality_failed.clear();
    ui_state.auto_removal_in_flight.clear();
    ui_state.auto_removal_progress.clear();
    ui_state.auto_removal_progress_exact.clear();
    ui_state.custom_removal_in_flight.clear();
    ui_state.custom_removal_progress.clear();
    ui_state.video_fx_in_flight.clear();
    ui_state.video_fx_progress.clear();
    ui_state.video_fx_failed.clear();
    ui_state.enhance_voice_progress.clear();
    ui_state.isolate_voice_progress.clear();
    ui_state.audio_translator_progress.clear();
    ui_state.normalize_loudness_progress.clear();
    ui_state.normalize_loudness_failed.clear();
    ui_state.reduce_noise_failed.clear();
    ui_state.enhance_voice_failed.clear();
    ui_state.scrub_cache.clear();
    media_playback::clear_warm_readers();
    onnx_shot_detect::release_transnetv2_pool();
    onnx_enhance_voice::release_cached_sessions();
}

/// Returns `true` only when `clip_id` (or an overlapping higher visual layer above it) requires a
/// CPU-side `ColorImage` copy in `timeline_clip_images` / `media_photo_images` for per-pixel
/// compositing or grading (`Blend != Default`, `Auto adjust`, `Color match`, `Auto removal`,
/// `Custom removal`). Skipping the full-frame clone in the common case eliminates 2-8 MB/track of
/// RAM and avoids multi-megabyte `memcpy`s on every decoded playback frame.
pub(super) fn clip_needs_cpu_frame_image(state: &EditorWorkspaceState, clip_id: u64) -> bool {
    let Some(clip) = state.timeline_clips.iter().find(|c| c.id == clip_id) else {
        return false;
    };
    if clip.blend.effective_mode() != capcut_core::editor::VideoBlendMode::Default
        || (clip.quick_tools.auto_adjust && clip.quick_tools.auto_adjust_intensity > 0)
        || (clip.quick_tools.color_match && clip.quick_tools.color_match_intensity > 0)
        || clip.quick_tools.auto_removal
        || clip.meta.basic_fx.custom_removal_enabled
    {
        return true;
    }
    state.timeline_clips.iter().any(|other| {
        !other.disabled
            && other.id != clip.id
            && other.track_index > clip.track_index
            && other.start_secs < clip.end_secs()
            && other.end_secs() > clip.start_secs
            && (other.blend.effective_mode() != capcut_core::editor::VideoBlendMode::Default
                || other.quick_tools.auto_removal)
    })
}

/// Computes aggregate CapCut `10.2.0.4372` `FunctionAssistantLoudnessNormalizeViewModel`
/// progress (`0.0..=100.0`) and failure flag across all active eligible audio-bearing clips.
pub(crate) fn compute_global_volume_progress(
    state: &EditorWorkspaceState,
    ui_state: &EditorUiState,
) -> (f32, bool) {
    let mut active_count = 0usize;
    let mut progress_sum = 0.0_f32;
    let mut any_failed = false;

    for clip in &state.timeline_clips {
        if !state.is_global_volume_consistent_eligible(clip) {
            continue;
        }
        if !clip.quick_tools.normalize_loudness && !clip.quick_tools.reduce_noise {
            continue;
        }
        active_count += 1;
        let failed = ui_state.normalize_loudness_failed.contains_key(&clip.id)
            || ui_state.reduce_noise_failed.contains_key(&clip.id);
        if failed {
            any_failed = true;
            // Matches CapCut `VECreator.dll @ 0x183eb4cb2`: finished/failed clips settle to 100%
            // so once all jobs end, `progress >= 100` surfaces `"Couldn't apply to some clips. Retry."`.
            progress_sum += 100.0;
        } else if let Some(&pct) = ui_state.normalize_loudness_progress.get(&clip.id) {
            progress_sum += f32::from(pct.min(100));
        } else if ui_state.reduce_noise_in_flight.contains_key(&clip.id) {
            progress_sum += 10.0;
        } else {
            progress_sum += 100.0;
        }
    }

    if active_count == 0 {
        (100.0, false)
    } else {
        ((progress_sum / active_count as f32).clamp(0.0, 100.0), any_failed)
    }
}

/// Computes aggregate CapCut `10.2.0.4372` `FunctionAssistantEnhanceVoiceViewModel`
/// progress (`0.0..=100.0`), failure flag, and merged clip waveform peaks (`audioWave`)
/// across all active eligible audio-bearing clips.
pub(crate) fn compute_global_voice_progress(
    state: &EditorWorkspaceState,
    ui_state: &EditorUiState,
) -> (f32, bool, Vec<f32>) {
    let mut active_count = 0usize;
    let mut progress_sum = 0.0_f32;
    let mut any_failed = false;
    let mut merged_peaks: Vec<f32> = Vec::new();

    for clip in &state.timeline_clips {
        if !state.is_global_enhance_voice_eligible(clip) || !clip.quick_tools.enhance_voice {
            continue;
        }
        active_count += 1;
        if ui_state.enhance_voice_failed.contains_key(&clip.id) {
            any_failed = true;
            // Matches CapCut `VECreator.dll @ 0x183e8ef6b`: failed clips settle to 100%
            // so once all jobs end, `progress >= 100` surfaces `"Couldn't apply to some clips. Retry."`.
            progress_sum += 100.0;
        } else if let Some(&pct) = ui_state.enhance_voice_progress.get(&clip.id) {
            progress_sum += pct.clamp(0.0, 100.0);
        } else if ui_state.enhance_voice_in_flight.contains_key(&clip.id) {
            progress_sum += 0.0;
        } else {
            progress_sum += 100.0;
        }

        if let Some(peaks) = ui_state.media_waveforms.get(&clip.media_id)
            && !peaks.is_empty()
        {
            let target_len = 48usize;
            if merged_peaks.is_empty() {
                merged_peaks.reserve(target_len);
                for i in 0..target_len {
                    let idx = (i * peaks.len() / target_len).min(peaks.len() - 1);
                    merged_peaks.push(peaks[idx].clamp(0.0, 1.0));
                }
            } else {
                for (i, slot) in merged_peaks.iter_mut().enumerate() {
                    let idx = (i * peaks.len() / target_len).min(peaks.len() - 1);
                    *slot = (*slot).max(peaks[idx].clamp(0.0, 1.0));
                }
            }
        }
    }

    if active_count == 0 {
        (100.0, false, Vec::new())
    } else {
        let pct = (progress_sum / active_count as f32).clamp(0.0, 100.0);
        let wave = if pct < 100.0 { merged_peaks } else { Vec::new() };
        (pct, any_failed, wave)
    }
}

/// Computes aggregate CapCut `10.2.0.4372` `FunctionAssistantEnhanceQualityViewModel`
/// progress (`0.0..=100.0`), failure flag, and clickable clip thumbnails (`imageListModel`)
/// across all active eligible visual clips.
pub(crate) fn compute_global_quality_progress(
    state: &EditorWorkspaceState,
    ui_state: &EditorUiState,
) -> (f32, bool, Vec<project_inspector::GlobalQualityClipThumb>) {
    let mut active_count = 0usize;
    let mut progress_sum = 0.0_f32;
    let mut any_failed = false;
    let mut thumbs: Vec<project_inspector::GlobalQualityClipThumb> = Vec::new();

    for clip in &state.timeline_clips {
        let needs = state.global_enhance_quality_clip_needs(clip);
        if !needs.any() {
            continue;
        }
        let active = (needs.enhance_quality && clip.quick_tools.enhance_quality)
            || (needs.optical_flow && clip.quick_tools.optical_flow);
        if !active {
            continue;
        }
        active_count += 1;
        let failed = ui_state.enhance_quality_failed.contains_key(&clip.id)
            || ui_state.video_fx_failed.contains_key(&clip.id);
        if failed {
            any_failed = true;
            // Matches CapCut `VECreator.dll @ 0x183e87f70`: failed clips settle to 100%
            // so once all jobs end, `progress >= 100` surfaces `"Couldn't apply to some clips. Retry."`.
            progress_sum += 100.0;
        } else if let Some(&phase) = ui_state.enhance_quality_progress.get(&clip.id) {
            progress_sum += phase.progress_pct();
        } else if let Some((_, pct)) = ui_state.video_fx_progress.get(&clip.id) {
            progress_sum += f32::from((*pct).min(100));
        } else if ui_state
            .enhance_quality_in_flight
            .iter()
            .any(|(cid, _)| *cid == clip.id)
            || ui_state
                .video_fx_in_flight
                .iter()
                .any(|(cid, _)| *cid == clip.id)
        {
            progress_sum += 0.0;
        } else {
            progress_sum += 100.0;
        }

        thumbs.push(project_inspector::GlobalQualityClipThumb {
            clip_id: clip.id,
            start_secs: clip.start_secs,
            texture: ui_state.media_textures.get(&clip.media_id).cloned(),
        });
    }

    if active_count == 0 {
        (100.0, false, Vec::new())
    } else {
        let pct = (progress_sum / active_count as f32).clamp(0.0, 100.0);
        if pct < 100.0 {
            thumbs.sort_by(|a, b| {
                a.start_secs
                    .total_cmp(&b.start_secs)
                    .then_with(|| a.clip_id.cmp(&b.clip_id))
            });
            thumbs.truncate(6);
            (pct, any_failed, thumbs)
        } else {
            (pct, any_failed, Vec::new())
        }
    }
}

/// Ephemeral UI interaction state owned by the Editor shell (popups, scroll offsets, dialogs).
#[derive(Debug, Clone)]
pub struct ModifyDialogDraft {
    pub tab: usize,
    pub name: String,
    pub copy_media: bool,
    pub color_space: String,
    pub arrange_layers: bool,
    pub aspect_ratio: String,
    pub resolution: String,
    pub custom_width_text: String,
    pub custom_height_text: String,
    pub focus_custom_width: bool,
    pub frame_rate: String,
    pub proxy_enabled: bool,
    pub proxy_resolution: String,
    pub open_combo: Option<&'static str>,
}

impl ModifyDialogDraft {
    /// Initializes `Project settings` (`ProjectConfigDialog.qml`) from the current workspace details.
    pub fn from_workspace_state(state: &EditorWorkspaceState) -> Self {
        let fps = if state.details.frame_rate.ends_with("fps")
            && !state.details.frame_rate.contains(' ')
        {
            state.details.frame_rate.replace("fps", " fps")
        } else {
            state.details.frame_rate.clone()
        };
        let color_space = match state.details.color_space.as_str() {
            "Rec.709 SDR" | "Rec. 709 SDR" => "Rec. 709 SDR".to_owned(),
            "Rec.2020 SDR" | "Rec. 2020 SDR" => "Rec. 2020 SDR".to_owned(),
            "Rec.2100 HLG" | "Rec. 2100 HLG" => "Rec. 2100 HLG".to_owned(),
            "Rec.2100 PQ" | "Rec. 2100 PQ" => "Rec. 2100 PQ".to_owned(),
            other => other.to_owned(),
        };
        let is_custom_res = state.details.resolution == "Custom"
            || matches!(state.details.aspect_ratio.as_str(), "Custom" | "Customized");
        Self {
            tab: 0,
            name: state.details.name.clone(),
            copy_media: state.details.imported_media == "Copy media to project",
            color_space,
            arrange_layers: state.details.arrange_layers,
            aspect_ratio: state.details.aspect_ratio.clone(),
            resolution: if is_custom_res {
                "Custom".to_owned()
            } else {
                "Adapted".to_owned()
            },
            custom_width_text: state.details.custom_width.to_string(),
            custom_height_text: state.details.custom_height.to_string(),
            focus_custom_width: false,
            frame_rate: fps,
            proxy_enabled: state.details.proxy_enabled,
            proxy_resolution: "720P".to_owned(),
            open_combo: None,
        }
    }

    /// Initializes `Project settings` opened via Player `RatioSelectMenu` -> `Custom`
    /// (`ProjectAttrConfigSubView.qml:511, 596-603`, `VECreator.dll:0x1852035c0`):
    /// pre-selects `Resolution: Custom`, shows `[ W ] x [ H ]` (`1920 x 1080` default or saved custom),
    /// keeps the current `Aspect ratio` display (`Original` by default), and focuses width input.
    pub fn from_workspace_state_custom_ratio(state: &EditorWorkspaceState) -> Self {
        let mut draft = Self::from_workspace_state(state);
        draft.tab = 0;
        draft.resolution = "Custom".to_owned();
        draft.focus_custom_width = true;
        draft
    }
}

/// Active CapCut 10.0 `PlayerSafeAreaViewModel` social media safe-area preview mode
/// (`PlayerSafeArea.qml` + `VECreator.dll` `0x242ab61`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlayerSocialSafeArea {
    #[default]
    None,
    TikTok,
    YouTubeShorts,
    InstagramReels,
}

/// Active CapCut 10.0 `VEPlayerViewModel` playback preview quality mode
/// (`ControlItem.qml:279-316` + `VECreator.dll` `0x22da4b2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlayerPlaybackQuality {
    #[default]
    Full,
    High,
    Medium,
    Low,
}

impl PlayerPlaybackQuality {
    const ALL: [Self; 4] = [Self::Full, Self::High, Self::Medium, Self::Low];

    const fn badge_label(self) -> &'static str {
        match self {
            Self::Full => "Full",
            Self::High => "High",
            Self::Medium => "Medium",
            Self::Low => "Low",
        }
    }

    const fn menu_title(self) -> &'static str {
        match self {
            Self::Full => "Full quality",
            Self::High => "High quality",
            Self::Medium => "Medium quality",
            Self::Low => "Low quality",
        }
    }

    const fn menu_subtext(self) -> &'static str {
        match self {
            Self::Full => "Original video resolution",
            Self::High => "Smooth playback, no impact on exported video",
            Self::Medium => "Smoother playback, no impact on exported video",
            Self::Low => "Smoothest playback, no impact on exported video",
        }
    }

    const fn scale_factor(self) -> f32 {
        match self {
            Self::Full => 1.0,
            Self::High => 0.75,
            Self::Medium => 0.5,
            Self::Low => 0.25,
        }
    }
}

/// CapCut 10.0 `ControlItem.qml:371-375` Player zoom percentage (`50%..=400%`, default `100%`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerZoomPct(f32);

impl Default for PlayerZoomPct {
    fn default() -> Self {
        Self(100.0)
    }
}

impl PlayerZoomPct {
    pub const MIN: f32 = 50.0;
    pub const BASE: f32 = 100.0;
    pub const MAX: f32 = 400.0;
    pub const BUTTON_STEP: f32 = 10.0;
    pub const SNAP_RANGE: f32 = 5.0;

    #[must_use]
    pub fn get(self) -> f32 {
        self.0.clamp(Self::MIN, Self::MAX)
    }

    #[must_use]
    pub fn factor(self) -> f32 {
        self.get() / 100.0
    }

    pub fn set(&mut self, pct: f32) {
        self.0 = pct.clamp(Self::MIN, Self::MAX);
    }

    /// CapCut `ControlItem.qml:424-427, 500-503` button/shortcut step (`±10%`, snapping to `100%`
    /// when within `±5%` of `100%`).
    pub fn step(&mut self, delta: f32) {
        let mut next = self.get() + delta;
        if (next - Self::BASE).abs() <= Self::SNAP_RANGE {
            next = Self::BASE;
        }
        self.set(next);
    }

    pub fn reset(&mut self) {
        self.0 = Self::BASE;
    }
}

/// Which Player bottom control bar popup is currently open (mutually exclusive).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerBarPopup {
    SafeArea,
    PlaybackQuality,
    ZoomSlider,
    AspectRatio,
}

/// CapCut Desktop 10.0 Timeline left-toolbar command & separator items (`MainTimeLineToolBar.qml` +
/// `MainTimeLineToolBarViewModel::updateLeftButtonList`, `VECreator.dll` `0x1829b5791..0x1829b6f9e`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimelineLeftItem {
    Undo,
    Redo,
    Split,
    DeleteLeft,
    DeleteRight,
    Delete,
    Marker,
    Crop,
    MoreActions,
    Mirror,
    Rotate,
    Separator,
    AiExtend,
    SplitScenes,
    RemoveBackground,
    AutoAdjust,
    EnhanceVisuals,
    ExtractAudio,
    EnhanceAudio,
    EnhanceQuality,
    Transcript,
    AutoMarkBeats,
    NormalizeLoudness,
    EnhanceVoice,
    ReduceNoise,
    VocalIsolation,
}

impl TimelineLeftItem {
    /// Logical width inside `leftToolbarContent` (`MainTimeLineToolBar.qml:350`: `1px` divider, `24px` button).
    #[must_use]
    pub const fn width_px(self) -> f32 {
        match self {
            Self::Separator => 1.0,
            _ => 24.0,
        }
    }

    /// Whether hovering/clicking this command opens a CapCut 10.0 `MainTimelineToolbarPopup`.
    #[must_use]
    pub const fn has_rich_popup(self) -> bool {
        matches!(
            self,
            Self::MoreActions
                | Self::AiExtend
                | Self::SplitScenes
                | Self::RemoveBackground
                | Self::AutoAdjust
                | Self::EnhanceVisuals
                | Self::ExtractAudio
                | Self::EnhanceAudio
                | Self::EnhanceQuality
                | Self::Transcript
                | Self::AutoMarkBeats
                | Self::NormalizeLoudness
                | Self::EnhanceVoice
                | Self::ReduceNoise
                | Self::VocalIsolation
        )
    }

    /// Stable egui interaction ID suffix.
    #[must_use]
    pub const fn widget_id(self) -> &'static str {
        match self {
            Self::Undo => "tl_undo",
            Self::Redo => "tl_redo",
            Self::Split => "tl_split",
            Self::DeleteLeft => "tl_del_l",
            Self::DeleteRight => "tl_del_r",
            Self::Delete => "tl_delete",
            Self::Marker => "tl_marker",
            Self::Crop => "tl_crop",
            Self::MoreActions => "tl_more_actions",
            Self::Mirror => "tl_mirror",
            Self::Rotate => "tl_rotate",
            Self::Separator => "tl_left_sep",
            Self::AiExtend => "tl_video_expand",
            Self::SplitScenes => "tl_split_scenes",
            Self::RemoveBackground => "tl_auto_removal",
            Self::AutoAdjust => "tl_auto_adjust",
            Self::EnhanceVisuals => "tl_enhance_visuals",
            Self::ExtractAudio => "tl_extract_audio",
            Self::EnhanceAudio => "tl_enhance_audio",
            Self::EnhanceQuality => "tl_enhance_quality",
            Self::Transcript => "tl_transcript",
            Self::AutoMarkBeats => "tl_ai_beat",
            Self::NormalizeLoudness => "tl_normalize_loudness",
            Self::EnhanceVoice => "tl_enhance_voice",
            Self::ReduceNoise => "tl_reduce_noise",
            Self::VocalIsolation => "tl_vocal_isolation",
        }
    }
}

/// Returns the Timeline left-toolbar item order for the active selection kind:
/// - `None` (no clip selected / empty timeline): 8 buttons (`276px`)
/// - `Video`: 16 buttons + 1 separator (`577px`)
/// - `Photo`: 14 buttons + 1 separator (`505px`)
/// - `Audio`: 12 buttons (`420px`)
fn build_timeline_left_items(selected_kind: Option<MediaAssetKind>) -> Vec<TimelineLeftItem> {
    use TimelineLeftItem as I;
    match selected_kind {
        None => vec![
            I::Undo,
            I::Redo,
            I::Split,
            I::DeleteLeft,
            I::DeleteRight,
            I::Delete,
            I::Marker,
            I::AiExtend,
        ],
        Some(MediaAssetKind::Video) => vec![
            I::Undo,
            I::Redo,
            I::Split,
            I::DeleteLeft,
            I::DeleteRight,
            I::Delete,
            I::Marker,
            I::Crop,
            I::MoreActions,
            I::Separator,
            I::AiExtend,
            I::SplitScenes,
            I::RemoveBackground,
            I::AutoAdjust,
            I::EnhanceVisuals,
            I::ExtractAudio,
            I::EnhanceAudio,
        ],
        // Photo clip timeline toolbar (`AI edit` intentionally removed per user request):
        // `Undo..Marker`, `Crop` (`0x0e`), `Mirror` (`0x0c`), `Rotate` (`0x0d`), `|`,
        // `EnhanceQuality` (`0x95`), `AutoAdjust` (`0x8a`), `RemoveBackground` (`0x89`).
        Some(MediaAssetKind::Photo) => vec![
            I::Undo,
            I::Redo,
            I::Split,
            I::DeleteLeft,
            I::DeleteRight,
            I::Delete,
            I::Marker,
            I::Crop,
            I::Mirror,
            I::Rotate,
            I::Separator,
            I::EnhanceQuality,
            I::AutoAdjust,
            I::RemoveBackground,
        ],
        Some(MediaAssetKind::Audio) => vec![
            I::Undo,
            I::Redo,
            I::Split,
            I::DeleteLeft,
            I::DeleteRight,
            I::Delete,
            I::Marker,
            I::Separator,
            I::Transcript,
            I::AutoMarkBeats,
            I::NormalizeLoudness,
            I::EnhanceVoice,
            I::ReduceNoise,
            I::VocalIsolation,
        ],
    }
}

/// Returns `true` when the active timeline selection includes at least one clip whose embedded
/// audio has not been extracted (`VECreator.dll` `0x182b92960` `hasActiveEmbeddedAudio`, driving
/// `MainTimeLineToolBarViewModel::audioCombEnabled` and `EnhanceAudio` button visibility).
fn selected_video_has_embedded_audio(state: &EditorWorkspaceState) -> bool {
    let ids = state.selected_timeline_clip_ids_effective();
    if ids.is_empty() {
        return state
            .selected_timeline_clip()
            .is_some_and(|c| !c.quick_tools.audio_extracted);
    }
    ids.iter().any(|cid| {
        state
            .timeline_clips
            .iter()
            .find(|c| c.id == *cid)
            .is_some_and(|c| !c.quick_tools.audio_extracted)
    })
}

/// Selection-state-aware CapCut `10.1.0.4336` `MainTimeLineToolBarViewModel::updateLeftButtonList`:
/// - Video (`VECreator.dll @ 0x182a466c3..0x182a468b0`): hides `EnhanceAudio` (`0x8c`) once a
///   selected Video clip's embedded audio has been extracted (`audio_extracted == true`).
/// - Photo (`VECreator.dll @ 0x182a45cf9`): hides `RemoveBackground` (`0x89`) when multiple
///   photo clips are selected simultaneously (`selected_count > 1`).
fn build_timeline_left_items_for_state(state: &EditorWorkspaceState) -> Vec<TimelineLeftItem> {
    let sel_ids = state.selected_timeline_clip_ids_effective();
    if !sel_ids.is_empty()
        && sel_ids.iter().all(|cid| {
            state
                .timeline_clips
                .iter()
                .find(|c| c.id == *cid)
                .is_some_and(|c| c.is_sticker_clip())
        })
    {
        // Exact CapCut `10.2.0.4372` Sticker segment Timeline left toolbar (`frame_006`, `frame_025`,
        // `frame_030`, `frame_036`): 7 buttons (`Undo, Redo, Split, DeleteLeft, DeleteRight, Delete, Mirror`).
        use TimelineLeftItem as I;
        return vec![
            I::Undo,
            I::Redo,
            I::Split,
            I::DeleteLeft,
            I::DeleteRight,
            I::Delete,
            I::Mirror,
        ];
    }
    let selected_kind = state.selected_timeline_clip_kind();
    let mut items = build_timeline_left_items(selected_kind);
    if selected_kind == Some(MediaAssetKind::Video) && !selected_video_has_embedded_audio(state) {
        items.retain(|it| *it != TimelineLeftItem::EnhanceAudio);
    }
    if selected_kind == Some(MediaAssetKind::Photo) && sel_ids.len() > 1 {
        items.retain(|it| *it != TimelineLeftItem::RemoveBackground);
    }
    items
}

/// Stage of CapCut 10.0 `WebReviewExport` (`CCReviewPreExport` -> `CCReviewSharing` -> `CCReviewShare`).
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ShareDialogStage {
    #[default]
    Prepare,
    Sharing {
        started_at: f64,
    },
    Ready {
        share_link: String,
        access_public: bool,
    },
}

#[derive(Default)]
pub struct EditorUiState {
    pub menu_open: bool,
    pub main_menu_submenu: Option<usize>,
    pub main_menu_import_open: bool,
    pub layout_menu_open: bool,
    pub pro_popup_open: bool,
    pub credits_popup_open: bool,
    pub credits_popup_close_at: Option<f64>,
    pub credits_usage_dialog_open: bool,
    pub export_dialog: crate::export_dialog::ExportDialogState,
    /// Active background `Auto captions` / `Auto lyrics` recognition job (`Generating captions...`).
    auto_caption_job: Option<auto_captions_engine::AutoCaptionJob>,
    /// CapCut `10.1.0.4336` Transcript-based editing (`text_cut`) dock panel & word-ASR job state.
    pub(super) transcript_ui: transcript_panel_ui::TranscriptUiState,
    /// Active background multi-core `Split scenes` job (`Splitting scenes... XX%`).
    split_scenes_job: Option<split_scenes::SplitScenesJob>,
    /// Active background `Reverse` job (`Reversing clip...\nXX%`).
    reverse_clip_job: Option<reverse_worker::ReverseClipJob>,
    /// Per-project-session Reverse cache scope (isolated per `Create project` / app session,
    /// cleaned up automatically on project switch or app exit — mirrors CapCut per-draft `reverse_path`).
    pub(super) reverse_session: reverse_worker::ReverseSessionScope,
    /// Current project session's reversed audio WAV paths keyed by `TimelineClip::reverse_video_signature`.
    pub(super) reverse_video_cache: HashMap<u64, std::path::PathBuf>,
    /// Active `VEListView.currentIndex` (`0..=3`, default `0` = `Freeze`) inside `moreActionPopup`.
    pub more_actions_highlight_idx: usize,
    /// Speculative background pre-recognition manager warmed while `Auto captions` panel is open.
    auto_caption_pre_recognizer: auto_captions_engine::AutoCaptionPreRecognizer,
    /// Cached GPU texture for the 50 fps AlurStudio loading animation (`LVLoadingDialog.qml`).
    loading_logo_tex: Option<egui::TextureHandle>,
    loading_logo_frame: Option<u32>,
    /// Active inline caption text editor modal `(caption_clip_id, primary_text, bilingual_text)`.
    editing_caption_clip: Option<(u64, String, String)>,
    /// CapCut 10.0 `LVModalDialog` (`NativePopupViewModel`, `280×220`) shown when Export/Share
    /// is triggered with an empty timeline (`pc_Can't_export_timeline_is_empty`).
    pub empty_export_alert_open: bool,
    pub select_tool_menu_open: bool,
    pub select_tool_highlight_idx: usize,
    /// Horizontal scroll offset (`contentX`, in logical px) of CapCut 10.0 `leftTabBar`.
    pub timeline_left_scroll_x: f32,
    /// Currently visible CapCut 10.0 `MainTimelineToolbarPopup` left-toolbar item & anchor rect.
    pub left_tb_popup_item: Option<TimelineLeftItem>,
    pub left_tb_popup_anchor: Option<Rect>,
    pub left_tb_popup_hover_item: Option<TimelineLeftItem>,
    pub left_tb_popup_hover_since: f64,
    pub left_tb_popup_last_open_at: f64,
    pub left_tb_popup_leave_since: Option<f64>,
    pub timeline_header_folded: bool,
    pub fold_line_drag_start_x: Option<f32>,
    pub linkage_menu_open: bool,
    pub preview_axis_menu_open: bool,
    pub preview_video_and_audio: bool,
    pub player_menu_open: bool,
    pub modify_dialog_open: bool,
    pub modify_draft: Option<ModifyDialogDraft>,
    pub shortcuts_dialog_open: bool,
    pub shortcuts_state: crate::shortcuts_dialog::ShortcutsState,
    pub shortcuts_draft: Option<crate::shortcuts_dialog::ShortcutsDialogDraft>,
    pub share_dialog_open: bool,
    pub share_stage: ShareDialogStage,
    pub share_name_draft: String,
    pub share_space_menu_open: bool,
    pub share_spaces: Vec<String>,
    pub share_selected_space_idx: usize,
    pub share_creating_space: bool,
    pub share_new_space_draft: String,
    pub share_resolution_idx: usize,
    pub share_format_idx: usize,
    pub share_fps_idx: usize,
    pub share_open_combo: Option<u8>,
    /// CapCut 10.0 `GlobalLinkageSettingDialog.qml` modal visibility, staged draft toggles, and
    /// cached `36×28` Overlay preview filmstrip tile (`frame_image.png`).
    pub linkage_dialog_open: bool,
    pub linkage_dialog_draft: Option<MainTrackLinkageSettings>,
    pub linkage_overlay_frame_tex: Option<egui::TextureHandle>,
    /// CapCut 10.0 `RecordDialog.qml` floating Voiceover recorder state.
    pub voiceover_dialog: crate::voiceover_dialog::VoiceoverDialogState,
    /// CapCut 10.0 `VideoRecordSystemWindow.qml` / `RecordPlaybackWindow.qml` built-in Screen Recorder.
    pub screen_recorder: crate::screen_recorder_ui::ScreenRecorderState,
    pub editing_title: bool,
    pub title_draft: String,
    pub title_edit_select_all: bool,
    pub media_tab_scroll_x: f32,
    pub media_tree_scroll_y: f32,
    pub text_tree_scroll_y: f32,
    pub audio_tree_scroll_y: f32,
    pub sticker_tree_scroll_y: f32,
    /// Optional user-resized width of Panel 1 `Stickers` left tree (`StickerInspector.qml` `96..=232px`).
    pub sticker_tree_width: Option<f32>,
    pub effects_tree_scroll_y: f32,
    /// Optional user-resized width of Panel 1 `Effects` left tree (`EffectInspector.qml` `96..=232px`).
    pub effects_tree_width: Option<f32>,
    pub transition_tree_scroll_y: f32,
    /// Optional user-resized width of Panel 1 `Transitions` left tree (`NewTransitionInspector2.qml` `96..=232px`).
    pub transition_tree_width: Option<f32>,
    pub filter_tree_scroll_y: f32,
    /// Optional user-resized width of Panel 1 `Filters` left tree (`NewFilterInspector.qml` `96..=232px`).
    pub filter_tree_width: Option<f32>,
    pub template_tree_scroll_y: f32,
    pub default_text_card_selected: bool,
    pub default_text_card_hovered: bool,
    pub media_grid_scroll_y: f32,
    pub media_list_mode: bool,
    pub media_sort_field: usize,
    pub media_sort_latest_first: bool,
    pub media_sort_menu_open: bool,
    pub media_filter_kind: usize,
    pub media_filter_menu_open: bool,
    pub media_search_open: bool,
    pub media_search_focus_req: bool,
    pub media_search_query: String,
    /// CapCut 10.0 `MediaInfoView.qml` right-click context menu (`222×288`) & `Restore LUT` submenu.
    pub media_ctx_menu: MediaContextMenuState,
    /// CapCut 10.0 `NameDialogViewModel` (`212×148`) Media card Rename modal.
    pub media_rename_dialog: MediaRenameDialogState,
    /// CapCut 10.0 `LVModalDialog` confirmation when deleting media currently in use on the Timeline.
    pub media_delete_confirm: MediaDeleteConfirmState,
    /// CapCut 10.1 Multi-Timeline tab bar, 5-item context menu, Rename modal & Delete confirm modal.
    pub timeline_tabs: timeline_tabs::TimelineTabUiState,
    /// CapCut 10.1 Unified 2-Step Cover Editor (`Select a cover` -> `Cover design`), Delete modal & Player hover preview.
    pub cover_editor: crate::cover_designer::CoverEditorController,
    /// Active `Restore LUT` name bound per Media bin asset ID (`None` = unapplied).
    pub media_restore_luts: HashMap<u64, String>,
    /// Imported LUT history `(display_name, file_path)` shown under `Restore LUT` submenu.
    pub restore_lut_history: Vec<(String, String)>,
    /// Logical folders created via `"New folder with selected item"` inside the Media bin.
    pub media_folders: Vec<MediaFolder>,
    /// Currently open Media bin folder ID (`None` = top-level `"All"` view).
    pub active_media_folder_id: Option<u64>,
    pub next_media_folder_id: u64,
    pub media_ctx_async_tx: Option<mpsc::Sender<MediaContextAsyncResult>>,
    pub media_ctx_async_rx: Option<mpsc::Receiver<MediaContextAsyncResult>>,
    pub media_click_deselect_requested: bool,
    pub media_click_over_popup: bool,
    pub media_textures: HashMap<u64, egui::TextureHandle>,
    pub media_filmstrips: HashMap<u64, egui::TextureHandle>,
    /// High-density `8×8` (`64`-tile, `800×736`) per-video timeline filmstrip atlases so split
    /// clips show crisp per-scene thumbnails without sparse-keyframe shift or black trailing tiles.
    pub media_timeline_atlases: HashMap<u64, egui::TextureHandle>,
    pub media_trim_ranges: HashMap<u64, (f32, f32)>,
    pub player_live_texture: Option<(u64, egui::TextureHandle)>,
    /// Per-Timeline-clip live video frame textures (`clip_id -> (asset_id, TextureHandle)`)
    /// so overlapping multi-track Video layers composite simultaneously with independent timestamps.
    pub timeline_clip_textures: HashMap<u64, (u64, egui::TextureHandle)>,
    /// Per-Timeline-clip last requested paused Exact still decode (`clip_id -> (phys_w, phys_h, src_ms)`).
    pub timeline_clip_still_keys: HashMap<u64, (u32, u32, i64)>,
    /// Per-Timeline-clip last uploaded scrub-cache frame (`clip_id -> (asset_id, cache_gen, frame_idx)`).
    pub timeline_clip_scrub_keys: HashMap<u64, (u64, u64, usize)>,
    /// Per-Timeline-clip last submitted `FastScrub` bucket (`clip_id -> frame_bucket`).
    pub timeline_clip_fast_scrub_keys: HashMap<u64, i64>,
    /// Per-Timeline-clip source timestamp currently loaded in `timeline_clip_textures`
    /// (`clip_id -> (asset_id, decoded_secs)`), preventing scrub-cache swaps from downgrading
    /// a closer already-decoded 1:1 frame.
    pub timeline_clip_live_frame_secs: HashMap<u64, (u64, f64)>,
    /// Primary Media-bin preview source timestamp currently loaded in `player_live_texture`.
    pub player_live_frame_secs: Option<(u64, f64)>,
    pub player_target_phys_size: (u32, u32),
    /// Physical pixel bounds of the Player canvas (`canvas_rect * ppp`), updated every frame even when empty.
    pub player_canvas_phys_size: (u32, u32),
    pub player_still_req_key: Option<(u64, u32, u32)>,
    pub media_import_tx: Option<mpsc::Sender<MediaImportEvent>>,
    pub media_import_rx: Option<mpsc::Receiver<MediaImportEvent>>,
    /// Maps background `media_import` job IDs to registered `ImportedMediaAsset.id`s.
    pub media_import_jobs: HashMap<u64, u64>,
    /// Tracks `(batch_id, batch_total, asset_ids)` for CapCut 10.0 single-vs-batch post-import selection.
    pub active_import_batch: Option<(u64, usize, Vec<u64>)>,
    /// Streaming per-video scrub frame cache (`0ms` realtime playhead scrubbing).
    pub scrub_cache: ScrubCacheManager,
    /// Single persistent latest-wins seek worker (CapCut `SeekTime` + `FlushSeekCmd`).
    pub seek_worker: SeekFrameWorker,
    /// Last scrub-cache `(asset_id, cache_gen, frame_idx)` uploaded to `player_live_texture`.
    pub last_scrub_frame_key: Option<(u64, u64, usize)>,
    /// Last `FastScrub` `(asset_id, frame_bucket)` submitted while cache is still warming.
    pub last_fast_scrub_key: Option<(u64, i64)>,
    /// Marks a direct Timeline jump so paused render swaps in the cached frame immediately.
    pub timeline_seek_dirty: bool,
    pub playback: Option<VideoPlaybackEngine>,
    /// Multi-track Timeline playback engine (master clock + mixed audio bus + pre-warmed video).
    pub timeline_playback: Option<TimelinePlaybackEngine>,
    pub audio_levels: [f32; 2],
    /// CapCut 10.0 `AudioIndicatorPanel.qml` (`200ms` bar decline) & `AudioIndicatorViewModel`
    /// (`VECreator.dll` `0x1824650f4`: `4.0s` peak hold + `400ms` peak-line decline).
    pub audio_indicator_panel_open: bool,
    pub audio_indicator_panel_width: Option<f32>,
    pub audio_panel_levels: [f32; 2],
    pub audio_peak_hold_ratios: [f32; 2],
    pub audio_peak_hold_times: [f64; 2],
    pub last_preview_tick: Option<f64>,
    pub favorites_filter_open: bool,
    pub favorites_filter_commercial: bool,
    pub details_scroll_y: f32,
    pub editpilot_offset: Vec2,
    pub status_toast: Option<(String, f64)>,
    /// CapCut 10.0 `VEToast.qml` white capsule toast pill centered over the Timeline panel (`3.0s`).
    pub timeline_toast: Option<(String, f64)>,
    pub tl_tip_text: Option<String>,
    pub tl_tip_since: f64,
    /// Real extracted PCM peak buckets per imported media (Timeline clip audio waveform strip).
    pub media_waveforms: HashMap<u64, Vec<f32>>,
    /// Pending Media card press that may become a drag-out (`VEDataItem.qml` drag threshold).
    pub media_drag_candidate: Option<MediaDragCandidate>,
    /// Lead media asset currently dragged out of the Media bin (`DragEffect.qml` floating cover).
    pub dragging_media_id: Option<u64>,
    /// Ordered batch of media IDs currently dragged out of the Media bin (`>= 1` items;
    /// when `len() > 1`, `DragEffect.qml` shows the `20×20` `#00C1CD` count badge and Timeline
    /// renders side-by-side ghost bars + drop placeholders).
    pub dragging_media_ids: Vec<u64>,
    /// Landscape drag card snapshot metadata when dragging a stock item from `Media > Library`
    /// or `Media > Yours > Favorites` (`OnlineMediaInfoView.qml`).
    pub dragging_library_card: Option<media_library_ui::LibraryDragVisual>,
    /// Floating `48px` row snapshot metadata while dragging an extracted/imported audio row out
    /// of `Audio > Import` (`MusicBaseNewItem.qml`).
    pub dragging_audio_row: Option<audio_library_ui::AudioRowDragVisual>,
    /// True while dragging the `Default text` card from `Text > Add text` onto the Timeline.
    pub dragging_default_text: bool,
    /// Active drag payload from `Text > Yours` (`Favorites`, `Presets`, `AI fonts`) onto the Timeline.
    dragging_text_item: Option<text_yours_ui::TextYoursDragPayload>,
    /// Active drag payload from `Stickers` (`Stickers`, `Shapes`, `GIPHY`, `Favorites`) onto the Timeline.
    dragging_sticker_item: Option<stickers_panel_ui::StickerDragPayload>,
    /// Active single-clicked sticker card previewing live in the Player (`Previewing — Stickers`).
    previewing_sticker: Option<stickers_panel_ui::StickerPreviewState>,
    /// Live pointer-hover sticker preview scrubbed by `#F2C921` `previewLine` when `Preview axis (S)` is ON.
    hover_preview_sticker: Option<stickers_panel_ui::StickerPreviewState>,
    /// Active drag payload from `Effects` (`Video effects`, `Body effects`, `Favorites`) onto the Timeline.
    dragging_effect_item: Option<effects_panel_ui::EffectDragPayload>,
    /// Active drag payload from `Transitions` (`Transitions`, `Favorites`) onto the Timeline.
    dragging_transition_item: Option<transitions_panel_ui::TransitionDragPayload>,
    /// Active drag payload from `Filters` (`Filters`, `Favorites`) onto the Timeline.
    dragging_filter_item: Option<filters_panel_ui::FilterDragPayload>,
    /// CapCut 10.0 `Font` picker popup state (search, `All`/`Commercial`, `Recently used`, `Presets`, stars).
    font_picker: font_catalog::FontPickerState,
    /// Active CapCut 10.0 `VECollectionView` marquee rubber-band multi-selection (`selectedBox`).
    media_marquee: Option<MediaMarqueeState>,
    /// Computed CapCut timeline drop target (main-track placeholder vs above-track cyan insert line).
    pending_timeline_drop: Option<TimelineDragTarget>,
    /// Snapped Timeline drop start time (seconds) while dragging `Default text` or a Text panel item.
    pending_text_drop_secs: Option<f64>,
    /// Timeline clip id driving the active `VideoPlaybackEngine` (`None` = Media bin preview).
    pub playback_clip_id: Option<u64>,
    /// Last requested paused Timeline still decode `(clip_id, phys_w, phys_h, src_ms)`.
    pub timeline_still_key: Option<(u64, u32, u32, i64)>,
    pub video_inspector_scroll_y: f32,
    pub video_inspector_tab_scroll_x: f32,
    pub audio_inspector_scroll_y: f32,
    pub project_inspector_scroll_y: f32,
    /// Last populated Timeline `(viewport_w, time_left_margin)` for CapCut `kWidthRatioForEmptyProject = 0.33` auto-zoom.
    pub(super) last_timeline_viewport_metrics: (f32, f32),
    pub track_more_menu_open: bool,
    pub track_more_target_track: usize,
    pub track_more_submenu: Option<usize>,
    pub track_more_anchor: Pos2,
    pub track_fold_menu_open: bool,
    pub track_fold_target_track: usize,
    pub track_fold_anchor: Pos2,
    pub timeline_scroll_x: f32,
    pub timeline_scroll_y: f32,
    pub timeline_max_scroll_y: f32,
    /// CapCut 10.0 `MainTimeLine.qml:445` / `QtQuick/Controls/Basic/ScrollBar.qml` vertical scrollbar
    /// auto-fade state (`0.0` at rest, `0.75` active -> `450ms` pause -> `200ms` fade to `0.0`).
    pub timeline_vscroll_opacity: f32,
    pub timeline_vscroll_active_prev: bool,
    pub timeline_vscroll_inactive_since: Option<f64>,
    /// Pre-input `timeline_scroll_y` captured when wheel or edge auto-scroll attempts vertical
    /// scrolling, consumed after `compute_timeline_track_stack_with_heights` clamps `scroll_y`.
    pub timeline_vscroll_pending_from: Option<f32>,
    /// Start timestamp of continuous CapCut edge auto-scroll (`MainTimeLine.qml:48` `scrollStartTimestamp`).
    pub timeline_auto_scroll_start: Option<f64>,
    /// CapCut 9.9 `MainTimeLineCanvasModelImpl` `0xaa3` (inverted so `Default` enables follow):
    /// set `true` while the user manually scrolls during playback (`0x591`), cleared when the
    /// playhead re-enters the viewport (`0x1826a7461`) or playback stops/restarts (`0x1826a740d`).
    pub timeline_follow_suppressed: bool,
    /// Active left (`true`) or right (`false`) edge trim drag on a Timeline clip `(clip_id, is_left)`.
    pub trimming_clip: Option<(u64, bool)>,
    /// Active left (`true`) or right (`false`) edge trim drag on a Timeline caption `(clip_id, is_left)`.
    pub trimming_caption: Option<(u64, bool)>,
    /// Pre-trim Timeline total duration captured on trim start, held in Player's white total
    /// timecode during active edge drag (`f_028`: `00:00:09:25 / 00:00:05:00`, `f_032`:
    /// `00:00:12:20 / 00:00:03:00`) and refreshed immediately upon release (`f_029`, `f_034`).
    pub trimming_pre_total_secs: Option<f64>,
    /// Pre-drag `clip.start_secs` captured on trim start (`VECreator.dll` `0x3f8` `orig_x / pps`).
    pub trimming_orig_start_secs: Option<f64>,
    /// Pre-drag `clip.trim_in_secs` captured on trim start (`VECreator.dll` `0x410` / `0x460`).
    pub trimming_orig_trim_in_secs: Option<f64>,
    /// Horizontal pointer grab offset (`press_x - cur_edge_x`) inside the trim handle so clicking
    /// inside the `6px` inner hotzone never jumps the clip edge (`MainTimeLineSegment.qml:1488`).
    pub trimming_grab_offset_x: f32,
    /// True while a Main Track left-edge trim defers magnetic compaction until mouse release
    /// (`VECreator.dll` `cutLeftPositionChanged` -> `cutLeftFinished`).
    pub trimming_defer_magnet: bool,
    /// Pre-drag snapshot of Main Track clips `(clip_id, start_secs, end_secs)` for linked overlay
    /// ripple shifts when `finish_main_track_trim_magnet` commits on release.
    pub trimming_pre_drag_main_clips: Vec<(u64, f64, f64)>,
    /// Active cyan vertical snap guide X during a Timeline clip edge trim (`Auto snapping`).
    pub trim_snap_line_x: Option<f32>,
    /// True while an active clip or caption edge trim is snapped onto `state.timeline_playhead_secs`,
    /// lighting up BOTH the playhead U-cap (`header_adsorb.svg`) and full `#00C1CD` stem.
    pub trim_snapped_to_playhead: bool,
    /// Active cyan vertical snap guide X during a Timeline caption edge trim (`Auto snapping`).
    pub caption_trim_snap_line_x: Option<f32>,
    /// Live CapCut 10.0 `MainTimeLineAxis` hover timestamp when `Preview axis (S)` is ON
    /// (previews frame & timecode in Player without moving `state.timeline_playhead_secs`).
    pub preview_axis_hover_secs: Option<f64>,
    pub preview_axis_last_audio_secs: Option<f64>,
    pub preview_axis_last_audio_at: f64,
    /// Suppresses Timeline yellow preview axis while cursor stays stationary after `Space`
    /// play/pause or playhead click/scrub (`t34_04`, `frame_049`: only re-activates on mouse move).
    pub timeline_preview_axis_suppressed: bool,
    pub timeline_preview_axis_last_pos: Option<Pos2>,
    /// Live CapCut `ResourceInfoView.qml:85-107` yellow `previewLine` (`#F2C921`) hover scrub
    /// `(asset_id, hover_secs)` on any hovered Media bin card (`Video`, `Photo`, or `Audio`) when `Preview axis` is ON.
    pub media_preview_axis_hover: Option<(u64, f64)>,
    /// Suppresses Media card yellow `previewLine` while cursor stays stationary after `Space`
    /// play/pause or card click/seek until the pointer actually moves (`>= 1px`) or re-enters.
    pub media_preview_axis_suppressed: bool,
    pub media_preview_axis_last_pos: Option<Pos2>,
    /// CapCut `VECreator.dll` `0x181ee9f5b -> 0x182011200` (`endPreviewOnGoing`): when the pointer
    /// leaves a paused Media card after hover-previewing with `Preview axis (S)` ON, Player returns
    /// immediately to `"Player-Timeline 01"` while keeping the card selected (`"1 items selected"`).
    pub media_preview_ended_by_hover: bool,
    /// Tracks whether the pointer hovered any Media card thumbnail on the previous frame so exiting
    /// a paused card immediately after `Space` pause or click (`rec_1797244791` `c_018 -> c_021`,
    /// while yellow `previewLine` is still suppressed) still triggers `endPreviewOnGoing()`.
    pub media_thumb_was_hovered: bool,
    /// CapCut 10.0 `LVToolTip` (`FusionUI.dll` `LVToolTip.qml:251-355`: `500ms` delay,
    /// `needFollowMouse: false`) timer state for Media bin truncated filenames & `+` button.
    pub media_lv_tooltip: Option<MediaDelayedTooltipState>,
    /// Last activity timestamp (`ui.input().time`) for CapCut `VECollectionView` `ScrollBar.vertical` auto-fade.
    pub media_grid_last_scroll_at: f64,
    /// Active drag grab offset inside the Media panel vertical scrollbar thumb.
    pub media_grid_scrollbar_drag_offset: Option<f32>,
    /// Timestamp-keyed still frame decode `(asset_id, phys_w, phys_h, secs_ms)` for Media preview
    /// so exiting the yellow `previewLine` restores the exact white `playLine` frame.
    pub media_preview_still_key: Option<(u64, u32, u32, i64)>,
    pub audio_scrub_worker: media_playback::AudioScrubWorker,
    /// True while the Timeline playhead is actively snapped (`header_adsorb.svg` cyan cap).
    pub playhead_adsorbed: bool,
    /// Active Timeline clip whose horizontal audio volume line (`SegmentKeyFrameAudioLine`) is being dragged.
    pub dragging_volume_clip_id: Option<u64>,
    /// Active Timeline clip whose Fade-in (`true`) or Fade-out (`false`) circular anchor is being dragged.
    pub dragging_fade_clip: Option<(u64, bool)>,
    /// Active intra-timeline clip body drag (horizontal slide + vertical track switch / overlay insert).
    dragging_timeline_clip: Option<TimelineClipDragState>,
    /// Active intra-timeline 2D caption clip drag (horizontal slide + stacked caption track switch/insert).
    dragging_timeline_caption: Option<TimelineCaptionDragState>,
    /// Active CapCut `MainTimeLine.qml` L604-768 marquee rubber-band multi-selection (`selectedBox`).
    timeline_marquee: Option<TimelineMarqueeState>,
    /// Active CapCut 10.0 `Select leftward ([)` / `Select rightward (])` group horizontal drag (`MainTimeLine.qml:892-996`).
    directional_group_drag: Option<DirectionalGroupDragState>,
    /// Persistent CapCut `cursor.pressed` state while holding/dragging the Timeline playhead cap, stem, or ruler.
    pub playhead_scrubbing: bool,
    pub playhead_scrub_last_x: Option<f32>,
    /// Tracks whether the playhead `<|>` hover cursor (`MainTimeLine.qml` `setHoverCursor`) is active.
    pub playhead_hover_cursor_active: bool,
    pub playhead_hover_last_pointer: Option<Pos2>,
    /// Copied Timeline clip(s) held in memory for `Copy` / `Cut` / `Paste` shortcuts (`Ctrl+C/X/V`).
    pub clipboard_clips: Vec<TimelineClip>,
    /// J/K/L shuttle speed multiplier (`0.0` = idle/normal, `-1/-2/-4` = reverse, `+2/+4` = fast forward).
    pub shuttle_speed: f32,
    /// Tracks Editor window fullscreen toggle state for `Ctrl+Shift+F` / `Ctrl+F` / `Esc`.
    pub fullscreen_active: bool,
    /// Active CapCut 10.0 Social Media Preview safe-area overlay (`PlayerSafeAreaViewModel`).
    pub player_safe_area: PlayerSocialSafeArea,
    /// Operator 5% / 10% title/action safe-area white guide frame (`PlayerSafeArea.qml:40-63`).
    pub player_operator_safe_area: bool,
    /// Active CapCut 10.0 Player playback quality (`previewQualityInfo`: Full / High / Medium / Low).
    pub player_quality: PlayerPlaybackQuality,
    /// Active CapCut 10.0 Player zoom percentage (`50%..=400%`, default `100%`).
    pub player_zoom: PlayerZoomPct,
    /// Currently open popup attached to the Player bottom control bar (mutually exclusive).
    pub player_bar_popup: Option<PlayerBarPopup>,
    /// Lazily rasterized CapCut 10.0 `144×256` portrait social safe-area masks
    /// (`[TikTok, YouTube Shorts, Instagram Reels]`, `360×640` RGBA + `#60000000` DropShadow).
    pub safe_area_mask_textures: [Option<egui::TextureHandle>; 3],
    /// Normalized viewport pan offset (`x, y in [-1.0..=1.0]`) driven by CapCut's `MiniMapView`
    /// when `player_zoom > 100%`; automatically resets to `(0, 0)` when `zoom <= 100%`.
    pub player_pan_norm: Vec2,
    /// Active CapCut 10.0 Player Fullscreen Preview mode (`Player.qml:938` `videoEntity.showFullScreen(true)`
    /// + floating `FullScreenToolBar.qml` over a pure `#000000` full-screen stage).
    pub player_fullscreen_active: bool,
    /// Saved OS window fullscreen state (`ba_full_screen`) before entering Player Fullscreen.
    pub player_fullscreen_prev_window_fs: bool,
    /// Timestamp (`ui.input().time`) of the latest pointer/key activity in Player Fullscreen for
    /// CapCut's `1000ms` (`VECreator.dll:0x1823ce92e`) `FullScreenToolBar` auto-hide timer.
    pub player_fullscreen_last_activity: f64,
    /// True while dragging the `FullScreenToolBar` seekbar (`FullScreenToolBar.qml:610`).
    pub player_fullscreen_seeking: bool,
    /// Active CapCut 10.0 `EditControl.qml` interactive transform drag (move / corner scale / rotate)
    /// and live cyan alignment snap guides (`EditPanel.qml:570-712`).
    player_edit_drag: Option<PlayerEditDragState>,
    /// Active CapCut `10.2.0.4372` `Stickers > Shapes > Custom` interactive Bezier Pen session.
    pub(super) custom_shape_pen: Option<custom_shape_pen::CustomShapePenState>,
    /// Active CapCut 10.0 `EditControl.qml` interactive Player caption drag (move / corner scale /
    /// left-right vertical pill wrap-width resize / rotate) with cyan alignment snap guides.
    player_caption_edit_drag: Option<PlayerCaptionEditDragState>,
    /// CapCut 10.0 Timeline Clip right-click context menu (`306×955`, 33 items, 6 submenus).
    pub tl_clip_ctx_menu: TimelineClipContextMenuState,
    /// Attributes captured via `Copy attributes` (`Ctrl+Shift+C`) for `Paste attributes` (`Ctrl+Shift+V`).
    pub copied_clip_attributes: Option<::timeline::CopiedClipAttributes>,
    /// Modal state for `Paste attributes` (`PasteSegmentAttribute.qml`).
    pub paste_attrs_modal: PasteAttributesModalState,
    /// Floating panel state for local `EditPilot` assistant.
    pub editpilot_panel: EditPilotPanelState,
    /// Modal state for `AI extend` (FFmpeg video extension).
    pub ai_extend_modal: AiExtendModalState,
    pub ai_extend_busy: bool,
    /// Modal state for `Edit > Crop`.
    pub crop_clip_modal: CropClipModalState,
    /// CapCut 10.1 Timeline Ruler & Clip Marker interactive UI (`TimelineTimeMarkItem.qml` + `TimeMarkEditDialog.qml`).
    pub marker_ui: marker_ui::TimelineMarkerUiState,
    /// Modal state for `Generate audio`.
    pub generate_audio_modal: GenerateAudioModalState,
    pub generate_audio_busy: bool,
    /// Modal state for `Save preset` + persisted user presets (`clip_presets.json`).
    pub save_preset_modal: SavePresetModalState,
    pub saved_clip_presets: Vec<::timeline::SavedClipPreset>,
    pub clip_presets_loaded: bool,
    /// Modal state for `Trim clip` (`MaterialReplacementEditorView.qml`).
    pub trim_clip_modal: TrimClipModalState,
    /// Timeline clip IDs whose inline variable speed curve overlay is expanded (`Show variable speed animation`).
    pub expanded_speed_curve_clips: Vec<u64>,
    /// True while a background `Render >` FFmpeg pre-render task is running.
    pub prerender_busy: bool,
    pub tl_ctx_async_tx: Option<mpsc::Sender<TimelineContextAsyncResult>>,
    pub tl_ctx_async_rx: Option<mpsc::Receiver<TimelineContextAsyncResult>>,
    /// Async channel, content-addressed FFmpeg cache, live progress, and render caches for
    /// CapCut 10.0's `Video > Basic` Inspector (all 18 sections).
    pub video_fx_async_tx: Option<mpsc::Sender<VideoFxAsyncEvent>>,
    pub video_fx_async_rx: Option<mpsc::Receiver<VideoFxAsyncEvent>>,
    pub video_fx_cache: HashMap<(u64, u64), std::path::PathBuf>,
    pub video_fx_in_flight: HashSet<(u64, u64)>,
    pub video_fx_progress: HashMap<u64, (String, u8)>,
    /// Per-clip cooperative cancellation flags for combined `Video > Basic` FFmpeg workers.
    pub video_fx_cancel_flags: HashMap<u64, Arc<std::sync::atomic::AtomicBool>>,
    /// Failed `clip_id -> sig` combined VideoFx records (surfaced by `Make video clearer` Retry).
    pub video_fx_failed: HashMap<u64, u64>,
    /// Live 1-decimal `Video > Basic > Stabilize` analysis progress per `clip_id` (`0.0..=100.0`).
    pub stabilize_progress_pct: HashMap<u64, f32>,
    /// Clips whose `Stabilize` job is queued (`Waiting`, `0%` ring) behind another active visual
    /// task (e.g. `Enhance quality`) on the same clip, matching CapCut `10.1.0.4336`.
    pub stabilize_queued_clips: HashSet<u64>,
    /// Cached level-independent `StabilizeTrajectory` keyed by `clip.stabilize_motion_signature`.
    pub stabilize_trajectories: HashMap<u64, ::timeline::StabilizeTrajectory>,
    /// Active `motion_sig` currently being analyzed by FFmpeg `vidstabdetect`.
    pub stabilize_in_flight: HashSet<u64>,
    /// `motion_sig` keys whose cached `.trf` file has already been checked off-thread so missing
    /// files never hit NTFS stat on every frame.
    pub stabilize_trf_checked: HashSet<u64>,
    pub(crate) stabilize_trf_tx: Option<mpsc::Sender<(u64, Option<::timeline::StabilizeTrajectory>)>>,
    pub(crate) stabilize_trf_rx: Option<mpsc::Receiver<(u64, Option<::timeline::StabilizeTrajectory>)>>,
    /// Per-clip cancellation flags for active `Stabilize` background workers.
    pub stabilize_cancel_flags: HashMap<u64, Arc<std::sync::atomic::AtomicBool>>,
    /// Live CapCut 10.0 `Video > Basic > Enhance quality` phase per `clip_id`
    /// (`Waiting` -> `Enhancing(0.0..=100.0)`).
    pub enhance_quality_progress: HashMap<u64, ::timeline::EnhanceQualityPhase>,
    /// Clips whose `Enhance quality` job is queued (`Waiting`) behind an already-running
    /// `Stabilize` job on the same clip.
    pub enhance_quality_queued_clips: HashSet<u64>,
    /// Active `(clip_id, eq_sig)` enhance-quality FFmpeg passes in flight.
    pub enhance_quality_in_flight: HashSet<(u64, u64)>,
    /// Per-clip cancellation flags for active `Enhance quality` background workers.
    pub enhance_quality_cancel_flags: HashMap<u64, Arc<std::sync::atomic::AtomicBool>>,
    /// Cached enhanced media path keyed by `clip.enhance_quality_signature(&asset.path)`.
    pub enhance_quality_cache: HashMap<u64, std::path::PathBuf>,
    /// Failed `clip_id -> eq_sig` Enhance quality records (surfaced by `Make video clearer` Retry).
    pub enhance_quality_failed: HashMap<u64, u64>,
    /// Live CapCut 10.0 `Video > Remove BG > Auto removal` phase per `clip_id`
    /// (`Queued` -> `DownloadingModel(1..=10)` -> `Processing(1..=99)`).
    pub auto_removal_progress: HashMap<u64, ::timeline::AutoRemovalPhase>,
    /// Smooth 1-decimal percentage (`0.0..=99.9`) per `clip_id` for CapCut `10.1.0.4336`'s
    /// `"Applying Auto cutout... 38.6%"` timeline clip pill and toolbar progress ring.
    pub auto_removal_progress_exact: HashMap<u64, f32>,
    /// Active `(clip_id, rmbg_sig)` neural auto-removal passes currently running.
    pub auto_removal_in_flight: HashSet<(u64, u64)>,
    /// Per-clip cooperative cancellation flags for active `Auto removal` background workers.
    pub auto_removal_cancel_flags: HashMap<u64, Arc<std::sync::atomic::AtomicBool>>,
    /// Cached matted media path keyed by `clip.auto_removal_signature(&asset.path, stroke)`.
    pub auto_removal_cache: HashMap<u64, std::path::PathBuf>,
    /// Cached RGBA cutout textures for Photo clips keyed by `(clip_id, rmbg_sig)`.
    pub auto_removal_photo_textures: HashMap<(u64, u64), egui::TextureHandle>,
    /// Cached RGBA cutout `ColorImage` buffers for Photo clips keyed by `(clip_id, rmbg_sig)`
    /// so real-time `Auto adjust` & Blend compositing preserve cutout alpha at full resolution.
    pub auto_removal_photo_images: HashMap<(u64, u64), Arc<egui::ColorImage>>,
    /// Live CapCut `10.1.0.4336` `Video > Remove BG > Custom removal` phase per `clip_id`
    /// (`Queued` -> `Processing(1..=99)` -> `"Processing XX%"`).
    pub custom_removal_progress: HashMap<u64, ::timeline::AutoRemovalPhase>,
    /// Active `(clip_id, mask_sig)` custom removal propagation jobs currently running.
    pub custom_removal_in_flight: HashSet<(u64, u64)>,
    /// Per-clip cooperative cancellation flags for active `Custom removal` workers.
    pub custom_removal_cancel_flags: HashMap<u64, Arc<std::sync::atomic::AtomicBool>>,
    /// Cached zero-reencode `.gray` video mask streams keyed by `clip.custom_removal_mask_signature`.
    pub custom_removal_video_masks:
        HashMap<u64, (auto_removal_engine::AutoRemovalMaskMeta, std::path::PathBuf)>,
    /// Cached RGBA cutout `.png` paths for Photo clips keyed by `mask_sig`.
    pub custom_removal_photo_paths: HashMap<u64, std::path::PathBuf>,
    /// Cached RGBA cutout textures for Photo clips keyed by `(clip_id, mask_sig)`.
    pub custom_removal_photo_textures: HashMap<(u64, u64), egui::TextureHandle>,
    /// Cached RGBA cutout `ColorImage` buffers for Photo clips keyed by `(clip_id, mask_sig)`.
    pub custom_removal_photo_images: HashMap<(u64, u64), Arc<egui::ColorImage>>,
    /// Live Player zero-reencode alpha-cutout textures per `clip_id` (`(cache_key, TextureHandle)`).
    pub custom_removal_alpha_textures: HashMap<u64, (u64, egui::TextureHandle)>,
    /// Interactive anchor frame cache for sub-5ms `Smart brush`/`Smart eraser`/`Brush`/`Eraser` preview.
    pub custom_removal_live_anchor: Option<CustomRemovalLiveAnchor>,
    /// Live CapCut 10.0 `Audio > Basic > Normalize loudness` EBU R128 analysis progress (`0..=100%`).
    pub normalize_loudness_progress: HashMap<u64, u8>,
    /// Cached EBU R128 integrated loudness (LUFS) keyed by `clip.loudness_analysis_signature`.
    pub normalize_loudness_cache: HashMap<u64, f32>,
    /// Active `(sig, cancel_flag)` loudness analysis workers per `clip_id`.
    pub normalize_loudness_in_flight: HashMap<u64, (u64, Arc<std::sync::atomic::AtomicBool>)>,
    /// Failed `clip_id -> sig` loudness analysis records (surfaced by `Make volume consistent` Retry).
    pub normalize_loudness_failed: HashMap<u64, u64>,
    pub normalize_loudness_tx: Option<mpsc::Sender<loudness_normalize_worker::LoudnessAsyncEvent>>,
    pub normalize_loudness_rx: Option<mpsc::Receiver<loudness_normalize_worker::LoudnessAsyncEvent>>,
    /// Live CapCut 10.0 `Audio > Basic > Enhance voice` processing progress (`0.0..=99.9%`).
    pub enhance_voice_progress: HashMap<u64, f32>,
    /// Cached enhanced 48 kHz PCM WAV path keyed by `clip.enhance_voice_signature(&asset.path)`.
    pub enhance_voice_cache: HashMap<u64, std::path::PathBuf>,
    /// Cached waveform peaks extracted from each enhanced voice WAV, keyed by `enhance_voice_signature`.
    pub enhance_voice_waveforms: HashMap<u64, Vec<f32>>,
    /// Active `(sig, cancel_flag)` Enhance voice FFmpeg workers per `clip_id`.
    pub enhance_voice_in_flight: HashMap<u64, (u64, Arc<std::sync::atomic::AtomicBool>)>,
    /// Failed `clip_id -> sig` Enhance voice records (surfaced by `Make voice clearer` Retry).
    pub enhance_voice_failed: HashMap<u64, u64>,
    pub enhance_voice_tx: Option<mpsc::Sender<enhance_voice_worker::EnhanceVoiceAsyncEvent>>,
    pub enhance_voice_rx: Option<mpsc::Receiver<enhance_voice_worker::EnhanceVoiceAsyncEvent>>,
    /// Cached denoised 48 kHz PCM WAV path keyed by `clip.reduce_noise_signature(&asset.path)`.
    pub reduce_noise_cache: HashMap<u64, std::path::PathBuf>,
    /// Cached waveform peaks extracted from each `Reduce noise` WAV, keyed by `reduce_noise_signature`.
    pub reduce_noise_waveforms: HashMap<u64, Vec<f32>>,
    /// Active `(sig, cancel_flag)` Reduce noise workers per `clip_id`.
    pub reduce_noise_in_flight: HashMap<u64, (u64, Arc<std::sync::atomic::AtomicBool>)>,
    /// Failed `clip_id -> sig` Reduce noise records (surfaced by `Make volume consistent` Retry).
    pub reduce_noise_failed: HashMap<u64, u64>,
    pub reduce_noise_tx: Option<mpsc::Sender<reduce_noise_worker::ReduceNoiseAsyncEvent>>,
    pub reduce_noise_rx: Option<mpsc::Receiver<reduce_noise_worker::ReduceNoiseAsyncEvent>>,
    /// Live CapCut 10.0 `Audio > Basic > Isolate voice` processing progress (`0.0..=99.9%`).
    pub isolate_voice_progress: HashMap<u64, f32>,
    /// Cached isolated 48 kHz PCM WAV path keyed by `clip.isolate_voice_signature(&asset.path)`
    /// (populated for BOTH `Keep vocal` and `Remove vocal` in a single neural separation pass).
    pub isolate_voice_cache: HashMap<u64, std::path::PathBuf>,
    /// Cached waveform peaks extracted from each `Isolate voice` WAV, keyed by `isolate_voice_signature`.
    pub isolate_voice_waveforms: HashMap<u64, Vec<f32>>,
    /// Active `(stem_sig, cancel_flag)` Isolate voice workers per `clip_id`.
    pub isolate_voice_in_flight: HashMap<u64, (u64, Arc<std::sync::atomic::AtomicBool>)>,
    pub isolate_voice_tx: Option<mpsc::Sender<isolate_voice_worker::IsolateVoiceAsyncEvent>>,
    pub isolate_voice_rx: Option<mpsc::Receiver<isolate_voice_worker::IsolateVoiceAsyncEvent>>,
    /// Live CapCut 10.0 `Audio > Basic > Audio translator` processing progress (`0.0..=99.9%`).
    pub audio_translator_progress: HashMap<u64, f32>,
    /// Cached dubbed 48 kHz PCM WAV path keyed by `clip.audio_translator_signature(&asset.path)`.
    pub audio_translator_cache: HashMap<u64, std::path::PathBuf>,
    /// Cached waveform peaks extracted from each dubbed WAV, keyed by `audio_translator_signature`.
    pub audio_translator_waveforms: HashMap<u64, Vec<f32>>,
    /// Active `(sig, cancel_flag)` Audio translator workers per `clip_id`.
    pub audio_translator_in_flight: HashMap<u64, (u64, Arc<std::sync::atomic::AtomicBool>)>,
    pub audio_translator_tx:
        Option<mpsc::Sender<audio_translator_worker::AudioTranslatorAsyncEvent>>,
    pub audio_translator_rx:
        Option<mpsc::Receiver<audio_translator_worker::AudioTranslatorAsyncEvent>>,
    /// CapCut 10.0 `"Credits will be consumed"` confirmation modal state (`f_090.png`).
    pub audio_translator_confirm_open: bool,
    /// Persistent `"Don't ask again"` toggle inside the `"Credits will be consumed"` dialog.
    pub audio_translator_dont_ask_again: bool,
    /// Expiry timestamp for CapCut 10.0's floating white `"Translation completed"` toast (`f_115.png`).
    pub audio_translator_toast_until: Option<f64>,
    /// Last seen per-clip `auto_removal_signature` for automatic still/scrub invalidation.
    pub timeline_clip_rmbg_sigs: HashMap<u64, Option<u64>>,
    /// Snapshot of `state.current_remove_bg_stroke_style()` synced every frame for cache lookups.
    pub active_remove_bg_stroke: ::timeline::AutoRemovalStrokeStyle,
    /// CapCut 10.0 `TaskCenterComboBox.qml` recently completed feature `(label, completed_at_secs)`
    /// held for 3.0s (`"Stabilize applied"`) before returning Player header to `"Player-Timeline 01"`.
    pub task_center_last_finished: Option<(String, f64)>,
    /// Clip ID associated with `task_center_last_finished` for the `TaskCenterPanel.qml` section header.
    pub task_center_last_finished_clip_id: Option<u64>,
    /// Highlighted `groupID` (`clip_id`) inside `TaskCenterPanel.qml` (`root.selectGroup`).
    pub task_center_selected_group: Option<u64>,
    /// True while CapCut 10.0 `TaskCenterPanel.qml` dropdown is open beneath the Player header.
    pub task_center_popup_open: bool,
    pub video_fx_photo_textures: HashMap<(u64, u64), egui::TextureHandle>,
    pub video_fx_photo_images: HashMap<(u64, u64), Arc<egui::ColorImage>>,
    pub timeline_clip_fx_sigs: HashMap<u64, Option<u64>>,
    pub relight_saved_presets: Vec<::timeline::RelightPresetRecord>,
    pub relight_presets_loaded: bool,
    pub canvas_pattern_textures: HashMap<usize, egui::TextureHandle>,
    pub canvas_brand_textures: HashMap<String, egui::TextureHandle>,
    pub blend_composite_cache: Option<(u64, (u64, u64), egui::TextureHandle)>,
    pub auto_adjust_textures: HashMap<u64, (u64, u8, egui::TextureHandle)>,
    /// Cached `LensIIColorMatch` reference feature keyed by `(ref_path, file_sig)`.
    pub color_match_ref_feature: Option<(String, u64, Option<::timeline::ColorMatchFeature>)>,
    /// Per-clip cached dual-strength `33x33x33` `ColorMatchLut` keyed by `(media_id, ref_sig, auto_adj_key)`.
    pub color_match_luts: HashMap<u64, (u64, u64, u16, ::timeline::ColorMatchLut)>,
    /// Per-clip cached RGBA texture after `Auto adjust` + `Color match` keyed by combined signature.
    pub color_match_textures: HashMap<u64, (u64, egui::TextureHandle)>,
    pub auto_removal_alpha_textures: HashMap<u64, (u64, egui::TextureHandle)>,
    pub auto_removal_mask_cache:
        HashMap<String, Option<(auto_removal_engine::AutoRemovalMaskMeta, std::path::PathBuf)>>,
    pub timeline_clip_images: HashMap<u64, (u64, u64, Arc<egui::ColorImage>)>,
    pub media_photo_images: HashMap<u64, Arc<egui::ColorImage>>,
    pub media_photo_image_in_flight: HashSet<u64>,
    pub media_photo_image_failed: HashSet<u64>,
    pub(crate) media_photo_image_tx: Option<mpsc::Sender<(u64, Option<egui::ColorImage>)>>,
    pub(crate) media_photo_image_rx: Option<mpsc::Receiver<(u64, Option<egui::ColorImage>)>>,
    pub blend_frame_gen: u64,
    /// Background reversed-audio pre-warm channel populated when reopening a saved project.
    pub(crate) reverse_prewarm_rx: Option<mpsc::Receiver<(u64, std::path::PathBuf)>>,
    basic_fx_gizmo_drag: Option<BasicFxGizmoDrag>,
}

/// Interactive working-resolution anchor cache for `Video > Remove BG > Custom removal`
/// Player brushing (`Smart brush`, `Smart eraser`, `Brush`, `Eraser`).
pub struct CustomRemovalLiveAnchor {
    pub clip_id: u64,
    pub source_path: String,
    pub anchor_bucket_ms: u64,
    pub w: u32,
    pub h: u32,
    pub rgb: Vec<u8>,
    pub neural_prior: Option<Vec<u8>>,
    pub live_mask: Vec<u8>,
    pub mask_sig: u64,
    pub overlay_tex: Option<(u64, egui::TextureHandle)>,
}

/// Active interactive drag mode for expanded `Video > Basic` / `Remove BG` Player overlays.
#[derive(Debug, Clone, Copy, PartialEq)]
enum BasicFxGizmoDrag {
    AiRemoveBrush,
    CustomRemovalBrush,
    CameraRoiMove { offset: Vec2 },
    CameraRoiResize,
    RelightLight(usize),
}

/// Active scale corner dot in CapCut 10.0 `EditControl.qml` (`dotRT`, `dotLB`, `dotRB`; `dotLT` is delete `×`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlayerEditCorner {
    Rt,
    Lb,
    Rb,
}

impl PlayerEditCorner {
    /// True for NW-SE diagonal (`dotRB` -> `+45° + clip_rot`), false for NE-SW (`dotRT`/`dotLB` -> `-45° + clip_rot`).
    /// Exact match to `EditControl.qml:1439-1446` (`_diagNWSE`) & `:1542`.
    #[must_use]
    const fn is_diag_nwse(self) -> bool {
        matches!(self, Self::Rb)
    }
}

/// Active cyan (`#00C1CD`) `1px` magnetic snap guide lines (`EditPanel.qml:579-711`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct PlayerEditSnapGuides {
    line_l: bool,
    line_r: bool,
    line_t: bool,
    line_b: bool,
    line_v: bool,
    line_h: bool,
}

/// Active handle on CapCut `10.2.0.4372` `ContourVectorView` Shape gizmo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShapeGizmoHandle {
    /// `0` = TL, `1` = TR, `2` = BR, `3` = BL.
    Corner(u8),
    /// `0` = Top, `1` = Right, `2` = Bottom, `3` = Left.
    Edge(u8),
    /// `0` = TL, `1` = TR, `2` = BR, `3` = BL interior corner-radius dot.
    CornerRadius(u8),
    /// `0` = Start (`P0`), `1` = End (`P1`) endpoint handle for two-point `Line` / `Arrow` (`isTwoPointsLine`).
    LineEndpoint(u8),
}

/// Active hovered/dragged handle returned by `update_player_edit_control_interaction`.
#[derive(Debug, Clone, Copy, PartialEq)]
enum PlayerEditHoverTarget {
    ScaleCorner(PlayerEditCorner, f32),
    ShapeHandle(ShapeGizmoHandle, f32),
}

/// Active interaction mode inside CapCut 10.0 `EditControl.qml` + `ContourVectorView`.
#[derive(Debug, Clone)]
enum PlayerEditDragMode {
    Move {
        grab_offset: Vec2,
        press_pos: Pos2,
        moved: bool,
    },
    Scale {
        corner: PlayerEditCorner,
        start_pos: Pos2,
        center_pos: Pos2,
        offset_pos: Vec2,
        overturn: Vec2,
        start_scale_x: f32,
        start_scale_y: f32,
        moved: bool,
    },
    Rotate {
        center_pos: Pos2,
        last_vec: Vec2,
        base_deg: f32,
        unwrapped_delta_deg: f32,
        moved: bool,
    },
    ShapeResizeCorner {
        corner_idx: u8,
        center_pos: Pos2,
        start_w_px: f32,
        start_h_px: f32,
        scale_x_ratio: f32,
        scale_y_ratio: f32,
        lock_aspect: bool,
        moved: bool,
    },
    ShapeResizeEdge {
        edge_idx: u8,
        center_pos: Pos2,
        scale_x_ratio: f32,
        scale_y_ratio: f32,
        moved: bool,
    },
    ShapeCornerRadius {
        corner_idx: u8,
        per_corner: bool,
        moved: bool,
    },
    ShapeLineEndpoint {
        endpoint_idx: u8,
        anchor_screen: Pos2,
        scale_x_ratio: f32,
        scale_y_ratio: f32,
        moved: bool,
    },
}

/// Persistent drag state for CapCut 10.0 Player canvas transform manipulation (`EditControl.qml`).
#[derive(Debug, Clone)]
struct PlayerEditDragState {
    clip_id: u64,
    undo_snapshot: Vec<TimelineClip>,
    mode: PlayerEditDragMode,
    guides: PlayerEditSnapGuides,
}

/// Active interaction mode for a Player Caption selection box (`EditControl.qml` text/subtitle gizmo).
#[derive(Debug, Clone)]
enum PlayerCaptionDragMode {
    Move {
        grab_offset: Vec2,
        press_pos: Pos2,
        moved: bool,
    },
    Scale {
        corner: PlayerEditCorner,
        start_pos: Pos2,
        center_pos: Pos2,
        offset_pos: Vec2,
        overturn: Vec2,
        start_scale: f32,
        moved: bool,
    },
    WrapWidth {
        is_left: bool,
        start_pos: Pos2,
        start_center_norm: [f32; 2],
        start_width_px: f32,
        start_scale: f32,
        rot_deg: f32,
        alt_symmetric: bool,
        moved: bool,
    },
    Rotate {
        center_pos: Pos2,
        last_vec: Vec2,
        base_deg: f32,
        unwrapped_delta_deg: f32,
        moved: bool,
    },
}

/// Hovered caption resize handle in the Player (`EditControl.qml`: corner dot `±45°` or side width pill `0°`).
#[derive(Debug, Clone, Copy, PartialEq)]
enum PlayerCaptionHoverHandle {
    Corner(PlayerEditCorner, f32),
    SideWidth(bool, f32),
}

/// Persistent drag state for CapCut 10.0 Player caption move / corner scale / wrap-width / rotate.
#[derive(Debug, Clone)]
struct PlayerCaptionEditDragState {
    clip_id: u64,
    undo_style: ::timeline::CaptionStyle,
    undo_clips: Vec<::timeline::CaptionClip>,
    mode: PlayerCaptionDragMode,
    guides: PlayerEditSnapGuides,
}

/// Computed drop target for intra-timeline 2D caption drag (`ExistingLane` vs `InsertLane` cyan line).
#[derive(Debug, Clone, Copy, PartialEq)]
enum TimelineCaptionDragTarget {
    ExistingLane {
        lane: usize,
        snap_line_x: Option<f32>,
    },
    InsertLane {
        insert_lane: usize,
        insert_line_y: f32,
        snap_line_x: Option<f32>,
    },
}

impl TimelineCaptionDragTarget {
    #[must_use]
    const fn snap_line_x(self) -> Option<f32> {
        match self {
            Self::ExistingLane { snap_line_x, .. } | Self::InsertLane { snap_line_x, .. } => {
                snap_line_x
            }
        }
    }
}

/// Active intra-timeline 2D caption drag state (`MainTimeLineSegment.qml:888-911` + stacked caption lanes).
#[derive(Debug, Clone)]
struct TimelineCaptionDragState {
    clip_id: u64,
    clip_ids: Vec<u64>,
    orig_lane: usize,
    orig_start_secs: f64,
    press_pos: Pos2,
    active: bool,
    float_dx_px: f32,
    float_dy_px: f32,
    commit_delta_secs: f64,
    target: Option<TimelineCaptionDragTarget>,
}

/// A Media card press recorded in `show_media_panel` that turns into a drag-out once the pointer
/// moves `>= 6px` (unselected card / right button) or leaves the card (selected card scrubbing).
#[derive(Debug, Clone, Copy)]
pub struct MediaDragCandidate {
    pub media_id: u64,
    pub press_pos: Pos2,
}

/// Active intra-timeline 2D clip drag state (`MainTimeLineSegment.qml:888-911` +
/// `MainTimeLineCanvasModelImpl::dragSegmentPositionInCanvasChanged`): supports BOTH single-clip
/// and multi-selected 2D free-float drag in `Select (A)` mode (`6px` threshold, left-of-`00:00`
/// visual float with `0.0` commit clamp, all-edge multi-clip snapping, Main Track gray placeholders
/// vs Overlay Track `#2E2E2E` highlight vs `1.5px #004D52` horizontal track-insertion line).
#[derive(Debug, Clone)]
struct TimelineClipDragState {
    clip_id: u64,
    clip_ids: Vec<u64>,
    grab_offset_x: f32,
    grab_offset_y: f32,
    orig_clip_h: f32,
    press_pos: Pos2,
    active: bool,
    float_dx_px: f32,
    float_dy_px: f32,
    commit_delta_secs: f64,
    float_rect: Rect,
    target: Option<TimelineDragTarget>,
}

/// Active CapCut 10.0 `VECollectionView` marquee rubber-band multi-selection (`selectedBox`,
/// `4px` move threshold, `LVColor.White0A` fill / `LVColor.White1A` border, `r=2`, `Ctrl` additive).
#[derive(Debug, Clone)]
struct MediaMarqueeState {
    start_pos: Pos2,
    start_scroll_y: f32,
    current_pos: Pos2,
    active: bool,
    additive: bool,
    base_selection: Vec<u64>,
}

/// Target identity for CapCut 10.0 `LVToolTip` (`FusionUI.dll` `LVToolTip.qml:251-355`:
/// `delayShowTimer.interval = 500ms`, `needFollowMouse: false`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaDelayedTooltipKind {
    /// Truncated Media card filename below thumbnail (`MediaInfoView.qml:820-824`).
    Filename(u64),
    /// Hover `18×18` cyan `+` `"Add to track"` button (`ResourceInfoView.qml:521-534`).
    AddToTrack(u64),
}

/// Persistent hover-delay state for CapCut `LVToolTip` in the Media panel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MediaDelayedTooltipState {
    pub kind: MediaDelayedTooltipKind,
    pub entered_at: f64,
    pub anchor_pos: Pos2,
    pub shown: bool,
}

/// Active CapCut `MainTimeLine.qml` L604-768 marquee box multi-selection (`selectedBox`, `4px` move
/// threshold, live `boxSelectMouseDrag`, `Ctrl` additive mode, `bottomAdsorb` auto-scroll guard).
#[derive(Debug, Clone)]
struct TimelineMarqueeState {
    start_time_x: f32,
    start_screen_y: f32,
    start_scroll_y: f32,
    started_in_bottom_adsorb: bool,
    additive: bool,
    base_selection: Vec<u64>,
    base_caption_selection: Vec<u64>,
    active: bool,
    current_rect: Rect,
}

/// Active CapCut 10.0 horizontal multi-clip group drag (`Select leftward ([)`, `Select rightward (])` —
/// `MainTimeLine.qml:892-996`, `6px` threshold, `Y` locked to `lastInNull.y`).
/// Keeps `state.timeline_clips` intact mid-drag while floating all dragged clips horizontally above
/// Main Track dark gray rounded placeholders (`MainTimeLineHighlightTipsSegment.qml`) with snapping,
/// committing cleanly ONCE on release.
#[derive(Debug, Clone)]
struct DirectionalGroupDragState {
    press_pos: Pos2,
    drag_dx_px: f32,
    commit_delta_secs: f64,
    snap_line_x: Option<f32>,
    clip_ids: Vec<u64>,
    active: bool,
}

impl EditorUiState {
    /// Creates a fresh `EditorUiState` initialized with persisted or preserved keyboard shortcuts.
    #[must_use]
    pub fn with_shortcuts(shortcuts_state: crate::shortcuts_dialog::ShortcutsState) -> Self {
        Self {
            shortcuts_state,
            ..Self::default()
        }
    }

    /// Hydrates thumbnails, 12-tile filmstrips, 64-tile timeline atlases, 2,100 Hz PCM waveforms,
    /// scrub caches, and reversed audio for every media asset inside a reopened saved project.
    pub(crate) fn hydrate_reopened_project(
        &mut self,
        state: &EditorWorkspaceState,
        ctx: &egui::Context,
    ) {
        if !state.imported_media.is_empty() {
            let tx = self.media_import_sender();
            let reqs: Vec<_> = state
                .imported_media
                .iter()
                .map(|m| {
                    (
                        m.id,
                        std::path::PathBuf::from(&m.path),
                        m.kind,
                        m.duration_secs,
                        m.width,
                        m.height,
                    )
                })
                .collect();
            let job_map = media_import::hydrate_existing_media_async(reqs, tx, ctx.clone());
            for (job_id, asset_id) in job_map {
                self.media_import_jobs.insert(job_id, asset_id);
            }
        }
        reverse_worker::prewarm_reversed_audio_for_loaded_project(state, self, ctx.clone());
        self.timeline_still_key = None;
        self.timeline_seek_dirty = true;
    }

    fn show_toast(&mut self, msg: impl Into<String>, now: f64) {
        self.status_toast = Some((msg.into(), now));
    }

    pub(super) fn timeline_viewport_metrics(&self) -> (f32, f32) {
        let (vp_w, left_m) = self.last_timeline_viewport_metrics;
        if vp_w >= 60.0 {
            (vp_w, left_m)
        } else {
            (722.0, 50.0)
        }
    }

    fn show_timeline_toast(&mut self, msg: impl Into<String>, now: f64) {
        self.timeline_toast = Some((msg.into(), now));
    }

    /// Immediately stops any running playback engine (killing `ffmpeg` pipes in `< 0.1ms`).
    fn stop_playback(&mut self) {
        if let Some(mut pb) = self.playback.take() {
            pb.stop_nonblocking();
        }
        if let Some(mut tpb) = self.timeline_playback.take() {
            tpb.stop_nonblocking();
        }
        self.playback_clip_id = None;
    }

    /// Uploads a decoded frame into `player_live_texture`, reusing the GPU texture handle for the same asset.
    fn upload_player_frame(&mut self, ctx: &egui::Context, asset_id: u64, frame_img: egui::ColorImage) {
        match self.player_live_texture {
            Some((id, ref mut tex)) if id == asset_id => {
                tex.set(frame_img, egui::TextureOptions::LINEAR);
            }
            _ => {
                let tex = ctx.load_texture(
                    format!("ed_player_live_{asset_id}"),
                    frame_img,
                    egui::TextureOptions::LINEAR,
                );
                self.player_live_texture = Some((asset_id, tex));
            }
        }
    }

    /// Uploads a decoded frame into a specific Timeline clip's live texture slot, reusing its GPU
    /// texture handle in-place. When `mirror_to_primary` is true, clones the cheap `Arc`-backed
    /// handle into `player_live_texture` with zero extra GPU upload for cover/export consumers.
    /// When `keep_cpu_image` is false (no active Blend / Auto adjust / Color match / Remove BG),
    /// skips the multi-megabyte CPU `ColorImage` clone and drops any stale CPU copy immediately.
    pub(super) fn upload_timeline_clip_frame(
        &mut self,
        ctx: &egui::Context,
        clip_id: u64,
        asset_id: u64,
        frame_img: egui::ColorImage,
        mirror_to_primary: bool,
        keep_cpu_image: bool,
    ) {
        self.blend_frame_gen = self.blend_frame_gen.wrapping_add(1);
        if keep_cpu_image {
            self.timeline_clip_images
                .insert(clip_id, (asset_id, self.blend_frame_gen, Arc::new(frame_img.clone())));
        } else {
            self.timeline_clip_images.remove(&clip_id);
        }
        let handle = match self.timeline_clip_textures.get_mut(&clip_id) {
            Some((id, tex)) if *id == asset_id => {
                tex.set(frame_img, egui::TextureOptions::LINEAR);
                tex.clone()
            }
            _ => {
                let tex = ctx.load_texture(
                    format!("ed_tl_clip_live_{clip_id}"),
                    frame_img,
                    egui::TextureOptions::LINEAR,
                );
                let cloned = tex.clone();
                self.timeline_clip_textures.insert(clip_id, (asset_id, tex));
                cloned
            }
        };
        if mirror_to_primary {
            self.player_live_texture = Some((asset_id, handle));
        }
    }

    /// Ensures `asset` has a 1:1 physical-pixel Lanczos-3 scrub cache matching the Player canvas.
    fn ensure_asset_scrub_cache(&mut self, asset: &ImportedMediaAsset, ctx: egui::Context) {
        let target_phys = if self.player_canvas_phys_size.0 >= 2 && self.player_canvas_phys_size.1 >= 2 {
            media_playback::compute_viewport_playback_dimensions(
                asset.width,
                asset.height,
                self.player_canvas_phys_size.0,
                self.player_canvas_phys_size.1,
            )
        } else {
            self.player_target_phys_size
        };
        self.scrub_cache.ensure_cached(asset, target_phys, ctx);
    }

    /// Synchronously swaps in the nearest cached scrub frame for `asset_id` at `target_secs`.
    /// Returns `true` when covered by `ScrubCacheManager` (avoiding redundant GPU uploads for the same frame).
    fn apply_cached_scrub_frame(
        &mut self,
        ctx: &egui::Context,
        asset_id: u64,
        target_secs: f64,
        max_delta_secs: f64,
    ) -> bool {
        let Some((cache_gen, frame_idx, cache_t, _)) = self
            .scrub_cache
            .lookup_nearest_key_with_delta(asset_id, target_secs, max_delta_secs)
        else {
            return false;
        };
        let same_frame_loaded = self.last_scrub_frame_key == Some((asset_id, cache_gen, frame_idx))
            && self
                .player_live_texture
                .as_ref()
                .is_some_and(|(id, _)| *id == asset_id);
        if same_frame_loaded {
            return true;
        }
        if let Some(img) = self.scrub_cache.frame_image(asset_id, cache_gen, frame_idx) {
            self.upload_player_frame(ctx, asset_id, img);
            self.last_scrub_frame_key = Some((asset_id, cache_gen, frame_idx));
            self.player_live_frame_secs = Some((asset_id, cache_t));
            return true;
        }
        false
    }

    /// Two-tier scrub preview helper for single-asset Media bin / Fullscreen preview: swaps in
    /// the cached scrub frame ONLY if closer to `target_secs` than the currently loaded texture,
    /// returning the best displayed `abs_delta_secs` so callers can refine live when `> 0.045s`.
    pub(super) fn apply_cached_scrub_frame_if_closer(
        &mut self,
        ctx: &egui::Context,
        asset_id: u64,
        target_secs: f64,
        max_delta_secs: f64,
    ) -> Option<f64> {
        let has_live_tex = self
            .player_live_texture
            .as_ref()
            .is_some_and(|(id, _)| *id == asset_id);
        let cur_delta = has_live_tex
            .then(|| {
                self.player_live_frame_secs
                    .filter(|(aid, _)| *aid == asset_id)
                    .map(|(_, t)| (t - target_secs).abs())
            })
            .flatten();

        if let Some((cache_gen, frame_idx, cache_t, cache_delta)) = self
            .scrub_cache
            .lookup_nearest_key_with_delta(asset_id, target_secs, max_delta_secs)
        {
            if let Some(cd) = cur_delta
                && cd <= cache_delta + 0.015
            {
                return Some(cd);
            }
            let same_frame_loaded =
                self.last_scrub_frame_key == Some((asset_id, cache_gen, frame_idx)) && has_live_tex;
            if same_frame_loaded {
                self.player_live_frame_secs = Some((asset_id, cache_t));
                return Some(cache_delta);
            }
            if let Some(img) = self.scrub_cache.frame_image(asset_id, cache_gen, frame_idx) {
                self.upload_player_frame(ctx, asset_id, img);
                self.last_scrub_frame_key = Some((asset_id, cache_gen, frame_idx));
                self.player_live_frame_secs = Some((asset_id, cache_t));
                return Some(cache_delta);
            }
        }
        cur_delta
    }

    /// Synchronously swaps in the nearest cached scrub frame for one Timeline clip layer
    /// (`clip_id`, `asset_id`) at `target_secs`, avoiding redundant GPU uploads across sibling layers.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_cached_scrub_frame_for_clip(
        &mut self,
        ctx: &egui::Context,
        clip_id: u64,
        asset_id: u64,
        target_secs: f64,
        max_delta_secs: f64,
        mirror_to_primary: bool,
        keep_cpu_image: bool,
    ) -> bool {
        let Some((cache_gen, frame_idx, cache_t, _)) = self
            .scrub_cache
            .lookup_nearest_key_with_delta(asset_id, target_secs, max_delta_secs)
        else {
            return false;
        };
        let same_frame_loaded = self.timeline_clip_scrub_keys.get(&clip_id)
            == Some(&(asset_id, cache_gen, frame_idx))
            && self
                .timeline_clip_textures
                .get(&clip_id)
                .is_some_and(|(id, _)| *id == asset_id)
            && (!keep_cpu_image
                || self
                    .timeline_clip_images
                    .get(&clip_id)
                    .is_some_and(|(id, _, _)| *id == asset_id));
        if same_frame_loaded {
            if mirror_to_primary {
                if let Some((id, tex)) = self.timeline_clip_textures.get(&clip_id) {
                    self.player_live_texture = Some((*id, tex.clone()));
                }
            }
            return true;
        }
        if let Some(img) = self.scrub_cache.frame_image(asset_id, cache_gen, frame_idx) {
            self.upload_timeline_clip_frame(
                ctx,
                clip_id,
                asset_id,
                img,
                mirror_to_primary,
                keep_cpu_image,
            );
            self.timeline_clip_scrub_keys
                .insert(clip_id, (asset_id, cache_gen, frame_idx));
            self.timeline_clip_live_frame_secs
                .insert(clip_id, (asset_id, cache_t));
            if mirror_to_primary {
                self.last_scrub_frame_key = Some((asset_id, cache_gen, frame_idx));
                self.player_live_frame_secs = Some((asset_id, cache_t));
            }
            return true;
        }
        false
    }

    /// Two-tier scrub preview helper for one Timeline video layer: swaps in the cached scrub
    /// frame in `0ms` ONLY if closer to `target_secs` than the currently loaded texture, returning
    /// the closest `abs_delta_secs` now displayed so callers can refine exact frames live.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_cached_scrub_frame_for_clip_if_closer(
        &mut self,
        ctx: &egui::Context,
        clip_id: u64,
        asset_id: u64,
        target_secs: f64,
        max_delta_secs: f64,
        mirror_to_primary: bool,
        keep_cpu_image: bool,
    ) -> Option<f64> {
        let has_live_tex = self
            .timeline_clip_textures
            .get(&clip_id)
            .is_some_and(|(id, _)| *id == asset_id)
            && (!keep_cpu_image
                || self
                    .timeline_clip_images
                    .get(&clip_id)
                    .is_some_and(|(id, _, _)| *id == asset_id));
        let cur_delta = has_live_tex
            .then(|| {
                self.timeline_clip_live_frame_secs
                    .get(&clip_id)
                    .copied()
                    .filter(|(aid, _)| *aid == asset_id)
                    .map(|(_, t)| (t - target_secs).abs())
            })
            .flatten();

        if let Some((cache_gen, frame_idx, cache_t, cache_delta)) = self
            .scrub_cache
            .lookup_nearest_key_with_delta(asset_id, target_secs, max_delta_secs)
        {
            if let Some(cd) = cur_delta
                && cd <= cache_delta + 0.015
            {
                if mirror_to_primary {
                    if let Some((id, tex)) = self.timeline_clip_textures.get(&clip_id) {
                        self.player_live_texture = Some((*id, tex.clone()));
                    }
                }
                return Some(cd);
            }
            let same_frame_loaded = self.timeline_clip_scrub_keys.get(&clip_id)
                == Some(&(asset_id, cache_gen, frame_idx))
                && has_live_tex;
            if same_frame_loaded {
                self.timeline_clip_live_frame_secs
                    .insert(clip_id, (asset_id, cache_t));
                if mirror_to_primary {
                    if let Some((id, tex)) = self.timeline_clip_textures.get(&clip_id) {
                        self.player_live_texture = Some((*id, tex.clone()));
                    }
                    self.player_live_frame_secs = Some((asset_id, cache_t));
                }
                return Some(cache_delta);
            }
            if let Some(img) = self.scrub_cache.frame_image(asset_id, cache_gen, frame_idx) {
                self.upload_timeline_clip_frame(
                    ctx,
                    clip_id,
                    asset_id,
                    img,
                    mirror_to_primary,
                    keep_cpu_image,
                );
                self.timeline_clip_scrub_keys
                    .insert(clip_id, (asset_id, cache_gen, frame_idx));
                self.timeline_clip_live_frame_secs
                    .insert(clip_id, (asset_id, cache_t));
                if mirror_to_primary {
                    self.last_scrub_frame_key = Some((asset_id, cache_gen, frame_idx));
                    self.player_live_frame_secs = Some((asset_id, cache_t));
                }
                return Some(cache_delta);
            }
        }
        cur_delta
    }

    /// Invalidates all paused Timeline still-frame decode keys across all visual layers.
    pub(super) fn clear_timeline_still_keys(&mut self) {
        self.timeline_still_key = None;
        self.timeline_clip_still_keys.clear();
    }

    /// Prunes per-clip GPU texture, CPU image, and LUT entries for Timeline clips that have been
    /// deleted, regardless of whether new clips were added afterwards.
    pub(super) fn prune_dead_timeline_clip_caches(&mut self, state: &EditorWorkspaceState) {
        let alive = |cid: u64| state.timeline_clips.iter().any(|c| c.id == cid);
        if !self.timeline_clip_textures.is_empty() {
            self.timeline_clip_textures.retain(|&cid, _| alive(cid));
        }
        if !self.timeline_clip_images.is_empty() {
            self.timeline_clip_images.retain(|&cid, _| alive(cid));
        }
        if !self.timeline_clip_still_keys.is_empty() {
            self.timeline_clip_still_keys.retain(|&cid, _| alive(cid));
        }
        if !self.timeline_clip_scrub_keys.is_empty() {
            self.timeline_clip_scrub_keys.retain(|&cid, _| alive(cid));
        }
        if !self.timeline_clip_fast_scrub_keys.is_empty() {
            self.timeline_clip_fast_scrub_keys
                .retain(|&cid, _| alive(cid));
        }
        if !self.timeline_clip_live_frame_secs.is_empty() {
            self.timeline_clip_live_frame_secs
                .retain(|&cid, _| alive(cid));
        }
        if !self.auto_adjust_textures.is_empty() {
            self.auto_adjust_textures.retain(|&cid, _| alive(cid));
        }
        if !self.color_match_textures.is_empty() {
            self.color_match_textures.retain(|&cid, _| alive(cid));
        }
        if !self.color_match_luts.is_empty() {
            self.color_match_luts.retain(|&cid, _| alive(cid));
        }
        if !self.auto_removal_alpha_textures.is_empty() {
            self.auto_removal_alpha_textures
                .retain(|&cid, _| alive(cid));
        }
        if !self.custom_removal_alpha_textures.is_empty() {
            self.custom_removal_alpha_textures
                .retain(|&cid, _| alive(cid));
        }
        if !self.auto_removal_photo_textures.is_empty() {
            self.auto_removal_photo_textures
                .retain(|&(cid, _), _| alive(cid));
        }
        if !self.auto_removal_photo_images.is_empty() {
            self.auto_removal_photo_images
                .retain(|&(cid, _), _| alive(cid));
        }
        if !self.custom_removal_photo_textures.is_empty() {
            self.custom_removal_photo_textures
                .retain(|&(cid, _), _| alive(cid));
        }
        if !self.custom_removal_photo_images.is_empty() {
            self.custom_removal_photo_images
                .retain(|&(cid, _), _| alive(cid));
        }
        if !self.video_fx_photo_textures.is_empty() {
            self.video_fx_photo_textures
                .retain(|&(cid, _), _| alive(cid));
        }
        if !self.video_fx_photo_images.is_empty() {
            self.video_fx_photo_images
                .retain(|&(cid, _), _| alive(cid));
        }
        if let Some(ref anchor) = self.custom_removal_live_anchor {
            if !alive(anchor.clip_id) {
                self.custom_removal_live_anchor = None;
            }
        }
    }

    /// Drops any running playback engine and cached Player frames so the Player re-decodes cleanly.
    fn reset_player_cache(&mut self) {
        self.stop_playback();
        self.seek_worker.flush_and_cancel();
        self.scrub_cache.set_playback_active(false);
        self.player_live_texture = None;
        self.timeline_clip_textures.clear();
        self.timeline_clip_images.clear();
        self.blend_composite_cache = None;
        self.timeline_clip_still_keys.clear();
        self.timeline_clip_scrub_keys.clear();
        self.timeline_clip_fast_scrub_keys.clear();
        self.timeline_clip_live_frame_secs.clear();
        self.player_live_frame_secs = None;
        media_playback::clear_warm_readers();
        self.player_still_req_key = None;
        self.media_preview_axis_hover = None;
        self.media_preview_ended_by_hover = false;
        self.media_thumb_was_hovered = false;
        self.media_preview_still_key = None;
        self.timeline_still_key = None;
        self.last_scrub_frame_key = None;
        self.last_fast_scrub_key = None;
        self.timeline_seek_dirty = false;
        self.audio_levels = [0.0, 0.0];
        self.audio_panel_levels = [0.0, 0.0];
        self.audio_peak_hold_ratios = [0.0, 0.0];
        self.audio_peak_hold_times = [0.0, 0.0];
    }

    /// Returns a sender into the persistent realtime media-import event channel.
    fn media_import_sender(&mut self) -> mpsc::Sender<MediaImportEvent> {
        if let Some(ref tx) = self.media_import_tx {
            return tx.clone();
        }
        let (tx, rx) = mpsc::channel();
        self.media_import_tx = Some(tx.clone());
        self.media_import_rx = Some(rx);
        tx
    }

    /// Lazily rasterizes and caches CapCut 10.0's exact `144×256` portrait social safe-area SVG
    /// mask (`mask_tiktok.svg`, `mask_youtube.svg`, `mask_instagram.svg`) at `360×640` RGBA.
    fn social_safe_area_texture(
        &mut self,
        ctx: &egui::Context,
        social: PlayerSocialSafeArea,
    ) -> Option<egui::TextureId> {
        let idx = match social {
            PlayerSocialSafeArea::TikTok => 0,
            PlayerSocialSafeArea::YouTubeShorts => 1,
            PlayerSocialSafeArea::InstagramReels => 2,
            PlayerSocialSafeArea::None => return None,
        };
        let handle = self.safe_area_mask_textures[idx].get_or_insert_with(|| {
            let img = crate::safe_area_masks::rasterize_social_mask(idx, 360, 640);
            ctx.load_texture(
                format!("ed_player_safe_mask_{idx}"),
                img,
                egui::TextureOptions::LINEAR,
            )
        });
        Some(handle.id())
    }
}

/// Computed rectangles for the 4 docked editor panels inside `grid_rect`.
#[derive(Debug, Clone, Copy)]
pub struct EditorPanelRects {
    pub media: Rect,
    pub details: Rect,
    pub timeline: Rect,
    pub player: Rect,
    /// Interactive splitter gutters: `(horizontal_media_details, vertical_top_timeline, vertical_left_player)`.
    pub split_media_details: Rect,
    pub split_top_timeline: Rect,
    pub split_left_player: Rect,
}

/// Computes pixel-aligned docked panel rects matching CapCut `EditorLayout.qml`
/// (`layout_vertical.svg`, `layout_default.svg`, `layout_media.svg`, `layout_adjustment.svg`).
#[must_use]
pub fn compute_panel_rects(grid: Rect, state: &EditorWorkspaceState) -> EditorPanelRects {
    let gap = EditorLayoutMetrics::PANEL_GAP;
    let avail_h = (grid.height() - gap).max(240.0);
    let top_h = (avail_h * state.top_timeline_ratio.clamp(0.32, 0.72))
        .round()
        .clamp(220.0, (avail_h - 150.0).max(220.0));
    let top_max_y = grid.min.y + top_h;
    let timeline_min_y = top_max_y + gap;

    match state.layout_mode {
        EditorLayoutMode::Vertical => {
            let avail_w = (grid.width() - gap).max(300.0);
            let left_w = (avail_w * state.left_column_ratio.clamp(0.48, 0.78))
                .round()
                .clamp(420.0, (avail_w - 220.0).max(420.0));
            let left_max_x = grid.min.x + left_w;
            let player_min_x = left_max_x + gap;

            let top_avail_w = (left_w - gap).max(200.0);
            let media_w = (top_avail_w * state.media_details_ratio.clamp(0.32, 0.68))
                .round()
                .clamp(220.0, (top_avail_w - 200.0).max(220.0));
            let media_max_x = grid.min.x + media_w;
            let details_min_x = media_max_x + gap;

            EditorPanelRects {
                media: Rect::from_min_max(grid.min, Pos2::new(media_max_x, top_max_y)),
                details: Rect::from_min_max(
                    Pos2::new(details_min_x, grid.min.y),
                    Pos2::new(left_max_x, top_max_y),
                ),
                timeline: Rect::from_min_max(
                    Pos2::new(grid.min.x, timeline_min_y),
                    Pos2::new(left_max_x, grid.max.y),
                ),
                player: Rect::from_min_max(
                    Pos2::new(player_min_x, grid.min.y),
                    grid.max,
                ),
                split_media_details: Rect::from_min_max(
                    Pos2::new(media_max_x, grid.min.y),
                    Pos2::new(details_min_x, top_max_y),
                ),
                split_top_timeline: Rect::from_min_max(
                    Pos2::new(grid.min.x, top_max_y),
                    Pos2::new(left_max_x, timeline_min_y),
                ),
                split_left_player: Rect::from_min_max(
                    Pos2::new(left_max_x, grid.min.y),
                    Pos2::new(player_min_x, grid.max.y),
                ),
            }
        }
        EditorLayoutMode::Default | EditorLayoutMode::Generative => {
            let avail_w = (grid.width() - 2.0 * gap).max(360.0);
            let media_frac = if state.layout_mode == EditorLayoutMode::Generative {
                0.42
            } else {
                0.32
            };
            let details_frac = if state.layout_mode == EditorLayoutMode::Generative {
                0.24
            } else {
                0.28
            };
            let media_w = (avail_w * media_frac).round().max(220.0);
            let details_w = (avail_w * details_frac).round().max(210.0);
            let media_max_x = grid.min.x + media_w;
            let player_min_x = media_max_x + gap;
            let details_min_x = (grid.max.x - details_w).max(player_min_x + 180.0);
            let player_max_x = details_min_x - gap;

            EditorPanelRects {
                media: Rect::from_min_max(grid.min, Pos2::new(media_max_x, top_max_y)),
                player: Rect::from_min_max(
                    Pos2::new(player_min_x, grid.min.y),
                    Pos2::new(player_max_x, top_max_y),
                ),
                details: Rect::from_min_max(
                    Pos2::new(details_min_x, grid.min.y),
                    Pos2::new(grid.max.x, top_max_y),
                ),
                timeline: Rect::from_min_max(
                    Pos2::new(grid.min.x, timeline_min_y),
                    grid.max,
                ),
                split_media_details: Rect::from_min_max(
                    Pos2::new(media_max_x, grid.min.y),
                    Pos2::new(player_min_x, top_max_y),
                ),
                split_top_timeline: Rect::from_min_max(
                    Pos2::new(grid.min.x, top_max_y),
                    Pos2::new(grid.max.x, timeline_min_y),
                ),
                split_left_player: Rect::from_min_max(
                    Pos2::new(player_max_x, grid.min.y),
                    Pos2::new(details_min_x, top_max_y),
                ),
            }
        }
        EditorLayoutMode::Media => {
            // `layout_media.svg`: full-height Left Media; Top-Right Player | Details; Bottom-Right Timeline.
            let avail_w = (grid.width() - gap).max(300.0);
            let media_w = (avail_w * 0.34).round().clamp(260.0, (avail_w - 420.0).max(260.0));
            let media_max_x = grid.min.x + media_w;
            let right_min_x = media_max_x + gap;
            let right_w = (grid.max.x - right_min_x - gap).max(200.0);
            let player_w = (right_w * 0.52).round().max(180.0);
            let player_max_x = right_min_x + player_w;
            let details_min_x = player_max_x + gap;

            EditorPanelRects {
                media: Rect::from_min_max(grid.min, Pos2::new(media_max_x, grid.max.y)),
                player: Rect::from_min_max(
                    Pos2::new(right_min_x, grid.min.y),
                    Pos2::new(player_max_x, top_max_y),
                ),
                details: Rect::from_min_max(
                    Pos2::new(details_min_x, grid.min.y),
                    Pos2::new(grid.max.x, top_max_y),
                ),
                timeline: Rect::from_min_max(
                    Pos2::new(right_min_x, timeline_min_y),
                    grid.max,
                ),
                split_media_details: Rect::from_min_max(
                    Pos2::new(media_max_x, grid.min.y),
                    Pos2::new(right_min_x, grid.max.y),
                ),
                split_top_timeline: Rect::from_min_max(
                    Pos2::new(right_min_x, top_max_y),
                    Pos2::new(grid.max.x, timeline_min_y),
                ),
                split_left_player: Rect::from_min_max(
                    Pos2::new(player_max_x, grid.min.y),
                    Pos2::new(details_min_x, top_max_y),
                ),
            }
        }
        EditorLayoutMode::Attributes => {
            // `layout_adjustment.svg`: full-height Right Details; Top-Left Media | Player; Bottom-Left Timeline.
            let avail_w = (grid.width() - gap).max(300.0);
            let left_w = (avail_w * state.left_column_ratio.clamp(0.48, 0.78))
                .round()
                .clamp(420.0, (avail_w - 240.0).max(420.0));
            let left_max_x = grid.min.x + left_w;
            let details_min_x = left_max_x + gap;

            let top_avail_w = (left_w - gap).max(200.0);
            let media_w = (top_avail_w * state.media_details_ratio.clamp(0.32, 0.68))
                .round()
                .clamp(220.0, (top_avail_w - 200.0).max(220.0));
            let media_max_x = grid.min.x + media_w;
            let player_min_x = media_max_x + gap;

            EditorPanelRects {
                media: Rect::from_min_max(grid.min, Pos2::new(media_max_x, top_max_y)),
                player: Rect::from_min_max(
                    Pos2::new(player_min_x, grid.min.y),
                    Pos2::new(left_max_x, top_max_y),
                ),
                timeline: Rect::from_min_max(
                    Pos2::new(grid.min.x, timeline_min_y),
                    Pos2::new(left_max_x, grid.max.y),
                ),
                details: Rect::from_min_max(
                    Pos2::new(details_min_x, grid.min.y),
                    grid.max,
                ),
                split_media_details: Rect::from_min_max(
                    Pos2::new(media_max_x, grid.min.y),
                    Pos2::new(player_min_x, top_max_y),
                ),
                split_top_timeline: Rect::from_min_max(
                    Pos2::new(grid.min.x, top_max_y),
                    Pos2::new(left_max_x, timeline_min_y),
                ),
                split_left_player: Rect::from_min_max(
                    Pos2::new(left_max_x, grid.min.y),
                    Pos2::new(details_min_x, grid.max.y),
                ),
            }
        }
    }
}


/// Renders the full CapCut 9.9-matched Editor workspace inside `ui` and returns any navigation command.
#[allow(clippy::too_many_arguments)]
/// Resolves whether the active media drag cursor should show `cursor_drag_copy` (`arrow + [+]`)
/// instead of `CursorIcon::NoDrop` (`⊘`).
/// CapCut 10.0 (`82aa00d5.png` vs `65c99dba.png`): dragging an `Audio > Import` row only accepts
/// drops on the Timeline (showing red `⊘` over Panel 1 / Details / Player), whereas general Media
/// cards also allow drops within Panel 1.
#[must_use]
fn is_valid_media_drag_drop_target(
    dragging_audio_row: bool,
    over_timeline: bool,
    over_media: bool,
) -> bool {
    if dragging_audio_row {
        over_timeline
    } else {
        over_timeline || over_media
    }
}

pub fn show_editor_workspace(
    ui: &mut egui::Ui,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    brand_mark: Option<&egui::TextureHandle>,
    sidebar_icons: &SidebarIconTextures,
    editor_icons: &mut EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    is_maximized: bool,
) -> Option<EditorCommand> {
    editor_icons.ensure_scale(ui.ctx());
    ui.ctx().set_cursor_image(None);
    poll_media_imports_and_playback(ui, state, ui_state);
    poll_media_context_async(ui, state, ui_state);
    let now_secs = ui.input(|i| i.time);
    enhance_voice_worker::sync_and_poll_enhance_voice(ui.ctx(), state, ui_state, now_secs);
    reduce_noise_worker::sync_and_poll_reduce_noise(ui.ctx(), state, ui_state);
    loudness_normalize_worker::sync_and_poll_loudness_normalize(ui.ctx(), state, ui_state);
    isolate_voice_worker::sync_and_poll_isolate_voice(ui.ctx(), state, ui_state, now_secs);
    audio_translator_worker::poll_audio_translator(ui.ctx(), state, ui_state, now_secs);
    transcript_worker::poll_transcript_worker(ui.ctx(), state, ui_state, now_secs);
    let full = ui.max_rect();
    if ui_state.player_fullscreen_active {
        show_player_fullscreen_overlay(ui, full, state, ui_state, editor_icons, cleartype_text);
        return None;
    }
    ui.painter().rect_filled(full, CornerRadius::ZERO, rgb(EditorPalette::WINDOW_BG));

    // Reset per-frame CapCut REA deselection tracking before rendering titlebar/popups/panels.
    ui_state.media_click_deselect_requested = false;
    let pointer_over_voiceover = ui
        .input(|i| i.pointer.latest_pos().or_else(|| i.pointer.interact_pos()))
        .is_some_and(|p| ui_state.voiceover_dialog.contains_point(p));
    ui_state.media_click_over_popup = ui_state.modify_dialog_open
        || ui_state.shortcuts_dialog_open
        || ui_state.linkage_dialog_open
        || ui_state.export_dialog.open
        || ui_state.empty_export_alert_open
        || ui_state.share_dialog_open
        || ui_state.pro_popup_open
        || ui_state.credits_usage_dialog_open
        || ui_state.audio_translator_confirm_open
        || ui_state.media_ctx_menu.open
        || ui_state.tl_clip_ctx_menu.open
        || ui_state.paste_attrs_modal.open
        || ui_state.editpilot_panel.open
        || ui_state.ai_extend_modal.open
        || ui_state.crop_clip_modal.open
        || ui_state.marker_ui.is_modal_open()
        || ui_state.generate_audio_modal.open
        || ui_state.save_preset_modal.open
        || ui_state.trim_clip_modal.open
        || ui_state.media_rename_dialog.open
        || ui_state.media_delete_confirm.open
        || ui_state.timeline_tabs.has_open_popup_or_modal()
        || ui_state.cover_editor.is_modal_open()
        || project_inspector::is_project_inspector_modal_open(ui.ctx())
        || ui_state.auto_caption_job.is_some()
        || ui_state.transcript_ui.has_modal_or_menu_open()
        || ui_state.split_scenes_job.is_some()
        || ui_state.reverse_clip_job.is_some()
        || ui_state.editing_caption_clip.is_some()
        || ui_state.screen_recorder.blocks_editor_interaction()
        || ui_state.font_picker.open
        || ui_state.font_picker.scrollbar_dragging
        || pointer_over_voiceover;

    // Capture mouse-wheel scroll for open foreground context menus BEFORE docked panels render
    // so Inspector/Timeline/Media behind the menu never scroll along with it.
    consume_foreground_context_menu_scroll(ui.ctx(), full, ui_state);

    let mut command: Option<EditorCommand> = None;

    // 1. Custom 36px Editor Title Bar (`MainWindowStyleTitleBar.qml`).
    let titlebar_rect = Rect::from_min_size(
        full.min,
        Vec2::new(full.width(), EditorLayoutMetrics::TITLEBAR_HEIGHT),
    );
    show_title_bar(
        ui,
        titlebar_rect,
        state,
        ui_state,
        brand_mark,
        sidebar_icons,
        editor_icons,
        cleartype_text,
        is_maximized,
        &mut command,
    );

    // 2. Docked Panel Grid (`MainWindow.qml`: margins 8 left/right/bottom, top = 36).
    let m = EditorLayoutMetrics::OUTER_MARGIN;
    let grid = Rect::from_min_max(
        Pos2::new(full.min.x + m, titlebar_rect.max.y),
        Pos2::new((full.max.x - m).max(full.min.x + 320.0), (full.max.y - m).max(titlebar_rect.max.y + 200.0)),
    );
    let rects = compute_panel_rects(grid, state);

    // Interactive resize splitters in the 6px dark gaps (suppressed while marquee-dragging Media
    // cards across the bottom divider or while the floating Font Picker popup is open so panel
    // splitters never fight scrollbar dragging or popup clicks).
    if !ui_state.media_marquee.as_ref().is_some_and(|m| m.active) && !ui_state.font_picker.open {
        handle_panel_splitters(ui, grid, &rects, state);
    }

    // CapCut `VEDataItem.qml` drag-out: promote a pending Media card press into a single or
    // multi-item drag once the pointer moves `>= 6px` (preserving multi-selection when dragging a selected card).
    update_media_drag_state(ui, state, ui_state);

    // 3. Render the 4 docked panels (`TranscriptEditViewContainer` docks cleanly in Panel 1 when open).
    if ui_state.transcript_ui.open {
        transcript_panel_ui::show_transcript_dock_panel(
            ui,
            rects.media,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
        );
    } else {
        show_media_panel(ui, rects.media, state, ui_state, editor_icons, cleartype_text);
    }
    let marquee_dragging = ui_state.timeline_marquee.as_ref().is_some_and(|m| m.active);
    let has_cap_sel = state.has_selected_caption_clips();
    let has_clip_sel = state.has_selected_timeline_clips();
    if has_cap_sel && !has_clip_sel && !marquee_dragging {
        caption_inspector_ui::show_caption_inspector_panel(
            ui,
            rects.details,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
        );
    } else if has_clip_sel && !has_cap_sel && state.selected_timeline_clip().is_some() && !marquee_dragging {
        let is_selected_audio = state
            .selected_timeline_clip()
            .and_then(|c| state.effective_clip_kind(c))
            == Some(MediaAssetKind::Audio);
        if is_selected_audio {
            // Standalone CapCut 10.0 `DraftInspectorAudio.qml` (`Basic | Voice changer | Speed`,
            // verified `f_126`, `f_130`, `f_202`) replaces `Details` when an Audio clip is selected.
            let selected_ids_for_insp = state.selected_timeline_clip_ids_effective();
            let normalize_progress_pct = selected_ids_for_insp
                .iter()
                .find_map(|cid| ui_state.normalize_loudness_progress.get(cid).copied());
            let enhance_voice_progress_pct = selected_ids_for_insp
                .iter()
                .find_map(|cid| ui_state.enhance_voice_progress.get(cid).copied());
            let isolate_voice_progress_pct = selected_ids_for_insp
                .iter()
                .find_map(|cid| ui_state.isolate_voice_progress.get(cid).copied());
            let audio_translator_progress_pct = selected_ids_for_insp
                .iter()
                .find_map(|cid| ui_state.audio_translator_progress.get(cid).copied());
            let audio_basic_before = state.selected_timeline_clip().map(|c| {
                (
                    c.volume_db,
                    c.quick_tools.normalize_loudness,
                    c.quick_tools.enhance_voice,
                    c.quick_tools.reduce_noise,
                    c.quick_tools.vocal_isolation,
                    c.quick_tools.vocal_isolation_keep,
                    c.meta.speed_rate,
                    c.meta.audio_basic.clone(),
                )
            });
            let audio_fb = crate::inspector_audio::show_audio_inspector_panel(
                ui,
                rects.details,
                state,
                &mut ui_state.audio_inspector_scroll_y,
                normalize_progress_pct,
                enhance_voice_progress_pct,
                isolate_voice_progress_pct,
                audio_translator_progress_pct,
                editor_icons,
                cleartype_text,
            );
            if audio_fb.open_credits_usage {
                ui_state.credits_usage_dialog_open = true;
            }
            if audio_fb.apply_audio_translator {
                if ui_state.audio_translator_dont_ask_again {
                    audio_translator_worker::start_audio_translator_for_selected_clips(
                        ui.ctx(),
                        state,
                        ui_state,
                        now_secs,
                    );
                } else {
                    ui_state.audio_translator_confirm_open = true;
                }
            }
            let audio_basic_after = state.selected_timeline_clip().map(|c| {
                (
                    c.volume_db,
                    c.quick_tools.normalize_loudness,
                    c.quick_tools.enhance_voice,
                    c.quick_tools.reduce_noise,
                    c.quick_tools.vocal_isolation,
                    c.quick_tools.vocal_isolation_keep,
                    c.meta.speed_rate,
                    c.meta.audio_basic.clone(),
                )
            });
            if audio_basic_after != audio_basic_before {
                sync_track_live_audio(state, ui_state);
                let dsp_changed = audio_basic_before.as_ref().map(|b| {
                    (
                        (
                            b.2,
                            b.3,
                            b.4,
                            b.5,
                            b.6.to_bits(),
                            b.7.enhance_voice_intensity,
                            b.7.audio_translator_enabled,
                            b.7.audio_translator_applied_target_idx,
                        ),
                        (
                            b.7.fill_channel_enabled,
                            b.7.fill_channel_mode,
                            b.7.change_audio_pitch,
                            b.7.voice_filter_id.as_deref(),
                            b.7.voice_filter_param0.to_bits(),
                            b.7.voice_filter_param1.to_bits(),
                        ),
                        (
                            b.7.voice_character_id.as_deref(),
                            b.7.voice_character_param0.to_bits(),
                            b.7.voice_character_param1.to_bits(),
                            b.7.speech_to_song_id.as_deref(),
                        ),
                    )
                }) != audio_basic_after.as_ref().map(|a| {
                    (
                        (
                            a.2,
                            a.3,
                            a.4,
                            a.5,
                            a.6.to_bits(),
                            a.7.enhance_voice_intensity,
                            a.7.audio_translator_enabled,
                            a.7.audio_translator_applied_target_idx,
                        ),
                        (
                            a.7.fill_channel_enabled,
                            a.7.fill_channel_mode,
                            a.7.change_audio_pitch,
                            a.7.voice_filter_id.as_deref(),
                            a.7.voice_filter_param0.to_bits(),
                            a.7.voice_filter_param1.to_bits(),
                        ),
                        (
                            a.7.voice_character_id.as_deref(),
                            a.7.voice_character_param0.to_bits(),
                            a.7.voice_character_param1.to_bits(),
                            a.7.speech_to_song_id.as_deref(),
                        ),
                    )
                });
                if dsp_changed && state.is_playing && ui_state.timeline_playback.is_some() {
                    start_timeline_playback_engine(state, ui_state, ui.ctx());
                }
            }
        } else {
            // `DraftInspectorVideo.qml` replaces `Details` while a Timeline Video/Photo clip is selected
            // (staying on `Project | Details` while actively dragging a marquee box, matching CapCut).
            ensure_relight_presets_loaded(ui_state);
            ui_state.active_remove_bg_stroke = state.current_remove_bg_stroke_style();
            let saved_relight = ui_state.relight_saved_presets.clone();
            let selected_ids_for_insp = state.selected_timeline_clip_ids_effective();
            let stabilize_progress_pct = selected_ids_for_insp
                .iter()
                .find_map(|cid| ui_state.stabilize_progress_pct.get(cid).copied());
            let enhance_quality_phase = selected_ids_for_insp
                .iter()
                .find_map(|cid| ui_state.enhance_quality_progress.get(cid).copied());
            let auto_removal_phase = selected_ids_for_insp
                .iter()
                .find_map(|cid| ui_state.auto_removal_progress.get(cid).copied());
            let custom_removal_phase = selected_ids_for_insp
                .iter()
                .find_map(|cid| ui_state.custom_removal_progress.get(cid).copied());
            let normalize_progress_pct = selected_ids_for_insp
                .iter()
                .find_map(|cid| ui_state.normalize_loudness_progress.get(cid).copied());
            let enhance_voice_progress_pct = selected_ids_for_insp
                .iter()
                .find_map(|cid| ui_state.enhance_voice_progress.get(cid).copied());
            let isolate_voice_progress_pct = selected_ids_for_insp
                .iter()
                .find_map(|cid| ui_state.isolate_voice_progress.get(cid).copied());
            let audio_translator_progress_pct = selected_ids_for_insp
                .iter()
                .find_map(|cid| ui_state.audio_translator_progress.get(cid).copied());
            let audio_basic_before = state.selected_timeline_clip().map(|c| {
                (
                    c.volume_db,
                    c.quick_tools.normalize_loudness,
                    c.quick_tools.enhance_voice,
                    c.quick_tools.reduce_noise,
                    c.quick_tools.vocal_isolation,
                    c.quick_tools.vocal_isolation_keep,
                    c.meta.speed_rate,
                    c.meta.audio_basic.clone(),
                )
            });
            let fb = video_inspector::show_video_inspector_panel(
                ui,
                rects.details,
                state,
                &mut ui_state.video_inspector_scroll_y,
                &mut ui_state.video_inspector_tab_scroll_x,
                &saved_relight,
                stabilize_progress_pct,
                enhance_quality_phase,
                auto_removal_phase,
                custom_removal_phase,
                normalize_progress_pct,
                enhance_voice_progress_pct,
                isolate_voice_progress_pct,
                audio_translator_progress_pct,
                editor_icons,
                cleartype_text,
            );
            if fb.audio.open_credits_usage {
                ui_state.credits_usage_dialog_open = true;
            }
            if fb.audio.apply_audio_translator {
                if ui_state.audio_translator_dont_ask_again {
                    audio_translator_worker::start_audio_translator_for_selected_clips(
                        ui.ctx(),
                        state,
                        ui_state,
                        now_secs,
                    );
                } else {
                    ui_state.audio_translator_confirm_open = true;
                }
            }
            let audio_basic_after = state.selected_timeline_clip().map(|c| {
                (
                    c.volume_db,
                    c.quick_tools.normalize_loudness,
                    c.quick_tools.enhance_voice,
                    c.quick_tools.reduce_noise,
                    c.quick_tools.vocal_isolation,
                    c.quick_tools.vocal_isolation_keep,
                    c.meta.speed_rate,
                    c.meta.audio_basic.clone(),
                )
            });
            if audio_basic_after != audio_basic_before {
                sync_track_live_audio(state, ui_state);
                let dsp_changed = audio_basic_before.as_ref().map(|b| {
                    (
                        (
                            b.2,
                            b.3,
                            b.4,
                            b.5,
                            b.6.to_bits(),
                            b.7.enhance_voice_intensity,
                            b.7.audio_translator_enabled,
                            b.7.audio_translator_applied_target_idx,
                        ),
                        (
                            b.7.fill_channel_enabled,
                            b.7.fill_channel_mode,
                            b.7.change_audio_pitch,
                            b.7.voice_filter_id.as_deref(),
                            b.7.voice_filter_param0.to_bits(),
                            b.7.voice_filter_param1.to_bits(),
                        ),
                        (
                            b.7.voice_character_id.as_deref(),
                            b.7.voice_character_param0.to_bits(),
                            b.7.voice_character_param1.to_bits(),
                            b.7.speech_to_song_id.as_deref(),
                        ),
                    )
                }) != audio_basic_after.as_ref().map(|a| {
                    (
                        (
                            a.2,
                            a.3,
                            a.4,
                            a.5,
                            a.6.to_bits(),
                            a.7.enhance_voice_intensity,
                            a.7.audio_translator_enabled,
                            a.7.audio_translator_applied_target_idx,
                        ),
                        (
                            a.7.fill_channel_enabled,
                            a.7.fill_channel_mode,
                            a.7.change_audio_pitch,
                            a.7.voice_filter_id.as_deref(),
                            a.7.voice_filter_param0.to_bits(),
                            a.7.voice_filter_param1.to_bits(),
                        ),
                        (
                            a.7.voice_character_id.as_deref(),
                            a.7.voice_character_param0.to_bits(),
                            a.7.voice_character_param1.to_bits(),
                            a.7.speech_to_song_id.as_deref(),
                        ),
                    )
                });
                if dsp_changed && state.is_playing && ui_state.timeline_playback.is_some() {
                    start_timeline_playback_engine(state, ui_state, ui.ctx());
                }
            }
            if fb.pause_playback && state.is_playing {
                state.is_playing = false;
                ui_state.timeline_follow_suppressed = false;
                ui_state.stop_playback();
                ui_state.scrub_cache.set_playback_active(false);
            }
            if fb.seeked_playhead {
                ui_state.timeline_still_key = None;
                ui_state.timeline_seek_dirty = true;
            }
            if let Some(msg) = fb.toast {
                ui_state.show_toast(msg, ui.input(|i| i.time));
            }
            if let Some(action) = fb.action {
                handle_video_basic_action(
                    action,
                    state,
                    ui_state,
                    ui.ctx(),
                    ui.input(|i| i.time),
                );
            }
        }
    } else if !state.timeline_clips.is_empty() {
        // `FunctionAssistantIndependentView.qml`: `Project | Details` tabs once Timeline has clips.
        let mut proj_toast = None;
        let (vol_progress_pct, vol_has_failed) = compute_global_volume_progress(state, ui_state);
        let mut vol_status = project_inspector::GlobalVolumeUiStatus {
            progress_pct: vol_progress_pct,
            has_failed: vol_has_failed,
            retry_clicked: false,
            audio_changed: false,
        };
        let (voice_progress_pct, voice_has_failed, voice_wave) =
            compute_global_voice_progress(state, ui_state);
        let mut voice_status = project_inspector::GlobalVoiceUiStatus {
            progress_pct: voice_progress_pct,
            has_failed: voice_has_failed,
            waveform_peaks: voice_wave,
            retry_clicked: false,
            audio_changed: false,
        };
        let (quality_progress_pct, quality_has_failed, quality_thumbs) =
            compute_global_quality_progress(state, ui_state);
        let mut quality_status = project_inspector::GlobalQualityUiStatus {
            progress_pct: quality_progress_pct,
            has_failed: quality_has_failed,
            clip_thumbs: quality_thumbs,
            retry_clicked: false,
            quality_changed: false,
            jump_to_clip_id: None,
        };
        if let Some(body_rect) = project_inspector::show_project_inspector_panel(
            ui,
            rects.details,
            state,
            &mut ui_state.project_inspector_scroll_y,
            &mut vol_status,
            &mut voice_status,
            &mut quality_status,
            editor_icons,
            cleartype_text,
            &mut proj_toast,
        ) {
            show_details_body(ui, body_rect, state, ui_state, editor_icons, cleartype_text);
        }
        if vol_status.retry_clicked {
            ui_state.reduce_noise_failed.clear();
            ui_state.normalize_loudness_failed.clear();
        }
        if voice_status.retry_clicked {
            ui_state.enhance_voice_failed.clear();
        }
        if quality_status.retry_clicked || quality_status.quality_changed {
            video_basic_workers::sync_global_quality_workers(
                state,
                ui_state,
                ui.ctx(),
                now_secs,
                true,
            );
        }
        if let Some(jump_cid) = quality_status.jump_to_clip_id
            && let Some(clip) = state.timeline_clips.iter().find(|c| c.id == jump_cid)
        {
            state.timeline_playhead_secs = clip.start_secs.max(0.0);
            ui_state.timeline_still_key = None;
            ui_state.timeline_seek_dirty = true;
        }
        if vol_status.audio_changed || voice_status.audio_changed {
            timeline_layout::sync_track_live_audio(state, ui_state);
            if state.is_playing && ui_state.timeline_playback.is_some() {
                playback::start_timeline_playback_engine(state, ui_state, ui.ctx());
            }
        }
        if let Some(msg) = proj_toast {
            ui_state.show_toast(msg, ui.input(|i| i.time));
        }
    } else {
        show_details_panel(ui, rects.details, state, ui_state, editor_icons, cleartype_text);
    }
    let effective_timeline_rect = if ui_state.audio_indicator_panel_open {
        let desired_w = ui_state
            .audio_indicator_panel_width
            .unwrap_or(AUDIO_INDICATOR_PANEL_DEFAULT_W);
        let (tl_rect, split_handle_rect, ind_rect) =
            compute_timeline_audio_indicator_split(rects.timeline, desired_w);
        let split_resp = ui.interact(
            split_handle_rect,
            egui::Id::NULL.with("ed_tl_audio_indicator_split"),
            Sense::drag(),
        );
        if split_resp.hovered() || split_resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        if split_resp.dragged() {
            let next_w = (ind_rect.width() - split_resp.drag_delta().x).clamp(
                AUDIO_INDICATOR_PANEL_MIN_W,
                AUDIO_INDICATOR_PANEL_MAX_W,
            );
            ui_state.audio_indicator_panel_width = Some(next_w);
        }
        show_timeline_panel(ui, tl_rect, state, ui_state, editor_icons, cleartype_text);
        show_audio_indicator_panel(ui, ind_rect, ui_state, cleartype_text);
        tl_rect
    } else {
        show_timeline_panel(ui, rects.timeline, state, ui_state, editor_icons, cleartype_text);
        rects.timeline
    };
    show_player_panel(ui, rects.player, state, ui_state, editor_icons, cleartype_text);

    // Keep exact CapCut `Qt.ArrowCursor` (`CursorIcon::Default`) while the floating Font Picker
    // popup is dragging its scrollbar or when the pointer is over the popup (even over Timeline/Player).
    if ui_state.font_picker.open {
        let ptr = ui.input(|i| i.pointer.latest_pos().or_else(|| i.pointer.interact_pos()));
        let pop_rect = ui
            .ctx()
            .data(|d| d.get_temp::<Rect>(egui::Id::NULL.with("ed_cap_font_popup_rect")));
        let over_sb_or_list = ui_state.font_picker.scrollbar_dragging
            || pop_rect.is_some_and(|pr| {
                ptr.is_some_and(|p| pr.contains(p) && p.y > pr.min.y + 38.0)
            });
        if over_sb_or_list {
            ui.ctx().set_cursor_icon(CursorIcon::Default);
        }
    }

    // 4. Floating bottom-right `EditPilot` capsule (`CommonAgentCollapsedBubble.qml`):
    // temporarily hidden until needed so it never overlaps the Player transport controls.
    const SHOW_EDITPILOT_PILL: bool = false;
    if SHOW_EDITPILOT_PILL {
        show_editpilot_pill(ui, full, ui_state, editor_icons, cleartype_text);
    }

    // Media drag-out feedback + drop onto the Timeline (`VEDataItem.qml` `Qt.CopyAction`,
    // `DragEffect.qml` `72×72` cover + `20×20` `#00C1CD` count badge, and `MainTimeLineFollowSegments.qml`).
    // Placed after all panels/overlays so nothing overrides the native `DragCopyCursor` (`arrow + 9×9 [+]`)
    // or paints above the floating drag cover.
    if let Some(drag_id) = ui_state.dragging_media_id {
        let drag_ids: Vec<u64> = if ui_state.dragging_media_ids.is_empty() {
            vec![drag_id]
        } else {
            ui_state.dragging_media_ids.clone()
        };
        let timeline_drop = Rect::from_min_max(
            Pos2::new(
                effective_timeline_rect.min.x,
                effective_timeline_rect.min.y + EditorLayoutMetrics::TIMELINE_TOOLBAR_HEIGHT,
            ),
            effective_timeline_rect.max,
        );
        let (pointer, released, cancel) = ui.input(|i| {
            (
                i.pointer.latest_pos(),
                !i.pointer.any_down(),
                i.key_pressed(egui::Key::Escape),
            )
        });
        let over_timeline = pointer.is_some_and(|p| timeline_drop.contains(p));
        let over_media = pointer.is_some_and(|p| rects.media.contains(p));
        if cancel {
            ui_state.dragging_media_id = None;
            ui_state.dragging_media_ids.clear();
            ui_state.dragging_library_card = None;
            ui_state.dragging_audio_row = None;
            ui_state.pending_timeline_drop = None;
        } else if released {
            ui_state.dragging_media_id = None;
            ui_state.dragging_media_ids.clear();
            ui_state.dragging_library_card = None;
            ui_state.dragging_audio_row = None;
            let drop_target = ui_state.pending_timeline_drop.take();
            if over_timeline {
                let batch: Vec<(u64, f32, f32)> = drag_ids
                    .iter()
                    .map(|&id| {
                        let (in_r, out_r) = ui_state
                            .media_trim_ranges
                            .get(&id)
                            .copied()
                            .unwrap_or((0.0, 1.0));
                        (id, in_r, out_r)
                    })
                    .collect();
                let was_empty = state.timeline_clips.is_empty();
                let saved_hms = media_import::local_time_hms();
                let prev_overlay_count = state.overlay_track_count();
                let added = match drop_target {
                    Some(TimelineDragTarget::InsertOverlayTrack {
                        insert_track_index,
                        start_secs,
                        ..
                    })
                    | Some(TimelineDragTarget::InsertAudioTrack {
                        insert_track_index,
                        start_secs,
                        ..
                    }) => state.add_media_batch_to_timeline_on_track(
                        &batch,
                        insert_track_index,
                        start_secs,
                        true,
                        saved_hms,
                    ),
                    Some(TimelineDragTarget::ExistingTrack {
                        track_index,
                        start_secs,
                        ..
                    }) => state.add_media_batch_to_timeline_on_track(
                        &batch,
                        track_index,
                        start_secs,
                        false,
                        saved_hms,
                    ),
                    None => state.add_media_batch_to_timeline(&batch, saved_hms),
                };
                if !added.is_empty() {
                    if was_empty {
                        let (vp_w, left_m) = ui_state.timeline_viewport_metrics();
                        state.zoom_for_first_clip_in_empty_timeline(vp_w, left_m);
                        ui_state.timeline_scroll_x = 0.0;
                    }
                    if matches!(
                        drop_target,
                        Some(TimelineDragTarget::InsertOverlayTrack {
                            insert_track_index,
                            ..
                        }) if insert_track_index > prev_overlay_count
                    ) {
                        ui_state.timeline_scroll_y = 0.0;
                    }
                    ui_state.reset_player_cache();
                    let mut dropped_audio = false;
                    for &(id, _, _) in &batch {
                        if let Some(asset) = state.media_by_id(id) {
                            if asset.kind == MediaAssetKind::Audio {
                                dropped_audio = true;
                                if !ui_state.media_waveforms.contains_key(&id) {
                                    let peaks =
                                        audio::extract_audio_waveform_peaks(std::path::Path::new(
                                            &asset.path,
                                        ));
                                    if !peaks.is_empty() {
                                        ui_state.media_waveforms.insert(id, peaks);
                                    }
                                }
                            }
                        }
                    }
                    if dropped_audio {
                        sync_track_live_audio(state, ui_state);
                    }
                }
            }
        } else {
            if is_valid_media_drag_drop_target(
                ui_state.dragging_audio_row.is_some(),
                over_timeline,
                over_media,
            ) {
                ui.ctx()
                    .set_cursor_image(Some(editor_icons.cursor_drag_copy.clone()));
            } else {
                ui.ctx().set_cursor_image(None);
                ui.ctx().set_cursor_icon(CursorIcon::NoDrop);
            }
            if let Some(p) = pointer {
                if !over_timeline {
                    paint_media_drag_preview(
                        ui,
                        p,
                        drag_id,
                        &drag_ids,
                        state,
                        ui_state,
                        editor_icons,
                        cleartype_text,
                    );
                }
            }
            ui.ctx().request_repaint();
        }
    }

    if ui_state.dragging_default_text {
        let timeline_drop = Rect::from_min_max(
            Pos2::new(
                effective_timeline_rect.min.x,
                effective_timeline_rect.min.y + EditorLayoutMetrics::TIMELINE_TOOLBAR_HEIGHT,
            ),
            effective_timeline_rect.max,
        );
        let (pointer, released, cancel) = ui.input(|i| {
            (
                i.pointer.latest_pos(),
                !i.pointer.any_down(),
                i.key_pressed(egui::Key::Escape),
            )
        });
        let over_timeline = pointer.is_some_and(|p| timeline_drop.contains(p));
        if cancel {
            ui_state.dragging_default_text = false;
            ui_state.pending_text_drop_secs = None;
        } else if released {
            ui_state.dragging_default_text = false;
            ui_state.default_text_card_selected = false;
            let snapped_drop = ui_state.pending_text_drop_secs.take();
            if over_timeline {
                let was_empty = !state.has_any_timeline_content();
                let drop_secs = if let Some(s) = snapped_drop {
                    s.max(0.0)
                } else if was_empty {
                    0.0
                } else if let Some(p) = pointer {
                    let (_, left_margin) = ui_state.last_timeline_viewport_metrics;
                    let header_w = if ui_state.timeline_header_folded { 28.0 } else { 124.0 };
                    let origin_x = effective_timeline_rect.min.x + header_w + left_margin - ui_state.timeline_scroll_x;
                    let pps = timeline_layout::timeline_px_per_sec(state.timeline.zoom_level).max(0.001);
                    f64::from((p.x - origin_x) / pps).max(0.0)
                } else {
                    state.timeline_playhead_secs
                };
                if state
                    .add_default_text_clip(drop_secs, ::timeline::DEFAULT_TEXT_DURATION_SECS)
                    .is_some()
                {
                    if was_empty {
                        let (vp_w, left_m) = ui_state.timeline_viewport_metrics();
                        state.zoom_for_first_clip_in_empty_timeline(vp_w, left_m);
                        ui_state.timeline_scroll_x = 0.0;
                    }
                    state.auto_saved_time = Some(media_import::local_time_hms());
                    ui_state.reset_player_cache();
                    ui_state.show_toast("Added Default text to track", ui.input(|i| i.time));
                }
            }
        } else {
            // Exact CapCut 10.0 drag feedback (`media_1797901335517_42446ebf.png` & `fecb22e6.png`):
            // - Outside Timeline drop zone: red `⊘` forbidden cursor + floating `86×86` cyan-bordered
            //   `"Default text"` card snapshot anchored at bottom-center.
            // - Over Timeline drop zone: `DragCopyCursor` (`arrow + [+]`) + NO floating card (Timeline
            //   renders the live terracotta `"Default text"` bar + horizontal cyan track-insertion line).
            if over_timeline {
                ui.ctx()
                    .set_cursor_image(Some(editor_icons.cursor_drag_copy.clone()));
            } else {
                ui.ctx()
                    .set_cursor_image(Some(editor_icons.cursor_drag_forbidden.clone()));
                if let Some(p) = pointer {
                    paint_default_text_drag_preview(ui, p, "Default text", cleartype_text);
                }
            }
            ui.ctx().request_repaint();
        }
    }

    if let Some(payload) = ui_state.dragging_text_item.clone() {
        let timeline_drop = Rect::from_min_max(
            Pos2::new(
                effective_timeline_rect.min.x,
                effective_timeline_rect.min.y + EditorLayoutMetrics::TIMELINE_TOOLBAR_HEIGHT,
            ),
            effective_timeline_rect.max,
        );
        let (pointer, released, cancel) = ui.input(|i| {
            (
                i.pointer.latest_pos(),
                !i.pointer.any_down(),
                i.key_pressed(egui::Key::Escape),
            )
        });
        let over_timeline = pointer.is_some_and(|p| timeline_drop.contains(p));
        if cancel {
            ui_state.dragging_text_item = None;
            ui_state.pending_text_drop_secs = None;
        } else if released {
            ui_state.dragging_text_item = None;
            let snapped_drop = ui_state.pending_text_drop_secs.take();
            if over_timeline {
                let drop_secs = if let Some(s) = snapped_drop {
                    s.max(0.0)
                } else if let Some(p) = pointer {
                    let (_, left_margin) = ui_state.last_timeline_viewport_metrics;
                    let header_w = if ui_state.timeline_header_folded { 28.0 } else { 124.0 };
                    let origin_x = effective_timeline_rect.min.x + header_w + left_margin - ui_state.timeline_scroll_x;
                    let pps = timeline_layout::timeline_px_per_sec(state.timeline.zoom_level).max(0.001);
                    f64::from((p.x - origin_x) / pps).max(0.0)
                } else {
                    state.timeline_playhead_secs
                };
                text_yours_ui::drop_text_yours_payload_on_timeline(
                    payload,
                    drop_secs,
                    state,
                    ui_state,
                    ui.input(|i| i.time),
                );
            }
        } else {
            if over_timeline {
                ui.ctx()
                    .set_cursor_image(Some(editor_icons.cursor_drag_copy.clone()));
            } else {
                ui.ctx()
                    .set_cursor_image(Some(editor_icons.cursor_drag_forbidden.clone()));
                if let Some(p) = pointer {
                    paint_default_text_drag_preview(ui, p, payload.label(), cleartype_text);
                }
            }
            ui.ctx().request_repaint();
        }
    }

    if let Some(payload) = ui_state.dragging_sticker_item.clone() {
        let timeline_drop = Rect::from_min_max(
            Pos2::new(
                effective_timeline_rect.min.x,
                effective_timeline_rect.min.y + EditorLayoutMetrics::TIMELINE_TOOLBAR_HEIGHT,
            ),
            effective_timeline_rect.max,
        );
        let (pointer, released, cancel) = ui.input(|i| {
            (
                i.pointer.latest_pos(),
                !i.pointer.any_down(),
                i.key_pressed(egui::Key::Escape),
            )
        });
        let over_timeline = pointer.is_some_and(|p| timeline_drop.contains(p));
        if cancel {
            ui_state.dragging_sticker_item = None;
            ui_state.pending_text_drop_secs = None;
        } else if released {
            ui_state.dragging_sticker_item = None;
            let snapped_drop = ui_state.pending_text_drop_secs.take();
            if over_timeline {
                let drop_secs = if let Some(s) = snapped_drop {
                    s.max(0.0)
                } else if let Some(p) = pointer {
                    let (_, left_margin) = ui_state.last_timeline_viewport_metrics;
                    let header_w = if ui_state.timeline_header_folded { 28.0 } else { 124.0 };
                    let origin_x =
                        effective_timeline_rect.min.x + header_w + left_margin - ui_state.timeline_scroll_x;
                    let pps = timeline_layout::timeline_px_per_sec(state.timeline.zoom_level).max(0.001);
                    f64::from((p.x - origin_x) / pps).max(0.0)
                } else {
                    state.timeline_playhead_secs
                };
                stickers_panel_ui::drop_sticker_payload_on_timeline(
                    payload,
                    drop_secs,
                    state,
                    ui_state,
                    ui.input(|i| i.time),
                );
            }
        } else {
            if over_timeline {
                ui.ctx()
                    .set_cursor_image(Some(editor_icons.cursor_drag_copy.clone()));
            } else {
                ui.ctx()
                    .set_cursor_image(Some(editor_icons.cursor_drag_forbidden.clone()));
                if let Some(p) = pointer {
                    paint_default_text_drag_preview(ui, p, payload.label(), cleartype_text);
                }
            }
            ui.ctx().request_repaint();
        }
    }

    if let Some(payload) = ui_state.dragging_effect_item.clone() {
        let timeline_drop = Rect::from_min_max(
            Pos2::new(
                effective_timeline_rect.min.x,
                effective_timeline_rect.min.y + EditorLayoutMetrics::TIMELINE_TOOLBAR_HEIGHT,
            ),
            effective_timeline_rect.max,
        );
        let (pointer, released, cancel) = ui.input(|i| {
            (
                i.pointer.latest_pos(),
                !i.pointer.any_down(),
                i.key_pressed(egui::Key::Escape),
            )
        });
        let over_timeline = pointer.is_some_and(|p| timeline_drop.contains(p));
        if cancel {
            ui_state.dragging_effect_item = None;
            ui_state.pending_text_drop_secs = None;
        } else if released {
            ui_state.dragging_effect_item = None;
            let snapped_drop = ui_state.pending_text_drop_secs.take();
            if over_timeline {
                let drop_secs = if let Some(s) = snapped_drop {
                    s.max(0.0)
                } else if let Some(p) = pointer {
                    let (_, left_margin) = ui_state.last_timeline_viewport_metrics;
                    let header_w = if ui_state.timeline_header_folded { 28.0 } else { 124.0 };
                    let origin_x =
                        effective_timeline_rect.min.x + header_w + left_margin - ui_state.timeline_scroll_x;
                    let pps = timeline_layout::timeline_px_per_sec(state.timeline.zoom_level).max(0.001);
                    f64::from((p.x - origin_x) / pps).max(0.0)
                } else {
                    state.timeline_playhead_secs
                };
                effects_panel_ui::drop_effect_payload_on_timeline(
                    payload,
                    drop_secs,
                    state,
                    ui_state,
                    ui.input(|i| i.time),
                );
            }
        } else {
            if over_timeline {
                ui.ctx()
                    .set_cursor_image(Some(editor_icons.cursor_drag_copy.clone()));
            } else {
                ui.ctx()
                    .set_cursor_image(Some(editor_icons.cursor_drag_forbidden.clone()));
                if let Some(p) = pointer {
                    paint_default_text_drag_preview(ui, p, payload.label(), cleartype_text);
                }
            }
            ui.ctx().request_repaint();
        }
    }

    if let Some(payload) = ui_state.dragging_transition_item.clone() {
        let timeline_drop = Rect::from_min_max(
            Pos2::new(
                effective_timeline_rect.min.x,
                effective_timeline_rect.min.y + EditorLayoutMetrics::TIMELINE_TOOLBAR_HEIGHT,
            ),
            effective_timeline_rect.max,
        );
        let (pointer, released, cancel) = ui.input(|i| {
            (
                i.pointer.latest_pos(),
                !i.pointer.any_down(),
                i.key_pressed(egui::Key::Escape),
            )
        });
        let over_timeline = pointer.is_some_and(|p| timeline_drop.contains(p));
        if cancel {
            ui_state.dragging_transition_item = None;
            ui_state.pending_text_drop_secs = None;
        } else if released {
            ui_state.dragging_transition_item = None;
            let snapped_drop = ui_state.pending_text_drop_secs.take();
            if over_timeline {
                let drop_secs = if let Some(s) = snapped_drop {
                    s.max(0.0)
                } else if let Some(p) = pointer {
                    let (_, left_margin) = ui_state.last_timeline_viewport_metrics;
                    let header_w = if ui_state.timeline_header_folded { 28.0 } else { 124.0 };
                    let origin_x = effective_timeline_rect.min.x + header_w + left_margin
                        - ui_state.timeline_scroll_x;
                    let pps =
                        timeline_layout::timeline_px_per_sec(state.timeline.zoom_level).max(0.001);
                    f64::from((p.x - origin_x) / pps).max(0.0)
                } else {
                    state.timeline_playhead_secs
                };
                transitions_panel_ui::drop_transition_payload_on_timeline(
                    payload,
                    drop_secs,
                    state,
                    ui_state,
                    ui.input(|i| i.time),
                );
            }
        } else {
            if over_timeline {
                ui.ctx()
                    .set_cursor_image(Some(editor_icons.cursor_drag_copy.clone()));
            } else {
                ui.ctx()
                    .set_cursor_image(Some(editor_icons.cursor_drag_forbidden.clone()));
                if let Some(p) = pointer {
                    paint_default_text_drag_preview(ui, p, payload.label(), cleartype_text);
                }
            }
            ui.ctx().request_repaint();
        }
    }

    if let Some(payload) = ui_state.dragging_filter_item.clone() {
        let timeline_drop = Rect::from_min_max(
            Pos2::new(
                effective_timeline_rect.min.x,
                effective_timeline_rect.min.y + EditorLayoutMetrics::TIMELINE_TOOLBAR_HEIGHT,
            ),
            effective_timeline_rect.max,
        );
        let (pointer, released, cancel) = ui.input(|i| {
            (
                i.pointer.latest_pos(),
                !i.pointer.any_down(),
                i.key_pressed(egui::Key::Escape),
            )
        });
        let over_timeline = pointer.is_some_and(|p| timeline_drop.contains(p));
        if cancel {
            ui_state.dragging_filter_item = None;
            ui_state.pending_text_drop_secs = None;
        } else if released {
            ui_state.dragging_filter_item = None;
            let snapped_drop = ui_state.pending_text_drop_secs.take();
            if over_timeline {
                let drop_secs = if let Some(s) = snapped_drop {
                    s.max(0.0)
                } else if let Some(p) = pointer {
                    let (_, left_margin) = ui_state.last_timeline_viewport_metrics;
                    let header_w = if ui_state.timeline_header_folded { 28.0 } else { 124.0 };
                    let origin_x = effective_timeline_rect.min.x + header_w + left_margin
                        - ui_state.timeline_scroll_x;
                    let pps =
                        timeline_layout::timeline_px_per_sec(state.timeline.zoom_level).max(0.001);
                    f64::from((p.x - origin_x) / pps).max(0.0)
                } else {
                    state.timeline_playhead_secs
                };
                filters_panel_ui::drop_filter_payload_on_timeline(
                    payload,
                    drop_secs,
                    state,
                    ui_state,
                    ui.input(|i| i.time),
                );
            }
        } else {
            if over_timeline {
                ui.ctx()
                    .set_cursor_image(Some(editor_icons.cursor_drag_copy.clone()));
            } else {
                ui.ctx()
                    .set_cursor_image(Some(editor_icons.cursor_drag_forbidden.clone()));
                if let Some(p) = pointer {
                    paint_default_text_drag_preview(ui, p, payload.label(), cleartype_text);
                }
            }
            ui.ctx().request_repaint();
        }
    }

    // 5. Optional Modify Project Settings, Export, Share, Credits Usage, & Shortcuts modal dialogs.
    if ui_state.modify_dialog_open {
        show_modify_dialog(ui, full, state, ui_state, editor_icons, cleartype_text);
    }
    if ui_state.export_dialog.open {
        if let Some(msg) = crate::export_dialog::show_export_dialog(
            ui,
            full,
            state,
            &mut ui_state.export_dialog,
            &ui_state.media_textures,
            ui_state.player_live_texture.as_ref(),
            editor_icons,
            cleartype_text,
        ) {
            ui_state.show_toast(msg, ui.input(|i| i.time));
        }
    } else if let Some(msg) = ui_state.export_dialog.poll_background_completion(ui.ctx()) {
        ui_state.show_toast(msg, ui.input(|i| i.time));
    }
    show_share_project_dialog(ui, full, state, ui_state, cleartype_text);
    show_empty_export_alert_dialog(ui, full, ui_state, editor_icons, cleartype_text);
    captions_panel_ui::poll_and_show_auto_caption_overlays(ui, full, state, ui_state, brand_mark, cleartype_text);
    transcript_panel_ui::show_transcript_overlays(ui, full, state, ui_state, editor_icons, cleartype_text);
    split_scenes::poll_and_show_split_scenes_modal(ui, full, state, ui_state, brand_mark, cleartype_text);
    reverse_worker::poll_and_show_reverse_modal(ui, full, state, ui_state, brand_mark, cleartype_text);
    show_brand_no_access_alert_dialog(ui, full, editor_icons, cleartype_text);
    poll_timeline_context_async(ui, state, ui_state);
    poll_video_basic_async(ui, state, ui_state);
    show_media_context_menu(ui, full, state, ui_state, editor_icons, cleartype_text);
    show_timeline_clip_context_menu(ui, full, state, ui_state, editor_icons, cleartype_text);
    show_timeline_context_modals(ui, full, state, ui_state, editor_icons, cleartype_text);
    show_media_rename_dialog(ui, full, state, ui_state, cleartype_text);
    show_media_delete_confirm_dialog(ui, full, state, ui_state, editor_icons, cleartype_text);
    timeline_tabs::show_timeline_tab_overlays(ui, full, state, ui_state, editor_icons, cleartype_text);
    let cover_fallback_tex = ui_state
        .player_live_texture
        .as_ref()
        .map(|(_, t)| t.clone())
        .or_else(|| {
            state
                .timeline_clips
                .iter()
                .find_map(|c| ui_state.media_textures.get(&c.media_id).cloned())
        });
    if let Some(cover_outcome) = crate::cover_designer::show_cover_editor_overlays(
        ui,
        full,
        state,
        &mut ui_state.cover_editor,
        cover_fallback_tex.as_ref(),
        editor_icons,
        cleartype_text,
    ) {
        let now_cov = ui.input(|i| i.time);
        match cover_outcome {
            crate::cover_designer::CoverEditorOutcome::Committed { image } => {
                if ui_state.export_dialog.open {
                    ui_state.export_dialog.cover_texture = Some(ui.ctx().load_texture(
                        "ed_export_cover_frame",
                        image,
                        egui::TextureOptions::LINEAR,
                    ));
                    ui_state.export_dialog.custom_cover_path = state
                        .project_cover
                        .as_ref()
                        .and_then(|c| c.rendered_cover_path.clone());
                }
            }
            crate::cover_designer::CoverEditorOutcome::Deleted => {
                ui_state.export_dialog.cover_texture = None;
                ui_state.export_dialog.custom_cover_path = None;
                ui_state.show_toast(::timeline::COVER_DELETED_TOAST, now_cov);
            }
        }
    }
    // Exact CapCut `10.1.0.4336` `VideoAlgController::removeSegment`: if any context menu,
    // modal, or delete dialog removed a clip this frame, immediately cancel & kill its active
    // or queued tasks and repaint so Player returns to `"Player-Timeline 01"` immediately.
    if prune_orphaned_clip_tasks(state, ui_state) {
        ui.ctx().request_repaint();
    }
    if ui_state.audio_translator_confirm_open {
        let est_cost = state
            .selected_clip_audio_basic_snapshot()
            .audio_translator_estimated_credits;
        if let Some(confirmed) = crate::inspector_audio::show_audio_translator_credits_modal(
            ui,
            full,
            est_cost,
            state.credits_balance,
            &mut ui_state.audio_translator_dont_ask_again,
            cleartype_text,
        ) {
            ui_state.audio_translator_confirm_open = false;
            if confirmed {
                audio_translator_worker::start_audio_translator_for_selected_clips(
                    ui.ctx(),
                    state,
                    ui_state,
                    now_secs,
                );
            }
        }
    }
    if let Some(until) = ui_state.audio_translator_toast_until {
        if now_secs < until {
            crate::inspector_audio::paint_audio_translator_completed_toast(
                ui,
                effective_timeline_rect,
                cleartype_text,
            );
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(80));
        } else {
            ui_state.audio_translator_toast_until = None;
        }
    }
    if let Some(msg) = project_inspector::show_select_source_frame_dialog(
        ui,
        full,
        state,
        ui_state,
        cleartype_text,
    ) {
        ui_state.show_toast(msg, ui.input(|i| i.time));
    }
    project_inspector::show_global_auto_adjust_remove_modal(
        ui,
        full,
        state,
        editor_icons,
        cleartype_text,
    );
    project_inspector::show_global_color_match_remove_modal(
        ui,
        full,
        state,
        editor_icons,
        cleartype_text,
    );
    if project_inspector::show_global_volume_remove_modal(
        ui,
        full,
        state,
        editor_icons,
        cleartype_text,
    ) {
        ui_state.reduce_noise_failed.clear();
        ui_state.normalize_loudness_failed.clear();
        timeline_layout::sync_track_live_audio(state, ui_state);
        if state.is_playing && ui_state.timeline_playback.is_some() {
            playback::start_timeline_playback_engine(state, ui_state, ui.ctx());
        }
    }
    if project_inspector::show_global_voice_remove_modal(
        ui,
        full,
        state,
        editor_icons,
        cleartype_text,
    ) {
        ui_state.enhance_voice_failed.clear();
        timeline_layout::sync_track_live_audio(state, ui_state);
        if state.is_playing && ui_state.timeline_playback.is_some() {
            playback::start_timeline_playback_engine(state, ui_state, ui.ctx());
        }
    }
    if project_inspector::show_global_quality_remove_modal(
        ui,
        full,
        state,
        editor_icons,
        cleartype_text,
    ) {
        video_basic_workers::sync_global_quality_workers(
            state,
            ui_state,
            ui.ctx(),
            now_secs,
            false,
        );
    }
    show_credits_usage_dialog(ui, full, state, ui_state, editor_icons, cleartype_text);
    if ui_state.shortcuts_dialog_open {
        let sc_now = ui.input(|i| i.time);
        crate::shortcuts_dialog::show_shortcuts_dialog(
            ui,
            full,
            ui_state,
            editor_icons,
            cleartype_text,
            sc_now,
        );
    }
    if ui_state.linkage_dialog_open {
        let draft = ui_state
            .linkage_dialog_draft
            .get_or_insert(state.timeline.linkage_settings);
        match crate::linkage_dialog::show_linkage_settings_dialog(
            ui,
            full,
            draft,
            &mut ui_state.linkage_overlay_frame_tex,
            editor_icons,
            cleartype_text,
        ) {
            crate::linkage_dialog::LinkageDialogOutcome::Open => {}
            crate::linkage_dialog::LinkageDialogOutcome::Confirmed => {
                if let Some(committed) = ui_state.linkage_dialog_draft.take() {
                    state.timeline.linkage_settings = committed;
                }
                ui_state.linkage_dialog_open = false;
            }
            crate::linkage_dialog::LinkageDialogOutcome::Canceled => {
                ui_state.linkage_dialog_draft = None;
                ui_state.linkage_dialog_open = false;
            }
        }
    }
    if ui_state.voiceover_dialog.open {
        let (vo_now, vo_dt) = ui.input(|i| (i.time, i.stable_dt.clamp(0.0, 0.25)));
        let vo_outcome = crate::voiceover_dialog::show_voiceover_dialog(
            ui,
            full,
            &mut ui_state.voiceover_dialog,
            state.timeline_playhead_secs,
            Some(state.details.projects_root.as_str()),
            editor_icons,
            cleartype_text,
            vo_now,
            vo_dt,
        );
        if let Some(rec) = vo_outcome.recorded {
            let was_empty = state.timeline_clips.is_empty();
            let ts = media_import::local_time_hms();
            if let Some((vo_mid, _)) = state.add_recorded_voiceover(
                rec.path,
                rec.file_name,
                rec.duration_secs,
                rec.start_secs,
                ts,
            ) {
                if was_empty {
                    let (vp_w, left_m) = ui_state.timeline_viewport_metrics();
                    state.zoom_for_first_clip_in_empty_timeline(vp_w, left_m);
                    ui_state.timeline_scroll_x = 0.0;
                }
                if !rec.waveform_peaks.is_empty() {
                    ui_state.media_waveforms.insert(vo_mid, rec.waveform_peaks);
                }
                ui_state.reset_player_cache();
            }
        }
        if let Some(msg) = vo_outcome.toast {
            ui_state.show_toast(&msg, vo_now);
        }
        sync_track_live_audio(state, ui_state);
    }
    if ui_state.screen_recorder.is_active() {
        let sr_now = ui.input(|i| i.time);
        let sr_outcome = ui_state
            .screen_recorder
            .show_all(ui.ctx(), sr_now, editor_icons, cleartype_text);
        if let Some(edit_action) = sr_outcome.edit_action {
            apply_screen_record_edit_action(ui.ctx(), state, ui_state, edit_action, sr_now);
        }
        if let Some(msg) = sr_outcome.toast {
            ui_state.show_toast(&msg, sr_now);
        }
    }

    // CapCut 9.9 REA deselection rules (`VECreator.dll` `ResourceGlobalSelect::unselectResources`
    // + `VECollectionView.qml:217` + `LocalMediaImport2.qml:871,1843,3214` + `MainTimeLine.qml:690`):
    // - Clicking inside Timeline (`MainTimeLineCanvasModelImpl` / `MainTimeLineToolBarModelImpl`),
    // - Clicking blank Media grid or the empty gap between `[Record]` and `[Search]`,
    // - Or switching away from `Media > Import > Media` (`onVisibleChanged`)
    // clears selection and restores `"Player-Timeline 01"`.
    // Clicking `Details`, `Player`, Title Bar, Media toolbar buttons, `AI clipper`, or any popup
    // preserves selection exactly like CapCut.
    if ui.input(|i| {
        i.pointer.primary_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| rects.timeline.contains(p))
    }) {
        ui_state.media_click_deselect_requested = true;
    }
    let media_grid_visible = state.active_media_tab == MediaMainTab::Media
        && state.selected_tree_child == MediaTreeChild::Media
        && state.has_visible_media_in_bin();
    if !media_grid_visible {
        ui_state.media_lv_tooltip = None;
    }
    let media_marquee_active = ui_state.media_marquee.as_ref().is_some_and(|m| m.active);
    if state.has_media_selection()
        && !media_marquee_active
        && (!media_grid_visible
            || (ui_state.media_click_deselect_requested && !ui_state.media_click_over_popup))
    {
        let was_previewing = state.selected_media_id.is_some();
        state.clear_media_selection();
        if was_previewing {
            state.is_playing = false;
            state.preview_time_secs = 0.0;
            ui_state.reset_player_cache();
        }
        ui.ctx().request_repaint();
    }

    // 6. Subtle non-blocking status toast (auto-fades after 2.4s).
    show_status_toast(ui, full, ui_state, cleartype_text);

    command
}

/// Middle-elides long media filenames to fill the full available `max_w` (matching Qt `Text.ElideMiddle`
/// in `MediaInfoView.qml:810`), returning `(displayed, was_truncated)`.
fn elide_middle_filename(
    ui: &egui::Ui,
    cleartype_text: &mut ClearTypeTextCache,
    name: &str,
    font_size: f32,
    max_w: f32,
    fg: Color32,
    bg: Color32,
) -> (String, bool) {
    if cleartype_text.measure_width(ui, name, font_size, CtWeight::Regular, fg, bg) <= max_w {
        return (name.to_owned(), false);
    }
    let chars: Vec<char> = name.chars().collect();
    if chars.len() <= 5 {
        return (name.to_owned(), false);
    }
    // Binary search the maximum total kept characters (`head + tail`) that fit within `max_w`.
    let max_kept = chars.len().saturating_sub(1);
    let mut lo: usize = 2;
    let mut hi: usize = max_kept;
    let mut best: Option<String> = None;
    while lo <= hi {
        let total = (lo + hi) / 2;
        let keep_tail = total / 2;
        let keep_head = total - keep_tail;
        let candidate = format!(
            "{}...{}",
            chars[..keep_head].iter().collect::<String>(),
            chars[chars.len() - keep_tail..].iter().collect::<String>()
        );
        if cleartype_text.measure_width(ui, &candidate, font_size, CtWeight::Regular, fg, bg)
            <= max_w
        {
            best = Some(candidate);
            lo = total + 1;
        } else {
            if total == 0 {
                break;
            }
            hi = total - 1;
        }
    }
    let out = best.unwrap_or_else(|| {
        format!(
            "{}...{}",
            chars[..1].iter().collect::<String>(),
            chars[chars.len() - 1..].iter().collect::<String>()
        )
    });
    (out, true)
}

/// Paints CapCut 10.0's `LVMenu.qml:157-190` popup chrome: deep soft `DropShadow`
/// (`verticalOffset: 30, radius: 50, Alpha50B = #80000000`), `#303030` (`Fill_Background_Level4`),
/// `0.5px` `#000000` outer border (`Line_Level0`), and `0.5px` `#1FFFFFFF` inner rim (`Line_Level3`).
pub(crate) fn paint_lv_menu_surface(painter: &egui::Painter, rect: Rect, radius: u8) {
    let corner = CornerRadius::same(radius);
    let shadow = egui::Shadow {
        offset: [0, 12],
        blur: 36,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, 128),
    };
    painter.add(shadow.as_shape(rect, corner));
    painter.rect_filled(rect, corner, Color32::from_rgb(0x30, 0x30, 0x30));
    painter.rect_stroke(
        rect,
        corner,
        Stroke::new(0.5, Color32::BLACK),
        StrokeKind::Inside,
    );
    painter.rect_stroke(
        rect.shrink(0.5),
        CornerRadius::same(radius.saturating_sub(1)),
        Stroke::new(0.5, Color32::from_rgba_unmultiplied(255, 255, 255, 31)),
        StrokeKind::Inside,
    );
}

fn handle_panel_splitters(
    ui: &egui::Ui,
    grid: Rect,
    rects: &EditorPanelRects,
    state: &mut EditorWorkspaceState,
) {
    let gap = EditorLayoutMetrics::PANEL_GAP;
    // 1. Vertical dividers for right-column full-height layouts (`Vertical` and `Attributes`).
    if matches!(state.layout_mode, EditorLayoutMode::Vertical | EditorLayoutMode::Attributes) {
        let r1 = ui.interact(
            rects.split_media_details,
            egui::Id::NULL.with("ed_split_md"),
            Sense::drag(),
        );
        if r1.hovered() || r1.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        if r1.dragged() {
            let left_total = (rects.timeline.width() - gap).max(200.0);
            state.media_details_ratio =
                (state.media_details_ratio + r1.drag_delta().x / left_total).clamp(0.32, 0.68);
        }

        // 2. Vertical divider between Left Column and Player.
        let r3 = ui.interact(
            rects.split_left_player,
            egui::Id::NULL.with("ed_split_lp"),
            Sense::drag(),
        );
        if r3.hovered() || r3.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        if r3.dragged() {
            let total_w = (grid.width() - gap).max(300.0);
            state.left_column_ratio =
                (state.left_column_ratio + r3.drag_delta().x / total_w).clamp(0.48, 0.78);
        }
    }

    // 3. Horizontal divider between Top panels and Timeline.
    let r2 = ui.interact(
        rects.split_top_timeline,
        egui::Id::NULL.with("ed_split_tt"),
        Sense::drag(),
    );
    if r2.hovered() || r2.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
    }
    if r2.dragged() {
        let total_h = (grid.height() - gap).max(240.0);
        state.top_timeline_ratio =
            (state.top_timeline_ratio + r2.drag_delta().y / total_h).clamp(0.32, 0.72);
    }
}

/// Returns exact CapCut 10.0 `8px` bottom corner rounding for docked panel footers
/// (`CaptionRecognitionPanelView.qml:243` `rightBottomRadius: 8`,
/// `ProjectConfigView.qml:298-299` `leftBottomRadius: 8, rightBottomRadius: 8`,
/// `DraftInspectorConatiner.qml:58-59`).
#[must_use]
pub(crate) const fn panel_footer_corner_radius(round_left: bool, round_right: bool) -> CornerRadius {
    let r = EditorLayoutMetrics::PANEL_RADIUS;
    CornerRadius {
        nw: 0,
        ne: 0,
        sw: if round_left { r } else { 0 },
        se: if round_right { r } else { 0 },
    }
}

/// Paints a docked panel container matching CapCut 10.0 `DraftInspectorConatiner.qml:32-60`:
/// single-pass `42px` `#303030` header (`nw: 8, ne: 8`) + `#262626` body (`sw: 8, se: 8`)
/// without double-feathering the top rounded corners.
fn paint_panel_shell(
    painter: &egui::Painter,
    rect: Rect,
    header_height: f32,
) -> (Rect, Rect) {
    let r = EditorLayoutMetrics::PANEL_RADIUS;
    let clamped_header_h = header_height.min(rect.height()).max(0.0);
    let header_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), clamped_header_h));
    let body_rect = Rect::from_min_max(
        Pos2::new(rect.min.x, header_rect.max.y),
        rect.max,
    );
    painter.rect_filled(
        header_rect,
        CornerRadius { nw: r, ne: r, sw: 0, se: 0 },
        rgb(EditorPalette::PANEL_HEADER_BG),
    );
    if body_rect.is_positive() {
        painter.rect_filled(
            body_rect,
            CornerRadius { nw: 0, ne: 0, sw: r, se: r },
            rgb(EditorPalette::PANEL_BG),
        );
    }
    painter.rect_filled(
        Rect::from_min_size(
            Pos2::new(rect.min.x, (header_rect.max.y - 1.0).round()),
            Vec2::new(rect.width(), 1.0),
        ),
        CornerRadius::ZERO,
        rgb(EditorPalette::HAIRLINE_DARK),
    );
    (header_rect, body_rect)
}

/// Renders CapCut 9.9's `QUITabControlPageBtn.qml`: `8px` horizontal alpha-fade gradient adjacent to
/// a solid `header_bg` `24px` backing (`radius: 8` on the outer corner) with a centered `24×24` pill icon.
fn paint_tab_scroll_page_btn(
    ui: &mut egui::Ui,
    btn_rect: Rect,
    is_right: bool,
    header_bg: Color32,
    tex: &egui::TextureHandle,
    uv: Rect,
    id_seed: &str,
) -> bool {
    let transparent = Color32::from_rgba_unmultiplied(header_bg.r(), header_bg.g(), header_bg.b(), 0);
    let grad_rect = if is_right {
        Rect::from_min_max(Pos2::new(btn_rect.min.x - 8.0, btn_rect.min.y), Pos2::new(btn_rect.min.x, btn_rect.max.y))
    } else {
        Rect::from_min_max(Pos2::new(btn_rect.max.x, btn_rect.min.y), Pos2::new(btn_rect.max.x + 8.0, btn_rect.max.y))
    };
    let (left_c, right_c) = if is_right {
        (transparent, header_bg)
    } else {
        (header_bg, transparent)
    };
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(grad_rect.left_top(), left_c);
    mesh.colored_vertex(grad_rect.right_top(), right_c);
    mesh.colored_vertex(grad_rect.right_bottom(), right_c);
    mesh.colored_vertex(grad_rect.left_bottom(), left_c);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(egui::Shape::mesh(mesh));

    let corner = CornerRadius {
        nw: if is_right { 0 } else { 8 },
        ne: if is_right { 8 } else { 0 },
        sw: 0,
        se: 0,
    };
    ui.painter().rect_filled(btn_rect, corner, header_bg);

    let resp = ui.interact(btn_rect, egui::Id::NULL.with(id_seed), Sense::click());
    let tint = if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::WHITE
    } else {
        Color32::from_rgb(0xEE, 0xEE, 0xF0)
    };
    ui.painter().image(
        tex.id(),
        Rect::from_center_size(btn_rect.center().round(), Vec2::splat(24.0)),
        uv,
        tint,
    );
    resp.clicked()
}


/// Renders CapCut 9.9's instant `LVToolTipWindow.qml` (`#141414`, `radius: 4`, `4px` horizontal / `2px` vertical
/// padding, `#C5C5C5` `11px` Regular) directly at the hovered control point with zero delay.
fn paint_rich_feature_tooltip(
    ui: &egui::Ui,
    anchor: Pos2,
    bounds: Rect,
    title: &str,
    body: &str,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let card_bg = Color32::from_rgb(0x2B, 0x2B, 0x2E);
    let title_fg = rgb(EditorPalette::TEXT_PRIMARY);
    let body_fg = Color32::from_rgb(0x9C, 0x9C, 0xA4);
    let lines: Vec<&str> = body.lines().collect();
    let max_body_w = lines
        .iter()
        .map(|l| cleartype_text.measure_width(ui, l, 11.0, CtWeight::Regular, body_fg, card_bg))
        .fold(0.0_f32, f32::max);
    let title_w = cleartype_text.measure_width(ui, title, 12.5, CtWeight::SemiBold, title_fg, card_bg);
    let card_w = (max_body_w.max(title_w) + 26.0).ceil();
    let card_h = 32.0 + (lines.len() as f32) * 15.0;
    let tip_x = anchor
        .x
        .clamp(bounds.min.x + 4.0, (bounds.max.x - card_w - 4.0).max(bounds.min.x + 4.0))
        .round();
    let tip_y = (anchor.y + 11.0)
        .clamp(bounds.min.y + 4.0, (bounds.max.y - card_h - 4.0).max(bounds.min.y + 4.0))
        .round();
    let tip_pos = Pos2::new(tip_x, tip_y);

    egui::Area::new(egui::Id::NULL.with("ed_lv_rich_tooltip"))
        .order(egui::Order::Tooltip)
        .fixed_pos(tip_pos)
        .interactable(false)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::hover());
            let corner = CornerRadius::same(3);
            ui.painter().rect_filled(rect, corner, card_bg);
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new((rect.min.x + 10.0).round(), (rect.min.y + 15.0).round()),
                title,
                12.5,
                CtWeight::SemiBold,
                title_fg,
                card_bg,
            );
            for (idx, line) in lines.iter().enumerate() {
                let ly = (rect.min.y + 33.0 + (idx as f32) * 15.0).round();
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new((rect.min.x + 10.0).round(), ly),
                    line,
                    11.0,
                    CtWeight::Regular,
                    body_fg,
                    card_bg,
                );
            }
        });
}

pub(crate) fn paint_instant_lv_tooltip(
    ui: &egui::Ui,
    anchor: Pos2,
    bounds: Rect,
    text: &str,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let tip_bg = Color32::from_rgb(0x14, 0x14, 0x14);
    let tip_fg = Color32::from_rgb(0xC5, 0xC5, 0xC5);
    let lines: Vec<&str> = text.lines().collect();
    let max_w = lines
        .iter()
        .map(|l| cleartype_text.measure_width(ui, l, 11.0, CtWeight::Regular, tip_fg, tip_bg))
        .fold(0.0_f32, f32::max);
    let tip_w = (max_w + 10.0).ceil().max(48.0);
    let line_h = 15.0;
    let tip_h = if lines.len() <= 1 {
        18.0
    } else {
        (lines.len() as f32) * line_h + 6.0
    };
    let tip_x = (anchor.x - tip_w * 0.5)
        .clamp(bounds.min.x - 1.0, (bounds.max.x - tip_w - 2.0).max(bounds.min.x))
        .round();
    let tip_y = (anchor.y + 11.0)
        .clamp(bounds.min.y + 4.0, (bounds.max.y - tip_h - 4.0).max(bounds.min.y + 4.0))
        .round();
    let tip_pos = Pos2::new(tip_x, tip_y);

    egui::Area::new(egui::Id::NULL.with("ed_lv_instant_tooltip"))
        .order(egui::Order::Tooltip)
        .fixed_pos(tip_pos)
        .interactable(false)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(tip_w, tip_h), Sense::hover());
            let corner = CornerRadius::same(4);
            let shadow = egui::Shadow {
                offset: [0, 2],
                blur: 8,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 85),
            };
            ui.painter().add(shadow.as_shape(rect, corner));
            ui.painter().rect(
                rect,
                corner,
                tip_bg,
                Stroke::new(0.5, Color32::from_rgba_unmultiplied(0x2A, 0x2A, 0x2E, 180)),
                StrokeKind::Inside,
            );
            if lines.len() <= 1 {
                cleartype_text.paint_center_w(
                    ui,
                    Pos2::new(rect.center().x.round(), rect.center().y.round()),
                    lines.first().copied().unwrap_or(""),
                    11.0,
                    CtWeight::Regular,
                    tip_fg,
                    tip_bg,
                );
            } else {
                for (idx, line) in lines.iter().enumerate() {
                    let ly = (rect.min.y + 3.0 + (idx as f32) * line_h + line_h * 0.5).round();
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new((rect.min.x + 6.0).round(), ly),
                        line,
                        11.0,
                        CtWeight::Regular,
                        tip_fg,
                        tip_bg,
                    );
                }
            }
        });
}

fn show_status_toast(
    ui: &egui::Ui,
    window_rect: Rect,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let now = ui.input(|i| i.time);
    let Some((ref msg, started)) = ui_state.status_toast else {
        return;
    };
    let elapsed = (now - started).max(0.0);
    if elapsed >= 2.4 {
        ui_state.status_toast = None;
        return;
    }
    ui.ctx().request_repaint();
    let toast_bg = Color32::from_rgb(0x32, 0x32, 0x37);
    let tw = cleartype_text.measure_width(ui, msg, 11.5, CtWeight::Medium, Color32::WHITE, toast_bg);
    let size = Vec2::new((tw + 26.0).round(), 28.0);
    let pos = Pos2::new(
        (window_rect.center().x - size.x * 0.5).round(),
        (window_rect.min.y + 42.0).round(),
    );
    egui::Area::new(egui::Id::NULL.with("ed_status_toast"))
        .order(egui::Order::Tooltip)
        .fixed_pos(pos)
        .interactable(false)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            ui.painter().rect(
                rect,
                CornerRadius::same(6),
                toast_bg,
                Stroke::new(1.0, Color32::from_rgb(0x46, 0x46, 0x4E)),
                StrokeKind::Inside,
            );
            cleartype_text.paint_center_w(
                ui,
                rect.center().round(),
                msg,
                11.5,
                CtWeight::Medium,
                Color32::WHITE,
                toast_bg,
            );
        });
}

/// Paints a crisp 7×4 upward (`expanded = true`) or downward (`expanded = false`) chevron.
fn paint_small_chevron(painter: &egui::Painter, center: Pos2, expanded: bool, color: Color32) {
    let stroke = Stroke::new(1.3, color);
    let pts = if expanded {
        vec![
            Pos2::new(center.x - 3.2, center.y + 1.5),
            Pos2::new(center.x, center.y - 1.7),
            Pos2::new(center.x + 3.2, center.y + 1.5),
        ]
    } else {
        vec![
            Pos2::new(center.x - 3.2, center.y - 1.5),
            Pos2::new(center.x, center.y + 1.7),
            Pos2::new(center.x + 3.2, center.y - 1.5),
        ]
    };
    painter.add(Shape::line(pts, stroke));
}

/// Computes unfeathered axis-aligned quads and diagonal arc segments for a dashed rounded rectangle
/// (`QUIShapeRectangle` `ShapePath.DashLine`).
fn collect_dashed_rounded_rect_primitives(
    rect: Rect,
    radius: f32,
    stroke_w: f32,
    dash_len: f32,
    gap_len: f32,
) -> (Vec<Rect>, Vec<[Pos2; 2]>) {
    let r = radius.min(rect.width() * 0.5).min(rect.height() * 0.5);
    let mut poly: Vec<Pos2> = Vec::with_capacity(48);
    let corners = [
        (Pos2::new(rect.max.x - r, rect.min.y + r), -std::f32::consts::FRAC_PI_2, 0.0),
        (Pos2::new(rect.max.x - r, rect.max.y - r), 0.0, std::f32::consts::FRAC_PI_2),
        (Pos2::new(rect.min.x + r, rect.max.y - r), std::f32::consts::FRAC_PI_2, std::f32::consts::PI),
        (Pos2::new(rect.min.x + r, rect.min.y + r), std::f32::consts::PI, 1.5 * std::f32::consts::PI),
    ];
    for (center, a0, a1) in corners {
        for s in 0..=4 {
            let a = a0 + (a1 - a0) * (s as f32 / 4.0);
            poly.push(Pos2::new(center.x + r * a.cos(), center.y + r * a.sin()));
        }
    }
    if let Some(&first) = poly.first() {
        poly.push(first);
    }

    let pattern = dash_len + gap_len;
    let half_w = stroke_w * 0.5;
    let crisp_axis_quads = stroke_w <= 1.25;
    let mut quads = Vec::new();
    let mut segments = Vec::new();
    let mut dist = 0.0_f32;
    for seg in poly.windows(2) {
        let a = seg[0];
        let b = seg[1];
        let seg_len = a.distance(b);
        if seg_len < 0.01 {
            continue;
        }
        let is_horiz = (a.y - b.y).abs() < 0.01;
        let is_vert = (a.x - b.x).abs() < 0.01;
        let dir = (b - a) / seg_len;
        let mut cursor = 0.0_f32;
        while cursor < seg_len {
            let phase = dist % pattern;
            let in_dash = phase < dash_len;
            let rem_phase = if in_dash { dash_len - phase } else { pattern - phase };
            let step = rem_phase.min(seg_len - cursor);
            if in_dash && step > 0.2 {
                let p0 = a + dir * cursor;
                let p1 = a + dir * (cursor + step);
                if crisp_axis_quads && (is_horiz || is_vert) {
                    let q = if is_horiz {
                        Rect::from_min_max(
                            Pos2::new(p0.x.min(p1.x), p0.y - half_w),
                            Pos2::new(p0.x.max(p1.x), p0.y + half_w),
                        )
                    } else {
                        Rect::from_min_max(
                            Pos2::new(p0.x - half_w, p0.y.min(p1.y)),
                            Pos2::new(p0.x + half_w, p0.y.max(p1.y)),
                        )
                    };
                    quads.push(q);
                } else {
                    segments.push([p0, p1]);
                }
            }
            cursor += step;
            dist += step;
        }
    }
    (quads, segments)
}

/// Paints a clean dashed rounded rectangle matching Qt `QUIShapeRectangle` `ShapePath.DashLine`.
pub(super) fn paint_dashed_rounded_rect(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    stroke_w: f32,
    color: Color32,
    dash_len: f32,
    gap_len: f32,
) {
    let (quads, segments) =
        collect_dashed_rounded_rect_primitives(rect, radius, stroke_w, dash_len, gap_len);
    if !quads.is_empty() {
        let mut mesh = egui::Mesh::default();
        for q in quads {
            push_crisp_quad(&mut mesh, q, color);
        }
        painter.add(egui::Shape::mesh(mesh));
    }
    if !segments.is_empty() {
        let stroke = Stroke::new(stroke_w, color);
        for seg in segments {
            painter.line_segment(seg, stroke);
        }
    }
}

/// Greedy path/word wrapper so long Windows paths cleanly wrap across 2+ lines inside `Details`.
fn wrap_text_lines(
    ui: &egui::Ui,
    cleartype_text: &mut ClearTypeTextCache,
    text: &str,
    pixel_size: f32,
    max_width: f32,
    fg: Color32,
    bg: Color32,
) -> Vec<String> {
    if cleartype_text.measure_width(ui, text, pixel_size, CtWeight::Regular, fg, bg) <= max_width {
        return vec![text.to_owned()];
    }
    let mut lines = Vec::new();
    let mut cur = String::new();
    for ch in text.chars() {
        let mut candidate = cur.clone();
        candidate.push(ch);
        if !cur.is_empty()
            && cleartype_text.measure_width(ui, &candidate, pixel_size, CtWeight::Regular, fg, bg)
                > max_width
        {
            // Prefer breaking right after `/` when possible for clean path wrapping.
            if let Some(slash_idx) = cur.rfind('/') {
                if slash_idx > 4 && slash_idx + 1 < cur.len() {
                    let head = cur[..=slash_idx].to_owned();
                    let tail = cur[slash_idx + 1..].to_owned();
                    lines.push(head);
                    cur = tail;
                    cur.push(ch);
                    continue;
                }
            }
            lines.push(std::mem::take(&mut cur));
        }
        cur.push(ch);
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// Applies CapCut 10.2 `RecordPlaybackWindow`'s `Edit more` or `Recommended tools` completion:
/// imports the recorded screen MP4 (and optional `SeparateTracks` camera MP4 on overlay Track 1)
/// into `Media > Import > Media`, appends directly to the Timeline, kicks off background
/// thumbnail/filmstrip/atlas/waveform enrichment, and routes any clicked recommended tool deep-link.
pub(crate) fn apply_screen_record_edit_action(
    ctx: &egui::Context,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    action: crate::screen_recorder_ui::ScreenRecordEditAction,
    now: f64,
) {
    let file_name = action
        .path
        .file_name()
        .and_then(|n| n.to_str())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| "screen_recording.mp4".to_string());
    let path_str = action.path.to_string_lossy().replace('\\', "/");
    let saved_hms = media_import::local_time_hms();
    let was_empty = state.timeline_clips.is_empty();

    let (media_id, _) = state.upsert_imported_media(
        path_str,
        file_name.clone(),
        MediaAssetKind::Video,
        action.duration_secs.max(0.2),
        action.width,
        action.height,
        action.fps.max(1.0),
        saved_hms.clone(),
    );

    let screen_clip_id = state.add_media_to_timeline(media_id, 0.0, 1.0, saved_hms.clone());
    let screen_start_secs = screen_clip_id
        .and_then(|cid| state.timeline_clips.iter().find(|c| c.id == cid))
        .map(|c| c.start_secs)
        .unwrap_or(0.0);

    if screen_clip_id.is_some() {
        if was_empty {
            let (vp_w, left_m) = ui_state.timeline_viewport_metrics();
            state.zoom_for_first_clip_in_empty_timeline(vp_w, left_m);
            ui_state.timeline_scroll_x = 0.0;
        }
        state.clear_media_selection();
        ui_state.reset_player_cache();
    }

    // Background thumbnail & filmstrip decode into the existing realtime MediaImportEvent pipeline.
    let spawn_enrichment = |ui_state: &mut EditorUiState,
                            mid: u64,
                            bg_path: std::path::PathBuf,
                            bg_dur: f64,
                            bg_w: u32,
                            bg_h: u32| {
        let job_id = 0x9000_0000_u64.wrapping_add(mid);
        ui_state.media_import_jobs.insert(job_id, mid);
        let tx = ui_state.media_import_sender();
        let bg_ctx = ctx.clone();
        std::thread::spawn(move || {
            if let Some(frame) = media::decode_video_frame_fast(&bg_path, bg_w, bg_h) {
                let img = egui::ColorImage::from_rgba_unmultiplied(frame.dimensions(), &frame.rgba);
                let _ = tx.send(MediaImportEvent::PreviewFrame { job_id, image: img });
                bg_ctx.request_repaint();
            }
            if let Some(strip) = media::decode_video_filmstrip(&bg_path, bg_dur) {
                let img = egui::ColorImage::from_rgba_unmultiplied(strip.dimensions(), &strip.rgba);
                let _ = tx.send(MediaImportEvent::Filmstrip { job_id, image: img });
                bg_ctx.request_repaint();
            }
            if let Some(atlas) = media::decode_video_timeline_atlas(&bg_path, bg_dur) {
                let img = egui::ColorImage::from_rgba_unmultiplied(atlas.dimensions(), &atlas.rgba);
                let _ = tx.send(MediaImportEvent::TimelineAtlas { job_id, image: img });
                bg_ctx.request_repaint();
            }
            let peaks = audio::extract_audio_waveform_peaks(&bg_path);
            if !peaks.is_empty() {
                let _ = tx.send(MediaImportEvent::Waveform { job_id, peaks });
                bg_ctx.request_repaint();
            }
        });
    };

    spawn_enrichment(
        ui_state,
        media_id,
        action.path.clone(),
        action.duration_secs.max(0.2),
        action.width,
        action.height,
    );

    // CapCut 10.2 `SeparateTracks` mode: import camera MP4 onto overlay Track 1 aligned at
    // `screen_start_secs` with `HeadFrameWindow`'s exact normalized placement!
    let mut camera_clip_id = None;
    if let Some(cam_path) = action.camera_path {
        let cam_name = cam_path
            .file_name()
            .and_then(|n| n.to_str())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| "camera_recording.mp4".to_string());
        let cam_path_str = cam_path.to_string_lossy().replace('\\', "/");
        let (cam_dur, cam_w, cam_h, cam_fps) = if cam_path.exists() {
            media::probe_with_ffprobe(&cam_path)
        } else {
            (action.duration_secs.max(0.2), 480, 480, action.fps.max(1.0))
        };
        let cam_dur = if cam_dur > 0.1 {
            cam_dur
        } else {
            action.duration_secs.max(0.2)
        };
        let cam_w = if cam_w > 0 { cam_w } else { 480 };
        let cam_h = if cam_h > 0 { cam_h } else { 480 };
        let cam_fps = if cam_fps > 0.5 {
            cam_fps
        } else {
            action.fps.max(1.0)
        };

        let (cam_mid, _) = state.upsert_imported_media(
            cam_path_str,
            cam_name,
            MediaAssetKind::Video,
            cam_dur,
            cam_w,
            cam_h,
            cam_fps,
            saved_hms.clone(),
        );
        if let Some(cid) = state.add_media_to_timeline_on_track(
            cam_mid,
            0.0,
            1.0,
            1,
            screen_start_secs,
            false,
            saved_hms,
        ) {
            camera_clip_id = Some(cid);
            if let (Some([nx, ny, nw, nh]), Some(clip)) = (
                action.camera_rect_norm,
                state.timeline_clips.iter_mut().find(|c| c.id == cid),
            ) {
                let scale_pct = (nh.min(nw) * 100.0).clamp(15.0, 100.0);
                clip.transform.scale_x = scale_pct;
                clip.transform.scale_y = scale_pct;
                clip.transform.uniform_scale = true;
                let cx_norm = (nx + nw * 0.5) - 0.5;
                let cy_norm = (ny + nh * 0.5) - 0.5;
                clip.transform.pos_x = (cx_norm * action.width as f32).round();
                clip.transform.pos_y = -(cy_norm * action.height as f32).round();
                if action.camera_is_circle {
                    state.mask_round_corners = 100.0;
                }
            }
        }
        spawn_enrichment(ui_state, cam_mid, cam_path, cam_dur, cam_w, cam_h);
    }

    match action.recommended_tool {
        Some(::timeline::ScreenRecordRecommendedTool::AutoCaptions) => {
            state.active_media_tab = MediaMainTab::Captions;
            ui_state.show_toast(format!("Added {file_name} - Auto captions ready"), now);
        }
        Some(::timeline::ScreenRecordRecommendedTool::Retouch) => {
            if let Some(cid) = camera_clip_id.or(screen_clip_id) {
                state.select_single_timeline_clip(cid);
            }
            state.video_inspector_tab = VideoInspectorTab::Video;
            state.video_sub_tab = VideoBasicSubTab::Retouch;
            ui_state.show_toast(format!("Added {file_name} - Retouch ready"), now);
        }
        Some(::timeline::ScreenRecordRecommendedTool::EnhanceVoice) => {
            if let Some(cid) = screen_clip_id {
                state.select_single_timeline_clip(cid);
            }
            state.video_inspector_tab = VideoInspectorTab::Audio;
            state.audio_inspector_tab = AudioInspectorTab::Basic;
            ui_state.show_toast(format!("Added {file_name} - Enhance voice ready"), now);
        }
        Some(::timeline::ScreenRecordRecommendedTool::ChangeVoice) => {
            if let Some(cid) = screen_clip_id {
                state.select_single_timeline_clip(cid);
            }
            state.video_inspector_tab = VideoInspectorTab::Audio;
            state.audio_inspector_tab = AudioInspectorTab::VoiceChanger;
            ui_state.show_toast(format!("Added {file_name} - Change voice ready"), now);
        }
        Some(::timeline::ScreenRecordRecommendedTool::TextToSpeech) => {
            state.active_media_tab = MediaMainTab::Text;
            ui_state.show_toast(format!("Added {file_name} - Text to speech ready"), now);
        }
        None => {
            state.active_media_tab = MediaMainTab::Media;
            state.selected_tree_child = MediaTreeChild::Media;
            ui_state.show_toast(format!("Added {file_name} to timeline"), now);
        }
    }
    sync_track_live_audio(state, ui_state);
}
