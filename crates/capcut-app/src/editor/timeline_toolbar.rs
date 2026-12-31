use super::*;

/// Resolves the exact CapCut 9.9 REA `24×24` icon texture for each `TimelineSelectTool`.
pub(super) fn select_tool_icon(
    editor_icons: &EditorIconTextures,
    tool: TimelineSelectTool,
) -> &egui::TextureHandle {
    match tool {
        TimelineSelectTool::Select => &editor_icons.tl_select,
        TimelineSelectTool::Split => &editor_icons.tl_mode_split,
        TimelineSelectTool::SelectLeftward => &editor_icons.tl_mode_select_left,
        TimelineSelectTool::SelectRightward => &editor_icons.tl_mode_select_right,
    }
}

/// Exact Timeline left-toolbar geometry (`toolHeaderButtons` + full-width `leftTabBar`).
/// Left buttons expand directly across the toolbar up to the right toolbar without a `<`/`>`
/// switch pill, while still guaranteeing every rendered icon is 100% whole inside `viewport`.
#[derive(Debug, Clone)]
pub(super) struct TimelineLeftToolbarLayout {
    pub(super) add_btn: Rect,
    pub(super) sep_1: Rect,
    pub(super) select_combo: Rect,
    pub(super) sep_2: Rect,
    pub(super) viewport: Rect,
    pub(super) item_rects: Vec<Rect>,
    pub(super) visible_mask: Vec<bool>,
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) content_width: f32,
    pub(super) max_scroll: f32,
    pub(super) item_scroll_stops: Vec<f32>,
}

impl TimelineLeftToolbarLayout {
    /// Clamps and snaps `scroll_x` to the nearest whole-item aligned stop in `item_scroll_stops`.
    pub(super) fn snap_scroll_x(&self, scroll_x: f32) -> f32 {
        if self.max_scroll <= 0.5 || self.item_scroll_stops.is_empty() {
            return 0.0;
        }
        let clamped = scroll_x.clamp(0.0, self.max_scroll);
        let mut best = self.item_scroll_stops[0];
        let mut best_dist = (clamped - best).abs();
        for &stop in &self.item_scroll_stops[1..] {
            let d = (clamped - stop).abs();
            if d < best_dist {
                best = stop;
                best_dist = d;
            }
        }
        best
    }

    /// Steps one whole-item stop forward (`delta > 0`) or backward (`delta < 0`).
    pub(super) fn step_scroll_x(&self, scroll_x: f32, delta: f32) -> f32 {
        if self.max_scroll <= 0.5 || self.item_scroll_stops.len() <= 1 {
            return 0.0;
        }
        let snapped = self.snap_scroll_x(scroll_x);
        let idx = self
            .item_scroll_stops
            .iter()
            .position(|&s| (s - snapped).abs() <= 0.5)
            .unwrap_or(0);
        let next_idx = if delta > 0.0 {
            (idx + 1).min(self.item_scroll_stops.len() - 1)
        } else {
            idx.saturating_sub(1)
        };
        self.item_scroll_stops[next_idx]
    }
}

/// Shared adaptive spacing profile for left + right Timeline toolbars so all 17 Video tools
/// and all right-toolbar controls fit cleanly on compact/Vertical screens (`>= 780px`) without
/// horizontal jitter when switching clip selections, while preserving airy `12px` spacing on wide
/// desktop layouts (`>= 1100px`).
#[derive(Debug, Clone, Copy)]
struct TimelineToolbarSpacing {
    header_spacing: f32,
    left_pad: f32,
    item_spacing: f32,
    right_gap: f32,
}

fn compute_timeline_toolbar_spacing(tb_width: f32) -> TimelineToolbarSpacing {
    if tb_width >= 1100.0 {
        TimelineToolbarSpacing {
            header_spacing: 8.0,
            left_pad: 8.0,
            item_spacing: 12.0,
            right_gap: 12.0,
        }
    } else if tb_width >= 944.0 {
        // Slider visible (`293px` right items + `385px` Video left items + `118px` fixed chrome = `796px`, 24 item gaps).
        let s = ((tb_width - 796.0) / 24.0).floor().clamp(6.0, 12.0);
        TimelineToolbarSpacing {
            header_spacing: 6.0,
            left_pad: 6.0,
            item_spacing: s,
            right_gap: 10.0,
        }
    } else if tb_width >= 800.0 {
        // Compact/Vertical layout without slider (`197px` right items + `385px` Video left items + `118px` chrome = `700px`, 23 gaps).
        // At `848px`: uniform `6px` spacing fits all 17 Video tools + 8 right tools simultaneously.
        let s = ((tb_width - 700.0) / 23.0).floor().clamp(4.0, 10.0);
        TimelineToolbarSpacing {
            header_spacing: 6.0,
            left_pad: 6.0,
            item_spacing: s,
            right_gap: 10.0,
        }
    } else {
        // Ultra-compact fallback: safe `4px` floor keeps `24×24` hit targets cleanly separated (`>= 780px` fits all 17 Video tools).
        TimelineToolbarSpacing {
            header_spacing: 4.0,
            left_pad: 4.0,
            item_spacing: 4.0,
            right_gap: 8.0,
        }
    }
}

/// Computes exact physical-pixel rects for the dynamic left toolbar using adaptive spacing
/// (`4px..=12px`), spanning cleanly up to `right_toolbar_min_x - right_gap` so all tools sit
/// inline in a single straight row even on compact Vertical screens (`>= 780px`).
pub(super) fn compute_timeline_left_toolbar_layout(
    tb_rect: Rect,
    right_toolbar_min_x: f32,
    items: &[TimelineLeftItem],
    scroll_x: f32,
) -> TimelineLeftToolbarLayout {
    const HEADER_LEFT_MARGIN: f32 = 4.0;
    const BTN: f32 = 24.0;
    const COMBO_W: f32 = 44.0;

    let sp = compute_timeline_toolbar_spacing(tb_rect.width());
    let header_spacing = sp.header_spacing;
    let left_pad = sp.left_pad;
    let item_spacing = sp.item_spacing;

    let btn_y = (tb_rect.min.y + 4.0).round();
    let sep_y = (tb_rect.min.y + 8.0).round();
    let mut x = (tb_rect.min.x + HEADER_LEFT_MARGIN).round();

    let add_btn = Rect::from_min_size(Pos2::new(x, btn_y), Vec2::splat(BTN));
    x += BTN + header_spacing;

    let sep_1 = Rect::from_min_size(Pos2::new(x, sep_y), Vec2::new(1.0, 16.0));
    x += 1.0 + header_spacing;

    let select_combo = Rect::from_min_size(Pos2::new(x, btn_y), Vec2::new(COMBO_W, BTN));
    x += COMBO_W + header_spacing;

    let sep_2 = Rect::from_min_size(Pos2::new(x, sep_y), Vec2::new(1.0, 16.0));
    let left_tab_min_x = (sep_2.max.x + header_spacing).round();

    let mut rel_min = Vec::with_capacity(items.len());
    let mut rel_max = Vec::with_capacity(items.len());
    let mut rel_cursor = left_pad;
    for &item in items {
        let w = item.width_px();
        rel_min.push(rel_cursor);
        rel_max.push(rel_cursor + w);
        rel_cursor += w + item_spacing;
    }
    let items_sum: f32 = items.iter().map(|it| it.width_px()).sum();
    let content_width = items_sum + (items.len().saturating_sub(1) as f32) * item_spacing;
    let natural_end = rel_max.last().copied().unwrap_or(0.0);

    // Span directly across the full toolbar width up to the right toolbar (no center cap, no `<`/`>` pill).
    let viewport_max_x = (right_toolbar_min_x - sp.right_gap)
        .max(left_tab_min_x + BTN)
        .round();
    let viewport = Rect::from_min_max(
        Pos2::new(left_tab_min_x, tb_rect.min.y),
        Pos2::new(viewport_max_x, tb_rect.max.y),
    );
    let usable_w = viewport.width();
    let usable_right = viewport.max.x;
    let needs_scroll = natural_end > usable_w + 0.5;

    // Whole-item aligned scroll stops remain active for mouse-wheel fallback on ultra-narrow windows.
    let last_non_sep = items
        .iter()
        .rposition(|it| !matches!(it, TimelineLeftItem::Separator));
    let tail_scroll = if needs_scroll {
        if let Some(last_idx) = last_non_sep {
            let last_end = rel_max[last_idx];
            let tail_first = (0..=last_idx)
                .find(|&i| {
                    !matches!(items[i], TimelineLeftItem::Separator)
                        && (last_end - rel_min[i] + left_pad) <= usable_w + 0.5
                })
                .unwrap_or(last_idx);
            (rel_min[tail_first] - left_pad).max(0.0).round()
        } else {
            0.0
        }
    } else {
        0.0
    };

    let mut item_scroll_stops = vec![0.0f32];
    if needs_scroll && tail_scroll > 0.5 {
        for (i, &item) in items.iter().enumerate() {
            if matches!(item, TimelineLeftItem::Separator) {
                continue;
            }
            let s = (rel_min[i] - left_pad).max(0.0).round();
            if s > 0.5 && s < tail_scroll - 0.5 {
                if item_scroll_stops.last().is_none_or(|&prev| (s - prev).abs() > 0.5) {
                    item_scroll_stops.push(s);
                }
            }
        }
        if item_scroll_stops.last().is_none_or(|&prev| (tail_scroll - prev).abs() > 0.5) {
            item_scroll_stops.push(tail_scroll);
        }
    }

    let max_scroll = tail_scroll;
    let clamped_scroll = if needs_scroll {
        scroll_x.clamp(0.0, max_scroll).round()
    } else {
        0.0
    };

    let mut item_rects = Vec::with_capacity(items.len());
    for (idx, &item) in items.iter().enumerate() {
        let x0 = (left_tab_min_x + rel_min[idx] - clamped_scroll).round();
        let w = item.width_px();
        let rect = if matches!(item, TimelineLeftItem::Separator) {
            Rect::from_min_size(Pos2::new(x0, sep_y), Vec2::new(w, 16.0))
        } else {
            Rect::from_min_size(Pos2::new(x0, btn_y), Vec2::splat(BTN))
        };
        item_rects.push(rect);
    }

    // Whole-icon visibility mask: never render a partially clipped button or an orphaned edge divider.
    let mut visible_mask = vec![false; items.len()];
    for (idx, &item) in items.iter().enumerate() {
        if matches!(item, TimelineLeftItem::Separator) {
            continue;
        }
        let r = item_rects[idx];
        if r.min.x >= viewport.min.x - 0.5 && r.max.x <= usable_right + 0.5 {
            visible_mask[idx] = true;
        }
    }
    for (idx, &item) in items.iter().enumerate() {
        if !matches!(item, TimelineLeftItem::Separator) {
            continue;
        }
        let r = item_rects[idx];
        let in_bounds = r.min.x >= viewport.min.x - 0.5 && r.max.x <= usable_right + 0.5;
        let has_left = visible_mask[..idx].iter().any(|&v| v);
        let has_right = visible_mask[idx + 1..].iter().any(|&v| v);
        visible_mask[idx] = in_bounds && has_left && has_right;
    }

    TimelineLeftToolbarLayout {
        add_btn,
        sep_1,
        select_combo,
        sep_2,
        viewport,
        item_rects,
        visible_mask,
        content_width,
        max_scroll,
        item_scroll_stops,
    }
}

/// Paints a CapCut 10.1 `MainTimelineToolbarPopup.qml` `#303030` surface (`r=4`, double border
/// `0.5px #242424` outer + `0.5px #3E3E40` inner + subtle drop shadow).
pub(super) fn paint_toolbar_popup_surface(painter: &egui::Painter, rect: Rect) {
    painter.rect_filled(
        rect.expand(3.0).translate(Vec2::new(0.0, 2.0)),
        CornerRadius::same(6),
        Color32::from_rgba_unmultiplied(0, 0, 0, 56),
    );
    painter.rect_filled(rect, CornerRadius::same(4), Color32::from_rgb(0x30, 0x30, 0x30));
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0, Color32::from_rgb(0x24, 0x24, 0x24)),
        StrokeKind::Outside,
    );
    painter.rect_stroke(
        rect.shrink(0.5),
        CornerRadius::same(4),
        Stroke::new(1.0, Color32::from_rgb(0x3E, 0x3E, 0x40)),
        StrokeKind::Inside,
    );
}

/// Paints a CapCut `10.1.0.4336` `GroupCheckbox` (`12×12`, `r=3`: solid `#595959` unchecked,
/// `#00C1CD` checked with crisp white checkmark, or `#00C1CD` with horizontal dash when mixed).
pub(super) fn paint_popup_group_checkbox(
    painter: &egui::Painter,
    box_rect: Rect,
    state: ::timeline::UniformScaleCheckState,
    hovered: bool,
    disabled: bool,
    editor_icons: &EditorIconTextures,
) {
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    match state {
        ::timeline::UniformScaleCheckState::Checked => {
            let fill = if disabled {
                Color32::from_rgba_unmultiplied(0x00, 0xC1, 0xCD, 80)
            } else {
                rgb(EditorPalette::BRAND_CYAN)
            };
            painter.rect_filled(box_rect, CornerRadius::same(3), fill);
            let tint = if disabled {
                Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 110)
            } else {
                Color32::WHITE
            };
            painter.image(editor_icons.checkbox_checked.id(), box_rect, uv, tint);
        }
        ::timeline::UniformScaleCheckState::PartiallyChecked => {
            let fill = if disabled {
                Color32::from_rgba_unmultiplied(0x00, 0xC1, 0xCD, 80)
            } else {
                rgb(EditorPalette::BRAND_CYAN)
            };
            painter.rect_filled(box_rect, CornerRadius::same(3), fill);
            let c = box_rect.center();
            painter.line_segment(
                [Pos2::new(c.x - 3.0, c.y), Pos2::new(c.x + 3.0, c.y)],
                Stroke::new(1.5, Color32::WHITE),
            );
        }
        ::timeline::UniformScaleCheckState::Unchecked => {
            let fill = if disabled {
                Color32::from_rgb(0x36, 0x36, 0x38)
            } else if hovered {
                Color32::from_rgb(0x6C, 0x6C, 0x70)
            } else {
                Color32::from_rgb(0x59, 0x59, 0x59)
            };
            painter.rect_filled(box_rect, CornerRadius::same(3), fill);
        }
    }
}

/// Paints a CapCut `10.1.0.4336` `12×12` checkbox inside `MainTimelineToolbarPopup.qml`.
pub(super) fn paint_popup_checkbox(
    painter: &egui::Painter,
    box_rect: Rect,
    checked: bool,
    editor_icons: &EditorIconTextures,
) {
    let state = if checked {
        ::timeline::UniformScaleCheckState::Checked
    } else {
        ::timeline::UniformScaleCheckState::Unchecked
    };
    paint_popup_group_checkbox(painter, box_rect, state, false, false, editor_icons);
}

struct PopupComboResult<T> {
    picked: Option<T>,
    is_open: bool,
    consumed_escape: bool,
    pointer_over_dropdown: bool,
}

/// Paints a CapCut `10.1.0.4336` `VEComboBox` (`128×22`, `#3B3B3B`, `r=4`, `8px` left text inset,
/// right chevron, `Order::Debug` dropdown menu) inside `MainTimelineToolbarPopup.qml`.
#[allow(clippy::too_many_arguments)]
fn paint_popup_ve_combo<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    id: &str,
    peer_popup_ids: &[&str],
    combo_rect: Rect,
    enabled: bool,
    current: T,
    is_mix: bool,
    items: &[T],
    label_of: impl Fn(T) -> &'static str,
    cleartype_text: &mut ClearTypeTextCache,
) -> PopupComboResult<T> {
    let mut out = PopupComboResult {
        picked: None,
        is_open: false,
        consumed_escape: false,
        pointer_over_dropdown: false,
    };
    let popup_id = egui::Id::NULL.with((id, "open"));
    let mut is_open = enabled
        && ui
            .ctx()
            .data(|d| d.get_temp::<bool>(popup_id))
            .unwrap_or(false);

    let resp = ui.interact(
        combo_rect,
        egui::Id::NULL.with((id, "btn")),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(if enabled {
            CursorIcon::PointingHand
        } else {
            CursorIcon::NotAllowed
        });
    }
    if enabled && resp.clicked() {
        is_open = !is_open;
        ui.ctx().data_mut(|d| {
            d.insert_temp(popup_id, is_open);
            if is_open {
                for peer in peer_popup_ids {
                    d.insert_temp(egui::Id::NULL.with((*peer, "open")), false);
                }
            }
        });
    }

    let combo_bg = if !enabled {
        Color32::from_rgb(0x34, 0x34, 0x36)
    } else if is_open || resp.hovered() {
        Color32::from_rgb(0x46, 0x46, 0x49)
    } else {
        Color32::from_rgb(0x3B, 0x3B, 0x3B)
    };
    let fg = if enabled {
        rgb(EditorPalette::TEXT_PRIMARY)
    } else {
        Color32::from_rgb(0x6E, 0x6E, 0x72)
    };
    ui.painter()
        .rect_filled(combo_rect, CornerRadius::same(4), combo_bg);
    if is_open {
        ui.painter().rect_stroke(
            combo_rect,
            CornerRadius::same(4),
            Stroke::new(1.0, Color32::from_rgb(0x52, 0x52, 0x58)),
            StrokeKind::Inside,
        );
    }

    let current_text = if is_mix { "-" } else { label_of(current) };
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new((combo_rect.min.x + 8.0).round(), combo_rect.center().y.round()),
        current_text,
        11.0,
        CtWeight::Regular,
        fg,
        combo_bg,
    );

    let chev_col = if enabled {
        Color32::from_rgb(0xEA, 0xEA, 0xEA)
    } else {
        Color32::from_rgb(0x6E, 0x6E, 0x72)
    };
    let cx = (combo_rect.max.x - 9.0).round();
    let cy = combo_rect.center().y;
    let chev_stroke = Stroke::new(1.3, chev_col);
    if is_open {
        ui.painter().line_segment(
            [Pos2::new(cx - 3.0, cy + 1.4), Pos2::new(cx, cy - 1.7)],
            chev_stroke,
        );
        ui.painter().line_segment(
            [Pos2::new(cx, cy - 1.7), Pos2::new(cx + 3.0, cy + 1.4)],
            chev_stroke,
        );
    } else {
        ui.painter().line_segment(
            [Pos2::new(cx - 3.0, cy - 1.4), Pos2::new(cx, cy + 1.7)],
            chev_stroke,
        );
        ui.painter().line_segment(
            [Pos2::new(cx, cy + 1.7), Pos2::new(cx + 3.0, cy - 1.4)],
            chev_stroke,
        );
    }

    if is_open {
        let item_h = 28.0;
        let pad_v = 4.0;
        let dd_h = (items.len() as f32) * item_h + pad_v * 2.0;
        let dd_w = combo_rect.width().max(128.0);
        let screen = ui.ctx().content_rect();
        let dd_y = if combo_rect.max.y + 3.0 + dd_h <= screen.max.y - 6.0 {
            (combo_rect.max.y + 3.0).round()
        } else {
            (combo_rect.min.y - 3.0 - dd_h).max(screen.min.y + 6.0).round()
        };
        let dd_x = combo_rect
            .min
            .x
            .clamp(screen.min.x + 6.0, (screen.max.x - dd_w - 6.0).max(screen.min.x + 6.0))
            .round();
        let dd_rect = Rect::from_min_size(Pos2::new(dd_x, dd_y), Vec2::new(dd_w, dd_h));
        let pointer = ui.input(|i| i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()));
        out.pointer_over_dropdown = pointer.is_some_and(|p| dd_rect.contains(p));

        let esc_pressed = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let clicked_outside = ui.input(|i| {
            i.pointer.primary_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !dd_rect.contains(p) && !combo_rect.contains(p))
        });
        if esc_pressed {
            ui.ctx().data_mut(|d| d.insert_temp(popup_id, false));
            out.consumed_escape = true;
            return out;
        }
        if clicked_outside {
            ui.ctx().data_mut(|d| d.insert_temp(popup_id, false));
            return out;
        }

        out.is_open = true;
        let dd_bg = Color32::from_rgb(0x28, 0x28, 0x2B);
        let dd_hover = Color32::from_rgb(0x3B, 0x3B, 0x3F);
        let text_primary = rgb(EditorPalette::TEXT_PRIMARY);
        egui::Area::new(egui::Id::NULL.with((id, "dropdown")))
            .order(egui::Order::Debug)
            .fixed_pos(dd_rect.min)
            .constrain(false)
            .interactable(true)
            .show(ui.ctx(), |ui| {
                let (r, _) = ui.allocate_exact_size(dd_rect.size(), Sense::hover());
                let shadow = egui::Shadow {
                    offset: [0, 4],
                    blur: 10,
                    spread: 0,
                    color: Color32::from_rgba_unmultiplied(0, 0, 0, 115),
                };
                ui.painter().add(shadow.as_shape(r, CornerRadius::same(6)));
                ui.painter().rect_filled(r, CornerRadius::same(6), dd_bg);
                ui.painter().rect_stroke(
                    r,
                    CornerRadius::same(6),
                    Stroke::new(1.0, Color32::from_rgb(0x3E, 0x3E, 0x44)),
                    StrokeKind::Inside,
                );
                for (idx, &val) in items.iter().enumerate() {
                    let iy = r.min.y + pad_v + (idx as f32) * item_h;
                    let irect = Rect::from_min_size(
                        Pos2::new(r.min.x + 4.0, iy),
                        Vec2::new(r.width() - 8.0, item_h),
                    );
                    let iresp = ui.interact(
                        irect,
                        egui::Id::NULL.with((id, "opt", idx)),
                        Sense::click(),
                    );
                    let ibg = if iresp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        ui.painter()
                            .rect_filled(irect, CornerRadius::same(4), dd_hover);
                        dd_hover
                    } else {
                        dd_bg
                    };
                    if !is_mix && current == val {
                        let kx = irect.min.x + 10.0;
                        let ky = irect.center().y;
                        let cyan = rgb(EditorPalette::BRAND_CYAN);
                        ui.painter().line_segment(
                            [Pos2::new(kx - 2.8, ky + 0.2), Pos2::new(kx - 0.6, ky + 2.4)],
                            Stroke::new(1.5, cyan),
                        );
                        ui.painter().line_segment(
                            [Pos2::new(kx - 0.6, ky + 2.4), Pos2::new(kx + 3.2, ky - 2.0)],
                            Stroke::new(1.5, cyan),
                        );
                    }
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(irect.min.x + 22.0, irect.center().y.round()),
                        label_of(val),
                        11.0,
                        CtWeight::Regular,
                        text_primary,
                        ibg,
                    );
                    if iresp.clicked() {
                        out.picked = Some(val);
                        out.is_open = false;
                        ui.ctx().data_mut(|d| d.insert_temp(popup_id, false));
                    }
                }
            });
    }

    out
}

