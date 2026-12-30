//! Background word-level transcription & acoustic boundary refinement worker for
//! CapCut `10.1.0.4336` Transcript-based editing (`TranscriptEditViewModel` / `text_cut`).
//!
//! Pipeline:
//! 1. Validates target clip(s) (Audio clips, Video clips, or multi-selection) using CapCut's exact
//!    rules (`<= 2 hours`, unmuted, enabled, valid audio stream).
//! 2. Checks the per-project isolated cache (`Cache/Projects/<draft_id>/Transcript/`) unless
//!    `force_retranscribe` was requested.
//! 3. Extracts exact source-speed 16 kHz mono PCM16 WAV per clip (`ffmpeg -vn -sn -dn`).
//! 4. Computes a 10 ms RMS energy envelope + adaptive VAD check (`No speech in your video.`).
//! 5. Runs local OpenBLAS `whisper-cli.exe` (`-ojf` word-level token timestamps) with CapCut's
//!    exact 6 progress stages (`Preparing -> Extracting -> Preprocessing -> Upload -> Recognize -> Transcribe`).
//! 6. Snaps every recognized word's `[start, end]` inward against 10 ms acoustic silence valleys
//!    (with a `15 ms` breath/release cushion) so deleting words or pauses cuts cleanly without clicks
//!    or clipped syllables, and emits a lossless [`timeline::TranscriptDocument`].

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::UNIX_EPOCH;

use capcut_core::editor::MediaAssetKind;
use eframe::egui;
use timeline::{
    build_transcript_document, EditorWorkspaceState, RawTranscriptWordInput, TranscriptBaseClip,
    TranscriptDocument,
};

use super::auto_captions_engine::{
    detect_speech_segments_pcm16, extract_timeline_mix_wav, make_temp_wav_path,
    map_range_permille, read_wav_pcm16_mono, run_local_whisper_cli, run_whisper_cpp_word_level,
    run_windows_sapi_stt, set_progress, split_phrase_into_timed_words, validate_transcript_sources,
    CaptionAudioSource, TimedWord, ASR_LEAD_PAD_SECS, WHISPER_MODEL_FILE,
};
use super::EditorUiState;

/// Exact CapCut `10.1.0.4336` `en.po` error text when no speech is detected (`pc_text_cut_no_speech_your_video`).
pub(super) const MSG_NO_SPEECH_IN_VIDEO: &str = "No speech in your video.";
/// Exact CapCut `10.1.0.4336` `en.po` message when no clip is available to transcribe.
#[allow(dead_code)]
pub(super) const MSG_NO_CLIP_TO_TRANSCRIBE: &str =
    "No video clip in the main track. Add clips to the main track and transcribe again.";

/// Exact CapCut `10.1.0.4336` `TranscriptEditViewModel::TranscriptStage` mapping (`TranscriptEditView.qml`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub(super) enum TranscriptJobStage {
    Preparing = 0,
    Extracting = 1,
    Preprocessing = 2,
    Uploading = 3,
    Recognizing = 4,
    Transcribing = 5,
}

impl TranscriptJobStage {
    #[must_use]
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Preparing,
            1 => Self::Extracting,
            2 => Self::Preprocessing,
            3 => Self::Uploading,
            4 => Self::Recognizing,
            _ => Self::Transcribing,
        }
    }
}

/// Top-level visual state of `TranscriptEditView.qml` (4 exact CapCut states + Closed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum TranscriptViewStatus {
    Closed,
    Transcribing,
    TranscriptDone,
    ReTranscript(String),
    TranscriptFailed(String),
}

impl Default for TranscriptViewStatus {
    fn default() -> Self {
        Self::Closed
    }
}

/// Outcome returned by the background transcription worker.
pub(super) enum TranscriptWorkerOutcome {
    Done(TranscriptDocument),
    NoSpeech(String),
    RetryableError(String),
    Cancelled,
}

/// Active background word-level transcription handle.
pub(super) struct TranscriptWorkerJob {
    pub progress_permille: Arc<AtomicU32>,
    pub stage: Arc<AtomicU8>,
    pub cancel_flag: Arc<AtomicBool>,
    pub rx: mpsc::Receiver<TranscriptWorkerOutcome>,
    pub started_at: f64,
    pub last_tick_at: f64,
    pub displayed_permille: f32,
    pub total_audio_secs: f64,
}

impl TranscriptWorkerJob {
    #[must_use]
    pub(super) fn stage(&self) -> TranscriptJobStage {
        TranscriptJobStage::from_u8(self.stage.load(Ordering::Relaxed))
    }

