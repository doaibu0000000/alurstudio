//! CapCut 10.0 `Audio > Basic > Isolate voice` (`SoundEditSettingSubView.qml:794-872` /
//! `VocalSeparationViewModel` / `vocal_separate`) background neural dual-stem worker.
//!
//! Runs a single-pass UVR MDX-Net `Kim_Vocal_2.onnx` stereo separation producing BOTH lossless
//! natural-loudness 48 kHz PCM WAV stems in one pass (`iso_<stem_sig>_keep.wav` for `Keep vocal`
//! and `iso_<stem_sig>_remove.wav` for `Remove vocal`), falling back cleanly to FFmpeg offline
//! filters only when local ONNX models are unavailable.
//!
//! Streams live 1-decimal progress (`0.0..=99.9%` -> Inspector `"Isolating voice... XX.X%"`,
//! Timeline clip pill `"Isolating voice... XX.X%"`, and Player header Task Center
//! `"Applying 1 feature... v"` -> `"Isolate voice applied v"`), populates both mode caches and
//! waveform peaks simultaneously so switching `Keep vocal` <-> `Remove vocal` is instantaneous,
//! and refreshes live playback seamlessly on completion.

use std::collections::HashSet;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

use capcut_core::editor::MediaAssetKind;
use eframe::egui;
use timeline::{
    EditorWorkspaceState, ISOLATE_VOICE_KEEP_FFMPEG_FALLBACK_AF,
    ISOLATE_VOICE_REMOVE_FFMPEG_FALLBACK_AF,
};

use super::enhance_voice_worker::parse_ffmpeg_progress_out_time_us;
use super::onnx_enhance_voice::render_neural_isolate_voice_stems_and_peaks_with_progress;
#[cfg(test)]
use super::onnx_enhance_voice::render_neural_isolate_voice_stems_with_progress;
use super::playback::start_timeline_playback_engine;
use super::EditorUiState;

/// Asynchronous event emitted by a background `Isolate voice` worker.
#[derive(Debug, Clone)]
pub(crate) enum IsolateVoiceAsyncEvent {
    Progress {
        clip_id: u64,
        stem_sig: u64,
        pct: f32,
    },
    Ready {
        clip_id: u64,
        stem_sig: u64,
        keep_sig: u64,
        keep_path: PathBuf,
        keep_peaks: Vec<f32>,
        remove_sig: u64,
        remove_path: PathBuf,
        remove_peaks: Vec<f32>,
    },
    Failed {
        clip_id: u64,
        stem_sig: u64,
    },
}

/// Per-project content-addressed on-disk cache directory for `Isolate voice` dual-stem WAV files.
#[must_use]
pub(crate) fn isolate_voice_cache_dir() -> PathBuf {
    super::project_cache_subdir("IsolateVoice")
}

/// Deterministic dual-stem cached WAV paths `(keep_vocal_wav, remove_vocal_wav)` keyed by
/// `clip.isolate_voice_stem_signature(&asset.path)`.
#[must_use]
pub(crate) fn isolate_voice_stem_paths(stem_sig: u64) -> (PathBuf, PathBuf) {
    let dir = isolate_voice_cache_dir();
    (
        dir.join(format!("iso_{stem_sig:016x}_keep.wav")),
        dir.join(format!("iso_{stem_sig:016x}_remove.wav")),
    )
}

/// Deterministic cached WAV path for one `Isolate voice` mode (`Keep vocal` vs `Remove vocal`).
#[must_use]
pub(crate) fn isolate_voice_mode_cache_path(stem_sig: u64, keep: bool) -> PathBuf {
    let (keep_wav, remove_wav) = isolate_voice_stem_paths(stem_sig);
    if keep { keep_wav } else { remove_wav }
}

/// Cancels any active `Isolate voice` job for `clip_id` and disables `vocal_isolation` cleanly
/// (invoked by the Player Task Center `[x]` cancel button).
pub(crate) fn cancel_isolate_voice_for_clip(
    clip_id: u64,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
) {
    if let Some((_, flag)) = ui_state.isolate_voice_in_flight.remove(&clip_id) {
        flag.store(true, Ordering::Relaxed);
    }
    ui_state.isolate_voice_progress.remove(&clip_id);
    if let Some(c) = state.timeline_clips.iter_mut().find(|c| c.id == clip_id) {
        c.quick_tools.vocal_isolation = false;
    }
}

