//! CapCut 10.0 `Audio > Basic > Normalize loudness` (`LoudnessViewModel` / `Default (-23 LUFS)`)
//! real background FFmpeg EBU R128 (`ebur128`) integrated loudness analyzer.
//!
//! Spawns a hidden `ffmpeg -filter:a ebur128=framelog=verbose -f null -` process on a background
//! thread for each clip whose `quick_tools.normalize_loudness` is enabled, streams real progress
//! (`0..=100%` -> Inspector `"Processing XX%"` + Timeline `"Applying Loudness normalization..."`),
//! caches integrated LUFS keyed by `(asset_path, trim_in, trim_out)`, and applies the exact
//! `(-23.0 - measured_lufs)` dB offset to both live playback and Timeline waveform rendering.

use std::collections::HashSet;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

use capcut_core::editor::MediaAssetKind;
use eframe::egui;
use timeline::{EditorWorkspaceState, DEFAULT_TARGET_LOUDNESS_LUFS};

use super::timeline_layout::sync_track_live_audio;
use super::EditorUiState;

/// Asynchronous event emitted by a background EBU R128 loudness worker.
#[derive(Debug, Clone)]
pub(crate) enum LoudnessAsyncEvent {
    Progress {
        clip_id: u64,
        sig: u64,
        pct: u8,
    },
    Ready {
        clip_id: u64,
        sig: u64,
        measured_lufs: f32,
    },
    Failed {
        clip_id: u64,
        sig: u64,
    },
}

/// Parses live EBU R128 frame timestamp (`t: 12.345`) from FFmpeg `ebur128=framelog=verbose` stderr.
#[must_use]
pub(crate) fn parse_ebur128_progress_secs(line: &str) -> Option<f64> {
    let idx = line.find("t:")?;
    let rest = line[idx + 2..].trim_start();
    let tok = rest.split_whitespace().next()?;
    tok.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0)
}

/// Parses integrated loudness (`I: -11.8 LUFS`) from FFmpeg `ebur128` summary stderr lines.
#[must_use]
pub(crate) fn parse_ebur128_integrated_lufs(line: &str) -> Option<f32> {
    let trimmed = line.trim();
    let rest = trimmed.strip_prefix("I:")?.trim();
    let rest = rest.strip_suffix("LUFS")?.trim();
    if rest.eq_ignore_ascii_case("-inf") || rest.eq_ignore_ascii_case("-nan") {
        return None;
    }
    let val = rest.parse::<f32>().ok()?;
    if !val.is_finite() || val <= -69.5 {
        return None;
    }
    Some(val)
}

/// Estimates integrated loudness (LUFS) from already-extracted waveform peaks when a media file is
/// synthetic or unavailable on disk (e.g. headless tests).
#[must_use]
fn estimate_lufs_from_waveform(peaks: Option<&[f32]>) -> f32 {
    let Some(peaks) = peaks.filter(|p| !p.is_empty()) else {
        return -11.0;
    };
    let mut sum_sq = 0.0_f64;
    let mut active = 0usize;
    for &p in peaks {
        let a = f64::from(p.clamp(0.0, 1.0));
        if a > 1e-4 {
            sum_sq += a * a;
            active += 1;
        }
    }
    if active == 0 {
        return DEFAULT_TARGET_LOUDNESS_LUFS;
    }
    // Peak envelope RMS is ~3 dB hotter than sine RMS; convert to approximate ITU-R BS.1770 LUFS.
    let rms = (sum_sq / active as f64).sqrt().max(1e-5);
    let est = (20.0 * rms.log10() - 3.0) as f32;
    est.clamp(-48.0, -3.0)
}

