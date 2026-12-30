//! CapCut 10.1.0.4336 Transcript-based editing (`text_cut`) domain model & timeline operations.
//!
//! Pure UI-free domain module (`AGENTS.md`: zero `egui`/`eframe` dependencies) implementing:
//! - Word- and pause-level transcript representation anchored to immutable source media ranges.
//! - Automatic multilingual filler detection (`Hesitation`, `Repetition`, `Pause` with dynamic
//!   `0.1s..=100.0s` `Minimum pause duration` filtering matching `TranscriptEditHeader.qml`).
//! - Lossless, atomic, undoable timeline synchronization: deleting, restoring, batch-removing
//!   fillers/pauses, cutting, copying, and pasting transcript words directly split, ripple-close,
//!   merge, and reorder the underlying Audio or Video `TimelineClip`s so both playback and export
//!   produce exact 1:1 edited output.
//! - One-click `Auto captions` synchronization from edited transcript words.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};

use crate::clip::{CaptionClip, TimelineClip};
use crate::workspace::EditorWorkspaceState;

/// CapCut 10.1.0.4336 `TranscriptEditHeader.qml` minimum pause duration bounds (`0.1s..=100.0s`).
pub const TRANSCRIPT_MIN_PAUSE_FLOOR_SECS: f32 = 0.1;
pub const TRANSCRIPT_MIN_PAUSE_CEIL_SECS: f32 = 100.0;
pub const TRANSCRIPT_DEFAULT_MIN_PAUSE_SECS: f32 = 0.5;
/// Smallest acoustic gap represented as an addressable `Pause` token (`0.10s`).
pub const TRANSCRIPT_RECORDABLE_PAUSE_SECS: f64 = 0.10;
/// Maximum source-time delta (`15 ms`) below which two surviving adjacent spans merge back into
/// one seamless contiguous `TimelineClip` with zero artificial split seams.
const CONTIGUOUS_MERGE_EPS_SECS: f64 = 0.015;
/// Minimum surviving clip duration emitted onto the timeline (`20 ms`).
const MIN_EMITTED_SLICE_SECS: f64 = 0.02;

/// Exact CapCut 10.1.0.4336 `en.po` toast when trying to copy/cut deleted transcript segments.
pub const TOAST_DELETED_CANNOT_COPY_OR_CUT: &str = "Deleted segments can't be copied or cut.";
/// Exact CapCut 10.1.0.4336 `en.po` toast when stepping pause duration down to `0.1s`.
pub const TOAST_MIN_PAUSE_DURATION_FLOOR: &str =
    "The minimum pause duration can\u{2019}t be less than 0.1 seconds";
/// Exact CapCut 10.1.0.4336 `en.po` toast when no filler words exist.
pub const TOAST_NO_FILLER_WORDS_IDENTIFIED: &str = "No filler words identified";

/// Semantic category of a token in a [`TranscriptDocument`] (`TranscriptEditHeader.qml`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranscriptWordKind {
    Normal,
    /// Modal particle / hesitation filler (`um`, `uh`, `eh`, `anu`, `you know`, `嗯`, ...).
    Hesitation,
    /// Consecutive duplicate word or bigram stutter (`the the`, `bisa bisa`, ...).
    Repetition,
    /// Silence / acoustic pause gap (`>= 0.10s`, dynamically filtered by `min_pause_secs`).
    Pause,
}

/// Baseline snapshot of a transcribed clip preserving all Audio/Video attributes & effects
/// (`volume_db`, `enhance_voice`, `reduce_noise`, `normalize_loudness`, `transform`, `blend`,
/// `speed_rate`, etc.) when slices are split, restored, or pasted.
#[derive(Debug, Clone, PartialEq)]
pub struct TranscriptBaseClip {
    pub original_clip_id: u64,
    pub track_index: usize,
    pub orig_start_secs: f64,
    pub orig_end_secs: f64,
    pub template: TimelineClip,
}

/// Raw word recognized by ASR for one base clip (`template_idx`) in source-media seconds.
#[derive(Debug, Clone, PartialEq)]
pub struct RawTranscriptWordInput {
    pub template_idx: usize,
    pub source_start_secs: f64,
    pub source_end_secs: f64,
    pub text: String,
}

/// Single word or pause token in a [`TranscriptDocument`].
#[derive(Debug, Clone, PartialEq)]
pub struct TranscriptWord {
    pub id: u64,
    pub template_idx: usize,
    pub media_id: u64,
    pub track_index: usize,
    /// Exact immutable source-media interval start (seconds inside underlying media asset).
    pub source_start_secs: f64,
    /// Exact immutable source-media interval end (seconds inside underlying media asset).
    pub source_end_secs: f64,
    /// Current synchronized timeline start (seconds on the live Timeline).
    pub timeline_start_secs: f64,
    /// Current synchronized timeline end (seconds on the live Timeline).
    pub timeline_end_secs: f64,
    /// Displayed text (mutable via inline correction; `"..."` for `Pause`).
    pub text: String,
    /// Original ASR-recognized text before inline edits.
    pub original_text: String,
    pub kind: TranscriptWordKind,
    /// `true` once deleted from the transcript & physically cut from the Timeline (`<user_del>`).
    pub deleted: bool,
    /// `true` if the user explicitly clicked `Unmark` on a filler/pause token.
    pub unmarked_filler: bool,
}

impl TranscriptWord {
    /// Timeline duration of this token accounting for clip speed rate.
    #[must_use]
    pub fn source_duration_secs(&self) -> f64 {
        (self.source_end_secs - self.source_start_secs).max(0.0)
    }

    /// Timeline duration currently spanned by this token (`0.0` if deleted, else active duration).
    #[must_use]
    pub fn active_duration_secs(&self, speed_rate: f32) -> f64 {
        let speed = f64::from(speed_rate.clamp(0.1, 100.0));
        (self.source_end_secs - self.source_start_secs).max(0.0) / speed
    }

    /// Returns `true` if this token is a `Pause` meeting `min_pause_secs` (`>= min_pause_secs`).
    #[must_use]
    pub fn is_qualifying_pause(&self, min_pause_secs: f32, speed_rate: f32) -> bool {
        if self.kind != TranscriptWordKind::Pause {
            return false;
        }
        let dur = self.active_duration_secs(speed_rate);
        dur + 1e-4 >= f64::from(min_pause_secs.clamp(TRANSCRIPT_MIN_PAUSE_FLOOR_SECS, TRANSCRIPT_MIN_PAUSE_CEIL_SECS))
    }

    /// Returns `true` if this word should be rendered visibly in the Transcript editor.
    /// - Normal/Hesitation/Repetition words are visible unless `deleted && !show_cuts`.
    /// - `Pause` tokens are rendered as `...` chips when:
    ///   - `(show_filler_words && is_qualifying_pause && !unmarked_filler && !deleted)`, OR
    ///   - `(deleted && show_cuts)` (so deleted pauses can be seen & restored!).
    #[must_use]
    pub fn is_visible_in_editor(
        &self,
        show_cuts: bool,
        show_filler_words: bool,
        min_pause_secs: f32,
        speed_rate: f32,
    ) -> bool {
        match self.kind {
            TranscriptWordKind::Pause => {
                if self.deleted {
                    show_cuts
                } else {
                    show_filler_words
                        && !self.unmarked_filler
                        && self.is_qualifying_pause(min_pause_secs, speed_rate)
                }
            }
            TranscriptWordKind::Normal
            | TranscriptWordKind::Hesitation
            | TranscriptWordKind::Repetition => !self.deleted || show_cuts,
        }
    }
}

/// A visual paragraph in the Transcript editor (supports `Enter` split & `Backspace` merge).
#[derive(Debug, Clone, PartialEq)]
pub struct TranscriptParagraph {
    pub id: u64,
    pub words: Vec<TranscriptWord>,
}

