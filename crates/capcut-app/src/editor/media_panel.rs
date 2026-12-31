use super::*;

/// Exact CapCut Desktop REA constants for Media Bin List / Filmstrip View
/// (`VECreator.dll` `VECConstKeys::kResourceFrameWidth` `0x1811c7c10` = `50.0`,
/// `VECConstKeys::kResourceFrameHeight` `0x1811c7f80` = `46.0`, `LocalMediaImport2.qml:864`
/// `itemRowSpacing: 32`, and CapCut 10.0 live pixel measurement `r = 8px`).
pub(super) const MEDIA_LIST_TILE_W: f32 = 50.0;
pub(super) const MEDIA_LIST_CARD_H: f32 = 46.0;
pub(super) const MEDIA_LIST_CARD_RADIUS: u8 = 8;
pub(super) const MEDIA_LIST_ROW_GAP: f32 = 14.0;

/// Exact CapCut Desktop REA constants for Media Bin Audio cards (`AudioInfoView.qml:20-26` +
/// `FusionUI.dll` `LVColor.Track_Steel` = `#0E3058`, `LVColor.Track_SteelV` = `#0E81B3`) rendered
/// via `SoundWaveRenderer` (`VECreator.dll` `0x181eba29f–0x181eba39a`, `1px` bar + `1px` gap,
/// `#F08A34` amber-orange `-6..-2 dBFS`, `#EA3223` red `-2..+2 dBFS`).
pub(super) const MEDIA_AUDIO_WAVE_BG: Color32 = Color32::from_rgb(0x0E, 0x30, 0x58);
pub(super) const MEDIA_AUDIO_WAVE_BAR: Color32 = Color32::from_rgb(0x0E, 0x81, 0xB3);

/// Exact CapCut Desktop REA constants for `filterModeOptionMenu` & `SortMenu` (`LocalMediaImport2.qml:2003-2147`,
/// `FusionUI.dll` `Fill_Background_Level4` `#303030`, `White0A` over `#303030` = `#404040`, `Black1` `#1B1B1C`).
pub(super) const MEDIA_FILTER_POPUP_W: f32 = 104.0;
pub(super) const MEDIA_FILTER_POPUP_ROW_H: f32 = 28.0;
pub(super) const MEDIA_FILTER_POPUP_ROW_GAP: f32 = 4.0;
pub(super) const MEDIA_POPUP_HOVER_BG: Color32 = Color32::from_rgb(0x40, 0x40, 0x40);
pub(super) const MEDIA_POPUP_PRESS_BG: Color32 = Color32::from_rgb(0x1B, 0x1B, 0x1C);

/// Maps Media bin filter index (`0=All, 1=Video, 2=Audio, 3=Image`) to `Option<MediaAssetKind>`.
#[must_use]
pub(super) fn media_filter_kind_to_asset_kind(filter_kind: usize) -> Option<MediaAssetKind> {
    match filter_kind {
        1 => Some(MediaAssetKind::Video),
        2 => Some(MediaAssetKind::Audio),
        3 => Some(MediaAssetKind::Photo),
        _ => None,
    }
}

/// CapCut `LocalMediaImport2.qml:1761-1772` empty-state copy when a filter or search has 0 results.
#[must_use]
pub(super) fn media_empty_filter_label(filter_kind: usize, has_query: bool) -> &'static str {
    if has_query {
        return "No results";
    }
    match filter_kind {
        1 => "No videos found",
        2 => "No audio found",
        3 => "No photos found",
        _ => "No matching media",
    }
}

/// Computes exact CapCut `LocalMediaImport2.qml:2003-2019` `filterModeOptionMenu` popup rect (`104×136`).
#[must_use]
pub(super) fn compute_media_filter_popup_rect(filter_rect: Rect) -> Rect {
    let pop_h = 12.0 + 4.0 * MEDIA_FILTER_POPUP_ROW_H + 3.0 * MEDIA_FILTER_POPUP_ROW_GAP;
    let pop_pos = Pos2::new(
        (filter_rect.max.x - MEDIA_FILTER_POPUP_W + 10.0).round(),
        (filter_rect.max.y + 8.0).round(),
    );
    Rect::from_min_size(pop_pos, Vec2::new(MEDIA_FILTER_POPUP_W, pop_h))
}

/// CapCut 10.0 `LocalMediaImport2.qml:1863-1892` + `VECreator.dll` `0x1866d1ba0`
/// `SortMenu` constants (`204×242`, `listItemHeight: 28`, `spacing: 4`, `padding: 6`).
pub(super) const MEDIA_SORT_POPUP_W: f32 = 204.0;
pub(super) const MEDIA_SORT_FIELD_LABELS: [&str; 5] = [
    "Time imported",
    "Time created",
    "Name",
    "Type",
    "Duration",
];

/// Returns CapCut 10.0's dynamic `(top_option_label, bottom_option_label)` pair for the
/// selected Media sort field (`VECreator.dll` `0x1866d1ba0..0x1866d2200`):
/// - `0` (`Time imported`) / `1` (`Time created`): `("Latest to earliest", "Earliest to latest")`
/// - `2` (`Name`): `("A-Z", "Z-A")`
/// - `3` (`Type`): `("Sounds first, then videos", "Videos first, then sounds")`
/// - `4` (`Duration`): `("Shortest to longest", "Longest to shortest")`
#[must_use]
pub(super) fn media_sort_direction_labels(sort_field: usize) -> (&'static str, &'static str) {
    match sort_field {
        0 | 1 => ("Latest to earliest", "Earliest to latest"),
        2 => ("A-Z", "Z-A"),
        3 => ("Sounds first, then videos", "Videos first, then sounds"),
        4 => ("Shortest to longest", "Longest to shortest"),
        _ => ("Latest to earliest", "Earliest to latest"),
    }
}

/// Exact CapCut 10.0 `VECreator.dll` `0x1820705f0` `Type` sort rank:
/// `Audio = 1`, `Photo = 2`, `Video = 4`.
#[must_use]
pub(super) fn media_sort_type_rank(kind: MediaAssetKind) -> u8 {
    match kind {
        MediaAssetKind::Audio => 1,
        MediaAssetKind::Photo => 2,
        MediaAssetKind::Video => 4,
    }
}

/// Exact CapCut 10.0 `VECreator.dll` `0x182076470` `Duration` sort value in microseconds:
/// static Photos return `0` (`xor eax, eax` at `0x182076499`); Video and Audio use actual duration.
#[must_use]
pub(super) fn media_sort_duration_us(asset: &ImportedMediaAsset) -> u64 {
    if asset.kind == MediaAssetKind::Photo {
        0
    } else {
        (asset.duration_secs.max(0.0) * 1_000_000.0).round() as u64
    }
}

/// Natural numeric filename comparator matching CapCut 10.0 `QCollator::setNumericMode(true)`
/// (`VECreator.dll` `0x18206f5f5..0x18206f6b3`): compares ASCII digit runs by numeric magnitude
/// and non-digit characters case-insensitively (with exact-case tie-break).
#[must_use]
pub(super) fn natural_compare_media_names(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let (mut i, mut j) = (0_usize, 0_usize);
    while i < ab.len() && j < bb.len() {
        let ca = ab[i];
        let cb = bb[j];
        if ca.is_ascii_digit() && cb.is_ascii_digit() {
            let i0 = i;
            while i < ab.len() && ab[i].is_ascii_digit() {
                i += 1;
            }
            let j0 = j;
            while j < bb.len() && bb[j].is_ascii_digit() {
                j += 1;
            }
            let na = &ab[i0..i];
            let nb = &bb[j0..j];
            let trim_a = na.iter().position(|&c| c != b'0').map_or(&b""[..], |p| &na[p..]);
            let trim_b = nb.iter().position(|&c| c != b'0').map_or(&b""[..], |p| &nb[p..]);
            let ord = trim_a
                .len()
                .cmp(&trim_b.len())
                .then_with(|| trim_a.cmp(trim_b))
                .then_with(|| na.len().cmp(&nb.len()));
            if ord != Ordering::Equal {
                return ord;
            }
        } else {
            let la = ca.to_ascii_lowercase();
            let lb = cb.to_ascii_lowercase();
            if la != lb {
                return la.cmp(&lb);
            }
            i += 1;
            j += 1;
        }
    }
    ab.len().cmp(&bb.len()).then_with(|| a.cmp(b))
}

/// Exact CapCut 10.0 `VECreator.dll` `0x18206f430..0x18206f724` Media bin comparator.
/// `top_order == true` selects the top direction row (`Latest to earliest`, `A-Z`,
/// `Sounds first, then videos`, `Shortest to longest`); `top_order == false` selects the bottom
/// direction row (`Earliest to latest`, `Z-A`, `Videos first, then sounds`, `Longest to shortest`).
/// Ties on any field fall back to `import_time` (`id`) in the same `top_order` (`0x18206f4c2`).
#[must_use]
pub(super) fn compare_media_assets_capcut(
    a: &ImportedMediaAsset,
    b: &ImportedMediaAsset,
    sort_field: usize,
    top_order: bool,
) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let import_tie = if top_order {
        b.id.cmp(&a.id)
    } else {
        a.id.cmp(&b.id)
    };
    let primary = match sort_field {
        // 0: Time imported (`0x18206f6e1`)
        0 => import_tie,
        // 1: Time created (`0x18206f6b5`)
        1 => {
            if top_order {
                b.created_at_unix_ms.cmp(&a.created_at_unix_ms)
            } else {
                a.created_at_unix_ms.cmp(&b.created_at_unix_ms)
            }
        }
        // 2: Name (`0x18206f5a1`: `QCollator` numeric mode, `A-Z` when `top_order`, `Z-A` when `!top_order`)
        2 => {
            if a.file_name == b.file_name {
                Ordering::Equal
            } else {
                let cmp = natural_compare_media_names(&a.file_name, &b.file_name);
                if top_order { cmp } else { cmp.reverse() }
            }
        }
        // 3: Type (`0x18206f504` + `0x1820705f0`: Audio=1, Photo=2, Video=4)
        3 => {
            let ra = media_sort_type_rank(a.kind);
            let rb = media_sort_type_rank(b.kind);
            if top_order { ra.cmp(&rb) } else { rb.cmp(&ra) }
        }
        // 4: Duration (`0x18206f557` + `0x182076470`: Photo=0, Video/Audio=duration_us)
        4 => {
            let da = media_sort_duration_us(a);
            let db = media_sort_duration_us(b);
            if top_order { da.cmp(&db) } else { db.cmp(&da) }
        }
        _ => import_tie,
    };
    primary.then(import_tie)
}

/// Computes exact CapCut 10.0 `LocalMediaImport2.qml:1863-1892` `SortMenu` popup rect (`204×242`),
/// right-aligned to `rightFunctionBar.right` (`topMargin: 8`).
#[must_use]
pub(super) fn compute_media_sort_popup_rect(sort_btn_rect: Rect, content_rect: Rect) -> Rect {
    let pop_w = MEDIA_SORT_POPUP_W;
    let row_h = MEDIA_FILTER_POPUP_ROW_H;
    let row_gap = MEDIA_FILTER_POPUP_ROW_GAP;
    let pop_h = 22.0 + 7.0 * (row_h + row_gap) - row_gap;
    let pop_pos = Pos2::new(
        (sort_btn_rect.max.x - pop_w + 52.0)
            .clamp(
                content_rect.min.x + 4.0,
                (content_rect.max.x - pop_w - 8.0).max(content_rect.min.x + 4.0),
            )
            .round(),
        (sort_btn_rect.max.y + 8.0).round(),
    );
    Rect::from_min_size(pop_pos, Vec2::new(pop_w, pop_h))
}

/// Computes the window-max PCM peak across the `2px` bar column `[dx .. dx + 2]` spanning a
/// Media bin Audio card of width `width`, matching CapCut `SoundWaveRenderer` envelope folding.
#[must_use]
pub(super) fn compute_media_audio_waveform_bar_peak(peaks: &[f32], dx: f32, width: f32) -> f32 {
    if peaks.is_empty() || width <= 0.0 {
        return 0.0;
    }
    let w = width.max(1.0);
    let f0 = (dx / w).clamp(0.0, 0.999999);
    let f1 = ((dx + 2.0) / w).clamp(f0, 1.0);
    let pi0 = ((f0 * peaks.len() as f32).floor() as usize).min(peaks.len() - 1);
    let pi_end = ((f1 * peaks.len() as f32).floor() as usize)
        .max(pi0 + 1)
        .min(peaks.len());
    let mut raw_peak = peaks[pi0];
    for &p in &peaks[(pi0 + 1)..pi_end] {
        if p > raw_peak {
            raw_peak = p;
        }
    }
    raw_peak
}

/// Paints a CapCut `AudioInfoView.qml` full-bleed `SoundWaveRenderer` card (`#0E3058` `Track_Steel`
/// fill + `1px` bar / `1px` gap `#0E81B3` `Track_SteelV` / `#F08A34` amber-orange / `#EA3223` red
/// dBFS zones) in both Grid (`120×80`) and List (`full_w × 46`) views, masked to `thumb_radius`.
fn paint_media_audio_waveform_card(
    painter: &egui::Painter,
    thumb_rect: Rect,
    thumb_radius: u8,
    panel_bg: Color32,
    peaks: Option<&[f32]>,
) {
    painter.rect_filled(thumb_rect, CornerRadius::same(thumb_radius), MEDIA_AUDIO_WAVE_BG);
    if let Some(peaks) = peaks.filter(|p| !p.is_empty()) {
        let base_y = thumb_rect.max.y.round();
        let strip_h = (base_y - thumb_rect.min.y.round()).max(1.0);
        let width = thumb_rect.width().max(1.0);
        let dx_end = (width - 1.0).max(0.0);
        let mut dx = 1.0_f32;
        let mut wave_mesh = egui::Mesh::default();
        while dx < dx_end {
            let raw_peak = compute_media_audio_waveform_bar_peak(peaks, dx, width);
            let (base_h, orange_h, red_h) = compute_waveform_bar_zones(raw_peak, strip_h);
            let x = (thumb_rect.min.x + dx).round();
            if base_h >= 1.0 {
                let y_top = base_y - base_h;
                push_crisp_quad(
                    &mut wave_mesh,
                    Rect::from_min_max(Pos2::new(x, y_top), Pos2::new(x + 1.0, base_y)),
                    MEDIA_AUDIO_WAVE_BAR,
                );
            }
            if orange_h >= 1.0 {
                let y_bot = base_y - base_h;
                let y_top = y_bot - orange_h;
                push_crisp_quad(
                    &mut wave_mesh,
                    Rect::from_min_max(Pos2::new(x, y_top), Pos2::new(x + 1.0, y_bot)),
                    WAVE_BAR_WARN_ORANGE,
                );
            }
            if red_h >= 1.0 {
                let y_bot = base_y - base_h - orange_h;
                let y_top = y_bot - red_h;
                push_crisp_quad(
                    &mut wave_mesh,
                    Rect::from_min_max(Pos2::new(x, y_top), Pos2::new(x + 1.0, y_bot)),
                    WAVE_BAR_CLIP_RED,
                );
            }
            dx += 2.0;
        }
        if !wave_mesh.is_empty() {
            painter.add(egui::Shape::mesh(wave_mesh));
            paint_rounded_corner_spandrel_mask(painter, thumb_rect, thumb_radius as f32, panel_bg);
        }
    }
}

/// Computes exact CapCut `MediaInfoViewModel::refreshFrameItems` (`VECreator.dll` `0x18204c2e4..0x18204c4a8`)
/// tile rectangles and `PreserveAspectCrop` UVs across a horizontal Media List filmstrip card:
/// - `tile_count = ceil(width / 50.0)`
/// - Tile `i` spans `[min.x + i * 50, min(min.x + (i+1) * 50, max.x)] × [min.y, max.y]`
/// - Samples source tile index linearly across `[0..sheet_tiles)` using `t_frac = (i * 50) / width`
///   (`step_us = (50 / width) * duration_us`), center-cropping each tile to `50:46` and trimming the
///   right UV edge on the trailing partial tile so it clips cleanly without horizontal squishing.
#[must_use]
pub(super) fn compute_media_list_filmstrip_tiles(
    thumb_rect: Rect,
    sheet_tiles: usize,
    tile_src_aspect: f32,
) -> Vec<(Rect, Rect)> {
    let w = thumb_rect.width().max(1.0);
    let h = thumb_rect.height().max(1.0);
    let count = (w / MEDIA_LIST_TILE_W).ceil().max(1.0) as usize;
    let src_tiles = sheet_tiles.max(1);
    let u_slot = 1.0 / (src_tiles as f32);
    let target_aspect = MEDIA_LIST_TILE_W / h;
    let src_aspect = tile_src_aspect.max(0.05);

    let (u_margin, keep_u, v0, v1) = if src_aspect > target_aspect {
        let ku = (target_aspect / src_aspect).clamp(0.01, 1.0);
        ((1.0 - ku) * 0.5, ku, 0.0_f32, 1.0_f32)
    } else {
        let kv = (src_aspect / target_aspect).clamp(0.01, 1.0);
        let vm = (1.0 - kv) * 0.5;
        (0.0_f32, 1.0_f32, vm, 1.0 - vm)
    };

    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let x0 = thumb_rect.min.x + (i as f32) * MEDIA_LIST_TILE_W;
        let x1 = (x0 + MEDIA_LIST_TILE_W).min(thumb_rect.max.x);
        if x1 <= x0 + 0.05 {
            break;
        }
        let tile_rect = Rect::from_min_max(
            Pos2::new(x0, thumb_rect.min.y),
            Pos2::new(x1, thumb_rect.max.y),
        );
        let vis_frac = (tile_rect.width() / MEDIA_LIST_TILE_W).clamp(0.0, 1.0);
        let t_frac = (((i as f32) * MEDIA_LIST_TILE_W) / w).clamp(0.0, 0.9999);
        let src_idx = ((t_frac * (src_tiles as f32)).floor() as usize).min(src_tiles - 1);
        let u0 = (src_idx as f32) * u_slot + u_margin * u_slot;
        let u1 = u0 + keep_u * vis_frac * u_slot;
        out.push((tile_rect, Rect::from_min_max(Pos2::new(u0, v0), Pos2::new(u1, v1))));
    }
    out
}

