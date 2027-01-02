//! Pure-Rust supersampled SVG icon textures for the CapCut 9.9-matched Editor workspace.
//!
//! Every vector path is extracted directly from CapCut Desktop 9.9.0.4252 Qt RCC resources
//! via REA and rasterized 1:1 to physical pixels using `svg_icons::rasterize_linear_rect`.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use eframe::egui::{self, Color32, ColorImage, TextureFilter, TextureHandle, TextureOptions, TextureWrapMode};

use crate::svg_icons::{
    icon_cache_path, load_icon_cache_from_path, rasterize_linear_rect, DrawOp, IconSpecHasher,
};
#[cfg(not(test))]
use crate::svg_icons::{serialize_icon_cache, spawn_save_icon_cache};

const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    let pr = ((r as u16 * a as u16 + 127) / 255) as u8;
    let pg = ((g as u16 * a as u16 + 127) / 255) as u8;
    let pb = ((b as u16 * a as u16 + 127) / 255) as u8;
    Color32::from_rgba_premultiplied(pr, pg, pb, a)
}


/// Pre-rasterized physical-pixel icon textures for the AlurStudio Editor workspace.
pub struct EditorIconTextures {
    scale_key: u32,
    pub menu_arrow_down: TextureHandle,
    pub menu_arrow_up: TextureHandle,
    pub menu_sub_arrow: TextureHandle,
    pub layout_btn: TextureHandle,
    pub layout_btn_active: TextureHandle,
    pub layout_arrow_down: TextureHandle,
    pub layout_arrow_up: TextureHandle,
    pub menu_check_cyan: TextureHandle,
    pub combobox_hook_cyan: TextureHandle,
    pub shortcut_keyboard: TextureHandle,
    pub shortcut_clear: TextureHandle,
    pub shortcut_left_mouse: TextureHandle,
    pub shortcut_left: TextureHandle,
    pub shortcut_right: TextureHandle,
    pub shortcut_up: TextureHandle,
    pub shortcut_down: TextureHandle,
    pub shortcut_plus: TextureHandle,
    pub shortcut_minus: TextureHandle,
    pub shortcut_wave: TextureHandle,
    pub shortcut_alert: TextureHandle,
    pub shortcut_key_ctrl: TextureHandle,
    pub shortcut_key_shift: TextureHandle,
    pub shortcut_key_alt: TextureHandle,
    pub shortcut_key_space: TextureHandle,
    pub shortcut_key_scroll: TextureHandle,
    pub shortcut_key_ctrl_hold: TextureHandle,
    pub shortcut_key_home: TextureHandle,
    pub shortcut_key_end: TextureHandle,
    pub shortcut_key_enter: TextureHandle,
    pub shortcut_key_tab: TextureHandle,
    pub shortcut_key_esc: TextureHandle,
    pub shortcut_key_del: TextureHandle,
    pub shortcut_key_backspace: TextureHandle,
    pub pro_diamond: TextureHandle,
    pub credits_star: TextureHandle,
    pub share: TextureHandle,
    pub export: TextureHandle,
    pub export_video_film: TextureHandle,
    pub export_info_bang: TextureHandle,
    pub export_edit_path: TextureHandle,
    pub export_cover_pencil: TextureHandle,
    pub export_warning_badge: TextureHandle,
    pub tab_media: TextureHandle,
    pub tab_media_sel: TextureHandle,
    pub tab_audio: TextureHandle,
    pub tab_audio_sel: TextureHandle,
    pub tab_text: TextureHandle,
    pub tab_text_sel: TextureHandle,
    pub tab_stickers: TextureHandle,
    pub tab_stickers_sel: TextureHandle,
    pub tab_effects: TextureHandle,
    pub tab_effects_sel: TextureHandle,
    pub tab_transitions: TextureHandle,
    pub tab_transitions_sel: TextureHandle,
    pub tab_captions: TextureHandle,
    pub tab_captions_sel: TextureHandle,
    pub tab_filters: TextureHandle,
    pub tab_filters_sel: TextureHandle,
    pub tab_adjust: TextureHandle,
    pub tab_adjust_sel: TextureHandle,
    #[allow(dead_code)]
    pub tab_templates: TextureHandle,
    #[allow(dead_code)]
    pub tab_templates_sel: TextureHandle,
    #[allow(dead_code)]
    pub tab_ai_avatar: TextureHandle,
    #[allow(dead_code)]
    pub tab_ai_avatar_sel: TextureHandle,
    pub tab_scroll_right: TextureHandle,
    pub tab_scroll_left: TextureHandle,
    pub import_plus: TextureHandle,
    pub media_bar_import_plus: TextureHandle,
    pub favorites_empty_box: TextureHandle,
    pub text_collection_empty: TextureHandle,
    pub media_common_empty: TextureHandle,
    pub presets_empty_icon: TextureHandle,
    pub brand_assets_empty_icon: TextureHandle,
    pub brand_refresh: TextureHandle,
    pub brand_settings: TextureHandle,
    pub panel_refresh_exact: TextureHandle,
    pub panel_settings_exact: TextureHandle,
    pub ai_font_delete_trash: TextureHandle,
    pub task_success_filled: TextureHandle,
    pub task_close: TextureHandle,
    pub task_arrow_down: TextureHandle,
    pub task_arrow_up: TextureHandle,
    pub filter_funnel_bars: TextureHandle,
    pub media_bar_search: TextureHandle,
    pub media_bar_search_btn: TextureHandle,
    pub media_bar_grid: TextureHandle,
    pub media_bar_list: TextureHandle,
    pub media_bar_sort: TextureHandle,
    pub media_bar_filter: TextureHandle,
    pub media_bar_filter_active: TextureHandle,
    pub media_bar_compose_down: TextureHandle,
    pub media_bar_compose_up: TextureHandle,
    pub media_bar_compose_down_cyan: TextureHandle,
    pub media_bar_compose_up_cyan: TextureHandle,
    pub media_handle_left: TextureHandle,
    pub media_handle_right: TextureHandle,
    pub media_card_add: TextureHandle,
    pub drag_type_video: TextureHandle,
    pub drag_type_photo: TextureHandle,
    pub drag_type_audio_24: TextureHandle,
    pub drag_type_audio_32: TextureHandle,
    pub drag_type_folder: TextureHandle,
    pub ai_clipper: TextureHandle,
    #[allow(dead_code)]
    pub ai_generate: TextureHandle,
    #[allow(dead_code)]
    pub ai_avatars: TextureHandle,
    pub record: TextureHandle,
    pub media_bar_record: TextureHandle,
    pub help_tip: TextureHandle,
    pub tl_add: TextureHandle,
    pub tl_tab_pin_active: TextureHandle,
    pub tl_tab_pin_inactive: TextureHandle,
    pub tl_tab_more_active: TextureHandle,
    pub tl_tab_more_inactive: TextureHandle,
    pub tl_tab_drop: TextureHandle,
    pub tl_select: TextureHandle,
    pub tl_mode_split: TextureHandle,
    pub tl_mode_select_left: TextureHandle,
    pub tl_mode_select_right: TextureHandle,
    pub tl_combo_arrow_down: TextureHandle,
    pub tl_combo_arrow_up: TextureHandle,
    pub tl_split_arrow_down: TextureHandle,
    pub tl_split_arrow_up: TextureHandle,
    pub tl_undo: TextureHandle,
    pub tl_redo: TextureHandle,
    pub tl_delete_left: TextureHandle,
    pub tl_delete_right: TextureHandle,
    pub tl_split: TextureHandle,
    pub tl_delete: TextureHandle,
    pub tl_marker: TextureHandle,
    #[allow(dead_code)]
    pub tl_marker_delete: TextureHandle,
    pub tl_crop: TextureHandle,
    pub tl_more_actions: TextureHandle,
    pub tl_freeze: TextureHandle,
    pub tl_reverse: TextureHandle,
    pub tl_mirror: TextureHandle,
    pub tl_rotate: TextureHandle,
    pub tl_video_expand: TextureHandle,
    pub tl_split_scenes: TextureHandle,
    pub tl_auto_removal: TextureHandle,
    pub tl_auto_removal_on: TextureHandle,
    pub tl_auto_adjust: TextureHandle,
    pub tl_auto_adjust_on: TextureHandle,
    pub tl_enhance_visuals: TextureHandle,
    pub tl_enhance_visuals_on: TextureHandle,
    pub tl_extract_audio: TextureHandle,
    pub tl_extract_audio_on: TextureHandle,
    pub tl_enhance_audio: TextureHandle,
    pub tl_enhance_audio_on: TextureHandle,
    pub tl_enhance_quality: TextureHandle,
    pub tl_enhance_quality_on: TextureHandle,
    pub tl_transcript: TextureHandle,
    pub tl_transcript_on: TextureHandle,
    pub tl_ai_beat: TextureHandle,
    pub tl_ai_beat_on: TextureHandle,
    pub tl_normalize_loudness: TextureHandle,
    pub tl_normalize_loudness_on: TextureHandle,
    pub tl_enhance_voice: TextureHandle,
    pub tl_enhance_voice_on: TextureHandle,
    pub tl_reduce_noise: TextureHandle,
    pub tl_reduce_noise_on: TextureHandle,
    pub tl_vocal_isolation: TextureHandle,
    pub tl_vocal_isolation_on: TextureHandle,
    pub tl_magnet_on: TextureHandle,
    pub tl_magnet_off: TextureHandle,
    pub tl_snap_on: TextureHandle,
    pub tl_snap_off: TextureHandle,
    pub tl_linkage_on: TextureHandle,
    pub tl_linkage_off: TextureHandle,
    pub tl_preview_off: TextureHandle,
    pub tl_preview_on: TextureHandle,
    pub tl_zoom_fit: TextureHandle,
    pub tl_zoom_out: TextureHandle,
    pub tl_zoom_in: TextureHandle,
    pub tl_playhead: TextureHandle,
    pub tl_playhead_pressed: TextureHandle,
    pub tl_playhead_adsorb: TextureHandle,
    pub tl_playhead_adsorb_pressed: TextureHandle,
    pub player_menu: TextureHandle,
    pub player_play: TextureHandle,
    pub player_pause: TextureHandle,
    pub player_safe_off_tiktok: TextureHandle,
    pub player_safe_on_tiktok: TextureHandle,
    pub player_safe_on_youtube: TextureHandle,
    pub player_safe_on_instagram: TextureHandle,
    pub player_safe_menu_tiktok: TextureHandle,
    pub player_safe_menu_youtube: TextureHandle,
    pub player_safe_menu_instagram: TextureHandle,
    pub player_scale_disable: TextureHandle,
    pub player_scale_enable: TextureHandle,
    pub player_scale_down: TextureHandle,
    pub player_scale_up: TextureHandle,
    pub player_scale_slider: TextureHandle,
    pub player_fullscreen: TextureHandle,
    pub player_quit_fullscreen: TextureHandle,
    pub player_progress_dot: TextureHandle,
    pub player_edit_close: TextureHandle,
    pub player_edit_rotate: TextureHandle,
    pub player_edit_cursor_scale: TextureHandle,
    pub checkbox_checked: TextureHandle,
    pub checkbox_partial: TextureHandle,
    pub linkage_icon_effect: TextureHandle,
    pub linkage_icon_filter: TextureHandle,
    pub linkage_icon_adjust: TextureHandle,
    pub voiceover_mic_warning: TextureHandle,
    pub voiceover_win_close: TextureHandle,
    pub voiceover_vip_subscribed: TextureHandle,
    pub voiceover_combo_down: TextureHandle,
    pub voiceover_combo_up: TextureHandle,
    pub voiceover_spin_up: TextureHandle,
    pub voiceover_spin_down: TextureHandle,
    pub quick_edit_entry: TextureHandle,
    pub editpilot_logo: TextureHandle,
    pub tl_placeholder_film: TextureHandle,
    pub th_video: TextureHandle,
    pub th_audio: TextureHandle,
    pub th_text: TextureHandle,
    pub th_sticker: TextureHandle,
    pub th_lock_off: TextureHandle,
    pub th_lock_on: TextureHandle,
    pub th_hide_off: TextureHandle,
    pub th_hide_on: TextureHandle,
    pub th_mute_off: TextureHandle,
    pub th_mute_on: TextureHandle,
    pub th_more: TextureHandle,
    pub th_cover_edit: TextureHandle,
    pub th_cover_del: TextureHandle,
    pub th_lock_stripes: TextureHandle,
    pub insp_reset: TextureHandle,
    pub insp_align_left: TextureHandle,
    pub insp_align_hcenter: TextureHandle,
    pub insp_align_right: TextureHandle,
    pub insp_align_top: TextureHandle,
    pub insp_align_vcenter: TextureHandle,
    pub insp_align_bottom: TextureHandle,
    pub insp_dist_h: TextureHandle,
    pub insp_dist_v: TextureHandle,
    pub proj_analyze_star: TextureHandle,
    pub proj_vip_diamond: TextureHandle,
    pub proj_auto_adjust: TextureHandle,
    pub proj_color_match: TextureHandle,
    pub proj_loudness: TextureHandle,
    pub proj_enhance_voice: TextureHandle,
    pub proj_retouch: TextureHandle,
    pub proj_enhance_quality: TextureHandle,
    pub rec_move_grip: TextureHandle,
    pub rec_camera_on: TextureHandle,
    pub rec_camera_off: TextureHandle,
    pub rec_mic_on: TextureHandle,
    pub rec_mic_off: TextureHandle,
    pub rec_start_dot: TextureHandle,
    pub rec_pause_circle: TextureHandle,
    pub rec_resume_play: TextureHandle,
    pub rec_stop_circle: TextureHandle,
    pub rec_range_slider_left: TextureHandle,
    pub rec_range_slider_right: TextureHandle,
    pub rec_arrow_down: TextureHandle,
    pub rec_little_star: TextureHandle,
    pub rec_tts_badge: TextureHandle,
    pub rec_head_circle_on: TextureHandle,
    pub rec_head_circle_off: TextureHandle,
    pub rec_head_rect_on: TextureHandle,
    pub rec_head_rect_off: TextureHandle,
    pub rec_head_close: TextureHandle,
    pub rec_camera_loading: TextureHandle,
    pub rec_tool_auto_captions: TextureHandle,
    pub rec_tool_retouch: TextureHandle,
    pub rec_tool_enhance_voice: TextureHandle,
    pub rec_tool_change_voice: TextureHandle,
    pub font_fav_false: TextureHandle,
    pub font_fav_true: TextureHandle,
    #[allow(dead_code)]
    pub font_download: TextureHandle,
    pub font_scroll_up: TextureHandle,
    pub font_scroll_down: TextureHandle,
    pub font_pick_check: TextureHandle,
    pub text_spin_up: TextureHandle,
    pub text_spin_down: TextureHandle,
    pub text_color_chevron: TextureHandle,
    pub text_pat_bold: TextureHandle,
    pub text_pat_underline: TextureHandle,
    pub text_pat_italic: TextureHandle,
    pub text_case_upper: TextureHandle,
    pub text_case_lower: TextureHandle,
    pub text_case_title: TextureHandle,
    pub text_align_left_sel: TextureHandle,
    pub text_align_left_def: TextureHandle,
    pub text_align_hcenter_sel: TextureHandle,
    pub text_align_hcenter_def: TextureHandle,
    pub text_align_right_sel: TextureHandle,
    pub text_align_right_def: TextureHandle,
    pub text_align_vtop_sel: TextureHandle,
    pub text_align_vtop_def: TextureHandle,
    pub text_align_vcenter_sel: TextureHandle,
    pub text_align_vcenter_def: TextureHandle,
    pub text_align_vbottom_sel: TextureHandle,
    pub text_align_vbottom_def: TextureHandle,
    pub preset_style_none: TextureHandle,
    pub preset_style_unfold: TextureHandle,
    pub preset_style_fold: TextureHandle,
    pub text_bg_square: TextureHandle,
    pub text_bg_wrap: TextureHandle,
    pub text_curve_icon: TextureHandle,
    pub filter_funnel_icon: TextureHandle,
    pub kf_left_active: TextureHandle,
    pub kf_left_inactive: TextureHandle,
    pub kf_right_active: TextureHandle,
    pub kf_right_inactive: TextureHandle,
    pub kf_add_unhovered: TextureHandle,
    pub kf_add_hovered: TextureHandle,
    pub kf_added_unhovered: TextureHandle,
    pub kf_added_hovered: TextureHandle,
    pub rmbg_smart_brush: TextureHandle,
    pub rmbg_smart_eraser: TextureHandle,
    pub rmbg_brush: TextureHandle,
    pub rmbg_eraser: TextureHandle,
    pub tr_close: TextureHandle,
    pub tr_search: TextureHandle,
    pub tr_search_close: TextureHandle,
    pub tr_prev: TextureHandle,
    pub tr_next: TextureHandle,
    pub tr_show_cuts: TextureHandle,
    pub tr_show_cuts_active: TextureHandle,
    pub tr_edit: TextureHandle,
    pub tr_edit_active: TextureHandle,
    pub tr_remove_fillers: TextureHandle,
    pub tr_remove_fillers_active: TextureHandle,
    pub tr_auto_captions: TextureHandle,
    pub tr_fold: TextureHandle,
    pub tr_expand: TextureHandle,
    pub tr_warning: TextureHandle,
    pub tr_warning_yellow: TextureHandle,
    pub tr_cancel_banner: TextureHandle,
    pub tr_loading_done: TextureHandle,
    pub tr_tip_delete: TextureHandle,
    pub tr_tip_restore: TextureHandle,
    pub tr_tip_unmark: TextureHandle,
    pub cursor_fold_close: egui::CustomCursorImage,
    pub cursor_fold_open: egui::CustomCursorImage,
    pub cursor_cut_left: egui::CustomCursorImage,
    pub cursor_cut_right: egui::CustomCursorImage,
    pub cursor_multi_cut_left: egui::CustomCursorImage,
    pub cursor_multi_cut_right: egui::CustomCursorImage,
    pub cursor_movable_horizontal: egui::CustomCursorImage,
    pub cursor_drag_copy: egui::CustomCursorImage,
    pub cursor_drag_forbidden: egui::CustomCursorImage,
    pub cursor_split_cut: egui::CustomCursorImage,
    pub cursor_split_h: egui::CustomCursorImage,
    pub cursor_select_leftward: egui::CustomCursorImage,
    pub cursor_select_rightward: egui::CustomCursorImage,
}

fn scale_key(ppp: f32) -> u32 {
    (ppp.clamp(0.5, 4.0) * 100.0).round() as u32
}

fn phys(logical: usize, ppp: f32) -> usize {
    ((logical as f32) * ppp).round().max(logical as f32) as usize
}

#[derive(Clone, Copy)]
enum EditorTexFilter {
    Nearest,
    Linear,
}

struct EditorSvgSpec {
    id: &'static str,
    vb_w: f32,
    vb_h: f32,
    lw: usize,
    lh: usize,
    filter: EditorTexFilter,
    ops: &'static [DrawOp],
}

struct EditorCursorSpec {
    vb_w: f32,
    vb_h: f32,
    lw: usize,
    lh: usize,
    hot_x: f32,
    hot_y: f32,
    drop_shadow: bool,
    ops: &'static [DrawOp],
}

macro_rules! define_editor_assets {
    (
        svgs: [
            $(($field:ident, $id:literal, $vbw:expr, $vbh:expr, $lw:expr, $lh:expr, $filter:ident, $ops:ident)),* $(,)?
        ],
        cursors: [
            $(($cfield:ident, $cvbw:expr, $cvbh:expr, $clw:expr, $clh:expr, $hx:expr, $hy:expr, $shadow:expr, $cops:ident)),* $(,)?
        ] $(,)?
    ) => {
        const EDITOR_SVG_SPECS: &[EditorSvgSpec] = &[
            $(
                EditorSvgSpec {
                    id: $id,
                    vb_w: $vbw,
                    vb_h: $vbh,
                    lw: $lw,
                    lh: $lh,
                    filter: EditorTexFilter::$filter,
                    ops: $ops,
                },
            )*
        ];

        const EDITOR_CURSOR_SPECS: &[EditorCursorSpec] = &[
            $(
                EditorCursorSpec {
                    vb_w: $cvbw,
                    vb_h: $cvbh,
                    lw: $clw,
                    lh: $clh,
                    hot_x: $hx,
                    hot_y: $hy,
                    drop_shadow: $shadow,
                    ops: $cops,
                },
            )*
        ];

        impl EditorIconTextures {
            /// Uploads pre-rasterized Editor icons & cursors into GPU textures (`< 5 ms`).
            pub fn from_prewarmed(ctx: &egui::Context, pre: PrewarmedEditorIcons) -> Self {
                let ppp = ctx.pixels_per_point().clamp(0.5, 4.0);
                let target_sk = scale_key(ppp);
                let pre = if pre.scale_key == target_sk
                    && pre.svg_images.len() == EDITOR_SVG_SPECS.len()
                    && pre.svg_cursors.len() == EDITOR_CURSOR_SPECS.len()
                {
                    pre
                } else {
                    PrewarmedEditorIcons::rasterize_parallel_for_scale(ppp)
                };

                let mut svg_it = EDITOR_SVG_SPECS.iter().zip(pre.svg_images).map(|(spec, img)| {
                    let opts = match spec.filter {
                        EditorTexFilter::Nearest => TextureOptions::NEAREST,
                        EditorTexFilter::Linear => TextureOptions::LINEAR,
                    };
                    ctx.load_texture(spec.id, img, opts)
                });
                let mut cur_it = pre.svg_cursors.into_iter();

                Self {
                    scale_key: pre.scale_key,
                    $(
                        $field: svg_it.next().expect("matching editor SVG icon count"),
                    )*
                    export_warning_badge: ctx.load_texture(
                        "ed_export_warning_badge",
                        pre.warning_badge,
                        TextureOptions::LINEAR,
                    ),
                    th_lock_stripes: ctx.load_texture(
                        "ed_th_lock_stripes",
                        pre.lock_stripes,
                        TextureOptions {
                            magnification: TextureFilter::Linear,
                            minification: TextureFilter::Linear,
                            wrap_mode: TextureWrapMode::Repeat,
                            mipmap_mode: None,
                        },
                    ),
                    $(
                        $cfield: cur_it.next().expect("matching editor SVG cursor count"),
                    )*
                    cursor_drag_copy: pre.cursor_drag_copy,
                    cursor_split_h: pre.cursor_split_h,
                }
            }
        }
    };
}

/// CPU-only pre-rasterized Editor icon & cursor pack built in parallel across CPU cores
/// (or hydrated in `< 2 ms` from the versioned checksummed SSD icon cache).
pub struct PrewarmedEditorIcons {
    pub scale_key: u32,
    svg_images: Vec<ColorImage>,
    warning_badge: ColorImage,
    lock_stripes: ColorImage,
    svg_cursors: Vec<egui::CustomCursorImage>,
    cursor_drag_copy: egui::CustomCursorImage,
    cursor_split_h: egui::CustomCursorImage,
}

impl PrewarmedEditorIcons {
    /// Loads Editor icons from the versioned checksummed SSD cache or rasterizes all 347
    /// icons & cursors in parallel across available CPU cores (heaviest items scheduled first).
    #[must_use]
    pub fn rasterize_parallel_for_scale(ppp: f32) -> Self {
        let ppp = ppp.clamp(0.5, 4.0);
        let sk = scale_key(ppp);

        let mut hasher = IconSpecHasher::new();
        hasher.u32(sk);
        let mut expected_dims = Vec::with_capacity(EDITOR_SVG_SPECS.len() + 2);
        for spec in EDITOR_SVG_SPECS {
            let pw = phys(spec.lw, ppp);
            let ph = phys(spec.lh, ppp);
            hasher.str(spec.id);
            hasher.f32(spec.vb_w);
            hasher.f32(spec.vb_h);
            hasher.u32(pw as u32);
            hasher.u32(ph as u32);
            hasher.u8(spec.filter as u8);
            hasher.draw_ops(spec.ops);
            expected_dims.push((pw, ph));
        }
        hasher.str("ed_export_warning_badge_v1");
        hasher.bytes(include_bytes!("../assets/brand-mark.png"));
        expected_dims.push((128, 128));
        hasher.str("ed_th_lock_stripes_v1");
        expected_dims.push((12, 12));
        for spec in EDITOR_CURSOR_SPECS {
            let pw = phys(spec.lw, ppp).min(64);
            let ph = phys(spec.lh, ppp).min(64);
            hasher.f32(spec.vb_w);
            hasher.f32(spec.vb_h);
            hasher.u32(pw as u32);
            hasher.u32(ph as u32);
            hasher.f32(spec.hot_x);
            hasher.f32(spec.hot_y);
            hasher.u8(u8::from(spec.drop_shadow));
            hasher.draw_ops(spec.ops);
        }
        let spec_hash = hasher.finish();

        if let Some(cache_path) = icon_cache_path("editor_icons", sk, spec_hash)
            && let Some(mut pack) = load_icon_cache_from_path(
                &cache_path,
                sk,
                spec_hash,
                &expected_dims,
                EDITOR_CURSOR_SPECS.len(),
            )
        {
            let lock_stripes = pack.images.pop().expect("lock_stripes present");
            let warning_badge = pack.images.pop().expect("warning_badge present");
            return Self {
                scale_key: sk,
                svg_images: pack.images,
                warning_badge,
                lock_stripes,
                svg_cursors: pack.cursors,
                cursor_drag_copy: build_drag_copy_cursor(ppp),
                cursor_split_h: build_split_h_cursor(ppp),
            };
        }

        enum JobOut {
            WarningBadge(ColorImage),
            LockStripes(ColorImage),
            DragCopy(egui::CustomCursorImage),
            SplitH(egui::CustomCursorImage),
            SvgCursor(usize, egui::CustomCursorImage),
            SvgImage(usize, ColorImage),
        }

        // Schedule heaviest items first (128x128 SDF badge + Gaussian-blurred cursors) so parallel
        // work-stealing finishes with near-zero tail latency across all cores.
        let cursor_base = 4usize;
        let svg_base = cursor_base + EDITOR_CURSOR_SPECS.len();
        let total_jobs = svg_base + EDITOR_SVG_SPECS.len();
        let workers = std::thread::available_parallelism()
            .map(|n| n.get().clamp(1, 12))
            .unwrap_or(4)
            .min(total_jobs);
        let next_job = AtomicUsize::new(0);

        let parts: Vec<Vec<JobOut>> = std::thread::scope(|s| {
            let handles: Vec<_> = (0..workers)
                .map(|_| {
                    let next_ref = &next_job;
                    s.spawn(move || {
                        let mut local = Vec::with_capacity(total_jobs / workers + 4);
                        loop {
                            let job = next_ref.fetch_add(1, Ordering::Relaxed);
                            if job >= total_jobs {
                                break;
                            }
                            let out = if job == 0 {
                                JobOut::WarningBadge(build_warning_popup_icon_image())
                            } else if job == 1 {
                                JobOut::LockStripes(build_track_lock_stripes_image())
                            } else if job == 2 {
                                JobOut::DragCopy(build_drag_copy_cursor(ppp))
                            } else if job == 3 {
                                JobOut::SplitH(build_split_h_cursor(ppp))
                            } else if job < svg_base {
                                let ci = job - cursor_base;
                                let spec = &EDITOR_CURSOR_SPECS[ci];
                                JobOut::SvgCursor(
                                    ci,
                                    build_custom_cursor(
                                        spec.vb_w,
                                        spec.vb_h,
                                        spec.lw,
                                        spec.lh,
                                        spec.hot_x,
                                        spec.hot_y,
                                        ppp,
                                        spec.drop_shadow,
                                        spec.ops,
                                    ),
                                )
                            } else {
                                let si = job - svg_base;
                                let spec = &EDITOR_SVG_SPECS[si];
                                JobOut::SvgImage(
                                    si,
                                    rasterize_linear_rect(
                                        spec.vb_w,
                                        spec.vb_h,
                                        phys(spec.lw, ppp),
                                        phys(spec.lh, ppp),
                                        spec.ops,
                                    ),
                                )
                            };
                            local.push(out);
                        }
                        local
                    })
                })
                .collect();
            let mut all = Vec::with_capacity(handles.len());
            for h in handles {
                if let Ok(part) = h.join() {
                    all.push(part);
                }
            }
            all
        });

        let mut svg_slots: Vec<Option<ColorImage>> =
            (0..EDITOR_SVG_SPECS.len()).map(|_| None).collect();
        let mut cursor_slots: Vec<Option<egui::CustomCursorImage>> =
            (0..EDITOR_CURSOR_SPECS.len()).map(|_| None).collect();
        let mut warning_badge = None;
        let mut lock_stripes = None;
        let mut cursor_drag_copy = None;
        let mut cursor_split_h = None;

        for part in parts {
            for item in part {
                match item {
                    JobOut::WarningBadge(img) => warning_badge = Some(img),
                    JobOut::LockStripes(img) => lock_stripes = Some(img),
                    JobOut::DragCopy(cur) => cursor_drag_copy = Some(cur),
                    JobOut::SplitH(cur) => cursor_split_h = Some(cur),
                    JobOut::SvgCursor(idx, cur) => cursor_slots[idx] = Some(cur),
                    JobOut::SvgImage(idx, img) => svg_slots[idx] = Some(img),
                }
            }
        }

        let svg_images: Vec<ColorImage> = svg_slots
            .into_iter()
            .map(|o| o.expect("every editor SVG job completed"))
            .collect();
        let svg_cursors: Vec<egui::CustomCursorImage> = cursor_slots
            .into_iter()
            .map(|o| o.expect("every editor cursor job completed"))
            .collect();
        let warning_badge = warning_badge.expect("warning_badge completed");
        let lock_stripes = lock_stripes.expect("lock_stripes completed");
        let cursor_drag_copy = cursor_drag_copy.expect("cursor_drag_copy completed");
        let cursor_split_h = cursor_split_h.expect("cursor_split_h completed");

        #[cfg(not(test))]
        {
            let mut img_refs: Vec<&ColorImage> = Vec::with_capacity(svg_images.len() + 2);
            img_refs.extend(svg_images.iter());
            img_refs.push(&warning_badge);
            img_refs.push(&lock_stripes);
            let cur_refs: Vec<&egui::CustomCursorImage> = svg_cursors.iter().collect();
            let bytes = serialize_icon_cache(sk, spec_hash, &img_refs, &cur_refs);
            spawn_save_icon_cache("editor_icons", sk, spec_hash, bytes);
        }

        Self {
            scale_key: sk,
            svg_images,
            warning_badge,
            lock_stripes,
            svg_cursors,
            cursor_drag_copy,
            cursor_split_h,
        }
    }
}

impl EditorIconTextures {
    /// Rasterizes (or loads from SSD cache) all editor icons in parallel at the display's
    /// current physical pixel ratio and uploads them to GPU textures.
    pub fn load(ctx: &egui::Context) -> Self {
        let ppp = ctx.pixels_per_point().clamp(0.5, 4.0);
        Self::from_prewarmed(ctx, PrewarmedEditorIcons::rasterize_parallel_for_scale(ppp))
    }

    /// Re-rasterizes editor icons if the display DPI scale factor changes.
    pub fn ensure_scale(&mut self, ctx: &egui::Context) {
        let ppp = ctx.pixels_per_point().clamp(0.5, 4.0);
        if self.scale_key != scale_key(ppp) {
            *self = Self::from_prewarmed(
                ctx,
                PrewarmedEditorIcons::rasterize_parallel_for_scale(ppp),
            );
        }
    }
}

define_editor_assets! {
    svgs: [
        (menu_arrow_down, "ed_menu_arrow_down", 12.0, 8.0, 12, 8, Nearest, OPS_MENU_ARROW_DOWN),
        (menu_arrow_up, "ed_menu_arrow_up", 12.0, 8.0, 12, 8, Nearest, OPS_MENU_ARROW_UP),
        (menu_sub_arrow, "ed_menu_sub_arrow", 8.0, 12.0, 8, 12, Nearest, OPS_MENU_SUB_ARROW),
        (layout_btn, "ed_layout_btn", 20.0, 20.0, 22, 22, Nearest, OPS_LAYOUT_BTN),
        (layout_btn_active, "ed_layout_btn_active", 20.0, 20.0, 22, 22, Nearest, OPS_LAYOUT_BTN_ACTIVE),
        (layout_arrow_down, "ed_layout_arrow_down", 14.0, 8.0, 12, 7, Nearest, OPS_LAYOUT_ARROW_DOWN),
        (layout_arrow_up, "ed_layout_arrow_up", 14.0, 8.0, 12, 7, Nearest, OPS_LAYOUT_ARROW_UP),
        (menu_check_cyan, "ed_menu_check_cyan", 28.0, 28.0, 28, 28, Nearest, OPS_MENU_CHECK_CYAN),
        (combobox_hook_cyan, "ed_combobox_hook_cyan", 12.0, 12.0, 24, 24, Nearest, OPS_COMBOBOX_HOOK_CYAN),
        (shortcut_keyboard, "ed_shortcut_keyboard", 20.0, 20.0, 22, 22, Nearest, OPS_SHORTCUT_KEYBOARD),
        (shortcut_clear, "ed_shortcut_clear", 18.0, 18.0, 18, 18, Nearest, OPS_SHORTCUT_CLEAR),
        (shortcut_left_mouse, "ed_shortcut_left_mouse", 24.0, 24.0, 24, 24, Nearest, OPS_SHORTCUT_LEFT_MOUSE),
        (shortcut_left, "ed_shortcut_left", 28.0, 28.0, 28, 28, Nearest, OPS_SHORTCUT_LEFT),
        (shortcut_right, "ed_shortcut_right", 28.0, 28.0, 28, 28, Nearest, OPS_SHORTCUT_RIGHT),
        (shortcut_up, "ed_shortcut_up", 28.0, 28.0, 28, 28, Nearest, OPS_SHORTCUT_UP),
        (shortcut_down, "ed_shortcut_down", 28.0, 28.0, 28, 28, Nearest, OPS_SHORTCUT_DOWN),
        (shortcut_plus, "ed_shortcut_plus", 28.0, 28.0, 28, 28, Nearest, OPS_SHORTCUT_PLUS),
        (shortcut_minus, "ed_shortcut_minus", 28.0, 28.0, 28, 28, Nearest, OPS_SHORTCUT_MINUS),
        (shortcut_wave, "ed_shortcut_wave", 28.0, 28.0, 28, 28, Nearest, OPS_SHORTCUT_WAVE),
        (shortcut_alert, "ed_shortcut_alert", 12.0, 12.0, 12, 12, Nearest, OPS_SHORTCUT_ALERT),
        (shortcut_key_ctrl, "ed_shortcut_key_ctrl", 26.0, 28.0, 26, 28, Nearest, OPS_SHORTCUT_KEY_CTRL),
        (shortcut_key_shift, "ed_shortcut_key_shift", 34.0, 28.0, 34, 28, Nearest, OPS_SHORTCUT_KEY_SHIFT),
        (shortcut_key_alt, "ed_shortcut_key_alt", 25.0, 28.0, 25, 28, Nearest, OPS_SHORTCUT_KEY_ALT),
        (shortcut_key_space, "ed_shortcut_key_space", 37.0, 28.0, 37, 28, Nearest, OPS_SHORTCUT_KEY_SPACE),
        (shortcut_key_scroll, "ed_shortcut_key_scroll", 35.0, 28.0, 35, 28, Nearest, OPS_SHORTCUT_KEY_SCROLL),
        (shortcut_key_ctrl_hold, "ed_shortcut_key_ctrl_hold", 74.0, 28.0, 74, 28, Nearest, OPS_SHORTCUT_KEY_CTRL_HOLD),
        (shortcut_key_home, "ed_shortcut_key_home", 37.0, 28.0, 37, 28, Nearest, OPS_SHORTCUT_KEY_HOME),
        (shortcut_key_end, "ed_shortcut_key_end", 28.0, 28.0, 28, 28, Nearest, OPS_SHORTCUT_KEY_END),
        (shortcut_key_enter, "ed_shortcut_key_enter", 34.0, 28.0, 34, 28, Nearest, OPS_SHORTCUT_KEY_ENTER),
        (shortcut_key_tab, "ed_shortcut_key_tab", 28.0, 28.0, 28, 28, Nearest, OPS_SHORTCUT_KEY_TAB),
        (shortcut_key_esc, "ed_shortcut_key_esc", 25.0, 28.0, 25, 28, Nearest, OPS_SHORTCUT_KEY_ESC),
        (shortcut_key_del, "ed_shortcut_key_del", 25.0, 28.0, 25, 28, Nearest, OPS_SHORTCUT_KEY_DEL),
        (shortcut_key_backspace, "ed_shortcut_key_backspace", 68.0, 28.0, 68, 28, Nearest, OPS_SHORTCUT_KEY_BACKSPACE),
        (pro_diamond, "ed_pro_diamond", 34.0, 14.0, 34, 14, Nearest, OPS_PRO_DIAMOND),
        (credits_star, "ed_credits_star", 8.0, 8.0, 10, 10, Nearest, OPS_CREDITS_STAR),
        (share, "ed_share", 20.0, 20.0, 20, 20, Nearest, OPS_SHARE),
        (export, "ed_export", 20.0, 20.0, 20, 20, Nearest, OPS_EXPORT),
        (export_video_film, "ed_export_video_film", 20.0, 20.0, 20, 20, Nearest, OPS_EXPORT_VIDEO_FILM),
        (export_info_bang, "ed_export_info_bang", 12.0, 12.0, 12, 12, Nearest, OPS_EXPORT_INFO_BANG),
        (export_edit_path, "ed_export_edit_path", 16.0, 16.0, 16, 16, Nearest, OPS_EXPORT_EDIT_PATH),
        (export_cover_pencil, "ed_export_cover_pencil", 14.0, 14.0, 14, 14, Nearest, OPS_EXPORT_COVER_PENCIL),
        (tab_media, "ed_tab_media", 20.0, 20.0, 20, 20, Nearest, OPS_TAB_MEDIA),
        (tab_media_sel, "ed_tab_media_sel", 20.0, 20.0, 20, 20, Nearest, OPS_TAB_MEDIA_SEL),
        (tab_audio, "ed_tab_audio", 21.0, 20.0, 20, 20, Nearest, OPS_TAB_AUDIO),
        (tab_audio_sel, "ed_tab_audio_sel", 21.0, 20.0, 20, 20, Nearest, OPS_TAB_AUDIO_SEL),
        (tab_text, "ed_tab_text", 21.0, 20.0, 20, 20, Nearest, OPS_TAB_TEXT),
        (tab_text_sel, "ed_tab_text_sel", 21.0, 20.0, 20, 20, Nearest, OPS_TAB_TEXT_SEL),
        (tab_stickers, "ed_tab_stickers", 21.0, 20.0, 20, 20, Nearest, OPS_TAB_STICKERS),
        (tab_stickers_sel, "ed_tab_stickers_sel", 21.0, 20.0, 20, 20, Nearest, OPS_TAB_STICKERS_SEL),
        (tab_effects, "ed_tab_effects", 21.0, 20.0, 20, 20, Nearest, OPS_TAB_EFFECTS),
        (tab_effects_sel, "ed_tab_effects_sel", 21.0, 20.0, 20, 20, Nearest, OPS_TAB_EFFECTS_SEL),
        (tab_transitions, "ed_tab_transitions", 20.0, 20.0, 20, 20, Nearest, OPS_TAB_TRANSITIONS),
        (tab_transitions_sel, "ed_tab_transitions_sel", 20.0, 20.0, 20, 20, Nearest, OPS_TAB_TRANSITIONS_SEL),
        (tab_captions, "ed_tab_captions", 21.0, 20.0, 20, 20, Nearest, OPS_TAB_CAPTIONS),
        (tab_captions_sel, "ed_tab_captions_sel", 21.0, 20.0, 20, 20, Nearest, OPS_TAB_CAPTIONS_SEL),
        (tab_filters, "ed_tab_filters", 21.0, 20.0, 20, 20, Nearest, OPS_TAB_FILTERS),
        (tab_filters_sel, "ed_tab_filters_sel", 21.0, 20.0, 20, 20, Nearest, OPS_TAB_FILTERS_SEL),
        (tab_adjust, "ed_tab_adjust", 21.0, 20.0, 20, 20, Nearest, OPS_TAB_ADJUST),
        (tab_adjust_sel, "ed_tab_adjust_sel", 21.0, 20.0, 20, 20, Nearest, OPS_TAB_ADJUST_SEL),
        (tab_templates, "ed_tab_templates", 21.0, 20.0, 20, 20, Nearest, OPS_TAB_TEMPLATES),
        (tab_templates_sel, "ed_tab_templates_sel", 20.0, 21.0, 20, 20, Nearest, OPS_TAB_TEMPLATES_SEL),
        (tab_ai_avatar, "ed_tab_ai_avatar", 20.0, 20.0, 20, 20, Nearest, OPS_TAB_AI_AVATAR),
        (tab_ai_avatar_sel, "ed_tab_ai_avatar_sel", 20.0, 20.0, 20, 20, Nearest, OPS_TAB_AI_AVATAR_SEL),
        (tab_scroll_right, "ed_tab_scroll_right", 24.0, 24.0, 24, 24, Nearest, OPS_TAB_SCROLL_RIGHT),
        (tab_scroll_left, "ed_tab_scroll_left", 24.0, 24.0, 24, 24, Nearest, OPS_TAB_SCROLL_LEFT),
        (import_plus, "ed_import_plus", 18.0, 18.0, 18, 18, Nearest, OPS_IMPORT_PLUS),
        (media_bar_import_plus, "ed_media_bar_import_plus", 18.0, 18.0, 12, 12, Nearest, OPS_IMPORT_PLUS),
        (favorites_empty_box, "ed_favorites_empty_box", 36.0, 30.0, 36, 30, Nearest, OPS_FAVORITES_EMPTY_BOX),
        (text_collection_empty, "ed_text_collection_empty", 48.0, 48.0, 48, 48, Nearest, OPS_TEXT_COLLECTION_EMPTY),
        (media_common_empty, "ed_media_common_empty", 49.0, 48.0, 49, 48, Nearest, OPS_MEDIA_COMMON_EMPTY),
        (presets_empty_icon, "ed_presets_empty_icon", 32.0, 32.0, 32, 32, Nearest, OPS_PRESETS_EMPTY_ICON),
        (brand_assets_empty_icon, "ed_brand_assets_empty_icon", 36.0, 32.0, 36, 32, Nearest, OPS_BRAND_ASSETS_EMPTY_ICON),
        (brand_refresh, "ed_brand_refresh", 16.0, 16.0, 16, 16, Nearest, OPS_BRAND_REFRESH),
        (brand_settings, "ed_brand_settings", 16.0, 16.0, 16, 16, Nearest, OPS_BRAND_SETTINGS),
        (panel_refresh_exact, "ed_panel_refresh_exact", 16.0, 16.0, 16, 16, Nearest, OPS_PANEL_REFRESH_EXACT),
        (panel_settings_exact, "ed_panel_settings_exact", 18.0, 18.0, 18, 18, Nearest, OPS_PANEL_SETTINGS_EXACT),
        (ai_font_delete_trash, "ed_ai_font_delete_trash", 24.0, 24.0, 18, 18, Nearest, OPS_AI_FONT_DELETE_TRASH),
        (task_success_filled, "ed_task_success_filled", 16.0, 16.0, 16, 16, Nearest, OPS_TASK_SUCCESS_FILLED),
        (task_close, "ed_task_close", 14.0, 14.0, 14, 14, Nearest, OPS_TASK_CLOSE),
        (task_arrow_down, "ed_task_arrow_down", 8.0, 8.0, 8, 8, Nearest, OPS_TASK_ARROW_DOWN),
        (task_arrow_up, "ed_task_arrow_up", 8.0, 8.0, 8, 8, Nearest, OPS_TASK_ARROW_UP),
        (filter_funnel_bars, "ed_filter_funnel_bars", 16.0, 16.0, 16, 16, Nearest, OPS_FILTER_FUNNEL_BARS),
        (media_bar_search, "ed_media_bar_search", 16.0, 16.0, 16, 16, Nearest, OPS_MEDIA_BAR_SEARCH),
        (media_bar_search_btn, "ed_media_bar_search_btn", 25.0, 25.0, 24, 24, Nearest, OPS_MEDIA_BAR_SEARCH_BTN),
        (media_bar_grid, "ed_media_bar_grid", 20.0, 20.0, 20, 20, Nearest, OPS_MEDIA_BAR_GRID),
        (media_bar_list, "ed_media_bar_list", 20.0, 20.0, 20, 20, Nearest, OPS_MEDIA_BAR_LIST),
        (media_bar_sort, "ed_media_bar_sort", 20.0, 20.0, 20, 20, Nearest, OPS_MEDIA_BAR_SORT),
        (media_bar_filter, "ed_media_bar_filter", 20.0, 20.0, 20, 20, Nearest, OPS_MEDIA_BAR_FILTER),
        (media_bar_filter_active, "ed_media_bar_filter_active", 20.0, 20.0, 20, 20, Nearest, OPS_MEDIA_BAR_FILTER_ACTIVE),
        (media_bar_compose_down, "ed_media_bar_compose_down", 8.0, 16.0, 8, 16, Nearest, OPS_MEDIA_BAR_COMPOSE_DOWN),
        (media_bar_compose_up, "ed_media_bar_compose_up", 8.0, 16.0, 8, 16, Nearest, OPS_MEDIA_BAR_COMPOSE_UP),
        (media_bar_compose_down_cyan, "ed_media_bar_compose_down_cyan", 8.0, 16.0, 8, 16, Nearest, OPS_MEDIA_BAR_COMPOSE_DOWN_CYAN),
        (media_bar_compose_up_cyan, "ed_media_bar_compose_up_cyan", 8.0, 16.0, 8, 16, Nearest, OPS_MEDIA_BAR_COMPOSE_UP_CYAN),
        (media_handle_left, "ed_media_handle_left", 3.0, 18.0, 3, 18, Nearest, OPS_MEDIA_HANDLE_LEFT),
        (media_handle_right, "ed_media_handle_right", 3.0, 18.0, 3, 18, Nearest, OPS_MEDIA_HANDLE_RIGHT),
        (media_card_add, "ed_media_card_add", 18.0, 18.0, 18, 18, Nearest, OPS_MEDIA_CARD_ADD),
        (drag_type_video, "ed_drag_type_video", 24.0, 24.0, 24, 24, Nearest, OPS_DRAG_TYPE_VIDEO),
        (drag_type_photo, "ed_drag_type_photo", 24.0, 24.0, 24, 24, Nearest, OPS_DRAG_TYPE_PHOTO),
        (drag_type_audio_24, "ed_drag_type_audio_24", 24.0, 24.0, 24, 24, Nearest, OPS_DRAG_TYPE_AUDIO),
        (drag_type_audio_32, "ed_drag_type_audio_32", 24.0, 24.0, 32, 32, Nearest, OPS_DRAG_TYPE_AUDIO),
        (drag_type_folder, "ed_drag_type_folder", 16.0, 14.0, 12, 10, Nearest, OPS_DRAG_TYPE_FOLDER),
        (ai_clipper, "ed_ai_clipper", 20.0, 20.0, 20, 20, Nearest, OPS_AI_CLIPPER),
        (ai_generate, "ed_ai_generate", 16.0, 16.0, 18, 18, Nearest, OPS_AI_GENERATE),
        (ai_avatars, "ed_ai_avatars", 16.0, 16.0, 18, 18, Nearest, OPS_AI_AVATARS),
        (record, "ed_record", 14.0, 14.0, 18, 18, Nearest, OPS_RECORD),
        (media_bar_record, "ed_media_bar_record", 14.0, 14.0, 14, 14, Nearest, OPS_RECORD),
        (help_tip, "ed_help_tip", 10.0, 10.0, 10, 10, Nearest, OPS_HELP_TIP),
        (tl_add, "ed_tl_add", 24.0, 24.0, 24, 24, Nearest, OPS_TL_ADD),
        (tl_tab_pin_active, "ed_tl_tab_pin_active", 10.0, 10.0, 10, 10, Nearest, OPS_TL_TAB_PIN_ACTIVE),
        (tl_tab_pin_inactive, "ed_tl_tab_pin_inactive", 10.0, 10.0, 10, 10, Nearest, OPS_TL_TAB_PIN_INACTIVE),
        (tl_tab_more_active, "ed_tl_tab_more_active", 16.0, 16.0, 16, 16, Nearest, OPS_TL_TAB_MORE_ACTIVE),
        (tl_tab_more_inactive, "ed_tl_tab_more_inactive", 16.0, 16.0, 16, 16, Nearest, OPS_TL_TAB_MORE_INACTIVE),
        (tl_tab_drop, "ed_tl_tab_drop", 20.0, 20.0, 20, 20, Nearest, OPS_TL_TAB_DROP),
        (tl_select, "ed_tl_select", 24.0, 24.0, 24, 24, Nearest, OPS_TL_SELECT),
        (tl_mode_split, "ed_tl_mode_split", 24.0, 24.0, 24, 24, Nearest, OPS_TL_MODE_SPLIT),
        (tl_mode_select_left, "ed_tl_mode_select_left", 24.0, 24.0, 24, 24, Nearest, OPS_TL_MODE_SELECT_LEFT),
        (tl_mode_select_right, "ed_tl_mode_select_right", 24.0, 24.0, 24, 24, Nearest, OPS_TL_MODE_SELECT_RIGHT),
        (tl_combo_arrow_down, "ed_tl_combo_arrow_down", 14.0, 8.0, 14, 8, Nearest, OPS_TL_COMBO_ARROW_DOWN),
        (tl_combo_arrow_up, "ed_tl_combo_arrow_up", 14.0, 8.0, 14, 8, Nearest, OPS_TL_COMBO_ARROW_UP),
        (tl_split_arrow_down, "ed_tl_split_arrow_down", 12.0, 8.0, 12, 8, Nearest, OPS_TL_SPLIT_ARROW_DOWN),
        (tl_split_arrow_up, "ed_tl_split_arrow_up", 12.0, 8.0, 12, 8, Nearest, OPS_TL_SPLIT_ARROW_UP),
        (tl_undo, "ed_tl_undo", 24.0, 24.0, 24, 24, Nearest, OPS_TL_UNDO),
        (tl_redo, "ed_tl_redo", 24.0, 24.0, 24, 24, Nearest, OPS_TL_REDO),
        (tl_delete_left, "ed_tl_delete_left", 24.0, 24.0, 24, 24, Nearest, OPS_TL_DELETE_LEFT),
        (tl_delete_right, "ed_tl_delete_right", 24.0, 24.0, 24, 24, Nearest, OPS_TL_DELETE_RIGHT),
        (tl_split, "ed_tl_split", 24.0, 24.0, 24, 24, Nearest, OPS_TL_SPLIT),
        (tl_delete, "ed_tl_delete", 24.0, 24.0, 24, 24, Nearest, OPS_TL_DELETE),
        (tl_marker, "ed_tl_marker", 24.0, 24.0, 24, 24, Nearest, OPS_TL_MARKER),
        (tl_marker_delete, "ed_tl_marker_delete", 24.0, 24.0, 24, 24, Nearest, OPS_TL_MARKER_DELETE),
        (tl_crop, "ed_tl_crop", 24.0, 24.0, 24, 24, Nearest, OPS_TL_CROP),
        (tl_more_actions, "ed_tl_more_actions", 24.0, 24.0, 24, 24, Nearest, OPS_TL_MORE_ACTIONS),
        (tl_freeze, "ed_tl_freeze", 24.0, 24.0, 24, 24, Nearest, OPS_TL_FREEZE),
        (tl_reverse, "ed_tl_reverse", 24.0, 24.0, 24, 24, Nearest, OPS_TL_REVERSE),
        (tl_mirror, "ed_tl_mirror", 24.0, 24.0, 24, 24, Nearest, OPS_TL_MIRROR),
        (tl_rotate, "ed_tl_rotate", 24.0, 24.0, 24, 24, Nearest, OPS_TL_ROTATE),
        (tl_video_expand, "ed_tl_video_expand", 24.0, 24.0, 24, 24, Nearest, OPS_TL_VIDEO_EXPAND),
        (tl_split_scenes, "ed_tl_split_scenes", 24.0, 24.0, 24, 24, Nearest, OPS_TL_SPLIT_SCENES),
        (tl_auto_removal, "ed_tl_auto_removal", 24.0, 24.0, 24, 24, Nearest, OPS_TL_AUTO_REMOVAL),
        (tl_auto_removal_on, "ed_tl_auto_removal_on", 24.0, 24.0, 24, 24, Nearest, OPS_TL_AUTO_REMOVAL_ON),
        (tl_auto_adjust, "ed_tl_auto_adjust", 24.0, 24.0, 24, 24, Nearest, OPS_TL_AUTO_ADJUST),
        (tl_auto_adjust_on, "ed_tl_auto_adjust_on", 24.0, 24.0, 24, 24, Nearest, OPS_TL_AUTO_ADJUST_ON),
        (tl_enhance_visuals, "ed_tl_enhance_visuals", 24.0, 24.0, 24, 24, Nearest, OPS_TL_ENHANCE_VISUALS),
        (tl_enhance_visuals_on, "ed_tl_enhance_visuals_on", 24.0, 24.0, 24, 24, Nearest, OPS_TL_ENHANCE_VISUALS_ON),
        (tl_extract_audio, "ed_tl_extract_audio", 24.0, 24.0, 24, 24, Nearest, OPS_TL_EXTRACT_AUDIO),
        (tl_extract_audio_on, "ed_tl_extract_audio_on", 24.0, 24.0, 24, 24, Nearest, OPS_TL_EXTRACT_AUDIO_ON),
        (tl_enhance_audio, "ed_tl_enhance_audio", 24.0, 24.0, 24, 24, Nearest, OPS_TL_ENHANCE_AUDIO),
        (tl_enhance_audio_on, "ed_tl_enhance_audio_on", 24.0, 24.0, 24, 24, Nearest, OPS_TL_ENHANCE_AUDIO_ON),
        (tl_enhance_quality, "ed_tl_enhance_quality", 24.0, 24.0, 24, 24, Nearest, OPS_TL_ENHANCE_QUALITY),
        (tl_enhance_quality_on, "ed_tl_enhance_quality_on", 24.0, 24.0, 24, 24, Nearest, OPS_TL_ENHANCE_QUALITY_ON),
        (tl_transcript, "ed_tl_transcript", 24.0, 24.0, 24, 24, Nearest, OPS_TL_TRANSCRIPT),
        (tl_transcript_on, "ed_tl_transcript_on", 24.0, 24.0, 24, 24, Nearest, OPS_TL_TRANSCRIPT_ON),
        (tl_ai_beat, "ed_tl_ai_beat", 24.0, 24.0, 24, 24, Nearest, OPS_TL_AI_BEAT),
        (tl_ai_beat_on, "ed_tl_ai_beat_on", 24.0, 24.0, 24, 24, Nearest, OPS_TL_AI_BEAT_ON),
        (tl_normalize_loudness, "ed_tl_normalize_loudness", 24.0, 24.0, 24, 24, Nearest, OPS_TL_NORMALIZE_LOUDNESS),
        (tl_normalize_loudness_on, "ed_tl_normalize_loudness_on", 24.0, 24.0, 24, 24, Nearest, OPS_TL_NORMALIZE_LOUDNESS_ON),
        (tl_enhance_voice, "ed_tl_enhance_voice", 24.0, 24.0, 24, 24, Nearest, OPS_TL_ENHANCE_VOICE),
        (tl_enhance_voice_on, "ed_tl_enhance_voice_on", 24.0, 24.0, 24, 24, Nearest, OPS_TL_ENHANCE_VOICE_ON),
        (tl_reduce_noise, "ed_tl_reduce_noise", 24.0, 24.0, 24, 24, Nearest, OPS_TL_REDUCE_NOISE),
        (tl_reduce_noise_on, "ed_tl_reduce_noise_on", 24.0, 24.0, 24, 24, Nearest, OPS_TL_REDUCE_NOISE_ON),
        (tl_vocal_isolation, "ed_tl_vocal_isolation", 24.0, 24.0, 24, 24, Nearest, OPS_TL_VOCAL_ISOLATION),
        (tl_vocal_isolation_on, "ed_tl_vocal_isolation_on", 24.0, 24.0, 24, 24, Nearest, OPS_TL_VOCAL_ISOLATION_ON),
        (tl_magnet_on, "ed_tl_magnet_on", 24.0, 24.0, 24, 24, Nearest, OPS_TL_MAGNET_ON),
        (tl_magnet_off, "ed_tl_magnet_off", 24.0, 24.0, 24, 24, Nearest, OPS_TL_MAGNET_OFF),
        (tl_snap_on, "ed_tl_snap_on", 24.0, 24.0, 24, 24, Nearest, OPS_TL_SNAP_ON),
        (tl_snap_off, "ed_tl_snap_off", 24.0, 24.0, 24, 24, Nearest, OPS_TL_SNAP_OFF),
        (tl_linkage_on, "ed_tl_linkage_on", 24.0, 24.0, 24, 24, Nearest, OPS_TL_LINKAGE_ON),
        (tl_linkage_off, "ed_tl_linkage_off", 24.0, 24.0, 24, 24, Nearest, OPS_TL_LINKAGE_OFF),
        (tl_preview_off, "ed_tl_preview_off", 24.0, 24.0, 24, 24, Nearest, OPS_TL_PREVIEW_OFF),
        (tl_preview_on, "ed_tl_preview_on", 24.0, 24.0, 24, 24, Nearest, OPS_TL_PREVIEW_ON),
        (tl_zoom_fit, "ed_tl_zoom_fit", 24.0, 24.0, 24, 24, Nearest, OPS_TL_ZOOM_FIT),
        (tl_zoom_out, "ed_tl_zoom_out", 24.0, 24.0, 24, 24, Nearest, OPS_TL_ZOOM_OUT),
        (tl_zoom_in, "ed_tl_zoom_in", 24.0, 24.0, 24, 24, Nearest, OPS_TL_ZOOM_IN),
        (tl_playhead, "ed_tl_playhead", 14.0, 14.0, 14, 14, Nearest, OPS_TL_PLAYHEAD),
        (tl_playhead_pressed, "ed_tl_playhead_pressed", 14.0, 14.0, 14, 14, Nearest, OPS_TL_PLAYHEAD_PRESSED),
        (tl_playhead_adsorb, "ed_tl_playhead_adsorb", 14.0, 14.0, 14, 14, Nearest, OPS_TL_PLAYHEAD_ADSORB),
        (tl_playhead_adsorb_pressed, "ed_tl_playhead_adsorb_pressed", 14.0, 14.0, 14, 14, Nearest, OPS_TL_PLAYHEAD_ADSORB_PRESSED),
        (player_menu, "ed_player_menu", 28.0, 28.0, 30, 32, Nearest, OPS_PLAYER_MENU),
        (player_play, "ed_player_play", 28.0, 28.0, 28, 28, Nearest, OPS_PLAYER_PLAY),
        (player_pause, "ed_player_pause", 28.0, 28.0, 28, 28, Nearest, OPS_PLAYER_PAUSE),
        (player_safe_off_tiktok, "ed_player_safe_off_tiktok", 24.0, 24.0, 24, 24, Nearest, OPS_PLAYER_SAFE_OFF_TIKTOK),
        (player_safe_on_tiktok, "ed_player_safe_on_tiktok", 24.0, 24.0, 24, 24, Nearest, OPS_PLAYER_SAFE_ON_TIKTOK),
        (player_safe_on_youtube, "ed_player_safe_on_youtube", 24.0, 24.0, 24, 24, Nearest, OPS_PLAYER_SAFE_ON_YOUTUBE),
        (player_safe_on_instagram, "ed_player_safe_on_instagram", 24.0, 24.0, 24, 24, Nearest, OPS_PLAYER_SAFE_ON_INSTAGRAM),
        (player_safe_menu_tiktok, "ed_player_safe_menu_tiktok", 24.0, 24.0, 24, 24, Nearest, OPS_PLAYER_SAFE_MENU_TIKTOK),
        (player_safe_menu_youtube, "ed_player_safe_menu_youtube", 24.0, 24.0, 24, 24, Nearest, OPS_PLAYER_SAFE_MENU_YOUTUBE),
        (player_safe_menu_instagram, "ed_player_safe_menu_instagram", 24.0, 24.0, 24, 24, Nearest, OPS_PLAYER_SAFE_MENU_INSTAGRAM),
        (player_scale_disable, "ed_player_scale_disable", 24.0, 24.0, 28, 28, Nearest, OPS_PLAYER_SCALE_DISABLE),
        (player_scale_enable, "ed_player_scale_enable", 24.0, 24.0, 28, 28, Nearest, OPS_PLAYER_SCALE_ENABLE),
        (player_scale_down, "ed_player_scale_down", 24.0, 24.0, 24, 24, Nearest, OPS_PLAYER_SCALE_DOWN),
        (player_scale_up, "ed_player_scale_up", 24.0, 24.0, 24, 24, Nearest, OPS_PLAYER_SCALE_UP),
        (player_scale_slider, "ed_player_scale_slider", 8.0, 12.0, 8, 12, Nearest, OPS_PLAYER_SCALE_SLIDER),
        (player_fullscreen, "ed_player_fullscreen", 14.0, 14.0, 14, 14, Nearest, OPS_PLAYER_FULLSCREEN),
        (player_quit_fullscreen, "ed_player_quit_fullscreen", 28.0, 28.0, 28, 28, Nearest, OPS_PLAYER_QUIT_FULLSCREEN),
        (player_progress_dot, "ed_player_progress_dot", 8.0, 8.0, 16, 16, Nearest, OPS_PLAYER_PROGRESS_DOT),
        (player_edit_close, "ed_player_edit_close", 16.0, 16.0, 20, 20, Linear, OPS_PLAYER_EDIT_CLOSE),
        (player_edit_rotate, "ed_player_edit_rotate", 20.0, 20.0, 32, 32, Linear, OPS_PLAYER_EDIT_ROTATE),
        (player_edit_cursor_scale, "ed_player_edit_cursor_scale", 30.0, 20.0, 30, 20, Linear, OPS_PLAYER_EDIT_CURSOR_SCALE),
        (checkbox_checked, "ed_checkbox_checked", 12.0, 12.0, 12, 12, Nearest, OPS_CHECKBOX_CHECKED),
        (checkbox_partial, "ed_checkbox_partial", 12.0, 12.0, 12, 12, Nearest, OPS_CHECKBOX_PARTIAL),
        (linkage_icon_effect, "ed_linkage_icon_effect", 14.0, 14.0, 14, 14, Nearest, OPS_LINKAGE_ICON_EFFECT),
        (linkage_icon_filter, "ed_linkage_icon_filter", 14.0, 14.0, 14, 14, Nearest, OPS_LINKAGE_ICON_FILTER),
        (linkage_icon_adjust, "ed_linkage_icon_adjust", 14.0, 14.0, 14, 14, Nearest, OPS_LINKAGE_ICON_ADJUST),
        (voiceover_mic_warning, "ed_voiceover_mic_warning", 10.0, 11.0, 10, 11, Nearest, OPS_VOICEOVER_MIC_WARNING),
        (voiceover_win_close, "ed_voiceover_win_close", 32.0, 32.0, 32, 32, Nearest, OPS_VOICEOVER_WIN_CLOSE),
        (voiceover_vip_subscribed, "ed_voiceover_vip_subscribed", 12.0, 12.0, 12, 12, Nearest, OPS_VOICEOVER_VIP_SUBSCRIBED),
        (voiceover_combo_down, "ed_voiceover_combo_down", 14.0, 8.0, 14, 8, Nearest, OPS_VOICEOVER_COMBO_DOWN),
        (voiceover_combo_up, "ed_voiceover_combo_up", 14.0, 8.0, 14, 8, Nearest, OPS_VOICEOVER_COMBO_UP),
        (voiceover_spin_up, "ed_voiceover_spin_up", 12.0, 8.0, 12, 8, Nearest, OPS_VOICEOVER_SPIN_UP),
        (voiceover_spin_down, "ed_voiceover_spin_down", 12.0, 8.0, 12, 8, Nearest, OPS_VOICEOVER_SPIN_DOWN),
        (quick_edit_entry, "ed_quick_edit_entry", 20.0, 20.0, 20, 20, Nearest, OPS_QUICK_EDIT_ENTRY),
        (editpilot_logo, "ed_editpilot_logo", 20.0, 20.0, 20, 20, Nearest, OPS_EDITPILOT_LOGO),
        (tl_placeholder_film, "ed_tl_placeholder_film", 32.0, 32.0, 32, 32, Nearest, OPS_TL_PLACEHOLDER_FILM),
        (th_video, "ed_th_video", 16.0, 16.0, 16, 16, Nearest, OPS_TH_VIDEO),
        (th_audio, "ed_th_audio", 16.0, 16.0, 16, 16, Nearest, OPS_TH_AUDIO),
        (th_text, "ed_th_text", 16.0, 16.0, 16, 16, Nearest, OPS_TH_TEXT),
        (th_sticker, "ed_th_sticker", 16.0, 16.0, 16, 16, Nearest, OPS_TH_STICKER),
        (th_lock_off, "ed_th_lock_off", 16.0, 16.0, 16, 16, Nearest, OPS_TH_LOCK_OFF),
        (th_lock_on, "ed_th_lock_on", 16.0, 16.0, 16, 16, Nearest, OPS_TH_LOCK_ON),
        (th_hide_off, "ed_th_hide_off", 16.0, 16.0, 16, 16, Nearest, OPS_TH_HIDE_OFF),
        (th_hide_on, "ed_th_hide_on", 16.0, 16.0, 16, 16, Nearest, OPS_TH_HIDE_ON),
        (th_mute_off, "ed_th_mute_off", 16.0, 16.0, 16, 16, Nearest, OPS_TH_MUTE_OFF),
        (th_mute_on, "ed_th_mute_on", 16.0, 16.0, 16, 16, Nearest, OPS_TH_MUTE_ON),
        (th_more, "ed_th_more", 21.0, 20.0, 16, 16, Nearest, OPS_TH_MORE),
        (th_cover_edit, "ed_th_cover_edit", 18.0, 18.0, 14, 14, Nearest, OPS_TH_COVER_EDIT),
        (th_cover_del, "ed_th_cover_del", 12.0, 12.0, 12, 12, Nearest, OPS_TH_COVER_DEL),
        (insp_reset, "ed_insp_reset", 23.0, 22.0, 18, 18, Nearest, OPS_INSP_RESET),
        (insp_align_left, "ed_insp_align_left", 26.0, 23.0, 26, 22, Nearest, OPS_INSP_ALIGN_LEFT),
        (insp_align_hcenter, "ed_insp_align_hcenter", 27.0, 23.0, 26, 22, Nearest, OPS_INSP_ALIGN_HCENTER),
        (insp_align_right, "ed_insp_align_right", 27.0, 23.0, 26, 22, Nearest, OPS_INSP_ALIGN_RIGHT),
        (insp_align_top, "ed_insp_align_top", 27.0, 23.0, 26, 22, Nearest, OPS_INSP_ALIGN_TOP),
        (insp_align_vcenter, "ed_insp_align_vcenter", 27.0, 23.0, 26, 22, Nearest, OPS_INSP_ALIGN_VCENTER),
        (insp_align_bottom, "ed_insp_align_bottom", 27.0, 23.0, 26, 22, Nearest, OPS_INSP_ALIGN_BOTTOM),
        (insp_dist_h, "ed_insp_dist_h", 26.0, 23.0, 26, 22, Nearest, OPS_INSP_DIST_H),
        (insp_dist_v, "ed_insp_dist_v", 26.0, 23.0, 26, 22, Nearest, OPS_INSP_DIST_V),
        (proj_analyze_star, "ed_proj_analyze_star", 16.0, 16.0, 16, 16, Nearest, OPS_PROJ_ANALYZE_STAR),
        (proj_vip_diamond, "ed_proj_vip_diamond", 14.0, 14.0, 14, 14, Nearest, OPS_PROJ_VIP_DIAMOND),
        (proj_auto_adjust, "ed_proj_auto_adjust", 24.0, 24.0, 24, 24, Nearest, OPS_PROJ_AUTO_ADJUST),
        (proj_color_match, "ed_proj_color_match", 24.0, 24.0, 24, 24, Nearest, OPS_PROJ_COLOR_MATCH),
        (proj_loudness, "ed_proj_loudness", 24.0, 24.0, 24, 24, Nearest, OPS_PROJ_LOUDNESS),
        (proj_enhance_voice, "ed_proj_enhance_voice", 24.0, 24.0, 24, 24, Nearest, OPS_PROJ_ENHANCE_VOICE),
        (proj_retouch, "ed_proj_retouch", 24.0, 24.0, 24, 24, Nearest, OPS_PROJ_RETOUCH),
        (proj_enhance_quality, "ed_proj_enhance_quality", 24.0, 24.0, 24, 24, Nearest, OPS_PROJ_ENHANCE_QUALITY),
        (rec_move_grip, "ed_rec_move_grip", 24.0, 24.0, 24, 24, Nearest, OPS_REC_MOVE_GRIP),
        (rec_camera_on, "ed_rec_camera_on", 24.0, 24.0, 24, 24, Nearest, OPS_REC_CAMERA_ON),
        (rec_camera_off, "ed_rec_camera_off", 24.0, 24.0, 24, 24, Nearest, OPS_REC_CAMERA_OFF),
        (rec_mic_on, "ed_rec_mic_on", 24.0, 24.0, 24, 24, Nearest, OPS_REC_MIC_ON),
        (rec_mic_off, "ed_rec_mic_off", 24.0, 24.0, 24, 24, Nearest, OPS_REC_MIC_OFF),
        (rec_start_dot, "ed_rec_start_dot", 24.0, 24.0, 24, 24, Linear, OPS_REC_START_DOT),
        (rec_pause_circle, "ed_rec_pause_circle", 36.0, 36.0, 36, 36, Linear, OPS_REC_PAUSE_CIRCLE),
        (rec_resume_play, "ed_rec_resume_play", 20.0, 20.0, 20, 20, Linear, OPS_REC_RESUME_PLAY),
        (rec_stop_circle, "ed_rec_stop_circle", 36.0, 36.0, 36, 36, Linear, OPS_REC_STOP_CIRCLE),
        (rec_range_slider_left, "ed_rec_range_slider_left", 12.0, 28.0, 12, 28, Nearest, OPS_REC_RANGE_SLIDER_LEFT),
        (rec_range_slider_right, "ed_rec_range_slider_right", 12.0, 28.0, 12, 28, Nearest, OPS_REC_RANGE_SLIDER_RIGHT),
        (rec_arrow_down, "ed_rec_arrow_down", 8.0, 16.0, 8, 16, Nearest, OPS_REC_ARROW_DOWN),
        (rec_little_star, "ed_rec_little_star", 14.0, 15.0, 14, 15, Linear, OPS_REC_LITTLE_STAR),
        (rec_tts_badge, "ed_rec_tts_badge", 20.0, 20.0, 20, 20, Linear, OPS_REC_TTS_BADGE),
        (rec_head_circle_on, "ed_rec_head_circle_on", 29.0, 29.0, 28, 28, Linear, OPS_REC_HEAD_CIRCLE_ON),
        (rec_head_circle_off, "ed_rec_head_circle_off", 29.0, 29.0, 28, 28, Linear, OPS_REC_HEAD_CIRCLE_OFF),
        (rec_head_rect_on, "ed_rec_head_rect_on", 29.0, 29.0, 28, 28, Linear, OPS_REC_HEAD_RECT_ON),
        (rec_head_rect_off, "ed_rec_head_rect_off", 28.0, 29.0, 28, 28, Linear, OPS_REC_HEAD_RECT_OFF),
        (rec_head_close, "ed_rec_head_close", 29.0, 29.0, 28, 28, Linear, OPS_REC_HEAD_CLOSE),
        (rec_camera_loading, "ed_rec_camera_loading", 24.0, 24.0, 24, 24, Linear, OPS_REC_CAMERA_LOADING),
        (rec_tool_auto_captions, "ed_rec_tool_auto_captions", 20.0, 20.0, 20, 20, Linear, OPS_REC_TOOL_AUTO_CAPTIONS),
        (rec_tool_retouch, "ed_rec_tool_retouch", 20.0, 20.0, 20, 20, Linear, OPS_REC_TOOL_RETOUCH),
        (rec_tool_enhance_voice, "ed_rec_tool_enhance_voice", 20.0, 20.0, 20, 20, Linear, OPS_REC_TOOL_ENHANCE_VOICE),
        (rec_tool_change_voice, "ed_rec_tool_change_voice", 20.0, 20.0, 20, 20, Linear, OPS_REC_TOOL_CHANGE_VOICE),
        (font_fav_false, "ed_font_fav_false", 16.0, 16.0, 16, 16, Nearest, OPS_FONT_FAV_FALSE),
        (font_fav_true, "ed_font_fav_true", 16.0, 16.0, 16, 16, Nearest, OPS_FONT_FAV_TRUE),
        (font_download, "ed_font_download", 16.0, 16.0, 16, 16, Nearest, OPS_FONT_DOWNLOAD),
        (font_scroll_up, "ed_font_scroll_up", 8.0, 8.0, 8, 8, Nearest, OPS_FONT_SCROLL_UP),
        (font_scroll_down, "ed_font_scroll_down", 8.0, 8.0, 8, 8, Nearest, OPS_FONT_SCROLL_DOWN),
        (font_pick_check, "ed_font_pick_check", 28.0, 28.0, 28, 28, Nearest, OPS_FONT_PICK_CHECK),
        (text_spin_up, "ed_text_spin_up", 14.0, 8.0, 14, 8, Nearest, OPS_TEXT_SPIN_UP),
        (text_spin_down, "ed_text_spin_down", 14.0, 8.0, 14, 8, Nearest, OPS_TEXT_SPIN_DOWN),
        (text_color_chevron, "ed_text_color_chevron", 14.0, 8.0, 14, 8, Nearest, OPS_TEXT_COLOR_CHEVRON),
        (text_pat_bold, "ed_text_pat_bold", 26.0, 22.0, 26, 22, Nearest, OPS_TEXT_PAT_BOLD),
        (text_pat_underline, "ed_text_pat_underline", 26.0, 22.0, 26, 22, Nearest, OPS_TEXT_PAT_UNDERLINE),
        (text_pat_italic, "ed_text_pat_italic", 26.0, 22.0, 26, 22, Nearest, OPS_TEXT_PAT_ITALIC),
        (text_case_upper, "ed_text_case_upper", 26.0, 22.0, 26, 22, Nearest, OPS_TEXT_CASE_UPPER),
        (text_case_lower, "ed_text_case_lower", 26.0, 22.0, 26, 22, Nearest, OPS_TEXT_CASE_LOWER),
        (text_case_title, "ed_text_case_title", 26.0, 22.0, 26, 22, Nearest, OPS_TEXT_CASE_TITLE),
        (text_align_left_sel, "ed_text_align_left_sel", 14.0, 14.0, 14, 14, Nearest, OPS_TEXT_ALIGN_LEFT_SEL),
        (text_align_left_def, "ed_text_align_left_def", 14.0, 14.0, 14, 14, Nearest, OPS_TEXT_ALIGN_LEFT_DEF),
        (text_align_hcenter_sel, "ed_text_align_hcenter_sel", 14.0, 14.0, 14, 14, Nearest, OPS_TEXT_ALIGN_HCENTER_SEL),
        (text_align_hcenter_def, "ed_text_align_hcenter_def", 14.0, 14.0, 14, 14, Nearest, OPS_TEXT_ALIGN_HCENTER_DEF),
        (text_align_right_sel, "ed_text_align_right_sel", 14.0, 14.0, 14, 14, Nearest, OPS_TEXT_ALIGN_RIGHT_SEL),
        (text_align_right_def, "ed_text_align_right_def", 14.0, 14.0, 14, 14, Nearest, OPS_TEXT_ALIGN_RIGHT_DEF),
        (text_align_vtop_sel, "ed_text_align_vtop_sel", 14.0, 14.0, 14, 14, Nearest, OPS_TEXT_ALIGN_VTOP_SEL),
        (text_align_vtop_def, "ed_text_align_vtop_def", 14.0, 14.0, 14, 14, Nearest, OPS_TEXT_ALIGN_VTOP_DEF),
        (text_align_vcenter_sel, "ed_text_align_vcenter_sel", 14.0, 14.0, 14, 14, Nearest, OPS_TEXT_ALIGN_VCENTER_SEL),
        (text_align_vcenter_def, "ed_text_align_vcenter_def", 14.0, 14.0, 14, 14, Nearest, OPS_TEXT_ALIGN_VCENTER_DEF),
        (text_align_vbottom_sel, "ed_text_align_vbottom_sel", 14.0, 14.0, 14, 14, Nearest, OPS_TEXT_ALIGN_VBOTTOM_SEL),
        (text_align_vbottom_def, "ed_text_align_vbottom_def", 14.0, 14.0, 14, 14, Nearest, OPS_TEXT_ALIGN_VBOTTOM_DEF),
        (preset_style_none, "ed_preset_style_none", 25.0, 25.0, 24, 24, Linear, OPS_PRESET_STYLE_NONE),
        (preset_style_unfold, "ed_preset_style_unfold", 12.0, 12.0, 12, 12, Linear, OPS_PRESET_STYLE_UNFOLD),
        (preset_style_fold, "ed_preset_style_fold", 12.0, 12.0, 12, 12, Linear, OPS_PRESET_STYLE_FOLD),
        (text_bg_square, "ed_text_bg_square", 40.0, 40.0, 40, 40, Linear, OPS_TEXT_BG_SQUARE),
        (text_bg_wrap, "ed_text_bg_wrap", 40.0, 40.0, 40, 40, Linear, OPS_TEXT_BG_WRAP),
        (text_curve_icon, "ed_text_curve_icon", 62.0, 62.0, 62, 62, Linear, OPS_TEXT_CURVE_ICON),
        (filter_funnel_icon, "ed_filter_funnel_icon", 14.0, 10.0, 14, 10, Linear, OPS_FILTER_FUNNEL_ICON),
        (kf_left_active, "ed_kf_left_active", 6.0, 16.0, 6, 16, Nearest, OPS_KF_LEFT_ACTIVE),
        (kf_left_inactive, "ed_kf_left_inactive", 6.0, 16.0, 6, 16, Nearest, OPS_KF_LEFT_INACTIVE),
        (kf_right_active, "ed_kf_right_active", 6.0, 16.0, 6, 16, Nearest, OPS_KF_RIGHT_ACTIVE),
        (kf_right_inactive, "ed_kf_right_inactive", 6.0, 16.0, 6, 16, Nearest, OPS_KF_RIGHT_INACTIVE),
        (kf_add_unhovered, "ed_kf_add_unhovered", 12.0, 17.0, 12, 17, Nearest, OPS_KF_ADD_UNHOVERED),
        (kf_add_hovered, "ed_kf_add_hovered", 12.0, 17.0, 12, 17, Nearest, OPS_KF_ADD_HOVERED),
        (kf_added_unhovered, "ed_kf_added_unhovered", 12.0, 17.0, 12, 17, Nearest, OPS_KF_ADDED_UNHOVERED),
        (kf_added_hovered, "ed_kf_added_hovered", 12.0, 17.0, 12, 17, Nearest, OPS_KF_ADDED_HOVERED),
        (rmbg_smart_brush, "ed_rmbg_smart_brush", 16.0, 16.0, 16, 16, Linear, OPS_RMBG_SMART_BRUSH),
        (rmbg_smart_eraser, "ed_rmbg_smart_eraser", 16.0, 16.0, 16, 16, Linear, OPS_RMBG_SMART_ERASER),
        (rmbg_brush, "ed_rmbg_brush", 16.0, 16.0, 16, 16, Linear, OPS_RMBG_BRUSH),
        (rmbg_eraser, "ed_rmbg_eraser", 16.0, 16.0, 16, 16, Linear, OPS_RMBG_ERASER),
        (tr_close, "ed_tr_close", 16.0, 16.0, 16, 16, Linear, OPS_TR_CLOSE),
        (tr_search, "ed_tr_search", 18.0, 18.0, 16, 16, Linear, OPS_TR_SEARCH),
        (tr_search_close, "ed_tr_search_close", 18.0, 19.0, 18, 18, Linear, OPS_TR_SEARCH_CLOSE),
        (tr_prev, "ed_tr_prev", 22.0, 23.0, 18, 18, Linear, OPS_TR_PREV),
        (tr_next, "ed_tr_next", 22.0, 23.0, 18, 18, Linear, OPS_TR_NEXT),
        (tr_show_cuts, "ed_tr_show_cuts", 24.0, 24.0, 24, 24, Linear, OPS_TR_SHOW_CUTS),
        (tr_show_cuts_active, "ed_tr_show_cuts_active", 24.0, 24.0, 24, 24, Linear, OPS_TR_SHOW_CUTS_ACTIVE),
        (tr_edit, "ed_tr_edit", 24.0, 24.0, 24, 24, Linear, OPS_TR_EDIT),
        (tr_edit_active, "ed_tr_edit_active", 24.0, 24.0, 24, 24, Linear, OPS_TR_EDIT_ACTIVE),
        (tr_remove_fillers, "ed_tr_remove_fillers", 16.0, 16.0, 16, 16, Linear, OPS_TR_REMOVE_FILLERS),
        (tr_remove_fillers_active, "ed_tr_remove_fillers_active", 16.0, 16.0, 16, 16, Linear, OPS_TR_REMOVE_FILLERS_ACTIVE),
        (tr_auto_captions, "ed_tr_auto_captions", 16.0, 16.0, 16, 16, Linear, OPS_TR_AUTO_CAPTIONS),
        (tr_fold, "ed_tr_fold", 16.0, 16.0, 16, 16, Linear, OPS_TR_FOLD),
        (tr_expand, "ed_tr_expand", 16.0, 16.0, 16, 16, Linear, OPS_TR_EXPAND),
        (tr_warning, "ed_tr_warning", 48.0, 48.0, 48, 48, Linear, OPS_TR_WARNING),
        (tr_warning_yellow, "ed_tr_warning_yellow", 12.0, 12.0, 12, 12, Linear, OPS_TR_WARNING_YELLOW),
        (tr_cancel_banner, "ed_tr_cancel_banner", 14.0, 14.0, 14, 14, Linear, OPS_TR_CANCEL_BANNER),
        (tr_loading_done, "ed_tr_loading_done", 14.0, 14.0, 14, 14, Linear, OPS_TR_LOADING_DONE),
        (tr_tip_delete, "ed_tr_tip_delete", 20.0, 20.0, 16, 16, Linear, OPS_TR_TIP_DELETE),
        (tr_tip_restore, "ed_tr_tip_restore", 20.0, 20.0, 16, 16, Linear, OPS_TR_TIP_RESTORE),
        (tr_tip_unmark, "ed_tr_tip_unmark", 20.0, 20.0, 16, 16, Linear, OPS_TR_TIP_UNMARK),
    ],
    cursors: [
        (cursor_fold_close, 24.0, 24.0, 24, 24, 15.0, 12.0, true, OPS_CURSOR_TRACK_HEADER_CLOSE),
        (cursor_fold_open, 24.0, 24.0, 24, 24, 8.0, 12.0, true, OPS_CURSOR_TRACK_HEADER_OPEN),
        (cursor_cut_left, 24.0, 24.0, 24, 24, 12.0, 12.0, true, OPS_CURSOR_CUT_LEFT),
        (cursor_cut_right, 24.0, 24.0, 24, 24, 12.0, 12.0, true, OPS_CURSOR_CUT_RIGHT),
        // CapCut 10.0 REA (`MainTimeLineSegment.qml:1076-1079`): `multi_cutLeft.svg` / `multi_cutRight.svg`
        // (`QSize(40, 40)`, vertical trim bar centered at `(14, 12)`).
        (cursor_multi_cut_left, 42.0, 40.0, 40, 40, 14.0, 12.0, false, OPS_CURSOR_MULTI_CUT_LEFT),
        (cursor_multi_cut_right, 42.0, 40.0, 40, 40, 14.0, 12.0, false, OPS_CURSOR_MULTI_CUT_RIGHT),
        // CapCut 9.9 REA `MainTimeLineCursorViewModel::setHoverCursor` (`0x1829c8d61`):
        // `QIcon(":/TimeLine/resources/Cursor/movable_cursor.svg").pixmap(QSize(21, 21))`,
        // rasterized via Qt SVG Tiny 1.2 (`QSvgRenderer` ignores `<filter>`, so zero drop shadow).
        (cursor_movable_horizontal, 25.0, 25.0, 21, 21, 12.0, 12.0, false, OPS_CURSOR_MOVABLE_HORIZONTAL),
        // CapCut 10.0 / Windows OLE `DROPEFFECT_NONE` (`media_1797901335517_42446ebf.png`):
        // crisp `14×14` circular red forbidden `⊘` icon on white disk, hotspot centered.
        (cursor_drag_forbidden, 16.0, 16.0, 16, 16, 8.0, 8.0, false, OPS_CURSOR_DRAG_FORBIDDEN),
        // CapCut 10.0 REA (`VECreator.dll` `0x182a080f8..0x182a082f1`):
        // - Split (`Cutting`): `cut.svg`, `QSize(21, 21)`, hotspot `(0, 8)`.
        // - Select leftward (`ForwardSelect`): `forwardSelectPointer.svg`, `QSize(24, 24)`, hotspot `(4, 8)`.
        // - Select rightward (`BackwardSelect`): `backwardSelectPointer.svg`, `QSize(24, 24)`, hotspot `(19, 8)`.
        (cursor_split_cut, 21.0, 21.0, 21, 21, 0.0, 8.0, false, OPS_CURSOR_SPLIT_CUT),
        (cursor_select_leftward, 24.0, 24.0, 24, 24, 4.0, 8.0, false, OPS_CURSOR_SELECT_LEFTWARD),
        (cursor_select_rightward, 24.0, 24.0, 24, 24, 19.0, 8.0, false, OPS_CURSOR_SELECT_RIGHTWARD),
    ],
}

/// Builds the exact CapCut 10.0 `horizontalStripes.png` (`MainTimeLineTrack.qml` L71) repeating
/// `12×12` 2x diagonal `\` stripe tile (`sourceSize: 144×144` over `288×288` -> `6.0` logical px
/// period; `rgba(255,255,255,0x4C)` core, `rgba(255,255,255,0x1D)` AA edges, transparent gap).
pub fn build_track_lock_stripes_image() -> ColorImage {
    const PERIOD: usize = 12;
    let core = rgba(0xFF, 0xFF, 0xFF, 0x4C);
    let edge = rgba(0xFF, 0xFF, 0xFF, 0x1D);
    let mut pixels = Vec::with_capacity(PERIOD * PERIOD);
    for y in 0..PERIOD {
        for x in 0..PERIOD {
            let d = (x as isize - y as isize).rem_euclid(PERIOD as isize);
            let col = match d {
                0 | 1 | 2 | 10 | 11 => core,
                3 | 9 => edge,
                _ => Color32::TRANSPARENT,
            };
            pixels.push(col);
        }
    }
    ColorImage::new([PERIOD, PERIOD], pixels)
}

/// Builds CapCut 10.0's `qrc:/GeneralBiz/customise_popup/resource/warning_icon.png` (`128×128` 2x
/// for `64×64` `LVModalDialog` `titleIcon`): white-rimmed golden-yellow warning triangle with
/// crisp white `!` and overlapping bottom-right white rounded-square AlurStudio app badge.
pub fn build_warning_popup_icon_image() -> ColorImage {
    const N: usize = 128;

    fn dist_seg(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
        let vx = bx - ax;
        let vy = by - ay;
        let wx = px - ax;
        let wy = py - ay;
        let len2 = (vx * vx + vy * vy).max(1e-6);
        let t = ((wx * vx + wy * vy) / len2).clamp(0.0, 1.0);
        let dx = px - (ax + t * vx);
        let dy = py - (ay + t * vy);
        (dx * dx + dy * dy).sqrt()
    }

    fn sd_triangle(px: f32, py: f32, v0: (f32, f32), v1: (f32, f32), v2: (f32, f32)) -> f32 {
        let d0 = dist_seg(px, py, v0.0, v0.1, v1.0, v1.1);
        let d1 = dist_seg(px, py, v1.0, v1.1, v2.0, v2.1);
        let d2 = dist_seg(px, py, v2.0, v2.1, v0.0, v0.1);
        let d = d0.min(d1).min(d2);
        let cross = |a: (f32, f32), b: (f32, f32)| (b.0 - a.0) * (py - a.1) - (b.1 - a.1) * (px - a.0);
        let c0 = cross(v0, v1);
        let c1 = cross(v1, v2);
        let c2 = cross(v2, v0);
        let inside = (c0 >= 0.0 && c1 >= 0.0 && c2 >= 0.0) || (c0 <= 0.0 && c1 <= 0.0 && c2 <= 0.0);
        if inside { -d } else { d }
    }

    fn sd_round_rect(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, r: f32) -> f32 {
        let qx = (px - cx).abs() - (hx - r);
        let qy = (py - cy).abs() - (hy - r);
        let out = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
        let ins = qx.max(qy).min(0.0);
        out + ins - r
    }

    fn sd_tapered_capsule(px: f32, py: f32, cx: f32, y0: f32, y1: f32, r0: f32, r1: f32) -> f32 {
        let t = ((py - y0) / (y1 - y0)).clamp(0.0, 1.0);
        let r = r0 + (r1 - r0) * t;
        let cy = y0 + (y1 - y0) * t;
        ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r
    }

    fn blend_over(dst: [f32; 4], src: [f32; 4]) -> [f32; 4] {
        let sa = src[3].clamp(0.0, 1.0);
        if sa <= 1e-5 {
            return dst;
        }
        let da = dst[3];
        let out_a = sa + da * (1.0 - sa);
        if out_a <= 1e-5 {
            return [0.0; 4];
        }
        [
            (src[0] * sa + dst[0] * da * (1.0 - sa)) / out_a,
            (src[1] * sa + dst[1] * da * (1.0 - sa)) / out_a,
            (src[2] * sa + dst[2] * da * (1.0 - sa)) / out_a,
            out_a,
        ]
    }

    fn smooth_cov(sd: f32) -> f32 {
        (0.5 - sd / 1.4).clamp(0.0, 1.0)
    }

    // Decode embedded AlurStudio brand mark (white alpha silhouette) to stamp in pure black inside the badge.
    let brand_icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/brand-mark.png")).ok();
    let sample_brand_alpha = |u: f32, v: f32| -> f32 {
        let Some(ref b) = brand_icon else {
            return 0.0;
        };
        if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
            return 0.0;
        }
        let bw = b.width as usize;
        let bh = b.height as usize;
        if bw == 0 || bh == 0 {
            return 0.0;
        }
        let fx = u * (bw - 1) as f32;
        let fy = v * (bh - 1) as f32;
        let x0 = (fx.floor() as usize).min(bw - 1);
        let y0 = (fy.floor() as usize).min(bh - 1);
        let x1 = (x0 + 1).min(bw - 1);
        let y1 = (y0 + 1).min(bh - 1);
        let tx = fx - x0 as f32;
        let ty = fy - y0 as f32;
        let at = |x: usize, y: usize| b.rgba[(y * bw + x) * 4 + 3] as f32 / 255.0;
        let a0 = at(x0, y0) * (1.0 - tx) + at(x1, y0) * tx;
        let a1 = at(x0, y1) * (1.0 - tx) + at(x1, y1) * tx;
        a0 * (1.0 - ty) + a1 * ty
    };

    // Inner core vertices of the warning triangle (expanded by corner rounding radius `13.5px`).
    let v0 = (64.0_f32, 24.0_f32);
    let v1 = (20.0_f32, 99.5_f32);
    let v2 = (108.0_f32, 99.5_f32);

    let mut pixels = Vec::with_capacity(N * N);
    for yi in 0..N {
        let py = yi as f32 + 0.5;
        for xi in 0..N {
            let px = xi as f32 + 0.5;
            let mut acc = [0.0_f32; 4];

            // 1. Soft drop shadow beneath outer white triangle rim.
            let sd_tri_sh = sd_triangle(px, py - 2.6, v0, v1, v2) - 14.5;
            if sd_tri_sh < 5.0 {
                let sh = ((5.0 - sd_tri_sh) / 7.5).clamp(0.0, 1.0).powi(2) * 0.28;
                acc = blend_over(acc, [0.0, 0.0, 0.0, sh]);
            }

            // 2. White rounded outer rim (`#F2F2F2`, `r=14.0`).
            let sd_outer = sd_triangle(px, py, v0, v1, v2) - 14.0;
            let cov_outer = smooth_cov(sd_outer);
            if cov_outer > 0.0 {
                let rim_t = ((py - 10.0) / 106.0).clamp(0.0, 1.0);
                let rim_v = 0.98 - rim_t * 0.06;
                acc = blend_over(acc, [rim_v, rim_v, rim_v, cov_outer]);
            }

            // 3. Golden-yellow glossy triangle interior (`#FBE13C` -> `#EEB20E`, `4.2px` inset).
            let sd_inner = sd_triangle(px, py, v0, v1, v2) - 9.8;
            let cov_inner = smooth_cov(sd_inner);
            if cov_inner > 0.0 {
                let gt = ((py - 14.0) / 96.0).clamp(0.0, 1.0);
                let r = (251.0 + (238.0 - 251.0) * gt) / 255.0;
                let g = (225.0 + (178.0 - 225.0) * gt) / 255.0;
                let b = (60.0 + (14.0 - 60.0) * gt) / 255.0;
                acc = blend_over(acc, [r, g, b, cov_inner]);
            }

            // 4. White exclamation mark (`!` stem + dot) with soft recessed drop shadow.
            let sd_stem_sh = sd_tapered_capsule(px, py - 1.8, 64.0, 42.0, 77.5, 6.2, 3.3);
            let sd_dot_sh = ((px - 64.0).powi(2) + (py - 96.8).powi(2)).sqrt() - 6.3;
            let sd_bang_sh = sd_stem_sh.min(sd_dot_sh);
            if sd_bang_sh < 3.5 {
                let sh = ((3.5 - sd_bang_sh) / 5.0).clamp(0.0, 1.0).powi(2) * 0.24;
                acc = blend_over(acc, [0.45, 0.30, 0.0, sh]);
            }
            let sd_stem = sd_tapered_capsule(px, py, 64.0, 42.0, 77.5, 6.2, 3.3);
            let sd_dot = ((px - 64.0).powi(2) + (py - 95.0).powi(2)).sqrt() - 6.3;
            let cov_bang = smooth_cov(sd_stem.min(sd_dot));
            if cov_bang > 0.0 {
                acc = blend_over(acc, [0.97, 0.97, 0.98, cov_bang]);
            }

            // 5. Overlapping bottom-right white rounded-square app icon badge (`61×61`, `r=15`).
            let badge_cx = 95.0_f32;
            let badge_cy = 95.0_f32;
            let sd_badge_sh = sd_round_rect(px, py - 1.8, badge_cx, badge_cy, 30.5, 30.5, 15.0);
            if sd_badge_sh < 4.5 {
                let sh = ((4.5 - sd_badge_sh) / 6.5).clamp(0.0, 1.0).powi(2) * 0.24;
                acc = blend_over(acc, [0.0, 0.0, 0.0, sh]);
            }
            let sd_badge = sd_round_rect(px, py, badge_cx, badge_cy, 30.5, 30.5, 15.0);
            let cov_badge = smooth_cov(sd_badge);
            if cov_badge > 0.0 {
                acc = blend_over(acc, [1.0, 1.0, 1.0, cov_badge]);
                // Stamp AlurStudio mark in crisp pure black centered inside the badge (`38×38`).
                let mark_half = 19.0_f32;
                let u = (px - (badge_cx - mark_half)) / (mark_half * 2.0);
                let v = (py - (badge_cy - mark_half)) / (mark_half * 2.0);
                let ba = sample_brand_alpha(u, v) * cov_badge;
                if ba > 0.01 {
                    acc = blend_over(acc, [0.03, 0.03, 0.04, ba]);
                }
            }

            pixels.push(rgba(
                (acc[0].clamp(0.0, 1.0) * 255.0).round() as u8,
                (acc[1].clamp(0.0, 1.0) * 255.0).round() as u8,
                (acc[2].clamp(0.0, 1.0) * 255.0).round() as u8,
                (acc[3].clamp(0.0, 1.0) * 255.0).round() as u8,
            ));
        }
    }
    ColorImage::new([N, N], pixels)
}

/// Rasterizes a vector cursor SVG into a straight-RGBA OS `CustomCursorImage`,
/// optionally applying CapCut's `filter0_d` (`dx=-0.1, dy=1, stdDeviation=1, alpha=0.42`) drop shadow.
#[allow(clippy::too_many_arguments)]
fn build_custom_cursor(
    vb_w: f32,
    vb_h: f32,
    lw: usize,
    lh: usize,
    hot_x_logical: f32,
    hot_y_logical: f32,
    ppp: f32,
    drop_shadow: bool,
    ops: &[DrawOp],
) -> egui::CustomCursorImage {
    let px_w = phys(lw, ppp).min(64);
    let px_h = phys(lh, ppp).min(64);
    let img = rasterize_linear_rect(vb_w, vb_h, px_w, px_h, ops);
    let mut rgba = Vec::with_capacity(px_w * px_h * 4);

    if !drop_shadow {
        for fg in img.pixels() {
            let fg_a = fg.a() as f32 / 255.0;
            if fg_a <= 1e-4 {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                let r = ((fg.r() as f32 / fg_a).round()).clamp(0.0, 255.0) as u8;
                let g = ((fg.g() as f32 / fg_a).round()).clamp(0.0, 255.0) as u8;
                let b = ((fg.b() as f32 / fg_a).round()).clamp(0.0, 255.0) as u8;
                rgba.extend_from_slice(&[r, g, b, fg.a()]);
            }
        }
    } else {
        let scale = (px_w as f32 / vb_w).max(0.5);

        // Separable Gaussian blur of SourceAlpha matching `filter0_d` (`stdDeviation=1`, `alpha=0.42`).
        let alpha_buf: Vec<f32> = img.pixels().iter().map(|p| p.a() as f32 / 255.0).collect();
        let sigma = (1.0 * scale).max(0.5);
        let radius = (sigma * 3.0).ceil() as isize;
        let mut kernel = Vec::with_capacity((radius * 2 + 1) as usize);
        let mut k_sum = 0.0_f32;
        for k in -radius..=radius {
            let w = (-(k * k) as f32 / (2.0 * sigma * sigma)).exp();
            kernel.push(w);
            k_sum += w;
        }
        for w in &mut kernel {
            *w /= k_sum;
        }

        let mut horiz = vec![0.0_f32; px_w * px_h];
        for y in 0..px_h {
            for x in 0..px_w {
                let mut acc = 0.0_f32;
                for (ki, &kw) in kernel.iter().enumerate() {
                    let sx = x as isize + (ki as isize - radius);
                    if sx >= 0 && sx < px_w as isize {
                        acc += alpha_buf[y * px_w + sx as usize] * kw;
                    }
                }
                horiz[y * px_w + x] = acc;
            }
        }

        let mut blurred = vec![0.0_f32; px_w * px_h];
        for y in 0..px_h {
            for x in 0..px_w {
                let mut acc = 0.0_f32;
                for (ki, &kw) in kernel.iter().enumerate() {
                    let sy = y as isize + (ki as isize - radius);
                    if sy >= 0 && sy < px_h as isize {
                        acc += horiz[sy as usize * px_w + x] * kw;
                    }
                }
                blurred[y * px_w + x] = acc;
            }
        }

        let sample_blurred = |sx: f32, sy: f32| -> f32 {
            let x0 = sx.floor() as isize;
            let y0 = sy.floor() as isize;
            let fx = sx - x0 as f32;
            let fy = sy - y0 as f32;
            let at = |ix: isize, iy: isize| -> f32 {
                if ix >= 0 && ix < px_w as isize && iy >= 0 && iy < px_h as isize {
                    blurred[iy as usize * px_w + ix as usize]
                } else {
                    0.0
                }
            };
            let a00 = at(x0, y0);
            let a10 = at(x0 + 1, y0);
            let a01 = at(x0, y0 + 1);
            let a11 = at(x0 + 1, y0 + 1);
            (a00 * (1.0 - fx) + a10 * fx) * (1.0 - fy) + (a01 * (1.0 - fx) + a11 * fx) * fy
        };

        let dx = -0.1 * scale;
        let dy = 1.0 * scale;
        for y in 0..px_h {
            for x in 0..px_w {
                let fg = img.pixels()[y * px_w + x];
                let fg_a = fg.a() as f32 / 255.0;
                let shad_a = (sample_blurred(x as f32 - dx, y as f32 - dy) * 0.42).clamp(0.0, 1.0);
                let out_a = (fg_a + shad_a * (1.0 - fg_a)).clamp(0.0, 1.0);
                if out_a <= 1e-4 {
                    rgba.extend_from_slice(&[0, 0, 0, 0]);
                } else {
                    // `shadow` is pure black `(0, 0, 0)`, so premultiplied RGB equals `fg` RGB.
                    let r = ((fg.r() as f32 / out_a).round()).clamp(0.0, 255.0) as u8;
                    let g = ((fg.g() as f32 / out_a).round()).clamp(0.0, 255.0) as u8;
                    let b = ((fg.b() as f32 / out_a).round()).clamp(0.0, 255.0) as u8;
                    let a = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
                    rgba.extend_from_slice(&[r, g, b, a]);
                }
            }
        }
    }

    let hot_x = ((hot_x_logical * (px_w as f32 / vb_w)).round() as u16)
        .min(px_w.saturating_sub(1) as u16);
    let hot_y = ((hot_y_logical * (px_h as f32 / vb_h)).round() as u16)
        .min(px_h.saturating_sub(1) as u16);

    egui::CustomCursorImage {
        rgba: Arc::from(rgba),
        size: [px_w as u16, px_h as u16],
        hotspot: [hot_x, hot_y],
    }
}

/// Stamps the crisp Qt/Windows `DragCopyCursor` `[+]` square badge into an RGBA cursor buffer
/// at `(bx, by)` with exact 1px-scaled black outer frame, white interior, and centered black `+`.
fn stamp_drag_copy_plus_badge(rgba: &mut [u8], w: usize, h: usize, arrow_max_x: usize, arrow_max_y: usize) {
    let unit = (h as f32 / 32.0).max(1.0);
    let border = unit.round().max(1.0) as usize;
    let pad = border;
    let arm = (2.0 * unit).round().max(2.0) as usize;
    let thick = border;
    let box_sz = 2 * border + 2 * pad + 2 * arm + thick; // 9 at 32×32, 18 at 64×64
    if box_sz > w || box_sz > h {
        return;
    }
    let gap = border; // 1px transparent row between arrow bottom (y=18) and badge top (y=20)
    let bx = arrow_max_x.min(w - box_sz);
    let by = (arrow_max_y + 1 + gap).min(h - box_sz);
    let plus_min = border + pad;
    let plus_max = box_sz - border - pad;
    let bar_min = plus_min + arm;
    let bar_max = bar_min + thick;

    for ly in 0..box_sz {
        for lx in 0..box_sz {
            let is_border = lx < border || lx >= box_sz - border || ly < border || ly >= box_sz - border;
            let in_h_bar = lx >= plus_min && lx < plus_max && ly >= bar_min && ly < bar_max;
            let in_v_bar = ly >= plus_min && ly < plus_max && lx >= bar_min && lx < bar_max;
            let px = if is_border || in_h_bar || in_v_bar {
                [0x00, 0x00, 0x00, 0xFF]
            } else {
                [0xFF, 0xFF, 0xFF, 0xFF]
            };
            let off = ((by + ly) * w + (bx + lx)) * 4;
            rgba[off..off + 4].copy_from_slice(&px);
        }
    }
}

/// Builds the exact CapCut `10.1` / Qt `Qt.SplitHCursor` (`←||→` `23×19` double-vertical-bar
/// horizontal scrub cursor verified 1:1 from `TimeMarkEditDialog.qml:209` & `v2_18_time_edit.png`).
fn build_split_h_cursor(ppp: f32) -> egui::CustomCursorImage {
    const ROWS: [&str; 19] = [
        "         .....         ",
        "         .#.#.         ",
        "         .#.#.         ",
        "         .#.#.         ",
        "         .#.#.         ",
        "    ..   .#.#.   ..    ",
        "   .#.   .#.#.   .#.   ",
        "  .##.   .#.#.   .##.  ",
        " .###.....#.#.....###. ",
        ".##########.##########.",
        " .###.....#.#.....###. ",
        "  .##.   .#.#.   .##.  ",
        "   .#.   .#.#.   .#.   ",
        "    ..   .#.#.   ..    ",
        "         .#.#.         ",
        "         .#.#.         ",
        "         .#.#.         ",
        "         .#.#.         ",
        "         .....         ",
    ];
    let scale = ppp.round().clamp(1.0, 3.0) as usize;
    let base_w = 23usize;
    let base_h = ROWS.len();
    let w = base_w * scale;
    let h = base_h * scale;
    let mut rgba = vec![0u8; w * h * 4];
    for (by, row) in ROWS.iter().enumerate() {
        for (bx, ch) in row.bytes().enumerate() {
            let px = match ch {
                b'#' => [0xFF, 0xFF, 0xFF, 0xFF],
                b'.' => [0x00, 0x00, 0x00, 0xFF],
                _ => continue,
            };
            for dy in 0..scale {
                for dx in 0..scale {
                    let off = ((by * scale + dy) * w + (bx * scale + dx)) * 4;
                    rgba[off..off + 4].copy_from_slice(&px);
                }
            }
        }
    }
    egui::CustomCursorImage {
        rgba: rgba.into(),
        size: [w as u16, h as u16],
        hotspot: [(11 * scale) as u16, (9 * scale) as u16],
    }
}

/// Builds the CapCut 9.9 / Qt `DragCopyCursor`: native Windows `IDC_ARROW` with the exact
/// `9×9` `[+]` copy badge directly beneath the arrow stem (falls back to pure-Rust vector).
fn build_drag_copy_cursor(ppp: f32) -> egui::CustomCursorImage {
    #[cfg(target_os = "windows")]
    if let Some(native) = build_windows_drag_copy_cursor() {
        return native;
    }
    build_custom_cursor(32.0, 32.0, 32, 32, 0.0, 0.0, ppp, false, OPS_CURSOR_DRAG_COPY)
}

#[cfg(target_os = "windows")]
fn build_windows_drag_copy_cursor() -> Option<egui::CustomCursorImage> {
    use std::ffi::c_void;

    #[repr(C)]
    struct IconInfo {
        f_icon: i32,
        x_hotspot: u32,
        y_hotspot: u32,
        hbm_mask: isize,
        hbm_color: isize,
    }

    #[repr(C)]
    struct Bitmap {
        bm_type: i32,
        bm_width: i32,
        bm_height: i32,
        bm_width_bytes: i32,
        bm_planes: u16,
        bm_bits_pixel: u16,
        bm_bits: *mut c_void,
    }

    #[repr(C)]
    struct BitmapInfoHeader {
        bi_size: u32,
        bi_width: i32,
        bi_height: i32,
        bi_planes: u16,
        bi_bit_count: u16,
        bi_compression: u32,
        bi_size_image: u32,
        bi_x_pels_per_meter: i32,
        bi_y_pels_per_meter: i32,
        bi_clr_used: u32,
        bi_clr_important: u32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn LoadImageW(
            hinst: isize,
            name: *const u16,
            img_type: u32,
            cx: i32,
            cy: i32,
            fu_load: u32,
        ) -> isize;
        fn GetIconInfo(hicon: isize, piconinfo: *mut IconInfo) -> i32;
        fn GetDC(hwnd: isize) -> isize;
        fn ReleaseDC(hwnd: isize, hdc: isize) -> i32;
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn GetObjectW(h: isize, c: i32, pv: *mut c_void) -> i32;
        fn GetDIBits(
            hdc: isize,
            hbm: isize,
            start: u32,
            c_lines: u32,
            lpv_bits: *mut c_void,
            lpbmi: *mut c_void,
            usage: u32,
        ) -> i32;
        fn DeleteObject(ho: isize) -> i32;
    }

    const IDC_ARROW: usize = 32512;
    const IMAGE_CURSOR: u32 = 2;
    const LR_SHARED: u32 = 0x8000;

    unsafe {
        let hcur = LoadImageW(0, IDC_ARROW as *const u16, IMAGE_CURSOR, 0, 0, LR_SHARED);
        if hcur == 0 {
            return None;
        }
        let mut ii = IconInfo {
            f_icon: 0,
            x_hotspot: 0,
            y_hotspot: 0,
            hbm_mask: 0,
            hbm_color: 0,
        };
        if GetIconInfo(hcur, &mut ii) == 0 {
            return None;
        }
        let mut result = None;
        if ii.hbm_color != 0 {
            let mut bm = std::mem::zeroed::<Bitmap>();
            if GetObjectW(
                ii.hbm_color,
                std::mem::size_of::<Bitmap>() as i32,
                (&mut bm as *mut Bitmap).cast(),
            ) > 0
                && bm.bm_width >= 16
                && bm.bm_height >= 16
                && bm.bm_width <= 64
                && bm.bm_height <= 64
            {
                let w = bm.bm_width as usize;
                let h = bm.bm_height as usize;
                let mut bmi = BitmapInfoHeader {
                    bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
                    bi_width: bm.bm_width,
                    bi_height: -bm.bm_height,
                    bi_planes: 1,
                    bi_bit_count: 32,
                    bi_compression: 0,
                    bi_size_image: 0,
                    bi_x_pels_per_meter: 0,
                    bi_y_pels_per_meter: 0,
                    bi_clr_used: 0,
                    bi_clr_important: 0,
                };
                let mut rgba = vec![0u8; w * h * 4];
                let hdc = GetDC(0);
                if hdc != 0 {
                    let lines = GetDIBits(
                        hdc,
                        ii.hbm_color,
                        0,
                        h as u32,
                        rgba.as_mut_ptr().cast(),
                        (&mut bmi as *mut BitmapInfoHeader).cast(),
                        0,
                    );
                    ReleaseDC(0, hdc);
                    if lines > 0 {
                        let mut max_x = 0usize;
                        let mut max_y = 0usize;
                        for y in 0..h {
                            for x in 0..w {
                                let o = (y * w + x) * 4;
                                rgba.swap(o, o + 2); // BGRA -> RGBA
                                if rgba[o + 3] >= 40 {
                                    max_x = max_x.max(x);
                                    max_y = max_y.max(y);
                                }
                            }
                        }
                        if max_x > 0 && max_y > 0 {
                            stamp_drag_copy_plus_badge(&mut rgba, w, h, max_x, max_y);
                            let hx = (ii.x_hotspot as usize).min(w - 1) as u16;
                            let hy = (ii.y_hotspot as usize).min(h - 1) as u16;
                            result = Some(egui::CustomCursorImage {
                                rgba: Arc::from(rgba),
                                size: [w as u16, h as u16],
                                hotspot: [hx, hy],
                            });
                        }
                    }
                }
            }
        }
        if ii.hbm_color != 0 {
            DeleteObject(ii.hbm_color);
        }
        if ii.hbm_mask != 0 {
            DeleteObject(ii.hbm_mask);
        }
        result
    }
}

// CapCut 9.9 REA SVG: `icoRoll-down.svg` (viewBox `0 0 12 8`)
const OPS_MENU_ARROW_DOWN: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M5.8 6C5.6 6 5.5 5.9 5.3 5.8L2.5 3.6C2.1 3.3 2.1 2.7 2.4 2.4C2.7 2 3.2 1.9 3.6 2.2L5.8 4L8 2.2C8.4 1.9 9 2 9.3 2.4C9.6 2.8 9.5 3.3 9.2 3.6L6.4 5.8C6.2 5.9 6 6 5.8 6Z", color: Color32::from_rgb(0x97, 0x97, 0x97) },
];

// CapCut 9.9 REA SVG: `icoRoll-up.svg` (viewBox `0 0 12 8`)
const OPS_MENU_ARROW_UP: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M8.8 6C8.6 6 8.4 5.9 8.2 5.8L6 4L3.8 5.8C3.4 6.1 2.8 6 2.5 5.6C2.2 5.3 2.3 4.7 2.7 4.4L5.5 2.2C5.8 2 6.2 2 6.5 2.2L9.3 4.4C9.7 4.7 9.7 5.2 9.4 5.6C9.3 5.9 9 6 8.8 6Z", color: Color32::from_rgb(0x97, 0x97, 0x97) },
];

// CapCut 9.9 REA SVG: `/FusionUI/res/controls/arrow-right_1.svg` (viewBox `0 0 8 12`, submenu chevron)
const OPS_MENU_SUB_ARROW: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M1.95 9.465C1.598 9.113 1.598 8.543 1.95 8.192L4.14 6L1.95 3.808C1.598 3.457 1.598 2.887 1.95 2.535C2.302 2.184 2.871 2.184 3.223 2.535L6.052 5.364C6.403 5.716 6.403 6.285 6.052 6.637L3.222 9.465C2.871 9.816 2.301 9.816 1.95 9.465Z", color: Color32::from_rgb(0xCC, 0xCC, 0xCC) },
];

// CapCut 9.9 REA SVG: `layout_entry_btn.svg` (viewBox `0 0 20 20` rendered at `22×22` -> exact `18×14` visible)
const OPS_LAYOUT_BTN: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M3.25 11.65L3.25 14.75L12.35 14.75L12.35 11.65L3.25 11.65ZM2 11.65L2 10.35L2 5C2 4.448 2.448 4 3 4L17 4C17.552 4 18 4.448 18 5L18 10.35L18 11.65L18 15C18 15.552 17.552 16 17 16L13.65 16L12.35 16L3 16C2.448 16 2 15.552 2 15L2 11.65ZM16.75 10.35L16.75 5.25L3.25 5.25L3.25 10.35L16.75 10.35ZM16.75 11.65L16.75 14.75L13.65 14.75L13.65 11.65L16.75 11.65Z", color: Color32::from_rgb(0x94, 0x94, 0x94) },
];

// CapCut 9.9 REA SVG: `layout_entry_btn.svg` active `#E0E0E0` state when Layout menu is expanded
const OPS_LAYOUT_BTN_ACTIVE: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M3.25 11.65L3.25 14.75L12.35 14.75L12.35 11.65L3.25 11.65ZM2 11.65L2 10.35L2 5C2 4.448 2.448 4 3 4L17 4C17.552 4 18 4.448 18 5L18 10.35L18 11.65L18 15C18 15.552 17.552 16 17 16L13.65 16L12.35 16L3 16C2.448 16 2 15.552 2 15L2 11.65ZM16.75 10.35L16.75 5.25L3.25 5.25L3.25 10.35L16.75 10.35ZM16.75 11.65L16.75 14.75L13.65 14.75L13.65 11.65L16.75 11.65Z", color: Color32::from_rgb(0xE0, 0xE0, 0xE0) },
];

// CapCut 9.9 REA SVG: `/HomeScene/resources/arrow_down.svg` (viewBox `0 0 14 8`, `sourceSize: 12×7`, `#979797`, stroke `1.75`)
const OPS_LAYOUT_ARROW_DOWN: &[DrawOp] = &[
    DrawOp::Stroke { path: "M4.066 2.35L6.839 4.538L9.612 2.35", width: 1.750, color: Color32::from_rgb(0x97, 0x97, 0x97) },
];

// CapCut 9.9 REA SVG: `/HomeScene/resources/arrow_up.svg` (viewBox `0 0 14 8`, `sourceSize: 12×7`, `#979797` matching CapCut open Layout menu)
const OPS_LAYOUT_ARROW_UP: &[DrawOp] = &[
    DrawOp::Stroke { path: "M4.066 4.85L6.839 2.662L9.612 4.85", width: 1.750, color: Color32::from_rgb(0x97, 0x97, 0x97) },
];

// CapCut 9.9 REA SVG: `checkedMenuItem.svg` from `FusionUI.dll` (viewBox `0 0 28 28`, `#00C1CD`)
const OPS_MENU_CHECK_CYAN: &[DrawOp] = &[
    DrawOp::Stroke { path: "M17.712 11.652L12.939 16.425L10.288 13.773", width: 1.500, color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 10.0 REA SVG: `GeneralBizUI/resources/controls/combobox/hook.svg` from `VECreator.dll`
// (`PopupItem.qml:54-59`: viewBox `0 0 12 12`, `sourceSize: 24×24`, `#00C1CD`).
const OPS_COMBOBOX_HOOK_CYAN: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M5.1 9.1L2 6L3.1 5L5.1 7L9.2 2.9L10.3 4Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 9.9 REA SVG: `btn_help.svg` (viewBox `0 0 20 20` rendered at `22×22` -> exact `18×14` visible)
const OPS_SHORTCUT_KEYBOARD: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M3.25 14.75L3.25 5.25L16.75 5.25L16.75 14.75L3.25 14.75ZM2 5C2 4.448 2.448 4 3 4L17 4C17.552 4 18 4.448 18 5L18 15C18 15.552 17.552 16 17 16L3 16C2.448 16 2 15.552 2 15L2 5ZM15 8.019L15 9.319L10.5 9.319L10.5 8.019L15 8.019ZM7.5 8.019L9 8.019L9 9.319L7.5 9.319L7.5 8.019ZM5 8.019L6.25 8.019L6.25 9.319L5 9.319L5 8.019ZM5 11.669L15 11.669L15 12.969L5 12.969L5 11.669Z", color: Color32::from_rgb(0x94, 0x94, 0x94) },
];

// CapCut 9.9 REA SVG: `svip_text_subscribed_tag.svg` (viewBox `0 0 34 14` — exact Pro diamond + checkmark + geometric "Pro" glyph lockup)
const OPS_PRO_DIAMOND: &[DrawOp] = &[
    DrawOp::FillMultiLinearGradient { path: "M10.578 2.625C10.7 2.625 10.812 2.688 10.876 2.791L12.541 5.478C12.627 5.617 12.606 5.796 12.49 5.911L12.47 5.931C12.441 5.96 12.406 5.983 12.369 6.003C12.353 6.012 12.336 6.021 12.32 6.03C11.048 6.788 10.017 7.672 9.3 8.371C9.178 8.491 8.987 8.508 8.847 8.409L8.346 8.054C7.873 7.719 7.228 7.774 6.818 8.183C6.375 8.626 6.35 9.336 6.762 9.809C6.914 9.983 7.138 10.242 7.388 10.537C7.506 10.675 7.496 10.881 7.368 11.009L7.247 11.129C7.11 11.265 6.889 11.265 6.753 11.129L1.509 5.911C1.394 5.796 1.373 5.617 1.459 5.478L3.124 2.791C3.188 2.688 3.3 2.625 3.421 2.625L10.578 2.625ZM8.54 9.264C8.718 9.389 8.739 9.644 8.585 9.797L8.346 10.036C8.277 10.104 8.164 10.099 8.101 10.025C7.966 9.865 7.838 9.715 7.723 9.582C7.629 9.472 7.543 9.373 7.471 9.29L7.422 9.234C7.312 9.108 7.319 8.92 7.436 8.802C7.545 8.694 7.715 8.68 7.84 8.768L8.54 9.264Z", x0: 10.934, y0: 2.502, x1: 6.507, y1: 14.305, stops: &[(0.0000, [0xA8, 0x75, 0xFF, 0xFF]), (1.0000, [0x6D, 0x8C, 0xFF, 0xFF])] },
    DrawOp::FillNonZero { path: "M7.551 5.192C8.52 5.192 9.494 6.184 9.494 7.107C9.494 6.189 10.47 5.192 11.419 5.192C10.47 5.192 9.494 4.218 9.494 3.257C9.494 4.218 8.53 5.192 7.551 5.192Z", color: Color32::from_rgb(0xFF, 0xFF, 0xFF) },
    DrawOp::FillNonZero { path: "M13.017 6.868C12.978 6.768 12.86 6.727 12.768 6.782C11.049 7.806 9.787 9.082 9.205 9.734L7.84 8.768C7.716 8.679 7.545 8.694 7.437 8.802C7.319 8.919 7.312 9.108 7.422 9.233C7.758 9.619 8.465 10.438 9.015 11.141C9.163 11.33 9.455 11.325 9.594 11.128C10.432 9.939 11.362 8.779 13.002 7.113C13.05 7.064 13.066 6.99 13.04 6.925L13.017 6.868Z", color: Color32::from_rgb(0xFF, 0xFF, 0xFF) },
    DrawOp::FillNonZero { path: "M25.768 4.8C26.094 4.614 26.465 4.521 26.882 4.521L26.882 6.266C26.882 6.266 24.978 6.111 24.978 7.714L24.978 10.895L23.41 10.895L23.41 4.522L24.978 4.522L24.978 5.571C25.18 5.244 25.443 4.987 25.768 4.801L25.768 4.8Z", color: Color32::from_rgb(0xFA, 0xFB, 0xFF) },
    DrawOp::FillNonZero { path: "M29.078 10.592C28.599 10.319 28.225 9.934 27.952 9.435C27.679 8.937 27.543 8.361 27.543 7.708C27.543 7.056 27.683 6.481 27.963 5.982C28.243 5.483 28.626 5.097 29.11 4.825C29.596 4.552 30.137 4.417 30.734 4.417C31.331 4.417 31.872 4.553 32.358 4.825C32.844 5.097 33.225 5.482 33.505 5.982C33.785 6.481 33.925 7.056 33.925 7.708C33.925 8.361 33.781 8.936 33.494 9.435C33.206 9.934 32.818 10.319 32.33 10.592C31.841 10.865 31.293 11 30.689 11C30.085 11 29.554 10.864 29.077 10.592L29.078 10.592ZM31.491 9.383C31.741 9.242 31.941 9.029 32.09 8.745C32.239 8.46 32.315 8.115 32.315 7.709C32.315 7.103 32.16 6.637 31.85 6.311C31.54 5.985 31.161 5.822 30.713 5.822C30.265 5.822 29.89 5.986 29.587 6.311C29.285 6.637 29.134 7.103 29.134 7.709C29.134 8.316 29.281 8.781 29.577 9.108C29.872 9.434 30.243 9.596 30.691 9.596C30.974 9.596 31.242 9.525 31.491 9.383Z", color: Color32::from_rgb(0xFA, 0xFB, 0xFF) },
    DrawOp::FillEvenOdd { path: "M19.986 3L16 3L16 10.895L17.673 10.895L17.673 7.93L19.986 7.93C21.346 7.93 22.451 6.825 22.451 5.465C22.451 4.106 21.346 3 19.986 3ZM19.671 6.567L17.673 6.567L17.673 4.364L19.671 4.364C20.279 4.364 20.773 4.858 20.773 5.465C20.773 6.072 20.279 6.567 19.671 6.567Z", color: Color32::from_rgb(0xFA, 0xFB, 0xFF) },
];

// CapCut 9.9 REA SVG: `svip_credits_white.svg` (viewBox `0 0 8 8` — pure crisp white star, no dark outline halo)
const OPS_CREDITS_STAR: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M3.801 1.139C3.869 0.954 4.131 0.954 4.199 1.139L4.511 1.982C4.77 2.68 5.32 3.23 6.018 3.489L6.861 3.801C7.046 3.869 7.046 4.131 6.861 4.199L6.018 4.511C5.32 4.77 4.77 5.32 4.511 6.018L4.199 6.861C4.131 7.046 3.869 7.046 3.801 6.861L3.489 6.018C3.23 5.32 2.68 4.77 1.982 4.511L1.139 4.199C0.954 4.131 0.954 3.869 1.139 3.801L1.982 3.489C2.68 3.23 3.23 2.68 3.489 1.982L3.801 1.139Z", color: Color32::from_rgb(0xFF, 0xFF, 0xFF) },
];

// CapCut 9.9 REA SVG: `icon_review_button.svg` (viewBox `0 0 20 20`)
const OPS_SHARE: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M3.25 5.25L3.25 14.75L9 14.75L9 16L3 16C2.448 16 2 15.552 2 15L2 5C2 4.448 2.448 4 3 4L17 4C17.552 4 18 4.448 18 5L18 9L16.75 9L16.75 5.25L3.25 5.25ZM11.8 9.521L9.731 8.084C9.422 7.87 9 8.09 9 8.466L9 11.34C9 11.716 9.422 11.937 9.731 11.722L11.8 10.285C12.067 10.1 12.067 9.706 11.8 9.521ZM18.109 11.54C18.363 11.794 18.363 12.206 18.109 12.46L14.47 16.099C14.348 16.221 14.182 16.289 14.01 16.289C13.838 16.289 13.672 16.221 13.55 16.099L11.54 14.089C11.287 13.835 11.287 13.424 11.54 13.17C11.794 12.916 12.206 12.916 12.46 13.17L14.01 14.72L17.189 11.54C17.443 11.287 17.855 11.287 18.109 11.54Z", color: Color32::from_rgb(0xFF, 0xFF, 0xFF) },
];

// CapCut 9.9 REA SVG: `btn_export.svg` (viewBox `0 0 20 20`)
const OPS_EXPORT: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M8.128 6.128L9.35 4.905L9.35 12.684C9.35 13.043 9.641 13.334 10 13.334C10.359 13.334 10.65 13.043 10.65 12.684L10.65 4.905L11.872 6.128L12.792 5.208L10.46 2.876C10.206 2.622 9.794 2.622 9.54 2.876L7.208 5.208L8.128 6.128ZM5 7L7 7L7 8.3L5.3 8.3L5.3 15.7L14.7 15.7L14.7 8.3L13 8.3L13 7L15 7C15.552 7 16 7.448 16 8L16 16C16 16.552 15.552 17 15 17L5 17C4.448 17 4 16.552 4 16L4 8C4 7.448 4.448 7 5 7Z", color: Color32::from_rgb(0xFF, 0xFF, 0xFF) },
];

// CapCut 9.9 REA SVG: `newTabVideo.svg` (viewBox `0 0 20 20`)
const OPS_TAB_MEDIA: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M3.333 4.583L16.667 4.583C16.897 4.583 17.083 4.77 17.083 5L17.083 15C17.083 15.23 16.897 15.417 16.667 15.417L3.333 15.417C3.103 15.417 2.917 15.23 2.917 15L2.917 5C2.917 4.77 3.103 4.583 3.333 4.583ZM1.667 5C1.667 4.08 2.413 3.333 3.333 3.333L16.667 3.333C17.587 3.333 18.333 4.08 18.333 5L18.333 15C18.333 15.921 17.587 16.667 16.667 16.667L3.333 16.667C2.413 16.667 1.667 15.921 1.667 15L1.667 5ZM12.453 10.514C12.846 10.284 12.846 9.716 12.453 9.486L9.228 7.605C8.831 7.374 8.333 7.66 8.333 8.119L8.333 11.881C8.333 12.34 8.831 12.626 9.228 12.395L12.453 10.514Z", color: Color32::from_rgb(0x09, 0x0C, 0x14) },
    DrawOp::FillEvenOdd { path: "M3.333 4.583L16.667 4.583C16.897 4.583 17.083 4.77 17.083 5L17.083 15C17.083 15.23 16.897 15.417 16.667 15.417L3.333 15.417C3.103 15.417 2.917 15.23 2.917 15L2.917 5C2.917 4.77 3.103 4.583 3.333 4.583ZM1.667 5C1.667 4.08 2.413 3.333 3.333 3.333L16.667 3.333C17.587 3.333 18.333 4.08 18.333 5L18.333 15C18.333 15.921 17.587 16.667 16.667 16.667L3.333 16.667C2.413 16.667 1.667 15.921 1.667 15L1.667 5ZM12.453 10.514C12.846 10.284 12.846 9.716 12.453 9.486L9.228 7.605C8.831 7.374 8.333 7.66 8.333 8.119L8.333 11.881C8.333 12.34 8.831 12.626 9.228 12.395L12.453 10.514Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 9.9 REA SVG: `newTabVideo-selected.svg` (viewBox `0 0 20 20`)
const OPS_TAB_MEDIA_SEL: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M3.333 3.333C2.413 3.333 1.667 4.08 1.667 5L1.667 15C1.667 15.921 2.413 16.667 3.333 16.667L16.667 16.667C17.587 16.667 18.333 15.921 18.333 15L18.333 5C18.333 4.08 17.587 3.333 16.667 3.333L3.333 3.333ZM12.453 10.514C12.846 10.284 12.846 9.716 12.453 9.486L9.228 7.605C8.831 7.374 8.333 7.66 8.333 8.119L8.333 11.881C8.333 12.34 8.831 12.626 9.228 12.395L12.453 10.514Z", color: Color32::from_rgb(0x09, 0x0C, 0x14) },
    DrawOp::FillEvenOdd { path: "M3.333 3.333C2.413 3.333 1.667 4.08 1.667 5L1.667 15C1.667 15.921 2.413 16.667 3.333 16.667L16.666 16.667C17.587 16.667 18.333 15.921 18.333 15L18.333 5C18.333 4.08 17.587 3.333 16.666 3.333L3.333 3.333ZM12.453 10.514C12.846 10.284 12.846 9.716 12.453 9.486L9.228 7.605C8.831 7.374 8.333 7.66 8.333 8.119L8.333 11.881C8.333 12.34 8.831 12.626 9.228 12.395L12.453 10.514Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 9.9 REA SVG: `newTabAudio.svg` (viewBox `0 0 21 20`)
const OPS_TAB_AUDIO: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M2.2 10C2.2 5.582 5.782 2 10.2 2L10.2 3.25C6.472 3.25 3.45 6.272 3.45 10C3.45 13.728 6.472 16.75 10.2 16.75C13.928 16.75 16.95 13.728 16.95 10C16.95 8.949 16.71 7.955 16.282 7.068L17.367 6.442C17.9 7.513 18.2 8.722 18.2 10C18.2 14.418 14.618 18 10.2 18C5.782 18 2.2 14.418 2.2 10ZM16.514 5.087C15.362 3.609 13.704 2.547 11.8 2.16L11.8 3.265L11.8 3.265L11.8 7.702C11.346 7.385 10.795 7.2 10.2 7.2C8.654 7.2 7.4 8.454 7.4 10C7.4 11.546 8.654 12.8 10.2 12.8C11.746 12.8 13 11.546 13 10C13 9.99 13 9.979 13 9.969L13 3.856C13.943 4.287 14.769 4.928 15.419 5.719L16.514 5.087ZM10.2 11.55C11.056 11.55 11.75 10.856 11.75 10C11.75 9.144 11.056 8.45 10.2 8.45C9.344 8.45 8.65 9.144 8.65 10C8.65 10.856 9.344 11.55 10.2 11.55Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 9.9 REA SVG: `newTabAudio-selected.svg` (viewBox `0 0 21 20`)
const OPS_TAB_AUDIO_SEL: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M15.586 7.356C15.979 8.154 16.2 9.053 16.2 10.003C16.2 13.319 13.513 16.006 10.2 16.006C6.887 16.006 4.2 13.319 4.2 10.003C4.2 6.687 6.887 4 10.2 4C10.236 4 10.271 4 10.307 4.001L10.307 2.001C10.271 2 10.236 2 10.2 2C5.782 2 2.2 5.583 2.2 10.003C2.2 11.661 2.704 13.2 3.566 14.478C4.388 15.694 5.535 16.673 6.883 17.288C7.893 17.749 9.017 18.006 10.2 18.006C14.618 18.006 18.2 14.423 18.2 10.003C18.2 8.88 17.969 7.811 17.551 6.841L17.551 6.841C17.48 6.676 17.403 6.513 17.322 6.354L15.586 7.356ZM11.807 2.161C13.708 2.549 15.364 3.612 16.514 5.088L14.76 6.101C14.282 5.543 13.704 5.073 13.053 4.721L13.053 9.72C13.054 9.741 13.054 9.762 13.054 9.784C13.054 9.805 13.054 9.827 13.053 9.848L13.053 10.003L13.045 10.003C12.933 11.306 11.841 12.329 10.51 12.329C9.105 12.329 7.966 11.189 7.966 9.784C7.966 8.378 9.105 7.239 10.51 7.239C10.983 7.239 11.426 7.368 11.805 7.593L11.805 3.284L11.807 3.284L11.807 2.161Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 9.9 REA SVG: `newTabText.svg` (viewBox `0 0 21 20`)
const OPS_TAB_TEXT: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M2.318 4.167C2.318 3.937 2.505 3.75 2.735 3.75L6.693 3.75L7.943 3.75L11.902 3.75C12.132 3.75 12.318 3.937 12.318 4.167L12.318 5.833C12.318 6.063 12.132 6.25 11.902 6.25L11.478 6.25C11.313 6.25 11.164 6.153 11.097 6.003L10.652 5L7.943 5L7.943 15L8.902 15C9.132 15 9.318 15.187 9.318 15.417L9.318 15.833C9.318 16.064 9.132 16.25 8.902 16.25L5.735 16.25C5.505 16.25 5.318 16.064 5.318 15.833L5.318 15.417C5.318 15.187 5.505 15 5.735 15L6.693 15L6.693 5L3.985 5L3.527 6.006C3.46 6.155 3.311 6.25 3.148 6.25L2.735 6.25C2.505 6.25 2.318 6.063 2.318 5.833L2.318 4.167ZM14.482 4.583C14.482 4.813 14.668 5 14.898 5L15.857 5L15.857 15L14.898 15C14.668 15 14.482 15.187 14.482 15.417L14.482 15.833C14.482 16.064 14.668 16.25 14.898 16.25L18.065 16.25C18.295 16.25 18.482 16.064 18.482 15.833L18.482 15.417C18.482 15.187 18.295 15 18.065 15L17.107 15L17.107 5L18.065 5C18.295 5 18.482 4.813 18.482 4.583L18.482 4.167C18.482 3.937 18.295 3.75 18.065 3.75L14.898 3.75C14.668 3.75 14.482 3.937 14.482 4.167L14.482 4.583Z", color: Color32::from_rgb(0xD9, 0xD9, 0xD9) },
];

// CapCut 9.9 REA SVG: `newTabText-selected.svg` (viewBox `0 0 21 20`)
const OPS_TAB_TEXT_SEL: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M1.95 3.417C1.95 3.187 2.137 3 2.367 3L6.2 3L8.4 3L12.232 3C12.462 3 12.649 3.187 12.649 3.417L12.649 5.583C12.649 5.813 12.462 6 12.232 6L11.697 6C11.55 6 11.414 5.923 11.339 5.797L10.866 5.003L8.4 5.003L8.4 15L9.383 15C9.613 15 9.8 15.187 9.8 15.417L9.8 16.583C9.8 16.814 9.613 17 9.383 17L5.216 17C4.986 17 4.8 16.814 4.8 16.583L4.8 15.417C4.8 15.187 4.986 15 5.216 15L6.2 15L6.2 5.003L3.733 5.003L3.246 5.8C3.171 5.924 3.036 6 2.891 6L2.367 6C2.137 6 1.95 5.813 1.95 5.583L1.95 3.417ZM14.349 4.625C14.349 4.855 14.536 5.042 14.766 5.042L15.599 5.042L15.599 15L14.766 15C14.536 15 14.349 15.187 14.349 15.417L14.349 16.583C14.349 16.813 14.536 17 14.766 17L18.432 17C18.663 17 18.849 16.813 18.849 16.583L18.849 15.417C18.849 15.187 18.663 15 18.432 15L17.599 15L17.599 5.042L18.433 5.042C18.663 5.042 18.849 4.855 18.849 4.625L18.849 3.458C18.849 3.228 18.663 3.042 18.433 3.042L14.766 3.042C14.536 3.042 14.349 3.228 14.349 3.458L14.349 4.625Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 9.9 REA SVG: `newTabSticker.svg` (viewBox `0 0 21 20`)
const OPS_TAB_STICKERS: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M17.176 8.504C16.747 8.663 16.284 8.75 15.8 8.75C13.618 8.75 11.85 6.982 11.85 4.8C11.85 4.316 11.937 3.853 12.096 3.424L17.176 8.504ZM11.393 2.039C11.393 2.039 11.393 2.039 11.393 2.039C11.857 2.085 12.31 2.17 12.748 2.292C12.746 2.295 12.743 2.298 12.741 2.301L18.299 7.859C18.302 7.857 18.305 7.854 18.308 7.852C18.43 8.289 18.515 8.742 18.561 9.207C18.561 9.207 18.561 9.207 18.561 9.207C18.587 9.468 18.6 9.732 18.6 10C18.6 14.418 15.018 18 10.6 18C6.182 18 2.6 14.418 2.6 10C2.6 5.582 6.182 2 10.6 2C10.867 2 11.132 2.013 11.393 2.039ZM10.834 3.254C10.682 3.742 10.6 4.262 10.6 4.8C10.6 7.672 12.928 10 15.8 10C16.338 10 16.858 9.918 17.346 9.766C17.349 9.844 17.35 9.922 17.35 10C17.35 13.728 14.328 16.75 10.6 16.75C6.872 16.75 3.85 13.728 3.85 10C3.85 6.272 6.872 3.25 10.6 3.25C10.678 3.25 10.756 3.251 10.834 3.254Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 9.9 REA SVG: `newTabSticker-selected.svg` (viewBox `0 0 21 20`)
const OPS_TAB_STICKERS_SEL: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M18.314 7.875L18.314 7.875C18.5 8.551 18.6 9.264 18.6 10C18.6 14.418 15.018 18 10.6 18C6.182 18 2.6 14.418 2.6 10C2.6 5.582 6.182 2 10.6 2C10.867 2 11.132 2.013 11.393 2.039C10.89 2.839 10.6 3.786 10.6 4.8C10.6 7.672 12.928 10 15.8 10C16.814 10 17.761 9.709 18.561 9.207C18.516 8.751 18.433 8.305 18.314 7.875ZM18.299 7.859C17.618 8.416 16.748 8.75 15.8 8.75C13.618 8.75 11.85 6.981 11.85 4.8C11.85 3.852 12.184 2.982 12.741 2.301L18.299 7.859Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 9.9 REA SVG: `newTabEffect.svg` (viewBox `0 0 21 20`)
const OPS_TAB_EFFECTS: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M9.259 5.631L9.81 5.785L10.287 5.468L13.68 3.215L13.851 7.284L13.875 7.856L14.323 8.211L17.515 10.742L13.697 12.162L13.161 12.361L12.962 12.898L11.542 16.715L9.011 13.523L8.656 13.075L8.084 13.051L4.015 12.88L6.268 9.487L6.585 9.01L6.431 8.459L5.336 4.536L9.259 5.631ZM2.618 12.723L5.227 8.795L3.959 4.253C3.773 3.587 4.387 2.974 5.053 3.159L9.595 4.427L13.524 1.818C14.1 1.435 14.873 1.829 14.902 2.52L15.1 7.232L18.795 10.161C19.337 10.591 19.201 11.448 18.553 11.689L14.133 13.334L12.489 17.753C12.248 18.401 11.391 18.537 10.961 17.995L8.032 14.3L3.32 14.102C2.629 14.073 2.235 13.3 2.618 12.723ZM16.204 14.489C16.048 14.332 15.795 14.332 15.639 14.489L15.32 14.807C15.164 14.963 15.164 15.216 15.32 15.372L17.361 17.413C17.517 17.569 17.77 17.569 17.927 17.413L18.245 17.095C18.401 16.939 18.401 16.685 18.245 16.529L16.204 14.489Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 9.9 REA SVG: `newTabEffect-selected.svg` (viewBox `0 0 21 20`)
const OPS_TAB_EFFECTS_SEL: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M2.618 12.723L5.227 8.795L3.959 4.253C3.773 3.587 4.387 2.974 5.053 3.159L9.595 4.427L13.523 1.818C14.099 1.435 14.873 1.829 14.902 2.52L15.1 7.232L18.795 10.161C19.337 10.591 19.201 11.448 18.553 11.689L14.133 13.334L12.489 17.753C12.248 18.401 11.391 18.537 10.961 17.995L8.031 14.3L3.32 14.102C2.629 14.073 2.235 13.3 2.618 12.723Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
    DrawOp::FillNonZero { path: "M15.638 14.489L15.32 14.807C15.164 14.963 15.164 15.216 15.32 15.372L17.361 17.413C17.517 17.569 17.77 17.569 17.926 17.413L18.245 17.095C18.401 16.939 18.401 16.685 18.245 16.529L16.204 14.489C16.048 14.332 15.795 14.332 15.638 14.489Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 9.9 REA SVG: `newTabTransition.svg` (viewBox `0 0 20 20`)
const OPS_TAB_TRANSITIONS: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M2.5 3.871C2.5 3.135 3.384 2.76 3.912 3.272L8.913 8.109L8.039 8.943L3.654 4.701L3.654 15.299L9.131 10L9.13 9.998L11.397 7.834L11.389 7.817L16.087 3.272C16.616 2.76 17.5 3.135 17.5 3.871L17.5 16.129C17.5 16.865 16.616 17.24 16.087 16.728L11.087 11.891L11.957 11.053L16.346 15.299L16.346 4.701L11.179 9.699L9.3 11.509L9.302 11.515L3.912 16.728C3.384 17.24 2.5 16.865 2.5 16.129L2.5 3.871Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 9.9 REA SVG: `newTabTransition-selected.svg` (viewBox `0 0 20 20`)
const OPS_TAB_TRANSITIONS_SEL: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M3.912 3.272L9.043 8.234L3.857 13.23L3.857 15.073L9.998 9.158L10 9.16L11.018 8.176L11.275 7.928L11.274 7.927L16.087 3.272C16.616 2.76 17.5 3.135 17.5 3.871L17.5 16.129C17.5 16.865 16.616 17.24 16.087 16.728L10.952 11.761L16.143 6.761L16.143 4.918L9.3 11.509L9.302 11.515L3.912 16.728C3.384 17.24 2.5 16.865 2.5 16.129L2.5 3.871C2.5 3.135 3.384 2.76 3.912 3.272Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 9.9 REA SVG: `newTabCaption.svg` (viewBox `0 0 21 20`)
const OPS_TAB_CAPTIONS: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M3.116 4.583L3.116 15.417L17.283 15.417L17.283 4.583L3.116 4.583ZM2.7 3.333C2.239 3.333 1.866 3.706 1.866 4.167L1.866 15.833C1.866 16.294 2.239 16.667 2.7 16.667L17.7 16.667C18.16 16.667 18.533 16.294 18.533 15.833L18.533 4.167C18.533 3.706 18.16 3.333 17.7 3.333L2.7 3.333ZM6.136 12.536L4.376 12.536L4.376 13.745L16.023 13.745L16.023 12.536L7.353 12.536L7.353 13.745L6.136 13.745L6.136 12.536ZM16.023 10.117L14.207 10.117L14.207 11.326L12.989 11.326L12.989 10.117L4.376 10.117L4.376 11.326L16.023 11.326L16.023 10.117Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
    DrawOp::FillNonZero { path: "M6.136 12.536L4.376 12.536L4.376 13.745L16.023 13.745L16.023 12.536L7.353 12.536L7.353 13.745L6.136 13.745L6.136 12.536Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
    DrawOp::FillNonZero { path: "M16.023 10.117L14.207 10.117L14.207 11.326L12.989 11.326L12.989 10.117L4.376 10.117L4.376 11.326L16.023 11.326L16.023 10.117Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
    DrawOp::FillEvenOdd { path: "M2.7 3.333C2.239 3.333 1.866 3.706 1.866 4.167L1.866 15.833C1.866 16.294 2.239 16.667 2.7 16.667L17.7 16.667C18.16 16.667 18.533 16.294 18.533 15.833L18.533 4.167C18.533 3.706 18.16 3.333 17.7 3.333L2.7 3.333ZM3.116 4.583L3.116 15.417L17.283 15.417L17.283 4.583L3.116 4.583Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 9.9 REA SVG: `newTabCaption-selected.svg` (viewBox `0 0 21 20`)
const OPS_TAB_CAPTIONS_SEL: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M2.7 3.333C2.239 3.333 1.866 3.706 1.866 4.167L1.866 15.833C1.866 16.294 2.239 16.667 2.7 16.667L17.7 16.667C18.16 16.667 18.533 16.294 18.533 15.833L18.533 4.167C18.533 3.706 18.16 3.333 17.7 3.333L2.7 3.333ZM6.136 12.536L4.376 12.536L4.376 13.745L16.023 13.745L16.023 12.536L7.353 12.536L7.353 13.745L6.136 13.745L6.136 12.536ZM16.023 10.117L14.207 10.117L14.207 11.326L12.989 11.326L12.989 10.117L4.376 10.117L4.376 11.326L16.023 11.326L16.023 10.117Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 9.9 REA SVG: `newTabFilter.svg` (viewBox `0 0 21 20`)
const OPS_TAB_FILTERS: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M12.106 10.158C13.307 9.654 14.15 8.467 14.15 7.083C14.15 5.242 12.657 3.75 10.816 3.75C8.978 3.75 7.487 5.238 7.483 7.076L6.233 7.076C6.237 4.548 8.288 2.5 10.816 2.5C13.348 2.5 15.4 4.552 15.4 7.083C15.4 8.964 14.267 10.58 12.646 11.287L12.106 10.158ZM15.721 10.241C16.538 10.848 17.067 11.821 17.067 12.917C17.067 14.758 15.574 16.25 13.733 16.25C11.892 16.25 10.4 14.758 10.4 12.917C10.4 12.739 10.414 12.564 10.441 12.394L9.229 12.062C9.177 12.339 9.15 12.624 9.15 12.917C9.15 15.448 11.202 17.5 13.733 17.5C16.265 17.5 18.317 15.448 18.317 12.917C18.317 11.357 17.537 9.978 16.346 9.151L15.721 10.241ZM7.066 16.124C7.639 16.124 8.175 15.983 8.643 15.736L9.263 16.822C8.611 17.174 7.862 17.374 7.066 17.374C4.535 17.374 2.483 15.35 2.483 12.854C2.483 10.357 4.535 8.333 7.066 8.333C7.872 8.333 8.629 8.538 9.287 8.898L8.578 9.938C8.126 9.711 7.613 9.583 7.066 9.583C5.209 9.583 3.733 11.064 3.733 12.854C3.733 14.643 5.209 16.124 7.066 16.124Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
    DrawOp::FillEvenOdd { path: "M12.106 10.158C13.307 9.654 14.15 8.467 14.15 7.083C14.15 5.242 12.657 3.75 10.816 3.75C8.978 3.75 7.487 5.238 7.483 7.076L6.233 7.076C6.237 4.548 8.288 2.5 10.816 2.5C13.348 2.5 15.4 4.552 15.4 7.083C15.4 8.964 14.267 10.58 12.646 11.287L12.106 10.158ZM15.721 10.241C16.538 10.848 17.067 11.821 17.067 12.917C17.067 14.758 15.574 16.25 13.733 16.25C11.892 16.25 10.4 14.758 10.4 12.917C10.4 12.739 10.414 12.564 10.441 12.394L9.229 12.062C9.177 12.339 9.15 12.624 9.15 12.917C9.15 15.448 11.202 17.5 13.733 17.5C16.265 17.5 18.317 15.448 18.317 12.917C18.317 11.357 17.537 9.978 16.346 9.151L15.721 10.241ZM7.066 16.124C7.639 16.124 8.175 15.983 8.643 15.736L9.263 16.822C8.611 17.174 7.862 17.374 7.066 17.374C4.535 17.374 2.483 15.35 2.483 12.854C2.483 10.357 4.535 8.333 7.066 8.333C7.872 8.333 8.629 8.538 9.287 8.898L8.578 9.938C8.126 9.711 7.613 9.583 7.066 9.583C5.209 9.583 3.733 11.064 3.733 12.854C3.733 14.643 5.209 16.124 7.066 16.124Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 9.9 REA SVG: `newTabFilter-selected.svg` (viewBox `0 0 21 20`)
const OPS_TAB_FILTERS_SEL: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M12.462 11.362C14.18 10.701 15.4 9.034 15.4 7.083C15.4 4.552 13.348 2.5 10.816 2.5C8.285 2.5 6.233 4.552 6.233 7.083C6.233 7.121 6.233 7.158 6.234 7.195C7.222 7.026 8.401 7.192 9.532 7.732C11.258 8.557 12.375 10.015 12.462 11.362ZM9.293 11.775C11.209 13.03 13.8 12.66 15.275 10.846C15.721 10.299 16.017 9.678 16.169 9.033C17.459 9.844 18.316 11.28 18.316 12.917C18.316 15.448 16.264 17.5 13.733 17.5C11.202 17.5 9.15 15.448 9.15 12.917C9.15 12.523 9.199 12.14 9.293 11.775ZM7.907 12.854C7.907 11.213 8.52 9.777 9.438 8.985C8.746 8.571 7.934 8.333 7.066 8.333C4.535 8.333 2.483 10.357 2.483 12.854C2.483 15.35 4.535 17.374 7.066 17.374C7.934 17.374 8.746 17.136 9.438 16.723C8.52 15.93 7.907 14.494 7.907 12.854Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 9.9 REA SVG: `newTabAdjust.svg` (viewBox `0 0 21 20`)
const OPS_TAB_ADJUST: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M12.892 7.5C11.856 7.5 11.017 6.661 11.017 5.625C11.017 4.59 11.856 3.75 12.892 3.75C13.92 3.75 14.756 4.579 14.766 5.605L14.766 5.645C14.756 6.671 13.92 7.5 12.892 7.5ZM12.892 2.5C14.476 2.5 15.785 3.679 15.989 5.208L18.1 5.208L18.1 6.458L15.904 6.458C15.54 7.78 14.329 8.75 12.892 8.75C11.454 8.75 10.243 7.78 9.879 6.458L3.1 6.458L3.1 5.208L9.794 5.208C9.998 3.679 11.307 2.5 12.892 2.5ZM8.308 16.25C9.343 16.25 10.183 15.411 10.183 14.375C10.183 13.339 9.343 12.5 8.308 12.5C7.279 12.5 6.443 13.329 6.433 14.355L6.433 14.395C6.443 15.421 7.279 16.25 8.308 16.25ZM8.308 11.25C6.723 11.25 5.414 12.429 5.21 13.958L3.1 13.958L3.1 15.208L5.295 15.208C5.66 16.53 6.871 17.5 8.308 17.5C9.745 17.5 10.956 16.53 11.32 15.208L18.1 15.208L18.1 13.958L11.405 13.958C11.202 12.429 9.892 11.25 8.308 11.25Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 9.9 REA SVG: `newTabAdjust-selected.svg` (viewBox `0 0 21 20`)
const OPS_TAB_ADJUST_SEL: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M9.766 5.617C9.766 7.228 11.072 8.533 12.683 8.533C14.004 8.533 15.12 7.655 15.479 6.45L18.1 6.45L18.1 5.2L15.57 5.2C15.368 3.787 14.152 2.7 12.683 2.7C11.072 2.7 9.766 4.006 9.766 5.617ZM3.1 6.45L9.002 6.45C8.957 6.179 8.933 5.901 8.933 5.617C8.933 5.476 8.939 5.337 8.95 5.2L3.1 5.2L3.1 6.45ZM11.433 14.367C11.433 15.977 10.127 17.283 8.516 17.283C7.195 17.283 6.079 16.405 5.72 15.2L3.1 15.2L3.1 13.95L5.629 13.95C5.831 12.537 7.047 11.45 8.516 11.45C10.127 11.45 11.433 12.756 11.433 14.367ZM18.1 15.2L12.197 15.2C12.243 14.929 12.266 14.651 12.266 14.367C12.266 14.226 12.261 14.087 12.249 13.95L18.1 13.95L18.1 15.2Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 9.9 REA SVG: `newTabComposition.svg` (viewBox `0 0 21 20`, Templates)
const OPS_TAB_TEMPLATES: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M16.323 8.487L17.472 8.487C17.929 8.487 18.3 8.863 18.3 9.326L18.3 16.661C18.3 17.124 17.929 17.499 17.472 17.499L4.127 17.499C3.67 17.499 3.3 17.124 3.3 16.661L3.3 6.632C3.3 6.169 3.67 5.794 4.127 5.794L7.566 5.794C7.867 5.794 8.145 5.96 8.291 6.227L9.286 8.054C9.431 8.321 9.709 8.487 10.011 8.487L10.924 8.487L11.282 7.226L10.159 5.404C10.042 5.213 10.034 4.973 10.139 4.774C10.245 4.575 10.447 4.447 10.669 4.44L12.775 4.372L14.127 2.728C14.27 2.555 14.493 2.472 14.712 2.51C14.931 2.548 15.112 2.703 15.188 2.915L15.906 4.937L17.865 5.74C18.071 5.824 18.215 6.013 18.245 6.236C18.276 6.458 18.186 6.681 18.011 6.819L16.347 8.135L16.323 8.487ZM15.079 8.487L15.127 7.773C15.139 7.594 15.226 7.428 15.366 7.318L16.401 6.499L15.181 5.998C15.018 5.932 14.891 5.798 14.831 5.63L14.385 4.376L13.548 5.393C13.434 5.532 13.267 5.615 13.089 5.621L11.785 5.663L12.482 6.794C12.575 6.944 12.6 7.129 12.551 7.3L12.214 8.487L15.079 8.487ZM10.011 9.745L17.058 9.745L17.058 16.241L4.541 16.241L4.541 7.052L7.321 7.052L8.198 8.662C8.563 9.33 9.257 9.745 10.011 9.745Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 9.9 REA SVG: `newTabComposition-selected.svg` (viewBox `0 0 20 21`, Templates selected)
const OPS_TAB_TEMPLATES_SEL: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M15.524 8.881L16.672 8.881C17.129 8.881 17.5 9.257 17.5 9.72L17.5 17.055C17.5 17.518 17.129 17.893 16.672 17.893L3.328 17.893C2.871 17.893 2.5 17.518 2.5 17.055L2.5 7.027C2.5 6.563 2.871 6.188 3.328 6.188L6.766 6.188C7.068 6.188 7.345 6.354 7.491 6.621L8.486 8.448C8.632 8.715 8.909 8.881 9.211 8.881L10.124 8.881L10.227 8.517L10.482 7.62L9.36 5.798C9.242 5.607 9.235 5.367 9.34 5.168C9.445 4.969 9.647 4.842 9.869 4.834L11.976 4.766L13.328 3.122C13.47 2.949 13.693 2.866 13.912 2.904C14.131 2.943 14.313 3.097 14.388 3.309L15.107 5.331L17.066 6.134C17.271 6.218 17.416 6.407 17.446 6.63C17.476 6.852 17.387 7.075 17.212 7.213L15.547 8.529L15.524 8.881ZM14.28 8.881L14.327 8.167C14.339 7.988 14.426 7.822 14.566 7.712L15.602 6.893L14.381 6.393C14.218 6.326 14.091 6.192 14.032 6.025L13.586 4.77L12.749 5.788C12.635 5.926 12.468 6.009 12.29 6.015L10.986 6.057L11.682 7.188C11.775 7.339 11.8 7.523 11.752 7.694L11.421 8.861L11.415 8.881L14.28 8.881Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 9.9 REA SVG: `newTabAiAvatar.svg` (viewBox `0 0 20 20`, AI avatar)
const OPS_TAB_AI_AVATAR: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M4.166 3.75L15.833 3.75C16.063 3.75 16.25 3.937 16.25 4.167L16.25 10.722C16.302 10.72 16.355 10.719 16.409 10.719C16.787 10.719 17.153 10.771 17.5 10.87L17.5 4.167C17.5 3.246 16.753 2.5 15.833 2.5L4.166 2.5C3.246 2.5 2.5 3.246 2.5 4.167L2.5 15.833C2.5 16.754 3.246 17.5 4.166 17.5L5 17.5L5 17.5L6.25 17.5L13.534 17.5C13.187 17.141 12.906 16.718 12.712 16.25L6.25 16.25L6.25 15.417C6.25 14.266 7.182 13.333 8.333 13.333L11.666 13.333C11.995 13.333 12.307 13.41 12.584 13.546C12.708 13.14 12.895 12.762 13.133 12.423C12.691 12.205 12.193 12.083 11.666 12.083L8.333 12.083C6.492 12.083 5 13.576 5 15.417L5 16.25L4.166 16.25C3.936 16.25 3.75 16.063 3.75 15.833L3.75 4.167C3.75 3.937 3.936 3.75 4.166 3.75ZM10 10C10.92 10 11.666 9.254 11.666 8.333C11.666 7.413 10.92 6.667 10 6.667C9.079 6.667 8.333 7.413 8.333 8.333C8.333 9.254 9.079 10 10 10ZM10 11.25C11.61 11.25 12.916 9.944 12.916 8.333C12.916 6.723 11.61 5.417 10 5.417C8.389 5.417 7.083 6.723 7.083 8.333C7.083 9.944 8.389 11.25 10 11.25ZM16.586 12.176C16.525 12.011 16.293 12.011 16.232 12.176L15.954 12.925C15.725 13.546 15.236 14.035 14.615 14.264L13.866 14.542C13.701 14.603 13.701 14.835 13.866 14.896L14.615 15.174C15.236 15.403 15.725 15.892 15.954 16.513L16.232 17.262C16.293 17.427 16.525 17.427 16.586 17.262L16.863 16.513C17.093 15.892 17.582 15.403 18.203 15.174L18.952 14.896C19.117 14.835 19.117 14.603 18.952 14.542L18.203 14.264C17.582 14.035 17.093 13.546 16.863 12.925L16.586 12.176Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 9.9 REA SVG: `newTabAiAvatar-selected.svg` (viewBox `0 0 20 20`, AI avatar selected)
const OPS_TAB_AI_AVATAR_SEL: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M4.17 2.5C3.247 2.5 2.5 3.248 2.5 4.17L2.5 15.83C2.5 16.752 3.247 17.5 4.17 17.5L13.534 17.5C13.187 17.141 12.906 16.717 12.712 16.248L5 16.248L5 15.417C5 13.576 6.492 12.083 8.333 12.083L11.666 12.083C12.193 12.083 12.691 12.205 13.133 12.423C13.857 11.392 15.054 10.719 16.409 10.719C16.787 10.719 17.153 10.771 17.5 10.87L17.5 4.17C17.5 3.248 16.752 2.5 15.829 2.5L4.17 2.5ZM10 11.25C11.61 11.25 12.916 9.944 12.916 8.333C12.916 6.723 11.61 5.417 10 5.417C8.389 5.417 7.083 6.723 7.083 8.333C7.083 9.944 8.389 11.25 10 11.25ZM16.586 12.176C16.525 12.011 16.293 12.011 16.232 12.176L15.954 12.925C15.725 13.546 15.236 14.035 14.615 14.264L13.866 14.542C13.701 14.603 13.701 14.835 13.866 14.896L14.615 15.174C15.236 15.403 15.725 15.892 15.954 16.513L16.232 17.262C16.293 17.427 16.525 17.427 16.586 17.262L16.863 16.513C17.093 15.892 17.582 15.403 18.203 15.174L18.952 14.896C19.117 14.835 19.117 14.603 18.952 14.542L18.203 14.264C17.582 14.035 17.093 13.546 16.863 12.925L16.586 12.176Z", color: Color32::from_rgb(0x00, 0xCA, 0xE0) },
];

// CapCut 9.9 REA SVG: `SwitchToRight_New.svg` (viewBox `0 0 24 24`)
const OPS_TAB_SCROLL_RIGHT: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M10 2L14 2C16.209 2 18 3.791 18 6L18 18C18 20.209 16.209 22 14 22L10 22C7.791 22 6 20.209 6 18L6 6C6 3.791 7.791 2 10 2Z", color: Color32::from_rgb(0x4F, 0x4F, 0x4F) },
    DrawOp::FillEvenOdd { path: "M14.331 12.44C14.572 12.196 14.572 11.804 14.331 11.561L10.973 8.162L10.084 9.041L13.008 12L10.084 14.959L10.973 15.838L14.331 12.44Z", color: Color32::from_rgb(0xCC, 0xCC, 0xCC) },
];

// CapCut 9.9 REA SVG: `SwitchToLeft_New.svg` (viewBox `0 0 24 24`)
const OPS_TAB_SCROLL_LEFT: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M10 2L14 2C16.209 2 18 3.791 18 6L18 18C18 20.209 16.209 22 14 22L10 22C7.791 22 6 20.209 6 18L6 6C6 3.791 7.791 2 10 2Z", color: Color32::from_rgb(0x4F, 0x4F, 0x4F) },
    DrawOp::FillEvenOdd { path: "M9.585 12.44C9.345 12.196 9.345 11.804 9.585 11.561L12.944 8.162L13.833 9.041L10.909 12L13.833 14.959L12.944 15.838L9.585 12.44Z", color: Color32::from_rgb(0xCC, 0xCC, 0xCC) },
];

// CapCut 9.9 REA SVG: `addMedia.svg` (viewBox `0 0 18 18`)
const OPS_IMPORT_PLUS: &[DrawOp] = &[
    DrawOp::Stroke { path: "M5.4 9L12.6 9M9 12.6L9 5.4", width: 1.350, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
];

// CapCut 9.9 Favorites empty box + 5-point star (viewBox `0 0 36 30`) and filter funnel + bars (`0 0 16 16`)
const OPS_FAVORITES_EMPTY_BOX: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M5.5 3.5L30.5 3.5C32.15 3.5 33.5 4.85 33.5 6.5L33.5 24.5C33.5 26.15 32.15 27.5 30.5 27.5L5.5 27.5C3.85 27.5 2.5 26.15 2.5 24.5L2.5 6.5C2.5 4.85 3.85 3.5 5.5 3.5ZM2.5 9.5L33.5 9.5",
        width: 2.0,
        color: Color32::from_rgb(0x55, 0x55, 0x5A),
    },
    DrawOp::FillNonZero {
        path: "M18.0 13.0L19.55 16.35L23.2 16.85L20.5 19.4L21.2 23.0L18.0 21.25L14.8 23.0L15.5 19.4L12.8 16.85L16.45 16.35Z",
        color: Color32::from_rgb(0x55, 0x55, 0x5A),
    },
];

// CapCut 9.9 My presets empty icon (person + small list lines, viewBox `0 0 32 32`)
const OPS_PRESETS_EMPTY_ICON: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M16.0 6.0C18.76 6.0 21.0 8.24 21.0 11.0C21.0 13.76 18.76 16.0 16.0 16.0C13.24 16.0 11.0 13.76 11.0 11.0C11.0 8.24 13.24 6.0 16.0 6.0ZM7.5 25.5C7.5 21.2 11.0 18.2 15.8 18.2C16.8 18.2 17.7 18.35 18.5 18.6M19.5 22.0L26.5 22.0M19.5 25.5L26.5 25.5",
        width: 2.1,
        color: Color32::from_rgb(0x55, 0x55, 0x5A),
    },
];

// CapCut 9.9 Brand assets empty icon (viewBox `0 0 36 32`) + header refresh/settings (`0 0 16 16`)
const OPS_BRAND_ASSETS_EMPTY_ICON: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M9.0 14.0L28.5 14.0C30.15 14.0 31.5 15.35 31.5 17.0L31.5 24.5C31.5 26.15 30.15 27.5 28.5 27.5L9.0 27.5C6.2 27.5 4.5 25.0 4.5 20.75C4.5 16.5 6.2 14.0 9.0 14.0ZM10.0 14.0L22.5 6.8C23.9 6.0 25.6 6.6 26.2 8.1L28.4 14.0M14.5 14.0L21.5 10.2",
        width: 2.0,
        color: Color32::from_rgb(0x55, 0x55, 0x5A),
    },
    DrawOp::FillNonZero {
        path: "M9.5 19.25C10.38 19.25 11.1 19.97 11.1 20.85C11.1 21.73 10.38 22.45 9.5 22.45C8.62 22.45 7.9 21.73 7.9 20.85C7.9 19.97 8.62 19.25 9.5 19.25Z",
        color: Color32::from_rgb(0x55, 0x55, 0x5A),
    },
];

const OPS_BRAND_REFRESH: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M3.2 7.5C3.5 4.8 5.8 3.0 8.5 3.2C10.2 3.3 11.7 4.2 12.5 5.6M12.8 8.5C12.5 11.2 10.2 13.0 7.5 12.8C5.8 12.7 4.3 11.8 3.5 10.4M10.2 5.6L12.7 5.7L12.6 3.2M5.8 10.4L3.3 10.3L3.4 12.8",
        width: 1.35,
        color: Color32::from_rgb(0xC8, 0xC8, 0xCE),
    },
];

const OPS_BRAND_SETTINGS: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M8.0 2.2L13.0 5.1L13.0 10.9L8.0 13.8L3.0 10.9L3.0 5.1ZM8.0 6.1C9.05 6.1 9.9 6.95 9.9 8.0C9.9 9.05 9.05 9.9 8.0 9.9C6.95 9.9 6.1 9.05 6.1 8.0C6.1 6.95 6.95 6.1 8.0 6.1Z",
        width: 1.35,
        color: Color32::from_rgb(0xC8, 0xC8, 0xCE),
    },
];

// CapCut 10.0.0.4298 REA SVG: `MaterialPanel/resource/Base/collection_empty_icon.svg` (`48×48`, `#6C6C6C`).
const OPS_TEXT_COLLECTION_EMPTY: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M36 13V11.5C36 10.3954 35.1046 9.5 34 9.5H13.5C12.3954 9.5 11.5 10.3954 11.5 11.5V13H13.5V11.5H34V13H36ZM37 17H11L11 34H37V17ZM11 15C9.89543 15 9 15.8954 9 17V34C9 35.1046 9.89543 36 11 36H37C38.1046 36 39 35.1046 39 34V17C39 15.8954 38.1046 15 37 15H11ZM24.8471 21.2274C24.7078 20.9355 24.2922 20.9355 24.1529 21.2274L23.1498 23.3295C23.0938 23.447 22.982 23.5282 22.853 23.5452L20.5438 23.8496C20.2231 23.8919 20.0947 24.2871 20.3293 24.5098L22.0185 26.1134C22.1129 26.203 22.1556 26.3343 22.1319 26.4624L21.7078 28.7525C21.6489 29.0706 21.9852 29.3149 22.2695 29.1606L24.3165 28.0496C24.431 27.9875 24.569 27.9875 24.6835 28.0496L26.7305 29.1606C27.0148 29.3149 27.3511 29.0706 27.2922 28.7525L26.8681 26.4624C26.8444 26.3343 26.8871 26.203 26.9815 26.1134L28.6707 24.5098C28.9053 24.2871 28.7769 23.8919 28.4562 23.8496L26.147 23.5452C26.018 23.5282 25.9062 23.447 25.8502 23.3295L24.8471 21.2274Z",
        color: Color32::from_rgb(0x6C, 0x6C, 0x6C),
    },
];

// CapCut 10.0.0.4298 REA SVG: `MaterialPanel/resource/Base/media_common_empty_icon.svg` (`49×48`, `#6C6C6C`).
const OPS_MEDIA_COMMON_EMPTY: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M38.5 25.0003V32.8002C38.5 33.9048 37.6046 34.8002 36.5 34.8002H12.5C11.3954 34.8002 10.5 33.9048 10.5 32.8002V25.0003H18.4763L20.0218 26.1867C20.3712 26.4549 20.7993 26.6003 21.2397 26.6003H27.7605C28.201 26.6003 28.6291 26.4549 28.9784 26.1867L30.5239 25.0003H38.5ZM38.3359 23.0003C38.2879 22.8892 38.2298 22.7822 38.1618 22.6807L32.4073 14.0874C32.0361 13.533 31.4128 13.2002 30.7455 13.2002H18.2545C17.5872 13.2002 16.9639 13.533 16.5927 14.0874L10.8382 22.6807C10.7702 22.7822 10.7121 22.8892 10.6641 23.0003H18.4763C18.9167 23.0003 19.3449 23.1456 19.6942 23.4138L21.2397 24.6003H27.7605L29.306 23.4138C29.6554 23.1456 30.0835 23.0003 30.5239 23.0003H38.3359ZM40.5 32.8002V23.7936C40.5 23.0011 40.2646 22.2264 39.8236 21.5679L34.0691 12.9746C33.3266 11.8657 32.08 11.2002 30.7455 11.2002H18.2545C16.92 11.2002 15.6734 11.8657 14.9309 12.9745L9.17637 21.5679C8.73541 22.2264 8.5 23.0011 8.5 23.7936V32.8002C8.5 35.0093 10.2909 36.8002 12.5 36.8002H36.5C38.7091 36.8002 40.5 35.0093 40.5 32.8002Z",
        color: Color32::from_rgb(0x6C, 0x6C, 0x6C),
    },
];

// CapCut 10.0.0.4298 REA SVG: `MaterialPanel/resource/Base/panel_refresh.svg` (`16×16`, `#D4D4D4`).
const OPS_PANEL_REFRESH_EXACT: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M3.15723 6.19304C3.89006 4.2305 5.78174 2.83301 7.99983 2.83301C10.8538 2.83301 13.1674 5.14659 13.1674 8.00054L14.3701 6.19304",
        width: 1.25,
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
    DrawOp::Stroke {
        path: "M12.8428 9.805C12.1099 11.7675 10.2183 13.165 8.00017 13.165C5.14622 13.165 2.83264 10.8515 2.83264 7.99751L1.62992 9.80501",
        width: 1.25,
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
];

// CapCut 10.0.0.4298 REA SVG: `MaterialPanel/resource/Base/panel_settings.svg` (`18×18`, `#D4D4D4`).
const OPS_PANEL_SETTINGS_EXACT: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M14.4655 6.52481V6.16397L14.153 5.98355L9.21662 3.13355L8.90412 2.95312L8.59162 3.13355L3.65527 5.98355L3.34277 6.16397L3.34277 6.52481L3.34277 12.2248L3.34277 12.5857L3.65527 12.7661L8.59162 15.6161L8.90412 15.7965L9.21662 15.6161L14.153 12.7661L14.4655 12.5857V12.2248V6.52481ZM4.59277 6.88566L8.90412 4.3965L13.2155 6.88566V11.864L8.90412 14.3531L4.59277 11.864L4.59277 6.88566ZM7.7291 9.37479C7.7291 8.72586 8.25517 8.19979 8.9041 8.19979C9.55304 8.19979 10.0791 8.72586 10.0791 9.37479C10.0791 10.0237 9.55304 10.5498 8.9041 10.5498C8.25517 10.5498 7.7291 10.0237 7.7291 9.37479ZM8.9041 6.94979C7.56481 6.94979 6.4791 8.0355 6.4791 9.37479C6.4791 10.7141 7.56481 11.7998 8.9041 11.7998C10.2434 11.7998 11.3291 10.7141 11.3291 9.37479C11.3291 8.0355 10.2434 6.94979 8.9041 6.94979Z",
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
];

// CapCut 10.0.0.4298 REA SVG: `MaterialPanel/resource/ai_generate/ai_generate_delete.svg` (`24×24`, `#D4D4D4`).
const OPS_AI_FONT_DELETE_TRASH: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M7.47949 7.00342H16.5784V17.7053H7.47949V7.00342Z",
        width: 1.4256,
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
    DrawOp::Stroke {
        path: "M12.0292 4.78101V7.00343",
        width: 1.4256,
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
    DrawOp::Stroke {
        path: "M5.20508 7.00332H18.8534",
        width: 1.4256,
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
];

const OPS_FILTER_FUNNEL_BARS: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M1.5 3.0L8.8 3.0L6.0 7.2L6.0 13.0L4.3 11.7L4.3 7.2ZM9.4 5.5L14.8 5.5L14.8 6.8L9.4 6.8ZM9.4 8.5L13.4 8.5L13.4 9.8L9.4 9.8ZM9.4 11.5L12.0 11.5L12.0 12.8L9.4 12.8Z",
        color: Color32::from_rgb(0xC8, 0xC8, 0xCE),
    },
];

// CapCut 9.9 REA SVG: `Al_Media.svg` (viewBox `0 0 16 16`)
const OPS_AI_GENERATE: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M6.934 2.254C7.312 2.292 7.607 2.612 7.607 3C7.607 3.388 7.312 3.708 6.934 3.746L6.857 3.75L2 3.75C1.862 3.75 1.75 3.862 1.75 4L1.75 14C1.75 14.138 1.862 14.25 2 14.25L12 14.25C12.138 14.25 12.25 14.138 12.25 14L12.25 9.143C12.25 8.728 12.586 8.393 13 8.393C13.414 8.393 13.75 8.728 13.75 9.143L13.75 14C13.75 14.966 12.966 15.75 12 15.75L2 15.75C1.034 15.75 0.25 14.966 0.25 14L0.25 4C0.25 3.033 1.034 2.25 2 2.25L6.857 2.25L6.934 2.254ZM5.5 7.454C5.5 7.068 5.919 6.827 6.252 7.021L8.76 8.484C9.09 8.677 9.09 9.156 8.76 9.349L6.252 10.812C5.919 11.006 5.5 10.765 5.5 10.38L5.5 7.454ZM12.303 0.54C12.371 0.355 12.633 0.355 12.701 0.54L13.014 1.384C13.272 2.082 13.823 2.631 14.521 2.89L15.363 3.202C15.548 3.271 15.548 3.532 15.363 3.601L14.521 3.913C13.823 4.171 13.272 4.721 13.014 5.419L12.701 6.263C12.633 6.447 12.371 6.448 12.303 6.263L11.991 5.419C11.733 4.721 11.182 4.171 10.484 3.913L9.641 3.601C9.456 3.532 9.456 3.271 9.641 3.202L10.484 2.89C11.182 2.631 11.733 2.082 11.991 1.384L12.303 0.54Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 9.9 REA SVG: `Al_avatars.svg` (viewBox `0 0 16 16`)
const OPS_AI_AVATARS: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M6.934 2.254C7.312 2.293 7.607 2.612 7.607 3.001C7.607 3.389 7.312 3.708 6.934 3.747L6.857 3.751L2 3.751C1.862 3.751 1.75 3.862 1.75 4.001L1.75 14.001C1.75 14.138 1.862 14.251 2 14.251L3 14.251L3 14.001C3 12.62 4.119 11.501 5.5 11.501L8.5 11.501C9.881 11.501 11 12.62 11 14.001L11 14.251L12 14.251C12.138 14.251 12.25 14.138 12.25 14.001L12.25 9.143C12.25 8.729 12.586 8.393 13 8.393C13.414 8.393 13.75 8.729 13.75 9.143L13.75 14.001C13.75 14.967 12.966 15.751 12 15.751L2 15.751C1.034 15.751 0.25 14.967 0.25 14.001L0.25 4.001C0.25 3.034 1.034 2.251 2 2.251L6.857 2.251L6.934 2.254ZM5.5 13.001C4.948 13.001 4.5 13.448 4.5 14.001L4.5 14.251L9.5 14.251L9.5 14.001C9.5 13.448 9.052 13.001 8.5 13.001L5.5 13.001ZM7 5.251C8.519 5.251 9.75 6.482 9.75 8.001C9.75 9.519 8.519 10.751 7 10.751C5.481 10.751 4.25 9.519 4.25 8.001C4.25 6.482 5.481 5.251 7 5.251ZM7 6.751C6.31 6.751 5.75 7.31 5.75 8.001C5.75 8.691 6.31 9.251 7 9.251C7.69 9.251 8.25 8.691 8.25 8.001C8.25 7.31 7.69 6.751 7 6.751ZM12.337 0.461C12.405 0.276 12.667 0.276 12.735 0.461L13.047 1.303C13.305 2.001 13.856 2.552 14.554 2.81L15.398 3.123C15.582 3.191 15.582 3.453 15.398 3.521L14.554 3.833C13.856 4.091 13.305 4.641 13.047 5.339L12.735 6.183C12.667 6.368 12.405 6.368 12.337 6.183L12.024 5.339C11.766 4.642 11.216 4.091 10.519 3.833L9.675 3.521C9.49 3.453 9.49 3.191 9.675 3.123L10.519 2.81C11.216 2.552 11.766 2.001 12.024 1.303L12.337 0.461Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 9.9 REA SVG: `video_record_small.svg` (viewBox `0 0 14 14`)
const OPS_RECORD: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M2.917 3.5L8.75 3.5C9.072 3.5 9.333 3.761 9.333 4.083L9.333 6.266L9.333 7.734L9.333 9.917C9.333 10.239 9.072 10.5 8.75 10.5L2.917 10.5C2.594 10.5 2.333 10.239 2.333 9.917L2.333 4.083C2.333 3.761 2.594 3.5 2.917 3.5ZM10.5 9.417L10.5 9.917C10.5 10.883 9.716 11.667 8.75 11.667L2.917 11.667C1.95 11.667 1.167 10.883 1.167 9.917L1.167 4.083C1.167 3.117 1.95 2.333 2.917 2.333L8.75 2.333C9.716 2.333 10.5 3.117 10.5 4.083L10.5 4.583L11.671 3.914C12.449 3.47 13.416 4.031 13.416 4.927L13.416 9.073C13.416 9.969 12.449 10.53 11.671 10.086L10.5 9.417ZM10.5 7.734C10.5 7.944 10.612 8.137 10.794 8.241L12.25 9.073L12.25 4.927L10.794 5.759C10.612 5.863 10.5 6.056 10.5 6.266L10.5 7.734Z", color: Color32::from_rgb(0xD4, 0xD4, 0xD4) },
];

// CapCut 9.9 REA SVG: `helptip` (`question_mark.svg` geometry in muted `LVColor.Text_Placeholder` grey)
const OPS_HELP_TIP: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M5.005 10C7.74 10 10.005 7.735 10.005 5C10.005 2.265 7.735 0 5 0C2.265 0 0 2.265 0 5C0 7.735 2.27 10 5.005 10ZM5.005 9.112C2.724 9.112 0.898 7.281 0.898 5C0.898 2.719 2.719 0.888 5 0.888C7.281 0.888 9.112 2.719 9.118 5C9.123 7.281 7.286 9.112 5.005 9.112ZM4.897 5.996C5.15 5.996 5.31 5.846 5.315 5.65C5.315 5.63 5.315 5.609 5.315 5.588C5.32 5.325 5.485 5.155 5.815 4.933C6.29 4.623 6.62 4.334 6.62 3.762C6.62 2.946 5.893 2.503 5.052 2.503C4.216 2.503 3.658 2.895 3.514 3.344C3.488 3.426 3.473 3.509 3.473 3.591C3.473 3.818 3.648 3.942 3.834 3.942C4.112 3.942 4.164 3.798 4.319 3.617C4.479 3.359 4.701 3.204 5.015 3.204C5.444 3.204 5.717 3.447 5.717 3.803C5.717 4.123 5.511 4.283 5.088 4.577C4.742 4.819 4.484 5.077 4.484 5.542L4.484 5.599C4.484 5.867 4.634 5.996 4.897 5.996ZM4.886 7.466C5.181 7.466 5.428 7.245 5.428 6.95C5.428 6.656 5.186 6.434 4.886 6.434C4.592 6.434 4.345 6.662 4.345 6.95C4.345 7.239 4.598 7.466 4.886 7.466Z", color: Color32::from_rgb(0x6E, 0x6E, 0x74) },
];

// CapCut 10.1 REA SVG: `addTimeline.svg` (viewBox `0 0 24 24`)
const OPS_TL_ADD: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M12.75 11.25L12.75 6L11.25 6L11.25 11.25L6 11.25L6 12.75L11.25 12.75L11.25 18L12.75 18L12.75 12.75L18 12.75L18 11.25L12.75 11.25Z", color: Color32::from_rgb(0xE0, 0xE0, 0xE0) },
];

// CapCut 10.1 REA SVG: `timeline_tab_pin.svg` (viewBox `0 0 10 10`, active pinned tab `#E0E0E0`)
const OPS_TL_TAB_PIN_ACTIVE: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M7.68045 1.15318L7.80266 1.3298L7.68045 1.66044L7.43604 2.32003L7.16567 3.04827V3.90792C7.35223 4.0346 7.52865 4.17779 7.69134 4.33733C8.40544 5.0379 8.80706 5.98838 8.80713 6.97907H5.515V9.69029H4.48626V6.97907H1.18994C1.19 6.05035 1.54274 5.15734 2.17515 4.4721L2.30573 4.33733C2.46846 4.17774 2.64479 4.03463 2.8314 3.90792V3.15458L2.54011 2.32003L2.30992 1.66044L2.19441 1.3298L2.30992 1.17997L2.44468 1H7.55992L7.68045 1.15318ZM3.73124 2.61133H3.73207V4.5692C3.47281 4.69822 3.23397 4.86706 3.0256 5.07143C2.76584 5.32625 2.56401 5.62586 2.42711 5.95034H7.56996C7.43308 5.62592 7.23117 5.32622 6.97147 5.07143C6.7536 4.85776 6.50206 4.68356 6.229 4.55246V2.61133H6.23151L6.44747 2.02874H3.52783L3.73124 2.61133Z",
        color: Color32::from_rgb(0xE0, 0xE0, 0xE0),
    },
];

// CapCut 10.1 REA SVG: `timeline_tab_pin_2.svg` (viewBox `0 0 10 10`, inactive pinned tab `#7A7A7A`)
const OPS_TL_TAB_PIN_INACTIVE: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M7.68045 1.15318L7.80266 1.3298L7.68045 1.66044L7.43604 2.32003L7.16567 3.04827V3.90792C7.35223 4.0346 7.52865 4.17779 7.69134 4.33733C8.40544 5.0379 8.80706 5.98838 8.80713 6.97907H5.515V9.69029H4.48626V6.97907H1.18994C1.19 6.05035 1.54274 5.15734 2.17515 4.4721L2.30573 4.33733C2.46846 4.17774 2.64479 4.03463 2.8314 3.90792V3.15458L2.54011 2.32003L2.30992 1.66044L2.19441 1.3298L2.30992 1.17997L2.44468 1H7.55992L7.68045 1.15318ZM3.73124 2.61133H3.73207V4.5692C3.47281 4.69822 3.23397 4.86706 3.0256 5.07143C2.76584 5.32625 2.56401 5.62586 2.42711 5.95034H7.56996C7.43308 5.62592 7.23117 5.32622 6.97147 5.07143C6.7536 4.85776 6.50206 4.68356 6.229 4.55246V2.61133H6.23151L6.44747 2.02874H3.52783L3.73124 2.61133Z",
        color: Color32::from_rgb(0x7A, 0x7A, 0x7A),
    },
];

// CapCut 10.1 REA SVG: `more_timeline_4.svg` (viewBox `0 0 16 16`, active tab 3-line menu `#E0E0E0`)
const OPS_TL_TAB_MORE_ACTIVE: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M12.5 5.18853H3.5V3.98853H12.5V5.18853ZM12.5 8.59966H3.5V7.39966H12.5V8.59966ZM3.5 12.0113H12.5V10.8113H3.5V12.0113Z",
        color: Color32::from_rgb(0xE0, 0xE0, 0xE0),
    },
];

// CapCut 10.1 REA SVG: `more_timeline_3.svg` (viewBox `0 0 16 16`, inactive tab 3-line menu `#7A7A7A`)
const OPS_TL_TAB_MORE_INACTIVE: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M12.5 5.18853H3.5V3.98853H12.5V5.18853ZM12.5 8.59966H3.5V7.39966H12.5V8.59966ZM3.5 12.0113H12.5V10.8113H3.5V12.0113Z",
        color: Color32::from_rgb(0x7A, 0x7A, 0x7A),
    },
];

// CapCut 10.1 REA SVG: `timeline_drop_2.svg` path (viewBox `0 0 20 20`, overflow tab dropdown `#E0E0E0`)
const OPS_TL_TAB_DROP: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M10.3311 3.59277C13.7213 3.76474 16.417 6.56797 16.417 10.001L16.4092 10.3311C16.2372 13.7212 13.4338 16.4168 10.001 16.417L9.6709 16.4092C6.38975 16.2431 3.7592 13.6121 3.59277 10.3311L3.58398 10.001C3.58398 6.45715 6.45715 3.58398 10.001 3.58398L10.3311 3.59277ZM10.001 4.83398C7.14751 4.83398 4.83398 7.14751 4.83398 10.001C4.83416 12.8543 7.14761 15.167 10.001 15.167C12.8542 15.1668 15.1668 12.8542 15.167 10.001C15.167 7.14761 12.8543 4.83416 10.001 4.83398ZM12.3838 9.40918L10.4424 11.3516C10.1983 11.5956 9.80169 11.5956 9.55762 11.3516L7.61621 9.40918L8.5 8.52539L10 10.0254L11.5 8.52539L12.3838 9.40918Z",
        color: Color32::from_rgb(0xE0, 0xE0, 0xE0),
    },
];

// CapCut 9.9 REA SVG: `select_split.svg` (viewBox `0 0 24 24`)
const OPS_TL_SELECT: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M7.213 5.41C7.457 5.266 7.761 5.271 8 5.424L16.812 11.103C17.032 11.245 17.161 11.491 17.155 11.752C17.148 12.014 17.006 12.253 16.779 12.383L14.506 13.689L15.926 16.143C16.133 16.501 16.01 16.96 15.652 17.167L13.192 18.591C13.02 18.691 12.815 18.718 12.623 18.667C12.431 18.616 12.267 18.49 12.167 18.318L10.747 15.861L8.662 17.064C8.438 17.193 8.162 17.198 7.934 17.076C7.705 16.954 7.556 16.722 7.539 16.464L6.846 6.104C6.827 5.821 6.969 5.552 7.213 5.408ZM8.955 15.163L10.647 14.189L10.715 14.154C11.066 13.997 11.479 14.131 11.671 14.464L13.089 16.918L14.25 16.245L12.832 13.789C12.732 13.617 12.705 13.412 12.757 13.22C12.809 13.027 12.935 12.863 13.107 12.764L14.963 11.697L8.442 7.494L8.955 15.164Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 9.9 REA SVG: `split-1.svg` (`IconComboBox` Split tool, viewBox `0 0 24 24`, 75% white)
const OPS_TL_MODE_SPLIT: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M17 6.25C17.966 6.25 18.75 7.034 18.75 8L18.75 9.89C18.75 9.975 18.735 10.06 18.707 10.14L18.675 10.218L17.459 12.716L18.601 14.24L18.665 14.343C18.721 14.45 18.75 14.569 18.75 14.69L18.75 16.5C18.75 17.19 18.19 17.75 17.5 17.75L6.5 17.75C5.81 17.75 5.25 17.19 5.25 16.5L5.25 14.66C5.25 14.477 5.317 14.3 5.438 14.163L6.736 12.695L5.35 10.273C5.285 10.16 5.25 10.031 5.25 9.9L5.25 8C5.25 7.034 6.034 6.25 7 6.25L17 6.25ZM12.75 16.25L17.25 16.25L17.25 14.94L15.984 13.25C15.816 13.025 15.787 12.725 15.91 12.472L16.747 10.75L12.75 10.75L12.75 16.25ZM8.306 12.417L8.356 12.525C8.454 12.785 8.4 13.079 8.216 13.287L6.75 14.943L6.75 16.25L11.25 16.25L11.25 10.75L7.35 10.75L8.306 12.417ZM7 7.75C6.862 7.75 6.75 7.862 6.75 8L6.75 9.25L17.25 9.25L17.25 8C17.25 7.862 17.138 7.75 17 7.75L7 7.75Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 9.9 REA SVG: `select_rightward.svg` (left-pointing double arrows for `Select leftward [`, viewBox `0 0 24 24`)
const OPS_TL_MODE_SELECT_LEFT: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M15.503 11.236C15.728 11.056 16.036 11.021 16.296 11.146C16.556 11.271 16.721 11.534 16.721 11.822L16.72 13.639L19.183 13.639C19.597 13.64 19.932 13.975 19.932 14.389L19.932 17.196C19.932 17.61 19.596 17.946 19.182 17.946L16.72 17.946L16.72 19.763C16.72 20.051 16.555 20.313 16.295 20.438C16.036 20.563 15.728 20.528 15.503 20.349L10.533 16.378C10.355 16.236 10.252 16.02 10.252 15.793C10.252 15.565 10.355 15.349 10.533 15.207L15.503 11.237ZM12.2 15.793L15.219 18.203L15.219 17.196C15.22 16.782 15.555 16.447 15.969 16.446L18.433 16.446L18.433 15.138L15.97 15.138C15.613 15.137 15.305 14.885 15.235 14.535L15.22 14.389L15.219 13.382L12.2 15.792ZM9.503 4.236C9.728 4.056 10.036 4.021 10.296 4.146C10.556 4.271 10.721 4.534 10.721 4.822L10.72 6.64L13.183 6.64C13.597 6.641 13.932 6.976 13.932 7.39L13.932 10.197C13.932 10.611 13.596 10.947 13.182 10.947L10.72 10.947L10.72 12.765C10.719 13.053 10.554 13.314 10.295 13.439C10.036 13.564 9.728 13.529 9.503 13.35L4.533 9.379C4.355 9.237 4.252 9.021 4.252 8.793C4.252 8.566 4.355 8.35 4.533 8.208L9.503 4.238ZM6.2 8.793L9.219 11.203L9.219 10.196C9.22 9.782 9.555 9.447 9.969 9.446L12.433 9.446L12.433 8.14L9.97 8.14C9.612 8.139 9.305 7.887 9.235 7.536L9.22 7.39L9.219 6.383L6.2 8.792Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 9.9 REA SVG: `select_leftward.svg` (right-pointing double arrows for `Select rightward ]`, viewBox `0 0 24 24`)
const OPS_TL_MODE_SELECT_RIGHT: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M8.29 11.146C8.55 11.021 8.858 11.056 9.083 11.236L14.053 15.206C14.231 15.348 14.335 15.564 14.335 15.792C14.335 16.02 14.231 16.236 14.053 16.378L9.083 20.349C8.858 20.529 8.55 20.564 8.29 20.439C8.031 20.314 7.865 20.052 7.865 19.764L7.866 17.946L5.403 17.946C4.989 17.945 4.654 17.61 4.654 17.196L4.654 14.388C4.654 13.974 4.99 13.638 5.404 13.638L7.866 13.638L7.866 11.822C7.866 11.534 8.031 11.271 8.29 11.146ZM9.366 14.388L9.351 14.535C9.281 14.886 8.974 15.139 8.616 15.139L6.153 15.139L6.153 16.446L8.616 16.446C9.03 16.447 9.365 16.782 9.366 17.196L9.367 18.204L12.386 15.793L9.367 13.382L9.367 14.389ZM13.29 4.146C13.55 4.021 13.858 4.056 14.083 4.236L19.053 8.206C19.231 8.348 19.335 8.564 19.335 8.792C19.335 9.02 19.231 9.236 19.053 9.378L14.083 13.349C13.858 13.529 13.55 13.564 13.29 13.439C13.031 13.314 12.865 13.052 12.865 12.764L12.866 10.946L10.403 10.946C9.989 10.945 9.654 10.61 9.654 10.196L9.654 7.39C9.654 6.976 9.99 6.64 10.404 6.64L12.866 6.64L12.866 4.822C12.866 4.534 13.031 4.271 13.29 4.146ZM14.366 7.389L14.351 7.535C14.281 7.886 13.974 8.139 13.616 8.139L11.153 8.139L11.153 9.446L13.616 9.446C14.03 9.447 14.365 9.782 14.366 10.196L14.367 11.204L17.386 8.793L14.367 6.382L14.367 7.389Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 9.9 Media imported top toolbar icons (`16×16`) + AI clipper icon (`16×16`).
const OPS_MEDIA_BAR_SEARCH: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M11.3 7.3C11.3 9.509 9.509 11.3 7.3 11.3C5.091 11.3 3.3 9.509 3.3 7.3C3.3 5.091 5.091 3.3 7.3 3.3C9.509 3.3 11.3 5.091 11.3 7.3Z",
        width: 1.3,
        color: Color32::from_rgb(0xCC, 0xCC, 0xD2),
    },
    DrawOp::Stroke {
        path: "M10.4 10.4L13.2 13.2",
        width: 1.35,
        color: Color32::from_rgb(0xCC, 0xCC, 0xD2),
    },
];

// Exact CapCut `view_mode_grid.svg` (`20×20`): filled top-left tile + 3 outlined tiles.
const OPS_MEDIA_BAR_GRID: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M4 5L8 5C8.55 5 9 5.45 9 6L9 8C9 8.55 8.55 9 8 9L4 9C3.45 9 3 8.55 3 8L3 6C3 5.45 3.45 5 4 5Z",
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
    DrawOp::Stroke {
        path: "M4.1 11.6L7.9 11.6C8.2 11.6 8.4 11.8 8.4 12.1L8.4 13.9C8.4 14.2 8.2 14.4 7.9 14.4L4.1 14.4C3.8 14.4 3.6 14.2 3.6 13.9L3.6 12.1C3.6 11.8 3.8 11.6 4.1 11.6Z M12.1 5.6L15.9 5.6C16.2 5.6 16.4 5.8 16.4 6.1L16.4 7.9C16.4 8.2 16.2 8.4 15.9 8.4L12.1 8.4C11.8 8.4 11.6 8.2 11.6 7.9L11.6 6.1C11.6 5.8 11.8 5.6 12.1 5.6Z M12.1 11.6L15.9 11.6C16.2 11.6 16.4 11.8 16.4 12.1L16.4 13.9C16.4 14.2 16.2 14.4 15.9 14.4L12.1 14.4C11.8 14.4 11.6 14.2 11.6 13.9L11.6 12.1C11.6 11.8 11.8 11.6 12.1 11.6Z",
        width: 1.2,
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
];

// Exact CapCut `view_mode_list.svg` (`20×20`): filled top bar + outlined bottom bar.
const OPS_MEDIA_BAR_LIST: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M4 5L16 5C16.55 5 17 5.45 17 6L17 8C17 8.55 16.55 9 16 9L4 9C3.45 9 3 8.55 3 8L3 6C3 5.45 3.45 5 4 5Z",
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
    DrawOp::Stroke {
        path: "M4.1 11.6L15.9 11.6C16.2 11.6 16.4 11.8 16.4 12.1L16.4 13.9C16.4 14.2 16.2 14.4 15.9 14.4L4.1 14.4C3.8 14.4 3.6 14.2 3.6 13.9L3.6 12.1C3.6 11.8 3.8 11.6 4.1 11.6Z",
        width: 1.25,
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
];

// Exact CapCut `material_order_left.svg` (`20×20`): 3 horizontal bars + down arrow.
const OPS_MEDIA_BAR_SORT: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M3.88 6L9.88 6 M3.88 10L9.88 10 M3.88 14L9.88 14 M13.04 4.87L13.04 15.13L16.12 12.12",
        width: 1.25,
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
];

// Exact CapCut 10.0 REA SVG: `HomeScene/resources/searchBtn.svg` (`25×25`, `#D4D4D4`).
const OPS_MEDIA_BAR_SEARCH_BTN: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M16.0381 12.291C16.0381 14.7763 14.0234 16.791 11.5381 16.791C9.0528 16.791 7.0381 14.7763 7.0381 12.291C7.0381 9.8057 9.0528 7.791 11.5381 7.791C14.0234 7.791 16.0381 9.8057 16.0381 12.291Z",
        width: 1.35,
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
    DrawOp::Stroke {
        path: "M15.0381 15.791L17.018 17.7709",
        width: 1.35,
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
];

// Exact CapCut 10.0 REA SVG: `MaterialPanel/resource/Base/filter_left.svg` (`20×20`, `#D4D4D4`).
const OPS_MEDIA_BAR_FILTER: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M11.3346 5.348C11.3834 5.282 11.3363 5.18848 11.2542 5.18848L3.19851 5.18848C3.11638 5.18848 3.06927 5.282 3.11816 5.348L6.17234 9.47141C6.23613 9.55752 6.27056 9.66185 6.27056 9.76901L6.27056 13.5609C6.27056 13.9704 6.52021 14.3385 6.90067 14.4899L7.90818 14.8911C8.03951 14.9433 8.18216 14.8466 8.18216 14.7052L8.18216 9.76901C8.18216 9.66185 8.21659 9.55752 8.28038 9.47141L11.3346 5.348Z",
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
    DrawOp::Stroke {
        path: "M16.4531 8.22119L11.4531 8.22119 M14.9531 10.9999L11.4531 10.981 M13.9531 13.7407L11.4531 13.7407",
        width: 1.25,
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
];

// Exact CapCut 10.0 REA SVG: `MaterialPanel/resource/Base/filter_color_left.svg` (`20×20`, `#00C1CD`).
const OPS_MEDIA_BAR_FILTER_ACTIVE: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M11.3346 5.348C11.3834 5.282 11.3363 5.18848 11.2542 5.18848L3.19851 5.18848C3.11638 5.18848 3.06927 5.282 3.11816 5.348L6.17234 9.47141C6.23613 9.55752 6.27056 9.66185 6.27056 9.76901L6.27056 13.5609C6.27056 13.9704 6.52021 14.3385 6.90067 14.4899L7.90818 14.8911C8.03951 14.9433 8.18216 14.8466 8.18216 14.7052L8.18216 9.76901C8.18216 9.66185 8.21659 9.55752 8.28038 9.47141L11.3346 5.348Z",
        color: Color32::from_rgb(0x00, 0xC1, 0xCD),
    },
    DrawOp::Stroke {
        path: "M16.4526 8.2207L11.4526 8.2207 M14.9526 10.9805L11.4526 10.9805 M13.9526 13.7402L11.4526 13.7402",
        width: 1.25,
        color: Color32::from_rgb(0x00, 0xC1, 0xCD),
    },
];

// Exact CapCut 10.0 REA SVGs: `compose_right_down.svg` / `compose_right_up.svg` (`8×16`).
const OPS_MEDIA_BAR_COMPOSE_DOWN: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M2 7L4 9L6 7",
        width: 1.25,
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
];
const OPS_MEDIA_BAR_COMPOSE_UP: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M2 9L4 7L6 9",
        width: 1.25,
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
];

// Exact CapCut 10.0.0.4298 REA SVGs (`FunctionPanel/resources/task_success_filled.svg`,
// `task_close.svg`, `arrow_down.svg`) used by `TaskCenterComboBox.qml` & `TaskCenterPanel.qml`.
const OPS_TASK_SUCCESS_FILLED: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M14.6663 8.00016C14.6663 11.6821 11.6816 14.6668 7.99967 14.6668C4.31778 14.6668 1.33301 11.6821 1.33301 8.00016C1.33301 4.31826 4.31778 1.3335 7.99967 1.3335C11.6816 1.3335 14.6663 4.31826 14.6663 8.00016Z",
        color: Color32::from_rgb(0x00, 0xC1, 0x7C),
    },
    DrawOp::Stroke {
        path: "M5 7.66683L7.33333 10.0002L11 6.3335",
        width: 1.35,
        color: rgba(0xFF, 0xFF, 0xFF, 0xE6),
    },
];
const OPS_TASK_CLOSE: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M6.38128 7.00007L2.53962 10.8416C2.42572 10.9555 2.42572 11.1402 2.53962 11.2541L2.74587 11.4604C2.85977 11.5742 3.04444 11.5743 3.15834 11.4604L7.00001 7.61878L10.8417 11.4604C10.9556 11.5743 11.1403 11.5743 11.2542 11.4604L11.4605 11.2542C11.5744 11.1403 11.5744 10.9556 11.4605 10.8417L7.61874 7.00007L11.4605 3.15845C11.5744 3.04455 11.5744 2.85987 11.4605 2.74597L11.2542 2.53973C11.1403 2.42583 10.9556 2.42583 10.8417 2.53973L7.00001 6.38135L3.15834 2.53979C3.04444 2.42589 2.85977 2.42589 2.74587 2.53979L2.53962 2.74603C2.42572 2.85993 2.42572 3.04461 2.53962 3.15851L6.38128 7.00007Z",
        color: rgba(0xFF, 0xFF, 0xFF, 0x80),
    },
];
const OPS_TASK_ARROW_DOWN: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M2 3L4 5L6 3",
        width: 1.25,
        color: rgba(0xFF, 0xFF, 0xFF, 0xE6),
    },
];
const OPS_TASK_ARROW_UP: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M2 5L4 3L6 5",
        width: 1.25,
        color: rgba(0xFF, 0xFF, 0xFF, 0xE6),
    },
];
const OPS_MEDIA_BAR_COMPOSE_DOWN_CYAN: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M2 7L4 9L6 7",
        width: 1.25,
        color: Color32::from_rgb(0x00, 0xC1, 0xCD),
    },
];
const OPS_MEDIA_BAR_COMPOSE_UP_CYAN: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M2 9L4 7L6 9",
        width: 1.25,
        color: Color32::from_rgb(0x00, 0xC1, 0xCD),
    },
];

// CapCut 10.0 REA SVG: `qrc:/GeneralBiz/resources/AIRoughCut/ai_clipper.svg`
// (`AIClipperStatusBar.qml:129`, viewBox `0 0 20 20`, `#57D5FF` scissors + sparkle + 50%-opacity dashed arc).
const OPS_AI_CLIPPER: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M13.0916 9.40788L16.0075 6.59782L16.9002 7.52393L13.6808 10.6278L14.6004 12.5272C14.9239 12.4324 15.2738 12.4062 15.6283 12.4686C16.8592 12.6858 17.6813 13.8605 17.465 15.0915L17.4137 15.3185C17.1012 16.4226 15.9958 17.1325 14.8413 16.929L14.6159 16.8778C13.5117 16.5652 12.8018 15.4598 13.0054 14.3053C13.0782 13.8939 13.2586 13.5284 13.5116 13.2319L12.7067 11.5677L11.3485 12.8787C11.4762 13.2362 11.5165 13.6306 11.4461 14.0311C11.2426 15.1855 10.1972 15.981 9.05274 15.8971L8.82325 15.8687C7.66882 15.6649 6.87314 14.6198 6.9572 13.4753L6.9865 13.245C7.20412 12.0139 8.37896 11.1911 9.6102 11.4082C9.97469 11.4726 10.303 11.6226 10.5794 11.8314L12.1167 10.3486L10.175 6.33415L11.333 5.77344L13.0916 9.40788ZM15.4045 13.7357C14.8735 13.6425 14.3667 13.9984 14.2725 14.5291C14.1789 15.0605 14.5338 15.5679 15.0651 15.6619C15.5967 15.7556 16.1041 15.4001 16.1979 14.8685C16.2909 14.3373 15.9357 13.8294 15.4045 13.7357ZM9.3864 12.6753C8.85523 12.5818 8.34798 12.9371 8.25359 13.4679C8.15983 13.9997 8.51533 14.5078 9.04705 14.6016C9.57837 14.6948 10.0852 14.3394 10.179 13.8081C10.2721 13.277 9.91735 12.7694 9.3864 12.6753Z",
        color: Color32::from_rgb(0x57, 0xD5, 0xFF),
    },
    DrawOp::FillNonZero {
        path: "M3.98357 10.8174C4.00804 10.6932 4.17391 10.666 4.23666 10.7759L4.52231 11.2796C4.7586 11.6958 5.16502 11.9879 5.63477 12.0796L6.20281 12.1903C6.32714 12.2146 6.35412 12.3805 6.24431 12.4434L5.74057 12.729C5.32422 12.9653 5.03232 13.3724 4.9406 13.8423L4.82911 14.4095C4.80481 14.5341 4.63865 14.5614 4.57602 14.451L4.29119 13.9481C4.05487 13.5318 3.64777 13.239 3.17791 13.1473L2.61069 13.0366C2.48622 13.0122 2.45884 12.8461 2.56918 12.7835L3.07211 12.4979C3.48849 12.2616 3.78121 11.8553 3.87289 11.3854L3.98357 10.8174Z",
        color: Color32::from_rgb(0x57, 0xD5, 0xFF),
    },
    DrawOp::FillEvenOdd {
        path: "M14.4989 6.02881L15.1855 5.34229C14.8145 4.88761 14.385 4.4891 13.912 4.15503L13.6336 4.54918L13.3553 4.94333C13.7841 5.24617 14.1703 5.61091 14.4989 6.02881ZM12.7385 3.49746L12.5476 3.94064L12.3568 4.38382C11.8337 4.15856 11.2746 4.01412 10.6991 3.96096L10.7435 3.48048L10.7879 3C11.4659 3.06262 12.1237 3.2327 12.7385 3.49746ZM9.44279 3.01804L9.49996 3.49717L9.55714 3.9763C9.27706 4.00972 8.99543 4.06536 8.71422 4.14459C8.43302 4.22383 8.16377 4.3234 7.90744 4.44112L7.70606 4.00263L7.50468 3.56413C7.80643 3.42555 8.12283 3.30859 8.4525 3.21571C8.78217 3.12282 9.11308 3.05738 9.44279 3.01804ZM6.34803 4.25099L6.63674 4.63763L6.92544 5.02426C6.46234 5.37006 6.06094 5.78512 5.73239 6.25034L5.33824 5.97199L4.94409 5.69364C5.33024 5.14685 5.80248 4.65837 6.34803 4.25099ZM4.28652 6.86714L4.7297 7.05799L5.17289 7.24884C4.94762 7.77194 4.80318 8.33099 4.75003 8.9065L4.26954 8.86212L3.78906 8.81774C3.85169 8.13976 4.02177 7.48195 4.28652 6.86714Z",
        color: rgba(0x57, 0xD5, 0xFF, 0x80),
    },
];

// CapCut 9.9 REA SVG: `/GeneralBizUI/resources/controls/combobox/new_color_table_downPull.svg` (`IconComboBox`, `14×8`)
const OPS_TL_COMBO_ARROW_DOWN: &[DrawOp] = &[
    DrawOp::Stroke { path: "M4.066 1.919L6.839 4.107L9.612 1.919", width: 1.750, color: Color32::from_rgb(0xEB, 0xEB, 0xEB) },
];

// CapCut 9.9 REA SVG: `/GeneralBizUI/resources/controls/combobox/new_color_table_upPull.svg` (`IconComboBox` open, `14×8`)
const OPS_TL_COMBO_ARROW_UP: &[DrawOp] = &[
    DrawOp::Stroke { path: "M4.066 5.419L6.839 3.232L9.612 5.419", width: 1.750, color: Color32::from_rgb(0xEB, 0xEB, 0xEB) },
];

// CapCut 9.9 REA SVG: `/GeneralBizUI/resources/controls/spinbox/new_color_table_downIcon.svg`
// (`VEAnimSwitchMenuButton.qml` `menuArrowBtn`, viewBox `0 0 12 8`, `#EBEBEB`)
const OPS_TL_SPLIT_ARROW_DOWN: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M5.8 6C5.6 6 5.5 5.9 5.3 5.8L2.5 3.6C2.1 3.3 2.1 2.7 2.4 2.4C2.7 2 3.2 1.9 3.6 2.2L5.8 4L8 2.2C8.4 1.9 9 2 9.3 2.4C9.6 2.8 9.5 3.3 9.2 3.6L6.4 5.8C6.2 5.9 6 6 5.8 6Z", color: Color32::from_rgb(0xEB, 0xEB, 0xEB) },
];

// CapCut 9.9 REA SVG: `/GeneralBizUI/resources/controls/spinbox/new_color_table_upIcon.svg`
// (`VEAnimSwitchMenuButton.qml` `menuArrowBtn` expanded state, viewBox `0 0 12 8`, `#EBEBEB`)
const OPS_TL_SPLIT_ARROW_UP: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M8.6 6.3C8.4 6.3 8.2 6.2 8.1 6.1L5.8 4.3L3.6 6.1C3.2 6.4 2.7 6.3 2.4 6C2.1 5.6 2.1 5 2.5 4.7L5.3 2.5C5.6 2.2 6.1 2.2 6.4 2.5L9.2 4.7C9.5 5 9.6 5.6 9.3 6C9.1 6.2 8.9 6.3 8.6 6.3Z", color: Color32::from_rgb(0xEB, 0xEB, 0xEB) },
];

// CapCut 9.9 REA SVG: `/TimeLine/resources/ToolBar/undo_1.svg` (viewBox `0 0 24 24`, 75% white)
const OPS_TL_UNDO: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M16.5 13C16.5 11.205 15.045 9.75 13.25 9.75L8.56 9.75L10.28 11.47L10.332 11.526C10.579 11.824 10.558 12.261 10.285 12.535C10.011 12.808 9.574 12.829 9.276 12.582L9.22 12.53L6.22 9.53C5.928 9.237 5.928 8.763 6.22 8.47L9.22 5.47C9.407 5.269 9.689 5.187 9.954 5.255C10.22 5.322 10.428 5.53 10.495 5.796C10.563 6.061 10.481 6.343 10.28 6.53L8.56 8.25L13.25 8.25C15.873 8.25 18 10.377 18 13C18 15.623 15.873 17.75 13.25 17.75L6.75 17.75C6.336 17.75 6 17.414 6 17C6 16.586 6.336 16.25 6.75 16.25L13.25 16.25C15.045 16.25 16.5 14.795 16.5 13Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 9.9 REA SVG: `/TimeLine/resources/ToolBar/reset.svg` (new toolbar Redo, viewBox `0 0 24 24`, 75% white)
const OPS_TL_REDO: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M7.5 13C7.5 11.205 8.955 9.75 10.75 9.75L15.44 9.75L13.72 11.47L13.668 11.526C13.421 11.824 13.442 12.261 13.715 12.535C13.989 12.808 14.426 12.829 14.724 12.582L14.78 12.53L17.78 9.53C18.072 9.237 18.072 8.763 17.78 8.47L14.78 5.47C14.593 5.269 14.311 5.187 14.046 5.255C13.78 5.322 13.572 5.53 13.505 5.796C13.437 6.061 13.519 6.343 13.72 6.53L15.44 8.25L10.75 8.25C8.127 8.25 6 10.377 6 13C6 15.623 8.127 17.75 10.75 17.75L17.25 17.75C17.664 17.75 18 17.414 18 17C18 16.586 17.664 16.25 17.25 16.25L10.75 16.25C8.955 16.25 7.5 14.795 7.5 13Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 9.9 REA SVG: `delete_left.svg` (viewBox `0 0 24 24`)
const OPS_TL_DELETE_LEFT: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M9.25 15.5C9.25 15.086 9.586 14.75 10 14.75C10.414 14.75 10.75 15.086 10.75 15.5L10.75 17C10.75 17.414 10.414 17.75 10 17.75L7 17.75C6.586 17.75 6.25 17.414 6.25 17C6.25 16.586 6.586 16.25 7 16.25L9.25 16.25L9.25 15.5ZM9.25 12.727L9.25 11.227C9.25 10.813 9.586 10.477 10 10.477C10.414 10.477 10.75 10.813 10.75 11.227L10.75 12.727C10.75 13.141 10.414 13.477 10 13.477C9.586 13.477 9.25 13.141 9.25 12.727ZM9.25 8.5L9.25 7.75L7 7.75C6.586 7.75 6.25 7.414 6.25 7C6.25 6.586 6.586 6.25 7 6.25L10 6.25L10.077 6.254C10.459 6.293 10.75 6.616 10.75 7L10.75 8.5C10.75 8.914 10.414 9.25 10 9.25C9.586 9.25 9.25 8.914 9.25 8.5Z", color: rgba(0xFF, 0xFF, 0xFF, 0x4C) },
    DrawOp::FillNonZero { path: "M14 6.25L13.923 6.254C13.541 6.293 13.25 6.616 13.25 7L13.25 17C13.25 17.414 13.586 17.75 14 17.75L17 17.75C17.414 17.75 17.75 17.414 17.75 17C17.75 16.586 17.414 16.25 17 16.25L14.75 16.25L14.75 7.75L17 7.75C17.414 7.75 17.75 7.414 17.75 7C17.75 6.586 17.414 6.25 17 6.25L14 6.25Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 9.9 REA SVG: `delete_right.svg` (viewBox `0 0 24 24`)
const OPS_TL_DELETE_RIGHT: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M14.75 15.5C14.75 15.086 14.414 14.75 14 14.75C13.586 14.75 13.25 15.086 13.25 15.5L13.25 17C13.25 17.414 13.586 17.75 14 17.75L17 17.75C17.414 17.75 17.75 17.414 17.75 17C17.75 16.586 17.414 16.25 17 16.25L14.75 16.25L14.75 15.5ZM14.75 12.744L14.75 11.244C14.75 10.83 14.414 10.494 14 10.494C13.586 10.494 13.25 10.83 13.25 11.244L13.25 12.744C13.25 13.158 13.586 13.494 14 13.494C14.414 13.494 14.75 13.158 14.75 12.744ZM14.75 8.5L14.75 7.75L17 7.75C17.414 7.75 17.75 7.414 17.75 7C17.75 6.586 17.414 6.25 17 6.25L14 6.25L13.923 6.254C13.541 6.293 13.25 6.616 13.25 7L13.25 8.5C13.25 8.914 13.586 9.25 14 9.25C14.414 9.25 14.75 8.914 14.75 8.5Z", color: rgba(0xFF, 0xFF, 0xFF, 0x4C) },
    DrawOp::FillNonZero { path: "M10 6.25L10.077 6.254C10.459 6.293 10.75 6.616 10.75 7L10.75 17C10.75 17.414 10.414 17.75 10 17.75L7 17.75C6.586 17.75 6.25 17.414 6.25 17C6.25 16.586 6.586 16.25 7 16.25L9.25 16.25L9.25 7.75L7 7.75C6.586 7.75 6.25 7.414 6.25 7C6.25 6.586 6.586 6.25 7 6.25L10 6.25Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 9.9 REA SVG: `split.svg` (viewBox `0 0 24 24`)
const OPS_TL_SPLIT: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M10.077 6.254C10.459 6.293 10.75 6.616 10.75 7L10.75 17C10.75 17.414 10.414 17.75 10 17.75L7 17.75C6.586 17.75 6.25 17.414 6.25 17C6.25 16.586 6.586 16.25 7 16.25L9.25 16.25L9.25 7.75L7 7.75C6.586 7.75 6.25 7.414 6.25 7C6.25 6.586 6.586 6.25 7 6.25L10 6.25L10.077 6.254ZM17 6.25C17.414 6.25 17.75 6.586 17.75 7C17.75 7.414 17.414 7.75 17 7.75L14.75 7.75L14.75 16.25L17 16.25C17.414 16.25 17.75 16.586 17.75 17C17.75 17.414 17.414 17.75 17 17.75L14 17.75C13.586 17.75 13.25 17.414 13.25 17L13.25 7C13.25 6.616 13.541 6.293 13.923 6.254L14 6.25L17 6.25Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 9.9 REA SVG: `delete.svg` (viewBox `0 0 24 24`)
const OPS_TL_DELETE: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M18 7.75C18.414 7.75 18.75 8.086 18.75 8.5C18.75 8.914 18.414 9.25 18 9.25L16.712 9.25L16.299 17.092C16.25 18.022 15.482 18.75 14.551 18.75L9.449 18.75C8.519 18.75 7.75 18.021 7.701 17.092L7.288 9.25L6 9.25C5.586 9.25 5.25 8.914 5.25 8.5C5.25 8.086 5.586 7.75 6 7.75L18 7.75ZM9.2 17.013C9.207 17.146 9.317 17.25 9.45 17.25L14.55 17.25C14.683 17.25 14.793 17.146 14.8 17.013L15.209 9.25L8.791 9.25L9.199 17.013ZM14 5.25C14.414 5.25 14.75 5.586 14.75 6C14.75 6.414 14.414 6.75 14 6.75L10 6.75C9.586 6.75 9.25 6.414 9.25 6C9.25 5.586 9.586 5.25 10 5.25L14 5.25Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 9.9 REA SVG: `add_marker.svg` (viewBox `0 0 24 24`)
const OPS_TL_MARKER: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M15.75 7C15.75 6.862 15.638 6.75 15.5 6.75L8.5 6.75C8.362 6.75 8.25 6.862 8.25 7L8.25 13.648L12 16.552L15.75 13.648L15.75 7ZM17.25 13.771C17.25 14.11 17.113 14.432 16.874 14.666L16.764 14.761L12.459 18.093C12.189 18.302 11.811 18.302 11.541 18.093L7.235 14.76C6.929 14.523 6.75 14.157 6.75 13.77L6.75 7C6.75 6.034 7.534 5.25 8.5 5.25L15.5 5.25C16.466 5.25 17.25 6.034 17.25 7L17.25 13.771Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 9.9 REA SVG: `/TimeLine/resources/ToolBar/video_expand.svg` (viewBox `0 0 24 24`)
const OPS_TL_VIDEO_EXPAND: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M8.326 16.255C8.326 15.796 8.698 15.424 9.158 15.424C9.617 15.424 9.989 15.796 9.989 16.255L9.989 17.919C9.989 18.378 9.617 18.75 9.158 18.75L5.832 18.75C5.372 18.75 5 18.378 5 17.919C5 17.459 5.372 17.087 5.832 17.087L8.326 17.087L8.326 16.255ZM8.326 13.181L8.326 10.518C8.326 10.059 8.699 9.686 9.158 9.686C9.617 9.686 9.989 10.059 9.989 10.518L9.989 13.181C9.989 13.64 9.617 14.012 9.158 14.012C8.698 14.012 8.326 13.64 8.326 13.181ZM8.326 7.495L8.326 6.663L5.832 6.663C5.372 6.663 5 6.291 5 5.832C5 5.372 5.372 5 5.832 5L9.158 5L9.243 5.004C9.662 5.047 9.989 5.401 9.989 5.832L9.989 7.495C9.989 7.954 9.617 8.326 9.158 8.326C8.698 8.326 8.326 7.954 8.326 7.495Z", color: rgba(0xFF, 0xFF, 0xFF, 0x4D) },
    DrawOp::FillNonZero { path: "M13.591 5L13.506 5.004C13.087 5.047 12.76 5.401 12.76 5.832L12.76 17.919C12.76 18.378 13.132 18.75 13.591 18.75L16.917 18.75C17.377 18.75 17.749 18.378 17.749 17.919C17.749 17.459 17.377 17.087 16.917 17.087L14.423 17.087L14.423 6.663L16.917 6.663C17.377 6.663 17.749 6.291 17.749 5.832C17.749 5.372 17.377 5 16.917 5L13.591 5Z", color: Color32::from_rgb(0xCA, 0xCA, 0xCA) },
    DrawOp::FillNonZero { path: "M18.75 9.139C18.819 8.954 19.08 8.954 19.148 9.139L19.46 9.982C19.718 10.68 20.269 11.23 20.967 11.488L21.811 11.801C21.995 11.869 21.995 12.131 21.811 12.199L20.967 12.512C20.269 12.77 19.718 13.32 19.46 14.018L19.148 14.861C19.08 15.046 18.819 15.046 18.75 14.861L18.438 14.018C18.179 13.32 17.629 12.77 16.932 12.512L16.088 12.199C15.903 12.131 15.903 11.869 16.088 11.801L16.932 11.488C17.629 11.23 18.179 10.68 18.438 9.982L18.75 9.139Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/marker_delete.svg` (viewBox `0 0 24 24`)
const OPS_TL_MARKER_DELETE: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M18.5 5.25C18.914 5.25 19.25 5.586 19.25 6C19.25 6.414 18.914 6.75 18.5 6.75L14.25 6.75C13.836 6.75 13.5 6.414 13.5 6C13.5 5.586 13.836 5.25 14.25 5.25L18.5 5.25ZM17.25 14.132C17.25 14.47 17.113 14.792 16.874 15.026L16.764 15.121L12.459 18.453C12.189 18.662 11.811 18.662 11.541 18.453L7.235 15.121C6.929 14.884 6.75 14.518 6.75 14.131L6.75 7C6.75 6.034 7.534 5.25 8.5 5.25L11 5.25C11.414 5.25 11.75 5.586 11.75 6C11.75 6.414 11.414 6.75 11 6.75L8.5 6.75C8.362 6.75 8.25 6.862 8.25 7L8.25 14.009L12 16.912L15.75 14.009L15.75 10.005C15.75 9.591 16.086 9.255 16.5 9.255C16.914 9.255 17.25 9.591 17.25 10.005L17.25 14.132Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/resize.svg` (viewBox `0 0 24 24`)
const OPS_TL_CROP: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M11.486 12.688C11.603 12.805 11.669 12.964 11.669 13.13C11.669 13.296 11.603 13.455 11.486 13.572L10.536 14.522C10.419 14.639 10.26 14.705 10.094 14.705C9.928 14.705 9.769 14.639 9.652 14.522L9.476 14.344C9.359 14.227 9.293 14.068 9.293 13.902C9.293 13.736 9.359 13.577 9.476 13.46L10.426 12.511C10.67 12.268 11.065 12.268 11.309 12.511L11.486 12.688ZM14.542 9.632C14.659 9.749 14.725 9.908 14.725 10.074C14.725 10.24 14.659 10.399 14.542 10.516L13.592 11.466C13.348 11.71 12.953 11.71 12.709 11.467L12.619 11.378L12.531 11.288C12.288 11.044 12.288 10.649 12.531 10.405L13.481 9.455C13.598 9.338 13.757 9.272 13.923 9.272C14.089 9.272 14.248 9.338 14.365 9.455L14.542 9.632Z", color: rgba(0xFF, 0xFF, 0xFF, 0x66) },
    DrawOp::FillNonZero { path: "M16.25 18.999L16.25 17.749L8 17.749C7.034 17.749 6.25 16.965 6.25 15.999L6.25 10.999C6.25 10.585 6.586 10.249 7 10.249C7.414 10.249 7.75 10.585 7.75 10.999L7.75 15.999C7.75 16.137 7.862 16.249 8 16.249L18.916 16.249L18.994 16.253C19.376 16.293 19.667 16.615 19.667 16.999C19.667 17.383 19.376 17.705 18.994 17.745L18.916 17.749L17.75 17.749L17.75 18.999C17.75 19.413 17.414 19.749 17 19.749C16.586 19.749 16.25 19.413 16.25 18.999ZM16.25 12.999L16.25 7.999C16.25 7.861 16.138 7.749 16 7.749L5.082 7.749C4.668 7.749 4.332 7.413 4.332 6.999C4.332 6.585 4.668 6.249 5.082 6.249L6.25 6.249L6.25 4.999C6.25 4.585 6.586 4.249 7 4.249C7.414 4.249 7.75 4.585 7.75 4.999L7.75 6.249L16 6.249C16.966 6.249 17.75 7.033 17.75 7.999L17.75 12.999C17.75 13.413 17.414 13.749 17 13.749C16.586 13.749 16.25 13.413 16.25 12.999Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/transform.svg` (viewBox `0 0 24 24`)
const OPS_TL_MORE_ACTIONS: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M22 21.466L22 19.287C22 19.071 21.87 18.877 21.671 18.794C21.472 18.712 21.242 18.757 21.09 18.91L18.91 21.09C18.757 21.243 18.712 21.472 18.795 21.671C18.877 21.871 19.072 22 19.288 22L21.467 22C21.609 22 21.744 21.944 21.844 21.844C21.944 21.743 22 21.608 22 21.466Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
    DrawOp::FillNonZero { path: "M4.5 14.25C4.914 14.25 5.25 14.586 5.25 15C5.25 16.243 6.257 17.25 7.5 17.25L8.5 17.25C8.803 17.25 9.076 17.433 9.192 17.713C9.308 17.993 9.244 18.316 9.03 18.53L7.53 20.03C7.343 20.231 7.061 20.313 6.796 20.245C6.53 20.178 6.322 19.97 6.255 19.704C6.187 19.439 6.269 19.157 6.47 18.97L6.763 18.678C5.011 18.326 3.75 16.787 3.75 15C3.75 14.586 4.086 14.25 4.5 14.25ZM9.057 8.73C9.614 7.568 11.427 7.939 11.427 9.287L11.427 15.104C11.427 15.518 11.091 15.854 10.677 15.854L7.463 15.855C7.217 15.855 6.987 15.734 6.847 15.532C6.708 15.331 6.675 15.073 6.761 14.843L9.007 8.848L9.057 8.73ZM12.573 9.287C12.573 7.939 14.387 7.567 14.944 8.73L14.994 8.848L17.24 14.843C17.326 15.073 17.293 15.331 17.154 15.532C17.014 15.734 16.784 15.855 16.538 15.855L13.323 15.855C12.909 15.855 12.573 15.519 12.573 15.105L12.573 9.287ZM8.544 14.355L9.928 14.355L9.928 10.664L8.544 14.355ZM14.074 14.355L15.456 14.355L14.073 10.664L14.073 14.354ZM15.47 3.97C15.657 3.769 15.939 3.687 16.204 3.755C16.47 3.822 16.678 4.03 16.745 4.296C16.813 4.561 16.731 4.843 16.53 5.03L16.237 5.322C17.989 5.674 19.25 7.213 19.25 9C19.25 9.414 18.914 9.75 18.5 9.75C18.086 9.75 17.75 9.414 17.75 9C17.75 7.757 16.743 6.75 15.5 6.75L14.5 6.75C14.197 6.75 13.924 6.567 13.808 6.287C13.692 6.007 13.756 5.684 13.97 5.47L15.47 3.97Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/freeze_1.svg` (viewBox `0 0 24 24`)
const OPS_TL_FREEZE: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M6 6.25C6.414 6.25 6.75 6.586 6.75 7L6.75 17L6.746 17.077C6.706 17.459 6.384 17.75 6 17.75C5.616 17.75 5.294 17.459 5.254 17.077L5.25 17L5.25 7C5.25 6.586 5.586 6.25 6 6.25ZM14 6.25C14.966 6.25 15.75 7.034 15.75 8L15.75 16C15.75 16.966 14.966 17.75 14 17.75L10 17.75C9.034 17.75 8.25 16.966 8.25 16L8.25 8C8.25 7.034 9.034 6.25 10 6.25L14 6.25ZM18 6.25C18.414 6.25 18.75 6.586 18.75 7L18.75 17L18.746 17.077C18.706 17.459 18.384 17.75 18 17.75C17.616 17.75 17.294 17.459 17.254 17.077L17.25 17L17.25 7C17.25 6.586 17.586 6.25 18 6.25ZM10 7.75C9.862 7.75 9.75 7.862 9.75 8L9.75 16C9.75 16.138 9.862 16.25 10 16.25L14 16.25C14.138 16.25 14.25 16.138 14.25 16L14.25 8C14.25 7.862 14.138 7.75 14 7.75L10 7.75Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/reverse_1.svg` (viewBox `0 0 24 24`)
const OPS_TL_REVERSE: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M11.95 4.928C15.325 4.927 18.231 7.312 18.889 10.622C19.547 13.933 17.774 17.247 14.655 18.537C11.536 19.827 7.94 18.733 6.067 15.925L5.825 15.537L5.791 15.469C5.638 15.119 5.772 14.71 6.102 14.519C6.432 14.327 6.854 14.415 7.081 14.722L7.124 14.786L7.314 15.092C8.789 17.306 11.623 18.17 14.082 17.154C16.541 16.137 17.939 13.525 17.42 10.916C16.902 8.306 14.611 6.427 11.951 6.428C9.807 6.428 7.853 7.657 6.925 9.59L8.265 9.231C8.665 9.124 9.077 9.361 9.184 9.761C9.291 10.161 9.054 10.573 8.654 10.68L5.977 11.397L5.882 11.417C5.407 11.492 4.953 11.197 4.828 10.733L4.11 8.06C4.002 7.66 4.24 7.248 4.64 7.14C5.04 7.032 5.452 7.27 5.56 7.67L5.789 8.528C7.042 6.304 9.396 4.928 11.949 4.928ZM10.583 10.37C10.583 10.191 10.679 10.025 10.834 9.936C10.989 9.847 11.18 9.848 11.335 9.938L14.128 11.568C14.282 11.658 14.376 11.822 14.376 12C14.376 12.178 14.282 12.342 14.128 12.432L11.335 14.062C11.18 14.152 10.989 14.153 10.834 14.064C10.679 13.975 10.583 13.809 10.583 13.63L10.583 10.37Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/mirror_1.svg` (viewBox `0 0 24 24`)
const OPS_TL_MIRROR: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M8.921 5.493C9.539 4.411 11.251 4.828 11.251 6.126L11.251 15.848C11.251 16.745 10.573 17.497 9.681 17.589L9.501 17.598L6.064 17.598C5.468 17.598 4.912 17.294 4.591 16.792C4.269 16.289 4.226 15.658 4.475 15.116L8.865 5.603L8.921 5.493ZM12.751 6.126C12.751 4.828 14.462 4.411 15.08 5.493L15.135 5.603L19.525 15.116C19.775 15.658 19.732 16.289 19.41 16.792C19.089 17.294 18.534 17.599 17.937 17.599L14.499 17.598L14.321 17.589C13.429 17.496 12.751 16.745 12.751 15.848L12.751 6.126ZM5.836 15.744C5.8 15.822 5.806 15.912 5.853 15.984C5.899 16.056 5.978 16.099 6.064 16.099L9.5 16.098L9.551 16.093C9.667 16.069 9.751 15.967 9.751 15.848L9.751 7.263L5.836 15.744ZM14.25 15.848C14.25 15.968 14.336 16.069 14.45 16.093L14.5 16.098L17.937 16.098C18.022 16.098 18.101 16.055 18.147 15.983C18.193 15.911 18.199 15.821 18.164 15.744L14.25 7.263L14.25 15.848Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/rotate_1.svg` (viewBox `0 0 24 24`)
const OPS_TL_ROTATE: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M10.762 18.894L8.507 16.639L8.507 17.657C8.507 18.071 8.171 18.407 7.757 18.407C7.343 18.407 7.007 18.071 7.007 17.657L7.007 14.828L7.011 14.751C7.05 14.369 7.373 14.078 7.757 14.078L10.586 14.078L10.662 14.082C11.044 14.122 11.335 14.444 11.335 14.828C11.335 15.212 11.044 15.534 10.662 15.574L10.586 15.578L9.568 15.578L11.823 17.833C11.87 17.88 11.934 17.906 12 17.906C12.066 17.906 12.13 17.88 12.177 17.833L17.834 12.176C18.022 11.981 18.301 11.903 18.563 11.972C18.826 12.041 19.03 12.245 19.099 12.508C19.167 12.77 19.089 13.049 18.894 13.237L13.237 18.894C12.909 19.222 12.464 19.407 11.999 19.407C11.535 19.407 11.09 19.222 10.762 18.894ZM12.177 6.166C12.13 6.119 12.066 6.093 12 6.093C11.934 6.093 11.87 6.119 11.823 6.166L6.166 11.823C5.87 12.098 5.41 12.09 5.124 11.805C4.839 11.519 4.831 11.059 5.106 10.763L10.762 5.105C11.09 4.777 11.535 4.592 12 4.592C12.464 4.592 12.909 4.777 13.237 5.105L15.493 7.361L15.493 6.343C15.493 5.929 15.829 5.593 16.243 5.593C16.657 5.593 16.993 5.929 16.993 6.343L16.993 9.17C16.993 9.555 16.702 9.878 16.319 9.917L16.243 9.92L13.414 9.92L13.338 9.917C12.954 9.88 12.66 9.557 12.66 9.171C12.66 8.784 12.954 8.461 13.338 8.424L13.414 8.42L14.432 8.42L12.177 6.165Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/split_scenes2.svg` (viewBox `0 0 24 24`)
const OPS_TL_SPLIT_SCENES: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M12 5.25C12.414 5.25 12.75 5.586 12.75 6L12.75 18C12.75 18.414 12.414 18.75 12 18.75C11.586 18.75 11.25 18.414 11.25 18L11.25 16.75L7 16.75C6.034 16.75 5.25 15.966 5.25 15L5.25 9C5.25 8.033 6.034 7.25 7 7.25L11.25 7.25L11.25 6C11.25 5.586 11.586 5.25 12 5.25ZM18 11.032C18.414 11.032 18.75 11.368 18.75 11.782L18.75 15C18.75 15.966 17.966 16.75 17 16.75L15.5 16.75C15.086 16.75 14.75 16.414 14.75 16C14.75 15.586 15.086 15.25 15.5 15.25L17 15.25C17.138 15.25 17.25 15.138 17.25 15L17.25 11.782C17.25 11.368 17.586 11.032 18 11.032ZM17.376 3.569C17.406 3.488 17.484 3.434 17.57 3.434C17.656 3.434 17.734 3.488 17.764 3.569L18.067 4.389C18.318 5.067 18.853 5.603 19.531 5.854L20.351 6.157C20.531 6.224 20.531 6.478 20.351 6.545L19.531 6.849C18.853 7.1 18.318 7.635 18.067 8.313L17.764 9.133C17.734 9.214 17.656 9.268 17.57 9.268C17.484 9.268 17.406 9.214 17.376 9.133L17.072 8.313C16.821 7.635 16.286 7.1 15.608 6.849L14.788 6.545C14.707 6.515 14.653 6.437 14.653 6.351C14.653 6.265 14.707 6.187 14.788 6.157L15.608 5.854C16.286 5.603 16.821 5.068 17.072 4.39L17.376 3.57Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/auto_removal2.svg` (viewBox `0 0 24 24`)
const OPS_TL_AUTO_REMOVAL: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M6.967 16.2C6.894 16.45 6.856 16.709 6.856 16.969C6.856 17.564 7.256 18.064 7.8 18.221L7.8 18.999L5.98 18.999C5.436 18.988 5 18.544 5 18L5 16.2L6.967 16.2ZM19 18C19 18.544 18.564 18.988 18.02 18.999L16.2 18.999L16.2 18.221C16.745 18.064 17.145 17.563 17.145 16.969C17.145 16.701 17.104 16.444 17.032 16.199L19 16.199L19 18ZM13.4 13.398L16.2 13.398L16.2 14.9C15.702 14.466 15.064 14.226 14.403 14.227L13.4 14.227L13.4 13.399L10.6 13.399L10.6 12.353C11.458 12.882 12.542 12.882 13.4 12.352L13.4 13.398ZM10.6 14.227L9.599 14.227C8.938 14.226 8.3 14.465 7.802 14.899L7.802 13.399L10.602 13.399L10.602 14.227ZM7.8 13.399L5 13.399L5 10.599L7.8 10.599L7.8 13.399ZM19 13.399L16.2 13.399L16.2 10.599L19 10.599L19 13.399ZM13.054 10.599C12.854 10.997 12.446 11.248 12 11.248C11.554 11.248 11.146 10.997 10.946 10.599L13.054 10.599ZM16.2 7.8L16.2 10.6L14.628 10.6C14.849 9.507 14.37 8.392 13.425 7.8L16.199 7.8ZM10.575 7.8C9.63 8.391 9.15 9.507 9.371 10.6L7.8 10.6L7.801 7.8L10.575 7.8ZM7.8 7.8L4.999 7.8L4.999 6C5 5.448 5.45 5 6 5L7.8 5L7.801 7.8ZM13.4 7.785C12.542 7.255 11.458 7.255 10.6 7.785L10.6 5L13.4 5L13.4 7.784Z", color: rgba(0xFF, 0xFF, 0xFF, 0x33) },
    DrawOp::FillNonZero { path: "M14.03 14.25C15.762 14.251 17.166 15.654 17.167 17.386C17.167 17.911 16.742 18.336 16.217 18.336L7.784 18.336C7.259 18.336 6.834 17.911 6.834 17.386C6.835 15.654 8.238 14.251 9.97 14.25L14.03 14.25ZM12 7.342C12.966 7.342 13.859 7.857 14.342 8.694C14.825 9.531 14.825 10.562 14.342 11.399C13.859 12.236 12.966 12.751 12 12.751C10.506 12.751 9.296 11.54 9.296 10.046C9.296 8.553 10.506 7.342 12 7.342ZM17.447 3.612C17.477 3.528 17.557 3.472 17.646 3.472C17.736 3.472 17.816 3.528 17.846 3.612L18.158 4.456C18.417 5.153 18.967 5.703 19.664 5.961L20.508 6.274C20.591 6.305 20.645 6.385 20.645 6.473C20.645 6.561 20.591 6.641 20.508 6.672L19.664 6.985C18.966 7.243 18.416 7.793 18.158 8.491L17.846 9.334C17.816 9.418 17.736 9.474 17.646 9.474C17.557 9.474 17.477 9.418 17.447 9.334L17.135 8.491C16.877 7.793 16.327 7.243 15.629 6.985L14.785 6.672C14.702 6.641 14.646 6.562 14.646 6.473C14.646 6.384 14.702 6.305 14.785 6.274L15.629 5.961C16.326 5.703 16.876 5.153 17.135 4.456L17.447 3.612Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/auto_removal_on2.svg` (viewBox `0 0 24 24`)
const OPS_TL_AUTO_REMOVAL_ON: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M4 0L20 0C22.209 0 24 1.791 24 4L24 20C24 22.209 22.209 24 20 24L4 24C1.791 24 0 22.209 0 20L0 4C0 1.791 1.791 0 4 0Z", color: Color32::from_rgb(0x1B, 0x1B, 0x1C) },
    DrawOp::FillNonZero { path: "M6.967 16.2C6.894 16.45 6.856 16.709 6.856 16.969C6.856 17.564 7.256 18.064 7.8 18.221L7.8 18.999L5.98 18.999C5.436 18.988 5 18.544 5 18L5 16.2L6.967 16.2ZM19 18C19 18.544 18.564 18.988 18.02 18.999L16.2 18.999L16.2 18.221C16.745 18.064 17.145 17.563 17.145 16.969C17.145 16.701 17.104 16.444 17.032 16.199L19 16.199L19 18ZM13.4 13.398L16.2 13.398L16.2 14.9C15.702 14.466 15.064 14.226 14.403 14.227L13.4 14.227L13.4 13.399L10.6 13.399L10.6 12.353C11.458 12.882 12.542 12.882 13.4 12.352L13.4 13.398ZM10.6 14.227L9.599 14.227C8.938 14.226 8.3 14.465 7.802 14.899L7.802 13.399L10.602 13.399L10.602 14.227ZM7.8 13.399L5 13.399L5 10.599L7.8 10.599L7.8 13.399ZM19 13.399L16.2 13.399L16.2 10.599L19 10.599L19 13.399ZM13.054 10.599C12.854 10.997 12.446 11.248 12 11.248C11.554 11.248 11.146 10.997 10.946 10.599L13.054 10.599ZM16.2 7.8L16.2 10.6L14.628 10.6C14.849 9.507 14.37 8.392 13.425 7.8L16.199 7.8ZM10.575 7.8C9.63 8.391 9.15 9.507 9.371 10.6L7.8 10.6L7.801 7.8L10.575 7.8ZM7.8 7.8L4.999 7.8L4.999 6C5 5.448 5.45 5 6 5L7.8 5L7.801 7.8ZM13.4 7.785C12.542 7.255 11.458 7.255 10.6 7.785L10.6 5L13.4 5L13.4 7.784Z", color: rgba(0x00, 0xC1, 0xCD, 0x66) },
    DrawOp::FillNonZero { path: "M14.03 14.25C15.762 14.251 17.166 15.654 17.167 17.386C17.167 17.911 16.742 18.336 16.217 18.336L7.784 18.336C7.259 18.336 6.834 17.911 6.834 17.386C6.835 15.654 8.238 14.251 9.97 14.25L14.03 14.25ZM12 7.342C12.966 7.342 13.859 7.857 14.342 8.694C14.825 9.531 14.825 10.562 14.342 11.399C13.859 12.236 12.966 12.751 12 12.751C10.506 12.751 9.296 11.54 9.296 10.046C9.296 8.553 10.506 7.342 12 7.342ZM17.447 3.612C17.477 3.528 17.557 3.472 17.646 3.472C17.736 3.472 17.816 3.528 17.846 3.612L18.158 4.456C18.417 5.153 18.967 5.703 19.664 5.961L20.508 6.274C20.591 6.305 20.645 6.385 20.645 6.473C20.645 6.561 20.591 6.641 20.508 6.672L19.664 6.985C18.966 7.243 18.416 7.793 18.158 8.491L17.846 9.334C17.816 9.418 17.736 9.474 17.646 9.474C17.557 9.474 17.477 9.418 17.447 9.334L17.135 8.491C16.877 7.793 16.327 7.243 15.629 6.985L14.785 6.672C14.702 6.641 14.646 6.562 14.646 6.473C14.646 6.384 14.702 6.305 14.785 6.274L15.629 5.961C16.326 5.703 16.876 5.153 17.135 4.456L17.447 3.612Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/auto_adjust2.svg` (viewBox `0 0 24 24`)
const OPS_TL_AUTO_ADJUST: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M16.367 14.285C16.391 14.223 16.45 14.182 16.517 14.182C16.583 14.182 16.642 14.223 16.666 14.285L16.9 14.918C17.094 15.441 17.507 15.854 18.03 16.048L18.663 16.282C18.726 16.305 18.767 16.365 18.767 16.432C18.767 16.499 18.726 16.559 18.663 16.582L18.03 16.815C17.507 17.009 17.094 17.422 16.9 17.945L16.666 18.578C16.643 18.641 16.583 18.682 16.516 18.682C16.449 18.682 16.389 18.641 16.366 18.578L16.132 17.945C15.938 17.421 15.526 17.009 15.002 16.815L14.37 16.581C14.308 16.557 14.267 16.498 14.267 16.431C14.267 16.365 14.308 16.306 14.37 16.282L15.003 16.048C15.526 15.854 15.939 15.441 16.133 14.918L16.367 14.285ZM13.22 7.134C13.904 6.45 15.012 6.45 15.696 7.134L16.741 8.18L16.861 8.312C17.421 8.999 17.381 10.014 16.741 10.654L9.373 18.023C8.689 18.707 7.581 18.707 6.897 18.023L5.852 16.977C5.169 16.294 5.169 15.186 5.852 14.503L13.22 7.133ZM14.634 8.194C14.536 8.097 14.379 8.097 14.281 8.194L12.156 10.319L13.556 11.719L15.68 9.594C15.765 9.51 15.779 9.378 15.713 9.278L15.68 9.24L14.634 8.194ZM6.201 3.614C6.232 3.531 6.311 3.475 6.4 3.475C6.489 3.475 6.568 3.531 6.599 3.614L6.911 4.457C7.17 5.155 7.72 5.705 8.418 5.963L9.261 6.275C9.344 6.306 9.399 6.386 9.399 6.475C9.399 6.563 9.344 6.643 9.261 6.674L8.418 6.986C7.72 7.244 7.17 7.794 6.911 8.492L6.599 9.336C6.568 9.419 6.489 9.475 6.4 9.475C6.311 9.475 6.232 9.419 6.201 9.336L5.888 8.492C5.63 7.794 5.08 7.244 4.382 6.986L3.539 6.674C3.455 6.644 3.399 6.564 3.399 6.475C3.399 6.385 3.455 6.305 3.539 6.275L4.382 5.963C5.08 5.705 5.631 5.155 5.89 4.457L6.203 3.613ZM18.37 3.567C18.391 3.512 18.444 3.475 18.503 3.475C18.562 3.475 18.615 3.512 18.636 3.567L18.846 4.132C19.018 4.599 19.386 4.967 19.853 5.14L20.418 5.349C20.473 5.37 20.51 5.423 20.51 5.482C20.51 5.541 20.473 5.594 20.418 5.615L19.853 5.825C19.386 5.997 19.018 6.365 18.845 6.832L18.636 7.396C18.615 7.451 18.562 7.488 18.503 7.488C18.444 7.488 18.391 7.451 18.37 7.396L18.16 6.832C17.987 6.365 17.62 5.997 17.153 5.824L16.588 5.615C16.533 5.594 16.496 5.541 16.496 5.482C16.496 5.423 16.533 5.37 16.588 5.349L17.153 5.139C17.62 4.967 17.988 4.599 18.161 4.132L18.37 3.567Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/auto_adjust_on2.svg` (viewBox `0 0 24 24`)
const OPS_TL_AUTO_ADJUST_ON: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M4 0L20 0C22.209 0 24 1.791 24 4L24 20C24 22.209 22.209 24 20 24L4 24C1.791 24 0 22.209 0 20L0 4C0 1.791 1.791 0 4 0Z", color: Color32::from_rgb(0x1B, 0x1B, 0x1C) },
    DrawOp::FillNonZero { path: "M16.367 14.285C16.391 14.223 16.45 14.182 16.517 14.182C16.583 14.182 16.642 14.223 16.666 14.285L16.9 14.918C17.094 15.441 17.507 15.854 18.03 16.048L18.663 16.282C18.726 16.305 18.767 16.365 18.767 16.432C18.767 16.499 18.726 16.559 18.663 16.582L18.03 16.815C17.507 17.009 17.094 17.422 16.9 17.945L16.666 18.578C16.643 18.641 16.583 18.682 16.516 18.682C16.449 18.682 16.389 18.641 16.366 18.578L16.132 17.945C15.938 17.421 15.526 17.009 15.002 16.815L14.37 16.581C14.308 16.557 14.267 16.498 14.267 16.431C14.267 16.365 14.308 16.306 14.37 16.282L15.003 16.048C15.526 15.854 15.939 15.441 16.133 14.918L16.367 14.285ZM13.22 7.134C13.904 6.45 15.012 6.45 15.696 7.134L16.741 8.18L16.861 8.312C17.421 8.999 17.381 10.014 16.741 10.654L9.373 18.023C8.689 18.707 7.581 18.707 6.897 18.023L5.852 16.977C5.169 16.294 5.169 15.186 5.852 14.503L13.22 7.133ZM14.634 8.194C14.536 8.097 14.379 8.097 14.281 8.194L12.156 10.319L13.556 11.719L15.68 9.594C15.765 9.51 15.779 9.378 15.713 9.278L15.68 9.24L14.634 8.194ZM6.201 3.614C6.232 3.531 6.311 3.475 6.4 3.475C6.489 3.475 6.568 3.531 6.599 3.614L6.911 4.457C7.17 5.155 7.72 5.705 8.418 5.963L9.261 6.275C9.344 6.306 9.399 6.386 9.399 6.475C9.399 6.563 9.344 6.643 9.261 6.674L8.418 6.986C7.72 7.244 7.17 7.794 6.911 8.492L6.599 9.336C6.568 9.419 6.489 9.475 6.4 9.475C6.311 9.475 6.232 9.419 6.201 9.336L5.888 8.492C5.63 7.794 5.08 7.244 4.382 6.986L3.539 6.674C3.455 6.644 3.399 6.564 3.399 6.475C3.399 6.385 3.455 6.305 3.539 6.275L4.382 5.963C5.08 5.705 5.631 5.155 5.89 4.457L6.203 3.613ZM18.37 3.567C18.391 3.512 18.444 3.475 18.503 3.475C18.562 3.475 18.615 3.512 18.636 3.567L18.846 4.132C19.018 4.599 19.386 4.967 19.853 5.14L20.418 5.349C20.473 5.37 20.51 5.423 20.51 5.482C20.51 5.541 20.473 5.594 20.418 5.615L19.853 5.825C19.386 5.997 19.018 6.365 18.845 6.832L18.636 7.396C18.615 7.451 18.562 7.488 18.503 7.488C18.444 7.488 18.391 7.451 18.37 7.396L18.16 6.832C17.987 6.365 17.62 5.997 17.153 5.824L16.588 5.615C16.533 5.594 16.496 5.541 16.496 5.482C16.496 5.423 16.533 5.37 16.588 5.349L17.153 5.139C17.62 4.967 17.988 4.599 18.161 4.132L18.37 3.567Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/enhance_quality_tools2.svg` (viewBox `0 0 24 24`)
const OPS_TL_ENHANCE_VISUALS: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M22 21.467L22 19.287C22 19.071 21.87 18.877 21.671 18.794C21.472 18.712 21.242 18.757 21.09 18.91L18.91 21.09C18.757 21.243 18.712 21.472 18.795 21.671C18.877 21.871 19.072 22 19.288 22L21.467 22C21.608 22 21.744 21.944 21.844 21.844C21.944 21.744 22 21.608 22 21.467Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
    DrawOp::FillNonZero { path: "M17.2 6C17.677 6 18.135 6.19 18.473 6.527C18.81 6.865 19 7.323 19 7.8L19 16.2C19 16.677 18.81 17.135 18.473 17.473C18.135 17.81 17.677 18 17.2 18L6.8 18C6.323 18 5.865 17.81 5.527 17.473C5.19 17.135 5 16.677 5 16.2L5 7.8C5 6.806 5.806 6 6.8 6L17.2 6ZM10.75 8.451C10.538 8.451 10.334 8.535 10.184 8.685C10.034 8.835 9.95 9.039 9.95 9.251L9.95 11.386L8.55 11.386L8.55 9.25C8.55 8.808 8.192 8.45 7.75 8.45C7.308 8.45 6.95 8.808 6.95 9.25L6.95 15.12L6.955 15.201C6.996 15.61 7.34 15.921 7.751 15.921C8.162 15.921 8.506 15.61 8.547 15.201L8.551 15.121L8.551 12.984L9.951 12.984L9.951 15.12L9.954 15.201C9.995 15.61 10.339 15.921 10.75 15.921C11.161 15.921 11.505 15.61 11.546 15.201L11.55 15.119L11.55 9.25C11.549 8.809 11.191 8.451 10.75 8.451ZM13.502 8.451C13.061 8.452 12.703 8.81 12.702 9.251L12.702 15.121C12.702 15.333 12.786 15.537 12.936 15.687C13.086 15.837 13.29 15.921 13.502 15.921L14.066 15.921C16.095 15.874 17.716 14.216 17.716 12.186C17.716 10.156 16.095 8.498 14.066 8.451L13.502 8.451ZM14.302 10.065C15.38 10.189 16.193 11.101 16.193 12.186C16.193 13.271 15.38 14.183 14.302 14.307L14.302 10.065Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/enhance_quality_tools_on2.svg` (viewBox `0 0 24 24`)
const OPS_TL_ENHANCE_VISUALS_ON: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M4 0L20 0C22.209 0 24 1.791 24 4L24 20C24 22.209 22.209 24 20 24L4 24C1.791 24 0 22.209 0 20L0 4C0 1.791 1.791 0 4 0Z", color: Color32::from_rgb(0x1B, 0x1B, 0x1C) },
    DrawOp::FillNonZero { path: "M22 21.467L22 19.287C22 19.071 21.87 18.877 21.671 18.794C21.472 18.712 21.242 18.757 21.09 18.91L18.91 21.09C18.757 21.243 18.712 21.472 18.795 21.671C18.877 21.871 19.072 22 19.288 22L21.467 22C21.608 22 21.744 21.944 21.844 21.844C21.944 21.744 22 21.608 22 21.467Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
    DrawOp::FillNonZero { path: "M17.2 6C17.677 6 18.135 6.19 18.473 6.527C18.81 6.865 19 7.323 19 7.8L19 16.2C19 16.677 18.81 17.135 18.473 17.473C18.135 17.81 17.677 18 17.2 18L6.8 18C6.323 18 5.865 17.81 5.527 17.473C5.19 17.135 5 16.677 5 16.2L5 7.8C5 6.806 5.806 6 6.8 6L17.2 6ZM10.75 8.451C10.538 8.451 10.334 8.535 10.184 8.685C10.034 8.835 9.95 9.039 9.95 9.251L9.95 11.386L8.55 11.386L8.55 9.25C8.55 8.808 8.192 8.45 7.75 8.45C7.308 8.45 6.95 8.808 6.95 9.25L6.95 15.12L6.955 15.201C6.996 15.61 7.34 15.921 7.751 15.921C8.162 15.921 8.506 15.61 8.547 15.201L8.551 15.121L8.551 12.984L9.951 12.984L9.951 15.12L9.954 15.201C9.995 15.61 10.339 15.921 10.75 15.921C11.161 15.921 11.505 15.61 11.546 15.201L11.55 15.119L11.55 9.25C11.549 8.809 11.191 8.451 10.75 8.451ZM13.502 8.451C13.061 8.452 12.703 8.81 12.702 9.251L12.702 15.121C12.702 15.333 12.786 15.537 12.936 15.687C13.086 15.837 13.29 15.921 13.502 15.921L14.066 15.921C16.095 15.874 17.716 14.216 17.716 12.186C17.716 10.156 16.095 8.498 14.066 8.451L13.502 8.451ZM14.302 10.065C15.38 10.189 16.193 11.101 16.193 12.186C16.193 13.271 15.38 14.183 14.302 14.307L14.302 10.065Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/extract_audio2.svg` (viewBox `0 0 24 24`)
const OPS_TL_EXTRACT_AUDIO: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M22 21.467L22 19.287C22 19.071 21.87 18.877 21.671 18.794C21.472 18.712 21.242 18.757 21.09 18.91L18.91 21.09C18.757 21.243 18.712 21.472 18.795 21.671C18.877 21.871 19.072 22 19.288 22L21.467 22C21.608 22 21.744 21.944 21.844 21.844C21.944 21.744 22 21.608 22 21.467Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
    DrawOp::FillNonZero { path: "M12.614 7.505L12.615 7.565L12.62 7.655L12.625 7.715L12.653 7.907C12.846 8.87 13.691 9.563 14.673 9.563L14.871 9.555C15.115 9.531 15.346 9.462 15.558 9.361L15.562 9.42L15.565 9.48L15.595 9.672C15.782 10.617 16.463 11.328 17.615 11.328C18.344 11.328 18.779 11.121 19 10.968L19 16.2C19 16.677 18.81 17.135 18.473 17.473C18.135 17.81 17.677 18 17.2 18L6.8 18C6.323 18 5.865 17.81 5.527 17.473C5.19 17.135 5 16.677 5 16.2L5 7.8C5 6.806 5.806 6 6.8 6L12.614 6L12.614 7.505ZM10.939 10.048C10.746 9.936 10.507 9.935 10.313 10.047C10.12 10.158 10 10.364 10 10.588L10 14.245C10 14.727 10.523 15.028 10.94 14.785L14.074 12.956C14.266 12.844 14.384 12.639 14.384 12.416C14.384 12.194 14.266 11.989 14.074 11.877L10.94 10.047ZM17.689 4.25C18.103 4.25 18.439 4.586 18.439 5L18.439 9L18.436 9.077C18.399 9.461 18.076 9.755 17.69 9.755C17.303 9.755 16.98 9.461 16.943 9.077L16.94 9L16.94 5C16.94 4.586 17.276 4.25 17.69 4.25ZM15.189 5.75C15.603 5.75 15.939 6.086 15.939 6.5L15.939 7.5L15.935 7.577C15.895 7.959 15.573 8.25 15.189 8.25C14.805 8.25 14.483 7.959 14.443 7.577L14.44 7.5L14.44 6.5C14.44 6.086 14.776 5.75 15.19 5.75ZM20.189 5.75C20.603 5.75 20.939 6.086 20.939 6.5L20.939 7.5L20.936 7.577C20.899 7.961 20.576 8.255 20.19 8.255C19.803 8.255 19.48 7.961 19.443 7.577L19.44 7.5L19.44 6.5C19.44 6.086 19.776 5.75 20.19 5.75Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/extract_audio_on2.svg` (viewBox `0 0 24 24`)
const OPS_TL_EXTRACT_AUDIO_ON: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M4 0L20 0C22.209 0 24 1.791 24 4L24 20C24 22.209 22.209 24 20 24L4 24C1.791 24 0 22.209 0 20L0 4C0 1.791 1.791 0 4 0Z", color: Color32::from_rgb(0x1B, 0x1B, 0x1C) },
    DrawOp::FillNonZero { path: "M22 21.467L22 19.287C22 19.071 21.87 18.877 21.671 18.794C21.472 18.712 21.242 18.757 21.09 18.91L18.91 21.09C18.757 21.243 18.712 21.472 18.795 21.671C18.877 21.871 19.072 22 19.288 22L21.467 22C21.608 22 21.744 21.944 21.844 21.844C21.944 21.744 22 21.608 22 21.467Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
    DrawOp::FillNonZero { path: "M12.614 7.505L12.615 7.565L12.62 7.655L12.625 7.715L12.653 7.907C12.846 8.87 13.691 9.563 14.673 9.563L14.871 9.555C15.115 9.531 15.346 9.462 15.558 9.361L15.562 9.42L15.565 9.48L15.595 9.672C15.782 10.617 16.463 11.328 17.615 11.328C18.344 11.328 18.779 11.121 19 10.968L19 16.2C19 16.677 18.81 17.135 18.473 17.473C18.135 17.81 17.677 18 17.2 18L6.8 18C6.323 18 5.865 17.81 5.527 17.473C5.19 17.135 5 16.677 5 16.2L5 7.8C5 6.806 5.806 6 6.8 6L12.614 6L12.614 7.505ZM10.939 10.048C10.746 9.936 10.507 9.935 10.313 10.047C10.12 10.158 10 10.364 10 10.588L10 14.245C10 14.727 10.523 15.028 10.94 14.785L14.074 12.956C14.266 12.844 14.384 12.639 14.384 12.416C14.384 12.194 14.266 11.989 14.074 11.877L10.94 10.047ZM17.689 4.25C18.103 4.25 18.439 4.586 18.439 5L18.439 9L18.436 9.077C18.399 9.461 18.076 9.755 17.69 9.755C17.303 9.755 16.98 9.461 16.943 9.077L16.94 9L16.94 5C16.94 4.586 17.276 4.25 17.69 4.25ZM15.189 5.75C15.603 5.75 15.939 6.086 15.939 6.5L15.939 7.5L15.935 7.577C15.895 7.959 15.573 8.25 15.189 8.25C14.805 8.25 14.483 7.959 14.443 7.577L14.44 7.5L14.44 6.5C14.44 6.086 14.776 5.75 15.19 5.75ZM20.189 5.75C20.603 5.75 20.939 6.086 20.939 6.5L20.939 7.5L20.936 7.577C20.899 7.961 20.576 8.255 20.19 8.255C19.803 8.255 19.48 7.961 19.443 7.577L19.44 7.5L19.44 6.5C19.44 6.086 19.776 5.75 20.19 5.75Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/enhance_audio2.svg` (viewBox `0 0 24 24`)
const OPS_TL_ENHANCE_AUDIO: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M22 21.467L22 19.287C22 19.071 21.87 18.877 21.671 18.794C21.472 18.712 21.242 18.757 21.09 18.91L18.91 21.09C18.757 21.243 18.712 21.472 18.795 21.671C18.877 21.871 19.072 22 19.288 22L21.467 22C21.608 22 21.744 21.944 21.844 21.844C21.944 21.744 22 21.608 22 21.467Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
    DrawOp::FillNonZero { path: "M11.98 5.25C12.394 5.25 12.73 5.586 12.73 6L12.73 18C12.73 18.414 12.394 18.75 11.98 18.75C11.566 18.75 11.23 18.414 11.23 18L11.23 6C11.23 5.586 11.566 5.25 11.98 5.25ZM8.98 8.25C9.394 8.25 9.73 8.586 9.73 9L9.73 15C9.73 15.414 9.394 15.75 8.98 15.75C8.566 15.75 8.23 15.414 8.23 15L8.23 9C8.23 8.586 8.566 8.25 8.98 8.25ZM14.98 9.783C15.394 9.783 15.73 10.119 15.73 10.533L15.73 15C15.73 15.414 15.394 15.75 14.98 15.75C14.566 15.75 14.23 15.414 14.23 15L14.23 10.533C14.23 10.119 14.566 9.783 14.98 9.783ZM5.98 10.75C6.394 10.75 6.73 11.086 6.73 11.5L6.73 12.5C6.73 12.914 6.394 13.25 5.98 13.25C5.566 13.25 5.23 12.914 5.23 12.5L5.23 11.5C5.23 11.086 5.566 10.75 5.98 10.75ZM17.98 10.75C18.394 10.75 18.73 11.086 18.73 11.5L18.73 12.5C18.73 12.914 18.394 13.25 17.98 13.25C17.566 13.25 17.23 12.914 17.23 12.5L17.23 11.5C17.23 11.086 17.566 10.75 17.98 10.75ZM17.377 3.57C17.407 3.489 17.485 3.435 17.571 3.435C17.657 3.435 17.735 3.489 17.765 3.57L18.068 4.39C18.319 5.068 18.854 5.603 19.532 5.854L20.352 6.157C20.532 6.224 20.532 6.478 20.352 6.545L19.532 6.849C18.854 7.1 18.319 7.635 18.068 8.313L17.765 9.133C17.735 9.214 17.657 9.268 17.571 9.268C17.485 9.268 17.407 9.214 17.377 9.133L17.073 8.313C16.822 7.635 16.288 7.101 15.61 6.85L14.79 6.546C14.709 6.516 14.655 6.438 14.655 6.352C14.655 6.266 14.709 6.188 14.79 6.158L15.61 5.855C16.288 5.604 16.823 5.069 17.074 4.391L17.378 3.571Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/enhance_audio_on2.svg` (viewBox `0 0 24 24`)
const OPS_TL_ENHANCE_AUDIO_ON: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M4 0L20 0C22.209 0 24 1.791 24 4L24 20C24 22.209 22.209 24 20 24L4 24C1.791 24 0 22.209 0 20L0 4C0 1.791 1.791 0 4 0Z", color: Color32::from_rgb(0x1B, 0x1B, 0x1C) },
    DrawOp::FillNonZero { path: "M22 21.467L22 19.287C22 19.071 21.87 18.877 21.671 18.794C21.472 18.712 21.242 18.757 21.09 18.91L18.91 21.09C18.757 21.243 18.712 21.472 18.795 21.671C18.877 21.871 19.072 22 19.288 22L21.467 22C21.608 22 21.744 21.944 21.844 21.844C21.944 21.744 22 21.608 22 21.467Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
    DrawOp::FillNonZero { path: "M11.98 5.25C12.394 5.25 12.73 5.586 12.73 6L12.73 18C12.73 18.414 12.394 18.75 11.98 18.75C11.566 18.75 11.23 18.414 11.23 18L11.23 6C11.23 5.586 11.566 5.25 11.98 5.25ZM8.98 8.25C9.394 8.25 9.73 8.586 9.73 9L9.73 15C9.73 15.414 9.394 15.75 8.98 15.75C8.566 15.75 8.23 15.414 8.23 15L8.23 9C8.23 8.586 8.566 8.25 8.98 8.25ZM14.98 9.783C15.394 9.783 15.73 10.119 15.73 10.533L15.73 15C15.73 15.414 15.394 15.75 14.98 15.75C14.566 15.75 14.23 15.414 14.23 15L14.23 10.533C14.23 10.119 14.566 9.783 14.98 9.783ZM5.98 10.75C6.394 10.75 6.73 11.086 6.73 11.5L6.73 12.5C6.73 12.914 6.394 13.25 5.98 13.25C5.566 13.25 5.23 12.914 5.23 12.5L5.23 11.5C5.23 11.086 5.566 10.75 5.98 10.75ZM17.98 10.75C18.394 10.75 18.73 11.086 18.73 11.5L18.73 12.5C18.73 12.914 18.394 13.25 17.98 13.25C17.566 13.25 17.23 12.914 17.23 12.5L17.23 11.5C17.23 11.086 17.566 10.75 17.98 10.75ZM17.377 3.57C17.407 3.489 17.485 3.435 17.571 3.435C17.657 3.435 17.735 3.489 17.765 3.57L18.068 4.39C18.319 5.068 18.854 5.603 19.532 5.854L20.352 6.157C20.532 6.224 20.532 6.478 20.352 6.545L19.532 6.849C18.854 7.1 18.319 7.635 18.068 8.313L17.765 9.133C17.735 9.214 17.657 9.268 17.571 9.268C17.485 9.268 17.407 9.214 17.377 9.133L17.073 8.313C16.822 7.635 16.288 7.101 15.61 6.85L14.79 6.546C14.709 6.516 14.655 6.438 14.655 6.352C14.655 6.266 14.709 6.188 14.79 6.158L15.61 5.855C16.288 5.604 16.823 5.069 17.074 4.391L17.378 3.571Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/enhance_quality2.svg` (viewBox `0 0 24 24`)
const OPS_TL_ENHANCE_QUALITY: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M17.2 6C17.677 6 18.135 6.19 18.473 6.527C18.81 6.865 19 7.323 19 7.8L19 16.2C19 16.677 18.81 17.135 18.473 17.473C18.135 17.81 17.677 18 17.2 18L6.8 18C6.323 18 5.865 17.81 5.527 17.473C5.19 17.135 5 16.677 5 16.2L5 7.8C5 6.806 5.806 6 6.8 6L17.2 6ZM10.75 8.451C10.538 8.451 10.334 8.535 10.184 8.685C10.034 8.835 9.95 9.039 9.95 9.251L9.95 11.386L8.55 11.386L8.55 9.25C8.55 8.808 8.192 8.45 7.75 8.45C7.308 8.45 6.95 8.808 6.95 9.25L6.95 15.12L6.955 15.201C6.996 15.61 7.34 15.921 7.751 15.921C8.162 15.921 8.506 15.61 8.547 15.201L8.551 15.121L8.551 12.984L9.951 12.984L9.951 15.12L9.954 15.201C9.995 15.61 10.339 15.921 10.75 15.921C11.161 15.921 11.505 15.61 11.546 15.201L11.55 15.119L11.55 9.25C11.549 8.809 11.191 8.451 10.75 8.451ZM13.502 8.451C13.061 8.452 12.703 8.81 12.702 9.251L12.702 15.121C12.702 15.333 12.786 15.537 12.936 15.687C13.086 15.837 13.29 15.921 13.502 15.921L14.066 15.921C16.095 15.874 17.716 14.216 17.716 12.186C17.716 10.156 16.095 8.498 14.066 8.451L13.502 8.451ZM14.302 10.065C15.38 10.189 16.193 11.101 16.193 12.186C16.193 13.271 15.38 14.183 14.302 14.307L14.302 10.065Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/enhance_quality_on2.svg` (viewBox `0 0 24 24`)
const OPS_TL_ENHANCE_QUALITY_ON: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M4 0L20 0C22.209 0 24 1.791 24 4L24 20C24 22.209 22.209 24 20 24L4 24C1.791 24 0 22.209 0 20L0 4C0 1.791 1.791 0 4 0Z", color: Color32::from_rgb(0x1B, 0x1B, 0x1C) },
    DrawOp::FillNonZero { path: "M17.2 6C17.677 6 18.135 6.19 18.473 6.527C18.81 6.865 19 7.323 19 7.8L19 16.2C19 16.677 18.81 17.135 18.473 17.473C18.135 17.81 17.677 18 17.2 18L6.8 18C6.323 18 5.865 17.81 5.527 17.473C5.19 17.135 5 16.677 5 16.2L5 7.8C5 6.806 5.806 6 6.8 6L17.2 6ZM10.75 8.451C10.538 8.451 10.334 8.535 10.184 8.685C10.034 8.835 9.95 9.039 9.95 9.251L9.95 11.386L8.55 11.386L8.55 9.25C8.55 8.808 8.192 8.45 7.75 8.45C7.308 8.45 6.95 8.808 6.95 9.25L6.95 15.12L6.955 15.201C6.996 15.61 7.34 15.921 7.751 15.921C8.162 15.921 8.506 15.61 8.547 15.201L8.551 15.121L8.551 12.984L9.951 12.984L9.951 15.12L9.954 15.201C9.995 15.61 10.339 15.921 10.75 15.921C11.161 15.921 11.505 15.61 11.546 15.201L11.55 15.119L11.55 9.25C11.549 8.809 11.191 8.451 10.75 8.451ZM13.502 8.451C13.061 8.452 12.703 8.81 12.702 9.251L12.702 15.121C12.702 15.333 12.786 15.537 12.936 15.687C13.086 15.837 13.29 15.921 13.502 15.921L14.066 15.921C16.095 15.874 17.716 14.216 17.716 12.186C17.716 10.156 16.095 8.498 14.066 8.451L13.502 8.451ZM14.302 10.065C15.38 10.189 16.193 11.101 16.193 12.186C16.193 13.271 15.38 14.183 14.302 14.307L14.302 10.065Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 10.1 REA SVG: `qrc:/TimeLine/resources/ToolBar/transcript2.svg` (viewBox `0 0 24 24`)
const OPS_TL_TRANSCRIPT: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M14.3936 11.6631C14.65 11.4539 15.0286 11.4919 15.2383 11.748L17 13.9014L18.7627 11.748C18.9725 11.4919 19.351 11.4545 19.6074 11.6641C19.8629 11.874 19.9007 12.2517 19.6914 12.5078L17.7754 14.8496L18.4648 15.6924C18.7455 15.5429 19.0661 15.458 19.4062 15.458L19.6113 15.4688C20.6219 15.5717 21.4111 16.4251 21.4111 17.4629L21.4004 17.668C21.2975 18.6784 20.4438 19.4675 19.4062 19.4678L19.2012 19.457C18.2579 19.3612 17.5082 18.6111 17.4121 17.668L17.4014 17.4629C17.4014 17.1358 17.4812 16.8275 17.6201 16.5547L17 15.7969L16.3809 16.5537C16.52 16.8266 16.5996 17.1356 16.5996 17.4629L16.5889 17.668C16.4859 18.6784 15.6323 19.4675 14.5947 19.4678L14.3896 19.457C13.4464 19.3612 12.6967 18.6112 12.6006 17.668L12.5898 17.4629C12.5899 16.3557 13.4875 15.458 14.5947 15.458L14.7998 15.4688C15.0629 15.4956 15.3112 15.5738 15.5342 15.6924L16.2246 14.8496L14.3086 12.5078C14.0991 12.2514 14.1372 11.8728 14.3936 11.6631ZM14.5947 16.6582C14.1503 16.6582 13.7901 17.0184 13.79 17.4629C13.7903 17.9071 14.1504 18.2676 14.5947 18.2676C15.0388 18.2673 15.3991 17.907 15.3994 17.4629C15.3994 17.0186 15.039 16.6585 14.5947 16.6582ZM19.4062 16.6582C18.9618 16.6582 18.6016 17.0184 18.6016 17.4629C18.6019 17.9071 18.962 18.2676 19.4062 18.2676C19.8503 18.2673 20.2106 17.907 20.2109 17.4629C20.2109 17.0186 19.8505 16.6585 19.4062 16.6582ZM17.2002 5C18.1942 5.00011 18.9999 5.80585 19 6.7998V9.94727C18.6027 10.0407 18.2323 10.2586 17.957 10.5977L17.0146 11.7432L16.0713 10.5977C15.3977 9.78964 14.185 9.66449 13.3672 10.3379C12.5493 11.0114 12.4243 12.224 13.0977 13.042L14.1084 14.2842C12.585 14.4104 11.3486 15.53 11.0625 17H6.7998C5.80585 16.9999 5.00011 16.1942 5 15.2002V6.7998C5.00011 5.80585 5.80585 5.00011 6.7998 5H17.2002ZM8.12988 10.7002C7.63296 10.7002 7.22971 11.1027 7.22949 11.5996C7.2295 12.0967 7.63283 12.5 8.12988 12.5H10.1299C10.6265 12.4995 11.0293 12.0964 11.0293 11.5996C11.0291 11.103 10.6264 10.7007 10.1299 10.7002H8.12988ZM8 7.09961C7.50295 7.09961 7.09961 7.50295 7.09961 8C7.09961 8.49705 7.50295 8.90039 8 8.90039H16C16.4971 8.90039 16.9004 8.49705 16.9004 8C16.9004 7.50295 16.4971 7.09961 16 7.09961H8Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 10.1 REA SVG: `qrc:/TimeLine/resources/ToolBar/transcript_on2.svg` (viewBox `0 0 24 24`)
const OPS_TL_TRANSCRIPT_ON: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M4 0L20 0C22.209 0 24 1.791 24 4L24 20C24 22.209 22.209 24 20 24L4 24C1.791 24 0 22.209 0 20L0 4C0 1.791 1.791 0 4 0Z", color: Color32::from_rgb(0x1B, 0x1B, 0x1C) },
    DrawOp::FillNonZero { path: "M14.3936 11.6631C14.65 11.4539 15.0286 11.4919 15.2383 11.748L17 13.9014L18.7627 11.748C18.9725 11.4919 19.351 11.4545 19.6074 11.6641C19.8629 11.874 19.9007 12.2517 19.6914 12.5078L17.7754 14.8496L18.4648 15.6924C18.7455 15.5429 19.0661 15.458 19.4062 15.458L19.6113 15.4688C20.6219 15.5717 21.4111 16.4251 21.4111 17.4629L21.4004 17.668C21.2975 18.6784 20.4438 19.4675 19.4062 19.4678L19.2012 19.457C18.2579 19.3612 17.5082 18.6111 17.4121 17.668L17.4014 17.4629C17.4014 17.1358 17.4812 16.8275 17.6201 16.5547L17 15.7969L16.3809 16.5537C16.52 16.8266 16.5996 17.1356 16.5996 17.4629L16.5889 17.668C16.4859 18.6784 15.6323 19.4675 14.5947 19.4678L14.3896 19.457C13.4464 19.3612 12.6967 18.6112 12.6006 17.668L12.5898 17.4629C12.5899 16.3557 13.4875 15.458 14.5947 15.458L14.7998 15.4688C15.0629 15.4956 15.3112 15.5738 15.5342 15.6924L16.2246 14.8496L14.3086 12.5078C14.0991 12.2514 14.1372 11.8728 14.3936 11.6631ZM14.5947 16.6582C14.1503 16.6582 13.7901 17.0184 13.79 17.4629C13.7903 17.9071 14.1504 18.2676 14.5947 18.2676C15.0388 18.2673 15.3991 17.907 15.3994 17.4629C15.3994 17.0186 15.039 16.6585 14.5947 16.6582ZM19.4062 16.6582C18.9618 16.6582 18.6016 17.0184 18.6016 17.4629C18.6019 17.9071 18.962 18.2676 19.4062 18.2676C19.8503 18.2673 20.2106 17.907 20.2109 17.4629C20.2109 17.0186 19.8505 16.6585 19.4062 16.6582ZM17.2002 5C18.1942 5.00011 18.9999 5.80585 19 6.7998V9.94727C18.6027 10.0407 18.2323 10.2586 17.957 10.5977L17.0146 11.7432L16.0713 10.5977C15.3977 9.78964 14.185 9.66449 13.3672 10.3379C12.5493 11.0114 12.4243 12.224 13.0977 13.042L14.1084 14.2842C12.585 14.4104 11.3486 15.53 11.0625 17H6.7998C5.80585 16.9999 5.00011 16.1942 5 15.2002V6.7998C5.00011 5.80585 5.80585 5.00011 6.7998 5H17.2002ZM8.12988 10.7002C7.63296 10.7002 7.22971 11.1027 7.22949 11.5996C7.2295 12.0967 7.63283 12.5 8.12988 12.5H10.1299C10.6265 12.4995 11.0293 12.0964 11.0293 11.5996C11.0291 11.103 10.6264 10.7007 10.1299 10.7002H8.12988ZM8 7.09961C7.50295 7.09961 7.09961 7.50295 7.09961 8C7.09961 8.49705 7.50295 8.90039 8 8.90039H16C16.4971 8.90039 16.9004 8.49705 16.9004 8C16.9004 7.50295 16.4971 7.09961 16 7.09961H8Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/ai_add_marker2.svg` (viewBox `0 0 24 24`)
const OPS_TL_AI_BEAT: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M13.02 6.686C13.02 7.386 13.401 8.03 14.015 8.367L14.479 8.624C14.829 8.817 15.104 9.121 15.259 9.488C15.544 10.16 16.515 10.902 17.25 10.919L17.25 14.127C17.25 14.465 17.113 14.788 16.874 15.022L16.764 15.116L12.459 18.448C12.189 18.657 11.811 18.657 11.541 18.448L7.235 15.116C6.929 14.879 6.75 14.514 6.75 14.127L6.75 7.356C6.75 6.389 7.534 5.606 8.5 5.606L13.02 5.606L13.02 6.686ZM17.3 3.639C17.33 3.554 17.41 3.497 17.5 3.497C17.59 3.497 17.67 3.554 17.7 3.639L18.012 4.483C18.27 5.181 18.82 5.731 19.518 5.989L20.361 6.301C20.444 6.332 20.5 6.411 20.5 6.5C20.5 6.589 20.444 6.668 20.361 6.699L19.518 7.012C18.82 7.27 18.27 7.82 18.012 8.518L17.699 9.362C17.668 9.445 17.589 9.501 17.5 9.501C17.411 9.501 17.332 9.445 17.301 9.362L16.988 8.518C16.73 7.82 16.18 7.27 15.482 7.012L14.639 6.699C14.556 6.668 14.5 6.589 14.5 6.5C14.5 6.411 14.556 6.332 14.639 6.301L15.482 5.988C16.179 5.73 16.729 5.18 16.988 4.483L17.301 3.639Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
    DrawOp::FillNonZero { path: "M22 21.467L22 19.287C22 19.071 21.87 18.877 21.671 18.794C21.472 18.712 21.242 18.757 21.09 18.91L18.91 21.09C18.757 21.243 18.712 21.472 18.795 21.671C18.877 21.871 19.072 22 19.288 22L21.467 22C21.608 22 21.744 21.944 21.844 21.844C21.944 21.744 22 21.608 22 21.467Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/ai_add_marker_on2.svg` (viewBox `0 0 24 24`)
const OPS_TL_AI_BEAT_ON: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M4 0L20 0C22.209 0 24 1.791 24 4L24 20C24 22.209 22.209 24 20 24L4 24C1.791 24 0 22.209 0 20L0 4C0 1.791 1.791 0 4 0Z", color: Color32::from_rgb(0x1B, 0x1B, 0x1C) },
    DrawOp::FillNonZero { path: "M13.02 6.686C13.02 7.386 13.401 8.03 14.015 8.367L14.479 8.624C14.829 8.817 15.104 9.121 15.259 9.488C15.544 10.16 16.515 10.902 17.25 10.919L17.25 14.127C17.25 14.465 17.113 14.788 16.874 15.022L16.764 15.116L12.459 18.448C12.189 18.657 11.811 18.657 11.541 18.448L7.235 15.116C6.929 14.879 6.75 14.514 6.75 14.127L6.75 7.356C6.75 6.389 7.534 5.606 8.5 5.606L13.02 5.606L13.02 6.686ZM17.3 3.639C17.33 3.554 17.41 3.497 17.5 3.497C17.59 3.497 17.67 3.554 17.7 3.639L18.012 4.483C18.27 5.181 18.82 5.731 19.518 5.989L20.361 6.301C20.444 6.332 20.5 6.411 20.5 6.5C20.5 6.589 20.444 6.668 20.361 6.699L19.518 7.012C18.82 7.27 18.27 7.82 18.012 8.518L17.699 9.362C17.668 9.445 17.589 9.501 17.5 9.501C17.411 9.501 17.332 9.445 17.301 9.362L16.988 8.518C16.73 7.82 16.18 7.27 15.482 7.012L14.639 6.699C14.556 6.668 14.5 6.589 14.5 6.5C14.5 6.411 14.556 6.332 14.639 6.301L15.482 5.988C16.179 5.73 16.729 5.18 16.988 4.483L17.301 3.639Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
    DrawOp::FillNonZero { path: "M22 21.467L22 19.287C22 19.071 21.87 18.877 21.671 18.794C21.472 18.712 21.242 18.757 21.09 18.91L18.91 21.09C18.757 21.243 18.712 21.472 18.795 21.671C18.877 21.871 19.072 22 19.288 22L21.467 22C21.608 22 21.744 21.944 21.844 21.844C21.944 21.744 22 21.608 22 21.467Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/normalize_loudness2.svg` (viewBox `0 0 24 24`)
const OPS_TL_NORMALIZE_LOUDNESS: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M12 14.76C12.414 14.76 12.75 15.096 12.75 15.51L12.75 17.259L12.746 17.335C12.706 17.717 12.384 18.008 12 18.008C11.616 18.008 11.294 17.717 11.254 17.335L11.25 17.259L11.25 15.509C11.25 15.095 11.586 14.759 12 14.759ZM7 12.25C7.414 12.25 7.75 12.586 7.75 13L7.75 17.253L7.746 17.33C7.706 17.712 7.384 18.003 7 18.003C6.616 18.003 6.294 17.712 6.254 17.33L6.25 17.253L6.25 13C6.25 12.586 6.586 12.25 7 12.25ZM17 12.25C17.414 12.25 17.75 12.586 17.75 13L17.75 17.253L17.746 17.33C17.706 17.712 17.384 18.003 17 18.003C16.616 18.003 16.294 17.712 16.254 17.33L16.25 17.253L16.25 13C16.25 12.586 16.586 12.25 17 12.25ZM12 6.067C12.414 6.067 12.75 6.403 12.75 6.817L12.75 11.75L13.444 11.75C13.858 11.75 14.194 12.086 14.194 12.5C14.194 12.914 13.858 13.25 13.444 13.25L10.557 13.25C10.143 13.25 9.807 12.914 9.807 12.5C9.807 12.086 10.143 11.75 10.557 11.75L11.25 11.75L11.25 6.817C11.25 6.403 11.586 6.067 12 6.067ZM7 5.931C7.414 5.931 7.75 6.267 7.75 6.681L7.75 8.75L8.293 8.75C8.707 8.75 9.043 9.086 9.043 9.5C9.043 9.914 8.707 10.25 8.293 10.25L5.707 10.25C5.293 10.25 4.957 9.914 4.957 9.5C4.957 9.086 5.293 8.75 5.707 8.75L6.25 8.75L6.25 6.68C6.25 6.266 6.586 5.93 7 5.93ZM17 5.931C17.414 5.931 17.75 6.267 17.75 6.681L17.75 8.75L18.204 8.75C18.618 8.75 18.954 9.086 18.954 9.5C18.954 9.914 18.618 10.25 18.204 10.25L15.796 10.25C15.382 10.25 15.046 9.914 15.046 9.5C15.046 9.086 15.382 8.75 15.796 8.75L16.25 8.75L16.25 6.68C16.25 6.266 16.586 5.93 17 5.93Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 10.1 REA SVG: `qrc:/TimeLine/resources/ToolBar/normalize_loudness_on2.svg` (viewBox `0 0 24 24`)
const OPS_TL_NORMALIZE_LOUDNESS_ON: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M4 0L20 0C22.209 0 24 1.791 24 4L24 20C24 22.209 22.209 24 20 24L4 24C1.791 24 0 22.209 0 20L0 4C0 1.791 1.791 0 4 0Z", color: Color32::from_rgb(0x1B, 0x1B, 0x1C) },
    DrawOp::FillNonZero { path: "M12 14.76C12.414 14.76 12.75 15.096 12.75 15.51L12.75 17.259L12.746 17.335C12.706 17.717 12.384 18.008 12 18.008C11.616 18.008 11.294 17.717 11.254 17.335L11.25 17.259L11.25 15.509C11.25 15.095 11.586 14.759 12 14.759ZM7 12.25C7.414 12.25 7.75 12.586 7.75 13L7.75 17.253L7.746 17.33C7.706 17.712 7.384 18.003 7 18.003C6.616 18.003 6.294 17.712 6.254 17.33L6.25 17.253L6.25 13C6.25 12.586 6.586 12.25 7 12.25ZM17 12.25C17.414 12.25 17.75 12.586 17.75 13L17.75 17.253L17.746 17.33C17.706 17.712 17.384 18.003 17 18.003C16.616 18.003 16.294 17.712 16.254 17.33L16.25 17.253L16.25 13C16.25 12.586 16.586 12.25 17 12.25ZM12 6.067C12.414 6.067 12.75 6.403 12.75 6.817L12.75 11.75L13.444 11.75C13.858 11.75 14.194 12.086 14.194 12.5C14.194 12.914 13.858 13.25 13.444 13.25L10.557 13.25C10.143 13.25 9.807 12.914 9.807 12.5C9.807 12.086 10.143 11.75 10.557 11.75L11.25 11.75L11.25 6.817C11.25 6.403 11.586 6.067 12 6.067ZM7 5.931C7.414 5.931 7.75 6.267 7.75 6.681L7.75 8.75L8.293 8.75C8.707 8.75 9.043 9.086 9.043 9.5C9.043 9.914 8.707 10.25 8.293 10.25L5.707 10.25C5.293 10.25 4.957 9.914 4.957 9.5C4.957 9.086 5.293 8.75 5.707 8.75L6.25 8.75L6.25 6.68C6.25 6.266 6.586 5.93 7 5.93ZM17 5.931C17.414 5.931 17.75 6.267 17.75 6.681L17.75 8.75L18.204 8.75C18.618 8.75 18.954 9.086 18.954 9.5C18.954 9.914 18.618 10.25 18.204 10.25L15.796 10.25C15.382 10.25 15.046 9.914 15.046 9.5C15.046 9.086 15.382 8.75 15.796 8.75L16.25 8.75L16.25 6.68C16.25 6.266 16.586 5.93 17 5.93Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/enhance_voice2.svg` (viewBox `0 0 24 24`)
const OPS_TL_ENHANCE_VOICE: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M17.424 15.588C17.444 15.532 17.498 15.494 17.557 15.494C17.617 15.494 17.671 15.532 17.691 15.588L17.9 16.152C18.073 16.619 18.44 16.987 18.908 17.16L19.472 17.369C19.528 17.389 19.566 17.443 19.566 17.502C19.566 17.562 19.528 17.616 19.472 17.636L18.908 17.845C18.441 18.017 18.073 18.385 17.9 18.852L17.69 19.417C17.669 19.472 17.616 19.509 17.557 19.509C17.498 19.509 17.445 19.472 17.424 19.417L17.215 18.852C17.042 18.385 16.674 18.018 16.207 17.845L15.643 17.635C15.588 17.614 15.551 17.561 15.551 17.502C15.551 17.443 15.588 17.39 15.643 17.369L16.207 17.16C16.674 16.987 17.042 16.619 17.215 16.152L17.425 15.588ZM11.135 6.806C12.893 5.213 15.609 5.347 17.203 7.104L17.347 7.272C18.792 9.044 18.595 11.638 16.899 13.172L16.732 13.315C15.749 14.118 14.462 14.445 13.215 14.208L9.025 17.351C8.336 17.868 7.367 17.775 6.789 17.137L6.243 16.533C5.664 15.893 5.668 14.917 6.254 14.283L9.752 10.501C9.596 9.195 10.047 7.89 10.976 6.959L11.136 6.806ZM11.595 8.596C10.99 9.647 11.131 10.968 11.944 11.867C12.801 12.811 14.189 13.054 15.316 12.457L11.596 8.596ZM16.091 8.111C15.219 7.15 13.801 6.916 12.666 7.545L16.41 11.431C17.048 10.375 16.918 9.026 16.091 8.111ZM6.236 3.471C6.267 3.388 6.346 3.332 6.435 3.332C6.524 3.332 6.603 3.388 6.634 3.471L6.947 4.314C7.205 5.012 7.755 5.562 8.453 5.82L9.296 6.133C9.379 6.164 9.435 6.243 9.435 6.332C9.435 6.421 9.379 6.5 9.296 6.531L8.453 6.844C7.756 7.102 7.206 7.652 6.947 8.349L6.634 9.193C6.603 9.276 6.523 9.33 6.435 9.33C6.347 9.33 6.267 9.276 6.236 9.193L5.923 8.349C5.664 7.652 5.114 7.102 4.417 6.844L3.574 6.531C3.491 6.5 3.435 6.421 3.435 6.332C3.435 6.243 3.491 6.164 3.574 6.133L4.417 5.82C5.115 5.562 5.665 5.012 5.923 4.314L6.236 3.471Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/enhance_voice_on2.svg` (viewBox `0 0 24 24`)
const OPS_TL_ENHANCE_VOICE_ON: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M4 0L20 0C22.209 0 24 1.791 24 4L24 20C24 22.209 22.209 24 20 24L4 24C1.791 24 0 22.209 0 20L0 4C0 1.791 1.791 0 4 0Z", color: Color32::from_rgb(0x1B, 0x1B, 0x1C) },
    DrawOp::FillNonZero { path: "M17.424 15.588C17.444 15.532 17.498 15.494 17.557 15.494C17.617 15.494 17.671 15.532 17.691 15.588L17.9 16.152C18.073 16.619 18.44 16.987 18.908 17.16L19.472 17.369C19.528 17.389 19.566 17.443 19.566 17.502C19.566 17.562 19.528 17.616 19.472 17.636L18.908 17.845C18.441 18.017 18.073 18.385 17.9 18.852L17.69 19.417C17.669 19.472 17.616 19.509 17.557 19.509C17.498 19.509 17.445 19.472 17.424 19.417L17.215 18.852C17.042 18.385 16.674 18.018 16.207 17.845L15.643 17.635C15.588 17.614 15.551 17.561 15.551 17.502C15.551 17.443 15.588 17.39 15.643 17.369L16.207 17.16C16.674 16.987 17.042 16.619 17.215 16.152L17.425 15.588ZM11.135 6.806C12.893 5.213 15.609 5.347 17.203 7.104L17.347 7.272C18.792 9.044 18.595 11.638 16.899 13.172L16.732 13.315C15.749 14.118 14.462 14.445 13.215 14.208L9.025 17.351C8.336 17.868 7.367 17.775 6.789 17.137L6.243 16.533C5.664 15.893 5.668 14.917 6.254 14.283L9.752 10.501C9.596 9.195 10.047 7.89 10.976 6.959L11.136 6.806ZM11.595 8.596C10.99 9.647 11.131 10.968 11.944 11.867C12.801 12.811 14.189 13.054 15.316 12.457L11.596 8.596ZM16.091 8.111C15.219 7.15 13.801 6.916 12.666 7.545L16.41 11.431C17.048 10.375 16.918 9.026 16.091 8.111ZM6.236 3.471C6.267 3.388 6.346 3.332 6.435 3.332C6.524 3.332 6.603 3.388 6.634 3.471L6.947 4.314C7.205 5.012 7.755 5.562 8.453 5.82L9.296 6.133C9.379 6.164 9.435 6.243 9.435 6.332C9.435 6.421 9.379 6.5 9.296 6.531L8.453 6.844C7.756 7.102 7.206 7.652 6.947 8.349L6.634 9.193C6.603 9.276 6.523 9.33 6.435 9.33C6.347 9.33 6.267 9.276 6.236 9.193L5.923 8.349C5.664 7.652 5.114 7.102 4.417 6.844L3.574 6.531C3.491 6.5 3.435 6.421 3.435 6.332C3.435 6.243 3.491 6.164 3.574 6.133L4.417 5.82C5.115 5.562 5.665 5.012 5.923 4.314L6.236 3.471Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/reduce_noise2.svg` (viewBox `0 0 24 24`)
const OPS_TL_REDUCE_NOISE: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M11.98 5.25C12.394 5.25 12.73 5.586 12.73 6L12.73 18C12.73 18.414 12.394 18.75 11.98 18.75C11.566 18.75 11.23 18.414 11.23 18L11.23 6C11.23 5.586 11.566 5.25 11.98 5.25ZM8.98 8.25C9.394 8.25 9.73 8.586 9.73 9L9.73 15C9.73 15.414 9.394 15.75 8.98 15.75C8.566 15.75 8.23 15.414 8.23 15L8.23 9C8.23 8.586 8.566 8.25 8.98 8.25ZM5.98 10.75C6.394 10.75 6.73 11.086 6.73 11.5L6.73 12.5C6.73 12.914 6.394 13.25 5.98 13.25C5.566 13.25 5.23 12.914 5.23 12.5L5.23 11.5C5.23 11.086 5.566 10.75 5.98 10.75Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
    DrawOp::FillNonZero { path: "M14.994 13.05C15.408 13.05 15.744 13.386 15.744 13.8L15.744 15C15.744 15.414 15.408 15.75 14.994 15.75C14.58 15.75 14.244 15.414 14.244 15L14.244 13.8C14.244 13.386 14.58 13.05 14.994 13.05ZM17.994 10.75C18.408 10.75 18.744 11.086 18.744 11.5L18.744 12.5C18.744 12.914 18.408 13.25 17.994 13.25C17.58 13.25 17.244 12.914 17.244 12.5L17.244 11.5C17.244 11.086 17.58 10.75 17.994 10.75ZM14.994 8.25C15.408 8.25 15.744 8.586 15.744 9L15.744 10.2L15.741 10.276C15.704 10.66 15.381 10.954 14.994 10.954C14.608 10.954 14.285 10.66 14.248 10.276L14.244 10.2L14.244 9C14.244 8.586 14.58 8.25 14.994 8.25Z", color: rgba(0xFF, 0xFF, 0xFF, 0x4C) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/reduce_noise_on2.svg` (viewBox `0 0 24 24`)
const OPS_TL_REDUCE_NOISE_ON: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M4 0L20 0C22.209 0 24 1.791 24 4L24 20C24 22.209 22.209 24 20 24L4 24C1.791 24 0 22.209 0 20L0 4C0 1.791 1.791 0 4 0Z", color: Color32::from_rgb(0x1B, 0x1B, 0x1C) },
    DrawOp::FillNonZero { path: "M11.98 5.25C12.394 5.25 12.73 5.586 12.73 6L12.73 18C12.73 18.414 12.394 18.75 11.98 18.75C11.566 18.75 11.23 18.414 11.23 18L11.23 6C11.23 5.586 11.566 5.25 11.98 5.25ZM8.98 8.25C9.394 8.25 9.73 8.586 9.73 9L9.73 15C9.73 15.414 9.394 15.75 8.98 15.75C8.566 15.75 8.23 15.414 8.23 15L8.23 9C8.23 8.586 8.566 8.25 8.98 8.25ZM5.98 10.75C6.394 10.75 6.73 11.086 6.73 11.5L6.73 12.5C6.73 12.914 6.394 13.25 5.98 13.25C5.566 13.25 5.23 12.914 5.23 12.5L5.23 11.5C5.23 11.086 5.566 10.75 5.98 10.75Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
    DrawOp::FillNonZero { path: "M14.994 13.05C15.408 13.05 15.744 13.386 15.744 13.8L15.744 15C15.744 15.414 15.408 15.75 14.994 15.75C14.58 15.75 14.244 15.414 14.244 15L14.244 13.8C14.244 13.386 14.58 13.05 14.994 13.05ZM17.994 10.75C18.408 10.75 18.744 11.086 18.744 11.5L18.744 12.5C18.744 12.914 18.408 13.25 17.994 13.25C17.58 13.25 17.244 12.914 17.244 12.5L17.244 11.5C17.244 11.086 17.58 10.75 17.994 10.75ZM14.994 8.25C15.408 8.25 15.744 8.586 15.744 9L15.744 10.2L15.741 10.276C15.704 10.66 15.381 10.954 14.994 10.954C14.608 10.954 14.285 10.66 14.248 10.276L14.244 10.2L14.244 9C14.244 8.586 14.58 8.25 14.994 8.25Z", color: rgba(0x00, 0xC1, 0xCD, 0x66) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/vocal_isolation2.svg` (viewBox `0 0 24 24`)
const OPS_TL_VOCAL_ISOLATION: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M13.342 15.271C13.756 15.271 14.092 15.607 14.092 16.021C14.092 16.643 14.596 17.146 15.217 17.146L19.895 17.146C20.198 17.146 20.471 17.329 20.587 17.609C20.703 17.889 20.639 18.212 20.425 18.426L18.342 20.51L18.285 20.561C17.987 20.803 17.554 20.781 17.282 20.509C17.01 20.237 16.988 19.804 17.23 19.506L17.281 19.449L18.084 18.646L15.217 18.646C13.767 18.646 12.592 17.471 12.592 16.021C12.592 15.607 12.928 15.271 13.342 15.271ZM16.2 6C16.677 6 17.135 6.19 17.473 6.527C17.81 6.865 18 7.323 18 7.8L18 15.778L15.263 15.778C15.195 14.665 14.273 13.798 13.158 13.798C11.992 13.798 11.046 14.744 11.046 15.91C11.046 16.674 11.256 17.388 11.62 18L7.8 18C7.323 18 6.865 17.81 6.527 17.473C6.19 17.135 6 16.677 6 16.2L6 7.8C6 6.806 6.806 6 7.8 6L16.2 6ZM12 7.558C11.788 7.558 11.584 7.642 11.434 7.792C11.284 7.942 11.2 8.146 11.2 8.358L11.2 12L11.204 12.082C11.245 12.491 11.589 12.802 12 12.802C12.411 12.802 12.755 12.491 12.796 12.082L12.8 12L12.8 8.357C12.8 8.145 12.716 7.941 12.566 7.791C12.416 7.641 12.212 7.557 12 7.557ZM9 9.2C8.788 9.2 8.584 9.284 8.434 9.434C8.284 9.584 8.2 9.788 8.2 10L8.2 11L8.204 11.082C8.245 11.491 8.589 11.802 9 11.802C9.411 11.802 9.755 11.491 9.796 11.082L9.8 11L9.8 10C9.8 9.788 9.716 9.584 9.566 9.434C9.416 9.284 9.212 9.2 9 9.2ZM15 9.2C14.788 9.2 14.584 9.284 14.434 9.434C14.284 9.584 14.2 9.788 14.2 10L14.2 11L14.204 11.082C14.245 11.491 14.589 11.802 15 11.802C15.411 11.802 15.755 11.491 15.796 11.082L15.8 11L15.8 10C15.8 9.788 15.716 9.584 15.566 9.434C15.416 9.284 15.212 9.2 15 9.2Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 10.0 REA SVG: `qrc:/TimeLine/resources/ToolBar/vocal_isolation_on2.svg` (viewBox `0 0 24 24`)
const OPS_TL_VOCAL_ISOLATION_ON: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M4 0L20 0C22.209 0 24 1.791 24 4L24 20C24 22.209 22.209 24 20 24L4 24C1.791 24 0 22.209 0 20L0 4C0 1.791 1.791 0 4 0Z", color: Color32::from_rgb(0x1B, 0x1B, 0x1C) },
    DrawOp::FillNonZero { path: "M13.342 15.271C13.756 15.271 14.092 15.607 14.092 16.021C14.092 16.643 14.596 17.146 15.217 17.146L19.895 17.146C20.198 17.146 20.471 17.329 20.587 17.609C20.703 17.889 20.639 18.212 20.425 18.426L18.342 20.51L18.285 20.561C17.987 20.803 17.554 20.781 17.282 20.509C17.01 20.237 16.988 19.804 17.23 19.506L17.281 19.449L18.084 18.646L15.217 18.646C13.767 18.646 12.592 17.471 12.592 16.021C12.592 15.607 12.928 15.271 13.342 15.271ZM16.2 6C16.677 6 17.135 6.19 17.473 6.527C17.81 6.865 18 7.323 18 7.8L18 15.778L15.263 15.778C15.195 14.665 14.273 13.798 13.158 13.798C11.992 13.798 11.046 14.744 11.046 15.91C11.046 16.674 11.256 17.388 11.62 18L7.8 18C7.323 18 6.865 17.81 6.527 17.473C6.19 17.135 6 16.677 6 16.2L6 7.8C6 6.806 6.806 6 7.8 6L16.2 6ZM12 7.558C11.788 7.558 11.584 7.642 11.434 7.792C11.284 7.942 11.2 8.146 11.2 8.358L11.2 12L11.204 12.082C11.245 12.491 11.589 12.802 12 12.802C12.411 12.802 12.755 12.491 12.796 12.082L12.8 12L12.8 8.357C12.8 8.145 12.716 7.941 12.566 7.791C12.416 7.641 12.212 7.557 12 7.557ZM9 9.2C8.788 9.2 8.584 9.284 8.434 9.434C8.284 9.584 8.2 9.788 8.2 10L8.2 11L8.204 11.082C8.245 11.491 8.589 11.802 9 11.802C9.411 11.802 9.755 11.491 9.796 11.082L9.8 11L9.8 10C9.8 9.788 9.716 9.584 9.566 9.434C9.416 9.284 9.212 9.2 9 9.2ZM15 9.2C14.788 9.2 14.584 9.284 14.434 9.434C14.284 9.584 14.2 9.788 14.2 10L14.2 11L14.204 11.082C14.245 11.491 14.589 11.802 15 11.802C15.411 11.802 15.755 11.491 15.796 11.082L15.8 11L15.8 10C15.8 9.788 15.716 9.584 15.566 9.434C15.416 9.284 15.212 9.2 15 9.2Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 9.9 REA SVG: `main_track_magnet_on.svg` (viewBox `0 0 24 24`)
const OPS_TL_MAGNET_ON: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M4 0L20 0C22.209 0 24 1.791 24 4L24 20C24 22.209 22.209 24 20 24L4 24C1.791 24 0 22.209 0 20L0 4C0 1.791 1.791 0 4 0Z", color: Color32::from_rgb(0x1B, 0x1B, 0x1C) },
    DrawOp::FillNonZero { path: "M7 8.25C7.966 8.25 8.75 9.034 8.75 10L8.75 14C8.75 14.966 7.966 15.75 7 15.75L5 15.75C4.034 15.75 3.25 14.966 3.25 14L3.25 10C3.25 9.034 4.034 8.25 5 8.25L7 8.25ZM19.179 8.259C20.072 8.351 20.75 9.103 20.75 10L20.75 14C20.75 14.966 19.966 15.75 19 15.75L16 15.75C15.034 15.75 14.25 14.966 14.25 14L14.25 12.75L11.646 12.75L11.646 13.948C11.646 14.046 11.589 14.135 11.499 14.176C11.41 14.216 11.305 14.201 11.231 14.136L9.011 12.188C8.957 12.141 8.926 12.072 8.926 12C8.926 11.928 8.957 11.859 9.011 11.812L11.231 9.864C11.305 9.799 11.41 9.784 11.499 9.824C11.589 9.865 11.646 9.954 11.646 10.052L11.646 11.25L14.25 11.25L14.25 10C14.25 9.034 15.034 8.25 16 8.25L19 8.25L19.179 8.259ZM17.5 12.75C17.914 12.75 18.25 12.414 18.25 12C18.25 11.586 17.914 11.25 17.5 11.25L14.257 11.25L14.256 12.75L17.5 12.75Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 9.9 REA SVG: `main_track_magnet_off.svg` (viewBox `0 0 24 24`)
const OPS_TL_MAGNET_OFF: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M7 8.25C7.966 8.25 8.75 9.034 8.75 10L8.75 14C8.75 14.966 7.966 15.75 7 15.75L5 15.75C4.034 15.75 3.25 14.966 3.25 14L3.25 10C3.25 9.034 4.034 8.25 5 8.25L7 8.25ZM19.179 8.259C20.072 8.351 20.75 9.103 20.75 10L20.75 14C20.75 14.966 19.966 15.75 19 15.75L16 15.75C15.129 15.75 14.391 15.108 14.269 14.245L15.949 14.245C15.966 14.248 15.983 14.25 16 14.25L19 14.25C19.138 14.25 19.25 14.138 19.25 14L19.25 10C19.25 9.881 19.166 9.779 19.05 9.755L19 9.75L16 9.75C15.983 9.75 15.966 9.752 15.95 9.755L14.269 9.755C14.388 8.905 15.117 8.25 16 8.25L19 8.25L19.179 8.259ZM5 9.75C4.862 9.75 4.75 9.862 4.75 10L4.75 14C4.75 14.138 4.862 14.25 5 14.25L7 14.25C7.138 14.25 7.25 14.138 7.25 14L7.25 10C7.25 9.862 7.138 9.75 7 9.75L5 9.75ZM12.231 9.864C12.305 9.799 12.41 9.784 12.499 9.824C12.589 9.865 12.646 9.954 12.646 10.052L12.646 11.25L17 11.25C17.414 11.25 17.75 11.586 17.75 12C17.75 12.414 17.414 12.75 17 12.75L12.646 12.75L12.646 13.948C12.646 14.046 12.589 14.135 12.499 14.176C12.41 14.216 12.305 14.201 12.231 14.136L10.011 12.188C9.957 12.141 9.926 12.072 9.926 12C9.926 11.928 9.957 11.859 10.011 11.812L12.231 9.864Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 9.9 REA SVG: `auto_snapping_on.svg` (viewBox `0 0 24 24`)
const OPS_TL_SNAP_ON: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M4 0L20 0C22.209 0 24 1.791 24 4L24 20C24 22.209 22.209 24 20 24L4 24C1.791 24 0 22.209 0 20L0 4C0 1.791 1.791 0 4 0Z", color: Color32::from_rgb(0x1B, 0x1B, 0x1C) },
    DrawOp::FillNonZero { path: "M12 17.25C12.414 17.25 12.75 17.586 12.75 18L12.75 19.733C12.75 20.147 12.414 20.483 12 20.483C11.586 20.483 11.25 20.147 11.25 19.733L11.25 18C11.25 17.586 11.586 17.25 12 17.25ZM8.542 16.924C8.864 16.663 9.336 16.713 9.597 17.035C9.858 17.357 9.808 17.829 9.486 18.09L8.01 19.285C7.688 19.546 7.216 19.496 6.955 19.174C6.694 18.852 6.744 18.38 7.066 18.119L8.542 16.924ZM14.403 17.034C14.528 16.879 14.71 16.781 14.908 16.76C15.105 16.739 15.303 16.798 15.458 16.923L16.934 18.118C17.256 18.379 17.306 18.851 17.045 19.173C16.784 19.495 16.312 19.545 15.99 19.284L14.514 18.089C14.36 17.964 14.261 17.782 14.24 17.584C14.22 17.386 14.279 17.188 14.404 17.034ZM19 8.25C19.966 8.25 20.75 9.034 20.75 10L20.75 14C20.75 14.966 19.966 15.75 19 15.75L5 15.75C4.034 15.75 3.25 14.966 3.25 14L3.25 10C3.25 9.034 4.034 8.25 5 8.25L19 8.25ZM11.25 14.617L12.75 14.617L12.75 9.383L11.25 9.383L11.25 14.617ZM15.99 4.716C16.312 4.455 16.784 4.505 17.045 4.827C17.306 5.149 17.256 5.621 16.934 5.882L15.458 7.077C15.136 7.338 14.664 7.288 14.403 6.966C14.142 6.644 14.192 6.172 14.514 5.911L15.99 4.716ZM6.955 4.826C7.08 4.671 7.262 4.573 7.46 4.552C7.657 4.531 7.855 4.59 8.01 4.715L9.486 5.91C9.808 6.171 9.858 6.643 9.597 6.965C9.336 7.287 8.864 7.337 8.542 7.076L7.066 5.881C6.912 5.756 6.813 5.574 6.792 5.376C6.772 5.178 6.831 4.98 6.956 4.826ZM12 3.516C12.414 3.516 12.75 3.852 12.75 4.266L12.75 6C12.75 6.414 12.414 6.75 12 6.75C11.586 6.75 11.25 6.414 11.25 6L11.25 4.267C11.25 3.853 11.586 3.517 12 3.517Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 9.9 REA SVG: `auto_snapping_off.svg` (viewBox `0 0 24 24`)
const OPS_TL_SNAP_OFF: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M12 17.25C12.414 17.25 12.75 17.586 12.75 18L12.75 19.733C12.75 20.147 12.414 20.483 12 20.483C11.586 20.483 11.25 20.147 11.25 19.733L11.25 18C11.25 17.586 11.586 17.25 12 17.25ZM8.542 16.924C8.864 16.663 9.336 16.713 9.597 17.035C9.858 17.357 9.808 17.829 9.486 18.09L8.01 19.285C7.688 19.546 7.216 19.496 6.955 19.174C6.694 18.852 6.744 18.38 7.066 18.119L8.542 16.924ZM14.403 17.034C14.528 16.879 14.71 16.781 14.908 16.76C15.105 16.739 15.303 16.798 15.458 16.923L16.934 18.118C17.256 18.379 17.306 18.851 17.045 19.173C16.784 19.495 16.312 19.545 15.99 19.284L14.514 18.089C14.36 17.964 14.261 17.782 14.24 17.584C14.22 17.386 14.279 17.188 14.404 17.034ZM19 8.25C19.966 8.25 20.75 9.034 20.75 10L20.75 14C20.75 14.966 19.966 15.75 19 15.75L5 15.75C4.034 15.75 3.25 14.966 3.25 14L3.25 10C3.25 9.034 4.034 8.25 5 8.25L19 8.25ZM5 9.75C4.862 9.75 4.75 9.862 4.75 10L4.75 14C4.75 14.138 4.862 14.25 5 14.25L11.25 14.25L11.25 9.75L5 9.75ZM12.75 14.25L19 14.25C19.138 14.25 19.25 14.138 19.25 14L19.25 10C19.25 9.862 19.138 9.75 19 9.75L12.75 9.75L12.75 14.25ZM15.99 4.716C16.312 4.455 16.784 4.505 17.045 4.827C17.306 5.149 17.256 5.621 16.934 5.882L15.458 7.077C15.136 7.338 14.664 7.288 14.403 6.966C14.142 6.644 14.192 6.172 14.514 5.911L15.99 4.716ZM6.955 4.826C7.08 4.671 7.262 4.573 7.46 4.552C7.657 4.531 7.855 4.59 8.01 4.715L9.486 5.91C9.808 6.171 9.858 6.643 9.597 6.965C9.336 7.287 8.864 7.337 8.542 7.076L7.066 5.881C6.912 5.756 6.813 5.574 6.792 5.376C6.772 5.178 6.831 4.98 6.956 4.826ZM12 3.516C12.414 3.516 12.75 3.852 12.75 4.266L12.75 6C12.75 6.414 12.414 6.75 12 6.75C11.586 6.75 11.25 6.414 11.25 6L11.25 4.267C11.25 3.853 11.586 3.517 12 3.517Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 9.9 REA SVG: `linkage_on.svg` (viewBox `0 0 24 24`)
const OPS_TL_LINKAGE_ON: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M4 0L20 0C22.209 0 24 1.791 24 4L24 20C24 22.209 22.209 24 20 24L4 24C1.791 24 0 22.209 0 20L0 4C0 1.791 1.791 0 4 0Z", color: Color32::from_rgb(0x1B, 0x1B, 0x1C) },
    DrawOp::FillNonZero { path: "M9 8.25C9.966 8.25 10.75 9.034 10.75 10L8 10C7.448 10 7 10.448 7 11L7 13C7 13.552 7.448 14 8 14L10.75 14C10.75 14.966 9.966 15.75 9 15.75L5 15.75C4.034 15.75 3.25 14.966 3.25 14L3.25 10C3.25 9.034 4.034 8.25 5 8.25L9 8.25ZM19 8.25C19.966 8.25 20.75 9.034 20.75 10L20.75 14C20.75 14.966 19.966 15.75 19 15.75L15 15.75C14.034 15.75 13.25 14.966 13.25 14L16 14C16.552 14 17 13.552 17 13L17 11C17 10.448 16.552 10 16 10L13.25 10C13.25 9.034 14.034 8.25 15 8.25L19 8.25ZM15 11.25C15.414 11.25 15.75 11.586 15.75 12C15.75 12.414 15.414 12.75 15 12.75L9 12.75C8.586 12.75 8.25 12.414 8.25 12C8.25 11.586 8.586 11.25 9 11.25L15 11.25Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 9.9 REA SVG: `linkage_off.svg` (viewBox `0 0 24 24`)
const OPS_TL_LINKAGE_OFF: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M9 8.25C9.883 8.25 10.612 8.905 10.731 9.755L9.051 9.755C9.034 9.752 9.017 9.75 9 9.75L5 9.75C4.862 9.75 4.75 9.862 4.75 10L4.75 14C4.75 14.138 4.862 14.25 5 14.25L9 14.25C9.017 14.25 9.034 14.248 9.05 14.245L10.731 14.245C10.609 15.108 9.871 15.75 9 15.75L5 15.75C4.034 15.75 3.25 14.966 3.25 14L3.25 10C3.25 9.034 4.034 8.25 5 8.25L9 8.25ZM19 8.25C19.966 8.25 20.75 9.034 20.75 10L20.75 14C20.75 14.966 19.966 15.75 19 15.75L15 15.75C14.129 15.75 13.391 15.108 13.269 14.245L14.949 14.245C14.966 14.248 14.983 14.25 15 14.25L19 14.25C19.138 14.25 19.25 14.138 19.25 14L19.25 10C19.25 9.862 19.138 9.75 19 9.75L15 9.75C14.983 9.75 14.966 9.752 14.95 9.755L13.269 9.755C13.388 8.905 14.117 8.25 15 8.25L19 8.25ZM15 11.25C15.414 11.25 15.75 11.586 15.75 12C15.75 12.414 15.414 12.75 15 12.75L9 12.75C8.586 12.75 8.25 12.414 8.25 12C8.25 11.586 8.586 11.25 9 11.25L15 11.25Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 9.9 REA SVG: `preview_axis2_off.svg` (viewBox `0 0 24 24`)
const OPS_TL_PREVIEW_OFF: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M14.406 13.854C14.394 13.665 14.489 13.486 14.651 13.39C14.814 13.294 15.017 13.299 15.176 13.401L19.335 16.081C19.482 16.175 19.569 16.339 19.565 16.514C19.56 16.688 19.465 16.848 19.314 16.935L18.139 17.61L19.046 19.18C19.184 19.419 19.102 19.725 18.863 19.863L18.143 20.281C18.028 20.348 17.892 20.366 17.763 20.332C17.635 20.298 17.525 20.214 17.459 20.099L16.552 18.529L15.482 19.145C15.332 19.231 15.149 19.234 14.996 19.153C14.844 19.072 14.744 18.917 14.733 18.745L14.406 13.855ZM12 5.25C12.199 5.25 12.39 5.329 12.531 5.469C12.672 5.61 12.751 5.801 12.751 6L12.751 18C12.751 18.414 12.415 18.75 12.001 18.75C11.587 18.75 11.251 18.414 11.251 18L11.251 6C11.251 5.586 11.586 5.251 12 5.25ZM9.75 9.75L5 9.75C4.862 9.75 4.75 9.862 4.75 10L4.75 14C4.75 14.138 4.862 14.25 5 14.25L9.75 14.25L9.75 15.75L5 15.75C4.034 15.75 3.25 14.966 3.25 14L3.25 10C3.25 9.034 4.034 8.25 5 8.25L9.75 8.25L9.75 9.75ZM19 8.25C19.966 8.25 20.75 9.033 20.75 10L20.75 13C20.75 13.414 20.414 13.75 20 13.75C19.586 13.75 19.25 13.414 19.25 13L19.25 10C19.25 9.862 19.138 9.75 19 9.75L14.25 9.75L14.25 8.25L19 8.25Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 9.9 REA SVG: `preview_axis2_on.svg` (viewBox `0 0 24 24`)
const OPS_TL_PREVIEW_ON: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M4 0L20 0C22.209 0 24 1.791 24 4L24 20C24 22.209 22.209 24 20 24L4 24C1.791 24 0 22.209 0 20L0 4C0 1.791 1.791 0 4 0Z", color: Color32::from_rgb(0x1B, 0x1B, 0x1C) },
    DrawOp::FillNonZero { path: "M14.411 13.854C14.399 13.665 14.494 13.486 14.656 13.39C14.819 13.294 15.022 13.299 15.181 13.401L19.34 16.081C19.487 16.176 19.574 16.34 19.569 16.514C19.565 16.689 19.469 16.848 19.318 16.935L18.143 17.61L19.051 19.18C19.189 19.419 19.107 19.725 18.868 19.863L18.148 20.281C18.033 20.348 17.897 20.366 17.768 20.332C17.64 20.298 17.53 20.214 17.464 20.099L16.557 18.529L15.487 19.145C15.337 19.231 15.154 19.234 15.001 19.153C14.849 19.072 14.749 18.917 14.738 18.745L14.411 13.855ZM12 5.25C12.199 5.25 12.39 5.329 12.531 5.469C12.672 5.61 12.751 5.801 12.751 6L12.751 18C12.751 18.414 12.415 18.75 12.001 18.75C11.587 18.75 11.251 18.414 11.251 18L11.251 6C11.251 5.586 11.586 5.251 12 5.25ZM9.75 15.75L5 15.75C4.034 15.75 3.25 14.966 3.25 14L3.25 10C3.25 9.034 4.034 8.25 5 8.25L9.75 8.25L9.75 15.75ZM19 8.25C19.966 8.25 20.75 9.034 20.75 10L20.75 14C20.75 14.564 20.482 15.064 20.068 15.384L20.047 15.364L19.881 15.24L15.723 12.56L15.624 12.502C15.198 12.268 14.684 12.258 14.25 12.476L14.25 8.25L19 8.25Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 9.9 REA SVG: `/TimeLine/resources/ToolBar/timeline.svg` (`quicklyAdjustZoomFit`, viewBox `0 0 24 24`, 75% white)
const OPS_TL_ZOOM_FIT: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M10.28 12.28C11.573 10.988 13.669 10.988 14.962 12.28C16.072 13.391 16.227 15.092 15.431 16.37L16.169 17.108C16.462 17.401 16.462 17.876 16.169 18.169C15.876 18.462 15.401 18.462 15.108 18.169L14.37 17.431C13.092 18.228 11.391 18.072 10.28 16.962C8.987 15.669 8.987 13.573 10.28 12.28ZM13.901 13.341C13.194 12.634 12.048 12.634 11.341 13.341C10.634 14.048 10.634 15.194 11.341 15.901C12.048 16.608 13.194 16.608 13.901 15.901C14.608 15.194 14.608 14.048 13.901 13.341ZM19 6.25C19.966 6.25 20.75 7.034 20.75 8L20.75 13C20.75 13.966 19.966 14.75 19 14.75L18.5 14.75C18.086 14.75 17.75 14.414 17.75 14C17.75 13.586 18.086 13.25 18.5 13.25L19 13.25C19.138 13.25 19.25 13.138 19.25 13L19.25 8C19.25 7.862 19.138 7.75 19 7.75L17.25 7.75L17.25 10C17.25 10.414 16.914 10.75 16.5 10.75C16.086 10.75 15.75 10.414 15.75 10L15.75 7.75L12.75 7.75L12.75 9C12.75 9.414 12.414 9.75 12 9.75C11.586 9.75 11.25 9.414 11.25 9L11.25 7.75L8.25 7.75L8.25 10.5C8.25 10.914 7.914 11.25 7.5 11.25C7.086 11.25 6.75 10.914 6.75 10.5L6.75 7.75L5 7.75C4.862 7.75 4.75 7.862 4.75 8L4.75 13C4.75 13.138 4.862 13.25 5 13.25L7 13.25C7.414 13.25 7.75 13.586 7.75 14C7.75 14.414 7.414 14.75 7 14.75L5 14.75C4.034 14.75 3.25 13.966 3.25 13L3.25 8C3.25 7.034 4.034 6.25 5 6.25L19 6.25Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 9.9 REA SVG: magnifying glass minus (`zoom_in.svg` in CapCut RCC = visual zoom out `-`)
const OPS_TL_ZOOM_OUT: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M14.077 11.228C14.455 11.267 14.749 11.586 14.75 11.974C14.75 12.362 14.455 12.681 14.077 12.72L14 12.724L10 12.724C9.586 12.724 9.25 12.388 9.25 11.974C9.25 11.56 9.586 11.224 10 11.224L14 11.224L14.077 11.228Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
    DrawOp::FillEvenOdd { path: "M7.1 7.1C9.806 4.394 14.194 4.394 16.9 7.1C19.427 9.627 19.593 13.619 17.401 16.34L18.541 17.48C18.834 17.773 18.834 18.247 18.541 18.54C18.248 18.833 17.773 18.833 17.48 18.54L16.34 17.401C13.618 19.593 9.627 19.426 7.1 16.9C4.394 14.194 4.394 9.806 7.1 7.1ZM15.839 8.161C13.719 6.04 10.281 6.04 8.161 8.161C6.04 10.281 6.04 13.719 8.161 15.839C10.281 17.959 13.719 17.96 15.839 15.839C17.96 13.719 17.96 10.281 15.839 8.161Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 9.9 REA SVG: magnifying glass plus (`zoom_out.svg` in CapCut RCC = visual zoom in `+`)
const OPS_TL_ZOOM_IN: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M7.1 7.101C9.807 4.395 14.194 4.395 16.9 7.101C19.427 9.628 19.593 13.62 17.401 16.341L18.541 17.481C18.834 17.774 18.834 18.248 18.541 18.541C18.248 18.834 17.773 18.834 17.48 18.541L16.34 17.402C13.619 19.593 9.627 19.427 7.1 16.901C4.394 14.194 4.394 9.807 7.1 7.101ZM15.84 8.161C13.719 6.041 10.281 6.041 8.161 8.161C6.041 10.282 6.041 13.72 8.161 15.84C10.281 17.96 13.719 17.96 15.84 15.84C17.96 13.72 17.96 10.282 15.84 8.161ZM11.979 9.252C12.393 9.252 12.729 9.588 12.729 10.002L12.729 11.225L14 11.225L14.077 11.229C14.455 11.268 14.75 11.587 14.75 11.975C14.75 12.363 14.455 12.682 14.077 12.721L14 12.725L12.729 12.725L12.729 13.999L12.726 14.075C12.687 14.454 12.368 14.749 11.979 14.749C11.591 14.749 11.272 14.454 11.233 14.075L11.229 13.999L11.229 12.725L10 12.725C9.586 12.725 9.25 12.389 9.25 11.975C9.25 11.561 9.586 11.225 10 11.225L11.229 11.225L11.229 10.002C11.229 9.588 11.565 9.252 11.979 9.252Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 9.9 REA SVG: `header_normal.svg` (viewBox `0 0 14 14`)
const OPS_TL_PLAYHEAD: &[DrawOp] = &[
    DrawOp::Stroke { path: "M10 1C10.3 1 10.5 1.1 10.7 1.3C10.9 1.5 11 1.7 11 2L11 2L11 9C11 10.1 10.6 11.1 9.8 11.8C9.1 12.6 8.1 13 7 13C5.9 13 4.9 12.6 4.2 11.8C3.4 11.1 3 10.1 3 9L3 9L3 2C3 1.7 3.1 1.5 3.3 1.3C3.5 1.1 3.7 1 4 1L4 1L10 1Z", width: 2.000, color: Color32::from_rgb(0xFF, 0xFF, 0xFF) },
];

// CapCut 9.9 REA SVG: `menu_icon.svg` (viewBox `0 0 28 28`)
const OPS_PLAYER_MENU: &[DrawOp] = &[
    DrawOp::Stroke { path: "M8 9.4L20 9.4", width: 1.200, color: Color32::from_rgb(0x67, 0x67, 0x70) },
    DrawOp::Stroke { path: "M8 13.4L20 13.4", width: 1.200, color: Color32::from_rgb(0x67, 0x67, 0x70) },
    DrawOp::Stroke { path: "M8 17.4L20 17.4", width: 1.200, color: Color32::from_rgb(0x67, 0x67, 0x70) },
];

// CapCut 9.9 REA SVG: `play.svg` (viewBox `0 0 28 28`)
const OPS_PLAYER_PLAY: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M18.395 14L10.345 19.27L10.345 8.73Z", color: Color32::from_rgb(0xCE, 0xCE, 0xCE) },
    DrawOp::Stroke { path: "M18.395 14L10.345 19.27L10.345 8.73Z", width: 1.274, color: Color32::from_rgb(0xCE, 0xCE, 0xCE) },
];

// CapCut 9.9 REA SVG: `pause.svg` (viewBox `0 0 28 28`)
const OPS_PLAYER_PAUSE: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M10.15 8.75L12.25 8.75L12.25 19.25L10.15 19.25ZM15.75 8.75L17.85 8.75L17.85 19.25L15.75 19.25Z", color: Color32::from_rgb(0xD4, 0xD4, 0xD4) },
];

// CapCut 9.9 REA SVG: `quick_edit_entry.svg` (viewBox `0 0 20 20`)
const OPS_QUICK_EDIT_ENTRY: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M7.775 9.341C7.484 8.408 8.323 7.531 9.251 7.751L9.341 7.775L17.595 10.355C18.669 10.69 18.788 12.163 17.782 12.666L13.978 14.567L12.668 17.625C12.211 18.692 10.673 18.614 10.326 17.506L7.775 9.341ZM11.58 15.932L12.568 13.63L12.599 13.564C12.68 13.413 12.806 13.29 12.961 13.213L16.112 11.637L9.603 9.603L11.58 15.932Z", color: Color32::from_rgb(0xFF, 0xFF, 0xFF) },
    DrawOp::FillNonZero { path: "M15 2.5C16.381 2.5 17.5 3.619 17.5 5L17.5 6.667C17.5 7.127 17.127 7.5 16.667 7.5C16.206 7.5 15.833 7.127 15.833 6.667L15.833 5C15.833 4.54 15.46 4.167 15 4.167L5 4.167C4.54 4.167 4.167 4.54 4.167 5L4.167 15C4.167 15.46 4.54 15.833 5 15.833L6.25 15.833C6.71 15.833 7.083 16.206 7.083 16.667C7.083 17.127 6.71 17.5 6.25 17.5L5 17.5C3.619 17.5 2.5 16.381 2.5 15L2.5 5C2.5 3.619 3.619 2.5 5 2.5L15 2.5Z", color: Color32::from_rgb(0xFF, 0xFF, 0xFF) },
];

// CapCut 9.9 REA SVG: `editpilot_logo.svg` (viewBox `0 0 20 20`)
const OPS_EDITPILOT_LOGO: &[DrawOp] = &[
    DrawOp::FillMultiLinearGradient { path: "M12.372 5.072C12.508 4.743 12.983 4.748 13.108 5.088L13.419 5.928L13.43 5.955C13.541 6.234 13.766 6.452 14.047 6.557L14.888 6.868C15.233 6.995 15.233 7.483 14.888 7.611L14.047 7.922C13.756 8.029 13.527 8.259 13.419 8.55L13.108 9.391C12.981 9.735 12.493 9.736 12.365 9.391L12.054 8.55C11.95 8.268 11.731 8.044 11.453 7.932L11.426 7.922L10.585 7.611C10.246 7.485 10.241 7.01 10.569 6.874L10.585 6.868L11.426 6.557L11.453 6.546C11.732 6.434 11.95 6.21 12.054 5.929L12.365 5.088L12.372 5.072Z", x0: 1.666, y0: 9.999, x1: 18.332, y1: 9.941, stops: &[(0.0000, [0x57, 0xD5, 0xFF, 0xFF]), (0.2500, [0x34, 0xDB, 0xFB, 0xFF]), (0.5000, [0x00, 0xE1, 0xEC, 0xFF]), (0.7500, [0x00, 0xE5, 0xDB, 0xFF]), (1.0000, [0x18, 0xE9, 0xC7, 0xFF])] },
    DrawOp::FillMultiLinearGradient { path: "M10.001 1.666C10.657 1.666 11.215 1.978 11.652 2.404C12.086 2.827 12.444 3.401 12.735 4.05L11.253 4.713C11.014 4.177 10.758 3.799 10.519 3.566C10.284 3.337 10.111 3.289 10.001 3.289C9.884 3.289 9.689 3.345 9.426 3.625C9.161 3.906 8.885 4.357 8.637 4.981C8.484 5.363 8.348 5.796 8.233 6.27C8.68 6.229 9.14 6.203 9.609 6.194L9.641 7.816C9.047 7.828 8.477 7.868 7.937 7.932C7.859 8.582 7.817 9.276 7.817 9.999C7.817 10.721 7.859 11.414 7.936 12.062C8.585 12.14 9.277 12.182 9.999 12.182C10.723 12.182 11.417 12.14 12.066 12.062C12.131 11.522 12.171 10.951 12.183 10.358L13.805 10.39C13.796 10.859 13.77 11.319 13.729 11.766C14.203 11.651 14.635 11.515 15.018 11.362C15.642 11.114 16.093 10.838 16.374 10.573C16.653 10.31 16.71 10.115 16.71 9.998C16.71 9.888 16.662 9.715 16.432 9.48C16.2 9.241 15.822 8.985 15.286 8.746L15.948 7.264C16.597 7.554 17.171 7.913 17.594 8.347C18.021 8.784 18.333 9.342 18.333 9.998C18.333 10.708 17.968 11.301 17.486 11.755C17.006 12.207 16.355 12.577 15.618 12.87C14.991 13.12 14.271 13.326 13.486 13.481C13.32 14.324 13.095 15.092 12.819 15.752C12.527 16.454 12.161 17.073 11.716 17.53C11.269 17.99 10.69 18.333 10.001 18.333C9.291 18.333 8.698 17.968 8.244 17.486C7.792 17.006 7.422 16.355 7.129 15.618C6.878 14.989 6.672 14.268 6.517 13.482C5.73 13.327 5.009 13.121 4.38 12.87C3.643 12.577 2.992 12.207 2.512 11.755C2.031 11.301 1.666 10.708 1.666 9.998C1.666 9.309 2.009 8.73 2.468 8.283C2.925 7.838 3.545 7.472 4.246 7.18C4.907 6.904 5.675 6.679 6.518 6.513C6.672 5.728 6.879 5.008 7.129 4.38C7.422 3.643 7.792 2.992 8.244 2.512C8.698 2.031 9.291 1.666 10.001 1.666ZM11.771 13.725C11.199 13.778 10.606 13.805 9.999 13.805C9.394 13.805 8.803 13.778 8.232 13.726C8.347 14.201 8.484 14.634 8.637 15.018C8.885 15.642 9.161 16.093 9.426 16.374C9.689 16.653 9.884 16.71 10.001 16.71C10.116 16.71 10.302 16.657 10.554 16.398C10.808 16.137 11.076 15.716 11.321 15.128C11.492 14.718 11.644 14.247 11.771 13.725ZM6.274 8.228C5.752 8.355 5.28 8.507 4.871 8.678C4.283 8.923 3.862 9.191 3.601 9.445C3.342 9.697 3.289 9.883 3.289 9.998C3.289 10.115 3.345 10.31 3.625 10.573C3.906 10.838 4.357 11.114 4.981 11.362C5.364 11.515 5.798 11.651 6.273 11.767C6.221 11.196 6.194 10.604 6.194 9.999C6.194 9.393 6.221 8.8 6.274 8.228Z", x0: 1.666, y0: 9.999, x1: 18.332, y1: 9.941, stops: &[(0.0000, [0x57, 0xD5, 0xFF, 0xFF]), (0.2500, [0x34, 0xDB, 0xFB, 0xFF]), (0.5000, [0x00, 0xE1, 0xEC, 0xFF]), (0.7500, [0x00, 0xE5, 0xDB, 0xFF]), (1.0000, [0x18, 0xE9, 0xC7, 0xFF])] },
];

// CapCut 9.9 REA asset: `/TimeLine/resources/Canvas/placeHolderIcon.png` (`32×32`, `#CECECE` horizontal filmstrip
// with 4 sprocket rungs per side and center frame bar, zero play triangle).
const OPS_TL_PLACEHOLDER_FILM: &[DrawOp] = &[
    // Outer rounded frame (`x = 8.75..23.25`, `y = 10.5..21.5`, `r = 1.25`).
    DrawOp::Stroke { path: "M10 10.5L22 10.5C22.69 10.5 23.25 11.06 23.25 11.75L23.25 20.25C23.25 20.94 22.69 21.5 22 21.5L10 21.5C9.31 21.5 8.75 20.94 8.75 20.25L8.75 11.75C8.75 11.06 9.31 10.5 10 10.5Z", width: 1.150, color: Color32::from_rgb(0xCE, 0xCE, 0xCE) },
    // Left & right sprocket column inner walls + center horizontal frame divider.
    DrawOp::Stroke { path: "M11.25 10.5L11.25 21.5M20.75 10.5L20.75 21.5M11.25 16L20.75 16", width: 1.050, color: Color32::from_rgb(0xCE, 0xCE, 0xCE) },
    // 4 horizontal sprocket rungs on left and right columns (`placeHolderIcon@2x.png` rows 25, 29, 34, 38).
    DrawOp::Stroke { path: "M8.75 12.75L11.25 12.75M8.75 14.75L11.25 14.75M8.75 17.25L11.25 17.25M8.75 19.25L11.25 19.25M20.75 12.75L23.25 12.75M20.75 14.75L23.25 14.75M20.75 17.25L23.25 17.25M20.75 19.25L23.25 19.25", width: 0.950, color: Color32::from_rgb(0xCE, 0xCE, 0xCE) },
];

// CapCut 9.9 REA SVG: `/TimeLine/resources/Cursor/trackHeaderClose.svg` (`24×24`, fold timeline header `<|`)
const OPS_CURSOR_TRACK_HEADER_CLOSE: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M17.5 10.006L17.5 4L13.519 4L13.519 10.005L12.461 10.005L12.461 6.527L6.5 11.988L12.461 17.461L12.461 13.994L13.519 13.994L13.519 20L17.48 20L17.5 20L17.5 13.995L17.5 10.006Z", color: Color32::from_rgb(0xFF, 0xFF, 0xFF) },
    DrawOp::FillNonZero { path: "M11.48 8.766L8.16 11.989L11.48 15.24L11.48 12.981L14.5 12.981L14.5 18.981L14.519 18.981L16.44 18.981L16.46 18.981L16.46 12.981L16.46 11.04L16.46 5.04L14.519 5.04L14.519 5.06L14.5 5.06L14.5 11.02L11.48 11.02L11.48 8.766Z", color: Color32::from_rgb(0x00, 0x00, 0x00) },
];

// CapCut 9.9 REA SVG: `/TimeLine/resources/Cursor/trackHeaderOpen.svg` (`24×24`, expand timeline header `|>`)
const OPS_CURSOR_TRACK_HEADER_OPEN: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M6.5 10.006L6.5 4L10.481 4L10.481 10.005L11.539 10.005L11.539 6.527L17.5 11.988L11.539 17.461L11.539 13.994L10.481 13.994L10.481 20L6.52 20L6.5 20L6.5 13.995L6.5 10.006Z", color: Color32::from_rgb(0xFF, 0xFF, 0xFF) },
    DrawOp::FillNonZero { path: "M12.52 8.766L15.84 11.989L12.52 15.24L12.52 12.981L9.5 12.981L9.5 18.981L9.481 18.981L7.56 18.981L7.54 18.981L7.54 12.981L7.54 11.04L7.54 5.04L9.481 5.04L9.481 5.06L9.5 5.06L9.5 11.02L12.52 11.02L12.52 8.766Z", color: Color32::from_rgb(0x00, 0x00, 0x00) },
];

// CapCut 10.0 REA SVG: `/TimeLine/resources/Cursor/multi_cutLeft.svg` (`42×40` -> `40×40`, multi-clip left trim cursor)
const OPS_CURSOR_MULTI_CUT_LEFT: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M12.9372 6.37067V17.9707C12.9372 19.5842 13.8834 21.0478 15.3547 21.71C15.426 21.742 15.5065 21.6899 15.5065 21.6118V12.1707V2.72957C15.5065 2.65147 15.426 2.59938 15.3547 2.63143C13.8834 3.29365 12.9372 4.75717 12.9372 6.37067ZM6.13925 12.2797C6.09668 12.2138 6.09667 12.129 6.13921 12.063L7.89133 9.34488C7.95117 9.25204 7.92442 9.12827 7.83158 9.06842L6.23462 8.039C6.14178 7.97916 6.018 8.0059 5.95816 8.09874L3.7344 11.5485L3.4025 12.0634C3.35996 12.1294 3.35997 12.2142 3.40254 12.2802L3.73459 12.7949L5.9583 16.2423C6.01817 16.3352 6.14195 16.3619 6.23478 16.302L7.83143 15.2721C7.92425 15.2122 7.95096 15.0884 7.89109 14.9956L6.13925 12.2797ZM21.8614 12.2797C21.904 12.2138 21.904 12.129 21.8615 12.063L20.1093 9.34488C20.0495 9.25204 20.0763 9.12827 20.1691 9.06842L21.7661 8.039C21.8589 7.97916 21.9827 8.0059 22.0425 8.09874L24.2663 11.5485L24.5982 12.0634C24.6407 12.1294 24.6407 12.2142 24.5981 12.2802L24.2661 12.7949L22.0424 16.2423C21.9825 16.3352 21.8587 16.3619 21.7659 16.302L20.1692 15.2721C20.0764 15.2122 20.0497 15.0884 20.1096 14.9956L21.8614 12.2797ZM19.9995 30.37C19.9995 30.4805 20.0891 30.57 20.1995 30.57H31.7995C31.91 30.57 31.9995 30.4805 31.9995 30.37V28.2C31.9995 28.0895 31.91 28 31.7995 28H20.1995C20.0891 28 19.9995 28.0895 19.9995 28.2V30.37ZM28.0005 25.37C28.0005 25.4805 27.9109 25.57 27.8005 25.57H20.2005C20.09 25.57 20.0005 25.4805 20.0005 25.37V23.2C20.0005 23.0895 20.09 23 20.2005 23H27.8005C27.9109 23 28.0005 23.0895 28.0005 23.2V25.37Z",
        width: 1.8,
        color: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    },
    DrawOp::FillEvenOdd {
        path: "M12.9372 6.37067V17.9707C12.9372 19.5842 13.8834 21.0478 15.3547 21.71C15.426 21.742 15.5065 21.6899 15.5065 21.6118V12.1707V2.72957C15.5065 2.65147 15.426 2.59938 15.3547 2.63143C13.8834 3.29365 12.9372 4.75717 12.9372 6.37067ZM6.13925 12.2797C6.09668 12.2138 6.09667 12.129 6.13921 12.063L7.89133 9.34488C7.95117 9.25204 7.92442 9.12827 7.83158 9.06842L6.23462 8.039C6.14178 7.97916 6.018 8.0059 5.95816 8.09874L3.7344 11.5485L3.4025 12.0634C3.35996 12.1294 3.35997 12.2142 3.40254 12.2802L3.73459 12.7949L5.9583 16.2423C6.01817 16.3352 6.14195 16.3619 6.23478 16.302L7.83143 15.2721C7.92425 15.2122 7.95096 15.0884 7.89109 14.9956L6.13925 12.2797ZM21.8614 12.2797C21.904 12.2138 21.904 12.129 21.8615 12.063L20.1093 9.34488C20.0495 9.25204 20.0763 9.12827 20.1691 9.06842L21.7661 8.039C21.8589 7.97916 21.9827 8.0059 22.0425 8.09874L24.2663 11.5485L24.5982 12.0634C24.6407 12.1294 24.6407 12.2142 24.5981 12.2802L24.2661 12.7949L22.0424 16.2423C21.9825 16.3352 21.8587 16.3619 21.7659 16.302L20.1692 15.2721C20.0764 15.2122 20.0497 15.0884 20.1096 14.9956L21.8614 12.2797ZM19.9995 30.37C19.9995 30.4805 20.0891 30.57 20.1995 30.57H31.7995C31.91 30.57 31.9995 30.4805 31.9995 30.37V28.2C31.9995 28.0895 31.91 28 31.7995 28H20.1995C20.0891 28 19.9995 28.0895 19.9995 28.2V30.37ZM28.0005 25.37C28.0005 25.4805 27.9109 25.57 27.8005 25.57H20.2005C20.09 25.57 20.0005 25.4805 20.0005 25.37V23.2C20.0005 23.0895 20.09 23 20.2005 23H27.8005C27.9109 23 28.0005 23.0895 28.0005 23.2V25.37Z",
        color: Color32::from_rgb(0x00, 0x00, 0x00),
    },
];

// CapCut 10.0 REA SVG: `/TimeLine/resources/Cursor/multi_cutRight.svg` (`42×40` -> `40×40`, multi-clip right trim cursor)
const OPS_CURSOR_MULTI_CUT_RIGHT: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M13.089 2.63143C14.5603 3.29365 15.5066 4.75717 15.5066 6.37067V17.9707C15.5066 19.5842 14.5603 21.0478 13.089 21.71C13.0178 21.742 12.9372 21.6899 12.9372 21.6118V12.1707V2.72957C12.9372 2.65147 13.0178 2.59938 13.089 2.63143ZM6.13925 12.2797C6.09668 12.2138 6.09667 12.129 6.13921 12.063L7.89133 9.34488C7.95117 9.25204 7.92442 9.12827 7.83158 9.06842L6.23462 8.039C6.14178 7.97916 6.018 8.0059 5.95816 8.09874L3.7344 11.5485L3.4025 12.0634C3.35996 12.1294 3.35997 12.2142 3.40254 12.2802L3.73459 12.7949L5.9583 16.2423C6.01817 16.3352 6.14195 16.3619 6.23478 16.302L7.83143 15.2721C7.92425 15.2122 7.95096 15.0884 7.89109 14.9956L6.13925 12.2797ZM21.8614 12.2797C21.904 12.2138 21.904 12.129 21.8615 12.063L20.1093 9.34488C20.0495 9.25204 20.0763 9.12827 20.1691 9.06842L21.7661 8.039C21.8589 7.97916 21.9827 8.0059 22.0425 8.09874L24.2663 11.5485L24.5982 12.0634C24.6407 12.1294 24.6407 12.2142 24.5981 12.2802L24.2661 12.7949L22.0424 16.2423C21.9825 16.3352 21.8587 16.3619 21.7659 16.302L20.1692 15.2721C20.0764 15.2122 20.0497 15.0884 20.1096 14.9956L21.8614 12.2797ZM19.9995 30.37C19.9995 30.4805 20.0891 30.57 20.1995 30.57H31.7995C31.91 30.57 31.9995 30.4805 31.9995 30.37V28.2C31.9995 28.0895 31.91 28 31.7995 28H20.1995C20.0891 28 19.9995 28.0895 19.9995 28.2V30.37ZM28.0005 25.37C28.0005 25.4805 27.9109 25.57 27.8005 25.57H20.2005C20.09 25.57 20.0005 25.4805 20.0005 25.37V23.2C20.0005 23.0895 20.09 23 20.2005 23H27.8005C27.9109 23 28.0005 23.0895 28.0005 23.2V25.37Z",
        width: 1.8,
        color: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    },
    DrawOp::FillEvenOdd {
        path: "M13.089 2.63143C14.5603 3.29365 15.5066 4.75717 15.5066 6.37067V17.9707C15.5066 19.5842 14.5603 21.0478 13.089 21.71C13.0178 21.742 12.9372 21.6899 12.9372 21.6118V12.1707V2.72957C12.9372 2.65147 13.0178 2.59938 13.089 2.63143ZM6.13925 12.2797C6.09668 12.2138 6.09667 12.129 6.13921 12.063L7.89133 9.34488C7.95117 9.25204 7.92442 9.12827 7.83158 9.06842L6.23462 8.039C6.14178 7.97916 6.018 8.0059 5.95816 8.09874L3.7344 11.5485L3.4025 12.0634C3.35996 12.1294 3.35997 12.2142 3.40254 12.2802L3.73459 12.7949L5.9583 16.2423C6.01817 16.3352 6.14195 16.3619 6.23478 16.302L7.83143 15.2721C7.92425 15.2122 7.95096 15.0884 7.89109 14.9956L6.13925 12.2797ZM21.8614 12.2797C21.904 12.2138 21.904 12.129 21.8615 12.063L20.1093 9.34488C20.0495 9.25204 20.0763 9.12827 20.1691 9.06842L21.7661 8.039C21.8589 7.97916 21.9827 8.0059 22.0425 8.09874L24.2663 11.5485L24.5982 12.0634C24.6407 12.1294 24.6407 12.2142 24.5981 12.2802L24.2661 12.7949L22.0424 16.2423C21.9825 16.3352 21.8587 16.3619 21.7659 16.302L20.1692 15.2721C20.0764 15.2122 20.0497 15.0884 20.1096 14.9956L21.8614 12.2797ZM19.9995 30.37C19.9995 30.4805 20.0891 30.57 20.1995 30.57H31.7995C31.91 30.57 31.9995 30.4805 31.9995 30.37V28.2C31.9995 28.0895 31.91 28 31.7995 28H20.1995C20.0891 28 19.9995 28.0895 19.9995 28.2V30.37ZM28.0005 25.37C28.0005 25.4805 27.9109 25.57 27.8005 25.57H20.2005C20.09 25.57 20.0005 25.4805 20.0005 25.37V23.2C20.0005 23.0895 20.09 23 20.2005 23H27.8005C27.9109 23 28.0005 23.0895 28.0005 23.2V25.37Z",
        color: Color32::from_rgb(0x00, 0x00, 0x00),
    },
];

// CapCut 10.0 REA SVG: `/TimeLine/resources/Cursor/cut.svg` (`21×21`, hotspot `(0, 8)`, +45° diagonal razor blade)
const OPS_CURSOR_SPLIT_CUT: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M19.297 11.893L16.836 14.354L14.578 15.159L13.792 17.398L12.310 18.880L1.766 8.467L3.269 6.857L5.719 6.273L6.314 3.804L8.761 1.357Z",
        color: Color32::from_rgb(0x00, 0x00, 0x00),
    },
    DrawOp::Stroke {
        path: "M19.297 11.893L16.836 14.354L14.578 15.159L13.792 17.398L12.310 18.880L1.766 8.467L3.269 6.857L5.719 6.273L6.314 3.804L8.761 1.357Z",
        width: 1.1,
        color: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    },
    DrawOp::Stroke {
        path: "M6.376 3.605L16.685 13.914",
        width: 1.0,
        color: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    },
    DrawOp::Stroke {
        path: "M11.805 9.035L8.324 12.516",
        width: 1.5,
        color: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    },
];

// CapCut 10.0 REA SVG: `/TimeLine/resources/Cursor/forwardSelectPointer.svg` (`24×24`, hotspot `(4, 8)`, Select leftward `[`)
const OPS_CURSOR_SELECT_LEFTWARD: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M15.5 6H12.5V4L6.5 7L12.5 10V8H15.5V6Z",
        color: Color32::from_rgb(0x00, 0x00, 0x00),
    },
    DrawOp::Stroke {
        path: "M15.5 5.5H16V6V8V8.5H15.5H13V10V10.809L12.2764 10.4472L6.27639 7.44721L5.38197 7L6.27639 6.55279L12.2764 3.55279L13 3.19098V4V5.5H15.5Z",
        width: 1.0,
        color: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    },
    DrawOp::FillNonZero {
        path: "M17.5 15H14.5V13L8.5 16L14.5 19V17H17.5V15Z",
        color: Color32::from_rgb(0x00, 0x00, 0x00),
    },
    DrawOp::Stroke {
        path: "M17.5 14.5H18V15V17V17.5H17.5H15V19V19.809L14.2764 19.4472L8.27639 16.4472L7.38197 16L8.27639 15.5528L14.2764 12.5528L15 12.191V13V14.5H17.5Z",
        width: 1.0,
        color: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    },
];

// CapCut 10.0 REA SVG: `/TimeLine/resources/Cursor/backwardSelectPointer.svg` (`24×24`, hotspot `(19, 8)`, Select rightward `]`)
const OPS_CURSOR_SELECT_RIGHTWARD: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M8.5 6H11.5V4L17.5 7L11.5 10V8H8.5V6Z",
        color: Color32::from_rgb(0x00, 0x00, 0x00),
    },
    DrawOp::Stroke {
        path: "M11 4V5.5H8.5H8V6V8V8.5H8.5H11V10V10.809L11.7236 10.4472L17.7236 7.44721L18.618 7L17.7236 6.55279L11.7236 3.55279L11 3.19098V4Z",
        width: 1.0,
        color: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    },
    DrawOp::FillNonZero {
        path: "M6.5 15H9.5V13L15.5 16L9.5 19V17H6.5V15Z",
        color: Color32::from_rgb(0x00, 0x00, 0x00),
    },
    DrawOp::Stroke {
        path: "M9 13V14.5H6.5H6V15V17V17.5H6.5H9V19V19.809L9.72361 19.4472L15.7236 16.4472L16.618 16L15.7236 15.5528L9.72361 12.5528L9 12.191V13Z",
        width: 1.0,
        color: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    },
];

// CapCut 9.9 REA SVG: `/TimeLine/resources/Canvas/L-S.svg` (`3×18` left rough-cut handle tab outside cyan border)
const OPS_MEDIA_HANDLE_LEFT: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M3 0C1.34315 0 0 1.34315 0 3L0 15C0 16.6569 1.34315 18 3 18L3 0Z", color: Color32::from_rgb(0xFF, 0xFF, 0xFF) },
    DrawOp::FillNonZero { path: "M1 5.5L2 5.5L2 6.5L1 6.5ZM1 7L2 7L2 8L1 8ZM1 8.5L2 8.5L2 9.5L1 9.5ZM1 10L2 10L2 11L1 11ZM1 11.5L2 11.5L2 12.5L1 12.5Z", color: Color32::from_rgb(0xB2, 0xB2, 0xB2) },
];

// CapCut 9.9 REA SVG: `/TimeLine/resources/Canvas/R-S.svg` (`3×18` right rough-cut handle tab outside cyan border)
const OPS_MEDIA_HANDLE_RIGHT: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M0 0C1.65685 0 3 1.34315 3 3L3 15C3 16.6569 1.65685 18 0 18L0 0Z", color: Color32::from_rgb(0xFF, 0xFF, 0xFF) },
    DrawOp::FillNonZero { path: "M1 5.5L2 5.5L2 6.5L1 6.5ZM1 7L2 7L2 8L1 8ZM1 8.5L2 8.5L2 9.5L1 9.5ZM1 10L2 10L2 11L1 11ZM1 11.5L2 11.5L2 12.5L1 12.5Z", color: Color32::from_rgb(0xB2, 0xB2, 0xB2) },
];

// CapCut 9.9 REA SVG: `/MaterialPanel/resource/Base/add.svg` (`18×18`, `#FFFFFF`, `stroke-width: 1.35`, `stroke-linecap: square`)
// Exact square-capped cross: horizontal `(4.725..13.275, 8.325..9.675)` + vertical `(8.325..9.675, 4.725..13.275)`.
const OPS_MEDIA_CARD_ADD: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M4.725 8.325L13.275 8.325L13.275 9.675L4.725 9.675ZM8.325 4.725L9.675 4.725L9.675 13.275L8.325 13.275Z",
        color: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    },
];

// CapCut 10.0 REA SVG: `/TimeLine/resources/Drag/video.svg` (`24×24`, `VECreator.dll` QRC `0x9550bb4`)
const OPS_DRAG_TYPE_VIDEO: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M6.61816 7.70312H6.11816V8.20312V15.8007V16.3007H6.61816H17.3814H17.8814V15.8007V8.20312V7.70312H17.3814H6.61816ZM7.11816 15.3007V8.70312H16.8814V15.3007H7.11816ZM10.8893 13.8706L13.7015 12.0012L10.8893 10.1317V13.8706Z",
        color: Color32::WHITE,
    },
];

// CapCut 10.0 REA SVG: `/TimeLine/resources/Drag/photo.svg` (`24×24`, `VECreator.dll` QRC `0x9550a61`)
const OPS_DRAG_TYPE_PHOTO: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M6.53027 8.20703H17.29027V15.80703H6.53027Z",
        width: 1.0,
        color: Color32::WHITE,
    },
    DrawOp::Stroke {
        path: "M6.51318 14.6312L9.60566 11.8996L12.772 13.8308L15.8949 11.5234",
        width: 1.0,
        color: Color32::WHITE,
    },
    DrawOp::Ellipse {
        cx: 12.4091,
        cy: 10.5624,
        rx: 0.996039,
        ry: 0.996039,
        color: Color32::WHITE,
    },
];

// CapCut 10.0 REA SVG: `/TimeLine/resources/Drag/audio.svg` (`24×24`, `VECreator.dll` QRC `0x9550e45`)
const OPS_DRAG_TYPE_AUDIO: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M13.2219 13.2367L13.2217 7.7832L15.7084 9.30189",
        width: 1.0,
        color: Color32::WHITE,
    },
    DrawOp::Stroke {
        path: "M13.2222 13.238C13.2222 14.4439 12.2447 15.4215 11.0389 15.4215C9.833 15.4215 8.85547 14.4439 8.85547 13.238C8.85547 12.0322 9.833 11.0547 11.0389 11.0547C11.2993 11.0547 11.549 11.1003 11.7806 11.1839",
        width: 1.0,
        color: Color32::WHITE,
    },
];

// CapCut 10.0 REA SVG: `/TimeLine/resources/Drag/folder.svg` (`16×14`, `VECreator.dll` QRC `0x9550d3f`)
const OPS_DRAG_TYPE_FOLDER: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M1.22754 1.67969H6.30693L9.12882 3.36009H14.7726V12.3222H1.22754L1.22754 1.67969Z",
        width: 1.5,
        color: Color32::WHITE,
    },
];

// CapCut 9.9 REA SVG: `/TimeLine/resources/Canvas/TrackHeader/video.svg` (`16×16`)
const OPS_TH_VIDEO: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M2.635 3.827L13.365 3.827L13.365 12.173L2.635 12.173Z",
        width: 0.955,
        color: Color32::from_rgb(0x80, 0x80, 0x80),
    },
    DrawOp::FillEvenOdd {
        path: "M9.687 8.000L6.739 9.960L6.739 6.040L9.687 8.000Z",
        color: Color32::from_rgb(0x80, 0x80, 0x80),
    },
];

// CapCut 10.0 REA SVG: `/TimeLine/resources/Canvas/TrackHeader/audio.svg` (`16×16`, `#808080`)
const OPS_TH_AUDIO: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M7.36777 2.99307C4.89194 3.30355 2.97634 5.4172 2.97634 7.97735C2.97634 10.7518 5.22544 13.001 7.99995 13.001C10.7744 13.001 13.0236 10.7518 13.0236 7.97735C13.0236 7.075 12.7861 6.22981 12.3708 5.49905L13.3941 4.91743C13.9075 5.8208 14.2006 6.86577 14.2006 7.97735C14.2006 11.4019 11.4245 14.178 7.99995 14.178C4.57538 14.178 1.79932 11.4019 1.79932 7.97735C1.79932 4.81637 4.16405 2.20859 7.22132 1.8252L7.36777 2.99307ZM8.64941 2.49995L9.36597 1.92554C10.5724 2.19445 11.6453 2.81427 12.4725 3.67104L11.6258 4.48859C11.1238 3.96866 10.5112 3.55717 9.82644 3.29175V8.62155H9.82587C9.82621 8.63668 9.82638 8.65185 9.82638 8.66706C9.82638 9.7715 8.93106 10.6669 7.82658 10.6669C6.7221 10.6669 5.82678 9.7715 5.82678 8.66706C5.82678 7.56258 6.72214 6.6673 7.82658 6.6673C8.11989 6.6673 8.39845 6.73044 8.64941 6.84388V2.49995ZM7.00381 8.66706C7.00381 8.21267 7.37215 7.84433 7.82658 7.84433C8.28101 7.84433 8.64935 8.21267 8.64935 8.66706C8.64935 9.12149 8.28097 9.48987 7.82658 9.48987C7.37219 9.48987 7.00381 9.12149 7.00381 8.66706Z",
        color: Color32::from_rgb(0x80, 0x80, 0x80),
    },
];

// CapCut 10.0 REA SVG: `/TimeLine/resources/Canvas/TrackHeader/text.svg` (`16×16`, `#808080`, `VECreator.dll @ 0x960ee53`)
const OPS_TH_TEXT: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M10.3311 4.14707H14.9654",
        width: 1.06477,
        color: Color32::from_rgb(0x80, 0x80, 0x80),
    },
    DrawOp::Stroke {
        path: "M10.3311 12.4889H14.9654",
        width: 1.06477,
        color: Color32::from_rgb(0x80, 0x80, 0x80),
    },
    DrawOp::Stroke {
        path: "M12.6482 4.1471V12.4878",
        width: 1.06477,
        color: Color32::from_rgb(0x80, 0x80, 0x80),
    },
    DrawOp::FillNonZero {
        path: "M7.46496 12.9239V12.6392C6.82368 12.593 6.40813 12.4968 6.21831 12.3506C6.02849 12.2044 5.93358 11.826 5.93358 11.2155V4.30938H6.81085C7.72403 4.30938 8.32299 4.43635 8.60771 4.6903C8.89244 4.94424 9.12715 5.4919 9.31184 6.33326H9.68891L9.60426 3.65527H0.700743L0.608398 6.33326H0.993166C1.1522 5.48677 1.38948 4.93783 1.70499 4.68645C2.0205 4.43507 2.61432 4.30938 3.48646 4.30938H4.36373V11.0308C4.36373 11.7132 4.28165 12.139 4.11748 12.3083C3.95331 12.4776 3.53776 12.5879 2.87083 12.6392V12.9239H7.46496Z",
        color: Color32::from_rgb(0x80, 0x80, 0x80),
    },
];

// CapCut 10.2 REA SVG: `/TimeLine/resources/Canvas/TrackHeader/sticker.svg` (`16×16`, `#808080`)
const OPS_TH_STICKER: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M7.89596 2.38379C10.73624 2.38379 13.03874 4.68629 13.03874 7.52657C13.03874 10.36685 10.73624 12.66935 7.89596 12.66935C5.05568 12.66935 2.75318 10.36685 2.75318 7.52657C2.75318 4.68629 5.05568 2.38379 7.89596 2.38379Z",
        width: 1.09,
        color: Color32::from_rgb(0x80, 0x80, 0x80),
    },
    DrawOp::Stroke {
        path: "M7.896 2.38379C7.896 2.38379 7.96677 5.39989 9.53885 6.95491C11.1109 8.50994 13.0388 7.83822 13.0388 7.83822",
        width: 1.09,
        color: Color32::from_rgb(0x80, 0x80, 0x80),
    },
];

// CapCut 9.9 REA SVG: `/TimeLine/resources/Canvas/TrackHeader/lockOff.svg` (`16×16`)
const OPS_TH_LOCK_OFF: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M4.819 7.490L11.181 7.490L11.181 11.280L4.819 11.280Z",
        width: 1.273,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
    DrawOp::Stroke {
        path: "M9.909 6.250L9.909 5.992C9.909 4.938 9.054 4.083 8.000 4.083C6.946 4.083 6.091 4.938 6.091 5.992L6.091 7.250",
        width: 1.273,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

// CapCut 9.9 REA SVG: `/TimeLine/resources/Canvas/TrackHeader/lockOn.svg` (`16×16`)
const OPS_TH_LOCK_ON: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M4.819 7.490L11.181 7.490L11.181 11.280L4.819 11.280Z",
        color: Color32::from_rgb(0x00, 0xC1, 0xCD),
    },
    DrawOp::Stroke {
        path: "M4.819 7.490L11.181 7.490L11.181 11.280L4.819 11.280Z",
        width: 1.273,
        color: Color32::from_rgb(0x00, 0xC1, 0xCD),
    },
    DrawOp::Stroke {
        path: "M9.909 7.250L9.909 5.992C9.909 4.938 9.054 4.083 8.000 4.083C6.946 4.083 6.091 4.938 6.091 5.992L6.091 7.250",
        width: 1.273,
        color: Color32::from_rgb(0x00, 0xC1, 0xCD),
    },
];

// CapCut 9.9 REA SVG: `/TimeLine/resources/Canvas/TrackHeader/hideOff.svg` (`16×16`)
const OPS_TH_HIDE_OFF: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M8 11.246C11.102 11.246 13.117 8.758 13.117 8C13.117 7.242 11.098 4.754 8 4.754C4.949 4.754 2.883 7.242 2.883 8C2.883 8.758 4.949 11.246 8 11.246ZM8 10.336C5.754 10.336 4.031 8.504 4.031 8C4.031 7.578 5.754 5.664 8 5.664C10.246 5.664 11.973 7.578 11.973 8C11.973 8.504 10.246 10.336 8 10.336ZM8.004 9.863C9.039 9.863 9.867 9.012 9.867 8C9.867 6.961 9.039 6.141 8.004 6.141C6.965 6.141 6.133 6.961 6.133 8C6.137 9.012 6.965 9.863 8.004 9.863ZM8 8.570C7.684 8.570 7.426 8.313 7.426 8C7.426 7.684 7.684 7.426 8 7.426C8.316 7.426 8.574 7.684 8.574 8C8.574 8.313 8.316 8.570 8 8.570Z",
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

// CapCut 9.9 REA SVG: `/TimeLine/resources/Canvas/TrackHeader/hideOn.svg` (`16×16`)
const OPS_TH_HIDE_ON: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M10.971 11.409C11.092 11.530 11.287 11.534 11.404 11.409C11.529 11.280 11.525 11.097 11.404 10.976L5.014 4.589C4.893 4.468 4.697 4.468 4.576 4.589C4.459 4.702 4.459 4.905 4.576 5.022L10.971 11.409ZM11.315 10.194C12.389 9.452 13.049 8.476 13.049 8.050C13.049 7.300 11.049 4.847 7.998 4.847C7.369 4.847 6.783 4.952 6.252 5.124L7.338 6.214C7.545 6.136 7.768 6.093 8.002 6.093C9.088 6.093 9.971 6.960 9.971 8.050C9.971 8.284 9.928 8.507 9.842 8.714L11.315 10.194ZM7.998 11.253C8.662 11.253 9.275 11.136 9.826 10.944L8.732 9.851C8.510 9.952 8.260 10.007 8.002 10.007C6.912 10.007 6.029 9.112 6.029 8.050C6.029 7.784 6.084 7.534 6.186 7.304L4.752 5.870C3.623 6.620 2.951 7.616 2.951 8.050C2.951 8.796 4.986 11.253 7.998 11.253ZM9.189 7.976C9.189 7.335 8.670 6.815 8.025 6.815C7.998 6.815 7.971 6.815 7.943 6.819L9.182 8.058C9.186 8.030 9.189 8.003 9.189 7.976ZM6.799 8.022C6.799 8.663 7.326 9.183 7.963 9.183C7.994 9.183 8.021 9.179 8.053 9.179L6.803 7.929C6.803 7.960 6.799 7.991 6.799 8.022Z",
        color: Color32::from_rgb(0x00, 0xC1, 0xCD),
    },
];

// CapCut 9.9 REA SVG: `/TimeLine/resources/Canvas/TrackHeader/muteOff.svg` (`16×16`)
const OPS_TH_MUTE_OFF: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M3.942 9.890L5.102 9.890C5.128 9.890 5.155 9.899 5.181 9.921L6.930 11.485C7.172 11.701 7.356 11.802 7.607 11.802C7.971 11.802 8.248 11.525 8.248 11.160L8.248 4.854C8.248 4.489 7.971 4.199 7.602 4.199C7.361 4.199 7.185 4.300 6.930 4.529L5.181 6.080C5.155 6.106 5.128 6.115 5.102 6.115L3.942 6.115C3.261 6.115 2.905 6.489 2.905 7.201L2.905 8.809C2.905 9.521 3.261 9.890 3.942 9.890ZM4.078 8.959C3.964 8.959 3.906 8.897 3.906 8.787L3.906 7.223C3.906 7.108 3.964 7.047 4.078 7.047L5.326 7.047C5.449 7.047 5.532 7.025 5.629 6.937L7.123 5.570C7.141 5.553 7.163 5.544 7.189 5.544C7.220 5.544 7.246 5.566 7.246 5.605L7.246 10.396C7.246 10.435 7.220 10.461 7.189 10.461C7.167 10.461 7.145 10.453 7.123 10.431L5.629 9.073C5.537 8.985 5.449 8.959 5.326 8.959L4.078 8.959ZM11.531 11.116C11.773 11.257 12.063 11.200 12.221 10.962C12.779 10.141 13.096 9.090 13.096 7.996C13.096 6.902 12.779 5.843 12.221 5.030C12.063 4.792 11.773 4.735 11.531 4.876C11.267 5.030 11.237 5.351 11.417 5.641C11.843 6.295 12.089 7.126 12.089 7.996C12.089 8.862 11.839 9.692 11.417 10.352C11.237 10.637 11.267 10.958 11.531 11.116ZM9.677 9.960C9.909 10.106 10.195 10.048 10.349 9.837C10.705 9.345 10.916 8.690 10.916 7.996C10.916 7.302 10.705 6.647 10.349 6.150C10.195 5.939 9.909 5.887 9.677 6.032C9.426 6.190 9.369 6.493 9.575 6.827C9.791 7.148 9.909 7.561 9.909 7.996C9.909 8.431 9.786 8.844 9.575 9.165C9.373 9.499 9.426 9.802 9.677 9.960Z",
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

// CapCut 9.9 REA SVG: `/TimeLine/resources/Canvas/TrackHeader/muteOn.svg` (`16×16`)
const OPS_TH_MUTE_ON: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M11.122 11.553C11.243 11.670 11.439 11.674 11.556 11.553C11.673 11.432 11.677 11.240 11.556 11.119L4.880 4.447C4.759 4.326 4.564 4.326 4.443 4.447C4.325 4.564 4.325 4.764 4.443 4.881L11.122 11.553ZM9.810 8.682L9.810 5.068C9.810 4.744 9.568 4.486 9.236 4.486C9.025 4.486 8.865 4.572 8.642 4.779L7.286 6.037C7.275 6.049 7.263 6.057 7.243 6.057L7.181 6.057L9.810 8.682ZM6.025 9.525L7.052 9.525C7.079 9.525 7.103 9.533 7.126 9.553L8.642 10.963C8.849 11.158 9.021 11.244 9.240 11.244C9.482 11.244 9.673 11.119 9.763 10.889L5.333 6.463C5.181 6.623 5.103 6.861 5.103 7.174L5.103 8.564C5.103 9.197 5.419 9.525 6.025 9.525Z",
        color: Color32::from_rgb(0x00, 0xC1, 0xCD),
    },
];

// CapCut 9.9 REA SVG: `/TextEditor/resources/more.svg` (`21×20`, 3 `#B2B2B2` dots)
const OPS_TH_MORE: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M5.771 8.636C6.524 8.636 7.134 9.247 7.134 10.000C7.134 10.753 6.524 11.364 5.771 11.364C5.018 11.364 4.407 10.753 4.407 10.000C4.407 9.247 5.018 8.636 5.771 8.636ZM10.316 8.636C11.069 8.636 11.680 9.247 11.680 10.000C11.680 10.753 11.069 11.364 10.316 11.364C9.563 11.364 8.952 10.753 8.952 10.000C8.952 9.247 9.563 8.636 10.316 8.636ZM14.862 8.636C15.615 8.636 16.225 9.247 16.225 10.000C16.225 10.753 15.615 11.364 14.862 11.364C14.108 11.364 13.498 10.753 13.498 10.000C13.498 9.247 14.108 8.636 14.862 8.636Z",
        color: Color32::from_rgb(0xB2, 0xB2, 0xB2),
    },
];

// CapCut 9.9 REA SVG: `/TimeLine/resources/Canvas/TrackHeader/btncoverEdit.svg` (`18×18`)
const OPS_TH_COVER_EDIT: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M10.849 2.841L13.917 5.896L7.444 12.336L4.178 12.533L4.376 9.281L10.849 2.841ZM3.139 15.727L14.289 15.727",
        width: 1.5,
        color: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    },
];

// CapCut 10.1 REA SVG: `/TimeLine/resources/Canvas/TrackHeader/btncoverDel.svg` (`12×12`, also `btnSegmentDel.svg`)
const OPS_TH_COVER_DEL: &[DrawOp] = &[
    DrawOp::Ellipse {
        cx: 6.0,
        cy: 6.0,
        rx: 6.0,
        ry: 6.0,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
    DrawOp::FillEvenOdd {
        path: "M6.00063 6.9189L7.54101 8.45928L8.46025 7.54004L6.91987 5.99966L8.46025 4.45928L7.54101 3.54004L6.00063 5.08043L4.46025 3.54004L3.54102 4.45928L5.0814 5.99966L3.54102 7.54004L4.46025 8.45928L6.00063 6.9189Z",
        color: Color32::from_rgb(0x99, 0x99, 0x99),
    },
];

// CapCut 9.9 REA SVG: `/FunctionPanel/resources/reset.svg` (`23×22`)
const OPS_INSP_RESET: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M9.806 10.320L6.007 10.670C6.131 8.893 7.108 7.208 8.767 6.250C11.418 4.719 14.808 5.628 16.339 8.279C17.870 10.931 16.962 14.321 14.310 15.852C12.109 17.123 9.399 16.713 7.666 15.020",
        width: 1.3,
        color: Color32::from_rgb(0xB8, 0xB8, 0xBE),
    },
];

// CapCut 9.9 REA SVGs: `/FunctionPanel/resources/segAlign*.svg` (`26..27×23`)
const OPS_INSP_ALIGN_LEFT: &[DrawOp] = &[
    DrawOp::Stroke { path: "M9.5 9.805L19.5 9.805M9.5 13.805L15.5 13.805", width: 2.0, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M7.5 5.805L7.5 17.805", width: 1.3, color: Color32::from_rgb(0xFF, 0xFF, 0xFF) },
];
const OPS_INSP_ALIGN_HCENTER: &[DrawOp] = &[
    DrawOp::Stroke { path: "M7.338 9.730L19.338 9.730M9.338 13.731L17.338 13.731", width: 2.0, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M13.338 5.730L13.338 17.731", width: 1.3, color: Color32::from_rgb(0xFF, 0xFF, 0xFF) },
];
const OPS_INSP_ALIGN_RIGHT: &[DrawOp] = &[
    DrawOp::Stroke { path: "M17.175 9.805L7.175 9.805M17.175 13.805L11.175 13.805", width: 2.0, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M19.175 5.805L19.175 17.805", width: 1.3, color: Color32::from_rgb(0xFF, 0xFF, 0xFF) },
];
const OPS_INSP_ALIGN_TOP: &[DrawOp] = &[
    DrawOp::Stroke { path: "M11.088 8.230L11.088 18.231M15.088 8.230L15.088 14.231", width: 2.0, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M7.087 6.230L19.088 6.230", width: 1.3, color: Color32::from_rgb(0xFF, 0xFF, 0xFF) },
];
const OPS_INSP_ALIGN_VCENTER: &[DrawOp] = &[
    DrawOp::Stroke { path: "M11.350 17.731L11.350 5.730M15.350 15.731L15.350 7.730", width: 2.0, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M7.350 11.731L19.350 11.731", width: 1.3, color: Color32::from_rgb(0xFF, 0xFF, 0xFF) },
];
const OPS_INSP_ALIGN_BOTTOM: &[DrawOp] = &[
    DrawOp::Stroke { path: "M12.125 15.731L12.125 5.730M16.125 15.731L16.125 9.730", width: 2.0, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M8.125 17.731L20.125 17.731", width: 1.3, color: Color32::from_rgb(0xFF, 0xFF, 0xFF) },
];
const OPS_INSP_DIST_H: &[DrawOp] = &[
    DrawOp::Stroke { path: "M9.0 17.75L9.0 5.75M17.0 17.75L17.0 5.75", width: 1.3, color: Color32::from_rgb(0x50, 0x50, 0x57) },
    DrawOp::Stroke { path: "M13.0 14.375L13.0 8.375", width: 2.0, color: Color32::from_rgb(0x50, 0x50, 0x57) },
];
const OPS_INSP_DIST_V: &[DrawOp] = &[
    DrawOp::Stroke { path: "M7.0 7.75L19.0 7.75M7.0 15.75L19.0 15.75", width: 1.3, color: Color32::from_rgb(0x50, 0x50, 0x57) },
    DrawOp::Stroke { path: "M10.0 11.75L16.0 11.75", width: 2.0, color: Color32::from_rgb(0x50, 0x50, 0x57) },
];

// CapCut 9.9 REA SVG: `/TimeLine/resources/Cursor/cutLeft.svg` (`24×24`, rough-cut left trim cursor)
const OPS_CURSOR_CUT_LEFT: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M13.310 22.000L13.190 21.950C11.576 21.225 10.538 19.619 10.540 17.850L10.540 6.200C10.538 4.431 11.576 2.825 13.190 2.100L13.270 2.100L13.400 2.100C13.682 2.100 13.910 2.328 13.910 2.610L13.910 21.440C13.910 21.575 13.856 21.705 13.761 21.801C13.665 21.896 13.535 21.950 13.400 21.950ZM19.870 16.610C19.757 16.611 19.646 16.580 19.550 16.520L17.950 15.520C17.816 15.433 17.723 15.296 17.690 15.140C17.659 14.985 17.688 14.825 17.770 14.690L19.460 12.000L17.770 9.390C17.688 9.250 17.666 9.083 17.709 8.926C17.753 8.770 17.858 8.638 18.000 8.560L19.600 7.560C19.696 7.501 19.807 7.470 19.920 7.470C20.125 7.467 20.317 7.569 20.430 7.740L22.980 11.740C23.110 11.937 23.110 12.193 22.980 12.390L20.430 16.390C20.285 16.540 20.074 16.604 19.870 16.560ZM4.130 16.610C3.925 16.613 3.733 16.511 3.620 16.340L1.070 12.340C0.941 12.139 0.941 11.881 1.070 11.680L3.620 7.680C3.733 7.509 3.925 7.407 4.130 7.410C4.243 7.410 4.354 7.441 4.450 7.500L6.050 8.500C6.184 8.586 6.278 8.722 6.312 8.878C6.346 9.033 6.316 9.196 6.230 9.330L4.540 12.000L6.230 14.610C6.312 14.745 6.341 14.905 6.310 15.060C6.277 15.216 6.184 15.353 6.050 15.440L4.450 16.440C4.354 16.500 4.243 16.531 4.130 16.530Z", color: Color32::from_rgb(0x04, 0x00, 0x00) },
    DrawOp::FillEvenOdd { path: "M13.400 2.450C13.459 2.455 13.505 2.501 13.510 2.560L13.510 21.440C13.505 21.499 13.459 21.545 13.400 21.550L13.350 21.550C11.881 20.886 10.938 19.422 10.940 17.810L10.940 6.200C10.938 4.588 11.881 3.124 13.350 2.460L13.400 2.460ZM19.870 7.850C19.938 7.849 20.002 7.883 20.040 7.940L22.600 11.940C22.639 12.008 22.639 12.092 22.600 12.160L20.040 16.160C20.002 16.217 19.938 16.251 19.870 16.250C19.837 16.259 19.803 16.259 19.770 16.250L18.170 15.250C18.080 15.187 18.053 15.065 18.110 14.970L19.860 12.260C19.899 12.192 19.899 12.108 19.860 12.040L18.110 9.170C18.055 9.078 18.081 8.959 18.170 8.900L19.770 7.900C19.803 7.891 19.837 7.891 19.870 7.900ZM4.130 7.900C4.163 7.891 4.197 7.891 4.230 7.900L5.830 8.900C5.919 8.959 5.945 9.078 5.890 9.170L4.140 11.890C4.101 11.958 4.101 12.042 4.140 12.110L5.890 14.820C5.947 14.915 5.920 15.037 5.830 15.100L4.230 16.100C4.197 16.109 4.163 16.109 4.130 16.100C4.085 16.105 4.039 16.095 4.000 16.070L1.440 12.070C1.401 12.002 1.401 11.918 1.440 11.850L4.000 7.930C4.038 7.873 4.102 7.839 4.170 7.840ZM13.400 1.650L13.230 1.650L13.030 1.730C11.273 2.523 10.142 4.272 10.140 6.200L10.140 17.800C10.137 19.721 11.254 21.468 13.000 22.270L13.150 22.340L13.370 22.340C13.611 22.340 13.843 22.244 14.013 22.073C14.184 21.903 14.280 21.671 14.280 21.430L14.280 2.560C14.280 2.319 14.184 2.087 14.013 1.917C13.843 1.746 13.611 1.650 13.370 1.650ZM19.870 7.000C19.678 7.000 19.491 7.056 19.330 7.160L17.740 8.160C17.277 8.459 17.143 9.076 17.440 9.540L19.000 12.000L17.460 14.390C17.163 14.854 17.297 15.471 17.760 15.770L19.350 16.770C19.511 16.874 19.698 16.930 19.890 16.930C20.228 16.932 20.544 16.762 20.730 16.480L23.290 12.480C23.501 12.151 23.501 11.729 23.290 11.400L20.730 7.400C20.529 7.131 20.206 6.980 19.870 7.000ZM4.130 7.000C3.792 6.998 3.476 7.168 3.290 7.450L0.730 11.450C0.519 11.779 0.519 12.201 0.730 12.530L3.290 16.530C3.476 16.812 3.792 16.982 4.130 16.980C4.322 16.980 4.509 16.924 4.670 16.820L6.260 15.820C6.723 15.521 6.857 14.904 6.560 14.440L5.000 12.000L6.560 9.610C6.857 9.146 6.723 8.529 6.260 8.230L4.670 7.230C4.517 7.101 4.329 7.021 4.130 7.000Z", color: Color32::from_rgb(0xFF, 0xFF, 0xFF) },
];

// CapCut 9.9 REA SVG: `/TimeLine/resources/Cursor/cutRight.svg` (`24×24`, rough-cut right trim cursor)
const OPS_CURSOR_CUT_RIGHT: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M11.000 22.000C10.866 22.000 10.737 21.946 10.643 21.850C10.549 21.754 10.497 21.624 10.500 21.490L10.500 2.560C10.497 2.426 10.549 2.296 10.643 2.200C10.737 2.104 10.866 2.050 11.000 2.050L11.090 2.050L11.210 2.100C12.826 2.824 13.867 4.429 13.870 6.200L13.870 17.800C13.867 19.571 12.826 21.176 11.210 21.900L11.130 21.900ZM19.830 16.610C19.717 16.611 19.606 16.580 19.510 16.520L17.910 15.520C17.776 15.433 17.683 15.296 17.650 15.140C17.619 14.985 17.648 14.825 17.730 14.690L19.460 12.000L17.770 9.390C17.688 9.250 17.666 9.083 17.709 8.926C17.753 8.770 17.858 8.638 18.000 8.560L19.600 7.560C19.696 7.501 19.807 7.470 19.920 7.470C20.125 7.467 20.317 7.569 20.430 7.740L22.980 11.740C23.110 11.937 23.110 12.193 22.980 12.390L20.430 16.390C20.285 16.540 20.074 16.604 19.870 16.560ZM4.090 16.610C3.885 16.613 3.693 16.511 3.580 16.340L1.030 12.340C0.900 12.143 0.900 11.887 1.030 11.690L3.580 7.690C3.693 7.519 3.885 7.417 4.090 7.420C4.203 7.420 4.314 7.451 4.410 7.510L6.010 8.510C6.144 8.596 6.238 8.732 6.272 8.888C6.306 9.043 6.276 9.206 6.190 9.340L4.550 12.000L6.230 14.610C6.316 14.744 6.346 14.907 6.312 15.062C6.278 15.218 6.184 15.354 6.050 15.440L4.450 16.440C4.354 16.500 4.243 16.531 4.130 16.530Z", color: Color32::from_rgb(0x04, 0x00, 0x00) },
    DrawOp::FillEvenOdd { path: "M11.000 2.450L11.050 2.450C12.540 3.103 13.504 4.573 13.510 6.200L13.510 17.800C13.507 19.414 12.561 20.876 11.090 21.540L11.000 21.540C10.943 21.535 10.900 21.487 10.900 21.430L10.900 2.560C10.900 2.503 10.943 2.455 11.000 2.450ZM19.830 7.840C19.898 7.839 19.962 7.873 20.000 7.930L22.560 11.930C22.599 11.998 22.599 12.082 22.560 12.150L20.000 16.150C19.962 16.207 19.898 16.241 19.830 16.240C19.797 16.249 19.763 16.249 19.730 16.240L18.130 15.240C18.040 15.177 18.013 15.055 18.070 14.960L19.820 12.250C19.859 12.182 19.859 12.098 19.820 12.030L18.110 9.170C18.055 9.078 18.081 8.959 18.170 8.900L19.770 7.900C19.803 7.891 19.837 7.891 19.870 7.900ZM4.130 7.900C4.163 7.891 4.197 7.891 4.230 7.900L5.830 8.900C5.919 8.959 5.945 9.078 5.890 9.170L4.140 11.890C4.101 11.958 4.101 12.042 4.140 12.110L5.890 14.820C5.947 14.915 5.920 15.037 5.830 15.100L4.230 16.100C4.197 16.109 4.163 16.109 4.130 16.100C4.085 16.105 4.039 16.095 4.000 16.070L1.440 12.070C1.401 12.002 1.401 11.918 1.440 11.850L4.000 7.930C4.038 7.873 4.102 7.839 4.170 7.840ZM11.000 1.650C10.760 1.650 10.529 1.746 10.360 1.917C10.191 2.088 10.097 2.320 10.100 2.560L10.100 21.440C10.097 21.680 10.191 21.912 10.360 22.083C10.529 22.254 10.760 22.350 11.000 22.350L11.180 22.350L11.380 22.270C13.136 21.475 14.265 19.727 14.270 17.800L14.270 6.200C14.265 4.273 13.136 2.525 11.380 1.730L11.220 1.660ZM19.870 7.000C19.678 7.000 19.491 7.056 19.330 7.160L17.740 8.160C17.277 8.459 17.143 9.076 17.440 9.540L19.000 12.000L17.460 14.390C17.163 14.854 17.297 15.471 17.760 15.770L19.350 16.770C19.511 16.874 19.698 16.930 19.890 16.930C20.228 16.932 20.544 16.762 20.730 16.480L23.290 12.480C23.501 12.151 23.501 11.729 23.290 11.400L20.730 7.400C20.529 7.131 20.206 6.980 19.870 7.000ZM4.130 7.000C3.792 6.998 3.476 7.168 3.290 7.450L0.730 11.450C0.519 11.779 0.519 12.201 0.730 12.530L3.290 16.530C3.476 16.812 3.792 16.982 4.130 16.980C4.322 16.980 4.509 16.924 4.670 16.820L6.260 15.820C6.723 15.521 6.857 14.904 6.560 14.440L5.000 12.000L6.560 9.610C6.857 9.146 6.723 8.529 6.260 8.230L4.670 7.230C4.517 7.101 4.329 7.021 4.130 7.000Z", color: Color32::from_rgb(0xFF, 0xFF, 0xFF) },
];

// CapCut 9.9 REA SVG: `TimeLine\resources\Cursor\header_normal_pressed.svg` (`14×14`, solid white playhead cap)
const OPS_TL_PLAYHEAD_PRESSED: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M10 1C10.3 1 10.5 1.1 10.7 1.3C10.9 1.5 11 1.7 11 2L11 2L11 9C11 10.1 10.6 11.1 9.8 11.8C9.1 12.6 8.1 13 7 13C5.9 13 4.9 12.6 4.2 11.8C3.4 11.1 3 10.1 3 9L3 9L3 2C3 1.7 3.1 1.5 3.3 1.3C3.5 1.1 3.7 1 4 1L4 1L10 1Z", color: Color32::from_rgb(0xFF, 0xFF, 0xFF) },
    DrawOp::Stroke { path: "M10 1C10.3 1 10.5 1.1 10.7 1.3C10.9 1.5 11 1.7 11 2L11 2L11 9C11 10.1 10.6 11.1 9.8 11.8C9.1 12.6 8.1 13 7 13C5.9 13 4.9 12.6 4.2 11.8C3.4 11.1 3 10.1 3 9L3 9L3 2C3 1.7 3.1 1.5 3.3 1.3C3.5 1.1 3.7 1 4 1L4 1L10 1Z", width: 2.000, color: Color32::from_rgb(0xFF, 0xFF, 0xFF) },
];

// CapCut 10.0 REA SVG: `TimeLine\resources\Cursor\header_adsorb.svg` (`14×14`, `#00C1CD` snapped cap)
const OPS_TL_PLAYHEAD_ADSORB: &[DrawOp] = &[
    DrawOp::Stroke { path: "M10 1C10.3 1 10.5 1.1 10.7 1.3C10.9 1.5 11 1.7 11 2L11 2L11 9C11 10.1 10.6 11.1 9.8 11.8C9.1 12.6 8.1 13 7 13C5.9 13 4.9 12.6 4.2 11.8C3.4 11.1 3 10.1 3 9L3 9L3 2C3 1.7 3.1 1.5 3.3 1.3C3.5 1.1 3.7 1 4 1L4 1L10 1Z", width: 2.000, color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 10.0 REA SVG: `TimeLine\resources\Cursor\header_adsorb_pressed.svg` (`14×14`, solid `#00C1CD` snapped cap)
const OPS_TL_PLAYHEAD_ADSORB_PRESSED: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M10 1C10.3 1 10.5 1.1 10.7 1.3C10.9 1.5 11 1.7 11 2L11 2L11 9C11 10.1 10.6 11.1 9.8 11.8C9.1 12.6 8.1 13 7 13C5.9 13 4.9 12.6 4.2 11.8C3.4 11.1 3 10.1 3 9L3 9L3 2C3 1.7 3.1 1.5 3.3 1.3C3.5 1.1 3.7 1 4 1L4 1L10 1Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
    DrawOp::Stroke { path: "M10 1C10.3 1 10.5 1.1 10.7 1.3C10.9 1.5 11 1.7 11 2L11 2L11 9C11 10.1 10.6 11.1 9.8 11.8C9.1 12.6 8.1 13 7 13C5.9 13 4.9 12.6 4.2 11.8C3.4 11.1 3 10.1 3 9L3 9L3 2C3 1.7 3.1 1.5 3.3 1.3C3.5 1.1 3.7 1 4 1L4 1L10 1Z", width: 2.000, color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 9.9 REA SVG: `TimeLine\resources\Cursor\movable_cursor.svg` (`25×25`, horizontal scrub cursor)
const OPS_CURSOR_MOVABLE_HORIZONTAL: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M10.592 4.602L10.592 10.608L9.571 10.608L9.571 7.142L3.592 12.614L9.571 18.075L9.571 14.597L10.592 14.597L10.592 20.602L10.612 20.602L14.573 20.602L14.573 14.596L15.631 14.596L15.631 18.063L21.592 12.59L15.631 7.129L15.631 10.607L14.573 10.607L14.573 4.602L10.592 4.602Z", color: Color32::from_rgb(0xFF, 0xFF, 0xFF) },
    DrawOp::FillEvenOdd { path: "M19.932 12.59L16.612 9.367L16.612 11.621L13.592 11.621L13.592 5.661L13.573 5.661L13.573 5.641L11.632 5.641L11.632 11.641L8.572 11.641L8.572 9.361L5.252 12.612L8.572 15.836L8.572 13.582L11.632 13.582L11.632 19.582L11.652 19.582L13.573 19.582L13.592 19.582L13.592 13.582L16.612 13.582L16.612 15.841L19.932 12.59Z", color: Color32::from_rgb(0x00, 0x00, 0x00) },
];

// Fallback vector `DragCopyCursor` (`32×32`, standard arrow + exact `9×9` `[+]` square at `(11..20, 20..29)`).
const OPS_CURSOR_DRAG_COPY: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M0 0L0 16.5L4 12.8L6.8 18.5L9.5 17.2L6.8 11.8L11.8 11.8Z", color: Color32::from_rgb(0x00, 0x00, 0x00) },
    DrawOp::FillNonZero { path: "M1 2.2L1 14.3L4.2 11.4L7.1 17.2L8.3 16.6L5.5 10.9L9.8 10.9Z", color: Color32::from_rgb(0xFF, 0xFF, 0xFF) },
    DrawOp::FillNonZero { path: "M11 20L20 20L20 29L11 29Z", color: Color32::from_rgb(0x00, 0x00, 0x00) },
    DrawOp::FillNonZero { path: "M12 21L19 21L19 28L12 28Z", color: Color32::from_rgb(0xFF, 0xFF, 0xFF) },
    DrawOp::FillNonZero { path: "M15 22L16 22L16 27L15 27ZM13 24L18 24L18 25L13 25Z", color: Color32::from_rgb(0x00, 0x00, 0x00) },
];

// CapCut 9.9 REA SVG: `FunctionPanel\resources\function_assistant\AI-generated.svg` (`16×16`)
const OPS_PROJ_ANALYZE_STAR: &[DrawOp] = &[
    DrawOp::FillMultiLinearGradient { path: "M7.556 1.642C7.625 1.457 7.801 1.334 7.998 1.334C8.196 1.334 8.372 1.457 8.441 1.642L9.135 3.516C9.709 5.067 10.931 6.29 12.482 6.864L14.356 7.557C14.542 7.625 14.665 7.802 14.665 8C14.665 8.198 14.542 8.375 14.356 8.443L12.482 9.136C10.931 9.71 9.709 10.933 9.135 12.484L8.441 14.358C8.372 14.543 8.196 14.666 7.999 14.666C7.801 14.666 7.625 14.543 7.556 14.358L6.862 12.484C6.288 10.933 5.066 9.71 3.515 9.136L1.64 8.443C1.454 8.375 1.331 8.198 1.331 8C1.331 7.802 1.454 7.625 1.64 7.557L3.514 6.864C5.065 6.29 6.287 5.067 6.861 3.516L7.555 1.642ZM12.844 0.775C12.868 0.71 12.93 0.667 12.999 0.667C13.068 0.667 13.13 0.71 13.154 0.775L13.396 1.43C13.597 1.973 14.026 2.401 14.568 2.602L15.224 2.845C15.289 2.869 15.332 2.931 15.332 3C15.332 3.069 15.289 3.131 15.224 3.155L14.568 3.398C14.025 3.598 13.598 4.027 13.397 4.57L13.153 5.225C13.129 5.29 13.067 5.333 12.998 5.333C12.929 5.333 12.867 5.29 12.843 5.225L12.601 4.57C12.4 4.027 11.972 3.599 11.429 3.398L10.773 3.155C10.708 3.131 10.665 3.069 10.665 3C10.665 2.931 10.708 2.869 10.773 2.845L11.429 2.602C11.972 2.402 12.399 1.973 12.601 1.43L12.844 0.775Z", x0: 1.332, y0: 0.667, x1: 15.332, y1: 0.667, stops: &[(0.0000, [0x57, 0xD5, 0xFF, 0xFF]), (0.2500, [0x34, 0xDB, 0xF8, 0xFF]), (0.5000, [0x00, 0xE1, 0xEC, 0xFF]), (0.7500, [0x00, 0xE5, 0xDB, 0xFF]), (1.0000, [0x18, 0xE9, 0xC7, 0xFF])] },
];

// CapCut 9.9 REA SVG: `FunctionPanel\resources\function_assistant\vip.svg` (`14×14`)
const OPS_PROJ_VIP_DIAMOND: &[DrawOp] = &[
    DrawOp::FillMultiLinearGradient { path: "M10.876 2.791C10.812 2.688 10.7 2.625 10.579 2.625L3.421 2.625C3.3 2.625 3.188 2.688 3.124 2.791L1.459 5.478C1.373 5.617 1.394 5.796 1.51 5.911L6.753 11.129C6.89 11.265 7.11 11.265 7.247 11.129L12.491 5.911C12.606 5.796 12.627 5.617 12.541 5.478L10.876 2.791Z", x0: 11.000, y0: 2.500, x1: 6.500, y1: 14.500, stops: &[(0.0000, [0xA8, 0x75, 0xFF, 0xFF]), (1.0000, [0x6D, 0x8C, 0xFF, 0xFF])] },
    DrawOp::FillNonZero { path: "M6.754 5.554C7.936 5.554 9.124 6.764 9.124 7.89C9.124 6.77 10.316 5.554 11.473 5.554C10.316 5.554 9.124 4.365 9.124 3.192C9.124 4.366 7.949 5.554 6.754 5.554Z", color: Color32::from_rgb(0xFF, 0xFF, 0xFF) },
];

// CapCut 9.9 REA SVG: `TimeLine\resources\ToolBar\auto_adjust.svg` (`24×24`)
const OPS_PROJ_AUTO_ADJUST: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M16.367 14.285C16.391 14.223 16.45 14.182 16.517 14.182C16.583 14.182 16.642 14.223 16.666 14.285L16.9 14.918C17.094 15.441 17.507 15.854 18.03 16.048L18.663 16.282C18.726 16.305 18.767 16.365 18.767 16.432C18.767 16.499 18.726 16.559 18.663 16.582L18.03 16.815C17.507 17.009 17.094 17.422 16.9 17.945L16.666 18.578C16.643 18.641 16.583 18.682 16.516 18.682C16.449 18.682 16.389 18.641 16.366 18.578L16.132 17.945C15.938 17.421 15.526 17.009 15.002 16.815L14.37 16.581C14.308 16.557 14.267 16.498 14.267 16.431C14.267 16.365 14.308 16.306 14.37 16.282L15.003 16.048C15.526 15.854 15.939 15.441 16.133 14.918L16.367 14.285ZM13.222 7.134C13.55 6.806 13.995 6.621 14.46 6.621C14.924 6.621 15.369 6.806 15.697 7.134L16.742 8.18L16.862 8.313C17.428 9.009 17.376 10.02 16.742 10.654L9.374 18.024C9.046 18.352 8.601 18.537 8.137 18.537C7.672 18.537 7.227 18.352 6.899 18.024L5.853 16.977C5.17 16.294 5.17 15.186 5.853 14.503L13.223 7.133ZM6.914 15.564C6.817 15.662 6.817 15.819 6.914 15.917L7.96 16.963C8.058 17.06 8.215 17.06 8.313 16.963L12.495 12.779L11.096 11.381L6.914 15.563ZM14.636 8.195C14.538 8.098 14.381 8.098 14.283 8.195L12.157 10.32L13.555 11.719L15.681 9.594C15.766 9.51 15.779 9.378 15.714 9.279L15.681 9.24L14.636 8.195ZM6.202 3.613C6.233 3.53 6.312 3.474 6.401 3.474C6.49 3.474 6.569 3.53 6.6 3.613L6.912 4.457C7.171 5.155 7.721 5.705 8.419 5.963L9.262 6.275C9.345 6.306 9.4 6.386 9.4 6.475C9.4 6.563 9.345 6.643 9.262 6.674L8.419 6.986C7.721 7.244 7.171 7.794 6.912 8.492L6.6 9.336C6.569 9.419 6.49 9.475 6.401 9.475C6.312 9.475 6.233 9.419 6.202 9.336L5.889 8.492C5.631 7.794 5.081 7.244 4.383 6.986L3.54 6.674C3.456 6.644 3.4 6.564 3.4 6.475C3.4 6.385 3.456 6.305 3.54 6.275L4.383 5.963C5.081 5.705 5.631 5.155 5.89 4.457L6.203 3.613ZM18.371 3.567C18.392 3.512 18.445 3.475 18.504 3.475C18.563 3.475 18.616 3.512 18.637 3.567L18.847 4.132C19.019 4.599 19.387 4.967 19.854 5.14L20.419 5.349C20.474 5.37 20.511 5.423 20.511 5.482C20.511 5.541 20.474 5.594 20.419 5.615L19.854 5.825C19.387 5.997 19.019 6.365 18.846 6.832L18.637 7.396C18.616 7.451 18.563 7.488 18.504 7.488C18.445 7.488 18.392 7.451 18.371 7.396L18.161 6.832C17.988 6.365 17.621 5.997 17.154 5.824L16.589 5.615C16.534 5.594 16.497 5.541 16.497 5.482C16.497 5.423 16.534 5.37 16.589 5.349L17.154 5.139C17.621 4.967 17.989 4.599 18.162 4.132L18.371 3.567Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 9.9 REA SVG: `TimeLine\resources\ToolBar\color_match.svg` (`24×24`)
const OPS_PROJ_COLOR_MATCH: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M18.553 5.705C18.908 6.06 18.908 6.635 18.553 6.99L17.887 7.655L18.807 8.575L18.858 8.632C19.1 8.93 19.078 9.363 18.806 9.635C18.534 9.907 18.101 9.929 17.803 9.687L17.746 9.635L17.357 9.246L14.141 12.462C14 12.603 13.81 12.682 13.611 12.682L12.079 12.682C11.665 12.682 11.329 12.346 11.329 11.932L11.329 10.4C11.329 10.201 11.409 10.01 11.549 9.87L14.765 6.654L14.376 6.265C14.101 5.969 14.109 5.509 14.394 5.223C14.68 4.938 15.14 4.93 15.436 5.205L16.356 6.124L17.021 5.459C17.376 5.105 17.951 5.105 18.306 5.459L18.553 5.705ZM12.829 10.711L12.829 11.181L13.3 11.181L16.296 8.186L15.826 7.715L12.829 10.711ZM10.613 7.797C10.189 7.947 9.795 8.159 9.442 8.425L7.563 6.546C8.443 5.81 9.49 5.303 10.613 5.068L10.613 7.797Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
    DrawOp::FillNonZero { path: "M17.432 16.414C18.163 15.54 18.67 14.501 18.907 13.386L16.203 13.386C16.053 13.81 15.84 14.204 15.575 14.556L17.432 16.414Z", color: rgba(0xFF, 0xFF, 0xFF, 0x13) },
    DrawOp::FillNonZero { path: "M12.601 18.91C14.106 18.794 15.533 18.194 16.667 17.198L14.812 15.343C14.192 15.842 13.432 16.173 12.602 16.273L12.602 18.91Z", color: rgba(0xFF, 0xFF, 0xFF, 0x26) },
    DrawOp::FillNonZero { path: "M11.506 16.268C10.671 16.16 9.886 15.813 9.244 15.268L7.374 17.14C8.518 18.17 9.971 18.792 11.506 18.91L11.506 16.268Z", color: rgba(0xFF, 0xFF, 0xFF, 0x4D) },
    DrawOp::FillNonZero { path: "M8.503 14.462C8.084 13.873 7.818 13.19 7.729 12.473L5.069 12.473C5.178 13.892 5.718 15.244 6.618 16.347L8.503 14.462Z", color: rgba(0xFF, 0xFF, 0xFF, 0x73) },
    DrawOp::FillNonZero { path: "M7.729 11.378C7.829 10.576 8.15 9.817 8.656 9.187L6.781 7.312C5.785 8.446 5.184 9.873 5.068 11.378L7.728 11.378Z", color: rgba(0xFF, 0xFF, 0xFF, 0x99) },
];

// CapCut 9.9 REA SVG: `TimeLine\resources\ToolBar\normalize_loudness2.svg` (`24×24`)
const OPS_PROJ_LOUDNESS: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M12 14.76C12.414 14.76 12.75 15.096 12.75 15.51L12.75 17.259L12.746 17.335C12.706 17.717 12.384 18.008 12 18.008C11.616 18.008 11.294 17.717 11.254 17.335L11.25 17.259L11.25 15.509C11.25 15.095 11.586 14.759 12 14.759ZM7 12.25C7.414 12.25 7.75 12.586 7.75 13L7.75 17.253L7.746 17.33C7.706 17.712 7.384 18.003 7 18.003C6.616 18.003 6.294 17.712 6.254 17.33L6.25 17.253L6.25 13C6.25 12.586 6.586 12.25 7 12.25ZM17 12.25C17.414 12.25 17.75 12.586 17.75 13L17.75 17.253L17.746 17.33C17.706 17.712 17.384 18.003 17 18.003C16.616 18.003 16.294 17.712 16.254 17.33L16.25 17.253L16.25 13C16.25 12.586 16.586 12.25 17 12.25ZM12 6.067C12.414 6.067 12.75 6.403 12.75 6.817L12.75 11.75L13.444 11.75C13.858 11.75 14.194 12.086 14.194 12.5C14.194 12.914 13.858 13.25 13.444 13.25L10.557 13.25C10.143 13.25 9.807 12.914 9.807 12.5C9.807 12.086 10.143 11.75 10.557 11.75L11.25 11.75L11.25 6.817C11.25 6.403 11.586 6.067 12 6.067ZM7 5.931C7.414 5.931 7.75 6.267 7.75 6.681L7.75 8.75L8.293 8.75C8.707 8.75 9.043 9.086 9.043 9.5C9.043 9.914 8.707 10.25 8.293 10.25L5.707 10.25C5.293 10.25 4.957 9.914 4.957 9.5C4.957 9.086 5.293 8.75 5.707 8.75L6.25 8.75L6.25 6.68C6.25 6.266 6.586 5.93 7 5.93ZM17 5.931C17.414 5.931 17.75 6.267 17.75 6.681L17.75 8.75L18.204 8.75C18.618 8.75 18.954 9.086 18.954 9.5C18.954 9.914 18.618 10.25 18.204 10.25L15.796 10.25C15.382 10.25 15.046 9.914 15.046 9.5C15.046 9.086 15.382 8.75 15.796 8.75L16.25 8.75L16.25 6.68C16.25 6.266 16.586 5.93 17 5.93Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 9.9 REA SVG: `TimeLine\resources\ToolBar\enhance_audio_menu.svg` (`24×24`)
const OPS_PROJ_ENHANCE_VOICE: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M11.98 5.25C12.394 5.25 12.73 5.586 12.73 6L12.73 18C12.73 18.414 12.394 18.75 11.98 18.75C11.566 18.75 11.23 18.414 11.23 18L11.23 6C11.23 5.586 11.566 5.25 11.98 5.25ZM8.98 8.25C9.394 8.25 9.73 8.586 9.73 9L9.73 15C9.73 15.414 9.394 15.75 8.98 15.75C8.566 15.75 8.23 15.414 8.23 15L8.23 9C8.23 8.586 8.566 8.25 8.98 8.25ZM14.98 9.783C15.394 9.783 15.73 10.119 15.73 10.533L15.73 15C15.73 15.414 15.394 15.75 14.98 15.75C14.566 15.75 14.23 15.414 14.23 15L14.23 10.533C14.23 10.119 14.566 9.783 14.98 9.783ZM5.98 10.75C6.394 10.75 6.73 11.086 6.73 11.5L6.73 12.5C6.73 12.914 6.394 13.25 5.98 13.25C5.566 13.25 5.23 12.914 5.23 12.5L5.23 11.5C5.23 11.086 5.566 10.75 5.98 10.75ZM17.98 10.75C18.394 10.75 18.73 11.086 18.73 11.5L18.73 12.5C18.73 12.914 18.394 13.25 17.98 13.25C17.566 13.25 17.23 12.914 17.23 12.5L17.23 11.5C17.23 11.086 17.566 10.75 17.98 10.75ZM17.377 3.57C17.407 3.489 17.485 3.435 17.571 3.435C17.657 3.435 17.735 3.489 17.765 3.57L18.068 4.39C18.319 5.068 18.854 5.603 19.532 5.854L20.352 6.157C20.532 6.224 20.532 6.478 20.352 6.545L19.532 6.849C18.854 7.1 18.319 7.635 18.068 8.313L17.765 9.133C17.735 9.214 17.657 9.268 17.571 9.268C17.485 9.268 17.407 9.214 17.377 9.133L17.073 8.313C16.822 7.635 16.288 7.101 15.61 6.85L14.79 6.546C14.709 6.516 14.655 6.438 14.655 6.352C14.655 6.266 14.709 6.188 14.79 6.158L15.61 5.855C16.288 5.604 16.823 5.069 17.074 4.391L17.378 3.571Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 9.9 REA SVG: `TimeLine\resources\ToolBar\retouch.svg` (`24×24`)
const OPS_PROJ_RETOUCH: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M14.75 11.25C15.302 11.25 15.75 11.698 15.75 12.25L15.75 15.221C15.75 17.292 14.071 18.971 12 18.971C9.929 18.971 8.25 17.292 8.25 15.221L8.25 12.249C8.251 11.697 8.697 11.251 9.249 11.25L14.751 11.25ZM12 5.245C12.406 5.245 12.805 5.282 13.193 5.351C13.589 5.435 13.848 5.818 13.776 6.216C13.705 6.615 13.331 6.885 12.93 6.827C11.4 6.551 9.827 6.969 8.634 7.966C7.442 8.963 6.753 10.437 6.753 11.992L6.753 17C6.753 17.414 6.417 17.75 6.003 17.75C5.589 17.75 5.253 17.414 5.253 17L5.253 11.992C5.253 10.203 5.964 8.486 7.229 7.221C8.494 5.956 10.211 5.245 12 5.245ZM17.75 10.128C18.128 10.055 18.5 10.281 18.61 10.65L18.628 10.725L18.68 11.035C18.724 11.348 18.747 11.668 18.747 11.992L18.747 17C18.747 17.414 18.411 17.75 17.997 17.75C17.583 17.75 17.247 17.414 17.247 17L17.247 11.992C17.247 11.739 17.229 11.49 17.194 11.246L17.154 11.006L17.144 10.929C17.112 10.546 17.374 10.201 17.751 10.129ZM9.75 15.221C9.75 16.464 10.757 17.471 12 17.471C13.243 17.471 14.25 16.464 14.25 15.221L14.25 12.751L9.75 12.751L9.75 15.221ZM17.337 3.461C17.368 3.378 17.447 3.322 17.536 3.322C17.625 3.322 17.704 3.378 17.735 3.461L18.048 4.304C18.306 5.002 18.856 5.552 19.554 5.81L20.397 6.122C20.481 6.152 20.537 6.232 20.537 6.322C20.537 6.411 20.481 6.491 20.397 6.521L19.554 6.833C18.856 7.091 18.306 7.641 18.048 8.339L17.735 9.183C17.704 9.266 17.625 9.322 17.536 9.322C17.447 9.322 17.368 9.266 17.337 9.183L17.024 8.339C16.766 7.641 16.216 7.091 15.518 6.833L14.675 6.521C14.591 6.491 14.535 6.411 14.535 6.322C14.535 6.232 14.591 6.152 14.675 6.122L15.518 5.81C16.216 5.552 16.766 5.002 17.024 4.304L17.337 3.46Z", color: Color32::from_rgb(0xE0, 0xE0, 0xE0) },
];

// CapCut 9.9 REA SVG: `TimeLine\resources\ToolBar\enhance_quality.svg` (`24×24`)
const OPS_PROJ_ENHANCE_QUALITY: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M10.099 6.982C10.536 6.982 10.889 7.337 10.889 7.773L10.889 16.226L10.886 16.306C10.845 16.71 10.505 17.018 10.099 17.018C9.693 17.018 9.353 16.71 9.312 16.306L9.308 16.226L9.308 12.79L6.57 12.79L6.57 16.226L6.566 16.306C6.523 16.708 6.184 17.013 5.78 17.013C5.375 17.013 5.036 16.708 4.993 16.306L4.988 16.226L4.988 7.773C4.988 7.336 5.342 6.982 5.779 6.982C6.216 6.982 6.57 7.336 6.57 7.773L6.57 11.209L9.308 11.209L9.308 7.773C9.308 7.337 9.662 6.983 10.098 6.983ZM14.227 6.982C16.998 6.982 19.244 9.228 19.244 11.998C19.245 14.769 16.999 17.016 14.228 17.016L13.415 17.016C12.979 17.016 12.625 16.662 12.624 16.226L12.624 7.773C12.625 7.337 12.978 6.984 13.414 6.983L14.227 6.983ZM14.207 15.435L14.228 15.435C16.093 15.39 17.581 13.865 17.581 12C17.581 10.135 16.093 8.61 14.228 8.565L14.206 8.565L14.206 15.435Z", color: rgba(0xFF, 0xFF, 0xFF, 0xBF) },
];

// CapCut 10.0 REA SVG: `GeneralBiz/help_dialog/Shortcut/Resources/Clear.svg` (`18×18`, tintable white)
const OPS_SHORTCUT_CLEAR: &[DrawOp] = &[
    DrawOp::Stroke { path: "M5.68359 5.68359L12.3165 12.3165", width: 1.4, color: Color32::WHITE },
    DrawOp::Stroke { path: "M12.3165 5.68359L5.68359 12.3165", width: 1.4, color: Color32::WHITE },
];

// CapCut 10.0 REA SVG: `GeneralBiz/help_dialog/Shortcut/Resources/left_mouse_button.svg` (`24×24`, `#FAFAFA`)
const OPS_SHORTCUT_LEFT_MOUSE: &[DrawOp] = &[
    DrawOp::Stroke { path: "M7.35986 6.00879L16.6399 11.9888L13.5599 13.7588L15.4499 17.0288L12.8599 18.5288L10.9699 15.2588L8.08986 16.9188L7.35986 6.00879Z", width: 1.8, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
];

// CapCut 10.0 REA SVG: `GeneralBiz/help_dialog/Shortcut/Resources/Left.svg` (`28×28`, `#E5E5E5`)
const OPS_SHORTCUT_LEFT: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M5.38661 13.8897L10.7857 9.65553C10.8513 9.60406 10.9474 9.65082 10.9474 9.73422V13.397H21.69V14.697H10.9474V18.3599C10.9474 18.4433 10.8513 18.49 10.7857 18.4385L5.38661 14.2044C5.2845 14.1243 5.2845 13.9697 5.38661 13.8897Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 10.0 REA SVG: `GeneralBiz/help_dialog/Shortcut/Resources/Right.svg` (`28×28`, `#E5E5E5`)
const OPS_SHORTCUT_RIGHT: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M22.6134 13.8897L17.2143 9.65553C17.1487 9.60406 17.0526 9.65082 17.0526 9.73422V13.397H6.31003V14.697H17.0526V18.3599C17.0526 18.4433 17.1487 18.49 17.2143 18.4385L22.6134 14.2044C22.7155 14.1243 22.7155 13.9697 22.6134 13.8897Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 10.0 REA SVG: `GeneralBiz/help_dialog/Shortcut/Resources/Up.svg` (`28×28`, `#E5E5E5`)
const OPS_SHORTCUT_UP: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M13.6574 5.93364L17.8915 11.3327C17.943 11.3983 17.8962 11.4944 17.8128 11.4944L14.15 11.4944L14.15 22.237H12.85L12.85 11.4944H9.18719C9.10379 11.4944 9.05704 11.3983 9.1085 11.3327L13.3426 5.93364C13.4227 5.83153 13.5773 5.83153 13.6574 5.93364Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 10.0 REA SVG: `GeneralBiz/help_dialog/Shortcut/Resources/Down.svg` (`28×28`, `#E5E5E5`)
const OPS_SHORTCUT_DOWN: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M13.6574 22.1604L17.8915 16.7614C17.943 16.6957 17.8962 16.5996 17.8128 16.5996H14.15L14.15 5.85706L12.85 5.85706L12.85 16.5996H9.18719C9.10379 16.5996 9.05704 16.6957 9.1085 16.7614L13.3426 22.1604C13.4227 22.2625 13.5773 22.2625 13.6574 22.1604Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 10.0 REA SVG: `GeneralBiz/help_dialog/Shortcut/Resources/Plus.svg` (`28×28`, `#E5E5E5`)
const OPS_SHORTCUT_PLUS: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M9.25 13.59C9.42 13.42 9.62 13.34 9.86 13.34H13.35V9.86C13.35 9.62 13.43 9.42 13.6 9.25C13.76 9.08 13.96 9 14.21 9C14.45 9 14.65 9.08 14.82 9.25C14.99 9.42 15.07 9.62 15.07 9.86V13.34H18.55C18.79 13.34 18.99 13.42 19.16 13.59C19.33 13.76 19.41 13.96 19.41 14.2C19.41 14.44 19.32 14.64 19.16 14.81C19 14.98 18.78 15.07 18.54 15.07H15.07V18.55C15.07 18.79 14.99 18.99 14.82 19.16C14.65 19.33 14.45 19.41 14.21 19.41C13.97 19.41 13.77 19.33 13.6 19.16C13.43 18.98 13.35 18.78 13.35 18.55V15.07H9.86C9.62 15.07 9.42 14.99 9.25 14.82C9.08 14.64 9 14.44 9 14.2C9 13.96 9.08 13.76 9.25 13.59Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 10.0 REA SVG: `GeneralBiz/help_dialog/Shortcut/Resources/Minus.svg` (`28×28`, `#E5E5E5`)
const OPS_SHORTCUT_MINUS: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M9.44 14.61C9.31 14.53 9.2 14.42 9.12 14.29C9.04 14.16 9 14.02 9 13.86C9 13.71 9.04 13.56 9.12 13.43C9.2 13.3 9.31 13.19 9.44 13.12C9.56 13.04 9.7 13 9.85 13H18.54C18.69 13 18.83 13.04 18.96 13.12C19.09 13.2 19.19 13.3 19.27 13.43C19.35 13.56 19.39 13.71 19.39 13.86C19.39 14.02 19.35 14.16 19.27 14.29C19.19 14.42 19.09 14.52 18.96 14.6C18.83 14.69 18.69 14.73 18.53 14.73H9.85C9.7 14.73 9.56 14.69 9.44 14.61Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 10.0 REA SVG: `GeneralBiz/help_dialog/Shortcut/Resources/Wave.svg` (`28×28`, `#E5E5E5`)
const OPS_SHORTCUT_WAVE: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M17.9975 13.2142C18.0253 13.9358 17.8182 14.6455 17.4111 15.2233C17.2336 15.4704 17.0038 15.6695 16.7404 15.8044C16.477 15.9393 16.1874 16.0061 15.8952 15.9996C15.6004 16.0021 15.3083 15.9399 15.0371 15.8169C14.695 15.6309 14.3853 15.3837 14.1217 15.0863C13.8711 14.7861 13.5244 14.5962 13.1492 14.5536C13.0333 14.5547 12.9193 14.5857 12.8172 14.644C12.715 14.7023 12.6277 14.7863 12.5628 14.8885C12.4007 15.1439 12.3205 15.4481 12.334 15.756H11.0039C10.9691 15.0382 11.1659 14.3293 11.5617 13.7469C11.7423 13.5054 11.9734 13.3121 12.2366 13.1826C12.4998 13.0531 12.7879 12.9909 13.0777 13.0011C13.3882 12.9944 13.6961 13.062 13.9787 13.1989C14.3154 13.3879 14.6239 13.629 14.894 13.9143C15.1311 14.2059 15.4634 14.3909 15.8236 14.4318C15.943 14.4303 16.0603 14.3975 16.165 14.3365C16.2697 14.2755 16.3588 14.188 16.4243 14.0818C16.5862 13.8255 16.6709 13.5229 16.6674 13.2142H17.9975Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 10.0 REA SVG: `GeneralBiz/help_dialog/Shortcut/Resources/Alert.svg` (`12×12`, `#D4A500`)
const OPS_SHORTCUT_ALERT: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M6 12C9.29188 12 12 9.29052 12 5.99699C12 2.70346 9.29188 0 6 0C2.70812 0 0 2.70346 0 5.99699C0 9.29052 2.70812 12 6 12ZM6 6.858C5.60883 6.858 5.38014 6.64124 5.36209 6.24385L5.27182 3.75113C5.24774 3.32965 5.54865 3.04666 5.99398 3.04666C6.43932 3.04666 6.74624 3.33567 6.72217 3.75715L6.6319 6.23783C6.61384 6.64124 6.38516 6.858 6 6.858ZM6 8.90517C5.55466 8.90517 5.20562 8.62218 5.20562 8.19468C5.20562 7.76718 5.55466 7.47817 6 7.47817C6.45135 7.47817 6.78836 7.76718 6.78836 8.19468C6.78836 8.62218 6.44534 8.90517 6 8.90517Z", color: Color32::from_rgb(0xD4, 0xA5, 0x00) },
];

// CapCut 10.0 REA SVG: `GeneralBiz/help_dialog/Shortcut/Resources/Ctrl_win.svg` (`26×28`, `#E5E5E5`)
const OPS_SHORTCUT_KEY_CTRL: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M6 7.5C4.89543 7.5 4 8.39543 4 9.5V18.5C4 19.6046 4.89543 20.5 6 20.5H20C21.1046 20.5 22 19.6046 22 18.5V9.5C22 8.39543 21.1046 7.5 20 7.5H6ZM19.76 10.5H18.39V17.35H19.76V10.5ZM7.76 12.4C7.97 12.1 8.29 11.95 8.71 11.95C9.1 11.95 9.39 12.04 9.58 12.22C9.77 12.4 9.88 12.69 9.91 13.09V13.14H11.33L11.32 13.07C11.25 12.35 10.98 11.77 10.52 11.37C10.06 10.97 9.45 10.76 8.7 10.76C8.16 10.76 7.68 10.89 7.27 11.14C6.87 11.4 6.55 11.77 6.33 12.25C6.11 12.72 6 13.27 6 13.89V14.28C6 15.25 6.24 16.03 6.72 16.59C7.2 17.15 7.86 17.44 8.69 17.44C9.45 17.44 10.07 17.24 10.54 16.84C11 16.43 11.27 15.87 11.32 15.17V15.12H9.9V15.17C9.87 15.54 9.76 15.82 9.57 16C9.38 16.17 9.08 16.26 8.69 16.26C8.26 16.26 7.94 16.11 7.74 15.8C7.54 15.5 7.44 14.99 7.44 14.32V13.83C7.44 13.18 7.55 12.7 7.76 12.4ZM13.71 16.19C13.77 16.26 13.89 16.29 14.06 16.29C14.19 16.29 14.32 16.28 14.42 16.26L14.47 16.25V17.31L14.43 17.32C14.18 17.4 13.92 17.44 13.65 17.44C12.73 17.44 12.26 16.97 12.24 16.04V13.53H11.55V12.5H12.25V11.33H13.62V12.5H14.43V13.53H13.62V15.85C13.62 16.01 13.65 16.13 13.71 16.19ZM16.36 12.96C16.62 12.59 16.96 12.41 17.38 12.41C17.53 12.41 17.67 12.43 17.8 12.46L17.84 12.47L17.82 13.79L17.76 13.78C17.59 13.76 17.44 13.75 17.31 13.75C16.85 13.75 16.55 13.9 16.41 14.2V17.35H15.04V12.5H16.34L16.36 12.96Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 10.0 REA SVG: `GeneralBiz/help_dialog/Shortcut/Resources/Shift_win.svg` (`34×28`, `#E5E5E5`)
const OPS_SHORTCUT_KEY_SHIFT: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M6 7.5C4.89543 7.5 4 8.39543 4 9.5V18.5C4 19.6046 4.89543 20.5 6 20.5H28C29.1046 20.5 30 19.6046 30 18.5V9.5C30 8.39543 29.1046 7.5 28 7.5H6ZM22.78 10.4C22.22 10.4 21.77 10.55 21.46 10.86C21.15 11.16 20.99 11.59 20.99 12.14V12.49H20.28V13.52H20.99V17.34H22.36V13.52H23.3V12.49H22.36V12.15C22.36 11.73 22.58 11.53 23.03 11.53C23.18 11.53 23.3 11.54 23.4 11.57L23.46 11.59L23.47 10.5L23.43 10.49C23.18 10.43 22.96 10.4 22.78 10.4ZM14.56 12.92C14.89 12.58 15.3 12.4 15.78 12.4C16.84 12.4 17.38 13.02 17.4 14.25V17.35H16.03V14.29C16.03 14.03 15.98 13.84 15.87 13.72C15.76 13.6 15.58 13.54 15.32 13.54C14.97 13.54 14.72 13.66 14.56 13.93V17.34H13.19V10.49H14.56V12.92ZM10.11 10.76C10.57 10.76 10.99 10.84 11.35 11.01C11.72 11.18 12 11.42 12.21 11.72C12.41 12.03 12.51 12.39 12.51 12.78V12.83H11.09V12.78C11.09 12.5 11 12.29 10.83 12.14C10.66 11.99 10.41 11.91 10.09 11.91C9.78 11.91 9.54 11.97 9.37 12.1C9.2 12.23 9.12 12.39 9.12 12.6C9.12 12.79 9.21 12.95 9.41 13.08C9.61 13.22 9.92 13.35 10.32 13.47C11.07 13.7 11.63 13.98 11.98 14.32C12.33 14.66 12.51 15.09 12.51 15.6C12.51 16.17 12.29 16.62 11.87 16.95C11.45 17.27 10.87 17.43 10.15 17.43C9.65 17.43 9.19 17.34 8.78 17.16C8.36 16.98 8.05 16.72 7.83 16.4C7.61 16.08 7.5 15.7 7.5 15.28V15.23H8.92V15.26C8.92 15.94 9.32 16.27 10.14 16.27C10.44 16.27 10.67 16.21 10.84 16.09C11 15.97 11.08 15.81 11.08 15.6C11.08 15.37 11 15.19 10.84 15.07C10.67 14.95 10.36 14.81 9.91 14.66C9.46 14.51 9.09 14.37 8.82 14.22C8.08 13.82 7.7 13.27 7.7 12.59C7.7 12.24 7.8 11.92 8 11.64C8.2 11.36 8.49 11.14 8.86 10.99C9.23 10.84 9.65 10.76 10.11 10.76ZM19.69 12.49H18.32V17.34H19.69V12.49ZM18.45 10.8C18.59 10.67 18.78 10.6 19.01 10.6C19.24 10.6 19.42 10.67 19.55 10.8C19.69 10.94 19.76 11.11 19.76 11.31C19.76 11.52 19.69 11.69 19.55 11.82C19.41 11.95 19.23 12.02 19 12.02C18.77 12.02 18.59 11.95 18.45 11.82C18.31 11.69 18.24 11.52 18.24 11.31C18.24 11.1 18.31 10.93 18.45 10.8ZM26.29 16.28C26.42 16.28 26.55 16.27 26.65 16.25L26.71 16.24V17.3L26.67 17.31C26.42 17.39 26.16 17.43 25.89 17.43C24.97 17.43 24.5 16.96 24.48 16.03V13.52H23.79V12.49H24.48V11.32H25.85V12.49H26.66V13.52H25.85V15.84C25.85 16 25.88 16.11 25.94 16.18C26 16.25 26.12 16.28 26.29 16.28Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 10.0 REA SVG: `GeneralBiz/help_dialog/Shortcut/Resources/Alt.svg` (`25×28`, `#E5E5E5`)
const OPS_SHORTCUT_KEY_ALT: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M6 7.5C4.89543 7.5 4 8.39543 4 9.5V18.5C4 19.6046 4.89543 20.5 6 20.5H19C20.1046 20.5 21 19.6046 21 18.5V9.5C21 8.39543 20.1046 7.5 19 7.5H6ZM14.82 10.5H13.45V17.35H14.82V10.5ZM10.56 10.85H9.27L6.87 17.28L6.85 17.35H8.36L8.8 16.03H11.04L11.48 17.35H12.99L10.57 10.88L10.56 10.85ZM10.65 14.86H9.19L9.92 12.67L10.65 14.86ZM17.83 16.29C17.96 16.29 18.09 16.28 18.19 16.26L18.25 16.25V17.31L18.21 17.32C17.96 17.4 17.7 17.44 17.43 17.44C16.51 17.44 16.04 16.97 16.02 16.04V13.53H15.33V12.5H16.02V11.33H17.39V12.5H18.2V13.53H17.39V15.85C17.39 16.01 17.42 16.12 17.48 16.19C17.54 16.26 17.66 16.29 17.83 16.29Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 10.0 REA SVG: `GeneralBiz/help_dialog/Shortcut/Resources/Space_en.svg` (`37×28`, `#E5E5E5`)
const OPS_SHORTCUT_KEY_SPACE: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M6 7.5C4.89543 7.5 4 8.39543 4 9.5V18.5C4 19.6046 4.89543 20.5 6 20.5H31C32.1046 20.5 33 19.6046 33 18.5V9.5C33 8.39543 32.1046 7.5 31 7.5H6ZM8.93043 16.57L8.94005 16.57H8.92005L8.93043 16.57ZM10.64 16.09C10.2121 16.4085 9.64553 16.5685 8.93043 16.57C8.43415 16.5688 7.97742 16.4788 7.57005 16.3C7.16005 16.12 6.84005 15.86 6.62005 15.54C6.40005 15.22 6.29005 14.84 6.29005 14.42V14.37H7.72005V14.42C7.72005 15.1 8.12005 15.43 8.94005 15.43C9.24005 15.43 9.48005 15.37 9.65005 15.25C9.81005 15.13 9.89005 14.97 9.89005 14.76C9.89005 14.53 9.81005 14.35 9.65005 14.23C9.48005 14.1 9.17005 13.96 8.72005 13.82C8.26005 13.67 7.89005 13.52 7.63005 13.38C6.87005 12.97 6.50005 12.42 6.50005 11.74C6.50005 11.39 6.60005 11.06 6.80005 10.79C7.00005 10.51 7.29005 10.29 7.66005 10.14C8.03005 9.99 8.45005 9.91 8.91005 9.91C9.37005 9.91 9.79005 9.99 10.15 10.16C10.52 10.33 10.8 10.57 11 10.88C11.2 11.19 11.3 11.54 11.3 11.94V11.99H9.88005V11.94C9.88005 11.66 9.80005 11.45 9.62005 11.29C9.45005 11.14 9.20005 11.06 8.87005 11.06C8.54005 11.06 8.32005 11.13 8.15005 11.25C7.98005 11.38 7.90005 11.54 7.90005 11.75C7.90005 11.94 8.00005 12.1 8.19005 12.23C8.39005 12.37 8.70005 12.5 9.10005 12.62C9.85005 12.85 10.41 13.13 10.76 13.47C11.11 13.81 11.29 14.24 11.29 14.75C11.29 15.32 11.07 15.77 10.64 16.09ZM13.39 18.31H12.02V11.63H13.29L13.33 12.03C13.64 11.71 14.03 11.55 14.5 11.55C15.1 11.55 15.57 11.78 15.91 12.22C16.24 12.66 16.41 13.27 16.41 14.04V14.11C16.41 14.85 16.24 15.45 15.9 15.9C15.56 16.35 15.09 16.58 14.51 16.58C14.06 16.58 13.69 16.44 13.4 16.15V18.32L13.39 18.31ZM13.39 15.01C13.54 15.3 13.79 15.44 14.17 15.44C14.75 15.44 15.03 14.97 15.03 14C15.03 13.57 14.95 13.24 14.8 13C14.65 12.77 14.44 12.66 14.16 12.66C13.78 12.66 13.53 12.8 13.39 13.08V15V15.01ZM18.5548 16.57L18.56 16.57H18.55L18.5548 16.57ZM19.72 16.11C19.4111 16.409 19.0227 16.5689 18.5548 16.57C18.0771 16.569 17.6789 16.429 17.37 16.15C17.05 15.87 16.89 15.52 16.89 15.09C16.89 14.57 17.09 14.17 17.47 13.89C17.85 13.62 18.4 13.47 19.12 13.47H19.66V13.25C19.66 13.04 19.61 12.88 19.5 12.76C19.4 12.64 19.23 12.58 19 12.58C18.8 12.58 18.64 12.63 18.53 12.72C18.42 12.81 18.37 12.94 18.37 13.1V13.15H17V13.1C17 12.82 17.09 12.55 17.26 12.31C17.43 12.07 17.68 11.88 18 11.74C18.32 11.6 18.67 11.54 19.07 11.54C19.66 11.54 20.15 11.69 20.5 11.99C20.85 12.29 21.03 12.72 21.03 13.27V15.33C21.03 15.77 21.09 16.11 21.21 16.33V16.48H19.85V16.45C19.79 16.35 19.75 16.24 19.72 16.11ZM18.26 14.93C18.3 14.52 18.62 14.32 19.23 14.32H19.24H19.66V15.07C19.58 15.19 19.47 15.29 19.33 15.37C19.18 15.45 19.01 15.49 18.83 15.49C18.65 15.49 18.51 15.44 18.41 15.35C18.31 15.26 18.26 15.14 18.26 15V14.93ZM23.96 16.57L23.9495 16.57C24.3158 16.5686 24.6527 16.4887 24.96 16.34C25.27 16.19 25.51 15.97 25.69 15.7C25.87 15.43 25.96 15.12 25.96 14.79V14.74H24.67V14.79C24.67 14.99 24.6 15.15 24.46 15.27C24.32 15.39 24.14 15.45 23.92 15.45C23.63 15.45 23.42 15.35 23.28 15.15C23.14 14.94 23.07 14.6 23.07 14.12V13.99C23.07 13.52 23.15 13.18 23.29 12.97C23.43 12.77 23.64 12.67 23.92 12.67C24.14 12.67 24.32 12.74 24.46 12.89C24.6 13.04 24.68 13.22 24.68 13.46V13.51H25.97V13.46C25.97 12.88 25.7801 12.42 25.41 12.07C25.05 11.73 24.56 11.55 23.95 11.55C23.26 11.55 22.71 11.77 22.31 12.22C21.91 12.67 21.71 13.27 21.71 14.01V14.09C21.71 14.86 21.91 15.47 22.31 15.91C22.708 16.3477 23.2643 16.5677 23.9495 16.57L23.94 16.57H23.96ZM27.1 15.91C27.55 16.35 28.1301 16.57 28.84 16.57C29.24 16.57 29.61 16.49 29.94 16.34C30.27 16.18 30.53 15.97 30.73 15.69L30.75 15.66L30.06 14.89L30.02 14.94C29.75 15.28 29.38 15.45 28.91 15.45C28.6101 15.45 28.3601 15.36 28.16 15.18C27.97 15.01 27.86 14.79 27.81 14.52H30.83V13.95C30.83 13.19 30.64 12.59 30.26 12.17C29.88 11.75 29.35 11.54 28.69 11.54C28.25 11.54 27.85 11.64 27.51 11.85C27.17 12.06 26.9 12.36 26.71 12.74C26.52 13.12 26.43 13.56 26.43 14.04V14.16C26.43 14.89 26.65 15.47 27.1 15.91ZM29.5 13.55H27.84C27.89 13.27 27.98 13.05 28.12 12.9C28.27 12.74 28.46 12.66 28.7 12.66C28.96 12.66 29.15 12.74 29.29 12.88C29.42 13.02 29.5 13.23 29.5 13.5V13.55Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 10.0 REA SVG: `GeneralBiz/help_dialog/Shortcut/Resources/Wheel_en.svg` (`35×28`, `#E5E5E5`)
const OPS_SHORTCUT_KEY_SCROLL: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M4 9.5C4 8.39543 4.89543 7.5 6 7.5H29C30.1046 7.5 31 8.39543 31 9.5V18.5C31 19.6046 30.1046 20.5 29 20.5H6C4.89543 20.5 4 19.6046 4 18.5V9.5ZM8.83994 17.44C8.33994 17.44 7.87994 17.35 7.46994 17.17C7.05994 16.99 6.73994 16.73 6.51994 16.41C6.29994 16.09 6.18994 15.71 6.18994 15.29V15.24H7.61994V15.29C7.61994 15.97 8.01994 16.3 8.83994 16.3C9.13994 16.3 9.37994 16.24 9.53994 16.12C9.69994 16 9.77994 15.84 9.77994 15.63C9.77994 15.4 9.69994 15.22 9.53994 15.1C9.36994 14.97 9.05994 14.83 8.60994 14.69C8.14994 14.54 7.78994 14.39 7.51994 14.25C6.76994 13.83 6.39994 13.28 6.39994 12.6C6.39994 12.24 6.49994 11.92 6.69994 11.65C6.89994 11.37 7.18994 11.15 7.55994 11C7.92994 10.85 8.34994 10.77 8.80994 10.77C9.26994 10.77 9.68994 10.85 10.0499 11.02C10.4199 11.19 10.6999 11.43 10.8999 11.74C11.0999 12.05 11.1999 12.4 11.1999 12.8V12.85H9.77994V12.8C9.77994 12.52 9.69994 12.31 9.51994 12.15C9.34994 12 9.09994 11.92 8.77994 11.92C8.45994 11.92 8.22994 11.99 8.05994 12.11C7.88994 12.24 7.80994 12.4 7.80994 12.61C7.80994 12.8 7.90994 12.96 8.09994 13.09C8.29994 13.23 8.60994 13.36 9.00994 13.48C9.75994 13.71 10.3199 13.99 10.6699 14.33C11.0199 14.67 11.1999 15.1 11.1999 15.61C11.1999 16.18 10.9799 16.63 10.5499 16.95C10.1199 17.27 9.54994 17.43 8.82994 17.43L8.83994 17.44ZM13.9594 17.4399L13.97 17.4399H13.95L13.9594 17.4399ZM14.97 17.2099C14.6626 17.3586 14.3257 17.4386 13.9594 17.4399C13.2742 17.4377 12.7179 17.2177 12.32 16.7799C11.92 16.3399 11.72 15.7299 11.72 14.9599V14.8799C11.72 14.1399 11.92 13.5399 12.32 13.0899C12.72 12.6399 13.27 12.4199 13.96 12.4199C14.57 12.4199 15.06 12.5999 15.42 12.9399C15.79 13.2899 15.98 13.7499 15.98 14.3299V14.3799H14.69V14.3299C14.69 14.0899 14.61 13.9099 14.47 13.7599C14.33 13.6099 14.15 13.5399 13.93 13.5399C13.65 13.5399 13.44 13.6399 13.3 13.8399C13.16 14.0499 13.08 14.3899 13.08 14.8599V14.9899C13.08 15.4699 13.15 15.8099 13.29 16.0199C13.43 16.2199 13.64 16.3199 13.93 16.3199C14.15 16.3199 14.33 16.2599 14.47 16.1399C14.61 16.0199 14.68 15.8599 14.68 15.6599V15.6099H15.97V15.6599C15.97 15.9899 15.88 16.2999 15.7 16.5699C15.52 16.8399 15.28 17.0599 14.97 17.2099ZM17.98 17.3502H16.61V12.5002H17.91L17.94 12.9602C18.2 12.6002 18.54 12.4102 18.96 12.4102C19.1 12.4102 19.24 12.4302 19.37 12.4702H19.41V12.5202L19.39 13.8002H19.33C19.16 13.7702 19.01 13.7602 18.88 13.7602C18.42 13.7602 18.13 13.9102 17.98 14.2102V17.3502ZM20.1599 16.7702C20.5789 17.2091 21.1372 17.4391 21.8349 17.4402L21.8299 17.4402H21.8399L21.8349 17.4402C22.5326 17.4391 23.0909 17.2091 23.5099 16.7602C23.9199 16.3102 24.1199 15.7102 24.1199 14.9702V14.6402C24.0799 13.9602 23.8399 13.4102 23.4299 13.0102C23.0099 12.6102 22.4699 12.4102 21.8199 12.4102C21.3699 12.4102 20.9599 12.5102 20.6099 12.7202C20.2699 12.9302 19.9999 13.2202 19.8099 13.6002C19.6199 13.9702 19.5299 14.4002 19.5299 14.8802V14.9402C19.5299 15.7102 19.7399 16.3202 20.1599 16.7702ZM21.1599 13.8802C21.3199 13.6502 21.5399 13.5402 21.8399 13.5402C22.1399 13.5402 22.3699 13.6702 22.5299 13.9002C22.6999 14.1302 22.7799 14.4702 22.7799 14.9002C22.7799 15.4002 22.6999 15.7702 22.5299 16.0002C22.3699 16.2202 22.1499 16.3302 21.8499 16.3302C21.5499 16.3302 21.3199 16.2202 21.1599 15.9902C20.9899 15.7602 20.9099 15.4202 20.9099 14.9802C20.9099 14.4802 20.9999 14.1102 21.1599 13.8802ZM26.26 17.35H24.89V10.5H26.26V17.35ZM27.28 17.35H28.65V10.5H27.28V17.35Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 10.0 REA SVG: `GeneralBiz/help_dialog/Shortcut/Resources/Ctrl_win_hold_en.svg` (`74×28`, `#E5E5E5`)
const OPS_SHORTCUT_KEY_CTRL_HOLD: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M6 7.5C4.89543 7.5 4 8.39543 4 9.5V18.5C4 19.6046 4.89543 20.5 6 20.5H68C69.1046 20.5 70 19.6046 70 18.5V9.5C70 8.39543 69.1046 7.5 68 7.5H6ZM10.77 15.54H7.97V10.2H6.65V16.6H10.77V15.54ZM11.24 14.18C11.24 13.71 11.33 13.29 11.51 12.92C11.69 12.55 11.95 12.27 12.29 12.06C12.63 11.86 13.03 11.76 13.48 11.76C14.12 11.76 14.65 11.96 15.05 12.35C15.46 12.74 15.68 13.28 15.73 13.95V14.28C15.73 15.01 15.53 15.59 15.13 16.04C14.73 16.49 14.18 16.7 13.49 16.7C12.8 16.7 12.26 16.48 11.85 16.04C11.44 15.6 11.24 15 11.24 14.25V14.19V14.18ZM12.51 14.27C12.51 14.72 12.59 15.07 12.76 15.31C12.93 15.55 13.17 15.67 13.49 15.67C13.81 15.67 14.04 15.55 14.21 15.32C14.38 15.08 14.47 14.71 14.47 14.19C14.47 13.75 14.38 13.4 14.21 13.16C14.04 12.92 13.79 12.79 13.48 12.79C13.17 12.79 12.93 12.91 12.76 13.15C12.59 13.39 12.51 13.77 12.51 14.27ZM17.74 12.4L17.7 11.85H16.51V16.6H17.78V13.25C17.95 12.94 18.22 12.79 18.58 12.79C18.85 12.79 19.04 12.85 19.16 12.97C19.28 13.1 19.34 13.29 19.34 13.56V16.6H20.61V13.53C20.6 12.94 20.47 12.49 20.23 12.2C19.99 11.91 19.61 11.76 19.11 11.76C18.54 11.76 18.08 11.98 17.74 12.4ZM21.38 14.19C21.38 13.46 21.55 12.87 21.9 12.43C22.25 11.98 22.71 11.76 23.3 11.76C23.82 11.76 24.23 11.94 24.52 12.3L24.57 11.85H25.72V16.44C25.72 16.86 25.63 17.22 25.44 17.53C25.25 17.84 24.98 18.07 24.64 18.23C24.3 18.39 23.9 18.47 23.44 18.47C23.09 18.47 22.75 18.4 22.42 18.26C22.09 18.12 21.84 17.94 21.67 17.72L22.23 16.95C22.55 17.3 22.93 17.48 23.38 17.48C23.72 17.48 23.98 17.39 24.17 17.21C24.36 17.03 24.45 16.77 24.45 16.44V16.19C24.16 16.52 23.77 16.69 23.29 16.69C22.72 16.69 22.26 16.47 21.9 16.02C21.55 15.57 21.37 14.98 21.37 14.24V14.19H21.38ZM22.65 14.28C22.65 14.71 22.74 15.05 22.91 15.29C23.08 15.54 23.32 15.66 23.62 15.66C24.01 15.66 24.28 15.51 24.45 15.22V13.23C24.28 12.94 24.01 12.79 23.63 12.79C23.33 12.79 23.09 12.91 22.91 13.16C22.74 13.41 22.65 13.78 22.65 14.28ZM32.73 16.03C33.06 15.59 33.23 15 33.23 14.27L33.24 14.28V14.21C33.24 13.45 33.08 12.85 32.75 12.42C32.42 11.99 31.96 11.77 31.38 11.77C30.88 11.77 30.48 11.95 30.17 12.32L30.13 11.85H28.95V18.43H30.22V16.19C30.51 16.52 30.9 16.69 31.38 16.69C31.95 16.69 32.4 16.47 32.73 16.03ZM31.72 13.16C31.88 13.4 31.96 13.74 31.96 14.18V14.19C31.96 15.18 31.66 15.68 31.05 15.68C30.65 15.68 30.38 15.52 30.22 15.21V13.26C30.37 12.95 30.64 12.8 31.04 12.8C31.34 12.8 31.56 12.92 31.72 13.16ZM36.69 13.04L36.656 13.036C36.4987 13.0174 36.3513 13 36.23 13C35.75 13 35.43 13.16 35.28 13.49V16.6H34.01V11.85H35.21L35.25 12.42C35.5 11.98 35.86 11.77 36.31 11.77C36.45 11.77 36.58 11.79 36.71 11.83L36.69 13.05V13.04ZM37.7 16.05C38.14 16.48 38.7 16.69 39.4 16.69V16.7C39.79 16.7 40.15 16.62 40.48 16.47C40.8 16.32 41.06 16.11 41.25 15.84L40.63 15.14C40.35 15.49 39.97 15.67 39.48 15.67C39.17 15.67 38.91 15.58 38.7 15.39C38.5 15.2 38.37 14.95 38.33 14.64H41.36V14.12C41.36 13.37 41.17 12.79 40.8 12.38C40.42 11.97 39.91 11.76 39.26 11.76C38.82 11.76 38.44 11.87 38.1 12.07C37.77 12.27 37.5 12.56 37.32 12.94C37.13 13.32 37.04 13.74 37.04 14.22V14.34C37.04 15.05 37.26 15.62 37.7 16.05ZM38.65 13.04C38.8 12.87 39.01 12.78 39.26 12.78H39.27C39.54 12.78 39.74 12.86 39.89 13.01C40.04 13.17 40.12 13.39 40.12 13.67V13.77H38.35C38.39 13.46 38.49 13.21 38.65 13.04ZM44.65 15.29C44.65 15.13 44.57 15.01 44.42 14.92C44.27 14.83 44.02 14.75 43.68 14.68C42.55 14.44 41.98 13.96 41.98 13.24C41.98 12.82 42.15 12.47 42.51 12.18C42.86 11.9 43.32 11.76 43.88 11.76C44.48 11.76 44.97 11.9 45.33 12.19C45.69 12.47 45.87 12.84 45.87 13.3H44.6C44.6 13.12 44.54 12.97 44.42 12.85C44.3 12.73 44.12 12.67 43.87 12.67C43.66 12.67 43.49 12.72 43.37 12.82C43.25 12.92 43.19 13.04 43.19 13.19C43.19 13.33 43.26 13.44 43.39 13.53C43.52 13.62 43.75 13.69 44.06 13.75C44.37 13.81 44.64 13.88 44.86 13.96C45.53 14.21 45.87 14.63 45.87 15.24C45.87 15.67 45.68 16.02 45.31 16.29C44.94 16.56 44.46 16.69 43.87 16.69C43.47 16.69 43.12 16.62 42.81 16.48C42.5 16.34 42.26 16.14 42.08 15.9C41.9 15.65 41.82 15.39 41.82 15.1H43.02C43.03 15.33 43.11 15.5 43.27 15.62C43.42 15.74 43.63 15.8 43.89 15.8C44.13 15.8 44.32 15.75 44.44 15.66C44.56 15.57 44.63 15.45 44.63 15.3L44.65 15.29ZM49.05 14.92C49.2 15.01 49.28 15.13 49.28 15.29L49.26 15.3C49.26 15.45 49.19 15.57 49.07 15.66C48.95 15.75 48.76 15.8 48.52 15.8C48.26 15.8 48.05 15.74 47.9 15.62C47.74 15.5 47.66 15.33 47.65 15.1H46.45C46.45 15.39 46.53 15.65 46.71 15.9C46.89 16.14 47.13 16.34 47.44 16.48C47.75 16.62 48.1 16.69 48.5 16.69C49.09 16.69 49.57 16.56 49.94 16.29C50.31 16.02 50.5 15.67 50.5 15.24C50.5 14.63 50.16 14.21 49.49 13.96C49.27 13.88 49 13.81 48.69 13.75C48.38 13.69 48.15 13.62 48.02 13.53C47.89 13.44 47.82 13.33 47.82 13.19C47.82 13.04 47.88 12.92 48 12.82C48.12 12.72 48.29 12.67 48.5 12.67C48.75 12.67 48.93 12.73 49.05 12.85C49.17 12.97 49.23 13.12 49.23 13.3H50.5C50.5 12.84 50.32 12.47 49.96 12.19C49.6 11.9 49.11 11.76 48.51 11.76C47.95 11.76 47.49 11.9 47.14 12.18C46.78 12.47 46.61 12.82 46.61 13.24C46.61 13.96 47.18 14.44 48.31 14.68C48.65 14.75 48.9 14.83 49.05 14.92ZM58.68 14.47C58.63 15.16 58.38 15.7 57.92 16.1C57.46 16.5 56.86 16.69 56.11 16.69C55.29 16.69 54.64 16.41 54.17 15.86C53.7 15.31 53.46 14.55 53.46 13.59V13.2C53.46 12.58 53.57 12.04 53.79 11.57C54.01 11.1 54.32 10.74 54.72 10.49C55.12 10.24 55.59 10.11 56.12 10.11C56.86 10.11 57.45 10.31 57.9 10.7C58.35 11.09 58.61 11.65 58.68 12.37H57.36C57.33 11.96 57.21 11.66 57.01 11.47C56.81 11.28 56.51 11.19 56.11 11.19C55.67 11.19 55.34 11.35 55.12 11.66C54.9 11.97 54.79 12.46 54.78 13.13V13.61C54.78 14.3 54.88 14.81 55.09 15.13C55.3 15.45 55.63 15.61 56.08 15.61C56.49 15.61 56.79 15.52 56.99 15.33C57.19 15.14 57.31 14.86 57.33 14.47H58.65H58.68ZM60.98 11.85V10.68H59.71V11.85H59.02V12.78H59.71V15.33C59.73 16.23 60.18 16.68 61.07 16.68C61.34 16.68 61.59 16.65 61.84 16.57V15.61C61.73 15.63 61.61 15.64 61.47 15.64C61.28 15.64 61.15 15.61 61.08 15.53C61.01 15.45 60.98 15.33 60.98 15.15V12.78H61.79V11.85H60.98ZM65.18 13.04L65.146 13.036C64.9887 13.0174 64.8413 13 64.72 13C64.24 13 63.92 13.16 63.77 13.49V16.6H62.5V11.85H63.7L63.74 12.42C63.99 11.98 64.35 11.77 64.8 11.77C64.94 11.77 65.07 11.79 65.2 11.83L65.18 13.05V13.04ZM65.86 16.6H67.13V9.84999H65.86V16.6Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 10.0 REA SVG: `GeneralBiz/help_dialog/Shortcut/Resources/Home.svg` (`37×28`, `#E5E5E5`)
const OPS_SHORTCUT_KEY_HOME: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M6 7.5C4.89543 7.5 4 8.39543 4 9.5V18.5C4 19.6046 4.89543 20.5 6 20.5H31C32.1046 20.5 33 19.6046 33 18.5V9.5C33 8.39543 32.1046 7.5 31 7.5H6ZM10.8673 14.4326H8.44595V17.1484H7.01333V10.75H8.44595V13.3252H10.8673V10.75H12.2956V17.1484H10.8673V14.4326ZM13.073 14.7271V14.8193C13.073 15.165 13.1228 15.4858 13.2224 15.7817C13.322 16.0747 13.4685 16.3311 13.6618 16.5508C13.8552 16.7676 14.094 16.936 14.3781 17.0562C14.6623 17.1763 14.9861 17.2363 15.3493 17.2363C15.7155 17.2363 16.0393 17.1763 16.3205 17.0562C16.6018 16.936 16.8391 16.7676 17.0324 16.5508C17.2258 16.3311 17.3723 16.0747 17.4719 15.7817C17.5715 15.4858 17.6213 15.165 17.6213 14.8193V14.7271C17.6213 14.3784 17.5715 14.0576 17.4719 13.7646C17.3723 13.4688 17.2258 13.2124 17.0324 12.9956C16.8391 12.7788 16.6003 12.6104 16.3161 12.4902C16.0349 12.3672 15.7097 12.3057 15.3405 12.3057C14.9773 12.3057 14.655 12.3672 14.3737 12.4902C14.0925 12.6104 13.8552 12.7788 13.6618 12.9956C13.4685 13.2124 13.322 13.4688 13.2224 13.7646C13.1228 14.0576 13.073 14.3784 13.073 14.7271ZM14.4485 14.8193V14.7271C14.4485 14.5425 14.4631 14.3696 14.4924 14.2085C14.5246 14.0444 14.5759 13.8994 14.6462 13.7734C14.7165 13.6475 14.8088 13.5493 14.9231 13.479C15.0373 13.4087 15.1765 13.3735 15.3405 13.3735C15.5105 13.3735 15.6526 13.4087 15.7668 13.479C15.884 13.5493 15.9778 13.6475 16.0481 13.7734C16.1184 13.8994 16.1682 14.0444 16.1975 14.2085C16.2297 14.3696 16.2458 14.5425 16.2458 14.7271V14.8193C16.2458 15.0068 16.2297 15.1826 16.1975 15.3467C16.1682 15.5107 16.1184 15.6543 16.0481 15.7773C15.9778 15.9004 15.8855 15.9971 15.7712 16.0674C15.6569 16.1348 15.5163 16.1685 15.3493 16.1685C15.1823 16.1685 15.0403 16.1348 14.9231 16.0674C14.8088 15.9971 14.7165 15.9004 14.6462 15.7773C14.5759 15.6543 14.5246 15.5107 14.4924 15.3467C14.4631 15.1826 14.4485 15.0068 14.4485 14.8193ZM19.6995 17.1484V13.8072C19.7147 13.7803 19.7308 13.7544 19.7478 13.7295C19.824 13.6182 19.9178 13.5317 20.0291 13.4702C20.1433 13.4058 20.2737 13.3735 20.4202 13.3735C20.555 13.3735 20.6707 13.394 20.7674 13.4351C20.864 13.4761 20.9373 13.5522 20.9871 13.6636C21.0398 13.772 21.0662 13.9316 21.0662 14.1426V17.1484H22.4373V13.9756C22.4373 13.9297 22.4365 13.8847 22.4349 13.8409C22.4577 13.795 22.4834 13.752 22.512 13.7119C22.5852 13.6064 22.6761 13.5244 22.7845 13.4658C22.8929 13.4043 23.0203 13.3735 23.1668 13.3735C23.2986 13.3735 23.4114 13.394 23.5052 13.4351C23.6018 13.4761 23.6751 13.5508 23.7249 13.6592C23.7776 13.7676 23.804 13.9258 23.804 14.1338V17.1484H25.1839V14.1338C25.1839 13.7969 25.1473 13.5127 25.074 13.2812C25.0008 13.0469 24.8968 12.8579 24.762 12.7144C24.6302 12.5708 24.472 12.4668 24.2874 12.4023C24.1057 12.3379 23.9036 12.3057 23.6809 12.3057C23.3792 12.3057 23.114 12.3628 22.8855 12.4771C22.6599 12.5913 22.471 12.751 22.3186 12.9561C22.3005 12.9801 22.2829 13.0047 22.2658 13.0298C22.2067 12.8991 22.1335 12.7881 22.0462 12.6968C21.9231 12.562 21.7752 12.4639 21.6023 12.4023C21.4295 12.3379 21.2376 12.3057 21.0266 12.3057C20.7249 12.3057 20.4583 12.3628 20.2268 12.4771C20.0037 12.5886 19.8155 12.7449 19.6622 12.9458L19.616 12.3936H18.3284V17.1484H19.6995ZM27.3104 17.0562C27.6092 17.1763 27.9476 17.2363 28.3255 17.2363C28.6332 17.2363 28.9085 17.1953 29.1517 17.1133C29.3949 17.0312 29.6029 16.9258 29.7757 16.7969C29.9515 16.665 30.0877 16.5288 30.1844 16.3882L29.5428 15.6543C29.3993 15.833 29.2293 15.9648 29.0331 16.0498C28.8368 16.1318 28.6302 16.1729 28.4134 16.1729C28.2376 16.1729 28.0809 16.1421 27.9432 16.0806C27.8055 16.019 27.6883 15.9341 27.5917 15.8257C27.495 15.7173 27.4217 15.5869 27.3719 15.4346C27.3473 15.3594 27.3288 15.2803 27.3164 15.1973H30.3031V14.6348C30.3031 14.2803 30.2547 13.9609 30.1581 13.6768C30.0643 13.3896 29.9266 13.145 29.745 12.9429C29.5633 12.7378 29.3407 12.5811 29.077 12.4727C28.8133 12.3613 28.513 12.3057 28.1761 12.3057C27.8158 12.3057 27.495 12.3672 27.2137 12.4902C26.9325 12.6104 26.6952 12.7817 26.5018 13.0044C26.3114 13.2241 26.1664 13.4834 26.0667 13.7822C25.9671 14.0811 25.9173 14.4077 25.9173 14.7622V14.9292C25.9173 15.2456 25.9715 15.543 26.0799 15.8213C26.1883 16.0996 26.3451 16.3457 26.5501 16.5596C26.7582 16.7705 27.0116 16.936 27.3104 17.0562ZM27.3267 14.314C27.331 14.2828 27.3358 14.252 27.3412 14.2217C27.3705 14.0518 27.4173 13.9038 27.4818 13.7778C27.5492 13.6489 27.6385 13.5493 27.7499 13.479C27.8612 13.4087 28.0003 13.3735 28.1673 13.3735C28.3431 13.3735 28.4881 13.4087 28.6024 13.479C28.7196 13.5464 28.8075 13.6431 28.8661 13.769C28.9276 13.895 28.9584 14.0415 28.9584 14.2085V14.314H27.3267Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 10.0 REA SVG: `GeneralBiz/help_dialog/Shortcut/Resources/End.svg` (`28×28`, `#E5E5E5`)
const OPS_SHORTCUT_KEY_END: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M6 7.5C4.89543 7.5 4 8.39543 4 9.5V18.5C4 19.6046 4.89543 20.5 6 20.5H22C23.1046 20.5 24 19.6046 24 18.5V9.5C24 8.39543 23.1046 7.5 22 7.5H6ZM19.8017 16.7405C19.6707 16.913 19.5159 17.0521 19.3373 17.1577C19.1323 17.2778 18.8906 17.3379 18.6122 17.3379C18.3134 17.3379 18.0483 17.2778 17.8168 17.1577C17.5883 17.0376 17.3964 16.8691 17.2411 16.6523C17.0859 16.4355 16.9672 16.1807 16.8852 15.8877C16.8061 15.5947 16.7665 15.2754 16.7665 14.9297V14.8374C16.7665 14.4771 16.8061 14.1489 16.8852 13.853C16.9672 13.5542 17.0859 13.2979 17.2411 13.084C17.3993 12.8672 17.5942 12.7002 17.8256 12.583C18.0571 12.4658 18.3222 12.4072 18.621 12.4072C18.8964 12.4072 19.1367 12.4688 19.3417 12.5918C19.4858 12.6762 19.6147 12.7852 19.7284 12.9188V10.5H21.1083V17.25H19.8691L19.8017 16.7405ZM19.7284 13.9372C19.7027 13.8843 19.6734 13.8357 19.6406 13.7915C19.5673 13.689 19.475 13.6113 19.3637 13.5586C19.2524 13.5029 19.1205 13.4751 18.9682 13.4751C18.8188 13.4751 18.6913 13.5103 18.5859 13.5806C18.4804 13.6479 18.394 13.7432 18.3266 13.8662C18.2621 13.9893 18.2138 14.1343 18.1816 14.3013C18.1523 14.4653 18.1376 14.644 18.1376 14.8374V14.9297C18.1376 15.1172 18.1508 15.2915 18.1772 15.4526C18.2065 15.6138 18.2533 15.7559 18.3178 15.8789C18.3823 16.002 18.4672 16.0986 18.5727 16.1689C18.6782 16.2363 18.8071 16.27 18.9594 16.27C19.1645 16.27 19.3329 16.2231 19.4648 16.1294C19.5753 16.0483 19.6632 15.9415 19.7284 15.8089V13.9372ZM11.3006 16.1426V17.25H8.38261H7.89482H6.94999V10.8516H7.89482H8.38261H11.305V11.9634H8.38261V13.4268H10.8611V14.499H8.38261V16.1426H11.3006ZM13.2601 17.25V13.8809C13.27 13.8639 13.2802 13.8473 13.2909 13.8311C13.3641 13.7197 13.4579 13.6333 13.5721 13.5718C13.6864 13.5073 13.8241 13.4751 13.9852 13.4751C14.1376 13.4751 14.2665 13.4971 14.3719 13.541C14.4803 13.585 14.5624 13.6611 14.618 13.7695C14.6737 13.8779 14.7015 14.0317 14.7015 14.231V17.25H16.0814V14.2354C16.0814 13.8955 16.0463 13.6099 15.9759 13.3784C15.9056 13.144 15.8031 12.9565 15.6683 12.8159C15.5365 12.6724 15.3783 12.5684 15.1937 12.5039C15.0091 12.4395 14.8055 12.4072 14.5829 12.4072C14.3075 12.4072 14.0555 12.46 13.827 12.5654C13.6014 12.6709 13.4066 12.8247 13.2425 13.0269L13.2224 13.0522L13.1766 12.4951H11.8846V17.25H13.2601Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 10.0 REA SVG: `GeneralBiz/help_dialog/Shortcut/Resources/Enter.svg` (`34×28`, `#E5E5E5`)
const OPS_SHORTCUT_KEY_ENTER: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M5.75 7.5C4.64543 7.5 3.75 8.39543 3.75 9.5V18.5C3.75 19.6046 4.64543 20.5 5.75 20.5H28.25C29.3546 20.5 30.25 19.6046 30.25 18.5V9.5C30.25 8.39543 29.3546 7.5 28.25 7.5H5.75ZM10.7648 14.3751H8.16262V16.1339H11.2173V17.2241H6.80498V10.6416H11.207V11.7421H8.16262V13.3055H10.7648V14.3751ZM13.7965 12.3943C14.0415 12.2799 14.3101 12.2253 14.5804 12.2349C14.7984 12.2065 15.02 12.2299 15.2273 12.3032C15.4346 12.3764 15.6217 12.4975 15.7734 12.6566C16.0599 13.0489 16.1984 13.5298 16.1643 14.0143V17.1718H14.858V14.0863C14.8758 13.8726 14.8135 13.66 14.6832 13.4897C14.5143 13.3477 14.2964 13.2776 14.0764 13.2943C13.9089 13.2893 13.7433 13.3308 13.598 13.4144C13.4527 13.4979 13.3335 13.6201 13.2536 13.7674V17.213H11.9473V12.3275H13.1713V12.8932C13.3373 12.6797 13.5515 12.5087 13.7965 12.3943ZM18.7871 16.1134C18.7013 16.0021 18.6609 15.8625 18.674 15.7226V13.3261H19.5173V12.2976H18.674V11.0943H17.3677V12.2976H16.658V13.3261H17.3677V15.9592C17.3458 16.1486 17.3673 16.3406 17.4307 16.5204C17.4941 16.7003 17.5976 16.8634 17.7335 16.9972C17.8693 17.1311 18.0339 17.2322 18.2147 17.2929C18.3954 17.3536 18.5877 17.3724 18.7768 17.3477C19.0447 17.3461 19.3111 17.308 19.5688 17.2345V16.206C19.4387 16.2174 19.308 16.2174 19.1779 16.206C19.1099 16.2195 19.0399 16.2182 18.9724 16.2022C18.905 16.1862 18.8418 16.156 18.7871 16.1134ZM21.1629 12.5541C21.5184 12.3364 21.929 12.2257 22.3457 12.2352C22.6349 12.2263 22.9226 12.2785 23.1903 12.3884C23.4579 12.4983 23.6993 12.6634 23.8988 12.8729C24.3089 13.3759 24.5145 14.0148 24.4747 14.6625V15.1974H21.3892C21.4212 15.4913 21.556 15.7645 21.7697 15.9688C21.9957 16.1618 22.2852 16.2644 22.5823 16.2567C22.8072 16.2669 23.0312 16.2227 23.2353 16.1278C23.4394 16.0329 23.6176 15.8901 23.7548 15.7116L24.4027 16.4316C24.1947 16.7122 23.9186 16.9352 23.6005 17.0795C23.2516 17.2363 22.8722 17.3136 22.4897 17.3058C22.169 17.3188 21.849 17.2672 21.5487 17.1541C21.2483 17.041 20.9737 16.8688 20.7412 16.6476C20.5125 16.4173 20.3341 16.1421 20.2173 15.8394C20.1004 15.5367 20.0477 15.213 20.0624 14.8888V14.7654C20.0567 14.3103 20.1552 13.86 20.3504 13.4489C20.5255 13.076 20.8086 12.7642 21.1629 12.5541ZM21.3995 14.2923H23.2199V14.21C23.227 14.0884 23.2097 13.9667 23.169 13.8519C23.1284 13.7371 23.0653 13.6315 22.9834 13.5414C22.8107 13.3832 22.5851 13.2954 22.3508 13.2954C22.1166 13.2954 21.8909 13.3832 21.7183 13.5414C21.5403 13.7548 21.4294 14.016 21.3995 14.2923ZM27.6014 12.2353C27.3743 12.2351 27.1518 12.2987 26.9591 12.4187C26.7664 12.5387 26.6112 12.7103 26.5111 12.9141V12.3278H25.2769V17.2133H26.5831V14.0146C26.6759 13.8422 26.8193 13.7024 26.9941 13.6142C27.1688 13.5259 27.3664 13.4933 27.5602 13.5209H28.0231V12.2661C27.885 12.2334 27.7427 12.2229 27.6014 12.2353Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 10.0 REA SVG: `GeneralBiz/help_dialog/Shortcut/Resources/Tab_win.svg` (`28×28`, `#E5E5E5`)
const OPS_SHORTCUT_KEY_TAB: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M6 7.5C4.89543 7.5 4 8.39543 4 9.5V18.5C4 19.6046 4.89543 20.5 6 20.5H22.0019C23.1065 20.5 24.0019 19.6046 24.0019 18.5V9.5C24.0019 8.39543 23.1065 7.5 22.0019 7.5H6ZM19.45 12.41C20.04 12.41 20.51 12.63 20.85 13.07C21.18 13.5 21.35 14.11 21.36 14.9V14.97C21.36 15.74 21.19 16.35 20.86 16.78C20.53 17.22 20.06 17.44 19.46 17.44C18.97 17.44 18.57 17.27 18.26 16.92L18.21 17.35H16.97V10.5H18.34V12.85C18.63 12.56 19.01 12.41 19.45 12.41ZM19.13 13.54C18.74 13.54 18.49 13.69 18.34 14H18.35V15.85C18.49 16.16 18.75 16.31 19.14 16.31C19.53 16.31 19.78 16.12 19.9 15.74C19.96 15.55 19.99 15.26 19.99 14.87C19.99 14.41 19.92 14.06 19.77 13.85C19.63 13.64 19.42 13.54 19.13 13.54ZM12.31 10.85H7V12.02H8.93V17.35H10.35V12.02H12.31V10.85ZM16.09 16.2V14.14C16.09 13.59 15.91 13.16 15.56 12.86C15.2 12.56 14.72 12.41 14.13 12.41C13.74 12.41 13.38 12.48 13.06 12.61C12.75 12.75 12.5 12.94 12.32 13.18C12.15 13.42 12.06 13.69 12.06 13.97V14.02H13.43V13.97C13.43 13.8 13.48 13.68 13.59 13.59C13.7 13.5 13.86 13.45 14.06 13.45C14.29 13.45 14.45 13.51 14.56 13.63C14.66 13.75 14.72 13.92 14.72 14.12V14.34H14.18C13.47 14.34 12.91 14.48 12.53 14.76C12.14 15.04 11.95 15.44 11.95 15.96C11.95 16.38 12.11 16.74 12.43 17.02C12.74 17.3 13.14 17.44 13.62 17.44C14.09 17.44 14.48 17.29 14.79 16.98C14.81 17.11 14.85 17.23 14.9 17.32L14.91 17.35H16.27V17.2C16.16 16.98 16.09 16.64 16.09 16.2ZM14.39 16.25C14.24 16.33 14.08 16.37 13.9 16.37C13.72 16.37 13.58 16.32 13.48 16.23C13.38 16.14 13.33 16.02 13.33 15.88V15.81C13.37 15.4 13.68 15.2 14.3 15.2H14.72V15.95C14.65 16.07 14.54 16.17 14.39 16.25Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 10.0 REA SVG: `GeneralBiz/help_dialog/Shortcut/Resources/Esc_win.svg` (`25×28`, `#E5E5E5`)
const OPS_SHORTCUT_KEY_ESC: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M5.1 7.5C3.99543 7.5 3.1 8.39543 3.1 9.5V18.5C3.1 19.6046 3.99543 20.5 5.1 20.5H19.9C21.0046 20.5 21.9 19.6046 21.9 18.5V9.5C21.9 8.39543 21.0046 7.5 19.9 7.5H5.1ZM9.74183 14.3941H7.14072V16.1522H10.1942V17.242H5.78362V10.6621H10.1839V11.7622H7.14072V13.3249H9.74183V14.3941ZM12.7871 14.302C13.0656 14.3563 13.3403 14.4284 13.6095 14.5179C13.9075 14.58 14.176 14.7405 14.3718 14.9736C14.5676 15.2067 14.6793 15.4988 14.689 15.803C14.6941 16.0176 14.645 16.23 14.5462 16.4205C14.4473 16.611 14.302 16.7735 14.1236 16.8928C13.6844 17.1795 13.1672 17.3232 12.6431 17.3041C12.2653 17.311 11.8902 17.2374 11.543 17.0882C11.2466 16.9556 10.991 16.7462 10.8028 16.4816C10.6234 16.2449 10.526 15.9562 10.5252 15.6591H11.687C11.6858 15.762 11.7084 15.8638 11.7529 15.9565C11.7975 16.0492 11.8629 16.1304 11.944 16.1937C12.1302 16.3242 12.3543 16.3893 12.5814 16.3788C12.7804 16.3923 12.9786 16.3419 13.1469 16.2349C13.2131 16.1971 13.2682 16.1425 13.3065 16.0766C13.3449 16.0107 13.3651 15.9358 13.3651 15.8596C13.3651 15.7834 13.3449 15.7085 13.3065 15.6426C13.2682 15.5766 13.2131 15.522 13.1469 15.4843C12.9075 15.3635 12.6509 15.2803 12.3861 15.2376C11.2243 14.9908 10.6383 14.4973 10.6383 13.7571C10.6379 13.5456 10.687 13.3368 10.7816 13.1476C10.8762 12.9584 11.0137 12.7939 11.1832 12.6673C11.5888 12.365 12.0864 12.2125 12.5917 12.2355C13.123 12.2084 13.6479 12.3605 14.0825 12.6673C14.2584 12.8003 14.4005 12.973 14.497 13.1713C14.5935 13.3696 14.6417 13.588 14.6376 13.8085H13.2703C13.2744 13.6374 13.2117 13.4715 13.0955 13.3459C12.9424 13.2467 12.7638 13.194 12.5814 13.194C12.399 13.194 12.2205 13.2467 12.0674 13.3459C12.0085 13.39 11.961 13.4475 11.9288 13.5137C11.8966 13.5798 11.8807 13.6527 11.8823 13.7263C11.8835 13.7973 11.903 13.8669 11.9391 13.9282C11.9751 13.9894 12.0264 14.0403 12.0879 14.0758C12.3073 14.1883 12.5434 14.2647 12.7871 14.302ZM18.0021 16.0805C17.8376 16.2156 17.6288 16.2852 17.4161 16.2758C17.2811 16.2863 17.1456 16.2615 17.023 16.2038C16.9005 16.1461 16.795 16.0576 16.717 15.9468C16.5331 15.6183 16.4508 15.2426 16.4805 14.8673V14.7234C16.4538 14.3483 16.5359 13.9735 16.717 13.6439C16.7922 13.5489 16.8864 13.4706 16.9935 13.414C17.1006 13.3574 17.2184 13.3236 17.3392 13.3149C17.4601 13.3062 17.5814 13.3227 17.6955 13.3634C17.8097 13.4042 17.9141 13.4681 18.0021 13.5513C18.1566 13.7235 18.2409 13.9472 18.2386 14.1785H19.462C19.4731 13.9201 19.4283 13.6624 19.3307 13.4228C19.2331 13.1833 19.0851 12.9676 18.8966 12.7905C18.4945 12.4293 17.9663 12.2409 17.4264 12.2662C17.1201 12.2512 16.8142 12.3033 16.5301 12.4187C16.246 12.5341 15.9905 12.7101 15.7814 12.9345C15.3619 13.441 15.1489 14.0872 15.1851 14.7439V14.8262C15.1441 15.493 15.3572 16.1505 15.7814 16.6665C15.9933 16.89 16.2508 17.0654 16.5364 17.1807C16.822 17.296 17.129 17.3485 17.4367 17.3348C17.7919 17.3366 18.1431 17.2593 18.4648 17.1086C18.7617 16.9619 19.0138 16.7382 19.1947 16.4609C19.3692 16.1914 19.462 15.8772 19.462 15.5561H18.2386C18.2386 15.6553 18.2175 15.7534 18.1768 15.8438C18.136 15.9342 18.0765 16.0149 18.0021 16.0805Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 10.0 REA SVG: `GeneralBiz/help_dialog/Shortcut/Resources/Del_win.svg` (`25×28`, `#E5E5E5`)
const OPS_SHORTCUT_KEY_DEL: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M6 7.5C4.89543 7.5 4 8.39543 4 9.5V18.5C4 19.6046 4.89543 20.5 6 20.5H19C20.1046 20.5 21 19.6046 21 18.5V9.5C21 8.39543 20.1046 7.5 19 7.5H6ZM17.16 10.5H18.53V17.35H17.16V10.5ZM10.01 11.24C9.56 10.98 9.05 10.85 8.48 10.85H6.46V17.35H8.49C9.06 17.35 9.57 17.21 10.02 16.96C10.47 16.7 10.83 16.33 11.07 15.86C11.32 15.39 11.44 14.85 11.44 14.25V13.96C11.44 13.36 11.31 12.82 11.06 12.34C10.81 11.86 10.46 11.5 10.01 11.24ZM7.88 12.02H8.48C8.98 12.02 9.36 12.18 9.62 12.5C9.88 12.82 10.01 13.31 10.01 13.95V14.29C10.01 14.9 9.87 15.38 9.61 15.7C9.35 16.03 8.96 16.19 8.47 16.19H7.88V12.02ZM14.32 12.41C13.88 12.41 13.48 12.51 13.14 12.72C12.79 12.93 12.52 13.23 12.34 13.61C12.15 13.99 12.06 14.43 12.06 14.91V15.03C12.06 15.75 12.29 16.34 12.73 16.78C13.17 17.22 13.76 17.44 14.46 17.44C14.86 17.44 15.23 17.36 15.56 17.21C15.9 17.05 16.16 16.84 16.36 16.56L16.38 16.53L15.73 15.8L15.69 15.75L15.65 15.8C15.39 16.14 15.02 16.31 14.55 16.31C14.25 16.31 13.99 16.22 13.8 16.04C13.62 15.87 13.5 15.65 13.45 15.38H16.47V14.82C16.47 14.06 16.28 13.46 15.9 13.04C15.51 12.62 14.99 12.41 14.32 12.41ZM14.32 13.53C14.57 13.53 14.77 13.6 14.91 13.75C15.04 13.89 15.12 14.1 15.12 14.37V14.42H13.46C13.51 14.14 13.6 13.92 13.74 13.77C13.89 13.61 14.08 13.53 14.32 13.53Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 10.0 REA SVG: `GeneralBiz/help_dialog/Shortcut/Resources/Backspace_win_en.svg` (`68×28`, `#E5E5E5`)
const OPS_SHORTCUT_KEY_BACKSPACE: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M6 7.5C4.89543 7.5 4 8.39543 4 9.5V18.5C4 19.6046 4.89543 20.5 6 20.5H62C63.1046 20.5 64 19.6046 64 18.5V9.5C64 8.39543 63.1046 7.5 62 7.5H6ZM34.96 14.89L34.5 15.35V16.8H33.23V10.05H34.5V13.79L34.75 13.47L35.97 12.04H37.49L35.77 14.02L37.64 16.79H36.18L34.96 14.88V14.89ZM18.05 16.8V10.4H20.29C21.07 10.4 21.66 10.55 22.06 10.85C22.46 11.15 22.66 11.58 22.66 12.16C22.66 12.47 22.58 12.75 22.42 12.99C22.26 13.23 22.03 13.4 21.75 13.51C22.08 13.59 22.34 13.76 22.53 14.01C22.72 14.26 22.81 14.56 22.81 14.92C22.81 15.54 22.61 16 22.22 16.32C21.83 16.64 21.27 16.8 20.54 16.8H18.05ZM19.37 13.08H20.35C21.02 13.07 21.35 12.8 21.35 12.28C21.35 11.99 21.27 11.78 21.1 11.65C20.93 11.52 20.67 11.46 20.3 11.46H19.38V13.07L19.37 13.08ZM19.37 14.02V15.74H20.5C20.81 15.74 21.05 15.67 21.23 15.52C21.4 15.37 21.49 15.17 21.49 14.91C21.49 14.32 21.19 14.03 20.58 14.02H19.37ZM26.47 16.8C26.41 16.69 26.37 16.54 26.34 16.37C26.03 16.71 25.63 16.88 25.14 16.88C24.67 16.88 24.29 16.75 23.98 16.48C23.67 16.21 23.52 15.87 23.52 15.46C23.52 14.96 23.71 14.57 24.08 14.3C24.45 14.03 24.99 13.89 25.7 13.89H26.28V13.62C26.28 13.4 26.22 13.22 26.11 13.09C26 12.96 25.82 12.89 25.58 12.89C25.37 12.89 25.2 12.94 25.08 13.04C24.96 13.14 24.9 13.28 24.9 13.46H23.63C23.63 13.18 23.71 12.93 23.88 12.7C24.05 12.47 24.29 12.28 24.6 12.15C24.91 12.02 25.26 11.95 25.65 11.95C26.24 11.95 26.7 12.1 27.05 12.39C27.39 12.68 27.57 13.1 27.57 13.63V15.69C27.57 16.14 27.64 16.48 27.76 16.71V16.78H26.48L26.47 16.8ZM25.42 15.92C25.61 15.92 25.78 15.88 25.94 15.79C26.1 15.71 26.22 15.59 26.29 15.45V14.63H25.82C25.18 14.63 24.85 14.85 24.8 15.29V15.36C24.8 15.52 24.85 15.65 24.96 15.75C25.07 15.85 25.22 15.9 25.42 15.9V15.92ZM31.08 15.67C30.93 15.8 30.74 15.86 30.51 15.86L30.49 15.88C30.19 15.88 29.96 15.78 29.81 15.56C29.66 15.34 29.59 14.99 29.59 14.5V14.37C29.59 13.89 29.67 13.54 29.82 13.32C29.97 13.11 30.19 13 30.49 13C30.73 13 30.92 13.08 31.07 13.23C31.22 13.38 31.3 13.58 31.3 13.83H32.49C32.48 13.27 32.3 12.82 31.94 12.48C31.58 12.14 31.1 11.97 30.51 11.97C29.83 11.97 29.29 12.19 28.91 12.62C28.53 13.05 28.33 13.64 28.33 14.37V14.45C28.33 15.21 28.53 15.81 28.92 16.24C29.31 16.67 29.85 16.89 30.53 16.89C30.9 16.89 31.23 16.82 31.53 16.67C31.83 16.53 32.07 16.32 32.24 16.05C32.41 15.78 32.5 15.48 32.5 15.16H31.31C31.3 15.37 31.23 15.54 31.08 15.67ZM40.38 15.12C40.53 15.21 40.61 15.33 40.61 15.49L40.59 15.5C40.59 15.65 40.52 15.77 40.4 15.86C40.28 15.95 40.09 16 39.85 16C39.59 16 39.38 15.94 39.23 15.82C39.08 15.7 38.99 15.53 38.98 15.3H37.78C37.78 15.59 37.86 15.85 38.04 16.1C38.22 16.34 38.46 16.54 38.77 16.68C39.08 16.82 39.43 16.89 39.83 16.89C40.42 16.89 40.9 16.76 41.27 16.49C41.64 16.22 41.83 15.87 41.83 15.44C41.83 14.83 41.49 14.41 40.82 14.16C40.6 14.08 40.33 14.01 40.02 13.95C39.71 13.89 39.48 13.82 39.35 13.73C39.22 13.64 39.15 13.53 39.15 13.39C39.15 13.24 39.21 13.12 39.33 13.02C39.45 12.92 39.62 12.87 39.83 12.87C40.08 12.87 40.26 12.93 40.38 13.05C40.5 13.17 40.56 13.32 40.56 13.5H41.83C41.83 13.04 41.65 12.67 41.29 12.39C40.93 12.1 40.44 11.96 39.84 11.96C39.28 11.96 38.82 12.1 38.47 12.38C38.11 12.67 37.94 13.02 37.94 13.44C37.94 14.16 38.51 14.64 39.64 14.88C39.98 14.95 40.23 15.03 40.38 15.12ZM46.94 14.47C46.94 15.2 46.77 15.79 46.44 16.23C46.11 16.67 45.66 16.89 45.09 16.89C44.61 16.89 44.22 16.72 43.93 16.39V18.63H42.66V12.05H43.84L43.88 12.52C44.19 12.15 44.59 11.97 45.09 11.97C45.67 11.97 46.13 12.19 46.46 12.62C46.79 13.05 46.95 13.65 46.95 14.41V14.48L46.94 14.47ZM45.67 14.38C45.67 13.94 45.59 13.6 45.43 13.36C45.27 13.12 45.05 13 44.75 13C44.35 13 44.08 13.15 43.93 13.46V15.41C44.09 15.72 44.36 15.88 44.76 15.88C45.37 15.88 45.67 15.38 45.67 14.39V14.38ZM50.36 16.37C50.39 16.54 50.43 16.69 50.49 16.8L50.5 16.78H51.78V16.71C51.66 16.48 51.59 16.14 51.59 15.69V13.63C51.59 13.1 51.41 12.68 51.07 12.39C50.72 12.1 50.26 11.95 49.67 11.95C49.28 11.95 48.93 12.02 48.62 12.15C48.31 12.28 48.07 12.47 47.9 12.7C47.73 12.93 47.65 13.18 47.65 13.46H48.92C48.92 13.28 48.98 13.14 49.1 13.04C49.22 12.94 49.39 12.89 49.6 12.89C49.84 12.89 50.02 12.96 50.13 13.09C50.24 13.22 50.3 13.4 50.3 13.62V13.89H49.72C49.01 13.89 48.47 14.03 48.1 14.3C47.73 14.57 47.54 14.96 47.54 15.46C47.54 15.87 47.69 16.21 48 16.48C48.31 16.75 48.69 16.88 49.16 16.88C49.65 16.88 50.05 16.71 50.36 16.37ZM49.96 15.79C49.8 15.88 49.63 15.92 49.44 15.92L49.45 15.9C49.25 15.9 49.1 15.85 48.99 15.75C48.88 15.65 48.83 15.52 48.83 15.36V15.29C48.87 14.85 49.2 14.63 49.84 14.63H50.31V15.45C50.24 15.59 50.12 15.71 49.96 15.79ZM54.53 15.86C54.76 15.86 54.95 15.8 55.1 15.67C55.25 15.54 55.32 15.37 55.33 15.16H56.52C56.52 15.48 56.43 15.78 56.26 16.05C56.09 16.32 55.85 16.53 55.55 16.67C55.25 16.82 54.92 16.89 54.55 16.89C53.87 16.89 53.33 16.67 52.94 16.24C52.55 15.81 52.35 15.21 52.35 14.45V14.37C52.35 13.64 52.54 13.05 52.93 12.62C53.32 12.18 53.85 11.97 54.53 11.97C55.12 11.97 55.6 12.14 55.96 12.48C56.32 12.82 56.5 13.27 56.51 13.83H55.32C55.32 13.58 55.24 13.38 55.09 13.23C54.94 13.08 54.75 13 54.51 13C54.21 13 53.99 13.11 53.84 13.32C53.69 13.54 53.61 13.89 53.61 14.37V14.5C53.61 14.99 53.68 15.34 53.83 15.56C53.98 15.78 54.21 15.88 54.51 15.88L54.53 15.86ZM57.74 16.25C58.18 16.68 58.74 16.89 59.44 16.89V16.9C59.83 16.9 60.19 16.82 60.52 16.67C60.84 16.52 61.1 16.31 61.29 16.04L60.67 15.34C60.39 15.69 60.01 15.87 59.52 15.87C59.21 15.87 58.95 15.78 58.74 15.59C58.54 15.4 58.41 15.15 58.37 14.84H61.4V14.32C61.4 13.57 61.21 12.99 60.84 12.58C60.46 12.17 59.95 11.96 59.3 11.96C58.86 11.96 58.48 12.07 58.14 12.27C57.81 12.47 57.54 12.76 57.36 13.14C57.17 13.52 57.08 13.94 57.08 14.42V14.54C57.08 15.25 57.3 15.82 57.74 16.25ZM58.69 13.24C58.84 13.07 59.05 12.98 59.3 12.98H59.31C59.58 12.98 59.78 13.06 59.93 13.21C60.08 13.37 60.16 13.59 60.16 13.87V13.97H58.39C58.43 13.66 58.53 13.41 58.69 13.24ZM6.74257 13.8425L10.032 11.2628C10.0977 11.2114 10.1937 11.2581 10.1937 11.3415V13.3499H16.7629V14.6499H10.1937V16.6583C10.1937 16.7417 10.0977 16.7885 10.032 16.737L6.74257 14.1573C6.64046 14.0772 6.64046 13.9226 6.74257 13.8425Z", color: Color32::from_rgb(0xE5, 0xE5, 0xE5) },
];

// CapCut 10.0 REA SVG: `Player/resource/Image/safe_area/off_tiktok.svg` (`24×24`, `#E0E0E0`)
const OPS_PLAYER_SAFE_OFF_TIKTOK: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M6.2 5.2H17.8V18.8H6.2V5.2ZM5 4H6.2H17.8H19V5.2V18.8V20H17.8H6.2H5V18.8V5.2V4ZM13.5804 7.98218C13.5802 8.44532 13.7484 8.89272 14.0536 9.24111C14.6607 9.942 15.5 9.90182 15.5 9.90182V11.2813C14.8113 11.2825 14.1397 11.0669 13.5804 10.6652V13.4732C13.5804 14.8795 12.442 16.0179 11.0402 16.0179C9.73214 16.0179 8.5 14.9599 8.5 13.4732C8.5 11.9465 9.84821 10.75 11.3884 10.9554V12.3661C10.625 12.1295 9.88393 12.7054 9.88393 13.4732C9.88393 14.1161 10.4107 14.634 11.0446 14.634C11.3444 14.6339 11.6324 14.5176 11.8481 14.3094C12.0638 14.1012 12.1903 13.8175 12.2009 13.5179V7.98218H13.5804Z", color: Color32::from_rgb(0xE0, 0xE0, 0xE0) },
];

// CapCut 10.0 REA SVG: `Player/resource/Image/safe_area/on_tiktok.svg` (`24×24`, `#E0E0E0`)
const OPS_PLAYER_SAFE_ON_TIKTOK: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M17.8 5.2H6.2V18.8H13.5089C13.5335 19.2157 13.6088 19.6177 13.7289 20H6.2H5V18.8V5.2V4H6.2H17.8H19V5.2V13.5247C18.8355 13.5084 18.6687 13.5 18.5 13.5C18.2624 13.5 18.0287 13.5166 17.8 13.5486V5.2ZM14.0536 9.24111C13.7484 8.89272 13.5802 8.44532 13.5804 7.98218H12.2009V13.5179C12.1903 13.8175 12.0638 14.1012 11.8481 14.3094C11.6324 14.5176 11.3444 14.6339 11.0446 14.634C10.4107 14.634 9.88393 14.1161 9.88393 13.4732C9.88393 12.7054 10.625 12.1295 11.3884 12.3661V10.9554C9.84821 10.75 8.5 11.9465 8.5 13.4732C8.5 14.9599 9.73214 16.0179 11.0402 16.0179C12.442 16.0179 13.5804 14.8795 13.5804 13.4732V10.6652C14.1397 11.0669 14.8113 11.2825 15.5 11.2813V9.90182C15.5 9.90182 14.6607 9.942 14.0536 9.24111Z", color: Color32::from_rgb(0xE0, 0xE0, 0xE0) },
    DrawOp::FillEvenOdd { path: "M18.5 22.5C20.7091 22.5 22.5 20.7091 22.5 18.5C22.5 16.2909 20.7091 14.5 18.5 14.5C16.2909 14.5 14.5 16.2909 14.5 18.5C14.5 20.7091 16.2909 22.5 18.5 22.5ZM20.0652 17.0429L17.8653 19.2427L16.9225 18.2999L16.294 18.9285L17.551 20.1855L17.8653 20.4998L18.1796 20.1855L20.6937 17.6714L20.0652 17.0429Z", color: Color32::from_rgb(0xE0, 0xE0, 0xE0) },
];

// CapCut 10.0 REA SVG: `Player/resource/Image/safe_area/on_youtube.svg` (`24×24`, `#E0E0E0`)
const OPS_PLAYER_SAFE_ON_YOUTUBE: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M6.2 5.2H17.8V13.5486C18.0287 13.5166 18.2624 13.5 18.5 13.5C18.6687 13.5 18.8355 13.5084 19 13.5247V5.2V4H17.8H6.2H5V5.2V18.8V20H6.2H13.7289C13.6088 19.6177 13.5335 19.2157 13.5089 18.8H6.2V5.2Z", color: Color32::from_rgb(0xE0, 0xE0, 0xE0) },
    DrawOp::FillEvenOdd { path: "M18.5 22.5C20.7091 22.5 22.5 20.7091 22.5 18.5C22.5 16.2909 20.7091 14.5 18.5 14.5C16.2909 14.5 14.5 16.2909 14.5 18.5C14.5 20.7091 16.2909 22.5 18.5 22.5ZM20.0652 17.0429L17.8653 19.2427L16.9225 18.2999L16.294 18.9285L17.551 20.1855L17.8653 20.4998L18.1796 20.1855L20.6937 17.6714L20.0652 17.0429Z", color: Color32::from_rgb(0xE0, 0xE0, 0xE0) },
    DrawOp::FillEvenOdd { path: "M12.0241 9.5H12.0659C12.4512 9.50145 14.4037 9.5159 14.9301 9.66145C15.0893 9.70588 15.2343 9.79246 15.3507 9.91256C15.4671 10.0327 15.5508 10.1821 15.5934 10.3458C15.6408 10.529 15.6741 10.7714 15.6966 11.0215L15.7012 11.0716L15.7116 11.197L15.7153 11.2471C15.7458 11.6876 15.7495 12.1001 15.75 12.1903V12.2264C15.7495 12.3199 15.7453 12.7604 15.7116 13.2192L15.7078 13.2698L15.7036 13.32C15.6802 13.5956 15.6455 13.8694 15.5934 14.0708C15.5509 14.2347 15.4672 14.3842 15.3508 14.5043C15.2344 14.6244 15.0893 14.7109 14.9301 14.7552C14.3863 14.9056 12.3195 14.9162 12.033 14.9167H11.9665C11.8216 14.9167 11.2225 14.9138 10.5944 14.8916L10.5147 14.8887L10.4739 14.8868L10.3136 14.88C9.79322 14.8564 9.29772 14.8183 9.06943 14.7547C8.91027 14.7105 8.76522 14.624 8.6488 14.504C8.53238 14.384 8.44869 14.2346 8.4061 14.0708C8.35407 13.8699 8.31938 13.5956 8.29594 13.32L8.28844 13.2192C8.2653 12.8927 8.25248 12.5654 8.25 12.238V12.1787C8.25094 12.0751 8.25469 11.717 8.28 11.3218L8.28328 11.2721L8.28469 11.2471L8.28844 11.197L8.29875 11.0716L8.30344 11.0215C8.32594 10.7714 8.35923 10.5285 8.40657 10.3458C8.44909 10.182 8.53275 10.0325 8.64917 9.9124C8.76559 9.79228 8.91068 9.70574 9.06989 9.66145C9.29819 9.5988 9.79369 9.56024 10.314 9.53615L10.3937 9.53277L10.5147 9.52844L10.5948 9.52506C11.041 9.5103 11.4873 9.50211 11.9337 9.50048H12.0241V9.5ZM11.2502 11.0471V13.3691L13.1989 12.2086L11.2502 11.0471Z", color: Color32::from_rgb(0xE0, 0xE0, 0xE0) },
];

// CapCut 10.0 REA SVG: `Player/resource/Image/safe_area/on_instagram.svg` (`24×24`, `#E0E0E0`)
const OPS_PLAYER_SAFE_ON_INSTAGRAM: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M6.2 5.2H17.8V13.5486C18.0287 13.5166 18.2624 13.5 18.5 13.5C18.6687 13.5 18.8355 13.5084 19 13.5247V5.2V4H17.8H6.2H5V5.2V18.8V20H6.2H13.7289C13.6088 19.6177 13.5335 19.2157 13.5089 18.8H6.2V5.2Z", color: Color32::from_rgb(0xE0, 0xE0, 0xE0) },
    DrawOp::FillEvenOdd { path: "M18.5 22.5C20.7091 22.5 22.5 20.7091 22.5 18.5C22.5 16.2909 20.7091 14.5 18.5 14.5C16.2909 14.5 14.5 16.2909 14.5 18.5C14.5 20.7091 16.2909 22.5 18.5 22.5ZM20.0652 17.0429L17.8653 19.2427L16.9225 18.2999L16.294 18.9285L17.551 20.1855L17.8653 20.4998L18.1796 20.1855L20.6937 17.6714L20.0652 17.0429Z", color: Color32::from_rgb(0xE0, 0xE0, 0xE0) },
    DrawOp::FillNonZero { path: "M12 10.875C12.2984 10.875 12.5845 10.9935 12.7955 11.2045C13.0065 11.4155 13.125 11.7016 13.125 12C13.125 12.2984 13.0065 12.5845 12.7955 12.7955C12.5845 13.0065 12.2984 13.125 12 13.125C11.7016 13.125 11.4155 13.0065 11.2045 12.7955C10.9935 12.5845 10.875 12.2984 10.875 12C10.875 11.7016 10.9935 11.4155 11.2045 11.2045C11.4155 10.9935 11.7016 10.875 12 10.875Z", color: Color32::from_rgb(0xE0, 0xE0, 0xE0) },
    DrawOp::FillEvenOdd { path: "M12 8.25C13.0189 8.25 13.146 8.25375 13.5457 8.2725C13.9451 8.29125 14.217 8.35388 14.4562 8.44688C14.7037 8.54213 14.9123 8.67112 15.1207 8.87925C15.3114 9.06671 15.459 9.29347 15.5531 9.54375C15.6457 9.78262 15.7087 10.0549 15.7275 10.4542C15.7451 10.854 15.75 10.9811 15.75 12C15.75 13.0189 15.7462 13.146 15.7275 13.5457C15.7087 13.9451 15.6457 14.217 15.5531 14.4562C15.4593 14.7067 15.3117 14.9335 15.1207 15.1207C14.9332 15.3114 14.7065 15.4589 14.4562 15.5531C14.2174 15.6457 13.9451 15.7087 13.5457 15.7275C13.146 15.7451 13.0189 15.75 12 15.75C10.9811 15.75 10.854 15.7462 10.4542 15.7275C10.0549 15.7087 9.783 15.6457 9.54375 15.5531C9.29337 15.4592 9.06657 15.3116 8.87925 15.1207C8.68853 14.9333 8.54097 14.7066 8.44688 14.4562C8.35388 14.2174 8.29125 13.9451 8.2725 13.5457C8.25487 13.146 8.25 13.0189 8.25 12C8.25 10.9811 8.25375 10.854 8.2725 10.4542C8.29125 10.0545 8.35388 9.783 8.44688 9.54375C8.54071 9.29332 8.6883 9.0665 8.87925 8.87925C9.06663 8.68846 9.29341 8.5409 9.54375 8.44688C9.783 8.35388 10.0545 8.29125 10.4542 8.2725C10.854 8.25487 10.9811 8.25 12 8.25ZM12 10.125C11.5027 10.125 11.0258 10.3225 10.6742 10.6742C10.3225 11.0258 10.125 11.5027 10.125 12C10.125 12.4973 10.3225 12.9742 10.6742 13.3258C11.0258 13.6775 11.5027 13.875 12 13.875C12.4973 13.875 12.9742 13.6775 13.3258 13.3258C13.6775 12.9742 13.875 12.4973 13.875 12C13.875 11.5027 13.6775 11.0258 13.3258 10.6742C12.9742 10.3225 12.4973 10.125 12 10.125ZM14.4375 10.0312C14.4375 9.90693 14.3881 9.7877 14.3002 9.69979C14.2123 9.61189 14.0931 9.5625 13.9687 9.5625C13.8444 9.5625 13.7252 9.61189 13.6373 9.69979C13.5494 9.7877 13.5 9.90693 13.5 10.0312C13.5 10.1556 13.5494 10.2748 13.6373 10.3627C13.7252 10.4506 13.8444 10.5 13.9687 10.5C14.0931 10.5 14.2123 10.4506 14.3002 10.3627C14.3881 10.2748 14.4375 10.1556 14.4375 10.0312Z", color: Color32::from_rgb(0xE0, 0xE0, 0xE0) },
];

// CapCut 10.0 REA SVG: `Player/resource/Image/safe_area/menu_icon_tiktok.svg` (`24×24`)
const OPS_PLAYER_SAFE_MENU_TIKTOK: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M8 2H16C17.6569 2 19 3.3431 19 5V19C19 20.6569 17.6569 22 16 22H8C6.3431 22 5 20.6569 5 19V5C5 3.3431 6.3431 2 8 2Z", color: rgba(0xFF, 0xFF, 0xFF, 51) },
    DrawOp::FillNonZero { path: "M13.9167 9.425C13.6319 9.09984 13.4749 8.68226 13.4751 8.25H12.1876V13.4167C12.1776 13.6963 12.0596 13.9611 11.8583 14.1554C11.657 14.3497 11.3882 14.4583 11.1084 14.4583C10.5167 14.4583 10.0251 13.975 10.0251 13.375C10.0251 12.6583 10.7167 12.1208 11.4292 12.3417V11.025C9.99173 10.8333 8.7334 11.95 8.7334 13.375C8.7334 14.7625 9.8834 15.75 11.1042 15.75C12.4126 15.75 13.4751 14.6875 13.4751 13.375V10.7542C13.9971 11.1291 14.624 11.3303 15.2667 11.3292V10.0417C15.2667 10.0417 14.4834 10.0792 13.9167 9.425Z", color: rgba(0xFF, 0xFF, 0xFF, 128) },
];

// CapCut 10.0 REA SVG: `Player/resource/Image/safe_area/menu_icon_youtube.svg` (`24×24`)
const OPS_PLAYER_SAFE_MENU_YOUTUBE: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M8 2H16C17.6569 2 19 3.3431 19 5V19C19 20.6569 17.6569 22 16 22H8C6.3431 22 5 20.6569 5 19V5C5 3.3431 6.3431 2 8 2Z", color: rgba(0xFF, 0xFF, 0xFF, 51) },
    DrawOp::FillEvenOdd { path: "M12.0241 9.5H12.0659C12.4512 9.50145 14.4037 9.5159 14.9301 9.66145C15.0893 9.70588 15.2343 9.79246 15.3507 9.91256C15.4671 10.0327 15.5508 10.1821 15.5934 10.3458C15.6408 10.529 15.6741 10.7714 15.6966 11.0215L15.7012 11.0716L15.7116 11.197L15.7153 11.2471C15.7458 11.6876 15.7495 12.1001 15.75 12.1903V12.2264C15.7495 12.3199 15.7453 12.7604 15.7116 13.2192L15.7078 13.2698L15.7036 13.32C15.6802 13.5956 15.6455 13.8694 15.5934 14.0708C15.5509 14.2347 15.4672 14.3842 15.3508 14.5043C15.2344 14.6244 15.0893 14.7109 14.9301 14.7552C14.3863 14.9056 12.3195 14.9162 12.033 14.9167H11.9665C11.8216 14.9167 11.2225 14.9138 10.5944 14.8916L10.5147 14.8887L10.4739 14.8868L10.3136 14.88C9.79322 14.8564 9.29772 14.8183 9.06943 14.7547C8.91027 14.7105 8.76522 14.624 8.6488 14.504C8.53238 14.384 8.44869 14.2346 8.4061 14.0708C8.35407 13.8699 8.31938 13.5956 8.29594 13.32L8.28844 13.2192C8.2653 12.8927 8.25248 12.5654 8.25 12.238V12.1787C8.25094 12.0751 8.25469 11.717 8.28 11.3218L8.28328 11.2721L8.28469 11.2471L8.28844 11.197L8.29875 11.0716L8.30344 11.0215C8.32594 10.7714 8.35923 10.5285 8.40657 10.3458C8.44909 10.182 8.53275 10.0325 8.64917 9.9124C8.76559 9.79228 8.91068 9.70574 9.06989 9.66145C9.29819 9.5988 9.79369 9.56024 10.314 9.53615L10.3937 9.53277L10.5147 9.52844L10.5948 9.52506C11.041 9.5103 11.4873 9.50211 11.9337 9.50048H12.0241V9.5ZM11.2502 11.0471V13.3691L13.1989 12.2086L11.2502 11.0471Z", color: rgba(0xFF, 0xFF, 0xFF, 128) },
];

// CapCut 10.0 REA SVG: `Player/resource/Image/safe_area/menu_icon_instagram.svg` (`24×24`)
const OPS_PLAYER_SAFE_MENU_INSTAGRAM: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M8 2H16C17.6569 2 19 3.3431 19 5V19C19 20.6569 17.6569 22 16 22H8C6.3431 22 5 20.6569 5 19V5C5 3.3431 6.3431 2 8 2Z", color: rgba(0xFF, 0xFF, 0xFF, 51) },
    DrawOp::FillNonZero { path: "M12 10.875C12.2984 10.875 12.5845 10.9935 12.7955 11.2045C13.0065 11.4155 13.125 11.7016 13.125 12C13.125 12.2984 13.0065 12.5845 12.7955 12.7955C12.5845 13.0065 12.2984 13.125 12 13.125C11.7016 13.125 11.4155 13.0065 11.2045 12.7955C10.9935 12.5845 10.875 12.2984 10.875 12C10.875 11.7016 10.9935 11.4155 11.2045 11.2045C11.4155 10.9935 11.7016 10.875 12 10.875Z", color: rgba(0xFF, 0xFF, 0xFF, 128) },
    DrawOp::FillEvenOdd { path: "M12 8.25C13.0189 8.25 13.146 8.25375 13.5457 8.2725C13.9451 8.29125 14.217 8.35388 14.4562 8.44688C14.7037 8.54213 14.9123 8.67112 15.1207 8.87925C15.3114 9.06671 15.459 9.29347 15.5531 9.54375C15.6457 9.78262 15.7087 10.0549 15.7275 10.4542C15.7451 10.854 15.75 10.9811 15.75 12C15.75 13.0189 15.7462 13.146 15.7275 13.5457C15.7087 13.9451 15.6457 14.217 15.5531 14.4562C15.4593 14.7067 15.3117 14.9335 15.1207 15.1207C14.9332 15.3114 14.7065 15.4589 14.4562 15.5531C14.2174 15.6457 13.9451 15.7087 13.5457 15.7275C13.146 15.7451 13.0189 15.75 12 15.75C10.9811 15.75 10.854 15.7462 10.4542 15.7275C10.0549 15.7087 9.783 15.6457 9.54375 15.5531C9.29337 15.4592 9.06657 15.3116 8.87925 15.1207C8.68853 14.9333 8.54097 14.7066 8.44688 14.4562C8.35388 14.2174 8.29125 13.9451 8.2725 13.5457C8.25487 13.146 8.25 13.0189 8.25 12C8.25 10.9811 8.25375 10.854 8.2725 10.4542C8.29125 10.0545 8.35388 9.783 8.44688 9.54375C8.54071 9.29332 8.6883 9.0665 8.87925 8.87925C9.06663 8.68846 9.29341 8.5409 9.54375 8.44688C9.783 8.35388 10.0545 8.29125 10.4542 8.2725C10.854 8.25487 10.9811 8.25 12 8.25ZM12 10.125C11.5027 10.125 11.0258 10.3225 10.6742 10.6742C10.3225 11.0258 10.125 11.5027 10.125 12C10.125 12.4973 10.3225 12.9742 10.6742 13.3258C11.0258 13.6775 11.5027 13.875 12 13.875C12.4973 13.875 12.9742 13.6775 13.3258 13.3258C13.6775 12.9742 13.875 12.4973 13.875 12C13.875 11.5027 13.6775 11.0258 13.3258 10.6742C12.9742 10.3225 12.4973 10.125 12 10.125ZM14.4375 10.0312C14.4375 9.90693 14.3881 9.7877 14.3002 9.69979C14.2123 9.61189 14.0931 9.5625 13.9687 9.5625C13.8444 9.5625 13.7252 9.61189 13.6373 9.69979C13.5494 9.7877 13.5 9.90693 13.5 10.0312C13.5 10.1556 13.5494 10.2748 13.6373 10.3627C13.7252 10.4506 13.8444 10.5 13.9687 10.5C14.0931 10.5 14.2123 10.4506 14.3002 10.3627C14.3881 10.2748 14.4375 10.1556 14.4375 10.0312Z", color: rgba(0xFF, 0xFF, 0xFF, 128) },
];

// CapCut 10.0 REA SVG: `Player/resource/Image/scale/magnification_disable.svg` (`24×24`, `#D4D4D4`)
const OPS_PLAYER_SCALE_DISABLE: &[DrawOp] = &[
    DrawOp::Stroke { path: "M11.8452 8.4248C13.7782 8.4248 15.3452 9.9918 15.3452 11.9248C15.3452 13.8578 13.7782 15.4248 11.8452 15.4248C9.9122 15.4248 8.3452 13.8578 8.3452 11.9248C8.3452 9.9918 9.9122 8.4248 11.8452 8.4248Z", width: 1.2, color: Color32::from_rgb(0xD4, 0xD4, 0xD4) },
    DrawOp::Stroke { path: "M14.5254 14.53L16.0004 16", width: 1.2, color: Color32::from_rgb(0xD4, 0xD4, 0xD4) },
    DrawOp::Stroke { path: "M5.5752 8.5752V5.5752H8.5752", width: 1.2, color: Color32::from_rgb(0xD4, 0xD4, 0xD4) },
    DrawOp::Stroke { path: "M8.5752 18.4248L5.5752 18.4248L5.5752 15.4248", width: 1.2, color: Color32::from_rgb(0xD4, 0xD4, 0xD4) },
    DrawOp::Stroke { path: "M15.4253 5.5752L18.4253 5.5752L18.4253 8.5752", width: 1.2, color: Color32::from_rgb(0xD4, 0xD4, 0xD4) },
    DrawOp::Stroke { path: "M18.4253 15.425L18.4253 18.425L15.4253 18.425", width: 1.2, color: Color32::from_rgb(0xD4, 0xD4, 0xD4) },
];

// CapCut 10.0 REA SVG: `Player/resource/Image/scale/magnification_enable.svg` (`24×24`, `#00C1CD`)
const OPS_PLAYER_SCALE_ENABLE: &[DrawOp] = &[
    DrawOp::Stroke { path: "M11.8452 8.4248C13.7782 8.4248 15.3452 9.9918 15.3452 11.9248C15.3452 13.8578 13.7782 15.4248 11.8452 15.4248C9.9122 15.4248 8.3452 13.8578 8.3452 11.9248C8.3452 9.9918 9.9122 8.4248 11.8452 8.4248Z", width: 1.2, color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
    DrawOp::Stroke { path: "M14.5254 14.53L16.0004 16", width: 1.2, color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
    DrawOp::Stroke { path: "M5.5752 8.5752V5.5752H8.5752", width: 1.2, color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
    DrawOp::Stroke { path: "M8.5752 18.4248L5.5752 18.4248L5.5752 15.4248", width: 1.2, color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
    DrawOp::Stroke { path: "M15.4253 5.5752L18.4253 5.5752L18.4253 8.5752", width: 1.2, color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
    DrawOp::Stroke { path: "M18.4253 15.425L18.4253 18.425L15.4253 18.425", width: 1.2, color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 10.0 REA SVG: `Player/resource/Image/scale/down.svg` (`24×24`, `#FAFAFA`)
const OPS_PLAYER_SCALE_DOWN: &[DrawOp] = &[
    DrawOp::Stroke { path: "M12.0001 6.0601C15.2807 6.0601 17.9401 8.7195 17.9401 12.0001C17.9401 15.2807 15.2807 17.9401 12.0001 17.9401C8.7195 17.9401 6.0601 15.2807 6.0601 12.0001C6.0601 8.7195 8.7195 6.0601 12.0001 6.0601Z", width: 1.29, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M16.0186 15.9585L17.83 17.77", width: 1.29, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M9.5249 11.9999H14.4749", width: 1.29, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
];

// CapCut 10.0 REA SVG: `Player/resource/Image/scale/up.svg` (`24×24`, `#FAFAFA`)
const OPS_PLAYER_SCALE_UP: &[DrawOp] = &[
    DrawOp::Stroke { path: "M12.0001 6.0601C15.2807 6.0601 17.9401 8.7195 17.9401 12.0001C17.9401 15.2807 15.2807 17.9401 12.0001 17.9401C8.7195 17.9401 6.0601 15.2807 6.0601 12.0001C6.0601 8.7195 8.7195 6.0601 12.0001 6.0601Z", width: 1.29, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M16.0186 15.9585L17.83 17.77", width: 1.29, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M9.5249 11.9999H14.4749", width: 1.29, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M11.9999 14.4749V9.5249", width: 1.29, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
];

// CapCut 10.0 REA SVG: `GeneralBizUI/resources/controls/slider/button.svg` (`8×12`, `#FFFFFF`, `VEDegreeSlider.qml:69`)
const OPS_PLAYER_SCALE_SLIDER: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M7.4 0.6C7 0.2 6.5 0 6 0H2C1.5 0 1 0.2 0.6 0.6C0.2 1 0 1.5 0 2V8C0 9.1 0.4 10.1 1.2 10.8C2 11.6 2.9 12 4 12C5.1 12 6.1 11.6 6.8 10.8C7.6 10.1 8 9.1 8 8V2C8 1.5 7.8 1 7.4 0.6Z", color: Color32::WHITE },
];

// CapCut 10.0 REA SVG: `Player/resource/Image/fullscreen.svg` (`14×14`, `#D4D4D4`)
const OPS_PLAYER_FULLSCREEN: &[DrawOp] = &[
    DrawOp::FillEvenOdd { path: "M12.2441 5.65163V5.05163V2.60365L8.39802 6.44975L7.54949 5.60122L11.3955 1.75518H8.94766H8.34766V0.555176H8.94766H12.8441L13.4441 1.15518V5.05163V5.65163H12.2441ZM1.15566 0.555569L0.555664 1.15557V3.45802V5.05203H1.75566V3.45802V1.75557H3.45812H5.05212V0.555569H3.45812H1.15566ZM12.244 8.94821V10.5422V12.2447H10.5415H8.9475V13.4447H10.5415H12.844L13.444 12.8447V10.5422V8.94821H12.244ZM5.60197 7.54987L3.60177 9.55008L1.75566 11.3962V8.94805V8.34805H0.555664V8.94805V12.8445L1.15566 13.4445H5.05212H5.65212V12.2445H5.05212H2.60439L4.4503 10.3986L6.4505 8.3984L5.60197 7.54987Z", color: Color32::from_rgb(0xD4, 0xD4, 0xD4) },
];

// CapCut 10.0 REA SVG: `Player/resource/Image/quitfullscreen.svg` (`28×28`, `#D4D4D4`, `FullScreenToolBar.qml:810`)
const OPS_PLAYER_QUIT_FULLSCREEN: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M11.9477539 13.6376953C12.2736003 13.6376953 12.5275065 13.5477702 12.7094727 13.3679199C12.8914388 13.1880697 12.9824219 12.9331055 12.9824219 12.6030273L12.9824219 9.29589844C12.9824219 9.12239583 12.924235 8.97745768 12.8078613 8.86108398C12.6914876 8.74471029 12.5444336 8.68652344 12.3666992 8.68652344C12.1889648 8.68652344 12.0440267 8.74365234 11.9318848 8.85791016C11.8197428 8.97216797 11.7636719 9.11816406 11.7636719 9.29589844L11.7636719 9.75927734L11.8842773 11.7333984L10.4052734 10.1782227L8.62792969 8.38818359C8.51790365 8.26969401 8.37613932 8.21044922 8.20263672 8.21044922C8.0164388 8.21044922 7.86092122 8.26863607 7.73608398 8.38500977C7.61124674 8.50138346 7.54882812 8.65266927 7.54882812 8.83886719C7.54882812 8.9235026 7.56575521 9.00496419 7.59960938 9.08325195C7.63346354 9.16153971 7.67789714 9.23030599 7.73291016 9.28955078L9.51660156 11.0668945L11.078125 12.5395508L9.09765625 12.4189453L8.60888672 12.4189453C8.43538411 12.4189453 8.29044596 12.4760742 8.17407227 12.590332C8.05769857 12.7045898 7.99739583 12.8505859 7.99316406 13.0283203C7.99316406 13.2060547 8.05240885 13.3520508 8.17089844 13.4663086C8.28938802 13.5805664 8.43538411 13.6376953 8.60888672 13.6376953L11.9477539 13.6376953ZM18.6699219 20.1757812C18.8561198 20.1757812 19.0105794 20.1186523 19.1333008 20.0043945C19.2560221 19.8901367 19.3173828 19.737793 19.3173828 19.5473633C19.3173828 19.4627279 19.3015137 19.3823242 19.2697754 19.3061523C19.2380371 19.2299805 19.1925456 19.1622721 19.1333008 19.1030273L17.3178711 17.28125L15.7626953 15.8085938L17.7431641 15.9291992L18.2763672 15.9291992C18.4541016 15.9291992 18.6022135 15.8731283 18.7207031 15.7609863C18.8391927 15.6488444 18.8984375 15.5039062 18.8984375 15.3261719C18.8984375 15.1442057 18.8391927 14.9960938 18.7207031 14.8818359C18.6022135 14.7675781 18.4541016 14.7104492 18.2763672 14.7104492L14.8930664 14.7104492C14.5629883 14.7104492 14.3069661 14.8014323 14.125 14.9833984C13.9430339 15.1653646 13.8520508 15.4213867 13.8520508 15.7514648L13.8520508 19.1157227C13.8520508 19.2892253 13.9102376 19.4341634 14.0266113 19.5505371C14.142985 19.6669108 14.2900391 19.7250977 14.4677734 19.7250977C14.6455078 19.7250977 14.7915039 19.6679688 14.9057617 19.5537109C15.0200195 19.4394531 15.0771484 19.293457 15.0771484 19.1157227L15.0771484 18.5888672L14.9501953 16.6210938L16.4291992 18.1762695L18.2382812 19.9980469C18.3525391 20.1165365 18.4964193 20.1757812 18.6699219 20.1757812Z", color: Color32::from_rgb(0xD4, 0xD4, 0xD4) },
];

// CapCut 10.0 REA SVG: `Player/resource/Image/progressbtn.svg` (`8×8`, `#00C1CD` fill + `2px #FFFFFF` ring)
const OPS_PLAYER_PROGRESS_DOT: &[DrawOp] = &[
    DrawOp::FillNonZero { path: "M4 0C6.2091 0 8 1.7909 8 4C8 6.2091 6.2091 8 4 8C1.7909 8 0 6.2091 0 4C0 1.7909 1.7909 0 4 0Z", color: Color32::WHITE },
    DrawOp::FillNonZero { path: "M4 2C5.1046 2 6 2.8954 6 4C6 5.1046 5.1046 6 4 6C2.8954 6 2 5.1046 2 4C2 2.8954 2.8954 2 4 2Z", color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

// CapCut 10.0 REA SVG: `MaterialPanel/resource/Base/close2.svg` (`16×16` viewBox, `EditControl.qml:1567`).
// Calibrated to `#6E6E6E` / `1.10px` so `10×10` rendering on `#E0E0E0` `dotLT` matches CapCut Qt's
// subpixel-antialiased `#777777` stroke luminance.
const OPS_PLAYER_EDIT_CLOSE: &[DrawOp] = &[
    DrawOp::Stroke { path: "M3.55554 3.55566L12.4444 12.4446", width: 1.10, color: Color32::from_rgb(0x6E, 0x6E, 0x6E) },
    DrawOp::Stroke { path: "M12.4444 3.55566L3.55554 12.4446", width: 1.10, color: Color32::from_rgb(0x6E, 0x6E, 0x6E) },
];

// CapCut 10.0 REA SVG: `Player/resource/Image/rotation.svg` (`20×20` viewBox, `EditControl.qml:1900`).
// Calibrated to `#1F1F1F` matching CapCut Qt's soft dark charcoal arrows on `16×16` `#FFFFFF` `rotationBtn`.
const OPS_PLAYER_EDIT_ROTATE: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M16.126 12.185l1.566-2.182c.311-.423.168-.82-.342-.82h-.889c-.385-3.14-3.127-5.683-6.46-5.683-1.765 0-3.375.752-4.507 1.915-.354.323-.354.77-.1 1.038.262.286.685.336 1.076 0 .89-.914 2.145-1.492 3.532-1.492 2.561 0 4.613 1.865 4.986 4.221h-.97c-.497 0-.647.398-.342.821l1.573 2.182c.242.342.628.342.877 0zM10.002 16.5c1.778 0 3.388-.752 4.52-1.915.348-.33.348-.777.1-1.044-.268-.286-.685-.33-1.083.006-.883.914-2.138 1.492-3.537 1.492-2.556 0-4.607-1.859-4.98-4.221h.957c.504 0 .647-.398.342-.815L4.754 7.815c-.248-.342-.634-.342-.876 0L2.305 9.997c-.305.423-.168.82.342.82h.901c.386 3.14 3.128 5.683 6.454 5.683z",
        color: Color32::from_rgb(0x1F, 0x1F, 0x1F),
    },
];

// CapCut 10.0 REA SVG: `Player/resource/Image/cursor_shape.svg` (`30×20` viewBox, `sourceSize: Qt.size(30, 20)`,
// `EditControl.qml:1537-1538, 1819-1820`). Exact miter-joined `0.85px` outer contour (`#CCCCCC`, calibrated for
// egui's linear-light alpha premultiplication so 0°/±45° rotated outlines match CapCut's Qt sRGB soft-silver
// luminance) painted behind the exact solid `#363B3E` inner double-arrow polygon (`8×8` supersampled at 30×20).
const OPS_PLAYER_EDIT_CURSOR_SCALE: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M11.350 10.850H18.650V14.769L25.861 9L18.650 3.231V7.150H11.350V3.231L4.139 9L11.350 14.769V10.850Z",
        color: Color32::from_rgb(0xCC, 0xCC, 0xCC),
    },
    DrawOp::FillEvenOdd {
        path: "M10.5 10H19.5V13L24.5 9L19.5 5V8H10.5V5L5.5 9L10.5 13V10Z",
        color: Color32::from_rgb(0x36, 0x3B, 0x3E),
    },
];

// CapCut 10.0 REA SVG: `FusionUI/res/controls/checked.svg` (`12×12`, `#FAFAFA`, `LVCheckBox.qml:58`)
const OPS_CHECKBOX_CHECKED: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M9.07377 4.54759L5.43459 8.18677L3.42472 6.17691",
        width: 1.4,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

// CapCut 10.0 REA SVG: `FusionUI/res/controls/partiallyChecked.svg` (`12×12`, `#FAFAFA`, `LVCheckBox.qml:56`)
const OPS_CHECKBOX_PARTIAL: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M8.5733 6L3.42672 6",
        width: 1.4,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

// CapCut 10.0 REA SVG: `TimeLine/resources/Canvas/icoclipColorEffect.svg` (`14×14`, `#FFFFFF`, rotated `-40°`)
const OPS_LINKAGE_ICON_EFFECT: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M7.953 8.385L6.736 11.322L5.152 8.597L1.991 8.378L4.114 6.004L3.377 2.933L6.274 4.191L8.98 2.512L8.646 5.664L11.055 7.697Z",
        width: 1.1,
        color: Color32::WHITE,
    },
    DrawOp::Stroke {
        path: "M8.868 9.343L10.665 11.484",
        width: 1.1,
        color: Color32::WHITE,
    },
];

// CapCut 10.0 REA SVG: `TimeLine/resources/Canvas/icoclipColorFilter.svg` (`14×14`, `#FFFFFF`)
const OPS_LINKAGE_ICON_FILTER: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M9.3,12.1c-0.5,0-1-0.1-1.5-0.4C6.6,11,6,9.6,6.3,8.2l0.9,0.2c-0.2,1,0.2,2,1.1,2.5c0.5,0.3,1.1,0.3,1.7,0.2c0.6-0.2,1-0.5,1.3-1.1c0.6-1.1,0.2-2.4-0.9-3l0.4-0.8c1.5,0.8,2,2.7,1.2,4.2c-0.4,0.7-1.1,1.3-1.9,1.5C9.9,12,9.6,12.1,9.3,12.1z M4.7,12c-0.2,0-0.4,0-0.6-0.1c-0.8-0.2-1.5-0.6-2-1.3C1.2,9.2,1.6,7.2,3,6.3c1.1-0.8,2.6-0.7,3.6,0.1L6,7.1C5.3,6.5,4.3,6.5,3.5,7c-1,0.7-1.3,2.1-0.6,3.1c0.3,0.5,0.8,0.8,1.4,0.9c0.6,0.1,1.2,0,1.6-0.3l0.5,0.7C5.9,11.8,5.3,12,4.7,12z M8.1,8L7.9,7.1C8.8,6.9,9.5,6,9.4,5c0-0.6-0.3-1.1-0.7-1.5C8.3,3,7.7,2.8,7.2,2.8C6.6,2.8,6,3.1,5.6,3.5C5.2,3.9,5,4.5,5,5.1l-0.9,0c0-0.8,0.3-1.6,0.8-2.2c0.6-0.6,1.3-1,2.2-1c0.8,0,1.6,0.3,2.2,0.8s0.9,1.3,1,2.2C10.4,6.3,9.5,7.6,8.1,8z",
        color: Color32::WHITE,
    },
];

// CapCut 10.0 REA SVG: `TimeLine/resources/Canvas/adjustIcon.svg` (`14×14`, `#FAFAFA`)
const OPS_LINKAGE_ICON_ADJUST: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M0 2C0 0.89543 0.895431 0 2 0H12C13.1046 0 14 0.895431 14 2V12C14 13.1046 13.1046 14 12 14H2C0.89543 14 0 13.1046 0 12V2Z",
        color: rgba(0xFF, 0xFF, 0xFF, 51),
    },
    DrawOp::FillEvenOdd {
        path: "M7.15972 3.55005H1.5V4.85005H7.15972C7.05772 4.65581 7 4.43467 7 4.20005C7 3.96543 7.05772 3.74429 7.15972 3.55005ZM9.64028 4.85005H12.0809V3.55005H9.64028C9.74229 3.74429 9.8 3.96543 9.8 4.20005C9.8 4.43467 9.74229 4.65581 9.64028 4.85005Z",
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
    DrawOp::FillEvenOdd {
        path: "M3.65971 9.15002H1.5V10.45H3.65973C3.55772 10.2558 3.5 10.0346 3.5 9.8C3.5 9.56539 3.55771 9.34426 3.65971 9.15002ZM6.14027 10.45H12.0809V9.15002H6.14029C6.24229 9.34426 6.3 9.56539 6.3 9.8C6.3 10.0346 6.24228 10.2558 6.14027 10.45Z",
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
    DrawOp::Stroke {
        path: "M4.9 8.40002C5.6732 8.40002 6.3 9.02683 6.3 9.80002C6.3 10.5732 5.6732 11.2 4.9 11.2C4.1268 11.2 3.5 10.5732 3.5 9.80002C3.5 9.02683 4.1268 8.40002 4.9 8.40002Z",
        width: 1.25,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
    DrawOp::Stroke {
        path: "M8.40005 2.80005C9.17325 2.80005 9.80005 3.42685 9.80005 4.20005C9.80005 4.97325 9.17325 5.60005 8.40005 5.60005C7.62685 5.60005 7.00005 4.97325 7.00005 4.20005C7.00005 3.42685 7.62685 2.80005 8.40005 2.80005Z",
        width: 1.25,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

// CapCut 10.0 REA SVG: `TimeLine/resources/ToolBar/mic_status_warning.svg` (`10×11`, `#D4A500`)
const OPS_VOICEOVER_MIC_WARNING: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M3.72518 2.18242C4.29881 1.16382 5.7655 1.1638 6.33915 2.18237L9.63122 8.02771C10.1944 9.02762 9.47183 10.2638 8.32424 10.2638H1.74034C0.592774 10.2638 -0.129759 9.02766 0.433348 8.02775L3.72518 2.18242ZM4.35008 6.55856C4.36856 6.96534 4.60266 7.18723 5.00308 7.18723C5.39734 7.18723 5.63144 6.96534 5.64992 6.55239L5.74232 4.01305C5.76696 3.58161 5.45279 3.28577 4.99692 3.28577C4.54105 3.28577 4.23304 3.57545 4.25768 4.00689L4.35008 6.55856ZM4.18991 8.55551C4.18991 8.99312 4.54721 9.2828 5.00308 9.2828C5.45895 9.2828 5.81009 8.99312 5.81009 8.55551C5.81009 8.11791 5.46511 7.82206 5.00308 7.82206C4.54721 7.82206 4.18991 8.11791 4.18991 8.55551Z",
        color: Color32::from_rgb(0xD4, 0xA5, 0x00),
    },
];

// CapCut 10.0 REA SVG: `FusionUI/res/window/winCloseBtn.svg` (`32×32`, `#D4D4D4`)
const OPS_VOICEOVER_WIN_CLOSE: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M16.708 16L21 20.292L20.292 21L16 16.708L11.708 21L11 20.292L15.292 16L11 11.708L11.708 11L16 15.292L20.292 11L21 11.708L16.708 16Z",
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
];

// CapCut 10.1.0.4336 REA SVG: `FunctionPanel/resources/Video/aiRoto.svg` (`16×16`, Smart brush)
const OPS_RMBG_SMART_BRUSH: &[DrawOp] = &[
    DrawOp::Stroke { path: "M1 13.5V11.99", width: 1.2, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M1 10.48V8.97", width: 1.2, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M1 7.46V5.95", width: 1.2, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M1 4.44V2.93", width: 1.2, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M1 1.42V1H2.09", width: 1.2, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M3.60 1H5.11", width: 1.2, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M6.62 1H8.13", width: 1.2, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M9.64 1H11.15", width: 1.2, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke {
        path: "M5.73864 10.017C6.84274 8.91286 8.63285 8.91286 9.73695 10.017C10.8395 11.1196 10.8356 12.9166 9.72997 14.0222C9.20489 14.5473 8.53909 14.9268 7.81927 15.1123C7.10499 15.2964 6.34938 15.2929 5.63908 15.1002L3.44581 14.505L4.25744 13.1318C4.35873 12.9605 4.43977 12.7779 4.49895 12.5879L4.85946 11.43C5.01798 10.9208 5.29781 10.4578 5.67488 10.0807L5.73864 10.017Z",
        width: 1.131,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
    DrawOp::FillNonZero {
        path: "M14.2819 8.13741L14.6818 8.53724L14.848 8.37102L14.8474 8.13595L14.2819 8.13741ZM14.2682 2.82007L14.8336 2.81861L14.8301 1.45848L13.8684 2.42024L14.2682 2.82007ZM12.4074 10.012L11.8842 10.2266L12.2066 11.0124L12.8072 10.4118L12.4074 10.012ZM9.74178 7.34648L9.34194 6.94665L8.74131 7.54728L9.52719 7.86963L9.74178 7.34648ZM14.8474 8.13595L14.8336 2.81861L13.7027 2.82153L13.7165 8.13887L14.8474 8.13595ZM12.8072 10.4118L14.6818 8.53724L13.8821 7.73758L12.0075 9.61216L12.8072 10.4118ZM10.9364 8.81753C11.364 9.24519 11.6804 9.72975 11.8842 10.2266L12.9305 9.79739C12.6691 9.16005 12.2682 8.55 11.736 8.01786L10.9364 8.81753ZM9.52719 7.86963C10.0241 8.07343 10.5087 8.38983 10.9364 8.81753L11.736 8.01786C11.2038 7.48569 10.5937 7.08477 9.95636 6.82333L9.52719 7.86963ZM13.8684 2.42024L9.34194 6.94665L10.1416 7.74631L14.668 3.2199L13.8684 2.42024Z",
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

// CapCut 10.1.0.4336 REA SVG: `FunctionPanel/resources/Video/aiEraser.svg` (`16×16`, Smart eraser)
const OPS_RMBG_SMART_ERASER: &[DrawOp] = &[
    DrawOp::Stroke { path: "M0.72 15.32V13.81", width: 1.2, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M0.72 12.30V10.79", width: 1.2, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M0.72 9.28V7.77", width: 1.2, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M0.72 6.26V4.75", width: 1.2, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M0.72 3.24V1.73", width: 1.2, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M0.72 1H2.23", width: 1.2, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M3.74 1H5.25", width: 1.2, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M6.76 1H8.27", width: 1.2, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M9.78 1H11.29", width: 1.2, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::Stroke { path: "M12.80 1H14.31", width: 1.2, color: Color32::from_rgb(0xFA, 0xFA, 0xFA) },
    DrawOp::FillEvenOdd {
        path: "M16 9.95166L10.4263 4.37793L1.94451 12.8597L4.43172 15.3469L10.6048 15.3469L16 9.95166ZM7.03324 9.22497L10.4263 5.83195L14.546 9.95165L11.153 13.3447L7.03324 9.22497ZM6.30623 9.95198L3.39853 12.8597L4.85759 14.3187L10.1789 14.3187L10.4259 14.0717L6.30623 9.95198Z",
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

// CapCut 10.1.0.4336 REA SVG: `FunctionPanel/resources/Video/generalRoto.svg` (`16×16`, Brush)
const OPS_RMBG_BRUSH: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M4.73864 9.01696C5.84274 7.91286 7.63285 7.91286 8.73695 9.01696C9.83954 10.1196 9.83559 11.9166 8.72997 13.0222C8.20489 13.5473 7.53909 13.9268 6.81927 14.1123C6.10499 14.2964 5.34938 14.2929 4.63908 14.1002L2.44581 13.505L3.25744 12.1318C3.35873 11.9605 3.43977 11.7779 3.49895 11.5879L3.85946 10.43C4.01798 9.92081 4.29781 9.45779 4.67488 9.08072L4.73864 9.01696Z",
        width: 1.131,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
    DrawOp::FillNonZero {
        path: "M13.2819 7.13741L13.6818 7.53724L13.848 7.37102L13.8474 7.13595L13.2819 7.13741ZM13.2682 1.82007L13.8336 1.81861L13.8301 0.458476L12.8684 1.42024L13.2682 1.82007ZM11.4074 9.01199L10.8842 9.22659L11.2066 10.0124L11.8072 9.41182L11.4074 9.01199ZM8.74178 6.34648L8.34194 5.94665L7.74131 6.54728L8.52719 6.86963L8.74178 6.34648ZM13.8474 7.13595L13.8336 1.81861L12.7027 1.82153L12.7165 7.13887L13.8474 7.13595ZM11.8072 9.41182L13.6818 7.53724L12.8821 6.73758L11.0075 8.61216L11.8072 9.41182ZM9.93636 7.81753C10.364 8.24519 10.6804 8.72975 10.8842 9.22659L11.9305 8.79739C11.6691 8.16005 11.2682 7.55 10.736 7.01786L9.93636 7.81753ZM8.52719 6.86963C9.02407 7.07343 9.50866 7.38983 9.93636 7.81753L10.736 7.01786C10.2038 6.48569 9.59375 6.08477 8.95636 5.82333L8.52719 6.86963ZM12.8684 1.42024L8.34194 5.94665L9.14161 6.74631L13.668 2.2199L12.8684 1.42024Z",
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

// CapCut 10.1.0.4336 REA SVG: `FunctionPanel/resources/Video/eraser.svg` (`16×16`, Eraser)
const OPS_RMBG_ERASER: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M15.9806 7.45606L9.92188 1.39734L0.702082 10.6171L3.40571 13.3208L10.1159 13.3208L15.9806 7.45606ZM6.23363 6.66612L9.92188 2.97787L14.4001 7.45606L10.7118 11.1443L6.23363 6.66612ZM5.44336 7.45639L2.28262 10.6171L3.86864 12.2032L9.65297 12.2032L9.92155 11.9346L5.44336 7.45639Z",
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

// CapCut 10.0 REA SVG: `VipBiz/core/component/resources/cc/svip/svip_subscribed_small.svg` (`12×12`)
const OPS_VOICEOVER_VIP_SUBSCRIBED: &[DrawOp] = &[
    DrawOp::FillMultiLinearGradient {
        path: "M8.95657 2.25C9.12967 2.25 9.29045 2.33953 9.38161 2.48668L10.6665 4.56065C10.7605 4.71247 10.7646 4.89871 10.6868 5.05125C10.6603 5.10329 10.6113 5.13833 10.5611 5.16823C9.50662 5.79657 8.64468 6.52617 8.03359 7.11574C7.89276 7.25161 7.67515 7.27111 7.51541 7.15808L7.1545 6.90269C6.74941 6.61603 6.19675 6.66269 5.84546 7.01321C5.46517 7.39266 5.44371 8.00196 5.79743 8.40712C5.93401 8.56356 6.14001 8.80141 6.36777 9.0708C6.44925 9.16719 6.44276 9.30994 6.3533 9.39897C6.15824 9.59311 5.84295 9.59311 5.64789 9.39897L1.40707 5.17836C1.24225 5.01433 1.21227 4.75832 1.33473 4.56065L2.61958 2.48668C2.71074 2.33953 2.87152 2.25 3.04462 2.25H8.95657Z",
        x0: 8.91803,
        y0: 2.39589,
        x1: 5.99991,
        y1: 9.69019,
        stops: &[
            (0.0, [0x9B, 0x70, 0xFF, 0xFF]),
            (1.0, [0x75, 0x8C, 0xFF, 0xFF]),
        ],
    },
    DrawOp::FillNonZero {
        path: "M6.47266 4.44946C7.30326 4.44946 8.13794 5.29979 8.13794 6.09077C8.13794 5.30425 8.97511 4.44946 9.78793 4.44946C8.97511 4.44946 8.13794 3.61456 8.13794 2.79077C8.13794 3.61494 7.31217 4.44946 6.47266 4.44946Z",
        color: Color32::WHITE,
    },
    DrawOp::FillNonZero {
        path: "M11.1581 5.8865C11.1244 5.80142 11.023 5.76599 10.9445 5.81282C9.47097 6.69081 8.38915 7.78451 7.89054 8.34302L6.72069 7.51521C6.61359 7.43942 6.46748 7.45176 6.37461 7.54443C6.27361 7.64521 6.26799 7.80669 6.36183 7.91417C6.65028 8.24457 7.25605 8.94673 7.72732 9.54897C7.85446 9.71144 8.10464 9.70681 8.22353 9.5382C8.94217 8.51905 9.739 7.52463 11.1444 6.09707C11.1861 6.05468 11.1995 5.9912 11.1776 5.93588L11.1581 5.8865Z",
        color: Color32::WHITE,
    },
];

// CapCut 10.0 REA SVG: `GeneralBizUI/resources/controls/combobox/new_color_table_downPull.svg` (`14×8`)
const OPS_VOICEOVER_COMBO_DOWN: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M4.066 1.919L6.839 4.107L9.612 1.919",
        width: 1.75,
        color: Color32::from_rgb(0xEB, 0xEB, 0xEB),
    },
];

// CapCut 10.0 REA SVG: `GeneralBizUI/resources/controls/combobox/new_color_table_upPull.svg` (`14×8`)
const OPS_VOICEOVER_COMBO_UP: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M4.066 5.419L6.839 3.232L9.612 5.419",
        width: 1.75,
        color: Color32::from_rgb(0xEB, 0xEB, 0xEB),
    },
];

// CapCut 10.0 REA SVG: `GeneralBizUI/resources/controls/spinbox/new_color_table_upIcon.svg` (`12×8`, `#EBEBEB`)
const OPS_VOICEOVER_SPIN_UP: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M8.6 6.3C8.4 6.3 8.2 6.2 8.1 6.1L5.8 4.3L3.6 6.1C3.2 6.4 2.7 6.3 2.4 6C2.1 5.6 2.1 5 2.5 4.7L5.3 2.5C5.6 2.2 6.1 2.2 6.4 2.5L9.2 4.7C9.5 5 9.6 5.6 9.3 6C9.1 6.2 8.9 6.3 8.6 6.3Z",
        color: Color32::from_rgb(0xEB, 0xEB, 0xEB),
    },
];

// CapCut 10.0 REA SVG: `GeneralBizUI/resources/controls/spinbox/new_color_table_downIcon.svg` (`12×8`, `#EBEBEB`)
const OPS_VOICEOVER_SPIN_DOWN: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M5.8 6C5.6 6 5.5 5.9 5.3 5.8L2.5 3.6C2.1 3.3 2.1 2.7 2.4 2.4C2.7 2 3.2 1.9 3.6 2.2L5.8 4L8 2.2C8.4 1.9 9 2 9.3 2.4C9.6 2.8 9.5 3.3 9.2 3.6L6.4 5.8C6.2 5.9 6 6 5.8 6Z",
        color: Color32::from_rgb(0xEB, 0xEB, 0xEB),
    },
];

// CapCut 10.0 REA SVG: `qrc:/Export/resources/video.svg` (`20×20`, `#AEAEB2` filmstrip with 10 sprocket cutouts & 2 frames)
const OPS_EXPORT_VIDEO_FILM: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M17.16 16.86C17.634 16.86 18.016 16.717 18.305 16.434C18.594 16.15 18.738 15.774 18.738 15.304V4.688C18.738 4.22 18.594 3.845 18.305 3.563C18.015 3.283 17.635 3.142 17.16 3.142H2.84C2.36 3.142 1.978 3.282 1.691 3.563C1.405 3.845 1.261 4.22 1.261 4.689V15.306C1.261 15.774 1.405 16.151 1.691 16.435C1.978 16.718 2.361 16.86 2.84 16.86H17.16ZM3.738 5.937H2.824C2.72 5.937 2.634 5.904 2.566 5.839C2.499 5.774 2.465 5.694 2.465 5.601V4.804C2.465 4.548 2.592 4.421 2.848 4.421H3.738C3.842 4.421 3.926 4.455 3.988 4.522C4.051 4.59 4.082 4.676 4.082 4.78V5.6C4.082 5.694 4.051 5.774 3.988 5.839C3.926 5.904 3.842 5.937 3.738 5.937ZM14.441 9.358H5.543C5.433 9.358 5.346 9.326 5.281 9.261C5.216 9.196 5.184 9.106 5.184 8.991V4.781C5.184 4.671 5.216 4.584 5.281 4.519C5.346 4.453 5.434 4.421 5.543 4.421H14.441C14.556 4.421 14.646 4.453 14.711 4.519C14.776 4.584 14.809 4.671 14.809 4.78V8.991C14.809 9.106 14.776 9.196 14.711 9.261C14.646 9.326 14.556 9.358 14.441 9.358ZM17.161 5.937H16.254C16.15 5.937 16.065 5.904 16 5.839C15.935 5.774 15.902 5.694 15.902 5.601V4.781C15.902 4.676 15.935 4.591 16 4.522C16.065 4.455 16.15 4.421 16.254 4.421H17.144C17.4 4.421 17.527 4.548 17.527 4.804V5.601C17.527 5.694 17.495 5.774 17.43 5.839C17.365 5.904 17.275 5.937 17.16 5.937ZM3.737 8.374H2.823C2.719 8.374 2.633 8.34 2.565 8.272C2.498 8.205 2.464 8.124 2.464 8.03V7.22C2.464 7.12 2.496 7.037 2.562 6.97C2.627 6.902 2.714 6.868 2.823 6.868H3.737C3.841 6.868 3.925 6.902 3.987 6.97C4.05 7.037 4.081 7.12 4.081 7.22V8.032C4.081 8.126 4.05 8.207 3.987 8.274C3.925 8.342 3.841 8.376 3.737 8.374ZM17.159 8.374H16.253C16.149 8.374 16.064 8.34 15.999 8.272C15.934 8.205 15.901 8.124 15.901 8.03V7.22C15.901 7.12 15.934 7.037 15.999 6.97C16.064 6.902 16.149 6.868 16.253 6.868H17.159C17.274 6.868 17.364 6.902 17.429 6.97C17.494 7.037 17.526 7.12 17.526 7.22V8.032C17.526 8.126 17.494 8.207 17.429 8.274C17.364 8.342 17.274 8.376 17.159 8.374ZM3.738 10.75H2.824C2.72 10.75 2.634 10.716 2.566 10.648C2.499 10.581 2.465 10.5 2.465 10.406V9.602C2.465 9.497 2.497 9.412 2.563 9.344C2.628 9.276 2.715 9.242 2.824 9.242H3.738C3.842 9.242 3.926 9.276 3.988 9.344C4.051 9.411 4.082 9.497 4.082 9.602V10.406C4.082 10.5 4.051 10.581 3.988 10.648C3.926 10.716 3.842 10.75 3.738 10.75ZM17.16 10.75H16.254C16.15 10.75 16.065 10.716 16 10.648C15.935 10.581 15.902 10.5 15.902 10.406V9.602C15.902 9.497 15.935 9.412 16 9.344C16.065 9.276 16.15 9.242 16.254 9.242H17.16C17.275 9.242 17.365 9.276 17.43 9.344C17.495 9.411 17.527 9.497 17.527 9.602V10.406C17.527 10.5 17.495 10.581 17.43 10.648C17.365 10.716 17.275 10.75 17.16 10.75ZM14.441 15.563H5.543C5.433 15.563 5.346 15.531 5.281 15.469C5.216 15.406 5.184 15.318 5.184 15.203V11.016C5.184 10.901 5.216 10.812 5.281 10.75C5.346 10.687 5.434 10.656 5.543 10.656H14.441C14.556 10.656 14.646 10.687 14.711 10.75C14.776 10.813 14.809 10.901 14.809 11.016V15.203C14.809 15.318 14.776 15.406 14.711 15.469C14.646 15.531 14.556 15.563 14.441 15.563ZM3.738 13.133H2.824C2.72 13.133 2.634 13.1 2.566 13.035C2.499 12.97 2.465 12.888 2.465 12.789V11.992C2.465 11.882 2.497 11.796 2.563 11.73C2.628 11.665 2.715 11.633 2.824 11.633H3.738C3.842 11.633 3.926 11.665 3.988 11.73C4.051 11.796 4.082 11.883 4.082 11.992V12.789C4.082 12.888 4.051 12.97 3.988 13.035C3.926 13.1 3.842 13.133 3.738 13.133ZM17.16 13.133H16.254C16.15 13.133 16.065 13.1 16 13.035C15.935 12.97 15.902 12.888 15.902 12.789V11.992C15.902 11.882 15.935 11.796 16 11.73C16.065 11.665 16.15 11.633 16.254 11.633H17.16C17.275 11.633 17.365 11.665 17.43 11.73C17.495 11.796 17.527 11.883 17.527 11.992V12.789C17.527 12.888 17.495 12.97 17.43 13.035C17.365 13.1 17.275 13.133 17.16 13.133ZM3.738 15.563H2.848C2.592 15.563 2.465 15.437 2.465 15.187V14.398C2.465 14.299 2.499 14.216 2.566 14.148C2.634 14.081 2.72 14.047 2.824 14.047H3.738C3.842 14.047 3.926 14.081 3.988 14.148C4.051 14.216 4.082 14.299 4.082 14.398V15.218C4.082 15.323 4.051 15.406 3.988 15.468C3.926 15.531 3.842 15.563 3.738 15.563ZM17.145 15.563H16.254C16.15 15.563 16.065 15.531 16 15.469C15.935 15.406 15.902 15.323 15.902 15.219V14.399C15.902 14.299 15.935 14.216 16 14.149C16.065 14.081 16.15 14.047 16.254 14.047H17.16C17.275 14.047 17.365 14.081 17.43 14.148C17.495 14.216 17.527 14.299 17.527 14.398V15.188C17.527 15.438 17.4 15.562 17.145 15.562Z",
        color: Color32::from_rgb(0xAE, 0xAE, 0xB2),
    },
];

// CapCut 10.0 REA SVG: Export footer `12×12` white circle with crisp `!` cutout (`#FFFFFF`,
// identical geometry to CapCut `Alert.svg` `12×12` verified pixel-for-pixel against `ExportHomeBottom`).
const OPS_EXPORT_INFO_BANG: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M6 12C9.29188 12 12 9.29052 12 5.99699C12 2.70346 9.29188 0 6 0C2.70812 0 0 2.70346 0 5.99699C0 9.29052 2.70812 12 6 12ZM6 6.858C5.60883 6.858 5.38014 6.64124 5.36209 6.24385L5.27182 3.75113C5.24774 3.32965 5.54865 3.04666 5.99398 3.04666C6.43932 3.04666 6.74624 3.33567 6.72217 3.75715L6.6319 6.23783C6.61384 6.64124 6.38516 6.858 6 6.858ZM6 8.90517C5.55466 8.90517 5.20562 8.62218 5.20562 8.19468C5.20562 7.76718 5.55466 7.47817 6 7.47817C6.45135 7.47817 6.78836 7.76718 6.78836 8.19468C6.78836 8.62218 6.44534 8.90517 6 8.90517Z",
        color: Color32::WHITE,
    },
];

// CapCut 10.0 REA SVG: `qrc:/Export/resources/EditPath.svg` (`16×16` crisp white rounded folder)
const OPS_EXPORT_EDIT_PATH: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M2.75 4.25C2.75 3.7 3.2 3.25 3.75 3.25H6.4L8.6 4.75H12.25C12.8 4.75 13.25 5.2 13.25 5.75V11.25C13.25 11.8 12.8 12.25 12.25 12.25H3.75C3.2 12.25 2.75 11.8 2.75 11.25Z",
        width: 1.5,
        color: Color32::WHITE,
    },
];

// CapCut 10.0 REA SVG: `qrc:/Export/resources/cover_edit_btn.svg` (`14×14`, `#D4D4D4`)
const OPS_EXPORT_COVER_PENCIL: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M8.43828 2.20987L10.8248 4.58575L5.79028 9.5944L3.24984 9.74767L3.40379 7.21852L8.43828 2.20987Z",
        width: 1.17,
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
    DrawOp::Stroke {
        path: "M2.44189 12.2319H11.1141",
        width: 1.17,
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
];

// CapCut 10.0 REA SVG: `qrc:/GeneralBiz/resources/VideoRecord/moveItem.svg` (`24×24`, `#999999`)
const OPS_REC_MOVE_GRIP: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M9.5 19C9.5 18.1716 8.82843 17.5 8 17.5C7.17157 17.5 6.5 18.1716 6.5 19C6.5 19.8284 7.17157 20.5 8 20.5C8.82843 20.5 9.5 19.8284 9.5 19ZM9.5 12C9.5 11.1716 8.82843 10.5 8 10.5C7.17157 10.5 6.5 11.1716 6.5 12C6.5 12.8284 7.17157 13.5 8 13.5C8.82843 13.5 9.5 12.8284 9.5 12ZM8 3.5C8.82843 3.5 9.5 4.17157 9.5 5C9.5 5.82843 8.82843 6.5 8 6.5C7.17157 6.5 6.5 5.82843 6.5 5C6.5 4.17157 7.17157 3.5 8 3.5ZM17.5 19C17.5 18.1716 16.8284 17.5 16 17.5C15.1716 17.5 14.5 18.1716 14.5 19C14.5 19.8284 15.1716 20.5 16 20.5C16.8284 20.5 17.5 19.8284 17.5 19ZM17.5 12C17.5 11.1716 16.8284 10.5 16 10.5C15.1716 10.5 14.5 11.1716 14.5 12C14.5 12.8284 15.1716 13.5 16 13.5C16.8284 13.5 17.5 12.8284 17.5 12ZM16 3.5C16.8284 3.5 17.5 4.17157 17.5 5C17.5 5.82843 16.8284 6.5 16 6.5C15.1716 6.5 14.5 5.82843 14.5 5C14.5 4.17157 15.1716 3.5 16 3.5Z",
        color: Color32::from_rgb(0x99, 0x99, 0x99),
    },
];

// CapCut 10.0 REA SVG: `qrc:/GeneralBiz/resources/VideoRecord/cameraOn.svg` (`24×24`, `#FFFFFF`)
const OPS_REC_CAMERA_ON: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M3 6H16L16 14.919V16.5157V18H3V6ZM16 4H3C1.89543 4 1 4.89543 1 6V18C1 19.1046 1.89543 20 3 20H16C17.1046 20 18 19.1046 18 18V16.5157V14.919V6C18 4.89543 17.1046 4 16 4ZM22.2486 16.5631L18.9999 14.6738V9.67387L22.2221 7.51997C22.5544 7.29789 23 7.53603 23 7.93566V16.1308C23 16.5164 22.582 16.7569 22.2486 16.5631Z",
        color: Color32::WHITE,
    },
];

// CapCut 10.0 REA SVG: `qrc:/GeneralBiz/resources/VideoRecord/cameraOff.svg` (`24×24`, `#FFFFFF`)
const OPS_REC_CAMERA_OFF: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M3.82133 2.40719C3.62606 2.21193 3.30948 2.21193 3.11422 2.40719L2.40711 3.1143C2.21185 3.30956 2.21185 3.62614 2.40711 3.8214L18.6706 20.0849C18.8658 20.2801 19.1824 20.2801 19.3777 20.0849L20.0848 19.3778C20.28 19.1825 20.28 18.8659 20.0848 18.6706L18 16.5859V16.5156V14.9189V5.99992C18 4.89535 17.1046 3.99992 16 3.99992H5.41406L3.82133 2.40719ZM7.41406 5.99992L16 14.5859L16 5.99992H7.41406ZM1 5.99992C1 5.7668 1.03989 5.543 1.1132 5.33496L3 7.22176V17.9999H13.7782L15.7782 19.9999H3C1.89543 19.9999 1 19.1045 1 17.9999V5.99992ZM22.2486 16.563L18.9999 14.6737V9.6738L22.2221 7.5199C22.5544 7.29782 23 7.53595 23 7.93558V16.1308C23 16.5164 22.582 16.7568 22.2486 16.563Z",
        color: Color32::WHITE,
    },
];

// CapCut 10.0 REA SVG: `qrc:/GeneralBiz/resources/VideoRecord/microphoneOn.svg` (`24×24`, `#FFFFFF`)
const OPS_REC_MIC_ON: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M14.9999 12V7C14.9999 5.34315 13.6568 4 11.9999 4C10.343 4 8.9999 5.34315 8.9999 7V12C8.9999 13.6569 10.343 15 11.9999 15C13.6568 15 14.9999 13.6569 14.9999 12ZM11.9999 2C9.23848 2 6.9999 4.23858 6.9999 7V12C6.9999 14.7614 9.23848 17 11.9999 17C14.7613 17 16.9999 14.7614 16.9999 12V7C16.9999 4.23858 14.7613 2 11.9999 2ZM4.9999 13C5.27605 13 5.49719 13.2246 5.52649 13.4992C5.81886 16.2391 8.49175 18.5625 11.9999 18.5625C15.5081 18.5625 18.1809 16.2391 18.4733 13.4992C18.5026 13.2246 18.7238 13 18.9999 13H19.9999C20.276 13 20.5018 13.2247 20.482 13.5001C20.2131 17.2374 16.9502 20.0929 12.9999 20.51V22.5C12.9999 22.7761 12.776 23 12.4999 23H11.4999C11.2238 23 10.9999 22.7761 10.9999 22.5V20.51C7.0496 20.0929 3.78672 17.2374 3.51781 13.5001C3.498 13.2247 3.72376 13 3.9999 13H4.9999Z",
        color: Color32::WHITE,
    },
];

// CapCut 10.0 REA SVG: `qrc:/GeneralBiz/resources/VideoRecord/microphoneOff.svg` (`24×24`, `#FFFFFF`)
const OPS_REC_MIC_OFF: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M15 12V7C15 5.34315 13.6568 4 12 4C10.3431 4 8.99998 5.34315 8.99998 7V7.58584L14.7076 13.2935C14.895 12.9018 15 12.4632 15 12ZM16.1716 14.7574L17.4443 16.0302C18.0138 15.28 18.3759 14.4127 18.4734 13.4992C18.5027 13.2246 18.7238 13 19 13H20C20.2761 13 20.5019 13.2247 20.4821 13.5001C20.3746 14.9935 19.7891 16.3461 18.8727 17.4586L20.8388 19.4246C21.034 19.6199 21.034 19.9365 20.8388 20.1317L20.1317 20.8388C19.9364 21.0341 19.6198 21.0341 19.4246 20.8388L3.16109 4.57538C2.96583 4.38012 2.96583 4.06354 3.1611 3.86828L3.8682 3.16117C4.06346 2.96591 4.38005 2.96591 4.57531 3.16117L7.15886 5.74472C7.71575 3.59087 9.67208 2 12 2C14.7614 2 17 4.23858 17 7V12C17 13.0191 16.6951 13.967 16.1716 14.7574ZM6.99998 11.2421L9.84478 14.0869C9.86718 14.11 9.88995 14.1328 9.91308 14.1552L12.7081 16.9502C12.4768 16.983 12.2404 17 12 17C9.23856 17 6.99998 14.7614 6.99998 12V11.2421ZM12 18.5625C12.7206 18.5625 13.406 18.4645 14.0428 18.2849L15.6051 19.8473C14.7927 20.186 13.9148 20.4134 13 20.51V22.5C13 22.7761 12.7761 23 12.5 23H11.5C11.2238 23 11 22.7761 11 22.5V20.51C7.04967 20.0929 3.7868 17.2374 3.51789 13.5001C3.49807 13.2247 3.72384 13 3.99998 13H4.99998C5.27612 13 5.49726 13.2246 5.52656 13.4992C5.81894 16.2391 8.49183 18.5625 12 18.5625Z",
        color: Color32::WHITE,
    },
];

// CapCut 10.0 REA SVG: `qrc:/GeneralBiz/resources/VideoRecord/startRecording.svg` (`24×24`, `#FFFFFF`)
const OPS_REC_START_DOT: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M3.71055 12.0001C3.71055 16.5783 7.42192 20.2897 12.0001 20.2897C16.5783 20.2897 20.2897 16.5783 20.2897 12.0001C20.2897 7.42192 16.5783 3.71055 12.0001 3.71055C7.42192 3.71055 3.71055 7.42192 3.71055 12.0001ZM12.0001 1.5C6.20106 1.5 1.5 6.20106 1.5 12.0001C1.5 17.7992 6.20106 22.5002 12.0001 22.5002C17.7992 22.5002 22.5002 17.7992 22.5002 12.0001C22.5002 6.20106 17.7992 1.5 12.0001 1.5Z",
        color: Color32::WHITE,
    },
    DrawOp::FillNonZero {
        path: "M5.9211 12.0001C5.9211 8.64277 8.64277 5.9211 12.0001 5.9211C15.3575 5.9211 18.0791 8.64277 18.0791 12.0001C18.0791 15.3575 15.3575 18.0791 12.0001 18.0791C8.64277 18.0791 5.9211 15.3575 5.9211 12.0001Z",
        color: Color32::WHITE,
    },
];

// CapCut 10.0 REA SVG: `qrc:/GeneralBiz/resources/VideoRecord/recordPauseBtn.svg` (`36×36`)
const OPS_REC_PAUSE_CIRCLE: &[DrawOp] = &[
    DrawOp::Ellipse {
        cx: 18.0,
        cy: 18.0,
        rx: 18.0,
        ry: 18.0,
        color: rgba(0xFF, 0xFF, 0xFF, 0x0F),
    },
    DrawOp::FillNonZero {
        path: "M12.1663 11.333C11.7061 11.333 11.333 11.7061 11.333 12.1663V23.833C11.333 24.2932 11.7061 24.6663 12.1663 24.6663H14.6663C15.1266 24.6663 15.4997 24.2932 15.4997 23.833V12.1663C15.4997 11.7061 15.1266 11.333 14.6663 11.333H12.1663Z",
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
    DrawOp::FillNonZero {
        path: "M21.333 11.333C20.8728 11.333 20.4997 11.7061 20.4997 12.1663V23.833C20.4997 24.2932 20.8728 24.6663 21.333 24.6663H23.833C24.2932 24.6663 24.6663 24.2932 24.6663 23.833V12.1663C24.6663 11.7061 24.2932 11.333 23.833 11.333H21.333Z",
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

// CapCut 10.0 REA SVG: `qrc:/GeneralBiz/resources/VideoRecord/recordRestartBtn.svg` (`20×20`, `#FAFAFA`)
const OPS_REC_RESUME_PLAY: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M16.667 9.278C17.2225 9.59875 17.2225 10.4006 16.667 10.7214L5.41699 17.2166C4.86144 17.5373 4.16699 17.1364 4.16699 16.4949L4.16699 3.5045C4.16699 2.863 4.86144 2.46206 5.41699 2.78281L16.667 9.278Z",
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

// CapCut 10.0 REA SVG: `qrc:/GeneralBiz/resources/VideoRecord/recordStopBtn.svg` (`36×36`, `#AE1C1C` inner rounded square)
const OPS_REC_STOP_CIRCLE: &[DrawOp] = &[
    DrawOp::Ellipse {
        cx: 18.0,
        cy: 18.0,
        rx: 18.0,
        ry: 18.0,
        color: rgba(0xFF, 0xFF, 0xFF, 0x0F),
    },
    DrawOp::FillNonZero {
        path: "M14 10H22C24.2091 10 26 11.7909 26 14V22C26 24.2091 24.2091 26 22 26H14C11.7909 26 10 24.2091 10 22V14C10 11.7909 11.7909 10 14 10Z",
        color: Color32::from_rgb(0xAE, 0x1C, 0x1C),
    },
];

// CapCut 10.0 REA SVG: `qrc:/GeneralBiz/resources/VideoRecord/rangeSliderLeft.svg` (`12×28`)
const OPS_REC_RANGE_SLIDER_LEFT: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M12 0H4C1.79086 0 0 1.79086 0 4V24C0 26.2091 1.79086 28 4 28H12V0Z",
        color: Color32::WHITE,
    },
    DrawOp::FillNonZero {
        path: "M6 9C6.41421 9 6.75 9.33579 6.75 9.75V18.25C6.75 18.6642 6.41421 19 6 19C5.58579 19 5.25 18.6642 5.25 18.25V9.75C5.25 9.33579 5.58579 9 6 9Z",
        color: Color32::from_rgb(0x80, 0x80, 0x80),
    },
];

// CapCut 10.0 REA SVG: `qrc:/GeneralBiz/resources/VideoRecord/rangeSliderRight.svg` (`12×28`)
const OPS_REC_RANGE_SLIDER_RIGHT: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M0 0H8C10.2091 0 12 1.79086 12 4V24C12 26.2091 10.2091 28 8 28H0V0Z",
        color: Color32::WHITE,
    },
    DrawOp::FillNonZero {
        path: "M6 9C6.41421 9 6.75 9.33579 6.75 9.75V18.25C6.75 18.6642 6.41421 19 6 19C5.58579 19 5.25 18.6642 5.25 18.25V9.75C5.25 9.33579 5.58579 9 6 9Z",
        color: Color32::from_rgb(0x80, 0x80, 0x80),
    },
];

// CapCut 10.0 REA SVG: `qrc:/GeneralBiz/resources/VideoRecord/arrowUp.svg` (`8×16`, downward chevron)
const OPS_REC_ARROW_DOWN: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M1.17157 6.8288L4 9.65723L6.82843 6.8288",
        width: 1.8,
        color: Color32::WHITE,
    },
];

// CapCut 10.2.0.4372 REA SVG: `qrc:/HomeScene/resources/little_star.svg` (`14×15`, `#D4D4D4`)
const OPS_REC_LITTLE_STAR: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M11.9735 0.82385C11.8843 0.644654 11.6287 0.644654 11.5395 0.82385L11.1019 1.70294L10.2228 2.14053C10.0436 2.22973 10.0436 2.48538 10.2228 2.57458L11.1019 3.01216L11.5395 3.89126C11.6287 4.07045 11.8843 4.07045 11.9735 3.89126L12.4111 3.01216L13.2902 2.57458C13.4694 2.48538 13.4694 2.22973 13.2902 2.14053L12.4111 1.70294L11.9735 0.82385Z",
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
    DrawOp::FillEvenOdd {
        path: "M6.39558 1.9612C6.63497 1.44821 7.36443 1.44821 7.60382 1.9612L9.23052 5.44697C9.29674 5.58888 9.41081 5.70294 9.55271 5.76917L13.0385 7.39586C13.5515 7.63526 13.5515 8.36471 13.0385 8.6041L9.55271 10.2308C9.41081 10.297 9.29674 10.4111 9.23052 10.553L7.60382 14.0388C7.36443 14.5518 6.63497 14.5518 6.39558 14.0388L4.76889 10.553C4.70266 10.4111 4.58859 10.297 4.44669 10.2308L0.960915 8.6041C0.447924 8.36471 0.447924 7.63526 0.960915 7.39586L4.44669 5.76917C4.58859 5.70294 4.70266 5.58888 4.76889 5.44697L6.39558 1.9612Z",
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
];

// CapCut 10.2.0.4372 REA SVG: `qrc:/GeneralBiz/resources/VideoRecord/TTS.svg` (`20×20`, `#6461FF`)
const OPS_REC_TTS_BADGE: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M0.833008 6.33398C0.833008 4.67713 2.17615 3.33398 3.83301 3.33398H14.4997C16.1565 3.33398 17.4997 4.67713 17.4997 6.33398V10.415C16.8584 10.1476 16.1548 10 15.4167 10C12.4251 10 10 12.4251 10 15.4167C10 15.8471 10.0502 16.2659 10.1451 16.6673H3.83301C2.17615 16.6673 0.833008 15.3242 0.833008 13.6673V6.33398ZM7.5 11.2365V8.76345C7.5 8.19414 8.10938 7.83239 8.60918 8.10501L10.8762 9.34155C11.3974 9.62583 11.3974 10.3742 10.8762 10.6584L8.60918 11.895C8.10938 12.1676 7.5 11.8059 7.5 11.2365Z",
        color: Color32::from_rgb(0x64, 0x61, 0xFF),
    },
    DrawOp::FillEvenOdd {
        path: "M15.4141 18.7554C15.9663 18.7554 16.4141 18.3077 16.4141 17.7554V13.0801C16.4141 12.5278 15.9663 12.0801 15.4141 12.0801C14.8618 12.0801 14.4141 12.5278 14.4141 13.0801V17.7554C14.4141 18.3077 14.8618 18.7554 15.4141 18.7554ZM12.7285 17.4212C12.1762 17.4212 11.7285 16.9735 11.7285 16.4212V14.416C11.7285 13.8637 12.1762 13.416 12.7285 13.416C13.2808 13.416 13.7285 13.8637 13.7285 14.416V16.4212C13.7285 16.9735 13.2808 17.4212 12.7285 17.4212ZM18.1035 13.416C18.6558 13.416 19.1035 13.8637 19.1035 14.416V16.4212C19.1035 16.9735 18.6558 17.4212 18.1035 17.4212C17.5512 17.4212 17.1035 16.9735 17.1035 16.4212V14.416C17.1035 13.8637 17.5512 13.416 18.1035 13.416Z",
        color: rgba(0x64, 0x61, 0xFF, 0x80),
    },
];

// CapCut 10.2.0.4372 REA SVG: `qrc:/GeneralBiz/resources/VideoRecord/circleBtnOn.svg` (`29×29`)
const OPS_REC_HEAD_CIRCLE_ON: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M8.8335 0.1016H20.8335C25.2518 0.1016 28.8335 3.6833 28.8335 8.1016V20.1016C28.8335 24.5198 25.2518 28.1016 20.8335 28.1016H8.8335C4.4152 28.1016 0.8335 24.5198 0.8335 20.1016V8.1016C0.8335 3.6833 4.4152 0.1016 8.8335 0.1016Z",
        color: rgba(0xFF, 0xFF, 0xFF, 0x0F),
    },
    DrawOp::FillEvenOdd {
        path: "M14.8333 22.4342C19.4357 22.4342 23.1667 18.7033 23.1667 14.1009C23.1667 9.49854 19.4357 5.76758 14.8333 5.76758C10.231 5.76758 6.5 9.49854 6.5 14.1009C6.5 18.7033 10.231 22.4342 14.8333 22.4342ZM14.8333 20.7676C18.5152 20.7676 21.5 17.7828 21.5 14.1009C21.5 10.419 18.5152 7.43424 14.8333 7.43424C11.1514 7.43424 8.16667 10.419 8.16667 14.1009C8.16667 17.7828 11.1514 20.7676 14.8333 20.7676Z",
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

// CapCut 10.2.0.4372 REA SVG: `qrc:/GeneralBiz/resources/VideoRecord/circleBtnOff.svg` (`29×29`)
const OPS_REC_HEAD_CIRCLE_OFF: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M14.3333 22.4342C18.9357 22.4342 22.6667 18.7033 22.6667 14.1009C22.6667 9.49854 18.9357 5.76758 14.3333 5.76758C9.73096 5.76758 6 9.49854 6 14.1009C6 18.7033 9.73096 22.4342 14.3333 22.4342ZM14.3333 20.7676C18.0152 20.7676 21 17.7828 21 14.1009C21 10.419 18.0152 7.43424 14.3333 7.43424C10.6514 7.43424 7.66667 10.419 7.66667 14.1009C7.66667 17.7828 10.6514 20.7676 14.3333 20.7676Z",
        color: Color32::from_rgb(0x99, 0x99, 0x99),
    },
];

// CapCut 10.2.0.4372 REA SVG: `qrc:/GeneralBiz/resources/VideoRecord/rectangleBtnOn.svg` (`29×29`)
const OPS_REC_HEAD_RECT_ON: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M8.5 0.1016H20.5C24.9183 0.1016 28.5 3.6833 28.5 8.1016V20.1016C28.5 24.5198 24.9183 28.1016 20.5 28.1016H8.5C4.0817 28.1016 0.5 24.5198 0.5 20.1016V8.1016C0.5 3.6833 4.0817 0.1016 8.5 0.1016Z",
        color: rgba(0xFF, 0xFF, 0xFF, 0x0F),
    },
    DrawOp::FillEvenOdd {
        path: "M9.5 6.60156C8.11929 6.60156 7 7.72085 7 9.10156V19.1016C7 20.4823 8.11929 21.6016 9.5 21.6016H19.5C20.8807 21.6016 22 20.4823 22 19.1016V9.10156C22 7.72085 20.8807 6.60156 19.5 6.60156H9.5ZM19.5 8.26823H9.5C9.03976 8.26823 8.66667 8.64133 8.66667 9.10156V19.1016C8.66667 19.5618 9.03976 19.9349 9.5 19.9349H19.5C19.9602 19.9349 20.3333 19.5618 20.3333 19.1016V9.10156C20.3333 8.64133 19.9602 8.26823 19.5 8.26823Z",
        color: Color32::WHITE,
    },
];

// CapCut 10.2.0.4372 REA SVG: `qrc:/GeneralBiz/resources/VideoRecord/rectangleBtnOff.svg` (`28×29`)
const OPS_REC_HEAD_RECT_OFF: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M8.99951 7.20508C7.6188 7.20508 6.49951 8.32437 6.49951 9.70508V19.7051C6.49951 21.0858 7.6188 22.2051 8.99951 22.2051H18.9995C20.3802 22.2051 21.4995 21.0858 21.4995 19.7051V9.70508C21.4995 8.32437 20.3802 7.20508 18.9995 7.20508H8.99951ZM18.9995 8.87174H8.99951C8.53927 8.87174 8.16618 9.24484 8.16618 9.70508V19.7051C8.16618 20.1653 8.53927 20.5384 8.99951 20.5384H18.9995C19.4597 20.5384 19.8328 20.1653 19.8328 19.7051V9.70508C19.8328 9.24484 19.4597 8.87174 18.9995 8.87174Z",
        color: Color32::from_rgb(0x99, 0x99, 0x99),
    },
];

// CapCut 10.2.0.4372 REA SVG: `qrc:/GeneralBiz/resources/VideoRecord/closeBtn.svg` (`29×29`)
const OPS_REC_HEAD_CLOSE: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M23.3335 14.1016C23.3335 18.796 19.5279 22.6016 14.8335 22.6016C10.1391 22.6016 6.3335 18.796 6.3335 14.1016C6.3335 9.40714 10.1391 5.60156 14.8335 5.60156C19.5279 5.60156 23.3335 9.40714 23.3335 14.1016Z",
        color: Color32::from_rgb(0x3A, 0x38, 0x3D),
    },
    DrawOp::FillEvenOdd {
        path: "M13.6552 14.1023L11.2647 11.7118C11.0694 11.5165 11.0694 11.1999 11.2647 11.0046L11.7361 10.5332C11.9314 10.338 12.2479 10.338 12.4432 10.5332L14.8337 12.9238L17.2242 10.5332C17.4195 10.338 17.7361 10.338 17.9314 10.5332L18.4028 11.0046C18.598 11.1999 18.598 11.5165 18.4028 11.7118L16.0122 14.1023L18.4028 16.4928C18.598 16.6881 18.598 17.0046 18.4028 17.1999L17.9314 17.6713C17.7361 17.8666 17.4195 17.8666 17.2242 17.6713L14.8337 15.2808L12.4432 17.6713C12.2479 17.8666 11.9314 17.8666 11.7361 17.6713L11.2647 17.1999C11.0694 17.0046 11.0694 16.6881 11.2647 16.4928L13.6552 14.1023Z",
        color: Color32::from_rgb(0x99, 0x99, 0x99),
    },
];

// CapCut 10.2.0.4372 REA SVG: `qrc:/GeneralBiz/resources/VideoRecord/cameraLoading.svg` (`24×24`, `#00C1CD`)
const OPS_REC_CAMERA_LOADING: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M21.8486 12.001C21.8486 6.56172 17.4392 2.15234 12 2.15234C6.56075 2.15234 2.15137 6.56172 2.15137 12.001C2.15137 17.4402 6.56075 21.8496 12 21.8496C14.7196 21.8496 17.1818 20.7472 18.964 18.965",
        width: 2.7,
        color: Color32::from_rgb(0x00, 0xC1, 0xCD),
    },
];

// CapCut 10.2.0.4372 REA SVG: `qrc:/GeneralBiz/resources/VideoRecord/caption_generate.svg` (`20×20`, `#6461FF`)
const OPS_REC_TOOL_AUTO_CAPTIONS: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M13.1638 2.5H9.42467L7.01904 6.66667H10.7582L13.1638 2.5ZM12.6827 6.66667H18.3337V4.16667C18.3337 3.24619 17.5875 2.5 16.667 2.5H15.0883L12.6827 6.66667ZM3.33366 2.5H7.50017L5.09454 6.66667H1.66699V4.16667C1.66699 3.24619 2.41318 2.5 3.33366 2.5Z",
        color: rgba(0x64, 0x61, 0xFF, 0x80),
    },
    DrawOp::FillEvenOdd {
        path: "M18.3337 7.5H1.66699V15.8333C1.66699 16.7538 2.41318 17.5 3.33366 17.5H16.667C17.5875 17.5 18.3337 16.7538 18.3337 15.8333V7.5ZM6.1078 10.0114C6.75984 9.70734 7.53706 9.61528 8.25045 9.59104C8.52644 9.58166 8.75033 9.80717 8.75033 10.0833V10.75C8.75033 11.0261 8.52626 11.2481 8.25034 11.2593C7.65088 11.2837 7.16178 11.3589 6.81216 11.5219C6.61083 11.6158 6.48559 11.7259 6.40517 11.8512C6.32491 11.9762 6.25033 12.1769 6.25033 12.5164C6.25033 12.8398 6.32772 13.0296 6.41181 13.1502C6.49933 13.2759 6.63869 13.39 6.85879 13.4864C7.22306 13.646 7.70816 13.7161 8.2504 13.7399C8.52628 13.752 8.75033 13.9738 8.75033 14.2499V14.9166C8.75033 15.1928 8.52648 15.4184 8.25052 15.4083C7.59252 15.3842 6.83846 15.2971 6.18993 15.013C5.76314 14.826 5.34881 14.54 5.04437 14.1031C4.7365 13.6612 4.58366 13.1261 4.58366 12.5164C4.58366 11.9227 4.71785 11.3943 5.00272 10.9507C5.28744 10.5073 5.68369 10.2091 6.1078 10.0114ZM11.9411 10.0114C12.5932 9.70734 13.3704 9.61528 14.0838 9.59104C14.3598 9.58166 14.5837 9.80717 14.5837 10.0833V10.75C14.5837 11.0261 14.3596 11.2481 14.0837 11.2593C13.4842 11.2837 12.9951 11.3589 12.6455 11.5219C12.4442 11.6158 12.3189 11.7259 12.2385 11.8512C12.1582 11.9762 12.0837 12.1769 12.0837 12.5164C12.0837 12.8398 12.1611 13.0296 12.2451 13.1502C12.3327 13.2759 12.472 13.39 12.6921 13.4864C13.0564 13.646 13.5415 13.7161 14.0837 13.7399C14.3596 13.752 14.5837 13.9738 14.5837 14.2499V14.9166C14.5837 15.1928 14.3598 15.4184 14.0839 15.4083C13.4259 15.3842 12.6718 15.2971 12.0233 15.013C11.5965 14.826 11.1821 14.54 10.8777 14.1031C10.5698 13.6612 10.417 13.1261 10.417 12.5164C10.417 11.9227 10.5512 11.3943 10.8361 10.9507C11.1208 10.5073 11.517 10.2091 11.9411 10.0114Z",
        color: Color32::from_rgb(0x64, 0x61, 0xFF),
    },
];

// CapCut 10.2.0.4372 REA SVG: `qrc:/GeneralBiz/resources/VideoRecord/retouch.svg` (`20×20`, `#24A3FF`)
const OPS_REC_TOOL_RETOUCH: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M7.95638 9.66862C9.79733 9.66862 11.2897 8.17623 11.2897 6.33529C11.2897 4.49434 9.79733 3.00195 7.95638 3.00195C6.11543 3.00195 4.62305 4.49434 4.62305 6.33529C4.62305 8.17623 6.11543 9.66862 7.95638 9.66862ZM2.01457 13.5452C2.51837 11.7459 4.15841 10.502 6.02692 10.502H9.88557C11.7541 10.502 13.3942 11.7459 13.8979 13.5452L14.9124 17.1686H1L2.01457 13.5452Z",
        color: Color32::from_rgb(0x24, 0xA3, 0xFF),
    },
    DrawOp::FillNonZero {
        path: "M13.3465 8.63216C13.2667 8.43739 13.2227 8.22416 13.2227 8.00065C13.2227 7.08018 13.9688 6.33398 14.8893 6.33398C15.3162 6.33398 15.7056 6.49446 16.0004 6.75837C16.2953 6.49446 16.6847 6.33398 17.1115 6.33398C18.032 6.33398 18.7782 7.08018 18.7782 8.00065C18.7782 8.22416 18.7342 8.43739 18.6544 8.63216H18.6556C18.2196 9.76185 16.8658 10.7626 16.2778 11.1563C16.1087 11.2695 15.8922 11.2695 15.7231 11.1563C15.1351 10.7626 13.7813 9.76185 13.3453 8.63216H13.3465Z",
        color: rgba(0x24, 0xA3, 0xFF, 0x80),
    },
];

// CapCut 10.2.0.4372 REA SVG: `qrc:/GeneralBiz/resources/VideoRecord/enhance_voice.svg` (`20×20`, `#8120FD`)
const OPS_REC_TOOL_ENHANCE_VOICE: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M13.2507 5.83529C13.2507 7.67624 11.7583 9.16862 9.91732 9.16862C8.07637 9.16862 6.58398 7.67624 6.58398 5.83529C6.58398 3.99434 8.07637 2.50195 9.91732 2.50195C11.7583 2.50195 13.2507 3.99434 13.2507 5.83529Z",
        color: Color32::from_rgb(0x81, 0x20, 0xFD),
    },
    DrawOp::FillEvenOdd {
        path: "M2.81954 4.01389C2.73472 3.56154 2.29926 3.26359 1.8469 3.34841C1.39455 3.43322 1.0966 3.86869 1.18142 4.32104L1.79414 7.58891C2.14373 9.45337 3.50117 10.9131 5.23908 11.4473L5.97239 18.4835H13.6152L14.1341 13.111C14.1739 12.9529 14.1978 12.7953 14.2068 12.6396C14.5814 13.0126 14.8701 13.4775 15.0354 14.0066L16.2051 17.7494C16.3424 18.1887 16.8097 18.4335 17.249 18.2962C17.6883 18.1589 17.9332 17.6915 17.7959 17.2522L16.6262 13.5094C15.9739 11.4221 14.0408 10.0008 11.8538 10.0008H11.7207C11.717 10.0008 11.7134 10.0008 11.7098 10.0008H6.69602C5.09732 9.99487 3.7271 8.85425 3.43226 7.28176L2.81954 4.01389Z",
        color: Color32::from_rgb(0x81, 0x20, 0xFD),
    },
    DrawOp::FillNonZero {
        path: "M14.7857 7.29665L15.537 7.91999C16.1741 7.38867 16.5678 6.65629 16.5678 5.84761C16.5678 5.02437 16.1598 4.28019 15.5023 3.74672L14.751 4.37011C15.2162 4.74401 15.5053 5.26779 15.5053 5.84761C15.5053 6.41286 15.2305 6.92486 14.7857 7.29665Z",
        color: rgba(0x81, 0x20, 0xFD, 0x80),
    },
    DrawOp::FillNonZero {
        path: "M16.2883 8.54333L17.0396 9.16667C18.0612 8.31629 18.6928 7.14315 18.6928 5.84761C18.6928 4.53751 18.047 3.35257 17.005 2.5L16.2537 3.12335C17.1034 3.81638 17.6303 4.78094 17.6303 5.84761C17.6303 6.89972 17.1177 7.85248 16.2883 8.54333Z",
        color: rgba(0x81, 0x20, 0xFD, 0x80),
    },
];

// CapCut 10.2.0.4372 REA SVG: `qrc:/GeneralBiz/resources/VideoRecord/STS.svg` (`20×20`, `#00CAE0`)
const OPS_REC_TOOL_CHANGE_VOICE: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M12.8474 10.4906L11.3848 7.56541C11.3848 7.56541 11.3848 3.64648 6.75334 3.64648C1.76601 3.64648 -0.371486 10.0592 3.90334 13.6215V16.4715C3.90334 16.865 4.22233 17.184 4.61584 17.184H8.89084C9.28434 17.184 9.60334 16.865 9.60334 16.4715V15.4029H9.73534C10.9999 15.4029 11.9881 14.311 11.8622 13.0527L11.741 11.8404L12.5287 11.4465C12.8807 11.2706 13.0233 10.8426 12.8474 10.4906Z",
        color: Color32::from_rgb(0x00, 0xCA, 0xE0),
    },
    DrawOp::FillNonZero {
        path: "M15.833 13.332L16.5148 15.2007L18.333 15.832L16.5148 16.4128L15.833 18.332L15.3027 16.4128L13.333 15.832L15.3027 15.2007L15.833 13.332Z",
        color: Color32::from_rgb(0x00, 0xCA, 0xE0),
    },
    DrawOp::FillNonZero {
        path: "M15.2059 10.921L16.2935 11.537C16.8149 10.6109 16.9842 9.48648 16.6782 8.38136C16.3667 7.25633 15.6225 6.36746 14.6752 5.84482L14.0592 6.9326C14.7281 7.29752 15.2541 7.92254 15.4735 8.7149C15.6874 9.48736 15.5695 10.2733 15.2059 10.921Z",
        color: rgba(0x00, 0xCA, 0xE0, 0x80),
    },
    DrawOp::FillNonZero {
        path: "M17.3812 12.153L18.4689 12.769C19.3055 11.2862 19.5777 9.48471 19.0875 7.71426C18.5918 5.92391 17.4112 4.50735 15.9072 3.66935L15.2912 4.75707C16.5168 5.4374 17.4793 6.59012 17.8829 8.04781C18.281 9.48559 18.0602 10.9486 17.3812 12.153Z",
        color: rgba(0x00, 0xCA, 0xE0, 0x80),
    },
];

// CapCut 10.0 REA SVGs (`VECreator.dll` `GeneralBizUI/resources/controls/combobox/`):
// `favoriteFalseBtn.svg`, `favoriteTrueBtn.svg`, `downloadBtn.svg`, `upBtn.svg`, `dnBtn.svg`, `pick.svg`.
const FONT_FAV_STAR_PATH: &str = "M7.99997 10.9368L5.03437 12.2436L5.36083 9.01935L3.20153 6.60273L6.36889 5.91685L7.99997 3.11646L9.63105 5.91685L12.7984 6.60273L10.6391 9.01935L10.9656 12.2436L7.99997 10.9368Z";

const OPS_FONT_FAV_FALSE: &[DrawOp] = &[
    DrawOp::Ellipse {
        cx: 8.0,
        cy: 8.0,
        rx: 8.0,
        ry: 8.0,
        color: Color32::from_rgb(0x29, 0x29, 0x2D),
    },
    DrawOp::Stroke {
        path: FONT_FAV_STAR_PATH,
        width: 1.35,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

const OPS_FONT_FAV_TRUE: &[DrawOp] = &[
    DrawOp::Ellipse {
        cx: 8.0,
        cy: 8.0,
        rx: 8.0,
        ry: 8.0,
        color: Color32::from_rgb(0x29, 0x29, 0x2D),
    },
    DrawOp::FillNonZero {
        path: FONT_FAV_STAR_PATH,
        color: Color32::from_rgb(0xFC, 0xCF, 0x15),
    },
    DrawOp::Stroke {
        path: FONT_FAV_STAR_PATH,
        width: 1.1,
        color: Color32::from_rgb(0xFC, 0xCF, 0x15),
    },
];

const OPS_FONT_DOWNLOAD: &[DrawOp] = &[
    DrawOp::Ellipse {
        cx: 8.0,
        cy: 8.0,
        rx: 8.0,
        ry: 8.0,
        color: Color32::from_rgb(0x29, 0x29, 0x2D),
    },
    DrawOp::Stroke {
        path: "M7.95537 8.87573V3.74255",
        width: 1.5,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
    DrawOp::Stroke {
        path: "M5 11.4272H11",
        width: 1.5,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
    DrawOp::Stroke {
        path: "M10.7404 6.71838L7.95555 9.36035L5.17075 6.71838",
        width: 1.5,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

const OPS_FONT_SCROLL_UP: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M0.610876 5.16427L3.64641 2.12874C3.84167 1.93347 4.15825 1.93347 4.35352 2.12874L7.38905 5.16427C7.70403 5.47925 7.48095 6.01782 7.0355 6.01782L0.964429 6.01782C0.518977 6.01782 0.295893 5.47925 0.610876 5.16427Z",
    color: Color32::from_rgb(0x50, 0x50, 0x57),
}];

const OPS_FONT_SCROLL_DOWN: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M7.38912 2.83573L4.35359 5.87127C4.15833 6.06653 3.84175 6.06653 3.64648 5.87127L0.61095 2.83573C0.295967 2.52075 0.519051 1.98218 0.964504 1.98218L7.03557 1.98218C7.48102 1.98218 7.70411 2.52075 7.38912 2.83573Z",
    color: Color32::from_rgb(0x50, 0x50, 0x57),
}];

const OPS_FONT_PICK_CHECK: &[DrawOp] = &[DrawOp::Stroke {
    path: "M17.7122 11.6517L12.9392 16.4246L10.2876 13.773",
    width: 1.5,
    color: Color32::from_rgb(0x00, 0xC1, 0xCD),
}];

// CapCut 10.0 REA SVGs (`VECreator.dll` `new_color_table_upPull.svg` / `downPull.svg`, `14×8`):
// Crisp `1.75px` rounded `#EBEBEB` chevrons for `VESpinBox` (`Font`, `Font size`, `Character`, `Line`)
// and `VEColorComboBox` dropdown arrows.
const OPS_TEXT_SPIN_UP: &[DrawOp] = &[DrawOp::Stroke {
    path: "M4.066 5.419L6.839 3.232L9.612 5.419",
    width: 1.75,
    color: Color32::from_rgb(0xEB, 0xEB, 0xEB),
}];

const OPS_TEXT_SPIN_DOWN: &[DrawOp] = &[DrawOp::Stroke {
    path: "M4.066 1.919L6.839 4.107L9.612 1.919",
    width: 1.75,
    color: Color32::from_rgb(0xEB, 0xEB, 0xEB),
}];

const OPS_TEXT_COLOR_CHEVRON: &[DrawOp] = &[DrawOp::Stroke {
    path: "M4.066 2.919L6.839 5.107L9.612 2.919",
    width: 1.75,
    color: Color32::from_rgb(0xEB, 0xEB, 0xEB),
}];

// CapCut 10.0 REA SVGs (`VECreator.dll` `FunctionPanel/resources/Text/Align/`):
// `boldHov.svg`, `undersHov.svg`, `ltalicHov.svg` (`26×22`, `#FAFAFA`).
const OPS_TEXT_PAT_BOLD: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M9.63892 5.33325H8.88892V6.08325V9.99992V10.7499V11.4999V15.4166V16.1666H9.63892H13.5278C15.2307 16.1666 16.6111 14.7861 16.6111 13.0833C16.6111 11.9505 16.0003 10.9604 15.0901 10.4244C15.5534 9.88497 15.8334 9.18347 15.8334 8.41659C15.8334 6.71371 14.4529 5.33325 12.75 5.33325H9.63892ZM12.75 9.99992C13.6245 9.99992 14.3334 9.29104 14.3334 8.41659C14.3334 7.54213 13.6245 6.83325 12.75 6.83325H10.3889V9.99992H12.75ZM10.3889 11.4999V14.6666H13.5278C14.4023 14.6666 15.1111 13.9577 15.1111 13.0833C15.1111 12.2088 14.4023 11.4999 13.5278 11.4999H12.75H10.3889Z",
    color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
}];

const OPS_TEXT_PAT_UNDERLINE: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M10.7501 10V6H9.25007V10C9.25007 12.0711 10.929 13.75 13.0001 13.75C15.0711 13.75 16.7501 12.0711 16.7501 10V6H15.2501V10C15.2501 11.2426 14.2427 12.25 13.0001 12.25C11.7574 12.25 10.7501 11.2426 10.7501 10ZM9.1272 16.3846H16.9853V14.8846H9.1272V16.3846Z",
    color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
}];

const OPS_TEXT_PAT_ITALIC: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M16.1111 6.83325H14.4132L13.1076 14.6666H15.3334V16.1666H9.88892V14.6666H11.5869L12.8925 6.83325H10.6667V5.33325H16.1111V6.83325Z",
    color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
}];

// CapCut 10.0 REA SVGs (`upper_TT.svg`, `lower_tt.svg`, `up_and_down_Tt.svg`, `26×22`, `#FFFFFF`).
const OPS_TEXT_CASE_UPPER: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M12.5011 8.19434L10.0011 8.19434L10.0011 15.3054H8.5011L8.5011 8.19434L6.0011 8.19434V6.69434H12.5011V8.19434ZM19.9989 8.19434L17.4989 8.19434V15.3054H15.9989V8.19434L13.4989 8.19434V6.69434H19.9989V8.19434Z",
    color: Color32::WHITE,
}];

const OPS_TEXT_CASE_LOWER: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M9.60791 8.85764V7.483L10.347 7.23L11.1049 6.98462L11.1079 6.98462V8.85764L12.5746 8.85764V10.3576H11.1079V13.2652C11.1079 13.4033 11.2198 13.5152 11.3579 13.5152H12.4254V15.0152H11.3579C10.3914 15.0152 9.60791 14.2317 9.60791 13.2652V10.3576H8.57458V8.85764L9.60791 8.85764ZM14.4587 8.85764V7.483L15.1978 7.23L15.9558 6.98462L15.9587 6.98462V8.85764L17.4254 8.85764V10.3576H15.9587V13.2652C15.9587 13.4033 16.0707 13.5152 16.2087 13.5152H17.2762V15.0152H16.2087C15.2422 15.0152 14.4587 14.2317 14.4587 13.2652V10.3576H13.4254V8.85764L14.4587 8.85764Z",
    color: Color32::WHITE,
}];

const OPS_TEXT_CASE_TITLE: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M14.3444 8.19434L11.5802 8.19434L11.5802 15.3054H10.0802L10.0802 8.19434L7.31616 8.19434V6.69434H14.3444V8.19434ZM17.3663 9.1478V7.27478H17.3635L16.6053 7.52021L15.8663 7.77321V9.1478H14.833V10.6478H15.8663V13.5554C15.8663 14.5219 16.6498 15.3054 17.6163 15.3054H18.6838V13.8054H17.6163C17.4782 13.8054 17.3663 13.6934 17.3663 13.5554V10.6478H18.6838V9.1478L17.3663 9.1478Z",
    color: Color32::WHITE,
}];

// CapCut 10.0 REA SVGs (`new_color_table_align*Outlined.svg` / `defaultAlign*Outlined.svg`, `14×14`):
// Selected: `stroke="#FFFFFF"`, `opacity="0.9"` (`0xE6`), `stroke-width="1.5"`.
// Default: `stroke="#FFFFFF"`, `opacity="0.5"` (`0x80`), `stroke-width="1.3"`.
const ALIGN_SEL_COL: Color32 = rgba(0xFF, 0xFF, 0xFF, 0xE6);
const ALIGN_DEF_COL: Color32 = rgba(0xFF, 0xFF, 0xFF, 0x80);

const OPS_TEXT_ALIGN_LEFT_SEL: &[DrawOp] = &[
    DrawOp::Stroke { path: "M0.7 1.75L13.3 1.75", width: 1.5, color: ALIGN_SEL_COL },
    DrawOp::Stroke { path: "M0.7 5.25L10.5 5.25", width: 1.5, color: ALIGN_SEL_COL },
    DrawOp::Stroke { path: "M0.7 8.75L13.3 8.75", width: 1.5, color: ALIGN_SEL_COL },
    DrawOp::Stroke { path: "M0.7 12.25L10.5 12.25", width: 1.5, color: ALIGN_SEL_COL },
];
const OPS_TEXT_ALIGN_LEFT_DEF: &[DrawOp] = &[
    DrawOp::Stroke { path: "M1 1.75H13", width: 1.3, color: ALIGN_DEF_COL },
    DrawOp::Stroke { path: "M1 5.25H10", width: 1.3, color: ALIGN_DEF_COL },
    DrawOp::Stroke { path: "M1 8.75H13", width: 1.3, color: ALIGN_DEF_COL },
    DrawOp::Stroke { path: "M1 12.25H10", width: 1.3, color: ALIGN_DEF_COL },
];

const OPS_TEXT_ALIGN_HCENTER_SEL: &[DrawOp] = &[
    DrawOp::Stroke { path: "M0.7 1.75L13.3 1.75", width: 1.5, color: ALIGN_SEL_COL },
    DrawOp::Stroke { path: "M2.1 5.25L11.9 5.25", width: 1.5, color: ALIGN_SEL_COL },
    DrawOp::Stroke { path: "M0.7 8.75L13.3 8.75", width: 1.5, color: ALIGN_SEL_COL },
    DrawOp::Stroke { path: "M2.1 12.25L11.9 12.25", width: 1.5, color: ALIGN_SEL_COL },
];
const OPS_TEXT_ALIGN_HCENTER_DEF: &[DrawOp] = &[
    DrawOp::Stroke { path: "M1 1.75H13", width: 1.3, color: ALIGN_DEF_COL },
    DrawOp::Stroke { path: "M2.5 5.25H11.5", width: 1.3, color: ALIGN_DEF_COL },
    DrawOp::Stroke { path: "M1 8.75H13", width: 1.3, color: ALIGN_DEF_COL },
    DrawOp::Stroke { path: "M2.5 12.25H11.5", width: 1.3, color: ALIGN_DEF_COL },
];

const OPS_TEXT_ALIGN_RIGHT_SEL: &[DrawOp] = &[
    DrawOp::Stroke { path: "M0.7 1.75L13.3 1.75", width: 1.5, color: ALIGN_SEL_COL },
    DrawOp::Stroke { path: "M3.5 5.25L13.3 5.25", width: 1.5, color: ALIGN_SEL_COL },
    DrawOp::Stroke { path: "M0.7 8.75L13.3 8.75", width: 1.5, color: ALIGN_SEL_COL },
    DrawOp::Stroke { path: "M3.5 12.25L13.3 12.25", width: 1.5, color: ALIGN_SEL_COL },
];
const OPS_TEXT_ALIGN_RIGHT_DEF: &[DrawOp] = &[
    DrawOp::Stroke { path: "M1 1.75H13", width: 1.3, color: ALIGN_DEF_COL },
    DrawOp::Stroke { path: "M4 5.25H13", width: 1.3, color: ALIGN_DEF_COL },
    DrawOp::Stroke { path: "M1 8.75H13", width: 1.3, color: ALIGN_DEF_COL },
    DrawOp::Stroke { path: "M4 12.25H13", width: 1.3, color: ALIGN_DEF_COL },
];

const OPS_TEXT_ALIGN_VTOP_SEL: &[DrawOp] = &[
    DrawOp::Stroke { path: "M12.25 13.3L12.25 0.7", width: 1.5, color: ALIGN_SEL_COL },
    DrawOp::Stroke { path: "M8.75 10.5L8.75 0.7", width: 1.5, color: ALIGN_SEL_COL },
    DrawOp::Stroke { path: "M5.25 13.3L5.25 0.7", width: 1.5, color: ALIGN_SEL_COL },
    DrawOp::Stroke { path: "M1.75 10.5L1.75 0.7", width: 1.5, color: ALIGN_SEL_COL },
];
const OPS_TEXT_ALIGN_VTOP_DEF: &[DrawOp] = &[
    DrawOp::Stroke { path: "M12.25 13L12.25 1", width: 1.3, color: ALIGN_DEF_COL },
    DrawOp::Stroke { path: "M8.75 10L8.75 1", width: 1.3, color: ALIGN_DEF_COL },
    DrawOp::Stroke { path: "M5.25 13L5.25 1", width: 1.3, color: ALIGN_DEF_COL },
    DrawOp::Stroke { path: "M1.75 10L1.75 1", width: 1.3, color: ALIGN_DEF_COL },
];

const OPS_TEXT_ALIGN_VCENTER_SEL: &[DrawOp] = &[
    DrawOp::Stroke { path: "M12.25 13.3L12.25 0.7", width: 1.5, color: ALIGN_SEL_COL },
    DrawOp::Stroke { path: "M8.75 11.9L8.75 2.1", width: 1.5, color: ALIGN_SEL_COL },
    DrawOp::Stroke { path: "M5.25 13.3L5.25 0.7", width: 1.5, color: ALIGN_SEL_COL },
    DrawOp::Stroke { path: "M1.75 11.9L1.75 2.1", width: 1.5, color: ALIGN_SEL_COL },
];
const OPS_TEXT_ALIGN_VCENTER_DEF: &[DrawOp] = &[
    DrawOp::Stroke { path: "M12.25 1L12.25 13", width: 1.3, color: ALIGN_DEF_COL },
    DrawOp::Stroke { path: "M8.75 2.5L8.75 11.5", width: 1.3, color: ALIGN_DEF_COL },
    DrawOp::Stroke { path: "M5.25 1L5.25 13", width: 1.3, color: ALIGN_DEF_COL },
    DrawOp::Stroke { path: "M1.75 2.5L1.75 11.5", width: 1.3, color: ALIGN_DEF_COL },
];

const OPS_TEXT_ALIGN_VBOTTOM_SEL: &[DrawOp] = &[
    DrawOp::Stroke { path: "M12.25 13.3L12.25 0.7", width: 1.5, color: ALIGN_SEL_COL },
    DrawOp::Stroke { path: "M8.75 13.3L8.75 3.5", width: 1.5, color: ALIGN_SEL_COL },
    DrawOp::Stroke { path: "M5.25 13.3L5.25 0.7", width: 1.5, color: ALIGN_SEL_COL },
    DrawOp::Stroke { path: "M1.75 13.3L1.75 3.5", width: 1.5, color: ALIGN_SEL_COL },
];
const OPS_TEXT_ALIGN_VBOTTOM_DEF: &[DrawOp] = &[
    DrawOp::Stroke { path: "M12.25 1L12.25 13", width: 1.3, color: ALIGN_DEF_COL },
    DrawOp::Stroke { path: "M8.75 4L8.75 13", width: 1.3, color: ALIGN_DEF_COL },
    DrawOp::Stroke { path: "M5.25 1L5.25 13", width: 1.3, color: ALIGN_DEF_COL },
    DrawOp::Stroke { path: "M1.75 4L1.75 13", width: 1.3, color: ALIGN_DEF_COL },
];

// CapCut 10.0 REA SVGs (`FunctionPanel/resources/Text/Align/`):
// `text_background_square.svg` & `text_background_wrap.svg` (`40×40`).
const TEXT_BG_PLATE_FILL: Color32 = rgba(0xFA, 0xFA, 0xFA, 0x1F);
const TEXT_BG_GLYPH_FILL: Color32 = Color32::from_rgb(0xFA, 0xFA, 0xFA);
const TEXT_BG_ABC_AB_PATH: &str = "M11.003 10.146L8 18H9.375L10.09 16.031H13.379L14.094 18H15.469L12.466 10.146H11.003ZM10.475 14.975L11.718 11.532H11.762L12.994 14.975H10.475ZM16.2358 10.146V18H19.8438C20.6798 18 21.3398 17.846 21.8018 17.538C22.3408 17.164 22.6158 16.581 22.6158 15.789C22.6158 15.261 22.4838 14.832 22.2308 14.524C21.9668 14.205 21.5818 13.996 21.0648 13.897C21.4608 13.743 21.7578 13.534 21.9668 13.248C22.1758 12.94 22.2858 12.566 22.2858 12.126C22.2858 11.532 22.0768 11.059 21.6698 10.707C21.2298 10.333 20.6138 10.146 19.8328 10.146H16.2358ZM17.5228 11.202H19.5138C20.0418 11.202 20.4158 11.29 20.6578 11.466C20.8778 11.631 20.9988 11.906 20.9988 12.28C20.9988 12.687 20.8778 12.984 20.6578 13.171C20.4268 13.347 20.0418 13.446 19.4918 13.446H17.5228V11.202ZM17.5228 14.502H19.6898C20.2618 14.502 20.6798 14.601 20.9438 14.799C21.1968 14.997 21.3288 15.316 21.3288 15.767C21.3288 16.207 21.1528 16.515 20.8008 16.713C20.5258 16.867 20.1408 16.944 19.6568 16.944H17.5228V14.502ZM27.2405 9.992C25.9865 9.992 25.0295 10.399 24.3695 11.235C23.7865 11.961 23.5005 12.918 23.5005 14.084C23.5005 15.272 23.7755 16.218 24.3365 16.922C24.9745 17.736 25.9535 18.154 27.2625 18.154C28.1095 18.154 28.8355 17.912 29.4405 17.428C30.0895 16.911 30.4965 16.196 30.6725 15.272H29.4185C29.2645 15.866 29.0005 16.317 28.6265 16.614C28.2745 16.878 27.8125 17.021 27.2515 17.021C26.3935 17.021 25.7555 16.746 25.3485 16.218C24.9745 15.723 24.7875 15.008 24.7875 14.084C24.7875 13.182 24.9745 12.478 25.3595 11.972C25.7775 11.4 26.3935 11.125 27.2185 11.125C27.7685 11.125 28.2195 11.235 28.5715 11.477C28.9345 11.719 29.1765 12.093 29.3085 12.61H30.5625C30.4415 11.818 30.1005 11.18 29.5285 10.718C28.9345 10.234 28.1645 9.992 27.2405 9.992ZM11.003 22.146L8 30H9.375L10.09 28.031H13.379L14.094 30H15.469L12.466 22.146H11.003ZM10.475 26.975L11.718 23.532H11.762L12.994 26.975H10.475ZM16.2358 22.146V30H19.8438C20.6798 30 21.3398 29.846 21.8018 29.538C22.3408 29.164 22.6158 28.581 22.6158 27.789C22.6158 27.261 22.4838 26.832 22.2308 26.524C21.9668 26.205 21.5818 25.996 21.0648 25.897C21.4608 25.743 21.7578 25.534 21.9668 25.248C22.1758 24.94 22.2858 24.566 22.2858 24.126C22.2858 23.532 22.0768 23.059 21.6698 22.707C21.2298 22.333 20.6138 22.146 19.8328 22.146H16.2358ZM17.5228 23.202H19.5138C20.0418 23.202 20.4158 23.29 20.6578 23.466C20.8778 23.631 20.9988 23.906 20.9988 24.28C20.9988 24.687 20.8778 24.984 20.6578 25.171C20.4268 25.347 20.0418 25.446 19.4918 25.446H17.5228V23.202ZM17.5228 26.502H19.6898C20.2618 26.502 20.6798 26.601 20.9438 26.799C21.1968 26.997 21.3288 27.316 21.3288 27.767C21.3288 28.207 21.1528 28.515 20.8008 28.713C20.5258 28.867 20.1408 28.944 19.6568 28.944H17.5228V26.502Z";

const OPS_TEXT_BG_SQUARE: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M4 10C4 7.79086 5.79086 6 8 6H32C34.2091 6 36 7.79086 36 10V30C36 32.2091 34.2091 34 32 34H8C5.79086 34 4 32.2091 4 30V10Z",
        color: TEXT_BG_PLATE_FILL,
    },
    DrawOp::FillEvenOdd {
        path: TEXT_BG_ABC_AB_PATH,
        color: TEXT_BG_GLYPH_FILL,
    },
];

const OPS_TEXT_BG_WRAP: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M4 10C4 7.79086 5.79086 6 8 6H32.0007C34.21 6 36.0009 7.79102 36.0007 10.0003L36.0003 17.0003C36.0001 19.2093 34.2093 21 32.0003 21H31C28.7909 21 27 22.7909 27 25V30C27 32.2091 25.2091 34 23 34H8C5.79086 34 4 32.2091 4 30V10Z",
        color: TEXT_BG_PLATE_FILL,
    },
    DrawOp::FillEvenOdd {
        path: TEXT_BG_ABC_AB_PATH,
        color: TEXT_BG_GLYPH_FILL,
    },
];

// CapCut 10.0 REA SVG (`FunctionPanel/resources/Text/Align/text_curve.svg`, `62×62`):
// arched white `A B C D E` vector glyphs for `Text > Basic > Curve` `CurveStyleCellItem`.
const OPS_TEXT_CURVE_ICON: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: "M6.17613 31.7466L7.42043 30.7471L15.0435 35.6033L13.874 36.5426L11.9951 35.2993L9.1978 37.5462L9.86048 39.7665L8.69103 40.7058L6.17613 31.7466ZM8.8437 36.3545L10.9861 34.6336L7.71619 32.4471L7.67877 32.4771L8.8437 36.3545Z",
        color: Color32::WHITE,
    },
    DrawOp::FillNonZero {
        path: "M15.6538 25.4668L19.3594 24.1759C20.164 23.8956 20.8604 23.8689 21.4375 24.0998C21.9732 24.3197 22.345 24.7364 22.5415 25.3538C22.6871 25.8112 22.6975 26.2395 22.5841 26.6347C22.4634 27.007 22.2266 27.3308 21.8696 27.633C22.4349 27.5504 22.9007 27.6295 23.2782 27.8664C23.6408 28.0957 23.9187 28.4943 24.0934 29.0432C24.3554 29.8665 24.265 30.5713 23.8334 31.1535C23.4594 31.6395 22.8304 32.0364 21.9692 32.3364L18.2523 33.6313L15.6538 25.4668ZM17.329 26.1027L18.0715 28.4354L20.0999 27.7287C20.6665 27.5314 21.0304 27.2903 21.2101 27.0244C21.3749 26.7511 21.4013 26.3989 21.2666 25.9758C21.1429 25.587 20.9272 25.3446 20.646 25.252C20.3385 25.1559 19.9241 25.1986 19.3801 25.3881L17.329 26.1027ZM18.4208 29.5331L19.2287 32.0717L21.4272 31.3058C21.9258 31.1321 22.2969 30.9139 22.5293 30.6551C22.8264 30.323 22.9058 29.9396 22.7602 29.4822C22.611 29.0134 22.3695 28.7292 22.0433 28.6141C21.7059 28.503 21.2425 28.5501 20.6532 28.7554L18.4208 29.5331Z",
        color: Color32::WHITE,
    },
    DrawOp::FillNonZero {
        path: "M31.7851 21.6085C32.793 21.621 33.6299 21.8955 34.2718 22.4315C34.8901 22.9433 35.2541 23.6438 35.3763 24.5094L34.0084 24.4924C33.8708 23.9266 33.6115 23.5154 33.2185 23.2465C32.8375 22.9777 32.3469 22.8516 31.747 22.8441C30.8471 22.8329 30.1717 23.1245 29.7086 23.7428C29.2824 24.2895 29.0697 25.0549 29.0585 26.0389C29.047 27.0468 29.2421 27.8293 29.6439 28.3743C30.0813 28.9558 30.7739 29.2645 31.7098 29.2761C32.3218 29.2838 32.8275 29.134 33.2147 28.8508C33.6264 28.5319 33.92 28.0436 34.0953 27.3977L35.4632 27.4147C35.2598 28.4203 34.8069 29.1947 34.0926 29.7498C33.4266 30.2696 32.6317 30.5237 31.7077 30.5122C30.2798 30.4944 29.2171 30.0251 28.5313 29.1285C27.9281 28.353 27.6398 27.3173 27.6546 26.0214C27.6691 24.7495 27.9929 23.7094 28.6379 22.9254C29.3682 22.0224 30.4172 21.5914 31.7851 21.6085Z",
        color: Color32::WHITE,
    },
    DrawOp::FillNonZero {
        path: "M40.7827 23.4823L43.7141 24.5853C45.0169 25.0755 45.8692 25.8063 46.2934 26.7862C46.6995 27.708 46.6858 28.8178 46.2411 30.1115C45.8003 31.3939 45.1352 32.2586 44.2571 32.71C43.3336 33.1827 42.2316 33.1782 40.9288 32.688L37.9974 31.585L40.7827 23.4823ZM41.7067 25.1116L39.7016 30.9446L41.0718 31.4602C42.0714 31.8363 42.8833 31.8727 43.5037 31.5806C44.1168 31.2731 44.595 30.6199 44.9383 29.6213C45.2894 28.6 45.3222 27.7665 45.029 27.1435C44.7285 26.5049 44.0765 26.0033 43.0769 25.6272L41.7067 25.1116Z",
        color: Color32::WHITE,
    },
    DrawOp::FillNonZero {
        path: "M52.9753 30.4809L57.7466 34.4087L57.0253 35.3677L53.338 32.3322L51.9099 34.2311L55.3749 37.0836L54.6536 38.0426L51.1886 35.1902L49.6307 37.2617L53.4755 40.4269L52.7542 41.3859L47.8255 37.3284L52.9753 30.4809Z",
        color: Color32::WHITE,
    },
];

// CapCut 10.0 REA SVG (`MaterialPanel/resource/Base/filterBtn_expand.svg`, `14×10` funnel + 3 bars):
// exact `CommercialFilterButton` (`All [funnel]`) glyph in `Text > Bubble` & `Text > Effects` (`74d0de68.png`).
const FILTER_FUNNEL_COL: Color32 = Color32::from_rgb(0xD4, 0xD4, 0xD4);
const OPS_FILTER_FUNNEL_ICON: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M8.3346 0.348C8.3834 0.282 8.3363 0.18848 8.2542 0.18848H0.19851C0.11638 0.18848 0.06927 0.282 0.11816 0.348L3.17234 4.4714C3.23613 4.5575 3.27056 4.6619 3.27056 4.769V8.5609C3.27056 8.9704 3.52021 9.3385 3.90067 9.4899L4.90818 9.8911C5.0395 9.9433 5.1822 9.8466 5.1822 9.7052V4.769C5.1822 4.6619 5.2166 4.5575 5.2804 4.4714L8.3346 0.348Z",
        color: FILTER_FUNNEL_COL,
    },
    DrawOp::Stroke {
        path: "M13.4526 3.2207H8.4526",
        width: 1.25,
        color: FILTER_FUNNEL_COL,
    },
    DrawOp::Stroke {
        path: "M11.9526 5.9994L8.4526 5.9805",
        width: 1.25,
        color: FILTER_FUNNEL_COL,
    },
    DrawOp::Stroke {
        path: "M10.9526 8.7402L8.4526 8.7402",
        width: 1.25,
        color: FILTER_FUNNEL_COL,
    },
];

// CapCut 10.0 REA SVGs (`GeneralBizUI/resources/keyframe/`):
// `new_color_table_left_active.svg` / `left_noactive.svg`, `right_active.svg` / `right_noactive.svg` (`6×16`),
// `addpoint_unhovered.svg`, `addpoint_hovered.svg`, `added_unhovered.svg`, `added_hovered.svg` (`12×17`).
const KF_WHITE_75: Color32 = rgba(0xFF, 0xFF, 0xFF, 0xBF);
const KF_WHITE_INACTIVE: Color32 = rgba(0xFF, 0xFF, 0xFF, 0x3A);
const KF_DIAMOND_SOLID_PATH: &str = "M4.58582 2.83569C5.36699 2.05477 6.63351 2.05477 7.41469 2.83569L11.4146 6.83438C12.1958 7.61531 12.1958 8.88144 11.4146 9.66236L7.41469 13.6611C6.63351 14.442 5.36699 14.442 4.58582 13.661L0.585878 9.66236C-0.195293 8.88144 -0.195293 7.61531 0.585878 6.83438L4.58582 2.83569Z";

const OPS_KF_LEFT_ACTIVE: &[DrawOp] = &[DrawOp::Stroke {
    path: "M5.03284 12L1.43833 8.40549C1.22473 8.19189 1.22473 7.80811 1.43833 7.59451L5.03284 4",
    width: 1.2,
    color: KF_WHITE_75,
}];
const OPS_KF_LEFT_INACTIVE: &[DrawOp] = &[DrawOp::Stroke {
    path: "M5.03284 12L1.43833 8.40549C1.22473 8.19189 1.22473 7.80811 1.43833 7.59451L5.03284 4",
    width: 1.2,
    color: KF_WHITE_INACTIVE,
}];
const OPS_KF_RIGHT_ACTIVE: &[DrawOp] = &[DrawOp::Stroke {
    path: "M0.967163 12L4.56167 8.40549C4.77527 8.19189 4.77527 7.80811 4.56167 7.59451L0.967163 4",
    width: 1.2,
    color: KF_WHITE_75,
}];
const OPS_KF_RIGHT_INACTIVE: &[DrawOp] = &[DrawOp::Stroke {
    path: "M0.967163 12L4.56167 8.40549C4.77527 8.19189 4.77527 7.80811 4.56167 7.59451L0.967163 4",
    width: 1.2,
    color: KF_WHITE_INACTIVE,
}];

const OPS_KF_ADD_UNHOVERED: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M10.563 7.68425L6.56404 3.68427C6.25175 3.37189 5.74555 3.37189 5.43326 3.68427L1.43434 7.68425C1.12187 7.9968 1.12187 8.50368 1.43434 8.81623L5.43326 12.8162C5.74555 13.1286 6.25175 13.1286 6.56404 12.8162L10.563 8.81623C10.8754 8.50368 10.8754 7.9968 10.563 7.68425ZM7.41268 2.83586C6.63173 2.05471 5.36557 2.05471 4.58462 2.83586L0.585709 6.83584C-0.195236 7.61699 -0.195236 8.88349 0.585709 9.66464L4.58462 13.6646C5.36557 14.4458 6.63173 14.4458 7.41268 13.6646L11.4116 9.66464C12.1925 8.88349 12.1925 7.61699 11.4116 6.83584L7.41268 2.83586Z",
    color: KF_WHITE_75,
}];

const OPS_KF_ADD_HOVERED: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: KF_DIAMOND_SOLID_PATH,
        color: Color32::from_rgb(0x4F, 0x4F, 0x4F),
    },
    DrawOp::FillEvenOdd {
        path: "M5.5 10.75C5.5 11.0261 5.72386 11.25 6 11.25C6.27614 11.25 6.5 11.0261 6.5 10.75V8.75H8.5C8.77614 8.75 9 8.52614 9 8.25C9 7.97386 8.77614 7.75 8.5 7.75H6.5V5.75C6.5 5.47386 6.27614 5.25 6 5.25C5.72386 5.25 5.5 5.47386 5.5 5.75V7.75H3.5C3.22386 7.75 3 7.97386 3 8.25C3 8.52614 3.22386 8.75 3.5 8.75H5.5V10.75Z",
        color: KF_WHITE_75,
    },
];

const OPS_KF_ADDED_UNHOVERED: &[DrawOp] = &[DrawOp::FillNonZero {
    path: KF_DIAMOND_SOLID_PATH,
    color: Color32::from_rgb(0x00, 0xC1, 0xCD),
}];

const OPS_KF_ADDED_HOVERED: &[DrawOp] = &[
    DrawOp::FillNonZero {
        path: KF_DIAMOND_SOLID_PATH,
        color: Color32::from_rgb(0x00, 0xC1, 0xCD),
    },
    DrawOp::Stroke {
        path: "M3.5 8.25H8.5",
        width: 1.1,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

/// CapCut 10.0 / Windows OLE `DROPEFFECT_NONE` red forbidden `⊘` drag cursor (`16×16`,
/// `14×14` red `#C81E1E` ring & 45° diagonal slash over solid white circular interior).
const OPS_CURSOR_DRAG_FORBIDDEN: &[DrawOp] = &[
    DrawOp::Ellipse {
        cx: 8.0,
        cy: 8.0,
        rx: 6.5,
        ry: 6.5,
        color: Color32::WHITE,
    },
    DrawOp::Stroke {
        path: "M8 2C11.3137 2 14 4.68629 14 8C14 11.3137 11.3137 14 8 14C4.68629 14 2 11.3137 2 8C2 4.68629 4.68629 2 8 2Z",
        width: 2.0,
        color: rgba(0xC8, 0x1E, 0x1E, 0xFF),
    },
    DrawOp::Stroke {
        path: "M3.8 3.8L12.2 12.2",
        width: 2.1,
        color: rgba(0xC8, 0x1E, 0x1E, 0xFF),
    },
];

/// CapCut 10.0 `FunctionPanel/resources/Text/Template/ic_no_n.svg` (`25×25` viewBox, rendered at `24×24`,
/// `#AEAEB2` `1.5px` stroke circle + 45° diagonal slash).
const OPS_PRESET_STYLE_NONE: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M12.41 1.25C15.493 1.25 18.283 2.5 20.302 4.519C22.322 6.539 23.572 9.329 23.572 12.411C23.572 15.493 22.322 18.283 20.302 20.302C18.282 22.322 15.492 23.572 12.411 23.572C9.329 23.572 6.539 22.322 4.519 20.302C2.499 18.282 1.25 15.492 1.25 12.411C1.25 9.329 2.5 6.539 4.519 4.519C6.539 2.499 9.329 1.25 12.41 1.25Z",
        width: 1.5,
        color: rgba(0xAE, 0xAE, 0xB2, 0xFF),
    },
    DrawOp::Stroke {
        path: "M4.12 4.12L20.234 20.234",
        width: 1.5,
        color: rgba(0xAE, 0xAE, 0xB2, 0xFF),
    },
];

/// CapCut 10.0 `FunctionPanel/resources/Text/Align/defaultStyleUnfold.svg` (`12×12` solid rounded
/// downward triangle `▾`; white base tinted `#808080` / hover `#B8B8B8` at draw time).
const OPS_PRESET_STYLE_UNFOLD: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M6.30277 9.69813L10.1967 5.8042C10.5117 5.48922 10.2886 4.95065 9.84315 4.95064L2.05529 4.95064C1.60984 4.95064 1.38675 5.48921 1.70174 5.8042L5.59566 9.69813C5.79093 9.89339 6.10751 9.89339 6.30277 9.69813Z",
    color: Color32::WHITE,
}];

/// CapCut 10.0 `FunctionPanel/resources/Text/Align/defaultStyleFold.svg` (`12×12` solid rounded
/// upward triangle `▴`; white base tinted `#808080` / hover `#B8B8B8` at draw time).
const OPS_PRESET_STYLE_FOLD: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M5.59566 2.35266L1.70174 6.24658C1.38675 6.56157 1.60984 7.10014 2.05529 7.10014L9.84314 7.10014C10.2886 7.10014 10.5117 6.56157 10.1967 6.24658L6.30277 2.35266C6.10751 2.15739 5.79093 2.15739 5.59566 2.35266Z",
    color: Color32::WHITE,
}];

// ============================================================================
// CapCut 10.1.0.4336 Transcript-based editing (`TextEditor/resources/*`) SVGs
// ============================================================================

const OPS_TR_CLOSE: &[DrawOp] = &[DrawOp::FillNonZero {
    path: "M8.70801 8L13 12.292L12.292 13L8 8.70801L3.70801 13L3 12.292L7.29199 8L3 3.70801L3.70801 3L8 7.29199L12.292 3L13 3.70801L8.70801 8Z",
    color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
}];

const OPS_TR_SEARCH: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M13 8.5C13 10.9853 10.9853 13 8.5 13C6.01472 13 4 10.9853 4 8.5C4 6.01472 6.01472 4 8.5 4C10.9853 4 13 6.01472 13 8.5Z",
        width: 1.35,
        color: Color32::from_rgb(0x8A, 0x8A, 0x8E),
    },
    DrawOp::Stroke {
        path: "M12 12L13.9799 13.9799",
        width: 1.35,
        color: Color32::from_rgb(0x8A, 0x8A, 0x8E),
    },
];

const OPS_TR_SEARCH_CLOSE: &[DrawOp] = &[
    DrawOp::Ellipse {
        cx: 9.0,
        cy: 9.5,
        rx: 9.0,
        ry: 9.0,
        color: rgba(0xFA, 0xFA, 0xFA, 0x16),
    },
    DrawOp::Stroke {
        path: "M5.68359 6.18359L12.3165 12.8165",
        width: 1.4,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
    DrawOp::Stroke {
        path: "M12.3165 6.18359L5.68359 12.8165",
        width: 1.4,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

const OPS_TR_PREV: &[DrawOp] = &[DrawOp::Stroke {
    path: "M16.4818 14.2401L11.2964 9.05469L6.11094 14.2401",
    width: 1.45,
    color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
}];

const OPS_TR_NEXT: &[DrawOp] = &[DrawOp::Stroke {
    path: "M5.51816 8.75986L10.7036 13.9453L15.8891 8.75986",
    width: 1.45,
    color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
}];

const TR_BTN_BG_PATH: &str = "M4 0H20C22.2091 0 24 1.79086 24 4V20C24 22.2091 22.2091 24 20 24H4C1.79086 24 0 22.2091 0 20V4C0 1.79086 1.79086 0 4 0Z";
const TR_SHOW_CUTS_EYE_OUTER: &str = "M6.84681 11.1623C6.57916 11.5877 6.5013 11.8817 6.5013 12C6.5013 12.121 6.5788 12.4163 6.84274 12.8405C7.09313 13.243 7.47113 13.6958 7.96294 14.1203C8.94698 14.9697 10.3394 15.6667 12.0013 15.6667C13.6632 15.6667 15.0556 14.9697 16.0397 14.1203C16.5315 13.6958 16.9095 13.243 17.1599 12.8405C17.4238 12.4163 17.5013 12.121 17.5013 12C17.5013 11.8817 17.4234 11.5877 17.1558 11.1623C16.9023 10.7594 16.5202 10.3059 16.0252 9.88071C15.0341 9.02936 13.6411 8.33333 12.0013 8.33333C10.3615 8.33333 8.96849 9.02936 7.97736 9.88071C7.48238 10.3059 7.10033 10.7594 6.84681 11.1623ZM7.10857 8.86929C8.28411 7.85953 9.97444 7 12.0013 7C14.0282 7 15.7185 7.85953 16.894 8.86929C17.4824 9.37466 17.9545 9.92808 18.2843 10.4523C18.6 10.9539 18.8346 11.5072 18.8346 12C18.8346 12.4901 18.6048 13.042 18.292 13.5449C17.9655 14.0695 17.4972 14.6236 16.9109 15.1297C15.7387 16.1414 14.0478 17 12.0013 17C9.95484 17 8.26395 16.1414 7.09175 15.1297C6.50543 14.6236 6.03707 14.0695 5.71065 13.5449C5.39776 13.042 5.16797 12.4901 5.16797 12C5.16797 11.5072 5.40262 10.9539 5.71829 10.4523C6.04811 9.92808 6.52023 9.37466 7.10857 8.86929Z";
const TR_SHOW_CUTS_EYE_INNER: &str = "M12.0013 13.6667C12.9218 13.6667 13.668 12.9205 13.668 12C13.668 11.0795 12.9218 10.3333 12.0013 10.3333C11.0808 10.3333 10.3346 11.0795 10.3346 12C10.3346 12.9205 11.0808 13.6667 12.0013 13.6667ZM12.0013 14.6667C13.4741 14.6667 14.668 13.4728 14.668 12C14.668 10.5272 13.4741 9.33333 12.0013 9.33333C10.5285 9.33333 9.33464 10.5272 9.33464 12C9.33464 13.4728 10.5285 14.6667 12.0013 14.6667Z";

const OPS_TR_SHOW_CUTS: &[DrawOp] = &[
    DrawOp::FillNonZero { path: TR_BTN_BG_PATH, color: rgba(0xFA, 0xFA, 0xFA, 0x14) },
    DrawOp::FillEvenOdd { path: TR_SHOW_CUTS_EYE_OUTER, color: Color32::from_rgb(0xD4, 0xD4, 0xD4) },
    DrawOp::FillEvenOdd { path: TR_SHOW_CUTS_EYE_INNER, color: Color32::from_rgb(0xD4, 0xD4, 0xD4) },
];

const OPS_TR_SHOW_CUTS_ACTIVE: &[DrawOp] = &[
    DrawOp::FillNonZero { path: TR_BTN_BG_PATH, color: rgba(0xFA, 0xFA, 0xFA, 0x14) },
    DrawOp::FillEvenOdd { path: TR_SHOW_CUTS_EYE_OUTER, color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
    DrawOp::FillEvenOdd { path: TR_SHOW_CUTS_EYE_INNER, color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

const TR_EDIT_PATH: &str = "M16.4792 8.94011L15.0634 7.5251L14.1192 8.46843L15.5351 9.88344L16.4792 8.94011ZM7.33466 15.2471L13.176 9.4108L14.5919 10.8258L8.7505 16.6621L7.33417 16.6624L7.33466 15.2471ZM16.0066 6.58271C15.4857 6.06216 14.6412 6.0621 14.1203 6.58258L6.19629 14.4996C6.07126 14.6246 6.00099 14.794 6.00093 14.9707L6 17.6621C5.99994 17.8462 6.14929 17.9954 6.33352 17.9954L9.02691 17.9949C9.20372 17.9948 9.37328 17.9246 9.49832 17.7997L17.4223 9.88264C17.9432 9.36217 17.9433 8.51826 17.4225 7.99772L16.0066 6.58271ZM18.6676 17.5C18.6676 17.7761 18.4437 18 18.1676 18L11.0768 18L12.4111 16.6666H18.1676C18.4437 16.6666 18.6676 16.8905 18.6676 17.1666V17.5Z";

const OPS_TR_EDIT: &[DrawOp] = &[
    DrawOp::FillNonZero { path: TR_BTN_BG_PATH, color: rgba(0xFA, 0xFA, 0xFA, 0x14) },
    DrawOp::FillEvenOdd { path: TR_EDIT_PATH, color: Color32::from_rgb(0xD4, 0xD4, 0xD4) },
];

const OPS_TR_EDIT_ACTIVE: &[DrawOp] = &[
    DrawOp::FillNonZero { path: TR_BTN_BG_PATH, color: rgba(0xFA, 0xFA, 0xFA, 0x14) },
    DrawOp::FillEvenOdd { path: TR_EDIT_PATH, color: Color32::from_rgb(0x00, 0xC1, 0xCD) },
];

const TR_REMOVE_FILLERS_PATH: &str = "M1.33334 3.00002C1.33334 2.81593 1.48258 2.66669 1.66668 2.66669H13.6667C13.8508 2.66669 14 2.81593 14 3.00002V3.66568C14 3.84978 13.8508 3.99902 13.6667 3.99902L1.66668 3.99902C1.48258 3.99902 1.33334 3.84978 1.33334 3.66568V3.00002ZM8.63871 6.69494C8.44649 6.88967 8.44649 7.20274 8.63871 7.39746L10.2507 9.0304L9.27174 10.0221C9.18331 10.0076 9.09254 10 9.00001 10C8.07954 10 7.33334 10.7462 7.33334 11.6667C7.33334 12.5872 8.07954 13.3334 9.00001 13.3334C9.92048 13.3334 10.6667 12.5872 10.6667 11.6667C10.6667 11.2402 10.5065 10.8511 10.243 10.5564L11 9.7895L11.757 10.5564C11.4935 10.8511 11.3333 11.2402 11.3333 11.6667C11.3333 12.5872 12.0795 13.3334 13 13.3334C13.9205 13.3334 14.6667 12.5872 14.6667 11.6667C14.6667 10.7462 13.9205 10 13 10C12.9075 10 12.8167 10.0076 12.7283 10.0221L11.7494 9.0304L13.3613 7.39746C13.5535 7.20274 13.5535 6.88967 13.3613 6.69494L13.3145 6.64756C13.1188 6.44924 12.7986 6.44924 12.6029 6.64756L11 8.27129L9.39715 6.64756C9.20138 6.44924 8.88126 6.44924 8.68549 6.64756L8.63871 6.69494ZM9.60001 11.6667C9.60001 11.9981 9.33138 12.2667 9.00001 12.2667C8.66864 12.2667 8.40001 11.9981 8.40001 11.6667C8.40001 11.3353 8.66864 11.0667 9.00001 11.0667C9.33138 11.0667 9.60001 11.3353 9.60001 11.6667ZM13 12.2667C13.3314 12.2667 13.6 11.9981 13.6 11.6667C13.6 11.3353 13.3314 11.0667 13 11.0667C12.6686 11.0667 12.4 11.3353 12.4 11.6667C12.4 11.9981 12.6686 12.2667 13 12.2667ZM1.69223 7.33335C1.49402 7.33335 1.33334 7.49403 1.33334 7.69224V8.3078C1.33334 8.50601 1.49402 8.66669 1.69223 8.66669L6.00001 8.66669V7.33335H1.69223ZM1.33334 12.3589C1.33334 12.1607 1.49402 12 1.69223 12H6.00001V13.3323H1.69223C1.49402 13.3323 1.33334 13.1717 1.33334 12.9735V12.3589Z";

const OPS_TR_REMOVE_FILLERS: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: TR_REMOVE_FILLERS_PATH,
    color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
}];

const OPS_TR_REMOVE_FILLERS_ACTIVE: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: TR_REMOVE_FILLERS_PATH,
    color: Color32::from_rgb(0x00, 0xC1, 0xCD),
}];

const OPS_TR_AUTO_CAPTIONS: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M13.3333 3.66671H2.66659V12.3334H13.3333V3.66671ZM2.66659 2.33337C1.93021 2.33337 1.33325 2.93033 1.33325 3.66671V12.3334C1.33325 13.0698 1.93021 13.6667 2.66659 13.6667H13.3333C14.0696 13.6667 14.6666 13.0698 14.6666 12.3334V3.66671C14.6666 2.93033 14.0696 2.33337 13.3333 2.33337H2.66659ZM5.17544 5.75426C5.68182 5.47091 6.28046 5.37497 6.83351 5.34538C7.10926 5.33062 7.33325 5.55723 7.33325 5.83337V6.16671C7.33325 6.44285 7.10899 6.66329 6.83346 6.68158C6.41125 6.70961 6.07244 6.78021 5.82652 6.91782C5.67533 7.00241 5.56366 7.11053 5.48396 7.25949C5.4014 7.41378 5.33325 7.64972 5.33325 8.01577C5.33325 8.37159 5.40585 8.59856 5.49198 8.7469C5.57664 8.89269 5.69766 9.0029 5.86273 9.08969C6.11752 9.22365 6.45178 9.28989 6.83355 9.31727C7.10899 9.33703 7.33325 9.5572 7.33325 9.83335V10.1667C7.33325 10.4428 7.10923 10.6696 6.83354 10.6538C6.32166 10.6244 5.74357 10.5334 5.24223 10.2698C4.88978 10.0845 4.56785 9.81065 4.33894 9.41643C4.11151 9.02476 3.99992 8.55579 3.99992 8.01577C3.99992 7.486 4.09879 7.02206 4.30834 6.63044C4.52074 6.23348 4.82627 5.94964 5.17544 5.75426ZM11.3333 5.83337C11.3333 5.55723 11.1093 5.33062 10.8335 5.34538C10.2805 5.37497 9.68182 5.47091 9.17544 5.75426C8.82627 5.94964 8.52074 6.23348 8.30834 6.63044C8.09879 7.02206 7.99992 7.486 7.99992 8.01577C7.99992 8.55579 8.11151 9.02476 8.33894 9.41643C8.56785 9.81065 8.88978 10.0845 9.24223 10.2698C9.74357 10.5334 10.3217 10.6244 10.8335 10.6538C11.1092 10.6696 11.3333 10.4428 11.3333 10.1667V9.83334C11.3333 9.5572 11.109 9.33703 10.8336 9.31727C10.4518 9.28989 10.1175 9.22365 9.86273 9.08969C9.69766 9.0029 9.57664 8.89269 9.49198 8.7469C9.40585 8.59856 9.33325 8.37159 9.33325 8.01577C9.33325 7.64972 9.4014 7.41378 9.48396 7.25949C9.56366 7.11053 9.67533 7.00241 9.82652 6.91782C10.0724 6.78021 10.4113 6.70961 10.8335 6.68158C11.109 6.66329 11.3333 6.44285 11.3333 6.16671V5.83337Z",
    color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
}];

const OPS_TR_FOLD: &[DrawOp] = &[DrawOp::FillNonZero {
    path: "M10.7927 9.50019L8 6.70748L5.20729 9.50019L10.7927 9.50019Z",
    color: Color32::from_rgb(0x8C, 0x8C, 0x90),
}];

const OPS_TR_EXPAND: &[DrawOp] = &[DrawOp::FillNonZero {
    path: "M10.7927 6.49981L8 9.29252L5.20729 6.49981L10.7927 6.49981Z",
    color: Color32::from_rgb(0x8C, 0x8C, 0x90),
}];

const OPS_TR_WARNING: &[DrawOp] = &[DrawOp::FillEvenOdd {
    path: "M42 24C42 33.9411 33.9411 42 24 42C14.0589 42 6 33.9411 6 24C6 14.0589 14.0589 6 24 6C33.9411 6 42 14.0589 42 24ZM44 24C44 35.0457 35.0457 44 24 44C12.9543 44 4 35.0457 4 24C4 12.9543 12.9543 4 24 4C35.0457 4 44 12.9543 44 24ZM22.5 28V14H25.5V28H22.5ZM22.5 34V31H25.5V34H22.5Z",
    color: Color32::from_rgb(0x66, 0x66, 0x6B),
}];

const OPS_TR_WARNING_YELLOW: &[DrawOp] = &[
    DrawOp::Ellipse {
        cx: 6.0,
        cy: 6.0,
        rx: 6.0,
        ry: 6.0,
        color: Color32::from_rgb(0xFC, 0xCF, 0x15),
    },
    DrawOp::Stroke {
        path: "M5.9983 2.93823V6.73169",
        width: 1.1,
        color: Color32::from_rgb(0x29, 0x29, 0x2D),
    },
    DrawOp::Stroke {
        path: "M5.99928 7.65795L5.99928 8.78932",
        width: 1.1,
        color: Color32::from_rgb(0x29, 0x29, 0x2D),
    },
];

const OPS_TR_CANCEL_BANNER: &[DrawOp] = &[
    DrawOp::Ellipse {
        cx: 7.0,
        cy: 7.0,
        rx: 7.0,
        ry: 7.0,
        color: rgba(0xFA, 0xFA, 0xFA, 0x1F),
    },
    DrawOp::FillEvenOdd {
        path: "M7.7071 7.00115L9.99931 9.29215L9.29202 9.99907L6.99981 7.70807L4.7076 9.99907L4.00031 9.29215L6.29252 7.00115L4 4.70985L4.70729 4.00293L6.99981 6.29423L9.29232 4.00293L9.99962 4.70985L7.7071 7.00115Z",
        color: Color32::from_rgb(0xD4, 0xD4, 0xD4),
    },
];

const OPS_TR_LOADING_DONE: &[DrawOp] = &[
    DrawOp::Ellipse {
        cx: 7.0,
        cy: 7.0,
        rx: 7.0,
        ry: 7.0,
        color: Color32::from_rgb(0x00, 0xC1, 0xCD),
    },
    DrawOp::Stroke {
        path: "M3.5 6.99006L6.14717 9.5821L10.5 4.37488",
        width: 1.6,
        color: Color32::from_rgb(0xE8, 0xF8, 0xF9),
    },
];

const OPS_TR_TIP_DELETE: &[DrawOp] = &[
    DrawOp::Stroke {
        path: "M5.47949 5.00391H14.5784V15.7058H5.47949V5.00391Z",
        width: 1.42,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
    DrawOp::Stroke {
        path: "M10.0293 2.78125V5.00368",
        width: 1.42,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
    DrawOp::Stroke {
        path: "M3.20508 5.00391H16.8534",
        width: 1.42,
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

const OPS_TR_TIP_RESTORE: &[DrawOp] = &[DrawOp::Stroke {
    path: "M4 15H11.8638C14.1481 15 16 13.1481 16 10.8638C16 8.57938 14.1481 6.72753 11.8638 6.72753H4M4 6.72753L6.62737 4M4 6.72753L6.62737 9.45505",
    width: 1.42,
    color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
}];

const OPS_TR_TIP_UNMARK: &[DrawOp] = &[
    DrawOp::FillEvenOdd {
        path: "M6.72099 9.53354L4.32363 11.9308C4.07359 12.1809 3.93311 12.52 3.93311 12.8737V14.9308C3.93311 15.4831 4.38083 15.9308 4.93311 15.9308H6.9903C7.34392 15.9308 7.68306 15.7904 7.93311 15.5403L10.3305 13.143L9.38771 12.2002L6.9903 14.5975H5.26644V12.8737L7.6638 10.4763L6.72099 9.53354ZM10.3305 11.2573L14.3236 7.26424L12.5998 5.54036L8.60661 9.53354L7.6638 8.59074L11.657 4.59756C12.1777 4.07686 13.0219 4.07685 13.5426 4.59756L15.2664 6.32141C15.7871 6.84211 15.7871 7.68634 15.2664 8.20704L11.2733 12.2002L10.3305 11.2573Z",
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
    DrawOp::FillNonZero {
        path: "M3.56903 3.09763C3.6992 2.96746 3.91026 2.96745 4.04043 3.09763L16.7684 15.8255C16.8986 15.9557 16.8986 16.1667 16.7684 16.2969L16.297 16.7683C16.1668 16.8985 15.9558 16.8985 15.8256 16.7683L3.09764 4.04044C2.96745 3.91026 2.96745 3.69921 3.09764 3.56903L3.56903 3.09763Z",
        color: Color32::from_rgb(0xFA, 0xFA, 0xFA),
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_editor_icons_rasterize_non_empty() {
        let specs: &[(&str, f32, f32, usize, usize, &[DrawOp])] = &[
            ("menu_arrow_down", 12.0, 8.0, 12, 8, OPS_MENU_ARROW_DOWN),
            ("menu_arrow_up", 12.0, 8.0, 12, 8, OPS_MENU_ARROW_UP),
            ("menu_sub_arrow", 8.0, 12.0, 8, 12, OPS_MENU_SUB_ARROW),
            ("layout_btn", 20.0, 20.0, 22, 22, OPS_LAYOUT_BTN),
            ("layout_btn_active", 20.0, 20.0, 22, 22, OPS_LAYOUT_BTN_ACTIVE),
            ("layout_arrow_down", 14.0, 8.0, 12, 7, OPS_LAYOUT_ARROW_DOWN),
            ("layout_arrow_up", 14.0, 8.0, 12, 7, OPS_LAYOUT_ARROW_UP),
            ("menu_check_cyan", 28.0, 28.0, 28, 28, OPS_MENU_CHECK_CYAN),
            ("combobox_hook_cyan", 12.0, 12.0, 24, 24, OPS_COMBOBOX_HOOK_CYAN),
            ("shortcut_keyboard", 20.0, 20.0, 22, 22, OPS_SHORTCUT_KEYBOARD),
            ("shortcut_clear", 18.0, 18.0, 18, 18, OPS_SHORTCUT_CLEAR),
            ("shortcut_left_mouse", 24.0, 24.0, 24, 24, OPS_SHORTCUT_LEFT_MOUSE),
            ("shortcut_left", 28.0, 28.0, 28, 28, OPS_SHORTCUT_LEFT),
            ("shortcut_right", 28.0, 28.0, 28, 28, OPS_SHORTCUT_RIGHT),
            ("shortcut_up", 28.0, 28.0, 28, 28, OPS_SHORTCUT_UP),
            ("shortcut_down", 28.0, 28.0, 28, 28, OPS_SHORTCUT_DOWN),
            ("shortcut_plus", 28.0, 28.0, 28, 28, OPS_SHORTCUT_PLUS),
            ("shortcut_minus", 28.0, 28.0, 28, 28, OPS_SHORTCUT_MINUS),
            ("shortcut_wave", 28.0, 28.0, 28, 28, OPS_SHORTCUT_WAVE),
            ("shortcut_alert", 12.0, 12.0, 12, 12, OPS_SHORTCUT_ALERT),
            ("shortcut_key_ctrl", 26.0, 28.0, 26, 28, OPS_SHORTCUT_KEY_CTRL),
            ("shortcut_key_shift", 34.0, 28.0, 34, 28, OPS_SHORTCUT_KEY_SHIFT),
            ("shortcut_key_alt", 25.0, 28.0, 25, 28, OPS_SHORTCUT_KEY_ALT),
            ("shortcut_key_space", 37.0, 28.0, 37, 28, OPS_SHORTCUT_KEY_SPACE),
            ("shortcut_key_scroll", 35.0, 28.0, 35, 28, OPS_SHORTCUT_KEY_SCROLL),
            ("shortcut_key_ctrl_hold", 74.0, 28.0, 74, 28, OPS_SHORTCUT_KEY_CTRL_HOLD),
            ("shortcut_key_home", 37.0, 28.0, 37, 28, OPS_SHORTCUT_KEY_HOME),
            ("shortcut_key_end", 28.0, 28.0, 28, 28, OPS_SHORTCUT_KEY_END),
            ("shortcut_key_enter", 34.0, 28.0, 34, 28, OPS_SHORTCUT_KEY_ENTER),
            ("shortcut_key_tab", 28.0, 28.0, 28, 28, OPS_SHORTCUT_KEY_TAB),
            ("shortcut_key_esc", 25.0, 28.0, 25, 28, OPS_SHORTCUT_KEY_ESC),
            ("shortcut_key_del", 25.0, 28.0, 25, 28, OPS_SHORTCUT_KEY_DEL),
            ("shortcut_key_backspace", 68.0, 28.0, 68, 28, OPS_SHORTCUT_KEY_BACKSPACE),
            ("pro_diamond", 34.0, 14.0, 34, 14, OPS_PRO_DIAMOND),
            ("credits_star", 8.0, 8.0, 10, 10, OPS_CREDITS_STAR),
            ("share", 20.0, 20.0, 20, 20, OPS_SHARE),
            ("export", 20.0, 20.0, 20, 20, OPS_EXPORT),
            ("export_video_film", 20.0, 20.0, 20, 20, OPS_EXPORT_VIDEO_FILM),
            ("export_info_bang", 12.0, 12.0, 12, 12, OPS_EXPORT_INFO_BANG),
            ("export_edit_path", 16.0, 16.0, 16, 16, OPS_EXPORT_EDIT_PATH),
            ("export_cover_pencil", 14.0, 14.0, 14, 14, OPS_EXPORT_COVER_PENCIL),
            ("tab_media", 20.0, 20.0, 20, 20, OPS_TAB_MEDIA),
            ("tab_media_sel", 20.0, 20.0, 20, 20, OPS_TAB_MEDIA_SEL),
            ("tab_audio", 21.0, 20.0, 20, 20, OPS_TAB_AUDIO),
            ("tab_audio_sel", 21.0, 20.0, 20, 20, OPS_TAB_AUDIO_SEL),
            ("tab_text", 21.0, 20.0, 20, 20, OPS_TAB_TEXT),
            ("tab_text_sel", 21.0, 20.0, 20, 20, OPS_TAB_TEXT_SEL),
            ("tab_stickers", 21.0, 20.0, 20, 20, OPS_TAB_STICKERS),
            ("tab_stickers_sel", 21.0, 20.0, 20, 20, OPS_TAB_STICKERS_SEL),
            ("tab_effects", 21.0, 20.0, 20, 20, OPS_TAB_EFFECTS),
            ("tab_effects_sel", 21.0, 20.0, 20, 20, OPS_TAB_EFFECTS_SEL),
            ("tab_transitions", 20.0, 20.0, 20, 20, OPS_TAB_TRANSITIONS),
            ("tab_transitions_sel", 20.0, 20.0, 20, 20, OPS_TAB_TRANSITIONS_SEL),
            ("tab_captions", 21.0, 20.0, 20, 20, OPS_TAB_CAPTIONS),
            ("tab_captions_sel", 21.0, 20.0, 20, 20, OPS_TAB_CAPTIONS_SEL),
            ("tab_filters", 21.0, 20.0, 20, 20, OPS_TAB_FILTERS),
            ("tab_filters_sel", 21.0, 20.0, 20, 20, OPS_TAB_FILTERS_SEL),
            ("tab_adjust", 21.0, 20.0, 20, 20, OPS_TAB_ADJUST),
            ("tab_adjust_sel", 21.0, 20.0, 20, 20, OPS_TAB_ADJUST_SEL),
            ("tab_templates", 21.0, 20.0, 20, 20, OPS_TAB_TEMPLATES),
            ("tab_templates_sel", 20.0, 21.0, 20, 20, OPS_TAB_TEMPLATES_SEL),
            ("tab_ai_avatar", 20.0, 20.0, 20, 20, OPS_TAB_AI_AVATAR),
            ("tab_ai_avatar_sel", 20.0, 20.0, 20, 20, OPS_TAB_AI_AVATAR_SEL),
            ("tab_scroll_right", 24.0, 24.0, 24, 24, OPS_TAB_SCROLL_RIGHT),
            ("tab_scroll_left", 24.0, 24.0, 24, 24, OPS_TAB_SCROLL_LEFT),
            ("import_plus", 18.0, 18.0, 18, 18, OPS_IMPORT_PLUS),
            ("media_bar_import_plus", 18.0, 18.0, 12, 12, OPS_IMPORT_PLUS),
            ("favorites_empty_box", 36.0, 30.0, 36, 30, OPS_FAVORITES_EMPTY_BOX),
            ("text_collection_empty", 48.0, 48.0, 48, 48, OPS_TEXT_COLLECTION_EMPTY),
            ("media_common_empty", 49.0, 48.0, 49, 48, OPS_MEDIA_COMMON_EMPTY),
            ("presets_empty_icon", 32.0, 32.0, 32, 32, OPS_PRESETS_EMPTY_ICON),
            ("brand_assets_empty_icon", 36.0, 32.0, 36, 32, OPS_BRAND_ASSETS_EMPTY_ICON),
            ("brand_refresh", 16.0, 16.0, 16, 16, OPS_BRAND_REFRESH),
            ("brand_settings", 16.0, 16.0, 16, 16, OPS_BRAND_SETTINGS),
            ("panel_refresh_exact", 16.0, 16.0, 16, 16, OPS_PANEL_REFRESH_EXACT),
            ("panel_settings_exact", 18.0, 18.0, 18, 18, OPS_PANEL_SETTINGS_EXACT),
            ("ai_font_delete_trash", 24.0, 24.0, 18, 18, OPS_AI_FONT_DELETE_TRASH),
            ("filter_funnel_bars", 16.0, 16.0, 16, 16, OPS_FILTER_FUNNEL_BARS),
            ("ai_generate", 16.0, 16.0, 18, 18, OPS_AI_GENERATE),
            ("ai_avatars", 16.0, 16.0, 18, 18, OPS_AI_AVATARS),
            ("record", 14.0, 14.0, 18, 18, OPS_RECORD),
            ("media_bar_record", 14.0, 14.0, 14, 14, OPS_RECORD),
            ("help_tip", 10.0, 10.0, 10, 10, OPS_HELP_TIP),
            ("tl_add", 24.0, 24.0, 24, 24, OPS_TL_ADD),
            ("tl_tab_pin_active", 10.0, 10.0, 10, 10, OPS_TL_TAB_PIN_ACTIVE),
            ("tl_tab_pin_inactive", 10.0, 10.0, 10, 10, OPS_TL_TAB_PIN_INACTIVE),
            ("tl_tab_more_active", 16.0, 16.0, 16, 16, OPS_TL_TAB_MORE_ACTIVE),
            ("tl_tab_more_inactive", 16.0, 16.0, 16, 16, OPS_TL_TAB_MORE_INACTIVE),
            ("tl_tab_drop", 20.0, 20.0, 20, 20, OPS_TL_TAB_DROP),
            ("tl_select", 24.0, 24.0, 24, 24, OPS_TL_SELECT),
            ("tl_mode_split", 24.0, 24.0, 24, 24, OPS_TL_MODE_SPLIT),
            ("tl_mode_select_left", 24.0, 24.0, 24, 24, OPS_TL_MODE_SELECT_LEFT),
            ("tl_mode_select_right", 24.0, 24.0, 24, 24, OPS_TL_MODE_SELECT_RIGHT),
            ("tl_combo_arrow_down", 14.0, 8.0, 14, 8, OPS_TL_COMBO_ARROW_DOWN),
            ("tl_combo_arrow_up", 14.0, 8.0, 14, 8, OPS_TL_COMBO_ARROW_UP),
            ("tl_split_arrow_down", 12.0, 8.0, 12, 8, OPS_TL_SPLIT_ARROW_DOWN),
            ("tl_split_arrow_up", 12.0, 8.0, 12, 8, OPS_TL_SPLIT_ARROW_UP),
            ("tl_undo", 24.0, 24.0, 24, 24, OPS_TL_UNDO),
            ("tl_redo", 24.0, 24.0, 24, 24, OPS_TL_REDO),
            ("tl_delete_left", 24.0, 24.0, 24, 24, OPS_TL_DELETE_LEFT),
            ("tl_delete_right", 24.0, 24.0, 24, 24, OPS_TL_DELETE_RIGHT),
            ("tl_split", 24.0, 24.0, 24, 24, OPS_TL_SPLIT),
            ("tl_delete", 24.0, 24.0, 24, 24, OPS_TL_DELETE),
            ("tl_marker", 24.0, 24.0, 24, 24, OPS_TL_MARKER),
            ("tl_video_expand", 24.0, 24.0, 24, 24, OPS_TL_VIDEO_EXPAND),
            ("tl_transcript", 24.0, 24.0, 24, 24, OPS_TL_TRANSCRIPT),
            ("tl_transcript_on", 24.0, 24.0, 24, 24, OPS_TL_TRANSCRIPT_ON),
            ("tr_close", 16.0, 16.0, 16, 16, OPS_TR_CLOSE),
            ("tr_search", 18.0, 18.0, 16, 16, OPS_TR_SEARCH),
            ("tr_search_close", 18.0, 19.0, 18, 18, OPS_TR_SEARCH_CLOSE),
            ("tr_prev", 22.0, 23.0, 18, 18, OPS_TR_PREV),
            ("tr_next", 22.0, 23.0, 18, 18, OPS_TR_NEXT),
            ("tr_show_cuts", 24.0, 24.0, 24, 24, OPS_TR_SHOW_CUTS),
            ("tr_show_cuts_active", 24.0, 24.0, 24, 24, OPS_TR_SHOW_CUTS_ACTIVE),
            ("tr_edit", 24.0, 24.0, 24, 24, OPS_TR_EDIT),
            ("tr_edit_active", 24.0, 24.0, 24, 24, OPS_TR_EDIT_ACTIVE),
            ("tr_remove_fillers", 16.0, 16.0, 16, 16, OPS_TR_REMOVE_FILLERS),
            ("tr_remove_fillers_active", 16.0, 16.0, 16, 16, OPS_TR_REMOVE_FILLERS_ACTIVE),
            ("tr_auto_captions", 16.0, 16.0, 16, 16, OPS_TR_AUTO_CAPTIONS),
            ("tr_fold", 16.0, 16.0, 16, 16, OPS_TR_FOLD),
            ("tr_expand", 16.0, 16.0, 16, 16, OPS_TR_EXPAND),
            ("tr_warning", 48.0, 48.0, 48, 48, OPS_TR_WARNING),
            ("tr_warning_yellow", 12.0, 12.0, 12, 12, OPS_TR_WARNING_YELLOW),
            ("tr_cancel_banner", 14.0, 14.0, 14, 14, OPS_TR_CANCEL_BANNER),
            ("tr_loading_done", 14.0, 14.0, 14, 14, OPS_TR_LOADING_DONE),
            ("tr_tip_delete", 20.0, 20.0, 16, 16, OPS_TR_TIP_DELETE),
            ("tr_tip_restore", 20.0, 20.0, 16, 16, OPS_TR_TIP_RESTORE),
            ("tr_tip_unmark", 20.0, 20.0, 16, 16, OPS_TR_TIP_UNMARK),
            ("tl_magnet_on", 24.0, 24.0, 24, 24, OPS_TL_MAGNET_ON),
            ("tl_magnet_off", 24.0, 24.0, 24, 24, OPS_TL_MAGNET_OFF),
            ("tl_snap_on", 24.0, 24.0, 24, 24, OPS_TL_SNAP_ON),
            ("tl_snap_off", 24.0, 24.0, 24, 24, OPS_TL_SNAP_OFF),
            ("tl_linkage_on", 24.0, 24.0, 24, 24, OPS_TL_LINKAGE_ON),
            ("tl_linkage_off", 24.0, 24.0, 24, 24, OPS_TL_LINKAGE_OFF),
            ("tl_preview_off", 24.0, 24.0, 24, 24, OPS_TL_PREVIEW_OFF),
            ("tl_preview_on", 24.0, 24.0, 24, 24, OPS_TL_PREVIEW_ON),
            ("tl_zoom_fit", 24.0, 24.0, 24, 24, OPS_TL_ZOOM_FIT),
            ("tl_zoom_out", 24.0, 24.0, 24, 24, OPS_TL_ZOOM_OUT),
            ("tl_zoom_in", 24.0, 24.0, 24, 24, OPS_TL_ZOOM_IN),
            ("tl_playhead", 14.0, 14.0, 14, 14, OPS_TL_PLAYHEAD),
            ("player_menu", 28.0, 28.0, 30, 32, OPS_PLAYER_MENU),
            ("player_play", 28.0, 28.0, 28, 28, OPS_PLAYER_PLAY),
            ("player_pause", 28.0, 28.0, 28, 28, OPS_PLAYER_PAUSE),
            ("player_safe_off_tiktok", 24.0, 24.0, 24, 24, OPS_PLAYER_SAFE_OFF_TIKTOK),
            ("player_safe_on_tiktok", 24.0, 24.0, 24, 24, OPS_PLAYER_SAFE_ON_TIKTOK),
            ("player_safe_on_youtube", 24.0, 24.0, 24, 24, OPS_PLAYER_SAFE_ON_YOUTUBE),
            ("player_safe_on_instagram", 24.0, 24.0, 24, 24, OPS_PLAYER_SAFE_ON_INSTAGRAM),
            ("player_safe_menu_tiktok", 24.0, 24.0, 24, 24, OPS_PLAYER_SAFE_MENU_TIKTOK),
            ("player_safe_menu_youtube", 24.0, 24.0, 24, 24, OPS_PLAYER_SAFE_MENU_YOUTUBE),
            ("player_safe_menu_instagram", 24.0, 24.0, 24, 24, OPS_PLAYER_SAFE_MENU_INSTAGRAM),
            ("player_scale_disable", 24.0, 24.0, 28, 28, OPS_PLAYER_SCALE_DISABLE),
            ("player_scale_enable", 24.0, 24.0, 28, 28, OPS_PLAYER_SCALE_ENABLE),
            ("player_scale_down", 24.0, 24.0, 24, 24, OPS_PLAYER_SCALE_DOWN),
            ("player_scale_up", 24.0, 24.0, 24, 24, OPS_PLAYER_SCALE_UP),
            ("player_scale_slider", 8.0, 12.0, 8, 12, OPS_PLAYER_SCALE_SLIDER),
            ("player_fullscreen", 14.0, 14.0, 14, 14, OPS_PLAYER_FULLSCREEN),
            ("player_quit_fullscreen", 28.0, 28.0, 28, 28, OPS_PLAYER_QUIT_FULLSCREEN),
            ("player_progress_dot", 8.0, 8.0, 16, 16, OPS_PLAYER_PROGRESS_DOT),
            ("player_edit_close", 16.0, 16.0, 20, 20, OPS_PLAYER_EDIT_CLOSE),
            ("player_edit_rotate", 20.0, 20.0, 32, 32, OPS_PLAYER_EDIT_ROTATE),
            ("player_edit_cursor_scale", 30.0, 20.0, 30, 20, OPS_PLAYER_EDIT_CURSOR_SCALE),
            ("checkbox_checked", 12.0, 12.0, 12, 12, OPS_CHECKBOX_CHECKED),
            ("checkbox_partial", 12.0, 12.0, 12, 12, OPS_CHECKBOX_PARTIAL),
            ("linkage_icon_effect", 14.0, 14.0, 14, 14, OPS_LINKAGE_ICON_EFFECT),
            ("linkage_icon_filter", 14.0, 14.0, 14, 14, OPS_LINKAGE_ICON_FILTER),
            ("linkage_icon_adjust", 14.0, 14.0, 14, 14, OPS_LINKAGE_ICON_ADJUST),
            ("quick_edit_entry", 20.0, 20.0, 20, 20, OPS_QUICK_EDIT_ENTRY),
            ("editpilot_logo", 20.0, 20.0, 20, 20, OPS_EDITPILOT_LOGO),
            ("tl_placeholder_film", 32.0, 32.0, 32, 32, OPS_TL_PLACEHOLDER_FILM),
            ("tl_placeholder_film", 24.0, 24.0, 24, 24, OPS_TL_PLACEHOLDER_FILM),
            ("media_bar_search", 16.0, 16.0, 16, 16, OPS_MEDIA_BAR_SEARCH),
            ("media_bar_search_btn", 25.0, 25.0, 24, 24, OPS_MEDIA_BAR_SEARCH_BTN),
            ("media_bar_grid", 20.0, 20.0, 20, 20, OPS_MEDIA_BAR_GRID),
            ("media_bar_list", 20.0, 20.0, 20, 20, OPS_MEDIA_BAR_LIST),
            ("media_bar_sort", 20.0, 20.0, 20, 20, OPS_MEDIA_BAR_SORT),
            ("media_bar_filter", 20.0, 20.0, 20, 20, OPS_MEDIA_BAR_FILTER),
            ("media_bar_filter_active", 20.0, 20.0, 20, 20, OPS_MEDIA_BAR_FILTER_ACTIVE),
            ("media_bar_compose_down", 8.0, 16.0, 8, 16, OPS_MEDIA_BAR_COMPOSE_DOWN),
            ("media_bar_compose_up", 8.0, 16.0, 8, 16, OPS_MEDIA_BAR_COMPOSE_UP),
            ("media_bar_compose_down_cyan", 8.0, 16.0, 8, 16, OPS_MEDIA_BAR_COMPOSE_DOWN_CYAN),
            ("media_bar_compose_up_cyan", 8.0, 16.0, 8, 16, OPS_MEDIA_BAR_COMPOSE_UP_CYAN),
            ("media_handle_left", 3.0, 18.0, 3, 18, OPS_MEDIA_HANDLE_LEFT),
            ("media_handle_right", 3.0, 18.0, 3, 18, OPS_MEDIA_HANDLE_RIGHT),
            ("media_card_add", 18.0, 18.0, 18, 18, OPS_MEDIA_CARD_ADD),
            ("drag_type_video", 24.0, 24.0, 24, 24, OPS_DRAG_TYPE_VIDEO),
            ("drag_type_photo", 24.0, 24.0, 24, 24, OPS_DRAG_TYPE_PHOTO),
            ("drag_type_audio_24", 24.0, 24.0, 24, 24, OPS_DRAG_TYPE_AUDIO),
            ("drag_type_audio_32", 24.0, 24.0, 32, 32, OPS_DRAG_TYPE_AUDIO),
            ("drag_type_folder", 16.0, 14.0, 12, 10, OPS_DRAG_TYPE_FOLDER),
            ("th_video", 16.0, 16.0, 16, 16, OPS_TH_VIDEO),
            ("th_audio", 16.0, 16.0, 16, 16, OPS_TH_AUDIO),
            ("th_text", 16.0, 16.0, 16, 16, OPS_TH_TEXT),
            ("th_lock_off", 16.0, 16.0, 16, 16, OPS_TH_LOCK_OFF),
            ("th_lock_on", 16.0, 16.0, 16, 16, OPS_TH_LOCK_ON),
            ("th_hide_off", 16.0, 16.0, 16, 16, OPS_TH_HIDE_OFF),
            ("th_hide_on", 16.0, 16.0, 16, 16, OPS_TH_HIDE_ON),
            ("th_mute_off", 16.0, 16.0, 16, 16, OPS_TH_MUTE_OFF),
            ("th_mute_on", 16.0, 16.0, 16, 16, OPS_TH_MUTE_ON),
            ("th_more", 21.0, 20.0, 16, 16, OPS_TH_MORE),
            ("th_cover_edit", 18.0, 18.0, 14, 14, OPS_TH_COVER_EDIT),
            ("th_cover_del", 12.0, 12.0, 12, 12, OPS_TH_COVER_DEL),
            ("insp_reset", 23.0, 22.0, 18, 18, OPS_INSP_RESET),
            ("insp_align_left", 26.0, 23.0, 26, 22, OPS_INSP_ALIGN_LEFT),
            ("insp_align_hcenter", 27.0, 23.0, 26, 22, OPS_INSP_ALIGN_HCENTER),
            ("insp_align_right", 27.0, 23.0, 26, 22, OPS_INSP_ALIGN_RIGHT),
            ("insp_align_top", 27.0, 23.0, 26, 22, OPS_INSP_ALIGN_TOP),
            ("insp_align_vcenter", 27.0, 23.0, 26, 22, OPS_INSP_ALIGN_VCENTER),
            ("insp_align_bottom", 27.0, 23.0, 26, 22, OPS_INSP_ALIGN_BOTTOM),
            ("insp_dist_h", 26.0, 23.0, 26, 22, OPS_INSP_DIST_H),
            ("insp_dist_v", 26.0, 23.0, 26, 22, OPS_INSP_DIST_V),
            ("ai_clipper", 20.0, 20.0, 20, 20, OPS_AI_CLIPPER),
            ("cursor_track_header_close", 24.0, 24.0, 24, 24, OPS_CURSOR_TRACK_HEADER_CLOSE),
            ("cursor_track_header_open", 24.0, 24.0, 24, 24, OPS_CURSOR_TRACK_HEADER_OPEN),
            ("cursor_cut_left", 24.0, 24.0, 24, 24, OPS_CURSOR_CUT_LEFT),
            ("cursor_cut_right", 24.0, 24.0, 24, 24, OPS_CURSOR_CUT_RIGHT),
            ("cursor_multi_cut_left", 42.0, 40.0, 40, 40, OPS_CURSOR_MULTI_CUT_LEFT),
            ("cursor_multi_cut_right", 42.0, 40.0, 40, 40, OPS_CURSOR_MULTI_CUT_RIGHT),
            ("tl_playhead_pressed", 14.0, 14.0, 14, 14, OPS_TL_PLAYHEAD_PRESSED),
            ("tl_playhead_adsorb", 14.0, 14.0, 14, 14, OPS_TL_PLAYHEAD_ADSORB),
            ("tl_playhead_adsorb_pressed", 14.0, 14.0, 14, 14, OPS_TL_PLAYHEAD_ADSORB_PRESSED),
            ("cursor_movable_horizontal", 25.0, 25.0, 24, 24, OPS_CURSOR_MOVABLE_HORIZONTAL),
            ("cursor_drag_copy", 32.0, 32.0, 32, 32, OPS_CURSOR_DRAG_COPY),
            ("cursor_split_cut", 21.0, 21.0, 21, 21, OPS_CURSOR_SPLIT_CUT),
            ("cursor_select_leftward", 24.0, 24.0, 24, 24, OPS_CURSOR_SELECT_LEFTWARD),
            ("cursor_select_rightward", 24.0, 24.0, 24, 24, OPS_CURSOR_SELECT_RIGHTWARD),
            ("proj_analyze_star", 16.0, 16.0, 16, 16, OPS_PROJ_ANALYZE_STAR),
            ("proj_vip_diamond", 14.0, 14.0, 14, 14, OPS_PROJ_VIP_DIAMOND),
            ("proj_auto_adjust", 24.0, 24.0, 24, 24, OPS_PROJ_AUTO_ADJUST),
            ("proj_color_match", 24.0, 24.0, 24, 24, OPS_PROJ_COLOR_MATCH),
            ("proj_loudness", 24.0, 24.0, 24, 24, OPS_PROJ_LOUDNESS),
            ("proj_enhance_voice", 24.0, 24.0, 24, 24, OPS_PROJ_ENHANCE_VOICE),
            ("proj_retouch", 24.0, 24.0, 24, 24, OPS_PROJ_RETOUCH),
            ("proj_enhance_quality", 24.0, 24.0, 24, 24, OPS_PROJ_ENHANCE_QUALITY),
            ("voiceover_mic_warning", 10.0, 11.0, 10, 11, OPS_VOICEOVER_MIC_WARNING),
            ("voiceover_win_close", 32.0, 32.0, 32, 32, OPS_VOICEOVER_WIN_CLOSE),
            ("voiceover_vip_subscribed", 12.0, 12.0, 12, 12, OPS_VOICEOVER_VIP_SUBSCRIBED),
            ("voiceover_combo_down", 14.0, 8.0, 14, 8, OPS_VOICEOVER_COMBO_DOWN),
            ("voiceover_combo_up", 14.0, 8.0, 14, 8, OPS_VOICEOVER_COMBO_UP),
            ("voiceover_spin_up", 12.0, 8.0, 12, 8, OPS_VOICEOVER_SPIN_UP),
            ("voiceover_spin_down", 12.0, 8.0, 12, 8, OPS_VOICEOVER_SPIN_DOWN),
            ("tl_marker_delete", 24.0, 24.0, 24, 24, OPS_TL_MARKER_DELETE),
            ("tl_crop", 24.0, 24.0, 24, 24, OPS_TL_CROP),
            ("tl_more_actions", 24.0, 24.0, 24, 24, OPS_TL_MORE_ACTIONS),
            ("tl_freeze", 24.0, 24.0, 24, 24, OPS_TL_FREEZE),
            ("tl_reverse", 24.0, 24.0, 24, 24, OPS_TL_REVERSE),
            ("tl_mirror", 24.0, 24.0, 24, 24, OPS_TL_MIRROR),
            ("tl_rotate", 24.0, 24.0, 24, 24, OPS_TL_ROTATE),
            ("tl_split_scenes", 24.0, 24.0, 24, 24, OPS_TL_SPLIT_SCENES),
            ("tl_auto_removal", 24.0, 24.0, 24, 24, OPS_TL_AUTO_REMOVAL),
            ("tl_auto_removal_on", 24.0, 24.0, 24, 24, OPS_TL_AUTO_REMOVAL_ON),
            ("tl_auto_adjust", 24.0, 24.0, 24, 24, OPS_TL_AUTO_ADJUST),
            ("tl_auto_adjust_on", 24.0, 24.0, 24, 24, OPS_TL_AUTO_ADJUST_ON),
            ("tl_enhance_visuals", 24.0, 24.0, 24, 24, OPS_TL_ENHANCE_VISUALS),
            ("tl_enhance_visuals_on", 24.0, 24.0, 24, 24, OPS_TL_ENHANCE_VISUALS_ON),
            ("tl_extract_audio", 24.0, 24.0, 24, 24, OPS_TL_EXTRACT_AUDIO),
            ("tl_extract_audio_on", 24.0, 24.0, 24, 24, OPS_TL_EXTRACT_AUDIO_ON),
            ("tl_enhance_audio", 24.0, 24.0, 24, 24, OPS_TL_ENHANCE_AUDIO),
            ("tl_enhance_audio_on", 24.0, 24.0, 24, 24, OPS_TL_ENHANCE_AUDIO_ON),
            ("tl_enhance_quality", 24.0, 24.0, 24, 24, OPS_TL_ENHANCE_QUALITY),
            ("tl_enhance_quality_on", 24.0, 24.0, 24, 24, OPS_TL_ENHANCE_QUALITY_ON),
            ("tl_ai_beat", 24.0, 24.0, 24, 24, OPS_TL_AI_BEAT),
            ("tl_ai_beat_on", 24.0, 24.0, 24, 24, OPS_TL_AI_BEAT_ON),
            ("tl_normalize_loudness", 24.0, 24.0, 24, 24, OPS_TL_NORMALIZE_LOUDNESS),
            ("tl_normalize_loudness_on", 24.0, 24.0, 24, 24, OPS_TL_NORMALIZE_LOUDNESS_ON),
            ("tl_enhance_voice", 24.0, 24.0, 24, 24, OPS_TL_ENHANCE_VOICE),
            ("tl_enhance_voice_on", 24.0, 24.0, 24, 24, OPS_TL_ENHANCE_VOICE_ON),
            ("tl_reduce_noise", 24.0, 24.0, 24, 24, OPS_TL_REDUCE_NOISE),
            ("tl_reduce_noise_on", 24.0, 24.0, 24, 24, OPS_TL_REDUCE_NOISE_ON),
            ("tl_vocal_isolation", 24.0, 24.0, 24, 24, OPS_TL_VOCAL_ISOLATION),
            ("tl_vocal_isolation_on", 24.0, 24.0, 24, 24, OPS_TL_VOCAL_ISOLATION_ON),
            ("task_success_filled", 16.0, 16.0, 16, 16, OPS_TASK_SUCCESS_FILLED),
            ("task_close", 14.0, 14.0, 14, 14, OPS_TASK_CLOSE),
            ("task_arrow_down", 8.0, 8.0, 8, 8, OPS_TASK_ARROW_DOWN),
            ("task_arrow_up", 8.0, 8.0, 8, 8, OPS_TASK_ARROW_UP),
            ("rec_move_grip", 24.0, 24.0, 24, 24, OPS_REC_MOVE_GRIP),
            ("rec_camera_on", 24.0, 24.0, 24, 24, OPS_REC_CAMERA_ON),
            ("rec_camera_off", 24.0, 24.0, 24, 24, OPS_REC_CAMERA_OFF),
            ("rec_mic_on", 24.0, 24.0, 24, 24, OPS_REC_MIC_ON),
            ("rec_mic_off", 24.0, 24.0, 24, 24, OPS_REC_MIC_OFF),
            ("rec_start_dot", 24.0, 24.0, 24, 24, OPS_REC_START_DOT),
            ("rec_pause_circle", 36.0, 36.0, 36, 36, OPS_REC_PAUSE_CIRCLE),
            ("rec_resume_play", 20.0, 20.0, 20, 20, OPS_REC_RESUME_PLAY),
            ("rec_stop_circle", 36.0, 36.0, 36, 36, OPS_REC_STOP_CIRCLE),
            ("rec_range_slider_left", 12.0, 28.0, 12, 28, OPS_REC_RANGE_SLIDER_LEFT),
            ("rec_range_slider_right", 12.0, 28.0, 12, 28, OPS_REC_RANGE_SLIDER_RIGHT),
            ("rec_arrow_down", 8.0, 16.0, 8, 16, OPS_REC_ARROW_DOWN),
            ("rec_little_star", 14.0, 15.0, 14, 15, OPS_REC_LITTLE_STAR),
            ("rec_tts_badge", 20.0, 20.0, 20, 20, OPS_REC_TTS_BADGE),
            ("rec_head_circle_on", 29.0, 29.0, 28, 28, OPS_REC_HEAD_CIRCLE_ON),
            ("rec_head_circle_off", 29.0, 29.0, 28, 28, OPS_REC_HEAD_CIRCLE_OFF),
            ("rec_head_rect_on", 29.0, 29.0, 28, 28, OPS_REC_HEAD_RECT_ON),
            ("rec_head_rect_off", 28.0, 29.0, 28, 28, OPS_REC_HEAD_RECT_OFF),
            ("rec_head_close", 29.0, 29.0, 28, 28, OPS_REC_HEAD_CLOSE),
            ("rec_camera_loading", 24.0, 24.0, 24, 24, OPS_REC_CAMERA_LOADING),
            ("rec_tool_auto_captions", 20.0, 20.0, 20, 20, OPS_REC_TOOL_AUTO_CAPTIONS),
            ("rec_tool_retouch", 20.0, 20.0, 20, 20, OPS_REC_TOOL_RETOUCH),
            ("rec_tool_enhance_voice", 20.0, 20.0, 20, 20, OPS_REC_TOOL_ENHANCE_VOICE),
            ("rec_tool_change_voice", 20.0, 20.0, 20, 20, OPS_REC_TOOL_CHANGE_VOICE),
            ("font_fav_false", 16.0, 16.0, 16, 16, OPS_FONT_FAV_FALSE),
            ("font_fav_true", 16.0, 16.0, 16, 16, OPS_FONT_FAV_TRUE),
            ("font_download", 16.0, 16.0, 16, 16, OPS_FONT_DOWNLOAD),
            ("font_scroll_up", 8.0, 8.0, 8, 8, OPS_FONT_SCROLL_UP),
            ("font_scroll_down", 8.0, 8.0, 8, 8, OPS_FONT_SCROLL_DOWN),
            ("font_pick_check", 28.0, 28.0, 28, 28, OPS_FONT_PICK_CHECK),
            ("text_spin_up", 14.0, 8.0, 14, 8, OPS_TEXT_SPIN_UP),
            ("text_spin_down", 14.0, 8.0, 14, 8, OPS_TEXT_SPIN_DOWN),
            ("text_color_chevron", 14.0, 8.0, 14, 8, OPS_TEXT_COLOR_CHEVRON),
            ("text_pat_bold", 26.0, 22.0, 26, 22, OPS_TEXT_PAT_BOLD),
            ("text_pat_underline", 26.0, 22.0, 26, 22, OPS_TEXT_PAT_UNDERLINE),
            ("text_pat_italic", 26.0, 22.0, 26, 22, OPS_TEXT_PAT_ITALIC),
            ("text_case_upper", 26.0, 22.0, 26, 22, OPS_TEXT_CASE_UPPER),
            ("text_case_lower", 26.0, 22.0, 26, 22, OPS_TEXT_CASE_LOWER),
            ("text_case_title", 26.0, 22.0, 26, 22, OPS_TEXT_CASE_TITLE),
            ("text_align_left_sel", 14.0, 14.0, 14, 14, OPS_TEXT_ALIGN_LEFT_SEL),
            ("text_align_left_def", 14.0, 14.0, 14, 14, OPS_TEXT_ALIGN_LEFT_DEF),
            ("text_align_hcenter_sel", 14.0, 14.0, 14, 14, OPS_TEXT_ALIGN_HCENTER_SEL),
            ("text_align_hcenter_def", 14.0, 14.0, 14, 14, OPS_TEXT_ALIGN_HCENTER_DEF),
            ("text_align_right_sel", 14.0, 14.0, 14, 14, OPS_TEXT_ALIGN_RIGHT_SEL),
            ("text_align_right_def", 14.0, 14.0, 14, 14, OPS_TEXT_ALIGN_RIGHT_DEF),
            ("text_align_vtop_sel", 14.0, 14.0, 14, 14, OPS_TEXT_ALIGN_VTOP_SEL),
            ("text_align_vtop_def", 14.0, 14.0, 14, 14, OPS_TEXT_ALIGN_VTOP_DEF),
            ("text_align_vcenter_sel", 14.0, 14.0, 14, 14, OPS_TEXT_ALIGN_VCENTER_SEL),
            ("text_align_vcenter_def", 14.0, 14.0, 14, 14, OPS_TEXT_ALIGN_VCENTER_DEF),
            ("text_align_vbottom_sel", 14.0, 14.0, 14, 14, OPS_TEXT_ALIGN_VBOTTOM_SEL),
            ("text_align_vbottom_def", 14.0, 14.0, 14, 14, OPS_TEXT_ALIGN_VBOTTOM_DEF),
            ("kf_left_active", 6.0, 16.0, 6, 16, OPS_KF_LEFT_ACTIVE),
            ("kf_left_inactive", 6.0, 16.0, 6, 16, OPS_KF_LEFT_INACTIVE),
            ("kf_right_active", 6.0, 16.0, 6, 16, OPS_KF_RIGHT_ACTIVE),
            ("kf_right_inactive", 6.0, 16.0, 6, 16, OPS_KF_RIGHT_INACTIVE),
            ("kf_add_unhovered", 12.0, 17.0, 12, 17, OPS_KF_ADD_UNHOVERED),
            ("kf_add_hovered", 12.0, 17.0, 12, 17, OPS_KF_ADD_HOVERED),
            ("kf_added_unhovered", 12.0, 17.0, 12, 17, OPS_KF_ADDED_UNHOVERED),
            ("kf_added_hovered", 12.0, 17.0, 12, 17, OPS_KF_ADDED_HOVERED),
            ("text_bg_square", 40.0, 40.0, 40, 40, OPS_TEXT_BG_SQUARE),
            ("text_bg_wrap", 40.0, 40.0, 40, 40, OPS_TEXT_BG_WRAP),
            ("text_curve_icon", 62.0, 62.0, 62, 62, OPS_TEXT_CURVE_ICON),
            ("filter_funnel_icon", 14.0, 10.0, 14, 10, OPS_FILTER_FUNNEL_ICON),
            ("rmbg_smart_brush", 16.0, 16.0, 16, 16, OPS_RMBG_SMART_BRUSH),
            ("rmbg_smart_eraser", 16.0, 16.0, 16, 16, OPS_RMBG_SMART_ERASER),
            ("rmbg_brush", 16.0, 16.0, 16, 16, OPS_RMBG_BRUSH),
            ("rmbg_eraser", 16.0, 16.0, 16, 16, OPS_RMBG_ERASER),
        ];
        for &(name, vb_w, vb_h, w, h, ops) in specs {
            let img = rasterize_linear_rect(vb_w, vb_h, w, h, ops);
            let alpha_sum: u64 = img.pixels().iter().map(|p| p.a() as u64).sum();
            assert!(alpha_sum > 200, "editor icon {name} rasterized empty (alpha_sum={alpha_sum})");
        }

        let close_cur = build_custom_cursor(24.0, 24.0, 24, 24, 15.0, 12.0, 1.0, true, OPS_CURSOR_TRACK_HEADER_CLOSE);
        let open_cur = build_custom_cursor(24.0, 24.0, 24, 24, 8.0, 12.0, 1.0, true, OPS_CURSOR_TRACK_HEADER_OPEN);
        let move_cur = build_custom_cursor(25.0, 25.0, 21, 21, 12.0, 12.0, 1.0, false, OPS_CURSOR_MOVABLE_HORIZONTAL);
        let split_cur = build_custom_cursor(21.0, 21.0, 21, 21, 0.0, 8.0, 1.0, false, OPS_CURSOR_SPLIT_CUT);
        let left_cur = build_custom_cursor(24.0, 24.0, 24, 24, 4.0, 8.0, 1.0, false, OPS_CURSOR_SELECT_LEFTWARD);
        let right_cur = build_custom_cursor(24.0, 24.0, 24, 24, 19.0, 8.0, 1.0, false, OPS_CURSOR_SELECT_RIGHTWARD);
        let multi_l_cur = build_custom_cursor(42.0, 40.0, 40, 40, 14.0, 12.0, 1.0, false, OPS_CURSOR_MULTI_CUT_LEFT);
        let multi_r_cur = build_custom_cursor(42.0, 40.0, 40, 40, 14.0, 12.0, 1.0, false, OPS_CURSOR_MULTI_CUT_RIGHT);
        assert_eq!(multi_l_cur.size, [40, 40]);
        assert_eq!(multi_r_cur.size, [40, 40]);
        assert_eq!(multi_l_cur.hotspot, [13, 12]);
        assert_eq!(multi_r_cur.hotspot, [13, 12]);
        assert_eq!(close_cur.size, [24, 24]);
        assert_eq!(open_cur.size, [24, 24]);
        assert_eq!(close_cur.rgba.len(), 24 * 24 * 4);
        assert_eq!(open_cur.rgba.len(), 24 * 24 * 4);
        assert_eq!(close_cur.hotspot, [15, 12]);
        assert_eq!(open_cur.hotspot, [8, 12]);
        assert_eq!(move_cur.size, [21, 21]);
        assert_eq!(move_cur.hotspot, [10, 10]);
        assert_eq!(move_cur.rgba.len(), 21 * 21 * 4);
        assert_eq!(split_cur.size, [21, 21]);
        assert_eq!(split_cur.hotspot, [0, 8]);
        assert_eq!(split_cur.rgba.len(), 21 * 21 * 4);
        assert_eq!(left_cur.size, [24, 24]);
        assert_eq!(left_cur.hotspot, [4, 8]);
        assert_eq!(left_cur.rgba.len(), 24 * 24 * 4);
        assert_eq!(right_cur.size, [24, 24]);
        assert_eq!(right_cur.hotspot, [19, 8]);
        assert_eq!(right_cur.rgba.len(), 24 * 24 * 4);
        // Zero drop shadow outside the 15x13 glyph, crisp solid black cross at center (10, 10).
        assert_eq!(&move_cur.rgba[0..4], &[0, 0, 0, 0]);
        let center_off = (10 * 21 + 10) * 4;
        assert_eq!(&move_cur.rgba[center_off..center_off + 4], &[0, 0, 0, 255]);

        // CapCut 9.9 / Qt `DragCopyCursor`: native Windows arrow (or fallback) + exact `9×9` `[+]` badge.
        let copy_cur = build_drag_copy_cursor(1.0);
        let cw = copy_cur.size[0] as usize;
        let ch = copy_cur.size[1] as usize;
        assert!(cw >= 32 && ch >= 32);
        assert_eq!(copy_cur.rgba.len(), cw * ch * 4);
        assert_eq!(copy_cur.hotspot, [0, 0]);
        // Verify stamped `[+]` badge directly at 32×32 (`x=11..=19, y=20..=28`).
        let mut badge_buf = vec![0u8; 32 * 32 * 4];
        stamp_drag_copy_plus_badge(&mut badge_buf, 32, 32, 11, 18);
        let px_at = |x: usize, y: usize| &badge_buf[(y * 32 + x) * 4..(y * 32 + x) * 4 + 4];
        assert_eq!(px_at(11, 19), &[0, 0, 0, 0]); // 1px transparent gap above badge
        assert_eq!(px_at(11, 20), &[0, 0, 0, 255]); // top-left black frame
        assert_eq!(px_at(12, 21), &[255, 255, 255, 255]); // white interior corner
        assert_eq!(px_at(15, 24), &[0, 0, 0, 255]); // center of `+`
        assert_eq!(px_at(13, 24), &[0, 0, 0, 255]); // left arm of `+`
        assert_eq!(px_at(17, 24), &[0, 0, 0, 255]); // right arm of `+`
        assert_eq!(px_at(15, 22), &[0, 0, 0, 255]); // top arm of `+`
        assert_eq!(px_at(15, 26), &[0, 0, 0, 255]); // bottom arm of `+`
        assert_eq!(px_at(12, 24), &[255, 255, 255, 255]); // 1px white margin left of `+`
        assert_eq!(px_at(19, 28), &[0, 0, 0, 255]); // bottom-right black frame

        // CapCut 10.0 `horizontalStripes.png` (`MainTimeLineTrack.qml` L71): exact 12×12 2x tile.
        let stripes = build_track_lock_stripes_image();
        assert_eq!(stripes.resolution(), [12, 12]);
        let row0: Vec<u8> = (0..12).map(|x| stripes.pixels()[x].a()).collect();
        assert_eq!(row0, vec![0x4C, 0x4C, 0x4C, 0x1D, 0, 0, 0, 0, 0, 0x1D, 0x4C, 0x4C]);
        let row3: Vec<u8> = (0..12).map(|x| stripes.pixels()[3 * 12 + x].a()).collect();
        assert_eq!(row3, vec![0x1D, 0x4C, 0x4C, 0x4C, 0x4C, 0x4C, 0x1D, 0, 0, 0, 0, 0]);

        // CapCut 10.0 `ExportHomeBottom` footer icons: verify hollow cutouts in `video.svg` and `!` badge.
        let film = rasterize_linear_rect(20.0, 20.0, 20, 20, OPS_EXPORT_VIDEO_FILM);
        assert_eq!(film.pixels()[7 * 20 + 10].a(), 0); // top film frame interior cutout
        assert_eq!(film.pixels()[13 * 20 + 10].a(), 0); // bottom film frame interior cutout
        // Middle bar spans y=9.358..10.656 (split across rows 9 & 10 with ~65% coverage each).
        assert!(film.pixels()[9 * 20 + 10].a() > 140);
        assert!(film.pixels()[10 * 20 + 10].a() > 140);
        let bang = rasterize_linear_rect(12.0, 12.0, 12, 12, OPS_EXPORT_INFO_BANG);
        assert!(bang.pixels()[6 * 12 + 3].a() > 240); // solid white outer disk
        assert!(bang.pixels()[2 * 12 + 6].a() > 240); // solid white above `!` stem
        assert!(bang.pixels()[4 * 12 + 6].a() < 120); // `!` stem cutout
        assert!(bang.pixels()[8 * 12 + 6].a() < 120); // `!` dot cutout
        assert!(bang.pixels()[9 * 12 + 6].a() > 240); // solid white below `!` dot

        // CapCut 10.0 `LVModalDialog` warning badge (`warning_icon.png` `128×128`):
        let warn = build_warning_popup_icon_image();
        assert_eq!(warn.resolution(), [128, 128]);
        // Yellow triangle interior left of `!`:
        let tri_px = warn.pixels()[70 * 128 + 46];
        assert!(tri_px.r() > 220 && tri_px.g() > 170 && tri_px.b() < 90 && tri_px.a() > 240);
        // White `!` stem center:
        let stem_px = warn.pixels()[58 * 128 + 64];
        assert!(stem_px.r() > 235 && stem_px.g() > 235 && stem_px.b() > 235);
        // White bottom-right corner badge background:
        let badge_bg = warn.pixels()[72 * 128 + 114];
        assert!(badge_bg.r() > 245 && badge_bg.g() > 245 && badge_bg.b() > 245);
        // Black AlurStudio emblem pixels present inside badge:
        let warn_px = warn.pixels();
        let dark_badge_px = (76..114)
            .flat_map(|y| (76..114).map(move |x| warn_px[y * 128 + x]))
            .filter(|c| c.r() < 40 && c.g() < 40 && c.b() < 40 && c.a() > 200)
            .count();
        assert!(dark_badge_px > 120);

        // CapCut 10.0 `Player/resource/Image/cursor_shape.svg` (`30×20` exact `sourceSize`):
        // verify solid opaque `#363B3E` slate-grey shaft & arrowheads plus calibrated soft miter rim.
        let scale_cur = rasterize_linear_rect(30.0, 20.0, 30, 20, OPS_PLAYER_EDIT_CURSOR_SCALE);
        assert_eq!(scale_cur.resolution(), [30, 20]);
        let shaft_mid = scale_cur.pixels()[8 * 30 + 15];
        assert_eq!(shaft_mid.a(), 255);
        assert_eq!(
            (shaft_mid.r(), shaft_mid.g(), shaft_mid.b()),
            (0x36, 0x3B, 0x3E),
            "cursor_shape.svg shaft interior must be solid #363B3E"
        );
        let left_head = scale_cur.pixels()[9 * 30 + 8];
        assert_eq!(left_head.a(), 255);
        assert_eq!((left_head.r(), left_head.g(), left_head.b()), (0x36, 0x3B, 0x3E));
        let top_rim = scale_cur.pixels()[7 * 30 + 15];
        assert!(top_rim.a() > 160 && top_rim.r() >= 0xA0 && top_rim.r() <= 0xD2);
        // Outside the cursor must remain fully transparent.
        assert_eq!(scale_cur.pixels()[0].a(), 0);

        // CapCut 10.0 / Windows OLE `DROPEFFECT_NONE` red forbidden `⊘` drag cursor:
        let forbid_cur = build_custom_cursor(16.0, 16.0, 16, 16, 8.0, 8.0, 1.0, false, OPS_CURSOR_DRAG_FORBIDDEN);
        assert_eq!(forbid_cur.size, [16, 16]);
        assert_eq!(forbid_cur.hotspot, [8, 8]);
        let fc_mid = (8 * 16 + 8) * 4;
        assert!(forbid_cur.rgba[fc_mid] > 160 && forbid_cur.rgba[fc_mid + 1] < 60 && forbid_cur.rgba[fc_mid + 3] > 200);
        let fc_white = (5 * 16 + 10) * 4;
        assert!(forbid_cur.rgba[fc_white] > 230 && forbid_cur.rgba[fc_white + 1] > 230 && forbid_cur.rgba[fc_white + 2] > 230);
        assert_eq!(&forbid_cur.rgba[0..4], &[0, 0, 0, 0]);

        // CapCut 10.0 `TextPresetPanel.qml` icons (`ic_no_n.svg`, `defaultStyleUnfold.svg`, `defaultStyleFold.svg`):
        let ps_none = rasterize_linear_rect(25.0, 25.0, 24, 24, OPS_PRESET_STYLE_NONE);
        assert_eq!(ps_none.resolution(), [24, 24]);
        assert!(ps_none.pixels()[12 * 24 + 12].a() > 160, "diagonal slash must cross center");
        assert_eq!(ps_none.pixels()[0].a(), 0, "corner outside circle must be transparent");
        let ps_unfold = rasterize_linear_rect(12.0, 12.0, 12, 12, OPS_PRESET_STYLE_UNFOLD);
        assert!(ps_unfold.pixels()[6 * 12 + 6].a() > 220, "unfold triangle center must be solid");
        assert_eq!(ps_unfold.pixels()[2 * 12 + 6].a(), 0, "above unfold triangle must be transparent");
        let ps_fold = rasterize_linear_rect(12.0, 12.0, 12, 12, OPS_PRESET_STYLE_FOLD);
        assert!(ps_fold.pixels()[5 * 12 + 6].a() > 220, "fold triangle center must be solid");
        assert_eq!(ps_fold.pixels()[9 * 12 + 6].a(), 0, "below fold triangle must be transparent");
    }

    #[test]
    fn parallel_prewarmed_editor_icons_match_all_specs_and_upload_cleanly() {
        let pre = PrewarmedEditorIcons::rasterize_parallel_for_scale(1.0);
        assert_eq!(pre.svg_images.len(), EDITOR_SVG_SPECS.len());
        assert_eq!(pre.svg_cursors.len(), EDITOR_CURSOR_SPECS.len());
        assert_eq!(pre.warning_badge.resolution(), [128, 128]);
        assert_eq!(pre.lock_stripes.resolution(), [12, 12]);
        assert!(!pre.cursor_drag_copy.rgba.is_empty());
        assert!(!pre.cursor_split_h.rgba.is_empty());
        for (spec, img) in EDITOR_SVG_SPECS.iter().zip(&pre.svg_images) {
            assert_eq!(img.resolution(), [spec.lw, spec.lh], "size mismatch for {}", spec.id);
            let alpha_sum: u64 = img.pixels().iter().map(|p| p.a() as u64).sum();
            assert!(alpha_sum > 0, "parallel icon {} rasterized empty", spec.id);
        }
        let ctx = egui::Context::default();
        let textures = EditorIconTextures::from_prewarmed(&ctx, pre);
        assert_eq!(textures.scale_key, scale_key(ctx.pixels_per_point()));
    }
}
