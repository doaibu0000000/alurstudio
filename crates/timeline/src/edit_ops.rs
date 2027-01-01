use std::collections::HashSet;

use capcut_core::editor::{
    AudioInspectorTab, MediaAssetKind, TransformKeyframes, VideoBasicSubTab, VideoBlendSettings,
    VideoInspectorTab, VideoTransform,
};

use crate::clip::{ClipExtendedMeta, ClipQuickTools, TimelineClip, VOLUME_DB_MAX, VOLUME_DB_MIN};
use crate::track::{
    audio_track_index, audio_track_slot, is_audio_track_index, is_overlay_track_index,
    AudioTrackHeaderState, MainTrackHeaderState, OverlayTrackHeaderState, TimelineToolState,
};
use crate::workspace::EditorWorkspaceState;

/// CapCut 10.0 `videoeditor.dll` (`?GetMaterialPhotoMaxDuration@lvve@@YA_JXZ` at `0x181098280`,
/// reading global `0x18438a9d0 = 10_800_000_000 µs`): maximum duration a Photo or frozen still
/// Timeline clip may be extended to (`3.0 hours` = `10_800.0s`).
pub const PHOTO_MAX_DURATION_SECS: f64 = 10_800.0;

/// CapCut 10.0 minimum clip duration when trimming an edge (`0.1s`, `3` frames at `30 fps`).
pub const TIMELINE_MIN_CLIP_DURATION_SECS: f64 = 0.1;

/// Exact CapCut `10.1.0.4336` default `Freeze` segment duration (`3.0s`, `3_000_000 µs`).
pub const FREEZE_DEFAULT_DURATION_SECS: f64 = 3.0;

/// Exact CapCut `10.1.0.4336` `en.po` (`pc_the_clip_length_is_too_small_to_freeze`,
/// `VECreator.dll` `0x1828f75be`).
pub const TOAST_CLIP_TOO_SHORT_TO_FREEZE: &str = "Clip is too short to freeze";

/// Structured result of CapCut `10.1.0.4336` `MainTimeLineVideoToolBarModelImpl::freezeClicked`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreezeClipOutcome {
    /// Successfully inserted the new frozen still segment with the given clip ID.
    Inserted(u64),
    /// Clip duration is shorter than 2 frames (`"Clip is too short to freeze"`).
    TooShort,
    /// Freeze is unavailable (no video clip selected, track locked, already frozen, or playhead outside clip).
    Unavailable,
}

/// Trait boundary (`crates/timeline/README.md`) representing undoable non-destructive timeline edits.
pub trait EditCommand {
    fn apply(&self, state: &mut EditorWorkspaceState) -> bool;
}

impl EditorWorkspaceState {
    pub(crate) fn sync_overlay_tracks(&mut self) {
        let max_ov = self
            .timeline_clips
            .iter()
            .filter(|c| is_overlay_track_index(c.track_index))
            .map(|c| c.track_index)
            .max()
            .unwrap_or(0);
        if self.overlay_tracks.len() < max_ov {
            self.overlay_tracks
                .resize(max_ov, OverlayTrackHeaderState::default());
        } else {
            self.overlay_tracks.truncate(max_ov);
        }

        let max_audio = self
            .timeline_clips
            .iter()
            .filter_map(|c| audio_track_slot(c.track_index).map(|s| s + 1))
            .max()
            .unwrap_or(0);
        if self.audio_tracks.len() < max_audio {
            self.audio_tracks
                .resize(max_audio, AudioTrackHeaderState::default());
        } else {
            self.audio_tracks.truncate(max_audio);
        }

        // CapCut 10.0 `MainTimeLineTrackViewModel::initTrackSettingInfo` (`VECreator.dll`
        // `0x18276fa40..0x18276fe80`): per-track `track_settings` (`height` & `wave_ratio`) are
        // keyed by each Track's UUID. When the last segment on Main Track is removed, the empty
        // track is destroyed; re-inserting media creates a fresh Track UUID at `Default` (`76px`)
        // height, `30%` waveform size, and default lock/hide/mute state.
        if !self.has_main_track_clips() {
            self.main_track = MainTrackHeaderState::default();
        }
    }

    pub(crate) fn compact_empty_overlay_tracks(&mut self) {
        let max_ov = self
            .timeline_clips
            .iter()
            .filter(|c| is_overlay_track_index(c.track_index))
            .map(|c| c.track_index)
            .max()
            .unwrap_or(0);
        let mut t = 1;
        let mut limit = max_ov;
        while t <= limit {
            let has_any = self.timeline_clips.iter().any(|c| c.track_index == t);
            if !has_any {
                for c in &mut self.timeline_clips {
                    if is_overlay_track_index(c.track_index) && c.track_index > t {
                        c.track_index -= 1;
                    }
                }
                if t - 1 < self.overlay_tracks.len() {
                    self.overlay_tracks.remove(t - 1);
                }
                limit -= 1;
            } else {
                t += 1;
            }
        }

        let max_audio_slots = self
            .timeline_clips
            .iter()
            .filter_map(|c| audio_track_slot(c.track_index).map(|s| s + 1))
            .max()
            .unwrap_or(0);
        let mut slot = 0usize;
        let mut audio_limit = max_audio_slots;
        while slot < audio_limit {
            let ti = audio_track_index(slot);
            let has_any = self.timeline_clips.iter().any(|c| c.track_index == ti);
            if !has_any {
                for c in &mut self.timeline_clips {
                    if is_audio_track_index(c.track_index) && c.track_index > ti {
                        c.track_index -= 1;
                    }
                }
                if slot < self.audio_tracks.len() {
                    self.audio_tracks.remove(slot);
                }
                audio_limit -= 1;
            } else {
                slot += 1;
            }
        }
        self.sync_overlay_tracks();
    }

    /// Finds the topmost unlocked dedicated Audio track (`AUDIO_TRACK_INDEX_BASE + slot`) without
    /// overlap across `[start_secs, start_secs + dur)`.
    fn find_free_audio_track(&self, start_secs: f64, dur: f64) -> usize {
        let mut slot = 0usize;
        loop {
            let track_idx = audio_track_index(slot);
            if !self.is_track_locked(track_idx)
                && !self.has_overlap_on_track(track_idx, start_secs, dur, None)
            {
                return track_idx;
            }
            slot += 1;
        }
    }

    /// Adds an imported media asset onto the Timeline via the Media card `+` (`Add to track`)
    /// button, matching CapCut 10.0 `MainTimeLineCanvasUtilsModelImpl::clickResourcesAdd`
    /// (`VECreator.dll` `0x1827a063b..0x1827a09ad`) + `lvve::DraftUpdate::insert_segment`
    /// (`videoeditor.dll` `0x1810e1110`):
    /// - Empty timeline or (`main_track_magnet` ON and Main Track unlocked): inserts on Main Track
    ///   (`track_index = 0`) at `timeline_playhead_secs` using the clip-midpoint seam rule and
    ///   ripple-compacts Main Track while keeping overlay tracks (`track_index >= 1`) stationary
    ///   (CapCut `videoeditor.dll` `addVideo` does not invoke `LinkageConsumer`).
    /// - Free-layer mode (`!main_track_magnet`) or locked Main Track: places at
    ///   `timeline_playhead_secs` on the lowest unlocked video track without overlap (or creates a
    ///   new overlay track above).
    /// Selects the newly placed clip, deselects the Media bin card, keeps the playhead stationary
    /// (unless timeline was empty -> `0.0`), and records an Undo snapshot.
    pub fn add_media_to_timeline(
        &mut self,
        media_id: u64,
        in_ratio: f32,
        out_ratio: f32,
        saved_hms: String,
    ) -> Option<u64> {
        let asset = self.media_by_id(media_id)?;
        let asset_kind = asset.kind;
        let dur = asset.duration_secs.max(0.1);
        let in_r = in_ratio.clamp(0.0, 0.99) as f64;
        let out_r = out_ratio.clamp((in_r + 0.01) as f32, 1.0) as f64;
        let clip_dur = (out_r * dur - in_r * dur).max(0.1);

        let was_empty = self.timeline_clips.is_empty();
        let target_start = if was_empty {
            0.0
        } else {
            self.timeline_playhead_secs.max(0.0)
        };

        // CapCut 10.0 (`f_126`, `f_160`, `f_202`): Audio assets ALWAYS land on a dedicated Audio
        // track below Main Track (`AUDIO_TRACK_INDEX_BASE + slot`), NEVER on Main Video Track `0`.
        if asset_kind == MediaAssetKind::Audio {
            let audio_track = self.find_free_audio_track(target_start, clip_dur);
            return self.add_media_to_timeline_on_track(
                media_id,
                in_ratio,
                out_ratio,
                audio_track,
                target_start,
                false,
                saved_hms,
            );
        }

        if was_empty || (self.timeline.main_track_magnet && !self.is_track_locked(0)) {
            return self.add_media_to_timeline_on_track(
                media_id,
                in_ratio,
                out_ratio,
                0,
                target_start,
                false,
                saved_hms,
            );
        }

        let max_existing = self.overlay_track_count();
        let first_candidate = usize::from(self.is_track_locked(0));
        for track_idx in first_candidate..=max_existing {
            if !self.is_track_locked(track_idx)
                && !self.has_overlap_on_track(track_idx, target_start, clip_dur, None)
            {
                return self.add_media_to_timeline_on_track(
                    media_id,
                    in_ratio,
                    out_ratio,
                    track_idx,
                    target_start,
                    false,
                    saved_hms,
                );
            }
        }
        self.add_media_to_timeline_on_track(
            media_id,
            in_ratio,
            out_ratio,
            max_existing + 1,
            target_start,
            true,
            saved_hms,
        )
    }

    /// Adds an imported media asset onto either the main track (`track_index == 0`) or an overlay
    /// video track above it (`track_index >= 1`). When `insert_new_track` is true on `track_index >= 1`,
    /// existing tracks at or above `track_index` shift upward by one lane (matching CapCut's cyan
    /// horizontal track-insertion line `MainTimeLineHighlightTipsTrack.qml`).
    #[allow(clippy::too_many_arguments)]
    pub fn add_media_to_timeline_on_track(
        &mut self,
        media_id: u64,
        in_ratio: f32,
        out_ratio: f32,
        track_index: usize,
        start_secs: f64,
        insert_new_track: bool,
        saved_hms: String,
    ) -> Option<u64> {
        let asset = self.media_by_id(media_id)?.clone();
        let dur = asset.duration_secs.max(0.1);
        let in_r = in_ratio.clamp(0.0, 0.99) as f64;
        let out_r = out_ratio.clamp((in_r + 0.01) as f32, 1.0) as f64;
        let trim_in_secs = in_r * dur;
        let trim_out_secs = (out_r * dur).max(trim_in_secs + 0.1);

        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();

        let was_empty = self.timeline_clips.is_empty();
        let is_audio = asset.kind == MediaAssetKind::Audio;
        let placed_start_hint = if was_empty { 0.0 } else { start_secs.max(0.0) };
        let effective_track = if is_audio {
            if is_audio_track_index(track_index) {
                track_index
            } else {
                self.find_free_audio_track(placed_start_hint, (trim_out_secs - trim_in_secs).max(0.1))
            }
        } else if was_empty || is_audio_track_index(track_index) {
            0
        } else {
            track_index
        };

        if let Some(slot) = audio_track_slot(effective_track) {
            if insert_new_track {
                for c in &mut self.timeline_clips {
                    if is_audio_track_index(c.track_index) && c.track_index >= effective_track {
                        c.track_index += 1;
                    }
                }
                if slot <= self.audio_tracks.len() {
                    self.audio_tracks
                        .insert(slot, AudioTrackHeaderState::default());
                } else {
                    self.audio_tracks
                        .resize(slot + 1, AudioTrackHeaderState::default());
                }
            } else if self.audio_tracks.len() <= slot {
                self.audio_tracks
                    .resize(slot + 1, AudioTrackHeaderState::default());
            }
        } else if effective_track > 0 {
            if insert_new_track {
                for c in &mut self.timeline_clips {
                    if is_overlay_track_index(c.track_index) && c.track_index >= effective_track {
                        c.track_index += 1;
                    }
                }
                let idx = effective_track - 1;
                if idx <= self.overlay_tracks.len() {
                    self.overlay_tracks
                        .insert(idx, OverlayTrackHeaderState::default());
                } else {
                    self.overlay_tracks
                        .resize(effective_track, OverlayTrackHeaderState::default());
                }
            } else if self.overlay_tracks.len() < effective_track {
                self.overlay_tracks
                    .resize(effective_track, OverlayTrackHeaderState::default());
            }
        }

        let clip_id = self.next_timeline_clip_id;
        self.next_timeline_clip_id += 1;

        if effective_track == 0 && self.timeline.main_track_magnet && !was_empty {
            // Exact CapCut 10.0 `lvve::DraftUpdate::insert_segment` (`videoeditor.dll` `0x1810e1110`)
            // + `adjust_track_target_start_time` (`0x181110220`):
            // find the first Main Track clip whose midpoint (`start + dur * 0.5`) is `>= target_start`
            // (or append if `target_start >= last.end`) and ripple-compact Main Track from `0.0`.
            // Overlay tracks (`track_index >= 1`) stay stationary even when `linkage` is ON,
            // matching CapCut 10.0 (`videoeditor.dll` has no `LinkageConsumer` for `addVideo`).
            let target_start = start_secs.max(0.0);
            let mut main_clips: Vec<TimelineClip> = Vec::new();
            let mut other_clips: Vec<TimelineClip> = Vec::new();
            for c in self.timeline_clips.drain(..) {
                if c.track_index == 0 {
                    main_clips.push(c);
                } else {
                    other_clips.push(c);
                }
            }
            main_clips.sort_by(|a, b| a.start_secs.total_cmp(&b.start_secs));
            let insert_pos = if let Some(last) = main_clips.last() {
                if target_start >= last.end_secs() - 1e-4 {
                    main_clips.len()
                } else {
                    main_clips
                        .iter()
                        .position(|c| target_start <= c.start_secs + c.duration_secs() * 0.5 + 1e-4)
                        .unwrap_or(main_clips.len())
                }
            } else {
                0
            };
            let new_clip = TimelineClip {
                id: clip_id,
                media_id,
                track_index: 0,
                start_secs: target_start,
                trim_in_secs,
                trim_out_secs,
                transform: VideoTransform::default(),
                transform_keyframes: TransformKeyframes::default(),
                blend: VideoBlendSettings::default(),
                volume_db: 0.0,
                disabled: false,
                quick_tools: ClipQuickTools::default(),
                meta: ClipExtendedMeta::default(),
            };
            main_clips.insert(insert_pos, new_clip);

            let mut cursor = 0.0;
            for c in &mut main_clips {
                c.start_secs = cursor;
                cursor = c.end_secs();
            }
            self.timeline_clips = main_clips;
            self.timeline_clips.extend(other_clips);
        } else {
            let placed_start = if was_empty { 0.0 } else { start_secs.max(0.0) };
            self.timeline_clips.push(TimelineClip {
                id: clip_id,
                media_id,
                track_index: effective_track,
                start_secs: placed_start,
                trim_in_secs,
                trim_out_secs,
                transform: VideoTransform::default(),
                transform_keyframes: TransformKeyframes::default(),
                blend: VideoBlendSettings::default(),
                volume_db: 0.0,
                disabled: false,
                quick_tools: ClipQuickTools::default(),
                meta: ClipExtendedMeta::default(),
            });
        }

        self.sync_overlay_tracks();
        self.clear_media_selection();
        self.select_single_timeline_clip(clip_id);
        self.is_playing = false;
        if was_empty {
            self.timeline_playhead_secs = 0.0;
        }
        if is_audio {
            self.audio_inspector_tab = AudioInspectorTab::Basic;
        } else {
            self.video_inspector_tab = VideoInspectorTab::Video;
            self.video_sub_tab = VideoBasicSubTab::Basic;
        }
        self.auto_saved_time = Some(saved_hms);
        Some(clip_id)
    }

