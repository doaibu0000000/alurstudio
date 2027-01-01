//! CapCut `10.2.0.4372` `Project > Global edits > Make voice clearer`
//! (`FunctionAssistantEnhanceVoicePanel.qml` & `FunctionAssistantEnhanceVoiceViewModel`
//! in `VECreator.dll @ 0x183e89340..0x183e8fcad`) domain state machine and atomic Undo/Redo ops.
//!
//! Verified via REA against CapCut `10.2.0.4372`:
//! - Eligible clips (`0x183e8f380`): unlocked `Audio` clips and unlocked `Video` clips with active
//!   audio (`!clip.quick_tools.audio_extracted`). Photo clips, locked tracks, and audio-extracted
//!   video clips are skipped.
//! - Applying (`0x183e8b920` -> `0x183e89340` `LVVE_VIDEO_ALGORITHM_UPDATE_COMBO_ACTION`) enables
//!   `Enhance voice` (`audio_vocal_beautify`, algorithm ID `0x14`) across all eligible clips that
//!   do not yet have it enabled in one atomic Undo step, while tracking auto-applied clip IDs in
//!   `global_voice_auto_ids`.
//! - Intensity (`0x183e8b1c0` `adjustSoundLevel`) snaps to CapCut's 5-stop degree table
//!   `[0, 25, 50, 75, 100]` with default `75` (`0x4b` at `0x183e89958`) and shows mixed `"-"`
//!   (`isLevelMix` at `0x183e8ddab..0x183e8de67`) when enabled clips have differing intensities.
//! - Confirming `"Remove audio adjustments?"` removes ONLY voice enhancement that was applied
//!   automatically (preserving manually pre-enabled per-clip `Enhance voice` flags), falling back
//!   to disabling all eligible clips when no auto-ID list was recorded.

use capcut_core::editor::MediaAssetKind;

use crate::clip::{
    snap_enhance_voice_intensity, TimelineClip, ENHANCE_VOICE_DEFAULT_INTENSITY,
    ENHANCE_VOICE_DEGREE_STEPS,
};
use crate::workspace::EditorWorkspaceState;

/// CapCut `10.2.0.4372` `Resources/po/en.po` copy for `Project > Global edits > Make voice clearer`.
pub const GLOBAL_VOICE_TITLE: &str = "Make voice clearer";
pub const GLOBAL_VOICE_PROGRESS_PREFIX: &str = "Making voice clearer... ";
pub const GLOBAL_VOICE_HOVERTIP: &str = "Enhance voices in all clips with one click";
pub const GLOBAL_VOICE_UNDO_TITLE: &str = "Remove audio adjustments?";
pub const GLOBAL_VOICE_UNDO_BODY: &str =
    "Voice enhancement and noise reduction that were applied automatically will be removed.";
pub const GLOBAL_VOICE_UNDO_CONFIRM: &str = "Remove";
pub const GLOBAL_VOICE_UNDO_CANCEL: &str = "Cancel";
pub const GLOBAL_VOICE_DETECTING: &str =
    "Detecting voice, background sounds, and noise\u{2026} Preparing to enhance voice clarity\u{2026}";
pub const GLOBAL_VOICE_DETECTED: &str = "Detected voice, background sounds, and noise.";
pub const GLOBAL_VOICE_CHOOSING: &str =
    "Selected one or both of the features below. Applying them now\u{2026}";
pub const GLOBAL_VOICE_TAG_ENHANCE: &str = "Enhance voice";
pub const GLOBAL_VOICE_TAG_REDUCE_NOISE: &str = "Reduce noise";

/// CapCut `10.2.0.4372` default intensity (`0x4b` = `75`, `VECreator.dll @ 0x183e89958`).
pub const GLOBAL_VOICE_DEFAULT_INTENSITY: u8 = ENHANCE_VOICE_DEFAULT_INTENSITY;

/// CapCut `10.2.0.4372` `FunctionAssistantEnhanceVoicePanel.qml:55` degree table.
pub const GLOBAL_VOICE_DEGREE_TABLE: [u8; 5] = ENHANCE_VOICE_DEGREE_STEPS;

/// Formats CapCut's exact live progress label (`pc_recommend_enhance_voice_progress`:
/// `"Making voice clearer... %1%"` with `progress.toFixed(1)`).
#[must_use]
pub fn format_global_voice_progress_title(progress_pct: f32) -> String {
    let clamped = if progress_pct.is_finite() {
        progress_pct.clamp(0.0, 100.0)
    } else {
        0.0
    };
    format!("{GLOBAL_VOICE_PROGRESS_PREFIX}{clamped:.1}%")
}

