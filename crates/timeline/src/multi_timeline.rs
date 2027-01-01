//! CapCut Desktop `10.1.0.4336` Multi-Timeline domain model (`MainTimelineManagerModel` +
//! `MainTimelineDockerViewModel` + `MainTimelineTabItem.qml`, verified via REA against
//! `VECreator.dll`).
//!
//! Each project starts with a single pinned timeline (`"Timeline 01"`). Clicking `+`
//! (`addMultiTimelineCmd`, tooltip `"New timeline"`) creates a fresh empty timeline (`"Timeline 02"`,
//! ..., up to `MAX_PROJECT_TIMELINES = 50`, `VECreator.dll @ 0x18299c4e6`), reveals the `24px`
//! `tabCtrl` tab strip (`MainTimelineDocker.qml`), and focuses the new timeline while sharing the
//! project's Media bin, details, and presets.

use crate::clip::{CaptionClip, CaptionStyle, TimelineClip};
use crate::markers::TimelineMarker;
use crate::track::{
    AudioTrackHeaderState, AudioWaveformSize, MainTrackHeaderState, OverlayTrackHeaderState,
    TrackHeightMode,
};
use crate::transcript_edit::TranscriptDocument;
use crate::workspace::EditorWorkspaceState;

/// Exact CapCut `10.1.0.4336` hard limit per project (`VECreator.dll @ 0x18299c4e6`: `cmp rax, 0x32`).
pub const MAX_PROJECT_TIMELINES: usize = 50;

/// Exact CapCut `10.1.0.4336` `en.po` (`timeline_cnt_limit_error`) toast shown at 50 timelines.
pub const TOAST_MAX_TIMELINES_REACHED: &str = "Maximum timelines reached";

/// Exact CapCut `10.1.0.4336` `en.po` (`timeline_create`) tooltip and tab menu label.
pub const TIMELINE_CREATE_LABEL: &str = "New timeline";

/// Exact CapCut `10.1.0.4336` `en.po` (`timeline_rename`) tab menu label & modal title.
pub const TIMELINE_RENAME_LABEL: &str = "Rename";

/// Exact CapCut `10.1.0.4336` `en.po` (`timeline_pin`) tab menu label.
pub const TIMELINE_PIN_LABEL: &str = "Pin";

/// Exact CapCut `10.1.0.4336` `en.po` (`timeline_pin_toast`) help tooltip on `Pin`.
pub const TIMELINE_PIN_HELP_TIP: &str =
    "If you download a project from Space on mobile, only the pinned timeline will be downloaded.";

/// Exact CapCut `10.1.0.4336` `en.po` (`timeline_delete`) tab menu label.
pub const TIMELINE_DELETE_LABEL: &str = "Delete";

/// Exact CapCut `10.1.0.4336` `en.po` (`timeline_settings`) tab menu label.
pub const TIMELINE_SETTINGS_LABEL: &str = "Timeline settings";

/// Exact CapCut `10.1.0.4336` `en.po` (`timeline_delete_confirm_title`) modal heading.
pub const TIMELINE_DELETE_TITLE: &str = "Delete timeline?";

/// Exact CapCut `10.1.0.4336` `en.po` (`timeline_delete_confirm_cintent`) modal body.
pub const TIMELINE_DELETE_BODY: &str =
    "Everything on this timeline will be deleted. You can still find the clips in the media panel.";

/// Exact CapCut `10.1.0.4336` `en.po` (`pc_pay_credits_remind`) checkbox label.
pub const TIMELINE_DELETE_DONT_ASK_LABEL: &str = "Don't ask again";

/// Exact CapCut `10.1.0.4336` `en.po` (`pc_name_already_exists`) duplicate-name error.
pub const TIMELINE_RENAME_DUPLICATE_ERR: &str = "*Name already exists";

/// Maximum Unicode character length accepted when renaming a timeline tab.
pub const TIMELINE_NAME_MAX_CHARS: usize = 60;

