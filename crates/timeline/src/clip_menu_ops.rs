//! Domain operations backing CapCut 10.0's Timeline Clip Right-Click Context Menu
//! (`TimeLineMenu.qml` / `TimeLineMenuViewModel` `0x182b6e000..0x182b8e000`):
//! - Copy / Paste attributes (selective categories + Keyframe timing: Maintain / Stretch to fit)
//! - Group (`Ctrl+G`) & Ungroup (`Ctrl+Shift+G`)
//! - Create / Undo compound clip (subproject) (`Alt+G` / `Alt+Shift+G`)
//! - Create multi-camera clip, angle switching, and flatten
//! - Split scenes at real detected cut timestamps
//! - Edit > Crop, Edit > Apply as a LIVE photo
//! - Trim clip source window & Replace clip media
//! - Sync video and audio (pure-Rust normalized PCM envelope cross-correlation + clip shift)
//! - Isolate voice (`Don't isolate voice` / `Remove vocal` / `Keep vocal`) & Restore LUT
//! - Variable speed curve animation (`Show variable speed animation` / `Curve speed`)
//! - Range (`In point` `I`, `Out point` `O`, `Select by clip` `Shift+X`, `Deselect` `Alt+X`)
//! - Saved Clip Presets (`Save preset`, pure JSON serialization without external crates)

use capcut_core::editor::{
    AUDIO_SPEED_MAX, AUDIO_SPEED_MIN, MediaAssetKind, ScalarKeyframe, TransformKeyframes,
    VideoBlendSettings, VideoTransform,
};

use crate::clip::{
    ClipCropRect, ClipExtendedMeta, ClipQuickTools, SpeedCurvePoint, TimelineClip,
};
use crate::edit_ops::{PHOTO_MAX_DURATION_SECS, TIMELINE_MIN_CLIP_DURATION_SECS};
use crate::workspace::EditorWorkspaceState;

/// CapCut 10.0 `PasteSegmentAttribute.qml` keyframe timing strategy (`Maintain` vs `Stretch to fit`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeyframeTimingMode {
    #[default]
    Maintain,
    StretchToFit,
}

/// Complete attribute snapshot captured by `Copy attributes` (`Ctrl+Shift+C`).
#[derive(Debug, Clone, PartialEq)]
pub struct CopiedClipAttributes {
    pub source_duration_secs: f64,
    pub transform: VideoTransform,
    pub transform_keyframes: TransformKeyframes,
    pub blend: VideoBlendSettings,
    pub crop: ClipCropRect,
    pub volume_db: f32,
    pub quick_tools: ClipQuickTools,
    pub speed_rate: f32,
    pub speed_curve_enabled: bool,
    pub speed_curve_points: Vec<SpeedCurvePoint>,
    pub restore_lut: Option<String>,
    pub active_effects: Vec<String>,
    /// CapCut `10.2.0.4372` Sticker `In` / `Out` / `Loop` animations `(in_id, in_dur, out_id, out_dur, loop_id, loop_speed)`.
    pub sticker_anim: Option<(Option<String>, f32, Option<String>, f32, Option<String>, f32)>,
    /// CapCut `10.2.0.4372` Fundamental Shape styling snapshot (copied across Shape clips).
    pub shape_style: Option<crate::clip::ClipShapeSpec>,
}

impl CopiedClipAttributes {
    #[must_use]
    pub fn from_clip(clip: &TimelineClip) -> Self {
        Self {
            source_duration_secs: clip.duration_secs(),
            transform: clip.transform,
            transform_keyframes: clip.transform_keyframes.clone(),
            blend: clip.blend,
            crop: clip.meta.crop,
            volume_db: clip.volume_db,
            quick_tools: clip.quick_tools,
            speed_rate: clip.meta.speed_rate,
            speed_curve_enabled: clip.meta.speed_curve_enabled,
            speed_curve_points: clip.meta.speed_curve_points.clone(),
            restore_lut: clip.meta.restore_lut.clone(),
            active_effects: clip.meta.active_effects.clone(),
            sticker_anim: clip.meta.sticker_meta.as_ref().map(|sm| {
                (
                    sm.in_anim_id.clone(),
                    sm.in_anim_duration_secs,
                    sm.out_anim_id.clone(),
                    sm.out_anim_duration_secs,
                    sm.loop_anim_id.clone(),
                    sm.loop_anim_speed_secs,
                )
            }),
            shape_style: clip.shape_spec().cloned(),
        }
    }

    #[must_use]
    pub fn has_keyframes(&self) -> bool {
        !self.transform_keyframes.is_empty()
    }
}

/// Category checkboxes shown in CapCut 10.0's `Paste attributes` modal (`PasteSegmentAttribute.qml`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PasteAttributesSelection {
    pub transform: bool,
    pub blend: bool,
    pub crop: bool,
    pub visual_effects: bool,
    pub restore_lut: bool,
    pub audio: bool,
    pub speed: bool,
    pub keyframe_timing: KeyframeTimingMode,
}

impl Default for PasteAttributesSelection {
    fn default() -> Self {
        Self {
            transform: true,
            blend: true,
            crop: true,
            visual_effects: true,
            restore_lut: true,
            audio: true,
            speed: true,
            keyframe_timing: KeyframeTimingMode::Maintain,
        }
    }
}

impl PasteAttributesSelection {
    #[must_use]
    pub const fn any_selected(self) -> bool {
        self.transform
            || self.blend
            || self.crop
            || self.visual_effects
            || self.restore_lut
            || self.audio
            || self.speed
    }
}

/// Saved user clip preset (`Save preset`, persisted to `clip_presets.json`).
#[derive(Debug, Clone, PartialEq)]
pub struct SavedClipPreset {
    pub name: String,
    pub include_transform: bool,
    pub include_blend: bool,
    pub include_effects: bool,
    pub include_audio: bool,
    pub scale_x: f32,
    pub scale_y: f32,
    pub pos_x: f32,
    pub pos_y: f32,
    pub rotation_deg: f32,
    pub uniform_scale: bool,
    pub blend_opacity: f32,
    pub volume_db: f32,
    pub auto_adjust: bool,
    pub auto_adjust_intensity: u8,
    pub color_match: bool,
    pub color_match_intensity: u8,
    pub enhance_quality: bool,
    pub stabilize: bool,
    pub reduce_image_noise: bool,
    pub reduce_noise: bool,
    pub enhance_voice: bool,
    pub normalize_loudness: bool,
    pub mirror_h: bool,
    pub restore_lut: Option<String>,
}

impl SavedClipPreset {
    #[must_use]
    pub fn from_clip(
        name: String,
        clip: &TimelineClip,
        include_transform: bool,
        include_blend: bool,
        include_effects: bool,
        include_audio: bool,
    ) -> Self {
        Self {
            name,
            include_transform,
            include_blend,
            include_effects,
            include_audio,
            scale_x: clip.transform.scale_x,
            scale_y: clip.transform.scale_y,
            pos_x: clip.transform.pos_x,
            pos_y: clip.transform.pos_y,
            rotation_deg: clip.transform.rotate_deg,
            uniform_scale: clip.transform.uniform_scale,
            blend_opacity: clip.blend.opacity,
            volume_db: clip.volume_db,
            auto_adjust: clip.quick_tools.auto_adjust,
            auto_adjust_intensity: clip.quick_tools.auto_adjust_intensity,
            color_match: clip.quick_tools.color_match,
            color_match_intensity: clip.quick_tools.color_match_intensity,
            enhance_quality: clip.quick_tools.enhance_quality,
            stabilize: clip.quick_tools.stabilize,
            reduce_image_noise: clip.quick_tools.reduce_image_noise,
            reduce_noise: clip.quick_tools.reduce_noise,
            enhance_voice: clip.quick_tools.enhance_voice,
            normalize_loudness: clip.quick_tools.normalize_loudness,
            mirror_h: clip.quick_tools.mirror_h,
            restore_lut: clip.meta.restore_lut.clone(),
        }
    }
}

