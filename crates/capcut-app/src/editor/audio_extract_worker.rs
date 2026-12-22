//! CapCut 10.0 `Audio > Import` (`CreateAudioExtractImporterImpl` / `videoeditor.dll::RunExtractAudio`)
//! background video-to-audio extraction & direct audio import engine.
//!
//! Extracts audio tracks from local video files (`.mp4`, `.mov`, `.mkv`, `.avi`, `.webm`, etc.)
//! into `%LOCALAPPDATA%\AlurStudio\User Data\Cache\ExtractAudio\*.wav` via `ffmpeg` on background
//! threads so the UI stays 100% responsive, probes exact duration & waveform peaks, and also
//! ingests direct audio files (`.mp3`, `.wav`, `.aac`, `.m4a`, `.flac`, `.ogg`) without switching
//! away from the `Audio > Import` view.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::UNIX_EPOCH;

use capcut_core::editor::MediaAssetKind;
use eframe::egui;
use timeline::EditorWorkspaceState;

use super::{media_import, EditorUiState};

/// Completed extracted or imported local audio payload ready to register in `Audio > Import`.
#[derive(Clone, Debug)]
pub(super) struct ExtractedAudioAsset {
    pub audio_path: String,
    pub display_name: String,
    pub duration_secs: f64,
    pub waveform_peaks: Vec<f32>,
    pub extracted_from_video: bool,
}

/// Result returned by a background `Audio > Import` extraction worker.
pub(super) struct ExtractedAudioResult {
    pub job_id: u64,
    pub output: Result<ExtractedAudioAsset, String>,
}

/// Active background extraction job displayed as a loading row inside `Audio > Import`.
#[derive(Clone, Debug)]
pub(super) struct PendingAudioExtract {
    pub job_id: u64,
    pub display_name: String,
}

struct AudioExtractRuntime {
    dialog_rx: Option<mpsc::Receiver<Vec<PathBuf>>>,
    result_tx: mpsc::Sender<ExtractedAudioResult>,
    result_rx: mpsc::Receiver<ExtractedAudioResult>,
    pending: Vec<PendingAudioExtract>,
    next_job_id: u64,
}

impl Default for AudioExtractRuntime {
    fn default() -> Self {
        let (result_tx, result_rx) = mpsc::channel();
        Self {
            dialog_rx: None,
            result_tx,
            result_rx,
            pending: Vec::new(),
            next_job_id: 1,
        }
    }
}

fn audio_extract_runtime(ctx: &egui::Context) -> Arc<Mutex<AudioExtractRuntime>> {
    let key = egui::Id::NULL.with("ed_audio_extract_runtime_arc");
    ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with(key, || Arc::new(Mutex::new(AudioExtractRuntime::default())))
            .clone()
    })
}

/// Cache directory storing PCM WAV audio extracted from video files:
/// `%LOCALAPPDATA%\AlurStudio\User Data\Cache\ExtractAudio`.
#[must_use]
pub(super) fn extract_audio_cache_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base
        .join("AlurStudio")
        .join("User Data")
        .join("Cache")
        .join("ExtractAudio");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Fast pure-Rust RIFF/WAVE header parser returning exact PCM audio duration in seconds (`<0.1ms`).
