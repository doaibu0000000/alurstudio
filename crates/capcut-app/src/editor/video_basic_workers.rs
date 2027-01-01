//! Real non-blocking background workers & disk persistence for CapCut 10.0's `Video > Basic`
//! Inspector:
//! - Content-addressed FFmpeg effect cache (`Stabilize` 2-pass `vidstab`, `Enhance quality`,
//!   `Reduce image noise`, `Optical flow` `minterpolate`, `Remove flickers` `deflicker`,
//!   `Motion blur` `tmix`, `AI remove` `delogo`, `AI expand` blurred aspect canvas, `AI remix`
//!   local style filter) with real-time `-progress pipe:1` percent reporting.
//! - Pure-Rust CV `Auto reframe` saliency tracker -> smooth `Scale` & `Position X/Y` keyframes.
//! - Pure-Rust CV `Camera tracking` template tracker -> subject-locked `Position X/Y` keyframes.
//! - Windows SAPI TTS `.wav` generator for `Lip sync` (`Audio Track` placement + optional
//!   background sound mute; neural mouth re-animation is honestly noted as cloud-only).
//! - Win32 image picker for `Canvas > Brand`.
//! - `%LOCALAPPDATA%\AlurStudio\User Data\Config\relight_presets.json` persistence for `Relight`.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};

use capcut_core::editor::{
    ImportedMediaAsset, MediaAssetKind, VideoOpticalFlowFps, VideoReduceNoiseLevel,
};
use media::hidden_command;
#[cfg(not(test))]
use ::timeline::{parse_relight_presets_json, serialize_relight_presets_json};
use ::timeline::{
    AUTO_REMOVAL_CANCELED_TOAST, AUTO_REMOVAL_COMPLETED_TOAST, AUTO_REMOVAL_OUTPUT_MAX_LONG_EDGE,
    AUTO_REMOVAL_FAILED_TOAST, AUTO_REMOVAL_TASK_LABEL, AutoRemovalPhase, AutoRemovalStrokeStyle,
    CUSTOM_REMOVAL_CANCELED_TOAST, CUSTOM_REMOVAL_COMPLETED_TOAST,
    CUSTOM_REMOVAL_EMPTY_STROKE_TOAST, CUSTOM_REMOVAL_FAILED_TOAST, CUSTOM_REMOVAL_TASK_LABEL,
    ENHANCE_QUALITY_APPLIED_TOAST, ENHANCE_QUALITY_CANCELED_TOAST, ENHANCE_QUALITY_FAILED_TOAST,
    ENHANCE_QUALITY_TASK_LABEL, EnhanceQualityPhase, RelightPresetRecord, STABILIZE_SWITCHED_TOAST,
    StabilizeTrajectory, TimelineClip, analyze_saliency_centers_luma,
    detect_local_ai_remix_style, enhance_quality_level_params, stabilize_level_params,
    target_aspect_for_ai_expand_idx, target_aspect_for_auto_reframe_idx,
    track_template_sequence_luma,
};

use crate::video_transform_ui::VideoBasicAction;

use super::media_context_menu::pick_single_file_win32;
use super::*;

/// Async events delivered from `Video > Basic` background workers back to the UI thread.
pub enum VideoFxAsyncEvent {
    ProcessedClipProgress {
        clip_id: u64,
        label: String,
        pct: u8,
    },
    ProcessedClipReady {
        clip_id: u64,
        sig: u64,
        path: PathBuf,
        label: String,
        is_photo: bool,
    },
    ProcessedClipFailed {
        clip_id: u64,
        sig: u64,
        message: String,
    },
    StabilizeProgress {
        clip_id: u64,
        pct: f32,
    },
    StabilizeTrajectoryReady {
        clip_id: u64,
        motion_sig: u64,
        trajectory: StabilizeTrajectory,
    },
    StabilizeFailed {
        clip_id: u64,
        motion_sig: u64,
        message: String,
    },
    EnhanceQualityPhaseChanged {
        clip_id: u64,
        eq_sig: u64,
        phase: EnhanceQualityPhase,
    },
    EnhanceQualityReady {
        clip_id: u64,
        eq_sig: u64,
        fx_sig: Option<u64>,
        path: PathBuf,
        is_photo: bool,
    },
    EnhanceQualityFailed {
        clip_id: u64,
        eq_sig: u64,
        message: String,
    },
    AutoRemovalPhaseChanged {
        clip_id: u64,
        rmbg_sig: u64,
        phase: AutoRemovalPhase,
        exact_pct: f32,
    },
    AutoRemovalReady {
        clip_id: u64,
        rmbg_sig: u64,
        path: PathBuf,
        is_photo: bool,
        photo_rgba: Option<(u32, u32, Vec<u8>)>,
    },
    AutoRemovalFailed {
        clip_id: u64,
        rmbg_sig: u64,
        message: String,
    },
    CustomRemovalPhaseChanged {
        clip_id: u64,
        mask_sig: u64,
        phase: AutoRemovalPhase,
    },
    CustomRemovalReady {
        clip_id: u64,
        mask_sig: u64,
        output: super::custom_removal_engine::CustomRemovalJobOutput,
    },
    CustomRemovalFailed {
        clip_id: u64,
        mask_sig: u64,
        message: String,
    },
    AutoReframeDone {
        clip_id: u64,
        scale_pct: f32,
        keyframes: Vec<(f64, f32, f32)>,
        target_ratio_label: Option<String>,
    },
    CameraTrackingDone {
        clip_id: u64,
        scale_pct: f32,
        keyframes: Vec<(f64, f32, f32)>,
    },
    LipSyncAudioReady {
        clip_id: u64,
        asset: Result<ImportedMediaAsset, String>,
        keep_bg_sound: bool,
    },
    CanvasBrandImagePicked {
        clip_id: u64,
        path: PathBuf,
    },
}

/// Deterministic FFmpeg processing plan for a clip's active heavy `Video > Basic` effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct VideoFxFfmpegPlan {
    pub needs_vidstab: bool,
    pub vidstab_smoothing: u32,
    pub vidstab_zoom: i32,
    pub vf_chain: Vec<String>,
    pub ai_expand_dims: Option<(u32, u32)>,
    pub label: String,
}

impl VideoFxFfmpegPlan {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        !self.needs_vidstab && self.vf_chain.is_empty() && self.ai_expand_dims.is_none()
    }
}

/// Resolves the active project's isolated `VideoBasic` cache folder
/// (`%LOCALAPPDATA%\AlurStudio\User Data\Cache\Projects\<draft_id>\VideoBasic`).
#[must_use]
pub(crate) fn video_basic_cache_dir() -> PathBuf {
    super::project_cache_subdir("VideoBasic")
}

/// Resolves `%LOCALAPPDATA%\AlurStudio\User Data\Config\relight_presets.json`.
#[cfg(not(test))]
#[must_use]
fn relight_presets_config_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("AlurStudio")
        .join("User Data")
        .join("Config")
        .join("relight_presets.json")
}

/// Lazily loads saved user `Relight` presets once from disk.
pub(super) fn ensure_relight_presets_loaded(ui_state: &mut EditorUiState) {
    if ui_state.relight_presets_loaded {
        return;
    }
    ui_state.relight_presets_loaded = true;
    #[cfg(not(test))]
    {
        let path = relight_presets_config_path();
        if let Ok(raw) = std::fs::read_to_string(path) {
            ui_state.relight_saved_presets = parse_relight_presets_json(&raw);
        }
    }
}

/// Persists `ui_state.relight_saved_presets` to `relight_presets.json`.
fn persist_relight_presets(presets: &[RelightPresetRecord]) {
    #[cfg(not(test))]
    {
        let path = relight_presets_config_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let json = serialize_relight_presets_json(presets);
        let _ = std::fs::write(path, json);
    }
    #[cfg(test)]
    let _ = presets;
}

pub(super) fn ensure_video_fx_async_sender(
    ui_state: &mut EditorUiState,
) -> mpsc::Sender<VideoFxAsyncEvent> {
    if let Some(ref tx) = ui_state.video_fx_async_tx {
        return tx.clone();
    }
    let (tx, rx) = mpsc::channel();
    ui_state.video_fx_async_tx = Some(tx.clone());
    ui_state.video_fx_async_rx = Some(rx);
    tx
}

/// Resolves the level-independent cached `.trf` motion file path for `motion_sig`.
#[must_use]
pub(super) fn stabilize_trf_cache_path(motion_sig: u64) -> PathBuf {
    video_basic_cache_dir().join(format!("stab_motion_{motion_sig:016x}.trf"))
}

/// Triggers real CapCut 10.0 `Video > Basic > Stabilize` motion trajectory analysis
/// (`ffmpeg vidstabdetect=fileformat=ascii`) with 1-decimal live progress (`Processing %.1f%%`)
/// and persistent `.trf` caching so subsequent `Level` switches are O(1) instant.
pub(super) fn trigger_stabilize_analysis_for_clip(
    clip: &TimelineClip,
    asset: &ImportedMediaAsset,
    ui_state: &mut EditorUiState,
    ctx: &egui::Context,
    now: f64,
) {
    if !clip.quick_tools.stabilize
        || asset.kind == MediaAssetKind::Photo
        || !Path::new(&asset.path).is_file()
    {
        if let Some(flag) = ui_state.stabilize_cancel_flags.remove(&clip.id) {
            flag.store(true, Ordering::Relaxed);
        }
        ui_state.stabilize_queued_clips.remove(&clip.id);
        ui_state.stabilize_progress_pct.remove(&clip.id);
        return;
    }

    let motion_sig = clip.stabilize_motion_signature(&asset.path);
    if ui_state.stabilize_trajectories.contains_key(&motion_sig) {
        ui_state.stabilize_queued_clips.remove(&clip.id);
        ui_state.stabilize_progress_pct.remove(&clip.id);
        ui_state.task_center_last_finished = Some(("Stabilize".to_owned(), now));
        ui_state.task_center_last_finished_clip_id = Some(clip.id);
        ui_state.timeline_still_key = None;
        ui_state.timeline_seek_dirty = true;
        return;
    }

    let trf_path = stabilize_trf_cache_path(motion_sig);
    if trf_path.is_file()
        && let Ok(raw) = std::fs::read_to_string(&trf_path)
        && raw.starts_with("VID.STAB")
    {
        let traj = StabilizeTrajectory::from_vidstab_ascii_trf(&raw, asset.width, asset.height, asset.fps);
        ui_state.stabilize_trajectories.insert(motion_sig, traj);
        ui_state.stabilize_queued_clips.remove(&clip.id);
        ui_state.stabilize_progress_pct.remove(&clip.id);
        ui_state.task_center_last_finished = Some(("Stabilize".to_owned(), now));
        ui_state.task_center_last_finished_clip_id = Some(clip.id);
        ui_state.timeline_still_key = None;
        ui_state.timeline_seek_dirty = true;
        return;
    }

    if ui_state.stabilize_in_flight.contains(&motion_sig) {
        ui_state.stabilize_queued_clips.remove(&clip.id);
        ui_state.stabilize_progress_pct.entry(clip.id).or_insert(0.0);
        return;
    }

    // CapCut `10.1.0.4336` per-clip mission queue: when `Enhance quality` is already running on
    // this clip (e.g. clicking `HD`), keep `Stabilize` queued at `0%` (`Waiting...`) until
    // `Enhance quality` finishes, then dequeue and run `Stabilize` immediately.
    if ui_state.enhance_quality_progress.contains_key(&clip.id)
        && !ui_state.enhance_quality_queued_clips.contains(&clip.id)
    {
        ui_state.stabilize_queued_clips.insert(clip.id);
        ui_state.stabilize_progress_pct.insert(clip.id, 0.0);
        return;
    }
    ui_state.stabilize_queued_clips.remove(&clip.id);

    let cancel = Arc::new(AtomicBool::new(false));
    ui_state.stabilize_in_flight.insert(motion_sig);
    ui_state.stabilize_progress_pct.insert(clip.id, 0.0);
    ui_state.stabilize_cancel_flags.insert(clip.id, Arc::clone(&cancel));

    let tx = ensure_video_fx_async_sender(ui_state);
    let clip_id = clip.id;
    let src_path = asset.path.clone();
    let src_w = asset.width.max(16);
    let src_h = asset.height.max(16);
    let src_fps = if asset.fps > 1.0 { asset.fps } else { 30.0 };
    let trim_in = clip.trim_in_secs.max(0.0);
    let clip_dur = (clip.trim_out_secs - clip.trim_in_secs).max(0.2);
    let dir = video_basic_cache_dir();
    let cache_scope = super::active_project_cache_scope();
    let tmp_name = format!("stab_motion_{motion_sig:016x}.tmp.trf");
    let final_name = format!("stab_motion_{motion_sig:016x}.trf");
    let ctx_clone = ctx.clone();

    std::thread::spawn(move || {
        super::pin_worker_thread_cache_scope(&cache_scope);
        if let Err(e) = std::fs::create_dir_all(&dir) {
            let _ = tx.send(VideoFxAsyncEvent::StabilizeFailed {
                clip_id,
                motion_sig,
                message: format!("Cannot create cache folder: {e}"),
            });
            ctx_clone.request_repaint();
            return;
        }

        let vf = format!("vidstabdetect=shakiness=6:accuracy=9:fileformat=ascii:result={tmp_name}");
        let args = vec![
            "-y".to_owned(),
            "-v".to_owned(),
            "error".to_owned(),
            "-stats_period".to_owned(),
            "0.1".to_owned(),
            "-progress".to_owned(),
            "pipe:1".to_owned(),
            "-nostats".to_owned(),
            "-ss".to_owned(),
            format!("{trim_in:.3}"),
            "-t".to_owned(),
            format!("{clip_dur:.3}"),
            "-i".to_owned(),
            src_path,
            "-an".to_owned(),
            "-vf".to_owned(),
            vf,
            "-f".to_owned(),
            "null".to_owned(),
            "-".to_owned(),
        ];

        let spawn_res = hidden_command("ffmpeg")
            .current_dir(&dir)
            .args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();

        let tmp_path = dir.join(&tmp_name);
        let final_path = dir.join(&final_name);

        let mut ok = false;
        if let Ok(mut child) = spawn_res {
            let mut last_pct = 0.0_f32;
            if let Some(stdout) = child.stdout.take() {
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    if cancel.load(Ordering::Relaxed) {
                        let _ = child.kill();
                        break;
                    }
                    if let Some(us_str) = line.strip_prefix("out_time_us=")
                        && let Ok(us) = us_str.trim().parse::<u64>()
                    {
                        let pct = (((us as f64) / 1_000_000.0 / clip_dur) * 100.0)
                            .clamp(0.1, 99.9) as f32;
                        if pct >= last_pct + 0.3 {
                            last_pct = pct;
                            let _ = tx.send(VideoFxAsyncEvent::StabilizeProgress { clip_id, pct });
                            ctx_clone.request_repaint();
                        }
                    }
                }
            }
            if !cancel.load(Ordering::Relaxed) {
                ok = child
                    .wait_with_output()
                    .is_ok_and(|o| o.status.success() && tmp_path.is_file());
            } else {
                let _ = child.wait();
            }
        }

        if cancel.load(Ordering::Relaxed) {
            let _ = std::fs::remove_file(&tmp_path);
            let _ = tx.send(VideoFxAsyncEvent::StabilizeFailed {
                clip_id,
                motion_sig,
                message: String::new(),
            });
            ctx_clone.request_repaint();
            return;
        }

        if ok && std::fs::rename(&tmp_path, &final_path).is_ok() {
            let raw = std::fs::read_to_string(&final_path).unwrap_or_default();
            let trajectory = StabilizeTrajectory::from_vidstab_ascii_trf(&raw, src_w, src_h, src_fps);
            let _ = tx.send(VideoFxAsyncEvent::StabilizeProgress {
                clip_id,
                pct: 100.0,
            });
            let _ = tx.send(VideoFxAsyncEvent::StabilizeTrajectoryReady {
                clip_id,
                motion_sig,
                trajectory,
            });
        } else {
            let _ = std::fs::remove_file(&tmp_path);
            let _ = tx.send(VideoFxAsyncEvent::StabilizeFailed {
                clip_id,
                motion_sig,
                message: "Couldn't stabilize video. Try again.".to_owned(),
            });
        }
        ctx_clone.request_repaint();
    });
}

