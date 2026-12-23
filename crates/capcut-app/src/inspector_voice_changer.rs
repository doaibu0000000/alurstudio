//! CapCut Desktop 10.0 `Audio > Voice changer` inspector (`SoundAudioEffectsSettingSubView.qml`
//! + `AudioEffectSettingSubView.qml`):
//! - Audio clips (`audioStyle == true`): `VESettingPanelSubTabControl` (`Voice filters | Voice
//!   characters | Speech to song`), `Apply to all` checkbox, live search box (`People are searching
//!   Podcast`), divider, sticky `★ | All` pills + right `All [funnel]` (`All` / `Commercial`)
//!   license dropdown, `Favorites` section (`No favorites yet` or starred cards) + hover star
//!   button on every card, exact `62×62` 4-column `16px`-gap card grid backed by the 149-preset
//!   `VOICE_FILTER_CATALOG`, and dynamic `#303030` bottom parameter slider drawer (`Strength`,
//!   `Noise`, `Quantity`, `Frequency`, `Amplitude`, `Pitch`).
//! - Video clips (`audioStyle == false`): `SelectItems` pills + icon-only Commercial funnel button,
//!   sharing the exact same real clip Voice filter domain ops, live playback DSP, and Export chain.

use std::collections::HashSet;

use capcut_core::editor::{
    voice_filter_by_id, EditorPalette, VoiceFilterPreset, VOICE_FILTER_CATALOG,
};
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};
use timeline::EditorWorkspaceState;

use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::editor_icons::EditorIconTextures;

#[derive(Clone, Copy, Debug)]
struct LegacyVoiceCardSpec {
    label: &'static str,
    pro: bool,
}

const SUB_TAB_LABELS: [&str; 3] = ["Voice filters", "Voice characters", "Speech to song"];

/// All 136 CapCut `Audio > Voice changer > Voice characters` cards.
const VOICE_CHARACTER_CARDS: [LegacyVoiceCardSpec; 136] = [
    LegacyVoiceCardSpec { label: "Original", pro: false },
    LegacyVoiceCardSpec { label: "GingerBread", pro: true },
    LegacyVoiceCardSpec { label: "Grandma Rong", pro: true },
    LegacyVoiceCardSpec { label: "Yingzi", pro: true },
    LegacyVoiceCardSpec { label: "Granny", pro: true },
    LegacyVoiceCardSpec { label: "Little Maruko", pro: true },
    LegacyVoiceCardSpec { label: "Crayon Xiaoni", pro: true },
    LegacyVoiceCardSpec { label: "Flirty Female", pro: true },
    LegacyVoiceCardSpec { label: "E·T", pro: true },
    LegacyVoiceCardSpec { label: "Daiyu", pro: true },
    LegacyVoiceCardSpec { label: "Yaya", pro: true },
    LegacyVoiceCardSpec { label: "Trickster", pro: false },
    LegacyVoiceCardSpec { label: "Chipmunk", pro: false },
    LegacyVoiceCardSpec { label: "Radio Announer", pro: true },
    LegacyVoiceCardSpec { label: "Daniel", pro: true },
    LegacyVoiceCardSpec { label: "Zombie", pro: true },
    LegacyVoiceCardSpec { label: "Jessie", pro: true },
    LegacyVoiceCardSpec { label: "Elf", pro: true },
    LegacyVoiceCardSpec { label: "Bestie", pro: true },
    LegacyVoiceCardSpec { label: "Homer", pro: true },
    LegacyVoiceCardSpec { label: "Young Girlboss", pro: true },
    LegacyVoiceCardSpec { label: "Sweet Girl", pro: true },
    LegacyVoiceCardSpec { label: "Elfy", pro: true },
    LegacyVoiceCardSpec { label: "Caring Female", pro: true },
    LegacyVoiceCardSpec { label: "Peaceful Female", pro: true },
    LegacyVoiceCardSpec { label: "Energetic Female", pro: true },
    LegacyVoiceCardSpec { label: "American Male", pro: true },
    LegacyVoiceCardSpec { label: "John", pro: true },
    LegacyVoiceCardSpec { label: "Sportscaster", pro: true },
    LegacyVoiceCardSpec { label: "Postive Guy", pro: true },
    LegacyVoiceCardSpec { label: "Santa", pro: true },
    LegacyVoiceCardSpec { label: "Robot", pro: true },
    LegacyVoiceCardSpec { label: "Commentary Male", pro: true },
    LegacyVoiceCardSpec { label: "Giant", pro: true },
    LegacyVoiceCardSpec { label: "Pierce G", pro: true },
    LegacyVoiceCardSpec { label: "Ms. Gu", pro: true },
    LegacyVoiceCardSpec { label: "Happy Kid", pro: true },
    LegacyVoiceCardSpec { label: "Melodic Woman", pro: true },
    LegacyVoiceCardSpec { label: "Serious Critic", pro: true },
    LegacyVoiceCardSpec { label: "Knight", pro: true },
    LegacyVoiceCardSpec { label: "Suave Gentleman", pro: true },
    LegacyVoiceCardSpec { label: "Magnetic", pro: true },
    LegacyVoiceCardSpec { label: "Mentor", pro: true },
    LegacyVoiceCardSpec { label: "Nail Tech", pro: true },
    LegacyVoiceCardSpec { label: "Soft Allure", pro: false },
    LegacyVoiceCardSpec { label: "Noble Leader", pro: false },
    LegacyVoiceCardSpec { label: "Vibrant Baritone", pro: true },
    LegacyVoiceCardSpec { label: "Caleb", pro: true },
    LegacyVoiceCardSpec { label: "Excited Male", pro: true },
    LegacyVoiceCardSpec { label: "Sensitive male", pro: true },
    LegacyVoiceCardSpec { label: "Dramarama", pro: true },
    LegacyVoiceCardSpec { label: "Graceful Scholar", pro: true },
    LegacyVoiceCardSpec { label: "Sad Doll", pro: true },
    LegacyVoiceCardSpec { label: "Cunning Minister", pro: false },
    LegacyVoiceCardSpec { label: "Cabin Guide", pro: false },
    LegacyVoiceCardSpec { label: "Comedy Gil", pro: true },
    LegacyVoiceCardSpec { label: "Doll", pro: true },
    LegacyVoiceCardSpec { label: "Clown Comic", pro: true },
    LegacyVoiceCardSpec { label: "Spill the Tea", pro: true },
    LegacyVoiceCardSpec { label: "Buddha", pro: true },
    LegacyVoiceCardSpec { label: "Grim Rock", pro: true },
    LegacyVoiceCardSpec { label: "Holiday Twist", pro: true },
    LegacyVoiceCardSpec { label: "Boman H", pro: true },
    LegacyVoiceCardSpec { label: "Lingling", pro: true },
    LegacyVoiceCardSpec { label: "Chill Girl", pro: true },
    LegacyVoiceCardSpec { label: "Mumble", pro: true },
    LegacyVoiceCardSpec { label: "Wukong", pro: true },
    LegacyVoiceCardSpec { label: "Frosty", pro: true },
    LegacyVoiceCardSpec { label: "Rick", pro: true },
    LegacyVoiceCardSpec { label: "Sorrow", pro: true },
    LegacyVoiceCardSpec { label: "Tipsy Lady", pro: true },
    LegacyVoiceCardSpec { label: "Roar", pro: true },
    LegacyVoiceCardSpec { label: "Pam", pro: true },
    LegacyVoiceCardSpec { label: "Gordon Goose", pro: true },
    LegacyVoiceCardSpec { label: "Psychic", pro: true },
    LegacyVoiceCardSpec { label: "Manny Mouse", pro: true },
    LegacyVoiceCardSpec { label: "Dark Lord", pro: true },
    LegacyVoiceCardSpec { label: "Sage Leader", pro: true },
    LegacyVoiceCardSpec { label: "Bouncer", pro: true },
    LegacyVoiceCardSpec { label: "Gloria", pro: true },
    LegacyVoiceCardSpec { label: "Gnome", pro: true },
    LegacyVoiceCardSpec { label: "Mad Penguin", pro: true },
    LegacyVoiceCardSpec { label: "Drag", pro: true },
    LegacyVoiceCardSpec { label: "Timid Nerd", pro: false },
    LegacyVoiceCardSpec { label: "Grumpy Rascal", pro: false },
    LegacyVoiceCardSpec { label: "Leo", pro: true },
    LegacyVoiceCardSpec { label: "Police officer", pro: true },
    LegacyVoiceCardSpec { label: "Thriller Narrator", pro: false },
    LegacyVoiceCardSpec { label: "Witch", pro: false },
    LegacyVoiceCardSpec { label: "David", pro: true },
    LegacyVoiceCardSpec { label: "Golden Monkey", pro: true },
    LegacyVoiceCardSpec { label: "Kamile", pro: true },
    LegacyVoiceCardSpec { label: "Dramatic Storyteller", pro: false },
    LegacyVoiceCardSpec { label: "Queen", pro: false },
    LegacyVoiceCardSpec { label: "Baby Squirrel", pro: false },
    LegacyVoiceCardSpec { label: "Playful", pro: true },
    LegacyVoiceCardSpec { label: "Werewolf", pro: true },
    LegacyVoiceCardSpec { label: "Noble Chief", pro: false },
    LegacyVoiceCardSpec { label: "Sports Anchor", pro: true },
    LegacyVoiceCardSpec { label: "Tech Blogger", pro: true },
    LegacyVoiceCardSpec { label: "Bianca", pro: true },
    LegacyVoiceCardSpec { label: "Flirty Male", pro: true },
    LegacyVoiceCardSpec { label: "Dainty", pro: false },
    LegacyVoiceCardSpec { label: "Sweet Toddler", pro: false },
    LegacyVoiceCardSpec { label: "ASMR", pro: true },
    LegacyVoiceCardSpec { label: "Excited Female", pro: true },
    LegacyVoiceCardSpec { label: "Freckled Lass", pro: false },
    LegacyVoiceCardSpec { label: "Smart Boy", pro: true },
    LegacyVoiceCardSpec { label: "Minion", pro: true },
    LegacyVoiceCardSpec { label: "Naive Girl", pro: true },
    LegacyVoiceCardSpec { label: "Ethereal Voice", pro: false },
    LegacyVoiceCardSpec { label: "Graceful Empress", pro: false },
    LegacyVoiceCardSpec { label: "Cozy Nana", pro: false },
    LegacyVoiceCardSpec { label: "Distorted", pro: true },
    LegacyVoiceCardSpec { label: "Mermaid", pro: true },
    LegacyVoiceCardSpec { label: "Yonrou", pro: true },
    LegacyVoiceCardSpec { label: "Tiny Teena", pro: true },
    LegacyVoiceCardSpec { label: "Space Robot", pro: true },
    LegacyVoiceCardSpec { label: "Old Hollywood", pro: true },
    LegacyVoiceCardSpec { label: "Storyteller", pro: false },
    LegacyVoiceCardSpec { label: "Sarcastic", pro: true },
    LegacyVoiceCardSpec { label: "Cheerful", pro: false },
    LegacyVoiceCardSpec { label: "Calm Male", pro: false },
    LegacyVoiceCardSpec { label: "Warm Female", pro: false },
    LegacyVoiceCardSpec { label: "Deep Narrator", pro: true },
    LegacyVoiceCardSpec { label: "Anime Girl", pro: true },
    LegacyVoiceCardSpec { label: "Anime Boy", pro: true },
    LegacyVoiceCardSpec { label: "Pirate", pro: true },
    LegacyVoiceCardSpec { label: "Wizard", pro: true },
    LegacyVoiceCardSpec { label: "Alien", pro: true },
    LegacyVoiceCardSpec { label: "Monster", pro: true },
    LegacyVoiceCardSpec { label: "Vampire", pro: true },
    LegacyVoiceCardSpec { label: "Ghost", pro: true },
    LegacyVoiceCardSpec { label: "Baby", pro: true },
    LegacyVoiceCardSpec { label: "Elder", pro: false },
    LegacyVoiceCardSpec { label: "Uncle Nonchalant", pro: false },
];