/// Per-timeline sequence snapshot stored for every inactive timeline tab in a project.
/// The currently active timeline lives directly in `EditorWorkspaceState`'s top-level fields for
/// zero-overhead access by playback, rendering, inspector, export, and undo/redo paths.
#[derive(Debug, Clone, PartialEq)]
pub struct TimelineTabSnapshot {
    pub timeline_clips: Vec<TimelineClip>,
    pub next_timeline_clip_id: u64,
    pub selected_timeline_clip_id: Option<u64>,
    pub selected_timeline_clip_ids: Vec<u64>,
    pub caption_clips: Vec<CaptionClip>,
    pub next_caption_clip_id: u64,
    pub selected_caption_clip_id: Option<u64>,
    pub selected_caption_clip_ids: Vec<u64>,
    pub caption_track_hidden: bool,
    pub caption_track_locked: bool,
    pub caption_style: CaptionStyle,
    pub timeline_playhead_secs: f64,
    pub main_track: MainTrackHeaderState,
    pub overlay_tracks: Vec<OverlayTrackHeaderState>,
    pub audio_tracks: Vec<AudioTrackHeaderState>,
    pub timeline_markers: Vec<TimelineMarker>,
    pub next_marker_id: u64,
    pub next_marker_number: u64,
    pub next_marker_color_idx: u8,
    pub timeline_range_in: Option<f64>,
    pub timeline_range_out: Option<f64>,
    pub next_clip_group_id: u64,
    pub next_compound_idx: u64,
    pub next_multicam_idx: u64,
    pub prerendered_ranges: Vec<(f64, f64)>,
    pub transcript_doc: Option<TranscriptDocument>,
    pub timeline_undo_stack: Vec<Vec<TimelineClip>>,
    pub timeline_redo_stack: Vec<Vec<TimelineClip>>,
    pub caption_undo_stack: Vec<(usize, Vec<CaptionClip>)>,
    pub caption_redo_stack: Vec<(usize, Vec<CaptionClip>)>,
    pub marker_undo_stack: Vec<(usize, Vec<TimelineMarker>)>,
    pub marker_redo_stack: Vec<(usize, Vec<TimelineMarker>)>,
    pub transcript_undo_stack: Vec<(usize, Option<TranscriptDocument>)>,
    pub transcript_redo_stack: Vec<(usize, Option<TranscriptDocument>)>,
    pub zoom_level: f32,
    pub main_track_height_mode: TrackHeightMode,
    pub main_track_waveform_size: AudioWaveformSize,
    pub project_cover: Option<crate::cover::ProjectCoverConfig>,
    pub global_edits: [bool; 6],
    pub color_match_reference_path: Option<String>,
    pub global_volume_loudness_auto_ids: Vec<u64>,
    pub global_volume_denoise_auto_ids: Vec<u64>,
    pub global_voice_auto_ids: Vec<u64>,
    pub global_quality_enhance_auto_ids: Vec<u64>,
    pub global_quality_optical_flow_auto_ids: Vec<u64>,
}

impl Default for TimelineTabSnapshot {
    fn default() -> Self {
        Self {
            timeline_clips: Vec::new(),
            next_timeline_clip_id: 1,
            selected_timeline_clip_id: None,
            selected_timeline_clip_ids: Vec::new(),
            caption_clips: Vec::new(),
            next_caption_clip_id: 1,
            selected_caption_clip_id: None,
            selected_caption_clip_ids: Vec::new(),
            caption_track_hidden: false,
            caption_track_locked: false,
            caption_style: CaptionStyle::default(),
            timeline_playhead_secs: 0.0,
            main_track: MainTrackHeaderState::default(),
            overlay_tracks: Vec::new(),
            audio_tracks: Vec::new(),
            timeline_markers: Vec::new(),
            next_marker_id: 1,
            next_marker_number: 1,
            next_marker_color_idx: 0,
            timeline_range_in: None,
            timeline_range_out: None,
            next_clip_group_id: 1,
            next_compound_idx: 1,
            next_multicam_idx: 1,
            prerendered_ranges: Vec::new(),
            transcript_doc: None,
            timeline_undo_stack: Vec::new(),
            timeline_redo_stack: Vec::new(),
            caption_undo_stack: Vec::new(),
            caption_redo_stack: Vec::new(),
            marker_undo_stack: Vec::new(),
            marker_redo_stack: Vec::new(),
            transcript_undo_stack: Vec::new(),
            transcript_redo_stack: Vec::new(),
            zoom_level: 1.0,
            main_track_height_mode: TrackHeightMode::default(),
            main_track_waveform_size: AudioWaveformSize::default(),
            project_cover: None,
            global_edits: [false; 6],
            color_match_reference_path: None,
            global_volume_loudness_auto_ids: Vec::new(),
            global_volume_denoise_auto_ids: Vec::new(),
            global_voice_auto_ids: Vec::new(),
            global_quality_enhance_auto_ids: Vec::new(),
            global_quality_optical_flow_auto_ids: Vec::new(),
        }
    }
}

