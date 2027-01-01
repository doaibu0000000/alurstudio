
/// Top-level application view destination.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppScreen {
    #[default]
    Home,
    Editor,
}

/// Panel docking layout preset selectable from the Editor top-right `Layout` menu
/// (`Default`, `Media`, `Generative`, `Attributes` | `Vertical`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EditorLayoutMode {
    /// Standard desktop layout: Top-Left Media, Top-Center Player, Top-Right Details,
    /// and full-width Bottom Timeline (`layout_default.svg`).
    Default,
    /// Full-height Left Media; Top-Right Player + Details over Bottom-Right Timeline (`layout_media.svg`).
    Media,
    /// AI/Generative-focused workspace with wide Top-Left Media and `Generate` expanded.
    Generative,
    /// Full-height Right Details inspector; Top-Left Media + Player over Bottom-Left Timeline (`layout_adjustment.svg`).
    Attributes,
    /// Portrait/Vertical-Player layout: Top-Left Media, Top-Center Details,
    /// Bottom-Left+Center Timeline, and full-height Right Player (`layout_vertical.svg`).
    #[default]
    Vertical,
}

impl EditorLayoutMode {
    /// Top 4 layout presets shown above the separator in CapCut's Layout menu.
    pub const TOP_GROUP: [Self; 4] = [
        Self::Default,
        Self::Media,
        Self::Generative,
        Self::Attributes,
    ];

    /// All 5 selectable layout presets in exact menu order.
    pub const ALL: [Self; 5] = [
        Self::Default,
        Self::Media,
        Self::Generative,
        Self::Attributes,
        Self::Vertical,
    ];

    /// Exact English label matching CapCut Desktop 9.9's `Layout` menu.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::Media => "Media",
            Self::Generative => "Generative",
            Self::Attributes => "Attributes",
            Self::Vertical => "Vertical",
        }
    }
}

/// Top category tabs inside the Editor Media/Material browser (`NewTabPanel.qml`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MediaMainTab {
    #[default]
    Media,
    Audio,
    Text,
    Stickers,
    Effects,
    Transitions,
    Captions,
    Filters,
    Adjustment,
    Templates,
    AiAvatar,
}

impl MediaMainTab {
    pub const ALL: [Self; 11] = [
        Self::Media,
        Self::Audio,
        Self::Text,
        Self::Stickers,
        Self::Effects,
        Self::Transitions,
        Self::Captions,
        Self::Filters,
        Self::Adjustment,
        Self::Templates,
        Self::AiAvatar,
    ];

    /// Top category tabs currently shown in the Editor Material browser header
    /// (`Templates` and `AiAvatar` are hidden per user preference).
    pub const VISIBLE: [Self; 9] = [
        Self::Media,
        Self::Audio,
        Self::Text,
        Self::Stickers,
        Self::Effects,
        Self::Transitions,
        Self::Captions,
        Self::Filters,
        Self::Adjustment,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Media => "Media",
            Self::Audio => "Audio",
            Self::Text => "Text",
            Self::Stickers => "Stickers",
            Self::Effects => "Effects",
            Self::Transitions => "Transitions",
            Self::Captions => "Captions",
            Self::Filters => "Filters",
            Self::Adjustment => "Adjustment",
            Self::Templates => "Templates",
            Self::AiAvatar => "AI avatar",
        }
    }
}

/// Accordion sections in the Media left navigation tree (`NewMediaInspector.qml`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MediaTreeGroup {
    Import,
    Yours,
    Generate,
    Spaces,
    Library,
    Dreamina,
}

impl MediaTreeGroup {
    pub const ALL: [Self; 6] = [
        Self::Import,
        Self::Yours,
        Self::Generate,
        Self::Spaces,
        Self::Library,
        Self::Dreamina,
    ];

    /// Top-level groups currently shown in the Media left navigation tree
    /// (`Generate`, `Spaces`, and `Dreamina` are hidden per user preference).
    pub const VISIBLE: [Self; 3] = [Self::Import, Self::Yours, Self::Library];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Import => "Import",
            Self::Yours => "Yours",
            Self::Generate => "Generate",
            Self::Spaces => "Spaces",
            Self::Library => "Library",
            Self::Dreamina => "Dreamina",
        }
    }

    #[must_use]
    pub const fn has_ai_badge(self) -> bool {
        matches!(self, Self::Generate)
    }

    #[must_use]
    pub const fn children(self) -> &'static [MediaTreeChild] {
        match self {
            Self::Import => &[
                MediaTreeChild::Media,
                MediaTreeChild::Timeline,
                MediaTreeChild::Subprojects,
            ],
            Self::Yours => &[
                MediaTreeChild::Favorites,
                MediaTreeChild::Presets,
            ],
            Self::Generate => &[
                MediaTreeChild::AiImage,
                MediaTreeChild::AiVideo,
                MediaTreeChild::AiDialogueScene,
            ],
            Self::Spaces => &[MediaTreeChild::MySpace],
            Self::Library => &[
                MediaTreeChild::Trending,
                MediaTreeChild::ChristmasNewYear,
                MediaTreeChild::GreenScreen,
                MediaTreeChild::Background,
                MediaTreeChild::IntroEnd,
                MediaTreeChild::LibraryTransitions,
                MediaTreeChild::Scenery,
                MediaTreeChild::Atmosphere,
                MediaTreeChild::Life,
            ],
            Self::Dreamina => &[],
        }
    }
}

/// Selectable leaf nodes inside the Media left navigation tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MediaTreeChild {
    #[default]
    Media,
    Timeline,
    Subprojects,
    Favorites,
    Presets,
    BrandAssets,
    AiImage,
    AiVideo,
    AiDialogueScene,
    MySpace,
    Trending,
    ChristmasNewYear,
    GreenScreen,
    Background,
    IntroEnd,
    LibraryTransitions,
    Scenery,
    Atmosphere,
    Life,
    DreaminaAssets,
}

impl MediaTreeChild {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Media => "Media",
            Self::Timeline => "Timeline",
            Self::Subprojects => "Subprojects",
            Self::Favorites => "Favorites",
            Self::Presets => "My presets",
            Self::BrandAssets => "Brand assets",
            Self::AiImage => "AI image",
            Self::AiVideo => "AI video",
            Self::AiDialogueScene => "AI dialogue scene",
            Self::MySpace => "My Space",
            Self::Trending => "Trending",
            Self::ChristmasNewYear => "Christmas&New Year",
            Self::GreenScreen => "Green Screen",
            Self::Background => "Background",
            Self::IntroEnd => "Intro&End",
            Self::LibraryTransitions => "Transitions",
            Self::Scenery => "Scenery",
            Self::Atmosphere => "Atmosphere",
            Self::Life => "Life",
            Self::DreaminaAssets => "Dreamina",
        }
    }

    /// Returns `true` for legacy/hidden Media sidebar nodes removed from the active tree
    /// (`Brand assets`, `Generate` children, `Spaces`, and `Dreamina`).
    #[must_use]
    pub const fn is_hidden_in_media_tree(self) -> bool {
        matches!(
            self,
            Self::BrandAssets
                | Self::AiImage
                | Self::AiVideo
                | Self::AiDialogueScene
                | Self::MySpace
                | Self::DreaminaAssets
        )
    }
}

/// Top-level left sidebar entries inside the Editor `Text` tab (`NewTextInspector.qml` L48-111 & L345):
/// `Add text` (leaf), `Yours` (`v`), `Text effects` (`v`), `Text template` (`v`),
/// `Auto captions` (leaf), `Local captions` (leaf), and `Generate AI font` (leaf,
/// `NewTextInspector.qml` L76-109 `cc_pc_aifont_title_generateaifont`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextTreeGroup {
    AddText,
    Yours,
    TextEffects,
    TextTemplate,
    AutoCaptions,
    LocalCaptions,
    GenerateAiFont,
}

impl TextTreeGroup {
    pub const ALL: [Self; 7] = [
        Self::AddText,
        Self::Yours,
        Self::TextEffects,
        Self::TextTemplate,
        Self::AutoCaptions,
        Self::LocalCaptions,
        Self::GenerateAiFont,
    ];

    /// Top-level groups currently shown in the `Text` left navigation tree
    /// (`Generate AI font` is hidden per user preference).
    pub const VISIBLE: [Self; 6] = [
        Self::AddText,
        Self::Yours,
        Self::TextEffects,
        Self::TextTemplate,
        Self::AutoCaptions,
        Self::LocalCaptions,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::AddText => "Add text",
            Self::Yours => "Yours",
            Self::TextEffects => "Text effects",
            Self::TextTemplate => "Text template",
            Self::AutoCaptions => "Auto captions",
            Self::LocalCaptions => "Local captions",
            Self::GenerateAiFont => "Generate AI font",
        }
    }

    /// Returns `true` for accordion groups that display a disclosure chevron (`NewTextInspector.qml`
    /// L345: `setMarkAlwaysVisibleKeys([tabKeyMyText, tabKeyTextFlower, tabKeyTextTemplate])`).
    #[must_use]
    pub const fn has_children(self) -> bool {
        !self.children().is_empty()
    }

    #[must_use]
    pub const fn children(self) -> &'static [TextTreeChild] {
        match self {
            Self::AddText
            | Self::AutoCaptions
            | Self::LocalCaptions
            | Self::GenerateAiFont => &[],
            Self::Yours => &[
                TextTreeChild::Favorites,
            ],
            Self::TextEffects => &[
                TextTreeChild::EffectsTrending,
                TextTreeChild::EffectsBasic,
                TextTreeChild::EffectsLuminance,
                TextTreeChild::EffectsMulticolor,
                TextTreeChild::EffectsShadow,
                TextTreeChild::EffectsGlow,
                TextTreeChild::EffectsNeon,
                TextTreeChild::EffectsRetro,
                TextTreeChild::EffectsComic,
                TextTreeChild::EffectsWordArt,
            ],
            Self::TextTemplate => &[
                TextTreeChild::TemplateTrending,
                TextTreeChild::TemplateTitle,
                TextTreeChild::TemplateVlog,
                TextTreeChild::TemplateSubtitle,
                TextTreeChild::TemplateSocialMedia,
                TextTreeChild::TemplateSpark,
                TextTreeChild::TemplateNews,
                TextTreeChild::TemplateMessage,
            ],
        }
    }
}