/// Dequeues the next waiting visual feature (`Stabilize` or `Enhance quality`) on `clip_id`
/// once the currently running feature on that clip completes, fails, or is canceled.
pub(super) fn dequeue_pending_clip_visual_tasks(
    clip_id: u64,
    state: &EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    ctx: &egui::Context,
    now: f64,
) {
    if ui_state.stabilize_queued_clips.contains(&clip_id)
        && !ui_state.enhance_quality_progress.contains_key(&clip_id)
    {
        ui_state.stabilize_queued_clips.remove(&clip_id);
        if let Some(clip) = state.timeline_clips.iter().find(|c| c.id == clip_id).cloned()
            && clip.quick_tools.stabilize
            && let Some(asset) = state.media_by_id(clip.media_id).cloned()
        {
            trigger_stabilize_analysis_for_clip(&clip, &asset, ui_state, ctx, now);
        } else {
            ui_state.stabilize_progress_pct.remove(&clip_id);
        }
        return;
    }
    if ui_state.enhance_quality_queued_clips.contains(&clip_id)
        && !ui_state.stabilize_progress_pct.contains_key(&clip_id)
    {
        ui_state.enhance_quality_queued_clips.remove(&clip_id);
        if let Some(clip) = state.timeline_clips.iter().find(|c| c.id == clip_id).cloned()
            && clip.quick_tools.enhance_quality
            && let Some(asset) = state.media_by_id(clip.media_id).cloned()
        {
            let is_photo = asset.kind == MediaAssetKind::Photo;
            if is_enhance_quality_only_clip(&clip, is_photo) {
                trigger_enhance_quality_for_clip(&clip, &asset, ui_state, ctx, now);
            } else {
                trigger_video_fx_processing_for_clip(&clip, &asset, ui_state, ctx);
            }
        } else {
            ui_state.enhance_quality_progress.remove(&clip_id);
        }
    }
}

/// Cancels an active `Stabilize` job for `clip_id` (e.g. via TaskCenter `[×]` or unchecking).
pub(super) fn cancel_stabilize_for_clip(
    clip_id: u64,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    ctx: &egui::Context,
    now: f64,
) {
    if let Some(flag) = ui_state.stabilize_cancel_flags.remove(&clip_id) {
        flag.store(true, Ordering::Relaxed);
    }
    ui_state.stabilize_queued_clips.remove(&clip_id);
    ui_state.stabilize_progress_pct.remove(&clip_id);
    if let Some(clip) = state.timeline_clips.iter().find(|c| c.id == clip_id).cloned()
        && let Some(asset) = state.media_by_id(clip.media_id)
    {
        let motion_sig = clip.stabilize_motion_signature(&asset.path);
        ui_state.stabilize_in_flight.remove(&motion_sig);
    }
    let prev_sel = state.selected_timeline_clip_id;
    state.selected_timeline_clip_id = Some(clip_id);
    let _ = state.set_stabilize_enabled(false);
    state.selected_timeline_clip_id = prev_sel;
    ui_state.timeline_still_key = None;
    ui_state.timeline_seek_dirty = true;
    ui_state.show_timeline_toast("Video stabilization canceled", now);
    dequeue_pending_clip_visual_tasks(clip_id, state, ui_state, ctx, now);
}

/// Resolves the per-level cached enhanced media path for `eq_sig`.
#[must_use]
pub(super) fn enhance_quality_cache_path(eq_sig: u64, is_photo: bool) -> PathBuf {
    let ext = if is_photo { "png" } else { "mp4" };
    video_basic_cache_dir().join(format!("eq_{eq_sig:016x}.{ext}"))
}

/// Returns `true` when `clip` has any combined-pipeline heavy `Video > Basic` effect other than
/// `Stabilize` and `Enhance quality` (which compose independently: live UV stabilization over
/// enhanced or raw media, matching CapCut `10.1.0.4336`'s independent `Stabilize` and
/// `Enhance quality` workers).
#[must_use]
pub(super) fn has_other_combined_video_fx(clip: &TimelineClip, is_photo: bool) -> bool {
    let q = &clip.quick_tools;
    let fx = &clip.meta.basic_fx;
    q.reduce_image_noise
        || (q.optical_flow && !is_photo)
        || (fx.remove_flickers_enabled && !is_photo)
        || (fx.motion_blur_enabled && !is_photo)
        || (fx.ai_remove_enabled && fx.ai_remove_applied && !fx.ai_remove_strokes.is_empty())
        || (fx.ai_expand_enabled && fx.ai_expand_applied)
        || (fx.ai_remix_enabled && fx.ai_remix_local_style.is_some())
}

/// Returns `true` when `Enhance quality` can run on its dedicated CapCut `10.1` pipeline
/// (alone or alongside live-UV `Stabilize`, without other combined FFmpeg effects).
#[must_use]
pub(super) fn is_enhance_quality_only_clip(clip: &TimelineClip, is_photo: bool) -> bool {
    clip.quick_tools.enhance_quality && !has_other_combined_video_fx(clip, is_photo)
}

/// Triggers CapCut `10.0.0.4298` `Video > Basic > Enhance quality` background processing
/// (`Waiting...` -> `Enhancing image quality... %.1f%`, cooperative cancel, persistent per-level
/// cache `eq_{eq_sig:016x}.{mp4|png}`, and `"Enhance quality applied"` TaskCenter + white `VEToast`).
pub(super) fn trigger_enhance_quality_for_clip(
    clip: &TimelineClip,
    asset: &ImportedMediaAsset,
    ui_state: &mut EditorUiState,
    ctx: &egui::Context,
    now: f64,
) {
    // Cancel any stale enhance-quality job for this clip (e.g., rapid UHD -> HD -> AI HD switch).
    if let Some(prev_flag) = ui_state.enhance_quality_cancel_flags.remove(&clip.id) {
        prev_flag.store(true, Ordering::Relaxed);
    }
    ui_state
        .enhance_quality_in_flight
        .retain(|(cid, _)| *cid != clip.id);
    ui_state.enhance_quality_failed.remove(&clip.id);

    if !clip.quick_tools.enhance_quality || !Path::new(&asset.path).is_file() {
        ui_state.enhance_quality_queued_clips.remove(&clip.id);
        ui_state.enhance_quality_progress.remove(&clip.id);
        return;
    }

    let is_photo = asset.kind == MediaAssetKind::Photo;
    let eq_sig = clip.enhance_quality_signature(&asset.path);
    let fx_sig = clip.video_fx_processing_signature(&asset.path);
    let out_path = enhance_quality_cache_path(eq_sig, is_photo);

    if let Some(cached) = ui_state
        .enhance_quality_cache
        .get(&eq_sig)
        .cloned()
        .filter(|p| p.is_file())
        .or_else(|| {
            (out_path.is_file() && std::fs::metadata(&out_path).is_ok_and(|m| m.len() > 256))
                .then_some(out_path.clone())
        })
    {
        ui_state.enhance_quality_cache.insert(eq_sig, cached.clone());
        if let Some(sig) = fx_sig
            && is_enhance_quality_only_clip(clip, is_photo)
            && (!clip.quick_tools.stabilize || is_photo)
        {
            ui_state.video_fx_cache.insert((clip.id, sig), cached.clone());
            if is_photo {
                load_processed_photo_texture(ctx, ui_state, clip.id, sig, &cached);
            }
        }
        ui_state.enhance_quality_queued_clips.remove(&clip.id);
        ui_state.enhance_quality_progress.remove(&clip.id);
        ui_state.timeline_clip_still_keys.remove(&clip.id);
        ui_state.timeline_clip_fast_scrub_keys.remove(&clip.id);
        ui_state.timeline_still_key = None;
        ui_state.timeline_seek_dirty = true;
        ui_state.task_center_last_finished = Some((ENHANCE_QUALITY_TASK_LABEL.to_owned(), now));
        ui_state.task_center_last_finished_clip_id = Some(clip.id);
        ui_state.show_timeline_toast(ENHANCE_QUALITY_APPLIED_TOAST, now);
        return;
    }

    // If `Stabilize` is already actively running on this clip, queue `Enhance quality` in
    // `Waiting` (`0%` ring) until `Stabilize` finishes, matching CapCut's per-clip queue.
    if ui_state.stabilize_progress_pct.contains_key(&clip.id)
        && !ui_state.stabilize_queued_clips.contains(&clip.id)
    {
        ui_state.enhance_quality_queued_clips.insert(clip.id);
        ui_state
            .enhance_quality_progress
            .insert(clip.id, EnhanceQualityPhase::Waiting);
        return;
    }
    ui_state.enhance_quality_queued_clips.remove(&clip.id);

    let cancel = Arc::new(AtomicBool::new(false));
    ui_state.enhance_quality_in_flight.insert((clip.id, eq_sig));
    ui_state
        .enhance_quality_progress
        .insert(clip.id, EnhanceQualityPhase::Waiting);
    ui_state
        .enhance_quality_cancel_flags
        .insert(clip.id, Arc::clone(&cancel));

    crate::export_dialog::warm_hw_encoder_probe_async();
    let tx = ensure_video_fx_async_sender(ui_state);
    let clip_id = clip.id;
    let src_path = asset.path.clone();
    let src_short_edge = asset.width.min(asset.height);
    let src_fps = asset.fps;
    let total_secs = asset.duration_secs.max(0.2);
    let level = clip.quick_tools.enhance_quality_level;
    let params = enhance_quality_level_params(level);
    let vf_chain = if is_photo {
        params.ffmpeg_vf_chain()
    } else {
        params.ffmpeg_fast_video_vf_chain()
    };
    let dir = video_basic_cache_dir();
    let cache_scope = super::active_project_cache_scope();
    let ext = if is_photo { "png" } else { "mp4" };
    let tmp_path = dir.join(format!("eq_{eq_sig:016x}.tmp.{ext}"));
    let ctx_clone = ctx.clone();

    std::thread::spawn(move || {
        super::pin_worker_thread_cache_scope(&cache_scope);
        if let Err(_) = std::fs::create_dir_all(&dir) {
            let _ = tx.send(VideoFxAsyncEvent::EnhanceQualityFailed {
                clip_id,
                eq_sig,
                message: ENHANCE_QUALITY_FAILED_TOAST.to_owned(),
            });
            ctx_clone.request_repaint();
            return;
        }

        let build_args = |hw_h264: Option<crate::export_dialog::HwVideoEncoder>| -> Vec<String> {
            let mut args: Vec<String> = vec![
                "-y".to_owned(),
                "-v".to_owned(),
                "error".to_owned(),
                "-stats_period".to_owned(),
                "0.1".to_owned(),
                "-progress".to_owned(),
                "pipe:1".to_owned(),
                "-nostats".to_owned(),
                "-filter_threads".to_owned(),
                "0".to_owned(),
                "-filter_complex_threads".to_owned(),
                "0".to_owned(),
                "-i".to_owned(),
                src_path.clone(),
                "-vf".to_owned(),
                vf_chain.clone(),
            ];
            if is_photo {
                args.extend(["-frames:v".to_owned(), "1".to_owned()]);
            } else {
                push_fast_cache_h264_encoder_args(&mut args, src_short_edge, src_fps, hw_h264);
                args.extend([
                    "-pix_fmt".to_owned(),
                    "yuv420p".to_owned(),
                    "-color_range".to_owned(),
                    "tv".to_owned(),
                    "-colorspace".to_owned(),
                    "bt709".to_owned(),
                    "-color_primaries".to_owned(),
                    "bt709".to_owned(),
                    "-color_trc".to_owned(),
                    "bt709".to_owned(),
                    "-c:a".to_owned(),
                    "copy".to_owned(),
                    "-movflags".to_owned(),
                    "+faststart".to_owned(),
                ]);
            }
            args.push(tmp_path.to_string_lossy().into_owned());
            args
        };

        let run_once = |args: &[String], last_pct: &mut f32| -> bool {
            let Ok(mut child) = hidden_command("ffmpeg")
                .current_dir(&dir)
                .args(args)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
            else {
                return false;
            };
            let _ = tx.send(VideoFxAsyncEvent::EnhanceQualityPhaseChanged {
                clip_id,
                eq_sig,
                phase: EnhanceQualityPhase::Enhancing(*last_pct),
            });
            ctx_clone.request_repaint();

            if let Some(stdout) = child.stdout.take() {
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    if cancel.load(Ordering::Relaxed) {
                        let _ = child.kill();
                        break;
                    }
                    if let Some(us_str) = line.strip_prefix("out_time_us=")
                        && let Ok(us) = us_str.trim().parse::<u64>()
                    {
                        let pct = (((us as f64) / 1_000_000.0 / total_secs) * 100.0)
                            .clamp(0.1, 99.9) as f32;
                        if pct >= *last_pct + 0.3 {
                            *last_pct = pct;
                            let _ = tx.send(VideoFxAsyncEvent::EnhanceQualityPhaseChanged {
                                clip_id,
                                eq_sig,
                                phase: EnhanceQualityPhase::Enhancing(pct),
                            });
                            ctx_clone.request_repaint();
                        }
                    }
                }
            }
            if !cancel.load(Ordering::Relaxed) {
                child
                    .wait_with_output()
                    .is_ok_and(|o| o.status.success() && tmp_path.is_file())
            } else {
                let _ = child.wait();
                false
            }
        };

        let mut last_pct = 0.0_f32;
        let hw_h264 = if is_photo {
            None
        } else {
            crate::export_dialog::cached_hw_capabilities().h264
        };
        let mut ok = run_once(&build_args(hw_h264), &mut last_pct);
        // Safe automatic software retry if GPU HW encoder rejected unusual clip dimensions.
        if !ok && !cancel.load(Ordering::Relaxed) && hw_h264.is_some() {
            let _ = std::fs::remove_file(&tmp_path);
            last_pct = 0.0;
            ok = run_once(&build_args(None), &mut last_pct);
        }

        if cancel.load(Ordering::Relaxed) {
            let _ = std::fs::remove_file(&tmp_path);
            let _ = tx.send(VideoFxAsyncEvent::EnhanceQualityFailed {
                clip_id,
                eq_sig,
                message: String::new(),
            });
            ctx_clone.request_repaint();
            return;
        }

        if ok && std::fs::rename(&tmp_path, &out_path).is_ok() {
            let _ = tx.send(VideoFxAsyncEvent::EnhanceQualityPhaseChanged {
                clip_id,
                eq_sig,
                phase: EnhanceQualityPhase::Enhancing(100.0),
            });
            let _ = tx.send(VideoFxAsyncEvent::EnhanceQualityReady {
                clip_id,
                eq_sig,
                fx_sig,
                path: out_path,
                is_photo,
            });
        } else {
            let _ = std::fs::remove_file(&tmp_path);
            let _ = tx.send(VideoFxAsyncEvent::EnhanceQualityFailed {
                clip_id,
                eq_sig,
                message: ENHANCE_QUALITY_FAILED_TOAST.to_owned(),
            });
        }
        ctx_clone.request_repaint();
    });
}

/// Appends GPU HW H.264 or 371-FPS `libx264` Main-profile cache encoding flags producing
/// `tv/bt709` streams immediately eligible for `0.08s` Tier 1 `SmartFullCopy` Export.
fn push_fast_cache_h264_encoder_args(
    args: &mut Vec<String>,
    short_edge: u32,
    fps: f32,
    hw_h264: Option<crate::export_dialog::HwVideoEncoder>,
) {
    use crate::export_dialog::{ExportVideoCodec, HwVideoEncoder};
    let gop = ((fps.clamp(15.0, 60.0).round() as u32).saturating_mul(2)).max(24);
    if let Some(hw) = hw_h264
        && let Some(enc_name) = hw.ffmpeg_name(ExportVideoCodec::H264)
    {
        args.extend(["-c:v".to_owned(), enc_name.to_owned()]);
        match hw {
            HwVideoEncoder::Nvenc => {
                args.extend([
                    "-preset".to_owned(),
                    "p4".to_owned(),
                    "-tune".to_owned(),
                    "hq".to_owned(),
                    "-profile:v".to_owned(),
                    "main".to_owned(),
                    "-rc".to_owned(),
                    "vbr".to_owned(),
                    "-cq".to_owned(),
                    "20".to_owned(),
                    "-g".to_owned(),
                    gop.to_string(),
                ]);
            }
            HwVideoEncoder::Qsv => {
                args.extend([
                    "-preset".to_owned(),
                    "veryfast".to_owned(),
                    "-profile:v".to_owned(),
                    "main".to_owned(),
                    "-global_quality".to_owned(),
                    "20".to_owned(),
                    "-g".to_owned(),
                    gop.to_string(),
                ]);
            }
            HwVideoEncoder::Amf => {
                args.extend([
                    "-quality".to_owned(),
                    "speed".to_owned(),
                    "-profile:v".to_owned(),
                    "main".to_owned(),
                    "-rc".to_owned(),
                    "cqp".to_owned(),
                    "-qp_i".to_owned(),
                    "20".to_owned(),
                    "-qp_p".to_owned(),
                    "20".to_owned(),
                    "-g".to_owned(),
                    gop.to_string(),
                ]);
            }
        }
        return;
    }

    args.extend([
        "-c:v".to_owned(),
        "libx264".to_owned(),
        "-preset".to_owned(),
        "ultrafast".to_owned(),
        "-profile:v".to_owned(),
        "main".to_owned(),
    ]);
    if short_edge > 0 && short_edge <= 1080 && fps <= 31.0 {
        args.extend(["-level:v".to_owned(), "4.0".to_owned()]);
    }
    args.extend([
        "-crf".to_owned(),
        "20".to_owned(),
        "-x264-params".to_owned(),
        format!("cabac=1:deblock=1,0:aq-mode=1:bframes=0:keyint={gop}:scenecut=0"),
    ]);
}