/// Masks the 4 outer corner spandrels outside a rounded rectangle of `radius` with `mask_color`,
/// matching CapCut `MediaInfoView.qml:358` `OpacityMask { radius: 8 }` so multi-tile filmstrips
/// always have smooth `r = 8` rounded corners even when the trailing partial tile is narrower than `r`.
pub(super) fn paint_rounded_corner_spandrel_mask(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    mask_color: Color32,
) {
    let r = radius.min(rect.width() * 0.5).min(rect.height() * 0.5);
    if r <= 0.5 {
        return;
    }
    const SEGS: usize = 12;
    let mut mesh = egui::Mesh::default();
    let corners = [
        // (outer_corner, arc_center, start_angle, end_angle)
        (
            Pos2::new(rect.min.x - 0.5, rect.min.y - 0.5),
            Pos2::new(rect.min.x + r, rect.min.y + r),
            std::f32::consts::PI,
            std::f32::consts::FRAC_PI_2 * 3.0,
        ),
        (
            Pos2::new(rect.max.x + 0.5, rect.min.y - 0.5),
            Pos2::new(rect.max.x - r, rect.min.y + r),
            std::f32::consts::FRAC_PI_2 * 3.0,
            std::f32::consts::TAU,
        ),
        (
            Pos2::new(rect.max.x + 0.5, rect.max.y + 0.5),
            Pos2::new(rect.max.x - r, rect.max.y - r),
            0.0,
            std::f32::consts::FRAC_PI_2,
        ),
        (
            Pos2::new(rect.min.x - 0.5, rect.max.y + 0.5),
            Pos2::new(rect.min.x + r, rect.max.y - r),
            std::f32::consts::FRAC_PI_2,
            std::f32::consts::PI,
        ),
    ];
    for (corner, center, a0, a1) in corners {
        let base_idx = mesh.vertices.len() as u32;
        mesh.colored_vertex(corner, mask_color);
        for s in 0..=SEGS {
            let t = (s as f32) / (SEGS as f32);
            let a = a0 + (a1 - a0) * t;
            let p = Pos2::new(center.x + a.cos() * r, center.y + a.sin() * r);
            mesh.colored_vertex(p, mask_color);
        }
        for s in 0..SEGS {
            mesh.add_triangle(base_idx, base_idx + 1 + s as u32, base_idx + 2 + s as u32);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Pure CapCut 9.9 REA classification of whether a pointer press clears the Media bin selection
/// (`VECollectionView.qml:217`, `LocalMediaImport2.qml:1843-1857,3214`, `MainTimeLine.qml:690`,
/// `VECreator.dll` `ResourceGlobalSelect::unselectResources` `0x2487940`).
///
/// - **Deselects**: blank area of the Media grid (left or right click outside cards/handles),
///   blank gap in the Media toolbar between `[Record]` and `[Search]`, and left-click in Timeline.
/// - **Keeps selection**: `Details` panel (`DraftInspectorProjectConfig.qml`), `Player` panel,
///   Title Bar, Media toolbar buttons, `AI clipper` bar, Media card/handles, left tree empty space,
///   and any floating popup/dialog (`Menu`, `Layout`, `Import`, `Sort`, `Filter`, `Modify`, `EditPilot`).
#[allow(clippy::too_many_arguments)]
pub(super) fn classify_media_deselect_click(
    pos: Pos2,
    is_primary: bool,
    is_secondary: bool,
    media_grid_rect: Rect,
    media_toolbar_gap: Rect,
    timeline_rect: Rect,
    hit_any_media_card: bool,
    over_floating_popup: bool,
) -> bool {
    if over_floating_popup || (!is_primary && !is_secondary) {
        return false;
    }
    if media_grid_rect.contains(pos) && !hit_any_media_card {
        return true;
    }
    if is_primary && media_toolbar_gap.is_positive() && media_toolbar_gap.contains(pos) {
        return true;
    }
    if is_primary && timeline_rect.contains(pos) {
        return true;
    }
    false
}

/// CapCut 9.9 REA-verified Media card click/drag outcome
/// (`VEDataItem.qml` + `ResourceInfoView.qml` L622-630 + `MediaInfoViewModel::checkPreviewClicked`
/// `0x1820407a0` + `MediaInfoViewModel::clicked` `0x1820413e0` -> `vtable[0x288]` `0x18203d5c0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum MediaCardClickOutcome {
    /// Unselected card clicked (`MediaInfoViewModel::clicked` `0x1820413e0`):
    /// - When `Preview axis (S)` is ON (`0x182041403..0x182041455`): copies the hovered/clicked X
    ///   ratio into `progressData` (white `playLine`), selects the card, and stays **paused** (`auto_play: false`)
    ///   so the user can scrub or press `Space` from that exact timestamp (`rec_1797244791`).
    /// - When `Preview axis (S)` is OFF (`0x18204140e -> 0x18203d5c0`): selects the card, seeks to
    ///   `in_ratio` (`0.0` if untrimmed), and auto-plays (`auto_play: !is_photo`).
    SelectAndAutoPlay { target_secs: f64, auto_play: bool },
    /// Already-selected card clicked inside thumbnail: `checkPreviewClicked` seeks to clicked `x`,
    /// resets rough-cut range to `(0.0, 1.0)` if clicked outside `[in_ratio, out_ratio]`
    /// (`checkInRoughCut` `0x182040cb0`), and preserves playing state (`abtest_auto_play_enable_for_seek`).
    SeekSelected {
        target_secs: f64,
        reset_trim: bool,
        keep_playing: bool,
    },
    /// Already-selected card (or trim handle) dragged across thumbnail to scrub playhead.
    ScrubSelected { target_secs: f64, immediate: bool },
}

#[allow(clippy::too_many_arguments)]
pub(super) fn resolve_media_card_interaction(
    was_selected: bool,
    was_playing: bool,
    is_photo: bool,
    preview_axis_enabled: bool,
    duration_secs: f64,
    in_ratio: f32,
    out_ratio: f32,
    thumb_rect: Rect,
    pointer_pos: Option<Pos2>,
    clicked: bool,
    dragged: bool,
    drag_stopped: bool,
) -> Option<MediaCardClickOutcome> {
    if !was_selected {
        if clicked {
            if pointer_pos.is_some_and(|p| !thumb_rect.contains(p)) {
                return None;
            }
            if is_photo {
                return Some(MediaCardClickOutcome::SelectAndAutoPlay {
                    target_secs: 0.0,
                    auto_play: false,
                });
            }
            if preview_axis_enabled {
                let raw_ratio = pointer_pos
                    .filter(|p| thumb_rect.contains(*p))
                    .map_or(in_ratio.clamp(0.0, 1.0), |p| {
                        ((p.x - thumb_rect.min.x) / thumb_rect.width().max(1.0)).clamp(0.0, 1.0)
                    });
                return Some(MediaCardClickOutcome::SelectAndAutoPlay {
                    target_secs: f64::from(raw_ratio) * duration_secs.max(0.0),
                    auto_play: false,
                });
            }
            let target_secs = f64::from(in_ratio.clamp(0.0, 1.0)) * duration_secs.max(0.0);
            return Some(MediaCardClickOutcome::SelectAndAutoPlay {
                target_secs,
                auto_play: true,
            });
        }
        return None;
    }

    if is_photo {
        return None;
    }

    if clicked {
        let p = pointer_pos?;
        if !thumb_rect.contains(p) {
            return None;
        }
        let raw_ratio = ((p.x - thumb_rect.min.x) / thumb_rect.width().max(1.0)).clamp(0.0, 1.0);
        let reset_trim =
            (in_ratio > 0.0 || out_ratio < 1.0) && (raw_ratio < in_ratio || raw_ratio > out_ratio);
        return Some(MediaCardClickOutcome::SeekSelected {
            target_secs: (raw_ratio as f64) * duration_secs.max(0.0),
            reset_trim,
            keep_playing: was_playing,
        });
    }

    // In CapCut 9.9 (`VEDataItem.qml` + `ResourceInfoView.qml`), dragging the card body starts
    // Drag-and-Drop (`Qt.CopyAction`) even on an already-selected card; rough-cut scrubbing happens
    // only on the left/right outside trim handles (`leftSliderArea` / `rightSliderArea`).
    let _ = (dragged, drag_stopped);
    None
}

/// Exact CapCut `ResourceInfoView.qml` L546-574 hover `+` (`importBtn`, `18×18`) button rect.
pub(super) fn compute_media_add_btn_rect(thumb_rect: Rect, sel_rect: Rect, is_selected: bool) -> Rect {
    const SIZE: f32 = 18.0;
    const MARGIN: f32 = 4.0;
    const HANDLE_W: f32 = 3.0;
    let min_y = (thumb_rect.max.y - MARGIN - SIZE).round();
    let min_x = if !is_selected {
        (thumb_rect.max.x - MARGIN - SIZE).round()
    } else if sel_rect.width() >= SIZE + 2.0 * MARGIN {
        (sel_rect.max.x - MARGIN - SIZE).round()
    } else if (thumb_rect.max.x - sel_rect.max.x) > SIZE + 2.0 * MARGIN {
        (sel_rect.max.x + MARGIN).round()
    } else {
        (sel_rect.min.x - HANDLE_W - MARGIN - SIZE).round()
    };
    Rect::from_min_size(Pos2::new(min_x, min_y), Vec2::splat(SIZE))
}

/// Exact CapCut `FusionUI.dll` (`0x1800207d0` `LVColor.State_Warning_Pressed`) yellow preview
/// line color on Media bin cards (`ResourceInfoView.qml:91-97` `previewLine`).
pub(super) const MEDIA_PREVIEW_AXIS_COLOR: Color32 = Color32::from_rgb(0xF2, 0xC9, 0x21);

/// Computes vertical corner-rounding inset (`OpacityMask` in `ResourceInfoView.qml:76-82, 100-106`)
/// so `playLine` (white) and `previewLine` (yellow) clip cleanly inside the card's rounded corners.
#[must_use]
pub(super) fn compute_rounded_vline_y_inset(rect: Rect, x: f32, radius: f32) -> f32 {
    if radius <= 0.0 {
        return 0.0;
    }
    if x < rect.min.x + radius {
        let dx = (rect.min.x + radius) - x;
        radius - (radius * radius - dx * dx).max(0.0).sqrt()
    } else if x > rect.max.x - radius {
        let dx = x - (rect.max.x - radius);
        radius - (radius * radius - dx * dx).max(0.0).sqrt()
    } else {
        0.0
    }
}

/// Computes CapCut `ResourceInfoView.qml:91-97, 516-519` Media card yellow preview line `(line_x, hover_secs)`
/// (`progressOnGoingData = mouseX / width`, `previewHovered(mouseX, width)`).
#[must_use]
pub(super) fn compute_media_preview_axis(
    thumb_rect: Rect,
    pointer_pos: Pos2,
    duration_secs: f64,
) -> Option<(f32, f64)> {
    if duration_secs <= 0.0 || thumb_rect.width() <= 0.0 {
        return None;
    }
    let ratio = ((pointer_pos.x - thumb_rect.min.x) / thumb_rect.width()).clamp(0.0, 1.0);
    let hover_secs = (f64::from(ratio) * duration_secs).clamp(0.0, duration_secs);
    let line_x = (thumb_rect.min.x + ratio * thumb_rect.width())
        .clamp(thumb_rect.min.x + 1.0, thumb_rect.max.x - 1.0);
    Some((line_x, hover_secs))
}

/// Exact CapCut `ResourceInfoView.qml` L60-72 white vertical seek axle (`playLine`) x-coordinate.
pub(super) fn compute_media_playline_x(
    thumb_rect: Rect,
    progress: f32,
    is_playing: bool,
    during_rough_cut: bool,
) -> Option<f32> {
    if during_rough_cut {
        return None;
    }
    if !((progress > 0.001 || is_playing) && progress < 0.999) {
        return None;
    }
    let raw_x = thumb_rect.min.x + progress.clamp(0.0, 1.0) * thumb_rect.width();
    Some(raw_x.clamp(thumb_rect.min.x + 2.0, thumb_rect.max.x - 2.0))
}

/// CapCut 10.0 `LocalMediaImport2.qml:831-860,1800-1812`:
/// - `Breadcrumb` (`"All"`) sits at `topMargin: 48`, `height: 16` (`[+48..+64]`, `all_y = +56`).
/// - `collectionListView` / `VECollectionView` anchors directly to `breadcrumb.bottom` (`+64`)
///   with `gridview.topMargin: 8`, placing Row 1 at `+72` and exposing the full `8px` top marquee
///   drag strip `[+64..+72)`.
pub(super) const MEDIA_BREADCRUMB_TOP_MARGIN: f32 = 48.0;
pub(super) const MEDIA_BREADCRUMB_HEIGHT: f32 = 16.0;
pub(super) const MEDIA_GRID_TOP_MARGIN: f32 = 8.0;

/// Exact CapCut `VECollectionView.qml:95` / `TimelineFlickable.qml:74-78` vertical scrollbar
/// metrics (`implicitWidth: 6`, `radius: 3`, `rightMargin: 2`, `minimumSize: 25px`).
pub(super) const MEDIA_SCROLLBAR_WIDTH: f32 = 6.0;
pub(super) const MEDIA_SCROLLBAR_RIGHT_MARGIN: f32 = 2.0;
pub(super) const MEDIA_SCROLLBAR_MIN_THUMB_H: f32 = 25.0;
/// Exact CapCut `FusionUI.dll` `LVToolTip.qml:253` hover delay (`interval: needDelayShow ? 500 : 0`).
pub(super) const MEDIA_LV_TOOLTIP_DELAY_SECS: f64 = 0.50;
/// Exact CapCut `FusionUI.dll` `LVToolTipWindow.qml:8-14` visual tokens:
/// `maximunWindowWidth: 300`, `horizontalPadding: 4`, `verticalPadding: 2`, `backgroundRadius: 4`,
/// `Fill_Background_Level1` `#141414` (solid fill, no stroke), `Text_Secondary` `#C5C5C5`,
/// `LVFont.ButtonRegular11` (`11px` Regular).
pub(super) const MEDIA_FILENAME_TOOLTIP_MAX_WINDOW_W: f32 = 300.0;
pub(super) const MEDIA_FILENAME_TOOLTIP_MAX_TEXT_W: f32 = 288.0;
pub(super) const MEDIA_LV_TOOLTIP_BG: Color32 = Color32::from_rgb(0x14, 0x14, 0x14);
pub(super) const MEDIA_LV_TOOLTIP_FG: Color32 = Color32::from_rgb(0xC5, 0xC5, 0xC5);

/// Advances CapCut `FusionUI.dll` `LVToolTip.qml:251-355` delayed-show state machine (`500ms`
/// delay, `needFollowMouse: false`):
/// - While waiting (`elapsed < 0.50s`), updates `anchor_pos` to the latest pointer position
///   without resetting the timer (`tryShowTips` L285) and returns `Err(Some(remaining_secs))`.
/// - Once `elapsed >= 0.50s`, flips `shown = true` and **freezes** `anchor_pos` (subsequent mouse
///   movement inside the same target does not chase the cursor) returning `Ok(frozen_anchor)`.
/// - On pointer exit, target switch, click, drag, scroll, or popup (`dismiss`), clears immediately.
pub(super) fn update_media_delayed_tooltip(
    state: &mut Option<MediaDelayedTooltipState>,
    hovered: Option<(MediaDelayedTooltipKind, Pos2)>,
    now: f64,
    dismiss: bool,
) -> Result<Pos2, Option<f64>> {
    if dismiss {
        *state = None;
        return Err(None);
    }
    let Some((kind, pointer_pos)) = hovered else {
        *state = None;
        return Err(None);
    };
    match state {
        Some(st) if st.kind == kind => {
            if st.shown {
                return Ok(st.anchor_pos);
            }
            st.anchor_pos = pointer_pos;
            let elapsed = (now - st.entered_at).max(0.0);
            if elapsed >= MEDIA_LV_TOOLTIP_DELAY_SECS {
                st.shown = true;
                Ok(st.anchor_pos)
            } else {
                Err(Some((MEDIA_LV_TOOLTIP_DELAY_SECS - elapsed).max(0.01)))
            }
        }
        _ => {
            *state = Some(MediaDelayedTooltipState {
                kind,
                entered_at: now,
                anchor_pos: pointer_pos,
                shown: false,
            });
            Err(Some(MEDIA_LV_TOOLTIP_DELAY_SECS))
        }
    }
}

/// Exact CapCut `FusionUI.dll` `LVToolTipWindow.qml:36-57` `getWindowPosition`:
/// horizontally centered on `control_point.x` (clamped `10px` inside `bounds`),
/// placed `20px` below `control_point.y` (flipping to `control_point.y - height - 10`
/// if it would overflow the bottom `10px` margin).
#[must_use]
pub(super) fn compute_lv_tooltip_window_rect(
    control_point: Pos2,
    size: Vec2,
    bounds: Rect,
) -> Rect {
    let mut x = (control_point.x - size.x * 0.5).max(bounds.min.x + 10.0);
    if x + size.x + 10.0 > bounds.max.x {
        x = (bounds.max.x - size.x - 10.0).max(bounds.min.x + 10.0);
    }
    let mut y = control_point.y + 20.0;
    if y + size.y + 10.0 > bounds.max.y {
        y = control_point.y - size.y - 10.0;
    }
    y = y.max(bounds.min.y + 10.0);
    Rect::from_min_size(Pos2::new(x.round(), y.round()), size)
}

/// Computes CapCut's vertical scrollbar `(visual_thumb_rect, hit_track_rect)` inside `grid_rect`.
#[must_use]
pub(super) fn compute_media_vertical_scrollbar(
    grid_rect: Rect,
    total_grid_h: f32,
    scroll_y: f32,
    max_scroll: f32,
) -> Option<(Rect, Rect)> {
    if max_scroll <= 0.5 || grid_rect.height() <= 16.0 {
        return None;
    }
    let track_top = grid_rect.min.y + 4.0;
    let track_h = (grid_rect.height() - 8.0).max(16.0);
    let thumb_h = ((grid_rect.height() / total_grid_h.max(1.0)) * track_h)
        .clamp(MEDIA_SCROLLBAR_MIN_THUMB_H.min(track_h), track_h);
    let scroll_t = (scroll_y / max_scroll).clamp(0.0, 1.0);
    let thumb_y = (track_top + scroll_t * (track_h - thumb_h)).round();
    let visual = Rect::from_min_size(
        Pos2::new(
            (grid_rect.max.x - MEDIA_SCROLLBAR_RIGHT_MARGIN - MEDIA_SCROLLBAR_WIDTH).round(),
            thumb_y,
        ),
        Vec2::new(MEDIA_SCROLLBAR_WIDTH, thumb_h.round()),
    );
    let hit = Rect::from_min_max(
        Pos2::new((grid_rect.max.x - 10.0).max(grid_rect.min.x), track_top),
        Pos2::new(grid_rect.max.x, track_top + track_h),
    );
    Some((visual, hit))
}

/// Character-wraps a long filename into lines fitting `<= max_line_w` for CapCut's `LVToolTip`
/// (`MediaInfoView.qml:820-824`, matching `frame_015.png`'s 2-line wrapped tooltip).
fn wrap_filename_tooltip_lines(
    ui: &egui::Ui,
    cleartype_text: &mut ClearTypeTextCache,
    text: &str,
    font_px: f32,
    max_line_w: f32,
    fg: Color32,
    bg: Color32,
) -> (Vec<String>, f32) {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut max_w: f32 = 0.0;
    for ch in text.chars() {
        let mut next = cur.clone();
        next.push(ch);
        let w = cleartype_text.measure_width(ui, &next, font_px, CtWeight::Regular, fg, bg);
        if w > max_line_w && !cur.is_empty() {
            let cw = cleartype_text.measure_width(ui, &cur, font_px, CtWeight::Regular, fg, bg);
            max_w = max_w.max(cw);
            lines.push(cur);
            cur = ch.to_string();
        } else {
            cur = next;
        }
    }
    if !cur.is_empty() {
        let cw = cleartype_text.measure_width(ui, &cur, font_px, CtWeight::Regular, fg, bg);
        max_w = max_w.max(cw);
        lines.push(cur);
    }
    (lines, max_w)
}

/// Computes CapCut 10.0 `LocalMediaImport2.qml` `(all_y, grid_rect)` for `content_rect` and `clipper_min_y`.
#[must_use]
pub(super) fn compute_media_grid_rect(content_rect: Rect, clipper_min_y: f32) -> (f32, Rect) {
    let all_y = (content_rect.min.y + MEDIA_BREADCRUMB_TOP_MARGIN + MEDIA_BREADCRUMB_HEIGHT * 0.5)
        .round();
    let grid_top = all_y + MEDIA_BREADCRUMB_HEIGHT * 0.5;
    let grid_rect = Rect::from_min_max(
        Pos2::new(content_rect.min.x, grid_top),
        Pos2::new(content_rect.max.x, clipper_min_y),
    );
    (all_y, grid_rect)
}

/// Resolves the pointer position where a mouse button actually went down (`press_origin` preferred
/// over `interact_pos`) so a fast press+drag in the same frame from the `8px` top gap into Row 1
/// never lets Row 1 steal the press as a card drag instead of starting a marquee box.
#[must_use]
pub(super) fn media_press_origin_for_hit(
    press_origin: Option<Pos2>,
    interact_pos: Option<Pos2>,
) -> Option<Pos2> {
    press_origin.or(interact_pos)
}

/// CapCut 10.0 `VECollectionView` + `QUICollectionClipView` + `LongPressMouseArea` marquee box
/// (`selectedBox`: `LVColor.White0A` fill `#363636` over `#262626`, `LVColor.White1A` border
/// `#3E3E3E`, `radius: 2`; on desktop `!isTouchMode`, `onPositionChanged` activates immediately
/// on the first `1px` of movement while a `0px` click stays a deselect click).
pub(super) const MEDIA_MARQUEE_THRESHOLD_PX: f32 = 1.0;
pub(super) const MEDIA_MARQUEE_FILL: Color32 = Color32::from_rgba_premultiplied(22, 22, 22, 22);
pub(super) const MEDIA_MARQUEE_BORDER: Color32 = Color32::from_rgba_premultiplied(32, 32, 32, 32);

/// Computes per-frame vertical auto-scroll delta (px) while dragging a Media bin marquee box
/// past the top or bottom edge of `grid_rect` (`VECollectionView.qml:228-236` +
/// `qml_96c61a2.qml:297-319`: velocity scales smoothly with edge overshoot and stops at bounds).
#[must_use]
pub(super) fn compute_media_marquee_auto_scroll_delta(
    pointer_y: f32,
    grid_rect: Rect,
    scroll_y: f32,
    max_scroll_y: f32,
    dt_secs: f32,
) -> f32 {
    if max_scroll_y <= 0.0 || !dt_secs.is_finite() || dt_secs <= 0.0 {
        return 0.0;
    }
    if pointer_y > grid_rect.max.y && scroll_y < max_scroll_y {
        let overshoot = (pointer_y - grid_rect.max.y).max(1.0);
        let speed = (180.0 + overshoot * 14.0).clamp(180.0, 1400.0);
        (speed * dt_secs).min(max_scroll_y - scroll_y)
    } else if pointer_y < grid_rect.min.y && scroll_y > 0.0 {
        let overshoot = (grid_rect.min.y - pointer_y).max(1.0);
        let speed = (180.0 + overshoot * 14.0).clamp(180.0, 1400.0);
        -((speed * dt_secs).min(scroll_y))
    } else {
        0.0
    }
}

/// Computes the content-space Media marquee rectangle in current viewport coordinates
/// (`VECollectionView.qml:238-245`):
/// - The start anchor translates with scroll UNCLIPPED so cards that scrolled off the opposite
///   edge stay selected (`"6 items selected"` even after Row 1 or Row 3 scrolls out of view).
/// - The moving cursor endpoint clamps to `grid_rect` so hidden rows beyond the edge only enter
///   selection as auto-scroll reveals them (`hi_011.png` `4 items` -> `hi_012.png` `6 items`).
#[must_use]
pub(super) fn compute_media_marquee_box_rect(
    start_pos: Pos2,
    start_scroll_y: f32,
    current_pos: Pos2,
    current_scroll_y: f32,
    grid_rect: Rect,
) -> Rect {
    let anchor_y = start_pos.y + (start_scroll_y - current_scroll_y);
    let cur_x = current_pos.x.clamp(grid_rect.min.x, grid_rect.max.x);
    let cur_y = current_pos.y.clamp(grid_rect.min.y, grid_rect.max.y);
    Rect::from_two_pos(Pos2::new(start_pos.x, anchor_y), Pos2::new(cur_x, cur_y))
}

/// Computes visible-order selected media IDs intersected by `box_rect` (or additive `Ctrl` union).
pub(super) fn compute_media_marquee_selected_ids(
    box_rect: Rect,
    card_entries: &[(u64, Rect)],
    additive: bool,
    base_selection: &[u64],
) -> Vec<u64> {
    let mut out = Vec::new();
    if additive {
        for &id in base_selection {
            if !out.contains(&id) {
                out.push(id);
            }
        }
    }
    for &(id, rect) in card_entries {
        if rect.intersects(box_rect) && !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// Promotes a recorded Media card press into a single or multi-item drag-out (`VEDataItem.qml` +
/// Qt DnD threshold). Dragging any already-selected card drags ALL currently selected media items
/// in grid order (`DragFllowItem.qml` `itemCount`), clears Media selection (`cancelAllSelectedItem`),
/// stops Media preview/playback, and immediately returns Player to `"Player-Timeline 01"`
/// (matching CapCut 10.0 `rec1_013 -> rec1_014 -> rec1_016` & `rec2_010 -> rec2_012 -> rec2_013`).
pub(super) fn update_media_drag_state(
    ui: &egui::Ui,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
) {
    let Some(c) = ui_state.media_drag_candidate else {
        return;
    };
    let (any_down, pos) = ui.input(|i| (i.pointer.any_down(), i.pointer.latest_pos()));
    if !any_down {
        ui_state.media_drag_candidate = None;
        ui_state.dragging_library_card = None;
        ui_state.dragging_audio_row = None;
        return;
    }
    let Some(p) = pos else {
        return;
    };
    if should_start_media_drag(&c, p) {
        let selected = state.selected_media_ids_effective();
        let batch = if selected.len() > 1 && selected.contains(&c.media_id) {
            selected
        } else {
            vec![c.media_id]
        };
        ui_state.dragging_media_id = Some(c.media_id);
        ui_state.dragging_media_ids = batch;
        ui_state.media_drag_candidate = None;
        ui_state.media_lv_tooltip = None;
        let was_previewing =
            state.selected_media_id.is_some() || ui_state.media_preview_axis_hover.is_some();
        state.clear_media_selection();
        if was_previewing {
            state.is_playing = false;
            state.preview_time_secs = 0.0;
            ui_state.reset_player_cache();
        }
    }
}

/// Pure drag-start rule (`VEDataItem.qml` `LongPressMouseArea` + Qt DnD drag distance):
/// starts Drag-and-Drop after `6px` movement on any card (unselected or already-selected).
pub(super) fn should_start_media_drag(c: &MediaDragCandidate, pointer: Pos2) -> bool {
    pointer.distance(c.press_pos) >= 6.0
}

/// Exact CapCut 10.0 `MaterialPanel/drag_follow/DragFllowItem.qml` (`VECreator.dll` `0x98fcd8c`)
/// visual tokens & geometry measured 1:1 from live CapCut 10.0 screenshots.
pub(super) const MEDIA_DRAG_COVER_SIZE: f32 = 72.0;
pub(super) const MEDIA_DRAG_CARD_RADIUS: f32 = 8.0;
pub(super) const MEDIA_DRAG_ROTATION_DEG: f32 = 3.0;
pub(super) const MEDIA_DRAG_CARD_BG: Color32 = Color32::from_rgb(0x21, 0x20, 0x23);
pub(super) const MEDIA_DRAG_CARD_BORDER: Color32 = Color32::from_rgb(0x00, 0xC1, 0xCD);
pub(super) const MEDIA_DRAG_CIRCLE_BG: Color32 = Color32::from_rgb(0x4F, 0x4F, 0x4F);

/// Computes the floating `48px` Audio row drag ghost rect centered horizontally around `pointer.x`
/// with the `NoDrop` cursor anchored near the lower edge (`rel_x = 0.50`, `rel_y = 0.82`, measured
/// 1:1 from CapCut 10.0 `82aa00d5.png`).
#[must_use]
pub(super) fn compute_audio_row_drag_ghost_rect(pointer: Pos2, row_width: f32) -> Rect {
    let card_w = row_width.clamp(220.0, 380.0).round();
    let card_h = 48.0_f32;
    Rect::from_min_size(
        Pos2::new(
            (pointer.x - card_w * 0.5).round(),
            (pointer.y - card_h * 0.82).round(),
        ),
        Vec2::new(card_w, card_h),
    )
}

/// Media category icon chips shown inside CapCut `DragFllowItem.qml` when `isIconMode` is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MediaDragTypeChipKind {
    Video,
    Photo,
    Audio,
    Folder,
}

/// Aggregated category counts across the dragged Media batch (`DragFllowItem.qml:19-28`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct MediaDragTypeSummary {
    pub item_count: usize,
    pub video_count: usize,
    pub photo_count: usize,
    pub audio_count: usize,
    pub folder_count: usize,
}

impl MediaDragTypeSummary {
    #[must_use]
    pub(super) fn from_media_ids(state: &EditorWorkspaceState, drag_ids: &[u64]) -> Self {
        let mut s = Self {
            item_count: drag_ids.len(),
            ..Self::default()
        };
        for &id in drag_ids {
            if let Some(asset) = state.media_by_id(id) {
                match asset.kind {
                    MediaAssetKind::Video => s.video_count += 1,
                    MediaAssetKind::Photo => s.photo_count += 1,
                    MediaAssetKind::Audio => s.audio_count += 1,
                }
            }
        }
        s
    }

    /// `DragFllowItem.qml:24`: `readonly property bool isIconMode : audioCount > 0 || folderCount > 0`.
    #[must_use]
    pub(super) const fn is_icon_mode(self) -> bool {
        self.audio_count > 0 || self.folder_count > 0
    }

    /// `DragFllowItem.qml:25`: all 4 categories present -> 2×2 grid (`centerItemContainerFull`).
    #[must_use]
    pub(super) const fn is_full_mode(self) -> bool {
        self.video_count > 0
            && self.photo_count > 0
            && self.audio_count > 0
            && self.folder_count > 0
    }

    /// `DragFllowItem.qml:28`: `spacing : (photoCount === 0 && videoCount === 0) ? 0 : -4`.
    #[must_use]
    pub(super) const fn chip_spacing(self) -> f32 {
        if self.photo_count == 0 && self.video_count == 0 {
            0.0
        } else {
            -4.0
        }
    }
}

/// Computes exact CapCut 10.0 `DragFllowItem.qml:96-198` circular icon chip rects centered in `center`.
#[must_use]
pub(super) fn compute_media_drag_type_chips(
    summary: MediaDragTypeSummary,
    center: Pos2,
) -> Vec<(MediaDragTypeChipKind, Rect)> {
    let spacing = summary.chip_spacing();
    if summary.is_full_mode() {
        let sz = 24.0_f32;
        let step = sz + spacing; // 20px pitch
        let total = sz + step; // 44px
        let x0 = center.x - total * 0.5;
        let y0 = center.y - total * 0.5;
        return vec![
            (
                MediaDragTypeChipKind::Video,
                Rect::from_min_size(Pos2::new(x0, y0), Vec2::splat(sz)),
            ),
            (
                MediaDragTypeChipKind::Photo,
                Rect::from_min_size(Pos2::new(x0, y0 + step), Vec2::splat(sz)),
            ),
            (
                MediaDragTypeChipKind::Audio,
                Rect::from_min_size(Pos2::new(x0 + step, y0), Vec2::splat(sz)),
            ),
            (
                MediaDragTypeChipKind::Folder,
                Rect::from_min_size(Pos2::new(x0 + step, y0 + step), Vec2::splat(sz)),
            ),
        ];
    }

    let mut specs: Vec<(MediaDragTypeChipKind, f32)> = Vec::with_capacity(4);
    if summary.video_count > 0 {
        specs.push((MediaDragTypeChipKind::Video, 24.0));
    }
    if summary.photo_count > 0 {
        specs.push((MediaDragTypeChipKind::Photo, 24.0));
    }
    if summary.audio_count > 0 {
        let d = if summary.photo_count == 0 && summary.video_count == 0 {
            32.0
        } else {
            24.0
        };
        specs.push((MediaDragTypeChipKind::Audio, d));
    }
    if summary.folder_count > 0 {
        let d = if summary.photo_count == 0
            && summary.video_count == 0
            && summary.audio_count == 0
        {
            32.0
        } else {
            24.0
        };
        specs.push((MediaDragTypeChipKind::Folder, d));
    }
    if specs.is_empty() {
        return Vec::new();
    }
    let total_w: f32 = specs.iter().map(|&(_, d)| d).sum::<f32>()
        + spacing * ((specs.len().saturating_sub(1)) as f32);
    let mut x = center.x - total_w * 0.5;
    let mut out = Vec::with_capacity(specs.len());
    for (kind, d) in specs {
        let r = Rect::from_min_size(Pos2::new(x, center.y - d * 0.5), Vec2::splat(d));
        out.push((kind, r));
        x += d + spacing;
    }
    out
}

/// Exact CapCut 10.0 `MaterialPanel/drag_follow/DragFllowItem.qml` floating drag cover rect
/// (`72×72`, cursor arrow tip at `+18,+55` so the `9×9` `[+]` copy badge sits cleanly below the
/// bottom cyan border).
#[must_use]
pub(super) fn compute_media_drag_preview_rect(pointer: Pos2) -> Rect {
    let pos = Pos2::new((pointer.x - 18.0).round(), (pointer.y - 55.0).round());
    Rect::from_min_size(pos, Vec2::splat(MEDIA_DRAG_COVER_SIZE))
}

/// Exact CapCut 10.0 `MaterialPanel/drag_follow/DragFllowItem.qml:201-215` `transmissionCount`
/// pill/circle centered at `(cover.max.x, cover.min.y)`:
/// `height: 14, radius: 7`, `width: itemCount < 10 ? 14 : (itemCount < 100 ? 27 : 40)`.
#[must_use]
pub(super) fn compute_media_drag_badge_rect(cover: Rect, item_count: usize) -> Rect {
    let w = if item_count < 10 {
        14.0
    } else if item_count < 100 {
        27.0
    } else {
        40.0
    };
    Rect::from_center_size(
        Pos2::new(cover.max.x.round(), cover.min.y.round()),
        Vec2::new(w, 14.0),
    )
}

/// Builds perimeter points for a rounded rectangle rotated by `angle_deg` clockwise around its center.
fn build_rotated_rounded_rect_points(rect: Rect, radius: f32, angle_deg: f32) -> Vec<Pos2> {
    const CORNER_SEGS: usize = 7;
    let r = radius.min(rect.width() * 0.5).min(rect.height() * 0.5).max(0.0);
    let c = rect.center();
    let rad = angle_deg.to_radians();
    let (sin_a, cos_a) = rad.sin_cos();
    let rot = |p: Pos2| -> Pos2 {
        let dx = p.x - c.x;
        let dy = p.y - c.y;
        Pos2::new(c.x + dx * cos_a - dy * sin_a, c.y + dx * sin_a + dy * cos_a)
    };
    let corners = [
        (Pos2::new(rect.max.x - r, rect.min.y + r), -std::f32::consts::FRAC_PI_2, 0.0),
        (Pos2::new(rect.max.x - r, rect.max.y - r), 0.0, std::f32::consts::FRAC_PI_2),
        (Pos2::new(rect.min.x + r, rect.max.y - r), std::f32::consts::FRAC_PI_2, std::f32::consts::PI),
        (Pos2::new(rect.min.x + r, rect.min.y + r), std::f32::consts::PI, 1.5 * std::f32::consts::PI),
    ];
    let mut pts = Vec::with_capacity(4 * (CORNER_SEGS + 1));
    for (cc, a0, a1) in corners {
        for s in 0..=CORNER_SEGS {
            let t = (s as f32) / (CORNER_SEGS as f32);
            let a = a0 + (a1 - a0) * t;
            pts.push(rot(Pos2::new(cc.x + a.cos() * r, cc.y + a.sin() * r)));
        }
    }
    pts
}

/// Computes side-by-side sequential segment rectangles on the Timeline for multi-media drag
/// feedback (`MainTimeLineFollowSegments.qml` ghost bars with `gap = 1.0` and
/// `MainTimeLineHighlightTipsSegment.qml` main-track rounded placeholders with `gap = 0.0`).
pub(super) fn compute_multi_drag_segment_rects(
    start_x: f32,
    y: f32,
    height: f32,
    durs_secs: &[f64],
    px_per_sec: f32,
    gap: f32,
) -> Vec<Rect> {
    let mut rects = Vec::with_capacity(durs_secs.len());
    let mut cum_secs = 0.0_f64;
    let mut cursor_x = start_x.round();
    for (idx, &dur) in durs_secs.iter().enumerate() {
        cum_secs += dur.max(0.1);
        let next_x = (start_x + (cum_secs as f32) * px_per_sec).round();
        let right_x = if idx + 1 < durs_secs.len() {
            (next_x - gap).max(cursor_x + 8.0)
        } else {
            next_x.max(cursor_x + 8.0)
        };
        rects.push(Rect::from_min_max(
            Pos2::new(cursor_x, y),
            Pos2::new(right_x, y + height),
        ));
        cursor_x = right_x + gap;
    }
    rects
}

/// Renders CapCut 10.0 `MaterialPanel/drag_follow/DragFllowItem.qml` (`VECreator.dll` `0x98fcd8c`):
/// - `72×72` `#212023` (`LVColor.Black2`) rounded card (`r=8`, `2px #00C1CD` border)
/// - Stacked `+3°`-rotated `#212023` + `2px #00C1CD` card (`borderBackgrondRotateRect`) when `itemCount > 1`
/// - Icon mode (`audioCount > 0 || folderCount > 0`): centered `#4F4F4F` circular icon chips (`2px #212023` ring,
///   `32×32` for single-category Audio/Folder, `24×24` with `-4px` overlap for mixed batches) using genuine
///   CapCut `TimeLine/resources/Drag/{video,photo,audio,folder}.svg` vectors
/// - Media thumbnail mode (Video/Photo only): edge-to-edge center-cropped (`PreserveAspectCrop`) square thumbnail
/// - Top-right `14×14` / `27×14` / `40×14` (`r=7`) `#00C1CD` `transmissionCount` badge when `itemCount > 1`.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_media_drag_preview(
    ui: &mut egui::Ui,
    pointer: Pos2,
    media_id: u64,
    drag_ids: &[u64],
    state: &EditorWorkspaceState,
    ui_state: &EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let summary = MediaDragTypeSummary::from_media_ids(state, drag_ids);
    let item_count = summary.item_count.max(1);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let drag_layer = egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::NULL.with("ed_media_drag_preview"),
    );

    // CapCut 10.0 `OnlineMediaInfoView.qml` landscape drag card snapshot (`32c7b9e3.png`):
    // cyan-bordered (`2px #00C1CD`, `r=8`) landscape thumbnail with VIP gem and bottom-right `[☆/★]` + `[+]`.
    if item_count == 1
        && let Some(lib_vis) = ui_state.dragging_library_card
    {
        let card_sz = Vec2::new(
            lib_vis.size.x.clamp(114.0, 146.0).round(),
            lib_vis.size.y.clamp(68.0, 88.0).round(),
        );
        let rect = Rect::from_min_size(
            Pos2::new(
                (pointer.x - card_sz.x * 0.5).round(),
                (pointer.y - card_sz.y * 0.62).round(),
            ),
            card_sz,
        );
        let area_rect = rect.expand(6.0);
        ui.scope_builder(
            egui::UiBuilder::new().layer_id(drag_layer).max_rect(area_rect),
            |ui| {
                ui.set_clip_rect(area_rect);
                let bg = Color32::from_rgb(0x36, 0x36, 0x39);
                ui.painter().rect_filled(rect, CornerRadius::same(8), bg);
                let inner = rect.shrink(1.5);
                if let Some(tex) = ui_state.media_textures.get(&media_id) {
                    super::media_library_ui::paint_fitted_or_covered_texture(ui, inner, tex, 7, bg);
                }
                if lib_vis.is_vip {
                    let vip_r = Rect::from_min_size(
                        Pos2::new((rect.min.x + 6.0).round(), (rect.min.y + 6.0).round()),
                        Vec2::splat(14.0),
                    );
                    ui.painter().image(
                        editor_icons.voiceover_vip_subscribed.id(),
                        vip_r,
                        uv,
                        Color32::WHITE,
                    );
                }
                let add_r = Rect::from_min_size(
                    Pos2::new((rect.max.x - 6.0 - 20.0).round(), (rect.max.y - 6.0 - 20.0).round()),
                    Vec2::splat(20.0),
                );
                let star_r = Rect::from_min_size(
                    Pos2::new((add_r.min.x - 5.0 - 20.0).round(), add_r.min.y),
                    Vec2::splat(20.0),
                );
                ui.painter()
                    .circle_filled(star_r.center(), 10.0, Color32::from_rgba_unmultiplied(24, 24, 28, 215));
                super::text_effects_ui::paint_star_glyph(
                    ui.painter(),
                    star_r.center(),
                    5.0,
                    if lib_vis.is_fav {
                        Color32::from_rgb(0xFF, 0xD2, 0x2E)
                    } else {
                        Color32::WHITE
                    },
                    lib_vis.is_fav,
                );
                ui.painter()
                    .circle_filled(add_r.center(), 10.0, rgb(EditorPalette::BRAND_CYAN));
                ui.painter().image(
                    editor_icons.media_card_add.id(),
                    Rect::from_center_size(add_r.center(), Vec2::splat(16.0)),
                    uv,
                    Color32::WHITE,
                );
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::same(8),
                    Stroke::new(2.0, MEDIA_DRAG_CARD_BORDER),
                    StrokeKind::Inside,
                );
            },
        );
        return;
    }

    // CapCut 10.0 `MusicBaseNewItem.qml` floating `48px` Audio row drag ghost (`82aa00d5.png`):
    // `#3B3B3B` card with `2px #00C1CD` border (`r=8`), `#1E1E1E` `32×32` note icon,
    // white title, muted duration, and cyan `#00C1CD` `+` button on the right.
    if item_count == 1
        && let Some(ref aud_vis) = ui_state.dragging_audio_row
    {
        let rect = compute_audio_row_drag_ghost_rect(pointer, aud_vis.width);
        let area_rect = rect.expand(6.0);
        ui.scope_builder(
            egui::UiBuilder::new().layer_id(drag_layer).max_rect(area_rect),
            |ui| {
                ui.set_clip_rect(area_rect);
                let bg = Color32::from_rgba_unmultiplied(0x3B, 0x3B, 0x3B, 242);
                ui.painter().rect_filled(rect, CornerRadius::same(8), bg);
                let icon_r = Rect::from_min_size(
                    Pos2::new((rect.min.x + 8.0).round(), (rect.center().y - 16.0).round()),
                    Vec2::splat(32.0),
                );
                super::audio_library_ui::paint_default_sound_icon(ui.painter(), icon_r);
                let add_r = Rect::from_min_size(
                    Pos2::new((rect.max.x - 8.0 - 18.0).round(), (rect.center().y - 9.0).round()),
                    Vec2::splat(18.0),
                );
                let text_x = icon_r.max.x + 8.0;
                let max_name_w = (add_r.min.x - text_x - 8.0).max(40.0);
                let name_disp = super::text_yours_ui::fit_label_ellipsis(
                    ui,
                    cleartype_text,
                    &aud_vis.title,
                    11.0,
                    CtWeight::SemiBold,
                    Color32::WHITE,
                    Color32::from_rgb(0x3B, 0x3B, 0x3B),
                    max_name_w,
                );
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(text_x, (rect.min.y + 15.0).round()),
                    &name_disp,
                    11.0,
                    CtWeight::SemiBold,
                    Color32::WHITE,
                    Color32::from_rgb(0x3B, 0x3B, 0x3B),
                );
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(text_x, (rect.min.y + 32.0).round()),
                    &aud_vis.duration_label,
                    10.0,
                    CtWeight::Regular,
                    Color32::from_rgb(0x8E, 0x8E, 0x98),
                    Color32::from_rgb(0x3B, 0x3B, 0x3B),
                );
                super::audio_library_ui::paint_audio_row_add_button(ui.painter(), add_r, true);
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::same(8),
                    Stroke::new(2.0, MEDIA_DRAG_CARD_BORDER),
                    StrokeKind::Inside,
                );
            },
        );
        return;
    }

    let cover = compute_media_drag_preview_rect(pointer);
    let badge = compute_media_drag_badge_rect(cover, item_count);
    let pad = 10.0_f32;
    let area_min = Pos2::new(
        (cover.min.x - pad).min(badge.min.x - 2.0),
        (cover.min.y - pad).min(badge.min.y - 2.0),
    );
    let area_max = Pos2::new(
        (cover.max.x + pad).max(badge.max.x + 2.0),
        (cover.max.y + pad).max(badge.max.y + 2.0),
    );
    let area_rect = Rect::from_min_max(area_min, area_max);

    ui.scope_builder(
        egui::UiBuilder::new().layer_id(drag_layer).max_rect(area_rect),
        |ui| {
            ui.set_clip_rect(area_rect);
            let rect = cover;

            // 1. Straight base card (`borderBackgrondRect`, `rotation: 0`, `r=8`, `#212023`, `2px #00C1CD`).
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(MEDIA_DRAG_CARD_RADIUS as u8),
                MEDIA_DRAG_CARD_BG,
            );
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(MEDIA_DRAG_CARD_RADIUS as u8),
                Stroke::new(2.0, MEDIA_DRAG_CARD_BORDER),
                StrokeKind::Inside,
            );

            // 2. Stacked `+3°` rotated card (`borderBackgrondRotateRect`, `visible: itemCount > 1`).
            if item_count > 1 {
                let fill_pts =
                    build_rotated_rounded_rect_points(rect, MEDIA_DRAG_CARD_RADIUS, MEDIA_DRAG_ROTATION_DEG);
                ui.painter().add(egui::Shape::convex_polygon(
                    fill_pts,
                    MEDIA_DRAG_CARD_BG,
                    Stroke::NONE,
                ));
                let stroke_pts = build_rotated_rounded_rect_points(
                    rect.shrink(1.0),
                    (MEDIA_DRAG_CARD_RADIUS - 1.0).max(1.0),
                    MEDIA_DRAG_ROTATION_DEG,
                );
                ui.painter().add(egui::Shape::closed_line(
                    stroke_pts,
                    Stroke::new(2.0, MEDIA_DRAG_CARD_BORDER),
                ));
            }

            // 3. Content layer: Icon mode (`audioCount > 0 || folderCount > 0`) vs Thumbnail mode.
            if summary.is_icon_mode() {
                let chips = compute_media_drag_type_chips(summary, rect.center());
                for (kind, chip_rect) in chips {
                    let r = chip_rect.width() * 0.5;
                    let cc = chip_rect.center();
                    // Outer `2px` `#212023` ring + inner `#4F4F4F` fill (`LVColor.Grey0_Btn_Level3`).
                    ui.painter().circle_filled(cc, r, MEDIA_DRAG_CARD_BG);
                    ui.painter().circle_filled(cc, (r - 2.0).max(1.0), MEDIA_DRAG_CIRCLE_BG);
                    match kind {
                        MediaDragTypeChipKind::Video => {
                            ui.painter().image(
                                editor_icons.drag_type_video.id(),
                                chip_rect,
                                uv,
                                Color32::WHITE,
                            );
                        }
                        MediaDragTypeChipKind::Photo => {
                            ui.painter().image(
                                editor_icons.drag_type_photo.id(),
                                chip_rect,
                                uv,
                                Color32::WHITE,
                            );
                        }
                        MediaDragTypeChipKind::Audio => {
                            let tex = if chip_rect.width() >= 30.0 {
                                &editor_icons.drag_type_audio_32
                            } else {
                                &editor_icons.drag_type_audio_24
                            };
                            ui.painter().image(tex.id(), chip_rect, uv, Color32::WHITE);
                        }
                        MediaDragTypeChipKind::Folder => {
                            let icon_r = Rect::from_center_size(cc, Vec2::new(12.0, 10.0));
                            ui.painter().image(
                                editor_icons.drag_type_folder.id(),
                                icon_r,
                                uv,
                                Color32::WHITE,
                            );
                        }
                    }
                }
            } else {
                let inner = rect.shrink(2.0);
                if let Some(tex) = ui_state.media_textures.get(&media_id) {
                    let ts = tex.resolution_vec2();
                    if ts.x > 0.0 && ts.y > 0.0 {
                        let aspect = ts.x / ts.y;
                        let crop_uv = if aspect > 1.0 {
                            let w = 1.0 / aspect;
                            Rect::from_min_max(
                                Pos2::new(0.5 - w * 0.5, 0.0),
                                Pos2::new(0.5 + w * 0.5, 1.0),
                            )
                        } else {
                            let h = aspect;
                            Rect::from_min_max(
                                Pos2::new(0.0, 0.5 - h * 0.5),
                                Pos2::new(1.0, 0.5 + h * 0.5),
                            )
                        };
                        egui::Image::from_texture((tex.id(), inner.size()))
                            .uv(crop_uv)
                            .corner_radius(CornerRadius::same(6))
                            .paint_at(ui, inner);
                    }
                }
                if item_count == 1 {
                    ui.painter().rect_stroke(
                        rect,
                        CornerRadius::same(MEDIA_DRAG_CARD_RADIUS as u8),
                        Stroke::new(2.0, MEDIA_DRAG_CARD_BORDER),
                        StrokeKind::Inside,
                    );
                }
            }

            // 4. Top-right `transmissionCount` badge (`DragFllowItem.qml:201-215`: `14×14`/`27×14`/`40×14`, `r=7`).
            if item_count > 1 {
                ui.painter()
                    .rect_filled(badge, CornerRadius::same(7), MEDIA_DRAG_CARD_BORDER);
                let count_label = if item_count < 100 {
                    item_count.to_string()
                } else {
                    "99+".to_owned()
                };
                cleartype_text.paint_center_w(
                    ui,
                    badge.center().round(),
                    &count_label,
                    10.0,
                    CtWeight::Regular,
                    Color32::WHITE,
                    MEDIA_DRAG_CARD_BORDER,
                );
            }
        },
    );
}