/// Sub-category leaf items nested under expandable `TextTreeGroup` sections (`Yours`, `Text effects`, `Text template`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextTreeChild {
    Favorites,
    MyPresets,
    BrandPresets,
    AiFonts,
    EffectsTrending,
    EffectsBasic,
    EffectsLuminance,
    EffectsMulticolor,
    EffectsShadow,
    EffectsGlow,
    EffectsNeon,
    EffectsRetro,
    EffectsComic,
    EffectsWordArt,
    TemplateTrending,
    TemplateTitle,
    TemplateVlog,
    TemplateSubtitle,
    TemplateSocialMedia,
    TemplateSpark,
    TemplateNews,
    TemplateMessage,
}

impl TextTreeChild {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Favorites => "Favorites",
            Self::MyPresets => "Presets",
            Self::BrandPresets => "Brand presets",
            Self::AiFonts => "AI fonts",
            Self::EffectsTrending | Self::TemplateTrending => "Trending",
            Self::EffectsBasic => "Basic",
            Self::EffectsLuminance => "Luminance",
            Self::EffectsMulticolor => "Multicolor",
            Self::EffectsShadow => "Shadow",
            Self::EffectsGlow => "Glow",
            Self::EffectsNeon => "Neon",
            Self::EffectsRetro => "Retro",
            Self::EffectsComic => "Comic",
            Self::EffectsWordArt => "WordArt",
            Self::TemplateTitle => "Title",
            Self::TemplateVlog => "Vlog",
            Self::TemplateSubtitle => "Subtitle",
            Self::TemplateSocialMedia => "Social media",
            Self::TemplateSpark => "Spark",
            Self::TemplateNews => "News",
            Self::TemplateMessage => "Message",
        }
    }
}

/// Active selection inside the Editor `Text` tab left navigation tree (`NewTextInspector.qml` L351).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextTreeSelection {
    #[default]
    AddText,
    GroupChild(TextTreeGroup, TextTreeChild),
    AutoCaptions,
    LocalCaptions,
    GenerateAiFont,
}

impl TextTreeSelection {
    /// Returns the owning top-level `TextTreeGroup` for this selection.
    #[must_use]
    pub const fn group(self) -> TextTreeGroup {
        match self {
            Self::AddText => TextTreeGroup::AddText,
            Self::GroupChild(group, _) => group,
            Self::AutoCaptions => TextTreeGroup::AutoCaptions,
            Self::LocalCaptions => TextTreeGroup::LocalCaptions,
            Self::GenerateAiFont => TextTreeGroup::GenerateAiFont,
        }
    }

    /// Returns `true` for legacy/hidden `Text` sidebar nodes removed from the active tree
    /// (`Yours > Presets`, `Yours > Brand presets`, `Yours > AI fonts`, and `Generate AI font`).
    #[must_use]
    pub const fn is_hidden_in_text_tree(self) -> bool {
        matches!(
            self,
            Self::GenerateAiFont
                | Self::GroupChild(
                    TextTreeGroup::Yours,
                    TextTreeChild::MyPresets
                        | TextTreeChild::BrandPresets
                        | TextTreeChild::AiFonts
                )
        )
    }

    /// Human-readable heading for non-`Add text` empty/category panels.
    #[must_use]
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::AddText => "Add text",
            Self::GroupChild(_, child) => child.label(),
            Self::AutoCaptions => "Auto captions",
            Self::LocalCaptions => "Local captions",
            Self::GenerateAiFont => "Generate AI font",
        }
    }
}

/// Active tab in Panel 2 when Timeline has clips and no clip is selected (`Project | Details`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ProjectInspectorTab {
    #[default]
    Project,
    Details,
}

/// Top-level tabs in the Video Clip Inspector (`DraftInspectorVideo.qml`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum VideoInspectorTab {
    #[default]
    Video,
    Audio,
    Speed,
    Animation,
    Adjust,
    Ai,
}

impl VideoInspectorTab {
    pub const ALL: [Self; 6] = [
        Self::Video,
        Self::Audio,
        Self::Speed,
        Self::Animation,
        Self::Adjust,
        Self::Ai,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Video => "Video",
            Self::Audio => "Audio",
            Self::Speed => "Speed",
            Self::Animation => "Animation",
            Self::Adjust => "Adjust",
            Self::Ai => "AI stylize",
        }
    }
}

/// Top-level tabs inside CapCut `10.2.0.4372`'s Sticker Clip Inspector (`Stickers | Animation | Tracking`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StickerInspectorTab {
    #[default]
    Stickers,
    Animation,
    Tracking,
}

impl StickerInspectorTab {
    pub const ALL: [Self; 3] = [Self::Stickers, Self::Animation, Self::Tracking];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Stickers => "Stickers",
            Self::Animation => "Animation",
            Self::Tracking => "Tracking",
        }
    }
}

/// Sub-tabs inside the `Video` tab (`VideoSettingSubView.qml`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum VideoBasicSubTab {
    #[default]
    Basic,
    RemoveBg,
    Mask,
    Retouch,
}

impl VideoBasicSubTab {
    pub const ALL: [Self; 4] = [Self::Basic, Self::RemoveBg, Self::Mask, Self::Retouch];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Basic => "Basic",
            Self::RemoveBg => "Remove BG",
            Self::Mask => "Mask",
            Self::Retouch => "Retouch",
        }
    }
}

/// Top-level tabs in the standalone Audio Clip Inspector (`DraftInspectorAudio.qml`:
/// `Basic | Voice changer | Speed`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AudioInspectorTab {
    #[default]
    Basic,
    VoiceChanger,
    Speed,
}

impl AudioInspectorTab {
    pub const ALL: [Self; 3] = [Self::Basic, Self::VoiceChanger, Self::Speed];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Basic => "Basic",
            Self::VoiceChanger => "Voice changer",
            Self::Speed => "Speed",
        }
    }
}

/// Top-level left sidebar sections inside CapCut 10.0 `Audio` tab (`f_003.png`..`f_107.png`):
/// `Import` (leaf), `Yours` (`v`), `Generate [Seed Audio]` (`v`), `Music` (`v`), `Sound effects` (`v`), `Copyright` (leaf).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioTreeGroup {
    Import,
    Yours,
    Generate,
    Music,
    SoundEffects,
    Copyright,
}

impl AudioTreeGroup {
    pub const ALL: [Self; 6] = [
        Self::Import,
        Self::Yours,
        Self::Generate,
        Self::Music,
        Self::SoundEffects,
        Self::Copyright,
    ];

    /// Top-level groups currently shown in the `Audio` left navigation tree
    /// (`Generate` / `Seed Audio` is hidden per user preference).
    pub const VISIBLE: [Self; 5] = [
        Self::Import,
        Self::Yours,
        Self::Music,
        Self::SoundEffects,
        Self::Copyright,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Import => "Import",
            Self::Yours => "Yours",
            Self::Generate => "Generate",
            Self::Music => "Music",
            Self::SoundEffects => "Sound effects",
            Self::Copyright => "Copyright",
        }
    }

    #[must_use]
    pub const fn badge_text(self) -> Option<&'static str> {
        match self {
            Self::Generate => Some("Seed Audio"),
            _ => None,
        }
    }

    #[must_use]
    pub const fn has_children(self) -> bool {
        !self.children().is_empty()
    }

    #[must_use]
    pub const fn children(self) -> &'static [AudioTreeChild] {
        match self {
            Self::Import | Self::Copyright => &[],
            Self::Yours => &[AudioTreeChild::Favorites],
            Self::Generate => &[AudioTreeChild::AudioGenerator],
            Self::Music => &[
                AudioTreeChild::MusicVlog,
                AudioTreeChild::MusicMarketing,
                AudioTreeChild::MusicCute,
                AudioTreeChild::MusicDreamy,
                AudioTreeChild::MusicTravel,
                AudioTreeChild::MusicBeauty,
                AudioTreeChild::MusicFitness,
                AudioTreeChild::MusicParty,
                AudioTreeChild::MusicPhonk,
                AudioTreeChild::MusicHipHop,
                AudioTreeChild::MusicReggaeton,
                AudioTreeChild::MusicEdm,
                AudioTreeChild::MusicDisco,
                AudioTreeChild::MusicAsianMusic,
                AudioTreeChild::MusicPeace,
                AudioTreeChild::MusicAfrobeats,
                AudioTreeChild::MusicBirthday,
                AudioTreeChild::MusicFunk,
                AudioTreeChild::MusicSorrow,
                AudioTreeChild::MusicEpic,
                AudioTreeChild::MusicClassical,
                AudioTreeChild::MusicPiano,
                AudioTreeChild::MusicJazz,
                AudioTreeChild::MusicRomantic,
                AudioTreeChild::MusicRock,
                AudioTreeChild::MusicHealing,
            ],
            Self::SoundEffects => &[
                AudioTreeChild::SfxTrending,
                AudioTreeChild::SfxAsmr,
                AudioTreeChild::SfxSwooshes,
                AudioTreeChild::SfxVarietyShow,
                AudioTreeChild::SfxVlog,
                AudioTreeChild::SfxComedy,
                AudioTreeChild::SfxGaming,
                AudioTreeChild::SfxMachines,
                AudioTreeChild::SfxDing,
                AudioTreeChild::SfxCartoon,
                AudioTreeChild::SfxCheers,
                AudioTreeChild::SfxFunny,
                AudioTreeChild::SfxTense,
                AudioTreeChild::SfxCity,
                AudioTreeChild::SfxAmbience,
                AudioTreeChild::SfxStings,
            ],
        }
    }
}

/// Sub-category leaf entries inside expandable `AudioTreeGroup` sections (`Yours`, `Generate`, `Music`, `Sound effects`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioTreeChild {
    Favorites,
    BrandMusic,
    AudioGenerator,
    MusicVlog,
    MusicMarketing,
    MusicCute,
    MusicDreamy,
    MusicTravel,
    MusicBeauty,
    MusicFitness,
    MusicParty,
    MusicPhonk,
    MusicHipHop,
    MusicReggaeton,
    MusicEdm,
    MusicDisco,
    MusicAsianMusic,
    MusicPeace,
    MusicAfrobeats,
    MusicBirthday,
    MusicFunk,
    MusicSorrow,
    MusicEpic,
    MusicClassical,
    MusicPiano,
    MusicJazz,
    MusicRomantic,
    MusicRock,
    MusicHealing,
    SfxTrending,
    SfxAsmr,
    SfxSwooshes,
    SfxVarietyShow,
    SfxVlog,
    SfxComedy,
    SfxGaming,
    SfxMachines,
    SfxDing,
    SfxCartoon,
    SfxCheers,
    SfxFunny,
    SfxTense,
    SfxCity,
    SfxAmbience,
    SfxStings,
}

