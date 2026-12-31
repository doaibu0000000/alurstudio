//! High-throughput multi-core neural `Video > Remove BG > Auto removal` engine powered by
//! **Robust Video Matting (`rvm_mobilenetv3_fp32.onnx`)** over zero-copy dynamic Win32 ONNX
//! Runtime (`onnx_rvm.rs`), matching CapCut `10.1.0.4336`'s `360×640` GRU matting architecture
//! with reusable `.gray` alpha mask caching and crisp original-RGB compositing.
//!
//! - Videos:
//!   1. Reuses `%LOCALAPPDATA%\AlurStudio\User Data\Cache\Matting\rmask_<base_sig>.gray` when
//!      present so `Feather`/`Expand`/`Stroke` tweaks re-composite in ~3s with zero inference.
//!   2. Otherwise streams a single sequential `ffmpeg` neural decode (`360×640` CapCut scale)
//!      into bounded overlapping chunks across parallel `RvmOnnxSession` workers (`pha`-only,
//!      zero-copy `OrtValue` GRU ping-pong, scene-cut & dark-scene drift GRU refresh, and
//!      motion-adaptive color-affinity edge-snap interpolation), while pipelining crisp
//!      original-RGB compositing + fast `libx264 -preset ultrafast` + lossless `-c:a copy` muxing
//!      into `rmbg_<sig>.mp4`.
//! - Photos: runs persistent `BiRefNet_lite` (`birefnet_lite_fp16.onnx`, `1024×1024`, MIT)
//!   over DirectML GPU (with multi-threaded CPU + `u2netp`/RVM/border-saliency offline fallbacks),
//!   persists a reusable `1024×1024` `.gray` alpha mask (`rmask_p3_<base_sig>.gray`) for instant
//!   `Stroke`/`Feather`/`Expand` re-compositing, writes lossless RGBA `.png` (`rmbg_p3_<sig>.png`)
//!   in pure Rust, and returns the RGBA buffer directly in RAM for zero-redecode GPU upload.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::Duration;

use ::timeline::{
    AUTO_REMOVAL_OUTPUT_MAX_LONG_EDGE, AutoRemovalPhase, AutoRemovalStrokeStyle,
    MatteCompositeScratch, PHOTO_BIREFNET_INPUT_SIZE, PHOTO_SALIENCY_INPUT_SIZE, TimelineClip,
    clean_birefnet_logit_alpha_u8, clean_saliency_alpha_u8, composite_matte_frame,
    composite_matte_frame_u8_upsampled, compute_auto_removal_neural_dims,
    compute_auto_removal_neural_ds_ratio, compute_auto_removal_process_dims,
    compute_fallback_foreground_matte, compute_frame_mad, compute_frame_mean_luma,
    downscale_rgb24_bilinear, interpolate_alpha_color_affinity, map_auto_removal_progress,
    map_auto_removal_progress_tenths, stroke_preset_color_rgb,
};
use media::{hidden_command, hidden_ffmpeg, probe_with_ffprobe};

use super::onnx_rvm::{
    OrtGenericSession, RvmOnnxSession, ensure_birefnet_lite_runtime_ready,
    ensure_rvm_runtime_ready, is_birefnet_lite_runtime_installed, is_rvm_runtime_installed,
    is_u2netp_runtime_installed, rvm_onnx_dll_path, u2netp_model_path,
};

/// Result of a completed Auto removal job; for Photos, carries the already-composited RGBA
/// buffer in memory so the UI thread uploads the GPU texture immediately without re-decoding PNG.
#[derive(Debug)]
pub struct AutoRemovalJobOutcome {
    pub path: PathBuf,
    pub photo_rgba: Option<(u32, u32, Vec<u8>)>,
}

/// Request configuration for running Auto removal on a single source video or photo.
#[derive(Debug, Clone)]
pub struct AutoRemovalJobSpec {
    pub source_path: PathBuf,
    pub output_path: PathBuf,
    pub is_photo: bool,
    pub src_width: u32,
    pub src_height: u32,
    pub src_fps: f32,
    pub duration_secs: f64,
    pub feather: u8,
    pub expand: i8,
    pub stroke: AutoRemovalStrokeStyle,
    pub max_long_edge: u32,
}

/// Metadata sidecar describing a cached raw 8-bit grayscale alpha mask stream
/// (`rmask_<base_sig>.gray`, byte-offset 0 = frame 0 for direct `O(1)` seek and native FFmpeg
/// `-f rawvideo -pix_fmt gray` consumption).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoRemovalMaskMeta {
    pub mask_w: u32,
    pub mask_h: u32,
    pub frame_count: usize,
    pub fps: f32,
    pub src_len: u64,
}

/// Resolves the active project's isolated `Matting` cache folder
/// (`%LOCALAPPDATA%\AlurStudio\User Data\Cache\Projects\<draft_id>\Matting`).
#[must_use]
pub fn auto_removal_cache_dir() -> PathBuf {
    super::project_cache_subdir("Matting")
}

/// Resolves the content-addressed cache path `rmbg_<sig>.mp4` (Video) or `rmbg_p3_<sig>.png`
/// (Photo using `BiRefNet_lite` 1024×1024 high-resolution matting for 1:1 CapCut `10.1` parity).
#[must_use]
pub fn auto_removal_cache_path(sig: u64, is_photo: bool) -> PathBuf {
    if is_photo {
        auto_removal_cache_dir().join(format!("rmbg_p3_{sig:016x}.png"))
    } else {
        auto_removal_cache_dir().join(format!("rmbg_{sig:016x}.mp4"))
    }
}

/// Resolves the source-keyed raw grayscale mask stream and metadata paths
/// (`rmask_<base_sig>.gray` and `rmask_<base_sig>.meta`).
#[must_use]
pub fn auto_removal_mask_paths(base_sig: u64) -> (PathBuf, PathBuf) {
    let dir = auto_removal_cache_dir();
    (
        dir.join(format!("rmask_{base_sig:016x}.gray")),
        dir.join(format!("rmask_{base_sig:016x}.meta")),
    )
}

/// Resolves the source-keyed reusable Photo `1024×1024` mask paths (`rmask_p3_<base_sig>.gray` + `.meta`).
#[must_use]
pub fn auto_removal_photo_mask_paths(base_sig: u64) -> (PathBuf, PathBuf) {
    let dir = auto_removal_cache_dir();
    (
        dir.join(format!("rmask_p3_{base_sig:016x}.gray")),
        dir.join(format!("rmask_p3_{base_sig:016x}.meta")),
    )
}

/// Validates and loads the reusable source-keyed `1024×1024` Photo `BiRefNet_lite` alpha mask
/// cache so `Stroke`, `Feather`, and `Expand` tweaks re-composite in milliseconds without ONNX.
#[must_use]
pub fn load_valid_photo_auto_removal_mask(source_path: &Path) -> Option<(u32, u32, Vec<u8>)> {
    let src_len = std::fs::metadata(source_path).ok()?.len();
    let base_sig = TimelineClip::auto_removal_base_signature(&source_path.to_string_lossy());
    let (gray_path, meta_path) = auto_removal_photo_mask_paths(base_sig);
    let raw_meta = std::fs::read_to_string(&meta_path).ok()?;
    let mut version = 0u32;
    let mut mask_w = 0u32;
    let mut mask_h = 0u32;
    let mut cached_src_len = 0u64;
    for line in raw_meta.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        match k.trim() {
            "version" => version = v.trim().parse().unwrap_or(0),
            "mask_w" => mask_w = v.trim().parse().unwrap_or(0),
            "mask_h" => mask_h = v.trim().parse().unwrap_or(0),
            "src_len" => cached_src_len = v.trim().parse().unwrap_or(0),
            _ => {}
        }
    }
    if version != 4 || mask_w < 16 || mask_h < 16 || cached_src_len != src_len {
        return None;
    }
    let expected = (mask_w as usize).checked_mul(mask_h as usize)?;
    let bytes = std::fs::read(&gray_path).ok()?;
    if bytes.len() != expected || expected == 0 {
        return None;
    }
    Some((mask_w, mask_h, bytes))
}

fn save_photo_auto_removal_mask(source_path: &Path, mask_w: u32, mask_h: u32, mask: &[u8]) {
    let Ok(src_len) = std::fs::metadata(source_path).map(|m| m.len()) else {
        return;
    };
    let base_sig = TimelineClip::auto_removal_base_signature(&source_path.to_string_lossy());
    let (gray_path, meta_path) = auto_removal_photo_mask_paths(base_sig);
    if let Some(parent) = gray_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp_gray = gray_path.with_extension("gray.tmp");
    if std::fs::write(&tmp_gray, mask).is_ok() {
        if gray_path.exists() {
            let _ = std::fs::remove_file(&gray_path);
        }
        if std::fs::rename(&tmp_gray, &gray_path).is_ok() {
            let tmp_meta = meta_path.with_extension("meta.tmp");
            let meta_str = format!(
                "version=4\nmask_w={mask_w}\nmask_h={mask_h}\nsrc_len={src_len}\n"
            );
            if std::fs::write(&tmp_meta, meta_str).is_ok() {
                if meta_path.exists() {
                    let _ = std::fs::remove_file(&meta_path);
                }
                let _ = std::fs::rename(&tmp_meta, &meta_path);
            }
        } else {
            let _ = std::fs::remove_file(&tmp_gray);
        }
    }
}

/// Returns `true` if the cached matted file already exists and is non-empty.
#[must_use]
pub fn has_valid_auto_removal_cache(path: &Path) -> bool {
    path.is_file() && std::fs::metadata(path).is_ok_and(|m| m.len() > 256)
}

/// Validates and loads the reusable source-keyed `.gray` alpha mask cache for `source_path`.
#[must_use]
pub fn load_valid_auto_removal_mask(source_path: &Path) -> Option<(AutoRemovalMaskMeta, PathBuf)> {
    let src_len = std::fs::metadata(source_path).ok()?.len();
    let base_sig = TimelineClip::auto_removal_base_signature(&source_path.to_string_lossy());
    let (gray_path, meta_path) = auto_removal_mask_paths(base_sig);
    let raw_meta = std::fs::read_to_string(&meta_path).ok()?;
    let mut version = 0u32;
    let mut mask_w = 0u32;
    let mut mask_h = 0u32;
    let mut frame_count = 0usize;
    let mut fps = 0.0_f32;
    let mut cached_src_len = 0u64;
    for line in raw_meta.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        match k.trim() {
            "version" => version = v.trim().parse().unwrap_or(0),
            "mask_w" => mask_w = v.trim().parse().unwrap_or(0),
            "mask_h" => mask_h = v.trim().parse().unwrap_or(0),
            "frame_count" => frame_count = v.trim().parse().unwrap_or(0),
            "fps" => fps = v.trim().parse().unwrap_or(0.0),
            "src_len" => cached_src_len = v.trim().parse().unwrap_or(0),
            _ => {}
        }
    }
    if version != 2
        || mask_w < 16
        || mask_h < 16
        || frame_count == 0
        || fps <= 0.1
        || cached_src_len != src_len
    {
        return None;
    }
    let expected_bytes = (mask_w as u64)
        .checked_mul(mask_h as u64)?
        .checked_mul(frame_count as u64)?;
    let actual_bytes = std::fs::metadata(&gray_path).ok()?.len();
    if actual_bytes < expected_bytes || expected_bytes == 0 {
        return None;
    }
    Some((
        AutoRemovalMaskMeta {
            mask_w,
            mask_h,
            frame_count,
            fps,
            src_len,
        },
        gray_path,
    ))
}