impl TimelineTabSnapshot {
    /// Returns `true` if this inactive timeline holds any clips, captions/text, or markers.
    #[must_use]
    pub fn has_content(&self) -> bool {
        !self.timeline_clips.is_empty()
            || !self.caption_clips.is_empty()
            || !self.timeline_markers.is_empty()
            || self.project_cover.is_some()
    }
}

/// Single timeline tab entry inside `MultiTimelineState` (`MainTimelineDockerViewModel`).
#[derive(Debug, Clone, PartialEq)]
pub struct TimelineTabEntry {
    pub id: u64,
    pub name: String,
    pub is_main: bool,
    /// `None` for the currently active timeline (whose live fields sit in `EditorWorkspaceState`),
    /// `Some(snapshot)` for every inactive timeline tab.
    pub snapshot: Option<TimelineTabSnapshot>,
}

/// Ordered multi-timeline tab registry for a project (`MainTimelineManagerModel`).
#[derive(Debug, Clone, PartialEq)]
pub struct MultiTimelineState {
    pub entries: Vec<TimelineTabEntry>,
    pub active_timeline_id: u64,
    pub next_timeline_id: u64,
}

impl Default for MultiTimelineState {
    fn default() -> Self {
        Self {
            entries: vec![TimelineTabEntry {
                id: 1,
                name: format_default_timeline_name(1),
                is_main: true,
                snapshot: None,
            }],
            active_timeline_id: 1,
            next_timeline_id: 2,
        }
    }
}

/// Formats CapCut `10.1.0.4336`'s exact zero-padded timeline name (`tr("timeline_default_name")
/// .arg(n, 2, 10, QChar('0'))`, `VECreator.dll @ 0x18256ae72..0x18256ae9e`).
#[must_use]
pub fn format_default_timeline_name(index_1based: usize) -> String {
    format!("Timeline {index_1based:02}")
}

/// Sanitizes an editable timeline name (strips control/newline characters and caps length).
#[must_use]
pub fn sanitize_timeline_name_input(raw: &str) -> String {
    raw.chars()
        .filter(|&c| !c.is_control())
        .take(TIMELINE_NAME_MAX_CHARS)
        .collect()
}

impl MultiTimelineState {
    /// Matches `MainTimelineDocker.qml` (`tabCtrl.visible: viewModel.isTabVisible`):
    /// hidden for single-timeline projects, shown as soon as 2+ timelines exist.
    #[must_use]
    pub fn is_tab_bar_visible(&self) -> bool {
        self.entries.len() > 1
    }

    /// Returns the lowest unused `"Timeline {:02}"` name (`Timeline 01`, `Timeline 02`, ...).
    #[must_use]
    pub fn next_default_timeline_name(&self) -> String {
        for n in 1..=(MAX_PROJECT_TIMELINES + 1) {
            let candidate = format_default_timeline_name(n);
            if !self
                .entries
                .iter()
                .any(|e| e.name.eq_ignore_ascii_case(&candidate))
            {
                return candidate;
            }
        }
        format_default_timeline_name(self.entries.len() + 1)
    }

    /// Returns `true` when `candidate` (trimmed) collides with another timeline tab's name.
    #[must_use]
    pub fn is_duplicate_name(&self, candidate: &str, exclude_id: u64) -> bool {
        let trimmed = candidate.trim();
        if trimmed.is_empty() {
            return false;
        }
        self.entries
            .iter()
            .any(|e| e.id != exclude_id && e.name.trim().eq_ignore_ascii_case(trimmed))
    }

