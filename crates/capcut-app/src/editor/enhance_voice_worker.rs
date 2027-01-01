//! CapCut 10.0 `Audio > Basic > Enhance voice` (`VocalBeautifyViewModel` / `SoundEditSettingSubView.qml`)
//! real background FFmpeg studio-voice DSP processor.
//!
//! Spawns a hidden `ffmpeg` pipeline applying high-pass pop/rumble removal, adaptive spectral
//! denoising (`afftdn`), boxy-room EQ cut, vocal presence & air shelving, broadcast speech
//! compression (`acompressor`), and brickwall limiting (`alimiter`) scaled by `Intensity`
//! (`0 / 25 / 50 / 75 / 100`, default `75`).
//!
//! Streams live 1-decimal progress (`0.0..=99.9%` -> Inspector `"Enhancing voice... XX.X%"`,
//! Timeline clip pill `"Enhancing voice... XX.X%"`, and Player header Task Center
//! `"Applying 1 feature... v"` -> `"Enhance voice applied v"`), caches the rendered 48 kHz
//! stereo PCM WAV + waveform peaks keyed by `clip.enhance_voice_signature(&asset.path)`, and
//! refreshes live playback cleanly on completion.

use std::collections::HashSet;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

use capcut_core::editor::MediaAssetKind;
use eframe::egui;
use timeline::EditorWorkspaceState;

use super::onnx_enhance_voice::render_neural_enhance_voice_with_progress;
use super::playback::start_timeline_playback_engine;
use super::EditorUiState;

/// Asynchronous event emitted by a background `Enhance voice` FFmpeg worker.
#[derive(Debug, Clone)]
pub(crate) enum EnhanceVoiceAsyncEvent {
    Progress {
        clip_id: u64,
        sig: u64,
        pct: f32,
    },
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

/// Per-project content-addressed on-disk cache directory for enhanced voice WAV clips.
#[must_use]
pub(crate) fn enhance_voice_cache_dir() -> PathBuf {
    super::project_cache_subdir("EnhanceVoice")
}

/// Deterministic cached WAV path for an `Enhance voice` signature.
#[must_use]
pub(crate) fn enhance_voice_cache_path(sig: u64) -> PathBuf {
    enhance_voice_cache_dir().join(format!("enhv_{sig:016x}.wav"))
}

/// Deterministic intensity-independent cached 2-stem WAV paths `(vocal_studio, background)`
/// keyed by `clip.enhance_voice_stem_signature(&asset.path)` so sliding `Intensity` across
/// `0/25/50/75/100` re-mixes in `< 5ms` without re-running neural separation.
#[must_use]
pub(crate) fn enhance_voice_stem_paths(stem_sig: u64) -> (PathBuf, PathBuf) {
    let dir = enhance_voice_cache_dir();
    (
        dir.join(format!("stem_{stem_sig:016x}_vocal.wav")),
        dir.join(format!("stem_{stem_sig:016x}_bg.wav")),
    )
}

/// Parses `out_time_us=<microseconds>` (or `out_time_ms=<microseconds>`) from FFmpeg `-progress pipe:2`.
#[must_use]
pub(crate) fn parse_ffmpeg_progress_out_time_us(line: &str) -> Option<i64> {
    let trimmed = line.trim();
    let rest = trimmed
        .strip_prefix("out_time_us=")
        .or_else(|| trimmed.strip_prefix("out_time_ms="))?;
    let val = rest.trim().parse::<i64>().ok()?;
    (val >= 0).then_some(val)
}

fn is_valid_cached_wav(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() > 44)
}