impl AudioTreeChild {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Favorites => "Favorites",
            Self::BrandMusic => "Brand music",
            Self::AudioGenerator => "Audio generator",
            Self::MusicVlog | Self::SfxVlog => "Vlog",
            Self::MusicMarketing => "Marketing",
            Self::MusicCute => "Cute",
            Self::MusicDreamy => "Dreamy",
            Self::MusicTravel => "Travel",
            Self::MusicBeauty => "Beauty",
            Self::MusicFitness => "Fitness",
            Self::MusicParty => "Party",
            Self::MusicPhonk => "Phonk",
            Self::MusicHipHop => "Hip-Hop",
            Self::MusicReggaeton => "Reggaeton",
            Self::MusicEdm => "EDM",
            Self::MusicDisco => "Disco",
            Self::MusicAsianMusic => "Asian Music",
            Self::MusicPeace => "Peace",
            Self::MusicAfrobeats => "Afrobeats",
            Self::MusicBirthday => "Birthday",
            Self::MusicFunk => "Funk",
            Self::MusicSorrow => "Sorrow",
            Self::MusicEpic => "Epic",
            Self::MusicClassical => "Classical",
            Self::MusicPiano => "Piano",
            Self::MusicJazz => "Jazz",
            Self::MusicRomantic => "Romantic",
            Self::MusicRock => "Rock",
            Self::MusicHealing => "Healing",
            Self::SfxTrending => "Trending",
            Self::SfxAsmr => "ASMR",
            Self::SfxSwooshes => "Swooshes",
            Self::SfxVarietyShow => "Variety Show",
            Self::SfxComedy => "Comedy",
            Self::SfxGaming => "Gaming",
            Self::SfxMachines => "Machines",
            Self::SfxDing => "Ding",
            Self::SfxCartoon => "Cartoon",
            Self::SfxCheers => "Cheers",
            Self::SfxFunny => "Funny",
            Self::SfxTense => "Tense",
            Self::SfxCity => "City",
            Self::SfxAmbience => "Ambience",
            Self::SfxStings => "Stings",
        }
    }
}

/// Active selection inside the Editor `Audio` left navigation tree (`f_003.png` default `Music > Vlog`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioTreeSelection {
    Import,
    GroupChild(AudioTreeGroup, AudioTreeChild),
    Copyright,
}

impl Default for AudioTreeSelection {
    fn default() -> Self {
        Self::GroupChild(AudioTreeGroup::Music, AudioTreeChild::MusicVlog)
    }
}

impl AudioTreeSelection {
    #[must_use]
    pub const fn group(self) -> AudioTreeGroup {
        match self {
            Self::Import => AudioTreeGroup::Import,
            Self::GroupChild(group, _) => group,
            Self::Copyright => AudioTreeGroup::Copyright,
        }
    }

    /// Returns `true` for legacy/hidden `Audio` sidebar nodes removed from the active tree
    /// (`Generate` / `Audio generator` and `Yours > Brand music`).
    #[must_use]
    pub const fn is_hidden_in_audio_tree(self) -> bool {
        matches!(
            self,
            Self::GroupChild(AudioTreeGroup::Generate, _)
                | Self::GroupChild(AudioTreeGroup::Yours, AudioTreeChild::BrandMusic)
        )
    }

    #[must_use]
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::Import => "Import",
            Self::GroupChild(_, child) => child.label(),
            Self::Copyright => "Copyright",
        }
    }
}

/// Top-level items inside the CapCut 10.0 `Stickers` left navigation tree (`f_002`..`f_073`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StickerTreeGroup {
    Yours = 0,
    Stickers = 1,
    Shapes = 2,
    Giphy = 3,
}

impl StickerTreeGroup {
    pub const ALL: [Self; 4] = [Self::Yours, Self::Stickers, Self::Shapes, Self::Giphy];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Yours => "Yours",
            Self::Stickers => "Stickers",
            Self::Shapes => "Shapes",
            Self::Giphy => "GIPHY",
        }
    }

    #[must_use]
    pub const fn has_children(self) -> bool {
        !self.children().is_empty()
    }

    /// Returns whether this top-level group stays docked as a sticky bottom bar when `Stickers`
    /// overflows vertically (`Shapes` in CapCut 10.0 left sidebar).
    #[must_use]
    pub const fn is_footer_docked(self) -> bool {
        matches!(self, Self::Shapes)
    }

    /// Returns whether this top-level `Stickers` group starts expanded when opening a new draft.
    #[must_use]
    pub const fn is_initially_expanded(self) -> bool {
        matches!(self, Self::Stickers)
    }

    #[must_use]
    pub const fn children(self) -> &'static [StickerTreeChild] {
        match self {
            Self::Yours => &[StickerTreeChild::Favorites],
            Self::Stickers => &[
                StickerTreeChild::StickersTrending,
                StickerTreeChild::StickersChristmas,
                StickerTreeChild::StickersVisionBoard,
                StickerTreeChild::StickersHaidudu,
                StickerTreeChild::StickersMaltese,
                StickerTreeChild::StickersButterbear,
                StickerTreeChild::StickersAnimalMeme,
                StickerTreeChild::StickersNew,
                StickerTreeChild::StickersClassic,
                StickerTreeChild::StickersSummer,
                StickerTreeChild::StickersIcons,
                StickerTreeChild::StickersCoverUps,
                StickerTreeChild::StickersSymbol,
                StickerTreeChild::StickersBDuck,
                StickerTreeChild::StickersEmoji,
                StickerTreeChild::StickersLove,
                StickerTreeChild::StickersHits,
                StickerTreeChild::StickersBookmark,
                StickerTreeChild::StickersFrame,
                StickerTreeChild::StickersAnimal,
                StickerTreeChild::StickersGaming,
                StickerTreeChild::StickersRibbon,
                StickerTreeChild::StickersMusicFestival,
                StickerTreeChild::StickersVibes,
                StickerTreeChild::StickersAlphabet,
                StickerTreeChild::StickersBubble,
                StickerTreeChild::StickersMemo,
                StickerTreeChild::StickersFood,
                StickerTreeChild::StickersBirthday,
                StickerTreeChild::StickersScroll,
                StickerTreeChild::StickersSoccer,
                StickerTreeChild::StickersSale,
                StickerTreeChild::StickersRobot,
                StickerTreeChild::StickersPixelatedStyle,
                StickerTreeChild::StickersWeather,
            ],
            Self::Shapes => &[],
            Self::Giphy => &[StickerTreeChild::GiphyGifs, StickerTreeChild::GiphyStickers],
        }
    }
}

/// Sub-category leaf entries inside expandable `StickerTreeGroup` sections.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StickerTreeChild {
    Favorites,
    BrandStickers,
    StickersAiGenerated,
    StickersTrending,
    StickersChristmas,
    StickersVisionBoard,
    StickersHaidudu,
    StickersMaltese,
    StickersButterbear,
    StickersAnimalMeme,
    StickersNew,
    StickersClassic,
    StickersSummer,
    StickersIcons,
    StickersCoverUps,
    StickersSymbol,
    StickersBDuck,
    StickersEmoji,
    StickersLove,
    StickersHits,
    StickersBookmark,
    StickersFrame,
    StickersAnimal,
    StickersGaming,
    StickersRibbon,
    StickersMusicFestival,
    StickersVibes,
    StickersAlphabet,
    StickersBubble,
    StickersMemo,
    StickersFood,
    StickersBirthday,
    StickersScroll,
    StickersSoccer,
    StickersSale,
    StickersRobot,
    StickersPixelatedStyle,
    StickersWeather,
    GiphyGifs,
    GiphyStickers,
}

/// Typed category accent motif rendered next to specific CapCut 10.0 `Stickers` tree categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StickerCategoryAccent {
    None,
    NewPill([u8; 3]),
    ChristmasTree([u8; 3]),
    VisionPalette([u8; 3]),
    Dot([u8; 3]),
}

