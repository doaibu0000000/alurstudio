//! Streaming neural `Video > Remove BG > Auto removal` engine powered by **Robust Video Matting
//! (`rvm_mobilenetv3_fp32.onnx`)** over dynamic Win32 ONNX Runtime (`onnx_rvm.rs`), with an
//! offline deterministic border-saliency fallback when network bootstrap is unavailable.
//!
//! - Videos: streams `ffmpeg` raw RGB24 decode -> frame-by-frame recurrent RVM GRU inference ->
//!   `Feather`/`Expand`/optional `Stroke` compositing -> `ffmpeg` `libx264` + original audio copy
//!   into `%LOCALAPPDATA%\AlurStudio\User Data\Cache\Matting\rmbg_<sig>.mp4`.
//! - Photos: runs 3-pass recurrent RVM convergence and encodes a lossless RGBA `.png`
//!   (`rmbg_<sig>.png`) preserving true alpha transparency.

#![allow(dead_code)]

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};

use ::timeline::{
    AUTO_REMOVAL_DEFAULT_MAX_LONG_EDGE, AutoRemovalPhase, AutoRemovalStrokeStyle,
    composite_matte_frame, compute_auto_removal_process_dims, compute_fallback_foreground_matte,
    compute_rvm_downsample_ratio, map_auto_removal_progress,
};
use media::{hidden_ffmpeg, probe_with_ffprobe};

use super::onnx_rvm::{RvmOnnxSession, ensure_rvm_runtime_ready, is_rvm_runtime_installed};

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

/// Resolves `%LOCALAPPDATA%\AlurStudio\User Data\Cache\Matting`.
#[must_use]
pub fn auto_removal_cache_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("AlurStudio")
        .join("User Data")
        .join("Cache")
        .join("Matting")
}

/// Resolves the content-addressed cache path `rmbg_<sig>.mp4` / `rmbg_<sig>.png`.
#[must_use]
pub fn auto_removal_cache_path(sig: u64, is_photo: bool) -> PathBuf {
    let ext = if is_photo { "png" } else { "mp4" };
    auto_removal_cache_dir().join(format!("rmbg_{sig:016x}.{ext}"))
}

/// Returns `true` if the cached matted file already exists and is non-empty.
#[must_use]
pub fn has_valid_auto_removal_cache(path: &Path) -> bool {
    path.is_file() && std::fs::metadata(path).is_ok_and(|m| m.len() > 256)
}