/// Paints an interactive horizontal slider row inside `MainTimelineToolbarPopup.qml`
/// (e.g., `Feather`, `Expand`, `Intensity`). Returns `Some(new_val)` when dragged/clicked.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_popup_slider_row(
    ui: &mut egui::Ui,
    id: &str,
    row_rect: Rect,
    label: &str,
    value: i32,
    min_val: i32,
    max_val: i32,
    cleartype_text: &mut ClearTypeTextCache,
) -> Option<i32> {
    let bg = Color32::from_rgb(0x30, 0x30, 0x30);
    let fg = Color32::from_rgb(0xD8, 0xD8, 0xDC);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(row_rect.min.x + 12.0, row_rect.center().y.round()),
        label,
        11.0,
        CtWeight::Regular,
        fg,
        bg,
    );
    let val_str = value.to_string();
    let val_w = cleartype_text.measure_width(ui, &val_str, 11.0, CtWeight::Regular, fg, bg);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new((row_rect.max.x - 12.0 - val_w).round(), row_rect.center().y.round()),
        &val_str,
        11.0,
        CtWeight::Regular,
        fg,
        bg,
    );
    let track_min_x = (row_rect.min.x + 68.0).round();
    let track_max_x = (row_rect.max.x - 42.0).round();
    let track_y = row_rect.center().y.round();
    let track_rect = Rect::from_min_max(
        Pos2::new(track_min_x, track_y - 8.0),
        Pos2::new(track_max_x, track_y + 8.0),
    );
    let resp = ui.interact(track_rect, egui::Id::NULL.with(id), Sense::click_and_drag());
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let span = (max_val - min_val).max(1) as f32;
    let frac = ((value - min_val) as f32 / span).clamp(0.0, 1.0);
    let thumb_x = (track_min_x + frac * (track_max_x - track_min_x)).round();
    ui.painter().rect_filled(
        Rect::from_min_max(Pos2::new(track_min_x, track_y - 1.0), Pos2::new(track_max_x, track_y + 1.0)),
        CornerRadius::same(1),
        Color32::from_rgb(0x56, 0x56, 0x5A),
    );
    let active_x0 = if min_val < 0 {
        let zero_x = (track_min_x + ((-min_val) as f32 / span) * (track_max_x - track_min_x)).round();
        zero_x.min(thumb_x)
    } else {
        track_min_x
    };
    let active_x1 = if min_val < 0 {
        let zero_x = (track_min_x + ((-min_val) as f32 / span) * (track_max_x - track_min_x)).round();
        zero_x.max(thumb_x)
    } else {
        thumb_x
    };
    ui.painter().rect_filled(
        Rect::from_min_max(Pos2::new(active_x0, track_y - 1.0), Pos2::new(active_x1, track_y + 1.0)),
        CornerRadius::same(1),
        rgb(EditorPalette::BRAND_CYAN),
    );
    ui.painter().circle_filled(Pos2::new(thumb_x, track_y), 5.0, Color32::WHITE);

    if resp.clicked() || resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((pos.x - track_min_x) / (track_max_x - track_min_x).max(1.0)).clamp(0.0, 1.0);
            let next = (min_val as f32 + t * span).round() as i32;
            if next != value {
                return Some(next.clamp(min_val, max_val));
            }
        }
    }
    None
}

struct PopupSpinSliderResult {
    new_value: Option<i32>,
    record_undo: bool,
    editing_active: bool,
    consumed_escape: bool,
}

/// Paints CapCut `10.1.0.4336` `ParamSettingSliderViewEx` + `VESpinBoxSlider` row inside a
/// `240px`-wide `MainTimelineToolbarPopup.qml` (`Intensity`, left `1×7` zero-tick `|`, `2px`
/// bright white `#FAFAFA` filled track + `#5A5A5E` unfilled track, `8×12` white rounded capsule
/// thumb `r=3`, `54×22` `#1C1C1C` editable numeric box + `2px` gap + `16×22` `#3B3B3B` `^/v`
/// stepper pill). Renders at CapCut `opacity: 0.3` dimmed palette when `enabled == false`.
#[allow(clippy::too_many_arguments)]
fn paint_popup_vespinbox_slider_row(
    ui: &mut egui::Ui,
    id: &str,
    row_rect: Rect,
    label: &str,
    value: i32,
    min_val: i32,
    max_val: i32,
    default_val: i32,
    enabled: bool,
    cleartype_text: &mut ClearTypeTextCache,
) -> PopupSpinSliderResult {
    let mut out = PopupSpinSliderResult {
        new_value: None,
        record_undo: false,
        editing_active: false,
        consumed_escape: false,
    };
    let bg = Color32::from_rgb(0x30, 0x30, 0x30);
    let cy = row_rect.center().y.round();

    let (
        label_fg,
        fill_col,
        track_col,
        thumb_col,
        box_bg,
        val_fg,
        step_bg,
        step_hover_bg,
        chev_col,
    ) = if enabled {
        (
            Color32::from_rgb(0xE0, 0xE0, 0xE4),
            Color32::from_rgb(0xFA, 0xFA, 0xFA),
            Color32::from_rgb(0x5A, 0x5A, 0x5E),
            Color32::WHITE,
            Color32::from_rgb(0x1C, 0x1C, 0x1C),
            Color32::from_rgb(0xFA, 0xFA, 0xFA),
            Color32::from_rgb(0x3B, 0x3B, 0x3B),
            Color32::from_rgb(0x4A, 0x4A, 0x4E),
            Color32::from_rgb(0xE8, 0xE8, 0xEC),
        )
    } else {
        (
            Color32::from_rgb(0x6D, 0x6D, 0x71),
            Color32::from_rgb(0x58, 0x58, 0x5C),
            Color32::from_rgb(0x3D, 0x3D, 0x40),
            Color32::from_rgb(0x6E, 0x6E, 0x72),
            Color32::from_rgb(0x28, 0x28, 0x2A),
            Color32::from_rgb(0x6D, 0x6D, 0x71),
            Color32::from_rgb(0x35, 0x35, 0x37),
            Color32::from_rgb(0x35, 0x35, 0x37),
            Color32::from_rgb(0x68, 0x68, 0x6C),
        )
    };

    // 1. Label (`leftMargin: 12`, double-click resets to `default_val` per `ParamSettingSliderView.qml`).
    let lbl_w = cleartype_text.measure_width(ui, label, 11.0, CtWeight::Regular, label_fg, bg);
    let lbl_rect = Rect::from_min_size(
        Pos2::new(row_rect.min.x + 12.0, cy - 11.0),
        Vec2::new(lbl_w.max(44.0), 22.0),
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(row_rect.min.x + 12.0, cy),
        label,
        11.0,
        CtWeight::Regular,
        label_fg,
        bg,
    );
    if enabled {
        let lbl_resp = ui.interact(lbl_rect, egui::Id::NULL.with((id, "lbl")), Sense::click());
        if lbl_resp.double_clicked() && value != default_val {
            out.new_value = Some(default_val.clamp(min_val, max_val));
            out.record_undo = true;
        }
    }

    // 2. CapCut `VESlider` (`relX = 67..137`, left zero-tick `|`, `2px` white fill, `8×12` capsule thumb).
    let track_min_x = (row_rect.min.x + 67.0).round();
    let track_max_x = (row_rect.min.x + 137.0).round();
    let thumb_w = 8.0;
    let thumb_h = 12.0;
    let thumb_min_cx = track_min_x + thumb_w * 0.5;
    let thumb_max_cx = (track_max_x - thumb_w * 0.5).max(thumb_min_cx + 1.0);
    let span = (max_val - min_val).max(1) as f32;
    let slider_hit = Rect::from_min_max(
        Pos2::new(track_min_x - 3.0, cy - 10.0),
        Pos2::new(track_max_x + 3.0, cy + 10.0),
    );
    if enabled {
        let s_resp = ui.interact(
            slider_hit,
            egui::Id::NULL.with((id, "slider")),
            Sense::click_and_drag(),
        );
        if s_resp.hovered() || s_resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if s_resp.double_clicked() {
            if value != default_val {
                out.new_value = Some(default_val.clamp(min_val, max_val));
                out.record_undo = true;
            }
        } else if s_resp.clicked() || s_resp.dragged() {
            if let Some(pos) = s_resp.interact_pointer_pos() {
                let t = ((pos.x - thumb_min_cx) / (thumb_max_cx - thumb_min_cx)).clamp(0.0, 1.0);
                let next = (min_val as f32 + t * span).round() as i32;
                let clamped = next.clamp(min_val, max_val);
                if clamped != value {
                    out.new_value = Some(clamped);
                    out.record_undo = s_resp.clicked() || s_resp.drag_started();
                }
            }
        }
    }

    let cur_val = out.new_value.unwrap_or(value).clamp(min_val, max_val);
    let frac = ((cur_val - min_val) as f32 / span).clamp(0.0, 1.0);
    let thumb_cx = (thumb_min_cx + frac * (thumb_max_cx - thumb_min_cx)).round();

    // Unfilled track (`2px` tall)
    ui.painter().rect_filled(
        Rect::from_min_max(
            Pos2::new(track_min_x, cy - 1.0),
            Pos2::new(track_max_x, cy + 1.0),
        ),
        CornerRadius::same(1),
        track_col,
    );
    // Filled track (`track_min_x..thumb_cx`, bright `#FAFAFA`)
    if thumb_cx > track_min_x + 0.5 {
        ui.painter().rect_filled(
            Rect::from_min_max(
                Pos2::new(track_min_x, cy - 1.0),
                Pos2::new(thumb_cx, cy + 1.0),
            ),
            CornerRadius::same(1),
            fill_col,
        );
    }
    // Left `0` mark tick (`1×7px` vertical white stop matching CapCut `media_1798540865461_755841d6.png`)
    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(track_min_x, cy - 3.5), Vec2::new(1.0, 7.0)),
        CornerRadius::ZERO,
        fill_col,
    );
    // Vertical rounded white capsule thumb (`8×12`, `r=3`)
    ui.painter().rect_filled(
        Rect::from_center_size(Pos2::new(thumb_cx, cy), Vec2::new(thumb_w, thumb_h)),
        CornerRadius::same(3),
        thumb_col,
    );

    // 3. CapCut `VESpinBox` (`54×22` dark `#1C1C1C` value input + `2px` gap + `16×22` `#3B3B3B` stepper).
    let box_rect = Rect::from_min_size(
        Pos2::new((row_rect.max.x - 12.0 - 72.0).round(), (cy - 11.0).round()),
        Vec2::new(54.0, 22.0),
    );
    let step_rect = Rect::from_min_size(
        Pos2::new((row_rect.max.x - 12.0 - 16.0).round(), (cy - 11.0).round()),
        Vec2::new(16.0, 22.0),
    );

    let edit_active_id = egui::Id::NULL.with((id, "spin_editing"));
    let edit_buf_id = egui::Id::NULL.with((id, "spin_buf"));
    let edit_widget_id = egui::Id::NULL.with((id, "spin_te"));
    let mut is_editing = enabled
        && ui
            .ctx()
            .data(|d| d.get_temp::<bool>(edit_active_id))
            .unwrap_or(false);

    if is_editing {
        out.editing_active = true;
        let mut buf = ui
            .ctx()
            .data(|d| d.get_temp::<String>(edit_buf_id))
            .unwrap_or_else(|| cur_val.to_string());
        ui.painter()
            .rect_filled(box_rect, CornerRadius::same(4), box_bg);
        ui.painter().rect_stroke(
            box_rect,
            CornerRadius::same(4),
            Stroke::new(1.0, rgb(EditorPalette::BRAND_CYAN)),
            egui::StrokeKind::Inside,
        );
        let te_rect = box_rect.shrink2(Vec2::new(4.0, 3.0));
        let te_resp = ui.put(
            te_rect,
            egui::TextEdit::singleline(&mut buf)
                .id(edit_widget_id)
                .frame(egui::Frame::NONE)
                .align(egui::Align2::CENTER_CENTER)
                .font(egui::FontId::proportional(11.0))
                .text_color(val_fg)
                .char_limit(4),
        );
        buf.retain(|ch| ch.is_ascii_digit() || (min_val < 0 && ch == '-'));
        let enter_pressed = ui.input(|i| i.key_pressed(egui::Key::Enter));
        let esc_pressed = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if esc_pressed {
            is_editing = false;
            out.editing_active = false;
            out.consumed_escape = true;
        } else if enter_pressed || te_resp.lost_focus() {
            if let Ok(parsed) = buf.trim().parse::<i32>() {
                let clamped = parsed.clamp(min_val, max_val);
                if clamped != value {
                    out.new_value = Some(clamped);
                    out.record_undo = true;
                }
            }
            is_editing = false;
            out.editing_active = false;
        } else {
            ui.ctx().data_mut(|d| d.insert_temp(edit_buf_id, buf));
        }
        ui.ctx().data_mut(|d| d.insert_temp(edit_active_id, is_editing));
    } else {
        ui.painter()
            .rect_filled(box_rect, CornerRadius::same(4), box_bg);
        let val_str = cur_val.to_string();
        cleartype_text.paint_center_w(
            ui,
            box_rect.center().round(),
            &val_str,
            11.0,
            CtWeight::Regular,
            val_fg,
            box_bg,
        );
        if enabled {
            let b_resp = ui.interact(
                box_rect,
                egui::Id::NULL.with((id, "spin_box")),
                Sense::click(),
            );
            if b_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::Text);
                let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
                if scroll_y.abs() >= 1.0 {
                    let step = if scroll_y > 0.0 { 1 } else { -1 };
                    let clamped = (cur_val + step).clamp(min_val, max_val);
                    if clamped != value {
                        out.new_value = Some(clamped);
                        out.record_undo = true;
                    }
                }
            }
            if b_resp.clicked() {
                ui.ctx().data_mut(|d| {
                    d.insert_temp(edit_active_id, true);
                    d.insert_temp(edit_buf_id, cur_val.to_string());
                });
                ui.memory_mut(|m| m.request_focus(edit_widget_id));
                out.editing_active = true;
            }
        }
    }

    // Stepper pill (`16×22`, top half `+1`, bottom half `-1`, vertical drag scrub).
    let up_rect = Rect::from_min_size(step_rect.min, Vec2::new(step_rect.width(), 11.0));
    let dn_rect = Rect::from_min_size(
        Pos2::new(step_rect.min.x, step_rect.min.y + 11.0),
        Vec2::new(step_rect.width(), 11.0),
    );
    let mut step_hovered_up = false;
    let mut step_hovered_dn = false;
    if enabled {
        let up_resp = ui.interact(up_rect, egui::Id::NULL.with((id, "step_up")), Sense::click_and_drag());
        let dn_resp = ui.interact(dn_rect, egui::Id::NULL.with((id, "step_dn")), Sense::click_and_drag());
        step_hovered_up = up_resp.hovered();
        step_hovered_dn = dn_resp.hovered();
        if step_hovered_up || step_hovered_dn || up_resp.dragged() || dn_resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if up_resp.clicked() {
            let clamped = (cur_val + 1).clamp(min_val, max_val);
            if clamped != value {
                out.new_value = Some(clamped);
                out.record_undo = true;
            }
        } else if dn_resp.clicked() {
            let clamped = (cur_val - 1).clamp(min_val, max_val);
            if clamped != value {
                out.new_value = Some(clamped);
                out.record_undo = true;
            }
        } else if up_resp.dragged() || dn_resp.dragged() {
            let dy = if up_resp.dragged() {
                up_resp.drag_delta().y
            } else {
                dn_resp.drag_delta().y
            };
            if dy.abs() > 0.5 {
                let next = (cur_val as f32 - dy * 0.5).round() as i32;
                let clamped = next.clamp(min_val, max_val);
                if clamped != value {
                    out.new_value = Some(clamped);
                    out.record_undo = up_resp.drag_started() || dn_resp.drag_started();
                }
            }
        }
    }

    ui.painter()
        .rect_filled(step_rect, CornerRadius::same(4), step_bg);
    if step_hovered_up {
        ui.painter().rect_filled(
            up_rect,
            CornerRadius {
                nw: 4,
                ne: 4,
                sw: 0,
                se: 0,
            },
            step_hover_bg,
        );
    } else if step_hovered_dn {
        ui.painter().rect_filled(
            dn_rect,
            CornerRadius {
                nw: 0,
                ne: 0,
                sw: 4,
                se: 4,
            },
            step_hover_bg,
        );
    }

    let ax = step_rect.center().x;
    let ay = step_rect.center().y;
    let chev_stroke = Stroke::new(1.4, chev_col);
    // Crisp up chevron `^`
    ui.painter()
        .line_segment([Pos2::new(ax - 2.6, ay - 2.2), Pos2::new(ax, ay - 4.8)], chev_stroke);
    ui.painter()
        .line_segment([Pos2::new(ax, ay - 4.8), Pos2::new(ax + 2.6, ay - 2.2)], chev_stroke);
    // Crisp down chevron `v`
    ui.painter()
        .line_segment([Pos2::new(ax - 2.6, ay + 2.2), Pos2::new(ax, ay + 4.8)], chev_stroke);
    ui.painter()
        .line_segment([Pos2::new(ax, ay + 4.8), Pos2::new(ax + 2.6, ay + 2.2)], chev_stroke);

    out
}

