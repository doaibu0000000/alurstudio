use std::collections::HashSet;

use capcut_core::editor::{ImportedMediaAsset, MediaAssetKind, VideoBlendMode};

use crate::clip::TimelineClip;
use crate::track::{
    AudioTrackHeaderState, AudioWaveformSize, OverlayTrackHeaderState, TrackHeightMode,
    audio_track_slot, is_audio_track_index, is_overlay_track_index,
};
use crate::workspace::EditorWorkspaceState;

/// Trait boundary (`crates/timeline/README.md`) decoupling time-based timeline evaluation from UI & renderers.
pub trait TimelineEvaluator {
    fn total_duration_secs(&self) -> f64;
    fn active_video_clip_at(&self, time_secs: f64) -> Option<(&TimelineClip, &ImportedMediaAsset)>;
    fn active_audio_clips(&self, time_secs: f64) -> Vec<(&TimelineClip, &ImportedMediaAsset)>;
}

impl TimelineEvaluator for EditorWorkspaceState {
    fn total_duration_secs(&self) -> f64 {
        self.timeline_duration_secs()
    }

    fn active_video_clip_at(&self, time_secs: f64) -> Option<(&TimelineClip, &ImportedMediaAsset)> {
        self.active_visible_video_clip_at(time_secs)
    }

    fn active_audio_clips(&self, time_secs: f64) -> Vec<(&TimelineClip, &ImportedMediaAsset)> {
        self.active_audio_clips_at(time_secs)
    }
}

impl EditorWorkspaceState {
    /// Total duration across all Timeline tracks (main + overlay + captions).
    #[must_use]
    pub fn timeline_duration_secs(&self) -> f64 {
        let clip_max = self
            .timeline_clips
            .iter()
            .map(TimelineClip::end_secs)
            .fold(0.0_f64, f64::max);
        let cap_max = self
            .caption_clips
            .iter()
            .map(|c| c.end_secs)
            .fold(0.0_f64, f64::max);
        clip_max.max(cap_max)
    }

    /// Total duration of the main video track (`track_index == 0`).
    #[must_use]
    pub fn main_track_duration_secs(&self) -> f64 {
        self.timeline_clips
            .iter()
            .filter(|c| c.track_index == 0)
            .map(TimelineClip::end_secs)
            .fold(0.0_f64, f64::max)
    }

    /// Returns `true` when at least one clip resides on the Main Video Track (`track_index == 0`).
    #[must_use]
    pub fn has_main_track_clips(&self) -> bool {
        self.timeline_clips.iter().any(|c| c.track_index == 0)
    }

    /// Returns `true` when the Timeline holds any clip across video, audio, or text/caption tracks.
    #[must_use]
    pub fn has_any_timeline_content(&self) -> bool {
        !self.timeline_clips.is_empty() || !self.caption_clips.is_empty()
    }

    /// Number of overlay video tracks currently present above the main track (`0` when only main exists).
    #[must_use]
    pub fn overlay_track_count(&self) -> usize {
        let max_clip_track = self
            .timeline_clips
            .iter()
            .filter(|c| is_overlay_track_index(c.track_index))
            .map(|c| c.track_index)
            .max()
            .unwrap_or(0);
        max_clip_track.max(self.overlay_tracks.len())
    }

    /// Number of dedicated Audio tracks currently present below the main track (`0` when none exist).
    #[must_use]
    pub fn audio_track_count(&self) -> usize {
        let max_audio_slots = self
            .timeline_clips
            .iter()
            .filter_map(|c| audio_track_slot(c.track_index).map(|slot| slot + 1))
            .max()
            .unwrap_or(0);
        max_audio_slots.max(self.audio_tracks.len())
    }

    #[must_use]
    pub fn is_track_locked(&self, track_index: usize) -> bool {
        if track_index == 0 {
            self.main_track.locked
        } else if let Some(slot) = audio_track_slot(track_index) {
            self.audio_tracks.get(slot).is_some_and(|t| t.locked)
        } else {
            self.overlay_tracks
                .get(track_index - 1)
                .is_some_and(|t| t.locked)
        }
    }

    #[must_use]
    pub fn is_track_hidden(&self, track_index: usize) -> bool {
        if track_index == 0 {
            self.main_track.hidden
        } else if is_audio_track_index(track_index) {
            // Audio tracks have no Hide/Eye toggle in CapCut (`TimeLineTrackHeader.qml`: `hideEnable = false`).
            false
        } else {
            self.overlay_tracks
                .get(track_index - 1)
                .is_some_and(|t| t.hidden)
        }
    }

    #[must_use]
    pub fn is_track_muted(&self, track_index: usize) -> bool {
        if track_index == 0 {
            self.main_track.muted
        } else if let Some(slot) = audio_track_slot(track_index) {
            self.audio_tracks.get(slot).is_some_and(|t| t.muted)
        } else {
            self.overlay_tracks
                .get(track_index - 1)
                .is_some_and(|t| t.muted)
        }
    }