/// All 6 CapCut `Audio > Voice changer > Speech to song` cards (`""` renders `∅` None).
const SPEECH_TO_SONG_CARDS: [LegacyVoiceCardSpec; 6] = [
    LegacyVoiceCardSpec { label: "", pro: false },
    LegacyVoiceCardSpec { label: "R&B", pro: true },
    LegacyVoiceCardSpec { label: "Hip-Hop", pro: true },
    LegacyVoiceCardSpec { label: "Reggae", pro: true },
    LegacyVoiceCardSpec { label: "Jazz", pro: true },
    LegacyVoiceCardSpec { label: "Folk", pro: false },
];

/// Renders CapCut Desktop 10.0 `Audio > Voice changer` (`SoundAudioEffectsSettingSubView.qml` +
/// `AudioEffectSettingSubView.qml`).
///
/// - `is_audio_clip == true` (`audioStyle`): top segmented bar `Voice filters | Voice characters |
///   Speech to song`, `Apply to all`, live search input (`People are searching Podcast`), divider,
///   sticky `★ | All` + `All [funnel]` button, `Favorites` + `All` `62×62` grid, and bottom
///   `#303030` parameter slider drawer (`Strength` / `Noise` / `Quantity` / `Frequency` / `Amplitude`
///   / `Pitch`).
/// - `is_audio_clip == false` (`Video > Audio > Voice changer`): `SelectItems` pills + icon-only
///   Commercial funnel button, wired to the same clip Voice filter state.
#[allow(clippy::too_many_arguments)]
pub fn render_voice_changer_inspector(
    ui: &mut egui::Ui,
    rect: Rect,
    state: &mut EditorWorkspaceState,
    is_audio_clip: bool,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
) {
    let left_x = (rect.min.x + 12.0).round();
    let right_x = (rect.max.x - 12.0).round();
    let content_w = (right_x - left_x).max(120.0);

    let scroll_id = egui::Id::NULL.with("ed_vc_scroll_y");
    let cat_id = egui::Id::NULL.with("ed_vc_cat");
    let sub_fav_id = egui::Id::NULL.with("ed_vc_sub_fav");
    let apply_all_id = egui::Id::NULL.with("ed_vc_apply_all");
    let search_id = egui::Id::NULL.with("ed_vc_search_query");
    let filter_open_id = egui::Id::NULL.with("ed_vc_filter_open");
    let filter_comm_id = egui::Id::NULL.with("ed_vc_filter_comm");
    let fav_set_id = egui::Id::NULL.with("ed_vc_favorite_ids");

    let mut vc_scroll_y = ui.ctx().data(|d| d.get_temp::<f32>(scroll_id)).unwrap_or(0.0);
    let mut active_cat = ui.ctx().data(|d| d.get_temp::<usize>(cat_id)).unwrap_or(0);
    let mut fav_pill_active = ui.ctx().data(|d| d.get_temp::<bool>(sub_fav_id)).unwrap_or(false);
    let mut apply_all = ui.ctx().data(|d| d.get_temp::<bool>(apply_all_id)).unwrap_or(false);
    let mut search_query = ui
        .ctx()
        .data(|d| d.get_temp::<String>(search_id))
        .unwrap_or_default();
    let mut filter_open = ui.ctx().data(|d| d.get_temp::<bool>(filter_open_id)).unwrap_or(false);
    let commercial_only = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(filter_comm_id))
        .unwrap_or(false);
    let mut favorite_ids = ui
        .ctx()
        .data(|d| d.get_temp::<HashSet<String>>(fav_set_id))
        .unwrap_or_default();

    let snap = state.selected_clip_voice_filter_snapshot();
    if !snap.apply_to_all_enabled {
        apply_all = false;
    }

    let active_preset: Option<&'static VoiceFilterPreset> = if active_cat == 0 {
        snap.selected_id
            .as_deref()
            .and_then(voice_filter_by_id)
            .filter(|p| !p.is_original())
    } else {
        None
    };
    let drawer_h = match active_preset.map(|p| p.params.len()).unwrap_or(0) {
        0 => 0.0,
        1 => 54.0,
        _ => 96.0,
    };
    let drawer_rect = Rect::from_min_max(
        Pos2::new(rect.min.x, (rect.max.y - drawer_h).max(rect.min.y)),
        rect.max,
    );
    let body_top = rect.min.y;
    let body_bottom = drawer_rect.min.y;
    let mut cur_y = (body_top + 12.0).round();

    // --- 1. Top sub-tab bar (`VESettingPanelSubTabControl` for Audio clips, `SelectItems` for Video) ---
    if is_audio_clip {
        let seg_rect = Rect::from_min_size(Pos2::new(left_x, cur_y), Vec2::new(content_w, 24.0));
        let seg_bg = Color32::from_rgb(0x1C, 0x1C, 0x1C);
        ui.painter().rect_filled(seg_rect, CornerRadius::same(5), seg_bg);
        let widths = [0.33_f32, 0.34_f32, 0.33_f32];
        let mut sx = seg_rect.min.x;
        for (i, &lbl) in SUB_TAB_LABELS.iter().enumerate() {
            let cw = if i == 2 {
                seg_rect.max.x - sx
            } else {
                (seg_rect.width() * widths[i]).round()
            };
            let cell = Rect::from_min_size(Pos2::new(sx, seg_rect.min.y), Vec2::new(cw, 24.0));
            sx += cw;
            let resp = ui.interact(cell, egui::Id::NULL.with(("ed_vc_subtab", i)), Sense::click());
            let active = active_cat == i;
            let cbg = if active {
                let fill = Color32::from_rgb(0x3B, 0x3B, 0x3B);
                ui.painter().rect_filled(cell.shrink(1.0), CornerRadius::same(4), fill);
                fill
            } else {
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                seg_bg
            };
            let fg = if active || resp.hovered() {
                rgb(EditorPalette::TEXT_PRIMARY)
            } else {
                Color32::from_rgb(0xD4, 0xD4, 0xDA)
            };
            cleartype_text.paint_center_w(
                ui,
                cell.center().round(),
                lbl,
                10.5,
                if active { CtWeight::Medium } else { CtWeight::Regular },
                fg,
                cbg,
            );
            if resp.clicked() && active_cat != i {
                active_cat = i;
                vc_scroll_y = 0.0;
                search_query.clear();
                ui.ctx().data_mut(|d| {
                    d.insert_temp(cat_id, active_cat);
                    d.insert_temp(scroll_id, 0.0_f32);
                    d.insert_temp(search_id, search_query.clone());
                });
            }
        }
        cur_y += 24.0 + 12.0;

        // --- 2. `[ ] Apply to all` (`VECheckBox`, `SoundAudioEffectsSettingSubView.qml:170`) ---
        let chk_cy = (cur_y + 7.0).round();
        let chk_rect = Rect::from_min_size(Pos2::new(left_x, (chk_cy - 6.0).round()), Vec2::splat(12.0));
        let apply_enabled = snap.apply_to_all_enabled;
        if apply_enabled {
            let hit = Rect::from_min_max(
                Pos2::new(left_x - 2.0, chk_cy - 9.0),
                Pos2::new(left_x + 92.0, chk_cy + 9.0),
            );
            let r = ui.interact(hit, egui::Id::NULL.with("ed_vc_apply_all_hit"), Sense::click());
            if r.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if r.clicked() {
                apply_all = !apply_all;
                ui.ctx().data_mut(|d| d.insert_temp(apply_all_id, apply_all));
                if apply_all {
                    let _ = state.apply_selected_voice_filter_to_all_clips();
                }
            }
        }
        if apply_all && apply_enabled {
            ui.painter().rect_filled(chk_rect, CornerRadius::same(3), rgb(EditorPalette::BRAND_CYAN));
            let c = chk_rect.center();
            ui.painter().line_segment(
                [Pos2::new(c.x - 2.6, c.y + 0.2), Pos2::new(c.x - 0.6, c.y + 2.2)],
                Stroke::new(1.4, Color32::WHITE),
            );
            ui.painter().line_segment(
                [Pos2::new(c.x - 0.6, c.y + 2.2), Pos2::new(c.x + 3.0, c.y - 1.6)],
                Stroke::new(1.4, Color32::WHITE),
            );
        } else {
            let fill = if apply_enabled {
                Color32::from_rgb(0x4E, 0x4E, 0x54)
            } else {
                Color32::from_rgb(0x48, 0x48, 0x4E)
            };
            ui.painter().rect_filled(chk_rect, CornerRadius::same(3), fill);
        }
        let apply_fg = if apply_enabled {
            rgb(EditorPalette::TEXT_PRIMARY)
        } else {
            Color32::from_rgb(0xC6, 0xC6, 0xCC)
        };
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new((chk_rect.max.x + 6.0).round(), chk_cy),
            "Apply to all",
            11.0,
            CtWeight::Regular,
            apply_fg,
            panel_bg,
        );
        cur_y += 14.0 + 12.0;
    }

    // --- 3. Search box (`MaterialCompositeSearchEdit`, hidden on `Speech to song`) ---
    if active_cat != 2 {
        let s_rect = Rect::from_min_size(Pos2::new(left_x, cur_y), Vec2::new(content_w, 24.0));
        let s_bg = Color32::from_rgb(0x1C, 0x1C, 0x1C);
        let search_te_id = egui::Id::NULL.with("ed_vc_search_te");
        let focused = ui.ctx().memory(|m| m.has_focus(search_te_id));
        let border_col = if focused {
            rgb(EditorPalette::BRAND_CYAN)
        } else {
            Color32::from_rgb(0x32, 0x32, 0x32)
        };
        ui.painter().rect(
            s_rect,
            CornerRadius::same(4),
            s_bg,
            Stroke::new(1.0, border_col),
            StrokeKind::Inside,
        );
        ui.painter().image(
            editor_icons.media_bar_search.id(),
            Rect::from_min_size(
                Pos2::new((s_rect.min.x + 7.0).round(), (s_rect.center().y - 6.5).round()),
                Vec2::splat(13.0),
            ),
            uv,
            Color32::from_rgb(0x6E, 0x6E, 0x74),
        );
        let clear_w = if search_query.is_empty() { 0.0 } else { 20.0 };
        let edit_rect = Rect::from_min_max(
            Pos2::new(s_rect.min.x + 24.0, s_rect.min.y + 3.0),
            Pos2::new((s_rect.max.x - 6.0 - clear_w).max(s_rect.min.x + 40.0), s_rect.max.y - 3.0),
        );
        let prev_q = search_query.clone();
        let te_resp = ui.put(
            edit_rect,
            egui::TextEdit::singleline(&mut search_query)
                .id(search_te_id)
                .frame(egui::Frame::NONE)
                .font(egui::FontId::proportional(11.0))
                .text_color(rgb(EditorPalette::TEXT_PRIMARY)),
        );
        if search_query.is_empty() && !te_resp.has_focus() {
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new((s_rect.min.x + 25.0).round(), s_rect.center().y.round()),
                "People are searching Podcast",
                10.5,
                CtWeight::Regular,
                Color32::from_rgb(0x76, 0x76, 0x7C),
                s_bg,
            );
        }
        if !search_query.is_empty() {
            let clr_r = Rect::from_min_size(
                Pos2::new(s_rect.max.x - 20.0, s_rect.min.y + 2.0),
                Vec2::new(18.0, 20.0),
            );
            let cr = ui.interact(clr_r, egui::Id::NULL.with("ed_vc_search_clr"), Sense::click());
            if cr.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let cc = clr_r.center();
            let ccol = if cr.hovered() {
                Color32::WHITE
            } else {
                Color32::from_rgb(0x88, 0x88, 0x8E)
            };
            ui.painter().line_segment(
                [Pos2::new(cc.x - 3.2, cc.y - 3.2), Pos2::new(cc.x + 3.2, cc.y + 3.2)],
                Stroke::new(1.2, ccol),
            );
            ui.painter().line_segment(
                [Pos2::new(cc.x + 3.2, cc.y - 3.2), Pos2::new(cc.x - 3.2, cc.y + 3.2)],
                Stroke::new(1.2, ccol),
            );
            if cr.clicked() {
                search_query.clear();
            }
        }
        if search_query != prev_q {
            vc_scroll_y = 0.0;
            ui.ctx().data_mut(|d| {
                d.insert_temp(search_id, search_query.clone());
                d.insert_temp(scroll_id, 0.0_f32);
            });
        }
        cur_y += 24.0 + 12.0;
    }

    // --- 4. `1px` horizontal divider (`#373737`, `SoundAudioEffectsSettingSubView.qml:247`) ---
    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(left_x, cur_y), Vec2::new(content_w, 1.0)),
        CornerRadius::ZERO,
        Color32::from_rgb(0x37, 0x37, 0x37),
    );
    cur_y += 13.0;

    // --- 5. Fixed Filter Row: Left (`★ | All` on Audio, or `SelectItems` on Video) + Right (`All [funnel]`) ---
    let searching = !search_query.trim().is_empty();
    let has_fav_bar = active_cat != 2 && !searching;

    // Commercial filter button (`CommercialFilterButton`: `All [funnel]` on Audio clips, icon-only on Video).
    let comm_lbl = if commercial_only { "Commercial" } else { "All" };
    let comm_w = if is_audio_clip {
        let lw = cleartype_text.measure_width(
            ui,
            comm_lbl,
            10.5,
            CtWeight::Regular,
            rgb(EditorPalette::TEXT_PRIMARY),
            Color32::from_rgb(0x3B, 0x3B, 0x3B),
        );
        (lw + 32.0).round().max(48.0)
    } else {
        24.0
    };
    let comm_btn = Rect::from_min_size(
        Pos2::new((right_x - comm_w).round(), cur_y),
        Vec2::new(comm_w, 24.0),
    );
    let filter_btn_rect = comm_btn;
    let f_resp = ui.interact(comm_btn, egui::Id::NULL.with("ed_vc_comm_btn"), Sense::click());
    if f_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if f_resp.clicked() {
        filter_open = !filter_open;
        ui.ctx().data_mut(|d| d.insert_temp(filter_open_id, filter_open));
    }
    let f_bg = if f_resp.hovered() || filter_open {
        Color32::from_rgb(0x46, 0x46, 0x4B)
    } else {
        Color32::from_rgb(0x3B, 0x3B, 0x3B)
    };
    ui.painter().rect_filled(comm_btn, CornerRadius::same(4), f_bg);
    let funnel_tint = if commercial_only {
        rgb(EditorPalette::BRAND_CYAN)
    } else {
        Color32::from_rgb(0xE8, 0xE8, 0xEC)
    };
    if is_audio_clip {
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new((comm_btn.min.x + 8.0).round(), comm_btn.center().y.round()),
            comm_lbl,
            10.5,
            CtWeight::Regular,
            if commercial_only {
                rgb(EditorPalette::BRAND_CYAN)
            } else {
                rgb(EditorPalette::TEXT_PRIMARY)
            },
            f_bg,
        );
        ui.painter().image(
            editor_icons.filter_funnel_bars.id(),
            Rect::from_center_size(
                Pos2::new((comm_btn.max.x - 13.0).round(), comm_btn.center().y.round()),
                Vec2::splat(13.0),
            ),
            uv,
            funnel_tint,
        );
    } else {
        ui.painter().image(
            editor_icons.filter_funnel_bars.id(),
            Rect::from_center_size(comm_btn.center().round(), Vec2::splat(14.0)),
            uv,
            funnel_tint,
        );
    }

    if is_audio_clip {
        if has_fav_bar {
            paint_star_and_all_pills(
                ui,
                left_x,
                cur_y,
                &mut fav_pill_active,
                &mut vc_scroll_y,
                sub_fav_id,
                scroll_id,
                cleartype_text,
            );
        }
        cur_y += 24.0 + 10.0;
    } else {
        // Video clip `SelectItems` pills (`Voice filters`, `Voice characters`, `Speech to song`).
        let mut px = left_x;
        let max_px = (comm_btn.min.x - 8.0).max(left_x + 80.0);
        for (i, &lbl) in SUB_TAB_LABELS.iter().enumerate() {
            let tw = cleartype_text.measure_width(
                ui,
                lbl,
                10.5,
                CtWeight::Medium,
                Color32::WHITE,
                Color32::from_rgb(0x33, 0x33, 0x36),
            );
            let pw = (tw + 20.0).round();
            if px + pw > max_px && px > left_x {
                px = left_x;
                cur_y += 30.0;
            }
            let pr = Rect::from_min_size(Pos2::new(px, cur_y), Vec2::new(pw, 24.0));
            let r = ui.interact(pr, egui::Id::NULL.with(("ed_vc_vpill", i)), Sense::click());
            if r.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if r.clicked() && active_cat != i {
                active_cat = i;
                vc_scroll_y = 0.0;
                ui.ctx().data_mut(|d| {
                    d.insert_temp(cat_id, active_cat);
                    d.insert_temp(scroll_id, 0.0_f32);
                });
            }
            let active = active_cat == i;
            let bg = if active {
                Color32::from_rgb(0x46, 0x46, 0x4B)
            } else {
                Color32::from_rgb(0x33, 0x33, 0x36)
            };
            ui.painter().rect_filled(pr, CornerRadius::same(12), bg);
            cleartype_text.paint_center_w(
                ui,
                pr.center().round(),
                lbl,
                10.5,
                CtWeight::Medium,
                if active {
                    Color32::from_rgb(0xF0, 0xF0, 0xF4)
                } else {
                    Color32::from_rgb(0xB8, 0xB8, 0xBE)
                },
                bg,
            );
            px += pw + 6.0;
        }
        cur_y += 32.0;
    }

    // --- 6. Scrollable Card Viewport (`VECollectionView`, `62×62`, `16px` gap) ---
    let grid_viewport = Rect::from_min_max(
        Pos2::new(rect.min.x, cur_y),
        Pos2::new(rect.max.x, body_bottom.max(cur_y)),
    );

    // Exact CapCut 10.0 `AudioEffectSettingSubView.qml:29-32` card metrics: `62×62`, `16px` gap
    // (scales gracefully only if the panel is resized narrower than 320px).
    let cols = 4_usize;
    let avail_grid_w = (content_w - 6.0).max(160.0);
    let (card_w, card_h, col_gap, row_gap) = if avail_grid_w >= 4.0 * 62.0 + 3.0 * 16.0 {
        (62.0_f32, 62.0_f32, 16.0_f32, 16.0_f32)
    } else {
        let g = 8.0_f32;
        let cw = ((avail_grid_w - 3.0 * g) / 4.0).floor().clamp(44.0, 62.0);
        (cw, cw, g, 12.0_f32)
    };

    let q_low = search_query.trim().to_ascii_lowercase();

    // Build filtered Voice filters slice (tab 0).
    let filtered_vf: Vec<&'static VoiceFilterPreset> = if active_cat == 0 {
        VOICE_FILTER_CATALOG
            .iter()
            .filter(|p| {
                if commercial_only && !p.commercial {
                    return false;
                }
                if !q_low.is_empty() {
                    if p.is_original() {
                        return false;
                    }
                    return p.title.to_ascii_lowercase().contains(&q_low);
                }
                true
            })
            .collect()
    } else {
        Vec::new()
    };

    let fav_vf: Vec<&'static VoiceFilterPreset> = if active_cat == 0 && has_fav_bar {
        filtered_vf
            .iter()
            .copied()
            .filter(|p| !p.is_original() && favorite_ids.contains(p.id))
            .collect()
    } else {
        Vec::new()
    };

    let filtered_legacy: Vec<(usize, LegacyVoiceCardSpec)> = match active_cat {
        1 => VOICE_CHARACTER_CARDS
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, c)| q_low.is_empty() || c.label.to_ascii_lowercase().contains(&q_low))
            .collect(),
        2 => SPEECH_TO_SONG_CARDS.iter().copied().enumerate().collect(),
        _ => Vec::new(),
    };

    // Compute total scrollable height.
    let fav_section_h = if has_fav_bar {
        if fav_vf.is_empty() {
            88.0 // `Favorites` title + centered `No favorites yet` (exact Screenshot 1 height)
        } else {
            let f_rows = fav_vf.len().div_ceil(cols);
            22.0 + (f_rows as f32) * card_h + ((f_rows.saturating_sub(1)) as f32) * row_gap + 18.0
        }
    } else {
        0.0
    };
    let all_hdr_h = if has_fav_bar { 22.0 } else { 4.0 };
    let main_count = if active_cat == 0 {
        filtered_vf.len()
    } else {
        filtered_legacy.len()
    };
    let main_rows = main_count.div_ceil(cols);
    let main_grid_h = if main_count == 0 {
        72.0
    } else {
        (main_rows as f32) * card_h + ((main_rows.saturating_sub(1)) as f32) * row_gap + 20.0
    };
    let total_h = fav_section_h + all_hdr_h + main_grid_h;
    let max_scroll = (total_h - grid_viewport.height()).max(0.0);

    if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| grid_viewport.contains(p))) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.1 {
            vc_scroll_y = (vc_scroll_y - dy).clamp(0.0, max_scroll);
        }
    }
    vc_scroll_y = vc_scroll_y.clamp(0.0, max_scroll);
    ui.ctx().data_mut(|d| d.insert_temp(scroll_id, vc_scroll_y));

    let mut fav_changed = false;
    let legacy_sel_id = egui::Id::NULL.with(("ed_vc_legacy_sel", active_cat));
    let mut legacy_sel = ui.ctx().data(|d| d.get_temp::<usize>(legacy_sel_id)).unwrap_or(0);

    ui.scope_builder(egui::UiBuilder::new().max_rect(grid_viewport), |ui| {
        ui.set_clip_rect(grid_viewport);
        let mut y = (grid_viewport.min.y + 4.0 - vc_scroll_y).round();

        // Favorites section (visible when not searching & not Speech to song).
        if has_fav_bar {
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(left_x, (y + 8.0).round()),
                "Favorites",
                11.0,
                CtWeight::Regular,
                rgb(EditorPalette::TEXT_PRIMARY),
                panel_bg,
            );
            y += 22.0;
            if fav_vf.is_empty() {
                cleartype_text.paint_center_w(
                    ui,
                    Pos2::new(grid_viewport.center().x.round(), (y + 26.0).round()),
                    "No favorites yet",
                    11.0,
                    CtWeight::Regular,
                    Color32::from_rgb(0x88, 0x88, 0x8E),
                    panel_bg,
                );
                y += 66.0;
            } else {
                for (i, preset) in fav_vf.iter().enumerate() {
                    let row = i / cols;
                    let col = i % cols;
                    let cx = (left_x + (col as f32) * (card_w + col_gap)).round();
                    let cy = (y + (row as f32) * (card_h + row_gap)).round();
                    if cy + card_h < grid_viewport.min.y - 8.0 || cy > grid_viewport.max.y + 8.0 {
                        continue;
                    }
                    let card = Rect::from_min_size(Pos2::new(cx, cy), Vec2::new(card_w, card_h));
                    let is_sel = snap.selected_id.as_deref() == Some(preset.id);
                    paint_voice_filter_card(
                        ui,
                        card,
                        grid_viewport,
                        ("ed_vc_fav_card", i),
                        preset,
                        is_sel,
                        true,
                        state,
                        apply_all,
                        &mut favorite_ids,
                        &mut fav_changed,
                        editor_icons,
                        cleartype_text,
                        uv,
                    );
                }
                let f_rows = fav_vf.len().div_ceil(cols);
                y += (f_rows as f32) * card_h + ((f_rows.saturating_sub(1)) as f32) * row_gap + 18.0;
            }

            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(left_x, (y + 8.0).round()),
                "All",
                11.0,
                CtWeight::Regular,
                rgb(EditorPalette::TEXT_PRIMARY),
                panel_bg,
            );
            y += 22.0;
        }

        // Main 4-column grid.
        if active_cat == 0 {
            if filtered_vf.is_empty() {
                cleartype_text.paint_center_w(
                    ui,
                    Pos2::new(grid_viewport.center().x.round(), (y + 32.0).round()),
                    "No results found",
                    11.0,
                    CtWeight::Regular,
                    Color32::from_rgb(0x88, 0x88, 0x8E),
                    panel_bg,
                );
            } else {
                for (i, preset) in filtered_vf.iter().enumerate() {
                    let row = i / cols;
                    let col = i % cols;
                    let cx = (left_x + (col as f32) * (card_w + col_gap)).round();
                    let cy = (y + (row as f32) * (card_h + row_gap)).round();
                    if cy + card_h < grid_viewport.min.y - 8.0 || cy > grid_viewport.max.y + 8.0 {
                        continue;
                    }
                    let card = Rect::from_min_size(Pos2::new(cx, cy), Vec2::new(card_w, card_h));
                    let is_sel = if preset.is_original() {
                        snap.selected_id.is_none() && !snap.id_mixed
                    } else {
                        snap.selected_id.as_deref() == Some(preset.id)
                    };
                    let is_fav = favorite_ids.contains(preset.id);
                    paint_voice_filter_card(
                        ui,
                        card,
                        grid_viewport,
                        ("ed_vc_all_card", i),
                        preset,
                        is_sel,
                        is_fav,
                        state,
                        apply_all,
                        &mut favorite_ids,
                        &mut fav_changed,
                        editor_icons,
                        cleartype_text,
                        uv,
                    );
                }
            }
        } else {
            for (i, (orig_idx, item)) in filtered_legacy.iter().enumerate() {
                let row = i / cols;
                let col = i % cols;
                let cx = (left_x + (col as f32) * (card_w + col_gap)).round();
                let cy = (y + (row as f32) * (card_h + row_gap)).round();
                if cy + card_h < grid_viewport.min.y - 8.0 || cy > grid_viewport.max.y + 8.0 {
                    continue;
                }
                let card = Rect::from_min_size(Pos2::new(cx, cy), Vec2::new(card_w, card_h));
                let hit = card.intersect(grid_viewport);
                let hovered = if hit.is_positive() {
                    let r = ui.interact(hit, egui::Id::NULL.with(("ed_vc_lcard", active_cat, i)), Sense::click());
                    if r.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if r.clicked() {
                        legacy_sel = *orig_idx;
                        ui.ctx().data_mut(|d| d.insert_temp(legacy_sel_id, legacy_sel));
                    }
                    r.hovered()
                } else {
                    false
                };
                let is_sel = legacy_sel == *orig_idx;
                let bg = if hovered && !is_sel {
                    Color32::from_rgb(0x46, 0x46, 0x4A)
                } else {
                    Color32::from_rgb(0x3B, 0x3B, 0x3B)
                };
                ui.painter().rect_filled(card, CornerRadius::same(7), bg);
                if is_sel {
                    ui.painter().rect_stroke(
                        card,
                        CornerRadius::same(7),
                        Stroke::new(1.6, rgb(EditorPalette::BRAND_CYAN)),
                        StrokeKind::Inside,
                    );
                }
                if item.pro {
                    ui.painter().image(
                        editor_icons.proj_vip_diamond.id(),
                        Rect::from_min_size(Pos2::new(card.min.x + 5.0, card.min.y + 4.0), Vec2::splat(13.0)),
                        uv,
                        Color32::WHITE,
                    );
                }
                if item.label.is_empty() {
                    let cc = card.center();
                    let rad = 10.5;
                    let stroke = Stroke::new(1.5, Color32::from_rgb(0xA4, 0xA4, 0xAE));
                    ui.painter().circle_stroke(cc, rad, stroke);
                    let d = rad * std::f32::consts::FRAC_1_SQRT_2;
                    ui.painter().line_segment(
                        [Pos2::new(cc.x - d, cc.y - d), Pos2::new(cc.x + d, cc.y + d)],
                        stroke,
                    );
                } else {
                    paint_card_title_two_lines(ui, cleartype_text, card, item.label, bg);
                }
            }
        }

        // Right-edge overlay scrollbar (exact CapCut slim rounded thumb).
        if max_scroll > 0.5 && grid_viewport.height() > 24.0 {
            let track_h = (grid_viewport.height() - 12.0).max(20.0);
            let ratio = (grid_viewport.height() / total_h).clamp(0.08, 0.9);
            let thumb_h = (track_h * ratio).max(28.0);
            let t = (vc_scroll_y / max_scroll).clamp(0.0, 1.0);
            let ty = grid_viewport.min.y + 6.0 + t * (track_h - thumb_h);
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(grid_viewport.max.x - 5.5, ty), Vec2::new(4.0, thumb_h)),
                CornerRadius::same(2),
                Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 110),
            );
        }
    });

    if fav_changed {
        ui.ctx().data_mut(|d| d.insert_temp(fav_set_id, favorite_ids));
    }

    // --- 7. Bottom `#303030` Parameter Slider Drawer (`AudioEffectSettingSubView.qml:189`) ---
    if let Some(preset) = active_preset {
        if !preset.params.is_empty() && drawer_rect.height() >= 40.0 {
            render_voice_filter_param_drawer(
                ui,
                drawer_rect,
                preset,
                state,
                apply_all,
                cleartype_text,
            );
        }
    }

    // --- 8. Floating `All / Commercial` dropdown popup (`media_1797991394612_9cbb096a.png`) ---
    if filter_open && filter_btn_rect.is_positive() {
        let popup_w = 132.0;
        let popup_h = 84.0;
        let popup_pos = Pos2::new(
            (filter_btn_rect.max.x - popup_w).round(),
            (filter_btn_rect.max.y + 4.0).round(),
        );
        let popup_rect = Rect::from_min_size(popup_pos, Vec2::new(popup_w, popup_h));
        let _ = egui::Area::new(egui::Id::NULL.with("ed_vc_comm_popup"))
            .order(egui::Order::Debug)
            .fixed_pos(popup_pos)
            .constrain(false)
            .fade_in(false)
            .interactable(true)
            .show(ui.ctx(), |ui| {
                let (prect, _) = ui.allocate_exact_size(Vec2::new(popup_w, popup_h), Sense::hover());
                let p_bg = Color32::from_rgb(0x30, 0x30, 0x30);
                let shadow = egui::Shadow {
                    offset: [0, 4],
                    blur: 14,
                    spread: 0,
                    color: Color32::from_rgba_unmultiplied(0, 0, 0, 125),
                };
                ui.painter().add(shadow.as_shape(prect, CornerRadius::same(8)));
                ui.painter().rect_filled(prect, CornerRadius::same(8), p_bg);
                ui.painter().rect_stroke(
                    prect,
                    CornerRadius::same(8),
                    Stroke::new(1.0, Color32::from_rgb(0x42, 0x42, 0x46)),
                    StrokeKind::Inside,
                );
                for (oi, &olbl) in ["All", "Commercial"].iter().enumerate() {
                    let row = Rect::from_min_size(
                        Pos2::new(prect.min.x + 4.0, prect.min.y + 8.0 + (oi as f32) * 34.0),
                        Vec2::new(popup_w - 8.0, 34.0),
                    );
                    let r = ui.interact(row, egui::Id::NULL.with(("ed_vc_comm_opt", oi)), Sense::click());
                    let r_bg = if r.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        let fill = Color32::from_rgb(0x3E, 0x3E, 0x42);
                        ui.painter().rect_filled(row, CornerRadius::same(5), fill);
                        fill
                    } else {
                        p_bg
                    };
                    let is_cur = (oi == 1) == commercial_only;
                    if is_cur {
                        let ck = Pos2::new(row.min.x + 16.0, row.center().y);
                        let c = rgb(EditorPalette::BRAND_CYAN);
                        ui.painter().line_segment(
                            [Pos2::new(ck.x - 3.6, ck.y + 0.2), Pos2::new(ck.x - 0.8, ck.y + 3.0)],
                            Stroke::new(1.6, c),
                        );
                        ui.painter().line_segment(
                            [Pos2::new(ck.x - 0.8, ck.y + 3.0), Pos2::new(ck.x + 4.0, ck.y - 2.8)],
                            Stroke::new(1.6, c),
                        );
                    }
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new((row.min.x + 34.0).round(), row.center().y.round()),
                        olbl,
                        11.5,
                        CtWeight::Regular,
                        rgb(EditorPalette::TEXT_PRIMARY),
                        r_bg,
                    );
                    if r.clicked() {
                        let next_comm = oi == 1;
                        ui.ctx().data_mut(|d| {
                            d.insert_temp(filter_comm_id, next_comm);
                            d.insert_temp(filter_open_id, false);
                            d.insert_temp(scroll_id, 0.0_f32);
                        });
                    }
                }
            });
        let close_popup = ui.input(|i| {
            i.key_pressed(egui::Key::Escape)
                || (i.pointer.primary_clicked()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|p| !popup_rect.contains(p) && !filter_btn_rect.contains(p)))
        });
        if close_popup {
            ui.ctx().data_mut(|d| d.insert_temp(filter_open_id, false));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_star_and_all_pills(
    ui: &mut egui::Ui,
    left_x: f32,
    y: f32,
    fav_pill_active: &mut bool,
    vc_scroll_y: &mut f32,
    sub_fav_id: egui::Id,
    scroll_id: egui::Id,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let star_r = Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(34.0, 24.0));
    let s_resp = ui.interact(star_r, egui::Id::NULL.with("ed_vc_star_pill"), Sense::click());
    if s_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if s_resp.clicked() {
        *fav_pill_active = true;
        *vc_scroll_y = 0.0;
        ui.ctx().data_mut(|d| {
            d.insert_temp(sub_fav_id, true);
            d.insert_temp(scroll_id, 0.0_f32);
        });
    }
    let st_bg = if *fav_pill_active {
        Color32::from_rgb(0x3B, 0x3B, 0x3B)
    } else {
        Color32::from_rgb(0x2F, 0x2F, 0x2F)
    };
    ui.painter().rect_filled(star_r, CornerRadius::same(12), st_bg);
    paint_filled_star(
        ui.painter(),
        star_r.center(),
        5.0,
        if *fav_pill_active {
            Color32::from_rgb(0xF0, 0xF0, 0xF4)
        } else {
            Color32::from_rgb(0xD8, 0xD8, 0xDE)
        },
    );

    let all_r = Rect::from_min_size(Pos2::new(star_r.max.x + 8.0, y), Vec2::new(36.0, 24.0));
    let a_resp = ui.interact(all_r, egui::Id::NULL.with("ed_vc_all_pill"), Sense::click());
    if a_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if a_resp.clicked() {
        *fav_pill_active = false;
        *vc_scroll_y = 88.0;
        ui.ctx().data_mut(|d| {
            d.insert_temp(sub_fav_id, false);
            d.insert_temp(scroll_id, 88.0_f32);
        });
    }
    let all_bg = if !*fav_pill_active {
        Color32::from_rgb(0x3B, 0x3B, 0x3B)
    } else {
        Color32::from_rgb(0x2F, 0x2F, 0x2F)
    };
    ui.painter().rect_filled(all_r, CornerRadius::same(12), all_bg);
    cleartype_text.paint_center_w(
        ui,
        all_r.center().round(),
        "All",
        10.5,
        CtWeight::Medium,
        Color32::from_rgb(0xEC, 0xEC, 0xF0),
        all_bg,
    );
}

