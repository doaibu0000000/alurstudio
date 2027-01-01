//! CapCut 10.0 `SegmentTransformViewModel` (`VECreator.dll`) & `0x1835ddd30` alignment engine:
//! multi-clip aggregation, mixed-value detection, auto-keyframing, individual & full resets,
//! and exact single/multi-clip alignment & distribution math.

use capcut_core::editor::{
    SegmentAlignment, TransformChannel, TransformKeyframeGroup, VideoBlendMode, VideoBlendSettings,
    VideoEnhanceQualityLevel, VideoOpticalFlowFps, VideoReduceNoiseLevel, VideoStabilizeLevel,
    VideoTransform, TRANSFORM_POS_MAX, TRANSFORM_POS_MIN, TRANSFORM_ROTATE_MAX,
    TRANSFORM_ROTATE_MIN, TRANSFORM_SCALE_EDIT_MAX, TRANSFORM_SCALE_EDIT_MIN,
};

use crate::clip::TimelineClip;
use crate::workspace::EditorWorkspaceState;

/// CapCut 10.0 `SegmentTransformViewModel::uniformZoomState` (`Qt::CheckState`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UniformScaleCheckState {
    Unchecked,
    PartiallyChecked,
    Checked,
}

/// Aggregated numeric field across one or more selected clips (`is_mix = true` displays `"-"`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MixedScalar {
    pub value: f32,
    pub is_mix: bool,
}

/// Interactive state of one `< ◇ >` (`VEKeyFrame`) cluster at the current playhead.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KeyframeNavState {
    pub enabled: bool,
    pub at_keyframe: bool,
    pub has_prev: bool,
    pub has_next: bool,
}

/// Snapshot of CapCut 10.0 `SegmentTransformViewModel` state for rendering `Video > Basic > Transform`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransformInspectorSummary {
    pub selected_count: usize,
    pub uniform_state: UniformScaleCheckState,
    pub scale_x: MixedScalar,
    pub scale_y: MixedScalar,
    pub pos_x: MixedScalar,
    pub pos_y: MixedScalar,
    pub rotate_deg: MixedScalar,
    pub multi_select: bool,
    pub can_distribute: bool,
    pub kf_all: KeyframeNavState,
    pub kf_scale_x: KeyframeNavState,
    pub kf_scale_y: KeyframeNavState,
    pub kf_position: KeyframeNavState,
    pub kf_rotate: KeyframeNavState,
}

/// Which scale control was edited in `SegmentTransformView.qml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransformScaleAxis {
    /// First slider (`Scale` when uniform is Checked, `Scale width` when Unchecked/PartiallyChecked).
    ScaleOrWidth,
    /// Second slider (`Scale height`, visible whenever `uniform_state != Checked`).
    Height,
}

/// Sets a single Transform channel on `clip`, automatically upserting a keyframe at `timeline_secs`
/// whenever that channel already has keyframes (matching CapCut's auto-keyframing rule).
pub fn write_clip_transform_channel(
    clip: &mut TimelineClip,
    channel: TransformChannel,
    value: f32,
    timeline_secs: f64,
) {
    let local_t = clip.local_offset_secs(timeline_secs);
    if !clip.transform_keyframes.channel(channel).is_empty() {
        clip.transform_keyframes.upsert(channel, local_t, value);
    } else {
        match channel {
            TransformChannel::ScaleX => clip.transform.scale_x = value,
            TransformChannel::ScaleY => clip.transform.scale_y = value,
            TransformChannel::PosX => clip.transform.pos_x = value,
            TransformChannel::PosY => clip.transform.pos_y = value,
            TransformChannel::RotateDeg => clip.transform.rotate_deg = value,
            TransformChannel::Opacity => clip.blend.opacity = value.clamp(0.0, 100.0),
        }
    }
}

/// Computes a clip's axis-aligned bounding box width & height in canvas pixels after applying
/// fitted aspect ratio, `(scale_x, scale_y)`, and `rotate_deg`.
#[must_use]
pub fn clip_canvas_aabb(
    canvas_w: f32,
    canvas_h: f32,
    src_w: f32,
    src_h: f32,
    tf: &VideoTransform,
) -> (f32, f32, f32) {
    let cw = canvas_w.max(1.0);
    let ch = canvas_h.max(1.0);
    let sw = src_w.max(1.0);
    let sh = src_h.max(1.0);
    let fit_scale = (cw / sw).min(ch / sh);
    let fit_w = sw * fit_scale;
    let fit_h = sh * fit_scale;
    let (sx_pct, sy_pct) = tf.effective_scales();
    let bw = fit_w * (sx_pct / 100.0).max(0.0);
    let bh = fit_h * (sy_pct / 100.0).max(0.0);
    let rad = tf.rotate_deg.to_radians();
    let c = rad.cos().abs();
    let s = rad.sin().abs();
    let aabb_w = bw * c + bh * s;
    let aabb_h = bw * s + bh * c;
    (aabb_w, aabb_h, fit_scale)
}

impl EditorWorkspaceState {
    /// Returns all currently selected Timeline clip IDs on unlocked tracks.
    #[must_use]
    pub fn selected_unlocked_clip_ids(&self) -> Vec<u64> {
        self.selected_timeline_clip_ids_effective()
            .into_iter()
            .filter(|id| {
                self.timeline_clips
                    .iter()
                    .find(|c| c.id == *id)
                    .is_some_and(|c| !self.is_track_locked(c.track_index))
            })
            .collect()
    }

    fn keyframe_nav_for_clip(&self, clip: &TimelineClip, group: TransformKeyframeGroup) -> KeyframeNavState {
        let t = self.timeline_playhead_secs;
        let inside = t >= clip.start_secs - 1e-4 && t <= clip.end_secs() + 1e-4;
        let local_t = clip.local_offset_secs(t);
        KeyframeNavState {
            enabled: inside,
            at_keyframe: inside && clip.transform_keyframes.has_keyframe_at(group, local_t),
            has_prev: clip.transform_keyframes.prev_keyframe_before(group, local_t).is_some(),
            has_next: clip.transform_keyframes.next_keyframe_after(group, local_t).is_some(),
        }
    }

    /// Computes the live CapCut 10.0 `SegmentTransformViewModel` state at `timeline_playhead_secs`
    /// across all currently selected clips (supporting single-select, multi-select mixed states,
    /// and keyframe navigation).
    #[must_use]
    pub fn transform_inspector_summary(&self) -> Option<TransformInspectorSummary> {
        let sel_ids = self.selected_timeline_clip_ids_effective();
        let clips: Vec<&TimelineClip> = sel_ids
            .iter()
            .filter_map(|id| self.timeline_clips.iter().find(|c| c.id == *id))
            .collect();
        let first = *clips.first()?;
        let t = self.timeline_playhead_secs;

        let mut any_uniform_true = false;
        let mut any_uniform_false = false;
        let eval_first = first.effective_transform_at(t);
        let (first_sx, first_sy) = eval_first.effective_scales();
        let mut sx_mix = false;
        let mut sy_mix = false;
        let mut px_mix = false;
        let mut py_mix = false;
        let mut rot_mix = false;

        for clip in &clips {
            if clip.transform.uniform_scale {
                any_uniform_true = true;
            } else {
                any_uniform_false = true;
            }
            let ev = clip.effective_transform_at(t);
            let (sx, sy) = ev.effective_scales();
            if (sx - first_sx).abs() > 1e-2 {
                sx_mix = true;
            }
            if (sy - first_sy).abs() > 1e-2 {
                sy_mix = true;
            }
            if (ev.pos_x - eval_first.pos_x).abs() > 0.5 {
                px_mix = true;
            }
            if (ev.pos_y - eval_first.pos_y).abs() > 0.5 {
                py_mix = true;
            }
            if (ev.rotate_deg - eval_first.rotate_deg).abs() > 1e-2 {
                rot_mix = true;
            }
        }

        let uniform_state = match (any_uniform_true, any_uniform_false) {
            (true, false) => UniformScaleCheckState::Checked,
            (false, true) => UniformScaleCheckState::Unchecked,
            _ => UniformScaleCheckState::PartiallyChecked,
        };

        let multi_select = clips.len() > 1;
        let primary = self.selected_timeline_clip().unwrap_or(first);
        let unlocked = !self.is_track_locked(primary.track_index);
        let kf_scale_x_group = if uniform_state == UniformScaleCheckState::Checked {
            TransformKeyframeGroup::ScaleUniform
        } else {
            TransformKeyframeGroup::ScaleX
        };
        let mut kf_all = self.keyframe_nav_for_clip(primary, TransformKeyframeGroup::All);
        let mut kf_scale_x = self.keyframe_nav_for_clip(primary, kf_scale_x_group);
        let mut kf_scale_y = self.keyframe_nav_for_clip(primary, TransformKeyframeGroup::ScaleY);
        let mut kf_position = self.keyframe_nav_for_clip(primary, TransformKeyframeGroup::Position);
        let mut kf_rotate = self.keyframe_nav_for_clip(primary, TransformKeyframeGroup::Rotate);
        if !unlocked || multi_select {
            // In CapCut 10.0 (`SegmentTransformView.qml`), single-clip keyframe widgets disable when
            // locked or multi-selected (`keyFrameEnabled: !isMultiSelect`).
            for kf in [&mut kf_all, &mut kf_scale_x, &mut kf_scale_y, &mut kf_position, &mut kf_rotate] {
                kf.enabled = false;
            }
        }

        Some(TransformInspectorSummary {
            selected_count: clips.len(),
            uniform_state,
            scale_x: MixedScalar {
                value: first_sx,
                is_mix: sx_mix,
            },
            scale_y: MixedScalar {
                value: first_sy,
                is_mix: sy_mix,
            },
            pos_x: MixedScalar {
                value: eval_first.pos_x,
                is_mix: px_mix,
            },
            pos_y: MixedScalar {
                value: eval_first.pos_y,
                is_mix: py_mix,
            },
            rotate_deg: MixedScalar {
                value: eval_first.rotate_deg,
                is_mix: rot_mix,
            },
            multi_select,
            can_distribute: clips.len() >= 3,
            kf_all,
            kf_scale_x,
            kf_scale_y,
            kf_position,
            kf_rotate,
        })
    }

