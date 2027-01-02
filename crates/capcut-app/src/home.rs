use capcut_core::account::AccountSummary;
use capcut_core::nav::SidebarNavItem;
use capcut_core::theme::{LayoutMetrics, Palette};
use eframe::egui::{
    self, Align2, Color32, ColorImage, CornerRadius, CursorIcon, FontFamily, FontId, Pos2, Rect,
    Response, Sense, Stroke, TextureHandle, TextureOptions, Vec2,
};

use crate::app::{rgb, BODY_FONT_FAMILY, HERO_FONT_FAMILY};
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::icons;
use crate::svg_icons::SidebarIconTextures;

/// CapCut 9.9 scroll & `ScrollBar.qml` parameters measured live via REA Frida.
const SCROLL_FLICK_DECELERATION: f32 = 1500.0;
const SCROLL_MAX_FLICK_VELOCITY: f32 = 2500.0;
const SCROLL_DRAG_THRESHOLD: f32 = 6.0;
const SCROLL_SB_TRACK_WIDTH: f32 = 10.0;
const SCROLL_SB_PADDING: f32 = 2.0;
const SCROLL_SB_HANDLE_WIDTH: f32 = 6.0;
const SCROLL_SB_MIN_THUMB_H: f32 = 10.0;
const SCROLL_SB_ACTIVE_OPACITY: f32 = 0.75;
const SCROLL_SB_PAUSE_SECS: f64 = 0.45;
const SCROLL_SB_FADE_SECS: f64 = 0.20;
const SIDEBAR_FADE_MASK_HEIGHT: f32 = 16.0;

/// Per-pane scroll profile matching CapCut's distinct sidebar vs main Home behaviors.
#[derive(Debug, Clone, Copy)]
pub struct CapCutScrollConfig {
    /// Vertical pixels scrolled per standard mouse wheel detent (`±120`).
    pub wheel_step_per_notch: f32,
    /// Optional smooth wheel ease-out deceleration (`None` = instant step like `HomePageTabControlX`).
    pub wheel_smooth_decel: Option<f32>,
    /// Whether mouse wheel scrolling activates the `ScrollBar` (`false` on sidebar, `true` on main Home).
    pub wheel_activates_scrollbar: bool,
}

/// CapCut left sidebar (`HomePageTabControlX`): instant 90px wheel step, scrollbar hidden on wheel.
const SIDEBAR_SCROLL_CONFIG: CapCutScrollConfig = CapCutScrollConfig {
    wheel_step_per_notch: 90.0,
    wheel_smooth_decel: None,
    wheel_activates_scrollbar: false,
};

/// CapCut right main Home (`VEGridView`): smooth 72px wheel glide, scrollbar visible on wheel & drag.
const MAIN_HOME_SCROLL_CONFIG: CapCutScrollConfig = CapCutScrollConfig {
    wheel_step_per_notch: 72.0,
    wheel_smooth_decel: Some(5500.0),
    wheel_activates_scrollbar: true,
};

/// Queries live OS hardware mouse button state on Windows so a lost `WM_*BUTTONUP` after
/// `WM_CAPTURECHANGED` / `StartDrag` / focus loss can never leave `egui`'s cached drag state stuck.
#[cfg(target_os = "windows")]
fn os_mouse_button_down(secondary: bool) -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetAsyncKeyState(vkey: i32) -> i16;
        fn GetSystemMetrics(index: i32) -> i32;
    }
    const VK_LBUTTON: i32 = 0x01;
    const VK_RBUTTON: i32 = 0x02;
    const SM_SWAPBUTTON: i32 = 23;
    // SAFETY: Pure Win32 queries with no pointer arguments.
    unsafe {
        let swapped = GetSystemMetrics(SM_SWAPBUTTON) != 0;
        let vkey = match (secondary, swapped) {
            (false, false) | (true, true) => VK_LBUTTON,
            (true, false) | (false, true) => VK_RBUTTON,
        };
        (GetAsyncKeyState(vkey) as u16 & 0x8000) != 0
    }
}

#[cfg(not(target_os = "windows"))]
fn os_mouse_button_down(_secondary: bool) -> bool {
    true
}

/// Frame snapshot of pointer & wheel inputs passed into [`CapCutScrollState::step_frame`].
#[derive(Debug, Clone, Copy)]
struct ScrollFrameInput {
    now: f64,
    dt: f32,
    focused: bool,
    pointer_pos: Option<Pos2>,
    primary_pressed: bool,
    primary_down: bool,
    secondary_pressed: bool,
    secondary_down: bool,
    wheel_dy: f32,
    allow_primary_content_drag: bool,
}

/// Output flags from [`CapCutScrollState::step_frame`].
#[derive(Debug, Clone, Copy)]
struct ScrollFrameOutcome {
    sb_hovered: bool,
    allow_item_interact: bool,
    needs_repaint: bool,
}

/// Scroll state replicating CapCut's `QQuickFlickable` + `ScrollBar.qml` physics.
#[derive(Debug, Default)]
pub struct CapCutScrollState {
    pub scroll_y: f32,
    pub velocity_y: f32,
    pub wheel_target_y: Option<f32>,
    pub drag_origin_y: Option<f32>,
    pub drag_last_y: f32,
    pub drag_active: bool,
    pub drag_button_secondary: bool,
    pub sb_dragging: bool,
    pub sb_drag_grab_offset: f32,
    pub sb_active_prev: bool,
    pub sb_inactive_since: Option<f64>,
    pub sb_opacity: f32,
    pub suppress_click: bool,
}

impl CapCutScrollState {
    /// Returns `true` if this scroll container currently owns an active pointer drag.
    #[must_use]
    pub const fn is_pointer_dragging(&self) -> bool {
        self.sb_dragging || self.drag_active || self.drag_origin_y.is_some()
    }

    /// Cancels any active drag immediately (used on focus loss or hardware button release).
    pub fn cancel_drag(&mut self) {
        if self.drag_active {
            self.suppress_click = true;
        }
        self.drag_origin_y = None;
        self.drag_active = false;
        self.sb_dragging = false;
        self.velocity_y = 0.0;
    }

    /// Converts an `egui::Event::MouseWheel` delta into CapCut's exact vertical scroll delta.
    #[must_use]
    pub fn wheel_scroll_delta(
        cfg: CapCutScrollConfig,
        unit: egui::MouseWheelUnit,
        delta_y: f32,
        viewport_h: f32,
    ) -> f32 {
        match unit {
            egui::MouseWheelUnit::Line => -delta_y * cfg.wheel_step_per_notch,
            egui::MouseWheelUnit::Point => -delta_y * (cfg.wheel_step_per_notch / 120.0),
            egui::MouseWheelUnit::Page => -delta_y * viewport_h,
        }
    }

    /// Computes `(thumb_y_rel, thumb_h)` relative to `viewport.min.y` matching Qt `ScrollBar.qml`.
    #[must_use]
    pub fn scrollbar_thumb_geometry(viewport_h: f32, content_h: f32, scroll_y: f32) -> (f32, f32) {
        let inner_h = (viewport_h - 2.0 * SCROLL_SB_PADDING).max(SCROLL_SB_MIN_THUMB_H);
        let max_scroll = (content_h - viewport_h).max(0.0);
        if content_h <= 0.0 || max_scroll <= 0.0 {
            return (SCROLL_SB_PADDING, inner_h);
        }
        let thumb_h = ((viewport_h / content_h) * inner_h).clamp(SCROLL_SB_MIN_THUMB_H, inner_h);
        let travel = (inner_h - thumb_h).max(0.0);
        let progress = (scroll_y / max_scroll).clamp(0.0, 1.0);
        (SCROLL_SB_PADDING + progress * travel, thumb_h)
    }

    /// Advances the Qt `ScrollBar.qml` opacity state machine (`0.75` active -> `450ms` pause -> `200ms` fade).
    /// Returns `true` while an animation needs repaint.
    pub fn update_scrollbar_opacity(&mut self, active_now: bool, now: f64) -> bool {
        let mut needs_repaint = false;
        if active_now {
            self.sb_opacity = SCROLL_SB_ACTIVE_OPACITY;
            self.sb_inactive_since = None;
        } else {
            if self.sb_active_prev {
                self.sb_inactive_since = Some(now);
            }
            if let Some(since) = self.sb_inactive_since {
                let elapsed = (now - since).max(0.0);
                if elapsed < SCROLL_SB_PAUSE_SECS {
                    self.sb_opacity = SCROLL_SB_ACTIVE_OPACITY;
                    needs_repaint = true;
                } else if elapsed < SCROLL_SB_PAUSE_SECS + SCROLL_SB_FADE_SECS {
                    let t = ((elapsed - SCROLL_SB_PAUSE_SECS) / SCROLL_SB_FADE_SECS) as f32;
                    self.sb_opacity = (SCROLL_SB_ACTIVE_OPACITY * (1.0 - t))
                        .clamp(0.0, SCROLL_SB_ACTIVE_OPACITY);
                    needs_repaint = true;
                } else {
                    self.sb_opacity = 0.0;
                    self.sb_inactive_since = None;
                }
            } else {
                self.sb_opacity = 0.0;
            }
        }
        self.sb_active_prev = active_now;
        needs_repaint
    }

    /// Collects frame input from `egui` and validates button-down flags against live OS hardware state.
    fn read_egui_input(
        ui: &egui::Ui,
        cfg: CapCutScrollConfig,
        hit_viewport: Rect,
        allow_primary_content_drag: bool,
    ) -> ScrollFrameInput {
        let viewport_h = hit_viewport.height();
        let (
            now,
            dt,
            focused,
            pointer_pos,
            primary_pressed,
            egui_primary_down,
            secondary_pressed,
            egui_secondary_down,
            wheel_dy,
        ) = ui.input(|i| {
            let pos = i.pointer.interact_pos().or_else(|| i.pointer.hover_pos());
            let mut wheel_sum = 0.0_f32;
            if pos.is_some_and(|p| hit_viewport.contains(p)) {
                for ev in &i.events {
                    if let egui::Event::MouseWheel { unit, delta, .. } = ev {
                        wheel_sum += Self::wheel_scroll_delta(cfg, *unit, delta.y, viewport_h);
                    }
                }
            }
            (
                i.time,
                i.stable_dt.clamp(0.0, 0.05),
                i.focused,
                pos,
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.secondary_pressed(),
                i.pointer.secondary_down(),
                wheel_sum,
            )
        });

        let primary_down = focused && egui_primary_down && os_mouse_button_down(false);
        let secondary_down = focused && egui_secondary_down && os_mouse_button_down(true);

        ScrollFrameInput {
            now,
            dt,
            focused,
            pointer_pos,
            primary_pressed: primary_pressed && primary_down,
            primary_down,
            secondary_pressed: secondary_pressed && secondary_down,
            secondary_down,
            wheel_dy,
            allow_primary_content_drag,
        }
    }

    /// Runs one frame of CapCut scroll physics, scrollbar drag, wheel handling, and fade state.
    fn step_frame(
        &mut self,
        cfg: CapCutScrollConfig,
        hit_viewport: Rect,
        sb_track_rect: Rect,
        content_h: f32,
        other_pane_dragging: bool,
        input: ScrollFrameInput,
    ) -> ScrollFrameOutcome {
        let viewport_h = sb_track_rect.height();
        let max_scroll = (content_h - viewport_h).max(0.0);
        self.scroll_y = self.scroll_y.clamp(0.0, max_scroll);
        if let Some(target) = self.wheel_target_y {
            self.wheel_target_y = Some(target.clamp(0.0, max_scroll));
        }

        let mut needs_repaint = false;
        let pointer_in_hit = input.pointer_pos.is_some_and(|p| hit_viewport.contains(p));
        let sb_hovered =
            max_scroll > 0.5 && input.pointer_pos.is_some_and(|p| sb_track_rect.contains(p));

        let (thumb_y_rel, thumb_h) =
            Self::scrollbar_thumb_geometry(viewport_h, content_h, self.scroll_y);
        let inner_top = sb_track_rect.min.y + SCROLL_SB_PADDING;
        let inner_h = (viewport_h - 2.0 * SCROLL_SB_PADDING).max(SCROLL_SB_MIN_THUMB_H);
        let thumb_travel = (inner_h - thumb_h).max(0.0);
        let thumb_rect_initial = Rect::from_min_size(
            Pos2::new(
                sb_track_rect.max.x - SCROLL_SB_PADDING - SCROLL_SB_HANDLE_WIDTH,
                sb_track_rect.min.y + thumb_y_rel,
            ),
            Vec2::new(SCROLL_SB_HANDLE_WIDTH, thumb_h),
        );

        // Immediately abort any drag if window lost focus, cursor vanished, or another pane owns drag.
        if !input.focused || input.pointer_pos.is_none() || other_pane_dragging || max_scroll <= 0.5
        {
            self.cancel_drag();
            if max_scroll <= 0.5 {
                self.velocity_y = 0.0;
                self.wheel_target_y = None;
            }
        }

        // 1. Scrollbar thumb / track direct drag.
        if max_scroll > 0.5 && !other_pane_dragging && input.primary_pressed && sb_hovered {
            if let Some(p) = input.pointer_pos {
                self.sb_dragging = true;
                self.velocity_y = 0.0;
                self.wheel_target_y = None;
                self.drag_origin_y = None;
                self.drag_active = false;
                self.sb_drag_grab_offset = if thumb_rect_initial.contains(p) {
                    p.y - thumb_rect_initial.min.y
                } else {
                    thumb_h * 0.5
                };
            }
        }
        if self.sb_dragging {
            if input.primary_down {
                if let Some(p) = input.pointer_pos {
                    let target_thumb_rel =
                        (p.y - self.sb_drag_grab_offset - inner_top).clamp(0.0, thumb_travel);
                    self.scroll_y = if thumb_travel > 0.0 {
                        (target_thumb_rel / thumb_travel) * max_scroll
                    } else {
                        0.0
                    };
                }
            } else {
                self.sb_dragging = false;
            }
        }

        // 2. Content click-and-drag scrolling with Qt `QQuickFlickable` momentum.
        if !self.sb_dragging && !other_pane_dragging && max_scroll > 0.5 {
            if input.primary_pressed
                && input.allow_primary_content_drag
                && pointer_in_hit
                && !sb_hovered
            {
                if let Some(p) = input.pointer_pos {
                    self.drag_origin_y = Some(p.y);
                    self.drag_last_y = p.y;
                    self.drag_active = false;
                    self.drag_button_secondary = false;
                    self.velocity_y = 0.0;
                    self.wheel_target_y = None;
                }
            } else if input.secondary_pressed && pointer_in_hit {
                if let Some(p) = input.pointer_pos {
                    self.drag_origin_y = Some(p.y);
                    self.drag_last_y = p.y;
                    self.drag_active = false;
                    self.drag_button_secondary = true;
                    self.velocity_y = 0.0;
                    self.wheel_target_y = None;
                }
            }

            if let Some(origin_y) = self.drag_origin_y {
                let btn_down = if self.drag_button_secondary {
                    input.secondary_down
                } else {
                    input.primary_down
                };
                if btn_down {
                    if let Some(p) = input.pointer_pos {
                        let threshold = if self.drag_button_secondary {
                            2.0
                        } else {
                            SCROLL_DRAG_THRESHOLD
                        };
                        if !self.drag_active && (p.y - origin_y).abs() >= threshold {
                            self.drag_active = true;
                        }
                        if self.drag_active {
                            let dy = self.drag_last_y - p.y;
                            self.scroll_y = (self.scroll_y + dy).clamp(0.0, max_scroll);
                            if input.dt > 0.0001 {
                                let inst_vel = (dy / input.dt)
                                    .clamp(-SCROLL_MAX_FLICK_VELOCITY, SCROLL_MAX_FLICK_VELOCITY);
                                self.velocity_y = self.velocity_y * 0.5 + inst_vel * 0.5;
                            }
                            self.drag_last_y = p.y;
                        }
                    }
                } else {
                    if self.drag_active {
                        self.suppress_click = true;
                    }
                    self.drag_origin_y = None;
                    self.drag_active = false;
                    if self.velocity_y.abs() < 40.0 {
                        self.velocity_y = 0.0;
                    }
                }
            }
        }

        // 3. Kinetic flick deceleration (`flickDeceleration = 1500 px/s²`, `StopAtBounds`).
        if !self.drag_active && !self.sb_dragging && self.velocity_y.abs() > 1.0 {
            let prev_y = self.scroll_y;
            self.scroll_y = (self.scroll_y + self.velocity_y * input.dt).clamp(0.0, max_scroll);
            let decel = SCROLL_FLICK_DECELERATION * input.dt;
            let hit_bound = (self.scroll_y - prev_y).abs() < 0.001
                && (self.scroll_y <= 0.0 || self.scroll_y >= max_scroll);
            if self.velocity_y.abs() <= decel || hit_bound {
                self.velocity_y = 0.0;
            } else {
                self.velocity_y -= self.velocity_y.signum() * decel;
            }
            needs_repaint = true;
        }

        // 4. Mouse wheel scrolling: instant 90px on sidebar (`sbOp = 0`), smooth 72px glide on main Home (`sbOp = 0.75`).
        let mut wheel_triggered_sb = false;
        if !self.sb_dragging && max_scroll > 0.5 && input.wheel_dy.abs() > 0.0 {
            self.velocity_y = 0.0;
            if cfg.wheel_smooth_decel.is_some() {
                let base = self.wheel_target_y.unwrap_or(self.scroll_y);
                self.wheel_target_y = Some((base + input.wheel_dy).clamp(0.0, max_scroll));
            } else {
                self.scroll_y = (self.scroll_y + input.wheel_dy).clamp(0.0, max_scroll);
                self.wheel_target_y = None;
            }
            if cfg.wheel_activates_scrollbar {
                wheel_triggered_sb = true;
            }
        }

        // 5. Smooth wheel ease-out glide (`VEGridView` main Home).
        let mut wheel_gliding = false;
        if let (Some(decel), Some(target)) = (cfg.wheel_smooth_decel, self.wheel_target_y) {
            let rem = target - self.scroll_y;
            if rem.abs() <= 0.25 {
                self.scroll_y = target;
                self.wheel_target_y = None;
            } else {
                let speed = (2.0 * decel * rem.abs())
                    .sqrt()
                    .clamp(80.0, SCROLL_MAX_FLICK_VELOCITY);
                let step = (speed * input.dt).min(rem.abs());
                self.scroll_y = (self.scroll_y + rem.signum() * step).clamp(0.0, max_scroll);
                wheel_gliding = true;
                needs_repaint = true;
            }
        }

        // 6. Qt `ScrollBar.qml` opacity state machine.
        let wheel_sb_active = cfg.wheel_activates_scrollbar && (wheel_triggered_sb || wheel_gliding);
        let sb_active_now = max_scroll > 0.5
            && (self.drag_active
                || self.velocity_y.abs() > 1.0
                || sb_hovered
                || self.sb_dragging
                || wheel_sb_active);
        if self.update_scrollbar_opacity(sb_active_now, input.now) {
            needs_repaint = true;
        }

        let allow_item_interact = !self.drag_active
            && !self.suppress_click
            && !self.sb_dragging
            && !sb_hovered
            && !other_pane_dragging;

        ScrollFrameOutcome {
            sb_hovered,
            allow_item_interact,
            needs_repaint,
        }
    }

    /// Paints the Qt `ScrollBar.qml` 6px rounded `#a0a0a0` thumb inside `sb_track_rect`.
    fn paint_scrollbar(&self, ui: &egui::Ui, sb_track_rect: Rect, content_h: f32) {
        let viewport_h = sb_track_rect.height();
        let max_scroll = (content_h - viewport_h).max(0.0);
        if max_scroll <= 0.5 || self.sb_opacity <= 0.005 {
            return;
        }
        let (thumb_y_rel, thumb_h) =
            Self::scrollbar_thumb_geometry(viewport_h, content_h, self.scroll_y);
        let thumb_rect = Rect::from_min_size(
            Pos2::new(
                sb_track_rect.max.x - SCROLL_SB_PADDING - SCROLL_SB_HANDLE_WIDTH,
                sb_track_rect.min.y + thumb_y_rel,
            ),
            Vec2::new(SCROLL_SB_HANDLE_WIDTH, thumb_h),
        );
        let alpha = (self.sb_opacity * 255.0).round().clamp(0.0, 255.0) as u8;
        let thumb_color = if self.sb_dragging {
            Color32::from_rgba_unmultiplied(128, 128, 128, alpha)
        } else {
            Color32::from_rgba_unmultiplied(160, 160, 160, alpha)
        };
        ui.painter()
            .rect_filled(thumb_rect, CornerRadius::same(3), thumb_color);
        if self.sb_dragging {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
    }
}

/// CapCut `HomePageOpenProjectNewUI.qml` sticky `+ Create project` overlay metrics.
const STICKY_CREATE_BANNER_HEIGHT: f32 = 88.0;
const STICKY_CREATE_SHOW_HEIGHT: f32 = 260.0;
const STICKY_CREATE_FADE_IN_SECS: f64 = 0.300;

/// Visibility and 300ms fade-in state for CapCut's sticky compact `+ Create project` banner (`startProjectHover`).
#[derive(Debug, Default)]
pub struct StickyCreateBannerState {
    pub visible: bool,
    pub opacity: f32,
    fade_start_time: Option<f64>,
}

impl StickyCreateBannerState {
    /// Advances CapCut's `updateStartPrjPanelState()` & `fadeInAnimation` (`duration: 300ms`).
    /// Returns `(visible, opacity, needs_repaint)`.
    pub fn step(&mut self, scroll_y: f32, now: f64) -> (bool, f32, bool) {
        let should_show = (scroll_y + STICKY_CREATE_BANNER_HEIGHT) > STICKY_CREATE_SHOW_HEIGHT;
        let mut needs_repaint = false;
        if should_show && !self.visible {
            self.visible = true;
            self.opacity = 0.0;
            self.fade_start_time = Some(now);
            needs_repaint = true;
        } else if !should_show && self.visible {
            self.visible = false;
            self.opacity = 0.0;
            self.fade_start_time = None;
        }
        if self.visible {
            if let Some(start) = self.fade_start_time {
                let t = ((now - start) / STICKY_CREATE_FADE_IN_SECS).clamp(0.0, 1.0) as f32;
                self.opacity = t;
                if t >= 1.0 {
                    self.fade_start_time = None;
                } else {
                    needs_repaint = true;
                }
            } else {
                self.opacity = 1.0;
            }
        }
        (self.visible, self.opacity, needs_repaint)
    }
}

/// CapCut `CommonCarouselBanner.qml` auto-roll timer (`interval: 5000ms`) & `SwipeView` transition.
const PROMO_BANNER_AUTO_ROLL_SECS: f64 = 5.0;
const PROMO_BANNER_SLIDE_ANIM_SECS: f64 = 0.28;

/// State machine matching CapCut's `CommonCarouselBanner.qml`:
/// - Auto-advances every `5.0s` when the pointer is not hovering over the banner.
/// - Pauses immediately while hovered (showing `btn_banner_left.svg` & `btn_banner_right.svg`).
/// - Restarts the `5.0s` countdown cleanly when the pointer exits or after a manual arrow/dot click.
#[derive(Debug, Default)]
pub struct PromoCarouselState {
    pub prev_slide: usize,
    pub slide_dir: f32,
    anim_start_time: Option<f64>,
    last_roll_time: Option<f64>,
    was_hovered: bool,
}

impl PromoCarouselState {
    /// Triggers a smooth horizontal slide transition to `target` in direction `dir` (`+1.0` next / `-1.0` prev).
    pub fn jump_to(&mut self, current: &mut usize, target: usize, dir: f32, now: f64) {
        if *current != target {
            self.prev_slide = *current;
            *current = target;
            self.slide_dir = dir;
            self.anim_start_time = Some(now);
        }
        self.last_roll_time = Some(now);
    }

    /// Advances auto-roll timer & slide animation. Returns `(eased_progress_0_to_1, next_wakeup_secs)`.
    pub fn step(
        &mut self,
        current: &mut usize,
        slide_count: usize,
        now: f64,
        hovered: bool,
    ) -> (f32, Option<f64>) {
        if slide_count <= 1 {
            return (1.0, None);
        }
        if hovered {
            self.was_hovered = true;
        } else {
            if self.was_hovered || self.last_roll_time.is_none() {
                self.was_hovered = false;
                self.last_roll_time = Some(now);
            } else if let Some(last) = self.last_roll_time {
                if (now - last) >= PROMO_BANNER_AUTO_ROLL_SECS {
                    let next = (*current + 1) % slide_count;
                    self.jump_to(current, next, 1.0, now);
                }
            }
        }

        let eased = if let Some(start) = self.anim_start_time {
            let t = ((now - start) / PROMO_BANNER_SLIDE_ANIM_SECS).clamp(0.0, 1.0) as f32;
            if t >= 1.0 {
                self.anim_start_time = None;
                1.0
            } else {
                // Smooth cubic ease-out matching Qt Quick `SwipeView` transition
                1.0 - (1.0 - t).powi(3)
            }
        } else {
            1.0
        };

        let next_wakeup = if self.anim_start_time.is_some() {
            Some(0.0)
        } else if !hovered {
            let elapsed = self.last_roll_time.map_or(0.0, |t| (now - t).max(0.0));
            Some((PROMO_BANNER_AUTO_ROLL_SECS - elapsed).max(0.05))
        } else {
            None
        };

        (eased, next_wakeup)
    }
}

/// Cached 1:1 physical-pixel idle & hover textures for CapCut's `+ Create project` hero (`144px`)
/// and sticky (`88px`) banners (`EMRoundedImage` `r=8` + `QUIShapeRectangle` `Alpha10B`/`White0A`).
#[derive(Default)]
struct CreateBannerSlot {
    key: (usize, usize),
    idle: Option<TextureHandle>,
    hover: Option<TextureHandle>,
}

/// Dual-slot texture cache (hero + sticky) for the `+ Create project` banner.
#[derive(Default)]
pub struct CreateBannerTextureCache {
    hero: CreateBannerSlot,
    sticky: CreateBannerSlot,
}

impl std::fmt::Debug for CreateBannerTextureCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CreateBannerTextureCache")
            .field("hero_key", &self.hero.key)
            .field("sticky_key", &self.sticky.key)
            .finish()
    }
}

impl CreateBannerTextureCache {
    /// Seeds a pre-rasterized hero idle banner image from startup pre-warming so Frame 1 incurs
    /// zero analytical SDF banner computation on the UI thread.
    pub fn seed_hero_idle(
        &mut self,
        ctx: &egui::Context,
        phys_w: usize,
        phys_h: usize,
        img: ColorImage,
    ) {
        self.hero.key = (phys_w, phys_h);
        self.hero.idle = Some(ctx.load_texture(
            format!("create_banner_hero_idle_{phys_w}x{phys_h}"),
            img,
            TextureOptions::NEAREST,
        ));
        self.hero.hover = None;
    }

    fn get_or_build(
        &mut self,
        ctx: &egui::Context,
        is_sticky: bool,
        logical_size: Vec2,
        radius: f32,
        is_bright: bool,
    ) -> &TextureHandle {
        let ppp = ctx.pixels_per_point().max(0.5);
        let phys_w = (logical_size.x * ppp).round().max(16.0) as usize;
        let phys_h = (logical_size.y * ppp).round().max(16.0) as usize;
        let slot = if is_sticky {
            &mut self.sticky
        } else {
            &mut self.hero
        };
        if slot.key != (phys_w, phys_h) {
            slot.idle = None;
            slot.hover = None;
            slot.key = (phys_w, phys_h);
        }
        let tag = if is_sticky { "sticky" } else { "hero" };
        if is_bright {
            if slot.hover.is_none() {
                let hover_img = build_create_banner_image(phys_w, phys_h, ppp, radius, true);
                slot.hover = Some(ctx.load_texture(
                    format!("create_banner_{tag}_hover_{phys_w}x{phys_h}"),
                    hover_img,
                    TextureOptions::NEAREST,
                ));
            }
            slot.hover.as_ref().expect("hover texture built above")
        } else {
            if slot.idle.is_none() {
                let idle_img = build_create_banner_image(phys_w, phys_h, ppp, radius, false);
                slot.idle = Some(ctx.load_texture(
                    format!("create_banner_{tag}_idle_{phys_w}x{phys_h}"),
                    idle_img,
                    TextureOptions::NEAREST,
                ));
            }
            slot.idle.as_ref().expect("idle texture built above")
        }
    }
}

struct DecodedCoverResult {
    draft_id: String,
    modified_at_us: u64,
    image: Option<ColorImage>,
}

/// Decodes `path` (`draft_cover.png`) and applies smooth 2× anti-aliased rounded corners
/// matching CapCut `EMRoundedImage { radius: 6 }`. Safe to run on any background thread.
fn decode_rounded_cover_image(path: &str) -> Option<ColorImage> {
    let bytes = std::fs::read(path).ok()?;
    let icon = eframe::icon_data::from_png_bytes(&bytes).ok()?;
    let w = icon.width as usize;
    let h = icon.height as usize;
    if w == 0 || h == 0 {
        return None;
    }
    let mut rgba = icon.rgba;
    let r = ((w.min(h) as f32) * (6.0 / 124.0)).clamp(2.0, 24.0);
    apply_rounded_corner_alpha_mask(&mut rgba, w, h, r);
    Some(ColorImage::from_rgba_unmultiplied([w, h], &rgba))
}

/// Cached rounded-corner GPU textures for saved & trashed project cover thumbnails (`draft_cover.png`),
/// decoded asynchronously across parallel worker threads so Frame 1 of Home and Trash never block.
#[derive(Default)]
pub struct ProjectCoverTextureCache {
    entries: std::collections::HashMap<String, (u64, TextureHandle)>,
    in_flight: std::collections::HashSet<(String, u64)>,
    failed: std::collections::HashSet<(String, u64)>,
    pending_jobs: Vec<(String, u64, String)>,
    tx: Option<std::sync::mpsc::Sender<DecodedCoverResult>>,
    rx: Option<std::sync::mpsc::Receiver<DecodedCoverResult>>,
}

impl std::fmt::Debug for ProjectCoverTextureCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProjectCoverTextureCache")
            .field("count", &self.entries.len())
            .field("in_flight", &self.in_flight.len())
            .finish()
    }
}

impl ProjectCoverTextureCache {
    const MAX_UPLOADS_PER_FRAME: usize = 8;

    /// Schedules up to `limit` project covers for background parallel decoding right away so
    /// thumbnails arrive on Frame 1–2 with zero UI-thread stall.
    pub fn prewarm_covers(
        &mut self,
        ctx: &egui::Context,
        projects: &[timeline::SavedProjectSummary],
        limit: usize,
    ) {
        for proj in projects.iter().take(limit) {
            if let Some(path) = proj.cover_path.as_deref().filter(|s| !s.is_empty()) {
                self.enqueue_missing(&proj.draft_id, proj.modified_at_us, path);
            }
        }
        self.dispatch_pending(ctx);
    }

    fn enqueue_missing(&mut self, draft_id: &str, modified_at_us: u64, path: &str) {
        if let Some((ver, _)) = self.entries.get(draft_id)
            && *ver == modified_at_us
        {
            return;
        }
        let key = (draft_id.to_owned(), modified_at_us);
        if self.in_flight.contains(&key) || self.failed.contains(&key) {
            return;
        }
        self.in_flight.insert(key);
        self.pending_jobs
            .push((draft_id.to_owned(), modified_at_us, path.to_owned()));
    }

    /// Returns the cached GPU texture if already uploaded, or queues non-blocking background
    /// decoding so `draft_cover.png` never stalls the UI thread.
    fn get_or_load(
        &mut self,
        _ctx: &egui::Context,
        draft_id: &str,
        modified_at_us: u64,
        cover_path: Option<&str>,
    ) -> Option<egui::TextureId> {
        let path = cover_path.filter(|s| !s.is_empty())?;
        if let Some((ver, handle)) = self.entries.get(draft_id)
            && *ver == modified_at_us
        {
            return Some(handle.id());
        }
        self.enqueue_missing(draft_id, modified_at_us, path);
        None
    }

    /// Uploads a bounded batch of decoded cover images per frame and dispatches any newly queued
    /// cover files onto a parallel multi-core worker batch.
    pub fn poll_and_dispatch(&mut self, ctx: &egui::Context) {
        let mut uploaded = 0usize;
        let mut more_ready = false;
        if let Some(ref rx) = self.rx {
            while uploaded < Self::MAX_UPLOADS_PER_FRAME {
                match rx.try_recv() {
                    Ok(res) => {
                        self.in_flight
                            .remove(&(res.draft_id.clone(), res.modified_at_us));
                        if let Some(img) = res.image {
                            let handle = ctx.load_texture(
                                format!(
                                    "home_proj_cover_{}_{}",
                                    res.draft_id, res.modified_at_us
                                ),
                                img,
                                TextureOptions::LINEAR,
                            );
                            self.entries
                                .insert(res.draft_id, (res.modified_at_us, handle));
                            uploaded += 1;
                        } else {
                            self.failed.insert((res.draft_id, res.modified_at_us));
                        }
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        self.rx = None;
                        self.tx = None;
                        self.in_flight.clear();
                        break;
                    }
                }
            }
            if uploaded >= Self::MAX_UPLOADS_PER_FRAME {
                more_ready = true;
            }
        }
        if more_ready {
            ctx.request_repaint();
        }
        self.dispatch_pending(ctx);
    }