#[allow(clippy::too_many_arguments)]
fn paint_voice_filter_card(
    ui: &mut egui::Ui,
    card: Rect,
    viewport: Rect,
    id_salt: (&str, usize),
    preset: &'static VoiceFilterPreset,
    is_sel: bool,
    is_fav: bool,
    state: &mut EditorWorkspaceState,
    apply_all: bool,
    favorite_ids: &mut HashSet<String>,
    fav_changed: &mut bool,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
) {
    let hit = card.intersect(viewport);
    let pointer_in_card = ui.input(|i| i.pointer.hover_pos().is_some_and(|p| hit.contains(p)));
    let star_btn_rect = Rect::from_center_size(
        Pos2::new(card.max.x - 11.0, card.max.y - 11.0),
        Vec2::splat(16.0),
    );
    let show_star = !preset.is_original() && (pointer_in_card || is_fav);
    let mut star_clicked = false;
    if show_star {
        let sh = star_btn_rect.intersect(viewport);
        if sh.is_positive() {
            let sr = ui.interact(sh, egui::Id::NULL.with((id_salt.0, "star", id_salt.1)), Sense::click());
            if sr.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if sr.clicked() {
                star_clicked = true;
                if is_fav {
                    favorite_ids.remove(preset.id);
                } else {
                    favorite_ids.insert(preset.id.to_owned());
                }
                *fav_changed = true;
            }
        }
    }

    let hovered = if hit.is_positive() {
        let r = ui.interact(hit, egui::Id::NULL.with(id_salt), Sense::click());
        if r.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if r.clicked() && !star_clicked {
            let target = if preset.is_original() {
                None
            } else {
                Some(preset.id)
            };
            let _ = state.set_selected_clip_voice_filter(target, apply_all);
        }
        r.hovered() || pointer_in_card
    } else {
        false
    };

    let bg = if hovered && !is_sel {
        Color32::from_rgb(0x46, 0x46, 0x4A)
    } else {
        Color32::from_rgb(0x3B, 0x3B, 0x3B)
    };
    ui.painter().rect_filled(card, CornerRadius::same(7), bg);
    if is_sel {
        ui.painter().rect_stroke(
            card,
            CornerRadius::same(7),
            Stroke::new(1.6, rgb(EditorPalette::BRAND_CYAN)),
            StrokeKind::Inside,
        );
    }

    if preset.pro {
        ui.painter().image(
            editor_icons.proj_vip_diamond.id(),
            Rect::from_min_size(Pos2::new(card.min.x + 5.0, card.min.y + 4.0), Vec2::splat(13.0)),
            uv,
            Color32::WHITE,
        );
    }

    paint_card_title_two_lines(ui, cleartype_text, card, preset.title, bg);

    // Exact CapCut 10.0 hover/favorite star pill in bottom-right corner (`media_1797991338380_50372c47.png`).
    if show_star {
        let sc = star_btn_rect.center();
        ui.painter()
            .circle_filled(sc, 8.0, Color32::from_rgba_unmultiplied(0x1C, 0x1C, 0x1E, 215));
        if is_fav {
            paint_filled_star(ui.painter(), sc, 4.6, rgb(EditorPalette::BRAND_CYAN));
        } else {
            paint_outline_star(ui.painter(), sc, 4.6, Color32::from_rgb(0xE8, 0xE8, 0xEC));
        }
    }
}