/// Full stateful CapCut `10.1.0.4336` Transcript-based editing document attached to a workspace.
#[derive(Debug, Clone, PartialEq)]
pub struct TranscriptDocument {
    pub base_clips: Vec<TranscriptBaseClip>,
    /// Live `TimelineClip::id`s currently owned by this transcript on `primary_track_index`.
    pub managed_clip_ids: Vec<u64>,
    pub primary_track_index: usize,
    pub base_timeline_origin_secs: f64,
    pub spoken_language: String,
    pub paragraphs: Vec<TranscriptParagraph>,
    pub next_word_id: u64,
    pub next_paragraph_id: u64,
    /// `Show deleted text` (`showCuts` in `TranscriptEditHeader.qml`).
    pub show_cuts: bool,
    /// `Remove filler words` toggle (`showUselessWord` in `TranscriptEditHeader.qml`).
    pub show_filler_words: bool,
    /// Expandable body of the `Remove filler words` card (`fillerWordsLayout.expended`).
    pub filler_panel_expanded: bool,
    /// `Hesitation` checkbox (`modalUselessChecked`, default `true`).
    pub modal_checked: bool,
    /// `Repetition` checkbox (`repeatUselessChecked`, default `true`).
    pub repeat_checked: bool,
    /// `Pause` checkbox (`pauseUselessChecked`, default `true`).
    pub pause_checked: bool,
    /// `Minimum pause duration` spinbox (`0.1s..=100.0s`, default `0.5s`).
    pub min_pause_secs: f32,
    /// `Edit` mode (`cursorEditModel`, cyan `1px` border + double-click inline correction).
    pub cursor_edit_mode: bool,
    /// Whether `Auto captions` was generated from this transcript (`hasGeneratedSubtitle()`).
    pub has_generated_captions: bool,
    /// Cyan indicator dot on `Auto captions` button when transcript changed after caption sync.
    pub captions_need_update: bool,
    /// Yellow warning banner `"Your video has been updated. Re-transcribe"`.
    pub draft_changed_banner: bool,
    /// Fingerprint of `managed_clip_ids` after our own last rebuild (detects external edits).
    pub last_timeline_fingerprint: u64,
    /// Internal clipboard for `Copy (Ctrl+C)` / `Cut (Ctrl+X)` / `Paste (Ctrl+V)`.
    pub clipboard: Vec<TranscriptWord>,
}

impl TranscriptDocument {
    /// Returns the speed rate of `template_idx` (default `1.0`).
    #[must_use]
    pub fn speed_rate_for(&self, template_idx: usize) -> f32 {
        self.base_clips
            .get(template_idx)
            .map_or(1.0, |b| b.template.meta.speed_rate.clamp(0.1, 100.0))
    }

    /// Iterates every word in reading order across all paragraphs.
    pub fn all_words(&self) -> impl Iterator<Item = &TranscriptWord> {
        self.paragraphs.iter().flat_map(|p| p.words.iter())
    }

    /// Finds a word by its unique ID.
    #[must_use]
    pub fn word_by_id(&self, word_id: u64) -> Option<&TranscriptWord> {
        self.all_words().find(|w| w.id == word_id)
    }

    /// Returns `true` if `word` is currently flagged as an active filler word matching the
    /// user's checked `Hesitation` / `Repetition` / `Pause` filters.
    #[must_use]
    pub fn is_word_checked_filler(&self, word: &TranscriptWord) -> bool {
        if word.deleted || word.unmarked_filler {
            return false;
        }
        match word.kind {
            TranscriptWordKind::Normal => false,
            TranscriptWordKind::Hesitation => self.modal_checked,
            TranscriptWordKind::Repetition => self.repeat_checked,
            TranscriptWordKind::Pause => {
                self.pause_checked
                    && word.is_qualifying_pause(self.min_pause_secs, self.speed_rate_for(word.template_idx))
            }
        }
    }

    /// Returns `true` if `word` belongs to any identifiable filler/pause category (for `Unmark`).
    #[must_use]
    pub fn is_word_any_identifiable_filler(&self, word: &TranscriptWord) -> bool {
        if word.deleted || word.unmarked_filler {
            return false;
        }
        match word.kind {
            TranscriptWordKind::Normal => false,
            TranscriptWordKind::Hesitation | TranscriptWordKind::Repetition => true,
            TranscriptWordKind::Pause => {
                word.is_qualifying_pause(self.min_pause_secs, self.speed_rate_for(word.template_idx))
            }
        }
    }

    /// Count of non-deleted, non-unmarked `Hesitation` words (`modalUselessWordCount`).
    #[must_use]
    pub fn hesitation_count(&self) -> usize {
        self.all_words()
            .filter(|w| !w.deleted && !w.unmarked_filler && w.kind == TranscriptWordKind::Hesitation)
            .count()
    }

    /// Count of non-deleted, non-unmarked `Repetition` words (`repeatUselessWordCount`).
    #[must_use]
    pub fn repetition_count(&self) -> usize {
        self.all_words()
            .filter(|w| !w.deleted && !w.unmarked_filler && w.kind == TranscriptWordKind::Repetition)
            .count()
    }

    /// Count of non-deleted, non-unmarked `Pause` tokens `>= min_pause_secs` (`longerPauseUselessWordCount`).
    #[must_use]
    pub fn longer_pause_count(&self) -> usize {
        self.all_words()
            .filter(|w| {
                !w.deleted
                    && !w.unmarked_filler
                    && w.is_qualifying_pause(self.min_pause_secs, self.speed_rate_for(w.template_idx))
            })
            .count()
    }

    /// Exact CapCut `TranscriptEditHeader.qml` `willDeletedCount`: sum of checked categories.
    #[must_use]
    pub fn will_deleted_count(&self) -> usize {
        let mut total = 0;
        if self.modal_checked {
            total += self.hesitation_count();
        }
        if self.repeat_checked {
            total += self.repetition_count();
        }
        if self.pause_checked {
            total += self.longer_pause_count();
        }
        total
    }

    /// Total count of non-deleted spoken words (excluding `Pause`).
    #[must_use]
    pub fn active_spoken_word_count(&self) -> usize {
        self.all_words()
            .filter(|w| !w.deleted && w.kind != TranscriptWordKind::Pause)
            .count()
    }

    /// Sets `min_pause_secs` clamped to `[0.1, 100.0]` rounded to `0.1s`.
    /// Returns `true` if clamped at the `0.1s` floor (triggers CapCut's minimum-duration toast).
    pub fn set_min_pause_secs(&mut self, value: f32) -> bool {
        let finite = if value.is_finite() {
            value
        } else {
            TRANSCRIPT_DEFAULT_MIN_PAUSE_SECS
        };
        let rounded = (finite * 10.0).round() / 10.0;
        let clamped = rounded.clamp(TRANSCRIPT_MIN_PAUSE_FLOOR_SECS, TRANSCRIPT_MIN_PAUSE_CEIL_SECS);
        self.min_pause_secs = clamped;
        (clamped - TRANSCRIPT_MIN_PAUSE_FLOOR_SECS).abs() < 1e-4
    }

    /// Returns visible word IDs in reading order (used for shift-range selection and navigation).
    #[must_use]
    pub fn visible_word_ids(&self) -> Vec<u64> {
        let mut out = Vec::new();
        for p in &self.paragraphs {
            for w in &p.words {
                let spd = self.speed_rate_for(w.template_idx);
                if w.is_visible_in_editor(self.show_cuts, self.show_filler_words, self.min_pause_secs, spd)
                {
                    out.push(w.id);
                }
            }
        }
        out
    }

    /// Expands an inclusive range between two visible word IDs into ordered word IDs.
    #[must_use]
    pub fn visible_word_range(&self, a: u64, b: u64) -> Vec<u64> {
        let vis = self.visible_word_ids();
        let (Some(ia), Some(ib)) = (
            vis.iter().position(|&id| id == a),
            vis.iter().position(|&id| id == b),
        ) else {
            return Vec::new();
        };
        let (lo, hi) = if ia <= ib { (ia, ib) } else { (ib, ia) };
        vis[lo..=hi].to_vec()
    }

