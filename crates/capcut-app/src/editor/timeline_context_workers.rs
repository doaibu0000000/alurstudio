//! Real non-blocking background workers & disk persistence for CapCut 10.0's Timeline Clip
//! Right-Click Context Menu:
//! - FFmpeg scene-cut detection (`Split scenes`)
//! - Pure-Rust PCM envelope cross-correlation (`Sync video and audio`)
//! - Native Win32 file picker + `ffprobe` (`Replace clip`)
//! - FFmpeg clip extension (`AI extend`)
//! - FFmpeg `lavfi` / Windows SAPI TTS `.wav` audio synthesis (`Generate audio`)
//! - FFmpeg timeline pre-rendering + cache cleanup (`Render >`)
//! - Local Whisper ASR launcher (`Transcript`)
//! - `%LOCALAPPDATA%\AlurStudio\User Data\Config\clip_presets.json` persistence (`Save preset`)

use std::path::{Path, PathBuf};
use std::sync::mpsc;

#[cfg(not(test))]
use ::timeline::parse_clip_presets_json;
use ::timeline::{
    estimate_audio_sync_lag_secs, serialize_clip_presets_json, SavedClipPreset,
};
use media::hidden_command;

use super::auto_captions_engine::{
    spawn_auto_captions_job, AutoCaptionRequest, CaptionAudioSource,
};
use super::media_context_menu::pick_single_file_win32;
use super::*;

/// Background async results delivered back to the UI thread for Timeline clip context actions.
pub enum TimelineContextAsyncResult {
    /// PCM cross-correlation alignment finished (`Sync video and audio`).
    AudioSyncFinished {
        target_clip_id: u64,
        new_start_secs: Option<f64>,
        confidence: f32,
    },
    /// User picked a replacement file via Win32 dialog (`Replace clip`).
    ReplaceClipPicked {
        clip_id: u64,
        probed: ImportedMediaAsset,
    },
    /// FFmpeg `AI extend` produced an extended MP4 clip in local cache.
    AiExtendFinished {
        source_clip_id: u64,
        at_start: bool,
        result: Result<ImportedMediaAsset, String>,
    },
    /// `Generate audio` synthesized a real `.wav` file ready to place on the Audio Track.
    GeneratedAudioFinished {
        anchor_start_secs: f64,
        result: Result<ImportedMediaAsset, String>,
    },
    /// `Render >` finished pre-rendering a timeline range to local MP4 cache.
    PrerenderFinished {
        start_secs: f64,
        end_secs: f64,
        result: Result<PathBuf, String>,
    },
}

/// Methods available in AlurStudio's local `AI extend` modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AiExtendMethod {
    #[default]
    SmoothSlowMotion,
    OpticalFlowInterp,
    FreezeTailHold,
}

impl AiExtendMethod {
    pub const ALL: [Self; 3] = [
        Self::SmoothSlowMotion,
        Self::OpticalFlowInterp,
        Self::FreezeTailHold,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::SmoothSlowMotion => "Smooth slow-motion",
            Self::OpticalFlowInterp => "Frame interpolation",
            Self::FreezeTailHold => "Seamless hold tail",
        }
    }
}

/// Real local audio generators offered by `Generate audio`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GenerateAudioKind {
    #[default]
    WhooshSfx,
    CinematicRiser,
    AmbientDrone,
    SoftRain,
    UiChime,
    VoiceoverTts,
}

impl GenerateAudioKind {
    pub const ALL: [Self; 6] = [
        Self::WhooshSfx,
        Self::CinematicRiser,
        Self::AmbientDrone,
        Self::SoftRain,
        Self::UiChime,
        Self::VoiceoverTts,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::WhooshSfx => "Whoosh SFX",
            Self::CinematicRiser => "Cinematic riser",
            Self::AmbientDrone => "Ambient drone",
            Self::SoftRain => "Soft rain ambience",
            Self::UiChime => "Bright chime",
            Self::VoiceoverTts => "Voiceover (TTS)",
        }
    }

    #[must_use]
    pub const fn file_tag(self) -> &'static str {
        match self {
            Self::WhooshSfx => "whoosh",
            Self::CinematicRiser => "riser",
            Self::AmbientDrone => "drone",
            Self::SoftRain => "rain",
            Self::UiChime => "chime",
            Self::VoiceoverTts => "voiceover",
        }
    }
}