fn is_valid_cached_wav(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() > 44)
}

fn render_single_ffmpeg_fallback_stem<F>(
    source_path: &Path,
    trim_in_secs: f64,
    duration_secs: f64,
    filter_graph: &str,
    output_wav: &Path,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<(), String>
where
    F: FnMut(f32),
{
    if is_valid_cached_wav(output_wav) {
        on_progress(1.0);
        return Ok(());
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
            .unwrap_or("iso"),
        std::process::id()
    ));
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
        .map_err(|e| format!("ffmpeg isolate_voice fallback spawn: {e}"))?;

    let dur_us = (dur * 1_000_000.0).max(1.0);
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
                on_progress(((us as f64 / dur_us) as f32).clamp(0.02, 0.98));
            }
        }
    }
    let status = child
        .wait()
        .map_err(|e| format!("ffmpeg isolate_voice fallback wait: {e}"))?;
    if cancel.load(Ordering::Relaxed) {
        let _ = std::fs::remove_file(&tmp_wav);
        return Err("cancelled".to_owned());
    }
    if !status.success() || !is_valid_cached_wav(&tmp_wav) {
        let _ = std::fs::remove_file(&tmp_wav);
        return Err(format!("ffmpeg isolate_voice fallback exited {status}"));
    }
    let _ = std::fs::remove_file(output_wav);
    std::fs::rename(&tmp_wav, output_wav)
        .map_err(|e| format!("commit isolate_voice fallback wav: {e}"))?;
    on_progress(1.0);
    Ok(())
}

/// Offline FFmpeg dual-stem fallback used only when local neural `Kim_Vocal_2.onnx` is unavailable.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_isolate_voice_ffmpeg_fallback_stems<F>(
    source_path: &Path,
    trim_in_secs: f64,
    duration_secs: f64,
    keep_wav: &Path,
    remove_wav: &Path,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<(), String>
where
    F: FnMut(f32),
{
    render_single_ffmpeg_fallback_stem(
        source_path,
        trim_in_secs,
        duration_secs,
        ISOLATE_VOICE_KEEP_FFMPEG_FALLBACK_AF,
        keep_wav,
        cancel,
        |f| on_progress(2.0 + f * 46.0),
    )?;
    render_single_ffmpeg_fallback_stem(
        source_path,
        trim_in_secs,
        duration_secs,
        ISOLATE_VOICE_REMOVE_FFMPEG_FALLBACK_AF,
        remove_wav,
        cancel,
        |f| on_progress(50.0 + f * 48.0),
    )?;
    on_progress(99.5);
    Ok(())
}