fn write_auto_removal_mask_meta(meta_path: &Path, meta: &AutoRemovalMaskMeta) -> std::io::Result<()> {
    let tmp = meta_path.with_extension("meta.tmp");
    let content = format!(
        "version=2\nmask_w={}\nmask_h={}\nframe_count={}\nfps={:.6}\nsrc_len={}\n",
        meta.mask_w, meta.mask_h, meta.frame_count, meta.fps, meta.src_len
    );
    std::fs::write(&tmp, content)?;
    if meta_path.exists() {
        let _ = std::fs::remove_file(meta_path);
    }
    std::fs::rename(&tmp, meta_path)
}

/// Random-access `O(1)` reader for a single `mask_w × mask_h` grayscale frame from `gray_path`.
pub fn read_auto_removal_mask_frame(
    meta: &AutoRemovalMaskMeta,
    gray_path: &Path,
    frame_idx: usize,
    out_buf: &mut Vec<u8>,
) -> bool {
    let frame_bytes = (meta.mask_w as usize).saturating_mul(meta.mask_h as usize);
    if frame_bytes == 0 || meta.frame_count == 0 {
        return false;
    }
    let clamped_idx = frame_idx.min(meta.frame_count - 1);
    let offset = (clamped_idx as u64).saturating_mul(frame_bytes as u64);
    let Ok(mut f) = File::open(gray_path) else {
        return false;
    };
    if f.seek(SeekFrom::Start(offset)).is_err() {
        return false;
    }
    out_buf.resize(frame_bytes, 0);
    f.read_exact(out_buf).is_ok()
}