/// CapCut 10.0 `AddAssetSourceMenu.qml` + `LVPopupMenu.qml` + `LVMenu.qml` + `LVMenuItem.qml`
/// + `VEShortcutMenuItem.qml` + `FusionUI.dll` exact metrics and colors for the `"From device"`
/// / `"From library"` import popup menu.
pub(super) const MEDIA_IMPORT_POPUP_CONTENT_PAD: f32 = 6.0;
pub(super) const MEDIA_IMPORT_POPUP_MENU_SPACING: f32 = 4.0;
pub(super) const MEDIA_IMPORT_POPUP_ITEM_PREFER_W: f32 = 170.0;
pub(super) const MEDIA_IMPORT_POPUP_ITEM_HEIGHT: f32 = 28.0;
pub(super) const MEDIA_IMPORT_POPUP_ITEM_PAD_X: f32 = 8.0;
pub(super) const MEDIA_IMPORT_POPUP_ICON_SIZE: f32 = 18.0;
pub(super) const MEDIA_IMPORT_POPUP_TEXT_LEFT_MARGIN: f32 = 8.0;
pub(super) const MEDIA_IMPORT_POPUP_RADIUS: u8 = 8;
pub(super) const MEDIA_IMPORT_POPUP_WIDTH: f32 = MEDIA_IMPORT_POPUP_ITEM_PREFER_W + 2.0 * MEDIA_IMPORT_POPUP_CONTENT_PAD;
pub(super) const MEDIA_IMPORT_POPUP_TOP_PAD: f32 = MEDIA_IMPORT_POPUP_CONTENT_PAD - MEDIA_IMPORT_POPUP_MENU_SPACING * 0.5;
pub(super) const MEDIA_IMPORT_POPUP_HEIGHT: f32 = 2.0 * MEDIA_IMPORT_POPUP_TOP_PAD + 2.0 * MEDIA_IMPORT_POPUP_ITEM_HEIGHT;
pub(super) const MEDIA_IMPORT_POPUP_DROPZONE_Y_OFFSET: f32 = 5.0;
pub(super) const MEDIA_IMPORT_POPUP_TOOLBAR_Y_OFFSET: f32 = 10.0;
pub(super) const MEDIA_IMPORT_POPUP_TEXT_PX: f32 = 11.5;
/// `FusionUI.dll`: `LVColor.Fill_Background_Level4` `#303030`, `LVColor.White0_Text_Primary` `#E0E0E0`,
/// `LVColor.Alpha8W_White_008` (`8%` white over `#303030` = `#414141`).
pub(super) const MEDIA_IMPORT_POPUP_BG: Color32 = Color32::from_rgb(0x30, 0x30, 0x30);
pub(super) const MEDIA_IMPORT_POPUP_TEXT_FG: Color32 = Color32::from_rgb(0xE0, 0xE0, 0xE0);
pub(super) const MEDIA_IMPORT_POPUP_HOVER_BG: Color32 = Color32::from_rgb(0x41, 0x41, 0x41);

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct MediaImportPopupRowLayout {
    pub(super) hit_rect: Rect,
    pub(super) hover_rect: Rect,
    pub(super) icon_rect: Rect,
    pub(super) text_pos: Pos2,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct MediaImportPopupLayout {
    pub(super) pop_rect: Rect,
    pub(super) rows: [MediaImportPopupRowLayout; 2],
}

/// CapCut 10.0 `LocalMediaImport2.qml:3051-3053`:
/// `point = barImportViewBtn2.mapToItem(parentItem, width/2, height/2)`
/// `addAssetSourceMenu.popupInWindowEx(..., point.x - width/2, point.y + 5)`.
pub(super) fn compute_media_import_popup_pos_for_dropzone(import_rect: Rect) -> Pos2 {
    Pos2::new(
        (import_rect.center().x - MEDIA_IMPORT_POPUP_WIDTH * 0.5).round(),
        (import_rect.center().y + MEDIA_IMPORT_POPUP_DROPZONE_Y_OFFSET).round(),
    )
}

/// CapCut 10.0 `LocalMediaImport2.qml:2603-2605`:
/// `point = barImportViewBtn.mapToItem(parentItem, 0, barImportViewBtn.height)`
/// `addAssetSourceMenu.popupInWindowEx(..., point.x, point.y + 10)`.
pub(super) fn compute_media_import_popup_pos_for_toolbar(imp_btn_rect: Rect) -> Pos2 {
    Pos2::new(
        imp_btn_rect.min.x.round(),
        (imp_btn_rect.max.y + MEDIA_IMPORT_POPUP_TOOLBAR_Y_OFFSET).round(),
    )
}

pub(super) fn compute_media_import_popup_layout(pop_pos: Pos2) -> MediaImportPopupLayout {
    let pop_rect = Rect::from_min_size(
        pop_pos,
        Vec2::new(MEDIA_IMPORT_POPUP_WIDTH, MEDIA_IMPORT_POPUP_HEIGHT),
    );
    let hover_inset_y = MEDIA_IMPORT_POPUP_MENU_SPACING * 0.5;
    let icon_x = (pop_rect.min.x + MEDIA_IMPORT_POPUP_CONTENT_PAD + MEDIA_IMPORT_POPUP_ITEM_PAD_X).round();
    let text_x = (icon_x + MEDIA_IMPORT_POPUP_ICON_SIZE + MEDIA_IMPORT_POPUP_TEXT_LEFT_MARGIN).round();
    let make_row = |idx: usize| -> MediaImportPopupRowLayout {
        let hit_rect = Rect::from_min_size(
            Pos2::new(
                pop_rect.min.x + MEDIA_IMPORT_POPUP_CONTENT_PAD,
                pop_rect.min.y + MEDIA_IMPORT_POPUP_TOP_PAD + (idx as f32) * MEDIA_IMPORT_POPUP_ITEM_HEIGHT,
            ),
            Vec2::new(MEDIA_IMPORT_POPUP_ITEM_PREFER_W, MEDIA_IMPORT_POPUP_ITEM_HEIGHT),
        );
        let hover_rect = Rect::from_min_max(
            Pos2::new(hit_rect.min.x, hit_rect.min.y + hover_inset_y),
            Pos2::new(hit_rect.max.x, hit_rect.max.y - hover_inset_y),
        );
        let cy = hit_rect.center().y.round();
        let icon_rect = Rect::from_min_size(
            Pos2::new(icon_x, (cy - MEDIA_IMPORT_POPUP_ICON_SIZE * 0.5).round()),
            Vec2::splat(MEDIA_IMPORT_POPUP_ICON_SIZE),
        );
        MediaImportPopupRowLayout {
            hit_rect,
            hover_rect,
            icon_rect,
            text_pos: Pos2::new(text_x, cy),
        }
    };
    MediaImportPopupLayout {
        pop_rect,
        rows: [make_row(0), make_row(1)],
    }
}

/// Renders the CapCut 10.0 `AddAssetSourceMenu` (`"From device"` / `"From library"`) popup
/// anchored to either the empty `Import` dropzone or the compact `+ Import` toolbar button.
#[allow(clippy::too_many_arguments)]
pub(super) fn show_media_import_popup(
    ui: &mut egui::Ui,
    anchor_rect: Rect,
    pop_pos: Pos2,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
) {
    let layout = compute_media_import_popup_layout(pop_pos);
    let pop_rect = layout.pop_rect;
    if ui.input(|i| i.pointer.interact_pos().is_some_and(|p| pop_rect.contains(p))) {
        ui_state.media_click_over_popup = true;
    }
    let mut close_menu = ui.input(|i| i.key_pressed(egui::Key::Escape));
    egui::Area::new(egui::Id::NULL.with("ed_media_import_popup"))
        .order(egui::Order::Tooltip)
        .fixed_pos(pop_pos)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(pop_rect.size(), Sense::hover());
            let menu_bg = MEDIA_IMPORT_POPUP_BG;
            paint_lv_menu_surface(ui.painter(), rect, MEDIA_IMPORT_POPUP_RADIUS);
            for (idx, label) in ["From device", "From library"].into_iter().enumerate() {
                let row = layout.rows[idx];
                let resp = ui.interact(row.hit_rect, egui::Id::NULL.with(("ed_imp_opt", idx)), Sense::click());
                let rbg = if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    ui.painter()
                        .rect_filled(row.hover_rect, CornerRadius::same(4), MEDIA_IMPORT_POPUP_HOVER_BG);
                    MEDIA_IMPORT_POPUP_HOVER_BG
                } else {
                    menu_bg
                };
                let ic_tex = if idx == 0 {
                    editor_icons.import_from_device.id()
                } else {
                    editor_icons.import_from_library.id()
                };
                ui.painter().image(ic_tex, row.icon_rect, uv, Color32::WHITE);
                cleartype_text.paint_left_center_w(
                    ui,
                    row.text_pos,
                    label,
                    MEDIA_IMPORT_POPUP_TEXT_PX,
                    CtWeight::Regular,
                    MEDIA_IMPORT_POPUP_TEXT_FG,
                    rbg,
                );
                if resp.clicked() {
                    if idx == 0 {
                        let tx = ui_state.media_import_sender();
                        let existing_keys = state.imported_media_path_keys();
                        media_import::open_media_file_dialog_async(
                            tx,
                            ui.ctx().clone(),
                            existing_keys,
                        );
                    } else {
                        if !state.is_group_expanded(MediaTreeGroup::Library) {
                            state.toggle_group(MediaTreeGroup::Library);
                        }
                        state.selected_tree_child = MediaTreeChild::Trending;
                    }
                    close_menu = true;
                }
            }
        });
    let click_away = ui.input(|i| {
        i.pointer.primary_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !pop_rect.contains(p) && !anchor_rect.contains(p))
    });
    if close_menu || click_away {
        ui_state.media_import_menu_open = false;
    }
}

/// CapCut 10.0 `LocalMediaImport2.qml:964-1054` (`roughCutEnter`) + `AIClipperStatusBar.qml` +
/// `AIClipperGradientButton.qml` exact REA metrics and colors.
pub(super) const AI_CLIPPER_CONTAINER_HEIGHT: f32 = 41.0;
pub(super) const AI_CLIPPER_TOP_DIVIDER_HEIGHT: f32 = 2.0;
pub(super) const AI_CLIPPER_DIVIDER_COLOR: Color32 = Color32::from_rgb(0x1C, 0x1C, 0x1C);
pub(super) const AI_CLIPPER_BG: Color32 = Color32::from_rgb(0x30, 0x30, 0x30);
pub(super) const AI_CLIPPER_DESC_FG: Color32 = Color32::from_rgb(0x98, 0x98, 0x98);
pub(super) const AI_CLIPPER_BUTTON_HEIGHT: f32 = 22.0;
pub(super) const AI_CLIPPER_BUTTON_MIN_WIDTH: f32 = 67.0;
pub(super) const AI_CLIPPER_BUTTON_HPAD: f32 = 6.0;
pub(super) const AI_CLIPPER_BUTTON_RADIUS: f32 = 4.0;
pub(super) const AI_CLIPPER_FREE_BADGE_HEIGHT: f32 = 11.0;
pub(super) const AI_CLIPPER_FREE_BADGE_MIN_WIDTH: f32 = 21.0;
pub(super) const AI_CLIPPER_FREE_BADGE_RADIUS: f32 = 3.0;

pub(super) const AI_CLIPPER_BUTTON_GRADIENT: [(f32, Color32); 5] = [
    (0.00, Color32::from_rgb(0x57, 0xD5, 0xFF)), // #57D5FF
    (0.25, Color32::from_rgb(0x34, 0xDB, 0xFB)), // #34DBFB
    (0.50, Color32::from_rgb(0x00, 0xE1, 0xEC)), // #00E1EC
    (0.75, Color32::from_rgb(0x00, 0xE5, 0xDB)), // #00E5DB
    (1.00, Color32::from_rgb(0x18, 0xE9, 0xC7)), // #18E9C7
];