    fn dispatch_pending(&mut self, ctx: &egui::Context) {
        if self.pending_jobs.is_empty() {
            return;
        }
        if self.tx.is_none() {
            let (tx, rx) = std::sync::mpsc::channel();
            self.tx = Some(tx);
            self.rx = Some(rx);
        }
        let Some(tx) = self.tx.clone() else {
            return;
        };
        let jobs = std::mem::take(&mut self.pending_jobs);
        let ctx_bg = ctx.clone();
        let _ = std::thread::Builder::new()
            .name("alur-cover-decode".to_owned())
            .spawn(move || {
                let workers = std::thread::available_parallelism()
                    .map(|n| n.get().clamp(1, 6))
                    .unwrap_or(4)
                    .min(jobs.len());
                let next_idx = std::sync::atomic::AtomicUsize::new(0);
                std::thread::scope(|s| {
                    for _ in 0..workers {
                        let jobs_ref = &jobs;
                        let next_ref = &next_idx;
                        let tx_w = tx.clone();
                        let ctx_w = ctx_bg.clone();
                        s.spawn(move || loop {
                            let idx = next_ref.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            if idx >= jobs_ref.len() {
                                break;
                            }
                            let (ref draft_id, modified_at_us, ref path) = jobs_ref[idx];
                            let image = decode_rounded_cover_image(path);
                            if tx_w
                                .send(DecodedCoverResult {
                                    draft_id: draft_id.clone(),
                                    modified_at_us,
                                    image,
                                })
                                .is_err()
                            {
                                break;
                            }
                            ctx_w.request_repaint();
                        });
                    }
                });
            });
    }

    fn retain_ids(&mut self, valid_ids: &std::collections::HashSet<&str>) {
        self.entries.retain(|k, _| valid_ids.contains(k.as_str()));
        self.failed
            .retain(|(k, _)| valid_ids.contains(k.as_str()));
    }
}

fn apply_rounded_corner_alpha_mask(rgba: &mut [u8], w: usize, h: usize, radius: f32) {
    let wf = w as f32;
    let hf = h as f32;
    let hx = wf * 0.5 - radius;
    let hy = hf * 0.5 - radius;
    let cx = wf * 0.5;
    let cy = hf * 0.5;
    for y in 0..h {
        let py = (y as f32 + 0.5 - cy).abs() - hy;
        if py <= -1.0 {
            continue;
        }
        for x in 0..w {
            let px = (x as f32 + 0.5 - cx).abs() - hx;
            if px <= -1.0 {
                continue;
            }
            let qx = px.max(0.0);
            let qy = py.max(0.0);
            let dist = (qx * qx + qy * qy).sqrt() + px.max(py).min(0.0) - radius;
            if dist > -0.75 {
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                let idx = (y * w + x) * 4 + 3;
                if let Some(a) = rgba.get_mut(idx) {
                    *a = (f32::from(*a) * cov).round() as u8;
                }
            }
        }
    }
}

/// Top-level action returned from the Home workspace to `AlurStudioApp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HomeAction {
    None,
    CreateProject,
    OpenProject(String),
}

/// Floating CapCut `#303030` context menu state for a saved project card/row on Home.
#[derive(Debug, Clone)]
pub struct HomeProjectContextMenu {
    pub draft_id: String,
    pub pos: Pos2,
}

/// CapCut `10.1.0.4336` `gridMouseArea` / `MultiSelectMouseArea.qml` marquee drag-selection state.
#[derive(Debug, Default, Clone)]
pub struct HomeMarqueeSelectState {
    /// Press origin in `(screen_x, document_y)` where `document_y = screen_y + scroll_y`.
    pub press_origin: Option<(f32, f32)>,
    /// Current drag pointer in `(screen_x, document_y)`.
    pub current: Option<(f32, f32)>,
    /// Active once pointer moves past CapCut's `20px` drag threshold.
    pub active: bool,
    /// Tracks one-time clear of previous selections when a fresh marquee begins.
    pub cleared_prior: bool,
    /// Suppresses card click-to-open on the exact frame a marquee drag ends.
    pub suppress_click: bool,
}

impl HomeMarqueeSelectState {
    /// Returns the active marquee rectangle in screen coordinates for the current `scroll_y`.
    #[must_use]
    pub fn screen_rect(&self, scroll_y: f32) -> Option<Rect> {
        if !self.active {
            return None;
        }
        let (ox, oy_doc) = self.press_origin?;
        let (cx, cy_doc) = self.current?;
        Some(Rect::from_two_pos(
            Pos2::new(ox, oy_doc - scroll_y),
            Pos2::new(cx, cy_doc - scroll_y),
        ))
    }

    pub fn reset(&mut self) {
        self.press_origin = None;
        self.current = None;
        self.active = false;
        self.cleared_prior = false;
        self.suppress_click = false;
    }
}

/// Pending CapCut `10.1.0.4336` `moveToRecycleBinConfirmCom` (`LVAlertDialog`) target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingMoveToTrash {
    Single(String),
    Selected,
}

/// Lazily uploaded `128×128` 2× DPI `AlertDialogIcon` texture cache.
#[derive(Default)]
pub struct AlertDialogIconCache(Option<TextureHandle>);

impl std::fmt::Debug for AlertDialogIconCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AlertDialogIconCache")
            .field("loaded", &self.0.is_some())
            .finish()
    }
}

/// Interactive state for the Home workspace content (sidebar + main Home scroll and Projects).
#[derive(Debug, Default)]
pub struct HomeWorkspaceState {
    pub sidebar_scroll: CapCutScrollState,
    pub main_scroll: CapCutScrollState,
    pub sticky_create_banner: StickyCreateBannerState,
    pub create_banner_textures: CreateBannerTextureCache,
    pub promo_carousel: PromoCarouselState,
    pub projects_root: String,
    pub saved_projects: Vec<timeline::SavedProjectSummary>,
    pub trashed_projects: Vec<timeline::SavedProjectSummary>,
    pub trash_synced: bool,
    trash_sync_rx: Option<std::sync::mpsc::Receiver<Vec<timeline::SavedProjectSummary>>>,
    pub project_cover_textures: ProjectCoverTextureCache,
    pub project_ctx_menu: Option<HomeProjectContextMenu>,
    pub multi_ctx_menu: Option<Pos2>,
    pub selected_project_ids: std::collections::HashSet<String>,
    pub marquee_select: HomeMarqueeSelectState,
    pub pending_move_to_trash: Option<PendingMoveToTrash>,
    pub alert_dialog_icon: AlertDialogIconCache,
    pub renaming_project_id: Option<String>,
    pub rename_project_draft: String,
    pub rename_project_focus_req: bool,
    /// CapCut `10.1.0.4336` centered top white pill toast (`(message, shown_at_secs)` — e.g. `"Saved to project"`).
    pub home_toast: Option<(String, f64)>,
    pub project_search_open: bool,
    pub project_search_focus_req: bool,
    pub project_search_query: String,
    pub project_list_mode: bool,
    pub project_view_menu_open: bool,
    pub project_sort_asc: bool,
    pub trash_window_open: bool,
    pub trash_window_pos: Option<Pos2>,
    pub trash_list_mode: bool,
    pub trash_mode_menu_open: bool,
    pub trash_dwm_hwnd: isize,
    pub invite_modal_open: bool,
    pub invite_copied_until: Option<f64>,
}

impl HomeWorkspaceState {
    /// Seeds pre-loaded saved projects from `StartupPrewarm` without touching disk on Frame 1.
    pub fn seed_saved_projects(
        &mut self,
        projects_root: String,
        saved_projects: Vec<timeline::SavedProjectSummary>,
    ) {
        self.projects_root = projects_root;
        self.saved_projects = saved_projects;
        self.trash_synced = false;
    }

    /// Launches a single background thread to purge expired Trash items (> 30 days) and load
    /// remaining trashed projects without blocking Home cold startup.
    pub fn spawn_async_trash_sync(&mut self, ctx: &egui::Context) {
        let root = self.projects_root.clone();
        if root.is_empty() {
            self.trash_synced = true;
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.trash_sync_rx = Some(rx);
        let ctx_bg = ctx.clone();
        let _ = std::thread::Builder::new()
            .name("alur-home-trash-sync".to_owned())
            .spawn(move || {
                let trashed =
                    timeline::purge_and_list_trashed_projects(&root, timeline::now_unix_us());
                let _ = tx.send(trashed);
                ctx_bg.request_repaint();
            });
    }

    /// Polls any pending background Trash sync result and async cover thumbnail uploads.
    pub fn poll_background_sync(&mut self, ctx: &egui::Context) {
        if let Some(ref rx) = self.trash_sync_rx {
            match rx.try_recv() {
                Ok(trashed) => {
                    self.trashed_projects = trashed;
                    self.trash_synced = true;
                    self.trash_sync_rx = None;
                    let valid: std::collections::HashSet<&str> = self
                        .saved_projects
                        .iter()
                        .chain(self.trashed_projects.iter())
                        .map(|p| p.draft_id.as_str())
                        .collect();
                    self.project_cover_textures.retain_ids(&valid);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.trash_synced = true;
                    self.trash_sync_rx = None;
                }
            }
        }
        self.project_cover_textures.poll_and_dispatch(ctx);
    }

    /// Reloads active & trashed projects from `projects_root` and prunes stale cover textures.
    pub fn refresh_projects(&mut self, projects_root: &str) {
        self.projects_root = projects_root.to_owned();
        self.saved_projects = timeline::list_saved_projects(projects_root);
        self.trashed_projects = timeline::list_trashed_projects(projects_root);
        self.trash_synced = true;
        self.trash_sync_rx = None;
        let valid: std::collections::HashSet<&str> = self
            .saved_projects
            .iter()
            .chain(self.trashed_projects.iter())
            .map(|p| p.draft_id.as_str())
            .collect();
        self.project_cover_textures.retain_ids(&valid);
        let active_ids: std::collections::HashSet<&str> = self
            .saved_projects
            .iter()
            .map(|p| p.draft_id.as_str())
            .collect();
        self.selected_project_ids
            .retain(|id| active_ids.contains(id.as_str()));
        if self.selected_project_ids.is_empty() {
            self.multi_ctx_menu = None;
        }
    }

    /// Clears active multi-select checkboxes, marquee drag, and multi-select context menu.
    pub fn clear_project_selection(&mut self) {
        self.selected_project_ids.clear();
        self.marquee_select.reset();
        self.multi_ctx_menu = None;
    }

    /// Triggers CapCut `10.1.0.4336`'s exact centered top white pill toast (`"Saved to project"`).
    pub fn show_toast(&mut self, msg: impl Into<String>, now: f64) {
        self.home_toast = Some((msg.into(), now));
    }

    /// Zero-allocation count of projects matching the current search query.
    #[must_use]
    pub fn visible_project_count(&self) -> usize {
        let q = self.project_search_query.trim();
        if q.is_empty() {
            return self.saved_projects.len();
        }
        let q_lower = q.to_ascii_lowercase();
        self.saved_projects
            .iter()
            .filter(|p| p.draft_name.to_ascii_lowercase().contains(&q_lower))
            .count()
    }

    /// Returns filtered & sorted copies of `saved_projects` respecting the live search box
    /// and `Last edited↓` / `Last edited↑` sort toggle.
    #[must_use]
    pub fn visible_projects(&self) -> Vec<timeline::SavedProjectSummary> {
        let q = self.project_search_query.trim().to_ascii_lowercase();
        let mut items: Vec<timeline::SavedProjectSummary> = self
            .saved_projects
            .iter()
            .filter(|p| q.is_empty() || p.draft_name.to_ascii_lowercase().contains(&q))
            .cloned()
            .collect();
        if self.project_sort_asc {
            items.sort_by(|a, b| {
                a.modified_at_us
                    .cmp(&b.modified_at_us)
                    .then_with(|| a.draft_name.cmp(&b.draft_name))
            });
        } else {
            items.sort_by(|a, b| {
                b.modified_at_us
                    .cmp(&a.modified_at_us)
                    .then_with(|| a.draft_name.cmp(&b.draft_name))
            });
        }
        items
    }
}

/// Embedded thumbnail textures for the bottom-left sidebar promotional banner carousel and
/// Invite modal hero artwork (slide 2 & Invite hero decode lazily on first view).
#[derive(Default)]
pub struct SuiteTextures {
    pub promo_banners: [Option<egui::TextureHandle>; 2],
    pub invite_pro_hero: Option<egui::TextureHandle>,
    lazy_embedded_enabled: bool,
    promo_2_attempted: bool,
    invite_hero_attempted: bool,
}

impl SuiteTextures {
    /// Seeds visible slide 1 from `StartupPrewarm` and enables lazy on-demand decoding of
    /// hidden slide 2 (`promo-banner-2.png`) and modal hero artwork (`invite-pro-hero.png`).
    pub fn from_startup_prewarm(promo_banner_1: Option<egui::TextureHandle>) -> Self {
        Self {
            promo_banners: [promo_banner_1, None],
            invite_pro_hero: None,
            lazy_embedded_enabled: true,
            promo_2_attempted: false,
            invite_hero_attempted: false,
        }
    }

    fn promo_banner(&mut self, ctx: &egui::Context, slide_idx: usize) -> Option<&egui::TextureHandle> {
        if slide_idx == 1 && self.lazy_embedded_enabled && !self.promo_2_attempted {
            self.promo_2_attempted = true;
            if self.promo_banners[1].is_none()
                && let Ok(icon) =
                    eframe::icon_data::from_png_bytes(include_bytes!("../assets/promo-banner-2.png"))
            {
                let img = ColorImage::from_rgba_unmultiplied(
                    [icon.width as usize, icon.height as usize],
                    &icon.rgba,
                );
                self.promo_banners[1] = Some(ctx.load_texture(
                    "alurstudio_promo_banner_2",
                    img,
                    TextureOptions::LINEAR,
                ));
            }
        }
        self.promo_banners.get(slide_idx).and_then(|t| t.as_ref())
    }

    fn invite_pro_hero_tex(&mut self, ctx: &egui::Context) -> Option<&egui::TextureHandle> {
        if self.lazy_embedded_enabled && !self.invite_hero_attempted {
            self.invite_hero_attempted = true;
            if self.invite_pro_hero.is_none()
                && let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!(
                    "../assets/invite-pro-hero.png"
                ))
            {
                let img = ColorImage::from_rgba_unmultiplied(
                    [icon.width as usize, icon.height as usize],
                    &icon.rgba,
                );
                self.invite_pro_hero = Some(ctx.load_texture(
                    "alurstudio_invite_pro_hero",
                    img,
                    TextureOptions::LINEAR,
                ));
            }
        }
        self.invite_pro_hero.as_ref()
    }
}

const CREATOR_GITHUB_URL: &str = "https://github.com/doaibu0000000";
const CREATOR_SPONSOR_URL: &str = "https://github.com/sponsors/doaibu0000000";

/// Renders the home workspace: left sidebar card, navigation items, footer widgets,
/// pinned `+ Create project` banner, and scrollable Home content (`Projects` grid/list).
#[allow(clippy::too_many_arguments)]
pub fn show_workspace(
    ui: &mut egui::Ui,
    account: &mut AccountSummary,
    active_nav: &mut SidebarNavItem,
    more_tools_expanded: &mut bool,
    promo_slide: &mut usize,
    home_state: &mut HomeWorkspaceState,
    suite_textures: &mut SuiteTextures,
    sidebar_icons: &mut SidebarIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    avatar: Option<&egui::TextureHandle>,
) -> HomeAction {
    home_state.poll_background_sync(ui.ctx());
    let area = ui.available_rect_before_wrap();
    sidebar_icons.ensure_scale(ui.ctx());
    let card_rect =
        show_sidebar_profile_card(ui, area, account, sidebar_icons, cleartype_text, avatar);
    let footer_top = show_sidebar_footer(
        ui,
        area,
        card_rect,
        promo_slide,
        &mut home_state.promo_carousel,
        &mut home_state.invite_modal_open,
        suite_textures,
        sidebar_icons,
        cleartype_text,
    );
    let main_dragging = home_state.main_scroll.is_pointer_dragging();
    show_sidebar_nav(
        ui,
        area,
        card_rect,
        footer_top,
        active_nav,
        more_tools_expanded,
        &mut home_state.sidebar_scroll,
        sidebar_icons,
        cleartype_text,
        main_dragging,
    );
    let action = show_main_home_content(ui, area, home_state, sidebar_icons, cleartype_text);
    if home_state.invite_modal_open {
        show_invite_pro_modal(ui, home_state, suite_textures, cleartype_text);
    }
    if home_state.trash_window_open {
        show_trash_window(ui, home_state, sidebar_icons, cleartype_text);
    }
    if home_state.pending_move_to_trash.is_some() {
        show_move_to_trash_confirm_modal(ui, home_state, cleartype_text);
    }
    show_home_toast_pill(ui, area, home_state, cleartype_text);
    // Dispatch any covers queued during Home/Trash painting onto parallel background workers.
    home_state.project_cover_textures.poll_and_dispatch(ui.ctx());
    action
}

#[allow(clippy::too_many_arguments)]
fn show_sidebar_nav(
    ui: &mut egui::Ui,
    area: Rect,
    card_rect: Rect,
    footer_top: f32,
    active_nav: &mut SidebarNavItem,
    more_tools_expanded: &mut bool,
    scroll: &mut CapCutScrollState,
    sidebar_icons: &mut SidebarIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    other_pane_dragging: bool,
) {
    sidebar_icons.ensure_scale(ui.ctx());
    let nav_top = (card_rect.max.y + 24.0).round();
    let nav_bottom = (footer_top - 19.0).max(nav_top + 40.0).round();
    let nav_viewport = Rect::from_min_max(
        Pos2::new(card_rect.min.x, nav_top),
        Pos2::new(card_rect.max.x, nav_bottom),
    );
    let viewport_h = nav_viewport.height();

    let item_h = 32.0;
    let item_gap = 12.0;
    let row_stride = item_h + item_gap; // 44.0 px exact CapCut row slot

    let mut content_h = (SidebarNavItem::ALL.len() as f32) * row_stride
        + 12.0 // divider 1 top offset (y = 100)
        + 48.0 // divider 1 -> Video Studio (header center at +31, items at +48)
        + (SidebarNavItem::AI_TOOLS.len() as f32) * row_stride
        + row_stride; // "More tools" row slot (44px)
    if *more_tools_expanded {
        content_h += (SidebarNavItem::MORE_TOOLS.len() as f32) * row_stride;
    }
    content_h += 12.0 // divider 2 top offset
        + 48.0 // divider 2 -> Library (header center at +31, items at +48)
        + (SidebarNavItem::MANAGEMENT.len() as f32) * row_stride
        + 16.0; // bottom breathing room

    let max_scroll = (content_h - viewport_h).max(0.0);
    let sb_track_rect = Rect::from_min_max(
        Pos2::new(nav_viewport.max.x - SCROLL_SB_TRACK_WIDTH, nav_viewport.min.y),
        nav_viewport.max,
    );
    let frame_input =
        CapCutScrollState::read_egui_input(ui, SIDEBAR_SCROLL_CONFIG, nav_viewport, true);
    let outcome = scroll.step_frame(
        SIDEBAR_SCROLL_CONFIG,
        nav_viewport,
        sb_track_rect,
        content_h,
        other_pane_dragging,
        frame_input,
    );
    if outcome.needs_repaint {
        ui.ctx().request_repaint();
    }
    let _ = outcome.sb_hovered;
    let allow_item_interact = outcome.allow_item_interact;

    // 6. Render clipped navigation list inside `nav_viewport`.
    ui.scope_builder(egui::UiBuilder::new().max_rect(nav_viewport), |ui| {
        ui.set_clip_rect(nav_viewport);
        let content_left = nav_viewport.min.x;
        let content_width = nav_viewport.width();
        let mut top = (nav_viewport.min.y - scroll.scroll_y).round();

        for item in SidebarNavItem::ALL {
            let item_rect = Rect::from_min_size(
                Pos2::new(content_left, top),
                Vec2::new(content_width, item_h),
            );
            paint_sidebar_nav_item(
                ui,
                area,
                item_rect,
                nav_viewport,
                allow_item_interact,
                item,
                active_nav,
                sidebar_icons,
                cleartype_text,
            );
            top += row_stride;
        }

        let divider_y = (top + 12.0).round();
        paint_crisp_rect(
            ui.painter(),
            Rect::from_min_size(
                Pos2::new(content_left, divider_y),
                Vec2::new(content_width, 1.0),
            ),
            Color32::from_rgba_unmultiplied(255, 255, 255, 31),
        );

        let header_y = (divider_y + 31.0).round();
        cleartype_text.paint_left_center(
            ui,
            Pos2::new(content_left, header_y),
            "Create with AI",
            11.0,
            Color32::from_rgb(148, 148, 148),
            sample_sidebar_bg_color(area, header_y),
        );

        top = (divider_y + 48.0).round();
        for item in SidebarNavItem::AI_TOOLS {
            let item_rect = Rect::from_min_size(
                Pos2::new(content_left, top),
                Vec2::new(content_width, item_h),
            );
            paint_sidebar_nav_item(
                ui,
                area,
                item_rect,
                nav_viewport,
                allow_item_interact,
                item,
                active_nav,
                sidebar_icons,
                cleartype_text,
            );
            top += row_stride;
        }

        let more_rect = Rect::from_min_size(
            Pos2::new(content_left, top),
            Vec2::new(content_width, item_h),
        );
        paint_expandable_row(
            ui,
            area,
            more_rect,
            nav_viewport,
            allow_item_interact,
            "sidebar_nav_more_tools",
            "More tools",
            more_tools_expanded,
            &sidebar_icons.more_tools_normal,
            &sidebar_icons.arrow_down,
            cleartype_text,
            226,
            12.0,
        );
        top += row_stride;

        if *more_tools_expanded {
            let sub_start_y = top;
            let sub_left = content_left + 32.0;
            let sub_width = content_width - 32.0;
            let sub_count = SidebarNavItem::MORE_TOOLS.len();
            let guide_h = if sub_count > 0 {
                ((sub_count - 1) as f32) * row_stride + item_h
            } else {
                0.0
            };
            let line_x = (content_left + 22.0).round();
            if guide_h > 0.0 {
                paint_crisp_rect(
                    ui.painter(),
                    Rect::from_min_size(Pos2::new(line_x, sub_start_y), Vec2::new(1.0, guide_h)),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 31),
                );
            }
            for item in SidebarNavItem::MORE_TOOLS {
                let sub_rect = Rect::from_min_size(
                    Pos2::new(sub_left, top),
                    Vec2::new(sub_width, item_h),
                );
                paint_sidebar_nav_item(
                    ui,
                    area,
                    sub_rect,
                    nav_viewport,
                    allow_item_interact,
                    item,
                    active_nav,
                    sidebar_icons,
                    cleartype_text,
                );
                top += row_stride;
            }
        }

        let mgmt_divider_y = (top + 12.0).round();
        paint_crisp_rect(
            ui.painter(),
            Rect::from_min_size(
                Pos2::new(content_left, mgmt_divider_y),
                Vec2::new(content_width, 1.0),
            ),
            Color32::from_rgba_unmultiplied(255, 255, 255, 31),
        );

        let mgmt_header_y = (mgmt_divider_y + 31.0).round();
        cleartype_text.paint_left_center(
            ui,
            Pos2::new(content_left, mgmt_header_y),
            "Management",
            11.0,
            Color32::from_rgb(148, 148, 148),
            sample_sidebar_bg_color(area, mgmt_header_y),
        );

        top = (mgmt_divider_y + 48.0).round();
        for item in SidebarNavItem::MANAGEMENT {
            let item_rect = Rect::from_min_size(
                Pos2::new(content_left, top),
                Vec2::new(content_width, item_h),
            );
            paint_sidebar_nav_item(
                ui,
                area,
                item_rect,
                nav_viewport,
                allow_item_interact,
                item,
                active_nav,
                sidebar_icons,
                cleartype_text,
            );
            top += row_stride;
        }
    });

    scroll.suppress_click = false;

    // 7. CapCut `ScrollBar_QMLTYPE_1` handle (`z: 0`, 6px pill, r=3, `#a0a0a0`, active opacity `0.75`).
    scroll.paint_scrollbar(ui, sb_track_rect, content_h);

    // 8. CapCut `HomePageTabControlX` top & bottom 16px `#121212` vertical fade masks (`z: 2`):
    // painted OVER both the scrolled nav items AND the scrollbar handle (matching CapCut's live
    // QQuickRectangle nodes `0x26ec15737f0` & `0x26ec1573bb0`: `#121212` <-> `#00121212`).
    // Hidden when `scroll_y == 0`; both visible whenever `scroll_y > 0`.
    if max_scroll > 0.5 && scroll.scroll_y > 0.5 {
        let fade_solid = Color32::from_rgb(18, 18, 18); // exact CapCut REA `#121212`
        let fade_clear = Color32::from_rgba_unmultiplied(18, 18, 18, 0); // exact CapCut REA `#00121212`
        let top_fade_rect = Rect::from_min_max(
            nav_viewport.min,
            Pos2::new(
                nav_viewport.max.x,
                (nav_viewport.min.y + SIDEBAR_FADE_MASK_HEIGHT).min(nav_viewport.max.y),
            ),
        );
        paint_vertical_fade(ui.painter(), top_fade_rect, fade_solid, fade_clear);

        let bot_fade_rect = Rect::from_min_max(
            Pos2::new(
                nav_viewport.min.x,
                (nav_viewport.max.y - SIDEBAR_FADE_MASK_HEIGHT).max(nav_viewport.min.y),
            ),
            nav_viewport.max,
        );
        paint_vertical_fade(ui.painter(), bot_fade_rect, fade_clear, fade_solid);
    }
}

/// Samples the top-teal-to-charcoal window background color at a given Y coordinate.
fn sample_sidebar_bg_color(area: Rect, y: f32) -> Color32 {
    let win_top = area.min.y - LayoutMetrics::HEADER_HEIGHT;
    let win_h = (area.max.y - win_top).max(1.0);
    let fade_top = area.min.y - 1.0;
    let fade_bot = (win_top + win_h * 0.59).max(fade_top + 1.0);
    let t = ((y - fade_top) / (fade_bot - fade_top)).clamp(0.0, 1.0);
    let top_col = rgb(Palette::BG_WINDOW);
    let bot_col = Color32::from_rgb(9, 9, 9);
    let lerp = |a: u8, b: u8| -> u8 { (a as f32 + (b as f32 - a as f32) * t).round() as u8 };
    Color32::from_rgb(
        lerp(top_col.r(), bot_col.r()),
        lerp(top_col.g(), bot_col.g()),
        lerp(top_col.b(), bot_col.b()),
    )
}

/// Paints a pixel-exact unfeathered axis-aligned rectangle (for razor-sharp 1px hairlines).
fn paint_crisp_rect(painter: &egui::Painter, rect: Rect, color: Color32) {
    let mut mesh = egui::Mesh::default();
    let idx = mesh.vertices.len() as u32;
    mesh.colored_vertex(rect.left_top(), color);
    mesh.colored_vertex(rect.right_top(), color);
    mesh.colored_vertex(rect.right_bottom(), color);
    mesh.colored_vertex(rect.left_bottom(), color);
    mesh.add_triangle(idx, idx + 1, idx + 2);
    mesh.add_triangle(idx, idx + 2, idx + 3);
    painter.add(egui::Shape::mesh(mesh));
}

fn paint_vertical_fade(painter: &egui::Painter, rect: Rect, top_col: Color32, bot_col: Color32) {
    let mut mesh = egui::Mesh::default();
    let idx = mesh.vertices.len() as u32;
    mesh.colored_vertex(rect.left_top(), top_col);
    mesh.colored_vertex(rect.right_top(), top_col);
    mesh.colored_vertex(rect.right_bottom(), bot_col);
    mesh.colored_vertex(rect.left_bottom(), bot_col);
    mesh.add_triangle(idx, idx + 1, idx + 2);
    mesh.add_triangle(idx, idx + 2, idx + 3);
    painter.add(egui::Shape::mesh(mesh));
}

fn blend_white_alpha(bg: Color32, alpha: u8) -> Color32 {
    let a = alpha as f32 / 255.0;
    let mix = |c: u8| (c as f32 * (1.0 - a) + 255.0 * a).round() as u8;
    Color32::from_rgb(mix(bg.r()), mix(bg.g()), mix(bg.b()))
}

#[allow(clippy::too_many_arguments)]
fn paint_expandable_row(
    ui: &mut egui::Ui,
    area: Rect,
    row_rect: Rect,
    clip_rect: Rect,
    allow_interact: bool,
    id_salt: &str,
    label: &str,
    expanded: &mut bool,
    icon_tex: &egui::TextureHandle,
    arrow_down_tex: &egui::TextureHandle,
    cleartype_text: &mut ClearTypeTextCache,
    normal_alpha: u8,
    font_size: f32,
) {
    let hit_rect = row_rect.intersect(clip_rect);
    let (hovered, clicked) = if allow_interact && hit_rect.is_positive() {
        let resp = ui.interact(hit_rect, egui::Id::NULL.with(id_salt), Sense::click());
        (resp.hovered(), resp.clicked())
    } else {
        (false, false)
    };
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter().rect_filled(
            row_rect,
            CornerRadius::same(6),
            Color32::from_rgba_unmultiplied(255, 255, 255, 15),
        );
    }
    let icon_rect = Rect::from_min_size(
        Pos2::new((row_rect.min.x + 8.0).round(), (row_rect.center().y - 8.0).round()),
        Vec2::splat(16.0),
    );
    let icon_tint = if hovered {
        Color32::WHITE
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, normal_alpha)
    };
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    ui.painter().image(icon_tex.id(), icon_rect, uv, icon_tint);

    let text_fg = if hovered {
        Color32::from_rgb(224, 224, 224)
    } else {
        Color32::from_rgb(204, 204, 204)
    };
    let base_bg = sample_sidebar_bg_color(area, row_rect.center().y);
    let text_bg = if hovered {
        blend_white_alpha(base_bg, 15)
    } else {
        base_bg
    };
    cleartype_text.paint_left_center(
        ui,
        Pos2::new((row_rect.min.x + 34.0).round(), row_rect.center().y.round()),
        label,
        font_size,
        text_fg,
        text_bg,
    );
    if clicked {
        *expanded = !*expanded;
    }

    // Exact CapCut `:/HomeScene/resources/new_ui/arrow_down.svg` (12×12 rounded triangle,
    // `fill-opacity="0.2"` -> alpha 51; vertically mirrored when expanded).
    let caret_rect = Rect::from_min_size(
        Pos2::new(
            (row_rect.max.x - 22.0).round(),
            (row_rect.center().y - 6.0).round(),
        ),
        Vec2::splat(12.0),
    );
    let caret_uv = if *expanded {
        Rect::from_min_max(Pos2::new(0.0, 1.0), Pos2::new(1.0, 0.0))
    } else {
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))
    };
    ui.painter().image(
        arrow_down_tex.id(),
        caret_rect,
        caret_uv,
        Color32::from_rgba_unmultiplied(255, 255, 255, 51),
    );
}