/// Probes whether `source_path`'s primary audio stream can be stream-copied directly into MP4
/// (`-c:a copy`), avoiding costly AAC re-encoding during Auto removal video muxing.
fn can_stream_copy_audio_to_mp4(source_path: &Path) -> bool {
    let Ok(out) = hidden_command("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "a:0",
            "-show_entries",
            "stream=codec_name",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(source_path)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
    else {
        return false;
    };
    if !out.status.success() {
        return false;
    }
    let codec = String::from_utf8_lossy(&out.stdout).trim().to_ascii_lowercase();
    codec.is_empty() || matches!(codec.as_str(), "aac" | "mp3" | "alac" | "ac3" | "eac3" | "mp2")
}

/// Reads an exact buffer from `reader`, returning `Ok(false)` on clean EOF.
fn read_exact_or_eof<R: Read>(reader: &mut R, buf: &mut [u8]) -> std::io::Result<bool> {
    let mut filled = 0usize;
    while filled < buf.len() {
        match reader.read(&mut buf[filled..]) {
            Ok(0) => return Ok(false),
            Ok(n) => filled += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(true)
}

/// Runs neural Auto removal on `spec.source_path`, atomically writing `spec.output_path`.
///
/// Emits integer progress updates via `on_phase` (`AutoRemovalPhase::Queued` ->
/// `DownloadingModel(1..=10)` -> `Processing(1..=99)`) and honors immediate cancellation via
/// `cancel`. Falls back gracefully to deterministic border-saliency matting only if ONNX
/// Runtime / RVM model cannot be loaded (e.g. strictly offline first run).
pub fn execute_auto_removal_job<F>(
    spec: &AutoRemovalJobSpec,
    cancel: &AtomicBool,
    mut on_phase: F,
) -> Result<PathBuf, String>
where
    F: FnMut(AutoRemovalPhase),
{
    let mut last_phase: Option<AutoRemovalPhase> = None;
    execute_auto_removal_job_detailed(spec, cancel, |phase, _exact_pct| {
        if last_phase != Some(phase) {
            last_phase = Some(phase);
            on_phase(phase);
        }
    })
}

/// Runs neural Auto removal on `spec.source_path`, atomically writing `spec.output_path`, while
/// emitting both discrete `AutoRemovalPhase` and smooth 1-decimal percentage updates (`0.0..=99.9`)
/// matching CapCut `10.1.0.4336`'s `"Applying Auto cutout... 38.6%"` timeline pill and toolbar
/// circular progress indicator.
pub fn execute_auto_removal_job_detailed<F>(
    spec: &AutoRemovalJobSpec,
    cancel: &AtomicBool,
    on_progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(AutoRemovalPhase, f32),
{
    execute_auto_removal_job_detailed_with_photo(spec, cancel, on_progress).map(|o| o.path)
}

/// Same as `execute_auto_removal_job_detailed`, also returning the in-memory RGBA buffer for
/// Photos so the UI uploads the cutout texture directly with zero disk re-decode overhead.
pub fn execute_auto_removal_job_detailed_with_photo<F>(
    spec: &AutoRemovalJobSpec,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<AutoRemovalJobOutcome, String>
where
    F: FnMut(AutoRemovalPhase, f32),
{
    if cancel.load(Ordering::Relaxed) {
        return Err("canceled".to_owned());
    }
    if !spec.source_path.is_file() {
        return Err("Source media file not found".to_owned());
    }
    if let Some(parent) = spec.output_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create cache dir: {e}"))?;
    }

    on_progress(AutoRemovalPhase::Queued, 0.0);

    let (probed_dur, probed_w, probed_h, probed_fps) = if spec.src_width == 0
        || spec.src_height == 0
        || (!spec.is_photo && (spec.src_fps <= 0.1 || spec.duration_secs <= 0.01))
    {
        probe_with_ffprobe(&spec.source_path)
    } else {
        (spec.duration_secs, spec.src_width, spec.src_height, spec.src_fps)
    };
    let src_w = if spec.src_width > 0 {
        spec.src_width
    } else {
        probed_w.max(16)
    };
    let src_h = if spec.src_height > 0 {
        spec.src_height
    } else {
        probed_h.max(16)
    };
    let fps = if spec.src_fps > 0.1 {
        spec.src_fps
    } else if probed_fps > 0.1 {
        probed_fps
    } else {
        30.0
    };
    let duration_secs = if spec.duration_secs > 0.05 {
        spec.duration_secs
    } else {
        probed_dur.max(0.2)
    };

    let max_edge = if spec.max_long_edge >= 64 {
        spec.max_long_edge
    } else {
        AUTO_REMOVAL_OUTPUT_MAX_LONG_EDGE
    };
    let (out_w, out_h) = compute_auto_removal_process_dims(src_w, src_h, max_edge);

    let ext = if spec.is_photo { "png" } else { "mp4" };
    let tmp_path = spec.output_path.with_extension(format!("tmp.{ext}"));
    let _ = std::fs::remove_file(&tmp_path);

    // Photo path: CapCut `10.1.0.4336` `pc_picture_ai_matting_config.enabled = true`
    // (`BiRefNet_lite` 1024×1024 persistent DirectML/CPU session + reusable `.gray` mask +
    // pure-Rust PNG write and direct in-memory RGBA texture handoff, with offline fallbacks).
    if spec.is_photo {
        let res = run_photo_matting(
            spec,
            &tmp_path,
            src_w,
            src_h,
            out_w,
            out_h,
            cancel,
            &mut on_progress,
        );
        return match res {
            Ok(photo_rgba) => {
                let path = finalize_auto_removal_output(spec, &tmp_path, cancel, Ok(()))?;
                Ok(AutoRemovalJobOutcome {
                    path,
                    photo_rgba: Some(photo_rgba),
                })
            }
            Err(e) => {
                let _ = std::fs::remove_file(&tmp_path);
                Err(e)
            }
        };
    }

    // Fast path for video `Feather` / `Expand` / `Stroke` edits: reuse cached `.gray` neural masks!
    if let Some((mask_meta, gray_path)) = load_valid_auto_removal_mask(&spec.source_path) {
        on_progress(AutoRemovalPhase::Processing(1), 0.1);
        let res = recomposite_video_from_mask_cache(
            spec,
            &tmp_path,
            src_w,
            src_h,
            out_w,
            out_h,
            fps,
            &mask_meta,
            &gray_path,
            (0.0, 99.0),
            2,
            cancel,
            &mut on_progress,
        );
        let path = finalize_auto_removal_output(spec, &tmp_path, cancel, res)?;
        return Ok(AutoRemovalJobOutcome {
            path,
            photo_rgba: None,
        });
    }

    // Bootstrap ONNX Runtime + RVM model (tracks whether download occurred for smooth %).
    let had_runtime = is_rvm_runtime_installed();
    let infer_stage: u8 = if had_runtime { 2 } else { 1 };
    let runtime_paths: Option<(PathBuf, PathBuf)> =
        match ensure_rvm_runtime_ready(cancel, |dl_pct| {
            if !had_runtime {
                let pct = map_auto_removal_progress(0, dl_pct);
                let exact = map_auto_removal_progress_tenths(0, dl_pct);
                on_progress(AutoRemovalPhase::DownloadingModel(pct), exact);
            }
        }) {
            Ok(paths) => Some(paths),
            Err(e) if e == "canceled" => return Err("canceled".to_owned()),
            Err(_) => None,
        };

    if cancel.load(Ordering::Relaxed) {
        return Err("canceled".to_owned());
    }

    let first_pct = map_auto_removal_progress(infer_stage, 0.0);
    let first_exact = map_auto_removal_progress_tenths(infer_stage, 0.0);
    on_progress(AutoRemovalPhase::Processing(first_pct), first_exact);

    let res = if let Some((ref dll, ref model)) = runtime_paths {
        match run_video_matting_parallel(
            spec,
            &tmp_path,
            dll,
            model,
            src_w,
            src_h,
            out_w,
            out_h,
            fps,
            duration_secs,
            infer_stage,
            cancel,
            &mut on_progress,
        ) {
            Ok(()) => Ok(()),
            Err(e) if e == "canceled" => Err(e),
            Err(_) => {
                // Only fall back to offline border-saliency matte if ONNX runtime failed to initialize.
                run_video_matting_fallback(
                    spec,
                    &tmp_path,
                    out_w,
                    out_h,
                    fps,
                    duration_secs,
                    infer_stage,
                    cancel,
                    &mut on_progress,
                )
            }
        }
    } else {
        run_video_matting_fallback(
            spec,
            &tmp_path,
            out_w,
            out_h,
            fps,
            duration_secs,
            infer_stage,
            cancel,
            &mut on_progress,
        )
    };

    let path = finalize_auto_removal_output(spec, &tmp_path, cancel, res)?;
    Ok(AutoRemovalJobOutcome {
        path,
        photo_rgba: None,
    })
}

fn finalize_auto_removal_output(
    spec: &AutoRemovalJobSpec,
    tmp_path: &Path,
    cancel: &AtomicBool,
    res: Result<(), String>,
) -> Result<PathBuf, String> {
    if cancel.load(Ordering::Relaxed) {
        let _ = std::fs::remove_file(tmp_path);
        return Err("canceled".to_owned());
    }
    match res {
        Ok(()) if has_valid_auto_removal_cache(tmp_path) => {
            if spec.output_path.exists() {
                let _ = std::fs::remove_file(&spec.output_path);
            }
            std::fs::rename(tmp_path, &spec.output_path)
                .map_err(|e| format!("finalize matted cache file: {e}"))?;
            Ok(spec.output_path.clone())
        }
        Ok(()) => {
            let _ = std::fs::remove_file(tmp_path);
            Err("Matting output file missing or empty".to_owned())
        }
        Err(e) => {
            let _ = std::fs::remove_file(tmp_path);
            Err(e)
        }
    }
}

fn spawn_original_rgb_decoder(
    source_path: &Path,
    src_w: u32,
    src_h: u32,
    out_w: u32,
    out_h: u32,
) -> Result<std::process::Child, String> {
    let vf = if out_w == src_w && out_h == src_h {
        "setsar=1".to_owned()
    } else {
        format!("scale={out_w}:{out_h}:flags=lanczos,setsar=1")
    };
    hidden_ffmpeg()
        .args(["-v", "error", "-i"])
        .arg(source_path)
        .args([
            "-vf",
            &vf,
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("spawn ffmpeg high-res decoder: {e}"))
}

fn spawn_fast_video_encoder(
    source_path: &Path,
    tmp_out: &Path,
    out_w: u32,
    out_h: u32,
    fps: f32,
    copy_audio: bool,
) -> Result<std::process::Child, String> {
    let size_arg = format!("{out_w}x{out_h}");
    let fps_arg = format!("{fps:.4}");
    let mut cmd = hidden_ffmpeg();
    cmd.args([
        "-y",
        "-v",
        "error",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgb24",
        "-s",
        &size_arg,
        "-r",
        &fps_arg,
        "-i",
        "pipe:0",
        "-i",
    ])
    .arg(source_path)
    .args([
        "-map",
        "0:v:0",
        "-map",
        "1:a?",
        "-c:v",
        "libx264",
        "-preset",
        "ultrafast",
        "-crf",
        "19",
        "-pix_fmt",
        "yuv420p",
    ]);
    if copy_audio {
        cmd.args(["-c:a", "copy"]);
    } else {
        cmd.args(["-c:a", "aac", "-b:a", "192k"]);
    }
    cmd.args(["-shortest", "-movflags", "+faststart", "-f", "mp4"])
        .arg(tmp_out)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("spawn ffmpeg encoder: {e}"))
}

/// Separable `u8` dilation/erosion used on compact neural masks before FFmpeg AVX2 compositing.
fn morph_mask_u8(src: &[u8], w: usize, h: usize, radius: usize, is_dilate: bool, tmp: &mut [u8], out: &mut [u8]) {
    if radius == 0 || w == 0 || h == 0 {
        out[..w * h].copy_from_slice(&src[..w * h]);
        return;
    }
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let x0 = x.saturating_sub(radius);
            let x1 = (x + radius).min(w - 1);
            let mut acc = if is_dilate { 0u8 } else { 255u8 };
            for xx in x0..=x1 {
                let v = src[row + xx];
                acc = if is_dilate { acc.max(v) } else { acc.min(v) };
            }
            tmp[row + x] = acc;
        }
    }
    for y in 0..h {
        let y0 = y.saturating_sub(radius);
        let y1 = (y + radius).min(h - 1);
        let row = y * w;
        for x in 0..w {
            let mut acc = if is_dilate { 0u8 } else { 255u8 };
            for yy in y0..=y1 {
                let v = tmp[yy * w + x];
                acc = if is_dilate { acc.max(v) } else { acc.min(v) };
            }
            out[row + x] = acc;
        }
    }
}

/// Refines a cached raw `.gray` mask stream into temporary refined (and optional dilated Stroke)
/// `.gray` streams at compact neural resolution (`~0.25s` for 1,401 frames).
fn prepare_refined_mask_files(
    raw_gray_path: &Path,
    meta: &AutoRemovalMaskMeta,
    feather: u8,
    expand: i8,
    stroke: AutoRemovalStrokeStyle,
    cancel: &AtomicBool,
) -> Result<(PathBuf, Option<PathBuf>, Vec<PathBuf>), String> {
    let needs_refine = feather > 0 || expand != 0;
    let stroke_active = stroke.is_active();
    if !needs_refine && !stroke_active {
        return Ok((raw_gray_path.to_path_buf(), None, Vec::new()));
    }

    let mw = meta.mask_w as usize;
    let mh = meta.mask_h as usize;
    let n = mw * mh;
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let refined_path = raw_gray_path.with_extension(format!("ref_{unique}.gray.tmp"));
    let stroke_path = stroke_active
        .then(|| raw_gray_path.with_extension(format!("stk_{unique}.gray.tmp")));

    let mut temp_files = Vec::new();
    let mut reader = BufReader::with_capacity(
        (n * 4).clamp(65_536, 4 * 1024 * 1024),
        File::open(raw_gray_path).map_err(|e| format!("open mask stream: {e}"))?,
    );
    let mut ref_writer = if needs_refine {
        temp_files.push(refined_path.clone());
        Some(BufWriter::with_capacity(
            4 * 1024 * 1024,
            File::create(&refined_path).map_err(|e| format!("create refined mask: {e}"))?,
        ))
    } else {
        None
    };
    let mut stk_writer = if let Some(ref sp) = stroke_path {
        temp_files.push(sp.clone());
        Some(BufWriter::with_capacity(
            4 * 1024 * 1024,
            File::create(sp).map_err(|e| format!("create stroke mask: {e}"))?,
        ))
    } else {
        None
    };

    let morph_r = ((expand.unsigned_abs() as usize) / 4).max(1);
    let exp_t = f32::from(expand.unsigned_abs().min(20)) / 20.0;
    let f_half = (f32::from(feather.min(100)) / 100.0) * 0.5;
    let stroke_r = ((stroke.size / 100.0) * (mw.min(mh) as f32 * 0.035))
        .round()
        .clamp(2.0, 20.0) as usize;
    let stroke_op_q8 = ((stroke.texture / 100.0).clamp(0.35, 1.0) * 256.0 + 0.5) as u32;

    let mut raw = vec![0u8; n];
    let mut tmp = vec![0u8; n];
    let mut morph_out = vec![0u8; n];
    let mut refined = vec![0u8; n];
    let mut dilated = vec![0u8; n];

    for _ in 0..meta.frame_count {
        if cancel.load(Ordering::Relaxed) {
            for p in &temp_files {
                let _ = std::fs::remove_file(p);
            }
            return Err("canceled".to_owned());
        }
        if !read_exact_or_eof(&mut reader, &mut raw).unwrap_or(false) {
            break;
        }
        let active_mask: &[u8] = if needs_refine {
            if expand > 0 {
                morph_mask_u8(&raw, mw, mh, morph_r, true, &mut tmp, &mut morph_out);
            } else if expand < 0 {
                morph_mask_u8(&raw, mw, mh, morph_r, false, &mut tmp, &mut morph_out);
            }
            let inv255 = 1.0_f32 / 255.0;
            for i in 0..n {
                let mut a = f32::from(raw[i]) * inv255;
                if expand != 0 {
                    let nb = f32::from(morph_out[i]) * inv255;
                    a += (nb - a) * exp_t;
                }
                if f_half > 0.0 {
                    let smooth = a * a * (3.0 - 2.0 * a);
                    a = a * (1.0 - f_half) + smooth * f_half;
                }
                refined[i] = (a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            }
            if let Some(ref mut w) = ref_writer {
                w.write_all(&refined).map_err(|e| format!("write refined mask: {e}"))?;
            }
            &refined
        } else {
            &raw
        };

        if let Some(ref mut sw) = stk_writer {
            morph_mask_u8(active_mask, mw, mh, stroke_r, true, &mut tmp, &mut dilated);
            if stroke_op_q8 < 256 {
                for px in &mut dilated {
                    *px = ((u32::from(*px) * stroke_op_q8 + 128) >> 8).min(255) as u8;
                }
            }
            sw.write_all(&dilated).map_err(|e| format!("write stroke mask: {e}"))?;
        }
    }

    if let Some(mut w) = ref_writer {
        w.flush().map_err(|e| format!("flush refined mask: {e}"))?;
    }
    if let Some(mut sw) = stk_writer {
        sw.flush().map_err(|e| format!("flush stroke mask: {e}"))?;
    }

    let final_ref = if needs_refine {
        refined_path
    } else {
        raw_gray_path.to_path_buf()
    };
    Ok((final_ref, stroke_path, temp_files))
}

/// Composites crisp full-resolution original video (`source_path`) with the compact `.gray`
/// neural mask directly inside FFmpeg's AVX2 `alphamerge+overlay` pipeline (`~250 FPS` at 1080p,
/// zero `17 GB` uncompressed RGB24 pipe transfers) and stream-copies audio (`-c:a copy`).
#[allow(clippy::too_many_arguments)]
fn recomposite_video_from_mask_cache<F>(
    spec: &AutoRemovalJobSpec,
    tmp_out: &Path,
    src_w: u32,
    src_h: u32,
    out_w: u32,
    out_h: u32,
    fps: f32,
    mask_meta: &AutoRemovalMaskMeta,
    gray_path: &Path,
    progress_range: (f32, f32),
    infer_stage: u8,
    cancel: &AtomicBool,
    on_progress: &mut F,
) -> Result<(), String>
where
    F: FnMut(AutoRemovalPhase, f32),
{
    let (fg_mask_path, stroke_mask_path, temp_files) = prepare_refined_mask_files(
        gray_path,
        mask_meta,
        spec.feather,
        spec.expand,
        spec.stroke,
        cancel,
    )?;

    let res = (|| -> Result<(), String> {
        let copy_audio = can_stream_copy_audio_to_mp4(&spec.source_path);
        let mask_size = format!("{}x{}", mask_meta.mask_w, mask_meta.mask_h);
        let eff_fps = if mask_meta.fps > 0.1 { mask_meta.fps } else { fps };
        let fps_arg = format!("{eff_fps:.6}");
        let orig_scale = if out_w == src_w && out_h == src_h {
            "setsar=1".to_owned()
        } else {
            format!("scale={out_w}:{out_h}:flags=lanczos,setsar=1")
        };

        let mut cmd = hidden_ffmpeg();
        cmd.args([
            "-y",
            "-v",
            "error",
            "-progress",
            "pipe:1",
            "-nostats",
            "-i",
        ])
        .arg(&spec.source_path)
        .args([
            "-f",
            "rawvideo",
            "-pix_fmt",
            "gray",
            "-s",
            &mask_size,
            "-r",
            &fps_arg,
            "-i",
        ])
        .arg(&fg_mask_path);

        let filter_complex = if let Some(ref sp) = stroke_mask_path {
            cmd.args([
                "-f",
                "rawvideo",
                "-pix_fmt",
                "gray",
                "-s",
                &mask_size,
                "-r",
                &fps_arg,
                "-i",
            ])
            .arg(sp);
            let [sr, sg, sb] = stroke_preset_color_rgb(spec.stroke.preset_idx);
            format!(
                "color=black:s={out_w}x{out_h}:r={fps_arg},format=yuv420p[bg];\
                 color=c=#{sr:02x}{sg:02x}{sb:02x}:s={out_w}x{out_h}:r={fps_arg},format=yuv420p[sc];\
                 [2:v]scale={out_w}:{out_h}:flags=bilinear,setsar=1,setpts=N/({fps_arg}*TB)[md];\
                 [sc][md]alphamerge[st];\
                 [bg][st]overlay=shortest=1:format=yuv420[bg_st];\
                 [0:v]{orig_scale},format=yuv420p,setpts=N/({fps_arg}*TB)[fg0];\
                 [1:v]scale={out_w}:{out_h}:flags=bilinear,setsar=1,setpts=N/({fps_arg}*TB)[m];\
                 [fg0][m]alphamerge[fg];\
                 [bg_st][fg]overlay=shortest=1:format=yuv420[out]"
            )
        } else {
            format!(
                "color=black:s={out_w}x{out_h}:r={fps_arg},format=yuv420p[bg];\
                 [0:v]{orig_scale},format=yuv420p,setpts=N/({fps_arg}*TB)[fg0];\
                 [1:v]scale={out_w}:{out_h}:flags=bilinear,setsar=1,setpts=N/({fps_arg}*TB)[m];\
                 [fg0][m]alphamerge[fg];\
                 [bg][fg]overlay=shortest=1:format=yuv420[out]"
            )
        };

        cmd.args([
            "-filter_complex",
            &filter_complex,
            "-map",
            "[out]",
            "-map",
            "0:a?",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-crf",
            "19",
            "-pix_fmt",
            "yuv420p",
        ]);
        if copy_audio {
            cmd.args(["-c:a", "copy"]);
        } else {
            cmd.args(["-c:a", "aac", "-b:a", "192k"]);
        }
        cmd.args(["-shortest", "-movflags", "+faststart", "-f", "mp4"])
            .arg(tmp_out)
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("spawn ffmpeg alphamerge composite: {e}"))?;
        let stdout = child.stdout.take().ok_or("ffmpeg progress stdout missing")?;
        let total_frames = mask_meta.frame_count.max(1) as f32;
        let (p_start, p_end) = progress_range;
        let mut last_tenths = 0u16;

        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        loop {
            if cancel.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                return Err("canceled".to_owned());
            }
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) => break,
                Ok(_) => {
                    if let Some(val) = line.strip_prefix("frame=")
                        && let Ok(fnum) = val.trim().parse::<f32>()
                    {
                        let frac = (fnum / total_frames).clamp(0.0, 1.0);
                        let local_pct = p_start + (p_end - p_start) * frac;
                        let mapped = map_auto_removal_progress(infer_stage, local_pct);
                        let exact = map_auto_removal_progress_tenths(infer_stage, local_pct);
                        let tenths = (exact * 10.0).round() as u16;
                        if tenths > last_tenths {
                            last_tenths = tenths;
                            on_progress(AutoRemovalPhase::Processing(mapped), exact);
                        }
                    }
                }
                Err(_) => break,
            }
        }

        let status = child
            .wait()
            .map_err(|e| format!("wait ffmpeg alphamerge composite: {e}"))?;
        if !status.success() {
            return Err("Auto removal FFmpeg alphamerge composite failed".to_owned());
        }
        on_progress(AutoRemovalPhase::Processing(99), 99.9);
        Ok(())
    })();

    for p in temp_files {
        let _ = std::fs::remove_file(p);
    }
    res
}