/// Paints CapCut `10.1.0.4336` `ParamSettingSliderView` + `VESpinBoxSlider.SliderType.Degree`
/// (`degreeTable: [0, 25, 50, 75, 100]`, `stepSize: 25`, `default: 75`) inside a `240px`-wide
/// `MainTimelineToolbarPopup.qml` (`enhanceVoicePopup` standalone & inside `soundQualityPopup`):
/// - `"Intensity"` (`11.0px Regular` at `leftMargin: 12`, double-click resets to `75`).
/// - Track `dx = 67..137` (`#494949` unfilled, `#FAFAFA` filled `0..thumb`, 5 crisp `1×8px`
///   vertical `#FAFAFA` ticks at `0/25/50/75/100`, `8×11` pure `#FFFFFF` capsule thumb `r=3`).
/// - `VESpinBox` flush at `rightMargin: 12` (`54×22` `#1C1C1C` editable integer box + `2px` gap +
///   `16×22` `#3B3B3B` `^/v` stepper pill stepping by `±25`).
#[allow(clippy::too_many_arguments)]
fn paint_popup_degree_spinbox_slider_row(
    ui: &mut egui::Ui,
    id: &str,
    row_rect: Rect,
    label: &str,
    value: u8,
    default_val: u8,
    is_mix: bool,
    enabled: bool,
    cleartype_text: &mut ClearTypeTextCache,
) -> PopupSpinSliderResult {
    let mut out = PopupSpinSliderResult {
        new_value: None,
        record_undo: false,
        editing_active: false,
        consumed_escape: false,
    };
    let bg = Color32::from_rgb(0x30, 0x30, 0x30);
    let cy = row_rect.center().y.round();
    let step = ::timeline::ENHANCE_VOICE_STEP;
    let cur_snapped = ::timeline::snap_enhance_voice_intensity(f32::from(value));
    let def_snapped = ::timeline::snap_enhance_voice_intensity(f32::from(default_val));

    let (
        label_fg,
        fill_col,
        track_col,
        tick_col,
        thumb_col,
        box_bg,
        val_fg,
        step_bg,
        step_hover_bg,
        chev_col,
    ) = if enabled {
        (
            Color32::from_rgb(0xE0, 0xE0, 0xE4),
            Color32::from_rgb(0xFA, 0xFA, 0xFA),
            Color32::from_rgb(0x49, 0x49, 0x49),
            Color32::from_rgb(0xFA, 0xFA, 0xFA),
            Color32::WHITE,
            Color32::from_rgb(0x1C, 0x1C, 0x1C),
            Color32::from_rgb(0xFA, 0xFA, 0xFA),
            Color32::from_rgb(0x3B, 0x3B, 0x3B),
            Color32::from_rgb(0x4A, 0x4A, 0x4E),
            Color32::from_rgb(0xE8, 0xE8, 0xEC),
        )
    } else {
        (
            Color32::from_rgb(0x6D, 0x6D, 0x71),
            Color32::from_rgb(0x58, 0x58, 0x5C),
            Color32::from_rgb(0x3D, 0x3D, 0x40),
            Color32::from_rgba_unmultiplied(0xFA, 0xFA, 0xFA, 56),
            Color32::from_rgb(0x6E, 0x6E, 0x72),
            Color32::from_rgb(0x28, 0x28, 0x2A),
            Color32::from_rgb(0x6D, 0x6D, 0x71),
            Color32::from_rgb(0x35, 0x35, 0x37),
            Color32::from_rgb(0x35, 0x35, 0x37),
            Color32::from_rgb(0x68, 0x68, 0x6C),
        )
    };

    // 1. Label (`leftMargin: 12`, double-click resets to `default_val`).
    let lbl_w = cleartype_text.measure_width(ui, label, 11.0, CtWeight::Regular, label_fg, bg);
    let lbl_rect = Rect::from_min_size(
        Pos2::new(row_rect.min.x + 12.0, cy - 11.0),
        Vec2::new(lbl_w.max(44.0), 22.0),
    );
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(row_rect.min.x + 12.0, cy),
        label,
        11.0,
        CtWeight::Regular,
        label_fg,
        bg,
    );
    if enabled {
        let lbl_resp = ui.interact(lbl_rect, egui::Id::NULL.with((id, "lbl")), Sense::click());
        if lbl_resp.double_clicked() && (cur_snapped != def_snapped || is_mix) {
            out.new_value = Some(i32::from(def_snapped));
            out.record_undo = true;
        }
    }

    // 2. CapCut `VEDegreeSlider` (`dx = 67..137`, 5 vertical `1×8` ticks `[0,25,50,75,100]`, `8×11` capsule thumb).
    let track_min_x = (row_rect.min.x + 67.0).round();
    let track_max_x = (row_rect.min.x + 137.0).round();
    let slider_hit = Rect::from_min_max(
        Pos2::new(track_min_x - 4.0, cy - 10.0),
        Pos2::new(track_max_x + 4.0, cy + 10.0),
    );
    if enabled {
        let s_resp = ui.interact(
            slider_hit,
            egui::Id::NULL.with((id, "slider")),
            Sense::click_and_drag(),
        );
        if s_resp.hovered() || s_resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if s_resp.dragged() {
            out.editing_active = true;
        }
        if s_resp.double_clicked() {
            if cur_snapped != def_snapped || is_mix {
                out.new_value = Some(i32::from(def_snapped));
                out.record_undo = true;
            }
        } else if s_resp.clicked() || s_resp.dragged() {
            if let Some(pos) = s_resp.interact_pointer_pos() {
                let t = ((pos.x - track_min_x) / (track_max_x - track_min_x).max(1.0)).clamp(0.0, 1.0);
                let snapped = ::timeline::snap_enhance_voice_intensity(t * 100.0);
                if snapped != cur_snapped || is_mix {
                    out.new_value = Some(i32::from(snapped));
                    out.record_undo = s_resp.clicked() || s_resp.drag_started();
                }
            }
        }
    } else {
        let s_resp = ui.interact(slider_hit, egui::Id::NULL.with((id, "slider_dis")), Sense::hover());
        if s_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::NotAllowed);
        }
    }

    let display_val = out
        .new_value
        .map(|v| ::timeline::snap_enhance_voice_intensity(v as f32))
        .unwrap_or(cur_snapped);
    let frac = (f32::from(display_val) / 100.0).clamp(0.0, 1.0);
    let thumb_cx = (track_min_x + frac * (track_max_x - track_min_x)).round();

    // Unfilled track (`2px` tall)
    ui.painter().rect_filled(
        Rect::from_min_max(
            Pos2::new(track_min_x, cy - 1.0),
            Pos2::new(track_max_x, cy + 1.0),
        ),
        CornerRadius::same(1),
        track_col,
    );
    // Filled track (`track_min_x..thumb_cx`)
    if !is_mix && thumb_cx > track_min_x + 0.5 {
        ui.painter().rect_filled(
            Rect::from_min_max(
                Pos2::new(track_min_x, cy - 1.0),
                Pos2::new(thumb_cx, cy + 1.0),
            ),
            CornerRadius::same(1),
            fill_col,
        );
    }
    // 5 crisp `1×8px` vertical ticks at `0%, 25%, 50%, 75%, 100%`
    for idx in 0..=4 {
        let tx = (track_min_x + (idx as f32 / 4.0) * (track_max_x - track_min_x)).round();
        ui.painter().rect_filled(
            Rect::from_min_max(Pos2::new(tx, cy - 4.0), Pos2::new(tx + 1.0, cy + 4.0)),
            CornerRadius::ZERO,
            tick_col,
        );
    }
    // `8×11` vertical rounded white capsule thumb (`r=3`)
    if !is_mix {
        ui.painter().rect_filled(
            Rect::from_center_size(Pos2::new(thumb_cx, cy), Vec2::new(8.0, 11.0)),
            CornerRadius::same(3),
            thumb_col,
        );
    }

    // 3. CapCut `VESpinBox` (`54×22` `#1C1C1C` value box + `2px` gap + `16×22` `#3B3B3B` stepper).
    let box_rect = Rect::from_min_size(
        Pos2::new((row_rect.max.x - 12.0 - 72.0).round(), (cy - 11.0).round()),
        Vec2::new(54.0, 22.0),
    );
    let step_rect = Rect::from_min_size(
        Pos2::new((row_rect.max.x - 12.0 - 16.0).round(), (cy - 11.0).round()),
        Vec2::new(16.0, 22.0),
    );

    let edit_active_id = egui::Id::NULL.with((id, "spin_editing"));
    let edit_buf_id = egui::Id::NULL.with((id, "spin_buf"));
    let edit_widget_id = egui::Id::NULL.with((id, "spin_te"));
    let mut is_editing = enabled
        && ui
            .ctx()
            .data(|d| d.get_temp::<bool>(edit_active_id))
            .unwrap_or(false);

    if is_editing {
        out.editing_active = true;
        let mut buf = ui
            .ctx()
            .data(|d| d.get_temp::<String>(edit_buf_id))
            .unwrap_or_else(|| display_val.to_string());
        ui.painter()
            .rect_filled(box_rect, CornerRadius::same(4), box_bg);
        ui.painter().rect_stroke(
            box_rect,
            CornerRadius::same(4),
            Stroke::new(1.0, rgb(EditorPalette::BRAND_CYAN)),
            egui::StrokeKind::Inside,
        );
        let te_rect = box_rect.shrink2(Vec2::new(4.0, 3.0));
        let te_resp = ui.put(
            te_rect,
            egui::TextEdit::singleline(&mut buf)
                .id(edit_widget_id)
                .frame(egui::Frame::NONE)
                .align(egui::Align2::CENTER_CENTER)
                .font(egui::FontId::proportional(11.0))
                .text_color(val_fg)
                .char_limit(3),
        );
        buf.retain(|ch| ch.is_ascii_digit());
        let (enter_pressed, esc_pressed, up_pressed, down_pressed) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::Enter),
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown),
            )
        });
        if esc_pressed {
            is_editing = false;
            out.editing_active = false;
            out.consumed_escape = true;
        } else if up_pressed || down_pressed {
            let base = buf
                .trim()
                .parse::<f32>()
                .ok()
                .map(::timeline::snap_enhance_voice_intensity)
                .unwrap_or(display_val);
            let nv = if up_pressed {
                base.saturating_add(step).min(100)
            } else {
                base.saturating_sub(step)
            };
            buf = nv.to_string();
            if nv != cur_snapped || is_mix {
                out.new_value = Some(i32::from(nv));
                out.record_undo = true;
            }
            ui.ctx().data_mut(|d| d.insert_temp(edit_buf_id, buf));
        } else if enter_pressed || te_resp.lost_focus() {
            if let Ok(parsed) = buf.trim().parse::<f32>() {
                let snapped = ::timeline::snap_enhance_voice_intensity(parsed);
                if snapped != cur_snapped || is_mix {
                    out.new_value = Some(i32::from(snapped));
                    out.record_undo = true;
                }
            }
            is_editing = false;
            out.editing_active = false;
        } else {
            ui.ctx().data_mut(|d| d.insert_temp(edit_buf_id, buf));
        }
        ui.ctx().data_mut(|d| d.insert_temp(edit_active_id, is_editing));
    } else {
        ui.painter()
            .rect_filled(box_rect, CornerRadius::same(4), box_bg);
        let val_str = if is_mix && out.new_value.is_none() {
            "-".to_owned()
        } else {
            display_val.to_string()
        };
        cleartype_text.paint_center_w(
            ui,
            box_rect.center().round(),
            &val_str,
            11.0,
            CtWeight::Regular,
            val_fg,
            box_bg,
        );
        if enabled {
            let b_resp = ui.interact(
                box_rect,
                egui::Id::NULL.with((id, "spin_box")),
                Sense::click(),
            );
            if b_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::Text);
                let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
                if scroll_y.abs() >= 1.0 {
                    let nv = if scroll_y > 0.0 {
                        display_val.saturating_add(step).min(100)
                    } else {
                        display_val.saturating_sub(step)
                    };
                    if nv != cur_snapped || is_mix {
                        out.new_value = Some(i32::from(nv));
                        out.record_undo = true;
                    }
                }
            }
            if b_resp.clicked() {
                ui.ctx().data_mut(|d| {
                    d.insert_temp(edit_active_id, true);
                    d.insert_temp(edit_buf_id, display_val.to_string());
                });
                ui.memory_mut(|m| m.request_focus(edit_widget_id));
                out.editing_active = true;
            }
        }
    }

    // Stepper pill (`16×22`, top half `+25`, bottom half `-25`).
    let up_rect = Rect::from_min_size(step_rect.min, Vec2::new(step_rect.width(), 11.0));
    let dn_rect = Rect::from_min_size(
        Pos2::new(step_rect.min.x, step_rect.min.y + 11.0),
        Vec2::new(step_rect.width(), 11.0),
    );
    let mut step_hovered_up = false;
    let mut step_hovered_dn = false;
    if enabled {
        let up_resp = ui.interact(up_rect, egui::Id::NULL.with((id, "step_up")), Sense::click());
        let dn_resp = ui.interact(dn_rect, egui::Id::NULL.with((id, "step_dn")), Sense::click());
        step_hovered_up = up_resp.hovered();
        step_hovered_dn = dn_resp.hovered();
        if step_hovered_up || step_hovered_dn {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if up_resp.clicked() {
            let nv = display_val.saturating_add(step).min(100);
            if nv != cur_snapped || is_mix {
                out.new_value = Some(i32::from(nv));
                out.record_undo = true;
            }
        } else if dn_resp.clicked() {
            let nv = display_val.saturating_sub(step);
            if nv != cur_snapped || is_mix {
                out.new_value = Some(i32::from(nv));
                out.record_undo = true;
            }
        }
    }

    ui.painter()
        .rect_filled(step_rect, CornerRadius::same(4), step_bg);
    if step_hovered_up {
        ui.painter().rect_filled(
            up_rect,
            CornerRadius {
                nw: 4,
                ne: 4,
                sw: 0,
                se: 0,
            },
            step_hover_bg,
        );
    } else if step_hovered_dn {
        ui.painter().rect_filled(
            dn_rect,
            CornerRadius {
                nw: 0,
                ne: 0,
                sw: 4,
                se: 4,
            },
            step_hover_bg,
        );
    }

    let ax = step_rect.center().x;
    let ay = step_rect.center().y;
    let chev_stroke = Stroke::new(1.4, chev_col);
    ui.painter()
        .line_segment([Pos2::new(ax - 2.6, ay - 2.2), Pos2::new(ax, ay - 4.8)], chev_stroke);
    ui.painter()
        .line_segment([Pos2::new(ax, ay - 4.8), Pos2::new(ax + 2.6, ay - 2.2)], chev_stroke);
    ui.painter()
        .line_segment([Pos2::new(ax - 2.6, ay + 2.2), Pos2::new(ax, ay + 4.8)], chev_stroke);
    ui.painter()
        .line_segment([Pos2::new(ax, ay + 4.8), Pos2::new(ax + 2.6, ay + 2.2)], chev_stroke);

    out
}

/// Paints CapCut `10.1.0.4336` `PanelSettingsGroup.qml` `TaskProgress` (`16×16`,
/// `radius = 6`, `lineWidth = 2`, track `#33FFFFFF`, round-capped clockwise white arc `#FFFFFF`).
fn paint_panel_task_progress_circle(painter: &egui::Painter, rect: Rect, progress: f32) {
    let center = rect.center();
    let radius = (rect.width().min(rect.height()) * 0.5 - 2.0).max(2.0);
    let track_col = Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x33);
    painter.circle_stroke(center, radius, Stroke::new(2.0, track_col));

    let p = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let start = -std::f32::consts::FRAC_PI_2;
    let sweep = std::f32::consts::TAU * p;
    let end = start + sweep;
    let pt_at = |angle: f32| Pos2::new(center.x + radius * angle.cos(), center.y + radius * angle.sin());
    let start_pt = pt_at(start);
    let end_pt = pt_at(end);
    if sweep > 0.005 {
        let steps = ((sweep / std::f32::consts::TAU) * 48.0).ceil().clamp(2.0, 48.0) as usize;
        let pts: Vec<Pos2> = (0..=steps)
            .map(|i| pt_at(start + sweep * (i as f32 / steps as f32)))
            .collect();
        painter.add(egui::Shape::line(pts, Stroke::new(2.0, Color32::WHITE)));
        painter.circle_filled(start_pt, 1.0, Color32::WHITE);
        painter.circle_filled(end_pt, 1.0, Color32::WHITE);
    }
}

/// Exact CapCut `10.1.0.4336` `MainTimelineToolbarPopup.qml` `extractAudioCombPopup` height:
/// `36` header (`commonTitleHeight`) + `40` `extractAudioPopup` + `44` `vocalIsolationPopup`
/// (`+30` when `audioCombEnabled && checked` for the `VEComboBox` `["Remove vocal", "Keep vocal"]`).
pub(super) fn extract_audio_popup_height(state: &EditorWorkspaceState) -> f32 {
    let audio_comb_enabled = selected_video_has_embedded_audio(state);
    let ab_snap = state.selected_clip_audio_basic_snapshot();
    let iso_expanded = audio_comb_enabled && ab_snap.isolate_voice && !ab_snap.isolate_voice_mixed;
    if iso_expanded { 150.0 } else { 120.0 }
}

/// Exact CapCut `10.1.0.4336` `MainTimelineToolbarPopup.qml:1187-1231` `soundQualityPopup` height:
/// `36` header (`commonTitleHeight`) + `40` `reduceNoisePopup` + `40` `enhanceVoicePopup`
/// (`+24 = 64` when `Enhance voice` is checked and expanded with `Intensity` degree slider) +
/// `72` `normalizeLoudnessPopup` -> `188.0` unchecked, `212.0` checked.
pub(super) fn enhance_audio_popup_height(state: &EditorWorkspaceState) -> f32 {
    let ab_snap = state.selected_clip_audio_basic_snapshot();
    let ev_expanded = ab_snap.enhance_voice && !ab_snap.enhance_voice_mixed;
    if ev_expanded { 212.0 } else { 188.0 }
}