    pub(super) fn advance_display_progress(&mut self, now: f64) -> u32 {
        let dt = ((now - self.last_tick_at).clamp(0.0, 0.25)) as f32;
        self.last_tick_at = now;
        let real = self.progress_permille.load(Ordering::Relaxed).min(990) as f32;
        if self.displayed_permille < real {
            let diff = real - self.displayed_permille;
            let step = (diff * (dt * 18.0).clamp(0.25, 0.90)).max(diff.min(260.0 * dt + 4.0));
            self.displayed_permille = (self.displayed_permille + step).min(real);
        }
        ((self.displayed_permille / 10.0).floor() as u32).min(99)
    }

    pub(super) fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::Relaxed);
    }
}

#[derive(Debug, Clone)]
struct ClipTranscribeTask {
    template_idx: usize,
    base: TranscriptBaseClip,
    source_path: PathBuf,
    linear_gain: f32,
}

/// Resolves target clip IDs for `Transcript` matching CapCut `10.1.0.4336`:
/// - Uses explicit `target_clip_ids` if non-empty (works for selected Audio clips, Video clips, or multi-selection!).
/// - Falls back to all audible clips on Main Track (`track_index == 0`), or Audio Track 0 if Main Track has none.
#[must_use]
fn collect_transcript_clip_tasks(
    state: &EditorWorkspaceState,
    target_clip_ids: &[u64],
) -> (Vec<ClipTranscribeTask>, Vec<CaptionAudioSource>) {
    let mut candidate_ids: Vec<u64> = if !target_clip_ids.is_empty() {
        target_clip_ids.to_vec()
    } else {
        let main_ids: Vec<u64> = state
            .timeline_clips
            .iter()
            .filter(|c| c.track_index == 0 && !c.disabled && !state.is_track_muted(0))
            .map(|c| c.id)
            .collect();
        if !main_ids.is_empty() {
            main_ids
        } else {
            state
                .timeline_clips
                .iter()
                .filter(|c| !c.disabled && !state.is_track_muted(c.track_index))
                .map(|c| c.id)
                .collect()
        }
    };

    // Sort chronologically along the timeline so word order matches playback order.
    let mut clips: Vec<timeline::TimelineClip> = candidate_ids
        .drain(..)
        .filter_map(|cid| state.timeline_clips.iter().find(|c| c.id == cid).cloned())
        .collect();
    clips.sort_by(|a, b| {
        a.start_secs
            .total_cmp(&b.start_secs)
            .then_with(|| a.track_index.cmp(&b.track_index))
            .then_with(|| a.id.cmp(&b.id))
    });

    // If multiple clips across different tracks were picked implicitly, scope to the primary track
    // of the first selected clip so ripple-editing stays deterministic and clean.
    if let Some(primary_track) = clips.first().map(|c| c.track_index) {
        clips.retain(|c| c.track_index == primary_track);
    }

    let mut tasks = Vec::new();
    let mut sources = Vec::new();
    for clip in clips {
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
        let dur = clip.duration_secs();
        if dur < 0.05 {
            continue;
        }
        let template_idx = tasks.len();
        sources.push(CaptionAudioSource {
            path: path.clone(),
            timeline_start_secs: clip.start_secs.max(0.0),
            trim_in_secs: clip.trim_in_secs.max(0.0),
            duration_secs: dur,
            linear_gain: gain,
        });
        tasks.push(ClipTranscribeTask {
            template_idx,
            base: TranscriptBaseClip {
                original_clip_id: clip.id,
                track_index: clip.track_index,
                orig_start_secs: clip.start_secs,
                orig_end_secs: clip.end_secs(),
                template: clip,
            },
            source_path: path,
            linear_gain: gain,
        });
    }
    (tasks, sources)
}

/// Computes a per-project cache key over all clip source files & `[trim_in, trim_out]` ranges.
#[must_use]
fn compute_transcript_cache_key(tasks: &[ClipTranscribeTask]) -> u64 {
    let mut h = DefaultHasher::new();
    WHISPER_MODEL_FILE.hash(&mut h);
    tasks.len().hash(&mut h);
    for t in tasks {
        t.source_path.hash(&mut h);
        if let Ok(meta) = std::fs::metadata(&t.source_path) {
            meta.len().hash(&mut h);
            if let Ok(mt) = meta.modified()
                && let Ok(d) = mt.duration_since(UNIX_EPOCH)
            {
                d.as_secs().hash(&mut h);
                d.subsec_nanos().hash(&mut h);
            }
        }
        ((t.base.template.trim_in_secs * 1000.0).round() as i64).hash(&mut h);
        ((t.base.template.trim_out_secs * 1000.0).round() as i64).hash(&mut h);
    }
    h.finish()
}

#[cfg(not(test))]
fn transcript_disk_cache_dir() -> PathBuf {
    super::project_cache_subdir("Transcript")
}

fn load_transcript_cache(key: u64) -> Option<(String, Vec<RawTranscriptWordInput>)> {
    #[cfg(test)]
    {
        let _ = key;
        None
    }
    #[cfg(not(test))]
    {
        let path = transcript_disk_cache_dir().join(format!("tr_{key:016x}.tsv"));
        let raw = std::fs::read_to_string(path).ok()?;
        parse_transcript_words_tsv(&raw, WHISPER_MODEL_FILE)
    }
}

