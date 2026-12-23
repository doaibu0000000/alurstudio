//! CapCut Desktop 10.0 `Audio > Voice changer > Voice filters` catalog and FFmpeg DSP compiler.
//!
//! Extracted and verified via REA from CapCut 10.0.0.4298 (`ressdk_db` `voice-change` pages +
//! `Cache/effect/*/mdsp_preset.json` + `AudioEffectSettingSubView.qml` + `Resources/po/en.po`).

/// Adjustable parameter kind shown in CapCut 10.0 `AudioEffectSettingSubView.qml` `controlRect`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceFilterParamKind {
    Strength,
    Noise,
    Quantity,
    Frequency,
    Amplitude,
    Pitch,
    Timbre,
}

/// Single slider specification for a CapCut 10.0 Voice filter (`0..=100`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceFilterParamSpec {
    pub kind: VoiceFilterParamKind,
    pub label: &'static str,
    pub default_pct: u8,
}

/// One CapCut Desktop 10.0 `Audio > Voice changer > Voice filters` preset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoiceFilterPreset {
    /// Stable CapCut effect ID (`"original"` for card 0).
    pub id: &'static str,
    /// Exact CapCut 10.0 display title.
    pub title: &'static str,
    /// Shows the purple Pro diamond badge in the top-left corner.
    pub pro: bool,
    /// Included when the `Commercial` license filter is selected (`All` / `Commercial`).
    pub commercial: bool,
    /// Parameter sliders exposed in the `#303030` bottom drawer when selected (0 for `Original`).
    pub params: &'static [VoiceFilterParamSpec],
    /// Base pitch ratio compiled from CapCut MDSP `PitchAndFormantShift` / `TimeDomainPitchShifter`.
    pub base_pitch_ratio: f32,
    /// Validated linear FFmpeg `-af` stage chain compiled from CapCut MDSP `mdsp_preset.json`.
    pub af_chain: &'static str,
}

impl VoiceFilterPreset {
    /// Returns `true` for the `Original` dry bypass card.
    #[must_use]
    pub fn is_original(&self) -> bool {
        self.id == "original"
    }

    /// Default percentage (`0.0..=100.0`) for slider slot `0` or `1`.
    #[must_use]
    pub fn default_param_pct(&self, slot: usize) -> f32 {
        self.params.get(slot).map_or(100.0, |p| f32::from(p.default_pct))
    }
}

const PARAMS_NONE: &[VoiceFilterParamSpec] = &[];
const PARAMS_FREQUENCY_71_AMPLITUDE_90: &[VoiceFilterParamSpec] = &[VoiceFilterParamSpec { kind: VoiceFilterParamKind::Frequency, label: "Frequency", default_pct: 71 }, VoiceFilterParamSpec { kind: VoiceFilterParamKind::Amplitude, label: "Amplitude", default_pct: 90 }];
const PARAMS_PITCH_50: &[VoiceFilterParamSpec] = &[VoiceFilterParamSpec { kind: VoiceFilterParamKind::Pitch, label: "Pitch", default_pct: 50 }];
const PARAMS_QUANTITY_80_STRENGTH_76: &[VoiceFilterParamSpec] = &[VoiceFilterParamSpec { kind: VoiceFilterParamKind::Quantity, label: "Quantity", default_pct: 80 }, VoiceFilterParamSpec { kind: VoiceFilterParamKind::Strength, label: "Strength", default_pct: 76 }];
const PARAMS_STRENGTH_0: &[VoiceFilterParamSpec] = &[VoiceFilterParamSpec { kind: VoiceFilterParamKind::Strength, label: "Strength", default_pct: 0 }];
const PARAMS_STRENGTH_100: &[VoiceFilterParamSpec] = &[VoiceFilterParamSpec { kind: VoiceFilterParamKind::Strength, label: "Strength", default_pct: 100 }];
const PARAMS_STRENGTH_100_NOISE_50: &[VoiceFilterParamSpec] = &[VoiceFilterParamSpec { kind: VoiceFilterParamKind::Strength, label: "Strength", default_pct: 100 }, VoiceFilterParamSpec { kind: VoiceFilterParamKind::Noise, label: "Noise", default_pct: 50 }];
const PARAMS_STRENGTH_100_NOISE_74: &[VoiceFilterParamSpec] = &[VoiceFilterParamSpec { kind: VoiceFilterParamKind::Strength, label: "Strength", default_pct: 100 }, VoiceFilterParamSpec { kind: VoiceFilterParamKind::Noise, label: "Noise", default_pct: 74 }];
const PARAMS_STRENGTH_70: &[VoiceFilterParamSpec] = &[VoiceFilterParamSpec { kind: VoiceFilterParamKind::Strength, label: "Strength", default_pct: 70 }];