pub(super) fn ensure_tl_ctx_async_sender(
    ui_state: &mut EditorUiState,
) -> mpsc::Sender<TimelineContextAsyncResult> {
    if let Some(ref tx) = ui_state.tl_ctx_async_tx {
        return tx.clone();
    }
    let (tx, rx) = mpsc::channel();
    ui_state.tl_ctx_async_tx = Some(tx.clone());
    ui_state.tl_ctx_async_rx = Some(rx);
    tx
}

/// Resolves the active project's isolated `Render` proxy cache folder
/// (`%LOCALAPPDATA%\AlurStudio\User Data\Cache\Projects\<draft_id>\Render`).
#[must_use]
pub(super) fn prerender_cache_dir() -> PathBuf {
    super::project_cache_subdir("Render")
}

/// Resolves `%LOCALAPPDATA%\AlurStudio\User Data\Config\clip_presets.json`.
#[must_use]
pub(super) fn clip_presets_config_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("AlurStudio")
        .join("User Data")
        .join("Config")
        .join("clip_presets.json")
}

fn generated_media_cache_dir(subdir: &str) -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("AlurStudio")
        .join("User Data")
        .join("Cache")
        .join(subdir)
}

/// Loads saved user clip presets from `clip_presets.json` once into `ui_state`.
pub(super) fn ensure_clip_presets_loaded(ui_state: &mut EditorUiState) {
    if ui_state.clip_presets_loaded {
        return;
    }
    ui_state.clip_presets_loaded = true;
    #[cfg(not(test))]
    {
        let path = clip_presets_config_path();
        if let Ok(raw) = std::fs::read_to_string(&path) {
            ui_state.saved_clip_presets = parse_clip_presets_json(&raw);
        }
    }
}

/// Persists `ui_state.saved_clip_presets` to `clip_presets.json`.
pub(super) fn persist_clip_presets(presets: &[SavedClipPreset]) -> Result<PathBuf, String> {
    let path = clip_presets_config_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Cannot create config dir: {e}"))?;
    }
    let json = serialize_clip_presets_json(presets);
    std::fs::write(&path, json.as_bytes()).map_err(|e| format!("Cannot write presets: {e}"))?;
    Ok(path)
}

/// Deletes all rendered proxy cache files inside `prerender_cache_dir()`.
/// Returns `(deleted_files, freed_bytes)`.
pub(super) fn clear_prerender_cache_dir() -> (usize, u64) {
    let dir = prerender_cache_dir();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return (0, 0);
    };
    let mut files = 0usize;
    let mut bytes = 0u64;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            if let Ok(md) = entry.metadata() {
                bytes = bytes.saturating_add(md.len());
            }
            if std::fs::remove_file(&p).is_ok() {
                files += 1;
            }
        }
    }
    (files, bytes)
}

/// Extracts a 100 Hz RMS amplitude envelope from `[trim_in..trim_in+dur]` of `path` via FFmpeg
/// (`8000 Hz` mono `f32le` PCM -> `80`-sample RMS windows).
fn extract_audio_envelope_100hz(path: &str, trim_in: f64, dur: f64) -> Vec<f32> {
    let clamped_dur = dur.clamp(0.2, 180.0);
    let Ok(out) = hidden_command("ffmpeg")
        .args([
            "-v",
            "error",
            "-ss",
            &format!("{:.3}", trim_in.max(0.0)),
            "-t",
            &format!("{clamped_dur:.3}"),
            "-i",
            path,
            "-vn",
            "-ac",
            "1",
            "-ar",
            "8000",
            "-f",
            "f32le",
            "pipe:1",
        ])
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() || out.stdout.len() < 320 {
        return Vec::new();
    }
    let samples: Vec<f32> = out
        .stdout
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
    const WIN: usize = 80; // 8000 Hz / 80 = 100 Hz envelope (10ms resolution)
    samples
        .chunks(WIN)
        .map(|chunk| {
            let sq: f32 = chunk.iter().map(|&s| s * s).sum();
            (sq / (chunk.len().max(1) as f32)).sqrt()
        })
        .collect()
}

