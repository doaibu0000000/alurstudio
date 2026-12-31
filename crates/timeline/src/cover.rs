//! Project Cover domain model for Timeline Cover tile, live Player hover preview,
//! single-step `"Select a cover"` dialog (`Select from video` | `Local` + `Save`),
//! `"Delete current cover?"` confirmation modal, Export preview sync, and `project_store` JSON
//! persistence.
//!
//! Pure domain types and business rules (zero UI / graphics / OS dependencies).

use std::path::PathBuf;

use crate::workspace::EditorWorkspaceState;

/// Persisted custom cover PNG filename stored inside the project's draft directory.
pub const DRAFT_CUSTOM_COVER_FILE: &str = "draft_custom_cover.png";

/// Dialog title and Timeline Cover tile tooltip (`"Select a cover"`).
pub const COVER_TITLE_SELECT: &str = "Select a cover";

/// Primary commit button label inside `"Select a cover"` (`"Save"`).
pub const COVER_SAVE_LABEL: &str = "Save";

/// Tooltip on Timeline Cover `×` button (`"Remove cover"`).
pub const COVER_REMOVE_TOOLTIP: &str = "Remove cover";

/// Delete cover confirmation modal title (`"Delete current cover?"`).
pub const COVER_DELETE_TITLE: &str = "Delete current cover?";

/// Delete cover confirmation modal body copy.
pub const COVER_DELETE_BODY: &str =
    "Current cover will be deleted. Project being edited will not be retained.";

/// Primary confirm button label in Cover delete modal (`"Confirm"`).
pub const COVER_DELETE_CONFIRM: &str = "Confirm";

/// Toast message shown after removing the active cover (`"Current cover deleted"`).
pub const COVER_DELETED_TOAST: &str = "Current cover deleted";

/// Source backing a customized project cover (`Select from video` or `Local`).
#[derive(Debug, Clone, PartialEq)]
pub enum CoverSourceKind {
    /// Video frame captured from the active timeline at `time_secs`.
    VideoFrame { time_secs: f64 },
    /// Local image imported from disk (`Select a cover image`).
    LocalImage { path: String },
}

impl Default for CoverSourceKind {
    fn default() -> Self {
        Self::VideoFrame { time_secs: 0.0 }
    }
}

/// Normalized `[0.0, 1.0]` locked-aspect crop box for local cover images (`VEBoxFrame`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoverCropRect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Default for CoverCropRect {
    fn default() -> Self {
        Self::full()
    }
}

impl CoverCropRect {
    #[must_use]
    pub const fn full() -> Self {
        Self {
            left: 0.0,
            top: 0.0,
            right: 1.0,
            bottom: 1.0,
        }
    }

    #[must_use]
    pub fn width(self) -> f32 {
        (self.right - self.left).max(0.0)
    }

    #[must_use]
    pub fn height(self) -> f32 {
        (self.bottom - self.top).max(0.0)
    }

    #[must_use]
    pub fn is_full(self) -> bool {
        self.left <= 0.002 && self.top <= 0.002 && self.right >= 0.998 && self.bottom >= 0.998
    }

    /// Clamps coordinates into `[0.0, 1.0]` while guaranteeing a non-degenerate box (`>= 0.05`).
    #[must_use]
    pub fn clamped(self) -> Self {
        let mut l = if self.left.is_finite() {
            self.left.clamp(0.0, 0.95)
        } else {
            0.0
        };
        let mut t = if self.top.is_finite() {
            self.top.clamp(0.0, 0.95)
        } else {
            0.0
        };
        let mut r = if self.right.is_finite() {
            self.right.clamp(0.05, 1.0)
        } else {
            1.0
        };
        let mut b = if self.bottom.is_finite() {
            self.bottom.clamp(0.05, 1.0)
        } else {
            1.0
        };
        if r - l < 0.05 {
            if l + 0.05 <= 1.0 {
                r = l + 0.05;
            } else {
                l = (r - 0.05).max(0.0);
            }
        }
        if b - t < 0.05 {
            if t + 0.05 <= 1.0 {
                b = t + 0.05;
            } else {
                t = (b - 0.05).max(0.0);
            }
        }
        Self {
            left: l,
            top: t,
            right: r,
            bottom: b,
        }
    }

    /// Computes the centered maximum-area normalized crop box inside `(src_w, src_h)` that
    /// matches `target_aspect` (`width / height`).
    #[must_use]
    pub fn fit_aspect_in_source(src_w: f32, src_h: f32, target_aspect: f32) -> Self {
        if !src_w.is_finite()
            || !src_h.is_finite()
            || !target_aspect.is_finite()
            || src_w <= 1.0
            || src_h <= 1.0
            || target_aspect <= 0.05
        {
            return Self::full();
        }
        let src_ar = src_w / src_h;
        if (src_ar - target_aspect).abs() < 0.01 {
            return Self::full();
        }
        if src_ar > target_aspect {
            let norm_w = (target_aspect / src_ar).clamp(0.05, 1.0);
            let pad = (1.0 - norm_w) * 0.5;
            Self {
                left: pad,
                top: 0.0,
                right: 1.0 - pad,
                bottom: 1.0,
            }
        } else {
            let norm_h = (src_ar / target_aspect).clamp(0.05, 1.0);
            let pad = (1.0 - norm_h) * 0.5;
            Self {
                left: 0.0,
                top: pad,
                right: 1.0,
                bottom: 1.0 - pad,
            }
        }
    }
}