/// Renders the pinned bottom sidebar footer ("Gabung Komunitas" button + CapCut REA auto-rolling
/// `CommonCarouselBanner` with pause-on-hover, `<`/`>` frosted hover buttons, and `#00C1CD` dots).
/// Returns the top Y coordinate of the footer block so the scrollable nav stays above it.
#[allow(clippy::too_many_arguments)]
fn show_sidebar_footer(
    ui: &mut egui::Ui,
    area: Rect,
    card_rect: Rect,
    promo_slide: &mut usize,
    promo_carousel: &mut PromoCarouselState,
    invite_modal_open: &mut bool,
    suite_textures: &mut SuiteTextures,
    sidebar_icons: &SidebarIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) -> f32 {
    let invite_h = 40.0;
    let footer_gap = 8.0;
    let banner_h = 80.0;
    let bottom_pad = 20.0;
    let footer_top = (area.max.y - bottom_pad - banner_h - footer_gap - invite_h).round();

    // 1. "Gabung Komunitas" bordered card matching CapCut REA `icon_fission_tab.svg` (18×18 @ +14,+11),
    // DirectWrite `#fafafa` 12px Medium text at +40, and 1px `#171717` border (radius 4).
    let invite_rect = Rect::from_min_size(
        Pos2::new(card_rect.min.x, footer_top),
        Vec2::new(card_rect.width(), invite_h),
    );
    let invite_resp = ui.interact(
        invite_rect,
        egui::Id::NULL.with("sidebar_invite_friends"),
        Sense::click(),
    );
    let invite_bg = if invite_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        Color32::from_rgb(16, 26, 28)
    } else {
        Color32::from_rgb(9, 9, 9)
    };
    ui.painter().rect(
        invite_rect,
        CornerRadius::same(4),
        invite_bg,
        Stroke::new(1.0, Color32::from_rgb(23, 23, 23)),
        egui::StrokeKind::Inside,
    );
    let icon_rect = Rect::from_min_size(
        Pos2::new(
            (invite_rect.min.x + 14.0).round(),
            (invite_rect.min.y + 11.0).round(),
        ),
        Vec2::splat(18.0),
    );
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    ui.painter().image(
        sidebar_icons.invite_friends.id(),
        icon_rect,
        uv,
        Color32::from_rgba_unmultiplied(255, 255, 255, 230), // exact CapCut fill-opacity=0.9
    );
    cleartype_text.paint_left_center(
        ui,
        Pos2::new(
            (invite_rect.min.x + 40.0).round(),
            invite_rect.center().y.round(),
        ),
        "Gabung Komunitas",
        12.0,
        Color32::from_rgb(250, 250, 250), // exact CapCut REA `#fafafa`
        invite_bg,
    );
    if invite_resp.clicked() {
        *invite_modal_open = true;
    }

    // 2. Exact CapCut REA `CommonCarouselBanner.qml` (`180×80`, `r=8`, `5000ms` auto-roll,
    //    pause-on-hover + `btn_banner_left.svg`/`btn_banner_right.svg` hover arrows + `#00C1CD` dots).
    let banner_rect = Rect::from_min_size(
        Pos2::new(card_rect.min.x, (invite_rect.max.y + footer_gap).round()),
        Vec2::new(card_rect.width(), banner_h),
    );
    let slide_count = 2usize;
    *promo_slide %= slide_count;

    let now = ui.input(|i| i.time);
    let pointer_in_banner = ui
        .input(|i| i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()))
        .is_some_and(|p| banner_rect.contains(p));

    let (anim_eased, next_wakeup) =
        promo_carousel.step(promo_slide, slide_count, now, pointer_in_banner);
    if let Some(delay) = next_wakeup {
        if delay <= 0.0 {
            ui.ctx().request_repaint();
        } else {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(delay));
        }
    }

    // Paint sliding/static bespoke copyright-free banner cards clipped to `banner_rect` (`r = 8`).
    let clipped = ui.painter().with_clip_rect(banner_rect);
    let cur_slide = *promo_slide;
    if anim_eased < 0.999 && promo_carousel.prev_slide != cur_slide {
        let dir = promo_carousel.slide_dir;
        let w = banner_rect.width();
        let out_rect = banner_rect.translate(Vec2::new(-dir * anim_eased * w, 0.0));
        let in_rect = banner_rect.translate(Vec2::new(dir * (1.0 - anim_eased) * w, 0.0));
        paint_promo_banner_slide(
            ui.ctx(),
            &clipped,
            out_rect,
            promo_carousel.prev_slide,
            suite_textures,
        );
        paint_promo_banner_slide(ui.ctx(), &clipped, in_rect, cur_slide, suite_textures);
    } else {
        paint_promo_banner_slide(ui.ctx(), &clipped, banner_rect, cur_slide, suite_textures);
    }
    // Crisp `r = 8` corner cutouts in sidebar background `#090909` so sliding seams stay rounded.
    paint_rounded_corner_cutouts(
        ui.painter(),
        banner_rect,
        8.0,
        sample_sidebar_bg_color(area, banner_rect.center().y),
    );

    // Interactive hover arrows (`14×24`, `leftMargin/rightMargin: 4`, `opacity: 0.9` while hovered).
    let left_btn_rect = Rect::from_min_size(
        Pos2::new(
            (banner_rect.min.x + 4.0).round(),
            (banner_rect.center().y - 12.0).round(),
        ),
        Vec2::new(14.0, 24.0),
    );
    let right_btn_rect = Rect::from_min_size(
        Pos2::new(
            (banner_rect.max.x - 4.0 - 14.0).round(),
            (banner_rect.center().y - 12.0).round(),
        ),
        Vec2::new(14.0, 24.0),
    );

    let mut sub_clicked = false;
    if pointer_in_banner {
        let left_resp = ui.interact(
            left_btn_rect,
            egui::Id::NULL.with("sidebar_promo_prev"),
            Sense::click(),
        );
        let right_resp = ui.interact(
            right_btn_rect,
            egui::Id::NULL.with("sidebar_promo_next"),
            Sense::click(),
        );
        let left_tint = if left_resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 230) // exact CapCut `opacity: 0.9`
        };
        let right_tint = if right_resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 230)
        };
        ui.painter()
            .image(sidebar_icons.banner_left.id(), left_btn_rect, uv, left_tint);
        ui.painter()
            .image(sidebar_icons.banner_right.id(), right_btn_rect, uv, right_tint);

        if left_resp.clicked() {
            let target = if *promo_slide == 0 {
                slide_count - 1
            } else {
                *promo_slide - 1
            };
            promo_carousel.jump_to(promo_slide, target, -1.0, now);
            ui.ctx().request_repaint();
            sub_clicked = true;
        } else if right_resp.clicked() {
            let target = (*promo_slide + 1) % slide_count;
            promo_carousel.jump_to(promo_slide, target, 1.0, now);
            ui.ctx().request_repaint();
            sub_clicked = true;
        }
    }

    // Exact CapCut `PageIndicator` (`4×4` circles, `spacing: 4`, `bottomMargin: 5`, active `#00C1CD`).
    let dot_y = (banner_rect.max.y - 7.0).round();
    for i in 0..slide_count {
        let dx = if i == 0 { -4.0 } else { 4.0 };
        let dot_center = Pos2::new((banner_rect.center().x + dx).round(), dot_y);
        let dot_hit = Rect::from_center_size(dot_center, Vec2::splat(8.0));
        let dot_resp = ui.interact(
            dot_hit,
            egui::Id::NULL.with(("sidebar_promo_dot", i)),
            Sense::click(),
        );
        let dot_color = if *promo_slide == i {
            Color32::from_rgb(0x00, 0xC1, 0xCD) // exact CapCut `activeIndicatorColor: "#00C1CD"`
        } else {
            Color32::from_rgba_unmultiplied(250, 250, 250, 72)
        };
        ui.painter().circle_filled(dot_center, 2.0, dot_color);
        if dot_resp.clicked() {
            let dir = if i > *promo_slide { 1.0 } else { -1.0 };
            promo_carousel.jump_to(promo_slide, i, dir, now);
            ui.ctx().request_repaint();
            sub_clicked = true;
        }
    }

    // Clicking the main banner body (outside arrows/dots) opens the next slide cleanly.
    let banner_resp = ui.interact(
        banner_rect,
        egui::Id::NULL.with("sidebar_promo_banner"),
        Sense::click(),
    );
    if pointer_in_banner || banner_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if banner_resp.clicked() && !sub_clicked {
        let target = (*promo_slide + 1) % slide_count;
        promo_carousel.jump_to(promo_slide, target, 1.0, now);
        ui.ctx().request_repaint();
    }

    footer_top
}

fn paint_promo_banner_slide(
    ctx: &egui::Context,
    painter: &egui::Painter,
    rect: Rect,
    slide_idx: usize,
    suite_textures: &mut SuiteTextures,
) {
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    if let Some(tex) = suite_textures.promo_banner(ctx, slide_idx) {
        painter.image(tex.id(), rect, uv, Color32::WHITE);
    } else if slide_idx == 0 {
        paint_rounded_gradient_card(
            painter,
            rect,
            0.0,
            Color32::from_rgb(11, 130, 242),
            Color32::from_rgb(99, 230, 255),
            Color32::from_rgb(8, 114, 224),
            Color32::from_rgb(76, 214, 248),
        );
    } else {
        paint_rounded_gradient_card(
            painter,
            rect,
            0.0,
            Color32::from_rgb(0, 138, 212),
            Color32::from_rgb(0, 184, 226),
            Color32::from_rgb(0, 122, 194),
            Color32::from_rgb(0, 168, 214),
        );
    }

    // Crisp CapCut `CommonCarouselBanner.qml` bottom-left typography (`leftMargin: 9, bottomMargin: 10`)
    let (title, subtitle, title_col, sub_col) = if slide_idx == 0 {
        (
            "Alur Audio",
            "Studio AI. More voices",
            Color32::from_rgb(220, 248, 255),
            Color32::from_rgb(226, 244, 255),
        )
    } else {
        (
            "AlurStudio",
            "Smart edit flow",
            Color32::from_rgb(44, 248, 255),
            Color32::from_rgb(138, 244, 255),
        )
    };
    let text_x = (rect.min.x + 9.0).round();
    let title_y = (rect.max.y - 31.0).round();
    let sub_y = (rect.max.y - 17.5).round();
    let shadow = Color32::from_rgba_unmultiplied(0, 38, 76, 85);

    painter.text(
        Pos2::new(text_x, title_y + 1.0),
        Align2::LEFT_CENTER,
        title,
        FontId::new(14.5, FontFamily::Name(HERO_FONT_FAMILY.into())),
        shadow,
    );
    painter.text(
        Pos2::new(text_x, title_y),
        Align2::LEFT_CENTER,
        title,
        FontId::new(14.5, FontFamily::Name(HERO_FONT_FAMILY.into())),
        title_col,
    );
    painter.text(
        Pos2::new(text_x, sub_y),
        Align2::LEFT_CENTER,
        subtitle,
        FontId::new(9.5, FontFamily::Name(BODY_FONT_FAMILY.into())),
        sub_col,
    );
}

/// Paints 4 crisp anti-aliased corner cutout wedges outside `radius` so clipped images and
/// sliding carousel frames retain smooth rounded corners matching CapCut's `EMRoundedImage`.
fn paint_rounded_corner_cutouts(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    outer_bg: Color32,
) {
    let r = radius.min(rect.width() * 0.5).min(rect.height() * 0.5);
    let steps = 8usize;
    let corners = [
        (
            Pos2::new(rect.min.x, rect.min.y),
            Pos2::new(rect.min.x + r, rect.min.y + r),
            std::f32::consts::PI,
            std::f32::consts::PI * 1.5,
        ),
        (
            Pos2::new(rect.max.x, rect.min.y),
            Pos2::new(rect.max.x - r, rect.min.y + r),
            std::f32::consts::PI * 1.5,
            std::f32::consts::TAU,
        ),
        (
            Pos2::new(rect.max.x, rect.max.y),
            Pos2::new(rect.max.x - r, rect.max.y - r),
            0.0,
            std::f32::consts::FRAC_PI_2,
        ),
        (
            Pos2::new(rect.min.x, rect.max.y),
            Pos2::new(rect.min.x + r, rect.max.y - r),
            std::f32::consts::FRAC_PI_2,
            std::f32::consts::PI,
        ),
    ];
    let mut mesh = egui::Mesh::default();
    for (outer, center, a0, a1) in corners {
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(outer, outer_bg);
        for s in 0..=steps {
            let a = a0 + (a1 - a0) * (s as f32 / steps as f32);
            let p = Pos2::new(center.x + r * a.cos(), center.y + r * a.sin());
            mesh.colored_vertex(p, outer_bg);
        }
        for s in 0..steps as u32 {
            mesh.add_triangle(base, base + 1 + s, base + 2 + s);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

fn paint_rounded_gradient_card(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    tl: Color32,
    tr: Color32,
    bl: Color32,
    br: Color32,
) {
    let r = radius.min(rect.width() * 0.5).min(rect.height() * 0.5);
    let corner_centers = [
        (Pos2::new(rect.max.x - r, rect.max.y - r), 0.0_f32, std::f32::consts::FRAC_PI_2),
        (Pos2::new(rect.min.x + r, rect.max.y - r), std::f32::consts::FRAC_PI_2, std::f32::consts::PI),
        (Pos2::new(rect.min.x + r, rect.min.y + r), std::f32::consts::PI, std::f32::consts::PI * 1.5),
        (Pos2::new(rect.max.x - r, rect.min.y + r), std::f32::consts::PI * 1.5, std::f32::consts::TAU),
    ];
    let steps = 6;
    let mut ring = Vec::with_capacity(4 * (steps + 1));
    for (c, a0, a1) in corner_centers {
        for s in 0..=steps {
            let t = s as f32 / steps as f32;
            let a = a0 + (a1 - a0) * t;
            ring.push(Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()));
        }
    }

    let sample = |p: Pos2| -> Color32 {
        let tx = ((p.x - rect.min.x) / rect.width().max(1.0)).clamp(0.0, 1.0);
        let ty = ((p.y - rect.min.y) / rect.height().max(1.0)).clamp(0.0, 1.0);
        let lerp_u8 = |a: u8, b: u8, t: f32| -> f32 { a as f32 + (b as f32 - a as f32) * t };
        let top_r = lerp_u8(tl.r(), tr.r(), tx);
        let top_g = lerp_u8(tl.g(), tr.g(), tx);
        let top_b = lerp_u8(tl.b(), tr.b(), tx);
        let bot_r = lerp_u8(bl.r(), br.r(), tx);
        let bot_g = lerp_u8(bl.g(), br.g(), tx);
        let bot_b = lerp_u8(bl.b(), br.b(), tx);
        Color32::from_rgb(
            (top_r + (bot_r - top_r) * ty).round() as u8,
            (top_g + (bot_g - top_g) * ty).round() as u8,
            (top_b + (bot_b - top_b) * ty).round() as u8,
        )
    };

    let mut mesh = egui::Mesh::default();
    let center = rect.center();
    mesh.colored_vertex(center, sample(center));
    for &p in &ring {
        mesh.colored_vertex(p, sample(p));
    }
    let n = ring.len() as u32;
    for i in 0..n {
        let next = (i + 1) % n;
        mesh.add_triangle(0, 1 + i, 1 + next);
    }
    painter.add(egui::Shape::mesh(mesh));
}

#[allow(clippy::too_many_arguments)]
fn paint_sidebar_nav_item(
    ui: &mut egui::Ui,
    area: Rect,
    item_rect: Rect,
    clip_rect: Rect,
    allow_interact: bool,
    item: SidebarNavItem,
    active_nav: &mut SidebarNavItem,
    sidebar_icons: &SidebarIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let hit_rect = item_rect.intersect(clip_rect);
    let (hovered, clicked) = if allow_interact && hit_rect.is_positive() {
        let resp = ui.interact(
            hit_rect,
            egui::Id::NULL.with(("sidebar_nav", item.label())),
            Sense::click(),
        );
        (resp.hovered(), resp.clicked())
    } else {
        (false, false)
    };
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let is_active = *active_nav == item;
    if is_active || hovered {
        ui.painter().rect_filled(
            item_rect,
            CornerRadius::same(6),
            Color32::from_rgba_unmultiplied(255, 255, 255, 15),
        );
    }

    let text_fg = if is_active || hovered {
        Color32::from_rgb(224, 224, 224) // `#e0e0e0`
    } else {
        Color32::from_rgb(204, 204, 204) // `#cccccc`
    };
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

    let icon_rect = Rect::from_min_size(
        Pos2::new((item_rect.min.x + 8.0).round(), (item_rect.center().y - 8.0).round()),
        Vec2::splat(16.0),
    );
    let (tex, alpha) = match item {
        SidebarNavItem::Home => (
            if is_active {
                &sidebar_icons.home_selected
            } else {
                &sidebar_icons.home_normal
            },
            if is_active || hovered { 255 } else { 226 },
        ),
        SidebarNavItem::Templates => (
            if is_active {
                &sidebar_icons.templates_selected
            } else {
                &sidebar_icons.templates_normal
            },
            if is_active || hovered { 255 } else { 226 },
        ),
        SidebarNavItem::VideoStudio => (
            if is_active {
                &sidebar_icons.video_studio_selected
            } else {
                &sidebar_icons.video_studio_normal
            },
            if is_active || hovered { 255 } else { 226 },
        ),
        SidebarNavItem::DesignStudio => (
            if is_active {
                &sidebar_icons.design_studio_selected
            } else {
                &sidebar_icons.design_studio_normal
            },
            if is_active || hovered { 255 } else { 226 },
        ),
        SidebarNavItem::CreateWithAi => (
            &sidebar_icons.create_with_ai,
            if is_active {
                255
            } else if hovered {
                236
            } else {
                214
            },
        ),
        SidebarNavItem::MarketingTools => (
            &sidebar_icons.marketing_tools,
            if is_active {
                255
            } else if hovered {
                236
            } else {
                214
            },
        ),
        SidebarNavItem::Library => (
            if is_active {
                &sidebar_icons.library_selected
            } else {
                &sidebar_icons.library_normal
            },
            if is_active { 255 } else { 226 },
        ),
    };
    let tint = Color32::from_rgba_unmultiplied(255, 255, 255, alpha);
    ui.painter().image(tex.id(), icon_rect, uv, tint);
    let text_left = (item_rect.min.x + 34.0).round();

    let base_bg = sample_sidebar_bg_color(area, item_rect.center().y);
    let text_bg = if is_active || hovered {
        blend_white_alpha(base_bg, 15)
    } else {
        base_bg
    };
    cleartype_text.paint_left_center(
        ui,
        Pos2::new(text_left, item_rect.center().y.round()),
        item.label(),
        12.0,
        text_fg,
        text_bg,
    );

    if clicked {
        *active_nav = item;
    }
}

#[allow(clippy::too_many_arguments)]
fn show_sidebar_profile_card(
    ui: &mut egui::Ui,
    area: Rect,
    account: &mut AccountSummary,
    sidebar_icons: &SidebarIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    avatar: Option<&egui::TextureHandle>,
) -> Rect {
    let left = (area.min.x + LayoutMetrics::SIDEBAR_CARD_LEFT_PADDING).round();
    // Exact CapCut `absY = 44` (`HEADER_HEIGHT = 42` + 2px top breathing offset).
    let top = (area.min.y + 2.0).round();
    let card_rect = Rect::from_min_size(
        Pos2::new(left, top),
        Vec2::new(
            LayoutMetrics::SIDEBAR_CARD_WIDTH,
            LayoutMetrics::SIDEBAR_CARD_HEIGHT,
        ),
    );

    let header_height = 48.0; // Exact CapCut REA: card absY=44, body absY=92 (48px header + 92px body)
    let header_rect = Rect::from_min_max(
        card_rect.min,
        Pos2::new(card_rect.max.x, card_rect.min.y + header_height),
    );
    let body_rect = Rect::from_min_max(
        Pos2::new(card_rect.min.x, header_rect.max.y),
        card_rect.max,
    );

    let header_bg = rgb(Palette::CARD_HEADER_BG);
    let body_bg = rgb(Palette::CARD_BODY_BG);
    let painter = ui.painter();
    painter.rect_filled(
        header_rect,
        CornerRadius {
            nw: 8,
            ne: 8,
            sw: 0,
            se: 0,
        },
        header_bg,
    );
    painter.rect_filled(
        body_rect,
        CornerRadius {
            nw: 0,
            ne: 0,
            sw: 8,
            se: 8,
        },
        body_bg,
    );

    // Upper section: 32×32 circular avatar, display name + subtitle, and 24×24 switch circle.
    let avatar_radius = 16.0;
    let avatar_center = Pos2::new(
        (header_rect.min.x + 10.0 + avatar_radius).round(),
        header_rect.center().y.round(),
    );
    if let Some(tex) = avatar {
        let avatar_rect = Rect::from_center_size(avatar_center, Vec2::splat(avatar_radius * 2.0));
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        painter.image(tex.id(), avatar_rect, uv, Color32::WHITE);
    } else {
        icons::draw_fallback_avatar(painter, avatar_center, avatar_radius);
    }

    // Exact CapCut REA specs for profile header rendered via DirectWrite NATURAL_SYMMETRIC:
    // - Name: `#e0e0e0`, 11px Medium (`weight: 500`), `x = card_left + 50`
    // - Subtitle: `#949494`, 10.5px Regular (`weight: 400`, fits cleanly in 92px before switch btn)
    let text_left = (card_rect.min.x + 50.0).round();
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(text_left, (header_rect.min.y + 15.5).round()),
        &account.display_name,
        11.0,
        CtWeight::Medium,
        Color32::from_rgb(224, 224, 224),
        header_bg,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(text_left, (header_rect.min.y + 32.5).round()),
        &account.user_id,
        10.3,
        CtWeight::Regular,
        Color32::from_rgb(148, 148, 148),
        header_bg,
    );

    let switch_radius = 12.0;
    let switch_center = Pos2::new(
        (header_rect.max.x - 10.0 - switch_radius).round(),
        header_rect.center().y.round(),
    );
    let switch_rect = Rect::from_center_size(switch_center, Vec2::splat(switch_radius * 2.0));
    let switch_resp = ui.interact(
        switch_rect,
        egui::Id::NULL.with("sidebar_switch_account_btn"),
        Sense::click(),
    );
    if switch_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let switch_fill = if switch_resp.hovered() {
        Color32::from_rgb(74, 76, 80)
    } else {
        rgb(Palette::CARD_SWITCH_BG)
    };
    ui.painter()
        .circle_filled(switch_center, switch_radius, switch_fill);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    ui.painter().image(
        sidebar_icons.switch_edition.id(),
        switch_rect,
        uv,
        Color32::from_rgb(224, 226, 228),
    );
    if switch_resp.clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(CREATOR_GITHUB_URL));
    }

    // Lower section: CapCut REA `ultra_subscribed.svg` (18×18 @ body_y+6 for crisp 4-point star
    // cutout + bottom-right white checkmark), holographic Ultra gradient tier label (12px CapCut
    // Medium `#EFAEFF -> #43E0FF -> #A7FFA1`), 2-line description (10px CapCut Regular `#949494`,
    // line-height 12px), and 24px action buttons (r=6).
    let pad_x = 10.0;
    let content_left = (body_rect.min.x + pad_x).round();
    let diamond_rect = Rect::from_min_size(
        Pos2::new(content_left - 1.0, (body_rect.min.y + 6.0).round()),
        Vec2::splat(18.0),
    );
    ui.painter()
        .image(sidebar_icons.pro_diamond.id(), diamond_rect, uv, Color32::WHITE);

    cleartype_text.paint_left_center_ultra(
        ui,
        Pos2::new((content_left + 19.0).round(), (body_rect.min.y + 15.0).round()),
        &account.plan_label,
        12.0,
        CtWeight::Medium,
        body_bg,
    );

    cleartype_text.paint_wrapped_top_left(
        ui,
        Pos2::new(content_left, (body_rect.min.y + 25.0).round()),
        body_rect.width() - pad_x * 2.0,
        12.0,
        &account.status_message,
        10.0,
        CtWeight::Regular,
        Color32::from_rgb(148, 148, 148),
        body_bg,
    );

    let btn_row_rect = Rect::from_min_max(
        Pos2::new(content_left, (body_rect.max.y - 10.0 - 24.0).round()),
        Pos2::new(
            (body_rect.max.x - pad_x).round(),
            (body_rect.max.y - 10.0).round(),
        ),
    );
    let btn_gap = 6.0;
    let half_w = ((btn_row_rect.width() - btn_gap) * 0.5).floor();
    let follow_rect = Rect::from_min_max(
        btn_row_rect.min,
        Pos2::new(btn_row_rect.min.x + half_w, btn_row_rect.max.y),
    );
    let sponsor_rect = Rect::from_min_max(
        Pos2::new(follow_rect.max.x + btn_gap, btn_row_rect.min.y),
        btn_row_rect.max,
    );

    let btn_text_color = Color32::from_rgb(224, 224, 224); // exact CapCut `#e0e0e0`
    let (follow_resp, follow_bg) =
        paint_sidebar_action_button(ui, follow_rect, "sidebar_follow_btn");
    cleartype_text.paint_center_w(
        ui,
        follow_rect.center(),
        account.follow_label(),
        11.0,
        CtWeight::Medium,
        btn_text_color,
        follow_bg,
    );
    if follow_resp.clicked() {
        account.toggle_follow();
    }

    let (sponsor_resp, sponsor_bg) =
        paint_sidebar_action_button(ui, sponsor_rect, "sidebar_sponsor_btn");
    let sponsor_text_w = cleartype_text.measure_width(
        ui,
        &account.sponsor_label,
        11.0,
        CtWeight::Medium,
        btn_text_color,
        sponsor_bg,
    );
    let heart_w = 10.0;
    let icon_gap = 5.0;
    let content_w = heart_w + icon_gap + sponsor_text_w;
    let start_x = (sponsor_rect.center().x - content_w * 0.5).round();
    let heart_center = Pos2::new(start_x + heart_w * 0.5, sponsor_rect.center().y.round());
    icons::draw_heart_outline_icon(
        ui.painter(),
        heart_center,
        Color32::from_rgb(219, 97, 162),
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new((start_x + heart_w + icon_gap).round(), sponsor_rect.center().y.round()),
        &account.sponsor_label,
        11.0,
        CtWeight::Medium,
        btn_text_color,
        sponsor_bg,
    );
    if sponsor_resp.clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(CREATOR_SPONSOR_URL));
    }
    card_rect
}