/// Runs FFmpeg studio-voice enhancement on `source_path` over `[trim_in_secs, trim_in_secs + duration_secs]`
/// into a 48 kHz stereo PCM WAV at `output_wav`, streaming real progress (`0.0..=99.0%`).
pub(crate) fn render_enhanced_voice_wav_with_progress<F>(
    source_path: &Path,
    trim_in_secs: f64,
    duration_secs: f64,
    filter_graph: &str,
    output_wav: &Path,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(f32),
{
    if is_valid_cached_wav(output_wav) {
        on_progress(99.0);
        return Ok(output_wav.to_path_buf());
    }
    if let Some(parent) = output_wav.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let dur = duration_secs.max(0.05);
    let ss_arg = format!("{:.3}", trim_in_secs.max(0.0));
    let t_arg = format!("{dur:.3}");
    let tmp_name = format!(
        "{}.tmp_{}.wav",
        output_wav
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("enhv"),
        std::process::id()
    );
    let tmp_wav = output_wav.with_file_name(tmp_name);
    let _ = std::fs::remove_file(&tmp_wav);

    let mut child = media::hidden_ffmpeg()
        .args(["-hide_banner", "-nostats", "-y", "-ss", &ss_arg, "-t", &t_arg, "-i"])
        .arg(source_path)
        .args([
            "-vn",
            "-af",
            filter_graph,
            "-ar",
            "48000",
            "-ac",
            "2",
            "-c:a",
            "pcm_s16le",
            "-progress",
            "pipe:2",
        ])
        .arg(&tmp_wav)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to spawn ffmpeg Enhance voice: {e}"))?;

    let dur_us = (dur * 1_000_000.0).max(1.0);
    let mut last_pct: f32 = 0.0;

    if let Some(stderr) = child.stderr.take() {
        let reader = BufReader::new(stderr);
        for line in reader.lines().map_while(Result::ok) {
            if cancel.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                let _ = std::fs::remove_file(&tmp_wav);
                return Err("cancelled".to_owned());
            }
            if let Some(us) = parse_ffmpeg_progress_out_time_us(&line) {
                let raw_pct = ((us as f64 / dur_us) * 95.0).clamp(0.5, 95.0) as f32;
                let rounded = (raw_pct * 10.0).round() / 10.0;
                if rounded >= last_pct + 0.1 {
                    last_pct = rounded;
                    on_progress(rounded);
                }
            } else if line.trim() == "progress=end" && last_pct < 96.0 {
                last_pct = 96.0;
                on_progress(96.0);
            }
        }
    }

    let status = child
        .wait()
        .map_err(|e| format!("ffmpeg Enhance voice wait failed: {e}"))?;
    if cancel.load(Ordering::Relaxed) {
        let _ = std::fs::remove_file(&tmp_wav);
        return Err("cancelled".to_owned());
    }
    if !status.success() || !is_valid_cached_wav(&tmp_wav) {
        let _ = std::fs::remove_file(&tmp_wav);
        return Err(format!("ffmpeg Enhance voice failed with status {status}"));
    }

    let _ = std::fs::remove_file(output_wav);
    std::fs::rename(&tmp_wav, output_wav)
        .map_err(|e| format!("Failed to commit Enhance voice cache WAV: {e}"))?;
    on_progress(99.0);
    Ok(output_wav.to_path_buf())
}

/// Cancels any active `Enhance voice` job for `clip_id` and disables the toggle cleanly
/// (invoked by the Player Task Center `[x]` cancel button).
pub(crate) fn cancel_enhance_voice_for_clip(
    clip_id: u64,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
) {
    if let Some((_, flag)) = ui_state.enhance_voice_in_flight.remove(&clip_id) {
        flag.store(true, Ordering::Relaxed);
    }
    ui_state.enhance_voice_progress.remove(&clip_id);
    if let Some(c) = state.timeline_clips.iter_mut().find(|c| c.id == clip_id) {
        c.quick_tools.enhance_voice = false;
    }
}