/// Interactive CapCut Desktop 10.0 `MainTimelineToolbarPopup.qml` hover/click popup rendered
/// below the active left-toolbar button (`#303030`, `r=4`, double border `#000`/`#3E3E40`).
#[allow(clippy::too_many_arguments)]
pub(super) fn show_left_toolbar_hover_popup(
    ui: &egui::Ui,
    item: TimelineLeftItem,
    anchor: Rect,
    tb_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    now: f64,
) {
    let qt = state
        .selected_timeline_clip()
        .map(|c| c.quick_tools)
        .unwrap_or_default();
    let (popup_w, popup_h): (f32, f32) = match item {
        // Exact CapCut `10.1.0.4336` `MainTimelineToolbarPopup.qml` `moreActionPopup`
        // (`totalWidth: 240`, `totalHeight: 4 * 36 + 12 = 156`, `topMargin: 6`, `bottomMargin: 6`,
        // `leftMargin: 4`, `rightMargin: 4`).
        TimelineLeftItem::MoreActions => (240.0, 156.0),
        // Exact CapCut `10.1.0.4336` `MainTimelineToolbarPopup.qml:408-468` `autoRemovalPopup`
        // (`totalWidth: 240`, `totalHeight: 72`, `useCheck: false`, `TaskProgress` circle in top-right).
        TimelineLeftItem::RemoveBackground => (240.0, 72.0),
        // Exact CapCut `10.1.0.4336` `MainTimelineToolbarPopup.qml:546-592` `autoAdjustPopup`
        // (`totalWidth: 240`, `totalHeight: 74`, `ToolSpliter` at `topMargin: 34`, `useCheck: false`).
        TimelineLeftItem::AutoAdjust => (240.0, 74.0),
        // Exact CapCut `10.1.0.4336` `MainTimelineToolbarPopup.qml:600-608,663-668,1152-1182`
        // (`imageQualityPopup`): `totalWidth = 240`, `totalHeight = stab_h + enh_h + 34`
        // (`42`/`72` for `Stabilize`, `46`/`78` for `Enhance quality` -> `122`/`152`/`154`/`184`).
        TimelineLeftItem::EnhanceVisuals => {
            let stab_on = state
                .stabilize_inspector_summary()
                .map_or(qt.stabilize, |s| {
                    s.enabled_state == ::timeline::UniformScaleCheckState::Checked
                });
            let enh_on = state
                .enhance_quality_inspector_summary()
                .map_or(qt.enhance_quality, |(st, _, _)| {
                    st == ::timeline::UniformScaleCheckState::Checked
                });
            let stab_h = if stab_on { 72.0 } else { 42.0 };
            let enh_h = if enh_on { 78.0 } else { 46.0 };
            (240.0, stab_h + enh_h + 34.0)
        }
        // Exact CapCut `10.1.0.4336` `MainTimelineToolbarPopup.qml:974-1135,1254-1294`
        // (`extractAudioCombPopup`): `totalWidth = 240`, `totalHeight = 36 + 40 + (44 | 74)` -> `120` / `150`.
        TimelineLeftItem::ExtractAudio => (240.0, extract_audio_popup_height(state)),
        // Exact CapCut `10.1.0.4336` `MainTimelineToolbarPopup.qml:715-973,1186-1231`
        // (`soundQualityPopup`): `totalWidth = 240`, `totalHeight = 36 + 40 + (40 | 64) + 72` -> `188` / `212`.
        TimelineLeftItem::EnhanceAudio => (240.0, enhance_audio_popup_height(state)),
        // Exact CapCut `10.1.0.4336` `MainTimelineToolbarPopup.qml` Audio standalone popups:
        // - `Transcript`: `defaultPopup` (`desc == ""`, `"Transcript"` + Pro diamond)
        // - `AutoMarkBeats`: `aiBeatPopup` (`4 * 36 + 52 = 196`, `None / Beats 1 / Beats 2 / Melody`)
        // - `NormalizeLoudness`: `normalizeLoudnessPopup` (`240×72`, `useGroupCheck: false`)
        // - `EnhanceVoice`: `enhanceVoicePopup` (`240×78`, `Intensity` 5-stop degree slider)
        // - `ReduceNoise`: `reduceNoisePopup` (`118×40`, compact 1-line `"Reduce noise"` + Pro diamond)
        // - `VocalIsolation`: `vocalIsolationPopup` (`240×84`, `"Isolate voice [Free]"` + `VEComboBox`)
        TimelineLeftItem::Transcript => (104.0, 36.0),
        TimelineLeftItem::AutoMarkBeats => (240.0, 196.0),
        TimelineLeftItem::NormalizeLoudness => (240.0, 72.0),
        TimelineLeftItem::EnhanceVoice => (240.0, 78.0),
        TimelineLeftItem::ReduceNoise => (118.0, 40.0),
        TimelineLeftItem::VocalIsolation => (240.0, 84.0),
        // Exact CapCut `10.1.0.4336` `MainTimelineToolbarPopup.qml:595-652` (`enhanceImagePopup`,
        // `useGroupCheck: false` -> `baseHeight: 46 + 32 = 78`, `ToolSpliter` at `topMargin: 34`).
        TimelineLeftItem::EnhanceQuality => (240.0, 78.0),
        // Exact CapCut `10.1.0.4336` `VECreator.dll @ 0x1828fb961..0x1828fba74` + `defaultPopup`:
        // `10px` margins + `185px` wrapped description -> `205×68`.
        TimelineLeftItem::AiSmartEdit => (205.0, 68.0),
        TimelineLeftItem::AiExtend => (240.0, 74.0),
        // Exact CapCut `10.1.0.4336` `VECreator.dll` `0x182a30e0d` (`desc == ""`) +
        // `MainTimeLineToolBarPopup.qml` `defaultPopup`: compact 1-line `Split scenes [Free]`.
        TimelineLeftItem::SplitScenes => (116.0, 36.0),
        _ => return,
    };

    let win = ui.ctx().content_rect();
    let px = anchor
        .min
        .x
        .clamp(win.min.x + 8.0, (win.max.x - popup_w - 8.0).max(win.min.x + 8.0))
        .round();
    let below_y = (tb_rect.max.y + 2.0).round();
    let py = if below_y + popup_h <= win.max.y - 6.0 {
        below_y
    } else {
        (tb_rect.min.y - popup_h - 2.0).max(win.min.y + 6.0).round()
    };
    let popup_pos = Pos2::new(px, py);
    let popup_size = Vec2::new(popup_w, popup_h);
    let popup_rect = Rect::from_min_size(popup_pos, popup_size);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let bg = Color32::from_rgb(0x30, 0x30, 0x30);
    let row_hover = Color32::from_rgb(0x42, 0x42, 0x45);
    let fg_primary = rgb(EditorPalette::TEXT_PRIMARY);
    let fg_muted = Color32::from_rgb(0x9A, 0x9A, 0xA0);
    let mut close_now = false;
    let mut keep_open_for_edit = false;
    let mut consumed_escape = false;
    let mut pointer_over_child_popup = false;

    egui::Area::new(egui::Id::NULL.with("ed_tl_left_hover_popup"))
        .order(egui::Order::Foreground)
        .fixed_pos(popup_pos)
        .constrain(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(popup_size, Sense::hover());
            paint_toolbar_popup_surface(ui.painter(), rect);

            match item {
                TimelineLeftItem::MoreActions => {
                    // Exact CapCut `10.1.0.4336` `MainTimelineToolbarPopup.qml:303-402` (`moreActionPopup`)
                    // + `VECreator.dll` `0x181676e65..0x1816770a0` & `0x18290cbd0..0x18290cfeb`:
                    // - 4 rows (`Freeze`, `Reverse`, `Mirror`, `Rotate`), `height: 36`, `r: 4`,
                    //   `topMargin: 6`, `leftMargin/rightMargin: 4`, highlight `#3B3B3B` (`Fill_Background_Level5`).
                    // - `24×24` icon at `leftMargin: 4`, `11.0px Regular` label at `image.right + 4`.
                    // - Disabled rows render at `opacity: 0.2` (e.g. `Freeze` when playhead outside clip
                    //   or on a frozen segment; `Reverse` on frozen segment or while reversing).
                    // - Clicking `Freeze` or `Reverse` closes popup (`delayClose(false)`); clicking
                    //   `Mirror` or `Rotate` keeps popup open (`MainTimelineToolbarPopup.qml:393-397`).
                    let can_freeze = state.can_freeze_selected_timeline_clip();
                    let can_reverse = state.can_reverse_selected_timeline_clip()
                        && ui_state.reverse_clip_job.is_none();
                    let can_transform = state.can_mirror_or_rotate_selected_timeline_clip();
                    let rows: [(&str, &egui::TextureHandle, &str, &str, bool); 4] = [
                        ("more_freeze", &editor_icons.tl_freeze, "Freeze", "tl_freeze", can_freeze),
                        ("more_reverse", &editor_icons.tl_reverse, "Reverse", "tl_reverse", can_reverse),
                        ("more_mirror", &editor_icons.tl_mirror, "Mirror", "tl_mirror", can_transform),
                        ("more_rotate", &editor_icons.tl_rotate, "Rotate", "tl_rotate", can_transform),
                    ];
                    let more_hover_bg = Color32::from_rgb(0x3B, 0x3B, 0x3B);
                    let disabled_fg = Color32::from_rgb(0x56, 0x56, 0x58);
                    let disabled_icon_tint = Color32::from_rgba_unmultiplied(255, 255, 255, 51);

                    // Keyboard navigation (`ArrowUp` / `ArrowDown` / `Enter` / `Space` / `Escape`)
                    let mut kb_activate: Option<usize> = None;
                    if ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
                        ui_state.more_actions_highlight_idx =
                            (ui_state.more_actions_highlight_idx + 1) % rows.len();
                    } else if ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
                        ui_state.more_actions_highlight_idx =
                            (ui_state.more_actions_highlight_idx + rows.len() - 1) % rows.len();
                    } else if ui.input(|i| {
                        i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space)
                    }) {
                        let hi = ui_state.more_actions_highlight_idx.min(rows.len() - 1);
                        if rows[hi].4 {
                            kb_activate = Some(hi);
                        }
                    }

                    let mut triggered_idx: Option<usize> = kb_activate;
                    for (idx, (rid, icon, label, shortcut_id, enabled)) in
                        rows.into_iter().enumerate()
                    {
                        let rrect = Rect::from_min_size(
                            Pos2::new(rect.min.x + 4.0, rect.min.y + 6.0 + (idx as f32) * 36.0),
                            Vec2::new(rect.width() - 8.0, 36.0),
                        );
                        let resp = ui.interact(
                            rrect,
                            egui::Id::NULL.with(rid),
                            if enabled { Sense::click() } else { Sense::hover() },
                        );
                        if resp.hovered() {
                            if enabled {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                ui_state.more_actions_highlight_idx = idx;
                            } else {
                                ui.ctx().set_cursor_icon(CursorIcon::NotAllowed);
                            }
                        }
                        let is_current = ui_state.more_actions_highlight_idx == idx;
                        let rbg = if is_current {
                            ui.painter()
                                .rect_filled(rrect, CornerRadius::same(4), more_hover_bg);
                            more_hover_bg
                        } else {
                            bg
                        };
                        let icon_rect = Rect::from_min_size(
                            Pos2::new(rrect.min.x + 4.0, rrect.min.y + 6.0),
                            Vec2::splat(24.0),
                        );
                        let icon_tint = if enabled {
                            Color32::WHITE
                        } else {
                            disabled_icon_tint
                        };
                        let text_fg = if enabled { fg_primary } else { disabled_fg };
                        ui.painter().image(icon.id(), icon_rect, uv, icon_tint);
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(icon_rect.max.x + 4.0, rrect.center().y.round()),
                            label,
                            11.0,
                            CtWeight::Regular,
                            text_fg,
                            rbg,
                        );
                        let sc_txt = crate::shortcuts_dialog::format_keys_text(
                            ui_state.shortcuts_state.binding_for(shortcut_id),
                        );
                        if !sc_txt.is_empty() {
                            let sc_w = cleartype_text.measure_width(
                                ui,
                                &sc_txt,
                                11.0,
                                CtWeight::Regular,
                                text_fg,
                                rbg,
                            );
                            cleartype_text.paint_left_center_w(
                                ui,
                                Pos2::new((rrect.max.x - 8.0 - sc_w).round(), rrect.center().y.round()),
                                &sc_txt,
                                11.0,
                                CtWeight::Regular,
                                text_fg,
                                rbg,
                            );
                        }
                        if enabled && resp.clicked() {
                            triggered_idx = Some(idx);
                        }
                    }

                    if let Some(idx) = triggered_idx {
                        match idx {
                            0 => {
                                let _ = super::reverse_worker::trigger_freeze_action(
                                    state,
                                    ui_state,
                                    now,
                                );
                                close_now = true;
                            }
                            1 => {
                                let _ = super::reverse_worker::trigger_reverse_action(
                                    state,
                                    ui_state,
                                    ui.ctx().clone(),
                                    now,
                                );
                                close_now = true;
                            }
                            2 => {
                                let _ = state.mirror_selected_timeline_clip();
                            }
                            3 => {
                                let _ = state.rotate_selected_timeline_clip_90();
                            }
                            _ => {}
                        }
                    }
                }
                TimelineLeftItem::RemoveBackground => {
                    // Exact CapCut `10.1.0.4336` `MainTimelineToolbarPopup.qml:408-468` (`autoRemovalPopup`)
                    // + `PanelSettingsGroup.qml`: `240×72`, `topMargin: 8`, `leftMargin/rightMargin: 12`,
                    // `titleBar.height: 22`, `useCheck: false`, `TaskProgress` (`16×16`) while
                    // `KPending`/`KRunning`, and `standaloneUnderSummary` (`pc_auto_removal_info`).
                    let title_cy = (rect.min.y + 19.0).round();
                    let desc_fg = Color32::from_rgb(0xA4, 0xA4, 0xAA);
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(rect.min.x + 12.0, title_cy),
                        "Remove background",
                        11.5,
                        CtWeight::SemiBold,
                        fg_primary,
                        bg,
                    );
                    let title_w = cleartype_text.measure_width(
                        ui,
                        "Remove background",
                        11.5,
                        CtWeight::SemiBold,
                        fg_primary,
                        bg,
                    );
                    ui.painter().image(
                        editor_icons.proj_vip_diamond.id(),
                        Rect::from_min_size(
                            Pos2::new(
                                (rect.min.x + 16.0 + title_w).round(),
                                (title_cy - 7.0).round(),
                            ),
                            Vec2::splat(14.0),
                        ),
                        uv,
                        Color32::WHITE,
                    );
                    if let Some((phase, exact_pct)) = state.selected_timeline_clip().and_then(|c| {
                        let phase = ui_state.auto_removal_progress.get(&c.id).copied()?;
                        let pct = ui_state
                            .auto_removal_progress_exact
                            .get(&c.id)
                            .copied()
                            .unwrap_or_else(|| phase.progress_pct());
                        Some((phase, pct))
                    }) {
                        let prog_rect = Rect::from_min_size(
                            Pos2::new(
                                (rect.max.x - 12.0 - 16.0).round(),
                                (title_cy - 8.0).round(),
                            ),
                            Vec2::splat(16.0),
                        );
                        paint_panel_task_progress_circle(
                            ui.painter(),
                            prog_rect,
                            (exact_pct / 100.0).clamp(0.0, 1.0),
                        );
                        let prog_resp = ui.interact(
                            prog_rect,
                            egui::Id::NULL.with("pop_ar_task_progress"),
                            Sense::hover(),
                        );
                        if prog_resp.hovered() {
                            let tip = ::timeline::format_auto_removal_summary(Some(phase));
                            if !tip.is_empty() {
                                paint_instant_lv_tooltip(
                                    ui,
                                    Pos2::new(prog_rect.center().x, prog_rect.max.y),
                                    win,
                                    &tip,
                                    cleartype_text,
                                );
                            }
                        }
                    }
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(rect.min.x + 12.0, (rect.min.y + 41.0).round()),
                        "Automatically detect human subjects and",
                        11.0,
                        CtWeight::Regular,
                        desc_fg,
                        bg,
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(rect.min.x + 12.0, (rect.min.y + 54.0).round()),
                        "remove the background.",
                        11.0,
                        CtWeight::Regular,
                        desc_fg,
                        bg,
                    );
                }
                TimelineLeftItem::AutoAdjust => {
                    // Exact CapCut `10.1.0.4336` `MainTimelineToolbarPopup.qml:546-592` (`autoAdjustPopup`)
                    // + `PanelSettingsGroup.qml` + `VESpinBoxSlider.qml`:
                    // - `240×74` in both idle and active states (`useCheck: false`, no checkbox).
                    // - Header at `topMargin: 8`, `titleBar.height: 22` (`cy = rect.min.y + 19.0`).
                    // - Full-width `ToolSpliter` (`leftMargin/rightMargin: 4`, `topMargin: 34`, `#404040`).
                    // - `Intensity` `VESpinBoxSlider` row (`0..=100`, default `80`), dimmed when off.
                    let title_cy = (rect.min.y + 19.0).round();
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(rect.min.x + 12.0, title_cy),
                        "Auto adjust",
                        11.5,
                        CtWeight::SemiBold,
                        fg_primary,
                        bg,
                    );
                    let title_w = cleartype_text.measure_width(
                        ui,
                        "Auto adjust",
                        11.5,
                        CtWeight::SemiBold,
                        fg_primary,
                        bg,
                    );
                    ui.painter().image(
                        editor_icons.proj_vip_diamond.id(),
                        Rect::from_min_size(
                            Pos2::new(
                                (rect.min.x + 16.0 + title_w).round(),
                                (title_cy - 7.0).round(),
                            ),
                            Vec2::splat(14.0),
                        ),
                        uv,
                        Color32::WHITE,
                    );
                    // Exact `ToolSpliter` (`topMargin: 34`, `leftMargin/rightMargin: 4`, `Line_Level2` `#404040`)
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            Pos2::new(rect.min.x + 4.0, (rect.min.y + 34.0).round()),
                            Vec2::new(rect.width() - 8.0, 1.0),
                        ),
                        CornerRadius::ZERO,
                        Color32::from_rgb(0x40, 0x40, 0x40),
                    );
                    let row_rect = Rect::from_min_size(
                        Pos2::new(rect.min.x, (rect.min.y + 40.0).round()),
                        Vec2::new(rect.width(), 22.0),
                    );
                    let res = paint_popup_vespinbox_slider_row(
                        ui,
                        "pop_aa_int",
                        row_rect,
                        "Intensity",
                        i32::from(qt.auto_adjust_intensity),
                        0,
                        100,
                        i32::from(::timeline::AUTO_ADJUST_DEFAULT_INTENSITY),
                        qt.auto_adjust,
                        cleartype_text,
                    );
                    keep_open_for_edit |= res.editing_active;
                    consumed_escape |= res.consumed_escape;
                    if let Some(v) = res.new_value {
                        let _ = state.mutate_selected_clip_quick_tools(res.record_undo, |q| {
                            q.auto_adjust_intensity = v.clamp(0, 100) as u8;
                        });
                    }
                }
                TimelineLeftItem::EnhanceVisuals => {
                    // Exact CapCut `10.1.0.4336` `MainTimelineToolbarPopup.qml` `imageQualityPopup`
                    // (`videoStabilizePopup` + `enhanceImagePopup` with `useGroupCheck: true`):
                    // - Header `"Enhance visuals"`: `height = 40`, `leftPadding = 12`, SemiBold `11.5px`.
                    // - `ToolSpliter` (`height = 1`, `leftMargin/rightMargin = 4`, `#404040`) above
                    //   each group (`y = 40` and `y = 40 + stab_h`).
                    // - `Stabilize` group (`42px` / `72px`): `12×12` `GroupCheckbox` (`#595959` /
                    //   `#00C1CD`), SemiBold `"Stabilize"` + Pro diamond + right `16×16` `TaskProgress`;
                    //   when checked, `Level` + `128×22` `#3B3B3B` `VEComboBox` (`Recommended`,
                    //   `Minimum cut`, `Most stable`) at `y + 36`.
                    // - `Enhance quality` group (`46px` / `78px`): `12×12` `GroupCheckbox`, SemiBold
                    //   `"Enhance quality"` + Pro diamond + right `16×16` `TaskProgress`; when checked,
                    //   `Level` + `10×10` `?` tooltip icon + `128×22` `#3B3B3B` `VEComboBox`
                    //   (`HD`, `UHD`, `AI HD`) at `y + 36`.
                    let spliter_col = Color32::from_rgb(0x40, 0x40, 0x40);
                    let label_secondary = Color32::from_rgb(0xE0, 0xE0, 0xE4);
                    let sel_clip_is_photo = state
                        .selected_timeline_clip()
                        .and_then(|c| state.effective_clip_kind(c))
                        == Some(MediaAssetKind::Photo);
                    let stab_summary = state.stabilize_inspector_summary();
                    let stab_state = stab_summary.map_or(
                        if qt.stabilize {
                            ::timeline::UniformScaleCheckState::Checked
                        } else {
                            ::timeline::UniformScaleCheckState::Unchecked
                        },
                        |s| s.enabled_state,
                    );
                    let stab_checked =
                        stab_state == ::timeline::UniformScaleCheckState::Checked;
                    let stab_level = stab_summary.map_or(qt.stabilize_level, |s| s.level);
                    let stab_level_mix = stab_summary.is_some_and(|s| s.level_is_mix);

                    let enh_summary = state.enhance_quality_inspector_summary();
                    let (enh_state, enh_level, enh_level_mix) = enh_summary.unwrap_or((
                        if qt.enhance_quality {
                            ::timeline::UniformScaleCheckState::Checked
                        } else {
                            ::timeline::UniformScaleCheckState::Unchecked
                        },
                        qt.enhance_quality_level,
                        false,
                    ));
                    let enh_checked =
                        enh_state == ::timeline::UniformScaleCheckState::Checked;

                    let sel_ids_for_prog = state.selected_timeline_clip_ids_effective();
                    let stab_progress_info = sel_ids_for_prog.iter().find_map(|cid| {
                        ui_state
                            .stabilize_progress_pct
                            .get(cid)
                            .copied()
                            .map(|pct| (pct, ui_state.stabilize_queued_clips.contains(cid)))
                    });
                    let enh_progress_phase = sel_ids_for_prog
                        .iter()
                        .find_map(|cid| ui_state.enhance_quality_progress.get(cid).copied());
                    if stab_progress_info.is_some() || enh_progress_phase.is_some() {
                        ui.ctx()
                            .request_repaint_after(std::time::Duration::from_millis(50));
                    }

                    // Header `"Enhance visuals"` (`height = 40`)
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(rect.min.x + 12.0, (rect.min.y + 20.0).round()),
                        "Enhance visuals",
                        11.5,
                        CtWeight::SemiBold,
                        fg_primary,
                        bg,
                    );

                    // --- Section 1: Stabilize (`y_sec1 = rect.min.y + 40`, `h = 42` or `72`) ---
                    let y_sec1 = (rect.min.y + 40.0).round();
                    let stab_h = if stab_checked { 72.0 } else { 42.0 };
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            Pos2::new(rect.min.x + 4.0, y_sec1),
                            Vec2::new(rect.width() - 8.0, 1.0),
                        ),
                        CornerRadius::ZERO,
                        spliter_col,
                    );

                    let stab_title_cy = (y_sec1 + 19.0).round();
                    let stab_cb = Rect::from_min_size(
                        Pos2::new(rect.min.x + 12.0, (stab_title_cy - 6.0).round()),
                        Vec2::splat(12.0),
                    );
                    let stab_enabled = !sel_clip_is_photo;
                    let stab_hit = Rect::from_min_size(
                        Pos2::new(rect.min.x + 8.0, (y_sec1 + 6.0).round()),
                        Vec2::new(rect.width() - 40.0, 26.0),
                    );
                    let stab_resp = ui.interact(
                        stab_hit,
                        egui::Id::NULL.with("pop_ev_stab"),
                        if stab_enabled { Sense::click() } else { Sense::hover() },
                    );
                    if stab_resp.hovered() {
                        ui.ctx().set_cursor_icon(if stab_enabled {
                            CursorIcon::PointingHand
                        } else {
                            CursorIcon::NotAllowed
                        });
                        if !stab_enabled {
                            paint_instant_lv_tooltip(
                                ui,
                                Pos2::new(stab_cb.center().x, stab_cb.max.y),
                                win,
                                "Not currently supported",
                                cleartype_text,
                            );
                        }
                    }
                    paint_popup_group_checkbox(
                        ui.painter(),
                        stab_cb,
                        stab_state,
                        stab_resp.hovered(),
                        !stab_enabled,
                        editor_icons,
                    );
                    let stab_fg = if stab_enabled {
                        fg_primary
                    } else {
                        Color32::from_rgb(0x6E, 0x6E, 0x72)
                    };
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(stab_cb.max.x + 8.0, stab_title_cy),
                        "Stabilize",
                        11.5,
                        CtWeight::SemiBold,
                        stab_fg,
                        bg,
                    );
                    let stab_lw = cleartype_text.measure_width(
                        ui,
                        "Stabilize",
                        11.5,
                        CtWeight::SemiBold,
                        stab_fg,
                        bg,
                    );
                    let vip_tint_stab = if stab_enabled {
                        Color32::WHITE
                    } else {
                        Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 76)
                    };
                    ui.painter().image(
                        editor_icons.proj_vip_diamond.id(),
                        Rect::from_min_size(
                            Pos2::new(
                                (stab_cb.max.x + 12.0 + stab_lw).round(),
                                (stab_title_cy - 7.0).round(),
                            ),
                            Vec2::splat(14.0),
                        ),
                        uv,
                        vip_tint_stab,
                    );
                    if let Some((pct, is_queued)) = stab_progress_info {
                        let prog_rect = Rect::from_min_size(
                            Pos2::new(
                                (rect.max.x - 12.0 - 16.0).round(),
                                (stab_title_cy - 8.0).round(),
                            ),
                            Vec2::splat(16.0),
                        );
                        paint_panel_task_progress_circle(
                            ui.painter(),
                            prog_rect,
                            if is_queued {
                                0.0
                            } else {
                                (pct / 100.0).clamp(0.0, 1.0)
                            },
                        );
                        let prog_resp = ui.interact(
                            prog_rect,
                            egui::Id::NULL.with("pop_ev_stab_progress"),
                            Sense::hover(),
                        );
                        if prog_resp.hovered() {
                            let tip = if is_queued {
                                "Waiting...".to_owned()
                            } else {
                                ::timeline::format_stabilize_processing_summary(pct)
                            };
                            paint_instant_lv_tooltip(
                                ui,
                                Pos2::new(prog_rect.center().x, prog_rect.max.y),
                                win,
                                &tip,
                                cleartype_text,
                            );
                        }
                    }
                    if stab_enabled && stab_resp.clicked() {
                        let next_on = !stab_checked;
                        if state.set_stabilize_enabled(next_on) {
                            if next_on {
                                state.stabilize_expanded = true;
                            }
                            handle_video_basic_action(
                                crate::video_transform_ui::VideoBasicAction::ToggleStabilize(next_on),
                                state,
                                ui_state,
                                ui.ctx(),
                                now,
                            );
                        }
                    }
                    if stab_checked {
                        let lvl_y = (y_sec1 + 36.0).round();
                        let lvl_cy = (lvl_y + 11.0).round();
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(rect.min.x + 12.0, lvl_cy),
                            "Level",
                            11.0,
                            CtWeight::Regular,
                            label_secondary,
                            bg,
                        );
                        let combo_rect = Rect::from_min_size(
                            Pos2::new(rect.min.x + 100.0, lvl_y),
                            Vec2::new(128.0, 22.0),
                        );
                        let cres = paint_popup_ve_combo(
                            ui,
                            "pop_ev_stab_lvl",
                            &["pop_ev_enh_lvl"],
                            combo_rect,
                            stab_enabled,
                            stab_level,
                            stab_level_mix,
                            &capcut_core::editor::VideoStabilizeLevel::ALL,
                            capcut_core::editor::VideoStabilizeLevel::label,
                            cleartype_text,
                        );
                        keep_open_for_edit |= cres.is_open;
                        consumed_escape |= cres.consumed_escape;
                        pointer_over_child_popup |= cres.pointer_over_dropdown;
                        if let Some(new_lvl) = cres.picked
                            && state.set_stabilize_level(new_lvl)
                        {
                            handle_video_basic_action(
                                crate::video_transform_ui::VideoBasicAction::StabilizeLevelSwitched,
                                state,
                                ui_state,
                                ui.ctx(),
                                now,
                            );
                        }
                    }

                    // --- Section 2: Enhance quality (`y_sec2 = y_sec1 + stab_h`, `h = 46` or `78`) ---
                    let y_sec2 = (y_sec1 + stab_h).round();
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            Pos2::new(rect.min.x + 4.0, y_sec2),
                            Vec2::new(rect.width() - 8.0, 1.0),
                        ),
                        CornerRadius::ZERO,
                        spliter_col,
                    );

                    let enh_title_cy = (y_sec2 + 19.0).round();
                    let enh_cb = Rect::from_min_size(
                        Pos2::new(rect.min.x + 12.0, (enh_title_cy - 6.0).round()),
                        Vec2::splat(12.0),
                    );
                    let enh_hit = Rect::from_min_size(
                        Pos2::new(rect.min.x + 8.0, (y_sec2 + 6.0).round()),
                        Vec2::new(rect.width() - 40.0, 26.0),
                    );
                    let enh_resp =
                        ui.interact(enh_hit, egui::Id::NULL.with("pop_ev_qual"), Sense::click());
                    if enh_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    paint_popup_group_checkbox(
                        ui.painter(),
                        enh_cb,
                        enh_state,
                        enh_resp.hovered(),
                        false,
                        editor_icons,
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(enh_cb.max.x + 8.0, enh_title_cy),
                        "Enhance quality",
                        11.5,
                        CtWeight::SemiBold,
                        fg_primary,
                        bg,
                    );
                    let enh_lw = cleartype_text.measure_width(
                        ui,
                        "Enhance quality",
                        11.5,
                        CtWeight::SemiBold,
                        fg_primary,
                        bg,
                    );
                    ui.painter().image(
                        editor_icons.proj_vip_diamond.id(),
                        Rect::from_min_size(
                            Pos2::new(
                                (enh_cb.max.x + 12.0 + enh_lw).round(),
                                (enh_title_cy - 7.0).round(),
                            ),
                            Vec2::splat(14.0),
                        ),
                        uv,
                        Color32::WHITE,
                    );
                    if let Some(phase) = enh_progress_phase {
                        let prog_rect = Rect::from_min_size(
                            Pos2::new(
                                (rect.max.x - 12.0 - 16.0).round(),
                                (enh_title_cy - 8.0).round(),
                            ),
                            Vec2::splat(16.0),
                        );
                        paint_panel_task_progress_circle(
                            ui.painter(),
                            prog_rect,
                            (phase.progress_pct() / 100.0).clamp(0.0, 1.0),
                        );
                        let prog_resp = ui.interact(
                            prog_rect,
                            egui::Id::NULL.with("pop_ev_qual_progress"),
                            Sense::hover(),
                        );
                        if prog_resp.hovered() {
                            let tip = ::timeline::format_enhance_quality_inspector_summary(phase);
                            paint_instant_lv_tooltip(
                                ui,
                                Pos2::new(prog_rect.center().x, prog_rect.max.y),
                                win,
                                &tip,
                                cleartype_text,
                            );
                        }
                    }
                    if enh_resp.clicked() {
                        let next_on = !enh_checked;
                        if state.set_enhance_quality_enabled(next_on) {
                            if next_on {
                                state.enhance_quality_expanded = true;
                            }
                            handle_video_basic_action(
                                crate::video_transform_ui::VideoBasicAction::ToggleEnhanceQuality(
                                    next_on,
                                ),
                                state,
                                ui_state,
                                ui.ctx(),
                                now,
                            );
                        }
                    }
                    if enh_checked {
                        let lvl_y = (y_sec2 + 36.0).round();
                        let lvl_cy = (lvl_y + 11.0).round();
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(rect.min.x + 12.0, lvl_cy),
                            "Level",
                            11.0,
                            CtWeight::Regular,
                            label_secondary,
                            bg,
                        );
                        let lvl_w = cleartype_text.measure_width(
                            ui,
                            "Level",
                            11.0,
                            CtWeight::Regular,
                            label_secondary,
                            bg,
                        );
                        let help_center = Pos2::new(
                            (rect.min.x + 12.0 + lvl_w + 9.0).round(),
                            lvl_cy,
                        );
                        let help_rect = Rect::from_center_size(help_center, Vec2::splat(12.0));
                        let help_resp = ui.interact(
                            help_rect,
                            egui::Id::NULL.with("pop_ev_qual_lvl_help"),
                            Sense::hover(),
                        );
                        let help_col = if help_resp.hovered() {
                            Color32::from_rgb(0xB8, 0xB8, 0xBE)
                        } else {
                            Color32::from_rgb(0x70, 0x70, 0x76)
                        };
                        ui.painter()
                            .circle_stroke(help_center, 5.0, Stroke::new(1.0, help_col));
                        cleartype_text.paint_center_w(
                            ui,
                            Pos2::new(help_center.x, help_center.y),
                            "?",
                            8.5,
                            CtWeight::SemiBold,
                            help_col,
                            bg,
                        );
                        if help_resp.hovered() {
                            paint_instant_lv_tooltip(
                                ui,
                                Pos2::new(help_center.x, help_rect.max.y),
                                win,
                                crate::video_blend_ui::ENHANCE_QUALITY_LEVEL_TOOLTIP,
                                cleartype_text,
                            );
                        }
                        let combo_rect = Rect::from_min_size(
                            Pos2::new(rect.min.x + 100.0, lvl_y),
                            Vec2::new(128.0, 22.0),
                        );
                        let cres = paint_popup_ve_combo(
                            ui,
                            "pop_ev_enh_lvl",
                            &["pop_ev_stab_lvl"],
                            combo_rect,
                            true,
                            enh_level,
                            enh_level_mix,
                            &capcut_core::editor::VideoEnhanceQualityLevel::ALL,
                            capcut_core::editor::VideoEnhanceQualityLevel::label,
                            cleartype_text,
                        );
                        keep_open_for_edit |= cres.is_open;
                        consumed_escape |= cres.consumed_escape;
                        pointer_over_child_popup |= cres.pointer_over_dropdown;
                        if let Some(new_lvl) = cres.picked
                            && state.set_enhance_quality_level(new_lvl)
                        {
                            handle_video_basic_action(
                                crate::video_transform_ui::VideoBasicAction::EnhanceQualityLevelSwitched,
                                state,
                                ui_state,
                                ui.ctx(),
                                now,
                            );
                        }
                    }
                }
                TimelineLeftItem::ExtractAudio => {
                    // Exact CapCut `10.1.0.4336` `MainTimelineToolbarPopup.qml`
                    // `extractAudioCombPopup` (`L1254-1294`) + `extractAudioPopup` (`L974-1014`) +
                    // `vocalIsolationPopup` (`L1016-1135`):
                    // Header `"Extract audio"` (`36px`) + Divider (`#404040`, `4px` margins) +
                    // Row 1 `Extract audio [Pro]` (`40px`) + Divider (`#404040`, `4px` margins) +
                    // Row 2 `Isolate voice [Free]` (`44px`, or `74px` with full-width `VEComboBox`
                    // `["Remove vocal", "Keep vocal"]`; dimmed `opacity: 0.3` & disabled once
                    // embedded audio is extracted).
                    let spliter_col = Color32::from_rgb(0x40, 0x40, 0x40);
                    let disabled_fg = Color32::from_rgb(0x68, 0x68, 0x6A);
                    let sel_clip = state.selected_timeline_clip();
                    let split_enabled = sel_clip.is_some_and(|c| {
                        !state.is_track_locked(c.track_index)
                            && state.effective_clip_kind(c) == Some(MediaAssetKind::Video)
                    });
                    let split_checked = sel_clip.is_some_and(|c| c.quick_tools.audio_extracted);
                    let audio_comb_enabled =
                        split_enabled && selected_video_has_embedded_audio(state);
                    let ab_snap = state.selected_clip_audio_basic_snapshot();
                    let iso_state = if !audio_comb_enabled {
                        ::timeline::UniformScaleCheckState::Unchecked
                    } else if ab_snap.isolate_voice_mixed {
                        ::timeline::UniformScaleCheckState::PartiallyChecked
                    } else if ab_snap.isolate_voice {
                        ::timeline::UniformScaleCheckState::Checked
                    } else {
                        ::timeline::UniformScaleCheckState::Unchecked
                    };
                    let iso_checked =
                        audio_comb_enabled && ab_snap.isolate_voice && !ab_snap.isolate_voice_mixed;
                    let sel_ids_for_prog = state.selected_timeline_clip_ids_effective();
                    let iso_progress_pct = if audio_comb_enabled {
                        sel_ids_for_prog
                            .iter()
                            .find_map(|cid| ui_state.isolate_voice_progress.get(cid).copied())
                    } else {
                        None
                    };
                    if iso_progress_pct.is_some() {
                        ui.ctx()
                            .request_repaint_after(std::time::Duration::from_millis(50));
                    }

                    // Header `"Extract audio"` (`commonTitleHeight: 36`, `leftPadding: 12`)
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(rect.min.x + 12.0, (rect.min.y + 18.0).round()),
                        "Extract audio",
                        11.5,
                        CtWeight::SemiBold,
                        fg_primary,
                        bg,
                    );

                    // --- Section 1: Extract audio (`y_sec1 = rect.min.y + 36`, `h = 40`) ---
                    let y_sec1 = (rect.min.y + 36.0).round();
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            Pos2::new(rect.min.x + 4.0, y_sec1),
                            Vec2::new(rect.width() - 8.0, 1.0),
                        ),
                        CornerRadius::ZERO,
                        spliter_col,
                    );
                    let ea_cy = (y_sec1 + 20.0).round();
                    let ea_cb = Rect::from_min_size(
                        Pos2::new(rect.min.x + 12.0, (ea_cy - 6.0).round()),
                        Vec2::splat(12.0),
                    );
                    let ea_hit = Rect::from_min_size(
                        Pos2::new(rect.min.x + 8.0, (y_sec1 + 7.0).round()),
                        Vec2::new(rect.width() - 16.0, 26.0),
                    );
                    let ea_resp = ui.interact(
                        ea_hit,
                        egui::Id::NULL.with("pop_ea_extract"),
                        if split_enabled { Sense::click() } else { Sense::hover() },
                    );
                    if ea_resp.hovered() {
                        ui.ctx().set_cursor_icon(if split_enabled {
                            CursorIcon::PointingHand
                        } else {
                            CursorIcon::NotAllowed
                        });
                    }
                    paint_popup_group_checkbox(
                        ui.painter(),
                        ea_cb,
                        if split_checked {
                            ::timeline::UniformScaleCheckState::Checked
                        } else {
                            ::timeline::UniformScaleCheckState::Unchecked
                        },
                        ea_resp.hovered() && split_enabled,
                        !split_enabled,
                        editor_icons,
                    );
                    let ea_fg = if split_enabled { fg_primary } else { disabled_fg };
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(ea_cb.max.x + 8.0, ea_cy),
                        "Extract audio",
                        11.5,
                        CtWeight::SemiBold,
                        ea_fg,
                        bg,
                    );
                    let ea_lw = cleartype_text.measure_width(
                        ui,
                        "Extract audio",
                        11.5,
                        CtWeight::SemiBold,
                        ea_fg,
                        bg,
                    );
                    let ea_vip_tint = if split_enabled {
                        Color32::WHITE
                    } else {
                        Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 76)
                    };
                    ui.painter().image(
                        editor_icons.proj_vip_diamond.id(),
                        Rect::from_min_size(
                            Pos2::new((ea_cb.max.x + 12.0 + ea_lw).round(), (ea_cy - 7.0).round()),
                            Vec2::splat(14.0),
                        ),
                        uv,
                        ea_vip_tint,
                    );
                    if split_enabled && ea_resp.clicked() {
                        if state.extract_or_restore_audio_selected_clip().is_some() {
                            ui_state.reset_player_cache();
                            sync_track_live_audio(state, ui_state);
                            if state.is_playing && ui_state.timeline_playback.is_some() {
                                super::playback::start_timeline_playback_engine(
                                    state,
                                    ui_state,
                                    ui.ctx(),
                                );
                            }
                        }
                    }

                    // --- Section 2: Isolate voice (`y_sec2 = y_sec1 + 40`, `h = 44` or `74`) ---
                    let y_sec2 = (y_sec1 + 40.0).round();
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            Pos2::new(rect.min.x + 4.0, y_sec2),
                            Vec2::new(rect.width() - 8.0, 1.0),
                        ),
                        CornerRadius::ZERO,
                        spliter_col,
                    );
                    let iso_title_cy = (y_sec2 + 19.0).round();
                    let iso_cb = Rect::from_min_size(
                        Pos2::new(rect.min.x + 12.0, (iso_title_cy - 6.0).round()),
                        Vec2::splat(12.0),
                    );
                    let iso_hit = Rect::from_min_size(
                        Pos2::new(rect.min.x + 8.0, (y_sec2 + 6.0).round()),
                        Vec2::new(rect.width() - 40.0, 26.0),
                    );
                    let iso_resp = ui.interact(
                        iso_hit,
                        egui::Id::NULL.with("pop_ea_vocal"),
                        if audio_comb_enabled { Sense::click() } else { Sense::hover() },
                    );
                    if iso_resp.hovered() {
                        ui.ctx().set_cursor_icon(if audio_comb_enabled {
                            CursorIcon::PointingHand
                        } else {
                            CursorIcon::NotAllowed
                        });
                    }
                    paint_popup_group_checkbox(
                        ui.painter(),
                        iso_cb,
                        iso_state,
                        iso_resp.hovered() && audio_comb_enabled,
                        !audio_comb_enabled,
                        editor_icons,
                    );
                    let iso_fg = if audio_comb_enabled { fg_primary } else { disabled_fg };
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(iso_cb.max.x + 8.0, iso_title_cy),
                        "Isolate voice",
                        11.5,
                        CtWeight::SemiBold,
                        iso_fg,
                        bg,
                    );
                    let iso_lw = cleartype_text.measure_width(
                        ui,
                        "Isolate voice",
                        11.5,
                        CtWeight::SemiBold,
                        iso_fg,
                        bg,
                    );
                    media_context_menu::paint_free_badge_pill_panel(
                        ui,
                        Pos2::new((iso_cb.max.x + 12.0 + iso_lw).round(), iso_title_cy),
                        audio_comb_enabled,
                        cleartype_text,
                    );
                    if let Some(pct) = iso_progress_pct {
                        let prog_rect = Rect::from_min_size(
                            Pos2::new(
                                (rect.max.x - 12.0 - 16.0).round(),
                                (iso_title_cy - 8.0).round(),
                            ),
                            Vec2::splat(16.0),
                        );
                        paint_panel_task_progress_circle(
                            ui.painter(),
                            prog_rect,
                            (pct / 100.0).clamp(0.0, 1.0),
                        );
                        let prog_resp = ui.interact(
                            prog_rect,
                            egui::Id::NULL.with("pop_ea_vocal_progress"),
                            Sense::hover(),
                        );
                        if prog_resp.hovered() {
                            let tip = format!("Isolating voice... {:.1}%", pct.clamp(0.0, 99.9));
                            paint_instant_lv_tooltip(
                                ui,
                                Pos2::new(prog_rect.center().x, prog_rect.max.y),
                                win,
                                &tip,
                                cleartype_text,
                            );
                        }
                    }
                    if audio_comb_enabled && iso_resp.clicked() {
                        let next = !iso_checked;
                        if state.set_selected_clip_isolate_voice(next) {
                            if state.is_playing && ui_state.timeline_playback.is_some() {
                                super::playback::start_timeline_playback_engine(
                                    state,
                                    ui_state,
                                    ui.ctx(),
                                );
                            }
                        }
                    }
                    if iso_checked {
                        let combo_rect = Rect::from_min_size(
                            Pos2::new(rect.min.x + 12.0, (y_sec2 + 38.0).round()),
                            Vec2::new(rect.width() - 24.0, 22.0),
                        );
                        let cres = paint_popup_ve_combo(
                            ui,
                            "pop_ea_iso_mode",
                            &[],
                            combo_rect,
                            audio_comb_enabled,
                            ab_snap.isolate_voice_keep,
                            ab_snap.isolate_voice_mode_mixed,
                            &[false, true],
                            |keep| if keep { "Keep vocal" } else { "Remove vocal" },
                            cleartype_text,
                        );
                        keep_open_for_edit |= cres.is_open;
                        consumed_escape |= cres.consumed_escape;
                        pointer_over_child_popup |= cres.pointer_over_dropdown;
                        if let Some(new_keep) = cres.picked
                            && state.set_selected_clip_isolate_voice_keep(new_keep)
                        {
                            if state.is_playing && ui_state.timeline_playback.is_some() {
                                super::playback::start_timeline_playback_engine(
                                    state,
                                    ui_state,
                                    ui.ctx(),
                                );
                            }
                        }
                    }
                }
                TimelineLeftItem::EnhanceAudio => {
                    // Exact CapCut `10.1.0.4336` `MainTimelineToolbarPopup.qml:1186-1231`
                    // (`soundQualityPopup`):
                    // Header `"Enhance audio"` (`36px`) +
                    // Section 1 `Reduce noise [Pro]` (`40px`, `ToolSpliter` `#404040`, no progress) +
                    // Section 2 `Enhance voice [Pro]` (`40px`, or `64px` when checked showing inline
                    // `Intensity` degree slider `[0,25,50,75,100]` + `75 ^v` spinbox + right `TaskProgress`) +
                    // Section 3 `Normalize loudness [Pro]` (`72px`, right `TaskProgress` + 2-line description).
                    let spliter_col = Color32::from_rgb(0x40, 0x40, 0x40);
                    let disabled_fg = Color32::from_rgb(0x68, 0x68, 0x6A);
                    let summary_fg = Color32::from_rgb(0x88, 0x88, 0x90);
                    let sel_clip = state.selected_timeline_clip();
                    let row_enabled = sel_clip.is_some_and(|c| {
                        !state.is_track_locked(c.track_index)
                            && match state.effective_clip_kind(c) {
                                Some(MediaAssetKind::Audio) => true,
                                Some(MediaAssetKind::Video) => !c.quick_tools.audio_extracted,
                                _ => false,
                            }
                    });
                    let ab_snap = state.selected_clip_audio_basic_snapshot();
                    let rn_state = if !row_enabled {
                        ::timeline::UniformScaleCheckState::Unchecked
                    } else if ab_snap.reduce_noise_mixed {
                        ::timeline::UniformScaleCheckState::PartiallyChecked
                    } else if ab_snap.reduce_noise {
                        ::timeline::UniformScaleCheckState::Checked
                    } else {
                        ::timeline::UniformScaleCheckState::Unchecked
                    };
                    let ev_state = if !row_enabled {
                        ::timeline::UniformScaleCheckState::Unchecked
                    } else if ab_snap.enhance_voice_mixed {
                        ::timeline::UniformScaleCheckState::PartiallyChecked
                    } else if ab_snap.enhance_voice {
                        ::timeline::UniformScaleCheckState::Checked
                    } else {
                        ::timeline::UniformScaleCheckState::Unchecked
                    };
                    let nl_state = if !row_enabled {
                        ::timeline::UniformScaleCheckState::Unchecked
                    } else if ab_snap.normalize_loudness_mixed {
                        ::timeline::UniformScaleCheckState::PartiallyChecked
                    } else if ab_snap.normalize_loudness {
                        ::timeline::UniformScaleCheckState::Checked
                    } else {
                        ::timeline::UniformScaleCheckState::Unchecked
                    };
                    let ev_checked =
                        row_enabled && ab_snap.enhance_voice && !ab_snap.enhance_voice_mixed;
                    let ev_h = if ev_checked { 64.0 } else { 40.0 };

                    let sel_ids_for_prog = state.selected_timeline_clip_ids_effective();
                    let ev_pct = if row_enabled {
                        sel_ids_for_prog
                            .iter()
                            .find_map(|cid| ui_state.enhance_voice_progress.get(cid).copied())
                    } else {
                        None
                    };
                    let norm_pct = if row_enabled {
                        sel_ids_for_prog
                            .iter()
                            .find_map(|cid| ui_state.normalize_loudness_progress.get(cid).copied())
                            .filter(|&p| p < 100)
                    } else {
                        None
                    };
                    if ev_pct.is_some() || norm_pct.is_some() {
                        ui.ctx()
                            .request_repaint_after(std::time::Duration::from_millis(50));
                    }

                    // Header `"Enhance audio"` (`commonTitleHeight: 36`, `leftPadding: 12`)
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(rect.min.x + 12.0, (rect.min.y + 18.0).round()),
                        "Enhance audio",
                        11.5,
                        CtWeight::SemiBold,
                        fg_primary,
                        bg,
                    );

                    let row_fg = if row_enabled { fg_primary } else { disabled_fg };
                    let vip_tint = if row_enabled {
                        Color32::WHITE
                    } else {
                        Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 76)
                    };

                    // --- Section 1: Reduce noise (`y_sec1 = rect.min.y + 36`, `h = 40`) ---
                    let y_sec1 = (rect.min.y + 36.0).round();
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            Pos2::new(rect.min.x + 4.0, y_sec1),
                            Vec2::new(rect.width() - 8.0, 1.0),
                        ),
                        CornerRadius::ZERO,
                        spliter_col,
                    );
                    let rn_cy = (y_sec1 + 20.0).round();
                    let rn_cb = Rect::from_min_size(
                        Pos2::new(rect.min.x + 12.0, (rn_cy - 6.0).round()),
                        Vec2::splat(12.0),
                    );
                    let rn_hit = Rect::from_min_size(
                        Pos2::new(rect.min.x + 8.0, (y_sec1 + 7.0).round()),
                        Vec2::new(rect.width() - 16.0, 26.0),
                    );
                    let rn_resp = ui.interact(
                        rn_hit,
                        egui::Id::NULL.with("pop_aud_rn"),
                        if row_enabled { Sense::click() } else { Sense::hover() },
                    );
                    if rn_resp.hovered() {
                        ui.ctx().set_cursor_icon(if row_enabled {
                            CursorIcon::PointingHand
                        } else {
                            CursorIcon::NotAllowed
                        });
                        if ab_snap.reduce_noise_mixed {
                            paint_instant_lv_tooltip(
                                ui,
                                Pos2::new(rn_hit.center().x, rn_hit.max.y),
                                win,
                                "Not turned on for all clips",
                                cleartype_text,
                            );
                        }
                    }
                    paint_popup_group_checkbox(
                        ui.painter(),
                        rn_cb,
                        rn_state,
                        rn_resp.hovered() && row_enabled,
                        !row_enabled,
                        editor_icons,
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(rn_cb.max.x + 8.0, rn_cy),
                        "Reduce noise",
                        11.5,
                        CtWeight::SemiBold,
                        row_fg,
                        bg,
                    );
                    let rn_lw = cleartype_text.measure_width(
                        ui,
                        "Reduce noise",
                        11.5,
                        CtWeight::SemiBold,
                        row_fg,
                        bg,
                    );
                    ui.painter().image(
                        editor_icons.proj_vip_diamond.id(),
                        Rect::from_min_size(
                            Pos2::new((rn_cb.max.x + 12.0 + rn_lw).round(), (rn_cy - 7.0).round()),
                            Vec2::splat(14.0),
                        ),
                        uv,
                        vip_tint,
                    );
                    if row_enabled && rn_resp.clicked() {
                        let next = !(ab_snap.reduce_noise && !ab_snap.reduce_noise_mixed);
                        if state.set_selected_clip_reduce_noise(next)
                            && state.is_playing
                            && ui_state.timeline_playback.is_some()
                        {
                            super::playback::start_timeline_playback_engine(
                                state,
                                ui_state,
                                ui.ctx(),
                            );
                        }
                    }

                    // --- Section 2: Enhance voice (`y_sec2 = y_sec1 + 40`, `h = 40` or `64`) ---
                    let y_sec2 = (y_sec1 + 40.0).round();
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            Pos2::new(rect.min.x + 4.0, y_sec2),
                            Vec2::new(rect.width() - 8.0, 1.0),
                        ),
                        CornerRadius::ZERO,
                        spliter_col,
                    );
                    let ev_cy = (y_sec2 + 18.0).round();
                    let ev_cb = Rect::from_min_size(
                        Pos2::new(rect.min.x + 12.0, (ev_cy - 6.0).round()),
                        Vec2::splat(12.0),
                    );
                    let ev_hit = Rect::from_min_size(
                        Pos2::new(rect.min.x + 8.0, (y_sec2 + 5.0).round()),
                        Vec2::new(rect.width() - 40.0, 26.0),
                    );
                    let ev_resp = ui.interact(
                        ev_hit,
                        egui::Id::NULL.with("pop_aud_ev"),
                        if row_enabled { Sense::click() } else { Sense::hover() },
                    );
                    if ev_resp.hovered() {
                        ui.ctx().set_cursor_icon(if row_enabled {
                            CursorIcon::PointingHand
                        } else {
                            CursorIcon::NotAllowed
                        });
                        if ab_snap.enhance_voice_mixed {
                            paint_instant_lv_tooltip(
                                ui,
                                Pos2::new(ev_hit.center().x, ev_hit.max.y),
                                win,
                                "Not turned on for all clips",
                                cleartype_text,
                            );
                        }
                    }
                    paint_popup_group_checkbox(
                        ui.painter(),
                        ev_cb,
                        ev_state,
                        ev_resp.hovered() && row_enabled,
                        !row_enabled,
                        editor_icons,
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(ev_cb.max.x + 8.0, ev_cy),
                        "Enhance voice",
                        11.5,
                        CtWeight::SemiBold,
                        row_fg,
                        bg,
                    );
                    let ev_lw = cleartype_text.measure_width(
                        ui,
                        "Enhance voice",
                        11.5,
                        CtWeight::SemiBold,
                        row_fg,
                        bg,
                    );
                    ui.painter().image(
                        editor_icons.proj_vip_diamond.id(),
                        Rect::from_min_size(
                            Pos2::new((ev_cb.max.x + 12.0 + ev_lw).round(), (ev_cy - 7.0).round()),
                            Vec2::splat(14.0),
                        ),
                        uv,
                        vip_tint,
                    );
                    if let Some(pct) = ev_pct {
                        let prog_rect = Rect::from_min_size(
                            Pos2::new(
                                (rect.max.x - 12.0 - 16.0).round(),
                                (ev_cy - 8.0).round(),
                            ),
                            Vec2::splat(16.0),
                        );
                        paint_panel_task_progress_circle(
                            ui.painter(),
                            prog_rect,
                            (pct / 100.0).clamp(0.0, 1.0),
                        );
                        let prog_resp = ui.interact(
                            prog_rect,
                            egui::Id::NULL.with("pop_aud_ev_progress"),
                            Sense::hover(),
                        );
                        if prog_resp.hovered() {
                            let tip = format!("Enhancing voice... {:.1}%", pct.clamp(0.0, 99.9));
                            paint_instant_lv_tooltip(
                                ui,
                                Pos2::new(prog_rect.center().x, prog_rect.max.y),
                                win,
                                &tip,
                                cleartype_text,
                            );
                        }
                    }
                    if row_enabled && ev_resp.clicked() {
                        let next = !ev_checked;
                        if state.set_selected_clip_enhance_voice(next)
                            && state.is_playing
                            && ui_state.timeline_playback.is_some()
                        {
                            super::playback::start_timeline_playback_engine(
                                state,
                                ui_state,
                                ui.ctx(),
                            );
                        }
                    }
                    if ev_checked {
                        let int_row = Rect::from_min_size(
                            Pos2::new(rect.min.x, (y_sec2 + 34.0).round()),
                            Vec2::new(rect.width(), 22.0),
                        );
                        let sres = paint_popup_degree_spinbox_slider_row(
                            ui,
                            "pop_aud_ev_int",
                            int_row,
                            "Intensity",
                            ab_snap.enhance_voice_intensity,
                            ::timeline::ENHANCE_VOICE_DEFAULT_INTENSITY,
                            ab_snap.enhance_voice_intensity_mixed,
                            true,
                            cleartype_text,
                        );
                        keep_open_for_edit |= sres.editing_active;
                        consumed_escape |= sres.consumed_escape;
                        if let Some(new_val) = sres.new_value {
                            let snapped = ::timeline::snap_enhance_voice_intensity(new_val as f32);
                            if state.set_selected_clip_enhance_voice_intensity(
                                snapped,
                                sres.record_undo,
                            ) && state.is_playing
                                && ui_state.timeline_playback.is_some()
                            {
                                super::playback::start_timeline_playback_engine(
                                    state,
                                    ui_state,
                                    ui.ctx(),
                                );
                            }
                        }
                    }

                    // --- Section 3: Normalize loudness (`y_sec3 = y_sec2 + ev_h`, `h = 72`) ---
                    let y_sec3 = (y_sec2 + ev_h).round();
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            Pos2::new(rect.min.x + 4.0, y_sec3),
                            Vec2::new(rect.width() - 8.0, 1.0),
                        ),
                        CornerRadius::ZERO,
                        spliter_col,
                    );
                    let nl_cy = (y_sec3 + 18.0).round();
                    let nl_cb = Rect::from_min_size(
                        Pos2::new(rect.min.x + 12.0, (nl_cy - 6.0).round()),
                        Vec2::splat(12.0),
                    );
                    let nl_hit = Rect::from_min_size(
                        Pos2::new(rect.min.x + 8.0, (y_sec3 + 5.0).round()),
                        Vec2::new(rect.width() - 40.0, 26.0),
                    );
                    let nl_resp = ui.interact(
                        nl_hit,
                        egui::Id::NULL.with("pop_aud_nl"),
                        if row_enabled { Sense::click() } else { Sense::hover() },
                    );
                    if nl_resp.hovered() {
                        ui.ctx().set_cursor_icon(if row_enabled {
                            CursorIcon::PointingHand
                        } else {
                            CursorIcon::NotAllowed
                        });
                        if ab_snap.normalize_loudness_mixed {
                            paint_instant_lv_tooltip(
                                ui,
                                Pos2::new(nl_hit.center().x, nl_hit.max.y),
                                win,
                                "Not turned on for all clips",
                                cleartype_text,
                            );
                        }
                    }
                    paint_popup_group_checkbox(
                        ui.painter(),
                        nl_cb,
                        nl_state,
                        nl_resp.hovered() && row_enabled,
                        !row_enabled,
                        editor_icons,
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(nl_cb.max.x + 8.0, nl_cy),
                        "Normalize loudness",
                        11.5,
                        CtWeight::SemiBold,
                        row_fg,
                        bg,
                    );
                    let nl_lw = cleartype_text.measure_width(
                        ui,
                        "Normalize loudness",
                        11.5,
                        CtWeight::SemiBold,
                        row_fg,
                        bg,
                    );
                    ui.painter().image(
                        editor_icons.proj_vip_diamond.id(),
                        Rect::from_min_size(
                            Pos2::new((nl_cb.max.x + 12.0 + nl_lw).round(), (nl_cy - 7.0).round()),
                            Vec2::splat(14.0),
                        ),
                        uv,
                        vip_tint,
                    );
                    if let Some(pct) = norm_pct {
                        let prog_rect = Rect::from_min_size(
                            Pos2::new(
                                (rect.max.x - 12.0 - 16.0).round(),
                                (nl_cy - 8.0).round(),
                            ),
                            Vec2::splat(16.0),
                        );
                        paint_panel_task_progress_circle(
                            ui.painter(),
                            prog_rect,
                            (f32::from(pct) / 100.0).clamp(0.0, 1.0),
                        );
                        let prog_resp = ui.interact(
                            prog_rect,
                            egui::Id::NULL.with("pop_aud_nl_progress"),
                            Sense::hover(),
                        );
                        if prog_resp.hovered() {
                            let tip = format!("Processing {pct}%");
                            paint_instant_lv_tooltip(
                                ui,
                                Pos2::new(prog_rect.center().x, prog_rect.max.y),
                                win,
                                &tip,
                                cleartype_text,
                            );
                        }
                    }
                    if row_enabled && nl_resp.clicked() {
                        let next =
                            !(ab_snap.normalize_loudness && !ab_snap.normalize_loudness_mixed);
                        if state.set_selected_clip_normalize_loudness(next) {
                            sync_track_live_audio(state, ui_state);
                            if state.is_playing && ui_state.timeline_playback.is_some() {
                                super::playback::start_timeline_playback_engine(
                                    state,
                                    ui_state,
                                    ui.ctx(),
                                );
                            }
                        }
                    }
                    let nl_desc_fg = if row_enabled { summary_fg } else { disabled_fg };
                    if ab_snap.normalize_loudness
                        && !ab_snap.normalize_loudness_mixed
                        && norm_pct.is_none()
                    {
                        let target_int = ab_snap.target_loudness_lufs.round() as i32;
                        let done_txt = format!("Normalized loudness to {target_int} LUFS");
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(rect.min.x + 12.0, (y_sec3 + 42.0).round()),
                            &done_txt,
                            11.0,
                            CtWeight::Regular,
                            nl_desc_fg,
                            bg,
                        );
                    } else {
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(rect.min.x + 12.0, (y_sec3 + 40.0).round()),
                            "Normalize the loudness of the selected",
                            11.0,
                            CtWeight::Regular,
                            nl_desc_fg,
                            bg,
                        );
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(rect.min.x + 12.0, (y_sec3 + 55.0).round()),
                            "clip or clips to a target level.",
                            11.0,
                            CtWeight::Regular,
                            nl_desc_fg,
                            bg,
                        );
                    }
                }
                TimelineLeftItem::Transcript => {
                    // Exact CapCut `10.1.0.4336` `VECreator.dll @ 0x181677354` (`desc == ""`,
                    // `vipIdentifier = "text_cut"`) + `MainTimelineToolbarPopup.qml` `defaultPopup`:
                    // compact single-line `"Transcript"` (`11px SemiBold #FFFFFF`) + Pro diamond.
                    let title = "Transcript";
                    let title_pos = Pos2::new(rect.min.x + 12.0, rect.center().y.round());
                    cleartype_text.paint_left_center_w(
                        ui,
                        title_pos,
                        title,
                        11.0,
                        CtWeight::SemiBold,
                        fg_primary,
                        bg,
                    );
                    let title_w = cleartype_text.measure_width(
                        ui,
                        title,
                        11.0,
                        CtWeight::SemiBold,
                        fg_primary,
                        bg,
                    );
                    ui.painter().image(
                        editor_icons.proj_vip_diamond.id(),
                        Rect::from_min_size(
                            Pos2::new(
                                (title_pos.x + title_w + 4.0).round(),
                                (title_pos.y - 7.0).round(),
                            ),
                            Vec2::splat(14.0),
                        ),
                        uv,
                        Color32::WHITE,
                    );
                }
                TimelineLeftItem::AutoMarkBeats => {
                    // Exact CapCut `10.1.0.4336` `MainTimelineToolbarPopup.qml:207-292` `aiBeatPopup`
                    // + `VECreator.dll @ 0x182a3e73f..0x182a3e8da`: `38px` header, `ToolSpliter`
                    // (`#404040`, `4px` margins), and 4 `36px` rows (`None`, `Beats 1`, `Beats 2`,
                    // `Melody`) with left-aligned `14×14` checkmark at `leftMargin: 10`.
                    let spliter_col = Color32::from_rgb(0x40, 0x40, 0x40);
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(rect.min.x + 12.0, (rect.min.y + 19.0).round()),
                        "Auto mark beats",
                        11.5,
                        CtWeight::SemiBold,
                        fg_primary,
                        bg,
                    );
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            Pos2::new(rect.min.x + 4.0, (rect.min.y + 38.0).round()),
                            Vec2::new(rect.width() - 8.0, 1.0),
                        ),
                        CornerRadius::ZERO,
                        spliter_col,
                    );
                    let beat_rows: [(&str, &str, Option<u8>); 4] = [
                        ("pop_beat_none", "None", None),
                        ("pop_beat_0", "Beats 1", Some(0)),
                        ("pop_beat_1", "Beats 2", Some(1)),
                        ("pop_beat_2", "Melody", Some(2)),
                    ];
                    for (idx, (rid, label, mode)) in beat_rows.into_iter().enumerate() {
                        let rrect = Rect::from_min_size(
                            Pos2::new(rect.min.x + 4.0, rect.min.y + 46.0 + (idx as f32) * 36.0),
                            Vec2::new(rect.width() - 8.0, 36.0),
                        );
                        let resp = ui.interact(rrect, egui::Id::NULL.with(rid), Sense::click());
                        let rbg = if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            ui.painter().rect_filled(rrect, CornerRadius::same(4), row_hover);
                            row_hover
                        } else {
                            bg
                        };
                        let selected = qt.ai_beat_mode == mode;
                        if selected {
                            let chk = Rect::from_min_size(
                                Pos2::new((rrect.min.x + 10.0).round(), (rrect.center().y - 7.0).round()),
                                Vec2::splat(14.0),
                            );
                            ui.painter().image(
                                editor_icons.combobox_hook_cyan.id(),
                                chk,
                                uv,
                                Color32::WHITE,
                            );
                        }
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new((rrect.min.x + 34.0).round(), rrect.center().y.round()),
                            label,
                            11.0,
                            CtWeight::Regular,
                            fg_primary,
                            rbg,
                        );
                        if resp.clicked() {
                            let _ = state.mutate_selected_clip_quick_tools(true, |q| {
                                q.ai_beat_mode = mode;
                            });
                            close_now = true;
                        }
                    }
                }
                TimelineLeftItem::NormalizeLoudness => {
                    // Exact CapCut `10.1.0.4336` `MainTimelineToolbarPopup.qml:715-780`
                    // `normalizeLoudnessPopup` (`240×72`, `useGroupCheck: false`):
                    // `"Normalize loudness"` + Pro diamond + right `TaskProgress` circle +
                    // `standaloneUnderSummary` (`pc_loudness_set` / `Normalized loudness to -23 LUFS`).
                    let ab_snap = state.selected_clip_audio_basic_snapshot();
                    let sel_ids_for_prog = state.selected_timeline_clip_ids_effective();
                    let norm_pct = sel_ids_for_prog
                        .iter()
                        .find_map(|cid| ui_state.normalize_loudness_progress.get(cid).copied())
                        .filter(|&p| p < 100);
                    if norm_pct.is_some() {
                        ui.ctx()
                            .request_repaint_after(std::time::Duration::from_millis(50));
                    }
                    let title_cy = (rect.min.y + 19.0).round();
                    let title = "Normalize loudness";
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(rect.min.x + 12.0, title_cy),
                        title,
                        11.5,
                        CtWeight::SemiBold,
                        fg_primary,
                        bg,
                    );
                    let tw = cleartype_text.measure_width(
                        ui,
                        title,
                        11.5,
                        CtWeight::SemiBold,
                        fg_primary,
                        bg,
                    );
                    ui.painter().image(
                        editor_icons.proj_vip_diamond.id(),
                        Rect::from_min_size(
                            Pos2::new((rect.min.x + 16.0 + tw).round(), (title_cy - 7.0).round()),
                            Vec2::splat(14.0),
                        ),
                        uv,
                        Color32::WHITE,
                    );
                    if let Some(pct) = norm_pct {
                        let prog_rect = Rect::from_min_size(
                            Pos2::new(
                                (rect.max.x - 12.0 - 16.0).round(),
                                (title_cy - 8.0).round(),
                            ),
                            Vec2::splat(16.0),
                        );
                        paint_panel_task_progress_circle(
                            ui.painter(),
                            prog_rect,
                            (f32::from(pct) / 100.0).clamp(0.0, 1.0),
                        );
                        let prog_resp = ui.interact(
                            prog_rect,
                            egui::Id::NULL.with("pop_nl_progress"),
                            Sense::hover(),
                        );
                        if prog_resp.hovered() {
                            let tip = format!("Processing {pct}%");
                            paint_instant_lv_tooltip(
                                ui,
                                Pos2::new(prog_rect.center().x, prog_rect.max.y),
                                win,
                                &tip,
                                cleartype_text,
                            );
                        }
                    }
                    let summary_fg = Color32::from_rgb(0x88, 0x88, 0x90);
                    if ab_snap.normalize_loudness && norm_pct.is_none() {
                        let target_int = ab_snap.target_loudness_lufs.round() as i32;
                        let done_txt = format!("Normalized loudness to {target_int} LUFS");
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(rect.min.x + 12.0, (rect.min.y + 42.0).round()),
                            &done_txt,
                            11.0,
                            CtWeight::Regular,
                            summary_fg,
                            bg,
                        );
                    } else {
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(rect.min.x + 12.0, (rect.min.y + 40.0).round()),
                            "Normalize the loudness of the selected",
                            11.0,
                            CtWeight::Regular,
                            summary_fg,
                            bg,
                        );
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(rect.min.x + 12.0, (rect.min.y + 55.0).round()),
                            "clip or clips to a target level.",
                            11.0,
                            CtWeight::Regular,
                            summary_fg,
                            bg,
                        );
                    }
                }
                TimelineLeftItem::EnhanceVoice => {
                    // Exact CapCut `10.1.0.4336` `MainTimelineToolbarPopup.qml:781-912`
                    // `enhanceVoicePopup` (`240×78`, `useGroupCheck: false`):
                    // Header `"Enhance voice"` + Pro diamond + right `TaskProgress` circle,
                    // `ToolSpliter` at `y = 40`, and `ParamSettingSliderView` (`"Intensity"`,
                    // 5-stop `VEDegreeSlider` `[0, 25, 50, 75, 100]` + `VESpinBox` `75 ^v`).
                    let spliter_col = Color32::from_rgb(0x40, 0x40, 0x40);
                    let ab_snap = state.selected_clip_audio_basic_snapshot();
                    let ev_enabled = ab_snap.enhance_voice && !ab_snap.enhance_voice_mixed;
                    let sel_ids_for_prog = state.selected_timeline_clip_ids_effective();
                    let ev_pct = sel_ids_for_prog
                        .iter()
                        .find_map(|cid| ui_state.enhance_voice_progress.get(cid).copied());
                    if ev_pct.is_some() {
                        ui.ctx()
                            .request_repaint_after(std::time::Duration::from_millis(50));
                    }
                    let title_cy = (rect.min.y + 20.0).round();
                    let title = "Enhance voice";
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(rect.min.x + 12.0, title_cy),
                        title,
                        11.5,
                        CtWeight::SemiBold,
                        fg_primary,
                        bg,
                    );
                    let tw = cleartype_text.measure_width(
                        ui,
                        title,
                        11.5,
                        CtWeight::SemiBold,
                        fg_primary,
                        bg,
                    );
                    ui.painter().image(
                        editor_icons.proj_vip_diamond.id(),
                        Rect::from_min_size(
                            Pos2::new((rect.min.x + 16.0 + tw).round(), (title_cy - 7.0).round()),
                            Vec2::splat(14.0),
                        ),
                        uv,
                        Color32::WHITE,
                    );
                    if let Some(pct) = ev_pct {
                        let prog_rect = Rect::from_min_size(
                            Pos2::new(
                                (rect.max.x - 12.0 - 16.0).round(),
                                (title_cy - 8.0).round(),
                            ),
                            Vec2::splat(16.0),
                        );
                        paint_panel_task_progress_circle(
                            ui.painter(),
                            prog_rect,
                            (pct / 100.0).clamp(0.0, 1.0),
                        );
                        let prog_resp = ui.interact(
                            prog_rect,
                            egui::Id::NULL.with("pop_ev_voice_progress"),
                            Sense::hover(),
                        );
                        if prog_resp.hovered() {
                            let tip = format!("Enhancing voice... {:.1}%", pct.clamp(0.0, 99.9));
                            paint_instant_lv_tooltip(
                                ui,
                                Pos2::new(prog_rect.center().x, prog_rect.max.y),
                                win,
                                &tip,
                                cleartype_text,
                            );
                        }
                    }
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            Pos2::new(rect.min.x + 4.0, (rect.min.y + 40.0).round()),
                            Vec2::new(rect.width() - 8.0, 1.0),
                        ),
                        CornerRadius::ZERO,
                        spliter_col,
                    );

                    let int_row = Rect::from_min_size(
                        Pos2::new(rect.min.x, (rect.min.y + 48.0).round()),
                        Vec2::new(rect.width(), 22.0),
                    );
                    let sres = paint_popup_degree_spinbox_slider_row(
                        ui,
                        "pop_ev_voice_int",
                        int_row,
                        "Intensity",
                        ab_snap.enhance_voice_intensity,
                        ::timeline::ENHANCE_VOICE_DEFAULT_INTENSITY,
                        ab_snap.enhance_voice_intensity_mixed,
                        ev_enabled,
                        cleartype_text,
                    );
                    keep_open_for_edit |= sres.editing_active;
                    consumed_escape |= sres.consumed_escape;
                    if let Some(new_val) = sres.new_value {
                        let snapped = ::timeline::snap_enhance_voice_intensity(new_val as f32);
                        if state.set_selected_clip_enhance_voice_intensity(
                            snapped,
                            sres.record_undo,
                        ) && state.is_playing
                            && ui_state.timeline_playback.is_some()
                        {
                            super::playback::start_timeline_playback_engine(
                                state,
                                ui_state,
                                ui.ctx(),
                            );
                        }
                    }
                }
                TimelineLeftItem::ReduceNoise => {
                    // Exact CapCut `10.1.0.4336` `MainTimelineToolbarPopup.qml:913-973`
                    // `reduceNoisePopup` (`useGroupCheck: false`, `totalHeight: 40`):
                    // compact single-line `"Reduce noise"` + Pro diamond (`vip.audio_denoise`).
                    let title = "Reduce noise";
                    let title_pos = Pos2::new(rect.min.x + 12.0, rect.center().y.round());
                    cleartype_text.paint_left_center_w(
                        ui,
                        title_pos,
                        title,
                        11.5,
                        CtWeight::SemiBold,
                        fg_primary,
                        bg,
                    );
                    let title_w = cleartype_text.measure_width(
                        ui,
                        title,
                        11.5,
                        CtWeight::SemiBold,
                        fg_primary,
                        bg,
                    );
                    ui.painter().image(
                        editor_icons.proj_vip_diamond.id(),
                        Rect::from_min_size(
                            Pos2::new(
                                (title_pos.x + title_w + 4.0).round(),
                                (title_pos.y - 7.0).round(),
                            ),
                            Vec2::splat(14.0),
                        ),
                        uv,
                        Color32::WHITE,
                    );
                }
                TimelineLeftItem::VocalIsolation => {
                    // Exact CapCut `10.1.0.4336` `MainTimelineToolbarPopup.qml:1016-1135`
                    // `vocalIsolationPopup` (`useGroupCheck: false`, `240×84`):
                    // Header `"Isolate voice"` + purple `Free` badge + right `TaskProgress` circle,
                    // `ToolSpliter` at `y = 38`, and full-width `VEComboBox`
                    // `["Remove vocal", "Keep vocal"]` (`enabled: checked`, dimmed when OFF).
                    let spliter_col = Color32::from_rgb(0x40, 0x40, 0x40);
                    let ab_snap = state.selected_clip_audio_basic_snapshot();
                    let iso_checked = ab_snap.isolate_voice && !ab_snap.isolate_voice_mixed;
                    let sel_ids_for_prog = state.selected_timeline_clip_ids_effective();
                    let iso_pct = sel_ids_for_prog
                        .iter()
                        .find_map(|cid| ui_state.isolate_voice_progress.get(cid).copied());
                    if iso_pct.is_some() {
                        ui.ctx()
                            .request_repaint_after(std::time::Duration::from_millis(50));
                    }
                    let title_cy = (rect.min.y + 19.0).round();
                    let title = "Isolate voice";
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(rect.min.x + 12.0, title_cy),
                        title,
                        11.5,
                        CtWeight::SemiBold,
                        fg_primary,
                        bg,
                    );
                    let tw = cleartype_text.measure_width(
                        ui,
                        title,
                        11.5,
                        CtWeight::SemiBold,
                        fg_primary,
                        bg,
                    );
                    media_context_menu::paint_free_badge_pill_panel(
                        ui,
                        Pos2::new((rect.min.x + 16.0 + tw).round(), title_cy),
                        true,
                        cleartype_text,
                    );
                    if let Some(pct) = iso_pct {
                        let prog_rect = Rect::from_min_size(
                            Pos2::new(
                                (rect.max.x - 12.0 - 16.0).round(),
                                (title_cy - 8.0).round(),
                            ),
                            Vec2::splat(16.0),
                        );
                        paint_panel_task_progress_circle(
                            ui.painter(),
                            prog_rect,
                            (pct / 100.0).clamp(0.0, 1.0),
                        );
                        let prog_resp = ui.interact(
                            prog_rect,
                            egui::Id::NULL.with("pop_vi_vocal_progress"),
                            Sense::hover(),
                        );
                        if prog_resp.hovered() {
                            let tip = format!("Isolating voice... {:.1}%", pct.clamp(0.0, 99.9));
                            paint_instant_lv_tooltip(
                                ui,
                                Pos2::new(prog_rect.center().x, prog_rect.max.y),
                                win,
                                &tip,
                                cleartype_text,
                            );
                        }
                    }
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            Pos2::new(rect.min.x + 4.0, (rect.min.y + 38.0).round()),
                            Vec2::new(rect.width() - 8.0, 1.0),
                        ),
                        CornerRadius::ZERO,
                        spliter_col,
                    );
                    let combo_rect = Rect::from_min_size(
                        Pos2::new(rect.min.x + 12.0, (rect.min.y + 48.0).round()),
                        Vec2::new(rect.width() - 24.0, 22.0),
                    );
                    let cres = paint_popup_ve_combo(
                        ui,
                        "pop_vi_iso_mode",
                        &[],
                        combo_rect,
                        iso_checked,
                        ab_snap.isolate_voice_keep,
                        ab_snap.isolate_voice_mode_mixed,
                        &[false, true],
                        |keep| if keep { "Keep vocal" } else { "Remove vocal" },
                        cleartype_text,
                    );
                    keep_open_for_edit |= cres.is_open;
                    consumed_escape |= cres.consumed_escape;
                    pointer_over_child_popup |= cres.pointer_over_dropdown;
                    if let Some(new_keep) = cres.picked
                        && state.set_selected_clip_isolate_voice_keep(new_keep)
                    {
                        if state.is_playing && ui_state.timeline_playback.is_some() {
                            super::playback::start_timeline_playback_engine(
                                state,
                                ui_state,
                                ui.ctx(),
                            );
                        }
                    }
                }
                TimelineLeftItem::EnhanceQuality => {
                    // Exact CapCut `10.1.0.4336` `MainTimelineToolbarPopup.qml:595-652`
                    // (`enhanceImagePopup`, `useGroupCheck: false`) + `VideoQualityEnhanceView.qml`:
                    // - `240×78`: top title row (`topMargin: 8`, `left/rightMargin: 12`, no checkbox)
                    //   with `"Enhance quality"` + Pro diamond + live `16×16` `TaskProgress` ring.
                    // - Full-width `ToolSpliter` at `topMargin: 34` (`left/rightMargin: 4`, `#404040`).
                    // - `Level` row (`dataY: 38` -> `y = 46`, `height: 22`) with `?` tooltip and
                    //   `HD`/`UHD` `VEComboBox` (active when checked, dimmed `opacity: 0.3` when off).
                    let spliter_col = Color32::from_rgb(0x40, 0x40, 0x40);
                    let enh_summary = state.enhance_quality_inspector_summary();
                    let (enh_state, enh_level, enh_level_mix) = enh_summary.unwrap_or((
                        if qt.enhance_quality {
                            ::timeline::UniformScaleCheckState::Checked
                        } else {
                            ::timeline::UniformScaleCheckState::Unchecked
                        },
                        qt.enhance_quality_level,
                        false,
                    ));
                    let enh_checked =
                        enh_state == ::timeline::UniformScaleCheckState::Checked;
                    let sel_ids_for_prog = state.selected_timeline_clip_ids_effective();
                    let enh_progress_phase = sel_ids_for_prog
                        .iter()
                        .find_map(|cid| ui_state.enhance_quality_progress.get(cid).copied());
                    if enh_progress_phase.is_some() {
                        ui.ctx()
                            .request_repaint_after(std::time::Duration::from_millis(50));
                    }

                    let title = "Enhance quality";
                    let title_cy = (rect.min.y + 19.0).round();
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(rect.min.x + 12.0, title_cy),
                        title,
                        11.5,
                        CtWeight::SemiBold,
                        fg_primary,
                        bg,
                    );
                    let tw = cleartype_text.measure_width(
                        ui,
                        title,
                        11.5,
                        CtWeight::SemiBold,
                        fg_primary,
                        bg,
                    );
                    ui.painter().image(
                        editor_icons.proj_vip_diamond.id(),
                        Rect::from_min_size(
                            Pos2::new((rect.min.x + 16.0 + tw).round(), (title_cy - 7.0).round()),
                            Vec2::splat(14.0),
                        ),
                        uv,
                        Color32::WHITE,
                    );
                    if let Some(phase) = enh_progress_phase {
                        let prog_rect = Rect::from_min_size(
                            Pos2::new(
                                (rect.max.x - 12.0 - 16.0).round(),
                                (title_cy - 8.0).round(),
                            ),
                            Vec2::splat(16.0),
                        );
                        paint_panel_task_progress_circle(
                            ui.painter(),
                            prog_rect,
                            (phase.progress_pct() / 100.0).clamp(0.0, 1.0),
                        );
                        let prog_resp = ui.interact(
                            prog_rect,
                            egui::Id::NULL.with("pop_eq_progress"),
                            Sense::hover(),
                        );
                        if prog_resp.hovered() {
                            let tip = ::timeline::format_enhance_quality_inspector_summary(phase);
                            paint_instant_lv_tooltip(
                                ui,
                                Pos2::new(prog_rect.center().x, prog_rect.max.y),
                                win,
                                &tip,
                                cleartype_text,
                            );
                        }
                    }

                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            Pos2::new(rect.min.x + 4.0, (rect.min.y + 34.0).round()),
                            Vec2::new(rect.width() - 8.0, 1.0),
                        ),
                        CornerRadius::ZERO,
                        spliter_col,
                    );

                    let lvl_y = (rect.min.y + 46.0).round();
                    let lvl_cy = (lvl_y + 11.0).round();
                    let lvl_fg = if enh_checked {
                        Color32::from_rgb(0xCC, 0xCC, 0xD0)
                    } else {
                        Color32::from_rgb(0x6C, 0x6C, 0x70)
                    };
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(rect.min.x + 12.0, lvl_cy),
                        "Level",
                        11.0,
                        CtWeight::Regular,
                        lvl_fg,
                        bg,
                    );
                    let lvl_w = cleartype_text.measure_width(
                        ui,
                        "Level",
                        11.0,
                        CtWeight::Regular,
                        lvl_fg,
                        bg,
                    );
                    let help_center = Pos2::new((rect.min.x + 12.0 + lvl_w + 9.0).round(), lvl_cy);
                    let help_rect = Rect::from_center_size(help_center, Vec2::splat(12.0));
                    let help_resp = ui.interact(
                        help_rect,
                        egui::Id::NULL.with("pop_eq_lvl_help"),
                        Sense::hover(),
                    );
                    let help_col = if !enh_checked {
                        Color32::from_rgb(0x52, 0x52, 0x56)
                    } else if help_resp.hovered() {
                        Color32::from_rgb(0xB8, 0xB8, 0xBE)
                    } else {
                        Color32::from_rgb(0x70, 0x70, 0x76)
                    };
                    ui.painter()
                        .circle_stroke(help_center, 5.0, Stroke::new(1.0, help_col));
                    cleartype_text.paint_center_w(
                        ui,
                        help_center,
                        "?",
                        8.5,
                        CtWeight::SemiBold,
                        help_col,
                        bg,
                    );
                    if help_resp.hovered() {
                        paint_instant_lv_tooltip(
                            ui,
                            Pos2::new(help_center.x, help_rect.max.y),
                            win,
                            crate::video_blend_ui::ENHANCE_QUALITY_LEVEL_TOOLTIP,
                            cleartype_text,
                        );
                    }
                    let combo_rect = Rect::from_min_size(
                        Pos2::new(rect.min.x + 100.0, lvl_y),
                        Vec2::new(128.0, 22.0),
                    );
                    let cres = paint_popup_ve_combo(
                        ui,
                        "pop_eq_lvl",
                        &[],
                        combo_rect,
                        enh_checked,
                        enh_level,
                        enh_level_mix,
                        &capcut_core::editor::VideoEnhanceQualityLevel::ALL,
                        capcut_core::editor::VideoEnhanceQualityLevel::label,
                        cleartype_text,
                    );
                    keep_open_for_edit |= cres.is_open;
                    consumed_escape |= cres.consumed_escape;
                    pointer_over_child_popup |= cres.pointer_over_dropdown;
                    if let Some(new_lvl) = cres.picked
                        && state.set_enhance_quality_level(new_lvl)
                    {
                        handle_video_basic_action(
                            crate::video_transform_ui::VideoBasicAction::EnhanceQualityLevelSwitched,
                            state,
                            ui_state,
                            ui.ctx(),
                            now,
                        );
                    }
                }
                TimelineLeftItem::AiSmartEdit => {
                    // Exact CapCut `10.1.0.4336` `VECreator.dll @ 0x1828fb961..0x1828fba74` +
                    // `MainTimelineToolbarPopup.qml` `defaultPopup`: `10px` margins, `11px SemiBold`
                    // `"AI edit"` title (no VIP badge), `2px` gap, `185px` wrapped description
                    // (`pc_ai_edit_hovertip_desc`, `rgba(255, 255, 255, 0.5)`, `16px` line height).
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(rect.min.x + 10.0, rect.min.y + 17.0),
                        "AI edit",
                        11.0,
                        CtWeight::SemiBold,
                        fg_primary,
                        bg,
                    );
                    let desc_col = Color32::from_rgb(0x98, 0x98, 0x9B);
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(rect.min.x + 10.0, rect.min.y + 34.0),
                        "Edit images and videos just by",
                        11.0,
                        CtWeight::Regular,
                        desc_col,
                        bg,
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(rect.min.x + 10.0, rect.min.y + 50.0),
                        "describing what you want",
                        11.0,
                        CtWeight::Regular,
                        desc_col,
                        bg,
                    );
                }
                TimelineLeftItem::SplitScenes => {
                    // Exact CapCut `10.1.0.4336` `VECreator.dll` `0x182a30e0d` (`desc == ""`) +
                    // `MainTimeLineToolBarPopup.qml` `defaultPopup` (`tb_9823fb7.qml:1278-1325`):
                    // compact single-line `12px` margin dark popup with `"Split scenes"` (`11px
                    // SemiBold #FFFFFF`) + `4px` gap + purple `Free` badge (`VipFeatureIcon`).
                    let title = "Split scenes";
                    let title_pos = Pos2::new(rect.min.x + 12.0, rect.center().y.round());
                    cleartype_text.paint_left_center_w(
                        ui,
                        title_pos,
                        title,
                        11.0,
                        CtWeight::SemiBold,
                        fg_primary,
                        bg,
                    );
                    let title_w = cleartype_text.measure_width(
                        ui,
                        title,
                        11.0,
                        CtWeight::SemiBold,
                        fg_primary,
                        bg,
                    );
                    paint_free_badge_pill(
                        ui,
                        Pos2::new((title_pos.x + title_w + 4.0).round(), title_pos.y),
                        true,
                        cleartype_text,
                    );
                }
                TimelineLeftItem::AiExtend => {
                    let (title, l1, l2) = (
                        "AI extend",
                        "Drag to extend your clip from",
                        "either end.",
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(rect.min.x + 12.0, rect.min.y + 18.0),
                        title,
                        11.5,
                        CtWeight::SemiBold,
                        fg_primary,
                        bg,
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(rect.min.x + 12.0, rect.min.y + 40.0),
                        l1,
                        11.0,
                        CtWeight::Regular,
                        fg_muted,
                        bg,
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(rect.min.x + 12.0, rect.min.y + 56.0),
                        l2,
                        11.0,
                        CtWeight::Regular,
                        fg_muted,
                        bg,
                    );
                }
                _ => {}
            }
        });

    let pointer = ui.input(|i| i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()));
    let over_popup = pointer.is_some_and(|p| popup_rect.contains(p));
    let bridge = Rect::from_min_max(
        Pos2::new(anchor.min.x.min(popup_rect.min.x), anchor.min.y.min(popup_rect.min.y)),
        Pos2::new(anchor.max.x.max(popup_rect.max.x), anchor.max.y.max(popup_rect.max.y)),
    );
    let over_anchor_or_bridge = pointer.is_some_and(|p| {
        anchor.expand(4.0).contains(p)
            || (p.x >= anchor.min.x - 4.0 && p.x <= anchor.max.x + 4.0 && p.y >= bridge.min.y && p.y <= bridge.max.y)
    });
    if over_popup || pointer_over_child_popup {
        ui_state.media_click_over_popup = true;
    }
    let clicked_out = !pointer_over_child_popup
        && ui.input(|i| {
            i.pointer.primary_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !popup_rect.contains(p) && !anchor.contains(p))
        });
    let close_popup_combos = |ctx: &egui::Context| {
        ctx.data_mut(|d| {
            d.insert_temp(egui::Id::NULL.with(("pop_ev_stab_lvl", "open")), false);
            d.insert_temp(egui::Id::NULL.with(("pop_ev_enh_lvl", "open")), false);
            d.insert_temp(egui::Id::NULL.with(("pop_eq_lvl", "open")), false);
            d.insert_temp(egui::Id::NULL.with(("pop_ea_iso_mode", "open")), false);
            d.insert_temp(egui::Id::NULL.with(("pop_vi_iso_mode", "open")), false);
            d.insert_temp(egui::Id::NULL.with(("pop_aud_ev_int", "spin_editing")), false);
            d.insert_temp(egui::Id::NULL.with(("pop_ev_voice_int", "spin_editing")), false);
        });
    };
    if close_now
        || clicked_out
        || (!consumed_escape && ui.input(|i| i.key_pressed(egui::Key::Escape)))
    {
        close_popup_combos(ui.ctx());
        ui_state.left_tb_popup_item = None;
        ui_state.left_tb_popup_anchor = None;
        ui_state.left_tb_popup_leave_since = None;
        ui_state.left_tb_popup_last_open_at = now;
    } else if over_popup || over_anchor_or_bridge || keep_open_for_edit || pointer_over_child_popup
    {
        ui_state.left_tb_popup_leave_since = None;
    } else {
        let leave_since = *ui_state.left_tb_popup_leave_since.get_or_insert(now);
        let elapsed = now - leave_since;
        if elapsed >= 0.08 {
            close_popup_combos(ui.ctx());
            ui_state.left_tb_popup_item = None;
            ui_state.left_tb_popup_anchor = None;
            ui_state.left_tb_popup_leave_since = None;
            ui_state.left_tb_popup_last_open_at = now;
        } else {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64((0.08 - elapsed).max(0.01)));
        }
    }
}

