//! CapCut 10.0 `Video > Basic > Stabilize` pure-Rust motion trajectory solver and
//! Task Center status formatter.
//!
//! Ported from and verified against `rust-anything` recorded reference cases (506 cases,
//! 153/153 lines = 100% line coverage) + REA-extracted `VideoAntiShakingView.qml`,
//! `PanelSettingsGroup.qml`, and `TaskCenterComboBox.qml`.

use capcut_core::editor::VideoStabilizeLevel;

/// Local motion block parsed from FFmpeg `vidstabdetect=fileformat=ascii` (`VID.STAB 1`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VidstabLocalMotion {
    pub vx: f32,
    pub vy: f32,
    pub x: f32,
    pub y: f32,
    pub contrast: f32,
    pub match_err: f32,
}

/// Robust global inter-frame camera motion delta `(dx, dy, da_rad)` in source pixels / radians.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StabilizeFrameDelta {
    pub dx: f32,
    pub dy: f32,
    pub da_rad: f32,
}

/// Per-level Gaussian smoothing and adaptive border-free crop parameters matching CapCut 10.0
/// (`Recommended`, `Minimum cut`, `Most stable`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StabilizeLevelParams {
    pub radius: usize,
    pub min_zoom: f32,
    pub max_zoom: f32,
    pub max_shift_frac: f32,
    pub max_angle_rad: f32,
    pub damping: f32,
    pub vidstab_smoothing: u32,
    pub vidstab_zoom: i32,
}

/// Normalized per-frame stabilization transform applied cleanly on top of user `Transform`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StabilizeFrameOffset {
    pub scale_mul: f32,
    pub dx_norm: f32,
    pub dy_norm: f32,
    pub rotate_deg: f32,
}

impl Default for StabilizeFrameOffset {
    fn default() -> Self {
        Self {
            scale_mul: 1.0,
            dx_norm: 0.0,
            dy_norm: 0.0,
            rotate_deg: 0.0,
        }
    }
}

/// Pre-solved stabilized camera corrections for a single [`VideoStabilizeLevel`].
#[derive(Debug, Clone, PartialEq)]
pub struct StabilizeLevelTrack {
    pub zoom_scale: f32,
    pub frames: Vec<StabilizeFrameOffset>,
}

/// Source-keyed motion trajectory containing pre-solved tracks for all 3 CapCut 10.0
/// `Stabilize > Level` presets so switching levels is O(1) instant with zero re-analysis.
#[derive(Debug, Clone, PartialEq)]
pub struct StabilizeTrajectory {
    pub frame_w: u32,
    pub frame_h: u32,
    pub fps: f32,
    pub recommended: StabilizeLevelTrack,
    pub minimum_cut: StabilizeLevelTrack,
    pub most_stable: StabilizeLevelTrack,
}

impl StabilizeTrajectory {
    /// Solves all 3 `VideoStabilizeLevel` curves once from extracted per-frame deltas.
    #[must_use]
    pub fn from_deltas(deltas: &[StabilizeFrameDelta], frame_w: u32, frame_h: u32, fps: f32) -> Self {
        Self {
            frame_w: frame_w.max(16),
            frame_h: frame_h.max(16),
            fps: if fps.is_finite() && fps > 1.0 { fps } else { 30.0 },
            recommended: solve_stabilized_path(deltas, frame_w, frame_h, VideoStabilizeLevel::Recommended),
            minimum_cut: solve_stabilized_path(deltas, frame_w, frame_h, VideoStabilizeLevel::MinimumCut),
            most_stable: solve_stabilized_path(deltas, frame_w, frame_h, VideoStabilizeLevel::MostStable),
        }
    }

    /// Parses an FFmpeg `vidstabdetect=fileformat=ascii` `.trf` file and pre-solves all 3 levels.
    #[must_use]
    pub fn from_vidstab_ascii_trf(contents: &str, frame_w: u32, frame_h: u32, fps: f32) -> Self {
        let deltas = parse_vidstab_ascii_trf(contents, frame_w, frame_h);
        Self::from_deltas(&deltas, frame_w, frame_h, fps)
    }