    /// Returns whether audio playback for `track_index` is silenced — either explicitly muted
    /// (`TrackAttribute & 0x01`, `videoeditor.dll` `0x18170d8e9`) or hidden (`TrackAttribute & 0x02`,
    /// `VECreator.dll` `0x18277765b` + `videoeditor.dll` `0x181718625` where hiding a track disables
    /// the entire NLE segment including both video and audio while preserving the independent Mute flag).
    #[must_use]
    pub fn is_track_audio_silenced(&self, track_index: usize) -> bool {
        self.is_track_muted(track_index) || self.is_track_hidden(track_index)
    }

    /// Removes any clips on `track_index` from the current Timeline selection (used when locking a track).
    pub fn deselect_clips_on_track(&mut self, track_index: usize) {
        let remaining: Vec<u64> = self
            .selected_timeline_clip_ids_effective()
            .into_iter()
            .filter(|&id| {
                self.timeline_clips
                    .iter()
                    .find(|c| c.id == id)
                    .is_some_and(|c| c.track_index != track_index)
            })
            .collect();
        self.set_timeline_clip_selection(remaining);
    }

    pub fn toggle_track_locked(&mut self, track_index: usize) {
        let now_locked = if track_index == 0 {
            self.main_track.locked = !self.main_track.locked;
            self.main_track.locked
        } else if let Some(slot) = audio_track_slot(track_index) {
            if let Some(t) = self.audio_tracks.get_mut(slot) {
                t.locked = !t.locked;
                t.locked
            } else {
                false
            }
        } else if let Some(t) = self.overlay_tracks.get_mut(track_index - 1) {
            t.locked = !t.locked;
            t.locked
        } else {
            false
        };
        if now_locked {
            self.deselect_clips_on_track(track_index);
        }
    }

    pub fn toggle_track_hidden(&mut self, track_index: usize) {
        if track_index == 0 {
            self.main_track.hidden = !self.main_track.hidden;
        } else if is_audio_track_index(track_index) {
            // Audio tracks cannot be hidden.
        } else if let Some(t) = self.overlay_tracks.get_mut(track_index - 1) {
            t.hidden = !t.hidden;
        }
    }

    pub fn toggle_track_muted(&mut self, track_index: usize) {
        if track_index == 0 {
            self.main_track.muted = !self.main_track.muted;
        } else if let Some(slot) = audio_track_slot(track_index) {
            if let Some(t) = self.audio_tracks.get_mut(slot) {
                t.muted = !t.muted;
            }
        } else if let Some(t) = self.overlay_tracks.get_mut(track_index - 1) {
            t.muted = !t.muted;
        }
    }

    /// Returns the independent `Track height` preset (`Short / Default / Tall`) for `track_index`.
    #[must_use]
    pub fn track_height_mode(&self, track_index: usize) -> TrackHeightMode {
        if track_index == 0 {
            self.main_track.height_mode
        } else if let Some(slot) = audio_track_slot(track_index) {
            self.audio_tracks
                .get(slot)
                .map_or(TrackHeightMode::Default, |t| t.height_mode)
        } else {
            self.overlay_tracks
                .get(track_index - 1)
                .map_or(TrackHeightMode::Default, |t| t.height_mode)
        }
    }

    /// Sets the independent `Track height` preset (`Short / Default / Tall`) for `track_index`.
    pub fn set_track_height_mode(&mut self, track_index: usize, mode: TrackHeightMode) {
        if track_index == 0 {
            self.main_track.height_mode = mode;
        } else if let Some(slot) = audio_track_slot(track_index) {
            if self.audio_tracks.len() <= slot {
                self.audio_tracks
                    .resize(slot + 1, AudioTrackHeaderState::default());
            }
            self.audio_tracks[slot].height_mode = mode;
        } else if track_index >= 1 {
            let idx = track_index - 1;
            if self.overlay_tracks.len() <= idx {
                self.overlay_tracks
                    .resize(idx + 1, OverlayTrackHeaderState::default());
            }
            self.overlay_tracks[idx].height_mode = mode;
        }
    }

    /// Returns the `Audio waveform size` preset (`30% / 60% / 100%`) for a video track (`Main` or `Overlay`).
    #[must_use]
    pub fn track_waveform_size(&self, track_index: usize) -> AudioWaveformSize {
        if track_index == 0 {
            self.main_track.waveform_size
        } else if is_audio_track_index(track_index) {
            AudioWaveformSize::Pct100
        } else {
            self.overlay_tracks
                .get(track_index - 1)
                .map_or(AudioWaveformSize::Pct30, |t| t.waveform_size)
        }
    }

    /// Sets the `Audio waveform size` preset (`30% / 60% / 100%`) for a video track (`Main` or `Overlay`).
    pub fn set_track_waveform_size(&mut self, track_index: usize, size: AudioWaveformSize) {
        if track_index == 0 {
            self.main_track.waveform_size = size;
        } else if !is_audio_track_index(track_index) && track_index >= 1 {
            let idx = track_index - 1;
            if self.overlay_tracks.len() <= idx {
                self.overlay_tracks
                    .resize(idx + 1, OverlayTrackHeaderState::default());
            }
            self.overlay_tracks[idx].waveform_size = size;
        }
    }