fn escape_json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

/// Serializes saved clip presets to deterministic human-readable JSON (no external JSON crate needed).
#[must_use]
pub fn serialize_clip_presets_json(presets: &[SavedClipPreset]) -> String {
    let mut out = String::from("[\n");
    for (idx, p) in presets.iter().enumerate() {
        if idx > 0 {
            out.push_str(",\n");
        }
        let lut_json = match &p.restore_lut {
            Some(l) => format!("\"{}\"", escape_json_str(l)),
            None => "null".to_owned(),
        };
        out.push_str(&format!(
            "  {{\n    \"name\": \"{}\",\n    \"include_transform\": {},\n    \"include_blend\": {},\n    \"include_effects\": {},\n    \"include_audio\": {},\n    \"scale_x\": {:.4},\n    \"scale_y\": {:.4},\n    \"pos_x\": {:.4},\n    \"pos_y\": {:.4},\n    \"rotation_deg\": {:.4},\n    \"uniform_scale\": {},\n    \"blend_opacity\": {:.4},\n    \"volume_db\": {:.4},\n    \"auto_adjust\": {},\n    \"auto_adjust_intensity\": {},\n    \"color_match\": {},\n    \"color_match_intensity\": {},\n    \"enhance_quality\": {},\n    \"stabilize\": {},\n    \"reduce_image_noise\": {},\n    \"reduce_noise\": {},\n    \"enhance_voice\": {},\n    \"normalize_loudness\": {},\n    \"mirror_h\": {},\n    \"restore_lut\": {}\n  }}",
            escape_json_str(&p.name),
            p.include_transform,
            p.include_blend,
            p.include_effects,
            p.include_audio,
            p.scale_x,
            p.scale_y,
            p.pos_x,
            p.pos_y,
            p.rotation_deg,
            p.uniform_scale,
            p.blend_opacity,
            p.volume_db,
            p.auto_adjust,
            p.auto_adjust_intensity,
            p.color_match,
            p.color_match_intensity,
            p.enhance_quality,
            p.stabilize,
            p.reduce_image_noise,
            p.reduce_noise,
            p.enhance_voice,
            p.normalize_loudness,
            p.mirror_h,
            lut_json,
        ));
    }
    out.push_str("\n]\n");
    out
}

/// Parses clip presets previously serialized by `serialize_clip_presets_json`.
#[must_use]
pub fn parse_clip_presets_json(raw: &str) -> Vec<SavedClipPreset> {
    let mut presets = Vec::new();
    for block in raw.split('{').skip(1) {
        let Some(body) = block.split('}').next() else {
            continue;
        };
        let get_raw = |key: &str| -> Option<&str> {
            let needle = format!("\"{key}\":");
            let idx = body.find(&needle)?;
            let rest = body[idx + needle.len()..].trim_start();
            let end = rest.find([',', '\n', '\r']).unwrap_or(rest.len());
            Some(rest[..end].trim())
        };
        let get_str = |key: &str| -> Option<String> {
            let v = get_raw(key)?;
            if v == "null" {
                return None;
            }
            let inner = v.strip_prefix('"')?.strip_suffix('"')?;
            Some(inner.replace("\\\"", "\"").replace("\\\\", "\\"))
        };
        let get_bool = |key: &str, default: bool| -> bool {
            get_raw(key).map_or(default, |v| v == "true")
        };
        let get_f32 = |key: &str, default: f32| -> f32 {
            get_raw(key)
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(default)
        };
        let get_u8 = |key: &str, default: u8| -> u8 {
            get_raw(key)
                .and_then(|v| v.parse::<u8>().ok())
                .unwrap_or(default)
        };
        let Some(name) = get_str("name").filter(|n| !n.trim().is_empty()) else {
            continue;
        };
        presets.push(SavedClipPreset {
            name,
            include_transform: get_bool("include_transform", true),
            include_blend: get_bool("include_blend", true),
            include_effects: get_bool("include_effects", true),
            include_audio: get_bool("include_audio", true),
            scale_x: get_f32("scale_x", 100.0),
            scale_y: get_f32("scale_y", 100.0),
            pos_x: get_f32("pos_x", 0.0),
            pos_y: get_f32("pos_y", 0.0),
            rotation_deg: get_f32("rotation_deg", 0.0),
            uniform_scale: get_bool("uniform_scale", true),
            blend_opacity: get_f32("blend_opacity", 100.0),
            volume_db: get_f32("volume_db", 0.0),
            auto_adjust: get_bool("auto_adjust", false),
            auto_adjust_intensity: get_u8("auto_adjust_intensity", crate::clip::AUTO_ADJUST_DEFAULT_INTENSITY),
            color_match: get_bool("color_match", false),
            color_match_intensity: get_u8("color_match_intensity", crate::color_match::GLOBAL_COLOR_MATCH_DEFAULT_INTENSITY),
            enhance_quality: get_bool("enhance_quality", false),
            stabilize: get_bool("stabilize", false),
            reduce_image_noise: get_bool("reduce_image_noise", false),
            reduce_noise: get_bool("reduce_noise", false),
            enhance_voice: get_bool("enhance_voice", false),
            normalize_loudness: get_bool("normalize_loudness", false),
            mirror_h: get_bool("mirror_h", false),
            restore_lut: get_str("restore_lut"),
        });
    }
    presets
}

fn remap_keyframe_channel(
    src: &[ScalarKeyframe],
    src_dur: f64,
    dst_dur: f64,
    mode: KeyframeTimingMode,
) -> Vec<ScalarKeyframe> {
    let scale = match mode {
        KeyframeTimingMode::Maintain => 1.0,
        KeyframeTimingMode::StretchToFit => {
            if src_dur > 1e-4 {
                dst_dur / src_dur
            } else {
                1.0
            }
        }
    };
    src.iter()
        .filter_map(|kf| {
            let mapped = kf.offset_secs * scale;
            if mapped >= -1e-4 && mapped <= dst_dur + 1e-4 {
                Some(ScalarKeyframe {
                    offset_secs: mapped.clamp(0.0, dst_dur),
                    value: kf.value,
                })
            } else {
                None
            }
        })
        .collect()
}