    /// Pushes an Undo snapshot if `record_undo` is true.
    pub fn record_timeline_undo_snapshot(&mut self, snapshot: Vec<TimelineClip>) {
        if self.timeline_clips != snapshot {
            self.timeline_undo_stack.push(snapshot);
            self.timeline_redo_stack.clear();
        }
    }

    /// Updates `Scale` / `Scale width` / `Scale height` across all selected unlocked clips
    /// (with auto-keyframing when keyframes exist on that channel).
    pub fn apply_transform_scale(
        &mut self,
        axis: TransformScaleAxis,
        value: f32,
        record_undo: bool,
    ) -> bool {
        let targets = self.selected_unlocked_clip_ids();
        if targets.is_empty() {
            return false;
        }
        let clamped = value.clamp(TRANSFORM_SCALE_EDIT_MIN, TRANSFORM_SCALE_EDIT_MAX);
        let prev = record_undo.then(|| self.timeline_clips.clone());
        let t = self.timeline_playhead_secs;

        for c in &mut self.timeline_clips {
            if !targets.contains(&c.id) {
                continue;
            }
            match axis {
                TransformScaleAxis::ScaleOrWidth => {
                    write_clip_transform_channel(c, TransformChannel::ScaleX, clamped, t);
                    if c.transform.uniform_scale {
                        write_clip_transform_channel(c, TransformChannel::ScaleY, clamped, t);
                    }
                }
                TransformScaleAxis::Height => {
                    write_clip_transform_channel(c, TransformChannel::ScaleY, clamped, t);
                }
            }
        }
        if let Some(snap) = prev {
            self.record_timeline_undo_snapshot(snap);
        }
        true
    }

    /// Toggles `Uniform scale` (`SegmentTransformViewModel::clickUniformZoomState` `0x1839ee010`)
    /// across all selected unlocked clips, recording an Undo snapshot.
    pub fn set_transform_uniform_scale(&mut self, enabled: bool) -> bool {
        let targets = self.selected_unlocked_clip_ids();
        if targets.is_empty() {
            return false;
        }
        let prev = self.timeline_clips.clone();
        let t = self.timeline_playhead_secs;
        for c in &mut self.timeline_clips {
            if !targets.contains(&c.id) {
                continue;
            }
            c.transform.uniform_scale = enabled;
            if enabled {
                let sx = c.effective_transform_at(t).scale_x;
                write_clip_transform_channel(c, TransformChannel::ScaleY, sx, t);
                c.transform.scale_y = c.transform.scale_x;
            }
        }
        self.record_timeline_undo_snapshot(prev);
        true
    }

    /// Updates Position X (`is_x == true`) or Position Y (`is_x == false`) across all selected unlocked clips.
    pub fn apply_transform_position(&mut self, is_x: bool, value: f32, record_undo: bool) -> bool {
        let targets = self.selected_unlocked_clip_ids();
        if targets.is_empty() {
            return false;
        }
        let clamped = value.clamp(TRANSFORM_POS_MIN, TRANSFORM_POS_MAX);
        let prev = record_undo.then(|| self.timeline_clips.clone());
        let t = self.timeline_playhead_secs;
        let ch = if is_x {
            TransformChannel::PosX
        } else {
            TransformChannel::PosY
        };
        for c in &mut self.timeline_clips {
            if targets.contains(&c.id) {
                write_clip_transform_channel(c, ch, clamped, t);
            }
        }
        if let Some(snap) = prev {
            self.record_timeline_undo_snapshot(snap);
        }
        true
    }

    /// Updates `Rotate` (`setRotateValue` `0x1839f1aa0`) across all selected unlocked clips.
    pub fn apply_transform_rotate(&mut self, degrees: f32, record_undo: bool) -> bool {
        let targets = self.selected_unlocked_clip_ids();
        if targets.is_empty() {
            return false;
        }
        let clamped = degrees.clamp(TRANSFORM_ROTATE_MIN, TRANSFORM_ROTATE_MAX);
        let prev = record_undo.then(|| self.timeline_clips.clone());
        let t = self.timeline_playhead_secs;
        for c in &mut self.timeline_clips {
            if targets.contains(&c.id) {
                write_clip_transform_channel(c, TransformChannel::RotateDeg, clamped, t);
            }
        }
        if let Some(snap) = prev {
            self.record_timeline_undo_snapshot(snap);
        }
        true
    }