pub(super) const AI_CLIPPER_FREE_BADGE_GRADIENT: [(f32, Color32); 2] = [
    (0.00, Color32::from_rgb(0xA8, 0x75, 0xFF)), // #A875FF
    (1.00, Color32::from_rgb(0x6D, 0x8C, 0xFF)), // #6D8CFF
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct AiClipperBarLayout {
    pub(super) container_rect: Rect,
    pub(super) top_divider_rect: Rect,
    pub(super) bar_rect: Rect,
    pub(super) fill_rect: Rect,
    pub(super) icon_rect: Rect,
    pub(super) title_pos: Pos2,
    pub(super) desc_bounds: Rect,
    pub(super) start_btn_rect: Rect,
    pub(super) free_badge_rect: Rect,
}

pub(super) fn compute_ai_clipper_bar_layout(
    content_rect: Rect,
    min_top_y: f32,
    title_w: f32,
    btn_text_w: f32,
    free_text_w: f32,
) -> AiClipperBarLayout {
    let container_top = (content_rect.max.y - AI_CLIPPER_CONTAINER_HEIGHT)
        .max(min_top_y)
        .round();
    let container_rect = Rect::from_min_max(
        Pos2::new(content_rect.min.x + 1.0, container_top),
        content_rect.max,
    );
    let top_divider_rect = Rect::from_min_size(
        container_rect.min,
        Vec2::new(container_rect.width(), AI_CLIPPER_TOP_DIVIDER_HEIGHT),
    );
    // `AIClipperStatusBar` (`height: 40`, anchored below `1px` `aicutSeperator`).
    let bar_rect = Rect::from_min_max(
        Pos2::new(container_rect.min.x, container_rect.min.y + 1.0),
        container_rect.max,
    );
    let fill_rect = Rect::from_min_max(
        Pos2::new(
            container_rect.min.x,
            container_rect.min.y + AI_CLIPPER_TOP_DIVIDER_HEIGHT,
        ),
        container_rect.max,
    );
    let bar_cy = bar_rect.center().y.round();
    let icon_rect = Rect::from_min_size(
        Pos2::new((bar_rect.min.x + 12.0).round(), (bar_cy - 10.0).round()),
        Vec2::splat(20.0),
    );
    let title_pos = Pos2::new((icon_rect.max.x + 4.0).round(), bar_cy);

    let btn_w = (btn_text_w + AI_CLIPPER_BUTTON_HPAD * 2.0)
        .ceil()
        .max(AI_CLIPPER_BUTTON_MIN_WIDTH);
    let btn_top = (bar_rect.min.y + ((bar_rect.height() - AI_CLIPPER_BUTTON_HEIGHT) * 0.5).floor())
        .round();
    let start_btn_rect = Rect::from_min_size(
        Pos2::new((bar_rect.max.x - 12.0 - btn_w).round(), btn_top),
        Vec2::new(btn_w, AI_CLIPPER_BUTTON_HEIGHT),
    );

    let badge_w = (free_text_w + 6.0)
        .ceil()
        .max(AI_CLIPPER_FREE_BADGE_MIN_WIDTH);
    let free_badge_rect = Rect::from_min_size(
        Pos2::new(
            (bar_rect.max.x - 12.0 - badge_w).round(),
            (bar_rect.min.y + 5.0).round(),
        ),
        Vec2::new(badge_w, AI_CLIPPER_FREE_BADGE_HEIGHT),
    );

    let desc_min_x = (title_pos.x + title_w + 16.0).round();
    let desc_max_x = (start_btn_rect.min.x - 16.0).round().max(desc_min_x);
    let desc_bounds = Rect::from_min_max(
        Pos2::new(desc_min_x, bar_rect.min.y),
        Pos2::new(desc_max_x, bar_rect.max.y),
    );

    AiClipperBarLayout {
        container_rect,
        top_divider_rect,
        bar_rect,
        fill_rect,
        icon_rect,
        title_pos,
        desc_bounds,
        start_btn_rect,
        free_badge_rect,
    }
}

pub(super) fn sample_vertical_gradient(stops: &[(f32, Color32)], t: f32) -> Color32 {
    if stops.is_empty() {
        return Color32::TRANSPARENT;
    }
    let t = t.clamp(0.0, 1.0);
    if t <= stops[0].0 {
        return stops[0].1;
    }
    for pair in stops.windows(2) {
        let (t0, c0) = pair[0];
        let (t1, c1) = pair[1];
        if t <= t1 {
            let f = if (t1 - t0).abs() > 1e-6 {
                ((t - t0) / (t1 - t0)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let lerp = |a: u8, b: u8| -> u8 {
                (a as f32 + (b as f32 - a as f32) * f).round().clamp(0.0, 255.0) as u8
            };
            return Color32::from_rgb(
                lerp(c0.r(), c1.r()),
                lerp(c0.g(), c1.g()),
                lerp(c0.b(), c1.b()),
            );
        }
    }
    stops[stops.len() - 1].1
}

pub(super) fn composite_white_overlay(base: Color32, alpha: u8) -> Color32 {
    let a = alpha as f32 / 255.0;
    let blend = |c: u8| -> u8 { (c as f32 * (1.0 - a) + 255.0 * a).round().clamp(0.0, 255.0) as u8 };
    Color32::from_rgb(blend(base.r()), blend(base.g()), blend(base.b()))
}

pub(super) fn paint_vertical_gradient_rounded_rect(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    stops: &[(f32, Color32)],
    ppp: f32,
) {
    if !rect.is_positive() || stops.is_empty() {
        return;
    }
    let h = rect.height().max(1e-3);
    let r = radius.clamp(0.0, rect.width().min(rect.height()) * 0.5);

    // Collect every Y coordinate needed for smooth quarter-circle corners and exact multi-stop bands.
    let mut ys: Vec<f32> = Vec::with_capacity(32 + stops.len());
    ys.push(rect.min.y);
    ys.push(rect.max.y);
    if r > 0.0 {
        let steps = 12_usize;
        for i in 0..=steps {
            let angle = (i as f32 / steps as f32) * std::f32::consts::FRAC_PI_2;
            let off = r * (1.0 - angle.sin());
            ys.push(rect.min.y + off);
            ys.push(rect.max.y - off);
        }
    }
    for &(stop_t, _) in stops {
        ys.push(rect.min.y + stop_t.clamp(0.0, 1.0) * h);
    }
    ys.sort_by(|a, b| a.total_cmp(b));
    let mut uniq_ys: Vec<f32> = Vec::with_capacity(ys.len());
    for y in ys {
        if uniq_ys.last().is_none_or(|&prev| (y - prev).abs() > 1e-3) {
            uniq_ys.push(y);
        }
    }

    let x_inset = |y: f32| -> f32 {
        if r <= 0.0 {
            0.0
        } else if y < rect.min.y + r {
            let dy = (rect.min.y + r - y).clamp(0.0, r);
            r - (r * r - dy * dy).max(0.0).sqrt()
        } else if y > rect.max.y - r {
            let dy = (y - (rect.max.y - r)).clamp(0.0, r);
            r - (r * r - dy * dy).max(0.0).sqrt()
        } else {
            0.0
        }
    };

    let mut mesh = egui::Mesh::default();
    let mut prev_pair: Option<(u32, u32)> = None;
    for &y in &uniq_ys {
        let inset = x_inset(y);
        let lx = rect.min.x + inset;
        let rx = rect.max.x - inset;
        let t = ((y - rect.min.y) / h).clamp(0.0, 1.0);
        let col = sample_vertical_gradient(stops, t);
        let l_idx = mesh.vertices.len() as u32;
        mesh.colored_vertex(Pos2::new(lx, y), col);
        let r_idx = mesh.vertices.len() as u32;
        mesh.colored_vertex(Pos2::new(rx, y), col);
        if let Some((pl, pr)) = prev_pair {
            mesh.add_triangle(pl, pr, r_idx);
            mesh.add_triangle(pl, r_idx, l_idx);
        }
        prev_pair = Some((l_idx, r_idx));
    }

    // Smooth subpixel AA fringe strictly along the 4 curved corner arcs (tapering to 0 at straight
    // integer-aligned horizontal/vertical edges so top/bottom/sides remain razor crisp).
    if r > 0.5 {
        let feather = 0.55 / ppp.max(1.0);
        let corner_specs = [
            (Pos2::new(rect.max.x - r, rect.min.y + r), -std::f32::consts::FRAC_PI_2, 0.0_f32),
            (Pos2::new(rect.max.x - r, rect.max.y - r), 0.0_f32, std::f32::consts::FRAC_PI_2),
            (Pos2::new(rect.min.x + r, rect.max.y - r), std::f32::consts::FRAC_PI_2, std::f32::consts::PI),
            (Pos2::new(rect.min.x + r, rect.min.y + r), std::f32::consts::PI, std::f32::consts::PI * 1.5),
        ];
        let arc_steps = 12_usize;
        for (center, a0, a1) in corner_specs {
            let mut prev_arc: Option<(u32, u32)> = None;
            for s in 0..=arc_steps {
                let f = s as f32 / arc_steps as f32;
                let a = a0 + (a1 - a0) * f;
                let nx = a.cos();
                let ny = a.sin();
                let diag = (2.0 * nx.abs() * ny.abs()).clamp(0.0, 1.0);
                let p_on = Pos2::new(center.x + r * nx, center.y + r * ny);
                let p_out = Pos2::new(p_on.x + nx * feather * diag, p_on.y + ny * feather * diag);
                let t = ((p_on.y - rect.min.y) / h).clamp(0.0, 1.0);
                let col = sample_vertical_gradient(stops, t);
                let in_idx = mesh.vertices.len() as u32;
                mesh.colored_vertex(p_on, col);
                let out_idx = mesh.vertices.len() as u32;
                mesh.colored_vertex(p_out, Color32::TRANSPARENT);
                if let Some((pi, po)) = prev_arc {
                    mesh.add_triangle(pi, po, out_idx);
                    mesh.add_triangle(pi, out_idx, in_idx);
                }
                prev_arc = Some((in_idx, out_idx));
            }
        }
    }

    painter.add(egui::Shape::mesh(mesh));
}

/// CapCut 10.0 `LocalMediaImport2.qml:2933-3453` + `SubtitlesImportItem.qml` + `GenAiButton.qml`
/// + `FusionUI.dll` exact metrics and colors for the empty Media panel: full-height native
/// `Import` dropzone on the left, exact `7px` `EMPTY_MEDIA_CARD_GAP` separator, and exact
/// CapCut-sized `Record` card (`~104×80px`) aligned at top-right.
pub(super) const EMPTY_MEDIA_CARD_HEIGHT: f32 = 80.0;
pub(super) const EMPTY_MEDIA_CARD_GAP: f32 = 7.0;
pub(super) const EMPTY_MEDIA_IMPORT_ROW_VOFFSET: f32 = -12.0;
pub(super) const EMPTY_MEDIA_IMPORT_PLUS_GAP: f32 = 9.0;
pub(super) const EMPTY_MEDIA_IMPORT_TITLE_PX: f32 = 14.0;
pub(super) const EMPTY_MEDIA_IMPORT_SUB_PX: f32 = 11.0;
/// `FusionUI.dll`: `LVColor.Text_Primary` `#E0E0E0`.
pub(super) const EMPTY_MEDIA_IMPORT_TITLE_FG: Color32 = Color32::from_rgb(0xE0, 0xE0, 0xE0);
/// `FusionUI.dll`: `LVColor.Text_Tertiary` `#949494`.
pub(super) const EMPTY_MEDIA_IMPORT_SUB_FG: Color32 = Color32::from_rgb(0x94, 0x94, 0x94);
/// `FusionUI.dll`: `LVColor.Fill_Button_Level3` `#4F4F4F` (`SubtitlesImportItem.qml:87` hover).
pub(super) const EMPTY_MEDIA_IMPORT_HOVER_BG: Color32 = Color32::from_rgb(0x4F, 0x4F, 0x4F);
/// `GenAiButton.qml:67` hover fill (`#333337`), press fill (`#1E1E21`), and `LVColor.Text_Secondary` (`#CCCCCC`).
pub(super) const GENAI_CARD_HOVER_BG: Color32 = Color32::from_rgb(0x33, 0x33, 0x37);
pub(super) const GENAI_CARD_PRESS_BG: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x21);
pub(super) const GENAI_CARD_LABEL_FG: Color32 = Color32::from_rgb(0xCC, 0xCC, 0xCC);
/// `LocalMediaImport2.qml:3443` `Record` `buttonTextTopMargin: 3`.
pub(super) const GENAI_CARD_TEXT_TOP_MARGIN_RECORD: f32 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct EmptyMediaImportLayout {
    /// Full bounding area of the L-shaped `Import` dropzone (`inner` minus `notch_rect`).
    pub(super) import_rect: Rect,
    /// Top-right cutout notch reserved for `record_card_rect` plus the exact `7px` left & bottom gap.
    pub(super) notch_rect: Rect,
    /// Exact original CapCut `Record` card (`~104×80px`) aligned flush top-right.
    pub(super) record_card_rect: Rect,
}

/// Computes exact empty-state rects inside `inner` (`12px` inset from the right Media content area):
/// exact original CapCut `Record` card (`w = (inner.width - 2*7) / 3 ≈ 104px`, `h = 80px`) flush
/// top-right, surrounded by an exact `7px` left & bottom cutout gap (`notch_rect`), while the
/// `Import` dropzone expands continuously into the full L-shaped remainder (`inner \ notch_rect`).
pub(super) fn compute_empty_media_import_layout(inner: Rect) -> EmptyMediaImportLayout {
    let rec_w = ((inner.width() - 2.0 * EMPTY_MEDIA_CARD_GAP) / 3.0)
        .round()
        .clamp(76.0, (inner.width() * 0.45).max(76.0));
    let rec_h = EMPTY_MEDIA_CARD_HEIGHT
        .min((inner.height() * 0.45).max(58.0))
        .round();
    let rec_min_x = (inner.max.x - rec_w).round();
    let record_card_rect = Rect::from_min_max(
        Pos2::new(rec_min_x, inner.min.y),
        Pos2::new(inner.max.x, inner.min.y + rec_h),
    );
    let cut_x = (rec_min_x - EMPTY_MEDIA_CARD_GAP).max(inner.min.x + 48.0);
    let cut_y = (record_card_rect.max.y + EMPTY_MEDIA_CARD_GAP).min(inner.max.y - 48.0);
    let notch_rect = Rect::from_min_max(Pos2::new(cut_x, inner.min.y), Pos2::new(inner.max.x, cut_y));
    EmptyMediaImportLayout {
        import_rect: inner,
        notch_rect,
        record_card_rect,
    }
}

/// Paints a continuous L-shaped rounded dropzone (`bounds \ notch`) with 5 convex outer corners
/// (`radius`) and 1 smooth concave inner fillet (`radius`) around the top-right notch, plus a
/// crisp dashed border hugging the entire L-shaped perimeter.
fn paint_l_notched_import_dropzone(
    painter: &egui::Painter,
    bounds: Rect,
    notch: Rect,
    radius: f32,
    fill: Color32,
    border_color: Color32,
    dash_len: f32,
    gap_len: f32,
) {
    let x0 = bounds.min.x;
    let y0 = bounds.min.y;
    let x1 = bounds.max.x;
    let y1 = bounds.max.y;
    let cut_x = notch.min.x.clamp(x0 + 24.0, x1 - 24.0);
    let cut_y = notch.max.y.clamp(y0 + 24.0, y1 - 24.0);
    let r = radius
        .min((cut_x - x0) * 0.4)
        .min((x1 - cut_x) * 0.4)
        .min((cut_y - y0) * 0.4)
        .min((y1 - cut_y) * 0.4)
        .max(1.0);
    let r_u8 = r.round() as u8;

    // 1. Two overlapping rounded wings covering the entire L-shape cleanly with exact anti-aliasing.
    let left_wing = Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(cut_x, y1));
    let bottom_wing = Rect::from_min_max(Pos2::new(x0, cut_y), Pos2::new(x1, y1));
    painter.rect_filled(
        left_wing,
        CornerRadius {
            nw: r_u8,
            ne: r_u8,
            sw: r_u8,
            se: 0,
        },
        fill,
    );
    painter.rect_filled(
        bottom_wing,
        CornerRadius {
            nw: 0,
            ne: r_u8,
            sw: r_u8,
            se: r_u8,
        },
        fill,
    );

    // 2. Concave inner fillet at `(cut_x, cut_y)` smoothly joining the vertical & horizontal notch edges.
    //    Anchor overlaps `0.5px` into the solid L-interior to guarantee zero subpixel seam.
    let arc_steps: usize = 12;
    let mut fillet_mesh = egui::Mesh::default();
    let corner_idx = fillet_mesh.vertices.len() as u32;
    fillet_mesh.colored_vertex(Pos2::new(cut_x - 0.5, cut_y + 0.5), fill);
    let fillet_cx = cut_x + r;
    let fillet_cy = cut_y - r;
    fillet_mesh.colored_vertex(Pos2::new(cut_x - 0.5, cut_y - r), fill);
    for s in 0..=arc_steps {
        let t = s as f32 / arc_steps as f32;
        let a = std::f32::consts::PI - t * std::f32::consts::FRAC_PI_2;
        let pt = Pos2::new(fillet_cx + r * a.cos(), fillet_cy + r * a.sin());
        fillet_mesh.colored_vertex(pt, fill);
    }
    fillet_mesh.colored_vertex(Pos2::new(cut_x + r, cut_y + 0.5), fill);
    let fan_count = (arc_steps + 2) as u32;
    for s in 0..fan_count {
        fillet_mesh.add_triangle(corner_idx, corner_idx + 1 + s, corner_idx + 2 + s);
    }
    painter.add(egui::Shape::mesh(fillet_mesh));

    // 3. Closed perimeter polyline inset `0.5px` inward (concentric on both convex & concave arcs).
    let ix0 = x0 + 0.5;
    let iy0 = y0 + 0.5;
    let ix1 = x1 - 0.5;
    let iy1 = y1 - 0.5;
    let icx = cut_x - 0.5;
    let icy = cut_y + 0.5;
    let ro = (r - 0.5).max(0.5);
    let ri = r + 0.5;

    let mut pts: Vec<Pos2> = Vec::with_capacity(6 * (arc_steps + 1) + 1);
    let push_arc = |pts: &mut Vec<Pos2>, cx: f32, cy: f32, rad: f32, a0: f32, a1: f32| {
        for s in 0..=arc_steps {
            let t = s as f32 / arc_steps as f32;
            let a = a0 + (a1 - a0) * t;
            pts.push(Pos2::new(cx + rad * a.cos(), cy + rad * a.sin()));
        }
    };
    let pi = std::f32::consts::PI;
    let half_pi = std::f32::consts::FRAC_PI_2;
    // Top-left convex (180° -> 270°)
    push_arc(&mut pts, ix0 + ro, iy0 + ro, ro, pi, 1.5 * pi);
    // Top-notch-left convex (270° -> 360°)
    push_arc(&mut pts, icx - ro, iy0 + ro, ro, 1.5 * pi, 2.0 * pi);
    // Inner concave fillet (180° -> 90°, concentric with fill fillet center!)
    push_arc(&mut pts, icx + ri, icy - ri, ri, pi, half_pi);
    // Right-wing top-right convex (270° -> 360°)
    push_arc(&mut pts, ix1 - ro, icy + ro, ro, 1.5 * pi, 2.0 * pi);
    // Bottom-right convex (0° -> 90°)
    push_arc(&mut pts, ix1 - ro, iy1 - ro, ro, 0.0, half_pi);
    // Bottom-left convex (90° -> 180°)
    push_arc(&mut pts, ix0 + ro, iy1 - ro, ro, half_pi, pi);
    if let Some(&first) = pts.first() {
        pts.push(first);
    }

    // 4. Walk closed polyline emitting crisp dashed border segments.
    let period = (dash_len + gap_len).max(1.0);
    let mut dist_acc = 0.0_f32;
    let stroke = Stroke::new(1.0, border_color);
    for seg in pts.windows(2) {
        let p0 = seg[0];
        let p1 = seg[1];
        let d = p1 - p0;
        let len = d.length();
        if len <= 1e-4 {
            continue;
        }
        let dir = d / len;
        let mut s = 0.0_f32;
        while s < len {
            let phase = (dist_acc + s) % period;
            if phase < dash_len {
                let run = (dash_len - phase).min(len - s);
                let a = p0 + dir * s;
                let b = p0 + dir * (s + run);
                painter.line_segment([a, b], stroke);
                s += run;
            } else {
                let skip = (period - phase).min(len - s);
                s += skip;
            }
        }
        dist_acc += len;
    }
}

/// Panel 1: Top-Left Media / Material Browser (`NewTabPanel.qml` + `NewMediaInspector.qml` + `LocalMediaImport2.qml`).
pub(super) fn show_media_panel(
    ui: &mut egui::Ui,
    rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let (header_rect, body_rect) =
        paint_panel_shell(ui.painter(), rect, EditorLayoutMetrics::PANEL_HEADER_HEIGHT);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    ui_state.default_text_card_hovered = false;
    let header_bg = rgb(EditorPalette::PANEL_HEADER_BG);
    let now = ui.input(|i| i.time);

    // --- 1A. Top Horizontal Category Tab Strip (`NewTabPanel.qml`, `NewTabItem.qml`) ---
    // Matches `MediaMainTab::VISIBLE` (`AiAvatar` removed per user preference).
    let tab_specs: [(MediaMainTab, &egui::TextureHandle, &egui::TextureHandle); 10] = [
        (MediaMainTab::Media, &editor_icons.tab_media, &editor_icons.tab_media_sel),
        (MediaMainTab::Audio, &editor_icons.tab_audio, &editor_icons.tab_audio_sel),
        (MediaMainTab::Text, &editor_icons.tab_text, &editor_icons.tab_text_sel),
        (MediaMainTab::Stickers, &editor_icons.tab_stickers, &editor_icons.tab_stickers_sel),
        (MediaMainTab::Effects, &editor_icons.tab_effects, &editor_icons.tab_effects_sel),
        (MediaMainTab::Transitions, &editor_icons.tab_transitions, &editor_icons.tab_transitions_sel),
        (MediaMainTab::Captions, &editor_icons.tab_captions, &editor_icons.tab_captions_sel),
        (MediaMainTab::Filters, &editor_icons.tab_filters, &editor_icons.tab_filters_sel),
        (MediaMainTab::Adjustment, &editor_icons.tab_adjust, &editor_icons.tab_adjust_sel),
        (MediaMainTab::Templates, &editor_icons.tab_templates, &editor_icons.tab_templates_sel),
    ];

    // Exact CapCut `NewTabItem.qml` (`width: Math.max(40, title.implicitWidth)`, `font: LVFont.SubtitleSemibold10`)
    // and `NewTabPanel.qml` (`leftPadding: 4`, `rightPadding: 4`, `spacing: 9`).
    let tab_font_size = 10.0;
    let tab_widths: Vec<f32> = tab_specs
        .iter()
        .map(|(tab, _, _)| {
            let tw = cleartype_text.measure_width(
                ui,
                tab.label(),
                tab_font_size,
                CtWeight::SemiBold,
                rgb(EditorPalette::TEXT_PRIMARY),
                header_bg,
            );
            tw.max(40.0)
        })
        .collect();
    let tab_spacing = 9.0;
    let total_tabs_w: f32 =
        8.0 + tab_widths.iter().sum::<f32>() + tab_spacing * (tab_widths.len().saturating_sub(1) as f32);
    let needs_scroll = total_tabs_w > header_rect.width();
    let max_scroll_x = (total_tabs_w - header_rect.width()).max(0.0);
    if needs_scroll && ui.input(|i| i.pointer.hover_pos().is_some_and(|p| header_rect.contains(p))) {
        let delta = ui.input(|i| {
            if i.smooth_scroll_delta.x.abs() > 0.1 {
                -i.smooth_scroll_delta.x
            } else if i.smooth_scroll_delta.y.abs() > 0.1 {
                -i.smooth_scroll_delta.y
            } else {
                0.0
            }
        });
        if delta.abs() > 0.1 {
            ui_state.media_tab_scroll_x += delta;
        }
    }
    ui_state.media_tab_scroll_x = ui_state.media_tab_scroll_x.clamp(0.0, max_scroll_x);

    let show_left_arrow = needs_scroll && ui_state.media_tab_scroll_x > 0.5;
    let show_right_arrow = needs_scroll && ui_state.media_tab_scroll_x < max_scroll_x - 0.5;
    let left_arrow_hit = Rect::from_min_max(
        header_rect.min,
        Pos2::new(header_rect.min.x + 24.0, header_rect.max.y - 1.0),
    );
    let right_arrow_hit = Rect::from_min_max(
        Pos2::new(header_rect.max.x - 24.0, header_rect.min.y),
        Pos2::new(header_rect.max.x, header_rect.max.y - 1.0),
    );

    let tab_clip = header_rect;
    ui.scope_builder(egui::UiBuilder::new().max_rect(tab_clip), |ui| {
        ui.set_clip_rect(tab_clip);
        let mut tx = (header_rect.min.x + 4.0 - ui_state.media_tab_scroll_x).round();
        for (idx, &(tab, norm_tex, sel_tex)) in tab_specs.iter().enumerate() {
            let tw = tab_widths[idx];
            let trect = Rect::from_min_size(Pos2::new(tx, header_rect.min.y), Vec2::new(tw, header_rect.height()));
            let mut hit = trect.intersect(tab_clip);
            if show_left_arrow && hit.intersects(left_arrow_hit) {
                hit.min.x = hit.min.x.max(left_arrow_hit.max.x);
            }
            if show_right_arrow && hit.intersects(right_arrow_hit) {
                hit.max.x = hit.max.x.min(right_arrow_hit.min.x);
            }
            let resp = if hit.is_positive() {
                ui.interact(hit, egui::Id::NULL.with(("ed_mtab", idx)), Sense::click())
            } else {
                ui.interact(Rect::NOTHING, egui::Id::NULL.with(("ed_mtab", idx)), Sense::hover())
            };
            let is_sel = state.active_media_tab == tab;
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.clicked() {
                state.active_media_tab = tab;
                if needs_scroll {
                    let vis_left = header_rect.min.x + 26.0;
                    let vis_right = header_rect.max.x - 26.0;
                    if trect.max.x > vis_right {
                        ui_state.media_tab_scroll_x =
                            (ui_state.media_tab_scroll_x + (trect.max.x - vis_right)).min(max_scroll_x);
                    } else if trect.min.x < vis_left {
                        ui_state.media_tab_scroll_x =
                            (ui_state.media_tab_scroll_x - (vis_left - trect.min.x)).max(0.0);
                    }
                }
            }
            let icon_tex = if is_sel { sel_tex } else { norm_tex };
            let icon_rect = Rect::from_min_size(
                Pos2::new((trect.center().x - 10.0).round(), (trect.min.y + 6.0).round()),
                Vec2::splat(20.0),
            );
            // SVGs already encode `#E5E5E5` / `#00C1CD`; keep full `#FFFFFF` tint so icons stay crisp.
            ui.painter().image(icon_tex.id(), icon_rect, uv, Color32::WHITE);
            let label_fg = if is_sel {
                rgb(EditorPalette::BRAND_CYAN)
            } else if resp.hovered() {
                Color32::WHITE
            } else {
                Color32::from_rgb(0xD5, 0xD5, 0xD8)
            };
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(trect.center().x.round(), (trect.min.y + 31.0).round()),
                tab.label(),
                tab_font_size,
                CtWeight::SemiBold,
                label_fg,
                header_bg,
            );
            tx += tw + tab_spacing;
        }
    });

    if show_left_arrow
        && paint_tab_scroll_page_btn(
            ui,
            left_arrow_hit,
            false,
            header_bg,
            &editor_icons.tab_scroll_left,
            uv,
            "ed_mtab_scroll_left",
        )
    {
        ui_state.media_tab_scroll_x = (ui_state.media_tab_scroll_x - header_rect.width()).max(0.0);
    }

    if show_right_arrow
        && paint_tab_scroll_page_btn(
            ui,
            right_arrow_hit,
            true,
            header_bg,
            &editor_icons.tab_scroll_right,
            uv,
            "ed_mtab_scroll_right",
        )
    {
        ui_state.media_tab_scroll_x = (ui_state.media_tab_scroll_x + header_rect.width()).min(max_scroll_x);
    }

    // --- 1B. Body Split: Left Accordion Tree (`108px`) + Right Import/AI Content ---
    let tree_w = EditorLayoutMetrics::MEDIA_TREE_WIDTH
        .min((body_rect.width() * 0.32).round())
        .max(88.0);
    let tree_rect = Rect::from_min_max(
        body_rect.min,
        Pos2::new(body_rect.min.x + tree_w, body_rect.max.y),
    );
    let content_rect = Rect::from_min_max(
        Pos2::new(tree_rect.max.x, body_rect.min.y),
        body_rect.max,
    );

    // Hairline vertical divider between left tree and right content (`#070709` measured 1:1 from CapCut 10.0).
    ui.painter().rect_filled(
        Rect::from_min_size(
            Pos2::new(tree_rect.max.x, body_rect.min.y),
            Vec2::new(1.0, body_rect.height()),
        ),
        CornerRadius::ZERO,
        Color32::from_rgb(0x07, 0x07, 0x09),
    );

    // Left Tree Accordion: switches between Media (`NewMediaInspector.qml`) and Text
    // (`NewTextInspector.qml`: `Add text`, `Yours v`, `Text effects v`, `Text template v`,
    // `Auto captions`, `Local captions`). Measured 1:1 from CapCut 10.0 at `1268×650`:
    // top margin `15px`, uniform `24px` pill height + `8px` gap (`32px` pitch), `#3B3B3B` pill fill.
    let panel_bg = rgb(EditorPalette::PANEL_BG);
    if state.active_media_tab == MediaMainTab::Text {
        show_text_left_tree(ui, tree_rect, state, ui_state, cleartype_text, panel_bg);
    } else if state.active_media_tab == MediaMainTab::Audio {
        super::audio_library_ui::show_audio_left_tree(
            ui,
            tree_rect,
            state,
            ui_state,
            cleartype_text,
            panel_bg,
        );
    } else if state.active_media_tab == MediaMainTab::Stickers {
        super::stickers_panel_ui::show_stickers_left_tree(
            ui,
            tree_rect,
            state,
            ui_state,
            cleartype_text,
            panel_bg,
        );
    } else if state.active_media_tab == MediaMainTab::Effects {
        super::effects_panel_ui::show_effects_left_tree(
            ui,
            tree_rect,
            state,
            ui_state,
            cleartype_text,
            panel_bg,
        );
    } else if state.active_media_tab == MediaMainTab::Transitions {
        super::transitions_panel_ui::show_transitions_left_tree(
            ui,
            tree_rect,
            state,
            ui_state,
            cleartype_text,
            panel_bg,
        );
    } else if state.active_media_tab == MediaMainTab::Filters {
        super::filters_panel_ui::show_filters_left_tree(
            ui,
            tree_rect,
            state,
            ui_state,
            cleartype_text,
            panel_bg,
        );
    } else if state.active_media_tab == MediaMainTab::Templates {
        super::templates_panel_ui::show_templates_left_tree(
            ui,
            tree_rect,
            state,
            ui_state,
            cleartype_text,
            panel_bg,
        );
    } else if state.active_media_tab == MediaMainTab::AiAvatar {
        super::ai_avatar_panel_ui::show_ai_avatar_left_tree(
            ui,
            tree_rect,
            state,
            editor_icons,
            cleartype_text,
            panel_bg,
            uv,
        );
    } else if state.active_media_tab == MediaMainTab::Captions {
        super::captions_panel_ui::render_captions_left_tree(ui, tree_rect, cleartype_text);
    } else if state.active_media_tab == MediaMainTab::Adjustment {
        super::adjustment_panel_ui::render_adjustment_left_tree(ui, tree_rect, cleartype_text);
    } else {
        if state.selected_tree_child.is_hidden_in_media_tree() {
            state.selected_tree_child = MediaTreeChild::Media;
        }
        let mut tree_row_count: usize = 0;
        for g in MediaTreeGroup::VISIBLE {
            tree_row_count += 1;
            if state.is_group_expanded(g) {
                tree_row_count += g.children().len();
            }
        }
        let tree_content_h = 12.0 + (tree_row_count as f32) * 32.0 + 8.0;
        let tree_max_scroll = (tree_content_h - tree_rect.height()).max(0.0);
        if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| tree_rect.contains(p))) {
            let dy = ui.input(|i| i.smooth_scroll_delta.y);
            if dy.abs() > 0.1 {
                ui_state.media_tree_scroll_y = (ui_state.media_tree_scroll_y - dy).clamp(0.0, tree_max_scroll);
            }
        } else {
            ui_state.media_tree_scroll_y = ui_state.media_tree_scroll_y.clamp(0.0, tree_max_scroll);
        }

        ui.scope_builder(egui::UiBuilder::new().max_rect(tree_rect), |ui| {
            ui.set_clip_rect(tree_rect);
            // Exact CapCut 10.0 `NewVETree.qml:48-49` (`treeViewTopMargin: 12`, `itemSpacing: 8`).
            let mut y = (tree_rect.min.y + 12.0 - ui_state.media_tree_scroll_y).round();
            let row_x = (tree_rect.min.x + 8.0).round();
            let row_w = (tree_rect.width() - 16.0).max(40.0);

            for group in MediaTreeGroup::VISIBLE {
                let expanded = state.is_group_expanded(group);
                let group_rect = Rect::from_min_size(Pos2::new(row_x, y), Vec2::new(row_w, 24.0));
                let hit = group_rect.intersect(tree_rect);
                let resp = if hit.is_positive() {
                    ui.interact(hit, egui::Id::NULL.with(("ed_tgrp", group as usize)), Sense::click())
                } else {
                    ui.interact(Rect::NOTHING, egui::Id::NULL.with(("ed_tgrp", group as usize)), Sense::hover())
                };
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    state.toggle_group(group);
                    if state.is_group_expanded(group)
                        && !group.children().contains(&state.selected_tree_child)
                        && let Some(&first) = group.children().first()
                    {
                        state.selected_tree_child = first;
                    }
                }
                let group_bg = if resp.hovered() {
                    Color32::from_rgb(0x45, 0x45, 0x48)
                } else {
                    rgb(EditorPalette::TREE_GROUP_BG)
                };
                ui.painter().rect_filled(group_rect, CornerRadius::same(4), group_bg);
                let is_group_active = group.children().contains(&state.selected_tree_child);
                let text_fg = if is_group_active {
                    rgb(EditorPalette::BRAND_CYAN)
                } else {
                    rgb(EditorPalette::TEXT_PRIMARY)
                };
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(group_rect.min.x + 8.0, group_rect.center().y.round()),
                    group.label(),
                    11.0,
                    if is_group_active { CtWeight::Medium } else { CtWeight::Regular },
                    text_fg,
                    group_bg,
                );
                // Tiny crisp chevron (`^` when expanded, `v` when collapsed).
                paint_small_chevron(
                    ui.painter(),
                    Pos2::new(group_rect.max.x - 11.0, group_rect.center().y.round()),
                    expanded,
                    if is_group_active {
                        rgb(EditorPalette::BRAND_CYAN)
                    } else {
                        Color32::from_rgb(0x8E, 0x8E, 0x94)
                    },
                );
                // Cyan `AI` corner badge on `Generate`.
                if group.has_ai_badge() {
                    let badge = Rect::from_min_size(
                        Pos2::new((group_rect.max.x - 14.0).round(), (group_rect.min.y - 3.0).round()),
                        Vec2::new(15.0, 11.0),
                    );
                    let badge_bg = Color32::from_rgb(0x00, 0xD6, 0xE2);
                    ui.painter().rect_filled(badge, CornerRadius::same(2), badge_bg);
                    ui.painter().text(
                        badge.center(),
                        Align2::CENTER_CENTER,
                        "AI",
                        FontId::new(8.0, FontFamily::Proportional),
                        Color32::from_rgb(0x0B, 0x18, 0x1A),
                    );
                }
                y += 32.0;

                if expanded {
                    for &child in group.children() {
                        let child_rect = Rect::from_min_size(Pos2::new(row_x, y), Vec2::new(row_w, 24.0));
                        let chit = child_rect.intersect(tree_rect);
                        let cresp = if chit.is_positive() {
                            ui.interact(chit, egui::Id::NULL.with(("ed_tchild", child as usize)), Sense::click())
                        } else {
                            ui.interact(Rect::NOTHING, egui::Id::NULL.with(("ed_tchild", child as usize)), Sense::hover())
                        };
                        let selected = state.selected_tree_child == child;
                        if cresp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if cresp.clicked() {
                            state.selected_tree_child = child;
                        }
                        // Exact CapCut 10.0 `VETreeNewSubCellItem.qml:90-100`:
                        // Idle background is ALWAYS transparent (`LVColor.Clear`) even when selected;
                        // subtle `#343437` (`Black5_Btn_Level2`) highlight appears ONLY on hover.
                        // Text uses `LVFont.SubtitleSemibold11`, cyan when selected, crisp `Text_Primary` otherwise.
                        let cbg = if cresp.hovered() {
                            let c = Color32::from_rgb(0x34, 0x34, 0x37);
                            ui.painter().rect_filled(child_rect, CornerRadius::same(4), c);
                            c
                        } else {
                            panel_bg
                        };
                        let cfg = if selected {
                            rgb(EditorPalette::BRAND_CYAN)
                        } else {
                            rgb(EditorPalette::TEXT_PRIMARY)
                        };
                        // Exact CapCut 10.0 `VETreeNewMainCellItem.qml:23` & `VETreeNewSubCellItem.qml:99`:
                        // both parent & child rows share `LVFont.SubtitleSemibold11` (`11.0px`, crisp uniform weight).
                        let weight = if selected {
                            CtWeight::Medium
                        } else {
                            CtWeight::Regular
                        };
                        let max_lbl_w = (child_rect.width() - 14.0).max(24.0);
                        let raw_lbl = child.label();
                        let disp_lbl = if cleartype_text.measure_width(ui, raw_lbl, 11.0, weight, cfg, cbg) <= max_lbl_w {
                            raw_lbl.to_owned()
                        } else {
                            let mut s = String::new();
                            for ch in raw_lbl.chars() {
                                let cand = format!("{s}{ch}...");
                                if cleartype_text.measure_width(ui, &cand, 11.0, weight, cfg, cbg) > max_lbl_w {
                                    break;
                                }
                                s.push(ch);
                            }
                            format!("{s}...")
                        };
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(child_rect.min.x + 8.0, child_rect.center().y.round()),
                            &disp_lbl,
                            11.0,
                            weight,
                            cfg,
                            cbg,
                        );
                        if disp_lbl != raw_lbl && cresp.hovered() {
                            cresp.clone().on_hover_text(raw_lbl);
                        }
                        y += 32.0;
                    }
                }
            }

            // CapCut 10.0 `NewVETree.qml:52-64` top & bottom scroll fades + slim vertical scrollbar.
            if ui_state.media_tree_scroll_y > 0.5 {
                let fade_top = tree_rect.min.y;
                let fade_bot = (tree_rect.min.y + 16.0).min(tree_rect.max.y);
                let steps = 8usize;
                let band_h = (fade_bot - fade_top) / steps as f32;
                for step in 0..steps {
                    let t = 1.0 - (step as f32 + 0.5) / steps as f32;
                    let alpha = (t * t * 235.0).round().clamp(0.0, 255.0) as u8;
                    let y0 = fade_top + band_h * step as f32;
                    let y1 = (y0 + band_h + 0.5).min(fade_bot);
                    ui.painter().rect_filled(
                        Rect::from_min_max(
                            Pos2::new(tree_rect.min.x, y0),
                            Pos2::new(tree_rect.max.x - 6.0, y1),
                        ),
                        CornerRadius::ZERO,
                        Color32::from_rgba_unmultiplied(panel_bg.r(), panel_bg.g(), panel_bg.b(), alpha),
                    );
                }
            }
            if ui_state.media_tree_scroll_y < tree_max_scroll - 0.5 {
                super::text_yours_ui::paint_vertical_scroll_fade(
                    ui.painter(),
                    tree_rect.min.x,
                    tree_rect.max.x - 6.0,
                    (tree_rect.max.y - 18.0).max(tree_rect.min.y),
                    tree_rect.max.y,
                    8,
                    235.0,
                    panel_bg,
                );
            }
            super::text_yours_ui::paint_left_tree_scrollbar(
                ui,
                tree_rect,
                tree_content_h,
                tree_max_scroll,
                ui_state.media_tree_scroll_y,
            );
        });
    }

    // --- 1C. Right Content Area (`LocalMediaImport2.qml`: 12px padding -> 325×161 dropzone + 18px divider + 80px 3 cards) ---
    let pad_x = 12.0;
    let pad_top = 12.0;
    let pad_bot = 12.0;
    let inner = Rect::from_min_max(
        Pos2::new(content_rect.min.x + pad_x + 1.0, content_rect.min.y + pad_top),
        Pos2::new(content_rect.max.x - pad_x, content_rect.max.y - pad_bot),
    );
    if !inner.is_positive() {
        return;
    }

    if !(state.active_media_tab == MediaMainTab::Media
        && state.selected_tree_child == MediaTreeChild::Media
        && !state.imported_media.is_empty())
    {
        if ui_state.media_preview_axis_hover.is_some() {
            ui_state.media_preview_axis_hover = None;
            ui_state.media_preview_still_key = None;
            ui_state.player_still_req_key = None;
        }
        ui_state.media_preview_axis_suppressed = false;
        ui_state.media_preview_axis_last_pos = None;
        ui_state.media_preview_ended_by_hover = false;
        ui_state.media_thumb_was_hovered = false;
    }

    if state.active_media_tab == MediaMainTab::Media
        && state.selected_tree_child == MediaTreeChild::Media
        && !state.imported_media.is_empty()
    {
        // CapCut 10.0 `LocalMediaImport.qml` populated toolbar:
        // Left: `+ Import` (`72×24`, `#3B3B3B`, dashed `[1,2]` -> `[2,1]` border, 12px cyan `+`, `5px` gap)
        //       + `8px` gap + `Record` (`64×24`, `#3B3B3B`, 14×14 camera, `#FFFFFF` label).
        // Right (`rightFunctionBar`, `width: 130`, `rightMargin: 12`):
        //       `Search` (`24×24`) `sep` (`1×8`) | `sep_ai` | `Grid/List` (`24×24`) | `Sort v` (`32×24`) | `Filter v` (`32×24`).
        let tb_layout = compute_media_toolbar_layout(content_rect);
        let top_y = tb_layout.top_y;
        let left_x = tb_layout.left_x;
        let btn_h = tb_layout.btn_h;
        let bar_cy = (top_y + btn_h * 0.5).round();

        // Rightmost `Filter v` button is present in both normal & search modes.
        let filter_rect = tb_layout.filter_btn;
        let imp_btn_rect = tb_layout.import_btn;
        let sort_btn_rect = tb_layout.sort_btn.unwrap_or(filter_rect);
        let toolbar_blank_gap = if ui_state.media_search_open {
            Rect::NOTHING
        } else {
            tb_layout.blank_gap
        };

        if ui_state.media_search_open {
            // CapCut `MaterialAISearchBar` (`Search media` + right `Filter v` button).
            let search_rect = Rect::from_min_max(
                Pos2::new(left_x, top_y),
                Pos2::new((filter_rect.min.x - 4.0).max(left_x + 80.0), top_y + btn_h),
            );
            let search_bg = Color32::from_rgb(0x14, 0x14, 0x14);
            ui.painter().rect(
                search_rect,
                CornerRadius::same(4),
                search_bg,
                Stroke::new(1.0, Color32::from_rgb(0x36, 0x36, 0x39)),
                StrokeKind::Inside,
            );
            ui.painter().image(
                editor_icons.media_bar_search.id(),
                Rect::from_center_size(
                    Pos2::new((search_rect.min.x + 12.0).round(), search_rect.center().y.round()),
                    Vec2::splat(13.0),
                ),
                uv,
                Color32::from_rgb(0x64, 0x64, 0x6A),
            );

            let is_empty = ui_state.media_search_query.is_empty();
            if is_empty {
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new((search_rect.min.x + 24.0).round(), search_rect.center().y.round()),
                    "Search media",
                    10.5,
                    CtWeight::Regular,
                    Color32::from_rgb(0x74, 0x76, 0x74),
                    search_bg,
                );
            }
            let edit_rect = Rect::from_min_max(
                Pos2::new((search_rect.min.x + 20.0).round(), (search_rect.min.y + 5.0).round()),
                Pos2::new(
                    (search_rect.max.x - if is_empty { 6.0 } else { 22.0 }).max(search_rect.min.x + 24.0),
                    (search_rect.max.y - 3.0).round(),
                ),
            );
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
                    egui::TextEdit::singleline(&mut ui_state.media_search_query)
                        .id(egui::Id::NULL.with("ed_media_search_input"))
                        .frame(egui::Frame::NONE)
                        .margin(egui::Margin::ZERO)
                        .desired_width(edit_rect.width())
                        .font(FontId::new(10.5, FontFamily::Proportional))
                        .text_color(Color32::from_rgb(0xE0, 0xE0, 0xE0)),
                );
                if ui_state.media_search_focus_req {
                    edit.request_focus();
                    ui_state.media_search_focus_req = false;
                }
                has_focus = edit.has_focus();
                if has_focus && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    ui_state.media_search_query.clear();
                    ui_state.media_search_open = false;
                }
            });
            if is_empty && has_focus {
                let blink_on = ((now * 2.0).floor() as i64) % 2 == 0;
                if blink_on {
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            Pos2::new((search_rect.min.x + 20.0).round(), (search_rect.min.y + 6.0).round()),
                            Vec2::new(1.0, 12.0),
                        ),
                        CornerRadius::ZERO,
                        Color32::from_rgb(0xE5, 0xE5, 0xE5),
                    );
                }
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
            }
            if !is_empty {
                let clr_rect = Rect::from_center_size(
                    Pos2::new((search_rect.max.x - 10.0).round(), search_rect.center().y.round()),
                    Vec2::splat(14.0),
                );
                let clr_resp = ui.interact(clr_rect, egui::Id::NULL.with("ed_media_search_clr"), Sense::click());
                if clr_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let cc = clr_rect.center();
                ui.painter().circle_filled(cc, 6.0, Color32::from_rgb(0x2D, 0x2D, 0x31));
                ui.painter().line_segment(
                    [Pos2::new(cc.x - 2.5, cc.y - 2.5), Pos2::new(cc.x + 2.5, cc.y + 2.5)],
                    Stroke::new(1.1, Color32::from_rgb(0xA0, 0xA0, 0xA6)),
                );
                ui.painter().line_segment(
                    [Pos2::new(cc.x + 2.5, cc.y - 2.5), Pos2::new(cc.x - 2.5, cc.y + 2.5)],
                    Stroke::new(1.1, Color32::from_rgb(0xA0, 0xA0, 0xA6)),
                );
                if clr_resp.clicked() {
                    ui_state.media_search_query.clear();
                    ui_state.media_search_open = false;
                }
            } else if ui.input(|i| {
                i.pointer.primary_pressed()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|p| !search_rect.contains(p) && !filter_rect.contains(p))
            }) {
                ui_state.media_search_open = false;
            }
        } else {
            // Compact `[+ Import]` button (`72×24`, `LVColor.Fill_Button_Level2` `#3B3B3B`,
            // hover `#4F4F4F`, subtle dashed `White1A` border `[2, 1]` from `dashPattern: [1, 2]`).
            let imp_btn_resp = ui.interact(imp_btn_rect, egui::Id::NULL.with("ed_imp_bar_btn"), Sense::click());
            let imp_btn_bg = if imp_btn_resp.is_pointer_button_down_on() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x30, 0x30, 0x30)
            } else if imp_btn_resp.hovered() || ui_state.media_import_menu_open {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x4F, 0x4F, 0x4F)
            } else {
                Color32::from_rgb(0x3B, 0x3B, 0x3B)
            };
            ui.painter()
                .rect_filled(imp_btn_rect.shrink(0.5), CornerRadius::same(4), imp_btn_bg);
            paint_dashed_rounded_rect(
                ui.painter(),
                imp_btn_rect.shrink(0.5),
                3.5,
                1.0,
                Color32::from_rgba_unmultiplied(0xFA, 0xFA, 0xFA, 0x16),
                2.0,
                1.0,
            );
            let imp_label_w = cleartype_text.measure_width(
                ui,
                "Import",
                12.0,
                CtWeight::SemiBold,
                rgb(EditorPalette::TEXT_PRIMARY),
                imp_btn_bg,
            );
            let imp_row_w = (12.0 + 5.0 + imp_label_w).round();
            let imp_row_x = (imp_btn_rect.min.x + (imp_btn_rect.width() - imp_row_w) * 0.5).round();
            let imp_ic_c = Pos2::new((imp_row_x + 6.0).round(), bar_cy);
            ui.painter()
                .circle_filled(imp_ic_c, 6.0, rgb(EditorPalette::BRAND_CYAN));
            ui.painter().image(
                editor_icons.media_bar_import_plus.id(),
                Rect::from_center_size(imp_ic_c, Vec2::splat(12.0)),
                uv,
                Color32::WHITE,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new((imp_row_x + 12.0 + 5.0).round(), bar_cy),
                "Import",
                12.0,
                CtWeight::SemiBold,
                rgb(EditorPalette::TEXT_PRIMARY),
                imp_btn_bg,
            );
            if imp_btn_resp.clicked() {
                ui_state.media_import_menu_open = !ui_state.media_import_menu_open;
                ui_state.media_sort_menu_open = false;
                ui_state.media_filter_menu_open = false;
            }

            // Compact `[Record]` button (`64×24`, `VEShellButton` `LVColor.White0A_Btn_Level2` `#3B3B3B`).
            let rec_btn_rect = tb_layout.record_btn;
            let rec_btn_resp = ui.interact(rec_btn_rect, egui::Id::NULL.with("ed_rec_bar_btn"), Sense::click());
            let rec_btn_bg = if rec_btn_resp.is_pointer_button_down_on() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x30, 0x30, 0x30)
            } else if rec_btn_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x4F, 0x4F, 0x4F)
            } else {
                Color32::from_rgb(0x3B, 0x3B, 0x3B)
            };
            ui.painter().rect_filled(rec_btn_rect, CornerRadius::same(4), rec_btn_bg);
            ui.painter().image(
                editor_icons.media_bar_record.id(),
                Rect::from_center_size(
                    Pos2::new((rec_btn_rect.min.x + 11.0).round(), bar_cy),
                    Vec2::splat(14.0),
                ),
                uv,
                Color32::WHITE,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new((rec_btn_rect.min.x + 20.0).round(), bar_cy),
                "Record",
                12.0,
                CtWeight::SemiBold,
                Color32::WHITE,
                rec_btn_bg,
            );
            if rec_btn_resp.clicked() {
                ui_state.screen_recorder.open_region_selector(ui.ctx());
            }

            // Crisp `1×8` vertical dividers matching `LocalMediaImport.qml` (`sep` `White0A` `#373737`,
            // `MaterialIconSeparation` `rgba(255,255,255,0.12)` `#404040`).
            let paint_crisp_sep = |sep_rect: Option<Rect>, color: Color32| {
                if let Some(sr) = sep_rect {
                    let mut mesh = egui::Mesh::default();
                    push_crisp_quad(&mut mesh, sr, color);
                    ui.painter().add(egui::Shape::mesh(mesh));
                }
            };
            paint_crisp_sep(tb_layout.sep_search, Color32::from_rgb(0x37, 0x37, 0x37));
            paint_crisp_sep(tb_layout.sep_ai_leading, Color32::from_rgb(0x40, 0x40, 0x40));
            paint_crisp_sep(tb_layout.sep_view_sort, Color32::from_rgb(0x40, 0x40, 0x40));
            paint_crisp_sep(Some(tb_layout.sep_sort_filter), Color32::from_rgb(0x40, 0x40, 0x40));

            // Sort (`≡↓ v`) button (`32×24`: `material_order_left.svg` `20×20` + `compose_right_down.svg` `8×16`).
            if let Some(s_rect) = tb_layout.sort_btn {
                let sresp = ui.interact(s_rect, egui::Id::NULL.with("ed_mbar_sort"), Sense::click());
                if sresp.is_pointer_button_down_on() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    ui.painter().rect_filled(
                        s_rect,
                        CornerRadius::same(4),
                        Color32::from_rgba_unmultiplied(0x00, 0x00, 0x00, 0x1A),
                    );
                } else if sresp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    ui.painter().rect_filled(
                        s_rect,
                        CornerRadius::same(4),
                        Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x1F),
                    );
                }
                ui.painter().image(
                    editor_icons.media_bar_sort.id(),
                    Rect::from_center_size(Pos2::new((s_rect.min.x + 12.0).round(), bar_cy), Vec2::splat(20.0)),
                    uv,
                    Color32::WHITE,
                );
                let sort_arrow = if ui_state.media_sort_menu_open {
                    editor_icons.media_bar_compose_up.id()
                } else {
                    editor_icons.media_bar_compose_down.id()
                };
                ui.painter().image(
                    sort_arrow,
                    Rect::from_center_size(Pos2::new((s_rect.min.x + 26.0).round(), bar_cy), Vec2::new(8.0, 16.0)),
                    uv,
                    Color32::WHITE,
                );
                if sresp.clicked() {
                    ui_state.media_sort_menu_open = !ui_state.media_sort_menu_open;
                    ui_state.media_filter_menu_open = false;
                    ui_state.media_import_menu_open = false;
                    ui.ctx().request_repaint();
                }
            }

            // Grid / List view toggle (`24×24`, `view_mode_grid.svg` / `view_mode_list.svg` `20×20`).
            if let Some(view_rect) = tb_layout.view_btn {
                let vresp = ui.interact(view_rect, egui::Id::NULL.with("ed_mbar_view"), Sense::click());
                if vresp.is_pointer_button_down_on() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    ui.painter().rect_filled(
                        view_rect,
                        CornerRadius::same(4),
                        Color32::from_rgba_unmultiplied(0x00, 0x00, 0x00, 0x1A),
                    );
                } else if vresp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    ui.painter().rect_filled(
                        view_rect,
                        CornerRadius::same(4),
                        Color32::from_rgba_unmultiplied(0xFA, 0xFA, 0xFA, 0x1F),
                    );
                    let tip = if ui_state.media_list_mode { "List" } else { "Grid" };
                    let tip_bg = Color32::from_rgb(0x14, 0x14, 0x16);
                    let tip_w = cleartype_text.measure_width(ui, tip, 10.5, CtWeight::Regular, Color32::WHITE, tip_bg) + 14.0;
                    let tip_pos = Pos2::new((view_rect.center().x - tip_w * 0.5).round(), (view_rect.max.y + 6.0).round());
                    egui::Area::new(egui::Id::NULL.with("ed_mbar_view_tip"))
                        .order(egui::Order::Tooltip)
                        .fixed_pos(tip_pos)
                        .interactable(false)
                        .show(ui.ctx(), |ui| {
                            let (tr, _) = ui.allocate_exact_size(Vec2::new(tip_w, 22.0), Sense::hover());
                            ui.painter().rect(
                                tr,
                                CornerRadius::same(4),
                                tip_bg,
                                Stroke::new(1.0, Color32::from_rgb(0x2E, 0x2E, 0x32)),
                                StrokeKind::Inside,
                            );
                            cleartype_text.paint_center_w(ui, tr.center(), tip, 10.5, CtWeight::Regular, Color32::WHITE, tip_bg);
                        });
                }
                let vtex = if ui_state.media_list_mode {
                    editor_icons.media_bar_list.id()
                } else {
                    editor_icons.media_bar_grid.id()
                };
                ui.painter().image(
                    vtex,
                    Rect::from_center_size(view_rect.center(), Vec2::splat(20.0)),
                    uv,
                    Color32::WHITE,
                );
                if vresp.clicked() {
                    ui_state.media_list_mode = !ui_state.media_list_mode;
                }
            }

            // Search button (`24×24`, `HomeScene/resources/searchBtn.svg` `25×25`).
            if let Some(srch_rect) = tb_layout.search_btn {
                let qresp = ui.interact(srch_rect, egui::Id::NULL.with("ed_mbar_search"), Sense::click());
                if qresp.is_pointer_button_down_on() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    ui.painter().rect_filled(
                        srch_rect,
                        CornerRadius::same(4),
                        Color32::from_rgb(0x1C, 0x1C, 0x1E),
                    );
                } else if qresp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    ui.painter().rect_filled(
                        srch_rect,
                        CornerRadius::same(4),
                        Color32::from_rgba_unmultiplied(0xFA, 0xFA, 0xFA, 0x14),
                    );
                }
                ui.painter().image(
                    editor_icons.media_bar_search_btn.id(),
                    srch_rect,
                    uv,
                    Color32::WHITE,
                );
                if qresp.clicked() {
                    ui_state.media_search_open = true;
                    ui_state.media_search_focus_req = true;
                    ui_state.media_sort_menu_open = false;
                    ui_state.media_filter_menu_open = false;
                    ui_state.media_import_menu_open = false;
                }
            }
        }

        // Rightmost `Filter v` button (`MaterialCommonFilterButton`: `32×24`, `filter_left.svg` `20×20`
        // + `compose_right_down.svg` `8×16`, always rendered in both normal & search modes).
        let fresp = ui.interact(filter_rect, egui::Id::NULL.with("ed_mbar_filter"), Sense::click());
        if fresp.is_pointer_button_down_on() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            ui.painter().rect_filled(
                filter_rect,
                CornerRadius::same(4),
                Color32::from_rgba_unmultiplied(0x00, 0x00, 0x00, 0x1A),
            );
        } else if fresp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            ui.painter().rect_filled(
                filter_rect,
                CornerRadius::same(4),
                Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x1F),
            );
        }
        let filter_active = ui_state.media_filter_kind != 0;
        let filter_tex = if filter_active {
            editor_icons.media_bar_filter_active.id()
        } else {
            editor_icons.media_bar_filter.id()
        };
        ui.painter().image(
            filter_tex,
            Rect::from_center_size(Pos2::new((filter_rect.min.x + 12.0).round(), bar_cy), Vec2::splat(20.0)),
            uv,
            Color32::WHITE,
        );
        let filter_arrow = match (filter_active, ui_state.media_filter_menu_open) {
            (false, false) => editor_icons.media_bar_compose_down.id(),
            (false, true) => editor_icons.media_bar_compose_up.id(),
            (true, false) => editor_icons.media_bar_compose_down_cyan.id(),
            (true, true) => editor_icons.media_bar_compose_up_cyan.id(),
        };
        ui.painter().image(
            filter_arrow,
            Rect::from_center_size(Pos2::new((filter_rect.min.x + 26.0).round(), bar_cy), Vec2::new(8.0, 16.0)),
            uv,
            Color32::WHITE,
        );
        if fresp.clicked() {
            ui_state.media_filter_menu_open = !ui_state.media_filter_menu_open;
            ui_state.media_sort_menu_open = false;
            ui_state.media_import_menu_open = false;
            ui.ctx().request_repaint();
        }

        // Pre-block grid hover, click, and marquee whenever the pointer is over an open Media
        // toolbar popup (`AddAssetSourceMenu` / `SortMenu` / `filterModeOptionMenu`) so clicking
        // a popup row never clicks through onto cards or blank grid space underneath.
        let pre_over_open_toolbar_popup = {
            let mut open_rects: [Option<Rect>; 3] = [None, None, None];
            if ui_state.media_import_menu_open && !ui_state.media_search_open {
                open_rects[0] = Some(
                    compute_media_import_popup_layout(compute_media_import_popup_pos_for_toolbar(
                        imp_btn_rect,
                    ))
                    .pop_rect,
                );
            }
            if ui_state.media_sort_menu_open && !ui_state.media_search_open {
                open_rects[1] = Some(compute_media_sort_popup_rect(sort_btn_rect, content_rect));
            }
            if ui_state.media_filter_menu_open {
                open_rects[2] = Some(compute_media_filter_popup_rect(filter_rect));
            }
            ui.input(|i| {
                let pts = [
                    i.pointer.hover_pos(),
                    i.pointer.interact_pos(),
                    i.pointer.press_origin(),
                ];
                open_rects.iter().flatten().any(|r| {
                    pts.iter().flatten().any(|p| r.contains(*p))
                })
            })
        };
        if pre_over_open_toolbar_popup {
            ui_state.media_click_over_popup = true;
        }

        // Folder breadcrumb (`LocalMediaImport2.qml:1800-1827` `Breadcrumb` `topMargin: 48, height: 16`,
        // `BreadcrumbItem.qml:59-64` `width: text + 6`, `radius: 4`, `LVColor.White0A` hover pill).
        // Root breadcrumb always reads `"All"` regardless of active Filter (`Video`/`Audio`/`Image`).
        let active_filter_label = "All";
        let all_y = (content_rect.min.y
            + MEDIA_BREADCRUMB_TOP_MARGIN
            + MEDIA_BREADCRUMB_HEIGHT * 0.5)
            .round();
        let active_folder_name = ui_state.active_media_folder_id.and_then(|fid| {
            ui_state
                .media_folders
                .iter()
                .find(|f| f.id == fid)
                .map(|f| f.name.clone())
        });
        let all_w = cleartype_text.measure_width(
            ui,
            active_filter_label,
            11.0,
            CtWeight::Medium,
            rgb(EditorPalette::TEXT_PRIMARY),
            panel_bg,
        );
        let all_rect = Rect::from_min_size(
            Pos2::new((left_x - 3.0).round(), all_y - MEDIA_BREADCRUMB_HEIGHT * 0.5),
            Vec2::new((all_w + 6.0).round(), MEDIA_BREADCRUMB_HEIGHT),
        );
        let all_hover_bg = Color32::from_rgb(0x36, 0x36, 0x36); // `LVColor.White0A` over `#262626`
        let mut breadcrumb_item_rects: Vec<Rect> = vec![all_rect];
        if active_folder_name.is_some() {
            let all_resp = ui.interact(
                all_rect,
                egui::Id::NULL.with("ed_media_crumb_all"),
                Sense::click(),
            );
            let (fg, bg) = if all_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                ui.painter().rect_filled(all_rect, CornerRadius::same(4), all_hover_bg);
                (Color32::WHITE, all_hover_bg)
            } else {
                (rgb(EditorPalette::TEXT_SECONDARY), panel_bg)
            };
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(left_x, all_y),
                active_filter_label,
                11.0,
                CtWeight::Medium,
                fg,
                bg,
            );
            if all_resp.clicked() {
                ui_state.active_media_folder_id = None;
            }
            if let Some(ref fname) = active_folder_name {
                let sep_x = (left_x + all_w + 6.0).round();
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(sep_x, all_y),
                    ">",
                    10.5,
                    CtWeight::Regular,
                    rgb(EditorPalette::TEXT_MUTED),
                    panel_bg,
                );
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(sep_x + 12.0, all_y),
                    fname,
                    11.0,
                    CtWeight::Medium,
                    rgb(EditorPalette::TEXT_PRIMARY),
                    panel_bg,
                );
            }
        } else {
            let all_resp = ui.interact(
                all_rect,
                egui::Id::NULL.with("ed_media_crumb_all_root"),
                Sense::click(),
            );
            let bg = if all_resp.hovered() && ui_state.media_marquee.is_none() {
                ui.painter().rect_filled(all_rect, CornerRadius::same(4), all_hover_bg);
                all_hover_bg
            } else {
                panel_bg
            };
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(left_x, all_y),
                active_filter_label,
                11.0,
                CtWeight::Medium,
                rgb(EditorPalette::TEXT_PRIMARY),
                bg,
            );
            // Compact folder filter chips inline beside `All` whenever folders exist.
            let mut chip_x = (left_x + all_w + 10.0).round();
            let folders_snap: Vec<(u64, String, usize)> = ui_state
                .media_folders
                .iter()
                .map(|f| (f.id, f.name.clone(), f.media_ids.len()))
                .collect();
            for (fid, fname, count) in folders_snap {
                let chip_label = format!("{fname} ({count})");
                let cw = cleartype_text.measure_width(
                    ui,
                    &chip_label,
                    10.0,
                    CtWeight::Regular,
                    rgb(EditorPalette::TEXT_SECONDARY),
                    Color32::from_rgb(0x2A, 0x2A, 0x2E),
                ) + 12.0;
                if chip_x + cw > content_rect.max.x - 10.0 {
                    break;
                }
                let crect = Rect::from_min_size(
                    Pos2::new(chip_x, all_y - 8.0),
                    Vec2::new(cw.round(), 16.0),
                );
                breadcrumb_item_rects.push(crect);
                let cresp = ui.interact(
                    crect,
                    egui::Id::NULL.with(("ed_media_folder_chip", fid)),
                    Sense::click(),
                );
                let cbg = if cresp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    Color32::from_rgb(0x38, 0x38, 0x3E)
                } else {
                    Color32::from_rgb(0x2A, 0x2A, 0x2E)
                };
                ui.painter().rect_filled(crect, CornerRadius::same(4), cbg);
                cleartype_text.paint_center_w(
                    ui,
                    crect.center().round(),
                    &chip_label,
                    10.0,
                    CtWeight::Regular,
                    rgb(EditorPalette::TEXT_SECONDARY),
                    cbg,
                );
                if cresp.clicked() {
                    ui_state.active_media_folder_id = Some(fid);
                }
                chip_x = crect.max.x + 6.0;
            }
        }

        // Bottom 41px `AI clipper` bar (`roughCutEnter`, `LocalMediaImport2.qml:964-1054` +
        // `AIClipperStatusBar.qml`). Starts 1px right of `tree_rect.max.x` so the vertical sidebar
        // divider (`#0E0E10`) runs unbroken all the way to the bottom of the Media panel.
        let clipper_rect = Rect::from_min_max(
            Pos2::new(
                content_rect.min.x + 1.0,
                (content_rect.max.y - AI_CLIPPER_CONTAINER_HEIGHT).max(all_y + 20.0).round(),
            ),
            content_rect.max,
        );

        // Filter & sort visible media indices.
        let active_folder_ids: Option<Vec<u64>> = ui_state.active_media_folder_id.and_then(|fid| {
            ui_state
                .media_folders
                .iter()
                .find(|f| f.id == fid)
                .map(|f| f.media_ids.clone())
        });
        let query_lc = ui_state.media_search_query.trim().to_ascii_lowercase();
        let mut visible_indices: Vec<usize> = state
            .imported_media
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                let folder_ok = active_folder_ids
                    .as_ref()
                    .is_none_or(|ids| ids.contains(&a.id));
                let kind_ok = match ui_state.media_filter_kind {
                    1 => a.kind == MediaAssetKind::Video,
                    2 => a.kind == MediaAssetKind::Audio,
                    3 => a.kind == MediaAssetKind::Photo,
                    _ => true,
                };
                let query_ok =
                    query_lc.is_empty() || a.file_name.to_ascii_lowercase().contains(&query_lc);
                folder_ok && kind_ok && query_ok
            })
            .map(|(i, _)| i)
            .collect();
        visible_indices.sort_by(|&ai, &bi| {
            compare_media_assets_capcut(
                &state.imported_media[ai],
                &state.imported_media[bi],
                ui_state.media_sort_field,
                ui_state.media_sort_latest_first,
            )
        });

        // Scrollable media asset area matching `LocalMediaImport2.qml:831-866` + `MediaInfoView.qml`:
        // `collectionListView.anchors.top = breadcrumb.bottom` (`all_y + 8.0` = `content_rect.min.y + 64.0`)
        // with `gridview.topMargin = 8.0` above Row 1 (`content_rect.min.y + 72.0`).
        // Grid mode (`120×80`, `r=8`, `col_gap=16`, `row_pitch=112`) OR Filmstrip List mode
        // (`full_w × 46`, `50px` tiles, `r=8`, `row_pitch=78 = 46 + 32`).
        let (_, grid_rect) = compute_media_grid_rect(content_rect, clipper_rect.min.y);
        let usable_w = (grid_rect.width() - 24.0).max(120.0);
        let (card_w, thumb_h, thumb_radius, cols, col_gap, row_gap) = if ui_state.media_list_mode {
            (
                usable_w,
                MEDIA_LIST_CARD_H,
                MEDIA_LIST_CARD_RADIUS,
                1_usize,
                0.0,
                MEDIA_LIST_ROW_GAP,
            )
        } else {
            let cw = 120.0;
            let cg = 16.0;
            let c = (((usable_w + cg) / (cw + cg)).floor() as usize).max(1);
            (cw, 80.0, 8_u8, c, cg, 14.0)
        };
        let card_h = thumb_h + 18.0;
        let rows = visible_indices.len().div_ceil(cols);
        let total_grid_h = if rows == 0 {
            0.0
        } else {
            MEDIA_GRID_TOP_MARGIN + (rows as f32) * card_h + ((rows - 1) as f32) * row_gap + 16.0
        };
        let max_grid_scroll = (total_grid_h - grid_rect.height()).max(0.0);
        let mut grid_scrolled_this_frame = false;
        let now_time = ui.input(|i| i.time);
        if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| grid_rect.contains(p))) {
            let dy = ui.input(|i| i.smooth_scroll_delta.y);
            if dy.abs() > 0.1 {
                let prev = ui_state.media_grid_scroll_y;
                ui_state.media_grid_scroll_y =
                    (ui_state.media_grid_scroll_y - dy).clamp(0.0, max_grid_scroll);
                grid_scrolled_this_frame = (ui_state.media_grid_scroll_y - prev).abs() > 0.01;
            }
        } else {
            ui_state.media_grid_scroll_y = ui_state.media_grid_scroll_y.clamp(0.0, max_grid_scroll);
        }

        // Interactive CapCut `VECollectionView` vertical scrollbar (`ScrollBar.vertical`, `6px` pill,
        // `frame_005.png`): process track/thumb drag BEFORE computing `card_entries` so scrolling has
        // zero 1-frame lag and never triggers marquee or blank-grid deselection.
        let mut scrollbar_hovered = false;
        let mut scrollbar_interacting = false;
        if let Some((sb_visual, sb_hit)) = compute_media_vertical_scrollbar(
            grid_rect,
            total_grid_h,
            ui_state.media_grid_scroll_y,
            max_grid_scroll,
        ) {
            let sb_resp = ui.interact(
                sb_hit,
                egui::Id::NULL.with("ed_media_grid_vscroll"),
                Sense::click_and_drag(),
            );
            scrollbar_hovered = sb_resp.hovered();
            let sb_down = sb_resp.is_pointer_button_down_on() || sb_resp.dragged();
            if sb_down && ui_state.media_grid_scrollbar_drag_offset.is_none() {
                let origin = ui
                    .input(|i| i.pointer.press_origin())
                    .or_else(|| sb_resp.interact_pointer_pos());
                if let Some(p) = origin {
                    ui_state.media_grid_scrollbar_drag_offset = if sb_visual.contains(p) {
                        Some(p.y - sb_visual.min.y)
                    } else {
                        Some(sb_visual.height() * 0.5)
                    };
                }
            }
            if sb_down || sb_resp.clicked() {
                scrollbar_interacting = true;
                let track_top = sb_hit.min.y;
                let usable = (sb_hit.height() - sb_visual.height()).max(1.0);
                let grab = ui_state
                    .media_grid_scrollbar_drag_offset
                    .unwrap_or(sb_visual.height() * 0.5);
                let ptr_pos = sb_resp
                    .interact_pointer_pos()
                    .or_else(|| ui.input(|i| i.pointer.latest_pos()));
                if let Some(p) = ptr_pos {
                    let frac = ((p.y - grab - track_top) / usable).clamp(0.0, 1.0);
                    ui_state.media_grid_scroll_y = (frac * max_grid_scroll).clamp(0.0, max_grid_scroll);
                    grid_scrolled_this_frame = true;
                }
            }
            if sb_resp.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
                ui_state.media_grid_scrollbar_drag_offset = None;
            }
            if scrollbar_hovered || scrollbar_interacting {
                ui_state.media_grid_last_scroll_at = now_time;
            }
        } else {
            ui_state.media_grid_scrollbar_drag_offset = None;
        }
        if grid_scrolled_this_frame {
            ui_state.media_grid_last_scroll_at = now_time;
        }

        // Advance active Media marquee drag & edge auto-scroll FIRST (`VECollectionView.qml:228-246`)
        // so `card_entries`, selection highlights, `"N items selected"` footer, and painted cards all
        // reflect the updated `media_grid_scroll_y` on the exact same frame (zero 1-frame lag).
        let mut marquee_logical_box: Option<Rect> = None;
        let mut marquee_selection_params: Option<(Rect, bool, Vec<u64>)> = None;
        if ui_state.dragging_media_id.is_some()
            || ui_state.media_click_over_popup
            || scrollbar_interacting
        {
            ui_state.media_marquee = None;
        } else if let Some(ref mut m) = ui_state.media_marquee {
            let (down, latest_pos, escape, dt) = ui.input(|i| {
                (
                    i.pointer.primary_down(),
                    i.pointer.latest_pos(),
                    i.key_pressed(egui::Key::Escape),
                    i.stable_dt.clamp(0.001, 0.05),
                )
            });
            if escape || !down {
                ui_state.media_marquee = None;
            } else {
                if let Some(p) = latest_pos {
                    m.current_pos = p;
                }
                if !m.active && m.current_pos.distance(m.start_pos) >= MEDIA_MARQUEE_THRESHOLD_PX {
                    m.active = true;
                }
                if m.active {
                    let auto_dy = compute_media_marquee_auto_scroll_delta(
                        m.current_pos.y,
                        grid_rect,
                        ui_state.media_grid_scroll_y,
                        max_grid_scroll,
                        dt,
                    );
                    if auto_dy.abs() > 0.0 {
                        ui_state.media_grid_scroll_y =
                            (ui_state.media_grid_scroll_y + auto_dy).clamp(0.0, max_grid_scroll);
                        grid_scrolled_this_frame = true;
                    }
                    let logical_box = compute_media_marquee_box_rect(
                        m.start_pos,
                        m.start_scroll_y,
                        m.current_pos,
                        ui_state.media_grid_scroll_y,
                        grid_rect,
                    );
                    marquee_logical_box = Some(logical_box);
                    marquee_selection_params =
                        Some((logical_box, m.additive, m.base_selection.clone()));
                    ui.ctx().request_repaint();
                }
            }
        }

        // Precompute card layout rects at the post-auto-scroll `media_grid_scroll_y`.
        let card_entries: Vec<(u64, Rect, Rect)> = visible_indices
            .iter()
            .enumerate()
            .map(|(v_idx, &asset_idx)| {
                let col = v_idx % cols;
                let row = v_idx / cols;
                let cx = (left_x + (col as f32) * (card_w + col_gap)).round();
                let cy = (grid_rect.min.y + MEDIA_GRID_TOP_MARGIN - ui_state.media_grid_scroll_y
                    + (row as f32) * (card_h + row_gap))
                    .round();
                let thumb_rect = Rect::from_min_size(Pos2::new(cx, cy), Vec2::new(card_w, thumb_h));
                let card_rect = Rect::from_min_size(Pos2::new(cx, cy), Vec2::new(card_w, card_h));
                (state.imported_media[asset_idx].id, thumb_rect, card_rect)
            })
            .collect();

        if let Some((logical_box, additive, base_selection)) = marquee_selection_params {
            // CapCut `VECollectionView` + `MediaInfoView.qml:59`: item delegate bounds match
            // `thumb_rect` (`46px` List / `80px` Grid); `titleItem` sits outside `VEDataItem`.
            let pairs: Vec<(u64, Rect)> =
                card_entries.iter().map(|&(id, tr, _)| (id, tr)).collect();
            let next_sel =
                compute_media_marquee_selected_ids(logical_box, &pairs, additive, &base_selection);
            let was_previewing = state.selected_media_id.is_some();
            state.set_media_box_selection(next_sel);
            if was_previewing {
                state.is_playing = false;
                state.preview_time_secs = 0.0;
                ui_state.reset_player_cache();
            }
        }
        let media_marquee_box = marquee_logical_box;
        let marquee_active = media_marquee_box.is_some();

        // Deferred Media card selection/seek/autoplay event + right-click context menu + hover tooltips.
        let mut media_action: Option<(u64, MediaCardClickOutcome)> = None;
        let mut media_ctrl_toggle: Option<u64> = None;
        let mut media_shift_range: Option<u64> = None;
        let mut media_context_open: Option<(u64, Pos2)> = None;
        let mut rough_cut_tooltip: Option<(Pos2, String)> = None;
        let mut add_btn_tooltip: Option<(u64, Pos2)> = None;
        let mut filename_tooltip: Option<(u64, Pos2, String)> = None;
        let mut add_btn_add: Option<(u64, f32, f32)> = None;
        let mut drag_candidate: Option<MediaDragCandidate> = None;
        let mut hovered_media_preview: Option<(u64, f64)> = None;
        let mut pointer_in_any_media_thumb = false;
        let dragging_media = ui_state.dragging_media_id.is_some();
        let mut hit_any_media_card = scrollbar_interacting || scrollbar_hovered;
        let (ctrl_mod, shift_mod, prim_pressed, sec_pressed, press_origin_pos, latest_pointer_pos, interact_pointer_pos) =
            ui.input(|i| {
                (
                    i.modifiers.ctrl || i.modifiers.command,
                    i.modifiers.shift,
                    i.pointer.primary_pressed(),
                    i.pointer.secondary_pressed(),
                    media_press_origin_for_hit(i.pointer.press_origin(), i.pointer.interact_pos()),
                    i.pointer.latest_pos().or_else(|| i.pointer.interact_pos()),
                    i.pointer.interact_pos(),
                )
            });
        let press_frame = prim_pressed || sec_pressed;
        let card_hit_pos = if press_frame {
            press_origin_pos
        } else {
            interact_pointer_pos
        };
        ui.scope_builder(egui::UiBuilder::new().max_rect(grid_rect), |ui| {
            ui.set_clip_rect(grid_rect);
            if visible_indices.is_empty() {
                cleartype_text.paint_center_w(
                    ui,
                    grid_rect.center(),
                    media_empty_filter_label(ui_state.media_filter_kind, !query_lc.is_empty()),
                    11.0,
                    CtWeight::Regular,
                    rgb(EditorPalette::TEXT_MUTED),
                    panel_bg,
                );
            }
            for (v_idx, &asset_idx) in visible_indices.iter().enumerate() {
                let asset = &state.imported_media[asset_idx];
                let (_, thumb_rect, card_rect) = card_entries[v_idx];
                let cx = thumb_rect.min.x;
                let is_selected = state.is_media_selected(asset.id);
                // CapCut `MediaInfoView.qml:59, 634-644` + `ResourceInfoView.qml:17-20`:
                // `ResourceInfoView` (`VEDataItem`) height is strictly `thumb_rect` (`46px` List / `80px` Grid);
                // `titleItem` (filename row below thumbnail) sits outside `parent.bottom` with `mouse.accepted = false`.
                // Clicking on the filename row or in the gap above/below `thumb_rect` falls through to
                // `VECollectionView` (`onClicked -> updateSelectedItem`) and immediately deselects + stops playback.
                // Only extend horizontal hit keep-zone by `±5px` for outside trim handles when selected.
                let keep_rect = if is_selected {
                    thumb_rect.expand2(Vec2::new(5.0, 0.0)).intersect(grid_rect)
                } else {
                    thumb_rect.intersect(grid_rect)
                };
                if card_hit_pos.is_some_and(|p| keep_rect.contains(p)) {
                    hit_any_media_card = true;
                }
                let is_preview_selected = state.selected_media_id == Some(asset.id);
                let is_dragging_this = ui_state.dragging_media_id == Some(asset.id)
                    || ui_state.dragging_media_ids.contains(&asset.id);
                let show_selected_chrome = is_selected && !is_dragging_this;
                let (mut in_ratio, mut out_ratio) = ui_state
                    .media_trim_ranges
                    .get(&asset.id)
                    .copied()
                    .unwrap_or((0.0, 1.0));
                let sel_min_x = (thumb_rect.min.x + in_ratio * thumb_rect.width()).round();
                let sel_max_x = (thumb_rect.min.x + out_ratio * thumb_rect.width()).round();
                let mut sel_rect = Rect::from_min_max(
                    Pos2::new(sel_min_x, thumb_rect.min.y),
                    Pos2::new(sel_max_x, thumb_rect.max.y),
                );

                // Priority interactive rough-cut trim handles (`ResourceInfoView.qml` L126-484).
                // Register the base thumbnail interaction FIRST (bottom hit layer) so outside trim
                // handles and the hover `+` (`Add to track`) circle button registered above it
                // always win hover, tooltip, and click priority (`ResourceInfoView.qml`).
                let hit_rect = thumb_rect.intersect(grid_rect);
                let resp = ui.interact(
                    hit_rect,
                    egui::Id::NULL.with(("ed_media_item", asset.id)),
                    Sense::click_and_drag(),
                );

                let mut handle_active = false;
                let mut handle_dragging = false;
                if show_selected_chrome && asset.kind != MediaAssetKind::Photo {
                    let min_span = (10.0 / thumb_rect.width().max(1.0)).min(0.4);
                    let left_hit = Rect::from_min_max(
                        Pos2::new(sel_rect.min.x - 4.0, sel_rect.min.y),
                        Pos2::new(sel_rect.min.x + 3.0, sel_rect.max.y),
                    )
                    .intersect(grid_rect);
                    let right_hit = Rect::from_min_max(
                        Pos2::new(sel_rect.max.x - 3.0, sel_rect.min.y),
                        Pos2::new(sel_rect.max.x + 4.0, sel_rect.max.y),
                    )
                    .intersect(grid_rect);
                    let l_resp = ui.interact(
                        left_hit,
                        egui::Id::NULL.with(("ed_media_trim_l", asset.id)),
                        Sense::drag(),
                    );
                    let r_resp = ui.interact(
                        right_hit,
                        egui::Id::NULL.with(("ed_media_trim_r", asset.id)),
                        Sense::drag(),
                    );
                    if l_resp.hovered() || l_resp.dragged() {
                        ui.ctx()
                            .set_cursor_image(Some(editor_icons.cursor_cut_left.clone()));
                        handle_active = true;
                        if !press_frame || press_origin_pos.is_some_and(|p| left_hit.contains(p)) {
                            hit_any_media_card = true;
                        }
                    } else if r_resp.hovered() || r_resp.dragged() {
                        ui.ctx()
                            .set_cursor_image(Some(editor_icons.cursor_cut_right.clone()));
                        handle_active = true;
                        if !press_frame || press_origin_pos.is_some_and(|p| right_hit.contains(p)) {
                            hit_any_media_card = true;
                        }
                    }
                    handle_dragging = l_resp.dragged() || r_resp.dragged();
                    if l_resp.dragged() || l_resp.drag_stopped() {
                        if let Some(p) = l_resp.interact_pointer_pos() {
                            in_ratio = ((p.x - thumb_rect.min.x) / thumb_rect.width().max(1.0))
                                .clamp(0.0, (out_ratio - min_span).max(0.0));
                            ui_state.media_trim_ranges.insert(asset.id, (in_ratio, out_ratio));
                            let t = (in_ratio as f64) * asset.duration_secs;
                            media_action = Some((
                                asset.id,
                                MediaCardClickOutcome::ScrubSelected {
                                    target_secs: t,
                                    immediate: l_resp.drag_stopped(),
                                },
                            ));
                            if l_resp.dragged() {
                                rough_cut_tooltip = Some((
                                    Pos2::new(p.x, thumb_rect.min.y - 6.0),
                                    ImportedMediaAsset::format_timecode(t, asset.fps),
                                ));
                            }
                        }
                    } else if r_resp.dragged() || r_resp.drag_stopped() {
                        if let Some(p) = r_resp.interact_pointer_pos() {
                            out_ratio = ((p.x - thumb_rect.min.x) / thumb_rect.width().max(1.0))
                                .clamp((in_ratio + min_span).min(1.0), 1.0);
                            ui_state.media_trim_ranges.insert(asset.id, (in_ratio, out_ratio));
                            let t = (out_ratio as f64) * asset.duration_secs;
                            media_action = Some((
                                asset.id,
                                MediaCardClickOutcome::ScrubSelected {
                                    target_secs: t,
                                    immediate: r_resp.drag_stopped(),
                                },
                            ));
                            if r_resp.dragged() {
                                rough_cut_tooltip = Some((
                                    Pos2::new(p.x, thumb_rect.min.y - 6.0),
                                    ImportedMediaAsset::format_timecode(t, asset.fps),
                                ));
                            }
                        }
                    }
                    sel_rect = Rect::from_min_max(
                        Pos2::new((thumb_rect.min.x + in_ratio * thumb_rect.width()).round(), thumb_rect.min.y),
                        Pos2::new((thumb_rect.min.x + out_ratio * thumb_rect.width()).round(), thumb_rect.max.y),
                    );
                }

                // Priority hover `+` button (`ResourceInfoView.qml` L546-594 `importBtn`, `18×18` cyan circle).
                // CapCut keeps `Qt.ArrowCursor` (`CursorIcon::Default`) over both the card body and `importBtnArea`
                // (`MediaInfoView.qml` L751/L830/L879 & `ResourceInfoView.qml` L586).
                let add_btn_rect = compute_media_add_btn_rect(thumb_rect, sel_rect, show_selected_chrome);
                let thumb_hit = thumb_rect.intersect(grid_rect);
                let pointer_over_thumb = !handle_active
                    && !handle_dragging
                    && !dragging_media
                    && !marquee_active
                    && !ui_state.media_click_over_popup
                    && ui.input(|i| i.pointer.hover_pos().is_some_and(|p| thumb_hit.contains(p)));
                let mut add_btn_hovered = false;
                let mut add_btn_clicked = false;
                if pointer_over_thumb {
                    let add_hit = add_btn_rect.intersect(grid_rect);
                    if add_hit.is_positive() {
                        let add_resp = ui.interact(
                            add_hit,
                            egui::Id::NULL.with(("ed_media_add_btn", asset.id)),
                            Sense::click(),
                        );
                        if add_resp.hovered() {
                            add_btn_hovered = true;
                            if !press_frame || press_origin_pos.is_some_and(|p| add_hit.contains(p)) {
                                hit_any_media_card = true;
                            }
                            let tip_pt = ui
                                .input(|i| i.pointer.hover_pos())
                                .unwrap_or_else(|| add_btn_rect.center());
                            add_btn_tooltip = Some((asset.id, tip_pt));
                        }
                        if add_resp.clicked() {
                            add_btn_clicked = true;
                            hit_any_media_card = true;
                            add_btn_add = Some((asset.id, in_ratio, out_ratio));
                        }
                    }
                }

                let card_hovered =
                    (pointer_over_thumb || add_btn_hovered) && !handle_active && !dragging_media;
                // Record a potential drag-out press (primary button only; right-click opens CapCut's
                // Media context menu `MediaInfoView.qml` `onRightClicked`). Check `press_origin_pos`
                // so a fast top-gap press+drag into Row 1 never starts a card drag instead of marquee.
                if !handle_active && !add_btn_hovered && !dragging_media && !ui_state.media_click_over_popup {
                    if let Some(p) = press_origin_pos.filter(|p| prim_pressed && thumb_hit.contains(*p)) {
                        drag_candidate = Some(MediaDragCandidate {
                            media_id: asset.id,
                            press_pos: p,
                        });
                    }
                }
                // Guard against egui's default `interact_radius` (`5px` outer hit slop) firing phantom
                // `resp.clicked()` / `resp.secondary_clicked()` on mouse release when clicking `1..5px`
                // above or below `thumb_rect` (which would otherwise re-select a card right after
                // mouse-down deselected it). Matches CapCut `VEDataItem` exact pixel bounds.
                let click_in_thumb = resp
                    .interact_pointer_pos()
                    .or(press_origin_pos)
                    .is_some_and(|p| hit_rect.contains(p));
                let drag_started_in_thumb = ui_state.media_marquee.is_none()
                    && press_origin_pos.is_none_or(|p| hit_rect.contains(p));
                if !handle_active
                    && !add_btn_hovered
                    && !add_btn_clicked
                    && !dragging_media
                    && !marquee_active
                    && !ui_state.media_click_over_popup
                {
                    if resp.secondary_clicked() && click_in_thumb {
                        hit_any_media_card = true;
                        let anchor = resp
                            .interact_pointer_pos()
                            .unwrap_or_else(|| thumb_rect.center());
                        media_context_open = Some((asset.id, anchor));
                    } else if resp.clicked() && click_in_thumb && ctrl_mod {
                        hit_any_media_card = true;
                        media_ctrl_toggle = Some(asset.id);
                    } else if resp.clicked() && click_in_thumb && shift_mod && state.has_media_selection() {
                        hit_any_media_card = true;
                        media_shift_range = Some(asset.id);
                    } else if let Some(outcome) = resolve_media_card_interaction(
                        is_preview_selected,
                        state.is_playing,
                        asset.kind == MediaAssetKind::Photo,
                        state.timeline.preview_axis,
                        asset.duration_secs,
                        in_ratio,
                        out_ratio,
                        thumb_rect,
                        resp.interact_pointer_pos(),
                        resp.clicked() && click_in_thumb,
                        resp.dragged() && drag_started_in_thumb,
                        resp.drag_stopped() && drag_started_in_thumb,
                    ) {
                        hit_any_media_card = true;
                        media_action = Some((asset.id, outcome));
                    }
                }

                // Thumbnail container (`LVColor.Fill_Background_Level5` = `#3B3B3B`, `r=8`),
                // or full-bleed `AudioInfoView.qml` `Track_Steel` `#0E3058` + `SoundWaveRenderer`
                // waveform in both Grid (`120×80`) and List (`full_w × 46`) views.
                let card_bg = Color32::from_rgb(0x3B, 0x3B, 0x3B);
                if asset.kind == MediaAssetKind::Audio {
                    paint_media_audio_waveform_card(
                        ui.painter(),
                        thumb_rect,
                        thumb_radius,
                        panel_bg,
                        ui_state.media_waveforms.get(&asset.id).map(Vec::as_slice),
                    );
                } else {
                    ui.painter()
                        .rect_filled(thumb_rect, CornerRadius::same(thumb_radius), card_bg);

                    if ui_state.media_list_mode {
                        // CapCut List / Filmstrip row mode (`MediaInfoView.qml:343-366` + `VECreator.dll`
                        // `MediaInfoViewModel::refreshFrameItems` `0x18204c2e4..0x18204c4a8`):
                        // `50×46` (`kResourceFrameWidth × kResourceFrameHeight`) center-cropped frame tiles
                        // spanning `0%..100%` of video duration (or repeated `50px` tiles for photos),
                        // masked to `r=8` rounded corners.
                        if let Some(strip) = ui_state.media_filmstrips.get(&asset.id) {
                            let ts = strip.resolution_vec2();
                            let sheet_tiles = ::media::VIDEO_FILMSTRIP_TILE_COUNT;
                            let tile_src_aspect = (ts.x / (sheet_tiles as f32)) / ts.y.max(1.0);
                            let tiles = compute_media_list_filmstrip_tiles(thumb_rect, sheet_tiles, tile_src_aspect);
                            for (tile_rect, tile_uv) in tiles {
                                ui.painter().image(strip.id(), tile_rect, tile_uv, Color32::WHITE);
                            }
                            paint_rounded_corner_spandrel_mask(
                                ui.painter(),
                                thumb_rect,
                                thumb_radius as f32,
                                panel_bg,
                            );
                        } else if let Some(tex) = ui_state.media_textures.get(&asset.id) {
                            let ts = tex.resolution_vec2();
                            let tiles = compute_media_list_filmstrip_tiles(
                                thumb_rect,
                                1,
                                ts.x / ts.y.max(1.0),
                            );
                            for (tile_rect, tile_uv) in tiles {
                                ui.painter().image(tex.id(), tile_rect, tile_uv, Color32::WHITE);
                            }
                            paint_rounded_corner_spandrel_mask(
                                ui.painter(),
                                thumb_rect,
                                thumb_radius as f32,
                                panel_bg,
                            );
                        }
                    } else if let Some(tex) = ui_state.media_textures.get(&asset.id) {
                        let ts = tex.resolution_vec2();
                        if ts.x > 0.0 && ts.y > 0.0 {
                            let scale = (thumb_rect.width() / ts.x).min(thumb_rect.height() / ts.y);
                            let draw_sz = Vec2::new((ts.x * scale).round(), (ts.y * scale).round());
                            let draw_rect = Rect::from_center_size(thumb_rect.center(), draw_sz);
                            let touches_edge = (draw_sz.x >= thumb_rect.width() - 2.0)
                                && (draw_sz.y >= thumb_rect.height() - 2.0);
                            if touches_edge {
                                egui::Image::from_texture((tex.id(), draw_sz))
                                    .corner_radius(CornerRadius::same(thumb_radius))
                                    .paint_at(ui, draw_rect);
                            } else {
                                ui.painter().image(tex.id(), draw_rect, uv, Color32::WHITE);
                                let near_corners = draw_sz.x > thumb_rect.width() - 2.0 * (thumb_radius as f32)
                                    && draw_sz.y >= thumb_rect.height() - 2.0;
                                if near_corners {
                                    paint_rounded_corner_spandrel_mask(
                                        ui.painter(),
                                        thumb_rect,
                                        thumb_radius as f32,
                                        panel_bg,
                                    );
                                }
                            }
                        }
                    } else {
                        cleartype_text.paint_center_w(
                            ui,
                            thumb_rect.center(),
                            "Media",
                            10.0,
                            CtWeight::Medium,
                            rgb(EditorPalette::TEXT_MUTED),
                            card_bg,
                        );
                    }
                }

                // Clean top-right duration label (`00:14`, `MediaInfoView.qml` L591-616: `rightMargin: 4, topMargin: 4`).
                if state.is_media_added_to_timeline(asset.id) {
                    // `ResourceInfoView.qml` `addedTag`: dark translucent `"Added"` pill at `leftMargin: 4, topMargin: 4`.
                    let tag_bg = Color32::from_rgba_unmultiplied(0, 0, 0, 175);
                    let tag_w = cleartype_text.measure_width(
                        ui,
                        "Added",
                        9.5,
                        CtWeight::Regular,
                        Color32::WHITE,
                        Color32::from_rgb(0x1E, 0x1E, 0x1E),
                    ) + 8.0;
                    let tag_rect = Rect::from_min_size(
                        Pos2::new(thumb_rect.min.x + 4.0, thumb_rect.min.y + 4.0),
                        Vec2::new(tag_w.round(), 16.0),
                    );
                    ui.painter().rect_filled(tag_rect, CornerRadius::same(3), tag_bg);
                    cleartype_text.paint_center_w(
                        ui,
                        tag_rect.center().round(),
                        "Added",
                        9.5,
                        CtWeight::Regular,
                        Color32::WHITE,
                        Color32::from_rgb(0x1E, 0x1E, 0x1E),
                    );
                }
                if asset.kind != MediaAssetKind::Photo {
                    let dur_str = asset.format_card_duration();
                    let dur_pos = Pos2::new((thumb_rect.max.x - 5.0).round(), (thumb_rect.min.y + 10.0).round());
                    let dur_font = FontId::new(10.0, FontFamily::Proportional);
                    // Soft all-around DropShadow (`MediaInfoView.qml:530-616`, `Alpha50B_Black_05`)
                    // in both Grid & List views so duration stays crisp over Audio waveforms and bright frames.
                    let shadow = Color32::from_rgba_unmultiplied(0, 0, 0, 150);
                    for (dx, dy) in [(-0.7, 0.0), (0.7, 0.0), (0.0, -0.7), (0.0, 0.8), (0.8, 0.8)] {
                        ui.painter().text(
                            Pos2::new(dur_pos.x + dx, dur_pos.y + dy),
                            Align2::RIGHT_CENTER,
                            &dur_str,
                            dur_font.clone(),
                            shadow,
                        );
                    }
                    ui.painter().text(
                        dur_pos,
                        Align2::RIGHT_CENTER,
                        &dur_str,
                        dur_font,
                        Color32::from_rgb(0xF5, 0xF5, 0xF7),
                    );
                }

                // CapCut `ResourceInfoView.qml:85-107, 511-519` + `VECreator.dll`
                // `PreviewControlInfoViewModel::onHoveredChanged` (`0x181ee9d90`) & `beginPreviewOnGoing`
                // (`0x1820187f0`): yellow `#F2C921` preview axis tracks cursor X across ANY hovered
                // Media card (`Video`, `Photo`, or `Audio`; selected OR unselected; Grid OR List)
                // when `Preview axis (S)` is ON and paused (`z: 0`, beneath cyan selection border & `+`).
                if pointer_over_thumb || add_btn_hovered || handle_active || handle_dragging {
                    pointer_in_any_media_thumb = true;
                }
                let can_preview_axis = state.timeline.preview_axis
                    && !state.is_playing
                    && pointer_over_thumb
                    && !add_btn_hovered
                    && !handle_active
                    && !handle_dragging
                    && !dragging_media
                    && !marquee_active
                    && !scrollbar_interacting
                    && !ui_state.media_click_over_popup
                    && media_action.is_none();
                if can_preview_axis {
                    let hover_pt = ui.input(|i| i.pointer.hover_pos());
                    let (next_sup, next_pos) = resolve_preview_axis_suppression(
                        ui_state.media_preview_axis_suppressed,
                        ui_state.media_preview_axis_last_pos,
                        hover_pt,
                    );
                    ui_state.media_preview_axis_suppressed = next_sup;
                    ui_state.media_preview_axis_last_pos = next_pos;
                    if !next_sup {
                        if let Some(hp) = hover_pt {
                            let eff_dur = if asset.duration_secs > 0.0 {
                                asset.duration_secs
                            } else if asset.kind == MediaAssetKind::Photo {
                                5.0
                            } else {
                                0.0
                            };
                            if let Some((px, hover_secs)) =
                                compute_media_preview_axis(thumb_rect, hp, eff_dur)
                            {
                                let inset_y = compute_rounded_vline_y_inset(
                                    thumb_rect,
                                    px,
                                    thumb_radius as f32,
                                );
                                // CapCut `ResourceInfoView.qml:94`: `width: 1 / dpiRealData` (1 physical pixel).
                                let line_rect = compute_preview_axis_hairline_rect(
                                    px,
                                    thumb_rect.min.y + inset_y,
                                    thumb_rect.max.y - inset_y,
                                    ui.ctx().pixels_per_point(),
                                );
                                ui.painter().rect_filled(
                                    line_rect,
                                    CornerRadius::ZERO,
                                    MEDIA_PREVIEW_AXIS_COLOR,
                                );
                                hovered_media_preview = Some((asset.id, hover_secs));
                            }
                        }
                    }
                }

                // Selected state (`ResourceInfoView.qml` L59-275, L486-506):
                // 1) Dim trimmed regions outside `[in_ratio, out_ratio]`,
                // 2) `#00C1CD` 2px cyan rounded border (`r=8` Grid / `r=4` List),
                // 3) `playLine` white vertical seek bar (`z: 3`, on top of border, clipped to rounded card),
                // 4) `L-S.svg` & `R-S.svg` (`3×18`) white pill tabs OUTSIDE the left & right cyan edges.
                // Unselected hovered cards have NO gray outline (`frame_003`, `008`, `021`, `025`, `029`).
                if show_selected_chrome {
                    let trim_dim = Color32::from_rgba_unmultiplied(0, 0, 0, 130);
                    if sel_rect.min.x > thumb_rect.min.x + 0.5 {
                        ui.painter().rect_filled(
                            Rect::from_min_max(thumb_rect.min, Pos2::new(sel_rect.min.x, thumb_rect.max.y)),
                            CornerRadius { nw: thumb_radius, sw: thumb_radius, ne: 0, se: 0 },
                            trim_dim,
                        );
                    }
                    if sel_rect.max.x < thumb_rect.max.x - 0.5 {
                        ui.painter().rect_filled(
                            Rect::from_min_max(Pos2::new(sel_rect.max.x, thumb_rect.min.y), thumb_rect.max),
                            CornerRadius { nw: 0, sw: 0, ne: thumb_radius, se: thumb_radius },
                            trim_dim,
                        );
                    }

                    ui.painter().rect_stroke(
                        sel_rect,
                        CornerRadius::same(thumb_radius),
                        Stroke::new(2.0, Color32::from_rgb(0x00, 0xC1, 0xCD)),
                        StrokeKind::Inside,
                    );

                    // White vertical seek axle (`ResourceInfoView.qml` `playLine`, `z: 3`), shown only
                    // for the single active previewed media card (hidden during marquee/multi-select).
                    if is_preview_selected && asset.kind != MediaAssetKind::Photo {
                        let (disp_time, disp_playing) = match media_action {
                            Some((id, MediaCardClickOutcome::SelectAndAutoPlay { target_secs, auto_play }))
                                if id == asset.id =>
                            {
                                (target_secs, auto_play)
                            }
                            Some((id, MediaCardClickOutcome::SeekSelected { target_secs, keep_playing, .. }))
                                if id == asset.id =>
                            {
                                (target_secs, keep_playing)
                            }
                            Some((id, MediaCardClickOutcome::ScrubSelected { target_secs, .. }))
                                if id == asset.id =>
                            {
                                (target_secs, state.is_playing)
                            }
                            _ => (state.preview_time_secs, state.is_playing),
                        };
                        let progress = (disp_time / asset.duration_secs.max(0.001)).clamp(0.0, 1.0) as f32;
                        if let Some(lx) = compute_media_playline_x(
                            thumb_rect,
                            progress,
                            disp_playing,
                            handle_dragging,
                        ) {
                            let inset_y = compute_rounded_vline_y_inset(
                                thumb_rect,
                                lx,
                                thumb_radius as f32,
                            );
                            // CapCut `ResourceInfoView.qml:70`: `width: 1 / dpiRealData` (1 physical pixel).
                            let play_rect = compute_preview_axis_hairline_rect(
                                lx,
                                thumb_rect.min.y + inset_y,
                                thumb_rect.max.y - inset_y,
                                ui.ctx().pixels_per_point(),
                            );
                            ui.painter().rect_filled(
                                play_rect,
                                CornerRadius::ZERO,
                                Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 215),
                            );
                        }
                    }

                    // Outside `3×18` `L-S.svg` & `R-S.svg` rough-cut trim handles (`leftMargin: -3, rightMargin: -3`).
                    let handle_y = (sel_rect.center().y - 9.0).round();
                    let left_handle_rect = Rect::from_min_size(
                        Pos2::new((sel_rect.min.x - 3.0).round(), handle_y),
                        Vec2::new(3.0, 18.0),
                    );
                    let right_handle_rect = Rect::from_min_size(
                        Pos2::new(sel_rect.max.x.round(), handle_y),
                        Vec2::new(3.0, 18.0),
                    );
                    ui.painter().image(
                        editor_icons.media_handle_left.id(),
                        left_handle_rect,
                        uv,
                        Color32::WHITE,
                    );
                    ui.painter().image(
                        editor_icons.media_handle_right.id(),
                        right_handle_rect,
                        uv,
                        Color32::WHITE,
                    );
                }

                // CapCut hover `18×18` cyan `+` circle (`ResourceInfoView.qml` L546-594 `importBtn` + `add.svg`).
                if card_hovered && !handle_dragging {
                    let btn_fill = if add_btn_hovered {
                        rgb(EditorPalette::BRAND_CYAN_HOVER)
                    } else {
                        rgb(EditorPalette::BRAND_CYAN)
                    };
                    ui.painter().circle_filled(add_btn_rect.center(), 9.0, btn_fill);
                    ui.painter().image(
                        editor_icons.media_card_add.id(),
                        add_btn_rect,
                        uv,
                        Color32::WHITE,
                    );
                }

                // Filename below thumbnail (`MediaInfoView.qml` L642, L808-825: `topMargin: 4, leftMargin: 4`,
                // `OverlineRegular10`, `elide: Text.ElideMiddle` + full-name hover `LVToolTip` when truncated).
                let fname_fg = Color32::from_rgb(0x9E, 0x9E, 0xA4);
                let (disp_name, name_truncated) = elide_middle_filename(
                    ui,
                    cleartype_text,
                    &asset.file_name,
                    10.0,
                    (card_w - 8.0).max(40.0),
                    fname_fg,
                    panel_bg,
                );
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new((cx + 4.0).round(), (thumb_rect.max.y + 11.0).round()),
                    &disp_name,
                    10.0,
                    CtWeight::Regular,
                    fname_fg,
                    panel_bg,
                );
                if name_truncated
                    && !handle_active
                    && !handle_dragging
                    && !dragging_media
                    && !marquee_active
                    && !scrollbar_interacting
                    && !ui_state.media_click_over_popup
                {
                    let title_hit = Rect::from_min_max(
                        Pos2::new(thumb_rect.min.x + 4.0, thumb_rect.max.y + 3.0),
                        Pos2::new(thumb_rect.max.x - 4.0, card_rect.max.y),
                    )
                    .intersect(grid_rect);
                    if let Some(hp) = ui.input(|i| i.pointer.hover_pos()) {
                        if title_hit.is_positive() && title_hit.contains(hp) {
                            filename_tooltip = Some((asset.id, hp, asset.file_name.clone()));
                        }
                    }
                }
            }

            // CapCut 10.0 `VECollectionView` translucent marquee rubber-band rectangle (`selectedBox`,
            // `r=2`, `LVColor.White0A` fill `#363636` / `LVColor.White1A` border `#3E3E3E`).
            // Painted unclipped inside `grid_rect`'s clip rect so scrolled-off anchor edges clip cleanly,
            // and visible even for strictly vertical/horizontal drags (`width >= 1 || height >= 1`).
            if let Some(box_rect) = media_marquee_box {
                if box_rect.width() >= 1.0 || box_rect.height() >= 1.0 {
                    let paint_rect = Rect::from_min_max(
                        box_rect.min,
                        Pos2::new(
                            box_rect.max.x.max(box_rect.min.x + 1.0),
                            box_rect.max.y.max(box_rect.min.y + 1.0),
                        ),
                    );
                    ui.painter().rect(
                        paint_rect,
                        CornerRadius::same(2),
                        MEDIA_MARQUEE_FILL,
                        Stroke::new(1.0, MEDIA_MARQUEE_BORDER),
                        StrokeKind::Inside,
                    );
                }
            }

            // CapCut `VECollectionView` `ScrollBar.vertical` (`6px` pill, `r=3`, `2px` right margin,
            // `#828282` idle / `#A0A0A0` hover/drag, `0.60s` hold + `0.25s` smooth fade-out, `frame_005.png`).
            if let Some((sb_rect, _)) = compute_media_vertical_scrollbar(
                grid_rect,
                total_grid_h,
                ui_state.media_grid_scroll_y,
                max_grid_scroll,
            ) {
                if marquee_active {
                    ui_state.media_grid_last_scroll_at = now_time;
                }
                let age = (now_time - ui_state.media_grid_last_scroll_at).max(0.0);
                let active_sb = scrollbar_hovered
                    || scrollbar_interacting
                    || grid_scrolled_this_frame
                    || marquee_active;
                let fade = if active_sb {
                    1.0_f32
                } else if ui_state.media_grid_last_scroll_at > 0.0 && age < 0.85 {
                    if age <= 0.60 {
                        1.0
                    } else {
                        (1.0 - ((age - 0.60) / 0.25) as f32).clamp(0.0, 1.0)
                    }
                } else {
                    0.0
                };
                if fade > 0.01 {
                    let base_alpha = if scrollbar_hovered || scrollbar_interacting {
                        160.0_f32
                    } else {
                        120.0_f32
                    };
                    let alpha = (base_alpha * fade).round().clamp(0.0, 255.0) as u8;
                    ui.painter().rect_filled(
                        sb_rect,
                        CornerRadius::same(3),
                        Color32::from_rgba_unmultiplied(0xE0, 0xE0, 0xE0, alpha),
                    );
                    if !active_sb {
                        ui.ctx().request_repaint();
                    }
                }
            }
        });
        let exited_thumb = ui_state.media_thumb_was_hovered && !pointer_in_any_media_thumb;
        ui_state.media_thumb_was_hovered = pointer_in_any_media_thumb;
        if !pointer_in_any_media_thumb {
            ui_state.media_preview_axis_suppressed = false;
            ui_state.media_preview_axis_last_pos = None;
        }
        if let Some((aid, hover_secs)) = hovered_media_preview {
            let changed = ui_state
                .media_preview_axis_hover
                .is_none_or(|(pid, prev_t)| pid != aid || (prev_t - hover_secs).abs() > 1e-4);
            ui_state.media_preview_axis_hover = Some((aid, hover_secs));
            ui_state.media_preview_ended_by_hover = false;
            if changed {
                ui.ctx().request_repaint();
            }
        } else if ui_state.media_preview_axis_hover.is_some() || exited_thumb {
            let had_hover = ui_state.media_preview_axis_hover.take().is_some();
            if !state.is_playing
                && state.timeline.preview_axis
                && !pointer_in_any_media_thumb
                && media_action.is_none()
                && !marquee_active
                && !dragging_media
            {
                // CapCut `VECreator.dll` `0x181ee9f5b -> 0x182011200` (`endPreviewOnGoing`):
                // exiting any hovered card thumbnail while paused with `Preview axis (S)` ON
                // (even immediately after `Space` pause or click while yellow `previewLine` is
                // suppressed — `rec_1797244791` `c_018 -> c_021`, `frame_015`, `frame_019`)
                // returns Player to `"Player-Timeline 01"` while keeping the card selected.
                ui_state.media_preview_ended_by_hover = true;
            }
            if !state.is_playing && (had_hover || exited_thumb) {
                ui_state.media_preview_still_key = None;
                ui_state.player_still_req_key = None;
                ui_state.last_scrub_frame_key = None;
            }
            ui.ctx().request_repaint();
        }
        if let Some((tip_anchor, ref tip_text)) = rough_cut_tooltip {
            let tip_bg = Color32::from_rgb(0x14, 0x14, 0x16);
            let tip_w = cleartype_text.measure_width(ui, &tip_text, 10.0, CtWeight::Regular, Color32::WHITE, tip_bg) + 12.0;
            let tip_pos = Pos2::new((tip_anchor.x - tip_w * 0.5).round(), (tip_anchor.y - 20.0).round());
            egui::Area::new(egui::Id::NULL.with("ed_media_roughcut_tip"))
                .order(egui::Order::Tooltip)
                .fixed_pos(tip_pos)
                .interactable(false)
                .show(ui.ctx(), |ui| {
                    let (tr, _) = ui.allocate_exact_size(Vec2::new(tip_w, 20.0), Sense::hover());
                    ui.painter().rect(
                        tr,
                        CornerRadius::same(4),
                        tip_bg,
                        Stroke::new(1.0, Color32::from_rgb(0x2E, 0x2E, 0x32)),
                        StrokeKind::Inside,
                    );
                    cleartype_text.paint_center_w(ui, tr.center(), &tip_text, 10.0, CtWeight::Regular, Color32::WHITE, tip_bg);
                });
        }
        // CapCut `FusionUI.dll` `LVToolTip.qml:251-355` + `LVToolTipWindow.qml` (`500ms` delay,
        // `needFollowMouse: false`, `#141414` solid fill `r=4`, `#C5C5C5` `11px` Regular, centered
        // horizontally on frozen trigger pointer, `20px` below cursor) for both `"Add to track"`
        // (`ResourceInfoView.qml:529`) and truncated card filenames (`MediaInfoView.qml:820-824`).
        let hovered_lv_tip: Option<(MediaDelayedTooltipKind, Pos2)> = if let Some((id, pt)) =
            add_btn_tooltip
        {
            Some((MediaDelayedTooltipKind::AddToTrack(id), pt))
        } else if let Some((id, pt, _)) = &filename_tooltip {
            Some((MediaDelayedTooltipKind::Filename(*id), *pt))
        } else {
            None
        };
        let dismiss_lv_tip = rough_cut_tooltip.is_some()
            || press_frame
            || dragging_media
            || marquee_active
            || scrollbar_interacting
            || grid_scrolled_this_frame
            || ui_state.media_click_over_popup;
        match update_media_delayed_tooltip(
            &mut ui_state.media_lv_tooltip,
            hovered_lv_tip,
            now_time,
            dismiss_lv_tip,
        ) {
            Ok(anchor_pos) => {
                let win = ui.ctx().content_rect();
                if add_btn_tooltip.is_some() {
                    let tip_text = "Add to track";
                    let font_px = 11.0_f32;
                    let text_w = cleartype_text.measure_width(
                        ui,
                        tip_text,
                        font_px,
                        CtWeight::Regular,
                        MEDIA_LV_TOOLTIP_FG,
                        MEDIA_LV_TOOLTIP_BG,
                    );
                    let tip_size = Vec2::new((text_w + 10.0).ceil().round(), 18.0);
                    let tip_rect = compute_lv_tooltip_window_rect(anchor_pos, tip_size, win);
                    let tip_layer = egui::LayerId::new(
                        egui::Order::Tooltip,
                        egui::Id::NULL.with("ed_media_add_btn_tip"),
                    );
                    ui.scope_builder(
                        egui::UiBuilder::new().layer_id(tip_layer).max_rect(tip_rect),
                        |ui| {
                            ui.set_clip_rect(tip_rect);
                            ui.painter().rect_filled(
                                tip_rect,
                                CornerRadius::same(4),
                                MEDIA_LV_TOOLTIP_BG,
                            );
                            cleartype_text.paint_center_w(
                                ui,
                                tip_rect.center(),
                                tip_text,
                                font_px,
                                CtWeight::Regular,
                                MEDIA_LV_TOOLTIP_FG,
                                MEDIA_LV_TOOLTIP_BG,
                            );
                        },
                    );
                } else if let Some((_, _, full_name)) = filename_tooltip {
                    let font_px = 11.0_f32;
                    let line_h = 13.0_f32;
                    let (lines, text_w) = wrap_filename_tooltip_lines(
                        ui,
                        cleartype_text,
                        &full_name,
                        font_px,
                        MEDIA_FILENAME_TOOLTIP_MAX_TEXT_W,
                        MEDIA_LV_TOOLTIP_FG,
                        MEDIA_LV_TOOLTIP_BG,
                    );
                    let tip_w = (text_w + 12.0)
                        .min(MEDIA_FILENAME_TOOLTIP_MAX_WINDOW_W)
                        .ceil()
                        .round();
                    let tip_h = ((lines.len().max(1) as f32) * line_h + 4.0).round();
                    let tip_rect = compute_lv_tooltip_window_rect(
                        anchor_pos,
                        Vec2::new(tip_w, tip_h),
                        win,
                    );
                    let tip_layer = egui::LayerId::new(
                        egui::Order::Tooltip,
                        egui::Id::NULL.with("ed_media_filename_tip"),
                    );
                    ui.scope_builder(
                        egui::UiBuilder::new().layer_id(tip_layer).max_rect(tip_rect),
                        |ui| {
                            ui.set_clip_rect(tip_rect);
                            ui.painter().rect_filled(
                                tip_rect,
                                CornerRadius::same(4),
                                MEDIA_LV_TOOLTIP_BG,
                            );
                            for (i, line) in lines.iter().enumerate() {
                                let ly =
                                    (tip_rect.min.y + 2.0 + (i as f32 + 0.5) * line_h).round();
                                cleartype_text.paint_left_center_w(
                                    ui,
                                    Pos2::new((tip_rect.min.x + 6.0).round(), ly),
                                    line,
                                    font_px,
                                    CtWeight::Regular,
                                    MEDIA_LV_TOOLTIP_FG,
                                    MEDIA_LV_TOOLTIP_BG,
                                );
                            }
                        },
                    );
                }
            }
            Err(Some(remaining)) => {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f64(remaining));
            }
            Err(None) => {}
        }
        if let Some((ctx_id, anchor_pos)) = media_context_open {
            open_media_context_menu(state, ui_state, ctx_id, anchor_pos);
            media_action = None;
        }
        if let Some((id, in_r, out_r)) = add_btn_add {
            let selected = state.selected_media_ids_effective();
            let batch: Vec<(u64, f32, f32)> = if selected.len() > 1 && selected.contains(&id) {
                selected
                    .iter()
                    .map(|&mid| {
                        let (lo, hi) = ui_state
                            .media_trim_ranges
                            .get(&mid)
                            .copied()
                            .unwrap_or((0.0, 1.0));
                        (mid, lo, hi)
                    })
                    .collect()
            } else {
                vec![(id, in_r, out_r)]
            };
            let was_empty = state.timeline_clips.is_empty();
            if !state
                .add_media_batch_to_timeline(&batch, media_import::local_time_hms())
                .is_empty()
            {
                if was_empty {
                    let (vp_w, left_m) = ui_state.timeline_viewport_metrics();
                    state.zoom_for_first_clip_in_empty_timeline(vp_w, left_m);
                    ui_state.timeline_scroll_x = 0.0;
                }
                ui_state.reset_player_cache();
                for &(mid, _, _) in &batch {
                    if let Some(asset) = state.media_by_id(mid) {
                        ui_state.ensure_asset_scrub_cache(asset, ui.ctx().clone());
                    }
                }
                media_action = None;
            }
        }
        if let Some(toggle_id) = media_ctrl_toggle {
            let was_previewing = state.selected_media_id.is_some();
            ui_state.media_preview_ended_by_hover = false;
            state.toggle_media_selected(toggle_id);
            if was_previewing && state.selected_media_id.is_none() {
                state.is_playing = false;
                state.preview_time_secs = 0.0;
                ui_state.reset_player_cache();
            }
            media_action = None;
        } else if let Some(target_id) = media_shift_range {
            let existing = state.selected_media_ids_effective();
            let anchor_id = existing.first().copied().unwrap_or(target_id);
            let ordered_ids: Vec<u64> = card_entries.iter().map(|&(id, _, _)| id).collect();
            if let (Some(a), Some(b)) = (
                ordered_ids.iter().position(|&id| id == anchor_id),
                ordered_ids.iter().position(|&id| id == target_id),
            ) {
                let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                let was_previewing = state.selected_media_id.is_some();
                state.set_media_box_selection(ordered_ids[lo..=hi].to_vec());
                if was_previewing {
                    state.is_playing = false;
                    state.preview_time_secs = 0.0;
                    ui_state.reset_player_cache();
                }
            }
            media_action = None;
        }
        if drag_candidate.is_some() {
            ui_state.media_drag_candidate = drag_candidate;
            ui_state.dragging_library_card = None;
            ui_state.dragging_audio_row = None;
        }
        if let Some((id, outcome)) = media_action {
            ui_state.playback_clip_id = None;
            ui_state.media_preview_axis_hover = None;
            ui_state.media_preview_ended_by_hover = false;
            ui_state.media_preview_still_key = None;
            ui_state.media_preview_axis_suppressed = true;
            ui_state.media_preview_axis_last_pos = latest_pointer_pos;
            match outcome {
                MediaCardClickOutcome::SelectAndAutoPlay {
                    target_secs,
                    auto_play,
                } => {
                    let keep_live_frame = !auto_play
                        && ui_state
                            .player_live_texture
                            .as_ref()
                            .is_some_and(|(lid, _)| *lid == id);
                    if let Some(&(in_r, out_r)) = ui_state.media_trim_ranges.get(&id) {
                        if let Some(asset) = state.media_by_id(id) {
                            let dur = asset.duration_secs.max(0.001);
                            let ratio = (target_secs / dur) as f32;
                            if (in_r > 0.0 || out_r < 1.0) && (ratio < in_r || ratio > out_r) {
                                ui_state.media_trim_ranges.insert(id, (0.0, 1.0));
                            }
                        }
                    }
                    state.select_single_media(id);
                    state.clear_timeline_selection();
                    state.preview_time_secs = target_secs;
                    state.is_playing = auto_play;
                    ui_state.stop_playback();
                    ui_state.seek_worker.flush_and_cancel();
                    ui_state.scrub_cache.set_playback_active(state.is_playing);
                    if !keep_live_frame {
                        ui_state.player_live_texture = None;
                    }
                    ui_state.player_still_req_key = None;
                    ui_state.last_scrub_frame_key = None;
                    ui_state.audio_levels = [0.0, 0.0];
                    if state.is_playing
                        && ui_state.player_target_phys_size.0 > 0
                        && ui_state.player_target_phys_size.1 > 0
                    {
                        if let Some(asset) = state.selected_media().cloned() {
                            if asset.kind != MediaAssetKind::Photo {
                                let desired_phys =
                                    media_playback::compute_viewport_playback_dimensions(
                                        asset.width,
                                        asset.height,
                                        ui_state.player_target_phys_size.0,
                                        ui_state.player_target_phys_size.1,
                                    );
                                ui_state.playback = Some(VideoPlaybackEngine::start(
                                    &asset,
                                    state.preview_time_secs,
                                    desired_phys,
                                    ui.ctx().clone(),
                                ));
                            }
                        }
                    }
                    ui.ctx().request_repaint();
                }
                MediaCardClickOutcome::SeekSelected {
                    target_secs,
                    reset_trim,
                    keep_playing,
                } => {
                    if reset_trim {
                        ui_state.media_trim_ranges.insert(id, (0.0, 1.0));
                    }
                    state.preview_time_secs = target_secs;
                    state.is_playing = keep_playing;
                    if let Some(asset) = state.selected_media().cloned() {
                        let desired_phys = media_playback::compute_viewport_playback_dimensions(
                            asset.width,
                            asset.height,
                            ui_state.player_target_phys_size.0,
                            ui_state.player_target_phys_size.1,
                        );
                        if state.is_playing && asset.kind != MediaAssetKind::Photo {
                            ui_state.seek_worker.flush_and_cancel();
                            ui_state.stop_playback();
                            ui_state.scrub_cache.set_playback_active(true);
                            ui_state.playback = Some(VideoPlaybackEngine::start(
                                &asset,
                                state.preview_time_secs,
                                desired_phys,
                                ui.ctx().clone(),
                            ));
                            ui.ctx().request_repaint();
                        } else if asset.kind == MediaAssetKind::Video {
                            ui_state.stop_playback();
                            ui_state.scrub_cache.set_playback_active(false);
                            ui_state.player_still_req_key =
                                Some((asset.id, desired_phys.0, desired_phys.1));
                            ui_state.media_preview_still_key = Some((
                                asset.id,
                                desired_phys.0,
                                desired_phys.1,
                                (state.preview_time_secs * 1000.0).round() as i64,
                            ));
                            let _ = ui_state.apply_cached_scrub_frame(
                                ui.ctx(),
                                asset.id,
                                state.preview_time_secs,
                                0.35,
                            );
                            ui_state.seek_worker.request(
                                asset.id,
                                asset.path.clone(),
                                state.preview_time_secs,
                                desired_phys,
                                SeekMode::Exact,
                                ui.ctx().clone(),
                            );
                        }
                    }
                }
                MediaCardClickOutcome::ScrubSelected {
                    target_secs,
                    immediate,
                } => {
                    state.is_playing = false;
                    ui_state.stop_playback();
                    ui_state.scrub_cache.set_playback_active(false);
                    ui_state.audio_levels = [0.0, 0.0];
                    state.preview_time_secs = target_secs;
                    if let Some(asset) = state.selected_media().cloned() {
                        if asset.kind == MediaAssetKind::Video {
                            let desired_phys = media_playback::compute_viewport_playback_dimensions(
                                asset.width,
                                asset.height,
                                ui_state.player_target_phys_size.0,
                                ui_state.player_target_phys_size.1,
                            );
                            ui_state.player_still_req_key =
                                Some((asset.id, desired_phys.0, desired_phys.1));
                            ui_state.media_preview_still_key = Some((
                                asset.id,
                                desired_phys.0,
                                desired_phys.1,
                                (state.preview_time_secs * 1000.0).round() as i64,
                            ));
                            let hit = ui_state.apply_cached_scrub_frame(
                                ui.ctx(),
                                asset.id,
                                state.preview_time_secs,
                                0.35,
                            );
                            if immediate {
                                ui_state.last_fast_scrub_key = None;
                                ui_state.seek_worker.request(
                                    asset.id,
                                    asset.path.clone(),
                                    state.preview_time_secs,
                                    desired_phys,
                                    SeekMode::Exact,
                                    ui.ctx().clone(),
                                );
                            } else if !hit {
                                let bucket = (state.preview_time_secs * 30.0).round() as i64;
                                if ui_state.last_fast_scrub_key != Some((asset.id, bucket)) {
                                    ui_state.last_fast_scrub_key = Some((asset.id, bucket));
                                    ui_state.seek_worker.request(
                                        asset.id,
                                        asset.path.clone(),
                                        state.preview_time_secs,
                                        desired_phys,
                                        SeekMode::FastScrub,
                                        ui.ctx().clone(),
                                    );
                                }
                            }
                            ui.ctx().request_repaint();
                        }
                    }
                }
            }
        }

        // CapCut `VECollectionView.qml:199-246` + `LocalMediaImport2.qml:831-860,1843-1857,3214`:
        // clicking blank Media grid space (including the full `8px` topMargin `[+64..+72)` below `"All"`)
        // starts a marquee rubber-band multi-select (and deselects on a pure click when not holding Ctrl);
        // clicking the toolbar blank gap deselects. Uses `press_origin_pos` so fast press+drag within the
        // same frame from the top strip into Row 1 immediately activates marquee instead of failing.
        if let Some(pos) = press_origin_pos {
            if prim_pressed
                && grid_rect.contains(pos)
                && !hit_any_media_card
                && !dragging_media
                && !ui_state.media_click_over_popup
            {
                let cur_pos = latest_pointer_pos.unwrap_or(pos);
                let active = cur_pos.distance(pos) >= MEDIA_MARQUEE_THRESHOLD_PX;
                let base_selection = if ctrl_mod {
                    state.selected_media_ids_effective()
                } else {
                    Vec::new()
                };
                if active {
                    let logical_box = compute_media_marquee_box_rect(
                        pos,
                        ui_state.media_grid_scroll_y,
                        cur_pos,
                        ui_state.media_grid_scroll_y,
                        grid_rect,
                    );
                    let pairs: Vec<(u64, Rect)> =
                        card_entries.iter().map(|&(id, tr, _)| (id, tr)).collect();
                    let next_sel = compute_media_marquee_selected_ids(
                        logical_box,
                        &pairs,
                        ctrl_mod,
                        &base_selection,
                    );
                    let was_previewing = state.selected_media_id.is_some();
                    state.set_media_box_selection(next_sel);
                    if was_previewing {
                        state.is_playing = false;
                        state.preview_time_secs = 0.0;
                        ui_state.reset_player_cache();
                    }
                    ui.ctx().request_repaint();
                }
                ui_state.media_marquee = Some(MediaMarqueeState {
                    start_pos: pos,
                    start_scroll_y: ui_state.media_grid_scroll_y,
                    current_pos: cur_pos,
                    active,
                    additive: ctrl_mod,
                    base_selection,
                });
            }
            let breadcrumb_blank_strip = Rect::from_min_max(
                Pos2::new(content_rect.min.x, (top_y + btn_h + 4.0).min(grid_rect.min.y)),
                Pos2::new(content_rect.max.x, grid_rect.min.y),
            );
            let clicked_breadcrumb_blank = prim_pressed
                && breadcrumb_blank_strip.is_positive()
                && breadcrumb_blank_strip.contains(pos)
                && !breadcrumb_item_rects.iter().any(|r| r.contains(pos));
            if !ctrl_mod
                && (clicked_breadcrumb_blank
                    || classify_media_deselect_click(
                        pos,
                        prim_pressed,
                        sec_pressed,
                        grid_rect,
                        toolbar_blank_gap,
                        Rect::NOTHING,
                        hit_any_media_card,
                        false,
                    ))
            {
                ui_state.media_click_deselect_requested = true;
            }
        }

        // Paint CapCut 10.0 `roughCutEnter` (`LocalMediaImport2.qml:964-1080`) +
        // `AIClipperStatusBar.qml` (`41px` total: `2px` `#1C1C1C` top separator + `39px` `#303030`
        // body with square corners, `20×20` `ai_clipper.svg`, horizontal gradient `"AI clipper"`,
        // right-aligned `#80FFFFFF` elided hint + hover tooltip, vertical 5-stop cyan-mint
        // `"Start clipping"` button, and vertical `#A875FF -> #6D8CFF` `"Try free"` pill).
        let title_measure_w = cleartype_text.measure_width(
            ui,
            "AI clipper",
            12.0,
            CtWeight::Medium,
            Color32::from_rgb(0x00, 0xE1, 0xEC),
            AI_CLIPPER_BG,
        );
        let btn_text_w = cleartype_text.measure_width(
            ui,
            "Start clipping",
            12.0,
            CtWeight::Medium,
            Color32::BLACK,
            Color32::from_rgb(0x00, 0xE1, 0xEC),
        );
        let free_text_w = cleartype_text.measure_width(
            ui,
            "Try free",
            8.0,
            CtWeight::SemiBold,
            Color32::WHITE,
            Color32::from_rgb(0x8B, 0x80, 0xFF),
        );
        let clipper_layout = compute_ai_clipper_bar_layout(
            content_rect,
            all_y + 20.0,
            title_measure_w,
            btn_text_w,
            free_text_w,
        );

        // Background bar interaction (`z: -1`, `AIClipperStatusBar.qml:100-108`) registered before
        // the button so `"Start clipping"` wins hit-testing and `PointingHand` cursor on top.
        let bar_resp = ui.interact(
            clipper_layout.bar_rect,
            egui::Id::NULL.with("ed_ai_clipper_bar"),
            Sense::click(),
        );
        let start_resp = ui.interact(
            clipper_layout.start_btn_rect,
            egui::Id::NULL.with("ed_ai_clipper_start"),
            Sense::click(),
        );

        // Top 2px `#1C1C1C` divider (`1px` `aicutSeperator` + `1px` `AIClipperStatusBar` border)
        // + `#303030` bar fill clipped to CapCut 10.0 `MaterialPanel.qml:11` (`rightBottomRadius: 8`).
        ui.painter().rect_filled(
            clipper_layout.top_divider_rect,
            CornerRadius::ZERO,
            AI_CLIPPER_DIVIDER_COLOR,
        );
        ui.painter().rect_filled(
            clipper_layout.fill_rect,
            panel_footer_corner_radius(false, true),
            AI_CLIPPER_BG,
        );

        // Left group: `20×20` `ai_clipper.svg` + `4px` spacing + horizontal gradient `"AI clipper"`.
        ui.painter().image(
            editor_icons.ai_clipper.id(),
            clipper_layout.icon_rect,
            uv,
            Color32::WHITE,
        );
        let rendered_title_w = cleartype_text.paint_left_center_ai_clipper(
            ui,
            clipper_layout.title_pos,
            "AI clipper",
            12.0,
            CtWeight::Medium,
            AI_CLIPPER_BG,
        );

        // Right CTA button: `AIClipperGradientButton.qml` (`h=22`, `r=4`, 5-stop vertical gradient,
        // `#33FFFFFF` hover / `#99FFFFFF` pressed overlay, `#000000` 12px Medium centered text).
        let start_pressed = start_resp.is_pointer_button_down_on();
        let start_hovered = start_resp.hovered();
        if start_hovered || start_pressed {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let ppp = ui.ctx().pixels_per_point().max(1.0);
        paint_vertical_gradient_rounded_rect(
            ui.painter(),
            clipper_layout.start_btn_rect,
            AI_CLIPPER_BUTTON_RADIUS,
            &AI_CLIPPER_BUTTON_GRADIENT,
            ppp,
        );
        let btn_overlay_alpha: u8 = if start_pressed {
            0x99
        } else if start_hovered {
            0x33
        } else {
            0x00
        };
        if btn_overlay_alpha > 0 {
            ui.painter().rect_filled(
                clipper_layout.start_btn_rect,
                CornerRadius::same(AI_CLIPPER_BUTTON_RADIUS as u8),
                Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, btn_overlay_alpha),
            );
        }
        let btn_h = clipper_layout.start_btn_rect.height().max(1.0);
        let btn_bg_tag: u64 = match btn_overlay_alpha {
            0x99 => 0xA1C1_0003,
            0x33 => 0xA1C1_0002,
            _ => 0xA1C1_0001,
        };
        cleartype_text.paint_center_w_bg_fn(
            ui,
            clipper_layout.start_btn_rect.center(),
            Pos2::new(clipper_layout.start_btn_rect.width() * 0.5, btn_h * 0.5),
            "Start clipping",
            12.0,
            CtWeight::Medium,
            Color32::BLACK,
            0xFF,
            btn_bg_tag,
            move |_rx, ry| {
                let base = sample_vertical_gradient(&AI_CLIPPER_BUTTON_GRADIENT, (ry / btn_h).clamp(0.0, 1.0));
                if btn_overlay_alpha > 0 {
                    composite_white_overlay(base, btn_overlay_alpha)
                } else {
                    base
                }
            },
        );

        // `"Try free"` pill badge (`AIClipperStatusBar.qml:503-525`): `topMargin: 5`, `rightMargin: 12`
        // (flush with `"Start clipping"` right edge), `r=3`, vertical `#A875FF -> #6D8CFF`,
        // `#E6FFFFFF` 8px SemiBold centered text.
        paint_vertical_gradient_rounded_rect(
            ui.painter(),
            clipper_layout.free_badge_rect,
            AI_CLIPPER_FREE_BADGE_RADIUS,
            &AI_CLIPPER_FREE_BADGE_GRADIENT,
            ppp,
        );
        let badge_h = clipper_layout.free_badge_rect.height().max(1.0);
        cleartype_text.paint_center_w_bg_fn(
            ui,
            clipper_layout.free_badge_rect.center(),
            Pos2::new(clipper_layout.free_badge_rect.width() * 0.5, badge_h * 0.5),
            "Try free",
            8.0,
            CtWeight::SemiBold,
            Color32::WHITE,
            0xE6,
            0xA1C1_0010,
            move |_rx, ry| {
                sample_vertical_gradient(&AI_CLIPPER_FREE_BADGE_GRADIENT, (ry / badge_h).clamp(0.0, 1.0))
            },
        );

        if start_resp.clicked() || bar_resp.clicked() {
            ui_state.show_toast("AI clipper ready for selected media", now);
        }

        // Middle description (`AIClipperStatusBar.qml:318-371`): 11px Regular `#80FFFFFF` over
        // `#303030` (`#989898`), right-aligned inside `descriptionBox` (`16px` gap on both sides),
        // `ElideRight` (`...`) with hover tooltip when truncated.
        let desc_min_x = (clipper_layout.title_pos.x + rendered_title_w + 16.0).round();
        let desc_max_x = (clipper_layout.start_btn_rect.min.x - 16.0).round().max(desc_min_x);
        let avail_status_w = (desc_max_x - desc_min_x).max(0.0);
        let sel_count = if ui_state.dragging_media_id.is_some() {
            0
        } else {
            state.selected_media_count()
        };
        let status_owned = if sel_count > 0 {
            format!("{sel_count} items selected")
        } else {
            "Select media to get started".to_owned()
        };
        let raw_status = status_owned.as_str();
        if avail_status_w >= 12.0 {
            let full_w = cleartype_text.measure_width(
                ui,
                raw_status,
                11.0,
                CtWeight::Regular,
                AI_CLIPPER_DESC_FG,
                AI_CLIPPER_BG,
            );
            let (disp_status, truncated) = if full_w <= avail_status_w {
                (raw_status.to_owned(), false)
            } else {
                let mut s = String::new();
                for ch in raw_status.chars() {
                    let cand = format!("{s}{ch}...");
                    if cleartype_text.measure_width(
                        ui,
                        &cand,
                        11.0,
                        CtWeight::Regular,
                        AI_CLIPPER_DESC_FG,
                        AI_CLIPPER_BG,
                    ) > avail_status_w
                    {
                        break;
                    }
                    s.push(ch);
                }
                (format!("{s}..."), true)
            };
            let sw = cleartype_text.measure_width(
                ui,
                &disp_status,
                11.0,
                CtWeight::Regular,
                AI_CLIPPER_DESC_FG,
                AI_CLIPPER_BG,
            );
            let sx = (desc_max_x - sw).max(desc_min_x).round();
            let clip_cy = clipper_layout.bar_rect.center().y.round();
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(sx, clip_cy),
                &disp_status,
                11.0,
                CtWeight::Regular,
                AI_CLIPPER_DESC_FG,
                AI_CLIPPER_BG,
            );

            // `LVToolTip` (`AIClipperStatusBar.qml:361-368`): shown 4px above description when truncated & hovered.
            if truncated {
                let desc_hit = Rect::from_min_size(
                    Pos2::new(sx, (clip_cy - 8.0).round()),
                    Vec2::new(sw.min(avail_status_w), 16.0),
                );
                let hovered_desc = ui.input(|i| {
                    i.pointer
                        .hover_pos()
                        .is_some_and(|p| desc_hit.contains(p))
                });
                if hovered_desc {
                    let tip_bg = Color32::from_rgb(0x14, 0x14, 0x16);
                    let tip_w = cleartype_text.measure_width(
                        ui,
                        raw_status,
                        10.0,
                        CtWeight::Regular,
                        Color32::WHITE,
                        tip_bg,
                    ) + 12.0;
                    let screen = ui.ctx().content_rect();
                    let tip_x = (desc_hit.center().x - tip_w * 0.5)
                        .clamp(screen.min.x + 6.0, (screen.max.x - tip_w - 6.0).max(screen.min.x + 6.0))
                        .round();
                    let tip_y = (desc_hit.min.y - 4.0 - 20.0).round();
                    egui::Area::new(egui::Id::NULL.with("ed_ai_clipper_desc_tip"))
                        .order(egui::Order::Tooltip)
                        .fixed_pos(Pos2::new(tip_x, tip_y))
                        .interactable(false)
                        .show(ui.ctx(), |ui| {
                            let (tr, _) = ui.allocate_exact_size(Vec2::new(tip_w, 20.0), Sense::hover());
                            ui.painter().rect(
                                tr,
                                CornerRadius::same(4),
                                tip_bg,
                                Stroke::new(1.0, Color32::from_rgb(0x2E, 0x2E, 0x32)),
                                StrokeKind::Inside,
                            );
                            cleartype_text.paint_center_w(
                                ui,
                                tr.center(),
                                raw_status,
                                10.0,
                                CtWeight::Regular,
                                Color32::WHITE,
                                tip_bg,
                            );
                        });
                }
            }
        }

        // Popups: `+ Import` (`From device` / `From library`), `Sort v`, and `Filter v`.
        if ui_state.media_import_menu_open && !ui_state.media_search_open {
            show_media_import_popup(
                ui,
                imp_btn_rect,
                compute_media_import_popup_pos_for_toolbar(imp_btn_rect),
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                uv,
            );
        }

        if ui_state.media_sort_menu_open && !ui_state.media_search_open {
            // Exact CapCut 10.0 `LocalMediaImport2.qml:1863-1892` `SortMenu`: `204×242`,
            // `listItemHeight: 28` (`Duration` row `38px` including the bottom `LVColor.White0A`
            // divider at `y = +167`), `spacing: 4`, `padding: 6`, `radius: 8`,
            // `closeWhenClicked: false`, dynamic direction labels from `VECreator.dll` `0x1866d1ba0`.
            let row_h = MEDIA_FILTER_POPUP_ROW_H;
            let row_gap = MEDIA_FILTER_POPUP_ROW_GAP;
            let pop_rect = compute_media_sort_popup_rect(sort_btn_rect, content_rect);
            let pop_pos = pop_rect.min;
            let pop_w = pop_rect.width();
            let pop_h = pop_rect.height();
            if ui.input(|i| i.pointer.interact_pos().is_some_and(|p| pop_rect.contains(p))) {
                ui_state.media_click_over_popup = true;
            }
            let close_sort = ui.input(|i| i.key_pressed(egui::Key::Escape));
            egui::Area::new(egui::Id::NULL.with("ed_media_sort_popup"))
                .order(egui::Order::Tooltip)
                .fixed_pos(pop_pos)
                .constrain(false)
                .interactable(true)
                .show(ui.ctx(), |ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(pop_w, pop_h), Sense::hover());
                    let menu_bg = Color32::from_rgb(0x30, 0x30, 0x30);
                    paint_lv_menu_surface(ui.painter(), rect, 8);
                    let mut ry = rect.min.y + 4.0;
                    for (idx, label) in MEDIA_SORT_FIELD_LABELS.into_iter().enumerate() {
                        // In CapCut 10.0 `SortMenu`, row 4 (`Duration`) embeds the `10px` separator
                        // band (`height = 38px`) with a `1px` `LVColor.White0A` hairline at `+167`.
                        let item_h = if idx == 4 { row_h + 10.0 } else { row_h };
                        let row = Rect::from_min_size(Pos2::new(rect.min.x + 6.0, ry), Vec2::new(rect.width() - 12.0, item_h));
                        let resp = ui.interact(row, egui::Id::NULL.with(("ed_msort_f", idx)), Sense::click());
                        let rbg = if resp.is_pointer_button_down_on() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            ui.painter().rect_filled(row, CornerRadius::same(4), MEDIA_POPUP_PRESS_BG);
                            MEDIA_POPUP_PRESS_BG
                        } else if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            ui.painter().rect_filled(row, CornerRadius::same(4), MEDIA_POPUP_HOVER_BG);
                            MEDIA_POPUP_HOVER_BG
                        } else {
                            menu_bg
                        };
                        if ui_state.media_sort_field == idx {
                            let c = Pos2::new((row.min.x + 17.5).round(), (row.center().y - 0.5).round());
                            let cyan = rgb(EditorPalette::BRAND_CYAN);
                            ui.painter().line_segment([Pos2::new(c.x - 4.0, c.y + 0.3), Pos2::new(c.x - 1.0, c.y + 3.3)], Stroke::new(1.6, cyan));
                            ui.painter().line_segment([Pos2::new(c.x - 1.0, c.y + 3.3), Pos2::new(c.x + 4.4, c.y - 2.9)], Stroke::new(1.6, cyan));
                        }
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new((row.min.x + 36.0).round(), row.center().y.round()),
                            label,
                            12.0,
                            CtWeight::Regular,
                            rgb(EditorPalette::TEXT_PRIMARY),
                            rbg,
                        );
                        if resp.clicked() {
                            ui_state.media_sort_field = idx;
                            ui.ctx().request_repaint();
                        }
                        ry += item_h + row_gap;
                    }
                    // Divider line (`LVColor.White0A`, 1px at `rect.min.y + 167.0`, inset `6px` on each side).
                    ui.painter().hline(
                        (rect.min.x + 6.0)..=(rect.max.x - 6.0),
                        (rect.min.y + 167.0).round(),
                        Stroke::new(1.0, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x19)),
                    );
                    let (dir_top_label, dir_bot_label) =
                        media_sort_direction_labels(ui_state.media_sort_field);
                    for (d_idx, (is_top_order, label)) in
                        [(true, dir_top_label), (false, dir_bot_label)].into_iter().enumerate()
                    {
                        let row = Rect::from_min_size(Pos2::new(rect.min.x + 6.0, ry), Vec2::new(rect.width() - 12.0, row_h));
                        let resp = ui.interact(row, egui::Id::NULL.with(("ed_msort_d", d_idx)), Sense::click());
                        let rbg = if resp.is_pointer_button_down_on() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            ui.painter().rect_filled(row, CornerRadius::same(4), MEDIA_POPUP_PRESS_BG);
                            MEDIA_POPUP_PRESS_BG
                        } else if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            ui.painter().rect_filled(row, CornerRadius::same(4), MEDIA_POPUP_HOVER_BG);
                            MEDIA_POPUP_HOVER_BG
                        } else {
                            menu_bg
                        };
                        if ui_state.media_sort_latest_first == is_top_order {
                            let c = Pos2::new((row.min.x + 17.5).round(), (row.center().y - 0.5).round());
                            let cyan = rgb(EditorPalette::BRAND_CYAN);
                            ui.painter().line_segment([Pos2::new(c.x - 4.0, c.y + 0.3), Pos2::new(c.x - 1.0, c.y + 3.3)], Stroke::new(1.6, cyan));
                            ui.painter().line_segment([Pos2::new(c.x - 1.0, c.y + 3.3), Pos2::new(c.x + 4.4, c.y - 2.9)], Stroke::new(1.6, cyan));
                        }
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new((row.min.x + 36.0).round(), row.center().y.round()),
                            label,
                            12.0,
                            CtWeight::Regular,
                            rgb(EditorPalette::TEXT_PRIMARY),
                            rbg,
                        );
                        if resp.clicked() {
                            ui_state.media_sort_latest_first = is_top_order;
                            ui.ctx().request_repaint();
                        }
                        ry += row_h + if d_idx == 0 { row_gap } else { 0.0 };
                    }
                });
            let click_away = ui.input(|i| {
                i.pointer.primary_pressed()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|p| !pop_rect.contains(p) && !sort_btn_rect.contains(p))
            });
            if close_sort || click_away {
                ui_state.media_sort_menu_open = false;
            }
        }

        if ui_state.media_filter_menu_open {
            // CapCut `LocalMediaImport2.qml:2003-2147` `filterModeOptionMenu`: `width: 104`,
            // `listItemHeight: 28`, `spacing: 4`, `padding: 6`, `radius: 8`,
            // hover `White0A` (`#404040`), pressed `Black1` (`#1B1B1C`).
            let row_h = MEDIA_FILTER_POPUP_ROW_H;
            let row_gap = MEDIA_FILTER_POPUP_ROW_GAP;
            let pop_rect = compute_media_filter_popup_rect(filter_rect);
            let pop_pos = pop_rect.min;
            let pop_w = pop_rect.width();
            let pop_h = pop_rect.height();
            if ui.input(|i| i.pointer.interact_pos().is_some_and(|p| pop_rect.contains(p))) {
                ui_state.media_click_over_popup = true;
            }
            let mut close_flt = ui.input(|i| i.key_pressed(egui::Key::Escape));
            egui::Area::new(egui::Id::NULL.with("ed_media_filter_popup"))
                .order(egui::Order::Tooltip)
                .fixed_pos(pop_pos)
                .constrain(false)
                .interactable(true)
                .show(ui.ctx(), |ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(pop_w, pop_h), Sense::hover());
                    let menu_bg = Color32::from_rgb(0x30, 0x30, 0x30);
                    paint_lv_menu_surface(ui.painter(), rect, 8);
                    for (idx, label) in ["All", "Video", "Audio", "Image"].into_iter().enumerate() {
                        let row = Rect::from_min_size(
                            Pos2::new(rect.min.x + 6.0, rect.min.y + 6.0 + (idx as f32) * (row_h + row_gap)),
                            Vec2::new(rect.width() - 12.0, row_h),
                        );
                        let resp = ui.interact(row, egui::Id::NULL.with(("ed_mflt_opt", idx)), Sense::click());
                        let rbg = if resp.is_pointer_button_down_on() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            ui.painter().rect_filled(row, CornerRadius::same(4), MEDIA_POPUP_PRESS_BG);
                            MEDIA_POPUP_PRESS_BG
                        } else if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            ui.painter().rect_filled(row, CornerRadius::same(4), MEDIA_POPUP_HOVER_BG);
                            MEDIA_POPUP_HOVER_BG
                        } else {
                            menu_bg
                        };
                        if ui_state.media_filter_kind == idx {
                            let c = Pos2::new((row.min.x + 17.0).round(), row.center().y.round());
                            let cyan = rgb(EditorPalette::BRAND_CYAN);
                            ui.painter().line_segment([Pos2::new(c.x - 3.8, c.y + 0.3), Pos2::new(c.x - 1.0, c.y + 3.2)], Stroke::new(1.6, cyan));
                            ui.painter().line_segment([Pos2::new(c.x - 1.0, c.y + 3.2), Pos2::new(c.x + 4.2, c.y - 2.8)], Stroke::new(1.6, cyan));
                        }
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new((row.min.x + 35.0).round(), row.center().y.round()),
                            label,
                            11.0,
                            CtWeight::SemiBold,
                            rgb(EditorPalette::TEXT_PRIMARY),
                            rbg,
                        );
                        if resp.clicked() {
                            ui_state.media_filter_kind = idx;
                            if state.prune_media_selection_by_kind(media_filter_kind_to_asset_kind(idx)) {
                                ui_state.stop_playback();
                                ui_state.reset_player_cache();
                            }
                            close_flt = true;
                        }
                    }
                });
            let click_away = ui.input(|i| {
                i.pointer.primary_pressed()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|p| !pop_rect.contains(p) && !filter_rect.contains(p))
            });
            if close_flt || click_away {
                ui_state.media_filter_menu_open = false;
            }
        }
    } else if state.active_media_tab == MediaMainTab::Media
        && state.selected_tree_child == MediaTreeChild::Media
    {
        // Exact CapCut 10.0 `LocalMediaImport2.qml:2933-3453` + `SubtitlesImportItem.qml` + `GenAiButton.qml`:
        // `138px` Import dropzone, `41px` `"No media? Create with these tools"` band (`12 + 14 + 15`), `80px` 3 cards.
        let empty_layout = compute_empty_media_import_layout(inner);
        let import_rect = empty_layout.import_rect;

        // Continuous L-shaped native CapCut `Import` dropzone (`inner \ notch_rect`) expanding into
        // the full lower-right region below `Record` with an exact uniform `7px` left & bottom gap.
        let rec_rect = empty_layout.record_card_rect;
        let notch_rect = empty_layout.notch_rect;
        // Register backdrop `imp_resp` FIRST and foreground `rec_resp` AFTER so egui z-order
        // routes hover/clicks on `Record` cleanly; exclude `notch_rect` from dropzone hover/click.
        let imp_resp =
            ui.interact(import_rect, egui::Id::NULL.with("ed_import_box"), Sense::click());
        let rec_resp =
            ui.interact(rec_rect, egui::Id::NULL.with("ed_media_empty_record"), Sense::click());

        let pointer_in_notch = ui
            .input(|i| i.pointer.hover_pos())
            .is_some_and(|p| notch_rect.contains(p));
        let imp_hovered = imp_resp.hovered()
            && !rec_resp.hovered()
            && !pointer_in_notch
            && !ui_state.media_import_menu_open;
        if imp_hovered || rec_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let imp_bg = if imp_hovered {
            EMPTY_MEDIA_IMPORT_HOVER_BG
        } else {
            rgb(EditorPalette::IMPORT_BOX_BG)
        };
        paint_l_notched_import_dropzone(
            ui.painter(),
            import_rect,
            notch_rect,
            8.0,
            imp_bg,
            Color32::from_rgb(0x46, 0x46, 0x49),
            1.0,
            2.0,
        );

        let sub_fg = EMPTY_MEDIA_IMPORT_SUB_FG;
        let sub_single = "Drag and drop videos, photos, and audio files here";
        let sub_single_w = cleartype_text.measure_width(
            ui,
            sub_single,
            EMPTY_MEDIA_IMPORT_SUB_PX,
            CtWeight::Regular,
            sub_fg,
            imp_bg,
        );
        let fits_single_line = sub_single_w <= (import_rect.width() - 32.0);

        // Optically centered `+ Import` lockup in the full-width lower region of the L-shape.
        let imp_label = "Import";
        let imp_tw = cleartype_text.measure_width(
            ui,
            imp_label,
            EMPTY_MEDIA_IMPORT_TITLE_PX,
            CtWeight::SemiBold,
            EMPTY_MEDIA_IMPORT_TITLE_FG,
            imp_bg,
        );
        let row_w = 18.0 + EMPTY_MEDIA_IMPORT_PLUS_GAP + imp_tw;
        let lower_mid_y = (notch_rect.max.y + import_rect.max.y) * 0.5;
        let opt_center_y = import_rect.center().y * 0.45 + lower_mid_y * 0.55;
        let row_cy = (opt_center_y + EMPTY_MEDIA_IMPORT_ROW_VOFFSET)
            .max(notch_rect.max.y + 24.0)
            .round();
        let circle_center = Pos2::new((import_rect.center().x - row_w * 0.5 + 9.0).round(), row_cy);
        ui.painter()
            .circle_filled(circle_center, 9.0, rgb(EditorPalette::BRAND_CYAN));
        ui.painter().image(
            editor_icons.import_plus.id(),
            Rect::from_center_size(circle_center, Vec2::splat(18.0)),
            uv,
            Color32::WHITE,
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new((circle_center.x + 9.0 + EMPTY_MEDIA_IMPORT_PLUS_GAP).round(), row_cy),
            imp_label,
            EMPTY_MEDIA_IMPORT_TITLE_PX,
            CtWeight::SemiBold,
            EMPTY_MEDIA_IMPORT_TITLE_FG,
            imp_bg,
        );

        // Subtitle below (`SubtitlesImportItem.qml:313-331`: `11px` Regular `#949494`).
        let sub_y = (row_cy + 24.0).round();
        if fits_single_line {
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(import_rect.center().x.round(), sub_y),
                sub_single,
                EMPTY_MEDIA_IMPORT_SUB_PX,
                CtWeight::Regular,
                sub_fg,
                imp_bg,
            );
        } else {
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(import_rect.center().x.round(), sub_y),
                "Drag and drop videos, photos, and",
                EMPTY_MEDIA_IMPORT_SUB_PX,
                CtWeight::Regular,
                sub_fg,
                imp_bg,
            );
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(import_rect.center().x.round(), (sub_y + 15.0).round()),
                "audio files here",
                EMPTY_MEDIA_IMPORT_SUB_PX,
                CtWeight::Regular,
                sub_fg,
                imp_bg,
            );
        }

        // Exact CapCut `Record` card (`~104×80px`, `GenAiButton.qml` + `LocalMediaImport2.qml:3443`)
        // nested cleanly inside the top-right `7px` cutout notch of the L-shaped `Import` dropzone.
        let rec_hovered = rec_resp.hovered();
        let rec_pressed = rec_resp.is_pointer_button_down_on();
        let rec_bg = if rec_pressed {
            GENAI_CARD_PRESS_BG
        } else if rec_hovered {
            GENAI_CARD_HOVER_BG
        } else {
            rgb(EditorPalette::PANEL_HEADER_BG)
        };
        ui.painter().rect(
            rec_rect,
            CornerRadius::same(8),
            rec_bg,
            Stroke::new(1.0, rgb(EditorPalette::CARD_BORDER)),
            StrokeKind::Inside,
        );
        let rec_h = rec_rect.height();
        let icon_y = (rec_rect.min.y + 20.0_f32.min((rec_h * 0.25).round())).round();
        ui.painter().image(
            editor_icons.record.id(),
            Rect::from_min_size(
                Pos2::new((rec_rect.center().x - 9.0).round(), icon_y),
                Vec2::splat(18.0),
            ),
            uv,
            Color32::WHITE,
        );
        let rec_label_cy =
            (icon_y + 18.0 + GENAI_CARD_TEXT_TOP_MARGIN_RECORD + 8.0).round();
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(rec_rect.center().x.round(), rec_label_cy),
            "Record",
            12.0,
            CtWeight::Regular,
            GENAI_CARD_LABEL_FG,
            rec_bg,
        );

        if rec_resp.clicked() {
            ui_state.media_import_menu_open = false;
            ui_state.screen_recorder.open_region_selector(ui.ctx());
        } else if imp_resp.clicked() && !pointer_in_notch {
            ui_state.media_import_menu_open = !ui_state.media_import_menu_open;
        }
        if ui_state.media_import_menu_open {
            show_media_import_popup(
                ui,
                import_rect,
                compute_media_import_popup_pos_for_dropzone(import_rect),
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                uv,
            );
        }
    } else if state.active_media_tab == MediaMainTab::Media
        && matches!(state.selected_tree_child, MediaTreeChild::Timeline | MediaTreeChild::Subprojects)
    {
        super::media_import_timeline_ui::show_timeline_or_subprojects_panel(
            ui,
            inner,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            panel_bg,
            uv,
            now,
        );
    } else if state.active_media_tab == MediaMainTab::Media
        && state.selected_tree_child == MediaTreeChild::Favorites
    {
        super::media_library_ui::show_media_favorites_panel(
            ui,
            inner,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            panel_bg,
            uv,
            now,
        );
    } else if state.active_media_tab == MediaMainTab::Media
        && super::media_library_catalog_win::is_media_library_child(state.selected_tree_child)
    {
        super::media_library_ui::show_media_library_panel(
            ui,
            inner,
            state.selected_tree_child,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            panel_bg,
            uv,
            now,
        );
    } else if state.active_media_tab == MediaMainTab::Media
        && state.selected_tree_child == MediaTreeChild::Presets
    {
        super::media_yours_presets_ui::show_media_yours_presets_panel(
            ui,
            inner,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            panel_bg,
            uv,
            now,
        );
    } else if state.active_media_tab == MediaMainTab::Media && state.selected_tree_child == MediaTreeChild::BrandAssets {
        // Header row: space name on left + refresh & settings icons on right.
        let hdr_y = (inner.min.y + 12.0).round();
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(inner.min.x, hdr_y),
            "doa ibu778 ruang",
            11.5,
            CtWeight::Regular,
            rgb(EditorPalette::TEXT_PRIMARY),
            panel_bg,
        );
        let set_rect = Rect::from_center_size(Pos2::new((inner.max.x - 10.0).round(), hdr_y), Vec2::splat(22.0));
        let sep_x = (set_rect.min.x - 6.0).round();
        let ref_rect = Rect::from_center_size(Pos2::new((sep_x - 16.0).round(), hdr_y), Vec2::splat(22.0));
        ui.painter().vline(sep_x, (hdr_y - 6.0)..=(hdr_y + 6.0), Stroke::new(1.0, Color32::from_rgb(0x3B, 0x3B, 0x3F)));

        let ref_resp = ui.interact(ref_rect, egui::Id::NULL.with("ed_brand_refresh"), Sense::click());
        if ref_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            ui.painter().rect_filled(ref_rect, CornerRadius::same(4), Color32::from_rgb(0x2E, 0x2E, 0x32));
        }
        ui.painter().image(editor_icons.brand_refresh.id(), Rect::from_center_size(ref_rect.center(), Vec2::splat(16.0)), uv, Color32::WHITE);
        if ref_resp.clicked() {
            ui_state.show_toast("Brand assets synced", now);
        }

        let set_resp = ui.interact(set_rect, egui::Id::NULL.with("ed_brand_settings"), Sense::click());
        if set_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            ui.painter().rect_filled(set_rect, CornerRadius::same(4), Color32::from_rgb(0x2E, 0x2E, 0x32));
        }
        ui.painter().image(editor_icons.brand_settings.id(), Rect::from_center_size(set_rect.center(), Vec2::splat(16.0)), uv, Color32::WHITE);
        if set_resp.clicked() {
            ui.ctx()
                .data_mut(|d| d.insert_temp(egui::Id::NULL.with("ed_brand_no_access_open"), true));
        }

        // Centered empty state: brand tag icon + 2-line message.
        let cy = (inner.center().y + 12.0).round();
        ui.painter().image(
            editor_icons.brand_assets_empty_icon.id(),
            Rect::from_center_size(Pos2::new(inner.center().x.round(), (cy - 22.0).round()), Vec2::new(36.0, 32.0)),
            uv,
            Color32::WHITE,
        );
        let line1 = "Your brand assets will appear here. Upload media in Brand";
        let line2 = "kit.";
        let muted_fg = rgb(EditorPalette::TEXT_MUTED);
        let l1_w = cleartype_text.measure_width(ui, line1, 11.0, CtWeight::Regular, muted_fg, panel_bg);
        let block_w = l1_w.min((inner.width() - 24.0).max(180.0));
        let start_x = (inner.center().x - block_w * 0.5).round();
        let y1 = (cy + 14.0).round();
        let y2 = (y1 + 16.0).round();
        cleartype_text.paint_left_center_w(ui, Pos2::new(start_x, y1), line1, 11.0, CtWeight::Regular, muted_fg, panel_bg);
        cleartype_text.paint_left_center_w(ui, Pos2::new(start_x, y2), line2, 11.0, CtWeight::Regular, muted_fg, panel_bg);
    } else if state.active_media_tab == MediaMainTab::Media && state.selected_tree_child == MediaTreeChild::DreaminaAssets {
        let box_h = (inner.height() * 0.58).clamp(118.0, 156.0).round();
        let dreamina_rect = Rect::from_min_size(inner.min, Vec2::new(inner.width(), box_h.min(inner.height())));
        let resp = ui.interact(dreamina_rect, egui::Id::NULL.with("ed_dreamina_sync_box"), Sense::click());
        let box_bg = if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            Color32::from_rgb(0x40, 0x40, 0x42)
        } else {
            Color32::from_rgb(0x38, 0x38, 0x38)
        };
        ui.painter().rect_filled(dreamina_rect, CornerRadius::same(8), box_bg);
        paint_dashed_rounded_rect(
            ui.painter(),
            dreamina_rect.shrink(0.5),
            7.5,
            1.0,
            Color32::from_rgb(0x4E, 0x4E, 0x52),
            1.0,
            3.0,
        );

        let label = "Sync from Dreamina";
        let tw = cleartype_text.measure_width(
            ui,
            label,
            12.5,
            CtWeight::Regular,
            rgb(EditorPalette::TEXT_PRIMARY),
            box_bg,
        );
        let row_w = 18.0 + 7.0 + tw;
        let row_cy = (dreamina_rect.center().y - 10.0).round();
        let circle_center = Pos2::new((dreamina_rect.center().x - row_w * 0.5 + 9.0).round(), row_cy);
        ui.painter().circle_filled(circle_center, 9.0, rgb(EditorPalette::BRAND_CYAN));
        ui.painter().image(
            editor_icons.import_plus.id(),
            Rect::from_center_size(circle_center, Vec2::splat(15.0)),
            uv,
            Color32::WHITE,
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new((circle_center.x + 9.0 + 7.0).round(), row_cy),
            label,
            12.5,
            CtWeight::Regular,
            rgb(EditorPalette::TEXT_PRIMARY),
            box_bg,
        );
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(dreamina_rect.center().x.round(), (row_cy + 21.0).round()),
            "You can sync assets from your same account.",
            10.5,
            CtWeight::Regular,
            rgb(EditorPalette::TEXT_MUTED),
            box_bg,
        );
        if resp.clicked() {
            ui_state.show_toast("Syncing assets from Dreamina...", now);
        }
    } else if state.active_media_tab == MediaMainTab::Media
        && state.selected_tree_child == MediaTreeChild::AiImage
    {
        super::media_generate_ui::render_ai_image_generate_panel(
            ui,
            content_rect,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            panel_bg,
            uv,
            now,
        );
    } else if state.active_media_tab == MediaMainTab::Media
        && state.selected_tree_child == MediaTreeChild::AiVideo
    {
        super::media_generate_ui::render_ai_video_generate_panel(
            ui,
            content_rect,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            panel_bg,
            uv,
            now,
        );
    } else if state.active_media_tab == MediaMainTab::Media
        && state.selected_tree_child == MediaTreeChild::AiDialogueScene
    {
        super::media_generate_ui::render_ai_dialogue_scene_panel(
            ui,
            content_rect,
            state,
            ui_state,
            cleartype_text,
            panel_bg,
            uv,
            now,
        );
    } else if state.active_media_tab == MediaMainTab::Captions {
        super::captions_panel_ui::render_captions_panel_content(
            ui,
            content_rect,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            panel_bg,
            uv,
            now,
        );
    } else if state.active_media_tab == MediaMainTab::Adjustment {
        super::adjustment_panel_ui::render_adjustment_panel_content(
            ui,
            content_rect,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            panel_bg,
            uv,
            now,
        );
    } else if state.active_media_tab == MediaMainTab::Audio {
        super::audio_library_ui::show_audio_panel_content(
            ui,
            content_rect,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            panel_bg,
            uv,
            now,
        );
    } else if state.active_media_tab == MediaMainTab::Stickers {
        super::stickers_panel_ui::show_stickers_panel_content(
            ui,
            content_rect,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            panel_bg,
            uv,
            now,
        );
    } else if state.active_media_tab == MediaMainTab::Effects {
        super::effects_panel_ui::show_effects_panel_content(
            ui,
            content_rect,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            panel_bg,
            uv,
            now,
        );
    } else if state.active_media_tab == MediaMainTab::Transitions {
        super::transitions_panel_ui::show_transitions_panel_content(
            ui,
            content_rect,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            panel_bg,
            uv,
            now,
        );
    } else if state.active_media_tab == MediaMainTab::Filters {
        super::filters_panel_ui::show_filters_panel_content(
            ui,
            content_rect,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            panel_bg,
            uv,
            now,
        );
    } else if state.active_media_tab == MediaMainTab::Templates {
        super::templates_panel_ui::show_templates_panel_content(
            ui,
            content_rect,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            panel_bg,
            uv,
            now,
        );
    } else if state.active_media_tab == MediaMainTab::AiAvatar {
        super::ai_avatar_panel_ui::show_ai_avatar_panel_content(
            ui,
            content_rect,
            state,
            ui_state,
            cleartype_text,
            panel_bg,
            now,
        );
    } else if state.active_media_tab == MediaMainTab::Text {
        show_text_panel_content(
            ui,
            content_rect,
            inner,
            state,
            ui_state,
            editor_icons,
            cleartype_text,
            panel_bg,
            uv,
            now,
        );
    } else {
        // Clean empty state when switching to Audio / Stickers / Effects / Subprojects.
        let heading = format!(
            "{} · {}",
            state.active_media_tab.label(),
            state.selected_tree_child.label()
        );
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(inner.center().x.round(), (inner.center().y - 8.0).round()),
            &heading,
            12.5,
            CtWeight::SemiBold,
            rgb(EditorPalette::TEXT_SECONDARY),
            panel_bg,
        );
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(inner.center().x.round(), (inner.center().y + 12.0).round()),
            "No items in this category yet",
            11.0,
            CtWeight::Regular,
            rgb(EditorPalette::TEXT_MUTED),
            panel_bg,
        );
    }
}

