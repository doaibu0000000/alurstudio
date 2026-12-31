//! CapCut 10.0 `Audio > Basic > Reduce noise` (`SoundEditSettingSubView.qml:755-788` /
//! `CCAudioNoiseFilter`) background neural audio denoiser worker.
//!
//! Runs our zero-dependency local `gtcrn_simple.onnx` stereo-preserving denoiser (falling back
//! cleanly to `REDUCE_NOISE_FFMPEG_FALLBACK_AF` when offline without ONNX models), caches the
//! denoised 48 kHz stereo PCM WAV + waveform peaks keyed by `clip.reduce_noise_signature`, stacks
//! cleanly on top of `Enhance voice` when both are enabled, and refreshes live playback seamlessly.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

use capcut_core::editor::MediaAssetKind;
use eframe::egui;
use timeline::{EditorWorkspaceState, REDUCE_NOISE_FFMPEG_FALLBACK_AF};

use super::enhance_voice_worker::enhance_voice_cache_path;
use super::onnx_enhance_voice::render_neural_reduce_noise_with_cancel;
use super::playback::start_timeline_playback_engine;
use super::EditorUiState;

/// Asynchronous completion event emitted by a background `Reduce noise` worker.
#[derive(Debug, Clone)]
pub(crate) enum ReduceNoiseAsyncEvent {
    Ready {
        clip_id: u64,
        sig: u64,
        output_path: PathBuf,
        waveform_peaks: Vec<f32>,
    },
    Failed {
        clip_id: u64,
        sig: u64,
    },
}

/// Per-project content-addressed on-disk cache directory for `Reduce noise` WAV clips.
#[must_use]
pub(crate) fn reduce_noise_cache_dir() -> PathBuf {
    super::project_cache_subdir("ReduceNoise")
}

/// Deterministic cached WAV path for a `Reduce noise` signature.
#[must_use]
pub(crate) fn reduce_noise_cache_path(sig: u64) -> PathBuf {
    reduce_noise_cache_dir().join(format!("rnoise_{sig:016x}.wav"))
}

fn is_valid_cached_wav(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() > 44)
}

/// Offline FFmpeg broadband noise reduction fallback (`highpass=f=55,afftdn=nr=18:nf=-38:tn=1`).
pub(crate) fn render_reduce_noise_ffmpeg_fallback(
    source_path: &Path,
    trim_in_secs: f64,
    duration_secs: f64,
    output_wav: &Path,
    cancel: &AtomicBool,
) -> Result<PathBuf, String> {
    if is_valid_cached_wav(output_wav) {
        return Ok(output_wav.to_path_buf());
    }
    if cancel.load(Ordering::Relaxed) {
        return Err("cancelled".to_owned());
    }
    if let Some(parent) = output_wav.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let dur = duration_secs.max(0.05);
    let ss_arg = format!("{:.3}", trim_in_secs.max(0.0));
    let t_arg = format!("{dur:.3}");
    let tmp_wav = output_wav.with_file_name(format!(
        "{}.tmp_{}.wav",
        output_wav
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("rnoise"),
        std::process::id()
    ));
    let _ = std::fs::remove_file(&tmp_wav);

    let status = media::hidden_ffmpeg()
        .args(["-hide_banner", "-loglevel", "error", "-y", "-ss", &ss_arg, "-t", &t_arg, "-i"])
        .arg(source_path)
        .args([
            "-vn",
            "-af",
            REDUCE_NOISE_FFMPEG_FALLBACK_AF,
            "-ar",
            "48000",
            "-ac",
            "2",
            "-c:a",
            "pcm_s16le",
        ])
        .arg(&tmp_wav)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("ffmpeg reduce_noise fallback: {e}"))?;
    if cancel.load(Ordering::Relaxed) {
        let _ = std::fs::remove_file(&tmp_wav);
        return Err("cancelled".to_owned());
    }
    if !status.success() || !is_valid_cached_wav(&tmp_wav) {
        let _ = std::fs::remove_file(&tmp_wav);
        return Err(format!("ffmpeg reduce_noise fallback exited {status}"));
    }
    let _ = std::fs::remove_file(output_wav);
    std::fs::rename(&tmp_wav, output_wav)
        .map_err(|e| format!("commit reduce_noise fallback wav: {e}"))?;
    Ok(output_wav.to_path_buf())
}