/// Spawns real PCM cross-correlation alignment (`Sync video and audio`).
#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_audio_video_sync_worker(
    ref_start_secs: f64,
    ref_path: String,
    ref_trim_in: f64,
    ref_dur: f64,
    target_clip_id: u64,
    target_path: String,
    target_trim_in: f64,
    target_dur: f64,
    tx: mpsc::Sender<TimelineContextAsyncResult>,
    ctx: egui::Context,
) {
    std::thread::spawn(move || {
        let env_ref = extract_audio_envelope_100hz(&ref_path, ref_trim_in, ref_dur);
        let env_tgt = extract_audio_envelope_100hz(&target_path, target_trim_in, target_dur);
        let max_lag = ref_dur.max(target_dur).min(30.0);
        let result = estimate_audio_sync_lag_secs(&env_ref, &env_tgt, 100.0, max_lag);
        let (new_start_secs, confidence) = match result {
            Some((lag, conf)) => (Some((ref_start_secs + lag).max(0.0)), conf),
            None => (None, 0.0),
        };
        let _ = tx.send(TimelineContextAsyncResult::AudioSyncFinished {
            target_clip_id,
            new_start_secs,
            confidence,
        });
        ctx.request_repaint();
    });
}

/// Probes any local media file into an `ImportedMediaAsset` metadata template (id `0`)
/// using `media::probe_with_ffprobe` + extension classification.
fn probe_media_asset_from_path(path: &Path) -> Result<ImportedMediaAsset, String> {
    if !path.is_file() {
        return Err(format!("File not found: {}", path.display()));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let kind = match ext.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "bmp" | "gif" => MediaAssetKind::Photo,
        "mp3" | "wav" | "aac" | "flac" | "m4a" | "ogg" | "opus" => MediaAssetKind::Audio,
        _ => MediaAssetKind::Video,
    };
    let (raw_dur, w, h, fps) = media::probe_with_ffprobe(path);
    let duration_secs = if kind == MediaAssetKind::Photo {
        5.0
    } else if raw_dur > 0.05 {
        raw_dur
    } else {
        3.0
    };
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("media")
        .to_owned();
    Ok(ImportedMediaAsset {
        id: 0,
        path: path.to_string_lossy().replace('\\', "/"),
        file_name,
        kind,
        duration_secs,
        width: w.max(if kind == MediaAssetKind::Audio { 0 } else { 2 }),
        height: h.max(if kind == MediaAssetKind::Audio { 0 } else { 2 }),
        fps: if fps > 0.0 { fps } else { 30.0 },
        created_at_unix_ms: 0,
    })
}

/// Spawns Win32 file picker + `media::probe_with_ffprobe` for `Replace clip`.
pub(super) fn spawn_replace_clip_picker_worker(
    clip_id: u64,
    tx: mpsc::Sender<TimelineContextAsyncResult>,
    ctx: egui::Context,
) {
    std::thread::spawn(move || {
        let picked = pick_single_file_win32(
            "Replace clip",
            "Media files (*.mp4;*.mov;*.mkv;*.avi;*.webm;*.wmv;*.m4v;*.jpg;*.jpeg;*.png;*.webp;*.bmp;*.mp3;*.wav;*.aac;*.flac;*.m4a)\0*.mp4;*.mov;*.mkv;*.avi;*.webm;*.wmv;*.m4v;*.jpg;*.jpeg;*.png;*.webp;*.bmp;*.mp3;*.wav;*.aac;*.flac;*.m4a\0All files (*.*)\0*.*\0\0",
        );
        let Some(path) = picked else {
            return;
        };
        if let Ok(probed) = probe_media_asset_from_path(&path) {
            let _ = tx.send(TimelineContextAsyncResult::ReplaceClipPicked { clip_id, probed });
            ctx.request_repaint();
        }
    });
}

