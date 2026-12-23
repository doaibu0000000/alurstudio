//! CapCut Desktop 10.0 `Audio > Voice changer > Voice characters` & `Speech to song`
//! catalogs and validated FFmpeg DSP compilers.
//!
//! Extracted and verified via REA from CapCut 10.0.0.4298 (`ressdk_db` `voice-change` pages
//! + `Cache/effect/*/mdsp_preset.json` + `Resources/po/en.po`).

use super::voice_filters::{
    scale_linear_af_chain, VoiceFilterParamKind, VoiceFilterParamSpec, VoiceFilterPreset,
};

const VC_PARAMS_NONE: &[VoiceFilterParamSpec] = &[];
const VC_PARAMS_PITCH_50_TIMBRE_50: &[VoiceFilterParamSpec] = &[VoiceFilterParamSpec { kind: VoiceFilterParamKind::Pitch, label: "Pitch", default_pct: 50 }, VoiceFilterParamSpec { kind: VoiceFilterParamKind::Timbre, label: "Timbre", default_pct: 50 }];
const VC_PARAMS_PITCH_65_TIMBRE_78: &[VoiceFilterParamSpec] = &[VoiceFilterParamSpec { kind: VoiceFilterParamKind::Pitch, label: "Pitch", default_pct: 65 }, VoiceFilterParamSpec { kind: VoiceFilterParamKind::Timbre, label: "Timbre", default_pct: 78 }];
const VC_PARAMS_PITCH_75_TIMBRE_60: &[VoiceFilterParamSpec] = &[VoiceFilterParamSpec { kind: VoiceFilterParamKind::Pitch, label: "Pitch", default_pct: 75 }, VoiceFilterParamSpec { kind: VoiceFilterParamKind::Timbre, label: "Timbre", default_pct: 60 }];
const VC_PARAMS_STRENGTH_100: &[VoiceFilterParamSpec] = &[VoiceFilterParamSpec { kind: VoiceFilterParamKind::Strength, label: "Strength", default_pct: 100 }];
const VC_PARAMS_STRENGTH_100_NOISE_50: &[VoiceFilterParamSpec] = &[VoiceFilterParamSpec { kind: VoiceFilterParamKind::Strength, label: "Strength", default_pct: 100 }, VoiceFilterParamSpec { kind: VoiceFilterParamKind::Noise, label: "Noise", default_pct: 50 }];