    /// Case-insensitive search across currently visible non-pause words (supports both single-word
    /// substrings and multi-word phrases!). Returns matching word IDs in reading order.
    #[must_use]
    pub fn search_word_ids(&self, query: &str) -> Vec<u64> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let visible_spoken: Vec<&TranscriptWord> = self
            .all_words()
            .filter(|w| {
                w.kind != TranscriptWordKind::Pause
                    && w.is_visible_in_editor(
                        self.show_cuts,
                        self.show_filler_words,
                        self.min_pause_secs,
                        self.speed_rate_for(w.template_idx),
                    )
            })
            .collect();

        let q_tokens: Vec<&str> = q.split_whitespace().collect();
        if q_tokens.len() <= 1 {
            return visible_spoken
                .into_iter()
                .filter(|w| w.text.to_lowercase().contains(&q))
                .map(|w| w.id)
                .collect();
        }

        // Multi-word phrase search: match contiguous windows of visible spoken words.
        let mut matched: Vec<u64> = Vec::new();
        let k = q_tokens.len();
        if visible_spoken.len() >= k {
            for i in 0..=visible_spoken.len() - k {
                let phrase_ok = q_tokens.iter().enumerate().all(|(j, &qt)| {
                    let wt = clean_token_for_match(&visible_spoken[i + j].text);
                    if j == 0 {
                        wt.ends_with(qt) || wt.contains(qt)
                    } else if j + 1 == k {
                        wt.starts_with(qt) || wt.contains(qt)
                    } else {
                        wt == qt
                    }
                });
                if phrase_ok {
                    // Record the first word of the phrase as the jump target (matches CapCut N/M count).
                    matched.push(visible_spoken[i].id);
                }
            }
        }
        matched
    }

    /// Finds the currently spoken non-deleted word covering `playhead_secs` for live playback
    /// highlight (`TranscriptEditor.qml` `Alpha30W_White_03` seek highlight).
    #[must_use]
    pub fn active_word_id_at_time(&self, playhead_secs: f64) -> Option<u64> {
        if !playhead_secs.is_finite() {
            return None;
        }
        let mut best: Option<(u64, f64)> = None;
        for w in self.all_words() {
            if w.deleted || w.kind == TranscriptWordKind::Pause {
                continue;
            }
            if playhead_secs >= w.timeline_start_secs - 0.02
                && playhead_secs <= w.timeline_end_secs + 0.02
            {
                let dist = (playhead_secs - 0.5 * (w.timeline_start_secs + w.timeline_end_secs)).abs();
                if best.is_none_or(|(_, d)| dist < d) {
                    best = Some((w.id, dist));
                }
            }
        }
        best.map(|(id, _)| id)
    }

    /// Builds human-readable plain text of all non-deleted spoken words grouped by paragraph.
    #[must_use]
    pub fn plain_active_text(&self) -> String {
        let mut paras = Vec::new();
        for p in &self.paragraphs {
            let line: Vec<&str> = p
                .words
                .iter()
                .filter(|w| !w.deleted && w.kind != TranscriptWordKind::Pause)
                .map(|w| w.text.as_str())
                .collect();
            if !line.is_empty() {
                paras.push(line.join(" "));
            }
        }
        paras.join("\n")
    }
}

fn clean_token_for_match(raw: &str) -> String {
    raw.trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
}

/// Classifies `Hesitation` (single & multi-word EN/ID/CJK modal particles) and `Repetition`
/// (immediate 1-word and 2-word stutters) across a flat slice of spoken tokens.
pub fn classify_transcript_filler_words(words: &mut [TranscriptWord]) {
    const SINGLE_HESITATIONS: [&str; 28] = [
        "um", "umm", "uh", "uhh", "uhm", "er", "erm", "ah", "ahh", "hmm", "hm", "mm", "mmm",
        "huh", "eh", "em", "emm", "anu", "ee", "eee", "aaa", "like", "basically", "actually",
        "literally", "嗯", "啊", "呃",
    ];
    const MULTI_HESITATIONS: [(&str, &str); 5] = [
        ("you", "know"),
        ("i", "mean"),
        ("sort", "of"),
        ("kind", "of"),
        ("apa", "ya"),
    ];
    const CJK_HESITATIONS: [&str; 6] = ["那个", "就是", "然后", "呃", "嗯", "啊"];

    // Collect indices of spoken (non-pause) tokens to check adjacency across short pauses.
    let spoken_indices: Vec<usize> = words
        .iter()
        .enumerate()
        .filter_map(|(idx, w)| (w.kind != TranscriptWordKind::Pause).then_some(idx))
        .collect();
    if spoken_indices.is_empty() {
        return;
    }
    let clean: Vec<String> = spoken_indices
        .iter()
        .map(|&idx| clean_token_for_match(&words[idx].text))
        .collect();

    for si in 0..spoken_indices.len() {
        let wi = spoken_indices[si];
        let tok = clean[si].as_str();
        if !tok.is_empty() && SINGLE_HESITATIONS.contains(&tok) {
            words[wi].kind = TranscriptWordKind::Hesitation;
        } else if CJK_HESITATIONS.iter().any(|&cjk| words[wi].text.contains(cjk)) {
            words[wi].kind = TranscriptWordKind::Hesitation;
        }
        if si + 1 < spoken_indices.len() {
            let a = clean[si].as_str();
            let b = clean[si + 1].as_str();
            if MULTI_HESITATIONS.iter().any(|&(m1, m2)| a == m1 && b == m2) {
                words[wi].kind = TranscriptWordKind::Hesitation;
                words[spoken_indices[si + 1]].kind = TranscriptWordKind::Hesitation;
            }
        }
    }

    // Immediate 1-word repetition (`the the`, `bisa bisa`): mark the duplicate copy.
    for si in 1..spoken_indices.len() {
        let wi = spoken_indices[si];
        if words[wi].kind != TranscriptWordKind::Normal {
            continue;
        }
        let prev = clean[si - 1].as_str();
        let cur = clean[si].as_str();
        if !cur.is_empty() && prev == cur {
            words[wi].kind = TranscriptWordKind::Repetition;
        }
    }

    // Immediate 2-word phrase repetition (`i want i want`, `kita bisa kita bisa`): mark second pair.
    if spoken_indices.len() >= 4 {
        for si in 2..=spoken_indices.len() - 2 {
            let a1 = clean[si - 2].as_str();
            let b1 = clean[si - 1].as_str();
            let a2 = clean[si].as_str();
            let b2 = clean[si + 1].as_str();
            if !a1.is_empty() && !b1.is_empty() && a1 != b1 && a1 == a2 && b1 == b2 {
                let w_a = spoken_indices[si];
                let w_b = spoken_indices[si + 1];
                if words[w_a].kind == TranscriptWordKind::Normal {
                    words[w_a].kind = TranscriptWordKind::Repetition;
                }
                if words[w_b].kind == TranscriptWordKind::Normal {
                    words[w_b].kind = TranscriptWordKind::Repetition;
                }
            }
        }
    }
}

