//! CapCut 10.0 `Filters` tab domain catalogs (`Featured` .. `Flash`),
//! color-grading preview descriptors, and lookup/filter helpers.

use capcut_core::editor::FilterTreeChild;

/// Color-grade visual profile used both for Filter card thumbnails and live Player LUT overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FilterColorGradeKind {
    TealFilm,
    WarmSun,
    LowKeyStark,
    Monochrome,
    VintageGrain,
    NightNeon,
    CoolMint,
    WarmCream,
    VibrantPop,
    RetroCcd,
    DigitalNoir,
    Early2000s,
    FlashStudio,
}

/// Visual thumbnail scene descriptor for rendering CapCut 10.0 `Filters` preview cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FilterThumbScene {
    StudioTealPortrait,
    RetroInnSign,
    DvBlueFashion,
    CoastalSunhat,
    NoirFedoraPortrait,
    SunlitRippleFade,
    CanyonSky,
    PalmTwilight,
    CarWindowCoast,
    ChristmasWarm,
    NewYearSpark,
    FoodEditorial,
    NightNeonStreet,
    SunsetHorizon,
    MonochromePortrait,
    RetroFilmCafe,
    Clean4KPortrait,
    LandscapeScenic,
    PortraitEditorial,
    BeachCoastal,
    FilmHalation,
    CreamySoft,
    FlashPortrait,
    GenericGrade,
}

/// Static preset metadata for a CapCut 10.0 `Filters` card.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilterItemSpec {
    pub id: &'static str,
    pub title: &'static str,
    pub keywords: &'static str,
    pub categories: &'static [FilterTreeChild],
    pub pro: bool,
    pub commercial_free: bool,
    pub bg_rgb: [u8; 3],
    pub tint_rgb: [u8; 3],
    pub grade: FilterColorGradeKind,
    pub default_intensity_pct: f32,
}

impl FilterItemSpec {
    /// Returns the dedicated thumbnail composition scene for this filter preset.
    #[must_use]
    pub fn thumb_scene(&self) -> FilterThumbScene {
        match self.id {
            "flt_cyber_horror" => FilterThumbScene::StudioTealPortrait,
            "flt_hardwood_record" => FilterThumbScene::RetroInnSign,
            "flt_old_dv" => FilterThumbScene::DvBlueFashion,
            "flt_airy_cool" => FilterThumbScene::CoastalSunhat,
            "flt_pulp_retro_film" => FilterThumbScene::NoirFedoraPortrait,
            "flt_ccd_fade" => FilterThumbScene::SunlitRippleFade,
            "flt_aqua_film" => FilterThumbScene::CanyonSky,
            "flt_palm_dusk" => FilterThumbScene::PalmTwilight,
            "flt_coastal_drive" => FilterThumbScene::CarWindowCoast,
            _ => self.category_default_scene(),
        }
    }

    fn category_default_scene(&self) -> FilterThumbScene {
        let specialty = self.categories.iter().find_map(|cat| match cat {
            FilterTreeChild::Christmas => Some(FilterThumbScene::ChristmasWarm),
            FilterTreeChild::NewYear => Some(FilterThumbScene::NewYearSpark),
            FilterTreeChild::Food => Some(FilterThumbScene::FoodEditorial),
            FilterTreeChild::Night => Some(FilterThumbScene::NightNeonStreet),
            FilterTreeChild::Sundown => Some(FilterThumbScene::SunsetHorizon),
            FilterTreeChild::Mono => Some(FilterThumbScene::MonochromePortrait),
            FilterTreeChild::Tools => Some(FilterThumbScene::Clean4KPortrait),
            FilterTreeChild::Beach => Some(FilterThumbScene::BeachCoastal),
            _ => None,
        });
        if let Some(scene) = specialty {
            return scene;
        }
        let by_genre = self.categories.iter().find_map(|cat| match cat {
            FilterTreeChild::Landscape => Some(FilterThumbScene::LandscapeScenic),
            FilterTreeChild::Portrait => Some(FilterThumbScene::PortraitEditorial),
            FilterTreeChild::Film | FilterTreeChild::Movies => Some(FilterThumbScene::FilmHalation),
            FilterTreeChild::Creamy | FilterTreeChild::Natural => Some(FilterThumbScene::CreamySoft),
            FilterTreeChild::Flash | FilterTreeChild::Early2000s => {
                Some(FilterThumbScene::FlashPortrait)
            }
            _ => None,
        });
        if let Some(scene) = by_genre {
            return scene;
        }
        match self.grade {
            FilterColorGradeKind::NightNeon => FilterThumbScene::NightNeonStreet,
            FilterColorGradeKind::Monochrome | FilterColorGradeKind::DigitalNoir => {
                FilterThumbScene::MonochromePortrait
            }
            FilterColorGradeKind::VintageGrain | FilterColorGradeKind::RetroCcd => {
                FilterThumbScene::RetroFilmCafe
            }
            _ => FilterThumbScene::GenericGrade,
        }
    }
}