    /// Adds a batch of imported media items `(media_id, in_ratio, out_ratio)` sequentially to the
    /// Timeline via the `+` (`Add to track`) shortcut, recording a single Undo snapshot and
    /// multi-selecting all newly placed clips (matching CapCut 10.0 `addManyToTrack`).
    pub fn add_media_batch_to_timeline(
        &mut self,
        items: &[(u64, f32, f32)],
        saved_hms: String,
    ) -> Vec<u64> {
        if items.is_empty() {
            return Vec::new();
        }
        if items.len() == 1 {
            let (id, in_r, out_r) = items[0];
            return self
                .add_media_to_timeline(id, in_r, out_r, saved_hms)
                .into_iter()
                .collect();
        }

        let total_dur: f64 = items
            .iter()
            .filter_map(|&(id, in_r, out_r)| {
                let asset = self.media_by_id(id)?;
                let dur = asset.duration_secs.max(0.1);
                let lo = in_r.clamp(0.0, 0.99) as f64;
                let hi = out_r.clamp((lo + 0.01) as f32, 1.0) as f64;
                Some((hi * dur - lo * dur).max(0.1))
            })
            .sum();
        let was_empty = self.timeline_clips.is_empty();
        let target_start = if was_empty {
            0.0
        } else {
            self.timeline_playhead_secs.max(0.0)
        };

        let all_audio = items.iter().all(|&(id, _, _)| {
            self.media_by_id(id)
                .is_some_and(|a| a.kind == MediaAssetKind::Audio)
        });
        if all_audio {
            let audio_track = self.find_free_audio_track(target_start, total_dur.max(0.1));
            return self.add_media_batch_to_timeline_on_track(
                items,
                audio_track,
                target_start,
                false,
                saved_hms,
            );
        }

        if was_empty || (self.timeline.main_track_magnet && !self.is_track_locked(0)) {
            return self.add_media_batch_to_timeline_on_track(
                items,
                0,
                target_start,
                false,
                saved_hms,
            );
        }

        let max_existing = self.overlay_track_count();
        let first_candidate = usize::from(self.is_track_locked(0));
        for track_idx in first_candidate..=max_existing {
            if !self.is_track_locked(track_idx)
                && !self.has_overlap_on_track(track_idx, target_start, total_dur.max(0.1), None)
            {
                return self.add_media_batch_to_timeline_on_track(
                    items,
                    track_idx,
                    target_start,
                    false,
                    saved_hms,
                );
            }
        }
        self.add_media_batch_to_timeline_on_track(
            items,
            max_existing + 1,
            target_start,
            true,
            saved_hms,
        )
    }

    /// Adds a batch of imported media items sequentially onto a specific Timeline track (or a newly
    /// inserted overlay track), recording a single Undo snapshot and multi-selecting all newly
    /// created Timeline clips (matching CapCut 10.0 multi-media drag-and-drop).
    pub fn add_media_batch_to_timeline_on_track(
        &mut self,
        items: &[(u64, f32, f32)],
        track_index: usize,
        start_secs: f64,
        insert_new_track: bool,
        saved_hms: String,
    ) -> Vec<u64> {
        let mut resolved: Vec<(u64, MediaAssetKind, f64, f64)> = Vec::new();
        for &(media_id, in_ratio, out_ratio) in items {
            let Some(asset) = self.media_by_id(media_id) else {
                continue;
            };
            let dur = asset.duration_secs.max(0.1);
            let in_r = in_ratio.clamp(0.0, 0.99) as f64;
            let out_r = out_ratio.clamp((in_r + 0.01) as f32, 1.0) as f64;
            let trim_in_secs = in_r * dur;
            let trim_out_secs = (out_r * dur).max(trim_in_secs + 0.1);
            resolved.push((media_id, asset.kind, trim_in_secs, trim_out_secs));
        }
        if resolved.is_empty() {
            return Vec::new();
        }

        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();

        let was_empty = self.timeline_clips.is_empty();
        let base_start = if was_empty { 0.0 } else { start_secs.max(0.0) };

        let visual_items: Vec<(u64, f64, f64)> = resolved
            .iter()
            .filter(|(_, k, _, _)| *k != MediaAssetKind::Audio)
            .map(|&(id, _, a, b)| (id, a, b))
            .collect();
        let audio_items: Vec<(u64, f64, f64)> = resolved
            .iter()
            .filter(|(_, k, _, _)| *k == MediaAssetKind::Audio)
            .map(|&(id, _, a, b)| (id, a, b))
            .collect();

        let mut created_ids = Vec::with_capacity(resolved.len());

        // 1. Visual clips (`Video` / `Photo`) -> Main Track (`0`) or Overlay Track (`1..AUDIO_TRACK_INDEX_BASE`).
        if !visual_items.is_empty() {
            let effective_track = if was_empty || is_audio_track_index(track_index) {
                0
            } else {
                track_index
            };
            if effective_track > 0 {
                if insert_new_track {
                    for c in &mut self.timeline_clips {
                        if is_overlay_track_index(c.track_index) && c.track_index >= effective_track {
                            c.track_index += 1;
                        }
                    }
                    let idx = effective_track - 1;
                    if idx <= self.overlay_tracks.len() {
                        self.overlay_tracks
                            .insert(idx, OverlayTrackHeaderState::default());
                    } else {
                        self.overlay_tracks
                            .resize(effective_track, OverlayTrackHeaderState::default());
                    }
                } else if self.overlay_tracks.len() < effective_track {
                    self.overlay_tracks
                        .resize(effective_track, OverlayTrackHeaderState::default());
                }
            }

            let mut new_clips = Vec::with_capacity(visual_items.len());
            let mut cursor = base_start;
            for (media_id, trim_in_secs, trim_out_secs) in visual_items {
                let clip_id = self.next_timeline_clip_id;
                self.next_timeline_clip_id += 1;
                created_ids.push(clip_id);
                let clip_dur = (trim_out_secs - trim_in_secs).max(0.1);
                new_clips.push(TimelineClip {
                    id: clip_id,
                    media_id,
                    track_index: effective_track,
                    start_secs: cursor,
                    trim_in_secs,
                    trim_out_secs,
                    transform: VideoTransform::default(),
                    transform_keyframes: TransformKeyframes::default(),
                    blend: VideoBlendSettings::default(),
                    volume_db: 0.0,
                    disabled: false,
                    quick_tools: ClipQuickTools::default(),
                    meta: ClipExtendedMeta::default(),
                });
                cursor += clip_dur;
            }

            if effective_track == 0 && self.timeline.main_track_magnet && !was_empty {
                let target_start = start_secs.max(0.0);
                let mut main_clips: Vec<TimelineClip> = Vec::new();
                let mut other_clips: Vec<TimelineClip> = Vec::new();
                for c in self.timeline_clips.drain(..) {
                    if c.track_index == 0 {
                        main_clips.push(c);
                    } else {
                        other_clips.push(c);
                    }
                }
                main_clips.sort_by(|a, b| a.start_secs.total_cmp(&b.start_secs));
                let insert_pos = if let Some(last) = main_clips.last() {
                    if target_start >= last.end_secs() - 1e-4 {
                        main_clips.len()
                    } else {
                        main_clips
                            .iter()
                            .position(|c| {
                                target_start <= c.start_secs + c.duration_secs() * 0.5 + 1e-4
                            })
                            .unwrap_or(main_clips.len())
                    }
                } else {
                    0
                };
                main_clips.splice(insert_pos..insert_pos, new_clips);
                let mut ripple_cursor = 0.0;
                for c in &mut main_clips {
                    c.start_secs = ripple_cursor;
                    ripple_cursor = c.end_secs();
                }
                self.timeline_clips = main_clips;
                self.timeline_clips.extend(other_clips);
            } else {
                self.timeline_clips.extend(new_clips);
            }
        }

        // 2. Audio clips -> Dedicated Audio Track below Main Track (`AUDIO_TRACK_INDEX_BASE + slot`).
        if !audio_items.is_empty() {
            let audio_total_dur: f64 = audio_items
                .iter()
                .map(|&(_, a, b)| (b - a).max(0.1))
                .sum();
            let effective_audio_track = if is_audio_track_index(track_index) {
                track_index
            } else {
                self.find_free_audio_track(base_start, audio_total_dur.max(0.1))
            };
            if let Some(slot) = audio_track_slot(effective_audio_track) {
                if insert_new_track && is_audio_track_index(track_index) {
                    for c in &mut self.timeline_clips {
                        if is_audio_track_index(c.track_index)
                            && c.track_index >= effective_audio_track
                        {
                            c.track_index += 1;
                        }
                    }
                    if slot <= self.audio_tracks.len() {
                        self.audio_tracks
                            .insert(slot, AudioTrackHeaderState::default());
                    } else {
                        self.audio_tracks
                            .resize(slot + 1, AudioTrackHeaderState::default());
                    }
                } else if self.audio_tracks.len() <= slot {
                    self.audio_tracks
                        .resize(slot + 1, AudioTrackHeaderState::default());
                }
            }
            let mut cursor = base_start;
            for (media_id, trim_in_secs, trim_out_secs) in audio_items {
                let clip_id = self.next_timeline_clip_id;
                self.next_timeline_clip_id += 1;
                created_ids.push(clip_id);
                let clip_dur = (trim_out_secs - trim_in_secs).max(0.1);
                self.timeline_clips.push(TimelineClip {
                    id: clip_id,
                    media_id,
                    track_index: effective_audio_track,
                    start_secs: cursor,
                    trim_in_secs,
                    trim_out_secs,
                    transform: VideoTransform::default(),
                    transform_keyframes: TransformKeyframes::default(),
                    blend: VideoBlendSettings::default(),
                    volume_db: 0.0,
                    disabled: false,
                    quick_tools: ClipQuickTools::default(),
                    meta: ClipExtendedMeta::default(),
                });
                cursor += clip_dur;
            }
        }

        self.sync_overlay_tracks();
        self.clear_media_selection();
        self.set_timeline_clip_selection(created_ids.clone());
        self.is_playing = false;
        if was_empty {
            self.timeline_playhead_secs = 0.0;
        }
        if self.selected_timeline_clip_kind() == Some(MediaAssetKind::Audio) {
            self.audio_inspector_tab = AudioInspectorTab::Basic;
        } else {
            self.video_inspector_tab = VideoInspectorTab::Video;
            self.video_sub_tab = VideoBasicSubTab::Basic;
        }
        self.auto_saved_time = Some(saved_hms);
        created_ids
    }

    /// Deletes all currently selected unlocked Timeline clips as a single undoable edit, compacts
    /// the main track when magnet is ON, collapses any overlay tracks left completely empty, and
    /// deletes/shifts linked overlay clips when `linkage && linkage_settings.overlay` is enabled.
    pub fn delete_selected_timeline_clip(&mut self) -> bool {
        let mut removable: Vec<u64> = self
            .selected_timeline_clip_ids_effective()
            .into_iter()
            .filter(|id| {
                self.timeline_clips
                    .iter()
                    .find(|c| c.id == *id)
                    .is_some_and(|c| !self.is_track_locked(c.track_index))
            })
            .collect();
        if removable.is_empty() {
            return self.delete_selected_caption_clip();
        }
        // Snapshot captions BEFORE deleting simultaneously selected unlocked captions so a single
        // `Ctrl+Z` atomically restores BOTH video/audio clips and captions (mixed selection!).
        let prev_captions = self.caption_clips.clone();
        let removed_captions = self.delete_selected_caption_clips_inner();
        let link_overlays = self.timeline.linkage && self.timeline.linkage_settings.overlay;
        let main_before: Vec<(u64, f64, f64)> = self
            .timeline_clips
            .iter()
            .filter(|c| c.track_index == 0)
            .map(|c| (c.id, c.start_secs, c.end_secs()))
            .collect();
        let deleted_main_spans: Vec<(f64, f64)> = main_before
            .iter()
            .filter(|(id, _, _)| removable.contains(id))
            .map(|&(_, s, e)| (s, e))
            .collect();
        if link_overlays && !deleted_main_spans.is_empty() {
            let linked_ov: Vec<u64> = self
                .timeline_clips
                .iter()
                .filter(|c| is_overlay_track_index(c.track_index) && !self.is_track_locked(c.track_index))
                .filter(|c| {
                    deleted_main_spans
                        .iter()
                        .any(|&(ms, me)| c.start_secs >= ms - 1e-4 && c.start_secs < me - 1e-4)
                })
                .map(|c| c.id)
                .collect();
            for oid in linked_ov {
                if !removable.contains(&oid) {
                    removable.push(oid);
                }
            }
        }
        let overlay_parents: Vec<(u64, u64, f64)> = if link_overlays {
            self.collect_linked_overlay_parents(&main_before)
        } else {
            Vec::new()
        };

        let mut removed_main = false;
        for c in &self.timeline_clips {
            if removable.contains(&c.id) && c.track_index == 0 {
                removed_main = true;
            }
        }
        let undo_idx = self.timeline_undo_stack.len();
        self.caption_undo_stack.retain(|(i, _)| *i < undo_idx);
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        if removed_captions {
            self.caption_undo_stack.push((undo_idx, prev_captions));
        }
        self.timeline_redo_stack.clear();
        self.caption_redo_stack.clear();
        self.timeline_clips.retain(|c| !removable.contains(&c.id));
        if removed_main && self.timeline.main_track_magnet {
            self.compact_main_track();
            if link_overlays {
                self.apply_linked_overlay_shifts(&overlay_parents);
            }
        }
        self.compact_empty_overlay_tracks();
        self.clear_timeline_selection();
        self.is_playing = false;
        let max_t = self.timeline_duration_secs();
        if self.timeline_playhead_secs > max_t {
            self.timeline_playhead_secs = max_t;
        }
        true
    }

    /// Splits the selected Timeline clip at `timeline_playhead_secs` if playhead lies strictly inside it.
    pub fn split_selected_timeline_clip(&mut self) -> bool {
        let Some(sel_id) = self.selected_timeline_clip_id else {
            return false;
        };
        let Some(idx) = self.timeline_clips.iter().position(|c| c.id == sel_id) else {
            return false;
        };
        let clip = self.timeline_clips[idx].clone();
        let t = self.timeline_playhead_secs;
        if t <= clip.start_secs + 0.08 || t >= clip.end_secs() - 0.08 {
            return false;
        }
        let split_offset = t - clip.start_secs;
        let speed = f64::from(clip.meta.speed_rate.clamp(0.1, 100.0));
        let split_src = clip.trim_in_secs + split_offset * speed;

        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();

        let right_id = self.next_timeline_clip_id;
        self.next_timeline_clip_id += 1;

        let (left_kf, right_kf) = clip.transform_keyframes.slice_for_split(split_offset);
        self.timeline_clips[idx].trim_out_secs = split_src;
        self.timeline_clips[idx].transform_keyframes = left_kf;
        let mut right_tools = clip.quick_tools;
        right_tools.extracted_audio_clip_id = None;
        let right = TimelineClip {
            id: right_id,
            media_id: clip.media_id,
            track_index: clip.track_index,
            start_secs: t,
            trim_in_secs: split_src,
            trim_out_secs: clip.trim_out_secs,
            transform: clip.transform,
            transform_keyframes: right_kf,
            blend: clip.blend,
            volume_db: clip.volume_db,
            disabled: clip.disabled,
            quick_tools: right_tools,
            meta: clip.meta.clone_for_split(),
        };
        let prev_markers = self.timeline_markers.clone();
        self.timeline_clips.insert(idx + 1, right);
        self.distribute_clip_markers_after_split(
            clip.id,
            right_id,
            split_src,
            clip.quick_tools.reversed,
        );
        if self.timeline_markers != prev_markers
            && let Some(undo_idx) = self.timeline_undo_stack.len().checked_sub(1)
        {
            self.marker_undo_stack.retain(|(i, _)| *i < undo_idx);
            self.marker_undo_stack.push((undo_idx, prev_markers));
            self.marker_redo_stack.clear();
        }
        self.select_single_timeline_clip(right_id);
        true
    }