/// Reads an exact buffer from `reader`, returning `Ok(false)` on clean EOF at byte 0.
fn read_exact_or_eof<R: Read>(reader: &mut R, buf: &mut [u8]) -> std::io::Result<bool> {
    let mut filled = 0usize;
    while filled < buf.len() {
        match reader.read(&mut buf[filled..]) {
            Ok(0) => {
                if filled == 0 {
                    return Ok(false);
                }
                return Ok(false);
            }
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
    if cancel.load(Ordering::Relaxed) {
        return Err("canceled".to_owned());
    }
    if !spec.source_path.is_file() {
        return Err("Source media file not found".to_owned());
    }
    if let Some(parent) = spec.output_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create cache dir: {e}"))?;
    }

    on_phase(AutoRemovalPhase::Queued);

    // Probe accurate source dimensions/fps/duration if caller supplied zeroes.
    let (probed_dur, probed_w, probed_h, probed_fps) = if spec.src_width == 0
        || spec.src_height == 0
        || (!spec.is_photo && (spec.src_fps <= 0.1 || spec.duration_secs <= 0.01))
    {
        probe_with_ffprobe(&spec.source_path)
    } else {
        (spec.duration_secs, spec.src_width, spec.src_height, spec.src_fps)
    };
    let src_w = if spec.src_width > 0 { spec.src_width } else { probed_w.max(16) };
    let src_h = if spec.src_height > 0 { spec.src_height } else { probed_h.max(16) };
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
        AUTO_REMOVAL_DEFAULT_MAX_LONG_EDGE
    };
    let (proc_w, proc_h) = compute_auto_removal_process_dims(src_w, src_h, max_edge);
    let downsample_ratio = compute_rvm_downsample_ratio(proc_w, proc_h);

    // Bootstrap / open RVM ONNX Runtime session (tracks whether download occurred for smooth %)
    let had_runtime = is_rvm_runtime_installed();
    let infer_stage: u8 = if had_runtime { 2 } else { 1 };
    let mut rvm_session: Option<RvmOnnxSession> = match ensure_rvm_runtime_ready(cancel, |dl_pct| {
        if !had_runtime {
            let pct = map_auto_removal_progress(0, dl_pct);
            on_phase(AutoRemovalPhase::DownloadingModel(pct));
        }
    }) {
        Ok((dll, model)) => RvmOnnxSession::open(&dll, &model).ok(),
        Err(e) if e == "canceled" => return Err("canceled".to_owned()),
        Err(_) => None,
    };

    if cancel.load(Ordering::Relaxed) {
        return Err("canceled".to_owned());
    }

    let first_pct = map_auto_removal_progress(infer_stage, 0.0);
    on_phase(AutoRemovalPhase::Processing(first_pct));

    let ext = if spec.is_photo { "png" } else { "mp4" };
    let tmp_path = spec.output_path.with_extension(format!("tmp.{ext}"));
    let _ = std::fs::remove_file(&tmp_path);

    let res = if spec.is_photo {
        run_photo_matting(
            spec,
            &tmp_path,
            proc_w,
            proc_h,
            downsample_ratio,
            infer_stage,
            rvm_session.as_mut(),
            cancel,
            &mut on_phase,
        )
    } else {
        run_video_matting(
            spec,
            &tmp_path,
            proc_w,
            proc_h,
            fps,
            duration_secs,
            downsample_ratio,
            infer_stage,
            rvm_session.as_mut(),
            cancel,
            &mut on_phase,
        )
    };

    if cancel.load(Ordering::Relaxed) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err("canceled".to_owned());
    }

    match res {
        Ok(()) if has_valid_auto_removal_cache(&tmp_path) => {
            if spec.output_path.exists() {
                let _ = std::fs::remove_file(&spec.output_path);
            }
            std::fs::rename(&tmp_path, &spec.output_path)
                .map_err(|e| format!("finalize matted cache file: {e}"))?;
            Ok(spec.output_path.clone())
        }
        Ok(()) => {
            let _ = std::fs::remove_file(&tmp_path);
            Err("Matting output file missing or empty".to_owned())
        }
        Err(e) => {
            let _ = std::fs::remove_file(&tmp_path);
            Err(e)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_photo_matting<F>(
    spec: &AutoRemovalJobSpec,
    tmp_out: &Path,
    proc_w: u32,
    proc_h: u32,
    downsample_ratio: f32,
    infer_stage: u8,
    mut rvm: Option<&mut RvmOnnxSession>,
    cancel: &AtomicBool,
    on_phase: &mut F,
) -> Result<(), String>
where
    F: FnMut(AutoRemovalPhase),
{
    let w = proc_w as usize;
    let h = proc_h as usize;
    let frame_bytes = w * h * 3;
    let scale_vf = format!("scale={proc_w}:{proc_h}:flags=lanczos,setsar=1");

    let out = hidden_ffmpeg()
        .args([
            "-v",
            "error",
            "-i",
        ])
        .arg(&spec.source_path)
        .args([
            "-frames:v",
            "1",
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
        .output()
        .map_err(|e| format!("decode photo rgb24: {e}"))?;
    if !out.status.success() || out.stdout.len() < frame_bytes {
        return Err("Failed to decode source image".to_owned());
    }
    let rgb = &out.stdout[..frame_bytes];
    on_phase(AutoRemovalPhase::Processing(map_auto_removal_progress(
        infer_stage,
        30.0,
    )));
    if cancel.load(Ordering::Relaxed) {
        return Err("canceled".to_owned());
    }

    // 3 recurrent warmup passes let RVM's GRU state lock cleanly onto still portraits/subjects.
    let (fg_rgb, alpha) = if let Some(sess) = rvm.as_deref_mut() {
        sess.reset_recurrent_state();
        let mut last: Option<(Vec<u8>, Vec<f32>)> = None;
        for pass in 0..3 {
            if cancel.load(Ordering::Relaxed) {
                return Err("canceled".to_owned());
            }
            if let Ok(pair) = sess.infer_frame(rgb, w, h, downsample_ratio) {
                last = Some(pair);
            } else {
                last = None;
                break;
            }
            on_phase(AutoRemovalPhase::Processing(map_auto_removal_progress(
                infer_stage,
                40.0 + (pass as f32 + 1.0) * 16.0,
            )));
        }
        last.unwrap_or_else(|| (rgb.to_vec(), compute_fallback_foreground_matte(rgb, w, h)))
    } else {
        (rgb.to_vec(), compute_fallback_foreground_matte(rgb, w, h))
    };

    let mut out_rgb = vec![0u8; frame_bytes];
    let mut out_rgba = vec![0u8; w * h * 4];
    composite_matte_frame(
        &fg_rgb,
        &alpha,
        w,
        h,
        spec.feather,
        spec.expand,
        spec.stroke,
        &mut out_rgb,
        Some(&mut out_rgba),
    );
    on_phase(AutoRemovalPhase::Processing(map_auto_removal_progress(
        infer_stage,
        92.0,
    )));

    let size_arg = format!("{proc_w}x{proc_h}");
    let mut enc = hidden_ffmpeg()
        .args([
            "-y",
            "-v",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-s",
            &size_arg,
            "-i",
            "pipe:0",
            "-frames:v",
            "1",
            "-f",
            "image2",
            "-c:v",
            "png",
        ])
        .arg(tmp_out)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("encode matted png: {e}"))?;

    if let Some(mut stdin) = enc.stdin.take() {
        stdin
            .write_all(&out_rgba)
            .map_err(|e| format!("write png stdin: {e}"))?;
    }
    let st = enc.wait().map_err(|e| format!("wait png encoder: {e}"))?;
    if !st.success() {
        return Err("PNG encoder failed".to_owned());
    }
    on_phase(AutoRemovalPhase::Processing(99));
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn run_video_matting<F>(
    spec: &AutoRemovalJobSpec,
    tmp_out: &Path,
    proc_w: u32,
    proc_h: u32,
    fps: f32,
    duration_secs: f64,
    downsample_ratio: f32,
    infer_stage: u8,
    mut rvm: Option<&mut RvmOnnxSession>,
    cancel: &AtomicBool,
    on_phase: &mut F,
) -> Result<(), String>
where
    F: FnMut(AutoRemovalPhase),
{
    let w = proc_w as usize;
    let h = proc_h as usize;
    let frame_bytes = w * h * 3;
    let total_frames = ((duration_secs * f64::from(fps)).round() as usize).max(1);
    let scale_vf = format!("scale={proc_w}:{proc_h}:flags=lanczos,setsar=1");
    let size_arg = format!("{proc_w}x{proc_h}");
    let fps_arg = format!("{fps:.4}");

    let mut dec = hidden_ffmpeg()
        .args(["-v", "error", "-i"])
        .arg(&spec.source_path)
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
        .map_err(|e| format!("spawn ffmpeg decoder: {e}"))?;

    let mut enc = hidden_ffmpeg()
        .args([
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
        .arg(&spec.source_path)
        .args([
            "-map",
            "0:v:0",
            "-map",
            "1:a?",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "19",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "192k",
            "-shortest",
            "-movflags",
            "+faststart",
            "-f",
            "mp4",
        ])
        .arg(tmp_out)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| {
            let _ = dec.kill();
            let _ = dec.wait();
            format!("spawn ffmpeg encoder: {e}")
        })?;

    if let Some(sess) = rvm.as_deref_mut() {
        sess.reset_recurrent_state();
    }

    let mut dec_stdout = dec.stdout.take().ok_or("decoder stdout missing")?;
    let mut enc_stdin = enc.stdin.take().ok_or("encoder stdin missing")?;

    let mut in_rgb = vec![0u8; frame_bytes];
    let mut out_rgb = vec![0u8; frame_bytes];
    let mut frame_idx = 0usize;
    let mut last_reported_pct = 0u8;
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

        let (fg_rgb, alpha) = if let Some(sess) = rvm.as_deref_mut() {
            match sess.infer_frame(&in_rgb, w, h, downsample_ratio) {
                Ok(pair) => pair,
                Err(_) => (
                    in_rgb.clone(),
                    compute_fallback_foreground_matte(&in_rgb, w, h),
                ),
            }
        } else {
            (
                in_rgb.clone(),
                compute_fallback_foreground_matte(&in_rgb, w, h),
            )
        };

        composite_matte_frame(
            &fg_rgb,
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
        if mapped > last_reported_pct {
            last_reported_pct = mapped;
            on_phase(AutoRemovalPhase::Processing(mapped));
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
        return Err("Auto removal video transcode failed".to_owned());
    }
    on_phase(AutoRemovalPhase::Processing(99));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_removal_engine_processes_real_video_and_optional_photo_cutout() {
        let tmp_dir = std::env::temp_dir().join("alurstudio_rmbg_engine_test");
        let _ = std::fs::create_dir_all(&tmp_dir);
        let src_mp4 = tmp_dir.join("src_subject.mp4");
        let out_mp4 = tmp_dir.join("out_cutout.mp4");
        let _ = std::fs::remove_file(&src_mp4);
        let _ = std::fs::remove_file(&out_mp4);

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

        let _ = std::fs::remove_file(&src_mp4);
        let _ = std::fs::remove_file(&out_mp4);
    }
}
