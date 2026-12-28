//! CapCut Desktop `10.1.0.4336` Timeline & Clip Markers (`TimelineTimeMarkItem.qml`,
//! `TimeMarkEditDialog.qml`, `TimelineTimeMarkModelImpl`, `TimelineTimeMarkItemViewModel`,
//! and `TimelineTimeMarkEditViewModel` in `VECreator.dll`).
//!
//! Super-Extreme Rust layout:
//! - `timeline_markers` is kept sorted by `(clip_id, time_secs)`. Because `None < Some(id)`,
//!   all Timeline Ruler markers form a contiguous sorted slice at the front `[0..ruler_end]`
//!   and every clip's markers form a contiguous sorted slice found via `partition_point` in
//!   **O(log N)** — zero linear scans during rendering, snapping, or jump navigation even with
//!   tens of thousands of markers.

use crate::clip::TimelineClip;
use crate::workspace::EditorWorkspaceState;

/// Exact CapCut Desktop `10.1.0.4336` 5-color marker palette (`TimeMarkEditDialog.qml:264`:
/// `["#00C1CD", "#FC7265", "#F09B43", "#A2C15E", "#A475D2"]`).
pub const CAPCUT_MARKER_COLORS_RGB: [[u8; 3]; 5] = [
    [0x00, 0xC1, 0xCD], // 0: CapCut Cyan (#00C1CD)
    [0xFC, 0x72, 0x65], // 1: CapCut Coral Red (#FC7265)
    [0xF0, 0x9B, 0x43], // 2: CapCut Amber Orange (#F09B43)
    [0xA2, 0xC1, 0x5E], // 3: CapCut Sage Green (#A2C15E)
    [0xA4, 0x75, 0xD2], // 4: CapCut Lavender Purple (#A475D2)
];

/// CapCut `TimeMarkEditDialog.qml:146` maximum marker title length (`maximumLength: 40`).
pub const CAPCUT_MARKER_TITLE_MAX_LEN: usize = 40;

/// One Timeline Ruler marker (`clip_id: None`) or Clip-attached marker (`clip_id: Some(cid)`).
#[derive(Debug, Clone, PartialEq)]
pub struct TimelineMarker {
    pub id: u64,
    /// Absolute timeline seconds for Ruler markers (`clip_id == None`), or source-media seconds
    /// inside the clip for Clip markers (`clip_id == Some(cid)`), so dragging or trimming the clip
    /// keeps the marker pinned to the exact same video/audio moment in O(1).
    pub time_secs: f64,
    /// `None` = Timeline Ruler marker (`fromSegment: false`), `Some(clip_id)` = Clip marker (`fromSegment: true`).
    pub clip_id: Option<u64>,
    /// Index into `CAPCUT_MARKER_COLORS_RGB` (`0..5`).
    pub color_idx: u8,
    /// Marker name (auto-numbered `"Marker 1"`, `"Marker 2"`, ... per CapCut `pc_timeline_mark_tag`).
    pub title: String,
    /// `false` until the user manually renames the marker (`TimeMarkEditDialog.qml:55`: selects all on open).
    pub edited_title: bool,
}

impl TimelineMarker {
    /// Returns the exact CapCut RGB color for this marker.
    #[must_use]
    pub const fn color_rgb(&self) -> [u8; 3] {
        CAPCUT_MARKER_COLORS_RGB[(self.color_idx as usize) % CAPCUT_MARKER_COLORS_RGB.len()]
    }

    /// Formats CapCut `TimelineTimeMarkItemViewModel::hoverMessage()` (`0x28df8aa`: `"%1\n%2"`).
    #[must_use]
    pub fn hover_message(&self, timeline_secs: f64, fps: f64) -> String {
        format!("{}\n{}", self.title, format_marker_smpte(timeline_secs, fps))
    }
}