/// Derived CapCut `10.2.0.4372` `FunctionAssistantEnhanceVoiceViewModel` state for
/// `Project > Global edits > Make voice clearer` (`FunctionAssistantEnhanceVoicePanel.qml`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlobalEnhanceVoiceSummary {
    /// Total eligible unlocked audio-bearing clips (`Audio` + `Video` with audio).
    pub eligible_clip_count: usize,
    /// Eligible clips with `quick_tools.enhance_voice == true`.
    pub enabled_clip_count: usize,
    /// `viewModel.disable`: true when no eligible audio-bearing clips exist on the timeline.
    pub is_disabled: bool,
    /// `viewModel.checked`: true when all eligible clips have `Enhance voice` enabled, or global
    /// `Make voice clearer` was applied and at least one eligible clip remains enabled.
    pub is_checked: bool,
    /// `viewModel.mix`: true when checked and at least one eligible clip lacks `Enhance voice`.
    pub is_mix: bool,
    /// `viewModel.modified`: true when global `Make voice clearer` was applied and new/unapplied
    /// eligible clips exist (`"Project has been modified. Apply"` banner).
    pub is_modified: bool,
    /// `viewModel.soundLevel`: shared snapped intensity (`0/25/50/75/100`), defaulting to `75`
    /// when mixed or empty (`VECreator.dll @ 0x183e8ddd8`).
    pub intensity: u8,
    /// `viewModel.isLevelMix`: true when enabled eligible clips carry differing intensities (`"-"`).
    pub intensity_is_mix: bool,
}

impl GlobalEnhanceVoiceSummary {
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

    /// `FunctionAssistantEnhanceVoicePanel.qml:18`:
    /// `(viewModel.checked && progress < 100) ? "Making voice clearer... XX.X%" : "Make voice clearer"`.
    #[must_use]
    pub fn title_for_progress(&self, progress_pct: f32) -> String {
        if self.is_checked && progress_pct.is_finite() && progress_pct < 100.0 {
            format_global_voice_progress_title(progress_pct)
        } else {
            GLOBAL_VOICE_TITLE.to_owned()
        }
    }

    /// `FunctionAssistantEnhanceVoicePanel.qml:22`:
    /// `showModified: viewModel.checked && (viewModel.modified || viewModel.failed) && (progress >= 100)`.
    #[must_use]
    pub fn show_modified(&self, progress_pct: f32, has_failed: bool) -> bool {
        self.is_checked
            && (self.is_modified || has_failed)
            && (!progress_pct.is_finite() || progress_pct >= 100.0)
    }

    /// `FunctionAssistantEnhanceVoicePanel.qml:23`:
    /// `showSettings: viewModel.checked && (progress >= 100)`.
    #[must_use]
    pub fn show_settings(&self, progress_pct: f32) -> bool {
        self.is_checked && (!progress_pct.is_finite() || progress_pct >= 100.0)
    }

    /// `FunctionAssistantEnhanceVoicePanel.qml:92`:
    /// `analyzeComponent.visible: viewModel.checked && (progress < 100)`.
    #[must_use]
    pub fn show_analyze(&self, progress_pct: f32) -> bool {
        self.is_checked && progress_pct.is_finite() && progress_pct < 100.0
    }

    /// `VECreator.dll @ 0x183e8cc35..0x183e8cc58`: clicking the checkbox opens the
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
    /// `Project > Global edits > Make voice clearer` (`VECreator.dll @ 0x183e8f380`):
    /// unlocked track + `Audio` clip or `Video` clip whose audio has not been detached.
    #[must_use]
    pub fn is_global_enhance_voice_eligible(&self, clip: &TimelineClip) -> bool {
        if self.is_track_locked(clip.track_index) {
            return false;
        }
        match self.effective_clip_kind(clip) {
            Some(MediaAssetKind::Audio) => true,
            Some(MediaAssetKind::Video) => !clip.quick_tools.audio_extracted,
            _ => false,
        }
    }