/// Computes the exact time lag (in seconds) that shifts `secondary_env` so it aligns maximally
/// with `reference_env` via normalized cross-correlation over `[-max_lag_secs, +max_lag_secs]`.
///
/// Positive return value means `secondary` occurred LATER inside `reference`, so `secondary`
/// should be placed at `reference_start + lag_secs`.
/// Returns `Some((lag_secs, confidence))` when a meaningful peak (`confidence >= 0.25`) is found.
#[must_use]
pub fn estimate_audio_sync_lag_secs(
    reference_env: &[f32],
    secondary_env: &[f32],
    env_rate_hz: f64,
    max_lag_secs: f64,
) -> Option<(f64, f32)> {
    if reference_env.len() < 8 || secondary_env.len() < 8 || env_rate_hz <= 0.0 {
        return None;
    }
    let normalize = |buf: &[f32]| -> Vec<f32> {
        let mean = buf.iter().copied().sum::<f32>() / (buf.len() as f32);
        let centered: Vec<f32> = buf.iter().map(|&v| v - mean).collect();
        let energy = centered.iter().map(|v| v * v).sum::<f32>().sqrt();
        if energy <= 1e-6 {
            return Vec::new();
        }
        centered.into_iter().map(|v| v / energy).collect()
    };
    let a = normalize(reference_env);
    let b = normalize(secondary_env);
    if a.is_empty() || b.is_empty() {
        return None;
    }

    let max_lag = ((max_lag_secs.abs() * env_rate_hz).round() as isize)
        .min((a.len().max(b.len()) as isize) - 4)
        .max(0);
    let mut best_lag: isize = 0;
    let mut best_score: f32 = f32::NEG_INFINITY;
    let mut best_corr: f32 = 0.0;
    let min_overlap = 8usize.min(a.len()).min(b.len());

    for lag in -max_lag..=max_lag {
        let a_start = lag.max(0) as usize;
        let b_start = (-lag).max(0) as usize;
        if a_start >= a.len() || b_start >= b.len() {
            continue;
        }
        let overlap = (a.len() - a_start).min(b.len() - b_start);
        if overlap < min_overlap {
            continue;
        }
        let inv_n = 1.0 / (overlap as f32);
        let mut mean_a = 0.0_f32;
        let mut mean_b = 0.0_f32;
        for i in 0..overlap {
            mean_a += a[a_start + i];
            mean_b += b[b_start + i];
        }
        mean_a *= inv_n;
        mean_b *= inv_n;

        let mut cov = 0.0_f32;
        let mut var_a = 0.0_f32;
        let mut var_b = 0.0_f32;
        for i in 0..overlap {
            let da = a[a_start + i] - mean_a;
            let db = b[b_start + i] - mean_b;
            cov += da * db;
            var_a += da * da;
            var_b += db * db;
        }
        let denom = (var_a * var_b).sqrt();
        if denom <= 1e-4 {
            continue;
        }
        let pearson = cov / denom;
        // Maximize energy-weighted local covariance (`cov = pearson * sqrt(var_a * var_b)`)
        // so quiet/short-edge overlaps can never beat the true full-signal alignment peak.
        if cov > best_score {
            best_score = cov;
            best_corr = pearson;
            best_lag = lag;
        }
    }

    if best_corr.is_finite() && best_corr >= 0.25 && best_score > 1e-3 {
        Some(((best_lag as f64) / env_rate_hz, best_corr))
    } else {
        None
    }
}

/// Default 5-point montage curve preset for `Show variable speed animation` / `Curve speed`.
#[must_use]
pub fn default_variable_speed_curve() -> Vec<SpeedCurvePoint> {
    vec![
        SpeedCurvePoint { t: 0.0, speed: 1.0 },
        SpeedCurvePoint { t: 0.25, speed: 2.0 },
        SpeedCurvePoint { t: 0.5, speed: 0.5 },
        SpeedCurvePoint { t: 0.75, speed: 1.8 },
        SpeedCurvePoint { t: 1.0, speed: 1.0 },
    ]
}

impl EditorWorkspaceState {
    fn push_clip_menu_undo(&mut self) {
        let undo_idx = self.timeline_undo_stack.len();
        self.caption_undo_stack.retain(|(i, _)| *i < undo_idx);
        self.marker_undo_stack.retain(|(i, _)| *i < undo_idx);
        self.timeline_undo_stack.push(self.timeline_clips.clone());
        self.timeline_redo_stack.clear();
        self.caption_redo_stack.clear();
        self.marker_redo_stack.clear();
    }

    /// Captures attributes from the currently selected lead clip (`Copy attributes`, `Ctrl+Shift+C`).
    #[must_use]
    pub fn copy_selected_clip_attributes(&self) -> Option<CopiedClipAttributes> {
        self.selected_timeline_clip().map(CopiedClipAttributes::from_clip)
    }

    /// Applies selected attribute categories from `attrs` to all selected unlocked clips with atomic Undo
    /// (`Paste attributes`, `Ctrl+Shift+V`, `PasteSegmentAttribute.qml`).
    pub fn paste_attributes_to_selected_clips(
        &mut self,
        attrs: &CopiedClipAttributes,
        sel: PasteAttributesSelection,
    ) -> usize {
        if !sel.any_selected() {
            return 0;
        }
        let targets: Vec<u64> = self
            .selected_timeline_clip_ids_effective()
            .into_iter()
            .filter(|id| {
                self.timeline_clips
                    .iter()
                    .find(|c| c.id == *id)
                    .is_some_and(|c| !self.is_track_locked(c.track_index))
            })
            .collect();
        if targets.is_empty() {
            return 0;
        }
        self.push_clip_menu_undo();
        let mut count = 0usize;
        for clip in &mut self.timeline_clips {
            if !targets.contains(&clip.id) {
                continue;
            }
            let dst_dur = clip.duration_secs();
            if sel.transform {
                clip.transform = attrs.transform;
                clip.transform_keyframes.scale_x = remap_keyframe_channel(
                    &attrs.transform_keyframes.scale_x,
                    attrs.source_duration_secs,
                    dst_dur,
                    sel.keyframe_timing,
                );
                clip.transform_keyframes.scale_y = remap_keyframe_channel(
                    &attrs.transform_keyframes.scale_y,
                    attrs.source_duration_secs,
                    dst_dur,
                    sel.keyframe_timing,
                );
                clip.transform_keyframes.pos_x = remap_keyframe_channel(
                    &attrs.transform_keyframes.pos_x,
                    attrs.source_duration_secs,
                    dst_dur,
                    sel.keyframe_timing,
                );
                clip.transform_keyframes.pos_y = remap_keyframe_channel(
                    &attrs.transform_keyframes.pos_y,
                    attrs.source_duration_secs,
                    dst_dur,
                    sel.keyframe_timing,
                );
                clip.transform_keyframes.rotate_deg = remap_keyframe_channel(
                    &attrs.transform_keyframes.rotate_deg,
                    attrs.source_duration_secs,
                    dst_dur,
                    sel.keyframe_timing,
                );
            }
            if sel.blend {
                clip.blend = attrs.blend;
                clip.transform_keyframes.opacity = remap_keyframe_channel(
                    &attrs.transform_keyframes.opacity,
                    attrs.source_duration_secs,
                    dst_dur,
                    sel.keyframe_timing,
                );
            }
            if sel.crop && !clip.is_sticker_clip() {
                clip.meta.crop = attrs.crop;
            }
            if sel.visual_effects {
                clip.quick_tools.mirror_h = attrs.quick_tools.mirror_h;
                if let Some(ref mut sm) = clip.meta.sticker_meta {
                    if let Some((in_id, in_d, out_id, out_d, loop_id, loop_s)) = &attrs.sticker_anim
                    {
                        sm.in_anim_id = in_id.clone();
                        sm.in_anim_duration_secs = *in_d;
                        sm.out_anim_id = out_id.clone();
                        sm.out_anim_duration_secs = *out_d;
                        sm.loop_anim_id = loop_id.clone();
                        sm.loop_anim_speed_secs = *loop_s;
                    }
                    if let (Some(dst_sh), Some(src_sh)) = (&mut sm.shape, &attrs.shape_style) {
                        dst_sh.opacity_pct = src_sh.opacity_pct;
                        if !dst_sh.is_line_shape() {
                            dst_sh.fill_enabled = src_sh.fill_enabled;
                            dst_sh.fill_mode = src_sh.fill_mode;
                            dst_sh.fill_color_rgb = src_sh.fill_color_rgb;
                            dst_sh.fill_gradient_end_rgb = src_sh.fill_gradient_end_rgb;
                            dst_sh.fill_gradient_angle_deg = src_sh.fill_gradient_angle_deg;
                            dst_sh.fill_opacity_pct = src_sh.fill_opacity_pct;
                        }
                        dst_sh.stroke_enabled = src_sh.stroke_enabled;
                        dst_sh.stroke_style = src_sh.stroke_style;
                        dst_sh.stroke_color_rgb = src_sh.stroke_color_rgb;
                        dst_sh.stroke_weight = src_sh.stroke_weight;
                        dst_sh.stroke_opacity_pct = src_sh.stroke_opacity_pct;
                        if dst_sh.supports_corner_radius() {
                            dst_sh.radius_enabled = src_sh.radius_enabled;
                            dst_sh.corner_radius = src_sh.corner_radius;
                            dst_sh.per_corner_enabled = src_sh.per_corner_enabled;
                            dst_sh.corner_radii = src_sh.corner_radii;
                        }
                        dst_sh.shadow_enabled = src_sh.shadow_enabled;
                        dst_sh.shadow_color_rgb = src_sh.shadow_color_rgb;
                        dst_sh.shadow_distance = src_sh.shadow_distance;
                        dst_sh.shadow_angle_deg = src_sh.shadow_angle_deg;
                        dst_sh.shadow_opacity_pct = src_sh.shadow_opacity_pct;
                    }
                } else {
                    clip.quick_tools.auto_removal = attrs.quick_tools.auto_removal;
                    clip.quick_tools.auto_removal_feather = attrs.quick_tools.auto_removal_feather;
                    clip.quick_tools.auto_removal_expand = attrs.quick_tools.auto_removal_expand;
                    clip.quick_tools.auto_adjust = attrs.quick_tools.auto_adjust;
                    clip.quick_tools.auto_adjust_intensity = attrs.quick_tools.auto_adjust_intensity;
                    clip.quick_tools.color_match = attrs.quick_tools.color_match;
                    clip.quick_tools.color_match_intensity = attrs.quick_tools.color_match_intensity;
                    clip.quick_tools.stabilize = attrs.quick_tools.stabilize;
                    clip.quick_tools.stabilize_level = attrs.quick_tools.stabilize_level;
                    clip.quick_tools.enhance_quality = attrs.quick_tools.enhance_quality;
                    clip.quick_tools.enhance_quality_level = attrs.quick_tools.enhance_quality_level;
                    clip.quick_tools.reduce_image_noise = attrs.quick_tools.reduce_image_noise;
                    clip.quick_tools.reduce_image_noise_level =
                        attrs.quick_tools.reduce_image_noise_level;
                    clip.quick_tools.optical_flow = attrs.quick_tools.optical_flow;
                    clip.quick_tools.optical_flow_fps = attrs.quick_tools.optical_flow_fps;
                    clip.meta.active_effects = attrs.active_effects.clone();
                }
            }
            if sel.restore_lut && !clip.is_sticker_clip() {
                clip.meta.restore_lut = attrs.restore_lut.clone();
            }
            if sel.audio {
                clip.volume_db = attrs.volume_db;
                clip.quick_tools.reduce_noise = attrs.quick_tools.reduce_noise;
                clip.quick_tools.enhance_voice = attrs.quick_tools.enhance_voice;
                clip.quick_tools.normalize_loudness = attrs.quick_tools.normalize_loudness;
                clip.quick_tools.vocal_isolation = attrs.quick_tools.vocal_isolation;
                clip.quick_tools.vocal_isolation_keep = attrs.quick_tools.vocal_isolation_keep;
            }
            if sel.speed {
                clip.quick_tools.reversed = attrs.quick_tools.reversed;
                clip.meta.speed_rate = attrs.speed_rate;
                clip.meta.speed_curve_enabled = attrs.speed_curve_enabled;
                clip.meta.speed_curve_points = attrs.speed_curve_points.clone();
            }
            count += 1;
        }
        count
    }