/// Cancels an active `Enhance quality` job for `clip_id` (e.g. via TaskCenter `[×]` button).
pub(super) fn cancel_enhance_quality_for_clip(
    clip_id: u64,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    ctx: &egui::Context,
    now: f64,
) {
    if let Some(flag) = ui_state.enhance_quality_cancel_flags.remove(&clip_id) {
        flag.store(true, Ordering::Relaxed);
    }
    ui_state.enhance_quality_queued_clips.remove(&clip_id);
    ui_state.enhance_quality_progress.remove(&clip_id);
    ui_state
        .enhance_quality_in_flight
        .retain(|(cid, _)| *cid != clip_id);
    let prev_sel = state.selected_timeline_clip_id;
    state.selected_timeline_clip_id = Some(clip_id);
    let _ = state.set_enhance_quality_enabled(false);
    state.selected_timeline_clip_id = prev_sel;
    ui_state.timeline_still_key = None;
    ui_state.timeline_seek_dirty = true;
    ui_state.show_timeline_toast(ENHANCE_QUALITY_CANCELED_TOAST, now);
    dequeue_pending_clip_visual_tasks(clip_id, state, ui_state, ctx, now);
}

/// Triggers CapCut `10.0.0.4298` `Video > Remove BG > Auto removal` background neural matting
/// (`RobustVideoMatting` ONNX over Win32 `onnxruntime.dll`), reporting integer `"Processing XX%"`
/// progress, honoring cooperative cancel, caching to `Matting/rmbg_{sig:016x}.{mp4|png}`, and
/// emitting CapCut's exact `"Auto cutout completed"` white pill toast on completion.
pub(super) fn trigger_auto_removal_for_clip(
    clip: &TimelineClip,
    asset: &ImportedMediaAsset,
    stroke: AutoRemovalStrokeStyle,
    ui_state: &mut EditorUiState,
    ctx: &egui::Context,
    now: f64,
) {
    if let Some(prev_flag) = ui_state.auto_removal_cancel_flags.remove(&clip.id) {
        prev_flag.store(true, Ordering::Relaxed);
    }
    ui_state
        .auto_removal_in_flight
        .retain(|(cid, _)| *cid != clip.id);

    if !clip.quick_tools.auto_removal || !Path::new(&asset.path).is_file() {
        ui_state.auto_removal_progress.remove(&clip.id);
        ui_state.auto_removal_progress_exact.remove(&clip.id);
        return;
    }

    let is_photo = asset.kind == MediaAssetKind::Photo;
    let rmbg_sig = clip.auto_removal_signature(&asset.path, stroke);
    let out_path = super::auto_removal_engine::auto_removal_cache_path(rmbg_sig, is_photo);

    if let Some(cached) = ui_state
        .auto_removal_cache
        .get(&rmbg_sig)
        .cloned()
        .filter(|p| super::auto_removal_engine::has_valid_auto_removal_cache(p))
        .or_else(|| {
            super::auto_removal_engine::has_valid_auto_removal_cache(&out_path)
                .then_some(out_path.clone())
        })
    {
        ui_state.auto_removal_cache.insert(rmbg_sig, cached.clone());
        if is_photo {
            load_auto_removal_photo_texture(ctx, ui_state, clip.id, rmbg_sig, &cached);
        }
        ui_state.auto_removal_progress.remove(&clip.id);
        ui_state.auto_removal_progress_exact.remove(&clip.id);
        ui_state.timeline_clip_still_keys.remove(&clip.id);
        ui_state.timeline_clip_fast_scrub_keys.remove(&clip.id);
        ui_state.timeline_still_key = None;
        ui_state.timeline_seek_dirty = true;
        ui_state.task_center_last_finished = Some((AUTO_REMOVAL_TASK_LABEL.to_owned(), now));
        ui_state.task_center_last_finished_clip_id = Some(clip.id);
        ui_state.show_timeline_toast(AUTO_REMOVAL_COMPLETED_TOAST, now);
        return;
    }

    let cancel = Arc::new(AtomicBool::new(false));
    ui_state.auto_removal_in_flight.insert((clip.id, rmbg_sig));
    ui_state
        .auto_removal_progress
        .insert(clip.id, AutoRemovalPhase::Queued);
    ui_state.auto_removal_progress_exact.insert(clip.id, 0.0);
    ui_state
        .auto_removal_cancel_flags
        .insert(clip.id, Arc::clone(&cancel));

    let tx = ensure_video_fx_async_sender(ui_state);
    let clip_id = clip.id;
    let spec = super::auto_removal_engine::AutoRemovalJobSpec {
        source_path: PathBuf::from(&asset.path),
        output_path: out_path,
        is_photo,
        src_width: asset.width,
        src_height: asset.height,
        src_fps: asset.fps,
        duration_secs: asset.duration_secs.max(0.2),
        feather: clip.quick_tools.auto_removal_feather,
        expand: clip.quick_tools.auto_removal_expand,
        stroke,
        max_long_edge: AUTO_REMOVAL_OUTPUT_MAX_LONG_EDGE,
    };
    let cache_scope = super::active_project_cache_scope();
    let ctx_clone = ctx.clone();

    std::thread::spawn(move || {
        super::pin_worker_thread_cache_scope(&cache_scope);
        let mut last_sent: Option<(AutoRemovalPhase, u16)> = None;
        let res = super::auto_removal_engine::execute_auto_removal_job_detailed_with_photo(
            &spec,
            &cancel,
            |phase, exact_pct| {
                let tenths = (exact_pct.clamp(0.0, 99.9) * 10.0).round() as u16;
                if last_sent != Some((phase, tenths)) {
                    last_sent = Some((phase, tenths));
                    let _ = tx.send(VideoFxAsyncEvent::AutoRemovalPhaseChanged {
                        clip_id,
                        rmbg_sig,
                        phase,
                        exact_pct,
                    });
                    ctx_clone.request_repaint();
                }
            },
        );

        if cancel.load(Ordering::Relaxed) {
            let _ = tx.send(VideoFxAsyncEvent::AutoRemovalFailed {
                clip_id,
                rmbg_sig,
                message: String::new(),
            });
            ctx_clone.request_repaint();
            return;
        }

        match res {
            Ok(outcome) => {
                let _ = tx.send(VideoFxAsyncEvent::AutoRemovalReady {
                    clip_id,
                    rmbg_sig,
                    path: outcome.path,
                    is_photo,
                    photo_rgba: outcome.photo_rgba,
                });
            }
            Err(_) => {
                let _ = tx.send(VideoFxAsyncEvent::AutoRemovalFailed {
                    clip_id,
                    rmbg_sig,
                    message: AUTO_REMOVAL_FAILED_TOAST.to_owned(),
                });
            }
        }
        ctx_clone.request_repaint();
    });
}

/// Cancels an active `Auto removal` background matting job for `clip_id` (e.g. TaskCenter `[×]`).
pub(super) fn cancel_auto_removal_for_clip(
    clip_id: u64,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    now: f64,
) {
    if let Some(flag) = ui_state.auto_removal_cancel_flags.remove(&clip_id) {
        flag.store(true, Ordering::Relaxed);
    }
    ui_state.auto_removal_progress.remove(&clip_id);
    ui_state.auto_removal_progress_exact.remove(&clip_id);
    ui_state
        .auto_removal_in_flight
        .retain(|(cid, _)| *cid != clip_id);
    let prev_sel = state.selected_timeline_clip_id;
    state.selected_timeline_clip_id = Some(clip_id);
    let _ = state.set_auto_removal_enabled(false);
    state.selected_timeline_clip_id = prev_sel;
    ui_state.timeline_clip_still_keys.remove(&clip_id);
    ui_state.timeline_clip_fast_scrub_keys.remove(&clip_id);
    ui_state.timeline_still_key = None;
    ui_state.timeline_seek_dirty = true;
    ui_state.show_timeline_toast(AUTO_REMOVAL_CANCELED_TOAST, now);
}

/// Loads a cached RGBA cutout `.png` photo into `ui_state.custom_removal_photo_textures`.
pub(super) fn load_custom_removal_photo_texture(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    clip_id: u64,
    mask_sig: u64,
    path: &Path,
) {
    if let Some(frame) = media::decode_video_frame_at(path, 0.0, None) {
        let color_img = egui::ColorImage::from_rgba_unmultiplied(frame.dimensions(), &frame.rgba);
        let shared = Arc::new(color_img.clone());
        let tex = ctx.load_texture(
            format!("ed_crmbg_photo_{clip_id}_{mask_sig:016x}"),
            color_img,
            egui::TextureOptions::LINEAR,
        );
        ui_state
            .custom_removal_photo_images
            .insert((clip_id, mask_sig), shared);
        ui_state
            .custom_removal_photo_textures
            .insert((clip_id, mask_sig), tex);
    }
}

/// Triggers CapCut `10.1.0.4336` `Video > Remove BG > Custom removal > Apply` zero-reencode
/// mask propagation worker (reporting integer `"Processing XX%"`, honoring cancel, caching
/// compact `crmask_<sig>.gray` or `crmbg_<sig>.png`, and emitting `"Customized cutout applied"`).
pub(super) fn trigger_custom_removal_for_clip(
    clip: &TimelineClip,
    asset: &ImportedMediaAsset,
    stroke_style: AutoRemovalStrokeStyle,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    ctx: &egui::Context,
    now: f64,
) {
    if let Some(prev_flag) = ui_state.custom_removal_cancel_flags.remove(&clip.id) {
        prev_flag.store(true, Ordering::Relaxed);
    }
    ui_state
        .custom_removal_in_flight
        .retain(|(cid, _)| *cid != clip.id);

    let fx = &clip.meta.basic_fx;
    if !fx.custom_removal_enabled || !Path::new(&asset.path).is_file() {
        ui_state.custom_removal_progress.remove(&clip.id);
        return;
    }
    if fx.custom_removal_strokes.is_empty() {
        ui_state.show_timeline_toast(CUSTOM_REMOVAL_EMPTY_STROKE_TOAST, now);
        return;
    }

    let is_photo = asset.kind == MediaAssetKind::Photo;
    let mask_sig = clip.custom_removal_mask_signature(&asset.path);

    // 0. Instant persistent RAM / disk cache hit (`~1 ms`)!
    if is_photo {
        let png_path = super::custom_removal_engine::custom_removal_photo_path(mask_sig);
        if super::auto_removal_engine::has_valid_auto_removal_cache(&png_path) {
            ui_state
                .custom_removal_photo_paths
                .insert(mask_sig, png_path.clone());
            load_custom_removal_photo_texture(ctx, ui_state, clip.id, mask_sig, &png_path);
            if let Some(c) = state.timeline_clips.iter_mut().find(|c| c.id == clip.id) {
                c.meta.basic_fx.custom_removal_applied = true;
            }
            ui_state.custom_removal_progress.remove(&clip.id);
            ui_state.custom_removal_alpha_textures.remove(&clip.id);
            ui_state.task_center_last_finished = Some((CUSTOM_REMOVAL_TASK_LABEL.to_owned(), now));
        ui_state.task_center_last_finished_clip_id = Some(clip.id);
            ui_state.show_timeline_toast(CUSTOM_REMOVAL_COMPLETED_TOAST, now);
            return;
        }
    } else if let Some((meta, gray_path)) = ui_state
        .custom_removal_video_masks
        .get(&mask_sig)
        .cloned()
        .filter(|(_, p)| p.is_file())
        .or_else(|| {
            super::custom_removal_engine::load_valid_custom_removal_mask(
                mask_sig,
                Path::new(&asset.path),
            )
        })
    {
        ui_state
            .custom_removal_video_masks
            .insert(mask_sig, (meta, gray_path));
        if let Some(c) = state.timeline_clips.iter_mut().find(|c| c.id == clip.id) {
            c.meta.basic_fx.custom_removal_applied = true;
        }
        ui_state.custom_removal_progress.remove(&clip.id);
        ui_state.custom_removal_alpha_textures.remove(&clip.id);
        ui_state.task_center_last_finished = Some((CUSTOM_REMOVAL_TASK_LABEL.to_owned(), now));
        ui_state.task_center_last_finished_clip_id = Some(clip.id);
        ui_state.show_timeline_toast(CUSTOM_REMOVAL_COMPLETED_TOAST, now);
        return;
    }

    let cancel = Arc::new(AtomicBool::new(false));
    ui_state.custom_removal_in_flight.insert((clip.id, mask_sig));
    ui_state
        .custom_removal_progress
        .insert(clip.id, AutoRemovalPhase::Queued);
    ui_state
        .custom_removal_cancel_flags
        .insert(clip.id, Arc::clone(&cancel));

    let tx = ensure_video_fx_async_sender(ui_state);
    let clip_id = clip.id;
    let spec = super::custom_removal_engine::CustomRemovalJobSpec {
        source_path: PathBuf::from(&asset.path),
        mask_sig,
        is_photo,
        src_width: asset.width,
        src_height: asset.height,
        src_fps: asset.fps,
        duration_secs: asset.duration_secs.max(0.2),
        anchor_secs: fx.custom_removal_anchor_secs,
        strokes: fx.custom_removal_strokes.clone(),
        stroke_style,
    };
    let cache_scope = super::active_project_cache_scope();
    let ctx_clone = ctx.clone();

    std::thread::spawn(move || {
        super::pin_worker_thread_cache_scope(&cache_scope);
        let mut last_phase: Option<AutoRemovalPhase> = None;
        let res = super::custom_removal_engine::execute_custom_removal_job(&spec, &cancel, |phase| {
            if last_phase != Some(phase) {
                last_phase = Some(phase);
                let _ = tx.send(VideoFxAsyncEvent::CustomRemovalPhaseChanged {
                    clip_id,
                    mask_sig,
                    phase,
                });
                ctx_clone.request_repaint();
            }
        });

        if cancel.load(Ordering::Relaxed) {
            let _ = tx.send(VideoFxAsyncEvent::CustomRemovalFailed {
                clip_id,
                mask_sig,
                message: String::new(),
            });
            ctx_clone.request_repaint();
            return;
        }

        match res {
            Ok(output) => {
                let _ = tx.send(VideoFxAsyncEvent::CustomRemovalReady {
                    clip_id,
                    mask_sig,
                    output,
                });
            }
            Err(_) => {
                let _ = tx.send(VideoFxAsyncEvent::CustomRemovalFailed {
                    clip_id,
                    mask_sig,
                    message: CUSTOM_REMOVAL_FAILED_TOAST.to_owned(),
                });
            }
        }
        ctx_clone.request_repaint();
    });
}

/// Cancels an active `Custom removal` background job for `clip_id` (TaskCenter `[×]` / uncheck / reset).
pub(super) fn cancel_custom_removal_for_clip(
    clip_id: u64,
    ui_state: &mut EditorUiState,
    now: f64,
    show_toast: bool,
) {
    if let Some(flag) = ui_state.custom_removal_cancel_flags.remove(&clip_id) {
        flag.store(true, Ordering::Relaxed);
    }
    ui_state.custom_removal_progress.remove(&clip_id);
    ui_state
        .custom_removal_in_flight
        .retain(|(cid, _)| *cid != clip_id);
    if show_toast {
        ui_state.show_timeline_toast(CUSTOM_REMOVAL_CANCELED_TOAST, now);
    }
}

/// Uploads an already-composited RGBA cutout buffer into `ui_state.auto_removal_photo_textures`
/// and `auto_removal_photo_images` directly in RAM with zero disk re-decode overhead.
pub(super) fn upload_auto_removal_photo_rgba(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    clip_id: u64,
    rmbg_sig: u64,
    width: u32,
    height: u32,
    rgba: &[u8],
) {
    let expected = (width as usize)
        .saturating_mul(height as usize)
        .saturating_mul(4);
    if width == 0 || height == 0 || rgba.len() != expected {
        return;
    }
    let color_img =
        egui::ColorImage::from_rgba_unmultiplied([width as usize, height as usize], rgba);
    let shared = Arc::new(color_img.clone());
    let tex = ctx.load_texture(
        format!("ed_rmbg_photo_{clip_id}_{rmbg_sig:016x}"),
        color_img,
        egui::TextureOptions::LINEAR,
    );
    ui_state
        .auto_removal_photo_images
        .insert((clip_id, rmbg_sig), shared);
    ui_state
        .auto_removal_photo_textures
        .insert((clip_id, rmbg_sig), tex);
}