/// CapCut 10.0 `Text` tab left navigation sidebar (`NewTextInspector.qml` L48-111 & L320-353,
/// `NewVETree.qml`, `VETreeNewMainCellItem.qml`, and `VETreeNewSubCellItem.qml`):
/// `Add text` (leaf, active cyan), `Yours v`, `Text effects v`, `Text template v`,
/// `Auto captions` (leaf), `Local captions` (leaf), `Generate AI font` (leaf).
pub(super) fn show_text_left_tree(
    ui: &mut egui::Ui,
    tree_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
) {
    if state.selected_text_nav.is_hidden_in_text_tree() {
        state.selected_text_nav = TextTreeSelection::AddText;
    }
    let mut tree_row_count: usize = 0;
    for g in TextTreeGroup::VISIBLE {
        tree_row_count += 1;
        if state.is_text_group_expanded(g) {
            tree_row_count += g.children().len();
        }
    }
    let (tree_content_h, tree_max_scroll) = super::text_yours_ui::update_left_tree_scroll(
        ui,
        tree_rect,
        tree_row_count,
        &mut ui_state.text_tree_scroll_y,
    );

    ui.scope_builder(egui::UiBuilder::new().max_rect(tree_rect), |ui| {
        ui.set_clip_rect(tree_rect);
        let mut y = (tree_rect.min.y + 15.0 - ui_state.text_tree_scroll_y).round();
        let row_x = (tree_rect.min.x + 8.0).round();
        let row_w = (tree_rect.width() - 16.0).max(40.0);

        for group in TextTreeGroup::VISIBLE {
            let expanded = state.is_text_group_expanded(group);
            let group_rect = Rect::from_min_size(Pos2::new(row_x, y), Vec2::new(row_w, 24.0));
            let hit = group_rect.intersect(tree_rect);
            let resp = if hit.is_positive() {
                ui.interact(hit, egui::Id::NULL.with(("ed_txt_grp", group as usize)), Sense::click())
            } else {
                ui.interact(Rect::NOTHING, egui::Id::NULL.with(("ed_txt_grp", group as usize)), Sense::hover())
            };
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.clicked() {
                state.click_text_group(group);
            }
            // `VETreeNewMainCellItem.qml`: `#3B3B3B` (`Fill_Button_Level2`), `#454548` hover (`Black6_Btn_Level3`), `radius: 4`.
            let group_bg = if resp.hovered() {
                Color32::from_rgb(0x45, 0x45, 0x48)
            } else {
                rgb(EditorPalette::TREE_GROUP_BG)
            };
            ui.painter().rect_filled(group_rect, CornerRadius::same(4), group_bg);
            let is_group_active = state.is_text_group_active(group);
            let text_fg = if is_group_active {
                rgb(EditorPalette::BRAND_CYAN)
            } else {
                rgb(EditorPalette::TEXT_PRIMARY)
            };
            // `VETreeNewMainCellItem.qml` L23: `LVFont.SubtitleSemibold11`.
            let weight = if is_group_active {
                CtWeight::SemiBold
            } else {
                CtWeight::Medium
            };
            let right_reserve = if group.has_children() { 22.0 } else { 10.0 };
            let max_lbl_w = (group_rect.width() - right_reserve).max(24.0);
            let raw_lbl = group.label();
            let disp_lbl = super::text_yours_ui::fit_label_ellipsis(
                ui,
                cleartype_text,
                raw_lbl,
                11.0,
                weight,
                text_fg,
                group_bg,
                max_lbl_w,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(group_rect.min.x + 8.0, group_rect.center().y.round()),
                &disp_lbl,
                11.0,
                weight,
                text_fg,
                group_bg,
            );
            if disp_lbl != raw_lbl && resp.hovered() {
                resp.clone().on_hover_text(raw_lbl);
            }
            // Disclosure chevron only on expandable groups (`Yours`, `Text effects`, `Text template`),
            // matching `NewTextInspector.qml` L345 `setMarkAlwaysVisibleKeys`.
            if group.has_children() {
                paint_small_chevron(
                    ui.painter(),
                    Pos2::new(group_rect.max.x - 11.0, group_rect.center().y.round()),
                    expanded,
                    if is_group_active {
                        rgb(EditorPalette::BRAND_CYAN)
                    } else {
                        Color32::from_rgb(0xB8, 0xB8, 0xBE)
                    },
                );
            }
            y += 32.0;

            if expanded {
                for &child in group.children() {
                    let child_rect = Rect::from_min_size(Pos2::new(row_x, y), Vec2::new(row_w, 24.0));
                    let chit = child_rect.intersect(tree_rect);
                    let cresp = if chit.is_positive() {
                        ui.interact(chit, egui::Id::NULL.with(("ed_txt_child", child as usize)), Sense::click())
                    } else {
                        ui.interact(Rect::NOTHING, egui::Id::NULL.with(("ed_txt_child", child as usize)), Sense::hover())
                    };
                    let selected = state.selected_text_nav == TextTreeSelection::GroupChild(group, child);
                    if cresp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if cresp.clicked() {
                        state.select_text_child(group, child);
                    }
                    // `VETreeNewSubCellItem.qml` L90-93 + CapCut 10.0 `Text > Yours`:
                    // sub-items stay transparent (`panel_bg`) when idle (including active cyan item)
                    // and show a subtle `#353538` rounded pill (`Black5_Btn_Level2`) only on hover.
                    let cbg = if cresp.hovered() {
                        let c = Color32::from_rgb(0x35, 0x35, 0x38);
                        ui.painter().rect_filled(child_rect, CornerRadius::same(4), c);
                        c
                    } else {
                        panel_bg
                    };
                    // `VETreeNewSubCellItem.qml` L99-100: `SubtitleSemibold11`, cyan when selected,
                    // crisp `Text_Primary` when unselected.
                    let cfg = if selected {
                        rgb(EditorPalette::BRAND_CYAN)
                    } else {
                        rgb(EditorPalette::TEXT_PRIMARY)
                    };
                    let cweight = if selected {
                        CtWeight::SemiBold
                    } else {
                        CtWeight::Medium
                    };
                    let cmax_w = (child_rect.width() - 14.0).max(24.0);
                    let craw = child.label();
                    let cdisp = super::text_yours_ui::fit_label_ellipsis(
                        ui,
                        cleartype_text,
                        craw,
                        11.0,
                        cweight,
                        cfg,
                        cbg,
                        cmax_w,
                    );
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(child_rect.min.x + 8.0, child_rect.center().y.round()),
                        &cdisp,
                        11.0,
                        cweight,
                        cfg,
                        cbg,
                    );
                    if cdisp != craw && cresp.hovered() {
                        cresp.clone().on_hover_text(craw);
                    }
                    y += 32.0;
                }
            }
        }

        // `NewVETree.qml` L52-64: 12px top fade cap when scrolled + slim vertical scrollbar.
        if ui_state.text_tree_scroll_y > 0.5 {
            super::text_yours_ui::paint_vertical_scroll_fade(
                ui.painter(),
                tree_rect.min.x,
                tree_rect.max.x,
                tree_rect.min.y,
                (tree_rect.min.y + 12.0).min(tree_rect.max.y),
                6,
                220.0,
                panel_bg,
            );
        }
        super::text_yours_ui::paint_left_tree_scrollbar(
            ui,
            tree_rect,
            tree_content_h,
            tree_max_scroll,
            ui_state.text_tree_scroll_y,
        );
    });
}