    /// Returns `true` when `Group` (`Ctrl+G`) is enabled: `>= 2` unlocked clips selected that are
    /// not already all members of the exact same group.
    #[must_use]
    pub fn can_group_selected_clips(&self) -> bool {
        let unlocked: Vec<&TimelineClip> = self
            .selected_timeline_clip_ids_effective()
            .into_iter()
            .filter_map(|id| self.timeline_clips.iter().find(|c| c.id == id))
            .filter(|c| !self.is_track_locked(c.track_index))
            .collect();
        if unlocked.len() < 2 {
            return false;
        }
        let first_gid = unlocked[0].meta.group_id;
        !(first_gid.is_some() && unlocked.iter().all(|c| c.meta.group_id == first_gid))
    }

    /// Returns `true` when `Ungroup` (`Ctrl+Shift+G`) is enabled: at least 1 selected unlocked clip
    /// currently belongs to a group.
    #[must_use]
    pub fn can_ungroup_selected_clips(&self) -> bool {
        self.selected_timeline_clip_ids_effective()
            .into_iter()
            .filter_map(|id| self.timeline_clips.iter().find(|c| c.id == id))
            .any(|c| !self.is_track_locked(c.track_index) && c.meta.group_id.is_some())
    }

    /// Groups all selected unlocked clips under a fresh `group_id` (`Group`, `Ctrl+G`) with Undo.
    pub fn group_selected_timeline_clips(&mut self) -> Option<u64> {
        if !self.can_group_selected_clips() {
            return None;
        }
        let targets: Vec<u64> = self
            .selected_timeline_clip_ids_effective()
            .into_iter()
            .filter(|id| {
                self.timeline_clips
                    .iter()
                    .find(|c| c.id == *id)
                    .is_some_and(|c| !self.is_track_locked(c.track_index))
            })
            .collect();
        self.push_clip_menu_undo();
        let gid = self.next_clip_group_id.max(1);
        self.next_clip_group_id = gid + 1;
        for c in &mut self.timeline_clips {
            if targets.contains(&c.id) {
                c.meta.group_id = Some(gid);
            }
        }
        self.set_timeline_clip_selection(targets);
        Some(gid)
    }

    /// Ungroups all selected unlocked clips (`Ungroup`, `Ctrl+Shift+G`) and cleans up any singleton
    /// leftovers left behind in affected groups, with atomic Undo.
    pub fn ungroup_selected_timeline_clips(&mut self) -> bool {
        if !self.can_ungroup_selected_clips() {
            return false;
        }
        let targets: Vec<u64> = self
            .selected_timeline_clip_ids_effective()
            .into_iter()
            .filter(|id| {
                self.timeline_clips
                    .iter()
                    .find(|c| c.id == *id)
                    .is_some_and(|c| !self.is_track_locked(c.track_index))
            })
            .collect();
        self.push_clip_menu_undo();
        let mut affected_gids = Vec::new();
        for c in &mut self.timeline_clips {
            if targets.contains(&c.id)
                && let Some(g) = c.meta.group_id.take()
                && !affected_gids.contains(&g)
            {
                affected_gids.push(g);
            }
        }
        // Clean up any group left with < 2 members.
        for g in affected_gids {
            let count = self
                .timeline_clips
                .iter()
                .filter(|c| c.meta.group_id == Some(g))
                .count();
            if count < 2 {
                for c in &mut self.timeline_clips {
                    if c.meta.group_id == Some(g) {
                        c.meta.group_id = None;
                    }
                }
            }
        }
        true
    }

    /// Returns `true` when the active selection is a single unlocked compound clip (`Undo compound clip`).
    #[must_use]
    pub fn can_undo_compound_selection(&self) -> bool {
        let sel = self.selected_timeline_clip_ids_effective();
        sel.len() == 1
            && self
                .timeline_clips
                .iter()
                .find(|c| c.id == sel[0])
                .is_some_and(|c| !self.is_track_locked(c.track_index) && c.is_compound())
    }

