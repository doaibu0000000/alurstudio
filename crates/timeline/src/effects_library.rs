//! CapCut 10.0 `Effects` tab domain catalogs (`Video effects` & `Body effects`),
//! procedural shader/thumbnail visual descriptors, and lookup helpers.

use capcut_core::editor::EffectsTreeChild;

/// Top-level catalog domain inside the `Effects` panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EffectsCatalogKind {
    Video,
    Body,
}

/// Visual shader/preview archetype painted on effect thumbnails and preview badges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EffectVisualMotif {
    PortraitGlow,
    CoolAuraBlur,
    GlitchTapePortrait,
    WetCherryStain,
    LaserNexusSkyline,
    RainbowErrorGlitch,
    DotGridHalftone,
    GoldSparks,
    ButterbearFrame,
    FashionFullBody,
    CityscapeSunset,
    SuperSpot,
    HaloBlur,
    ColorizeBw,
    RetroFilmStrip,
    WarmFilmGrain,
    RetroMotion,
    EarthZoom,
    AutoVelocity,
    Zoom3d,
    PinkBandSplit,
    ClockCloneSplit,
    RecolorSlash,
    GlitchScanlines,
    ComicHalftone,
    NeonSparkle,
    GlowingBodyLines,
    ElectricStorm,
    StrokeOutline,
    HallucinationSplit,
    SuperpowersEnergy,
    SelfieFlash,
    SelfieHearts,
    SelfieLove,
    EmbarrassedFace,
    BigMouth,
    BigHead,
    PugMask,
    StylizedAvatarMan,
    PiggyMask,
}

/// Static preset metadata for a CapCut 10.0 `Video effects` or `Body effects` card.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectItemSpec {
    pub id: &'static str,
    pub title: &'static str,
    pub keywords: &'static str,
    pub kind: EffectsCatalogKind,
    pub categories: &'static [EffectsTreeChild],
    pub pro: bool,
    pub commercial_free: bool,
    pub bg_rgb: [u8; 3],
    pub accent_rgb: [u8; 3],
    pub motif: EffectVisualMotif,
    pub default_duration_secs: f64,
}

