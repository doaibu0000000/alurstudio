//! CapCut 10.0 `Transitions` tab domain catalogs (`Trending` .. `Mask`),
//! cut-point interpolation descriptors, and filtering/lookup helpers.

use capcut_core::editor::TransitionTreeChild;

/// Shader/interpolation family rendered at the Timeline clip cut boundary in Player preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransitionShaderKind {
    CardSpin,
    InterlaceFade,
    PolaroidTilt,
    PullIn,
    CrossMix,
    SplitSlide,
    ZipFlip,
    LightFlash,
    GrayoutSwipe,
    ShadowOut,
    CameraZoom,
    Tunnel3d,
    BlurMorph,
    SlashWipe,
    GlitchWeave,
    SwirlWarp,
    RadialMask,
}

/// Static preset metadata for a CapCut 10.0 `Transitions` card.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransitionItemSpec {
    pub id: &'static str,
    pub title: &'static str,
    pub keywords: &'static str,
    pub categories: &'static [TransitionTreeChild],
    pub pro: bool,
    pub commercial_free: bool,
    pub bg_rgb: [u8; 3],
    pub accent_rgb: [u8; 3],
    pub shader: TransitionShaderKind,
    pub default_duration_secs: f64,
}

/// Built-in CapCut 10.0 `Transitions` presets covering all 18 sidebar categories (`vid_306`).
pub const TRANSITION_CATALOG: &[TransitionItemSpec] = &[
    TransitionItemSpec {
        id: "tr_card_spin",
        title: "Card Spin",
        keywords: "card spin 3d trending flip city rotate transition",
        categories: &[TransitionTreeChild::Trending, TransitionTreeChild::D3],
        pro: true,
        commercial_free: false,
        bg_rgb: [74, 88, 108],
        accent_rgb: [152, 184, 218],
        shader: TransitionShaderKind::CardSpin,
        default_duration_secs: 0.6,
    },
    TransitionItemSpec {
        id: "tr_interlace_fade",
        title: "Interlace Fade",
        keywords: "interlace fade trending dissolve weave overlay transition",
        categories: &[
            TransitionTreeChild::Trending,
            TransitionTreeChild::Overlay,
            TransitionTreeChild::Classic,
        ],
        pro: true,
        commercial_free: false,
        bg_rgb: [96, 128, 148],
        accent_rgb: [124, 166, 98],
        shader: TransitionShaderKind::InterlaceFade,
        default_duration_secs: 0.6,
    },
    TransitionItemSpec {
        id: "tr_polaroid_tilt",
        title: "Polaroid Tilt",
        keywords: "polaroid tilt trending slide camera retro transition",
        categories: &[
            TransitionTreeChild::Trending,
            TransitionTreeChild::Slide,
            TransitionTreeChild::Classic,
        ],
        pro: true,
        commercial_free: false,
        bg_rgb: [92, 124, 146],
        accent_rgb: [228, 224, 212],
        shader: TransitionShaderKind::PolaroidTilt,
        default_duration_secs: 0.7,
    },
    TransitionItemSpec {
        id: "tr_pull_in",
        title: "Pull In",
        keywords: "pull in trending camera zoom hits blur transition",
        categories: &[
            TransitionTreeChild::Trending,
            TransitionTreeChild::Camera,
            TransitionTreeChild::Hits,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [36, 44, 62],
        accent_rgb: [0, 212, 224],
        shader: TransitionShaderKind::PullIn,
        default_duration_secs: 0.5,
    },
    TransitionItemSpec {
        id: "tr_teddy_tear",
        title: "Teddy Tear",
        keywords: "teddy tear haidudu butterbear maltese bduck paper rip transition",
        categories: &[
            TransitionTreeChild::Haidudu,
            TransitionTreeChild::Butterbear,
            TransitionTreeChild::Maltese,
            TransitionTreeChild::BDuck,
            TransitionTreeChild::Trending,
        ],
        pro: true,
        commercial_free: true,
        bg_rgb: [98, 92, 102],
        accent_rgb: [238, 194, 124],
        shader: TransitionShaderKind::SlashWipe,
        default_duration_secs: 0.8,
    },
    TransitionItemSpec {
        id: "tr_camera_swap",
        title: "Camera Swap",
        keywords: "camera swap butterbear new year switch transition",
        categories: &[
            TransitionTreeChild::Butterbear,
            TransitionTreeChild::NewYear,
            TransitionTreeChild::Camera,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [82, 86, 94],
        accent_rgb: [244, 174, 96],
        shader: TransitionShaderKind::CameraZoom,
        default_duration_secs: 0.6,
    },
    TransitionItemSpec {
        id: "tr_snow_bear",
        title: "Snow Bear",
        keywords: "snow bear butterbear maltese new year winter transition",
        categories: &[
            TransitionTreeChild::Butterbear,
            TransitionTreeChild::Maltese,
            TransitionTreeChild::NewYear,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [90, 96, 108],
        accent_rgb: [228, 240, 255],
        shader: TransitionShaderKind::CrossMix,
        default_duration_secs: 0.7,
    },
    TransitionItemSpec {
        id: "tr_3split_slide",
        title: "3-split Slide",
        keywords: "3 split slide new hits multi panel transition",
        categories: &[
            TransitionTreeChild::New,
            TransitionTreeChild::Hits,
            TransitionTreeChild::Slide,
        ],
        pro: true,
        commercial_free: false,
        bg_rgb: [122, 152, 184],
        accent_rgb: [232, 240, 248],
        shader: TransitionShaderKind::SplitSlide,
        default_duration_secs: 0.6,
    },
    TransitionItemSpec {
        id: "tr_zip_flip",
        title: "Zip Flip",
        keywords: "zip flip new 3d fashion fold transition",
        categories: &[TransitionTreeChild::New, TransitionTreeChild::D3],
        pro: false,
        commercial_free: true,
        bg_rgb: [164, 158, 166],
        accent_rgb: [52, 54, 62],
        shader: TransitionShaderKind::ZipFlip,
        default_duration_secs: 0.6,
    },
    TransitionItemSpec {
        id: "tr_pink_envelope",
        title: "Pink Envelope",
        keywords: "pink envelope new bduck cute letter transition",
        categories: &[
            TransitionTreeChild::New,
            TransitionTreeChild::BDuck,
            TransitionTreeChild::Basic,
        ],
        pro: true,
        commercial_free: false,
        bg_rgb: [108, 118, 134],
        accent_rgb: [242, 136, 176],
        shader: TransitionShaderKind::SplitSlide,
        default_duration_secs: 0.7,
    },
    TransitionItemSpec {
        id: "tr_roll_flash",
        title: "Roll Flash",
        keywords: "roll flash overlay light exposure dissolve transition",
        categories: &[TransitionTreeChild::Overlay, TransitionTreeChild::Light],
        pro: true,
        commercial_free: false,
        bg_rgb: [124, 142, 156],
        accent_rgb: [255, 242, 198],
        shader: TransitionShaderKind::LightFlash,
        default_duration_secs: 0.5,
    },
    TransitionItemSpec {
        id: "tr_grayout_swipe",
        title: "Gray-out Swipe",
        keywords: "gray out swipe overlay monochrome wipe transition",
        categories: &[TransitionTreeChild::Overlay, TransitionTreeChild::Basic],
        pro: false,
        commercial_free: true,
        bg_rgb: [112, 122, 116],
        accent_rgb: [188, 194, 186],
        shader: TransitionShaderKind::GrayoutSwipe,
        default_duration_secs: 0.6,
    },
    TransitionItemSpec {
        id: "tr_shadow_fade_out",
        title: "Shadow Fade OUT",
        keywords: "shadow fade out overlay light classic black transition",
        categories: &[
            TransitionTreeChild::Overlay,
            TransitionTreeChild::Light,
            TransitionTreeChild::Classic,
        ],
        pro: true,
        commercial_free: true,
        bg_rgb: [132, 126, 118],
        accent_rgb: [24, 24, 28],
        shader: TransitionShaderKind::ShadowOut,
        default_duration_secs: 0.7,
    },
    TransitionItemSpec {
        id: "tr_calendar_flip",
        title: "Calendar Flip",
        keywords: "calendar flip camera page turn motion transition",
        categories: &[TransitionTreeChild::Camera, TransitionTreeChild::Hits],
        pro: true,
        commercial_free: false,
        bg_rgb: [138, 148, 162],
        accent_rgb: [232, 236, 242],
        shader: TransitionShaderKind::CardSpin,
        default_duration_secs: 0.6,
    },
    TransitionItemSpec {
        id: "tr_shockwave",
        title: "Shockwave",
        keywords: "shockwave camera distortion pulse ripple zoom transition",
        categories: &[
            TransitionTreeChild::Camera,
            TransitionTreeChild::Distortion,
        ],
        pro: false,
        commercial_free: true,
        bg_rgb: [114, 128, 144],
        accent_rgb: [122, 224, 248],
        shader: TransitionShaderKind::CameraZoom,
        default_duration_secs: 0.5,
    },
    TransitionItemSpec {
        id: "tr_ghost_zoom",
        title: "Ghost Zoom",
        keywords: "ghost zoom camera motion echo pull in transition",
        categories: &[TransitionTreeChild::Camera, TransitionTreeChild::Trending],
        pro: true,
        commercial_free: true,
        bg_rgb: [122, 134, 150],
        accent_rgb: [212, 222, 238],
        shader: TransitionShaderKind::PullIn,
        default_duration_secs: 0.6,
    },
    TransitionItemSpec {
        id: "tr_fuzz_wave",
        title: "Fuzz Wave",
        keywords: "fuzz wave 3d warp depth cube transition",
        categories: &[TransitionTreeChild::D3],
        pro: true,
        commercial_free: false,
        bg_rgb: [72, 74, 80],
        accent_rgb: [176, 152, 244],
        shader: TransitionShaderKind::Tunnel3d,
        default_duration_secs: 0.7,
    },
    TransitionItemSpec {
        id: "tr_sandwich_cut",
        title: "Sandwich Cut",
        keywords: "sandwich cut 3d split flip layers transition",
        categories: &[TransitionTreeChild::D3, TransitionTreeChild::Basic],
        pro: true,
        commercial_free: false,
        bg_rgb: [68, 72, 78],
        accent_rgb: [242, 198, 92],
        shader: TransitionShaderKind::CardSpin,
        default_duration_secs: 0.6,
    },
    TransitionItemSpec {
        id: "tr_twist_tunnel",
        title: "Twist Tunnel",
        keywords: "twist tunnel 3d vortex spiral transition",
        categories: &[TransitionTreeChild::D3, TransitionTreeChild::Distortion],
        pro: true,
        commercial_free: true,
        bg_rgb: [64, 68, 76],
        accent_rgb: [114, 212, 238],
        shader: TransitionShaderKind::Tunnel3d,
        default_duration_secs: 0.7,
    },
    TransitionItemSpec {
        id: "tr_motion_blur",
        title: "Motion Blur",
        keywords: "motion blur speed smooth camera whip transition",
        categories: &[TransitionTreeChild::Blur, TransitionTreeChild::Hits],
        pro: true,
        commercial_free: false,
        bg_rgb: [132, 146, 156],
        accent_rgb: [224, 232, 238],
        shader: TransitionShaderKind::BlurMorph,
        default_duration_secs: 0.5,
    },
    TransitionItemSpec {
        id: "tr_blur_morph",
        title: "Blur Morph",
        keywords: "blur morph smooth dissolve soft blend transition",
        categories: &[TransitionTreeChild::Blur, TransitionTreeChild::Classic],
        pro: false,
        commercial_free: true,
        bg_rgb: [126, 142, 152],
        accent_rgb: [212, 224, 236],
        shader: TransitionShaderKind::BlurMorph,
        default_duration_secs: 0.6,
    },
    TransitionItemSpec {
        id: "tr_flipping_frames",
        title: "Flipping Frames",
        keywords: "flipping frames blur card wipe slide transition",
        categories: &[TransitionTreeChild::Blur, TransitionTreeChild::Slide],
        pro: true,
        commercial_free: true,
        bg_rgb: [118, 134, 146],
        accent_rgb: [236, 214, 176],
        shader: TransitionShaderKind::PolaroidTilt,
        default_duration_secs: 0.6,
    },
    TransitionItemSpec {
        id: "tr_card_sweep",
        title: "Card Sweep",
        keywords: "card sweep basic clean wipe transition",
        categories: &[TransitionTreeChild::Basic],
        pro: true,
        commercial_free: false,
        bg_rgb: [68, 70, 76],
        accent_rgb: [216, 220, 228],
        shader: TransitionShaderKind::SlashWipe,
        default_duration_secs: 0.5,
    },
    TransitionItemSpec {
        id: "tr_split_overlay",
        title: "Split Overlay",
        keywords: "split overlay basic dual panel mix transition",
        categories: &[TransitionTreeChild::Basic, TransitionTreeChild::Overlay],
        pro: false,
        commercial_free: true,
        bg_rgb: [64, 66, 72],
        accent_rgb: [0, 206, 218],
        shader: TransitionShaderKind::SplitSlide,
        default_duration_secs: 0.5,
    },
    TransitionItemSpec {
        id: "tr_slash_wipe",
        title: "Slash Wipe",
        keywords: "slash wipe basic diagonal slice transition",
        categories: &[TransitionTreeChild::Basic],
        pro: false,
        commercial_free: true,
        bg_rgb: [60, 62, 68],
        accent_rgb: [244, 118, 142],
        shader: TransitionShaderKind::SlashWipe,
        default_duration_secs: 0.5,
    },
    TransitionItemSpec {
        id: "tr_split_apart",
        title: "Split Apart",
        keywords: "split apart slide push curtain reveal transition",
        categories: &[TransitionTreeChild::Slide],
        pro: true,
        commercial_free: false,
        bg_rgb: [112, 144, 166],
        accent_rgb: [242, 246, 250],
        shader: TransitionShaderKind::SplitSlide,
        default_duration_secs: 0.6,
    },
    TransitionItemSpec {
        id: "tr_cute_green",
        title: "Cute & Green",
        keywords: "cute green slide bduck fresh wipe transition",
        categories: &[TransitionTreeChild::Slide, TransitionTreeChild::BDuck],
        pro: false,
        commercial_free: true,
        bg_rgb: [104, 146, 134],
        accent_rgb: [148, 226, 164],
        shader: TransitionShaderKind::SplitSlide,
        default_duration_secs: 0.6,
    },
    TransitionItemSpec {
        id: "tr_dotted_lines",
        title: "Dotted Lines",
        keywords: "dotted lines slide graphic border transition",
        categories: &[TransitionTreeChild::Slide, TransitionTreeChild::NewYear],
        pro: true,
        commercial_free: true,
        bg_rgb: [118, 148, 170],
        accent_rgb: [252, 212, 108],
        shader: TransitionShaderKind::InterlaceFade,
        default_duration_secs: 0.6,
    },
    TransitionItemSpec {
        id: "tr_vertical_weave",
        title: "Vertical Weave",
        keywords: "vertical weave glitch digital stripe scan transition",
        categories: &[TransitionTreeChild::Glitch],
        pro: true,
        commercial_free: false,
        bg_rgb: [94, 148, 172],
        accent_rgb: [0, 228, 242],
        shader: TransitionShaderKind::GlitchWeave,
        default_duration_secs: 0.5,
    },
    TransitionItemSpec {
        id: "tr_takeover",
        title: "Takeover",
        keywords: "takeover glitch neon cyberpunk static transition",
        categories: &[TransitionTreeChild::Glitch, TransitionTreeChild::New],
        pro: false,
        commercial_free: true,
        bg_rgb: [58, 60, 68],
        accent_rgb: [244, 72, 138],
        shader: TransitionShaderKind::GlitchWeave,
        default_duration_secs: 0.5,
    },
    TransitionItemSpec {
        id: "tr_rgb_jitter_switch",
        title: "RGB Jitter Switch",
        keywords: "rgb jitter switch glitch chromatic shift transition",
        categories: &[TransitionTreeChild::Glitch],
        pro: false,
        commercial_free: true,
        bg_rgb: [96, 152, 174],
        accent_rgb: [238, 86, 128],
        shader: TransitionShaderKind::GlitchWeave,
        default_duration_secs: 0.45,
    },
    TransitionItemSpec {
        id: "tr_triangle_swirl",
        title: "Triangle Swirl",
        keywords: "triangle swirl distortion prism twist warp transition",
        categories: &[TransitionTreeChild::Distortion],
        pro: false,
        commercial_free: true,
        bg_rgb: [152, 148, 154],
        accent_rgb: [118, 204, 246],
        shader: TransitionShaderKind::SwirlWarp,
        default_duration_secs: 0.6,
    },
    TransitionItemSpec {
        id: "tr_water_ripple",
        title: "Water Ripple",
        keywords: "water ripple distortion wave liquid transition",
        categories: &[TransitionTreeChild::Distortion],
        pro: true,
        commercial_free: false,
        bg_rgb: [72, 74, 80],
        accent_rgb: [104, 198, 244],
        shader: TransitionShaderKind::SwirlWarp,
        default_duration_secs: 0.7,
    },
    TransitionItemSpec {
        id: "tr_spiral_warp",
        title: "Spiral Warp",
        keywords: "spiral warp distortion spin vortex transition",
        categories: &[TransitionTreeChild::Distortion, TransitionTreeChild::D3],
        pro: true,
        commercial_free: true,
        bg_rgb: [68, 70, 78],
        accent_rgb: [184, 148, 248],
        shader: TransitionShaderKind::SwirlWarp,
        default_duration_secs: 0.6,
    },
    TransitionItemSpec {
        id: "tr_pisces_card",
        title: "Pisces Card",
        keywords: "pisces card mask mountain reveal shape transition",
        categories: &[TransitionTreeChild::Mask],
        pro: true,
        commercial_free: false,
        bg_rgb: [112, 126, 138],
        accent_rgb: [232, 236, 244],
        shader: TransitionShaderKind::RadialMask,
        default_duration_secs: 0.6,
    },
    TransitionItemSpec {
        id: "tr_ink_blast",
        title: "Ink Blast",
        keywords: "ink blast mask splash reveal wipe transition",
        categories: &[TransitionTreeChild::Mask, TransitionTreeChild::Hits],
        pro: false,
        commercial_free: true,
        bg_rgb: [102, 114, 126],
        accent_rgb: [36, 38, 46],
        shader: TransitionShaderKind::RadialMask,
        default_duration_secs: 0.7,
    },
    TransitionItemSpec {
        id: "tr_heart_haze",
        title: "Heart Haze",
        keywords: "heart haze mask romantic bokeh light wipe transition",
        categories: &[TransitionTreeChild::Mask, TransitionTreeChild::Light],
        pro: true,
        commercial_free: true,
        bg_rgb: [122, 132, 144],
        accent_rgb: [246, 152, 182],
        shader: TransitionShaderKind::RadialMask,
        default_duration_secs: 0.7,
    },
];

/// Filters CapCut 10.0 `Transitions` presets by optional leaf category, search query, and `Commercial` flag.
#[must_use]
pub fn filter_transitions_catalog(
    category: Option<TransitionTreeChild>,
    query: &str,
    commercial_only: bool,
) -> Vec<&'static TransitionItemSpec> {
    let q = query.trim().to_ascii_lowercase();
    TRANSITION_CATALOG
        .iter()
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

/// Looks up a CapCut `Transitions` preset by stable ID.
#[must_use]
pub fn find_transition_preset(id: &str) -> Option<&'static TransitionItemSpec> {
    TRANSITION_CATALOG.iter().find(|spec| spec.id == id)
}

/// Infers a matching visual transition shader and accent color for any live CapCut `10.2.0.4372`
/// transition title when its `preset_id` comes from the runtime `rp.db` catalog rather than the
/// built-in fallback table.
#[must_use]
pub fn infer_transition_visual_for_title(title: &str) -> (TransitionShaderKind, [u8; 3]) {
    let lower = title.to_ascii_lowercase();
    if lower.contains("glitch") || lower.contains("rgb") || lower.contains("tv") || lower.contains("static") {
        (TransitionShaderKind::GlitchWeave, [0, 224, 240])
    } else if lower.contains("flash") || lower.contains("light") || lower.contains("glow") || lower.contains("burn") || lower.contains("flare") || lower.contains("white") {
        (TransitionShaderKind::LightFlash, [252, 232, 168])
    } else if lower.contains("black") || lower.contains("shadow") || lower.contains("dark") || lower.contains("fade out") {
        (TransitionShaderKind::ShadowOut, [34, 42, 60])
    } else if lower.contains("blur") || lower.contains("haze") || lower.contains("focus") || lower.contains("dream") {
        (TransitionShaderKind::BlurMorph, [168, 206, 242])
    } else if lower.contains("zoom") || lower.contains("pull") || lower.contains("camera") || lower.contains("snap") || lower.contains("shake") || lower.contains("punch") {
        (TransitionShaderKind::PullIn, [0, 212, 224])
    } else if lower.contains("slide") || lower.contains("wipe") || lower.contains("swipe") || lower.contains("split") || lower.contains("push") || lower.contains("tear") {
        (TransitionShaderKind::SplitSlide, [118, 216, 238])
    } else if lower.contains("spin") || lower.contains("flip") || lower.contains("rotate") || lower.contains("card") || lower.contains("turn") || lower.contains("cube") {
        (TransitionShaderKind::CardSpin, [152, 184, 218])
    } else if lower.contains("mask") || lower.contains("circle") || lower.contains("heart") || lower.contains("star") || lower.contains("iris") || lower.contains("shape") {
        (TransitionShaderKind::RadialMask, [238, 178, 224])
    } else if lower.contains("warp") || lower.contains("ripple") || lower.contains("wave") || lower.contains("swirl") || lower.contains("vortex") || lower.contains("distort") {
        (TransitionShaderKind::SwirlWarp, [144, 198, 248])
    } else if lower.contains("3d") || lower.contains("tunnel") || lower.contains("portal") {
        (TransitionShaderKind::Tunnel3d, [184, 148, 248])
    } else {
        (TransitionShaderKind::CrossMix, [0, 212, 224])
    }
}