    /// Returns true when `track_index` is an overlay track whose active clips are all stickers
    /// (drives CapCut `10.2.0.4372`'s compact `24px` amber sticker track & `sticker.svg` header).
    #[must_use]
    pub fn is_sticker_overlay_track(&self, track_index: usize) -> bool {
        if !is_overlay_track_index(track_index) {
            return false;
        }
        let mut any = false;
        for c in &self.timeline_clips {
            if c.track_index == track_index {
                any = true;
                if !c.is_sticker_clip() {
                    return false;
                }
            }
        }
        any
    }

    /// Collects the ordered `TrackHeightMode` for each active overlay track (`track_index = 1..=N`).
    #[must_use]
    pub fn overlay_track_heights(&self) -> Vec<TrackHeightMode> {
        let count = self.overlay_track_count();
        (0..count)
            .map(|i| {
                if self.is_sticker_overlay_track(i + 1) {
                    return TrackHeightMode::Short;
                }
                self.overlay_tracks
                    .get(i)
                    .map_or(TrackHeightMode::Default, |t| t.height_mode)
            })
            .collect()
    }

    /// Collects the ordered `TrackHeightMode` for each active dedicated Audio track (`slot = 0..M`).
    #[must_use]
    pub fn audio_track_heights(&self) -> Vec<TrackHeightMode> {
        let count = self.audio_track_count();
        (0..count)
            .map(|slot| {
                self.audio_tracks
                    .get(slot)
                    .map_or(TrackHeightMode::Default, |t| t.height_mode)
            })
            .collect()
    }

    /// Returns whether `[start_secs, start_secs + duration_secs)` overlaps any existing clip on `track_index`.
    #[must_use]
    pub fn has_overlap_on_track(
        &self,
        track_index: usize,
        start_secs: f64,
        duration_secs: f64,
        ignore_clip_id: Option<u64>,
    ) -> bool {
        match ignore_clip_id {
            Some(id) => self.has_overlap_on_track_excluding(track_index, start_secs, duration_secs, &[id]),
            None => self.has_overlap_on_track_excluding(track_index, start_secs, duration_secs, &[]),
        }
    }

    /// Checks whether `[start_secs, start_secs + duration_secs]` overlaps any clip on
    /// `track_index` outside `ignore_clip_ids` (used for 2D multi-clip drag placement).
    #[must_use]
    pub fn has_overlap_on_track_excluding(
        &self,
        track_index: usize,
        start_secs: f64,
        duration_secs: f64,
        ignore_clip_ids: &[u64],
    ) -> bool {
        let end_secs = start_secs + duration_secs.max(0.05);
        self.timeline_clips.iter().any(|c| {
            c.track_index == track_index
                && !ignore_clip_ids.contains(&c.id)
                && c.start_secs < end_secs - 1e-4
                && c.end_secs() > start_secs + 1e-4
        })
    }

    /// Returns `true` when `clip_id` belongs to the active single or multi-clip Timeline selection.
    #[must_use]
    pub fn is_timeline_clip_selected(&self, clip_id: u64) -> bool {
        self.selected_timeline_clip_id == Some(clip_id)
            || self.selected_timeline_clip_ids.contains(&clip_id)
    }

    /// Returns `true` when any clip on `track_index` is currently selected.
    #[must_use]
    pub fn is_track_selected(&self, track_index: usize) -> bool {
        self.timeline_clips
            .iter()
            .any(|c| c.track_index == track_index && self.is_timeline_clip_selected(c.id))
    }

    /// Returns all currently selected valid Timeline clip IDs without duplicates in O(N + K).
    #[must_use]
    pub fn selected_timeline_clip_ids_effective(&self) -> Vec<u64> {
        if self.timeline_clips.is_empty()
            || (self.selected_timeline_clip_ids.is_empty() && self.selected_timeline_clip_id.is_none())
        {
            return Vec::new();
        }
        let valid_ids: HashSet<u64> = self.timeline_clips.iter().map(|c| c.id).collect();
        let mut seen: HashSet<u64> = HashSet::with_capacity(self.selected_timeline_clip_ids.len() + 1);
        let mut ids: Vec<u64> = Vec::with_capacity(self.selected_timeline_clip_ids.len() + 1);
        for &id in &self.selected_timeline_clip_ids {
            if valid_ids.contains(&id) && seen.insert(id) {
                ids.push(id);
            }
        }
        if let Some(id) = self.selected_timeline_clip_id
            && valid_ids.contains(&id)
            && seen.insert(id)
        {
            ids.push(id);
        }
        ids
    }