/// Persisted custom Cover configuration attached to an active timeline/project.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProjectCoverConfig {
    pub source: CoverSourceKind,
    pub crop: CoverCropRect,
    /// Path to the saved custom cover PNG on disk, synced with Timeline, Export, and Home.
    pub rendered_cover_path: Option<String>,
    /// Monotonic update timestamp in milliseconds used to invalidate GPU textures cleanly.
    pub updated_at_ms: u64,
}

impl ProjectCoverConfig {
    #[must_use]
    pub fn from_video_frame(time_secs: f64) -> Self {
        Self {
            source: CoverSourceKind::VideoFrame {
                time_secs: if time_secs.is_finite() {
                    time_secs.max(0.0)
                } else {
                    0.0
                },
            },
            ..Self::default()
        }
    }

    #[must_use]
    pub fn from_local_image(path: String, crop: CoverCropRect) -> Self {
        Self {
            source: CoverSourceKind::LocalImage { path },
            crop: crop.clamped(),
            ..Self::default()
        }
    }
}

impl EditorWorkspaceState {
    /// Returns `true` when the active timeline has a saved project cover.
    #[must_use]
    pub fn has_custom_cover(&self) -> bool {
        self.project_cover.is_some()
    }

    /// Commits a saved project cover on the active timeline.
    pub fn set_project_cover(&mut self, mut config: ProjectCoverConfig) {
        config.crop = config.crop.clamped();
        self.project_cover = Some(config);
    }

    /// Removes the active timeline's custom cover and returns its rendered PNG path (if any).
    pub fn clear_project_cover(&mut self) -> Option<String> {
        self.project_cover
            .take()
            .and_then(|c| c.rendered_cover_path)
    }

    /// Target file path for the active timeline's persisted custom cover PNG inside the draft dir.
    #[must_use]
    pub fn custom_cover_file_path(&self) -> Option<PathBuf> {
        let folder = self.draft_folder_name.as_deref()?;
        if folder.trim().is_empty() {
            return None;
        }
        let tid = self.timelines.active_timeline_id;
        let fname = if tid <= 1 {
            DRAFT_CUSTOM_COVER_FILE.to_owned()
        } else {
            format!("draft_custom_cover_tl{tid}.png")
        };
        Some(PathBuf::from(&self.details.projects_root).join(folder).join(fname))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_domain_crop_and_multi_timeline_isolation() {
        let c_port = CoverCropRect::fit_aspect_in_source(1920.0, 1080.0, 9.0 / 16.0);
        assert!((c_port.top - 0.0).abs() < 1e-4 && (c_port.bottom - 1.0).abs() < 1e-4);
        assert!((c_port.width() - (9.0 / 16.0) / (16.0 / 9.0)).abs() < 1e-3);

        let c_land = CoverCropRect::fit_aspect_in_source(1080.0, 1920.0, 16.0 / 9.0);
        assert!((c_land.left - 0.0).abs() < 1e-4 && (c_land.right - 1.0).abs() < 1e-4);
        assert!((c_land.height() - (9.0 / 16.0) / (16.0 / 9.0)).abs() < 1e-3);

        let clamped = CoverCropRect {
            left: f32::NAN,
            top: 0.99,
            right: 0.01,
            bottom: 0.99,
        }
        .clamped();
        assert!(clamped.width() >= 0.05 && clamped.height() >= 0.05);

        // Multi-timeline isolation: Timeline 01 cover does not leak into Timeline 02.
        let mut ws = EditorWorkspaceState::new_project("CoverTest", "C:/Projects");
        assert!(!ws.has_custom_cover());
        let mut cfg = ProjectCoverConfig::from_video_frame(2.5);
        cfg.rendered_cover_path = Some("C:/Projects/CoverTest/draft_custom_cover.png".to_owned());
        ws.set_project_cover(cfg);
        assert!(ws.has_custom_cover());

        let tl2 = ws.add_new_timeline().expect("add Timeline 02");
        assert!(!ws.has_custom_cover());
        assert!(ws.switch_to_timeline(1));
        assert!(ws.has_custom_cover());

        let old_path = ws.clear_project_cover();
        assert_eq!(
            old_path.as_deref(),
            Some("C:/Projects/CoverTest/draft_custom_cover.png")
        );
        assert!(!ws.has_custom_cover());
        assert!(ws.switch_to_timeline(tl2));
        assert!(!ws.has_custom_cover());
    }
}