fn render_voice_filter_param_drawer(
    ui: &mut egui::Ui,
    drawer_rect: Rect,
    preset: &'static VoiceFilterPreset,
    state: &mut EditorWorkspaceState,
    apply_all: bool,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let drawer_bg = Color32::from_rgb(0x30, 0x30, 0x30);
    ui.painter().rect_filled(
        drawer_rect,
        crate::editor::panel_footer_corner_radius(true, true),
        drawer_bg,
    );

    let left_x = (drawer_rect.min.x + 12.0).round();
    let right_x = (drawer_rect.max.x - 12.0).round();
    let box_w = 72.0;
    let box_h = 22.0;
    let drag_undo_id = egui::Id::NULL.with("ed_vc_param_drag_undo");

    for (slot, spec) in preset.params.iter().take(2).enumerate() {
        let snap = state.selected_clip_voice_filter_snapshot();
        let val = if slot == 0 { snap.param0 } else { snap.param1 }.clamp(0.0, 100.0);
        let is_mix = if slot == 0 {
            snap.param0_mixed
        } else {
            snap.param1_mixed
        };
        let row_top = (drawer_rect.min.y + 6.0 + (slot as f32) * 42.0).round();
        let lbl_rect = Rect::from_min_size(Pos2::new(left_x, row_top), Vec2::new(96.0, 16.0));
        let lr = ui.interact(lbl_rect, egui::Id::NULL.with(("ed_vc_plbl", slot)), Sense::click());
        if lr.double_clicked() {
            let _ = state.reset_selected_clip_voice_filter_param(slot, apply_all);
        }
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(left_x, (row_top + 7.5).round()),
            spec.label,
            11.0,
            CtWeight::Regular,
            rgb(EditorPalette::TEXT_PRIMARY),
            drawer_bg,
        );

        let slider_y = (row_top + 18.0).round();
        let cy = (slider_y + 11.0).round();
        let sbox = Rect::from_min_size(Pos2::new(right_x - box_w, slider_y), Vec2::new(box_w, box_h));
        let track_min = left_x + 1.0;
        let track_max = (sbox.min.x - 14.0).max(track_min + 60.0);
        let hit = Rect::from_min_max(
            Pos2::new(track_min - 4.0, cy - 10.0),
            Pos2::new(track_max + 4.0, cy + 10.0),
        );
        let r = ui.interact(hit, egui::Id::NULL.with(("ed_vc_pslider", slot)), Sense::click_and_drag());
        if r.hovered() || r.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if r.drag_started() {
            ui.ctx().data_mut(|d| d.insert_temp(drag_undo_id, false));
        }
        if let Some(p) = r.interact_pointer_pos().filter(|_| r.clicked() || r.dragged()) {
            let t = ((p.x - track_min) / (track_max - track_min)).clamp(0.0, 1.0);
            let next_v = (t * 100.0).round();
            let already = ui.ctx().data(|d| d.get_temp::<bool>(drag_undo_id)).unwrap_or(false);
            let rec = r.clicked() || !already;
            if state.set_selected_clip_voice_filter_param(slot, next_v, apply_all, rec) && rec {
                ui.ctx().data_mut(|d| d.insert_temp(drag_undo_id, true));
            }
        }
        if r.drag_stopped() {
            ui.ctx().data_mut(|d| d.insert_temp(drag_undo_id, false));
        }

        let after_snap = state.selected_clip_voice_filter_snapshot();
        let cur_v = if slot == 0 {
            after_snap.param0
        } else {
            after_snap.param1
        }
        .clamp(0.0, 100.0);
        let knob_x = track_min + (cur_v / 100.0) * (track_max - track_min);
        ui.painter()
            .hline(track_min..=track_max, cy, Stroke::new(2.0, Color32::from_rgb(0x46, 0x46, 0x4A)));
        if !is_mix {
            ui.painter()
                .hline(track_min..=knob_x, cy, Stroke::new(2.0, Color32::from_rgb(0xEC, 0xEC, 0xF0)));
            ui.painter().rect_filled(
                Rect::from_center_size(Pos2::new(knob_x, cy), Vec2::new(7.0, 12.0)),
                CornerRadius::same(3),
                Color32::from_rgb(0xF6, 0xF6, 0xFA),
            );
        }

        // Split dark spinbox (`55×22` `#171718` + `2px` gap + `15×22` `#3B3B3F` stepper).
        let strip_w = 15.0;
        let val_r = Rect::from_min_max(sbox.min, Pos2::new(sbox.max.x - strip_w - 2.0, sbox.max.y));
        let step_r = Rect::from_min_max(Pos2::new(sbox.max.x - strip_w, sbox.min.y), sbox.max);
        let val_bg = Color32::from_rgb(0x17, 0x17, 0x18);
        ui.painter().rect_filled(val_r, CornerRadius::same(4), val_bg);
        let val_txt = if is_mix {
            "-".to_owned()
        } else {
            format!("{:.0}", cur_v.round())
        };
        cleartype_text.paint_center_w(
            ui,
            val_r.center().round(),
            &val_txt,
            11.0,
            CtWeight::Regular,
            rgb(EditorPalette::TEXT_PRIMARY),
            val_bg,
        );
        let sr = ui.interact(step_r, egui::Id::NULL.with(("ed_vc_pstep", slot)), Sense::click());
        let s_bg = if sr.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            Color32::from_rgb(0x4A, 0x4A, 0x50)
        } else {
            Color32::from_rgb(0x3B, 0x3B, 0x3F)
        };
        ui.painter().rect_filled(step_r, CornerRadius::same(4), s_bg);
        let scx = step_r.center().x;
        let s_col = Color32::from_rgb(0xE8, 0xE8, 0xEC);
        let up_y = step_r.min.y + 6.5;
        let dn_y = step_r.max.y - 6.5;
        ui.painter().line_segment([Pos2::new(scx - 2.6, up_y + 1.8), Pos2::new(scx, up_y - 1.2)], Stroke::new(1.2, s_col));
        ui.painter().line_segment([Pos2::new(scx, up_y - 1.2), Pos2::new(scx + 2.6, up_y + 1.8)], Stroke::new(1.2, s_col));
        ui.painter().line_segment([Pos2::new(scx - 2.6, dn_y - 1.8), Pos2::new(scx, dn_y + 1.2)], Stroke::new(1.2, s_col));
        ui.painter().line_segment([Pos2::new(scx, dn_y + 1.2), Pos2::new(scx + 2.6, dn_y - 1.8)], Stroke::new(1.2, s_col));
        if sr.clicked() {
            let dir = sr
                .interact_pointer_pos()
                .map_or(1.0_f32, |p| if p.y < step_r.center().y { 1.0 } else { -1.0 });
            let _ = state.set_selected_clip_voice_filter_param(slot, (val + dir).clamp(0.0, 100.0), apply_all, true);
        }
    }
}