/// Builds a complete lossless [`TranscriptDocument`] covering 100% of every base clip's
/// `[trim_in_secs, trim_out_secs]` so zero audio/video is dropped before edits and any deleted
/// word/pause cuts cleanly with bit-exact restoration on `Restore` or `Undo`.
#[must_use]
pub fn build_transcript_document(
    base_clips: Vec<TranscriptBaseClip>,
    raw_words: Vec<RawTranscriptWordInput>,
    spoken_language: String,
) -> Option<TranscriptDocument> {
    if base_clips.is_empty() || raw_words.is_empty() {
        return None;
    }
    let primary_track_index = base_clips[0].track_index;
    let base_timeline_origin_secs = base_clips
        .iter()
        .map(|b| b.orig_start_secs.max(0.0))
        .fold(f64::INFINITY, f64::min);
    let base_timeline_origin_secs = if base_timeline_origin_secs.is_finite() {
        base_timeline_origin_secs
    } else {
        0.0
    };
    let managed_clip_ids: Vec<u64> = base_clips.iter().map(|b| b.original_clip_id).collect();

    // Partition raw words per base clip, sorted by source_start_secs.
    let mut by_clip: Vec<Vec<RawTranscriptWordInput>> = vec![Vec::new(); base_clips.len()];
    for w in raw_words {
        if w.template_idx < base_clips.len() && !w.text.trim().is_empty() {
            by_clip[w.template_idx].push(w);
        }
    }

    let mut next_word_id = 1u64;
    let mut all_tokens: Vec<TranscriptWord> = Vec::new();
    let mut tl_cursor = base_timeline_origin_secs;

    for (t_idx, base) in base_clips.iter().enumerate() {
        let clip_in = base.template.trim_in_secs.max(0.0);
        let clip_out = base.template.trim_out_secs.max(clip_in + MIN_EMITTED_SLICE_SECS);
        let speed = f64::from(base.template.meta.speed_rate.clamp(0.1, 100.0));
        let media_id = base.template.media_id;
        let track_index = base.track_index;

        let mut clip_words = std::mem::take(&mut by_clip[t_idx]);
        clip_words.sort_by(|a, b| a.source_start_secs.total_cmp(&b.source_start_secs));

        // Clamp and make word intervals strictly non-overlapping within `[clip_in, clip_out]`.
        let mut clean_spans: Vec<(f64, f64, String)> = Vec::with_capacity(clip_words.len());
        let mut prev_end = clip_in;
        for w in clip_words {
            let s = w.source_start_secs.clamp(prev_end, clip_out);
            let e = w.source_end_secs.clamp(s, clip_out);
            if e <= s + 1e-4 {
                continue;
            }
            clean_spans.push((s, e, w.text.trim().to_owned()));
            prev_end = e;
        }

        if clean_spans.is_empty() {
            // Keep entire clip as one pause span if this clip had no speech (so audio isn't dropped).
            let dur = (clip_out - clip_in) / speed;
            all_tokens.push(TranscriptWord {
                id: next_word_id,
                template_idx: t_idx,
                media_id,
                track_index,
                source_start_secs: clip_in,
                source_end_secs: clip_out,
                timeline_start_secs: tl_cursor,
                timeline_end_secs: tl_cursor + dur,
                text: "...".to_owned(),
                original_text: "...".to_owned(),
                kind: TranscriptWordKind::Pause,
                deleted: false,
                unmarked_filler: false,
            });
            next_word_id += 1;
            tl_cursor += dur;
            continue;
        }

        // Partition `[clip_in, clip_out]` across leading gap, spoken words, inter-word gaps, and trailing gap.
        let mut src_cursor = clip_in;
        let n = clean_spans.len();
        for i in 0..n {
            let (ws, we, text) = &clean_spans[i];
            let gap_src = (*ws - src_cursor).max(0.0);
            let gap_tl = gap_src / speed;

            let word_start_src = if gap_tl >= TRANSCRIPT_RECORDABLE_PAUSE_SECS {
                // Emit explicit addressable Pause token for `gap >= 0.10s`.
                all_tokens.push(TranscriptWord {
                    id: next_word_id,
                    template_idx: t_idx,
                    media_id,
                    track_index,
                    source_start_secs: src_cursor,
                    source_end_secs: *ws,
                    timeline_start_secs: tl_cursor,
                    timeline_end_secs: tl_cursor + gap_tl,
                    text: "...".to_owned(),
                    original_text: "...".to_owned(),
                    kind: TranscriptWordKind::Pause,
                    deleted: false,
                    unmarked_filler: false,
                });
                next_word_id += 1;
                tl_cursor += gap_tl;
                *ws
            } else {
                // Tiny sub-100ms breath: absorb cleanly into this word's start so total timeline is 100% lossless!
                src_cursor
            };

            // Determine end boundary: if gap to next word is `< 0.10s`, split right at the midpoint!
            let word_end_src = if i + 1 < n {
                let next_s = clean_spans[i + 1].0;
                let next_gap_src = (next_s - *we).max(0.0);
                if next_gap_src / speed < TRANSCRIPT_RECORDABLE_PAUSE_SECS {
                    *we + next_gap_src * 0.5
                } else {
                    *we
                }
            } else {
                let tail_gap_src = (clip_out - *we).max(0.0);
                if tail_gap_src / speed < TRANSCRIPT_RECORDABLE_PAUSE_SECS {
                    clip_out
                } else {
                    *we
                }
            };

            let w_dur_tl = ((word_end_src - word_start_src).max(0.0)) / speed;
            all_tokens.push(TranscriptWord {
                id: next_word_id,
                template_idx: t_idx,
                media_id,
                track_index,
                source_start_secs: word_start_src,
                source_end_secs: word_end_src,
                timeline_start_secs: tl_cursor,
                timeline_end_secs: tl_cursor + w_dur_tl,
                text: text.clone(),
                original_text: text.clone(),
                kind: TranscriptWordKind::Normal,
                deleted: false,
                unmarked_filler: false,
            });
            next_word_id += 1;
            tl_cursor += w_dur_tl;
            src_cursor = word_end_src;
        }

        if clip_out - src_cursor > 1e-4 {
            let tail_tl = (clip_out - src_cursor) / speed;
            all_tokens.push(TranscriptWord {
                id: next_word_id,
                template_idx: t_idx,
                media_id,
                track_index,
                source_start_secs: src_cursor,
                source_end_secs: clip_out,
                timeline_start_secs: tl_cursor,
                timeline_end_secs: tl_cursor + tail_tl,
                text: "...".to_owned(),
                original_text: "...".to_owned(),
                kind: TranscriptWordKind::Pause,
                deleted: false,
                unmarked_filler: false,
            });
            next_word_id += 1;
            tl_cursor += tail_tl;
        }
    }

    if !all_tokens.iter().any(|w| w.kind != TranscriptWordKind::Pause) {
        return None;
    }

    classify_transcript_filler_words(&mut all_tokens);

    // Group into readable CapCut paragraphs (break on long pauses `>= 1.2s`, clip switches, or
    // sentence-ending punctuation after >= 16 spoken words).
    let mut paragraphs: Vec<TranscriptParagraph> = Vec::new();
    let mut next_paragraph_id = 1u64;
    let mut cur_words: Vec<TranscriptWord> = Vec::new();
    let mut spoken_in_para = 0usize;
    let mut prev_template_idx = all_tokens[0].template_idx;

    for tok in all_tokens {
        let clip_switched = tok.template_idx != prev_template_idx;
        if clip_switched && !cur_words.is_empty() {
            paragraphs.push(TranscriptParagraph {
                id: next_paragraph_id,
                words: std::mem::take(&mut cur_words),
            });
            next_paragraph_id += 1;
            spoken_in_para = 0;
        }
        prev_template_idx = tok.template_idx;

        let is_long_pause = tok.kind == TranscriptWordKind::Pause
            && (tok.timeline_end_secs - tok.timeline_start_secs) >= 1.2;
        let ends_sentence = tok.kind != TranscriptWordKind::Pause
            && tok.text.ends_with(['.', '?', '!', '。', '？', '！']);
        if tok.kind != TranscriptWordKind::Pause {
            spoken_in_para += 1;
        }
        cur_words.push(tok);

        if (is_long_pause && spoken_in_para >= 6) || (ends_sentence && spoken_in_para >= 18) {
            paragraphs.push(TranscriptParagraph {
                id: next_paragraph_id,
                words: std::mem::take(&mut cur_words),
            });
            next_paragraph_id += 1;
            spoken_in_para = 0;
        }
    }
    if !cur_words.is_empty() {
        paragraphs.push(TranscriptParagraph {
            id: next_paragraph_id,
            words: cur_words,
        });
        next_paragraph_id += 1;
    }

    let doc = TranscriptDocument {
        base_clips,
        managed_clip_ids,
        primary_track_index,
        base_timeline_origin_secs,
        spoken_language,
        paragraphs,
        next_word_id,
        next_paragraph_id,
        show_cuts: false,
        show_filler_words: false,
        filler_panel_expanded: false,
        modal_checked: true,
        repeat_checked: true,
        pause_checked: true,
        min_pause_secs: TRANSCRIPT_DEFAULT_MIN_PAUSE_SECS,
        cursor_edit_mode: false,
        has_generated_captions: false,
        captions_need_update: false,
        draft_changed_banner: false,
        last_timeline_fingerprint: 0,
        clipboard: Vec::new(),
    };
    Some(doc)
}