    /// Fast check for whether at least one valid Timeline clip is currently selected.
    #[must_use]
    pub fn has_selected_timeline_clips(&self) -> bool {
        if self.timeline_clips.is_empty()
            || (self.selected_timeline_clip_ids.is_empty() && self.selected_timeline_clip_id.is_none())
        {
            return false;
        }
        if let Some(id) = self.selected_timeline_clip_id
            && self.timeline_clips.iter().any(|c| c.id == id)
        {
            return true;
        }
        if self.selected_timeline_clip_ids.is_empty() {
            return false;
        }
        let selected: HashSet<u64> = self.selected_timeline_clip_ids.iter().copied().collect();
        self.timeline_clips.iter().any(|c| selected.contains(&c.id))
    }

    /// Replaces the Timeline selection with a single clip — expanding automatically to all unlocked
    /// members of the same `Group` (`Ctrl+G`) when the clip is grouped, matching CapCut 10.0.
    pub fn select_single_timeline_clip(&mut self, clip_id: u64) {
        self.selected_caption_clip_id = None;
        self.selected_caption_clip_ids.clear();
        self.selected_timeline_clip_id = Some(clip_id);
        self.selected_timeline_clip_ids.clear();
        let group_id = self
            .timeline_clips
            .iter()
            .find(|c| c.id == clip_id)
            .and_then(|c| c.meta.group_id);
        if let Some(gid) = group_id {
            for c in &self.timeline_clips {
                if c.meta.group_id == Some(gid) && !self.is_track_locked(c.track_index) {
                    self.selected_timeline_clip_ids.push(c.id);
                }
            }
            if !self.selected_timeline_clip_ids.contains(&clip_id) {
                self.selected_timeline_clip_ids.push(clip_id);
            }
        } else {
            self.selected_timeline_clip_ids.push(clip_id);
        }
    }

    /// Toggles a clip inside the multi-selection (`Ctrl+Click`).
    pub fn toggle_timeline_clip_selected(&mut self, clip_id: u64) {
        let mut ids = self.selected_timeline_clip_ids_effective();
        if let Some(pos) = ids.iter().position(|&id| id == clip_id) {
            ids.remove(pos);
        } else if self.timeline_clips.iter().any(|c| c.id == clip_id) {
            ids.push(clip_id);
        }
        self.set_timeline_clip_selection(ids);
    }

    /// Replaces the Timeline selection with a deduplicated set of clip IDs (e.g. marquee box select).
    pub fn set_timeline_clip_selection(&mut self, clip_ids: Vec<u64>) {
        self.selected_timeline_clip_ids.clear();
        for id in clip_ids {
            if self.timeline_clips.iter().any(|c| c.id == id)
                && !self.selected_timeline_clip_ids.contains(&id)
            {
                self.selected_timeline_clip_ids.push(id);
            }
        }
        self.selected_timeline_clip_id = self.selected_timeline_clip_ids.last().copied();
    }

    /// Clears all selected Timeline clips.
    pub fn clear_timeline_selection(&mut self) {
        self.selected_timeline_clip_id = None;
        self.selected_timeline_clip_ids.clear();
        self.selected_caption_clip_id = None;
        self.selected_caption_clip_ids.clear();
    }

    /// Returns the currently selected primary Timeline clip (if any).
    #[must_use]
    pub fn selected_timeline_clip(&self) -> Option<&TimelineClip> {
        let id = self
            .selected_timeline_clip_id
            .or_else(|| self.selected_timeline_clip_ids.last().copied())?;
        self.timeline_clips.iter().find(|c| c.id == id)
    }

    /// Returns a mutable reference to the currently selected primary Timeline clip (if any).
    #[must_use]
    pub fn selected_timeline_clip_mut(&mut self) -> Option<&mut TimelineClip> {
        let id = self
            .selected_timeline_clip_id
            .or_else(|| self.selected_timeline_clip_ids.last().copied())?;
        self.timeline_clips.iter_mut().find(|c| c.id == id)
    }

    /// Resolves the effective media kind of a Timeline clip (`MediaAssetKind::Audio` for extracted
    /// audio segments even when referencing a Video media asset).
    #[must_use]
    pub fn effective_clip_kind(&self, clip: &TimelineClip) -> Option<MediaAssetKind> {
        if clip.quick_tools.is_extracted_audio {
            return Some(MediaAssetKind::Audio);
        }
        self.media_by_id(clip.media_id).map(|a| a.kind)
    }

    /// Returns the effective media kind of the currently selected primary Timeline clip (if any
    /// and on an unlocked track).
    #[must_use]
    pub fn selected_timeline_clip_kind(&self) -> Option<MediaAssetKind> {
        let clip = self.selected_timeline_clip()?;
        if self.is_track_locked(clip.track_index) {
            return None;
        }
        self.effective_clip_kind(clip)
    }