/// Built-in CapCut 10.0 `Video effects` presets covering Trending through Celebrate.
pub const VIDEO_EFFECT_CATALOG: &[EffectItemSpec] = &[
    EffectItemSpec {
        id: "vfx_spider_daze",
        title: "Spider Daze",
        keywords: "spider daze trending blur dreamy halo chill distortion video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoTrending,
            EffectsTreeChild::VideoDistortion,
            EffectsTreeChild::VideoNew,
        ],
        pro: true,
        commercial_free: false,
        bg_rgb: [74, 126, 178],
        accent_rgb: [196, 208, 232],
        motif: EffectVisualMotif::CoolAuraBlur,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "vfx_glitch_tape",
        title: "Glitch Tape",
        keywords: "glitch tape vhs retro distortion trending scanline video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoTrending,
            EffectsTreeChild::VideoGlitch,
            EffectsTreeChild::VideoRetro,
        ],
        pro: true,
        commercial_free: false,
        bg_rgb: [42, 168, 198],
        accent_rgb: [72, 92, 134],
        motif: EffectVisualMotif::GlitchTapePortrait,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "vfx_wet_cherry_stain",
        title: "Wet Cherry Stain",
        keywords: "wet cherry stain crimson mood light trending hits video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoTrending,
            EffectsTreeChild::VideoLight,
            EffectsTreeChild::VideoHits,
        ],
        pro: true,
        commercial_free: false,
        bg_rgb: [78, 122, 174],
        accent_rgb: [142, 32, 48],
        motif: EffectVisualMotif::WetCherryStain,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "vfx_laser_nexus",
        title: "Laser Nexus",
        keywords: "laser nexus skyline neon dusk intro outro party video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoTrending,
            EffectsTreeChild::Video3d,
            EffectsTreeChild::VideoIntroAndOutro,
        ],
        pro: true,
        commercial_free: false,
        bg_rgb: [142, 148, 178],
        accent_rgb: [246, 196, 172],
        motif: EffectVisualMotif::LaserNexusSkyline,
        default_duration_secs: 3.5,
    },
    EffectItemSpec {
        id: "vfx_rainbow_error",
        title: "Rainbow Error",
        keywords: "rainbow error neon green magenta glitch corruption screen video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoTrending,
            EffectsTreeChild::VideoGlitch,
            EffectsTreeChild::VideoScreen,
        ],
        pro: true,
        commercial_free: false,
        bg_rgb: [52, 146, 162],
        accent_rgb: [88, 255, 94],
        motif: EffectVisualMotif::RainbowErrorGlitch,
        default_duration_secs: 2.5,
    },
    EffectItemSpec {
        id: "vfx_dot_grid",
        title: "Dot Grid",
        keywords: "dot grid halftone pop texture trending commercial video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoTrending,
            EffectsTreeChild::VideoTexture,
            EffectsTreeChild::VideoWildPics,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [74, 126, 178],
        accent_rgb: [176, 186, 202],
        motif: EffectVisualMotif::DotGridHalftone,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "vfx_red_safelight",
        title: "Red Safelight",
        keywords: "red safelight trending glow portrait darkroom video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoTrending,
            EffectsTreeChild::VideoLight,
            EffectsTreeChild::VideoHits,
        ],
        pro: true,
        commercial_free: false,
        bg_rgb: [42, 90, 140],
        accent_rgb: [236, 78, 72],
        motif: EffectVisualMotif::PortraitGlow,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "vfx_gold_sparks",
        title: "Gold Sparks",
        keywords: "gold sparks trending sparkle glitter new year celebrate video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoTrending,
            EffectsTreeChild::VideoSparkle,
            EffectsTreeChild::VideoNewYear,
            EffectsTreeChild::VideoCelebrate,
        ],
        pro: true,
        commercial_free: false,
        bg_rgb: [134, 114, 96],
        accent_rgb: [248, 210, 112],
        motif: EffectVisualMotif::GoldSparks,
        default_duration_secs: 3.5,
    },
    EffectItemSpec {
        id: "vfx_butterbear_frame",
        title: "Butterbear Frame",
        keywords: "butterbear maltese decor frame cute sticker butterfly video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoTrending,
            EffectsTreeChild::VideoHaidudu,
            EffectsTreeChild::VideoButterbear,
            EffectsTreeChild::VideoMaltese,
            EffectsTreeChild::VideoDecor,
            EffectsTreeChild::VideoBDuck,
        ],
        pro: true,
        commercial_free: true,
        bg_rgb: [216, 198, 176],
        accent_rgb: [242, 188, 66],
        motif: EffectVisualMotif::ButterbearFrame,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "vfx_white_studio",
        title: "White Studio",
        keywords: "studio fashion wild pics clean portrait frame video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoTrending,
            EffectsTreeChild::VideoWildPics,
            EffectsTreeChild::VideoMagicCutout,
            EffectsTreeChild::VideoScreen,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [204, 210, 218],
        accent_rgb: [36, 40, 48],
        motif: EffectVisualMotif::FashionFullBody,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "vfx_golden_skyline",
        title: "Golden Skyline",
        keywords: "city skyline sunset warm glow intro outro video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoTrending,
            EffectsTreeChild::VideoIntroAndOutro,
            EffectsTreeChild::VideoNewYear,
            EffectsTreeChild::VideoCelebrate,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [158, 126, 108],
        accent_rgb: [244, 184, 114],
        motif: EffectVisualMotif::CityscapeSunset,
        default_duration_secs: 4.0,
    },
    EffectItemSpec {
        id: "vfx_super_spot",
        title: "Supernova Spot",
        keywords: "supernova spot classic spotlight bloom vignette video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoClassic,
            EffectsTreeChild::VideoLight,
            EffectsTreeChild::VideoHits,
        ],
        pro: true,
        commercial_free: false,
        bg_rgb: [58, 62, 72],
        accent_rgb: [246, 208, 124],
        motif: EffectVisualMotif::SuperSpot,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "vfx_halo_blur",
        title: "Halo Blur",
        keywords: "halo blur classic soft focus intro outro lens video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoClassic,
            EffectsTreeChild::VideoIntroAndOutro,
            EffectsTreeChild::VideoScreen,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [72, 78, 92],
        accent_rgb: [164, 212, 248],
        motif: EffectVisualMotif::HaloBlur,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "vfx_colorize_bw",
        title: "Colorize B&W",
        keywords: "colorize bw black white classic monochrome retro texture video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoClassic,
            EffectsTreeChild::VideoRetro,
            EffectsTreeChild::VideoTexture,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [64, 66, 70],
        accent_rgb: [224, 226, 230],
        motif: EffectVisualMotif::ColorizeBw,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "vfx_earth_zoom",
        title: "Earth Zoom",
        keywords: "earth zoom motion 3d camera planet travel video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoMotion,
            EffectsTreeChild::VideoMotionDynamic,
            EffectsTreeChild::Video3d,
            EffectsTreeChild::VideoIntroAndOutro,
        ],
        pro: true,
        commercial_free: false,
        bg_rgb: [16, 18, 28],
        accent_rgb: [108, 162, 238],
        motif: EffectVisualMotif::EarthZoom,
        default_duration_secs: 2.5,
    },
    EffectItemSpec {
        id: "vfx_auto_velocity",
        title: "Auto Velocity",
        keywords: "auto velocity speed ramp motion beat sync video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoMotion,
            EffectsTreeChild::VideoMotionDynamic,
            EffectsTreeChild::VideoParty,
            EffectsTreeChild::VideoHits,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [54, 58, 66],
        accent_rgb: [0, 212, 224],
        motif: EffectVisualMotif::AutoVelocity,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "vfx_3d_zoom_pro",
        title: "3D Zoom Pro",
        keywords: "3d zoom pro parallax motion portrait depth video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoMotion,
            EffectsTreeChild::Video3d,
            EffectsTreeChild::VideoWildPics,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [106, 146, 178],
        accent_rgb: [236, 198, 162],
        motif: EffectVisualMotif::Zoom3d,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "vfx_glow_film_strip",
        title: "Glow Film Strip",
        keywords: "glow film strip retro cinema vintage screen video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoRetro,
            EffectsTreeChild::VideoTexture,
            EffectsTreeChild::VideoScreen,
        ],
        pro: true,
        commercial_free: false,
        bg_rgb: [68, 64, 72],
        accent_rgb: [238, 172, 92],
        motif: EffectVisualMotif::RetroFilmStrip,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "vfx_warm_film_grain",
        title: "Warm Film Grain",
        keywords: "warm film grain retro analog noise texture video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoRetro,
            EffectsTreeChild::VideoTexture,
            EffectsTreeChild::VideoClassic,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [76, 66, 60],
        accent_rgb: [242, 190, 128],
        motif: EffectVisualMotif::WarmFilmGrain,
        default_duration_secs: 3.5,
    },
    EffectItemSpec {
        id: "vfx_retro_motion",
        title: "Retro Motion",
        keywords: "retro motion blur trails vintage glitch video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoRetro,
            EffectsTreeChild::VideoMotionDynamic,
            EffectsTreeChild::VideoNew,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [52, 54, 64],
        accent_rgb: [238, 124, 152],
        motif: EffectVisualMotif::RetroMotion,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "vfx_pink_band_split",
        title: "Pink Band",
        keywords: "pink band split horizontal frame party video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoSplit,
            EffectsTreeChild::VideoParty,
            EffectsTreeChild::VideoDecor,
        ],
        pro: true,
        commercial_free: false,
        bg_rgb: [122, 174, 194],
        accent_rgb: [244, 126, 176],
        motif: EffectVisualMotif::PinkBandSplit,
        default_duration_secs: 2.5,
    },
    EffectItemSpec {
        id: "vfx_clock_clone_split",
        title: "Clock Clone",
        keywords: "clock clone split mirror wipe motion video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoSplit,
            EffectsTreeChild::VideoMotion,
            EffectsTreeChild::VideoMagicCutout,
        ],
        pro: true,
        commercial_free: true,
        bg_rgb: [118, 166, 184],
        accent_rgb: [240, 244, 248],
        motif: EffectVisualMotif::ClockCloneSplit,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "vfx_recolor_slash",
        title: "Recolor Slash",
        keywords: "recolor slash split monochrome contrast glitch video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoSplit,
            EffectsTreeChild::VideoGlitch,
            EffectsTreeChild::VideoComics,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [112, 114, 118],
        accent_rgb: [246, 86, 114],
        motif: EffectVisualMotif::RecolorSlash,
        default_duration_secs: 2.5,
    },
    EffectItemSpec {
        id: "vfx_rgb_glitch_pulse",
        title: "Chromatic Pulse",
        keywords: "chromatic pulse glitch distortion neon rgb cyberpunk video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoGlitch,
            EffectsTreeChild::VideoDistortion,
            EffectsTreeChild::VideoParty,
            EffectsTreeChild::VideoNew,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [28, 32, 48],
        accent_rgb: [0, 224, 232],
        motif: EffectVisualMotif::GlitchScanlines,
        default_duration_secs: 2.5,
    },
    EffectItemSpec {
        id: "vfx_comic_halftone",
        title: "Comic Halftone",
        keywords: "comic halftone graffiti manga pop art stroke video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoComics,
            EffectsTreeChild::VideoGraffiti,
            EffectsTreeChild::VideoWildPics,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [74, 54, 114],
        accent_rgb: [248, 214, 72],
        motif: EffectVisualMotif::ComicHalftone,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "vfx_cute_pet_ears",
        title: "B.Duck & Paws",
        keywords: "pet maltese bduck butterbear cute confetti puppy celebrate video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoPet,
            EffectsTreeChild::VideoMaltese,
            EffectsTreeChild::VideoBDuck,
            EffectsTreeChild::VideoButterbear,
            EffectsTreeChild::VideoDecor,
            EffectsTreeChild::VideoCelebrate,
            EffectsTreeChild::VideoNewYear,
            EffectsTreeChild::VideoGraffiti,
            EffectsTreeChild::VideoMagicCutout,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [232, 198, 126],
        accent_rgb: [252, 134, 96],
        motif: EffectVisualMotif::NeonSparkle,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "vfx_sparkle_prism",
        title: "Prism Sparkle",
        keywords: "prism sparkle light glitter party 3d video",
        kind: EffectsCatalogKind::Video,
        categories: &[
            EffectsTreeChild::VideoSparkle,
            EffectsTreeChild::VideoLight,
            EffectsTreeChild::Video3d,
            EffectsTreeChild::VideoDistortion,
            EffectsTreeChild::VideoPet,
            EffectsTreeChild::VideoComics,
            EffectsTreeChild::VideoGraffiti,
        ],
        pro: true,
        commercial_free: true,
        bg_rgb: [36, 46, 86],
        accent_rgb: [152, 224, 255],
        motif: EffectVisualMotif::NeonSparkle,
        default_duration_secs: 3.0,
    },
];

