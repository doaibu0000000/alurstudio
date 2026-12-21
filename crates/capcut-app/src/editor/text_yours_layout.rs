//! Pure CapCut 10.0.0.4298 `Text > Yours` QML layout and wrapping geometry helpers.
//!
//! Formulas are extracted directly via REA from `VECreator.dll` QML resources
//! (`NewLoadTipPanel.qml`, `CanDropExpandCategoryView.qml`, `BrandMaterialMenuBar.qml`,
//! `LVCommonCollectionPanel.qml`, `AIFontAssetList.qml`) and cross-checked against
//! `rust-anything` recorded QML JS reference cases.

/// Computed horizontal geometry for CapCut's `NewLoadTipPanel.qml` L283-323
/// inline prefix + cyan link empty-state CTA block (`Your favorite items will appear here.` +
/// `View text effects` / `View text templates`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct EmptyCtaLayout {
    pub prefix_max_width: f32,
    pub total_row_width: f32,
    pub wrapped: bool,
}

/// `NewLoadTipPanel.qml` L290-302:
/// `noDataTips1.width = Math.min(noDataPage.width - (linkTextInNewline ? 0 : noDataTips2.contentWidth) - 16, implicitWidth)`.
#[must_use]
#[allow(dead_code)]
pub(super) fn compute_empty_cta_layout(
    body_width: f32,
    prefix_width: f32,
    link_width: f32,
    link_in_newline: bool,
) -> EmptyCtaLayout {
    let page_w = body_width.max(0.0);
    let link_w = link_width.max(0.0);
    let pre_w = prefix_width.max(0.0);
    let reserve = if link_in_newline { 0.0 } else { link_w };
    let max_prefix = (page_w - reserve - 16.0).max(0.0);
    let clamped_prefix = max_prefix.min(pre_w);
    let wrapped = clamped_prefix < pre_w;
    let total_row_width = clamped_prefix + if link_in_newline { 0.0 } else { link_w };
    EmptyCtaLayout {
        prefix_max_width: clamped_prefix,
        total_row_width,
        wrapped,
    }
}

/// `NewLoadTipPanel.qml` L263: `topMargin: 80` for the `48×48` empty icon box,
/// clamped gracefully when the panel is vertically short so icon + caption stay inside `body_r`.
#[must_use]
#[allow(dead_code)]
pub(super) fn compute_empty_icon_top(body_min_y: f32, body_height: f32, qml_top_margin: f32) -> f32 {
    let desired = body_min_y + qml_top_margin;
    let max_top = body_min_y + ((body_height - 76.0) * 0.5).max(8.0);
    desired.min(max_top).round()
}

/// `CanDropExpandCategoryView.qml` L58-59:
/// `textLeftMargin: 12`, `textRightMargin: 12` => `ceil(text_width + 24)`.
#[must_use]
#[allow(dead_code)]
pub(super) fn compute_category_pill_width(text_width: f32) -> f32 {
    (text_width.max(0.0) + 24.0).ceil()
}

/// `BrandMaterialMenuBar.qml` L22:
/// `isShowEnter: groupViewModel.length <= 1` (show space switcher chevron only when `> 1` space).
#[must_use]
#[allow(dead_code)]
pub(super) const fn brand_space_shows_dropdown(group_count: usize) -> bool {
    group_count > 1
}

/// `LVCommonCollectionPanel.qml` L106-134:
/// Computes grid column count for `item_width` (`86px`) and `item_spacing` (`12px`/`16px`).
#[must_use]
#[allow(dead_code)]
pub(super) fn compute_grid_columns(avail_width: f32, item_width: f32, item_spacing: f32) -> usize {
    if item_width <= 0.0 {
        return 1;
    }
    let sp = item_spacing.max(0.0);
    let denom = item_width + sp;
    (((avail_width.max(0.0) + sp) / denom).floor() as usize).max(1)
}