    /// Splits the selected unlocked clip(s) straddling `timeline_playhead_secs` — or, when no
    /// selected clip covers the playhead, falls back to the topmost unlocked clip under the
    /// playhead (matching CapCut's `Split` `C` shortcut).
    pub fn split_timeline_at_playhead(&mut self) -> bool {
        let t = self.timeline_playhead_secs;
        let selected_ids = self.selected_timeline_clip_ids_effective();
        let mut target_ids: Vec<u64> = self
            .timeline_clips
            .iter()
            .filter(|c| {
                selected_ids.contains(&c.id)
                    && !self.is_track_locked(c.track_index)
                    && t > c.start_secs + 0.08
                    && t < c.end_secs() - 0.08
            })
            .map(|c| c.id)
            .collect();
        if target_ids.is_empty() {
            if let Some(fallback) = self
                .timeline_clips
                .iter()
                .filter(|c| {
                    !self.is_track_locked(c.track_index)
                        && t > c.start_secs + 0.08
                        && t < c.end_secs() - 0.08
                })
                .max_by_key(|c| (c.track_index, c.id))
            {
                target_ids.push(fallback.id);
            }
        }
        self.split_clip_ids_at_playhead(&target_ids)
    }

    /// Splits EVERY unlocked clip across ALL tracks straddling `timeline_playhead_secs` in a
    /// single undoable edit (`Split all` `Ctrl+Shift+B`).
    pub fn split_all_timeline_at_playhead(&mut self) -> bool {
        let t = self.timeline_playhead_secs;
        let target_ids: Vec<u64> = self
            .timeline_clips
            .iter()
            .filter(|c| {
                !self.is_track_locked(c.track_index)
                    && t > c.start_secs + 0.08
                    && t < c.end_secs() - 0.08
            })
            .map(|c| c.id)
            .collect();
        self.split_clip_ids_at_playhead(&target_ids)
    }

    fn split_clip_ids_at_playhead(&mut self, target_ids: &[u64]) -> bool {
        if target_ids.is_empty() {
            return false;
        }
        let t = self.timeline_playhead_secs;
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();

        let mut new_right_ids = Vec::with_capacity(target_ids.len());
        let mut i = 0;
        while i < self.timeline_clips.len() {
            let cid = self.timeline_clips[i].id;
            if target_ids.contains(&cid) {
                let clip = self.timeline_clips[i].clone();
                if t > clip.start_secs + 0.08 && t < clip.end_secs() - 0.08 {
                    let split_offset = t - clip.start_secs;
                    let split_src = clip.trim_in_secs + split_offset;
                    let right_id = self.next_timeline_clip_id;
                    self.next_timeline_clip_id += 1;
                    let (left_kf, right_kf) = clip.transform_keyframes.slice_for_split(split_offset);
                    self.timeline_clips[i].trim_out_secs = split_src;
                    self.timeline_clips[i].transform_keyframes = left_kf;
                    let mut right_tools = clip.quick_tools;
                    right_tools.extracted_audio_clip_id = None;
                    let right = TimelineClip {
                        id: right_id,
                        media_id: clip.media_id,
                        track_index: clip.track_index,
                        start_secs: t,
                        trim_in_secs: split_src,
                        trim_out_secs: clip.trim_out_secs,
                        transform: clip.transform,
                        transform_keyframes: right_kf,
                        blend: clip.blend,
                        volume_db: clip.volume_db,
                        disabled: clip.disabled,
                        quick_tools: right_tools,
                        meta: clip.meta.clone_for_split(),
                    };
                    self.timeline_clips.insert(i + 1, right);
                    new_right_ids.push(right_id);
                    i += 2;
                    continue;
                }
            }
            i += 1;
        }
        if new_right_ids.is_empty() {
            self.timeline_undo_stack.pop();
            return false;
        }
        self.set_timeline_clip_selection(new_right_ids);
        true
    }

    /// CapCut 10.0 `MainTimeLineSegmentViewModel::clicked` in `Split (B)` (`Cutting`) mode:
    /// splits the specified unlocked clip at `split_time_secs` WITHOUT moving `timeline_playhead_secs`
    /// and WITHOUT altering the existing Timeline clip selection (verified in CapCut 10.0.0.4298 REA).
    pub fn split_timeline_clip_at_time(&mut self, clip_id: u64, split_time_secs: f64) -> bool {
        let Some(idx) = self.timeline_clips.iter().position(|c| c.id == clip_id) else {
            return false;
        };
        let clip = self.timeline_clips[idx].clone();
        if self.is_track_locked(clip.track_index) {
            return false;
        }
        if split_time_secs <= clip.start_secs + 0.08 || split_time_secs >= clip.end_secs() - 0.08 {
            return false;
        }
        let split_offset = split_time_secs - clip.start_secs;
        let speed = f64::from(clip.meta.speed_rate.clamp(0.1, 100.0));
        let split_src = if clip.quick_tools.reversed {
            (clip.trim_out_secs - split_offset * speed).clamp(clip.trim_in_secs, clip.trim_out_secs)
        } else {
            (clip.trim_in_secs + split_offset * speed).clamp(clip.trim_in_secs, clip.trim_out_secs)
        };
        let was_selected = self.is_timeline_clip_selected(clip_id);
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();

        let right_id = self.next_timeline_clip_id;
        self.next_timeline_clip_id += 1;

        let (left_kf, right_kf) = clip.transform_keyframes.slice_for_split(split_offset);
        if clip.quick_tools.reversed {
            self.timeline_clips[idx].trim_in_secs = split_src;
            self.timeline_clips[idx].trim_out_secs = clip.trim_out_secs;
        } else {
            self.timeline_clips[idx].trim_out_secs = split_src;
        }
        self.timeline_clips[idx].transform_keyframes = left_kf;
        let mut right_tools = clip.quick_tools;
        right_tools.extracted_audio_clip_id = None;
        let (right_in, right_out) = if clip.quick_tools.reversed {
            (clip.trim_in_secs, split_src)
        } else {
            (split_src, clip.trim_out_secs)
        };
        let right = TimelineClip {
            id: right_id,
            media_id: clip.media_id,
            track_index: clip.track_index,
            start_secs: split_time_secs,
            trim_in_secs: right_in,
            trim_out_secs: right_out,
            transform: clip.transform,
            transform_keyframes: right_kf,
            blend: clip.blend,
            volume_db: clip.volume_db,
            disabled: clip.disabled,
            quick_tools: right_tools,
            meta: clip.meta.clone_for_split(),
        };
        let prev_markers = self.timeline_markers.clone();
        self.timeline_clips.insert(idx + 1, right);
        self.distribute_clip_markers_after_split(
            clip.id,
            right_id,
            split_src,
            clip.quick_tools.reversed,
        );
        if self.timeline_markers != prev_markers
            && let Some(undo_idx) = self.timeline_undo_stack.len().checked_sub(1)
        {
            self.marker_undo_stack.retain(|(i, _)| *i < undo_idx);
            self.marker_undo_stack.push((undo_idx, prev_markers));
            self.marker_redo_stack.clear();
        }
        // CapCut 10.0 `Split (B)` (`media_1797166246972_188006fc.mp4` `split_10_12.png` vs `frame_20..22`):
        // if the split clip was selected, advance selection to its newly created right piece;
        // if it was unselected, leave existing selection untouched.
        if was_selected {
            if self.selected_timeline_clip_id == Some(clip_id) {
                self.selected_timeline_clip_id = Some(right_id);
            }
            if let Some(slot) = self
                .selected_timeline_clip_ids
                .iter_mut()
                .find(|id| **id == clip_id)
            {
                *slot = right_id;
            } else {
                self.selected_timeline_clip_ids.push(right_id);
            }
        }
        true
    }

    /// CapCut 10.0 `MainTimeLineCanvasModelImpl::selectForwardSegments` (`Select leftward`, `[`,
    /// `VECreator.dll` `0x18273faf0..0x18273fe6c`): selects every unlocked clip across ALL tracks
    /// whose `start_secs < cursor_time_secs` (including any clip straddling `cursor_time_secs`).
    pub fn select_timeline_clips_leftward(&mut self, cursor_time_secs: f64) -> Vec<u64> {
        let t = cursor_time_secs.max(0.0);
        let ids: Vec<u64> = self
            .timeline_clips
            .iter()
            .filter(|c| !self.is_track_locked(c.track_index) && c.start_secs < t)
            .map(|c| c.id)
            .collect();
        self.set_timeline_clip_selection(ids.clone());
        ids
    }

    /// CapCut 10.0 `MainTimeLineCanvasModelImpl::selectBackwardSegments` (`Select rightward`, `]`,
    /// `VECreator.dll` `0x18273f190..0x18273f50c`): selects every unlocked clip across ALL tracks
    /// whose `end_secs() > cursor_time_secs` (including any clip straddling `cursor_time_secs`).
    pub fn select_timeline_clips_rightward(&mut self, cursor_time_secs: f64) -> Vec<u64> {
        let t = cursor_time_secs.max(0.0);
        let ids: Vec<u64> = self
            .timeline_clips
            .iter()
            .filter(|c| !self.is_track_locked(c.track_index) && c.end_secs() > t)
            .map(|c| c.id)
            .collect();
        self.set_timeline_clip_selection(ids.clone());
        ids
    }

    /// Shifts a group of unlocked clips horizontally by `delta_secs`, clamping against `t = 0.0`
    /// and any non-group clips on the same track so dragging a `Select leftward`/`Select rightward`
    /// selection never overlaps unrelated segments (`MainTimeLine.qml:892-915`).
    pub fn shift_timeline_clips_horizontally(&mut self, clip_ids: &[u64], delta_secs: f64) -> bool {
        if clip_ids.is_empty() || delta_secs.abs() <= 1e-6 {
            return false;
        }
        let mut min_delta = f64::NEG_INFINITY;
        let mut max_delta = f64::INFINITY;
        let mut movable_ids = Vec::new();
        for c in &self.timeline_clips {
            if !clip_ids.contains(&c.id) || self.is_track_locked(c.track_index) {
                continue;
            }
            movable_ids.push(c.id);
            min_delta = min_delta.max(-c.start_secs);
            for other in &self.timeline_clips {
                if other.track_index != c.track_index || clip_ids.contains(&other.id) {
                    continue;
                }
                if other.end_secs() <= c.start_secs + 1e-4 {
                    min_delta = min_delta.max(other.end_secs() - c.start_secs);
                } else if other.start_secs >= c.end_secs() - 1e-4 {
                    max_delta = max_delta.min(other.start_secs - c.end_secs());
                }
            }
        }
        if movable_ids.is_empty() {
            return false;
        }
        let clamped = delta_secs.clamp(min_delta, max_delta);
        if clamped.abs() <= 1e-6 {
            return false;
        }
        for c in &mut self.timeline_clips {
            if movable_ids.contains(&c.id) {
                c.start_secs = (c.start_secs + clamped).max(0.0);
            }
        }
        true
    }

    /// CapCut 10.0 `MainTimeLineHighlightTipsSegment.qml` multi-clip horizontal drag preview:
    /// returns `(track_index, start_secs, end_secs)` for every dragged unlocked clip's dark gray
    /// rounded placeholder slot (respecting `main_track_magnet` compaction & reordering on Main Track).
    #[must_use]
    pub fn preview_group_drag_placeholders(
        &self,
        clip_ids: &[u64],
        delta_secs: f64,
    ) -> Vec<(usize, f64, f64)> {
        let mut out = Vec::new();
        if clip_ids.is_empty() {
            return out;
        }
        // Main Track (`track_index == 0`)
        if !self.is_track_locked(0) {
            let mut dragged_main: Vec<&TimelineClip> = self
                .timeline_clips
                .iter()
                .filter(|c| c.track_index == 0 && clip_ids.contains(&c.id))
                .collect();
            dragged_main.sort_by(|a, b| a.start_secs.total_cmp(&b.start_secs).then(a.id.cmp(&b.id)));
            if !dragged_main.is_empty() {
                if self.timeline.main_track_magnet {
                    let mut unselected: Vec<&TimelineClip> = self
                        .timeline_clips
                        .iter()
                        .filter(|c| c.track_index == 0 && !clip_ids.contains(&c.id))
                        .collect();
                    unselected.sort_by(|a, b| a.start_secs.total_cmp(&b.start_secs).then(a.id.cmp(&b.id)));
                    let target_start = (dragged_main[0].start_secs + delta_secs).max(0.0);
                    let insert_at = unselected
                        .iter()
                        .take_while(|c| (c.start_secs + c.duration_secs() * 0.5) < target_start)
                        .count();
                    let mut cursor: f64 = unselected[..insert_at].iter().map(|c| c.duration_secs()).sum();
                    for c in dragged_main {
                        let dur = c.duration_secs();
                        out.push((0, cursor, cursor + dur));
                        cursor += dur;
                    }
                } else {
                    let clamped = self.clamped_track_group_delta(0, clip_ids, delta_secs);
                    for c in dragged_main {
                        let s = (c.start_secs + clamped).max(0.0);
                        out.push((0, s, s + c.duration_secs()));
                    }
                }
            }
        }
        // Overlay tracks (`1..AUDIO_TRACK_INDEX_BASE`) and Audio tracks (`>= AUDIO_TRACK_INDEX_BASE`)
        let max_ov = self.overlay_track_count();
        let audio_count = self.audio_track_count();
        for ti in (1..=max_ov).chain((0..audio_count).map(audio_track_index)) {
            if self.is_track_locked(ti) {
                continue;
            }
            let dragged_ov: Vec<&TimelineClip> = self
                .timeline_clips
                .iter()
                .filter(|c| c.track_index == ti && clip_ids.contains(&c.id))
                .collect();
            if dragged_ov.is_empty() {
                continue;
            }
            let clamped = self.clamped_track_group_delta(ti, clip_ids, delta_secs);
            for c in dragged_ov {
                let s = (c.start_secs + clamped).max(0.0);
                out.push((ti, s, s + c.duration_secs()));
            }
        }
        out
    }

    fn clamped_track_group_delta(&self, track_index: usize, clip_ids: &[u64], delta_secs: f64) -> f64 {
        let mut min_delta = f64::NEG_INFINITY;
        let mut max_delta = f64::INFINITY;
        let mut any = false;
        for c in &self.timeline_clips {
            if c.track_index != track_index || !clip_ids.contains(&c.id) {
                continue;
            }
            any = true;
            min_delta = min_delta.max(-c.start_secs);
            for other in &self.timeline_clips {
                if other.track_index != track_index || clip_ids.contains(&other.id) {
                    continue;
                }
                if other.end_secs() <= c.start_secs + 1e-4 {
                    min_delta = min_delta.max(other.end_secs() - c.start_secs);
                } else if other.start_secs >= c.end_secs() - 1e-4 {
                    max_delta = max_delta.min(other.start_secs - c.end_secs());
                }
            }
        }
        if !any {
            0.0
        } else {
            delta_secs.clamp(min_delta, max_delta)
        }
    }