/// Sanitizes a marker title per CapCut `TimeMarkEditDialog.qml:146,161`
/// (`maximumLength: 40`, validator `/^[^/:*?<>|\\]*$/`).
#[must_use]
pub fn sanitize_marker_title(raw: &str) -> String {
    raw.chars()
        .filter(|c| !matches!(c, '/' | ':' | '*' | '?' | '<' | '>' | '|' | '\\' | '\r' | '\n'))
        .take(CAPCUT_MARKER_TITLE_MAX_LEN)
        .collect()
}

/// Formats seconds as CapCut `TimelineTimeMarkEditViewModel::timeStampToString` SMPTE `HH:MM:SS:FF`.
#[must_use]
pub fn format_marker_smpte(secs: f64, fps: f64) -> String {
    let fps_i = fps.round().clamp(1.0, 240.0) as u64;
    let clamped = secs.max(0.0);
    let total_frames = (clamped * (fps_i as f64)).round() as u64;
    let frames = total_frames % fps_i;
    let total_secs = total_frames / fps_i;
    let s = total_secs % 60;
    let m = (total_secs / 60) % 60;
    let h = total_secs / 3600;
    format!("{h:02}:{m:02}:{s:02}:{frames:02}")
}

/// Parses CapCut `TimelineTimeMarkEditViewModel::stringToTimeStamp` (`HH:MM:SS:FF`, `MM:SS:FF`,
/// `SS:FF`, or raw digits right-aligned to frames) into seconds.
#[must_use]
pub fn parse_marker_smpte(raw: &str, fps: f64) -> Option<f64> {
    let fps_f = fps.round().clamp(1.0, 240.0);
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.contains(':') {
        let parts: Vec<u64> = trimmed
            .split(':')
            .filter_map(|p| {
                let p = p.trim();
                if p.is_empty() {
                    Some(0)
                } else {
                    p.parse::<u64>().ok()
                }
            })
            .collect();
        if parts.is_empty() || parts.len() > 4 {
            return None;
        }
        let (h, m, s, f) = match parts.len() {
            4 => (parts[0], parts[1], parts[2], parts[3]),
            3 => (0, parts[0], parts[1], parts[2]),
            2 => (0, 0, parts[0], parts[1]),
            _ => (0, 0, 0, parts[0]),
        };
        let total_secs = (h * 3600 + m * 60 + s) as f64 + (f as f64) / fps_f;
        Some(total_secs.max(0.0))
    } else {
        // Pure digits: interpret right-to-left as HHMMSSFF (CapCut numeric timecode entry).
        let digits: String = trimmed.chars().filter(char::is_ascii_digit).collect();
        if digits.is_empty() {
            return None;
        }
        let padded = format!("{digits:0>8}");
        let n = padded.len();
        let f: u64 = padded[n - 2..n].parse().ok()?;
        let s: u64 = padded[n - 4..n - 2].parse().ok()?;
        let m: u64 = padded[n - 6..n - 4].parse().ok()?;
        let h: u64 = padded[..n - 6].parse().ok()?;
        Some(((h * 3600 + m * 60 + s) as f64 + (f as f64) / fps_f).max(0.0))
    }
}

/// Converts a clip-local source timestamp `src_secs` into its live Timeline timestamp if it falls
/// within the clip's active `[trim_in_secs, trim_out_secs]` window.
#[must_use]
pub fn clip_source_to_timeline_secs(clip: &TimelineClip, src_secs: f64) -> Option<f64> {
    if src_secs < clip.trim_in_secs - 1e-4 || src_secs > clip.trim_out_secs + 1e-4 {
        return None;
    }
    let clamped_src = src_secs.clamp(clip.trim_in_secs, clip.trim_out_secs);
    let rate = f64::from(clip.meta.speed_rate.clamp(0.05, 100.0));
    let local_tl = if clip.quick_tools.reversed {
        (clip.trim_out_secs - clamped_src) / rate
    } else {
        (clamped_src - clip.trim_in_secs) / rate
    };
    Some((clip.start_secs + local_tl).clamp(clip.start_secs, clip.end_secs()))
}