fn paint_sidebar_action_button(
    ui: &mut egui::Ui,
    rect: Rect,
    id_key: &str,
) -> (Response, Color32) {
    let resp = ui.interact(rect, egui::Id::NULL.with(id_key), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let fill = if resp.hovered() {
        rgb(Palette::CARD_BUTTON_HOVER_BG)
    } else {
        rgb(Palette::CARD_BUTTON_BG)
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(6), fill);
    (resp, fill)
}

/// Paints CapCut's `+ Create project` banner (either the `144px` scrolling hero banner or
/// the `88px` sticky compact overlay `startProjectHover`) matching `HomePageOpenProjectNewUI.qml`:
/// - Idle (`noHoverColor`): `LVColor.Alpha10B` (`#1A000000`, `0.89804x`) over stretched cyan sheen
/// - Hover (`hoverColor`): `"transparent"` (full `1.000x` vivid cyan sheen) + `PointingHand`
/// - Pressed (`onClicked`): returns to `LVColor.Alpha10B` (`#1A000000`) tactile press shade
/// - Border: `1px` `LVColor.White0A` (`#14FAFAFA`) around smooth SDF `r = 8` rounded corners
/// - Lockup: `btn_startproject.svg` (`36×36` / `26×26`, `#0D0D0D @ 0.90`) + `12px` gap +
///   DirectWrite ClearType Bold (`700`) `"Create project"` (`24px` / `18px`, `#0D0D0D`).
#[allow(clippy::too_many_arguments)]
fn paint_create_project_banner(
    ui: &mut egui::Ui,
    banner_rect: Rect,
    clip_rect: Rect,
    allow_interact: bool,
    id_salt: &str,
    is_sticky: bool,
    banner_textures: &mut CreateBannerTextureCache,
    cleartype_text: &mut ClearTypeTextCache,
    icon_tex: &egui::TextureHandle,
    icon_size: f32,
    font_size: f32,
    alpha: f32,
) -> bool {
    let alpha = alpha.clamp(0.0, 1.0);
    if alpha <= 0.005 {
        return false;
    }
    let hit_rect = banner_rect.intersect(clip_rect);
    let (hovered, pressed, clicked) = if allow_interact && hit_rect.is_positive() {
        let resp = ui.interact(
            hit_rect,
            egui::Id::NULL.with(id_salt),
            Sense::click(),
        );
        (resp.hovered(), resp.is_pointer_button_down_on(), resp.clicked())
    } else {
        (false, false, false)
    };
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let is_bright = hovered && !pressed;
    let banner_tex =
        banner_textures.get_or_build(ui.ctx(), is_sticky, banner_rect.size(), 8.0, is_bright);
    let alpha_u8 = (255.0 * alpha).round().clamp(0.0, 255.0) as u8;
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    ui.painter().image(
        banner_tex.id(),
        banner_rect,
        uv,
        Color32::from_rgba_unmultiplied(255, 255, 255, alpha_u8),
    );

    // Center lockup: `btn_startproject.svg` (`36×36` hero / `26×26` sticky, `#0D0D0D` @ 0.9 opacity)
    // + `12px` gap + DirectWrite ClearType Bold (`700`) `"Create project"` (`24px` / `18px`, `#0D0D0D`).
    let label_fg = Color32::from_rgb(13, 13, 13);
    let fallback_bg = sample_cyan_banner_interior_color(0.54, 0.5, is_bright);
    let label_w = cleartype_text.measure_width(
        ui,
        "Create project",
        font_size,
        CtWeight::Bold,
        label_fg,
        fallback_bg,
    );

    let gap = 12.0;
    let total_w = icon_size + gap + label_w;
    let start_x = (banner_rect.center().x - total_w * 0.5).round();
    let center_y = banner_rect.center().y.round();

    let icon_rect = Rect::from_min_size(
        Pos2::new(start_x, (center_y - icon_size * 0.5).round()),
        Vec2::splat(icon_size),
    );
    let icon_alpha = (230.0 * alpha).round().clamp(0.0, 255.0) as u8;
    ui.painter().image(
        icon_tex.id(),
        icon_rect,
        uv,
        Color32::from_rgba_unmultiplied(13, 13, 13, icon_alpha),
    );

    let text_pos = Pos2::new((icon_rect.max.x + gap).round(), center_y);
    let text_pos_rel = Pos2::new(text_pos.x - banner_rect.min.x, text_pos.y - banner_rect.min.y);
    let bw = banner_rect.width().max(1.0);
    let bh = banner_rect.height().max(1.0);
    let bg_tag = ((bw.round() as u64) << 20)
        | ((bh.round() as u64) << 4)
        | (u64::from(is_sticky) << 1)
        | u64::from(is_bright);
    cleartype_text.paint_left_center_w_bg_fn(
        ui,
        text_pos,
        text_pos_rel,
        "Create project",
        font_size,
        CtWeight::Bold,
        label_fg,
        alpha_u8,
        bg_tag,
        |rel_x, rel_y| sample_cyan_banner_interior_color(rel_x / bw, rel_y / bh, is_bright),
    );
    clicked
}

/// Renders CapCut's scrollable right-hand main Home workspace (`HomePageOpenProjectNewUI` + `VEGridView`):
/// 0) `144px` `+ Create project` hero banner (scrolls off the top with page content)
/// 1) `Projects` toolbar + empty-state canvas directly beneath the hero banner
/// 2) Sticky `88px` compact `+ Create project` overlay (`startProjectHover`) + `144px` `#02171B -> #00031416`
///    scrim fading in over `300ms` once `scroll_y + 88 > 260` (`scroll_y > 172px`), matching CapCut QML
/// 3) Right-edge `ScrollBar_QMLTYPE_1` (visible on BOTH wheel scroll and drag).
fn show_main_home_content(
    ui: &mut egui::Ui,
    area: Rect,
    state: &mut HomeWorkspaceState,
    sidebar_icons: &SidebarIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) -> HomeAction {
    let left = (area.min.x + LayoutMetrics::HERO_CONTENT_LEFT).round();
    let content_right = (area.max.x - 60.0).max(left + 320.0).round();
    let content_w = (content_right - left).max(320.0);

    // Match CapCut `VEGridView`: y=44..640 (h=596), scrollbar track x=1124..1134 (16px right of content).
    let viewport_top = (area.min.y + 2.0).round();
    let viewport_bottom = (area.max.y - 8.0).max(viewport_top + 120.0).round();
    let viewport_h = (viewport_bottom - viewport_top).max(120.0);
    let sb_track_left = (content_right + 16.0).min(area.max.x - SCROLL_SB_TRACK_WIDTH).round();
    let sb_track_rect = Rect::from_min_max(
        Pos2::new(sb_track_left, viewport_top),
        Pos2::new(sb_track_left + SCROLL_SB_TRACK_WIDTH, viewport_bottom),
    );
    let main_viewport = Rect::from_min_max(
        Pos2::new(left, viewport_top),
        Pos2::new(area.max.x, viewport_bottom),
    );
    let content_clip = Rect::from_min_max(
        Pos2::new(left, viewport_top),
        Pos2::new(content_right, viewport_bottom),
    );

    // Clean Home vertical layout: `+ Create project` hero banner (`144px`) followed directly by `Projects`.
    let banner_h = 144.0;
    let projects_top = 180.0;
    let visible_count = state.visible_project_count();
    let required_projects_h = if visible_count == 0 {
        if state.project_list_mode { 266.0 } else { 216.0 }
    } else if state.project_list_mode {
        40.0 + 30.0 + (visible_count as f32) * 46.0 + 32.0
    } else {
        let cols = (((content_w + 10.0) / (124.0 + 10.0)).floor() as usize).max(1);
        let rows = visible_count.div_ceil(cols);
        42.0 + (rows as f32) * 174.0 + 32.0
    };
    let projects_h = (viewport_h - projects_top).max(required_projects_h);
    let total_h = projects_top + projects_h;

    let sidebar_dragging = state.sidebar_scroll.is_pointer_dragging();
    let prev_scroll_y = state.main_scroll.scroll_y;
    let projects_canvas_top = (viewport_top - prev_scroll_y
        + projects_top
        + if state.project_list_mode { 68.0 } else { 40.0 })
    .round();
    let marquee_zone = Rect::from_min_max(
        Pos2::new(left, projects_canvas_top.max(viewport_top)),
        Pos2::new(content_right, viewport_bottom),
    );
    let live_ptr = ui.input(|i| i.pointer.latest_pos().or_else(|| i.pointer.interact_pos()));
    let pointer_in_marquee_zone =
        visible_count > 0 && live_ptr.is_some_and(|p| marquee_zone.contains(p));
    let allow_primary_drag = !ui.ctx().egui_wants_keyboard_input()
        && !pointer_in_marquee_zone
        && !state.marquee_select.active
        && state.marquee_select.press_origin.is_none();
    let frame_input = CapCutScrollState::read_egui_input(
        ui,
        MAIN_HOME_SCROLL_CONFIG,
        main_viewport,
        allow_primary_drag,
    );
    let frame_now = frame_input.now;
    let frame_pointer = frame_input.pointer_pos;
    let outcome = state.main_scroll.step_frame(
        MAIN_HOME_SCROLL_CONFIG,
        main_viewport,
        sb_track_rect,
        total_h,
        sidebar_dragging,
        frame_input,
    );
    let scroll_y = state.main_scroll.scroll_y;
    let (sticky_visible, sticky_opacity, sticky_needs_repaint) =
        state.sticky_create_banner.step(scroll_y, frame_now);
    if outcome.needs_repaint || sticky_needs_repaint {
        ui.ctx().request_repaint();
    }
    let _ = outcome.sb_hovered;

    // Exact CapCut `startProjectHover`: leftMargin 24 (x=240), rightMargin 33 inside 944px parent (x=1127, w=887, h=88).
    let sticky_right = (area.max.x - 41.0).max(content_right).round();
    let sticky_rect = Rect::from_min_max(
        Pos2::new(left, viewport_top),
        Pos2::new(sticky_right, viewport_top + STICKY_CREATE_BANNER_HEIGHT),
    );
    let pointer_over_sticky =
        sticky_visible && frame_pointer.is_some_and(|p| sticky_rect.contains(p));
    let allow_main_interact = outcome.allow_item_interact;
    let allow_scrolled_interact = allow_main_interact && !pointer_over_sticky;

    // Precompute the floating white `multiOpertaionBar` rect (`bottomMargin: 32`, `h: 32`) so
    // clicks inside the pill never arm a marquee drag underneath it.
    let multi_bar_rect = compute_multi_operation_bar_rect(
        ui,
        cleartype_text,
        content_clip,
        state.selected_project_ids.len(),
    );

    let mut action = HomeAction::None;

    ui.scope_builder(egui::UiBuilder::new().max_rect(content_clip), |ui| {
        ui.set_clip_rect(content_clip);
        let origin_y = (viewport_top - scroll_y).round();

        let banner_rect = Rect::from_min_size(Pos2::new(left, origin_y), Vec2::new(content_w, banner_h));
        if paint_create_project_banner(
            ui,
            banner_rect,
            content_clip,
            allow_scrolled_interact && !state.marquee_select.active,
            "create_project_hero_banner",
            false,
            &mut state.create_banner_textures,
            cleartype_text,
            &sidebar_icons.start_project_hero,
            36.0,
            24.0,
            1.0,
        ) {
            state.clear_project_selection();
            action = HomeAction::CreateProject;
        }

        let projects_rect = Rect::from_min_size(
            Pos2::new(left, (origin_y + projects_top).round()),
            Vec2::new(content_w, projects_h),
        );
        if let Some(open_id) = show_projects_section(
            ui,
            projects_rect,
            content_clip,
            scroll_y,
            allow_scrolled_interact,
            multi_bar_rect,
            state,
            sidebar_icons,
            cleartype_text,
        ) {
            state.clear_project_selection();
            action = HomeAction::OpenProject(open_id);
        }
    });

    // Floating bottom light `multiOpertaionBar` (`N selected | Delete | Cancel`).
    if !state.selected_project_ids.is_empty() {
        show_multi_operation_bar(
            ui,
            content_clip,
            state,
            sidebar_icons,
            cleartype_text,
        );
    }

    // CapCut `startProjectHover`: compact 88px sticky `+ Create project` + 144px `#02171B -> #00031416` fade scrim.
    if sticky_visible && sticky_opacity > 0.005 {
        let scrim_left = (sticky_rect.min.x - 12.0).max(area.min.x);
        let scrim_right = (sticky_rect.max.x + 12.0).min(area.max.x);
        let scrim_alpha = (255.0 * sticky_opacity).round().clamp(0.0, 255.0) as u8;
        let bg_top = rgb(Palette::BG_WINDOW);

        // Seamless dark-teal corner backing behind `sticky_rect` (prevents scrolled rows peeking at r=8 corners).
        let corner_back_rect = Rect::from_min_max(
            Pos2::new(scrim_left, sticky_rect.min.y),
            Pos2::new(scrim_right, sticky_rect.max.y),
        );
        paint_vertical_fade(
            ui.painter(),
            corner_back_rect,
            Color32::from_rgba_unmultiplied(bg_top.r(), bg_top.g(), bg_top.b(), scrim_alpha),
            Color32::from_rgba_unmultiplied(2, 23, 27, scrim_alpha),
        );

        // Exact CapCut QML scrim: `x: -12, rightMargin: -12, top: parent.bottom, height: 144, #FF02171B -> #00031416`.
        let scrim_rect = Rect::from_min_max(
            Pos2::new(scrim_left, sticky_rect.max.y),
            Pos2::new(scrim_right, (sticky_rect.max.y + 144.0).min(area.max.y)),
        );
        paint_vertical_fade(
            ui.painter(),
            scrim_rect,
            Color32::from_rgba_unmultiplied(2, 23, 27, scrim_alpha),
            Color32::from_rgba_unmultiplied(3, 20, 22, 0),
        );

        if paint_create_project_banner(
            ui,
            sticky_rect,
            area,
            allow_main_interact,
            "create_project_sticky_banner",
            true,
            &mut state.create_banner_textures,
            cleartype_text,
            &sidebar_icons.start_project_sticky,
            26.0,
            18.0,
            sticky_opacity,
        ) {
            action = HomeAction::CreateProject;
        }
    }

    state.main_scroll.suppress_click = false;

    // Right-edge CapCut `ScrollBar_QMLTYPE_1` (6px pill, r=3, `#a0a0a0`, visible on wheel & drag).
    state.main_scroll.paint_scrollbar(ui, sb_track_rect, total_h);
    action
}

#[allow(clippy::too_many_arguments)]
fn show_projects_section(
    ui: &mut egui::Ui,
    section_rect: Rect,
    clip_rect: Rect,
    scroll_y: f32,
    allow_item_interact: bool,
    multi_bar_rect: Option<Rect>,
    state: &mut HomeWorkspaceState,
    sidebar_icons: &SidebarIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) -> Option<String> {
    let page_bg = Color32::from_rgb(9, 9, 9);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

    // Exact CapCut REA: `"Projects"` at `x=240, y=projects_top+3, h=18`, `14px` Bold `#e0e0e0`.
    let header_center_y = (section_rect.min.y + 12.0).round();
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(section_rect.min.x, header_center_y),
        "Projects",
        14.0,
        CtWeight::SemiBold,
        Color32::from_rgb(224, 224, 224), // exact CapCut REA `#e0e0e0`
        page_bg,
    );

    // Right-aligned toolbar (`h=24, r=4, bg=#29292d, gap=8`):
    // [Search 24×24] [Grid/List+Chevron 40×24] [Trash 65×24]
    let btn_h = 24.0;
    let btn_top = section_rect.min.y.round();
    let gap = 8.0;

    let trash_w = 65.0;
    let trash_rect = Rect::from_min_size(
        Pos2::new((section_rect.max.x - trash_w).round(), btn_top),
        Vec2::new(trash_w, btn_h),
    );
    let (trash_resp, trash_bg) =
        paint_projects_toolbar_btn(ui, trash_rect, "projects_btn_trash", false);
    if trash_resp.clicked() {
        // CapCut `HomePageRecycleBinButton.qml` opens the separate `RecycleBinView` `LVWindow`
        // (`512×(435 + titleBar)`) centered over the main window.
        if !state.trash_window_open {
            let size = Vec2::new(TRASH_WINDOW_W, TRASH_WINDOW_H);
            state.trash_window_pos = ui
                .ctx()
                .input(|i| i.viewport().outer_rect)
                .map(|outer| (outer.center() - size * 0.5).round());
            state.trash_mode_menu_open = false;
        }
        state.trash_window_open = true;
    }
    ui.painter().image(
        sidebar_icons.projects_trash.id(),
        Rect::from_min_size(
            Pos2::new((trash_rect.min.x + 8.0).round(), (trash_rect.min.y + 4.0).round()),
            Vec2::splat(16.0),
        ),
        uv,
        Color32::WHITE,
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new((trash_rect.min.x + 28.0).round(), trash_rect.center().y.round()),
        "Trash",
        11.0,
        CtWeight::Medium,
        Color32::from_rgb(250, 250, 250), // exact CapCut REA `#fafafa`
        trash_bg,
    );
    // Exact CapCut `10.1.0.4336` cyan indicator dot at top-right of `Trash` button when non-empty.
    if !state.trashed_projects.is_empty() {
        let dot_center = Pos2::new(trash_rect.max.x - 1.0, trash_rect.min.y + 1.0);
        ui.painter().circle_filled(dot_center, 3.0, Color32::from_rgb(0x00, 0xC1, 0xCD));
    }

    let view_w = 40.0;
    let view_rect = Rect::from_min_size(
        Pos2::new((trash_rect.min.x - gap - view_w).round(), btn_top),
        Vec2::new(view_w, btn_h),
    );
    let (view_resp, _) = paint_projects_toolbar_btn(ui, view_rect, "projects_btn_view", false);
    if view_resp.clicked() {
        state.project_view_menu_open = !state.project_view_menu_open;
    }
    let mode_tex = if state.project_list_mode {
        &sidebar_icons.projects_list
    } else {
        &sidebar_icons.projects_grid
    };
    ui.painter().image(
        mode_tex.id(),
        Rect::from_min_size(
            Pos2::new((view_rect.min.x + 2.0).round(), (view_rect.min.y + 2.0).round()),
            Vec2::splat(20.0),
        ),
        uv,
        Color32::WHITE,
    );
    let chevron_tex = if state.project_view_menu_open {
        &sidebar_icons.projects_chevron_up
    } else {
        &sidebar_icons.projects_chevron
    };
    ui.painter().image(
        chevron_tex.id(),
        Rect::from_min_size(
            Pos2::new((view_rect.min.x + 30.0).round(), (view_rect.min.y + 4.0).round()),
            Vec2::new(8.0, 16.0),
        ),
        uv,
        Color32::WHITE,
    );

    // Exact CapCut REA `VESingleSearchEdit` (`HomePageOpenProjectNewUI.qml` + `VESingleSearchEdit.qml`):
    // collapsed `24×24` `QUIButton` (`#29292D`, `r=4`), expands over `200ms` to `252×26` (`#141414`,
    // `1px #2E2E2E` border, `r=4`, `search_grey0.svg` 16×16 @ `+4`, `"Search project name"` `#747674` @ `+24`).
    let search_anim = ui.ctx().animate_bool_with_time(
        egui::Id::NULL.with("projects_search_anim"),
        state.project_search_open,
        0.2,
    );
    if !state.project_search_open && search_anim <= 0.01 {
        let search_rect = Rect::from_min_size(
            Pos2::new((view_rect.min.x - gap - 24.0).round(), btn_top),
            Vec2::splat(24.0),
        );
        let (search_resp, _) =
            paint_projects_toolbar_btn(ui, search_rect, "projects_btn_search", false);
        ui.painter().image(
            sidebar_icons.projects_search.id(),
            search_rect,
            uv,
            Color32::WHITE,
        );
        if search_resp.clicked() {
            state.project_search_open = true;
            state.project_search_focus_req = true;
        }
    } else {
        let max_search_w = (view_rect.min.x - gap - (section_rect.min.x + 80.0))
            .clamp(80.0, 252.0);
        let search_w = (24.0 + (max_search_w - 24.0) * search_anim).round();
        let search_rect = Rect::from_min_size(
            Pos2::new((view_rect.min.x - gap - search_w).round(), btn_top),
            Vec2::new(search_w, 26.0),
        );
        let search_bg = Color32::from_rgb(0x14, 0x14, 0x14);
        let border_col = Color32::from_rgb(0x2E, 0x2E, 0x2E);
        ui.painter().rect(
            search_rect,
            CornerRadius::same(4),
            search_bg,
            Stroke::new(1.0, border_col),
            egui::StrokeKind::Inside,
        );

        let show_close = !state.project_search_query.is_empty() && search_w >= 64.0;
        let close_rect = Rect::from_min_size(
            Pos2::new((search_rect.max.x - 4.0 - 12.0).round(), (search_rect.min.y + 7.0).round()),
            Vec2::splat(12.0),
        );

        let mut close_clicked = false;
        let mut focus_edit = state.project_search_focus_req;
        ui.scope_builder(egui::UiBuilder::new().max_rect(search_rect), |ui| {
            ui.set_clip_rect(search_rect.intersect(clip_rect));

            // `search_grey0.svg` (`16×16`, `leftMargin: 4`, vertically centered in `26px`).
            ui.painter().image(
                sidebar_icons.projects_search_grey.id(),
                Rect::from_min_size(
                    Pos2::new((search_rect.min.x + 4.0).round(), (search_rect.min.y + 5.0).round()),
                    Vec2::splat(16.0),
                ),
                uv,
                Color32::WHITE,
            );

            // ClearType placeholder `"Search project name"` (`#747674`, `10.5px` Regular, `x = +24`).
            if state.project_search_query.is_empty() && search_w > 36.0 {
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new((search_rect.min.x + 24.0).round(), search_rect.center().y.round()),
                    "Search project name",
                    10.5,
                    CtWeight::Regular,
                    Color32::from_rgb(0x74, 0x76, 0x74),
                    search_bg,
                );
            }

            let right_pad = if show_close { 20.0 } else { 6.0 };
            let edit_rect = Rect::from_min_max(
                Pos2::new((search_rect.min.x + 20.0).round(), (search_rect.min.y + 6.0).round()),
                Pos2::new(
                    (search_rect.max.x - right_pad).max(search_rect.min.x + 22.0),
                    (search_rect.max.y - 4.0).round(),
                ),
            );
            let is_empty = state.project_search_query.is_empty();
            let mut has_focus = false;
            ui.scope_builder(egui::UiBuilder::new().max_rect(edit_rect), |ui| {
                let mut visuals = ui.style().visuals.clone();
                visuals.extreme_bg_color = Color32::TRANSPARENT;
                visuals.selection.stroke = Stroke::NONE;
                visuals.text_cursor.stroke = if is_empty {
                    Stroke::NONE
                } else {
                    Stroke::new(1.0, Color32::from_rgb(0xE5, 0xE5, 0xE5))
                };
                ui.style_mut().visuals = visuals;
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut state.project_search_query)
                        .id(egui::Id::NULL.with("projects_search_input"))
                        .frame(egui::Frame::NONE)
                        .margin(egui::Margin::ZERO)
                        .desired_width(edit_rect.width())
                        .font(FontId::new(10.5, FontFamily::Name(BODY_FONT_FAMILY.into())))
                        .text_color(Color32::from_rgb(0xE0, 0xE0, 0xE0)),
                );
                if focus_edit {
                    edit.request_focus();
                    focus_edit = false;
                }
                has_focus = edit.has_focus();
                if has_focus && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    state.project_search_query.clear();
                    state.project_search_open = false;
                }
            });

            // Exact CapCut `VESingleSearchEdit` blinking caret when empty: `1×12` `#E5E5E5`
            // at `rel x = 20`, `rel y = 7..19` (4px left of `"Search project name"`).
            if is_empty && has_focus && search_w > 28.0 {
                let t = ui.input(|i| i.time);
                let blink_on = ((t * 2.0).floor() as i64) % 2 == 0;
                if blink_on {
                    let caret_rect = Rect::from_min_size(
                        Pos2::new((search_rect.min.x + 20.0).round(), (search_rect.min.y + 7.0).round()),
                        Vec2::new(1.0, 12.0),
                    );
                    ui.painter().rect_filled(
                        caret_rect,
                        CornerRadius::ZERO,
                        Color32::from_rgb(0xE5, 0xE5, 0xE5),
                    );
                }
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
            }

            if show_close {
                let close_resp = ui.interact(
                    close_rect,
                    egui::Id::NULL.with("projects_search_clear"),
                    Sense::click(),
                );
                if close_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                ui.painter().image(
                    sidebar_icons.projects_search_close.id(),
                    close_rect,
                    uv,
                    Color32::WHITE,
                );
                if close_resp.clicked() {
                    close_clicked = true;
                }
            }
        });
        state.project_search_focus_req = focus_edit;

        if close_clicked {
            state.project_search_query.clear();
            state.project_search_open = false;
        } else if state.project_search_open && state.project_search_query.is_empty() {
            let clicked_outside = ui.input(|i| {
                i.pointer.primary_pressed()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|p| !search_rect.contains(p))
            });
            if clicked_outside {
                state.project_search_open = false;
            }
        }
    }

    // Exact CapCut REA List-mode table header bar (`menuBar` in `HomePageOpenProjectNewUI.qml`):
    // `topMargin: 16` below `24px` header (`y = projects_top + 40`), `h = 26`, top & bottom 1px `#14fafafa`.
    if state.project_list_mode {
        let bar_rect = Rect::from_min_size(
            Pos2::new(section_rect.min.x, (section_rect.min.y + 40.0).round()),
            Vec2::new(section_rect.width(), 26.0),
        );
        let line_color = Color32::from_rgba_unmultiplied(250, 250, 250, 20); // `#14fafafa`
        paint_crisp_rect(
            ui.painter(),
            Rect::from_min_size(bar_rect.min, Vec2::new(bar_rect.width(), 1.0)),
            line_color,
        );
        paint_crisp_rect(
            ui.painter(),
            Rect::from_min_size(
                Pos2::new(bar_rect.min.x, bar_rect.max.y - 1.0),
                Vec2::new(bar_rect.width(), 1.0),
            ),
            line_color,
        );

        let col_fg = Color32::from_rgb(122, 122, 122); // exact CapCut REA `#7a7a7a`
        let col_cy = bar_rect.center().y.round();

        // Exact CapCut `HomePageOpenProjectNewUI.qml` `totalCheckBox` (`12×12` at left of List
        // header when multi-select mode is active, shifting `"All"` 16px to the right).
        let multi_active_hdr = !state.selected_project_ids.is_empty();
        let all_x = if multi_active_hdr {
            let visible_for_bar = state.visible_projects();
            let cb_rect = Rect::from_min_size(
                Pos2::new(bar_rect.min.x, (col_cy - 6.0).round()),
                Vec2::splat(12.0),
            );
            let cb_resp = ui.interact(
                cb_rect.expand(4.0),
                egui::Id::NULL.with("projects_list_total_checkbox"),
                Sense::click(),
            );
            if cb_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let total_vis = visible_for_bar.len();
            let sel_vis = visible_for_bar
                .iter()
                .filter(|p| state.selected_project_ids.contains(&p.draft_id))
                .count();
            if sel_vis > 0 && sel_vis == total_vis {
                ui.painter().image(
                    sidebar_icons.multi_cb_checked.id(),
                    cb_rect,
                    uv,
                    Color32::WHITE,
                );
            } else if sel_vis > 0 {
                ui.painter().image(
                    sidebar_icons.multi_cb_partial.id(),
                    cb_rect,
                    uv,
                    Color32::WHITE,
                );
            } else {
                ui.painter().rect_filled(
                    cb_rect,
                    CornerRadius::same(4),
                    Color32::from_rgb(0x50, 0x50, 0x57),
                );
            }
            if cb_resp.clicked() {
                if sel_vis == total_vis && total_vis > 0 {
                    state.clear_project_selection();
                } else {
                    for p in &visible_for_bar {
                        state.selected_project_ids.insert(p.draft_id.clone());
                    }
                }
            }
            (cb_rect.max.x + 16.0).round()
        } else {
            bar_rect.min.x
        };

        // `All` and `Name` (x=60)
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(all_x, col_cy),
            "All",
            11.0,
            CtWeight::Regular,
            col_fg,
            page_bg,
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new((bar_rect.min.x + 60.0).round(), col_cy),
            "Name",
            11.0,
            CtWeight::Regular,
            col_fg,
            page_bg,
        );

        // Right-anchored columns matching CapCut QML:
        // `Last edited↓` (`w=116`, right=bar.max.x), `Duration` (`w=50`, gap=55), `Size` (`w=52`, gap=80).
        let modify_left = bar_rect.max.x - 116.0;
        let modify_label = if state.project_sort_asc {
            "Last edited↑"
        } else {
            "Last edited↓"
        };
        let modify_w = cleartype_text.measure_width(
            ui,
            modify_label,
            11.0,
            CtWeight::Regular,
            col_fg,
            page_bg,
        );
        let modify_rect = Rect::from_min_max(
            Pos2::new(modify_left, bar_rect.min.y),
            bar_rect.max,
        );
        let modify_resp = ui.interact(
            modify_rect,
            egui::Id::NULL.with("projects_list_sort_btn"),
            Sense::click(),
        );
        let modify_fg = if modify_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            Color32::from_rgb(180, 180, 180)
        } else {
            col_fg
        };
        if modify_resp.clicked() {
            state.project_sort_asc = !state.project_sort_asc;
        }
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new((bar_rect.max.x - modify_w).round(), col_cy),
            modify_label,
            11.0,
            CtWeight::Regular,
            modify_fg,
            page_bg,
        );

        let duration_cx = (modify_left - 55.0 - 25.0).round();
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(duration_cx, col_cy),
            "Duration",
            11.0,
            CtWeight::Regular,
            col_fg,
            page_bg,
        );

        let size_cx = (modify_left - 55.0 - 50.0 - 80.0 - 26.0).round();
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(size_cx, col_cy),
            "Size",
            11.0,
            CtWeight::Regular,
            col_fg,
            page_bg,
        );
    }

    let visible_projects = state.visible_projects();

    // Keyboard shortcuts for Projects multi-select (`Ctrl+A`, `Escape`, `D`/`Delete`/`Backspace`).
    let typing_text = ui.ctx().egui_wants_keyboard_input() || state.renaming_project_id.is_some();
    let modal_open = state.trash_window_open
        || state.invite_modal_open
        || state.pending_move_to_trash.is_some()
        || state.project_ctx_menu.is_some()
        || state.project_view_menu_open;
    if !typing_text && !modal_open {
        let ctrl_a = ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::A));
        if ctrl_a && !visible_projects.is_empty() {
            for p in &visible_projects {
                state.selected_project_ids.insert(p.draft_id.clone());
            }
            state.multi_ctx_menu = None;
        }
        if !state.selected_project_ids.is_empty() && state.multi_ctx_menu.is_none() {
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                state.clear_project_selection();
            } else if ui.input(|i| {
                i.key_pressed(egui::Key::D)
                    || i.key_pressed(egui::Key::Delete)
                    || i.key_pressed(egui::Key::Backspace)
            }) {
                state.pending_move_to_trash = Some(PendingMoveToTrash::Selected);
            }
        }
    }

    // CapCut `10.1.0.4336` `gridMouseArea` / `MultiSelectMouseArea.qml` marquee drag selection:
    // Left-pressing inside the Projects canvas and dragging > 20px draws the translucent
    // selection box (`White0A` fill + `1px White1A` border, `r=2`) and live-selects every
    // intersecting project card/row.
    let marquee_canvas_top = (section_rect.min.y
        + if state.project_list_mode { 68.0 } else { 40.0 })
    .round();
    let marquee_zone = Rect::from_min_max(
        Pos2::new(section_rect.min.x, marquee_canvas_top.max(clip_rect.min.y)),
        Pos2::new(section_rect.max.x, clip_rect.max.y),
    );
    let can_arm_marquee = allow_item_interact
        && !visible_projects.is_empty()
        && state.renaming_project_id.is_none()
        && state.project_ctx_menu.is_none()
        && state.multi_ctx_menu.is_none()
        && state.pending_move_to_trash.is_none()
        && !state.project_view_menu_open
        && !state.trash_window_open
        && !state.invite_modal_open;
    let (primary_pressed, primary_down, focused, raw_ptr) = ui.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
            i.focused,
            i.pointer.latest_pos().or_else(|| i.pointer.interact_pos()),
        )
    });
    let ptr_in_multi_bar =
        multi_bar_rect.is_some_and(|r| raw_ptr.is_some_and(|p| r.contains(p)));
    if primary_pressed
        && can_arm_marquee
        && !ptr_in_multi_bar
        && raw_ptr.is_some_and(|p| marquee_zone.contains(p))
    {
        if let Some(p) = raw_ptr {
            state.marquee_select.press_origin = Some((p.x, p.y + scroll_y));
            state.marquee_select.current = Some((p.x, p.y + scroll_y));
            state.marquee_select.active = false;
            state.marquee_select.cleared_prior = false;
            state.marquee_select.suppress_click = false;
        }
    }
    if primary_down && focused {
        if let (Some((ox, oy_doc)), Some(p)) = (state.marquee_select.press_origin, raw_ptr) {
            let cur_doc_y = p.y + scroll_y;
            state.marquee_select.current = Some((p.x, cur_doc_y));
            if !state.marquee_select.active
                && ((p.x - ox).abs() > 20.0 || (cur_doc_y - oy_doc).abs() > 20.0)
            {
                state.marquee_select.active = true;
                state.project_ctx_menu = None;
                state.multi_ctx_menu = None;
                state.project_view_menu_open = false;
                if !state.marquee_select.cleared_prior {
                    state.selected_project_ids.clear();
                    state.marquee_select.cleared_prior = true;
                }
            }
            if let Some(marquee_rect) = state.marquee_select.screen_rect(scroll_y) {
                if state.project_list_mode {
                    let list_top = (section_rect.min.y + 68.0).round();
                    for (idx, proj) in visible_projects.iter().enumerate() {
                        let row_rect = Rect::from_min_size(
                            Pos2::new(section_rect.min.x, list_top + (idx as f32) * 46.0),
                            Vec2::new(section_rect.width(), 46.0),
                        );
                        if marquee_rect.intersects(row_rect) {
                            state.selected_project_ids.insert(proj.draft_id.clone());
                        } else {
                            state.selected_project_ids.remove(&proj.draft_id);
                        }
                    }
                } else {
                    const CARD_W: f32 = 124.0;
                    const CARD_GAP_X: f32 = 10.0;
                    const ROW_H: f32 = 174.0;
                    let grid_top = (section_rect.min.y + 42.0).round();
                    let cols = (((section_rect.width() + CARD_GAP_X) / (CARD_W + CARD_GAP_X))
                        .floor() as usize)
                        .max(1);
                    for (idx, proj) in visible_projects.iter().enumerate() {
                        let col = idx % cols;
                        let row = idx / cols;
                        let card_x =
                            (section_rect.min.x + (col as f32) * (CARD_W + CARD_GAP_X)).round();
                        let card_y = (grid_top + (row as f32) * ROW_H).round();
                        let hit_rect =
                            Rect::from_min_size(Pos2::new(card_x, card_y), Vec2::splat(CARD_W));
                        if marquee_rect.intersects(hit_rect) {
                            state.selected_project_ids.insert(proj.draft_id.clone());
                        } else {
                            state.selected_project_ids.remove(&proj.draft_id);
                        }
                    }
                }
                ui.ctx().request_repaint();
            }
        }
    } else if state.marquee_select.press_origin.is_some() || state.marquee_select.active {
        let was_active = state.marquee_select.active;
        state.marquee_select.reset();
        state.marquee_select.suppress_click = was_active;
    }

    let multi_select_mode = !state.selected_project_ids.is_empty();
    let allow_card_interact = allow_item_interact
        && state.project_ctx_menu.is_none()
        && state.multi_ctx_menu.is_none()
        && state.pending_move_to_trash.is_none()
        && !state.marquee_select.active
        && !state.marquee_select.suppress_click
        && !ptr_in_multi_bar;
    let mut open_project_id: Option<String> = None;
    let mut commit_rename: Option<(String, String)> = None;
    let mut cancel_rename = false;
    let mut open_ctx_menu: Option<HomeProjectContextMenu> = None;
    let mut open_multi_ctx_pos: Option<Pos2> = None;

    if visible_projects.is_empty() {
        // CapCut REA empty state optically centered inside the Projects canvas below the toolbar
        // (or below the `50px` List-mode column header bar).
        let grid_cx = (section_rect.min.x + (section_rect.width() + 40.0) * 0.5).round();
        let list_shift = if state.project_list_mode { 50.0 } else { 0.0 };
        let empty_area_top = section_rect.min.y + 24.0 + list_shift;
        let empty_area_h = (section_rect.max.y - empty_area_top).max(160.0);
        let empty_top = (empty_area_top + (empty_area_h - 100.0) * 0.42).round();
        let empty_rect = Rect::from_min_size(
            Pos2::new((grid_cx - 50.0).round(), empty_top),
            Vec2::new(100.0, 66.0),
        );
        ui.painter()
            .image(sidebar_icons.projects_empty.id(), empty_rect, uv, Color32::WHITE);

        let empty_msg = if !state.project_search_query.trim().is_empty() {
            "No related projects found"
        } else {
            "Project edited will be saved automatically. Start creating your own videos!"
        };
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(grid_cx, (empty_top + 88.5).round()),
            empty_msg,
            11.0,
            CtWeight::Regular,
            Color32::from_rgb(204, 204, 204), // exact CapCut REA `#cccccc`
            page_bg,
        );
    } else if state.project_list_mode {
        // List View rows (`height: 46`, `36×36` `r=4` cover, `White0A` hover).
        let list_top = (section_rect.min.y + 68.0).round();
        let row_h = 46.0;
        let modify_left = section_rect.max.x - 116.0;
        let duration_cx = (modify_left - 55.0 - 25.0).round();
        let size_cx = (modify_left - 55.0 - 50.0 - 80.0 - 26.0).round();
        for (idx, proj) in visible_projects.iter().enumerate() {
            let row_y = list_top + (idx as f32) * row_h;
            let row_rect = Rect::from_min_size(
                Pos2::new(section_rect.min.x, row_y),
                Vec2::new(section_rect.width(), row_h),
            );
            if row_rect.max.y < clip_rect.min.y || row_rect.min.y > clip_rect.max.y {
                continue;
            }
            let is_renaming = state.renaming_project_id.as_deref() == Some(proj.draft_id.as_str());
            let menu_open_for_row = state
                .project_ctx_menu
                .as_ref()
                .is_some_and(|m| m.draft_id == proj.draft_id);
            let row_resp = ui.interact(
                row_rect,
                egui::Id::NULL.with(("home_proj_list_row", &proj.draft_id)),
                if allow_card_interact && !is_renaming {
                    Sense::click()
                } else {
                    Sense::hover()
                },
            );
            let hovered = allow_card_interact && row_resp.hovered();
            let row_bg = if hovered || menu_open_for_row {
                if hovered {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                ui.painter().rect_filled(
                    row_rect,
                    CornerRadius::same(4),
                    Color32::from_rgba_unmultiplied(250, 250, 250, 20), // exact CapCut `LVColor.White0A`
                );
                Color32::from_rgb(0x1D, 0x1D, 0x1E)
            } else {
                page_bg
            };

            let thumb_left_margin = if multi_select_mode { 36.0 } else { 8.0 };
            if multi_select_mode {
                let cb_rect = Rect::from_min_size(
                    Pos2::new(
                        (row_rect.min.x + 8.0).round(),
                        (row_rect.center().y - 6.0).round(),
                    ),
                    Vec2::splat(12.0),
                );
                let is_sel = state.selected_project_ids.contains(&proj.draft_id);
                if is_sel {
                    ui.painter().image(
                        sidebar_icons.multi_cb_checked.id(),
                        cb_rect,
                        uv,
                        Color32::WHITE,
                    );
                } else {
                    ui.painter().rect_filled(
                        cb_rect,
                        CornerRadius::same(4),
                        Color32::from_rgb(0x50, 0x50, 0x57),
                    );
                }
            }

            let thumb_rect = Rect::from_min_size(
                Pos2::new(
                    (row_rect.min.x + thumb_left_margin).round(),
                    (row_rect.center().y - 18.0).round(),
                ),
                Vec2::splat(36.0),
            );
            paint_project_cover_thumb(
                ui,
                thumb_rect,
                4,
                proj,
                &mut state.project_cover_textures,
            );

            let name_x = (thumb_rect.max.x + 16.0).round();
            let name_max_w = (size_cx - 40.0 - name_x).max(80.0);
            if is_renaming {
                let edit_rect = Rect::from_min_size(
                    Pos2::new(name_x, (row_rect.center().y - 10.0).round()),
                    Vec2::new(name_max_w.min(220.0), 20.0),
                );
                paint_inline_project_rename(
                    ui,
                    edit_rect,
                    &proj.draft_id,
                    &mut state.rename_project_draft,
                    &mut state.rename_project_focus_req,
                    &mut commit_rename,
                    &mut cancel_rename,
                );
            } else {
                let disp = fit_home_middle_ellipsis(
                    ui,
                    cleartype_text,
                    &proj.draft_name,
                    11.5,
                    CtWeight::Regular,
                    Color32::from_rgb(0xE0, 0xE0, 0xE0),
                    row_bg,
                    name_max_w,
                );
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(name_x, row_rect.center().y.round()),
                    &disp,
                    11.5,
                    CtWeight::Regular,
                    Color32::from_rgb(0xE0, 0xE0, 0xE0),
                    row_bg,
                );
            }

            let meta_fg = Color32::from_rgb(0x9E, 0x9E, 0xA4);
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(size_cx, row_rect.center().y.round()),
                &proj.formatted_size(),
                11.0,
                CtWeight::Regular,
                meta_fg,
                row_bg,
            );
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(duration_cx, row_rect.center().y.round()),
                &proj.formatted_duration(),
                11.0,
                CtWeight::Regular,
                meta_fg,
                row_bg,
            );
            let edited_str = timeline::format_last_edited_local(proj.modified_at_us);
            let ew = cleartype_text.measure_width(
                ui,
                &edited_str,
                11.0,
                CtWeight::Regular,
                meta_fg,
                row_bg,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new((row_rect.max.x - ew).round(), row_rect.center().y.round()),
                &edited_str,
                11.0,
                CtWeight::Regular,
                meta_fg,
                row_bg,
            );

            if !is_renaming && allow_card_interact {
                if row_resp.clicked() {
                    if multi_select_mode {
                        if !state.selected_project_ids.remove(&proj.draft_id) {
                            state.selected_project_ids.insert(proj.draft_id.clone());
                        }
                    } else {
                        open_project_id = Some(proj.draft_id.clone());
                    }
                } else if row_resp.secondary_clicked() {
                    let pos = ui
                        .input(|i| i.pointer.interact_pos())
                        .unwrap_or(row_rect.center());
                    if multi_select_mode {
                        open_multi_ctx_pos = Some(pos);
                    } else {
                        open_ctx_menu = Some(HomeProjectContextMenu {
                            draft_id: proj.draft_id.clone(),
                            pos,
                        });
                    }
                }
            }
        }
    } else {
        // Grid View:
        // - `124×124` square `r=6` cover card (`cellWidth: 134` -> 10px gap, `cellHeight: 174`)
        // - Hovering the cover reveals the bottom-right `18×18` `r=9` `LVColor.Alpha50B` circle
        //   (`moreBtnBox`, `bottomMargin: 4, rightMargin: 4`) with `more_btn.svg`
        // - Title `topMargin: 4` below cover (`12px` SemiBold `#E0E0E0`, `ElideMiddle`),
        //   metadata directly below (`11px` Regular `#8E8E94`, `"10.8M | 00:54"`).
        const CARD_W: f32 = 124.0;
        const CARD_GAP_X: f32 = 10.0;
        const ROW_H: f32 = 174.0;
        let grid_top = (section_rect.min.y + 42.0).round();
        let cols = (((section_rect.width() + CARD_GAP_X) / (CARD_W + CARD_GAP_X)).floor() as usize)
            .max(1);

        for (idx, proj) in visible_projects.iter().enumerate() {
            let col = idx % cols;
            let row = idx / cols;
            let card_x = (section_rect.min.x + (col as f32) * (CARD_W + CARD_GAP_X)).round();
            let card_y = (grid_top + (row as f32) * ROW_H).round();
            let thumb_rect = Rect::from_min_size(Pos2::new(card_x, card_y), Vec2::splat(CARD_W));
            let card_full_rect = Rect::from_min_size(
                Pos2::new(card_x, card_y),
                Vec2::new(CARD_W, CARD_W + 34.0),
            );
            if card_full_rect.max.y < clip_rect.min.y || card_full_rect.min.y > clip_rect.max.y {
                continue;
            }
            let is_renaming = state.renaming_project_id.as_deref() == Some(proj.draft_id.as_str());
            let more_rect = Rect::from_min_size(
                Pos2::new(
                    (thumb_rect.max.x - 4.0 - 18.0).round(),
                    (thumb_rect.max.y - 4.0 - 18.0).round(),
                ),
                Vec2::splat(18.0),
            );

            let ptr_pos = ui.input(|i| i.pointer.latest_pos());
            let thumb_hovered = allow_card_interact
                && !is_renaming
                && ptr_pos.is_some_and(|p| thumb_rect.contains(p));

            // Register `card_resp` BEFORE `more_resp` so `moreBtnBox` sits on top in egui's
            // hit-test order (later widgets win pointer hit-testing in the same layer).
            let card_resp = ui.interact(
                card_full_rect,
                egui::Id::NULL.with(("home_proj_card", &proj.draft_id)),
                if allow_card_interact && !is_renaming {
                    Sense::click()
                } else {
                    Sense::hover()
                },
            );

            let mut more_clicked = false;
            let mut more_hovered = false;
            if thumb_hovered && !multi_select_mode {
                let more_resp = ui.interact(
                    more_rect,
                    egui::Id::NULL.with(("home_proj_more_btn", &proj.draft_id)),
                    Sense::click(),
                );
                more_hovered = more_resp.hovered();
                if more_resp.clicked() || more_resp.secondary_clicked() {
                    let pos = ui
                        .input(|i| i.pointer.interact_pos())
                        .unwrap_or_else(|| Pos2::new(more_rect.max.x - 4.0, more_rect.max.y));
                    open_ctx_menu = Some(HomeProjectContextMenu {
                        draft_id: proj.draft_id.clone(),
                        pos,
                    });
                    more_clicked = true;
                }
            }

            paint_project_cover_thumb(
                ui,
                thumb_rect,
                6,
                proj,
                &mut state.project_cover_textures,
            );

            if multi_select_mode {
                // Exact CapCut `HomePageDraftAbstractItem` `selectBox` (`18×18` at bottom-right of cover):
                // `multiselected.svg` (cyan `#1AB5BE` circle + white checkmark) / `multiunselected.svg`.
                if thumb_hovered {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let is_sel = state.selected_project_ids.contains(&proj.draft_id);
                let badge_tex = if is_sel {
                    &sidebar_icons.draft_multi_selected
                } else {
                    &sidebar_icons.draft_multi_unselected
                };
                ui.painter().image(badge_tex.id(), more_rect, uv, Color32::WHITE);
            } else if thumb_hovered {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                let more_bg = if more_hovered {
                    Color32::from_rgba_unmultiplied(0, 0, 0, 178)
                } else {
                    Color32::from_rgba_unmultiplied(0, 0, 0, 128) // exact CapCut `LVColor.Alpha50B`
                };
                ui.painter().circle_filled(more_rect.center(), 9.0, more_bg);
                ui.painter().image(
                    sidebar_icons.draft_more_btn.id(),
                    more_rect,
                    uv,
                    Color32::WHITE,
                );
            }

            let title_y = (thumb_rect.max.y + 11.0).round();
            if is_renaming {
                let edit_rect = Rect::from_min_size(
                    Pos2::new(card_x, (thumb_rect.max.y + 3.0).round()),
                    Vec2::new(CARD_W, 20.0),
                );
                paint_inline_project_rename(
                    ui,
                    edit_rect,
                    &proj.draft_id,
                    &mut state.rename_project_draft,
                    &mut state.rename_project_focus_req,
                    &mut commit_rename,
                    &mut cancel_rename,
                );
            } else {
                let disp_title = fit_home_middle_ellipsis(
                    ui,
                    cleartype_text,
                    &proj.draft_name,
                    12.0,
                    CtWeight::SemiBold,
                    Color32::from_rgb(0xE0, 0xE0, 0xE0),
                    page_bg,
                    CARD_W,
                );
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(card_x, title_y),
                    &disp_title,
                    12.0,
                    CtWeight::SemiBold,
                    Color32::from_rgb(0xE0, 0xE0, 0xE0),
                    page_bg,
                );
            }

            let sub_y = (thumb_rect.max.y + 25.0).round();
            let sub_text = proj.card_subtitle();
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(card_x, sub_y),
                &sub_text,
                11.0,
                CtWeight::Regular,
                Color32::from_rgb(0x8E, 0x8E, 0x94),
                page_bg,
            );

            if !is_renaming && allow_card_interact && !more_clicked {
                let click_in_thumb = ui
                    .input(|i| i.pointer.interact_pos())
                    .is_some_and(|p| thumb_rect.contains(p) && (multi_select_mode || !more_rect.contains(p)));
                if card_resp.clicked() && click_in_thumb {
                    if multi_select_mode {
                        if !state.selected_project_ids.remove(&proj.draft_id) {
                            state.selected_project_ids.insert(proj.draft_id.clone());
                        }
                    } else {
                        open_project_id = Some(proj.draft_id.clone());
                    }
                } else if card_resp.secondary_clicked() {
                    let pos = ui
                        .input(|i| i.pointer.interact_pos())
                        .unwrap_or(thumb_rect.center());
                    if multi_select_mode {
                        open_multi_ctx_pos = Some(pos);
                    } else {
                        open_ctx_menu = Some(HomeProjectContextMenu {
                            draft_id: proj.draft_id.clone(),
                            pos,
                        });
                    }
                }
            }
        }
    }

    // Paint CapCut's translucent marquee selection rectangle (`MultiSelectMouseArea.qml`:
    // `color: LVColor.White0A`, `border.color: LVColor.White1A`, `border.width: 1`, `radius: 2`)
    // directly over the Projects cards while dragging.
    if let Some(marquee_rect) = state.marquee_select.screen_rect(scroll_y) {
        let clamped = marquee_rect.intersect(clip_rect);
        if clamped.is_positive() {
            ui.painter().rect(
                clamped,
                CornerRadius::same(2),
                Color32::from_rgba_unmultiplied(250, 250, 250, 20), // `LVColor.White0A`
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(250, 250, 250, 31)), // `LVColor.White1A`
                egui::StrokeKind::Inside,
            );
        }
    }

    // Right-clicking empty Projects space while in multi-select mode also opens CapCut's multi menu.
    if multi_select_mode
        && open_multi_ctx_pos.is_none()
        && allow_card_interact
        && ui.input(|i| {
            i.pointer.secondary_clicked()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| marquee_zone.contains(p))
        })
    {
        if let Some(p) = ui.input(|i| i.pointer.interact_pos()) {
            open_multi_ctx_pos = Some(p);
        }
    }

    // Reset one-frame marquee click suppression now that all cards have been processed.
    state.marquee_select.suppress_click = false;

    if let Some((draft_id, new_name)) = commit_rename {
        let root = state.projects_root.clone();
        if timeline::rename_saved_project(&root, &draft_id, &new_name).is_ok() {
            state.refresh_projects(&root);
        }
        state.renaming_project_id = None;
        state.rename_project_focus_req = false;
    } else if cancel_rename {
        state.renaming_project_id = None;
        state.rename_project_focus_req = false;
    }

    let opened_ctx_this_frame = open_ctx_menu.is_some();
    if let Some(menu) = open_ctx_menu {
        state.project_ctx_menu = Some(menu);
        state.multi_ctx_menu = None;
        state.project_view_menu_open = false;
    }

    let opened_multi_ctx_this_frame = open_multi_ctx_pos.is_some();
    if let Some(pos) = open_multi_ctx_pos {
        state.multi_ctx_menu = Some(pos);
        state.project_ctx_menu = None;
        state.project_view_menu_open = false;
    }

    // Multi-select right-click menu (`w=137`, `h=40`, `#303030`, `Delete` with `D.svg`).
    if let Some(menu_origin) = state.multi_ctx_menu {
        let screen = ui.ctx().content_rect();
        let menu_w = 137.0;
        let menu_h = 40.0; // `4 + 32 + 4`
        let pop_pos = Pos2::new(
            menu_origin
                .x
                .clamp(screen.min.x + 8.0, (screen.max.x - menu_w - 8.0).max(8.0))
                .round(),
            menu_origin
                .y
                .clamp(screen.min.y + 8.0, (screen.max.y - menu_h - 8.0).max(8.0))
                .round(),
        );
        let pop_rect = Rect::from_min_size(pop_pos, Vec2::new(menu_w, menu_h));
        let mut close_multi = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let mut chosen_multi: Option<HomeDraftMenuAction> = if ui.input(|i| {
            i.key_pressed(egui::Key::D)
                || i.key_pressed(egui::Key::Delete)
                || i.key_pressed(egui::Key::Backspace)
        }) {
            close_multi = true;
            Some(HomeDraftMenuAction::Delete)
        } else {
            None
        };

        egui::Area::new(egui::Id::NULL.with("home_project_multi_context_menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(pop_pos)
            .interactable(true)
            .show(ui.ctx(), |ui| {
                let (rect, _) = ui.allocate_exact_size(pop_rect.size(), Sense::hover());
                let painter = ui.painter();
                painter.rect_filled(
                    rect.translate(Vec2::new(0.0, 5.0)).expand(3.0),
                    CornerRadius::same(10),
                    Color32::from_rgba_unmultiplied(0, 0, 0, 52),
                );
                painter.rect_filled(
                    rect.translate(Vec2::new(0.0, 2.0)).expand(1.5),
                    CornerRadius::same(9),
                    Color32::from_rgba_unmultiplied(0, 0, 0, 72),
                );
                let menu_bg = Color32::from_rgb(0x30, 0x30, 0x30);
                painter.rect(
                    rect,
                    CornerRadius::same(8),
                    menu_bg,
                    Stroke::new(1.0, Color32::from_rgb(0x1E, 0x1E, 0x20)),
                    egui::StrokeKind::Inside,
                );
                painter.rect_stroke(
                    rect.shrink(1.0),
                    CornerRadius::same(7),
                    Stroke::new(1.0, Color32::from_rgb(0x3B, 0x3B, 0x3E)),
                    egui::StrokeKind::Inside,
                );

                let y = rect.min.y + 4.0;
                let row = Rect::from_min_size(
                    Pos2::new(rect.min.x + 6.0, y),
                    Vec2::new(rect.width() - 12.0, 32.0),
                );
                let resp = ui.interact(
                    row,
                    egui::Id::NULL.with(("home_proj_multi_ctx", "multi_delete")),
                    Sense::click(),
                );
                let rbg = if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    let hb = Color32::from_rgb(0x42, 0x42, 0x46);
                    painter.rect_filled(row.shrink2(Vec2::new(0.0, 2.0)), CornerRadius::same(4), hb);
                    hb
                } else {
                    menu_bg
                };
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new((rect.min.x + 14.0).round(), row.center().y.round()),
                    "Delete",
                    11.5,
                    CtWeight::SemiBold,
                    Color32::from_rgb(0xFA, 0xFA, 0xFA),
                    rbg,
                );
                let d_rect = Rect::from_min_size(
                    Pos2::new(
                        (rect.max.x - 14.0 - 22.0).round(),
                        (row.center().y - 13.0).round(),
                    ),
                    Vec2::new(22.0, 26.0),
                );
                painter.image(sidebar_icons.shortcut_key_d.id(), d_rect, uv, Color32::WHITE);
                if resp.clicked() {
                    chosen_multi = Some(HomeDraftMenuAction::Delete);
                    close_multi = true;
                }
            });

        let clicked_out = ui.input(|i| {
            i.pointer.primary_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !pop_rect.contains(p))
        });
        if chosen_multi == Some(HomeDraftMenuAction::Delete) {
            state.pending_move_to_trash = Some(PendingMoveToTrash::Selected);
        }
        if close_multi || (!opened_multi_ctx_this_frame && clicked_out) {
            state.multi_ctx_menu = None;
        }
    }

    // Project context menu (`LVMenu` `#303030`, `r=8`, `w=137`, `h=109`):
    // `Rename`, `1px #404040` divider, `Duplicate`, `Delete` + right-aligned `D.svg` shortcut.
    if let Some(ctx_menu) = state.project_ctx_menu.clone() {
        let screen = ui.ctx().content_rect();
        let menu_w = 137.0;
        let menu_h = 109.0;
        let pop_pos = Pos2::new(
            ctx_menu
                .pos
                .x
                .clamp(screen.min.x + 8.0, (screen.max.x - menu_w - 8.0).max(8.0))
                .round(),
            ctx_menu
                .pos
                .y
                .clamp(screen.min.y + 8.0, (screen.max.y - menu_h - 8.0).max(8.0))
                .round(),
        );
        let pop_rect = Rect::from_min_size(pop_pos, Vec2::new(menu_w, menu_h));
        let mut close_ctx = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let mut chosen_action: Option<HomeDraftMenuAction> = if ui.input(|i| {
            i.key_pressed(egui::Key::D)
                || i.key_pressed(egui::Key::Delete)
                || i.key_pressed(egui::Key::Backspace)
        }) {
            close_ctx = true;
            Some(HomeDraftMenuAction::Delete)
        } else {
            None
        };

        egui::Area::new(egui::Id::NULL.with("home_project_context_menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(pop_pos)
            .interactable(true)
            .show(ui.ctx(), |ui| {
                let (rect, _) = ui.allocate_exact_size(pop_rect.size(), Sense::hover());
                let painter = ui.painter();
                // Soft CapCut `LVMenu` `DropShadow` (`Alpha50B`)
                painter.rect_filled(
                    rect.translate(Vec2::new(0.0, 5.0)).expand(3.0),
                    CornerRadius::same(10),
                    Color32::from_rgba_unmultiplied(0, 0, 0, 52),
                );
                painter.rect_filled(
                    rect.translate(Vec2::new(0.0, 2.0)).expand(1.5),
                    CornerRadius::same(9),
                    Color32::from_rgba_unmultiplied(0, 0, 0, 72),
                );
                let menu_bg = Color32::from_rgb(0x30, 0x30, 0x30); // `LVColor.Fill_Background_Level4`
                painter.rect(
                    rect,
                    CornerRadius::same(8),
                    menu_bg,
                    Stroke::new(1.0, Color32::from_rgb(0x1E, 0x1E, 0x20)), // `LVColor.Line_Level0`
                    egui::StrokeKind::Inside,
                );
                painter.rect_stroke(
                    rect.shrink(1.0),
                    CornerRadius::same(7),
                    Stroke::new(1.0, Color32::from_rgb(0x3B, 0x3B, 0x3E)), // `LVColor.Line_Level3`
                    egui::StrokeKind::Inside,
                );

                let mut y = rect.min.y + 4.0; // `contentPadding (6) - menuSpacing/2 (2) = 4`
                for item in HOME_DRAFT_MENU_ITEMS {
                    if item.divider_before {
                        paint_crisp_rect(
                            painter,
                            Rect::from_min_size(
                                Pos2::new((rect.min.x + 6.0).round(), (y + 2.0).round()),
                                Vec2::new(rect.width() - 12.0, 1.0),
                            ),
                            Color32::from_rgb(0x40, 0x40, 0x40), // `LVColor.White0A` over `#303030`
                        );
                        y += 5.0; // `LVMenuSeparator`: `menuSpacing (4) + separatorLineHeight (1)`
                    }
                    let row = Rect::from_min_size(
                        Pos2::new(rect.min.x + 6.0, y),
                        Vec2::new(rect.width() - 12.0, 32.0), // exact `menuItemHeight: 32`
                    );
                    let resp = ui.interact(
                        row,
                        egui::Id::NULL.with(("home_proj_ctx_item", item.key)),
                        Sense::click(),
                    );
                    let rbg = if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        let hover_pill = row.shrink2(Vec2::new(0.0, 2.0)); // `menuSpacing / 2`
                        let hb = Color32::from_rgb(0x42, 0x42, 0x46); // `Alpha8W_White_008` over `#303030`
                        painter.rect_filled(hover_pill, CornerRadius::same(4), hb);
                        hb
                    } else {
                        menu_bg
                    };
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new((rect.min.x + 14.0).round(), row.center().y.round()),
                        item.label,
                        11.5,
                        CtWeight::SemiBold, // `LVFont.ButtonSemibold11`
                        Color32::from_rgb(0xFA, 0xFA, 0xFA),
                        rbg,
                    );
                    if item.has_shortcut_d {
                        let d_rect = Rect::from_min_size(
                            Pos2::new(
                                (rect.max.x - 14.0 - 22.0).round(),
                                (row.center().y - 13.0).round(),
                            ),
                            Vec2::new(22.0, 26.0), // exact `VEShortcutToolTipMenuItem` `height: 26`
                        );
                        painter.image(
                            sidebar_icons.shortcut_key_d.id(),
                            d_rect,
                            uv,
                            Color32::WHITE,
                        );
                    }
                    if resp.clicked() {
                        chosen_action = Some(item.action);
                        close_ctx = true;
                    }
                    y += 32.0;
                }
            });

        let clicked_out = ui.input(|i| {
            i.pointer.primary_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !pop_rect.contains(p))
        });
        if let Some(act) = chosen_action {
            let root = state.projects_root.clone();
            let now = ui.input(|i| i.time);
            match act {
                HomeDraftMenuAction::Rename => {
                    if let Some(p) = state
                        .saved_projects
                        .iter()
                        .find(|p| p.draft_id == ctx_menu.draft_id)
                    {
                        state.renaming_project_id = Some(p.draft_id.clone());
                        state.rename_project_draft = p.draft_name.clone();
                        state.rename_project_focus_req = true;
                    }
                }
                HomeDraftMenuAction::Duplicate => {
                    if timeline::duplicate_saved_project(&root, &ctx_menu.draft_id).is_ok() {
                        state.refresh_projects(&root);
                        state.show_toast("Project duplicated", now);
                    }
                }
                HomeDraftMenuAction::Delete => {
                    state.pending_move_to_trash =
                        Some(PendingMoveToTrash::Single(ctx_menu.draft_id.clone()));
                }
            }
        }
        if close_ctx || (!opened_ctx_this_frame && clicked_out) {
            state.project_ctx_menu = None;
        }
    }

    // Exact CapCut REA `VEModeMenu` / `LVMenu` dropdown (`w=98, h=62, r=8, bg=#303030`, 2×28px rows):
    // Rendered on `Order::Foreground` so it floats unclipped over the `menuBar` and empty state.
    if state.project_view_menu_open {
        if !view_rect.intersects(clip_rect) || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            state.project_view_menu_open = false;
        } else {
            let popup_pos = Pos2::new((view_rect.min.x - 19.0).round(), (view_rect.max.y + 1.0).round());
            let popup_size = Vec2::new(98.0, 62.0);
            let popup_rect = Rect::from_min_size(popup_pos, popup_size);
            let mut close_menu = false;

            egui::Area::new(egui::Id::NULL.with("projects_view_mode_menu"))
                .order(egui::Order::Foreground)
                .fixed_pos(popup_pos)
                .interactable(true)
                .show(ui.ctx(), |ui| {
                    let (rect, _) = ui.allocate_exact_size(popup_size, Sense::hover());
                    let painter = ui.painter();

                    // Soft CapCut `LVMenu` drop shadow (`Alpha50B`)
                    painter.rect_filled(
                        rect.translate(Vec2::new(0.0, 4.0)).expand(3.0),
                        CornerRadius::same(10),
                        Color32::from_rgba_unmultiplied(0, 0, 0, 56),
                    );
                    painter.rect_filled(
                        rect.translate(Vec2::new(0.0, 2.0)).expand(1.5),
                        CornerRadius::same(9),
                        Color32::from_rgba_unmultiplied(0, 0, 0, 72),
                    );

                    // Exact CapCut `LVMenu` container: `#303030`, `radius: 8`, `1px #242424` outer edge.
                    let menu_bg = Color32::from_rgb(48, 48, 48);
                    painter.rect(
                        rect,
                        CornerRadius::same(8),
                        menu_bg,
                        Stroke::new(1.0, Color32::from_rgb(36, 36, 36)),
                        egui::StrokeKind::Inside,
                    );

                    let options = [("Grid", false), ("List", true)];
                    for (idx, (label, is_list)) in options.into_iter().enumerate() {
                        let row_rect = Rect::from_min_size(
                            Pos2::new(rect.min.x + 4.0, (rect.min.y + 3.0 + (idx as f32) * 28.0).round()),
                            Vec2::new(rect.width() - 8.0, 28.0),
                        );
                        let resp = ui.interact(
                            row_rect,
                            egui::Id::NULL.with(("projects_mode_opt", label)),
                            Sense::click(),
                        );
                        let row_bg = if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            let hover_pill = row_rect.shrink2(Vec2::new(0.0, 1.0));
                            painter.rect_filled(
                                hover_pill,
                                CornerRadius::same(4),
                                Color32::from_rgba_unmultiplied(255, 255, 255, 20), // `Alpha8W_White_008`
                            );
                            Color32::from_rgb(64, 64, 64)
                        } else {
                            menu_bg
                        };

                        if state.project_list_mode == is_list {
                            let check_rect = Rect::from_min_size(
                                Pos2::new(row_rect.min.x, (row_rect.center().y - 14.0).round()),
                                Vec2::splat(28.0),
                            );
                            painter.image(
                                sidebar_icons.projects_menu_check.id(),
                                check_rect,
                                uv,
                                Color32::WHITE,
                            );
                        }
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new((rect.min.x + 34.0).round(), row_rect.center().y.round()),
                            label,
                            11.0,
                            CtWeight::Medium,
                            Color32::from_rgb(250, 250, 250),
                            row_bg,
                        );
                        if resp.clicked() {
                            state.project_list_mode = is_list;
                            close_menu = true;
                        }
                    }
                });

            // Close when clicking outside both the popup and the view toggle button.
            let clicked_outside = ui.input(|i| {
                i.pointer.primary_pressed()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|p| !popup_rect.contains(p) && !view_rect.contains(p))
            });
            if close_menu || clicked_outside {
                state.project_view_menu_open = false;
            }
        }
    }
    open_project_id
}

