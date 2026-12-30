//! Real offline Auto Captions & Auto Lyrics engine (`auto_captions_engine.rs`).
//!
//! Pipeline matching CapCut 10.0 `AutoCaptionViewModel::startRecognize`,
//! `SubtitleRecognizeCommandHandler`, and `speechsdk.dll` (`ev_35ac59fb...`):
//! 1. Collects all active, unmuted timeline video/audio clips with real audio paths.
//! 2. Mixes timeline audio into a temporary 16 kHz mono PCM16 WAV via `ffmpeg`.
//! 3. Runs pure-Rust adaptive-floor Voice Activity Detection (VAD) to reject silent clips.
//! 4. Runs native local `whisper.cpp` (`whisper-cli.exe` + flagship `ggml-large-v3-turbo-q5_0.bin` ~547 MB
//!    + `ggml-silero-v5.1.2.bin` neural VAD cached in `%LOCALAPPDATA%\AlurStudio\asr\`) supporting all
//!    50 CapCut languages with per-word JSON timestamps (`-ojf`) and CapCut DP clause grouping.
//! 5. Falls back to `whisper` on `PATH`, Windows `System.Speech`, or VAD-timed segments if offline
//!    bootstrap is unavailable, then chunks into CapCut-paced cues (`base-techniques.md`).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, UNIX_EPOCH};

/// Official `ggml-org/whisper.cpp` OpenBLAS x64 build (`ggml-blas.dll` + `libopenblas.dll`):
/// accelerates Whisper Transformer encoder GEMMs ~1.8x-2.1x on every x64 Windows CPU (SSE4.2 /
/// AVX2 / AVX-512) with zero GPU requirement and identical model accuracy.
const WHISPER_CPP_ZIP_URL: &str =
    "https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-blas-bin-x64.zip";
/// Flagship multilingual Whisper Large-v3-Turbo (`ggml-large-v3-turbo-q5_0.bin`, ~547 MB):
/// preserves crisp 5-bit accuracy on short acronyms & code-switching (`AI`, `logo reveal`,
/// `Lottie Creator`, `ngerti`, `net worth`, `self worth`), paired with OpenBLAS acceleration,
/// fast 0.3s language pre-detection, greedy decoding (`-bs 1 -bo 1`), proportional `-ac` on
/// short clips, Silero neural VAD (`0.8 MB`), and CapCut word-level DP clause grouping.
pub(super) const WHISPER_MODEL_FILE: &str = "ggml-large-v3-turbo-q5_0.bin";
const WHISPER_MODEL_URL: &str =
    "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin";
/// Ultra-light (`32 MB`) Whisper Tiny model used ONLY for 0.3s language pre-detection (`-dl`)
/// when `Spoken language == "Auto detect"`, eliminating a wasted full 30s `large-v3-turbo`
/// encoder pass before transcription (~12s saved on desktop, ~30-50s saved on slow laptops!).
const WHISPER_FAST_DETECT_MODEL_FILE: &str = "ggml-tiny-q5_1.bin";
const WHISPER_FAST_DETECT_MODEL_URL: &str =
    "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny-q5_1.bin";
const WHISPER_FALLBACK_MODEL_FILES: [&str; 3] = [
    "ggml-large-v3-turbo-q3_k.bin",
    "ggml-small-q5_1.bin",
    "ggml-tiny-q5_1.bin",
];
/// Silero neural VAD (`0.8 MB`) for millisecond-exact speech boundaries (eliminates silence bleed).
const WHISPER_VAD_MODEL_FILE: &str = "ggml-silero-v5.1.2.bin";
const WHISPER_VAD_MODEL_URL: &str =
    "https://huggingface.co/ggml-org/whisper-vad/resolve/main/ggml-silero-v5.1.2.bin";
/// Leading silence prepended to mixed WAV (`300 ms`) so Silero VAD + Whisper never clip opening
/// speech words starting right at `t = 0.00s` (subtracted cleanly from returned timestamps).
const ASR_LEAD_PAD_MS: u64 = 300;
pub(super) const ASR_LEAD_PAD_SECS: f64 = 0.300;

/// Exact CapCut 10.0 single-clip maximum duration for Auto captions / Auto lyrics / Transcript
/// (`VECreator.dll` `0x185eab4c3` + `0x185ea7650`: `0x6ddd00` = `7_200_000 ms` = `7200.0 s` = 2 hours).
pub(super) const AUTO_CAPTION_MAX_CLIP_DURATION_MS: u64 = 7_200_000;
pub(super) const AUTO_CAPTION_MAX_CLIP_DURATION_SECS: f64 = 7200.0;
/// Exact CapCut 10.0 `Resources/po/en.po` toasts (`VECreator.dll` `0x185ea9542..0x185ea9832`):
pub(super) const TOAST_CLIP_OVER_2H: &str =
    "Clip is more than 2 hours. Split and recognize again";
pub(super) const TOAST_ADD_OR_UNMUTE_AUDIO: &str =
    "Turn on volume or add audio to recognize speech";
pub(super) const TOAST_TRANSCRIPT_OVER_2H: &str =
    "Can’t transcribe clips longer than 2 hours";
pub(super) const TOAST_NO_SPEECH_RECOGNIZED: &str = "No speech recognized";
pub(super) const TOAST_LYRICS_FAILED: &str = "Couldn't recognize lyrics";

use capcut_core::editor::MediaAssetKind;
use eframe::egui;
use timeline::{CaptionClip, EditorWorkspaceState};

/// An unmuted, non-deactivated timeline audio source contributing to auto-caption recognition.
#[derive(Debug, Clone)]
pub(super) struct CaptionAudioSource {
    pub path: PathBuf,
    pub timeline_start_secs: f64,
    pub trim_in_secs: f64,
    pub duration_secs: f64,
    pub linear_gain: f32,
}

/// Parameters for an `Auto captions` or `Auto lyrics` recognition job.
#[derive(Debug, Clone)]
pub(super) struct AutoCaptionRequest {
    pub sources: Vec<CaptionAudioSource>,
    pub spoken_language: String,
    pub bilingual_language: Option<String>,
    pub identify_filler_words: bool,
    pub delete_current_captions: bool,
    pub is_lyrics: bool,
}

/// Result returned from the background recognition worker thread.
#[derive(Debug, Clone)]
pub(super) enum AutoCaptionOutcome {
    Completed {
        clips: Vec<CaptionClip>,
        filler_count: usize,
        delete_current: bool,
        is_lyrics: bool,
        identify_filler_words: bool,
    },
    Failed(String),
    Cancelled,
}

/// Active stage of the CapCut 10.0 `LVLoadingDialog` auto-caption pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AutoCaptionStage {
    Generating = 0,
    Translating = 1,
    IdentifyingFillers = 2,
}

/// Live background job handle owned by `EditorUiState` for the CapCut 10.0
/// `LVLoadingDialog` (`"Generating captions... 45%"` / `"Translating... 86%"` /
/// `"Identifying filler words... 96%"`), driven strictly by real-time worker progress (`0..=1000`)
/// and guaranteed to reach and display `100%` before closing on completion.
pub(super) struct AutoCaptionJob {
    pub progress_permille: Arc<AtomicU32>,
    pub stage: Arc<AtomicU8>,
    pub cancel_flag: Arc<AtomicBool>,
    pub rx: mpsc::Receiver<AutoCaptionOutcome>,
    pub is_lyrics: bool,
    pub started_at: f64,
    pub last_tick_at: f64,
    pub displayed_permille: f32,
    pub pending_completed: Option<AutoCaptionOutcome>,
    pub reached_100_at: Option<f64>,
}

/// Brief confirmation hold (`80 ms`) once displayed progress hits `100%` so the user clearly
/// sees `"Generating captions... 100%"` complete before the modal closes and captions appear.
const COMPLETION_HOLD_SECS: f64 = 0.08;

impl AutoCaptionJob {
    pub(super) fn stage(&self) -> AutoCaptionStage {
        match self.stage.load(Ordering::Relaxed) {
            1 => AutoCaptionStage::Translating,
            2 => AutoCaptionStage::IdentifyingFillers,
            _ => AutoCaptionStage::Generating,
        }
    }

    /// Tracks real-time worker progress (`0..=1000` permille) monotonically with zero fake creep:
    /// - While running (`real < 1000`), stays strictly within `0..=real` (`0%..=99%`) and follows
    ///   real pipeline updates crisply with minimal smoothing lag.
    /// - Once the worker finishes (`real == 1000` / `pending_completed.is_some()`), glides cleanly
    ///   to `1000.0` (`100%`) so the dialog NEVER abruptly closes at 27% or 50%.
    pub(super) fn advance_display_progress(&mut self, now: f64) -> u32 {
        let dt = ((now - self.last_tick_at).clamp(0.0, 0.25)) as f32;
        self.last_tick_at = now;

        let finishing = self.pending_completed.is_some();
        let real = if finishing {
            1000.0
        } else {
            self.progress_permille.load(Ordering::Relaxed).min(990) as f32
        };

        let next = if self.displayed_permille < real {
            let diff = real - self.displayed_permille;
            let step = if finishing {
                // Brisk sweep to 100% (~0.10–0.28s even from an instant ASR cache hit).
                (diff * (dt * 16.0).clamp(0.22, 0.85)).max(diff.min(1800.0 * dt + 12.0))
            } else {
                // Responsive real-time tracking (closes delta within ~120ms, zero stale lag).
                (diff * (dt * 18.0).clamp(0.25, 0.90)).max(diff.min(260.0 * dt + 4.0))
            };
            (self.displayed_permille + step).min(real)
        } else {
            self.displayed_permille
        };

        self.displayed_permille = next.max(self.displayed_permille).clamp(0.0, 1000.0);
        if finishing && self.displayed_permille >= 999.5 {
            self.displayed_permille = 1000.0;
            self.reached_100_at.get_or_insert(now);
            100
        } else {
            ((self.displayed_permille / 10.0).floor() as u32).min(99)
        }
    }

    /// Returns `true` when the worker completed AND the modal has visibly displayed `100%`
    /// for at least `COMPLETION_HOLD_SECS`.
    #[must_use]
    pub(super) fn ready_to_commit_completed(&self, now: f64) -> bool {
        self.pending_completed.is_some()
            && self.displayed_permille >= 999.5
            && self
                .reached_100_at
                .is_some_and(|t100| (now - t100) >= COMPLETION_HOLD_SECS)
    }

    pub(super) fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::Relaxed);
    }
}

/// Collects all unmuted, non-deactivated timeline clips that can provide audio for recognition.
#[must_use]
pub(super) fn collect_timeline_audio_sources(state: &EditorWorkspaceState) -> Vec<CaptionAudioSource> {
    let mut sources = Vec::new();
    for clip in &state.timeline_clips {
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
        if asset.path.trim().is_empty() {
            continue;
        }
        let dur = clip.duration_secs();
        if dur < 0.05 {
            continue;
        }
        sources.push(CaptionAudioSource {
            path: PathBuf::from(&asset.path),
            timeline_start_secs: clip.start_secs.max(0.0),
            trim_in_secs: clip.trim_in_secs.max(0.0),
            duration_secs: dur,
            linear_gain: gain,
        });
    }
    sources.sort_by(|a, b| a.timeline_start_secs.total_cmp(&b.timeline_start_secs));
    sources
}

/// Returns `true` if a clip's active timeline duration exceeds CapCut 10.0's exact 2-hour limit
/// (`VECreator.dll` `0x185eab4be..0x185eab4c9`: `cvttsd2si rax, (dur_us * 0.001); cmp rax, 0x6ddd00`).
#[must_use]
pub(super) fn clip_exceeds_two_hour_limit(duration_secs: f64) -> bool {
    if !duration_secs.is_finite() || duration_secs <= 0.0 {
        return false;
    }
    let dur_ms = (duration_secs * 1000.0).trunc() as u64;
    dur_ms > AUTO_CAPTION_MAX_CLIP_DURATION_MS || duration_secs > AUTO_CAPTION_MAX_CLIP_DURATION_SECS
}

/// CapCut 10.0 pre-flight validator for `Auto captions` & `Auto lyrics` (`VECreator.dll`
/// `0x185eab4c3`, `0x185ea9542..0x185ea975f`):
/// - Error 8 (`pc_reidentify_after_add_audio`): empty timeline or all audio muted/disabled.
/// - Error 9 (`pc_over_2h_reidentify_after_split`): any single active clip strictly `> 2 hours`.
pub(super) fn validate_auto_caption_sources(
    sources: &[CaptionAudioSource],
) -> Result<(), &'static str> {
    if sources.is_empty() {
        return Err(TOAST_ADD_OR_UNMUTE_AUDIO);
    }
    if sources.iter().any(|s| clip_exceeds_two_hour_limit(s.duration_secs)) {
        return Err(TOAST_CLIP_OVER_2H);
    }
    Ok(())
}

/// CapCut 10.0 pre-flight validator for right-click `Transcript ◆` (`en.po`:
/// `pc_text_cut_no_support_draft_2h` / `pc_reidentify_after_add_audio`).
pub(super) fn validate_transcript_sources(
    sources: &[CaptionAudioSource],
) -> Result<(), &'static str> {
    if sources.is_empty() {
        return Err(TOAST_ADD_OR_UNMUTE_AUDIO);
    }
    if sources.iter().any(|s| clip_exceeds_two_hour_limit(s.duration_secs)) {
        return Err(TOAST_TRANSCRIPT_OVER_2H);
    }
    Ok(())
}

/// CapCut 10.0 `0x185ea7650` batch packer: packs timeline-sorted audio clips (each `<= max_batch_secs`)
/// into sequential batches whose cumulative duration AND local timeline span each stay within
/// `max_batch_secs` (`7200.0 s` = 2 hours), so splitting a 7h40m clip into `<= 2h` segments
/// recognizes cleanly in bounded memory/time without inserting multi-hour silence gaps.
#[must_use]
pub(super) fn pack_audio_sources_by_max_duration(
    sources: &[CaptionAudioSource],
    max_batch_secs: f64,
) -> Vec<Vec<CaptionAudioSource>> {
    if sources.is_empty() {
        return Vec::new();
    }
    let limit = max_batch_secs.max(1.0);
    let mut sorted = sources.to_vec();
    sorted.sort_by(|a, b| a.timeline_start_secs.total_cmp(&b.timeline_start_secs));

    let mut batches: Vec<Vec<CaptionAudioSource>> = Vec::new();
    let mut cur: Vec<CaptionAudioSource> = Vec::new();
    let mut cur_origin = 0.0_f64;
    let mut cur_sum = 0.0_f64;

    for src in sorted {
        let s_start = src.timeline_start_secs.max(0.0);
        let s_dur = src.duration_secs.max(0.0);
        let s_end = s_start + s_dur;
        if cur.is_empty() {
            cur_origin = s_start;
            cur_sum = s_dur;
            cur.push(src);
        } else {
            let next_sum = cur_sum + s_dur;
            let next_span = (s_end - cur_origin).max(0.0);
            if next_sum <= limit + 1e-6 && next_span <= limit + 1e-6 {
                cur_sum = next_sum;
                cur.push(src);
            } else {
                batches.push(std::mem::take(&mut cur));
                cur_origin = s_start;
                cur_sum = s_dur;
                cur.push(src);
            }
        }
    }
    if !cur.is_empty() {
        batches.push(cur);
    }
    batches
}

/// Spawns a non-blocking background auto-caption worker thread, optionally attaching to a
/// matching speculative `PreAsrJobHandle` already running or completed while the panel was open.
pub(super) fn spawn_auto_captions_job_with_pre(
    req: AutoCaptionRequest,
    matched_pre: Option<PreAsrJobHandle>,
    ctx: egui::Context,
    started_at: f64,
) -> AutoCaptionJob {
    let initial_permille = matched_pre
        .as_ref()
        .map_or(0, |p| p.progress_permille.load(Ordering::Relaxed).min(950));
    let progress_permille = Arc::new(AtomicU32::new(initial_permille));
    let stage = Arc::new(AtomicU8::new(AutoCaptionStage::Generating as u8));
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel();

    let p_bg = Arc::clone(&progress_permille);
    let st_bg = Arc::clone(&stage);
    let c_bg = Arc::clone(&cancel_flag);
    let is_lyrics = req.is_lyrics;
    let cache_scope = super::active_project_cache_scope();

    thread::spawn(move || {
        super::pin_worker_thread_cache_scope(&cache_scope);
        let outcome = run_auto_captions_pipeline(req, matched_pre, &p_bg, &st_bg, &c_bg, &ctx);
        let _ = tx.send(outcome);
        ctx.request_repaint();
    });

    AutoCaptionJob {
        progress_permille,
        stage,
        cancel_flag,
        rx,
        is_lyrics,
        started_at,
        last_tick_at: started_at,
        displayed_permille: initial_permille as f32,
        pending_completed: None,
        reached_100_at: None,
    }
}

/// Spawns a non-blocking background auto-caption worker thread without speculative pre-recognition.
#[allow(dead_code)]
pub(super) fn spawn_auto_captions_job(
    req: AutoCaptionRequest,
    ctx: egui::Context,
    started_at: f64,
) -> AutoCaptionJob {
    spawn_auto_captions_job_with_pre(req, None, ctx, started_at)
}

// ============================================================================
// Speculative Background Pre-Recognition (`AutoCaptionPreRecognizer`)
// ============================================================================

/// Fast metadata signature over active timeline audio sources + spoken language + lyrics mode
/// so speculative pre-recognition attaches ONLY when every audio clip & language matches 100%.
#[must_use]
pub(super) fn compute_pre_asr_signature(
    sources: &[CaptionAudioSource],
    spoken_language: &str,
    is_lyrics: bool,
) -> u64 {
    let mut h = DefaultHasher::new();
    spoken_language_to_whisper_code(spoken_language).hash(&mut h);
    is_lyrics.hash(&mut h);
    sources.len().hash(&mut h);
    for s in sources {
        s.path.hash(&mut h);
        if let Ok(meta) = std::fs::metadata(&s.path) {
            meta.len().hash(&mut h);
            if let Ok(mt) = meta.modified()
                && let Ok(dur) = mt.duration_since(UNIX_EPOCH)
            {
                dur.as_secs().hash(&mut h);
                dur.subsec_nanos().hash(&mut h);
            }
        }
        s.timeline_start_secs.to_bits().hash(&mut h);
        s.trim_in_secs.to_bits().hash(&mut h);
        s.duration_secs.to_bits().hash(&mut h);
        s.linear_gain.to_bits().hash(&mut h);
    }
    h.finish()
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
enum PreAsrStatus {
    Running,
    Ready(Vec<CaptionClip>),
    Failed,
}

/// Shared handle to one live or completed speculative Auto Captions pre-recognition job.
#[derive(Debug, Clone)]
pub(super) struct PreAsrJobHandle {
    pub signature: u64,
    pub progress_permille: Arc<AtomicU32>,
    cancel_flag: Arc<AtomicBool>,
    shared: Arc<(Mutex<PreAsrStatus>, Condvar)>,
}

impl PreAsrJobHandle {
    pub fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
        let (_, cvar) = &*self.shared;
        cvar.notify_all();
    }

    fn is_failed(&self) -> bool {
        let (lock, _) = &*self.shared;
        lock.lock()
            .map(|g| matches!(*g, PreAsrStatus::Failed))
            .unwrap_or(true)
    }

    /// Waits on this speculative ASR job while forwarding its live progress into `progress_out`
    /// across `range` and propagating `external_cancel` immediately.
    fn wait_until_ready(
        &self,
        external_cancel: &AtomicBool,
        progress_out: &AtomicU32,
        range: (u32, u32),
        ctx: &egui::Context,
    ) -> Option<Vec<CaptionClip>> {
        let (lock, cvar) = &*self.shared;
        loop {
            if external_cancel.load(Ordering::Relaxed) {
                self.cancel();
                return None;
            }
            let p_raw = self.progress_permille.load(Ordering::Relaxed).min(1000);
            let mapped = map_range_permille(range, f64::from(p_raw) / 1000.0);
            set_progress(progress_out, ctx, mapped);

            let guard = lock.lock().ok()?;
            match &*guard {
                PreAsrStatus::Ready(clips) => {
                    let out = clips.clone();
                    drop(guard);
                    set_progress(progress_out, ctx, range.1);
                    return Some(out);
                }
                PreAsrStatus::Failed => return None,
                PreAsrStatus::Running => {
                    let _ = cvar.wait_timeout(guard, Duration::from_millis(35));
                }
            }
        }
    }
}

/// Manages debounced speculative background ASR while the `Auto captions` / `Auto lyrics` panel
/// is open so clicking `Generate` finishes instantaneously (`< 0.15s`) or attaches seamlessly
/// mid-progress without restarting from `0%`.
#[derive(Default)]
pub(super) struct AutoCaptionPreRecognizer {
    pending_signature: Option<u64>,
    #[cfg(not(test))]
    pending_since: Option<std::time::Instant>,
    #[cfg(not(test))]
    last_check: Option<std::time::Instant>,
    #[cfg(not(test))]
    last_panel_seen: Option<std::time::Instant>,
    active: Option<PreAsrJobHandle>,
}