impl StickerTreeChild {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Favorites => "Favorites",
            Self::BrandStickers => "Brand stickers",
            Self::StickersAiGenerated => "AI generated",
            Self::StickersTrending => "Trending",
            Self::StickersChristmas => "Christmas",
            Self::StickersVisionBoard => "Vision Board",
            Self::StickersHaidudu => "Haidudu",
            Self::StickersMaltese => "Maltese",
            Self::StickersButterbear => "Butterbear",
            Self::StickersAnimalMeme => "Animal Meme",
            Self::StickersNew => "NEW",
            Self::StickersClassic => "Classic",
            Self::StickersSummer => "Summer",
            Self::StickersIcons => "Icons",
            Self::StickersCoverUps => "Cover-ups",
            Self::StickersSymbol => "Symbol",
            Self::StickersBDuck => "B.Duck",
            Self::StickersEmoji => "Emoji",
            Self::StickersLove => "Love",
            Self::StickersHits => "Hits",
            Self::StickersBookmark => "Bookmark",
            Self::StickersFrame => "Frame",
            Self::StickersAnimal => "Animal",
            Self::StickersGaming => "Gaming",
            Self::StickersRibbon => "Ribbon",
            Self::StickersMusicFestival => "Music Festival",
            Self::StickersVibes => "Vibes",
            Self::StickersAlphabet => "Alphabet",
            Self::StickersBubble => "Bubble",
            Self::StickersMemo => "Memo",
            Self::StickersFood => "Food",
            Self::StickersBirthday => "Birthday",
            Self::StickersScroll => "Scroll",
            Self::StickersSoccer => "Soccer",
            Self::StickersSale => "Sale",
            Self::StickersRobot => "Robot",
            Self::StickersPixelatedStyle => "Pixelated Style",
            Self::StickersWeather => "Weather",
            Self::GiphyGifs => "GIFs",
            Self::GiphyStickers => "Stickers",
        }
    }

    /// Optional CapCut category accent badge (`("NEW", rgb)` or crisp themed color dot).
    #[must_use]
    pub const fn category_accent_rgb(self) -> Option<[u8; 3]> {
        match self {
            Self::StickersChristmas => Some([72, 198, 92]),
            Self::StickersVisionBoard => Some([232, 118, 152]),
            Self::StickersAnimalMeme => Some([244, 166, 72]),
            Self::StickersNew => Some([0, 196, 224]),
            Self::StickersClassic => Some([216, 216, 224]),
            Self::StickersSummer => Some([246, 98, 92]),
            Self::StickersIcons => Some([108, 164, 244]),
            Self::StickersCoverUps => Some([236, 134, 62]),
            Self::StickersLove => Some([242, 102, 156]),
            Self::StickersHits => Some([248, 128, 56]),
            Self::StickersGaming => Some([144, 118, 240]),
            Self::StickersRibbon => Some([242, 84, 114]),
            Self::StickersBirthday => Some([246, 194, 84]),
            Self::StickersPixelatedStyle => Some([162, 118, 244]),
            Self::StickersWeather => Some([244, 202, 82]),
            _ => None,
        }
    }

    /// Rich typed CapCut category accent badge (`NEW` pill, `Christmas` tree, `Vision Board` palette, or themed dot).
    #[must_use]
    pub const fn category_accent(self) -> StickerCategoryAccent {
        match (self, self.category_accent_rgb()) {
            (Self::StickersNew, Some(rgb)) => StickerCategoryAccent::NewPill(rgb),
            (Self::StickersChristmas, Some(rgb)) => StickerCategoryAccent::ChristmasTree(rgb),
            (Self::StickersVisionBoard, Some(rgb)) => StickerCategoryAccent::VisionPalette(rgb),
            (_, Some(rgb)) => StickerCategoryAccent::Dot(rgb),
            (_, None) => StickerCategoryAccent::None,
        }
    }

    /// Exact CapCut `10.2.0.4372` `rp.db` (`4952857189624A7B67341B4DE51BAD3E`) numeric category ID
    /// for every `Stickers` category row.
    #[must_use]
    pub const fn capcut_category_id(self) -> Option<&'static str> {
        match self {
            Self::StickersTrending => Some("1212"),
            Self::StickersChristmas => Some("1229"),
            Self::StickersVisionBoard => Some("2037716230"),
            Self::StickersHaidudu => Some("2037716953"),
            Self::StickersMaltese => Some("2037716442"),
            Self::StickersButterbear => Some("2037715946"),
            Self::StickersAnimalMeme => Some("2037714258"),
            Self::StickersNew => Some("2037714270"),
            Self::StickersClassic => Some("2037714280"),
            Self::StickersSummer => Some("2037714290"),
            Self::StickersIcons => Some("2037714303"),
            Self::StickersCoverUps => Some("2037714315"),
            Self::StickersSymbol => Some("2037714327"),
            Self::StickersBDuck => Some("2037713734"),
            Self::StickersEmoji => Some("2037714340"),
            Self::StickersLove => Some("2037714350"),
            Self::StickersHits => Some("2037714364"),
            Self::StickersBookmark => Some("2037714375"),
            Self::StickersFrame => Some("2037714385"),
            Self::StickersAnimal => Some("2037714396"),
            Self::StickersGaming => Some("2037714408"),
            Self::StickersRibbon => Some("2037714419"),
            Self::StickersMusicFestival => Some("2037714431"),
            Self::StickersVibes => Some("2037714443"),
            Self::StickersAlphabet => Some("2037714465"),
            Self::StickersBubble => Some("2037714475"),
            Self::StickersMemo => Some("2037714499"),
            Self::StickersFood => Some("2037714512"),
            Self::StickersBirthday => Some("2037714521"),
            Self::StickersScroll => Some("2037714532"),
            Self::StickersSoccer => Some("2037714545"),
            Self::StickersSale => Some("2037714555"),
            Self::StickersRobot => Some("2037714569"),
            Self::StickersPixelatedStyle => Some("2037714579"),
            Self::StickersWeather => Some("2037714606"),
            _ => None,
        }
    }
}

/// Active selection inside the Editor `Stickers` left navigation tree (`f_002` default `Stickers > Trending`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StickerTreeSelection {
    GroupChild(StickerTreeGroup, StickerTreeChild),
    Shapes,
}

impl Default for StickerTreeSelection {
    fn default() -> Self {
        Self::GroupChild(StickerTreeGroup::Stickers, StickerTreeChild::StickersTrending)
    }
}

impl StickerTreeSelection {
    #[must_use]
    pub const fn group(self) -> StickerTreeGroup {
        match self {
            Self::GroupChild(group, _) => group,
            Self::Shapes => StickerTreeGroup::Shapes,
        }
    }

    /// Returns `true` for legacy/hidden `Stickers` sidebar nodes removed from the active tree
    /// (`Yours > Brand stickers` and `Stickers > AI generated`).
    #[must_use]
    pub const fn is_hidden_in_sticker_tree(self) -> bool {
        matches!(
            self,
            Self::GroupChild(StickerTreeGroup::Yours, StickerTreeChild::BrandStickers)
                | Self::GroupChild(
                    StickerTreeGroup::Stickers,
                    StickerTreeChild::StickersAiGenerated
                )
        )
    }

    #[must_use]
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::GroupChild(_, child) => child.label(),
            Self::Shapes => "Shapes",
        }
    }
}

/// Visual layout and color constants matching CapCut `10.2.0.4372`'s `Stickers` tab
/// (`StickerInspector.qml`, `SingleCategoryPanel.qml`, `FundamentalShapeGridView.qml`, `en.po`).
pub struct StickerPanelMetrics;

impl StickerPanelMetrics {
    pub const CARD_TILE_RGB: [u8; 3] = [0x2D, 0x2D, 0x31];
    pub const CARD_MIN_SIZE: f32 = 68.0;
    pub const CARD_MAX_SIZE: f32 = 108.0;
    pub const CARD_GAP: f32 = 10.0;
    pub const CARD_CORNER_RADIUS: u8 = 8;
    pub const CARD_ART_INSET: f32 = 6.0;
    pub const TREE_TOP_PADDING: f32 = 15.0;
    pub const TREE_ROW_PITCH: f32 = 32.0;
    pub const TREE_DEFAULT_WIDTH: f32 = 120.0;
    pub const TREE_MIN_WIDTH: f32 = 96.0;
    pub const TREE_MAX_WIDTH: f32 = 232.0;
    pub const PANEL_TOP_PADDING: f32 = 15.0;
    pub const SEARCH_BOX_HEIGHT: f32 = 24.0;
    pub const STICKER_CARD_SIZE: f32 = 89.0;
    pub const SHAPE_CARD_SIZE: f32 = 86.0;
    pub const SHAPE_COL_SPACING: f32 = 16.0;
    pub const SHAPE_ROW_SPACING: f32 = 30.0;
    pub const SEARCH_PLACEHOLDER: &'static str = "Search for stickers";
    pub const GIPHY_SEARCH_PLACEHOLDER: &'static str = "Search GIPHY";
    pub const EMPTY_NO_CONTENT: &'static str = "No content";
}

/// Top-level collapsible sections inside the CapCut 10.0 Editor `Effects` left navigation tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EffectsTreeGroup {
    Favorites,
    VideoEffects,
    BodyEffects,
}

/// Leaf categories nested under `EffectsTreeGroup::VideoEffects` and `EffectsTreeGroup::BodyEffects`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EffectsTreeChild {
    VideoTrending,
    VideoNewYear,
    VideoHaidudu,
    VideoMaltese,
    VideoButterbear,
    VideoClassic,
    VideoMagicCutout,
    VideoNew,
    VideoHits,
    VideoBDuck,
    VideoIntroAndOutro,
    VideoWildPics,
    VideoParty,
    VideoMotion,
    VideoMotionDynamic,
    Video3d,
    VideoLight,
    VideoRetro,
    VideoGlitch,
    VideoDistortion,
    VideoDecor,
    VideoPet,
    VideoScreen,
    VideoSparkle,
    VideoTexture,
    VideoComics,
    VideoSplit,
    VideoGraffiti,
    VideoCelebrate,
    BodyTrending,
    BodyPro,
    BodyHits,
    BodyClone,
    BodyGlowingLines,
    BodyStroke,
    BodyHallucination,
    BodySuperpowers,
    BodyRole,
    BodyMood,
    BodyPortrait,
    BodyMask,
    BodySelfie,
    BodyDark,
    BodyFunnyFaces,
    BodyBackground,
    BodyImage,
}

impl EffectsTreeGroup {
    pub const ALL: &'static [Self] = &[Self::Favorites, Self::VideoEffects, Self::BodyEffects];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Favorites => "Favorites",
            Self::VideoEffects => "Video effects",
            Self::BodyEffects => "Body effects",
        }
    }

    #[must_use]
    pub const fn has_children(self) -> bool {
        !self.children().is_empty()
    }

    #[must_use]
    pub const fn children(self) -> &'static [EffectsTreeChild] {
        match self {
            Self::Favorites => &[],
            Self::VideoEffects => &[
                EffectsTreeChild::VideoTrending,
                EffectsTreeChild::VideoNewYear,
                EffectsTreeChild::VideoHaidudu,
                EffectsTreeChild::VideoMaltese,
                EffectsTreeChild::VideoButterbear,
                EffectsTreeChild::VideoClassic,
                EffectsTreeChild::VideoMagicCutout,
                EffectsTreeChild::VideoNew,
                EffectsTreeChild::VideoHits,
                EffectsTreeChild::VideoIntroAndOutro,
                EffectsTreeChild::VideoWildPics,
                EffectsTreeChild::VideoParty,
                EffectsTreeChild::VideoMotion,
                EffectsTreeChild::VideoMotionDynamic,
                EffectsTreeChild::Video3d,
                EffectsTreeChild::VideoLight,
                EffectsTreeChild::VideoRetro,
                EffectsTreeChild::VideoGlitch,
                EffectsTreeChild::VideoDistortion,
                EffectsTreeChild::VideoDecor,
                EffectsTreeChild::VideoPet,
                EffectsTreeChild::VideoScreen,
                EffectsTreeChild::VideoSparkle,
                EffectsTreeChild::VideoTexture,
                EffectsTreeChild::VideoComics,
                EffectsTreeChild::VideoSplit,
                EffectsTreeChild::VideoGraffiti,
                EffectsTreeChild::VideoCelebrate,
            ],
            Self::BodyEffects => &[
                EffectsTreeChild::BodyTrending,
                EffectsTreeChild::BodyPro,
                EffectsTreeChild::BodyHits,
                EffectsTreeChild::BodyClone,
                EffectsTreeChild::BodyGlowingLines,
                EffectsTreeChild::BodyStroke,
                EffectsTreeChild::BodyHallucination,
                EffectsTreeChild::BodySuperpowers,
                EffectsTreeChild::BodyRole,
                EffectsTreeChild::BodyMood,
                EffectsTreeChild::BodyPortrait,
                EffectsTreeChild::BodyMask,
                EffectsTreeChild::BodySelfie,
                EffectsTreeChild::BodyDark,
                EffectsTreeChild::BodyFunnyFaces,
                EffectsTreeChild::BodyBackground,
                EffectsTreeChild::BodyImage,
            ],
        }
    }

    #[must_use]
    pub const fn default_child(self) -> Option<EffectsTreeChild> {
        let kids = self.children();
        if kids.is_empty() {
            None
        } else {
            Some(kids[0])
        }
    }
}