/// Exact 151 CapCut Desktop 10.0 `Voice characters` cards (`Original` + 150 characters,
/// 73 Commercial matching CapCut 10.0 `Commercial` filter verbatim).
pub const VOICE_CHARACTER_CATALOG: [VoiceFilterPreset; 151] = [
    VoiceFilterPreset {
        id: "original",
        title: "Original",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.0,
        af_chain: "",
    },
    VoiceFilterPreset {
        id: "7418494159553565185",
        title: "Radio Announer",
        pro: true,
        commercial: false,
        params: VC_PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "lowshelf=f=200:g=6.1,highshelf=f=6000:g=10.0,equalizer=f=1500:t=q:w=1.00:g=4.0,acompressor=threshold=0.7943:ratio=2.3:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7254407946195440130",
        title: "Trickster",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.225,
        af_chain: "bandpass=f=1350:t=q:w=0.95,equalizer=f=2400:t=q:w=1.5:g=5.0,vibrato=f=6.5:d=0.22,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7460745550229556485",
        title: "Flirty Female",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.192,
        af_chain: "highpass=f=160:p=2,equalizer=f=3400:t=q:w=1.1:g=3.6,highshelf=f=7500:g=3.5,acompressor=threshold=0.18:ratio=2.5:attack=6:release=110:makeup=1.5,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7413437709601099014",
        title: "Homer",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8807,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7254408415026352642",
        title: "Jessie",
        pro: false,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.17,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7670115825868705032",
        title: "Villain Whisper",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.9054,
        af_chain: "highpass=f=260:p=2,highshelf=f=4800:g=5.5,equalizer=f=420:t=q:w=1.0:g=-4.5,aecho=0.85:0.85:32|68:0.25|0.14,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7338753225970946562",
        title: "Kiddo",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.338,
        af_chain: "highpass=f=220:p=2,equalizer=f=3200:t=q:w=1.1:g=4.5,equalizer=f=280:t=q:w=1.0:g=-4.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7494172748797742337",
        title: "Yaya",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.363,
        af_chain: "highpass=f=220:p=2,equalizer=f=3200:t=q:w=1.1:g=4.5,equalizer=f=280:t=q:w=1.0:g=-4.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7393234475133440529",
        title: "Tiny Teena",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.122,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7538342496619777281",
        title: "Mr. Emo",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.9013,
        af_chain: "highpass=f=260:p=2,highshelf=f=4800:g=5.5,equalizer=f=420:t=q:w=1.0:g=-4.5,aecho=0.85:0.85:32|68:0.25|0.14,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7670115118298074376",
        title: "Dark Ruler",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.7388,
        af_chain: "lowshelf=f=180:g=6.0,equalizer=f=900:t=q:w=1.2:g=-3.0,aecho=0.8:0.85:45|95:0.38|0.22,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7582081639707118849",
        title: "Breathless",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.115,
        af_chain: "highpass=f=260:p=2,highshelf=f=4800:g=5.5,equalizer=f=420:t=q:w=1.0:g=-4.5,aecho=0.85:0.85:32|68:0.25|0.14,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7415664293070277893",
        title: "Simon",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8645,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7338257399356068354",
        title: "Space Robot",
        pro: true,
        commercial: false,
        params: VC_PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.85,
        af_chain: "highshelf=f=2500:g=6.0,equalizer=f=2400:t=q:w=1.8:g=3.0,flanger=delay=2.0:depth=1.2:regen=25:speed=2.2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7360977056684839441",
        title: "Gloria 2",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.149,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7413436220463877382",
        title: "Tipsy Lady",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.122,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7639649070969097488",
        title: "Michael Mouse",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.326,
        af_chain: "highpass=f=220:p=2,equalizer=f=3200:t=q:w=1.1:g=4.5,equalizer=f=280:t=q:w=1.0:g=-4.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7575026209696845072",
        title: "Stoic Elite",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8645,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7338753737260798466",
        title: "Granny",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.071,
        af_chain: "highpass=f=140:p=2,lowpass=f=5400:p=2,equalizer=f=650:t=q:w=1.2:g=3.0,vibrato=f=5.2:d=0.18,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7372475127864234513",
        title: "Gump",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8766,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7413438791374966021",
        title: "Alexstrasza",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.122,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7021052742021943810",
        title: "Chipmunk",
        pro: true,
        commercial: true,
        params: VC_PARAMS_PITCH_50_TIMBRE_50,
        base_pitch_ratio: 1.414,
        af_chain: "equalizer=f=2000:t=q:w=1.2:g=2.5,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7413437831810534661",
        title: "Roba",
        pro: false,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.138,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7337197310696231425",
        title: "Fussy Male",
        pro: false,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8847,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7413437799782862085",
        title: "Golden Monkey",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8807,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7413438951576571142",
        title: "David",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.9374,
        af_chain: "highpass=f=85:p=2,lowshelf=f=140:g=4.0,equalizer=f=3200:t=q:w=1.1:g=4.2,acompressor=threshold=0.14:ratio=4.0:attack=4:release=90:makeup=2.2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7338753518653673986",
        title: "Female Sales",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.149,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7021052754512581122",
        title: "Elf",
        pro: true,
        commercial: true,
        params: VC_PARAMS_PITCH_75_TIMBRE_60,
        base_pitch_ratio: 1.682,
        af_chain: "equalizer=f=2000:t=q:w=1.2:g=2.5,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7587934281192738064",
        title: "TV Ad",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.9374,
        af_chain: "highpass=f=85:p=2,lowshelf=f=140:g=4.0,equalizer=f=3200:t=q:w=1.1:g=4.2,acompressor=threshold=0.14:ratio=4.0:attack=4:release=90:makeup=2.2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7639646375709265153",
        title: "Spark Host",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.101,
        af_chain: "highpass=f=85:p=2,lowshelf=f=140:g=4.0,equalizer=f=3200:t=q:w=1.1:g=4.2,acompressor=threshold=0.14:ratio=4.0:attack=4:release=90:makeup=2.2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7393235464884326929",
        title: "Movie Announcer",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.9593,
        af_chain: "highpass=f=85:p=2,lowshelf=f=140:g=4.0,equalizer=f=3200:t=q:w=1.1:g=4.2,acompressor=threshold=0.14:ratio=4.0:attack=4:release=90:makeup=2.2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7430730161005269520",
        title: "Auditorium",
        pro: true,
        commercial: false,
        params: VC_PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "highpass=f=75:p=2,equalizer=f=351:t=q:w=1.00:g=3.2,equalizer=f=1000:t=q:w=1.00:g=7.5,aecho=0.8:0.85:41|69|106:0.36|0.26|0.17,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7494178378413591809",
        title: "Sensitive male",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8645,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7542647367607045377",
        title: "Energetic Female",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.176,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7516688285767322896",
        title: "Smart Assistant",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.165,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7582081581230165265",
        title: "Country Vlogger",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.9593,
        af_chain: "highpass=f=85:p=2,lowshelf=f=140:g=4.0,equalizer=f=3200:t=q:w=1.1:g=4.2,acompressor=threshold=0.14:ratio=4.0:attack=4:release=90:makeup=2.2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7430730015865573905",
        title: "1950s Announcer",
        pro: true,
        commercial: false,
        params: VC_PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "volume=8.7dB,asoftclip=type=tanh,volume=-4.8dB,highpass=f=250:p=2,equalizer=f=1000:t=q:w=1.00:g=2.9,lowpass=f=5000:p=2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7460853952335301894",
        title: "Excited Male",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8847,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7350566935240643073",
        title: "Daniel",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8726,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7376171541010059792",
        title: "Sportscaster",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.9417,
        af_chain: "highpass=f=85:p=2,lowshelf=f=140:g=4.0,equalizer=f=3200:t=q:w=1.1:g=4.2,acompressor=threshold=0.14:ratio=4.0:attack=4:release=90:makeup=2.2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7639650236226374920",
        title: "Happy Kid",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.382,
        af_chain: "highpass=f=220:p=2,equalizer=f=3200:t=q:w=1.1:g=4.5,equalizer=f=280:t=q:w=1.0:g=-4.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7639650534374362389",
        title: "Suave Gentleman",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8766,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7538343685398809872",
        title: "TV Ad",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.9159,
        af_chain: "highpass=f=85:p=2,lowshelf=f=140:g=4.0,equalizer=f=3200:t=q:w=1.1:g=4.2,acompressor=threshold=0.14:ratio=4.0:attack=4:release=90:makeup=2.2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7415664293070294277",
        title: "Leo",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.9054,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7516717300704202001",
        title: "Melodic Woman",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.13,
        af_chain: "highpass=f=160:p=2,equalizer=f=3400:t=q:w=1.1:g=3.6,highshelf=f=7500:g=3.5,acompressor=threshold=0.18:ratio=2.5:attack=6:release=110:makeup=1.5,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7350562007357067778",
        title: "Mermaid",
        pro: true,
        commercial: false,
        params: VC_PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "equalizer=f=4000:t=q:w=0.80:g=2.0,highshelf=f=10000:g=3.0,acompressor=threshold=0.1995:ratio=4.0:attack=5:release=100:makeup=1.8,aecho=0.8:0.85:105|203|329:0.36|0.26|0.17,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7252272084292735489",
        title: "Bestie",
        pro: false,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.122,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7639650902164393223",
        title: "Soft Allure",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.115,
        af_chain: "highpass=f=160:p=2,equalizer=f=3400:t=q:w=1.1:g=3.6,highshelf=f=7500:g=3.5,acompressor=threshold=0.18:ratio=2.5:attack=6:release=110:makeup=1.5,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7320193210658066946",
        title: "Magnetic",
        pro: true,
        commercial: true,
        params: VC_PARAMS_STRENGTH_100,
        base_pitch_ratio: 0.891,
        af_chain: "acompressor=threshold=0.7943:ratio=4.0:attack=5:release=100:makeup=1.8,equalizer=f=1080:t=q:w=0.40:g=3.9,equalizer=f=150:t=q:w=0.69:g=-4.3,equalizer=f=6000:t=q:w=6.00:g=-2.1,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7538341449096498448",
        title: "Serious Critic",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.9461,
        af_chain: "highpass=f=85:p=2,lowshelf=f=140:g=4.0,equalizer=f=3200:t=q:w=1.1:g=4.2,acompressor=threshold=0.14:ratio=4.0:attack=4:release=90:makeup=2.2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7360977175362671121",
        title: "Postive Guy",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8807,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7460854503412190470",
        title: "Commentary Male",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.9374,
        af_chain: "highpass=f=85:p=2,lowshelf=f=140:g=4.0,equalizer=f=3200:t=q:w=1.1:g=4.2,acompressor=threshold=0.14:ratio=4.0:attack=4:release=90:makeup=2.2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7494179167345446145",
        title: "Caring Female",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.12,
        af_chain: "highpass=f=160:p=2,equalizer=f=3400:t=q:w=1.1:g=3.6,highshelf=f=7500:g=3.5,acompressor=threshold=0.18:ratio=2.5:attack=6:release=110:makeup=1.5,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7393234347785982481",
        title: "Minion",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.35,
        af_chain: "highpass=f=220:p=2,equalizer=f=3200:t=q:w=1.1:g=4.5,equalizer=f=280:t=q:w=1.0:g=-4.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7393234290022027777",
        title: "Ethereal Voice",
        pro: false,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8847,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7542661206616575248",
        title: "American Male",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8807,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7413435338808364293",
        title: "John",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8971,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7542643551591582992",
        title: "Narrative Male",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8606,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7337197136242545153",
        title: "Queen",
        pro: false,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.143,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7582080947378507009",
        title: "eSport Commentator",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.933,
        af_chain: "highpass=f=85:p=2,lowshelf=f=140:g=4.0,equalizer=f=3200:t=q:w=1.1:g=4.2,acompressor=threshold=0.14:ratio=4.0:attack=4:release=90:makeup=2.2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7542626301509717249",
        title: "Peaceful Female",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.059,
        af_chain: "highpass=f=260:p=2,highshelf=f=4800:g=5.5,equalizer=f=420:t=q:w=1.0:g=-4.5,aecho=0.85:0.85:32|68:0.25|0.14,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7338753649604039170",
        title: "Bianca",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.159,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7338257108795658753",
        title: "Giant",
        pro: true,
        commercial: false,
        params: VC_PARAMS_STRENGTH_100,
        base_pitch_ratio: 0.5612,
        af_chain: "equalizer=f=1000:t=q:w=1.00:g=6.0,equalizer=f=2000:t=q:w=1.00:g=10.0,equalizer=f=4000:t=q:w=1.00:g=14.0,equalizer=f=8000:t=q:w=1.00:g=14.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7494173752108846337",
        title: "Wukong",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8888,
        af_chain: "equalizer=f=1600:t=q:w=1.4:g=4.5,flanger=delay=3.5:depth=1.8:regen=32:speed=1.6,aecho=0.85:0.82:35|75:0.28|0.16,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7575009494275460353",
        title: "Graceful Empress",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.125,
        af_chain: "highpass=f=160:p=2,equalizer=f=3400:t=q:w=1.1:g=3.6,highshelf=f=7500:g=3.5,acompressor=threshold=0.18:ratio=2.5:attack=6:release=110:makeup=1.5,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7639651221845904660",
        title: "Noble Chief",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.893,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7311544442723242497",
        title: "Santa",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8606,
        af_chain: "highpass=f=140:p=2,lowpass=f=5400:p=2,equalizer=f=650:t=q:w=1.2:g=3.0,vibrato=f=5.2:d=0.18,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7372474866471014913",
        title: "Naive Girl",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.165,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7460853952335269126",
        title: "Excited Female",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.162,
        af_chain: "highpass=f=160:p=2,equalizer=f=3400:t=q:w=1.1:g=3.6,highshelf=f=7500:g=3.5,acompressor=threshold=0.18:ratio=2.5:attack=6:release=110:makeup=1.5,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7582081639707102465",
        title: "Sassy Comedian",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.893,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7639651918347898119",
        title: "Noble Leader",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8726,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7360977305759388176",
        title: "ASMR",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8807,
        af_chain: "highpass=f=260:p=2,highshelf=f=4800:g=5.5,equalizer=f=420:t=q:w=1.0:g=-4.5,aecho=0.85:0.85:32|68:0.25|0.14,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7338753154999128577",
        title: "Sports Anchor",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.192,
        af_chain: "highpass=f=180:p=2,equalizer=f=2900:t=q:w=1.2:g=3.5,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7415664293070327045",
        title: "Flirty Male",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.143,
        af_chain: "highpass=f=160:p=2,equalizer=f=3400:t=q:w=1.1:g=3.6,highshelf=f=7500:g=3.5,acompressor=threshold=0.18:ratio=2.5:attack=6:release=110:makeup=1.5,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7430730274729628161",
        title: "Tube TV",
        pro: true,
        commercial: false,
        params: VC_PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "volume=12.6dB,asoftclip=type=tanh,volume=-6.9dB,highpass=f=263:p=2,lowpass=f=2466:p=2,acompressor=threshold=0.3064:ratio=14.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7516660917690535185",
        title: "Dainty",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.17,
        af_chain: "highpass=f=160:p=2,equalizer=f=3400:t=q:w=1.1:g=3.6,highshelf=f=7500:g=3.5,acompressor=threshold=0.18:ratio=2.5:attack=6:release=110:makeup=1.5,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7588056011836067073",
        title: "Dramatic Storyteller",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8726,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7338753586630758914",
        title: "Playful",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.149,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7291557437218230786",
        title: "Werewolf",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.7153,
        af_chain: "lowshelf=f=180:g=6.0,equalizer=f=900:t=q:w=1.2:g=-3.0,aecho=0.8:0.85:45|95:0.38|0.22,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7538340289325387025",
        title: "Buddha",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.7492,
        af_chain: "lowshelf=f=180:g=6.0,equalizer=f=900:t=q:w=1.2:g=-3.0,aecho=0.8:0.85:45|95:0.38|0.22,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7538337509370088721",
        title: "Smart Boy",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8606,
        af_chain: "equalizer=f=1600:t=q:w=1.4:g=4.5,flanger=delay=3.5:depth=1.8:regen=32:speed=1.6,aecho=0.85:0.82:35|75:0.28|0.16,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7639648631426960647",
        title: "Freckled Lass",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.141,
        af_chain: "highpass=f=160:p=2,equalizer=f=3400:t=q:w=1.1:g=3.6,highshelf=f=7500:g=3.5,acompressor=threshold=0.18:ratio=2.5:attack=6:release=110:makeup=1.5,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7639651122931567892",
        title: "Silky Diva",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.141,
        af_chain: "highpass=f=160:p=2,equalizer=f=3400:t=q:w=1.1:g=3.6,highshelf=f=7500:g=3.5,acompressor=threshold=0.18:ratio=2.5:attack=6:release=110:makeup=1.5,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7021052602091573761",
        title: "Distorted",
        pro: true,
        commercial: true,
        params: VC_PARAMS_PITCH_65_TIMBRE_78,
        base_pitch_ratio: 0.5612,
        af_chain: "equalizer=f=2000:t=q:w=1.2:g=2.5,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7337197238495482369",
        title: "Gloria",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.133,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7360976647115248144",
        title: "Police officer",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8645,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7418494022110417409",
        title: "Boxing Announcer",
        pro: true,
        commercial: false,
        params: VC_PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.0,
        af_chain: "highpass=f=200:p=2,lowpass=f=3000:p=2,highshelf=f=250:g=8.0,aecho=0.8:0.85:53|95|149:0.36|0.26|0.17,aecho=0.8:0.75:180|360:0.40|0.22,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7639645289850178817",
        title: "Bold Warrior",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8685,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7372475192393601537",
        title: "Kamile",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.122,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7311544785477571074",
        title: "Elfy",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.214,
        af_chain: "highpass=f=180:p=2,equalizer=f=2900:t=q:w=1.2:g=3.5,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7393234620461879825",
        title: "Vibrant Baritone",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8766,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7393234740280562177",
        title: "Caleb",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.9013,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7582080947378539777",
        title: "Cunning Minister",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8847,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7639651298786282768",
        title: "Cabin Guide",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8726,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7413439045545725189",
        title: "Comedy Gil",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.143,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7291557779649597954",
        title: "Doll",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.165,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7639651144947617032",
        title: "Sweet Toddler",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.388,
        af_chain: "highpass=f=220:p=2,equalizer=f=3200:t=q:w=1.1:g=4.5,equalizer=f=280:t=q:w=1.0:g=-4.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7413437339797736710",
        title: "Greek Guy",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8606,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7430730350545867265",
        title: "Gravelly Alien",
        pro: true,
        commercial: false,
        params: VC_PARAMS_STRENGTH_100,
        base_pitch_ratio: 0.8909,
        af_chain: "aeval='val(0)*(0.52+0.48*sin(2*PI*145*t))|val(1)*(0.52+0.48*sin(2*PI*145*t))':c=same,aecho=0.8:0.75:180|360:0.40|0.22,volume=5.8dB,asoftclip=type=tanh,volume=-3.2dB,equalizer=f=150:t=q:w=1.00:g=3.4,equalizer=f=1000:t=q:w=1.00:g=2.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7588056011836050689",
        title: "Thriller Narrator",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.9202,
        af_chain: "highpass=f=85:p=2,lowshelf=f=140:g=4.0,equalizer=f=3200:t=q:w=1.1:g=4.2,acompressor=threshold=0.14:ratio=4.0:attack=4:release=90:makeup=2.2,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7575008765225782545",
        title: "Grumpy Rascal",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.254,
        af_chain: "bandpass=f=1350:t=q:w=0.95,equalizer=f=2400:t=q:w=1.5:g=5.0,vibrato=f=6.5:d=0.22,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7311544605806170625",
        title: "GingerBread",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8888,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7516719927374433537",
        title: "Anime Youth",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.197,
        af_chain: "highpass=f=180:p=2,equalizer=f=2900:t=q:w=1.2:g=3.5,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7376171607376531969",
        title: "Rick",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8606,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7350567038441492994",
        title: "Margaret",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8847,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7494179190451883265",
        title: "Elementary Student",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.388,
        af_chain: "highpass=f=220:p=2,equalizer=f=3200:t=q:w=1.1:g=4.5,equalizer=f=280:t=q:w=1.0:g=-4.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7372474987917087249",
        title: "Boman H",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8726,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7542677546119302401",
        title: "Joey",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8685,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7538343406234291472",
        title: "Sage Leader",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.075,
        af_chain: "highpass=f=140:p=2,lowpass=f=5400:p=2,equalizer=f=650:t=q:w=1.2:g=3.0,vibrato=f=5.2:d=0.18,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7588056140685069585",
        title: "Creepy Podcast",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.9223,
        af_chain: "highpass=f=260:p=2,highshelf=f=4800:g=5.5,equalizer=f=420:t=q:w=1.0:g=-4.5,aecho=0.85:0.85:32|68:0.25|0.14,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7575021381289512193",
        title: "Timid Nerd",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.115,
        af_chain: "highpass=f=260:p=2,highshelf=f=4800:g=5.5,equalizer=f=420:t=q:w=1.0:g=-4.5,aecho=0.85:0.85:32|68:0.25|0.14,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7494179518354050305",
        title: "Sorrow",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.094,
        af_chain: "highpass=f=260:p=2,highshelf=f=4800:g=5.5,equalizer=f=420:t=q:w=1.0:g=-4.5,aecho=0.85:0.85:32|68:0.25|0.14,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7291557691753763330",
        title: "Zombie",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8726,
        af_chain: "equalizer=f=1600:t=q:w=1.4:g=4.5,flanger=delay=3.5:depth=1.8:regen=32:speed=1.6,aecho=0.85:0.82:35|75:0.28|0.16,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7588055035234290961",
        title: "Cool Thinker",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8807,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7360976360103219729",
        title: "Lois",
        pro: false,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.117,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7430730511477117441",
        title: "Alien Distortion",
        pro: true,
        commercial: false,
        params: VC_PARAMS_STRENGTH_100,
        base_pitch_ratio: 1.122,
        af_chain: "highshelf=f=2957:g=8.3,highpass=f=746:p=2,equalizer=f=2000:t=q:w=0.51:g=-4.9,aecho=0.8:0.85:41|69|106:0.36|0.26|0.17,volume=7.7dB,asoftclip=type=tanh,volume=-4.2dB,acompressor=threshold=0.7943:ratio=4.2:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7376171715484717584",
        title: "Bouncer",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.732,
        af_chain: "lowshelf=f=180:g=6.0,equalizer=f=900:t=q:w=1.2:g=-3.0,aecho=0.8:0.85:45|95:0.38|0.22,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7460847393202785541",
        title: "Frosty",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8645,
        af_chain: "equalizer=f=1600:t=q:w=1.4:g=4.5,flanger=delay=3.5:depth=1.8:regen=32:speed=1.6,aecho=0.85:0.82:35|75:0.28|0.16,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7516719927374400769",
        title: "High-Pitch Bob",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.313,
        af_chain: "highpass=f=220:p=2,equalizer=f=3200:t=q:w=1.1:g=4.5,equalizer=f=280:t=q:w=1.0:g=-4.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7575025279018536209",
        title: "Grandpa Ancient",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8566,
        af_chain: "highpass=f=140:p=2,lowpass=f=5400:p=2,equalizer=f=650:t=q:w=1.2:g=3.0,vibrato=f=5.2:d=0.18,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7291557558584611330",
        title: "Witch",
        pro: false,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.141,
        af_chain: "equalizer=f=1600:t=q:w=1.4:g=4.5,flanger=delay=3.5:depth=1.8:regen=32:speed=1.6,aecho=0.85:0.82:35|75:0.28|0.16,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7538342655286070545",
        title: "Ice Queen",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.157,
        af_chain: "highpass=f=160:p=2,equalizer=f=3400:t=q:w=1.1:g=3.6,highshelf=f=7500:g=3.5,acompressor=threshold=0.18:ratio=2.5:attack=6:release=110:makeup=1.5,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7430730098476585473",
        title: "Market Broadcast",
        pro: true,
        commercial: false,
        params: VC_PARAMS_STRENGTH_100_NOISE_50,
        base_pitch_ratio: 1.0,
        af_chain: "highpass=f=615:p=2,equalizer=f=324:t=q:w=1.00:g=2.7,equalizer=f=1000:t=q:w=1.00:g=2.9,equalizer=f=2000:t=q:w=1.00:g=3.5,lowpass=f=4227:p=2,aecho=0.8:0.85:26|42|78:0.36|0.26|0.17,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7538337135263272209",
        title: "Yingzi",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.17,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7494178760070090001",
        title: "Roar",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.7457,
        af_chain: "lowshelf=f=180:g=6.0,equalizer=f=900:t=q:w=1.2:g=-3.0,aecho=0.8:0.85:45|95:0.38|0.22,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7376171667128586768",
        title: "Bibble",
        pro: false,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.225,
        af_chain: "highpass=f=180:p=2,equalizer=f=2900:t=q:w=1.2:g=3.5,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7516722942571482369",
        title: "Daiyu",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.149,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7460852217541627142",
        title: "Holiday Twist",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.9054,
        af_chain: "equalizer=f=1600:t=q:w=1.4:g=4.5,flanger=delay=3.5:depth=1.8:regen=32:speed=1.6,aecho=0.85:0.82:35|75:0.28|0.16,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7538341923170356481",
        title: "Clown Comic",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.254,
        af_chain: "bandpass=f=1350:t=q:w=0.95,equalizer=f=2400:t=q:w=1.5:g=5.0,vibrato=f=6.5:d=0.22,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7338753296363950594",
        title: "Dramarama",
        pro: false,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8566,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7372474768022311441",
        title: "Spill the Tea",
        pro: false,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.9013,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7338753384117178881",
        title: "Pam",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.143,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7516703312746515728",
        title: "Little Maruko",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.388,
        af_chain: "highpass=f=220:p=2,equalizer=f=3200:t=q:w=1.1:g=4.5,equalizer=f=280:t=q:w=1.0:g=-4.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7582081581230148881",
        title: "Gordon Goose",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.248,
        af_chain: "bandpass=f=1350:t=q:w=0.95,equalizer=f=2400:t=q:w=1.5:g=5.0,vibrato=f=6.5:d=0.22,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7494174523856555265",
        title: "Crayon Xiaoni",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.165,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7460853216213781765",
        title: "Polar Guide",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8807,
        af_chain: "highpass=f=70:p=2,lowshelf=f=150:g=4.2,equalizer=f=2400:t=q:w=1.2:g=2.5,acompressor=threshold=0.16:ratio=3.0:attack=5:release=100:makeup=1.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7393234397933081089",
        title: "Nail Tech",
        pro: false,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.138,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7360975582726722064",
        title: "Psychic",
        pro: false,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.136,
        af_chain: "equalizer=f=1600:t=q:w=1.4:g=4.5,flanger=delay=3.5:depth=1.8:regen=32:speed=1.6,aecho=0.85:0.82:35|75:0.28|0.16,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7494178378413624577",
        title: "Lingling",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.122,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7360976886979105297",
        title: "Drag",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8766,
        af_chain: "equalizer=f=1600:t=q:w=1.4:g=4.5,flanger=delay=3.5:depth=1.8:regen=32:speed=1.6,aecho=0.85:0.82:35|75:0.28|0.16,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7338256913865380354",
        title: "E·T",
        pro: true,
        commercial: false,
        params: VC_PARAMS_STRENGTH_100,
        base_pitch_ratio: 0.8907,
        af_chain: "equalizer=f=125:t=q:w=1.00:g=13.0,equalizer=f=1000:t=q:w=1.00:g=1.0,equalizer=f=250:t=q:w=1.00:g=6.0,equalizer=f=2000:t=q:w=1.00:g=1.0,equalizer=f=40:t=q:w=1.00:g=-8.0,equalizer=f=500:t=q:w=1.00:g=1.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7588057179614219536",
        title: "Breathless 2",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.084,
        af_chain: "highpass=f=260:p=2,highshelf=f=4800:g=5.5,equalizer=f=420:t=q:w=1.0:g=-4.5,aecho=0.85:0.85:32|68:0.25|0.14,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7413437192812662022",
        title: "Mad Penguin",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.266,
        af_chain: "bandpass=f=1350:t=q:w=0.95,equalizer=f=2400:t=q:w=1.5:g=5.0,vibrato=f=6.5:d=0.22,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7516716434228120833",
        title: "Mumble",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8888,
        af_chain: "highpass=f=260:p=2,highshelf=f=4800:g=5.5,equalizer=f=420:t=q:w=1.0:g=-4.5,aecho=0.85:0.85:32|68:0.25|0.14,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7542712448176934160",
        title: "Chill Girl",
        pro: true,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.176,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7582081639707086081",
        title: "Manny Mouse",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.326,
        af_chain: "highpass=f=220:p=2,equalizer=f=3200:t=q:w=1.1:g=4.5,equalizer=f=280:t=q:w=1.0:g=-4.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7575017176587963665",
        title: "Young Girlboss",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.167,
        af_chain: "highpass=f=160:p=2,equalizer=f=3400:t=q:w=1.1:g=3.6,highshelf=f=7500:g=3.5,acompressor=threshold=0.18:ratio=2.5:attack=6:release=110:makeup=1.5,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7639647783187746064",
        title: "Dark Lord",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.722,
        af_chain: "lowshelf=f=180:g=6.0,equalizer=f=900:t=q:w=1.2:g=-3.0,aecho=0.8:0.85:45|95:0.38|0.22,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7588057179614154000",
        title: "Uncle Nonchalant",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.8685,
        af_chain: "highpass=f=140:p=2,lowpass=f=5400:p=2,equalizer=f=650:t=q:w=1.2:g=3.0,vibrato=f=5.2:d=0.18,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7516737383279103249",
        title: "Ms. Gu",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.176,
        af_chain: "highpass=f=165:p=2,equalizer=f=3000:t=q:w=1.2:g=3.2,highshelf=f=6800:g=2.8,alimiter=limit=0.95",
    },
];