/// CapCut 9.9 `IconComboBox.qml` dropdown popup (`148×118`, `#262626`, `r=4`, soft shadow,
/// `4 × 28px` rows with `#4F4F4F` active/hover pill, `24×24` tool icons, and white shortcuts `A B [ ]`).
pub(super) fn show_select_tool_popup(
    ui: &egui::Ui,
    anchor: Rect,
    toolbar_bottom_y: f32,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    const POPUP_W: f32 = 148.0;
    const MARGIN: f32 = 3.0;
    const ROW_H: f32 = 28.0;
    const POPUP_H: f32 = MARGIN * 2.0 + ROW_H * 4.0; // 118px

    let popup_size = Vec2::new(POPUP_W, POPUP_H);
    let popup_pos = Pos2::new(anchor.min.x.round(), (toolbar_bottom_y + 1.0).round());
    let popup_rect = Rect::from_min_size(popup_pos, popup_size);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let mut close = false;

    egui::Area::new(egui::Id::NULL.with("ed_tl_select_popup"))
        .order(egui::Order::Foreground)
        .fixed_pos(popup_pos)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(popup_size, Sense::hover());

            // Tight GPU Gaussian drop shadow + subtle 0.5px hairline matching `IconComboBox.qml`
            // without casting a wide dark halo across the timeline canvas.
            let corner = CornerRadius::same(4);
            let drop_shadow = egui::Shadow {
                offset: [0, 3],
                blur: 10,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 95),
            };
            ui.painter().add(drop_shadow.as_shape(rect, corner));

            let menu_bg = Color32::from_rgb(0x26, 0x26, 0x26);
            let highlight_bg = Color32::from_rgb(0x4F, 0x4F, 0x4F);
            let text_fg = Color32::from_rgb(0xEB, 0xEB, 0xEB);
            ui.painter().rect(
                rect,
                corner,
                menu_bg,
                Stroke::new(0.5, Color32::from_rgba_unmultiplied(0x14, 0x14, 0x14, 120)),
                StrokeKind::Outside,
            );

            for (idx, tool) in TimelineSelectTool::ALL.into_iter().enumerate() {
                let row = Rect::from_min_size(
                    Pos2::new(rect.min.x + MARGIN, rect.min.y + MARGIN + (idx as f32) * ROW_H),
                    Vec2::new(POPUP_W - MARGIN * 2.0, ROW_H),
                );
                let resp = ui.interact(row, egui::Id::NULL.with(("ed_sel_opt", idx)), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    ui_state.select_tool_highlight_idx = idx;
                }
                let is_highlighted = ui_state.select_tool_highlight_idx == idx;
                let rbg = if is_highlighted {
                    ui.painter().rect_filled(row, corner, highlight_bg);
                    highlight_bg
                } else {
                    menu_bg
                };

                // `IconComboBox.qml`: vertically center the `24×24` icon inside the `28px` row
                // (`+2px` top/bottom) with label aligned cleanly to the row's vertical centerline.
                let icon_tex = select_tool_icon(editor_icons, tool);
                let icon_rect = Rect::from_min_size(
                    Pos2::new((row.min.x + 1.0).round(), (row.min.y + 2.0).round()),
                    Vec2::splat(24.0),
                );
                ui.painter().image(icon_tex.id(), icon_rect, uv, Color32::WHITE);

                // `nameText` (`left: image.right + 5`, `LVFont.ButtonRegular11`, white).
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new((row.min.x + 30.0).round(), row.center().y.round()),
                    tool.label(),
                    11.5,
                    CtWeight::Regular,
                    text_fg,
                    rbg,
                );

                // `actionText` (`rightMargin: 8`, `LVFont.ButtonRegular11`, white `A B [ ]`).
                let sc = tool.shortcut();
                let sw = cleartype_text.measure_width(ui, sc, 11.5, CtWeight::Regular, text_fg, rbg);
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new((row.max.x - 8.0 - sw).round(), row.center().y.round()),
                    sc,
                    11.5,
                    CtWeight::Regular,
                    text_fg,
                    rbg,
                );

                if resp.clicked() {
                    set_timeline_select_tool(state, tool);
                    close = true;
                }
            }
        });

    if ui.input(|i| i.pointer.interact_pos().is_some_and(|p| popup_rect.contains(p))) {
        ui_state.media_click_over_popup = true;
    }
    let clicked_out = ui.input(|i| {
        i.pointer.primary_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !popup_rect.contains(p) && !anchor.contains(p))
    });
    if close || clicked_out || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui_state.select_tool_menu_open = false;
    }
}

