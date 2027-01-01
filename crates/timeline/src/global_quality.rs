//! CapCut `10.2.0.4372` `Project > Global edits > Make video clearer`
//! (`FunctionAssistantEnhanceQualityPanel.qml` & `FunctionAssistantEnhanceQualityViewModel`
//! in `VECreator.dll @ 0x183e82800..0x183e88800`) domain state machine and atomic Undo/Redo ops.
//!
//! Verified via REA against CapCut `10.2.0.4372`:
//! - Eligibility (`VECreator.dll @ 0x183e87820` & `0x183e84a90`):
//!   - Skips locked tracks (`0x183e84b1c`) and non-visual (`Audio`) clips.
//!   - `Photo` clips need `Enhance quality` (`alg_id == 0x9`) when `min(width, height) <= 1080`
//!     (`0x438` at `0x183e87956`).
//!   - `Video` clips need `Enhance quality` (`alg_id == 0x9`) when `min(width, height) <= 1080`
//!     (`0x438` at `0x183e87976`), and need `Optical flow` (`alg_id == 0x24`,
//!     `VideoSmartCompleteFrameViewModel`) when the project timeline frame rate exceeds the clip
//!     source frame rate (`0x183e87980..0x183e879ab`).
//! - Applying (`0x183e83010` -> `0x183e86a40`) enables the needed `Enhance quality` and/or
//!   `Optical flow` flags across all eligible clips in one atomic Undo step, recording auto-applied
//!   clip IDs into `global_quality_enhance_auto_ids` and `global_quality_optical_flow_auto_ids`.
//! - Confirming `"Remove quality enhancement?"` removes ONLY quality enhancements that were
//!   applied automatically (preserving manually pre-enabled per-clip flags), falling back to
//!   disabling all eligible clips when no auto-ID lists were recorded.

use capcut_core::editor::{MediaAssetKind, VideoOpticalFlowFps};

use crate::clip::TimelineClip;
use crate::workspace::EditorWorkspaceState;

/// CapCut `10.2.0.4372` `Resources/po/en.po` copy for `Project > Global edits > Make video clearer`.
pub const GLOBAL_QUALITY_TITLE: &str = "Make video clearer";
pub const GLOBAL_QUALITY_PROGRESS_PREFIX: &str = "Making video clearer... ";
pub const GLOBAL_QUALITY_HOVERTIP: &str = "Enhance the quality of all clips in one click";
pub const GLOBAL_QUALITY_UNDO_TITLE: &str = "Remove quality enhancement?";
pub const GLOBAL_QUALITY_UNDO_BODY: &str =
    "Quality enhancement that were applied automatically will be removed.";
pub const GLOBAL_QUALITY_UNDO_CONFIRM: &str = "Remove";
pub const GLOBAL_QUALITY_UNDO_CANCEL: &str = "Cancel";
pub const GLOBAL_QUALITY_CHECKING: &str =
    "Checking for flicker, blur, shaking, dropped frames, and more...";
pub const GLOBAL_QUALITY_CHECKED: &str =
    "Checked for flicker, blur, shaking, dropped frames, and more.";
pub const GLOBAL_QUALITY_DETECTING: &str =
    "Selected the most suitable features from the options below. Applying them now\u{2026}";
pub const GLOBAL_QUALITY_TAGS: [&str; 3] = ["Enhance quality", "Stabilize", "Optical flow"];

/// CapCut `10.2.0.4372` short-edge resolution ceiling (`0x438` = `1080`, `VECreator.dll @ 0x183e87956`).
pub const GLOBAL_QUALITY_MAX_SHORT_EDGE: u32 = 1080;

/// Formats CapCut's exact live progress label (`pc_recommend_quality_progress`:
/// `"Making video clearer... %1%"` with `progress.toFixed(1)`).
#[must_use]
pub fn format_global_quality_progress_title(progress_pct: f32) -> String {
    let clamped = if progress_pct.is_finite() {
        progress_pct.clamp(0.0, 100.0)
    } else {
        0.0
    };
    format!("{GLOBAL_QUALITY_PROGRESS_PREFIX}{clamped:.1}%")
}

/// Parses `ProjectDetails::frame_rate` (e.g. `"30.00fps"`, `"60 fps"`, `"24"`) into a positive FPS.
#[must_use]
pub fn parse_project_timeline_fps(frame_rate: &str) -> f32 {
    let cleaned = frame_rate
        .trim()
        .trim_end_matches(|c: char| c.is_ascii_alphabetic() || c.is_whitespace());
    match cleaned.parse::<f32>() {
        Ok(fps) if fps.is_finite() && fps > 1.0 => fps,
        _ => 30.0,
    }
}