/// Exact 149 CapCut Desktop 10.0 `Voice filters` cards (`Original` + 148 MDSP presets).
pub const VOICE_FILTER_CATALOG: [VoiceFilterPreset; 149] = [
    VoiceFilterPreset {
        id: "original",
        title: "Original",
        pro: false,
        commercial: true,
        params: PARAMS_NONE,
        base_pitch_ratio: 1.0,
        af_chain: "",
    },
    VoiceFilterPreset {
        id: "7423685696159748609",
        title: "Full Voice",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "volume=4.1dB,asoftclip=type=tanh,volume=-2.2dB,acompressor=threshold=0.2799:ratio=3.1:attack=0.5:release=100:makeup=2.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7290909345280168449",
        title: "Vocal Enhancement",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "lowshelf=f=81:g=-6.0,highshelf=f=2069:g=-10.0,equalizer=f=1268:t=q:w=0.76:g=6.8,volume=9.0dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7470822580463717637",
        title: "Bad Harmony",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 0.9439,
        af_chain: "aecho=0.8:0.85:22|38|72:0.26|0.18|0.12,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7469678901237730565",
        title: "Guardian Doll",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.189,
        af_chain: "highpass=f=750:p=2,lowpass=f=3000:p=2,aecho=0.8:0.85:50|95|152:0.42|0.31|0.21,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7700856765411282184",
        title: "Harmony Bot",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.511,
        af_chain: "aeval='val(0)*(0.55+0.45*sin(2*PI*130*t))|val(1)*(0.55+0.45*sin(2*PI*130*t))':c=same,bandpass=f=1100:t=q:w=1.2,aecho=0.8:0.85:39|72|114:0.36|0.26|0.17,lowpass=f=8000:p=2,volume=9.3dB,asoftclip=type=tanh,volume=-5.1dB,highpass=f=180:p=2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7665989151044488456",
        title: "Flat Bot",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.35,
        af_chain: "highpass=f=210:p=2,lowpass=f=7800:p=2,lowshelf=f=320:g=-6.5,highshelf=f=9000:g=-2.8,equalizer=f=1800:t=q:w=1.15:g=1.2,equalizer=f=520:t=q:w=1.10:g=-3.2,acompressor=threshold=0.0398:ratio=5.5:attack=2.5:release=90:makeup=2.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7534603975585205520",
        title: "Left Ear",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "pan=stereo|c0=0.5*c0+0.5*c1|c1=0*c1,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7469681106485251383",
        title: "Claps",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100_NOISE_50,
        base_pitch_ratio: 1.0,
        af_chain: "aecho=0.85:0.8:45|95|160:0.45|0.35|0.25,equalizer=f=3200:t=q:w=1.2:g=4.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7021052503919694337",
        title: "Synth",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aeval='val(0)*(0.55+0.45*sin(2*PI*130*t))|val(1)*(0.55+0.45*sin(2*PI*130*t))':c=same,bandpass=f=1100:t=q:w=1.2,acompressor=threshold=0.0794:ratio=12.0:attack=3.0:release=250:makeup=2.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7478609283144322359",
        title: "Divina",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 0.52,
        af_chain: "vibrato=f=6.55:d=0.08,lowpass=f=1458:p=2,chorus=0.7:0.8:12.4|18.0:0.4|0.32:2.13|1.70:0.37|0.30,flanger=delay=9.4:depth=8.0:regen=55:speed=1.34,aecho=0.8:0.85:120|240|392:0.28|0.20|0.14,aecho=0.8:0.75:45:0.12,acompressor=threshold=0.0601:ratio=16.0:attack=0.5:release=100:makeup=2.0,vibrato=f=6.55:d=0.13,chorus=0.7:0.8:7.9|11.4:0.4|0.32:2.96|2.37:1.24|0.99,acompressor=threshold=0.0155:ratio=16.0:attack=0.5:release=100:makeup=2.0,vibrato=f=13.06:d=0.11,chorus=0.7:0.8:7.9|11.4:0.4|0.32:2.96|2.37:1.24|0.99,acompressor=threshold=0.0152:ratio=16.0:attack=0.5:release=100:makeup=2.0,vibrato=f=13.06:d=0.09,chorus=0.7:0.8:7.9|11.4:0.4|0.32:2.96|2.37:1.24|0.99,acompressor=threshold=0.0164:ratio=16.0:attack=0.5:release=100:makeup=2.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7686355157046578449",
        title: "Glitch Wave",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "vibrato=f=7.19:d=0.60,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7700854605160238388",
        title: "Buzz Droid",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.188,
        af_chain: "aeval='val(0)*(0.45+0.55*sin(2*PI*180.0*t))|val(1)*(0.45+0.55*sin(2*PI*180.0*t))':c=same,aecho=0.8:0.85:59|101|154:0.36|0.26|0.17,highpass=f=65:p=2,lowshelf=f=180:g=-3.6,equalizer=f=2400:t=q:w=0.80:g=8.0,highshelf=f=4200:g=7.9,volume=5.1dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7527145729714933009",
        title: "Flute Converter",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.95,
        af_chain: "aeval='val(0)*(0.55+0.45*sin(2*PI*130*t))|val(1)*(0.55+0.45*sin(2*PI*130*t))':c=same,bandpass=f=1100:t=q:w=1.2,acompressor=threshold=0.1259:ratio=2.6:attack=0.5:release=100:makeup=2.0,aecho=0.8:0.85:96|186|300:0.18|0.13|0.09,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7495602511638842625",
        title: "Fuller Voice",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "equalizer=f=1500:t=q:w=1.00:g=-2.7,equalizer=f=250:t=q:w=1.00:g=3.6,equalizer=f=2500:t=q:w=1.00:g=-1.8,equalizer=f=1000:t=q:w=1.00:g=-3.4,equalizer=f=2000:t=q:w=1.00:g=-6.4,equalizer=f=4000:t=q:w=1.00:g=-2.2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7294188312237969921",
        title: "Loudspeaker",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "highpass=f=180:p=2,acompressor=threshold=0.1995:ratio=4.0:attack=19.4:release=53:makeup=2.0,volume=6.2dB,asoftclip=type=tanh,volume=-3.4dB,highpass=f=600:p=2,lowpass=f=4000:p=2,equalizer=f=2300:t=q:w=1.23:g=3.0,equalizer=f=10000:t=q:w=1.09:g=3.0,aecho=0.8:0.85:105|204|331:0.34|0.25|0.17,aecho=0.8:0.75:25|40:0.12|0.12,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7495597434429639952",
        title: "Voice Focus",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "lowshelf=f=150:g=6.8,equalizer=f=250:t=q:w=1.00:g=9.2,equalizer=f=500:t=q:w=1.00:g=5.3,equalizer=f=1000:t=q:w=1.00:g=2.9,equalizer=f=2000:t=q:w=1.00:g=3.1,equalizer=f=3000:t=q:w=1.00:g=1.9,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7700845608516603157",
        title: "Shapeshifter Bot",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 0.587,
        af_chain: "aecho=0.8:0.85:63|110|170:0.36|0.26|0.17,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7677850298680872212",
        title: "Cyber Singer",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 0.873,
        af_chain: "aeval='val(0)*(0.55+0.45*sin(2*PI*130*t))|val(1)*(0.55+0.45*sin(2*PI*130*t))':c=same,bandpass=f=1100:t=q:w=1.2,volume=9.0dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7021052523762946561",
        title: "Echo",
        pro: true,
        commercial: true,
        params: PARAMS_QUANTITY_80_STRENGTH_76,
        base_pitch_ratio: 1.0,
        af_chain: "aecho=0.8:0.75:250|25:0.32|0.18,aecho=0.8:0.85:122|241|390:0.18|0.13|0.09,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7495597434429623568",
        title: "Crystal Clear",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "equalizer=f=3000:t=q:w=1.00:g=3.3,equalizer=f=250:t=q:w=1.00:g=4.5,equalizer=f=500:t=q:w=1.00:g=3.5,equalizer=f=1000:t=q:w=1.00:g=3.9,equalizer=f=2000:t=q:w=1.00:g=6.3,equalizer=f=4000:t=q:w=1.00:g=3.6,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7469671392296881413",
        title: "Broken Mic",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "volume=16.5dB,asoftclip=type=hard,acrusher=bits=6:samples=2:mix=0.49,volume=-9.1dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7423685388088119825",
        title: "Wispy",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "equalizer=f=70:t=q:w=1.00:g=2.7,equalizer=f=150:t=q:w=1.00:g=3.3,equalizer=f=250:t=q:w=0.53:g=3.0,equalizer=f=500:t=q:w=1.00:g=3.6,equalizer=f=1000:t=q:w=1.00:g=2.3,equalizer=f=2000:t=q:w=1.00:g=3.3,aecho=0.8:0.85:37|68|107:0.36|0.26|0.17,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7665993373202795796",
        title: "PA Announcer",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aecho=0.8:0.75:185|305:0.37|0.30,equalizer=f=1200:t=q:w=1.00:g=1.6,equalizer=f=3100:t=q:w=1.25:g=2.4,lowpass=f=6500:p=2,volume=6.7dB,asoftclip=type=tanh,volume=-3.7dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7665993783284190471",
        title: "Glitchy",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 0.6105,
        af_chain: "tremolo=f=11.0:d=0.82,aecho=0.8:0.7:65:0.45,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7320193453835424257",
        title: "Teenager",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.122,
        af_chain: "acompressor=threshold=0.7943:ratio=4.0:attack=0.5:release=100:makeup=2.0,equalizer=f=1874:t=q:w=0.54:g=2.3,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7294185669272801794",
        title: "Room",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aecho=0.8:0.85:31|51|76:0.33|0.24|0.16,volume=2.0dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7320193715165729282",
        title: "Cave",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aecho=0.8:0.85:124|244|396:0.19|0.14|0.09,aecho=0.8:0.75:308|440:0.12|0.12,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7294185276493009410",
        title: "Phonograph",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "highshelf=f=88:g=-12.0,highshelf=f=88:g=-12.0,equalizer=f=130:t=q:w=1.30:g=-18.0,equalizer=f=130:t=q:w=1.30:g=-18.0,equalizer=f=1430:t=q:w=0.75:g=18.0,equalizer=f=1430:t=q:w=0.75:g=18.0,acompressor=threshold=0.1778:ratio=3.0:attack=2.0:release=80:makeup=2.0,volume=3.0dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7700846345376124212",
        title: "Echo Titan",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 0.7621,
        af_chain: "aeval='val(0)*(0.45+0.55*sin(2*PI*180.0*t))|val(1)*(0.45+0.55*sin(2*PI*180.0*t))':c=same,aecho=0.8:0.85:88|160|252:0.36|0.26|0.17,aecho=0.8:0.75:25:0.18,highpass=f=65:p=2,lowshelf=f=180:g=-3.6,equalizer=f=2400:t=q:w=0.80:g=8.0,highshelf=f=4200:g=7.9,volume=8.4dB,asoftclip=type=tanh,volume=-4.6dB,volume=1.7dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7677855272966114580",
        title: "Echo Siren",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.95,
        af_chain: "aecho=0.8:0.85:18|38|72:0.24|0.18|0.12,extrastereo=m=1.25,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7419964141579801105",
        title: "Sonic Destructor",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "acompressor=threshold=0.7943:ratio=5.1:attack=0.5:release=100:makeup=2.0,volume=16.2dB,asoftclip=type=hard,acrusher=bits=6:samples=2:mix=0.60,volume=-8.9dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7519711829296286993",
        title: "Super Echo",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aecho=0.8:0.75:391|25:0.67|0.18,aecho=0.8:0.85:76|136|212:0.36|0.26|0.17,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7535360894327393552",
        title: "Via Speaker",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "equalizer=f=487:t=q:w=0.71:g=-4.2,equalizer=f=2000:t=q:w=2.90:g=6.5,equalizer=f=5120:t=q:w=0.71:g=6.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7418494095284245008",
        title: "Wide Spooky Echo",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aecho=0.8:0.75:25:0.78,extrastereo=m=1.65,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7665992456814595335",
        title: "Cute Droid",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.589,
        af_chain: "alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7665987372584275207",
        title: "Studio Mic",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "lowshelf=f=97:g=8.2,lowshelf=f=221:g=13.0,equalizer=f=1202:t=q:w=1.29:g=5.2,equalizer=f=3436:t=q:w=1.00:g=3.5,equalizer=f=5808:t=q:w=1.00:g=5.2,highshelf=f=7448:g=8.6,acompressor=threshold=0.5642:ratio=6.5:attack=0.5:release=100:makeup=2.0,aecho=0.8:0.85:76|136|212:0.36|0.26|0.17,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7409941151446209025",
        title: "Live House",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aecho=0.8:0.85:90|159|247:0.36|0.26|0.17,lowpass=f=11000:p=2,highpass=f=60:p=2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7409941025684197905",
        title: "Concert",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "equalizer=f=60:t=q:w=1.00:g=3.8,equalizer=f=150:t=q:w=1.00:g=-1.8,equalizer=f=250:t=q:w=1.00:g=-4.9,equalizer=f=500:t=q:w=1.00:g=-6.6,equalizer=f=1000:t=q:w=1.00:g=-5.3,equalizer=f=2000:t=q:w=1.00:g=-1.8,aecho=0.8:0.85:25|42|72:0.42|0.31|0.21,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7472639295409392951",
        title: "Military Radio",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "highpass=f=500:p=2,lowpass=f=2000:p=2,volume=16.4dB,asoftclip=type=hard,acrusher=bits=6:samples=2:mix=0.43,volume=-9.0dB,flanger=delay=1.2:depth=1.5:regen=18:speed=0.25,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7470820860002127109",
        title: "Chorus",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aecho=0.8:0.75:50:0.78,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7669725669265280277",
        title: "Skipping",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "tremolo=f=11.0:d=0.82,aecho=0.8:0.7:65:0.45,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7700848876621712661",
        title: "Melody Droid",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "equalizer=f=2400:t=q:w=1.8:g=3.5,flanger=delay=2.0:depth=1.2:regen=25:speed=2.2,lowpass=f=9000:p=2,highpass=f=348:p=2,chorus=0.7:0.8:8.0|11.6:0.4|0.32:0.60|0.48:0.20|0.16,aecho=0.8:0.85:47|80|122:0.36|0.26|0.17,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7470823521296354566",
        title: "Infinite Echoes",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aecho=0.8:0.75:25|25:0.78|0.78,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7272267496520946178",
        title: "Telephone",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_70,
        base_pitch_ratio: 1.0,
        af_chain: "highpass=f=350:p=2,lowpass=f=3000:p=2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7384761158189715969",
        title: "Losing Sanity",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "volume=21.0dB,asoftclip=type=hard,acrusher=bits=5:samples=2:mix=0.45,volume=-11.6dB,aecho=0.8:0.85:76|136|212:0.36|0.26|0.17,lowpass=f=16000:p=2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7425551364584903185",
        title: "Street Anthem",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "highpass=f=144:p=2,equalizer=f=111:t=q:w=0.70:g=2.6,equalizer=f=516:t=q:w=1.46:g=-3.1,equalizer=f=10200:t=q:w=0.71:g=2.9,equalizer=f=2350:t=q:w=0.71:g=1.6,equalizer=f=11100:t=q:w=0.71:g=2.1,acompressor=threshold=0.1122:ratio=6.0:attack=0.5:release=200:makeup=1.0,aecho=0.8:0.75:25|25:0.12|0.12,aecho=0.8:0.85:149|248|374:0.36|0.26|0.17,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7700857335358573876",
        title: "Shadow AI",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 0.9439,
        af_chain: "aeval='val(0)*(0.45+0.55*sin(2*PI*90.0*t))|val(1)*(0.45+0.55*sin(2*PI*90.0*t))':c=same,highshelf=f=3200:g=4.5,aecho=0.8:0.85:63|109|168:0.36|0.26|0.17,lowpass=f=3400:p=2,highpass=f=350:p=2,volume=5.2dB,asoftclip=type=tanh,volume=-2.8dB,volume=6.7dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7700860103041305863",
        title: "Water Siren",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "lowpass=f=2251:p=2,bandpass=f=1439:t=q:w=5.00,pan=stereo|c0=0.5*c0+0.5*c1|c1=0.5*c0+0.5*c1,volume=3.4dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7021052770924892674",
        title: "Tremble",
        pro: true,
        commercial: true,
        params: PARAMS_FREQUENCY_71_AMPLITUDE_90,
        base_pitch_ratio: 1.0,
        af_chain: "vibrato=f=6.00:d=0.72,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7425551190701642257",
        title: "Full Stack",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "lowshelf=f=156:g=-9.9,equalizer=f=510:t=q:w=1.00:g=-5.3,highshelf=f=1744:g=3.1,volume=11.4dB,asoftclip=type=tanh,volume=-6.3dB,chorus=0.7:0.8:5.0|7.2:0.4|0.32:0.76|0.61:3.19|2.55,acompressor=threshold=0.0652:ratio=9.8:attack=23.1:release=82:makeup=1.0,aecho=0.8:0.75:57|41:0.18|0.18,aecho=0.8:0.85:76|136|212:0.36|0.26|0.17,volume=2.5dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7409941093002777089",
        title: "Music Hall",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "acompressor=threshold=0.1334:ratio=1.8:attack=16.9:release=50:makeup=1.0,highpass=f=134:p=2,equalizer=f=283:t=q:w=4.05:g=-3.6,highshelf=f=8217:g=1.4,aecho=0.8:0.75:1400:0.12,aecho=0.8:0.85:142|262|414:0.36|0.26|0.17,acompressor=threshold=0.7181:ratio=16.0:attack=0.5:release=20:makeup=1.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7350561041371107842",
        title: "3D Surround Sound",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_0,
        base_pitch_ratio: 1.0,
        af_chain: "apulsator=mode=sine:hz=0.125:amount=0.85:offset_r=0.5,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7423685326264078849",
        title: "Booming",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "equalizer=f=80:t=q:w=1.00:g=10.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7425551057993863697",
        title: "Drip Vocals",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "volume=11.1dB,asoftclip=type=tanh,volume=-6.1dB,lowshelf=f=130:g=-18.0,equalizer=f=8000:t=q:w=0.70:g=4.0,equalizer=f=11005:t=q:w=1.00:g=1.0,aecho=0.8:0.85:126|239|383:0.36|0.26|0.17,flanger=delay=0.5:depth=1.5:regen=0:speed=0.25,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7369113160487277072",
        title: "Distorted Mic",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aeval='val(0)*(0.55+0.45*sin(2*PI*130*t))|val(1)*(0.55+0.45*sin(2*PI*130*t))':c=same,bandpass=f=1100:t=q:w=1.2,lowpass=f=10050:p=2,acompressor=threshold=0.1585:ratio=12.0:attack=30.0:release=100:makeup=2.0,volume=8.6dB,asoftclip=type=tanh,volume=-4.7dB,equalizer=f=160:t=q:w=0.60:g=-10.0,equalizer=f=1000:t=q:w=1.00:g=2.0,highshelf=f=3500:g=4.0,highshelf=f=9000:g=2.0,acompressor=threshold=0.3162:ratio=3.0:attack=4.0:release=100:makeup=2.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7294185380226535937",
        title: "Classroom",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aecho=0.8:0.85:47|84|132:0.59|0.43|0.29,volume=2.5dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7530442540500225281",
        title: "Concert Hall",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aecho=0.8:0.85:57|109|176:0.26|0.18|0.12,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7430730015865573905",
        title: "1950s Announcer",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "volume=10.3dB,asoftclip=type=tanh,volume=-5.7dB,highpass=f=250:p=2,equalizer=f=1000:t=q:w=1.00:g=2.9,lowpass=f=5000:p=2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7472635776543624503",
        title: "Tweeting",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.95,
        af_chain: "vibrato=f=8.00:d=0.60,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7469679204422995205",
        title: "Lost Soul",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 0.8409,
        af_chain: "aecho=0.8:0.85:58|112|181:0.36|0.26|0.17,aecho=0.8:0.75:25|25:0.56|0.56,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7418494243519336961",
        title: "On The Phone",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "highpass=f=1500:p=2,lowpass=f=1800:p=2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7350562480453587457",
        title: "Retro Vibe",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "volume=10.6dB,asoftclip=type=tanh,volume=-5.8dB,highpass=f=300:p=2,equalizer=f=3039:t=q:w=2.00:g=2.0,highshelf=f=8000:g=1.0,equalizer=f=4500:t=q:w=1.00:g=1.5,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7384761054930145793",
        title: "The Voice",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.155,
        af_chain: "aecho=0.8:0.75:100|300:0.73|0.78,aecho=0.8:0.85:56|95|145:0.36|0.26|0.17,vibrato=f=8.30:d=0.41,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7430730274729628161",
        title: "Tube TV",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "volume=15.3dB,asoftclip=type=hard,acrusher=bits=7:samples=2:mix=0.42,volume=-8.4dB,highpass=f=263:p=2,lowpass=f=2466:p=2,acompressor=threshold=0.3064:ratio=16.0:attack=0.5:release=100:makeup=2.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7478611711667244293",
        title: "Ecko",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.26,
        af_chain: "acompressor=threshold=0.0524:ratio=4.5:attack=0.5:release=150:makeup=2.0,chorus=0.7:0.8:5.0|7.2:0.4|0.32:0.37|0.29:0.20|0.16,aecho=0.8:0.85:69|134|216:0.43|0.31|0.21,aecho=0.8:0.75:35:0.12,equalizer=f=3500:t=q:w=0.63:g=10.2,equalizer=f=1000:t=q:w=0.88:g=3.9,equalizer=f=400:t=q:w=1.00:g=2.6,acompressor=threshold=0.0524:ratio=11.5:attack=0.5:release=150:makeup=2.0,volume=7.1dB,asoftclip=type=tanh,volume=-3.9dB,equalizer=f=3000:t=q:w=0.63:g=4.0,equalizer=f=500:t=q:w=1.00:g=6.3,acompressor=threshold=0.0524:ratio=4.6:attack=0.5:release=150:makeup=2.0,chorus=0.7:0.8:5.0|7.2:0.4|0.32:0.20|0.16:0.20|0.16,volume=5.3dB,asoftclip=type=tanh,volume=-2.9dB,highpass=f=100:p=2,acompressor=threshold=0.1155:ratio=12.7:attack=1.6:release=100:makeup=2.0,volume=2.5dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7425551433124024849",
        title: "Radiant Echo",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "highpass=f=90:p=2,equalizer=f=539:t=q:w=2.94:g=-4.3,equalizer=f=1090:t=q:w=2.70:g=-4.3,highshelf=f=7740:g=2.6,lowshelf=f=359:g=-5.8,equalizer=f=2110:t=q:w=3.92:g=-1.4,acompressor=threshold=0.1072:ratio=3.0:attack=3.8:release=50:makeup=1.0,chorus=0.7:0.8:7.5|10.9:0.4|0.32:0.24|0.19:2.00|1.60,aecho=0.8:0.75:25|25:0.32|0.32,aecho=0.8:0.85:120|240|392:0.36|0.26|0.17,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7320193210658066946",
        title: "Magnetic",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 0.891,
        af_chain: "acompressor=threshold=0.7943:ratio=4.0:attack=0.5:release=100:makeup=2.0,equalizer=f=1080:t=q:w=0.40:g=3.9,equalizer=f=150:t=q:w=0.69:g=-4.3,equalizer=f=6000:t=q:w=6.45:g=-2.1,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7491147795483610369",
        title: "8-bit",
        pro: true,
        commercial: true,
        params: PARAMS_PITCH_50,
        base_pitch_ratio: 1.0,
        af_chain: "acrusher=bits=5:samples=6:mix=0.95,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7423685500369637889",
        title: "No Bass",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "equalizer=f=69:t=q:w=0.63:g=-1.1,equalizer=f=5249:t=q:w=0.66:g=5.1,equalizer=f=2855:t=q:w=0.69:g=6.1,equalizer=f=340:t=q:w=1.42:g=-7.4,equalizer=f=189:t=q:w=0.57:g=-1.0,equalizer=f=265:t=q:w=1.00:g=1.8,acompressor=threshold=0.7943:ratio=16.0:attack=8.9:release=237:makeup=2.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7021052620592648705",
        title: "Megaphone",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "acompressor=threshold=0.2512:ratio=12.0:attack=0.5:release=20:makeup=2.0,highpass=f=881:p=2,equalizer=f=160:t=q:w=1.00:g=-18.0,equalizer=f=189:t=q:w=1.60:g=-18.0,equalizer=f=535:t=q:w=2.00:g=10.2,equalizer=f=3696:t=q:w=3.69:g=10.1,equalizer=f=535:t=q:w=2.00:g=10.2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7470821423913749766",
        title: "Ghost Story",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100_NOISE_50,
        base_pitch_ratio: 1.0,
        af_chain: "aecho=0.8:0.85:37|69|109:0.36|0.26|0.17,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7025484400313766402",
        title: "Lo-Fi",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "chorus=0.7:0.8:5.0|7.2:0.4|0.32:3.02|2.42:0.54|0.44,volume=5.9dB,asoftclip=type=tanh,volume=-3.2dB,highpass=f=500:p=2,lowpass=f=2100:p=2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7425550882760036880",
        title: "Double Trouble",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "highpass=f=132:p=2,equalizer=f=255:t=q:w=0.71:g=-2.4,equalizer=f=7910:t=q:w=0.44:g=2.6,highshelf=f=12400:g=1.9,acompressor=threshold=0.0692:ratio=4.5:attack=7.9:release=20:makeup=1.0,chorus=0.7:0.8:5.0|7.2:0.4|0.32:0.90|0.72:2.50|2.00,volume=9.0dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7669726964499975425",
        title: "Magic Chords",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aeval='val(0)*(0.55+0.45*sin(2*PI*130*t))|val(1)*(0.55+0.45*sin(2*PI*130*t))':c=same,bandpass=f=1100:t=q:w=1.2,volume=9.0dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7700854099834621185",
        title: "Dark Dragon",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 0.6674,
        af_chain: "tremolo=f=45.00:d=1.00,aecho=0.8:0.85:63|110|169:0.36|0.26|0.17,volume=6.0dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7369113373495005712",
        title: "Drowned Out",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "lowpass=f=963:p=2,highpass=f=110:p=2,equalizer=f=332:t=q:w=1.53:g=3.0,equalizer=f=3000:t=q:w=0.50:g=-6.0,chorus=0.7:0.8:10.0|14.5:0.4|0.32:0.81|0.65:3.00|2.40,acompressor=threshold=0.2512:ratio=4.0:attack=0.5:release=100:makeup=2.0,volume=17.5dB,asoftclip=type=hard,acrusher=bits=6:samples=2:mix=0.10,volume=-9.6dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7470820717563530502",
        title: "Harmony",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.26,
        af_chain: "aecho=0.8:0.85:22|38|72:0.26|0.18|0.12,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7423685792372888065",
        title: "Ethereal II",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100_NOISE_50,
        base_pitch_ratio: 1.0,
        af_chain: "volume=5.3dB,asoftclip=type=tanh,volume=-2.9dB,equalizer=f=142:t=q:w=1.12:g=-7.4,equalizer=f=902:t=q:w=0.40:g=-13.8,equalizer=f=2663:t=q:w=1.07:g=-15.4,lowpass=f=7709:p=2,volume=8.0dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7469678047344512311",
        title: "Vintage Film",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "volume=9.4dB,asoftclip=type=tanh,volume=-5.2dB,lowpass=f=4000:p=2,highpass=f=300:p=2,acompressor=threshold=0.6045:ratio=5.3:attack=0.5:release=100:makeup=2.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7686376005023452434",
        title: "Mystic Echo",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 0.63,
        af_chain: "aecho=0.8:0.85:23|39|72:0.23|0.17|0.11,highpass=f=65:p=2,lowshelf=f=105:g=5.0,equalizer=f=285:t=q:w=1.25:g=-4.0,equalizer=f=820:t=q:w=1.65:g=1.8,equalizer=f=2200:t=q:w=1.75:g=2.8,highshelf=f=5200:g=4.2,aecho=0.8:0.75:281:0.26,acompressor=threshold=0.1000:ratio=3.2:attack=8.0:release=135:makeup=2.0,vibrato=f=3.20:d=0.06,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7375069259208069648",
        title: "Hell",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100_NOISE_74,
        base_pitch_ratio: 1.0,
        af_chain: "aecho=0.8:0.85:96|186|300:0.18|0.13|0.09,volume=14.1dB,asoftclip=type=tanh,volume=-7.8dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7475615357315730693",
        title: "Drift",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aecho=0.8:0.85:76|136|212:0.36|0.26|0.17,equalizer=f=1500:t=q:w=1.00:g=-4.0,lowpass=f=2000:p=2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7540194721356844289",
        title: "Split Echoes",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aecho=0.8:0.75:500|250:0.35|0.35,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7677862944301927700",
        title: "Cyber Pulse",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aeval='val(0)*(0.55+0.45*sin(2*PI*130*t))|val(1)*(0.55+0.45*sin(2*PI*130*t))':c=same,bandpass=f=1100:t=q:w=1.2,aecho=0.8:0.85:18|38|72:0.22|0.16|0.11,volume=9.0dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7669723895724887297",
        title: "Phantom Face",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 0.8908,
        af_chain: "acompressor=threshold=0.0316:ratio=5.0:attack=2.0:release=95:makeup=2.0,aecho=0.8:0.85:43|80|128:0.18|0.13|0.09,volume=8.0dB,asoftclip=type=tanh,volume=-4.4dB,aphaser=in_gain=0.7:out_gain=0.85:delay=3.0:decay=0.43:speed=0.18,highpass=f=125:p=2,lowpass=f=10500:p=2,equalizer=f=430:t=q:w=1.15:g=-3.4,equalizer=f=760:t=q:w=2.35:g=6.2,equalizer=f=1180:t=q:w=1.95:g=5.0,equalizer=f=3200:t=q:w=1.15:g=4.6,chorus=0.7:0.8:7.0|10.2:0.4|0.32:0.32|0.26:1.15|0.92,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7519701648592227585",
        title: "Sound Widener",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aecho=0.8:0.75:50:0.78,aecho=0.8:0.85:76|136|212:0.36|0.26|0.17,equalizer=f=3363:t=q:w=0.40:g=2.2,extrastereo=m=1.65,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7686387719882231060",
        title: "Echo Bell",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "highpass=f=95:p=2,lowshelf=f=160:g=-1.8,equalizer=f=520:t=q:w=1.15:g=-2.0,equalizer=f=1250:t=q:w=2.00:g=3.0,equalizer=f=2700:t=q:w=2.40:g=3.6,highshelf=f=5200:g=2.4,acompressor=threshold=0.0794:ratio=4.0:attack=4.0:release=95:makeup=2.0,volume=5.2dB,asoftclip=type=tanh,volume=-2.8dB,aecho=0.8:0.75:25|25:0.40|0.30,aphaser=in_gain=0.7:out_gain=0.85:delay=3.0:decay=0.43:speed=0.22,flanger=delay=2.8:depth=0.6:regen=17:speed=0.18,aecho=0.8:0.85:73|131|205:0.36|0.26|0.17,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7700848771764210952",
        title: "Retro Droid",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 0.9277,
        af_chain: "aeval='val(0)*(0.55+0.45*sin(2*PI*130*t))|val(1)*(0.55+0.45*sin(2*PI*130*t))':c=same,bandpass=f=1100:t=q:w=1.2,vibrato=f=1.40:d=0.16,volume=9.0dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7677818215732448533",
        title: "Ghost Voice",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aeval='val(0)*(0.55+0.45*sin(2*PI*130*t))|val(1)*(0.55+0.45*sin(2*PI*130*t))':c=same,bandpass=f=1100:t=q:w=1.2,aecho=0.8:0.75:429:0.24,equalizer=f=500:t=q:w=1.00:g=6.8,equalizer=f=1000:t=q:w=1.00:g=3.8,equalizer=f=2000:t=q:w=1.00:g=7.1,equalizer=f=4000:t=q:w=1.17:g=11.5,equalizer=f=7656:t=q:w=0.70:g=9.9,aecho=0.8:0.85:62|106|163:0.36|0.26|0.17,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7677800828740144404",
        title: "Mad Gremlin",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.273,
        af_chain: "tremolo=f=7.07:d=0.61,volume=6.5dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7430730161005269520",
        title: "Auditorium",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "highpass=f=75:p=2,equalizer=f=351:t=q:w=1.00:g=3.2,equalizer=f=1000:t=q:w=1.00:g=7.5,aecho=0.8:0.85:37|67|106:0.36|0.26|0.17,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7669722431694703880",
        title: "Phantom Echo",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 0.8409,
        af_chain: "aecho=0.8:0.75:25|46:0.35|0.35,vibrato=f=20.00:d=0.87,chorus=0.7:0.8:20.0|29.0:0.4|0.32:4.00|3.20:2.34|1.87,aecho=0.8:0.85:21|38|72:0.22|0.15|0.11,volume=9.0dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7594097599779507473",
        title: "Robo Specter",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aeval='val(0)*(0.55+0.45*sin(2*PI*130*t))|val(1)*(0.55+0.45*sin(2*PI*130*t))':c=same,bandpass=f=1100:t=q:w=1.2,aecho=0.8:0.75:429:0.24,acompressor=threshold=0.2992:ratio=10.7:attack=1.9:release=64:makeup=2.0,equalizer=f=500:t=q:w=1.00:g=6.8,equalizer=f=1000:t=q:w=1.00:g=3.8,equalizer=f=2000:t=q:w=1.00:g=7.1,equalizer=f=4000:t=q:w=1.17:g=11.5,equalizer=f=7656:t=q:w=0.70:g=9.9,aecho=0.8:0.85:62|106|163:0.36|0.26|0.17,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7637444017956932884",
        title: "Deep&Clear",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "lowshelf=f=147:g=9.8,equalizer=f=272:t=q:w=1.17:g=-3.0,equalizer=f=2089:t=q:w=1.00:g=3.4,highshelf=f=5889:g=4.0,lowpass=f=14963:p=2,lowpass=f=14963:p=2,acompressor=threshold=0.0896:ratio=3.1:attack=9.7:release=100:makeup=2.0,aecho=0.8:0.85:18|38|72:0.18|0.13|0.09,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7631526369792478465",
        title: "Classic FM Radio",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "lowpass=f=4256:p=2,acompressor=threshold=0.1099:ratio=10.4:attack=2.6:release=100:makeup=2.0,lowpass=f=4169:p=2,volume=9.4dB,asoftclip=type=tanh,volume=-5.2dB,highpass=f=173:p=2,equalizer=f=1832:t=q:w=1.66:g=8.4,equalizer=f=3098:t=q:w=1.00:g=3.1,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7350561462173045250",
        title: "Valley",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aecho=0.8:0.75:571:0.50,aecho=0.8:0.85:124|244|396:0.64|0.46|0.31,volume=4.0dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7575059924871417105",
        title: "Crisp Mic",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "equalizer=f=150:t=q:w=0.60:g=5.2,equalizer=f=250:t=q:w=0.68:g=4.4,equalizer=f=2000:t=q:w=0.51:g=6.9,equalizer=f=4000:t=q:w=0.88:g=5.7,equalizer=f=8000:t=q:w=0.86:g=7.6,aecho=0.8:0.85:18|38|72:0.40|0.29|0.20,acompressor=threshold=0.6669:ratio=4.5:attack=0.6:release=100:makeup=2.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7564676537778179345",
        title: "Divine Echo",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aecho=0.8:0.85:73|139|224:0.36|0.26|0.17,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7575072671285759233",
        title: "Empty Studio",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "highpass=f=90,afftdn=nf=-22,acompressor=threshold=0.0812:ratio=1.8:attack=24.0:release=100:makeup=2.0,highpass=f=45:p=2,lowshelf=f=80:g=1.6,highshelf=f=80:g=3.0,highshelf=f=110:g=5.8,highshelf=f=291:g=-4.6,highshelf=f=3200:g=7.2,aecho=0.8:0.85:20|38|72:0.43|0.31|0.21,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7599876500564839697",
        title: "Air Light",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "equalizer=f=63:t=q:w=1.00:g=1.1,equalizer=f=128:t=q:w=1.00:g=2.0,equalizer=f=250:t=q:w=1.00:g=1.0,equalizer=f=1000:t=q:w=1.00:g=2.0,equalizer=f=4000:t=q:w=1.00:g=-1.0,acompressor=threshold=0.1849:ratio=2.0:attack=15.1:release=100:makeup=1.0,aecho=0.8:0.85:30|44|72:0.35|0.25|0.17,volume=1.8dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7404806654237086224",
        title: "OLD VHS Tape",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "volume=7.9dB,asoftclip=type=tanh,volume=-4.3dB,lowpass=f=2851:p=2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7637442764023631125",
        title: "Stadium Announcer",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "highpass=f=611:p=2,equalizer=f=1500:t=q:w=1.40:g=14.7,acompressor=threshold=0.2227:ratio=12.8:attack=0.5:release=20:makeup=2.0,aecho=0.8:0.75:176:0.22,lowpass=f=4000:p=2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7618123350069529857",
        title: "Muted Beat",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "equalizer=f=150:t=q:w=1.00:g=-3.2,equalizer=f=400:t=q:w=1.46:g=-8.6,equalizer=f=1000:t=q:w=1.46:g=-10.7,equalizer=f=2500:t=q:w=2.07:g=-11.7,equalizer=f=4000:t=q:w=1.31:g=-12.4,equalizer=f=6000:t=q:w=1.00:g=-1.9,aecho=0.8:0.85:18|38|72:0.23|0.17|0.11,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7441136237194252816",
        title: "Bandpass Reverb",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "acompressor=threshold=0.0100:ratio=1.5:attack=1.0:release=300:makeup=2.0,aecho=0.8:0.85:18|38|72:0.21|0.15|0.10,equalizer=f=326:t=q:w=0.40:g=-17.5,equalizer=f=822:t=q:w=0.42:g=9.4,equalizer=f=1062:t=q:w=0.96:g=9.7,equalizer=f=1459:t=q:w=0.80:g=11.0,equalizer=f=2104:t=q:w=0.73:g=3.4,equalizer=f=2871:t=q:w=0.58:g=-2.3,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7460856696697556229",
        title: "Vinnie",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.95,
        af_chain: "acompressor=threshold=0.0624:ratio=15.0:attack=50.0:release=100:makeup=2.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7472638680319020343",
        title: "Hamsters",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.95,
        af_chain: "aecho=0.8:0.75:25|25:0.32|0.32,aecho=0.8:0.85:39|72|114:0.36|0.26|0.17,equalizer=f=250:t=q:w=1.00:g=-3.2,equalizer=f=500:t=q:w=1.00:g=-2.6,equalizer=f=1000:t=q:w=1.00:g=-2.5,equalizer=f=2000:t=q:w=1.00:g=3.2,equalizer=f=4000:t=q:w=1.00:g=3.2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7430730350545867265",
        title: "Gravelly Alien",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 0.8909,
        af_chain: "aeval='val(0)*(0.55+0.45*sin(2*PI*130*t))|val(1)*(0.55+0.45*sin(2*PI*130*t))':c=same,bandpass=f=1100:t=q:w=1.2,aecho=0.8:0.75:1000|1400:0.12|0.12,volume=6.6dB,asoftclip=type=tanh,volume=-3.6dB,equalizer=f=150:t=q:w=1.00:g=3.4,equalizer=f=1000:t=q:w=1.00:g=2.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7648848204024401159",
        title: "Console Headset",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "acompressor=threshold=0.0501:ratio=4.5:attack=4.0:release=115:makeup=2.0,lowshelf=f=395:g=8.9,equalizer=f=850:t=q:w=1.00:g=-1.5,equalizer=f=3600:t=q:w=1.50:g=4.5,highshelf=f=6200:g=7.7,highpass=f=150:p=2,lowpass=f=11500:p=2,volume=8.6dB,asoftclip=type=tanh,volume=-4.7dB,volume=18.7dB,asoftclip=type=hard,acrusher=bits=6:samples=2:mix=0.06,volume=-10.3dB,pan=stereo|c0=0.5*c0+0.5*c1|c1=0.5*c0+0.5*c1,volume=9.0dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7648850292250889492",
        title: "Vintage Phone",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aecho=0.8:0.85:18|38|72:0.34|0.24|0.17,acompressor=threshold=0.1449:ratio=13.0:attack=2.6:release=100:makeup=2.0,highpass=f=736:p=2,equalizer=f=547:t=q:w=2.00:g=9.7,equalizer=f=3365:t=q:w=3.52:g=9.1,lowpass=f=1910:p=2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7527153148180450576",
        title: "Cat Translator",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.95,
        af_chain: "aeval='val(0)*(0.55+0.45*sin(2*PI*130*t))|val(1)*(0.55+0.45*sin(2*PI*130*t))':c=same,bandpass=f=1100:t=q:w=1.2,acompressor=threshold=0.1259:ratio=2.6:attack=0.5:release=100:makeup=2.0,aecho=0.8:0.85:96|186|300:0.18|0.13|0.09,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7475625038968818949",
        title: "Vocoda",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aeval='val(0)*(0.55+0.45*sin(2*PI*130*t))|val(1)*(0.55+0.45*sin(2*PI*130*t))':c=same,bandpass=f=1100:t=q:w=1.2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7402218432961188353",
        title: "Alien Radio",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.05,
        af_chain: "aeval='val(0)*(0.45+0.55*sin(2*PI*40.0*t))|val(1)*(0.45+0.55*sin(2*PI*40.0*t))':c=same,acompressor=threshold=0.1585:ratio=16.0:attack=0.5:release=100:makeup=2.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7508591136970263825",
        title: "Office",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "highpass=f=70:p=2,equalizer=f=500:t=q:w=1.00:g=1.4,equalizer=f=1000:t=q:w=1.00:g=3.1,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7611424970979200273",
        title: "Husky Backup",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "equalizer=f=70:t=q:w=1.00:g=2.0,equalizer=f=150:t=q:w=0.75:g=3.0,equalizer=f=250:t=q:w=0.71:g=3.0,equalizer=f=500:t=q:w=1.00:g=4.4,equalizer=f=1000:t=q:w=1.00:g=4.9,volume=8.5dB,asoftclip=type=tanh,volume=-4.7dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7569093336678534417",
        title: "Analog Echo",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "highpass=f=611:p=2,equalizer=f=156:t=q:w=1.00:g=-18.0,equalizer=f=562:t=q:w=2.00:g=16.4,equalizer=f=3785:t=q:w=3.08:g=15.7,acompressor=threshold=0.2227:ratio=12.8:attack=0.5:release=20:makeup=2.0,aecho=0.8:0.75:1400:0.16,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7350562160440775170",
        title: "Distrorted Electron",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.95,
        af_chain: "vibrato=f=1.40:d=0.17,volume=9.8dB,asoftclip=type=tanh,volume=-5.4dB,lowpass=f=6400:p=2,highpass=f=300:p=2,volume=2.0dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7441136364898226704",
        title: "Guitar Delay",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aecho=0.8:0.75:25|25:0.13|0.13,aecho=0.8:0.85:31|56|87:0.43|0.31|0.21,equalizer=f=150:t=q:w=1.00:g=-3.5,equalizer=f=1500:t=q:w=1.00:g=3.5,lowpass=f=8000:p=2,highpass=f=150:p=2,equalizer=f=1012:t=q:w=0.62:g=5.1,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7404806922026619408",
        title: "Metal Pipes",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "lowshelf=f=180:g=18.0,equalizer=f=825:t=q:w=0.40:g=3.2,equalizer=f=6613:t=q:w=2.86:g=2.8,lowpass=f=10424:p=2,aecho=0.8:0.75:310:0.12,aecho=0.8:0.85:82|160|258:0.42|0.31|0.21,lowpass=f=10000:p=2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7470820325681270071",
        title: "Out of Signal",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100_NOISE_50,
        base_pitch_ratio: 1.0,
        af_chain: "highpass=f=1500:p=2,lowpass=f=1800:p=2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7519689868239326480",
        title: "Opposite Duo",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 0.7071,
        af_chain: "aecho=0.8:0.85:39|72|114:0.36|0.26|0.17,equalizer=f=500:t=q:w=1.00:g=3.2,equalizer=f=1000:t=q:w=1.00:g=4.6,equalizer=f=2000:t=q:w=1.00:g=3.2,equalizer=f=4000:t=q:w=1.00:g=3.2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7470819796494322950",
        title: "Deafness",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100_NOISE_50,
        base_pitch_ratio: 1.0,
        af_chain: "highpass=f=1500:p=2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7423685933293113873",
        title: "B&W TV",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "lowpass=f=4000:p=2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7611425083927612688",
        title: "Breakroom Party",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "equalizer=f=66:t=q:w=1.56:g=-3.4,equalizer=f=125:t=q:w=1.19:g=3.4,equalizer=f=252:t=q:w=1.00:g=5.0,equalizer=f=507:t=q:w=1.52:g=2.2,equalizer=f=1531:t=q:w=2.05:g=-15.6,equalizer=f=3076:t=q:w=2.57:g=-18.0,aecho=0.8:0.85:43|80|127:0.64|0.46|0.31,flanger=delay=3.4:depth=2.2:regen=18:speed=0.60,acompressor=threshold=0.4926:ratio=4.8:attack=12.1:release=103:makeup=2.0,volume=8.7dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7475623977059208454",
        title: "Accordroid",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aeval='val(0)*(0.55+0.45*sin(2*PI*130*t))|val(1)*(0.55+0.45*sin(2*PI*130*t))':c=same,bandpass=f=1100:t=q:w=1.2,equalizer=f=1000:t=q:w=1.00:g=1.2,equalizer=f=2000:t=q:w=1.00:g=2.6,equalizer=f=4000:t=q:w=1.00:g=3.4,aecho=0.8:0.85:36|66|104:0.64|0.46|0.31,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7540194707138235649",
        title: "Thunderstorm",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "lowpass=f=4800,aecho=0.8:0.85:60|130:0.45|0.30,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7320193333148520961",
        title: "Aircraft broadcast",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100_NOISE_74,
        base_pitch_ratio: 1.0,
        af_chain: "volume=7.5dB,asoftclip=type=tanh,volume=-4.1dB,aecho=0.8:0.85:50|91|143:0.54|0.39|0.26,highpass=f=344:p=2,lowpass=f=7000:p=2,acompressor=threshold=0.2512:ratio=2.0:attack=0.8:release=32:makeup=2.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7548372864567692560",
        title: "Cubicle Echo",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aecho=0.8:0.85:40|70|108:0.34|0.24|0.17,extrastereo=m=1.47,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7631524903258279184",
        title: "Backpack Radio",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "acompressor=threshold=0.0583:ratio=7.6:attack=0.5:release=54:makeup=2.0,volume=11.4dB,asoftclip=type=tanh,volume=-6.3dB,highpass=f=439:p=2,highpass=f=439:p=2,equalizer=f=1380:t=q:w=2.49:g=6.8,lowpass=f=2061:p=2,lowpass=f=2518:p=2,lowpass=f=3098:p=2,pan=stereo|c0=0.5*c0+0.5*c1|c1=0.5*c0+0.5*c1,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7430729938598105601",
        title: "Old Hollywood",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "volume=12.5dB,asoftclip=type=tanh,volume=-6.9dB,lowpass=f=4000:p=2,highpass=f=750:p=2,acompressor=threshold=0.6391:ratio=8.2:attack=0.5:release=100:makeup=2.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7369112950780465665",
        title: "Broadway 2",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aecho=0.8:0.85:155|245|360:0.36|0.26|0.17,volume=2.0dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7637444627443764487",
        title: "Toy Microphone",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "highpass=f=326:p=2,volume=17.7dB,asoftclip=type=hard,acrusher=bits=6:samples=2:mix=0.48,volume=-9.7dB,lowpass=f=1687:p=2,highpass=f=270:p=2,volume=6.7dB,asoftclip=type=tanh,volume=-3.7dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7573973896542571793",
        title: "Birthday Party",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.2,
        af_chain: "alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7530457543513034000",
        title: "Electronic Beats",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "lowshelf=f=120:g=2.0,volume=2.0dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7600043854426852624",
        title: "Live Stage",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "equalizer=f=67:t=q:w=1.00:g=1.1,equalizer=f=129:t=q:w=1.00:g=1.0,equalizer=f=1000:t=q:w=1.00:g=2.1,equalizer=f=2000:t=q:w=1.00:g=1.2,equalizer=f=8000:t=q:w=1.00:g=1.2,acompressor=threshold=0.2579:ratio=1.5:attack=8.1:release=96:makeup=1.0,aecho=0.8:0.85:63|108|166:0.36|0.26|0.17,extrastereo=m=0.71,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7594307555552202000",
        title: "Alien Distorter",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "equalizer=f=1800:t=q:w=1.2:g=3.0,acompressor=threshold=0.18:ratio=2.5:attack=5:release=100:makeup=1.5,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7478608140578114871",
        title: "Botilda",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.456,
        af_chain: "highpass=f=150:p=2,equalizer=f=500:t=q:w=1.00:g=-3.0,equalizer=f=1000:t=q:w=1.00:g=-4.1,highshelf=f=2000:g=-12.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7460858241363348741",
        title: "Archibald",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "chorus=0.7:0.8:5.0|7.2:0.4|0.32:3.02|2.42:0.54|0.44,volume=6.2dB,asoftclip=type=tanh,volume=-3.4dB,highpass=f=752:p=2,equalizer=f=2000:t=q:w=1.00:g=3.4,lowpass=f=3631:p=2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7375070130469868049",
        title: "In The Rain",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100_NOISE_74,
        base_pitch_ratio: 1.0,
        af_chain: "lowpass=f=4800,aecho=0.8:0.85:60|130:0.45|0.30,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7495608273970679041",
        title: "Bar Performance",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "equalizer=f=1500:t=q:w=1.00:g=1.5,equalizer=f=1000:t=q:w=1.00:g=-1.5,equalizer=f=2000:t=q:w=1.00:g=2.1,equalizer=f=3000:t=q:w=1.00:g=3.9,highshelf=f=5000:g=2.6,aecho=0.8:0.85:42|78|123:0.36|0.26|0.17,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7573959541814086929",
        title: "Bad Mic",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "volume=5.3dB,asoftclip=type=tanh,volume=-2.9dB,volume=8.8dB,asoftclip=type=tanh,volume=-4.9dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7611419298149551361",
        title: "Heavy Synth Droid",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.323,
        af_chain: "alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7375069129759265296",
        title: "Ice Cave",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100_NOISE_74,
        base_pitch_ratio: 1.0,
        af_chain: "aecho=0.8:0.85:96|186|300:0.18|0.13|0.09,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7475625644274044165",
        title: "DJ Warp",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 0.8909,
        af_chain: "vibrato=f=1.30:d=0.80,vibrato=f=1.50:d=0.40,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7375069663727718913",
        title: "Desert",
        pro: true,
        commercial: false,
        params: PARAMS_STRENGTH_100_NOISE_74,
        base_pitch_ratio: 1.0,
        af_chain: "highpass=f=329:p=2,aecho=0.8:0.85:96|186|300:0.18|0.13|0.09,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7021052717204247042",
        title: "Electronic",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aecho=0.8:0.85:68|128|204:0.18|0.13|0.09,equalizer=f=2400:t=q:w=1.8:g=3.5,flanger=delay=2.0:depth=1.2:regen=25:speed=2.2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7599952874004663553",
        title: "Sound Sharpener",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "aecho=0.8:0.85:66|110|165:0.36|0.26|0.17,equalizer=f=157:t=q:w=1.00:g=-2.1,equalizer=f=1000:t=q:w=1.27:g=3.2,equalizer=f=2416:t=q:w=1.44:g=3.5,equalizer=f=5094:t=q:w=1.00:g=2.2,equalizer=f=10000:t=q:w=1.00:g=1.0,highpass=f=83:p=2,acompressor=threshold=0.2936:ratio=5.4:attack=10.7:release=93:makeup=2.0,volume=8.0dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7648850687442357520",
        title: "Toy Mic",
        pro: false,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "volume=14.4dB,asoftclip=type=tanh,volume=-7.9dB,highpass=f=750:p=2,lowpass=f=3900:p=2,lowshelf=f=520:g=-12.0,equalizer=f=950:t=q:w=1.00:g=-4.0,equalizer=f=2600:t=q:w=1.90:g=5.9,highshelf=f=3200:g=2.0,acompressor=threshold=0.0251:ratio=9.0:attack=2.0:release=95:makeup=2.0,pan=stereo|c0=0.5*c0+0.5*c1|c1=0.5*c0+0.5*c1,volume=4.7dB,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7491140370965777680",
        title: "Parking Lot",
        pro: true,
        commercial: true,
        params: PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "highpass=f=150:p=2,highshelf=f=5059:g=10.2,aecho=0.8:0.85:59|101|154:0.36|0.26|0.17,alimiter=limit=0.95",
    },
];