fn save_transcript_cache(key: u64, lang: &str, words: &[RawTranscriptWordInput]) {
    #[cfg(test)]
    {
        let _ = (key, lang, words);
    }
    #[cfg(not(test))]
    {
        if words.is_empty() {
            return;
        }
        let dir = transcript_disk_cache_dir();
        if std::fs::create_dir_all(&dir).is_err() {
            return;
        }
        let final_path = dir.join(format!("tr_{key:016x}.tsv"));
        let tmp_path = dir.join(format!("tr_{key:016x}.{}.tmp", std::process::id()));
        let body = serialize_transcript_words_tsv(lang, words, WHISPER_MODEL_FILE);
        if std::fs::write(&tmp_path, body.as_bytes()).is_ok() {
            let _ = std::fs::remove_file(&final_path);
            if std::fs::rename(&tmp_path, &final_path).is_err() {
                let _ = std::fs::remove_file(&tmp_path);
            }
        }
    }
}

pub(super) fn serialize_transcript_words_tsv(
    lang: &str,
    words: &[RawTranscriptWordInput],
    model_tag: &str,
) -> String {
    let clean_lang = lang.replace(['\t', '\n', '\r'], " ");
    let mut out = format!("# alur_transcript_v1 model={model_tag}\tlang={clean_lang}\n");
    for w in words {
        let safe_txt = w.text.replace(['\t', '\n', '\r'], " ");
        out.push_str(&format!(
            "{}\t{:.4}\t{:.4}\t{safe_txt}\n",
            w.template_idx, w.source_start_secs, w.source_end_secs
        ));
    }
    out
}

pub(super) fn parse_transcript_words_tsv(
    raw: &str,
    expected_model_tag: &str,
) -> Option<(String, Vec<RawTranscriptWordInput>)> {
    let mut lines = raw.lines();
    let header = lines.next()?.trim();
    let expected_prefix = format!("# alur_transcript_v1 model={expected_model_tag}\tlang=");
    let lang = header.strip_prefix(&expected_prefix)?.trim().to_owned();
    let mut words = Vec::new();
    for line in lines {
        if line.trim().is_empty() {
            continue;
        }
        let mut parts = line.splitn(4, '\t');
        let t_idx = parts.next()?.trim().parse::<usize>().ok()?;
        let s = parts.next()?.trim().parse::<f64>().ok()?;
        let e = parts.next()?.trim().parse::<f64>().ok()?;
        let txt = parts.next()?.trim().to_owned();
        if s.is_finite() && e.is_finite() && e > s && !txt.is_empty() {
            words.push(RawTranscriptWordInput {
                template_idx: t_idx,
                source_start_secs: s,
                source_end_secs: e,
                text: txt,
            });
        }
    }
    (!words.is_empty()).then_some((lang, words))
}