fn paint_project_cover_thumb(
    ui: &egui::Ui,
    rect: Rect,
    radius: u8,
    proj: &timeline::SavedProjectSummary,
    cover_cache: &mut ProjectCoverTextureCache,
) {
    // Exact CapCut `HomePageDraftBoxItem.qml` (`color: LVColor.Black00`): empty drafts render a
    // clean pure-black `#000000` rounded square with zero placeholder icon inside.
    ui.painter()
        .rect_filled(rect, CornerRadius::same(radius), Color32::BLACK);
    if let Some(tex_id) = cover_cache.get_or_load(
        ui.ctx(),
        &proj.draft_id,
        proj.modified_at_us,
        proj.cover_path.as_deref(),
    ) {
        ui.painter().image(
            tex_id,
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }
}

/// Moves every currently selected project in `state.selected_project_ids` to Trash, refreshes Home,
/// clears multi-select mode, and shows CapCut's centered white pill toast.
fn trash_selected_projects(state: &mut HomeWorkspaceState, now: f64) {
    let root = state.projects_root.clone();
    let ids: Vec<String> = state.selected_project_ids.iter().cloned().collect();
    let mut moved = 0usize;
    for id in ids {
        if timeline::move_project_to_trash(&root, &id).is_ok() {
            moved += 1;
        }
    }
    state.clear_project_selection();
    if moved > 0 {
        state.refresh_projects(&root);
        let msg = if moved == 1 {
            "Moved to Trash".to_owned()
        } else {
            format!("Moved {moved} projects to Trash")
        };
        state.show_toast(msg, now);
    }
}

/// Computes the screen rect of CapCut's bottom floating white `multiOpertaionBar` (`h=32`,
/// `bottomMargin: 32`, horizontally centered inside `content_clip`).
fn compute_multi_operation_bar_rect(
    ui: &egui::Ui,
    cleartype_text: &mut ClearTypeTextCache,
    content_clip: Rect,
    selected_count: usize,
) -> Option<Rect> {
    if selected_count == 0 {
        return None;
    }
    let label = format!("{selected_count} selected");
    let pill_bg = Color32::from_rgb(0xE7, 0xE7, 0xE7);
    let label_fg = Color32::from_rgb(0x07, 0x07, 0x09);
    let text_w = cleartype_text
        .measure_width(ui, &label, 11.5, CtWeight::SemiBold, label_fg, pill_bg)
        .ceil();
    // Compact `operationBarLayout`:
    // leftMargin 10 + (12 checkbox + 6 gap + text_w) + 16 + 1 divider + 16 + 24 delete + 16 + 24 cancel + 10 rightMargin.
    let bar_w = (10.0 + 12.0 + 6.0 + text_w + 16.0 + 1.0 + 16.0 + 24.0 + 16.0 + 24.0 + 10.0).round();
    let bar_h = 32.0;
    let x = (content_clip.center().x - bar_w * 0.5).round();
    let y = (content_clip.max.y - 32.0 - bar_h).round();
    Some(Rect::from_min_size(Pos2::new(x, y), Vec2::new(bar_w, bar_h)))
}

/// Renders the floating bottom light multi-operation action pill bar
/// (`h=32, r=8, bg=#E7E7E7`, soft drop shadow, `[✓ 2 selected | Delete | Cancel]`).
fn show_multi_operation_bar(
    ui: &egui::Ui,
    content_clip: Rect,
    state: &mut HomeWorkspaceState,
    sidebar_icons: &SidebarIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let selected_count = state.selected_project_ids.len();
    let Some(bar_rect) = compute_multi_operation_bar_rect(
        ui,
        cleartype_text,
        content_clip,
        selected_count,
    ) else {
        return;
    };
    let visible_projects = state.visible_projects();
    let total_vis = visible_projects.len();
    let sel_vis = visible_projects
        .iter()
        .filter(|p| state.selected_project_ids.contains(&p.draft_id))
        .count();
    let all_selected = total_vis > 0 && sel_vis == total_vis;
    let label = format!("{selected_count} selected");
    let pill_bg = Color32::from_rgb(0xE7, 0xE7, 0xE7); // `LVColor.Alpha90W` over `#090909`
    let label_fg = Color32::from_rgb(0x07, 0x07, 0x09); // `LVColor.Black0` (16.28:1 contrast)
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

    let mut toggle_all = false;
    let mut delete_clicked = false;
    let mut cancel_clicked = false;

    egui::Area::new(egui::Id::NULL.with("home_projects_multi_op_bar"))
        .order(egui::Order::Foreground)
        .fixed_pos(bar_rect.min)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(bar_rect.size(), Sense::click());
            let painter = ui.painter();

            // Soft CapCut `DropShadow` (`Alpha50B`)
            let shadow = egui::Shadow {
                offset: [0, 6],
                blur: 20,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 110),
            };
            painter.add(shadow.as_shape(rect, CornerRadius::same(8)));
            painter.rect_filled(rect, CornerRadius::same(8), pill_bg);

            let cy = rect.center().y.round();
            let mut x = (rect.min.x + 10.0).round();

            // 1. Select-all checkbox (`12×12`) + `6px` gap + `"N selected"` text (`11.5px` SemiBold).
            let cb_rect = Rect::from_min_size(Pos2::new(x, (cy - 6.0).round()), Vec2::splat(12.0));
            let cb_resp = ui.interact(
                cb_rect.expand(4.0),
                egui::Id::NULL.with("multi_bar_select_all_cb"),
                Sense::click(),
            );
            if cb_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let cb_tex = if all_selected {
                &sidebar_icons.multi_cb_checked
            } else {
                &sidebar_icons.multi_cb_partial
            };
            painter.image(cb_tex.id(), cb_rect, uv, Color32::WHITE);
            if cb_resp.clicked() {
                toggle_all = true;
            }
            x += 12.0 + 6.0;

            let text_w = cleartype_text
                .measure_width(ui, &label, 11.5, CtWeight::SemiBold, label_fg, pill_bg)
                .ceil();
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(x, cy),
                &label,
                11.5,
                CtWeight::SemiBold,
                label_fg,
                pill_bg,
            );
            x += text_w + 16.0;

            // 2. Vertical `1×12` divider (`LVColor.Text_Secondary` subtle grey on `#E7E7E7`).
            paint_crisp_rect(
                painter,
                Rect::from_min_size(Pos2::new(x.round(), (cy - 6.0).round()), Vec2::new(1.0, 12.0)),
                Color32::from_rgb(0xC2, 0xC2, 0xC2),
            );
            x += 1.0 + 16.0;

            // 3. Action buttons (`24×24`, `radius: 4`, `#FFFFFF` hover mask, `spacing: 16`):
            //    Delete (`delete.svg`), Cancel (`cancel.svg`).
            let btns: [(&str, &egui::TextureHandle, &str); 2] = [
                ("multi_bar_delete_btn", &sidebar_icons.multi_bar_delete, "Delete"),
                ("multi_bar_cancel_btn", &sidebar_icons.multi_bar_cancel, "Cancel"),
            ];
            for (idx, (id_salt, tex, tip)) in btns.into_iter().enumerate() {
                let btn_rect = Rect::from_min_size(
                    Pos2::new(x.round(), (cy - 12.0).round()),
                    Vec2::splat(24.0),
                );
                let resp = ui.interact(btn_rect, egui::Id::NULL.with(id_salt), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    painter.rect_filled(btn_rect, CornerRadius::same(4), Color32::WHITE);
                }
                painter.image(tex.id(), btn_rect, uv, Color32::WHITE);
                if resp.clicked() {
                    if idx == 0 {
                        delete_clicked = true;
                    } else {
                        cancel_clicked = true;
                    }
                }
                let _ = resp.on_hover_text(tip);
                x += 24.0 + 16.0;
            }
        });

    if toggle_all {
        if all_selected {
            state.clear_project_selection();
        } else {
            for p in &visible_projects {
                state.selected_project_ids.insert(p.draft_id.clone());
            }
        }
    } else if delete_clicked {
        state.pending_move_to_trash = Some(PendingMoveToTrash::Selected);
    } else if cancel_clicked {
        state.clear_project_selection();
    }
}