/// Timeline right-toolbar item geometry (`magnet`, `snapping`, `linkage`, `preview`, zoom controls).
#[derive(Debug, Clone, Copy)]
pub(super) struct TimelineRightToolbarLayout {
    pub(super) magnet: Rect,
    pub(super) snapping: Rect,
    pub(super) linkage_main: Rect,
    pub(super) linkage_arrow: Rect,
    pub(super) preview_main: Rect,
    pub(super) preview_arrow: Rect,
    pub(super) sep_right: Rect,
    pub(super) zoom_fit: Rect,
    pub(super) zoom_out: Rect,
    pub(super) zoom_slider: Option<Rect>,
    pub(super) zoom_in: Rect,
}

/// Computes exact physical-pixel rects for the right toolbar `Row`
/// (`rightMargin: 4`, `24×24` icon buttons, `38×24` split pills, top-anchored `1×16` vertical
/// divider, adaptive `4px..=12px` spacing matching the left toolbar, and `96px` `VESlider` when
/// `tb_rect.width() >= 944px`).
pub(super) fn compute_timeline_right_toolbar_layout(tb_rect: Rect) -> TimelineRightToolbarLayout {
    const RIGHT_MARGIN: f32 = 4.0;
    const BTN: f32 = 24.0;
    const ARROW_W: f32 = 13.0;
    const SPLIT_GAP: f32 = 1.0;
    const SLIDER_W: f32 = 96.0;
    let spacing = compute_timeline_toolbar_spacing(tb_rect.width()).item_spacing;
    let show_slider = tb_rect.width() >= 944.0;
    let total_width = if show_slider {
        293.0 + 8.0 * spacing
    } else {
        197.0 + 7.0 * spacing
    };

    let btn_y = (tb_rect.min.y + 4.0).round();
    let sep_y = tb_rect.min.y.round();
    let mut x = (tb_rect.max.x - RIGHT_MARGIN - total_width).round();

    let magnet = Rect::from_min_size(Pos2::new(x, btn_y), Vec2::splat(BTN));
    x += BTN + spacing;

    let snapping = Rect::from_min_size(Pos2::new(x, btn_y), Vec2::splat(BTN));
    x += BTN + spacing;

    let linkage_main = Rect::from_min_size(Pos2::new(x, btn_y), Vec2::splat(BTN));
    let linkage_arrow = Rect::from_min_size(
        Pos2::new(x + BTN + SPLIT_GAP, btn_y),
        Vec2::new(ARROW_W, BTN),
    );
    x += BTN + SPLIT_GAP + ARROW_W + spacing;

    let preview_main = Rect::from_min_size(Pos2::new(x, btn_y), Vec2::splat(BTN));
    let preview_arrow = Rect::from_min_size(
        Pos2::new(x + BTN + SPLIT_GAP, btn_y),
        Vec2::new(ARROW_W, BTN),
    );
    x += BTN + SPLIT_GAP + ARROW_W + spacing;

    let sep_right = Rect::from_min_size(Pos2::new(x, sep_y), Vec2::new(1.0, 16.0));
    x += 1.0 + spacing;

    let zoom_fit = Rect::from_min_size(Pos2::new(x, btn_y), Vec2::splat(BTN));
    x += BTN + spacing;

    let zoom_out = Rect::from_min_size(Pos2::new(x, btn_y), Vec2::splat(BTN));
    x += BTN + spacing;

    let zoom_slider = if show_slider {
        let r = Rect::from_min_size(Pos2::new(x, btn_y), Vec2::new(SLIDER_W, BTN));
        x += SLIDER_W + spacing;
        Some(r)
    } else {
        None
    };

    let zoom_in = Rect::from_min_size(Pos2::new(x, btn_y), Vec2::splat(BTN));

    TimelineRightToolbarLayout {
        magnet,
        snapping,
        linkage_main,
        linkage_arrow,
        preview_main,
        preview_arrow,
        sep_right,
        zoom_fit,
        zoom_out,
        zoom_slider,
        zoom_in,
    }
}

