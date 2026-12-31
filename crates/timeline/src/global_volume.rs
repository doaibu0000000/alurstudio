//! CapCut `10.2.0.4372` `Project > Global edits > Make volume consistent`
//! (`FunctionAssistantLoudnessNormalizeView.qml` & `FunctionAssistantLoudnessNormalizeViewModel`
//! in `VECreator.dll @ 0x183eb0070..0x183eb55e3`) domain state machine and atomic Undo/Redo ops.
//!
//! Verified via REA against CapCut `10.2.0.4372`:
//! - Eligible clips: unlocked `Audio` clips and unlocked `Video` clips with active audio
//!   (`!clip.quick_tools.audio_extracted`). Photo clips, text/captions, locked tracks, and
//!   audio-extracted video clips are skipped.
//! - Applying enables BOTH `Normalize loudness` (`BatchEnableLoudness`, target `-23 LUFS` EBU R128)
//!   and `Reduce noise` (`VIDEO_REALTIME_DENOISE` / `AUDIO_REALTIME_DENOISE`) across all eligible
//!   clips missing either effect in one atomic Undo step, while recording which clip IDs were
//!   auto-applied into `global_volume_loudness_auto_ids` and `global_volume_denoise_auto_ids`.
//! - Confirming `"Remove audio adjustments?"` removes ONLY loudness normalization and noise
//!   reduction that were applied automatically (preserving manually pre-enabled per-clip flags),
//!   falling back to disabling all eligible clips when no auto-ID list was recorded (e.g. after
//!   restoring via Undo or loading a legacy draft).

use capcut_core::editor::MediaAssetKind;

use crate::clip::{LOUDNESS_GAIN_MAX_DB, LOUDNESS_GAIN_MIN_DB, TimelineClip};
use crate::workspace::EditorWorkspaceState;

/// CapCut `10.2.0.4372` `Resources/po/en.po` copy for `Project > Global edits > Make volume consistent`.
pub const GLOBAL_VOLUME_TITLE: &str = "Make volume consistent";
pub const GLOBAL_VOLUME_PROGRESS_PREFIX: &str = "Making volume consistent... ";
pub const GLOBAL_VOLUME_HOVERTIP: &str = "Adjust all clips to the same loudness in one click";
pub const GLOBAL_VOLUME_UNDO_TITLE: &str = "Remove audio adjustments?";
pub const GLOBAL_VOLUME_UNDO_BODY: &str =
    "Loudness normalization and noise reduction that were applied automatically will be removed.";
pub const GLOBAL_VOLUME_UNDO_CONFIRM: &str = "Remove";
pub const GLOBAL_VOLUME_UNDO_CANCEL: &str = "Cancel";
pub const GLOBAL_VOLUME_FAILED_PREFIX: &str = "Couldn't apply to some clips. ";
pub const GLOBAL_VOLUME_FAILED_RETRY: &str = "Retry";
pub const GLOBAL_VOLUME_FAILED_SUFFIX: &str = ".";

/// Formats CapCut's exact live progress label (`pc_recommend_volume_consistent_progress`:
/// `"Making volume consistent... %1%"` with `progress.toFixed(1)`).
#[must_use]
pub fn format_global_volume_progress_title(progress_pct: f32) -> String {
    let clamped = if progress_pct.is_finite() {
        progress_pct.clamp(0.0, 100.0)
    } else {
        0.0
    };
    format!("{GLOBAL_VOLUME_PROGRESS_PREFIX}{clamped:.1}%")
}

/// Derived CapCut `10.2.0.4372` `FunctionAssistantLoudnessNormalizeViewModel` state for
/// `Project > Global edits > Make volume consistent` (`FunctionAssistantLoudnessNormalizeView.qml`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlobalVolumeConsistentSummary {
    /// Total eligible unlocked audio-bearing clips (`Audio` + `Video` with audio).
    pub eligible_clip_count: usize,
    /// Eligible clips with `quick_tools.normalize_loudness == true`.
    pub loudness_enabled_count: usize,
    /// Eligible clips with `quick_tools.reduce_noise == true`.
    pub denoise_enabled_count: usize,
    /// Eligible clips with BOTH `normalize_loudness == true` and `reduce_noise == true`.
    pub fully_applied_count: usize,
    /// Eligible clips with at least one of `normalize_loudness` or `reduce_noise` enabled.
    pub any_enabled_count: usize,
    /// `viewModel.disable`: true when no eligible audio-bearing clips exist on the timeline.
    pub is_disabled: bool,
    /// `viewModel.checked`: true when all eligible clips have both effects enabled, or global
    /// volume consistency was applied and at least one eligible clip remains enabled.
    pub is_checked: bool,
    /// `viewModel.mix`: true when checked and at least one eligible clip lacks either effect.
    pub is_mix: bool,
    /// `viewModel.modified`: true when global volume consistency was applied and new/unapplied
    /// eligible clips exist (`"Project has been modified. Apply"` banner).
    pub is_modified: bool,
}