/// Acoustic 10 ms RMS silence-valley word boundary refiner:
/// trims excess leading/trailing silence out of Whisper word spans while preserving a `15 ms`
/// consonant/release cushion, so deleting words/fillers cuts cleanly at quiet valleys and
/// genuine acoustic pauses (`>= 0.10s`) are exposed accurately.
pub(super) fn refine_word_boundaries_pcm16(
    words: &mut [TimedWord],
    samples: &[i16],
    sample_rate: u32,
    lead_pad_secs: f64,
    max_clip_dur: f64,
) {
    let sr = sample_rate.max(8_000) as usize;
    let frame_len = (sr / 100).max(80); // 10 ms frame
    if samples.len() < frame_len || words.is_empty() {
        return;
    }
    let frame_secs = frame_len as f64 / sr as f64;
    let mut energies = Vec::with_capacity(samples.len() / frame_len);
    for chunk in samples.chunks_exact(frame_len) {
        let sum_sq: f64 = chunk
            .iter()
            .map(|&s| {
                let n = f64::from(s) / 32768.0;
                n * n
            })
            .sum();
        energies.push((sum_sq / frame_len as f64).sqrt());
    }
    if energies.is_empty() {
        return;
    }
    let peak = energies.iter().copied().fold(0.0_f64, f64::max);
    if peak < 0.008 {
        return;
    }
    let mut sorted = energies.clone();
    sorted.sort_by(f64::total_cmp);
    let noise_floor = sorted[sorted.len() / 5];
    let threshold = (noise_floor * 2.4).max(peak * 0.075).max(0.008);

    const MIN_WORD_SECS: f64 = 0.07;
    const CUSHION_SECS: f64 = 0.015;

    let mut prev_end = 0.0_f64;
    for w in words.iter_mut() {
        let s = w.start_secs.clamp(prev_end, max_clip_dur);
        let e = w.end_secs.clamp(s, max_clip_dur);
        let dur = e - s;
        if dur > MIN_WORD_SECS + 0.04 {
            // Allow scanning the full margin around the word (preserving at least MIN_WORD_SECS)
            // so any Silero-VAD inter-word pause absorbed into a stretched segment edge is trimmed
            // cleanly down to exact acoustic speech onset/offset (+/- 15 ms cushion).
            let max_trim = (dur - MIN_WORD_SECS).max(0.0);
            let f_start = (((s + lead_pad_secs) / frame_secs).floor() as usize).min(energies.len() - 1);
            let f_end = (((e + lead_pad_secs) / frame_secs).ceil() as usize).min(energies.len());
            if f_end > f_start + 2 {
                // Trim leading silence inside `[s, s + max_trim]`
                let f_scan_lo_max =
                    (((s + max_trim + lead_pad_secs) / frame_secs).floor() as usize).min(f_end - 1);
                let mut new_s = s;
                if let Some(first_active) = (f_start..=f_scan_lo_max).find(|&fi| energies[fi] >= threshold)
                    && first_active > f_start
                {
                    let candidate = (first_active as f64 * frame_secs - lead_pad_secs - CUSHION_SECS)
                        .clamp(s, e - MIN_WORD_SECS);
                    if candidate > new_s {
                        new_s = candidate;
                    }
                }
                // Trim trailing silence inside `[e - max_trim, e]`
                let f_scan_hi_min = (((e - max_trim + lead_pad_secs).max(0.0) / frame_secs).ceil()
                    as usize)
                    .clamp(f_start, f_end - 1);
                let mut new_e = e;
                if let Some(last_active) = (f_scan_hi_min..f_end)
                    .rev()
                    .find(|&fi| energies[fi] >= threshold)
                    && last_active + 1 < f_end
                {
                    let candidate = ((last_active + 1) as f64 * frame_secs - lead_pad_secs + CUSHION_SECS)
                        .clamp(new_s + MIN_WORD_SECS, e);
                    if candidate < new_e {
                        new_e = candidate;
                    }
                }
                w.start_secs = new_s.max(prev_end);
                w.end_secs = new_e.max(w.start_secs + 0.04).min(max_clip_dur);
            } else {
                w.start_secs = s;
                w.end_secs = e;
            }
        } else {
            w.start_secs = s;
            w.end_secs = e;
        }
        prev_end = w.end_secs;
    }
}

/// Launches CapCut `10.1.0.4336` Transcript-based editing (`TranscriptEditViewContainer` in Panel 1)
/// for the given `target_clip_ids` (Audio clips, Video clips, or multi-selection).
/// Returns `true` when transcription starts or opens cleanly, or `false` on validation failure
/// (showing CapCut's exact white `VEToast`).
pub(super) fn start_transcript_mode_for_clips(
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    target_clip_ids: &[u64],
    force_retranscribe: bool,
    ctx: egui::Context,
    now: f64,
) -> bool {
    if ui_state.transcript_ui.job.is_some() {
        ui_state.transcript_ui.open = true;
        ui_state.transcript_ui.status = TranscriptViewStatus::Transcribing;
        return true;
    }

    let (tasks, sources) = collect_transcript_clip_tasks(state, target_clip_ids);
    if let Err(toast_msg) = validate_transcript_sources(&sources) {
        ui_state.show_timeline_toast(toast_msg, now);
        return false;
    }

    // If a live transcript for the exact same managed clip(s) is already loaded and user just
    // clicked the Transcript toolbar toggle, simply reveal it without wasting CPU!
    if !force_retranscribe
        && let Some(ref doc) = state.transcript_doc
        && !doc.draft_changed_banner
        && !tasks.is_empty()
        && tasks
            .iter()
            .all(|t| doc.managed_clip_ids.contains(&t.base.original_clip_id))
    {
        ui_state.transcript_ui.open = true;
        ui_state.transcript_ui.status = TranscriptViewStatus::TranscriptDone;
        return true;
    }

    let total_audio_secs: f64 = tasks
        .iter()
        .map(|t| (t.base.template.trim_out_secs - t.base.template.trim_in_secs).max(0.0))
        .sum();
    let cache_key = compute_transcript_cache_key(&tasks);

    // Open Panel 1 Transcript dock immediately in CapCut's `Transcribing` view!
    ui_state.transcript_ui.open = true;
    ui_state.transcript_ui.status = TranscriptViewStatus::Transcribing;
    ui_state.transcript_ui.clear_selection_and_popups();

    let progress_permille = Arc::new(AtomicU32::new(20));
    let stage = Arc::new(AtomicU8::new(TranscriptJobStage::Preparing as u8));
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel();

    let p_bg = Arc::clone(&progress_permille);
    let st_bg = Arc::clone(&stage);
    let c_bg = Arc::clone(&cancel_flag);
    let cache_scope = super::active_project_cache_scope();
    let ctx_bg = ctx.clone();

    let _ = thread::Builder::new()
        .name("alur-transcript-asr".to_owned())
        .spawn(move || {
            super::pin_worker_thread_cache_scope(&cache_scope);
            let outcome = run_transcript_pipeline(
                tasks,
                cache_key,
                force_retranscribe,
                &p_bg,
                &st_bg,
                &c_bg,
                &ctx_bg,
            );
            let _ = tx.send(outcome);
            ctx_bg.request_repaint();
        });

    ui_state.transcript_ui.job = Some(TranscriptWorkerJob {
        progress_permille,
        stage,
        cancel_flag,
        rx,
        started_at: now,
        last_tick_at: now,
        displayed_permille: 20.0,
        total_audio_secs,
    });
    true
}