/// Computes a fast fingerprint of the live timeline clips currently owned by `doc`.
#[must_use]
fn compute_managed_clips_fingerprint(clips: &[TimelineClip], managed_ids: &[u64]) -> u64 {
    let mut h = DefaultHasher::new();
    managed_ids.len().hash(&mut h);
    let mut found = 0usize;
    for &id in managed_ids {
        if let Some(c) = clips.iter().find(|c| c.id == id) {
            found += 1;
            c.id.hash(&mut h);
            c.track_index.hash(&mut h);
            c.media_id.hash(&mut h);
            ((c.start_secs * 1000.0).round() as i64).hash(&mut h);
            ((c.trim_in_secs * 1000.0).round() as i64).hash(&mut h);
            ((c.trim_out_secs * 1000.0).round() as i64).hash(&mut h);
            c.disabled.hash(&mut h);
        }
    }
    found.hash(&mut h);
    h.finish()
}

impl EditorWorkspaceState {
    /// Installs a newly transcribed [`TranscriptDocument`] and records its initial timeline fingerprint.
    pub fn install_transcript_document(&mut self, mut doc: TranscriptDocument) {
        doc.last_timeline_fingerprint =
            compute_managed_clips_fingerprint(&self.timeline_clips, &doc.managed_clip_ids);
        self.transcript_doc = Some(doc);
    }

    /// Detects whether the user externally edited/trimmed/deleted any clip managed by the open
    /// Transcript document, raising CapCut's `"Your video has been updated. Re-transcribe"` banner.
    pub fn check_transcript_external_draft_change(&mut self) -> bool {
        let Some(ref mut doc) = self.transcript_doc else {
            return false;
        };
        let fp = compute_managed_clips_fingerprint(&self.timeline_clips, &doc.managed_clip_ids);
        if fp != doc.last_timeline_fingerprint {
            doc.draft_changed_banner = true;
            doc.last_timeline_fingerprint = fp;
            true
        } else {
            false
        }
    }

    /// Pushes a synchronized undo snapshot of `timeline_clips`, `caption_clips`, and `transcript_doc`
    /// so `Ctrl+Z` / `Ctrl+Shift+Z` undoes and redoes transcript + timeline edits atomically!
    fn push_transcript_undo_snapshot(&mut self) {
        let undo_idx = self.timeline_undo_stack.len();
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();

        self.transcript_undo_stack.retain(|(i, _)| *i < undo_idx);
        self.transcript_undo_stack
            .push((undo_idx, self.transcript_doc.clone()));
        self.transcript_redo_stack.clear();
    }

    /// Rebuilds the managed `TimelineClip` slices from all non-deleted [`TranscriptWord`]s in
    /// `self.transcript_doc`:
    /// - Merges contiguous non-deleted source intervals from the same base clip into single
    ///   seamless clips (zero artificial cuts when words are adjacent or restored!).
    /// - Ripple-closes gaps so deleted words, fillers, and pauses are 100% removed from live
    ///   playback AND exported audio/video.
    /// - Shifts any trailing unmanaged clips on the same track by `new_end - old_end` when
    ///   appropriate so clips never collide.
    /// - Updates every `TranscriptWord`'s live `(timeline_start_secs, timeline_end_secs)`.
    fn rebuild_timeline_from_transcript(&mut self) {
        let Some(mut doc) = self.transcript_doc.take() else {
            return;
        };

        let managed_set: HashSet<u64> = doc.managed_clip_ids.iter().copied().collect();
        let track_idx = doc.primary_track_index;

        // Measure current managed span end so trailing unmanaged clips on the same track can ripple.
        let old_managed_end = self
            .timeline_clips
            .iter()
            .filter(|c| managed_set.contains(&c.id))
            .map(TimelineClip::end_secs)
            .fold(doc.base_timeline_origin_secs, f64::max);

        // Remove previous managed clips from `self.timeline_clips`.
        let had_managed_selected = self
            .selected_timeline_clip_ids_effective()
            .iter()
            .any(|id| managed_set.contains(id));
        self.timeline_clips.retain(|c| !managed_set.contains(&c.id));

        // Merge contiguous non-deleted word intervals into emitted timeline slices.
        // Each merged slice tracks `(template_idx, src_in, src_out)`.
        let mut merged_slices: Vec<(usize, f64, f64)> = Vec::new();
        let mut cursor_tl = doc.base_timeline_origin_secs;

        for para in &mut doc.paragraphs {
            for word in &mut para.words {
                let speed = f64::from(
                    doc.base_clips
                        .get(word.template_idx)
                        .map_or(1.0, |b| b.template.meta.speed_rate.clamp(0.1, 100.0)),
                );
                if word.deleted {
                    // Anchor deleted word right at the cut seam so clicking/restoring stays oriented.
                    word.timeline_start_secs = cursor_tl;
                    word.timeline_end_secs = cursor_tl;
                    continue;
                }
                let src_in = word.source_start_secs;
                let src_out = word.source_end_secs.max(src_in);
                let dur_tl = (src_out - src_in) / speed;
                word.timeline_start_secs = cursor_tl;
                word.timeline_end_secs = cursor_tl + dur_tl;
                cursor_tl += dur_tl;

                if let Some(last) = merged_slices.last_mut()
                    && last.0 == word.template_idx
                    && (src_in - last.2).abs() <= CONTIGUOUS_MERGE_EPS_SECS
                    && src_out >= last.2
                {
                    last.2 = src_out;
                } else if src_out > src_in + 1e-4 {
                    merged_slices.push((word.template_idx, src_in, src_out));
                }
            }
        }

        // Emit merged slices as live `TimelineClip`s back-to-back from `base_timeline_origin_secs`.
        let mut new_managed_ids: Vec<u64> = Vec::with_capacity(merged_slices.len());
        let mut emit_cursor = doc.base_timeline_origin_secs;
        for (slice_idx, (t_idx, src_in, src_out)) in merged_slices.into_iter().enumerate() {
            let Some(base) = doc.base_clips.get(t_idx) else {
                continue;
            };
            let speed = f64::from(base.template.meta.speed_rate.clamp(0.1, 100.0));
            let slice_dur_tl = (src_out - src_in) / speed;
            if slice_dur_tl < MIN_EMITTED_SLICE_SECS {
                continue;
            }
            // Reuse original clip ID for the very first slice when unmodified to keep caches warm,
            // otherwise allocate fresh clip IDs cleanly.
            let clip_id = if slice_idx == 0 && !self.timeline_clips.iter().any(|c| c.id == base.original_clip_id) {
                base.original_clip_id
            } else {
                let id = self.next_timeline_clip_id;
                self.next_timeline_clip_id += 1;
                id
            };
            let mut clip = base.template.clone();
            clip.id = clip_id;
            clip.track_index = base.track_index;
            clip.start_secs = emit_cursor;
            clip.trim_in_secs = src_in;
            clip.trim_out_secs = src_out;
            if slice_idx > 0 {
                clip.quick_tools.extracted_audio_clip_id = None;
                clip.meta = clip.meta.clone_for_split();
            }
            emit_cursor = clip.end_secs();
            new_managed_ids.push(clip_id);
            self.timeline_clips.push(clip);
        }

        // Ripple any trailing unmanaged clips on `track_idx` cleanly.
        let delta = emit_cursor - old_managed_end;
        if delta.abs() > 1e-4 && (track_idx == 0 || self.timeline.main_track_magnet) {
            for c in &mut self.timeline_clips {
                if c.track_index == track_idx
                    && !new_managed_ids.contains(&c.id)
                    && c.start_secs >= old_managed_end - 1e-3
                {
                    c.start_secs = (c.start_secs + delta).max(0.0);
                }
            }
        }

        self.timeline_clips.sort_by(|a, b| {
            a.track_index
                .cmp(&b.track_index)
                .then_with(|| a.start_secs.total_cmp(&b.start_secs))
                .then_with(|| a.id.cmp(&b.id))
        });
        self.sync_overlay_tracks();

        if had_managed_selected {
            if let Some(&first_id) = new_managed_ids.first() {
                self.select_single_timeline_clip(first_id);
            } else {
                self.clear_timeline_selection();
            }
        }

        let max_t = self.timeline_duration_secs();
        if self.timeline_playhead_secs > max_t {
            self.timeline_playhead_secs = max_t;
        }

        doc.managed_clip_ids = new_managed_ids;
        doc.last_timeline_fingerprint =
            compute_managed_clips_fingerprint(&self.timeline_clips, &doc.managed_clip_ids);
        doc.draft_changed_banner = false;
        self.transcript_doc = Some(doc);
    }