impl GlobalVolumeConsistentSummary {
    /// Exact `FunctionAssistantPanelGroup.qml:155-162` checkbox tooltip string.
    #[must_use]
    pub fn checkbox_tooltip(&self) -> &'static str {
        if self.is_disabled {
            crate::auto_adjust::GLOBAL_AUTO_ADJUST_TOOLTIP_DISABLED
        } else if self.is_mix {
            crate::auto_adjust::GLOBAL_AUTO_ADJUST_TOOLTIP_APPLY
        } else if self.is_checked {
            crate::auto_adjust::GLOBAL_AUTO_ADJUST_TOOLTIP_REMOVE
        } else {
            crate::auto_adjust::GLOBAL_AUTO_ADJUST_TOOLTIP_APPLY
        }
    }

    /// `FunctionAssistantLoudnessNormalizeView.qml:14`:
    /// `(viewModel.checked && progress < 100) ? "Making volume consistent... XX.X%" : "Make volume consistent"`.
    #[must_use]
    pub fn title_for_progress(&self, progress_pct: f32) -> String {
        if self.is_checked && progress_pct.is_finite() && progress_pct < 100.0 {
            format_global_volume_progress_title(progress_pct)
        } else {
            GLOBAL_VOLUME_TITLE.to_owned()
        }
    }

    /// `FunctionAssistantLoudnessNormalizeView.qml:17`:
    /// `showModified: viewModel.checked && (viewModel.modified || viewModel.failed) && (progress >= 100)`.
    #[must_use]
    pub fn show_modified(&self, progress_pct: f32, has_failed: bool) -> bool {
        self.is_checked
            && (self.is_modified || has_failed)
            && (!progress_pct.is_finite() || progress_pct >= 100.0)
    }

    /// `VECreator.dll @ 0x183eb37e2..0x183eb3b38`: clicking the checkbox opens the
    /// `"Remove audio adjustments?"` confirmation dialog only when checked and not in mix state.
    #[must_use]
    pub fn needs_remove_confirmation(&self) -> bool {
        !self.is_disabled && !self.is_mix && self.is_checked
    }
}

fn union_sorted_ids(dst: &mut Vec<u64>, added: &[u64]) {
    dst.extend_from_slice(added);
    dst.sort_unstable();
    dst.dedup();
}

impl EditorWorkspaceState {
    /// Returns `true` if `clip` is eligible for CapCut `10.2.0.4372`
    /// `Project > Global edits > Make volume consistent` (`VECreator.dll @ 0x183eb1370`):
    /// unlocked track + `Audio` clip or `Video` clip whose audio has not been detached.
    #[must_use]
    pub fn is_global_volume_consistent_eligible(&self, clip: &TimelineClip) -> bool {
        if self.is_track_locked(clip.track_index) {
            return false;
        }
        match self.effective_clip_kind(clip) {
            Some(MediaAssetKind::Audio) => true,
            Some(MediaAssetKind::Video) => !clip.quick_tools.audio_extracted,
            _ => false,
        }
    }

    /// Computes CapCut `10.2.0.4372` `FunctionAssistantLoudnessNormalizeViewModel` state across all
    /// unlocked audio-bearing clips on the active timeline.
    #[must_use]
    pub fn global_volume_consistent_summary(&self) -> GlobalVolumeConsistentSummary {
        let mut eligible_clip_count = 0usize;
        let mut loudness_enabled_count = 0usize;
        let mut denoise_enabled_count = 0usize;
        let mut fully_applied_count = 0usize;
        let mut any_enabled_count = 0usize;

        for clip in &self.timeline_clips {
            if !self.is_global_volume_consistent_eligible(clip) {
                continue;
            }
            eligible_clip_count += 1;
            let has_loud = clip.quick_tools.normalize_loudness;
            let has_dn = clip.quick_tools.reduce_noise;
            if has_loud {
                loudness_enabled_count += 1;
            }
            if has_dn {
                denoise_enabled_count += 1;
            }
            if has_loud && has_dn {
                fully_applied_count += 1;
            }
            if has_loud || has_dn {
                any_enabled_count += 1;
            }
        }

        let is_disabled = eligible_clip_count == 0;
        let all_fully_applied =
            eligible_clip_count > 0 && fully_applied_count == eligible_clip_count;
        let has_unapplied = eligible_clip_count > 0 && fully_applied_count < eligible_clip_count;
        let is_modified = self.global_edits[2] && has_unapplied && any_enabled_count > 0;
        let is_checked = all_fully_applied || is_modified;
        let is_mix = is_checked && has_unapplied;

        GlobalVolumeConsistentSummary {
            eligible_clip_count,
            loudness_enabled_count,
            denoise_enabled_count,
            fully_applied_count,
            any_enabled_count,
            is_disabled,
            is_checked,
            is_mix,
            is_modified,
        }
    }