struct NeuralChunk {
    idx: usize,
    warmup_len: usize,
    frames: Vec<Vec<u8>>,
}

struct CompletedMaskChunk {
    idx: usize,
    masks: Vec<Vec<u8>>,
}

/// Runs neural RVM matting on one overlapping chunk: warms GRU on `warmup_len` prefix frames,
/// detects hard scene cuts + low-light GRU collapse (`CapCut` `matting_mp_frashevery` safeguard),
/// and uses motion-adaptive stride-2 + color-affinity edge-snap interpolation on smooth frames.
#[allow(clippy::too_many_arguments)]
fn process_neural_chunk(
    sess: &mut RvmOnnxSession,
    chunk: &NeuralChunk,
    nw: usize,
    nh: usize,
    ds: f32,
    fps: f32,
    cancel: &AtomicBool,
    frames_inferred: &AtomicUsize,
) -> Result<Vec<Vec<u8>>, String> {
    let hw = nw * nh;
    let total = chunk.frames.len();
    let start = chunk.warmup_len.min(total);
    let payload_len = total - start;
    if payload_len == 0 {
        return Ok(Vec::new());
    }

    sess.reset_recurrent_state();
    let mut dummy_alpha = vec![0u8; hw];
    let mut frames_since_reset = 0usize;

    // 1. Warmup GRU hidden states seamlessly from the previous chunk's tail frames.
    for i in 0..start {
        if cancel.load(Ordering::Relaxed) {
            return Err("canceled".to_owned());
        }
        if i > 0 && compute_frame_mad(&chunk.frames[i - 1], &chunk.frames[i]) >= 18.0 {
            sess.reset_recurrent_state();
            frames_since_reset = 0;
        }
        sess.infer_alpha_u8(&chunk.frames[i], nw, nh, ds, &mut dummy_alpha)?;
        frames_since_reset += 1;
    }

    // 2. Payload matting with scene-cut reset, low-light drift guard, and motion-adaptive stride-2.
    let mut out_masks: Vec<Vec<u8>> = vec![Vec::new(); payload_len];
    let allow_adaptive_stride = fps >= 20.0;
    let mut idx = start;

    let run_keyframe = |sess: &mut RvmOnnxSession,
                        frame_idx: usize,
                        prev_idx: Option<usize>,
                        frames_since_reset: &mut usize,
                        dst: &mut Vec<u8>|
     -> Result<(), String> {
        let is_dark_scene = compute_frame_mean_luma(&chunk.frames[frame_idx]) < 36.0;
        let scene_cut = prev_idx.is_some_and(|pidx| {
            compute_frame_mad(&chunk.frames[pidx], &chunk.frames[frame_idx]) >= 18.0
        });
        // On very dark indoor/car scenes (`luma < 36`), RVM's ConvGRU tends to erode stationary
        // dark clothing into the dark backdrop after ~3 recurrent steps; refreshing GRU cleanly
        // every 3 keyframes (mirroring CapCut's `matting_mp_frashevery`) preserves full torso alpha!
        if scene_cut || (is_dark_scene && *frames_since_reset >= 3) {
            sess.reset_recurrent_state();
            *frames_since_reset = 0;
        }
        dst.resize(hw, 0);
        sess.infer_alpha_u8(&chunk.frames[frame_idx], nw, nh, ds, dst)?;
        *frames_since_reset += 1;

        // Secondary dark-scene collapse recovery: if foreground suddenly collapsed below 16% on
        // a dark frame while GRU had prior history, re-infer once on a fresh state.
        if is_dark_scene && *frames_since_reset > 1 {
            let fg_cnt = dst.iter().step_by(8).filter(|&&v| v > 128).count();
            let fg_ratio = (fg_cnt as f32) / ((hw / 8).max(1) as f32);
            if fg_ratio < 0.16 {
                sess.reset_recurrent_state();
                sess.infer_alpha_u8(&chunk.frames[frame_idx], nw, nh, ds, dst)?;
                *frames_since_reset = 1;
            }
        }
        Ok(())
    };

    while idx < total {
        if cancel.load(Ordering::Relaxed) {
            return Err("canceled".to_owned());
        }
        let local = idx - start;
        let can_skip_two = allow_adaptive_stride
            && local > 0
            && idx + 2 < total
            && !out_masks[local - 1].is_empty()
            && compute_frame_mad(&chunk.frames[idx - 1], &chunk.frames[idx]) < 4.5
            && compute_frame_mad(&chunk.frames[idx], &chunk.frames[idx + 1]) < 4.5
            && compute_frame_mad(&chunk.frames[idx + 1], &chunk.frames[idx + 2]) < 4.5;

        let can_skip_one = !can_skip_two
            && allow_adaptive_stride
            && local > 0
            && idx + 1 < total
            && !out_masks[local - 1].is_empty()
            && compute_frame_mad(&chunk.frames[idx - 1], &chunk.frames[idx]) < 6.8
            && compute_frame_mad(&chunk.frames[idx], &chunk.frames[idx + 1]) < 6.8;

        if can_skip_two {
            // Smooth talking-head span: infer frame `idx + 2` and edge-snap interpolate `idx` & `idx + 1`!
            let mut end_mask = Vec::new();
            run_keyframe(
                sess,
                idx + 2,
                Some(idx - 1),
                &mut frames_since_reset,
                &mut end_mask,
            )?;
            let mut mid0 = vec![0u8; hw];
            interpolate_alpha_color_affinity(
                &chunk.frames[idx - 1],
                &out_masks[local - 1],
                &chunk.frames[idx],
                &chunk.frames[idx + 2],
                &end_mask,
                &mut mid0,
            );
            let mut mid1 = vec![0u8; hw];
            interpolate_alpha_color_affinity(
                &chunk.frames[idx],
                &mid0,
                &chunk.frames[idx + 1],
                &chunk.frames[idx + 2],
                &end_mask,
                &mut mid1,
            );
            out_masks[local] = mid0;
            out_masks[local + 1] = mid1;
            out_masks[local + 2] = end_mask;
            frames_inferred.fetch_add(3, Ordering::Relaxed);
            idx += 3;
        } else if can_skip_one {
            // Infer frame `idx + 1` first, then edge-snap interpolate frame `idx`.
            let next_local = local + 1;
            let mut next_mask = Vec::new();
            run_keyframe(
                sess,
                idx + 1,
                Some(idx - 1),
                &mut frames_since_reset,
                &mut next_mask,
            )?;
            let mut interp_mask = vec![0u8; hw];
            interpolate_alpha_color_affinity(
                &chunk.frames[idx - 1],
                &out_masks[local - 1],
                &chunk.frames[idx],
                &chunk.frames[idx + 1],
                &next_mask,
                &mut interp_mask,
            );
            out_masks[local] = interp_mask;
            out_masks[next_local] = next_mask;
            frames_inferred.fetch_add(2, Ordering::Relaxed);
            idx += 2;
        } else {
            let prev_idx = idx.checked_sub(1);
            let mut cur_mask = Vec::new();
            run_keyframe(sess, idx, prev_idx, &mut frames_since_reset, &mut cur_mask)?;
            out_masks[local] = cur_mask;
            frames_inferred.fetch_add(1, Ordering::Relaxed);
            idx += 1;
        }
    }

    Ok(out_masks)
}