    /// Returns the currently active timeline tab entry.
    #[must_use]
    pub fn active_entry(&self) -> Option<&TimelineTabEntry> {
        self.entries
            .iter()
            .find(|e| e.id == self.active_timeline_id)
            .or_else(|| self.entries.first())
    }

    /// Returns the 0-based index of the active timeline tab.
    #[must_use]
    pub fn active_index(&self) -> usize {
        self.entries
            .iter()
            .position(|e| e.id == self.active_timeline_id)
            .unwrap_or(0)
    }

    /// Ensures structural invariants after deserializing external/legacy JSON:
    /// at least 1 entry, valid `active_timeline_id`, `snapshot == None` on the active entry,
    /// exactly one `is_main` pinned entry, and `next_timeline_id` strictly above all IDs.
    pub fn normalize_invariants(&mut self) {
        if self.entries.is_empty() {
            *self = Self::default();
            return;
        }
        if !self.entries.iter().any(|e| e.id == self.active_timeline_id) {
            self.active_timeline_id = self.entries[0].id;
        }
        let active_id = self.active_timeline_id;
        let mut pinned_seen = false;
        let mut max_id = 0_u64;
        for entry in &mut self.entries {
            if entry.id == 0 {
                max_id = max_id.saturating_add(1);
                entry.id = max_id;
            } else {
                max_id = max_id.max(entry.id);
            }
            if entry.name.trim().is_empty() {
                entry.name = format_default_timeline_name(1);
            }
            if entry.id == active_id {
                entry.snapshot = None;
            } else if entry.snapshot.is_none() {
                entry.snapshot = Some(TimelineTabSnapshot::default());
            }
            if entry.is_main {
                if pinned_seen {
                    entry.is_main = false;
                } else {
                    pinned_seen = true;
                }
            }
        }
        if !pinned_seen {
            self.entries[0].is_main = true;
        }
        self.next_timeline_id = self.next_timeline_id.max(max_id.saturating_add(1));
    }
}

impl EditorWorkspaceState {
    fn take_live_timeline_snapshot(&mut self) -> TimelineTabSnapshot {
        TimelineTabSnapshot {
            timeline_clips: std::mem::take(&mut self.timeline_clips),
            next_timeline_clip_id: std::mem::replace(&mut self.next_timeline_clip_id, 1),
            selected_timeline_clip_id: self.selected_timeline_clip_id.take(),
            selected_timeline_clip_ids: std::mem::take(&mut self.selected_timeline_clip_ids),
            caption_clips: std::mem::take(&mut self.caption_clips),
            next_caption_clip_id: std::mem::replace(&mut self.next_caption_clip_id, 1),
            selected_caption_clip_id: self.selected_caption_clip_id.take(),
            selected_caption_clip_ids: std::mem::take(&mut self.selected_caption_clip_ids),
            caption_track_hidden: std::mem::replace(&mut self.caption_track_hidden, false),
            caption_track_locked: std::mem::replace(&mut self.caption_track_locked, false),
            caption_style: std::mem::take(&mut self.caption_style),
            timeline_playhead_secs: std::mem::replace(&mut self.timeline_playhead_secs, 0.0),
            main_track: std::mem::take(&mut self.main_track),
            overlay_tracks: std::mem::take(&mut self.overlay_tracks),
            audio_tracks: std::mem::take(&mut self.audio_tracks),
            timeline_markers: std::mem::take(&mut self.timeline_markers),
            next_marker_id: std::mem::replace(&mut self.next_marker_id, 1),
            next_marker_number: std::mem::replace(&mut self.next_marker_number, 1),
            next_marker_color_idx: std::mem::replace(&mut self.next_marker_color_idx, 0),
            timeline_range_in: self.timeline_range_in.take(),
            timeline_range_out: self.timeline_range_out.take(),
            next_clip_group_id: std::mem::replace(&mut self.next_clip_group_id, 1),
            next_compound_idx: std::mem::replace(&mut self.next_compound_idx, 1),
            next_multicam_idx: std::mem::replace(&mut self.next_multicam_idx, 1),
            prerendered_ranges: std::mem::take(&mut self.prerendered_ranges),
            transcript_doc: self.transcript_doc.take(),
            timeline_undo_stack: std::mem::take(&mut self.timeline_undo_stack),
            timeline_redo_stack: std::mem::take(&mut self.timeline_redo_stack),
            caption_undo_stack: std::mem::take(&mut self.caption_undo_stack),
            caption_redo_stack: std::mem::take(&mut self.caption_redo_stack),
            marker_undo_stack: std::mem::take(&mut self.marker_undo_stack),
            marker_redo_stack: std::mem::take(&mut self.marker_redo_stack),
            transcript_undo_stack: std::mem::take(&mut self.transcript_undo_stack),
            transcript_redo_stack: std::mem::take(&mut self.transcript_redo_stack),
            zoom_level: std::mem::replace(&mut self.timeline.zoom_level, 1.0),
            main_track_height_mode: self.main_track.height_mode,
            main_track_waveform_size: self.main_track.waveform_size,
            project_cover: self.project_cover.take(),
            global_edits: std::mem::replace(&mut self.global_edits, [false; 6]),
            color_match_reference_path: self.color_match_reference_path.take(),
            global_volume_loudness_auto_ids: std::mem::take(
                &mut self.global_volume_loudness_auto_ids,
            ),
            global_volume_denoise_auto_ids: std::mem::take(
                &mut self.global_volume_denoise_auto_ids,
            ),
            global_voice_auto_ids: std::mem::take(&mut self.global_voice_auto_ids),
            global_quality_enhance_auto_ids: std::mem::take(
                &mut self.global_quality_enhance_auto_ids,
            ),
            global_quality_optical_flow_auto_ids: std::mem::take(
                &mut self.global_quality_optical_flow_auto_ids,
            ),
        }
    }