    /// CapCut `10.2.0.4372` `FunctionAssistantLoudnessNormalizeViewModel::clickApplyToAll` /
    /// `applyComboAction(vec1, vec2, true)` (`VECreator.dll @ 0x183eb0070`, `0x183eb27d0`):
    /// enables `Normalize loudness` (`-23 LUFS`) and `Reduce noise` on every unlocked
    /// audio-bearing clip missing either effect in one atomic Undo step, and records the
    /// newly auto-applied clip IDs for selective removal.
    pub fn apply_global_volume_consistent(&mut self) -> bool {
        let mut loudness_targets = Vec::new();
        let mut denoise_targets = Vec::new();
        for clip in &self.timeline_clips {
            if !self.is_global_volume_consistent_eligible(clip) {
                continue;
            }
            if !clip.quick_tools.normalize_loudness {
                loudness_targets.push(clip.id);
            }
            if !clip.quick_tools.reduce_noise {
                denoise_targets.push(clip.id);
            }
        }
        if loudness_targets.is_empty() && denoise_targets.is_empty() {
            return false;
        }

        let prev = self.timeline_clips.clone();
        for clip in &mut self.timeline_clips {
            if loudness_targets.contains(&clip.id) {
                clip.quick_tools.normalize_loudness = true;
                if let Some(measured) = clip.meta.audio_basic.measured_loudness_lufs {
                    let target = clip.meta.audio_basic.target_loudness_lufs;
                    clip.meta.audio_basic.normalize_gain_db =
                        (target - measured).clamp(LOUDNESS_GAIN_MIN_DB, LOUDNESS_GAIN_MAX_DB);
                }
            }
            if denoise_targets.contains(&clip.id) {
                clip.quick_tools.reduce_noise = true;
            }
        }

        union_sorted_ids(&mut self.global_volume_loudness_auto_ids, &loudness_targets);
        union_sorted_ids(&mut self.global_volume_denoise_auto_ids, &denoise_targets);
        self.global_edits[2] = true;

        let changed = self.timeline_clips != prev;
        if changed {
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// CapCut `10.2.0.4372` `FunctionAssistantLoudnessNormalizeViewModel` remove callback
    /// (`VECreator.dll @ 0x183eb17d0`, `applyComboAction(auto_loud, auto_denoise, false)`):
    /// disables automatically applied `Normalize loudness` and `Reduce noise` adjustments across
    /// unlocked eligible clips in one atomic Undo step (invoked after confirming
    /// `"Remove audio adjustments?"`).
    pub fn remove_global_volume_consistent(&mut self) -> bool {
        // Prune auto-applied IDs for clips that were deleted since applying.
        let live_ids: Vec<u64> = self.timeline_clips.iter().map(|c| c.id).collect();
        self.global_volume_loudness_auto_ids
            .retain(|id| live_ids.contains(id));
        self.global_volume_denoise_auto_ids
            .retain(|id| live_ids.contains(id));

        let use_fallback_all = self.global_volume_loudness_auto_ids.is_empty()
            && self.global_volume_denoise_auto_ids.is_empty();
        let prev = self.timeline_clips.clone();

        for idx in 0..self.timeline_clips.len() {
            if !self.is_global_volume_consistent_eligible(&self.timeline_clips[idx]) {
                continue;
            }
            let cid = self.timeline_clips[idx].id;
            if use_fallback_all || self.global_volume_loudness_auto_ids.contains(&cid) {
                self.timeline_clips[idx].quick_tools.normalize_loudness = false;
            }
            if use_fallback_all || self.global_volume_denoise_auto_ids.contains(&cid) {
                self.timeline_clips[idx].quick_tools.reduce_noise = false;
            }
        }

        self.global_volume_loudness_auto_ids.clear();
        self.global_volume_denoise_auto_ids.clear();
        self.global_edits[2] = false;

        let changed = self.timeline_clips != prev;
        if changed {
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// Synchronizes `global_edits[2]` and auto-applied ID lists after a manual `Audio > Basic`
    /// disable so `Make volume consistent` clears automatically when no eligible clip retains
    /// loudness normalization or noise reduction.
    pub(crate) fn sync_global_volume_flag_after_manual_disable(&mut self) {
        let any_active = self.timeline_clips.iter().any(|c| {
            self.is_global_volume_consistent_eligible(c)
                && (c.quick_tools.normalize_loudness || c.quick_tools.reduce_noise)
        });
        if !any_active {
            self.global_edits[2] = false;
            self.global_volume_loudness_auto_ids.clear();
            self.global_volume_denoise_auto_ids.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add_test_media(
        ws: &mut EditorWorkspaceState,
        name: &str,
        kind: MediaAssetKind,
    ) -> u64 {
        let (mid, _) = ws.upsert_imported_media(
            format!("C:/Media/{name}"),
            name.to_owned(),
            kind,
            4.0,
            if kind == MediaAssetKind::Audio { 0 } else { 1280 },
            if kind == MediaAssetKind::Audio { 0 } else { 720 },
            if kind == MediaAssetKind::Video { 30.0 } else { 0.0 },
            "12:00:00".to_owned(),
        );
        mid
    }

    #[test]
    fn eligibility_skips_photos_locked_tracks_and_extracted_audio_videos() {
        let mut ws = EditorWorkspaceState::new_project("VolElig", "C:/Projects");
        let photo = add_test_media(&mut ws, "still.png", MediaAssetKind::Photo);
        let vid = add_test_media(&mut ws, "talk.mp4", MediaAssetKind::Video);
        let aud = add_test_media(&mut ws, "voice.wav", MediaAssetKind::Audio);

        let _p1 = ws
            .add_media_to_timeline(photo, 0.0, 4.0, "12:00:00".to_owned())
            .unwrap();
        let sum = ws.global_volume_consistent_summary();
        assert!(sum.is_disabled);
        assert_eq!(sum.eligible_clip_count, 0);
        assert_eq!(sum.checkbox_tooltip(), "No further improvements needed");
        assert!(!ws.apply_global_volume_consistent());

        let v1 = ws
            .add_media_to_timeline(vid, 4.0, 4.0, "12:00:00".to_owned())
            .unwrap();
        let a1 = ws
            .add_media_to_timeline(aud, 0.0, 4.0, "12:00:00".to_owned())
            .unwrap();
        assert_eq!(ws.global_volume_consistent_summary().eligible_clip_count, 2);

        // Detaching audio from v1 makes v1 ineligible while audio clip a1 stays eligible.
        ws.timeline_clips
            .iter_mut()
            .find(|c| c.id == v1)
            .unwrap()
            .quick_tools
            .audio_extracted = true;
        assert_eq!(ws.global_volume_consistent_summary().eligible_clip_count, 1);

        // Locking audio track skips a1 too -> disabled again.
        let a1_track = ws
            .timeline_clips
            .iter()
            .find(|c| c.id == a1)
            .unwrap()
            .track_index;
        ws.toggle_track_locked(a1_track);
        assert!(ws.global_volume_consistent_summary().is_disabled);
    }

    #[test]
    fn apply_modified_selective_remove_and_atomic_undo_match_capcut_10_2() {
        let mut ws = EditorWorkspaceState::new_project("VolFlow", "C:/Projects");
        let vid = add_test_media(&mut ws, "clip1.mp4", MediaAssetKind::Video);
        let aud = add_test_media(&mut ws, "clip2.wav", MediaAssetKind::Audio);
        let c1 = ws
            .add_media_to_timeline(vid, 0.0, 4.0, "12:00:00".to_owned())
            .unwrap();

        // Pre-enable Reduce noise manually on c1 and seed a cached LUFS measurement.
        {
            let clip = ws.timeline_clips.iter_mut().find(|c| c.id == c1).unwrap();
            clip.quick_tools.reduce_noise = true;
            clip.meta.audio_basic.measured_loudness_lufs = Some(-13.0);
        }

        // Apply Make volume consistent: enables normalize_loudness on c1, leaves pre-existing
        // reduce_noise out of auto_denoise_ids, and immediately computes -10.0 dB gain.
        assert!(ws.apply_global_volume_consistent());
        assert!(ws.global_edits[2]);
        assert_eq!(ws.global_volume_loudness_auto_ids, vec![c1]);
        assert!(ws.global_volume_denoise_auto_ids.is_empty());
        let clip1 = ws.timeline_clips.iter().find(|c| c.id == c1).unwrap();
        assert!(clip1.quick_tools.normalize_loudness);
        assert!(clip1.quick_tools.reduce_noise);
        assert!((clip1.meta.audio_basic.normalize_gain_db - (-10.0)).abs() < 1e-4);

        let s1 = ws.global_volume_consistent_summary();
        assert!(s1.is_checked);
        assert!(!s1.is_mix);
        assert!(!s1.is_modified);
        assert!(s1.needs_remove_confirmation());
        assert_eq!(s1.checkbox_tooltip(), "Remove");
        assert_eq!(s1.title_for_progress(42.34), "Making volume consistent... 42.3%");
        assert_eq!(s1.title_for_progress(100.0), "Make volume consistent");

        // Adding a 2nd clip while checked marks Project modified + mix state.
        let c2 = ws
            .add_media_to_timeline(aud, 0.0, 4.0, "12:00:01".to_owned())
            .unwrap();
        let s2 = ws.global_volume_consistent_summary();
        assert!(s2.is_checked);
        assert!(s2.is_mix);
        assert!(s2.is_modified);
        assert!(!s2.needs_remove_confirmation());
        assert_eq!(s2.checkbox_tooltip(), "Apply");
        assert!(!s2.show_modified(55.0, false));
        assert!(s2.show_modified(100.0, false));

        // Applying again covers c2 (both loudness and denoise auto-tracked) without touching c1.
        assert!(ws.apply_global_volume_consistent());
        assert_eq!(ws.global_volume_loudness_auto_ids, vec![c1, c2]);
        assert_eq!(ws.global_volume_denoise_auto_ids, vec![c2]);
        let s3 = ws.global_volume_consistent_summary();
        assert!(s3.is_checked && !s3.is_mix && !s3.is_modified);
        assert!(s3.show_modified(100.0, true));

        // Removing reverts ONLY auto-applied flags: c1 keeps its pre-existing manual reduce_noise,
        // while c1's auto normalize_loudness and both of c2's auto flags are turned off.
        assert!(ws.remove_global_volume_consistent());
        assert!(!ws.global_edits[2]);
        let c1_after = ws.timeline_clips.iter().find(|c| c.id == c1).unwrap();
        let c2_after = ws.timeline_clips.iter().find(|c| c.id == c2).unwrap();
        assert!(!c1_after.quick_tools.normalize_loudness);
        assert!(c1_after.quick_tools.reduce_noise);
        assert!(!c2_after.quick_tools.normalize_loudness);
        assert!(!c2_after.quick_tools.reduce_noise);

        // Single atomic Undo restores both clips cleanly.
        assert!(ws.undo_timeline());
        let s_undo = ws.global_volume_consistent_summary();
        assert!(s_undo.is_checked && !s_undo.is_mix);
        assert!(ws.timeline_clips.iter().find(|c| c.id == c2).unwrap().quick_tools.normalize_loudness);
        assert!(ws.timeline_clips.iter().find(|c| c.id == c2).unwrap().quick_tools.reduce_noise);
    }

    #[test]
    fn manual_disable_and_multi_timeline_tabs_stay_synchronized() {
        let mut ws = EditorWorkspaceState::new_project("VolSync", "C:/Projects");
        let vid = add_test_media(&mut ws, "clip.mp4", MediaAssetKind::Video);
        let c1 = ws
            .add_media_to_timeline(vid, 0.0, 4.0, "12:00:00".to_owned())
            .unwrap();
        assert!(ws.apply_global_volume_consistent());
        assert!(ws.global_edits[2]);

        // Switching to a second timeline isolates global_edits[2] and auto IDs.
        let t1 = ws.timelines.active_timeline_id;
        let t2 = ws.add_new_timeline().expect("add timeline 2");
        assert_ne!(t1, t2);
        assert!(!ws.global_edits[2]);
        assert!(ws.global_volume_loudness_auto_ids.is_empty());
        assert!(ws.switch_to_timeline(t1));
        assert!(ws.global_edits[2]);
        assert_eq!(ws.global_volume_loudness_auto_ids, vec![c1]);

        // Manually turning off both per-clip checkboxes clears global_edits[2].
        ws.select_single_timeline_clip(c1);
        assert!(ws.set_selected_clip_normalize_loudness(false));
        assert!(ws.global_edits[2]);
        assert!(ws.set_selected_clip_reduce_noise(false));
        assert!(!ws.global_edits[2]);
        assert!(!ws.global_volume_consistent_summary().is_checked);
    }
}