/// Persistent single-frame `RvmOnnxSession` reused by interactive `Custom removal > Smart brush`
/// so human-subject lock-on runs in `~12–20 ms` without reloading the 15 MB ONNX model.
static INTERACTIVE_RVM_SESSION: OnceLock<Mutex<Option<RvmOnnxSession>>> = OnceLock::new();

/// Runs one fast neural RVM pass on a compact `w × h` RGB24 frame (`~12–20 ms` on CPU) using the
/// cached persistent ONNX session when already installed on disk. Returns `None` if ONNX/RVM is
/// not yet installed locally (interactive Smart brush falls back cleanly to geodesic segmentation).
#[must_use]
pub fn infer_single_frame_rvm_mask(rgb: &[u8], w: usize, h: usize) -> Option<Vec<u8>> {
    if w < 16 || h < 16 || rgb.len() < w * h * 3 || !is_rvm_runtime_installed() {
        return None;
    }
    let lock = INTERACTIVE_RVM_SESSION.get_or_init(|| {
        let dll = super::onnx_rvm::rvm_onnx_dll_path();
        let model = super::onnx_rvm::rvm_model_path();
        let cpus = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        let threads = (cpus / 2).clamp(2, 6) as i32;
        Mutex::new(RvmOnnxSession::open_with_threads(&dll, &model, threads).ok())
    });
    let mut guard = lock.lock().ok()?;
    let sess = guard.as_mut()?;
    sess.reset_recurrent_state();
    let ds = compute_auto_removal_neural_ds_ratio(w as u32, h as u32);
    let mut out = vec![0u8; w * h];
    sess.infer_alpha_u8(rgb, w, h, ds, &mut out).ok()?;
    // Second quick recurrent convergence step tightens hair/shoulder matte cleanly (~8ms).
    let _ = sess.infer_alpha_u8(rgb, w, h, ds, &mut out);
    Some(out)
}

/// Ensures the source-keyed compact `.gray` neural alpha mask stream (`rmask_<base_sig>.gray`)
/// exists on disk (reusing it in `O(1)` if cached, else running multi-core parallel RVM with
/// **zero** 1080p MP4 re-encoding). Shared by both `Auto removal` and neural-guided `Custom removal`.
#[allow(clippy::too_many_arguments)]
pub fn ensure_auto_removal_mask_only<F>(
    source_path: &Path,
    src_w: u32,
    src_h: u32,
    fps: f32,
    duration_secs: f64,
    progress_end: f32,
    cancel: &AtomicBool,
    on_phase: &mut F,
) -> Result<(AutoRemovalMaskMeta, PathBuf), String>
where
    F: FnMut(AutoRemovalPhase),
{
    if let Some(hit) = load_valid_auto_removal_mask(source_path) {
        return Ok(hit);
    }
    let had_runtime = is_rvm_runtime_installed();
    let infer_stage: u8 = if had_runtime { 2 } else { 1 };
    let (dll_path, model_path) = ensure_rvm_runtime_ready(cancel, |dl_pct| {
        if !had_runtime {
            let pct = map_auto_removal_progress(0, dl_pct);
            on_phase(AutoRemovalPhase::DownloadingModel(pct));
        }
    })?;
    if cancel.load(Ordering::Relaxed) {
        return Err("canceled".to_owned());
    }
    let mut last_phase: Option<AutoRemovalPhase> = None;
    let mut adapt = |phase: AutoRemovalPhase, _exact: f32| {
        if last_phase != Some(phase) {
            last_phase = Some(phase);
            on_phase(phase);
        }
    };
    run_video_matting_mask_phase(
        source_path,
        &dll_path,
        &model_path,
        src_w,
        src_h,
        fps,
        duration_secs,
        infer_stage,
        progress_end,
        cancel,
        &mut adapt,
    )
}

#[allow(clippy::too_many_arguments)]
fn run_video_matting_mask_phase<F>(
    source_path: &Path,
    dll_path: &Path,
    model_path: &Path,
    src_w: u32,
    src_h: u32,
    fps: f32,
    duration_secs: f64,
    infer_stage: u8,
    progress_end: f32,
    cancel: &AtomicBool,
    on_progress: &mut F,
) -> Result<(AutoRemovalMaskMeta, PathBuf), String>
where
    F: FnMut(AutoRemovalPhase, f32),
{
    let (neural_w, neural_h) = compute_auto_removal_neural_dims(src_w, src_h);
    let nw = neural_w as usize;
    let nh = neural_h as usize;
    let neural_ds = compute_auto_removal_neural_ds_ratio(neural_w, neural_h);
    let neural_frame_bytes = nw * nh * 3;
    let total_frames = ((duration_secs * f64::from(fps)).round() as usize).max(1);

    let cpus = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    // Match physical CPU cores (`cpus / 2`, 2 intra-op threads each) to avoid L3 cache thrashing
    // across 12×45 MB ONNX arenas on hyperthreaded desktop CPUs.
    let num_workers = if total_frames < 48 {
        1
    } else {
        (cpus / 2).clamp(2, 6)
    };
    let intra_threads: i32 = 2;

    // Open all worker ORT sessions in parallel (sharing one global `OrtEnv`).
    let sessions: Vec<RvmOnnxSession> = std::thread::scope(|s| -> Result<Vec<RvmOnnxSession>, String> {
        let mut handles = Vec::with_capacity(num_workers);
        for _ in 0..num_workers {
            handles.push(s.spawn(|| RvmOnnxSession::open_with_threads(dll_path, model_path, intra_threads)));
        }
        let mut out = Vec::with_capacity(num_workers);
        for h in handles {
            let sess = h
                .join()
                .map_err(|_| "ORT session worker panicked".to_owned())??;
            out.push(sess);
        }
        Ok(out)
    })?;

    if cancel.load(Ordering::Relaxed) {
        return Err("canceled".to_owned());
    }

    let src_len = std::fs::metadata(source_path).map(|m| m.len()).unwrap_or(0);
    let base_sig = TimelineClip::auto_removal_base_signature(&source_path.to_string_lossy());
    let (gray_path, meta_path) = auto_removal_mask_paths(base_sig);
    if let Some(parent) = gray_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp_gray_path = gray_path.with_extension("gray.tmp");
    let _ = std::fs::remove_file(&tmp_gray_path);

    let frames_inferred = Arc::new(AtomicUsize::new(0));
    let worker_failed = Arc::new(AtomicBool::new(false));

    const CHUNK_FRAMES: usize = 36;
    const WARMUP_FRAMES: usize = 4;

    let pipe_res: Result<usize, String> = std::thread::scope(|scope| {
        let (chunk_tx, chunk_rx) = mpsc::sync_channel::<NeuralChunk>(num_workers + 2);
        let shared_chunk_rx = Arc::new(Mutex::new(chunk_rx));
        let (done_tx, done_rx) = mpsc::channel::<Result<CompletedMaskChunk, String>>();

        let dec_source = source_path.to_path_buf();
        let dec_cancel = cancel;
        let dec_failed = Arc::clone(&worker_failed);
        let dec_handle = scope.spawn(move || -> Result<(), String> {
            let scale_vf = format!("scale={neural_w}:{neural_h}:flags=bilinear,setsar=1");
            let mut dec = hidden_ffmpeg()
                .args(["-v", "error", "-i"])
                .arg(&dec_source)
                .args([
                    "-vf",
                    &scale_vf,
                    "-f",
                    "rawvideo",
                    "-pix_fmt",
                    "rgb24",
                    "pipe:1",
                ])
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| format!("spawn neural decoder: {e}"))?;
            let mut stdout = dec.stdout.take().ok_or("neural decoder stdout missing")?;
            let mut tail_overlap: Vec<Vec<u8>> = Vec::with_capacity(WARMUP_FRAMES);
            let mut chunk_idx = 0usize;
            let mut err_msg: Option<String> = None;

            loop {
                if dec_cancel.load(Ordering::Relaxed) || dec_failed.load(Ordering::Relaxed) {
                    break;
                }
                let warmup_len = tail_overlap.len();
                let mut frames = Vec::with_capacity(warmup_len + CHUNK_FRAMES);
                frames.extend(tail_overlap.iter().cloned());
                let mut payload_read = 0usize;
                while payload_read < CHUNK_FRAMES {
                    if dec_cancel.load(Ordering::Relaxed) || dec_failed.load(Ordering::Relaxed) {
                        break;
                    }
                    let mut buf = vec![0u8; neural_frame_bytes];
                    match read_exact_or_eof(&mut stdout, &mut buf) {
                        Ok(true) => {
                            frames.push(buf);
                            payload_read += 1;
                        }
                        Ok(false) => break,
                        Err(e) => {
                            err_msg = Some(format!("read neural frame: {e}"));
                            break;
                        }
                    }
                }
                if payload_read == 0 || err_msg.is_some() {
                    break;
                }
                tail_overlap.clear();
                let keep_start = frames.len().saturating_sub(WARMUP_FRAMES);
                tail_overlap.extend(frames[keep_start..].iter().cloned());

                if chunk_tx
                    .send(NeuralChunk {
                        idx: chunk_idx,
                        warmup_len,
                        frames,
                    })
                    .is_err()
                {
                    break;
                }
                chunk_idx += 1;
                if payload_read < CHUNK_FRAMES {
                    break;
                }
            }
            drop(chunk_tx);
            drop(stdout);
            if dec_cancel.load(Ordering::Relaxed)
                || dec_failed.load(Ordering::Relaxed)
                || err_msg.is_some()
            {
                let _ = dec.kill();
                let _ = dec.wait();
                if let Some(e) = err_msg {
                    return Err(e);
                }
                return Ok(());
            }
            let _ = dec.wait();
            Ok(())
        });

        for mut sess in sessions {
            let rx = Arc::clone(&shared_chunk_rx);
            let tx = done_tx.clone();
            let inferred = Arc::clone(&frames_inferred);
            let failed = Arc::clone(&worker_failed);
            scope.spawn(move || {
                loop {
                    if cancel.load(Ordering::Relaxed) || failed.load(Ordering::Relaxed) {
                        break;
                    }
                    let next_chunk = {
                        let Ok(guard) = rx.lock() else {
                            break;
                        };
                        guard.recv().ok()
                    };
                    let Some(chunk) = next_chunk else {
                        break;
                    };
                    match process_neural_chunk(
                        &mut sess,
                        &chunk,
                        nw,
                        nh,
                        neural_ds,
                        fps,
                        cancel,
                        &inferred,
                    ) {
                        Ok(masks) => {
                            if tx
                                .send(Ok(CompletedMaskChunk {
                                    idx: chunk.idx,
                                    masks,
                                }))
                                .is_err()
                            {
                                break;
                            }
                        }
                        Err(e) => {
                            failed.store(true, Ordering::Relaxed);
                            let _ = tx.send(Err(e));
                            break;
                        }
                    }
                }
            });
        }
        drop(done_tx);

        let mut mask_writer = BufWriter::with_capacity(
            4 * 1024 * 1024,
            File::create(&tmp_gray_path).map_err(|e| format!("create mask cache: {e}"))?,
        );
        let mut reorder: BTreeMap<usize, Vec<Vec<u8>>> = BTreeMap::new();
        let mut next_chunk_idx = 0usize;
        let mut written_frames = 0usize;
        let mut last_reported_tenths = 0u16;
        let mut stage_err: Option<String> = None;

        let mut flush_ready = |reorder: &mut BTreeMap<usize, Vec<Vec<u8>>>,
                               next_chunk_idx: &mut usize,
                               written_frames: &mut usize|
         -> Result<(), String> {
            while let Some(masks) = reorder.remove(next_chunk_idx) {
                for mask in &masks {
                    mask_writer
                        .write_all(mask)
                        .map_err(|e| format!("write mask frame: {e}"))?;
                    *written_frames += 1;
                }
                *next_chunk_idx += 1;
            }
            Ok(())
        };

        loop {
            if cancel.load(Ordering::Relaxed) {
                worker_failed.store(true, Ordering::Relaxed);
                stage_err = Some("canceled".to_owned());
                break;
            }
            let inf_done = frames_inferred.load(Ordering::Relaxed).min(total_frames);
            let local_pct = ((inf_done as f32 / total_frames as f32) * progress_end)
                .clamp(0.0, progress_end);
            let mapped = map_auto_removal_progress(infer_stage, local_pct);
            let exact = map_auto_removal_progress_tenths(infer_stage, local_pct);
            let tenths = (exact * 10.0).round() as u16;
            if tenths > last_reported_tenths {
                last_reported_tenths = tenths;
                on_progress(AutoRemovalPhase::Processing(mapped), exact);
            }

            match done_rx.recv_timeout(Duration::from_millis(40)) {
                Ok(Ok(done)) => {
                    reorder.insert(done.idx, done.masks);
                    if let Err(e) = flush_ready(&mut reorder, &mut next_chunk_idx, &mut written_frames)
                    {
                        worker_failed.store(true, Ordering::Relaxed);
                        stage_err = Some(e);
                        break;
                    }
                }
                Ok(Err(e)) => {
                    worker_failed.store(true, Ordering::Relaxed);
                    stage_err = Some(e);
                    break;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    if let Err(e) = flush_ready(&mut reorder, &mut next_chunk_idx, &mut written_frames)
                    {
                        stage_err = Some(e);
                    }
                    break;
                }
            }
        }

        let _ = mask_writer.flush();
        drop(mask_writer);

        let dec_join = dec_handle
            .join()
            .unwrap_or_else(|_| Err("neural decoder panicked".to_owned()));

        if let Some(err) = stage_err {
            return Err(err);
        }
        dec_join?;
        if written_frames == 0 {
            return Err("No frames decoded for neural matting".to_owned());
        }
        Ok(written_frames)
    });

    let written_frames = match pipe_res {
        Ok(n) => n,
        Err(e) => {
            let _ = std::fs::remove_file(&tmp_gray_path);
            return Err(e);
        }
    };

    if gray_path.exists() {
        let _ = std::fs::remove_file(&gray_path);
    }
    std::fs::rename(&tmp_gray_path, &gray_path)
        .map_err(|e| format!("finalize mask cache: {e}"))?;
    let mask_meta = AutoRemovalMaskMeta {
        mask_w: neural_w,
        mask_h: neural_h,
        frame_count: written_frames,
        fps,
        src_len,
    };
    let _ = write_auto_removal_mask_meta(&meta_path, &mask_meta);
    Ok((mask_meta, gray_path))
}