    /// Wraps all selected unlocked clips into a single nested compound clip (`Create compound clip
    /// (subproject)`, `Alt+G`) with atomic Undo.
    pub fn create_compound_clip_from_selection(&mut self) -> Option<u64> {
        let targets: Vec<TimelineClip> = self
            .selected_timeline_clip_ids_effective()
            .into_iter()
            .filter_map(|id| self.timeline_clips.iter().find(|c| c.id == id).cloned())
            .filter(|c| !self.is_track_locked(c.track_index))
            .collect();
        if targets.is_empty() {
            return None;
        }
        let target_ids: Vec<u64> = targets.iter().map(|c| c.id).collect();
        let min_start = targets
            .iter()
            .map(|c| c.start_secs)
            .fold(f64::INFINITY, f64::min);
        let max_end = targets
            .iter()
            .map(TimelineClip::end_secs)
            .fold(0.0_f64, f64::max);
        let span = (max_end - min_start).max(TIMELINE_MIN_CLIP_DURATION_SECS);
        let lead = targets
            .iter()
            .min_by_key(|c| c.track_index)
            .unwrap_or(&targets[0])
            .clone();

        self.push_clip_menu_undo();
        let comp_id = self.next_timeline_clip_id;
        self.next_timeline_clip_id += 1;
        let idx_num = self.next_compound_idx.max(1);
        self.next_compound_idx = idx_num + 1;

        let mut rel_children = Vec::with_capacity(targets.len());
        for mut ch in targets {
            ch.start_secs = (ch.start_secs - min_start).max(0.0);
            rel_children.push(ch);
        }

        let meta = ClipExtendedMeta {
            compound_children: rel_children,
            custom_label: Some(format!("Compound clip {idx_num}")),
            ..ClipExtendedMeta::default()
        };

        let compound_clip = TimelineClip {
            id: comp_id,
            media_id: lead.media_id,
            track_index: lead.track_index,
            start_secs: min_start,
            trim_in_secs: 0.0,
            trim_out_secs: span,
            transform: VideoTransform::default(),
            transform_keyframes: TransformKeyframes::default(),
            blend: VideoBlendSettings::default(),
            volume_db: 0.0,
            disabled: false,
            quick_tools: ClipQuickTools::default(),
            meta,
        };

        self.timeline_clips.retain(|c| !target_ids.contains(&c.id));
        self.timeline_clips.push(compound_clip);
        self.compact_empty_overlay_tracks();
        self.select_single_timeline_clip(comp_id);
        Some(comp_id)
    }

    /// Dissolves the selected compound clip back into its nested child clips at the compound clip's
    /// current timeline position (`Undo compound clip (subproject)`, `Alt+Shift+G`) with atomic Undo.
    pub fn undo_compound_clip_selected(&mut self) -> Vec<u64> {
        if !self.can_undo_compound_selection() {
            return Vec::new();
        }
        let comp_id = self.selected_timeline_clip_ids_effective()[0];
        let Some(pos) = self.timeline_clips.iter().position(|c| c.id == comp_id) else {
            return Vec::new();
        };
        let comp = self.timeline_clips[pos].clone();
        self.push_clip_menu_undo();
        self.timeline_clips.remove(pos);

        let mut restored_ids = Vec::with_capacity(comp.meta.compound_children.len());
        for mut child in comp.meta.compound_children {
            let nid = self.next_timeline_clip_id;
            self.next_timeline_clip_id += 1;
            child.id = nid;
            child.start_secs = (comp.start_secs + child.start_secs).max(0.0);
            restored_ids.push(nid);
            self.timeline_clips.push(child);
        }
        self.sync_overlay_tracks();
        self.set_timeline_clip_selection(restored_ids.clone());
        restored_ids
    }

    /// Creates a real multi-camera clip container from `>= 2` selected unlocked A/V clips
    /// (`Create multi-camera clip [Free]`) with atomic Undo.
    pub fn create_multicam_clip_from_selection(&mut self) -> Option<u64> {
        let targets: Vec<TimelineClip> = self
            .selected_timeline_clip_ids_effective()
            .into_iter()
            .filter_map(|id| self.timeline_clips.iter().find(|c| c.id == id).cloned())
            .filter(|c| !self.is_track_locked(c.track_index))
            .collect();
        if targets.len() < 2 {
            return None;
        }
        let target_ids: Vec<u64> = targets.iter().map(|c| c.id).collect();
        let min_start = targets
            .iter()
            .map(|c| c.start_secs)
            .fold(f64::INFINITY, f64::min);
        let max_dur = targets
            .iter()
            .map(TimelineClip::duration_secs)
            .fold(TIMELINE_MIN_CLIP_DURATION_SECS, f64::max);
        let lead = targets
            .iter()
            .min_by_key(|c| c.track_index)
            .unwrap_or(&targets[0])
            .clone();

        self.push_clip_menu_undo();
        let mc_id = self.next_timeline_clip_id;
        self.next_timeline_clip_id += 1;
        let idx_num = self.next_multicam_idx.max(1);
        self.next_multicam_idx = idx_num + 1;

        let meta = ClipExtendedMeta {
            multicam_angles: targets,
            active_multicam_idx: 0,
            custom_label: Some(format!("Multi-camera clip {idx_num}")),
            ..ClipExtendedMeta::default()
        };

        let mc_clip = TimelineClip {
            id: mc_id,
            media_id: lead.media_id,
            track_index: lead.track_index,
            start_secs: min_start,
            trim_in_secs: lead.trim_in_secs,
            trim_out_secs: lead.trim_in_secs + max_dur,
            transform: lead.transform,
            transform_keyframes: TransformKeyframes::default(),
            blend: lead.blend,
            volume_db: lead.volume_db,
            disabled: false,
            quick_tools: ClipQuickTools::default(),
            meta,
        };

        self.timeline_clips.retain(|c| !target_ids.contains(&c.id));
        self.timeline_clips.push(mc_clip);
        self.compact_empty_overlay_tracks();
        self.select_single_timeline_clip(mc_id);
        Some(mc_id)
    }

    /// Switches the active camera angle of a selected multi-camera clip (`0..angles.len()`).
    pub fn switch_multicam_angle(&mut self, clip_id: u64, angle_idx: usize) -> bool {
        let Some(pos) = self.timeline_clips.iter().position(|c| c.id == clip_id) else {
            return false;
        };
        if self.is_track_locked(self.timeline_clips[pos].track_index) {
            return false;
        }
        let angles_len = self.timeline_clips[pos].meta.multicam_angles.len();
        if angle_idx >= angles_len || self.timeline_clips[pos].meta.active_multicam_idx == angle_idx
        {
            return false;
        }
        self.push_clip_menu_undo();
        let angle = self.timeline_clips[pos].meta.multicam_angles[angle_idx].clone();
        self.timeline_clips[pos].meta.active_multicam_idx = angle_idx;
        self.timeline_clips[pos].media_id = angle.media_id;
        true
    }

    /// Flattens a multi-camera clip into a standard single video clip using its active angle.
    pub fn flatten_multicam_clip(&mut self, clip_id: u64) -> bool {
        let Some(pos) = self.timeline_clips.iter().position(|c| c.id == clip_id) else {
            return false;
        };
        if self.is_track_locked(self.timeline_clips[pos].track_index)
            || !self.timeline_clips[pos].is_multicam()
        {
            return false;
        }
        self.push_clip_menu_undo();
        self.timeline_clips[pos].meta.multicam_angles.clear();
        self.timeline_clips[pos].meta.active_multicam_idx = 0;
        self.timeline_clips[pos].meta.custom_label = None;
        true
    }

