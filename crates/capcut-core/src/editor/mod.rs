//! Core Editor domain foundation: navigation trees, project/media metadata DTOs,
//! color palette tokens (`LVColor`), and panel layout metrics.

mod navigation;
mod palette;
mod project;
mod voice_characters;
mod voice_filters;

pub use navigation::*;
pub use palette::*;
pub use project::*;
pub use voice_characters::*;
pub use voice_filters::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_window_size_matches_main_window_qml_rule() {
        assert_eq!(EditorLayoutMetrics::window_size_for_work_area(1920.0, 1032.0), (1268.0, 650.0));
        assert_eq!(EditorLayoutMetrics::window_size_for_work_area(1366.0, 728.0), (1268.0, 650.0));
        assert_eq!(EditorLayoutMetrics::window_size_for_work_area(1024.0, 600.0), (1000.0, 576.0));
    }

    #[test]
    fn imported_media_formats_duration_and_timecode_cleanly() {
        let a = ImportedMediaAsset {
            id: 1,
            path: "C:/Videos/sample.mp4".into(),
            file_name: "sample.mp4".into(),
            kind: MediaAssetKind::Video,
            duration_secs: 65.4,
            width: 1920,
            height: 1080,
            fps: 30.0,
            created_at_unix_ms: 0,
        };
        assert_eq!(a.format_card_duration(), "01:05");
        assert_eq!(ImportedMediaAsset::format_timecode(65.4, 30.0), "00:01:05:12");
        assert_eq!(normalize_media_path_key(r"C:\Videos\\Sample.MP4/"), "c:/videos/sample.mp4");
    }

    #[test]
    fn audio_tab_tree_groups_children_and_badges_match_capcut_10() {
        assert_eq!(AudioTreeGroup::ALL.len(), 6);
        assert_eq!(
            AudioTreeGroup::VISIBLE,
            [
                AudioTreeGroup::Import,
                AudioTreeGroup::Yours,
                AudioTreeGroup::Music,
                AudioTreeGroup::SoundEffects,
                AudioTreeGroup::Copyright,
            ]
        );
        assert_eq!(AudioTreeGroup::Generate.badge_text(), Some("Seed Audio"));
        assert!(!AudioTreeGroup::Import.has_children());
        assert!(!AudioTreeGroup::Copyright.has_children());
        assert_eq!(AudioTreeGroup::Yours.children(), &[AudioTreeChild::Favorites]);
        assert!(
            AudioTreeSelection::GroupChild(AudioTreeGroup::Generate, AudioTreeChild::AudioGenerator)
                .is_hidden_in_audio_tree()
        );
        assert!(
            AudioTreeSelection::GroupChild(AudioTreeGroup::Yours, AudioTreeChild::BrandMusic)
                .is_hidden_in_audio_tree()
        );
        assert!(!AudioTreeSelection::default().is_hidden_in_audio_tree());
        assert_eq!(AudioTreeGroup::Music.children().len(), 26);
        assert_eq!(AudioTreeGroup::SoundEffects.children().len(), 16);
        assert_eq!(
            AudioTreeSelection::default(),
            AudioTreeSelection::GroupChild(AudioTreeGroup::Music, AudioTreeChild::MusicVlog)
        );
        assert_eq!(AudioTreeSelection::default().display_label(), "Vlog");
    }

    #[test]
    fn stickers_tab_tree_groups_and_children_match_capcut_10() {
        assert_eq!(StickerTreeGroup::ALL.len(), 4);
        assert!(!StickerTreeGroup::Shapes.has_children());
        assert_eq!(StickerTreeGroup::Yours.children(), &[StickerTreeChild::Favorites]);
        assert_eq!(StickerTreeGroup::Stickers.children().len(), 35);
        assert_eq!(
            StickerTreeGroup::Stickers.children()[0],
            StickerTreeChild::StickersTrending
        );
        assert_eq!(
            StickerTreeGroup::Stickers.children()[3],
            StickerTreeChild::StickersHaidudu
        );
        assert_eq!(StickerTreeChild::StickersTrending.capcut_category_id(), Some("1212"));
        assert_eq!(StickerTreeChild::StickersHaidudu.capcut_category_id(), Some("2037716953"));
        assert_eq!(StickerPanelMetrics::SEARCH_PLACEHOLDER, "Search for stickers");
        assert_eq!(StickerPanelMetrics::EMPTY_NO_CONTENT, "No content");
        assert_eq!(StickerPanelMetrics::TREE_MIN_WIDTH, 96.0);
        assert_eq!(StickerPanelMetrics::TREE_MAX_WIDTH, 232.0);
        for &cat in StickerTreeGroup::Stickers.children() {
            assert!(
                cat.capcut_category_id().is_some(),
                "Every CapCut 10.2 sticker category must have a category_id: {cat:?}"
            );
        }
        assert!(!StickerTreeGroup::Stickers
            .children()
            .contains(&StickerTreeChild::StickersAiGenerated));
        assert!(
            StickerTreeSelection::GroupChild(StickerTreeGroup::Yours, StickerTreeChild::BrandStickers)
                .is_hidden_in_sticker_tree()
        );
        assert!(
            StickerTreeSelection::GroupChild(
                StickerTreeGroup::Stickers,
                StickerTreeChild::StickersAiGenerated
            )
            .is_hidden_in_sticker_tree()
        );
        assert!(!StickerTreeSelection::default().is_hidden_in_sticker_tree());
        assert_eq!(StickerTreeGroup::Giphy.children().len(), 2);
        assert_eq!(
            StickerTreeSelection::default(),
            StickerTreeSelection::GroupChild(
                StickerTreeGroup::Stickers,
                StickerTreeChild::StickersTrending,
            )
        );
        assert_eq!(StickerTreeSelection::default().display_label(), "Trending");
        assert!(StickerTreeChild::StickersNew.category_accent_rgb().is_some());
        assert_eq!(
            StickerTreeChild::StickersChristmas.category_accent(),
            StickerCategoryAccent::ChristmasTree([72, 198, 92])
        );
        assert_eq!(
            StickerTreeChild::StickersVisionBoard.category_accent(),
            StickerCategoryAccent::VisionPalette([232, 118, 152])
        );
        assert_eq!(
            StickerTreeChild::StickersNew.category_accent(),
            StickerCategoryAccent::NewPill([0, 196, 224])
        );
        assert_eq!(StickerTreeChild::StickersTrending.category_accent(), StickerCategoryAccent::None);
        assert!(StickerTreeGroup::Shapes.is_footer_docked());
        assert!(!StickerTreeGroup::Giphy.is_footer_docked());
        assert!(StickerTreeGroup::Stickers.is_initially_expanded());
        assert!(!StickerTreeGroup::Yours.is_initially_expanded());
        assert_eq!(StickerPanelMetrics::CARD_TILE_RGB, [0x2D, 0x2D, 0x31]);
        assert_eq!(StickerPanelMetrics::CARD_MAX_SIZE, 108.0);
        assert_eq!(StickerPanelMetrics::PANEL_TOP_PADDING, 15.0);
    }

    #[test]
    fn effects_tab_tree_groups_and_children_match_capcut_10() {
        assert_eq!(EffectsTreeGroup::ALL.len(), 3);
        assert!(!EffectsTreeGroup::Favorites.has_children());
        assert_eq!(EffectsTreeGroup::VideoEffects.children().len(), 28);
        assert_eq!(EffectsTreeGroup::VideoEffects.children()[2], EffectsTreeChild::VideoHaidudu);
        assert_eq!(EffectsTreeChild::VideoTrending.capcut_category_id(), Some("27296"));
        assert_eq!(EffectsTreeChild::VideoHaidudu.capcut_category_id(), Some("2037716955"));
        assert_eq!(EffectsTreeChild::BodyTrending.capcut_category_id(), Some("27343"));
        for &cat in EffectsTreeGroup::VideoEffects
            .children()
            .iter()
            .chain(EffectsTreeGroup::BodyEffects.children().iter())
        {
            assert!(
                cat.capcut_category_id().is_some(),
                "Every CapCut 10.2 effect category must carry a category_id: {cat:?}"
            );
        }
        assert_eq!(EffectPanelMetrics::SEARCH_PLACEHOLDER, "Search for effects");
        assert_eq!(EffectPanelMetrics::EMPTY_NO_RESULTS, "No results found");
        assert_eq!(EffectPanelMetrics::TREE_MIN_WIDTH, 96.0);
        assert_eq!(EffectPanelMetrics::TREE_MAX_WIDTH, 232.0);
        assert_eq!(EffectsTreeGroup::BodyEffects.children().len(), 17);
        assert_eq!(
            EffectsTreeSelection::default(),
            EffectsTreeSelection::GroupChild(
                EffectsTreeGroup::VideoEffects,
                EffectsTreeChild::VideoTrending,
            )
        );
        assert_eq!(EffectsTreeSelection::default().display_label(), "Trending");
        assert_eq!(
            EffectsTreeChild::VideoMagicCutout.group(),
            EffectsTreeGroup::VideoEffects
        );
        assert_eq!(EffectsTreeChild::BodyImage.group(), EffectsTreeGroup::BodyEffects);
        assert!(EffectsTreeChild::VideoNewYear.category_accent_rgb().is_some());
        assert_eq!(
            EffectsTreeChild::VideoNewYear.category_accent(),
            EffectsCategoryAccent::FireworksSuffix
        );
        assert_eq!(
            EffectsTreeChild::VideoMagicCutout.category_accent(),
            EffectsCategoryAccent::SparklePrefix
        );
        assert_eq!(
            EffectsTreeChild::BodyPro.category_accent(),
            EffectsCategoryAccent::ProGemSuffix
        );
        assert_eq!(EffectsTreeChild::VideoNew.category_accent(), EffectsCategoryAccent::None);
        assert!(EffectsTreeChild::VideoNew.category_accent_rgb().is_none());
        assert_eq!(EffectPanelMetrics::SEARCH_BOX_HEIGHT, 24.0);
        assert_eq!(EffectPanelMetrics::TREE_FONT_SIZE, 11.5);
        assert_eq!(EffectPanelMetrics::CARD_HEIGHT_RATIO, 1.05);
        assert_eq!(EffectPanelMetrics::CARD_CORNER_RADIUS, 7);
        assert_eq!(EffectPanelMetrics::CARD_CAPTION_FONT_SIZE, 12.0);
    }

    #[test]
    fn transitions_tab_tree_groups_and_children_match_capcut_10() {
        assert_eq!(TransitionTreeGroup::ALL.len(), 2);
        assert!(!TransitionTreeGroup::Favorites.has_children());
        assert_eq!(TransitionTreeGroup::Transitions.children().len(), 18);
        assert_eq!(
            TransitionTreeGroup::Transitions.children()[2],
            TransitionTreeChild::Haidudu
        );
        assert_eq!(TransitionTreeChild::Trending.capcut_category_id(), Some("25835"));
        assert_eq!(TransitionTreeChild::Haidudu.capcut_category_id(), Some("2037716956"));
        assert_eq!(TransitionTreeChild::Mask.capcut_category_id(), Some("25845"));
        assert_eq!(TransitionTreeChild::BDuck.capcut_category_id(), None);
        for &cat in TransitionTreeGroup::Transitions.children() {
            assert!(
                cat.capcut_category_id().is_some(),
                "Every CapCut 10.2 transition category must carry a category_id: {cat:?}"
            );
        }
        assert_eq!(TransitionPanelMetrics::SEARCH_PLACEHOLDER, "Search for transitions");
        assert_eq!(TransitionPanelMetrics::EMPTY_NO_RESULTS, "No results found");
        assert_eq!(TransitionPanelMetrics::TREE_MIN_WIDTH, 96.0);
        assert_eq!(TransitionPanelMetrics::TREE_MAX_WIDTH, 232.0);
        assert_eq!(TransitionPanelMetrics::SEARCH_BOX_HEIGHT, 24.0);
        assert_eq!(
            TransitionTreeSelection::default(),
            TransitionTreeSelection::Category(TransitionTreeChild::Trending)
        );
        assert_eq!(TransitionTreeSelection::default().display_label(), "Trending");
        assert_eq!(TransitionTreeSelection::Favorites.group(), TransitionTreeGroup::Favorites);
        assert!(TransitionTreeChild::NewYear.category_accent_rgb().is_some());
        assert!(TransitionTreeChild::New.category_accent_rgb().is_some());
    }

    #[test]
    fn filters_tab_tree_groups_and_children_match_capcut_10() {
        assert_eq!(FilterTreeGroup::ALL.len(), 2);
        assert!(!FilterTreeGroup::Favorites.has_children());
        assert_eq!(FilterTreeGroup::Filters.children().len(), 32);
        assert_eq!(FilterTreeChild::Featured.capcut_category_id(), "25516");
        assert_eq!(FilterTreeChild::Christmas.capcut_category_id(), "39696");
        assert_eq!(FilterTreeChild::NewYear.capcut_category_id(), "2037709563");
        assert_eq!(FilterTreeChild::Flash.capcut_category_id(), "2037713344");
        for &cat in FilterTreeGroup::Filters.children() {
            assert!(
                !cat.capcut_category_id().is_empty(),
                "Every CapCut 10.2 filter category must carry a category_id: {cat:?}"
            );
        }
        assert_eq!(FilterPanelMetrics::SEARCH_PLACEHOLDER, "Search for filters");
        assert_eq!(FilterPanelMetrics::EMPTY_NO_RESULTS, "No results found");
        assert_eq!(FilterPanelMetrics::TREE_MIN_WIDTH, 96.0);
        assert_eq!(FilterPanelMetrics::TREE_MAX_WIDTH, 232.0);
        assert_eq!(
            FilterTreeSelection::default(),
            FilterTreeSelection::Category(FilterTreeChild::Featured)
        );
        assert_eq!(FilterTreeSelection::default().display_label(), "Featured");
        assert_eq!(FilterTreeSelection::Favorites.group(), FilterTreeGroup::Favorites);
        assert!(FilterTreeChild::Christmas.category_accent_rgb().is_some());
        assert!(FilterTreeChild::NewYear.category_accent_rgb().is_some());
        assert_eq!(FilterTreeChild::Christmas.category_accent(), FilterCategoryAccent::ChristmasTree);
        assert_eq!(FilterTreeChild::NewYear.category_accent(), FilterCategoryAccent::Fireworks);
        assert_eq!(FilterTreeChild::New.category_accent(), FilterCategoryAccent::None);
        assert!(FilterTreeChild::New.category_accent_rgb().is_none());
        assert_eq!(FilterPanelMetrics::SEARCH_BOX_HEIGHT, 24.0);
        assert_eq!(FilterPanelMetrics::CARD_MAX_SIZE, 108.0);
        assert_eq!(FilterPanelMetrics::PANEL_TOP_PADDING, 15.0);
        assert_eq!(FilterPanelMetrics::TREE_ROW_HEIGHT, 24.0);
        assert_eq!(FilterPanelMetrics::TREE_FONT_SIZE, 11.5);
        assert_eq!(FilterPanelMetrics::TREE_PILL_GAP_EXTRA, 4.0);
        assert_eq!(FilterPanelMetrics::CARD_GRID_RIGHT_GAP, 44.0);
        assert_eq!(FilterPanelMetrics::GRID_TOP_SPACING, 8.0);
        assert_eq!(FilterPanelMetrics::CARD_GAP, 10.0);
        assert_eq!(FilterPanelMetrics::GRID_ALIGNED_GAP, 12.0);
        assert_eq!(FilterPanelMetrics::CARD_HEIGHT_RATIO, 0.98);
        assert_eq!(FilterPanelMetrics::CARD_CORNER_RADIUS, 7);
        assert_eq!(FilterPanelMetrics::CARD_CAPTION_FONT_SIZE, 12.0);
        assert_eq!(FilterPanelMetrics::CARD_TITLE_TOP_GAP, 4.0);
    }

    #[test]
    fn templates_tab_tree_groups_and_children_match_capcut_10() {
        assert_eq!(TemplateTreeGroup::ALL.len(), 2);
        assert!(!TemplateTreeGroup::Yours.has_children());
        assert!(TemplateTreeGroup::Templates.has_children());
        assert_eq!(TemplateTreeGroup::Templates.children().len(), 23);
        assert_eq!(
            TemplateTreeSelection::default(),
            TemplateTreeSelection::Category(TemplateTreeChild::ForYou)
        );
        assert_eq!(TemplateTreeSelection::default().display_label(), "For you");
        assert_eq!(TemplateTreeSelection::Yours.group(), TemplateTreeGroup::Yours);
        assert_eq!(TemplateTreeChild::Spark.badge_tag(), Some("✨"));
        assert_eq!(TemplateTreeChild::Seedance2.badge_tag(), Some("🔥"));
        assert_eq!(TemplateTreeChild::KehidupanSehariHari.label(), "Kehidupan sehari-hari");
        assert_eq!(TemplateTreeChild::Pasangan.label(), "pasangan");
        assert_eq!(TemplateTreeChild::Olahraga.label(), "olahraga");
        assert_eq!(TemplateTreeChild::Anime.label(), "Anime");
        assert_eq!(
            TemplateTreeChild::Spark.category_accent(),
            TemplateCategoryAccent::SparkleSuffix
        );
        assert_eq!(
            TemplateTreeChild::Seedance2.category_accent(),
            TemplateCategoryAccent::FlameSuffix
        );
        assert_eq!(
            TemplateTreeChild::Pro.category_accent(),
            TemplateCategoryAccent::ProSuffix
        );
        assert_eq!(TemplateTreeChild::ForYou.category_accent(), TemplateCategoryAccent::None);
        assert_eq!(TemplatePanelMetrics::SEARCH_BOX_HEIGHT, 24.0);
        assert_eq!(TemplatePanelMetrics::TREE_FONT_SIZE, 11.5);
        assert_eq!(TemplatePanelMetrics::CARD_HEIGHT_RATIO, 1.56);
        assert_eq!(TemplatePanelMetrics::CARD_CORNER_RADIUS, 8);
    }

    #[test]
    fn templates_tab_filter_dropdown_types_match_capcut_10() {
        assert_eq!(TemplateOrientationFilter::ALL.len(), 3);
        assert_eq!(TemplateOrientationFilter::default().label(), "All");
        assert_eq!(TemplateOrientationFilter::Landscape.label(), "Landscape");
        assert_eq!(TemplateOrientationFilter::Portrait.label(), "Portrait");

        assert_eq!(TemplateClipsFilter::PRESETS.len(), 7);
        assert_eq!(TemplateClipsFilter::default().preset_label(), "No limit");
        assert!(TemplateClipsFilter::Range1To3.matches_clip_count(2));
        assert!(!TemplateClipsFilter::Range1To3.matches_clip_count(5));
        assert!(TemplateClipsFilter::Custom { min: 4, max: 6 }.matches_clip_count(5));
        assert_eq!(TemplateClipsFilter::Custom { min: 4, max: 6 }.pill_value_label(), "4-6");

        assert_eq!(TemplateDurationFilter::ALL.len(), 6);
        assert_eq!(TemplateDurationFilter::Sec0To15.label(), "0-15 seconds");
        assert_eq!(TemplateDurationFilter::Over3Min.label(), ">3 minutes");
        assert!(TemplateDurationFilter::Sec0To15.matches_duration_secs(12.0));
        assert!(!TemplateDurationFilter::Sec0To15.matches_duration_secs(24.0));
        assert!(TemplateDurationFilter::Over3Min.matches_duration_secs(195.0));
    }

    #[test]
    fn ai_avatar_panel_tree_items_and_pro_badges_match_capcut_10() {
        assert_eq!(AiAvatarTreeItem::ALL.len(), 6);
        assert_eq!(AiAvatarTreeItem::default(), AiAvatarTreeItem::AvatarLibrary);
        for &item in &AiAvatarTreeItem::ALL {
            assert!(item.is_pro(), "{item:?} must carry corner Pro badge");
        }
        assert_eq!(AiAvatarTreeItem::FashionModel.label(), "Fashion model");
        assert_eq!(AiAvatarTreeItem::AiDialogueScene.label(), "AI dialogue scene");
        assert!((AiAvatarPanelMetrics::CARD_HEIGHT_RATIO - 1.44).abs() < 0.01);
        assert_eq!(AiAvatarPanelMetrics::CARD_THUMB_W, 144);
        assert_eq!(AiAvatarPanelMetrics::CARD_THUMB_H, 208);
        assert!((AiAvatarPanelMetrics::FOOTER_CTA_WIDTH - 78.0).abs() < 0.01);
        assert!((TextAnimationPanelMetrics::CARD_HEIGHT_RATIO - 0.96).abs() < 0.01);
        assert_eq!(TextAnimationPanelMetrics::CARD_CORNER_RADIUS, 8);
        assert_eq!(TextAnimationPanelMetrics::CARD_THUMB_W, 128);
        assert_eq!(TextAnimationPanelMetrics::CARD_THUMB_H, 124);
    }

    #[test]
    fn media_tree_visible_groups_and_yours_children_exclude_removed_sections() {
        assert_eq!(
            MediaTreeGroup::VISIBLE,
            [MediaTreeGroup::Import, MediaTreeGroup::Yours, MediaTreeGroup::Library]
        );
        assert_eq!(
            MediaTreeGroup::Yours.children(),
            &[MediaTreeChild::Favorites, MediaTreeChild::Presets]
        );
        assert!(MediaTreeChild::BrandAssets.is_hidden_in_media_tree());
        assert!(MediaTreeChild::AiImage.is_hidden_in_media_tree());
        assert!(MediaTreeChild::MySpace.is_hidden_in_media_tree());
        assert!(MediaTreeChild::DreaminaAssets.is_hidden_in_media_tree());
        assert!(!MediaTreeChild::Media.is_hidden_in_media_tree());
        assert!(!MediaTreeChild::Favorites.is_hidden_in_media_tree());
        assert!(!MediaTreeChild::Presets.is_hidden_in_media_tree());
        assert_eq!(MediaMainTab::VISIBLE.len(), 9);
        assert!(!MediaMainTab::VISIBLE.contains(&MediaMainTab::Templates));
        assert!(!MediaMainTab::VISIBLE.contains(&MediaMainTab::AiAvatar));
    }

    #[test]
    fn text_tree_visible_groups_and_yours_children_exclude_removed_sections() {
        assert_eq!(
            TextTreeGroup::VISIBLE,
            [
                TextTreeGroup::AddText,
                TextTreeGroup::Yours,
                TextTreeGroup::TextEffects,
                TextTreeGroup::TextTemplate,
                TextTreeGroup::AutoCaptions,
                TextTreeGroup::LocalCaptions,
            ]
        );
        assert_eq!(TextTreeGroup::Yours.children(), &[TextTreeChild::Favorites]);
        assert!(TextTreeSelection::GenerateAiFont.is_hidden_in_text_tree());
        assert!(TextTreeSelection::GroupChild(TextTreeGroup::Yours, TextTreeChild::MyPresets)
            .is_hidden_in_text_tree());
        assert!(TextTreeSelection::GroupChild(TextTreeGroup::Yours, TextTreeChild::BrandPresets)
            .is_hidden_in_text_tree());
        assert!(TextTreeSelection::GroupChild(TextTreeGroup::Yours, TextTreeChild::AiFonts)
            .is_hidden_in_text_tree());
        assert!(!TextTreeSelection::AddText.is_hidden_in_text_tree());
        assert!(!TextTreeSelection::GroupChild(TextTreeGroup::Yours, TextTreeChild::Favorites)
            .is_hidden_in_text_tree());
        assert!(!TextTreeSelection::AutoCaptions.is_hidden_in_text_tree());
        assert!(!TextTreeSelection::LocalCaptions.is_hidden_in_text_tree());
    }

    #[test]
    fn timecode_and_card_duration_format_handle_negative_invalid_fps_fractional_and_multi_hour_edges() {
        // Negative timestamp clamps to 00:00:00:00; invalid/sub-1 fps falls back to 30 fps.
        assert_eq!(ImportedMediaAsset::format_timecode(-3.5, 30.0), "00:00:00:00");
        assert_eq!(ImportedMediaAsset::format_timecode(1.5, 0.0), "00:00:01:15");
        assert_eq!(ImportedMediaAsset::format_timecode(1.5, -24.0), "00:00:01:15");
        assert_eq!(ImportedMediaAsset::format_timecode(1.5, 0.5), "00:00:01:15");
        assert_eq!(ImportedMediaAsset::format_timecode(1.5, f32::NAN), "00:00:01:15");
        assert_eq!(ImportedMediaAsset::format_timecode(1.5, f32::INFINITY), "00:00:01:15");

        // Fractional NTSC/cinema rates round cleanly (`23.976 -> 24`, `29.97 -> 30`, `59.94 -> 60`).
        assert_eq!(ImportedMediaAsset::format_timecode(1.5, 23.976), "00:00:01:12");
        assert_eq!(ImportedMediaAsset::format_timecode(1.5, 29.97), "00:00:01:15");
        assert_eq!(ImportedMediaAsset::format_timecode(1.5, 59.94), "00:00:01:30");

        // Multi-hour timecode (`7h 40m 8s + 8/30s`) and card duration rounding / >= 1h formatting.
        let multi_hour_secs = 7.0 * 3600.0 + 40.0 * 60.0 + 8.0 + (8.0 / 30.0) + 1e-4;
        assert_eq!(ImportedMediaAsset::format_timecode(multi_hour_secs, 30.0), "07:40:08:08");

        let make_asset = |duration_secs: f64| ImportedMediaAsset {
            id: 1,
            path: "sample.mp4".into(),
            file_name: "sample.mp4".into(),
            kind: MediaAssetKind::Video,
            duration_secs,
            width: 1920,
            height: 1080,
            fps: 30.0,
            created_at_unix_ms: 0,
        };
        assert_eq!(make_asset(-10.0).format_card_duration(), "00:00");
        assert_eq!(make_asset(59.6).format_card_duration(), "01:00");
        assert_eq!(make_asset(3661.4).format_card_duration(), "1:01:01");
    }

    #[test]
    fn media_path_normalization_and_extension_classification_handle_unc_roots_whitespace_and_case() {
        assert_eq!(normalize_media_path_key(""), "");
        assert_eq!(normalize_media_path_key("   \t\n  "), "");
        assert_eq!(normalize_media_path_key("/"), "/");
        assert_eq!(normalize_media_path_key(r"C:\"), "c:/");
        assert_eq!(normalize_media_path_key("C:///"), "c:/");
        assert_eq!(normalize_media_path_key(r"\\"), "//");
        assert_eq!(
            normalize_media_path_key(r"  \\Server\Share\\Sub\CLIP.MP4/  "),
            "//server/share/sub/clip.mp4"
        );

        assert_eq!(MediaAssetKind::from_extension("PNG"), MediaAssetKind::Photo);
        assert_eq!(MediaAssetKind::from_extension("WeBp"), MediaAssetKind::Photo);
        assert_eq!(MediaAssetKind::from_extension("FLAC"), MediaAssetKind::Audio);
        assert_eq!(MediaAssetKind::from_extension("m4a"), MediaAssetKind::Audio);
        assert_eq!(MediaAssetKind::from_extension("MP4"), MediaAssetKind::Video);
        assert_eq!(MediaAssetKind::from_extension(""), MediaAssetKind::Video);
        assert_eq!(MediaAssetKind::Video.preview_header_label(), "Previewing — video");
        assert_eq!(MediaAssetKind::Photo.preview_header_label(), "Previewing — Image");
        assert_eq!(MediaAssetKind::Audio.preview_header_label(), "Previewing — Audio");
    }

    #[test]
    fn project_details_and_audio_domain_validators_clamp_custom_bounds_and_non_finite_speed() {
        let mut details = ProjectDetails::new_draft("1230", r"C:\Drafts///");
        assert_eq!(details.full_path(), r"C:\Drafts/1230");
        assert_eq!(details.resolution_display_label(), "Adapted");
        assert_eq!(details.aspect_ratio_dimensions(), None);
        assert_eq!(details.arrange_layers_label(), "Turned on");
        assert_eq!(details.proxy_label(), "Turned off");

        // Preset ratios and unknown fallback.
        details.aspect_ratio = "9:16".to_owned();
        assert_eq!(details.aspect_ratio_dimensions(), Some((1080, 1920)));
        details.aspect_ratio = "UnknownRatio".to_owned();
        assert_eq!(details.aspect_ratio_dimensions(), None);

        // Custom resolution clamps strictly to `CUSTOM_RATIO_MIN..=CUSTOM_RATIO_MAX` (`64..=4096`).
        details.resolution = "Custom".to_owned();
        details.custom_width = 10;
        details.custom_height = 99_999;
        assert_eq!(details.resolution_display_label(), "64x4096");
        assert_eq!(details.aspect_ratio_dimensions(), Some((64, 4096)));

        // `AudioFillChannelMode` index fallback and sample routing.
        assert_eq!(AudioFillChannelMode::from_index(0), AudioFillChannelMode::None);
        assert_eq!(AudioFillChannelMode::from_index(1), AudioFillChannelMode::FillRightWithLeft);
        assert_eq!(AudioFillChannelMode::from_index(2), AudioFillChannelMode::FillLeftWithRight);
        assert_eq!(AudioFillChannelMode::from_index(99), AudioFillChannelMode::None);
        assert_eq!(AudioFillChannelMode::None.apply_stereo_i16(100, -200), (100, -200));
        assert_eq!(AudioFillChannelMode::FillRightWithLeft.apply_stereo_i16(100, -200), (100, 100));
        assert_eq!(AudioFillChannelMode::FillLeftWithRight.apply_stereo_i16(100, -200), (-200, -200));

        // `audio_speed_ffmpeg_filter` clamps non-finite, extreme speeds, and low sample rates.
        assert_eq!(audio_speed_ffmpeg_filter(f32::NAN, false, 48_000), None);
        assert_eq!(audio_speed_ffmpeg_filter(f32::INFINITY, true, 48_000), None);
        assert_eq!(
            audio_speed_ffmpeg_filter(0.01, false, 48_000),
            audio_speed_ffmpeg_filter(AUDIO_SPEED_MIN, false, 48_000)
        );
        assert_eq!(
            audio_speed_ffmpeg_filter(500.0, false, 48_000).as_deref(),
            Some("atempo=100.00000")
        );
        assert_eq!(
            audio_speed_ffmpeg_filter(2.0, true, 0).as_deref(),
            Some("asetrate=16000.0,aresample=8000")
        );
    }

    #[test]
    fn sticker_inspector_tabs_match_capcut_10_2_three_tab_layout() {
        assert_eq!(StickerInspectorTab::ALL.len(), 3);
        assert_eq!(StickerInspectorTab::ALL[0], StickerInspectorTab::Stickers);
        assert_eq!(StickerInspectorTab::ALL[1], StickerInspectorTab::Animation);
        assert_eq!(StickerInspectorTab::ALL[2], StickerInspectorTab::Tracking);
        assert_eq!(StickerInspectorTab::Stickers.label(), "Stickers");
        assert_eq!(StickerInspectorTab::Animation.label(), "Animation");
        assert_eq!(StickerInspectorTab::Tracking.label(), "Tracking");
    }
}