/// Renders CapCut `10.1.0.4336`'s exact `moveToRecycleBinConfirmCom` (`LVAlertDialog.qml`,
/// `280×202`, `#262626`, `radius: 8`, centered yellow warning triangle + AlurStudio badge,
/// `"Move to Trash?"`, `"Items moved to Trash will appear here and be\ndeleted after 30 days."`,
/// `[OK] [Cancel]`) over a full-window translucent scrim.
fn show_move_to_trash_confirm_modal(
    ui: &egui::Ui,
    state: &mut HomeWorkspaceState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let Some(pending) = state.pending_move_to_trash.clone() else {
        return;
    };
    let full_rect = ui.ctx().content_rect();
    let mut confirm_clicked = ui.input(|i| i.key_pressed(egui::Key::Enter));
    let mut cancel_clicked = ui.input(|i| i.key_pressed(egui::Key::Escape));

    // Full-window modal dim scrim (`Order::Tooltip`, sits over the floating `N selected` pill).
    egui::Area::new(egui::Id::NULL.with("home_move_to_trash_scrim"))
        .order(egui::Order::Tooltip)
        .fixed_pos(full_rect.min)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (r, _) = ui.allocate_exact_size(full_rect.size(), Sense::click_and_drag());
            ui.painter().rect_filled(
                r,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 128),
            );
        });

    let modal_w = 280.0;
    let modal_h = 202.0;
    let modal_pos = Pos2::new(
        (full_rect.center().x - modal_w * 0.5).round(),
        (full_rect.center().y - modal_h * 0.5).round(),
    );
    let modal_bg = Color32::from_rgb(0x26, 0x26, 0x26); // `LVColor.Fill_Background_Level3`
    let sub_fg = Color32::from_rgb(0x9E, 0x9E, 0x9E); // `LVColor.Text_Tertiary` (5.65:1 PASS)

    let alert_tex_id = state
        .alert_dialog_icon
        .0
        .get_or_insert_with(|| {
            ui.ctx().load_texture(
                "alur_alert_dialog_icon_64",
                icons::render_alert_dialog_icon_image(),
                TextureOptions::LINEAR,
            )
        })
        .id();

    egui::Area::new(egui::Id::NULL.with("home_move_to_trash_dialog"))
        .order(egui::Order::Debug)
        .fixed_pos(modal_pos)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(modal_w, modal_h), Sense::hover());
            let painter = ui.painter();

            let shadow = egui::Shadow {
                offset: [0, 8],
                blur: 24,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 160),
            };
            painter.add(shadow.as_shape(rect, CornerRadius::same(8)));
            painter.rect_filled(rect, CornerRadius::same(8), modal_bg);
            painter.rect_stroke(
                rect,
                CornerRadius::same(8),
                Stroke::new(1.0, Color32::from_rgb(0x32, 0x33, 0x33)), // exact CapCut border `#323333`
                egui::StrokeKind::Inside,
            );

            // Exact `LVAlertDialog.qml` `alertLogo` (`64×64` centered at `y = +16`):
            // supersampled analytical SDF yellow gradient warning triangle + white rim + tapered `!`
            // + `31.2×31.2` bottom-right white rounded-square badge with AlurStudio brand mark.
            let icon_rect = Rect::from_min_size(
                Pos2::new((rect.center().x - 32.0).round(), (rect.min.y + 16.0).round()),
                Vec2::splat(64.0),
            );
            painter.image(
                alert_tex_id,
                icon_rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );

            // Title (`LVFont.H5Headline16` centered `#FFFFFF`, `16px` below `64×64` icon)
            let title_y = (rect.min.y + 105.0).round();
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(rect.center().x.round(), title_y),
                "Move to Trash?",
                16.0,
                CtWeight::SemiBold,
                Color32::WHITE,
                modal_bg,
            );

            // Two-line subtitle (`LVFont.ButtonRegular11` `#9E9E9E` centered)
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(rect.center().x.round(), (rect.min.y + 128.0).round()),
                "Items moved to Trash will appear here and be",
                11.0,
                CtWeight::Regular,
                sub_fg,
                modal_bg,
            );
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(rect.center().x.round(), (rect.min.y + 142.0).round()),
                "deleted after 30 days.",
                11.0,
                CtWeight::Regular,
                sub_fg,
                modal_bg,
            );

            // Exact `LVButton.qml` button row (`implicitHeight: 22`, `w=120`, `gap: 8`, `margin: 16`, `r=4`).
            let btn_w = 120.0;
            let btn_h = 22.0;
            let btn_y = (rect.max.y - 16.0 - btn_h).round();
            let ok_rect = Rect::from_min_size(
                Pos2::new((rect.min.x + 16.0).round(), btn_y),
                Vec2::new(btn_w, btn_h),
            );
            let cancel_rect = Rect::from_min_size(
                Pos2::new((ok_rect.max.x + 8.0).round(), btn_y),
                Vec2::new(btn_w, btn_h),
            );

            let ok_resp = ui.interact(
                ok_rect,
                egui::Id::NULL.with("home_move_to_trash_ok_btn"),
                Sense::click(),
            );
            let ok_bg = if ok_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x19, 0xCE, 0xD9)
            } else {
                Color32::from_rgb(0x00, 0xC1, 0xCD)
            };
            painter.rect_filled(ok_rect, CornerRadius::same(4), ok_bg);
            cleartype_text.paint_center_w(
                ui,
                ok_rect.center().round(),
                "OK",
                11.0,
                CtWeight::SemiBold,
                Color32::WHITE, // exact CapCut `LVButton.qml` `LVColor.White0`
                ok_bg,
            );
            if ok_resp.clicked() {
                confirm_clicked = true;
            }

            let cancel_resp = ui.interact(
                cancel_rect,
                egui::Id::NULL.with("home_move_to_trash_cancel_btn"),
                Sense::click(),
            );
            let cancel_bg = if cancel_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x5C, 0x5C, 0x60)
            } else {
                Color32::from_rgb(0x4F, 0x4F, 0x4F)
            };
            painter.rect_filled(cancel_rect, CornerRadius::same(4), cancel_bg);
            cleartype_text.paint_center_w(
                ui,
                cancel_rect.center().round(),
                "Cancel",
                11.0,
                CtWeight::SemiBold,
                Color32::WHITE,
                cancel_bg,
            );
            if cancel_resp.clicked() {
                cancel_clicked = true;
            }
        });

    if confirm_clicked {
        let now = ui.input(|i| i.time);
        state.pending_move_to_trash = None;
        match pending {
            PendingMoveToTrash::Single(draft_id) => {
                let root = state.projects_root.clone();
                if timeline::move_project_to_trash(&root, &draft_id).is_ok() {
                    state.refresh_projects(&root);
                    state.show_toast("Moved to Trash", now);
                }
            }
            PendingMoveToTrash::Selected => {
                trash_selected_projects(state, now);
            }
        }
    } else if cancel_clicked {
        state.pending_move_to_trash = None;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HomeDraftMenuAction {
    Rename,
    Duplicate,
    Delete,
}

#[derive(Debug, Clone, Copy)]
struct HomeDraftMenuItemSpec {
    key: &'static str,
    label: &'static str,
    action: HomeDraftMenuAction,
    has_shortcut_d: bool,
    divider_before: bool,
}

/// Home project context menu item list (3 local actions + 1 divider between `Rename` & `Duplicate`).
const HOME_DRAFT_MENU_ITEMS: [HomeDraftMenuItemSpec; 3] = [
    HomeDraftMenuItemSpec {
        key: "rename",
        label: "Rename",
        action: HomeDraftMenuAction::Rename,
        has_shortcut_d: false,
        divider_before: false,
    },
    HomeDraftMenuItemSpec {
        key: "duplicate",
        label: "Duplicate",
        action: HomeDraftMenuAction::Duplicate,
        has_shortcut_d: false,
        divider_before: true,
    },
    HomeDraftMenuItemSpec {
        key: "delete",
        label: "Delete",
        action: HomeDraftMenuAction::Delete,
        has_shortcut_d: true,
        divider_before: false,
    },
];

/// Sanitizes inline project rename input to match CapCut `HomePageDraftBoxItem.qml` (`onTextChanged`):
/// strips leading `.` characters, removes illegal filesystem characters (`\/:*?"<>|\r\n`), and
/// enforces the 50-character `maxDraftNameCount` limit.
fn sanitize_project_name_input(raw: &str) -> String {
    let stripped: String = raw
        .chars()
        .filter(|c| !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\r' | '\n'))
        .collect();
    let no_leading_dots = stripped.trim_start_matches('.');
    no_leading_dots.chars().take(50).collect()
}

/// CapCut `Text.ElideMiddle` helper (`HomePageDraftBoxItem.qml` `elide: Text.ElideMiddle`).
fn fit_home_middle_ellipsis(
    ui: &egui::Ui,
    ct: &mut ClearTypeTextCache,
    text: &str,
    size: f32,
    weight: CtWeight,
    fg: Color32,
    bg: Color32,
    max_w: f32,
) -> String {
    if ct.measure_width(ui, text, size, weight, fg, bg) <= max_w {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= 3 {
        return "...".to_owned();
    }
    let mut keep = chars.len() - 1;
    while keep >= 2 {
        let left_len = keep.div_ceil(2);
        let right_len = keep - left_len;
        let mut cand = String::with_capacity(text.len());
        for &c in &chars[..left_len] {
            cand.push(c);
        }
        cand.push_str("...");
        for &c in &chars[chars.len() - right_len..] {
            cand.push(c);
        }
        if ct.measure_width(ui, &cand, size, weight, fg, bg) <= max_w {
            return cand;
        }
        keep -= 1;
    }
    "...".to_owned()
}

fn fit_home_ellipsis(
    ui: &egui::Ui,
    ct: &mut ClearTypeTextCache,
    text: &str,
    size: f32,
    weight: CtWeight,
    fg: Color32,
    bg: Color32,
    max_w: f32,
) -> String {
    fit_home_middle_ellipsis(ui, ct, text, size, weight, fg, bg, max_w)
}

fn paint_inline_project_rename(
    ui: &mut egui::Ui,
    edit_rect: Rect,
    draft_id: &str,
    draft: &mut String,
    focus_req: &mut bool,
    commit_rename: &mut Option<(String, String)>,
    cancel_rename: &mut bool,
) {
    // Exact CapCut `HomePageDraftBoxItem.qml` `projTitle`: `height: 20, radius: 3`,
    // `Fill_Background_Level3` (`#2B2B2E`), cyan `#00C1CD` caret, auto-select-all on trigger.
    ui.painter().rect(
        edit_rect,
        CornerRadius::same(3),
        Color32::from_rgb(0x2B, 0x2B, 0x2E),
        Stroke::new(1.0, Color32::from_rgb(0x4A, 0x4A, 0x50)),
        egui::StrokeKind::Inside,
    );
    let inner = edit_rect.shrink2(Vec2::new(4.0, 2.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
    {
        let vis = &mut child.style_mut().visuals;
        vis.extreme_bg_color = Color32::TRANSPARENT;
        vis.selection.bg_fill = Color32::from_rgba_unmultiplied(0x00, 0xC1, 0xCD, 96);
        vis.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        vis.text_cursor.stroke = Stroke::new(1.6, Color32::from_rgb(0x00, 0xC1, 0xCD));
    }
    let te_id = egui::Id::NULL.with(("home_proj_rename_edit", draft_id));
    let output = egui::TextEdit::singleline(draft)
        .id(te_id)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .desired_width(inner.width())
        .char_limit(50)
        .font(FontId::new(12.0, FontFamily::Name(BODY_FONT_FAMILY.into())))
        .text_color(Color32::from_rgb(0xE0, 0xE0, 0xE0))
        .show(&mut child);
    let sanitized = sanitize_project_name_input(draft);
    if sanitized != *draft {
        *draft = sanitized;
    }
    if *focus_req {
        output.response.request_focus();
        let mut state = output.state;
        let len = draft.chars().count();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(0),
            egui::text::CCursor::new(len),
        )));
        state.store(child.ctx(), output.response.id);
        *focus_req = false;
    }
    let commit = ui.input(|i| i.key_pressed(egui::Key::Enter))
        || (ui.input(|i| i.pointer.primary_pressed())
            && ui
                .input(|i| i.pointer.interact_pos())
                .is_some_and(|p| !edit_rect.contains(p)));
    let cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));
    if commit {
        let trimmed = sanitize_project_name_input(draft).trim().to_owned();
        if !trimmed.is_empty() {
            *commit_rename = Some((draft_id.to_owned(), trimmed));
        } else {
            *cancel_rename = true;
        }
    } else if cancel {
        *cancel_rename = true;
    }
}

/// Renders CapCut `10.1.0.4336`'s exact centered top white pill toast (`"Saved to project"`,
/// Screenshot 4: `#FFFFFF`, `r=14`, `h=28`, soft shadow, `#141414` `12px` Medium, `2.5s` auto-dismiss).
fn show_home_toast_pill(
    ui: &egui::Ui,
    area: Rect,
    state: &mut HomeWorkspaceState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    const TOAST_TOTAL_SECS: f64 = 2.5;
    const TOAST_FADE_SECS: f64 = 0.25;
    let Some((msg, shown_at)) = state.home_toast.clone() else {
        return;
    };
    let now = ui.input(|i| i.time);
    let elapsed = (now - shown_at).max(0.0);
    if elapsed >= TOAST_TOTAL_SECS {
        state.home_toast = None;
        return;
    }
    let alpha_f = if elapsed > TOAST_TOTAL_SECS - TOAST_FADE_SECS {
        ((TOAST_TOTAL_SECS - elapsed) / TOAST_FADE_SECS).clamp(0.0, 1.0) as f32
    } else {
        1.0
    };
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(
        if alpha_f < 0.99 { 16 } else { 80 },
    ));

    let bg = Color32::from_rgba_unmultiplied(255, 255, 255, (255.0 * alpha_f).round() as u8);
    let fg = Color32::from_rgba_unmultiplied(0x14, 0x14, 0x14, (255.0 * alpha_f).round() as u8);
    let tw = cleartype_text.measure_width(
        ui,
        &msg,
        12.0,
        CtWeight::Medium,
        Color32::from_rgb(0x14, 0x14, 0x14),
        Color32::WHITE,
    );
    let pill_w = (tw + 28.0).round().max(108.0);
    let pill_h = 28.0;
    let left = (area.min.x + LayoutMetrics::HERO_CONTENT_LEFT).round();
    let content_right = (area.max.x - 60.0).max(left + 320.0).round();
    let cx = ((left + content_right) * 0.5).round();
    let pill_pos = Pos2::new((cx - pill_w * 0.5).round(), (area.min.y + 2.0).round());

    egui::Area::new(egui::Id::NULL.with("home_saved_toast_pill"))
        .order(egui::Order::Tooltip)
        .fixed_pos(pill_pos)
        .interactable(false)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(pill_w, pill_h), Sense::hover());
            let shadow = egui::Shadow {
                offset: [0, 3],
                blur: 14,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, (70.0 * alpha_f).round() as u8),
            };
            ui.painter().add(shadow.as_shape(rect, CornerRadius::same(14)));
            ui.painter().rect_filled(rect, CornerRadius::same(14), bg);
            cleartype_text.paint_center_w(
                ui,
                rect.center().round(),
                &msg,
                12.0,
                CtWeight::Medium,
                fg,
                Color32::WHITE,
            );
        });
}

fn paint_projects_toolbar_btn(
    ui: &mut egui::Ui,
    rect: Rect,
    id_salt: &str,
    active: bool,
) -> (Response, Color32) {
    let resp = ui.interact(rect, egui::Id::NULL.with(id_salt), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    // Exact CapCut REA: `#29292d` resting, `#1ffafafa` hover overlay -> `rgb(68, 68, 72)`.
    let bg = if active {
        Color32::from_rgb(28, 52, 58)
    } else if resp.hovered() {
        Color32::from_rgb(68, 68, 72)
    } else {
        Color32::from_rgb(41, 41, 45) // exact CapCut REA `#29292d`
    };
    ui.painter().rect_filled(rect, CornerRadius::same(4), bg);
    (resp, bg)
}

/// Exact CapCut REA `LVColor.Alpha10B` (`#1A000000` -> `26/255`) idle/press overlay opacity.
const CREATE_BANNER_IDLE_DARK_ALPHA: f32 = 26.0 / 255.0;
/// Exact CapCut REA `LVColor.White0A` (`#14FAFAFA` -> `20/255`) 1px border overlay opacity.
const CREATE_BANNER_BORDER_WHITE_ALPHA: f32 = 20.0 / 255.0;

/// Dense 25×7 color field extracted from CapCut's `start_project_background.jpg` sheen and
/// reconstructed smoothly with Catmull-Rom bicubic interpolation (zero bilinear creases).
const CYAN_BANNER_GRID: [[[u8; 3]; 25]; 7] = [
    [[116,239,251], [107,236,250], [101,234,251], [92,233,249], [86,231,249], [78,228,249], [72,227,249], [64,222,248], [63,223,247], [72,223,248], [86,225,249], [108,228,251], [129,233,253], [145,237,254], [149,236,252], [147,236,254], [139,235,251], [130,231,249], [115,228,246], [90,219,241], [69,211,235], [50,205,234], [37,201,232], [30,196,231], [25,195,232]],
    [[112,238,252], [107,237,251], [99,235,251], [92,231,250], [84,231,249], [77,228,249], [70,224,248], [63,223,249], [54,222,248], [51,219,246], [54,219,247], [66,221,249], [91,226,250], [117,231,252], [134,234,251], [140,236,252], [133,233,249], [121,230,247], [102,223,240], [81,216,236], [60,209,233], [44,203,230], [34,199,231], [30,196,231], [26,195,230]],
    [[111,239,252], [105,237,252], [97,234,250], [91,232,250], [82,230,250], [75,227,250], [66,225,247], [59,223,248], [53,221,248], [45,218,248], [39,217,247], [38,216,248], [48,217,246], [72,222,250], [100,226,248], [121,230,250], [124,230,246], [110,226,241], [92,220,236], [73,214,231], [55,209,230], [43,203,227], [35,200,229], [29,198,229], [26,196,232]],
    [[109,237,250], [102,235,250], [96,233,251], [86,231,250], [80,229,249], [73,227,249], [65,223,248], [58,222,249], [50,220,246], [43,217,246], [36,215,247], [28,212,246], [25,212,245], [32,212,245], [51,216,246], [81,221,246], [101,227,242], [99,223,238], [83,221,234], [66,214,229], [52,207,225], [42,204,227], [37,203,229], [30,199,230], [26,196,231]],
    [[106,236,250], [99,235,251], [92,233,250], [85,230,249], [78,229,250], [70,226,249], [63,223,247], [56,222,248], [48,219,247], [42,217,248], [34,215,246], [25,212,245], [20,210,246], [14,210,244], [18,208,245], [38,211,245], [66,218,241], [78,219,236], [76,219,230], [61,215,227], [47,209,221], [41,206,225], [37,203,227], [32,202,227], [25,198,232]],
    [[104,236,249], [97,234,250], [91,232,250], [83,230,250], [76,226,249], [69,225,248], [59,223,248], [53,221,248], [45,219,246], [37,216,248], [31,214,246], [24,212,247], [16,208,245], [9,207,244], [2,205,245], [8,206,243], [26,211,241], [49,216,238], [59,217,228], [55,216,224], [50,212,221], [41,209,222], [37,206,224], [33,200,227], [28,199,229]],
    [[102,235,249], [96,233,251], [89,229,249], [80,229,249], [71,227,249], [64,222,247], [57,222,249], [51,221,247], [42,218,247], [36,214,247], [28,213,247], [21,211,247], [15,209,244], [7,206,244], [1,204,244], [1,204,244], [7,206,243], [21,209,239], [37,213,232], [47,214,224], [46,213,219], [41,211,219], [37,208,223], [32,204,223], [28,200,228]],
];

#[inline]
fn catmull_rom(p0: f32, p1: f32, p2: f32, p3: f32, t: f32) -> f32 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * p1)
        + (-p0 + p2) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}

#[inline]
fn sample_cyan_banner_raw_rgb(u: f32, v: f32) -> [f32; 3] {
    const GW: usize = 25;
    const GH: usize = 7;
    let fx = u.clamp(0.0, 1.0) * ((GW - 1) as f32);
    let fy = v.clamp(0.0, 1.0) * ((GH - 1) as f32);
    let ix = (fx.floor() as usize).min(GW - 2);
    let iy = (fy.floor() as usize).min(GH - 2);
    let tx = fx - ix as f32;
    let ty = fy - iy as f32;

    let mut out = [0.0_f32; 3];
    for ch in 0..3 {
        let mut rows = [0.0_f32; 4];
        for (k, dy) in [-1_isize, 0, 1, 2].into_iter().enumerate() {
            let yy = (iy as isize + dy).clamp(0, (GH - 1) as isize) as usize;
            let x0 = (ix as isize - 1).clamp(0, (GW - 1) as isize) as usize;
            let x1 = ix;
            let x2 = ix + 1;
            let x3 = (ix + 2).min(GW - 1);
            rows[k] = catmull_rom(
                CYAN_BANNER_GRID[yy][x0][ch] as f32,
                CYAN_BANNER_GRID[yy][x1][ch] as f32,
                CYAN_BANNER_GRID[yy][x2][ch] as f32,
                CYAN_BANNER_GRID[yy][x3][ch] as f32,
                tx,
            );
        }
        out[ch] = catmull_rom(rows[0], rows[1], rows[2], rows[3], ty).clamp(0.0, 255.0);
    }
    out
}

/// Samples the exact interior cyan RGB of the `+ Create project` banner at normalized `(u, v)`
/// for idle (`is_bright = false`, `LVColor.Alpha10B` `#1A000000`) or hover (`is_bright = true`).
#[inline]
fn sample_cyan_banner_interior_color(u: f32, v: f32, is_bright: bool) -> Color32 {
    let raw = sample_cyan_banner_raw_rgb(u, v);
    let shade = if is_bright {
        1.0
    } else {
        1.0 - CREATE_BANNER_IDLE_DARK_ALPHA
    };
    Color32::from_rgb(
        (raw[0] * shade).round().clamp(0.0, 255.0) as u8,
        (raw[1] * shade).round().clamp(0.0, 255.0) as u8,
        (raw[2] * shade).round().clamp(0.0, 255.0) as u8,
    )
}

#[inline]
fn rounded_box_sdf(px: f32, py: f32, w: f32, h: f32, r: f32) -> f32 {
    let cx = w * 0.5;
    let cy = h * 0.5;
    let qx = (px - cx).abs() - (cx - r);
    let qy = (py - cy).abs() - (cy - r);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let inside = qx.max(qy).min(0.0);
    outside + inside - r
}

/// Builds a 1:1 physical-pixel `ColorImage` for CapCut's `+ Create project` banner with:
/// - Smooth 25×7 Catmull-Rom cyan diagonal sheen
/// - 4×4 subpixel-antialiased analytical SDF `radius = 8` rounded corners (`EMRoundedImage`)
/// - Exact `QUIShapeRectangle` `noHoverColor` (`#1A000000`) / `hoverColor` (`transparent`) +
///   `1px` `LVColor.White0A` (`#14FAFAFA`) outer rim matching CapCut's live framebuffer to ±1 RGB.
/// Pre-computes the exact initial Home `+ Create project` hero idle banner off the main thread.
#[must_use]
pub fn prewarm_hero_banner_image(win_w: f32, ppp: f32) -> (usize, usize, ColorImage) {
    let left = LayoutMetrics::HERO_CONTENT_LEFT.round();
    let content_right = (win_w - 60.0).max(left + 320.0).round();
    let logical_w = (content_right - left).max(320.0);
    let logical_h = 144.0_f32;
    let scale = ppp.max(0.5);
    let phys_w = (logical_w * scale).round().max(16.0) as usize;
    let phys_h = (logical_h * scale).round().max(16.0) as usize;
    (
        phys_w,
        phys_h,
        build_create_banner_image(phys_w, phys_h, scale, 8.0, false),
    )
}