/// Loads a cached RGBA cutout `.png` photo into `ui_state.auto_removal_photo_textures`.
pub(super) fn load_auto_removal_photo_texture(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    clip_id: u64,
    rmbg_sig: u64,
    path: &Path,
) {
    if let Some(frame) = media::decode_video_frame_at(path, 0.0, None) {
        upload_auto_removal_photo_rgba(
            ctx,
            ui_state,
            clip_id,
            rmbg_sig,
            frame.width,
            frame.height,
            &frame.rgba,
        );
    }
}

/// Resolves the effective media path for `clip` in Player / Playback / Export:
/// returns the content-addressed cached `.mp4` / `.png` when `Auto removal` or a heavy FFmpeg
/// `Video > Basic` effect has finished processing for this clip's current signature, otherwise
/// returns `asset.path`.
#[must_use]
pub(super) fn resolve_clip_effective_video_path(
    clip: &TimelineClip,
    asset: &ImportedMediaAsset,
    ui_state: &EditorUiState,
) -> String {
    let is_photo = asset.kind == MediaAssetKind::Photo;
    if clip.quick_tools.auto_removal {
        let rmbg_sig = clip.auto_removal_signature(&asset.path, ui_state.active_remove_bg_stroke);
        if let Some(cached) = ui_state.auto_removal_cache.get(&rmbg_sig)
            && super::auto_removal_engine::has_valid_auto_removal_cache(cached)
        {
            return cached.to_string_lossy().into_owned();
        }
        let disk = super::auto_removal_engine::auto_removal_cache_path(rmbg_sig, is_photo);
        if super::auto_removal_engine::has_valid_auto_removal_cache(&disk) {
            return disk.to_string_lossy().into_owned();
        }
    }
    if let Some(sig) = clip.video_fx_processing_signature(&asset.path)
        && let Some(cached) = ui_state.video_fx_cache.get(&(clip.id, sig))
        && cached.is_file()
    {
        return cached.to_string_lossy().into_owned();
    }
    if is_enhance_quality_only_clip(clip, is_photo) {
        let eq_sig = clip.enhance_quality_signature(&asset.path);
        if let Some(cached) = ui_state.enhance_quality_cache.get(&eq_sig)
            && cached.is_file()
        {
            return cached.to_string_lossy().into_owned();
        }
        let disk = enhance_quality_cache_path(eq_sig, is_photo);
        if disk.is_file() && std::fs::metadata(&disk).is_ok_and(|m| m.len() > 256) {
            return disk.to_string_lossy().into_owned();
        }
    }
    asset.path.clone()
}

/// Builds the deterministic FFmpeg filter plan for all active heavy `Video > Basic` effects on `clip`.
#[must_use]
pub(super) fn build_video_fx_ffmpeg_plan(
    clip: &TimelineClip,
    src_w: u32,
    src_h: u32,
    is_photo: bool,
) -> Option<VideoFxFfmpegPlan> {
    let q = &clip.quick_tools;
    let fx = &clip.meta.basic_fx;
    let mut labels: Vec<&'static str> = Vec::new();
    let mut vf_chain: Vec<String> = Vec::new();
    let mut needs_vidstab = false;
    let mut vidstab_smoothing = 10u32;
    let mut vidstab_zoom = 4i32;

    if q.stabilize && !is_photo {
        needs_vidstab = true;
        let p = stabilize_level_params(q.stabilize_level);
        vidstab_smoothing = p.vidstab_smoothing;
        vidstab_zoom = p.vidstab_zoom;
        labels.push("Stabilizing");
    }

    if q.enhance_quality {
        let params = enhance_quality_level_params(q.enhance_quality_level);
        let f = if is_photo {
            params.ffmpeg_vf_chain()
        } else {
            params.ffmpeg_fast_video_vf_chain()
        };
        vf_chain.push(f);
        labels.push(ENHANCE_QUALITY_TASK_LABEL);
    }

    if q.reduce_image_noise {
        let f = match q.reduce_image_noise_level {
            VideoReduceNoiseLevel::Weak => "hqdn3d=3:2:5:4",
            VideoReduceNoiseLevel::Strong => "hqdn3d=8:6:10:8",
        };
        vf_chain.push(f.to_owned());
        labels.push("Denoising");
    }

    if fx.remove_flickers_enabled && !is_photo {
        let mode = if fx.remove_flickers_mode_idx == 1 {
            "gm"
        } else {
            "am"
        };
        let size = match fx.remove_flickers_level_idx {
            0 => 5,
            2 => 15,
            _ => 9,
        };
        vf_chain.push(format!("deflicker=mode={mode}:size={size}"));
        labels.push("Deflickering");
    }

    if fx.motion_blur_enabled && !is_photo {
        let speed_boost = match fx.motion_blur_speed_idx {
            0 => 0u32,
            1 => 1,
            2 => 2,
            _ => 3,
        };
        let strength = (fx.motion_blur_blur.max(0.0) + fx.motion_blur_blend.max(0.0)).round() as u32;
        let frames = ((strength / 36) + 2 + speed_boost).clamp(2, 7);
        let weights: Vec<String> = match fx.motion_blur_dir_idx {
            1 => (0..frames).map(|i| (frames - i).to_string()).collect(), // Forward
            2 => (1..=frames).map(|i| i.to_string()).collect(),           // Backward
            _ => {
                let mid = (frames as f32 - 1.0) * 0.5;
                (0..frames)
                    .map(|i| {
                        let dist = ((i as f32) - mid).abs();
                        ((frames as f32 - dist).max(1.0).round() as u32).to_string()
                    })
                    .collect()
            }
        };
        vf_chain.push(format!(
            "tmix=frames={frames}:weights='{}'",
            weights.join(" ")
        ));
        labels.push("Motion blur");
    }

    if q.optical_flow && !is_photo {
        let fps = match q.optical_flow_fps {
            VideoOpticalFlowFps::Fps30 => 30,
            VideoOpticalFlowFps::Fps50 => 50,
            VideoOpticalFlowFps::Fps60 => 60,
        };
        vf_chain.push(format!(
            "minterpolate=fps={fps}:mi_mode=mci:mc_mode=aobmc:me_mode=bidir:vsbmc=1"
        ));
        labels.push("Optical flow");
    }

    if fx.ai_remove_enabled && fx.ai_remove_applied && !fx.ai_remove_strokes.is_empty() {
        let w_px = src_w.max(16) as f32;
        let h_px = src_h.max(16) as f32;
        let mut min_x = 1.0_f32;
        let mut min_y = 1.0_f32;
        let mut max_x = 0.0_f32;
        let mut max_y = 0.0_f32;
        for st in &fx.ai_remove_strokes {
            let r = st.radius_norm.clamp(0.01, 0.25);
            min_x = min_x.min(st.x_norm - r);
            min_y = min_y.min(st.y_norm - r);
            max_x = max_x.max(st.x_norm + r);
            max_y = max_y.max(st.y_norm + r);
        }
        let max_w = src_w.saturating_sub(4).max(4);
        let max_h = src_h.saturating_sub(4).max(4);
        let x = ((min_x * w_px).floor() as i32).clamp(2, (src_w as i32 - 6).max(2)) as u32;
        let y = ((min_y * h_px).floor() as i32).clamp(2, (src_h as i32 - 6).max(2)) as u32;
        let bw = (((max_x - min_x) * w_px).ceil() as u32)
            .clamp(4, src_w.saturating_sub(x + 2).max(4))
            .min(max_w);
        let bh = (((max_y - min_y) * h_px).ceil() as u32)
            .clamp(4, src_h.saturating_sub(y + 2).max(4))
            .min(max_h);
        if x + bw < src_w && y + bh < src_h {
            vf_chain.push(format!("delogo=x={x}:y={y}:w={bw}:h={bh}"));
            labels.push("AI remove");
        }
    }

    if fx.ai_remix_enabled
        && let Some(ref style) = fx.ai_remix_local_style
    {
        let filter = match style.as_str() {
            "bw" => "hue=s=0,eq=contrast=1.12",
            "vintage" => {
                "colorchannelmixer=.393:.769:.189:0:.349:.686:.168:0:.272:.534:.131,eq=contrast=1.05"
            }
            "neon" => "eq=saturation=1.45:contrast=1.12,colorbalance=bs=0.18:rm=0.14",
            "warm" => "colorbalance=rs=0.12:gs=0.04:bs=-0.10",
            "cool" => "colorbalance=rs=-0.10:bs=0.14",
            "cinematic" => {
                "eq=contrast=1.14:saturation=0.92,colorbalance=rs=-0.04:bs=0.06:rh=0.08:bh=-0.05"
            }
            "vivid" => "eq=saturation=1.32:contrast=1.08:brightness=0.04",
            "dreamy" => "gblur=sigma=1.2,eq=brightness=0.05:saturation=1.10",
            _ => "eq=contrast=1.06:saturation=1.08",
        };
        vf_chain.push(filter.to_owned());
        labels.push("AI remix");
    }

    let mut ai_expand_dims = None;
    if fx.ai_expand_enabled
        && fx.ai_expand_applied
        && let Some(target_ratio) = target_aspect_for_ai_expand_idx(fx.ai_expand_aspect_idx)
    {
        let sw = src_w.max(64) as f32;
        let sh = src_h.max(64) as f32;
        let src_ratio = sw / sh;
        let (mut ew, mut eh) = if target_ratio > src_ratio {
            ((sh * target_ratio).round() as u32, src_h.max(64))
        } else {
            (src_w.max(64), (sw / target_ratio).round() as u32)
        };
        // Keep dimensions even and within 1920px for fast local encoding.
        let max_edge = ew.max(eh);
        if max_edge > 1920 {
            let s = 1920.0 / (max_edge as f32);
            ew = ((ew as f32) * s).round() as u32;
            eh = ((eh as f32) * s).round() as u32;
        }
        ew = (ew & !1).max(64);
        eh = (eh & !1).max(64);
        ai_expand_dims = Some((ew, eh));
        labels.push("AI expand");
    }

    let plan = VideoFxFfmpegPlan {
        needs_vidstab,
        vidstab_smoothing,
        vidstab_zoom,
        vf_chain,
        ai_expand_dims,
        label: labels.first().copied().unwrap_or("Processing").to_owned(),
    };
    if plan.is_empty() { None } else { Some(plan) }
}

/// Ensures the background FFmpeg cache worker is triggered for `clip` if its active heavy
/// effects have a non-cached processing signature.
pub(super) fn trigger_video_fx_processing_for_clip(
    clip: &TimelineClip,
    asset: &ImportedMediaAsset,
    ui_state: &mut EditorUiState,
    ctx: &egui::Context,
) {
    let Some(sig) = clip.video_fx_processing_signature(&asset.path) else {
        ui_state.video_fx_progress.remove(&clip.id);
        return;
    };
    if !Path::new(&asset.path).is_file() {
        return;
    }
    if ui_state.video_fx_cache.contains_key(&(clip.id, sig))
        || ui_state.video_fx_in_flight.contains(&(clip.id, sig))
    {
        return;
    }
    let is_photo = asset.kind == MediaAssetKind::Photo;
    let Some(plan) = build_video_fx_ffmpeg_plan(clip, asset.width, asset.height, is_photo) else {
        return;
    };
    // Stabilize-only clips use our level-independent `.trf` motion analyzer + O(1) live warp
    // so switching `Recommended` / `Minimum cut` / `Most stable` never triggers a slow re-encode.
    if plan.needs_vidstab && plan.vf_chain.is_empty() && plan.ai_expand_dims.is_none() {
        trigger_stabilize_analysis_for_clip(clip, asset, ui_state, ctx, ctx.input(|i| i.time));
        return;
    }
    // Enhance-quality-only clips use our dedicated CapCut 10.0 Enhance quality pipeline with
    // `Waiting...` -> 1-decimal `Enhancing image quality... %.1f%`, cancel `[×]`, and per-level cache.
    if is_enhance_quality_only_clip(clip, is_photo) {
        trigger_enhance_quality_for_clip(clip, asset, ui_state, ctx, ctx.input(|i| i.time));
        return;
    }

    let dir = video_basic_cache_dir();
    let ext = if is_photo { "png" } else { "mp4" };
    let out_path = dir.join(format!("fx_{sig:016x}.{ext}"));
    if out_path.is_file() && std::fs::metadata(&out_path).is_ok_and(|m| m.len() > 256) {
        ui_state.video_fx_cache.insert((clip.id, sig), out_path.clone());
        if is_photo {
            load_processed_photo_texture(ctx, ui_state, clip.id, sig, &out_path);
        }
        ui_state.timeline_clip_still_keys.remove(&clip.id);
        ui_state.timeline_clip_fast_scrub_keys.remove(&clip.id);
        ui_state.timeline_still_key = None;
        ui_state.timeline_seek_dirty = true;
        return;
    }

    if let Some(prev_flag) = ui_state.video_fx_cancel_flags.remove(&clip.id) {
        prev_flag.store(true, Ordering::Relaxed);
    }
    ui_state.video_fx_failed.remove(&clip.id);
    let cancel = Arc::new(AtomicBool::new(false));
    ui_state.video_fx_in_flight.insert((clip.id, sig));
    ui_state
        .video_fx_progress
        .insert(clip.id, (plan.label.clone(), 1));
    ui_state
        .video_fx_cancel_flags
        .insert(clip.id, Arc::clone(&cancel));

    let tx = ensure_video_fx_async_sender(ui_state);
    let clip_id = clip.id;
    let clip_motion_sig = clip.stabilize_motion_signature(&asset.path);
    let src_path = asset.path.clone();
    let total_secs = asset.duration_secs.max(0.2);
    let cache_scope = super::active_project_cache_scope();
    let ctx_clone = ctx.clone();

    std::thread::spawn(move || {
        super::pin_worker_thread_cache_scope(&cache_scope);
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        if let Err(e) = std::fs::create_dir_all(&dir) {
            let _ = tx.send(VideoFxAsyncEvent::ProcessedClipFailed {
                clip_id,
                sig,
                message: format!("Cannot create cache folder: {e}"),
            });
            ctx_clone.request_repaint();
            return;
        }

        let mut filters = Vec::new();
        let trf_name = format!("stab_{sig:016x}.trf");
        let shared_trf = stabilize_trf_cache_path(clip_motion_sig);
        if plan.needs_vidstab {
            let active_trf = if shared_trf.is_file() {
                shared_trf.file_name().map(|n| n.to_string_lossy().into_owned())
            } else {
                let pass1 = hidden_command("ffmpeg")
                    .current_dir(&dir)
                    .args([
                        "-y",
                        "-v",
                        "error",
                        "-i",
                        &src_path,
                        "-vf",
                        &format!("vidstabdetect=shakiness=6:accuracy=9:fileformat=ascii:result={trf_name}"),
                        "-f",
                        "null",
                        "-",
                    ])
                    .output();
                if pass1.is_ok_and(|o| o.status.success()) && dir.join(&trf_name).is_file() {
                    let _ = std::fs::copy(dir.join(&trf_name), &shared_trf);
                    Some(trf_name.clone())
                } else {
                    None
                }
            };
            if cancel.load(Ordering::Relaxed) {
                let _ = std::fs::remove_file(dir.join(&trf_name));
                return;
            }
            if let Some(trf_file) = active_trf {
                filters.push(format!(
                    "vidstabtransform=input={trf_file}:smoothing={}:zoom={}:interpol=bicubic",
                    plan.vidstab_smoothing, plan.vidstab_zoom
                ));
            } else {
                filters.push("deshake".to_owned());
            }
            let _ = tx.send(VideoFxAsyncEvent::ProcessedClipProgress {
                clip_id,
                label: plan.label.clone(),
                pct: 35,
            });
            ctx_clone.request_repaint();
        }
        filters.extend(plan.vf_chain.iter().cloned());

        let tmp_path = dir.join(format!("fx_{sig:016x}.tmp.{ext}"));
        let mut args: Vec<String> = vec![
            "-y".to_owned(),
            "-v".to_owned(),
            "error".to_owned(),
            "-stats_period".to_owned(),
            "0.1".to_owned(),
            "-progress".to_owned(),
            "pipe:1".to_owned(),
            "-nostats".to_owned(),
            "-filter_threads".to_owned(),
            "0".to_owned(),
            "-filter_complex_threads".to_owned(),
            "0".to_owned(),
            "-i".to_owned(),
            src_path.clone(),
        ];

        if let Some((ew, eh)) = plan.ai_expand_dims {
            let pre = if filters.is_empty() {
                String::new()
            } else {
                format!("{},", filters.join(","))
            };
            let fc = format!(
                "[0:v]{pre}split=2[bg][fg];\
                 [bg]scale={ew}:{eh}:force_original_aspect_ratio=increase,crop={ew}:{eh},gblur=sigma=24[bgb];\
                 [bgb][fg]overlay=(W-w)/2:(H-h)/2[vout]"
            );
            args.extend([
                "-filter_complex".to_owned(),
                fc,
                "-map".to_owned(),
                "[vout]".to_owned(),
            ]);
            if !is_photo {
                args.extend(["-map".to_owned(), "0:a?".to_owned()]);
            }
        } else if !filters.is_empty() {
            args.extend(["-vf".to_owned(), filters.join(",")]);
        }

        if is_photo {
            args.extend(["-frames:v".to_owned(), "1".to_owned()]);
        } else {
            push_fast_cache_h264_encoder_args(&mut args, 0, 30.0, None);
            args.extend([
                "-pix_fmt".to_owned(),
                "yuv420p".to_owned(),
                "-color_range".to_owned(),
                "tv".to_owned(),
                "-colorspace".to_owned(),
                "bt709".to_owned(),
                "-color_primaries".to_owned(),
                "bt709".to_owned(),
                "-color_trc".to_owned(),
                "bt709".to_owned(),
                "-c:a".to_owned(),
                "copy".to_owned(),
                "-movflags".to_owned(),
                "+faststart".to_owned(),
            ]);
        }
        args.push(tmp_path.to_string_lossy().into_owned());

        let spawn_res = hidden_command("ffmpeg")
            .current_dir(&dir)
            .args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();

        let ok = match spawn_res {
            Ok(mut child) => {
                let mut last_pct = if plan.needs_vidstab { 35u8 } else { 1u8 };
                if let Some(stdout) = child.stdout.take() {
                    let reader = BufReader::new(stdout);
                    for line in reader.lines().map_while(Result::ok) {
                        if cancel.load(Ordering::Relaxed) {
                            let _ = child.kill();
                            break;
                        }
                        if let Some(us_str) = line.strip_prefix("out_time_us=")
                            && let Ok(us) = us_str.trim().parse::<u64>()
                        {
                            let frac = ((us as f64) / 1_000_000.0 / total_secs).clamp(0.0, 1.0);
                            let pct = if plan.needs_vidstab {
                                (35.0 + frac * 64.0).round() as u8
                            } else {
                                (frac * 99.0).round() as u8
                            }
                            .clamp(1, 99);
                            if pct >= last_pct + 2 {
                                last_pct = pct;
                                let _ = tx.send(VideoFxAsyncEvent::ProcessedClipProgress {
                                    clip_id,
                                    label: plan.label.clone(),
                                    pct,
                                });
                                ctx_clone.request_repaint();
                            }
                        }
                    }
                }
                if cancel.load(Ordering::Relaxed) {
                    let _ = child.wait();
                    false
                } else {
                    child
                        .wait_with_output()
                        .is_ok_and(|o| o.status.success() && tmp_path.is_file())
                }
            }
            Err(_) => false,
        };

        let _ = std::fs::remove_file(dir.join(&trf_name));
        if cancel.load(Ordering::Relaxed) {
            let _ = std::fs::remove_file(&tmp_path);
            let _ = tx.send(VideoFxAsyncEvent::ProcessedClipFailed {
                clip_id,
                sig,
                message: String::new(),
            });
        } else if ok && std::fs::rename(&tmp_path, &out_path).is_ok() {
            let _ = tx.send(VideoFxAsyncEvent::ProcessedClipReady {
                clip_id,
                sig,
                path: out_path,
                label: plan.label,
                is_photo,
            });
        } else {
            let _ = std::fs::remove_file(&tmp_path);
            let _ = tx.send(VideoFxAsyncEvent::ProcessedClipFailed {
                clip_id,
                sig,
                message: format!("FFmpeg {} failed", plan.label),
            });
        }
        ctx_clone.request_repaint();
    });
}

