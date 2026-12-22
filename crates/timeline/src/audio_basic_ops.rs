//! CapCut 10.0 `Audio > Basic` inspector domain operations (`SoundEditSettingSubView.qml`):
//! per-clip `Basic` group toggle, `Volume` (`-60..+20 dB`) with `KFTypeVolume` keyframes,
//! `Fade in` / `Fade out` (`0..min(10s, clip_dur)`), `Normalize loudness` sync, and atomic Undo/Redo.

use capcut_core::editor::ScalarKeyframe;

use crate::clip::{AUDIO_FADE_MAX_SECS, VOLUME_DB_MAX, VOLUME_DB_MIN};
use crate::workspace::EditorWorkspaceState;

const AUDIO_KF_EPS: f64 = 0.04;

/// Keyframe status for a clip's `Audio > Basic > Volume` (`QmlKeyframe.KFTypeVolume`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AudioVolumeKfStatus {
    pub has_any: bool,
    pub at_playhead: bool,
    pub has_prev: bool,
    pub has_next: bool,
}

/// Read-only snapshot of the selected clip's `Audio > Basic` parameters at the active playhead.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioBasicInspectorSnapshot {
    pub has_clip: bool,
    pub basic_enabled: bool,
    pub volume_db: f32,
    pub fade_in_secs: f32,
    pub fade_out_secs: f32,
    pub max_fade_secs: f32,
    pub kf: AudioVolumeKfStatus,
    pub normalize_loudness: bool,
}

impl Default for AudioBasicInspectorSnapshot {
    fn default() -> Self {
        Self {
            has_clip: false,
            basic_enabled: true,
            volume_db: 0.0,
            fade_in_secs: 0.0,
            fade_out_secs: 0.0,
            max_fade_secs: AUDIO_FADE_MAX_SECS,
            kf: AudioVolumeKfStatus::default(),
            normalize_loudness: false,
        }
    }
}

fn round_tenth(v: f32) -> f32 {
    let r = (v * 10.0).round() / 10.0;
    if r.abs() < 0.05 { 0.0 } else { r }
}

fn upsert_volume_kf(kfs: &mut Vec<ScalarKeyframe>, local_secs: f64, val: f32) {
    if let Some(existing) = kfs
        .iter_mut()
        .find(|k| (k.offset_secs - local_secs).abs() <= AUDIO_KF_EPS)
    {
        existing.value = val;
    } else {
        kfs.push(ScalarKeyframe {
            offset_secs: local_secs,
            value: val,
        });
        kfs.sort_by(|a, b| a.offset_secs.total_cmp(&b.offset_secs));
    }
}

fn compute_volume_kf_status(kfs: &[ScalarKeyframe], local_secs: f64) -> AudioVolumeKfStatus {
    if kfs.is_empty() {
        return AudioVolumeKfStatus::default();
    }
    let at_playhead = kfs.iter().any(|k| (k.offset_secs - local_secs).abs() <= AUDIO_KF_EPS);
    let has_prev = kfs.iter().any(|k| k.offset_secs < local_secs - AUDIO_KF_EPS);
    let has_next = kfs.iter().any(|k| k.offset_secs > local_secs + AUDIO_KF_EPS);
    AudioVolumeKfStatus {
        has_any: true,
        at_playhead,
        has_prev,
        has_next,
    }
}

impl EditorWorkspaceState {
    /// Returns the selected clip's `Audio > Basic` snapshot sampled at `timeline_playhead_secs`.
    #[must_use]
    pub fn selected_clip_audio_basic_snapshot(&self) -> AudioBasicInspectorSnapshot {
        let Some(clip) = self.selected_timeline_clip() else {
            return AudioBasicInspectorSnapshot::default();
        };
        let local = clip.local_offset_secs(self.timeline_playhead_secs);
        let ab = &clip.meta.audio_basic;
        let max_fade = clip.max_fade_duration_secs();
        let volume_db = crate::video_basic_ops::sample_scalar_channel(
            &ab.volume_keyframes,
            local,
            clip.volume_db,
        )
        .clamp(VOLUME_DB_MIN, VOLUME_DB_MAX);
        AudioBasicInspectorSnapshot {
            has_clip: true,
            basic_enabled: ab.basic_enabled,
            volume_db: round_tenth(volume_db),
            fade_in_secs: round_tenth(ab.fade_in_secs.clamp(0.0, max_fade)),
            fade_out_secs: round_tenth(ab.fade_out_secs.clamp(0.0, max_fade)),
            max_fade_secs: max_fade,
            kf: compute_volume_kf_status(&ab.volume_keyframes, local),
            normalize_loudness: clip.quick_tools.normalize_loudness,
        }
    }