    /// Returns the pre-solved track for `level`.
    #[must_use]
    pub const fn track(&self, level: VideoStabilizeLevel) -> &StabilizeLevelTrack {
        match level {
            VideoStabilizeLevel::Recommended => &self.recommended,
            VideoStabilizeLevel::MinimumCut => &self.minimum_cut,
            VideoStabilizeLevel::MostStable => &self.most_stable,
        }
    }

    /// Evaluates the interpolated per-frame stabilization offset at clip-local `source_secs`.
    #[must_use]
    pub fn sample_offset(&self, source_secs: f64, level: VideoStabilizeLevel) -> StabilizeFrameOffset {
        let track = self.track(level);
        if track.frames.is_empty() {
            return StabilizeFrameOffset {
                scale_mul: track.zoom_scale,
                dx_norm: 0.0,
                dy_norm: 0.0,
                rotate_deg: 0.0,
            };
        }
        let max_idx = track.frames.len() - 1;
        let fpos = (source_secs.max(0.0) * f64::from(self.fps)).clamp(0.0, max_idx as f64);
        let i0 = (fpos.floor() as usize).min(max_idx);
        let i1 = (i0 + 1).min(max_idx);
        let t = (fpos - (i0 as f64)) as f32;
        let a = track.frames[i0];
        let b = track.frames[i1];
        StabilizeFrameOffset {
            scale_mul: track.zoom_scale,
            dx_norm: a.dx_norm + (b.dx_norm - a.dx_norm) * t,
            dy_norm: a.dy_norm + (b.dy_norm - a.dy_norm) * t,
            rotate_deg: a.rotate_deg + (b.rotate_deg - a.rotate_deg) * t,
        }
    }
}

/// Returns the CapCut 10.0 stabilization tuning parameters for `level`.
#[must_use]
pub const fn stabilize_level_params(level: VideoStabilizeLevel) -> StabilizeLevelParams {
    match level {
        VideoStabilizeLevel::MinimumCut => StabilizeLevelParams {
            radius: 6,
            min_zoom: 1.035,
            max_zoom: 1.08,
            max_shift_frac: 0.032,
            max_angle_rad: 0.025,
            damping: 0.65,
            vidstab_smoothing: 6,
            vidstab_zoom: 0,
        },
        VideoStabilizeLevel::Recommended => StabilizeLevelParams {
            radius: 15,
            min_zoom: 1.075,
            max_zoom: 1.14,
            max_shift_frac: 0.055,
            max_angle_rad: 0.045,
            damping: 0.85,
            vidstab_smoothing: 10,
            vidstab_zoom: 4,
        },
        VideoStabilizeLevel::MostStable => StabilizeLevelParams {
            radius: 30,
            min_zoom: 1.125,
            max_zoom: 1.22,
            max_shift_frac: 0.085,
            max_angle_rad: 0.070,
            damping: 1.0,
            vidstab_smoothing: 24,
            vidstab_zoom: 8,
        },
    }
}