#[must_use]
pub(super) fn parse_pcm_wav_duration_secs(path: &Path) -> Option<f64> {
    let raw = std::fs::read(path).ok()?;
    if raw.len() < 44 || &raw[0..4] != b"RIFF" || &raw[8..12] != b"WAVE" {
        return None;
    }
    let mut pos = 12usize;
    let mut byte_rate = 0u32;
    let mut data_bytes = 0u32;
    while pos + 8 <= raw.len() {
        let chunk_id = &raw[pos..pos + 4];
        let chunk_sz = u32::from_le_bytes(raw[pos + 4..pos + 8].try_into().ok()?);
        let body_start = pos + 8;
        if chunk_id == b"fmt " && body_start + 12 <= raw.len() {
            byte_rate = u32::from_le_bytes(raw[body_start + 8..body_start + 12].try_into().ok()?);
        } else if chunk_id == b"data" {
            data_bytes = chunk_sz;
            if byte_rate > 0 {
                break;
            }
        }
        let padded = (chunk_sz as usize).saturating_add(chunk_sz as usize & 1);
        pos = body_start.saturating_add(padded);
    }
    if byte_rate == 0 || data_bytes == 0 {
        return None;
    }
    Some(f64::from(data_bytes) / f64::from(byte_rate))
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn sanitize_cache_stem(stem: &str) -> String {
    let mut out = String::with_capacity(stem.len().min(48));
    for ch in stem.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            out.push(ch);
        } else {
            out.push('_');
        }
        if out.len() >= 48 {
            break;
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        "extracted_audio".to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn display_name_for_path(path: &Path) -> String {
    path.file_stem()
        .or_else(|| path.file_name())
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Extracted audio".to_owned())
}

fn cache_wav_path_for_source(source: &Path, cache_dir: &Path) -> PathBuf {
    let norm = source
        .to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase();
    let (file_len, mtime_ns) = std::fs::metadata(source)
        .map(|md| {
            let ns = md
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0u128, |d| d.as_nanos());
            (md.len(), ns)
        })
        .unwrap_or((0, 0));
    let key = format!("{norm}|{file_len}|{mtime_ns}");
    let hash = fnv1a64(key.as_bytes());
    let stem = sanitize_cache_stem(&display_name_for_path(source));
    cache_dir.join(format!("{stem}_{hash:016x}.wav"))
}

/// Extracts audio from a video file via `ffmpeg` (producing a real 44.1 kHz stereo 16-bit PCM WAV
/// inside `cache_dir`) or probes a direct audio file, returning exact duration & waveform peaks.
pub(super) fn extract_audio_from_media_file_into(
    source: &Path,
    cache_dir: &Path,
) -> Result<ExtractedAudioAsset, String> {
    if !source.is_file() {
        return Err(format!("File not found: \"{}\"", source.display()));
    }
    let display_name = display_name_for_path(source);

    if media_import::is_direct_audio_path(source) {
        let mut dur = parse_pcm_wav_duration_secs(source).unwrap_or(0.0);
        if dur <= 0.0
            && source
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("m4a"))
        {
            if let Some((d, _, _, _)) = media::parse_mp4_header(source) {
                dur = d;
            }
        }
        if dur <= 0.0 {
            let (pd, _, _, _) = media::probe_with_ffprobe(source);
            dur = pd;
        }
        if dur <= 0.0 {
            return Err(format!("Could not read audio from \"{display_name}\""));
        }
        let peaks = audio::extract_audio_waveform_peaks(source);
        return Ok(ExtractedAudioAsset {
            audio_path: source.to_string_lossy().replace('\\', "/"),
            display_name,
            duration_secs: dur,
            waveform_peaks: peaks,
            extracted_from_video: false,
        });
    }

    let _ = std::fs::create_dir_all(cache_dir);
    let out_wav = cache_wav_path_for_source(source, cache_dir);
    let already_cached = out_wav.is_file()
        && parse_pcm_wav_duration_secs(&out_wav).is_some_and(|d| d > 0.01);

    if !already_cached {
        let tmp_wav = out_wav.with_extension("wav.part");
        let _ = std::fs::remove_file(&tmp_wav);
        let out = media::hidden_ffmpeg()
            .args(["-y", "-v", "error", "-i"])
            .arg(source)
            .args([
                "-vn",
                "-map",
                "0:a:0",
                "-acodec",
                "pcm_s16le",
                "-ar",
                "44100",
                "-ac",
                "2",
                "-f",
                "wav",
            ])
            .arg(&tmp_wav)
            .output()
            .map_err(|e| format!("Failed to start FFmpeg for \"{display_name}\": {e}"))?;

        if !out.status.success() {
            let _ = std::fs::remove_file(&tmp_wav);
            let stderr = String::from_utf8_lossy(&out.stderr).to_ascii_lowercase();
            if stderr.contains("matches no streams")
                || stderr.contains("does not contain any stream")
                || stderr.contains("no audio")
            {
                return Err(format!("No audio track found in \"{display_name}\""));
            }
            return Err(format!("Failed to extract audio from \"{display_name}\""));
        }
        if parse_pcm_wav_duration_secs(&tmp_wav).is_none_or(|d| d <= 0.01) {
            let _ = std::fs::remove_file(&tmp_wav);
            return Err(format!("No audio track found in \"{display_name}\""));
        }
        if std::fs::rename(&tmp_wav, &out_wav).is_err() {
            let _ = std::fs::copy(&tmp_wav, &out_wav);
            let _ = std::fs::remove_file(&tmp_wav);
        }
    }

    let mut dur = parse_pcm_wav_duration_secs(&out_wav).unwrap_or(0.0);
    if dur <= 0.0 {
        let (pd, _, _, _) = media::probe_with_ffprobe(&out_wav);
        dur = pd;
    }
    if dur <= 0.0 {
        return Err(format!("Failed to extract audio from \"{display_name}\""));
    }
    let peaks = audio::extract_audio_waveform_peaks(&out_wav);
    Ok(ExtractedAudioAsset {
        audio_path: out_wav.to_string_lossy().replace('\\', "/"),
        display_name,
        duration_secs: dur,
        waveform_peaks: peaks,
        extracted_from_video: true,
    })
}