/// Exact CapCut 10.0 `CommonItemView.qml` (`Drag.hotSpot = (width/2, height)`) floating `86×86`
/// drag preview rect for `Text > Add text > Default text` while outside the Timeline drop zone
/// (`media_1797901335517_42446ebf.png`: `86×86` `#3B3B3B` card, `2px` `#00C1CD` cyan rounded
/// border, centered white label, red `⊘` cursor positioned near bottom-center inside the card).
#[must_use]
pub(super) fn compute_default_text_drag_preview_rect(pointer: Pos2) -> Rect {
    Rect::from_min_size(
        Pos2::new((pointer.x - 43.0).round(), (pointer.y - 76.0).round()),
        Vec2::splat(86.0),
    )
}

/// Paints CapCut 10.0's floating `86×86` cyan-bordered drag snapshot (`grabToImage`) when dragging
/// `"Default text"` (or a Text panel item) outside the Timeline drop zone.
pub(super) fn paint_default_text_drag_preview(
    ui: &mut egui::Ui,
    pointer: Pos2,
    label: &str,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let rect = compute_default_text_drag_preview_rect(pointer);
    let area_rect = rect.expand(4.0);
    let drag_layer = egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::NULL.with("ed_default_text_drag_preview"),
    );
    ui.scope_builder(
        egui::UiBuilder::new().layer_id(drag_layer).max_rect(area_rect),
        |ui| {
            ui.set_clip_rect(area_rect);
            let fill = Color32::from_rgba_unmultiplied(0x3B, 0x3B, 0x3B, 238);
            ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(8),
                Stroke::new(2.0, rgb(EditorPalette::BRAND_CYAN)),
                StrokeKind::Inside,
            );
            let inner_clip = rect.shrink(5.0);
            ui.scope_builder(egui::UiBuilder::new().max_rect(inner_clip), |ui| {
                ui.set_clip_rect(inner_clip);
                cleartype_text.paint_center_w(
                    ui,
                    rect.center().round(),
                    label,
                    12.0,
                    CtWeight::Regular,
                    Color32::WHITE,
                    Color32::from_rgb(0x3B, 0x3B, 0x3B),
                );
            });
        },
    );
}