/// Exact 6 CapCut Desktop 10.0 `Speech to song` cards (`∅` None + `Hip-Hop`, `Reggae`, `Jazz`, `R&B`, `Folk`).
pub const SPEECH_TO_SONG_CATALOG: [VoiceFilterPreset; 6] = [
    VoiceFilterPreset {
        id: "original",
        title: "",
        pro: false,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.0,
        af_chain: "",
    },
    VoiceFilterPreset {
        id: "7265258128797602305",
        title: "Hip-Hop",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.0,
        af_chain: "highpass=f=95:p=2,equalizer=f=220:t=q:w=1.1:g=3.5,equalizer=f=3200:t=q:w=1.2:g=4.5,acompressor=threshold=0.12:ratio=5.0:attack=3:release=80:makeup=2.5,aecho=0.82:0.78:150|300:0.35|0.18,flanger=delay=2.0:depth=1.0:regen=20:speed=2.0,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7264410302379201026",
        title: "Reggae",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 0.98,
        af_chain: "highpass=f=80:p=2,lowshelf=f=180:g=5.0,equalizer=f=1600:t=q:w=1.2:g=2.5,aecho=0.80:0.82:240|480|720:0.48|0.32|0.18,aphaser=in_gain=0.75:out_gain=0.85:delay=3.0:decay=0.45:speed=0.55,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7264410403688419841",
        title: "Jazz",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.0,
        af_chain: "highpass=f=85:p=2,lowshelf=f=220:g=3.2,equalizer=f=1200:t=q:w=1.0:g=2.8,highshelf=f=5500:g=-1.5,chorus=0.75:0.85:22|34:0.32|0.25:0.6|0.45:1.2|0.9,aecho=0.82:0.86:48|105|180:0.38|0.26|0.15,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7258094688593252866",
        title: "R&B",
        pro: true,
        commercial: true,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.02,
        af_chain: "highpass=f=100:p=2,equalizer=f=2800:t=q:w=1.1:g=3.8,highshelf=f=7500:g=4.0,chorus=0.72:0.85:18|29:0.38|0.30:0.85|0.65:1.5|1.1,aecho=0.80:0.84:90|195:0.36|0.20,extrastereo=m=1.45,alimiter=limit=0.95",
    },
    VoiceFilterPreset {
        id: "7413437147539164421",
        title: "Folk",
        pro: false,
        commercial: false,
        params: VC_PARAMS_NONE,
        base_pitch_ratio: 1.0,
        af_chain: "highpass=f=90:p=2,equalizer=f=320:t=q:w=1.0:g=2.6,equalizer=f=2600:t=q:w=1.2:g=2.8,highshelf=f=8000:g=3.0,acompressor=threshold=0.18:ratio=2.4:attack=8:release=120:makeup=1.5,aecho=0.85:0.86:36|76:0.26|0.14,alimiter=limit=0.95",
    },
];