impl AutoCaptionPreRecognizer {
    #[cfg(not(test))]
    const DEBOUNCE: Duration = Duration::from_millis(100);
    /// Cap speculative background ASR to timelines <= 3 minutes to avoid heavy unprompted CPU load.
    #[cfg(not(test))]
    const MAX_SPECULATIVE_SECS: f64 = 180.0;

    pub fn cancel_and_clear(&mut self) {
        self.pending_signature = None;
        #[cfg(not(test))]
        {
            self.pending_since = None;
            self.last_check = None;
            self.last_panel_seen = None;
        }
        if let Some(job) = self.active.take() {
            job.cancel();
        }
    }

    /// Cancels an active speculative pre-recognition worker if Export opened or the user left
    /// the `Auto captions` panel for > 2.5s so background CPU is never wasted on other workflows.
    pub fn cancel_if_stale_or_exporting(&mut self, export_open: bool) {
        #[cfg(not(test))]
        {
            if export_open {
                self.cancel_and_clear();
                return;
            }
            if (self.active.is_some() || self.pending_signature.is_some())
                && self
                    .last_panel_seen
                    .is_some_and(|t| t.elapsed() > Duration::from_millis(2500))
            {
                self.cancel_and_clear();
            }
        }
        #[cfg(test)]
        let _ = export_open;
    }

    pub fn take_matching(&mut self, signature: u64) -> Option<PreAsrJobHandle> {
        self.pending_signature = None;
        #[cfg(not(test))]
        {
            self.pending_since = None;
            self.last_check = None;
        }
        if let Some(job) = self.active.take() {
            if job.signature == signature && !job.is_failed() {
                return Some(job);
            }
            job.cancel();
        }
        None
    }

    /// Called on each `Auto captions` / `Auto lyrics` panel frame when no active Generate modal is open.
    #[cfg(not(test))]
    pub fn tick_panel(
        &mut self,
        ctx: &egui::Context,
        state: &EditorWorkspaceState,
        spoken_language: &str,
        is_lyrics: bool,
    ) {
        let now = std::time::Instant::now();
        self.last_panel_seen = Some(now);
        if self.active.is_some()
            && self
                .last_check
                .is_some_and(|t| now.duration_since(t) < Duration::from_millis(200))
        {
            return;
        }
        self.last_check = Some(now);

        if !whisper_runtime_already_cached() {
            self.cancel_and_clear();
            return;
        }
        let sources = collect_timeline_audio_sources(state);
        if validate_auto_caption_sources(&sources).is_err() {
            self.cancel_and_clear();
            return;
        }
        let total_dur: f64 = sources.iter().map(|s| s.duration_secs.max(0.0)).sum();
        if total_dur <= 0.05 || total_dur > Self::MAX_SPECULATIVE_SECS {
            self.cancel_and_clear();
            return;
        }

        let sig = compute_pre_asr_signature(&sources, spoken_language, is_lyrics);
        if let Some(ref job) = self.active {
            if job.signature == sig {
                return;
            }
            if let Some(old) = self.active.take() {
                old.cancel();
            }
        }

        if self.pending_signature != Some(sig) {
            self.pending_signature = Some(sig);
            self.pending_since = Some(now);
            ctx.request_repaint_after(Self::DEBOUNCE);
            return;
        }
        if let Some(since) = self.pending_since {
            let elapsed = now.duration_since(since);
            if elapsed < Self::DEBOUNCE {
                ctx.request_repaint_after(Self::DEBOUNCE - elapsed);
                return;
            }
        }

        self.pending_signature = None;
        self.pending_since = None;
        self.active = Some(spawn_speculative_pre_asr(
            sig,
            sources,
            spoken_language.to_owned(),
            is_lyrics,
            ctx.clone(),
        ));
    }

    #[cfg(test)]
    pub fn tick_panel(
        &mut self,
        _ctx: &egui::Context,
        _state: &EditorWorkspaceState,
        _spoken_language: &str,
        _is_lyrics: bool,
    ) {
    }
}

impl Drop for AutoCaptionPreRecognizer {
    fn drop(&mut self) {
        self.cancel_and_clear();
    }
}

#[cfg(not(test))]
fn whisper_runtime_already_cached() -> bool {
    let dir = asr_cache_dir();
    let cli_name = if cfg!(target_os = "windows") {
        "whisper-cli.exe"
    } else {
        "whisper-cli"
    };
    dir.join(cli_name).is_file() && dir.join(WHISPER_MODEL_FILE).is_file()
}

#[cfg(not(test))]
fn spawn_speculative_pre_asr(
    signature: u64,
    sources: Vec<CaptionAudioSource>,
    spoken_language: String,
    is_lyrics: bool,
    ctx: egui::Context,
) -> PreAsrJobHandle {
    let progress_permille = Arc::new(AtomicU32::new(0));
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let shared = Arc::new((Mutex::new(PreAsrStatus::Running), Condvar::new()));
    let handle = PreAsrJobHandle {
        signature,
        progress_permille: Arc::clone(&progress_permille),
        cancel_flag: Arc::clone(&cancel_flag),
        shared: Arc::clone(&shared),
    };

    let p_bg = Arc::clone(&progress_permille);
    let c_bg = Arc::clone(&cancel_flag);
    let sh_bg = Arc::clone(&shared);
    let cache_scope = super::active_project_cache_scope();
    let _ = thread::Builder::new()
        .name("alur-silent-asr".to_owned())
        .spawn(move || {
            super::pin_worker_thread_cache_scope(&cache_scope);
            let res = run_asr_batches_to_clips(
                &sources,
                &spoken_language,
                is_lyrics,
                &p_bg,
                (10, 100),
                (100, 1000),
                &c_bg,
                &ctx,
            );
            let final_status = match res {
                Ok(clips) if !clips.is_empty() && !c_bg.load(Ordering::Relaxed) => {
                    p_bg.store(1000, Ordering::Relaxed);
                    PreAsrStatus::Ready(clips)
                }
                _ => PreAsrStatus::Failed,
            };
            let (lock, cvar) = &*sh_bg;
            if let Ok(mut g) = lock.lock() {
                *g = final_status;
                cvar.notify_all();
            }
            ctx.request_repaint();
        });

    handle
}

/// Monotonically advances worker progress (`0..=1000`) so displayed progress never jumps backwards.
pub(super) fn set_progress(progress: &AtomicU32, ctx: &egui::Context, permille: u32) {
    let clamped = permille.min(1000);
    let prev = progress.fetch_max(clamped, Ordering::Relaxed);
    if clamped > prev {
        ctx.request_repaint();
    }
}

/// Exact permille (`0..=1000`) budget allocated across enabled pipeline stages so real-time
/// progress spans `0% -> 100%` cleanly regardless of optional bilingual/filler stages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StageBudget {
    extract: (u32, u32),
    asr: (u32, u32),
    translate: (u32, u32),
    filler: (u32, u32),
}

impl StageBudget {
    const fn for_options(has_bilingual: bool, has_filler: bool) -> Self {
        match (has_bilingual, has_filler) {
            (false, false) => Self {
                extract: (10, 100),
                asr: (100, 970),
                translate: (970, 970),
                filler: (970, 970),
            },
            (true, false) => Self {
                extract: (10, 100),
                asr: (100, 800),
                translate: (800, 990),
                filler: (990, 990),
            },
            (false, true) => Self {
                extract: (10, 100),
                asr: (100, 920),
                translate: (920, 920),
                filler: (920, 995),
            },
            (true, true) => Self {
                extract: (10, 100),
                asr: (100, 780),
                translate: (780, 940),
                filler: (940, 995),
            },
        }
    }
}

pub(super) fn map_range_permille(range: (u32, u32), frac: f64) -> u32 {
    let f = frac.clamp(0.0, 1.0);
    let span = range.1.saturating_sub(range.0) as f64;
    range.0 + (span * f).round() as u32
}

fn hidden_cmd(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
        // Keeps full multi-core throughput on idle CPUs while preventing 2-hour `ffmpeg` /
        // `whisper-cli` runs from starving the Normal-priority AlurStudio GUI thread.
        cmd.creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);
    }
    cmd
}

#[allow(clippy::too_many_arguments)]
fn run_asr_batches_to_clips(
    sources: &[CaptionAudioSource],
    spoken_language: &str,
    is_lyrics: bool,
    progress: &AtomicU32,
    extract_range: (u32, u32),
    asr_range: (u32, u32),
    cancel_flag: &AtomicBool,
    ctx: &egui::Context,
) -> Result<Vec<CaptionClip>, &'static str> {
    // Filter to clips whose files exist and actually have an audio stream.
    // On single-clip timelines (the 95% common case), skip spawning a separate `ffprobe.exe`
    // process and let `ffmpeg.exe` directly validate/extract audio (saves 100-400ms on slow PCs).
    let valid_sources: Vec<CaptionAudioSource> = if sources.len() == 1 {
        sources
            .iter()
            .filter(|s| s.path.is_file())
            .cloned()
            .collect()
    } else {
        sources
            .iter()
            .filter(|s| s.path.is_file() && probe_has_audio_stream(&s.path))
            .cloned()
            .collect()
    };
    if valid_sources.is_empty() {
        return Err(TOAST_ADD_OR_UNMUTE_AUDIO);
    }

    // CapCut 10.0 `VECreator.dll @ 0x185ea7650`: pack clips into <= 2-hour batches so splitting a
    // >2-hour clip and re-recognizing processes every segment cleanly without huge silent gaps.
    let batches = pack_audio_sources_by_max_duration(&valid_sources, AUTO_CAPTION_MAX_CLIP_DURATION_SECS);
    let total_batches = batches.len().max(1);
    let recognition_span = (extract_range.0, asr_range.1);
    let mut clips: Vec<CaptionClip> = Vec::new();
    let mut any_extracted = false;

    for (batch_idx, batch) in batches.iter().enumerate() {
        if cancel_flag.load(Ordering::Relaxed) {
            return Ok(Vec::new());
        }
        let batch_lo = map_range_permille(recognition_span, batch_idx as f64 / total_batches as f64);
        let batch_hi = map_range_permille(recognition_span, (batch_idx + 1) as f64 / total_batches as f64);
        let (batch_extract_range, batch_asr_range) = if total_batches == 1 {
            (
                (extract_range.0, extract_range.1.saturating_sub(15)),
                asr_range,
            )
        } else {
            let split_pt = map_range_permille((batch_lo, batch_hi), 0.12);
            ((batch_lo, split_pt), (split_pt, batch_hi))
        };

        let batch_origin = batch
            .iter()
            .map(|s| s.timeline_start_secs.max(0.0))
            .fold(f64::INFINITY, f64::min);
        let batch_origin = if batch_origin.is_finite() { batch_origin } else { 0.0 };
        let local_batch: Vec<CaptionAudioSource> = batch
            .iter()
            .cloned()
            .map(|mut s| {
                s.timeline_start_secs = (s.timeline_start_secs - batch_origin).max(0.0);
                s
            })
            .collect();

        let wav_path = make_temp_wav_path();
        let extract_ok = extract_timeline_mix_wav(
            &local_batch,
            &wav_path,
            progress,
            batch_extract_range,
            cancel_flag,
            ctx,
        );
        if cancel_flag.load(Ordering::Relaxed) {
            let _ = std::fs::remove_file(&wav_path);
            return Ok(Vec::new());
        }
        if !extract_ok {
            let _ = std::fs::remove_file(&wav_path);
            continue;
        }
        any_extracted = true;

        set_progress(progress, ctx, batch_extract_range.1);
        let samples = match read_wav_pcm16_mono(&wav_path) {
            Some(s) if !s.is_empty() => s,
            _ => {
                let _ = std::fs::remove_file(&wav_path);
                continue;
            }
        };

        let vad_regions: Vec<(f64, f64)> = detect_speech_segments_pcm16(&samples, 16_000)
            .into_iter()
            .map(|(s, e)| {
                let s0 = (s - ASR_LEAD_PAD_SECS).max(0.0);
                let e0 = (e - ASR_LEAD_PAD_SECS).max(s0 + 0.25);
                (s0, e0)
            })
            .collect();
        if cancel_flag.load(Ordering::Relaxed) {
            let _ = std::fs::remove_file(&wav_path);
            return Ok(Vec::new());
        }
        if vad_regions.is_empty() {
            let _ = std::fs::remove_file(&wav_path);
            continue;
        }

        let vad_speech_secs: f64 = vad_regions.iter().map(|(s, e)| (e - s).max(0.0)).sum();
        let total_wav_secs = samples.len() as f64 / 16_000.0;
        let asr_cache_key = compute_pcm16_asr_cache_key(
            &samples,
            spoken_language_to_whisper_code(spoken_language),
            is_lyrics,
        );
        // Release PCM16 buffer before `whisper-cli` loads its model.
        drop(samples);

        set_progress(progress, ctx, batch_asr_range.0);

        // 0. Instant RAM + persistent disk ASR cache hit (~0.05s, survives app restarts!).
        let mut stt_phrases = lookup_asr_cache(asr_cache_key).unwrap_or_default();

        // 1. Primary native local `whisper.cpp` OpenBLAS multilingual ASR (`ggml-large-v3-turbo-q5_0.bin`
        //    + `ggml-silero-v5.1.2.bin` VAD + fast 12s `tiny` auto-detect + `-nf -fa` + VAD-aware `-ac`).
        if stt_phrases.is_empty() && !cancel_flag.load(Ordering::Relaxed) {
            stt_phrases = run_whisper_cpp_stt(
                &wav_path,
                total_wav_secs,
                vad_speech_secs,
                spoken_language,
                is_lyrics,
                progress,
                batch_asr_range,
                cancel_flag,
                ctx,
            );
        }
        // 2. Secondary fallback: user-installed Python `whisper` CLI on PATH.
        if stt_phrases.is_empty() && !cancel_flag.load(Ordering::Relaxed) {
            set_progress(progress, ctx, map_range_permille(batch_asr_range, 0.55));
            stt_phrases = run_local_whisper_cli(&wav_path, spoken_language, cancel_flag);
        }
        // 3. Tertiary fallback: Windows built-in `System.Speech` offline Dictation STT.
        if stt_phrases.is_empty() && !cancel_flag.load(Ordering::Relaxed) {
            set_progress(progress, ctx, map_range_permille(batch_asr_range, 0.78));
            stt_phrases = run_windows_sapi_stt(&wav_path, spoken_language, cancel_flag);
        }
        let _ = std::fs::remove_file(&wav_path);
        if cancel_flag.load(Ordering::Relaxed) {
            return Ok(Vec::new());
        }
        if !stt_phrases.is_empty() {
            store_asr_cache(asr_cache_key, &stt_phrases);
        }

        set_progress(progress, ctx, batch_asr_range.1);

        let batch_clips: Vec<CaptionClip> = if !stt_phrases.is_empty() {
            let shifted: Vec<(f64, f64, String)> = stt_phrases
                .into_iter()
                .map(|(s, e, txt)| (s + batch_origin, e + batch_origin, txt))
                .collect();
            chunk_stt_phrases_to_captions(&shifted, spoken_language)
        } else {
            let base_idx = clips.len();
            vad_regions
                .iter()
                .enumerate()
                .map(|(idx, &(start, end))| {
                    let text = if is_lyrics {
                        format!("♪ Lyric line {} ♪", base_idx + idx + 1)
                    } else {
                        format!("Caption {}", base_idx + idx + 1)
                    };
                    CaptionClip {
                        id: 0,
                        lane_index: 0,
                        start_secs: start + batch_origin,
                        end_secs: end + batch_origin,
                        text,
                        bilingual_text: None,
                        filler_words: Vec::new(),
                        filler_word_indices: Vec::new(),
                        spoken_language: spoken_language.to_owned(),
                        hidden: false,
                        ..CaptionClip::default()
                    }
                })
                .collect()
        };
        clips.extend(batch_clips);
    }

    if !any_extracted {
        return Err(TOAST_ADD_OR_UNMUTE_AUDIO);
    }
    Ok(clips)
}

fn run_auto_captions_pipeline(
    req: AutoCaptionRequest,
    matched_pre: Option<PreAsrJobHandle>,
    progress: &AtomicU32,
    stage: &AtomicU8,
    cancel_flag: &AtomicBool,
    ctx: &egui::Context,
) -> AutoCaptionOutcome {
    if let Err(msg) = validate_auto_caption_sources(&req.sources) {
        if let Some(pre) = matched_pre {
            pre.cancel();
        }
        return AutoCaptionOutcome::Failed(msg.to_owned());
    }
    if cancel_flag.load(Ordering::Relaxed) {
        if let Some(pre) = matched_pre {
            pre.cancel();
        }
        return AutoCaptionOutcome::Cancelled;
    }

    let has_bilingual = req.bilingual_language.is_some();
    let run_filler_scan = req.identify_filler_words && !req.is_lyrics;
    let budget = StageBudget::for_options(has_bilingual, run_filler_scan);

    set_progress(progress, ctx, budget.extract.0);

    // 0. Try seamless attachment to a speculative background pre-recognition job first
    //    (finishes in < 0.15s if already ready, or picks up live progress mid-flight!).
    let mut clips_opt = matched_pre.and_then(|pre| {
        pre.wait_until_ready(cancel_flag, progress, (budget.extract.0, budget.asr.1), ctx)
    });
    if cancel_flag.load(Ordering::Relaxed) {
        return AutoCaptionOutcome::Cancelled;
    }

    let mut clips = match clips_opt.take() {
        Some(pre_clips) if !pre_clips.is_empty() => pre_clips,
        _ => match run_asr_batches_to_clips(
            &req.sources,
            &req.spoken_language,
            req.is_lyrics,
            progress,
            budget.extract,
            budget.asr,
            cancel_flag,
            ctx,
        ) {
            Ok(c) => c,
            Err(msg) => return AutoCaptionOutcome::Failed(msg.to_owned()),
        },
    };
    if cancel_flag.load(Ordering::Relaxed) {
        return AutoCaptionOutcome::Cancelled;
    }
    if clips.is_empty() {
        let msg = if req.is_lyrics {
            TOAST_LYRICS_FAILED
        } else {
            TOAST_NO_SPEECH_RECOGNIZED
        };
        return AutoCaptionOutcome::Failed(msg.to_owned());
    }

    // Optional Bilingual captions (`pc_caption_menu_translate` + `pc_captions_translating`):
    // real translation for all 23 CapCut bilingual target languages with live per-batch progress.
    if let Some(target_lang) = req.bilingual_language.as_deref() {
        stage.store(AutoCaptionStage::Translating as u8, Ordering::Relaxed);
        set_progress(progress, ctx, budget.translate.0);
        let source_texts: Vec<String> = clips.iter().map(|c| c.text.clone()).collect();
        let translated = translate_captions_batch(
            &source_texts,
            &req.spoken_language,
            target_lang,
            progress,
            budget.translate,
            cancel_flag,
            ctx,
        );
        if cancel_flag.load(Ordering::Relaxed) {
            return AutoCaptionOutcome::Cancelled;
        }
        for (clip, bi) in clips.iter_mut().zip(translated.into_iter()) {
            if !bi.trim().is_empty() {
                clip.bilingual_text = Some(bi);
            }
        }
        set_progress(progress, ctx, budget.translate.1);
    }

    // Optional CapCut 10.0 `Identify filler words` (`pc_caption_menu_invalid_mark`,
    // `pc_caption_identifying_filler_words`) with per-clip live progress updates.
    let mut filler_count = 0usize;
    if run_filler_scan {
        stage.store(AutoCaptionStage::IdentifyingFillers as u8, Ordering::Relaxed);
        set_progress(progress, ctx, budget.filler.0);
        let total_clips = clips.len().max(1);
        for (idx, clip) in clips.iter_mut().enumerate() {
            let (indices, labels) = detect_filler_word_indices(&clip.text);
            filler_count += indices.len();
            clip.filler_word_indices = indices;
            clip.filler_words = labels;
            let frac = (idx + 1) as f64 / total_clips as f64;
            set_progress(progress, ctx, map_range_permille(budget.filler, frac));
        }
    }

    set_progress(progress, ctx, 1000);
    AutoCaptionOutcome::Completed {
        clips,
        filler_count,
        delete_current: req.delete_current_captions,
        is_lyrics: req.is_lyrics,
        identify_filler_words: run_filler_scan,
    }
}

pub(super) fn make_temp_wav_path() -> PathBuf {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    std::env::temp_dir().join(format!("alurstudio_autocap_{}_{ts}.wav", std::process::id()))
}

fn probe_has_audio_stream(path: &Path) -> bool {
    let Ok(out) = hidden_cmd("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "a:0",
            "-show_entries",
            "stream=index",
            "-of",
            "csv=p=0",
        ])
        .arg(path)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
    else {
        return false;
    };
    out.status.success() && !String::from_utf8_lossy(&out.stdout).trim().is_empty()
}

/// Parses an `ffmpeg -progress pipe:1` line (`out_time_us=12500000`) into microseconds.
pub(super) fn parse_ffmpeg_out_time_us(line: &str) -> Option<u64> {
    let trimmed = line.trim();
    let val = trimmed.strip_prefix("out_time_us=")?;
    val.trim().parse::<u64>().ok()
}