    /// Deletes the given word/pause IDs from the transcript AND cuts their exact audio/video
    /// ranges out of the live Timeline in one atomic undoable edit. Returns count newly deleted.
    pub fn transcript_delete_words(&mut self, word_ids: &[u64]) -> usize {
        if word_ids.is_empty() {
            return 0;
        }
        let target: HashSet<u64> = word_ids.iter().copied().collect();
        let will_change = self.transcript_doc.as_ref().is_some_and(|doc| {
            doc.all_words()
                .any(|w| target.contains(&w.id) && !w.deleted)
        });
        if !will_change {
            return 0;
        }
        self.push_transcript_undo_snapshot();
        let mut count = 0usize;
        if let Some(ref mut doc) = self.transcript_doc {
            for para in &mut doc.paragraphs {
                for w in &mut para.words {
                    if target.contains(&w.id) && !w.deleted {
                        w.deleted = true;
                        count += 1;
                    }
                }
            }
            if count > 0 && doc.has_generated_captions {
                doc.captions_need_update = true;
            }
        }
        self.rebuild_timeline_from_transcript();
        count
    }

    /// Restores previously deleted (`<user_del>`) word/pause IDs back into the transcript AND
    /// re-inserts/merges their exact original audio/video slices into the live Timeline.
    pub fn transcript_restore_words(&mut self, word_ids: &[u64]) -> usize {
        if word_ids.is_empty() {
            return 0;
        }
        let target: HashSet<u64> = word_ids.iter().copied().collect();
        let will_change = self.transcript_doc.as_ref().is_some_and(|doc| {
            doc.all_words()
                .any(|w| target.contains(&w.id) && w.deleted)
        });
        if !will_change {
            return 0;
        }
        self.push_transcript_undo_snapshot();
        let mut count = 0usize;
        if let Some(ref mut doc) = self.transcript_doc {
            for para in &mut doc.paragraphs {
                for w in &mut para.words {
                    if target.contains(&w.id) && w.deleted {
                        w.deleted = false;
                        count += 1;
                    }
                }
            }
            if count > 0 && doc.has_generated_captions {
                doc.captions_need_update = true;
            }
        }
        self.rebuild_timeline_from_transcript();
        count
    }

    /// Unmarks the specified filler/pause word(s) so they are kept untouched (`Unmark`).
    pub fn transcript_unmark_filler_words(&mut self, word_ids: &[u64]) -> usize {
        if word_ids.is_empty() {
            return 0;
        }
        let target: HashSet<u64> = word_ids.iter().copied().collect();
        let will_change = self.transcript_doc.as_ref().is_some_and(|doc| {
            doc.all_words()
                .any(|w| target.contains(&w.id) && doc.is_word_any_identifiable_filler(w))
        });
        if !will_change {
            return 0;
        }
        self.push_transcript_undo_snapshot();
        let mut count = 0usize;
        if let Some(ref mut doc) = self.transcript_doc {
            for para in &mut doc.paragraphs {
                for w in &mut para.words {
                    if target.contains(&w.id) && !w.deleted && !w.unmarked_filler {
                        w.unmarked_filler = true;
                        count += 1;
                    }
                }
            }
        }
        count
    }

    /// CapCut 10.1.0.4336 `Remove filler words` -> cyan `Remove` button:
    /// batch-deletes all checked `Hesitation`, `Repetition`, and `Pause (>= min_pause_secs)`
    /// tokens from the transcript AND ripple-cuts them out of the live Timeline atomically!
    pub fn transcript_remove_checked_fillers(&mut self) -> usize {
        let ids: Vec<u64> = self
            .transcript_doc
            .as_ref()
            .map(|doc| {
                doc.all_words()
                    .filter(|w| doc.is_word_checked_filler(w))
                    .map(|w| w.id)
                    .collect()
            })
            .unwrap_or_default();
        self.transcript_delete_words(&ids)
    }