/// Builds deterministic FFmpeg arguments for `AI extend` (generating a real seamless tail/head MP4).
#[must_use]
pub(super) fn build_ai_extend_ffmpeg_args(
    src_path: &str,
    src_tail_start: f64,
    sample_dur: f64,
    extend_secs: f64,
    method: AiExtendMethod,
    out_path: &Path,
) -> Vec<String> {
    let ext = extend_secs.clamp(0.5, 10.0);
    let sample = sample_dur.clamp(0.4, 4.0);
    let slow_factor = (ext / sample).clamp(1.2, 6.0);
    let vf = match method {
        AiExtendMethod::SmoothSlowMotion => format!("setpts={slow_factor:.4}*PTS,fps=30"),
        AiExtendMethod::OpticalFlowInterp => {
            format!("setpts={slow_factor:.4}*PTS,minterpolate=fps=30:mi_mode=mci:mc_mode=aobmc")
        }
        AiExtendMethod::FreezeTailHold => {
            format!("tpad=stop_mode=clone:stop_duration={ext:.3},fps=30")
        }
    };
    vec![
        "-y".to_owned(),
        "-v".to_owned(),
        "error".to_owned(),
        "-ss".to_owned(),
        format!("{:.3}", src_tail_start.max(0.0)),
        "-t".to_owned(),
        format!("{sample:.3}"),
        "-i".to_owned(),
        src_path.to_owned(),
        "-an".to_owned(),
        "-vf".to_owned(),
        vf,
        "-t".to_owned(),
        format!("{ext:.3}"),
        "-c:v".to_owned(),
        "libx264".to_owned(),
        "-preset".to_owned(),
        "veryfast".to_owned(),
        "-pix_fmt".to_owned(),
        "yuv420p".to_owned(),
        out_path.to_string_lossy().into_owned(),
    ]
}

/// Spawns real FFmpeg `AI extend` worker generating a smooth extended clip on disk.
#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_ai_extend_worker(
    source_clip_id: u64,
    src_path: String,
    trim_in_secs: f64,
    trim_out_secs: f64,
    extend_secs: f64,
    at_start: bool,
    method: AiExtendMethod,
    tx: mpsc::Sender<TimelineContextAsyncResult>,
    ctx: egui::Context,
) {
    std::thread::spawn(move || {
        let dir = generated_media_cache_dir("AiExtend");
        if let Err(e) = std::fs::create_dir_all(&dir) {
            let _ = tx.send(TimelineContextAsyncResult::AiExtendFinished {
                source_clip_id,
                at_start,
                result: Err(format!("Cannot create cache folder: {e}")),
            });
            ctx.request_repaint();
            return;
        }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let out_path = dir.join(format!("ai_extend_{source_clip_id}_{stamp}.mp4"));
        let clip_dur = (trim_out_secs - trim_in_secs).max(0.5);
        let sample_dur = (clip_dur * 0.35).clamp(0.5, 2.0);
        let sample_start = if at_start {
            trim_in_secs
        } else {
            (trim_out_secs - sample_dur).max(trim_in_secs)
        };
        let args = build_ai_extend_ffmpeg_args(
            &src_path,
            sample_start,
            sample_dur,
            extend_secs,
            method,
            &out_path,
        );
        let res = match hidden_command("ffmpeg").args(&args).output() {
            Ok(out) if out.status.success() && out_path.exists() => {
                probe_media_asset_from_path(&out_path)
                    .map_err(|e| format!("Failed probing extended clip: {e}"))
            }
            Ok(out) => {
                let err = String::from_utf8_lossy(&out.stderr);
                Err(format!(
                    "FFmpeg extend failed: {}",
                    err.lines().next().unwrap_or("unknown error")
                ))
            }
            Err(e) => Err(format!("Cannot run ffmpeg: {e}")),
        };
        let _ = tx.send(TimelineContextAsyncResult::AiExtendFinished {
            source_clip_id,
            at_start,
            result: res,
        });
        ctx.request_repaint();
    });
}