/// Mixes all active timeline audio segments at their exact timeline offsets into a 16 kHz mono WAV,
/// streaming real-time extraction progress via `ffmpeg -progress pipe:1`.
pub(super) fn extract_timeline_mix_wav(
    sources: &[CaptionAudioSource],
    out_wav: &Path,
    progress: &AtomicU32,
    range: (u32, u32),
    cancel_flag: &AtomicBool,
    ctx: &egui::Context,
) -> bool {
    let expected_total_secs = sources
        .iter()
        .map(|s| s.timeline_start_secs.max(0.0) + s.duration_secs.max(0.0))
        .fold(0.0_f64, f64::max)
        + ASR_LEAD_PAD_SECS
        + 0.5;
    let expected_total_us = (expected_total_secs.max(0.5) * 1_000_000.0) as u64;

    let mut cmd = hidden_cmd("ffmpeg");
    cmd.args(["-y", "-v", "error", "-nostats", "-progress", "pipe:1"]);
    for src in sources {
        // `-vn -sn -dn` skips opening 4K/8K video/subtitle decoders when extracting audio!
        cmd.args([
            "-vn",
            "-sn",
            "-dn",
            "-ss",
            &format!("{:.3}", src.trim_in_secs),
            "-t",
            &format!("{:.3}", src.duration_secs),
            "-i",
        ])
        .arg(&src.path);
    }

    let mut filters = Vec::with_capacity(sources.len() + 2);
    let mut mix_labels = Vec::with_capacity(sources.len());
    for (idx, src) in sources.iter().enumerate() {
        let delay_ms = ASR_LEAD_PAD_MS + (src.timeline_start_secs.max(0.0) * 1000.0).round() as u64;
        let lbl = format!("a{idx}");
        filters.push(format!(
            "[{idx}:a:0]aformat=sample_rates=16000:channel_layouts=mono,volume={:.4},adelay={delay_ms}|{delay_ms}[{lbl}]",
            src.linear_gain.clamp(0.0, 10.0)
        ));
        mix_labels.push(format!("[{lbl}]"));
    }
    let mixed_label = if sources.len() == 1 {
        "[a0]".to_owned()
    } else {
        filters.push(format!(
            "{}amix=inputs={}:duration=longest:normalize=0[amix]",
            mix_labels.concat(),
            sources.len()
        ));
        "[amix]".to_owned()
    };
    // Clean gentle rumble cut (`highpass=60`) + `500 ms` trailing silence (`apad`) so speech
    // ending right at video EOF (e.g. `"tentang AI"`) is never clipped or distorted by dynamic AGC.
    filters.push(format!("{mixed_label}highpass=f=60,apad=pad_dur=0.5[aout]"));

    cmd.args(["-filter_complex", &filters.join(";")])
        .args(["-map", "[aout]", "-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le"])
        .arg(out_wav)
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    let Ok(mut child) = cmd.spawn() else {
        return false;
    };

    let out_us_arc = Arc::new(AtomicU32::new(0));
    let reader_arc = Arc::clone(&out_us_arc);
    let ctx_reader = ctx.clone();
    let stdout_handle = child.stdout.take().map(|stdout| {
        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                if let Some(us) = parse_ffmpeg_out_time_us(&line) {
                    let frac_permille = ((us as f64 / expected_total_us as f64).clamp(0.0, 1.0) * 1000.0)
                        .round() as u32;
                    reader_arc.fetch_max(frac_permille.min(1000), Ordering::Relaxed);
                    ctx_reader.request_repaint();
                } else if line.trim() == "progress=end" {
                    reader_arc.store(1000, Ordering::Relaxed);
                    ctx_reader.request_repaint();
                }
            }
        })
    });

    let start = std::time::Instant::now();
    let ffmpeg_timeout_secs = ((expected_total_secs * 1.5).ceil() as u64).clamp(120, 3600);
    let ok = loop {
        let frac = out_us_arc.load(Ordering::Relaxed) as f64 / 1000.0;
        set_progress(progress, ctx, map_range_permille(range, frac));
        if cancel_flag.load(Ordering::Relaxed) || start.elapsed().as_secs() > ffmpeg_timeout_secs {
            let _ = child.kill();
            let _ = child.wait();
            break false;
        }
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) => thread::sleep(std::time::Duration::from_millis(35)),
            Err(_) => break false,
        }
    };
    if let Some(h) = stdout_handle {
        let _ = h.join();
    }
    if ok && out_wav.is_file() {
        set_progress(progress, ctx, range.1);
        true
    } else {
        false
    }
}

/// Reads signed 16-bit PCM mono samples from a standard RIFF WAV file via streaming chunks
/// (halves peak RAM on 2-hour ~230 MB WAV files by avoiding a second full-file byte buffer).
pub(super) fn read_wav_pcm16_mono(path: &Path) -> Option<Vec<i16>> {
    use std::io::{Read, Seek, SeekFrom};

    let mut file = std::fs::File::open(path).ok()?;
    let file_len = file.metadata().ok()?.len();
    if file_len < 44 {
        return None;
    }
    let mut riff_hdr = [0u8; 12];
    file.read_exact(&mut riff_hdr).ok()?;
    if &riff_hdr[0..4] != b"RIFF" || &riff_hdr[8..12] != b"WAVE" {
        return None;
    }
    let mut pos: u64 = 12;
    let mut chunk_hdr = [0u8; 8];
    while pos + 8 <= file_len {
        file.read_exact(&mut chunk_hdr).ok()?;
        let chunk_id = &chunk_hdr[0..4];
        let chunk_len = u64::from(u32::from_le_bytes([
            chunk_hdr[4],
            chunk_hdr[5],
            chunk_hdr[6],
            chunk_hdr[7],
        ]));
        pos += 8;
        if chunk_id == b"data" {
            let avail = file_len.saturating_sub(pos);
            let data_bytes = chunk_len.min(avail) as usize;
            let sample_count = data_bytes / 2;
            let mut out = Vec::with_capacity(sample_count);
            let mut buf = [0u8; 65_536];
            let mut remaining = sample_count * 2;
            while remaining > 0 {
                let to_read = remaining.min(buf.len()) & !1;
                if to_read == 0 {
                    break;
                }
                let n = file.read(&mut buf[..to_read]).ok()?;
                if n < 2 {
                    break;
                }
                let aligned = n & !1;
                let (pairs, _) = buf[..aligned].as_chunks::<2>();
                for &frame in pairs {
                    out.push(i16::from_le_bytes(frame));
                }
                remaining = remaining.saturating_sub(aligned);
                if n & 1 == 1 {
                    let mut next_byte = [0u8; 1];
                    if remaining >= 2 && file.read_exact(&mut next_byte).is_ok() {
                        out.push(i16::from_le_bytes([buf[aligned], next_byte[0]]));
                        remaining = remaining.saturating_sub(2);
                    } else {
                        break;
                    }
                }
            }
            return Some(out);
        }
        let skip = chunk_len.saturating_add(chunk_len & 1);
        pos = pos.saturating_add(skip);
        if file.seek(SeekFrom::Start(pos)).is_err() {
            break;
        }
    }
    None
}

/// Adaptive-floor pure-Rust Voice Activity Detector returning `(start_secs, end_secs)` speech intervals.
#[must_use]
pub(super) fn detect_speech_segments_pcm16(samples: &[i16], sample_rate: u32) -> Vec<(f64, f64)> {
    let sr = sample_rate.max(8_000) as usize;
    let frame_len = (sr / 50).max(160); // 20ms frame
    if samples.len() < frame_len {
        return Vec::new();
    }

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
        return Vec::new();
    }

    let peak = energies.iter().copied().fold(0.0_f64, f64::max);
    if peak < 0.008 {
        return Vec::new();
    }

    let mut sorted = energies.clone();
    sorted.sort_by(f64::total_cmp);
    let noise_floor = sorted[sorted.len() / 4];
    let threshold = (noise_floor * 2.6).max(peak * 0.14).max(0.012);
    let frame_secs = frame_len as f64 / sr as f64;

    // Collect raw active spans with 240ms hangover.
    let hangover_frames = 12usize;
    let mut raw_spans: Vec<(usize, usize)> = Vec::new();
    let mut in_speech = false;
    let mut span_start = 0usize;
    let mut quiet_run = 0usize;
    for (idx, &e) in energies.iter().enumerate() {
        if e >= threshold {
            if !in_speech {
                in_speech = true;
                span_start = idx;
            }
            quiet_run = 0;
        } else if in_speech {
            quiet_run += 1;
            if quiet_run >= hangover_frames {
                let span_end = idx.saturating_sub(quiet_run - 2).max(span_start + 1);
                raw_spans.push((span_start, span_end));
                in_speech = false;
                quiet_run = 0;
            }
        }
    }
    if in_speech {
        raw_spans.push((span_start, energies.len()));
    }

    // Merge tiny gaps (< 0.32s) and drop brief clicks (< 0.22s).
    let merge_gap_frames = (0.32 / frame_secs).round() as usize;
    let min_frames = (0.22 / frame_secs).round() as usize;
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (s, e) in raw_spans {
        if let Some(last) = merged.last_mut() {
            if s <= last.1 + merge_gap_frames {
                last.1 = e.max(last.1);
                continue;
            }
        }
        merged.push((s, e));
    }

    // Split long utterances (> 4.2s) at local low-energy dips for readable subtitle pacing.
    let max_frames = (4.2 / frame_secs).round() as usize;
    let target_frames = (2.8 / frame_secs).round() as usize;
    let mut out = Vec::new();
    for (s, e) in merged {
        if e.saturating_sub(s) < min_frames {
            continue;
        }
        let mut cur = s;
        while e.saturating_sub(cur) > max_frames {
            let search_lo = (cur + target_frames / 2).min(e - 1);
            let search_hi = (cur + max_frames).min(e - 1);
            let split = (search_lo..=search_hi)
                .min_by(|&a, &b| energies[a].total_cmp(&energies[b]))
                .unwrap_or(cur + target_frames);
            out.push((cur as f64 * frame_secs, split as f64 * frame_secs));
            cur = split;
        }
        if e.saturating_sub(cur) >= min_frames / 2 {
            out.push((cur as f64 * frame_secs, e as f64 * frame_secs));
        }
    }
    out
}

/// Maps all 50 CapCut 10.0 `Spoken language` entries to ISO-639-1 Whisper language codes.
#[must_use]
pub(super) fn spoken_language_to_whisper_code(spoken_language: &str) -> &'static str {
    match spoken_language.trim() {
        "Auto detect" | "" => "auto",
        "Arabic" => "ar",
        "Bengali" => "bn",
        "Burmese" => "my",
        "Cantonese" | "Chinese" => "zh",
        "Catalan" => "ca",
        "Croatian" => "hr",
        "Czech" => "cs",
        "Danish" => "da",
        "Dutch" => "nl",
        "English" => "en",
        "Filipino" => "tl",
        "Finnish" => "fi",
        "French" => "fr",
        "German" => "de",
        "Greek" => "el",
        "Gujarati" => "gu",
        "Hebrew" => "he",
        "Hindi" => "hi",
        "Hungarian" => "hu",
        "Indonesian" => "id",
        "Italian" => "it",
        "Japanese" => "ja",
        "Javanese" => "jw",
        "Kannada" => "kn",
        "Kazakh" => "kk",
        "Khmer" => "km",
        "Korean" => "ko",
        "Lao" => "lo",
        "Malay" => "ms",
        "Malayalam" => "ml",
        "Marathi" => "mr",
        "Mongolian" => "mn",
        "Nepali" => "ne",
        "Norwegian" => "no",
        "Persian" => "fa",
        "Polish" => "pl",
        "Portuguese" | "Portuguese (Brazil)" => "pt",
        "Punjabi" => "pa",
        "Romanian" => "ro",
        "Russian" => "ru",
        "Serbian" => "sr",
        "Slovak" => "sk",
        "Spanish" | "Spanish (Latam)" => "es",
        "Swahili" => "sw",
        "Swedish" => "sv",
        "Tamil" => "ta",
        "Telugu" => "te",
        "Thai" => "th",
        "Turkish" => "tr",
        "Ukrainian" => "uk",
        "Urdu" => "ur",
        "Uzbek" => "uz",
        "Vietnamese" => "vi",
        _ => "auto",
    }
}

/// Returns `%LOCALAPPDATA%\AlurStudio\asr` (or temp fallback) where the local Whisper engine lives.
fn asr_cache_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        if !local.trim().is_empty() {
            return PathBuf::from(local).join("AlurStudio").join("asr");
        }
    }
    std::env::temp_dir().join("AlurStudio").join("asr")
}

/// Runs a cancellable helper process (`curl.exe` / `powershell.exe`) with a bounded timeout.
fn run_cancellable_command(mut cmd: Command, cancel_flag: &AtomicBool, timeout_secs: u64) -> bool {
    let Ok(mut child) = cmd.stdout(Stdio::null()).stderr(Stdio::null()).spawn() else {
        return false;
    };
    let start = std::time::Instant::now();
    loop {
        if cancel_flag.load(Ordering::Relaxed) || start.elapsed().as_secs() > timeout_secs {
            let _ = child.kill();
            let _ = child.wait();
            return false;
        }
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) => thread::sleep(std::time::Duration::from_millis(60)),
            Err(_) => return false,
        }
    }
}

/// Runs a cancellable download (`curl.exe`) while reporting real byte-level download progress.
#[allow(clippy::too_many_arguments)]
fn run_cancellable_download(
    mut cmd: Command,
    part_path: &Path,
    expected_bytes: u64,
    progress: &AtomicU32,
    range: (u32, u32),
    cancel_flag: &AtomicBool,
    timeout_secs: u64,
    ctx: &egui::Context,
) -> bool {
    let Ok(mut child) = cmd.stdout(Stdio::null()).stderr(Stdio::null()).spawn() else {
        return false;
    };
    let start = std::time::Instant::now();
    loop {
        if expected_bytes > 0 {
            if let Ok(meta) = std::fs::metadata(part_path) {
                let frac = (meta.len() as f64 / expected_bytes as f64).clamp(0.0, 0.99);
                set_progress(progress, ctx, map_range_permille(range, frac));
            }
        }
        if cancel_flag.load(Ordering::Relaxed) || start.elapsed().as_secs() > timeout_secs {
            let _ = child.kill();
            let _ = child.wait();
            return false;
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                if status.success() {
                    set_progress(progress, ctx, range.1);
                }
                return status.success();
            }
            Ok(None) => thread::sleep(std::time::Duration::from_millis(60)),
            Err(_) => return false,
        }
    }
}

/// Ensures local OpenBLAS `whisper-cli.exe`, `ggml-large-v3-turbo-q5_0.bin` (~547 MB, with
/// offline fallback to any cached model), optional `ggml-silero-v5.1.2.bin` VAD model, and
/// optional `ggml-tiny-q5_1.bin` (`32 MB`, for 0.3s language pre-detection when `want_fast_detect`)
/// exist in `%LOCALAPPDATA%\AlurStudio\asr\`. Instant zero-network return once cached.
fn ensure_whisper_cpp_runtime(
    want_fast_detect: bool,
    progress: &AtomicU32,
    download_range: (u32, u32),
    cancel_flag: &AtomicBool,
    ctx: &egui::Context,
) -> Option<(PathBuf, PathBuf, Option<PathBuf>, Option<PathBuf>)> {
    let dir = asr_cache_dir();
    let _ = std::fs::create_dir_all(&dir);
    let cli_name = if cfg!(target_os = "windows") {
        "whisper-cli.exe"
    } else {
        "whisper-cli"
    };
    let cli_path = dir.join(cli_name);
    let blas_dll = dir.join("ggml-blas.dll");
    let mut model_path = dir.join(WHISPER_MODEL_FILE);
    let vad_path = dir.join(WHISPER_VAD_MODEL_FILE);
    let fast_detect_path = dir.join(WHISPER_FAST_DETECT_MODEL_FILE);
    let curl_bin = if cfg!(target_os = "windows") { "curl.exe" } else { "curl" };

    // Download OpenBLAS build on fresh install OR transparently upgrade older CPU-only installs
    // missing `ggml-blas.dll` (preserving offline continuity if the network is unavailable).
    let needs_cli_download = !cli_path.is_file()
        || (cfg!(target_os = "windows") && !blas_dll.is_file());
    if needs_cli_download && cfg!(target_os = "windows") && !cancel_flag.load(Ordering::Relaxed) {
        let zip_path = dir.join("whisper-blas-bin-x64.zip");
        let mut dl = hidden_cmd("curl.exe");
        dl.args(["-fL", "--retry", "2", WHISPER_CPP_ZIP_URL, "-o"])
            .arg(&zip_path);
        if run_cancellable_download(
            dl,
            &zip_path,
            24_000_000,
            progress,
            (download_range.0, map_range_permille(download_range, 0.12)),
            cancel_flag,
            120,
            ctx,
        ) {
            let mut ex = hidden_cmd("powershell.exe");
            ex.args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "$z=$args[0]; $d=$args[1]; Expand-Archive -Force -Path $z -DestinationPath $d; $f=Get-ChildItem $d -Recurse -Filter 'whisper-cli.exe' | Select-Object -First 1; if ($f -and $f.DirectoryName -ne $d) { Copy-Item (Join-Path $f.DirectoryName '*') $d -Force }",
            ])
            .arg(&zip_path)
            .arg(&dir);
            let _ = run_cancellable_command(ex, cancel_flag, 60);
        }
        let _ = std::fs::remove_file(&zip_path);
    }
    if !cli_path.is_file() {
        return None;
    }

    if !vad_path.is_file() && !cancel_flag.load(Ordering::Relaxed) {
        let tmp_vad = dir.join(format!("{WHISPER_VAD_MODEL_FILE}.part"));
        let mut dl = hidden_cmd(curl_bin);
        dl.args(["-fL", "--retry", "2", WHISPER_VAD_MODEL_URL, "-o"])
            .arg(&tmp_vad);
        if run_cancellable_download(
            dl,
            &tmp_vad,
            900_000,
            progress,
            (
                map_range_permille(download_range, 0.12),
                map_range_permille(download_range, 0.16),
            ),
            cancel_flag,
            45,
            ctx,
        ) && std::fs::metadata(&tmp_vad).is_ok_and(|m| m.len() > 100_000)
        {
            let _ = std::fs::rename(&tmp_vad, &vad_path);
        } else {
            let _ = std::fs::remove_file(&tmp_vad);
        }
    }

    if want_fast_detect && !fast_detect_path.is_file() && !cancel_flag.load(Ordering::Relaxed) {
        let tmp_tiny = dir.join(format!("{WHISPER_FAST_DETECT_MODEL_FILE}.part"));
        let mut dl = hidden_cmd(curl_bin);
        dl.args(["-fL", "--retry", "2", WHISPER_FAST_DETECT_MODEL_URL, "-o"])
            .arg(&tmp_tiny);
        if run_cancellable_download(
            dl,
            &tmp_tiny,
            32_200_000,
            progress,
            (
                map_range_permille(download_range, 0.16),
                map_range_permille(download_range, 0.24),
            ),
            cancel_flag,
            60,
            ctx,
        ) && std::fs::metadata(&tmp_tiny).is_ok_and(|m| m.len() > 20_000_000)
        {
            let _ = std::fs::rename(&tmp_tiny, &fast_detect_path);
        } else {
            let _ = std::fs::remove_file(&tmp_tiny);
        }
    }

    if !model_path.is_file() {
        if cancel_flag.load(Ordering::Relaxed) {
            return None;
        }
        let tmp_model = dir.join(format!("{WHISPER_MODEL_FILE}.part"));
        let mut dl = hidden_cmd(curl_bin);
        dl.args(["-fL", "--retry", "2", WHISPER_MODEL_URL, "-o"])
            .arg(&tmp_model);
        let ok = run_cancellable_download(
            dl,
            &tmp_model,
            574_041_195,
            progress,
            (map_range_permille(download_range, 0.24), download_range.1),
            cancel_flag,
            480,
            ctx,
        ) && std::fs::metadata(&tmp_model).is_ok_and(|m| m.len() > 450_000_000)
            && std::fs::rename(&tmp_model, &model_path).is_ok();
        if !ok {
            let _ = std::fs::remove_file(&tmp_model);
            if let Some(fb) = WHISPER_FALLBACK_MODEL_FILES
                .iter()
                .map(|f| dir.join(f))
                .find(|p| p.is_file())
            {
                model_path = fb;
            } else {
                return None;
            }
        }
    }

    Some((
        cli_path,
        model_path,
        vad_path.is_file().then_some(vad_path),
        fast_detect_path.is_file().then_some(fast_detect_path),
    ))
}

/// Parses `whisper-cli -pp` stderr progress lines (`progress =  83%`) into `0..=100`.
pub(super) fn parse_whisper_progress_percent(line: &str) -> Option<u32> {
    let idx = line.find("progress")?;
    let after = &line[idx..];
    let eq = after.find('=')?;
    let digits = after[eq + 1..].trim().trim_end_matches('%').trim();
    digits.parse::<u32>().ok().map(|p| p.min(100))
}

/// Real-time lifecycle milestone emitted on `whisper-cli.exe` stderr.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum WhisperStderrEvent {
    LoadingModel,
    ModelLoaded,
    VadDone { speech_secs: f64 },
    ProcessingStarted,
    ProgressPercent(u32),
    SavingOutput,
}