fn run_transcript_pipeline(
    tasks: Vec<ClipTranscribeTask>,
    cache_key: u64,
    force_retranscribe: bool,
    progress: &AtomicU32,
    stage: &AtomicU8,
    cancel_flag: &AtomicBool,
    ctx: &egui::Context,
) -> TranscriptWorkerOutcome {
    if cancel_flag.load(Ordering::Relaxed) {
        return TranscriptWorkerOutcome::Cancelled;
    }

    let base_clips: Vec<TranscriptBaseClip> = tasks.iter().map(|t| t.base.clone()).collect();

    // 0. Per-project isolated cache hit (instant reopen within the same project!).
    if !force_retranscribe
        && let Some((cached_lang, cached_words)) = load_transcript_cache(cache_key)
    {
        set_progress(progress, ctx, 1000);
        if let Some(doc) = build_transcript_document(base_clips.clone(), cached_words, cached_lang) {
            return TranscriptWorkerOutcome::Done(doc);
        }
    }

    stage.store(TranscriptJobStage::Preparing as u8, Ordering::Relaxed);
    set_progress(progress, ctx, 60);

    let total_tasks = tasks.len().max(1);
    let mut all_raw_words: Vec<RawTranscriptWordInput> = Vec::new();
    let mut resolved_lang = "Auto detect".to_owned();
    let mut any_extracted = false;
    let mut any_speech_detected = false;

    for (idx, task) in tasks.iter().enumerate() {
        if cancel_flag.load(Ordering::Relaxed) {
            return TranscriptWorkerOutcome::Cancelled;
        }
        let clip_in = task.base.template.trim_in_secs.max(0.0);
        let clip_out = task.base.template.trim_out_secs.max(clip_in + 0.05);
        let src_dur = clip_out - clip_in;

        // Allocate `[100..300]` Extraction, `[300..450]` Preprocessing, `[450..990]` ASR per clip.
        let extract_lo = map_range_permille((100, 300), idx as f64 / total_tasks as f64);
        let extract_hi = map_range_permille((100, 300), (idx + 1) as f64 / total_tasks as f64);
        stage.store(TranscriptJobStage::Extracting as u8, Ordering::Relaxed);
        set_progress(progress, ctx, extract_lo);

        let wav_path = make_temp_wav_path();
        let single_src = vec![CaptionAudioSource {
            path: task.source_path.clone(),
            timeline_start_secs: 0.0,
            trim_in_secs: clip_in,
            duration_secs: src_dur,
            linear_gain: task.linear_gain.max(0.5),
        }];
        let extracted = extract_timeline_mix_wav(
            &single_src,
            &wav_path,
            progress,
            (extract_lo, extract_hi),
            cancel_flag,
            ctx,
        );
        if cancel_flag.load(Ordering::Relaxed) {
            let _ = std::fs::remove_file(&wav_path);
            return TranscriptWorkerOutcome::Cancelled;
        }
        if !extracted {
            let _ = std::fs::remove_file(&wav_path);
            continue;
        }
        any_extracted = true;

        stage.store(TranscriptJobStage::Preprocessing as u8, Ordering::Relaxed);
        set_progress(progress, ctx, map_range_permille((300, 450), (idx as f64 + 0.5) / total_tasks as f64));

        let samples = match read_wav_pcm16_mono(&wav_path) {
            Some(s) if !s.is_empty() => s,
            _ => {
                let _ = std::fs::remove_file(&wav_path);
                continue;
            }
        };
        let vad_regions = detect_speech_segments_pcm16(&samples, 16_000);
        if cancel_flag.load(Ordering::Relaxed) {
            let _ = std::fs::remove_file(&wav_path);
            return TranscriptWorkerOutcome::Cancelled;
        }
        if vad_regions.is_empty() {
            let _ = std::fs::remove_file(&wav_path);
            continue;
        }
        any_speech_detected = true;
        let vad_speech_secs: f64 = vad_regions.iter().map(|(s, e)| (e - s).max(0.0)).sum();
        let total_wav_secs = samples.len() as f64 / 16_000.0;

        let asr_lo = map_range_permille((450, 990), idx as f64 / total_tasks as f64);
        let asr_hi = map_range_permille((450, 990), (idx + 1) as f64 / total_tasks as f64);
        stage.store(TranscriptJobStage::Uploading as u8, Ordering::Relaxed);
        set_progress(progress, ctx, asr_lo);

        let (mut timed_words, lang) = run_whisper_cpp_word_level(
            &wav_path,
            total_wav_secs,
            vad_speech_secs,
            "Auto detect",
            Some(stage),
            progress,
            (asr_lo, asr_hi),
            cancel_flag,
            ctx,
        );
        if lang != "Auto detect" {
            resolved_lang = lang;
        }

        // Secondary fallback: Python `whisper` CLI on PATH.
        if timed_words.is_empty() && !cancel_flag.load(Ordering::Relaxed) {
            let phrases = run_local_whisper_cli(&wav_path, "Auto detect", cancel_flag);
            for (s, e, txt) in phrases {
                timed_words.extend(split_phrase_into_timed_words(s, e, &txt));
            }
        }
        // Tertiary fallback: Windows SAPI offline dictation.
        if timed_words.is_empty() && !cancel_flag.load(Ordering::Relaxed) {
            let phrases = run_windows_sapi_stt(&wav_path, "Auto detect", cancel_flag);
            for (s, e, txt) in phrases {
                timed_words.extend(split_phrase_into_timed_words(s, e, &txt));
            }
        }

        let _ = std::fs::remove_file(&wav_path);
        if cancel_flag.load(Ordering::Relaxed) {
            return TranscriptWorkerOutcome::Cancelled;
        }

        // Refine word boundaries against 10 ms acoustic silence valleys before converting to source seconds!
        refine_word_boundaries_pcm16(&mut timed_words, &samples, 16_000, ASR_LEAD_PAD_SECS, src_dur);
        drop(samples);

        for tw in timed_words {
            let s_src = (clip_in + tw.start_secs).clamp(clip_in, clip_out);
            let e_src = (clip_in + tw.end_secs).clamp(s_src, clip_out);
            if e_src <= s_src + 1e-4 {
                continue;
            }
            let text = tw.raw.trim();
            if text.is_empty() {
                continue;
            }
            all_raw_words.push(RawTranscriptWordInput {
                template_idx: task.template_idx,
                source_start_secs: s_src,
                source_end_secs: e_src,
                text: text.to_owned(),
            });
        }
    }

    if cancel_flag.load(Ordering::Relaxed) {
        return TranscriptWorkerOutcome::Cancelled;
    }
    if !any_extracted {
        return TranscriptWorkerOutcome::RetryableError(
            "Couldn\u{2019}t extract audio from the selected clip.".to_owned(),
        );
    }
    if !any_speech_detected || all_raw_words.is_empty() {
        return TranscriptWorkerOutcome::NoSpeech(MSG_NO_SPEECH_IN_VIDEO.to_owned());
    }

    save_transcript_cache(cache_key, &resolved_lang, &all_raw_words);
    set_progress(progress, ctx, 1000);

    match build_transcript_document(base_clips, all_raw_words, resolved_lang) {
        Some(doc) => TranscriptWorkerOutcome::Done(doc),
        None => TranscriptWorkerOutcome::NoSpeech(MSG_NO_SPEECH_IN_VIDEO.to_owned()),
    }
}