/// Maps the project timeline FPS to the nearest supported `VideoOpticalFlowFps` target.
#[must_use]
pub fn nearest_optical_flow_fps(timeline_fps: f32) -> VideoOpticalFlowFps {
    if timeline_fps >= 55.0 {
        VideoOpticalFlowFps::Fps60
    } else if timeline_fps >= 40.0 {
        VideoOpticalFlowFps::Fps50
    } else {
        VideoOpticalFlowFps::Fps30
    }
}

/// Per-clip improvement eligibility matching `VECreator.dll @ 0x183e87820`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GlobalEnhanceQualityClipNeeds {
    /// Clip needs `Video > Basic > Enhance quality` (`min(w, h) <= 1080`).
    pub enhance_quality: bool,
    /// Video clip needs `Video > Basic > Optical flow` (`timeline_fps > clip_fps`).
    pub optical_flow: bool,
}

impl GlobalEnhanceQualityClipNeeds {
    /// Returns `true` when at least one quality enhancement applies to this clip.
    #[must_use]
    pub const fn any(self) -> bool {
        self.enhance_quality || self.optical_flow
    }
}

/// Derived CapCut `10.2.0.4372` `FunctionAssistantEnhanceQualityViewModel` state for
/// `Project > Global edits > Make video clearer` (`FunctionAssistantEnhanceQualityPanel.qml`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlobalEnhanceQualitySummary {
    /// Total eligible unlocked visual clips needing `Enhance quality` and/or `Optical flow`.
    pub eligible_clip_count: usize,
    /// Eligible `enhance_quality` clips that currently have `quick_tools.enhance_quality == true`.
    pub enhance_enabled_count: usize,
    /// Eligible `optical_flow` clips that currently have `quick_tools.optical_flow == true`.
    pub optical_flow_enabled_count: usize,
    /// Eligible clips with every needed quality feature enabled.
    pub fully_applied_count: usize,
    /// Eligible clips with at least one needed quality feature enabled.
    pub any_enabled_count: usize,
    /// `viewModel.disable`: true when no eligible visual clips need quality enhancement.
    pub is_disabled: bool,
    /// `viewModel.checked`: true when all eligible clips are fully applied, or global
    /// `Make video clearer` was applied and at least one eligible clip remains enabled.
    pub is_checked: bool,
    /// `viewModel.mix`: true when checked and at least one eligible clip lacks a needed feature.
    pub is_mix: bool,
    /// `viewModel.modified`: true when global `Make video clearer` was applied and new/unapplied
    /// eligible clips exist (`"Project has been modified. Apply"` banner).
    pub is_modified: bool,
}

impl GlobalEnhanceQualitySummary {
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

    /// `FunctionAssistantEnhanceQualityPanel.qml:25`:
    /// `(viewModel.checked && progress < 100) ? "Making video clearer... XX.X%" : "Make video clearer"`.
    #[must_use]
    pub fn title_for_progress(&self, progress_pct: f32) -> String {
        if self.is_checked && progress_pct.is_finite() && progress_pct < 100.0 {
            format_global_quality_progress_title(progress_pct)
        } else {
            GLOBAL_QUALITY_TITLE.to_owned()
        }
    }

    /// `FunctionAssistantEnhanceQualityPanel.qml:31`:
    /// `showModified: viewModel.checked && (viewModel.modified || viewModel.failed) && (progress >= 100)`.
    #[must_use]
    pub fn show_modified(&self, progress_pct: f32, has_failed: bool) -> bool {
        self.is_checked
            && (self.is_modified || has_failed)
            && (!progress_pct.is_finite() || progress_pct >= 100.0)
    }

    /// `FunctionAssistantEnhanceQualityPanel.qml:59`:
    /// `analyzeComponent.visible: viewModel.checked && (progress < 100)`.
    #[must_use]
    pub fn show_analyze(&self, progress_pct: f32) -> bool {
        self.is_checked && progress_pct.is_finite() && progress_pct < 100.0
    }