#[allow(clippy::too_many_arguments)]
fn run_video_matting_parallel<F>(
    spec: &AutoRemovalJobSpec,
    tmp_out: &Path,
    dll_path: &Path,
    model_path: &Path,
    src_w: u32,
    src_h: u32,
    out_w: u32,
    out_h: u32,
    fps: f32,
    duration_secs: f64,
    infer_stage: u8,
    cancel: &AtomicBool,
    on_progress: &mut F,
) -> Result<(), String>
where
    F: FnMut(AutoRemovalPhase, f32),
{
    let (mask_meta, gray_path) = run_video_matting_mask_phase(
        &spec.source_path,
        dll_path,
        model_path,
        src_w,
        src_h,
        fps,
        duration_secs,
        infer_stage,
        78.0,
        cancel,
        on_progress,
    )?;

    // Phase 2 (78..99%): Ultra-fast native FFmpeg AVX2 `alphamerge+overlay` + `-c:a copy` (~5s at 1080p!).
    recomposite_video_from_mask_cache(
        spec,
        tmp_out,
        src_w,
        src_h,
        out_w,
        out_h,
        fps,
        &mask_meta,
        &gray_path,
        (78.0, 99.0),
        infer_stage,
        cancel,
        on_progress,
    )
}

#[allow(clippy::too_many_arguments)]
fn run_video_matting_fallback<F>(
    spec: &AutoRemovalJobSpec,
    tmp_out: &Path,
    proc_w: u32,
    proc_h: u32,
    fps: f32,
    duration_secs: f64,
    infer_stage: u8,
    cancel: &AtomicBool,
    on_progress: &mut F,
) -> Result<(), String>
where
    F: FnMut(AutoRemovalPhase, f32),
{
    let w = proc_w as usize;
    let h = proc_h as usize;
    let frame_bytes = w * h * 3;
    let total_frames = ((duration_secs * f64::from(fps)).round() as usize).max(1);
    let copy_audio = can_stream_copy_audio_to_mp4(&spec.source_path);

    let mut dec = spawn_original_rgb_decoder(&spec.source_path, 0, 0, proc_w, proc_h)?;
    let mut enc =
        spawn_fast_video_encoder(&spec.source_path, tmp_out, proc_w, proc_h, fps, copy_audio)
            .inspect_err(|_| {
                let _ = dec.kill();
                let _ = dec.wait();
            })?;

    let mut dec_stdout = dec.stdout.take().ok_or("decoder stdout missing")?;
    let mut enc_stdin = enc.stdin.take().ok_or("encoder stdin missing")?;
    let mut in_rgb = vec![0u8; frame_bytes];
    let mut out_rgb = vec![0u8; frame_bytes];
    let mut frame_idx = 0usize;
    let mut last_reported_tenths = 0u16;
    let mut loop_err: Option<String> = None;

    loop {
        if cancel.load(Ordering::Relaxed) {
            loop_err = Some("canceled".to_owned());
            break;
        }
        match read_exact_or_eof(&mut dec_stdout, &mut in_rgb) {
            Ok(false) => break,
            Ok(true) => {}
            Err(e) => {
                loop_err = Some(format!("read decoded video frame: {e}"));
                break;
            }
        }
        let alpha = compute_fallback_foreground_matte(&in_rgb, w, h);
        composite_matte_frame(
            &in_rgb,
            &alpha,
            w,
            h,
            spec.feather,
            spec.expand,
            spec.stroke,
            &mut out_rgb,
            None,
        );
        if let Err(e) = enc_stdin.write_all(&out_rgb) {
            loop_err = Some(format!("write encoded video frame: {e}"));
            break;
        }
        frame_idx += 1;
        let local_pct = ((frame_idx as f32 / total_frames as f32) * 100.0).clamp(0.0, 99.5);
        let mapped = map_auto_removal_progress(infer_stage, local_pct);
        let exact = map_auto_removal_progress_tenths(infer_stage, local_pct);
        let tenths = (exact * 10.0).round() as u16;
        if tenths > last_reported_tenths {
            last_reported_tenths = tenths;
            on_progress(AutoRemovalPhase::Processing(mapped), exact);
        }
    }

    drop(enc_stdin);
    drop(dec_stdout);
    if let Some(err) = loop_err {
        let _ = dec.kill();
        let _ = enc.kill();
        let _ = dec.wait();
        let _ = enc.wait();
        return Err(err);
    }
    let dec_ok = dec.wait().is_ok_and(|s| s.success());
    let enc_ok = enc.wait().is_ok_and(|s| s.success());
    if !dec_ok || !enc_ok || frame_idx == 0 {
        return Err("Auto removal fallback transcode failed".to_owned());
    }
    on_progress(AutoRemovalPhase::Processing(99), 99.9);
    Ok(())
}

/// Persistent Photo `BiRefNet_lite` (`birefnet_lite_fp16.onnx`, MIT License, `1024×1024`)
/// session using DirectML GPU when available (falling back cleanly to multi-threaded CPU)
/// for 1:1 CapCut `10.1` Photo cutouts across dark clothing, pixel art, stylized avatars, and
/// real photography.
static PHOTO_BIREFNET_SESSION: OnceLock<Mutex<Option<OrtGenericSession>>> = OnceLock::new();

/// Persistent lightweight offline Photo saliency (`u2netp.onnx`, Apache-2.0) fallback session.
static PHOTO_SALIENCY_SESSION: OnceLock<Mutex<Option<OrtGenericSession>>> = OnceLock::new();

/// Converts an RGB24 frame (`sz × sz`) into ImageNet-normalized NCHW `f32` (`[1, 3, sz, sz]`).
fn rgb24_to_imagenet_nchw(rgb: &[u8], sz: usize) -> Vec<f32> {
    let hw = sz * sz;
    let mut r_lut = [0.0_f32; 256];
    let mut g_lut = [0.0_f32; 256];
    let mut b_lut = [0.0_f32; 256];
    let inv255 = 1.0_f32 / 255.0;
    for i in 0..256 {
        let v = (i as f32) * inv255;
        r_lut[i] = (v - 0.485) / 0.229;
        g_lut[i] = (v - 0.456) / 0.224;
        b_lut[i] = (v - 0.406) / 0.225;
    }
    let mut nchw = vec![0.0_f32; 3 * hw];
    let (ch_r, rest) = nchw.split_at_mut(hw);
    let (ch_g, ch_b) = rest.split_at_mut(hw);
    for (i, px) in rgb[..hw * 3].chunks_exact(3).enumerate() {
        ch_r[i] = r_lut[usize::from(px[0])];
        ch_g[i] = g_lut[usize::from(px[1])];
        ch_b[i] = b_lut[usize::from(px[2])];
    }
    nchw
}