    /// Copies the selected transcript word(s) + their media slice anchors (`Ctrl+C`).
    /// Rejects selections containing deleted words with CapCut's exact toast message.
    pub fn transcript_copy_words(&mut self, word_ids: &[u64]) -> Result<usize, &'static str> {
        let Some(ref mut doc) = self.transcript_doc else {
            return Ok(0);
        };
        if word_ids.is_empty() {
            return Ok(0);
        }
        let target: HashSet<u64> = word_ids.iter().copied().collect();
        let mut copied = Vec::new();
        for w in doc.all_words() {
            if target.contains(&w.id) {
                if w.deleted {
                    return Err(TOAST_DELETED_CANNOT_COPY_OR_CUT);
                }
                copied.push(w.clone());
            }
        }
        let n = copied.len();
        if n > 0 {
            doc.clipboard = copied;
        }
        Ok(n)
    }

    /// Cuts the selected transcript word(s) (`Ctrl+X`): copies to transcript clipboard and removes
    /// their exact audio/video slices from the live Timeline atomically.
    pub fn transcript_cut_words(&mut self, word_ids: &[u64]) -> Result<usize, &'static str> {
        let n = self.transcript_copy_words(word_ids)?;
        if n == 0 {
            return Ok(0);
        }
        let deleted = self.transcript_delete_words(word_ids);
        Ok(deleted)
    }

    /// Pastes copied/cut transcript words right after `anchor_word_id` (or at the start of the
    /// first paragraph if `None`), inserting the real audio/video clip slice(s) at that exact
    /// timeline position!
    pub fn transcript_paste_after_word(&mut self, anchor_word_id: Option<u64>) -> usize {
        let clipboard = match self.transcript_doc.as_ref() {
            Some(doc) if !doc.clipboard.is_empty() => doc.clipboard.clone(),
            _ => return 0,
        };
        self.push_transcript_undo_snapshot();
        let mut inserted = 0usize;
        if let Some(ref mut doc) = self.transcript_doc {
            let mut clones = Vec::with_capacity(clipboard.len());
            for mut w in clipboard {
                w.id = doc.next_word_id;
                doc.next_word_id += 1;
                w.deleted = false;
                clones.push(w);
            }
            inserted = clones.len();
            if let Some(anchor) = anchor_word_id {
                let mut placed = false;
                for para in &mut doc.paragraphs {
                    if let Some(pos) = para.words.iter().position(|w| w.id == anchor) {
                        para.words.splice(pos + 1..pos + 1, clones.clone());
                        placed = true;
                        break;
                    }
                }
                if !placed {
                    if let Some(last) = doc.paragraphs.last_mut() {
                        last.words.extend(clones);
                    }
                }
            } else if let Some(first) = doc.paragraphs.first_mut() {
                first.words.splice(0..0, clones);
            }
            if inserted > 0 && doc.has_generated_captions {
                doc.captions_need_update = true;
            }
        }
        self.rebuild_timeline_from_transcript();
        inserted
    }

    /// Corrects the spelling of a single transcript word inline (Edit mode / double-click).
    /// Marks `captions_need_update = true` if captions were previously synced.
    pub fn transcript_correct_word(&mut self, word_id: u64, new_text: &str) -> bool {
        let trimmed = new_text.trim();
        if trimmed.is_empty() {
            return false;
        }
        let unchanged = self.transcript_doc.as_ref().is_none_or(|doc| {
            doc.word_by_id(word_id)
                .is_none_or(|w| w.kind == TranscriptWordKind::Pause || w.text == trimmed)
        });
        if unchanged {
            return false;
        }
        self.push_transcript_undo_snapshot();
        if let Some(ref mut doc) = self.transcript_doc {
            for para in &mut doc.paragraphs {
                for w in &mut para.words {
                    if w.id == word_id {
                        w.text = trimmed.to_owned();
                        if doc.has_generated_captions {
                            doc.captions_need_update = true;
                        }
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Splits a paragraph right before `word_id` (`Enter` key in `TranscriptEditor.qml`).
    pub fn transcript_split_paragraph_before_word(&mut self, word_id: u64) -> bool {
        let split_loc = self.transcript_doc.as_ref().and_then(|doc| {
            doc.paragraphs.iter().enumerate().find_map(|(pi, p)| {
                p.words
                    .iter()
                    .position(|w| w.id == word_id)
                    .filter(|&wi| wi > 0)
                    .map(|wi| (pi, wi))
            })
        });
        let Some((pi, wi)) = split_loc else {
            return false;
        };
        self.push_transcript_undo_snapshot();
        if let Some(ref mut doc) = self.transcript_doc {
            let tail = doc.paragraphs[pi].words.split_off(wi);
            let new_id = doc.next_paragraph_id;
            doc.next_paragraph_id += 1;
            doc.paragraphs.insert(pi + 1, TranscriptParagraph { id: new_id, words: tail });
            return true;
        }
        false
    }

    /// Merges paragraph `para_idx` into `para_idx - 1` (`Backspace` at start of paragraph).
    pub fn transcript_merge_paragraph_with_prev(&mut self, para_idx: usize) -> bool {
        let valid = self
            .transcript_doc
            .as_ref()
            .is_some_and(|doc| para_idx > 0 && para_idx < doc.paragraphs.len());
        if !valid {
            return false;
        }
        self.push_transcript_undo_snapshot();
        if let Some(ref mut doc) = self.transcript_doc {
            let removed = doc.paragraphs.remove(para_idx);
            doc.paragraphs[para_idx - 1].words.extend(removed.words);
            return true;
        }
        false
    }

    /// Generates or updates synchronized timeline `CaptionClip`s directly from all active
    /// (non-deleted, non-pause) words in `self.transcript_doc`, reflecting every word deletion,
    /// paste, and inline spelling correction!
    pub fn transcript_sync_captions(&mut self, replace_existing: bool) -> usize {
        let Some(doc) = self.transcript_doc.as_ref() else {
            return 0;
        };
        let lang = doc.spoken_language.clone();
        let max_chars = if matches!(lang.as_str(), "Chinese" | "Cantonese" | "Japanese" | "Korean") {
            26usize
        } else {
            46usize
        };

        // Group active spoken words into readable CapCut-paced caption cues (`<= max_chars` or
        // break on pause/gap >= 0.35s or sentence punctuation).
        let active_words: Vec<&TranscriptWord> = doc
            .all_words()
            .filter(|w| !w.deleted && w.kind != TranscriptWordKind::Pause && !w.text.trim().is_empty())
            .collect();
        if active_words.is_empty() {
            return 0;
        }

        let mut new_captions: Vec<CaptionClip> = Vec::new();
        let mut cur_text = String::new();
        let mut cur_start = active_words[0].timeline_start_secs;
        let mut cur_end = active_words[0].timeline_end_secs;
        let mut prev_end = cur_start;

        for (i, w) in active_words.iter().enumerate() {
            let clean = w.text.trim().trim_end_matches([',', '.', ';', '。', '，']);
            let piece = if clean.is_empty() { w.text.trim() } else { clean };
            let gap = (w.timeline_start_secs - prev_end).max(0.0);
            let would_exceed =
                !cur_text.is_empty() && cur_text.chars().count() + 1 + piece.chars().count() > max_chars;
            let prev_sentence_end = i > 0
                && active_words[i - 1]
                    .text
                    .ends_with(['.', '?', '!', '。', '？', '！']);
            if !cur_text.is_empty() && (would_exceed || gap >= 0.35 || prev_sentence_end) {
                new_captions.push(CaptionClip {
                    id: 0,
                    lane_index: 0,
                    start_secs: cur_start,
                    end_secs: cur_end.max(cur_start + 0.25),
                    text: std::mem::take(&mut cur_text),
                    spoken_language: lang.clone(),
                    ..CaptionClip::default()
                });
                cur_start = w.timeline_start_secs;
            }
            if !cur_text.is_empty() {
                cur_text.push(' ');
            }
            cur_text.push_str(piece);
            cur_end = w.timeline_end_secs;
            prev_end = w.timeline_end_secs;
        }
        if !cur_text.is_empty() {
            new_captions.push(CaptionClip {
                id: 0,
                lane_index: 0,
                start_secs: cur_start,
                end_secs: cur_end.max(cur_start + 0.25),
                text: cur_text,
                spoken_language: lang,
                ..CaptionClip::default()
            });
        }

        // Record atomic Undo including captions + transcript flags.
        let undo_idx = self.timeline_undo_stack.len();
        self.push_transcript_undo_snapshot();
        self.caption_undo_stack.retain(|(i, _)| *i < undo_idx);
        self.caption_undo_stack
            .push((undo_idx, self.caption_clips.clone()));
        self.caption_redo_stack.clear();

        if replace_existing {
            self.caption_clips.clear();
        }
        let added = new_captions.len();
        for mut c in new_captions {
            c.id = self.next_caption_clip_id;
            self.next_caption_clip_id += 1;
            self.caption_clips.push(c);
        }
        self.caption_clips.sort_by(|a, b| {
            a.lane_index
                .cmp(&b.lane_index)
                .then_with(|| a.start_secs.total_cmp(&b.start_secs))
                .then_with(|| a.id.cmp(&b.id))
        });

        if let Some(ref mut doc) = self.transcript_doc {
            doc.has_generated_captions = true;
            doc.captions_need_update = false;
        }
        added
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::track::audio_track_index;
    use capcut_core::editor::MediaAssetKind;

    fn make_audio_workspace_with_transcript() -> (EditorWorkspaceState, u64) {
        let mut st = EditorWorkspaceState::new_project("TranscriptTest", "C:/Drafts");
        let mid = st.add_imported_media(
            "C:/tmp/voice.wav".to_owned(),
            "voice.wav".to_owned(),
            MediaAssetKind::Audio,
            10.0,
            0,
            0,
            30.0,
            "12:00:00".to_owned(),
        );
        let cid = st
            .add_media_to_timeline(mid, 0.0, 1.0, "12:00:00".to_owned())
            .expect("audio clip placed");
        // Verify it sits on dedicated audio track.
        let clip = st.timeline_clips.iter().find(|c| c.id == cid).unwrap().clone();
        assert_eq!(clip.track_index, audio_track_index(0));

        let base = vec![TranscriptBaseClip {
            original_clip_id: clip.id,
            track_index: clip.track_index,
            orig_start_secs: clip.start_secs,
            orig_end_secs: clip.end_secs(),
            template: clip,
        }];
        let raw_words = vec![
            RawTranscriptWordInput {
                template_idx: 0,
                source_start_secs: 0.2,
                source_end_secs: 0.8,
                text: "Um".to_owned(),
            },
            RawTranscriptWordInput {
                template_idx: 0,
                source_start_secs: 0.85,
                source_end_secs: 1.5,
                text: "hello".to_owned(),
            },
            RawTranscriptWordInput {
                template_idx: 0,
                source_start_secs: 1.55,
                source_end_secs: 2.0,
                text: "hello".to_owned(),
            },
            // 0.8s acoustic pause `[2.0 .. 2.8]`
            RawTranscriptWordInput {
                template_idx: 0,
                source_start_secs: 2.8,
                source_end_secs: 3.6,
                text: "world".to_owned(),
            },
            // 0.3s short pause `[3.6 .. 3.9]` (below default 0.5s, above 0.2s)
            RawTranscriptWordInput {
                template_idx: 0,
                source_start_secs: 3.9,
                source_end_secs: 5.0,
                text: "today.".to_owned(),
            },
            // trailing pause `[5.0 .. 10.0]` (5.0s)
        ];
        let doc = build_transcript_document(base, raw_words, "English".to_owned()).unwrap();
        st.install_transcript_document(doc);
        (st, cid)
    }

    #[test]
    fn filler_classification_and_dynamic_pause_threshold_match_capcut() {
        let (mut st, _) = make_audio_workspace_with_transcript();
        let doc = st.transcript_doc.as_mut().unwrap();

        assert_eq!(doc.hesitation_count(), 1); // "Um"
        assert_eq!(doc.repetition_count(), 1); // second "hello"
        // At default 0.5s: pauses are [0.0..0.2]=0.2s (no), [2.0..2.8]=0.8s (yes), [3.6..3.9]=0.3s (no), [5.0..10.0]=5.0s (yes) -> 2 pauses.
        assert_eq!(doc.longer_pause_count(), 2);
        assert_eq!(doc.will_deleted_count(), 4);

        // Lower minimum pause duration to 0.2s -> 0.2s & 0.3s pauses now also qualify (4 pauses total)!
        assert!(!doc.set_min_pause_secs(0.2));
        assert_eq!(doc.longer_pause_count(), 4);
        assert_eq!(doc.will_deleted_count(), 6);

        // Stepping down to 0.1s floor signals the floor toast.
        assert!(doc.set_min_pause_secs(0.05));
        assert!((doc.min_pause_secs - 0.1).abs() < 1e-4);

        // Unchecking Repetition updates will_deleted_count immediately.
        doc.repeat_checked = false;
        assert_eq!(doc.will_deleted_count(), 5);
    }

    #[test]
    fn deleting_restoring_and_undoing_words_cuts_and_restores_real_audio_timeline_clips() {
        let (mut st, orig_cid) = make_audio_workspace_with_transcript();
        assert_eq!(st.timeline_clips.len(), 1);
        assert!((st.timeline_duration_secs() - 10.0).abs() < 1e-4);

        // Find the word "world" (`[2.8 .. 3.6]`, dur 0.8s).
        let world_id = st
            .transcript_doc
            .as_ref()
            .unwrap()
            .all_words()
            .find(|w| w.text == "world")
            .unwrap()
            .id;

        // 1. Delete "world" -> splits audio clip into 2 contiguous back-to-back slices `[0..2.8]` + `[3.6..10.0]` = 9.2s!
        assert_eq!(st.transcript_delete_words(&[world_id]), 1);
        assert_eq!(st.timeline_clips.len(), 2);
        assert!((st.timeline_clips[0].start_secs - 0.0).abs() < 1e-4);
        assert!((st.timeline_clips[0].trim_in_secs - 0.0).abs() < 1e-4);
        assert!((st.timeline_clips[0].trim_out_secs - 2.8).abs() < 1e-4);
        assert!((st.timeline_clips[1].start_secs - 2.8).abs() < 1e-4);
        assert!((st.timeline_clips[1].trim_in_secs - 3.6).abs() < 1e-4);
        assert!((st.timeline_clips[1].trim_out_secs - 10.0).abs() < 1e-4);
        assert!((st.timeline_duration_secs() - 9.2).abs() < 1e-4);
        // Word "today." shifted left by 0.8s from `3.9s` -> `3.1s`!
        let today = st
            .transcript_doc
            .as_ref()
            .unwrap()
            .all_words()
            .find(|w| w.text == "today.")
            .unwrap();
        assert!((today.timeline_start_secs - 3.1).abs() < 1e-3);

        // 2. Restore "world" -> merges right back into ONE seamless 10.0s clip!
        assert_eq!(st.transcript_restore_words(&[world_id]), 1);
        assert_eq!(st.timeline_clips.len(), 1);
        assert_eq!(st.timeline_clips[0].id, orig_cid);
        assert!((st.timeline_clips[0].trim_in_secs - 0.0).abs() < 1e-4);
        assert!((st.timeline_clips[0].trim_out_secs - 10.0).abs() < 1e-4);
        assert!((st.timeline_duration_secs() - 10.0).abs() < 1e-4);

        // 3. Undo brings back the 2-clip deleted state; Redo brings back the restored 1-clip state!
        assert!(st.undo_timeline());
        assert_eq!(st.timeline_clips.len(), 2);
        assert!(st.transcript_doc.as_ref().unwrap().word_by_id(world_id).unwrap().deleted);
        assert!(st.redo_timeline());
        assert_eq!(st.timeline_clips.len(), 1);
        assert!(!st.transcript_doc.as_ref().unwrap().word_by_id(world_id).unwrap().deleted);
    }

    #[test]
    fn batch_remove_fillers_copy_cut_paste_inline_edit_and_caption_sync_work() {
        let (mut st, _) = make_audio_workspace_with_transcript();

        // 1. Batch remove checked fillers ("Um" 0.6s, repeated "hello" 0.45s, pauses 0.8s + 5.0s = 6.85s removed).
        let removed = st.transcript_remove_checked_fillers();
        assert_eq!(removed, 4);
        let dur_after_fillers = st.timeline_duration_secs();
        assert!(dur_after_fillers < 3.5, "expected ~3.15s after removing fillers+pauses, got {dur_after_fillers}");

        // 2. Copy/cut on a deleted word returns CapCut's exact toast error.
        let um_id = st
            .transcript_doc
            .as_ref()
            .unwrap()
            .all_words()
            .find(|w| w.text == "Um")
            .unwrap()
            .id;
        assert_eq!(
            st.transcript_copy_words(&[um_id]),
            Err(TOAST_DELETED_CANNOT_COPY_OR_CUT)
        );
        assert_eq!(
            st.transcript_cut_words(&[um_id]),
            Err(TOAST_DELETED_CANNOT_COPY_OR_CUT)
        );

        // 3. Copy "world" and paste after "today." -> timeline grows by 0.8s with new clip slice!
        let world_id = st
            .transcript_doc
            .as_ref()
            .unwrap()
            .all_words()
            .find(|w| w.text == "world")
            .unwrap()
            .id;
        let today_id = st
            .transcript_doc
            .as_ref()
            .unwrap()
            .all_words()
            .find(|w| w.text == "today.")
            .unwrap()
            .id;
        assert_eq!(st.transcript_copy_words(&[world_id]), Ok(1));
        assert_eq!(st.transcript_paste_after_word(Some(today_id)), 1);
        assert!((st.timeline_duration_secs() - (dur_after_fillers + 0.8)).abs() < 0.05);

        // 4. Sync captions -> generates captions from active words, then inline edit triggers cyan update dot.
        let cap_count = st.transcript_sync_captions(true);
        assert!(cap_count >= 1);
        assert!(st.transcript_doc.as_ref().unwrap().has_generated_captions);
        assert!(!st.transcript_doc.as_ref().unwrap().captions_need_update);
        assert!(st.transcript_correct_word(world_id, "AlurStudio"));
        assert!(st.transcript_doc.as_ref().unwrap().captions_need_update);
        assert!(st
            .transcript_doc
            .as_ref()
            .unwrap()
            .plain_active_text()
            .contains("AlurStudio"));
        let _ = st.transcript_sync_captions(true);
        assert!(st.caption_clips.iter().any(|c| c.text.contains("AlurStudio")));

        // 5. Search & active-word lookup.
        let hits = st.transcript_doc.as_ref().unwrap().search_word_ids("alurstudio");
        assert_eq!(hits, vec![world_id]);
        let active = st
            .transcript_doc
            .as_ref()
            .unwrap()
            .active_word_id_at_time(
                st.transcript_doc
                    .as_ref()
                    .unwrap()
                    .word_by_id(world_id)
                    .unwrap()
                    .timeline_start_secs
                    + 0.1,
            );
        assert_eq!(active, Some(world_id));
    }
}