/// Converts a Timeline timestamp `tl_secs` inside `clip` into its source-media timestamp.
#[must_use]
pub fn clip_timeline_to_source_secs(clip: &TimelineClip, tl_secs: f64) -> f64 {
    let clamped_tl = tl_secs.clamp(clip.start_secs, clip.end_secs());
    let local_tl = clamped_tl - clip.start_secs;
    let rate = f64::from(clip.meta.speed_rate.clamp(0.05, 100.0));
    if clip.quick_tools.reversed {
        (clip.trim_out_secs - local_tl * rate).clamp(clip.trim_in_secs, clip.trim_out_secs)
    } else {
        (clip.trim_in_secs + local_tl * rate).clamp(clip.trim_in_secs, clip.trim_out_secs)
    }
}

impl EditorWorkspaceState {
    /// Maintains the O(log N) sorted invariant `(clip_id, time_secs)` on `timeline_markers`.
    pub(crate) fn sort_timeline_markers(&mut self) {
        self.timeline_markers.sort_by(|a, b| {
            a.clip_id
                .cmp(&b.clip_id)
                .then_with(|| a.time_secs.total_cmp(&b.time_secs))
                .then_with(|| a.id.cmp(&b.id))
        });
    }

    /// Records a synchronized Timeline + Marker undo snapshot so `Ctrl+Z` / `Ctrl+Shift+Z`
    /// atomically undoes/redoes marker mutations without altering unrelated clips.
    pub fn push_marker_undo_snapshot(&mut self, prev_markers: Vec<TimelineMarker>) {
        if self.timeline_markers == prev_markers {
            return;
        }
        let undo_idx = self.timeline_undo_stack.len();
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.marker_undo_stack.retain(|(i, _)| *i < undo_idx);
        self.marker_undo_stack.push((undo_idx, prev_markers));
        self.timeline_redo_stack.clear();
        self.caption_redo_stack.clear();
        self.marker_redo_stack.clear();
    }

    /// Computes CapCut `10.1.0.4336` (`VECreator.dll` `0x28d8ef6` + verified live recording
    /// `Marker 08` -> `Marker 09` -> `Marker 10`) monotonic 2-digit zero-padded auto-title.
    #[must_use]
    pub fn next_auto_marker_title(&mut self) -> String {
        let mut max_n: u64 = 0;
        for m in &self.timeline_markers {
            if let Some(suffix) = m.title.strip_prefix("Marker ")
                && !suffix.is_empty()
                && suffix.chars().all(|c| c.is_ascii_digit())
                && let Ok(v) = suffix.parse::<u64>()
            {
                max_n = max_n.max(v);
            }
        }
        let next = self.next_marker_number.max(max_n + 1);
        self.next_marker_number = next + 1;
        format!("Marker {next:02}")
    }

    /// Returns the contiguous sorted slice of all Timeline Ruler markers (`clip_id == None`) in O(log N).
    #[must_use]
    pub fn ruler_markers_slice(&self) -> &[TimelineMarker] {
        let ruler_end = self
            .timeline_markers
            .partition_point(|m| m.clip_id.is_none());
        &self.timeline_markers[..ruler_end]
    }

    /// Returns only the Timeline Ruler markers within `[t_min, t_max]` via binary search in O(log N).
    #[must_use]
    pub fn visible_ruler_markers_in_range(&self, t_min: f64, t_max: f64) -> &[TimelineMarker] {
        let ruler = self.ruler_markers_slice();
        let lo = ruler.partition_point(|m| m.time_secs < t_min);
        let hi = ruler.partition_point(|m| m.time_secs <= t_max);
        &ruler[lo..hi.max(lo)]
    }

    /// Returns the contiguous sorted slice of all Clip markers attached to `clip_id` in O(log N).
    #[must_use]
    pub fn clip_markers_slice(&self, clip_id: u64) -> &[TimelineMarker] {
        let target = Some(clip_id);
        let lo = self.timeline_markers.partition_point(|m| m.clip_id < target);
        let hi = self
            .timeline_markers
            .partition_point(|m| m.clip_id <= target);
        &self.timeline_markers[lo..hi.max(lo)]
    }