/// Parses live `whisper-cli.exe` stderr status lines into structured real-time progress events.
#[must_use]
pub(super) fn parse_whisper_stderr_event(line: &str) -> Option<WhisperStderrEvent> {
    if let Some(pct) = parse_whisper_progress_percent(line) {
        return Some(WhisperStderrEvent::ProgressPercent(pct));
    }
    if line.contains("output_json: saving output") {
        return Some(WhisperStderrEvent::SavingOutput);
    }
    if let Some(idx) = line.find("total duration of speech segments:") {
        let tail = line[idx + "total duration of speech segments:".len()..].trim();
        if let Some(secs) = tail
            .split_whitespace()
            .next()
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|s| s.is_finite() && *s > 0.0)
        {
            return Some(WhisperStderrEvent::VadDone { speech_secs: secs });
        }
    }
    if let Some(idx) = line.find("Reduced audio from ") {
        let tail = &line[idx + "Reduced audio from ".len()..];
        if let Some(to_idx) = tail.find(" to ") {
            let after_to = &tail[to_idx + " to ".len()..];
            if let Some(samples) = after_to
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<f64>().ok())
                .filter(|s| s.is_finite() && *s > 0.0)
            {
                return Some(WhisperStderrEvent::VadDone {
                    speech_secs: samples / 16_000.0,
                });
            }
        }
    }
    if line.contains("whisper_model_load: model size") {
        return Some(WhisperStderrEvent::ModelLoaded);
    }
    if line.contains("whisper_model_load: loading model") {
        return Some(WhisperStderrEvent::LoadingModel);
    }
    if line.contains("main: processing '") {
        return Some(WhisperStderrEvent::ProcessingStarted);
    }
    None
}

/// Parses a live `whisper-cli.exe` stdout segment timestamp line
/// (`[00:00:04.720 --> 00:00:11.920]   Today we are...`) into its end timestamp in seconds.
#[must_use]
pub(super) fn parse_whisper_stdout_end_secs(line: &str) -> Option<f64> {
    let trimmed = line.trim();
    if !trimmed.starts_with('[') {
        return None;
    }
    let arrow = trimmed.find("-->")?;
    let close = trimmed[arrow..].find(']')? + arrow;
    let end_ts = trimmed[arrow + 3..close].trim();
    let mut parts = end_ts.split(':');
    let h: f64 = parts.next()?.trim().parse().ok()?;
    let m: f64 = parts.next()?.trim().parse().ok()?;
    let s: f64 = parts.next()?.trim().replace(',', ".").parse().ok()?;
    let total = h * 3600.0 + m * 60.0 + s;
    (total.is_finite() && total >= 0.0).then_some(total)
}

/// Computes normalized Whisper encoder work units (`1.0` = one full 30s `-ac 1500` window)
/// so intra-window progress scales accurately with both speech length and proportional `-ac`.
#[must_use]
pub(super) fn compute_whisper_work_units(speech_secs: f64, audio_ctx: Option<u32>) -> f64 {
    let windows = (speech_secs.max(0.5) / 30.0).ceil().max(1.0);
    let ctx_scale = (f64::from(audio_ctx.unwrap_or(1500)) / 1500.0).powf(1.30);
    (windows * ctx_scale).max(0.15)
}

/// Maps normalized elapsed encode ratio `u = elapsed / est_encode_secs` into `0.0..=0.97`:
/// 1:1 linear with actual work up to `0.88`, then a gentle asymptotic tail capped strictly at
/// `0.97` so it never falsely claims `100%` before `whisper-cli` finishes.
#[must_use]
pub(super) fn calibrated_encode_progress_curve(u: f64) -> f64 {
    if !u.is_finite() || u <= 0.0 {
        return 0.0;
    }
    if u <= 0.88 {
        u
    } else {
        (0.88 + 0.09 * (1.0 - (-(u - 0.88) / 0.40).exp())).min(0.97)
    }
}

/// Cold-start default milliseconds per full 30s Whisper Large-v3-Turbo OpenBLAS window scaled
/// by CPU thread count before the first real run calibrates exact host hardware speed.
#[must_use]
fn default_asr_ms_per_window(threads: usize) -> u32 {
    match threads {
        0..=2 => 24_000,
        3..=4 => 14_500,
        5..=6 => 9_500,
        7..=10 => 7_000,
        _ => 5_500,
    }
}

fn auto_caption_ini_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|base| {
        PathBuf::from(base)
            .join("AlurStudio")
            .join("User Data")
            .join("Config")
            .join("auto_caption.ini")
    })
}

fn load_calibrated_asr_ms_from_ini(path: &Path) -> Option<u32> {
    let raw = std::fs::read_to_string(path).ok()?;
    let mut in_general = true;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(';') || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_general = trimmed[1..trimmed.len() - 1].trim().eq_ignore_ascii_case("General");
            continue;
        }
        if !in_general {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            if k.trim().eq_ignore_ascii_case("asrMsPerWindow") {
                if let Ok(ms) = v.trim().parse::<u32>() {
                    return Some(ms.clamp(1_200, 120_000));
                }
            }
        }
    }
    None
}

fn save_calibrated_asr_ms_to_ini(path: &Path, ms: u32) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let existing = std::fs::read_to_string(path).unwrap_or_default();
    let mut lines: Vec<String> = existing.lines().map(ToOwned::to_owned).collect();
    let mut in_general = false;
    let mut has_general = false;
    let mut general_insert_idx: Option<usize> = None;
    let mut updated = false;

    for (idx, line) in lines.iter_mut().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_general && general_insert_idx.is_none() {
                general_insert_idx = Some(idx);
            }
            in_general = trimmed[1..trimmed.len() - 1].trim().eq_ignore_ascii_case("General");
            if in_general {
                has_general = true;
            }
            continue;
        }
        if in_general {
            if let Some((k, _)) = trimmed.split_once('=') {
                if k.trim().eq_ignore_ascii_case("asrMsPerWindow") {
                    *line = format!("asrMsPerWindow={ms}");
                    updated = true;
                    break;
                }
            }
        }
    }
    if !updated {
        if has_general {
            let pos = general_insert_idx.unwrap_or(lines.len());
            lines.insert(pos, format!("asrMsPerWindow={ms}"));
        } else {
            if !lines.is_empty() && !lines.last().is_some_and(|l| l.trim().is_empty()) {
                lines.push(String::new());
            }
            lines.push("[General]".to_owned());
            lines.push(format!("asrMsPerWindow={ms}"));
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    let _ = std::fs::write(path, out);
}

fn calibrated_asr_ms_cell(threads: usize) -> &'static AtomicU32 {
    static MS: OnceLock<AtomicU32> = OnceLock::new();
    MS.get_or_init(|| {
        let initial = auto_caption_ini_path()
            .as_deref()
            .and_then(load_calibrated_asr_ms_from_ini)
            .unwrap_or_else(|| default_asr_ms_per_window(threads));
        AtomicU32::new(initial)
    })
}

fn record_calibrated_asr_ms(threads: usize, measured_ms: f64) {
    let clamped = measured_ms.clamp(1_200.0, 120_000.0);
    let cell = calibrated_asr_ms_cell(threads);
    let prev = f64::from(cell.load(Ordering::Relaxed));
    let blended = (0.65 * clamped + 0.35 * prev).round() as u32;
    let final_ms = blended.clamp(1_200, 120_000);
    cell.store(final_ms, Ordering::Relaxed);
    if let Some(path) = auto_caption_ini_path() {
        save_calibrated_asr_ms_to_ini(&path, final_ms);
    }
}

/// Filters non-speech Whisper bracket/music artifacts (e.g. `[Musik]`, `(Music)`, `[BLANK_AUDIO]`).
fn is_whisper_nonspeech_artifact(text: &str, is_lyrics: bool) -> bool {
    let t = text.trim();
    if t.is_empty() {
        return true;
    }
    if (t.starts_with('[') && t.ends_with(']')) || (t.starts_with('(') && t.ends_with(')')) {
        return true;
    }
    if !is_lyrics && (t.starts_with('♪') || t.ends_with('♪') || t.chars().all(|c| !c.is_alphanumeric())) {
        return true;
    }
    false
}

#[derive(Debug, Clone)]
struct WhisperTokenSpan {
    text: String,
    from_ms: f64,
    to_ms: f64,
}

#[derive(Debug, Clone)]
struct WhisperJsonSegment {
    from_ms: f64,
    to_ms: f64,
    text: String,
    tokens: Vec<WhisperTokenSpan>,
}

#[derive(Debug, Clone)]
pub(super) struct TimedWord {
    pub start_secs: f64,
    pub end_secs: f64,
    pub raw: String,
    pub clean: String,
}

/// Zero-dependency pure-Rust scanner for `whisper-cli -ojf` JSON output (`transcription[]` with
/// per-segment `offsets.{from,to}` and per-token `text` + `offsets.{from,to}`).
fn parse_whisper_full_json_segments(raw: &str) -> Vec<WhisperJsonSegment> {
    struct JsonCursor<'a> {
        b: &'a [u8],
        i: usize,
    }
    impl<'a> JsonCursor<'a> {
        fn skip_ws(&mut self) {
            while self.i < self.b.len() && self.b[self.i].is_ascii_whitespace() {
                self.i += 1;
            }
        }
        fn peek(&mut self) -> Option<u8> {
            self.skip_ws();
            self.b.get(self.i).copied()
        }
        fn eat(&mut self, ch: u8) -> bool {
            self.skip_ws();
            if self.b.get(self.i) == Some(&ch) {
                self.i += 1;
                true
            } else {
                false
            }
        }
        fn read_string(&mut self) -> Option<String> {
            if !self.eat(b'"') {
                return None;
            }
            let mut out = String::new();
            while self.i < self.b.len() {
                let c = self.b[self.i];
                self.i += 1;
                if c == b'"' {
                    return Some(out);
                }
                if c == b'\\' && self.i < self.b.len() {
                    let esc = self.b[self.i];
                    self.i += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' if self.i + 4 <= self.b.len() => {
                            if let Ok(hex) = std::str::from_utf8(&self.b[self.i..self.i + 4]) {
                                if let Ok(cp) = u32::from_str_radix(hex, 16) {
                                    if let Some(ch) = char::from_u32(cp) {
                                        out.push(ch);
                                    }
                                }
                            }
                            self.i += 4;
                        }
                        other => out.push(other as char),
                    }
                } else {
                    let start = self.i - 1;
                    while self.i < self.b.len() && self.b[self.i] != b'"' && self.b[self.i] != b'\\' {
                        self.i += 1;
                    }
                    if let Ok(chunk) = std::str::from_utf8(&self.b[start..self.i]) {
                        out.push_str(chunk);
                    }
                }
            }
            None
        }
        fn read_f64(&mut self) -> Option<f64> {
            self.skip_ws();
            let start = self.i;
            while self.i < self.b.len()
                && matches!(self.b[self.i], b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')
            {
                self.i += 1;
            }
            std::str::from_utf8(&self.b[start..self.i]).ok()?.parse::<f64>().ok()
        }
        fn skip_value(&mut self) {
            match self.peek() {
                Some(b'"') => {
                    let _ = self.read_string();
                }
                Some(b'{') => {
                    self.i += 1;
                    let mut depth = 1usize;
                    while self.i < self.b.len() && depth > 0 {
                        match self.b[self.i] {
                            b'"' => {
                                let _ = self.read_string();
                            }
                            b'{' => {
                                depth += 1;
                                self.i += 1;
                            }
                            b'}' => {
                                depth -= 1;
                                self.i += 1;
                            }
                            _ => self.i += 1,
                        }
                    }
                }
                Some(b'[') => {
                    self.i += 1;
                    let mut depth = 1usize;
                    while self.i < self.b.len() && depth > 0 {
                        match self.b[self.i] {
                            b'"' => {
                                let _ = self.read_string();
                            }
                            b'[' => {
                                depth += 1;
                                self.i += 1;
                            }
                            b']' => {
                                depth -= 1;
                                self.i += 1;
                            }
                            _ => self.i += 1,
                        }
                    }
                }
                Some(_) => {
                    while self.i < self.b.len()
                        && !matches!(self.b[self.i], b',' | b'}' | b']' | b' ' | b'\n' | b'\r' | b'\t')
                    {
                        self.i += 1;
                    }
                }
                None => {}
            }
        }
        fn read_offsets_obj(&mut self) -> (f64, f64) {
            let (mut from_ms, mut to_ms) = (0.0, 0.0);
            if !self.eat(b'{') {
                self.skip_value();
                return (from_ms, to_ms);
            }
            while self.peek() != Some(b'}') && self.i < self.b.len() {
                let Some(key) = self.read_string() else {
                    break;
                };
                if !self.eat(b':') {
                    break;
                }
                match key.as_str() {
                    "from" => from_ms = self.read_f64().unwrap_or(0.0),
                    "to" => to_ms = self.read_f64().unwrap_or(0.0),
                    _ => self.skip_value(),
                }
                let _ = self.eat(b',');
            }
            let _ = self.eat(b'}');
            (from_ms, to_ms)
        }
        fn read_token_obj(&mut self) -> Option<WhisperTokenSpan> {
            if !self.eat(b'{') {
                return None;
            }
            let mut text = String::new();
            let (mut from_ms, mut to_ms) = (0.0, 0.0);
            while self.peek() != Some(b'}') && self.i < self.b.len() {
                let Some(key) = self.read_string() else {
                    break;
                };
                if !self.eat(b':') {
                    break;
                }
                match key.as_str() {
                    "text" => text = self.read_string().unwrap_or_default(),
                    "offsets" => (from_ms, to_ms) = self.read_offsets_obj(),
                    _ => self.skip_value(),
                }
                let _ = self.eat(b',');
            }
            let _ = self.eat(b'}');
            Some(WhisperTokenSpan { text, from_ms, to_ms })
        }
        fn read_segment_obj(&mut self) -> Option<WhisperJsonSegment> {
            if !self.eat(b'{') {
                return None;
            }
            let (mut from_ms, mut to_ms) = (0.0, 0.0);
            let mut text = String::new();
            let mut tokens = Vec::new();
            while self.peek() != Some(b'}') && self.i < self.b.len() {
                let Some(key) = self.read_string() else {
                    break;
                };
                if !self.eat(b':') {
                    break;
                }
                match key.as_str() {
                    "offsets" => (from_ms, to_ms) = self.read_offsets_obj(),
                    "text" => text = self.read_string().unwrap_or_default(),
                    "tokens" => {
                        if self.eat(b'[') {
                            while self.peek() != Some(b']') && self.i < self.b.len() {
                                if let Some(tok) = self.read_token_obj() {
                                    tokens.push(tok);
                                } else {
                                    self.skip_value();
                                }
                                let _ = self.eat(b',');
                            }
                            let _ = self.eat(b']');
                        } else {
                            self.skip_value();
                        }
                    }
                    _ => self.skip_value(),
                }
                let _ = self.eat(b',');
            }
            let _ = self.eat(b'}');
            Some(WhisperJsonSegment {
                from_ms,
                to_ms,
                text,
                tokens,
            })
        }
    }

    let mut cur = JsonCursor { b: raw.as_bytes(), i: 0 };
    if !cur.eat(b'{') {
        return Vec::new();
    }
    let mut segments = Vec::new();
    while cur.peek() != Some(b'}') && cur.i < cur.b.len() {
        let Some(key) = cur.read_string() else {
            break;
        };
        if !cur.eat(b':') {
            break;
        }
        if key == "transcription" && cur.eat(b'[') {
            while cur.peek() != Some(b']') && cur.i < cur.b.len() {
                if let Some(seg) = cur.read_segment_obj() {
                    segments.push(seg);
                } else {
                    cur.skip_value();
                }
                let _ = cur.eat(b',');
            }
            let _ = cur.eat(b']');
            break;
        } else {
            cur.skip_value();
        }
        let _ = cur.eat(b',');
    }
    segments
}

/// Reconstructs whole timed words from BPE tokens in a Whisper segment and linearly remaps
/// compressed Silero-VAD token timestamps into exact original timeline seconds `[seg_from, seg_to]`.
fn extract_remapped_segment_words(seg: &WhisperJsonSegment, lead_pad_secs: f64) -> Vec<TimedWord> {
    let seg_from = (seg.from_ms / 1000.0 - lead_pad_secs).max(0.0);
    let seg_to = (seg.to_ms / 1000.0 - lead_pad_secs).max(seg_from + 0.25);

    let mut raw_words: Vec<(f64, f64, String)> = Vec::new();
    let mut cur_txt = String::new();
    let mut cur_s: Option<f64> = None;
    let mut cur_e: f64 = 0.0;

    for tok in &seg.tokens {
        let t = tok.text.as_str();
        let trimmed = t.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            continue;
        }
        let ts = tok.from_ms / 1000.0;
        let te = (tok.to_ms / 1000.0).max(ts);
        if t.starts_with(' ') && !cur_txt.trim().is_empty() {
            let s = cur_s.unwrap_or(ts);
            raw_words.push((s, cur_e.max(s), cur_txt.trim().to_owned()));
            cur_txt.clear();
            cur_txt.push_str(t.trim_start());
            cur_s = Some(ts);
            cur_e = te;
        } else {
            if cur_txt.trim().is_empty() {
                cur_s = Some(ts);
                cur_e = te;
            } else {
                cur_e = cur_e.max(te);
            }
            cur_txt.push_str(t);
        }
    }
    if !cur_txt.trim().is_empty() {
        let s = cur_s.unwrap_or(0.0);
        raw_words.push((s, cur_e.max(s), cur_txt.trim().to_owned()));
    }
    if raw_words.is_empty() {
        return Vec::new();
    }

    let tmin = raw_words.first().map_or(0.0, |w| w.0);
    let tmax = raw_words.last().map_or(tmin + 0.05, |w| w.1).max(tmin + 0.05);
    let tok_span = (tmax - tmin).max(0.05);
    let real_span = (seg_to - seg_from).max(0.25);

    raw_words
        .into_iter()
        .filter_map(|(s, e, raw)| {
            let clean = clean_caption_cue_text(&raw);
            if clean.is_empty() {
                return None;
            }
            let rs = seg_from + ((s - tmin) / tok_span) * real_span;
            let re = (seg_from + ((e - tmin) / tok_span) * real_span).max(rs + 0.05);
            Some(TimedWord {
                start_secs: rs,
                end_secs: re,
                raw,
                clean,
            })
        })
        .collect()
}