    /// Splits a timeline clip cleanly at detected source timestamps (`cut_source_secs` in seconds
    /// relative to source media `0.0`) with a single atomic Undo snapshot. Preserves `speed_rate`,
    /// `reversed` playback order, audio fade-in/fade-out edges, transform keyframes, and
    /// clip-attached `TimelineMarker`s (synchronized with `marker_undo_stack`).
    /// Returns the total number of resulting clips (`0` if no valid interior cut points exist).
    pub fn split_timeline_clip_at_source_times(
        &mut self,
        clip_id: u64,
        cut_source_secs: &[f64],
    ) -> usize {
        let Some(idx) = self.timeline_clips.iter().position(|c| c.id == clip_id) else {
            return 0;
        };
        let clip = self.timeline_clips[idx].clone();
        if self.is_track_locked(clip.track_index) {
            return 0;
        }
        let mut cuts: Vec<f64> = cut_source_secs
            .iter()
            .copied()
            .filter(|&t| {
                t.is_finite() && t > clip.trim_in_secs + 0.15 && t < clip.trim_out_secs - 0.15
            })
            .collect();
        cuts.sort_by(f64::total_cmp);
        let mut deduped: Vec<f64> = Vec::with_capacity(cuts.len());
        for t in cuts {
            if deduped.last().is_none_or(|&prev| t - prev >= 0.2) {
                deduped.push(t);
            }
        }
        if deduped.is_empty() {
            return 0;
        }

        let mut bounds = Vec::with_capacity(deduped.len() + 2);
        bounds.push(clip.trim_in_secs);
        bounds.extend(deduped);
        bounds.push(clip.trim_out_secs);

        // Build `(seg_in, seg_out)` intervals in left-to-right Timeline order.
        // Reversed clips traverse source time from `trim_out_secs` down to `trim_in_secs`.
        let mut intervals: Vec<(f64, f64)> = bounds.windows(2).map(|w| (w[0], w[1])).collect();
        if clip.quick_tools.reversed {
            intervals.reverse();
        }

        let rate = f64::from(clip.meta.speed_rate.clamp(AUDIO_SPEED_MIN, AUDIO_SPEED_MAX));
        let total_parts = intervals.len();
        let orig_fade_in = clip.meta.audio_basic.fade_in_secs;
        let orig_fade_out = clip.meta.audio_basic.fade_out_secs;
        let prev_markers = self.timeline_markers.clone();

        self.push_clip_menu_undo();
        let undo_idx = self.timeline_undo_stack.len().saturating_sub(1);

        let mut remaining_kf = clip.transform_keyframes.clone();
        let mut seg_ranges: Vec<(u64, f64, f64)> = Vec::with_capacity(total_parts);
        let mut cursor_start = clip.start_secs;

        for (p, &(seg_in, seg_out)) in intervals.iter().enumerate() {
            let seg_tl_dur = ((seg_out - seg_in) / rate).max(0.1);
            let seg_kf = if p + 1 < total_parts {
                let (left_kf, right_kf) = remaining_kf.slice_for_split(seg_tl_dur);
                remaining_kf = right_kf;
                left_kf
            } else {
                std::mem::take(&mut remaining_kf)
            };

            if p == 0 {
                let first = &mut self.timeline_clips[idx];
                first.start_secs = cursor_start;
                first.trim_in_secs = seg_in;
                first.trim_out_secs = seg_out;
                first.transform_keyframes = seg_kf;
                first.meta.audio_basic.fade_in_secs = orig_fade_in.min(seg_tl_dur as f32);
                first.meta.audio_basic.fade_out_secs = 0.0;
                seg_ranges.push((clip.id, seg_in, seg_out));
            } else {
                let new_id = self.next_timeline_clip_id;
                self.next_timeline_clip_id += 1;
                let mut seg_tools = clip.quick_tools;
                seg_tools.extracted_audio_clip_id = None;
                let mut seg_meta = clip.meta.clone_for_split();
                seg_meta.audio_basic.fade_in_secs = 0.0;
                seg_meta.audio_basic.fade_out_secs = if p + 1 == total_parts {
                    orig_fade_out.min(seg_tl_dur as f32)
                } else {
                    0.0
                };
                self.timeline_clips.insert(
                    idx + p,
                    TimelineClip {
                        id: new_id,
                        media_id: clip.media_id,
                        track_index: clip.track_index,
                        start_secs: cursor_start,
                        trim_in_secs: seg_in,
                        trim_out_secs: seg_out,
                        transform: clip.transform,
                        transform_keyframes: seg_kf,
                        blend: clip.blend,
                        volume_db: clip.volume_db,
                        disabled: clip.disabled,
                        quick_tools: seg_tools,
                        meta: seg_meta,
                    },
                );
                seg_ranges.push((new_id, seg_in, seg_out));
            }
            cursor_start += seg_tl_dur;
        }

        // Redistribute clip-attached markers to whichever resulting scene segment owns their source
        // timestamp, and record a synchronized marker undo snapshot if any marker changed owner.
        let mut markers_changed = false;
        for m in &mut self.timeline_markers {
            if m.clip_id == Some(clip.id) {
                let target_id = seg_ranges
                    .iter()
                    .find(|&&(_, s_in, s_out)| m.time_secs >= s_in - 1e-4 && m.time_secs < s_out - 1e-4)
                    .or_else(|| {
                        seg_ranges.iter().min_by(|&&(_, a_in, a_out), &&(_, b_in, b_out)| {
                            let da = if m.time_secs < a_in {
                                a_in - m.time_secs
                            } else if m.time_secs > a_out {
                                m.time_secs - a_out
                            } else {
                                0.0
                            };
                            let db = if m.time_secs < b_in {
                                b_in - m.time_secs
                            } else if m.time_secs > b_out {
                                m.time_secs - b_out
                            } else {
                                0.0
                            };
                            da.total_cmp(&db)
                        })
                    })
                    .map(|&(id, _, _)| id);
                if let Some(new_cid) = target_id
                    && new_cid != clip.id
                {
                    m.clip_id = Some(new_cid);
                    markers_changed = true;
                }
            }
        }
        if markers_changed {
            self.sort_timeline_markers();
            self.marker_undo_stack.push((undo_idx, prev_markers));
        }

        // Exact CapCut `10.1.0.4336` (`screen_1798514103357.mp4` 00:05.5..00:08.0):
        // after splitting scenes, keep ONLY the first segment (`clip.id`) selected.
        self.select_single_timeline_clip(clip.id);
        total_parts
    }

    /// Applies gentle LIVE-photo Ken Burns zoom keyframes (`100% -> 108%`) to a Photo clip
    /// (`Edit > Apply as a LIVE photo`) with atomic Undo.
    pub fn apply_live_photo_motion_selected_clip(&mut self) -> bool {
        let Some(sel_id) = self.selected_timeline_clip_id else {
            return false;
        };
        let Some(idx) = self.timeline_clips.iter().position(|c| c.id == sel_id) else {
            return false;
        };
        let clip = &self.timeline_clips[idx];
        if self.is_track_locked(clip.track_index)
            || self.effective_clip_kind(clip) != Some(MediaAssetKind::Photo)
        {
            return false;
        }
        let dur = clip.duration_secs();
        self.push_clip_menu_undo();
        let c = &mut self.timeline_clips[idx];
        let base_sx = c.transform.scale_x;
        let base_sy = c.transform.scale_y;
        c.transform_keyframes.scale_x = vec![
            ScalarKeyframe {
                offset_secs: 0.0,
                value: base_sx,
            },
            ScalarKeyframe {
                offset_secs: dur,
                value: (base_sx * 1.08).min(500.0),
            },
        ];
        c.transform_keyframes.scale_y = vec![
            ScalarKeyframe {
                offset_secs: 0.0,
                value: base_sy,
            },
            ScalarKeyframe {
                offset_secs: dur,
                value: (base_sy * 1.08).min(500.0),
            },
        ];
        if !c.meta.active_effects.iter().any(|e| e == "LIVE photo") {
            c.meta.active_effects.push("LIVE photo".to_owned());
        }
        true
    }