fn build_create_banner_image(
    phys_w: usize,
    phys_h: usize,
    ppp: f32,
    radius: f32,
    is_bright: bool,
) -> ColorImage {
    let wf = phys_w as f32;
    let hf = phys_h as f32;
    let r = (radius * ppp).min(wf * 0.5).min(hf * 0.5);
    let border_w = (1.0 * ppp).max(1.0);
    let inv_w = 1.0 / (wf - 1.0).max(1.0);
    let inv_h = 1.0 / (hf - 1.0).max(1.0);
    let interior_shade = if is_bright {
        1.0
    } else {
        1.0 - CREATE_BANNER_IDLE_DARK_ALPHA
    };
    let border_shade = if is_bright {
        1.0
    } else {
        1.0 - 0.5 * CREATE_BANNER_IDLE_DARK_ALPHA
    };

    let mut rgba = vec![0u8; phys_w * phys_h * 4];
    for iy in 0..phys_h {
        let py_center = iy as f32 + 0.5;
        let v = (iy as f32 * inv_h).clamp(0.0, 1.0);
        for ix in 0..phys_w {
            let px_center = ix as f32 + 0.5;
            let sdf_c = rounded_box_sdf(px_center, py_center, wf, hf, r);
            if sdf_c > 1.0 {
                continue;
            }
            let (cov, border_frac) = if sdf_c <= -(border_w + 1.0) {
                (1.0_f32, 0.0_f32)
            } else {
                let mut inside_cnt = 0u32;
                let mut border_cnt = 0u32;
                for sy in 0..4 {
                    let py = iy as f32 + (sy as f32 + 0.5) * 0.25;
                    for sx in 0..4 {
                        let px = ix as f32 + (sx as f32 + 0.5) * 0.25;
                        let s = rounded_box_sdf(px, py, wf, hf, r);
                        if s <= 0.0 {
                            inside_cnt += 1;
                            if s > -border_w {
                                border_cnt += 1;
                            }
                        }
                    }
                }
                if inside_cnt == 0 {
                    continue;
                }
                (inside_cnt as f32 / 16.0, border_cnt as f32 / inside_cnt as f32)
            };

            let u = (ix as f32 * inv_w).clamp(0.0, 1.0);
            let raw = sample_cyan_banner_raw_rgb(u, v);
            let shade = interior_shade * (1.0 - border_frac) + border_shade * border_frac;
            let b_alpha = CREATE_BANNER_BORDER_WHITE_ALPHA * border_frac;
            let mix = |c: f32| -> u8 {
                ((c * shade) * (1.0 - b_alpha) + 250.0 * b_alpha)
                    .round()
                    .clamp(0.0, 255.0) as u8
            };
            let off = (iy * phys_w + ix) * 4;
            rgba[off] = mix(raw[0]);
            rgba[off + 1] = mix(raw[1]);
            rgba[off + 2] = mix(raw[2]);
            rgba[off + 3] = (cov * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    ColorImage::from_rgba_unmultiplied([phys_w, phys_h], &rgba)
}

/// CapCut `RecycleBinView.qml`: `fixedWidth: 512`, `fixedHeight: 435 + titleBar.height` (34 + 1px edge).
const TRASH_WINDOW_W: f32 = 512.0;
const TRASH_WINDOW_H: f32 = 470.0;

/// Renders CapCut's REA-verified `RecycleBinView` (`LVWindow`, title `pc_trash_bin` = "Trash")
/// as a separate native window: `Recently moved (N)` header + `VEModeBtn` (Grid/List) + disabled
/// clear-all button, the 30-day retention tip, and the centered `recycle_bin_empty_icon` state.
fn show_trash_window(
    ui: &mut egui::Ui,
    state: &mut HomeWorkspaceState,
    sidebar_icons: &SidebarIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let viewport_id = egui::ViewportId::from_hash_of("home_trash_window");
    let mut builder = egui::ViewportBuilder::default()
        .with_title("Trash")
        .with_inner_size([TRASH_WINDOW_W, TRASH_WINDOW_H])
        .with_min_inner_size([TRASH_WINDOW_W, TRASH_WINDOW_H])
        .with_resizable(false)
        .with_decorations(false)
        .with_transparent(false);
    if let Some(pos) = state.trash_window_pos {
        builder = builder.with_position(pos);
    }

    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let mut close_window = false;
    let mut configured_hwnd = state.trash_dwm_hwnd;
    let mut list_mode = state.trash_list_mode;
    let mut menu_open = state.trash_mode_menu_open;
    let trashed_snapshot = state.trashed_projects.clone();
    let now_us = timeline::now_unix_us();
    let mut restore_id: Option<String> = None;
    let mut delete_id: Option<String> = None;
    let mut clear_all_clicked = false;

    ui.ctx().show_viewport_immediate(viewport_id, builder, |vui, _class| {
        configured_hwnd = crate::app::configure_modal_windows_surface("Trash", configured_hwnd);
        let body_bg = Color32::from_rgb(0x1B, 0x1B, 0x1C); // `LVWindow` content surface
        let frame = egui::Frame::NONE
            .fill(body_bg)
            .stroke(Stroke::NONE)
            .inner_margin(egui::Margin::ZERO);

        egui::CentralPanel::default().frame(frame).show(vui, |ui| {
            let full = ui.max_rect();
            ui.set_min_size(full.size());
            let w = full.width();
            let at = |x: f32, y: f32| Pos2::new((full.min.x + x).round(), (full.min.y + y).round());

            // 1. `LVWindow.TitleBar` (34px `#303030`) + 1px black bottom edge.
            let title_h = 34.0;
            let title_bg = Color32::from_rgb(0x30, 0x30, 0x30);
            let title_rect = Rect::from_min_size(full.min, Vec2::new(w, title_h));
            ui.painter().rect_filled(title_rect, CornerRadius::ZERO, title_bg);
            ui.painter().rect_filled(
                Rect::from_min_size(at(0.0, title_h), Vec2::new(w, 1.0)),
                CornerRadius::ZERO,
                Color32::BLACK,
            );

            let close_rect = Rect::from_min_size(at(w - 34.0, 1.0), Vec2::splat(32.0));
            let min_rect = Rect::from_min_size(at(w - 66.0, 1.0), Vec2::splat(32.0));
            let drag_rect = Rect::from_min_max(full.min, Pos2::new(min_rect.min.x, title_rect.max.y));
            let drag_resp =
                ui.interact(drag_rect, egui::Id::NULL.with("trash_win_drag"), Sense::click_and_drag());
            if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                ui.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            cleartype_text.paint_left_center_w(
                ui,
                at(7.0, title_h * 0.5),
                "Trash",
                12.0,
                CtWeight::Regular,
                Color32::from_rgb(0xE0, 0xE0, 0xE0),
                title_bg,
            );

            let min_resp = ui.interact(min_rect, egui::Id::NULL.with("trash_win_min"), Sense::click());
            if min_resp.hovered() {
                ui.painter().rect_filled(min_rect, CornerRadius::same(4), Color32::from_rgb(0x44, 0x44, 0x48));
            }
            ui.painter().image(sidebar_icons.header_win_minimize.id(), min_rect, uv, Color32::WHITE);
            if min_resp.clicked() {
                ui.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }

            let close_resp = ui.interact(close_rect, egui::Id::NULL.with("trash_win_close"), Sense::click());
            if close_resp.is_pointer_button_down_on() {
                ui.painter().rect_filled(close_rect, CornerRadius::same(4), Color32::from_rgb(0x45, 0x0B, 0x0B));
            } else if close_resp.hovered() {
                ui.painter().rect_filled(close_rect, CornerRadius::same(4), Color32::from_rgb(0xAE, 0x1C, 0x1C));
            }
            ui.painter().image(sidebar_icons.header_win_close.id(), close_rect, uv, Color32::WHITE);
            if close_resp.clicked() {
                close_window = true;
            }

            // 2. `titleAndTipColumn` (`top: titleBar.bottom + 24`, `left: 24`, `right: 21`, `spacing: 8`).
            let body_top = title_h + 1.0;
            let row_cy = body_top + 24.0 + 12.0;
            let trash_header = format!("Recently moved ({})", trashed_snapshot.len());
            cleartype_text.paint_left_center_w(
                ui,
                at(24.0, row_cy),
                &trash_header,
                13.0,
                CtWeight::SemiBold,
                Color32::from_rgb(0xE0, 0xE0, 0xE0), // `LVColor.Text_Primary`, `LVFont.Body13`
                body_bg,
            );

            // `VEModeBtn` (40×24) + 8px + `recycleBinBtn` (24×24, `recycle_bin_open_icon.svg`).
            let btn_bg = Color32::from_rgb(0x29, 0x29, 0x2D);
            let clear_rect = Rect::from_min_size(at(w - 21.0 - 24.0, body_top + 24.0), Vec2::splat(24.0));
            let mode_rect = Rect::from_min_size(
                Pos2::new(clear_rect.min.x - 8.0 - 40.0, clear_rect.min.y),
                Vec2::new(40.0, 24.0),
            );
            let mode_resp = ui.interact(mode_rect, egui::Id::NULL.with("trash_mode_btn"), Sense::click());
            let mode_bg = if mode_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(68, 68, 72)
            } else {
                btn_bg
            };
            ui.painter().rect_filled(mode_rect, CornerRadius::same(4), mode_bg);
            let mode_tex = if list_mode { &sidebar_icons.projects_list } else { &sidebar_icons.projects_grid };
            ui.painter().image(
                mode_tex.id(),
                Rect::from_min_size(mode_rect.min + Vec2::new(2.0, 2.0), Vec2::splat(20.0)),
                uv,
                Color32::WHITE,
            );
            let chevron_tex = if menu_open {
                &sidebar_icons.projects_chevron_up
            } else {
                &sidebar_icons.projects_chevron
            };
            ui.painter().image(
                chevron_tex.id(),
                Rect::from_min_size(mode_rect.min + Vec2::new(30.0, 4.0), Vec2::new(8.0, 16.0)),
                uv,
                Color32::WHITE,
            );
            if mode_resp.clicked() {
                menu_open = !menu_open;
            }

            // Clear-all is `enabled: recycleDraftGrid.count > 0` -> clickable when Trash has items.
            let has_trash = !trashed_snapshot.is_empty();
            let clear_resp = ui.interact(
                clear_rect,
                egui::Id::NULL.with("trash_clear_all_btn"),
                if has_trash { Sense::click() } else { Sense::hover() },
            );
            let clear_bg = if has_trash && clear_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(68, 68, 72)
            } else {
                btn_bg
            };
            ui.painter().rect_filled(clear_rect, CornerRadius::same(4), clear_bg);
            let clear_tint = if has_trash {
                Color32::WHITE
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 24)
            };
            ui.painter()
                .image(sidebar_icons.trash_clear_all.id(), clear_rect, uv, clear_tint);
            if has_trash && clear_resp.clicked() {
                clear_all_clicked = true;
            }

            // `recycleBinTips` (`LVFont.ButtonRegular11`, `LVColor.Grey0`, word-wrapped).
            let grey0 = Color32::from_rgb(0x4C, 0x4C, 0x4C);
            let tips_top = body_top + 24.0 + 24.0 + 8.0;
            for (i, line) in [
                "Items show the days remaining before deletion. After that time, they will be permanently",
                "deleted. Items can be kept here for up to 30 days.",
            ]
            .into_iter()
            .enumerate()
            {
                cleartype_text.paint_left_center_w(
                    ui,
                    at(24.0, tips_top + 6.0 + (i as f32) * 14.0),
                    line,
                    11.0,
                    CtWeight::Regular,
                    grey0,
                    body_bg,
                );
            }

            // `menuBarLayout` (26px list-mode column header + 2 dividing lines, `visible: !boxStyleMode`).
            if list_mode {
                let bar_top = (tips_top + 28.0 + 12.0).round();
                let bar_h = 26.0;
                let bar_cy = (bar_top + bar_h * 0.5).round();
                let line_col = Color32::from_rgb(0x2B, 0x2B, 0x2E);
                ui.painter().rect_filled(
                    Rect::from_min_size(at(24.0, bar_top), Vec2::new(w - 45.0, 1.0)),
                    CornerRadius::ZERO,
                    line_col,
                );
                ui.painter().rect_filled(
                    Rect::from_min_size(at(24.0, bar_top + bar_h), Vec2::new(w - 45.0, 1.0)),
                    CornerRadius::ZERO,
                    line_col,
                );
                let cb_rect = Rect::from_center_size(at(30.0, bar_cy), Vec2::splat(12.0));
                ui.painter().rect_stroke(
                    cb_rect,
                    CornerRadius::same(2),
                    Stroke::new(1.0, grey0),
                    egui::StrokeKind::Inside,
                );
                for (col_x, label) in [
                    (46.0, "All"),
                    (98.0, "Name"),
                    (214.0, "Size"),
                    (294.0, "Deleted"),
                    (408.0, "Days left"),
                ] {
                    cleartype_text.paint_left_center_w(
                        ui,
                        at(col_x, bar_cy),
                        label,
                        11.0,
                        CtWeight::SemiBold,
                        grey0,
                        body_bg,
                    );
                }
            }

            // 3. Trash items list/grid OR empty state.
            if trashed_snapshot.is_empty() {
                let col_h = 48.0 + 4.0 + 15.0;
                let col_top = (body_top + (TRASH_WINDOW_H - body_top - col_h) * 0.5).round();
                ui.painter().image(
                    sidebar_icons.trash_empty.id(),
                    Rect::from_min_size(at(w * 0.5 - 24.0, col_top), Vec2::new(48.0, 49.0)),
                    uv,
                    Color32::WHITE,
                );
                cleartype_text.paint_center_w(
                    ui,
                    at(w * 0.5, col_top + 48.0 + 4.0 + 7.5),
                    "Trash is empty",
                    11.0,
                    CtWeight::Regular,
                    grey0,
                    body_bg,
                );
            } else {
                let items_top = if list_mode {
                    (tips_top + 28.0 + 12.0 + 30.0).round()
                } else {
                    (tips_top + 28.0 + 14.0).round()
                };
                let items_area = Rect::from_min_max(
                    at(24.0, items_top),
                    at(w - 21.0, TRASH_WINDOW_H - 14.0),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(items_area), |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("trash_items_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if list_mode {
                                for item in &trashed_snapshot {
                                    let (row_rect, _) = ui.allocate_exact_size(
                                        Vec2::new(items_area.width(), 40.0),
                                        Sense::hover(),
                                    );
                                    let row_bg = Color32::from_rgb(0x23, 0x23, 0x26);
                                    ui.painter().rect_filled(row_rect, CornerRadius::same(6), row_bg);
                                    let days = item.trash_days_remaining(now_us);
                                    let disp = fit_home_ellipsis(
                                        ui,
                                        cleartype_text,
                                        &item.draft_name,
                                        11.5,
                                        CtWeight::Medium,
                                        Color32::from_rgb(0xFA, 0xFA, 0xFA),
                                        row_bg,
                                        124.0,
                                    );
                                    cleartype_text.paint_left_center_w(
                                        ui,
                                        Pos2::new(row_rect.min.x + 10.0, row_rect.center().y.round()),
                                        &disp,
                                        11.5,
                                        CtWeight::Medium,
                                        Color32::from_rgb(0xFA, 0xFA, 0xFA),
                                        row_bg,
                                    );
                                    cleartype_text.paint_left_center_w(
                                        ui,
                                        Pos2::new(row_rect.min.x + 146.0, row_rect.center().y.round()),
                                        &item.formatted_size(),
                                        10.5,
                                        CtWeight::Regular,
                                        Color32::from_rgb(0x9E, 0x9E, 0xA4),
                                        row_bg,
                                    );
                                    cleartype_text.paint_left_center_w(
                                        ui,
                                        Pos2::new(row_rect.min.x + 218.0, row_rect.center().y.round()),
                                        &format!("{days}d left"),
                                        10.5,
                                        CtWeight::Regular,
                                        Color32::from_rgb(0x9E, 0x9E, 0xA4),
                                        row_bg,
                                    );
                                    let del_btn = Rect::from_min_size(
                                        Pos2::new(row_rect.max.x - 58.0, row_rect.center().y - 11.0),
                                        Vec2::new(50.0, 22.0),
                                    );
                                    let res_btn = Rect::from_min_size(
                                        Pos2::new(del_btn.min.x - 62.0, row_rect.center().y - 11.0),
                                        Vec2::new(56.0, 22.0),
                                    );
                                    let res_r = ui.interact(
                                        res_btn,
                                        egui::Id::NULL.with(("trash_res_l", &item.draft_id)),
                                        Sense::click(),
                                    );
                                    let rbg = if res_r.hovered() {
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                        Color32::from_rgb(0x19, 0xCE, 0xD9)
                                    } else {
                                        Color32::from_rgb(0x00, 0xC1, 0xCD)
                                    };
                                    ui.painter().rect_filled(res_btn, CornerRadius::same(4), rbg);
                                    cleartype_text.paint_center_w(
                                        ui,
                                        res_btn.center().round(),
                                        "Restore",
                                        10.5,
                                        CtWeight::SemiBold,
                                        Color32::from_rgb(0x06, 0x18, 0x1A),
                                        rbg,
                                    );
                                    if res_r.clicked() {
                                        restore_id = Some(item.draft_id.clone());
                                    }

                                    let del_r = ui.interact(
                                        del_btn,
                                        egui::Id::NULL.with(("trash_del_l", &item.draft_id)),
                                        Sense::click(),
                                    );
                                    let dbg = if del_r.hovered() {
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                        Color32::from_rgb(0x52, 0x26, 0x26)
                                    } else {
                                        Color32::from_rgb(0x3A, 0x3A, 0x40)
                                    };
                                    ui.painter().rect_filled(del_btn, CornerRadius::same(4), dbg);
                                    cleartype_text.paint_center_w(
                                        ui,
                                        del_btn.center().round(),
                                        "Delete",
                                        10.5,
                                        CtWeight::Medium,
                                        Color32::from_rgb(0xFA, 0xFA, 0xFA),
                                        dbg,
                                    );
                                    if del_r.clicked() {
                                        delete_id = Some(item.draft_id.clone());
                                    }
                                    ui.add_space(6.0);
                                }
                            } else {
                                let cols = 3usize;
                                let gap = 12.0;
                                let card_w = ((items_area.width() - gap * 2.0) / 3.0).floor();
                                let card_h = 152.0;
                                for row_chunk in trashed_snapshot.chunks(cols) {
                                    let (row_rect, _) = ui.allocate_exact_size(
                                        Vec2::new(items_area.width(), card_h),
                                        Sense::hover(),
                                    );
                                    for (ci, item) in row_chunk.iter().enumerate() {
                                        let cx = row_rect.min.x + (ci as f32) * (card_w + gap);
                                        let card = Rect::from_min_size(
                                            Pos2::new(cx, row_rect.min.y),
                                            Vec2::new(card_w, card_h),
                                        );
                                        let card_bg = Color32::from_rgb(0x23, 0x23, 0x26);
                                        ui.painter().rect_filled(card, CornerRadius::same(8), card_bg);
                                        let thumb = Rect::from_min_size(
                                            Pos2::new(card.min.x + 8.0, card.min.y + 8.0),
                                            Vec2::new(card_w - 16.0, 68.0),
                                        );
                                        paint_project_cover_thumb(
                                            ui,
                                            thumb,
                                            6,
                                            item,
                                            &mut state.project_cover_textures,
                                        );
                                        let disp = fit_home_ellipsis(
                                            ui,
                                            cleartype_text,
                                            &item.draft_name,
                                            11.5,
                                            CtWeight::Medium,
                                            Color32::from_rgb(0xFA, 0xFA, 0xFA),
                                            card_bg,
                                            card_w - 16.0,
                                        );
                                        cleartype_text.paint_left_center_w(
                                            ui,
                                            Pos2::new(card.min.x + 8.0, thumb.max.y + 12.0),
                                            &disp,
                                            11.5,
                                            CtWeight::Medium,
                                            Color32::from_rgb(0xFA, 0xFA, 0xFA),
                                            card_bg,
                                        );
                                        let days = item.trash_days_remaining(now_us);
                                        cleartype_text.paint_left_center_w(
                                            ui,
                                            Pos2::new(card.min.x + 8.0, thumb.max.y + 27.0),
                                            &format!("{} | {days}d left", item.formatted_size()),
                                            10.0,
                                            CtWeight::Regular,
                                            Color32::from_rgb(0x9E, 0x9E, 0xA4),
                                            card_bg,
                                        );
                                        let half_bw = ((card_w - 22.0) * 0.5).floor();
                                        let btn_y = card.max.y - 30.0;
                                        let res_btn = Rect::from_min_size(
                                            Pos2::new(card.min.x + 8.0, btn_y),
                                            Vec2::new(half_bw, 22.0),
                                        );
                                        let del_btn = Rect::from_min_size(
                                            Pos2::new(res_btn.max.x + 6.0, btn_y),
                                            Vec2::new(half_bw, 22.0),
                                        );
                                        let res_r = ui.interact(
                                            res_btn,
                                            egui::Id::NULL.with(("trash_res_g", &item.draft_id)),
                                            Sense::click(),
                                        );
                                        let rbg = if res_r.hovered() {
                                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                            Color32::from_rgb(0x19, 0xCE, 0xD9)
                                        } else {
                                            Color32::from_rgb(0x00, 0xC1, 0xCD)
                                        };
                                        ui.painter().rect_filled(res_btn, CornerRadius::same(4), rbg);
                                        cleartype_text.paint_center_w(
                                            ui,
                                            res_btn.center().round(),
                                            "Restore",
                                            10.5,
                                            CtWeight::SemiBold,
                                            Color32::from_rgb(0x06, 0x18, 0x1A),
                                            rbg,
                                        );
                                        if res_r.clicked() {
                                            restore_id = Some(item.draft_id.clone());
                                        }

                                        let del_r = ui.interact(
                                            del_btn,
                                            egui::Id::NULL.with(("trash_del_g", &item.draft_id)),
                                            Sense::click(),
                                        );
                                        let dbg = if del_r.hovered() {
                                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                            Color32::from_rgb(0x52, 0x26, 0x26)
                                        } else {
                                            Color32::from_rgb(0x3A, 0x3A, 0x40)
                                        };
                                        ui.painter().rect_filled(del_btn, CornerRadius::same(4), dbg);
                                        cleartype_text.paint_center_w(
                                            ui,
                                            del_btn.center().round(),
                                            "Delete",
                                            10.5,
                                            CtWeight::Medium,
                                            Color32::from_rgb(0xFA, 0xFA, 0xFA),
                                            dbg,
                                        );
                                        if del_r.clicked() {
                                            delete_id = Some(item.draft_id.clone());
                                        }
                                    }
                                    ui.add_space(10.0);
                                }
                            }
                        });
                });
            }

            // 4. `VEModeBtn` dropdown (`LVMenu`: `98×62`, `r=8`, `#303030`, 2×28px rows, check on selection).
            let esc_pressed = ui.input(|i| i.key_pressed(egui::Key::Escape));
            if menu_open {
                let popup_size = Vec2::new(98.0, 62.0);
                let popup_pos = Pos2::new((mode_rect.min.x - 19.0).round(), (mode_rect.max.y + 3.0).round());
                let popup_rect = Rect::from_min_size(popup_pos, popup_size);
                let mut close_menu = false;
                egui::Area::new(egui::Id::NULL.with("trash_mode_menu"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(popup_pos)
                    .interactable(true)
                    .show(ui.ctx(), |ui| {
                        let (rect, _) = ui.allocate_exact_size(popup_size, Sense::hover());
                        let painter = ui.painter();
                        painter.rect_filled(
                            rect.translate(Vec2::new(0.0, 2.0)).expand(1.5),
                            CornerRadius::same(9),
                            Color32::from_rgba_unmultiplied(0, 0, 0, 72),
                        );
                        let menu_bg = Color32::from_rgb(48, 48, 48);
                        painter.rect(
                            rect,
                            CornerRadius::same(8),
                            menu_bg,
                            Stroke::new(1.0, Color32::from_rgb(36, 36, 36)),
                            egui::StrokeKind::Inside,
                        );
                        for (idx, (label, is_list)) in [("Grid", false), ("List", true)].into_iter().enumerate() {
                            let row_rect = Rect::from_min_size(
                                Pos2::new(rect.min.x + 4.0, (rect.min.y + 3.0 + (idx as f32) * 28.0).round()),
                                Vec2::new(rect.width() - 8.0, 28.0),
                            );
                            let resp = ui.interact(
                                row_rect,
                                egui::Id::NULL.with(("trash_mode_opt", label)),
                                Sense::click(),
                            );
                            let row_bg = if resp.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                painter.rect_filled(
                                    row_rect.shrink2(Vec2::new(0.0, 1.0)),
                                    CornerRadius::same(4),
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 20),
                                );
                                Color32::from_rgb(64, 64, 64)
                            } else {
                                menu_bg
                            };
                            if list_mode == is_list {
                                painter.image(
                                    sidebar_icons.projects_menu_check.id(),
                                    Rect::from_min_size(
                                        Pos2::new(row_rect.min.x, (row_rect.center().y - 14.0).round()),
                                        Vec2::splat(28.0),
                                    ),
                                    uv,
                                    Color32::WHITE,
                                );
                            }
                            cleartype_text.paint_left_center_w(
                                ui,
                                Pos2::new((rect.min.x + 34.0).round(), row_rect.center().y.round()),
                                label,
                                11.0,
                                CtWeight::Medium,
                                Color32::from_rgb(250, 250, 250),
                                row_bg,
                            );
                            if resp.clicked() {
                                list_mode = is_list;
                                close_menu = true;
                            }
                        }
                    });
                let clicked_outside = ui.input(|i| {
                    i.pointer.primary_pressed()
                        && i.pointer
                            .interact_pos()
                            .is_some_and(|p| !popup_rect.contains(p) && !mode_rect.contains(p))
                });
                if close_menu || clicked_outside || esc_pressed {
                    menu_open = false;
                }
            } else if esc_pressed {
                close_window = true;
            }
        });

        if vui.input(|i| i.viewport().close_requested()) {
            close_window = true;
        }
    });

    state.trash_dwm_hwnd = configured_hwnd;
    state.trash_list_mode = list_mode;
    state.trash_mode_menu_open = menu_open;
    let root = state.projects_root.clone();
    let now = ui.input(|i| i.time);
    if clear_all_clicked {
        let trashed_ids: Vec<String> = timeline::list_trashed_projects(&root)
            .into_iter()
            .map(|p| p.draft_id)
            .collect();
        if timeline::empty_trash(&root).is_ok() {
            for id in trashed_ids {
                crate::editor::delete_project_cache_dir(&id);
            }
            state.refresh_projects(&root);
        }
    } else if let Some(id) = restore_id {
        if timeline::restore_project_from_trash(&root, &id).is_ok() {
            state.refresh_projects(&root);
            state.show_toast("Restored to project", now);
        }
    } else if let Some(id) = delete_id {
        if timeline::permanently_delete_trashed_project(&root, &id).is_ok() {
            crate::editor::delete_project_cache_dir(&id);
            state.refresh_projects(&root);
        }
    }
    if close_window {
        state.trash_window_open = false;
        state.trash_mode_menu_open = false;
        state.trash_dwm_hwnd = 0;
    }
}