    /// Resolves the topmost visible Timeline clip covering `time_secs` (overlay tracks override the
    /// main track beneath them, matching CapCut's compositing order), falling back to a clip ending
    /// right at `time_secs` (`<= 0.05s`).
    #[must_use]
    pub fn active_timeline_clip_at(
        &self,
        time_secs: f64,
    ) -> Option<(&TimelineClip, &ImportedMediaAsset)> {
        let priority = |c: &&TimelineClip| (!is_audio_track_index(c.track_index), c.track_index, c.id);
        let clip = self
            .timeline_clips
            .iter()
            .filter(|c| !c.disabled && !self.is_track_hidden(c.track_index))
            .filter(|c| time_secs >= c.start_secs && time_secs < c.end_secs())
            .max_by_key(priority)
            .or_else(|| {
                self.timeline_clips
                    .iter()
                    .filter(|c| !c.disabled && !self.is_track_hidden(c.track_index))
                    .filter(|c| (time_secs - c.end_secs()).abs() <= 0.05)
                    .max_by_key(priority)
            })
            .or_else(|| {
                self.timeline_clips
                    .iter()
                    .filter(|c| !c.disabled)
                    .filter(|c| time_secs >= c.start_secs && time_secs < c.end_secs())
                    .max_by_key(priority)
            })?;
        let asset = self.media_by_id(clip.media_id)?;
        Some((clip, asset))
    }

    /// Resolves ALL visible visual (`Video` / `Photo`) Timeline clips covering `time_secs`,
    /// ordered strictly bottom-to-top by `(track_index, id)` (Main Track `0` at bottom ->
    /// Overlay `1` -> Overlay `2` -> ...), matching CapCut 10.0's `render_index_track_mode_on`
    /// multi-track layer compositing (`videoeditor.dll` `0x3369140`).
    ///
    /// Returns an empty `Vec` inside empty gaps or when all covering tracks are hidden, holding
    /// all ending visual layers' last frames only when parked at the end of the Timeline
    /// (`time_secs >= timeline_duration_secs() - 0.05`).
    #[must_use]
    pub fn active_visible_video_clips_at(
        &self,
        time_secs: f64,
    ) -> Vec<(&TimelineClip, &ImportedMediaAsset)> {
        let mut layers: Vec<(&TimelineClip, &ImportedMediaAsset)> = self
            .timeline_clips
            .iter()
            .filter(|c| !c.disabled && !self.is_track_hidden(c.track_index))
            .filter(|c| !c.quick_tools.is_extracted_audio)
            .filter(|c| time_secs >= c.start_secs && time_secs < c.end_secs())
            .filter_map(|c| {
                let asset = self.media_by_id(c.media_id)?;
                matches!(asset.kind, MediaAssetKind::Video | MediaAssetKind::Photo)
                    .then_some((c, asset))
            })
            .collect();

        if layers.is_empty() {
            let total = self.timeline_duration_secs();
            if total > 0.0 && time_secs >= total - 0.05 {
                layers = self
                    .timeline_clips
                    .iter()
                    .filter(|c| !c.disabled && !self.is_track_hidden(c.track_index))
                    .filter(|c| !c.quick_tools.is_extracted_audio)
                    .filter(|c| (time_secs - c.end_secs()).abs() <= 0.05)
                    .filter_map(|c| {
                        let asset = self.media_by_id(c.media_id)?;
                        matches!(asset.kind, MediaAssetKind::Video | MediaAssetKind::Photo)
                            .then_some((c, asset))
                    })
                    .collect();
            }
        }

        layers.sort_by_key(|(c, _)| (c.track_index, c.id));
        layers
    }

    /// Computes a clip's normalized axis-aligned canvas coverage rectangle
    /// `[min_x, min_y, max_x, max_y]` inside `[-0.5..=0.5, -0.5..=0.5]` when the clip is
    /// mathematically guaranteed to be 100% opaque and unrotated at `time_secs`.
    /// Returns `None` conservatively whenever transparency, blending, alpha cutout, rotation,
    /// chroma key, incoming transition, or sticker/shape alpha could reveal pixels beneath it.
    fn opaque_layer_canvas_rect(
        &self,
        clip: &TimelineClip,
        asset: &ImportedMediaAsset,
        time_secs: f64,
        canvas_w: f32,
        canvas_h: f32,
    ) -> Option<[f32; 4]> {
        if asset.kind != MediaAssetKind::Video
            || asset.path.starts_with("fx://")
            || clip.is_sticker_clip()
            || clip.is_shape_clip()
            || clip.quick_tools.auto_removal
            || clip.quick_tools.stabilize
            || clip.meta.basic_fx.custom_removal_enabled
            || clip.meta.basic_fx.has_active_canvas_bg()
            || self.chroma_key_enabled
        {
            return None;
        }
        let eff_blend = clip.effective_blend_at(time_secs);
        if eff_blend.effective_mode() != VideoBlendMode::Default
            || eff_blend.effective_opacity() < 0.999
        {
            return None;
        }
        if let Some(ref tr) = clip.meta.in_transition {
            if time_secs < clip.start_secs + tr.duration_secs.max(0.0) {
                return None;
            }
        }
        Self::layer_axis_aligned_rect(clip, asset, time_secs, canvas_w, canvas_h)
    }