fn load_processed_photo_texture(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    clip_id: u64,
    sig: u64,
    path: &Path,
) {
    if let Some(frame) = media::decode_video_frame_at(path, 0.0, None) {
        let color_img = egui::ColorImage::from_rgba_unmultiplied(frame.dimensions(), &frame.rgba);
        let shared = Arc::new(color_img.clone());
        let tex = ctx.load_texture(
            format!("ed_vfx_photo_{clip_id}_{sig:016x}"),
            color_img,
            egui::TextureOptions::LINEAR,
        );
        ui_state.video_fx_photo_images.insert((clip_id, sig), shared);
        ui_state.video_fx_photo_textures.insert((clip_id, sig), tex);
    }
}

/// Extracts raw grayscale frames `(width × height)` from a video file using FFmpeg.
pub(super) fn extract_grayscale_frames(
    src_path: &str,
    trim_in: f64,
    dur: f64,
    fps: f32,
    w: usize,
    h: usize,
) -> Vec<Vec<u8>> {
    let vf = format!("fps={fps:.2},scale={w}:{h},format=gray");
    let out = hidden_command("ffmpeg")
        .args([
            "-v",
            "error",
            "-ss",
            &format!("{:.3}", trim_in.max(0.0)),
            "-t",
            &format!("{:.3}", dur.clamp(0.25, 180.0)),
            "-i",
            src_path,
            "-an",
            "-vf",
            &vf,
            "-f",
            "rawvideo",
            "-",
        ])
        .output();
    let Ok(output) = out else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let frame_len = w * h;
    if frame_len == 0 {
        return Vec::new();
    }
    output
        .stdout
        .chunks_exact(frame_len)
        .map(<[u8]>::to_vec)
        .collect()
}

/// Spawns real local CV `Auto reframe` worker using FFmpeg grayscale extraction +
/// pure-Rust edge/motion saliency analysis (`timeline::analyze_saliency_centers_luma`).
#[allow(clippy::too_many_arguments)]
fn spawn_auto_reframe_worker(
    clip_id: u64,
    src_path: String,
    src_w: u32,
    src_h: u32,
    trim_in: f64,
    dur: f64,
    ratio_idx: usize,
    stab_idx: usize,
    speed_idx: usize,
    tx: mpsc::Sender<VideoFxAsyncEvent>,
    ctx: egui::Context,
) {
    std::thread::spawn(move || {
        let _ = tx.send(VideoFxAsyncEvent::ProcessedClipProgress {
            clip_id,
            label: "Auto reframing".to_owned(),
            pct: 15,
        });
        ctx.request_repaint();

        const W: usize = 96;
        const H: usize = 54;
        const FPS: f32 = 1.0;
        let frames = extract_grayscale_frames(&src_path, trim_in, dur, FPS, W, H);
        let centers = if frames.is_empty() {
            vec![(0.5, 0.5)]
        } else {
            analyze_saliency_centers_luma(&frames, W, H, stab_idx, speed_idx)
        };

        let sw = src_w.max(64) as f32;
        let sh = src_h.max(64) as f32;
        let src_ratio = sw / sh;
        let target_ratio_opt = target_aspect_for_auto_reframe_idx(ratio_idx);
        let (target_ratio, ratio_label) = match (ratio_idx, target_ratio_opt) {
            (1, Some(r)) => (r, Some("16:9".to_owned())),
            (2, Some(r)) => (r, Some("4:3".to_owned())),
            (3, Some(r)) => (r, Some("2:1".to_owned())),
            (4, Some(r)) => (r, Some("1:1".to_owned())),
            (5, Some(r)) => (r, Some("3:4".to_owned())),
            (6, Some(r)) => (r, Some("9:16".to_owned())),
            (7, Some(r)) => (r, Some("1.85:1".to_owned())),
            (8, Some(r)) => (r, Some("2.35:1".to_owned())),
            _ => (src_ratio, None),
        };

        // Scale up so the reframed source covers the target aspect canvas cleanly.
        let cover_mul = if target_ratio < src_ratio {
            (src_ratio / target_ratio).clamp(1.0, 3.0)
        } else {
            (target_ratio / src_ratio).clamp(1.0, 3.0)
        };
        let scale_pct = (cover_mul * 100.0).clamp(100.0, 300.0);
        let max_pan_x = ((cover_mul - 1.0) * 0.5 * sw).max(0.0);
        let max_pan_y = ((cover_mul - 1.0) * 0.5 * sh).max(0.0);

        let step = if centers.len() > 1 {
            dur / ((centers.len() - 1) as f64)
        } else {
            0.0
        };
        let keyframes: Vec<(f64, f32, f32)> = centers
            .into_iter()
            .enumerate()
            .map(|(i, (cx, cy))| {
                let t = (i as f64) * step;
                let px = (-(cx - 0.5) * sw * cover_mul).clamp(-max_pan_x, max_pan_x);
                let py = (-(cy - 0.5) * sh * cover_mul).clamp(-max_pan_y, max_pan_y);
                (t, px, py)
            })
            .collect();

        let _ = tx.send(VideoFxAsyncEvent::AutoReframeDone {
            clip_id,
            scale_pct,
            keyframes,
            target_ratio_label: ratio_label,
        });
        ctx.request_repaint();
    });
}

/// Spawns real local CV `Camera tracking` worker using FFmpeg 4fps grayscale extraction +
/// pure-Rust SAD template tracker (`timeline::track_template_sequence_luma`).
#[allow(clippy::too_many_arguments)]
fn spawn_camera_tracking_worker(
    clip_id: u64,
    src_path: String,
    src_w: u32,
    src_h: u32,
    trim_in: f64,
    dur: f64,
    roi: [f32; 4],
    fit_canvas: bool,
    tx: mpsc::Sender<VideoFxAsyncEvent>,
    ctx: egui::Context,
) {
    std::thread::spawn(move || {
        let _ = tx.send(VideoFxAsyncEvent::ProcessedClipProgress {
            clip_id,
            label: "Tracking".to_owned(),
            pct: 15,
        });
        ctx.request_repaint();

        const W: usize = 128;
        const H: usize = 72;
        const FPS: f32 = 4.0;
        let frames = extract_grayscale_frames(&src_path, trim_in, dur, FPS, W, H);
        let tracked = if frames.is_empty() {
            vec![(roi[0], roi[1])]
        } else {
            track_template_sequence_luma(&frames, W, H, roi)
        };

        let sw = src_w.max(64) as f32;
        let sh = src_h.max(64) as f32;
        let scale_mul = if fit_canvas { 1.24 } else { 1.0 };
        let scale_pct = scale_mul * 100.0;
        let max_pan_x = if fit_canvas {
            (scale_mul - 1.0) * 0.5 * sw
        } else {
            sw * 0.45
        };
        let max_pan_y = if fit_canvas {
            (scale_mul - 1.0) * 0.5 * sh
        } else {
            sh * 0.45
        };

        let step = if tracked.len() > 1 {
            dur / ((tracked.len() - 1) as f64)
        } else {
            0.0
        };
        let keyframes: Vec<(f64, f32, f32)> = tracked
            .into_iter()
            .enumerate()
            .map(|(i, (cx, cy))| {
                let t = (i as f64) * step;
                let px = (-(cx - 0.5) * sw * scale_mul).clamp(-max_pan_x, max_pan_x);
                let py = (-(cy - 0.5) * sh * scale_mul).clamp(-max_pan_y, max_pan_y);
                (t, px, py)
            })
            .collect();

        let _ = tx.send(VideoFxAsyncEvent::CameraTrackingDone {
            clip_id,
            scale_pct,
            keyframes,
        });
        ctx.request_repaint();
    });
}