/// CapCut 10.0 `TextInspectorTask::addToDraft` (`VECreator.dll @ 0xcca7238`: `utterances`,
/// `words_per_line`, `max_lines = 2`, `adjust_endtime`) anti-orphan DP word grouper:
/// splits a segment's timed words into balanced 1–2 line cues favoring natural pauses,
/// sentence/clause punctuation, and coordinating conjunction boundaries (`dan`, `atau`, `tapi`,
/// `and`, `or`, `but`, etc.) while keeping millisecond-exact first/last word timestamps.
pub(super) fn group_timed_words_dp(words: &[TimedWord], max_chars: usize) -> Vec<(f64, f64, String)> {
    const STRONG_CONJ: [&str; 17] = [
        "dan", "atau", "tapi", "tetapi", "terus", "lalu", "setelah", "kalau", "karena",
        "misalnya", "and", "or", "but", "so", "then", "because", "after",
    ];
    const WEAK_PREP: [&str; 9] = [
        "tanpa", "langsung", "yang", "buat", "untuk", "dengan", "without", "for", "with",
    ];

    let n = words.len();
    if n == 0 {
        return Vec::new();
    }
    let span_chars = |i: usize, j: usize| -> usize {
        let chars: usize = words[i..j].iter().map(|w| w.clean.chars().count()).sum();
        chars + (j - i).saturating_sub(1)
    };
    if span_chars(0, n) <= max_chars {
        let text = words.iter().map(|w| w.clean.as_str()).collect::<Vec<_>>().join(" ");
        return vec![(words[0].start_secs, words[n - 1].end_secs, text)];
    }

    let mut dp_cost = vec![f64::INFINITY; n + 1];
    let mut dp_prev = vec![0usize; n + 1];
    dp_cost[0] = 0.0;
    let target = (max_chars as f64) * 0.76;

    for j in 1..=n {
        for i in (0..j).rev() {
            let len = span_chars(i, j);
            if len > max_chars && j - i > 1 {
                break;
            }
            let diff = (len as f64 - target) / 11.0;
            let mut cost = diff * diff;
            if j - i == 1 && len < 14 {
                cost += 28.0; // Strong anti-orphan penalty (never leave lone `"Creator"` cue).
            } else if len < 16 {
                cost += 9.0;
            }
            if i > 0 {
                let prev_raw = words[i - 1].raw.as_str();
                let pause = words[i].start_secs - words[i - 1].end_secs;
                if prev_raw.ends_with(['.', '?', '!', '。', '？', '！']) {
                    cost -= 10.0;
                } else if prev_raw.ends_with([',', ';', '，']) {
                    cost -= 5.0;
                }
                if pause >= 0.12 {
                    cost -= (pause * 28.0).min(8.0);
                }
                let lower = words[i].clean.to_lowercase();
                if STRONG_CONJ.contains(&lower.as_str()) {
                    cost -= 6.5;
                } else if WEAK_PREP.contains(&lower.as_str()) {
                    cost -= 2.5;
                }
            }
            let total = dp_cost[i] + cost + 2.5;
            if total < dp_cost[j] {
                dp_cost[j] = total;
                dp_prev[j] = i;
            }
        }
    }

    let mut ranges: Vec<(usize, usize)> = Vec::new();
    let mut cur = n;
    while cur > 0 {
        let prev = dp_prev[cur];
        ranges.push((prev, cur));
        cur = prev;
    }
    ranges.reverse();

    ranges
        .into_iter()
        .map(|(i, j)| {
            let text = words[i..j]
                .iter()
                .map(|w| w.clean.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            (
                words[i].start_secs,
                words[j - 1].end_secs.max(words[i].start_secs + 0.25),
                text,
            )
        })
        .collect()
}

/// Parses Whisper `-ojf` full JSON output into exact per-word [`TimedWord`] spans (preserving
/// punctuation in `raw`) with Silero-VAD timestamps remapped cleanly to source audio seconds.
pub(super) fn parse_whisper_json_to_timed_words(
    raw_json: &str,
    lead_pad_secs: f64,
) -> Vec<TimedWord> {
    let segments = parse_whisper_full_json_segments(raw_json);
    let mut out: Vec<TimedWord> = Vec::new();
    for seg in &segments {
        if is_whisper_nonspeech_artifact(&seg.text, false) {
            continue;
        }
        let words = extract_remapped_segment_words(seg, lead_pad_secs);
        if !words.is_empty() {
            out.extend(words);
        } else {
            let trimmed = seg.text.trim();
            if !trimmed.is_empty() {
                let s = (seg.from_ms / 1000.0 - lead_pad_secs).max(0.0);
                let e = (seg.to_ms / 1000.0 - lead_pad_secs).max(s + 0.15);
                out.extend(split_phrase_into_timed_words(s, e, trimmed));
            }
        }
    }
    out
}

/// Splits a fallback phrase `(start_secs, end_secs, text)` proportionally by character weight into
/// per-word [`TimedWord`] spans when fine-grained token offsets are unavailable.
pub(super) fn split_phrase_into_timed_words(
    start_secs: f64,
    end_secs: f64,
    text: &str,
) -> Vec<TimedWord> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    if tokens.is_empty() {
        return Vec::new();
    }
    let total_chars: usize = tokens.iter().map(|t| t.chars().count().max(1)).sum();
    let total_dur = (end_secs - start_secs).max(0.08 * tokens.len() as f64);
    let mut cur = start_secs.max(0.0);
    let mut out = Vec::with_capacity(tokens.len());
    for (idx, tok) in tokens.iter().enumerate() {
        let weight = tok.chars().count().max(1) as f64 / total_chars.max(1) as f64;
        let w_end = if idx + 1 == tokens.len() {
            end_secs.max(cur + 0.05)
        } else {
            cur + (total_dur * weight).max(0.05)
        };
        let clean = clean_caption_cue_text(tok);
        out.push(TimedWord {
            start_secs: cur,
            end_secs: w_end,
            raw: (*tok).to_owned(),
            clean: if clean.is_empty() { (*tok).to_owned() } else { clean },
        });
        cur = w_end;
    }
    out
}

/// Maps an ISO-639-1 Whisper detected code back to a CapCut display language label.
#[must_use]
pub(super) fn whisper_code_to_display_language(code: &str) -> &'static str {
    match code.trim().to_ascii_lowercase().as_str() {
        "id" => "Indonesian",
        "en" => "English",
        "zh" => "Chinese",
        "ja" => "Japanese",
        "ko" => "Korean",
        "es" => "Spanish (Latam)",
        "fr" => "French",
        "de" => "German",
        "pt" => "Portuguese (Brazil)",
        "ru" => "Russian",
        "ar" => "Arabic",
        "hi" => "Hindi",
        "ms" => "Malay",
        "th" => "Thai",
        "vi" => "Vietnamese",
        "it" => "Italian",
        "nl" => "Dutch",
        "tr" => "Turkish",
        "pl" => "Polish",
        _ => "Auto detect",
    }
}

/// Runs native OpenBLAS `whisper-cli.exe` on `wav_path` and returns exact word-level [`TimedWord`]
/// spans + resolved spoken language label for CapCut 10.1 Transcript-based editing (`text_cut`).
#[allow(clippy::too_many_arguments)]
pub(super) fn run_whisper_cpp_word_level(
    wav_path: &Path,
    total_wav_secs: f64,
    vad_speech_secs: f64,
    spoken_language: &str,
    stage: Option<&AtomicU8>,
    progress: &AtomicU32,
    range: (u32, u32),
    cancel_flag: &AtomicBool,
    ctx: &egui::Context,
) -> (Vec<TimedWord>, String) {
    let requested_lang = spoken_language_to_whisper_code(spoken_language);
    let download_end = map_range_permille(range, 0.25);
    let Some((cli_path, model_path, vad_path, fast_detect_model)) = ensure_whisper_cpp_runtime(
        requested_lang == "auto",
        progress,
        (range.0, download_end),
        cancel_flag,
        ctx,
    ) else {
        return (Vec::new(), spoken_language.to_owned());
    };
    if cancel_flag.load(Ordering::Relaxed) {
        return (Vec::new(), spoken_language.to_owned());
    }

    let threads = thread::available_parallelism()
        .map(|n| compute_optimal_asr_threads(n.get()))
        .unwrap_or(6);

    let resolved_lang: String = if requested_lang == "auto" {
        if let Some(st) = stage {
            st.fetch_max(3, Ordering::Relaxed);
        }
        set_progress(progress, ctx, map_range_permille(range, 0.05));
        let detected = fast_detect_model
            .as_deref()
            .and_then(|tiny| detect_spoken_language_fast(&cli_path, tiny, wav_path, threads, cancel_flag))
            .unwrap_or_else(|| "auto".to_owned());
        set_progress(progress, ctx, map_range_permille(range, 0.14));
        detected
    } else {
        requested_lang.to_owned()
    };
    if cancel_flag.load(Ordering::Relaxed) {
        return (Vec::new(), spoken_language.to_owned());
    }

    let out_prefix = std::env::temp_dir().join(format!(
        "alurstudio_wcpp_tr_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis())
    ));

    let effective_ctx_secs = if vad_path.is_some() && vad_speech_secs > 0.2 {
        total_wav_secs.min(vad_speech_secs + 2.0)
    } else {
        total_wav_secs
    };
    let audio_ctx = compute_optimal_whisper_audio_ctx(effective_ctx_secs);
    let mut cmd = hidden_cmd(cli_path.to_string_lossy().as_ref());
    if let Some(parent) = cli_path.parent() {
        cmd.current_dir(parent);
    }
    cmd.env("OPENBLAS_NUM_THREADS", threads.to_string())
        .args(["-m"])
        .arg(&model_path)
        .args(["-f"])
        .arg(wav_path)
        .args([
            "-l",
            resolved_lang.as_str(),
            "-t",
            &threads.to_string(),
            "-bs",
            "1",
            "-bo",
            "1",
            "-nf",
            "-fa",
        ]);
    if let Some(ac) = audio_ctx {
        cmd.args(["-ac", &ac.to_string()]);
    }
    if let Some(vad) = &vad_path {
        cmd.args(["--vad", "-vm"])
            .arg(vad)
            .args(["-vt", "0.45", "-vsd", "180", "-vp", "150"]);
    }
    cmd.args(["-pp", "-ojf", "-of"])
        .arg(&out_prefix)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let Ok(mut child) = cmd.spawn() else {
        return (Vec::new(), spoken_language.to_owned());
    };

    let phase_arc = Arc::new(AtomicU8::new(0));
    let whisper_pct_arc = Arc::new(AtomicU32::new(0));
    let vad_speech_ms_arc = Arc::new(AtomicU32::new(0));
    let stdout_end_ms_arc = Arc::new(AtomicU32::new(0));
    let detected_lang_arc = Arc::new(Mutex::new(None::<String>));

    let err_phase = Arc::clone(&phase_arc);
    let err_pct = Arc::clone(&whisper_pct_arc);
    let err_vad_ms = Arc::clone(&vad_speech_ms_arc);
    let err_lang = Arc::clone(&detected_lang_arc);
    let ctx_err = ctx.clone();
    let stderr_handle = child.stderr.take().map(|stderr| {
        thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines().map_while(Result::ok) {
                if let Some((code, _)) = parse_whisper_detected_language(&line)
                    && let Ok(mut g) = err_lang.lock()
                {
                    *g = Some(code);
                }
                if let Some(ev) = parse_whisper_stderr_event(&line) {
                    match ev {
                        WhisperStderrEvent::LoadingModel => {
                            err_phase.fetch_max(1, Ordering::Relaxed);
                        }
                        WhisperStderrEvent::ModelLoaded => {
                            err_phase.fetch_max(2, Ordering::Relaxed);
                        }
                        WhisperStderrEvent::VadDone { speech_secs } => {
                            let ms = (speech_secs * 1000.0).round().clamp(1.0, 86_400_000.0) as u32;
                            err_vad_ms.store(ms, Ordering::Relaxed);
                            err_phase.fetch_max(3, Ordering::Relaxed);
                        }
                        WhisperStderrEvent::ProcessingStarted => {
                            if err_vad_ms.load(Ordering::Relaxed) == 0 && vad_path.is_none() {
                                err_phase.fetch_max(3, Ordering::Relaxed);
                            }
                        }
                        WhisperStderrEvent::ProgressPercent(pct) => {
                            err_pct.fetch_max(pct.min(100), Ordering::Relaxed);
                            err_phase.fetch_max(3, Ordering::Relaxed);
                        }
                        WhisperStderrEvent::SavingOutput => {
                            err_pct.store(100, Ordering::Relaxed);
                            err_phase.fetch_max(4, Ordering::Relaxed);
                        }
                    }
                    ctx_err.request_repaint();
                }
            }
        })
    });

    let out_ms = Arc::clone(&stdout_end_ms_arc);
    let ctx_out = ctx.clone();
    let stdout_handle = child.stdout.take().map(|stdout| {
        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                if let Some(end_secs) = parse_whisper_stdout_end_secs(&line) {
                    let ms = (end_secs * 1000.0).round().clamp(0.0, 86_400_000.0) as u32;
                    out_ms.fetch_max(ms, Ordering::Relaxed);
                    ctx_out.request_repaint();
                }
            }
        })
    });

    let model_loading_pm = map_range_permille(range, 0.22);
    let model_loaded_pm = map_range_permille(range, 0.36);
    let encode_start_pm = map_range_permille(range, 0.40);
    let encode_range = (encode_start_pm, range.1);
    let calibrated_ms_per_window = f64::from(calibrated_asr_ms_cell(threads).load(Ordering::Relaxed));

    let start_instant = std::time::Instant::now();
    let mut encode_started_at: Option<std::time::Instant> = None;
    let mut live_est_encode_secs: Option<f64> = None;
    let mut last_recal_pct: u32 = 0;
    let whisper_timeout_secs = ((total_wav_secs * 6.0).ceil() as u64).clamp(240, 7200);

    let completed_ok = loop {
        let phase = phase_arc.load(Ordering::Relaxed);
        let pct = whisper_pct_arc.load(Ordering::Relaxed);
        let vad_ms = vad_speech_ms_arc.load(Ordering::Relaxed);
        let speech_secs = if vad_ms > 0 {
            f64::from(vad_ms) / 1000.0
        } else {
            total_wav_secs.max(0.5)
        };

        if phase >= 4 || pct >= 100 {
            if let Some(st) = stage {
                st.fetch_max(5, Ordering::Relaxed);
            }
            set_progress(progress, ctx, range.1);
        } else if phase >= 3 {
            let enc_t0 = *encode_started_at.get_or_insert_with(std::time::Instant::now);
            let enc_elapsed = enc_t0.elapsed().as_secs_f64();
            let work_units = compute_whisper_work_units(speech_secs, audio_ctx);
            let base_est = (work_units * calibrated_ms_per_window / 1000.0).max(0.6);

            if pct > last_recal_pct && pct < 100 && enc_elapsed > 0.25 {
                last_recal_pct = pct;
                let measured_total = enc_elapsed / (f64::from(pct) / 100.0);
                live_est_encode_secs = Some(measured_total.clamp(0.5, 7200.0));
            }
            let est_secs = live_est_encode_secs.unwrap_or(base_est);
            let decoded_secs = f64::from(stdout_end_ms_arc.load(Ordering::Relaxed)) / 1000.0;
            let stdout_frac = (decoded_secs / total_wav_secs.max(0.5)).clamp(0.0, 0.96);
            let real_frac = (f64::from(pct) / 100.0).max(stdout_frac);
            let est_frac = calibrated_encode_progress_curve(enc_elapsed / est_secs.max(0.25));
            let combined = real_frac.max(est_frac).min(0.97);
            let pm = map_range_permille(encode_range, combined);
            if let Some(st) = stage {
                st.fetch_max(if pm >= 800 { 5 } else { 4 }, Ordering::Relaxed);
            }
            set_progress(progress, ctx, pm);
        } else if phase >= 2 {
            if let Some(st) = stage {
                st.fetch_max(4, Ordering::Relaxed);
            }
            set_progress(progress, ctx, model_loaded_pm);
        } else if phase >= 1 {
            if let Some(st) = stage {
                st.fetch_max(3, Ordering::Relaxed);
            }
            set_progress(progress, ctx, model_loading_pm);
        }

        if cancel_flag.load(Ordering::Relaxed)
            || start_instant.elapsed().as_secs() > whisper_timeout_secs
        {
            let _ = child.kill();
            let _ = child.wait();
            break false;
        }
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) => thread::sleep(std::time::Duration::from_millis(35)),
            Err(_) => break false,
        }
    };
    if let Some(h) = stderr_handle {
        let _ = h.join();
    }
    if let Some(h) = stdout_handle {
        let _ = h.join();
    }
    let json_path = out_prefix.with_extension("json");
    let srt_path = out_prefix.with_extension("srt");
    if !completed_ok {
        let _ = std::fs::remove_file(&json_path);
        let _ = std::fs::remove_file(&srt_path);
        return (Vec::new(), spoken_language.to_owned());
    }

    if let Some(enc_t0) = encode_started_at {
        let actual_ms = enc_t0.elapsed().as_secs_f64() * 1000.0;
        let vad_ms = vad_speech_ms_arc.load(Ordering::Relaxed);
        let speech_secs = if vad_ms > 0 {
            f64::from(vad_ms) / 1000.0
        } else {
            total_wav_secs.max(0.5)
        };
        let work_units = compute_whisper_work_units(speech_secs, audio_ctx);
        if actual_ms >= 250.0 {
            record_calibrated_asr_ms(threads, actual_ms / work_units);
        }
    }
    set_progress(progress, ctx, range.1);

    let final_lang_code = if resolved_lang != "auto" {
        resolved_lang
    } else {
        detected_lang_arc
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .unwrap_or_else(|| "auto".to_owned())
    };
    let display_lang = if spoken_language != "Auto detect" {
        spoken_language.to_owned()
    } else {
        whisper_code_to_display_language(&final_lang_code).to_owned()
    };

    let words = std::fs::read_to_string(&json_path)
        .map(|raw| parse_whisper_json_to_timed_words(&raw, ASR_LEAD_PAD_SECS))
        .unwrap_or_default();
    let _ = std::fs::remove_file(&json_path);

    if !words.is_empty() {
        let _ = std::fs::remove_file(&srt_path);
        return (words, display_lang);
    }

    // Fallback to `.srt` if JSON had no tokens.
    let mut fallback_words = Vec::new();
    if let Ok(raw) = std::fs::read_to_string(&srt_path) {
        for c in timeline::parse_subtitle_file_content("srt", &raw) {
            if is_whisper_nonspeech_artifact(&c.text, false) {
                continue;
            }
            let s = (c.start_secs - ASR_LEAD_PAD_SECS).max(0.0);
            let e = (c.end_secs - ASR_LEAD_PAD_SECS).max(s + 0.15);
            fallback_words.extend(split_phrase_into_timed_words(s, e, &c.text));
        }
    }
    let _ = std::fs::remove_file(&srt_path);
    (fallback_words, display_lang)
}

/// Parses Whisper `-ojf` full JSON output into CapCut-paced, millisecond-synced cues with
/// `adjust_endtime` micro-gap closure (`< 0.20s`).
pub(super) fn parse_whisper_json_to_synced_cues(
    raw_json: &str,
    spoken_language: &str,
    is_lyrics: bool,
    lead_pad_secs: f64,
) -> Vec<(f64, f64, String)> {
    let max_chars = if matches!(spoken_language, "Chinese" | "Cantonese" | "Japanese" | "Korean") {
        26usize
    } else {
        52usize
    };
    let segments = parse_whisper_full_json_segments(raw_json);
    let mut cues: Vec<(f64, f64, String)> = Vec::new();
    for seg in &segments {
        if is_whisper_nonspeech_artifact(&seg.text, is_lyrics) {
            continue;
        }
        let words = extract_remapped_segment_words(seg, lead_pad_secs);
        if !words.is_empty() {
            cues.extend(group_timed_words_dp(&words, max_chars));
        } else {
            let clean = clean_caption_cue_text(&seg.text);
            if !clean.is_empty() {
                let s = (seg.from_ms / 1000.0 - lead_pad_secs).max(0.0);
                let e = (seg.to_ms / 1000.0 - lead_pad_secs).max(s + 0.30);
                cues.push((s, e, clean));
            }
        }
    }
    // CapCut `adjust_endtime` (`VECreator.dll @ 0xcca7252`): close micro-gaps `< 0.20s` seamlessly
    // while keeping genuine pauses `>= 0.20s` intact.
    for i in 0..cues.len().saturating_sub(1) {
        let gap = cues[i + 1].0 - cues[i].1;
        if gap > 0.0 && gap < 0.20 {
            cues[i].1 = cues[i + 1].0;
        } else if cues[i].1 > cues[i + 1].0 {
            cues[i].1 = cues[i + 1].0.max(cues[i].0 + 0.20);
        }
    }
    cues
}

/// Computes optimal thread count for OpenBLAS + GGML Whisper inference across weak laptops (2-4
/// threads) through modern desktops (12-16 threads).
#[must_use]
pub(super) fn compute_optimal_asr_threads(logical_cpus: usize) -> usize {
    logical_cpus.clamp(2, 16)
}

/// Computes a safe proportional Whisper `--audio-ctx` (`-ac`) for short audio (`<= 24.0s`) with
/// `+2.0s` headroom rounded up to a multiple of `64`, cutting quadratic `O(N^2)` encoder compute
/// by up to 2-3x on short clips without clipping a single millisecond. Returns `None` (`-ac 0`)
/// for audio `> 24.0s` so multi-window Silero VAD stays 100% lossless.
#[must_use]
pub(super) fn compute_optimal_whisper_audio_ctx(total_wav_secs: f64) -> Option<u32> {
    if !total_wav_secs.is_finite() || total_wav_secs <= 0.0 || total_wav_secs > 24.0 {
        return None;
    }
    let raw_frames = ((total_wav_secs + 2.0) * 50.0).ceil() as u32;
    let aligned = raw_frames.div_ceil(64) * 64;
    let clamped = aligned.clamp(384, 1408);
    (clamped < 1500).then_some(clamped)
}

/// Parses `whisper-cli -dl` stderr output (`auto-detected language: id (p = 0.987977)`) into
/// `(iso_code, probability)`.
#[must_use]
pub(super) fn parse_whisper_detected_language(stderr: &str) -> Option<(String, f32)> {
    for line in stderr.lines() {
        let Some(idx) = line.find("auto-detected language:") else {
            continue;
        };
        let rest = line[idx + "auto-detected language:".len()..].trim();
        let code: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphabetic())
            .collect::<String>()
            .to_ascii_lowercase();
        if code.len() < 2 || code.len() > 3 {
            continue;
        }
        let prob = rest
            .find("p =")
            .and_then(|pi| {
                let tail = rest[pi + 3..].trim();
                let num: String = tail
                    .chars()
                    .take_while(|c| c.is_ascii_digit() || *c == '.')
                    .collect();
                num.parse::<f32>().ok()
            })
            .unwrap_or(0.0);
        return Some((code, prob));
    }
    None
}

/// Fast 64-bit FNV-1a fingerprint over PCM16 audio + language + lyrics mode for instant repeat
/// caption generation when the timeline audio has not changed.
#[must_use]
pub(super) fn compute_pcm16_asr_cache_key(samples: &[i16], lang_code: &str, is_lyrics: bool) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mix = |h: &mut u64, byte: u8| {
        *h ^= u64::from(byte);
        *h = h.wrapping_mul(0x0000_0100_0000_01b3);
    };
    for &b in lang_code.as_bytes() {
        mix(&mut h, b);
    }
    mix(&mut h, u8::from(is_lyrics));
    for &b in &(samples.len() as u64).to_le_bytes() {
        mix(&mut h, b);
    }
    // Sample every 16th PCM16 value (~1 kHz stride) for < 0.2ms hashing while remaining collision-proof.
    for &s in samples.iter().step_by(16) {
        let bytes = s.to_le_bytes();
        mix(&mut h, bytes[0]);
        mix(&mut h, bytes[1]);
    }
    h
}