    /// Computes an axis-aligned clip's normalized coverage rect inside `[-0.5..=0.5, -0.5..=0.5]`,
    /// returning `None` if rotated, sticker/shape, or missing valid dimensions.
    fn layer_axis_aligned_rect(
        clip: &TimelineClip,
        asset: &ImportedMediaAsset,
        time_secs: f64,
        canvas_w: f32,
        canvas_h: f32,
    ) -> Option<[f32; 4]> {
        if clip.is_sticker_clip() || clip.is_shape_clip() {
            return None;
        }
        let crop = clip.meta.crop.clamped();
        if crop.rotate_deg.abs() >= 1e-3 {
            return None;
        }
        let mut tf = clip.effective_transform_at(time_secs);
        let ai_mv = crate::effective_ai_movement_offset(clip, time_secs);
        if ai_mv != crate::AiMovementOffset::default() {
            tf.scale_x = (tf.scale_x * ai_mv.scale_mul).clamp(1.0, 2000.0);
            tf.scale_y = (tf.scale_y * ai_mv.scale_mul).clamp(1.0, 2000.0);
            tf.rotate_deg += ai_mv.rotate_deg;
            tf.pos_x += ai_mv.pos_x;
            tf.pos_y += ai_mv.pos_y;
        }
        if tf.rotate_deg.abs() >= 1e-3 {
            return None;
        }
        let (src_w, src_h) = if asset.width > 0 && asset.height > 0 {
            (asset.width as f32, asset.height as f32)
        } else {
            (canvas_w, canvas_h)
        };
        let (eff_src_w, eff_src_h) = crop.cropped_dimensions(src_w, src_h);
        if eff_src_w <= 0.0 || eff_src_h <= 0.0 {
            return None;
        }
        let media_ar = eff_src_w / eff_src_h;
        let canvas_ar = canvas_w.max(1.0) / canvas_h.max(1.0);
        let (fit_w, fit_h) = if media_ar >= canvas_ar {
            (1.0_f32, (canvas_ar / media_ar).min(1.0))
        } else {
            ((media_ar / canvas_ar).min(1.0), 1.0_f32)
        };
        let (sx, sy) = tf.effective_scales();
        let w = fit_w * (sx / 100.0);
        let h = fit_h * (sy / 100.0);
        let u = fit_w / eff_src_w;
        let cx = tf.pos_x * u;
        let cy = -tf.pos_y * u;
        Some([cx - w * 0.5, cy - h * 0.5, cx + w * 0.5, cy + h * 0.5])
    }

    /// Returns active visible visual layers at `time_secs` (bottom-to-top) after culling lower
    /// layers that are 100% covered by an opaque, unrotated upper video layer (e.g. Track 2 &
    /// Track 1 sitting wholly behind a full-canvas Track 3 video). Prevents wasting video decoders
    /// and GPU uploads on completely invisible tracks while preserving all lower-track audio.
    #[must_use]
    pub fn active_unoccluded_video_clips_at(
        &self,
        time_secs: f64,
    ) -> Vec<(&TimelineClip, &ImportedMediaAsset)> {
        let layers = self.active_visible_video_clips_at(time_secs);
        if layers.len() <= 1 {
            return layers;
        }
        let (canvas_w, canvas_h) = self
            .timeline_canvas_dimensions()
            .or_else(|| {
                layers
                    .first()
                    .and_then(|(_, a)| (a.width > 0 && a.height > 0).then_some((a.width, a.height)))
            })
            .map_or((1920.0_f32, 1080.0_f32), |(w, h)| (w as f32, h as f32));

        let mut occluders: Vec<[f32; 4]> = Vec::new();
        let mut full_canvas_occluded = false;
        let mut kept_rev: Vec<(&TimelineClip, &ImportedMediaAsset)> =
            Vec::with_capacity(layers.len());

        for &(clip, asset) in layers.iter().rev() {
            if full_canvas_occluded {
                continue;
            }
            let covered_by_upper = if occluders.is_empty() || clip.meta.basic_fx.has_active_canvas_bg() {
                false
            } else if let Some(b_raw) =
                Self::layer_axis_aligned_rect(clip, asset, time_secs, canvas_w, canvas_h)
            {
                let b_vis = [
                    b_raw[0].clamp(-0.5, 0.5),
                    b_raw[1].clamp(-0.5, 0.5),
                    b_raw[2].clamp(-0.5, 0.5),
                    b_raw[3].clamp(-0.5, 0.5),
                ];
                occluders.iter().any(|u| {
                    u[0] <= b_vis[0] + 1e-3
                        && u[1] <= b_vis[1] + 1e-3
                        && u[2] >= b_vis[2] - 1e-3
                        && u[3] >= b_vis[3] - 1e-3
                })
            } else {
                false
            };

            if covered_by_upper {
                continue;
            }

            kept_rev.push((clip, asset));

            if let Some(u_rect) =
                self.opaque_layer_canvas_rect(clip, asset, time_secs, canvas_w, canvas_h)
            {
                if u_rect[0] <= -0.499
                    && u_rect[1] <= -0.499
                    && u_rect[2] >= 0.499
                    && u_rect[3] >= 0.499
                {
                    full_canvas_occluded = true;
                } else {
                    occluders.push(u_rect);
                }
            }
        }

        kept_rev.reverse();
        kept_rev
    }