/// Builds FFmpeg `lavfi` synthesis arguments for real local `Generate audio` SFX/ambience `.wav`.
#[must_use]
pub(super) fn build_generate_audio_ffmpeg_args(
    kind: GenerateAudioKind,
    duration_secs: f64,
    out_path: &Path,
) -> Vec<String> {
    let dur = duration_secs.clamp(0.5, 30.0);
    let fade_out = (dur - 0.35).max(0.05);
    let (src_expr, af) = match kind {
        GenerateAudioKind::WhooshSfx => (
            format!("anoisesrc=color=pink:amplitude=0.45:d={dur:.2}"),
            format!(
                "bandpass=f=650:width_type=h:w=900,afade=t=in:st=0:d={:.2},afade=t=out:st={fade_out:.2}:d=0.35",
                (dur * 0.4).min(0.6)
            ),
        ),
        GenerateAudioKind::CinematicRiser => (
            format!("aevalsrc='0.35*sin(2*PI*(90+260*t/{dur:.2})*t)':s=48000:d={dur:.2}"),
            format!("afade=t=in:st=0:d={:.2},afade=t=out:st={fade_out:.2}:d=0.25", (dur * 0.7).max(0.2)),
        ),
        GenerateAudioKind::AmbientDrone => (
            format!("aevalsrc='0.22*sin(2*PI*110*t)+0.16*sin(2*PI*165*t)+0.10*sin(2*PI*220*t)':s=48000:d={dur:.2}"),
            format!("lowpass=f=480,afade=t=in:st=0:d=0.4,afade=t=out:st={fade_out:.2}:d=0.35"),
        ),
        GenerateAudioKind::SoftRain => (
            format!("anoisesrc=color=brown:amplitude=0.35:d={dur:.2}"),
            format!("highpass=f=220,lowpass=f=4200,afade=t=in:st=0:d=0.3,afade=t=out:st={fade_out:.2}:d=0.35"),
        ),
        GenerateAudioKind::UiChime | GenerateAudioKind::VoiceoverTts => (
            format!("aevalsrc='0.32*sin(2*PI*880*t)*exp(-3*t)+0.22*sin(2*PI*1320*t)*exp(-4*t)':s=48000:d={dur:.2}"),
            format!("afade=t=out:st={fade_out:.2}:d=0.2"),
        ),
    };
    vec![
        "-y".to_owned(),
        "-v".to_owned(),
        "error".to_owned(),
        "-f".to_owned(),
        "lavfi".to_owned(),
        "-i".to_owned(),
        src_expr,
        "-af".to_owned(),
        af,
        "-ar".to_owned(),
        "48000".to_owned(),
        "-ac".to_owned(),
        "2".to_owned(),
        out_path.to_string_lossy().into_owned(),
    ]
}

/// Spawns real local audio synthesis (`Generate audio`) into a `.wav` file placed on the Audio Track.
pub(super) fn spawn_generate_audio_worker(
    kind: GenerateAudioKind,
    duration_secs: f64,
    tts_text: String,
    anchor_start_secs: f64,
    tx: mpsc::Sender<TimelineContextAsyncResult>,
    ctx: egui::Context,
) {
    std::thread::spawn(move || {
        let dir = generated_media_cache_dir("GeneratedAudio");
        if let Err(e) = std::fs::create_dir_all(&dir) {
            let _ = tx.send(TimelineContextAsyncResult::GeneratedAudioFinished {
                anchor_start_secs,
                result: Err(format!("Cannot create audio folder: {e}")),
            });
            ctx.request_repaint();
            return;
        }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let out_path = dir.join(format!("gen_{}_{stamp}.wav", kind.file_tag()));

        let ok = if kind == GenerateAudioKind::VoiceoverTts && !tts_text.trim().is_empty() {
            // Synthesize real spoken voiceover WAV via built-in Windows SAPI `System.Speech`.
            let safe_text = tts_text.replace('\'', "''");
            let safe_path = out_path.to_string_lossy().replace('\'', "''");
            let ps = format!(
                "Add-Type -AssemblyName System.Speech; \
                 $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
                 $s.SetOutputToWaveFile('{safe_path}'); \
                 $s.Speak('{safe_text}'); \
                 $s.Dispose()"
            );
            hidden_command("powershell")
                .args(["-NoProfile", "-NonInteractive", "-Command", &ps])
                .output()
                .is_ok_and(|o| o.status.success() && out_path.exists())
        } else {
            let args = build_generate_audio_ffmpeg_args(kind, duration_secs, &out_path);
            hidden_command("ffmpeg")
                .args(&args)
                .output()
                .is_ok_and(|o| o.status.success() && out_path.exists())
        };

        let result = if ok {
            probe_media_asset_from_path(&out_path)
                .map_err(|e| format!("Failed probing generated audio: {e}"))
        } else {
            Err("Audio synthesis failed".to_owned())
        };
        let _ = tx.send(TimelineContextAsyncResult::GeneratedAudioFinished {
            anchor_start_secs,
            result,
        });
        ctx.request_repaint();
    });
}