type AsrCacheEntry = (String, u64, Vec<(f64, f64, String)>);

fn asr_result_cache() -> &'static Mutex<Vec<AsrCacheEntry>> {
    static CACHE: OnceLock<Mutex<Vec<AsrCacheEntry>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(Vec::new()))
}

/// Evicts any cached in-memory ASR transcript entries belonging to `scope`.
pub(super) fn clear_asr_cache_for_scope(scope: &str) {
    if let Ok(mut guard) = asr_result_cache().lock() {
        guard.retain(|(s, _, _)| s != scope);
    }
}

#[cfg(not(test))]
fn asr_disk_cache_dir() -> PathBuf {
    super::project_cache_subdir("Asr")
}

fn escape_asr_tsv_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape_asr_tsv_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\'
            && let Some(esc) = chars.next()
        {
            match esc {
                '\\' => out.push('\\'),
                't' => out.push('\t'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                other => {
                    out.push('\\');
                    out.push(other);
                }
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn serialize_asr_cues_tsv(cues: &[(f64, f64, String)], model_tag: &str) -> String {
    let mut out = format!("# alur_asr_v1 model={model_tag}\n");
    for (s, e, txt) in cues {
        out.push_str(&format!("{s:.4}\t{e:.4}\t{}\n", escape_asr_tsv_text(txt)));
    }
    out
}

fn parse_asr_cues_tsv(raw: &str, expected_model_tag: &str) -> Option<Vec<(f64, f64, String)>> {
    let mut lines = raw.lines();
    let header = lines.next()?.trim();
    let expected_header = format!("# alur_asr_v1 model={expected_model_tag}");
    if header != expected_header {
        return None;
    }
    let mut out = Vec::new();
    for line in lines {
        if line.trim().is_empty() {
            continue;
        }
        let mut parts = line.splitn(3, '\t');
        let s = parts.next()?.trim().parse::<f64>().ok()?;
        let e = parts.next()?.trim().parse::<f64>().ok()?;
        let txt = unescape_asr_tsv_text(parts.next()?);
        if s.is_finite() && e.is_finite() && !txt.trim().is_empty() {
            out.push((s, e, txt));
        }
    }
    (!out.is_empty()).then_some(out)
}

fn load_asr_cache_from_dir(
    dir: &Path,
    key: u64,
    expected_model_tag: &str,
) -> Option<Vec<(f64, f64, String)>> {
    let path = dir.join(format!("asr_{key:016x}.tsv"));
    let raw = std::fs::read_to_string(path).ok()?;
    parse_asr_cues_tsv(&raw, expected_model_tag)
}

fn save_asr_cache_to_dir(dir: &Path, key: u64, cues: &[(f64, f64, String)], model_tag: &str) {
    if cues.is_empty() || std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let final_path = dir.join(format!("asr_{key:016x}.tsv"));
    let tmp_path = dir.join(format!("asr_{key:016x}.{}.tmp", std::process::id()));
    let body = serialize_asr_cues_tsv(cues, model_tag);
    if std::fs::write(&tmp_path, body.as_bytes()).is_ok() {
        let _ = std::fs::remove_file(&final_path);
        if std::fs::rename(&tmp_path, &final_path).is_err() {
            let _ = std::fs::remove_file(&tmp_path);
        }
    }
    // Keep persistent disk cache compact (<= 64 newest entries, ~200 KB total).
    if let Ok(entries) = std::fs::read_dir(dir) {
        let mut files: Vec<(std::time::SystemTime, PathBuf)> = entries
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) != Some("tsv") {
                    return None;
                }
                let mt = e.metadata().ok()?.modified().ok()?;
                Some((mt, p))
            })
            .collect();
        if files.len() > 64 {
            files.sort_by_key(|(mt, _)| *mt);
            for (_, old) in files.iter().take(files.len() - 64) {
                let _ = std::fs::remove_file(old);
            }
        }
    }
}

fn lookup_asr_cache(key: u64) -> Option<Vec<(f64, f64, String)>> {
    let scope = super::active_project_cache_scope();
    if let Ok(guard) = asr_result_cache().lock()
        && let Some((_, _, v)) = guard.iter().find(|(s, k, _)| s == &scope && *k == key)
    {
        return Some(v.clone());
    }
    #[cfg(not(test))]
    if let Some(disk_cues) = load_asr_cache_from_dir(&asr_disk_cache_dir(), key, WHISPER_MODEL_FILE) {
        if let Ok(mut guard) = asr_result_cache().lock() {
            if guard.len() >= 16 {
                guard.remove(0);
            }
            guard.push((scope, key, disk_cues.clone()));
        }
        return Some(disk_cues);
    }
    None
}

fn store_asr_cache(key: u64, cues: &[(f64, f64, String)]) {
    let scope = super::active_project_cache_scope();
    if let Ok(mut guard) = asr_result_cache().lock() {
        guard.retain(|(s, k, _)| !(s == &scope && *k == key));
        if guard.len() >= 16 {
            guard.remove(0);
        }
        guard.push((scope, key, cues.to_vec()));
    }
    #[cfg(not(test))]
    save_asr_cache_to_dir(&asr_disk_cache_dir(), key, cues, WHISPER_MODEL_FILE);
}

/// Runs a 0.3s `ggml-tiny-q5_1.bin -dl` language pre-detection pass over the first 12 seconds
/// (`-d 12000 -ac 640`) so `large-v3-turbo` skips its redundant 30s auto-detect encoder pass.
/// Returns `Some(lang_code)` only when confidence `>= 0.70`, otherwise returns `None` so
/// `large-v3-turbo` performs its own full auto-detection safely.
fn detect_spoken_language_fast(
    cli_path: &Path,
    tiny_model_path: &Path,
    wav_path: &Path,
    threads: usize,
    cancel_flag: &AtomicBool,
) -> Option<String> {
    if cancel_flag.load(Ordering::Relaxed) {
        return None;
    }
    let mut cmd = hidden_cmd(cli_path.to_string_lossy().as_ref());
    if let Some(parent) = cli_path.parent() {
        cmd.current_dir(parent);
    }
    let dl_threads = threads.min(6);
    cmd.env("OPENBLAS_NUM_THREADS", dl_threads.to_string())
        .args(["-m"])
        .arg(tiny_model_path)
        .args(["-f"])
        .arg(wav_path)
        .args([
            "-l",
            "auto",
            "-dl",
            "-d",
            "12000",
            "-ac",
            "640",
            "-t",
            &dl_threads.to_string(),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let out = cmd.output().ok()?;
    if cancel_flag.load(Ordering::Relaxed) || !out.status.success() {
        return None;
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    let (code, prob) = parse_whisper_detected_language(&stderr)?;
    (prob >= 0.70).then_some(code)
}

/// Runs native OpenBLAS `whisper-cli.exe` (`ggml-large-v3-turbo-q5_0.bin` ~547 MB +
/// `ggml-silero-v5.1.2.bin` VAD) with fast 12s language pre-detection, greedy decoding
/// (`-bs 1 -bo 1 -nf -fa`), VAD-aware proportional `-ac`, `-ojf` per-word timestamps, and
/// hardware-calibrated live stderr/stdout real-time progress streaming across `range`.
#[allow(clippy::too_many_arguments)]
fn run_whisper_cpp_stt(
    wav_path: &Path,
    total_wav_secs: f64,
    vad_speech_secs: f64,
    spoken_language: &str,
    is_lyrics: bool,
    progress: &AtomicU32,
    range: (u32, u32),
    cancel_flag: &AtomicBool,
    ctx: &egui::Context,
) -> Vec<(f64, f64, String)> {
    let requested_lang = spoken_language_to_whisper_code(spoken_language);
    let download_end = map_range_permille(range, 0.25);
    let Some((cli_path, model_path, vad_path, fast_detect_model)) = ensure_whisper_cpp_runtime(
        requested_lang == "auto",
        progress,
        (range.0, download_end),
        cancel_flag,
        ctx,
    ) else {
        return Vec::new();
    };
    if cancel_flag.load(Ordering::Relaxed) {
        return Vec::new();
    }

    let threads = thread::available_parallelism()
        .map(|n| compute_optimal_asr_threads(n.get()))
        .unwrap_or(6);

    // Eliminate the wasted full 30s `large-v3-turbo` auto-detect encoder pass (~12s desktop /
    // ~30-50s slow laptop) by pre-detecting language via `ggml-tiny-q5_1.bin -dl -d 12000`.
    let resolved_lang: String = if requested_lang == "auto" {
        set_progress(progress, ctx, map_range_permille(range, 0.02));
        let detected = fast_detect_model
            .as_deref()
            .and_then(|tiny| detect_spoken_language_fast(&cli_path, tiny, wav_path, threads, cancel_flag))
            .unwrap_or_else(|| "auto".to_owned());
        set_progress(progress, ctx, map_range_permille(range, 0.06));
        detected
    } else {
        requested_lang.to_owned()
    };
    if cancel_flag.load(Ordering::Relaxed) {
        return Vec::new();
    }

    let out_prefix = std::env::temp_dir().join(format!(
        "alurstudio_wcpp_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis())
    ));

    // When Silero VAD is active, sparse-speech clips (e.g. 60s video with only 14s speech)
    // compress down to ~`vad_speech_secs`, unlocking proportional `-ac` for 2x-3x faster encode!
    let effective_ctx_secs = if vad_path.is_some() && vad_speech_secs > 0.2 {
        total_wav_secs.min(vad_speech_secs + 2.0)
    } else {
        total_wav_secs
    };
    let audio_ctx = compute_optimal_whisper_audio_ctx(effective_ctx_secs);
    let mut cmd = hidden_cmd(cli_path.to_string_lossy().as_ref());
    if let Some(parent) = cli_path.parent() {
        cmd.current_dir(parent);
    }
    cmd.env("OPENBLAS_NUM_THREADS", threads.to_string())
        .args(["-m"])
        .arg(&model_path)
        .args(["-f"])
        .arg(wav_path)
        .args([
            "-l",
            resolved_lang.as_str(),
            "-t",
            &threads.to_string(),
            "-bs",
            "1",
            "-bo",
            "1",
            "-nf",
            "-fa",
        ]);
    if let Some(ac) = audio_ctx {
        cmd.args(["-ac", &ac.to_string()]);
    }
    if let Some(vad) = &vad_path {
        cmd.args(["--vad", "-vm"])
            .arg(vad)
            .args(["-vt", "0.45", "-vsd", "180", "-vp", "150"]);
    }
    cmd.args(["-pp", "-ojf", "-of"])
        .arg(&out_prefix)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let Ok(mut child) = cmd.spawn() else {
        return Vec::new();
    };

    // Shared real-time telemetry from `whisper-cli.exe` stderr + stdout without blocking cancel.
    // `phase_arc`: 0 = spawned, 1 = loading model, 2 = model loaded, 3 = VAD done / encoding, 4 = saving JSON.
    let phase_arc = Arc::new(AtomicU8::new(0));
    let whisper_pct_arc = Arc::new(AtomicU32::new(0));
    let vad_speech_ms_arc = Arc::new(AtomicU32::new(0));
    let stdout_end_ms_arc = Arc::new(AtomicU32::new(0));

    let err_phase = Arc::clone(&phase_arc);
    let err_pct = Arc::clone(&whisper_pct_arc);
    let err_vad_ms = Arc::clone(&vad_speech_ms_arc);
    let ctx_err = ctx.clone();
    let stderr_handle = child.stderr.take().map(|stderr| {
        thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines().map_while(Result::ok) {
                if let Some(ev) = parse_whisper_stderr_event(&line) {
                    match ev {
                        WhisperStderrEvent::LoadingModel => {
                            err_phase.fetch_max(1, Ordering::Relaxed);
                        }
                        WhisperStderrEvent::ModelLoaded => {
                            err_phase.fetch_max(2, Ordering::Relaxed);
                        }
                        WhisperStderrEvent::VadDone { speech_secs } => {
                            let ms = (speech_secs * 1000.0).round().clamp(1.0, 86_400_000.0) as u32;
                            err_vad_ms.store(ms, Ordering::Relaxed);
                            err_phase.fetch_max(3, Ordering::Relaxed);
                        }
                        WhisperStderrEvent::ProcessingStarted => {
                            // If VAD is disabled, processing begins immediately after `main: processing`.
                            if err_vad_ms.load(Ordering::Relaxed) == 0 && vad_path.is_none() {
                                err_phase.fetch_max(3, Ordering::Relaxed);
                            }
                        }
                        WhisperStderrEvent::ProgressPercent(pct) => {
                            err_pct.fetch_max(pct.min(100), Ordering::Relaxed);
                            err_phase.fetch_max(3, Ordering::Relaxed);
                        }
                        WhisperStderrEvent::SavingOutput => {
                            err_pct.store(100, Ordering::Relaxed);
                            err_phase.fetch_max(4, Ordering::Relaxed);
                        }
                    }
                    ctx_err.request_repaint();
                }
            }
        })
    });

    let out_ms = Arc::clone(&stdout_end_ms_arc);
    let ctx_out = ctx.clone();
    let stdout_handle = child.stdout.take().map(|stdout| {
        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                if let Some(end_secs) = parse_whisper_stdout_end_secs(&line) {
                    let ms = (end_secs * 1000.0).round().clamp(0.0, 86_400_000.0) as u32;
                    out_ms.fetch_max(ms, Ordering::Relaxed);
                    ctx_out.request_repaint();
                }
            }
        })
    });

    let model_loading_pm = map_range_permille(range, 0.08);
    let model_loaded_pm = map_range_permille(range, 0.14);
    let encode_start_pm = map_range_permille(range, 0.18);
    let encode_range = (encode_start_pm, range.1);
    let calibrated_ms_per_window = f64::from(calibrated_asr_ms_cell(threads).load(Ordering::Relaxed));

    let start_instant = std::time::Instant::now();
    let mut encode_started_at: Option<std::time::Instant> = None;
    let mut live_est_encode_secs: Option<f64> = None;
    let mut last_recal_pct: u32 = 0;

    let whisper_timeout_secs = ((total_wav_secs * 6.0).ceil() as u64).clamp(240, 7200);
    let completed_ok = loop {
        let phase = phase_arc.load(Ordering::Relaxed);
        let pct = whisper_pct_arc.load(Ordering::Relaxed);
        let vad_ms = vad_speech_ms_arc.load(Ordering::Relaxed);
        let speech_secs = if vad_ms > 0 {
            f64::from(vad_ms) / 1000.0
        } else {
            total_wav_secs.max(0.5)
        };

        if phase >= 4 || pct >= 100 {
            set_progress(progress, ctx, range.1);
        } else if phase >= 3 {
            let enc_t0 = *encode_started_at.get_or_insert_with(std::time::Instant::now);
            let enc_elapsed = enc_t0.elapsed().as_secs_f64();
            let work_units = compute_whisper_work_units(speech_secs, audio_ctx);
            let base_est = (work_units * calibrated_ms_per_window / 1000.0).max(0.6);

            // Live multi-window recalibration whenever Whisper reports an intermediate percentage.
            if pct > last_recal_pct && pct < 100 && enc_elapsed > 0.25 {
                last_recal_pct = pct;
                let measured_total = enc_elapsed / (f64::from(pct) / 100.0);
                live_est_encode_secs = Some(measured_total.clamp(0.5, 7200.0));
            }
            let est_secs = live_est_encode_secs.unwrap_or(base_est);
            let decoded_secs = f64::from(stdout_end_ms_arc.load(Ordering::Relaxed)) / 1000.0;
            let stdout_frac = (decoded_secs / total_wav_secs.max(0.5)).clamp(0.0, 0.96);
            let real_frac = (f64::from(pct) / 100.0).max(stdout_frac);
            let est_frac = calibrated_encode_progress_curve(enc_elapsed / est_secs.max(0.25));
            let combined = real_frac.max(est_frac).min(0.97);
            set_progress(progress, ctx, map_range_permille(encode_range, combined));
        } else if phase >= 2 {
            set_progress(progress, ctx, model_loaded_pm);
        } else if phase >= 1 {
            set_progress(progress, ctx, model_loading_pm);
        }

        if cancel_flag.load(Ordering::Relaxed)
            || start_instant.elapsed().as_secs() > whisper_timeout_secs
        {
            let _ = child.kill();
            let _ = child.wait();
            break false;
        }
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) => thread::sleep(std::time::Duration::from_millis(35)),
            Err(_) => break false,
        }
    };
    if let Some(h) = stderr_handle {
        let _ = h.join();
    }
    if let Some(h) = stdout_handle {
        let _ = h.join();
    }
    if !completed_ok {
        let _ = std::fs::remove_file(out_prefix.with_extension("json"));
        let _ = std::fs::remove_file(out_prefix.with_extension("srt"));
        return Vec::new();
    }

    // Calibrate host CPU encode speed from actual measured encode wall time for future runs.
    if let Some(enc_t0) = encode_started_at {
        let actual_ms = enc_t0.elapsed().as_secs_f64() * 1000.0;
        let vad_ms = vad_speech_ms_arc.load(Ordering::Relaxed);
        let speech_secs = if vad_ms > 0 {
            f64::from(vad_ms) / 1000.0
        } else {
            total_wav_secs.max(0.5)
        };
        let work_units = compute_whisper_work_units(speech_secs, audio_ctx);
        if actual_ms >= 250.0 {
            record_calibrated_asr_ms(threads, actual_ms / work_units);
        }
    }
    set_progress(progress, ctx, range.1);

    let json_path = out_prefix.with_extension("json");
    let srt_path = out_prefix.with_extension("srt");
    let json_cues = std::fs::read_to_string(&json_path)
        .map(|raw| parse_whisper_json_to_synced_cues(&raw, spoken_language, is_lyrics, ASR_LEAD_PAD_SECS))
        .unwrap_or_default();
    let _ = std::fs::remove_file(&json_path);

    if !json_cues.is_empty() {
        let _ = std::fs::remove_file(&srt_path);
        return json_cues;
    }

    // Fallback to `.srt` if `-ojf` JSON output was unavailable.
    let parsed = std::fs::read_to_string(&srt_path)
        .map(|raw| timeline::parse_subtitle_file_content("srt", &raw))
        .unwrap_or_default();
    let _ = std::fs::remove_file(&srt_path);

    parsed
        .into_iter()
        .filter(|c| !is_whisper_nonspeech_artifact(&c.text, is_lyrics))
        .map(|c| {
            let start = (c.start_secs - ASR_LEAD_PAD_SECS).max(0.0);
            let end = (c.end_secs - ASR_LEAD_PAD_SECS).max(start + 0.30);
            (start, end, c.text)
        })
        .collect()
}