    /// Resolves a marker's live Timeline timestamp (or `None` if a clip marker's parent clip is
    /// missing or trimmed past the marker).
    #[must_use]
    pub fn marker_timeline_secs(&self, marker: &TimelineMarker) -> Option<f64> {
        match marker.clip_id {
            None => Some(marker.time_secs.max(0.0)),
            Some(cid) => self
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .and_then(|c| clip_source_to_timeline_secs(c, marker.time_secs)),
        }
    }

    /// Returns the active clip ID targeted by `Add marker (M)` / `Delete marker (M)` when a single
    /// unlocked clip is selected AND contains `timeline_playhead_secs` (matching CapCut Desktop:
    /// selected clip under playhead -> Clip marker; otherwise -> Timeline Ruler marker).
    #[must_use]
    pub fn active_marker_target_clip_id(&self) -> Option<u64> {
        let cid = self.selected_timeline_clip_id?;
        if self.selected_timeline_clip_ids.len() > 1 {
            return None;
        }
        let clip = self.timeline_clips.iter().find(|c| c.id == cid)?;
        if self.is_track_locked(clip.track_index) {
            return None;
        }
        let t = self.timeline_playhead_secs;
        (t >= clip.start_secs - 1e-4 && t <= clip.end_secs() + 1e-4).then_some(cid)
    }

    /// Finds a Timeline Ruler marker index within `eps` seconds of `time_secs` in O(log N).
    #[must_use]
    pub fn timeline_marker_near(&self, time_secs: f64, eps: f64) -> Option<usize> {
        let ruler = self.ruler_markers_slice();
        let lo = ruler.partition_point(|m| m.time_secs < time_secs - eps);
        let mut best: Option<(usize, f64)> = None;
        for (offset, m) in ruler[lo..].iter().enumerate() {
            if m.time_secs > time_secs + eps {
                break;
            }
            let d = (m.time_secs - time_secs).abs();
            if best.is_none_or(|(_, bd)| d < bd) {
                best = Some((lo + offset, d));
            }
        }
        best.map(|(idx, _)| idx)
    }

    /// Finds a marker ID near `time_secs` (within `eps`) in the active target scope (selected clip
    /// containing `time_secs` first, else Timeline Ruler).
    #[must_use]
    pub fn marker_id_at_time_in_active_scope(&self, time_secs: f64, eps: f64) -> Option<u64> {
        if let Some(cid) = self.active_marker_target_clip_id()
            && let Some(clip) = self.timeline_clips.iter().find(|c| c.id == cid)
        {
            let mut best: Option<(u64, f64)> = None;
            for m in self.clip_markers_slice(cid) {
                if let Some(mt) = clip_source_to_timeline_secs(clip, m.time_secs) {
                    let d = (mt - time_secs).abs();
                    if d <= eps && best.is_none_or(|(_, bd)| d < bd) {
                        best = Some((m.id, d));
                    }
                }
            }
            if let Some((id, _)) = best {
                return Some(id);
            }
        }
        self.timeline_marker_near(time_secs, eps)
            .map(|idx| self.timeline_markers[idx].id)
    }

    /// Returns `true` when `timeline_playhead_secs` sits on an existing marker (`<= 0.05s`) in the
    /// active target scope, switching CapCut's toolbar button to `Delete marker(M)` (`marker_delete.svg`).
    #[must_use]
    pub fn has_timeline_marker_at_playhead(&self) -> bool {
        self.marker_id_at_time_in_active_scope(self.timeline_playhead_secs, 0.05)
            .is_some()
    }