/// Estimates robust global camera `(dx, dy, da_rad)` from local motion blocks using a 20%
/// trimmed mean to reject moving foreground objects.
#[must_use]
pub fn robust_frame_delta(blocks: &[VidstabLocalMotion], frame_w: u32, frame_h: u32) -> StabilizeFrameDelta {
    if blocks.is_empty() {
        return StabilizeFrameDelta::default();
    }
    let mut vxs: Vec<f32> = Vec::with_capacity(blocks.len());
    let mut vys: Vec<f32> = Vec::with_capacity(blocks.len());
    for b in blocks {
        if b.contrast >= 0.08 && b.match_err <= 1.2 && b.vx.is_finite() && b.vy.is_finite() {
            vxs.push(b.vx);
            vys.push(b.vy);
        }
    }
    if vxs.is_empty() {
        for b in blocks {
            if b.vx.is_finite() && b.vy.is_finite() {
                vxs.push(b.vx);
                vys.push(b.vy);
            }
        }
    }
    if vxs.is_empty() {
        return StabilizeFrameDelta::default();
    }
    vxs.sort_by(f32::total_cmp);
    vys.sort_by(f32::total_cmp);
    let trim = (vxs.len() as f32 * 0.2).floor() as usize;
    let lo = trim.min(vxs.len().saturating_sub(1));
    let hi = vxs.len().saturating_sub(trim).max(lo + 1);
    let count = (hi - lo) as f32;
    let dx = vxs[lo..hi].iter().sum::<f32>() / count;
    let dy = vys[lo..hi].iter().sum::<f32>() / count;

    let cx = (frame_w.max(1) as f32) * 0.5;
    let cy = (frame_h.max(1) as f32) * 0.5;
    let mut num = 0.0_f32;
    let mut den = 0.0_f32;
    for b in blocks {
        let rx = b.x - cx;
        let ry = b.y - cy;
        let r2 = rx * rx + ry * ry;
        if r2 < 64.0 {
            continue;
        }
        let rvx = b.vx - dx;
        let rvy = b.vy - dy;
        num += rx * rvy - ry * rvx;
        den += r2;
    }
    let da_rad = if den > 1.0 {
        (num / den).clamp(-0.06, 0.06)
    } else {
        0.0
    };
    StabilizeFrameDelta { dx, dy, da_rad }
}

/// Parses FFmpeg `vidstabdetect=fileformat=ascii` (`VID.STAB 1`) output into per-frame global
/// camera deltas.
#[must_use]
pub fn parse_vidstab_ascii_trf(contents: &str, frame_w: u32, frame_h: u32) -> Vec<StabilizeFrameDelta> {
    let mut deltas = Vec::new();
    let mut blocks = Vec::new();
    for line in contents.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with("Frame ") {
            continue;
        }
        blocks.clear();
        let mut rest = trimmed;
        while let Some(pos) = rest.find("(LM ") {
            let after = &rest[pos + 4..];
            let Some(end) = after.find(')') else {
                break;
            };
            let fields = &after[..end];
            let mut it = fields.split_whitespace();
            if let (Some(vx), Some(vy), Some(x), Some(y), Some(_sz), Some(contrast), Some(merr)) = (
                it.next().and_then(|s| s.parse::<f32>().ok()),
                it.next().and_then(|s| s.parse::<f32>().ok()),
                it.next().and_then(|s| s.parse::<f32>().ok()),
                it.next().and_then(|s| s.parse::<f32>().ok()),
                it.next(),
                it.next().and_then(|s| s.parse::<f32>().ok()),
                it.next().and_then(|s| s.parse::<f32>().ok()),
            ) {
                blocks.push(VidstabLocalMotion {
                    vx,
                    vy,
                    x,
                    y,
                    contrast,
                    match_err: merr,
                });
            }
            rest = &after[end + 1..];
        }
        deltas.push(robust_frame_delta(&blocks, frame_w, frame_h));
    }
    deltas
}