/// Coordinates per-clip `Audio > Basic > Enhance voice` background processing every frame:
/// drains progress/completion events, reuses cached enhanced WAVs instantly on toggle-back-on,
/// cancels obsolete jobs when unchecked or intensity changes, posts Task Center completion toast
/// (`"Enhance voice applied"`), and refreshes live playback seamlessly.
pub(super) fn sync_and_poll_enhance_voice(
    ctx: &egui::Context,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    now: f64,
) {
    // 1. Drain async worker events.
    let mut any_ready = false;
    let mut pending = Vec::new();
    if let Some(rx) = ui_state.enhance_voice_rx.as_ref() {
        while let Ok(ev) = rx.try_recv() {
            pending.push(ev);
        }
    }
    for ev in pending {
        match ev {
            EnhanceVoiceAsyncEvent::Progress { clip_id, sig, pct } => {
                let matches = ui_state
                    .enhance_voice_in_flight
                    .get(&clip_id)
                    .is_some_and(|(cur_sig, _)| *cur_sig == sig);
                if matches {
                    ui_state
                        .enhance_voice_progress
                        .insert(clip_id, pct.clamp(0.0, 99.9));
                }
            }
            EnhanceVoiceAsyncEvent::Ready {
                clip_id,
                sig,
                output_path,
                waveform_peaks,
            } => {
                ui_state.enhance_voice_cache.insert(sig, output_path);
                ui_state.enhance_voice_failed.remove(&clip_id);
                if !waveform_peaks.is_empty() {
                    ui_state.enhance_voice_waveforms.insert(sig, waveform_peaks);
                }
                let matches = ui_state
                    .enhance_voice_in_flight
                    .get(&clip_id)
                    .is_some_and(|(cur_sig, _)| *cur_sig == sig);
                let clip_alive = state.timeline_clips.iter().any(|c| c.id == clip_id);
                if matches {
                    ui_state.enhance_voice_in_flight.remove(&clip_id);
                    ui_state.enhance_voice_progress.remove(&clip_id);
                    if clip_alive {
                        ui_state.task_center_last_finished =
                            Some(("Enhance voice".to_owned(), now));
                        ui_state.task_center_last_finished_clip_id = Some(clip_id);
                        any_ready = true;
                    }
                }
            }
            EnhanceVoiceAsyncEvent::Failed { clip_id, sig } => {
                let matches = ui_state
                    .enhance_voice_in_flight
                    .get(&clip_id)
                    .is_some_and(|(cur_sig, _)| *cur_sig == sig);
                if matches {
                    ui_state.enhance_voice_in_flight.remove(&clip_id);
                    ui_state.enhance_voice_progress.remove(&clip_id);
                    ui_state.enhance_voice_failed.insert(clip_id, sig);
                }
            }
        }
    }

    // 2. Scan active clips and schedule uncached Enhance voice jobs.
    let mut wanted: HashSet<u64> = HashSet::new();
    let mut to_spawn: Vec<(u64, u64, u64, u8, PathBuf, f64, f64, String)> = Vec::new();

    for clip in &state.timeline_clips {
        if !clip.quick_tools.enhance_voice {
            continue;
        }
        let Some(filter_graph) = clip.active_enhance_voice_filter() else {
            continue;
        };
        let Some(asset) = state.media_by_id(clip.media_id) else {
            continue;
        };
        if !matches!(asset.kind, MediaAssetKind::Audio | MediaAssetKind::Video) {
            continue;
        }
        wanted.insert(clip.id);
        let sig = clip.enhance_voice_signature(&asset.path);
        let stem_sig = clip.enhance_voice_stem_signature(&asset.path);
        let intensity = clip.meta.audio_basic.enhance_voice_intensity;

        if let Some(cached) = ui_state.enhance_voice_cache.get(&sig) {
            if is_valid_cached_wav(cached) {
                ui_state.enhance_voice_progress.remove(&clip.id);
                ui_state.enhance_voice_failed.remove(&clip.id);
                if let Some((_, flag)) = ui_state.enhance_voice_in_flight.remove(&clip.id) {
                    flag.store(true, Ordering::Relaxed);
                }
                continue;
            }
        }

        if ui_state.enhance_voice_failed.get(&clip.id) == Some(&sig) {
            continue;
        }

        if let Some((cur_sig, flag)) = ui_state.enhance_voice_in_flight.get(&clip.id) {
            if *cur_sig == sig {
                continue;
            }
            flag.store(true, Ordering::Relaxed);
            ui_state.enhance_voice_in_flight.remove(&clip.id);
        }

        let src_path = PathBuf::from(&asset.path);
        if !src_path.is_file() {
            continue;
        }
        to_spawn.push((
            clip.id,
            sig,
            stem_sig,
            intensity,
            src_path,
            clip.trim_in_secs,
            clip.duration_secs(),
            filter_graph,
        ));
    }

    // Cancel stale jobs for unchecked, bypassed (0%), or deleted clips.
    let stale_ids: Vec<u64> = ui_state
        .enhance_voice_in_flight
        .keys()
        .copied()
        .filter(|cid| !wanted.contains(cid))
        .collect();
    for cid in stale_ids {
        if let Some((_, flag)) = ui_state.enhance_voice_in_flight.remove(&cid) {
            flag.store(true, Ordering::Relaxed);
        }
        ui_state.enhance_voice_progress.remove(&cid);
    }
    ui_state
        .enhance_voice_progress
        .retain(|cid, _| wanted.contains(cid));
    ui_state
        .enhance_voice_failed
        .retain(|cid, _| wanted.contains(cid));

    // 3. Spawn background neural `Kim_Vocal_2 + GTCRN` studio-voice workers (with offline FFmpeg fallback).
    if !to_spawn.is_empty() {
        if ui_state.enhance_voice_tx.is_none() || ui_state.enhance_voice_rx.is_none() {
            let (tx, rx) = mpsc::channel();
            ui_state.enhance_voice_tx = Some(tx);
            ui_state.enhance_voice_rx = Some(rx);
        }
        if let Some(tx) = ui_state.enhance_voice_tx.clone() {
            for (clip_id, sig, stem_sig, intensity, src_path, trim_in, dur, filter_graph) in to_spawn {
                let cancel = Arc::new(AtomicBool::new(false));
                ui_state
                    .enhance_voice_in_flight
                    .insert(clip_id, (sig, Arc::clone(&cancel)));
                ui_state.enhance_voice_progress.insert(clip_id, 0.0);
                let out_wav = enhance_voice_cache_path(sig);
                let (vocal_stem, bg_stem) = enhance_voice_stem_paths(stem_sig);
                let cache_scope = super::active_project_cache_scope();
                let tx_job = tx.clone();
                let ctx_job = ctx.clone();
                std::thread::spawn(move || {
                    super::pin_worker_thread_cache_scope(&cache_scope);
                    let res = if is_valid_cached_wav(&out_wav) {
                        Ok(out_wav.clone())
                    } else {
                        let neural = render_neural_enhance_voice_with_progress(
                            &src_path,
                            trim_in,
                            dur,
                            intensity,
                            &vocal_stem,
                            &bg_stem,
                            &out_wav,
                            &cancel,
                            |pct| {
                                let _ = tx_job.send(EnhanceVoiceAsyncEvent::Progress {
                                    clip_id,
                                    sig,
                                    pct,
                                });
                                ctx_job.request_repaint();
                            },
                        );
                        match neural {
                            Ok(path) => Ok(path),
                            Err(_) if cancel.load(Ordering::Relaxed) => Err("cancelled".to_owned()),
                            Err(_) => render_enhanced_voice_wav_with_progress(
                                &src_path,
                                trim_in,
                                dur,
                                &filter_graph,
                                &out_wav,
                                &cancel,
                                |pct| {
                                    let _ = tx_job.send(EnhanceVoiceAsyncEvent::Progress {
                                        clip_id,
                                        sig,
                                        pct,
                                    });
                                    ctx_job.request_repaint();
                                },
                            ),
                        }
                    };
                    if cancel.load(Ordering::Relaxed) {
                        return;
                    }
                    match res {
                        Ok(wav_path) => {
                            let peaks = audio::extract_audio_waveform_peaks(&wav_path);
                            let _ = tx_job.send(EnhanceVoiceAsyncEvent::Ready {
                                clip_id,
                                sig,
                                output_path: wav_path,
                                waveform_peaks: peaks,
                            });
                        }
                        Err(_) => {
                            let _ = tx_job.send(EnhanceVoiceAsyncEvent::Failed { clip_id, sig });
                        }
                    }
                    ctx_job.request_repaint();
                });
            }
        }
    }

    if !ui_state.enhance_voice_in_flight.is_empty() {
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

    #[test]
    fn parses_ffmpeg_progress_out_time_us_lines() {
        assert_eq!(parse_ffmpeg_progress_out_time_us("out_time_us=1250000"), Some(1_250_000));
        assert_eq!(parse_ffmpeg_progress_out_time_us("  out_time_ms=420000 "), Some(420_000));
        assert_eq!(parse_ffmpeg_progress_out_time_us("out_time_us=N/A"), None);
        assert_eq!(parse_ffmpeg_progress_out_time_us("bitrate=1536.0kbits/s"), None);
    }

    #[test]
    fn real_ffmpeg_enhance_voice_produces_valid_wav_peaks_and_cancels_cleanly() {
        let tmp = std::env::temp_dir().join(format!(
            "alurstudio_enhv_test_{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&tmp);
        let src_wav = tmp.join("noisy_voice.wav");
        let out_wav = tmp.join("enhanced_voice.wav");
        let _ = std::fs::remove_file(&src_wav);
        let _ = std::fs::remove_file(&out_wav);

        // Synthesize 1.2s stereo voice-band tone + pink noise fixture via bundled FFmpeg.
        let status = media::hidden_ffmpeg()
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=240:sample_rate=48000:duration=1.2",
                "-f",
                "lavfi",
                "-i",
                "anoisesrc=color=pink:amplitude=0.05:sample_rate=48000:duration=1.2",
                "-filter_complex",
                "[0:a][1:a]amix=inputs=2:duration=shortest,aformat=channel_layouts=stereo",
                "-c:a",
                "pcm_s16le",
            ])
            .arg(&src_wav)
            .status()
            .expect("spawn ffmpeg synthetic input");
        assert!(status.success(), "ffmpeg synthetic noisy voice fixture must succeed");

        let filter = ::timeline::enhance_voice_ffmpeg_filter(75).expect("intensity 75 filter");
        let cancel = AtomicBool::new(false);
        let mut progress_samples = Vec::new();
        let rendered = render_enhanced_voice_wav_with_progress(
            &src_wav,
            0.0,
            1.2,
            &filter,
            &out_wav,
            &cancel,
            |pct| progress_samples.push(pct),
        )
        .expect("real FFmpeg Enhance voice render must succeed");
        assert_eq!(rendered, out_wav);
        assert!(is_valid_cached_wav(&out_wav), "enhanced WAV must exist and contain PCM data");
        assert!(!progress_samples.is_empty(), "worker must emit real progress updates");
        assert!(*progress_samples.last().unwrap() >= 95.0);

        let peaks = audio::extract_audio_waveform_peaks(&out_wav);
        assert!(!peaks.is_empty(), "enhanced WAV must yield non-empty waveform peaks");

        // Verify cancel helper cleanly resets in-flight state and disables clip flag.
        let mut st = EditorWorkspaceState::new_project("EnhV", "C:/Drafts");
        let mid = st.add_imported_media(
            src_wav.to_string_lossy().into_owned(),
            "Voice1".to_owned(),
            MediaAssetKind::Audio,
            1.2,
            0,
            0,
            0.0,
            "21:55:00".to_owned(),
        );
        let _ = st.add_media_to_timeline_on_track(
            mid,
            0.0,
            1.0,
            ::timeline::audio_track_index(0),
            0.0,
            false,
            "21:55:01".to_owned(),
        );
        let cid = st.timeline_clips[0].id;
        assert!(st.set_selected_clip_enhance_voice(true));
        let mut ui_st = EditorUiState::default();
        let cflag = Arc::new(AtomicBool::new(false));
        ui_st
            .enhance_voice_in_flight
            .insert(cid, (42, Arc::clone(&cflag)));
        ui_st.enhance_voice_progress.insert(cid, 12.4);
        cancel_enhance_voice_for_clip(cid, &mut st, &mut ui_st);
        assert!(cflag.load(Ordering::Relaxed));
        assert!(!ui_st.enhance_voice_progress.contains_key(&cid));
        assert!(!st.timeline_clips[0].quick_tools.enhance_voice);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