/// Spawns a real FFmpeg background pre-render worker for `[start_secs..end_secs]` (`Render >`).
pub(super) fn spawn_prerender_range_worker(
    state: &EditorWorkspaceState,
    start_secs: f64,
    end_secs: f64,
    tx: mpsc::Sender<TimelineContextAsyncResult>,
    ctx: egui::Context,
) {
    let snap = crate::export_dialog::build_timeline_export_snapshot(state);
    let dur = (end_secs - start_secs).max(0.2);
    // Find lead visual clip covering [start_secs..end_secs] to render a fast 720p H.264 proxy segment.
    let lead_clip = snap
        .clips
        .iter()
        .find(|c| c.include_video && c.start_secs < end_secs && c.start_secs + c.duration_secs > start_secs)
        .cloned();
    let cache_scope = super::active_project_cache_scope();
    std::thread::spawn(move || {
        super::pin_worker_thread_cache_scope(&cache_scope);
        let dir = prerender_cache_dir();
        if let Err(e) = std::fs::create_dir_all(&dir) {
            let _ = tx.send(TimelineContextAsyncResult::PrerenderFinished {
                start_secs,
                end_secs,
                result: Err(format!("Cannot create render cache dir: {e}")),
            });
            ctx.request_repaint();
            return;
        }
        let s_ms = (start_secs * 1000.0).round() as u64;
        let e_ms = (end_secs * 1000.0).round() as u64;
        let out_path = dir.join(format!("prerender_{s_ms}_{e_ms}.mp4"));

        let mut args = vec!["-y".to_owned(), "-v".to_owned(), "error".to_owned()];
        if let Some(clip) = lead_clip
            && clip.path.exists()
        {
            let local_ss = (start_secs - clip.start_secs).max(0.0) + clip.trim_in_secs;
            if clip.kind == MediaAssetKind::Photo {
                args.extend([
                    "-loop".to_owned(),
                    "1".to_owned(),
                    "-i".to_owned(),
                    clip.path.to_string_lossy().into_owned(),
                ]);
            } else {
                args.extend([
                    "-ss".to_owned(),
                    format!("{local_ss:.3}"),
                    "-i".to_owned(),
                    clip.path.to_string_lossy().into_owned(),
                ]);
            }
        } else {
            args.extend([
                "-f".to_owned(),
                "lavfi".to_owned(),
                "-i".to_owned(),
                format!("color=c=black:s=1280x720:r=30:d={dur:.3}"),
            ]);
        }
        args.extend([
            "-t".to_owned(),
            format!("{dur:.3}"),
            "-vf".to_owned(),
            "scale=1280:720:force_original_aspect_ratio=decrease,pad=1280:720:(ow-iw)/2:(oh-ih)/2,fps=30".to_owned(),
            "-c:v".to_owned(),
            "libx264".to_owned(),
            "-preset".to_owned(),
            "ultrafast".to_owned(),
            "-crf".to_owned(),
            "26".to_owned(),
            "-an".to_owned(),
            "-pix_fmt".to_owned(),
            "yuv420p".to_owned(),
            out_path.to_string_lossy().into_owned(),
        ]);

        let result = match hidden_command("ffmpeg").args(&args).output() {
            Ok(out) if out.status.success() && out_path.exists() => Ok(out_path),
            Ok(out) => Err(format!(
                "Pre-render failed: {}",
                String::from_utf8_lossy(&out.stderr)
                    .lines()
                    .next()
                    .unwrap_or("ffmpeg error")
            )),
            Err(e) => Err(format!("Cannot run ffmpeg: {e}")),
        };
        let _ = tx.send(TimelineContextAsyncResult::PrerenderFinished {
            start_secs,
            end_secs,
            result,
        });
        ctx.request_repaint();
    });
}