impl EffectsTreeChild {
    #[must_use]
    pub const fn group(self) -> EffectsTreeGroup {
        match self {
            Self::VideoTrending
            | Self::VideoNewYear
            | Self::VideoHaidudu
            | Self::VideoMaltese
            | Self::VideoButterbear
            | Self::VideoClassic
            | Self::VideoMagicCutout
            | Self::VideoNew
            | Self::VideoHits
            | Self::VideoBDuck
            | Self::VideoIntroAndOutro
            | Self::VideoWildPics
            | Self::VideoParty
            | Self::VideoMotion
            | Self::VideoMotionDynamic
            | Self::Video3d
            | Self::VideoLight
            | Self::VideoRetro
            | Self::VideoGlitch
            | Self::VideoDistortion
            | Self::VideoDecor
            | Self::VideoPet
            | Self::VideoScreen
            | Self::VideoSparkle
            | Self::VideoTexture
            | Self::VideoComics
            | Self::VideoSplit
            | Self::VideoGraffiti
            | Self::VideoCelebrate => EffectsTreeGroup::VideoEffects,
            Self::BodyTrending
            | Self::BodyPro
            | Self::BodyHits
            | Self::BodyClone
            | Self::BodyGlowingLines
            | Self::BodyStroke
            | Self::BodyHallucination
            | Self::BodySuperpowers
            | Self::BodyRole
            | Self::BodyMood
            | Self::BodyPortrait
            | Self::BodyMask
            | Self::BodySelfie
            | Self::BodyDark
            | Self::BodyFunnyFaces
            | Self::BodyBackground
            | Self::BodyImage => EffectsTreeGroup::BodyEffects,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::VideoTrending | Self::BodyTrending => "Trending",
            Self::VideoNewYear => "New Year",
            Self::VideoHaidudu => "Haidudu",
            Self::VideoMaltese => "Maltese",
            Self::VideoButterbear => "Butterbear",
            Self::VideoClassic => "Classic",
            Self::VideoMagicCutout => "Magic cutout",
            Self::VideoNew => "NEW",
            Self::VideoHits | Self::BodyHits => "Hits",
            Self::VideoBDuck => "B.Duck",
            Self::VideoIntroAndOutro => "Intro & Outro",
            Self::VideoWildPics => "Wild Pics",
            Self::VideoParty => "Party",
            Self::VideoMotion | Self::VideoMotionDynamic => "Motion",
            Self::Video3d => "3D",
            Self::VideoLight => "Light",
            Self::VideoRetro => "Retro",
            Self::VideoGlitch => "Glitch",
            Self::VideoDistortion => "Distortion",
            Self::VideoDecor => "Decor",
            Self::VideoPet => "Pet",
            Self::VideoScreen => "Screen",
            Self::VideoSparkle => "Sparkle",
            Self::VideoTexture => "Texture",
            Self::VideoComics => "Comics",
            Self::VideoSplit => "Split",
            Self::VideoGraffiti => "Graffiti",
            Self::VideoCelebrate => "Celebrate",
            Self::BodyPro => "Pro",
            Self::BodyClone => "Clone",
            Self::BodyGlowingLines => "Glowing lines",
            Self::BodyStroke => "Stroke",
            Self::BodyHallucination => "Hallucination",
            Self::BodySuperpowers => "Superpowers",
            Self::BodyRole => "Role",
            Self::BodyMood => "Mood",
            Self::BodyPortrait => "Portrait",
            Self::BodyMask => "Mask",
            Self::BodySelfie => "Selfie",
            Self::BodyDark => "Dark",
            Self::BodyFunnyFaces => "Funny faces",
            Self::BodyBackground => "Background",
            Self::BodyImage => "Image",
        }
    }

    /// Optional CapCut sidebar accent color (`New Year`, `Magic cutout`, `Pro`).
    #[must_use]
    pub const fn category_accent_rgb(self) -> Option<[u8; 3]> {
        match self {
            Self::VideoNewYear => Some([192, 114, 246]),
            Self::VideoMagicCutout => Some([246, 198, 72]),
            Self::BodyPro => Some([168, 116, 244]),
            _ => None,
        }
    }

    /// CapCut 10.0 left-tree sidebar icon glyph matching desktop visual assets.
    #[must_use]
    pub const fn category_accent(self) -> EffectsCategoryAccent {
        match self {
            Self::VideoNewYear => EffectsCategoryAccent::FireworksSuffix,
            Self::VideoMagicCutout => EffectsCategoryAccent::SparklePrefix,
            Self::BodyPro => EffectsCategoryAccent::ProGemSuffix,
            _ => EffectsCategoryAccent::None,
        }
    }

    /// Exact CapCut `10.2.0.4372` `rp.db` category ID for `Video effects`
    /// (`75BBAA0533E29226C4F3DEEB49B320D9`, `effect_type = 7`) and `Body effects`
    /// (`95B371032432AB21FC6B5E1E59B181EA`, `effect_type = 8`).
    #[must_use]
    pub const fn capcut_category_id(self) -> Option<&'static str> {
        match self {
            Self::VideoTrending => Some("27296"),
            Self::VideoNewYear => Some("27319"),
            Self::VideoHaidudu => Some("2037716955"),
            Self::VideoMaltese => Some("2037715933"),
            Self::VideoButterbear => Some("2037715935"),
            Self::VideoClassic => Some("2037709424"),
            Self::VideoMagicCutout => Some("2037711169"),
            Self::VideoNew => Some("2037707602"),
            Self::VideoHits => Some("2037708108"),
            Self::VideoBDuck => None,
            Self::VideoIntroAndOutro => Some("27297"),
            Self::VideoWildPics => Some("2037709634"),
            Self::VideoParty => Some("27299"),
            Self::VideoMotion => Some("1081081785"),
            Self::VideoMotionDynamic => Some("27298"),
            Self::Video3d => Some("2037710254"),
            Self::VideoLight => Some("27311"),
            Self::VideoRetro => Some("27302"),
            Self::VideoGlitch => Some("27304"),
            Self::VideoDistortion => Some("27301"),
            Self::VideoDecor => Some("27309"),
            Self::VideoPet => Some("2037710608"),
            Self::VideoScreen => Some("27303"),
            Self::VideoSparkle => Some("27300"),
            Self::VideoTexture => Some("27318"),
            Self::VideoComics => Some("27314"),
            Self::VideoSplit => Some("27315"),
            Self::VideoGraffiti => Some("40480"),
            Self::VideoCelebrate => Some("22255"),
            Self::BodyTrending => Some("27343"),
            Self::BodyPro => Some("32425"),
            Self::BodyHits => Some("2037708427"),
            Self::BodyClone => Some("27970"),
            Self::BodyGlowingLines => Some("27347"),
            Self::BodyStroke => Some("27346"),
            Self::BodyHallucination => Some("28219"),
            Self::BodySuperpowers => Some("27345"),
            Self::BodyRole => Some("28402"),
            Self::BodyMood => Some("27352"),
            Self::BodyPortrait => Some("1081081801"),
            Self::BodyMask => Some("27349"),
            Self::BodySelfie => Some("27344"),
            Self::BodyDark => Some("27348"),
            Self::BodyFunnyFaces => Some("27350"),
            Self::BodyBackground => Some("27351"),
            Self::BodyImage => Some("19896"),
        }
    }
}

/// Decorative sidebar glyph shown beside accented `Effects` categories in CapCut 10.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EffectsCategoryAccent {
    None,
    FireworksSuffix,
    SparklePrefix,
    ProGemSuffix,
}

/// CapCut `10.2.0.4372` Panel 1 `Effects` geometry, copy, and card grid constants
/// (`EffectInspector.qml`, `OnlineEffectItemView.qml`, `SingleCategoryPanel.qml`, `en.po`).
pub struct EffectPanelMetrics;

impl EffectPanelMetrics {
    pub const TREE_TOP_PADDING: f32 = 15.0;
    pub const TREE_ROW_PITCH: f32 = 32.0;
    pub const TREE_ROW_HEIGHT: f32 = 24.0;
    pub const TREE_FONT_SIZE: f32 = 11.5;
    pub const TREE_SCROLL_FADE_HEIGHT: f32 = 18.0;
    pub const TREE_DEFAULT_WIDTH: f32 = 120.0;
    pub const TREE_MIN_WIDTH: f32 = 96.0;
    pub const TREE_MAX_WIDTH: f32 = 232.0;
    pub const PANEL_TOP_PADDING: f32 = 15.0;
    pub const SEARCH_BOX_HEIGHT: f32 = 24.0;
    pub const GRID_TOP_SPACING: f32 = 8.0;
    pub const CARD_GRID_RIGHT_GAP: f32 = 40.0;
    pub const CARD_MIN_SIZE: f32 = 68.0;
    pub const CARD_MAX_SIZE: f32 = 108.0;
    pub const CARD_GAP: f32 = 10.0;
    pub const GRID_ALIGNED_GAP: f32 = 14.0;
    pub const CARD_HEIGHT_RATIO: f32 = 1.05;
    pub const CARD_CORNER_RADIUS: u8 = 7;
    pub const CARD_TITLE_TOP_GAP: f32 = 4.0;
    pub const CARD_TITLE_HEIGHT: f32 = 20.0;
    pub const CARD_CAPTION_FONT_SIZE: f32 = 12.0;
    pub const CARD_ROW_SPACING: f32 = 6.0;
    pub const SEARCH_PLACEHOLDER: &'static str = "Search for effects";
    pub const EMPTY_NO_RESULTS: &'static str = "No results found";
    pub const NO_MORE_RESULTS: &'static str = "No more results";
}