    /// Commits a CapCut 10.0 horizontal multi-clip group drag (`Select leftward`/`Select rightward` or
    /// multi-selected drag) in a single undoable step:
    /// - When `main_track_magnet` is ON: reorders dragged Main-track clips cleanly into their target
    ///   slot with zero gap (so dragging trailing clips right and dropping snaps back cleanly!).
    /// - When `main_track_magnet` is OFF: shifts Main-track clips freely without overlapping.
    /// - Overlay tracks (`track_index >= 1`) shift horizontally by clamped `delta_secs`.
    pub fn commit_group_drag_horizontally(&mut self, clip_ids: &[u64], delta_secs: f64) -> bool {
        if clip_ids.is_empty() || delta_secs.abs() <= 1e-4 {
            return false;
        }
        let prev = self.timeline_clips.clone();
        // 1. Main track
        if !self.is_track_locked(0) {
            let has_dragged_main = self
                .timeline_clips
                .iter()
                .any(|c| c.track_index == 0 && clip_ids.contains(&c.id));
            if has_dragged_main {
                if self.timeline.main_track_magnet {
                    let mut dragged_main: Vec<TimelineClip> = self
                        .timeline_clips
                        .iter()
                        .filter(|c| c.track_index == 0 && clip_ids.contains(&c.id))
                        .cloned()
                        .collect();
                    dragged_main.sort_by(|a, b| a.start_secs.total_cmp(&b.start_secs).then(a.id.cmp(&b.id)));
                    let mut unselected: Vec<TimelineClip> = self
                        .timeline_clips
                        .iter()
                        .filter(|c| c.track_index == 0 && !clip_ids.contains(&c.id))
                        .cloned()
                        .collect();
                    unselected.sort_by(|a, b| a.start_secs.total_cmp(&b.start_secs).then(a.id.cmp(&b.id)));
                    let target_start = (dragged_main[0].start_secs + delta_secs).max(0.0);
                    let insert_at = unselected
                        .iter()
                        .take_while(|c| (c.start_secs + c.duration_secs() * 0.5) < target_start)
                        .count();
                    let mut ordered_main = Vec::with_capacity(unselected.len() + dragged_main.len());
                    ordered_main.extend(unselected[..insert_at].iter().cloned());
                    ordered_main.extend(dragged_main);
                    ordered_main.extend(unselected[insert_at..].iter().cloned());
                    let mut cursor = 0.0;
                    for c in &mut ordered_main {
                        c.start_secs = cursor;
                        cursor += c.duration_secs();
                    }
                    let overlays: Vec<TimelineClip> = self
                        .timeline_clips
                        .iter()
                        .filter(|c| c.track_index != 0)
                        .cloned()
                        .collect();
                    self.timeline_clips = ordered_main;
                    self.timeline_clips.extend(overlays);
                } else {
                    let clamped = self.clamped_track_group_delta(0, clip_ids, delta_secs);
                    if clamped.abs() > 1e-6 {
                        for c in &mut self.timeline_clips {
                            if c.track_index == 0 && clip_ids.contains(&c.id) {
                                c.start_secs = (c.start_secs + clamped).max(0.0);
                            }
                        }
                    }
                }
            }
        }
        // 2. Overlay tracks & dedicated Audio tracks
        let max_ov = self.overlay_track_count();
        let audio_count = self.audio_track_count();
        for ti in (1..=max_ov).chain((0..audio_count).map(audio_track_index)) {
            if self.is_track_locked(ti) {
                continue;
            }
            let clamped = self.clamped_track_group_delta(ti, clip_ids, delta_secs);
            if clamped.abs() > 1e-6 {
                for c in &mut self.timeline_clips {
                    if c.track_index == ti && clip_ids.contains(&c.id) {
                        c.start_secs = (c.start_secs + clamped).max(0.0);
                    }
                }
            }
        }
        if self.timeline_clips != prev {
            self.timeline_undo_stack.push(prev);
            self.timeline_redo_stack.clear();
            true
        } else {
            false
        }
    }

    /// Trims either a single clip or all multi-selected unlocked clips (`multi_cutLeft`/`multi_cutRight`)
    /// on the requested edge by `delta_secs`, immediately compacting Main Track when magnet is ON.
    pub fn trim_selected_timeline_clips(&mut self, anchor_clip_id: u64, is_left: bool, delta_secs: f64) -> bool {
        self.trim_selected_timeline_clips_live(anchor_clip_id, is_left, delta_secs, false)
    }

    /// Live-drag variant of [`Self::trim_selected_timeline_clips`]. When `defer_magnet_compact` is
    /// `true` during a Main Track left-edge trim with `main_track_magnet` enabled, the clip's right
    /// edge stays pinned and `start_secs` moves directly with the cursor (leaving a temporary left
    /// gap) until [`Self::finish_main_track_trim_magnet`] compacts track 0 on mouse release,
    /// matching CapCut `10.1.0.4336` `MainTimeLineSegmentViewModel::cutLeftPositionChanged` / `cutLeftFinished`.
    pub fn trim_selected_timeline_clips_live(
        &mut self,
        anchor_clip_id: u64,
        is_left: bool,
        delta_secs: f64,
        defer_magnet_compact: bool,
    ) -> bool {
        let sel = self.selected_timeline_clip_ids_effective();
        if sel.len() > 1 && sel.contains(&anchor_clip_id) {
            let mut any = false;
            for cid in sel {
                if self.trim_timeline_clip_live(cid, is_left, delta_secs, defer_magnet_compact) {
                    any = true;
                }
            }
            any
        } else {
            self.trim_timeline_clip_live(anchor_clip_id, is_left, delta_secs, defer_magnet_compact)
        }
    }

    /// `Delete left (Q)`: trims the portion of the selected (or playhead-covered) unlocked clip
    /// to the left of `timeline_playhead_secs`, compacting Main Track when magnet is ON.
    pub fn delete_left_of_playhead(&mut self) -> bool {
        self.delete_side_at_playhead(true)
    }

    /// `Delete right (W)`: trims the portion of the selected (or playhead-covered) unlocked clip
    /// to the right of `timeline_playhead_secs`, compacting Main Track when magnet is ON.
    pub fn delete_right_of_playhead(&mut self) -> bool {
        self.delete_side_at_playhead(false)
    }

    fn delete_side_at_playhead(&mut self, delete_left: bool) -> bool {
        let t = self.timeline_playhead_secs;
        let sel_ids = self.selected_timeline_clip_ids_effective();
        let target_idx = self
            .timeline_clips
            .iter()
            .position(|c| {
                sel_ids.contains(&c.id)
                    && !self.is_track_locked(c.track_index)
                    && t > c.start_secs + 0.08
                    && t < c.end_secs() - 0.08
            })
            .or_else(|| {
                self.timeline_clips
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| {
                        !self.is_track_locked(c.track_index)
                            && t > c.start_secs + 0.08
                            && t < c.end_secs() - 0.08
                    })
                    .max_by_key(|(_, c)| (c.track_index, c.id))
                    .map(|(idx, _)| idx)
            });
        let Some(idx) = target_idx else {
            return false;
        };
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();

        let clip_id = self.timeline_clips[idx].id;
        let track_index = self.timeline_clips[idx].track_index;
        let link_overlays =
            track_index == 0 && self.timeline.main_track_magnet && self.timeline.linkage && self.timeline.linkage_settings.overlay;
        let main_before: Vec<(u64, f64, f64)> = if link_overlays {
            self.timeline_clips
                .iter()
                .filter(|c| c.track_index == 0)
                .map(|c| (c.id, c.start_secs, c.end_secs()))
                .collect()
        } else {
            Vec::new()
        };
        let overlay_parents = if link_overlays {
            self.collect_linked_overlay_parents(&main_before)
        } else {
            Vec::new()
        };

