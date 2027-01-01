//! CapCut 10.0 `Audio > Basic` inspector domain operations (`SoundEditSettingSubView.qml`):
//! per-clip `Basic` group toggle, `Volume` (`-60..+20 dB`) with `KFTypeVolume` keyframes,
//! `Fade in` / `Fade out` (`0..min(10s, clip_dur)`), `Normalize loudness` sync, and atomic Undo/Redo.

use capcut_core::editor::{
    speech_to_song_by_id, voice_character_by_id, voice_filter_by_id, AudioFillChannelMode,
    MediaAssetKind, ScalarKeyframe, AUDIO_SPEED_MAX, AUDIO_SPEED_MIN,
};

use crate::clip::{
    snap_enhance_voice_intensity, AUDIO_FADE_MAX_SECS, AUDIO_TRANSLATOR_SOURCE_LANGUAGES,
    AUDIO_TRANSLATOR_TARGET_LANGUAGES, DEFAULT_TARGET_LOUDNESS_LUFS,
    ENHANCE_VOICE_DEFAULT_INTENSITY, LOUDNESS_GAIN_MAX_DB, LOUDNESS_GAIN_MIN_DB, VOLUME_DB_MAX,
    VOLUME_DB_MIN,
};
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
    /// `true` when multiple clips are selected and `normalize_loudness` differs across them
    /// (`MainTimelineToolbarPopup.qml:740` `loudnessViewModel.checkedMix`).
    pub normalize_loudness_mixed: bool,
    pub target_loudness_lufs: f32,
    pub measured_loudness_lufs: Option<f32>,
    pub normalize_gain_db: f32,
    pub enhance_voice: bool,
    /// `true` when multiple clips are selected and `enhance_voice` differs across them
    /// (`MainTimelineToolbarPopup.qml:811` `vocalBeautifyViewModel.checkedMix`).
    pub enhance_voice_mixed: bool,
    pub enhance_voice_intensity: u8,
    /// `true` when multiple clips are selected with `Enhance voice` ON and different intensities
    /// (`MainTimelineToolbarPopup.qml:868` `vocalBeautifyViewModel.isLevelMix`).
    pub enhance_voice_intensity_mixed: bool,
    pub reduce_noise: bool,
    /// `true` when multiple clips are selected and `reduce_noise` differs across them
    /// (`SoundEditSettingSubView.qml:768` `isMix` -> `"Not turned on for all clips"`).
    pub reduce_noise_mixed: bool,
    /// `Audio > Basic > Isolate voice` (`SoundEditSettingSubView.qml:794` `vocalSeparationGroup`).
    pub isolate_voice: bool,
    /// `true` = `"Keep vocal"` (`pc_separate_voice_save`), `false` = `"Remove vocal"` (`pc_separate_sound_save`).
    pub isolate_voice_keep: bool,
    /// `true` when multiple clips are selected and `vocal_isolation` differs across them.
    pub isolate_voice_mixed: bool,
    /// `true` when multiple clips are selected with `Isolate voice` ON and different Keep/Remove modes.
    pub isolate_voice_mode_mixed: bool,
    /// `Audio > Basic > Audio translator` / `Video translator` (`AITranslateGroup.qml`).
    pub audio_translator_enabled: bool,
    pub audio_translator_mixed: bool,
    pub audio_translator_source_idx: usize,
    pub audio_translator_target_idx: Option<usize>,
    pub audio_translator_lip_sync: bool,
    pub audio_translator_applied_target_idx: Option<usize>,
    pub audio_translator_estimated_credits: u32,
    pub audio_translator_allow_apply: bool,
    /// `Audio > Basic > Fill channel` (`SoundEditSettingSubView.qml:1016-1091` `channelConfigGroup`).
    pub fill_channel_enabled: bool,
    pub fill_channel_mode: AudioFillChannelMode,
    pub fill_channel_mixed: bool,
    pub fill_channel_mode_mixed: bool,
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
            normalize_loudness_mixed: false,
            target_loudness_lufs: DEFAULT_TARGET_LOUDNESS_LUFS,
            measured_loudness_lufs: None,
            normalize_gain_db: 0.0,
            enhance_voice: false,
            enhance_voice_mixed: false,
            enhance_voice_intensity: ENHANCE_VOICE_DEFAULT_INTENSITY,
            enhance_voice_intensity_mixed: false,
            reduce_noise: false,
            reduce_noise_mixed: false,
            isolate_voice: false,
            isolate_voice_keep: true,
            isolate_voice_mixed: false,
            isolate_voice_mode_mixed: false,
            audio_translator_enabled: false,
            audio_translator_mixed: false,
            audio_translator_source_idx: 0,
            audio_translator_target_idx: None,
            audio_translator_lip_sync: true,
            audio_translator_applied_target_idx: None,
            audio_translator_estimated_credits: 1,
            audio_translator_allow_apply: false,
            fill_channel_enabled: false,
            fill_channel_mode: AudioFillChannelMode::None,
            fill_channel_mixed: false,
            fill_channel_mode_mixed: false,
        }
    }
}

/// Read-only snapshot of the selected clip's `Audio > Speed` / `Video > Speed > Standard`
/// state (`SoundSpeedChangeSettingSubView.qml`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioSpeedInspectorSnapshot {
    pub has_clip: bool,
    pub speed_rate: f32,
    pub speed_mixed: bool,
    pub min_speed: f32,
    pub max_speed: f32,
    pub source_duration_secs: f64,
    pub source_duration_mixed: bool,
    pub target_duration_secs: f64,
    pub target_duration_mixed: bool,
    pub min_duration_secs: f64,
    pub max_duration_secs: f64,
    pub change_audio_pitch: bool,
    pub change_audio_pitch_mixed: bool,
}

impl Default for AudioSpeedInspectorSnapshot {
    fn default() -> Self {
        Self {
            has_clip: false,
            speed_rate: 1.0,
            speed_mixed: false,
            min_speed: AUDIO_SPEED_MIN,
            max_speed: AUDIO_SPEED_MAX,
            source_duration_secs: 0.0,
            source_duration_mixed: false,
            target_duration_secs: 0.0,
            target_duration_mixed: false,
            min_duration_secs: 0.1,
            max_duration_secs: 1.0,
            change_audio_pitch: false,
            change_audio_pitch_mixed: false,
        }
    }
}