    /// Computes CapCut `10.2.0.4372` `FunctionAssistantEnhanceVoiceViewModel` state across all
    /// unlocked audio-bearing clips on the active timeline.
    #[must_use]
    pub fn global_enhance_voice_summary(&self) -> GlobalEnhanceVoiceSummary {
        let mut eligible_clip_count = 0usize;
        let mut enabled_clip_count = 0usize;
        let mut first_intensity: Option<u8> = None;
        let mut intensity_differs = false;

        for clip in &self.timeline_clips {
            if !self.is_global_enhance_voice_eligible(clip) {
                continue;
            }
            eligible_clip_count += 1;
            if clip.quick_tools.enhance_voice {
                enabled_clip_count += 1;
                let snapped =
                    snap_enhance_voice_intensity(f32::from(clip.meta.audio_basic.enhance_voice_intensity));
                if let Some(first) = first_intensity {
                    if first != snapped {
                        intensity_differs = true;
                    }
                } else {
                    first_intensity = Some(snapped);
                }
            }
        }

        let is_disabled = eligible_clip_count == 0;
        let all_enabled = eligible_clip_count > 0 && enabled_clip_count == eligible_clip_count;
        let has_unapplied = eligible_clip_count > 0 && enabled_clip_count < eligible_clip_count;
        let is_modified = self.global_edits[3] && has_unapplied && enabled_clip_count > 0;
        let is_checked = all_enabled || is_modified;
        let is_mix = is_checked && has_unapplied;
        let intensity = if intensity_differs {
            GLOBAL_VOICE_DEFAULT_INTENSITY
        } else {
            first_intensity.unwrap_or(GLOBAL_VOICE_DEFAULT_INTENSITY)
        };

        GlobalEnhanceVoiceSummary {
            eligible_clip_count,
            enabled_clip_count,
            is_disabled,
            is_checked,
            is_mix,
            is_modified,
            intensity,
            intensity_is_mix: intensity_differs,
        }
    }