/// Active selection inside the CapCut 10.0 Editor `Effects` left navigation tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectsTreeSelection {
    Favorites,
    GroupChild(EffectsTreeGroup, EffectsTreeChild),
}

impl Default for EffectsTreeSelection {
    fn default() -> Self {
        Self::GroupChild(EffectsTreeGroup::VideoEffects, EffectsTreeChild::VideoTrending)
    }
}

impl EffectsTreeSelection {
    #[must_use]
    pub const fn group(self) -> EffectsTreeGroup {
        match self {
            Self::Favorites => EffectsTreeGroup::Favorites,
            Self::GroupChild(group, _) => group,
        }
    }

    #[must_use]
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::Favorites => "Favorites",
            Self::GroupChild(_, child) => child.label(),
        }
    }
}

/// Top-level collapsible sections inside the CapCut 10.0 Editor `Transitions` left navigation tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransitionTreeGroup {
    Favorites,
    Transitions,
}

/// Leaf categories nested under `TransitionTreeGroup::Transitions` matching CapCut `10.2.0.4372`
/// (`rp.db` panel `A0D411A71B810FC490D5BC159A9E244E`, `effect_type = 19`, 18 active categories).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransitionTreeChild {
    Trending,
    NewYear,
    Haidudu,
    Maltese,
    Butterbear,
    Classic,
    New,
    Hits,
    BDuck,
    Overlay,
    Light,
    Camera,
    D3,
    Blur,
    Basic,
    Slide,
    Glitch,
    Distortion,
    Mask,
}

impl TransitionTreeGroup {
    pub const ALL: &'static [Self] = &[Self::Favorites, Self::Transitions];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Favorites => "Favorites",
            Self::Transitions => "Transitions",
        }
    }

    #[must_use]
    pub const fn has_children(self) -> bool {
        !self.children().is_empty()
    }

    #[must_use]
    pub const fn children(self) -> &'static [TransitionTreeChild] {
        match self {
            Self::Favorites => &[],
            Self::Transitions => &[
                TransitionTreeChild::Trending,
                TransitionTreeChild::NewYear,
                TransitionTreeChild::Haidudu,
                TransitionTreeChild::Maltese,
                TransitionTreeChild::Butterbear,
                TransitionTreeChild::Classic,
                TransitionTreeChild::New,
                TransitionTreeChild::Hits,
                TransitionTreeChild::Overlay,
                TransitionTreeChild::Light,
                TransitionTreeChild::Camera,
                TransitionTreeChild::D3,
                TransitionTreeChild::Blur,
                TransitionTreeChild::Basic,
                TransitionTreeChild::Slide,
                TransitionTreeChild::Glitch,
                TransitionTreeChild::Distortion,
                TransitionTreeChild::Mask,
            ],
        }
    }
}

impl TransitionTreeChild {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Trending => "Trending",
            Self::NewYear => "New Year",
            Self::Haidudu => "Haidudu",
            Self::Maltese => "Maltese",
            Self::Butterbear => "Butterbear",
            Self::Classic => "Classic",
            Self::New => "NEW",
            Self::Hits => "Hits",
            Self::BDuck => "B.Duck",
            Self::Overlay => "Overlay",
            Self::Light => "Light",
            Self::Camera => "Camera",
            Self::D3 => "3D",
            Self::Blur => "Blur",
            Self::Basic => "Basic",
            Self::Slide => "Slide",
            Self::Glitch => "Glitch",
            Self::Distortion => "Distortion",
            Self::Mask => "Mask",
        }
    }

    /// CapCut Desktop `10.2.0.4372` `rp.db` category ID for panel `A0D411A71B810FC490D5BC159A9E244E`
    /// (`effect_type = 19`). Returns `None` for legacy categories retired in 10.2 (`BDuck`).
    #[must_use]
    pub const fn capcut_category_id(self) -> Option<&'static str> {
        match self {
            Self::Trending => Some("25835"),
            Self::NewYear => Some("2037709488"),
            Self::Haidudu => Some("2037716956"),
            Self::Maltese => Some("2037715938"),
            Self::Butterbear => Some("2037715940"),
            Self::Classic => Some("2037709433"),
            Self::New => Some("2037707626"),
            Self::Hits => Some("2037708126"),
            Self::BDuck => None,
            Self::Overlay => Some("25836"),
            Self::Light => Some("25839"),
            Self::Camera => Some("25837"),
            Self::D3 => Some("2037710488"),
            Self::Blur => Some("25838"),
            Self::Basic => Some("25840"),
            Self::Slide => Some("25844"),
            Self::Glitch => Some("25842"),
            Self::Distortion => Some("25843"),
            Self::Mask => Some("25845"),
        }
    }

    /// Optional CapCut sidebar accent color (`New Year` fireworks, `NEW` cyan badge).
    #[must_use]
    pub const fn category_accent_rgb(self) -> Option<[u8; 3]> {
        match self {
            Self::NewYear => Some([192, 114, 246]),
            Self::New => Some([0, 196, 224]),
            _ => None,
        }
    }
}

/// CapCut `10.2.0.4372` Panel 1 `Transitions` geometry, copy, and card grid constants
/// (`NewTransitionInspector2.qml`, `OnlineEffectItemView.qml`, `FourthCategoryTabPanel.qml`, `en.po`).
pub struct TransitionPanelMetrics;

impl TransitionPanelMetrics {
    pub const TREE_TOP_PADDING: f32 = 15.0;
    pub const TREE_ROW_PITCH: f32 = 32.0;
    pub const TREE_ROW_HEIGHT: f32 = 24.0;
    pub const TREE_FONT_SIZE: f32 = 11.5;
    pub const TREE_SCROLL_FADE_HEIGHT: f32 = 18.0;
    pub const TREE_DEFAULT_WIDTH: f32 = 120.0;
    pub const TREE_MIN_WIDTH: f32 = 96.0;
    pub const TREE_MAX_WIDTH: f32 = 232.0;
    pub const SEARCH_BOX_HEIGHT: f32 = 24.0;
    pub const CARD_MIN_SIZE: f32 = 68.0;
    pub const CARD_MAX_SIZE: f32 = 96.0;
    pub const CARD_GAP: f32 = 10.0;
    pub const CARD_CORNER_RADIUS: u8 = 8;
    pub const CARD_TITLE_TOP_GAP: f32 = 3.0;
    pub const CARD_TITLE_HEIGHT: f32 = 20.0;
    pub const CARD_CAPTION_FONT_SIZE: f32 = 10.5;
    pub const SEARCH_PLACEHOLDER: &'static str = "Search for transitions";
    pub const EMPTY_NO_RESULTS: &'static str = "No results found";
    pub const NO_MORE_RESULTS: &'static str = "No more results";
}

/// Active selection inside the CapCut 10.0 Editor `Transitions` left navigation tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionTreeSelection {
    Favorites,
    Category(TransitionTreeChild),
}

impl Default for TransitionTreeSelection {
    fn default() -> Self {
        Self::Category(TransitionTreeChild::Trending)
    }
}

impl TransitionTreeSelection {
    #[must_use]
    pub const fn group(self) -> TransitionTreeGroup {
        match self {
            Self::Favorites => TransitionTreeGroup::Favorites,
            Self::Category(_) => TransitionTreeGroup::Transitions,
        }
    }

    #[must_use]
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::Favorites => "Favorites",
            Self::Category(child) => child.label(),
        }
    }
}

/// Top-level collapsible sections inside the CapCut 10.0 Editor `Filters` left navigation tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FilterTreeGroup {
    Favorites,
    Filters,
}

/// Leaf categories nested under `FilterTreeGroup::Filters` matching `vid_351` (32 categories).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FilterTreeChild {
    Featured,
    Christmas,
    NewYear,
    New,
    Hits,
    Life,
    Landscape,
    Portrait,
    WinterDay,
    Mono,
    Movies,
    Retro,
    Tools,
    Alternative,
    Night,
    CoolFilter,
    WarmFilter,
    Food,
    PhotoBooth,
    Ccd,
    Pet,
    Natural,
    Creamy,
    Digital,
    Mobile,
    Film,
    Sundown,
    Beach,
    Action,
    Early2000s,
    Finish,
    Flash,
}

impl FilterTreeGroup {
    pub const ALL: &'static [Self] = &[Self::Favorites, Self::Filters];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Favorites => "Favorites",
            Self::Filters => "Filters",
        }
    }

    #[must_use]
    pub const fn has_children(self) -> bool {
        !self.children().is_empty()
    }

    #[must_use]
    pub const fn children(self) -> &'static [FilterTreeChild] {
        match self {
            Self::Favorites => &[],
            Self::Filters => &[
                FilterTreeChild::Featured,
                FilterTreeChild::Christmas,
                FilterTreeChild::NewYear,
                FilterTreeChild::New,
                FilterTreeChild::Hits,
                FilterTreeChild::Life,
                FilterTreeChild::Landscape,
                FilterTreeChild::Portrait,
                FilterTreeChild::WinterDay,
                FilterTreeChild::Mono,
                FilterTreeChild::Movies,
                FilterTreeChild::Retro,
                FilterTreeChild::Tools,
                FilterTreeChild::Alternative,
                FilterTreeChild::Night,
                FilterTreeChild::CoolFilter,
                FilterTreeChild::WarmFilter,
                FilterTreeChild::Food,
                FilterTreeChild::PhotoBooth,
                FilterTreeChild::Ccd,
                FilterTreeChild::Pet,
                FilterTreeChild::Natural,
                FilterTreeChild::Creamy,
                FilterTreeChild::Digital,
                FilterTreeChild::Mobile,
                FilterTreeChild::Film,
                FilterTreeChild::Sundown,
                FilterTreeChild::Beach,
                FilterTreeChild::Action,
                FilterTreeChild::Early2000s,
                FilterTreeChild::Finish,
                FilterTreeChild::Flash,
            ],
        }
    }
}