    fn mount_timeline_snapshot(&mut self, mut snap: TimelineTabSnapshot) {
        self.timeline_clips = snap.timeline_clips;
        self.next_timeline_clip_id = snap.next_timeline_clip_id.max(1);
        self.selected_timeline_clip_id = snap.selected_timeline_clip_id;
        self.selected_timeline_clip_ids = snap.selected_timeline_clip_ids;
        self.caption_clips = snap.caption_clips;
        self.next_caption_clip_id = snap.next_caption_clip_id.max(1);
        self.selected_caption_clip_id = snap.selected_caption_clip_id;
        self.selected_caption_clip_ids = snap.selected_caption_clip_ids;
        self.caption_track_hidden = snap.caption_track_hidden;
        self.caption_track_locked = snap.caption_track_locked;
        self.caption_style = snap.caption_style;
        self.timeline_playhead_secs = if snap.timeline_playhead_secs.is_finite() {
            snap.timeline_playhead_secs.max(0.0)
        } else {
            0.0
        };
        snap.main_track.height_mode = snap.main_track_height_mode;
        snap.main_track.waveform_size = snap.main_track_waveform_size;
        self.main_track = snap.main_track;
        self.overlay_tracks = snap.overlay_tracks;
        self.audio_tracks = snap.audio_tracks;
        self.timeline_markers = snap.timeline_markers;
        self.next_marker_id = snap.next_marker_id.max(1);
        self.next_marker_number = snap.next_marker_number.max(1);
        self.next_marker_color_idx = snap.next_marker_color_idx % 5;
        self.timeline_range_in = snap.timeline_range_in;
        self.timeline_range_out = snap.timeline_range_out;
        self.next_clip_group_id = snap.next_clip_group_id.max(1);
        self.next_compound_idx = snap.next_compound_idx.max(1);
        self.next_multicam_idx = snap.next_multicam_idx.max(1);
        self.prerendered_ranges = snap.prerendered_ranges;
        self.transcript_doc = snap.transcript_doc;
        self.timeline_undo_stack = snap.timeline_undo_stack;
        self.timeline_redo_stack = snap.timeline_redo_stack;
        self.caption_undo_stack = snap.caption_undo_stack;
        self.caption_redo_stack = snap.caption_redo_stack;
        self.marker_undo_stack = snap.marker_undo_stack;
        self.marker_redo_stack = snap.marker_redo_stack;
        self.transcript_undo_stack = snap.transcript_undo_stack;
        self.transcript_redo_stack = snap.transcript_redo_stack;
        self.timeline.zoom_level = if snap.zoom_level.is_finite() && snap.zoom_level > 0.0 {
            snap.zoom_level
        } else {
            1.0
        };
        self.project_cover = snap.project_cover;
        self.global_edits = snap.global_edits;
        self.color_match_reference_path = snap.color_match_reference_path;
        self.global_volume_loudness_auto_ids = snap.global_volume_loudness_auto_ids;
        self.global_volume_denoise_auto_ids = snap.global_volume_denoise_auto_ids;
        self.global_voice_auto_ids = snap.global_voice_auto_ids;
        self.global_quality_enhance_auto_ids = snap.global_quality_enhance_auto_ids;
        self.global_quality_optical_flow_auto_ids = snap.global_quality_optical_flow_auto_ids;
    }