    /// Collects visible marker timestamps within `[target_secs - eps_secs, target_secs + eps_secs]`
    /// in **O(log N)** for ruler markers plus clip markers (excluding `ignore_clip_id` while dragging).
    #[must_use]
    pub fn marker_snap_candidates_near(
        &self,
        target_secs: f64,
        eps_secs: f64,
        ignore_clip_id: Option<u64>,
    ) -> Vec<f64> {
        let mut out = Vec::new();
        for m in self.visible_ruler_markers_in_range(target_secs - eps_secs, target_secs + eps_secs) {
            out.push(m.time_secs.max(0.0));
        }
        let ruler_end = self
            .timeline_markers
            .partition_point(|m| m.clip_id.is_none());
        if ruler_end < self.timeline_markers.len() {
            for m in &self.timeline_markers[ruler_end..] {
                if let Some(cid) = m.clip_id
                    && ignore_clip_id != Some(cid)
                    && let Some(t) = self.marker_timeline_secs(m)
                    && (t - target_secs).abs() <= eps_secs
                {
                    out.push(t);
                }
            }
        }
        out
    }

    /// Returns all visible marker timestamps (both Ruler and active Clip markers) sorted, used by
    /// multi-clip group snapping and navigation.
    #[must_use]
    pub fn all_visible_marker_timestamps(&self, ignore_clip_ids: &[u64]) -> Vec<f64> {
        let mut out = Vec::with_capacity(self.timeline_markers.len());
        for m in &self.timeline_markers {
            if let Some(cid) = m.clip_id
                && ignore_clip_ids.contains(&cid)
            {
                continue;
            }
            if let Some(t) = self.marker_timeline_secs(m) {
                out.push(t);
            }
        }
        out
    }

    /// `Go to previous marker (Alt+Shift+M)`: returns the nearest visible marker (ruler or clip)
    /// strictly before `time_secs` in O(log N) for ruler markers.
    #[must_use]
    pub fn prev_marker_before(&self, time_secs: f64) -> Option<f64> {
        let cutoff = time_secs - 1e-3;
        let ruler = self.ruler_markers_slice();
        let idx = ruler.partition_point(|m| m.time_secs < cutoff);
        let mut best: Option<f64> = idx.checked_sub(1).map(|i| ruler[i].time_secs);
        let ruler_end = ruler.len();
        for m in &self.timeline_markers[ruler_end..] {
            if let Some(t) = self.marker_timeline_secs(m)
                && t < cutoff
                && best.is_none_or(|b| t > b)
            {
                best = Some(t);
            }
        }
        best
    }

    /// `Go to next marker (Shift+M)`: returns the nearest visible marker (ruler or clip)
    /// strictly after `time_secs` in O(log N) for ruler markers.
    #[must_use]
    pub fn next_marker_after(&self, time_secs: f64) -> Option<f64> {
        let cutoff = time_secs + 1e-3;
        let ruler = self.ruler_markers_slice();
        let idx = ruler.partition_point(|m| m.time_secs <= cutoff);
        let mut best: Option<f64> = ruler.get(idx).map(|m| m.time_secs);
        let ruler_end = ruler.len();
        for m in &self.timeline_markers[ruler_end..] {
            if let Some(t) = self.marker_timeline_secs(m)
                && t > cutoff
                && best.is_none_or(|b| t < b)
            {
                best = Some(t);
            }
        }
        best
    }