impl FilterTreeChild {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Featured => "Featured",
            Self::Christmas => "Christmas",
            Self::NewYear => "New Year",
            Self::New => "NEW",
            Self::Hits => "Hits",
            Self::Life => "Life",
            Self::Landscape => "Landscape",
            Self::Portrait => "Portrait",
            Self::WinterDay => "Winter Day",
            Self::Mono => "Mono",
            Self::Movies => "Movies",
            Self::Retro => "Retro",
            Self::Tools => "Tools",
            Self::Alternative => "Alternative",
            Self::Night => "Night",
            Self::CoolFilter => "Cool Filter",
            Self::WarmFilter => "Warm Filter",
            Self::Food => "Food",
            Self::PhotoBooth => "Photo Booth",
            Self::Ccd => "CCD",
            Self::Pet => "Pet",
            Self::Natural => "Natural",
            Self::Creamy => "Creamy",
            Self::Digital => "Digital",
            Self::Mobile => "Mobile",
            Self::Film => "Film",
            Self::Sundown => "Sundown",
            Self::Beach => "Beach",
            Self::Action => "Action",
            Self::Early2000s => "Early 2000s",
            Self::Finish => "Finish",
            Self::Flash => "Flash",
        }
    }

    /// CapCut Desktop `10.2.0.4372` `rp.db` category ID for `Filters` (`effect_type = 12`,
    /// panel `45B891A3220496BC593322B95BFC197D`, 32 active categories).
    #[must_use]
    pub const fn capcut_category_id(self) -> &'static str {
        match self {
            Self::Featured => "25516",
            Self::Christmas => "39696",
            Self::NewYear => "2037709563",
            Self::New => "2037707642",
            Self::Hits => "2037708132",
            Self::Life => "18578",
            Self::Landscape => "18581",
            Self::Portrait => "27250",
            Self::WinterDay => "2037716488",
            Self::Mono => "18583",
            Self::Movies => "18580",
            Self::Retro => "18582",
            Self::Tools => "2037713218",
            Self::Alternative => "18584",
            Self::Night => "25555",
            Self::CoolFilter => "33162",
            Self::WarmFilter => "33161",
            Self::Food => "18579",
            Self::PhotoBooth => "2037709146",
            Self::Ccd => "2037712187",
            Self::Pet => "2037709472",
            Self::Natural => "2037713228",
            Self::Creamy => "2037713238",
            Self::Digital => "2037713250",
            Self::Mobile => "2037713261",
            Self::Film => "2037713272",
            Self::Sundown => "2037713281",
            Self::Beach => "2037713294",
            Self::Action => "2037713306",
            Self::Early2000s => "2037713318",
            Self::Finish => "2037713330",
            Self::Flash => "2037713344",
        }
    }

    /// Optional CapCut sidebar accent color (`Christmas`, `New Year`).
    #[must_use]
    pub const fn category_accent_rgb(self) -> Option<[u8; 3]> {
        match self {
            Self::Christmas => Some([72, 198, 92]),
            Self::NewYear => Some([232, 152, 84]),
            _ => None,
        }
    }

    /// CapCut 10.0 left-tree sidebar icon glyph matching desktop visual assets.
    #[must_use]
    pub const fn category_accent(self) -> FilterCategoryAccent {
        match self {
            Self::Christmas => FilterCategoryAccent::ChristmasTree,
            Self::NewYear => FilterCategoryAccent::Fireworks,
            _ => FilterCategoryAccent::None,
        }
    }
}

/// Decorative sidebar suffix icon shown beside accented `Filters` categories in CapCut 10.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FilterCategoryAccent {
    None,
    ChristmasTree,
    Fireworks,
}

/// CapCut `10.2.0.4372` Panel 1 `Filters` geometry, copy, and card grid constants
/// (`NewFilterInspector.qml`, `OnlineEffectItemView.qml`, `FourthCategoryTabPanel.qml`, `en.po`).
pub struct FilterPanelMetrics;

impl FilterPanelMetrics {
    pub const TREE_TOP_PADDING: f32 = 15.0;
    pub const TREE_ROW_PITCH: f32 = 32.0;
    pub const TREE_ROW_HEIGHT: f32 = 24.0;
    pub const TREE_FONT_SIZE: f32 = 11.5;
    pub const TREE_PILL_GAP_EXTRA: f32 = 4.0;
    pub const TREE_DEFAULT_WIDTH: f32 = 120.0;
    pub const TREE_MIN_WIDTH: f32 = 96.0;
    pub const TREE_MAX_WIDTH: f32 = 232.0;
    pub const PANEL_TOP_PADDING: f32 = 15.0;
    pub const SEARCH_BOX_HEIGHT: f32 = 24.0;
    pub const CARD_GRID_RIGHT_GAP: f32 = 44.0;
    pub const GRID_TOP_SPACING: f32 = 8.0;
    pub const CARD_MIN_SIZE: f32 = 68.0;
    pub const CARD_MAX_SIZE: f32 = 108.0;
    pub const CARD_GAP: f32 = 10.0;
    pub const GRID_ALIGNED_GAP: f32 = 12.0;
    pub const CARD_HEIGHT_RATIO: f32 = 0.98;
    pub const CARD_CORNER_RADIUS: u8 = 7;
    pub const CARD_TITLE_TOP_GAP: f32 = 4.0;
    pub const CARD_TITLE_HEIGHT: f32 = 20.0;
    pub const CARD_CAPTION_FONT_SIZE: f32 = 12.0;
    pub const CARD_ROW_SPACING: f32 = 6.0;
    pub const SEARCH_PLACEHOLDER: &'static str = "Search for filters";
    pub const EMPTY_NO_RESULTS: &'static str = "No results found";
    pub const NO_MORE_RESULTS: &'static str = "No more results";
}

/// Active selection inside the CapCut 10.0 Editor `Filters` left navigation tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterTreeSelection {
    Favorites,
    Category(FilterTreeChild),
}

impl Default for FilterTreeSelection {
    fn default() -> Self {
        Self::Category(FilterTreeChild::Featured)
    }
}

impl FilterTreeSelection {
    #[must_use]
    pub const fn group(self) -> FilterTreeGroup {
        match self {
            Self::Favorites => FilterTreeGroup::Favorites,
            Self::Category(_) => FilterTreeGroup::Filters,
        }
    }

    #[must_use]
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::Favorites => "Favorites",
            Self::Category(child) => child.label(),
        }
    }
}

/// Top-level collapsible groups inside the CapCut 10.0 `Templates` tab left tree
/// (`Yours`, `Templates`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateTreeGroup {
    Yours,
    Templates,
}

impl TemplateTreeGroup {
    pub const ALL: [Self; 2] = [Self::Yours, Self::Templates];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Yours => "Yours",
            Self::Templates => "Templates",
        }
    }

    #[must_use]
    pub const fn has_children(self) -> bool {
        matches!(self, Self::Templates)
    }

    #[must_use]
    pub const fn children(self) -> &'static [TemplateTreeChild] {
        match self {
            Self::Yours => &[],
            Self::Templates => TemplateTreeChild::ALL,
        }
    }
}

/// Leaf subcategories inside the `Templates` tree matching CapCut 10.0 desktop sidebar order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TemplateTreeChild {
    ForYou,
    Spark,
    Seedance2,
    Selfie,
    KehidupanSehariHari,
    Travel,
    LirikIrama,
    Pro,
    Velocity,
    Pasangan,
    Teman,
    Keluarga,
    Bayi,
    Motivasi,
    Permainan,
    KehidupanSekolah,
    Anniversary,
    Fashion,
    Olahraga,
    Kecantikan,
    Perumahan,
    Meme,
    Anime,
}

impl TemplateTreeChild {
    pub const ALL: &'static [Self] = &[
        Self::ForYou,
        Self::Spark,
        Self::Seedance2,
        Self::Selfie,
        Self::KehidupanSehariHari,
        Self::Travel,
        Self::LirikIrama,
        Self::Pro,
        Self::Velocity,
        Self::Pasangan,
        Self::Teman,
        Self::Keluarga,
        Self::Bayi,
        Self::Motivasi,
        Self::Permainan,
        Self::KehidupanSekolah,
        Self::Anniversary,
        Self::Fashion,
        Self::Olahraga,
        Self::Kecantikan,
        Self::Perumahan,
        Self::Meme,
        Self::Anime,
    ];

    #[must_use]
    pub const fn group(self) -> TemplateTreeGroup {
        TemplateTreeGroup::Templates
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ForYou => "For you",
            Self::Spark => "Spark",
            Self::Seedance2 => "Seedance 2.0",
            Self::Selfie => "Selfie",
            Self::KehidupanSehariHari => "Kehidupan sehari-hari",
            Self::Travel => "Travel",
            Self::LirikIrama => "Lirik & Irama",
            Self::Pro => "Pro",
            Self::Velocity => "Velocity",
            Self::Pasangan => "pasangan",
            Self::Teman => "Teman",
            Self::Keluarga => "Keluarga",
            Self::Bayi => "Bayi",
            Self::Motivasi => "Motivasi",
            Self::Permainan => "Permainan",
            Self::KehidupanSekolah => "Kehidupan sekolah",
            Self::Anniversary => "Anniversary",
            Self::Fashion => "Fashion",
            Self::Olahraga => "olahraga",
            Self::Kecantikan => "Kecantikan",
            Self::Perumahan => "Perumahan",
            Self::Meme => "Meme",
            Self::Anime => "Anime",
        }
    }

    /// Optional CapCut 10.0 inline suffix symbol shown on `Spark` / `Seedance 2.0`.
    #[must_use]
    pub const fn badge_tag(self) -> Option<&'static str> {
        match self {
            Self::Spark => Some("✨"),
            Self::Seedance2 => Some("🔥"),
            _ => None,
        }
    }

    /// Optional category accent RGB matching CapCut 10.0 highlighted labels/icons.
    #[must_use]
    pub const fn category_accent_rgb(self) -> Option<[u8; 3]> {
        match self {
            Self::Spark => Some([0xFF, 0xCA, 0x3A]),
            Self::Seedance2 => Some([0xFF, 0x7A, 0x2F]),
            Self::Pro => Some([0x9B, 0x78, 0xFF]),
            _ => None,
        }
    }

    /// CapCut 10.0 left-tree sidebar icon glyph matching desktop visual assets.
    #[must_use]
    pub const fn category_accent(self) -> TemplateCategoryAccent {
        match self {
            Self::Spark => TemplateCategoryAccent::SparkleSuffix,
            Self::Seedance2 => TemplateCategoryAccent::FlameSuffix,
            Self::Pro => TemplateCategoryAccent::ProSuffix,
            _ => TemplateCategoryAccent::None,
        }
    }
}