/// Launches AlurStudio's real local Whisper ASR engine (`auto_captions_engine`) directly on the
/// selected timeline clip(s) (`Transcript ◆`) and switches Panel 2 to the `Captions` tab.
pub(super) fn launch_transcript_for_selected_clips(
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    target_clip_ids: &[u64],
    ctx: egui::Context,
    now: f64,
) -> bool {
    if ui_state.auto_caption_job.is_some() {
        ui_state.show_timeline_toast("Transcription is already running...", now);
        return false;
    }
    let mut sources = Vec::new();
    for &cid in target_clip_ids {
        let Some(clip) = state.timeline_clips.iter().find(|c| c.id == cid) else {
            continue;
        };
        if clip.disabled || state.is_track_muted(clip.track_index) {
            continue;
        }
        let gain = clip.volume_linear_gain();
        if gain <= 1e-4 {
            continue;
        }
        let Some(asset) = state.media_by_id(clip.media_id) else {
            continue;
        };
        if !matches!(asset.kind, MediaAssetKind::Video | MediaAssetKind::Audio) {
            continue;
        }
        let path = PathBuf::from(&asset.path);
        if !path.is_file() {
            continue;
        }
        sources.push(CaptionAudioSource {
            path,
            timeline_start_secs: clip.start_secs,
            trim_in_secs: clip.trim_in_secs,
            duration_secs: clip.duration_secs(),
            linear_gain: gain,
        });
    }
    if let Err(toast_msg) = super::auto_captions_engine::validate_transcript_sources(&sources) {
        ui_state.show_timeline_toast(toast_msg, now);
        return false;
    }
    state.caption_inspector_tab = 0; // Panel 2 `Captions` transcript view
    state.caption_filter_words_mode = false;
    let req = AutoCaptionRequest {
        sources,
        spoken_language: "Auto detect".to_owned(),
        bilingual_language: None,
        identify_filler_words: false,
        delete_current_captions: false,
        is_lyrics: false,
    };
    ui_state.auto_caption_job = Some(spawn_auto_captions_job(req, ctx, now));
    true
}