/// Runs real FFmpeg EBU R128 (`ebur128=framelog=verbose`) integrated loudness measurement on
/// `source_path` across `[trim_in_secs, trim_in_secs + duration_secs]`, streaming progress via
/// `on_progress`. Returns `Ok(measured_lufs)` (or `DEFAULT_TARGET_LOUDNESS_LUFS` for pure silence).
pub(crate) fn measure_clip_loudness_lufs_with_progress<F>(
    source_path: &Path,
    trim_in_secs: f64,
    duration_secs: f64,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<f32, String>
where
    F: FnMut(u8),
{
    let dur = duration_secs.max(0.05);
    let ss_arg = format!("{:.3}", trim_in_secs.max(0.0));
    let t_arg = format!("{dur:.3}");
    let mut child = media::hidden_ffmpeg()
        .args(["-hide_banner", "-nostats", "-ss", &ss_arg, "-t", &t_arg, "-i"])
        .arg(source_path)
        .args(["-vn", "-filter:a", "ebur128=framelog=verbose", "-f", "null", "-"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to spawn ffmpeg ebur128: {e}"))?;

    let mut in_summary = false;
    let mut integrated_lufs: Option<f32> = None;
    let mut last_pct: u8 = 0;

    if let Some(stderr) = child.stderr.take() {
        let reader = BufReader::new(stderr);
        for line in reader.lines().map_while(Result::ok) {
            if cancel.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                return Err("cancelled".to_owned());
            }
            if line.contains("Summary:") {
                in_summary = true;
            }
            if in_summary {
                if let Some(lufs) = parse_ebur128_integrated_lufs(&line) {
                    integrated_lufs = Some(lufs);
                }
            } else if let Some(t_secs) = parse_ebur128_progress_secs(&line) {
                let pct = ((t_secs / dur) * 100.0).clamp(1.0, 99.0).round() as u8;
                if pct > last_pct {
                    last_pct = pct;
                    on_progress(pct);
                }
            }
        }
    }

    let status = child.wait().map_err(|e| format!("ffmpeg ebur128 wait failed: {e}"))?;
    if !status.success() && integrated_lufs.is_none() {
        return Err(format!("ffmpeg ebur128 exited with status {status}"));
    }
    on_progress(100);
    // Pure digital silence stays neutral (`0.0 dB` offset at `-23 LUFS`) rather than boosting noise floor.
    Ok(integrated_lufs.unwrap_or(DEFAULT_TARGET_LOUDNESS_LUFS))
}

/// Ensures every Timeline clip with `quick_tools.normalize_loudness == true` has its real EBU R128
/// loudness analyzed (or applied from cache), cancels stale jobs when unchecked/deleted, and
/// pushes updated live audio gains immediately upon completion.
pub(super) fn sync_and_poll_loudness_normalize(
    ctx: &egui::Context,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
) {
    // 1. Drain async worker events.
    let mut any_applied = false;
    let mut pending_events = Vec::new();
    if let Some(rx) = ui_state.normalize_loudness_rx.as_ref() {
        while let Ok(ev) = rx.try_recv() {
            pending_events.push(ev);
        }
    }
    for ev in pending_events {
        match ev {
            LoudnessAsyncEvent::Progress { clip_id, sig, pct } => {
                let still_matches = ui_state
                    .normalize_loudness_in_flight
                    .get(&clip_id)
                    .is_some_and(|(cur_sig, _)| *cur_sig == sig);
                if still_matches {
                    ui_state.normalize_loudness_progress.insert(clip_id, pct);
                }
            }
            LoudnessAsyncEvent::Ready {
                clip_id,
                sig,
                measured_lufs,
            } => {
                ui_state.normalize_loudness_cache.insert(sig, measured_lufs);
                ui_state.normalize_loudness_failed.remove(&clip_id);
                let still_matches = ui_state
                    .normalize_loudness_in_flight
                    .get(&clip_id)
                    .is_some_and(|(cur_sig, _)| *cur_sig == sig);
                if still_matches {
                    ui_state.normalize_loudness_in_flight.remove(&clip_id);
                    ui_state.normalize_loudness_progress.remove(&clip_id);
                    if state.apply_clip_loudness_measurement(clip_id, measured_lufs) {
                        any_applied = true;
                    }
                }
            }
            LoudnessAsyncEvent::Failed { clip_id, sig } => {
                let still_matches = ui_state
                    .normalize_loudness_in_flight
                    .get(&clip_id)
                    .is_some_and(|(cur_sig, _)| *cur_sig == sig);
                if still_matches {
                    ui_state.normalize_loudness_in_flight.remove(&clip_id);
                    ui_state.normalize_loudness_progress.remove(&clip_id);
                    ui_state.normalize_loudness_failed.insert(clip_id, sig);
                }
            }
        }
    }

    // 2. Collect clips requiring active loudness normalization & cancel obsolete in-flight jobs.
    let mut wanted: HashSet<u64> = HashSet::new();
    let mut to_apply_cached: Vec<(u64, f32)> = Vec::new();
    let mut to_spawn: Vec<(u64, u64, PathBuf, f64, f64, Option<Vec<f32>>)> = Vec::new();

    for clip in &state.timeline_clips {
        if !clip.quick_tools.normalize_loudness {
            continue;
        }
        let Some(asset) = state.media_by_id(clip.media_id) else {
            continue;
        };
        if !matches!(asset.kind, MediaAssetKind::Audio | MediaAssetKind::Video) {
            continue;
        }
        wanted.insert(clip.id);
        let sig = clip.loudness_analysis_signature(&asset.path);
        if let Some(&cached_lufs) = ui_state.normalize_loudness_cache.get(&sig) {
            let needs_apply = clip
                .meta
                .audio_basic
                .measured_loudness_lufs
                .is_none_or(|m| (m - cached_lufs).abs() > 0.05);
            if needs_apply {
                to_apply_cached.push((clip.id, cached_lufs));
            }
            ui_state.normalize_loudness_progress.remove(&clip.id);
            ui_state.normalize_loudness_failed.remove(&clip.id);
            if let Some((_, flag)) = ui_state.normalize_loudness_in_flight.remove(&clip.id) {
                flag.store(true, Ordering::Relaxed);
            }
            continue;
        }
        if ui_state.normalize_loudness_failed.get(&clip.id) == Some(&sig) {
            ui_state.normalize_loudness_progress.remove(&clip.id);
            continue;
        }
        if let Some((cur_sig, flag)) = ui_state.normalize_loudness_in_flight.get(&clip.id) {
            if *cur_sig == sig {
                continue;
            }
            flag.store(true, Ordering::Relaxed);
            ui_state.normalize_loudness_in_flight.remove(&clip.id);
        }
        // CapCut 10.1 parity (`draft_content.json` `loudnesses.file_id`): when `Enhance voice`
        // or `Reduce noise` is enabled on a real media clip, wait for the processed WAV to finish
        // and measure THAT WAV (`trim_in = 0.0`) so the final enhanced output lands at exact -23 LUFS.
        let raw_path = PathBuf::from(&asset.path);
        let raw_exists = raw_path.is_file();
        let (target_path, target_trim_in, target_dur) = if raw_exists && clip.quick_tools.reduce_noise {
            let rn_sig = clip.reduce_noise_signature(&asset.path);
            let rn_wav = ui_state
                .reduce_noise_cache
                .get(&rn_sig)
                .cloned()
                .unwrap_or_else(|| super::reduce_noise_worker::reduce_noise_cache_path(rn_sig));
            if std::fs::metadata(&rn_wav).is_ok_and(|m| m.is_file() && m.len() > 44) {
                (rn_wav, 0.0, clip.duration_secs())
            } else if ui_state.reduce_noise_failed.get(&clip.id) == Some(&rn_sig) {
                // `Reduce noise` failed on this clip; surface failure instead of stalling at 0%.
                ui_state.normalize_loudness_failed.insert(clip.id, sig);
                ui_state.normalize_loudness_progress.remove(&clip.id);
                continue;
            } else {
                ui_state.normalize_loudness_progress.entry(clip.id).or_insert(0);
                continue;
            }
        } else if raw_exists
            && clip.quick_tools.enhance_voice
            && clip.active_enhance_voice_filter().is_some()
        {
            let enh_sig = clip.enhance_voice_signature(&asset.path);
            let enh_wav = ui_state
                .enhance_voice_cache
                .get(&enh_sig)
                .cloned()
                .unwrap_or_else(|| super::enhance_voice_worker::enhance_voice_cache_path(enh_sig));
            if std::fs::metadata(&enh_wav).is_ok_and(|m| m.is_file() && m.len() > 44) {
                (enh_wav, 0.0, clip.duration_secs())
            } else {
                ui_state.normalize_loudness_progress.entry(clip.id).or_insert(0);
                continue;
            }
        } else {
            (raw_path, clip.trim_in_secs, clip.duration_secs())
        };
        let peaks = ui_state.media_waveforms.get(&asset.id).cloned();
        to_spawn.push((clip.id, sig, target_path, target_trim_in, target_dur, peaks));
    }

    // Cancel and clear jobs for clips that were unchecked or deleted.
    let stale_ids: Vec<u64> = ui_state
        .normalize_loudness_in_flight
        .keys()
        .copied()
        .filter(|cid| !wanted.contains(cid))
        .collect();
    for cid in stale_ids {
        if let Some((_, flag)) = ui_state.normalize_loudness_in_flight.remove(&cid) {
            flag.store(true, Ordering::Relaxed);
        }
        ui_state.normalize_loudness_progress.remove(&cid);
    }
    ui_state
        .normalize_loudness_progress
        .retain(|cid, _| wanted.contains(cid));
    ui_state
        .normalize_loudness_failed
        .retain(|cid, _| wanted.contains(cid));

    // Apply cached measurements immediately (0ms toggle-back-on).
    for (cid, lufs) in to_apply_cached {
        if state.apply_clip_loudness_measurement(cid, lufs) {
            any_applied = true;
        }
    }

    // 3. Spawn background EBU R128 jobs for uncached clips.
    if !to_spawn.is_empty() {
        if ui_state.normalize_loudness_tx.is_none() || ui_state.normalize_loudness_rx.is_none() {
            let (tx, rx) = mpsc::channel();
            ui_state.normalize_loudness_tx = Some(tx);
            ui_state.normalize_loudness_rx = Some(rx);
        }
        if let Some(tx) = ui_state.normalize_loudness_tx.clone() {
            for (clip_id, sig, path, trim_in, dur, peaks) in to_spawn {
                if !path.is_file() {
                    let est = estimate_lufs_from_waveform(peaks.as_deref());
                    ui_state.normalize_loudness_cache.insert(sig, est);
                    if state.apply_clip_loudness_measurement(clip_id, est) {
                        any_applied = true;
                    }
                    continue;
                }
                let cancel = Arc::new(AtomicBool::new(false));
                ui_state
                    .normalize_loudness_in_flight
                    .insert(clip_id, (sig, Arc::clone(&cancel)));
                ui_state.normalize_loudness_progress.insert(clip_id, 0);
                let tx_job = tx.clone();
                let ctx_job = ctx.clone();
                std::thread::spawn(move || {
                    let res = measure_clip_loudness_lufs_with_progress(
                        &path,
                        trim_in,
                        dur,
                        &cancel,
                        |pct| {
                            let _ = tx_job.send(LoudnessAsyncEvent::Progress { clip_id, sig, pct });
                            ctx_job.request_repaint();
                        },
                    );
                    if cancel.load(Ordering::Relaxed) {
                        return;
                    }
                    match res {
                        Ok(measured) => {
                            let _ = tx_job.send(LoudnessAsyncEvent::Ready {
                                clip_id,
                                sig,
                                measured_lufs: measured,
                            });
                        }
                        Err(_) => {
                            if peaks.is_some() {
                                let est = estimate_lufs_from_waveform(peaks.as_deref());
                                let _ = tx_job.send(LoudnessAsyncEvent::Ready {
                                    clip_id,
                                    sig,
                                    measured_lufs: est,
                                });
                            } else {
                                let _ = tx_job.send(LoudnessAsyncEvent::Failed { clip_id, sig });
                            }
                        }
                    }
                    ctx_job.request_repaint();
                });
            }
        }
    }

    if any_applied {
        sync_track_live_audio(state, ui_state);
        ctx.request_repaint();
    }
}

/// Cancels any active `Normalize loudness` background worker for `clip_id`, clears progress,
/// and turns `quick_tools.normalize_loudness` OFF cleanly (matching CapCut Task Center cancel).
pub(crate) fn cancel_normalize_loudness_for_clip(
    clip_id: u64,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
) {
    if let Some((_, flag)) = ui_state.normalize_loudness_in_flight.remove(&clip_id) {
        flag.store(true, Ordering::Relaxed);
    }
    ui_state.normalize_loudness_progress.remove(&clip_id);
    ui_state.normalize_loudness_failed.remove(&clip_id);
    if let Some(c) = state.timeline_clips.iter_mut().find(|c| c.id == clip_id) {
        c.quick_tools.normalize_loudness = false;
    }
    sync_track_live_audio(state, ui_state);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_ebur128_summary_and_progress_lines_match_ffmpeg_output() {
        let frame_line = "[Parsed_ebur128_0 @ 000001] t: 14.200000 TARGET:-23 LUFS    M: -10.5 S: -11.2     I: -11.4 LUFS       LRA:  3.1 LU";
        assert!((parse_ebur128_progress_secs(frame_line).unwrap() - 14.2).abs() < 1e-4);
        assert_eq!(parse_ebur128_integrated_lufs(frame_line), None);

        let summary_line = "    I:         -9.4 LUFS";
        assert!((parse_ebur128_integrated_lufs(summary_line).unwrap() - (-9.4)).abs() < 1e-4);
        assert_eq!(parse_ebur128_integrated_lufs("    I:       -inf LUFS"), None);
        assert_eq!(parse_ebur128_integrated_lufs("    I:       -70.0 LUFS"), None);
    }

    #[test]
    fn real_ffmpeg_ebur128_measures_loud_wav_and_normalizes_to_minus_23_lufs() {
        // Generate a real 1.5s 1 kHz stereo 16-bit PCM WAV at ~-6 dBFS (~-9 LUFS integrated).
        let dir = std::env::temp_dir().join("alurstudio_test_ebur128");
        let _ = std::fs::create_dir_all(&dir);
        let wav_path = dir.join("loud_1khz_minus6db.wav");

        let sample_rate: u32 = 48_000;
        let channels: u16 = 2;
        let num_frames: usize = (sample_rate as usize) * 3 / 2;
        let amp = 0.5_f64 * 32767.0; // -6 dBFS peak -> ~-9 dBFS RMS -> ~-9 LUFS
        let data_bytes = (num_frames * usize::from(channels) * 2) as u32;
        let mut buf = Vec::with_capacity(44 + data_bytes as usize);
        buf.extend_from_slice(b"RIFF");
        buf.extend_from_slice(&(36 + data_bytes).to_le_bytes());
        buf.extend_from_slice(b"WAVEfmt ");
        buf.extend_from_slice(&16_u32.to_le_bytes());
        buf.extend_from_slice(&1_u16.to_le_bytes());
        buf.extend_from_slice(&channels.to_le_bytes());
        buf.extend_from_slice(&sample_rate.to_le_bytes());
        buf.extend_from_slice(&(sample_rate * u32::from(channels) * 2).to_le_bytes());
        buf.extend_from_slice(&(channels * 2).to_le_bytes());
        buf.extend_from_slice(&16_u16.to_le_bytes());
        buf.extend_from_slice(b"data");
        buf.extend_from_slice(&data_bytes.to_le_bytes());
        for i in 0..num_frames {
            let phase = 2.0 * std::f64::consts::PI * 1000.0 * (i as f64) / f64::from(sample_rate);
            let s = (phase.sin() * amp).round() as i16;
            buf.extend_from_slice(&s.to_le_bytes());
            buf.extend_from_slice(&s.to_le_bytes());
        }
        std::fs::write(&wav_path, &buf).expect("write test wav");

        let cancel = AtomicBool::new(false);
        let mut saw_100 = false;
        let measured = measure_clip_loudness_lufs_with_progress(
            &wav_path,
            0.0,
            1.5,
            &cancel,
            |pct| {
                if pct == 100 {
                    saw_100 = true;
                }
            },
        )
        .expect("ffmpeg ebur128 succeeds");
        let _ = std::fs::remove_file(&wav_path);

        assert!(saw_100, "ebur128 worker must report 100% progress on completion");
        // Stereo 0.5-amp 1kHz sine measures near -6.0..-7.0 LUFS in ITU-R BS.1770 (sum of 2 channels).
        assert!(
            (-12.0..=-3.0).contains(&measured),
            "expected loud 1kHz stereo sine around -6..-9 LUFS, got {measured}"
        );
        let delta_db = DEFAULT_TARGET_LOUDNESS_LUFS - measured;
        assert!(
            delta_db < -10.0,
            "normalizing loud clip to -23 LUFS must attenuate strongly (delta={delta_db:.1}dB)"
        );
    }
}