    /// `VECreator.dll @ 0x183e85ee0..0x183e8600c`: clicking the checkbox opens the
    /// `"Remove quality enhancement?"` confirmation dialog only when checked and not in mix state.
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
    /// Evaluates CapCut `10.2.0.4372` `FunctionAssistantEnhanceQualityViewModel` eligibility
    /// (`VECreator.dll @ 0x183e87820` & `0x183e84b1c`) for a single timeline clip.
    #[must_use]
    pub fn global_enhance_quality_clip_needs(
        &self,
        clip: &TimelineClip,
    ) -> GlobalEnhanceQualityClipNeeds {
        if self.is_track_locked(clip.track_index) {
            return GlobalEnhanceQualityClipNeeds::default();
        }
        let kind = self.effective_clip_kind(clip);
        let (width, height, clip_fps) = self
            .media_by_id(clip.media_id)
            .map_or((0, 0, 0.0), |a| (a.width, a.height, a.fps));
        let short_edge = width.min(height);
        let needs_enhance = short_edge <= GLOBAL_QUALITY_MAX_SHORT_EDGE;

        match kind {
            Some(MediaAssetKind::Photo) => GlobalEnhanceQualityClipNeeds {
                enhance_quality: needs_enhance,
                optical_flow: false,
            },
            Some(MediaAssetKind::Video) => {
                let timeline_fps = parse_project_timeline_fps(&self.details.frame_rate);
                let needs_optical_flow =
                    clip_fps.is_finite() && clip_fps > 0.5 && timeline_fps > clip_fps + 0.5;
                GlobalEnhanceQualityClipNeeds {
                    enhance_quality: needs_enhance,
                    optical_flow: needs_optical_flow,
                }
            }
            _ => GlobalEnhanceQualityClipNeeds::default(),
        }
    }

    /// Returns `true` if `clip` is eligible for `Project > Global edits > Make video clearer`.
    #[must_use]
    pub fn is_global_enhance_quality_eligible(&self, clip: &TimelineClip) -> bool {
        self.global_enhance_quality_clip_needs(clip).any()
    }

    /// Computes CapCut `10.2.0.4372` `FunctionAssistantEnhanceQualityViewModel` state across all
    /// unlocked visual clips on the active timeline.
    #[must_use]
    pub fn global_enhance_quality_summary(&self) -> GlobalEnhanceQualitySummary {
        let mut eligible_clip_count = 0usize;
        let mut enhance_enabled_count = 0usize;
        let mut optical_flow_enabled_count = 0usize;
        let mut fully_applied_count = 0usize;
        let mut any_enabled_count = 0usize;

        for clip in &self.timeline_clips {
            let needs = self.global_enhance_quality_clip_needs(clip);
            if !needs.any() {
                continue;
            }
            eligible_clip_count += 1;
            let has_enh = needs.enhance_quality && clip.quick_tools.enhance_quality;
            let has_of = needs.optical_flow && clip.quick_tools.optical_flow;
            if has_enh {
                enhance_enabled_count += 1;
            }
            if has_of {
                optical_flow_enabled_count += 1;
            }
            let full = (!needs.enhance_quality || clip.quick_tools.enhance_quality)
                && (!needs.optical_flow || clip.quick_tools.optical_flow);
            if full {
                fully_applied_count += 1;
            }
            if has_enh || has_of {
                any_enabled_count += 1;
            }
        }

        let is_disabled = eligible_clip_count == 0;
        let all_fully_applied =
            eligible_clip_count > 0 && fully_applied_count == eligible_clip_count;
        let has_unapplied = eligible_clip_count > 0 && fully_applied_count < eligible_clip_count;
        let is_modified = self.global_edits[4] && has_unapplied && any_enabled_count > 0;
        let is_checked = all_fully_applied || is_modified;
        let is_mix = is_checked && has_unapplied;

        GlobalEnhanceQualitySummary {
            eligible_clip_count,
            enhance_enabled_count,
            optical_flow_enabled_count,
            fully_applied_count,
            any_enabled_count,
            is_disabled,
            is_checked,
            is_mix,
            is_modified,
        }
    }