        let split_src = self.timeline_clips[idx].trim_in_secs + (t - self.timeline_clips[idx].start_secs);
        if delete_left {
            self.timeline_clips[idx].trim_in_secs = split_src;
            self.timeline_clips[idx].start_secs = t;
            if track_index == 0 && self.timeline.main_track_magnet {
                self.compact_main_track();
                if link_overlays {
                    self.apply_linked_overlay_shifts(&overlay_parents);
                }
            }
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == clip_id) {
                self.timeline_playhead_secs = c.start_secs;
            }
        } else {
            self.timeline_clips[idx].trim_out_secs = split_src;
            if track_index == 0 && self.timeline.main_track_magnet {
                self.compact_main_track();
                if link_overlays {
                    self.apply_linked_overlay_shifts(&overlay_parents);
                }
            }
        }
        self.select_single_timeline_clip(clip_id);
        let total = self.timeline_duration_secs();
        if self.timeline_playhead_secs > total {
            self.timeline_playhead_secs = total;
        }
        self.is_playing = false;
        true
    }

    /// `Activate/Deactivate clip (V)`: toggles `disabled` on all selected unlocked clips in a
    /// single undoable edit (deactivates if any selected clip is active; reactivates if all are disabled).
    pub fn toggle_activate_selected_clips(&mut self) -> bool {
        let targets: Vec<u64> = self
            .selected_timeline_clip_ids_effective()
            .into_iter()
            .filter(|id| {
                self.timeline_clips
                    .iter()
                    .find(|c| c.id == *id)
                    .is_some_and(|c| !self.is_track_locked(c.track_index))
            })
            .collect();
        if targets.is_empty() {
            return false;
        }
        let any_active = self
            .timeline_clips
            .iter()
            .any(|c| targets.contains(&c.id) && !c.disabled);
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        for c in &mut self.timeline_clips {
            if targets.contains(&c.id) {
                c.disabled = any_active;
            }
        }
        true
    }

    /// Adjusts `volume_db` by `delta_db` (e.g. `±0.1 dB` via `Ctrl+.` / `Ctrl+,`) across all
    /// selected unlocked clips, clamped cleanly to `[VOLUME_DB_MIN, VOLUME_DB_MAX]`.
    pub fn adjust_selected_clips_volume_db(&mut self, delta_db: f32) -> bool {
        let targets: Vec<u64> = self
            .selected_timeline_clip_ids_effective()
            .into_iter()
            .filter(|id| {
                self.timeline_clips
                    .iter()
                    .find(|c| c.id == *id)
                    .is_some_and(|c| !self.is_track_locked(c.track_index))
            })
            .collect();
        if targets.is_empty() {
            return false;
        }
        let mut will_change = false;
        for c in &self.timeline_clips {
            if targets.contains(&c.id) {
                let next = ((c.volume_db + delta_db) * 10.0).round() / 10.0;
                let clamped = next.clamp(VOLUME_DB_MIN, VOLUME_DB_MAX);
                if (clamped - c.volume_db).abs() > 1e-4 {
                    will_change = true;
                    break;
                }
            }
        }
        if !will_change {
            return false;
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        for c in &mut self.timeline_clips {
            if targets.contains(&c.id) {
                let next = ((c.volume_db + delta_db) * 10.0).round() / 10.0;
                c.volume_db = next.clamp(VOLUME_DB_MIN, VOLUME_DB_MAX);
            }
        }
        true
    }

    /// `Select by clip (Shift+X)`: selects all unlocked clips intersecting `timeline_playhead_secs`.
    pub fn select_clips_at_playhead(&mut self) -> bool {
        let t = self.timeline_playhead_secs;
        let ids: Vec<u64> = self
            .timeline_clips
            .iter()
            .filter(|c| {
                !self.is_track_locked(c.track_index)
                    && t >= c.start_secs - 1e-4
                    && t <= c.end_secs() + 1e-4
            })
            .map(|c| c.id)
            .collect();
        if ids.is_empty() {
            return false;
        }
        self.clear_media_selection();
        self.set_timeline_clip_selection(ids);
        true
    }

    /// `Select all (Ctrl+A)`: matches CapCut 10.0 `MainTimeLineCanvasModelImpl::selectAllSegments`
    /// (`VECreator.dll` `0x18273ed20..0x18273f188` + `0x1827df6b0` `isTrackLocked()`):
    /// selects every clip across all unlocked tracks (Main Track, Overlay Video tracks, dedicated
    /// Audio tracks, and unlocked Caption tracks — including hidden/muted tracks and deactivated
    /// clips), skips clips on locked tracks, preserves `timeline_playhead_secs`, and clears any
    /// Media bin selection.
    pub fn select_all_timeline_clips(&mut self) -> bool {
        if self.timeline_clips.is_empty() && self.caption_clips.is_empty() {
            return false;
        }
        let ids: Vec<u64> = self
            .timeline_clips
            .iter()
            .filter(|c| !self.is_track_locked(c.track_index))
            .map(|c| c.id)
            .collect();
        let cap_ids: Vec<u64> = if self.caption_track_locked {
            Vec::new()
        } else {
            self.caption_clips.iter().map(|c| c.id).collect()
        };
        if ids.is_empty() && cap_ids.is_empty() {
            self.clear_timeline_selection();
            return false;
        }
        self.clear_media_selection();
        self.set_timeline_clip_selection(ids);
        self.set_caption_clip_selection(cap_ids);
        true
    }

    /// `Paste (Ctrl+V)`: pastes copied Timeline clip(s) at `timeline_playhead_secs` preserving
    /// relative timing, transforms, and volume in one undoable edit.
    pub fn paste_timeline_clips_at_playhead(&mut self, clips: &[TimelineClip]) -> Vec<u64> {
        if clips.is_empty() {
            return Vec::new();
        }
        let min_start = clips
            .iter()
            .map(|c| c.start_secs)
            .fold(f64::INFINITY, f64::min);
        if !min_start.is_finite() {
            return Vec::new();
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();

        let base_t = self.timeline_playhead_secs.max(0.0);
        let mut created_ids = Vec::with_capacity(clips.len());
        let mut ordered = clips.to_vec();
        ordered.sort_by(|a, b| {
            a.track_index
                .cmp(&b.track_index)
                .then_with(|| a.start_secs.total_cmp(&b.start_secs))
        });

        for src in ordered {
            let rel = (src.start_secs - min_start).max(0.0);
            let target_start = base_t + rel;
            let clip_dur = src.duration_secs();
            let clip_id = self.next_timeline_clip_id;
            self.next_timeline_clip_id += 1;

            if src.track_index == 0
                && self.timeline.main_track_magnet
                && !self.is_track_locked(0)
            {
                let mut main_clips: Vec<TimelineClip> = Vec::new();
                let mut other_clips: Vec<TimelineClip> = Vec::new();
                for c in self.timeline_clips.drain(..) {
                    if c.track_index == 0 {
                        main_clips.push(c);
                    } else {
                        other_clips.push(c);
                    }
                }
                main_clips.sort_by(|a, b| a.start_secs.total_cmp(&b.start_secs));
                let insert_pos = if let Some(last) = main_clips.last() {
                    if target_start >= last.end_secs() - 1e-4 {
                        main_clips.len()
                    } else {
                        main_clips
                            .iter()
                            .position(|c| {
                                target_start <= c.start_secs + c.duration_secs() * 0.5 + 1e-4
                            })
                            .unwrap_or(main_clips.len())
                    }
                } else {
                    0
                };
                let mut pasted = src;
                pasted.id = clip_id;
                pasted.track_index = 0;
                pasted.start_secs = target_start;
                main_clips.insert(insert_pos, pasted);
                let mut cursor = 0.0;
                for c in &mut main_clips {
                    c.start_secs = cursor;
                    cursor = c.end_secs();
                }
                self.timeline_clips = main_clips;
                self.timeline_clips.extend(other_clips);
            } else if is_audio_track_index(src.track_index) {
                let mut chosen_track = src.track_index;
                if self.is_track_locked(chosen_track)
                    || self.has_overlap_on_track(chosen_track, target_start, clip_dur, None)
                {
                    chosen_track = self.find_free_audio_track(target_start, clip_dur);
                }
                let mut pasted = src;
                pasted.id = clip_id;
                pasted.track_index = chosen_track;
                pasted.start_secs = target_start;
                self.timeline_clips.push(pasted);
            } else {
                let mut chosen_track = src.track_index;
                if self.is_track_locked(chosen_track)
                    || self.has_overlap_on_track(chosen_track, target_start, clip_dur, None)
                {
                    let max_existing = self.overlay_track_count();
                    let first = usize::from(self.is_track_locked(0));
                    chosen_track = (first..=max_existing)
                        .find(|&t| {
                            !self.is_track_locked(t)
                                && !self.has_overlap_on_track(t, target_start, clip_dur, None)
                        })
                        .unwrap_or(max_existing + 1);
                }
                let mut pasted = src;
                pasted.id = clip_id;
                pasted.track_index = chosen_track;
                pasted.start_secs = target_start;
                self.timeline_clips.push(pasted);
            }
            created_ids.push(clip_id);
        }

        self.sync_overlay_tracks();
        self.clear_media_selection();
        self.set_timeline_clip_selection(created_ids.clone());
        self.is_playing = false;
        created_ids
    }

    /// Flips horizontal mirror (`Mirror`, `mirror_1.svg`) on the selected unlocked visual clip(s)
    /// as an undoable edit.
    pub fn mirror_selected_timeline_clip(&mut self) -> bool {
        let targets: Vec<u64> = self
            .selected_timeline_clip_ids_effective()
            .into_iter()
            .filter(|id| {
                self.timeline_clips
                    .iter()
                    .find(|c| c.id == *id)
                    .is_some_and(|c| {
                        !self.is_track_locked(c.track_index)
                            && matches!(
                                self.effective_clip_kind(c),
                                Some(MediaAssetKind::Video | MediaAssetKind::Photo)
                            )
                    })
            })
            .collect();
        if targets.is_empty() {
            return false;
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        for c in &mut self.timeline_clips {
            if targets.contains(&c.id) {
                c.quick_tools.mirror_h = !c.quick_tools.mirror_h;
            }
        }
        true
    }

    /// Returns `true` when CapCut `10.1.0.4336` `MainTimeLineVideoToolBarModelImpl::updateFreezeState`
    /// (`VECreator.dll` `0x18290cbd0..0x18290cfeb`) enables `Freeze`:
    /// - Selected clip is an unlocked, non-frozen `Video` clip (photos & existing freeze segments are disabled).
    /// - Playhead lies within the selected clip's timeline range (`cursor out of slot time` disables Freeze).
    #[must_use]
    pub fn can_freeze_selected_timeline_clip(&self) -> bool {
        let Some(clip) = self.selected_timeline_clip() else {
            return false;
        };
        if self.is_track_locked(clip.track_index)
            || clip.quick_tools.frozen_frame_secs.is_some()
            || self.effective_clip_kind(clip) != Some(MediaAssetKind::Video)
        {
            return false;
        }
        let t = self.timeline_playhead_secs;
        t >= clip.start_secs - 1e-4 && t <= clip.end_secs() + 1e-4
    }

    /// Returns `true` when at least one selected clip is an unlocked, non-frozen `Video` clip
    /// eligible for CapCut `10.1.0.4336` `Reverse`.
    #[must_use]
    pub fn can_reverse_selected_timeline_clip(&self) -> bool {
        self.selected_timeline_clip_ids_effective()
            .into_iter()
            .any(|id| {
                self.timeline_clips
                    .iter()
                    .find(|c| c.id == id)
                    .is_some_and(|c| {
                        !self.is_track_locked(c.track_index)
                            && c.quick_tools.frozen_frame_secs.is_none()
                            && self.effective_clip_kind(c) == Some(MediaAssetKind::Video)
                    })
            })
    }

    /// Returns `true` when at least one selected clip is an unlocked visual clip (`Video` or `Photo`,
    /// including frozen segments) eligible for CapCut `10.1.0.4336` `Mirror` / `Rotate`.
    #[must_use]
    pub fn can_mirror_or_rotate_selected_timeline_clip(&self) -> bool {
        self.selected_timeline_clip_ids_effective()
            .into_iter()
            .any(|id| {
                self.timeline_clips
                    .iter()
                    .find(|c| c.id == id)
                    .is_some_and(|c| {
                        !self.is_track_locked(c.track_index)
                            && matches!(
                                self.effective_clip_kind(c),
                                Some(MediaAssetKind::Video | MediaAssetKind::Photo)
                            )
                    })
            })
    }

    /// Rotates the selected unlocked visual clip(s) by `+90°` clockwise (`Rotate`, `rotate_1.svg`),
    /// matching CapCut `10.1.0.4336` `VECreator.dll` `0x1829076af..0x1829077b4` (`KFTypeRotation`):
    /// - Evaluates current effective rotation at the playhead (including keyframe interpolation).
    /// - Truncates to integer degrees and adds `+90°` (`0 -> 90 -> 180 -> 270 -> 360`), clamped to
    ///   `TRANSFORM_ROTATE_MAX` (no `-180°..180°` wrap).
    /// - Writes via `write_clip_transform_channel` so active rotation keyframes update in place.
    pub fn rotate_selected_timeline_clip_90(&mut self) -> bool {
        let targets: Vec<u64> = self
            .selected_timeline_clip_ids_effective()
            .into_iter()
            .filter(|id| {
                self.timeline_clips
                    .iter()
                    .find(|c| c.id == *id)
                    .is_some_and(|c| {
                        !self.is_track_locked(c.track_index)
                            && matches!(
                                self.effective_clip_kind(c),
                                Some(MediaAssetKind::Video | MediaAssetKind::Photo)
                            )
                    })
            })
            .collect();
        if targets.is_empty() {
            return false;
        }
        let playhead = self.timeline_playhead_secs;
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        for c in &mut self.timeline_clips {
            if targets.contains(&c.id) {
                let cur = c.effective_transform_at(playhead).rotate_deg;
                let next = (cur.trunc() + 90.0).clamp(
                    capcut_core::editor::TRANSFORM_ROTATE_MIN,
                    capcut_core::editor::TRANSFORM_ROTATE_MAX,
                );
                let clean = if next.abs() < 1e-4 { 0.0 } else { next };
                crate::transform_ops::write_clip_transform_channel(
                    c,
                    capcut_core::editor::TransformChannel::RotateDeg,
                    clean,
                    playhead,
                );
            }
        }
        true
    }

    /// Commits CapCut `10.1.0.4336` `Reverse` state on explicit target clip IDs as one atomic
    /// undoable edit, recording optional cached `reversed_source_range` windows and clearing
    /// mutually-exclusive CapCut voice effects (`Enhance voice`, `Isolate voice`, `Voice changer`)
    /// when enabling reverse (`VECreator.dll` `pc_voice_improve_back_continue` / `pc_separate_reverse`).
    pub fn set_reversed_for_timeline_clips(
        &mut self,
        clip_ids: &[u64],
        reversed: bool,
        source_ranges: &[(u64, (f64, f64))],
    ) -> bool {
        let targets: Vec<u64> = clip_ids
            .iter()
            .copied()
            .filter(|id| {
                self.timeline_clips
                    .iter()
                    .find(|c| c.id == *id)
                    .is_some_and(|c| {
                        !self.is_track_locked(c.track_index)
                            && c.quick_tools.frozen_frame_secs.is_none()
                            && self.effective_clip_kind(c) == Some(MediaAssetKind::Video)
                    })
            })
            .collect();
        if targets.is_empty() {
            return false;
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        for c in &mut self.timeline_clips {
            if targets.contains(&c.id) {
                c.quick_tools.reversed = reversed;
                if reversed {
                    let range = source_ranges
                        .iter()
                        .find_map(|(id, r)| (*id == c.id).then_some(*r))
                        .unwrap_or((c.trim_in_secs, c.trim_out_secs));
                    c.quick_tools.reversed_source_range = Some(range);
                    c.quick_tools.enhance_voice = false;
                    c.quick_tools.vocal_isolation = false;
                    c.meta.audio_basic.voice_filter_id = None;
                    c.meta.audio_basic.voice_character_id = None;
                    c.meta.audio_basic.speech_to_song_id = None;
                } else {
                    c.quick_tools.reversed_source_range = None;
                }
            }
        }
        true
    }

    /// Toggles reverse playback (`Reverse`, `reverse_1.svg`) on the selected unlocked non-frozen
    /// Video clip(s) as an undoable edit.
    pub fn toggle_reverse_selected_timeline_clip(&mut self) -> bool {
        let targets: Vec<u64> = self
            .selected_timeline_clip_ids_effective()
            .into_iter()
            .filter(|id| {
                self.timeline_clips
                    .iter()
                    .find(|c| c.id == *id)
                    .is_some_and(|c| {
                        !self.is_track_locked(c.track_index)
                            && c.quick_tools.frozen_frame_secs.is_none()
                            && self.effective_clip_kind(c) == Some(MediaAssetKind::Video)
                    })
            })
            .collect();
        if targets.is_empty() {
            return false;
        }
        let next_reversed = !self
            .timeline_clips
            .iter()
            .find(|c| c.id == targets[0])
            .is_some_and(|c| c.quick_tools.reversed);
        self.set_reversed_for_timeline_clips(&targets, next_reversed, &[])
    }

    /// Detailed CapCut `10.1.0.4336` `MainTimeLineVideoToolBarModelImpl::freezeClicked`
    /// (`VECreator.dll` `0x1828f7555..0x1828f835c`) execution:
    /// - Rejects when playhead is outside the clip or clip is locked/photo/audio/already frozen.
    /// - Enforces CapCut's exact `2 * frame_duration` minimum clip length check (`0x1828f758f`),
    ///   returning `FreezeClipOutcome::TooShort` (`"Clip is too short to freeze"`).
    /// - Computes the exact source frame timestamp honoring BOTH `reversed` and `speed_rate`.
    /// - Inserts a `3.0s` audio-free frozen still segment at start, middle (splitting clip cleanly
    ///   for both forward & reversed clips), or end (`freeze at end: yes`), selects the new frozen
    ///   segment, parks playhead on the frozen frame, and ripples Main Track + linked overlays.
    pub fn freeze_selected_timeline_clip_at_playhead_detailed(&mut self) -> FreezeClipOutcome {
        if !self.can_freeze_selected_timeline_clip() {
            return FreezeClipOutcome::Unavailable;
        }
        let Some(sel_id) = self.selected_timeline_clip_id else {
            return FreezeClipOutcome::Unavailable;
        };
        let Some(idx) = self.timeline_clips.iter().position(|c| c.id == sel_id) else {
            return FreezeClipOutcome::Unavailable;
        };
        let clip = self.timeline_clips[idx].clone();
        let fps = f64::from(
            self.media_by_id(clip.media_id)
                .map_or(30.0_f32, |a| a.fps)
                .clamp(1.0, 240.0),
        );
        let frame_dur = 1.0 / fps;
        // Exact CapCut `10.1.0.4336` `0x1828f758f..0x1828f75be`: `duration < 2 * frame_duration`
        // -> toast `pc_the_clip_length_is_too_small_to_freeze` (`"Clip is too short to freeze"`).
        if clip.duration_secs() + 1e-6 < frame_dur * 2.0 {
            return FreezeClipOutcome::TooShort;
        }

        const FREEZE_DUR: f64 = FREEZE_DEFAULT_DURATION_SECS;
        let t = self.timeline_playhead_secs.clamp(clip.start_secs, clip.end_secs());
        let dur = clip.duration_secs();
        let rel = (t - clip.start_secs).clamp(0.0, dur);
        let speed = f64::from(clip.meta.speed_rate.clamp(0.1, 100.0));
        let src_offset = rel * speed;
        let edge_eps = (frame_dur * 1.5).max(0.04).min(dur * 0.45);
        let at_start = rel <= edge_eps;
        let at_end = rel >= dur - edge_eps;
        let strictly_inside = !at_start && !at_end;

        let max_valid_src = (clip.trim_out_secs - frame_dur * 0.5).max(clip.trim_in_secs);
        let split_src_t = if clip.quick_tools.reversed {
            (clip.trim_out_secs - src_offset).clamp(clip.trim_in_secs, clip.trim_out_secs)
        } else {
            (clip.trim_in_secs + src_offset).clamp(clip.trim_in_secs, clip.trim_out_secs)
        };
        let frozen_frame_t = if at_end && !clip.quick_tools.reversed {
            max_valid_src
        } else if at_start && clip.quick_tools.reversed {
            max_valid_src
        } else {
            split_src_t.clamp(clip.trim_in_secs, max_valid_src)
        };

        let link_overlays = clip.track_index == 0
            && self.timeline.main_track_magnet
            && self.timeline.linkage
            && self.timeline.linkage_settings.overlay;
        let main_before: Vec<(u64, f64, f64)> = if link_overlays {
            self.timeline_clips
                .iter()
                .filter(|c| c.track_index == 0)
                .map(|c| (c.id, c.start_secs, c.end_secs()))
                .collect()
        } else {
            Vec::new()
        };
        let overlay_parents = if link_overlays {
            self.collect_linked_overlay_parents(&main_before)
        } else {
            Vec::new()
        };

        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();

        let freeze_id = self.next_timeline_clip_id;
        self.next_timeline_clip_id += 1;
        let mut freeze_tools = clip.quick_tools;
        freeze_tools.frozen_frame_secs = Some(frozen_frame_t);
        freeze_tools.reversed = false;
        freeze_tools.reversed_source_range = None;
        freeze_tools.audio_extracted = true;
        freeze_tools.extracted_audio_clip_id = None;
        freeze_tools.is_extracted_audio = false;

        let freeze_start = if at_start {
            clip.start_secs
        } else if strictly_inside {
            t
        } else {
            clip.end_secs()
        };
        let frozen_tf = clip.effective_transform_at(t);
        let mut freeze_meta = clip.meta.clone_for_split();
        freeze_meta.speed_rate = 1.0;
        freeze_meta.speed_curve_points.clear();
        let freeze_clip = TimelineClip {
            id: freeze_id,
            media_id: clip.media_id,
            track_index: clip.track_index,
            start_secs: freeze_start,
            trim_in_secs: 0.0,
            trim_out_secs: FREEZE_DUR,
            transform: frozen_tf,
            transform_keyframes: TransformKeyframes::default(),
            blend: clip.blend,
            volume_db: VOLUME_DB_MIN,
            disabled: clip.disabled,
            quick_tools: freeze_tools,
            meta: freeze_meta,
        };

        if strictly_inside {
            let right_id = self.next_timeline_clip_id;
            self.next_timeline_clip_id += 1;
            let (left_kf, right_kf) = clip
                .transform_keyframes
                .slice_for_split((t - clip.start_secs).max(0.0));
            if clip.quick_tools.reversed {
                // Reversed playback moves backward from `trim_out` -> `trim_in`, so the left
                // segment spans `[split_src_t .. trim_out]` and the right spans `[trim_in .. split_src_t]`.
                self.timeline_clips[idx].trim_in_secs = split_src_t;
                self.timeline_clips[idx].trim_out_secs = clip.trim_out_secs;
            } else {
                self.timeline_clips[idx].trim_out_secs = split_src_t;
            }
            self.timeline_clips[idx].transform_keyframes = left_kf;
            let mut right_tools = clip.quick_tools;
            right_tools.extracted_audio_clip_id = None;
            let (right_in, right_out) = if clip.quick_tools.reversed {
                (clip.trim_in_secs, split_src_t)
            } else {
                (split_src_t, clip.trim_out_secs)
            };
            let right_clip = TimelineClip {
                id: right_id,
                media_id: clip.media_id,
                track_index: clip.track_index,
                start_secs: freeze_start + FREEZE_DUR,
                trim_in_secs: right_in,
                trim_out_secs: right_out,
                transform: clip.transform,
                transform_keyframes: right_kf,
                blend: clip.blend,
                volume_db: clip.volume_db,
                disabled: clip.disabled,
                quick_tools: right_tools,
                meta: clip.meta.clone_for_split(),
            };
            self.timeline_clips.insert(idx + 1, freeze_clip);
            self.timeline_clips.insert(idx + 2, right_clip);
        } else if at_start {
            self.timeline_clips[idx].start_secs = clip.start_secs + FREEZE_DUR;
            self.timeline_clips.insert(idx, freeze_clip);
        } else {
            self.timeline_clips.insert(idx + 1, freeze_clip);
        }

        if clip.track_index == 0 && self.timeline.main_track_magnet {
            self.compact_main_track();
            if link_overlays {
                self.apply_linked_overlay_shifts(&overlay_parents);
            }
        }
        self.select_single_timeline_clip(freeze_id);
        self.timeline_playhead_secs = self
            .timeline_clips
            .iter()
            .find(|c| c.id == freeze_id)
            .map_or(freeze_start, |c| c.start_secs);
        self.is_playing = false;
        FreezeClipOutcome::Inserted(freeze_id)
    }

    /// Inserts a `3.0s` Freeze frame segment (`Freeze`, `freeze_1.svg`) at `timeline_playhead_secs`
    /// on the selected unlocked Video clip as a single undoable edit.
    pub fn freeze_selected_timeline_clip_at_playhead(&mut self) -> bool {
        matches!(
            self.freeze_selected_timeline_clip_at_playhead_detailed(),
            FreezeClipOutcome::Inserted(_)
        )
    }

    /// Toggles `Extract audio` on the selected unlocked Video clip as an undoable edit:
    /// - When not yet extracted: mutes embedded audio (`audio_extracted = true`) and places a synced
    ///   extracted Audio clip on the lowest unlocked non-overlapping track (`>= 1`), returning `Some(true)`.
    /// - When already extracted: restores embedded audio (`audio_extracted = false`) and removes the
    ///   companion extracted audio clip (if still present), returning `Some(false)`.
    pub fn extract_or_restore_audio_selected_clip(&mut self) -> Option<bool> {
        let sel_id = self.selected_timeline_clip_id?;
        let idx = self.timeline_clips.iter().position(|c| c.id == sel_id)?;
        let clip = self.timeline_clips[idx].clone();
        if self.is_track_locked(clip.track_index)
            || self.effective_clip_kind(&clip) != Some(MediaAssetKind::Video)
        {
            return None;
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();

        if !clip.quick_tools.audio_extracted {
            let dur = clip.duration_secs();
            let target_track = self.find_free_audio_track(clip.start_secs, dur);
            let audio_id = self.next_timeline_clip_id;
            self.next_timeline_clip_id += 1;
            let mut audio_tools = ClipQuickTools::default();
            audio_tools.is_extracted_audio = true;
            audio_tools.reduce_noise = clip.quick_tools.reduce_noise;
            audio_tools.enhance_voice = clip.quick_tools.enhance_voice;
            audio_tools.normalize_loudness = clip.quick_tools.normalize_loudness;
            audio_tools.vocal_isolation = clip.quick_tools.vocal_isolation;
            audio_tools.vocal_isolation_keep = clip.quick_tools.vocal_isolation_keep;
            let video_qt = &mut self.timeline_clips[idx].quick_tools;
            video_qt.audio_extracted = true;
            video_qt.extracted_audio_clip_id = Some(audio_id);
            video_qt.reduce_noise = false;
            video_qt.enhance_voice = false;
            video_qt.normalize_loudness = false;
            video_qt.vocal_isolation = false;
            self.timeline_clips.push(TimelineClip {
                id: audio_id,
                media_id: clip.media_id,
                track_index: target_track,
                start_secs: clip.start_secs,
                trim_in_secs: clip.trim_in_secs,
                trim_out_secs: clip.trim_out_secs,
                transform: VideoTransform::default(),
                transform_keyframes: TransformKeyframes::default(),
                blend: VideoBlendSettings::default(),
                volume_db: clip.volume_db,
                disabled: clip.disabled,
                quick_tools: audio_tools,
                meta: ClipExtendedMeta::default(),
            });
            self.sync_overlay_tracks();
            Some(true)
        } else {
            let companion_id = self.timeline_clips[idx].quick_tools.extracted_audio_clip_id.take();
            if let Some(aid) = companion_id {
                if let Some(companion) = self.timeline_clips.iter().find(|c| c.id == aid).cloned() {
                    let video_clip = &mut self.timeline_clips[idx];
                    video_clip.quick_tools.reduce_noise = companion.quick_tools.reduce_noise;
                    video_clip.quick_tools.enhance_voice = companion.quick_tools.enhance_voice;
                    video_clip.quick_tools.normalize_loudness = companion.quick_tools.normalize_loudness;
                    video_clip.quick_tools.vocal_isolation = companion.quick_tools.vocal_isolation;
                    video_clip.quick_tools.vocal_isolation_keep = companion.quick_tools.vocal_isolation_keep;
                    video_clip.volume_db = companion.volume_db;
                }
                self.timeline_clips[idx].quick_tools.audio_extracted = false;
                self.timeline_clips.retain(|c| c.id != aid);
                self.compact_empty_overlay_tracks();
            } else {
                self.timeline_clips[idx].quick_tools.audio_extracted = false;
            }
            Some(false)
        }
    }

    /// Automatically splits the selected unlocked Video clip into scene cuts (`Split scenes`,
    /// `split_scenes2.svg`) as a single undoable edit. Returns the number of resulting clips (`0` if
    /// the clip is too short or unavailable).
    pub fn split_scenes_selected_clip(&mut self) -> usize {
        let Some(sel_id) = self.selected_timeline_clip_id else {
            return 0;
        };
        let Some(idx) = self.timeline_clips.iter().position(|c| c.id == sel_id) else {
            return 0;
        };
        let clip = self.timeline_clips[idx].clone();
        if self.is_track_locked(clip.track_index)
            || self.effective_clip_kind(&clip) != Some(MediaAssetKind::Video)
        {
            return 0;
        }
        let dur = clip.duration_secs();
        let parts = if dur >= 3.0 {
            3usize
        } else if dur >= 1.0 {
            2usize
        } else {
            return 0;
        };
        let seg_dur = dur / (parts as f64);
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();

        self.timeline_clips[idx].trim_out_secs = clip.trim_in_secs + seg_dur;
        let mut created_ids = vec![clip.id];
        for p in 1..parts {
            let new_id = self.next_timeline_clip_id;
            self.next_timeline_clip_id += 1;
            let seg_in = clip.trim_in_secs + seg_dur * (p as f64);
            let seg_out = if p + 1 == parts {
                clip.trim_out_secs
            } else {
                clip.trim_in_secs + seg_dur * ((p + 1) as f64)
            };
            let mut seg_tools = clip.quick_tools;
            seg_tools.extracted_audio_clip_id = None;
            self.timeline_clips.insert(
                idx + p,
                TimelineClip {
                    id: new_id,
                    media_id: clip.media_id,
                    track_index: clip.track_index,
                    start_secs: clip.start_secs + seg_dur * (p as f64),
                    trim_in_secs: seg_in,
                    trim_out_secs: seg_out,
                    transform: clip.transform,
                    transform_keyframes: TransformKeyframes::default(),
                    blend: clip.blend,
                    volume_db: clip.volume_db,
                    disabled: clip.disabled,
                    quick_tools: seg_tools,
                    meta: clip.meta.clone_for_split(),
                },
            );
            created_ids.push(new_id);
        }
        self.set_timeline_clip_selection(created_ids);
        parts
    }

    /// Mutates `quick_tools` on the currently selected unlocked primary Timeline clip while
    /// recording an Undo snapshot whenever `record_undo` is true.
    pub fn mutate_selected_clip_quick_tools<F>(&mut self, record_undo: bool, f: F) -> bool
    where
        F: FnOnce(&mut ClipQuickTools),
    {
        let Some(sel_id) = self.selected_timeline_clip_id else {
            return false;
        };
        let Some(idx) = self.timeline_clips.iter().position(|c| c.id == sel_id) else {
            return false;
        };
        if self.is_track_locked(self.timeline_clips[idx].track_index) {
            return false;
        }
        let before = self.timeline_clips[idx].quick_tools;
        let mut after = before;
        f(&mut after);
        if after == before {
            return false;
        }
        if record_undo {
            self.timeline_undo_stack.push(self.timeline_clips.clone());
            self.timeline_redo_stack.clear();
        }
        self.timeline_clips[idx].quick_tools = after;
        true
    }

    /// Captures a `(clip_id, start_secs, end_secs)` snapshot of all Main Track (`track_index == 0`)
    /// clips prior to a deferred-magnet left-edge trim drag so linked overlays can shift accurately
    /// upon mouse release (`cutLeftFinished`).
    #[must_use]
    pub fn snapshot_main_track_clips(&self) -> Vec<(u64, f64, f64)> {
        self.timeline_clips
            .iter()
            .filter(|c| c.track_index == 0)
            .map(|c| (c.id, c.start_secs, c.end_secs()))
            .collect()
    }

    /// Completes a deferred Main Track left-edge trim (`VECreator.dll` `cutLeftFinished`):
    /// compacts any temporary left gap on Main Track (`track_index == 0`) when `main_track_magnet`
    /// is enabled, shifts linked overlays (`linkage && linkage_settings.overlay`) relative to the
    /// pre-drag Main Track snapshot, and clamps `timeline_playhead_secs <= timeline_duration_secs()`.
    pub fn finish_main_track_trim_magnet(&mut self, main_before: &[(u64, f64, f64)]) -> bool {
        if !self.timeline.main_track_magnet {
            let total = self.timeline_duration_secs();
            if self.timeline_playhead_secs > total {
                self.timeline_playhead_secs = total;
            }
            return false;
        }
        let link_overlays = self.timeline.linkage && self.timeline.linkage_settings.overlay;
        let overlay_parents = if link_overlays {
            self.collect_linked_overlay_parents(main_before)
        } else {
            Vec::new()
        };
        let before_starts: Vec<(u64, f64)> = self
            .timeline_clips
            .iter()
            .filter(|c| c.track_index == 0)
            .map(|c| (c.id, c.start_secs))
            .collect();
        self.compact_main_track();
        if link_overlays {
            self.apply_linked_overlay_shifts(&overlay_parents);
        }
        let total = self.timeline_duration_secs();
        if self.timeline_playhead_secs > total {
            self.timeline_playhead_secs = total;
        }
        self.timeline_clips
            .iter()
            .filter(|c| c.track_index == 0)
            .any(|c| {
                before_starts
                    .iter()
                    .find(|&&(id, _)| id == c.id)
                    .is_some_and(|&(_, s)| (c.start_secs - s).abs() > 1e-6)
            })
    }

    /// Trims a Timeline clip's left or right edge and compacts subsequent main-track clips when
    /// `main_track_magnet` is enabled.
    ///
    /// Matches CapCut 10.0 REA (`videoeditor.dll` `?GetMaterialPhotoMaxDuration@lvve@@YA_JXZ`
    /// at `0x181098280`):
    /// - `Video` and `Audio` clips are strictly bounded to `[0.0, asset.duration_secs]` (cannot
    ///   extend beyond native media duration).
    /// - `Photo` (and frozen still) clips extend freely up to `PHOTO_MAX_DURATION_SECS` (`10_800.0s`
    ///   = 3 hours) and shrink down to `TIMELINE_MIN_CLIP_DURATION_SECS` (`0.1s`).
    /// - On overlay/audio tracks or Main Track with magnet OFF, edge extensions stop flush against
    ///   adjacent clips on the same track without overlapping.
    pub fn trim_timeline_clip(&mut self, clip_id: u64, is_left: bool, delta_secs: f64) -> bool {
        self.trim_timeline_clip_impl(clip_id, is_left, delta_secs, false)
    }

    /// Live-drag variant of [`Self::trim_timeline_clip`]. Setting `defer_magnet_compact = true`
    /// matches CapCut `10.1.0.4336` Main Track left-edge trimming (`cutLeftPositionChanged`):
    /// `start_secs` tracks the cursor directly while `end_secs()` stays pinned, deferring magnetic
    /// compaction until [`Self::finish_main_track_trim_magnet`] on mouse release.
    pub fn trim_timeline_clip_live(
        &mut self,
        clip_id: u64,
        is_left: bool,
        delta_secs: f64,
        defer_magnet_compact: bool,
    ) -> bool {
        self.trim_timeline_clip_impl(clip_id, is_left, delta_secs, defer_magnet_compact)
    }

    fn trim_timeline_clip_impl(
        &mut self,
        clip_id: u64,
        is_left: bool,
        delta_secs: f64,
        defer_magnet_compact: bool,
    ) -> bool {
        if delta_secs.abs() < 1e-4 {
            return false;
        }
        let Some(idx) = self.timeline_clips.iter().position(|c| c.id == clip_id) else {
            return false;
        };
        let clip_track = self.timeline_clips[idx].track_index;
        if self.is_track_locked(clip_track) {
            return false;
        }
        let defer_left_main =
            defer_magnet_compact && is_left && clip_track == 0 && self.timeline.main_track_magnet;
        let link_overlays = !defer_left_main
            && clip_track == 0
            && self.timeline.main_track_magnet
            && self.timeline.linkage
            && self.timeline.linkage_settings.overlay;
        let main_before: Vec<(u64, f64, f64)> = if link_overlays {
            self.timeline_clips
                .iter()
                .filter(|c| c.track_index == 0)
                .map(|c| (c.id, c.start_secs, c.end_secs()))
                .collect()
        } else {
            Vec::new()
        };
        let overlay_parents = if link_overlays {
            self.collect_linked_overlay_parents(&main_before)
        } else {
            Vec::new()
        };
        let media_id = self.timeline_clips[idx].media_id;
        let (media_kind, media_duration_secs) = self.media_by_id(media_id).map_or(
            (
                MediaAssetKind::Video,
                self.timeline_clips[idx]
                    .trim_out_secs
                    .max(TIMELINE_MIN_CLIP_DURATION_SECS),
            ),
            |a| (a.kind, a.duration_secs.max(TIMELINE_MIN_CLIP_DURATION_SECS)),
        );
        let is_extendable_still = media_kind == MediaAssetKind::Photo
            || self.timeline_clips[idx].quick_tools.frozen_frame_secs.is_some();
        let free_track_placement = clip_track > 0 || !self.timeline.main_track_magnet;
        let direct_left_move = free_track_placement || defer_left_main;
        let cur_start = self.timeline_clips[idx].start_secs;
        let cur_end = self.timeline_clips[idx].end_secs();
        let prev_neighbor_end = if direct_left_move {
            self.timeline_clips
                .iter()
                .filter(|c| {
                    c.id != clip_id
                        && c.track_index == clip_track
                        && c.end_secs() <= cur_start + 1e-4
                })
                .map(TimelineClip::end_secs)
                .fold(0.0_f64, f64::max)
        } else {
            0.0
        };
        let next_neighbor_start = if free_track_placement {
            self.timeline_clips
                .iter()
                .filter(|c| {
                    c.id != clip_id
                        && c.track_index == clip_track
                        && c.start_secs >= cur_end - 1e-4
                })
                .map(|c| c.start_secs)
                .reduce(f64::min)
        } else {
            None
        };

        let clip = &mut self.timeline_clips[idx];
        const MIN_DUR: f64 = TIMELINE_MIN_CLIP_DURATION_SECS;
        let speed = f64::from(clip.meta.speed_rate.clamp(
            capcut_core::editor::AUDIO_SPEED_MIN,
            capcut_core::editor::AUDIO_SPEED_MAX,
        ));
        let min_src_span = MIN_DUR * speed;
        let mut untrimmed_flush_main = false;

        if is_left {
            if is_extendable_still && direct_left_move {
                if defer_left_main && delta_secs < 0.0 && cur_start <= prev_neighbor_end + 1e-4 {
                    let new_out =
                        (clip.trim_out_secs - delta_secs).clamp(MIN_DUR, PHOTO_MAX_DURATION_SECS);
                    if (new_out - clip.trim_out_secs).abs() < 1e-4 {
                        return false;
                    }
                    clip.start_secs = prev_neighbor_end;
                    clip.trim_in_secs = 0.0;
                    clip.trim_out_secs = new_out;
                    untrimmed_flush_main = true;
                } else {
                    let min_start = prev_neighbor_end
                        .max(cur_end - PHOTO_MAX_DURATION_SECS)
                        .max(0.0);
                    let max_start = (cur_end - MIN_DUR).max(min_start);
                    let new_start = (cur_start + delta_secs).clamp(min_start, max_start);
                    if (new_start - cur_start).abs() < 1e-4 {
                        return false;
                    }
                    clip.start_secs = new_start;
                    clip.trim_in_secs = 0.0;
                    clip.trim_out_secs = (cur_end - new_start).max(MIN_DUR);
                }
            } else if defer_left_main && delta_secs < 0.0 && cur_start <= prev_neighbor_end + 1e-4 {
                // Recovering previously trimmed-off source footage while flush at `00:00` or the
                // preceding Main Track clip: `start_secs` stays anchored while `trim_in_secs` unwinds.
                let max_in = (clip.trim_out_secs - min_src_span).max(0.0);
                let new_in = (clip.trim_in_secs + delta_secs * speed).clamp(0.0, max_in);
                if (new_in - clip.trim_in_secs).abs() < 1e-4 {
                    return false;
                }
                clip.trim_in_secs = new_in;
                clip.start_secs = prev_neighbor_end;
                untrimmed_flush_main = true;
            } else {
                let min_in = if direct_left_move {
                    (clip.trim_in_secs + (prev_neighbor_end - cur_start) * speed).max(0.0)
                } else {
                    0.0
                };
                let max_in = (clip.trim_out_secs - min_src_span).max(min_in);
                let new_in = (clip.trim_in_secs + delta_secs * speed).clamp(min_in, max_in);
                if (new_in - clip.trim_in_secs).abs() < 1e-4 {
                    return false;
                }
                let shift_tl = (new_in - clip.trim_in_secs) / speed;
                clip.trim_in_secs = new_in;
                if direct_left_move {
                    clip.start_secs = (cur_start + shift_tl).max(prev_neighbor_end);
                }
            }
        } else {
            let max_out_by_media = if is_extendable_still {
                clip.trim_in_secs + PHOTO_MAX_DURATION_SECS
            } else {
                media_duration_secs
            };
            let max_out = match next_neighbor_start {
                Some(next_s) => {
                    let max_dur_by_neighbor = (next_s - clip.start_secs).max(MIN_DUR);
                    max_out_by_media.min(clip.trim_in_secs + max_dur_by_neighbor * speed)
                }
                None => max_out_by_media,
            };
            let min_out = (clip.trim_in_secs + min_src_span).min(max_out);
            let new_out = (clip.trim_out_secs + delta_secs * speed).clamp(min_out, max_out);
            if (new_out - clip.trim_out_secs).abs() < 1e-4 {
                return false;
            }
            clip.trim_out_secs = new_out;
        }
        if clip_track == 0 && self.timeline.main_track_magnet && (!defer_left_main || untrimmed_flush_main) {
            self.compact_main_track();
            if link_overlays {
                self.apply_linked_overlay_shifts(&overlay_parents);
            }
        }
        if !defer_left_main {
            let total = self.timeline_duration_secs();
            if self.timeline_playhead_secs > total {
                self.timeline_playhead_secs = total;
            }
        }
        true
    }

    /// Moves an existing Timeline clip to `(new_track_index, new_start_secs)` during intra-timeline
    /// dragging (matching CapCut's live drag on overlay tracks and main track).
    /// When `insert_new_track` is true on `new_track_index >= 1`, shifts tracks `>= new_track_index`
    /// upward by one lane so the clip lands cleanly on a brand-new overlay track.
    pub fn move_timeline_clip(
        &mut self,
        clip_id: u64,
        new_track_index: usize,
        new_start_secs: f64,
        insert_new_track: bool,
    ) -> bool {
        let Some(idx) = self.timeline_clips.iter().position(|c| c.id == clip_id) else {
            return false;
        };
        let old_track = self.timeline_clips[idx].track_index;
        if self.is_track_locked(old_track) || (!insert_new_track && self.is_track_locked(new_track_index)) {
            return false;
        }
        // Keep Audio clips strictly inside dedicated Audio tracks (`>= AUDIO_TRACK_INDEX_BASE`),
        // Sticker clips strictly inside overlay tracks (`1..AUDIO_TRACK_INDEX_BASE`, CapCut 10.2
        // `TRACK type=sticker`), and Visual clips inside Main/Overlay video tracks.
        if is_audio_track_index(old_track) != is_audio_track_index(new_track_index) {
            return false;
        }
        if self.timeline_clips[idx].is_sticker_clip() && !is_overlay_track_index(new_track_index) {
            return false;
        }
        let dur = self.timeline_clips[idx].duration_secs();
        let target_start = new_start_secs.max(0.0);

        if let Some(slot) = audio_track_slot(new_track_index) {
            if insert_new_track {
                for c in &mut self.timeline_clips {
                    if c.id != clip_id
                        && is_audio_track_index(c.track_index)
                        && c.track_index >= new_track_index
                    {
                        c.track_index += 1;
                    }
                }
                if slot <= self.audio_tracks.len() {
                    self.audio_tracks
                        .insert(slot, AudioTrackHeaderState::default());
                } else {
                    self.audio_tracks
                        .resize(slot + 1, AudioTrackHeaderState::default());
                }
                if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == clip_id) {
                    c.track_index = new_track_index;
                    c.start_secs = target_start;
                }
                self.sync_overlay_tracks();
                return true;
            }
            if self.has_overlap_on_track(new_track_index, target_start, dur, Some(clip_id)) {
                return false;
            }
            if self.audio_tracks.len() <= slot {
                self.audio_tracks
                    .resize(slot + 1, AudioTrackHeaderState::default());
            }
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == clip_id) {
                c.track_index = new_track_index;
                c.start_secs = target_start;
            }
            self.sync_overlay_tracks();
            return true;
        }

        let link_overlays =
            old_track == 0 && self.timeline.linkage && self.timeline.linkage_settings.overlay;
        let overlay_parents: Vec<(u64, u64, f64)> = if link_overlays {
            let main_before: Vec<(u64, f64, f64)> = self
                .timeline_clips
                .iter()
                .filter(|c| c.track_index == 0)
                .map(|c| (c.id, c.start_secs, c.end_secs()))
                .collect();
            self.collect_linked_overlay_parents(&main_before)
        } else {
            Vec::new()
        };

        if insert_new_track && new_track_index > 0 {
            for c in &mut self.timeline_clips {
                if c.id != clip_id
                    && is_overlay_track_index(c.track_index)
                    && c.track_index >= new_track_index
                {
                    c.track_index += 1;
                }
            }
            let hdr_idx = new_track_index - 1;
            if hdr_idx <= self.overlay_tracks.len() {
                self.overlay_tracks
                    .insert(hdr_idx, OverlayTrackHeaderState::default());
            } else {
                self.overlay_tracks
                    .resize(new_track_index, OverlayTrackHeaderState::default());
            }
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == clip_id) {
                c.track_index = new_track_index;
                c.start_secs = target_start;
            }
            if old_track == 0 && self.timeline.main_track_magnet {
                self.compact_main_track();
            }
            if link_overlays {
                self.apply_linked_overlay_shifts(&overlay_parents);
            }
            self.sync_overlay_tracks();
            return true;
        }

        if new_track_index > 0 {
            let moving_is_sticker = self.timeline_clips[idx].is_sticker_clip();
            if self.timeline_clips.iter().any(|c| {
                c.id != clip_id
                    && c.track_index == new_track_index
                    && c.is_sticker_clip() != moving_is_sticker
            }) {
                return false;
            }
            if self.has_overlap_on_track(new_track_index, target_start, dur, Some(clip_id)) {
                return false;
            }
            if self.overlay_tracks.len() < new_track_index {
                self.overlay_tracks
                    .resize(new_track_index, OverlayTrackHeaderState::default());
            }
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == clip_id) {
                c.track_index = new_track_index;
                c.start_secs = target_start;
            }
            if old_track == 0 && self.timeline.main_track_magnet {
                self.compact_main_track();
            }
            if link_overlays {
                self.apply_linked_overlay_shifts(&overlay_parents);
            }
            self.sync_overlay_tracks();
            return true;
        }

        // Moving onto main track (`track_index == 0`).
        if self.timeline.main_track_magnet {
            let mut moved_clip: Option<TimelineClip> = None;
            let mut main_clips: Vec<TimelineClip> = Vec::new();
            let mut other_clips: Vec<TimelineClip> = Vec::new();
            for mut c in self.timeline_clips.drain(..) {
                if c.id == clip_id {
                    c.track_index = 0;
                    c.start_secs = target_start;
                    moved_clip = Some(c);
                } else if c.track_index == 0 {
                    main_clips.push(c);
                } else {
                    other_clips.push(c);
                }
            }
            main_clips.sort_by(|a, b| a.start_secs.total_cmp(&b.start_secs));
            if let Some(mc) = moved_clip {
                let insert_pos = main_clips
                    .iter()
                    .position(|c| target_start <= c.start_secs + c.duration_secs() * 0.5)
                    .unwrap_or(main_clips.len());
                main_clips.insert(insert_pos, mc);
            }
            let mut cursor = 0.0;
            for c in &mut main_clips {
                c.start_secs = cursor;
                cursor = c.end_secs();
            }
            self.timeline_clips = main_clips;
            self.timeline_clips.extend(other_clips);
            if link_overlays {
                self.apply_linked_overlay_shifts(&overlay_parents);
            }
            return true;
        }

        if self.has_overlap_on_track(0, target_start, dur, Some(clip_id)) {
            return false;
        }
        if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == clip_id) {
            c.track_index = 0;
            c.start_secs = target_start;
        }
        if link_overlays {
            self.apply_linked_overlay_shifts(&overlay_parents);
        }
        true
    }

    /// Moves a group of selected unlocked Timeline clips in 2D (`Select (A)` multi-clip drag,
    /// `MainTimeLineSegment.qml:888-911` + `MainTimeLineCanvasModelImpl::dragSegmentDropOnNormal`),
    /// shifting every clip horizontally by `delta_secs` (clamped so the leftmost clip lands at
    /// `>= 0.0`) and placing them onto `target_anchor_track` (or newly inserted overlay track(s)
    /// when `insert_new_track` is true), while preserving multi-selection.
    pub fn move_timeline_clips_group(
        &mut self,
        clip_ids: &[u64],
        anchor_clip_id: u64,
        target_anchor_track: usize,
        delta_secs: f64,
        insert_new_track: bool,
    ) -> bool {
        let movable: Vec<TimelineClip> = self
            .timeline_clips
            .iter()
            .filter(|c| clip_ids.contains(&c.id) && !self.is_track_locked(c.track_index))
            .cloned()
            .collect();
        if movable.is_empty() {
            return false;
        }
        if movable.len() == 1 {
            let only = &movable[0];
            return self.move_timeline_clip(
                only.id,
                target_anchor_track,
                (only.start_secs + delta_secs).max(0.0),
                insert_new_track,
            );
        }

        let movable_ids: Vec<u64> = movable.iter().map(|c| c.id).collect();
        let min_start = movable
            .iter()
            .map(|c| c.start_secs)
            .fold(f64::INFINITY, f64::min);
        let eff_delta = if min_start.is_finite() {
            delta_secs.max(-min_start)
        } else {
            0.0
        };
        let anchor_old_track = movable
            .iter()
            .find(|c| c.id == anchor_clip_id)
            .unwrap_or(&movable[0])
            .track_index;
        let same_source_track = movable.iter().all(|c| c.track_index == anchor_old_track);
        let any_left_main = movable.iter().any(|c| c.track_index == 0);

        if insert_new_track && is_overlay_track_index(target_anchor_track) {
            let mut distinct_tracks: Vec<usize> = movable
                .iter()
                .filter(|c| !is_audio_track_index(c.track_index))
                .map(|c| c.track_index)
                .collect();
            distinct_tracks.sort_unstable();
            distinct_tracks.dedup();
            let inserted_count = distinct_tracks.len().max(1);

            for c in &mut self.timeline_clips {
                if !movable_ids.contains(&c.id)
                    && is_overlay_track_index(c.track_index)
                    && c.track_index >= target_anchor_track
                {
                    c.track_index += inserted_count;
                }
            }
            let hdr_idx = target_anchor_track - 1;
            for offset in 0..inserted_count {
                let pos = hdr_idx + offset;
                if pos <= self.overlay_tracks.len() {
                    self.overlay_tracks
                        .insert(pos, OverlayTrackHeaderState::default());
                } else {
                    self.overlay_tracks
                        .resize(pos + 1, OverlayTrackHeaderState::default());
                }
            }
            for c in &mut self.timeline_clips {
                if movable_ids.contains(&c.id) {
                    let rank = distinct_tracks
                        .iter()
                        .position(|&t| t == c.track_index)
                        .unwrap_or(0);
                    c.track_index = target_anchor_track + rank;
                    c.start_secs = (c.start_secs + eff_delta).max(0.0);
                }
            }
            if any_left_main && self.timeline.main_track_magnet {
                self.compact_main_track();
            }
            self.sync_overlay_tracks();
            return true;
        }

        if target_anchor_track == 0 {
            if self.is_track_locked(0) {
                return false;
            }
            if !same_source_track {
                // Multi-track selection staying horizontally anchored on Main Track.
                if !self.is_track_locked(0) {
                    let has_dragged_main = movable.iter().any(|c| c.track_index == 0);
                    if has_dragged_main {
                        if movable.iter().any(TimelineClip::is_sticker_clip) {
                return false;
            }

            if self.timeline.main_track_magnet {
                            let mut dragged_main: Vec<TimelineClip> = self
                                .timeline_clips
                                .iter()
                                .filter(|c| c.track_index == 0 && movable_ids.contains(&c.id))
                                .cloned()
                                .collect();
                            dragged_main.sort_by(|a, b| {
                                a.start_secs.total_cmp(&b.start_secs).then(a.id.cmp(&b.id))
                            });
                            let mut unselected: Vec<TimelineClip> = self
                                .timeline_clips
                                .iter()
                                .filter(|c| c.track_index == 0 && !movable_ids.contains(&c.id))
                                .cloned()
                                .collect();
                            unselected.sort_by(|a, b| {
                                a.start_secs.total_cmp(&b.start_secs).then(a.id.cmp(&b.id))
                            });
                            let target_first = (dragged_main[0].start_secs + eff_delta).max(0.0);
                            let insert_at = unselected
                                .iter()
                                .take_while(|c| {
                                    (c.start_secs + c.duration_secs() * 0.5) < target_first
                                })
                                .count();
                            let mut ordered_main =
                                Vec::with_capacity(unselected.len() + dragged_main.len());
                            ordered_main.extend(unselected[..insert_at].iter().cloned());
                            ordered_main.extend(dragged_main);
                            ordered_main.extend(unselected[insert_at..].iter().cloned());
                            let mut cursor = 0.0;
                            for c in &mut ordered_main {
                                c.start_secs = cursor;
                                cursor += c.duration_secs();
                            }
                            let overlays: Vec<TimelineClip> = self
                                .timeline_clips
                                .iter()
                                .filter(|c| c.track_index != 0)
                                .cloned()
                                .collect();
                            self.timeline_clips = ordered_main;
                            self.timeline_clips.extend(overlays);
                        } else {
                            let clamped = self.clamped_track_group_delta(0, &movable_ids, eff_delta);
                            for c in &mut self.timeline_clips {
                                if c.track_index == 0 && movable_ids.contains(&c.id) {
                                    c.start_secs = (c.start_secs + clamped).max(0.0);
                                }
                            }
                        }
                    }
                }
                let max_ov = self.overlay_track_count();
                let audio_count = self.audio_track_count();
                for ti in (1..=max_ov).chain((0..audio_count).map(audio_track_index)) {
                    if self.is_track_locked(ti) {
                        continue;
                    }
                    let clamped = self.clamped_track_group_delta(ti, &movable_ids, eff_delta);
                    for c in &mut self.timeline_clips {
                        if c.track_index == ti && movable_ids.contains(&c.id) {
                            c.start_secs = (c.start_secs + clamped).max(0.0);
                        }
                    }
                }
                return true;
            }

            if movable.iter().any(TimelineClip::is_sticker_clip) {
                return false;
            }

            if self.timeline.main_track_magnet {
                let mut dragged: Vec<TimelineClip> = Vec::with_capacity(movable.len());
                let mut unselected_main: Vec<TimelineClip> = Vec::new();
                let mut other_tracks: Vec<TimelineClip> = Vec::new();
                for mut c in self.timeline_clips.drain(..) {
                    if movable_ids.contains(&c.id) {
                        c.track_index = 0;
                        c.start_secs = (c.start_secs + eff_delta).max(0.0);
                        dragged.push(c);
                    } else if c.track_index == 0 {
                        unselected_main.push(c);
                    } else {
                        other_tracks.push(c);
                    }
                }
                dragged.sort_by(|a, b| a.start_secs.total_cmp(&b.start_secs).then(a.id.cmp(&b.id)));
                unselected_main
                    .sort_by(|a, b| a.start_secs.total_cmp(&b.start_secs).then(a.id.cmp(&b.id)));
                let target_first = dragged.first().map_or(0.0, |c| c.start_secs);
                let insert_at = unselected_main
                    .iter()
                    .take_while(|c| (c.start_secs + c.duration_secs() * 0.5) < target_first)
                    .count();
                let mut ordered_main = Vec::with_capacity(unselected_main.len() + dragged.len());
                ordered_main.extend(unselected_main[..insert_at].iter().cloned());
                ordered_main.extend(dragged);
                ordered_main.extend(unselected_main[insert_at..].iter().cloned());
                let mut cursor = 0.0;
                for c in &mut ordered_main {
                    c.start_secs = cursor;
                    cursor += c.duration_secs();
                }
                self.timeline_clips = ordered_main;
                self.timeline_clips.extend(other_tracks);
                self.sync_overlay_tracks();
                return true;
            }

            for c in &movable {
                let s = (c.start_secs + eff_delta).max(0.0);
                if self.has_overlap_on_track_excluding(0, s, c.duration_secs(), &movable_ids) {
                    return false;
                }
            }
            for c in &mut self.timeline_clips {
                if movable_ids.contains(&c.id) {
                    c.track_index = 0;
                    c.start_secs = (c.start_secs + eff_delta).max(0.0);
                }
            }
            self.sync_overlay_tracks();
            return true;
        }

        if let Some(target_slot) = audio_track_slot(target_anchor_track) {
            if insert_new_track {
                let mut distinct_slots: Vec<usize> = movable
                    .iter()
                    .filter_map(|c| audio_track_slot(c.track_index))
                    .collect();
                distinct_slots.sort_unstable();
                distinct_slots.dedup();
                let inserted_count = distinct_slots.len().max(1);
                for c in &mut self.timeline_clips {
                    if !movable_ids.contains(&c.id)
                        && is_audio_track_index(c.track_index)
                        && c.track_index >= target_anchor_track
                    {
                        c.track_index += inserted_count;
                    }
                }
                for offset in 0..inserted_count {
                    let pos = target_slot + offset;
                    if pos <= self.audio_tracks.len() {
                        self.audio_tracks
                            .insert(pos, AudioTrackHeaderState::default());
                    } else {
                        self.audio_tracks
                            .resize(pos + 1, AudioTrackHeaderState::default());
                    }
                }
                for c in &mut self.timeline_clips {
                    if movable_ids.contains(&c.id) {
                        if let Some(old_slot) = audio_track_slot(c.track_index) {
                            let rank = distinct_slots
                                .iter()
                                .position(|&s| s == old_slot)
                                .unwrap_or(0);
                            c.track_index = audio_track_index(target_slot + rank);
                            c.start_secs = (c.start_secs + eff_delta).max(0.0);
                        }
                    }
                }
                self.sync_overlay_tracks();
                return true;
            }
            let anchor_slot = audio_track_slot(anchor_old_track).unwrap_or(0) as isize;
            let slot_delta = target_slot as isize - anchor_slot;
            let mut max_slot = target_slot;
            for c in &movable {
                let Some(old_slot) = audio_track_slot(c.track_index) else {
                    continue;
                };
                let dst_slot = if same_source_track {
                    target_slot
                } else {
                    (old_slot as isize + slot_delta).max(0) as usize
                };
                max_slot = max_slot.max(dst_slot);
                let dst_track = audio_track_index(dst_slot);
                if self.is_track_locked(dst_track) {
                    return false;
                }
                let s = (c.start_secs + eff_delta).max(0.0);
                if self.has_overlap_on_track_excluding(dst_track, s, c.duration_secs(), &movable_ids) {
                    return false;
                }
            }
            if self.audio_tracks.len() <= max_slot {
                self.audio_tracks
                    .resize(max_slot + 1, AudioTrackHeaderState::default());
            }
            for c in &mut self.timeline_clips {
                if movable_ids.contains(&c.id) {
                    if let Some(old_slot) = audio_track_slot(c.track_index) {
                        let dst_slot = if same_source_track {
                            target_slot
                        } else {
                            (old_slot as isize + slot_delta).max(0) as usize
                        };
                        c.track_index = audio_track_index(dst_slot);
                        c.start_secs = (c.start_secs + eff_delta).max(0.0);
                    }
                }
            }
            self.sync_overlay_tracks();
            return true;
        }

        // Moving onto existing overlay track(s) (`1..AUDIO_TRACK_INDEX_BASE`).
        let track_delta = target_anchor_track as isize - anchor_old_track as isize;
        let mut max_dst_track = target_anchor_track;
        for c in &movable {
            let dst_track = if same_source_track {
                target_anchor_track
            } else {
                (c.track_index as isize + track_delta).max(1) as usize
            };
            max_dst_track = max_dst_track.max(dst_track);
            if self.is_track_locked(dst_track) {
                return false;
            }
            if self.timeline_clips.iter().any(|other| {
                !movable_ids.contains(&other.id)
                    && other.track_index == dst_track
                    && other.is_sticker_clip() != c.is_sticker_clip()
            }) {
                return false;
            }
            let s = (c.start_secs + eff_delta).max(0.0);
            if self.has_overlap_on_track_excluding(dst_track, s, c.duration_secs(), &movable_ids) {
                return false;
            }
        }
        if self.overlay_tracks.len() < max_dst_track {
            self.overlay_tracks
                .resize(max_dst_track, OverlayTrackHeaderState::default());
        }
        for c in &mut self.timeline_clips {
            if movable_ids.contains(&c.id) {
                let dst_track = if same_source_track {
                    target_anchor_track
                } else {
                    (c.track_index as isize + track_delta).max(1) as usize
                };
                c.track_index = dst_track;
                c.start_secs = (c.start_secs + eff_delta).max(0.0);
            }
        }
        if any_left_main && self.timeline.main_track_magnet {
            self.compact_main_track();
        }
        self.sync_overlay_tracks();
        true
    }

    fn collect_linked_overlay_parents(
        &self,
        main_before: &[(u64, f64, f64)],
    ) -> Vec<(u64, u64, f64)> {
        self.timeline_clips
            .iter()
            .filter(|c| is_overlay_track_index(c.track_index) && !self.is_track_locked(c.track_index))
            .filter_map(|ov| {
                main_before
                    .iter()
                    .find(|&&(_, ms, me)| ov.start_secs >= ms - 1e-4 && ov.start_secs < me - 1e-4)
                    .map(|&(mid, ms, _)| (ov.id, mid, ms))
            })
            .collect()
    }

    fn apply_linked_overlay_shifts(&mut self, parents: &[(u64, u64, f64)]) {
        for &(ov_id, main_id, old_main_start) in parents {
            let Some(new_main_start) = self
                .timeline_clips
                .iter()
                .find(|c| c.id == main_id)
                .map(|c| c.start_secs)
            else {
                continue;
            };
            let delta = new_main_start - old_main_start;
            if delta.abs() > 1e-6 {
                if let Some(ov) = self.timeline_clips.iter_mut().find(|c| c.id == ov_id) {
                    ov.start_secs = (ov.start_secs + delta).max(0.0);
                }
            }
        }
    }

    pub(crate) fn compact_main_track(&mut self) {
        let mut main_order: Vec<(u64, f64)> = self
            .timeline_clips
            .iter()
            .filter(|c| c.track_index == 0)
            .map(|c| (c.id, c.start_secs))
            .collect();
        main_order.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        let mut cursor = 0.0;
        for (id, _) in main_order {
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == id) {
                c.start_secs = cursor;
                cursor = c.end_secs();
            }
        }
    }

    /// Toggles `Main track magnet (P)` matching CapCut 10.0 (`en.po` locked-track guards + instant
    /// magnetic gap compaction when re-enabled `OFF -> ON`, including linked overlay shifts).
    pub fn toggle_main_track_magnet(&mut self) -> Result<bool, &'static str> {
        if self.is_track_locked(0) {
            return Err(if self.timeline.main_track_magnet {
                "Main track is locked. Couldn't turn off main track magnet."
            } else {
                "Main track is locked. Couldn't turn on main track magnet."
            });
        }
        let next = !self.timeline.main_track_magnet;
        self.timeline.main_track_magnet = next;
        if next {
            let mut main_clips: Vec<(u64, f64, f64)> = self
                .timeline_clips
                .iter()
                .filter(|c| c.track_index == 0)
                .map(|c| (c.id, c.start_secs, c.end_secs()))
                .collect();
            main_clips.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
            let mut cursor = 0.0;
            let has_gap = main_clips.iter().any(|&(_, start, end)| {
                let gap = (start - cursor).abs() > 1e-4;
                cursor = cursor + (end - start);
                gap
            });
            if has_gap {
                self.timeline_undo_stack.push(self.timeline_clips.clone());
                self.timeline_redo_stack.clear();
                let link_overlays = self.timeline.linkage && self.timeline.linkage_settings.overlay;
                let overlay_parents = if link_overlays {
                    self.collect_linked_overlay_parents(&main_clips)
                } else {
                    Vec::new()
                };
                self.compact_main_track();
                if link_overlays {
                    self.apply_linked_overlay_shifts(&overlay_parents);
                }
                let total = self.timeline_duration_secs();
                if self.timeline_playhead_secs > total {
                    self.timeline_playhead_secs = total;
                }
            }
        }
        Ok(next)
    }

    /// Fits the Timeline horizontal zoom (`quicklyAdjustZoomFit`, `Shift+Z`) so the full timeline
    /// duration spans cleanly inside `viewport_w`.
    pub fn zoom_fit_to_viewport(&mut self, viewport_w: f32, time_left_margin: f32) {
        let total = self.timeline_duration_secs();
        self.timeline.zoom_level =
            TimelineToolState::compute_zoom_fit_level(total, viewport_w, time_left_margin);
    }

    /// Sets CapCut 10.0's initial empty-project zoom (`VECConstKeys::kWidthRatioForEmptyProject = 0.33`)
    /// when the first clip(s) enter an empty Timeline so the initial clip occupies `33%` of the
    /// scrollable canvas width (`~224px` at `1268×650`).
    pub fn zoom_for_first_clip_in_empty_timeline(&mut self, viewport_w: f32, time_left_margin: f32) {
        let total = self.timeline_duration_secs();
        self.timeline.zoom_level =
            TimelineToolState::compute_empty_project_zoom_level(total, viewport_w, time_left_margin);
    }

    /// Imports a freshly recorded Voiceover `.wav` file and places it onto the topmost free
    /// non-overlapping dedicated Audio track below Main Track starting at `start_secs`.
    pub fn add_recorded_voiceover(
        &mut self,
        path: String,
        file_name: String,
        duration_secs: f64,
        start_secs: f64,
        timestamp_label: String,
    ) -> Option<(u64, u64)> {
        let dur = duration_secs.max(0.1);
        let media_id = self.add_imported_media(
            path,
            file_name,
            MediaAssetKind::Audio,
            dur,
            0,
            0,
            30.0,
            timestamp_label.clone(),
        );
        let start = start_secs.max(0.0);
        let track_idx = self.find_free_audio_track(start, dur);
        let clip_id = self.add_media_to_timeline_on_track(
            media_id,
            0.0,
            1.0,
            track_idx,
            start,
            false,
            timestamp_label,
        )?;
        Some((media_id, clip_id))
    }

    /// Collapses empty overlay tracks and clamps the playhead after an intra-timeline clip drag ends.
    pub fn finish_clip_move_cleanup(&mut self) {
        self.compact_empty_overlay_tracks();
        let total = self.timeline_duration_secs();
        if self.timeline_playhead_secs > total {
            self.timeline_playhead_secs = total;
        }
    }

    /// Undoes the last Timeline edit (`Ctrl+Z`), including synchronized caption delete/move/trim steps.
    pub fn undo_timeline(&mut self) -> bool {
        let Some(prev) = self.timeline_undo_stack.pop() else {
            return false;
        };
        let undo_idx = self.timeline_undo_stack.len();
        let redo_idx = self.timeline_redo_stack.len();
        self.caption_redo_stack.retain(|(i, _)| *i < redo_idx);
        self.marker_redo_stack.retain(|(i, _)| *i < redo_idx);
        self.transcript_redo_stack.retain(|(i, _)| *i < redo_idx);
        let clips_changed = self.timeline_clips != prev;
        self.timeline_redo_stack.push(self.timeline_clips.clone());
        self.timeline_clips = prev;

        let mut captions_changed = false;
        let mut restored_caption_ids: Vec<u64> = Vec::new();
        while self
            .caption_undo_stack
            .last()
            .is_some_and(|(idx, _)| *idx > undo_idx)
        {
            self.caption_undo_stack.pop();
        }
        if self
            .caption_undo_stack
            .last()
            .is_some_and(|(idx, _)| *idx == undo_idx)
        {
            if let Some((_, prev_caps)) = self.caption_undo_stack.pop() {
                if self.caption_clips != prev_caps {
                    captions_changed = true;
                    let cur_ids: HashSet<u64> = self.caption_clips.iter().map(|c| c.id).collect();
                    restored_caption_ids = prev_caps
                        .iter()
                        .filter(|c| !cur_ids.contains(&c.id))
                        .map(|c| c.id)
                        .collect();
                }
                self.caption_redo_stack
                    .push((redo_idx, self.caption_clips.clone()));
                self.caption_clips = prev_caps;
            }
        }

        let mut markers_changed = false;
        while self
            .marker_undo_stack
            .last()
            .is_some_and(|(idx, _)| *idx > undo_idx)
        {
            self.marker_undo_stack.pop();
        }
        if self
            .marker_undo_stack
            .last()
            .is_some_and(|(idx, _)| *idx == undo_idx)
        {
            if let Some((_, prev_marks)) = self.marker_undo_stack.pop() {
                markers_changed = self.timeline_markers != prev_marks;
                self.marker_redo_stack
                    .push((redo_idx, self.timeline_markers.clone()));
                self.timeline_markers = prev_marks;
            }
        }

        while self
            .transcript_undo_stack
            .last()
            .is_some_and(|(idx, _)| *idx > undo_idx)
        {
            self.transcript_undo_stack.pop();
        }
        if self
            .transcript_undo_stack
            .last()
            .is_some_and(|(idx, _)| *idx == undo_idx)
        {
            if let Some((_, prev_doc)) = self.transcript_undo_stack.pop() {
                self.transcript_redo_stack
                    .push((redo_idx, self.transcript_doc.clone()));
                self.transcript_doc = prev_doc;
            }
        }

        self.sync_overlay_tracks();
        if !clips_changed && markers_changed && !captions_changed {
            // Preserve current clip selection when undoing a marker-only action.
        } else if !clips_changed && captions_changed {
            self.selected_timeline_clip_id = None;
            self.selected_timeline_clip_ids.clear();
            if !restored_caption_ids.is_empty() {
                self.set_caption_clip_selection(restored_caption_ids);
            } else {
                let valid = self.selected_caption_clip_ids_effective();
                self.set_caption_clip_selection(valid);
            }
        } else if let Some(last_id) = self.timeline_clips.last().map(|c| c.id) {
            self.select_single_timeline_clip(last_id);
        } else {
            self.clear_timeline_selection();
        }
        self.is_playing = false;
        let max_t = self.timeline_duration_secs();
        self.timeline_playhead_secs = self.timeline_playhead_secs.min(max_t);
        true
    }

    /// Redoes the last undone Timeline edit (`Ctrl+Shift+Z`), including synchronized caption & marker steps.
    pub fn redo_timeline(&mut self) -> bool {
        let Some(next) = self.timeline_redo_stack.pop() else {
            return false;
        };
        let redo_idx = self.timeline_redo_stack.len();
        let undo_idx = self.timeline_undo_stack.len();
        self.caption_undo_stack.retain(|(i, _)| *i < undo_idx);
        self.marker_undo_stack.retain(|(i, _)| *i < undo_idx);
        self.transcript_undo_stack.retain(|(i, _)| *i < undo_idx);
        let clips_changed = self.timeline_clips != next;
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_clips = next;

        let mut captions_changed = false;
        while self
            .caption_redo_stack
            .last()
            .is_some_and(|(idx, _)| *idx > redo_idx)
        {
            self.caption_redo_stack.pop();
        }
        if self
            .caption_redo_stack
            .last()
            .is_some_and(|(idx, _)| *idx == redo_idx)
        {
            if let Some((_, next_caps)) = self.caption_redo_stack.pop() {
                captions_changed = self.caption_clips != next_caps;
                self.caption_undo_stack
                    .push((undo_idx, self.caption_clips.clone()));
                self.caption_clips = next_caps;
            }
        }

        let mut markers_changed = false;
        while self
            .marker_redo_stack
            .last()
            .is_some_and(|(idx, _)| *idx > redo_idx)
        {
            self.marker_redo_stack.pop();
        }
        if self
            .marker_redo_stack
            .last()
            .is_some_and(|(idx, _)| *idx == redo_idx)
        {
            if let Some((_, next_marks)) = self.marker_redo_stack.pop() {
                markers_changed = self.timeline_markers != next_marks;
                self.marker_undo_stack
                    .push((undo_idx, self.timeline_markers.clone()));
                self.timeline_markers = next_marks;
            }
        }

        while self
            .transcript_redo_stack
            .last()
            .is_some_and(|(idx, _)| *idx > redo_idx)
        {
            self.transcript_redo_stack.pop();
        }
        if self
            .transcript_redo_stack
            .last()
            .is_some_and(|(idx, _)| *idx == redo_idx)
        {
            if let Some((_, next_doc)) = self.transcript_redo_stack.pop() {
                self.transcript_undo_stack
                    .push((undo_idx, self.transcript_doc.clone()));
                self.transcript_doc = next_doc;
            }
        }

        self.sync_overlay_tracks();
        if !clips_changed && markers_changed && !captions_changed {
            // Preserve current clip selection when redoing a marker-only action.
        } else if !clips_changed && captions_changed {
            let valid = self.selected_caption_clip_ids_effective();
            self.set_caption_clip_selection(valid);
        } else if let Some(last_id) = self.timeline_clips.last().map(|c| c.id) {
            self.select_single_timeline_clip(last_id);
        } else {
            self.clear_timeline_selection();
        }
        self.is_playing = false;
        let max_t = self.timeline_duration_secs();
        self.timeline_playhead_secs = self.timeline_playhead_secs.min(max_t);
        true
    }
}