    /// Applies a non-destructive crop rectangle + rotation to the selected unlocked clip
    /// (`Edit > Crop`, CapCut 10.1 `VideoCuttingDialog.qml`) with Undo.
    pub fn apply_crop_to_selected_clip(&mut self, crop: ClipCropRect) -> bool {
        let Some(sel_id) = self.selected_timeline_clip_id else {
            return false;
        };
        let Some(idx) = self.timeline_clips.iter().position(|c| c.id == sel_id) else {
            return false;
        };
        if self.is_track_locked(self.timeline_clips[idx].track_index) {
            return false;
        }
        let clamped = crop.clamped();
        if self.timeline_clips[idx].meta.crop == clamped {
            return false;
        }
        self.push_clip_menu_undo();
        self.timeline_clips[idx].meta.crop = clamped;
        true
    }

    /// Updates a clip's source `[trim_in_secs, trim_out_secs]` window (`Trim clip` modal) cleanly
    /// clamped to the asset's media duration, ripple-compacting Main Track when magnet is ON.
    pub fn set_clip_source_trim_window(
        &mut self,
        clip_id: u64,
        new_trim_in: f64,
        new_trim_out: f64,
    ) -> bool {
        let Some(idx) = self.timeline_clips.iter().position(|c| c.id == clip_id) else {
            return false;
        };
        if self.is_track_locked(self.timeline_clips[idx].track_index) {
            return false;
        }
        let clip = self.timeline_clips[idx].clone();
        let max_src = self.media_by_id(clip.media_id).map_or(
            clip.trim_out_secs.max(TIMELINE_MIN_CLIP_DURATION_SECS),
            |a| {
                if a.kind == MediaAssetKind::Photo {
                    PHOTO_MAX_DURATION_SECS
                } else {
                    a.duration_secs.max(TIMELINE_MIN_CLIP_DURATION_SECS)
                }
            },
        );
        let clamped_in = new_trim_in.clamp(0.0, (max_src - TIMELINE_MIN_CLIP_DURATION_SECS).max(0.0));
        let clamped_out = new_trim_out.clamp(clamped_in + TIMELINE_MIN_CLIP_DURATION_SECS, max_src);
        if (clamped_in - clip.trim_in_secs).abs() < 1e-4
            && (clamped_out - clip.trim_out_secs).abs() < 1e-4
        {
            return false;
        }
        self.push_clip_menu_undo();
        self.timeline_clips[idx].trim_in_secs = clamped_in;
        self.timeline_clips[idx].trim_out_secs = clamped_out;
        if clip.track_index == 0 && self.timeline.main_track_magnet {
            self.compact_main_track();
        }
        true
    }

    /// Replaces `clip_id`'s underlying media asset (`Replace clip`) while preserving its timeline
    /// position, transform, keyframes, blend, volume, and quick tools (duration clamped to new media).
    pub fn replace_timeline_clip_media(&mut self, clip_id: u64, new_media_id: u64) -> bool {
        let Some(idx) = self.timeline_clips.iter().position(|c| c.id == clip_id) else {
            return false;
        };
        let Some(new_asset) = self.media_by_id(new_media_id).cloned() else {
            return false;
        };
        if self.is_track_locked(self.timeline_clips[idx].track_index) {
            return false;
        }
        let old_dur = self.timeline_clips[idx].duration_secs();
        let max_new_dur = if new_asset.kind == MediaAssetKind::Photo {
            old_dur.clamp(5.0, PHOTO_MAX_DURATION_SECS)
        } else {
            new_asset.duration_secs.max(TIMELINE_MIN_CLIP_DURATION_SECS)
        };
        let new_dur = old_dur.min(max_new_dur).max(TIMELINE_MIN_CLIP_DURATION_SECS);
        let track_idx = self.timeline_clips[idx].track_index;

        self.push_clip_menu_undo();
        let c = &mut self.timeline_clips[idx];
        c.media_id = new_media_id;
        c.trim_in_secs = 0.0;
        c.trim_out_secs = new_dur;
        c.quick_tools.frozen_frame_secs = None;
        if track_idx == 0 && self.timeline.main_track_magnet {
            self.compact_main_track();
        }
        true
    }

    /// Sets CapCut 10.0 `Isolate voice` mode across all selected unlocked clips with audio:
    /// - `None` => `"Don't isolate voice"`
    /// - `Some(false)` => `"Remove vocal"`
    /// - `Some(true)` => `"Keep vocal"`
    pub fn set_selected_clips_vocal_isolation_mode(&mut self, mode: Option<bool>) -> usize {
        let targets: Vec<u64> = self
            .selected_timeline_clip_ids_effective()
            .into_iter()
            .filter(|id| {
                self.timeline_clips
                    .iter()
                    .find(|c| c.id == *id)
                    .is_some_and(|c| {
                        !self.is_track_locked(c.track_index)
                            && matches!(
                                self.effective_clip_kind(c),
                                Some(MediaAssetKind::Video | MediaAssetKind::Audio)
                            )
                    })
            })
            .collect();
        if targets.is_empty() {
            return 0;
        }
        self.push_clip_menu_undo();
        let mut changed = 0usize;
        for c in &mut self.timeline_clips {
            if !targets.contains(&c.id) {
                continue;
            }
            match mode {
                None => {
                    c.quick_tools.vocal_isolation = false;
                }
                Some(keep) => {
                    c.quick_tools.vocal_isolation = true;
                    c.quick_tools.vocal_isolation_keep = keep;
                }
            }
            changed += 1;
        }
        changed
    }

    /// Applies or clears `Restore LUT` on all selected unlocked visual clips (`Restore LUT >`).
    pub fn apply_selected_clips_restore_lut(&mut self, lut_name: Option<String>) -> usize {
        let targets: Vec<u64> = self
            .selected_timeline_clip_ids_effective()
            .into_iter()
            .filter(|id| {
                self.timeline_clips
                    .iter()
                    .find(|c| c.id == *id)
                    .is_some_and(|c| {
                        !self.is_track_locked(c.track_index)
                            && matches!(
                                self.effective_clip_kind(c),
                                Some(MediaAssetKind::Video | MediaAssetKind::Photo)
                            )
                    })
            })
            .collect();
        if targets.is_empty() {
            return 0;
        }
        self.push_clip_menu_undo();
        let mut changed = 0usize;
        for c in &mut self.timeline_clips {
            if targets.contains(&c.id) {
                c.meta.restore_lut = lut_name.clone();
                changed += 1;
            }
        }
        changed
    }

    /// Shifts `target_clip_id` to `new_start_secs` after `Sync video and audio` alignment (atomic Undo).
    pub fn apply_audio_sync_position(&mut self, target_clip_id: u64, new_start_secs: f64) -> bool {
        let Some(idx) = self
            .timeline_clips
            .iter()
            .position(|c| c.id == target_clip_id)
        else {
            return false;
        };
        if self.is_track_locked(self.timeline_clips[idx].track_index) {
            return false;
        }
        let clamped = new_start_secs.max(0.0);
        if (self.timeline_clips[idx].start_secs - clamped).abs() < 1e-4 {
            return true;
        }
        self.push_clip_menu_undo();
        if self.timeline_clips[idx].track_index == 0 && self.timeline.main_track_magnet {
            // CapCut `VideoAndAudioAlignmentUtil` (`0x182b6fdca`): disable Main track magnet so
            // synced clip remains at its exact sample-aligned timestamp.
            self.timeline.main_track_magnet = false;
        }
        self.timeline_clips[idx].start_secs = clamped;
        true
    }

    /// Enables or disables variable/curve speed on the selected unlocked clip (`Curve speed` `Shift+B`).
    pub fn set_selected_clip_variable_speed(&mut self, enabled: bool) -> bool {
        let Some(sel_id) = self.selected_timeline_clip_id else {
            return false;
        };
        let Some(idx) = self.timeline_clips.iter().position(|c| c.id == sel_id) else {
            return false;
        };
        if self.is_track_locked(self.timeline_clips[idx].track_index) {
            return false;
        }
        self.push_clip_menu_undo();
        let c = &mut self.timeline_clips[idx];
        c.meta.speed_curve_enabled = enabled;
        if enabled && c.meta.speed_curve_points.len() < 2 {
            c.meta.speed_curve_points = default_variable_speed_curve();
        }
        true
    }