/// Looks up a CapCut 10.0 `Voice characters` preset by its stable `id`.
#[must_use]
pub fn voice_character_by_id(id: &str) -> Option<&'static VoiceFilterPreset> {
    VOICE_CHARACTER_CATALOG.iter().find(|p| p.id == id)
}

/// Looks up the first CapCut 10.0 `Voice characters` preset matching `title` (case-insensitive).
#[must_use]
pub fn voice_character_by_title(title: &str) -> Option<&'static VoiceFilterPreset> {
    VOICE_CHARACTER_CATALOG
        .iter()
        .find(|p| p.title.eq_ignore_ascii_case(title))
}

/// Looks up a CapCut 10.0 `Speech to song` preset by its stable `id`.
#[must_use]
pub fn speech_to_song_by_id(id: &str) -> Option<&'static VoiceFilterPreset> {
    SPEECH_TO_SONG_CATALOG.iter().find(|p| p.id == id)
}

/// Looks up a CapCut 10.0 `Speech to song` preset by `title` (case-insensitive).
#[must_use]
pub fn speech_to_song_by_title(title: &str) -> Option<&'static VoiceFilterPreset> {
    SPEECH_TO_SONG_CATALOG
        .iter()
        .find(|p| !p.title.is_empty() && p.title.eq_ignore_ascii_case(title))
}