/// Returns matching CapCut `Video effects` presets for a specific leaf category (or all if empty).
#[must_use]
pub fn video_effects_for_category(category: EffectsTreeChild) -> Vec<&'static EffectItemSpec> {
    VIDEO_EFFECT_CATALOG
        .iter()
        .filter(|spec| spec.categories.contains(&category))
        .collect()
}

/// Built-in CapCut 10.0 `Body effects` presets covering Trending through Image.
pub const BODY_EFFECT_CATALOG: &[EffectItemSpec] = &[
    EffectItemSpec {
        id: "bfx_hand_drawn",
        title: "Hand-drawn",
        keywords: "hand drawn stroke sketch trending hits pro glowing lines body",
        kind: EffectsCatalogKind::Body,
        categories: &[
            EffectsTreeChild::BodyTrending,
            EffectsTreeChild::BodyHits,
            EffectsTreeChild::BodyStroke,
            EffectsTreeChild::BodyPro,
        ],
        pro: true,
        commercial_free: false,
        bg_rgb: [64, 68, 76],
        accent_rgb: [232, 236, 244],
        motif: EffectVisualMotif::StrokeOutline,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "bfx_action_paint",
        title: "Action Paint",
        keywords: "action paint glowing lines neon trail hits body",
        kind: EffectsCatalogKind::Body,
        categories: &[
            EffectsTreeChild::BodyTrending,
            EffectsTreeChild::BodyHits,
            EffectsTreeChild::BodyGlowingLines,
            EffectsTreeChild::BodySuperpowers,
        ],
        pro: true,
        commercial_free: false,
        bg_rgb: [46, 50, 96],
        accent_rgb: [198, 224, 255],
        motif: EffectVisualMotif::GlowingBodyLines,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "bfx_glowing_bubbles",
        title: "Glowing Bubbles",
        keywords: "glowing bubbles floating neon hits mood body",
        kind: EffectsCatalogKind::Body,
        categories: &[
            EffectsTreeChild::BodyHits,
            EffectsTreeChild::BodyGlowingLines,
            EffectsTreeChild::BodyMood,
            EffectsTreeChild::BodyPortrait,
        ],
        pro: true,
        commercial_free: false,
        bg_rgb: [52, 58, 92],
        accent_rgb: [132, 218, 252],
        motif: EffectVisualMotif::GlowingBodyLines,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "bfx_lightning_bound",
        title: "Lightning Bound",
        keywords: "lightning bound electric glowing lines superpowers stroke pro body",
        kind: EffectsCatalogKind::Body,
        categories: &[
            EffectsTreeChild::BodyTrending,
            EffectsTreeChild::BodyGlowingLines,
            EffectsTreeChild::BodySuperpowers,
            EffectsTreeChild::BodyPro,
        ],
        pro: true,
        commercial_free: false,
        bg_rgb: [44, 48, 94],
        accent_rgb: [164, 198, 255],
        motif: EffectVisualMotif::ElectricStorm,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "bfx_electric_storm",
        title: "Electric Storm",
        keywords: "electric storm energy thunder glowing lines superpowers dark body",
        kind: EffectsCatalogKind::Body,
        categories: &[
            EffectsTreeChild::BodyGlowingLines,
            EffectsTreeChild::BodySuperpowers,
            EffectsTreeChild::BodyDark,
        ],
        pro: true,
        commercial_free: false,
        bg_rgb: [42, 46, 90],
        accent_rgb: [188, 124, 255],
        motif: EffectVisualMotif::ElectricStorm,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "bfx_clone_echos",
        title: "Echo Clones",
        keywords: "echo clones hallucination split duplicate background role body",
        kind: EffectsCatalogKind::Body,
        categories: &[
            EffectsTreeChild::BodyTrending,
            EffectsTreeChild::BodyClone,
            EffectsTreeChild::BodyHallucination,
            EffectsTreeChild::BodyBackground,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [56, 66, 94],
        accent_rgb: [0, 212, 224],
        motif: EffectVisualMotif::HallucinationSplit,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "bfx_neon_stroke_aura",
        title: "Neon Stroke Aura",
        keywords: "neon stroke aura outline mask role portrait dark body",
        kind: EffectsCatalogKind::Body,
        categories: &[
            EffectsTreeChild::BodyStroke,
            EffectsTreeChild::BodyMask,
            EffectsTreeChild::BodyPortrait,
            EffectsTreeChild::BodyRole,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [36, 42, 68],
        accent_rgb: [112, 232, 255],
        motif: EffectVisualMotif::StrokeOutline,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "bfx_cyber_halo_power",
        title: "Aura Charge",
        keywords: "aura charge superpowers hallucination mood mask background body",
        kind: EffectsCatalogKind::Body,
        categories: &[
            EffectsTreeChild::BodySuperpowers,
            EffectsTreeChild::BodyHallucination,
            EffectsTreeChild::BodyMood,
            EffectsTreeChild::BodyRole,
            EffectsTreeChild::BodyBackground,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [48, 36, 78],
        accent_rgb: [248, 174, 78],
        motif: EffectVisualMotif::SuperpowersEnergy,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "bfx_selfie_flash",
        title: "Flash",
        keywords: "flash selfie glow skin portrait mask body",
        kind: EffectsCatalogKind::Body,
        categories: &[
            EffectsTreeChild::BodySelfie,
            EffectsTreeChild::BodyTrending,
            EffectsTreeChild::BodyPortrait,
            EffectsTreeChild::BodyMask,
        ],
        pro: true,
        commercial_free: false,
        bg_rgb: [124, 128, 166],
        accent_rgb: [126, 206, 248],
        motif: EffectVisualMotif::SelfieFlash,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "bfx_selfie_in_my_heart",
        title: "In My Heart",
        keywords: "in my heart selfie cute mood love sparkles body",
        kind: EffectsCatalogKind::Body,
        categories: &[
            EffectsTreeChild::BodySelfie,
            EffectsTreeChild::BodyMood,
            EffectsTreeChild::BodyDark,
        ],
        pro: true,
        commercial_free: false,
        bg_rgb: [152, 134, 134],
        accent_rgb: [246, 152, 178],
        motif: EffectVisualMotif::SelfieHearts,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "bfx_selfie_love",
        title: "<3 Love",
        keywords: "love heart selfie filter pink dark background body",
        kind: EffectsCatalogKind::Body,
        categories: &[
            EffectsTreeChild::BodySelfie,
            EffectsTreeChild::BodyBackground,
            EffectsTreeChild::BodyClone,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [112, 102, 114],
        accent_rgb: [244, 116, 164],
        motif: EffectVisualMotif::SelfieLove,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "bfx_embarrassed_face",
        title: "Embarrassed Face",
        keywords: "embarrassed face funny faces warp comedy body",
        kind: EffectsCatalogKind::Body,
        categories: &[
            EffectsTreeChild::BodyFunnyFaces,
            EffectsTreeChild::BodyHits,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [232, 224, 214],
        accent_rgb: [216, 128, 108],
        motif: EffectVisualMotif::EmbarrassedFace,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "bfx_big_mouth",
        title: "Big Mouth",
        keywords: "big mouth funny faces warp comedy body",
        kind: EffectsCatalogKind::Body,
        categories: &[EffectsTreeChild::BodyFunnyFaces],
        pro: false,
        commercial_free: true,
        bg_rgb: [234, 226, 216],
        accent_rgb: [204, 102, 92],
        motif: EffectVisualMotif::BigMouth,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "bfx_big_head",
        title: "Big Head",
        keywords: "big head funny faces portrait cartoon warp body",
        kind: EffectsCatalogKind::Body,
        categories: &[
            EffectsTreeChild::BodyFunnyFaces,
            EffectsTreeChild::BodyPortrait,
            EffectsTreeChild::BodyClone,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [232, 222, 212],
        accent_rgb: [188, 138, 112],
        motif: EffectVisualMotif::BigHead,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "bfx_image_pug",
        title: "Pug",
        keywords: "pug dog image animal mask role avatar body",
        kind: EffectsCatalogKind::Body,
        categories: &[
            EffectsTreeChild::BodyImage,
            EffectsTreeChild::BodyMask,
            EffectsTreeChild::BodyRole,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [64, 62, 66],
        accent_rgb: [208, 178, 134],
        motif: EffectVisualMotif::PugMask,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "bfx_image_man3",
        title: "Man 3",
        keywords: "man 3 avatar cartoon head image role body",
        kind: EffectsCatalogKind::Body,
        categories: &[
            EffectsTreeChild::BodyImage,
            EffectsTreeChild::BodyMask,
            EffectsTreeChild::BodyPro,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [64, 64, 68],
        accent_rgb: [164, 116, 98],
        motif: EffectVisualMotif::StylizedAvatarMan,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "bfx_image_man4",
        title: "Man 4",
        keywords: "man 4 avatar anime head image role dark body",
        kind: EffectsCatalogKind::Body,
        categories: &[
            EffectsTreeChild::BodyImage,
            EffectsTreeChild::BodyDark,
            EffectsTreeChild::BodyBackground,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [62, 64, 68],
        accent_rgb: [118, 126, 152],
        motif: EffectVisualMotif::StylizedAvatarMan,
        default_duration_secs: 3.0,
    },
    EffectItemSpec {
        id: "bfx_image_piggy",
        title: "Piggy",
        keywords: "piggy pig animal head image funny mask body",
        kind: EffectsCatalogKind::Body,
        categories: &[
            EffectsTreeChild::BodyImage,
            EffectsTreeChild::BodyFunnyFaces,
            EffectsTreeChild::BodyHallucination,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [66, 62, 66],
        accent_rgb: [244, 194, 188],
        motif: EffectVisualMotif::PiggyMask,
        default_duration_secs: 3.0,
    },
];

/// Iterates over all built-in CapCut `Video effects` and `Body effects` presets.
pub fn all_effect_presets() -> impl Iterator<Item = &'static EffectItemSpec> {
    VIDEO_EFFECT_CATALOG.iter().chain(BODY_EFFECT_CATALOG.iter())
}

/// Looks up any effect preset across `Video effects` and `Body effects` by stable ID.
#[must_use]
pub fn find_effect_preset(id: &str) -> Option<&'static EffectItemSpec> {
    all_effect_presets().find(|spec| spec.id == id)
}

/// Returns presets matching any `Video effects` or `Body effects` category.
#[must_use]
pub fn effects_for_category(category: EffectsTreeChild) -> Vec<&'static EffectItemSpec> {
    all_effect_presets()
        .filter(|spec| spec.categories.contains(&category))
        .collect()
}

/// Filters built-in effects by optional domain kind, optional leaf category, search query, and `Commercial` flag.
#[must_use]
pub fn filter_effects_catalog(
    kind: Option<EffectsCatalogKind>,
    category: Option<EffectsTreeChild>,
    query: &str,
    commercial_only: bool,
) -> Vec<&'static EffectItemSpec> {
    let q = query.trim().to_ascii_lowercase();
    all_effect_presets()
        .filter(|spec| kind.map_or(true, |k| spec.kind == k))
        .filter(|spec| category.map_or(true, |cat| spec.categories.contains(&cat)))
        .filter(|spec| !commercial_only || spec.commercial_free)
        .filter(|spec| {
            if q.is_empty() {
                true
            } else {
                spec.title.to_ascii_lowercase().contains(&q) || spec.keywords.contains(q.as_str())
            }
        })
        .collect()
}

/// Maps any live CapCut `10.2.0.4372` effect title to a visually coherent Player preview motif and
/// accent color so effects loaded from CapCut's runtime catalog still render expressive live FX overlays.
#[must_use]
pub fn infer_effect_visual_spec_for_title(title: &str) -> (EffectVisualMotif, [u8; 3]) {
    let lower = title.to_ascii_lowercase();
    if lower.contains("glitch")
        || lower.contains("fault")
        || lower.contains("warp")
        || lower.contains("error")
        || lower.contains("rgb")
        || lower.contains("chromatic")
    {
        (EffectVisualMotif::GlitchTapePortrait, [0, 220, 238])
    } else if lower.contains("spark")
        || lower.contains("star")
        || lower.contains("glitter")
        || lower.contains("disco")
        || lower.contains("gold")
        || lower.contains("fire")
        || lower.contains("lightning")
        || lower.contains("electric")
    {
        (EffectVisualMotif::GoldSparks, [248, 210, 108])
    } else if lower.contains("zoom")
        || lower.contains("push")
        || lower.contains("shake")
        || lower.contains("cube")
        || lower.contains("velocity")
        || lower.contains("motion")
        || lower.contains("3d")
    {
        (EffectVisualMotif::EarthZoom, [120, 198, 246])
    } else if lower.contains("split")
        || lower.contains("clone")
        || lower.contains("mirror")
        || lower.contains("grid")
        || lower.contains("slash")
    {
        (EffectVisualMotif::PinkBandSplit, [244, 102, 168])
    } else if lower.contains("comic")
        || lower.contains("dot")
        || lower.contains("halftone")
        || lower.contains("manga")
        || lower.contains("pixel")
    {
        (EffectVisualMotif::ComicHalftone, [242, 196, 82])
    } else if lower.contains("halo")
        || lower.contains("blur")
        || lower.contains("glow")
        || lower.contains("light")
        || lower.contains("luminescence")
        || lower.contains("neon")
    {
        (EffectVisualMotif::HaloBlur, [176, 152, 248])
    } else if lower.contains("retro")
        || lower.contains("film")
        || lower.contains("vhs")
        || lower.contains("vintage")
        || lower.contains("grain")
    {
        (EffectVisualMotif::RetroFilmStrip, [232, 174, 96])
    } else if lower.contains("love") || lower.contains("heart") || lower.contains("cherry") {
        (EffectVisualMotif::WetCherryStain, [240, 84, 128])
    } else {
        (EffectVisualMotif::PortraitGlow, [0, 212, 224])
    }
}