/// Looks up a CapCut 10.0 Voice filter preset by its stable `id`.
#[must_use]
pub fn voice_filter_by_id(id: &str) -> Option<&'static VoiceFilterPreset> {
    VOICE_FILTER_CATALOG.iter().find(|p| p.id == id)
}

/// Looks up a CapCut 10.0 Voice filter preset by exact display `title` (case-insensitive).
#[must_use]
pub fn voice_filter_by_title(title: &str) -> Option<&'static VoiceFilterPreset> {
    VOICE_FILTER_CATALOG
        .iter()
        .find(|p| p.title.eq_ignore_ascii_case(title))
}

/// Scales numeric wet parameters inside a compiled FFmpeg linear chain by `wet` (`0.0..=1.0`),
/// plus optional `freq_scale` (`Tremble` Frequency), `amp_scale` (`Tremble` Amplitude), and
/// `echo_scale` (`Echo` Quantity). Keeps the output strictly linear so it splices cleanly into
/// both live playback `-af` and Export `-filter_complex`.
pub(super) fn scale_linear_af_chain(
    af_chain: &str,
    wet: f32,
    freq_override: Option<f32>,
    amp_override: Option<f32>,
    echo_scale: f32,
) -> String {
    let mut out_stages: Vec<String> = Vec::new();
    for stage in af_chain.split(',') {
        let s = stage.trim();
        if s.is_empty() {
            continue;
        }
        if let Some(rest) = s.strip_prefix("equalizer=") {
            out_stages.push(format!("equalizer={}", scale_named_param(rest, "g=", wet, -18.0, 18.0)));
        } else if let Some(rest) = s.strip_prefix("lowshelf=") {
            out_stages.push(format!("lowshelf={}", scale_named_param(rest, "g=", wet, -18.0, 18.0)));
        } else if let Some(rest) = s.strip_prefix("highshelf=") {
            out_stages.push(format!("highshelf={}", scale_named_param(rest, "g=", wet, -18.0, 18.0)));
        } else if let Some(rest) = s.strip_prefix("vibrato=") {
            let mut cur = rest.to_owned();
            if let Some(f_hz) = freq_override {
                cur = replace_named_param(&cur, "f=", f_hz.clamp(0.5, 20.0));
            }
            if let Some(d_amp) = amp_override {
                cur = replace_named_param(&cur, "d=", d_amp.clamp(0.05, 0.98));
            } else {
                cur = scale_named_param(&cur, "d=", wet, 0.05, 0.98);
            }
            out_stages.push(format!("vibrato={cur}"));
        } else if let Some(rest) = s.strip_prefix("tremolo=") {
            out_stages.push(format!("tremolo={}", scale_named_param(rest, "d=", wet, 0.05, 1.0)));
        } else if let Some(rest) = s.strip_prefix("acrusher=") {
            out_stages.push(format!("acrusher={}", scale_named_param(rest, "mix=", wet, 0.05, 1.0)));
        } else if let Some(rest) = s.strip_prefix("aecho=") {
            let parts: Vec<&str> = rest.split(':').collect();
            if parts.len() == 4 {
                let eff = (wet * echo_scale).clamp(0.05, 1.35);
                let scaled_decays: Vec<String> = parts[3]
                    .split('|')
                    .map(|v| {
                        let n = v.parse::<f32>().unwrap_or(0.3);
                        format!("{:.2}", (n * eff).clamp(0.04, 0.88))
                    })
                    .collect();
                out_stages.push(format!(
                    "aecho={}:{}:{}:{}",
                    parts[0],
                    parts[1],
                    parts[2],
                    scaled_decays.join("|")
                ));
            } else {
                out_stages.push(s.to_owned());
            }
        } else if let Some(rest) = s.strip_prefix("extrastereo=m=") {
            let m = rest.parse::<f32>().unwrap_or(1.5);
            let scaled = 1.0 + (m - 1.0) * wet;
            out_stages.push(format!("extrastereo=m={:.2}", scaled.clamp(0.1, 2.5)));
        } else {
            out_stages.push(s.to_owned());
        }
    }
    out_stages.join(",")
}