fn round_hundredth(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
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
        let sel_ids = self.selected_timeline_clip_ids_effective();
        let mut rn_any_on = false;
        let mut rn_any_off = false;
        let mut ev_any_on = false;
        let mut ev_any_off = false;
        let mut ev_first_intensity: Option<u8> = None;
        let mut ev_intensity_differs = false;
        let mut nl_any_on = false;
        let mut nl_any_off = false;
        let mut iso_any_on = false;
        let mut iso_any_off = false;
        let mut iso_any_keep = false;
        let mut iso_any_remove = false;
        let mut at_any_on = false;
        let mut at_any_off = false;
        let mut at_credits_sum: u32 = 0;
        let mut at_any_allow_apply = false;
        let mut fc_any_on = false;
        let mut fc_any_off = false;
        let mut fc_first_mode: Option<AudioFillChannelMode> = None;
        let mut fc_modes_differ = false;
        for cid in &sel_ids {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                if c.quick_tools.reduce_noise {
                    rn_any_on = true;
                } else {
                    rn_any_off = true;
                }
                if c.quick_tools.enhance_voice {
                    ev_any_on = true;
                    let snapped = snap_enhance_voice_intensity(f32::from(
                        c.meta.audio_basic.enhance_voice_intensity,
                    ));
                    if let Some(first) = ev_first_intensity {
                        if first != snapped {
                            ev_intensity_differs = true;
                        }
                    } else {
                        ev_first_intensity = Some(snapped);
                    }
                } else {
                    ev_any_off = true;
                }
                if c.quick_tools.normalize_loudness {
                    nl_any_on = true;
                } else {
                    nl_any_off = true;
                }
                if c.quick_tools.vocal_isolation {
                    iso_any_on = true;
                    if c.quick_tools.vocal_isolation_keep {
                        iso_any_keep = true;
                    } else {
                        iso_any_remove = true;
                    }
                } else {
                    iso_any_off = true;
                }
                if c.meta.audio_basic.audio_translator_enabled {
                    at_any_on = true;
                } else {
                    at_any_off = true;
                }
                at_credits_sum = at_credits_sum.saturating_add(c.audio_translator_estimated_credits());
                if c.audio_translator_allow_apply() {
                    at_any_allow_apply = true;
                }
                if c.meta.audio_basic.fill_channel_enabled {
                    fc_any_on = true;
                    let m = c.meta.audio_basic.fill_channel_mode;
                    if let Some(first) = fc_first_mode {
                        if first != m {
                            fc_modes_differ = true;
                        }
                    } else {
                        fc_first_mode = Some(m);
                    }
                } else {
                    fc_any_off = true;
                }
            }
        }
        let reduce_noise_mixed = sel_ids.len() > 1 && rn_any_on && rn_any_off;
        let enhance_voice_mixed = sel_ids.len() > 1 && ev_any_on && ev_any_off;
        let enhance_voice_intensity_mixed =
            sel_ids.len() > 1 && !enhance_voice_mixed && ev_intensity_differs;
        let normalize_loudness_mixed = sel_ids.len() > 1 && nl_any_on && nl_any_off;
        let isolate_voice_mixed = sel_ids.len() > 1 && iso_any_on && iso_any_off;
        let isolate_voice_mode_mixed =
            sel_ids.len() > 1 && !isolate_voice_mixed && iso_any_keep && iso_any_remove;
        let audio_translator_mixed = sel_ids.len() > 1 && at_any_on && at_any_off;
        let fill_channel_mixed = sel_ids.len() > 1 && fc_any_on && fc_any_off;
        let fill_channel_mode_mixed =
            sel_ids.len() > 1 && (fill_channel_mixed || fc_modes_differ);
        AudioBasicInspectorSnapshot {
            has_clip: true,
            basic_enabled: ab.basic_enabled,
            volume_db: round_tenth(volume_db),
            fade_in_secs: round_tenth(ab.fade_in_secs.clamp(0.0, max_fade)),
            fade_out_secs: round_tenth(ab.fade_out_secs.clamp(0.0, max_fade)),
            max_fade_secs: max_fade,
            kf: compute_volume_kf_status(&ab.volume_keyframes, local),
            normalize_loudness: if normalize_loudness_mixed {
                false
            } else {
                clip.quick_tools.normalize_loudness
            },
            normalize_loudness_mixed,
            target_loudness_lufs: ab.target_loudness_lufs,
            measured_loudness_lufs: ab.measured_loudness_lufs,
            normalize_gain_db: ab.normalize_gain_db,
            enhance_voice: if enhance_voice_mixed {
                false
            } else {
                clip.quick_tools.enhance_voice
            },
            enhance_voice_mixed,
            enhance_voice_intensity: snap_enhance_voice_intensity(f32::from(
                ab.enhance_voice_intensity,
            )),
            enhance_voice_intensity_mixed,
            reduce_noise: if reduce_noise_mixed {
                false
            } else {
                clip.quick_tools.reduce_noise
            },
            reduce_noise_mixed,
            isolate_voice: if isolate_voice_mixed {
                false
            } else {
                clip.quick_tools.vocal_isolation
            },
            isolate_voice_keep: clip.quick_tools.vocal_isolation_keep,
            isolate_voice_mixed,
            isolate_voice_mode_mixed,
            audio_translator_enabled: if audio_translator_mixed {
                false
            } else {
                ab.audio_translator_enabled
            },
            audio_translator_mixed,
            audio_translator_source_idx: ab
                .audio_translator_source_idx
                .min(AUDIO_TRANSLATOR_SOURCE_LANGUAGES.len() - 1),
            audio_translator_target_idx: ab
                .audio_translator_target_idx
                .filter(|&i| i < AUDIO_TRANSLATOR_TARGET_LANGUAGES.len()),
            audio_translator_lip_sync: ab.audio_translator_lip_sync,
            audio_translator_applied_target_idx: ab
                .audio_translator_applied_target_idx
                .filter(|&i| i < AUDIO_TRANSLATOR_TARGET_LANGUAGES.len()),
            audio_translator_estimated_credits: at_credits_sum.max(1),
            audio_translator_allow_apply: !audio_translator_mixed && at_any_allow_apply,
            fill_channel_enabled: if fill_channel_mixed {
                false
            } else {
                ab.fill_channel_enabled
            },
            fill_channel_mode: ab.fill_channel_mode,
            fill_channel_mixed,
            fill_channel_mode_mixed,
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

    /// Toggles `Normalize loudness` (`LoudnessViewModel.trigger()`, target `-23 LUFS`) on all
    /// selected unlocked clips in a single undoable edit, immediately reapplying any cached
    /// `measured_loudness_lufs` gain offset when toggled back on.
    pub fn set_selected_clip_normalize_loudness(&mut self, enabled: bool) -> bool {
        let targets = self.selected_timeline_clip_ids_effective();
        let mut any_change = false;
        for cid in &targets {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                if !self.is_track_locked(c.track_index)
                    && c.quick_tools.normalize_loudness != enabled
                {
                    any_change = true;
                    break;
                }
            }
        }
        if !any_change {
            return false;
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        for cid in targets {
            let locked = self
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .is_none_or(|c| self.is_track_locked(c.track_index));
            if locked {
                continue;
            }
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == cid) {
                c.quick_tools.normalize_loudness = enabled;
                if enabled {
                    if let Some(measured) = c.meta.audio_basic.measured_loudness_lufs {
                        let target = c.meta.audio_basic.target_loudness_lufs;
                        c.meta.audio_basic.normalize_gain_db =
                            (target - measured).clamp(LOUDNESS_GAIN_MIN_DB, LOUDNESS_GAIN_MAX_DB);
                    }
                }
            }
        }
        if !enabled {
            self.sync_global_volume_flag_after_manual_disable();
        }
        true
    }

    /// Stores the asynchronous EBU R128 integrated loudness measurement (`measured_lufs`) for
    /// `clip_id` and updates `normalize_gain_db = (target_loudness_lufs - measured_lufs)` without
    /// pushing a duplicate Undo entry.
    pub fn apply_clip_loudness_measurement(&mut self, clip_id: u64, measured_lufs: f32) -> bool {
        let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == clip_id) else {
            return false;
        };
        if !measured_lufs.is_finite() {
            return false;
        }
        let target = c.meta.audio_basic.target_loudness_lufs;
        let gain_db = (target - measured_lufs).clamp(LOUDNESS_GAIN_MIN_DB, LOUDNESS_GAIN_MAX_DB);
        c.meta.audio_basic.measured_loudness_lufs = Some(measured_lufs);
        c.meta.audio_basic.normalize_gain_db = gain_db;
        true
    }

    /// Toggles `Audio > Basic > Enhance voice` (`VocalBeautifyViewModel.onSwitch(checked)`) on all
    /// selected unlocked clips in a single undoable edit.
    pub fn set_selected_clip_enhance_voice(&mut self, enabled: bool) -> bool {
        let targets = self.selected_timeline_clip_ids_effective();
        let mut any_change = false;
        for cid in &targets {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                if !self.is_track_locked(c.track_index)
                    && c.quick_tools.enhance_voice != enabled
                {
                    any_change = true;
                    break;
                }
            }
        }
        if !any_change {
            return false;
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        for cid in targets {
            let locked = self
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .is_none_or(|c| self.is_track_locked(c.track_index));
            if locked {
                continue;
            }
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == cid) {
                c.quick_tools.enhance_voice = enabled;
            }
        }
        if !enabled {
            self.sync_global_voice_flag_after_manual_disable();
        }
        true
    }

    /// Sets `Audio > Basic > Enhance voice > Intensity` (`SoundEditSettingSubView.qml:631-639`),
    /// snapping cleanly to CapCut's `degreeTable: [0, 25, 50, 75, 100]` across all selected
    /// unlocked clips.
    pub fn set_selected_clip_enhance_voice_intensity(
        &mut self,
        intensity: u8,
        record_undo: bool,
    ) -> bool {
        let snapped = snap_enhance_voice_intensity(f32::from(intensity));
        let targets = self.selected_timeline_clip_ids_effective();
        let mut any_change = false;
        for cid in &targets {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                if !self.is_track_locked(c.track_index)
                    && c.meta.audio_basic.enhance_voice_intensity != snapped
                {
                    any_change = true;
                    break;
                }
            }
        }
        if !any_change {
            return false;
        }
        if record_undo {
            self.timeline_undo_stack.push(self.timeline_clips.clone());
            self.timeline_redo_stack.clear();
        }
        for cid in targets {
            let locked = self
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .is_none_or(|c| self.is_track_locked(c.track_index));
            if locked {
                continue;
            }
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == cid) {
                c.meta.audio_basic.enhance_voice_intensity = snapped;
            }
        }
        true
    }

    /// Resets `Audio > Basic > Enhance voice > Intensity` back to CapCut's default `75`
    /// (`SoundEditSettingSubView.qml:509`: `vocalBeautifyViewModel.resetIntensity()`).
    pub fn reset_selected_clip_enhance_voice(&mut self) -> bool {
        self.set_selected_clip_enhance_voice_intensity(ENHANCE_VOICE_DEFAULT_INTENSITY, true)
    }

    /// Toggles `Audio > Basic > Reduce noise` (`SoundEditSettingSubView.qml:773`:
    /// `baseViewModel.onDenoiseSwitchClick(enabled)`) on all selected unlocked clips in a single
    /// undoable edit.
    pub fn set_selected_clip_reduce_noise(&mut self, enabled: bool) -> bool {
        let targets = self.selected_timeline_clip_ids_effective();
        let mut any_change = false;
        for cid in &targets {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                if !self.is_track_locked(c.track_index) && c.quick_tools.reduce_noise != enabled {
                    any_change = true;
                    break;
                }
            }
        }
        if !any_change {
            return false;
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        for cid in targets {
            let locked = self
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .is_none_or(|c| self.is_track_locked(c.track_index));
            if locked {
                continue;
            }
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == cid) {
                c.quick_tools.reduce_noise = enabled;
            }
        }
        if !enabled {
            self.sync_global_volume_flag_after_manual_disable();
        }
        true
    }

    /// Toggles CapCut `10.1.0.4336` `MainTimeLineToolBarPopupViewModel::clickSoundQuality`
    /// (`VECreator.dll @ 0x182b91a50`) across selected unlocked audio-capable timeline clips in
    /// one atomic undo step, returning `(reduce_noise_changed_to, enhance_voice_changed_to,
    /// normalize_loudness_changed_to)`:
    /// - Enables any disabled member among `{Reduce noise, Enhance voice, Normalize loudness}`.
    /// - If all three features were already enabled on every target clip, disables all three.
    pub fn toggle_enhance_audio_group(&mut self) -> (Option<bool>, Option<bool>, Option<bool>) {
        let sel_ids = self.selected_timeline_clip_ids_effective();
        let targets: Vec<usize> = sel_ids
            .iter()
            .filter_map(|id| {
                let pos = self.timeline_clips.iter().position(|c| c.id == *id)?;
                let clip = &self.timeline_clips[pos];
                if self.is_track_locked(clip.track_index) {
                    return None;
                }
                let kind = self.effective_clip_kind(clip)?;
                match kind {
                    MediaAssetKind::Audio => Some(pos),
                    MediaAssetKind::Video if !clip.quick_tools.audio_extracted => Some(pos),
                    _ => None,
                }
            })
            .collect();
        if targets.is_empty() {
            return (None, None, None);
        }

        let rn_all_on = targets
            .iter()
            .all(|&pos| self.timeline_clips[pos].quick_tools.reduce_noise);
        let ev_all_on = targets
            .iter()
            .all(|&pos| self.timeline_clips[pos].quick_tools.enhance_voice);
        let nl_all_on = targets
            .iter()
            .all(|&pos| self.timeline_clips[pos].quick_tools.normalize_loudness);

        let prev = self.timeline_clips.clone();
        let mut rn_next: Option<bool> = None;
        let mut ev_next: Option<bool> = None;
        let mut nl_next: Option<bool> = None;
        let mut did_enable_any = false;

        if !rn_all_on {
            for &pos in &targets {
                self.timeline_clips[pos].quick_tools.reduce_noise = true;
            }
            rn_next = Some(true);
            did_enable_any = true;
        }
        if !ev_all_on {
            for &pos in &targets {
                self.timeline_clips[pos].quick_tools.enhance_voice = true;
            }
            ev_next = Some(true);
            did_enable_any = true;
        }
        if !nl_all_on {
            for &pos in &targets {
                let c = &mut self.timeline_clips[pos];
                c.quick_tools.normalize_loudness = true;
                if let Some(measured) = c.meta.audio_basic.measured_loudness_lufs {
                    let target = c.meta.audio_basic.target_loudness_lufs;
                    c.meta.audio_basic.normalize_gain_db =
                        (target - measured).clamp(LOUDNESS_GAIN_MIN_DB, LOUDNESS_GAIN_MAX_DB);
                }
            }
            nl_next = Some(true);
            did_enable_any = true;
        }
        if !did_enable_any {
            for &pos in &targets {
                let q = &mut self.timeline_clips[pos].quick_tools;
                q.reduce_noise = false;
                q.enhance_voice = false;
                q.normalize_loudness = false;
            }
            rn_next = Some(false);
            ev_next = Some(false);
            nl_next = Some(false);
            self.sync_global_volume_flag_after_manual_disable();
            self.sync_global_voice_flag_after_manual_disable();
        }

        if self.timeline_clips != prev {
            self.record_timeline_undo_snapshot(prev);
        }
        (rn_next, ev_next, nl_next)
    }

    /// Toggles `Audio > Basic > Isolate voice` (`SoundEditSettingSubView.qml:827`:
    /// `vocalViewModel.trigger()`) across all selected unlocked clips in one undoable edit,
    /// staying 100% synchronized with `quick_tools.vocal_isolation` used by the Timeline toolbar
    /// and context menu.
    pub fn set_selected_clip_isolate_voice(&mut self, enabled: bool) -> bool {
        let targets = self.selected_timeline_clip_ids_effective();
        let mut any_change = false;
        for cid in &targets {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                if !self.is_track_locked(c.track_index) && c.quick_tools.vocal_isolation != enabled
                {
                    any_change = true;
                    break;
                }
            }
        }
        if !any_change {
            return false;
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        for cid in targets {
            let locked = self
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .is_none_or(|c| self.is_track_locked(c.track_index));
            if locked {
                continue;
            }
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == cid) {
                c.quick_tools.vocal_isolation = enabled;
            }
        }
        true
    }

    /// Switches `Audio > Basic > Isolate voice` mode (`Keep vocal` when `keep == true`,
    /// `Remove vocal` when `keep == false`; `SoundEditSettingSubView.qml:859` `setChoice`) across
    /// all selected unlocked clips in one undoable edit.
    pub fn set_selected_clip_isolate_voice_keep(&mut self, keep: bool) -> bool {
        let targets = self.selected_timeline_clip_ids_effective();
        let mut any_change = false;
        for cid in &targets {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                if !self.is_track_locked(c.track_index)
                    && c.quick_tools.vocal_isolation_keep != keep
                {
                    any_change = true;
                    break;
                }
            }
        }
        if !any_change {
            return false;
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        for cid in targets {
            let locked = self
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .is_none_or(|c| self.is_track_locked(c.track_index));
            if locked {
                continue;
            }
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == cid) {
                c.quick_tools.vocal_isolation_keep = keep;
            }
        }
        true
    }

    /// Toggles `Audio > Basic > Audio translator` / `Video translator` (`AITranslateGroup.qml:44`)
    /// across all selected unlocked clips in one atomic undoable step.
    pub fn set_selected_clip_audio_translator_enabled(&mut self, enabled: bool) -> bool {
        let targets = self.selected_timeline_clip_ids_effective();
        let mut any_change = false;
        for cid in &targets {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                if !self.is_track_locked(c.track_index)
                    && c.meta.audio_basic.audio_translator_enabled != enabled
                {
                    any_change = true;
                    break;
                }
            }
        }
        if !any_change {
            return false;
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        for cid in targets {
            let locked = self
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .is_none_or(|c| self.is_track_locked(c.track_index));
            if locked {
                continue;
            }
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == cid) {
                c.meta.audio_basic.audio_translator_enabled = enabled;
            }
        }
        true
    }

    /// Sets the `Audio translator` source language index (`0` = `"Detect source language"`).
    pub fn set_selected_clip_audio_translator_source(&mut self, source_idx: usize) -> bool {
        let clamped = source_idx.min(AUDIO_TRANSLATOR_SOURCE_LANGUAGES.len() - 1);
        let targets = self.selected_timeline_clip_ids_effective();
        let mut any_change = false;
        for cid in &targets {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                if !self.is_track_locked(c.track_index)
                    && c.meta.audio_basic.audio_translator_source_idx != clamped
                {
                    any_change = true;
                    break;
                }
            }
        }
        if !any_change {
            return false;
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        for cid in targets {
            let locked = self
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .is_none_or(|c| self.is_track_locked(c.track_index));
            if locked {
                continue;
            }
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == cid) {
                c.meta.audio_basic.audio_translator_source_idx = clamped;
            }
        }
        true
    }

    /// Sets the `Audio translator` target language index (`None` = `"Select target language"`).
    pub fn set_selected_clip_audio_translator_target(&mut self, target_idx: Option<usize>) -> bool {
        let clamped = target_idx.filter(|&i| i < AUDIO_TRANSLATOR_TARGET_LANGUAGES.len());
        let targets = self.selected_timeline_clip_ids_effective();
        let mut any_change = false;
        for cid in &targets {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                if !self.is_track_locked(c.track_index)
                    && c.meta.audio_basic.audio_translator_target_idx != clamped
                {
                    any_change = true;
                    break;
                }
            }
        }
        if !any_change {
            return false;
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        for cid in targets {
            let locked = self
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .is_none_or(|c| self.is_track_locked(c.track_index));
            if locked {
                continue;
            }
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == cid) {
                c.meta.audio_basic.audio_translator_target_idx = clamped;
            }
        }
        true
    }

    /// Toggles `Video translator > Lip sync` (`AITranslateGroup.qml:310`) on selected clips.
    pub fn set_selected_clip_audio_translator_lip_sync(&mut self, enabled: bool) -> bool {
        let targets = self.selected_timeline_clip_ids_effective();
        let mut any_change = false;
        for cid in &targets {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                if !self.is_track_locked(c.track_index)
                    && c.meta.audio_basic.audio_translator_lip_sync != enabled
                {
                    any_change = true;
                    break;
                }
            }
        }
        if !any_change {
            return false;
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        for cid in targets {
            let locked = self
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .is_none_or(|c| self.is_track_locked(c.track_index));
            if locked {
                continue;
            }
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == cid) {
                c.meta.audio_basic.audio_translator_lip_sync = enabled;
            }
        }
        true
    }

    /// Marks `clip_id` as having completed `Audio translator` for `(source_idx, target_idx)`
    /// once its dubbed WAV finishes synthesizing (non-undoable async completion commit).
    pub fn commit_clip_audio_translator_applied(
        &mut self,
        clip_id: u64,
        source_idx: usize,
        target_idx: usize,
    ) -> bool {
        let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == clip_id) else {
            return false;
        };
        if target_idx >= AUDIO_TRANSLATOR_TARGET_LANGUAGES.len() {
            return false;
        }
        c.meta.audio_basic.audio_translator_applied_source_idx =
            Some(source_idx.min(AUDIO_TRANSLATOR_SOURCE_LANGUAGES.len() - 1));
        c.meta.audio_basic.audio_translator_applied_target_idx = Some(target_idx);
        true
    }

    /// Resets `Audio translator` / `Video translator` (`AITranslateGroup.qml:52` `reset()`):
    /// resets source to `"Detect source language"`, clears target language & applied badge, and
    /// restores `lip_sync = true` in one atomic undoable edit.
    pub fn reset_selected_clip_audio_translator(&mut self) -> bool {
        let targets = self.selected_timeline_clip_ids_effective();
        let mut any_change = false;
        for cid in &targets {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                let ab = &c.meta.audio_basic;
                if !self.is_track_locked(c.track_index)
                    && (ab.audio_translator_source_idx != 0
                        || ab.audio_translator_target_idx.is_some()
                        || !ab.audio_translator_lip_sync
                        || ab.audio_translator_applied_source_idx.is_some()
                        || ab.audio_translator_applied_target_idx.is_some())
                {
                    any_change = true;
                    break;
                }
            }
        }
        if !any_change {
            return false;
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        for cid in targets {
            let locked = self
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .is_none_or(|c| self.is_track_locked(c.track_index));
            if locked {
                continue;
            }
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == cid) {
                c.meta.audio_basic.audio_translator_source_idx = 0;
                c.meta.audio_basic.audio_translator_target_idx = None;
                c.meta.audio_basic.audio_translator_lip_sync = true;
                c.meta.audio_basic.audio_translator_applied_source_idx = None;
                c.meta.audio_basic.audio_translator_applied_target_idx = None;
            }
        }
        true
    }

    /// Toggles `Audio > Basic > Fill channel` (`SoundEditSettingSubView.qml:1032`:
    /// `channelConfigChecked = isMix || !checked`) across all selected unlocked clips atomically.
    pub fn set_selected_clip_fill_channel_enabled(&mut self, enabled: bool) -> bool {
        let targets = self.selected_timeline_clip_ids_effective();
        let mut any_change = false;
        for cid in &targets {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                if !self.is_track_locked(c.track_index)
                    && c.meta.audio_basic.fill_channel_enabled != enabled
                {
                    any_change = true;
                    break;
                }
            }
        }
        if !any_change {
            return false;
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        for cid in targets {
            let locked = self
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .is_none_or(|c| self.is_track_locked(c.track_index));
            if locked {
                continue;
            }
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == cid) {
                c.meta.audio_basic.fill_channel_enabled = enabled;
            }
        }
        true
    }

    /// Sets `Audio > Basic > Fill channel` mode (`None`, `Fill right with left`, `Fill left with right`;
    /// `SoundEditSettingSubView.qml:1085`: `channelConfigIndex = selectedIndex`) atomically.
    pub fn set_selected_clip_fill_channel_mode(&mut self, mode: AudioFillChannelMode) -> bool {
        let targets = self.selected_timeline_clip_ids_effective();
        let mut any_change = false;
        for cid in &targets {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                if !self.is_track_locked(c.track_index)
                    && c.meta.audio_basic.fill_channel_mode != mode
                {
                    any_change = true;
                    break;
                }
            }
        }
        if !any_change {
            return false;
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        for cid in targets {
            let locked = self
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .is_none_or(|c| self.is_track_locked(c.track_index));
            if locked {
                continue;
            }
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == cid) {
                c.meta.audio_basic.fill_channel_mode = mode;
            }
        }
        true
    }

    /// Resets `Audio > Basic > Fill channel` back to `AudioFillChannelMode::None`
    /// (`SoundEditSettingSubView.qml:1039`: `baseViewModel.resetChannelConfig()`).
    pub fn reset_selected_clip_fill_channel(&mut self) -> bool {
        self.set_selected_clip_fill_channel_mode(AudioFillChannelMode::None)
    }

    /// Returns the selected clip's `Audio > Speed` / `Video > Speed > Standard` snapshot
    /// (`SoundSpeedChangeSettingSubView.qml`).
    #[must_use]
    pub fn selected_clip_audio_speed_snapshot(&self) -> AudioSpeedInspectorSnapshot {
        let Some(clip) = self.selected_timeline_clip() else {
            return AudioSpeedInspectorSnapshot::default();
        };
        let sel_ids = self.selected_timeline_clip_ids_effective();
        let primary_speed = round_hundredth(clip.meta.speed_rate.clamp(AUDIO_SPEED_MIN, AUDIO_SPEED_MAX));
        let primary_src = clip.source_span_secs();
        let primary_dur = clip.duration_secs();
        let primary_pitch = clip.meta.audio_basic.change_audio_pitch;

        let mut speed_mixed = false;
        let mut src_mixed = false;
        let mut dur_mixed = false;
        let mut pitch_mixed = false;
        let mut max_speed = clip.max_legal_speed_rate();

        for cid in &sel_ids {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                let cs = round_hundredth(c.meta.speed_rate.clamp(AUDIO_SPEED_MIN, AUDIO_SPEED_MAX));
                if (cs - primary_speed).abs() > 0.005 {
                    speed_mixed = true;
                }
                if (c.source_span_secs() - primary_src).abs() > 0.05 {
                    src_mixed = true;
                }
                if (c.duration_secs() - primary_dur).abs() > 0.05 {
                    dur_mixed = true;
                }
                if c.meta.audio_basic.change_audio_pitch != primary_pitch {
                    pitch_mixed = true;
                }
                max_speed = max_speed.min(c.max_legal_speed_rate());
            }
        }
        let max_speed = max_speed.clamp(1.0, AUDIO_SPEED_MAX);
        let min_duration_secs = (primary_src / f64::from(max_speed)).max(0.1);
        let max_duration_secs = (primary_src / f64::from(AUDIO_SPEED_MIN)).max(min_duration_secs);

        AudioSpeedInspectorSnapshot {
            has_clip: true,
            speed_rate: primary_speed,
            speed_mixed,
            min_speed: AUDIO_SPEED_MIN,
            max_speed,
            source_duration_secs: primary_src,
            source_duration_mixed: src_mixed,
            target_duration_secs: primary_dur,
            target_duration_mixed: dur_mixed,
            min_duration_secs,
            max_duration_secs,
            change_audio_pitch: if pitch_mixed { false } else { primary_pitch },
            change_audio_pitch_mixed: pitch_mixed,
        }
    }

    /// Sets playback speed (`0.10x ..= clip.max_legal_speed_rate()`) across all selected unlocked
    /// clips (`SoundSpeedChangeSettingSubView.qml:155` `acceptSpeed`), automatically resizing
    /// Timeline clip durations and compacting the main track when magnet is enabled.
    pub fn set_selected_clip_speed_rate(&mut self, speed_rate: f32, record_undo: bool) -> bool {
        if !speed_rate.is_finite() {
            return false;
        }
        let targets = self.selected_timeline_clip_ids_effective();
        let mut any_change = false;
        for cid in &targets {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                let clamped = round_hundredth(
                    speed_rate.clamp(AUDIO_SPEED_MIN, c.max_legal_speed_rate()),
                );
                if !self.is_track_locked(c.track_index)
                    && (c.meta.speed_rate - clamped).abs() > 1e-4
                {
                    any_change = true;
                    break;
                }
            }
        }
        if !any_change {
            return false;
        }
        if record_undo {
            self.timeline_undo_stack.push(self.timeline_clips.clone());
            self.timeline_redo_stack.clear();
        }
        let mut touched_main = false;
        for cid in targets {
            let locked = self
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .is_none_or(|c| self.is_track_locked(c.track_index));
            if locked {
                continue;
            }
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == cid) {
                let clamped = round_hundredth(
                    speed_rate.clamp(AUDIO_SPEED_MIN, c.max_legal_speed_rate()),
                );
                c.meta.speed_rate = clamped;
                if c.track_index == 0 {
                    touched_main = true;
                }
            }
        }
        if touched_main && self.timeline.main_track_magnet && !self.is_track_locked(0) {
            self.compact_main_track();
        }
        true
    }

    /// Sets the selected clips' target Timeline duration (`SoundSpeedChangeSettingSubView.qml:277`
    /// `acceptTargetDuration`), solving `speed_rate = source_span_secs / target_dur_secs`.
    pub fn set_selected_clip_target_duration(
        &mut self,
        target_dur_secs: f64,
        record_undo: bool,
    ) -> bool {
        if !target_dur_secs.is_finite() || target_dur_secs <= 0.0 {
            return false;
        }
        let targets = self.selected_timeline_clip_ids_effective();
        let mut any_change = false;
        for cid in &targets {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                let raw_speed = (c.source_span_secs() / target_dur_secs.max(0.1)) as f32;
                let clamped = round_hundredth(
                    raw_speed.clamp(AUDIO_SPEED_MIN, c.max_legal_speed_rate()),
                );
                if !self.is_track_locked(c.track_index)
                    && (c.meta.speed_rate - clamped).abs() > 1e-4
                {
                    any_change = true;
                    break;
                }
            }
        }
        if !any_change {
            return false;
        }
        if record_undo {
            self.timeline_undo_stack.push(self.timeline_clips.clone());
            self.timeline_redo_stack.clear();
        }
        let mut touched_main = false;
        for cid in targets {
            let locked = self
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .is_none_or(|c| self.is_track_locked(c.track_index));
            if locked {
                continue;
            }
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == cid) {
                let raw_speed = (c.source_span_secs() / target_dur_secs.max(0.1)) as f32;
                c.meta.speed_rate = round_hundredth(
                    raw_speed.clamp(AUDIO_SPEED_MIN, c.max_legal_speed_rate()),
                );
                if c.track_index == 0 {
                    touched_main = true;
                }
            }
        }
        if touched_main && self.timeline.main_track_magnet && !self.is_track_locked(0) {
            self.compact_main_track();
        }
        true
    }

    /// Toggles `Audio > Speed > Change audio pitch` (`SoundSpeedChangeSettingSubView.qml:350`:
    /// `baseViewModel.tone = checked`) across all selected unlocked clips atomically.
    pub fn set_selected_clip_change_audio_pitch(&mut self, enabled: bool) -> bool {
        let targets = self.selected_timeline_clip_ids_effective();
        let mut any_change = false;
        for cid in &targets {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                if !self.is_track_locked(c.track_index)
                    && c.meta.audio_basic.change_audio_pitch != enabled
                {
                    any_change = true;
                    break;
                }
            }
        }
        if !any_change {
            return false;
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        for cid in targets {
            let locked = self
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .is_none_or(|c| self.is_track_locked(c.track_index));
            if locked {
                continue;
            }
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == cid) {
                c.meta.audio_basic.change_audio_pitch = enabled;
            }
        }
        true
    }

    /// Resets `Audio > Speed` (`SoundSpeedChangeSettingSubView.qml:368` `resetChangeSpeed()`):
    /// restores `speed_rate = 1.00x`, `change_audio_pitch = false`, and original clip duration in
    /// one atomic undoable step.
    pub fn reset_selected_clip_speed(&mut self) -> bool {
        let targets = self.selected_timeline_clip_ids_effective();
        let mut any_change = false;
        for cid in &targets {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                if !self.is_track_locked(c.track_index)
                    && ((c.meta.speed_rate - 1.0).abs() > 1e-4
                        || c.meta.audio_basic.change_audio_pitch)
                {
                    any_change = true;
                    break;
                }
            }
        }
        if !any_change {
            return false;
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        let mut touched_main = false;
        for cid in targets {
            let locked = self
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .is_none_or(|c| self.is_track_locked(c.track_index));
            if locked {
                continue;
            }
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == cid) {
                c.meta.speed_rate = 1.0;
                c.meta.audio_basic.change_audio_pitch = false;
                if c.track_index == 0 {
                    touched_main = true;
                }
            }
        }
        if touched_main && self.timeline.main_track_magnet && !self.is_track_locked(0) {
            self.compact_main_track();
        }
        true
    }

    /// Collects all unlocked audio-bearing clip IDs (`Audio` or `Video`) for `Apply to all`.
    fn all_unlocked_audio_bearing_clip_ids(&self) -> Vec<u64> {
        self.timeline_clips
            .iter()
            .filter(|c| {
                !self.is_track_locked(c.track_index)
                    && self.media_by_id(c.media_id).is_some_and(|a| {
                        matches!(a.kind, MediaAssetKind::Audio | MediaAssetKind::Video)
                    })
            })
            .map(|c| c.id)
            .collect()
    }

    /// Read-only snapshot of the selected clip(s)' `Audio > Voice changer > Voice filters` state.
    #[must_use]
    pub fn selected_clip_voice_filter_snapshot(&self) -> AudioVoiceFilterSnapshot {
        let sel_ids = self.selected_timeline_clip_ids_effective();
        let Some(primary) = self
            .selected_timeline_clip()
            .or_else(|| sel_ids.first().and_then(|id| self.timeline_clips.iter().find(|c| c.id == *id)))
        else {
            return AudioVoiceFilterSnapshot::default();
        };
        let primary_id = primary.meta.audio_basic.voice_filter_id.clone();
        let primary_p0 = primary.meta.audio_basic.voice_filter_param0.clamp(0.0, 100.0);
        let primary_p1 = primary.meta.audio_basic.voice_filter_param1.clamp(0.0, 100.0);
        let mut id_mixed = false;
        let mut p0_mixed = false;
        let mut p1_mixed = false;
        for cid in &sel_ids {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                if c.meta.audio_basic.voice_filter_id != primary_id {
                    id_mixed = true;
                }
                if (c.meta.audio_basic.voice_filter_param0 - primary_p0).abs() > 0.5 {
                    p0_mixed = true;
                }
                if (c.meta.audio_basic.voice_filter_param1 - primary_p1).abs() > 0.5 {
                    p1_mixed = true;
                }
            }
        }
        let selected_id = if id_mixed { None } else { primary_id };
        let selected_title = selected_id
            .as_deref()
            .and_then(voice_filter_by_id)
            .filter(|p| !p.is_original())
            .map(|p| p.title);
        AudioVoiceFilterSnapshot {
            has_clip: true,
            selected_id,
            selected_title,
            id_mixed,
            param0: primary_p0,
            param1: primary_p1,
            param0_mixed: p0_mixed,
            param1_mixed: p1_mixed,
            apply_to_all_enabled: self.all_unlocked_audio_bearing_clip_ids().len() > 1,
        }
    }

    /// Selects a CapCut 10.0 `Voice filters` preset (`None` / `Some("original")` reverts to `Original`)
    /// on the selected clip(s) — or all unlocked audio-bearing clips when `apply_to_all == true` —
    /// resetting parameter sliders to that preset's exact CapCut defaults in one undoable step.
    pub fn set_selected_clip_voice_filter(
        &mut self,
        filter_id: Option<&str>,
        apply_to_all: bool,
    ) -> bool {
        let normalized_id: Option<String> = match filter_id {
            None | Some("") | Some("original") => None,
            Some(id) => {
                let Some(preset) = voice_filter_by_id(id) else {
                    return false;
                };
                if preset.is_original() {
                    None
                } else {
                    Some(preset.id.to_owned())
                }
            }
        };
        let (def_p0, def_p1) = normalized_id
            .as_deref()
            .and_then(voice_filter_by_id)
            .map_or((100.0, 100.0), |p| {
                (p.default_param_pct(0), p.default_param_pct(1))
            });
        let targets = if apply_to_all {
            self.all_unlocked_audio_bearing_clip_ids()
        } else {
            self.selected_timeline_clip_ids_effective()
        };
        let mut any_change = false;
        for cid in &targets {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                if !self.is_track_locked(c.track_index)
                    && (c.meta.audio_basic.voice_filter_id != normalized_id
                        || (c.meta.audio_basic.voice_filter_param0 - def_p0).abs() > 0.5
                        || (c.meta.audio_basic.voice_filter_param1 - def_p1).abs() > 0.5)
                {
                    any_change = true;
                    break;
                }
            }
        }
        if !any_change {
            return false;
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        for cid in targets {
            let locked = self
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .is_none_or(|c| self.is_track_locked(c.track_index));
            if locked {
                continue;
            }
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == cid) {
                c.meta.audio_basic.voice_filter_id = normalized_id.clone();
                c.meta.audio_basic.voice_filter_param0 = def_p0;
                c.meta.audio_basic.voice_filter_param1 = def_p1;
            }
        }
        true
    }

    /// Updates Voice filter slider slot `0` or `1` (`0.0..=100.0`) on selected clip(s) (or all
    /// unlocked audio-bearing clips when `apply_to_all == true`).
    pub fn set_selected_clip_voice_filter_param(
        &mut self,
        slot: usize,
        value_pct: f32,
        apply_to_all: bool,
        record_undo: bool,
    ) -> bool {
        if slot > 1 || !value_pct.is_finite() {
            return false;
        }
        let clamped = value_pct.clamp(0.0, 100.0).round();
        let targets = if apply_to_all {
            self.all_unlocked_audio_bearing_clip_ids()
        } else {
            self.selected_timeline_clip_ids_effective()
        };
        let mut any_change = false;
        for cid in &targets {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                let cur = if slot == 0 {
                    c.meta.audio_basic.voice_filter_param0
                } else {
                    c.meta.audio_basic.voice_filter_param1
                };
                if !self.is_track_locked(c.track_index) && (cur - clamped).abs() > 0.25 {
                    any_change = true;
                    break;
                }
            }
        }
        if !any_change {
            return false;
        }
        if record_undo {
            self.timeline_undo_stack.push(self.timeline_clips.clone());
            self.timeline_redo_stack.clear();
        }
        for cid in targets {
            let locked = self
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .is_none_or(|c| self.is_track_locked(c.track_index));
            if locked {
                continue;
            }
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == cid) {
                if slot == 0 {
                    c.meta.audio_basic.voice_filter_param0 = clamped;
                } else {
                    c.meta.audio_basic.voice_filter_param1 = clamped;
                }
            }
        }
        true
    }

    /// Resets Voice filter slider slot `0` or `1` back to the active preset's CapCut default
    /// (double-clicking the slider label in `AudioEffectSettingSubView.qml:234`).
    pub fn reset_selected_clip_voice_filter_param(
        &mut self,
        slot: usize,
        apply_to_all: bool,
    ) -> bool {
        let snap = self.selected_clip_voice_filter_snapshot();
        let default_v = snap
            .selected_id
            .as_deref()
            .and_then(voice_filter_by_id)
            .map_or(100.0, |p| p.default_param_pct(slot));
        self.set_selected_clip_voice_filter_param(slot, default_v, apply_to_all, true)
    }

    /// Propagates the primary selected clip's current Voice filter and parameter values to all
    /// unlocked audio-bearing clips (`SoundAudioEffectsSettingSubView.qml:194` `Apply to all`).
    pub fn apply_selected_voice_filter_to_all_clips(&mut self) -> bool {
        let Some(primary) = self.selected_timeline_clip() else {
            return false;
        };
        let fid = primary.meta.audio_basic.voice_filter_id.clone();
        let p0 = primary.meta.audio_basic.voice_filter_param0;
        let p1 = primary.meta.audio_basic.voice_filter_param1;
        let targets = self.all_unlocked_audio_bearing_clip_ids();
        let mut any_change = false;
        for cid in &targets {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                if c.meta.audio_basic.voice_filter_id != fid
                    || (c.meta.audio_basic.voice_filter_param0 - p0).abs() > 0.25
                    || (c.meta.audio_basic.voice_filter_param1 - p1).abs() > 0.25
                {
                    any_change = true;
                    break;
                }
            }
        }
        if !any_change {
            return false;
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        for cid in targets {
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == cid) {
                c.meta.audio_basic.voice_filter_id = fid.clone();
                c.meta.audio_basic.voice_filter_param0 = p0;
                c.meta.audio_basic.voice_filter_param1 = p1;
            }
        }
        true
    }

    /// Read-only snapshot of the selected clip(s)' `Audio > Voice changer > Voice characters` state.
    #[must_use]
    pub fn selected_clip_voice_character_snapshot(&self) -> AudioVoiceFilterSnapshot {
        let sel_ids = self.selected_timeline_clip_ids_effective();
        let Some(primary) = self
            .selected_timeline_clip()
            .or_else(|| sel_ids.first().and_then(|id| self.timeline_clips.iter().find(|c| c.id == *id)))
        else {
            return AudioVoiceFilterSnapshot::default();
        };
        let primary_id = primary.meta.audio_basic.voice_character_id.clone();
        let primary_p0 = primary.meta.audio_basic.voice_character_param0.clamp(0.0, 100.0);
        let primary_p1 = primary.meta.audio_basic.voice_character_param1.clamp(0.0, 100.0);
        let mut id_mixed = false;
        let mut p0_mixed = false;
        let mut p1_mixed = false;
        for cid in &sel_ids {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                if c.meta.audio_basic.voice_character_id != primary_id {
                    id_mixed = true;
                }
                if (c.meta.audio_basic.voice_character_param0 - primary_p0).abs() > 0.5 {
                    p0_mixed = true;
                }
                if (c.meta.audio_basic.voice_character_param1 - primary_p1).abs() > 0.5 {
                    p1_mixed = true;
                }
            }
        }
        let selected_id = if id_mixed { None } else { primary_id };
        let selected_title = selected_id
            .as_deref()
            .and_then(voice_character_by_id)
            .filter(|p| !p.is_original())
            .map(|p| p.title);
        AudioVoiceFilterSnapshot {
            has_clip: true,
            selected_id,
            selected_title,
            id_mixed,
            param0: primary_p0,
            param1: primary_p1,
            param0_mixed: p0_mixed,
            param1_mixed: p1_mixed,
            apply_to_all_enabled: self.all_unlocked_audio_bearing_clip_ids().len() > 1,
        }
    }

    /// Selects a CapCut 10.0 `Voice characters` preset (`None` / `Some("original")` reverts to `Original`)
    /// on the selected clip(s) (or all unlocked audio-bearing clips when `apply_to_all == true`).
    pub fn set_selected_clip_voice_character(
        &mut self,
        char_id: Option<&str>,
        apply_to_all: bool,
    ) -> bool {
        let normalized_id: Option<String> = match char_id {
            None | Some("") | Some("original") => None,
            Some(id) => {
                let Some(preset) = voice_character_by_id(id) else {
                    return false;
                };
                if preset.is_original() {
                    None
                } else {
                    Some(preset.id.to_owned())
                }
            }
        };
        let (def_p0, def_p1) = normalized_id
            .as_deref()
            .and_then(voice_character_by_id)
            .map_or((100.0, 100.0), |p| {
                (p.default_param_pct(0), p.default_param_pct(1))
            });
        let targets = if apply_to_all {
            self.all_unlocked_audio_bearing_clip_ids()
        } else {
            self.selected_timeline_clip_ids_effective()
        };
        let mut any_change = false;
        for cid in &targets {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                if !self.is_track_locked(c.track_index)
                    && (c.meta.audio_basic.voice_character_id != normalized_id
                        || (c.meta.audio_basic.voice_character_param0 - def_p0).abs() > 0.5
                        || (c.meta.audio_basic.voice_character_param1 - def_p1).abs() > 0.5)
                {
                    any_change = true;
                    break;
                }
            }
        }
        if !any_change {
            return false;
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        for cid in targets {
            let locked = self
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .is_none_or(|c| self.is_track_locked(c.track_index));
            if locked {
                continue;
            }
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == cid) {
                c.meta.audio_basic.voice_character_id = normalized_id.clone();
                c.meta.audio_basic.voice_character_param0 = def_p0;
                c.meta.audio_basic.voice_character_param1 = def_p1;
            }
        }
        true
    }

    /// Updates Voice character slider slot `0` or `1` (`0.0..=100.0`, e.g. `Pitch`, `Timbre`, `Strength`).
    pub fn set_selected_clip_voice_character_param(
        &mut self,
        slot: usize,
        value_pct: f32,
        apply_to_all: bool,
        record_undo: bool,
    ) -> bool {
        if slot > 1 || !value_pct.is_finite() {
            return false;
        }
        let clamped = value_pct.clamp(0.0, 100.0).round();
        let targets = if apply_to_all {
            self.all_unlocked_audio_bearing_clip_ids()
        } else {
            self.selected_timeline_clip_ids_effective()
        };
        let mut any_change = false;
        for cid in &targets {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                let cur = if slot == 0 {
                    c.meta.audio_basic.voice_character_param0
                } else {
                    c.meta.audio_basic.voice_character_param1
                };
                if !self.is_track_locked(c.track_index) && (cur - clamped).abs() > 0.25 {
                    any_change = true;
                    break;
                }
            }
        }
        if !any_change {
            return false;
        }
        if record_undo {
            self.timeline_undo_stack.push(self.timeline_clips.clone());
            self.timeline_redo_stack.clear();
        }
        for cid in targets {
            let locked = self
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .is_none_or(|c| self.is_track_locked(c.track_index));
            if locked {
                continue;
            }
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == cid) {
                if slot == 0 {
                    c.meta.audio_basic.voice_character_param0 = clamped;
                } else {
                    c.meta.audio_basic.voice_character_param1 = clamped;
                }
            }
        }
        true
    }

    /// Resets Voice character slider slot `0` or `1` back to the active preset's CapCut default.
    pub fn reset_selected_clip_voice_character_param(
        &mut self,
        slot: usize,
        apply_to_all: bool,
    ) -> bool {
        let snap = self.selected_clip_voice_character_snapshot();
        let default_v = snap
            .selected_id
            .as_deref()
            .and_then(voice_character_by_id)
            .map_or(100.0, |p| p.default_param_pct(slot));
        self.set_selected_clip_voice_character_param(slot, default_v, apply_to_all, true)
    }

    /// Propagates the primary selected clip's `Voice characters` selection & params to all clips.
    pub fn apply_selected_voice_character_to_all_clips(&mut self) -> bool {
        let Some(primary) = self.selected_timeline_clip() else {
            return false;
        };
        let cid_sel = primary.meta.audio_basic.voice_character_id.clone();
        let p0 = primary.meta.audio_basic.voice_character_param0;
        let p1 = primary.meta.audio_basic.voice_character_param1;
        let targets = self.all_unlocked_audio_bearing_clip_ids();
        let mut any_change = false;
        for cid in &targets {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                if c.meta.audio_basic.voice_character_id != cid_sel
                    || (c.meta.audio_basic.voice_character_param0 - p0).abs() > 0.25
                    || (c.meta.audio_basic.voice_character_param1 - p1).abs() > 0.25
                {
                    any_change = true;
                    break;
                }
            }
        }
        if !any_change {
            return false;
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        for cid in targets {
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == cid) {
                c.meta.audio_basic.voice_character_id = cid_sel.clone();
                c.meta.audio_basic.voice_character_param0 = p0;
                c.meta.audio_basic.voice_character_param1 = p1;
            }
        }
        true
    }

    /// Read-only snapshot of the selected clip(s)' `Audio > Voice changer > Speech to song` state.
    #[must_use]
    pub fn selected_clip_speech_to_song_snapshot(&self) -> AudioVoiceFilterSnapshot {
        let sel_ids = self.selected_timeline_clip_ids_effective();
        let Some(primary) = self
            .selected_timeline_clip()
            .or_else(|| sel_ids.first().and_then(|id| self.timeline_clips.iter().find(|c| c.id == *id)))
        else {
            return AudioVoiceFilterSnapshot::default();
        };
        let primary_id = primary.meta.audio_basic.speech_to_song_id.clone();
        let mut id_mixed = false;
        for cid in &sel_ids {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                if c.meta.audio_basic.speech_to_song_id != primary_id {
                    id_mixed = true;
                }
            }
        }
        let selected_id = if id_mixed { None } else { primary_id };
        let selected_title = selected_id
            .as_deref()
            .and_then(speech_to_song_by_id)
            .filter(|p| !p.is_original() && !p.title.is_empty())
            .map(|p| p.title);
        AudioVoiceFilterSnapshot {
            has_clip: true,
            selected_id,
            selected_title,
            id_mixed,
            param0: 100.0,
            param1: 100.0,
            param0_mixed: false,
            param1_mixed: false,
            apply_to_all_enabled: self.all_unlocked_audio_bearing_clip_ids().len() > 1,
        }
    }

    /// Selects a CapCut 10.0 `Speech to song` genre (`None` / `Some("original")` clears to `∅` None).
    pub fn set_selected_clip_speech_to_song(
        &mut self,
        s2s_id: Option<&str>,
        apply_to_all: bool,
    ) -> bool {
        let normalized_id: Option<String> = match s2s_id {
            None | Some("") | Some("original") => None,
            Some(id) => {
                let Some(preset) = speech_to_song_by_id(id) else {
                    return false;
                };
                if preset.is_original() {
                    None
                } else {
                    Some(preset.id.to_owned())
                }
            }
        };
        let targets = if apply_to_all {
            self.all_unlocked_audio_bearing_clip_ids()
        } else {
            self.selected_timeline_clip_ids_effective()
        };
        let mut any_change = false;
        for cid in &targets {
            if let Some(c) = self.timeline_clips.iter().find(|c| c.id == *cid) {
                if !self.is_track_locked(c.track_index)
                    && c.meta.audio_basic.speech_to_song_id != normalized_id
                {
                    any_change = true;
                    break;
                }
            }
        }
        if !any_change {
            return false;
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        for cid in targets {
            let locked = self
                .timeline_clips
                .iter()
                .find(|c| c.id == cid)
                .is_none_or(|c| self.is_track_locked(c.track_index));
            if locked {
                continue;
            }
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == cid) {
                c.meta.audio_basic.speech_to_song_id = normalized_id.clone();
            }
        }
        true
    }

    /// Propagates the primary selected clip's `Speech to song` genre to all unlocked audio-bearing clips.
    pub fn apply_selected_speech_to_song_to_all_clips(&mut self) -> bool {
        let Some(primary) = self.selected_timeline_clip() else {
            return false;
        };
        let sid = primary.meta.audio_basic.speech_to_song_id.clone();
        let targets = self.all_unlocked_audio_bearing_clip_ids();
        if !targets.iter().any(|cid| {
            self.timeline_clips
                .iter()
                .find(|c| c.id == *cid)
                .is_some_and(|c| c.meta.audio_basic.speech_to_song_id != sid)
        }) {
            return false;
        }
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        for cid in targets {
            if let Some(c) = self.timeline_clips.iter_mut().find(|c| c.id == cid) {
                c.meta.audio_basic.speech_to_song_id = sid.clone();
            }
        }
        true
    }
}