fn paint_card_title_two_lines(
    ui: &mut egui::Ui,
    cleartype_text: &mut ClearTypeTextCache,
    card: Rect,
    text: &str,
    bg: Color32,
) {
    let fg = Color32::from_rgb(0xEC, 0xEC, 0xF0);
    let size = 10.5_f32;
    let max_w = (card.width() - 8.0).max(32.0);
    let (l1, l2) = wrap_and_elide_two_lines(ui, cleartype_text, text, size, max_w, fg, bg);
    let cc = card.center();
    if let Some(second) = l2 {
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(cc.x.round(), (cc.y - 6.0).round()),
            &l1,
            size,
            CtWeight::Regular,
            fg,
            bg,
        );
        cleartype_text.paint_center_w(
            ui,
            Pos2::new(cc.x.round(), (cc.y + 6.5).round()),
            &second,
            size,
            CtWeight::Regular,
            fg,
            bg,
        );
    } else {
        cleartype_text.paint_center_w(ui, cc.round(), &l1, size, CtWeight::Regular, fg, bg);
    }
}

fn wrap_and_elide_two_lines(
    ui: &mut egui::Ui,
    ct: &mut ClearTypeTextCache,
    text: &str,
    size: f32,
    max_w: f32,
    fg: Color32,
    bg: Color32,
) -> (String, Option<String>) {
    if ct.measure_width(ui, text, size, CtWeight::Regular, fg, bg) <= max_w {
        return (text.to_owned(), None);
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() >= 2 {
        let mut line1 = String::new();
        let mut split_at = 0_usize;
        for (idx, w) in words.iter().enumerate() {
            let cand = if line1.is_empty() {
                (*w).to_owned()
            } else {
                format!("{line1} {w}")
            };
            if idx == 0 || ct.measure_width(ui, &cand, size, CtWeight::Regular, fg, bg) <= max_w {
                line1 = cand;
                split_at = idx + 1;
            } else {
                break;
            }
        }
        if split_at < words.len() {
            let line2_raw = words[split_at..].join(" ");
            let line2 = elide_line(ui, ct, &line2_raw, size, max_w, fg, bg);
            let line1_fit = elide_line(ui, ct, &line1, size, max_w, fg, bg);
            return (line1_fit, Some(line2));
        }
    }
    // Single long word (e.g., `Loudspeaker`, `Phonograph`, `Thunderstorm`): character-wrap like Qt WrapAnywhere.
    let mut l1 = String::new();
    let mut rest_idx = text.len();
    for (byte_i, ch) in text.char_indices() {
        let mut cand = l1.clone();
        cand.push(ch);
        if !l1.is_empty() && ct.measure_width(ui, &cand, size, CtWeight::Regular, fg, bg) > max_w {
            rest_idx = byte_i;
            break;
        }
        l1.push(ch);
    }
    if rest_idx < text.len() {
        let l2 = elide_line(ui, ct, &text[rest_idx..], size, max_w, fg, bg);
        return (l1, Some(l2));
    }
    (l1, None)
}

fn elide_line(
    ui: &mut egui::Ui,
    ct: &mut ClearTypeTextCache,
    text: &str,
    size: f32,
    max_w: f32,
    fg: Color32,
    bg: Color32,
) -> String {
    if ct.measure_width(ui, text, size, CtWeight::Regular, fg, bg) <= max_w {
        return text.to_owned();
    }
    let mut acc = String::new();
    for ch in text.chars() {
        let mut cand = acc.clone();
        cand.push(ch);
        cand.push_str("...");
        if !acc.is_empty() && ct.measure_width(ui, &cand, size, CtWeight::Regular, fg, bg) > max_w {
            break;
        }
        acc.push(ch);
    }
    format!("{acc}...")
}

fn paint_filled_star(painter: &egui::Painter, center: Pos2, outer_r: f32, color: Color32) {
    let inner_r = outer_r * 0.44;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, color);
    for k in 0..10 {
        let ang = -std::f32::consts::FRAC_PI_2 + (k as f32) * std::f32::consts::PI / 5.0;
        let rad = if k % 2 == 0 { outer_r } else { inner_r };
        mesh.colored_vertex(Pos2::new(center.x + ang.cos() * rad, center.y + ang.sin() * rad), color);
    }
    for k in 0..10_u32 {
        let next = (k + 1) % 10;
        mesh.add_triangle(0, 1 + k, 1 + next);
    }
    painter.add(egui::Shape::mesh(mesh));
}