/// Renders the "Invite friends to get free Pro" popup modal triggered by "Gabung Komunitas".
fn show_invite_pro_modal(
    ui: &mut egui::Ui,
    home_state: &mut HomeWorkspaceState,
    suite_textures: &mut SuiteTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let ctx = ui.ctx().clone();
    let screen = ctx.content_rect();
    let now = ctx.input(|i| i.time);
    let mut close_modal = ctx.input(|i| i.key_pressed(egui::Key::Escape));

    // Dimmed backdrop covering the main window.
    egui::Area::new(egui::Id::NULL.with("home_invite_pro_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .interactable(true)
        .show(&ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(rect, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(0, 0, 0, 145));
            if resp.clicked() {
                close_modal = true;
            }
        });

    let pop_w = 684.0_f32.min((screen.width() - 32.0).max(480.0)).round();
    let pop_h = 486.0_f32.min((screen.height() - 32.0).max(380.0)).round();
    let pop_pos = Pos2::new(
        (screen.center().x - pop_w * 0.5).round(),
        (screen.center().y - pop_h * 0.5).round(),
    );

    egui::Area::new(egui::Id::NULL.with("home_invite_pro_modal"))
        .order(egui::Order::Foreground)
        .fixed_pos(pop_pos)
        .interactable(true)
        .show(&ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(pop_w, pop_h), Sense::hover());
            let radius = 8.0;

            // Outer drop shadow.
            ui.painter().rect_filled(
                rect.expand(1.0).translate(Vec2::new(0.0, 4.0)),
                CornerRadius::same(9),
                Color32::from_rgba_unmultiplied(0, 0, 0, 110),
            );

            // Title bar (34px, #242426).
            let title_h = 34.0;
            let title_rect = Rect::from_min_size(rect.min, Vec2::new(pop_w, title_h));
            let title_bg = Color32::from_rgb(0x24, 0x24, 0x26);
            ui.painter().rect_filled(
                title_rect,
                CornerRadius { nw: radius as u8, ne: radius as u8, sw: 0, se: 0 },
                title_bg,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new((title_rect.min.x + 14.0).round(), title_rect.center().y.round()),
                "github.com/doaibu0000000/AlurStudio · Komunitas Open Source",
                11.0,
                CtWeight::Regular,
                Color32::from_rgb(0xB4, 0xB6, 0xBC),
                title_bg,
            );

            // Window controls on titlebar right (`—` and `×`).
            let close_rect = Rect::from_center_size(
                Pos2::new((title_rect.max.x - 18.0).round(), title_rect.center().y.round()),
                Vec2::splat(24.0),
            );
            let min_rect = Rect::from_center_size(
                Pos2::new((close_rect.min.x - 18.0).round(), title_rect.center().y.round()),
                Vec2::splat(24.0),
            );
            let min_resp = ui.interact(min_rect, egui::Id::NULL.with("inv_pro_min"), Sense::click());
            if min_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                ui.painter().rect_filled(min_rect, CornerRadius::same(4), Color32::from_rgb(0x36, 0x36, 0x3A));
            }
            ui.painter().line_segment(
                [
                    Pos2::new(min_rect.center().x - 5.0, min_rect.center().y),
                    Pos2::new(min_rect.center().x + 5.0, min_rect.center().y),
                ],
                Stroke::new(1.2, Color32::from_rgb(0xD4, 0xD4, 0xD8)),
            );
            if min_resp.clicked() {
                close_modal = true;
            }

            let close_resp = ui.interact(close_rect, egui::Id::NULL.with("inv_pro_close"), Sense::click());
            if close_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                ui.painter().rect_filled(close_rect, CornerRadius::same(4), Color32::from_rgb(0x36, 0x36, 0x3A));
            }
            let cx = close_rect.center();
            ui.painter().line_segment(
                [Pos2::new(cx.x - 4.5, cx.y - 4.5), Pos2::new(cx.x + 4.5, cx.y + 4.5)],
                Stroke::new(1.3, Color32::from_rgb(0xD4, 0xD4, 0xD8)),
            );
            ui.painter().line_segment(
                [Pos2::new(cx.x + 4.5, cx.y - 4.5), Pos2::new(cx.x - 4.5, cx.y + 4.5)],
                Stroke::new(1.3, Color32::from_rgb(0xD4, 0xD4, 0xD8)),
            );
            if close_resp.clicked() {
                close_modal = true;
            }

            // Body area with deep midnight-navy gradient (#121622 -> #14335D at top-right).
            let body = Rect::from_min_max(Pos2::new(rect.min.x, title_rect.max.y), rect.max);
            ui.painter().rect_filled(
                body,
                CornerRadius { nw: 0, ne: 0, sw: radius as u8, se: radius as u8 },
                Color32::from_rgb(0x12, 0x16, 0x24),
            );
            let mut mesh = egui::Mesh::default();
            let grad_rect = Rect::from_min_max(body.min, Pos2::new(body.max.x, (body.max.y - 8.0).max(body.min.y)));
            mesh.colored_vertex(grad_rect.left_top(), Color32::from_rgb(0x12, 0x18, 0x2A));
            mesh.colored_vertex(grad_rect.right_top(), Color32::from_rgb(0x16, 0x38, 0x66));
            mesh.colored_vertex(grad_rect.right_bottom(), Color32::from_rgb(0x12, 0x16, 0x24));
            mesh.colored_vertex(grad_rect.left_bottom(), Color32::from_rgb(0x12, 0x14, 0x20));
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            ui.painter().add(egui::Shape::mesh(mesh));

            let bg_hint = Color32::from_rgb(0x13, 0x19, 0x2B);
            let pad_x = 28.0;
            let left_x = (body.min.x + pad_x).round();

            // Left heading ("Gabung Komunitas\nAlurStudio Open Source").
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(left_x, (body.min.y + 48.0).round()),
                "Gabung Komunitas",
                26.0,
                CtWeight::Bold,
                Color32::WHITE,
                bg_hint,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(left_x, (body.min.y + 82.0).round()),
                "AlurStudio Open Source",
                26.0,
                CtWeight::Bold,
                Color32::WHITE,
                bg_hint,
            );

            // Subtitle (3 lines).
            let sub_fg = Color32::from_rgb(0x8D, 0x95, 0xA6);
            let sub_y = (body.min.y + 114.0).round();
            for (i, line) in [
                "Gratis selamanya dan dikembangkan terbuka bersama",
                "komunitas. Ajak kreator dan developer untuk berbagi",
                "ide, masukan, dan kontribusi.",
            ]
            .into_iter()
            .enumerate()
            {
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(left_x, sub_y + (i as f32) * 16.0),
                    line,
                    12.0,
                    CtWeight::Regular,
                    sub_fg,
                    bg_hint,
                );
            }

            // 3 benefit checkmarks.
            let cyan = Color32::from_rgb(0x00, 0xC8, 0xD4);
            let benefit_fg = Color32::from_rgb(0xEB, 0xEE, 0xF5);
            let bullets: [(&[&str], f32); 3] = [
                (&["100% gratis dan open source tanpa langganan atau", "biaya tersembunyi."], 174.0),
                (&["Laporkan bug, usulkan fitur, atau berkontribusi di GitHub."], 210.0),
                (&["Dapatkan update rilis terbaru & diskusi bersama komunitas."], 234.0),
            ];
            for (lines, rel_y) in bullets {
                let cy = (body.min.y + rel_y).round();
                let c_pos = Pos2::new((left_x + 6.0).round(), cy);
                ui.painter().circle_filled(c_pos, 6.5, cyan);
                ui.painter().line_segment(
                    [Pos2::new(c_pos.x - 3.0, cy + 0.2), Pos2::new(c_pos.x - 0.8, cy + 2.4)],
                    Stroke::new(1.5, Color32::WHITE),
                );
                ui.painter().line_segment(
                    [Pos2::new(c_pos.x - 0.8, cy + 2.4), Pos2::new(c_pos.x + 3.2, cy - 2.2)],
                    Stroke::new(1.5, Color32::WHITE),
                );
                for (li, line) in lines.iter().enumerate() {
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new((left_x + 20.0).round(), cy + (li as f32) * 15.0),
                        line,
                        11.5,
                        CtWeight::Medium,
                        benefit_fg,
                        bg_hint,
                    );
                }
            }

            // Right 3D illustration (440x266 aspect ratio).
            if let Some(hero_tex) = suite_textures.invite_pro_hero_tex(ui.ctx()) {
                let hero_w = 264.0;
                let hero_h = 160.0;
                let hero_rect = Rect::from_min_size(
                    Pos2::new((body.max.x - hero_w - 18.0).round(), (body.min.y + 58.0).round()),
                    Vec2::new(hero_w, hero_h),
                );
                ui.painter().image(
                    hero_tex.id(),
                    hero_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }

            // Stats row (2 dark rounded cards).
            let cards_y = (body.min.y + 260.0).round();
            let card_gap = 12.0;
            let card_w = ((pop_w - pad_x * 2.0 - card_gap) * 0.5).round();
            let card_h = 58.0;
            let card_bg = Color32::from_rgb(0x1E, 0x22, 0x32);
            for (idx, (title, value)) in [
                ("Status & Lisensi", "Open Source"),
                ("Akses Fitur", "100% Gratis"),
            ]
            .into_iter()
            .enumerate()
            {
                let cx = left_x + (idx as f32) * (card_w + card_gap);
                let c_rect = Rect::from_min_size(Pos2::new(cx, cards_y), Vec2::new(card_w, card_h));
                ui.painter().rect_filled(c_rect, CornerRadius::same(10), card_bg);
                cleartype_text.paint_center_w(
                    ui,
                    Pos2::new(c_rect.center().x.round(), (c_rect.min.y + 17.0).round()),
                    title,
                    11.0,
                    CtWeight::Regular,
                    sub_fg,
                    card_bg,
                );
                cleartype_text.paint_center_w(
                    ui,
                    Pos2::new(c_rect.center().x.round(), (c_rect.min.y + 39.0).round()),
                    value,
                    19.0,
                    CtWeight::Bold,
                    Color32::from_rgb(0x00, 0xD2, 0xDE),
                    card_bg,
                );
            }

            // Full-width cyan CTA button.
            let btn_rect = Rect::from_min_size(
                Pos2::new(left_x, (cards_y + card_h + 12.0).round()),
                Vec2::new(pop_w - pad_x * 2.0, 38.0),
            );
            let btn_resp = ui.interact(btn_rect, egui::Id::NULL.with("inv_pro_copy_btn"), Sense::click());
            let btn_bg = if btn_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x0C, 0xD5, 0xE2)
            } else {
                cyan
            };
            ui.painter().rect_filled(btn_rect, CornerRadius::same(6), btn_bg);
            let copied_active = home_state.invite_copied_until.is_some_and(|t| now < t);
            let btn_label = if copied_active { "Tautan komunitas disalin!" } else { "Salin tautan komunitas" };
            cleartype_text.paint_center_w(
                ui,
                btn_rect.center(),
                btn_label,
                13.0,
                CtWeight::SemiBold,
                Color32::WHITE,
                btn_bg,
            );
            if btn_resp.clicked() {
                ui.ctx().copy_text("https://github.com/doaibu0000000/AlurStudio".to_string());
                home_state.invite_copied_until = Some(now + 2.0);
            }

            // Bottom open-source footer.
            let foot_y = (btn_rect.max.y + 16.0).round();
            let foot_fg = Color32::from_rgb(0x7B, 0x81, 0x90);
            let link_fg = Color32::from_rgb(0xB6, 0xBA, 0xC6);
            let fbg = Color32::from_rgb(0x12, 0x16, 0x24);
            let segs = [
                ("Dengan bergabung, kamu dapat mengunjungi ", false),
                ("Repositori GitHub", true),
                (" dan mendukung melalui ", false),
                ("GitHub Sponsors", true),
                (". AlurStudio adalah", false),
            ];
            let mut sx = left_x;
            for (text, is_link) in segs {
                let col = if is_link { link_fg } else { foot_fg };
                let w = cleartype_text.measure_width(ui, text, 10.0, CtWeight::Regular, col, fbg);
                cleartype_text.paint_left_center_w(ui, Pos2::new(sx, foot_y), text, 10.0, CtWeight::Regular, col, fbg);
                if is_link {
                    let link_rect = Rect::from_min_size(Pos2::new(sx, foot_y - 7.0), Vec2::new(w, 14.0));
                    let lresp = ui.interact(link_rect, egui::Id::NULL.with(("inv_foot_link", text)), Sense::click());
                    if lresp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if lresp.clicked() {
                        let url = if text == "Repositori GitHub" {
                            "https://github.com/doaibu0000000/AlurStudio"
                        } else {
                            CREATOR_SPONSOR_URL
                        };
                        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                    }
                    ui.painter().line_segment(
                        [Pos2::new(sx, foot_y + 6.0), Pos2::new(sx + w, foot_y + 6.0)],
                        Stroke::new(1.0, col),
                    );
                }
                sx += w;
            }
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(left_x, foot_y + 14.0),
                "editor video desktop native berbasis Rust yang gratis selamanya tanpa iklan maupun paywall. Dukungan dan kontribusimu",
                10.0,
                CtWeight::Regular,
                foot_fg,
                fbg,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(left_x, foot_y + 28.0),
                "sangat berarti untuk menjaga proyek open source ini tetap hidup dan terus berkembang bagi semua kreator.",
                10.0,
                CtWeight::Regular,
                foot_fg,
                fbg,
            );

            // Subtle outer border around the modal.
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(radius as u8),
                Stroke::new(1.0, Color32::from_rgb(0x30, 0x34, 0x42)),
                egui::StrokeKind::Inside,
            );
        });

    if close_modal {
        home_state.invite_modal_open = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidebar_and_main_wheel_steps_match_capcut_rea_measurements() {
        // Sidebar (`HomePageTabControlX`): exact 90px per notch
        assert!((CapCutScrollState::wheel_scroll_delta(SIDEBAR_SCROLL_CONFIG, egui::MouseWheelUnit::Line, -1.0, 272.0) - 90.0).abs() < 1e-4);
        assert!((CapCutScrollState::wheel_scroll_delta(SIDEBAR_SCROLL_CONFIG, egui::MouseWheelUnit::Line, -0.5, 272.0) - 45.0).abs() < 1e-4);
        assert!((CapCutScrollState::wheel_scroll_delta(SIDEBAR_SCROLL_CONFIG, egui::MouseWheelUnit::Line, -2.0, 272.0) - 180.0).abs() < 1e-4);

        // Main Home (`VEGridView`): exact 72px per notch
        assert!((CapCutScrollState::wheel_scroll_delta(MAIN_HOME_SCROLL_CONFIG, egui::MouseWheelUnit::Line, -1.0, 596.0) - 72.0).abs() < 1e-4);
        assert!((CapCutScrollState::wheel_scroll_delta(MAIN_HOME_SCROLL_CONFIG, egui::MouseWheelUnit::Line, 1.0, 596.0) + 72.0).abs() < 1e-4);
    }

    #[test]
    fn scrollbar_thumb_geometry_matches_capcut_sidebar_and_main_live_dumps() {
        // Sidebar REA dump: viewport=272, contentH=612, contentY=13 -> y=7.6928, h=119.1111
        let (y_rel, h) = CapCutScrollState::scrollbar_thumb_geometry(272.0, 612.0, 13.0);
        assert!((h - 119.1111).abs() < 0.01, "expected 119.1111, got {h}");
        assert!((y_rel - 7.6928).abs() < 0.01, "expected 7.6928, got {y_rel}");

        // Main Home REA dump: viewport=596, contentH=854, relY=55 -> y≈40.13, h≈413.18
        let (main_y, main_h) = CapCutScrollState::scrollbar_thumb_geometry(596.0, 854.0, 55.0);
        assert!((main_h - 413.18).abs() < 0.05, "expected 413.18, got {main_h}");
        assert!((main_y - 40.13).abs() < 0.05, "expected 40.13, got {main_y}");
    }

    #[test]
    fn wheel_activates_scrollbar_on_main_home_but_not_on_sidebar() {
        let sidebar_vp = Rect::from_min_size(Pos2::new(16.0, 209.0), Vec2::new(180.0, 272.0));
        let sidebar_sb = Rect::from_min_max(Pos2::new(186.0, 209.0), Pos2::new(196.0, 481.0));
        let mut sidebar = CapCutScrollState::default();
        sidebar.step_frame(
            SIDEBAR_SCROLL_CONFIG,
            sidebar_vp,
            sidebar_sb,
            612.0,
            false,
            ScrollFrameInput {
                now: 1.0,
                dt: 0.016,
                focused: true,
                pointer_pos: Some(Pos2::new(100.0, 320.0)),
                primary_pressed: false,
                primary_down: false,
                secondary_pressed: false,
                secondary_down: false,
                wheel_dy: 90.0,
                allow_primary_content_drag: true,
            },
        );
        assert!((sidebar.scroll_y - 90.0).abs() < 1e-3);
        assert_eq!(sidebar.sb_opacity, 0.0);

        let main_vp = Rect::from_min_size(Pos2::new(240.0, 44.0), Vec2::new(928.0, 596.0));
        let main_sb = Rect::from_min_size(Pos2::new(1124.0, 44.0), Vec2::new(10.0, 596.0));
        let mut main = CapCutScrollState::default();
        let mut t = 1.0;
        main.step_frame(
            MAIN_HOME_SCROLL_CONFIG,
            main_vp,
            main_sb,
            854.0,
            false,
            ScrollFrameInput {
                now: t,
                dt: 0.016,
                focused: true,
                pointer_pos: Some(Pos2::new(600.0, 320.0)),
                primary_pressed: false,
                primary_down: false,
                secondary_pressed: false,
                secondary_down: false,
                wheel_dy: 72.0,
                allow_primary_content_drag: true,
            },
        );
        // Scrollbar immediately activates to 0.75 on main Home wheel scroll
        assert!((main.sb_opacity - 0.75).abs() < 1e-4);
        // Simulate glide to completion (~200ms) -> lands at exact 72.0px
        for _ in 0..20 {
            t += 0.016;
            main.step_frame(
                MAIN_HOME_SCROLL_CONFIG,
                main_vp,
                main_sb,
                854.0,
                false,
                ScrollFrameInput {
                    now: t,
                    dt: 0.016,
                    focused: true,
                    pointer_pos: Some(Pos2::new(600.0, 320.0)),
                    primary_pressed: false,
                    primary_down: false,
                    secondary_pressed: false,
                    secondary_down: false,
                    wheel_dy: 0.0,
                    allow_primary_content_drag: true,
                },
            );
        }
        assert!((main.scroll_y - 72.0).abs() < 0.01, "expected 72.0, got {}", main.scroll_y);
    }

    #[test]
    fn unpressed_cursor_movement_never_drags_after_release_or_focus_loss() {
        let vp = Rect::from_min_size(Pos2::new(16.0, 209.0), Vec2::new(180.0, 272.0));
        let sb = Rect::from_min_max(Pos2::new(186.0, 209.0), Pos2::new(196.0, 481.0));
        let mut s = CapCutScrollState::default();

        // Start secondary drag inside sidebar
        s.step_frame(
            SIDEBAR_SCROLL_CONFIG,
            vp,
            sb,
            612.0,
            false,
            ScrollFrameInput {
                now: 1.0,
                dt: 0.016,
                focused: true,
                pointer_pos: Some(Pos2::new(100.0, 350.0)),
                primary_pressed: false,
                primary_down: false,
                secondary_pressed: true,
                secondary_down: true,
                wheel_dy: 0.0,
                allow_primary_content_drag: true,
            },
        );
        s.step_frame(
            SIDEBAR_SCROLL_CONFIG,
            vp,
            sb,
            612.0,
            false,
            ScrollFrameInput {
                now: 1.016,
                dt: 0.016,
                focused: true,
                pointer_pos: Some(Pos2::new(100.0, 300.0)),
                primary_pressed: false,
                primary_down: false,
                secondary_pressed: false,
                secondary_down: true,
                wheel_dy: 0.0,
                allow_primary_content_drag: true,
            },
        );
        assert!(s.drag_active);
        let y_after_drag = s.scroll_y;
        assert!(y_after_drag > 0.0);

        // Simulate focus loss / button no longer physically held while moving cursor over Create project
        s.step_frame(
            SIDEBAR_SCROLL_CONFIG,
            vp,
            sb,
            612.0,
            false,
            ScrollFrameInput {
                now: 1.032,
                dt: 0.016,
                focused: false,
                pointer_pos: Some(Pos2::new(700.0, 150.0)),
                primary_pressed: false,
                primary_down: false,
                secondary_pressed: false,
                secondary_down: false,
                wheel_dy: 0.0,
                allow_primary_content_drag: true,
            },
        );
        assert!(!s.drag_active);
        assert!(s.drag_origin_y.is_none());
        // Stop any residual velocity and verify unpressed cursor sweeps do not move scroll_y
        s.velocity_y = 0.0;
        let locked_y = s.scroll_y;
        s.step_frame(
            SIDEBAR_SCROLL_CONFIG,
            vp,
            sb,
            612.0,
            false,
            ScrollFrameInput {
                now: 1.1,
                dt: 0.016,
                focused: true,
                pointer_pos: Some(Pos2::new(700.0, 420.0)),
                primary_pressed: false,
                primary_down: false,
                secondary_pressed: false,
                secondary_down: false,
                wheel_dy: 0.0,
                allow_primary_content_drag: true,
            },
        );
        assert_eq!(s.scroll_y, locked_y);
    }

    #[test]
    fn scrollbar_opacity_matches_qt_basic_scrollbar_timing() {
        let mut s = CapCutScrollState::default();
        assert_eq!(s.sb_opacity, 0.0);

        assert!(!s.update_scrollbar_opacity(true, 1.0));
        assert!((s.sb_opacity - 0.75).abs() < 1e-4);

        assert!(s.update_scrollbar_opacity(false, 1.0));
        assert!((s.sb_opacity - 0.75).abs() < 1e-4);
        assert!(s.update_scrollbar_opacity(false, 1.40));
        assert!((s.sb_opacity - 0.75).abs() < 1e-4);

        assert!(s.update_scrollbar_opacity(false, 1.55));
        assert!((s.sb_opacity - 0.375).abs() < 1e-3);

        assert!(!s.update_scrollbar_opacity(false, 1.66));
        assert_eq!(s.sb_opacity, 0.0);
    }

    #[test]
    fn sticky_create_banner_matches_capcut_threshold_and_300ms_fade_in() {
        let mut s = StickyCreateBannerState::default();
        // Images 1..3: scroll_y = 0, 72, 125, 144, 172 -> hidden (`scroll_y + 88 <= 260`)
        for sy in [0.0, 72.0, 125.0, 144.0, 172.0] {
            let (vis, op, rep) = s.step(sy, 1.0);
            assert!(!vis && op == 0.0 && !rep, "should stay hidden at scroll_y={sy}");
        }
        // Image 4: crosses threshold (`scroll_y > 172`) -> becomes visible and fades 0 -> 1 over 300ms
        let (vis0, op0, rep0) = s.step(173.0, 2.0);
        assert!(vis0 && op0 == 0.0 && rep0);
        let (vis_mid, op_mid, rep_mid) = s.step(216.0, 2.15);
        assert!(vis_mid && (op_mid - 0.5).abs() < 1e-3 && rep_mid);
        let (vis_done, op_done, rep_done) = s.step(258.0, 2.30);
        assert!(vis_done && (op_done - 1.0).abs() < 1e-4 && !rep_done);

        // Scrolling back up past 172 hides immediately so it never stacks over the 144px banner
        let (vis_up, op_up, rep_up) = s.step(160.0, 2.5);
        assert!(!vis_up && op_up == 0.0 && !rep_up);
    }

    #[test]
    fn projects_view_mode_dropdown_switches_between_grid_and_list_modes() {
        let ctx = egui::Context::default();
        let mut account = AccountSummary::default();
        let mut active_nav = SidebarNavItem::Home;
        let mut more_tools_expanded = true;
        let mut promo_slide = 0usize;
        let mut home_state = HomeWorkspaceState::default();
        // Projects toolbar sits directly below the `+ Create project` banner at y = 44 + 180 = 224..248.
        let mut suite_textures = SuiteTextures::default();
        let mut sidebar_icons = SidebarIconTextures::load(&ctx);
        let mut cleartype_text = ClearTypeTextCache::default();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1168.0, 648.0));
        let workspace_rect = Rect::from_min_max(Pos2::new(0.0, 42.0), Pos2::new(1168.0, 648.0));

        let mut click_at = |pt: Pos2, base_t: f64| {
            for (dt, ev) in [
                (0.0, egui::Event::PointerMoved(pt)),
                (
                    0.016,
                    egui::Event::PointerButton {
                        pos: pt,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ),
                (
                    0.032,
                    egui::Event::PointerButton {
                        pos: pt,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    },
                ),
            ] {
                let input = egui::RawInput {
                    screen_rect: Some(screen),
                    time: Some(base_t + dt),
                    focused: true,
                    events: vec![ev],
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| {
                    ui.scope_builder(egui::UiBuilder::new().max_rect(workspace_rect), |ui| {
                        show_workspace(
                            ui,
                            &mut account,
                            &mut active_nav,
                            &mut more_tools_expanded,
                            &mut promo_slide,
                            &mut home_state,
                            &mut suite_textures,
                            &mut sidebar_icons,
                            &mut cleartype_text,
                            None,
                        );
                    });
                });
                out.textures_delta.clear();
            }
            (home_state.project_view_menu_open, home_state.project_list_mode)
        };

        // Without Project sync, Trash sits flush right (`x=1043..1108`) and [Grid ▾] sits at `x=995..1035`.
        let (menu_open, list_mode) = click_at(Pos2::new(1015.0, 236.0), 0.1);
        assert!(menu_open && !list_mode);

        // Click "List" row inside dropdown (`popup_pos.x = 976..1074`, `y = 249..311`) -> switches to List mode & closes menu.
        let (menu_open2, list_mode2) = click_at(Pos2::new(1015.0, 294.0), 0.3);
        assert!(!menu_open2 && list_mode2);
    }

    #[test]
    fn promo_carousel_auto_advances_pauses_on_hover_and_restarts_on_exit() {
        let mut carousel = PromoCarouselState::default();
        let mut slide = 0usize;

        // Starts timer at t=0.0, stays on slide 0 before 5.0s
        let (p0, wake0) = carousel.step(&mut slide, 2, 0.0, false);
        assert_eq!(slide, 0);
        assert_eq!(p0, 1.0);
        assert!(wake0.is_some_and(|w| (w - 5.0).abs() < 0.01));

        let (_, _) = carousel.step(&mut slide, 2, 4.9, false);
        assert_eq!(slide, 0);

        // Auto-advances to slide 1 at t=5.0s with active slide transition
        let (p1, wake1) = carousel.step(&mut slide, 2, 5.0, false);
        assert_eq!(slide, 1);
        assert!(p1 < 0.1);
        assert_eq!(wake1, Some(0.0));

        // Transition finishes after 0.28s
        let (p_done, _) = carousel.step(&mut slide, 2, 5.3, false);
        assert_eq!(p_done, 1.0);

        // Hovering pauses auto-roll indefinitely (even past +10s)
        let (_, wake_hov) = carousel.step(&mut slide, 2, 16.0, true);
        assert_eq!(slide, 1);
        assert_eq!(wake_hov, None);

        // Exiting hover restarts 5.0s timer from exit time (16.0s -> next roll at 21.0s)
        let (_, wake_exit) = carousel.step(&mut slide, 2, 16.0, false);
        assert_eq!(slide, 1);
        assert!(wake_exit.is_some_and(|w| (w - 5.0).abs() < 0.01));
        let (_, _) = carousel.step(&mut slide, 2, 20.9, false);
        assert_eq!(slide, 1);
        let (_, _) = carousel.step(&mut slide, 2, 21.0, false);
        assert_eq!(slide, 0);
    }

    #[test]
    fn create_project_banner_idle_and_hover_match_capcut_rea_measurements() {
        let idle = build_create_banner_image(868, 144, 1.0, 8.0, false);
        let hover = build_create_banner_image(868, 144, 1.0, 8.0, true);
        let px = |img: &ColorImage, x: usize, y: usize| img.pixels()[y * 868 + x];

        // Smooth analytical SDF `r=8` corner matching CapCut `EMRoundedImage`
        assert_eq!(px(&idle, 0, 0).a(), 0);
        let c22 = px(&idle, 2, 2).a();
        assert!((140..=215).contains(&c22), "expected smooth corner AA at (2,2), got alpha={c22}");
        assert_eq!(px(&idle, 4, 4).a(), 255);

        // Idle top/bottom/left/right 1px `White0A` borders match CapCut live pixels to ±3 RGB
        let top_mid = px(&idle, 434, 0);
        assert!(top_mid.r().abs_diff(134) <= 3 && top_mid.g().abs_diff(223) <= 3 && top_mid.b().abs_diff(242) <= 3,
            "top_mid={top_mid:?}");
        let bot_mid = px(&idle, 434, 143);
        assert!(bot_mid.r().abs_diff(33) <= 3 && bot_mid.g().abs_diff(203) <= 3 && bot_mid.b().abs_diff(234) <= 3,
            "bot_mid={bot_mid:?}");
        let left_mid = px(&idle, 0, 72);
        assert!(left_mid.r().abs_diff(116) <= 3 && left_mid.g().abs_diff(228) <= 3 && left_mid.b().abs_diff(240) <= 3,
            "left_mid={left_mid:?}");
        let right_mid = px(&idle, 867, 72);
        assert!(right_mid.r().abs_diff(43) <= 3 && right_mid.g().abs_diff(191) <= 3 && right_mid.b().abs_diff(222) <= 3,
            "right_mid={right_mid:?}");

        // Hover removes `LVColor.Alpha10B` (#1A000000 -> 0.89804x) brightening interior to 1.000x
        let idle_in = px(&idle, 108, 38);
        let hover_in = px(&hover, 108, 38);
        assert!(hover_in.g() > idle_in.g() + 18 && hover_in.b() > idle_in.b() + 20,
            "hover={hover_in:?} should brighten visibly over idle={idle_in:?}");
        let ratio = idle_in.b() as f32 / hover_in.b() as f32;
        assert!((ratio - 0.898).abs() < 0.015, "expected ~0.898 Alpha10B ratio, got {ratio}");
    }

    #[test]
    fn home_draft_context_menu_lists_local_actions_and_divider() {
        let labels: Vec<&str> = HOME_DRAFT_MENU_ITEMS.iter().map(|i| i.label).collect();
        assert_eq!(labels, vec!["Rename", "Duplicate", "Delete"]);
        let dividers: Vec<bool> = HOME_DRAFT_MENU_ITEMS
            .iter()
            .map(|i| i.divider_before)
            .collect();
        assert_eq!(dividers, vec![false, true, false]);
        let shortcuts: Vec<bool> = HOME_DRAFT_MENU_ITEMS
            .iter()
            .map(|i| i.has_shortcut_d)
            .collect();
        assert_eq!(shortcuts, vec![false, false, true]);
    }

    #[test]
    fn sanitize_project_name_matches_capcut_qml_rules() {
        assert_eq!(sanitize_project_name_input("...1229(1)"), "1229(1)");
        assert_eq!(sanitize_project_name_input("a/b\\c:d*e?f\"g<h>i|j\nk"), "abcdefghijk");
        let long = "a".repeat(80);
        assert_eq!(sanitize_project_name_input(&long).chars().count(), 50);
    }

    #[test]
    fn home_card_more_button_and_d_shortcut_move_project_to_trash() {
        let tmp = std::env::temp_dir().join(format!(
            "alur_home_card_menu_test_{}",
            timeline::now_unix_us()
        ));
        let root = tmp.to_string_lossy().into_owned();
        let mut ws = timeline::EditorWorkspaceState::new_project("1229(1)", &root);
        ws.draft_id = "draft_test_1".to_owned();
        timeline::save_project_atomic(&mut ws).expect("save test project");

        let ctx = egui::Context::default();
        let mut account = AccountSummary::default();
        let mut active_nav = SidebarNavItem::Home;
        let mut more_tools_expanded = true;
        let mut promo_slide = 0usize;
        let mut home_state = HomeWorkspaceState::default();
        home_state.refresh_projects(&root);
        assert_eq!(home_state.saved_projects.len(), 1);
        assert!(home_state.trashed_projects.is_empty());

        let mut suite_textures = SuiteTextures::default();
        let mut sidebar_icons = SidebarIconTextures::load(&ctx);
        let mut cleartype_text = ClearTypeTextCache::default();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1168.0, 648.0));
        let workspace_rect = Rect::from_min_max(Pos2::new(0.0, 42.0), Pos2::new(1168.0, 648.0));

        let mut run_frame =
            |hs: &mut HomeWorkspaceState, events: Vec<egui::Event>, time: f64| -> HomeAction {
                let mut act = HomeAction::None;
                let input = egui::RawInput {
                    screen_rect: Some(screen),
                    time: Some(time),
                    focused: true,
                    events,
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| {
                    ui.scope_builder(egui::UiBuilder::new().max_rect(workspace_rect), |ui| {
                        act = show_workspace(
                            ui,
                            &mut account,
                            &mut active_nav,
                            &mut more_tools_expanded,
                            &mut promo_slide,
                            hs,
                            &mut suite_textures,
                            &mut sidebar_icons,
                            &mut cleartype_text,
                            None,
                        );
                    });
                });
                out.textures_delta.clear();
                act
            };

        // Card 0 cover rect sits at:
        // left = 240, top = 44 + 180 + 42 = 266, size = 124×124 -> (240..364, 266..390).
        // Bottom-right `moreBtnBox` (`18×18`, margins 4): x = 342..360, y = 368..386 -> center (351, 377).
        let more_pt = Pos2::new(351.0, 377.0);
        let a0 = run_frame(&mut home_state, vec![egui::Event::PointerMoved(more_pt)], 0.10);
        assert_eq!(a0, HomeAction::None);
        let a1 = run_frame(
            &mut home_state,
            vec![egui::Event::PointerButton {
                pos: more_pt,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
            0.12,
        );
        assert_eq!(a1, HomeAction::None);
        let a2 = run_frame(
            &mut home_state,
            vec![egui::Event::PointerButton {
                pos: more_pt,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            0.14,
        );
        // Clicking `...` must open context menu and NOT open the project!
        assert_eq!(a2, HomeAction::None);
        assert!(
            home_state.project_ctx_menu.as_ref().is_some_and(|m| m.draft_id == "draft_test_1"),
            "clicking bottom-right moreBtnBox must open HomePageDraftMenu"
        );

        // Pressing `D` while context menu is open opens the `Move to Trash?` confirmation dialog.
        let _ = run_frame(
            &mut home_state,
            vec![egui::Event::Key {
                key: egui::Key::D,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            0.20,
        );
        assert!(home_state.project_ctx_menu.is_none());
        assert_eq!(
            home_state.pending_move_to_trash,
            Some(PendingMoveToTrash::Single("draft_test_1".to_owned()))
        );
        assert_eq!(home_state.saved_projects.len(), 1, "must wait for OK confirmation before deleting");

        // Pressing `Enter` confirms `Move to Trash?` -> moves project to Trash.
        let _ = run_frame(
            &mut home_state,
            vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            0.26,
        );
        assert!(home_state.pending_move_to_trash.is_none());
        assert!(home_state.saved_projects.is_empty());
        assert_eq!(home_state.trashed_projects.len(), 1);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn marquee_drag_selects_multiple_cards_and_delete_moves_all_to_trash() {
        let tmp = std::env::temp_dir().join(format!(
            "alur_home_marquee_test_{}",
            timeline::now_unix_us()
        ));
        let root = tmp.to_string_lossy().into_owned();
        let mut ws1 = timeline::EditorWorkspaceState::new_project("1229", &root);
        ws1.draft_id = "draft_m1".to_owned();
        timeline::save_project_atomic(&mut ws1).expect("save draft 1");
        let mut ws2 = timeline::EditorWorkspaceState::new_project("1229(1)", &root);
        ws2.draft_id = "draft_m2".to_owned();
        timeline::save_project_atomic(&mut ws2).expect("save draft 2");

        let ctx = egui::Context::default();
        let mut account = AccountSummary::default();
        let mut active_nav = SidebarNavItem::Home;
        let mut more_tools_expanded = true;
        let mut promo_slide = 0usize;
        let mut home_state = HomeWorkspaceState::default();
        home_state.refresh_projects(&root);
        assert_eq!(home_state.saved_projects.len(), 2);

        let mut suite_textures = SuiteTextures::default();
        let mut sidebar_icons = SidebarIconTextures::load(&ctx);
        let mut cleartype_text = ClearTypeTextCache::default();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1168.0, 648.0));
        let workspace_rect = Rect::from_min_max(Pos2::new(0.0, 42.0), Pos2::new(1168.0, 648.0));

        let mut run_frame =
            |hs: &mut HomeWorkspaceState, events: Vec<egui::Event>, time: f64| -> HomeAction {
                let mut act = HomeAction::None;
                let input = egui::RawInput {
                    screen_rect: Some(screen),
                    time: Some(time),
                    focused: true,
                    events,
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| {
                    ui.scope_builder(egui::UiBuilder::new().max_rect(workspace_rect), |ui| {
                        act = show_workspace(
                            ui,
                            &mut account,
                            &mut active_nav,
                            &mut more_tools_expanded,
                            &mut promo_slide,
                            hs,
                            &mut suite_textures,
                            &mut sidebar_icons,
                            &mut cleartype_text,
                            None,
                        );
                    });
                });
                out.textures_delta.clear();
                act
            };

        // Card 0: x=240..364, y=266..390; Card 1: x=374..498, y=266..390.
        // Press near left edge of Card 0 (248, 300) and drag across Card 1 to (560, 380).
        let p0 = Pos2::new(248.0, 300.0);
        let p1 = Pos2::new(560.0, 380.0);
        let _ = run_frame(&mut home_state, vec![egui::Event::PointerMoved(p0)], 0.10);
        let _ = run_frame(
            &mut home_state,
            vec![egui::Event::PointerButton {
                pos: p0,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
            0.12,
        );
        let a_drag = run_frame(&mut home_state, vec![egui::Event::PointerMoved(p1)], 0.14);
        assert_eq!(a_drag, HomeAction::None);
        assert!(home_state.marquee_select.active, "marquee drag must activate past 20px");
        assert_eq!(
            home_state.selected_project_ids.len(),
            2,
            "marquee spanning both cards must select both projects"
        );

        // Release mouse: marquee hides, both remain selected, and neither project opens.
        let a_rel = run_frame(
            &mut home_state,
            vec![egui::Event::PointerButton {
                pos: p1,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            0.16,
        );
        assert_eq!(a_rel, HomeAction::None);
        assert!(!home_state.marquee_select.active);
        assert_eq!(home_state.selected_project_ids.len(), 2);

        // Press `D` in multi-select mode -> opens `Move to Trash?` confirmation while keeping selection.
        let _ = run_frame(
            &mut home_state,
            vec![egui::Event::Key {
                key: egui::Key::D,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            0.22,
        );
        assert_eq!(home_state.pending_move_to_trash, Some(PendingMoveToTrash::Selected));
        assert_eq!(home_state.selected_project_ids.len(), 2);
        assert_eq!(home_state.saved_projects.len(), 2);

        // Press `Escape` -> cancels modal and keeps both projects & their selection intact.
        let _ = run_frame(
            &mut home_state,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            0.26,
        );
        assert!(home_state.pending_move_to_trash.is_none());
        assert_eq!(home_state.selected_project_ids.len(), 2);
        assert_eq!(home_state.saved_projects.len(), 2);

        // Trigger Delete again and press `Enter` -> confirms `Move to Trash?` and moves BOTH to Trash.
        let _ = run_frame(
            &mut home_state,
            vec![egui::Event::Key {
                key: egui::Key::D,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            0.30,
        );
        assert_eq!(home_state.pending_move_to_trash, Some(PendingMoveToTrash::Selected));
        let _ = run_frame(
            &mut home_state,
            vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            0.34,
        );
        assert!(home_state.pending_move_to_trash.is_none());
        assert!(home_state.selected_project_ids.is_empty());
        assert!(home_state.saved_projects.is_empty());
        assert_eq!(home_state.trashed_projects.len(), 2);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn projects_toolbar_trash_sits_flush_right_and_multi_bar_omits_upload() {
        let ctx = egui::Context::default();
        let mut account = AccountSummary::default();
        let mut active_nav = SidebarNavItem::Home;
        let mut more_tools_expanded = true;
        let mut promo_slide = 0usize;
        let mut home_state = HomeWorkspaceState::default();
        home_state.selected_project_ids.insert("draft_a".to_owned());
        home_state.selected_project_ids.insert("draft_b".to_owned());

        let mut suite_textures = SuiteTextures::default();
        let mut sidebar_icons = SidebarIconTextures::load(&ctx);
        let mut cleartype_text = ClearTypeTextCache::default();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1168.0, 648.0));
        let workspace_rect = Rect::from_min_max(Pos2::new(0.0, 42.0), Pos2::new(1168.0, 648.0));

        let mut run_frame =
            |hs: &mut HomeWorkspaceState, events: Vec<egui::Event>, time: f64| -> Option<Rect> {
                let mut bar_rect_out = None;
                let input = egui::RawInput {
                    screen_rect: Some(screen),
                    time: Some(time),
                    focused: true,
                    events,
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| {
                    ui.scope_builder(egui::UiBuilder::new().max_rect(workspace_rect), |ui| {
                        show_workspace(
                            ui,
                            &mut account,
                            &mut active_nav,
                            &mut more_tools_expanded,
                            &mut promo_slide,
                            hs,
                            &mut suite_textures,
                            &mut sidebar_icons,
                            &mut cleartype_text,
                            None,
                        );
                        let content_clip = Rect::from_min_max(
                            Pos2::new(
                                (workspace_rect.min.x + LayoutMetrics::HERO_CONTENT_LEFT).round(),
                                (workspace_rect.min.y + 2.0).round(),
                            ),
                            Pos2::new(
                                (workspace_rect.max.x - 60.0).round(),
                                (workspace_rect.max.y - 8.0).round(),
                            ),
                        );
                        if !hs.selected_project_ids.is_empty() {
                            bar_rect_out = compute_multi_operation_bar_rect(
                                ui,
                                &mut cleartype_text,
                                content_clip,
                                hs.selected_project_ids.len(),
                            );
                        }
                    });
                });
                out.textures_delta.clear();
                bar_rect_out
            };

        // Prime layout and verify compact 2-button multi-select bar (Delete + Cancel, no Upload).
        let bar_rect = run_frame(&mut home_state, vec![], 0.05)
            .expect("multi-select bar must render for 2 selected items");
        // Click Delete button (`24×24`, left of Cancel by 16px gap) -> opens Move to Trash confirmation.
        let delete_pt = Pos2::new(bar_rect.max.x - 10.0 - 24.0 - 16.0 - 12.0, bar_rect.center().y);
        run_frame(&mut home_state, vec![egui::Event::PointerMoved(delete_pt)], 0.06);
        run_frame(
            &mut home_state,
            vec![egui::Event::PointerButton {
                pos: delete_pt,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
            0.065,
        );
        run_frame(
            &mut home_state,
            vec![egui::Event::PointerButton {
                pos: delete_pt,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            0.07,
        );
        assert_eq!(
            home_state.pending_move_to_trash,
            Some(PendingMoveToTrash::Selected),
            "clicking first action button in 2-button pill must trigger Delete"
        );
        home_state.pending_move_to_trash = None;
        run_frame(&mut home_state, vec![], 0.075);

        // Click Cancel button (`24×24`, 10px from bar right edge) -> clears selection.
        let cancel_pt = Pos2::new(bar_rect.max.x - 10.0 - 12.0, bar_rect.center().y);
        run_frame(&mut home_state, vec![egui::Event::PointerMoved(cancel_pt)], 0.08);
        run_frame(
            &mut home_state,
            vec![egui::Event::PointerButton {
                pos: cancel_pt,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
            0.10,
        );
        run_frame(
            &mut home_state,
            vec![egui::Event::PointerButton {
                pos: cancel_pt,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            0.12,
        );
        assert!(
            home_state.selected_project_ids.is_empty(),
            "clicking right-most Cancel button in 2-button pill must clear selection"
        );

        // Click Trash button flush-right (`x=1043..1108`, `y=224..248`) -> opens Trash window.
        let trash_pt = Pos2::new(1075.0, 236.0);
        run_frame(&mut home_state, vec![egui::Event::PointerMoved(trash_pt)], 0.16);
        run_frame(
            &mut home_state,
            vec![egui::Event::PointerButton {
                pos: trash_pt,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
            0.18,
        );
        run_frame(
            &mut home_state,
            vec![egui::Event::PointerButton {
                pos: trash_pt,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            0.20,
        );
        assert!(
            home_state.trash_window_open,
            "Trash button must sit flush right after Project sync removal"
        );
    }

    #[test]
    fn async_project_cover_cache_decodes_on_worker_and_caches_missing_paths() {
        let ctx = egui::Context::default();
        let mut cache = ProjectCoverTextureCache::default();
        let dir = std::env::temp_dir().join(format!(
            "alurstudio_async_cover_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let cover_path = dir.join("draft_cover.png");
        std::fs::write(&cover_path, include_bytes!("../assets/brand-mark.png"))
            .expect("write png");
        let cover_str = cover_path.to_string_lossy().to_string();
        let missing_str = dir.join("does_not_exist.png").to_string_lossy().to_string();

        // First call is strictly non-blocking (returns None and enqueues background work).
        assert!(cache.get_or_load(&ctx, "d1", 10, Some(&cover_str)).is_none());
        assert!(cache.get_or_load(&ctx, "d2", 20, Some(&missing_str)).is_none());
        cache.poll_and_dispatch(&ctx);

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while std::time::Instant::now() < deadline {
            cache.poll_and_dispatch(&ctx);
            if cache.entries.contains_key("d1") && cache.failed.contains(&("d2".to_owned(), 20)) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(
            cache.get_or_load(&ctx, "d1", 10, Some(&cover_str)).is_some(),
            "decoded cover must become available via cache"
        );
        assert!(
            cache.failed.contains(&("d2".to_owned(), 20)),
            "missing cover must be marked failed to avoid re-queuing every frame"
        );
        assert!(cache.pending_jobs.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