    /// Updates a single control point's speed value on a clip's variable speed curve.
    pub fn update_clip_speed_curve_point(
        &mut self,
        clip_id: u64,
        point_idx: usize,
        new_speed: f32,
    ) -> bool {
        let Some(idx) = self.timeline_clips.iter().position(|c| c.id == clip_id) else {
            return false;
        };
        if self.is_track_locked(self.timeline_clips[idx].track_index) {
            return false;
        }
        let Some(pt) = self.timeline_clips[idx]
            .meta
            .speed_curve_points
            .get_mut(point_idx)
        else {
            return false;
        };
        pt.speed = new_speed.clamp(0.1, 10.0);
        true
    }

    /// Applies a `SavedClipPreset` to all selected unlocked clips with atomic Undo.
    pub fn apply_saved_preset_to_selected_clips(&mut self, preset: &SavedClipPreset) -> usize {
        let targets: Vec<u64> = self
            .selected_timeline_clip_ids_effective()
            .into_iter()
            .filter(|id| {
                self.timeline_clips
                    .iter()
                    .find(|c| c.id == *id)
                    .is_some_and(|c| !self.is_track_locked(c.track_index))
            })
            .collect();
        if targets.is_empty() {
            return 0;
        }
        self.push_clip_menu_undo();
        let mut count = 0usize;
        for c in &mut self.timeline_clips {
            if !targets.contains(&c.id) {
                continue;
            }
            if preset.include_transform {
                c.transform.scale_x = preset.scale_x;
                c.transform.scale_y = preset.scale_y;
                c.transform.pos_x = preset.pos_x;
                c.transform.pos_y = preset.pos_y;
                c.transform.rotate_deg = preset.rotation_deg;
                c.transform.uniform_scale = preset.uniform_scale;
            }
            if preset.include_blend {
                c.blend.opacity = preset.blend_opacity;
            }
            if preset.include_effects {
                c.quick_tools.auto_adjust = preset.auto_adjust;
                c.quick_tools.auto_adjust_intensity = preset.auto_adjust_intensity;
                c.quick_tools.color_match = preset.color_match;
                c.quick_tools.color_match_intensity = preset.color_match_intensity;
                c.quick_tools.enhance_quality = preset.enhance_quality;
                c.quick_tools.stabilize = preset.stabilize;
                c.quick_tools.reduce_image_noise = preset.reduce_image_noise;
                c.quick_tools.mirror_h = preset.mirror_h;
                if preset.restore_lut.is_some() {
                    c.meta.restore_lut = preset.restore_lut.clone();
                }
            }
            if preset.include_audio {
                c.volume_db = preset.volume_db;
                c.quick_tools.reduce_noise = preset.reduce_noise;
                c.quick_tools.enhance_voice = preset.enhance_voice;
                c.quick_tools.normalize_loudness = preset.normalize_loudness;
            }
            count += 1;
        }
        count
    }

    // --- CapCut 10.0 `Range >` (`I`, `O`, `Shift+X`, `Alt+X`) ---

    /// Sets `Range > In point` (`I`) at `time_secs` (clamping Out >= In + 0.1s if needed).
    pub fn set_timeline_range_in(&mut self, time_secs: f64) {
        let dur = self.timeline_duration_secs().max(0.1);
        let t = time_secs.clamp(0.0, dur);
        self.timeline_range_in = Some(t);
        if let Some(out_t) = self.timeline_range_out {
            if out_t <= t + 0.05 {
                self.timeline_range_out = Some(dur.max(t + 0.1));
            }
        } else {
            self.timeline_range_out = Some(dur.max(t + 0.1));
        }
    }

    /// Sets `Range > Out point` (`O`) at `time_secs` (clamping In <= Out - 0.1s if needed).
    pub fn set_timeline_range_out(&mut self, time_secs: f64) {
        let dur = self.timeline_duration_secs().max(0.1);
        let t = time_secs.clamp(0.0, dur);
        self.timeline_range_out = Some(t);
        if let Some(in_t) = self.timeline_range_in {
            if in_t >= t - 0.05 {
                self.timeline_range_in = Some((t - 0.1).max(0.0));
            }
        } else {
            self.timeline_range_in = Some(0.0);
        }
    }

    /// Sets `Range > Select by clip` (`Shift+X`) to cover the bounding `[min_start, max_end]` of
    /// all selected Timeline clips.
    pub fn select_timeline_range_by_selected_clips(&mut self) -> bool {
        let sel = self.selected_timeline_clip_ids_effective();
        if sel.is_empty() {
            return false;
        }
        let mut min_s = f64::INFINITY;
        let mut max_e = 0.0_f64;
        for c in &self.timeline_clips {
            if sel.contains(&c.id) {
                min_s = min_s.min(c.start_secs);
                max_e = max_e.max(c.end_secs());
            }
        }
        if !min_s.is_finite() || max_e <= min_s {
            return false;
        }
        self.timeline_range_in = Some(min_s);
        self.timeline_range_out = Some(max_e);
        true
    }

    /// Clears `Range > Deselect` (`Alt+X`). Returns `true` if a range was previously active.
    pub fn clear_timeline_range(&mut self) -> bool {
        let had = self.timeline_range_in.is_some() || self.timeline_range_out.is_some();
        self.timeline_range_in = None;
        self.timeline_range_out = None;
        had
    }

    /// Returns the normalized active In..Out range `(in_secs, out_secs)` when valid.
    #[must_use]
    pub fn effective_timeline_range(&self) -> Option<(f64, f64)> {
        let (a, b) = (self.timeline_range_in?, self.timeline_range_out?);
        if b > a + 1e-3 {
            Some((a, b))
        } else {
            None
        }
    }

    /// Records a completed pre-rendered timeline interval `(start_secs, end_secs)`, merging overlaps.
    pub fn add_prerendered_range(&mut self, start_secs: f64, end_secs: f64) {
        if end_secs <= start_secs + 1e-3 {
            return;
        }
        self.prerendered_ranges.push((start_secs.max(0.0), end_secs));
        self.prerendered_ranges
            .sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut merged: Vec<(f64, f64)> = Vec::with_capacity(self.prerendered_ranges.len());
        for (s, e) in self.prerendered_ranges.drain(..) {
            if let Some(last) = merged.last_mut()
                && s <= last.1 + 0.05
            {
                last.1 = last.1.max(e);
                continue;
            }
            merged.push((s, e));
        }
        self.prerendered_ranges = merged;
    }

    /// Returns `true` if `clip_id` can open `Trim clip` (either it has untrimmed source handles,
    /// OR an active In/Out Range intersects the clip). Matches CapCut 10.0 screenshot where a
    /// freshly placed full untrimmed clip with no Range has `Trim clip` disabled.
    #[must_use]
    pub fn can_trim_clip_dialog(&self, clip_id: u64) -> bool {
        let Some(clip) = self.timeline_clips.iter().find(|c| c.id == clip_id) else {
            return false;
        };
        if self.is_track_locked(clip.track_index) {
            return false;
        }
        let has_handles = self.media_by_id(clip.media_id).is_some_and(|a| {
            a.kind != MediaAssetKind::Photo
                && (clip.trim_in_secs > 0.02 || clip.trim_out_secs < a.duration_secs - 0.02)
        });
        let has_range_overlap = self
            .effective_timeline_range()
            .is_some_and(|(ra, rb)| ra < clip.end_secs() - 0.05 && rb > clip.start_secs + 0.05);
        has_handles || has_range_overlap
    }
}