/// First batch of CapCut 10.0 `Filters` presets covering `Featured` through `Cool Filter` (`vid_351`).
pub const FILTER_CATALOG_PRIMARY: &[FilterItemSpec] = &[
    FilterItemSpec {
        id: "flt_cyber_horror",
        title: "Cyber Horror",
        keywords: "cyber horror featured studio low key teal green portrait alternative filter",
        categories: &[
            FilterTreeChild::Featured,
            FilterTreeChild::CoolFilter,
            FilterTreeChild::Movies,
            FilterTreeChild::Alternative,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [62, 86, 84],
        tint_rgb: [154, 198, 190],
        grade: FilterColorGradeKind::TealFilm,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_hardwood_record",
        title: "Hardwood Record",
        keywords: "hardwood record inn diner retro warm sign featured hits filter",
        categories: &[
            FilterTreeChild::Featured,
            FilterTreeChild::Retro,
            FilterTreeChild::Hits,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [158, 162, 164],
        tint_rgb: [212, 152, 94],
        grade: FilterColorGradeKind::RetroCcd,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_old_dv",
        title: "Old DV",
        keywords: "old dv camcorder 90s blue flash contrast featured digital retro filter",
        categories: &[
            FilterTreeChild::Featured,
            FilterTreeChild::Ccd,
            FilterTreeChild::Retro,
            FilterTreeChild::Digital,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [24, 34, 52],
        tint_rgb: [142, 186, 246],
        grade: FilterColorGradeKind::DigitalNoir,
        default_intensity_pct: 80.0,
    },
    FilterItemSpec {
        id: "flt_airy_cool",
        title: "Airy Cool",
        keywords: "airy cool beach summer hat coastal bright featured portrait filter",
        categories: &[
            FilterTreeChild::Featured,
            FilterTreeChild::Beach,
            FilterTreeChild::Portrait,
            FilterTreeChild::CoolFilter,
        ],
        pro: true,
        commercial_free: true,
        bg_rgb: [136, 186, 208],
        tint_rgb: [176, 232, 246],
        grade: FilterColorGradeKind::CoolMint,
        default_intensity_pct: 70.0,
    },
    FilterItemSpec {
        id: "flt_pulp_retro_film",
        title: "Pulp Retro Film",
        keywords: "pulp retro film noir fedora amber moody movies featured filter",
        categories: &[
            FilterTreeChild::Featured,
            FilterTreeChild::Movies,
            FilterTreeChild::Retro,
            FilterTreeChild::Film,
        ],
        pro: true,
        commercial_free: false,
        bg_rgb: [98, 42, 26],
        tint_rgb: [224, 118, 64],
        grade: FilterColorGradeKind::WarmSun,
        default_intensity_pct: 80.0,
    },
    FilterItemSpec {
        id: "flt_ccd_fade",
        title: "CCD Fade",
        keywords: "ccd fade sun water shimmer retro faded analog featured hits filter",
        categories: &[
            FilterTreeChild::Featured,
            FilterTreeChild::Ccd,
            FilterTreeChild::Beach,
            FilterTreeChild::Hits,
        ],
        pro: true,
        commercial_free: true,
        bg_rgb: [118, 126, 126],
        tint_rgb: [212, 202, 186],
        grade: FilterColorGradeKind::VintageGrain,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_aqua_film",
        title: "Aqua Film",
        keywords: "aqua film featured landscape teal sky canyon ocean travel filter",
        categories: &[FilterTreeChild::Featured, FilterTreeChild::Landscape],
        pro: true,
        commercial_free: false,
        bg_rgb: [64, 114, 134],
        tint_rgb: [72, 198, 212],
        grade: FilterColorGradeKind::TealFilm,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_palm_dusk",
        title: "Palm Dusk",
        keywords: "palm dusk twilight moody sunset landscape featured filter",
        categories: &[
            FilterTreeChild::Featured,
            FilterTreeChild::Sundown,
            FilterTreeChild::Landscape,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [76, 68, 72],
        tint_rgb: [168, 156, 152],
        grade: FilterColorGradeKind::WarmCream,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_coastal_drive",
        title: "Coastal Drive",
        keywords: "coastal drive car window sky palm beach mobile featured filter",
        categories: &[
            FilterTreeChild::Featured,
            FilterTreeChild::Beach,
            FilterTreeChild::Mobile,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [72, 148, 198],
        tint_rgb: [146, 218, 248],
        grade: FilterColorGradeKind::CoolMint,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_fresh_morning",
        title: "Fresh Morning",
        keywords: "fresh morning featured landscape meadow nature bright green filter",
        categories: &[
            FilterTreeChild::Featured,
            FilterTreeChild::Landscape,
            FilterTreeChild::Life,
        ],
        pro: true,
        commercial_free: true,
        bg_rgb: [108, 128, 86],
        tint_rgb: [164, 212, 132],
        grade: FilterColorGradeKind::VibrantPop,
        default_intensity_pct: 80.0,
    },
    FilterItemSpec {
        id: "flt_low_key_stark",
        title: "Low-Key Stark",
        keywords: "low key stark portrait featured moody contrast dramatic filter",
        categories: &[
            FilterTreeChild::Featured,
            FilterTreeChild::Portrait,
            FilterTreeChild::CoolFilter,
        ],
        pro: true,
        commercial_free: false,
        bg_rgb: [52, 68, 92],
        tint_rgb: [122, 168, 224],
        grade: FilterColorGradeKind::LowKeyStark,
        default_intensity_pct: 70.0,
    },
    FilterItemSpec {
        id: "flt_amalfi_vibe",
        title: "Amalfi Vibe",
        keywords: "amalfi vibe featured travel retro coastal film filter",
        categories: &[FilterTreeChild::Featured, FilterTreeChild::Hits],
        pro: true,
        commercial_free: true,
        bg_rgb: [126, 138, 124],
        tint_rgb: [232, 206, 146],
        grade: FilterColorGradeKind::WarmSun,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_bw_moody",
        title: "B&W/Moody",
        keywords: "bw moody black white mono featured alternative monochrome filter",
        categories: &[
            FilterTreeChild::Featured,
            FilterTreeChild::Mono,
            FilterTreeChild::Alternative,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [72, 74, 78],
        tint_rgb: [212, 216, 222],
        grade: FilterColorGradeKind::Monochrome,
        default_intensity_pct: 85.0,
    },
    FilterItemSpec {
        id: "flt_autumn_sun",
        title: "Autumn Sun",
        keywords: "autumn sun new year christmas warm foliage cozy filter",
        categories: &[
            FilterTreeChild::NewYear,
            FilterTreeChild::Christmas,
            FilterTreeChild::Landscape,
        ],
        pro: true,
        commercial_free: true,
        bg_rgb: [134, 112, 78],
        tint_rgb: [244, 182, 92],
        grade: FilterColorGradeKind::WarmSun,
        default_intensity_pct: 80.0,
    },
    FilterItemSpec {
        id: "flt_fairys_meadow",
        title: "Fairy's Meadow",
        keywords: "fairys meadow new year christmas glowing greenery filter",
        categories: &[FilterTreeChild::NewYear, FilterTreeChild::Christmas],
        pro: true,
        commercial_free: false,
        bg_rgb: [94, 124, 88],
        tint_rgb: [168, 226, 152],
        grade: FilterColorGradeKind::VibrantPop,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_redwood_evening",
        title: "Redwood Evening",
        keywords: "redwood evening portrait new warm sunset glow filter",
        categories: &[
            FilterTreeChild::NewYear,
            FilterTreeChild::New,
            FilterTreeChild::Portrait,
        ],
        pro: true,
        commercial_free: true,
        bg_rgb: [138, 102, 94],
        tint_rgb: [242, 148, 128],
        grade: FilterColorGradeKind::WarmCream,
        default_intensity_pct: 70.0,
    },
    FilterItemSpec {
        id: "flt_pure_joy",
        title: "Pure Joy",
        keywords: "pure joy life portrait sunny beach bright happy filter",
        categories: &[
            FilterTreeChild::Life,
            FilterTreeChild::New,
            FilterTreeChild::Portrait,
        ],
        pro: true,
        commercial_free: true,
        bg_rgb: [96, 152, 186],
        tint_rgb: [252, 214, 118],
        grade: FilterColorGradeKind::VibrantPop,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_indoor_vintage",
        title: "Indoor Vintage",
        keywords: "indoor vintage life retro portrait soft film filter",
        categories: &[
            FilterTreeChild::Life,
            FilterTreeChild::Hits,
            FilterTreeChild::Retro,
        ],
        pro: true,
        commercial_free: false,
        bg_rgb: [78, 92, 94],
        tint_rgb: [198, 212, 196],
        grade: FilterColorGradeKind::VintageGrain,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_filmic_red",
        title: "Filmic Red",
        keywords: "filmic red life movies fashion editorial warm filter",
        categories: &[
            FilterTreeChild::Life,
            FilterTreeChild::Alternative,
            FilterTreeChild::Movies,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [148, 116, 106],
        tint_rgb: [236, 112, 102],
        grade: FilterColorGradeKind::WarmSun,
        default_intensity_pct: 70.0,
    },
    FilterItemSpec {
        id: "flt_soft_dream",
        title: "Soft Dream",
        keywords: "soft dream winter day portrait pastel glow filter",
        categories: &[FilterTreeChild::WinterDay, FilterTreeChild::Portrait],
        pro: true,
        commercial_free: false,
        bg_rgb: [134, 128, 146],
        tint_rgb: [238, 216, 232],
        grade: FilterColorGradeKind::WarmCream,
        default_intensity_pct: 70.0,
    },
    FilterItemSpec {
        id: "flt_floral_haze",
        title: "Floral Haze",
        keywords: "floral haze winter day soft focus cream portrait filter",
        categories: &[FilterTreeChild::WinterDay, FilterTreeChild::New],
        pro: true,
        commercial_free: true,
        bg_rgb: [122, 142, 152],
        tint_rgb: [224, 234, 240],
        grade: FilterColorGradeKind::WarmCream,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_deep_ocean",
        title: "Deep Ocean",
        keywords: "deep ocean winter day landscape cool blue house sea filter",
        categories: &[FilterTreeChild::WinterDay, FilterTreeChild::Landscape],
        pro: true,
        commercial_free: true,
        bg_rgb: [64, 118, 146],
        tint_rgb: [88, 178, 232],
        grade: FilterColorGradeKind::CoolMint,
        default_intensity_pct: 80.0,
    },
    FilterItemSpec {
        id: "flt_moonrise_kingdom",
        title: "Moonrise Kingdom",
        keywords: "moonrise kingdom movies cinema warm amber yellow filter",
        categories: &[FilterTreeChild::Movies, FilterTreeChild::Alternative],
        pro: true,
        commercial_free: false,
        bg_rgb: [138, 114, 72],
        tint_rgb: [242, 198, 108],
        grade: FilterColorGradeKind::VintageGrain,
        default_intensity_pct: 80.0,
    },
    FilterItemSpec {
        id: "flt_chilly_film",
        title: "Chilly Film",
        keywords: "chilly film movies cool teal cinema desert portrait filter",
        categories: &[FilterTreeChild::Movies, FilterTreeChild::CoolFilter],
        pro: false,
        commercial_free: true,
        bg_rgb: [76, 98, 108],
        tint_rgb: [112, 192, 208],
        grade: FilterColorGradeKind::TealFilm,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_breezy_memory",
        title: "Breezy Memory",
        keywords: "breezy memory movies retro cinema soft red portrait filter",
        categories: &[FilterTreeChild::Movies, FilterTreeChild::Hits],
        pro: true,
        commercial_free: true,
        bg_rgb: [114, 112, 92],
        tint_rgb: [228, 168, 128],
        grade: FilterColorGradeKind::VintageGrain,
        default_intensity_pct: 70.0,
    },
    FilterItemSpec {
        id: "flt_golden_grain",
        title: "Golden Grain",
        keywords: "golden grain retro nostalgic vintage amber analog filter",
        categories: &[FilterTreeChild::Retro],
        pro: true,
        commercial_free: false,
        bg_rgb: [74, 72, 68],
        tint_rgb: [240, 192, 102],
        grade: FilterColorGradeKind::VintageGrain,
        default_intensity_pct: 80.0,
    },
    FilterItemSpec {
        id: "flt_nostalgic_cali",
        title: "Nostalgic Cali",
        keywords: "nostalgic cali retro vintage warm palm sun filter",
        categories: &[FilterTreeChild::Retro, FilterTreeChild::Christmas],
        pro: true,
        commercial_free: true,
        bg_rgb: [78, 76, 74],
        tint_rgb: [236, 178, 124],
        grade: FilterColorGradeKind::WarmSun,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_spooky_cool",
        title: "Spooky Cool",
        keywords: "spooky cool retro dark contrast fashion mono filter",
        categories: &[FilterTreeChild::Retro, FilterTreeChild::Mono],
        pro: false,
        commercial_free: true,
        bg_rgb: [56, 62, 68],
        tint_rgb: [164, 184, 204],
        grade: FilterColorGradeKind::DigitalNoir,
        default_intensity_pct: 80.0,
    },
    FilterItemSpec {
        id: "flt_opti_clear",
        title: "Opti-clear",
        keywords: "opti clear tools crisp sharpen clarify enhance portrait filter",
        categories: &[FilterTreeChild::Tools],
        pro: true,
        commercial_free: false,
        bg_rgb: [94, 148, 186],
        tint_rgb: [204, 236, 255],
        grade: FilterColorGradeKind::VibrantPop,
        default_intensity_pct: 65.0,
    },
    FilterItemSpec {
        id: "flt_4k",
        title: "4K",
        keywords: "4k 8k tools hd ultra sharp clarity vivid enhance filter",
        categories: &[FilterTreeChild::Tools, FilterTreeChild::Hits],
        pro: true,
        commercial_free: true,
        bg_rgb: [88, 128, 74],
        tint_rgb: [188, 228, 144],
        grade: FilterColorGradeKind::VibrantPop,
        default_intensity_pct: 70.0,
    },
    FilterItemSpec {
        id: "flt_backlight_fix",
        title: "Backlight Fix",
        keywords: "backlight fix tools exposure shadow lift hdr portrait filter",
        categories: &[FilterTreeChild::Tools],
        pro: false,
        commercial_free: true,
        bg_rgb: [98, 152, 192],
        tint_rgb: [248, 224, 168],
        grade: FilterColorGradeKind::WarmCream,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_chilling_night",
        title: "Chilling Night",
        keywords: "chilling night cityscape dark teal neon skyline filter",
        categories: &[FilterTreeChild::Night],
        pro: true,
        commercial_free: false,
        bg_rgb: [18, 36, 46],
        tint_rgb: [36, 198, 192],
        grade: FilterColorGradeKind::NightNeon,
        default_intensity_pct: 80.0,
    },
    FilterItemSpec {
        id: "flt_quiet_street",
        title: "Quiet Street",
        keywords: "quiet street night bridge orange dark moody filter",
        categories: &[FilterTreeChild::Night, FilterTreeChild::Alternative],
        pro: true,
        commercial_free: true,
        bg_rgb: [38, 24, 22],
        tint_rgb: [232, 98, 48],
        grade: FilterColorGradeKind::NightNeon,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_night_neon",
        title: "Night Neon",
        keywords: "night neon bridge cyan orange cyberpunk glow filter",
        categories: &[FilterTreeChild::Night, FilterTreeChild::Mono],
        pro: true,
        commercial_free: true,
        bg_rgb: [16, 44, 52],
        tint_rgb: [244, 118, 56],
        grade: FilterColorGradeKind::NightNeon,
        default_intensity_pct: 85.0,
    },
    FilterItemSpec {
        id: "flt_cool_motion",
        title: "Cool Motion",
        keywords: "cool motion blue teal urban street cyan filter",
        categories: &[FilterTreeChild::CoolFilter],
        pro: true,
        commercial_free: false,
        bg_rgb: [72, 116, 128],
        tint_rgb: [96, 212, 228],
        grade: FilterColorGradeKind::CoolMint,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_cool_bright",
        title: "Cool Bright",
        keywords: "cool bright clean fresh cool filter portrait",
        categories: &[FilterTreeChild::CoolFilter],
        pro: false,
        commercial_free: true,
        bg_rgb: [70, 74, 82],
        tint_rgb: [174, 216, 248],
        grade: FilterColorGradeKind::CoolMint,
        default_intensity_pct: 70.0,
    },
    FilterItemSpec {
        id: "flt_cool_mint",
        title: "Cool Mint",
        keywords: "cool mint summer sky beach blue green filter",
        categories: &[FilterTreeChild::CoolFilter, FilterTreeChild::Landscape],
        pro: true,
        commercial_free: true,
        bg_rgb: [82, 146, 168],
        tint_rgb: [118, 232, 214],
        grade: FilterColorGradeKind::CoolMint,
        default_intensity_pct: 75.0,
    },
];

/// Returns matching presets from the primary `Filters` catalog for a category.
#[must_use]
pub fn primary_filters_for_category(category: FilterTreeChild) -> Vec<&'static FilterItemSpec> {
    FILTER_CATALOG_PRIMARY
        .iter()
        .filter(|spec| spec.categories.contains(&category))
        .collect()
}

/// Extended CapCut 10.0 `Filters` presets covering `Warm Filter` through `Flash` (`vid_351`).
pub const FILTER_CATALOG_EXTENDED: &[FilterItemSpec] = &[
    FilterItemSpec {
        id: "flt_cherry_bomb",
        title: "Cherry Bomb",
        keywords: "cherry bomb warm filter portrait rich red vibrant",
        categories: &[FilterTreeChild::WarmFilter, FilterTreeChild::Portrait],
        pro: true,
        commercial_free: false,
        bg_rgb: [132, 92, 82],
        tint_rgb: [234, 96, 88],
        grade: FilterColorGradeKind::WarmSun,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_sunny_street",
        title: "Sunny Street",
        keywords: "sunny street warm filter outdoor summer vivid blue",
        categories: &[FilterTreeChild::WarmFilter, FilterTreeChild::Beach],
        pro: true,
        commercial_free: true,
        bg_rgb: [108, 152, 186],
        tint_rgb: [248, 208, 118],
        grade: FilterColorGradeKind::WarmSun,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_cloud_glow",
        title: "Cloud Glow",
        keywords: "cloud glow warm filter soft dreamy haze portrait",
        categories: &[
            FilterTreeChild::WarmFilter,
            FilterTreeChild::PhotoBooth,
            FilterTreeChild::Creamy,
        ],
        pro: true,
        commercial_free: true,
        bg_rgb: [118, 134, 142],
        tint_rgb: [244, 214, 184],
        grade: FilterColorGradeKind::WarmCream,
        default_intensity_pct: 70.0,
    },
    FilterItemSpec {
        id: "flt_faded_street",
        title: "Faded Street",
        keywords: "faded street ccd camera vintage outdoor street filter",
        categories: &[FilterTreeChild::Ccd, FilterTreeChild::Mobile],
        pro: true,
        commercial_free: false,
        bg_rgb: [114, 126, 134],
        tint_rgb: [218, 198, 164],
        grade: FilterColorGradeKind::RetroCcd,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_dream_silk",
        title: "Dream Silk",
        keywords: "dream silk ccd portrait cyan retro digital camera filter",
        categories: &[FilterTreeChild::Ccd, FilterTreeChild::Finish],
        pro: true,
        commercial_free: true,
        bg_rgb: [72, 102, 106],
        tint_rgb: [132, 204, 196],
        grade: FilterColorGradeKind::RetroCcd,
        default_intensity_pct: 70.0,
    },
    FilterItemSpec {
        id: "flt_pink_soft",
        title: "Pink Soft",
        keywords: "pink soft ccd photo booth portrait skin pastel filter",
        categories: &[FilterTreeChild::Ccd, FilterTreeChild::PhotoBooth],
        pro: true,
        commercial_free: true,
        bg_rgb: [132, 118, 144],
        tint_rgb: [242, 182, 202],
        grade: FilterColorGradeKind::WarmCream,
        default_intensity_pct: 70.0,
    },
    FilterItemSpec {
        id: "flt_cobalt_pop",
        title: "Cobalt Pop",
        keywords: "cobalt pop natural ocean vivid blue portrait filter",
        categories: &[FilterTreeChild::Natural, FilterTreeChild::Mobile],
        pro: true,
        commercial_free: false,
        bg_rgb: [72, 118, 164],
        tint_rgb: [96, 164, 244],
        grade: FilterColorGradeKind::VibrantPop,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_sheer_pink",
        title: "Sheer Pink",
        keywords: "sheer pink natural ocean skin soft beach filter",
        categories: &[
            FilterTreeChild::Natural,
            FilterTreeChild::Beach,
            FilterTreeChild::Pet,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [128, 134, 146],
        tint_rgb: [244, 192, 208],
        grade: FilterColorGradeKind::WarmCream,
        default_intensity_pct: 70.0,
    },
    FilterItemSpec {
        id: "flt_soft_blush",
        title: "Soft Blush",
        keywords: "soft blush natural food warm glow skin filter",
        categories: &[FilterTreeChild::Natural, FilterTreeChild::Food],
        pro: true,
        commercial_free: true,
        bg_rgb: [138, 116, 118],
        tint_rgb: [246, 172, 162],
        grade: FilterColorGradeKind::WarmCream,
        default_intensity_pct: 65.0,
    },
    FilterItemSpec {
        id: "flt_vintage_glow",
        title: "Vintage Glow",
        keywords: "vintage glow creamy pet food cozy soft filter",
        categories: &[
            FilterTreeChild::Creamy,
            FilterTreeChild::Pet,
            FilterTreeChild::Food,
        ],
        pro: true,
        commercial_free: false,
        bg_rgb: [112, 102, 92],
        tint_rgb: [244, 212, 164],
        grade: FilterColorGradeKind::WarmCream,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_cloudy_mist",
        title: "Cloudy Mist",
        keywords: "cloudy mist creamy bright soft finish matte filter",
        categories: &[FilterTreeChild::Creamy, FilterTreeChild::Finish],
        pro: true,
        commercial_free: true,
        bg_rgb: [118, 126, 134],
        tint_rgb: [224, 232, 238],
        grade: FilterColorGradeKind::WarmCream,
        default_intensity_pct: 65.0,
    },
    FilterItemSpec {
        id: "flt_classy_noir",
        title: "Classy Noir",
        keywords: "classy noir digital black white fashion editorial filter",
        categories: &[FilterTreeChild::Digital, FilterTreeChild::Finish],
        pro: true,
        commercial_free: false,
        bg_rgb: [58, 60, 66],
        tint_rgb: [212, 214, 222],
        grade: FilterColorGradeKind::DigitalNoir,
        default_intensity_pct: 80.0,
    },
    FilterItemSpec {
        id: "flt_cinematic_blue",
        title: "Cinematic Blue",
        keywords: "cinematic blue digital fashion crisp sky action filter",
        categories: &[FilterTreeChild::Digital, FilterTreeChild::Action],
        pro: true,
        commercial_free: true,
        bg_rgb: [46, 102, 152],
        tint_rgb: [82, 168, 242],
        grade: FilterColorGradeKind::DigitalNoir,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_cinematic_mood",
        title: "Cinematic Mood",
        keywords: "cinematic mood digital action rich teal contrast filter",
        categories: &[FilterTreeChild::Digital, FilterTreeChild::Action],
        pro: true,
        commercial_free: true,
        bg_rgb: [54, 106, 146],
        tint_rgb: [112, 184, 228],
        grade: FilterColorGradeKind::TealFilm,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_mocha_film",
        title: "Mocha Film",
        keywords: "mocha film brown espresso cinema travel analog filter",
        categories: &[FilterTreeChild::Film, FilterTreeChild::Food],
        pro: true,
        commercial_free: false,
        bg_rgb: [122, 104, 92],
        tint_rgb: [214, 174, 144],
        grade: FilterColorGradeKind::VintageGrain,
        default_intensity_pct: 80.0,
    },
    FilterItemSpec {
        id: "flt_fantasyland",
        title: "Fantasyland",
        keywords: "fantasyland film warm cinema orange shadow filter",
        categories: &[FilterTreeChild::Film, FilterTreeChild::Action],
        pro: true,
        commercial_free: true,
        bg_rgb: [128, 102, 62],
        tint_rgb: [242, 184, 88],
        grade: FilterColorGradeKind::WarmSun,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_golden_peak",
        title: "Golden Peak",
        keywords: "golden peak film landscape cabin forest sun filter",
        categories: &[FilterTreeChild::Film, FilterTreeChild::Landscape],
        pro: true,
        commercial_free: true,
        bg_rgb: [116, 106, 62],
        tint_rgb: [244, 206, 98],
        grade: FilterColorGradeKind::WarmSun,
        default_intensity_pct: 80.0,
    },
    FilterItemSpec {
        id: "flt_golden_sunset",
        title: "Golden Sunset",
        keywords: "golden sunset sundown palm orange sky beach filter",
        categories: &[FilterTreeChild::Sundown, FilterTreeChild::Beach],
        pro: true,
        commercial_free: false,
        bg_rgb: [164, 96, 56],
        tint_rgb: [252, 144, 68],
        grade: FilterColorGradeKind::WarmSun,
        default_intensity_pct: 85.0,
    },
    FilterItemSpec {
        id: "flt_empty_platform",
        title: "Empty Platform",
        keywords: "empty platform sundown dusk mobile quiet blue orange filter",
        categories: &[FilterTreeChild::Sundown, FilterTreeChild::Mobile],
        pro: true,
        commercial_free: true,
        bg_rgb: [72, 74, 82],
        tint_rgb: [192, 168, 148],
        grade: FilterColorGradeKind::TealFilm,
        default_intensity_pct: 70.0,
    },
    FilterItemSpec {
        id: "flt_lemon_shore",
        title: "Lemon Shore",
        keywords: "lemon shore sundown beach bright yellow summer filter",
        categories: &[FilterTreeChild::Sundown, FilterTreeChild::Beach],
        pro: true,
        commercial_free: true,
        bg_rgb: [88, 92, 86],
        tint_rgb: [242, 224, 118],
        grade: FilterColorGradeKind::VibrantPop,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_pink_dream",
        title: "Pink Dream",
        keywords: "pink dream early 2000s y2k violet pop pastel filter",
        categories: &[FilterTreeChild::Early2000s, FilterTreeChild::PhotoBooth],
        pro: true,
        commercial_free: false,
        bg_rgb: [112, 84, 116],
        tint_rgb: [244, 132, 198],
        grade: FilterColorGradeKind::Early2000s,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_dark_crimson",
        title: "Dark Crimson",
        keywords: "dark crimson early 2000s y2k burgundy dramatic filter",
        categories: &[FilterTreeChild::Early2000s, FilterTreeChild::Pet],
        pro: true,
        commercial_free: true,
        bg_rgb: [94, 48, 56],
        tint_rgb: [212, 72, 92],
        grade: FilterColorGradeKind::Early2000s,
        default_intensity_pct: 80.0,
    },
    FilterItemSpec {
        id: "flt_cool_berry",
        title: "Cool Berry",
        keywords: "cool berry early 2000s y2k plum neon purple filter",
        categories: &[FilterTreeChild::Early2000s, FilterTreeChild::Mobile],
        pro: false,
        commercial_free: true,
        bg_rgb: [76, 68, 98],
        tint_rgb: [168, 124, 242],
        grade: FilterColorGradeKind::Early2000s,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_cold_thriller",
        title: "Cold Thriller",
        keywords: "cold thriller flash cool road crisp mirror blue filter",
        categories: &[FilterTreeChild::Flash, FilterTreeChild::Action],
        pro: true,
        commercial_free: false,
        bg_rgb: [74, 114, 146],
        tint_rgb: [118, 194, 244],
        grade: FilterColorGradeKind::FlashStudio,
        default_intensity_pct: 75.0,
    },
    FilterItemSpec {
        id: "flt_latte_flash",
        title: "Latte Flash",
        keywords: "latte flash studio skin clean portrait bright filter",
        categories: &[
            FilterTreeChild::Flash,
            FilterTreeChild::Finish,
            FilterTreeChild::Portrait,
        ],
        pro: true,
        commercial_free: true,
        bg_rgb: [108, 134, 168],
        tint_rgb: [242, 212, 186],
        grade: FilterColorGradeKind::FlashStudio,
        default_intensity_pct: 70.0,
    },
    FilterItemSpec {
        id: "flt_light_dimlit",
        title: "Light Dimlit",
        keywords: "light dimlit flash motorcycle desert warm sunset filter",
        categories: &[FilterTreeChild::Flash, FilterTreeChild::Food],
        pro: false,
        commercial_free: true,
        bg_rgb: [118, 98, 72],
        tint_rgb: [238, 184, 118],
        grade: FilterColorGradeKind::FlashStudio,
        default_intensity_pct: 75.0,
    },
];

/// Iterates across all built-in CapCut 10.0 `Filters` presets (`Featured` .. `Flash`).
pub fn all_filter_presets() -> impl Iterator<Item = &'static FilterItemSpec> {
    FILTER_CATALOG_PRIMARY
        .iter()
        .chain(FILTER_CATALOG_EXTENDED.iter())
}

/// Looks up any CapCut `Filters` preset by stable ID.
#[must_use]
pub fn find_filter_preset(id: &str) -> Option<&'static FilterItemSpec> {
    all_filter_presets().find(|spec| spec.id == id)
}

/// Infers a matching visual color-grade profile and tint color for any live CapCut `10.2.0.4372`
/// filter title when its `preset_id` comes from the runtime `rp.db` catalog rather than the
/// built-in fallback table.
#[must_use]
pub fn infer_filter_grade_for_title(title: &str) -> (FilterColorGradeKind, [u8; 3]) {
    let lower = title.to_ascii_lowercase();
    if lower.contains("mono") || lower.contains("b&w") || lower.contains("black") || lower.contains("grey") || lower.contains("gray") {
        (FilterColorGradeKind::Monochrome, [146, 148, 154])
    } else if lower.contains("noir") || lower.contains("dark") || lower.contains("shadow") || lower.contains("goth") || lower.contains("horror") {
        (FilterColorGradeKind::DigitalNoir, [64, 78, 92])
    } else if lower.contains("night") || lower.contains("neon") || lower.contains("cyber") || lower.contains("disco") {
        (FilterColorGradeKind::NightNeon, [72, 168, 242])
    } else if lower.contains("retro") || lower.contains("vintage") || lower.contains("kodak") || lower.contains("fuji") || lower.contains("film") || lower.contains("grain") {
        (FilterColorGradeKind::VintageGrain, [224, 184, 128])
    } else if lower.contains("ccd") || lower.contains("dv") || lower.contains("vhs") || lower.contains("cam") {
        (FilterColorGradeKind::RetroCcd, [148, 188, 232])
    } else if lower.contains("2000") || lower.contains("y2k") || lower.contains("millennium") {
        (FilterColorGradeKind::Early2000s, [202, 168, 238])
    } else if lower.contains("cream") || lower.contains("latte") || lower.contains("milk") || lower.contains("butter") || lower.contains("soft") || lower.contains("peach") {
        (FilterColorGradeKind::WarmCream, [242, 212, 182])
    } else if lower.contains("warm") || lower.contains("sun") || lower.contains("gold") || lower.contains("autumn") || lower.contains("amber") || lower.contains("christmas") || lower.contains("new year") {
        (FilterColorGradeKind::WarmSun, [244, 184, 114])
    } else if lower.contains("cool") || lower.contains("mint") || lower.contains("ice") || lower.contains("snow") || lower.contains("winter") || lower.contains("blue") || lower.contains("aqua") || lower.contains("sea") || lower.contains("beach") {
        (FilterColorGradeKind::CoolMint, [118, 206, 236])
    } else if lower.contains("flash") || lower.contains("hd") || lower.contains("4k") || lower.contains("clear") || lower.contains("clean") || lower.contains("bright") || lower.contains("studio") {
        (FilterColorGradeKind::FlashStudio, [228, 236, 248])
    } else if lower.contains("food") || lower.contains("vivid") || lower.contains("pop") || lower.contains("fresh") || lower.contains("vibrant") || lower.contains("pet") {
        (FilterColorGradeKind::VibrantPop, [248, 194, 134])
    } else {
        (FilterColorGradeKind::TealFilm, [0, 212, 224])
    }
}

/// Filters built-in `Filters` presets by optional category, search query, and `Commercial` flag.
#[must_use]
pub fn filter_filters_catalog(
    category: Option<FilterTreeChild>,
    query: &str,
    commercial_only: bool,
) -> Vec<&'static FilterItemSpec> {
    let q = query.trim().to_ascii_lowercase();
    all_filter_presets()
        .filter(|spec| category.map_or(true, |c| spec.categories.contains(&c)))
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