/// Exact CapCut 10.0 `Add text` -> `Default text` card geometry (`LVCommonCollectionPanel.qml`
/// `itemWidth: 86, itemHeight: 86, leftMargin: 12, topMargin: 8 + headerExtraMargin(4)` +
/// `ImportButton.qml` `18×18`, `rightMargin: 4, bottomMargin: 4`).
#[derive(Debug, Clone, Copy)]
pub(super) struct DefaultTextCardLayout {
    pub(super) card_rect: Rect,
    pub(super) add_btn_rect: Rect,
}

pub(super) fn compute_default_text_card_layout(content_rect: Rect) -> DefaultTextCardLayout {
    // `content_rect.min.x` sits on the `1px` `#070709` vertical divider; add `1px` divider + `12px` left margin.
    let card_min = Pos2::new(
        (content_rect.min.x + 1.0 + 12.0).round(),
        (content_rect.min.y + 12.0).round(),
    );
    let card_rect = Rect::from_min_size(card_min, Vec2::new(86.0, 86.0));
    let add_btn_rect = Rect::from_min_size(
        Pos2::new(
            (card_rect.max.x - 4.0 - 18.0).round(),
            (card_rect.max.y - 4.0 - 18.0).round(),
        ),
        Vec2::splat(18.0),
    );
    DefaultTextCardLayout {
        card_rect,
        add_btn_rect,
    }
}