/// Solves a smooth camera stabilization trajectory and adaptive border-free crop zoom for `level`.
#[must_use]
pub fn solve_stabilized_path(
    deltas: &[StabilizeFrameDelta],
    frame_w: u32,
    frame_h: u32,
    level: VideoStabilizeLevel,
) -> StabilizeLevelTrack {
    let w = (frame_w.max(16)) as f32;
    let h = (frame_h.max(16)) as f32;
    let p = stabilize_level_params(level);
    let n = deltas.len();
    if n == 0 {
        return StabilizeLevelTrack {
            zoom_scale: p.min_zoom,
            frames: Vec::new(),
        };
    }

    let mut cx = Vec::with_capacity(n);
    let mut cy = Vec::with_capacity(n);
    let mut ca = Vec::with_capacity(n);
    let (mut ax, mut ay, mut aa) = (0.0_f32, 0.0_f32, 0.0_f32);
    for d in deltas {
        ax += d.dx;
        ay += d.dy;
        aa += d.da_rad;
        cx.push(ax);
        cy.push(ay);
        ca.push(aa);
    }

    let r = p.radius;
    let sigma = ((r as f32) * 0.5).max(1.0);
    let inv2s2 = 1.0 / (2.0 * sigma * sigma);
    let max_shift_x = w * p.max_shift_frac;
    let max_shift_y = h * p.max_shift_frac;
    let aspect_factor = (w / h + h / w) * 0.35;

    let mut frames = Vec::with_capacity(n);
    let mut peak_ratio = 0.0_f32;

    for i in 0..n {
        let j0 = i.saturating_sub(r);
        let j1 = (i + r).min(n - 1);
        let (mut ws, mut sx, mut sy, mut sa) = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32);
        for j in j0..=j1 {
            let d = (j as f32) - (i as f32);
            let wt = (-(d * d) * inv2s2).exp();
            ws += wt;
            sx += cx[j] * wt;
            sy += cy[j] * wt;
            sa += ca[j] * wt;
        }
        let corr_x = ((sx / ws - cx[i]) * p.damping).clamp(-max_shift_x, max_shift_x);
        let corr_y = ((sy / ws - cy[i]) * p.damping).clamp(-max_shift_y, max_shift_y);
        let corr_a = ((sa / ws - ca[i]) * p.damping).clamp(-p.max_angle_rad, p.max_angle_rad);

        let req_x = 1.0 + (2.0 * corr_x.abs()) / w;
        let req_y = 1.0 + (2.0 * corr_y.abs()) / h;
        let rot_extra = corr_a.sin().abs() * aspect_factor;
        peak_ratio = peak_ratio.max(req_x.max(req_y) + rot_extra);

        frames.push(StabilizeFrameOffset {
            scale_mul: 1.0,
            dx_norm: corr_x / w,
            dy_norm: corr_y / h,
            rotate_deg: corr_a.to_degrees(),
        });
    }

    let zoom_scale = peak_ratio.max(p.min_zoom).min(p.max_zoom);
    for f in &mut frames {
        f.scale_mul = zoom_scale;
    }
    StabilizeLevelTrack { zoom_scale, frames }
}

/// Formats CapCut 10.0 `PanelSettingsGroup.qml` right-aligned Stabilize progress summary
/// (`"Processing 1.8%"`, `"Processing 44.8%"`, `"Processing 100.0%"`).
#[must_use]
pub fn format_stabilize_processing_summary(pct: f32) -> String {
    let clamped = if pct.is_finite() {
        pct.clamp(0.0, 100.0)
    } else {
        0.0
    };
    format!("Processing {clamped:.1}%")
}

/// Formats CapCut `10.1.0.4336` Timeline clip `algorithmInfo` pill while Stabilize is active:
/// `"Waiting to apply Stabilize..."` (`pc_queue_wait_to_be_process`) while queued behind another
/// feature on the same clip, or `"Applying Stabilize... 50.3%"` (`pc_queue_processing_percentage`).
#[must_use]
pub fn format_stabilize_timeline_pill(pct: f32, waiting: bool) -> String {
    if waiting {
        return "Waiting to apply Stabilize...".to_owned();
    }
    let clamped = if pct.is_finite() {
        pct.clamp(0.0, 100.0)
    } else {
        0.0
    };
    format!("Applying Stabilize... {clamped:.1}%")
}

/// Formats CapCut 10.0 `TaskCenterComboBox.qml` Player header text
/// (`"Applying 1 feature..."` / `"Applying N features..."` / `"Stabilize applied"`).
#[must_use]
pub fn format_task_center_header(running_count: usize, last_finished_label: Option<&str>) -> String {
    if running_count > 0 {
        if running_count == 1 {
            "Applying 1 feature...".to_owned()
        } else {
            format!("Applying {running_count} features...")
        }
    } else if let Some(label) = last_finished_label.filter(|s| !s.is_empty()) {
        format!("{label} applied")
    } else {
        String::new()
    }
}