/// Polls active background transcription job and detects external timeline edits every frame.
pub(super) fn poll_transcript_worker(
    ctx: &egui::Context,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    now: f64,
) {
    if let Some(ref mut job) = ui_state.transcript_ui.job {
        let _ = job.advance_display_progress(now);
        match job.rx.try_recv() {
            Ok(TranscriptWorkerOutcome::Done(doc)) => {
                ui_state.transcript_ui.job = None;
                state.install_transcript_document(doc);
                ui_state.transcript_ui.status = TranscriptViewStatus::TranscriptDone;
                ui_state.transcript_ui.clear_selection_and_popups();
                ctx.request_repaint();
            }
            Ok(TranscriptWorkerOutcome::NoSpeech(msg)) => {
                ui_state.transcript_ui.job = None;
                ui_state.transcript_ui.status = TranscriptViewStatus::TranscriptFailed(msg);
                ctx.request_repaint();
            }
            Ok(TranscriptWorkerOutcome::RetryableError(msg)) => {
                ui_state.transcript_ui.job = None;
                ui_state.transcript_ui.status = TranscriptViewStatus::ReTranscript(msg);
                ctx.request_repaint();
            }
            Ok(TranscriptWorkerOutcome::Cancelled) => {
                ui_state.transcript_ui.job = None;
                if state.transcript_doc.is_some() {
                    ui_state.transcript_ui.status = TranscriptViewStatus::TranscriptDone;
                } else {
                    ui_state.transcript_ui.status = TranscriptViewStatus::Closed;
                    ui_state.transcript_ui.open = false;
                }
                ctx.request_repaint();
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                ui_state.transcript_ui.job = None;
                ui_state.transcript_ui.status =
                    TranscriptViewStatus::ReTranscript("Transcription failed. Try again.".to_owned());
                ctx.request_repaint();
            }
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(45));
            }
        }
    } else if ui_state.transcript_ui.open
        && ui_state.transcript_ui.status == TranscriptViewStatus::TranscriptDone
    {
        let _ = state.check_transcript_external_draft_change();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acoustic_boundary_refiner_snaps_whisper_margins_to_real_speech_onsets() {
        // 16 kHz mono WAV: 0.30s lead pad + 0.20s silence + 0.40s voiced tone (0.20..0.60) + 0.40s silence
        let sr = 16_000usize;
        let total = (sr * 15) / 10; // 1.5s
        let mut pcm = vec![0i16; total];
        let onset = ((0.30 + 0.20) * sr as f64) as usize;
        let offset = ((0.30 + 0.60) * sr as f64) as usize;
        for (idx, s) in pcm.iter_mut().enumerate().take(offset).skip(onset) {
            let t = idx as f64 / sr as f64;
            *s = ((t * 440.0 * std::f64::consts::TAU).sin() * 14_000.0) as i16;
        }
        // Whisper gave sloppy loose bounds `[0.02 .. 0.80]` around actual `[0.20 .. 0.60]`
        let mut words = vec![TimedWord {
            start_secs: 0.02,
            end_secs: 0.80,
            raw: "hello".to_owned(),
            clean: "hello".to_owned(),
        }];
        refine_word_boundaries_pcm16(&mut words, &pcm, 16_000, 0.30, 1.20);
        // Must trim leading/trailing silence cleanly toward `[~0.185 .. ~0.615]`!
        assert!(words[0].start_secs >= 0.14 && words[0].start_secs <= 0.22, "start={}", words[0].start_secs);
        assert!(words[0].end_secs >= 0.59 && words[0].end_secs <= 0.66, "end={}", words[0].end_secs);
    }

    #[test]
    fn transcript_tsv_cache_roundtrip_and_model_invalidation_work() {
        let words = vec![
            RawTranscriptWordInput {
                template_idx: 0,
                source_start_secs: 0.25,
                source_end_secs: 0.85,
                text: "Halo".to_owned(),
            },
            RawTranscriptWordInput {
                template_idx: 0,
                source_start_secs: 1.40,
                source_end_secs: 2.10,
                text: "dunia!".to_owned(),
            },
        ];
        let tsv = serialize_transcript_words_tsv("Indonesian", &words, "ggml-large-v3-turbo-q5_0.bin");
        let (lang, parsed) = parse_transcript_words_tsv(&tsv, "ggml-large-v3-turbo-q5_0.bin")
            .expect("must parse cleanly");
        assert_eq!(lang, "Indonesian");
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].text, "Halo");
        assert_eq!(parsed[1].text, "dunia!");
        assert!(parse_transcript_words_tsv(&tsv, "different-model.bin").is_none());
    }

    #[test]
    fn transcript_delete_pause_remove_and_restore_produce_exact_real_ffmpeg_audio_output() {
        use std::process::Command;

        // 1. Synthesize a real 4.00s 48 kHz stereo PCM WAV with 3 distinct spoken bursts separated
        //    by an 0.80s silence pause (`[1.20..2.00]`) and a 0.60s filler burst (`[0.00..0.60]`).
        let dir = std::env::temp_dir().join(format!(
            "alurstudio_tr_e2e_audio_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src_wav = dir.join("speech.wav");
        let out_cut_wav = dir.join("edited_cut.wav");
        let out_restored_wav = dir.join("edited_restored.wav");

        let sr = 48_000usize;
        let total_frames = sr * 4; // 4.00s
        let mut pcm_bytes = Vec::with_capacity(44 + total_frames * 4);
        let data_bytes = (total_frames * 4) as u32;
        pcm_bytes.extend_from_slice(b"RIFF");
        pcm_bytes.extend_from_slice(&(36 + data_bytes).to_le_bytes());
        pcm_bytes.extend_from_slice(b"WAVEfmt ");
        pcm_bytes.extend_from_slice(&16u32.to_le_bytes());
        pcm_bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
        pcm_bytes.extend_from_slice(&2u16.to_le_bytes()); // stereo
        pcm_bytes.extend_from_slice(&(sr as u32).to_le_bytes());
        pcm_bytes.extend_from_slice(&((sr * 4) as u32).to_le_bytes());
        pcm_bytes.extend_from_slice(&4u16.to_le_bytes());
        pcm_bytes.extend_from_slice(&16u16.to_le_bytes());
        pcm_bytes.extend_from_slice(b"data");
        pcm_bytes.extend_from_slice(&data_bytes.to_le_bytes());
        for i in 0..total_frames {
            let t = i as f64 / sr as f64;
            let amp = if t < 0.60 {
                0.35 * (t * 260.0 * std::f64::consts::TAU).sin() // "Um"
            } else if t < 1.20 {
                0.45 * (t * 440.0 * std::f64::consts::TAU).sin() // "hello"
            } else if t < 2.00 {
                0.0 // 0.80s pause
            } else {
                0.45 * (t * 520.0 * std::f64::consts::TAU).sin() // "world"
            };
            let s = (amp * 32000.0).round() as i16;
            pcm_bytes.extend_from_slice(&s.to_le_bytes());
            pcm_bytes.extend_from_slice(&s.to_le_bytes());
        }
        std::fs::write(&src_wav, &pcm_bytes).unwrap();

        // 2. Place as Audio clip on dedicated Audio track & install TranscriptDocument.
        let mut st = EditorWorkspaceState::new_project("TrRealAudioE2E", "C:/Drafts");
        let mid = st.add_imported_media(
            src_wav.to_string_lossy().into_owned(),
            "speech.wav".to_owned(),
            MediaAssetKind::Audio,
            4.0,
            0,
            0,
            30.0,
            "12:00:00".to_owned(),
        );
        let cid = st
            .add_media_to_timeline(mid, 0.0, 1.0, "12:00:00".to_owned())
            .unwrap();
        let clip = st.timeline_clips.iter().find(|c| c.id == cid).unwrap().clone();
        let doc = build_transcript_document(
            vec![TranscriptBaseClip {
                original_clip_id: clip.id,
                track_index: clip.track_index,
                orig_start_secs: 0.0,
                orig_end_secs: 4.0,
                template: clip,
            }],
            vec![
                RawTranscriptWordInput { template_idx: 0, source_start_secs: 0.0, source_end_secs: 0.60, text: "Um".to_owned() },
                RawTranscriptWordInput { template_idx: 0, source_start_secs: 0.60, source_end_secs: 1.20, text: "hello".to_owned() },
                RawTranscriptWordInput { template_idx: 0, source_start_secs: 2.00, source_end_secs: 4.00, text: "world".to_owned() },
            ],
            "English".to_owned(),
        )
        .unwrap();
        st.install_transcript_document(doc);

        // 3. Click `Remove` in `Remove filler words` -> deletes `"Um"` (0.60s) + `0.80s` pause = 1.40s cut -> 2.60s!
        let removed = st.transcript_remove_checked_fillers();
        assert_eq!(removed, 2, "must remove 1 Hesitation + 1 Pause >= 0.5s");
        assert!((st.timeline_duration_secs() - 2.60).abs() < 0.02);

        // 4. Export the edited Audio timeline via AlurStudio's real FFmpeg audio exporter!
        let snap_cut = crate::export_dialog::build_timeline_export_snapshot(&st);
        let flags_cut = vec![true; snap_cut.clips.len()];
        let args_cut = crate::export_dialog::build_ffmpeg_audio_args(
            &snap_cut,
            crate::export_dialog::ExportAudioFormat::Wav,
            &flags_cut,
            &out_cut_wav,
        );
        let status = Command::new("ffmpeg").args(&args_cut).status().unwrap();
        assert!(status.success(), "FFmpeg export of transcript-edited audio must succeed");
        let cut_dur = probe_wav_duration_secs(&out_cut_wav);
        assert!(
            (cut_dur - 2.60).abs() < 0.04,
            "exported edited audio must be ~2.60s (1.40s removed!), got {cut_dur:.3}s"
        );

        // 5. Undo / Restore -> timeline returns to 4.00s and exports exact 4.00s!
        assert!(st.undo_timeline());
        assert!((st.timeline_duration_secs() - 4.00).abs() < 0.02);
        let snap_restored = crate::export_dialog::build_timeline_export_snapshot(&st);
        let flags_restored = vec![true; snap_restored.clips.len()];
        let args_restored = crate::export_dialog::build_ffmpeg_audio_args(
            &snap_restored,
            crate::export_dialog::ExportAudioFormat::Wav,
            &flags_restored,
            &out_restored_wav,
        );
        let status2 = Command::new("ffmpeg").args(&args_restored).status().unwrap();
        assert!(status2.success());
        let restored_dur = probe_wav_duration_secs(&out_restored_wav);
        assert!(
            (restored_dur - 4.00).abs() < 0.04,
            "exported restored audio must be ~4.00s, got {restored_dur:.3}s"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    fn probe_wav_duration_secs(path: &std::path::Path) -> f64 {
        let out = std::process::Command::new("ffprobe")
            .args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0"])
            .arg(path)
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout)
            .trim()
            .parse::<f64>()
            .unwrap_or(0.0)
    }
}