/// Renders CapCut 9.9's `VEAnimSwitchMenuButton.qml` (`38×24`, outer `radius: 4`):
/// left `24×24` switch + `1px` `#262626` gap + right `13×24` `#141414` dropdown chevron cap
/// (`new_color_table_downIcon.svg` / `new_color_table_upIcon.svg`, `12×8`, `#EBEBEB`).
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_timeline_split_switch(
    ui: &mut egui::Ui,
    id: &str,
    main_rect: Rect,
    arrow_rect: Rect,
    checked: bool,
    menu_open: bool,
    tex_on: &egui::TextureHandle,
    tex_off: &egui::TextureHandle,
    arrow_down: &egui::TextureHandle,
    arrow_up: &egui::TextureHandle,
) -> (bool, bool, bool) {
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let main_resp = ui.interact(main_rect, egui::Id::NULL.with((id, "main")), Sense::click());
    let arrow_resp = ui.interact(arrow_rect, egui::Id::NULL.with((id, "arrow")), Sense::click());

    let main_hov = main_resp.hovered();
    let arrow_hov = arrow_resp.hovered();
    if main_hov || arrow_hov {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let checked_bg = Color32::from_rgb(0x14, 0x14, 0x14);
    let hover_bg = Color32::from_rgb(0x3B, 0x3B, 0x3B);
    let partner_hover_bg = Color32::from_rgb(0x2F, 0x2F, 0x2F);
    let left_radius = CornerRadius { nw: 4, ne: 0, sw: 4, se: 0 };
    let right_radius = CornerRadius { nw: 0, ne: 4, sw: 0, se: 4 };

    // Left 24×24 switch half (`VEAnimSwitchButton` clipped on outer left corners, square inner seam).
    if checked {
        ui.painter().rect_filled(main_rect, left_radius, checked_bg);
        ui.painter().image(tex_on.id(), main_rect, uv, Color32::WHITE);
        if main_hov {
            ui.painter().rect_filled(
                main_rect,
                left_radius,
                Color32::from_rgba_unmultiplied(255, 255, 255, 14),
            );
        }
    } else {
        if main_hov {
            ui.painter().rect_filled(main_rect, left_radius, hover_bg);
        } else if arrow_hov || menu_open {
            ui.painter().rect_filled(main_rect, left_radius, partner_hover_bg);
        }
        ui.painter().image(tex_off.id(), main_rect, uv, Color32::WHITE);
    }

    // Right 13×24 dropdown chevron cap (`QUIButton`, `leftMargin: 1`, `checkedMaskColor: #141414`).
    let arrow_bg = if checked {
        Some(if arrow_hov { hover_bg } else { checked_bg })
    } else if arrow_hov || menu_open {
        Some(hover_bg)
    } else {
        None
    };
    if let Some(bg) = arrow_bg {
        ui.painter().rect_filled(arrow_rect, right_radius, bg);
    }
    let arrow_tex = if menu_open { arrow_up } else { arrow_down };
    let arrow_img_rect = Rect::from_min_size(
        Pos2::new((arrow_rect.min.x + 1.0).round(), (arrow_rect.min.y + 8.0).round()),
        Vec2::new(12.0, 8.0),
    );
    ui.painter().image(arrow_tex.id(), arrow_img_rect, uv, Color32::WHITE);

    (main_resp.clicked(), arrow_resp.clicked(), main_hov)
}

/// Renders CapCut 10.0's `VESlider` (`width: 96`, `#FFFFFF1F` track, `#D4D4D4` fill, `button.svg`
/// `8×12` shield thumb) between Zoom Out and Zoom In when Timeline width >= 944px.
pub(super) fn paint_timeline_zoom_slider(
    ui: &mut egui::Ui,
    rect: Rect,
    zoom_level: &mut f32,
    min_zoom: f32,
    enabled: bool,
    thumb_tex: &egui::TextureHandle,
) {
    let lo = min_zoom.clamp(TimelineToolState::MIN_LONG_ZOOM_LEVEL, 0.0);
    let span = (1.0 - lo).max(0.1);
    let resp = ui.interact(
        rect,
        egui::Id::NULL.with("tl_zoom_slider"),
        if enabled { Sense::click_and_drag() } else { Sense::hover() },
    );
    if enabled && (resp.hovered() || resp.dragged()) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if enabled && (resp.clicked() || resp.dragged()) && rect.width() > 8.0 {
        if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
            let t = ((pos.x - (rect.min.x + 4.0)) / (rect.width() - 8.0)).clamp(0.0, 1.0);
            *zoom_level = (lo + t * span).clamp(lo, 1.0);
        }
    }

    let cy = rect.center().y.round();
    let track_rect = Rect::from_min_size(
        Pos2::new(rect.min.x, cy - 1.0),
        Vec2::new(rect.width(), 2.0),
    );
    let track_alpha = if enabled { 31 } else { 15 };
    ui.painter().rect_filled(
        track_rect,
        CornerRadius::same(1),
        Color32::from_rgba_unmultiplied(255, 255, 255, track_alpha),
    );

    let frac = ((*zoom_level - lo) / span).clamp(0.0, 1.0);
    let knob_x = (rect.min.x + 4.0 + frac * (rect.width() - 8.0)).round();
    if knob_x > rect.min.x {
        let fill_col = if enabled {
            Color32::from_rgb(0xD4, 0xD4, 0xD4)
        } else {
            Color32::from_rgba_unmultiplied(0xD4, 0xD4, 0xD4, 102)
        };
        ui.painter().rect_filled(
            Rect::from_min_max(track_rect.min, Pos2::new(knob_x, track_rect.max.y)),
            CornerRadius::same(1),
            fill_col,
        );
    }
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let thumb_tint = if enabled {
        Color32::WHITE
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 102)
    };
    let thumb_rect = Rect::from_center_size(Pos2::new(knob_x, cy), Vec2::new(8.0, 12.0));
    ui.painter().image(thumb_tex.id(), thumb_rect, uv, thumb_tint);
}