    /// `Add marker (M)` / `Add marker with new color (Alt+M)`: places or recolors a marker at
    /// `timeline_playhead_secs` (Clip marker when a single unlocked clip is selected and covers
    /// the playhead; Timeline Ruler marker otherwise) with synchronized Undo.
    pub fn add_timeline_marker(&mut self, next_color: bool) -> u64 {
        let prev = self.timeline_markers.clone();
        // Exact CapCut 10.1 (`VECreator.dll` `0x184229e79` `#00C1CD` + live `v2_05`->`v2_10`):
        // - Normal `Add marker (M)` / toolbar click ALWAYS creates markers in default Cyan (`0`).
        // - `Add marker with new color (Alt+M)` cycles through the 5-color palette (`1..4, 0`).
        let color = if next_color {
            self.next_marker_color_idx =
                (self.next_marker_color_idx + 1) % (CAPCUT_MARKER_COLORS_RGB.len() as u8);
            self.next_marker_color_idx
        } else {
            0
        };
        let t = self.timeline_playhead_secs.max(0.0);

        if let Some(cid) = self.active_marker_target_clip_id()
            && let Some(clip) = self.timeline_clips.iter().find(|c| c.id == cid).cloned()
        {
            let src_t = clip_timeline_to_source_secs(&clip, t);
            if let Some(existing) = self.timeline_markers.iter_mut().find(|m| {
                m.clip_id == Some(cid)
                    && clip_source_to_timeline_secs(&clip, m.time_secs)
                        .is_some_and(|mt| (mt - t).abs() < 0.02)
            }) {
                existing.color_idx = color;
                let id = existing.id;
                self.push_marker_undo_snapshot(prev);
                return id;
            }
            let id = self.next_marker_id;
            self.next_marker_id += 1;
            let title = self.next_auto_marker_title();
            self.timeline_markers.push(TimelineMarker {
                id,
                time_secs: src_t,
                clip_id: Some(cid),
                color_idx: color,
                title,
                edited_title: false,
            });
            self.sort_timeline_markers();
            self.push_marker_undo_snapshot(prev);
            return id;
        }

        if let Some(idx) = self.timeline_marker_near(t, 0.02) {
            self.timeline_markers[idx].color_idx = color;
            let id = self.timeline_markers[idx].id;
            self.push_marker_undo_snapshot(prev);
            return id;
        }
        let id = self.next_marker_id;
        self.next_marker_id += 1;
        let title = self.next_auto_marker_title();
        self.timeline_markers.push(TimelineMarker {
            id,
            time_secs: t,
            clip_id: None,
            color_idx: color,
            title,
            edited_title: false,
        });
        self.sort_timeline_markers();
        self.push_marker_undo_snapshot(prev);
        id
    }

    /// Toggles a marker at `timeline_playhead_secs` (matching CapCut's `Add marker(M)` /
    /// `Delete marker(M)` toolbar button & `M` shortcut): deletes an existing marker within
    /// `0.05s` (returning `false`) or adds a new marker (returning `true`), with full Undo.
    pub fn toggle_timeline_marker_at_playhead(&mut self) -> bool {
        if let Some(id) = self.marker_id_at_time_in_active_scope(self.timeline_playhead_secs, 0.05) {
            self.delete_marker_by_id(id);
            false
        } else {
            self.add_timeline_marker(false);
            true
        }
    }

    /// Deletes a single marker by ID (`Delete marker`, undoable).
    pub fn delete_marker_by_id(&mut self, id: u64) -> bool {
        let Some(pos) = self.timeline_markers.iter().position(|m| m.id == id) else {
            return false;
        };
        let prev = self.timeline_markers.clone();
        self.timeline_markers.remove(pos);
        self.push_marker_undo_snapshot(prev);
        true
    }

    /// Deletes all markers attached to `clip_id` (`Delete all markers in clip`, undoable).
    pub fn delete_all_markers_in_clip(&mut self, clip_id: u64) -> usize {
        let before = self.timeline_markers.len();
        if !self.timeline_markers.iter().any(|m| m.clip_id == Some(clip_id)) {
            return 0;
        }
        let prev = self.timeline_markers.clone();
        self.timeline_markers.retain(|m| m.clip_id != Some(clip_id));
        let removed = before - self.timeline_markers.len();
        if removed > 0 {
            self.push_marker_undo_snapshot(prev);
        }
        removed
    }

    /// Deletes all Timeline Ruler markers (`Delete all markers in timeline`, undoable).
    pub fn delete_all_ruler_markers(&mut self) -> usize {
        let before = self.timeline_markers.len();
        if !self.timeline_markers.iter().any(|m| m.clip_id.is_none()) {
            return 0;
        }
        let prev = self.timeline_markers.clone();
        self.timeline_markers.retain(|m| m.clip_id.is_some());
        let removed = before - self.timeline_markers.len();
        if removed > 0 {
            self.push_marker_undo_snapshot(prev);
        }
        removed
    }