/// Polls all Timeline clip context menu async results (`Split scenes`, `Sync video and audio`,
/// `Replace clip`, `AI extend`, `Generate audio`, `Render >`).
pub(super) fn poll_timeline_context_async(
    ui: &egui::Ui,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
) {
    let mut results = Vec::new();
    if let Some(ref rx) = ui_state.tl_ctx_async_rx {
        while let Ok(res) = rx.try_recv() {
            results.push(res);
        }
    }
    if results.is_empty() {
        return;
    }
    let now = ui.input(|i| i.time);
    for res in results {
        match res {
            TimelineContextAsyncResult::AudioSyncFinished {
                target_clip_id,
                new_start_secs,
                confidence,
            } => {
                if let Some(new_start) = new_start_secs
                    && state.apply_audio_sync_position(target_clip_id, new_start)
                {
                    state.auto_saved_time = Some(media_import::local_time_hms());
                    ui_state.reset_player_cache();
                    ui_state.show_timeline_toast(
                        format!("Video synced to sound ({:.0}% match)", confidence * 100.0),
                        now,
                    );
                } else {
                    ui_state.show_timeline_toast("Couldn't sync video to sound", now);
                }
            }
            TimelineContextAsyncResult::ReplaceClipPicked { clip_id, probed } => {
                let (new_media_id, _) = state.upsert_imported_media(
                    probed.path.clone(),
                    probed.file_name.clone(),
                    probed.kind,
                    probed.duration_secs,
                    probed.width,
                    probed.height,
                    probed.fps,
                    media_import::local_time_hms(),
                );
                if state.replace_timeline_clip_media(clip_id, new_media_id) {
                    state.select_single_timeline_clip(clip_id);
                    state.auto_saved_time = Some(media_import::local_time_hms());
                    ui_state.reset_player_cache();
                    if let Some(asset) = state.media_by_id(new_media_id) {
                        ui_state.ensure_asset_scrub_cache(asset, ui.ctx().clone());
                    }
                    ui_state.show_timeline_toast(
                        format!("Clip replaced with {}", probed.file_name),
                        now,
                    );
                }
            }
            TimelineContextAsyncResult::AiExtendFinished {
                source_clip_id,
                at_start,
                result,
            } => {
                ui_state.ai_extend_busy = false;
                match result {
                    Ok(probed) => {
                        let (new_mid, _) = state.upsert_imported_media(
                            probed.path.clone(),
                            probed.file_name.clone(),
                            probed.kind,
                            probed.duration_secs,
                            probed.width,
                            probed.height,
                            probed.fps,
                            media_import::local_time_hms(),
                        );
                        let anchor = state
                            .timeline_clips
                            .iter()
                            .find(|c| c.id == source_clip_id)
                            .map(|c| {
                                (
                                    c.track_index,
                                    if at_start { c.start_secs } else { c.end_secs() },
                                )
                            });
                        let (track_idx, insert_t) =
                            anchor.unwrap_or((0, state.timeline_duration_secs()));
                        let _ = state.add_media_to_timeline_on_track(
                            new_mid,
                            0.0,
                            1.0,
                            track_idx,
                            insert_t,
                            false,
                            media_import::local_time_hms(),
                        );
                        ui_state.reset_player_cache();
                        if let Some(asset) = state.media_by_id(new_mid) {
                            ui_state.ensure_asset_scrub_cache(asset, ui.ctx().clone());
                        }
                        ui_state.show_timeline_toast(
                            format!("AI extend added {:.1}s segment", probed.duration_secs),
                            now,
                        );
                    }
                    Err(e) => {
                        ui_state.show_toast(e, now);
                    }
                }
            }
            TimelineContextAsyncResult::GeneratedAudioFinished {
                anchor_start_secs,
                result,
            } => {
                ui_state.generate_audio_busy = false;
                match result {
                    Ok(probed) => {
                        let (new_mid, _) = state.upsert_imported_media(
                            probed.path.clone(),
                            probed.file_name.clone(),
                            probed.kind,
                            probed.duration_secs,
                            probed.width,
                            probed.height,
                            probed.fps,
                            media_import::local_time_hms(),
                        );
                        let track_idx = ::timeline::audio_track_index(0);
                        let _ = state.add_media_to_timeline_on_track(
                            new_mid,
                            0.0,
                            1.0,
                            track_idx,
                            anchor_start_secs,
                            false,
                            media_import::local_time_hms(),
                        );
                        ui_state.reset_player_cache();
                        ui_state.show_timeline_toast(
                            format!("Generated audio added: {}", probed.file_name),
                            now,
                        );
                    }
                    Err(e) => {
                        ui_state.show_toast(e, now);
                    }
                }
            }
            TimelineContextAsyncResult::PrerenderFinished {
                start_secs,
                end_secs,
                result,
            } => {
                ui_state.prerender_busy = false;
                match result {
                    Ok(_path) => {
                        state.add_prerendered_range(start_secs, end_secs);
                        ui_state.show_timeline_toast(
                            format!(
                                "Rendered {:.1}s – {:.1}s to cache",
                                start_secs, end_secs
                            ),
                            now,
                        );
                    }
                    Err(e) => {
                        ui_state.show_toast(e, now);
                    }
                }
            }
        }
    }
    ui.ctx().request_repaint();
}