    /// Returns the active timeline tab display name (e.g., `"Timeline 01"`).
    #[must_use]
    pub fn active_timeline_name(&self) -> &str {
        self.timelines
            .active_entry()
            .map_or("Timeline 01", |e| e.name.as_str())
    }

    /// Returns `true` when the `24px` CapCut `tabCtrl` multi-timeline tab bar should be shown.
    #[must_use]
    pub fn is_timeline_tab_bar_visible(&self) -> bool {
        self.timelines.is_tab_bar_visible()
    }

    /// Synchronizes `player_title` (`"Player-Timeline 01"`, `"Player-Timeline 02"`, ...) with the
    /// currently active timeline tab name.
    pub fn sync_player_title_with_active_timeline(&mut self) {
        let name = self.active_timeline_name().to_owned();
        self.player_title = format!("Player-{name}");
    }

    /// CapCut `10.1.0.4336` `MainTimelineManagerModel::addEmptyTimelineAndFocus`
    /// (`VECreator.dll @ 0x18299c480`): creates a new empty timeline (`"Timeline 02"`, ...),
    /// enforces the 50-timeline cap (`"Maximum timelines reached"`), switches focus to it, and
    /// updates `player_title`.
    pub fn add_new_timeline(&mut self) -> Result<u64, &'static str> {
        if self.timelines.entries.len() >= MAX_PROJECT_TIMELINES {
            return Err(TOAST_MAX_TIMELINES_REACHED);
        }
        let mut live_snap = self.take_live_timeline_snapshot();
        live_snap.main_track_height_mode = live_snap.main_track.height_mode;
        live_snap.main_track_waveform_size = live_snap.main_track.waveform_size;

        let prev_active_id = self.timelines.active_timeline_id;
        if let Some(prev) = self
            .timelines
            .entries
            .iter_mut()
            .find(|e| e.id == prev_active_id)
        {
            prev.snapshot = Some(live_snap);
        }