/// Greedy word-wrap reproducing Qt `Text.Wrap` inside `noDataTips1` so
/// `"Your favorite items will appear here."` breaks into
/// `["Your favorite items will appear", "here."]` at narrow CapCut panel widths.
#[allow(dead_code)]
pub(super) fn wrap_words_to_width<F>(text: &str, max_width: f32, mut measure: F) -> Vec<String>
where
    F: FnMut(&str) -> f32,
{
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }
    if max_width <= 0.0 || measure(text.trim()) <= max_width {
        return vec![text.trim().to_owned()];
    }
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in words {
        if current.is_empty() {
            current.push_str(word);
        } else {
            let candidate = format!("{current} {word}");
            if measure(&candidate) <= max_width {
                current = candidate;
            } else {
                lines.push(std::mem::take(&mut current));
                current.push_str(word);
            }
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_cta_layout_wraps_narrow_capcut_screenshot_and_keeps_wide_single_line() {
        // Matches CapCut 10.0 narrow panel (`~290px` body width): wraps prefix cleanly beside link.
        let narrow = compute_empty_cta_layout(290.0, 195.0, 96.0, false);
        assert!(narrow.wrapped);
        assert!((narrow.prefix_max_width - 178.0).abs() < 1e-4);
        assert!((narrow.total_row_width - 274.0).abs() < 1e-4);

        // Matches wide panel (`~340px` body width): stays on one centered line.
        let wide = compute_empty_cta_layout(340.0, 195.0, 96.0, false);
        assert!(!wide.wrapped);
        assert!((wide.prefix_max_width - 195.0).abs() < 1e-4);
        assert!((wide.total_row_width - 291.0).abs() < 1e-4);

        // Newline mode reserves 0 horizontal width for link.
        let nl = compute_empty_cta_layout(220.0, 195.0, 96.0, true);
        assert!(!nl.wrapped);
        assert!((nl.total_row_width - 195.0).abs() < 1e-4);
    }

    #[test]
    fn empty_icon_top_clamps_on_short_panels_and_keeps_qml_80px_on_tall_panels() {
        // Tall panel (`body_h = 280`): uses exact `NewLoadTipPanel.qml` `topMargin: 80`.
        assert_eq!(compute_empty_icon_top(120.0, 280.0, 80.0), 200.0);
        // Short panel (`body_h = 160`): clamps to `body_min_y + (160 - 76) * 0.5 = body_min_y + 42`.
        assert_eq!(compute_empty_icon_top(120.0, 160.0, 80.0), 162.0);
        // Tiny panel (`body_h = 40`): never drops below `body_min_y + 8`.
        assert_eq!(compute_empty_icon_top(120.0, 40.0, 80.0), 128.0);
    }

    #[test]
    fn category_pill_brand_dropdown_and_grid_columns_match_qml_spec() {
        assert_eq!(compute_category_pill_width(36.0), 60.0);
        assert_eq!(compute_category_pill_width(72.0), 96.0);
        assert_eq!(compute_category_pill_width(-4.0), 24.0);

        assert!(!brand_space_shows_dropdown(0));
        assert!(!brand_space_shows_dropdown(1));
        assert!(brand_space_shows_dropdown(2));

        assert_eq!(compute_grid_columns(290.0, 86.0, 12.0), 3);
        assert_eq!(compute_grid_columns(180.0, 86.0, 12.0), 1);
        assert_eq!(compute_grid_columns(184.0, 86.0, 12.0), 2);
        assert_eq!(compute_grid_columns(0.0, 86.0, 12.0), 1);
        assert_eq!(compute_grid_columns(200.0, 0.0, 12.0), 1);
    }

    #[test]
    fn wrap_words_breaks_favorites_empty_caption_into_two_capcut_lines() {
        // Monospace approximation: 5.5px per char (`"Your favorite items will appear"` = 31*5.5 = 170.5 <= 178).
        let lines = wrap_words_to_width("Your favorite items will appear here.", 178.0, |s| {
            s.chars().count() as f32 * 5.5
        });
        assert_eq!(lines, vec!["Your favorite items will appear", "here."]);
    }
}