/// Builds the real-time linear FFmpeg `-af` filter chain for a CapCut 10.0 `Voice characters`
/// preset at `sample_rate` Hz (`44_100` for playback/audio export, `48_000` for video export).
#[must_use]
pub fn voice_character_ffmpeg_chain(
    id: &str,
    p0_pct: f32,
    p1_pct: f32,
    sample_rate: u32,
) -> Option<String> {
    let preset = voice_character_by_id(id)?;
    if preset.is_original() || preset.af_chain.is_empty() {
        return None;
    }

    let sr = f64::from(sample_rate.max(8_000));
    let mut strength_pct = 100.0_f32;
    let mut pitch_delta_st = 0.0_f32;
    let mut timbre_tilt_db = 0.0_f32;
    let mut noise_pct: Option<f32> = None;

    for (slot, spec) in preset.params.iter().enumerate() {
        let raw = if slot == 0 { p0_pct } else { p1_pct }.clamp(0.0, 100.0);
        let def = f32::from(spec.default_pct);
        match spec.kind {
            VoiceFilterParamKind::Strength => strength_pct = raw,
            VoiceFilterParamKind::Pitch => {
                // Relative pitch adjustment around preset default (`-6..+6` semitones).
                pitch_delta_st = ((raw - def) / 50.0) * 6.0;
            }
            VoiceFilterParamKind::Timbre => {
                // Spectral formant tilt around preset default (`-6..+6 dB` high-mid shelf).
                timbre_tilt_db = ((raw - def) / 50.0) * 6.0;
            }
            VoiceFilterParamKind::Noise => noise_pct = Some(raw),
            _ => {}
        }
    }

    if strength_pct <= 0.5 && preset.params.iter().any(|p| p.kind == VoiceFilterParamKind::Strength) {
        return None;
    }

    let wet = (strength_pct / 100.0).clamp(0.05, 1.0);
    let mut parts: Vec<String> = Vec::new();

    let base_ratio = if (preset.base_pitch_ratio - 1.0).abs() > 0.02 {
        1.0 + (preset.base_pitch_ratio - 1.0) * wet
    } else {
        1.0
    };
    let slider_ratio = if pitch_delta_st.abs() > 0.05 {
        2.0_f32.powf(pitch_delta_st / 12.0)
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

    if timbre_tilt_db.abs() > 0.25 {
        parts.push(format!(
            "equalizer=f=2400:t=q:w=1.0:g={:.2},lowshelf=f=280:g={:.2}",
            timbre_tilt_db.clamp(-8.0, 8.0),
            (-timbre_tilt_db * 0.5).clamp(-6.0, 6.0)
        ));
    }

    let scaled = scale_linear_af_chain(preset.af_chain, wet, None, None, 1.0);
    if !scaled.is_empty() {
        parts.push(scaled);
    }

    if let Some(np) = noise_pct.filter(|&v| v > 5.0) {
        let mix = ((np / 100.0) * 0.22).clamp(0.02, 0.25);
        parts.push(format!("acrusher=bits=10:samples=2:mix={mix:.2}"));
    }

    (!parts.is_empty()).then(|| parts.join(","))
}

/// Builds the real-time linear FFmpeg `-af` filter chain for a CapCut 10.0 `Speech to song`
/// genre preset (`Hip-Hop`, `Reggae`, `Jazz`, `R&B`, `Folk`) at `sample_rate` Hz.
#[must_use]
pub fn speech_to_song_ffmpeg_chain(id: &str, sample_rate: u32) -> Option<String> {
    let preset = speech_to_song_by_id(id)?;
    if preset.is_original() || preset.af_chain.is_empty() {
        return None;
    }
    let sr = f64::from(sample_rate.max(8_000));
    let mut parts: Vec<String> = Vec::new();
    if (preset.base_pitch_ratio - 1.0).abs() > 0.015 {
        let ratio = preset.base_pitch_ratio.clamp(0.5, 2.0);
        let shifted_sr = (sr * f64::from(ratio)).clamp(8_000.0, 384_000.0);
        let inv_tempo = (1.0 / f64::from(ratio)).clamp(0.5, 2.0);
        parts.push(format!(
            "asetrate={shifted_sr:.1},aresample={},atempo={inv_tempo:.5}",
            sample_rate.max(8_000)
        ));
    }
    parts.push(preset.af_chain.to_owned());
    Some(parts.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capcut_10_voice_characters_and_s2s_catalogs_match_rea_verbatim() {
        assert_eq!(VOICE_CHARACTER_CATALOG.len(), 151);
        assert_eq!(VOICE_CHARACTER_CATALOG[0].id, "original");
        assert_eq!(VOICE_CHARACTER_CATALOG[0].title, "Original");

        let comm: Vec<&VoiceFilterPreset> = VOICE_CHARACTER_CATALOG
            .iter()
            .skip(1)
            .filter(|p| p.commercial)
            .collect();
        assert_eq!(comm.len(), 73);
        assert_eq!(comm[0].title, "Flirty Female");
        assert!(comm[0].pro);
        assert_eq!(comm[1].title, "Villain Whisper");
        assert!(!comm[1].pro);
        assert_eq!(comm[2].title, "Yaya");
        assert_eq!(comm[3].title, "Mr. Emo");
        assert_eq!(comm[8].title, "Chipmunk");
        assert_eq!(comm[8].params.len(), 2);
        assert_eq!(comm[8].params[0].label, "Pitch");
        assert_eq!(comm[8].params[1].label, "Timbre");
        assert_eq!(comm[10].title, "TV Ad");
        assert!(!comm[10].pro);
        assert_eq!(comm[18].title, "TV Ad");
        assert!(comm[18].pro);
        assert_eq!(comm[71].title, "Uncle Nonchalant");
        assert_eq!(comm[72].title, "Ms. Gu");

        // Speech to song exact order from Screenshot 6 (`media_1797994284416_dec4eb7d.png`).
        assert_eq!(SPEECH_TO_SONG_CATALOG.len(), 6);
        assert!(SPEECH_TO_SONG_CATALOG[0].title.is_empty());
        assert_eq!(
            SPEECH_TO_SONG_CATALOG[1..].iter().map(|p| p.title).collect::<Vec<_>>(),
            vec!["Hip-Hop", "Reggae", "Jazz", "R&B", "Folk"]
        );
        assert!(SPEECH_TO_SONG_CATALOG[1..5].iter().all(|p| p.pro && p.commercial));
        assert!(!SPEECH_TO_SONG_CATALOG[5].pro && !SPEECH_TO_SONG_CATALOG[5].commercial);
    }

    #[test]
    fn capcut_10_all_voice_characters_and_s2s_emit_linear_ffmpeg_chains() {
        assert_eq!(voice_character_ffmpeg_chain("original", 100.0, 100.0, 44_100), None);
        assert_eq!(speech_to_song_ffmpeg_chain("original", 44_100), None);

        for p in VOICE_CHARACTER_CATALOG.iter().skip(1) {
            let chain = voice_character_ffmpeg_chain(
                p.id,
                p.default_param_pct(0),
                p.default_param_pct(1),
                44_100,
            )
            .unwrap_or_else(|| panic!("character {} must emit DSP chain", p.title));
            assert!(!chain.contains(';'), "linear filter required for {}: {chain}", p.title);
        }

        for p in SPEECH_TO_SONG_CATALOG.iter().skip(1) {
            let chain = speech_to_song_ffmpeg_chain(p.id, 44_100)
                .unwrap_or_else(|| panic!("s2s {} must emit DSP chain", p.title));
            assert!(!chain.contains(';'), "linear filter required for {}: {chain}", p.title);
        }
    }
}