/// Runs `BiRefNet_lite` (`birefnet_lite_fp16.onnx`, `[1, 3, 1024, 1024]` ImageNet normalization ->
/// `input_image` -> `output_image` logits -> `clean_birefnet_logit_alpha_u8`) on a `1024×1024` RGB24 frame.
fn infer_photo_birefnet_mask(
    dll_path: &Path,
    model_path: &Path,
    rgb_1024: &[u8],
) -> Result<Vec<u8>, String> {
    let sz = PHOTO_BIREFNET_INPUT_SIZE as usize;
    let hw = sz * sz;
    if rgb_1024.len() < hw * 3 {
        return Err("Invalid 1024x1024 RGB buffer for BiRefNet photo matting".to_owned());
    }
    let lock = PHOTO_BIREFNET_SESSION.get_or_init(|| {
        let sess = if OrtGenericSession::has_dml_support(dll_path) {
            OrtGenericSession::open_dml(dll_path, model_path).ok()
        } else {
            None
        }
        .or_else(|| {
            let cpus = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4);
            let threads = (cpus / 2).clamp(2, 6) as i32;
            OrtGenericSession::open(dll_path, model_path, threads).ok()
        });
        Mutex::new(sess)
    });

    let nchw = rgb24_to_imagenet_nchw(rgb_1024, sz);
    let guard = lock
        .lock()
        .map_err(|_| "Photo BiRefNet session mutex poisoned".to_owned())?;
    let sess = guard
        .as_ref()
        .ok_or_else(|| "Photo BiRefNet ONNX session unavailable".to_owned())?;
    let shape = [1i64, 3, sz as i64, sz as i64];
    let mut raw_out = Vec::with_capacity(hw);
    sess.run_f32_single_into(c"input_image", &shape, &nchw, c"output_image", &mut raw_out)?;
    if raw_out.len() < hw {
        return Err("Photo BiRefNet output tensor truncated".to_owned());
    }
    let mut mask = Vec::with_capacity(hw);
    for &logit in &raw_out[..hw] {
        mask.push(clean_birefnet_logit_alpha_u8(logit));
    }
    Ok(mask)
}

/// Runs `infer_photo_birefnet_mask` on a helper thread so the worker emits smooth live progress
/// ticks (`28%..86%`) matching CapCut's `"Applying Auto cutout... XX.X%"` timeline pill and
/// honors cancellation within `<= 120 ms`.
fn infer_photo_birefnet_mask_with_progress<F>(
    dll_path: &Path,
    model_path: &Path,
    rgb_1024: Vec<u8>,
    infer_stage: u8,
    cancel: &AtomicBool,
    on_progress: &mut F,
) -> Result<Vec<u8>, String>
where
    F: FnMut(AutoRemovalPhase, f32),
{
    let dll = dll_path.to_path_buf();
    let model = model_path.to_path_buf();
    let (tx, rx) = mpsc::sync_channel::<Result<Vec<u8>, String>>(1);
    std::thread::spawn(move || {
        let res = infer_photo_birefnet_mask(&dll, &model, &rgb_1024);
        let _ = tx.send(res);
    });

    let started = std::time::Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("canceled".to_owned());
        }
        match rx.recv_timeout(Duration::from_millis(120)) {
            Ok(res) => return res,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err("Photo BiRefNet worker terminated unexpectedly".to_owned());
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                let elapsed = started.elapsed().as_secs_f32();
                let local_pct = (28.0 + 58.0 * (1.0 - (-elapsed / 3.8).exp())).clamp(28.0, 86.0);
                let mapped = map_auto_removal_progress(infer_stage, local_pct);
                let exact = map_auto_removal_progress_tenths(infer_stage, local_pct);
                on_progress(AutoRemovalPhase::Processing(mapped), exact);
            }
        }
    }
}

/// Lightweight offline fallback Photo saliency matting (`u2netp.onnx`, `[1, 3, 320, 320]`
/// ImageNet normalization -> `1959` -> `clean_saliency_alpha_u8`) on a `320×320` RGB24 frame.
fn infer_photo_saliency_mask(
    dll_path: &Path,
    model_path: &Path,
    rgb_320: &[u8],
) -> Result<Vec<u8>, String> {
    let sz = PHOTO_SALIENCY_INPUT_SIZE as usize;
    let hw = sz * sz;
    if rgb_320.len() < hw * 3 {
        return Err("Invalid 320x320 RGB buffer for photo saliency".to_owned());
    }
    let lock = PHOTO_SALIENCY_SESSION.get_or_init(|| {
        let sess = if OrtGenericSession::has_dml_support(dll_path) {
            OrtGenericSession::open_dml(dll_path, model_path).ok()
        } else {
            None
        }
        .or_else(|| {
            let cpus = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4);
            let threads = (cpus / 2).clamp(2, 6) as i32;
            OrtGenericSession::open(dll_path, model_path, threads).ok()
        });
        Mutex::new(sess)
    });

    let nchw = rgb24_to_imagenet_nchw(rgb_320, sz);

    let guard = lock
        .lock()
        .map_err(|_| "Photo saliency session mutex poisoned".to_owned())?;
    let sess = guard
        .as_ref()
        .ok_or_else(|| "Photo saliency ONNX session unavailable".to_owned())?;
    let shape = [1i64, 3, sz as i64, sz as i64];
    let mut raw_out = Vec::with_capacity(hw);
    sess.run_f32_single_into(c"input.1", &shape, &nchw, c"1959", &mut raw_out)?;
    if raw_out.len() < hw {
        return Err("Photo saliency output tensor truncated".to_owned());
    }
    let mut mask = Vec::with_capacity(hw);
    for &v in &raw_out[..hw] {
        mask.push(clean_saliency_alpha_u8(v));
    }
    Ok(mask)
}