    /// CapCut `10.2.0.4372` `FunctionAssistantEnhanceVoiceViewModel::clickCheckBtn` /
    /// `clickApplyToAll` (`VECreator.dll @ 0x183e8b920`, `0x183e89340`): enables `Enhance voice`
    /// across all unlocked eligible audio-bearing clips that do not yet have it enabled in one
    /// atomic Undo step, recording newly enabled clip IDs for selective removal.
    pub fn apply_global_enhance_voice(&mut self) -> bool {
        let mut targets = Vec::new();
        for clip in &self.timeline_clips {
            if self.is_global_enhance_voice_eligible(clip) && !clip.quick_tools.enhance_voice {
                targets.push(clip.id);
            }
        }
        if targets.is_empty() {
            return false;
        }

        let prev = self.timeline_clips.clone();
        for clip in &mut self.timeline_clips {
            if targets.contains(&clip.id) {
                clip.quick_tools.enhance_voice = true;
                clip.meta.audio_basic.enhance_voice_intensity = snap_enhance_voice_intensity(
                    f32::from(clip.meta.audio_basic.enhance_voice_intensity),
                );
            }
        }

        union_sorted_ids(&mut self.global_voice_auto_ids, &targets);
        self.global_edits[3] = true;

        let changed = self.timeline_clips != prev;
        if changed {
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// CapCut `10.2.0.4372` `FunctionAssistantEnhanceVoiceViewModel` remove callback
    /// (`VECreator.dll @ 0x183e8a560`, `0x183e89340(false)`): disables automatically applied
    /// `Enhance voice` across unlocked eligible clips in one atomic Undo step (invoked after
    /// confirming `"Remove audio adjustments?"`).
    pub fn remove_global_enhance_voice(&mut self) -> bool {
        let live_ids: Vec<u64> = self.timeline_clips.iter().map(|c| c.id).collect();
        self.global_voice_auto_ids.retain(|id| live_ids.contains(id));

        let use_fallback_all = self.global_voice_auto_ids.is_empty();
        let prev = self.timeline_clips.clone();

        for idx in 0..self.timeline_clips.len() {
            if !self.is_global_enhance_voice_eligible(&self.timeline_clips[idx]) {
                continue;
            }
            let cid = self.timeline_clips[idx].id;
            if use_fallback_all || self.global_voice_auto_ids.contains(&cid) {
                self.timeline_clips[idx].quick_tools.enhance_voice = false;
            }
        }

        self.global_voice_auto_ids.clear();
        self.global_edits[3] = false;

        let changed = self.timeline_clips != prev;
        if changed {
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// CapCut `10.2.0.4372` `FunctionAssistantEnhanceVoiceViewModel::adjustSoundLevel`
    /// (`VECreator.dll @ 0x183e8b1c0`): snaps `intensity` to `[0, 25, 50, 75, 100]` and updates
    /// `meta.audio_basic.enhance_voice_intensity` across all enabled unlocked eligible clips.
    pub fn set_global_enhance_voice_intensity(&mut self, intensity: u8, record_undo: bool) -> bool {
        let snapped = snap_enhance_voice_intensity(f32::from(intensity));
        let mut targets = Vec::new();
        for clip in &self.timeline_clips {
            if self.is_global_enhance_voice_eligible(clip)
                && clip.quick_tools.enhance_voice
                && clip.meta.audio_basic.enhance_voice_intensity != snapped
            {
                targets.push(clip.id);
            }
        }
        if targets.is_empty() {
            return false;
        }

        let prev = if record_undo {
            Some(self.timeline_clips.clone())
        } else {
            None
        };
        for clip in &mut self.timeline_clips {
            if targets.contains(&clip.id) {
                clip.meta.audio_basic.enhance_voice_intensity = snapped;
            }
        }
        if let Some(prev_clips) = prev {
            self.record_timeline_undo_snapshot(prev_clips);
        }
        true
    }

    /// CapCut `10.2.0.4372` `FunctionAssistantEnhanceVoicePanel.qml:75-81` double-click reset:
    /// restores all enabled eligible clips to `GLOBAL_VOICE_DEFAULT_INTENSITY` (`75`) atomically.
    pub fn reset_global_enhance_voice_intensity(&mut self) -> bool {
        self.set_global_enhance_voice_intensity(GLOBAL_VOICE_DEFAULT_INTENSITY, true)
    }

    /// Synchronizes `global_edits[3]` and `global_voice_auto_ids` after a manual `Audio > Basic`
    /// disable so `Make voice clearer` clears automatically when no eligible clip retains
    /// `Enhance voice`.
    pub(crate) fn sync_global_voice_flag_after_manual_disable(&mut self) {
        let any_active = self.timeline_clips.iter().any(|c| {
            self.is_global_enhance_voice_eligible(c) && c.quick_tools.enhance_voice
        });
        if !any_active {
            self.global_edits[3] = false;
            self.global_voice_auto_ids.clear();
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
        let mut ws = EditorWorkspaceState::new_project("VoiceElig", "C:/Projects");
        let photo = add_test_media(&mut ws, "still.png", MediaAssetKind::Photo);
        let vid = add_test_media(&mut ws, "talk.mp4", MediaAssetKind::Video);
        let aud = add_test_media(&mut ws, "voice.wav", MediaAssetKind::Audio);

        let _p1 = ws
            .add_media_to_timeline(photo, 0.0, 4.0, "12:00:00".to_owned())
            .unwrap();
        let sum = ws.global_enhance_voice_summary();
        assert!(sum.is_disabled);
        assert_eq!(sum.eligible_clip_count, 0);
        assert_eq!(sum.checkbox_tooltip(), "No further improvements needed");
        assert!(!ws.apply_global_enhance_voice());

        let v1 = ws
            .add_media_to_timeline(vid, 4.0, 4.0, "12:00:00".to_owned())
            .unwrap();
        let a1 = ws
            .add_media_to_timeline(aud, 0.0, 4.0, "12:00:00".to_owned())
            .unwrap();
        assert_eq!(ws.global_enhance_voice_summary().eligible_clip_count, 2);

        ws.timeline_clips
            .iter_mut()
            .find(|c| c.id == v1)
            .unwrap()
            .quick_tools
            .audio_extracted = true;
        assert_eq!(ws.global_enhance_voice_summary().eligible_clip_count, 1);

        let a1_track = ws
            .timeline_clips
            .iter()
            .find(|c| c.id == a1)
            .unwrap()
            .track_index;
        ws.toggle_track_locked(a1_track);
        assert!(ws.global_enhance_voice_summary().is_disabled);
    }

    #[test]
    fn apply_degree_slider_mix_selective_remove_and_undo_match_capcut_10_2() {
        let mut ws = EditorWorkspaceState::new_project("VoiceFlow", "C:/Projects");
        let vid = add_test_media(&mut ws, "clip1.mp4", MediaAssetKind::Video);
        let aud = add_test_media(&mut ws, "clip2.wav", MediaAssetKind::Audio);
        let c1 = ws
            .add_media_to_timeline(vid, 0.0, 4.0, "12:00:00".to_owned())
            .unwrap();
        let c2 = ws
            .add_media_to_timeline(aud, 0.0, 4.0, "12:00:00".to_owned())
            .unwrap();

        // Pre-enable Enhance voice manually on c1 at intensity 50.
        {
            let clip = ws.timeline_clips.iter_mut().find(|c| c.id == c1).unwrap();
            clip.quick_tools.enhance_voice = true;
            clip.meta.audio_basic.enhance_voice_intensity = 50;
        }

        // Apply Make voice clearer: enables c2 (default 75) while leaving c1 out of auto_ids.
        assert!(ws.apply_global_enhance_voice());
        assert!(ws.global_edits[3]);
        assert_eq!(ws.global_voice_auto_ids, vec![c2]);

        let s1 = ws.global_enhance_voice_summary();
        assert!(s1.is_checked);
        assert!(!s1.is_mix);
        assert!(!s1.is_modified);
        assert!(s1.needs_remove_confirmation());
        assert!(s1.intensity_is_mix, "c1=50 and c2=75 must report isLevelMix");
        assert_eq!(s1.intensity, 75);
        assert_eq!(s1.title_for_progress(42.34), "Making voice clearer... 42.3%");
        assert_eq!(s1.title_for_progress(100.0), "Make voice clearer");
        assert!(s1.show_analyze(42.34));
        assert!(!s1.show_settings(42.34));
        assert!(!s1.show_analyze(100.0));
        assert!(s1.show_settings(100.0));

        // Setting intensity snaps 88 -> 100 across both enabled clips and clears isLevelMix.
        assert!(ws.set_global_enhance_voice_intensity(88, true));
        let s2 = ws.global_enhance_voice_summary();
        assert!(!s2.intensity_is_mix);
        assert_eq!(s2.intensity, 100);
        assert_eq!(
            ws.timeline_clips
                .iter()
                .find(|c| c.id == c1)
                .unwrap()
                .meta
                .audio_basic
                .enhance_voice_intensity,
            100
        );
        assert_eq!(
            ws.timeline_clips
                .iter()
                .find(|c| c.id == c2)
                .unwrap()
                .meta
                .audio_basic
                .enhance_voice_intensity,
            100
        );

        // Double-click reset restores both clips to default 75.
        assert!(ws.reset_global_enhance_voice_intensity());
        assert_eq!(ws.global_enhance_voice_summary().intensity, 75);

        // Adding a 3rd clip marks Project modified + mix state.
        let c3 = ws
            .add_media_to_timeline(vid, 4.0, 4.0, "12:00:01".to_owned())
            .unwrap();
        let s3 = ws.global_enhance_voice_summary();
        assert!(s3.is_checked && s3.is_mix && s3.is_modified);
        assert!(!s3.needs_remove_confirmation());
        assert_eq!(s3.checkbox_tooltip(), "Apply");
        assert!(s3.show_modified(100.0, false));
        assert!(!s3.show_modified(55.0, false));

        // Applying again enables c3 and unions into global_voice_auto_ids.
        assert!(ws.apply_global_enhance_voice());
        assert_eq!(ws.global_voice_auto_ids, vec![c2, c3]);

        // Removing reverts ONLY auto-applied clips (c2, c3), preserving manual c1.
        assert!(ws.remove_global_enhance_voice());
        assert!(!ws.global_edits[3]);
        assert!(ws.timeline_clips.iter().find(|c| c.id == c1).unwrap().quick_tools.enhance_voice);
        assert!(!ws.timeline_clips.iter().find(|c| c.id == c2).unwrap().quick_tools.enhance_voice);
        assert!(!ws.timeline_clips.iter().find(|c| c.id == c3).unwrap().quick_tools.enhance_voice);

        // Single atomic Undo restores c2 and c3 cleanly.
        assert!(ws.undo_timeline());
        assert!(ws.timeline_clips.iter().find(|c| c.id == c2).unwrap().quick_tools.enhance_voice);
        assert!(ws.timeline_clips.iter().find(|c| c.id == c3).unwrap().quick_tools.enhance_voice);
        assert!(ws.global_enhance_voice_summary().is_checked);
    }

    #[test]
    fn manual_disable_and_multi_timeline_tabs_stay_synchronized() {
        let mut ws = EditorWorkspaceState::new_project("VoiceSync", "C:/Projects");
        let vid = add_test_media(&mut ws, "clip.mp4", MediaAssetKind::Video);
        let c1 = ws
            .add_media_to_timeline(vid, 0.0, 4.0, "12:00:00".to_owned())
            .unwrap();
        assert!(ws.apply_global_enhance_voice());
        assert!(ws.global_edits[3]);

        let t1 = ws.timelines.active_timeline_id;
        let t2 = ws.add_new_timeline().expect("add timeline 2");
        assert_ne!(t1, t2);
        assert!(!ws.global_edits[3]);
        assert!(ws.global_voice_auto_ids.is_empty());
        assert!(ws.switch_to_timeline(t1));
        assert!(ws.global_edits[3]);
        assert_eq!(ws.global_voice_auto_ids, vec![c1]);

        ws.select_single_timeline_clip(c1);
        assert!(ws.set_selected_clip_enhance_voice(false));
        assert!(!ws.global_edits[3]);
        assert!(ws.global_voice_auto_ids.is_empty());
        assert!(!ws.global_enhance_voice_summary().is_checked);
    }
}