/// Opens the native Windows file picker for `Audio > Import` (`Extract audio from video`).
pub(super) fn trigger_audio_extract_dialog(ctx: &egui::Context) {
    let arc = audio_extract_runtime(ctx);
    let (tx, rx) = mpsc::channel();
    if let Ok(mut rt) = arc.lock() {
        rt.dialog_rx = Some(rx);
    }
    media_import::open_audio_extract_file_dialog_async(tx, ctx.clone());
}

/// Enqueues one or more local video/audio paths for non-blocking background audio extraction.
pub(super) fn enqueue_audio_extract_paths(ctx: &egui::Context, paths: Vec<PathBuf>) -> usize {
    let accepted: Vec<PathBuf> = paths
        .into_iter()
        .filter(|p| media_import::is_extractable_video_or_audio_path(p))
        .collect();
    if accepted.is_empty() {
        return 0;
    }
    let arc = audio_extract_runtime(ctx);
    let mut queued: Vec<(u64, PathBuf)> = Vec::with_capacity(accepted.len());
    let tx = {
        let Ok(mut rt) = arc.lock() else {
            return 0;
        };
        for path in accepted {
            let job_id = rt.next_job_id;
            rt.next_job_id = rt.next_job_id.saturating_add(1);
            let display_name = display_name_for_path(&path);
            rt.pending.push(PendingAudioExtract {
                job_id,
                display_name,
            });
            queued.push((job_id, path));
        }
        rt.result_tx.clone()
    };

    let count = queued.len();
    let cache_dir = extract_audio_cache_dir();
    let ctx_clone = ctx.clone();
    std::thread::spawn(move || {
        for (job_id, path) in queued {
            let output = extract_audio_from_media_file_into(&path, &cache_dir);
            let _ = tx.send(ExtractedAudioResult { job_id, output });
            ctx_clone.request_repaint();
        }
    });
    ctx.request_repaint();
    count
}

/// Polls completed Win32 dialog picks and background FFmpeg audio extraction results,
/// inserting extracted `MediaAssetKind::Audio` assets into `state.imported_media` while staying on
/// `Audio > Import`, and returns the current list of in-flight extraction jobs.
pub(super) fn poll_audio_extract_runtime(
    ctx: &egui::Context,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    now: f64,
) -> Vec<PendingAudioExtract> {
    let arc = audio_extract_runtime(ctx);
    let mut picked_batches: Vec<Vec<PathBuf>> = Vec::new();
    let mut results: Vec<ExtractedAudioResult> = Vec::new();

    if let Ok(mut rt) = arc.lock() {
        if let Some(ref rx) = rt.dialog_rx {
            while let Ok(paths) = rx.try_recv() {
                picked_batches.push(paths);
            }
        }
        while let Ok(res) = rt.result_rx.try_recv() {
            rt.pending.retain(|p| p.job_id != res.job_id);
            results.push(res);
        }
    }

    for batch in picked_batches {
        let unsupported = batch
            .iter()
            .filter(|p| !media_import::is_extractable_video_or_audio_path(p))
            .count();
        let started = enqueue_audio_extract_paths(ctx, batch);
        if started == 0 && unsupported > 0 {
            ui_state.show_toast("Unsupported file format for audio extraction", now);
        }
    }

    for res in results {
        match res.output {
            Ok(asset) => {
                let ts = media_import::local_time_hms();
                let final_name = if asset.extracted_from_video {
                    if let Some(existing_id) = state.find_imported_media_by_path(&asset.audio_path) {
                        state
                            .media_by_id(existing_id)
                            .map_or_else(|| next_extracted_audio_name(state, &local_date_yyyymmdd()), |m| m.file_name.clone())
                    } else {
                        next_extracted_audio_name(state, &local_date_yyyymmdd())
                    }
                } else {
                    asset.display_name.clone()
                };
                let (id, is_new) = state.upsert_imported_media(
                    asset.audio_path,
                    final_name.clone(),
                    MediaAssetKind::Audio,
                    asset.duration_secs,
                    0,
                    0,
                    0.0,
                    ts,
                );
                if !asset.waveform_peaks.is_empty() {
                    ui_state.media_waveforms.insert(id, asset.waveform_peaks);
                }
                let verb = if asset.extracted_from_video {
                    if is_new {
                        "Extracted audio"
                    } else {
                        "Audio already extracted"
                    }
                } else if is_new {
                    "Imported audio"
                } else {
                    "Audio already imported"
                };
                ui_state.show_toast(format!("{verb} \"{final_name}\""), now);
            }
            Err(err) => {
                ui_state.show_toast(err, now);
            }
        }
    }

    arc.lock()
        .map(|rt| rt.pending.clone())
        .unwrap_or_default()
}