/// Coordinates per-clip `Audio > Basic > Reduce noise` real-time local denoising every frame:
/// drains completed jobs, reuses cached WAVs instantly, stacks cleanly on top of `Enhance voice`
/// when both are enabled, cancels stale jobs when unchecked/deleted, and refreshes live playback.
pub(super) fn sync_and_poll_reduce_noise(
    ctx: &egui::Context,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
) {
    // 1. Drain async worker events.
    let mut any_ready = false;
    let mut pending = Vec::new();
    if let Some(rx) = ui_state.reduce_noise_rx.as_ref() {
        while let Ok(ev) = rx.try_recv() {
            pending.push(ev);
        }
    }
    for ev in pending {
        match ev {
            ReduceNoiseAsyncEvent::Ready {
                clip_id,
                sig,
                output_path,
                waveform_peaks,
            } => {
                ui_state.reduce_noise_cache.insert(sig, output_path);
                ui_state.reduce_noise_failed.remove(&clip_id);
                if !waveform_peaks.is_empty() {
                    ui_state.reduce_noise_waveforms.insert(sig, waveform_peaks);
                }
                let matches = ui_state
                    .reduce_noise_in_flight
                    .get(&clip_id)
                    .is_some_and(|(cur_sig, _)| *cur_sig == sig);
                if matches {
                    ui_state.reduce_noise_in_flight.remove(&clip_id);
                    any_ready = true;
                }
            }
            ReduceNoiseAsyncEvent::Failed { clip_id, sig } => {
                let matches = ui_state
                    .reduce_noise_in_flight
                    .get(&clip_id)
                    .is_some_and(|(cur_sig, _)| *cur_sig == sig);
                if matches {
                    ui_state.reduce_noise_in_flight.remove(&clip_id);
                    ui_state.reduce_noise_failed.insert(clip_id, sig);
                }
            }
        }
    }

    // 2. Collect clips requiring active Reduce noise and cancel stale jobs.
    let mut wanted: HashSet<u64> = HashSet::new();
    let mut to_spawn: Vec<(u64, u64, PathBuf, f64, f64)> = Vec::new();

    for clip in &state.timeline_clips {
        if !clip.quick_tools.reduce_noise {
            continue;
        }
        let Some(asset) = state.media_by_id(clip.media_id) else {
            continue;
        };
        if !matches!(asset.kind, MediaAssetKind::Audio | MediaAssetKind::Video) {
            continue;
        }
        wanted.insert(clip.id);
        let sig = clip.reduce_noise_signature(&asset.path);

        if let Some(cached) = ui_state.reduce_noise_cache.get(&sig) {
            if is_valid_cached_wav(cached) {
                ui_state.reduce_noise_failed.remove(&clip.id);
                if let Some((_, flag)) = ui_state.reduce_noise_in_flight.remove(&clip.id) {
                    flag.store(true, Ordering::Relaxed);
                }
                continue;
            }
        }

        if ui_state.reduce_noise_failed.get(&clip.id) == Some(&sig) {
            continue;
        }

        if let Some((cur_sig, flag)) = ui_state.reduce_noise_in_flight.get(&clip.id) {
            if *cur_sig == sig {
                continue;
            }
            flag.store(true, Ordering::Relaxed);
            ui_state.reduce_noise_in_flight.remove(&clip.id);
        }

        // If `Enhance voice` is also active on this clip, wait for its WAV so both stack cleanly.
        let (src_path, trim_in, dur) =
            if clip.quick_tools.enhance_voice && clip.active_enhance_voice_filter().is_some() {
                let enh_sig = clip.enhance_voice_signature(&asset.path);
                let enh_wav = ui_state
                    .enhance_voice_cache
                    .get(&enh_sig)
                    .cloned()
                    .unwrap_or_else(|| enhance_voice_cache_path(enh_sig));
                if !is_valid_cached_wav(&enh_wav) {
                    continue;
                }
                (enh_wav, 0.0, clip.duration_secs())
            } else {
                let p = PathBuf::from(&asset.path);
                if !p.is_file() {
                    continue;
                }
                (p, clip.trim_in_secs, clip.duration_secs())
            };

        to_spawn.push((clip.id, sig, src_path, trim_in, dur));
    }

    let stale_ids: Vec<u64> = ui_state
        .reduce_noise_in_flight
        .keys()
        .copied()
        .filter(|cid| !wanted.contains(cid))
        .collect();
    for cid in stale_ids {
        if let Some((_, flag)) = ui_state.reduce_noise_in_flight.remove(&cid) {
            flag.store(true, Ordering::Relaxed);
        }
    }
    ui_state
        .reduce_noise_failed
        .retain(|cid, _| wanted.contains(cid));

    // 3. Spawn background denoiser workers.
    if !to_spawn.is_empty() {
        if ui_state.reduce_noise_tx.is_none() || ui_state.reduce_noise_rx.is_none() {
            let (tx, rx) = mpsc::channel();
            ui_state.reduce_noise_tx = Some(tx);
            ui_state.reduce_noise_rx = Some(rx);
        }
        if let Some(tx) = ui_state.reduce_noise_tx.clone() {
            for (clip_id, sig, src_path, trim_in, dur) in to_spawn {
                let cancel = Arc::new(AtomicBool::new(false));
                ui_state
                    .reduce_noise_in_flight
                    .insert(clip_id, (sig, Arc::clone(&cancel)));
                let out_wav = reduce_noise_cache_path(sig);
                let cache_scope = super::active_project_cache_scope();
                let tx_job = tx.clone();
                let ctx_job = ctx.clone();
                std::thread::spawn(move || {
                    super::pin_worker_thread_cache_scope(&cache_scope);
                    let res = if is_valid_cached_wav(&out_wav) {
                        Ok(out_wav.clone())
                    } else {
                        match render_neural_reduce_noise_with_cancel(
                            &src_path,
                            trim_in,
                            dur,
                            &out_wav,
                            &cancel,
                        ) {
                            Ok(p) => Ok(p),
                            Err(_) if cancel.load(Ordering::Relaxed) => Err("cancelled".to_owned()),
                            Err(_) => render_reduce_noise_ffmpeg_fallback(
                                &src_path,
                                trim_in,
                                dur,
                                &out_wav,
                                &cancel,
                            ),
                        }
                    };
                    if cancel.load(Ordering::Relaxed) {
                        return;
                    }
                    match res {
                        Ok(wav_path) => {
                            let peaks = audio::extract_audio_waveform_peaks(&wav_path);
                            let _ = tx_job.send(ReduceNoiseAsyncEvent::Ready {
                                clip_id,
                                sig,
                                output_path: wav_path,
                                waveform_peaks: peaks,
                            });
                        }
                        Err(_) => {
                            let _ = tx_job.send(ReduceNoiseAsyncEvent::Failed { clip_id, sig });
                        }
                    }
                    ctx_job.request_repaint();
                });
            }
        }
    }

    if !ui_state.reduce_noise_in_flight.is_empty() {
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    }

    if any_ready {
        if state.is_playing && ui_state.timeline_playback.is_some() {
            start_timeline_playback_engine(state, ui_state, ctx);
        }
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::onnx_enhance_voice::read_pcm16_wav_stereo;

    fn rms_window(samples: &[f32], start: usize, end: usize) -> f32 {
        let s = start.min(samples.len());
        let e = end.min(samples.len());
        if e <= s {
            return 0.0;
        }
        let sum_sq: f64 = samples[s..e].iter().map(|&x| f64::from(x) * f64::from(x)).sum();
        (sum_sq / ((e - s) as f64)).sqrt() as f32
    }

    #[test]
    fn real_reduce_noise_attenuates_background_noise_while_preserving_valid_48k_stereo_wav() {
        let tmp = std::env::temp_dir().join(format!("alurstudio_rnoise_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp);
        let src_wav = tmp.join("noisy_clip.wav");
        let out_wav = tmp.join("denoised_clip.wav");
        let fb_wav = tmp.join("fallback_clip.wav");
        let _ = std::fs::remove_file(&src_wav);
        let _ = std::fs::remove_file(&out_wav);
        let _ = std::fs::remove_file(&fb_wav);

        // 1.5s stereo noisy fixture: 0.7s pure pink noise + 0.8s 440 Hz tone buried in pink noise.
        let status = media::hidden_ffmpeg()
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "anoisesrc=color=pink:amplitude=0.08:sample_rate=48000:duration=1.5",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:sample_rate=48000:duration=0.8",
                "-filter_complex",
                "[1:a]adelay=700|700[sig];[0:a][sig]amix=inputs=2:duration=first:normalize=0,aformat=channel_layouts=stereo",
                "-c:a",
                "pcm_s16le",
            ])
            .arg(&src_wav)
            .status()
            .expect("spawn ffmpeg noisy fixture");
        assert!(status.success(), "ffmpeg noisy fixture must succeed");

        let cancel = AtomicBool::new(false);
        let res = render_neural_reduce_noise_with_cancel(&src_wav, 0.0, 1.5, &out_wav, &cancel)
            .or_else(|_| render_reduce_noise_ffmpeg_fallback(&src_wav, 0.0, 1.5, &out_wav, &cancel))
            .expect("reduce noise render must succeed");
        assert_eq!(res, out_wav);
        assert!(is_valid_cached_wav(&out_wav));

        let (_, src_l, _) = read_pcm16_wav_stereo(&src_wav).expect("read src");
        let (sr_out, dst_l, _) = read_pcm16_wav_stereo(&out_wav).expect("read dst");
        assert_eq!(sr_out, 48_000);
        // Noise-only window (`0.15s..0.60s`): denoiser must suppress noise floor noticeably (> 6 dB).
        let noise_before = rms_window(&src_l, 7_200, 28_800).max(1e-6);
        let noise_after = rms_window(&dst_l, 7_200, 28_800).max(1e-6);
        let attenuation_db = 20.0 * (noise_before / noise_after).log10();
        assert!(
            attenuation_db > 6.0,
            "Reduce noise must attenuate stationary noise floor by > 6 dB (got {attenuation_db:.2} dB)"
        );

        let peaks = audio::extract_audio_waveform_peaks(&out_wav);
        assert!(!peaks.is_empty());

        // Also exercise FFmpeg fallback path cleanly.
        let fb = render_reduce_noise_ffmpeg_fallback(&src_wav, 0.0, 1.5, &fb_wav, &cancel)
            .expect("FFmpeg fallback must succeed");
        assert!(is_valid_cached_wav(&fb));

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