#[allow(clippy::too_many_arguments)]
fn run_photo_matting<F>(
    spec: &AutoRemovalJobSpec,
    tmp_out: &Path,
    src_w: u32,
    src_h: u32,
    out_w: u32,
    out_h: u32,
    cancel: &AtomicBool,
    on_progress: &mut F,
) -> Result<(u32, u32, Vec<u8>), String>
where
    F: FnMut(AutoRemovalPhase, f32),
{
    let ow = out_w as usize;
    let oh = out_h as usize;
    let out_frame_bytes = ow * oh * 3;
    let orig_vf = if out_w == src_w && out_h == src_h {
        "setsar=1".to_owned()
    } else {
        format!("scale={out_w}:{out_h}:flags=lanczos,setsar=1")
    };

    // 1. Check reusable cached Photo `1024×1024` mask (`rmask_p3_<base_sig>.gray`) first so
    //    `Stroke`, `Feather`, and `Expand` edits skip ONNX completely (~15 ms total).
    let cached_mask = load_valid_photo_auto_removal_mask(&spec.source_path);
    let infer_stage: u8 = if cached_mask.is_some() || is_birefnet_lite_runtime_installed() {
        2
    } else {
        1
    };

    let birefnet_paths = if cached_mask.is_none() {
        let had = is_birefnet_lite_runtime_installed();
        match ensure_birefnet_lite_runtime_ready(cancel, |dl_pct| {
            if !had {
                let pct = map_auto_removal_progress(0, dl_pct);
                let exact = map_auto_removal_progress_tenths(0, dl_pct);
                on_progress(AutoRemovalPhase::DownloadingModel(pct), exact);
            }
        }) {
            Ok(paths) => Some(paths),
            Err(e) if e == "canceled" => return Err("canceled".to_owned()),
            Err(_) => None,
        }
    } else {
        None
    };

    if cancel.load(Ordering::Relaxed) {
        return Err("canceled".to_owned());
    }

    on_progress(
        AutoRemovalPhase::Processing(map_auto_removal_progress(infer_stage, 12.0)),
        map_auto_removal_progress_tenths(infer_stage, 12.0),
    );

    // 2. Single source photo decode into full-res RGB24 (zero 2nd ffmpeg spawn!).
    let out = hidden_ffmpeg()
        .args(["-v", "error", "-i"])
        .arg(&spec.source_path)
        .args([
            "-frames:v",
            "1",
            "-vf",
            &orig_vf,
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("decode photo rgb24: {e}"))?;
    if !out.status.success() || out.stdout.len() < out_frame_bytes {
        return Err("Failed to decode source image".to_owned());
    }
    let orig_rgb = &out.stdout[..out_frame_bytes];
    on_progress(
        AutoRemovalPhase::Processing(map_auto_removal_progress(infer_stage, 26.0)),
        map_auto_removal_progress_tenths(infer_stage, 26.0),
    );
    if cancel.load(Ordering::Relaxed) {
        return Err("canceled".to_owned());
    }

    let mut out_rgb = vec![0u8; out_frame_bytes];
    let mut out_rgba = vec![0u8; ow * oh * 4];

    // 3. Resolve `(mask_w, mask_h, mask_u8)`:
    //    (a) Reusable disk `1024×1024` mask cache ->
    //    (b) MIT `BiRefNet_lite_fp16.onnx` (`1024×1024`, 1:1 CapCut 10.1 parity) ->
    //    (c) Offline `u2netp.onnx` fallback if installed ->
    //    (d) Offline RVM fallback if installed ->
    //    (e) Deterministic border-saliency fallback.
    let resolved_mask: Option<(usize, usize, Vec<u8>)> = if let Some((mw, mh, bytes)) = cached_mask
    {
        Some((mw as usize, mh as usize, bytes))
    } else if let Some((ref dll, ref model)) = birefnet_paths {
        let sz = PHOTO_BIREFNET_INPUT_SIZE as usize;
        let mut rgb_1024 = Vec::with_capacity(sz * sz * 3);
        downscale_rgb24_bilinear(orig_rgb, ow, oh, sz, sz, &mut rgb_1024);
        if cancel.load(Ordering::Relaxed) {
            return Err("canceled".to_owned());
        }
        match infer_photo_birefnet_mask_with_progress(
            dll,
            model,
            rgb_1024,
            infer_stage,
            cancel,
            on_progress,
        ) {
            Ok(mask_u8) => {
                save_photo_auto_removal_mask(
                    &spec.source_path,
                    PHOTO_BIREFNET_INPUT_SIZE,
                    PHOTO_BIREFNET_INPUT_SIZE,
                    &mask_u8,
                );
                Some((sz, sz, mask_u8))
            }
            Err(e) if e == "canceled" => return Err("canceled".to_owned()),
            Err(_) => None,
        }
    } else {
        None
    }
    .or_else(|| {
        if !is_u2netp_runtime_installed() || cancel.load(Ordering::Relaxed) {
            return None;
        }
        let sz = PHOTO_SALIENCY_INPUT_SIZE as usize;
        let mut rgb_320 = Vec::with_capacity(sz * sz * 3);
        downscale_rgb24_bilinear(orig_rgb, ow, oh, sz, sz, &mut rgb_320);
        infer_photo_saliency_mask(&rvm_onnx_dll_path(), &u2netp_model_path(), &rgb_320)
            .ok()
            .map(|mask_u8| (sz, sz, mask_u8))
    })
    .or_else(|| {
        if !is_rvm_runtime_installed() || cancel.load(Ordering::Relaxed) {
            return None;
        }
        let (neural_w, neural_h) = compute_auto_removal_neural_dims(out_w, out_h);
        let (nw, nh) = (neural_w as usize, neural_h as usize);
        let ds = compute_auto_removal_neural_ds_ratio(neural_w, neural_h);
        let mut neural_rgb = Vec::with_capacity(nw * nh * 3);
        downscale_rgb24_bilinear(orig_rgb, ow, oh, nw, nh, &mut neural_rgb);
        let mut sess = RvmOnnxSession::open(
            &super::onnx_rvm::rvm_onnx_dll_path(),
            &super::onnx_rvm::rvm_model_path(),
        )
        .ok()?;
        let mut alpha_u8 = vec![0u8; nw * nh];
        for _ in 0..3 {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            sess.infer_alpha_u8(&neural_rgb, nw, nh, ds, &mut alpha_u8)
                .ok()?;
        }
        Some((nw, nh, alpha_u8))
    });

    if cancel.load(Ordering::Relaxed) {
        return Err("canceled".to_owned());
    }
    on_progress(
        AutoRemovalPhase::Processing(map_auto_removal_progress(infer_stage, 88.0)),
        map_auto_removal_progress_tenths(infer_stage, 88.0),
    );

    if let Some((mw, mh, mask_u8)) = resolved_mask {
        let mut scratch = MatteCompositeScratch::default();
        composite_matte_frame_u8_upsampled(
            orig_rgb,
            &mask_u8,
            mw,
            mh,
            ow,
            oh,
            spec.feather,
            spec.expand,
            spec.stroke,
            &mut scratch,
            &mut out_rgb,
            Some(&mut out_rgba),
        );
    } else {
        let fallback_alpha = compute_fallback_foreground_matte(orig_rgb, ow, oh);
        composite_matte_frame(
            orig_rgb,
            &fallback_alpha,
            ow,
            oh,
            spec.feather,
            spec.expand,
            spec.stroke,
            &mut out_rgb,
            Some(&mut out_rgba),
        );
    }

    on_progress(
        AutoRemovalPhase::Processing(map_auto_removal_progress(infer_stage, 94.0)),
        map_auto_removal_progress_tenths(infer_stage, 94.0),
    );

    // 4. Pure-Rust zero-process-spawn lossless RGBA PNG write (~2 ms vs ~150 ms ffmpeg spawn!).
    if !super::write_rgba_png(tmp_out, out_w, out_h, &out_rgba) {
        return Err("Pure-Rust PNG write failed".to_owned());
    }
    on_progress(AutoRemovalPhase::Processing(99), 99.9);
    Ok((out_w, out_h, out_rgba))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_removal_engine_processes_real_video_and_reuses_mask_cache() {
        let tmp_dir = std::env::temp_dir().join("alurstudio_rmbg_engine_test");
        let _ = std::fs::create_dir_all(&tmp_dir);
        let src_mp4 = tmp_dir.join("src_subject.mp4");
        let out_mp4 = tmp_dir.join("out_cutout.mp4");
        let out_mp4_2 = tmp_dir.join("out_cutout_feathered.mp4");
        let _ = std::fs::remove_file(&src_mp4);
        let _ = std::fs::remove_file(&out_mp4);
        let _ = std::fs::remove_file(&out_mp4_2);

        let base_sig = TimelineClip::auto_removal_base_signature(&src_mp4.to_string_lossy());
        let (gray_p, meta_p) = auto_removal_mask_paths(base_sig);
        let _ = std::fs::remove_file(&gray_p);
        let _ = std::fs::remove_file(&meta_p);

        // Generate a 0.35s 320x180 test clip: bright cyan backdrop + vivid red center subject box.
        let gen_status = hidden_ffmpeg()
            .args([
                "-y",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=c=#30D060:s=320x180:r=15:d=0.35,drawbox=x=110:y=35:w=100:h=130:color=#E03030:t=fill",
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
            ])
            .arg(&src_mp4)
            .status();
        if !gen_status.is_ok_and(|s| s.success()) {
            return; // ffmpeg unavailable
        }

        let cancel = AtomicBool::new(false);
        let mut phases = Vec::new();
        let spec = AutoRemovalJobSpec {
            source_path: src_mp4.clone(),
            output_path: out_mp4.clone(),
            is_photo: false,
            src_width: 320,
            src_height: 180,
            src_fps: 15.0,
            duration_secs: 0.35,
            feather: 0,
            expand: 0,
            stroke: AutoRemovalStrokeStyle::default(),
            max_long_edge: 640,
        };
        let done = execute_auto_removal_job(&spec, &cancel, |p| phases.push(p))
            .expect("auto removal video job must succeed");
        assert!(has_valid_auto_removal_cache(&done));
        assert!(
            phases
                .iter()
                .any(|p| matches!(p, AutoRemovalPhase::Processing(v) if *v >= 50)),
            "must report live integer progress phases: {phases:?}"
        );

        // If ONNX runtime was installed, verify `.gray` mask cache exists and accelerates re-composite.
        if is_rvm_runtime_installed() {
            let (meta, gpath) = load_valid_auto_removal_mask(&src_mp4)
                .expect("neural run must persist reusable .gray alpha mask cache");
            assert!(meta.frame_count >= 4);
            let mut frame0 = Vec::new();
            assert!(read_auto_removal_mask_frame(&meta, &gpath, 0, &mut frame0));
            assert_eq!(frame0.len(), (meta.mask_w * meta.mask_h) as usize);

            let mut spec2 = spec;
            spec2.output_path = out_mp4_2.clone();
            spec2.feather = 25;
            spec2.expand = 4;
            let done2 = execute_auto_removal_job(&spec2, &cancel, |_| {})
                .expect("mask-cache recomposite must succeed");
            assert!(has_valid_auto_removal_cache(&done2));
        }

        let _ = std::fs::remove_file(&src_mp4);
        let _ = std::fs::remove_file(&out_mp4);
        let _ = std::fs::remove_file(&out_mp4_2);
        let _ = std::fs::remove_file(&gray_p);
        let _ = std::fs::remove_file(&meta_p);
    }

    #[test]
    #[ignore = "Manual release benchmark driven by ALUR_BENCH_VIDEO and ALUR_BENCH_OUT"]
    fn bench_real_video_auto_removal_speed_and_recomposite() {
        let Ok(src_str) = std::env::var("ALUR_BENCH_VIDEO") else {
            return;
        };
        let Ok(out_str) = std::env::var("ALUR_BENCH_OUT") else {
            return;
        };
        let src_path = PathBuf::from(&src_str);
        let out_path = PathBuf::from(&out_str);
        let out_path_2 = out_path.with_file_name("bench_recomp.mp4");
        let base_sig = TimelineClip::auto_removal_base_signature(&src_path.to_string_lossy());
        let (gray_p, meta_p) = auto_removal_mask_paths(base_sig);
        let _ = std::fs::remove_file(&out_path);
        let _ = std::fs::remove_file(&out_path_2);
        let _ = std::fs::remove_file(&gray_p);
        let _ = std::fs::remove_file(&meta_p);

        let cancel = AtomicBool::new(false);
        let spec = AutoRemovalJobSpec {
            source_path: src_path.clone(),
            output_path: out_path.clone(),
            is_photo: false,
            src_width: 0,
            src_height: 0,
            src_fps: 0.0,
            duration_secs: 0.0,
            feather: 0,
            expand: 0,
            stroke: AutoRemovalStrokeStyle::default(),
            max_long_edge: AUTO_REMOVAL_OUTPUT_MAX_LONG_EDGE,
        };

        let t0 = std::time::Instant::now();
        let done1 = execute_auto_removal_job(&spec, &cancel, |_| {})
            .expect("cold parallel auto removal must succeed");
        let cold_secs = t0.elapsed().as_secs_f64();
        let (meta, _) = load_valid_auto_removal_mask(&src_path)
            .expect("mask cache must exist after cold run");
        println!(
            "BENCH_COLD: {:.2}s | frames={} | {:.1} FPS | out={}",
            cold_secs,
            meta.frame_count,
            meta.frame_count as f64 / cold_secs,
            done1.display()
        );

        let mut spec2 = spec;
        spec2.output_path = out_path_2;
        spec2.feather = 12;
        spec2.expand = 2;
        let t1 = std::time::Instant::now();
        let done2 = execute_auto_removal_job(&spec2, &cancel, |_| {})
            .expect("warm mask-cache recomposite must succeed");
        let warm_secs = t1.elapsed().as_secs_f64();
        println!(
            "BENCH_WARM: {:.2}s | frames={} | {:.1} FPS | out={}",
            warm_secs,
            meta.frame_count,
            meta.frame_count as f64 / warm_secs,
            done2.display()
        );
    }

    #[test]
    #[ignore = "Manual release parity check driven by ALUR_PHOTO_SRC and ALUR_PHOTO_OUT"]
    fn verify_real_photo_auto_removal_parity() {
        let Ok(src_str) = std::env::var("ALUR_PHOTO_SRC") else {
            return;
        };
        let Ok(out_str) = std::env::var("ALUR_PHOTO_OUT") else {
            return;
        };
        let src_path = PathBuf::from(&src_str);
        let out_path = PathBuf::from(&out_str);
        let base_sig = TimelineClip::auto_removal_base_signature(&src_path.to_string_lossy());
        let (gray_p, meta_p) = auto_removal_photo_mask_paths(base_sig);
        let _ = std::fs::remove_file(&out_path);
        let _ = std::fs::remove_file(&gray_p);
        let _ = std::fs::remove_file(&meta_p);

        let cancel = AtomicBool::new(false);
        let spec = AutoRemovalJobSpec {
            source_path: src_path.clone(),
            output_path: out_path.clone(),
            is_photo: true,
            src_width: 0,
            src_height: 0,
            src_fps: 30.0,
            duration_secs: 5.0,
            feather: 0,
            expand: 0,
            stroke: AutoRemovalStrokeStyle::default(),
            max_long_edge: AUTO_REMOVAL_OUTPUT_MAX_LONG_EDGE,
        };
        let t0 = std::time::Instant::now();
        let outcome = execute_auto_removal_job_detailed_with_photo(&spec, &cancel, |_, _| {})
            .expect("real photo auto removal must succeed");
        let cold_secs = t0.elapsed().as_secs_f64();
        let (w, h, rgba) = outcome.photo_rgba.expect("photo_rgba returned");
        let fg_pct = rgba.chunks_exact(4).filter(|px| px[3] >= 128).count() as f64
            / ((w * h) as f64)
            * 100.0;
        println!(
            "PHOTO_COLD: {:.2}s | {}x{} | fg={:.2}% | out={}",
            cold_secs,
            w,
            h,
            fg_pct,
            outcome.path.display()
        );
    }
}