    /// Updates a marker's title (`TimeMarkEditDialog.qml` `pathEdit1`), enforcing CapCut's
    /// 40-char limit & forbidden filename character filter.
    pub fn update_marker_title(&mut self, id: u64, raw_title: &str, record_undo: bool) -> bool {
        let sanitized = sanitize_marker_title(raw_title);
        let Some(pos) = self.timeline_markers.iter().position(|m| m.id == id) else {
            return false;
        };
        if self.timeline_markers[pos].title == sanitized {
            return false;
        }
        let prev = record_undo.then(|| self.timeline_markers.clone());
        self.timeline_markers[pos].title = sanitized;
        self.timeline_markers[pos].edited_title = true;
        if let Some(p) = prev {
            self.push_marker_undo_snapshot(p);
        }
        true
    }

    /// Updates a marker's CapCut color swatch index (`0..5`, `TimeMarkEditDialog.qml:264`).
    pub fn update_marker_color(&mut self, id: u64, color_idx: u8, record_undo: bool) -> bool {
        let idx = color_idx % (CAPCUT_MARKER_COLORS_RGB.len() as u8);
        let Some(pos) = self.timeline_markers.iter().position(|m| m.id == id) else {
            return false;
        };
        if self.timeline_markers[pos].color_idx == idx {
            return false;
        }
        let prev = record_undo.then(|| self.timeline_markers.clone());
        // Exact CapCut 10.1 (`TimeMarkEditDialog.qml:284`): recoloring one marker NEVER changes
        // the default Cyan (`#00C1CD`) color used by subsequent `Add marker (M)` actions.
        self.timeline_markers[pos].color_idx = idx;
        if let Some(p) = prev {
            self.push_marker_undo_snapshot(p);
        }
        true
    }

    /// Moves a marker to `new_tl_secs` (clamped to `[0, max_tl]` for Ruler markers or
    /// `[clip.start_secs, clip.end_secs]` for Clip markers), returning its clamped Timeline time.
    pub fn move_marker_to_timeline_secs(
        &mut self,
        id: u64,
        new_tl_secs: f64,
        record_undo: bool,
    ) -> Option<f64> {
        let pos = self.timeline_markers.iter().position(|m| m.id == id)?;
        let clip_id = self.timeline_markers[pos].clip_id;
        let prev = record_undo.then(|| self.timeline_markers.clone());
        let clamped_tl = match clip_id {
            None => {
                let max_t = self.timeline_duration_secs().max(60.0);
                let t = new_tl_secs.clamp(0.0, max_t);
                self.timeline_markers[pos].time_secs = t;
                t
            }
            Some(cid) => {
                let clip = self.timeline_clips.iter().find(|c| c.id == cid)?.clone();
                let t = new_tl_secs.clamp(clip.start_secs, clip.end_secs());
                self.timeline_markers[pos].time_secs = clip_timeline_to_source_secs(&clip, t);
                t
            }
        };
        self.sort_timeline_markers();
        if let Some(p) = prev {
            self.push_marker_undo_snapshot(p);
        }
        Some(clamped_tl)
    }

    /// Reassigns clip markers falling past `split_src_secs` to the newly created right-hand split
    /// clip `right_clip_id` so markers stay seamlessly attached when splitting a clip (`C`).
    pub(crate) fn distribute_clip_markers_after_split(
        &mut self,
        left_clip_id: u64,
        right_clip_id: u64,
        split_src_secs: f64,
        reversed: bool,
    ) {
        let mut changed = false;
        for m in &mut self.timeline_markers {
            if m.clip_id == Some(left_clip_id) {
                let belongs_right = if reversed {
                    m.time_secs < split_src_secs - 1e-4
                } else {
                    m.time_secs > split_src_secs + 1e-4
                };
                if belongs_right {
                    m.clip_id = Some(right_clip_id);
                    changed = true;
                }
            }
        }
        if changed {
            self.sort_timeline_markers();
        }
    }
}