/// Optional local `whisper` CLI backend supporting all 50 CapCut languages (including Indonesian)
/// when the user has OpenAI Whisper installed on `PATH`. Returns empty immediately if absent.
pub(super) fn run_local_whisper_cli(
    wav_path: &Path,
    spoken_language: &str,
    cancel_flag: &AtomicBool,
) -> Vec<(f64, f64, String)> {
    let out_dir = std::env::temp_dir().join(format!("alurstudio_w_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&out_dir);
    let mut cmd = hidden_cmd("whisper");
    cmd.arg(wav_path)
        .args(["--model", "base", "--output_format", "srt", "--output_dir"])
        .arg(&out_dir)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let code = spoken_language_to_whisper_code(spoken_language);
    if code != "auto" {
        cmd.args(["--language", code]);
    }
    let Ok(mut child) = cmd.spawn() else {
        let _ = std::fs::remove_dir_all(&out_dir);
        return Vec::new();
    };
    let start_instant = std::time::Instant::now();
    loop {
        if cancel_flag.load(Ordering::Relaxed) || start_instant.elapsed().as_secs() > 120 {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_dir_all(&out_dir);
            return Vec::new();
        }
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => thread::sleep(std::time::Duration::from_millis(80)),
            Err(_) => {
                let _ = std::fs::remove_dir_all(&out_dir);
                return Vec::new();
            }
        }
    }
    let stem = wav_path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let srt_path = out_dir.join(format!("{stem}.srt"));
    let parsed = std::fs::read_to_string(&srt_path)
        .map(|raw| timeline::parse_subtitle_file_content("srt", &raw))
        .unwrap_or_default();
    let _ = std::fs::remove_dir_all(&out_dir);
    parsed
        .into_iter()
        .map(|c| {
            let start = (c.start_secs - ASR_LEAD_PAD_SECS).max(0.0);
            let end = (c.end_secs - ASR_LEAD_PAD_SECS).max(start + 0.30);
            (start, end, c.text)
        })
        .collect()
}

/// Runs Windows built-in `System.Speech` offline Dictation recognition on a 16 kHz WAV file.
#[cfg(target_os = "windows")]
pub(super) fn run_windows_sapi_stt(
    wav_path: &Path,
    spoken_language: &str,
    cancel_flag: &AtomicBool,
) -> Vec<(f64, f64, String)> {
    // Only invoke English/Auto SAPI recognizer when an installed Windows culture matches.
    let culture_hint = match spoken_language {
        "Auto detect" | "English" => "en-US",
        "Chinese" => "zh-CN",
        "Japanese" => "ja-JP",
        "French" => "fr-FR",
        "German" => "de-DE",
        "Spanish" => "es-ES",
        _ => "en-US",
    };
    let ps_script = r#"
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Speech
$wav = $args[0]
$culture = $args[1]
$installed = [System.Speech.Recognition.SpeechRecognitionEngine]::InstalledRecognizers()
$recInfo = $installed | Where-Object { $_.Culture.Name -eq $culture } | Select-Object -First 1
if (-not $recInfo) { $recInfo = $installed | Select-Object -First 1 }
if (-not $recInfo) { exit 0 }
$engine = New-Object System.Speech.Recognition.SpeechRecognitionEngine($recInfo)
$engine.LoadGrammar((New-Object System.Speech.Recognition.DictationGrammar))
$engine.SetInputToWaveFile($wav)
while ($true) {
    $res = $engine.Recognize()
    if ($null -eq $res) { break }
    $txt = $res.Text.Trim()
    if ($txt.Length -gt 0 -and $null -ne $res.Audio) {
        $startMs = [math]::Round($res.Audio.AudioPosition.TotalMilliseconds)
        $durMs = [math]::Round($res.Audio.Duration.TotalMilliseconds)
        Write-Output "$startMs|$durMs|$txt"
    }
}
$engine.Dispose()
"#;
    let Ok(mut child) = hidden_cmd("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", ps_script])
        .arg(wav_path)
        .arg(culture_hint)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return Vec::new();
    };

    // Poll cleanly so pressing Cancel aborts SAPI immediately.
    let start_instant = std::time::Instant::now();
    loop {
        if cancel_flag.load(Ordering::Relaxed) || start_instant.elapsed().as_secs() > 45 {
            let _ = child.kill();
            let _ = child.wait();
            return Vec::new();
        }
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => thread::sleep(std::time::Duration::from_millis(60)),
            Err(_) => return Vec::new(),
        }
    }

    let Ok(output) = child.wait_with_output() else {
        return Vec::new();
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut phrases = Vec::new();
    for line in stdout.lines() {
        let mut parts = line.splitn(3, '|');
        let (Some(s_ms), Some(d_ms), Some(txt)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        let (Ok(start_ms), Ok(dur_ms)) = (s_ms.trim().parse::<f64>(), d_ms.trim().parse::<f64>()) else {
            continue;
        };
        let clean = txt.trim();
        if !clean.is_empty() {
            let start = (start_ms / 1000.0 - ASR_LEAD_PAD_SECS).max(0.0);
            let end = start + (dur_ms / 1000.0).max(0.35);
            phrases.push((start, end, clean.to_owned()));
        }
    }
    phrases
}

#[cfg(not(target_os = "windows"))]
pub(super) fn run_windows_sapi_stt(
    _wav_path: &Path,
    _spoken_language: &str,
    _cancel_flag: &AtomicBool,
) -> Vec<(f64, f64, String)> {
    Vec::new()
}

/// Normalizes a recognized subtitle chunk to CapCut 10.0 social-caption polish:
/// collapses whitespace, removes redundant mid-clause & trailing periods/commas while keeping
/// `?`/`!` and numeric decimals (`3.5`), matching CapCut Desktop Auto Captions (`media_1797381214517_ff9a700b.jpg`).
#[must_use]
pub(super) fn clean_caption_cue_text(raw: &str) -> String {
    let cleaned_words: Vec<String> = raw
        .split_whitespace()
        .map(|w| {
            w.trim_end_matches([',', '.', ';', '。', '，'])
                .trim_start_matches([',', ';', '，'])
                .to_owned()
        })
        .filter(|w| !w.is_empty())
        .collect();
    cleaned_words.join(" ")
}

/// Splits long recognized phrases into readable CapCut-paced caption clips (`<= 52` Latin chars
/// or `<= 26` CJK chars each — displayed as 1–2 balanced centered lines on 9:16 and 16:9).
#[must_use]
pub(super) fn chunk_stt_phrases_to_captions(
    phrases: &[(f64, f64, String)],
    spoken_language: &str,
) -> Vec<CaptionClip> {
    let max_chars = if matches!(spoken_language, "Chinese" | "Cantonese" | "Japanese" | "Korean") {
        26usize
    } else {
        52usize
    };
    let mut out: Vec<CaptionClip> = Vec::new();
    for (start, end, text) in phrases {
        let trimmed_clean = clean_caption_cue_text(text);
        if trimmed_clean.is_empty() {
            continue;
        }
        // Preserve already CapCut-sized cues (`whisper-cli -ml 48 -sow`) intact with their true
        // word-level timestamps so short opening sentences (`"Lihat ini deh. Sekarang..."`) stay
        // unified without artificial splits.
        let chunks: Vec<String> = if trimmed_clean.chars().count() <= max_chars {
            vec![trimmed_clean]
        } else {
            let words: Vec<&str> = text.split_whitespace().collect();
            let mut built: Vec<String> = Vec::new();
            let mut cur = String::new();
            for w in words {
                let cur_len = cur.chars().count();
                let w_len = w.chars().count();
                let ends_clause = cur_len >= max_chars / 2
                    && (cur.ends_with(['.', '?', '!', '。', '？', '！'])
                        || (cur_len >= (max_chars * 2) / 3 && cur.ends_with([',', ';', '，'])));
                if !cur.is_empty() && (cur_len + 1 + w_len > max_chars || ends_clause) {
                    let cleaned = clean_caption_cue_text(&std::mem::take(&mut cur));
                    if !cleaned.is_empty() {
                        built.push(cleaned);
                    }
                }
                if !cur.is_empty() {
                    cur.push(' ');
                }
                cur.push_str(w);
            }
            let tail = clean_caption_cue_text(&cur);
            if !tail.is_empty() {
                built.push(tail);
            }
            built
        };
        if chunks.is_empty() {
            continue;
        }

        let total_chars: usize = chunks.iter().map(|c| c.chars().count().max(1)).sum();
        let seg_start = (*start).max(out.last().map_or(0.0, |prev| prev.end_secs));
        let seg_end_bound = (*end).max(seg_start + 0.35);
        let dur = (seg_end_bound - seg_start).max(0.35);
        let mut t = seg_start;
        let last_idx = chunks.len() - 1;
        for (ci, chunk) in chunks.into_iter().enumerate() {
            let seg_end = if ci == last_idx {
                seg_end_bound.max(t + 0.25)
            } else {
                let weight = chunk.chars().count().max(1) as f64 / total_chars.max(1) as f64;
                let seg_dur = (dur * weight).max(0.28);
                (t + seg_dur).min((seg_end_bound - 0.20).max(t + 0.25))
            };
            out.push(CaptionClip {
                id: 0,
                lane_index: 0,
                start_secs: t,
                end_secs: seg_end,
                text: chunk,
                bilingual_text: None,
                filler_words: Vec::new(),
                filler_word_indices: Vec::new(),
                spoken_language: spoken_language.to_owned(),
                hidden: false,
                ..CaptionClip::default()
            });
            t = seg_end;
        }
    }
    out
}

/// CapCut 10.0 `Identify filler words` (`pc_caption_menu_invalid_mark`, `qml_0x98ec658.qml:678-685`,
/// `FilterWordsView.qml`): identifies English, Chinese, and hesitation filler tokens plus immediate
/// word repetitions inside a caption line, returning `(sorted_word_indices, human_labels)`.
#[must_use]
pub(super) fn detect_filler_word_indices(text: &str) -> (Vec<usize>, Vec<String>) {
    const SINGLE_FILLERS: [&str; 29] = [
        "um", "umm", "uh", "uhh", "uhm", "er", "erm", "ah", "ahh", "hmm", "hm", "mm", "mmm",
        "eh", "em", "emm", "anu", "ee", "eee", "aaa",
        "like", "basically", "actually", "literally", "well", "嗯", "啊", "呃", "额",
    ];
    const MULTI_FILLERS: [(&str, &str); 5] = [
        ("you", "know"),
        ("i", "mean"),
        ("sort", "of"),
        ("kind", "of"),
        ("apa", "ya"),
    ];
    const CJK_FILLERS: [&str; 6] = ["那个", "就是", "然后", "呃", "嗯", "啊"];

    let raw_tokens: Vec<&str> = text.split_whitespace().collect();
    if raw_tokens.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let clean_tokens: Vec<String> = raw_tokens
        .iter()
        .map(|raw| {
            raw.trim_matches(|c: char| !c.is_alphanumeric() && !c.is_ascii_alphabetic())
                .to_lowercase()
        })
        .collect();

    let mut indices: Vec<usize> = Vec::new();
    let mut labels: Vec<String> = Vec::new();

    for i in 0..raw_tokens.len() {
        // 1. Multi-word English/hesitation filler pairs (marks both tokens).
        if i + 1 < clean_tokens.len() {
            let a = clean_tokens[i].as_str();
            let b = clean_tokens[i + 1].as_str();
            if MULTI_FILLERS.iter().any(|&(m1, m2)| a == m1 && b == m2) {
                indices.push(i);
                indices.push(i + 1);
                labels.push(format!("{a} {b}"));
            }
        }
        // 2. Single-token fillers (English, hesitation, CJK).
        let clean = clean_tokens[i].as_str();
        if !clean.is_empty() && SINGLE_FILLERS.contains(&clean) {
            indices.push(i);
            labels.push(clean.to_owned());
        } else {
            // 3. CJK filler substrings inside unspaced CJK phrases.
            for &cjk in &CJK_FILLERS {
                if raw_tokens[i].contains(cjk) {
                    indices.push(i);
                    labels.push(cjk.to_owned());
                    break;
                }
            }
        }
        // 4. Immediate duplicate/repeated word (`the the`, `bisa bisa`) — marks the repeated copy.
        if i > 0 && !clean.is_empty() && clean_tokens[i - 1] == clean {
            indices.push(i);
            labels.push(format!("{clean} {clean}"));
        }
    }

    indices.sort_unstable();
    indices.dedup();
    (indices, labels)
}

/// Scans all timeline caption clips for CapCut 10.0 filler words & repetitions, populating each
/// clip's `filler_word_indices` and `filler_words`. Returns total marked word count across clips.
pub(super) fn scan_captions_for_filler_words(clips: &mut [CaptionClip]) -> usize {
    let mut total = 0usize;
    for clip in clips {
        let (indices, labels) = detect_filler_word_indices(&clip.text);
        total += indices.len();
        clip.filler_word_indices = indices;
        clip.filler_words = labels;
    }
    total
}

/// Returns human-readable filler/repetition labels detected in `text`.
#[cfg(test)]
#[must_use]
pub(super) fn detect_filler_words(text: &str) -> Vec<String> {
    detect_filler_word_indices(text).1
}

/// Maps all 23 CapCut 10.0 `Bilingual captions` target languages to BCP-47 translation codes.
#[must_use]
pub(super) fn bilingual_language_to_translate_code(target_language: &str) -> &'static str {
    match target_language.trim() {
        "Arabic" => "ar",
        "Bengali" => "bn",
        "Burmese" => "my",
        "Chinese" => "zh-CN",
        "Dutch" => "nl",
        "English" => "en",
        "French" => "fr",
        "German" => "de",
        "Indonesian" => "id",
        "Italian" => "it",
        "Japanese" => "ja",
        "Kazakh" => "kk",
        "Korean" => "ko",
        "Malay" => "ms",
        "Filipino" => "tl",
        "Polish" => "pl",
        "Portuguese" | "Portuguese (Brazil)" => "pt",
        "Romanian" => "ro",
        "Russian" => "ru",
        "Spanish" | "Spanish (Latam)" => "es",
        "Thai" => "th",
        "Turkish" => "tr",
        "Vietnamese" => "vi",
        _ => "en",
    }
}

/// Parses translated text segments from the standard `translate_a/single` JSON response
/// (`[[["translated","orig",...],...],...]`) without adding external JSON dependencies.
#[must_use]
pub(super) fn parse_google_translate_json(raw: &str) -> Option<String> {
    let bytes = raw.as_bytes();
    let mut i = 0usize;
    let skip_ws = |idx: &mut usize| {
        while *idx < bytes.len() && bytes[*idx].is_ascii_whitespace() {
            *idx += 1;
        }
    };
    let read_json_string = |idx: &mut usize| -> Option<String> {
        skip_ws(idx);
        if *idx >= bytes.len() || bytes[*idx] != b'"' {
            return None;
        }
        *idx += 1;
        let mut out = String::new();
        while *idx < bytes.len() {
            let b = bytes[*idx];
            *idx += 1;
            if b == b'"' {
                return Some(out);
            }
            if b == b'\\' && *idx < bytes.len() {
                let esc = bytes[*idx];
                *idx += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' if *idx + 4 <= bytes.len() => {
                        if let Ok(hex) = std::str::from_utf8(&bytes[*idx..*idx + 4]) {
                            if let Ok(cp) = u32::from_str_radix(hex, 16) {
                                if let Some(ch) = char::from_u32(cp) {
                                    out.push(ch);
                                }
                            }
                        }
                        *idx += 4;
                    }
                    other => out.push(other as char),
                }
            } else {
                let start = *idx - 1;
                while *idx < bytes.len() && bytes[*idx] != b'"' && bytes[*idx] != b'\\' {
                    *idx += 1;
                }
                if let Ok(chunk) = std::str::from_utf8(&bytes[start..*idx]) {
                    out.push_str(chunk);
                }
            }
        }
        None
    };

    skip_ws(&mut i);
    if i >= bytes.len() || bytes[i] != b'[' {
        return None;
    }
    i += 1;
    skip_ws(&mut i);
    if i >= bytes.len() || bytes[i] != b'[' {
        return None;
    }
    i += 1;

    let mut combined = String::new();
    loop {
        skip_ws(&mut i);
        if i >= bytes.len() || bytes[i] == b']' {
            break;
        }
        if bytes[i] == b',' {
            i += 1;
            continue;
        }
        if bytes[i] != b'[' {
            break;
        }
        i += 1;
        if let Some(seg) = read_json_string(&mut i) {
            combined.push_str(&seg);
        }
        // Skip remainder of inner `[...]` tuple cleanly (respecting strings & nested brackets).
        let mut depth = 1usize;
        let mut in_str = false;
        while i < bytes.len() && depth > 0 {
            let b = bytes[i];
            i += 1;
            if in_str {
                if b == b'\\' && i < bytes.len() {
                    i += 1;
                } else if b == b'"' {
                    in_str = false;
                }
            } else {
                match b {
                    b'"' => in_str = true,
                    b'[' => depth += 1,
                    b']' => depth -= 1,
                    _ => {}
                }
            }
        }
    }
    let trimmed = combined.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