    /// Collects unoccluded `Video` clips that will become visible within
    /// `(time_secs, time_secs + lookahead_secs]` — either because a new clip starts OR because an
    /// occluding upper layer ends and reveals an underlying track — so `TimelinePlaybackEngine`
    /// pre-warms newly exposed tracks seamlessly with 0ms cut latency.
    #[must_use]
    pub fn upcoming_unoccluded_video_clips_after(
        &self,
        time_secs: f64,
        lookahead_secs: f64,
    ) -> Vec<(f64, &TimelineClip, &ImportedMediaAsset)> {
        if lookahead_secs <= 0.0 {
            return Vec::new();
        }
        let horizon = time_secs + lookahead_secs;
        let active_now: HashSet<u64> = self
            .active_unoccluded_video_clips_at(time_secs)
            .into_iter()
            .map(|(c, _)| c.id)
            .collect();

        let mut boundaries: Vec<f64> = Vec::new();
        for c in &self.timeline_clips {
            if c.disabled || self.is_track_hidden(c.track_index) || c.quick_tools.is_extracted_audio {
                continue;
            }
            if c.start_secs > time_secs + 1e-4 && c.start_secs <= horizon {
                boundaries.push(c.start_secs);
            }
            let end = c.end_secs();
            if end > time_secs + 1e-4 && end <= horizon {
                boundaries.push(end);
            }
        }
        boundaries.sort_by(f64::total_cmp);
        boundaries.dedup_by(|a, b| (*a - *b).abs() < 1e-4);

        let mut seen: HashSet<u64> = active_now;
        let mut upcoming: Vec<(f64, &TimelineClip, &ImportedMediaAsset)> = Vec::new();
        for t in boundaries {
            for (c, a) in self.active_unoccluded_video_clips_at(t + 1e-3) {
                if a.kind == MediaAssetKind::Video && seen.insert(c.id) {
                    upcoming.push((t, c, a));
                }
            }
        }
        upcoming.sort_by(|a, b| {
            a.0.total_cmp(&b.0)
                .then_with(|| a.1.track_index.cmp(&b.1.track_index))
                .then_with(|| a.1.id.cmp(&b.1.id))
        });
        upcoming
    }

    /// Resolves the topmost visible visual (`Video` / `Photo`) Timeline clip covering `time_secs`.
    /// Unlike `active_timeline_clip_at`, returns `None` inside empty gaps or when all covering
    /// tracks are hidden, holding the ending clip's last frame only when parked at the end of the
    /// Timeline (`time_secs >= timeline_duration_secs() - 0.05`).
    #[must_use]
    pub fn active_visible_video_clip_at(
        &self,
        time_secs: f64,
    ) -> Option<(&TimelineClip, &ImportedMediaAsset)> {
        self.active_visible_video_clips_at(time_secs)
            .into_iter()
            .last()
    }

    /// Collects all visible `Video` clips starting within `(time_secs, time_secs + lookahead_secs]`
    /// that are not already active at `time_secs`, ordered by `(start_secs, track_index, id)`,
    /// so `TimelinePlaybackEngine` can pre-warm multi-track video decoders with 0ms latency.
    #[must_use]
    pub fn upcoming_visible_video_clips_after(
        &self,
        time_secs: f64,
        lookahead_secs: f64,
    ) -> Vec<(f64, &TimelineClip, &ImportedMediaAsset)> {
        if lookahead_secs <= 0.0 {
            return Vec::new();
        }
        let horizon = time_secs + lookahead_secs;
        let mut upcoming: Vec<(f64, &TimelineClip, &ImportedMediaAsset)> = self
            .timeline_clips
            .iter()
            .filter(|c| !c.disabled && !self.is_track_hidden(c.track_index))
            .filter(|c| !c.quick_tools.is_extracted_audio)
            .filter(|c| c.start_secs > time_secs + 1e-4 && c.start_secs <= horizon)
            .filter_map(|c| {
                let asset = self.media_by_id(c.media_id)?;
                (asset.kind == MediaAssetKind::Video).then_some((c.start_secs, c, asset))
            })
            .collect();
        upcoming.sort_by(|a, b| {
            a.0.total_cmp(&b.0)
                .then_with(|| a.1.track_index.cmp(&b.1.track_index))
                .then_with(|| a.1.id.cmp(&b.1.id))
        });
        upcoming
    }