fn paint_outline_star(painter: &egui::Painter, center: Pos2, outer_r: f32, color: Color32) {
    let inner_r = outer_r * 0.44;
    let mut pts = Vec::with_capacity(11);
    for k in 0..=10 {
        let ang = -std::f32::consts::FRAC_PI_2 + ((k % 10) as f32) * std::f32::consts::PI / 5.0;
        let rad = if k % 2 == 0 { outer_r } else { inner_r };
        pts.push(Pos2::new(center.x + ang.cos() * rad, center.y + ang.sin() * rad));
    }
    painter.add(egui::Shape::line(pts, Stroke::new(1.1, color)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use capcut_core::editor::MediaAssetKind;

    #[test]
    fn capcut_10_voice_changer_ui_card_click_param_drawer_and_commercial_filter() {
        let ctx = egui::Context::default();
        let icons = EditorIconTextures::load(&ctx);
        let mut ct = ClearTypeTextCache::default();
        let mut st = EditorWorkspaceState::new_project("VoiceChangerUi", "C:/Drafts");
        let mid = st.add_imported_media(
            "C:/tmp/vc_sample.wav".to_owned(),
            "Extracted20261223-1".to_owned(),
            MediaAssetKind::Audio,
            30.0,
            0,
            0,
            0.0,
            "09:15:00".to_owned(),
        );
        let _ = st.add_media_to_timeline_on_track(
            mid,
            0.0,
            1.0,
            timeline::audio_track_index(0),
            0.0,
            false,
            "09:15:01".to_owned(),
        );

        let body_rect = Rect::from_min_size(Pos2::new(880.0, 80.0), Vec2::new(372.0, 520.0));
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        let panel_bg = rgb(EditorPalette::PANEL_BG);

        let run = |ctx: &egui::Context,
                   st: &mut EditorWorkspaceState,
                   ct: &mut ClearTypeTextCache,
                   t: f64,
                   events: Vec<egui::Event>| {
            let mut raw = egui::RawInput::default();
            raw.screen_rect = Some(screen);
            raw.time = Some(t);
            raw.events = events;
            let mut out = ctx.run_ui(raw, |ui| {
                render_voice_changer_inspector(ui, body_rect, st, true, panel_bg, &icons, ct, uv);
            });
            out.textures_delta.clear();
            out.shapes
        };

        // 1. Initial frame: Original selected (cyan border on 62x62 card), NO bottom #303030 drawer.
        let s0 = run(&ctx, &mut st, &mut ct, 0.0, vec![]);
        let card_bg = Color32::from_rgb(0x3B, 0x3B, 0x3B);
        let cards_62: Vec<Rect> = s0
            .iter()
            .filter_map(|cs| match &cs.shape {
                egui::Shape::Rect(rs)
                    if rs.fill == card_bg
                        && (rs.rect.width() - 62.0).abs() <= 0.5
                        && (rs.rect.height() - 62.0).abs() <= 0.5 =>
                {
                    Some(rs.rect)
                }
                _ => None,
            })
            .collect();
        assert!(cards_62.len() >= 8, "expected >= 8 visible 62x62 cards, got {}", cards_62.len());
        assert!(
            ((cards_62[1].min.x - cards_62[0].max.x) - 16.0).abs() <= 0.5,
            "card horizontal gap must match CapCut 16px, got {}",
            cards_62[1].min.x - cards_62[0].max.x
        );
        let drawer_bg = Color32::from_rgb(0x30, 0x30, 0x30);
        let has_drawer_0 = s0.iter().any(|cs| {
            matches!(&cs.shape, egui::Shape::Rect(rs) if rs.fill == drawer_bg && rs.rect.width() > 300.0 && (rs.rect.height() - 54.0).abs() <= 1.0)
        });
        assert!(!has_drawer_0, "Original selection must hide parameter slider drawer");

        // 2. Click card #1 (`Full Voice`) -> selects `Full Voice` and reveals 54px `#303030` Strength drawer!
        let click_pt = cards_62[1].center();
        let _ = run(&ctx, &mut st, &mut ct, 0.05, vec![egui::Event::PointerMoved(click_pt)]);
        let _ = run(
            &ctx,
            &mut st,
            &mut ct,
            0.10,
            vec![
                egui::Event::PointerMoved(click_pt),
                egui::Event::PointerButton {
                    pos: click_pt,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let _ = run(
            &ctx,
            &mut st,
            &mut ct,
            0.15,
            vec![
                egui::Event::PointerMoved(click_pt),
                egui::Event::PointerButton {
                    pos: click_pt,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        assert_eq!(st.selected_clip_voice_filter_snapshot().selected_title, Some("Full Voice"));

        let s1 = run(&ctx, &mut st, &mut ct, 0.20, vec![]);
        let has_drawer_1 = s1.iter().any(|cs| {
            matches!(&cs.shape, egui::Shape::Rect(rs) if rs.fill == drawer_bg && rs.rect.width() > 300.0 && (rs.rect.height() - 54.0).abs() <= 1.0)
        });
        assert!(has_drawer_1, "selecting Full Voice must reveal 54px #303030 Strength drawer");

        // 3. Click `All [funnel]` button -> opens 132x84 `#303030` popup; clicking `Commercial` switches mode!
        let comm_btn_pt = Pos2::new(body_rect.max.x - 24.0, body_rect.min.y + 12.0 + 36.0 + 26.0 + 36.0 + 13.0 + 12.0);
        let _ = run(&ctx, &mut st, &mut ct, 0.25, vec![egui::Event::PointerMoved(comm_btn_pt)]);
        let _ = run(
            &ctx,
            &mut st,
            &mut ct,
            0.30,
            vec![
                egui::Event::PointerMoved(comm_btn_pt),
                egui::Event::PointerButton {
                    pos: comm_btn_pt,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let _ = run(
            &ctx,
            &mut st,
            &mut ct,
            0.35,
            vec![
                egui::Event::PointerMoved(comm_btn_pt),
                egui::Event::PointerButton {
                    pos: comm_btn_pt,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let s_pop = run(&ctx, &mut st, &mut ct, 0.40, vec![]);
        let popup_r = s_pop
            .iter()
            .find_map(|cs| match &cs.shape {
                egui::Shape::Rect(rs)
                    if rs.fill == drawer_bg
                        && (rs.rect.width() - 132.0).abs() <= 1.0
                        && (rs.rect.height() - 84.0).abs() <= 1.0 =>
                {
                    Some(rs.rect)
                }
                _ => None,
            })
            .expect("Commercial filter popup (132x84 #303030) must open");

        // Click `Commercial` row (row 1) -> switches filter cleanly without closing/swallowing!
        let comm_row_pt = Pos2::new(popup_r.center().x, popup_r.min.y + 8.0 + 34.0 + 17.0);
        let _ = run(&ctx, &mut st, &mut ct, 0.45, vec![egui::Event::PointerMoved(comm_row_pt)]);
        let _ = run(
            &ctx,
            &mut st,
            &mut ct,
            0.50,
            vec![
                egui::Event::PointerMoved(comm_row_pt),
                egui::Event::PointerButton {
                    pos: comm_row_pt,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let _ = run(
            &ctx,
            &mut st,
            &mut ct,
            0.55,
            vec![
                egui::Event::PointerMoved(comm_row_pt),
                egui::Event::PointerButton {
                    pos: comm_row_pt,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        assert!(
            ctx.data(|d| d.get_temp::<bool>(egui::Id::NULL.with("ed_vc_filter_comm")).unwrap_or(false)),
            "clicking Commercial row in popup must activate Commercial license filter"
        );
    }
}