/// Right content pane for the `Text` tab (`NewTextInspector.qml` + `TextCreateAndPresetPanelView.qml`
/// + `TextCreateInfoView2.qml` + `ImportButton.qml`).
#[allow(clippy::too_many_arguments)]
pub(super) fn show_text_panel_content(
    ui: &mut egui::Ui,
    content_rect: Rect,
    inner: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    panel_bg: Color32,
    uv: Rect,
    now: f64,
) {
    match state.selected_text_nav {
        TextTreeSelection::AddText => {
            let layout = compute_default_text_card_layout(content_rect);
            let card_rect = layout.card_rect;
            let add_btn_rect = layout.add_btn_rect;
            let mut add_btn_tooltip: Option<Pos2> = None;
            let menu_id = egui::Id::NULL.with("ed_txt_default_ctx_menu");
            let mut ctx_menu_pos: Option<Pos2> = ui.ctx().data(|d| d.get_temp(menu_id));
            let mut insert_default_text = false;

            ui.scope_builder(egui::UiBuilder::new().max_rect(content_rect), |ui| {
                ui.set_clip_rect(content_rect);

                // Register card body FIRST and bottom-right `18×18` cyan `+` button SECOND so `+`
                // sits on top of egui's hit-test stack and captures clicks cleanly.
                let card_hit = card_rect.intersect(content_rect);
                let card_resp = if card_hit.is_positive() {
                    ui.interact(card_hit, egui::Id::NULL.with("ed_txt_default_card"), Sense::click_and_drag())
                } else {
                    ui.interact(Rect::NOTHING, egui::Id::NULL.with("ed_txt_default_card"), Sense::hover())
                };
                let add_hit = add_btn_rect.intersect(content_rect);
                let add_resp = if add_hit.is_positive() {
                    ui.interact(add_hit, egui::Id::NULL.with("ed_txt_default_add"), Sense::click())
                } else {
                    ui.interact(Rect::NOTHING, egui::Id::NULL.with("ed_txt_default_add"), Sense::hover())
                };

                if card_resp.drag_started() && !add_resp.hovered() {
                    // CapCut 10.0 `LVCollectionItemView.qml` + `TextCreateInfoView2.qml`:
                    // dragging lifts the cyan-bordered snapshot off the grid and leaves ZERO cyan
                    // outline on the static card in `Text > Add text` (both during drag and on drop).
                    ui_state.default_text_card_selected = false;
                    ui_state.dragging_default_text = true;
                    ctx_menu_pos = None;
                }

                let add_hovered = add_resp.hovered() && !ui_state.dragging_default_text;
                let card_hovered = (card_resp.hovered() || add_hovered) && !ui_state.dragging_default_text;
                ui_state.default_text_card_hovered = card_hovered;
                if card_hovered {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if card_resp.secondary_clicked() {
                    ui_state.default_text_card_selected = true;
                    ctx_menu_pos = ui
                        .input(|i| i.pointer.interact_pos())
                        .or(Some(card_rect.center()));
                }
                if add_resp.clicked() || card_resp.double_clicked() {
                    // CapCut 10.0 `ImportButton.qml` + `OnlineEffectItemView.qml`:
                    // clicking `+` calls `baseViewModel.importClicked()` directly without selecting
                    // the `Default text` card — ZERO cyan outline on the card.
                    ui_state.default_text_card_selected = false;
                    ctx_menu_pos = None;
                    insert_default_text = true;
                } else if card_resp.clicked() {
                    ui_state.default_text_card_selected = true;
                    ctx_menu_pos = None;
                } else if ui.input(|i| {
                    i.pointer.primary_clicked()
                        && i.pointer
                            .interact_pos()
                            .is_some_and(|p| !card_rect.contains(p))
                }) {
                    ui_state.default_text_card_selected = false;
                }

                // Keyboard quick-insert (`Enter`) when `Default text` card is focused and no text editor owns focus.
                if ui_state.default_text_card_selected
                    && !ui.ctx().egui_wants_keyboard_input()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                {
                    insert_default_text = true;
                    ctx_menu_pos = None;
                }

                // `TextCreateInfoView2.qml` L13-17: `radius: 8`, `color: LVColor.Fill_Background_Level5` (`#3B3B3B`).
                let card_bg = Color32::from_rgb(0x3B, 0x3B, 0x3B);
                ui.painter().rect_filled(card_rect, CornerRadius::same(8), card_bg);

                if !ui_state.dragging_default_text && ui_state.default_text_card_selected {
                    // `CommonItemView.qml` L30-31: `borderColor: LVColor.Brand_Primary_Default`, `borderWidth: 1.5`.
                    // Hovering without selection (`LVCollectionItemView.qml` `showBorder: false`) draws NO outline.
                    ui.painter().rect_stroke(
                        card_rect,
                        CornerRadius::same(8),
                        Stroke::new(1.5, rgb(EditorPalette::BRAND_CYAN)),
                        StrokeKind::Inside,
                    );
                }

                // Centered `"Default text"` label (`TextCreateInfoView2.qml` L33-45: `LVFont.SubtitleRegular12`, `white`).
                cleartype_text.paint_center_w(
                    ui,
                    Pos2::new(card_rect.center().x.round(), card_rect.center().y.round()),
                    "Default text",
                    12.0,
                    CtWeight::Regular,
                    Color32::WHITE,
                    card_bg,
                );

                // Bottom-right `18×18` cyan `+` circle (`ImportButton.qml` + `add.svg`) shown only on hover.
                if card_hovered {
                    let btn_fill = if add_hovered {
                        rgb(EditorPalette::BRAND_CYAN_HOVER)
                    } else {
                        rgb(EditorPalette::BRAND_CYAN)
                    };
                    ui.painter().circle_filled(add_btn_rect.center(), 9.0, btn_fill);
                    ui.painter().image(
                        editor_icons.media_card_add.id(),
                        add_btn_rect,
                        uv,
                        Color32::WHITE,
                    );
                }

                if add_hovered {
                    add_btn_tooltip = Some(Pos2::new(add_btn_rect.center().x, add_btn_rect.max.y + 6.0));
                }
            });

            if let Some(mpos) = ctx_menu_pos {
                let menu_w = 128.0_f32;
                let menu_h = 38.0_f32;
                let screen = ui.ctx().content_rect();
                let clamped = Pos2::new(
                    mpos.x.min((screen.max.x - menu_w - 6.0).max(screen.min.x)).round(),
                    mpos.y.min((screen.max.y - menu_h - 6.0).max(screen.min.y)).round(),
                );
                let mrect = Rect::from_min_size(clamped, Vec2::new(menu_w, menu_h));
                let mbg = Color32::from_rgb(0x28, 0x28, 0x2D);
                egui::Area::new(egui::Id::NULL.with("ed_txt_default_ctx_area"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(mrect.min)
                    .show(ui.ctx(), |ui| {
                        ui.painter().rect(
                            mrect,
                            CornerRadius::same(6),
                            mbg,
                            Stroke::new(1.0, Color32::from_rgb(0x3C, 0x3C, 0x42)),
                            StrokeKind::Inside,
                        );
                        let row_r = Rect::from_min_size(
                            Pos2::new(mrect.min.x + 5.0, mrect.min.y + 5.0),
                            Vec2::new(menu_w - 10.0, 28.0),
                        );
                        let rresp = ui.interact(
                            row_r,
                            egui::Id::NULL.with("ed_txt_default_ctx_add_track"),
                            Sense::click(),
                        );
                        if rresp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            ui.painter().rect_filled(row_r, CornerRadius::same(4), Color32::from_rgb(0x36, 0x36, 0x3D));
                        }
                        let rbg = if rresp.hovered() { Color32::from_rgb(0x36, 0x36, 0x3D) } else { mbg };
                        cleartype_text.paint_left_center_w(
                            ui,
                            Pos2::new(row_r.min.x + 10.0, row_r.center().y),
                            "Add to track",
                            11.0,
                            CtWeight::Medium,
                            Color32::WHITE,
                            rbg,
                        );
                        if rresp.clicked() {
                            ui_state.default_text_card_selected = false;
                            insert_default_text = true;
                            ctx_menu_pos = None;
                        }
                    });
                let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
                let out_click = ui.input(|i| {
                    i.pointer.primary_pressed()
                        && i.pointer.interact_pos().is_some_and(|p| !mrect.contains(p))
                });
                if esc || out_click {
                    ctx_menu_pos = None;
                }
            }

            if insert_default_text {
                let was_empty = !state.has_any_timeline_content();
                if state
                    .add_default_text_clip(
                        state.timeline_playhead_secs,
                        ::timeline::DEFAULT_TEXT_DURATION_SECS,
                    )
                    .is_some()
                {
                    if was_empty {
                        let (vp_w, left_m) = ui_state.timeline_viewport_metrics();
                        state.zoom_for_first_clip_in_empty_timeline(vp_w, left_m);
                        ui_state.timeline_scroll_x = 0.0;
                    }
                    state.auto_saved_time = Some(media_import::local_time_hms());
                    ui_state.reset_player_cache();
                    ui_state.show_toast("Added Default text to track", now);
                } else {
                    ui_state.show_toast("Unlock the text track to add text", now);
                }
            }

            ui.ctx().data_mut(|d| {
                if let Some(p) = ctx_menu_pos {
                    d.insert_temp(menu_id, p);
                } else {
                    d.remove::<Pos2>(menu_id);
                }
            });

            if let Some(tip_anchor) = add_btn_tooltip {
                let tip_text = "Add to track";
                let tip_bg = Color32::from_rgb(0x14, 0x14, 0x16);
                let tip_w =
                    cleartype_text.measure_width(ui, tip_text, 10.0, CtWeight::Regular, Color32::WHITE, tip_bg)
                        + 12.0;
                let tip_pos = Pos2::new((tip_anchor.x - tip_w * 0.5).round(), tip_anchor.y.round());
                egui::Area::new(egui::Id::NULL.with("ed_txt_add_btn_tip"))
                    .order(egui::Order::Tooltip)
                    .fixed_pos(tip_pos)
                    .interactable(false)
                    .show(ui.ctx(), |ui| {
                        let (tr, _) = ui.allocate_exact_size(Vec2::new(tip_w, 20.0), Sense::hover());
                        ui.painter().rect(
                            tr,
                            CornerRadius::same(4),
                            tip_bg,
                            Stroke::new(1.0, Color32::from_rgb(0x2E, 0x2E, 0x32)),
                            StrokeKind::Inside,
                        );
                        cleartype_text.paint_center_w(
                            ui,
                            tr.center(),
                            tip_text,
                            10.0,
                            CtWeight::Regular,
                            Color32::WHITE,
                            tip_bg,
                        );
                    });
            }
        }
        TextTreeSelection::GroupChild(TextTreeGroup::Yours, TextTreeChild::Favorites) => {
            super::text_yours_ui::show_text_yours_favorites_panel(
                ui,
                content_rect,
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                panel_bg,
                uv,
                now,
            );
        }
        TextTreeSelection::GroupChild(
            TextTreeGroup::Yours,
            TextTreeChild::MyPresets | TextTreeChild::BrandPresets,
        ) => {
            super::text_yours_ui::show_text_yours_presets_panel(
                ui,
                content_rect,
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                panel_bg,
                uv,
                now,
            );
        }
        TextTreeSelection::GroupChild(TextTreeGroup::Yours, TextTreeChild::AiFonts) => {
            super::text_yours_ui::show_text_yours_ai_fonts_panel(
                ui,
                content_rect,
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                panel_bg,
                uv,
                now,
            );
        }
        TextTreeSelection::AutoCaptions => {
            super::captions_panel_ui::render_auto_captions_or_lyrics_panel(
                ui,
                content_rect,
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                panel_bg,
                uv,
                now,
                false,
            );
        }
        TextTreeSelection::LocalCaptions => {
            super::captions_panel_ui::render_local_captions_panel(
                ui,
                content_rect,
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                uv,
                now,
            );
        }
        TextTreeSelection::GenerateAiFont => {
            super::captions_panel_ui::render_generate_ai_font_panel(
                ui,
                content_rect,
                state,
                ui_state,
                cleartype_text,
                panel_bg,
                now,
            );
        }
        TextTreeSelection::GroupChild(TextTreeGroup::TextEffects | TextTreeGroup::TextTemplate, child) => {
            super::text_yours_ui::show_text_left_effects_or_template_panel(
                ui,
                content_rect,
                child,
                state,
                ui_state,
                editor_icons,
                cleartype_text,
                panel_bg,
                uv,
                now,
            );
        }
        other => {
            let heading = format!("Text · {}", other.display_label());
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(inner.center().x.round(), (inner.center().y - 8.0).round()),
                &heading,
                12.5,
                CtWeight::SemiBold,
                rgb(EditorPalette::TEXT_SECONDARY),
                panel_bg,
            );
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(inner.center().x.round(), (inner.center().y + 12.0).round()),
                "No items in this category yet",
                11.0,
                CtWeight::Regular,
                rgb(EditorPalette::TEXT_MUTED),
                panel_bg,
            );
        }
    }
}

/// Panel 2: Top-Center `Details` Inspector (`PanelSettingCommonView.qml` + `ProjectConfigView.qml`).
pub(super) fn show_details_panel(
    ui: &mut egui::Ui,
    rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let (header_rect, body_rect) =
        paint_panel_shell(ui.painter(), rect, EditorLayoutMetrics::PANEL_HEADER_HEIGHT);

    // Header tab: cyan `"Details"` (`VESettingPanelMainTabControl.qml`: `SubtitleSemibold12`, `Brand_Primary_Default`).
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new((header_rect.min.x + 12.0).round(), header_rect.center().y.round()),
        "Details",
        12.0,
        CtWeight::SemiBold,
        rgb(EditorPalette::BRAND_CYAN),
        rgb(EditorPalette::PANEL_HEADER_BG),
    );

    show_details_body(ui, body_rect, state, ui_state, editor_icons, cleartype_text);
}

/// Shared scrollable project metadata body + `Modify` footer (`ProjectConfigView.qml`),
/// used by both the empty-timeline `Details` panel and the `Project | Details` inspector tab.
pub(super) fn show_details_body(
    ui: &mut egui::Ui,
    body_rect: Rect,
    state: &mut EditorWorkspaceState,
    ui_state: &mut EditorUiState,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let r = EditorLayoutMetrics::PANEL_RADIUS;

    // Bottom footer (`ProjectConfigView.qml`: `controlItem.height: 36`, `Fill_Background_Level4`, bottom `r=8`).
    let footer_h = EditorLayoutMetrics::DETAILS_FOOTER_HEIGHT;
    let footer_rect = Rect::from_min_max(
        Pos2::new(body_rect.min.x, (body_rect.max.y - footer_h).max(body_rect.min.y)),
        body_rect.max,
    );
    let list_rect = Rect::from_min_max(body_rect.min, Pos2::new(body_rect.max.x, footer_rect.min.y));

    ui.painter().rect_filled(
        footer_rect,
        CornerRadius { nw: 0, ne: 0, sw: r, se: r },
        rgb(EditorPalette::PANEL_HEADER_BG),
    );

    // `Modify` button (`ProjectConfigView.qml:295-300`: `width: 72`, `height: 20`, `rightMargin: 12`, `#4F4F4F`).
    let mod_rect = Rect::from_min_size(
        Pos2::new((footer_rect.max.x - 12.0 - 72.0).round(), (footer_rect.center().y - 10.0).round()),
        Vec2::new(72.0, 20.0),
    );
    let mod_resp = ui.interact(mod_rect, egui::Id::NULL.with("ed_details_modify"), Sense::click());
    let mod_bg = if mod_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        rgb(EditorPalette::MODIFY_BTN_HOVER)
    } else {
        rgb(EditorPalette::MODIFY_BTN_BG)
    };
    ui.painter().rect_filled(mod_rect, CornerRadius::same(4), mod_bg);
    cleartype_text.paint_center_w(
        ui,
        mod_rect.center().round(),
        "Modify",
        11.5,
        CtWeight::SemiBold,
        rgb(EditorPalette::TEXT_PRIMARY),
        mod_bg,
    );
    if mod_resp.clicked() {
        ui_state.modify_dialog_open = true;
    }

    // Scrollable project metadata key-value rows (`ProjectConfigView.qml`: firstColumnWidth 132, hmargin 12, vmargin 16, vSpacing 16).
    let full_path = state.details.full_path();
    let label_col_w = 132.0_f32.min((list_rect.width() * 0.38).max(96.0)).round();
    let val_x = (list_rect.min.x + 12.0 + label_col_w + 8.0).round();
    let val_max_w = (list_rect.max.x - 12.0 - val_x).max(60.0);
    let path_lines = wrap_text_lines(
        ui,
        cleartype_text,
        &full_path,
        11.5,
        val_max_w,
        rgb(EditorPalette::TEXT_SECONDARY),
        rgb(EditorPalette::PANEL_BG),
    );
    let total_rows_h = 15.0
        + 16.0 + 16.0 // Name
        + (path_lines.len().max(1) as f32 * 14.0) + 16.0 // Path
        + 16.0 + 16.0 // Imported media
        + 16.0 + 16.0 // Arrange layers
        + 16.0 + 16.0 // Proxy
        + 1.0 + 16.0  // Separator
        + 16.0 + 16.0 // Aspect ratio
        + 16.0 + 16.0 // Resolution
        + 16.0 + 8.0; // Frame rate

    let max_scroll = (total_rows_h - list_rect.height()).max(0.0);
    if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| list_rect.contains(p))) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.1 {
            ui_state.details_scroll_y = (ui_state.details_scroll_y - dy).clamp(0.0, max_scroll);
        }
    } else {
        ui_state.details_scroll_y = ui_state.details_scroll_y.clamp(0.0, max_scroll);
    }

    let bg = rgb(EditorPalette::PANEL_BG);
    let key_fg = rgb(EditorPalette::TEXT_MUTED);
    let val_fg = rgb(EditorPalette::TEXT_SECONDARY);
    let left_x = (list_rect.min.x + 12.0).round();

    ui.scope_builder(egui::UiBuilder::new().max_rect(list_rect), |ui| {
        ui.set_clip_rect(list_rect);
        let mut y = (list_rect.min.y + 15.0 - ui_state.details_scroll_y).round();

        // Helper for single-line detail row with optional `?` tooltip icon.
        let paint_row = |ui: &mut egui::Ui,
                         ct: &mut ClearTypeTextCache,
                         key: &str,
                         val: &str,
                         help_tip: Option<&str>,
                         y: &mut f32| {
            let cy = (*y + 8.0).round();
            ct.paint_left_center_w(
                ui,
                Pos2::new(left_x, cy),
                key,
                11.5,
                CtWeight::Regular,
                key_fg,
                bg,
            );
            if let Some(tip) = help_tip {
                let kw = ct.measure_width(ui, key, 11.5, CtWeight::Regular, key_fg, bg);
                let icon_rect = Rect::from_min_size(
                    Pos2::new((left_x + kw + 5.0).round(), (cy - 5.0).round()),
                    Vec2::splat(10.0),
                );
                ui.painter()
                    .image(editor_icons.help_tip.id(), icon_rect, uv, Color32::WHITE);
                let hit = icon_rect.intersect(list_rect);
                if hit.is_positive() {
                    let resp = ui.interact(hit, egui::Id::NULL.with(("ed_det_tip", key)), Sense::hover());
                    if resp.hovered() {
                        paint_instant_lv_tooltip(
                            ui,
                            Pos2::new(icon_rect.center().x, icon_rect.max.y - 2.0),
                            ui.ctx().content_rect(),
                            tip,
                            ct,
                        );
                    }
                }
            }
            ct.paint_left_center_w(
                ui,
                Pos2::new(val_x, cy),
                val,
                11.5,
                CtWeight::Regular,
                val_fg,
                bg,
            );
            *y += 32.0;
        };

        paint_row(ui, cleartype_text, "Name:", &state.details.name, None, &mut y);

        // Multi-line wrapped `Path:` row.
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(left_x, (y + 8.0).round()),
            "Path:",
            11.5,
            CtWeight::Regular,
            key_fg,
            bg,
        );
        for (li, line) in path_lines.iter().enumerate() {
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(val_x, (y + 8.0 + (li as f32) * 14.0).round()),
                line,
                11.5,
                CtWeight::Regular,
                val_fg,
                bg,
            );
        }
        y += (path_lines.len().max(1) as f32) * 14.0 + 16.0;

        paint_row(ui, cleartype_text, "Imported media:", &state.details.imported_media, None, &mut y);
        paint_row(
            ui,
            cleartype_text,
            "Arrange layers",
            state.details.arrange_layers_label(),
            Some("Layers can be reordered in every new project by default."),
            &mut y,
        );
        paint_row(
            ui,
            cleartype_text,
            "Proxy:",
            state.details.proxy_label(),
            Some("Turn on proxy mode to improve editing fluidity without\naffecting the final exported video quality"),
            &mut y,
        );

        // `LVColor.Line_Level2` 1px separator (`ProjectConfigView.qml` line 105, `#373737` at `relY = 202`).
        ui.painter().rect_filled(
            Rect::from_min_size(
                Pos2::new(left_x, (y + 1.0).round()),
                Vec2::new((list_rect.width() - 24.0).max(10.0), 1.0),
            ),
            CornerRadius::ZERO,
            Color32::from_rgb(0x37, 0x37, 0x37),
        );
        y += 17.0;

        paint_row(ui, cleartype_text, "Aspect ratio:", &state.details.aspect_ratio, None, &mut y);
        let res_label = state.details.resolution_display_label();
        paint_row(ui, cleartype_text, "Resolution:", &res_label, None, &mut y);
        paint_row(ui, cleartype_text, "Frame rate:", &state.details.frame_rate, None, &mut y);
    });
}

#[derive(Debug, Clone, Copy)]
pub(super) struct MediaToolbarLayout {
    pub(super) top_y: f32,
    pub(super) left_x: f32,
    pub(super) btn_h: f32,
    pub(super) import_btn: Rect,
    pub(super) record_btn: Rect,
    pub(super) search_btn: Option<Rect>,
    pub(super) sep_search: Option<Rect>,
    pub(super) sep_ai_leading: Option<Rect>,
    pub(super) view_btn: Option<Rect>,
    pub(super) sep_view_sort: Option<Rect>,
    pub(super) sort_btn: Option<Rect>,
    pub(super) sep_sort_filter: Rect,
    pub(super) filter_btn: Rect,
    pub(super) blank_gap: Rect,
}

/// Computes exact CapCut 10.0 `LocalMediaImport.qml` populated toolbar rects for `content_rect`.
pub(super) fn compute_media_toolbar_layout(content_rect: Rect) -> MediaToolbarLayout {
    let top_y = (content_rect.min.y + 12.0).round();
    let left_x = (content_rect.min.x + 12.0).round();
    let btn_h = 24.0;
    let sep_top = top_y + 8.0;
    let sep_rect = |slot_min_x: f32| -> Rect {
        Rect::from_min_size(Pos2::new((slot_min_x + 4.0).round(), sep_top), Vec2::new(1.0, 8.0))
    };

    let import_btn = Rect::from_min_size(Pos2::new(left_x, top_y), Vec2::new(72.0, btn_h));
    let record_btn = Rect::from_min_size(
        Pos2::new((import_btn.max.x + 8.0).round(), top_y),
        Vec2::new(64.0, btn_h),
    );

    // `rightFunctionBar` has `width: 130, rightMargin: 12` when wide enough; when `aiGroupButton` is
    // hidden its 6 visible `Row` items occupy 115px (`sep(9)+grid(24)+sep(9)+sort(32)+sep(9)+filter(32)`),
    // leaving 15px trailing space inside the 130px box. When narrower than 332px, drop the 15px pad.
    let filter_right = if content_rect.width() >= 332.0 {
        (content_rect.max.x - 12.0 - 15.0).round()
    } else {
        (content_rect.max.x - 12.0).round()
    };

    let filter_btn = Rect::from_min_size(
        Pos2::new(filter_right - 32.0, top_y),
        Vec2::new(32.0, btn_h),
    );
    let sep_sort_filter = sep_rect(filter_btn.min.x - 9.0);

    let sort_cand = Rect::from_min_size(
        Pos2::new(filter_btn.min.x - 9.0 - 32.0, top_y),
        Vec2::new(32.0, btn_h),
    );
    let sort_btn = (sort_cand.min.x >= record_btn.max.x + 2.0).then_some(sort_cand);

    let sep_vs_slot = sort_cand.min.x - 9.0;
    let sep_view_sort = sort_btn.map(|_| sep_rect(sep_vs_slot));

    let view_cand = Rect::from_min_size(
        Pos2::new(sep_vs_slot - 24.0, top_y),
        Vec2::new(24.0, btn_h),
    );
    let view_btn = (sort_btn.is_some() && view_cand.min.x >= record_btn.max.x + 2.0).then_some(view_cand);

    let right_bar_min_x = if content_rect.width() >= 332.0 {
        (view_cand.min.x - 9.0).round()
    } else {
        view_cand.min.x
    };
    let sep_ai_leading = (content_rect.width() >= 332.0 && view_btn.is_some())
        .then(|| sep_rect(right_bar_min_x));

    // `sep` (`width: 1`, `rightMargin: 2` left of `rightFunctionBar`) + `searchBtn` (`24×24`, `rightMargin: 2`).
    let sep_s_cand = Rect::from_min_size(
        Pos2::new((right_bar_min_x - 3.0).round(), sep_top),
        Vec2::new(1.0, 8.0),
    );
    let search_cand = Rect::from_min_size(
        Pos2::new((sep_s_cand.min.x - 2.0 - 24.0).round(), top_y),
        Vec2::new(24.0, btn_h),
    );
    let (search_btn, sep_search) = if view_btn.is_some() && search_cand.min.x >= record_btn.max.x + 2.0 {
        (Some(search_cand), Some(sep_s_cand))
    } else {
        (None, None)
    };

    let right_edge_x = search_btn
        .map(|r| r.min.x)
        .or_else(|| view_btn.map(|r| r.min.x))
        .or_else(|| sort_btn.map(|r| r.min.x))
        .unwrap_or(filter_btn.min.x);
    let blank_gap = if right_edge_x - 2.0 > record_btn.max.x + 2.0 {
        Rect::from_min_max(
            Pos2::new(record_btn.max.x + 2.0, content_rect.min.y),
            Pos2::new(right_edge_x - 2.0, top_y + btn_h + 4.0),
        )
    } else {
        Rect::NOTHING
    };

    MediaToolbarLayout {
        top_y,
        left_x,
        btn_h,
        import_btn,
        record_btn,
        search_btn,
        sep_search,
        sep_ai_leading,
        view_btn,
        sep_view_sort,
        sort_btn,
        sep_sort_filter,
        filter_btn,
        blank_gap,
    }
}