    /// CapCut `SegmentTransformViewModel::clickReset` (`0x1839edfa0`): resets all Transform fields
    /// to default identity (`100%`, uniform ON, `0`, `0`, `0.00°`) and clears Transform keyframes.
    pub fn reset_transform_all(&mut self) -> bool {
        let targets = self.selected_unlocked_clip_ids();
        if targets.is_empty() {
            return false;
        }
        let prev = self.timeline_clips.clone();
        for c in &mut self.timeline_clips {
            if targets.contains(&c.id) {
                c.transform.reset();
                c.transform_keyframes.clear_all();
            }
        }
        let changed = self.timeline_clips != prev;
        if changed {
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// Double-click `"Scale"` / `"Scale width"` / `"Scale height"` label (`resetCommonSliderInfo`).
    pub fn reset_transform_scale(&mut self, axis: TransformScaleAxis) -> bool {
        self.apply_transform_scale(axis, 100.0, true)
    }

    /// Double-click `"Position"` label (`SegmentTransformViewModel::resetPosition` `0x1839f0c80`).
    pub fn reset_transform_position(&mut self) -> bool {
        let targets = self.selected_unlocked_clip_ids();
        if targets.is_empty() {
            return false;
        }
        let prev = self.timeline_clips.clone();
        let t = self.timeline_playhead_secs;
        for c in &mut self.timeline_clips {
            if targets.contains(&c.id) {
                write_clip_transform_channel(c, TransformChannel::PosX, 0.0, t);
                write_clip_transform_channel(c, TransformChannel::PosY, 0.0, t);
            }
        }
        let changed = self.timeline_clips != prev;
        if changed {
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// Double-click `"Rotate"` label (`SegmentTransformViewModel::resetRotate` `0x1839f0cd0`).
    pub fn reset_transform_rotate(&mut self) -> bool {
        self.apply_transform_rotate(0.0, true)
    }

    /// Exact CapCut 10.0 `SegmentTransformViewModel::acceptSegmentAlignment` (`VECreator.dll`
    /// `0x1839edb80` -> `0x1835ddd30`):
    /// - Single clip (`count == 1`): aligns scaled+rotated clip bounding box flush to composition canvas
    ///   edges (`[-canvas_w/2, +canvas_w/2] x [-canvas_h/2, +canvas_h/2]`, Y-up!).
    /// - Multi-clip (`count >= 2`): aligns selected unlocked clips to their group bounding box.
    /// - Distribute H/V (`count >= 3`): sorts clips along the axis and equalizes edge-to-edge gaps.
    pub fn apply_segment_alignment(&mut self, align: SegmentAlignment) -> bool {
        let targets = self.selected_unlocked_clip_ids();
        if targets.is_empty() {
            return false;
        }
        if align.is_distribution() && targets.len() < 3 {
            return false;
        }
        let (canvas_w, canvas_h) = self
            .timeline_canvas_dimensions()
            .map_or((1920.0_f32, 1080.0_f32), |(w, h)| (w as f32, h as f32));
        let t = self.timeline_playhead_secs;

        struct ClipGeom {
            id: u64,
            cx: f64,
            cy: f64,
            aabb_w: f64,
            aabb_h: f64,
            fit_scale: f64,
        }

        let mut geoms: Vec<ClipGeom> = Vec::with_capacity(targets.len());
        let mut min_left = f64::MAX;
        let mut max_right = f64::MIN;
        let mut min_bottom = f64::MAX;
        let mut max_top = f64::MIN;
        let mut sum_w = 0.0_f64;
        let mut sum_h = 0.0_f64;

        for &cid in &targets {
            let Some(clip) = self.timeline_clips.iter().find(|c| c.id == cid) else {
                continue;
            };
            let (src_w, src_h) = self
                .media_by_id(clip.media_id)
                .filter(|a| a.width > 0 && a.height > 0)
                .map_or((canvas_w, canvas_h), |a| (a.width as f32, a.height as f32));
            let tf = clip.effective_transform_at(t);
            let (aabb_w_f, aabb_h_f, fit_scale_f) = if clip.is_sticker_clip() {
                // Exact CapCut `10.2.0.4372` Sticker canvas sizing & half-extent coordinates
                // (`draft_content.json`: `pos_x = transform.x * canvas_w`, `cx = pos_x * 0.5`).
                let max_side = (canvas_w.min(canvas_h) * 0.42).max(1.0);
                let aspect = src_w.max(1.0) / src_h.max(1.0);
                let (base_w, base_h) = if aspect >= 1.0 {
                    (max_side, (max_side / aspect).max(1.0))
                } else {
                    ((max_side * aspect).max(1.0), max_side)
                };
                let (sx, sy) = tf.effective_scales();
                let w = base_w * (sx / 100.0);
                let h = base_h * (sy / 100.0);
                let rad = tf.rotate_deg.to_radians();
                let c = rad.cos().abs();
                let s = rad.sin().abs();
                (w * c + h * s, w * s + h * c, 0.5_f32)
            } else {
                clip_canvas_aabb(canvas_w, canvas_h, src_w, src_h, &tf)
            };
            let fit_scale = f64::from(fit_scale_f).max(1e-6);
            let cx = f64::from(tf.pos_x) * fit_scale;
            let cy = f64::from(tf.pos_y) * fit_scale;
            let aabb_w = f64::from(aabb_w_f);
            let aabb_h = f64::from(aabb_h_f);
            sum_w += aabb_w;
            sum_h += aabb_h;
            min_left = min_left.min(cx - 0.5 * aabb_w);
            max_right = max_right.max(cx + 0.5 * aabb_w);
            min_bottom = min_bottom.min(cy - 0.5 * aabb_h);
            max_top = max_top.max(cy + 0.5 * aabb_h);
            geoms.push(ClipGeom {
                id: cid,
                cx,
                cy,
                aabb_w,
                aabb_h,
                fit_scale,
            });
        }
        if geoms.is_empty() {
            return false;
        }
        // Single-clip alignment uses exact composition canvas bounds (`0x1835de75a`: [-1.0, +1.0]).
        if geoms.len() == 1 {
            min_left = -0.5 * f64::from(canvas_w);
            max_right = 0.5 * f64::from(canvas_w);
            min_bottom = -0.5 * f64::from(canvas_h);
            max_top = 0.5 * f64::from(canvas_h);
        }

        let gap_x = if geoms.len() >= 3 {
            ((max_right - min_left) - sum_w) / ((geoms.len() - 1) as f64)
        } else {
            0.0
        };
        let gap_y = if geoms.len() >= 3 {
            ((max_top - min_bottom) - sum_h) / ((geoms.len() - 1) as f64)
        } else {
            0.0
        };

        match align {
            SegmentAlignment::DistributeHorizontally => {
                geoms.sort_by(|a, b| a.cx.total_cmp(&b.cx).then(a.id.cmp(&b.id)));
            }
            SegmentAlignment::DistributeVertically => {
                geoms.sort_by(|a, b| a.cy.total_cmp(&b.cy).then(a.id.cmp(&b.id)));
            }
            _ => {}
        }

        let prev = self.timeline_clips.clone();
        let mut cursor_x = min_left;
        let mut cursor_y = min_bottom;

        for g in &geoms {
            let (new_cx, new_cy) = match align {
                SegmentAlignment::Left => (Some(min_left + 0.5 * g.aabb_w), None),
                SegmentAlignment::HorizontalCenter => (Some(0.5 * (min_left + max_right)), None),
                SegmentAlignment::Right => (Some(max_right - 0.5 * g.aabb_w), None),
                SegmentAlignment::Top => (None, Some(max_top - 0.5 * g.aabb_h)),
                SegmentAlignment::VerticalCenter => (None, Some(0.5 * (min_bottom + max_top))),
                SegmentAlignment::Bottom => (None, Some(min_bottom + 0.5 * g.aabb_h)),
                SegmentAlignment::DistributeHorizontally => {
                    let target = cursor_x + 0.5 * g.aabb_w;
                    cursor_x += g.aabb_w + gap_x;
                    (Some(target), None)
                }
                SegmentAlignment::DistributeVertically => {
                    let target = cursor_y + 0.5 * g.aabb_h;
                    cursor_y += g.aabb_h + gap_y;
                    (None, Some(target))
                }
            };
            if let Some(clip) = self.timeline_clips.iter_mut().find(|c| c.id == g.id) {
                if let Some(cx) = new_cx {
                    let pos_x = ((cx / g.fit_scale) as f32).clamp(TRANSFORM_POS_MIN, TRANSFORM_POS_MAX);
                    write_clip_transform_channel(clip, TransformChannel::PosX, pos_x, t);
                }
                if let Some(cy) = new_cy {
                    let pos_y = ((cy / g.fit_scale) as f32).clamp(TRANSFORM_POS_MIN, TRANSFORM_POS_MAX);
                    write_clip_transform_channel(clip, TransformChannel::PosY, pos_y, t);
                }
            }
        }

        let changed = self.timeline_clips != prev;
        if changed {
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// Toggles keyframe(s) for `group` on the selected unlocked primary clip at `timeline_playhead_secs`.
    /// Returns `Some(true)` if added, `Some(false)` if deleted, or `None` if unavailable/out-of-range.
    pub fn toggle_transform_keyframe(&mut self, group: TransformKeyframeGroup) -> Option<bool> {
        let sel_id = self.selected_timeline_clip_id?;
        let idx = self.timeline_clips.iter().position(|c| c.id == sel_id)?;
        let clip = &self.timeline_clips[idx];
        if self.is_track_locked(clip.track_index) {
            return None;
        }
        let t = self.timeline_playhead_secs;
        if t < clip.start_secs - 1e-4 || t > clip.end_secs() + 1e-4 {
            return None;
        }
        let prev = self.timeline_clips.clone();
        let local_t = clip.local_offset_secs(t);
        let added = if group == TransformKeyframeGroup::Opacity {
            let base_opacity = clip.blend.opacity;
            self.timeline_clips[idx]
                .transform_keyframes
                .toggle_opacity(base_opacity, local_t)
        } else {
            let base = clip.transform;
            self.timeline_clips[idx]
                .transform_keyframes
                .toggle_group(group, base, local_t)
        };
        self.record_timeline_undo_snapshot(prev);
        Some(added)
    }

    /// Moves `timeline_playhead_secs` to the previous (`next == false`) or next (`next == true`)
    /// keyframe for `group` on the primary selected clip.
    pub fn jump_to_transform_keyframe(
        &mut self,
        group: TransformKeyframeGroup,
        next: bool,
    ) -> Option<f64> {
        let clip = self.selected_timeline_clip()?;
        let local_t = clip.local_offset_secs(self.timeline_playhead_secs);
        let target_offset = if next {
            clip.transform_keyframes.next_keyframe_after(group, local_t)?
        } else {
            clip.transform_keyframes.prev_keyframe_before(group, local_t)?
        };
        let target_timeline = (clip.start_secs + target_offset).max(0.0);
        self.timeline_playhead_secs = target_timeline;
        self.is_playing = false;
        Some(target_timeline)
    }
}

/// Snapshot of CapCut 10.0 `VideoBlendGroupView` state for rendering `Video > Basic > Blend`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlendInspectorSummary {
    pub selected_count: usize,
    pub enabled_state: UniformScaleCheckState,
    pub mode: VideoBlendMode,
    pub mode_is_mix: bool,
    pub opacity: MixedScalar,
    pub kf_opacity: KeyframeNavState,
}

impl EditorWorkspaceState {
    /// Computes CapCut 10.0 `Video > Basic > Blend` state across selected timeline clips.
    #[must_use]
    pub fn blend_inspector_summary(&self) -> Option<BlendInspectorSummary> {
        let sel_ids = self.selected_timeline_clip_ids_effective();
        let clips: Vec<&TimelineClip> = sel_ids
            .iter()
            .filter_map(|id| self.timeline_clips.iter().find(|c| c.id == *id))
            .collect();
        let first = *clips.first()?;
        let t = self.timeline_playhead_secs;

        let mut any_enabled = false;
        let mut any_disabled = false;
        let eval_first = first.effective_blend_at(t);
        let mut mode_is_mix = false;
        let mut opacity_mix = false;

        for clip in &clips {
            if clip.blend.enabled {
                any_enabled = true;
            } else {
                any_disabled = true;
            }
            let ev = clip.effective_blend_at(t);
            if ev.mode != eval_first.mode {
                mode_is_mix = true;
            }
            if (ev.opacity - eval_first.opacity).abs() > 0.5 {
                opacity_mix = true;
            }
        }

        let enabled_state = match (any_enabled, any_disabled) {
            (true, false) => UniformScaleCheckState::Checked,
            (false, true) => UniformScaleCheckState::Unchecked,
            _ => UniformScaleCheckState::PartiallyChecked,
        };

        let multi_select = clips.len() > 1;
        let primary = self.selected_timeline_clip().unwrap_or(first);
        let unlocked = !self.is_track_locked(primary.track_index);
        let mut kf_opacity = self.keyframe_nav_for_clip(primary, TransformKeyframeGroup::Opacity);
        if multi_select || !unlocked || enabled_state != UniformScaleCheckState::Checked {
            kf_opacity.enabled = false;
        }

        Some(BlendInspectorSummary {
            selected_count: clips.len(),
            enabled_state,
            mode: eval_first.mode,
            mode_is_mix,
            opacity: MixedScalar {
                value: eval_first.opacity,
                is_mix: opacity_mix,
            },
            kf_opacity,
        })
    }

    /// Toggles `Blend` section enabled checkbox (`[✓] Blend`) across selected unlocked clips.
    pub fn set_blend_enabled(&mut self, enabled: bool) -> bool {
        let prev = self.timeline_clips.clone();
        let sel_ids = self.selected_timeline_clip_ids_effective();
        for id in sel_ids {
            if let Some(pos) = self.timeline_clips.iter().position(|c| c.id == id) {
                let track = self.timeline_clips[pos].track_index;
                if !self.is_track_locked(track) {
                    self.timeline_clips[pos].blend.enabled = enabled;
                }
            }
        }
        let changed = self.timeline_clips != prev;
        if changed {
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// Sets `Blend > Mode` across selected unlocked clips.
    pub fn set_blend_mode(&mut self, mode: VideoBlendMode) -> bool {
        let prev = self.timeline_clips.clone();
        let sel_ids = self.selected_timeline_clip_ids_effective();
        for id in sel_ids {
            if let Some(pos) = self.timeline_clips.iter().position(|c| c.id == id) {
                let track = self.timeline_clips[pos].track_index;
                if !self.is_track_locked(track) {
                    self.timeline_clips[pos].blend.mode = mode;
                }
            }
        }
        let changed = self.timeline_clips != prev;
        if changed {
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// Sets `Blend > Opacity` (`0.0..=100.0`) across selected unlocked clips (auto-keyframing if `KFTypeAlpha` is active).
    pub fn set_blend_opacity(&mut self, opacity: f32, record_undo: bool) -> bool {
        let clamped = opacity.clamp(0.0, 100.0).round();
        let prev = self.timeline_clips.clone();
        let sel_ids = self.selected_timeline_clip_ids_effective();
        let t = self.timeline_playhead_secs;
        for id in sel_ids {
            if let Some(pos) = self.timeline_clips.iter().position(|c| c.id == id) {
                let track = self.timeline_clips[pos].track_index;
                if !self.is_track_locked(track) {
                    write_clip_transform_channel(
                        &mut self.timeline_clips[pos],
                        TransformChannel::Opacity,
                        clamped,
                        t,
                    );
                }
            }
        }
        let changed = self.timeline_clips != prev;
        if changed && record_undo {
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// Resets `Blend` (`enabled = true`, `mode = Default`, `opacity = 100%`, clears `Opacity` keyframes)
    /// across selected unlocked clips (`VideoBlendGroupView.qml` `resetBlendGroup()`).
    pub fn reset_blend(&mut self) -> bool {
        let prev = self.timeline_clips.clone();
        let sel_ids = self.selected_timeline_clip_ids_effective();
        for id in sel_ids {
            if let Some(pos) = self.timeline_clips.iter().position(|c| c.id == id) {
                let track = self.timeline_clips[pos].track_index;
                if !self.is_track_locked(track) {
                    self.timeline_clips[pos].blend = VideoBlendSettings::default();
                    self.timeline_clips[pos].transform_keyframes.opacity.clear();
                }
            }
        }
        let changed = self.timeline_clips != prev;
        if changed {
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }
}

/// Snapshot of CapCut 10.0 `Video > Basic > Stabilize` state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StabilizeInspectorSummary {
    pub enabled_state: UniformScaleCheckState,
    pub level: VideoStabilizeLevel,
    pub level_is_mix: bool,
}

impl EditorWorkspaceState {
    /// Computes CapCut 10.0 `Video > Basic > Stabilize` state across selected timeline clips.
    #[must_use]
    pub fn stabilize_inspector_summary(&self) -> Option<StabilizeInspectorSummary> {
        let sel_ids = self.selected_timeline_clip_ids_effective();
        let clips: Vec<&TimelineClip> = sel_ids
            .iter()
            .filter_map(|id| self.timeline_clips.iter().find(|c| c.id == *id))
            .collect();
        let first = *clips.first()?;
        let mut any_on = false;
        let mut any_off = false;
        let first_level = first.quick_tools.stabilize_level;
        let mut level_is_mix = false;
        for clip in &clips {
            if clip.quick_tools.stabilize {
                any_on = true;
            } else {
                any_off = true;
            }
            if clip.quick_tools.stabilize_level != first_level {
                level_is_mix = true;
            }
        }
        let enabled_state = match (any_on, any_off) {
            (true, false) => UniformScaleCheckState::Checked,
            (false, true) => UniformScaleCheckState::Unchecked,
            _ => UniformScaleCheckState::PartiallyChecked,
        };
        Some(StabilizeInspectorSummary {
            enabled_state,
            level: first_level,
            level_is_mix,
        })
    }

    /// Toggles `Stabilize` checkbox across selected unlocked clips.
    pub fn set_stabilize_enabled(&mut self, enabled: bool) -> bool {
        let prev = self.timeline_clips.clone();
        let sel_ids = self.selected_timeline_clip_ids_effective();
        for id in sel_ids {
            if let Some(pos) = self.timeline_clips.iter().position(|c| c.id == id) {
                let track = self.timeline_clips[pos].track_index;
                if !self.is_track_locked(track) {
                    self.timeline_clips[pos].quick_tools.stabilize = enabled;
                }
            }
        }
        let changed = self.timeline_clips != prev;
        if changed {
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// Sets `Stabilize > Level` across selected unlocked clips.
    pub fn set_stabilize_level(&mut self, level: VideoStabilizeLevel) -> bool {
        let prev = self.timeline_clips.clone();
        let sel_ids = self.selected_timeline_clip_ids_effective();
        for id in sel_ids {
            if let Some(pos) = self.timeline_clips.iter().position(|c| c.id == id) {
                let track = self.timeline_clips[pos].track_index;
                if !self.is_track_locked(track) {
                    self.timeline_clips[pos].quick_tools.stabilize_level = level;
                }
            }
        }
        let changed = self.timeline_clips != prev;
        if changed {
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// Computes CapCut `10.1.0.4336` `AdjustSettingHandleViewModel` (`smartColorData`) state across
    /// selected timeline clips: `(enable_state, intensity, intensity_is_mix)`.
    #[must_use]
    pub fn auto_adjust_inspector_summary(&self) -> Option<(UniformScaleCheckState, u8, bool)> {
        let sel_ids = self.selected_timeline_clip_ids_effective();
        let clips: Vec<&TimelineClip> = sel_ids
            .iter()
            .filter_map(|id| self.timeline_clips.iter().find(|c| c.id == *id))
            .collect();
        let first = *clips.first()?;
        let mut any_on = false;
        let mut any_off = false;
        let first_int = first.quick_tools.auto_adjust_intensity;
        let mut int_is_mix = false;
        for clip in &clips {
            if clip.quick_tools.auto_adjust {
                any_on = true;
            } else {
                any_off = true;
            }
            if clip.quick_tools.auto_adjust_intensity != first_int {
                int_is_mix = true;
            }
        }
        let enabled_state = match (any_on, any_off) {
            (true, false) => UniformScaleCheckState::Checked,
            (false, true) => UniformScaleCheckState::Unchecked,
            _ => UniformScaleCheckState::PartiallyChecked,
        };
        Some((enabled_state, first_int, int_is_mix))
    }

    /// Toggles CapCut `10.1.0.4336` `Auto adjust` across selected unlocked timeline clips in one
    /// atomic undo step: turns all selected unlocked clips ON when any is OFF (including mixed
    /// multi-select), or turns all OFF when every selected unlocked clip is already ON.
    pub fn toggle_auto_adjust_group(&mut self) -> Option<bool> {
        let sel_ids = self.selected_timeline_clip_ids_effective();
        let targets: Vec<usize> = sel_ids
            .iter()
            .filter_map(|id| {
                let pos = self.timeline_clips.iter().position(|c| c.id == *id)?;
                (!self.is_track_locked(self.timeline_clips[pos].track_index)).then_some(pos)
            })
            .collect();
        if targets.is_empty() {
            return None;
        }
        let all_on = targets
            .iter()
            .all(|&pos| self.timeline_clips[pos].quick_tools.auto_adjust);
        let next = !all_on;
        if self.set_auto_adjust_enabled(next) {
            Some(next)
        } else {
            None
        }
    }

    /// Sets `Auto adjust` enabled state across selected unlocked clips with atomic Undo.
    pub fn set_auto_adjust_enabled(&mut self, enabled: bool) -> bool {
        let prev = self.timeline_clips.clone();
        let sel_ids = self.selected_timeline_clip_ids_effective();
        for id in sel_ids {
            if let Some(pos) = self.timeline_clips.iter().position(|c| c.id == id) {
                let track = self.timeline_clips[pos].track_index;
                if !self.is_track_locked(track) {
                    self.timeline_clips[pos].quick_tools.auto_adjust = enabled;
                }
            }
        }
        let changed = self.timeline_clips != prev;
        if changed {
            if !enabled
                && !self
                    .timeline_clips
                    .iter()
                    .any(|c| self.is_global_auto_adjust_eligible(c) && c.quick_tools.auto_adjust)
            {
                self.global_edits[0] = false;
            }
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// Sets `Auto adjust > Intensity` (`0..=100`) across selected unlocked clips.
    pub fn set_auto_adjust_intensity(&mut self, intensity: u8, record_undo: bool) -> bool {
        let clamped = intensity.min(100);
        let prev = record_undo.then(|| self.timeline_clips.clone());
        let sel_ids = self.selected_timeline_clip_ids_effective();
        let mut changed = false;
        for id in sel_ids {
            if let Some(pos) = self.timeline_clips.iter().position(|c| c.id == id) {
                let track = self.timeline_clips[pos].track_index;
                if !self.is_track_locked(track)
                    && self.timeline_clips[pos].quick_tools.auto_adjust_intensity != clamped
                {
                    self.timeline_clips[pos].quick_tools.auto_adjust_intensity = clamped;
                    changed = true;
                }
            }
        }
        if changed && let Some(prev_clips) = prev {
            self.record_timeline_undo_snapshot(prev_clips);
        }
        changed
    }

    fn is_global_auto_adjust_eligible(&self, clip: &TimelineClip) -> bool {
        self.effective_clip_kind(clip) != Some(capcut_core::editor::MediaAssetKind::Audio)
            && !self.is_track_locked(clip.track_index)
    }

    /// Computes CapCut `10.2.0.4372` `FunctionAssistantAutoAdjustViewModel` state across all
    /// unlocked visual clips (Video & Photo) on the active timeline.
    #[must_use]
    pub fn global_auto_adjust_summary(&self) -> crate::auto_adjust::GlobalAutoAdjustSummary {
        let mut visual_clip_count = 0usize;
        let mut enabled_clip_count = 0usize;
        let mut first_enabled_intensity: Option<u8> = None;
        let mut intensity_is_mix = false;

        for clip in &self.timeline_clips {
            if !self.is_global_auto_adjust_eligible(clip) {
                continue;
            }
            visual_clip_count += 1;
            if clip.quick_tools.auto_adjust {
                enabled_clip_count += 1;
                let intensity = clip.quick_tools.auto_adjust_intensity.min(100);
                match first_enabled_intensity {
                    None => first_enabled_intensity = Some(intensity),
                    Some(first) if first != intensity => intensity_is_mix = true,
                    Some(_) => {}
                }
            }
        }

        let is_disabled = visual_clip_count == 0;
        let all_enabled = visual_clip_count > 0 && enabled_clip_count == visual_clip_count;
        let is_mix = enabled_clip_count > 0 && enabled_clip_count < visual_clip_count;
        let is_modified = self.global_edits[0] && is_mix;
        let is_checked = all_enabled || is_modified;
        let intensity = if intensity_is_mix {
            crate::auto_adjust::GLOBAL_AUTO_ADJUST_DEFAULT_INTENSITY
        } else {
            first_enabled_intensity
                .unwrap_or(crate::auto_adjust::GLOBAL_AUTO_ADJUST_DEFAULT_INTENSITY)
        };

        crate::auto_adjust::GlobalAutoAdjustSummary {
            visual_clip_count,
            enabled_clip_count,
            is_disabled,
            is_checked,
            is_mix,
            is_modified,
            intensity,
            intensity_is_mix,
        }
    }

    /// CapCut `10.2.0.4372` `FunctionAssistantAutoAdjustViewModel::clickApplyToAll` /
    /// `setSmartColorEnable(true)` (`VECreator.dll @ 0x183e90020`, `0x183e91de0`):
    /// enables `Auto adjust` on every unlocked visual clip on the active timeline in one atomic
    /// undo step, seeding newly enabled clips with the current uniform intensity or `50`.
    pub fn apply_global_auto_adjust(&mut self) -> bool {
        let summary = self.global_auto_adjust_summary();
        if summary.is_disabled {
            return false;
        }
        let seed_intensity = if summary.enabled_clip_count > 0 && !summary.intensity_is_mix {
            summary.intensity
        } else {
            crate::auto_adjust::GLOBAL_AUTO_ADJUST_DEFAULT_INTENSITY
        };

        let prev = self.timeline_clips.clone();
        for idx in 0..self.timeline_clips.len() {
            if !self.is_global_auto_adjust_eligible(&self.timeline_clips[idx]) {
                continue;
            }
            if !self.timeline_clips[idx].quick_tools.auto_adjust {
                self.timeline_clips[idx].quick_tools.auto_adjust = true;
                self.timeline_clips[idx].quick_tools.auto_adjust_intensity = seed_intensity;
            }
        }
        self.global_edits[0] = true;
        let changed = self.timeline_clips != prev;
        if changed {
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// CapCut `10.2.0.4372` `FunctionAssistantAutoAdjustViewModel::setSmartColorEnable(false)`:
    /// removes `Auto adjust` from all unlocked visual clips on the active timeline in one atomic
    /// undo step (invoked after confirming `"Remove color adjustments?"`).
    pub fn remove_global_auto_adjust(&mut self) -> bool {
        let prev = self.timeline_clips.clone();
        for idx in 0..self.timeline_clips.len() {
            if !self.is_global_auto_adjust_eligible(&self.timeline_clips[idx]) {
                continue;
            }
            self.timeline_clips[idx].quick_tools.auto_adjust = false;
        }
        self.global_edits[0] = false;
        let changed = self.timeline_clips != prev;
        if changed {
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// CapCut `10.2.0.4372` `FunctionAssistantAutoAdjustViewModel::onValueChanged`
    /// (`VECreator.dll @ 0x183e93c90`): updates `auto_adjust_intensity` (`0..=100`) across all
    /// unlocked visual clips, ensuring unapplied clips are enabled (clearing `modified`).
    pub fn set_global_auto_adjust_intensity(&mut self, intensity: u8, record_undo: bool) -> bool {
        let clamped = intensity.min(100);
        let prev = record_undo.then(|| self.timeline_clips.clone());
        let mut any_eligible = false;
        let mut changed = false;
        for idx in 0..self.timeline_clips.len() {
            if !self.is_global_auto_adjust_eligible(&self.timeline_clips[idx]) {
                continue;
            }
            any_eligible = true;
            let qt = &mut self.timeline_clips[idx].quick_tools;
            if !qt.auto_adjust || qt.auto_adjust_intensity != clamped {
                qt.auto_adjust = true;
                qt.auto_adjust_intensity = clamped;
                changed = true;
            }
        }
        if any_eligible {
            self.global_edits[0] = true;
        }
        if changed && let Some(prev_clips) = prev {
            self.record_timeline_undo_snapshot(prev_clips);
        }
        changed
    }

    /// CapCut `10.2.0.4372` `FunctionAssistantAutoAdjustViewModel::resetCommonSliderInfo`
    /// (`VECreator.dll @ 0x183e947a0`): double-clicking the global slider resets intensity to `50`.
    pub fn reset_global_auto_adjust_intensity(&mut self) -> bool {
        self.set_global_auto_adjust_intensity(
            crate::auto_adjust::GLOBAL_AUTO_ADJUST_DEFAULT_INTENSITY,
            true,
        )
    }

    /// Computes CapCut `10.2.0.4372` `AdjustSettingHandleViewModel` (`colorMatchData`) state
    /// across selected timeline clips: `(enable_state, intensity, intensity_is_mix)`.
    #[must_use]
    pub fn color_match_inspector_summary(&self) -> Option<(UniformScaleCheckState, u8, bool)> {
        let sel_ids = self.selected_timeline_clip_ids_effective();
        let clips: Vec<&TimelineClip> = sel_ids
            .iter()
            .filter_map(|id| self.timeline_clips.iter().find(|c| c.id == *id))
            .collect();
        let first = *clips.first()?;
        let mut any_on = false;
        let mut any_off = false;
        let first_int = first.quick_tools.color_match_intensity.min(100);
        let mut int_is_mix = false;
        for clip in &clips {
            if clip.quick_tools.color_match {
                any_on = true;
            } else {
                any_off = true;
            }
            if clip.quick_tools.color_match_intensity.min(100) != first_int {
                int_is_mix = true;
            }
        }
        let enabled_state = match (any_on, any_off) {
            (true, false) => UniformScaleCheckState::Checked,
            (false, true) => UniformScaleCheckState::Unchecked,
            _ => UniformScaleCheckState::PartiallyChecked,
        };
        Some((enabled_state, first_int, int_is_mix))
    }

    /// Sets per-clip `Color match` enabled state across selected unlocked clips with atomic Undo.
    pub fn set_color_match_enabled(&mut self, enabled: bool) -> bool {
        let prev = self.timeline_clips.clone();
        let sel_ids = self.selected_timeline_clip_ids_effective();
        for id in sel_ids {
            if let Some(pos) = self.timeline_clips.iter().position(|c| c.id == id) {
                let track = self.timeline_clips[pos].track_index;
                if !self.is_track_locked(track) {
                    self.timeline_clips[pos].quick_tools.color_match = enabled;
                }
            }
        }
        let changed = self.timeline_clips != prev;
        if changed {
            if !enabled
                && !self
                    .timeline_clips
                    .iter()
                    .any(|c| self.is_global_auto_adjust_eligible(c) && c.quick_tools.color_match)
            {
                self.global_edits[1] = false;
            }
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// Sets per-clip `Color match > Intensity` (`0..=100`) across selected unlocked clips.
    pub fn set_color_match_intensity(&mut self, intensity: u8, record_undo: bool) -> bool {
        let clamped = intensity.min(100);
        let prev = record_undo.then(|| self.timeline_clips.clone());
        let sel_ids = self.selected_timeline_clip_ids_effective();
        let mut changed = false;
        for id in sel_ids {
            if let Some(pos) = self.timeline_clips.iter().position(|c| c.id == id) {
                let track = self.timeline_clips[pos].track_index;
                if !self.is_track_locked(track)
                    && self.timeline_clips[pos].quick_tools.color_match_intensity != clamped
                {
                    self.timeline_clips[pos].quick_tools.color_match_intensity = clamped;
                    changed = true;
                }
            }
        }
        if changed && let Some(prev_clips) = prev {
            self.record_timeline_undo_snapshot(prev_clips);
        }
        changed
    }

    /// Computes CapCut `10.2.0.4372` `FunctionAssistantColorCorrectionViewModel` state across all
    /// unlocked visual clips (Video & Photo) on the active timeline.
    #[must_use]
    pub fn global_color_match_summary(&self) -> crate::color_match::GlobalColorMatchSummary {
        let mut visual_clip_count = 0usize;
        let mut enabled_clip_count = 0usize;
        let mut first_enabled_intensity: Option<u8> = None;
        let mut intensity_is_mix = false;

        for clip in &self.timeline_clips {
            if !self.is_global_auto_adjust_eligible(clip) {
                continue;
            }
            visual_clip_count += 1;
            if clip.quick_tools.color_match {
                enabled_clip_count += 1;
                let intensity = clip.quick_tools.color_match_intensity.min(100);
                match first_enabled_intensity {
                    None => first_enabled_intensity = Some(intensity),
                    Some(first) if first != intensity => intensity_is_mix = true,
                    Some(_) => {}
                }
            }
        }

        let is_disabled = visual_clip_count == 0;
        let all_enabled = visual_clip_count > 0 && enabled_clip_count == visual_clip_count;
        let has_partial = enabled_clip_count > 0 && enabled_clip_count < visual_clip_count;
        let is_modified = self.global_edits[1] && has_partial;
        let is_checked = all_enabled || is_modified;
        // `FunctionAssistantColorCorrectionPanel.qml:19`: `isMix: viewModel.checked && viewModel.mix`
        let is_mix = is_checked && has_partial;
        let intensity = if intensity_is_mix {
            crate::color_match::GLOBAL_COLOR_MATCH_DEFAULT_INTENSITY
        } else {
            first_enabled_intensity
                .unwrap_or(crate::color_match::GLOBAL_COLOR_MATCH_DEFAULT_INTENSITY)
        };

        crate::color_match::GlobalColorMatchSummary {
            visual_clip_count,
            enabled_clip_count,
            is_disabled,
            is_checked,
            is_mix,
            is_modified,
            intensity,
            intensity_is_mix,
            has_reference: self.color_match_reference_path.is_some(),
        }
    }

    /// CapCut `10.2.0.4372` `FunctionAssistantColorCorrectionViewModel::clickApplyToAll` /
    /// target-confirm callback (`VECreator.dll @ 0x183e9a250`, `0x183e9c6e0`):
    /// enables `Color match` on every unlocked visual clip in one atomic undo step, seeding newly
    /// enabled clips with the current uniform intensity or `50`, and updates the reference image
    /// path when `reference_path` is `Some(...)`.
    pub fn apply_global_color_match(&mut self, reference_path: Option<String>) -> bool {
        let summary = self.global_color_match_summary();
        if summary.is_disabled {
            return false;
        }
        let seed_intensity = if summary.enabled_clip_count > 0 && !summary.intensity_is_mix {
            summary.intensity
        } else {
            crate::color_match::GLOBAL_COLOR_MATCH_DEFAULT_INTENSITY
        };

        let ref_changed = if let Some(path) = reference_path {
            let changed = self.color_match_reference_path.as_deref() != Some(path.as_str());
            self.color_match_reference_path = Some(path);
            changed
        } else {
            false
        };

        let prev = self.timeline_clips.clone();
        for idx in 0..self.timeline_clips.len() {
            if !self.is_global_auto_adjust_eligible(&self.timeline_clips[idx]) {
                continue;
            }
            if !self.timeline_clips[idx].quick_tools.color_match {
                self.timeline_clips[idx].quick_tools.color_match = true;
                self.timeline_clips[idx].quick_tools.color_match_intensity = seed_intensity;
            }
        }
        self.global_edits[1] = true;
        let clips_changed = self.timeline_clips != prev;
        if clips_changed {
            self.record_timeline_undo_snapshot(prev);
        }
        clips_changed || ref_changed
    }

    /// CapCut `10.2.0.4372` `FunctionAssistantColorCorrectionViewModel` remove callback:
    /// disables `Color match` across all unlocked visual clips in one atomic undo step
    /// (invoked after confirming `"Remove color adjustments?"`).
    pub fn remove_global_color_match(&mut self) -> bool {
        let prev = self.timeline_clips.clone();
        for idx in 0..self.timeline_clips.len() {
            if !self.is_global_auto_adjust_eligible(&self.timeline_clips[idx]) {
                continue;
            }
            self.timeline_clips[idx].quick_tools.color_match = false;
        }
        self.global_edits[1] = false;
        let changed = self.timeline_clips != prev;
        if changed {
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// CapCut `10.2.0.4372` `FunctionAssistantColorCorrectionViewModel::onValueChanged`:
    /// updates `color_match_intensity` (`0..=100`) across all unlocked visual clips, ensuring
    /// unapplied clips are enabled (clearing `modified`).
    pub fn set_global_color_match_intensity(&mut self, intensity: u8, record_undo: bool) -> bool {
        let clamped = intensity.min(100);
        let prev = record_undo.then(|| self.timeline_clips.clone());
        let mut any_eligible = false;
        let mut changed = false;
        for idx in 0..self.timeline_clips.len() {
            if !self.is_global_auto_adjust_eligible(&self.timeline_clips[idx]) {
                continue;
            }
            any_eligible = true;
            let qt = &mut self.timeline_clips[idx].quick_tools;
            if !qt.color_match || qt.color_match_intensity != clamped {
                qt.color_match = true;
                qt.color_match_intensity = clamped;
                changed = true;
            }
        }
        if any_eligible {
            self.global_edits[1] = true;
        }
        if changed && let Some(prev_clips) = prev {
            self.record_timeline_undo_snapshot(prev_clips);
        }
        changed
    }

    /// CapCut `10.2.0.4372` `FunctionAssistantColorCorrectionViewModel::resetCommonSliderInfo`:
    /// double-clicking the global color match slider resets intensity to `50`.
    pub fn reset_global_color_match_intensity(&mut self) -> bool {
        self.set_global_color_match_intensity(
            crate::color_match::GLOBAL_COLOR_MATCH_DEFAULT_INTENSITY,
            true,
        )
    }

    /// Computes CapCut 10.0 `Video > Basic > Enhance quality` state across selected timeline clips.
    #[must_use]
    pub fn enhance_quality_inspector_summary(&self) -> Option<(UniformScaleCheckState, VideoEnhanceQualityLevel, bool)> {
        let sel_ids = self.selected_timeline_clip_ids_effective();
        let clips: Vec<&TimelineClip> = sel_ids
            .iter()
            .filter_map(|id| self.timeline_clips.iter().find(|c| c.id == *id))
            .collect();
        let first = *clips.first()?;
        let mut any_on = false;
        let mut any_off = false;
        let first_level = first.quick_tools.enhance_quality_level;
        let mut level_is_mix = false;
        for clip in &clips {
            if clip.quick_tools.enhance_quality {
                any_on = true;
            } else {
                any_off = true;
            }
            if clip.quick_tools.enhance_quality_level != first_level {
                level_is_mix = true;
            }
        }
        let enabled_state = match (any_on, any_off) {
            (true, false) => UniformScaleCheckState::Checked,
            (false, true) => UniformScaleCheckState::Unchecked,
            _ => UniformScaleCheckState::PartiallyChecked,
        };
        Some((enabled_state, first_level, level_is_mix))
    }

    /// Toggles `Enhance quality` checkbox across selected unlocked clips.
    pub fn set_enhance_quality_enabled(&mut self, enabled: bool) -> bool {
        let prev = self.timeline_clips.clone();
        let sel_ids = self.selected_timeline_clip_ids_effective();
        for id in sel_ids {
            if let Some(pos) = self.timeline_clips.iter().position(|c| c.id == id) {
                let track = self.timeline_clips[pos].track_index;
                if !self.is_track_locked(track) {
                    self.timeline_clips[pos].quick_tools.enhance_quality = enabled;
                }
            }
        }
        let changed = self.timeline_clips != prev;
        if changed {
            if !enabled {
                self.sync_global_quality_flag_after_manual_disable();
            }
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// Sets `Enhance quality > Level` across selected unlocked clips.
    pub fn set_enhance_quality_level(&mut self, level: VideoEnhanceQualityLevel) -> bool {
        let prev = self.timeline_clips.clone();
        let sel_ids = self.selected_timeline_clip_ids_effective();
        for id in sel_ids {
            if let Some(pos) = self.timeline_clips.iter().position(|c| c.id == id) {
                let track = self.timeline_clips[pos].track_index;
                if !self.is_track_locked(track) {
                    self.timeline_clips[pos].quick_tools.enhance_quality_level = level;
                }
            }
        }
        let changed = self.timeline_clips != prev;
        if changed {
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// Toggles CapCut `10.1.0.4336` `MainTimeLineToolBarPopupViewModel::clickImageQuality`
    /// (`VECreator.dll @ 0x182b90d30`) across selected unlocked timeline clips in one atomic
    /// undo step, returning `(enhance_quality_changed_to, stabilize_changed_to)`:
    /// - Enables `Enhance quality` if not all selected unlocked clips have it enabled.
    /// - Enables `Stabilize` on non-photo clips if not all selected unlocked non-photo clips have it enabled.
    /// - If every applicable feature in `Enhance visuals` was already enabled, disables both.
    pub fn toggle_enhance_visuals_group(&mut self) -> (Option<bool>, Option<bool>) {
        let sel_ids = self.selected_timeline_clip_ids_effective();
        let targets: Vec<(usize, bool)> = sel_ids
            .iter()
            .filter_map(|id| {
                let pos = self.timeline_clips.iter().position(|c| c.id == *id)?;
                let track = self.timeline_clips[pos].track_index;
                if self.is_track_locked(track) {
                    return None;
                }
                let is_photo = self.effective_clip_kind(&self.timeline_clips[pos])
                    == Some(capcut_core::editor::MediaAssetKind::Photo);
                Some((pos, is_photo))
            })
            .collect();
        if targets.is_empty() {
            return (None, None);
        }

        let enh_all_on = targets
            .iter()
            .all(|&(pos, _)| self.timeline_clips[pos].quick_tools.enhance_quality);
        let has_stabilizable = targets.iter().any(|&(_, is_photo)| !is_photo);
        let stab_all_on = has_stabilizable
            && targets
                .iter()
                .filter(|&&(_, is_photo)| !is_photo)
                .all(|&(pos, _)| self.timeline_clips[pos].quick_tools.stabilize);

        let prev = self.timeline_clips.clone();
        let mut enh_next: Option<bool> = None;
        let mut stab_next: Option<bool> = None;
        let mut did_enable_any = false;

        if !enh_all_on {
            for &(pos, _) in &targets {
                self.timeline_clips[pos].quick_tools.enhance_quality = true;
            }
            enh_next = Some(true);
            did_enable_any = true;
        }
        if has_stabilizable && !stab_all_on {
            for &(pos, is_photo) in &targets {
                if !is_photo {
                    self.timeline_clips[pos].quick_tools.stabilize = true;
                }
            }
            stab_next = Some(true);
            did_enable_any = true;
        }
        if !did_enable_any {
            for &(pos, is_photo) in &targets {
                self.timeline_clips[pos].quick_tools.enhance_quality = false;
                if !is_photo {
                    self.timeline_clips[pos].quick_tools.stabilize = false;
                }
            }
            enh_next = Some(false);
            if has_stabilizable {
                stab_next = Some(false);
            }
        }

        if self.timeline_clips != prev {
            if enh_next == Some(false) {
                self.sync_global_quality_flag_after_manual_disable();
            }
            self.record_timeline_undo_snapshot(prev);
        }
        (enh_next, stab_next)
    }

    /// Computes CapCut 10.0 `Video > Remove BG > Auto removal` checkbox state across selected clips.
    #[must_use]
    pub fn auto_removal_inspector_summary(&self) -> Option<UniformScaleCheckState> {
        let sel_ids = self.selected_timeline_clip_ids_effective();
        let clips: Vec<&TimelineClip> = sel_ids
            .iter()
            .filter_map(|id| self.timeline_clips.iter().find(|c| c.id == *id))
            .collect();
        if clips.is_empty() {
            return None;
        }
        let mut any_on = false;
        let mut any_off = false;
        for clip in &clips {
            if clip.quick_tools.auto_removal {
                any_on = true;
            } else {
                any_off = true;
            }
        }
        Some(match (any_on, any_off) {
            (true, false) => UniformScaleCheckState::Checked,
            (false, true) => UniformScaleCheckState::Unchecked,
            _ => UniformScaleCheckState::PartiallyChecked,
        })
    }

    /// Toggles `Video > Remove BG > Auto removal` across selected unlocked clips with full undo support.
    pub fn set_auto_removal_enabled(&mut self, enabled: bool) -> bool {
        let prev = self.timeline_clips.clone();
        let sel_ids = self.selected_timeline_clip_ids_effective();
        for id in sel_ids {
            if let Some(pos) = self.timeline_clips.iter().position(|c| c.id == id) {
                let track = self.timeline_clips[pos].track_index;
                if !self.is_track_locked(track) {
                    self.timeline_clips[pos].quick_tools.auto_removal = enabled;
                    if enabled {
                        self.timeline_clips[pos].meta.basic_fx.custom_removal_enabled = false;
                    }
                }
            }
        }
        if enabled {
            self.custom_removal_enabled = false;
        }
        let changed = self.timeline_clips != prev;
        if changed {
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// Computes CapCut `10.1.0.4336` `Video > Remove BG > Custom removal` checkbox state across selected clips.
    #[must_use]
    pub fn custom_removal_inspector_summary(&self) -> Option<UniformScaleCheckState> {
        let sel_ids = self.selected_timeline_clip_ids_effective();
        let clips: Vec<&TimelineClip> = sel_ids
            .iter()
            .filter_map(|id| self.timeline_clips.iter().find(|c| c.id == *id))
            .collect();
        if clips.is_empty() {
            return None;
        }
        let mut any_on = false;
        let mut any_off = false;
        for clip in &clips {
            if clip.meta.basic_fx.custom_removal_enabled {
                any_on = true;
            } else {
                any_off = true;
            }
        }
        Some(match (any_on, any_off) {
            (true, false) => UniformScaleCheckState::Checked,
            (false, true) => UniformScaleCheckState::Unchecked,
            _ => UniformScaleCheckState::PartiallyChecked,
        })
    }

    /// Toggles `Video > Remove BG > Custom removal` across selected unlocked clips with full undo support.
    pub fn set_custom_removal_enabled(&mut self, enabled: bool) -> bool {
        let prev = self.timeline_clips.clone();
        let sel_ids = self.selected_timeline_clip_ids_effective();
        for id in sel_ids {
            if let Some(pos) = self.timeline_clips.iter().position(|c| c.id == id) {
                let track = self.timeline_clips[pos].track_index;
                if !self.is_track_locked(track) {
                    self.timeline_clips[pos].meta.basic_fx.custom_removal_enabled = enabled;
                    if enabled {
                        self.timeline_clips[pos].quick_tools.auto_removal = false;
                    }
                }
            }
        }
        self.custom_removal_enabled = enabled;
        if enabled {
            self.custom_removal_expanded = true;
        }
        let changed = self.timeline_clips != prev;
        if changed {
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// Resets `Video > Remove BG > Custom removal` strokes, applied state, tool, and size
    /// across selected unlocked clips with atomic Undo support (matching CapCut `resetCustomMatting`).
    pub fn reset_custom_removal(&mut self) -> bool {
        let prev = self.timeline_clips.clone();
        let sel_ids = self.selected_timeline_clip_ids_effective();
        for id in sel_ids {
            if let Some(pos) = self.timeline_clips.iter().position(|c| c.id == id) {
                let track = self.timeline_clips[pos].track_index;
                if !self.is_track_locked(track) {
                    let fx = &mut self.timeline_clips[pos].meta.basic_fx;
                    fx.custom_removal_strokes.clear();
                    fx.custom_removal_applied = false;
                    fx.custom_removal_tool = 0;
                    fx.custom_removal_size = crate::custom_removal::CUSTOM_REMOVAL_SIZE_DEFAULT;
                    fx.custom_removal_anchor_secs = 0.0;
                }
            }
        }
        self.custom_removal_tool = 0;
        self.custom_removal_size = crate::custom_removal::CUSTOM_REMOVAL_SIZE_DEFAULT;
        let changed = self.timeline_clips != prev;
        if changed {
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// Snapshots the active `Video > Remove BG > Stroke` parameters for cache-key and matting use.
    #[must_use]
    pub fn current_remove_bg_stroke_style(&self) -> crate::auto_removal::AutoRemovalStrokeStyle {
        crate::auto_removal::AutoRemovalStrokeStyle {
            enabled: self.remove_bg_stroke_enabled,
            preset_idx: self.remove_bg_stroke_idx,
            size: self.remove_bg_stroke_size,
            spacing: self.remove_bg_stroke_spacing,
            texture: self.remove_bg_stroke_texture,
        }
    }

    /// Computes CapCut 10.0 `Video > Basic > Reduce image noise` state across selected timeline clips.
    #[must_use]
    pub fn reduce_image_noise_inspector_summary(
        &self,
    ) -> Option<(UniformScaleCheckState, VideoReduceNoiseLevel, bool)> {
        let sel_ids = self.selected_timeline_clip_ids_effective();
        let clips: Vec<&TimelineClip> = sel_ids
            .iter()
            .filter_map(|id| self.timeline_clips.iter().find(|c| c.id == *id))
            .collect();
        let first = *clips.first()?;
        let mut any_on = false;
        let mut any_off = false;
        let first_level = first.quick_tools.reduce_image_noise_level;
        let mut level_is_mix = false;
        for clip in &clips {
            if clip.quick_tools.reduce_image_noise {
                any_on = true;
            } else {
                any_off = true;
            }
            if clip.quick_tools.reduce_image_noise_level != first_level {
                level_is_mix = true;
            }
        }
        let enabled_state = match (any_on, any_off) {
            (true, false) => UniformScaleCheckState::Checked,
            (false, true) => UniformScaleCheckState::Unchecked,
            _ => UniformScaleCheckState::PartiallyChecked,
        };
        Some((enabled_state, first_level, level_is_mix))
    }

    /// Toggles `Reduce image noise` checkbox across selected unlocked clips.
    pub fn set_reduce_image_noise_enabled(&mut self, enabled: bool) -> bool {
        let prev = self.timeline_clips.clone();
        let sel_ids = self.selected_timeline_clip_ids_effective();
        for id in sel_ids {
            if let Some(pos) = self.timeline_clips.iter().position(|c| c.id == id) {
                let track = self.timeline_clips[pos].track_index;
                if !self.is_track_locked(track) {
                    self.timeline_clips[pos].quick_tools.reduce_image_noise = enabled;
                }
            }
        }
        let changed = self.timeline_clips != prev;
        if changed {
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// Sets `Reduce image noise > Level` across selected unlocked clips.
    pub fn set_reduce_image_noise_level(&mut self, level: VideoReduceNoiseLevel) -> bool {
        let prev = self.timeline_clips.clone();
        let sel_ids = self.selected_timeline_clip_ids_effective();
        for id in sel_ids {
            if let Some(pos) = self.timeline_clips.iter().position(|c| c.id == id) {
                let track = self.timeline_clips[pos].track_index;
                if !self.is_track_locked(track) {
                    self.timeline_clips[pos].quick_tools.reduce_image_noise_level = level;
                }
            }
        }
        let changed = self.timeline_clips != prev;
        if changed {
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// Computes CapCut 10.0 `Video > Basic > Optical flow` state across selected timeline clips.
    #[must_use]
    pub fn optical_flow_inspector_summary(
        &self,
    ) -> Option<(UniformScaleCheckState, VideoOpticalFlowFps, bool)> {
        let sel_ids = self.selected_timeline_clip_ids_effective();
        let clips: Vec<&TimelineClip> = sel_ids
            .iter()
            .filter_map(|id| self.timeline_clips.iter().find(|c| c.id == *id))
            .collect();
        let first = *clips.first()?;
        let mut any_on = false;
        let mut any_off = false;
        let first_fps = first.quick_tools.optical_flow_fps;
        let mut fps_is_mix = false;
        for clip in &clips {
            if clip.quick_tools.optical_flow {
                any_on = true;
            } else {
                any_off = true;
            }
            if clip.quick_tools.optical_flow_fps != first_fps {
                fps_is_mix = true;
            }
        }
        let enabled_state = match (any_on, any_off) {
            (true, false) => UniformScaleCheckState::Checked,
            (false, true) => UniformScaleCheckState::Unchecked,
            _ => UniformScaleCheckState::PartiallyChecked,
        };
        Some((enabled_state, first_fps, fps_is_mix))
    }

    /// Toggles `Optical flow` checkbox across selected unlocked clips.
    pub fn set_optical_flow_enabled(&mut self, enabled: bool) -> bool {
        let prev = self.timeline_clips.clone();
        let sel_ids = self.selected_timeline_clip_ids_effective();
        for id in sel_ids {
            if let Some(pos) = self.timeline_clips.iter().position(|c| c.id == id) {
                let track = self.timeline_clips[pos].track_index;
                if !self.is_track_locked(track) {
                    self.timeline_clips[pos].quick_tools.optical_flow = enabled;
                }
            }
        }
        let changed = self.timeline_clips != prev;
        if changed {
            if !enabled {
                self.sync_global_quality_flag_after_manual_disable();
            }
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// Sets `Optical flow > Frame rate` across selected unlocked clips.
    pub fn set_optical_flow_fps(&mut self, fps: VideoOpticalFlowFps) -> bool {
        let prev = self.timeline_clips.clone();
        let sel_ids = self.selected_timeline_clip_ids_effective();
        for id in sel_ids {
            if let Some(pos) = self.timeline_clips.iter().position(|c| c.id == id) {
                let track = self.timeline_clips[pos].track_index;
                if !self.is_track_locked(track) {
                    self.timeline_clips[pos].quick_tools.optical_flow_fps = fps;
                }
            }
        }
        let changed = self.timeline_clips != prev;
        if changed {
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// Applies the primary selected clip's `Optical flow` settings to all unlocked video clips.
    pub fn apply_optical_flow_to_all(&mut self) -> bool {
        let Some(primary) = self.selected_timeline_clip() else {
            return false;
        };
        let on = primary.quick_tools.optical_flow;
        let fps = primary.quick_tools.optical_flow_fps;
        let prev = self.timeline_clips.clone();
        for idx in 0..self.timeline_clips.len() {
            let track = self.timeline_clips[idx].track_index;
            if !self.is_track_locked(track) && !crate::track::is_audio_track_index(track) {
                self.timeline_clips[idx].quick_tools.optical_flow = on;
                self.timeline_clips[idx].quick_tools.optical_flow_fps = fps;
            }
        }
        let changed = self.timeline_clips != prev;
        if changed {
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }
}