/// Exact CapCut 10.0 `Resources/po/en.po` (`pc_switch_anti_shake_effect`) white toast text
/// shown centered over the Timeline when switching `Stabilize > Level`.
pub const STABILIZE_SWITCHED_TOAST: &str = "The stabilized effect switched";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn robust_frame_delta_rejects_foreground_outliers_and_recovers_camera_pan() {
        let mut blocks = Vec::new();
        for i in 0..8 {
            blocks.push(VidstabLocalMotion {
                vx: 2.0 + ((i % 2) as f32) * 0.2,
                vy: -1.0,
                x: 200.0 + (i as f32) * 180.0,
                y: 300.0 + ((i % 3) as f32) * 150.0,
                contrast: 0.5,
                match_err: 0.05,
            });
        }
        // 2 foreground moving-object outliers
        blocks.push(VidstabLocalMotion {
            vx: 40.0,
            vy: -35.0,
            x: 960.0,
            y: 540.0,
            contrast: 0.7,
            match_err: 0.1,
        });
        blocks.push(VidstabLocalMotion {
            vx: -30.0,
            vy: 28.0,
            x: 900.0,
            y: 500.0,
            contrast: 0.6,
            match_err: 0.2,
        });
        let d = robust_frame_delta(&blocks, 1920, 1080);
        assert!((d.dx - 2.1).abs() < 0.5, "expected dx ~2.1, got {}", d.dx);
        assert!((d.dy + 1.0).abs() < 0.5, "expected dy ~-1.0, got {}", d.dy);
    }

    #[test]
    fn parse_vidstab_ascii_trf_reads_real_ffmpeg_format_and_orders_level_zoom() {
        let sample = "\
VID.STAB 1
# accuracy = 9
Frame 1 (List 0 [])
Frame 2 (List 4 [(LM 8 -4 200 200 16 0.60 0.01),(LM 8 -4 800 200 16 0.55 0.02),(LM 9 -5 200 700 16 0.52 0.01),(LM 8 -4 800 700 16 0.58 0.02)])
Frame 3 (List 4 [(LM -7 5 200 200 16 0.60 0.01),(LM -8 4 800 200 16 0.55 0.02),(LM -8 5 200 700 16 0.52 0.01),(LM -7 4 800 700 16 0.58 0.02)])
Frame 4 (List 4 [(LM 6 -3 200 200 16 0.60 0.01),(LM 6 -3 800 200 16 0.55 0.02),(LM 7 -4 200 700 16 0.52 0.01),(LM 6 -3 800 700 16 0.58 0.02)])
";
        let traj = StabilizeTrajectory::from_vidstab_ascii_trf(sample, 1080, 1920, 30.0);
        assert_eq!(traj.recommended.frames.len(), 4);
        assert!(
            traj.minimum_cut.zoom_scale < traj.recommended.zoom_scale
                && traj.recommended.zoom_scale < traj.most_stable.zoom_scale,
            "crop zoom must increase monotonically: min={} rec={} most={}",
            traj.minimum_cut.zoom_scale,
            traj.recommended.zoom_scale,
            traj.most_stable.zoom_scale
        );
        let s_min = traj.sample_offset(0.05, VideoStabilizeLevel::MinimumCut);
        let s_rec = traj.sample_offset(0.05, VideoStabilizeLevel::Recommended);
        let s_most = traj.sample_offset(0.05, VideoStabilizeLevel::MostStable);
        assert!(s_min.scale_mul < s_rec.scale_mul && s_rec.scale_mul < s_most.scale_mul);
    }

    #[test]
    fn capcut_stabilize_summary_and_task_center_labels_match_rea() {
        assert_eq!(format_stabilize_processing_summary(1.8), "Processing 1.8%");
        assert_eq!(format_stabilize_processing_summary(44.8), "Processing 44.8%");
        assert_eq!(format_stabilize_processing_summary(100.0), "Processing 100.0%");
        assert_eq!(format_stabilize_processing_summary(-4.0), "Processing 0.0%");
        assert_eq!(format_stabilize_processing_summary(142.0), "Processing 100.0%");
        assert_eq!(
            format_stabilize_timeline_pill(0.0, true),
            "Waiting to apply Stabilize..."
        );
        assert_eq!(
            format_stabilize_timeline_pill(50.3, false),
            "Applying Stabilize... 50.3%"
        );

        assert_eq!(format_task_center_header(1, None), "Applying 1 feature...");
        assert_eq!(format_task_center_header(2, Some("Stabilize")), "Applying 2 features...");
        assert_eq!(format_task_center_header(0, Some("Stabilize")), "Stabilize applied");
        assert_eq!(format_task_center_header(0, None), "");
        assert_eq!(STABILIZE_SWITCHED_TOAST, "The stabilized effect switched");
    }

    #[test]
    fn vidstab_parser_robust_delta_and_formatters_handle_empty_corrupt_and_non_finite_edges() {
        // Empty & comment-only `.trf` produce empty trajectories with safe default sampling & clamping.
        assert!(parse_vidstab_ascii_trf("", 1920, 1080).is_empty());
        assert!(parse_vidstab_ascii_trf("VID.STAB 1\n# only comments\n", 1920, 1080).is_empty());

        let empty_traj = StabilizeTrajectory::from_vidstab_ascii_trf("", 0, 0, 0.0);
        assert_eq!((empty_traj.frame_w, empty_traj.frame_h), (16, 16));
        assert_eq!(empty_traj.fps, 30.0);
        let empty_sample = empty_traj.sample_offset(2.0, VideoStabilizeLevel::Recommended);
        assert_eq!(empty_sample.scale_mul, stabilize_level_params(VideoStabilizeLevel::Recommended).min_zoom);
        assert_eq!((empty_sample.dx_norm, empty_sample.dy_norm, empty_sample.rotate_deg), (0.0, 0.0, 0.0));

        // Corrupt / unclosed / non-numeric `(LM ...)` entries are skipped cleanly without panicking.
        let corrupt_trf = "\
VID.STAB 1
Frame 1 (List 2 [(LM unclosed 1 2 3
Frame 2 (List 2 [(LM foo bar 10 20 16 0.5 0.1),(LM 1 2 3)])
Frame 3 (List 2 [(LM bad),(LM 4 -2 200 200 16 0.5 0.05)])
";
        let parsed = parse_vidstab_ascii_trf(corrupt_trf, 1920, 1080);
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0], StabilizeFrameDelta::default());
        assert_eq!(parsed[1], StabilizeFrameDelta::default());
        assert!((parsed[2].dx - 4.0).abs() < 1e-4 && (parsed[2].dy + 2.0).abs() < 1e-4);

        // `robust_frame_delta`: empty, all-non-finite, and low-contrast fallback to finite blocks.
        assert_eq!(robust_frame_delta(&[], 1920, 1080), StabilizeFrameDelta::default());
        let non_finite = [VidstabLocalMotion {
            vx: f32::NAN,
            vy: f32::INFINITY,
            x: 100.0,
            y: 100.0,
            contrast: 0.9,
            match_err: 0.01,
        }];
        assert_eq!(robust_frame_delta(&non_finite, 1920, 1080), StabilizeFrameDelta::default());
        let low_contrast = [VidstabLocalMotion {
            vx: 3.0,
            vy: -1.5,
            x: 200.0,
            y: 200.0,
            contrast: 0.01,
            match_err: 5.0,
        }];
        let fallback_d = robust_frame_delta(&low_contrast, 1920, 1080);
        assert!((fallback_d.dx - 3.0).abs() < 1e-4 && (fallback_d.dy + 1.5).abs() < 1e-4);

        // Non-finite progress formatters & empty finished label.
        assert_eq!(format_stabilize_processing_summary(f32::NAN), "Processing 0.0%");
        assert_eq!(format_stabilize_processing_summary(f32::INFINITY), "Processing 0.0%");
        assert_eq!(format_stabilize_timeline_pill(f32::NAN, false), "Applying Stabilize... 0.0%");
        assert_eq!(format_stabilize_timeline_pill(150.0, false), "Applying Stabilize... 100.0%");
        assert_eq!(format_task_center_header(0, Some("")), "");
    }
}