/// Decorative sidebar suffix icon shown beside accented `Templates` categories in CapCut 10.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TemplateCategoryAccent {
    None,
    SparkleSuffix,
    FlameSuffix,
    ProSuffix,
}

/// CapCut 10.0 Panel 1 `Templates` geometry and portrait card grid constants.
pub struct TemplatePanelMetrics;

impl TemplatePanelMetrics {
    pub const TREE_TOP_PADDING: f32 = 15.0;
    pub const TREE_ROW_PITCH: f32 = 32.0;
    pub const TREE_ROW_HEIGHT: f32 = 24.0;
    pub const TREE_FONT_SIZE: f32 = 11.5;
    pub const TREE_SCROLL_FADE_HEIGHT: f32 = 18.0;
    pub const PANEL_TOP_PADDING: f32 = 15.0;
    pub const SEARCH_BOX_HEIGHT: f32 = 24.0;
    pub const FILTER_ROW_TOP_GAP: f32 = 10.0;
    pub const FILTER_PILL_HEIGHT: f32 = 24.0;
    pub const FILTER_PILL_GAP: f32 = 8.0;
    pub const FILTER_ROW_WRAP_GAP: f32 = 6.0;
    pub const FILTER_VALUE_GAP: f32 = 5.0;
    pub const CARD_GRID_RIGHT_GAP: f32 = 36.0;
    pub const CARD_MIN_WIDTH: f32 = 96.0;
    pub const CARD_MAX_WIDTH: f32 = 132.0;
    pub const CARD_GAP: f32 = 14.0;
    pub const CARD_HEIGHT_RATIO: f32 = 1.56;
    pub const CARD_CORNER_RADIUS: u8 = 8;
    pub const CARD_TITLE_TOP_GAP: f32 = 4.0;
    pub const CARD_TITLE_HEIGHT: f32 = 22.0;
    pub const CARD_CAPTION_FONT_SIZE: f32 = 11.5;
    pub const CARD_ROW_SPACING: f32 = 8.0;
}

/// Active selection inside Panel 1 `Templates` navigation tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateTreeSelection {
    Yours,
    Category(TemplateTreeChild),
}

impl Default for TemplateTreeSelection {
    fn default() -> Self {
        Self::Category(TemplateTreeChild::ForYou)
    }
}

impl TemplateTreeSelection {
    #[must_use]
    pub const fn group(self) -> TemplateTreeGroup {
        match self {
            Self::Yours => TemplateTreeGroup::Yours,
            Self::Category(_) => TemplateTreeGroup::Templates,
        }
    }

    #[must_use]
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::Yours => "Yours",
            Self::Category(child) => child.label(),
        }
    }
}

/// Orientation filter dropdown options inside CapCut 10.0 `Templates` (`All`, `Landscape`, `Portrait`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TemplateOrientationFilter {
    #[default]
    All,
    Landscape,
    Portrait,
}

impl TemplateOrientationFilter {
    pub const ALL: [Self; 3] = [Self::All, Self::Landscape, Self::Portrait];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Landscape => "Landscape",
            Self::Portrait => "Portrait",
        }
    }
}

/// Clip-count filter dropdown options inside CapCut 10.0 `Templates` (`No limit`, presets, `Custom`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TemplateClipsFilter {
    #[default]
    NoLimit,
    One,
    Two,
    Range1To3,
    Range3To5,
    Range5To10,
    Range10To20,
    Custom {
        min: u16,
        max: u16,
    },
}

impl TemplateClipsFilter {
    pub const PRESETS: [Self; 7] = [
        Self::NoLimit,
        Self::One,
        Self::Two,
        Self::Range1To3,
        Self::Range3To5,
        Self::Range5To10,
        Self::Range10To20,
    ];

    #[must_use]
    pub const fn preset_label(self) -> &'static str {
        match self {
            Self::NoLimit => "No limit",
            Self::One => "1",
            Self::Two => "2",
            Self::Range1To3 => "1-3",
            Self::Range3To5 => "3-5",
            Self::Range5To10 => "5-10",
            Self::Range10To20 => "10-20",
            Self::Custom { .. } => "Custom",
        }
    }

    #[must_use]
    pub fn pill_value_label(self) -> String {
        match self {
            Self::Custom { min, max } => {
                let (lo, hi) = if min <= max { (min, max) } else { (max, min) };
                format!("{lo}-{hi}")
            }
            _ => self.preset_label().to_owned(),
        }
    }

    #[must_use]
    pub const fn matches_clip_count(self, clips: u16) -> bool {
        match self {
            Self::NoLimit => true,
            Self::One => clips == 1,
            Self::Two => clips == 2,
            Self::Range1To3 => clips >= 1 && clips <= 3,
            Self::Range3To5 => clips >= 3 && clips <= 5,
            Self::Range5To10 => clips >= 5 && clips <= 10,
            Self::Range10To20 => clips >= 10 && clips <= 20,
            Self::Custom { min, max } => {
                let (lo, hi) = if min <= max { (min, max) } else { (max, min) };
                if lo == 0 && hi == 0 {
                    true
                } else {
                    clips >= lo && clips <= hi
                }
            }
        }
    }
}

/// Duration filter dropdown options inside CapCut 10.0 `Templates` (`t_031.png`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TemplateDurationFilter {
    #[default]
    NoLimit,
    Sec0To15,
    Sec15To30,
    Sec30To60,
    Min1To3,
    Over3Min,
}

impl TemplateDurationFilter {
    pub const ALL: [Self; 6] = [
        Self::NoLimit,
        Self::Sec0To15,
        Self::Sec15To30,
        Self::Sec30To60,
        Self::Min1To3,
        Self::Over3Min,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::NoLimit => "No limit",
            Self::Sec0To15 => "0-15 seconds",
            Self::Sec15To30 => "15-30 seconds",
            Self::Sec30To60 => "30-60 seconds",
            Self::Min1To3 => "1-3 minutes",
            Self::Over3Min => ">3 minutes",
        }
    }

    #[must_use]
    pub const fn matches_duration_secs(self, secs: f32) -> bool {
        match self {
            Self::NoLimit => true,
            Self::Sec0To15 => secs >= 0.0 && secs <= 15.0,
            Self::Sec15To30 => secs > 15.0 && secs <= 30.0,
            Self::Sec30To60 => secs > 30.0 && secs <= 60.0,
            Self::Min1To3 => secs > 60.0 && secs <= 180.0,
            Self::Over3Min => secs > 180.0,
        }
    }
}

/// Left sidebar navigation entries inside CapCut 10.0 Panel 1 `AI avatar` tab
/// (`Avatar library`, `Photo to avatar`, `Video to avatar`, `Fashion model`,
/// `Video translator`, `AI dialogue scene`) observed in `vid_722`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AiAvatarTreeItem {
    #[default]
    AvatarLibrary,
    PhotoToAvatar,
    VideoToAvatar,
    FashionModel,
    VideoTranslator,
    AiDialogueScene,
}

impl AiAvatarTreeItem {
    pub const ALL: [Self; 6] = [
        Self::AvatarLibrary,
        Self::PhotoToAvatar,
        Self::VideoToAvatar,
        Self::FashionModel,
        Self::VideoTranslator,
        Self::AiDialogueScene,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::AvatarLibrary => "Avatar library",
            Self::PhotoToAvatar => "Photo to avatar",
            Self::VideoToAvatar => "Video to avatar",
            Self::FashionModel => "Fashion model",
            Self::VideoTranslator => "Video translator",
            Self::AiDialogueScene => "AI dialogue scene",
        }
    }

    /// Returns `true` when CapCut 10.0 shows the corner `Pro` diamond badge on this nav item.
    #[must_use]
    pub const fn is_pro(self) -> bool {
        let _ = self;
        true
    }
}

/// CapCut 10.0 Panel 1 `AI avatar` layout geometry & portrait card metrics (`144×208`).
pub struct AiAvatarPanelMetrics;

impl AiAvatarPanelMetrics {
    pub const TREE_TOP_PADDING: f32 = 15.0;
    pub const TREE_ROW_HEIGHT: f32 = 28.0;
    pub const TREE_ROW_PITCH: f32 = 34.0;
    pub const TREE_ROW_RADIUS: u8 = 6;
    pub const TREE_FONT_SIZE: f32 = 11.5;
    pub const PRO_BADGE_SIZE: f32 = 12.0;
    pub const CATEGORY_PILL_HEIGHT: f32 = 24.0;
    pub const CATEGORY_PILL_GAP: f32 = 7.0;
    pub const CARD_GAP: f32 = 8.0;
    pub const CARD_ROW_GAP: f32 = 10.0;
    pub const CARD_HEIGHT_RATIO: f32 = 1.44;
    pub const CARD_CORNER_RADIUS: u8 = 8;
    pub const CARD_CAPTION_FONT_SIZE: f32 = 11.5;
    pub const CARD_THUMB_W: usize = 144;
    pub const CARD_THUMB_H: usize = 208;
    pub const FOOTER_HEIGHT: f32 = 40.0;
    pub const FOOTER_CTA_WIDTH: f32 = 78.0;
    pub const FOOTER_CTA_HEIGHT: f32 = 26.0;
}

/// CapCut 10.0 `Animation` (`In | Out | Loop`) panel layout & 4-column square card metrics.
pub struct TextAnimationPanelMetrics;

impl TextAnimationPanelMetrics {
    pub const SUBTAB_HEIGHT: f32 = 24.0;
    pub const SEARCH_BOX_HEIGHT: f32 = 26.0;
    pub const FILTER_PILL_HEIGHT: f32 = 24.0;
    pub const FILTER_PILL_GAP: f32 = 8.0;
    pub const CARD_GAP: f32 = 8.0;
    pub const CARD_ROW_GAP: f32 = 6.0;
    pub const CARD_HEIGHT_RATIO: f32 = 0.96;
    pub const CARD_CORNER_RADIUS: u8 = 8;
    pub const CARD_CAPTION_FONT_SIZE: f32 = 10.5;
    pub const CARD_THUMB_W: usize = 128;
    pub const CARD_THUMB_H: usize = 124;
    pub const BADGE_CIRCLE_SIZE: f32 = 15.0;
}