fn scale_named_param(rest: &str, prefix: &str, scale: f32, min_v: f32, max_v: f32) -> String {
    rest.split(':')
        .map(|tok| {
            if let Some(num) = tok.strip_prefix(prefix) {
                if let Ok(v) = num.parse::<f32>() {
                    return format!("{prefix}{:.2}", (v * scale).clamp(min_v, max_v));
                }
            }
            tok.to_owned()
        })
        .collect::<Vec<_>>()
        .join(":")
}

fn replace_named_param(rest: &str, prefix: &str, new_val: f32) -> String {
    rest.split(':')
        .map(|tok| {
            if tok.starts_with(prefix) {
                format!("{prefix}{new_val:.2}")
            } else {
                tok.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(":")
}

/// Builds the real-time linear FFmpeg `-af` filter chain for a selected CapCut 10.0 Voice filter,
/// normalized to `sample_rate` Hz (`44_100` for playback/audio export, `48_000` for video export).
///
/// Returns `None` for `"original"`, unknown IDs, or `Strength <= 0.5%`.
#[must_use]
pub fn voice_filter_ffmpeg_chain(
    id: &str,
    p0_pct: f32,
    p1_pct: f32,
    sample_rate: u32,
) -> Option<String> {
    let preset = voice_filter_by_id(id)?;
    if preset.is_original() || preset.af_chain.is_empty() {
        return None;
    }

    let sr = f64::from(sample_rate.max(8_000));
    let mut strength_pct = 100.0_f32;
    let mut pitch_semitones = 0.0_f32;
    let mut freq_override: Option<f32> = None;
    let mut amp_override: Option<f32> = None;
    let mut echo_scale = 1.0_f32;
    let mut noise_pct: Option<f32> = None;

    for (slot, spec) in preset.params.iter().enumerate() {
        let raw = if slot == 0 { p0_pct } else { p1_pct }.clamp(0.0, 100.0);
        match spec.kind {
            VoiceFilterParamKind::Strength => strength_pct = raw,
            VoiceFilterParamKind::Pitch => {
                // CapCut `8-bit` Pitch slider (`0..100`, default `50` -> `-6..+6` semitones).
                pitch_semitones = ((raw - 50.0) / 50.0) * 6.0;
            }
            VoiceFilterParamKind::Frequency => {
                // CapCut `Tremble` Frequency (`0..100`, default `71` -> `1.5..12.0 Hz`).
                freq_override = Some(1.5 + (raw / 100.0) * 10.5);
            }
            VoiceFilterParamKind::Amplitude => {
                // CapCut `Tremble` Amplitude (`0..100`, default `91` -> `0.05..0.95`).
                amp_override = Some(0.05 + (raw / 100.0) * 0.90);
            }
            VoiceFilterParamKind::Quantity => {
                // CapCut `Echo` Quantity (`0..100`, default `80` -> `0.25..1.25x` echo feedback).
                echo_scale = 0.25 + (raw / 100.0);
            }
            VoiceFilterParamKind::Noise => {
                noise_pct = Some(raw);
            }
            VoiceFilterParamKind::Timbre => {}
        }
    }

    if strength_pct <= 0.5 && preset.params.iter().any(|p| p.kind == VoiceFilterParamKind::Strength) {
        return None;
    }

    let wet = (strength_pct / 100.0).clamp(0.05, 1.0);
    let mut parts: Vec<String> = Vec::new();

    // Effective pitch ratio = base preset ratio interpolated toward 1.0 by Strength, combined with Pitch slider.
    let base_ratio = if (preset.base_pitch_ratio - 1.0).abs() > 0.02 {
        1.0 + (preset.base_pitch_ratio - 1.0) * wet
    } else {
        1.0
    };
    let slider_ratio = if pitch_semitones.abs() > 0.05 {
        2.0_f32.powf(pitch_semitones / 12.0)
    } else {
        1.0
    };
    let total_ratio = (base_ratio * slider_ratio).clamp(0.5, 2.0);
    if (total_ratio - 1.0).abs() > 0.02 {
        let shifted_sr = (sr * f64::from(total_ratio)).clamp(8_000.0, 384_000.0);
        let inv_tempo = (1.0 / f64::from(total_ratio)).clamp(0.5, 2.0);
        parts.push(format!(
            "asetrate={shifted_sr:.1},aresample={},atempo={inv_tempo:.5}",
            sample_rate.max(8_000)
        ));
    }

    let scaled = scale_linear_af_chain(
        preset.af_chain,
        wet,
        freq_override,
        amp_override,
        echo_scale,
    );
    if !scaled.is_empty() {
        parts.push(scaled);
    }

    if let Some(np) = noise_pct.filter(|&v| v > 5.0) {
        let mix = ((np / 100.0) * 0.22).clamp(0.02, 0.25);
        parts.push(format!("acrusher=bits=10:samples=2:mix={mix:.2}"));
    }

    (!parts.is_empty()).then(|| parts.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capcut_10_voice_filter_catalog_matches_rea_counts_order_and_flags() {
        assert_eq!(VOICE_FILTER_CATALOG.len(), 149);
        assert_eq!(VOICE_FILTER_CATALOG[0].id, "original");
        assert_eq!(VOICE_FILTER_CATALOG[0].title, "Original");
        assert!(!VOICE_FILTER_CATALOG[0].pro);
        assert!(VOICE_FILTER_CATALOG[0].commercial);
        assert!(VOICE_FILTER_CATALOG[0].params.is_empty());

        // Exact order from CapCut 10.0 `ressdk_db` & screenshots 1..11.
        assert_eq!(VOICE_FILTER_CATALOG[1].title, "Full Voice");
        assert!(VOICE_FILTER_CATALOG[1].pro && !VOICE_FILTER_CATALOG[1].commercial);
        assert_eq!(VOICE_FILTER_CATALOG[2].title, "Vocal Enhancement");
        assert_eq!(VOICE_FILTER_CATALOG[3].title, "Bad Harmony");
        assert_eq!(VOICE_FILTER_CATALOG[4].title, "Guardian Doll");
        assert_eq!(VOICE_FILTER_CATALOG[5].title, "Harmony Bot");
        assert!(!VOICE_FILTER_CATALOG[5].pro && VOICE_FILTER_CATALOG[5].commercial);
        assert_eq!(VOICE_FILTER_CATALOG[7].title, "Left Ear");
        assert_eq!(VOICE_FILTER_CATALOG[148].title, "Parking Lot");
        assert!(VOICE_FILTER_CATALOG[148].pro && VOICE_FILTER_CATALOG[148].commercial);

        let pro_count = VOICE_FILTER_CATALOG.iter().skip(1).filter(|p| p.pro).count();
        let comm_count = VOICE_FILTER_CATALOG.iter().skip(1).filter(|p| p.commercial).count();
        assert_eq!(pro_count, 98);
        assert_eq!(comm_count, 107);
    }

    #[test]
    fn capcut_10_voice_filter_ffmpeg_chain_builds_cleanly_for_all_148_presets() {
        assert_eq!(voice_filter_ffmpeg_chain("original", 100.0, 100.0, 44_100), None);
        assert_eq!(voice_filter_ffmpeg_chain("nonexistent", 100.0, 100.0, 44_100), None);

        // Strength=0 bypasses cleanly on Strength-controlled presets.
        assert_eq!(
            voice_filter_ffmpeg_chain(VOICE_FILTER_CATALOG[1].id, 0.0, 100.0, 44_100),
            None
        );

        for preset in VOICE_FILTER_CATALOG.iter().skip(1) {
            let p0 = preset.default_param_pct(0).max(50.0);
            let p1 = preset.default_param_pct(1);
            let chain = voice_filter_ffmpeg_chain(preset.id, p0, p1, 44_100)
                .unwrap_or_else(|| panic!("preset {} must produce a filter chain", preset.title));
            assert!(
                !chain.contains(';') && !chain.contains("{SR}"),
                "preset {} filter chain must be strictly linear and resolved: {chain}",
                preset.title
            );
        }

        // Verify Left Ear hard-pans L and mutes R.
        let left_ear = voice_filter_by_title("Left Ear").unwrap();
        let left_af = voice_filter_ffmpeg_chain(left_ear.id, 100.0, 100.0, 48_000).unwrap();
        assert!(left_af.contains("pan=stereo|c0=0.5*c0+0.5*c1|c1=0*c1"));

        // Verify 8-bit Pitch slider shifts pitch cleanly.
        let eight_bit = voice_filter_by_title("8-bit").unwrap();
        let eb_high = voice_filter_ffmpeg_chain(eight_bit.id, 100.0, 0.0, 48_000).unwrap();
        assert!(eb_high.contains("asetrate=") && eb_high.contains("acrusher="));
    }
}