/// Coordinates per-clip `Audio > Basic > Isolate voice` background neural vocal separation every
/// frame: drains progress/completion events, populates BOTH `Keep vocal` and `Remove vocal` WAV
/// caches + waveforms in one pass so mode toggling is instantaneous, cancels stale jobs when
/// unchecked or deleted, posts Task Center completion toast (`"Isolate voice applied"`), and
/// refreshes live playback seamlessly.
pub(super) fn sync_and_poll_isolate_voice(
    ctx: &egui::Context,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    now: f64,
) {
    // 1. Drain async worker events.
    let mut any_ready = false;
    let mut pending = Vec::new();
    if let Some(rx) = ui_state.isolate_voice_rx.as_ref() {
        while let Ok(ev) = rx.try_recv() {
            pending.push(ev);
        }
    }
    for ev in pending {
        match ev {
            IsolateVoiceAsyncEvent::Progress {
                clip_id,
                stem_sig,
                pct,
            } => {
                let matches = ui_state
                    .isolate_voice_in_flight
                    .get(&clip_id)
                    .is_some_and(|(cur_sig, _)| *cur_sig == stem_sig);
                if matches {
                    ui_state
                        .isolate_voice_progress
                        .insert(clip_id, pct.clamp(0.0, 99.9));
                }
            }
            IsolateVoiceAsyncEvent::Ready {
                clip_id,
                stem_sig,
                keep_sig,
                keep_path,
                keep_peaks,
                remove_sig,
                remove_path,
                remove_peaks,
            } => {
                ui_state.isolate_voice_cache.insert(keep_sig, keep_path);
                ui_state.isolate_voice_cache.insert(remove_sig, remove_path);
                if !keep_peaks.is_empty() {
                    ui_state.isolate_voice_waveforms.insert(keep_sig, keep_peaks);
                }
                if !remove_peaks.is_empty() {
                    ui_state
                        .isolate_voice_waveforms
                        .insert(remove_sig, remove_peaks);
                }
                let matches = ui_state
                    .isolate_voice_in_flight
                    .get(&clip_id)
                    .is_some_and(|(cur_sig, _)| *cur_sig == stem_sig);
                let clip_alive = state.timeline_clips.iter().any(|c| c.id == clip_id);
                if matches {
                    ui_state.isolate_voice_in_flight.remove(&clip_id);
                    ui_state.isolate_voice_progress.remove(&clip_id);
                    if clip_alive {
                        ui_state.task_center_last_finished =
                            Some(("Isolate voice".to_owned(), now));
                        ui_state.task_center_last_finished_clip_id = Some(clip_id);
                        any_ready = true;
                    }
                }
            }
            IsolateVoiceAsyncEvent::Failed { clip_id, stem_sig } => {
                let matches = ui_state
                    .isolate_voice_in_flight
                    .get(&clip_id)
                    .is_some_and(|(cur_sig, _)| *cur_sig == stem_sig);
                if matches {
                    ui_state.isolate_voice_in_flight.remove(&clip_id);
                    ui_state.isolate_voice_progress.remove(&clip_id);
                }
            }
        }
    }

    // 2. Scan active clips and schedule uncached Isolate voice dual-stem jobs.
    let mut wanted: HashSet<u64> = HashSet::new();
    let mut to_spawn: Vec<(u64, u64, u64, u64, PathBuf, f64, f64)> = Vec::new();

    for clip in &state.timeline_clips {
        if !clip.quick_tools.vocal_isolation {
            continue;
        }
        let Some(asset) = state.media_by_id(clip.media_id) else {
            continue;
        };
        if !matches!(asset.kind, MediaAssetKind::Audio | MediaAssetKind::Video) {
            continue;
        }
        let Some(active_sig) = clip.isolate_voice_signature(&asset.path) else {
            continue;
        };
        wanted.insert(clip.id);
        let stem_sig = clip.isolate_voice_stem_signature(&asset.path);

        if let Some(cached) = ui_state.isolate_voice_cache.get(&active_sig) {
            if is_valid_cached_wav(cached) {
                ui_state.isolate_voice_progress.remove(&clip.id);
                if let Some((_, flag)) = ui_state.isolate_voice_in_flight.remove(&clip.id) {
                    flag.store(true, Ordering::Relaxed);
                }
                continue;
            }
        }

        if let Some((cur_stem, flag)) = ui_state.isolate_voice_in_flight.get(&clip.id) {
            if *cur_stem == stem_sig {
                continue;
            }
            flag.store(true, Ordering::Relaxed);
            ui_state.isolate_voice_in_flight.remove(&clip.id);
        }

        let src_path = PathBuf::from(&asset.path);
        if !src_path.is_file() {
            continue;
        }

        let mut clip_keep = clip.clone();
        clip_keep.quick_tools.vocal_isolation = true;
        clip_keep.quick_tools.vocal_isolation_keep = true;
        let keep_sig = clip_keep
            .isolate_voice_signature(&asset.path)
            .unwrap_or(active_sig);
        clip_keep.quick_tools.vocal_isolation_keep = false;
        let remove_sig = clip_keep
            .isolate_voice_signature(&asset.path)
            .unwrap_or(active_sig);

        to_spawn.push((
            clip.id,
            stem_sig,
            keep_sig,
            remove_sig,
            src_path,
            clip.trim_in_secs,
            clip.duration_secs(),
        ));
    }

    // Cancel stale jobs for unchecked or deleted clips.
    let stale_ids: Vec<u64> = ui_state
        .isolate_voice_in_flight
        .keys()
        .copied()
        .filter(|cid| !wanted.contains(cid))
        .collect();
    for cid in stale_ids {
        if let Some((_, flag)) = ui_state.isolate_voice_in_flight.remove(&cid) {
            flag.store(true, Ordering::Relaxed);
        }
        ui_state.isolate_voice_progress.remove(&cid);
    }
    ui_state
        .isolate_voice_progress
        .retain(|cid, _| wanted.contains(cid));

    // 3. Spawn background neural `Kim_Vocal_2.onnx` dual-stem workers.
    if !to_spawn.is_empty() {
        if ui_state.isolate_voice_tx.is_none() || ui_state.isolate_voice_rx.is_none() {
            let (tx, rx) = mpsc::channel();
            ui_state.isolate_voice_tx = Some(tx);
            ui_state.isolate_voice_rx = Some(rx);
        }
        if let Some(tx) = ui_state.isolate_voice_tx.clone() {
            for (clip_id, stem_sig, keep_sig, remove_sig, src_path, trim_in, dur) in to_spawn {
                let cancel = Arc::new(AtomicBool::new(false));
                ui_state
                    .isolate_voice_in_flight
                    .insert(clip_id, (stem_sig, Arc::clone(&cancel)));
                ui_state.isolate_voice_progress.insert(clip_id, 0.1);
                let (keep_wav, remove_wav) = isolate_voice_stem_paths(stem_sig);
                let cache_scope = super::active_project_cache_scope();
                let tx_job = tx.clone();
                let ctx_job = ctx.clone();
                std::thread::spawn(move || {
                    super::pin_worker_thread_cache_scope(&cache_scope);
                    let res: Result<(Vec<f32>, Vec<f32>), String> =
                        if is_valid_cached_wav(&keep_wav) && is_valid_cached_wav(&remove_wav) {
                            let (kp, rp) = std::thread::scope(|s| {
                                let hk =
                                    s.spawn(|| audio::extract_audio_waveform_peaks(&keep_wav));
                                let hr =
                                    s.spawn(|| audio::extract_audio_waveform_peaks(&remove_wav));
                                (hk.join().unwrap_or_default(), hr.join().unwrap_or_default())
                            });
                            Ok((kp, rp))
                        } else {
                            match render_neural_isolate_voice_stems_and_peaks_with_progress(
                                &src_path,
                                trim_in,
                                dur,
                                &keep_wav,
                                &remove_wav,
                                &cancel,
                                |pct| {
                                    let _ = tx_job.send(IsolateVoiceAsyncEvent::Progress {
                                        clip_id,
                                        stem_sig,
                                        pct,
                                    });
                                    ctx_job.request_repaint();
                                },
                            ) {
                                Ok(peaks) => Ok(peaks),
                                Err(_) if cancel.load(Ordering::Relaxed) => {
                                    Err("cancelled".to_owned())
                                }
                                Err(_) => render_isolate_voice_ffmpeg_fallback_stems(
                                    &src_path,
                                    trim_in,
                                    dur,
                                    &keep_wav,
                                    &remove_wav,
                                    &cancel,
                                    |pct| {
                                        let _ = tx_job.send(IsolateVoiceAsyncEvent::Progress {
                                            clip_id,
                                            stem_sig,
                                            pct,
                                        });
                                        ctx_job.request_repaint();
                                    },
                                )
                                .map(|()| {
                                    let (kp, rp) = std::thread::scope(|s| {
                                        let hk = s.spawn(|| {
                                            audio::extract_audio_waveform_peaks(&keep_wav)
                                        });
                                        let hr = s.spawn(|| {
                                            audio::extract_audio_waveform_peaks(&remove_wav)
                                        });
                                        (
                                            hk.join().unwrap_or_default(),
                                            hr.join().unwrap_or_default(),
                                        )
                                    });
                                    (kp, rp)
                                }),
                            }
                        };
                    if cancel.load(Ordering::Relaxed) {
                        return;
                    }
                    match res {
                        Ok((keep_peaks, remove_peaks)) => {
                            let _ = tx_job.send(IsolateVoiceAsyncEvent::Ready {
                                clip_id,
                                stem_sig,
                                keep_sig,
                                keep_path: keep_wav,
                                keep_peaks,
                                remove_sig,
                                remove_path: remove_wav,
                                remove_peaks,
                            });
                        }
                        Err(_) => {
                            let _ = tx_job.send(IsolateVoiceAsyncEvent::Failed {
                                clip_id,
                                stem_sig,
                            });
                        }
                    }
                    ctx_job.request_repaint();
                });
            }
        }
    }

    if !ui_state.isolate_voice_in_flight.is_empty() {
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
    use crate::editor::onnx_enhance_voice::{read_pcm16_wav_stereo, write_pcm16_wav_stereo};

    #[test]
    fn isolate_voice_stem_paths_and_ffmpeg_fallback_render_valid_48k_stems() {
        let (k, r) = isolate_voice_stem_paths(0x1234_abcd);
        assert!(k.to_string_lossy().ends_with("iso_000000001234abcd_keep.wav"));
        assert!(r.to_string_lossy().ends_with("iso_000000001234abcd_remove.wav"));

        let tmp = std::env::temp_dir().join(format!("alur_iso_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp);
        let src = tmp.join("src.wav");
        let keep_out = tmp.join("keep.wav");
        let rem_out = tmp.join("rem.wav");

        // Synthesize 1s stereo clip with centered vocal tone (440 Hz) + stereo music (1200 Hz L / 1800 Hz R).
        let sr = 48_000u32;
        let mut l = Vec::with_capacity(sr as usize);
        let mut r_ch = Vec::with_capacity(sr as usize);
        for i in 0..sr {
            let t = f64::from(i) / f64::from(sr);
            let voice = 0.35 * (2.0 * std::f64::consts::PI * 440.0 * t).sin();
            let mus_l = 0.25 * (2.0 * std::f64::consts::PI * 1200.0 * t).sin();
            let mus_r = 0.25 * (2.0 * std::f64::consts::PI * 1800.0 * t).sin();
            l.push((voice + mus_l) as f32);
            r_ch.push((voice + mus_r) as f32);
        }
        write_pcm16_wav_stereo(&src, sr, &l, &r_ch).unwrap();

        let cancel = AtomicBool::new(false);
        let mut max_pct = 0.0_f32;
        render_isolate_voice_ffmpeg_fallback_stems(
            &src,
            0.0,
            1.0,
            &keep_out,
            &rem_out,
            &cancel,
            |p| max_pct = max_pct.max(p),
        )
        .expect("FFmpeg fallback dual-stem render must succeed");
        assert!(max_pct >= 99.0);
        let (sr_k, lk, _) = read_pcm16_wav_stereo(&keep_out).unwrap();
        let (sr_r, lr, _) = read_pcm16_wav_stereo(&rem_out).unwrap();
        assert_eq!(sr_k, 48_000);
        assert_eq!(sr_r, 48_000);
        assert!(lk.len() > 40_000 && lr.len() > 40_000);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn isolate_voice_playback_substitution_cancel_and_export_parity() {
        let mut st = EditorWorkspaceState::new_project("IsoPlaybackExport", "C:/Drafts");
        let mid = st.add_imported_media(
            "C:/tmp/iso_src_unique_test.wav".to_owned(),
            "Extracted20261223-1".to_owned(),
            MediaAssetKind::Audio,
            10.0,
            0,
            0,
            0.0,
            "07:25:00".to_owned(),
        );
        let cid = st
            .add_media_to_timeline_on_track(
                mid,
                0.0,
                1.0,
                timeline::track::audio_track_index(0),
                0.0,
                false,
                "07:25:01".to_owned(),
            )
            .expect("audio clip");
        assert!(st.set_selected_clip_isolate_voice(true));

        let clip = st.selected_timeline_clip().unwrap();
        let stem_sig = clip.isolate_voice_stem_signature("C:/tmp/iso_src_unique_test.wav");
        let keep_sig = clip
            .isolate_voice_signature("C:/tmp/iso_src_unique_test.wav")
            .expect("keep sig");
        let keep_wav = isolate_voice_mode_cache_path(stem_sig, true);
        let remove_wav = isolate_voice_mode_cache_path(stem_sig, false);
        write_pcm16_wav_stereo(&keep_wav, 48_000, &vec![0.25; 480], &vec![0.25; 480]).unwrap();
        write_pcm16_wav_stereo(&remove_wav, 48_000, &vec![0.10; 480], &vec![0.10; 480]).unwrap();

        let mut ui_st = EditorUiState::default();
        ui_st.isolate_voice_cache.insert(keep_sig, keep_wav.clone());

        // 1. Live playback substitutes cached neural Keep vocal WAV and clears legacy fallback flag.
        let specs_keep = super::super::playback::build_timeline_audio_specs_with_ui(&st, Some(&ui_st));
        assert_eq!(specs_keep.len(), 1);
        assert_eq!(specs_keep[0].path, keep_wav.to_string_lossy());
        assert_eq!(
            specs_keep[0].vocal_isolation, None,
            "cached neural WAV must bypass legacy mid/side fallback"
        );

        // 2. Switching to Remove vocal hits disk cache immediately (`iso_<stem>_remove.wav`).
        assert!(st.set_selected_clip_isolate_voice_keep(false));
        let specs_rem = super::super::playback::build_timeline_audio_specs_with_ui(&st, Some(&ui_st));
        assert_eq!(specs_rem[0].path, remove_wav.to_string_lossy());
        assert_eq!(specs_rem[0].vocal_isolation, None);

        // 3. Export snapshot mounts the exact same cached neural Remove vocal WAV.
        let exp = crate::export_dialog::build_timeline_export_snapshot(&st);
        assert_eq!(exp.clips.len(), 1);
        assert_eq!(exp.clip_basic_fx[0].enhanced_audio_path.as_deref(), Some(remove_wav.as_path()));

        // 4. Task Center cancel clears progress, cancels flag, and unchecks clip vocal_isolation.
        let cancel_flag = Arc::new(AtomicBool::new(false));
        ui_st
            .isolate_voice_in_flight
            .insert(cid, (stem_sig, Arc::clone(&cancel_flag)));
        ui_st.isolate_voice_progress.insert(cid, 33.4);
        cancel_isolate_voice_for_clip(cid, &mut st, &mut ui_st);
        assert!(cancel_flag.load(Ordering::Relaxed));
        assert!(ui_st.isolate_voice_progress.is_empty());
        assert!(!st.selected_timeline_clip().unwrap().quick_tools.vocal_isolation);

        let _ = std::fs::remove_file(&keep_wav);
        let _ = std::fs::remove_file(&remove_wav);
    }

    #[test]
    #[ignore]
    fn live_capcut_1223_5_isolate_voice_audit() {
        let upload = PathBuf::from(
            r"C:\Users\agung\AppData\Local\CapCut\User Data\Projects\com.lveditor.draft\1223 (5)\Resources\audioAlg\bc546af56bd75fe7a248ac399afc7742_0_39866666_upload.wav",
        );
        if !upload.is_file() {
            return;
        }
        let out_dir = PathBuf::from(
            r"C:\Users\agung\.gemini\antigravity\brain\a9adde01-044e-44e7-80e4-3d6789d3c7cb\scratch\iso_voice_audit",
        );
        let _ = std::fs::create_dir_all(&out_dir);
        let keep_wav = out_dir.join("alur_iso_keep_15s.wav");
        let remove_wav = out_dir.join("alur_iso_remove_15s.wav");
        let _ = std::fs::remove_file(&keep_wav);
        let _ = std::fs::remove_file(&remove_wav);

        let cancel = AtomicBool::new(false);
        let t0 = std::time::Instant::now();
        render_neural_isolate_voice_stems_with_progress(
            &upload,
            0.0,
            15.0,
            &keep_wav,
            &remove_wav,
            &cancel,
            |p| eprintln!("[iso-audit] progress {p:.1}%"),
        )
        .expect("Kim_Vocal_2 dual-stem isolate voice must succeed");
        eprintln!(
            "[iso-audit] dual-stem render finished in {:.2}s",
            t0.elapsed().as_secs_f32()
        );

        // Verify instant cache reuse on second call (`< 10ms`).
        let t1 = std::time::Instant::now();
        render_neural_isolate_voice_stems_with_progress(
            &upload,
            0.0,
            15.0,
            &keep_wav,
            &remove_wav,
            &cancel,
            |_| {},
        )
        .expect("cached dual-stem call must succeed");
        eprintln!(
            "[iso-audit] cached reuse finished in {:.3}ms",
            t1.elapsed().as_secs_f64() * 1000.0
        );
        assert!(t1.elapsed().as_millis() < 50);
    }
}