/// Read-only snapshot of the selected Timeline clip(s)' `Audio > Voice changer > Voice filters`
/// state (`SoundAudioEffectsSettingSubView.qml` + `AudioEffectSettingSubView.qml`).
#[derive(Debug, Clone, PartialEq)]
pub struct AudioVoiceFilterSnapshot {
    pub has_clip: bool,
    pub selected_id: Option<String>,
    pub selected_title: Option<&'static str>,
    pub id_mixed: bool,
    pub param0: f32,
    pub param1: f32,
    pub param0_mixed: bool,
    pub param1_mixed: bool,
    pub apply_to_all_enabled: bool,
}

impl Default for AudioVoiceFilterSnapshot {
    fn default() -> Self {
        Self {
            has_clip: false,
            selected_id: None,
            selected_title: None,
            id_mixed: false,
            param0: 100.0,
            param1: 100.0,
            param0_mixed: false,
            param1_mixed: false,
            apply_to_all_enabled: false,
        }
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

    #[test]
    fn capcut_10_normalize_loudness_minus_23_lufs_gain_waveform_and_undo() {
        let mut st = make_audio_workspace(40.0);
        let cid = st.selected_timeline_clip().unwrap().id;
        let snap0 = st.selected_clip_audio_basic_snapshot();
        assert!(!snap0.normalize_loudness);
        assert_eq!(snap0.target_loudness_lufs, -23.0);
        assert_eq!(snap0.measured_loudness_lufs, None);

        // Enable `Normalize loudness` and apply measured integrated loudness `-9.0 LUFS`
        // -> exact CapCut `-23 LUFS` normalization delta = `-14.0 dB` while `Volume` stays `0.0dB`.
        assert!(st.set_selected_clip_normalize_loudness(true));
        assert!(st.apply_clip_loudness_measurement(cid, -9.0));
        let snap1 = st.selected_clip_audio_basic_snapshot();
        assert!(snap1.normalize_loudness);
        assert_eq!(snap1.volume_db, 0.0);
        assert_eq!(snap1.measured_loudness_lufs, Some(-9.0));
        assert!((snap1.normalize_gain_db - (-14.0)).abs() < 1e-4);

        let clip = st.selected_timeline_clip().unwrap();
        let expected_linear = 10.0_f32.powf(-14.0 / 20.0);
        assert!((clip.effective_waveform_gain_at(10.0) - expected_linear).abs() < 1e-4);
        assert!((clip.effective_audio_gain_at(10.0) - expected_linear).abs() < 1e-4);

        // Combining Volume = +6.0dB with -14.0dB loudness normalization yields -8.0dB net gain.
        assert!(st.set_selected_clip_volume_db(6.0, true));
        let clip_vol = st.selected_timeline_clip().unwrap();
        let expected_combo = 10.0_f32.powf(-8.0 / 20.0);
        assert!((clip_vol.effective_waveform_gain_at(10.0) - expected_combo).abs() < 1e-3);

        // Unchecking `Basic` resets Volume to 0dB but keeps `Normalize loudness` active independently!
        assert!(st.set_selected_clip_audio_basic_enabled(false));
        let clip_basic_off = st.selected_timeline_clip().unwrap();
        assert!((clip_basic_off.effective_waveform_gain_at(10.0) - expected_linear).abs() < 1e-4);
        assert!(st.set_selected_clip_audio_basic_enabled(true));

        // Unchecking `Normalize loudness` bypasses the -14dB offset immediately; Undo restores it!
        assert!(st.set_selected_clip_normalize_loudness(false));
        let clip_norm_off = st.selected_timeline_clip().unwrap();
        assert_eq!(clip_norm_off.effective_normalize_gain_db(), 0.0);
        assert!(st.undo_timeline());
        assert!(st.selected_clip_audio_basic_snapshot().normalize_loudness);
        assert!((st.selected_timeline_clip().unwrap().effective_normalize_gain_db() - (-14.0)).abs() < 1e-4);
    }

    #[test]
    fn capcut_10_enhance_voice_intensity_snap_signature_filter_and_undo() {
        // Exact CapCut 10.0 `SoundEditSettingSubView.qml:631-639` degree snapping (`0/25/50/75/100`).
        assert_eq!(snap_enhance_voice_intensity(0.0), 0);
        assert_eq!(snap_enhance_voice_intensity(12.4), 0);
        assert_eq!(snap_enhance_voice_intensity(12.5), 25);
        assert_eq!(snap_enhance_voice_intensity(37.4), 25);
        assert_eq!(snap_enhance_voice_intensity(37.5), 50);
        assert_eq!(snap_enhance_voice_intensity(62.4), 50);
        assert_eq!(snap_enhance_voice_intensity(62.5), 75);
        assert_eq!(snap_enhance_voice_intensity(87.4), 75);
        assert_eq!(snap_enhance_voice_intensity(87.5), 100);
        assert_eq!(snap_enhance_voice_intensity(120.0), 100);

        let mut st = make_audio_workspace(40.0);
        let snap0 = st.selected_clip_audio_basic_snapshot();
        assert!(!snap0.enhance_voice);
        assert_eq!(snap0.enhance_voice_intensity, 75);
        assert!(st.selected_timeline_clip().unwrap().active_enhance_voice_filter().is_none());

        // Enable `Enhance voice` -> activates default 75% FFmpeg vocal enhancement chain.
        assert!(st.set_selected_clip_enhance_voice(true));
        let clip_on = st.selected_timeline_clip().unwrap();
        assert!(clip_on.quick_tools.enhance_voice);
        let f75 = clip_on
            .active_enhance_voice_filter()
            .expect("intensity 75 produces vocal filter chain");
        assert!(f75.contains("afftdn="));
        assert!(f75.contains("acompressor="));
        let sig75 = clip_on.enhance_voice_signature("C:/tmp/test.wav");

        // Changing intensity snaps to nearest 25 and invalidates cache signature.
        assert!(st.set_selected_clip_enhance_voice_intensity(41, true));
        assert_eq!(st.selected_clip_audio_basic_snapshot().enhance_voice_intensity, 50);
        let sig50 = st
            .selected_timeline_clip()
            .unwrap()
            .enhance_voice_signature("C:/tmp/test.wav");
        assert_ne!(sig75, sig50);

        // Intensity 0 bypasses filter cleanly while keeping Enhance voice checked.
        assert!(st.set_selected_clip_enhance_voice_intensity(0, true));
        assert_eq!(st.selected_clip_audio_basic_snapshot().enhance_voice_intensity, 0);
        assert!(st.selected_timeline_clip().unwrap().active_enhance_voice_filter().is_none());

        // Reset restores default intensity `75` in one undoable step; Undo restores `0`.
        assert!(st.reset_selected_clip_enhance_voice());
        assert_eq!(st.selected_clip_audio_basic_snapshot().enhance_voice_intensity, 75);
        assert!(st.undo_timeline());
        assert_eq!(st.selected_clip_audio_basic_snapshot().enhance_voice_intensity, 0);
    }

    #[test]
    fn capcut_10_reduce_noise_toggle_multi_clip_mixed_signature_and_undo() {
        let mut st = make_audio_workspace(20.0);
        let mid = st.imported_media[0].id;
        let c1 = st.timeline_clips[0].id;
        let c2 = st
            .add_media_to_timeline_on_track(
                mid,
                22.0,
                1.0,
                crate::track::audio_track_index(0),
                0.0,
                false,
                "20:41:00".to_owned(),
            )
            .expect("second audio clip");
        st.selected_timeline_clip_id = Some(c1);
        st.selected_timeline_clip_ids.clear();

        let snap0 = st.selected_clip_audio_basic_snapshot();
        assert!(!snap0.reduce_noise);
        assert!(!snap0.reduce_noise_mixed);
        assert!(st.selected_timeline_clip().unwrap().active_reduce_noise_filter().is_none());

        // Enable on clip 1 -> activates filter and changes signature when stacked with Enhance voice.
        assert!(st.set_selected_clip_reduce_noise(true));
        let snap1 = st.selected_clip_audio_basic_snapshot();
        assert!(snap1.reduce_noise);
        assert!(!snap1.reduce_noise_mixed);
        assert!(st.selected_timeline_clip().unwrap().active_reduce_noise_filter().is_some());
        let sig_plain = st.selected_timeline_clip().unwrap().reduce_noise_signature("C:/tmp/test.wav");

        assert!(st.set_selected_clip_enhance_voice(true));
        let sig_stacked = st.selected_timeline_clip().unwrap().reduce_noise_signature("C:/tmp/test.wav");
        assert_ne!(sig_plain, sig_stacked, "stacking Enhance voice must invalidate Reduce noise signature");

        // Multi-select clip 1 (ON) + clip 2 (OFF) -> `reduce_noise_mixed == true` ("Not turned on for all clips").
        st.selected_timeline_clip_ids = vec![c1, c2];
        let snap_mix = st.selected_clip_audio_basic_snapshot();
        assert!(snap_mix.reduce_noise_mixed);
        assert!(!snap_mix.reduce_noise);

        // Clicking checkbox turns ON Reduce noise for ALL selected clips atomically; Undo restores mixed state.
        assert!(st.set_selected_clip_reduce_noise(true));
        let snap_all_on = st.selected_clip_audio_basic_snapshot();
        assert!(snap_all_on.reduce_noise);
        assert!(!snap_all_on.reduce_noise_mixed);
        assert!(st.undo_timeline());
        assert!(st.timeline_clips.iter().find(|c| c.id == c1).unwrap().quick_tools.reduce_noise);
        assert!(!st.timeline_clips.iter().find(|c| c.id == c2).unwrap().quick_tools.reduce_noise);
        st.selected_timeline_clip_id = Some(c1);
        st.selected_timeline_clip_ids = vec![c1, c2];
        assert!(st.selected_clip_audio_basic_snapshot().reduce_noise_mixed);
    }

    #[test]
    fn capcut_10_audio_translator_credits_languages_apply_reset_and_undo() {
        use crate::clip::{
            audio_translator_credits_for_duration, audio_translator_source_spec,
            audio_translator_target_spec,
        };

        // Exact CapCut 10.0 `f_084.png`/`f_090.png` credit calculation: 46.7s -> 93 credits!
        assert_eq!(audio_translator_credits_for_duration(46.7), 93);
        assert_eq!(audio_translator_credits_for_duration(0.2), 1);
        assert_eq!(audio_translator_source_spec(0).name, "Detect source language");
        assert_eq!(audio_translator_source_spec(0).code, "auto");
        assert_eq!(audio_translator_target_spec(0).unwrap().name, "Arabic");
        assert_eq!(audio_translator_target_spec(0).unwrap().code, "ar");
        assert_eq!(audio_translator_target_spec(7).unwrap().name, "English");

        let mut st = make_audio_workspace(46.7);
        let cid = st.timeline_clips[0].id;
        let snap0 = st.selected_clip_audio_basic_snapshot();
        assert!(!snap0.audio_translator_enabled);
        assert_eq!(snap0.audio_translator_source_idx, 0);
        assert_eq!(snap0.audio_translator_target_idx, None);
        assert_eq!(snap0.audio_translator_estimated_credits, 93);
        assert!(!snap0.audio_translator_allow_apply);
        assert!(st.selected_timeline_clip().unwrap().audio_translator_signature("C:/a.mp4").is_none());

        // Check `Audio translator` without choosing target language -> Apply still disabled.
        assert!(st.set_selected_clip_audio_translator_enabled(true));
        let snap1 = st.selected_clip_audio_basic_snapshot();
        assert!(snap1.audio_translator_enabled);
        assert!(!snap1.audio_translator_allow_apply);

        // Select target `"Arabic"` (index 0) -> Apply activates!
        assert!(st.set_selected_clip_audio_translator_target(Some(0)));
        let snap2 = st.selected_clip_audio_basic_snapshot();
        assert_eq!(snap2.audio_translator_target_idx, Some(0));
        assert!(snap2.audio_translator_allow_apply);
        let pending_sig = st
            .selected_timeline_clip()
            .unwrap()
            .audio_translator_pending_signature("C:/a.mp4")
            .expect("pending signature");

        // Commit applied -> Apply disables, Timeline pill label = "Arabic", signature matches!
        assert!(st.commit_clip_audio_translator_applied(cid, 0, 0));
        let snap3 = st.selected_clip_audio_basic_snapshot();
        assert!(!snap3.audio_translator_allow_apply);
        assert_eq!(snap3.audio_translator_applied_target_idx, Some(0));
        let clip_applied = st.selected_timeline_clip().unwrap();
        assert_eq!(clip_applied.audio_translator_applied_target_label(), Some("Arabic"));
        assert_eq!(clip_applied.audio_translator_signature("C:/a.mp4"), Some(pending_sig));

        // Changing target language to `"English"` (index 7) re-enables Apply and changes pending sig.
        assert!(st.set_selected_clip_audio_translator_target(Some(7)));
        assert!(st.selected_clip_audio_basic_snapshot().audio_translator_allow_apply);
        assert_ne!(
            st.selected_timeline_clip()
                .unwrap()
                .audio_translator_pending_signature("C:/a.mp4"),
            Some(pending_sig)
        );

        // Unchecking bypasses dubbed signature & Timeline pill immediately.
        assert!(st.set_selected_clip_audio_translator_enabled(false));
        assert!(st.selected_timeline_clip().unwrap().audio_translator_signature("C:/a.mp4").is_none());
        assert_eq!(st.selected_timeline_clip().unwrap().audio_translator_applied_target_label(), None);

        // Re-check and Reset -> clears target & applied state; Undo restores them!
        assert!(st.set_selected_clip_audio_translator_enabled(true));
        assert!(st.reset_selected_clip_audio_translator());
        let snap_rst = st.selected_clip_audio_basic_snapshot();
        assert_eq!(snap_rst.audio_translator_source_idx, 0);
        assert_eq!(snap_rst.audio_translator_target_idx, None);
        assert_eq!(snap_rst.audio_translator_applied_target_idx, None);
        assert!(st.undo_timeline());
        assert_eq!(st.selected_clip_audio_basic_snapshot().audio_translator_target_idx, Some(7));
    }

    #[test]
    fn capcut_10_isolate_voice_toggle_mode_switch_mixed_signature_and_undo() {
        let mut st = make_audio_workspace(39.87);
        let mid = st.imported_media[0].id;
        let c1 = st.timeline_clips[0].id;
        let c2 = st
            .add_media_to_timeline_on_track(
                mid,
                42.0,
                1.0,
                crate::track::audio_track_index(0),
                0.0,
                false,
                "20:42:00".to_owned(),
            )
            .expect("second audio clip");
        st.selected_timeline_clip_id = Some(c1);
        st.selected_timeline_clip_ids.clear();

        let snap0 = st.selected_clip_audio_basic_snapshot();
        assert!(!snap0.isolate_voice);
        assert!(snap0.isolate_voice_keep);
        assert!(!snap0.isolate_voice_mixed);
        assert!(!snap0.isolate_voice_mode_mixed);
        assert!(st.selected_timeline_clip().unwrap().isolate_voice_signature("C:/a.wav").is_none());
        assert!(st.selected_timeline_clip().unwrap().active_isolate_voice_fallback_filter().is_none());

        // Check `Isolate voice` -> defaults to `Keep vocal` (`vocal_isolation_keep == true`).
        assert!(st.set_selected_clip_isolate_voice(true));
        let snap1 = st.selected_clip_audio_basic_snapshot();
        assert!(snap1.isolate_voice);
        assert!(snap1.isolate_voice_keep);
        let clip_keep = st.selected_timeline_clip().unwrap();
        let stem_sig_keep = clip_keep.isolate_voice_stem_signature("C:/a.wav");
        let mode_sig_keep = clip_keep.isolate_voice_signature("C:/a.wav").expect("keep sig");
        assert_eq!(
            clip_keep.active_isolate_voice_fallback_filter(),
            Some(crate::clip::ISOLATE_VOICE_KEEP_FFMPEG_FALLBACK_AF)
        );

        // Switch mode to `Remove vocal` -> stem signature stays IDENTICAL (instant stem cache reuse!)
        // while mode signature switches cleanly.
        assert!(st.set_selected_clip_isolate_voice_keep(false));
        let clip_rem = st.selected_timeline_clip().unwrap();
        assert!(!clip_rem.quick_tools.vocal_isolation_keep);
        assert_eq!(clip_rem.isolate_voice_stem_signature("C:/a.wav"), stem_sig_keep);
        let mode_sig_rem = clip_rem.isolate_voice_signature("C:/a.wav").expect("remove sig");
        assert_ne!(mode_sig_keep, mode_sig_rem);
        assert_eq!(
            clip_rem.active_isolate_voice_fallback_filter(),
            Some(crate::clip::ISOLATE_VOICE_REMOVE_FFMPEG_FALLBACK_AF)
        );

        // Multi-select clip 1 (ON, Remove) + clip 2 (OFF) -> `isolate_voice_mixed == true`.
        st.selected_timeline_clip_ids = vec![c1, c2];
        let snap_mix = st.selected_clip_audio_basic_snapshot();
        assert!(snap_mix.isolate_voice_mixed);
        assert!(!snap_mix.isolate_voice);

        // Turning ON applies to both clips; since c1=Remove and c2=Keep, `isolate_voice_mode_mixed == true`.
        assert!(st.set_selected_clip_isolate_voice(true));
        let snap_mode_mix = st.selected_clip_audio_basic_snapshot();
        assert!(snap_mode_mix.isolate_voice);
        assert!(!snap_mode_mix.isolate_voice_mixed);
        assert!(snap_mode_mix.isolate_voice_mode_mixed);

        // Switching mode to Keep vocal unifies both clips and Undo restores per-clip prior state.
        assert!(st.set_selected_clip_isolate_voice_keep(true));
        let snap_unified = st.selected_clip_audio_basic_snapshot();
        assert!(snap_unified.isolate_voice_keep);
        assert!(!snap_unified.isolate_voice_mode_mixed);

        assert!(st.undo_timeline());
        assert!(!st.timeline_clips.iter().find(|c| c.id == c1).unwrap().quick_tools.vocal_isolation_keep);
        assert!(st.timeline_clips.iter().find(|c| c.id == c2).unwrap().quick_tools.vocal_isolation_keep);
    }

    #[test]
    fn capcut_10_fill_channel_toggle_mode_mixed_reset_split_and_undo() {
        let mut st = make_audio_workspace(20.0);
        let mid = st.imported_media[0].id;
        let c1 = st.timeline_clips[0].id;
        let c2 = st
            .add_media_to_timeline_on_track(
                mid,
                22.0,
                1.0,
                crate::track::audio_track_index(0),
                0.0,
                false,
                "20:43:00".to_owned(),
            )
            .expect("second clip");
        st.selected_timeline_clip_id = Some(c1);
        st.selected_timeline_clip_ids.clear();

        let snap0 = st.selected_clip_audio_basic_snapshot();
        assert!(!snap0.fill_channel_enabled);
        assert_eq!(snap0.fill_channel_mode, AudioFillChannelMode::None);
        assert!(!snap0.fill_channel_mixed);
        assert!(!snap0.fill_channel_mode_mixed);
        assert_eq!(
            st.selected_timeline_clip().unwrap().effective_fill_channel_mode(),
            AudioFillChannelMode::None
        );

        // Enable Fill channel and choose `Fill right with left`.
        assert!(st.set_selected_clip_fill_channel_enabled(true));
        assert!(st.set_selected_clip_fill_channel_mode(AudioFillChannelMode::FillRightWithLeft));
        let clip_on = st.selected_timeline_clip().unwrap();
        assert_eq!(clip_on.effective_fill_channel_mode(), AudioFillChannelMode::FillRightWithLeft);
        assert_eq!(clip_on.active_fill_channel_filter(), Some("pan=stereo|c0=c0|c1=c0"));

        // Split inheritance preserves fill_channel_enabled & fill_channel_mode cleanly.
        let right_meta = clip_on.meta.clone_for_split();
        assert!(right_meta.audio_basic.fill_channel_enabled);
        assert_eq!(right_meta.audio_basic.fill_channel_mode, AudioFillChannelMode::FillRightWithLeft);

        // Unchecking bypasses effective mode back to None while preserving selected dropdown mode.
        assert!(st.set_selected_clip_fill_channel_enabled(false));
        assert_eq!(
            st.selected_timeline_clip().unwrap().effective_fill_channel_mode(),
            AudioFillChannelMode::None
        );
        assert_eq!(st.selected_timeline_clip().unwrap().active_fill_channel_filter(), None);
        assert!(st.set_selected_clip_fill_channel_enabled(true));

        // Multi-select clip 1 (ON, FillRightWithLeft) + clip 2 (OFF) -> mixed!
        st.selected_timeline_clip_ids = vec![c1, c2];
        let snap_mix = st.selected_clip_audio_basic_snapshot();
        assert!(snap_mix.fill_channel_mixed);
        assert!(!snap_mix.fill_channel_enabled);
        assert!(snap_mix.fill_channel_mode_mixed);

        // Turn ON across both clips -> c1=FillRightWithLeft, c2=None -> mode_mixed == true!
        assert!(st.set_selected_clip_fill_channel_enabled(true));
        let snap_mode_mix = st.selected_clip_audio_basic_snapshot();
        assert!(snap_mode_mix.fill_channel_enabled);
        assert!(!snap_mode_mix.fill_channel_mixed);
        assert!(snap_mode_mix.fill_channel_mode_mixed);

        // Reset restores `AudioFillChannelMode::None` across all selected clips; Undo restores prior mode!
        assert!(st.reset_selected_clip_fill_channel());
        let snap_rst = st.selected_clip_audio_basic_snapshot();
        assert_eq!(snap_rst.fill_channel_mode, AudioFillChannelMode::None);
        assert!(!snap_rst.fill_channel_mode_mixed);
        assert!(st.undo_timeline());
        assert_eq!(
            st.timeline_clips.iter().find(|c| c.id == c1).unwrap().meta.audio_basic.fill_channel_mode,
            AudioFillChannelMode::FillRightWithLeft
        );
    }

    #[test]
    fn capcut_10_audio_speed_duration_pitch_split_mixed_reset_and_undo() {
        let mut st = make_audio_workspace(39.9);
        let snap0 = st.selected_clip_audio_speed_snapshot();
        assert!(snap0.has_clip);
        assert_eq!(snap0.speed_rate, 1.0);
        assert!((snap0.source_duration_secs - 39.9).abs() < 1e-4);
        assert!((snap0.target_duration_secs - 39.9).abs() < 1e-4);
        assert!(!snap0.change_audio_pitch);
        assert_eq!(st.selected_timeline_clip().unwrap().active_audio_speed_filter(48_000), None);

        // 1. Set speed to 2.00x -> source span stays 39.9s, timeline duration halves to 19.95s!
        assert!(st.set_selected_clip_speed_rate(2.0, true));
        let snap2 = st.selected_clip_audio_speed_snapshot();
        assert_eq!(snap2.speed_rate, 2.0);
        assert!((snap2.source_duration_secs - 39.9).abs() < 1e-4);
        assert!((snap2.target_duration_secs - 19.95).abs() < 1e-3);
        assert!((st.selected_timeline_clip().unwrap().end_secs() - 19.95).abs() < 1e-3);
        assert_eq!(
            st.selected_timeline_clip().unwrap().active_audio_speed_filter(48_000).as_deref(),
            Some("atempo=2.00000")
        );

        // 2. Toggle `Change audio pitch` ON -> switches FFmpeg filter to pitch-shifting `asetrate`.
        assert!(st.set_selected_clip_change_audio_pitch(true));
        assert!(st.selected_clip_audio_speed_snapshot().change_audio_pitch);
        assert_eq!(
            st.selected_timeline_clip().unwrap().active_audio_speed_filter(48_000).as_deref(),
            Some("asetrate=96000.0,aresample=48000")
        );

        // 3. Split sped-up clip at playhead `t = 10.0s` -> source splits at `20.0s`, preserving speed & pitch!
        st.timeline_playhead_secs = 10.0;
        assert!(st.split_selected_timeline_clip());
        assert_eq!(st.timeline_clips.len(), 2);
        let left = &st.timeline_clips[0];
        let right = &st.timeline_clips[1];
        assert!((left.trim_out_secs - 20.0).abs() < 1e-3);
        assert!((right.trim_in_secs - 20.0).abs() < 1e-3);
        assert!((left.duration_secs() - 10.0).abs() < 1e-3);
        assert!((right.duration_secs() - 9.95).abs() < 1e-3);
        assert_eq!(right.meta.speed_rate, 2.0);
        assert!(right.meta.audio_basic.change_audio_pitch);
        assert!(st.undo_timeline());
        assert_eq!(st.timeline_clips.len(), 1);

        // 4. Setting target duration to `79.8s` solves `speed = 0.50x`.
        assert!(st.set_selected_clip_target_duration(79.8, true));
        let snap_half = st.selected_clip_audio_speed_snapshot();
        assert_eq!(snap_half.speed_rate, 0.5);
        assert!((snap_half.target_duration_secs - 79.8).abs() < 1e-2);

        // 5. Reset restores `1.00x`, `39.9s`, and `change_audio_pitch = false` in one undoable step!
        assert!(st.reset_selected_clip_speed());
        let snap_rst = st.selected_clip_audio_speed_snapshot();
        assert_eq!(snap_rst.speed_rate, 1.0);
        assert!((snap_rst.target_duration_secs - 39.9).abs() < 1e-4);
        assert!(!snap_rst.change_audio_pitch);
        assert!(st.undo_timeline());
        assert_eq!(st.selected_clip_audio_speed_snapshot().speed_rate, 0.5);
        assert!(st.selected_clip_audio_speed_snapshot().change_audio_pitch);
    }

    #[test]
    fn capcut_10_voice_filter_selection_params_apply_to_all_split_and_undo() {
        use capcut_core::editor::voice_filter_by_title;

        let mut st = make_audio_workspace(20.0);
        let snap0 = st.selected_clip_voice_filter_snapshot();
        assert!(snap0.has_clip);
        assert_eq!(snap0.selected_id, None);
        assert_eq!(snap0.selected_title, None);
        assert!(!snap0.apply_to_all_enabled);

        // 1. Select `Echo` -> defaults to CapCut `Quantity=80`, `Strength=76`, and emits FFmpeg filter.
        let echo = voice_filter_by_title("Echo").expect("Echo preset");
        assert!(st.set_selected_clip_voice_filter(Some(echo.id), false));
        let snap_e = st.selected_clip_voice_filter_snapshot();
        assert_eq!(snap_e.selected_id.as_deref(), Some(echo.id));
        assert_eq!(snap_e.selected_title, Some("Echo"));
        assert_eq!(snap_e.param0, 80.0);
        assert_eq!(snap_e.param1, 76.0);
        assert_eq!(st.selected_timeline_clip().unwrap().active_voice_filter_title(), Some("Echo"));
        assert!(st.selected_timeline_clip().unwrap().active_voice_filter_ffmpeg(44_100).is_some());

        // 2. Edit parameter slot 1 (`Strength`) -> 40%, then double-click reset restores 76%.
        assert!(st.set_selected_clip_voice_filter_param(1, 40.0, false, true));
        assert_eq!(st.selected_clip_voice_filter_snapshot().param1, 40.0);
        assert!(st.reset_selected_clip_voice_filter_param(1, false));
        assert_eq!(st.selected_clip_voice_filter_snapshot().param1, 76.0);

        // 3. Split clip -> both halves inherit `Echo` and exact param values!
        st.timeline_playhead_secs = 8.0;
        assert!(st.split_selected_timeline_clip());
        assert_eq!(st.timeline_clips.len(), 2);
        assert_eq!(st.timeline_clips[1].active_voice_filter_title(), Some("Echo"));
        assert!(st.selected_clip_voice_filter_snapshot().apply_to_all_enabled);

        // 4. Select `Left Ear` with `Apply to all = true` -> updates BOTH clips atomically; Undo reverts both!
        let left_ear = voice_filter_by_title("Left Ear").expect("Left Ear preset");
        assert!(st.set_selected_clip_voice_filter(Some(left_ear.id), true));
        assert!(st.timeline_clips.iter().all(|c| c.active_voice_filter_title() == Some("Left Ear")));
        assert!(st.undo_timeline());
        assert!(st.timeline_clips.iter().all(|c| c.active_voice_filter_title() == Some("Echo")));

        // 5. Revert to `Original` (`None`) clears filter & badge cleanly.
        assert!(st.set_selected_clip_voice_filter(None, true));
        assert!(st.timeline_clips.iter().all(|c| c.active_voice_filter_title().is_none()));
        assert!(st.selected_timeline_clip().unwrap().active_voice_filter_ffmpeg(44_100).is_none());
    }

    #[test]
    fn capcut_10_voice_character_and_speech_to_song_ops_split_apply_all_and_undo() {
        use capcut_core::editor::{speech_to_song_by_title, voice_character_by_title};

        let mut st = make_audio_workspace(24.0);

        // 1. Select `Chipmunk` Voice character -> Pitch=50, Timbre=50, badge & unified DSP chain active.
        let chip = voice_character_by_title("Chipmunk").expect("Chipmunk");
        assert!(st.set_selected_clip_voice_character(Some(chip.id), false));
        let snap_c = st.selected_clip_voice_character_snapshot();
        assert_eq!(snap_c.selected_title, Some("Chipmunk"));
        assert_eq!(snap_c.param0, 50.0);
        assert_eq!(snap_c.param1, 50.0);
        assert_eq!(
            st.selected_timeline_clip().unwrap().active_voice_changer_badge_label().as_deref(),
            Some("Voice characters Chipmunk")
        );
        assert!(st.selected_timeline_clip().unwrap().active_voice_changer_ffmpeg(44_100).is_some());

        // Adjust Timbre -> 80, reset -> 50.
        assert!(st.set_selected_clip_voice_character_param(1, 80.0, false, true));
        assert_eq!(st.selected_clip_voice_character_snapshot().param1, 80.0);
        assert!(st.reset_selected_clip_voice_character_param(1, false));
        assert_eq!(st.selected_clip_voice_character_snapshot().param1, 50.0);

        // 2. Select `Hip-Hop` Speech to song alongside split + Apply to all + Undo.
        let hh = speech_to_song_by_title("Hip-Hop").expect("Hip-Hop");
        assert!(st.set_selected_clip_speech_to_song(Some(hh.id), false));
        assert_eq!(st.selected_clip_speech_to_song_snapshot().selected_title, Some("Hip-Hop"));

        st.timeline_playhead_secs = 10.0;
        assert!(st.split_selected_timeline_clip());
        assert_eq!(st.timeline_clips.len(), 2);
        assert_eq!(st.timeline_clips[1].active_voice_character_title(), Some("Chipmunk"));
        assert_eq!(st.timeline_clips[1].active_speech_to_song_title(), Some("Hip-Hop"));

        let jazz = speech_to_song_by_title("Jazz").expect("Jazz");
        assert!(st.set_selected_clip_speech_to_song(Some(jazz.id), true));
        assert!(st.timeline_clips.iter().all(|c| c.active_speech_to_song_title() == Some("Jazz")));
        assert!(st.undo_timeline());
        assert!(st.timeline_clips.iter().all(|c| c.active_speech_to_song_title() == Some("Hip-Hop")));

        // Clear character & s2s back to Original / None.
        assert!(st.set_selected_clip_voice_character(None, true));
        assert!(st.set_selected_clip_speech_to_song(None, true));
        assert!(st.selected_timeline_clip().unwrap().active_voice_changer_ffmpeg(44_100).is_none());
        assert_eq!(st.selected_timeline_clip().unwrap().active_voice_changer_badge_label(), None);
    }
}