    /// CapCut `10.2.0.4372` `FunctionAssistantEnhanceQualityViewModel::clickCheckBtn` /
    /// `clickApplyToAll` (`VECreator.dll @ 0x183e83010`, `0x183e86a40`): enables needed
    /// `Enhance quality` (`<= 1080p`) and/or `Optical flow` (`timeline_fps > clip_fps`) across all
    /// eligible unlocked visual clips in one atomic Undo step, recording newly enabled clip IDs
    /// for selective removal.
    pub fn apply_global_enhance_quality(&mut self) -> bool {
        let mut enhance_targets = Vec::new();
        let mut optical_targets = Vec::new();
        for clip in &self.timeline_clips {
            let needs = self.global_enhance_quality_clip_needs(clip);
            if needs.enhance_quality && !clip.quick_tools.enhance_quality {
                enhance_targets.push(clip.id);
            }
            if needs.optical_flow && !clip.quick_tools.optical_flow {
                optical_targets.push(clip.id);
            }
        }
        if enhance_targets.is_empty() && optical_targets.is_empty() {
            return false;
        }

        let target_of_fps =
            nearest_optical_flow_fps(parse_project_timeline_fps(&self.details.frame_rate));
        let prev = self.timeline_clips.clone();
        for clip in &mut self.timeline_clips {
            if enhance_targets.contains(&clip.id) {
                clip.quick_tools.enhance_quality = true;
            }
            if optical_targets.contains(&clip.id) {
                clip.quick_tools.optical_flow = true;
                clip.quick_tools.optical_flow_fps = target_of_fps;
            }
        }

        union_sorted_ids(&mut self.global_quality_enhance_auto_ids, &enhance_targets);
        union_sorted_ids(
            &mut self.global_quality_optical_flow_auto_ids,
            &optical_targets,
        );
        self.global_edits[4] = true;

        let changed = self.timeline_clips != prev;
        if changed {
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// CapCut `10.2.0.4372` `FunctionAssistantEnhanceQualityViewModel` remove callback
    /// (`VECreator.dll @ 0x183e83010(false)`): disables automatically applied `Enhance quality`
    /// and `Optical flow` flags across unlocked eligible clips in one atomic Undo step (invoked
    /// after confirming `"Remove quality enhancement?"`).
    pub fn remove_global_enhance_quality(&mut self) -> bool {
        let live_ids: Vec<u64> = self.timeline_clips.iter().map(|c| c.id).collect();
        self.global_quality_enhance_auto_ids
            .retain(|id| live_ids.contains(id));
        self.global_quality_optical_flow_auto_ids
            .retain(|id| live_ids.contains(id));

        let use_fallback_all = self.global_quality_enhance_auto_ids.is_empty()
            && self.global_quality_optical_flow_auto_ids.is_empty();
        let prev = self.timeline_clips.clone();

        for idx in 0..self.timeline_clips.len() {
            let needs = self.global_enhance_quality_clip_needs(&self.timeline_clips[idx]);
            if !needs.any() {
                continue;
            }
            let cid = self.timeline_clips[idx].id;
            if needs.enhance_quality
                && (use_fallback_all || self.global_quality_enhance_auto_ids.contains(&cid))
            {
                self.timeline_clips[idx].quick_tools.enhance_quality = false;
            }
            if needs.optical_flow
                && (use_fallback_all || self.global_quality_optical_flow_auto_ids.contains(&cid))
            {
                self.timeline_clips[idx].quick_tools.optical_flow = false;
            }
        }

        self.global_quality_enhance_auto_ids.clear();
        self.global_quality_optical_flow_auto_ids.clear();
        self.global_edits[4] = false;

        let changed = self.timeline_clips != prev;
        if changed {
            self.record_timeline_undo_snapshot(prev);
        }
        changed
    }

    /// Synchronizes `global_edits[4]` and auto-applied ID lists after a manual `Video > Basic`
    /// disable so `Make video clearer` clears automatically when no eligible clip retains
    /// `Enhance quality` or `Optical flow`.
    pub(crate) fn sync_global_quality_flag_after_manual_disable(&mut self) {
        let any_active = self.timeline_clips.iter().any(|c| {
            let needs = self.global_enhance_quality_clip_needs(c);
            (needs.enhance_quality && c.quick_tools.enhance_quality)
                || (needs.optical_flow && c.quick_tools.optical_flow)
        });
        if !any_active {
            self.global_edits[4] = false;
            self.global_quality_enhance_auto_ids.clear();
            self.global_quality_optical_flow_auto_ids.clear();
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
        w: u32,
        h: u32,
        fps: f32,
    ) -> u64 {
        let (mid, _) = ws.upsert_imported_media(
            format!("C:/Media/{name}"),
            name.to_owned(),
            kind,
            4.0,
            w,
            h,
            fps,
            "12:00:00".to_owned(),
        );
        mid
    }

    #[test]
    fn eligibility_matches_capcut_1080p_resolution_and_timeline_fps_rules() {
        let mut ws = EditorWorkspaceState::new_project("QualityElig", "C:/Projects");
        ws.details.frame_rate = "30.00fps".to_owned();

        let aud = add_test_media(&mut ws, "bgm.wav", MediaAssetKind::Audio, 0, 0, 0.0);
        let uhd_30 = add_test_media(&mut ws, "4k30.mp4", MediaAssetKind::Video, 3840, 2160, 30.0);
        let hd_photo = add_test_media(&mut ws, "hd.png", MediaAssetKind::Photo, 1920, 1080, 0.0);
        let hd_24 = add_test_media(&mut ws, "720p24.mp4", MediaAssetKind::Video, 1280, 720, 24.0);

        // Audio-only + 4K 30fps on 30fps timeline -> disabled ("No further improvements needed").
        let _a1 = ws
            .add_media_to_timeline(aud, 0.0, 4.0, "12:00:00".to_owned())
            .unwrap();
        let _v4k = ws
            .add_media_to_timeline(uhd_30, 0.0, 4.0, "12:00:00".to_owned())
            .unwrap();
        let sum0 = ws.global_enhance_quality_summary();
        assert!(sum0.is_disabled);
        assert_eq!(sum0.eligible_clip_count, 0);
        assert_eq!(sum0.checkbox_tooltip(), "No further improvements needed");
        assert!(!ws.apply_global_enhance_quality());

        // Raising timeline FPS to 60fps makes the 4K 30fps video eligible for Optical flow ONLY.
        ws.details.frame_rate = "60.00fps".to_owned();
        let c4k = ws
            .timeline_clips
            .iter()
            .find(|c| c.media_id == uhd_30)
            .unwrap();
        let needs_4k = ws.global_enhance_quality_clip_needs(c4k);
        assert!(!needs_4k.enhance_quality, "4K (>1080p) must skip Enhance quality");
        assert!(needs_4k.optical_flow, "30fps on 60fps timeline needs Optical flow");

        // Adding 1080p photo (enhance only) & 720p 24fps video (both enhance + optical flow).
        let p1 = ws
            .add_media_to_timeline(hd_photo, 4.0, 4.0, "12:00:00".to_owned())
            .unwrap();
        let v720 = ws
            .add_media_to_timeline(hd_24, 8.0, 4.0, "12:00:00".to_owned())
            .unwrap();
        let needs_p1 = ws.global_enhance_quality_clip_needs(
            ws.timeline_clips.iter().find(|c| c.id == p1).unwrap(),
        );
        assert!(needs_p1.enhance_quality && !needs_p1.optical_flow);
        let needs_v720 = ws.global_enhance_quality_clip_needs(
            ws.timeline_clips.iter().find(|c| c.id == v720).unwrap(),
        );
        assert!(needs_v720.enhance_quality && needs_v720.optical_flow);
        assert_eq!(ws.global_enhance_quality_summary().eligible_clip_count, 3);

        // Locking Main track skips all clips on Main track.
        ws.toggle_track_locked(0);
        assert!(ws.global_enhance_quality_summary().is_disabled);
    }

    #[test]
    fn apply_modified_selective_remove_and_atomic_undo_match_capcut_10_2() {
        let mut ws = EditorWorkspaceState::new_project("QualityFlow", "C:/Projects");
        ws.details.frame_rate = "60.00fps".to_owned();
        let hd_30 = add_test_media(&mut ws, "clip1.mp4", MediaAssetKind::Video, 1920, 1080, 30.0);
        let sd_60 = add_test_media(&mut ws, "clip2.mp4", MediaAssetKind::Video, 1280, 720, 60.0);
        let c1 = ws
            .add_media_to_timeline(hd_30, 0.0, 4.0, "12:00:00".to_owned())
            .unwrap();

        // Pre-enable Enhance quality manually on c1.
        ws.timeline_clips
            .iter_mut()
            .find(|c| c.id == c1)
            .unwrap()
            .quick_tools
            .enhance_quality = true;

        // Apply Make video clearer: enables Optical flow (60fps) on c1 while keeping pre-existing
        // manual enhance_quality out of global_quality_enhance_auto_ids.
        assert!(ws.apply_global_enhance_quality());
        assert!(ws.global_edits[4]);
        assert!(ws.global_quality_enhance_auto_ids.is_empty());
        assert_eq!(ws.global_quality_optical_flow_auto_ids, vec![c1]);
        let c1_ref = ws.timeline_clips.iter().find(|c| c.id == c1).unwrap();
        assert!(c1_ref.quick_tools.enhance_quality);
        assert!(c1_ref.quick_tools.optical_flow);
        assert_eq!(c1_ref.quick_tools.optical_flow_fps, VideoOpticalFlowFps::Fps60);

        let s1 = ws.global_enhance_quality_summary();
        assert!(s1.is_checked && !s1.is_mix && !s1.is_modified);
        assert!(s1.needs_remove_confirmation());
        assert_eq!(s1.checkbox_tooltip(), "Remove");
        assert_eq!(s1.title_for_progress(45.67), "Making video clearer... 45.7%");
        assert_eq!(s1.title_for_progress(100.0), "Make video clearer");
        assert!(s1.show_analyze(45.67));
        assert!(!s1.show_analyze(100.0));
        assert!(!s1.show_modified(45.67, true));
        assert!(s1.show_modified(100.0, true));

        // Adding a new 720p 60fps clip while checked marks Project modified + mix state.
        let c2 = ws
            .add_media_to_timeline(sd_60, 4.0, 4.0, "12:00:01".to_owned())
            .unwrap();
        let s2 = ws.global_enhance_quality_summary();
        assert!(s2.is_checked && s2.is_mix && s2.is_modified);
        assert!(!s2.needs_remove_confirmation());
        assert_eq!(s2.checkbox_tooltip(), "Apply");
        assert!(s2.show_modified(100.0, false));

        // Re-applying covers c2 (enhance_quality only) without duplicating c1.
        assert!(ws.apply_global_enhance_quality());
        assert_eq!(ws.global_quality_enhance_auto_ids, vec![c2]);
        assert_eq!(ws.global_quality_optical_flow_auto_ids, vec![c1]);
        assert!(!ws.global_enhance_quality_summary().is_modified);

        // Removing reverts ONLY auto-applied flags: c1 keeps its manual enhance_quality, while
        // c1's auto optical_flow and c2's auto enhance_quality turn off.
        assert!(ws.remove_global_enhance_quality());
        assert!(!ws.global_edits[4]);
        let c1_after = ws.timeline_clips.iter().find(|c| c.id == c1).unwrap();
        let c2_after = ws.timeline_clips.iter().find(|c| c.id == c2).unwrap();
        assert!(c1_after.quick_tools.enhance_quality);
        assert!(!c1_after.quick_tools.optical_flow);
        assert!(!c2_after.quick_tools.enhance_quality);

        // Single atomic Undo restores both clips cleanly.
        assert!(ws.undo_timeline());
        let s_undo = ws.global_enhance_quality_summary();
        assert!(s_undo.is_checked && !s_undo.is_mix);
        assert!(
            ws.timeline_clips
                .iter()
                .find(|c| c.id == c1)
                .unwrap()
                .quick_tools
                .optical_flow
        );
        assert!(
            ws.timeline_clips
                .iter()
                .find(|c| c.id == c2)
                .unwrap()
                .quick_tools
                .enhance_quality
        );
    }

    #[test]
    fn manual_disable_and_multi_timeline_tabs_stay_synchronized() {
        let mut ws = EditorWorkspaceState::new_project("QualitySync", "C:/Projects");
        let hd = add_test_media(&mut ws, "clip.mp4", MediaAssetKind::Video, 1280, 720, 30.0);
        let c1 = ws
            .add_media_to_timeline(hd, 0.0, 4.0, "12:00:00".to_owned())
            .unwrap();
        assert!(ws.apply_global_enhance_quality());
        assert!(ws.global_edits[4]);

        // Switching to a second timeline isolates global_edits[4] and auto IDs.
        let t1 = ws.timelines.active_timeline_id;
        let t2 = ws.add_new_timeline().expect("add timeline 2");
        assert_ne!(t1, t2);
        assert!(!ws.global_edits[4]);
        assert!(ws.global_quality_enhance_auto_ids.is_empty());
        assert!(ws.global_quality_optical_flow_auto_ids.is_empty());

        assert!(ws.switch_to_timeline(t1));
        assert!(ws.global_edits[4]);
        assert_eq!(ws.global_quality_enhance_auto_ids, vec![c1]);

        // Manually turning off Enhance quality in Video > Basic clears global_edits[4].
        ws.select_single_timeline_clip(c1);
        assert!(ws.set_enhance_quality_enabled(false));
        assert!(!ws.global_edits[4]);
        assert!(ws.global_quality_enhance_auto_ids.is_empty());
        assert!(!ws.global_enhance_quality_summary().is_checked);
    }
}