    /// Looks ahead up to `lookahead_secs` after `time_secs` for the earliest visible video clip
    /// transition (e.g. entering an overlay track or returning to the main track when an overlay
    /// ends) so the playback engine can pre-warm the upcoming decoder for 0ms frame-accurate cuts.
    #[must_use]
    pub fn next_visible_video_transition_after(
        &self,
        time_secs: f64,
        lookahead_secs: f64,
    ) -> Option<(f64, &TimelineClip, &ImportedMediaAsset)> {
        if lookahead_secs <= 0.0 {
            return None;
        }
        let current_id = self
            .active_visible_video_clip_at(time_secs)
            .map(|(c, _)| c.id);
        let horizon = time_secs + lookahead_secs;
        let mut boundaries: Vec<f64> = Vec::new();
        for c in &self.timeline_clips {
            if c.disabled || self.is_track_hidden(c.track_index) {
                continue;
            }
            if c.start_secs > time_secs + 1e-4 && c.start_secs <= horizon {
                boundaries.push(c.start_secs);
            }
            let end = c.end_secs();
            if end > time_secs + 1e-4 && end <= horizon {
                boundaries.push(end);
            }
        }
        boundaries.sort_by(f64::total_cmp);
        boundaries.dedup_by(|a, b| (*a - *b).abs() < 1e-5);
        for t in boundaries {
            if let Some((next_clip, next_asset)) = self.active_visible_video_clip_at(t + 1e-4) {
                if Some(next_clip.id) != current_id {
                    return Some((t, next_clip, next_asset));
                }
            }
        }
        None
    }

    /// Returns all audible (`Video` / `Audio`) Timeline clips covering `time_secs` on non-hidden
    /// tracks, ordered deterministically by `(track_index, id)`. Matching CapCut 10.0 REA
    /// (`videoeditor.dll` `0x181718625`), hiding a track disables both video and audio output while
    /// preserving the track's independent Mute flag (`is_track_muted`).
    #[must_use]
    pub fn active_audio_clips_at(&self, time_secs: f64) -> Vec<(&TimelineClip, &ImportedMediaAsset)> {
        let mut out: Vec<(&TimelineClip, &ImportedMediaAsset)> = self
            .timeline_clips
            .iter()
            .filter(|c| !c.disabled && !c.quick_tools.audio_extracted && !self.is_track_hidden(c.track_index))
            .filter(|c| time_secs >= c.start_secs && time_secs < c.end_secs())
            .filter_map(|c| {
                let asset = self.media_by_id(c.media_id)?;
                matches!(asset.kind, MediaAssetKind::Video | MediaAssetKind::Audio)
                    .then_some((c, asset))
            })
            .collect();
        out.sort_by_key(|(c, _)| (c.track_index, c.id));
        out
    }

    /// Returns the primary composition canvas dimensions `(width, height)` anchored to the first
    /// visual clip on Main Track (falling back to the first visual clip on any track, or CapCut's
    /// default `1920×1080` `16:9` black canvas when the Timeline contains only Audio clips),
    /// overridden when `details.aspect_ratio` selects an explicit CapCut `RatioSelectMenu.qml` preset.
    #[must_use]
    pub fn timeline_canvas_dimensions(&self) -> Option<(u32, u32)> {
        if self.timeline_clips.is_empty() {
            return None;
        }
        let pick_dim = |track_filter: Option<usize>, skip_stickers: bool| -> Option<(u32, u32)> {
            self.timeline_clips
                .iter()
                .filter(|c| track_filter.is_none_or(|t| c.track_index == t))
                .filter(|c| !skip_stickers || !c.is_sticker_clip())
                .filter_map(|c| self.media_by_id(c.media_id))
                .find(|a| {
                    matches!(a.kind, MediaAssetKind::Video | MediaAssetKind::Photo)
                        && a.width > 0
                        && a.height > 0
                })
                .map(|a| (a.width, a.height))
        };
        let orig = pick_dim(Some(0), true)
            .or_else(|| pick_dim(None, true))
            .or_else(|| pick_dim(Some(0), false));
        if let Some(override_dims) = self.details.aspect_ratio_dimensions() {
            return Some(override_dims);
        }
        orig.or(Some((1920, 1080)))
    }

    /// Collects all sorted, deduplicated Timeline cut boundaries (`0.0`, clip starts/ends).
    fn timeline_cut_points(&self) -> Vec<f64> {
        let mut pts = Vec::with_capacity(self.timeline_clips.len() * 2 + 1);
        pts.push(0.0);
        for c in &self.timeline_clips {
            pts.push(c.start_secs.max(0.0));
            pts.push(c.end_secs().max(0.0));
        }
        pts.sort_by(f64::total_cmp);
        pts.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
        pts
    }

    /// `Last cut point (↑)`: returns the nearest cut boundary strictly before `time_secs`.
    #[must_use]
    pub fn prev_cut_point_before(&self, time_secs: f64) -> Option<f64> {
        self.timeline_cut_points()
            .into_iter()
            .rev()
            .find(|&p| p < time_secs - 1e-3)
    }

    /// `Next cut point (↓)`: returns the nearest cut boundary strictly after `time_secs`.
    #[must_use]
    pub fn next_cut_point_after(&self, time_secs: f64) -> Option<f64> {
        self.timeline_cut_points()
            .into_iter()
            .find(|&p| p > time_secs + 1e-3)
    }
}