    /// Toggles the `Audio > Basic` group checkbox (`SoundEditSettingSubView.qml:234-237`).
    pub fn set_selected_clip_audio_basic_enabled(&mut self, enabled: bool) -> bool {
        let Some(cid) = self.selected_timeline_clip().map(|c| c.id) else {
            return false;
        };
        let Some(idx) = self.timeline_clips.iter().position(|c| c.id == cid) else {
            return false;
        };
        if self.timeline_clips[idx].meta.audio_basic.basic_enabled == enabled {
            return false;
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        self.timeline_clips[idx].meta.audio_basic.basic_enabled = enabled;
        true
    }

    /// Sets the selected clip's `Volume` in dB (`-60.0..=+20.0`, `0.1 dB` precision),
    /// auto-upserting a Volume keyframe at playhead whenever `volume_keyframes` is active.
    pub fn set_selected_clip_volume_db(&mut self, volume_db: f32, record_undo: bool) -> bool {
        let Some(cid) = self.selected_timeline_clip().map(|c| c.id) else {
            return false;
        };
        let Some(idx) = self.timeline_clips.iter().position(|c| c.id == cid) else {
            return false;
        };
        let clamped = round_tenth(volume_db.clamp(VOLUME_DB_MIN, VOLUME_DB_MAX));
        let local = self.timeline_clips[idx].local_offset_secs(self.timeline_playhead_secs);
        let cur_sampled = crate::video_basic_ops::sample_scalar_channel(
            &self.timeline_clips[idx].meta.audio_basic.volume_keyframes,
            local,
            self.timeline_clips[idx].volume_db,
        );
        if (cur_sampled - clamped).abs() < 1e-4 && (self.timeline_clips[idx].volume_db - clamped).abs() < 1e-4 {
            return false;
        }
        if record_undo {
            self.timeline_undo_stack.push(self.timeline_clips.clone());
            self.timeline_redo_stack.clear();
        }
        let clip = &mut self.timeline_clips[idx];
        clip.volume_db = clamped;
        if !clip.meta.audio_basic.volume_keyframes.is_empty() {
            upsert_volume_kf(&mut clip.meta.audio_basic.volume_keyframes, local, clamped);
        }
        true
    }

    /// Sets the selected clip's `Fade in` duration in seconds (`0.0..=min(10.0, clip_dur)`).
    pub fn set_selected_clip_fade_in_secs(&mut self, secs: f32, record_undo: bool) -> bool {
        let Some(cid) = self.selected_timeline_clip().map(|c| c.id) else {
            return false;
        };
        let Some(idx) = self.timeline_clips.iter().position(|c| c.id == cid) else {
            return false;
        };
        let max_fade = self.timeline_clips[idx].max_fade_duration_secs();
        let clamped = round_tenth(secs.clamp(0.0, max_fade));
        if (self.timeline_clips[idx].meta.audio_basic.fade_in_secs - clamped).abs() < 1e-4 {
            return false;
        }
        if record_undo {
            self.timeline_undo_stack.push(self.timeline_clips.clone());
            self.timeline_redo_stack.clear();
        }
        self.timeline_clips[idx].meta.audio_basic.fade_in_secs = clamped;
        true
    }

    /// Sets the selected clip's `Fade out` duration in seconds (`0.0..=min(10.0, clip_dur)`).
    pub fn set_selected_clip_fade_out_secs(&mut self, secs: f32, record_undo: bool) -> bool {
        let Some(cid) = self.selected_timeline_clip().map(|c| c.id) else {
            return false;
        };
        let Some(idx) = self.timeline_clips.iter().position(|c| c.id == cid) else {
            return false;
        };
        let max_fade = self.timeline_clips[idx].max_fade_duration_secs();
        let clamped = round_tenth(secs.clamp(0.0, max_fade));
        if (self.timeline_clips[idx].meta.audio_basic.fade_out_secs - clamped).abs() < 1e-4 {
            return false;
        }
        if record_undo {
            self.timeline_undo_stack.push(self.timeline_clips.clone());
            self.timeline_redo_stack.clear();
        }
        self.timeline_clips[idx].meta.audio_basic.fade_out_secs = clamped;
        true
    }

    /// Toggles a `Volume` keyframe (`QmlKeyframe.KFTypeVolume`) at `timeline_playhead_secs`.
    pub fn toggle_selected_clip_volume_keyframe(&mut self) -> bool {
        let Some(cid) = self.selected_timeline_clip().map(|c| c.id) else {
            return false;
        };
        let Some(idx) = self.timeline_clips.iter().position(|c| c.id == cid) else {
            return false;
        };
        let local = self.timeline_clips[idx].local_offset_secs(self.timeline_playhead_secs);
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();

        let clip = &mut self.timeline_clips[idx];
        let kfs = &mut clip.meta.audio_basic.volume_keyframes;
        if let Some(pos) = kfs
            .iter()
            .position(|k| (k.offset_secs - local).abs() <= AUDIO_KF_EPS)
        {
            kfs.remove(pos);
        } else {
            let cur_val = crate::video_basic_ops::sample_scalar_channel(kfs, local, clip.volume_db);
            kfs.push(ScalarKeyframe {
                offset_secs: local,
                value: round_tenth(cur_val.clamp(VOLUME_DB_MIN, VOLUME_DB_MAX)),
            });
            kfs.sort_by(|a, b| a.offset_secs.total_cmp(&b.offset_secs));
        }
        true
    }

    /// Jumps `timeline_playhead_secs` to the previous (`next == false`) or next (`next == true`)
    /// `Volume` keyframe on the selected clip.
    pub fn jump_selected_clip_volume_keyframe(&mut self, next: bool) -> bool {
        let Some(clip) = self.selected_timeline_clip() else {
            return false;
        };
        let local = clip.local_offset_secs(self.timeline_playhead_secs);
        let kfs = &clip.meta.audio_basic.volume_keyframes;
        let target_offset = if next {
            kfs.iter()
                .filter(|k| k.offset_secs > local + AUDIO_KF_EPS)
                .map(|k| k.offset_secs)
                .min_by(|a, b| a.total_cmp(b))
        } else {
            kfs.iter()
                .filter(|k| k.offset_secs < local - AUDIO_KF_EPS)
                .map(|k| k.offset_secs)
                .max_by(|a, b| a.total_cmp(b))
        };
        if let Some(off) = target_offset {
            self.timeline_playhead_secs = (clip.start_secs + off).max(0.0);
            true
        } else {
            false
        }
    }

    /// Resets `Audio > Basic` (`Volume = 0.0dB`, `Fade in = 0.0s`, `Fade out = 0.0s`, clears Volume
    /// keyframes) in a single undoable edit (`SoundEditSettingSubView.qml:232` `baseViewModel.resetEdit()`).
    pub fn reset_selected_clip_audio_basic(&mut self) -> bool {
        let Some(cid) = self.selected_timeline_clip().map(|c| c.id) else {
            return false;
        };
        let Some(idx) = self.timeline_clips.iter().position(|c| c.id == cid) else {
            return false;
        };
        let clip = &self.timeline_clips[idx];
        let dirty = clip.volume_db.abs() > 1e-4
            || clip.meta.audio_basic.fade_in_secs.abs() > 1e-4
            || clip.meta.audio_basic.fade_out_secs.abs() > 1e-4
            || !clip.meta.audio_basic.volume_keyframes.is_empty();
        if !dirty {
            return false;
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        let clip = &mut self.timeline_clips[idx];
        clip.volume_db = 0.0;
        clip.meta.audio_basic.fade_in_secs = 0.0;
        clip.meta.audio_basic.fade_out_secs = 0.0;
        clip.meta.audio_basic.volume_keyframes.clear();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use capcut_core::editor::MediaAssetKind;

    fn make_audio_workspace(dur_secs: f64) -> EditorWorkspaceState {
        let mut st = EditorWorkspaceState::new_project("AudioBasicOps", "C:/Drafts");
        let mid = st.add_imported_media(
            "C:/tmp/test.wav".to_owned(),
            "Extracted20261222-2".to_owned(),
            MediaAssetKind::Audio,
            dur_secs,
            0,
            0,
            0.0,
            "20:40:00".to_owned(),
        );
        let _ = st.add_media_to_timeline_on_track(
            mid,
            0.0,
            1.0,
            crate::track::audio_track_index(0),
            0.0,
            false,
            "20:40:01".to_owned(),
        );
        st
    }

    #[test]
    fn capcut_10_audio_basic_volume_keyframes_fade_clamping_bypass_and_reset() {
        let mut st = make_audio_workspace(40.0);
        let snap0 = st.selected_clip_audio_basic_snapshot();
        assert!(snap0.has_clip);
        assert!(snap0.basic_enabled);
        assert_eq!(snap0.volume_db, 0.0);
        assert_eq!(snap0.fade_in_secs, 0.0);
        assert_eq!(snap0.fade_out_secs, 0.0);
        assert_eq!(snap0.max_fade_secs, 10.0);
        assert!(!snap0.kf.has_any);

        // 1. Volume keyframes: add at 0.0s (0.0dB) and 4.0s (+12.0dB), interpolate midpoint at 2.0s (+6.0dB).
        st.timeline_playhead_secs = 0.0;
        assert!(st.toggle_selected_clip_volume_keyframe());
        assert!(st.selected_clip_audio_basic_snapshot().kf.at_playhead);

        st.timeline_playhead_secs = 4.0;
        assert!(st.set_selected_clip_volume_db(12.0, true));
        let snap_4 = st.selected_clip_audio_basic_snapshot();
        assert!(snap_4.kf.at_playhead);
        assert!(snap_4.kf.has_prev);
        assert!(!snap_4.kf.has_next);

        st.timeline_playhead_secs = 2.0;
        let snap_mid = st.selected_clip_audio_basic_snapshot();
        assert!(!snap_mid.kf.at_playhead);
        assert!(snap_mid.kf.has_prev && snap_mid.kf.has_next);
        assert!((snap_mid.volume_db - 6.0).abs() < 0.05);

        // Jump prev/next keyframe updates playhead cleanly.
        assert!(st.jump_selected_clip_volume_keyframe(false));
        assert!((st.timeline_playhead_secs - 0.0).abs() < 1e-4);
        assert!(st.jump_selected_clip_volume_keyframe(true));
        assert!((st.timeline_playhead_secs - 4.0).abs() < 1e-4);

        // 2. Fade in / Fade out clamping & envelope math.
        assert!(st.set_selected_clip_fade_in_secs(2.0, true));
        assert!(st.set_selected_clip_fade_out_secs(4.0, true));
        let clip = st.selected_timeline_clip().unwrap();
        assert!((clip.fade_envelope_at(0.0) - 0.0).abs() < 1e-4);
        assert!((clip.fade_envelope_at(1.0) - 0.5).abs() < 1e-4);
        assert!((clip.fade_envelope_at(10.0) - 1.0).abs() < 1e-4);
        assert!((clip.fade_envelope_at(38.0) - 0.5).abs() < 1e-4);
        assert!((clip.fade_envelope_at(40.0) - 0.0).abs() < 1e-4);

        // 3. Unchecking Basic checkbox bypasses Volume & Fade back to neutral 1.0 gain.
        assert!(st.set_selected_clip_audio_basic_enabled(false));
        let clip_off = st.selected_timeline_clip().unwrap();
        assert_eq!(clip_off.effective_volume_db_at(4.0), 0.0);
        assert!((clip_off.effective_audio_gain_at(0.0) - 1.0).abs() < 1e-4);
        assert!(st.set_selected_clip_audio_basic_enabled(true));

        // 4. Reset clears Volume, Fade in, Fade out, and Volume keyframes in a single undoable step.
        assert!(st.reset_selected_clip_audio_basic());
        let after_rst = st.selected_clip_audio_basic_snapshot();
        assert_eq!(after_rst.volume_db, 0.0);
        assert_eq!(after_rst.fade_in_secs, 0.0);
        assert_eq!(after_rst.fade_out_secs, 0.0);
        assert!(!after_rst.kf.has_any);
        assert!(st.undo_timeline());
        assert!(st.selected_clip_audio_basic_snapshot().kf.has_any);
    }

    #[test]
    fn capcut_10_audio_fade_caps_to_short_clip_duration() {
        let mut st = make_audio_workspace(3.5);
        assert!((st.selected_clip_audio_basic_snapshot().max_fade_secs - 3.5).abs() < 1e-4);
        assert!(st.set_selected_clip_fade_in_secs(8.0, true));
        assert!((st.selected_clip_audio_basic_snapshot().fade_in_secs - 3.5).abs() < 1e-4);
    }
}