        let new_id = self.timelines.next_timeline_id;
        self.timelines.next_timeline_id = self.timelines.next_timeline_id.saturating_add(1);
        let name = self.timelines.next_default_timeline_name();
        self.timelines.entries.push(TimelineTabEntry {
            id: new_id,
            name,
            is_main: false,
            snapshot: None,
        });
        self.timelines.active_timeline_id = new_id;
        self.mount_timeline_snapshot(TimelineTabSnapshot::default());
        self.is_playing = false;
        self.preview_time_secs = 0.0;
        self.selected_media_id = None;
        self.selected_media_ids.clear();
        self.sync_player_title_with_active_timeline();
        Ok(new_id)
    }

    /// CapCut `10.1.0.4336` `MainTimelineManagerModel::switchToTimeline`: snapshots the current
    /// live timeline and mounts `timeline_id` cleanly in O(1).
    pub fn switch_to_timeline(&mut self, timeline_id: u64) -> bool {
        if timeline_id == self.timelines.active_timeline_id {
            return false;
        }
        let Some(target_idx) = self
            .timelines
            .entries
            .iter()
            .position(|e| e.id == timeline_id)
        else {
            return false;
        };

        let mut live_snap = self.take_live_timeline_snapshot();
        live_snap.main_track_height_mode = live_snap.main_track.height_mode;
        live_snap.main_track_waveform_size = live_snap.main_track.waveform_size;

        let prev_active_id = self.timelines.active_timeline_id;
        if let Some(prev) = self
            .timelines
            .entries
            .iter_mut()
            .find(|e| e.id == prev_active_id)
        {
            prev.snapshot = Some(live_snap);
        }

        let next_snap = self.timelines.entries[target_idx]
            .snapshot
            .take()
            .unwrap_or_default();
        self.timelines.active_timeline_id = timeline_id;
        self.mount_timeline_snapshot(next_snap);
        self.is_playing = false;
        self.preview_time_secs = self.timeline_playhead_secs;
        self.selected_media_id = None;
        self.selected_media_ids.clear();
        self.sync_player_title_with_active_timeline();
        true
    }

    /// CapCut `10.1.0.4336` `MainTimelineDockerViewModel::showRenameDialog` commit action.
    pub fn rename_timeline(
        &mut self,
        timeline_id: u64,
        raw_name: &str,
    ) -> Result<(), &'static str> {
        let sanitized = sanitize_timeline_name_input(raw_name);
        let trimmed = sanitized.trim();
        if trimmed.is_empty() {
            return Err("Timeline name cannot be empty");
        }
        if self.timelines.is_duplicate_name(trimmed, timeline_id) {
            return Err(TIMELINE_RENAME_DUPLICATE_ERR);
        }
        let Some(entry) = self
            .timelines
            .entries
            .iter_mut()
            .find(|e| e.id == timeline_id)
        else {
            return Err("Timeline not found");
        };
        entry.name = trimmed.to_owned();
        if timeline_id == self.timelines.active_timeline_id {
            self.sync_player_title_with_active_timeline();
        }
        Ok(())
    }

    /// CapCut `10.1.0.4336` `Pin` (`setMainTimeline`): pins `timeline_id` as the main timeline
    /// (exactly one timeline is pinned at a time). Returns `true` if the pinned timeline changed.
    pub fn pin_timeline(&mut self, timeline_id: u64) -> bool {
        let Some(target) = self.timelines.entries.iter().find(|e| e.id == timeline_id) else {
            return false;
        };
        if target.is_main {
            return false;
        }
        for entry in &mut self.timelines.entries {
            entry.is_main = entry.id == timeline_id;
        }
        true
    }

    /// CapCut `10.1.0.4336` `MainTimelineManagerModel::deleteTimeline`: removes `timeline_id`
    /// (refusing to delete the last remaining timeline), automatically switching focus if deleting
    /// the active timeline and promoting `entries[0]` if deleting the pinned/main timeline.
    /// Returns `Ok(switched_active)`.
    pub fn delete_timeline(&mut self, timeline_id: u64) -> Result<bool, &'static str> {
        if self.timelines.entries.len() <= 1 {
            return Err("Cannot delete the last timeline");
        }
        let Some(del_idx) = self
            .timelines
            .entries
            .iter()
            .position(|e| e.id == timeline_id)
        else {
            return Err("Timeline not found");
        };

        let was_active = timeline_id == self.timelines.active_timeline_id;
        let was_main = self.timelines.entries[del_idx].is_main;

        if was_active {
            let fallback_idx = if del_idx > 0 { del_idx - 1 } else { 1 };
            let fallback_id = self.timelines.entries[fallback_idx].id;
            let _ = self.switch_to_timeline(fallback_id);
        }

        if let Some(pos) = self
            .timelines
            .entries
            .iter()
            .position(|e| e.id == timeline_id)
        {
            self.timelines.entries.remove(pos);
        }

        if was_main && !self.timelines.entries.is_empty() {
            for (idx, entry) in self.timelines.entries.iter_mut().enumerate() {
                entry.is_main = idx == 0;
            }
        }
        self.sync_player_title_with_active_timeline();
        Ok(was_active)
    }

    /// CapCut `10.1.0.4336` `MainTimelineDockerViewModel::moveItem(from, to)`: reorders tabs when
    /// dragged horizontally along the tab strip.
    pub fn move_timeline_tab(&mut self, from_idx: usize, to_idx: usize) -> bool {
        let len = self.timelines.entries.len();
        if from_idx >= len || to_idx >= len || from_idx == to_idx {
            return false;
        }
        let item = self.timelines.entries.remove(from_idx);
        self.timelines.entries.insert(to_idx, item);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use capcut_core::editor::MediaAssetKind;

    #[test]
    fn capcut_10_1_multi_timeline_add_switch_rename_pin_move_delete_and_limit() {
        let mut ws = EditorWorkspaceState::new_project("0101", "C:/Projects");
        assert_eq!(ws.active_timeline_name(), "Timeline 01");
        assert_eq!(ws.player_title, "Player-Timeline 01");
        assert!(!ws.is_timeline_tab_bar_visible());
        assert!(ws.timelines.entries[0].is_main);

        // Add media and place a clip on Timeline 01.
        let (mid, _) = ws.upsert_imported_media(
            "C:/media/clip.mp4".to_owned(),
            "clip.mp4".to_owned(),
            MediaAssetKind::Video,
            8.0,
            1920,
            1080,
            30.0,
            "12:00:00".to_owned(),
        );
        let clip_id = ws
            .add_media_to_timeline(mid, 0.0, 1.0, "12:00:01".to_owned())
            .expect("clip on Timeline 01");
        ws.timeline_playhead_secs = 2.5;
        assert_eq!(ws.timeline_clips.len(), 1);

        // Clicking `+` creates `"Timeline 02"`, reveals tab bar, isolates clips, and keeps Media bin shared.
        let tl2 = ws.add_new_timeline().expect("add Timeline 02");
        assert_eq!(tl2, 2);
        assert!(ws.is_timeline_tab_bar_visible());
        assert_eq!(ws.active_timeline_name(), "Timeline 02");
        assert_eq!(ws.player_title, "Player-Timeline 02");
        assert!(ws.timeline_clips.is_empty());
        assert_eq!(ws.timeline_playhead_secs, 0.0);
        assert_eq!(ws.imported_media.len(), 1);

        // Switch back to Timeline 01 -> original clip & playhead restored verbatim.
        assert!(ws.switch_to_timeline(1));
        assert_eq!(ws.active_timeline_name(), "Timeline 01");
        assert_eq!(ws.player_title, "Player-Timeline 01");
        assert_eq!(ws.timeline_clips.len(), 1);
        assert_eq!(ws.timeline_clips[0].id, clip_id);
        assert!((ws.timeline_playhead_secs - 2.5).abs() < 1e-6);

        // Rename validation: duplicate rejected with exact CapCut PO message; valid rename updates player_title.
        assert_eq!(
            ws.rename_timeline(1, "timeline 02"),
            Err(TIMELINE_RENAME_DUPLICATE_ERR)
        );
        assert!(ws.rename_timeline(1, "  ").is_err());
        assert!(ws.rename_timeline(1, "Intro Cut").is_ok());
        assert_eq!(ws.active_timeline_name(), "Intro Cut");
        assert_eq!(ws.player_title, "Player-Intro Cut");

        // Pin Timeline 02 -> only Timeline 02 is pinned; pinning again is no-op.
        assert!(ws.pin_timeline(tl2));
        assert!(!ws.pin_timeline(tl2));
        assert!(!ws.timelines.entries[0].is_main);
        assert!(ws.timelines.entries[1].is_main);

        // Reorder tabs: move Timeline 02 to index 0.
        assert!(ws.move_timeline_tab(1, 0));
        assert_eq!(ws.timelines.entries[0].id, tl2);
        assert_eq!(ws.timelines.entries[1].id, 1);

        // Deleting pinned Timeline 02 promotes the remaining tab to main & hides tab bar at count 1.
        assert_eq!(ws.delete_timeline(tl2), Ok(false));
        assert!(!ws.is_timeline_tab_bar_visible());
        assert_eq!(ws.timelines.entries.len(), 1);
        assert!(ws.timelines.entries[0].is_main);
        assert!(ws.delete_timeline(1).is_err());

        // Enforce exact CapCut 10.1 limit of 50 timelines (`0x32`).
        for _ in 1..MAX_PROJECT_TIMELINES {
            ws.add_new_timeline().expect("within 50-timeline cap");
        }
        assert_eq!(ws.timelines.entries.len(), MAX_PROJECT_TIMELINES);
        assert_eq!(ws.add_new_timeline(), Err(TOAST_MAX_TIMELINES_REACHED));
    }
}