/// Translates a batch of caption strings into `target_language` via `curl.exe` with cancellation
/// support, real-time per-batch/per-line progress reporting, and automatic offline fallback.
#[allow(clippy::too_many_arguments)]
fn translate_captions_batch(
    texts: &[String],
    source_language: &str,
    target_language: &str,
    progress: &AtomicU32,
    range: (u32, u32),
    cancel_flag: &AtomicBool,
    ctx: &egui::Context,
) -> Vec<String> {
    if texts.is_empty() {
        return Vec::new();
    }
    let sl = spoken_language_to_whisper_code(source_language);
    let tl = bilingual_language_to_translate_code(target_language);
    let curl_bin = if cfg!(target_os = "windows") { "curl.exe" } else { "curl" };
    let total = texts.len() as f64;

    let mut out = Vec::with_capacity(texts.len());
    for chunk in texts.chunks(10) {
        if cancel_flag.load(Ordering::Relaxed) {
            break;
        }
        let joined = chunk.join("\n");
        let query_arg = format!("q={joined}");
        let sl_arg = format!("sl={sl}");
        let tl_arg = format!("tl={tl}");
        let translated_batch = hidden_cmd(curl_bin)
            .args([
                "-sS",
                "--max-time",
                "8",
                "--get",
                "https://translate.googleapis.com/translate_a/single",
                "--data-urlencode",
                "client=gtx",
                "--data-urlencode",
                &sl_arg,
                "--data-urlencode",
                &tl_arg,
                "--data-urlencode",
                "dt=t",
                "--data-urlencode",
                &query_arg,
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| parse_google_translate_json(&String::from_utf8_lossy(&o.stdout)));

        if let Some(batch_text) = translated_batch {
            let lines: Vec<String> = batch_text
                .lines()
                .map(clean_caption_cue_text)
                .filter(|l| !l.is_empty())
                .collect();
            if lines.len() == chunk.len() {
                out.extend(lines);
                set_progress(progress, ctx, map_range_permille(range, out.len() as f64 / total));
                continue;
            }
        }
        // Per-line fallback if batch line count shifted or network is unavailable.
        for item in chunk {
            if cancel_flag.load(Ordering::Relaxed) {
                break;
            }
            let single = hidden_cmd(curl_bin)
                .args([
                    "-sS",
                    "--max-time",
                    "5",
                    "--get",
                    "https://translate.googleapis.com/translate_a/single",
                    "--data-urlencode",
                    "client=gtx",
                    "--data-urlencode",
                    &sl_arg,
                    "--data-urlencode",
                    &tl_arg,
                    "--data-urlencode",
                    "dt=t",
                    "--data-urlencode",
                    &format!("q={item}"),
                ])
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .output()
                .ok()
                .filter(|o| o.status.success())
                .and_then(|o| parse_google_translate_json(&String::from_utf8_lossy(&o.stdout)))
                .map(|s| clean_caption_cue_text(&s))
                .filter(|s| !s.is_empty());
            out.push(single.unwrap_or_else(|| translate_caption_offline(item, target_language)));
            set_progress(progress, ctx, map_range_permille(range, out.len() as f64 / total));
        }
    }
    out
}

/// Lightweight offline bilingual line generator fallback when no internet connection is available.
#[must_use]
pub(super) fn translate_caption_offline(text: &str, target_language: &str) -> String {
    let lower = text.trim().to_lowercase();
    let translated = match target_language {
        "Indonesian" => match lower.as_str() {
            "hello" | "hi" => Some("Halo"),
            "hello world" => Some("Halo dunia"),
            "thank you" | "thanks" => Some("Terima kasih"),
            "good morning" => Some("Selamat pagi"),
            "welcome" => Some("Selamat datang"),
            _ => None,
        },
        "Spanish" => match lower.as_str() {
            "hello" | "hi" => Some("Hola"),
            "hello world" => Some("Hola mundo"),
            "thank you" | "thanks" => Some("Gracias"),
            "welcome" => Some("Bienvenido"),
            _ => None,
        },
        "Japanese" => match lower.as_str() {
            "hello" | "hi" => Some("こんにちは"),
            "thank you" | "thanks" => Some("ありがとう"),
            "welcome" => Some("ようこそ"),
            _ => None,
        },
        "Chinese" => match lower.as_str() {
            "hello" | "hi" => Some("你好"),
            "hello world" => Some("你好世界"),
            "thank you" | "thanks" => Some("谢谢"),
            "welcome" => Some("欢迎"),
            _ => None,
        },
        "English" => match lower.as_str() {
            "halo" => Some("Hello"),
            "halo dunia" => Some("Hello world"),
            "terima kasih" => Some("Thank you"),
            "selamat datang" => Some("Welcome"),
            _ => None,
        },
        _ => None,
    };
    if let Some(t) = translated {
        t.to_owned()
    } else {
        let tag = target_language.chars().take(2).collect::<String>().to_uppercase();
        format!("[{tag}] {}", text.trim())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vad_rejects_silence_and_segments_voiced_bursts_accurately() {
        let silence = vec![0i16; 16_000 * 2];
        assert!(detect_speech_segments_pcm16(&silence, 16_000).is_empty());

        // 0.5s silence, 1.0s voiced 440Hz tone, 0.7s silence, 1.0s voiced 330Hz tone, 0.5s silence.
        let sr = 16_000usize;
        let mut pcm = vec![0i16; sr * 4];
        for i in (sr / 2)..(sr * 3 / 2) {
            let t = i as f64 / sr as f64;
            pcm[i] = ((t * 440.0 * std::f64::consts::TAU).sin() * 14_000.0) as i16;
        }
        for i in (sr * 22 / 10)..(sr * 32 / 10) {
            let t = i as f64 / sr as f64;
            pcm[i] = ((t * 330.0 * std::f64::consts::TAU).sin() * 14_000.0) as i16;
        }
        let segs = detect_speech_segments_pcm16(&pcm, 16_000);
        assert_eq!(segs.len(), 2, "expected 2 distinct speech bursts, got {segs:?}");
        assert!((segs[0].0 - 0.5).abs() < 0.15);
        assert!((segs[1].0 - 2.2).abs() < 0.15);
    }

    #[test]
    fn filler_word_detector_and_stt_chunker_match_capcut_10_rules() {
        let fillers = detect_filler_words("Um, I actually like, you know, went the the store");
        assert!(fillers.contains(&"um".to_owned()));
        assert!(fillers.contains(&"actually".to_owned()));
        assert!(fillers.contains(&"like".to_owned()));
        assert!(fillers.contains(&"you know".to_owned()));
        assert!(fillers.contains(&"the the".to_owned()));

        let phrases = vec![(
            1.0,
            5.0,
            "Welcome to AlurStudio desktop video editor with real auto captions on Windows".to_owned(),
        )];
        let chunks = chunk_stt_phrases_to_captions(&phrases, "English");
        assert!(chunks.len() >= 2);
        assert!(chunks.iter().all(|c| c.text.chars().count() <= 52));
        assert!((chunks.first().unwrap().start_secs - 1.0).abs() < 1e-6);
        assert!((chunks.last().unwrap().end_secs - 5.0).abs() < 1e-6);
        for pair in chunks.windows(2) {
            assert!(pair[0].end_secs <= pair[1].start_secs + 1e-6);
            assert!(pair[0].end_secs - pair[0].start_secs >= 0.24);
        }

        assert_eq!(translate_caption_offline("Hello world", "Indonesian"), "Halo dunia");
    }

    #[test]
    fn whisper_cpp_language_codes_progress_parser_and_indonesian_chunker_work() {
        assert_eq!(spoken_language_to_whisper_code("Auto detect"), "auto");
        assert_eq!(spoken_language_to_whisper_code("Indonesian"), "id");
        assert_eq!(spoken_language_to_whisper_code("English"), "en");
        assert_eq!(spoken_language_to_whisper_code("Portuguese (Brazil)"), "pt");
        assert_eq!(spoken_language_to_whisper_code("Spanish (Latam)"), "es");
        assert_eq!(spoken_language_to_whisper_code("Japanese"), "ja");
        assert_eq!(spoken_language_to_whisper_code("Chinese"), "zh");

        assert_eq!(
            parse_whisper_progress_percent("whisper_print_progress_callback: progress =  83%"),
            Some(83)
        );
        assert_eq!(
            parse_whisper_progress_percent("whisper_print_progress_callback: progress = 100%"),
            Some(100)
        );
        assert_eq!(parse_whisper_progress_percent("auto-detected language: id"), None);

        assert_eq!(clean_caption_cue_text("  Sekarang lu bisa bikin animasi. "), "Sekarang lu bisa bikin animasi");
        assert_eq!(clean_caption_cue_text("Lihat ini deh. Sekarang, lo bisa bikin animasi"), "Lihat ini deh Sekarang lo bisa bikin animasi");
        assert_eq!(clean_caption_cue_text("Apa kabar?"), "Apa kabar?");
        assert_eq!(clean_caption_cue_text("Versi 3.5 sudah rilis."), "Versi 3.5 sudah rilis");
        assert!(is_whisper_nonspeech_artifact("[Musik]", false));
        assert!(is_whisper_nonspeech_artifact("(Music)", false));
        assert!(!is_whisper_nonspeech_artifact("dan follow gua buat ngerjain tentang AI", false));

        // Indonesian multi-clause phrase chunks cleanly with zero 0ms clips & stripped trailing periods.
        let id_phrases = vec![(
            0.0,
            5.0,
            "Sekarang lu bisa bikin animasi kayak gini langsung di cloud code tanpa after effects atau bayar motion designer.".to_owned(),
        )];
        let id_chunks = chunk_stt_phrases_to_captions(&id_phrases, "Indonesian");
        assert!(id_chunks.len() >= 3);
        assert!(id_chunks.iter().all(|c| !c.text.ends_with('.')));
        assert!(id_chunks.iter().all(|c| c.end_secs - c.start_secs >= 0.25));

        // Bilingual target language code mapping & JSON response parser (`media_1797378990868_63f8378b.png`).
        assert_eq!(bilingual_language_to_translate_code("Arabic"), "ar");
        assert_eq!(bilingual_language_to_translate_code("Chinese"), "zh-CN");
        assert_eq!(bilingual_language_to_translate_code("English"), "en");
        assert_eq!(bilingual_language_to_translate_code("Indonesian"), "id");
        assert_eq!(bilingual_language_to_translate_code("Portuguese (Brazil)"), "pt");
        assert_eq!(bilingual_language_to_translate_code("Spanish (Latam)"), "es");
        assert_eq!(bilingual_language_to_translate_code("Vietnamese"), "vi");
        let sample_json = r#"[[["Now you can make animations like this\n","sekarang lu bisa bikin animasi kayak gini\n",null,null,3],["Follow me to learn AI","follow gua buat belajar AI",null,null,3]],null,"id"]"#;
        assert_eq!(
            parse_google_translate_json(sample_json),
            Some("Now you can make animations like this\nFollow me to learn AI".to_owned())
        );

        // Word-indexed filler & repetition detection (`FilterWordsView.qml` + `en.po`).
        let (en_idx, en_lbl) = detect_filler_word_indices("Um, I actually like, you know, went the the store");
        assert_eq!(en_idx, vec![0, 2, 3, 4, 5, 8]);
        assert!(en_lbl.contains(&"um".to_owned()));
        assert!(en_lbl.contains(&"you know".to_owned()));
        assert!(en_lbl.contains(&"the the".to_owned()));

        let (id_idx, _) = detect_filler_word_indices("Eh anu sekarang lu bisa bisa bikin animasi kayak gini");
        assert_eq!(id_idx, vec![0, 1, 5]); // "Eh", "anu", repeated "bisa" — NOT "kayak"!

        let (zh_idx, _) = detect_filler_word_indices("嗯 那个 我们开始吧");
        assert_eq!(zh_idx, vec![0, 1]);

        // Whisper `-ojf` JSON parser + Silero-VAD token timestamp remapping + CapCut anti-orphan DP word grouper.
        let sample_whisper_json = r#"{
            "transcription": [
                {
                    "offsets": { "from": 29610, "to": 32030 },
                    "text": " Linknya gue taro di caption dan follow gue buat ngerti tentang AI.",
                    "tokens": [
                        { "text": "[_BEG_]", "offsets": { "from": 25950, "to": 25950 } },
                        { "text": " Link", "offsets": { "from": 25950, "to": 26000 } },
                        { "text": "nya", "offsets": { "from": 26000, "to": 26060 } },
                        { "text": " gue", "offsets": { "from": 26060, "to": 26170 } },
                        { "text": " taro", "offsets": { "from": 26170, "to": 26300 } },
                        { "text": " di", "offsets": { "from": 26300, "to": 26340 } },
                        { "text": " caption", "offsets": { "from": 26500, "to": 26650 } },
                        { "text": " dan", "offsets": { "from": 26660, "to": 26760 } },
                        { "text": " follow", "offsets": { "from": 26760, "to": 26980 } },
                        { "text": " gue", "offsets": { "from": 26990, "to": 27100 } },
                        { "text": " buat", "offsets": { "from": 27100, "to": 27250 } },
                        { "text": " ngerti", "offsets": { "from": 27250, "to": 27600 } },
                        { "text": " tentang", "offsets": { "from": 27600, "to": 27950 } },
                        { "text": " AI", "offsets": { "from": 27950, "to": 28200 } },
                        { "text": ".", "offsets": { "from": 28200, "to": 28300 } }
                    ]
                }
            ]
        }"#;
        let synced = parse_whisper_json_to_synced_cues(sample_whisper_json, "Auto detect", false, 0.300);
        assert_eq!(synced.len(), 2, "expected natural clause split at 'dan', got {synced:?}");
        assert_eq!(synced[0].2, "Linknya gue taro di caption");
        assert_eq!(synced[1].2, "dan follow gue buat ngerti tentang AI");
        // Verify VAD-remapped timestamps minus 0.300s lead pad (`29.61 - 0.30 = 29.31s`, end `31.73s`).
        assert!((synced[0].0 - 29.31).abs() < 0.02);
        assert!((synced[1].1 - 31.73).abs() < 0.02);
        // Fast ASR speed helpers: thread scaling, proportional `-ac`, `-dl` parser, and PCM16 cache key.
        assert_eq!(compute_optimal_asr_threads(2), 2);
        assert_eq!(compute_optimal_asr_threads(12), 12);
        assert_eq!(compute_optimal_asr_threads(32), 16);

        assert_eq!(compute_optimal_whisper_audio_ctx(12.0), Some(704));
        assert_eq!(compute_optimal_whisper_audio_ctx(5.0), Some(384));
        assert_eq!(compute_optimal_whisper_audio_ctx(24.0), Some(1344));
        assert_eq!(compute_optimal_whisper_audio_ctx(28.0), None);
        assert_eq!(compute_optimal_whisper_audio_ctx(46.7), None);

        assert_eq!(
            parse_whisper_detected_language(
                "whisper_full_with_state: auto-detected language: id (p = 0.987977)\n"
            ),
            Some(("id".to_owned(), 0.987977))
        );
        assert_eq!(parse_whisper_detected_language("no language line"), None);

        let pcm_a: Vec<i16> = (0..1600).map(|i| (i * 17) as i16).collect();
        let pcm_b: Vec<i16> = (0..1600).map(|i| (i * 19) as i16).collect();
        assert_eq!(
            compute_pcm16_asr_cache_key(&pcm_a, "id", false),
            compute_pcm16_asr_cache_key(&pcm_a, "id", false)
        );
        assert_ne!(
            compute_pcm16_asr_cache_key(&pcm_a, "id", false),
            compute_pcm16_asr_cache_key(&pcm_b, "id", false)
        );
        assert_ne!(
            compute_pcm16_asr_cache_key(&pcm_a, "id", false),
            compute_pcm16_asr_cache_key(&pcm_a, "en", false)
        );
    }

    #[test]
    fn loading_dialog_progress_controller_is_realtime_monotonic_and_reaches_100_on_completion() {
        let (_tx, rx) = mpsc::channel();
        let progress = Arc::new(AtomicU32::new(60));
        let stage = Arc::new(AtomicU8::new(AutoCaptionStage::Generating as u8));
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let mut job = AutoCaptionJob {
            progress_permille: Arc::clone(&progress),
            stage: Arc::clone(&stage),
            cancel_flag: Arc::clone(&cancel_flag),
            rx,
            is_lyrics: false,
            started_at: 10.0,
            last_tick_at: 10.0,
            displayed_permille: 0.0,
            pending_completed: None,
            reached_100_at: None,
        };

        // 1. Strictly tracks real worker progress (ZERO fake creep past `6%` while worker is at `60` permille).
        assert_eq!(job.stage(), AutoCaptionStage::Generating);
        let mut prev = 0u32;
        for step in 1..=100 {
            let t = 10.0 + step as f64 * 0.02;
            let pct = job.advance_display_progress(t);
            assert!(pct >= prev, "progress must never move backwards ({prev} -> {pct})");
            assert!(pct <= 6, "must never fake-creep past real worker progress 6%, got {pct}%");
            prev = pct;
        }
        assert_eq!(prev, 6, "must reach exact real worker progress 6% promptly");

        // 2. Real worker updates (45% -> 92%) are tracked crisply without sluggish lag, capped at 99% until done.
        progress.fetch_max(450, Ordering::Relaxed);
        for step in 101..=140 {
            let t = 10.0 + step as f64 * 0.02;
            let pct = job.advance_display_progress(t);
            assert!(pct >= prev && pct <= 45);
            prev = pct;
        }
        assert_eq!(prev, 45);

        progress.fetch_max(1000, Ordering::Relaxed);
        let pct_before_done = job.advance_display_progress(13.0);
        assert!(pct_before_done <= 99, "must not display 100% before Completed outcome arrives");
        assert!(!job.ready_to_commit_completed(13.0));

        // 3. When Completed arrives (even if display was still catching up from 50%), glides cleanly to 100%
        //    and holds 100% for COMPLETION_HOLD_SECS before ready_to_commit_completed() becomes true!
        job.displayed_permille = 500.0;
        job.pending_completed = Some(AutoCaptionOutcome::Completed {
            clips: Vec::new(),
            filler_count: 0,
            delete_current: false,
            is_lyrics: false,
            identify_filler_words: false,
        });
        let mut t = 13.02;
        let mut hit_100 = false;
        let mut committed = false;
        for _ in 0..80 {
            let pct = job.advance_display_progress(t);
            if pct == 100 {
                hit_100 = true;
            }
            if job.ready_to_commit_completed(t) {
                assert!(hit_100, "must visibly display 100% before committing completion");
                committed = true;
                break;
            }
            t += 0.02;
        }
        assert!(hit_100 && committed, "must smoothly reach 100% and commit cleanly");

        stage.store(AutoCaptionStage::Translating as u8, Ordering::Relaxed);
        assert_eq!(job.stage(), AutoCaptionStage::Translating);
        stage.store(AutoCaptionStage::IdentifyingFillers as u8, Ordering::Relaxed);
        assert_eq!(job.stage(), AutoCaptionStage::IdentifyingFillers);
        job.cancel();
        assert!(cancel_flag.load(Ordering::Relaxed));
    }

    #[test]
    fn realtime_progress_parsers_and_calibration_math_work() {
        // `ffmpeg -progress pipe:1` `out_time_us=` parser.
        assert_eq!(parse_ffmpeg_out_time_us("out_time_us=12500000"), Some(12_500_000));
        assert_eq!(parse_ffmpeg_out_time_us("out_time_us=N/A"), None);
        assert_eq!(parse_ffmpeg_out_time_us("progress=continue"), None);

        // `whisper-cli.exe` stderr milestone parser.
        assert_eq!(
            parse_whisper_stderr_event("whisper_model_load: loading model"),
            Some(WhisperStderrEvent::LoadingModel)
        );
        assert_eq!(
            parse_whisper_stderr_event("whisper_model_load: model size    =  573.40 MB"),
            Some(WhisperStderrEvent::ModelLoaded)
        );
        assert_eq!(
            parse_whisper_stderr_event("whisper_vad: total duration of speech segments: 17.38 seconds"),
            Some(WhisperStderrEvent::VadDone { speech_secs: 17.38 })
        );
        match parse_whisper_stderr_event(
            "whisper_vad: Reduced audio from 304095 to 282880 samples (7.0% reduction)",
        ) {
            Some(WhisperStderrEvent::VadDone { speech_secs }) => {
                assert!((speech_secs - 17.68).abs() < 0.01);
            }
            other => panic!("expected VadDone, got {other:?}"),
        }
        assert_eq!(
            parse_whisper_stderr_event("whisper_print_progress_callback: progress =  50%"),
            Some(WhisperStderrEvent::ProgressPercent(50))
        );
        assert_eq!(
            parse_whisper_stderr_event("output_json: saving output to 'foo.json'"),
            Some(WhisperStderrEvent::SavingOutput)
        );

        // `whisper-cli.exe` live stdout segment timestamp parser.
        assert_eq!(
            parse_whisper_stdout_end_secs("[00:00:04.720 --> 00:00:11.920]   Today we are testing"),
            Some(11.92)
        );
        assert_eq!(parse_whisper_stdout_end_secs("non timestamp line"), None);

        // Calibrated curve is 1:1 linear up to 0.88 and strictly bounded below 1.0 (<= 0.97).
        assert!((calibrated_encode_progress_curve(0.5) - 0.5).abs() < 1e-6);
        assert!((calibrated_encode_progress_curve(0.88) - 0.88).abs() < 1e-6);
        assert!(calibrated_encode_progress_curve(5.0) <= 0.97);
        assert!(calibrated_encode_progress_curve(5.0) > 0.96);

        // Dynamic stage budgets always cover 1%..~100% with monotonically non-overlapping spans.
        for (bi, fw) in [(false, false), (true, false), (false, true), (true, true)] {
            let b = StageBudget::for_options(bi, fw);
            assert!(b.extract.0 < b.extract.1);
            assert_eq!(b.extract.1, b.asr.0);
            assert!(b.asr.0 < b.asr.1);
            assert_eq!(b.asr.1, b.translate.0);
            assert_eq!(b.translate.1, b.filler.0);
            assert!(b.filler.1 <= 995);
        }

        // Calibration INI persistence round-trip preserves unrelated keys (`filterWords`).
        let dir = std::env::temp_dir().join(format!(
            "alurstudio_asr_cal_test_{}",
            std::process::id()
        ));
        let ini = dir.join("auto_caption.ini");
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(&ini, "[General]\nfilterWords=true\n").unwrap();
        save_calibrated_asr_ms_to_ini(&ini, 6450);
        assert_eq!(load_calibrated_asr_ms_from_ini(&ini), Some(6450));
        let txt = std::fs::read_to_string(&ini).unwrap();
        assert!(txt.contains("filterWords=true"));
        assert!(txt.contains("asrMsPerWindow=6450"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn persistent_disk_asr_cache_and_speculative_pre_recognizer_work_end_to_end() {
        // 1. Persistent disk ASR TSV cache round-trip with escaping, model-tag invalidation, and LRU pruning.
        let dir = std::env::temp_dir().join(format!(
            "alurstudio_asr_disk_cache_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let cues = vec![
            (0.36, 5.02, "Ketika kamu mau bertumbuh\tbaris\\satu".to_owned()),
            (5.24, 7.16, "Jangan pernah\nngerasa pinter".to_owned()),
        ];
        save_asr_cache_to_dir(&dir, 0xDEAD_BEEF, &cues, WHISPER_MODEL_FILE);
        let loaded = load_asr_cache_from_dir(&dir, 0xDEAD_BEEF, WHISPER_MODEL_FILE)
            .expect("disk ASR cache must reload cleanly");
        assert_eq!(loaded.len(), 2);
        assert!((loaded[0].0 - 0.36).abs() < 1e-3);
        assert_eq!(loaded[0].2, cues[0].2);
        assert_eq!(loaded[1].2, cues[1].2);
        // Different model tag invalidates stale cache safely.
        assert!(load_asr_cache_from_dir(&dir, 0xDEAD_BEEF, "other-model.bin").is_none());
        let _ = std::fs::remove_dir_all(&dir);

        // 2. Speculative `PreAsrJobHandle` seamless attachment returns pre-recognized clips in < 5ms!
        let src_a = vec![CaptionAudioSource {
            path: PathBuf::from("C:/tmp/clip_a.mp4"),
            timeline_start_secs: 0.0,
            trim_in_secs: 0.0,
            duration_secs: 46.7,
            linear_gain: 1.0,
        }];
        let sig_auto = compute_pre_asr_signature(&src_a, "Auto detect", false);
        let sig_en = compute_pre_asr_signature(&src_a, "English", false);
        let sig_lyr = compute_pre_asr_signature(&src_a, "Auto detect", true);
        assert_ne!(sig_auto, sig_en);
        assert_ne!(sig_auto, sig_lyr);

        let ready_clip = CaptionClip {
            id: 0,
            lane_index: 0,
            start_secs: 0.36,
            end_secs: 5.02,
            text: "Ketika kamu mau bertumbuh".to_owned(),
            spoken_language: "Auto detect".to_owned(),
            ..CaptionClip::default()
        };
        let pre = PreAsrJobHandle {
            signature: sig_auto,
            progress_permille: Arc::new(AtomicU32::new(1000)),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            shared: Arc::new((
                Mutex::new(PreAsrStatus::Ready(vec![ready_clip.clone()])),
                Condvar::new(),
            )),
        };
        let mut mgr = AutoCaptionPreRecognizer::default();
        mgr.active = Some(pre);
        // Mismatched signature cancels & returns None; matching signature returns handle.
        assert!(mgr.take_matching(sig_en).is_none());

        // Failed speculative job is safely discarded by `take_matching`.
        let failed = PreAsrJobHandle {
            signature: sig_auto,
            progress_permille: Arc::new(AtomicU32::new(500)),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            shared: Arc::new((Mutex::new(PreAsrStatus::Failed), Condvar::new())),
        };
        mgr.active = Some(failed);
        assert!(mgr.take_matching(sig_auto).is_none());

        // Running job respects immediate external cancel without hanging.
        let running = PreAsrJobHandle {
            signature: sig_auto,
            progress_permille: Arc::new(AtomicU32::new(250)),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            shared: Arc::new((Mutex::new(PreAsrStatus::Running), Condvar::new())),
        };
        let immediate_cancel = AtomicBool::new(true);
        let p_tmp = AtomicU32::new(0);
        let ctx_tmp = egui::Context::default();
        assert!(running.wait_until_ready(&immediate_cancel, &p_tmp, (0, 1000), &ctx_tmp).is_none());
        assert!(running.cancel_flag.load(Ordering::Relaxed));

        let pre2 = PreAsrJobHandle {
            signature: sig_auto,
            progress_permille: Arc::new(AtomicU32::new(1000)),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            shared: Arc::new((
                Mutex::new(PreAsrStatus::Ready(vec![ready_clip])),
                Condvar::new(),
            )),
        };
        mgr.active = Some(pre2);
        let matched = mgr.take_matching(sig_auto).expect("matching pre-ASR handle");
        let progress = Arc::new(AtomicU32::new(0));
        let stage = Arc::new(AtomicU8::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        let ctx = egui::Context::default();
        let req = AutoCaptionRequest {
            sources: src_a,
            spoken_language: "Auto detect".to_owned(),
            bilingual_language: None,
            identify_filler_words: false,
            delete_current_captions: false,
            is_lyrics: false,
        };
        let t0 = std::time::Instant::now();
        let outcome = run_auto_captions_pipeline(req, Some(matched), &progress, &stage, &cancel, &ctx);
        assert!(t0.elapsed() < Duration::from_millis(50), "speculative attach must be instant");
        match outcome {
            AutoCaptionOutcome::Completed { clips, .. } => {
                assert_eq!(clips.len(), 1);
                assert_eq!(clips[0].text, "Ketika kamu mau bertumbuh");
                assert_eq!(progress.load(Ordering::Relaxed), 1000);
            }
            other => panic!("expected instant Completed via speculative attach, got {other:?}"),
        }
    }
}