/// Switches Timeline select tool (`A`/`B`/`[`/`]`).
/// CapCut 10.0 (`MainTimeLine.qml:1673`) keeps `Preview axis` independent (`!previewEnabled & cuttingEnabled`
/// shows `MainTimeLineCuttingAxis` when `Preview axis` is OFF, and `MainTimeLineAxis` when ON).
pub(super) fn set_timeline_select_tool(state: &mut EditorWorkspaceState, tool: TimelineSelectTool) {
    state.timeline.select_tool = tool;
}

/// CapCut 10.0 `MainTimeLineSegmentViewModel::clicked` in `Split (B)` (`Cutting`) mode
/// (`VECreator.dll` `0x1827cd68c..0x1827cdbd5`):
/// - While playing: does NOT split; shows white `VEToast` (`3.0s`) `"Video is being played. Couldn't click to split video."`.
/// - While paused: splits the clicked clip at cursor X WITHOUT moving playhead or altering unrelated selection.
pub(super) fn handle_split_mode_clip_click(
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    clip_id: u64,
    click_x: f32,
    origin_x: f32,
    px_per_sec: f32,
    now: f64,
) -> bool {
    if state.is_playing {
        ui_state.show_timeline_toast("Video is being played. Couldn't click to split video.", now);
        return false;
    }
    let split_t = f64::from((click_x - origin_x) / px_per_sec.max(MIN_TIMELINE_PX_PER_SEC)).max(0.0);
    if state.split_timeline_clip_at_time(clip_id, split_t) {
        ui_state.reset_player_cache();
        true
    } else {
        ui_state.show_timeline_toast("Couldn't split video at current position", now);
        false
    }
}

/// Handles `Main track magnet (P)` toggle with CapCut 10.0 locked-track guard & instant gap compaction.
pub(super) fn handle_toggle_main_track_magnet(
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    now: f64,
) {
    match state.toggle_main_track_magnet() {
        Ok(_) => ui_state.reset_player_cache(),
        Err(msg) => ui_state.show_toast(msg, now),
    }
}

/// Handles `Preview axis (S)` toggle with CapCut 10.0 Split-mode guard (`pc_in_mouse_split_mode`).
pub(super) fn handle_toggle_preview_axis(
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    now: f64,
) {
    if state.timeline.preview_axis && state.timeline.select_tool == TimelineSelectTool::Split {
        ui_state.show_toast("Couldn't turn off preview axis in mouse split mode", now);
        return;
    }
    state.timeline.preview_axis = !state.timeline.preview_axis;
    if !state.timeline.preview_axis {
        ui_state.preview_axis_hover_secs = None;
        ui_state.preview_axis_last_audio_secs = None;
        ui_state.timeline_preview_axis_suppressed = false;
        ui_state.timeline_preview_axis_last_pos = None;
        ui_state.media_preview_axis_hover = None;
        ui_state.media_preview_axis_suppressed = false;
        ui_state.media_preview_axis_last_pos = None;
        ui_state.media_preview_ended_by_hover = false;
        ui_state.media_thumb_was_hovered = false;
        ui_state.media_preview_still_key = None;
        ui_state.player_still_req_key = None;
        ui_state.audio_scrub_worker.clear();
        ui_state.timeline_still_key = None;
        ui_state.timeline_seek_dirty = true;
    }
}

/// Resolves CapCut stationary-cursor preview-axis suppression (`t34_04` / `t34_06` / `frame_049`):
/// after `Space` play/pause or direct playhead/card seek, the yellow preview axis stays hidden
/// while the pointer remains stationary (`< 1.0px`) and immediately re-activates on real motion.
#[must_use]
pub(super) fn resolve_preview_axis_suppression(
    suppressed: bool,
    last_pos: Option<Pos2>,
    cur_pos: Option<Pos2>,
) -> (bool, Option<Pos2>) {
    if !suppressed {
        return (false, cur_pos);
    }
    match (last_pos, cur_pos) {
        (Some(prev), Some(cur)) if cur.distance(prev) >= 1.0 => (false, Some(cur)),
        (None, Some(cur)) => (true, Some(cur)),
        (prev, _) => (true, prev),
    }
}

/// Snaps a trimmed clip edge (`raw_edge_secs`) within `TIMELINE_ADSORB_RADIUS_PX` (`6.0px`) to
/// `00:00`, the playhead, all other clip start/end edges across all tracks, and all timeline markers.
pub(super) fn snap_trim_edge_secs(
    clip_id: u64,
    raw_edge_secs: f64,
    origin_x: f32,
    px_per_sec: f32,
    state: &EditorWorkspaceState,
) -> (f64, Option<f32>) {
    if !state.timeline.auto_snapping {
        return (raw_edge_secs, None);
    }
    let pps = px_per_sec.max(MIN_TIMELINE_PX_PER_SEC);
    let thresh_secs = (f64::from(TIMELINE_ADSORB_RADIUS_PX) + 1e-4) / f64::from(pps);
    let mut best_dist = thresh_secs;
    let mut snapped = raw_edge_secs;
    let mut snap_x: Option<f32> = None;

    let mut consider = |cand: f64| {
        let d = (raw_edge_secs - cand).abs();
        if d <= best_dist {
            best_dist = d;
            snapped = cand.max(0.0);
            snap_x = Some((origin_x + (cand as f32) * pps).round());
        }
    };
    consider(0.0);
    consider(state.timeline_playhead_secs.max(0.0));
    for c in &state.timeline_clips {
        if c.id == clip_id {
            continue;
        }
        consider(c.start_secs);
        consider(c.end_secs());
    }
    for mt in state.marker_snap_candidates_near(raw_edge_secs, thresh_secs, Some(clip_id)) {
        consider(mt);
    }
    (snapped, snap_x)
}

/// CapCut `FusionUI.dll` (`LVColor.State_Warning_Default` = `#D4A500`) base warning gold.
pub(super) const PREVIEW_AXIS_COLOR: Color32 = Color32::from_rgb(0xD4, 0xA5, 0x00);

/// CapCut `MainTimeLineAxis::paint` (`VECreator.dll` `0x1829c4979..0x1829c4a11`) +
/// `MainTimeLine.qml:1773` (`width: 1.5`, `x: 0`, `QLineF(0, 0, 0, height)`):
/// the `1.5px` stroke centered at `x = 0.0` is clipped at the left edge `x = 0.0`, leaving
/// `x ∈ [0.0, 0.75]` — a crisp **1 physical pixel** hairline at **75% coverage (`alpha = 191`)**
/// of `#D4A500`, compositing to exact `#A9860A` (`169, 134, 10`) over `#262626`.
pub(super) const PREVIEW_AXIS_ALPHA: u8 = 191;

/// Vertical gap below Timeline toolbar divider (`RULER_TOP_MARGIN = 3px`, flush with ruler ticks)
/// and above horizontal scrollbar (`canvasBottomMargin 10 - scrollbar 6 - bottomMargin 2 = 2px`).
pub(super) const PREVIEW_AXIS_TOP_INSET: f32 = 3.0;
pub(super) const PREVIEW_AXIS_BOTTOM_GAP: f32 = 2.0;

#[must_use]
pub(super) fn preview_axis_stroke_color() -> Color32 {
    Color32::from_rgba_unmultiplied(
        PREVIEW_AXIS_COLOR.r(),
        PREVIEW_AXIS_COLOR.g(),
        PREVIEW_AXIS_COLOR.b(),
        PREVIEW_AXIS_ALPHA,
    )
}

/// Computes exact CapCut `MainTimeLineAxis` `(y_min, y_max)` spanning from the ruler tick top
/// (`playhead_top + 3px`) down to `2px` above the bottom horizontal scrollbar (`scrollbar_top - 2px`).
#[must_use]
pub(super) fn compute_preview_axis_y_bounds(playhead_top: f32, scrollbar_top: f32) -> (f32, f32) {
    let y_min = (playhead_top + PREVIEW_AXIS_TOP_INSET).round();
    let y_max = (scrollbar_top - PREVIEW_AXIS_BOTTOM_GAP).max(y_min).round();
    (y_min, y_max)
}

/// Computes the exact 1-physical-pixel rectangle for `MainTimeLineAxis::paint` snapped cleanly to
/// the physical pixel grid (`1.0 / ppp`) with zero adjacent-column bleed.
#[must_use]
pub(super) fn compute_preview_axis_hairline_rect(
    x: f32,
    y_min: f32,
    y_max: f32,
    ppp: f32,
) -> Rect {
    let scale = ppp.max(0.5);
    let px_w = 1.0 / scale;
    let x0 = (x * scale).round() / scale;
    let y0 = (y_min * scale).round() / scale;
    let y1 = (y_max * scale).round() / scale;
    Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x0 + px_w, y1.max(y0)))
}

pub(super) fn paint_preview_axis_line(
    painter: &egui::Painter,
    x: f32,
    y_min: f32,
    y_max: f32,
    ppp: f32,
    dashed: bool,
) {
    let col = preview_axis_stroke_color();
    let full = compute_preview_axis_hairline_rect(x, y_min, y_max, ppp);
    if !dashed {
        painter.rect_filled(full, CornerRadius::ZERO, col);
        return;
    }
    let mut y = full.min.y;
    let end_y = full.max.y;
    while y < end_y {
        let seg_h = (end_y - y).min(1.5);
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(full.min.x, y), Pos2::new(full.max.x, y + seg_h)),
            CornerRadius::ZERO,
            col,
        );
        y += 4.0; // `dashPattern: [1, 3]` -> 4px period
    }
}

/// CapCut 10.0 `MainTimeLineCuttingAxis::paint` (`VECreator.dll` `0x182a0c270..0x182a0c65c` +
/// `MainTimeLine.qml:1686-1693` + `FusionUI.dll` `Alpha20CY2` `#3300C1CD` & `State_Warning_Default` `#D4A500`):
/// computes the 3 vertical segments `(above_solid, clip_dashed, below_solid)`.
pub(super) fn cutting_axis_align_color() -> Color32 {
    Color32::from_rgba_unmultiplied(0x00, 0xC1, 0xCD, 0x33)
}
pub(super) const CUTTING_AXIS_CUT_COLOR: Color32 = Color32::from_rgb(0xD4, 0xA5, 0x00);

pub(super) fn compute_cutting_axis_segments(
    y_top: f32,
    y_bot: f32,
    clip_min_y: f32,
    clip_max_y: f32,
) -> (Option<(f32, f32)>, Option<(f32, f32)>, Option<(f32, f32)>) {
    let top_end = clip_min_y.clamp(y_top, y_bot);
    let bot_start = clip_max_y.clamp(y_top, y_bot);
    let above = (top_end > y_top).then_some((y_top, top_end));
    let dash_min = (clip_min_y + 3.0).max(y_top);
    let dash_max = (clip_max_y - 1.0).min(y_bot);
    let inside = (dash_max > dash_min).then_some((dash_min, dash_max));
    let below = (y_bot > bot_start).then_some((bot_start, y_bot));
    (above, inside, below)
}

pub(super) fn paint_cutting_axis_line(
    painter: &egui::Painter,
    x: f32,
    y_top: f32,
    y_bot: f32,
    clip_min_y: f32,
    clip_max_y: f32,
) {
    let (above, inside, below) = compute_cutting_axis_segments(y_top, y_bot, clip_min_y, clip_max_y);
    let left_x = (x - 1.0).round();
    if let Some((y0, y1)) = above {
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(left_x, y0), Pos2::new(left_x + 2.0, y1)),
            CornerRadius::ZERO,
            cutting_axis_align_color(),
        );
    }
    if let Some((y0, y1)) = inside {
        // Qt `width: 2`, `dashPattern: [1, 2]` -> `2px` dash + `4px` gap (`6px` period) in `#D4A500`.
        let mut y = y0.floor();
        while y < y1 {
            let seg_h = (y1 - y).min(2.0);
            painter.rect_filled(
                Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(2.0, seg_h)),
                CornerRadius::ZERO,
                CUTTING_AXIS_CUT_COLOR,
            );
            y += 6.0;
        }
    }
    if let Some((y0, y1)) = below {
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(left_x, y0), Pos2::new(left_x + 2.0, y1)),
            CornerRadius::ZERO,
            cutting_axis_align_color(),
        );
    }
}

/// CapCut 10.0 `VEToast.qml` (`VECreator.dll @ 0x9304d50` + `FusionUI.dll @ 0x18003a021`):
/// - `font`: `LVFont.OverlineRegular10` (`CaptionRegular` = `10.0px`, Regular `400`)
/// - `color`: `LVColor.Transparency_Black_100` (`#000000`) on `LVColor.Transparency_White_100` (`#FFFFFF`)
/// - `width`: `contentWidth + 32` (`16px` left + `16px` right, matching `269×28` for `"Clip is more than 2 hours. Split and recognize again"`)
/// - `height`: `contentHeight(12) + 16 = 28px`, `radius = height / 2 = 14px`
/// - `DropShadow`: `offset (0, 2)`, `radius = 7`, `color = LVColor.Alpha50B` (`rgba(0,0,0,128)`)
/// - `PathAnimation` + `PropertyAnimation`: `300ms` linear fade-in + `77px` slide-down (`toastY - 80 -> toastY - 3`), `200ms` linear fade-out.
pub(super) const TIMELINE_WHITE_TOAST_DURATION_SECS: f64 = 3.0;
pub(super) const TIMELINE_WHITE_TOAST_FONT_SIZE: f32 = 10.0;
pub(super) const TIMELINE_WHITE_TOAST_LR_MARGIN: f32 = 16.0;
pub(super) const TIMELINE_WHITE_TOAST_HEIGHT: f32 = 28.0;
pub(super) const TIMELINE_WHITE_TOAST_RADIUS: u8 = 14;
pub(super) const TIMELINE_WHITE_TOAST_Y_OFFSET: f32 = 44.0;
pub(super) const TIMELINE_WHITE_TOAST_APPEAR_SECS: f64 = 0.30;
pub(super) const TIMELINE_WHITE_TOAST_DISAPPEAR_SECS: f64 = 0.20;
pub(super) const TIMELINE_WHITE_TOAST_PATH_SLIDE_PX: f32 = 77.0;

/// Computes exact CapCut 10.0 `VEToast.qml` `(rect, alpha_f)` for a given measured `text_w` and `elapsed`.
#[must_use]
pub(super) fn compute_timeline_white_toast_geometry(
    timeline_rect: Rect,
    ruler_top_y: f32,
    text_w: f32,
    elapsed: f64,
) -> (Rect, f32) {
    let e = elapsed.max(0.0);
    let alpha_f = if e < TIMELINE_WHITE_TOAST_APPEAR_SECS {
        (e / TIMELINE_WHITE_TOAST_APPEAR_SECS) as f32
    } else if e > TIMELINE_WHITE_TOAST_DURATION_SECS - TIMELINE_WHITE_TOAST_DISAPPEAR_SECS {
        ((TIMELINE_WHITE_TOAST_DURATION_SECS - e) / TIMELINE_WHITE_TOAST_DISAPPEAR_SECS) as f32
    } else {
        1.0
    }
    .clamp(0.0, 1.0);
    let appear_t = (e / TIMELINE_WHITE_TOAST_APPEAR_SECS).clamp(0.0, 1.0) as f32;
    let slide_offset = -TIMELINE_WHITE_TOAST_PATH_SLIDE_PX * (1.0 - appear_t);

    let pill_w = (text_w + TIMELINE_WHITE_TOAST_LR_MARGIN * 2.0)
        .round()
        .clamp(48.0, (timeline_rect.width() - 16.0).max(48.0));
    let pill_h = TIMELINE_WHITE_TOAST_HEIGHT;
    let toast_min_x = (timeline_rect.center().x - pill_w * 0.5)
        .clamp(
            timeline_rect.min.x + 8.0,
            (timeline_rect.max.x - pill_w - 8.0).max(timeline_rect.min.x + 8.0),
        )
        .round();
    let toast_min_y = (ruler_top_y + TIMELINE_WHITE_TOAST_Y_OFFSET + slide_offset).round();
    let rect = Rect::from_min_size(Pos2::new(toast_min_x, toast_min_y), Vec2::new(pill_w, pill_h));
    (rect, alpha_f)
}

pub(super) fn show_timeline_white_toast(
    ui: &egui::Ui,
    timeline_rect: Rect,
    ruler_top_y: f32,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let now = ui.input(|i| i.time);
    let Some((ref msg, started)) = ui_state.timeline_toast else {
        return;
    };
    let elapsed = (now - started).max(0.0);
    if elapsed >= TIMELINE_WHITE_TOAST_DURATION_SECS {
        ui_state.timeline_toast = None;
        return;
    }
    ui.ctx().request_repaint();
    let tw = cleartype_text.measure_width(
        ui,
        msg,
        TIMELINE_WHITE_TOAST_FONT_SIZE,
        CtWeight::Regular,
        Color32::BLACK,
        Color32::WHITE,
    );
    let (rect, alpha_f) =
        compute_timeline_white_toast_geometry(timeline_rect, ruler_top_y, tw, elapsed);
    let alpha_u8 = (alpha_f * 255.0).round() as u8;
    let bg = Color32::from_rgba_unmultiplied(255, 255, 255, alpha_u8);
    let corner = CornerRadius::same(TIMELINE_WHITE_TOAST_RADIUS);
    egui::Area::new(egui::Id::NULL.with("ed_tl_ve_white_toast"))
        .order(egui::Order::Tooltip)
        .fixed_pos(rect.min)
        .interactable(false)
        .show(ui.ctx(), |ui| {
            let (tr, _) = ui.allocate_exact_size(rect.size(), Sense::hover());
            let shadow = egui::Shadow {
                offset: [0, 2],
                blur: 7,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, (128.0 * alpha_f).round() as u8),
            };
            ui.painter().add(shadow.as_shape(tr, corner));
            ui.painter().rect_filled(tr, corner, bg);
            cleartype_text.paint_center_w_alpha(
                ui,
                tr.center().round(),
                msg,
                TIMELINE_WHITE_TOAST_FONT_SIZE,
                CtWeight::Regular,
                Color32::BLACK,
                Color32::WHITE,
                alpha_u8,
            );
        });
}

/// Compact popup for `Linkage` chevron (`MainTimeLineToolBar.qml:991` `customLinkageMenu` ->
/// `LVPopupMenu.qml`, measured `182×36`, `r=8`, `28px` row, `22px` left text inset).
pub(super) fn show_linkage_menu_popup(
    ui: &egui::Ui,
    anchor: Rect,
    state: &EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let popup_size = Vec2::new(182.0, 36.0);
    let popup_pos = Pos2::new(anchor.min.x.round(), (anchor.max.y + 4.0).round());
    let popup_rect = Rect::from_min_size(popup_pos, popup_size);
    let mut close = false;

    egui::Area::new(egui::Id::NULL.with("ed_tl_linkage_popup"))
        .order(egui::Order::Foreground)
        .fixed_pos(popup_pos)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(popup_size, Sense::hover());
            let menu_bg = Color32::from_rgb(0x30, 0x30, 0x30);
            paint_lv_menu_surface(ui.painter(), rect, 8);
            let row = Rect::from_min_size(
                Pos2::new(rect.min.x + 4.0, rect.min.y + 4.0),
                Vec2::new(rect.width() - 8.0, 28.0),
            );
            let resp = ui.interact(row, egui::Id::NULL.with("ed_tl_link_settings"), Sense::click());
            let rbg = if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                let h = Color32::from_rgb(0x48, 0x48, 0x4A);
                ui.painter().rect_filled(row, CornerRadius::same(4), h);
                h
            } else {
                menu_bg
            };
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(rect.min.x + 22.0, row.center().y.round()),
                "Linkage settings",
                11.5,
                CtWeight::Regular,
                rgb(EditorPalette::TEXT_PRIMARY),
                rbg,
            );
            if resp.clicked() {
                ui_state.linkage_dialog_draft = Some(state.timeline.linkage_settings);
                ui_state.linkage_dialog_open = true;
                close = true;
            }
        });

    if ui.input(|i| i.pointer.interact_pos().is_some_and(|p| popup_rect.contains(p))) {
        ui_state.media_click_over_popup = true;
    }
    let clicked_out = ui.input(|i| {
        i.pointer.primary_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !popup_rect.contains(p) && !anchor.contains(p))
    });
    if close || clicked_out || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui_state.linkage_menu_open = false;
    }
}

/// Compact popup for `Preview axis` chevron (`MainTimeLineToolBar.qml` `previewAxisMenu`).
pub(super) fn show_preview_axis_menu_popup(
    ui: &egui::Ui,
    anchor: Rect,
    preview_axis_enabled: bool,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    now: f64,
) {
    let popup_size = Vec2::new(191.0, 64.0);
    let popup_pos = Pos2::new(anchor.min.x.round(), (anchor.max.y + 4.0).round());
    let popup_rect = Rect::from_min_size(popup_pos, popup_size);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let mut close = false;

    egui::Area::new(egui::Id::NULL.with("ed_tl_preview_popup"))
        .order(egui::Order::Foreground)
        .fixed_pos(popup_pos)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(popup_size, Sense::hover());
            let menu_bg = Color32::from_rgb(0x30, 0x30, 0x30);
            paint_lv_menu_surface(ui.painter(), rect, 8);
            let items = [
                ("Preview video and audio", true),
                ("Preview video only", false),
            ];
            for (idx, (label, video_and_audio)) in items.into_iter().enumerate() {
                let row = Rect::from_min_size(
                    Pos2::new(rect.min.x + 4.0, rect.min.y + 4.0 + (idx as f32) * 28.0),
                    Vec2::new(rect.width() - 8.0, 28.0),
                );
                let resp = ui.interact(
                    row,
                    egui::Id::NULL.with(("ed_tl_prev_opt", idx)),
                    if preview_axis_enabled { Sense::click() } else { Sense::hover() },
                );
                let active = ui_state.preview_video_and_audio == video_and_audio;
                let rbg = if resp.hovered() && preview_axis_enabled {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    let h = Color32::from_rgb(0x48, 0x48, 0x4A);
                    ui.painter().rect_filled(row, CornerRadius::same(4), h);
                    h
                } else {
                    menu_bg
                };
                if active {
                    let check_tint = if preview_axis_enabled {
                        Color32::WHITE
                    } else {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 110)
                    };
                    ui.painter().image(
                        editor_icons.menu_check_cyan.id(),
                        Rect::from_center_size(Pos2::new(row.min.x + 15.0, row.center().y.round()), Vec2::splat(28.0)),
                        uv,
                        check_tint,
                    );
                }
                let text_fg = if preview_axis_enabled {
                    rgb(EditorPalette::TEXT_PRIMARY)
                } else {
                    Color32::from_rgb(0x68, 0x68, 0x6C)
                };
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(row.min.x + 30.0, row.center().y.round()),
                    label,
                    11.5,
                    CtWeight::Regular,
                    text_fg,
                    rbg,
                );
                if resp.clicked() && preview_axis_enabled {
                    ui_state.preview_video_and_audio = video_and_audio;
                    if !video_and_audio {
                        ui_state.audio_scrub_worker.clear();
                    }
                    ui_state.show_toast(label, now);
                    close = true;
                }
            }
        });

    if ui.input(|i| i.pointer.interact_pos().is_some_and(|p| popup_rect.contains(p))) {
        ui_state.media_click_over_popup = true;
    }
    let clicked_out = ui.input(|i| {
        i.pointer.primary_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !popup_rect.contains(p) && !anchor.contains(p))
    });
    if close || clicked_out || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui_state.preview_axis_menu_open = false;
    }
}