/// Spawns real local Windows SAPI TTS synthesis for `Lip sync` (places synthesized `.wav`
/// onto the Audio Track aligned to the selected clip).
fn spawn_lip_sync_tts_worker(
    clip_id: u64,
    text: String,
    voice_idx: usize,
    keep_bg_sound: bool,
    tx: mpsc::Sender<VideoFxAsyncEvent>,
    ctx: egui::Context,
) {
    std::thread::spawn(move || {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let dir = base
            .join("AlurStudio")
            .join("User Data")
            .join("Cache")
            .join("GeneratedAudio");
        if let Err(e) = std::fs::create_dir_all(&dir) {
            let _ = tx.send(VideoFxAsyncEvent::LipSyncAudioReady {
                clip_id,
                asset: Err(format!("Cannot create audio folder: {e}")),
                keep_bg_sound,
            });
            ctx.request_repaint();
            return;
        }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let out_path = dir.join(format!("lipsync_tts_{clip_id}_{stamp}.wav"));
        let safe_text = text.replace('\'', "''");
        let safe_path = out_path.to_string_lossy().replace('\'', "''");
        let ps = format!(
            "Add-Type -AssemblyName System.Speech; \
             $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
             $voices = $s.GetInstalledVoices(); \
             if ($voices.Count -gt 0) {{ $s.SelectVoice($voices[{voice_idx} % $voices.Count].VoiceInfo.Name) }}; \
             $s.SetOutputToWaveFile('{safe_path}'); \
             $s.Speak('{safe_text}'); \
             $s.Dispose()"
        );
        let ok = hidden_command("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &ps])
            .output()
            .is_ok_and(|o| o.status.success() && out_path.is_file());

        let asset = if ok {
            let (raw_dur, _, _, _) = media::probe_with_ffprobe(&out_path);
            let file_name = out_path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("lipsync_tts.wav")
                .to_owned();
            Ok(ImportedMediaAsset {
                id: 0,
                path: out_path.to_string_lossy().replace('\\', "/"),
                file_name,
                kind: MediaAssetKind::Audio,
                duration_secs: if raw_dur > 0.1 { raw_dur } else { 2.5 },
                width: 0,
                height: 0,
                fps: 30.0,
                created_at_unix_ms: 0,
            })
        } else {
            Err("Windows SAPI TTS synthesis failed".to_owned())
        };
        let _ = tx.send(VideoFxAsyncEvent::LipSyncAudioReady {
            clip_id,
            asset,
            keep_bg_sound,
        });
        ctx.request_repaint();
    });
}

/// Spawns Win32 image file picker for `Canvas > Brand`.
fn spawn_pick_canvas_brand_image_worker(
    clip_id: u64,
    tx: mpsc::Sender<VideoFxAsyncEvent>,
    ctx: egui::Context,
) {
    std::thread::spawn(move || {
        let picked = pick_single_file_win32(
            "Choose Brand Background Image",
            "Image files (*.png;*.jpg;*.jpeg;*.webp;*.bmp)\0*.png;*.jpg;*.jpeg;*.webp;*.bmp\0All files (*.*)\0*.*\0\0",
        );
        if let Some(path) = picked {
            let _ = tx.send(VideoFxAsyncEvent::CanvasBrandImagePicked { clip_id, path });
            ctx.request_repaint();
        }
    });
}

/// Handles a `VideoBasicAction` emitted from the `Video > Basic` Inspector UI.
pub(super) fn handle_video_basic_action(
    action: VideoBasicAction,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    ctx: &egui::Context,
    now: f64,
) {
    ensure_relight_presets_loaded(ui_state);
    match action {
        VideoBasicAction::RefreshFxCache => {
            let target_ids = state.selected_timeline_clip_ids_effective();
            for cid in target_ids {
                if let Some(clip) = state.timeline_clips.iter().find(|c| c.id == cid).cloned()
                    && let Some(asset) = state.media_by_id(clip.media_id).cloned()
                {
                    trigger_video_fx_processing_for_clip(&clip, &asset, ui_state, ctx);
                }
            }
            ui_state.timeline_still_key = None;
            ui_state.timeline_seek_dirty = true;
            if state.is_playing {
                start_timeline_playback_engine(state, ui_state, ctx);
            }
        }
        VideoBasicAction::ToggleStabilize(enabled) => {
            let target_ids = state.selected_timeline_clip_ids_effective();
            for cid in target_ids {
                if let Some(clip) = state.timeline_clips.iter().find(|c| c.id == cid).cloned()
                    && let Some(asset) = state.media_by_id(clip.media_id).cloned()
                {
                    if enabled {
                        trigger_stabilize_analysis_for_clip(&clip, &asset, ui_state, ctx, now);
                    } else {
                        if let Some(flag) = ui_state.stabilize_cancel_flags.remove(&cid) {
                            flag.store(true, Ordering::Relaxed);
                        }
                        ui_state.stabilize_queued_clips.remove(&cid);
                        ui_state.stabilize_progress_pct.remove(&cid);
                        let msig = clip.stabilize_motion_signature(&asset.path);
                        ui_state.stabilize_in_flight.remove(&msig);
                        dequeue_pending_clip_visual_tasks(cid, state, ui_state, ctx, now);
                    }
                    // Refresh combined heavy cache only when another combined-pipeline effect is active.
                    let is_photo = asset.kind == MediaAssetKind::Photo;
                    if has_other_combined_video_fx(&clip, is_photo)
                        && let Some(plan) =
                            build_video_fx_ffmpeg_plan(&clip, asset.width, asset.height, is_photo)
                        && (!plan.vf_chain.is_empty() || plan.ai_expand_dims.is_some())
                    {
                        trigger_video_fx_processing_for_clip(&clip, &asset, ui_state, ctx);
                    }
                }
            }
            ui_state.timeline_still_key = None;
            ui_state.timeline_seek_dirty = true;
            if state.is_playing {
                start_timeline_playback_engine(state, ui_state, ctx);
            }
        }
        VideoBasicAction::StabilizeLevelSwitched => {
            let target_ids = state.selected_timeline_clip_ids_effective();
            let mut any_stabilize_active = false;
            for cid in target_ids {
                if let Some(clip) = state.timeline_clips.iter().find(|c| c.id == cid).cloned()
                    && clip.quick_tools.stabilize
                    && let Some(asset) = state.media_by_id(clip.media_id).cloned()
                {
                    any_stabilize_active = true;
                    let msig = clip.stabilize_motion_signature(&asset.path);
                    if !ui_state.stabilize_trajectories.contains_key(&msig) {
                        trigger_stabilize_analysis_for_clip(&clip, &asset, ui_state, ctx, now);
                    }
                    // Refresh combined heavy cache only when another combined-pipeline effect is active.
                    let is_photo = asset.kind == MediaAssetKind::Photo;
                    if has_other_combined_video_fx(&clip, is_photo)
                        && let Some(plan) =
                            build_video_fx_ffmpeg_plan(&clip, asset.width, asset.height, is_photo)
                        && (!plan.vf_chain.is_empty() || plan.ai_expand_dims.is_some())
                    {
                        trigger_video_fx_processing_for_clip(&clip, &asset, ui_state, ctx);
                    }
                }
            }
            if any_stabilize_active {
                ui_state.show_timeline_toast(STABILIZE_SWITCHED_TOAST, now);
            }
            ui_state.timeline_still_key = None;
            ui_state.timeline_seek_dirty = true;
            if state.is_playing {
                start_timeline_playback_engine(state, ui_state, ctx);
            }
        }
        VideoBasicAction::ToggleEnhanceQuality(enabled) => {
            let target_ids = state.selected_timeline_clip_ids_effective();
            for cid in target_ids {
                if let Some(clip) = state.timeline_clips.iter().find(|c| c.id == cid).cloned()
                    && let Some(asset) = state.media_by_id(clip.media_id).cloned()
                {
                    let is_photo = asset.kind == MediaAssetKind::Photo;
                    if enabled {
                        if is_enhance_quality_only_clip(&clip, is_photo) {
                            trigger_enhance_quality_for_clip(&clip, &asset, ui_state, ctx, now);
                        } else {
                            trigger_video_fx_processing_for_clip(&clip, &asset, ui_state, ctx);
                        }
                    } else {
                        if let Some(flag) = ui_state.enhance_quality_cancel_flags.remove(&cid) {
                            flag.store(true, Ordering::Relaxed);
                        }
                        ui_state.enhance_quality_queued_clips.remove(&cid);
                        ui_state.enhance_quality_progress.remove(&cid);
                        ui_state
                            .enhance_quality_in_flight
                            .retain(|(c, _)| *c != cid);
                        dequeue_pending_clip_visual_tasks(cid, state, ui_state, ctx, now);
                        if has_other_combined_video_fx(&clip, is_photo)
                            && build_video_fx_ffmpeg_plan(&clip, asset.width, asset.height, is_photo)
                                .is_some()
                        {
                            trigger_video_fx_processing_for_clip(&clip, &asset, ui_state, ctx);
                        }
                    }
                    ui_state.timeline_clip_still_keys.remove(&cid);
                    ui_state.timeline_clip_fast_scrub_keys.remove(&cid);
                }
            }
            ui_state.timeline_still_key = None;
            ui_state.timeline_seek_dirty = true;
            if state.is_playing {
                start_timeline_playback_engine(state, ui_state, ctx);
            }
        }
        VideoBasicAction::EnhanceQualityLevelSwitched => {
            let target_ids = state.selected_timeline_clip_ids_effective();
            for cid in target_ids {
                if let Some(clip) = state.timeline_clips.iter().find(|c| c.id == cid).cloned()
                    && clip.quick_tools.enhance_quality
                    && let Some(asset) = state.media_by_id(clip.media_id).cloned()
                {
                    let is_photo = asset.kind == MediaAssetKind::Photo;
                    if is_enhance_quality_only_clip(&clip, is_photo) {
                        trigger_enhance_quality_for_clip(&clip, &asset, ui_state, ctx, now);
                    } else {
                        trigger_video_fx_processing_for_clip(&clip, &asset, ui_state, ctx);
                    }
                    ui_state.timeline_clip_still_keys.remove(&cid);
                    ui_state.timeline_clip_fast_scrub_keys.remove(&cid);
                }
            }
            ui_state.timeline_still_key = None;
            ui_state.timeline_seek_dirty = true;
            if state.is_playing {
                start_timeline_playback_engine(state, ui_state, ctx);
            }
        }
        VideoBasicAction::ToggleAutoRemoval(enabled) => {
            let stroke = state.current_remove_bg_stroke_style();
            ui_state.active_remove_bg_stroke = stroke;
            let target_ids = state.selected_timeline_clip_ids_effective();
            for cid in target_ids {
                if let Some(clip) = state.timeline_clips.iter().find(|c| c.id == cid).cloned()
                    && let Some(asset) = state.media_by_id(clip.media_id).cloned()
                {
                    if enabled {
                        trigger_auto_removal_for_clip(&clip, &asset, stroke, ui_state, ctx, now);
                    } else {
                        if let Some(flag) = ui_state.auto_removal_cancel_flags.remove(&cid) {
                            flag.store(true, Ordering::Relaxed);
                        }
                        ui_state.auto_removal_progress.remove(&cid);
                        ui_state.auto_removal_progress_exact.remove(&cid);
                        ui_state
                            .auto_removal_in_flight
                            .retain(|(c, _)| *c != cid);
                    }
                    ui_state.timeline_clip_still_keys.remove(&cid);
                    ui_state.timeline_clip_fast_scrub_keys.remove(&cid);
                }
            }
            ui_state.timeline_still_key = None;
            ui_state.timeline_seek_dirty = true;
            if state.is_playing {
                start_timeline_playback_engine(state, ui_state, ctx);
            }
        }
        VideoBasicAction::RefreshAutoRemovalStroke => {
            let stroke = state.current_remove_bg_stroke_style();
            ui_state.active_remove_bg_stroke = stroke;
            let target_ids = state.selected_timeline_clip_ids_effective();
            for cid in target_ids {
                if let Some(clip) = state.timeline_clips.iter().find(|c| c.id == cid).cloned()
                    && clip.quick_tools.auto_removal
                    && let Some(asset) = state.media_by_id(clip.media_id).cloned()
                {
                    trigger_auto_removal_for_clip(&clip, &asset, stroke, ui_state, ctx, now);
                    ui_state.timeline_clip_still_keys.remove(&cid);
                    ui_state.timeline_clip_fast_scrub_keys.remove(&cid);
                }
                ui_state.custom_removal_alpha_textures.remove(&cid);
            }
            ui_state.timeline_still_key = None;
            ui_state.timeline_seek_dirty = true;
            if state.is_playing {
                start_timeline_playback_engine(state, ui_state, ctx);
            }
        }
        VideoBasicAction::ToggleCustomRemoval(enabled) => {
            let target_ids = state.selected_timeline_clip_ids_effective();
            for cid in target_ids {
                if enabled {
                    // Mutually cancel any in-flight Auto removal on the same clip.
                    if let Some(flag) = ui_state.auto_removal_cancel_flags.remove(&cid) {
                        flag.store(true, Ordering::Relaxed);
                    }
                    ui_state.auto_removal_progress.remove(&cid);
                    ui_state.auto_removal_progress_exact.remove(&cid);
                    ui_state
                        .auto_removal_in_flight
                        .retain(|(c, _)| *c != cid);
                } else {
                    cancel_custom_removal_for_clip(cid, ui_state, now, false);
                }
                ui_state.custom_removal_alpha_textures.remove(&cid);
                ui_state.timeline_clip_still_keys.remove(&cid);
                ui_state.timeline_clip_fast_scrub_keys.remove(&cid);
            }
            ui_state.custom_removal_live_anchor = None;
            ui_state.timeline_still_key = None;
            ui_state.timeline_seek_dirty = true;
        }
        VideoBasicAction::ApplyCustomRemoval => {
            let stroke_style = state.current_remove_bg_stroke_style();
            ui_state.active_remove_bg_stroke = stroke_style;
            let target_ids = state.selected_timeline_clip_ids_effective();
            for cid in target_ids {
                if let Some(clip) = state.timeline_clips.iter().find(|c| c.id == cid).cloned()
                    && let Some(asset) = state.media_by_id(clip.media_id).cloned()
                {
                    trigger_custom_removal_for_clip(
                        &clip,
                        &asset,
                        stroke_style,
                        state,
                        ui_state,
                        ctx,
                        now,
                    );
                }
            }
        }
        VideoBasicAction::ResetCustomRemoval => {
            let target_ids = state.selected_timeline_clip_ids_effective();
            for cid in target_ids {
                cancel_custom_removal_for_clip(cid, ui_state, now, false);
                ui_state.custom_removal_alpha_textures.remove(&cid);
                ui_state.timeline_clip_still_keys.remove(&cid);
                ui_state.timeline_clip_fast_scrub_keys.remove(&cid);
            }
            ui_state.custom_removal_live_anchor = None;
            ui_state.timeline_still_key = None;
            ui_state.timeline_seek_dirty = true;
        }
        VideoBasicAction::RunAiRemove => {
            if let Some(clip) = state.selected_timeline_clip().cloned() {
                if clip.meta.basic_fx.ai_remove_strokes.is_empty() {
                    ui_state.show_toast(
                        "Paint over an object in the Player first using the brush",
                        now,
                    );
                    return;
                }
                let _ = state.mutate_selected_basic_fx(true, |fx| {
                    fx.ai_remove_enabled = true;
                    fx.ai_remove_applied = true;
                });
                if let Some(updated) = state.selected_timeline_clip().cloned()
                    && let Some(asset) = state.media_by_id(updated.media_id).cloned()
                {
                    trigger_video_fx_processing_for_clip(&updated, &asset, ui_state, ctx);
                    ui_state.show_toast("Running local FFmpeg object removal...", now);
                }
            }
        }
        VideoBasicAction::RunAiExpand => {
            if let Some(clip) = state.selected_timeline_clip().cloned() {
                if clip.meta.basic_fx.ai_expand_aspect_idx == 0 {
                    ui_state.show_toast(
                        "Choose a target Aspect ratio (e.g. 16:9 or 9:16) to expand",
                        now,
                    );
                    return;
                }
                let _ = state.mutate_selected_basic_fx(true, |fx| {
                    fx.ai_expand_enabled = true;
                    fx.ai_expand_applied = true;
                });
                if let Some(updated) = state.selected_timeline_clip().cloned()
                    && let Some(asset) = state.media_by_id(updated.media_id).cloned()
                {
                    trigger_video_fx_processing_for_clip(&updated, &asset, ui_state, ctx);
                    ui_state.show_toast("Expanding canvas with local FFmpeg...", now);
                }
            }
        }
        VideoBasicAction::RunAiRemix => {
            if let Some(clip) = state.selected_timeline_clip().cloned() {
                let prompt = clip.meta.basic_fx.ai_remix_prompt.trim().to_owned();
                if prompt.is_empty() {
                    ui_state.show_toast("Enter a style prompt (e.g. cinematic, vintage, neon, b&w)", now);
                    return;
                }
                if let Some(style) = detect_local_ai_remix_style(&prompt) {
                    let _ = state.mutate_selected_basic_fx(true, |fx| {
                        fx.ai_remix_enabled = true;
                        fx.ai_remix_local_style = Some(style.to_owned());
                    });
                    if let Some(updated) = state.selected_timeline_clip().cloned()
                        && let Some(asset) = state.media_by_id(updated.media_id).cloned()
                    {
                        trigger_video_fx_processing_for_clip(&updated, &asset, ui_state, ctx);
                        ui_state.show_toast(
                            format!("Applying local AI remix style: {style}"),
                            now,
                        );
                    }
                } else {
                    ui_state.show_toast(
                        "Local style supports: b&w, vintage, neon, warm, cool, cinematic, vivid, dreamy (generative object edit requires cloud AI)",
                        now,
                    );
                }
            }
        }
        VideoBasicAction::RunLipSync => {
            if let Some(clip) = state.selected_timeline_clip().cloned() {
                let fx = &clip.meta.basic_fx;
                let text = if fx.lip_sync_tab == 0 {
                    fx.lip_sync_text.trim().to_owned()
                } else {
                    "Audio lip sync ready".to_owned()
                };
                if text.is_empty() {
                    ui_state.show_toast("Enter speech text for Lip sync TTS", now);
                    return;
                }
                let _ = state.mutate_selected_basic_fx(true, |f| f.lip_sync_enabled = true);
                let tx = ensure_video_fx_async_sender(ui_state);
                spawn_lip_sync_tts_worker(
                    clip.id,
                    text,
                    fx.lip_sync_voice_idx,
                    fx.lip_sync_keep_bg_sound,
                    tx,
                    ctx.clone(),
                );
                ui_state.show_toast("Synthesizing Lip sync voiceover audio...", now);
            }
        }
        VideoBasicAction::SaveRelightPreset => {
            if let Some(fx) = state.selected_basic_fx() {
                let next_num = ui_state.relight_saved_presets.len() + 1;
                let rec = RelightPresetRecord::from_light(
                    format!("Custom {next_num}"),
                    &fx.active_relight_light(),
                );
                ui_state.relight_saved_presets.push(rec);
                persist_relight_presets(&ui_state.relight_saved_presets);
                ui_state.show_toast(format!("Saved Relight preset: Custom {next_num}"), now);
            }
        }
        VideoBasicAction::RunAutoReframe => {
            if let Some(clip) = state.selected_timeline_clip().cloned()
                && let Some(asset) = state.media_by_id(clip.media_id).cloned()
            {
                if asset.kind != MediaAssetKind::Video || !Path::new(&asset.path).is_file() {
                    ui_state.show_toast("Select an online video clip for Auto reframe", now);
                    return;
                }
                let fx = clip.meta.basic_fx.clone();
                let tx = ensure_video_fx_async_sender(ui_state);
                spawn_auto_reframe_worker(
                    clip.id,
                    asset.path,
                    asset.width,
                    asset.height,
                    clip.trim_in_secs,
                    clip.duration_secs(),
                    fx.auto_reframe_ratio_idx,
                    fx.auto_reframe_stab_idx,
                    fx.auto_reframe_speed_idx,
                    tx,
                    ctx.clone(),
                );
                ui_state.show_toast("Analyzing subject motion for Auto reframe...", now);
            }
        }
        VideoBasicAction::RunCameraTracking => {
            if let Some(clip) = state.selected_timeline_clip().cloned()
                && let Some(asset) = state.media_by_id(clip.media_id).cloned()
            {
                if asset.kind != MediaAssetKind::Video || !Path::new(&asset.path).is_file() {
                    ui_state.show_toast("Select an online video clip for Camera tracking", now);
                    return;
                }
                let fx = clip.meta.basic_fx.clone();
                let tx = ensure_video_fx_async_sender(ui_state);
                spawn_camera_tracking_worker(
                    clip.id,
                    asset.path,
                    asset.width,
                    asset.height,
                    clip.trim_in_secs,
                    clip.duration_secs(),
                    fx.camera_tracking_roi,
                    true,
                    tx,
                    ctx.clone(),
                );
                ui_state.show_toast("Tracking target in video frames...", now);
            }
        }
        VideoBasicAction::PickCanvasBrandImage => {
            if let Some(clip_id) = state.selected_timeline_clip_id {
                let tx = ensure_video_fx_async_sender(ui_state);
                spawn_pick_canvas_brand_image_worker(clip_id, tx, ctx.clone());
            }
        }
    }
}

/// Silently cancels and stops every active or queued background task belonging to timeline
/// clips that no longer exist in `state.timeline_clips` (matching CapCut `10.1.0.4336`
/// `VideoAlgController::removeSegment @ 0x185eedc75`: deleting a clip immediately terminates
/// its tasks and restores Player header to `"Player-Timeline 01"` with no cancel toast).
/// Returns `true` if any orphaned task or TaskCenter banner state was cleared.
pub(super) fn prune_orphaned_clip_tasks(
    state: &EditorWorkspaceState,
    ui_state: &mut EditorUiState,
) -> bool {
    let any_tracked = !ui_state.stabilize_progress_pct.is_empty()
        || !ui_state.stabilize_queued_clips.is_empty()
        || !ui_state.stabilize_cancel_flags.is_empty()
        || !ui_state.stabilize_in_flight.is_empty()
        || !ui_state.enhance_quality_progress.is_empty()
        || !ui_state.enhance_quality_queued_clips.is_empty()
        || !ui_state.enhance_quality_cancel_flags.is_empty()
        || !ui_state.enhance_quality_in_flight.is_empty()
        || !ui_state.auto_removal_progress.is_empty()
        || !ui_state.auto_removal_cancel_flags.is_empty()
        || !ui_state.auto_removal_in_flight.is_empty()
        || !ui_state.custom_removal_progress.is_empty()
        || !ui_state.custom_removal_cancel_flags.is_empty()
        || !ui_state.custom_removal_in_flight.is_empty()
        || !ui_state.video_fx_progress.is_empty()
        || !ui_state.video_fx_cancel_flags.is_empty()
        || !ui_state.video_fx_in_flight.is_empty()
        || !ui_state.enhance_voice_progress.is_empty()
        || !ui_state.enhance_voice_in_flight.is_empty()
        || !ui_state.isolate_voice_progress.is_empty()
        || !ui_state.isolate_voice_in_flight.is_empty()
        || !ui_state.audio_translator_progress.is_empty()
        || !ui_state.audio_translator_in_flight.is_empty()
        || !ui_state.normalize_loudness_progress.is_empty()
        || !ui_state.normalize_loudness_in_flight.is_empty()
        || ui_state.task_center_last_finished_clip_id.is_some()
        || ui_state.task_center_selected_group.is_some();
    if !any_tracked {
        return false;
    }

    let clip_exists = |cid: u64| state.timeline_clips.iter().any(|c| c.id == cid);
    let mut changed = false;

    // 1. Stabilize (running or queued)
    let orphan_stab_flags: Vec<u64> = ui_state
        .stabilize_cancel_flags
        .keys()
        .copied()
        .filter(|&cid| !clip_exists(cid))
        .collect();
    for cid in orphan_stab_flags {
        if let Some(flag) = ui_state.stabilize_cancel_flags.remove(&cid) {
            flag.store(true, Ordering::Relaxed);
            changed = true;
        }
    }
    let before = ui_state.stabilize_progress_pct.len();
    ui_state.stabilize_progress_pct.retain(|&cid, _| clip_exists(cid));
    changed |= ui_state.stabilize_progress_pct.len() != before;
    let before = ui_state.stabilize_queued_clips.len();
    ui_state.stabilize_queued_clips.retain(|&cid| clip_exists(cid));
    changed |= ui_state.stabilize_queued_clips.len() != before;
    if !ui_state.stabilize_in_flight.is_empty() {
        let mut live_sigs: std::collections::HashSet<u64> = std::collections::HashSet::new();
        for &cid in ui_state.stabilize_progress_pct.keys() {
            if let Some(clip) = state.timeline_clips.iter().find(|c| c.id == cid)
                && let Some(asset) = state.media_by_id(clip.media_id)
            {
                live_sigs.insert(clip.stabilize_motion_signature(&asset.path));
            }
        }
        let before = ui_state.stabilize_in_flight.len();
        ui_state.stabilize_in_flight.retain(|sig| live_sigs.contains(sig));
        changed |= ui_state.stabilize_in_flight.len() != before;
    }

    // 2. Enhance quality (running or queued)
    let orphan_enh_flags: Vec<u64> = ui_state
        .enhance_quality_cancel_flags
        .keys()
        .copied()
        .filter(|&cid| !clip_exists(cid))
        .collect();
    for cid in orphan_enh_flags {
        if let Some(flag) = ui_state.enhance_quality_cancel_flags.remove(&cid) {
            flag.store(true, Ordering::Relaxed);
            changed = true;
        }
    }
    let before = ui_state.enhance_quality_progress.len();
    ui_state.enhance_quality_progress.retain(|&cid, _| clip_exists(cid));
    changed |= ui_state.enhance_quality_progress.len() != before;
    let before = ui_state.enhance_quality_queued_clips.len();
    ui_state.enhance_quality_queued_clips.retain(|&cid| clip_exists(cid));
    changed |= ui_state.enhance_quality_queued_clips.len() != before;
    let before = ui_state.enhance_quality_in_flight.len();
    ui_state.enhance_quality_in_flight.retain(|&(cid, _)| clip_exists(cid));
    changed |= ui_state.enhance_quality_in_flight.len() != before;
    ui_state.enhance_quality_failed.retain(|&cid, _| clip_exists(cid));

    // 3. Auto removal
    let orphan_rmbg_flags: Vec<u64> = ui_state
        .auto_removal_cancel_flags
        .keys()
        .copied()
        .filter(|&cid| !clip_exists(cid))
        .collect();
    for cid in orphan_rmbg_flags {
        if let Some(flag) = ui_state.auto_removal_cancel_flags.remove(&cid) {
            flag.store(true, Ordering::Relaxed);
            changed = true;
        }
    }
    let before = ui_state.auto_removal_progress.len();
    ui_state.auto_removal_progress.retain(|&cid, _| clip_exists(cid));
    changed |= ui_state.auto_removal_progress.len() != before;
    ui_state.auto_removal_progress_exact.retain(|&cid, _| clip_exists(cid));
    let before = ui_state.auto_removal_in_flight.len();
    ui_state.auto_removal_in_flight.retain(|&(cid, _)| clip_exists(cid));
    changed |= ui_state.auto_removal_in_flight.len() != before;

    // 4. Custom removal
    let orphan_crmbg_flags: Vec<u64> = ui_state
        .custom_removal_cancel_flags
        .keys()
        .copied()
        .filter(|&cid| !clip_exists(cid))
        .collect();
    for cid in orphan_crmbg_flags {
        if let Some(flag) = ui_state.custom_removal_cancel_flags.remove(&cid) {
            flag.store(true, Ordering::Relaxed);
            changed = true;
        }
    }
    let before = ui_state.custom_removal_progress.len();
    ui_state.custom_removal_progress.retain(|&cid, _| clip_exists(cid));
    changed |= ui_state.custom_removal_progress.len() != before;
    let before = ui_state.custom_removal_in_flight.len();
    ui_state.custom_removal_in_flight.retain(|&(cid, _)| clip_exists(cid));
    changed |= ui_state.custom_removal_in_flight.len() != before;

    // 5. Combined heavy VideoFx
    let orphan_vfx_flags: Vec<u64> = ui_state
        .video_fx_cancel_flags
        .keys()
        .copied()
        .filter(|&cid| !clip_exists(cid))
        .collect();
    for cid in orphan_vfx_flags {
        if let Some(flag) = ui_state.video_fx_cancel_flags.remove(&cid) {
            flag.store(true, Ordering::Relaxed);
            changed = true;
        }
    }
    let before = ui_state.video_fx_progress.len();
    ui_state.video_fx_progress.retain(|&cid, _| clip_exists(cid));
    changed |= ui_state.video_fx_progress.len() != before;
    let before = ui_state.video_fx_in_flight.len();
    ui_state.video_fx_in_flight.retain(|&(cid, _)| clip_exists(cid));
    changed |= ui_state.video_fx_in_flight.len() != before;
    ui_state.video_fx_failed.retain(|&cid, _| clip_exists(cid));

    // 6. Audio background workers (`Enhance voice`, `Isolate voice`, `Audio translator`, `Normalize loudness`)
    let orphan_ev: Vec<u64> = ui_state
        .enhance_voice_in_flight
        .keys()
        .copied()
        .filter(|&cid| !clip_exists(cid))
        .collect();
    for cid in orphan_ev {
        if let Some((_, flag)) = ui_state.enhance_voice_in_flight.remove(&cid) {
            flag.store(true, Ordering::Relaxed);
            changed = true;
        }
    }
    let before = ui_state.enhance_voice_progress.len();
    ui_state.enhance_voice_progress.retain(|&cid, _| clip_exists(cid));
    changed |= ui_state.enhance_voice_progress.len() != before;

    let orphan_iso: Vec<u64> = ui_state
        .isolate_voice_in_flight
        .keys()
        .copied()
        .filter(|&cid| !clip_exists(cid))
        .collect();
    for cid in orphan_iso {
        if let Some((_, flag)) = ui_state.isolate_voice_in_flight.remove(&cid) {
            flag.store(true, Ordering::Relaxed);
            changed = true;
        }
    }
    let before = ui_state.isolate_voice_progress.len();
    ui_state.isolate_voice_progress.retain(|&cid, _| clip_exists(cid));
    changed |= ui_state.isolate_voice_progress.len() != before;

    let orphan_at: Vec<u64> = ui_state
        .audio_translator_in_flight
        .keys()
        .copied()
        .filter(|&cid| !clip_exists(cid))
        .collect();
    for cid in orphan_at {
        if let Some((_, flag)) = ui_state.audio_translator_in_flight.remove(&cid) {
            flag.store(true, Ordering::Relaxed);
            changed = true;
        }
    }
    let before = ui_state.audio_translator_progress.len();
    ui_state.audio_translator_progress.retain(|&cid, _| clip_exists(cid));
    changed |= ui_state.audio_translator_progress.len() != before;

    let orphan_nl: Vec<u64> = ui_state
        .normalize_loudness_in_flight
        .keys()
        .copied()
        .filter(|&cid| !clip_exists(cid))
        .collect();
    for cid in orphan_nl {
        if let Some((_, flag)) = ui_state.normalize_loudness_in_flight.remove(&cid) {
            flag.store(true, Ordering::Relaxed);
            changed = true;
        }
    }
    let before = ui_state.normalize_loudness_progress.len();
    ui_state.normalize_loudness_progress.retain(|&cid, _| clip_exists(cid));
    changed |= ui_state.normalize_loudness_progress.len() != before;

    // 7. TaskCenter finished banner, selected group, and popup visibility
    if let Some(done_cid) = ui_state.task_center_last_finished_clip_id
        && !clip_exists(done_cid)
    {
        ui_state.task_center_last_finished = None;
        ui_state.task_center_last_finished_clip_id = None;
        changed = true;
    }
    if let Some(sel_cid) = ui_state.task_center_selected_group
        && !clip_exists(sel_cid)
    {
        ui_state.task_center_selected_group = None;
        changed = true;
    }
    if changed {
        ui_state.timeline_clip_fx_sigs.retain(|&cid, _| clip_exists(cid));
        ui_state.timeline_clip_rmbg_sigs.retain(|&cid, _| clip_exists(cid));
        ui_state
            .auto_removal_photo_textures
            .retain(|&(cid, _), _| clip_exists(cid));
        ui_state
            .auto_removal_photo_images
            .retain(|&(cid, _), _| clip_exists(cid));
        ui_state.timeline_clip_still_keys.retain(|&cid, _| clip_exists(cid));
        ui_state.timeline_clip_fast_scrub_keys.retain(|&cid, _| clip_exists(cid));
        let any_tc_left = !ui_state.stabilize_progress_pct.is_empty()
            || !ui_state.enhance_quality_progress.is_empty()
            || !ui_state.auto_removal_progress.is_empty()
            || !ui_state.custom_removal_progress.is_empty()
            || !ui_state.video_fx_progress.is_empty()
            || !ui_state.enhance_voice_progress.is_empty()
            || !ui_state.isolate_voice_progress.is_empty()
            || !ui_state.audio_translator_progress.is_empty()
            || ui_state.task_center_last_finished.is_some();
        if !any_tc_left {
            ui_state.task_center_popup_open = false;
            ui_state.task_center_selected_group = None;
        }
    }
    changed
}

/// Polls completed `Video > Basic` background jobs on the UI thread.
pub(super) fn poll_video_basic_async(
    ui: &egui::Ui,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
) {
    ensure_relight_presets_loaded(ui_state);
    prune_orphaned_clip_tasks(state, ui_state);
    let mut events = Vec::new();
    if let Some(ref rx) = ui_state.video_fx_async_rx {
        while let Ok(ev) = rx.try_recv() {
            events.push(ev);
        }
    }
    if events.is_empty() {
        return;
    }
    let now = ui.input(|i| i.time);
    for ev in events {
        match ev {
            VideoFxAsyncEvent::ProcessedClipProgress {
                clip_id,
                label,
                pct,
            } => {
                let clip_alive = state.timeline_clips.iter().any(|c| c.id == clip_id);
                let active = ui_state
                    .video_fx_cancel_flags
                    .get(&clip_id)
                    .is_some_and(|f| !f.load(Ordering::Relaxed));
                if clip_alive && active {
                    ui_state.video_fx_progress.insert(clip_id, (label, pct));
                }
            }
            VideoFxAsyncEvent::ProcessedClipReady {
                clip_id,
                sig,
                path,
                label,
                is_photo,
            } => {
                let was_active = ui_state.video_fx_in_flight.remove(&(clip_id, sig));
                let clip_alive = state.timeline_clips.iter().any(|c| c.id == clip_id);
                ui_state.video_fx_progress.remove(&clip_id);
                ui_state.video_fx_cancel_flags.remove(&clip_id);
                ui_state.video_fx_failed.remove(&clip_id);
                if was_active && clip_alive {
                    ui_state.video_fx_cache.insert((clip_id, sig), path.clone());
                    if is_photo {
                        load_processed_photo_texture(ui.ctx(), ui_state, clip_id, sig, &path);
                    }
                    ui_state.timeline_clip_still_keys.remove(&clip_id);
                    ui_state.timeline_clip_fast_scrub_keys.remove(&clip_id);
                    ui_state.timeline_still_key = None;
                    ui_state.timeline_seek_dirty = true;
                    if state.is_playing {
                        start_timeline_playback_engine(state, ui_state, ui.ctx());
                    }
                    ui_state.task_center_last_finished = Some((label.clone(), now));
                    ui_state.task_center_last_finished_clip_id = Some(clip_id);
                    ui_state.show_toast(format!("{label} applied"), now);
                }
            }
            VideoFxAsyncEvent::ProcessedClipFailed {
                clip_id,
                sig,
                message,
            } => {
                let was_active = ui_state.video_fx_in_flight.remove(&(clip_id, sig));
                let clip_alive = state.timeline_clips.iter().any(|c| c.id == clip_id);
                ui_state.video_fx_progress.remove(&clip_id);
                ui_state.video_fx_cancel_flags.remove(&clip_id);
                if was_active && clip_alive && !message.is_empty() {
                    ui_state.video_fx_failed.insert(clip_id, sig);
                    ui_state.show_toast(message, now);
                }
            }
            VideoFxAsyncEvent::StabilizeProgress { clip_id, pct } => {
                let clip_alive = state.timeline_clips.iter().any(|c| c.id == clip_id);
                let active = ui_state
                    .stabilize_cancel_flags
                    .get(&clip_id)
                    .is_some_and(|f| !f.load(Ordering::Relaxed));
                if clip_alive && active {
                    ui_state.stabilize_queued_clips.remove(&clip_id);
                    ui_state.stabilize_progress_pct.insert(clip_id, pct);
                }
            }
            VideoFxAsyncEvent::StabilizeTrajectoryReady {
                clip_id,
                motion_sig,
                trajectory,
            } => {
                let was_in_flight = ui_state.stabilize_in_flight.remove(&motion_sig);
                let was_active = was_in_flight
                    || ui_state.stabilize_progress_pct.contains_key(&clip_id)
                    || ui_state.stabilize_cancel_flags.contains_key(&clip_id);
                let clip_alive = state.timeline_clips.iter().any(|c| c.id == clip_id);
                ui_state.stabilize_queued_clips.remove(&clip_id);
                ui_state.stabilize_progress_pct.remove(&clip_id);
                ui_state.stabilize_cancel_flags.remove(&clip_id);
                ui_state.stabilize_trajectories.insert(motion_sig, trajectory);
                if was_active && clip_alive {
                    ui_state.task_center_last_finished = Some(("Stabilize".to_owned(), now));
                    ui_state.task_center_last_finished_clip_id = Some(clip_id);
                    ui_state.timeline_clip_still_keys.remove(&clip_id);
                    ui_state.timeline_clip_fast_scrub_keys.remove(&clip_id);
                    ui_state.timeline_still_key = None;
                    ui_state.timeline_seek_dirty = true;
                    dequeue_pending_clip_visual_tasks(clip_id, state, ui_state, ui.ctx(), now);
                    if state.is_playing {
                        start_timeline_playback_engine(state, ui_state, ui.ctx());
                    }
                }
            }
            VideoFxAsyncEvent::StabilizeFailed {
                clip_id,
                motion_sig,
                message,
            } => {
                let was_in_flight = ui_state.stabilize_in_flight.remove(&motion_sig);
                let was_active = was_in_flight || ui_state.stabilize_progress_pct.contains_key(&clip_id);
                let clip_alive = state.timeline_clips.iter().any(|c| c.id == clip_id);
                ui_state.stabilize_queued_clips.remove(&clip_id);
                ui_state.stabilize_progress_pct.remove(&clip_id);
                ui_state.stabilize_cancel_flags.remove(&clip_id);
                if clip_alive {
                    dequeue_pending_clip_visual_tasks(clip_id, state, ui_state, ui.ctx(), now);
                    if was_active && !message.is_empty() {
                        ui_state.show_timeline_toast(message, now);
                    }
                }
            }
            VideoFxAsyncEvent::EnhanceQualityPhaseChanged {
                clip_id,
                eq_sig,
                phase,
            } => {
                let clip_alive = state.timeline_clips.iter().any(|c| c.id == clip_id);
                let cancelled = ui_state
                    .enhance_quality_cancel_flags
                    .get(&clip_id)
                    .is_some_and(|f| f.load(Ordering::Relaxed));
                if clip_alive
                    && !cancelled
                    && ui_state.enhance_quality_in_flight.contains(&(clip_id, eq_sig))
                {
                    ui_state.enhance_quality_queued_clips.remove(&clip_id);
                    ui_state.enhance_quality_progress.insert(clip_id, phase);
                }
            }
            VideoFxAsyncEvent::EnhanceQualityReady {
                clip_id,
                eq_sig,
                fx_sig,
                path,
                is_photo,
            } => {
                let was_active = ui_state.enhance_quality_in_flight.remove(&(clip_id, eq_sig));
                let clip_alive = state.timeline_clips.iter().any(|c| c.id == clip_id);
                ui_state.enhance_quality_cache.insert(eq_sig, path.clone());
                let clip_stabilize_on = state
                    .timeline_clips
                    .iter()
                    .find(|c| c.id == clip_id)
                    .is_some_and(|c| c.quick_tools.stabilize);
                if clip_alive
                    && let Some(sig) = fx_sig
                    && (!clip_stabilize_on || is_photo)
                {
                    ui_state.video_fx_cache.insert((clip_id, sig), path.clone());
                    if is_photo {
                        load_processed_photo_texture(ui.ctx(), ui_state, clip_id, sig, &path);
                    }
                }
                if was_active && clip_alive {
                    ui_state.enhance_quality_queued_clips.remove(&clip_id);
                    ui_state.enhance_quality_progress.remove(&clip_id);
                    ui_state.enhance_quality_cancel_flags.remove(&clip_id);
                    ui_state.enhance_quality_failed.remove(&clip_id);
                    ui_state.task_center_last_finished =
                        Some((ENHANCE_QUALITY_TASK_LABEL.to_owned(), now));
                    ui_state.task_center_last_finished_clip_id = Some(clip_id);
                    ui_state.show_timeline_toast(ENHANCE_QUALITY_APPLIED_TOAST, now);
                    ui_state.timeline_clip_still_keys.remove(&clip_id);
                    ui_state.timeline_clip_fast_scrub_keys.remove(&clip_id);
                    ui_state.timeline_still_key = None;
                    ui_state.timeline_seek_dirty = true;
                    dequeue_pending_clip_visual_tasks(clip_id, state, ui_state, ui.ctx(), now);
                    if state.is_playing {
                        start_timeline_playback_engine(state, ui_state, ui.ctx());
                    }
                }
            }
            VideoFxAsyncEvent::EnhanceQualityFailed {
                clip_id,
                eq_sig,
                message,
            } => {
                let was_active = ui_state.enhance_quality_in_flight.remove(&(clip_id, eq_sig));
                let clip_alive = state.timeline_clips.iter().any(|c| c.id == clip_id);
                if was_active {
                    ui_state.enhance_quality_queued_clips.remove(&clip_id);
                    ui_state.enhance_quality_progress.remove(&clip_id);
                    ui_state.enhance_quality_cancel_flags.remove(&clip_id);
                    if clip_alive {
                        dequeue_pending_clip_visual_tasks(clip_id, state, ui_state, ui.ctx(), now);
                        if !message.is_empty() {
                            ui_state.enhance_quality_failed.insert(clip_id, eq_sig);
                            ui_state.show_timeline_toast(message, now);
                        }
                    }
                }
            }
            VideoFxAsyncEvent::AutoRemovalPhaseChanged {
                clip_id,
                rmbg_sig,
                phase,
                exact_pct,
            } => {
                let clip_alive = state.timeline_clips.iter().any(|c| c.id == clip_id);
                let cancelled = ui_state
                    .auto_removal_cancel_flags
                    .get(&clip_id)
                    .is_some_and(|f| f.load(Ordering::Relaxed));
                if clip_alive
                    && !cancelled
                    && ui_state.auto_removal_in_flight.contains(&(clip_id, rmbg_sig))
                {
                    ui_state.auto_removal_progress.insert(clip_id, phase);
                    ui_state
                        .auto_removal_progress_exact
                        .insert(clip_id, exact_pct);
                }
            }
            VideoFxAsyncEvent::AutoRemovalReady {
                clip_id,
                rmbg_sig,
                path,
                is_photo,
                photo_rgba,
            } => {
                let was_active = ui_state.auto_removal_in_flight.remove(&(clip_id, rmbg_sig));
                let clip_alive = state.timeline_clips.iter().any(|c| c.id == clip_id);
                ui_state.auto_removal_cache.insert(rmbg_sig, path.clone());
                ui_state.auto_removal_mask_cache.clear();
                ui_state.auto_removal_alpha_textures.remove(&clip_id);
                if clip_alive && is_photo {
                    if let Some((pw, ph, rgba)) = photo_rgba {
                        upload_auto_removal_photo_rgba(
                            ui.ctx(),
                            ui_state,
                            clip_id,
                            rmbg_sig,
                            pw,
                            ph,
                            &rgba,
                        );
                    } else {
                        load_auto_removal_photo_texture(
                            ui.ctx(),
                            ui_state,
                            clip_id,
                            rmbg_sig,
                            &path,
                        );
                    }
                }
                if was_active && clip_alive {
                    ui_state.auto_removal_progress.remove(&clip_id);
                    ui_state.auto_removal_progress_exact.remove(&clip_id);
                    ui_state.auto_removal_cancel_flags.remove(&clip_id);
                    ui_state.task_center_last_finished =
                        Some((AUTO_REMOVAL_TASK_LABEL.to_owned(), now));
                    ui_state.task_center_last_finished_clip_id = Some(clip_id);
                    ui_state.show_timeline_toast(AUTO_REMOVAL_COMPLETED_TOAST, now);
                    ui_state.timeline_clip_still_keys.remove(&clip_id);
                    ui_state.timeline_clip_fast_scrub_keys.remove(&clip_id);
                    ui_state.timeline_still_key = None;
                    ui_state.timeline_seek_dirty = true;
                    if state.is_playing {
                        start_timeline_playback_engine(state, ui_state, ui.ctx());
                    }
                }
            }
            VideoFxAsyncEvent::AutoRemovalFailed {
                clip_id,
                rmbg_sig,
                message,
            } => {
                let was_active = ui_state.auto_removal_in_flight.remove(&(clip_id, rmbg_sig));
                let clip_alive = state.timeline_clips.iter().any(|c| c.id == clip_id);
                if was_active {
                    ui_state.auto_removal_progress.remove(&clip_id);
                    ui_state.auto_removal_progress_exact.remove(&clip_id);
                    ui_state.auto_removal_cancel_flags.remove(&clip_id);
                    if clip_alive && !message.is_empty() {
                        ui_state.show_timeline_toast(message, now);
                    }
                }
            }
            VideoFxAsyncEvent::CustomRemovalPhaseChanged {
                clip_id,
                mask_sig,
                phase,
            } => {
                let clip_alive = state.timeline_clips.iter().any(|c| c.id == clip_id);
                let cancelled = ui_state
                    .custom_removal_cancel_flags
                    .get(&clip_id)
                    .is_some_and(|f| f.load(Ordering::Relaxed));
                if clip_alive
                    && !cancelled
                    && ui_state
                        .custom_removal_in_flight
                        .contains(&(clip_id, mask_sig))
                {
                    ui_state.custom_removal_progress.insert(clip_id, phase);
                }
            }
            VideoFxAsyncEvent::CustomRemovalReady {
                clip_id,
                mask_sig,
                output,
            } => {
                let was_active = ui_state
                    .custom_removal_in_flight
                    .remove(&(clip_id, mask_sig));
                let clip_alive = state.timeline_clips.iter().any(|c| c.id == clip_id);
                match output {
                    super::custom_removal_engine::CustomRemovalJobOutput::VideoMask {
                        meta,
                        gray_path,
                    } => {
                        ui_state
                            .custom_removal_video_masks
                            .insert(mask_sig, (meta, gray_path));
                    }
                    super::custom_removal_engine::CustomRemovalJobOutput::PhotoRgba { png_path } => {
                        ui_state
                            .custom_removal_photo_paths
                            .insert(mask_sig, png_path.clone());
                        if clip_alive {
                            load_custom_removal_photo_texture(
                                ui.ctx(),
                                ui_state,
                                clip_id,
                                mask_sig,
                                &png_path,
                            );
                        }
                    }
                }
                ui_state.custom_removal_alpha_textures.remove(&clip_id);
                if was_active && clip_alive {
                    ui_state.custom_removal_progress.remove(&clip_id);
                    ui_state.custom_removal_cancel_flags.remove(&clip_id);
                    if let Some(c) = state.timeline_clips.iter_mut().find(|c| c.id == clip_id) {
                        c.meta.basic_fx.custom_removal_applied = true;
                    }
                    ui_state.task_center_last_finished =
                        Some((CUSTOM_REMOVAL_TASK_LABEL.to_owned(), now));
                    ui_state.task_center_last_finished_clip_id = Some(clip_id);
                    ui_state.show_timeline_toast(CUSTOM_REMOVAL_COMPLETED_TOAST, now);
                }
            }
            VideoFxAsyncEvent::CustomRemovalFailed {
                clip_id,
                mask_sig,
                message,
            } => {
                let was_active = ui_state
                    .custom_removal_in_flight
                    .remove(&(clip_id, mask_sig));
                let clip_alive = state.timeline_clips.iter().any(|c| c.id == clip_id);
                if was_active {
                    ui_state.custom_removal_progress.remove(&clip_id);
                    ui_state.custom_removal_cancel_flags.remove(&clip_id);
                    if clip_alive && !message.is_empty() {
                        ui_state.show_timeline_toast(message, now);
                    }
                }
            }
            VideoFxAsyncEvent::AutoReframeDone {
                clip_id,
                scale_pct,
                keyframes,
                target_ratio_label,
            } => {
                ui_state.video_fx_progress.remove(&clip_id);
                let kf_count = keyframes.len();
                if state.apply_auto_reframe_result(
                    clip_id,
                    scale_pct,
                    keyframes,
                    target_ratio_label.as_deref(),
                ) {
                    if target_ratio_label.is_some() {
                        state.details.resolution = "Adapted".to_owned();
                    }
                    ui_state.timeline_still_key = None;
                    ui_state.timeline_seek_dirty = true;
                    ui_state.show_toast(
                        format!("Auto reframe applied ({kf_count} tracking keyframes)"),
                        now,
                    );
                }
            }
            VideoFxAsyncEvent::CameraTrackingDone {
                clip_id,
                scale_pct,
                keyframes,
            } => {
                ui_state.video_fx_progress.remove(&clip_id);
                let kf_count = keyframes.len();
                if state.apply_camera_tracking_result(clip_id, scale_pct, keyframes) {
                    ui_state.timeline_still_key = None;
                    ui_state.timeline_seek_dirty = true;
                    ui_state.show_toast(
                        format!("Camera tracking applied ({kf_count} keyframes)"),
                        now,
                    );
                }
            }
            VideoFxAsyncEvent::LipSyncAudioReady {
                clip_id,
                asset,
                keep_bg_sound,
            } => match asset {
                Ok(probed) => {
                    let anchor_start = state
                        .timeline_clips
                        .iter()
                        .find(|c| c.id == clip_id)
                        .map_or(state.timeline_playhead_secs, |c| c.start_secs);
                    let (media_id, _) = state.upsert_imported_media(
                        probed.path,
                        probed.file_name,
                        probed.kind,
                        probed.duration_secs,
                        probed.width,
                        probed.height,
                        probed.fps,
                        media_import::local_time_hms(),
                    );
                    state.timeline_undo_stack.push(state.timeline_clips.clone());
                    state.timeline_redo_stack.clear();
                    if !keep_bg_sound
                        && let Some(c) = state.timeline_clips.iter_mut().find(|c| c.id == clip_id)
                    {
                        c.volume_db = VOLUME_DB_MIN;
                    }
                    let _ = state.add_media_to_timeline_on_track(
                        media_id,
                        0.0,
                        1.0,
                        audio_track_index(0),
                        anchor_start,
                        false,
                        media_import::local_time_hms(),
                    );
                    sync_track_live_audio(state, ui_state);
                    ui_state.show_toast(
                        "Lip sync voiceover placed on Audio Track (neural video mouth re-animation requires cloud AI)",
                        now,
                    );
                }
                Err(msg) => {
                    ui_state.show_toast(msg, now);
                }
            },
            VideoFxAsyncEvent::CanvasBrandImagePicked { clip_id, path } => {
                let path_str = path.to_string_lossy().replace('\\', "/");
                let prev_sel = state.selected_timeline_clip_id;
                state.selected_timeline_clip_id = Some(clip_id);
                let _ = state.mutate_selected_basic_fx(true, |fx| {
                    fx.canvas_enabled = true;
                    fx.canvas_mode_idx = 4; // Brand backgrounds
                    fx.canvas_brand_image_path = Some(path_str.clone());
                });
                state.selected_timeline_clip_id = prev_sel;
                ui_state.show_toast("Canvas brand image applied", now);
            }
        }
    }
}

/// Synchronizes `Enhance quality` and combined `VideoFx` (e.g. `Optical flow`) background workers
/// across all timeline clips after `Project > Global edits > Make video clearer` is applied,
/// retried, or removed (`FunctionAssistantEnhanceQualityViewModel`).
pub(super) fn sync_global_quality_workers(
    state: &EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    ctx: &egui::Context,
    now: f64,
    is_apply_or_retry: bool,
) {
    if is_apply_or_retry {
        ui_state.enhance_quality_failed.clear();
        ui_state.video_fx_failed.clear();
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
            let Some(asset) = state.media_by_id(clip.media_id).cloned() else {
                continue;
            };
            let is_photo = asset.kind == MediaAssetKind::Photo;
            if is_enhance_quality_only_clip(clip, is_photo) {
                let eq_sig = clip.enhance_quality_signature(&asset.path);
                if !ui_state.enhance_quality_in_flight.contains(&(clip.id, eq_sig)) {
                    trigger_enhance_quality_for_clip(clip, &asset, ui_state, ctx, now);
                }
            } else {
                trigger_video_fx_processing_for_clip(clip, &asset, ui_state, ctx);
            }
            ui_state.timeline_clip_still_keys.remove(&clip.id);
            ui_state.timeline_clip_fast_scrub_keys.remove(&clip.id);
        }
    } else {
        ui_state.enhance_quality_failed.clear();
        ui_state.video_fx_failed.clear();
        for clip in &state.timeline_clips {
            let cid = clip.id;
            if !clip.quick_tools.enhance_quality {
                if let Some(flag) = ui_state.enhance_quality_cancel_flags.remove(&cid) {
                    flag.store(true, Ordering::Relaxed);
                }
                ui_state.enhance_quality_queued_clips.remove(&cid);
                ui_state.enhance_quality_progress.remove(&cid);
                ui_state
                    .enhance_quality_in_flight
                    .retain(|(c, _)| *c != cid);
                dequeue_pending_clip_visual_tasks(cid, state, ui_state, ctx, now);
            }
            let Some(asset) = state.media_by_id(clip.media_id).cloned() else {
                continue;
            };
            let is_photo = asset.kind == MediaAssetKind::Photo;
            if !has_other_combined_video_fx(clip, is_photo) {
                if let Some(flag) = ui_state.video_fx_cancel_flags.remove(&cid) {
                    flag.store(true, Ordering::Relaxed);
                }
                ui_state.video_fx_progress.remove(&cid);
                ui_state.video_fx_in_flight.retain(|(c, _)| *c != cid);
            }
            ui_state.timeline_clip_still_keys.remove(&cid);
            ui_state.timeline_clip_fast_scrub_keys.remove(&cid);
        }
    }
    ui_state.timeline_still_key = None;
    ui_state.timeline_seek_dirty = true;
    if state.is_playing {
        start_timeline_playback_engine(state, ui_state, ctx);
    }
}