/// Returns the local calendar date formatted as CapCut `yyyyMMdd` (`local_audio_info_grid_view_model.cpp`).
#[must_use]
pub(super) fn local_date_yyyymmdd() -> String {
    #[cfg(target_os = "windows")]
    {
        #[repr(C)]
        struct SystemTimeWin {
            year: u16,
            month: u16,
            day_of_week: u16,
            day: u16,
            hour: u16,
            minute: u16,
            second: u16,
            milliseconds: u16,
        }
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetLocalTime(lp_system_time: *mut SystemTimeWin);
        }
        let mut st = SystemTimeWin {
            year: 2026,
            month: 1,
            day_of_week: 0,
            day: 1,
            hour: 0,
            minute: 0,
            second: 0,
            milliseconds: 0,
        };
        // SAFETY: `st` is a valid stack-allocated `SYSTEMTIME` struct passed by mutable pointer.
        unsafe { GetLocalTime(&mut st) };
        return format!("{:04}{:02}{:02}", st.year, st.month, st.day);
    }
    #[cfg(not(target_os = "windows"))]
    {
        "20260101".to_owned()
    }
}

/// Computes the next CapCut 10.0 extracted audio display name (`%1%2-%3` with `pc_extract_audio` =
/// `"Extracted"` and `yyyyMMdd` from `VECreator.dll` `0xcc8cc00`), e.g. `Extracted20261222-1`.
#[must_use]
pub(super) fn next_extracted_audio_name(state: &EditorWorkspaceState, yyyymmdd: &str) -> String {
    let prefix = format!("Extracted{yyyymmdd}-");
    let mut seq = 1usize;
    loop {
        let cand = format!("{prefix}{seq}");
        if !state
            .imported_media
            .iter()
            .any(|m| m.file_name.eq_ignore_ascii_case(&cand))
        {
            return cand;
        }
        seq += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capcut_10_extracted_audio_naming_matches_yyyymmdd_sequence() {
        let today = local_date_yyyymmdd();
        assert_eq!(today.len(), 8);
        assert!(today.bytes().all(|b| b.is_ascii_digit()));

        let mut st = EditorWorkspaceState::new_project("ExtractNaming", "C:/Drafts");
        assert_eq!(next_extracted_audio_name(&st, "20261222"), "Extracted20261222-1");

        st.add_imported_media(
            "C:/tmp/a.wav".to_owned(),
            "Extracted20261222-1".to_owned(),
            MediaAssetKind::Audio,
            40.0,
            0,
            0,
            0.0,
            "19:40:00".to_owned(),
        );
        assert_eq!(next_extracted_audio_name(&st, "20261222"), "Extracted20261222-2");

        st.add_imported_media(
            "C:/tmp/b.wav".to_owned(),
            "Extracted20261222-2".to_owned(),
            MediaAssetKind::Audio,
            12.0,
            0,
            0,
            0.0,
            "19:41:00".to_owned(),
        );
        assert_eq!(next_extracted_audio_name(&st, "20261222"), "Extracted20261222-3");
    }
}
