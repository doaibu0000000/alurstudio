use crate::ai_avatar::{AiAvatarBackground, AiAvatarFrameMode};
use capcut_core::editor::{
    audio_speed_ffmpeg_filter, speech_to_song_by_id, speech_to_song_ffmpeg_chain,
    voice_character_by_id, voice_character_ffmpeg_chain, voice_filter_by_id,
    voice_filter_ffmpeg_chain, AudioFillChannelMode, ScalarKeyframe, TransformKeyframes,
    VideoBlendSettings, VideoEnhanceQualityLevel, VideoOpticalFlowFps, VideoReduceNoiseLevel,
    VideoStabilizeLevel, VideoTransform, AUDIO_SPEED_MAX, AUDIO_SPEED_MIN,
};

/// Minimum Timeline clip audio volume in dB (`MainTimeLineSegmentVideo.qml` L1602: `volumeDown: -60`, displayed as `-∞dB`).
pub const VOLUME_DB_MIN: f32 = -60.0;
/// Maximum Timeline clip audio volume in dB (`MainTimeLineSegmentVideo.qml` L1601: `volumeUp: 20`).
pub const VOLUME_DB_MAX: f32 = 20.0;
/// Maximum Timeline clip audio fade-in / fade-out duration in seconds (`SoundEditSettingSubView.qml:364,406`).
pub const AUDIO_FADE_MAX_SECS: f32 = 10.0;
/// CapCut 10.0 default EBU R128 / ITU-R BS.1770 loudness normalization target (`VECreator.dll` `0xb13bd28`:
/// `"Default (-23 LUFS)"`, `"Normalized loudness to -23 LUFS"`).
pub const DEFAULT_TARGET_LOUDNESS_LUFS: f32 = -23.0;
/// Minimum loudness normalization gain adjustment in dB.
pub const LOUDNESS_GAIN_MIN_DB: f32 = -36.0;
/// Maximum loudness normalization gain adjustment in dB.
pub const LOUDNESS_GAIN_MAX_DB: f32 = 24.0;
/// CapCut 10.0 default `Audio > Basic > Enhance voice` intensity (`SoundEditSettingSubView.qml`
/// `VocalBeautifyViewModel.getDefaultSoundLevel()` = `75`).
pub const ENHANCE_VOICE_DEFAULT_INTENSITY: u8 = 75;
/// CapCut 10.0 `Enhance voice > Intensity` degree steps (`SoundEditSettingSubView.qml:621`:
/// `degreeTable: [0, 25, 50, 75, 100]`, `stepSize: 25`).
pub const ENHANCE_VOICE_DEGREE_STEPS: [u8; 5] = [0, 25, 50, 75, 100];
/// Step increment for `Enhance voice > Intensity` (`SoundEditSettingSubView.qml:620`).
pub const ENHANCE_VOICE_STEP: u8 = 25;

/// Snaps a raw `Enhance voice > Intensity` value (`0.0..=100.0`) to CapCut 10.0's exact
/// `degreeTable` `[0, 25, 50, 75, 100]` (`SoundEditSettingSubView.qml:631-639`).
#[must_use]
pub fn snap_enhance_voice_intensity(raw: f32) -> u8 {
    let clamped = if raw.is_finite() {
        raw.clamp(0.0, 100.0)
    } else {
        f32::from(ENHANCE_VOICE_DEFAULT_INTENSITY)
    };
    let step = f32::from(ENHANCE_VOICE_STEP);
    let count = (clamped / step).floor();
    let rem = clamped - count * step;
    let snapped = if rem >= step * 0.5 {
        (count + 1.0) * step
    } else {
        count * step
    };
    (snapped.round() as i32).clamp(0, 100) as u8
}

/// Neutral-loudness (`0.0 dB` gain delta) stereo-preserving FFmpeg broadband noise reduction
/// fallback for `Audio > Basic > Reduce noise` (`CCAudioNoiseFilter`), used only when the local
/// neural `gtcrn_simple.onnx` denoiser is unavailable offline.
pub const REDUCE_NOISE_FFMPEG_FALLBACK_AF: &str = "highpass=f=55,afftdn=nr=18:nf=-38:tn=1";
/// Offline FFmpeg fallback filter for `Audio > Basic > Isolate voice` (`Keep vocal`) used ONLY
/// when the local neural `Kim_Vocal_2.onnx` stem separator is unavailable offline.
pub const ISOLATE_VOICE_KEEP_FFMPEG_FALLBACK_AF: &str =
    "highpass=f=85,lowpass=f=9000,afftdn=nr=12:nf=-38:tn=1";
/// Offline FFmpeg fallback filter for `Audio > Basic > Isolate voice` (`Remove vocal`) used ONLY
/// when the local neural `Kim_Vocal_2.onnx` stem separator is unavailable offline.
pub const ISOLATE_VOICE_REMOVE_FFMPEG_FALLBACK_AF: &str = "stereotools=mlev=0.05:slev=1.25";

/// One CapCut 10.0 `Audio translator` / `Video translator` language entry (`AITranslateGroup.qml`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioTranslatorLangSpec {
    /// Exact CapCut 10.0 UI label (e.g. `"Detect source language"`, `"Arabic"`, `"Indonesian"`).
    pub name: &'static str,
    /// Whisper / translation ISO language code (`"auto"`, `"ar"`, `"id"`, `"zh-CN"`, etc.).
    pub code: &'static str,
    /// Multilingual neural TTS language code (`"ar"`, `"id"`, `"zh-CN"`, `"tl"`, etc.).
    pub tts_code: &'static str,
}

/// CapCut 10.0 `Audio translator` / `Video translator` source languages (`AITranslateGroup.qml`
/// `sourceLanguageList`, verified against `f_075.png`: `"Detect source language"` + 98 languages).
pub const AUDIO_TRANSLATOR_SOURCE_LANGUAGES: &[AudioTranslatorLangSpec] = &[
    AudioTranslatorLangSpec { name: "Detect source language", code: "auto", tts_code: "en" },
    AudioTranslatorLangSpec { name: "Afrikaans", code: "af", tts_code: "af" },
    AudioTranslatorLangSpec { name: "Amharic", code: "am", tts_code: "am" },
    AudioTranslatorLangSpec { name: "Arabic", code: "ar", tts_code: "ar" },
    AudioTranslatorLangSpec { name: "Armenian", code: "hy", tts_code: "hy" },
    AudioTranslatorLangSpec { name: "Assamese", code: "as", tts_code: "bn" },
    AudioTranslatorLangSpec { name: "Asturian", code: "es", tts_code: "es" },
    AudioTranslatorLangSpec { name: "Azerbaijani", code: "az", tts_code: "tr" },
    AudioTranslatorLangSpec { name: "Belarusian", code: "be", tts_code: "ru" },
    AudioTranslatorLangSpec { name: "Bengali", code: "bn", tts_code: "bn" },
    AudioTranslatorLangSpec { name: "Bosnian", code: "bs", tts_code: "bs" },
    AudioTranslatorLangSpec { name: "Bulgarian", code: "bg", tts_code: "bg" },
    AudioTranslatorLangSpec { name: "Burmese", code: "my", tts_code: "my" },
    AudioTranslatorLangSpec { name: "Cantonese", code: "yue", tts_code: "zh-TW" },
    AudioTranslatorLangSpec { name: "Catalan", code: "ca", tts_code: "ca" },
    AudioTranslatorLangSpec { name: "Cebuano", code: "ceb", tts_code: "tl" },
    AudioTranslatorLangSpec { name: "Chinese", code: "zh", tts_code: "zh-CN" },
    AudioTranslatorLangSpec { name: "Chichewa", code: "ny", tts_code: "en" },
    AudioTranslatorLangSpec { name: "Croatian", code: "hr", tts_code: "hr" },
    AudioTranslatorLangSpec { name: "Czech", code: "cs", tts_code: "cs" },
    AudioTranslatorLangSpec { name: "Danish", code: "da", tts_code: "da" },
    AudioTranslatorLangSpec { name: "Dutch", code: "nl", tts_code: "nl" },
    AudioTranslatorLangSpec { name: "English", code: "en", tts_code: "en" },
    AudioTranslatorLangSpec { name: "Estonian", code: "et", tts_code: "et" },
    AudioTranslatorLangSpec { name: "Finnish", code: "fi", tts_code: "fi" },
    AudioTranslatorLangSpec { name: "Filipino", code: "tl", tts_code: "tl" },
    AudioTranslatorLangSpec { name: "Fulah", code: "ff", tts_code: "fr" },
    AudioTranslatorLangSpec { name: "French", code: "fr", tts_code: "fr" },
    AudioTranslatorLangSpec { name: "Ganda", code: "lg", tts_code: "sw" },
    AudioTranslatorLangSpec { name: "German", code: "de", tts_code: "de" },
    AudioTranslatorLangSpec { name: "Georgian", code: "ka", tts_code: "ka" },
    AudioTranslatorLangSpec { name: "Greek", code: "el", tts_code: "el" },
    AudioTranslatorLangSpec { name: "Galician", code: "gl", tts_code: "es" },
    AudioTranslatorLangSpec { name: "Gujarati", code: "gu", tts_code: "gu" },
    AudioTranslatorLangSpec { name: "Hausa", code: "ha", tts_code: "en" },
    AudioTranslatorLangSpec { name: "Hebrew", code: "iw", tts_code: "iw" },
    AudioTranslatorLangSpec { name: "Hindi", code: "hi", tts_code: "hi" },
    AudioTranslatorLangSpec { name: "Hungarian", code: "hu", tts_code: "hu" },
    AudioTranslatorLangSpec { name: "Icelandic", code: "is", tts_code: "is" },
    AudioTranslatorLangSpec { name: "Indonesian", code: "id", tts_code: "id" },
    AudioTranslatorLangSpec { name: "Igbo", code: "ig", tts_code: "en" },
    AudioTranslatorLangSpec { name: "Irish", code: "ga", tts_code: "en" },
    AudioTranslatorLangSpec { name: "Italian", code: "it", tts_code: "it" },
    AudioTranslatorLangSpec { name: "Japanese", code: "ja", tts_code: "ja" },
    AudioTranslatorLangSpec { name: "Javanese", code: "jw", tts_code: "jw" },
    AudioTranslatorLangSpec { name: "Kabuverdianu", code: "pt", tts_code: "pt" },
    AudioTranslatorLangSpec { name: "Kannada", code: "kn", tts_code: "kn" },
    AudioTranslatorLangSpec { name: "Kazakh", code: "kk", tts_code: "ru" },
    AudioTranslatorLangSpec { name: "Khmer", code: "km", tts_code: "km" },
    AudioTranslatorLangSpec { name: "Korean", code: "ko", tts_code: "ko" },
    AudioTranslatorLangSpec { name: "Kurdish", code: "ku", tts_code: "tr" },
    AudioTranslatorLangSpec { name: "Kyrgyz", code: "ky", tts_code: "ru" },
    AudioTranslatorLangSpec { name: "Luxembourgish", code: "lb", tts_code: "de" },
    AudioTranslatorLangSpec { name: "Lao", code: "lo", tts_code: "th" },
    AudioTranslatorLangSpec { name: "Lingala", code: "ln", tts_code: "fr" },
    AudioTranslatorLangSpec { name: "Lithuanian", code: "lt", tts_code: "lt" },
    AudioTranslatorLangSpec { name: "Luo", code: "sw", tts_code: "sw" },
    AudioTranslatorLangSpec { name: "Latvian", code: "lv", tts_code: "lv" },
    AudioTranslatorLangSpec { name: "Macedonian", code: "mk", tts_code: "mk" },
    AudioTranslatorLangSpec { name: "Malayalam", code: "ml", tts_code: "ml" },
    AudioTranslatorLangSpec { name: "Mongolian", code: "mn", tts_code: "ru" },
    AudioTranslatorLangSpec { name: "Māori", code: "mi", tts_code: "en" },
    AudioTranslatorLangSpec { name: "Marathi", code: "mr", tts_code: "mr" },
    AudioTranslatorLangSpec { name: "Malay", code: "ms", tts_code: "ms" },
    AudioTranslatorLangSpec { name: "Maltese", code: "mt", tts_code: "it" },
    AudioTranslatorLangSpec { name: "Nepali", code: "ne", tts_code: "ne" },
    AudioTranslatorLangSpec { name: "Norwegian", code: "no", tts_code: "no" },
    AudioTranslatorLangSpec { name: "Northern Sotho", code: "nso", tts_code: "en" },
    AudioTranslatorLangSpec { name: "Occitan", code: "oc", tts_code: "fr" },
    AudioTranslatorLangSpec { name: "Odia", code: "or", tts_code: "hi" },
    AudioTranslatorLangSpec { name: "Punjabi", code: "pa", tts_code: "pa" },
    AudioTranslatorLangSpec { name: "Persian", code: "fa", tts_code: "ar" },
    AudioTranslatorLangSpec { name: "Polish", code: "pl", tts_code: "pl" },
    AudioTranslatorLangSpec { name: "Pashto", code: "ps", tts_code: "ur" },
    AudioTranslatorLangSpec { name: "Portuguese (Brazil)", code: "pt", tts_code: "pt" },
    AudioTranslatorLangSpec { name: "Romanian", code: "ro", tts_code: "ro" },
    AudioTranslatorLangSpec { name: "Russian", code: "ru", tts_code: "ru" },
    AudioTranslatorLangSpec { name: "Sindhi", code: "sd", tts_code: "ur" },
    AudioTranslatorLangSpec { name: "Shona", code: "sn", tts_code: "en" },
    AudioTranslatorLangSpec { name: "Somali", code: "so", tts_code: "en" },
    AudioTranslatorLangSpec { name: "Serbian", code: "sr", tts_code: "sr" },
    AudioTranslatorLangSpec { name: "Slovak", code: "sk", tts_code: "sk" },
    AudioTranslatorLangSpec { name: "Slovenian", code: "sl", tts_code: "sl" },
    AudioTranslatorLangSpec { name: "Swahili", code: "sw", tts_code: "sw" },
    AudioTranslatorLangSpec { name: "Swedish", code: "sv", tts_code: "sv" },
    AudioTranslatorLangSpec { name: "Tamil", code: "ta", tts_code: "ta" },
    AudioTranslatorLangSpec { name: "Tajik", code: "tg", tts_code: "ru" },
    AudioTranslatorLangSpec { name: "Telugu", code: "te", tts_code: "te" },
    AudioTranslatorLangSpec { name: "Thai", code: "th", tts_code: "th" },
    AudioTranslatorLangSpec { name: "Turkish", code: "tr", tts_code: "tr" },
    AudioTranslatorLangSpec { name: "Ukrainian", code: "uk", tts_code: "uk" },
    AudioTranslatorLangSpec { name: "Umbundu", code: "pt", tts_code: "pt" },
    AudioTranslatorLangSpec { name: "Urdu", code: "ur", tts_code: "ur" },
    AudioTranslatorLangSpec { name: "Uzbek", code: "uz", tts_code: "tr" },
    AudioTranslatorLangSpec { name: "Vietnamese", code: "vi", tts_code: "vi" },
    AudioTranslatorLangSpec { name: "Welsh", code: "cy", tts_code: "cy" },
    AudioTranslatorLangSpec { name: "Wolof", code: "wo", tts_code: "fr" },
    AudioTranslatorLangSpec { name: "Xhosa", code: "xh", tts_code: "en" },
    AudioTranslatorLangSpec { name: "Zulu", code: "zu", tts_code: "en" },
];

/// CapCut 10.0 `Audio translator` / `Video translator` target languages (`AITranslateGroup.qml`
/// `targetLanguageList`, exact alphabetical order verified from `f_080.png`:
/// `Arabic, Bulgarian, Chinese, Croatian, Czech, Danish, Dutch, English, Finnish, Filipino, ...`).
pub const AUDIO_TRANSLATOR_TARGET_LANGUAGES: &[AudioTranslatorLangSpec] = &[
    AudioTranslatorLangSpec { name: "Arabic", code: "ar", tts_code: "ar" },
    AudioTranslatorLangSpec { name: "Bulgarian", code: "bg", tts_code: "bg" },
    AudioTranslatorLangSpec { name: "Chinese", code: "zh-CN", tts_code: "zh-CN" },
    AudioTranslatorLangSpec { name: "Croatian", code: "hr", tts_code: "hr" },
    AudioTranslatorLangSpec { name: "Czech", code: "cs", tts_code: "cs" },
    AudioTranslatorLangSpec { name: "Danish", code: "da", tts_code: "da" },
    AudioTranslatorLangSpec { name: "Dutch", code: "nl", tts_code: "nl" },
    AudioTranslatorLangSpec { name: "English", code: "en", tts_code: "en" },
    AudioTranslatorLangSpec { name: "Finnish", code: "fi", tts_code: "fi" },
    AudioTranslatorLangSpec { name: "Filipino", code: "tl", tts_code: "tl" },
    AudioTranslatorLangSpec { name: "French", code: "fr", tts_code: "fr" },
    AudioTranslatorLangSpec { name: "German", code: "de", tts_code: "de" },
    AudioTranslatorLangSpec { name: "Greek", code: "el", tts_code: "el" },
    AudioTranslatorLangSpec { name: "Hindi", code: "hi", tts_code: "hi" },
    AudioTranslatorLangSpec { name: "Hungarian", code: "hu", tts_code: "hu" },
    AudioTranslatorLangSpec { name: "Indonesian", code: "id", tts_code: "id" },
    AudioTranslatorLangSpec { name: "Italian", code: "it", tts_code: "it" },
    AudioTranslatorLangSpec { name: "Japanese", code: "ja", tts_code: "ja" },
    AudioTranslatorLangSpec { name: "Korean", code: "ko", tts_code: "ko" },
    AudioTranslatorLangSpec { name: "Malay", code: "ms", tts_code: "ms" },
    AudioTranslatorLangSpec { name: "Norwegian", code: "no", tts_code: "no" },
    AudioTranslatorLangSpec { name: "Polish", code: "pl", tts_code: "pl" },
    AudioTranslatorLangSpec { name: "Portuguese (Brazil)", code: "pt", tts_code: "pt" },
    AudioTranslatorLangSpec { name: "Romanian", code: "ro", tts_code: "ro" },
    AudioTranslatorLangSpec { name: "Russian", code: "ru", tts_code: "ru" },
    AudioTranslatorLangSpec { name: "Slovak", code: "sk", tts_code: "sk" },
    AudioTranslatorLangSpec { name: "Spanish", code: "es", tts_code: "es" },
    AudioTranslatorLangSpec { name: "Swedish", code: "sv", tts_code: "sv" },
    AudioTranslatorLangSpec { name: "Tamil", code: "ta", tts_code: "ta" },
    AudioTranslatorLangSpec { name: "Thai", code: "th", tts_code: "th" },
    AudioTranslatorLangSpec { name: "Turkish", code: "tr", tts_code: "tr" },
    AudioTranslatorLangSpec { name: "Ukrainian", code: "uk", tts_code: "uk" },
    AudioTranslatorLangSpec { name: "Vietnamese", code: "vi", tts_code: "vi" },
];

/// Resolves a source language entry by index (clamped safely to `0 = Detect source language`).
#[must_use]
pub fn audio_translator_source_spec(idx: usize) -> AudioTranslatorLangSpec {
    AUDIO_TRANSLATOR_SOURCE_LANGUAGES
        .get(idx)
        .copied()
        .unwrap_or(AUDIO_TRANSLATOR_SOURCE_LANGUAGES[0])
}

/// Resolves a target language entry by index.
#[must_use]
pub fn audio_translator_target_spec(idx: usize) -> Option<AudioTranslatorLangSpec> {
    AUDIO_TRANSLATOR_TARGET_LANGUAGES.get(idx).copied()
}

/// Computes CapCut 10.0 `Audio translator` estimated credits for a clip duration
/// (`round(duration_secs * 2.0).max(1)`: verified `46.7s -> 93` credits in `f_084.png`/`f_090.png`).
#[must_use]
pub fn audio_translator_credits_for_duration(duration_secs: f64) -> u32 {
    if !duration_secs.is_finite() || duration_secs <= 0.0 {
        return 1;
    }
    (duration_secs * 2.0).round().max(1.0) as u32
}

/// Builds the offline FFmpeg studio-voice enhancement `-af` fallback filter graph for `intensity`
/// (`0..=100`, used only when neural `Kim_Vocal_2 + GTCRN` ONNX models are unavailable offline).
/// Calibrated to CapCut 10.0's measured studio vocal EQ/compression profile; returns `None` at `0`.
#[must_use]
pub fn enhance_voice_ffmpeg_filter(intensity: u8) -> Option<String> {
    let snapped = snap_enhance_voice_intensity(f32::from(intensity));
    if snapped == 0 {
        return None;
    }
    let s = (f32::from(snapped) / 100.0).clamp(0.0, 1.0);
    let nr_db = 8.0 + 18.0 * s;
    let chest_db = 0.8 * s;
    let presence_db = 2.0 * s;
    let clarity_db = 2.2 * s;
    let air_db = 3.2 * s;
    let comp_ratio = 1.5 + 0.8 * s;
    let comp_makeup = 1.0 + 2.2 * s;
    Some(format!(
        "highpass=f=70,afftdn=nr={nr_db:.1}:nf=-35:tn=1,\
equalizer=f=160:t=q:w=1.0:g={chest_db:.2},equalizer=f=3600:t=q:w=0.9:g={presence_db:.2},\
equalizer=f=6800:t=q:w=1.0:g={clarity_db:.2},treble=g={air_db:.2}:f=11000,\
acompressor=threshold=-20dB:ratio={comp_ratio:.2}:attack=6:release=110:makeup={comp_makeup:.2},\
alimiter=limit=0.96:attack=3:release=50"
    ))
}

/// Per-clip CapCut 10.0 `Audio > Basic`, `Normalize loudness`, `Enhance voice`, and
/// `Audio translator` / `Video translator` settings (`SoundEditSettingSubView.qml:219-658`,
/// `AITranslateGroup.qml`):
/// - `basic_enabled`: `Basic` group checkbox (when `false`, bypasses Volume & Fade edits)
/// - `fade_in_secs` / `fade_out_secs`: non-keyframeable fade envelope durations (`0.0..=min(10.0, clip_dur)`)
/// - `volume_keyframes`: per-clip Volume dB keyframes (`QmlKeyframe.KFTypeVolume`)
/// - `target_loudness_lufs` / `measured_loudness_lufs` / `normalize_gain_db`: EBU R128 `-23 LUFS`
///   loudness normalization state (applied additively while keeping the `Volume` slider at `0.0dB`)
/// - `enhance_voice_intensity`: `Enhance voice > Intensity` degree value (`0/25/50/75/100`, default `75`)
/// - `audio_translator_*`: per-clip `Audio translator` / `Video translator` state (`enabled`,
///   `source_idx`, `target_idx`, `lip_sync`, and applied source/target language indices).
#[derive(Debug, Clone, PartialEq)]
pub struct AudioBasicSettings {
    pub basic_enabled: bool,
    pub fade_in_secs: f32,
    pub fade_out_secs: f32,
    pub volume_keyframes: Vec<ScalarKeyframe>,
    pub target_loudness_lufs: f32,
    pub measured_loudness_lufs: Option<f32>,
    pub normalize_gain_db: f32,
    pub enhance_voice_intensity: u8,
    pub audio_translator_enabled: bool,
    pub audio_translator_source_idx: usize,
    pub audio_translator_target_idx: Option<usize>,
    pub audio_translator_lip_sync: bool,
    pub audio_translator_applied_source_idx: Option<usize>,
    pub audio_translator_applied_target_idx: Option<usize>,
    /// `Audio > Basic > Fill channel` checkbox (`SoundEditSettingSubView.qml:1031` `channelConfigChecked`).
    pub fill_channel_enabled: bool,
    /// `Audio > Basic > Fill channel` mode (`channelConfigIndex`: `None` / `Fill right with left` / `Fill left with right`).
    pub fill_channel_mode: AudioFillChannelMode,
    /// `Audio > Speed > Change audio pitch` (`SoundSpeedChangeSettingSubView.qml` `baseViewModel.tone`):
    /// `false` preserves original pitch (`atempo`), `true` shifts pitch proportionally with speed (`asetrate`).
    pub change_audio_pitch: bool,
    /// Active CapCut 10.0 `Audio > Voice changer > Voice filters` preset ID (`None` = `Original`).
    pub voice_filter_id: Option<String>,
    /// Primary Voice filter slider value (`0.0..=100.0`, e.g. `Strength`, `Pitch`, `Quantity`, `Frequency`).
    pub voice_filter_param0: f32,
    /// Secondary Voice filter slider value (`0.0..=100.0`, e.g. `Noise`, `Strength`, `Amplitude`).
    pub voice_filter_param1: f32,
    /// Active CapCut 10.0 `Audio > Voice changer > Voice characters` preset ID (`None` = `Original`).
    pub voice_character_id: Option<String>,
    /// Primary Voice character slider value (`0.0..=100.0`, e.g. `Pitch`, `Strength`).
    pub voice_character_param0: f32,
    /// Secondary Voice character slider value (`0.0..=100.0`, e.g. `Timbre`, `Noise`).
    pub voice_character_param1: f32,
    /// Active CapCut 10.0 `Audio > Voice changer > Speech to song` preset ID (`None` = `∅` None).
    pub speech_to_song_id: Option<String>,
}

impl Default for AudioBasicSettings {
    fn default() -> Self {
        Self {
            basic_enabled: true,
            fade_in_secs: 0.0,
            fade_out_secs: 0.0,
            volume_keyframes: Vec::new(),
            target_loudness_lufs: DEFAULT_TARGET_LOUDNESS_LUFS,
            measured_loudness_lufs: None,
            normalize_gain_db: 0.0,
            enhance_voice_intensity: ENHANCE_VOICE_DEFAULT_INTENSITY,
            audio_translator_enabled: false,
            audio_translator_source_idx: 0,
            audio_translator_target_idx: None,
            audio_translator_lip_sync: true,
            audio_translator_applied_source_idx: None,
            audio_translator_applied_target_idx: None,
            fill_channel_enabled: false,
            fill_channel_mode: AudioFillChannelMode::None,
            change_audio_pitch: false,
            voice_filter_id: None,
            voice_filter_param0: 100.0,
            voice_filter_param1: 100.0,
            voice_character_id: None,
            voice_character_param0: 100.0,
            voice_character_param1: 100.0,
            speech_to_song_id: None,
        }
    }
}

/// CapCut `10.1.0.4336` `Auto adjust` (`smart_color`) default intensity (`0..=100`).
pub const AUTO_ADJUST_DEFAULT_INTENSITY: u8 = 80;

/// Per-clip CapCut 10.0 quick-toolbar effect/transform/audio toggles (`MainTimeLineToolBar.qml`
/// + `MainTimelineToolbarPopup.qml`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipQuickTools {
    /// Horizontal mirror flip (`Mirror`, `mirror_1.svg`).
    pub mirror_h: bool,
    /// Reverse playback toggle (`Reverse`, `reverse_1.svg`).
    pub reversed: bool,
    /// Source `[trim_in, trim_out]` window captured when the cached reversed `.mp4` was built,
    /// so subsequent splits/trims on a reversed clip map cleanly into the single reversed media
    /// file without re-encoding (`None` when not reversed or using direct fallback).
    pub reversed_source_range: Option<(f64, f64)>,
    /// Optional fixed source timestamp when this segment is a Freeze frame (`Freeze`, `freeze_1.svg`).
    pub frozen_frame_secs: Option<f64>,
    /// Auto background removal (`Remove background`, `auto_removal2.svg`).
    pub auto_removal: bool,
    /// Feather slider (`0..=100`, default `0`) when `auto_removal` is ON.
    pub auto_removal_feather: u8,
    /// Expand slider (`-20..=20`, default `0`) when `auto_removal` is ON.
    pub auto_removal_expand: i8,
    /// Auto color adjust (`Auto adjust`, `auto_adjust2.svg`).
    pub auto_adjust: bool,
    /// Auto adjust intensity (`0..=100`, CapCut `10.1.0.4336` default `80`).
    pub auto_adjust_intensity: u8,
    /// Color match (`Make colors consistent` / `Video > Adjust > Color match`).
    pub color_match: bool,
    /// Color match intensity (`0..=100`, CapCut `10.2.0.4372` default `50`).
    pub color_match_intensity: u8,
    /// Video stabilization (`Enhance visuals` -> `Stabilize`).
    pub stabilize: bool,
    /// Video stabilization level (`Video > Basic > Stabilize > Level`).
    pub stabilize_level: VideoStabilizeLevel,
    /// Image/video quality enhancement (`Enhance visuals` / `Enhance quality`).
    pub enhance_quality: bool,
    /// Enhance quality preset (`Video > Basic > Enhance quality > Level`).
    pub enhance_quality_level: VideoEnhanceQualityLevel,
    /// Video image noise reduction (`Video > Basic > Reduce image noise`).
    pub reduce_image_noise: bool,
    /// Video image noise reduction level (`Weak` / `Strong`).
    pub reduce_image_noise_level: VideoReduceNoiseLevel,
    /// Video optical flow frame interpolation (`Video > Basic > Optical flow`).
    pub optical_flow: bool,
    /// Video optical flow target frame rate (`30 fps` / `50 fps` / `60 fps`).
    pub optical_flow_fps: VideoOpticalFlowFps,
    /// Audio has been detached from this video clip (`Extract audio`).
    pub audio_extracted: bool,
    /// Companion extracted audio clip ID on an overlay track so restoring audio removes it cleanly.
    pub extracted_audio_clip_id: Option<u64>,
    /// When `true`, this clip is an extracted audio-only segment referencing a Video asset's audio track.
    pub is_extracted_audio: bool,
    /// Vocal isolation toggle (`Isolate voice` / `Vocal isolation`).
    pub vocal_isolation: bool,
    /// `true` = Keep vocal, `false` = Remove vocal (CapCut `MainTimelineToolbarPopup.qml` default `Keep vocal`).
    pub vocal_isolation_keep: bool,
    /// Audio noise reduction (`Enhance audio` / `Reduce noise`).
    pub reduce_noise: bool,
    /// Studio voice enhancement (`Enhance audio` / `Enhance voice`).
    pub enhance_voice: bool,
    /// Loudness normalization (`Enhance audio` / `Normalize loudness`).
    pub normalize_loudness: bool,
    /// Audio auto-beat mode (`Auto mark beats`: `None`, `Some(0)` = Beats 1, `Some(1)` = Beats 2, `Some(2)` = Melody).
    pub ai_beat_mode: Option<u8>,
}

impl Default for ClipQuickTools {
    fn default() -> Self {
        Self {
            mirror_h: false,
            reversed: false,
            reversed_source_range: None,
            frozen_frame_secs: None,
            auto_removal: false,
            auto_removal_feather: 0,
            auto_removal_expand: 0,
            auto_adjust: false,
            auto_adjust_intensity: AUTO_ADJUST_DEFAULT_INTENSITY,
            color_match: false,
            color_match_intensity: crate::color_match::GLOBAL_COLOR_MATCH_DEFAULT_INTENSITY,
            stabilize: false,
            stabilize_level: VideoStabilizeLevel::Recommended,
            enhance_quality: false,
            enhance_quality_level: VideoEnhanceQualityLevel::Uhd,
            reduce_image_noise: false,
            reduce_image_noise_level: VideoReduceNoiseLevel::Weak,
            optical_flow: false,
            optical_flow_fps: VideoOpticalFlowFps::Fps50,
            audio_extracted: false,
            extracted_audio_clip_id: None,
            is_extracted_audio: false,
            vocal_isolation: false,
            vocal_isolation_keep: true,
            reduce_noise: false,
            enhance_voice: false,
            normalize_loudness: false,
            ai_beat_mode: None,
        }
    }
}

impl ClipQuickTools {
    /// Returns `true` when either `Stabilize` or `Enhance quality` is ON (`enhance_quality_tools_on2.svg`).
    #[must_use]
    pub const fn enhance_visuals_active(&self) -> bool {
        self.stabilize || self.enhance_quality
    }

    /// Returns `true` when either `Extract audio` or `Isolate voice` is ON (`extract_audio_on2.svg`).
    #[must_use]
    pub const fn extract_audio_group_active(&self) -> bool {
        self.audio_extracted || self.vocal_isolation
    }

    /// Returns `true` when any audio enhancement feature is ON (`enhance_audio_on2.svg`).
    #[must_use]
    pub const fn enhance_audio_active(&self) -> bool {
        self.reduce_noise || self.enhance_voice || self.normalize_loudness
    }
}

/// A single control point along a clip's variable/curve speed envelope (`Speed > Curve`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeedCurvePoint {
    /// Normalized position along clip duration (`0.0..=1.0`).
    pub t: f32,
    /// Playback speed multiplier (`0.1..=10.0`, default `1.0`).
    pub speed: f32,
}

/// Exact CapCut Desktop 10.1.0.4336 `VideoCuttingDialogViewModel` (`VECreator.dll`
/// `0x182b833cd..0x182b835ba`) crop aspect ratio dropdown presets.
pub const CAPCUT_CROP_RATIOS: [(&str, Option<f32>); 6] = [
    ("Free", None),
    ("1:1", Some(1.0)),
    ("3:4", Some(3.0 / 4.0)),
    ("4:3", Some(4.0 / 3.0)),
    ("16:9", Some(16.0 / 9.0)),
    ("9:16", Some(9.0 / 16.0)),
];

/// Drag handle identifiers matching CapCut `VEBoxFrame.qml` (`dotLT..dotRB`, `dotL..dotB`,
/// plus interior pan `Center`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CropDragHandle {
    Center,
    LeftTop,
    Top,
    RightTop,
    Right,
    RightBottom,
    Bottom,
    LeftBottom,
    Left,
}

/// Non-destructive normalized crop rectangle + rotation (`Edit > Crop`, CapCut 10.1
/// `VideoCuttingDialog.qml` + `VEBoxFrame.qml`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipCropRect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    /// Clockwise crop rotation in degrees (`-180.0..=180.0`), matching `rotateSlider.curValue`.
    pub rotate_deg: f32,
    /// Selected index in `CAPCUT_CROP_RATIOS` (`0=Free`, `1=1:1`, `2=3:4`, `3=4:3`, `4=16:9`, `5=9:16`).
    pub ratio_idx: usize,
}

impl Default for ClipCropRect {
    fn default() -> Self {
        Self {
            left: 0.0,
            top: 0.0,
            right: 1.0,
            bottom: 1.0,
            rotate_deg: 0.0,
            ratio_idx: 0,
        }
    }
}

impl ClipCropRect {
    /// Returns `true` when the crop covers the entire frame with no inset and zero rotation.
    #[must_use]
    pub fn is_full(self) -> bool {
        self.left <= 1e-4
            && self.top <= 1e-4
            && self.right >= 1.0 - 1e-4
            && self.bottom >= 1.0 - 1e-4
            && self.rotate_deg.abs() <= 1e-3
    }

    /// Returns clamped normalized `(width, height)` of the crop rectangle (`0.05..=1.0`).
    #[must_use]
    pub fn normalized_size(self) -> (f32, f32) {
        (
            (self.right - self.left).clamp(0.05, 1.0),
            (self.bottom - self.top).clamp(0.05, 1.0),
        )
    }

    /// Returns the effective pixel dimensions `(cropped_w, cropped_h)` after applying this crop
    /// to a source frame of `(src_w, src_h)`.
    #[must_use]
    pub fn cropped_dimensions(self, src_w: f32, src_h: f32) -> (f32, f32) {
        let (cw, ch) = self.normalized_size();
        ((src_w.max(1.0) * cw).max(1.0), (src_h.max(1.0) * ch).max(1.0))
    }

    /// Returns CapCut `VideoCuttingDialog.qml:95-103` exact auto-zoom scale factor required so a
    /// source rectangle `(src_w, src_h)` rotated by `rotate_deg` completely covers its unrotated
    /// bounding frame with zero black corner triangles.
    #[must_use]
    pub fn rotation_cover_scale(src_w: f32, src_h: f32, rotate_deg: f32) -> f32 {
        if rotate_deg.abs() <= 1e-4 {
            return 1.0;
        }
        let rad = rotate_deg.to_radians();
        let w = src_w.max(1.0);
        let h = src_h.max(1.0);
        let (short_side, long_side) = if w > h { (h, w) } else { (w, h) };
        rad.cos().abs() + rad.sin().abs() * (long_side / short_side)
    }

    /// Maps the 4 corners `[LT, RT, RB, LB]` of this crop rectangle back into source texture UV
    /// coordinates `(u, v) in [0.0, 1.0]^2`, accounting for `rotate_deg` and CapCut's exact
    /// `rotation_cover_scale` so GPU rendering needs only a single 4-vertex quad.
    #[must_use]
    pub fn corner_uvs(self, src_w: f32, src_h: f32) -> [(f32, f32); 4] {
        let c = self.clamped();
        let corners = [
            (c.left, c.top),
            (c.right, c.top),
            (c.right, c.bottom),
            (c.left, c.bottom),
        ];
        if c.rotate_deg.abs() <= 1e-4 {
            return corners;
        }
        let w = src_w.max(1.0);
        let h = src_h.max(1.0);
        let s = Self::rotation_cover_scale(w, h, c.rotate_deg);
        let (sin_t, cos_t) = c.rotate_deg.to_radians().sin_cos();
        let mut out = [(0.0_f32, 0.0_f32); 4];
        for (i, (nx, ny)) in corners.into_iter().enumerate() {
            let px = (nx - 0.5) * w;
            let py = (ny - 0.5) * h;
            let qx = (px * cos_t + py * sin_t) / s;
            let qy = (-px * sin_t + py * cos_t) / s;
            out[i] = ((qx / w + 0.5).clamp(0.0, 1.0), (qy / h + 0.5).clamp(0.0, 1.0));
        }
        out
    }

    /// Returns a sanitized copy with valid normalized bounds, `-180.0..=180.0` rotation, and
    /// valid `ratio_idx`.
    #[must_use]
    pub fn clamped(self) -> Self {
        let left = self.left.clamp(0.0, 0.95);
        let top = self.top.clamp(0.0, 0.95);
        let right = self.right.clamp((left + 0.05).min(1.0), 1.0);
        let bottom = self.bottom.clamp((top + 0.05).min(1.0), 1.0);
        let raw_rot = if self.rotate_deg.is_finite() {
            self.rotate_deg.clamp(-180.0, 180.0)
        } else {
            0.0
        };
        let rotate_deg = if raw_rot.abs() < 1e-3 { 0.0 } else { raw_rot };
        Self {
            left,
            top,
            right,
            bottom,
            rotate_deg,
            ratio_idx: self.ratio_idx.min(CAPCUT_CROP_RATIOS.len() - 1),
        }
    }

    /// Computes a centered crop rectangle for target aspect ratio `target_aspect = w / h`
    /// inside a source frame of aspect ratio `source_aspect = src_w / src_h`.
    #[must_use]
    pub fn centered_for_aspect(source_aspect: f32, target_aspect: f32) -> Self {
        if source_aspect <= 1e-4 || target_aspect <= 1e-4 {
            return Self::default();
        }
        if (source_aspect - target_aspect).abs() <= 1e-3 {
            return Self::default();
        }
        if target_aspect < source_aspect {
            let w_norm = (target_aspect / source_aspect).clamp(0.05, 1.0);
            let pad = (1.0 - w_norm) * 0.5;
            Self {
                left: pad,
                top: 0.0,
                right: 1.0 - pad,
                bottom: 1.0,
                rotate_deg: 0.0,
                ratio_idx: 0,
            }
        } else {
            let h_norm = (source_aspect / target_aspect).clamp(0.05, 1.0);
            let pad = (1.0 - h_norm) * 0.5;
            Self {
                left: 0.0,
                top: pad,
                right: 1.0,
                bottom: 1.0 - pad,
                rotate_deg: 0.0,
                ratio_idx: 0,
            }
        }
    }

    /// Applies CapCut `VEBoxFrame.qml:72-88` `reset()` when switching the Crop ratio dropdown to
    /// `ratio_idx` while preserving current `rotate_deg`.
    #[must_use]
    pub fn with_capcut_ratio_preset(self, source_aspect: f32, ratio_idx: usize) -> Self {
        let idx = ratio_idx.min(CAPCUT_CROP_RATIOS.len() - 1);
        let mut next = match CAPCUT_CROP_RATIOS[idx].1 {
            None => Self::default(),
            Some(target) => Self::centered_for_aspect(source_aspect, target),
        };
        next.rotate_deg = self.rotate_deg;
        next.ratio_idx = idx;
        next.clamped()
    }

    /// Applies an interactive drag delta `(dx_px, dy_px)` from `press_crop` in preview pixel
    /// coordinates `(bound_w, bound_h)` matching CapCut `VEBoxFrame.qml:112-399` (`centerMove`
    /// and all 8 `dot*Move` resize handles with exact locked-ratio clamping).
    #[must_use]
    pub fn apply_vebox_drag(
        press_crop: Self,
        handle: CropDragHandle,
        dx_px: f32,
        dy_px: f32,
        bound_w: f32,
        bound_h: f32,
        locked_ratio: Option<f32>,
    ) -> Self {
        let bw = bound_w.max(20.0);
        let bh = bound_h.max(20.0);
        let px_x = press_crop.left * bw;
        let px_y = press_crop.top * bh;
        let px_w = ((press_crop.right - press_crop.left) * bw).max(1.0);
        let px_h = ((press_crop.bottom - press_crop.top) * bh).max(1.0);

        let base_min = (bw.min(bh) * 0.12).clamp(24.0, 50.0);
        let (min_w, min_h) = match locked_ratio {
            Some(r) if r > 1e-4 => {
                if r >= 1.0 {
                    ((base_min * r).min(bw), base_min.min(bh))
                } else {
                    (base_min.min(bw), (base_min / r).min(bh))
                }
            }
            _ => (base_min.min(bw), base_min.min(bh)),
        };

        let left_bound = |off: f32| -> f32 {
            (px_x + off).clamp(0.0, (px_x + px_w - min_w).max(0.0)) - px_x
        };
        let top_bound = |off: f32| -> f32 {
            (px_y + off).clamp(0.0, (px_y + px_h - min_h).max(0.0)) - px_y
        };
        let right_bound = |off: f32| -> f32 {
            (px_x + px_w + off).clamp((px_x + min_w).min(bw), bw) - (px_x + px_w)
        };
        let bottom_bound = |off: f32| -> f32 {
            (px_y + px_h + off).clamp((px_y + min_h).min(bh), bh) - (px_y + px_h)
        };

        let mut nx = px_x;
        let mut ny = px_y;
        let mut nw = px_w;
        let mut nh = px_h;

        match handle {
            CropDragHandle::Center => {
                nx = (px_x + dx_px).clamp(0.0, (bw - px_w).max(0.0));
                ny = (px_y + dy_px).clamp(0.0, (bh - px_h).max(0.0));
            }
            CropDragHandle::LeftTop => {
                if let Some(r) = locked_ratio.filter(|r| *r > 1e-4) {
                    let valid = if dx_px.abs() >= dy_px.abs() * r { dx_px } else { dy_px * r };
                    let ox = left_bound(valid).abs();
                    let oy = top_bound(valid / r).abs();
                    let mag = ox.min(oy * r);
                    let signed = if valid >= 0.0 { mag } else { -mag };
                    nx = px_x + signed;
                    nw = px_w - signed;
                    ny = px_y + signed / r;
                    nh = px_h - signed / r;
                } else {
                    let ox = left_bound(dx_px);
                    let oy = top_bound(dy_px);
                    nx = px_x + ox;
                    nw = px_w - ox;
                    ny = px_y + oy;
                    nh = px_h - oy;
                }
            }
            CropDragHandle::RightTop => {
                if let Some(r) = locked_ratio.filter(|r| *r > 1e-4) {
                    let valid = if dx_px.abs() >= dy_px.abs() * r { dx_px } else { -dy_px * r };
                    let ox = right_bound(valid).abs();
                    let oy = top_bound(-valid / r).abs();
                    let mag = ox.min(oy * r);
                    let signed = if valid >= 0.0 { mag } else { -mag };
                    nw = px_w + signed;
                    ny = px_y - signed / r;
                    nh = px_h + signed / r;
                } else {
                    let ox = right_bound(dx_px);
                    let oy = top_bound(dy_px);
                    nw = px_w + ox;
                    ny = px_y + oy;
                    nh = px_h - oy;
                }
            }
            CropDragHandle::LeftBottom => {
                if let Some(r) = locked_ratio.filter(|r| *r > 1e-4) {
                    let valid = if dx_px.abs() >= dy_px.abs() * r { dx_px } else { -dy_px * r };
                    let ox = left_bound(valid).abs();
                    let oy = bottom_bound(-valid / r).abs();
                    let mag = ox.min(oy * r);
                    let signed = if valid >= 0.0 { mag } else { -mag };
                    nx = px_x + signed;
                    nw = px_w - signed;
                    nh = px_h - signed / r;
                } else {
                    let ox = left_bound(dx_px);
                    let oy = bottom_bound(dy_px);
                    nx = px_x + ox;
                    nw = px_w - ox;
                    nh = px_h + oy;
                }
            }
            CropDragHandle::RightBottom => {
                if let Some(r) = locked_ratio.filter(|r| *r > 1e-4) {
                    let valid = if dx_px.abs() >= dy_px.abs() * r { dx_px } else { dy_px * r };
                    let ox = right_bound(valid).abs();
                    let oy = bottom_bound(valid / r).abs();
                    let mag = ox.min(oy * r);
                    let signed = if valid >= 0.0 { mag } else { -mag };
                    nw = px_w + signed;
                    nh = px_h + signed / r;
                } else {
                    let ox = right_bound(dx_px);
                    let oy = bottom_bound(dy_px);
                    nw = px_w + ox;
                    nh = px_h + oy;
                }
            }
            CropDragHandle::Left => {
                if let Some(r) = locked_ratio.filter(|r| *r > 1e-4) {
                    let ox = left_bound(dx_px).abs();
                    let ot = top_bound((dx_px / r) * 0.5).abs();
                    let ob = bottom_bound(-(dx_px / r) * 0.5).abs();
                    let mag = ox.min(ot.min(ob) * r * 2.0);
                    let h_off = if dx_px >= 0.0 { mag } else { -mag };
                    let v_off = h_off / r;
                    nx = px_x + h_off;
                    nw = px_w - h_off;
                    ny = px_y + v_off * 0.5;
                    nh = px_h - v_off;
                } else {
                    let ox = left_bound(dx_px);
                    nx = px_x + ox;
                    nw = px_w - ox;
                }
            }
            CropDragHandle::Right => {
                if let Some(r) = locked_ratio.filter(|r| *r > 1e-4) {
                    let ox = right_bound(dx_px).abs();
                    let ot = top_bound(-(dx_px / r) * 0.5).abs();
                    let ob = bottom_bound((dx_px / r) * 0.5).abs();
                    let mag = ox.min(ot.min(ob) * r * 2.0);
                    let h_off = if dx_px >= 0.0 { mag } else { -mag };
                    let v_off = h_off / r;
                    nw = px_w + h_off;
                    ny = px_y - v_off * 0.5;
                    nh = px_h + v_off;
                } else {
                    let ox = right_bound(dx_px);
                    nw = px_w + ox;
                }
            }
            CropDragHandle::Top => {
                if let Some(r) = locked_ratio.filter(|r| *r > 1e-4) {
                    let oy = top_bound(dy_px).abs();
                    let ol = left_bound((dy_px * r) * 0.5).abs();
                    let or_ = right_bound(-(dy_px * r) * 0.5).abs();
                    let mag = oy.min(ol.min(or_) * 2.0 / r);
                    let v_off = if dy_px >= 0.0 { mag } else { -mag };
                    let h_off = v_off * r;
                    nx = px_x + h_off * 0.5;
                    nw = px_w - h_off;
                    ny = px_y + v_off;
                    nh = px_h - v_off;
                } else {
                    let oy = top_bound(dy_px);
                    ny = px_y + oy;
                    nh = px_h - oy;
                }
            }
            CropDragHandle::Bottom => {
                if let Some(r) = locked_ratio.filter(|r| *r > 1e-4) {
                    let oy = bottom_bound(dy_px).abs();
                    let ol = left_bound(-(dy_px * r) * 0.5).abs();
                    let or_ = right_bound((dy_px * r) * 0.5).abs();
                    let mag = oy.min(ol.min(or_) * 2.0 / r);
                    let v_off = if dy_px >= 0.0 { mag } else { -mag };
                    let h_off = v_off * r;
                    nx = px_x - h_off * 0.5;
                    nw = px_w + h_off;
                    nh = px_h + v_off;
                } else {
                    let oy = bottom_bound(dy_px);
                    nh = px_h + oy;
                }
            }
        }

        Self {
            left: (nx / bw).clamp(0.0, 0.95),
            top: (ny / bh).clamp(0.0, 0.95),
            right: ((nx + nw) / bw).clamp(0.05, 1.0),
            bottom: ((ny + nh) / bh).clamp(0.05, 1.0),
            rotate_deg: press_crop.rotate_deg,
            ratio_idx: press_crop.ratio_idx,
        }
        .clamped()
    }
}

/// One circular brush stroke painted onto the Player canvas for `Video > Basic > AI remove`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AiRemoveBrushStroke {
    /// Normalized center X (`0.0..=1.0`) inside the clip frame.
    pub x_norm: f32,
    /// Normalized center Y (`0.0..=1.0`) inside the clip frame.
    pub y_norm: f32,
    /// Normalized brush radius (`0.005..=0.25`) relative to frame shorter edge.
    pub radius_norm: f32,
}

/// One independent light source inside `Video > Basic > Relight` (`Light 1..=3`),
/// complete with real per-channel keyframes (`VECreator.dll` `VideoSmartRelightSubView.qml`).
#[derive(Debug, Clone, PartialEq)]
pub struct RelightLightSlot {
    /// `0` = Point (radial), `1` = Directional.
    pub type_idx: usize,
    /// `0` = People, `1` = Background, `2` = Both.
    pub object_idx: usize,
    pub color_rgb: [u8; 3],
    pub intensity: f32,
    pub radius: f32,
    pub distance: f32,
    pub pos_x: f32,
    pub pos_y: f32,
    pub highlights: f32,
    pub brightness: f32,
    pub kf_intensity: Vec<ScalarKeyframe>,
    pub kf_radius: Vec<ScalarKeyframe>,
    pub kf_distance: Vec<ScalarKeyframe>,
    pub kf_pos_x: Vec<ScalarKeyframe>,
    pub kf_pos_y: Vec<ScalarKeyframe>,
    pub kf_highlights: Vec<ScalarKeyframe>,
}

impl Default for RelightLightSlot {
    fn default() -> Self {
        Self {
            type_idx: 1,
            object_idx: 2,
            color_rgb: [0xC6, 0xE0, 0xF2],
            intensity: 35.0,
            radius: 60.0,
            distance: 60.0,
            pos_x: -605.0,
            pos_y: -672.0,
            highlights: 20.0,
            brightness: 80.0,
            kf_intensity: Vec::new(),
            kf_radius: Vec::new(),
            kf_distance: Vec::new(),
            kf_pos_x: Vec::new(),
            kf_pos_y: Vec::new(),
            kf_highlights: Vec::new(),
        }
    }
}

impl RelightLightSlot {
    /// Creates a secondary fill light default (`Light 2` / `Light 3`).
    #[must_use]
    pub fn secondary_fill(slot_idx: usize) -> Self {
        if slot_idx == 1 {
            Self {
                type_idx: 0,
                object_idx: 2,
                color_rgb: [0xFF, 0xCA, 0x9E],
                intensity: 30.0,
                radius: 65.0,
                distance: 55.0,
                pos_x: 520.0,
                pos_y: -420.0,
                highlights: 15.0,
                brightness: 70.0,
                ..Self::default()
            }
        } else {
            Self {
                type_idx: 0,
                object_idx: 2,
                color_rgb: [0x92, 0x7A, 0xD8],
                intensity: 28.0,
                radius: 58.0,
                distance: 50.0,
                pos_x: 0.0,
                pos_y: 480.0,
                highlights: 15.0,
                brightness: 70.0,
                ..Self::default()
            }
        }
    }
}

/// Complete per-clip CapCut 10.0 `Video > Basic` effects state (excluding `Transform`, `Blend`,
/// and the 4 `ClipQuickTools` toggles `Stabilize`/`Enhance quality`/`Reduce image noise`/`Optical flow`),
/// stored per `TimelineClip` so every change is clip-isolated and supports atomic Undo/Redo.
#[derive(Debug, Clone, PartialEq)]
pub struct VideoBasicEffects {
    // --- AI remove ---
    pub ai_remove_enabled: bool,
    /// `0` = Smart brush, `1` = Brush, `2` = Eraser.
    pub ai_remove_tool: u8,
    pub ai_remove_size: f32,
    pub ai_remove_prompt: String,
    pub ai_remove_strokes: Vec<AiRemoveBrushStroke>,
    pub ai_remove_applied: bool,

    // --- AI expand ---
    pub ai_expand_enabled: bool,
    pub ai_expand_aspect_idx: usize,
    pub ai_expand_applied: bool,

    // --- AI remix ---
    pub ai_remix_enabled: bool,
    pub ai_remix_prompt: String,
    /// Optional local FFmpeg visual style tag applied from prompt keywords (e.g. `"cinematic"`, `"bw"`, `"warm"`).
    pub ai_remix_local_style: Option<String>,

    // --- Eye contact (`VideoEyeCorrectView.qml`) ---
    pub eye_contact_enabled: bool,

    // --- Lip sync ---
    pub lip_sync_enabled: bool,
    pub lip_sync_tab: u8,
    pub lip_sync_text: String,
    pub lip_sync_voice_idx: usize,
    pub lip_sync_keep_bg_sound: bool,

    // --- Relight (`VideoSmartRelightSubView.qml`) ---
    pub relight_enabled: bool,
    pub relight_tab: u8,
    pub relight_preset_idx: usize,
    pub relight_light_idx: usize,
    pub relight_lights: Vec<RelightLightSlot>,

    // --- Auto reframe (`VideoSmartCropView.qml`) ---
    pub auto_reframe_enabled: bool,
    pub auto_reframe_ratio_idx: usize,
    pub auto_reframe_stab_idx: usize,
    pub auto_reframe_speed_idx: usize,
    pub auto_reframe_applied: bool,

    // --- Remove flickers (`VideoDeflickerView.qml`) ---
    pub remove_flickers_enabled: bool,
    /// `0` = Flashlight, `1` = Time-lapse.
    pub remove_flickers_mode_idx: usize,
    /// `0` = Weak, `1` = Recommended, `2` = Strong.
    pub remove_flickers_level_idx: usize,

    // --- AI movement (`VideoSmartMotionView.qml`) ---
    pub ai_movement_enabled: bool,
    /// `0` = None, `1` = Dynamic, `2` = Zoom, `3` = Shake, `4` = Soft.
    pub ai_movement_preset_idx: usize,
    pub ai_movement_scale: f32,
    pub ai_movement_rotation: f32,
    pub ai_movement_distance: f32,

    // --- Camera tracking (`VideoObjectLockedSubView.qml`) ---
    pub camera_tracking_enabled: bool,
    /// `0` = Face, `1` = Body, `2` = Hand, `3` = Custom.
    pub camera_tracking_target_idx: usize,
    /// Normalized target ROI `[cx, cy, w, h]` inside the clip frame (`0..=1`).
    pub camera_tracking_roi: [f32; 4],
    pub camera_tracking_applied: bool,

    // --- Motion blur (`VideoMotionBlurView.qml`) ---
    pub motion_blur_enabled: bool,
    pub motion_blur_blur: f32,
    pub motion_blur_blend: f32,
    /// `0` = Both, `1` = Forward, `2` = Backward.
    pub motion_blur_dir_idx: usize,
    /// `0` = Once, `1` = Twice, `2` = 4 times, `3` = 6 times.
    pub motion_blur_speed_idx: usize,

    // --- Canvas (`VideoBackgroundSettingSubView.qml`) ---
    pub canvas_enabled: bool,
    /// `0` = None, `1` = Blur, `2` = Color, `3` = Pattern, `4` = Brand backgrounds.
    pub canvas_mode_idx: usize,
    /// Blur strength index `0..=3` matching CapCut `model: [1/16, 6/16, 12/16, 16/16]`.
    pub canvas_blur_idx: usize,
    pub canvas_color_rgb: [u8; 3],
    pub canvas_pattern_idx: usize,
    pub canvas_brand_image_path: Option<String>,

    // --- Custom removal (`Video > Remove BG > Custom removal`, `VideoMattingSettingSubView.qml`) ---
    pub custom_removal_enabled: bool,
    pub custom_removal_applied: bool,
    /// `0` = Smart brush, `1` = Smart eraser, `2` = Brush, `3` = Eraser.
    pub custom_removal_tool: u8,
    /// Brush diameter slider `1.0..=100.0` (CapCut default `20.0`).
    pub custom_removal_size: f32,
    /// Source timestamp (seconds) where the user painted the anchor custom mask.
    pub custom_removal_anchor_secs: f64,
    /// Ordered Smart brush / Smart eraser / Brush / Eraser strokes on the anchor frame.
    pub custom_removal_strokes: Vec<crate::custom_removal::CustomRemovalStroke>,
}

impl Default for VideoBasicEffects {
    fn default() -> Self {
        Self {
            ai_remove_enabled: false,
            ai_remove_tool: 0,
            ai_remove_size: 20.0,
            ai_remove_prompt: String::new(),
            ai_remove_strokes: Vec::new(),
            ai_remove_applied: false,
            ai_expand_enabled: false,
            ai_expand_aspect_idx: 0,
            ai_expand_applied: false,
            ai_remix_enabled: false,
            ai_remix_prompt: String::new(),
            ai_remix_local_style: None,
            eye_contact_enabled: false,
            lip_sync_enabled: false,
            lip_sync_tab: 0,
            lip_sync_text: String::new(),
            lip_sync_voice_idx: 0,
            lip_sync_keep_bg_sound: false,
            relight_enabled: false,
            relight_tab: 0,
            relight_preset_idx: 1,
            relight_light_idx: 0,
            relight_lights: vec![RelightLightSlot::default(), RelightLightSlot::secondary_fill(1)],
            auto_reframe_enabled: false,
            auto_reframe_ratio_idx: 0,
            auto_reframe_stab_idx: 0,
            auto_reframe_speed_idx: 0,
            auto_reframe_applied: false,
            remove_flickers_enabled: false,
            remove_flickers_mode_idx: 0,
            remove_flickers_level_idx: 1,
            ai_movement_enabled: false,
            ai_movement_preset_idx: 0,
            ai_movement_scale: 50.0,
            ai_movement_rotation: 50.0,
            ai_movement_distance: 50.0,
            camera_tracking_enabled: false,
            camera_tracking_target_idx: 0,
            camera_tracking_roi: [0.5, 0.42, 0.26, 0.30],
            camera_tracking_applied: false,
            motion_blur_enabled: false,
            motion_blur_blur: 100.0,
            motion_blur_blend: 0.0,
            motion_blur_dir_idx: 0,
            motion_blur_speed_idx: 0,
            canvas_enabled: true,
            canvas_mode_idx: 0,
            canvas_blur_idx: 1,
            canvas_color_rgb: [0x1A, 0x1A, 0x1E],
            canvas_pattern_idx: 0,
            canvas_brand_image_path: None,
            custom_removal_enabled: false,
            custom_removal_applied: false,
            custom_removal_tool: 0,
            custom_removal_size: crate::custom_removal::CUSTOM_REMOVAL_SIZE_DEFAULT,
            custom_removal_anchor_secs: 0.0,
            custom_removal_strokes: Vec::new(),
        }
    }
}

impl VideoBasicEffects {
    /// Returns the currently selected Relight light slot (clamping index safely).
    #[must_use]
    pub fn active_relight_light(&self) -> RelightLightSlot {
        self.relight_lights
            .get(self.relight_light_idx)
            .or_else(|| self.relight_lights.first())
            .cloned()
            .unwrap_or_default()
    }

    /// Returns a mutable reference to the currently selected Relight light slot.
    pub fn active_relight_light_mut(&mut self) -> &mut RelightLightSlot {
        if self.relight_lights.is_empty() {
            self.relight_lights.push(RelightLightSlot::default());
        }
        let idx = self.relight_light_idx.min(self.relight_lights.len() - 1);
        self.relight_light_idx = idx;
        &mut self.relight_lights[idx]
    }

    /// Returns `true` when any per-clip `Video > Basic` visual effect is active.
    #[must_use]
    pub fn has_any_active(&self) -> bool {
        self.ai_remove_enabled
            || self.ai_expand_enabled
            || self.ai_remix_enabled
            || self.eye_contact_enabled
            || self.lip_sync_enabled
            || self.relight_enabled
            || self.auto_reframe_enabled
            || self.remove_flickers_enabled
            || (self.ai_movement_enabled && self.ai_movement_preset_idx > 0)
            || self.camera_tracking_enabled
            || self.motion_blur_enabled
            || (self.canvas_enabled && self.canvas_mode_idx > 0)
    }

    /// Returns `true` when `Canvas` is enabled with a non-`None` background mode.
    #[must_use]
    pub const fn has_active_canvas_bg(&self) -> bool {
        self.canvas_enabled && self.canvas_mode_idx > 0
    }
}

/// Incoming video transition attached at the start boundary (`start_secs`) of a [`TimelineClip`].
#[derive(Debug, Clone, PartialEq)]
pub struct ClipTransitionSpec {
    pub preset_id: String,
    pub title: String,
    pub duration_secs: f64,
}

/// Active color-grade filter preset attached to a [`TimelineClip`] (`Filters` tab).
#[derive(Debug, Clone, PartialEq)]
pub struct ClipFilterSpec {
    pub preset_id: String,
    pub title: String,
    pub intensity_pct: f32,
}

/// Active CapCut 10.0 `Templates` composition slot attached to a [`TimelineClip`].
#[derive(Debug, Clone, PartialEq)]
pub struct ClipTemplateSpec {
    pub template_id: String,
    pub title: String,
    pub slot_index: u16,
    pub total_slots: u16,
    pub overlay_text: String,
}

/// CapCut `10.2.0.4372` `FundamentalShapeEditSubView.qml` Fill mode (`pc_shape_color_panel_pure` /
/// `pc_shape_color_panel_gradient`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeFillMode {
    Solid,
    Gradient,
}

impl ShapeFillMode {
    pub const ALL: [Self; 2] = [Self::Solid, Self::Gradient];

    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::Solid => 0,
            Self::Gradient => 1,
        }
    }

    #[must_use]
    pub const fn from_code(v: u8) -> Self {
        match v {
            1 => Self::Gradient,
            _ => Self::Solid,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Solid => "Solid",
            Self::Gradient => "Gradient",
        }
    }
}

/// CapCut `10.2.0.4372` `FundamentalShapeEditSubView.qml` Stroke line style
/// (`pc_shape_property_stroke_style_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeStrokeStyle {
    Solid,
    Dashed,
    Dotted,
}

impl ShapeStrokeStyle {
    pub const ALL: [Self; 3] = [Self::Solid, Self::Dashed, Self::Dotted];

    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::Solid => 0,
            Self::Dashed => 1,
            Self::Dotted => 2,
        }
    }

    #[must_use]
    pub const fn from_code(v: u8) -> Self {
        match v {
            1 => Self::Dashed,
            2 => Self::Dotted,
            _ => Self::Solid,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Solid => "Solid",
            Self::Dashed => "Dashed",
            Self::Dotted => "Dotted",
        }
    }
}

/// CapCut `10.2.0.4372` `FundamentalShapeEditSubView.qml` Line/Arrow endpoint cap style
/// (`pc_shape_property_stroke_endpoints_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeEndpointCap {
    None,
    Arrow,
    Round,
}

impl ShapeEndpointCap {
    pub const ALL: [Self; 3] = [Self::None, Self::Arrow, Self::Round];

    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Arrow => 1,
            Self::Round => 2,
        }
    }

    #[must_use]
    pub const fn from_code(v: u8) -> Self {
        match v {
            1 => Self::Arrow,
            2 => Self::Round,
            _ => Self::None,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Arrow => "Arrow",
            Self::Round => "Round",
        }
    }
}

/// One anchor vertex + symmetric/independent cubic Bezier tangent handles for a CapCut
/// `10.2.0.4372` `Custom` Vector Shape (`ContourVectorView` Pen tool).
///
/// Stored in normalized `[0..=1, 0..=1]` bounding-box coordinates on [`ClipShapeSpec`] (and in raw
/// project-canvas pixels inside the ephemeral Pen drawing buffer).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CustomBezierNode {
    pub anchor: [f32; 2],
    /// Incoming cubic Bezier control handle offset relative to `anchor` (`[0, 0]` = sharp corner).
    pub handle_in: [f32; 2],
    /// Outgoing cubic Bezier control handle offset relative to `anchor` (`[0, 0]` = sharp corner).
    pub handle_out: [f32; 2],
}

impl CustomBezierNode {
    #[must_use]
    pub const fn sharp(x: f32, y: f32) -> Self {
        Self {
            anchor: [x, y],
            handle_in: [0.0, 0.0],
            handle_out: [0.0, 0.0],
        }
    }

    #[must_use]
    pub fn has_handles(&self) -> bool {
        self.handle_in[0].hypot(self.handle_in[1]) > 1e-4
            || self.handle_out[0].hypot(self.handle_out[1]) > 1e-4
    }
}

/// Parametric vector descriptor for CapCut `10.2.0.4372` Fundamental Shapes
/// (`FundamentalShapeEditSubView.qml` + `MainTimeLineSegmentShape.qml`).
#[derive(Debug, Clone, PartialEq)]
pub struct ClipShapeSpec {
    pub kind: crate::sticker_library::StickerShapeKind,
    /// Logical width in pixels (`pc_shape_property_basic_size_x`, `0..=9999` on Line/Arrow, `1..=9999` otherwise).
    pub width_px: f32,
    /// Logical height in pixels (`pc_shape_property_basic_size_y`, `0..=9999` on Line/Arrow, `1..=9999` otherwise).
    pub height_px: f32,
    /// Signed 2D vector `(dx, dy)` in local canvas pixels from Start endpoint `P0` to End endpoint `P1`
    /// for two-point `Line` / `Arrow` shapes (`isTwoPointsLine`: `|dx| == width_px`, `|dy| == height_px`).
    pub line_dx: f32,
    pub line_dy: f32,
    /// Aspect-ratio lock between `W` and `H` (`lockSrc`).
    pub lock_aspect: bool,
    /// Overall shape opacity (`pc_shape_property_basic_opacity`, `0..=100`).
    pub opacity_pct: f32,
    /// `Fill` section (`pc_shape_property_fill`, hidden for Line/Arrow).
    pub fill_enabled: bool,
    pub fill_mode: ShapeFillMode,
    pub fill_color_rgb: [u8; 3],
    pub fill_gradient_end_rgb: [u8; 3],
    pub fill_gradient_angle_deg: f32,
    pub fill_opacity_pct: f32,
    /// `Stroke` section (`pc_shape_property_stroke`).
    pub stroke_enabled: bool,
    pub stroke_style: ShapeStrokeStyle,
    pub stroke_start_cap: ShapeEndpointCap,
    pub stroke_end_cap: ShapeEndpointCap,
    pub stroke_color_rgb: [u8; 3],
    pub stroke_weight: f32,
    pub stroke_opacity_pct: f32,
    /// `Corner radius` section (`pc_shape_property_rounded`).
    pub radius_enabled: bool,
    pub corner_radius: f32,
    pub per_corner_enabled: bool,
    /// Independent `[TopLeft, TopRight, BottomRight, BottomLeft]` corner radii for Rectangle.
    pub corner_radii: [f32; 4],
    /// `Shadow` section (`pc_shape_property_shadow`).
    pub shadow_enabled: bool,
    pub shadow_color_rgb: [u8; 3],
    pub shadow_distance: f32,
    pub shadow_angle_deg: f32,
    pub shadow_opacity_pct: f32,
    /// Legacy normalized `[0..=1, 0..=1]` polygon vertices for older drafts.
    pub custom_points: Vec<[f32; 2]>,
    /// CapCut `10.2.0.4372` Custom Vector Pen cubic Bezier nodes (normalized `[0..=1, 0..=1]`).
    pub custom_nodes: Vec<CustomBezierNode>,
    /// Whether a Custom Vector Pen path is closed (`Fill` available) or open (`Stroke` + `Caps`).
    pub custom_closed: bool,
    /// Active interactive Pen drawing / Bezier node-edit mode (`ContourVectorView`).
    pub custom_drawing_active: bool,
}

impl ClipShapeSpec {
    #[must_use]
    pub fn shape_kind_code(kind: crate::sticker_library::StickerShapeKind) -> u8 {
        use crate::sticker_library::StickerShapeKind;
        match kind {
            StickerShapeKind::Square => 0,
            StickerShapeKind::Circle => 1,
            StickerShapeKind::Triangle => 2,
            StickerShapeKind::Parallelogram => 3,
            StickerShapeKind::Trapezoid => 4,
            StickerShapeKind::Line => 5,
            StickerShapeKind::Arrow => 6,
            StickerShapeKind::AnchorBox => 7,
        }
    }

    #[must_use]
    pub fn shape_kind_from_code(code: u8) -> crate::sticker_library::StickerShapeKind {
        use crate::sticker_library::StickerShapeKind;
        match code {
            1 => StickerShapeKind::Circle,
            2 => StickerShapeKind::Triangle,
            3 => StickerShapeKind::Parallelogram,
            4 => StickerShapeKind::Trapezoid,
            5 => StickerShapeKind::Line,
            6 => StickerShapeKind::Arrow,
            7 => StickerShapeKind::AnchorBox,
            _ => StickerShapeKind::Square,
        }
    }

    /// CapCut `10.2.0.4372` `FundamentalShapeGridViewModel` defaults for each of the 8 shapes.
    #[must_use]
    pub fn default_for(kind: crate::sticker_library::StickerShapeKind) -> Self {
        use crate::sticker_library::StickerShapeKind;
        let is_line = matches!(kind, StickerShapeKind::Line | StickerShapeKind::Arrow);
        let is_custom = kind == StickerShapeKind::AnchorBox;
        Self {
            kind,
            width_px: if is_custom { 0.0 } else { 569.0 },
            height_px: if is_line || is_custom { 0.0 } else { 569.0 },
            line_dx: 569.0,
            line_dy: 0.0,
            lock_aspect: false,
            opacity_pct: 100.0,
            fill_enabled: !is_line && !is_custom,
            fill_mode: ShapeFillMode::Solid,
            fill_color_rgb: [0x94, 0x94, 0x94],
            fill_gradient_end_rgb: [0x00, 0xC1, 0xCD],
            fill_gradient_angle_deg: 0.0,
            fill_opacity_pct: 100.0,
            stroke_enabled: is_line || is_custom,
            stroke_style: ShapeStrokeStyle::Solid,
            stroke_start_cap: ShapeEndpointCap::None,
            stroke_end_cap: if kind == StickerShapeKind::Arrow {
                ShapeEndpointCap::Arrow
            } else {
                ShapeEndpointCap::None
            },
            stroke_color_rgb: if is_custom {
                [0xFF, 0xFF, 0xFF]
            } else if is_line {
                [0x94, 0x94, 0x94]
            } else {
                [0xCC, 0xCC, 0xCC]
            },
            stroke_weight: 4.0,
            stroke_opacity_pct: 100.0,
            radius_enabled: !is_line && !is_custom && kind != StickerShapeKind::Circle,
            corner_radius: 0.0,
            per_corner_enabled: false,
            corner_radii: [0.0, 0.0, 0.0, 0.0],
            shadow_enabled: false,
            shadow_color_rgb: [0x00, 0x00, 0x00],
            shadow_distance: 10.0,
            shadow_angle_deg: 45.0,
            shadow_opacity_pct: 50.0,
            custom_points: Vec::new(),
            custom_nodes: Vec::new(),
            custom_closed: false,
            custom_drawing_active: is_custom,
        }
    }

    #[must_use]
    pub const fn is_line_shape(&self) -> bool {
        matches!(
            self.kind,
            crate::sticker_library::StickerShapeKind::Line
                | crate::sticker_library::StickerShapeKind::Arrow
        )
    }

    /// True while a `Custom` pen shape has fewer than 2 drawn vertices (`"Shape to draw"` state,
    /// CapCut `ShapeEditSettingSubView.qml:4273` `isDrawing` + `MainTimeLineSegmentShape.qml:59`).
    #[must_use]
    pub fn is_awaiting_custom_draw(&self) -> bool {
        self.is_custom_shape() && self.custom_nodes.len() < 2 && self.custom_points.len() < 3
    }

    /// True for a drawn open Custom Bezier curve (`!custom_closed`, `>= 2` nodes).
    #[must_use]
    pub fn is_custom_open_path(&self) -> bool {
        self.is_custom_shape() && !self.custom_closed && self.custom_nodes.len() >= 2
    }

    /// True for a drawn closed Custom Bezier shape (`custom_closed`, `>= 3` nodes).
    #[must_use]
    pub fn is_custom_closed_bezier(&self) -> bool {
        self.is_custom_shape() && self.custom_closed && self.custom_nodes.len() >= 3
    }

    #[must_use]
    pub fn supports_fill(&self) -> bool {
        !self.is_line_shape() && !self.is_custom_open_path()
    }

    #[must_use]
    pub fn supports_corner_radius(&self) -> bool {
        !self.is_line_shape()
            && !matches!(self.kind, crate::sticker_library::StickerShapeKind::Circle)
            && !(self.is_custom_shape() && !self.custom_nodes.is_empty())
    }

    #[must_use]
    pub const fn supports_per_corner_radius(&self) -> bool {
        matches!(self.kind, crate::sticker_library::StickerShapeKind::Square)
    }

    #[must_use]
    pub fn supports_endpoint_caps(&self) -> bool {
        self.is_line_shape() || self.is_custom_open_path()
    }

    /// Exact CapCut `10.2.0.4372` `MainTimeLineSegmentShape.qml` segment pill title
    /// (`pc_shape_timeline_custom_drawing => "Shape to draw"`,
    /// `pc_shape_timeline_tag_custom => "Custom shape"`, `shape_pc => "Vector image"`).
    #[must_use]
    pub fn timeline_tag_label(&self) -> &'static str {
        if self.is_awaiting_custom_draw() {
            "Shape to draw"
        } else if self.is_custom_shape() {
            "Custom shape"
        } else {
            "Vector image"
        }
    }

    #[must_use]
    pub const fn is_custom_shape(&self) -> bool {
        matches!(self.kind, crate::sticker_library::StickerShapeKind::AnchorBox)
    }

    /// Signed 2D endpoint vector `(dx, dy)` in local canvas pixels from `P0` to `P1` for
    /// `Line` / `Arrow` (`isTwoPointsLine`), always keeping non-zero segment length.
    #[must_use]
    pub fn line_vector_px(&self) -> (f32, f32) {
        let dx = if self.line_dx.is_finite() {
            self.line_dx.clamp(-9999.0, 9999.0)
        } else {
            self.width_px.clamp(0.0, 9999.0)
        };
        let dy = if self.line_dy.is_finite() {
            self.line_dy.clamp(-9999.0, 9999.0)
        } else {
            self.height_px.clamp(0.0, 9999.0)
        };
        if dx.hypot(dy) < 1.0 {
            (self.width_px.max(1.0), 0.0)
        } else {
            (dx, dy)
        }
    }

    /// Updates `width_px` / `height_px` and preserves endpoint orientation sign on `Line` / `Arrow`.
    pub fn sync_line_vector_from_size(&mut self) {
        if self.is_line_shape() {
            let sx = if self.line_dx < 0.0 { -1.0 } else { 1.0 };
            let sy = if self.line_dy < 0.0 { -1.0 } else { 1.0 };
            self.line_dx = sx * self.width_px.clamp(0.0, 9999.0);
            self.line_dy = sy * self.height_px.clamp(0.0, 9999.0);
        }
    }

    /// Effective `(width, height)` in project canvas pixels.
    #[must_use]
    pub fn effective_dimensions(&self) -> (f32, f32) {
        if self.is_line_shape() {
            let (dx, dy) = self.line_vector_px();
            (dx.abs().clamp(0.0, 9999.0), dy.abs().clamp(0.0, 9999.0))
        } else if self.is_custom_open_path() || self.is_awaiting_custom_draw() {
            (
                self.width_px.clamp(0.0, 9999.0),
                self.height_px.clamp(0.0, 9999.0),
            )
        } else {
            (
                self.width_px.clamp(1.0, 9999.0),
                self.height_px.clamp(1.0, 9999.0),
            )
        }
    }

    /// Evaluates a smooth cubic Bezier polyline across `nodes` (`closed` adds closing segment
    /// `last -> first`). Returns sampled `[x, y]` points in the exact coordinate space of `nodes`.
    #[must_use]
    pub fn sample_bezier_nodes(
        nodes: &[CustomBezierNode],
        closed: bool,
        steps_per_seg: usize,
    ) -> Vec<[f32; 2]> {
        let n = nodes.len();
        if n == 0 {
            return Vec::new();
        }
        if n == 1 {
            return vec![nodes[0].anchor];
        }
        let seg_count = if closed && n >= 3 { n } else { n - 1 };
        let steps = steps_per_seg.clamp(4, 64);
        let mut out = Vec::with_capacity(seg_count * steps + 1);
        out.push(nodes[0].anchor);
        for i in 0..seg_count {
            let a = &nodes[i];
            let b = &nodes[(i + 1) % n];
            let p0 = a.anchor;
            let p1 = [a.anchor[0] + a.handle_out[0], a.anchor[1] + a.handle_out[1]];
            let p2 = [b.anchor[0] + b.handle_in[0], b.anchor[1] + b.handle_in[1]];
            let p3 = b.anchor;
            let is_straight = a.handle_out[0].hypot(a.handle_out[1]) <= 1e-5
                && b.handle_in[0].hypot(b.handle_in[1]) <= 1e-5;
            if is_straight {
                out.push(p3);
            } else {
                for s in 1..=steps {
                    let t = (s as f32) / (steps as f32);
                    let u = 1.0 - t;
                    let u2 = u * u;
                    let t2 = t * t;
                    let c0 = u2 * u;
                    let c1 = 3.0 * u2 * t;
                    let c2 = 3.0 * u * t2;
                    let c3 = t2 * t;
                    let x = c0 * p0[0] + c1 * p1[0] + c2 * p2[0] + c3 * p3[0];
                    let y = c0 * p0[1] + c1 * p1[1] + c2 * p2[1] + c3 * p3[1];
                    out.push([x, y]);
                }
            }
        }
        out
    }

    /// Samples this shape's `custom_nodes` in centered local coordinates `[-half_w..=half_w, -half_h..=half_h]`.
    #[must_use]
    pub fn sample_custom_bezier_local(
        &self,
        half_w: f32,
        half_h: f32,
        steps_per_seg: usize,
    ) -> Vec<[f32; 2]> {
        if self.custom_nodes.len() < 2 {
            return Vec::new();
        }
        let local_nodes: Vec<CustomBezierNode> = self
            .custom_nodes
            .iter()
            .map(|n| CustomBezierNode {
                anchor: [
                    (n.anchor[0] * 2.0 - 1.0) * half_w,
                    (n.anchor[1] * 2.0 - 1.0) * half_h,
                ],
                handle_in: [n.handle_in[0] * half_w * 2.0, n.handle_in[1] * half_h * 2.0],
                handle_out: [n.handle_out[0] * half_w * 2.0, n.handle_out[1] * half_h * 2.0],
            })
            .collect();
        Self::sample_bezier_nodes(&local_nodes, self.custom_closed, steps_per_seg)
    }

    /// Updates `width_px`, `height_px`, and normalized `custom_nodes` from raw project-canvas
    /// Bezier nodes (`canvas_w × canvas_h`), returning the exact CapCut sticker `(pos_x, pos_y)`
    /// center so the Inspector `Size W / H` & `Position X / Y` stay locked 1:1 with drawn pixels.
    pub fn set_custom_nodes_from_canvas(
        &mut self,
        canvas_nodes: &[CustomBezierNode],
        canvas_w: f32,
        canvas_h: f32,
    ) -> Option<(f32, f32)> {
        if canvas_nodes.len() < 2 {
            self.custom_nodes.clear();
            self.width_px = 0.0;
            self.height_px = 0.0;
            return None;
        }
        let sampled = Self::sample_bezier_nodes(canvas_nodes, self.custom_closed, 24);
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for pt in sampled.iter().chain(canvas_nodes.iter().map(|n| &n.anchor)) {
            if pt[0].is_finite() && pt[1].is_finite() {
                min_x = min_x.min(pt[0]);
                min_y = min_y.min(pt[1]);
                max_x = max_x.max(pt[0]);
                max_y = max_y.max(pt[1]);
            }
        }
        if !min_x.is_finite() || !min_y.is_finite() {
            return None;
        }
        let span_x = (max_x - min_x).max(0.0);
        let span_y = (max_y - min_y).max(0.0);
        let cx = (min_x + max_x) * 0.5;
        let cy = (min_y + max_y) * 0.5;

        self.width_px = span_x.round().clamp(0.0, 9999.0);
        self.height_px = span_y.round().clamp(0.0, 9999.0);
        let inv_x = if span_x > 1e-3 { 1.0 / span_x } else { 0.0 };
        let inv_y = if span_y > 1e-3 { 1.0 / span_y } else { 0.0 };

        self.custom_nodes = canvas_nodes
            .iter()
            .map(|n| CustomBezierNode {
                anchor: [
                    if span_x > 1e-3 { (n.anchor[0] - min_x) * inv_x } else { 0.5 },
                    if span_y > 1e-3 { (n.anchor[1] - min_y) * inv_y } else { 0.5 },
                ],
                handle_in: [n.handle_in[0] * inv_x, n.handle_in[1] * inv_y],
                handle_out: [n.handle_out[0] * inv_x, n.handle_out[1] * inv_y],
            })
            .collect();
        self.custom_points.clear();

        let pos_x = ((cx - canvas_w * 0.5) * 2.0).round();
        let pos_y = ((canvas_h * 0.5 - cy) * 2.0).round();
        Some((pos_x, pos_y))
    }

    /// Reconstructs raw project-canvas Bezier nodes from normalized `custom_nodes` + clip transform.
    #[must_use]
    pub fn custom_nodes_in_canvas(
        &self,
        tf: &VideoTransform,
        canvas_w: f32,
        canvas_h: f32,
    ) -> Vec<CustomBezierNode> {
        if self.custom_nodes.is_empty() {
            return Vec::new();
        }
        let cx = canvas_w * 0.5 + tf.pos_x * 0.5;
        let cy = canvas_h * 0.5 - tf.pos_y * 0.5;
        let (sx, sy) = tf.effective_scales();
        let w = self.width_px.max(0.0) * (sx / 100.0);
        let h = self.height_px.max(0.0) * (sy / 100.0);
        let rot = tf.rotate_deg.to_radians();
        let cos = rot.cos();
        let sin = rot.sin();
        let rot_vec = |vx: f32, vy: f32| -> [f32; 2] { [vx * cos - vy * sin, vx * sin + vy * cos] };

        self.custom_nodes
            .iter()
            .map(|n| {
                let lx = (n.anchor[0] - 0.5) * w;
                let ly = (n.anchor[1] - 0.5) * h;
                let ra = rot_vec(lx, ly);
                let ri = rot_vec(n.handle_in[0] * w, n.handle_in[1] * h);
                let ro = rot_vec(n.handle_out[0] * w, n.handle_out[1] * h);
                CustomBezierNode {
                    anchor: [cx + ra[0], cy + ra[1]],
                    handle_in: ri,
                    handle_out: ro,
                }
            })
            .collect()
    }

    /// Returns clockwise vertices of a polygonal shape in centered local coordinates
    /// `[-half_w..=half_w, -half_h..=half_h]` (`Square`, `Triangle`, `Parallelogram`, `Trapezoid`,
    /// `AnchorBox`), or an empty vec for non-polygonal shapes (`Circle`, `Line`, `Arrow`).
    #[must_use]
    pub fn polygon_vertices_local(&self, half_w: f32, half_h: f32) -> Vec<[f32; 2]> {
        use crate::sticker_library::StickerShapeKind;
        let bx = half_w.max(1.0);
        let by = half_h.max(1.0);
        match self.kind {
            StickerShapeKind::Square => {
                vec![[-bx, -by], [bx, -by], [bx, by], [-bx, by]]
            }
            StickerShapeKind::Triangle => {
                // Exact CapCut `10.2.0.4372` `polycon_item`: top apex + bottom-right + bottom-left.
                vec![[0.0, -by], [bx, by], [-bx, by]]
            }
            StickerShapeKind::Parallelogram => {
                // Exact CapCut `diamond_fundamental_shape.svg` proportions.
                let skew = bx * 0.36;
                vec![[-bx + skew, -by], [bx, -by], [bx - skew, by], [-bx, by]]
            }
            StickerShapeKind::Trapezoid => {
                // Exact CapCut `trapezoid_fundamental_shape.svg` proportions.
                let inset = bx * 0.26;
                vec![[-bx + inset, -by], [bx - inset, -by], [bx, by], [-bx, by]]
            }
            StickerShapeKind::AnchorBox => {
                let pts = if self.custom_points.len() >= 3 {
                    self.custom_points.as_slice()
                } else {
                    &[[0.06, 0.06], [0.94, 0.06], [0.94, 0.44], [0.06, 0.94]]
                };
                pts.iter()
                    .map(|p| [(p[0] * 2.0 - 1.0) * bx, (p[1] * 2.0 - 1.0) * by])
                    .collect()
            }
            StickerShapeKind::Circle | StickerShapeKind::Line | StickerShapeKind::Arrow => {
                Vec::new()
            }
        }
    }

    /// Computes exact tangent-arc circular fillet geometry for every vertex of a convex polygon:
    /// returns `(r_max, per_vertex)` where `r_max` is the maximum non-overlapping circular fillet
    /// radius across all edges and each entry is `(vertex, unit_inward_bisector, sin_half_angle)`.
    /// Shared 1:1 by the SDF renderer and Player `ContourVectorView` interior corner-radius dots.
    #[must_use]
    pub fn polygon_fillet_geometry(
        &self,
        half_w: f32,
        half_h: f32,
    ) -> (f32, Vec<([f32; 2], [f32; 2], f32)>) {
        let verts = self.polygon_vertices_local(half_w, half_h);
        let n = verts.len();
        if n < 3 {
            return (0.0, Vec::new());
        }
        // Compute signed area (screen coords: +Y down, so CW has positive shoelace sum `(x2-x1)*(y2+y1)`?
        // Using standard 2D cross `e1 x e2`: for CW in Y-down screen space, centroid is on the interior side).
        let mut cx = 0.0_f32;
        let mut cy = 0.0_f32;
        for v in &verts {
            cx += v[0];
            cy += v[1];
        }
        cx /= n as f32;
        cy /= n as f32;

        let mut per_v = Vec::with_capacity(n);
        let mut cot_half = Vec::with_capacity(n);
        for i in 0..n {
            let vp = verts[(i + n - 1) % n];
            let v = verts[i];
            let vn = verts[(i + 1) % n];
            let d1x = vp[0] - v[0];
            let d1y = vp[1] - v[1];
            let l1 = d1x.hypot(d1y).max(1e-5);
            let e1 = [d1x / l1, d1y / l1];

            let d2x = vn[0] - v[0];
            let d2y = vn[1] - v[1];
            let l2 = d2x.hypot(d2y).max(1e-5);
            let e2 = [d2x / l2, d2y / l2];

            let dot = (e1[0] * e2[0] + e1[1] * e2[1]).clamp(-0.9999, 0.9999);
            let half_theta = dot.acos() * 0.5;
            let sin_ht = half_theta.sin().max(0.05);
            let cos_ht = half_theta.cos().max(0.0);
            cot_half.push(cos_ht / sin_ht);

            let mut bx = e1[0] + e2[0];
            let mut by = e1[1] + e2[1];
            let bl = bx.hypot(by);
            if bl > 1e-5 {
                bx /= bl;
                by /= bl;
            } else {
                // Degenerate 180° vertex fallback: point toward polygon centroid.
                let to_cx = cx - v[0];
                let to_cy = cy - v[1];
                let cl = to_cx.hypot(to_cy).max(1e-5);
                bx = to_cx / cl;
                by = to_cy / cl;
            }
            // Ensure bisector points inward toward centroid for convex/star shapes.
            if bx * (cx - v[0]) + by * (cy - v[1]) < 0.0 {
                bx = -bx;
                by = -by;
            }
            per_v.push((v, [bx, by], sin_ht));
        }

        let mut r_max = f32::INFINITY;
        for i in 0..n {
            let v0 = verts[i];
            let v1 = verts[(i + 1) % n];
            let edge_len = (v1[0] - v0[0]).hypot(v1[1] - v0[1]);
            let denom = (cot_half[i] + cot_half[(i + 1) % n]).max(1e-4);
            r_max = r_max.min(edge_len / denom);
        }
        if !r_max.is_finite() {
            r_max = 0.0;
        }
        (r_max.max(0.0), per_v)
    }

    /// Deterministic FNV-1a content fingerprint used by Player GPU texture cache & Export PNG cache.
    #[must_use]
    pub fn content_hash(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        let mix = |h: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        mix(&mut h, &[Self::shape_kind_code(self.kind)]);
        mix(&mut h, &self.width_px.to_bits().to_le_bytes());
        mix(&mut h, &self.height_px.to_bits().to_le_bytes());
        if self.is_line_shape() {
            mix(&mut h, &self.line_dx.to_bits().to_le_bytes());
            mix(&mut h, &self.line_dy.to_bits().to_le_bytes());
        }
        mix(&mut h, &self.opacity_pct.to_bits().to_le_bytes());
        mix(&mut h, &[u8::from(self.fill_enabled), self.fill_mode.code()]);
        mix(&mut h, &self.fill_color_rgb);
        mix(&mut h, &self.fill_gradient_end_rgb);
        mix(&mut h, &self.fill_gradient_angle_deg.to_bits().to_le_bytes());
        mix(&mut h, &self.fill_opacity_pct.to_bits().to_le_bytes());
        mix(
            &mut h,
            &[
                u8::from(self.stroke_enabled),
                self.stroke_style.code(),
                self.stroke_start_cap.code(),
                self.stroke_end_cap.code(),
            ],
        );
        mix(&mut h, &self.stroke_color_rgb);
        mix(&mut h, &self.stroke_weight.to_bits().to_le_bytes());
        mix(&mut h, &self.stroke_opacity_pct.to_bits().to_le_bytes());
        mix(&mut h, &[u8::from(self.radius_enabled), u8::from(self.per_corner_enabled)]);
        mix(&mut h, &self.corner_radius.to_bits().to_le_bytes());
        for r in self.corner_radii {
            mix(&mut h, &r.to_bits().to_le_bytes());
        }
        mix(&mut h, &[u8::from(self.shadow_enabled)]);
        mix(&mut h, &self.shadow_color_rgb);
        mix(&mut h, &self.shadow_distance.to_bits().to_le_bytes());
        mix(&mut h, &self.shadow_angle_deg.to_bits().to_le_bytes());
        mix(&mut h, &self.shadow_opacity_pct.to_bits().to_le_bytes());
        mix(&mut h, &(self.custom_points.len() as u32).to_le_bytes());
        for pt in &self.custom_points {
            mix(&mut h, &pt[0].to_bits().to_le_bytes());
            mix(&mut h, &pt[1].to_bits().to_le_bytes());
        }
        mix(
            &mut h,
            &[
                u8::from(self.custom_closed),
                u8::from(self.custom_drawing_active),
            ],
        );
        mix(&mut h, &(self.custom_nodes.len() as u32).to_le_bytes());
        for n in &self.custom_nodes {
            for v in [
                n.anchor[0],
                n.anchor[1],
                n.handle_in[0],
                n.handle_in[1],
                n.handle_out[0],
                n.handle_out[1],
            ] {
                mix(&mut h, &v.to_bits().to_le_bytes());
            }
        }
        h
    }
}

/// Active CapCut `10.2.0.4372` Sticker metadata attached to a sticker overlay clip.
#[derive(Debug, Clone, PartialEq)]
pub struct ClipStickerSpec {
    pub effect_id: String,
    pub title: String,
    /// Optional path to a multi-frame animated WebP (`.awebp`) or GIF source in CapCut's local cache.
    pub anim_source_path: Option<String>,
    /// Optional path to a crisp static thumbnail image (used for the `14×14` Timeline bar icon).
    pub thumb_source_path: Option<String>,
    /// CapCut `10.2.0.4372` `StickerAnimationSettingSubView.qml`: `In` (`ruchang`) animation ID + duration.
    pub in_anim_id: Option<String>,
    pub in_anim_duration_secs: f32,
    /// CapCut `10.2.0.4372` `StickerAnimationSettingSubView.qml`: `Out` (`chuchang`) animation ID + duration.
    pub out_anim_id: Option<String>,
    pub out_anim_duration_secs: f32,
    /// CapCut `10.2.0.4372` `StickerAnimationSettingSubView.qml`: `Loop` (`xunhuan`) animation ID + speed period.
    pub loop_anim_id: Option<String>,
    pub loop_anim_speed_secs: f32,
    /// CapCut `10.2.0.4372` `TrackerSettingsBaseView.qml`: `Scale` (`zoom_follow_selected_object_zoom`).
    pub tracking_scale: bool,
    /// CapCut `10.2.0.4372` `TrackerSettingsBaseView.qml`: `Distance` (`distance_follow_selected_object_adjust_distance`).
    pub tracking_distance: bool,
    /// Parametric CapCut `10.2.0.4372` Fundamental Shape properties (`Some` for Shapes, `None` for image/animated stickers).
    pub shape: Option<ClipShapeSpec>,
}

impl ClipStickerSpec {
    /// Creates a sticker descriptor with CapCut `10.2.0.4372` defaults (`0.5s` In/Out, `1.0s` Loop).
    #[must_use]
    pub fn new(
        effect_id: String,
        title: String,
        anim_source_path: Option<String>,
        thumb_source_path: Option<String>,
    ) -> Self {
        Self {
            effect_id,
            title,
            anim_source_path,
            thumb_source_path,
            in_anim_id: None,
            in_anim_duration_secs: 0.5,
            out_anim_id: None,
            out_anim_duration_secs: 0.5,
            loop_anim_id: None,
            loop_anim_speed_secs: 1.0,
            tracking_scale: true,
            tracking_distance: true,
            shape: None,
        }
    }

    /// Sets or clears the active sticker `In` / `Out` / `Loop` animation.
    pub fn apply_animation(&mut self, kind: TextAnimationKind, anim_id: Option<&str>) {
        let next = anim_id.map(str::to_owned);
        match kind {
            TextAnimationKind::In => {
                self.in_anim_id = next;
                if self.in_anim_id.is_some()
                    && (!self.in_anim_duration_secs.is_finite() || self.in_anim_duration_secs < 0.1)
                {
                    self.in_anim_duration_secs = 0.5;
                }
            }
            TextAnimationKind::Out => {
                self.out_anim_id = next;
                if self.out_anim_id.is_some()
                    && (!self.out_anim_duration_secs.is_finite()
                        || self.out_anim_duration_secs < 0.1)
                {
                    self.out_anim_duration_secs = 0.5;
                }
            }
            TextAnimationKind::Loop => {
                self.loop_anim_id = next;
                if self.loop_anim_id.is_some()
                    && (!self.loop_anim_speed_secs.is_finite() || self.loop_anim_speed_secs < 0.1)
                {
                    self.loop_anim_speed_secs = 1.0;
                }
            }
        }
    }

    /// Sets the duration (`In`/`Out`) or speed period (`Loop`) in seconds, clamped to `0.1..=5.0`.
    pub fn set_animation_duration(&mut self, kind: TextAnimationKind, secs: f32) {
        let clamped = if secs.is_finite() {
            secs.clamp(0.1, 5.0)
        } else {
            0.5
        };
        match kind {
            TextAnimationKind::In => self.in_anim_duration_secs = clamped,
            TextAnimationKind::Out => self.out_anim_duration_secs = clamped,
            TextAnimationKind::Loop => self.loop_anim_speed_secs = clamped,
        }
    }

    #[must_use]
    pub fn active_animation_id(&self, kind: TextAnimationKind) -> Option<&str> {
        match kind {
            TextAnimationKind::In => self.in_anim_id.as_deref(),
            TextAnimationKind::Out => self.out_anim_id.as_deref(),
            TextAnimationKind::Loop => self.loop_anim_id.as_deref(),
        }
    }

    #[must_use]
    pub fn animation_duration(&self, kind: TextAnimationKind) -> f32 {
        let raw = match kind {
            TextAnimationKind::In => self.in_anim_duration_secs,
            TextAnimationKind::Out => self.out_anim_duration_secs,
            TextAnimationKind::Loop => self.loop_anim_speed_secs,
        };
        if raw.is_finite() {
            raw.clamp(0.1, 5.0)
        } else {
            0.5
        }
    }

    #[must_use]
    pub fn has_animation(&self) -> bool {
        self.in_anim_id.is_some() || self.out_anim_id.is_some() || self.loop_anim_id.is_some()
    }
}

/// Extended CapCut 10.0 per-clip metadata powering Timeline clip context menu operations &
/// `Video > Basic` per-clip inspector effects.
#[derive(Debug, Clone, PartialEq)]
pub struct ClipExtendedMeta {
    /// Shared group ID assigned by `Group` (`Ctrl+G`).
    pub group_id: Option<u64>,
    /// Nested child clips when this clip is a Compound Clip (`Alt+G`), with `start_secs`
    /// stored relative to the compound clip's `start_secs`.
    pub compound_children: Vec<TimelineClip>,
    /// Optional label override shown on the Timeline clip header (e.g. `"Compound clip 1"`).
    pub custom_label: Option<String>,
    /// Multi-camera angle clips when created via `Create multi-camera clip`.
    pub multicam_angles: Vec<TimelineClip>,
    /// Active camera angle index into `multicam_angles`.
    pub active_multicam_idx: usize,
    /// Non-destructive crop rectangle (`Edit > Crop`).
    pub crop: ClipCropRect,
    /// Whether variable/curve speed is enabled on this clip (`Shift+B` / `Speed > Curve`).
    pub speed_curve_enabled: bool,
    /// Control points for variable speed animation (`t in 0..=1`, `speed in 0.1..=10.0`).
    pub speed_curve_points: Vec<SpeedCurvePoint>,
    /// Uniform speed rate multiplier (`0.1..=100.0`, default `1.0`).
    pub speed_rate: f32,
    /// Per-clip `Restore LUT` display name (`None` = unapplied).
    pub restore_lut: Option<String>,
    /// Active applied effect/filter labels (e.g. `"AI edit: Cinematic"`, `"Relight"`).
    pub active_effects: Vec<String>,
    /// Incoming cut transition attached to the head (`start_secs`) of this clip.
    pub in_transition: Option<ClipTransitionSpec>,
    /// Active CapCut 10.0 `Filters` preset (`preset_id`, display title, `0..=100` intensity).
    pub active_filter: Option<ClipFilterSpec>,
    /// Active CapCut 10.0 `Templates` slot binding (`template_id`, title, slot/total).
    pub active_template: Option<ClipTemplateSpec>,
    /// Active CapCut `10.2.0.4372` `Stickers` overlay clip descriptor (`MainTimeLineSegmentSticker.qml`).
    pub sticker_meta: Option<ClipStickerSpec>,
    /// Per-clip CapCut 10.0 `Video > Basic` inspector effects (`Relight`, `Remove flickers`,
    /// `Motion blur`, `Canvas`, `AI movement`, `Camera tracking`, `Auto reframe`, `Eye contact`, etc.).
    pub basic_fx: VideoBasicEffects,
    /// Per-clip CapCut 10.0 `Audio > Basic` settings (`Basic` toggle, `Fade in`, `Fade out`, `Volume` keyframes).
    pub audio_basic: AudioBasicSettings,
}

impl Default for ClipExtendedMeta {
    fn default() -> Self {
        Self {
            group_id: None,
            compound_children: Vec::new(),
            custom_label: None,
            multicam_angles: Vec::new(),
            active_multicam_idx: 0,
            crop: ClipCropRect::default(),
            speed_curve_enabled: false,
            speed_curve_points: Vec::new(),
            speed_rate: 1.0,
            restore_lut: None,
            active_effects: Vec::new(),
            in_transition: None,
            active_filter: None,
            active_template: None,
            sticker_meta: None,
            basic_fx: VideoBasicEffects::default(),
            audio_basic: AudioBasicSettings::default(),
        }
    }
}

impl ClipExtendedMeta {
    /// Clones inheritable visual/speed/effect metadata for the right half of a split clip
    /// (without duplicating nested compound children ownership).
    #[must_use]
    pub fn clone_for_split(&self) -> Self {
        Self {
            group_id: self.group_id,
            compound_children: Vec::new(),
            custom_label: self.custom_label.clone(),
            multicam_angles: self.multicam_angles.clone(),
            active_multicam_idx: self.active_multicam_idx,
            crop: self.crop,
            speed_curve_enabled: self.speed_curve_enabled,
            speed_curve_points: self.speed_curve_points.clone(),
            speed_rate: self.speed_rate,
            restore_lut: self.restore_lut.clone(),
            active_effects: self.active_effects.clone(),
            in_transition: None,
            active_filter: self.active_filter.clone(),
            active_template: self.active_template.clone(),
            sticker_meta: self.sticker_meta.clone(),
            basic_fx: self.basic_fx.clone(),
            audio_basic: AudioBasicSettings {
                basic_enabled: self.audio_basic.basic_enabled,
                fade_in_secs: 0.0,
                fade_out_secs: self.audio_basic.fade_out_secs,
                volume_keyframes: Vec::new(),
                target_loudness_lufs: self.audio_basic.target_loudness_lufs,
                measured_loudness_lufs: None,
                normalize_gain_db: self.audio_basic.normalize_gain_db,
                enhance_voice_intensity: self.audio_basic.enhance_voice_intensity,
                audio_translator_enabled: self.audio_basic.audio_translator_enabled,
                audio_translator_source_idx: self.audio_basic.audio_translator_source_idx,
                audio_translator_target_idx: self.audio_basic.audio_translator_target_idx,
                audio_translator_lip_sync: self.audio_basic.audio_translator_lip_sync,
                audio_translator_applied_source_idx: None,
                audio_translator_applied_target_idx: None,
                fill_channel_enabled: self.audio_basic.fill_channel_enabled,
                fill_channel_mode: self.audio_basic.fill_channel_mode,
                change_audio_pitch: self.audio_basic.change_audio_pitch,
                voice_filter_id: self.audio_basic.voice_filter_id.clone(),
                voice_filter_param0: self.audio_basic.voice_filter_param0,
                voice_filter_param1: self.audio_basic.voice_filter_param1,
                voice_character_id: self.audio_basic.voice_character_id.clone(),
                voice_character_param0: self.audio_basic.voice_character_param0,
                voice_character_param1: self.audio_basic.voice_character_param1,
                speech_to_song_id: self.audio_basic.speech_to_song_id.clone(),
            },
        }
    }
}

/// A placed clip segment on the Timeline (`0` = main video track, `1..` = overlay video tracks
/// stacked upward above the main track matching `MainTimeLineVideoTrack.qml`).
#[derive(Debug, Clone, PartialEq)]
pub struct TimelineClip {
    pub id: u64,
    pub media_id: u64,
    /// Video track index (`0` = main track at bottom, `1, 2, ...` = overlay tracks stacked upward).
    pub track_index: usize,
    pub start_secs: f64,
    pub trim_in_secs: f64,
    pub trim_out_secs: f64,
    pub transform: VideoTransform,
    /// Per-clip Transform & Blend keyframes (`Scale X/Y`, `Position X/Y`, `Rotate`, `Opacity`).
    pub transform_keyframes: TransformKeyframes,
    /// CapCut 10.0 `Video > Basic > Blend` settings (`enabled`, `mode`, `opacity`).
    pub blend: VideoBlendSettings,
    /// Audio clip volume gain in dB (`-60.0` = `-∞dB` mute .. `+20.0dB`, default `0.0dB`).
    pub volume_db: f32,
    /// When `true`, the clip is deactivated (`V`: `Activate/Deactivate clip`) — dimmed on the
    /// Timeline and excluded from Player video & audio output without deleting it.
    pub disabled: bool,
    /// Per-clip CapCut 10.0 quick-toolbar flags & parameters.
    pub quick_tools: ClipQuickTools,
    /// Extended CapCut 10.0 clip metadata (group, compound, multicam, crop, speed curve, LUT, effects).
    pub meta: ClipExtendedMeta,
}

impl TimelineClip {
    /// Returns `true` when this clip is an overlay Sticker/Shape/GIPHY clip (`MainTimeLineSegmentSticker.qml`).
    #[must_use]
    pub fn is_sticker_clip(&self) -> bool {
        self.meta.sticker_meta.is_some()
            || self
                .meta
                .active_effects
                .iter()
                .any(|e| e.starts_with("Sticker:"))
    }

    /// Returns `true` when this clip is a CapCut `10.2.0.4372` parametric Fundamental Shape clip
    /// (`MainTimeLineSegmentShape.qml` / `FundamentalShapeEditSubView.qml`).
    #[must_use]
    pub fn is_shape_clip(&self) -> bool {
        self.meta
            .sticker_meta
            .as_ref()
            .is_some_and(|sm| sm.shape.is_some())
    }

    /// Returns the parametric [`ClipShapeSpec`] when this clip is a Fundamental Shape.
    #[must_use]
    pub fn shape_spec(&self) -> Option<&ClipShapeSpec> {
        self.meta.sticker_meta.as_ref()?.shape.as_ref()
    }

    /// Returns mutable access to the parametric [`ClipShapeSpec`] when this clip is a Fundamental Shape.
    pub fn shape_spec_mut(&mut self) -> Option<&mut ClipShapeSpec> {
        self.meta.sticker_meta.as_mut()?.shape.as_mut()
    }

    /// Returns `true` when this clip wraps nested child clips (`Create compound clip (subproject)`).
    #[must_use]
    pub fn is_compound(&self) -> bool {
        !self.meta.compound_children.is_empty()
    }

    /// Returns `true` when this clip is a multi-camera clip (`>= 2` angles).
    #[must_use]
    pub fn is_multicam(&self) -> bool {
        self.meta.multicam_angles.len() >= 2
    }

    /// Returns `true` when the clip has any active visual/video effects or adjustments (`Edit effects`).
    #[must_use]
    pub fn has_active_effects(&self) -> bool {
        self.quick_tools.auto_adjust
            || self.quick_tools.auto_removal
            || self.quick_tools.stabilize
            || self.quick_tools.enhance_quality
            || self.quick_tools.reduce_image_noise
            || self.quick_tools.optical_flow
            || self.meta.restore_lut.is_some()
            || self
                .meta
                .active_effects
                .iter()
                .any(|e| !e.starts_with("Sticker:"))
            || self.meta.in_transition.is_some()
            || self.meta.active_filter.is_some()
            || self.meta.active_template.is_some()
            || !self.meta.crop.is_full()
            || self.meta.basic_fx.has_any_active()
    }

    /// Returns `(spec, normalized_t)` in `0.0..=1.0` when `playhead_secs` falls within this clip's
    /// active incoming transition window (`[start_secs, start_secs + effective_duration)`).
    #[must_use]
    pub fn transition_progress_at(&self, playhead_secs: f64) -> Option<(&ClipTransitionSpec, f32)> {
        let tr = self.meta.in_transition.as_ref()?;
        let dur = tr.duration_secs.max(0.05).min(self.duration_secs().max(0.05));
        let rel = playhead_secs - self.start_secs;
        if rel >= 0.0 && rel <= dur {
            Some((tr, (rel / dur).clamp(0.0, 1.0) as f32))
        } else {
            None
        }
    }

    /// Returns CapCut 10.0 `MainTimeLineSegmentVideo.qml` header effect pill labels active on
    /// this clip (e.g. `"Enhance quality"`, `"Stabilize"`, `"Reduce image noise"`, `"Optical flow"`).
    /// Active per-clip quick-tool, `Video > Basic`, and `Effects` tab preset badge labels
    /// rendered on the Timeline segment header (`MainTimeLineSegmentVideo.qml:835-880`).
    #[must_use]
    pub fn active_effect_badges(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        let fx = &self.meta.basic_fx;
        if self.quick_tools.reduce_image_noise {
            out.push("Reduce image noise");
        }
        if fx.eye_contact_enabled {
            out.push("Eye contact");
        }
        if fx.remove_flickers_enabled {
            out.push("Remove flickers");
        }
        if self.quick_tools.enhance_quality {
            out.push("Enhance quality");
        }
        if self.quick_tools.optical_flow {
            out.push("Optical flow");
        }
        if fx.motion_blur_enabled {
            out.push("Motion blur");
        }
        if self.quick_tools.stabilize {
            out.push("Stabilize");
        }
        if fx.camera_tracking_enabled && fx.camera_tracking_applied {
            out.push("Camera tracking");
        }
        if fx.auto_reframe_enabled && fx.auto_reframe_applied {
            out.push("Auto reframe");
        }
        if fx.ai_movement_enabled && fx.ai_movement_preset_idx > 0 {
            out.push("AI movement");
        }
        if fx.relight_enabled && fx.relight_preset_idx > 0 {
            out.push("Relight");
        }
        if fx.ai_remove_enabled && fx.ai_remove_applied {
            out.push("AI remove");
        }
        if fx.ai_expand_enabled && fx.ai_expand_applied {
            out.push("AI expand");
        }
        if fx.ai_remix_enabled && fx.ai_remix_local_style.is_some() {
            out.push("AI remix");
        }
        for label in &self.meta.active_effects {
            if !out.contains(&label.as_str()) {
                out.push(label.as_str());
            }
        }
        if let Some(flt) = &self.meta.active_filter {
            if !out.contains(&flt.title.as_str()) {
                out.push(flt.title.as_str());
            }
        }
        if let Some(tpl) = &self.meta.active_template {
            if !out.contains(&tpl.title.as_str()) {
                out.push(tpl.title.as_str());
            }
        }
        out
    }

    /// Level-independent FNV-1a signature for `Video > Basic > Stabilize` motion analysis
    /// (`vidstabdetect` `.trf` trajectory), keyed strictly by `(source_path, trim_in, trim_out)`
    /// so switching `Level` (`Recommended` / `Minimum cut` / `Most stable`) reuses the cached
    /// camera trajectory instantaneously without re-analyzing frames.
    #[must_use]
    pub fn stabilize_motion_signature(&self, source_path: &str) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mix_bytes = |h: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(0x0100_0000_01b3);
            }
        };
        mix_bytes(&mut h, b"stabilize_trf_v1:");
        mix_bytes(&mut h, source_path.as_bytes());
        mix_bytes(&mut h, &self.trim_in_secs.to_bits().to_le_bytes());
        mix_bytes(&mut h, &self.trim_out_secs.to_bits().to_le_bytes());
        h
    }

    /// Computes a deterministic per-level FNV-1a cache key for `Video > Basic > Enhance quality`
    /// (`source_path`, `trim_in`, `trim_out`, `enhance_quality_level`), so switching `UHD` -> `HD`
    /// -> back to `UHD` reuses the already-enhanced segment file instantaneously.
    #[must_use]
    pub fn enhance_quality_signature(&self, source_path: &str) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mix_bytes = |h: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(0x0100_0000_01b3);
            }
        };
        mix_bytes(&mut h, b"enhance_quality_v2:");
        mix_bytes(&mut h, source_path.as_bytes());
        mix_bytes(&mut h, &self.trim_in_secs.to_bits().to_le_bytes());
        mix_bytes(&mut h, &self.trim_out_secs.to_bits().to_le_bytes());
        mix_bytes(&mut h, &[self.quick_tools.enhance_quality_level as u8]);
        h
    }

    /// Computes a deterministic content-addressed FNV-1a cache key for
    /// `Video > Remove BG > Auto removal` (`source_path`, `trim_in`, `trim_out`, `feather`,
    /// `expand`, and optional active `Stroke` contour style), so unchecking and re-checking
    /// `Auto removal` reuses the cached background-removed clip instantaneously.
    #[must_use]
    pub fn auto_removal_signature(
        &self,
        source_path: &str,
        stroke: crate::auto_removal::AutoRemovalStrokeStyle,
    ) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mix_bytes = |h: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(0x0100_0000_01b3);
            }
        };
        mix_bytes(&mut h, b"auto_removal_rvm_v2:");
        mix_bytes(&mut h, source_path.as_bytes());
        mix_bytes(&mut h, &self.trim_in_secs.to_bits().to_le_bytes());
        mix_bytes(&mut h, &self.trim_out_secs.to_bits().to_le_bytes());
        mix_bytes(
            &mut h,
            &[
                self.quick_tools.auto_removal_feather,
                self.quick_tools.auto_removal_expand as u8,
            ],
        );
        if stroke.is_active() {
            mix_bytes(&mut h, &[1u8, stroke.preset_idx as u8]);
            mix_bytes(&mut h, &(stroke.size.round() as u16).to_le_bytes());
            mix_bytes(&mut h, &(stroke.spacing.round() as u16).to_le_bytes());
            mix_bytes(&mut h, &(stroke.texture.round() as u16).to_le_bytes());
        } else {
            mix_bytes(&mut h, &[0u8]);
        }
        h
    }

    /// Computes the source-only FNV-1a signature for the reusable neural alpha mask cache
    /// (`rmask_<base_sig>.gray`), independent of `Feather`, `Expand`, `Stroke`, and clip trim so
    /// parameter tweaks re-composite instantaneously without re-running neural inference.
    #[must_use]
    pub fn auto_removal_base_signature(source_path: &str) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for &b in b"auto_removal_mask_v2:" {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        for &b in source_path.as_bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        h
    }

    /// Computes a deterministic content-addressed FNV-1a cache key for the clip's
    /// `Video > Remove BG > Custom removal` `.gray` alpha mask stream (`crmask_<sig>.gray`)
    /// or photo RGBA cutout (`crmbg_<sig>.png`). Keyed by `source_path`, quantized anchor time,
    /// and every painted stroke so re-applying or re-opening a project hits disk cache in `O(1)`.
    #[must_use]
    pub fn custom_removal_mask_signature(&self, source_path: &str) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mix_bytes = |h: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(0x0100_0000_01b3);
            }
        };
        let fx = &self.meta.basic_fx;
        mix_bytes(&mut h, b"custom_removal_mask_v1:");
        mix_bytes(&mut h, source_path.as_bytes());
        let anchor_ms = (fx.custom_removal_anchor_secs.max(0.0) * 100.0).round() as u64;
        mix_bytes(&mut h, &anchor_ms.to_le_bytes());
        mix_bytes(&mut h, &(fx.custom_removal_strokes.len() as u32).to_le_bytes());
        for st in &fx.custom_removal_strokes {
            mix_bytes(&mut h, &[st.tool]);
            let r_q = (st.radius_norm * 10000.0).round() as u32;
            mix_bytes(&mut h, &r_q.to_le_bytes());
            mix_bytes(&mut h, &(st.points.len() as u32).to_le_bytes());
            for pt in &st.points {
                let x_q = (pt[0].clamp(0.0, 1.0) * 4096.0).round() as u16;
                let y_q = (pt[1].clamp(0.0, 1.0) * 4096.0).round() as u16;
                mix_bytes(&mut h, &x_q.to_le_bytes());
                mix_bytes(&mut h, &y_q.to_le_bytes());
            }
        }
        h
    }

    /// Computes a deterministic content-addressed FNV-1a signature when this clip has one or more
    /// heavy FFmpeg pre-processing effects enabled (`Stabilize`, `Enhance quality`, `Reduce image noise`,
    /// `Optical flow`, `Remove flickers`, `Motion blur`, applied `AI remove` / `AI expand` / `AI remix`).
    /// Returns `None` when the raw source file can be decoded directly without pre-processing.
    #[must_use]
    pub fn video_fx_processing_signature(&self, source_path: &str) -> Option<u64> {
        let fx = &self.meta.basic_fx;
        let has_ai_remove = fx.ai_remove_enabled && fx.ai_remove_applied && !fx.ai_remove_strokes.is_empty();
        let has_ai_expand = fx.ai_expand_enabled && fx.ai_expand_applied && fx.ai_expand_aspect_idx > 0;
        let has_ai_remix = fx.ai_remix_enabled && fx.ai_remix_local_style.is_some();
        let active = self.quick_tools.stabilize
            || self.quick_tools.enhance_quality
            || self.quick_tools.reduce_image_noise
            || self.quick_tools.optical_flow
            || fx.remove_flickers_enabled
            || fx.motion_blur_enabled
            || has_ai_remove
            || has_ai_expand
            || has_ai_remix;
        if !active {
            return None;
        }
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mix_bytes = |h: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(0x0100_0000_01b3);
            }
        };
        mix_bytes(&mut h, source_path.as_bytes());
        mix_bytes(&mut h, &(self.trim_in_secs.to_bits().to_le_bytes()));
        mix_bytes(&mut h, &(self.trim_out_secs.to_bits().to_le_bytes()));
        mix_bytes(&mut h, &[u8::from(self.quick_tools.stabilize), self.quick_tools.stabilize_level as u8]);
        mix_bytes(&mut h, &[u8::from(self.quick_tools.enhance_quality), self.quick_tools.enhance_quality_level as u8]);
        mix_bytes(&mut h, &[u8::from(self.quick_tools.reduce_image_noise), self.quick_tools.reduce_image_noise_level as u8]);
        mix_bytes(&mut h, &[u8::from(self.quick_tools.optical_flow), self.quick_tools.optical_flow_fps as u8]);
        mix_bytes(&mut h, &[u8::from(fx.remove_flickers_enabled), fx.remove_flickers_mode_idx as u8, fx.remove_flickers_level_idx as u8]);
        mix_bytes(&mut h, &[u8::from(fx.motion_blur_enabled), fx.motion_blur_blur.round() as u8, fx.motion_blur_blend.round() as u8, fx.motion_blur_dir_idx as u8, fx.motion_blur_speed_idx as u8]);
        if has_ai_remove {
            mix_bytes(&mut h, &[1u8, fx.ai_remove_strokes.len().min(255) as u8]);
            for s in &fx.ai_remove_strokes {
                mix_bytes(&mut h, &((s.x_norm * 1000.0).round() as i32).to_le_bytes());
                mix_bytes(&mut h, &((s.y_norm * 1000.0).round() as i32).to_le_bytes());
                mix_bytes(&mut h, &((s.radius_norm * 1000.0).round() as i32).to_le_bytes());
            }
        }
        if has_ai_expand {
            mix_bytes(&mut h, &[2u8, fx.ai_expand_aspect_idx as u8]);
        }
        if let Some(style) = &fx.ai_remix_local_style
            && has_ai_remix
        {
            mix_bytes(&mut h, &[3u8]);
            mix_bytes(&mut h, style.as_bytes());
        }
        Some(h)
    }

    /// Returns `true` when variable/curve speed is enabled (`Show variable speed animation`).
    #[must_use]
    pub fn has_variable_speed(&self) -> bool {
        self.meta.speed_curve_enabled && self.meta.speed_curve_points.len() >= 2
    }

    /// Evaluates the clip's instantaneous playback speed multiplier at normalized position `norm_t` (`0..=1`).
    #[must_use]
    pub fn effective_speed_at(&self, norm_t: f32) -> f32 {
        if !self.has_variable_speed() {
            return self.meta.speed_rate.clamp(0.1, 100.0);
        }
        let t = norm_t.clamp(0.0, 1.0);
        let pts = &self.meta.speed_curve_points;
        if t <= pts[0].t {
            return pts[0].speed.clamp(0.1, 10.0);
        }
        for win in pts.windows(2) {
            if t <= win[1].t {
                let span = (win[1].t - win[0].t).max(1e-5);
                let u = ((t - win[0].t) / span).clamp(0.0, 1.0);
                return (win[0].speed + (win[1].speed - win[0].speed) * u).clamp(0.1, 10.0);
            }
        }
        pts.last().map_or(1.0, |p| p.speed.clamp(0.1, 10.0))
    }
    /// Unscaled source media span `[trim_in_secs, trim_out_secs]` at `1.00x` speed
    /// (`SoundSpeedChangeSettingSubView.qml` `root.sourceDuration`).
    #[must_use]
    pub fn source_span_secs(&self) -> f64 {
        (self.trim_out_secs - self.trim_in_secs).max(0.1)
    }

    /// Maximum legal speed multiplier keeping timeline clip duration `>= 0.1s`
    /// (`SoundSpeedChangeSettingSubView.qml:111` `baseViewModel.multipleMax`).
    #[must_use]
    pub fn max_legal_speed_rate(&self) -> f32 {
        let raw = (self.source_span_secs() / 0.1) as f32;
        ((raw * 100.0).floor() / 100.0).clamp(1.0, AUDIO_SPEED_MAX)
    }

    /// Active duration of the clip on the Timeline (`source_span_secs / speed_rate`, min `0.1s`).
    #[must_use]
    pub fn duration_secs(&self) -> f64 {
        let speed = f64::from(self.meta.speed_rate.clamp(AUDIO_SPEED_MIN, AUDIO_SPEED_MAX));
        (self.source_span_secs() / speed).max(0.1)
    }

    /// Returns `true` when this clip is a `Freeze` still-frame segment (`frozen_frame_secs.is_some()`).
    #[must_use]
    pub const fn is_frozen(&self) -> bool {
        self.quick_tools.frozen_frame_secs.is_some()
    }

    /// Resolves the linear playback window `(rev_in, rev_out)` inside the clip's cached reversed
    /// `.mp4` (built over `reversed_source_range`), allowing subsequent trims/splits on a reversed
    /// clip to play directly from the single cached reversed media without re-encoding.
    #[must_use]
    pub fn reversed_media_window(&self) -> Option<(f64, f64)> {
        if !self.quick_tools.reversed {
            return None;
        }
        let (base_in, base_out) = self
            .quick_tools
            .reversed_source_range
            .unwrap_or((self.trim_in_secs, self.trim_out_secs));
        let base_span = (base_out - base_in).max(0.05);
        let rev_in = (base_out - self.trim_out_secs).clamp(0.0, base_span);
        let rev_out = (base_out - self.trim_in_secs).clamp((rev_in + 0.01).min(base_span), base_span);
        Some((rev_in, rev_out))
    }

    /// Deterministic content+range signature for the cached reversed `.mp4` built for this clip.
    #[must_use]
    pub fn reverse_video_signature(&self, asset_path: &str) -> u64 {
        let (base_in, base_out) = self
            .quick_tools
            .reversed_source_range
            .unwrap_or((self.trim_in_secs, self.trim_out_secs));
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mix = |h: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        mix(&mut h, b"rev_v1");
        mix(&mut h, asset_path.as_bytes());
        if let Ok(meta) = std::fs::metadata(asset_path) {
            mix(&mut h, &meta.len().to_le_bytes());
            if let Ok(mt) = meta.modified()
                && let Ok(dur) = mt.duration_since(std::time::UNIX_EPOCH)
            {
                mix(&mut h, &dur.as_secs().to_le_bytes());
            }
        }
        let in_ms = (base_in.max(0.0) * 1000.0).round() as i64;
        let out_ms = (base_out.max(base_in) * 1000.0).round() as i64;
        mix(&mut h, &in_ms.to_le_bytes());
        mix(&mut h, &out_ms.to_le_bytes());
        h
    }

    /// Active FFmpeg `-af` audio speed filter for `Audio > Speed` at `sample_rate` Hz.
    #[must_use]
    pub fn active_audio_speed_filter(&self, sample_rate: u32) -> Option<String> {
        audio_speed_ffmpeg_filter(
            self.meta.speed_rate,
            self.meta.audio_basic.change_audio_pitch,
            sample_rate,
        )
    }

    /// Display title of the active CapCut 10.0 `Voice filters` effect (`None` for `Original`).
    #[must_use]
    pub fn active_voice_filter_title(&self) -> Option<&'static str> {
        let id = self.meta.audio_basic.voice_filter_id.as_deref()?;
        let preset = voice_filter_by_id(id)?;
        (!preset.is_original()).then_some(preset.title)
    }

    /// Active FFmpeg `-af` Voice filter chain at `sample_rate` Hz (`None` for `Original` or `0%` Strength).
    #[must_use]
    pub fn active_voice_filter_ffmpeg(&self, sample_rate: u32) -> Option<String> {
        let id = self.meta.audio_basic.voice_filter_id.as_deref()?;
        voice_filter_ffmpeg_chain(
            id,
            self.meta.audio_basic.voice_filter_param0,
            self.meta.audio_basic.voice_filter_param1,
            sample_rate,
        )
    }

    /// Display title of the active CapCut 10.0 `Voice characters` preset (`None` for `Original`).
    #[must_use]
    pub fn active_voice_character_title(&self) -> Option<&'static str> {
        let id = self.meta.audio_basic.voice_character_id.as_deref()?;
        let preset = voice_character_by_id(id)?;
        (!preset.is_original()).then_some(preset.title)
    }

    /// Active FFmpeg `-af` Voice character chain at `sample_rate` Hz (`None` for `Original`).
    #[must_use]
    pub fn active_voice_character_ffmpeg(&self, sample_rate: u32) -> Option<String> {
        let id = self.meta.audio_basic.voice_character_id.as_deref()?;
        voice_character_ffmpeg_chain(
            id,
            self.meta.audio_basic.voice_character_param0,
            self.meta.audio_basic.voice_character_param1,
            sample_rate,
        )
    }

    /// Display title of the active CapCut 10.0 `Speech to song` genre (`None` for `∅` None).
    #[must_use]
    pub fn active_speech_to_song_title(&self) -> Option<&'static str> {
        let id = self.meta.audio_basic.speech_to_song_id.as_deref()?;
        let preset = speech_to_song_by_id(id)?;
        (!preset.is_original() && !preset.title.is_empty()).then_some(preset.title)
    }

    /// Active FFmpeg `-af` Speech to song chain at `sample_rate` Hz (`None` for `∅` None).
    #[must_use]
    pub fn active_speech_to_song_ffmpeg(&self, sample_rate: u32) -> Option<String> {
        let id = self.meta.audio_basic.speech_to_song_id.as_deref()?;
        speech_to_song_ffmpeg_chain(id, sample_rate)
    }

    /// Unified CapCut 10.0 `Audio > Voice changer` linear FFmpeg `-af` chain combining active
    /// `Voice filters`, `Voice characters`, and `Speech to song` stages at `sample_rate` Hz.
    #[must_use]
    pub fn active_voice_changer_ffmpeg(&self, sample_rate: u32) -> Option<String> {
        let mut stages: Vec<String> = Vec::new();
        if let Some(vf) = self.active_voice_filter_ffmpeg(sample_rate) {
            stages.push(vf);
        }
        if let Some(vc) = self.active_voice_character_ffmpeg(sample_rate) {
            stages.push(vc);
        }
        if let Some(s2s) = self.active_speech_to_song_ffmpeg(sample_rate) {
            stages.push(s2s);
        }
        (!stages.is_empty()).then(|| stages.join(","))
    }

    /// CapCut 10.0 `MainTimeLineSegmentAudio.qml:342-358` pill badge text for any active Voice
    /// changer effect (`Voice filters <Title>` / `Voice characters <Title>` / `Speech to song <Title>`).
    #[must_use]
    pub fn active_voice_changer_badge_label(&self) -> Option<String> {
        if let Some(t) = self.active_voice_filter_title() {
            return Some(format!("Voice filters {t}"));
        }
        if let Some(t) = self.active_voice_character_title() {
            return Some(format!("Voice characters {t}"));
        }
        if let Some(t) = self.active_speech_to_song_title() {
            return Some(format!("Speech to song {t}"));
        }
        None
    }

    /// Timeline end timestamp (`start_secs + duration_secs`).
    #[must_use]
    pub fn end_secs(&self) -> f64 {
        self.start_secs + self.duration_secs()
    }

    /// Clip-local offset in seconds clamped to `[0.0, duration_secs()]`.
    #[must_use]
    pub fn local_offset_secs(&self, timeline_secs: f64) -> f64 {
        (timeline_secs - self.start_secs).clamp(0.0, self.duration_secs())
    }

    /// Evaluates the clip's effective `VideoTransform` at `timeline_secs` (interpolating any
    /// active Transform keyframes on `Scale X/Y`, `Position X/Y`, and `Rotate`).
    #[must_use]
    pub fn effective_transform_at(&self, timeline_secs: f64) -> VideoTransform {
        if self.transform_keyframes.is_empty() {
            self.transform
        } else {
            self.transform_keyframes
                .evaluate_transform(self.transform, self.local_offset_secs(timeline_secs))
        }
    }

    /// Evaluates the clip's effective `VideoBlendSettings` at `timeline_secs`
    /// (interpolating any active `Opacity` / `KFTypeAlpha` keyframes).
    #[must_use]
    pub fn effective_blend_at(&self, timeline_secs: f64) -> VideoBlendSettings {
        if self.transform_keyframes.opacity.is_empty() {
            self.blend
        } else {
            VideoBlendSettings {
                enabled: self.blend.enabled,
                mode: self.blend.mode,
                opacity: self
                    .transform_keyframes
                    .evaluate_opacity(self.blend.opacity, self.local_offset_secs(timeline_secs)),
            }
        }
    }

    /// Linear PCM amplitude multiplier derived from `volume_db` (`-60.0dB` -> `0.0` true mute,
    /// `0.0dB` -> `1.0`, `+20.0dB` -> `10.0`).
    #[must_use]
    pub fn volume_linear_gain(&self) -> f32 {
        if self.volume_db <= VOLUME_DB_MIN + 1e-3 {
            0.0
        } else {
            10.0_f32.powf(self.volume_db.clamp(VOLUME_DB_MIN, VOLUME_DB_MAX) / 20.0)
        }
    }

    /// Maximum legal Fade in / Fade out duration (`min(10.0s, clip_duration)` matching
    /// `SoundEditSettingSubView.qml:364,406`).
    #[must_use]
    pub fn max_fade_duration_secs(&self) -> f32 {
        (self.duration_secs() as f32).clamp(0.0, AUDIO_FADE_MAX_SECS)
    }

    /// Effective Volume in dB at `timeline_secs`, interpolating `audio_basic.volume_keyframes`
    /// and returning neutral `0.0dB` when the `Audio > Basic` group checkbox is unchecked.
    #[must_use]
    pub fn effective_volume_db_at(&self, timeline_secs: f64) -> f32 {
        if !self.meta.audio_basic.basic_enabled {
            return 0.0;
        }
        let local = self.local_offset_secs(timeline_secs);
        crate::video_basic_ops::sample_scalar_channel(
            &self.meta.audio_basic.volume_keyframes,
            local,
            self.volume_db,
        )
        .clamp(VOLUME_DB_MIN, VOLUME_DB_MAX)
    }

    /// Smooth linear fade-in / fade-out envelope multiplier in `0.0..=1.0` at `timeline_secs`.
    #[must_use]
    pub fn fade_envelope_at(&self, timeline_secs: f64) -> f32 {
        if !self.meta.audio_basic.basic_enabled {
            return 1.0;
        }
        let dur = self.duration_secs().max(1e-4);
        let max_fade = self.max_fade_duration_secs();
        let fin = f64::from(self.meta.audio_basic.fade_in_secs.clamp(0.0, max_fade));
        let fout = f64::from(self.meta.audio_basic.fade_out_secs.clamp(0.0, max_fade));
        let local = (timeline_secs - self.start_secs).clamp(0.0, dur);
        let gain_in = if fin > 1e-4 && local < fin {
            (local / fin) as f32
        } else {
            1.0
        };
        let rem = dur - local;
        let gain_out = if fout > 1e-4 && rem < fout {
            (rem / fout) as f32
        } else {
            1.0
        };
        (gain_in * gain_out).clamp(0.0, 1.0)
    }

    /// Effective additive gain offset in dB from CapCut 10.0 `Normalize loudness` (`-23 LUFS`),
    /// returning `0.0dB` whenever `quick_tools.normalize_loudness` is unchecked.
    #[must_use]
    pub fn effective_normalize_gain_db(&self) -> f32 {
        if self.quick_tools.normalize_loudness {
            self.meta
                .audio_basic
                .normalize_gain_db
                .clamp(LOUDNESS_GAIN_MIN_DB, LOUDNESS_GAIN_MAX_DB)
        } else {
            0.0
        }
    }

    /// Stable FNV-1a cache key for EBU R128 loudness analysis matching CapCut 10.1
    /// (`draft_content.json` `loudnesses.file_id`), keyed by `(asset_path, trim_in, trim_out,
    /// enhance_voice_stack, reduce_noise_stack)` so loudness re-measures the processed WAV
    /// whenever `Enhance voice` or `Reduce noise` is toggled or adjusted.
    #[must_use]
    pub fn loudness_analysis_signature(&self, asset_path: &str) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mix = |h: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        mix(&mut h, b"loudness_v9");
        mix(&mut h, asset_path.as_bytes());
        let trim_in_ms = (self.trim_in_secs * 1000.0).round() as i64;
        let trim_out_ms = (self.trim_out_secs * 1000.0).round() as i64;
        mix(&mut h, &trim_in_ms.to_le_bytes());
        mix(&mut h, &trim_out_ms.to_le_bytes());
        let enh_active = self.quick_tools.enhance_voice && self.active_enhance_voice_filter().is_some();
        let enh_int = if enh_active {
            snap_enhance_voice_intensity(f32::from(self.meta.audio_basic.enhance_voice_intensity))
        } else {
            0
        };
        mix(&mut h, &[u8::from(enh_active), enh_int, u8::from(self.quick_tools.reduce_noise)]);
        h
    }

    /// Stable FNV-1a cache key for the intensity-independent 2-stem neural vocal/background
    /// separation (`Kim_Vocal_2 + GTCRN`), keyed by `(asset_path, trim_in, trim_out)` so sliding
    /// `Intensity` across `0/25/50/75/100` re-mixes cached stems instantaneously.
    #[must_use]
    pub fn enhance_voice_stem_signature(&self, asset_path: &str) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mix = |h: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        mix(&mut h, b"enhv_stem_v9");
        mix(&mut h, asset_path.as_bytes());
        let trim_in_ms = (self.trim_in_secs * 1000.0).round() as i64;
        let trim_out_ms = (self.trim_out_secs * 1000.0).round() as i64;
        mix(&mut h, &trim_in_ms.to_le_bytes());
        mix(&mut h, &trim_out_ms.to_le_bytes());
        h
    }

    /// Stable FNV-1a cache key for `Audio > Basic > Enhance voice` rendered WAV cache,
    /// keyed by `(asset_path, trim_in, trim_out, enhance_voice_intensity)`.
    #[must_use]
    pub fn enhance_voice_signature(&self, asset_path: &str) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mix = |h: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        mix(&mut h, b"enhv_v9");
        mix(&mut h, asset_path.as_bytes());
        let trim_in_ms = (self.trim_in_secs * 1000.0).round() as i64;
        let trim_out_ms = (self.trim_out_secs * 1000.0).round() as i64;
        let intensity = snap_enhance_voice_intensity(f32::from(self.meta.audio_basic.enhance_voice_intensity));
        mix(&mut h, &trim_in_ms.to_le_bytes());
        mix(&mut h, &trim_out_ms.to_le_bytes());
        mix(&mut h, &[intensity]);
        h
    }

    /// Returns the active FFmpeg voice enhancement filter string when `quick_tools.enhance_voice`
    /// is enabled and `enhance_voice_intensity > 0`; otherwise `None`.
    #[must_use]
    pub fn active_enhance_voice_filter(&self) -> Option<String> {
        if !self.quick_tools.enhance_voice {
            return None;
        }
        enhance_voice_ffmpeg_filter(self.meta.audio_basic.enhance_voice_intensity)
    }

    /// Stable FNV-1a cache key for `Audio > Basic > Reduce noise` rendered WAV cache,
    /// keyed by `(asset_path, trim_in, trim_out, enhance_voice_stack_state)` so stacking
    /// `Reduce noise` with `Enhance voice` automatically invalidates and stays in sync.
    #[must_use]
    pub fn reduce_noise_signature(&self, asset_path: &str) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mix = |h: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        mix(&mut h, b"rnoise_v9");
        mix(&mut h, asset_path.as_bytes());
        let trim_in_ms = (self.trim_in_secs * 1000.0).round() as i64;
        let trim_out_ms = (self.trim_out_secs * 1000.0).round() as i64;
        mix(&mut h, &trim_in_ms.to_le_bytes());
        mix(&mut h, &trim_out_ms.to_le_bytes());
        let enh_active = self.quick_tools.enhance_voice && self.active_enhance_voice_filter().is_some();
        let enh_int = if enh_active {
            snap_enhance_voice_intensity(f32::from(self.meta.audio_basic.enhance_voice_intensity))
        } else {
            0
        };
        mix(&mut h, &[u8::from(enh_active), enh_int]);
        h
    }

    /// Returns the offline FFmpeg fallback filter when `quick_tools.reduce_noise` is enabled.
    #[must_use]
    pub const fn active_reduce_noise_filter(&self) -> Option<&'static str> {
        if self.quick_tools.reduce_noise {
            Some(REDUCE_NOISE_FFMPEG_FALLBACK_AF)
        } else {
            None
        }
    }

    /// Stable FNV-1a cache key for the mode-independent dual-stem neural vocal separation
    /// (`Kim_Vocal_2.onnx`: `Keep vocal` + `Remove vocal` extracted in a single pass), keyed by
    /// `(asset_path, trim_in, trim_out)` so switching between `Keep vocal` and `Remove vocal`
    /// hits disk cache instantaneously.
    #[must_use]
    pub fn isolate_voice_stem_signature(&self, asset_path: &str) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mix = |h: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        mix(&mut h, b"iso_stem_v1");
        mix(&mut h, asset_path.as_bytes());
        let trim_in_ms = (self.trim_in_secs * 1000.0).round() as i64;
        let trim_out_ms = (self.trim_out_secs * 1000.0).round() as i64;
        mix(&mut h, &trim_in_ms.to_le_bytes());
        mix(&mut h, &trim_out_ms.to_le_bytes());
        h
    }

    /// Stable FNV-1a cache key for the clip's active `Audio > Basic > Isolate voice` mode
    /// (`Keep vocal` vs `Remove vocal`), returning `None` when `quick_tools.vocal_isolation`
    /// is unchecked.
    #[must_use]
    pub fn isolate_voice_signature(&self, asset_path: &str) -> Option<u64> {
        if !self.quick_tools.vocal_isolation {
            return None;
        }
        let stem_sig = self.isolate_voice_stem_signature(asset_path);
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mix = |h: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        mix(&mut h, b"iso_mode_v1");
        mix(&mut h, &stem_sig.to_le_bytes());
        mix(&mut h, &[u8::from(self.quick_tools.vocal_isolation_keep)]);
        Some(h)
    }

    /// Returns the offline FFmpeg fallback filter for `Isolate voice` when `vocal_isolation`
    /// is enabled (used only when local neural `Kim_Vocal_2.onnx` separation is unavailable).
    #[must_use]
    pub const fn active_isolate_voice_fallback_filter(&self) -> Option<&'static str> {
        if !self.quick_tools.vocal_isolation {
            return None;
        }
        if self.quick_tools.vocal_isolation_keep {
            Some(ISOLATE_VOICE_KEEP_FFMPEG_FALLBACK_AF)
        } else {
            Some(ISOLATE_VOICE_REMOVE_FFMPEG_FALLBACK_AF)
        }
    }

    /// Effective CapCut 10.0 `Audio > Basic > Fill channel` stereo routing mode, returning
    /// `AudioFillChannelMode::None` whenever the `Fill channel` checkbox is unchecked.
    #[must_use]
    pub const fn effective_fill_channel_mode(&self) -> AudioFillChannelMode {
        if self.meta.audio_basic.fill_channel_enabled {
            self.meta.audio_basic.fill_channel_mode
        } else {
            AudioFillChannelMode::None
        }
    }

    /// Active FFmpeg `pan=stereo` filter string for Export when `Fill channel` is enabled
    /// and set to `Fill right with left` or `Fill left with right`.
    #[must_use]
    pub const fn active_fill_channel_filter(&self) -> Option<&'static str> {
        self.effective_fill_channel_mode().ffmpeg_pan_filter()
    }

    /// CapCut 10.0 `Audio translator` estimated credits for this clip (`round(dur * 2).max(1)`).
    #[must_use]
    pub fn audio_translator_estimated_credits(&self) -> u32 {
        audio_translator_credits_for_duration(self.duration_secs())
    }

    /// Returns `true` when `Audio translator` is checked, a target language is chosen, and
    /// either translation has not been applied yet or source/target settings changed since apply.
    #[must_use]
    pub fn audio_translator_allow_apply(&self) -> bool {
        let ab = &self.meta.audio_basic;
        if !ab.audio_translator_enabled {
            return false;
        }
        let Some(tgt_idx) = ab.audio_translator_target_idx else {
            return false;
        };
        if audio_translator_target_spec(tgt_idx).is_none() {
            return false;
        }
        ab.audio_translator_applied_target_idx != Some(tgt_idx)
            || ab.audio_translator_applied_source_idx != Some(ab.audio_translator_source_idx)
    }

    /// Active applied target language label for the Timeline header badge (`"Arabic"` in
    /// `f_115.png` / `VECreator.dll` `0x9478c5e`), returning `None` when unchecked or unapplied.
    #[must_use]
    pub fn audio_translator_applied_target_label(&self) -> Option<&'static str> {
        let ab = &self.meta.audio_basic;
        if !ab.audio_translator_enabled {
            return None;
        }
        let idx = ab.audio_translator_applied_target_idx?;
        audio_translator_target_spec(idx).map(|s| s.name)
    }

    fn compute_audio_translator_sig(
        &self,
        asset_path: &str,
        source_idx: usize,
        target_idx: usize,
    ) -> Option<u64> {
        let tgt = audio_translator_target_spec(target_idx)?;
        let src = audio_translator_source_spec(source_idx);
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mix = |h: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        mix(&mut h, b"atrans_v1");
        mix(&mut h, asset_path.as_bytes());
        let trim_in_ms = (self.trim_in_secs * 1000.0).round() as i64;
        let trim_out_ms = (self.trim_out_secs * 1000.0).round() as i64;
        mix(&mut h, &trim_in_ms.to_le_bytes());
        mix(&mut h, &trim_out_ms.to_le_bytes());
        mix(&mut h, src.code.as_bytes());
        mix(&mut h, b"->");
        mix(&mut h, tgt.code.as_bytes());
        Some(h)
    }

    /// Stable FNV-1a cache key for the clip's APPLIED `Audio translator` dubbed WAV, returning
    /// `None` whenever `Audio translator` is unchecked or not yet applied.
    #[must_use]
    pub fn audio_translator_signature(&self, asset_path: &str) -> Option<u64> {
        let ab = &self.meta.audio_basic;
        if !ab.audio_translator_enabled {
            return None;
        }
        let tgt_idx = ab.audio_translator_applied_target_idx?;
        let src_idx = ab
            .audio_translator_applied_source_idx
            .unwrap_or(ab.audio_translator_source_idx);
        self.compute_audio_translator_sig(asset_path, src_idx, tgt_idx)
    }

    /// Stable FNV-1a cache key for the clip's currently selected (pending-apply) language pair.
    #[must_use]
    pub fn audio_translator_pending_signature(&self, asset_path: &str) -> Option<u64> {
        let ab = &self.meta.audio_basic;
        let tgt_idx = ab.audio_translator_target_idx?;
        self.compute_audio_translator_sig(asset_path, ab.audio_translator_source_idx, tgt_idx)
    }

    /// Effective linear gain for visual Timeline waveform bars at `timeline_secs`, combining
    /// `Basic` Volume/keyframes and `Normalize loudness` `-23 LUFS` offset (WITHOUT fade
    /// attenuation so CapCut's curved black `OutQuad` fade shade shows the dimmed silhouette).
    #[must_use]
    pub fn effective_waveform_gain_at(&self, timeline_secs: f64) -> f32 {
        let vol_db = self.effective_volume_db_at(timeline_secs);
        if vol_db <= VOLUME_DB_MIN + 1e-3 {
            return 0.0;
        }
        let total_db = vol_db + self.effective_normalize_gain_db();
        10.0_f32.powf(total_db / 20.0)
    }

    /// Effective linear audio amplitude gain at `timeline_secs`, combining `Basic` bypass,
    /// Volume keyframes (dB -> linear), `Normalize loudness` (`-23 LUFS`), and Fade envelopes.
    #[must_use]
    pub fn effective_audio_gain_at(&self, timeline_secs: f64) -> f32 {
        self.effective_waveform_gain_at(timeline_secs) * self.fade_envelope_at(timeline_secs)
    }
}

/// CapCut 10.0 `Text > Basic > Case` transformation (`TT`, `tt`, `Tt`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CaptionCaseMode {
    #[default]
    Original,
    Upper,
    Lower,
    Title,
}

/// CapCut 10.0 `Text > Basic > Alignment` 6-mode layout selector (3 horizontal + 3 vertical).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CaptionTextAlignment {
    Left,
    #[default]
    Center,
    Right,
    VerticalLeft,
    VerticalCenter,
    VerticalRight,
}

impl CaptionTextAlignment {
    #[must_use]
    pub const fn is_vertical(self) -> bool {
        matches!(
            self,
            Self::VerticalLeft | Self::VerticalCenter | Self::VerticalRight
        )
    }
}

/// Visual shape family for a CapCut 10.0 `Text > Bubble` preset card and Player canvas bubble.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BubbleShapeKind {
    NotepadTorn,
    DottedOval,
    ComicOvalTail,
    FluffyCloud,
    OvalBurst,
    DottedThought,
    SpikyBurst,
    ChatPill,
    WashiTape,
    StickyBanner,
    ChecklistPad,
    GiftTag,
    WarningNote,
    ChalkHeart,
    ChalkFrame,
    HighlightRibbon,
    ArrowBanner,
    BrushUnderline,
    NeonFrame,
    BracketCallout,
    PostageStamp,
    StudyPlanCard,
    GradientBar,
}

/// Declarative definition for one CapCut 10.0 `Text > Bubble` card (`0..37` after Clear `⊘`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextBubbleSpec {
    pub name: &'static str,
    pub preview_text: &'static str,
    pub shape: BubbleShapeKind,
    pub fill_rgba: [u8; 4],
    pub accent_rgba: [u8; 4],
    pub text_rgba: [u8; 4],
    pub commercial_free: bool,
}

/// All 37 CapCut 10.0 `Text > Bubble` presets matching `vid2_frames` (`Text > Bubble`, `All / Commercial`).
pub const TEXT_BUBBLE_PRESETS: &[TextBubbleSpec] = &[
    // Row 0..1 (`f_001.png`)
    TextBubbleSpec {
        name: "Diary Note",
        preview_text: "What a nice day",
        shape: BubbleShapeKind::NotepadTorn,
        fill_rgba: [246, 246, 244, 255],
        accent_rgba: [52, 52, 56, 255],
        text_rgba: [24, 24, 28, 255],
        commercial_free: true,
    },
    TextBubbleSpec {
        name: "Dotted Oval",
        preview_text: "don't worry be happy",
        shape: BubbleShapeKind::DottedOval,
        fill_rgba: [248, 248, 250, 255],
        accent_rgba: [188, 188, 196, 255],
        text_rgba: [24, 24, 28, 255],
        commercial_free: true,
    },
    TextBubbleSpec {
        name: "Comic Oval",
        preview_text: "Just the way you are",
        shape: BubbleShapeKind::ComicOvalTail,
        fill_rgba: [250, 250, 252, 255],
        accent_rgba: [32, 32, 36, 255],
        text_rgba: [22, 22, 26, 255],
        commercial_free: true,
    },
    TextBubbleSpec {
        name: "Good Morning Cloud",
        preview_text: "Good Morning.",
        shape: BubbleShapeKind::FluffyCloud,
        fill_rgba: [250, 250, 252, 255],
        accent_rgba: [48, 48, 54, 255],
        text_rgba: [24, 24, 28, 255],
        commercial_free: true,
    },
    TextBubbleSpec {
        name: "Big News Burst",
        preview_text: "Big News!!",
        shape: BubbleShapeKind::OvalBurst,
        fill_rgba: [252, 252, 254, 255],
        accent_rgba: [148, 148, 156, 255],
        text_rgba: [24, 24, 28, 255],
        commercial_free: false,
    },
    TextBubbleSpec {
        name: "Be Your Best",
        preview_text: "Be the best",
        shape: BubbleShapeKind::DottedThought,
        fill_rgba: [248, 248, 250, 255],
        accent_rgba: [198, 198, 204, 255],
        text_rgba: [22, 22, 26, 255],
        commercial_free: true,
    },
    TextBubbleSpec {
        name: "BAM Starburst",
        preview_text: "BAM!!!",
        shape: BubbleShapeKind::SpikyBurst,
        fill_rgba: [252, 252, 252, 255],
        accent_rgba: [34, 34, 38, 255],
        text_rgba: [18, 18, 22, 255],
        commercial_free: true,
    },
    // Row 2..3 (`f_004.png` / `f_005.png`)
    TextBubbleSpec {
        name: "Missing You Chat",
        preview_text: "Missing you",
        shape: BubbleShapeKind::ChatPill,
        fill_rgba: [248, 249, 252, 255],
        accent_rgba: [120, 128, 144, 255],
        text_rgba: [36, 40, 48, 255],
        commercial_free: true,
    },
    TextBubbleSpec {
        name: "Cream Torn Tape",
        preview_text: "Please enter",
        shape: BubbleShapeKind::WashiTape,
        fill_rgba: [240, 232, 206, 255],
        accent_rgba: [164, 150, 118, 255],
        text_rgba: [34, 30, 24, 255],
        commercial_free: true,
    },
    TextBubbleSpec {
        name: "Kraft Torn Strip",
        preview_text: "Please enter",
        shape: BubbleShapeKind::WashiTape,
        fill_rgba: [196, 158, 124, 255],
        accent_rgba: [122, 86, 58, 255],
        text_rgba: [255, 250, 242, 255],
        commercial_free: false,
    },
    TextBubbleSpec {
        name: "Sky Sticky Banner",
        preview_text: "Nice day",
        shape: BubbleShapeKind::StickyBanner,
        fill_rgba: [244, 236, 168, 255],
        accent_rgba: [124, 186, 232, 255],
        text_rgba: [38, 44, 56, 255],
        commercial_free: true,
    },
    TextBubbleSpec {
        name: "Checklist Notepad",
        preview_text: "Notes",
        shape: BubbleShapeKind::ChecklistPad,
        fill_rgba: [244, 244, 246, 255],
        accent_rgba: [180, 184, 192, 255],
        text_rgba: [30, 32, 36, 255],
        commercial_free: true,
    },
    TextBubbleSpec {
        name: "Pink Gift Tag",
        preview_text: "Skirt",
        shape: BubbleShapeKind::GiftTag,
        fill_rgba: [232, 134, 168, 255],
        accent_rgba: [174, 72, 112, 255],
        text_rgba: [255, 255, 255, 255],
        commercial_free: false,
    },
    TextBubbleSpec {
        name: "Yellow Memo Sheet",
        preview_text: "Memo",
        shape: BubbleShapeKind::ChecklistPad,
        fill_rgba: [250, 224, 128, 255],
        accent_rgba: [232, 132, 54, 255],
        text_rgba: [34, 28, 20, 255],
        commercial_free: true,
    },
    TextBubbleSpec {
        name: "Red Note Warning",
        preview_text: "NOTE:",
        shape: BubbleShapeKind::WarningNote,
        fill_rgba: [212, 54, 52, 255],
        accent_rgba: [255, 212, 58, 255],
        text_rgba: [255, 224, 88, 255],
        commercial_free: false,
    },
    // Row 4..5 (`f_007.png`)
    TextBubbleSpec {
        name: "I'm So Happy Cloud",
        preview_text: "I'm so happy",
        shape: BubbleShapeKind::FluffyCloud,
        fill_rgba: [38, 178, 232, 255],
        accent_rgba: [255, 110, 132, 255],
        text_rgba: [255, 255, 255, 255],
        commercial_free: true,
    },
    TextBubbleSpec {
        name: "Bread Yellow Burst",
        preview_text: "BREAD",
        shape: BubbleShapeKind::SpikyBurst,
        fill_rgba: [248, 224, 24, 255],
        accent_rgba: [255, 168, 12, 255],
        text_rgba: [28, 24, 14, 255],
        commercial_free: false,
    },
    TextBubbleSpec {
        name: "Faster Neon Wing",
        preview_text: "FASTER",
        shape: BubbleShapeKind::ArrowBanner,
        fill_rgba: [28, 172, 92, 255],
        accent_rgba: [255, 198, 48, 255],
        text_rgba: [24, 24, 24, 255],
        commercial_free: true,
    },
    TextBubbleSpec {
        name: "Happy Splash",
        preview_text: "HAPPY",
        shape: BubbleShapeKind::SpikyBurst,
        fill_rgba: [246, 208, 132, 255],
        accent_rgba: [232, 116, 44, 255],
        text_rgba: [255, 255, 255, 255],
        commercial_free: false,
    },
    TextBubbleSpec {
        name: "What Brush Blob",
        preview_text: "WHAT",
        shape: BubbleShapeKind::OvalBurst,
        fill_rgba: [252, 212, 24, 255],
        accent_rgba: [24, 24, 28, 255],
        text_rgba: [18, 18, 22, 255],
        commercial_free: true,
    },
    TextBubbleSpec {
        name: "Beautiful Gradient",
        preview_text: "BEAUTIFUL",
        shape: BubbleShapeKind::StickyBanner,
        fill_rgba: [148, 146, 168, 255],
        accent_rgba: [236, 98, 148, 255],
        text_rgba: [255, 255, 255, 255],
        commercial_free: true,
    },
    // Row 6..7 (`f_008.png` Chalk / Vintage)
    TextBubbleSpec {
        name: "Chalk Heart Cloud",
        preview_text: "Please enter",
        shape: BubbleShapeKind::ChalkHeart,
        fill_rgba: [34, 36, 40, 255],
        accent_rgba: [232, 232, 238, 255],
        text_rgba: [244, 244, 248, 255],
        commercial_free: true,
    },
    TextBubbleSpec {
        name: "Chalk Oval Star",
        preview_text: "Please enter",
        shape: BubbleShapeKind::ChalkFrame,
        fill_rgba: [34, 36, 40, 255],
        accent_rgba: [245, 210, 68, 255],
        text_rgba: [244, 244, 248, 255],
        commercial_free: true,
    },
    TextBubbleSpec {
        name: "Chalk Stitched Box",
        preview_text: "Your Words",
        shape: BubbleShapeKind::ChalkFrame,
        fill_rgba: [34, 36, 40, 255],
        accent_rgba: [224, 224, 230, 255],
        text_rgba: [244, 244, 248, 255],
        commercial_free: true,
    },
    TextBubbleSpec {
        name: "Low Profile Yellow",
        preview_text: "KEEP LOW-PROFILE",
        shape: BubbleShapeKind::HighlightRibbon,
        fill_rgba: [224, 198, 56, 255],
        accent_rgba: [255, 232, 92, 255],
        text_rgba: [24, 24, 24, 255],
        commercial_free: true,
    },
    TextBubbleSpec {
        name: "Yellow Marker Bar",
        preview_text: "Your Words",
        shape: BubbleShapeKind::HighlightRibbon,
        fill_rgba: [238, 216, 48, 255],
        accent_rgba: [255, 242, 112, 255],
        text_rgba: [24, 24, 24, 255],
        commercial_free: false,
    },
    TextBubbleSpec {
        name: "Nice Day Arrow",
        preview_text: "NICE DAY",
        shape: BubbleShapeKind::ArrowBanner,
        fill_rgba: [236, 128, 162, 255],
        accent_rgba: [252, 236, 124, 255],
        text_rgba: [255, 255, 255, 255],
        commercial_free: true,
    },
    // Row 8..9 (`f_012.png` Cute / Tutorial / Minimal)
    TextBubbleSpec {
        name: "Lilac Brush Cute",
        preview_text: "Cute",
        shape: BubbleShapeKind::BrushUnderline,
        fill_rgba: [152, 124, 196, 255],
        accent_rgba: [232, 224, 248, 255],
        text_rgba: [255, 255, 255, 255],
        commercial_free: true,
    },
    TextBubbleSpec {
        name: "Sky Brush Cute",
        preview_text: "Cute",
        shape: BubbleShapeKind::BrushUnderline,
        fill_rgba: [52, 138, 214, 255],
        accent_rgba: [132, 204, 255, 255],
        text_rgba: [255, 255, 255, 255],
        commercial_free: true,
    },
    TextBubbleSpec {
        name: "Tangerine Brush Cute",
        preview_text: "Cute",
        shape: BubbleShapeKind::BrushUnderline,
        fill_rgba: [236, 128, 36, 255],
        accent_rgba: [255, 196, 98, 255],
        text_rgba: [255, 255, 255, 255],
        commercial_free: true,
    },
    TextBubbleSpec {
        name: "Violet Neon Bracket",
        preview_text: "Please enter",
        shape: BubbleShapeKind::NeonFrame,
        fill_rgba: [38, 32, 52, 255],
        accent_rgba: [188, 92, 255, 255],
        text_rgba: [248, 236, 255, 255],
        commercial_free: false,
    },
    TextBubbleSpec {
        name: "Minimal Bracket Tag",
        preview_text: "DOST COAT",
        shape: BubbleShapeKind::BracketCallout,
        fill_rgba: [244, 244, 248, 255],
        accent_rgba: [150, 154, 166, 255],
        text_rgba: [24, 26, 30, 255],
        commercial_free: true,
    },
    TextBubbleSpec {
        name: "Black Hash Badge",
        preview_text: "#Martin boots",
        shape: BubbleShapeKind::ChatPill,
        fill_rgba: [18, 18, 22, 255],
        accent_rgba: [244, 244, 248, 255],
        text_rgba: [255, 255, 255, 255],
        commercial_free: true,
    },
    TextBubbleSpec {
        name: "Shoes Scallop Stamp",
        preview_text: "SHOES",
        shape: BubbleShapeKind::PostageStamp,
        fill_rgba: [246, 246, 248, 255],
        accent_rgba: [42, 42, 46, 255],
        text_rgba: [24, 24, 28, 255],
        commercial_free: true,
    },
    TextBubbleSpec {
        name: "Coral Study Plan",
        preview_text: "study plan",
        shape: BubbleShapeKind::StudyPlanCard,
        fill_rgba: [246, 226, 230, 255],
        accent_rgba: [228, 72, 92, 255],
        text_rgba: [52, 28, 34, 255],
        commercial_free: false,
    },
    // Row 10..11 (`f_016.png` / `f_017.png` Lower-third Gradient Bars)
    TextBubbleSpec {
        name: "Blue Glow Bar",
        preview_text: "Please enter",
        shape: BubbleShapeKind::GradientBar,
        fill_rgba: [24, 92, 238, 255],
        accent_rgba: [120, 178, 255, 255],
        text_rgba: [255, 255, 255, 255],
        commercial_free: true,
    },
    TextBubbleSpec {
        name: "Crimson Glow Bar",
        preview_text: "Please enter",
        shape: BubbleShapeKind::GradientBar,
        fill_rgba: [218, 26, 26, 255],
        accent_rgba: [255, 118, 108, 255],
        text_rgba: [255, 255, 255, 255],
        commercial_free: true,
    },
    TextBubbleSpec {
        name: "Silver Fade Bar",
        preview_text: "Please enter",
        shape: BubbleShapeKind::GradientBar,
        fill_rgba: [228, 230, 236, 255],
        accent_rgba: [108, 110, 118, 255],
        text_rgba: [22, 22, 26, 255],
        commercial_free: true,
    },
    TextBubbleSpec {
        name: "Royal Fade Banner",
        preview_text: "Interview",
        shape: BubbleShapeKind::GradientBar,
        fill_rgba: [20, 68, 186, 255],
        accent_rgba: [38, 42, 62, 255],
        text_rgba: [245, 248, 255, 255],
        commercial_free: true,
    },
];

/// CapCut 10.0 `Text > Effects` category pills matching the inspector toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextEffectCategory {
    Trending,
    Christmas,
    NewYear,
    Classic,
    New,
    Hits,
}

impl TextEffectCategory {
    pub const ALL: &[Self] = &[
        Self::Trending,
        Self::Christmas,
        Self::NewYear,
        Self::Classic,
        Self::New,
        Self::Hits,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Trending => "Trending",
            Self::Christmas => "Christmas",
            Self::NewYear => "New Year",
            Self::Classic => "Classic",
            Self::New => "NEW",
            Self::Hits => "Hits",
        }
    }

    #[must_use]
    pub const fn badge_icon(self) -> Option<&'static str> {
        match self {
            Self::Christmas => Some("🎄"),
            Self::NewYear => Some("🎇"),
            _ => None,
        }
    }

    #[must_use]
    pub const fn has_none_tile(self) -> bool {
        // CapCut Desktop 10.0 `FlowerSettingSubView.qml` displays the Clear `⊘` card at slot 0
        // across all 6 Inspector categories (`Trending`, `Christmas`, `New Year`, `Classic`, `NEW`, `Hits`).
        let _ = self;
        true
    }
}

/// Visual rendering archetype for CapCut 10.0 `Text > Effects` stylized `ART` tiles & Player text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextEffectStyleKind {
    GoldGlitter,
    NeonChrome,
    FireGlow,
    RainbowPrism,
    NeonGreen,
    ComicBlueStar,
    CandyCane,
    SnowGold,
    RubyFrost,
    SparkleGold,
    FrostGlacier,
    GoldWhiteOutline,
    CrimsonExtrude,
    LimeSplash,
    CyberViolet,
    BronzeBevel,
    AcidLime,
    PastelGlow,
}

/// Declarative definition for one CapCut 10.0 `Text > Effects` card (`ART`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextEffectSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub category: TextEffectCategory,
    pub kind: TextEffectStyleKind,
    pub is_pro: bool,
    pub commercial_free: bool,
    pub keywords: &'static str,
    pub fill_rgba: [u8; 4],
    pub secondary_rgba: [u8; 4],
    pub outline_rgba: [u8; 4],
    pub glow_rgba: [u8; 4],
}

/// Curated catalog of CapCut 10.0 `Text > Effects` presets across all categories.
pub const TEXT_EFFECT_PRESETS: &[TextEffectSpec] = &[
    // --- Trending (f_001, f_006) ---
    TextEffectSpec {
        id: "trend_gold_sparkle",
        name: "Gold Sparkle",
        category: TextEffectCategory::Trending,
        kind: TextEffectStyleKind::GoldGlitter,
        is_pro: true,
        commercial_free: false,
        keywords: "gold glitter sparkle metallic shine trending",
        fill_rgba: [255, 224, 96, 255],
        secondary_rgba: [255, 178, 28, 255],
        outline_rgba: [92, 54, 8, 255],
        glow_rgba: [255, 214, 72, 210],
    },
    TextEffectSpec {
        id: "trend_neon_chrome",
        name: "Neon Chrome",
        category: TextEffectCategory::Trending,
        kind: TextEffectStyleKind::NeonChrome,
        is_pro: true,
        commercial_free: false,
        keywords: "neon pink cyan chrome synthwave 3d glow",
        fill_rgba: [255, 246, 255, 255],
        secondary_rgba: [248, 72, 214, 255],
        outline_rgba: [52, 232, 255, 255],
        glow_rgba: [232, 64, 248, 220],
    },
    TextEffectSpec {
        id: "trend_inferno_ember",
        name: "Inferno Ember",
        category: TextEffectCategory::Trending,
        kind: TextEffectStyleKind::FireGlow,
        is_pro: true,
        commercial_free: true,
        keywords: "fire magma flame orange lava warm dark",
        fill_rgba: [48, 22, 14, 255],
        secondary_rgba: [255, 118, 20, 255],
        outline_rgba: [255, 194, 52, 255],
        glow_rgba: [255, 92, 18, 230],
    },
    TextEffectSpec {
        id: "trend_prism_blaze",
        name: "Prism Blaze",
        category: TextEffectCategory::Trending,
        kind: TextEffectStyleKind::RainbowPrism,
        is_pro: false,
        commercial_free: true,
        keywords: "rainbow prism orange red outline warm pop",
        fill_rgba: [255, 244, 180, 255],
        secondary_rgba: [255, 88, 36, 255],
        outline_rgba: [212, 32, 18, 255],
        glow_rgba: [255, 152, 42, 210],
    },
    TextEffectSpec {
        id: "trend_crimson_retro",
        name: "Crimson Retro",
        category: TextEffectCategory::Trending,
        kind: TextEffectStyleKind::CrimsonExtrude,
        is_pro: false,
        commercial_free: true,
        keywords: "red white retro comic stroke outline bold",
        fill_rgba: [255, 252, 252, 255],
        secondary_rgba: [228, 34, 42, 255],
        outline_rgba: [214, 28, 36, 255],
        glow_rgba: [255, 58, 58, 175],
    },
    TextEffectSpec {
        id: "trend_emerald_matrix",
        name: "Emerald Matrix",
        category: TextEffectCategory::Trending,
        kind: TextEffectStyleKind::NeonGreen,
        is_pro: false,
        commercial_free: true,
        keywords: "green neon laser glow emerald gaming matrix",
        fill_rgba: [38, 116, 46, 255],
        secondary_rgba: [64, 255, 112, 255],
        outline_rgba: [152, 255, 176, 255],
        glow_rgba: [36, 248, 92, 235],
    },
    TextEffectSpec {
        id: "trend_sky_star_burst",
        name: "Sky Star Burst",
        category: TextEffectCategory::Trending,
        kind: TextEffectStyleKind::ComicBlueStar,
        is_pro: true,
        commercial_free: true,
        keywords: "blue silver star metallic gradient sparkle",
        fill_rgba: [188, 232, 255, 255],
        secondary_rgba: [48, 138, 232, 255],
        outline_rgba: [18, 54, 116, 255],
        glow_rgba: [255, 224, 96, 220],
    },
    TextEffectSpec {
        id: "trend_aurora_mint",
        name: "Aurora Mint",
        category: TextEffectCategory::Trending,
        kind: TextEffectStyleKind::AcidLime,
        is_pro: false,
        commercial_free: true,
        keywords: "aqua cyan yellow gradient clean pastel",
        fill_rgba: [164, 246, 255, 255],
        secondary_rgba: [255, 224, 86, 255],
        outline_rgba: [32, 92, 128, 255],
        glow_rgba: [92, 236, 242, 190],
    },
    // --- Christmas (f_016, f_022) ---
    TextEffectSpec {
        id: "xmas_candy_cane",
        name: "Candy Cane",
        category: TextEffectCategory::Christmas,
        kind: TextEffectStyleKind::CandyCane,
        is_pro: true,
        commercial_free: true,
        keywords: "christmas holiday red green snow festive candy",
        fill_rgba: [236, 38, 46, 255],
        secondary_rgba: [46, 178, 78, 255],
        outline_rgba: [255, 250, 248, 255],
        glow_rgba: [255, 212, 82, 200],
    },
    TextEffectSpec {
        id: "xmas_mistletoe_gold",
        name: "Mistletoe Gold",
        category: TextEffectCategory::Christmas,
        kind: TextEffectStyleKind::SnowGold,
        is_pro: true,
        commercial_free: false,
        keywords: "christmas pine gold festive red ornament",
        fill_rgba: [44, 162, 68, 255],
        secondary_rgba: [255, 210, 56, 255],
        outline_rgba: [224, 38, 46, 255],
        glow_rgba: [255, 224, 96, 210],
    },
    TextEffectSpec {
        id: "xmas_santa_ruby",
        name: "Santa Ruby",
        category: TextEffectCategory::Christmas,
        kind: TextEffectStyleKind::RubyFrost,
        is_pro: true,
        commercial_free: true,
        keywords: "christmas red white frost santa snow",
        fill_rgba: [216, 34, 44, 255],
        secondary_rgba: [255, 255, 255, 255],
        outline_rgba: [244, 248, 255, 255],
        glow_rgba: [255, 198, 204, 210],
    },
    TextEffectSpec {
        id: "xmas_starlight_ivory",
        name: "Starlight Ivory",
        category: TextEffectCategory::Christmas,
        kind: TextEffectStyleKind::SparkleGold,
        is_pro: true,
        commercial_free: false,
        keywords: "christmas ivory pink star white winter glow",
        fill_rgba: [255, 248, 246, 255],
        secondary_rgba: [255, 114, 134, 255],
        outline_rgba: [182, 34, 52, 255],
        glow_rgba: [255, 232, 186, 220],
    },
    TextEffectSpec {
        id: "xmas_amber_pine",
        name: "Amber Pine",
        category: TextEffectCategory::Christmas,
        kind: TextEffectStyleKind::FireGlow,
        is_pro: true,
        commercial_free: true,
        keywords: "christmas amber gold pine green dark cozy",
        fill_rgba: [232, 52, 32, 255],
        secondary_rgba: [52, 168, 72, 255],
        outline_rgba: [255, 204, 72, 255],
        glow_rgba: [255, 168, 42, 205],
    },
    TextEffectSpec {
        id: "xmas_frost_glacier",
        name: "Frost Glacier",
        category: TextEffectCategory::Christmas,
        kind: TextEffectStyleKind::FrostGlacier,
        is_pro: false,
        commercial_free: true,
        keywords: "christmas winter ice blue frost snow crystal",
        fill_rgba: [224, 246, 255, 255],
        secondary_rgba: [82, 178, 248, 255],
        outline_rgba: [38, 108, 182, 255],
        glow_rgba: [138, 218, 255, 225],
    },
    TextEffectSpec {
        id: "xmas_crimson_badge",
        name: "Crimson Ribbon",
        category: TextEffectCategory::Christmas,
        kind: TextEffectStyleKind::CrimsonExtrude,
        is_pro: true,
        commercial_free: false,
        keywords: "christmas crimson ribbon card bold outline",
        fill_rgba: [255, 255, 255, 255],
        secondary_rgba: [204, 26, 36, 255],
        outline_rgba: [188, 20, 32, 255],
        glow_rgba: [236, 68, 78, 195],
    },
    TextEffectSpec {
        id: "xmas_north_garland",
        name: "North Garland",
        category: TextEffectCategory::Christmas,
        kind: TextEffectStyleKind::PastelGlow,
        is_pro: true,
        commercial_free: true,
        keywords: "christmas teal garland neon warm lights",
        fill_rgba: [255, 252, 246, 255],
        secondary_rgba: [244, 58, 76, 255],
        outline_rgba: [36, 148, 92, 255],
        glow_rgba: [255, 118, 128, 220],
    },
    // --- New Year (f_028, f_035, f_037) ---
    TextEffectSpec {
        id: "ny_gold_fireworks",
        name: "Gold Fireworks",
        category: TextEffectCategory::NewYear,
        kind: TextEffectStyleKind::SparkleGold,
        is_pro: true,
        commercial_free: false,
        keywords: "new year gold fireworks celebration sparkle party",
        fill_rgba: [255, 240, 176, 255],
        secondary_rgba: [255, 188, 52, 255],
        outline_rgba: [104, 62, 12, 255],
        glow_rgba: [255, 222, 92, 225],
    },
    TextEffectSpec {
        id: "ny_crimson_spark",
        name: "Crimson Fizz",
        category: TextEffectCategory::NewYear,
        kind: TextEffectStyleKind::RubyFrost,
        is_pro: true,
        commercial_free: false,
        keywords: "new year red ruby glitter champagne",
        fill_rgba: [255, 248, 248, 255],
        secondary_rgba: [228, 28, 36, 255],
        outline_rgba: [188, 18, 26, 255],
        glow_rgba: [255, 82, 82, 220],
    },
    TextEffectSpec {
        id: "ny_midnight_star",
        name: "Midnight Star",
        category: TextEffectCategory::NewYear,
        kind: TextEffectStyleKind::GoldGlitter,
        is_pro: true,
        commercial_free: true,
        keywords: "new year midnight silver star party glitter",
        fill_rgba: [220, 224, 232, 255],
        secondary_rgba: [255, 212, 88, 255],
        outline_rgba: [38, 40, 52, 255],
        glow_rgba: [212, 228, 255, 200],
    },
    TextEffectSpec {
        id: "ny_magenta_neon",
        name: "Magenta Fireworks",
        category: TextEffectCategory::NewYear,
        kind: TextEffectStyleKind::NeonChrome,
        is_pro: true,
        commercial_free: true,
        keywords: "new year pink neon party glow club",
        fill_rgba: [255, 246, 255, 255],
        secondary_rgba: [255, 58, 168, 255],
        outline_rgba: [248, 86, 214, 255],
        glow_rgba: [255, 42, 162, 240],
    },
    TextEffectSpec {
        id: "ny_arctic_frost",
        name: "Arctic Frost",
        category: TextEffectCategory::NewYear,
        kind: TextEffectStyleKind::FrostGlacier,
        is_pro: false,
        commercial_free: true,
        keywords: "new year blue frost ice cloud outline",
        fill_rgba: [226, 242, 255, 255],
        secondary_rgba: [72, 148, 255, 255],
        outline_rgba: [245, 250, 255, 255],
        glow_rgba: [96, 176, 255, 230],
    },
    TextEffectSpec {
        id: "ny_silver_mist",
        name: "Silver Mist",
        category: TextEffectCategory::NewYear,
        kind: TextEffectStyleKind::GoldWhiteOutline,
        is_pro: false,
        commercial_free: true,
        keywords: "new year silver frost chrome subtle white",
        fill_rgba: [188, 194, 206, 255],
        secondary_rgba: [238, 242, 248, 255],
        outline_rgba: [72, 76, 88, 255],
        glow_rgba: [216, 224, 240, 180],
    },
    TextEffectSpec {
        id: "ny_ruby_party",
        name: "Ruby Neon",
        category: TextEffectCategory::NewYear,
        kind: TextEffectStyleKind::NeonChrome,
        is_pro: true,
        commercial_free: true,
        keywords: "new year ruby pink neon countdown",
        fill_rgba: [255, 244, 248, 255],
        secondary_rgba: [255, 38, 86, 255],
        outline_rgba: [255, 62, 108, 255],
        glow_rgba: [255, 32, 92, 235],
    },
    TextEffectSpec {
        id: "ny_glacier_blue",
        name: "Glacier Metallic",
        category: TextEffectCategory::NewYear,
        kind: TextEffectStyleKind::FrostGlacier,
        is_pro: true,
        commercial_free: false,
        keywords: "new year glacier steel blue champagne frost",
        fill_rgba: [198, 232, 255, 255],
        secondary_rgba: [64, 134, 208, 255],
        outline_rgba: [28, 62, 114, 255],
        glow_rgba: [128, 202, 255, 215],
    },
    // --- Classic (f_039, f_045) ---
    TextEffectSpec {
        id: "classic_ivory_gold",
        name: "Ivory Gold Trim",
        category: TextEffectCategory::Classic,
        kind: TextEffectStyleKind::GoldWhiteOutline,
        is_pro: true,
        commercial_free: false,
        keywords: "classic white outline clean stroke shadow",
        fill_rgba: [255, 255, 255, 255],
        secondary_rgba: [255, 212, 96, 255],
        outline_rgba: [18, 20, 24, 255],
        glow_rgba: [0, 0, 0, 140],
    },
    TextEffectSpec {
        id: "classic_obsidian_bold",
        name: "Obsidian Drop",
        category: TextEffectCategory::Classic,
        kind: TextEffectStyleKind::GoldWhiteOutline,
        is_pro: false,
        commercial_free: true,
        keywords: "classic white black stroke subtitle bold",
        fill_rgba: [255, 255, 255, 255],
        secondary_rgba: [212, 216, 224, 255],
        outline_rgba: [12, 12, 16, 255],
        glow_rgba: [255, 255, 255, 110],
    },
    TextEffectSpec {
        id: "classic_rose_outline",
        name: "Rose Outline",
        category: TextEffectCategory::Classic,
        kind: TextEffectStyleKind::CrimsonExtrude,
        is_pro: false,
        commercial_free: true,
        keywords: "classic rose crimson pop bold title",
        fill_rgba: [255, 232, 236, 255],
        secondary_rgba: [232, 48, 86, 255],
        outline_rgba: [184, 24, 58, 255],
        glow_rgba: [255, 76, 118, 175],
    },
    TextEffectSpec {
        id: "classic_cobalt_pop",
        name: "Cobalt Comic",
        category: TextEffectCategory::Classic,
        kind: TextEffectStyleKind::ComicBlueStar,
        is_pro: false,
        commercial_free: true,
        keywords: "classic blue white stroke crisp comic",
        fill_rgba: [255, 255, 255, 255],
        secondary_rgba: [42, 126, 248, 255],
        outline_rgba: [16, 52, 138, 255],
        glow_rgba: [72, 152, 255, 170],
    },
    TextEffectSpec {
        id: "classic_amber_vintage",
        name: "Amber Vintage",
        category: TextEffectCategory::Classic,
        kind: TextEffectStyleKind::BronzeBevel,
        is_pro: true,
        commercial_free: true,
        keywords: "classic gold amber retro cinema title",
        fill_rgba: [255, 216, 120, 255],
        secondary_rgba: [198, 112, 28, 255],
        outline_rgba: [52, 24, 8, 255],
        glow_rgba: [255, 178, 64, 180],
    },
    TextEffectSpec {
        id: "classic_neon_mint",
        name: "Mint Classic",
        category: TextEffectCategory::Classic,
        kind: TextEffectStyleKind::NeonGreen,
        is_pro: false,
        commercial_free: true,
        keywords: "classic mint teal outline subtitle",
        fill_rgba: [232, 255, 246, 255],
        secondary_rgba: [38, 214, 162, 255],
        outline_rgba: [16, 78, 62, 255],
        glow_rgba: [62, 232, 178, 185],
    },
    // --- NEW (f_053) ---
    TextEffectSpec {
        id: "new_flame_splash",
        name: "Flame Splash",
        category: TextEffectCategory::New,
        kind: TextEffectStyleKind::LimeSplash,
        is_pro: true,
        commercial_free: true,
        keywords: "new flame yellow green splash comic graffiti",
        fill_rgba: [255, 216, 48, 255],
        secondary_rgba: [72, 224, 62, 255],
        outline_rgba: [24, 28, 22, 255],
        glow_rgba: [255, 168, 28, 210],
    },
    TextEffectSpec {
        id: "new_cyber_violet",
        name: "Cyber Violet",
        category: TextEffectCategory::New,
        kind: TextEffectStyleKind::CyberViolet,
        is_pro: true,
        commercial_free: true,
        keywords: "new purple violet glow electric future",
        fill_rgba: [124, 86, 255, 255],
        secondary_rgba: [212, 92, 255, 255],
        outline_rgba: [242, 236, 255, 255],
        glow_rgba: [148, 92, 255, 235],
    },
    TextEffectSpec {
        id: "new_sunset_ember",
        name: "Sunset Ember",
        category: TextEffectCategory::New,
        kind: TextEffectStyleKind::FireGlow,
        is_pro: true,
        commercial_free: true,
        keywords: "new sunset amber fire dark bold",
        fill_rgba: [28, 14, 10, 255],
        secondary_rgba: [255, 134, 24, 255],
        outline_rgba: [255, 184, 52, 255],
        glow_rgba: [255, 108, 18, 235],
    },
    TextEffectSpec {
        id: "new_solar_gold",
        name: "Solar Bloom",
        category: TextEffectCategory::New,
        kind: TextEffectStyleKind::SparkleGold,
        is_pro: false,
        commercial_free: true,
        keywords: "new solar warm yellow white halo burst",
        fill_rgba: [255, 250, 224, 255],
        secondary_rgba: [255, 198, 42, 255],
        outline_rgba: [232, 134, 24, 255],
        glow_rgba: [255, 214, 82, 245],
    },
    TextEffectSpec {
        id: "new_glacier_violet",
        name: "Aurora Violet",
        category: TextEffectCategory::New,
        kind: TextEffectStyleKind::CyberViolet,
        is_pro: true,
        commercial_free: false,
        keywords: "new ice violet gradient cool glow",
        fill_rgba: [224, 240, 255, 255],
        secondary_rgba: [142, 104, 255, 255],
        outline_rgba: [52, 38, 118, 255],
        glow_rgba: [148, 128, 255, 225],
    },
    TextEffectSpec {
        id: "new_acid_pop",
        name: "Acid Pop",
        category: TextEffectCategory::New,
        kind: TextEffectStyleKind::AcidLime,
        is_pro: false,
        commercial_free: true,
        keywords: "new lime chartreuse highlight youth vlog",
        fill_rgba: [212, 255, 64, 255],
        secondary_rgba: [52, 214, 96, 255],
        outline_rgba: [16, 48, 24, 255],
        glow_rgba: [178, 255, 72, 210],
    },
    // --- Hits (f_061, f_065) ---
    TextEffectSpec {
        id: "hits_copper_bevel",
        name: "Copper Bevel",
        category: TextEffectCategory::Hits,
        kind: TextEffectStyleKind::BronzeBevel,
        is_pro: false,
        commercial_free: true,
        keywords: "hits copper bronze metal bevel dark",
        fill_rgba: [232, 152, 108, 255],
        secondary_rgba: [132, 68, 38, 255],
        outline_rgba: [255, 212, 178, 255],
        glow_rgba: [198, 112, 68, 185],
    },
    TextEffectSpec {
        id: "hits_monochrome_ink",
        name: "Monochrome Ink",
        category: TextEffectCategory::Hits,
        kind: TextEffectStyleKind::GoldWhiteOutline,
        is_pro: false,
        commercial_free: true,
        keywords: "hits black white grunge sketch street",
        fill_rgba: [248, 248, 252, 255],
        secondary_rgba: [142, 146, 156, 255],
        outline_rgba: [18, 18, 22, 255],
        glow_rgba: [218, 222, 232, 175],
    },
    TextEffectSpec {
        id: "hits_acid_toxic",
        name: "Toxic Slime",
        category: TextEffectCategory::Hits,
        kind: TextEffectStyleKind::AcidLime,
        is_pro: false,
        commercial_free: true,
        keywords: "hits neon green cyber punk toxic acid",
        fill_rgba: [78, 255, 38, 255],
        secondary_rgba: [22, 138, 26, 255],
        outline_rgba: [12, 18, 14, 255],
        glow_rgba: [78, 255, 38, 245],
    },
    TextEffectSpec {
        id: "hits_sakura_pop",
        name: "Sakura Bloom",
        category: TextEffectCategory::Hits,
        kind: TextEffectStyleKind::PastelGlow,
        is_pro: false,
        commercial_free: true,
        keywords: "hits pink pastel magenta flower aesthetic",
        fill_rgba: [255, 118, 164, 255],
        secondary_rgba: [255, 244, 248, 255],
        outline_rgba: [255, 250, 252, 255],
        glow_rgba: [255, 132, 186, 230],
    },
    TextEffectSpec {
        id: "hits_aqua_berry",
        name: "Aqua Berry",
        category: TextEffectCategory::Hits,
        kind: TextEffectStyleKind::NeonChrome,
        is_pro: false,
        commercial_free: true,
        keywords: "hits aqua coral dual rim neon pop",
        fill_rgba: [232, 242, 255, 255],
        secondary_rgba: [255, 86, 132, 255],
        outline_rgba: [52, 214, 242, 255],
        glow_rgba: [255, 96, 148, 215],
    },
    TextEffectSpec {
        id: "hits_obsidian_ember",
        name: "Obsidian Ember",
        category: TextEffectCategory::Hits,
        kind: TextEffectStyleKind::FireGlow,
        is_pro: true,
        commercial_free: false,
        keywords: "hits black magma lava orange glow bold",
        fill_rgba: [32, 22, 18, 255],
        secondary_rgba: [255, 108, 32, 255],
        outline_rgba: [255, 148, 56, 255],
        glow_rgba: [255, 92, 24, 230],
    },
];

/// Filters `TEXT_EFFECT_PRESETS` by category, free-text query, and Commercial license flag.
#[must_use]
pub fn text_effects_matching(
    category: Option<TextEffectCategory>,
    query: &str,
    commercial_only: bool,
) -> Vec<(usize, &'static TextEffectSpec)> {
    let q = query.trim().to_ascii_lowercase();
    TEXT_EFFECT_PRESETS
        .iter()
        .enumerate()
        .filter(|(_, spec)| category.map_or(true, |cat| spec.category == cat))
        .filter(|(_, spec)| !commercial_only || spec.commercial_free)
        .filter(|(_, spec)| {
            q.is_empty()
                || spec.name.to_ascii_lowercase().contains(&q)
                || spec.keywords.to_ascii_lowercase().contains(&q)
                || spec.category.label().to_ascii_lowercase().contains(&q)
        })
        .collect()
}

/// CapCut 10.0 `Animation` Inspector subtabs (`In | Out | Loop`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextAnimationKind {
    In,
    Out,
    Loop,
}

impl TextAnimationKind {
    pub const ALL: &[Self] = &[Self::In, Self::Out, Self::Loop];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::In => "In",
            Self::Out => "Out",
            Self::Loop => "Loop",
        }
    }
}

/// Visual & motion archetype shared across `In | Out | Loop` cards and live Player evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextAnimationMotion {
    SprayParticle,
    SmokeReveal,
    SqueezeFocus,
    Typewriter,
    TypewriterCursor,
    ZoomPop,
    SlideLeft,
    SlideRight,
    SlideUp,
    SlideDown,
    SlantedOpen,
    SpaceFlip,
    WaveMotion,
    Glitch,
    RadarPulse,
    Bounce,
    StarFlow,
    FlickerGlow,
    FireBurn,
    ScanlineWarp,
    LiquidDrop,
    HeartBurst,
    SwingTilt,
    FloatDrift,
    OrbitSpin,
}

/// Card thumbnail visual scene style used to rasterize CapCut 10.0 `Animation` posters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextAnimationCardVisual {
    PhantomSmoke,
    SoakedIn,
    ThunderSmoke,
    GlitchBlock,
    GradualReveal,
    FractureWave,
    CrossGlitter,
    Typewriter,
    FireSpark,
    NeonGlow,
    WaveSweep,
    OrbitSpin,
    ClassicMotion,
}

impl TextAnimationCardVisual {
    pub const ALL: [Self; 13] = [
        Self::PhantomSmoke,
        Self::SoakedIn,
        Self::ThunderSmoke,
        Self::GlitchBlock,
        Self::GradualReveal,
        Self::FractureWave,
        Self::CrossGlitter,
        Self::Typewriter,
        Self::FireSpark,
        Self::NeonGlow,
        Self::WaveSweep,
        Self::OrbitSpin,
        Self::ClassicMotion,
    ];
}

/// Declarative definition for one CapCut 10.0 `Animation` (`In` / `Out` / `Loop`) preset card.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextAnimationSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: TextAnimationKind,
    pub motion: TextAnimationMotion,
    pub is_pro: bool,
    pub commercial_free: bool,
    pub keywords: &'static str,
    pub accent_rgba: [u8; 4],
    pub default_duration_secs: f32,
}

impl TextAnimationSpec {
    /// Resolves the raster card composition style for this animation preset.
    #[must_use]
    pub fn card_visual(&self) -> TextAnimationCardVisual {
        match self.id {
            "in_phantom_smoke" => TextAnimationCardVisual::PhantomSmoke,
            "in_soaked_in" => TextAnimationCardVisual::SoakedIn,
            "in_thunder_smoke" | "out_smoke_dissolve" => TextAnimationCardVisual::ThunderSmoke,
            "in_glitch_block" => TextAnimationCardVisual::GlitchBlock,
            "in_gradual_reveal" | "out_fade_out" => TextAnimationCardVisual::GradualReveal,
            "in_fracture_wave" | "out_wave_out" => TextAnimationCardVisual::FractureWave,
            "in_cross_glitter" | "out_spark_spray" | "loop_sparkle_drift" => {
                TextAnimationCardVisual::CrossGlitter
            }
            _ => match self.motion {
                TextAnimationMotion::Typewriter | TextAnimationMotion::TypewriterCursor => {
                    TextAnimationCardVisual::Typewriter
                }
                TextAnimationMotion::FireBurn | TextAnimationMotion::SprayParticle => {
                    TextAnimationCardVisual::FireSpark
                }
                TextAnimationMotion::FlickerGlow | TextAnimationMotion::RadarPulse => {
                    TextAnimationCardVisual::NeonGlow
                }
                TextAnimationMotion::WaveMotion | TextAnimationMotion::StarFlow => {
                    TextAnimationCardVisual::WaveSweep
                }
                TextAnimationMotion::OrbitSpin | TextAnimationMotion::SpaceFlip => {
                    TextAnimationCardVisual::OrbitSpin
                }
                TextAnimationMotion::SmokeReveal => TextAnimationCardVisual::PhantomSmoke,
                TextAnimationMotion::Glitch => TextAnimationCardVisual::GlitchBlock,
                TextAnimationMotion::SqueezeFocus
                | TextAnimationMotion::ZoomPop
                | TextAnimationMotion::SlideLeft
                | TextAnimationMotion::SlideRight
                | TextAnimationMotion::SlideUp
                | TextAnimationMotion::SlideDown
                | TextAnimationMotion::SlantedOpen
                | TextAnimationMotion::Bounce
                | TextAnimationMotion::ScanlineWarp
                | TextAnimationMotion::LiquidDrop
                | TextAnimationMotion::HeartBurst
                | TextAnimationMotion::SwingTilt
                | TextAnimationMotion::FloatDrift => TextAnimationCardVisual::ClassicMotion,
            },
        }
    }
}

/// Catalog of CapCut 10.0 `Animation` presets across `In`, `Out`, and `Loop` subtabs.
pub const TEXT_ANIMATION_PRESETS: &[TextAnimationSpec] = &[
    // --- CapCut 10.0 `In` Row 1 & Row 2 hero presets ---
    TextAnimationSpec {
        id: "in_phantom_smoke",
        name: "Phantom Smoke",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::SmokeReveal,
        is_pro: true,
        commercial_free: false,
        keywords: "phantom smoke mist ghost vapor reveal in",
        accent_rgba: [212, 222, 236, 255],
        default_duration_secs: 0.9,
    },
    TextAnimationSpec {
        id: "in_soaked_in",
        name: "Soaked In",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::FlickerGlow,
        is_pro: true,
        commercial_free: false,
        keywords: "soaked in ink soft bleed darken entrance",
        accent_rgba: [232, 236, 244, 255],
        default_duration_secs: 0.8,
    },
    TextAnimationSpec {
        id: "in_thunder_smoke",
        name: "Thunder Smoke",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::SmokeReveal,
        is_pro: true,
        commercial_free: false,
        keywords: "thunder smoke purple mist storm dark in",
        accent_rgba: [184, 96, 255, 255],
        default_duration_secs: 0.9,
    },
    TextAnimationSpec {
        id: "in_glitch_block",
        name: "Glitch Block",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::Glitch,
        is_pro: true,
        commercial_free: false,
        keywords: "glitch block shear bars slice static in",
        accent_rgba: [164, 212, 244, 255],
        default_duration_secs: 0.6,
    },
    TextAnimationSpec {
        id: "in_gradual_reveal",
        name: "Gradual Reveal",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::SmokeReveal,
        is_pro: false,
        commercial_free: true,
        keywords: "gradual reveal smooth wipe fade reveal clean",
        accent_rgba: [232, 236, 242, 255],
        default_duration_secs: 0.7,
    },
    TextAnimationSpec {
        id: "in_fracture_wave",
        name: "Fracture Wave",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::WaveMotion,
        is_pro: false,
        commercial_free: true,
        keywords: "fracture wave diagonal light sweep ripple",
        accent_rgba: [224, 232, 248, 255],
        default_duration_secs: 0.8,
    },
    TextAnimationSpec {
        id: "in_cross_glitter",
        name: "Cross Glitter",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::SprayParticle,
        is_pro: true,
        commercial_free: false,
        keywords: "cross glitter sparkle dust particles star in",
        accent_rgba: [240, 244, 252, 255],
        default_duration_secs: 0.8,
    },
    // --- `In` Animations Part 1 (f_001..f_008) ---
    TextAnimationSpec {
        id: "in_spray_sunlight",
        name: "Spray Sunlight",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::SprayParticle,
        is_pro: true,
        commercial_free: false,
        keywords: "spray sunlight gold particles shimmer reveal in",
        accent_rgba: [255, 206, 68, 255],
        default_duration_secs: 0.8,
    },
    TextAnimationSpec {
        id: "in_squeeze_focus",
        name: "Squeeze Focus",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::SqueezeFocus,
        is_pro: true,
        commercial_free: true,
        keywords: "squeeze focus zoom snap cyan sharpness in",
        accent_rgba: [82, 224, 248, 255],
        default_duration_secs: 0.5,
    },
    TextAnimationSpec {
        id: "in_fade_in",
        name: "Fade In",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::SmokeReveal,
        is_pro: false,
        commercial_free: true,
        keywords: "fade in smooth opacity dissolve clean subtitle",
        accent_rgba: [224, 228, 236, 255],
        default_duration_secs: 0.5,
    },
    TextAnimationSpec {
        id: "in_typewriter",
        name: "Typewriter",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::Typewriter,
        is_pro: false,
        commercial_free: true,
        keywords: "typewriter cursor type letter by letter typing",
        accent_rgba: [255, 255, 255, 255],
        default_duration_secs: 1.0,
    },
    TextAnimationSpec {
        id: "in_neon_typing",
        name: "Neon Typing",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::TypewriterCursor,
        is_pro: false,
        commercial_free: true,
        keywords: "neon typing typewriter yellow cursor glow",
        accent_rgba: [255, 232, 68, 255],
        default_duration_secs: 0.9,
    },
    TextAnimationSpec {
        id: "in_minions_hello",
        name: "Minions Hello",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::Bounce,
        is_pro: true,
        commercial_free: false,
        keywords: "minions hello pop playful yellow jump",
        accent_rgba: [255, 214, 48, 255],
        default_duration_secs: 0.7,
    },
    TextAnimationSpec {
        id: "in_8bit_title",
        name: "8bit Title",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::Glitch,
        is_pro: true,
        commercial_free: true,
        keywords: "8bit retro pixel arcade game step",
        accent_rgba: [198, 212, 232, 255],
        default_duration_secs: 0.6,
    },
    TextAnimationSpec {
        id: "in_pink_poof",
        name: "Pink Poof",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::SprayParticle,
        is_pro: true,
        commercial_free: true,
        keywords: "pink poof puff cloud burst cute",
        accent_rgba: [255, 92, 198, 255],
        default_duration_secs: 0.7,
    },
    TextAnimationSpec {
        id: "in_dramatic_in",
        name: "Dramatic In",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::ZoomPop,
        is_pro: false,
        commercial_free: true,
        keywords: "dramatic in scale tilt bold slam",
        accent_rgba: [248, 248, 252, 255],
        default_duration_secs: 0.6,
    },
    TextAnimationSpec {
        id: "in_slanted_open",
        name: "Slanted Open",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::SlantedOpen,
        is_pro: true,
        commercial_free: true,
        keywords: "slanted open neon lime slash wipe",
        accent_rgba: [152, 248, 72, 255],
        default_duration_secs: 0.6,
    },
    TextAnimationSpec {
        id: "in_space_flip",
        name: "Space Flip",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::SpaceFlip,
        is_pro: true,
        commercial_free: true,
        keywords: "space flip 3d rotate perspective tumble",
        accent_rgba: [152, 196, 255, 255],
        default_duration_secs: 0.7,
    },
    TextAnimationSpec {
        id: "in_blue_wave",
        name: "Blue Wave",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::WaveMotion,
        is_pro: false,
        commercial_free: true,
        keywords: "blue wave ocean ripple letter wave",
        accent_rgba: [62, 152, 255, 255],
        default_duration_secs: 0.8,
    },
    TextAnimationSpec {
        id: "in_glitch_uncut",
        name: "Glitch Uncut",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::Glitch,
        is_pro: false,
        commercial_free: true,
        keywords: "glitch uncut rgb vhs static cyber",
        accent_rgba: [82, 248, 232, 255],
        default_duration_secs: 0.5,
    },
    TextAnimationSpec {
        id: "in_radar_pulse",
        name: "Radar Pulse",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::RadarPulse,
        is_pro: false,
        commercial_free: true,
        keywords: "radar pulse warm ring sonar echo",
        accent_rgba: [255, 168, 92, 255],
        default_duration_secs: 0.7,
    },
    TextAnimationSpec {
        id: "in_surprise_in",
        name: "Surprise In",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::ZoomPop,
        is_pro: false,
        commercial_free: true,
        keywords: "surprise in red comic burst pop",
        accent_rgba: [255, 72, 82, 255],
        default_duration_secs: 0.5,
    },
    TextAnimationSpec {
        id: "in_italic_bounce",
        name: "Italic Bounce",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::Bounce,
        is_pro: true,
        commercial_free: true,
        keywords: "italic bounce spring hop skew",
        accent_rgba: [242, 244, 248, 255],
        default_duration_secs: 0.6,
    },
    TextAnimationSpec {
        id: "in_star_flow_in",
        name: "Star Flow-In",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::StarFlow,
        is_pro: true,
        commercial_free: true,
        keywords: "star flow ribbon sweep sparkle trace",
        accent_rgba: [188, 172, 255, 255],
        default_duration_secs: 0.8,
    },
    // --- `In` Animations Part 2 (f_009..f_021) ---
    TextAnimationSpec {
        id: "in_closeup_pump",
        name: "Closeup Pump",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::ZoomPop,
        is_pro: true,
        commercial_free: false,
        keywords: "closeup pump zoom scale punch letter",
        accent_rgba: [255, 212, 86, 255],
        default_duration_secs: 0.6,
    },
    TextAnimationSpec {
        id: "in_flicker_slide",
        name: "Flicker Slide",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::FlickerGlow,
        is_pro: false,
        commercial_free: true,
        keywords: "flicker slide shimmer blink slide",
        accent_rgba: [224, 232, 248, 255],
        default_duration_secs: 0.6,
    },
    TextAnimationSpec {
        id: "in_fiery_script",
        name: "Fiery Script",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::FireBurn,
        is_pro: true,
        commercial_free: true,
        keywords: "fiery flame burn script amber in",
        accent_rgba: [255, 118, 32, 255],
        default_duration_secs: 0.8,
    },
    TextAnimationSpec {
        id: "in_warp_scan_in",
        name: "Warp Scan-In",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::ScanlineWarp,
        is_pro: false,
        commercial_free: true,
        keywords: "warp scan laser cyan slice tech",
        accent_rgba: [78, 224, 248, 255],
        default_duration_secs: 0.7,
    },
    TextAnimationSpec {
        id: "in_neon_cackle",
        name: "Neon Cackle",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::FlickerGlow,
        is_pro: true,
        commercial_free: false,
        keywords: "neon cackle purple magenta electric",
        accent_rgba: [212, 82, 255, 255],
        default_duration_secs: 0.7,
    },
    TextAnimationSpec {
        id: "in_scale_up",
        name: "Scale Up",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::ZoomPop,
        is_pro: true,
        commercial_free: true,
        keywords: "scale up grow zoom clean entrance",
        accent_rgba: [232, 236, 244, 255],
        default_duration_secs: 0.5,
    },
    TextAnimationSpec {
        id: "in_spark_trail",
        name: "Spark Trail",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::SprayParticle,
        is_pro: true,
        commercial_free: false,
        keywords: "spark trail gold dust streak in",
        accent_rgba: [255, 206, 92, 255],
        default_duration_secs: 0.8,
    },
    TextAnimationSpec {
        id: "in_liquid_strands",
        name: "Liquid Strands",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::LiquidDrop,
        is_pro: true,
        commercial_free: true,
        keywords: "liquid strands drip melt fluid reveal",
        accent_rgba: [255, 118, 72, 255],
        default_duration_secs: 0.7,
    },
    TextAnimationSpec {
        id: "in_funny_pop_in",
        name: "Funny Pop-In",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::Bounce,
        is_pro: true,
        commercial_free: true,
        keywords: "funny pop in playful bounce spring",
        accent_rgba: [92, 232, 248, 255],
        default_duration_secs: 0.6,
    },
    TextAnimationSpec {
        id: "in_haunted_wind",
        name: "Haunted Wind",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::SmokeReveal,
        is_pro: true,
        commercial_free: false,
        keywords: "haunted wind ghostly drift smoke dissolve",
        accent_rgba: [188, 196, 212, 255],
        default_duration_secs: 0.9,
    },
    TextAnimationSpec {
        id: "in_graffiti_spray",
        name: "Graffiti Spray",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::SprayParticle,
        is_pro: false,
        commercial_free: true,
        keywords: "graffiti spray aerosol paint street",
        accent_rgba: [255, 192, 58, 255],
        default_duration_secs: 0.7,
    },
    TextAnimationSpec {
        id: "in_left_slide_in",
        name: "Left Slide-In",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::SlideLeft,
        is_pro: false,
        commercial_free: true,
        keywords: "left slide in directional push wipe",
        accent_rgba: [244, 246, 250, 255],
        default_duration_secs: 0.5,
    },
    TextAnimationSpec {
        id: "in_neon_drop_in",
        name: "Neon Drop-In",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::SlideDown,
        is_pro: false,
        commercial_free: true,
        keywords: "neon drop in fall top gravity",
        accent_rgba: [148, 178, 255, 255],
        default_duration_secs: 0.6,
    },
    TextAnimationSpec {
        id: "in_cinema_flare",
        name: "Cinema Flare",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::ScanlineWarp,
        is_pro: false,
        commercial_free: true,
        keywords: "cinema flare lens sweep film title",
        accent_rgba: [228, 232, 242, 255],
        default_duration_secs: 0.9,
    },
    TextAnimationSpec {
        id: "in_voltage_shot",
        name: "Voltage Shot",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::Glitch,
        is_pro: true,
        commercial_free: false,
        keywords: "voltage shot electric zap flash",
        accent_rgba: [128, 212, 255, 255],
        default_duration_secs: 0.5,
    },
    TextAnimationSpec {
        id: "in_heart_hoop_in",
        name: "Heart Hoop-In",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::HeartBurst,
        is_pro: true,
        commercial_free: true,
        keywords: "heart hoop romantic valentines pink confetti",
        accent_rgba: [255, 68, 108, 255],
        default_duration_secs: 0.8,
    },
    TextAnimationSpec {
        id: "in_wave_glow",
        name: "Wave Glow",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::WaveMotion,
        is_pro: true,
        commercial_free: true,
        keywords: "wave glow gold warm ripple letter",
        accent_rgba: [255, 224, 92, 255],
        default_duration_secs: 0.8,
    },
    TextAnimationSpec {
        id: "in_blurred_motion",
        name: "Blurred Motion",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::SlideRight,
        is_pro: true,
        commercial_free: true,
        keywords: "blurred motion streak speed entrance",
        accent_rgba: [212, 218, 228, 255],
        default_duration_secs: 0.6,
    },
    TextAnimationSpec {
        id: "in_wispy_soul",
        name: "Wispy Soul",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::SmokeReveal,
        is_pro: true,
        commercial_free: false,
        keywords: "wispy soul ghost trail soft reveal",
        accent_rgba: [232, 238, 248, 255],
        default_duration_secs: 0.8,
    },
    TextAnimationSpec {
        id: "in_love_pointer",
        name: "Love Pointer",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::HeartBurst,
        is_pro: true,
        commercial_free: true,
        keywords: "love pointer cute heart arrow ink",
        accent_rgba: [255, 78, 128, 255],
        default_duration_secs: 0.7,
    },
    TextAnimationSpec {
        id: "in_glitter_unfurl",
        name: "Glitter Unfurl",
        kind: TextAnimationKind::In,
        motion: TextAnimationMotion::SprayParticle,
        is_pro: true,
        commercial_free: false,
        keywords: "glitter unfurl gold sparkle shimmer sweep",
        accent_rgba: [255, 214, 112, 255],
        default_duration_secs: 0.9,
    },
    // --- `Out` Animations (16 exit presets) ---
    TextAnimationSpec {
        id: "out_fade_out",
        name: "Fade Out",
        kind: TextAnimationKind::Out,
        motion: TextAnimationMotion::SmokeReveal,
        is_pro: false,
        commercial_free: true,
        keywords: "fade out dissolve smooth clean exit",
        accent_rgba: [224, 228, 236, 255],
        default_duration_secs: 0.5,
    },
    TextAnimationSpec {
        id: "out_typewriter_erase",
        name: "Typewriter Out",
        kind: TextAnimationKind::Out,
        motion: TextAnimationMotion::TypewriterCursor,
        is_pro: false,
        commercial_free: true,
        keywords: "typewriter out backspace erase exit",
        accent_rgba: [255, 255, 255, 255],
        default_duration_secs: 0.8,
    },
    TextAnimationSpec {
        id: "out_zoom_out",
        name: "Zoom Out",
        kind: TextAnimationKind::Out,
        motion: TextAnimationMotion::ZoomPop,
        is_pro: false,
        commercial_free: true,
        keywords: "zoom out shrink snap exit",
        accent_rgba: [152, 212, 255, 255],
        default_duration_secs: 0.5,
    },
    TextAnimationSpec {
        id: "out_slide_left",
        name: "Slide Left",
        kind: TextAnimationKind::Out,
        motion: TextAnimationMotion::SlideLeft,
        is_pro: false,
        commercial_free: true,
        keywords: "slide left push wipe exit",
        accent_rgba: [240, 242, 248, 255],
        default_duration_secs: 0.5,
    },
    TextAnimationSpec {
        id: "out_slide_right",
        name: "Slide Right",
        kind: TextAnimationKind::Out,
        motion: TextAnimationMotion::SlideRight,
        is_pro: false,
        commercial_free: true,
        keywords: "slide right push exit",
        accent_rgba: [240, 242, 248, 255],
        default_duration_secs: 0.5,
    },
    TextAnimationSpec {
        id: "out_slide_up",
        name: "Slide Up",
        kind: TextAnimationKind::Out,
        motion: TextAnimationMotion::SlideUp,
        is_pro: false,
        commercial_free: true,
        keywords: "slide up lift exit",
        accent_rgba: [204, 224, 255, 255],
        default_duration_secs: 0.5,
    },
    TextAnimationSpec {
        id: "out_slide_down",
        name: "Slide Down",
        kind: TextAnimationKind::Out,
        motion: TextAnimationMotion::SlideDown,
        is_pro: false,
        commercial_free: true,
        keywords: "slide down drop exit",
        accent_rgba: [204, 224, 255, 255],
        default_duration_secs: 0.5,
    },
    TextAnimationSpec {
        id: "out_glitch_out",
        name: "Glitch Out",
        kind: TextAnimationKind::Out,
        motion: TextAnimationMotion::Glitch,
        is_pro: true,
        commercial_free: true,
        keywords: "glitch out rgb static distortion exit",
        accent_rgba: [82, 248, 232, 255],
        default_duration_secs: 0.5,
    },
    TextAnimationSpec {
        id: "out_smoke_dissolve",
        name: "Smoke Dissolve",
        kind: TextAnimationKind::Out,
        motion: TextAnimationMotion::SmokeReveal,
        is_pro: true,
        commercial_free: false,
        keywords: "smoke dissolve blur scatter exit",
        accent_rgba: [188, 138, 255, 255],
        default_duration_secs: 0.8,
    },
    TextAnimationSpec {
        id: "out_space_flip",
        name: "Space Flip Out",
        kind: TextAnimationKind::Out,
        motion: TextAnimationMotion::SpaceFlip,
        is_pro: true,
        commercial_free: true,
        keywords: "space flip out spin tumble exit",
        accent_rgba: [152, 196, 255, 255],
        default_duration_secs: 0.7,
    },
    TextAnimationSpec {
        id: "out_bounce_out",
        name: "Bounce Out",
        kind: TextAnimationKind::Out,
        motion: TextAnimationMotion::Bounce,
        is_pro: false,
        commercial_free: true,
        keywords: "bounce out elastic hop exit",
        accent_rgba: [255, 212, 86, 255],
        default_duration_secs: 0.6,
    },
    TextAnimationSpec {
        id: "out_neon_flicker",
        name: "Neon Flicker Out",
        kind: TextAnimationKind::Out,
        motion: TextAnimationMotion::FlickerGlow,
        is_pro: true,
        commercial_free: false,
        keywords: "neon flicker fade bulb out exit",
        accent_rgba: [255, 86, 214, 255],
        default_duration_secs: 0.6,
    },
    TextAnimationSpec {
        id: "out_fire_ash",
        name: "Fire Ash Out",
        kind: TextAnimationKind::Out,
        motion: TextAnimationMotion::FireBurn,
        is_pro: true,
        commercial_free: false,
        keywords: "fire ash ember burn disappear exit",
        accent_rgba: [255, 118, 32, 255],
        default_duration_secs: 0.8,
    },
    TextAnimationSpec {
        id: "out_spark_spray",
        name: "Spark Spray Out",
        kind: TextAnimationKind::Out,
        motion: TextAnimationMotion::SprayParticle,
        is_pro: true,
        commercial_free: true,
        keywords: "spark spray particle gold shatter exit",
        accent_rgba: [255, 206, 68, 255],
        default_duration_secs: 0.7,
    },
    TextAnimationSpec {
        id: "out_scanline_out",
        name: "Scanline Out",
        kind: TextAnimationKind::Out,
        motion: TextAnimationMotion::ScanlineWarp,
        is_pro: false,
        commercial_free: true,
        keywords: "scanline out slice laser swipe exit",
        accent_rgba: [78, 224, 248, 255],
        default_duration_secs: 0.6,
    },
    TextAnimationSpec {
        id: "out_wave_out",
        name: "Wave Fade Out",
        kind: TextAnimationKind::Out,
        motion: TextAnimationMotion::WaveMotion,
        is_pro: true,
        commercial_free: true,
        keywords: "wave fade out ripple sink exit",
        accent_rgba: [78, 168, 255, 255],
        default_duration_secs: 0.7,
    },
    // --- `Loop` Animations (16 continuous presets) ---
    TextAnimationSpec {
        id: "loop_swing",
        name: "Swing",
        kind: TextAnimationKind::Loop,
        motion: TextAnimationMotion::SwingTilt,
        is_pro: false,
        commercial_free: true,
        keywords: "swing tilt pendulum rock loop",
        accent_rgba: [242, 244, 250, 255],
        default_duration_secs: 0.9,
    },
    TextAnimationSpec {
        id: "loop_wave",
        name: "Wave",
        kind: TextAnimationKind::Loop,
        motion: TextAnimationMotion::WaveMotion,
        is_pro: false,
        commercial_free: true,
        keywords: "wave ripple surf float loop",
        accent_rgba: [72, 188, 255, 255],
        default_duration_secs: 0.9,
    },
    TextAnimationSpec {
        id: "loop_float",
        name: "Float",
        kind: TextAnimationKind::Loop,
        motion: TextAnimationMotion::FloatDrift,
        is_pro: false,
        commercial_free: true,
        keywords: "float hover bob levitate loop",
        accent_rgba: [188, 232, 255, 255],
        default_duration_secs: 1.2,
    },
    TextAnimationSpec {
        id: "loop_pulse",
        name: "Pulse",
        kind: TextAnimationKind::Loop,
        motion: TextAnimationMotion::RadarPulse,
        is_pro: false,
        commercial_free: true,
        keywords: "pulse scale throb beat loop",
        accent_rgba: [255, 168, 92, 255],
        default_duration_secs: 0.8,
    },
    TextAnimationSpec {
        id: "loop_heartbeat",
        name: "Heartbeat",
        kind: TextAnimationKind::Loop,
        motion: TextAnimationMotion::HeartBurst,
        is_pro: false,
        commercial_free: true,
        keywords: "heartbeat double beat love pulse loop",
        accent_rgba: [255, 78, 128, 255],
        default_duration_secs: 0.9,
    },
    TextAnimationSpec {
        id: "loop_bounce",
        name: "Bounce",
        kind: TextAnimationKind::Loop,
        motion: TextAnimationMotion::Bounce,
        is_pro: false,
        commercial_free: true,
        keywords: "bounce jump hop playful loop",
        accent_rgba: [255, 214, 64, 255],
        default_duration_secs: 0.7,
    },
    TextAnimationSpec {
        id: "loop_glitch_jitter",
        name: "Glitch Jitter",
        kind: TextAnimationKind::Loop,
        motion: TextAnimationMotion::Glitch,
        is_pro: true,
        commercial_free: true,
        keywords: "glitch jitter vibrate cyber loop",
        accent_rgba: [82, 248, 232, 255],
        default_duration_secs: 0.5,
    },
    TextAnimationSpec {
        id: "loop_neon_blink",
        name: "Neon Blink",
        kind: TextAnimationKind::Loop,
        motion: TextAnimationMotion::FlickerGlow,
        is_pro: true,
        commercial_free: false,
        keywords: "neon blink flash flicker sign loop",
        accent_rgba: [248, 86, 214, 255],
        default_duration_secs: 0.6,
    },
    TextAnimationSpec {
        id: "loop_type_cursor",
        name: "Cursor Blink",
        kind: TextAnimationKind::Loop,
        motion: TextAnimationMotion::TypewriterCursor,
        is_pro: false,
        commercial_free: true,
        keywords: "cursor blink typewriter terminal loop",
        accent_rgba: [255, 255, 255, 255],
        default_duration_secs: 0.7,
    },
    TextAnimationSpec {
        id: "loop_orbit_spin",
        name: "Spin Orbit",
        kind: TextAnimationKind::Loop,
        motion: TextAnimationMotion::OrbitSpin,
        is_pro: true,
        commercial_free: true,
        keywords: "orbit spin rotate circle loop",
        accent_rgba: [152, 196, 255, 255],
        default_duration_secs: 1.5,
    },
    TextAnimationSpec {
        id: "loop_fire_shimmer",
        name: "Fire Shimmer",
        kind: TextAnimationKind::Loop,
        motion: TextAnimationMotion::FireBurn,
        is_pro: true,
        commercial_free: false,
        keywords: "fire shimmer flame glow loop",
        accent_rgba: [255, 118, 32, 255],
        default_duration_secs: 0.8,
    },
    TextAnimationSpec {
        id: "loop_sparkle_drift",
        name: "Sparkle Drift",
        kind: TextAnimationKind::Loop,
        motion: TextAnimationMotion::SprayParticle,
        is_pro: true,
        commercial_free: false,
        keywords: "sparkle drift glitter twinkle loop",
        accent_rgba: [255, 214, 92, 255],
        default_duration_secs: 1.0,
    },
    TextAnimationSpec {
        id: "loop_radar_echo",
        name: "Sonar Echo",
        kind: TextAnimationKind::Loop,
        motion: TextAnimationMotion::RadarPulse,
        is_pro: true,
        commercial_free: true,
        keywords: "sonar echo radar ping scale loop",
        accent_rgba: [92, 224, 248, 255],
        default_duration_secs: 1.1,
    },
    TextAnimationSpec {
        id: "loop_heart_glimmer",
        name: "Heart Glimmer",
        kind: TextAnimationKind::Loop,
        motion: TextAnimationMotion::HeartBurst,
        is_pro: true,
        commercial_free: true,
        keywords: "heart glimmer love romantic beat loop",
        accent_rgba: [255, 68, 128, 255],
        default_duration_secs: 1.0,
    },
    TextAnimationSpec {
        id: "loop_scanline_shimmer",
        name: "Scan Shimmer",
        kind: TextAnimationKind::Loop,
        motion: TextAnimationMotion::ScanlineWarp,
        is_pro: false,
        commercial_free: true,
        keywords: "scanline shimmer swipe glint loop",
        accent_rgba: [128, 240, 255, 255],
        default_duration_secs: 1.0,
    },
    TextAnimationSpec {
        id: "loop_smoke_hover",
        name: "Ghost Breath",
        kind: TextAnimationKind::Loop,
        motion: TextAnimationMotion::SmokeReveal,
        is_pro: false,
        commercial_free: true,
        keywords: "ghost breath fade mist breathing loop",
        accent_rgba: [212, 218, 232, 255],
        default_duration_secs: 1.4,
    },
];

/// Filters `TEXT_ANIMATION_PRESETS` by `In | Out | Loop`, search query, and Commercial license flag.
#[must_use]
pub fn text_animations_matching(
    kind: TextAnimationKind,
    query: &str,
    commercial_only: bool,
) -> Vec<(usize, &'static TextAnimationSpec)> {
    let q = query.trim().to_ascii_lowercase();
    TEXT_ANIMATION_PRESETS
        .iter()
        .enumerate()
        .filter(|(_, spec)| spec.kind == kind)
        .filter(|(_, spec)| !commercial_only || spec.commercial_free)
        .filter(|(_, spec)| {
            q.is_empty()
                || spec.name.to_ascii_lowercase().contains(&q)
                || spec.keywords.to_ascii_lowercase().contains(&q)
        })
        .collect()
}

/// Resolves a `TextAnimationSpec` by its stable string `id`.
#[must_use]
pub fn find_text_animation(id: &str) -> Option<&'static TextAnimationSpec> {
    TEXT_ANIMATION_PRESETS.iter().find(|s| s.id == id)
}

/// Evaluated per-frame animation transform & reveal state for a caption/text clip at `playhead_secs`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextAnimationFrame {
    pub alpha_mul: f32,
    pub offset_norm: [f32; 2],
    pub scale_mul: f32,
    pub rotation_delta_deg: f32,
    pub visible_char_frac: f32,
    pub show_typewriter_cursor: bool,
}

impl Default for TextAnimationFrame {
    fn default() -> Self {
        Self {
            alpha_mul: 1.0,
            offset_norm: [0.0, 0.0],
            scale_mul: 1.0,
            rotation_delta_deg: 0.0,
            visible_char_frac: 1.0,
            show_typewriter_cursor: false,
        }
    }
}

/// Returns sticker-compatible `In` / `Out` / `Loop` animation presets (excluding text-only
/// character typewriter reveals so every Sticker Animation card produces visible visual motion).
#[must_use]
pub fn sticker_animations_matching(
    kind: TextAnimationKind,
    query: &str,
) -> Vec<(usize, &'static TextAnimationSpec)> {
    text_animations_matching(kind, query, false)
        .into_iter()
        .filter(|(_, spec)| {
            !matches!(
                spec.motion,
                TextAnimationMotion::Typewriter | TextAnimationMotion::TypewriterCursor
            )
        })
        .collect()
}

/// Evaluates CapCut `10.2.0.4372` Sticker `In`, `Out`, and `Loop` animations at `playhead_secs`
/// inside `[start_secs, end_secs]`.
#[must_use]
pub fn evaluate_sticker_animation(
    start_secs: f64,
    end_secs: f64,
    playhead_secs: f64,
    spec: &ClipStickerSpec,
) -> TextAnimationFrame {
    let mut frame = TextAnimationFrame::default();
    if !spec.has_animation() {
        return frame;
    }
    let clip_len = (end_secs - start_secs).max(0.05);
    let t = (playhead_secs - start_secs).clamp(0.0, clip_len);

    let in_spec = spec.in_anim_id.as_deref().and_then(find_text_animation);
    let out_spec = spec.out_anim_id.as_deref().and_then(find_text_animation);
    let loop_spec = spec.loop_anim_id.as_deref().and_then(find_text_animation);

    let in_dur = in_spec.map_or(0.0, |_| {
        f64::from(spec.animation_duration(TextAnimationKind::In))
            .clamp(0.05, (clip_len * 0.9).max(0.05))
    });
    let out_dur = out_spec.map_or(0.0, |_| {
        f64::from(spec.animation_duration(TextAnimationKind::Out))
            .clamp(0.05, (clip_len - in_dur * 0.5).max(0.05))
    });

    if let Some(in_s) = in_spec
        && t < in_dur
    {
        let p = (t / in_dur).clamp(0.0, 1.0) as f32;
        apply_endpoint_motion(in_s.motion, p, &mut frame);
    }

    let out_start = (clip_len - out_dur).max(0.0);
    if let Some(out_s) = out_spec
        && t > out_start
    {
        let rem = ((clip_len - t) / out_dur.max(1e-4)).clamp(0.0, 1.0) as f32;
        let mut out_frame = TextAnimationFrame::default();
        apply_endpoint_motion(out_s.motion, rem, &mut out_frame);
        frame.alpha_mul = (frame.alpha_mul * out_frame.alpha_mul).clamp(0.0, 1.0);
        frame.offset_norm[0] -= out_frame.offset_norm[0];
        frame.offset_norm[1] += out_frame.offset_norm[1];
        frame.scale_mul *= out_frame.scale_mul;
        frame.rotation_delta_deg -= out_frame.rotation_delta_deg;
    }

    if let Some(loop_s) = loop_spec {
        let speed = f64::from(spec.animation_duration(TextAnimationKind::Loop)).clamp(0.1, 5.0);
        let phase = ((t / speed).fract() as f32) * std::f32::consts::TAU;
        apply_loop_motion(loop_s.motion, phase, &mut frame);
    }

    frame
}

/// Evaluates `In`, `Out`, and `Loop` text animations cleanly at `playhead_secs` inside `[start_secs, end_secs]`.
#[must_use]
pub fn evaluate_text_animation(
    start_secs: f64,
    end_secs: f64,
    playhead_secs: f64,
    style: &CaptionStyle,
) -> TextAnimationFrame {
    let mut frame = TextAnimationFrame::default();
    let clip_len = (end_secs - start_secs).max(0.05);
    let t = (playhead_secs - start_secs).clamp(0.0, clip_len);

    let in_spec = style.in_anim_id.as_deref().and_then(find_text_animation);
    let out_spec = style.out_anim_id.as_deref().and_then(find_text_animation);
    let loop_spec = style.loop_anim_id.as_deref().and_then(find_text_animation);

    let in_dur = in_spec.map_or(0.0, |_| {
        (style.in_anim_duration_secs as f64).clamp(0.05, (clip_len * 0.9).max(0.05))
    });
    let out_dur = out_spec.map_or(0.0, |_| {
        (style.out_anim_duration_secs as f64).clamp(0.05, (clip_len - in_dur * 0.5).max(0.05))
    });

    if let Some(spec) = in_spec
        && t < in_dur
    {
        let p = (t / in_dur).clamp(0.0, 1.0) as f32;
        apply_endpoint_motion(spec.motion, p, &mut frame);
    }

    let out_start = (clip_len - out_dur).max(0.0);
    if let Some(spec) = out_spec
        && t > out_start
    {
        let rem = ((clip_len - t) / out_dur.max(1e-4)).clamp(0.0, 1.0) as f32;
        let mut out_frame = TextAnimationFrame::default();
        apply_endpoint_motion(spec.motion, rem, &mut out_frame);
        frame.alpha_mul = (frame.alpha_mul * out_frame.alpha_mul).clamp(0.0, 1.0);
        frame.offset_norm[0] -= out_frame.offset_norm[0];
        frame.offset_norm[1] += out_frame.offset_norm[1];
        frame.scale_mul *= out_frame.scale_mul;
        frame.rotation_delta_deg -= out_frame.rotation_delta_deg;
        frame.visible_char_frac = frame.visible_char_frac.min(out_frame.visible_char_frac);
        frame.show_typewriter_cursor |= out_frame.show_typewriter_cursor;
    }

    if let Some(spec) = loop_spec {
        let speed = (style.loop_anim_speed_secs as f64).clamp(0.1, 5.0);
        let phase = ((t / speed).fract() as f32) * std::f32::consts::TAU;
        apply_loop_motion(spec.motion, phase, &mut frame);
    }

    frame
}

fn ease_out_cubic(p: f32) -> f32 {
    let inv = 1.0 - p.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

fn ease_out_back(p: f32) -> f32 {
    let t = p.clamp(0.0, 1.0) - 1.0;
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * t * t * t + c1 * t * t
}

fn apply_endpoint_motion(motion: TextAnimationMotion, p: f32, frame: &mut TextAnimationFrame) {
    let e = ease_out_cubic(p);
    match motion {
        TextAnimationMotion::Typewriter => {
            frame.visible_char_frac = p.clamp(0.0, 1.0);
            frame.show_typewriter_cursor = true;
        }
        TextAnimationMotion::TypewriterCursor => {
            frame.visible_char_frac = p.clamp(0.0, 1.0);
            frame.show_typewriter_cursor = ((p * 8.0) as i32) % 2 == 0;
        }
        TextAnimationMotion::SmokeReveal => {
            frame.alpha_mul *= e;
            frame.scale_mul *= 1.08 - 0.08 * e;
        }
        TextAnimationMotion::SqueezeFocus => {
            frame.alpha_mul *= e;
            frame.scale_mul *= 1.65 - 0.65 * e;
        }
        TextAnimationMotion::ZoomPop => {
            frame.alpha_mul *= (p * 1.6).min(1.0);
            frame.scale_mul *= 0.35 + 0.65 * ease_out_back(p);
        }
        TextAnimationMotion::Bounce => {
            frame.alpha_mul *= (p * 1.8).min(1.0);
            frame.offset_norm[1] -= (1.0 - e) * 0.14 * (p * std::f32::consts::PI * 2.5).cos().abs();
            frame.scale_mul *= 0.55 + 0.45 * ease_out_back(p);
        }
        TextAnimationMotion::SlideLeft => {
            frame.alpha_mul *= e;
            frame.offset_norm[0] -= (1.0 - e) * 0.28;
        }
        TextAnimationMotion::SlideRight => {
            frame.alpha_mul *= e;
            frame.offset_norm[0] += (1.0 - e) * 0.28;
        }
        TextAnimationMotion::SlideUp => {
            frame.alpha_mul *= e;
            frame.offset_norm[1] += (1.0 - e) * 0.18;
        }
        TextAnimationMotion::SlideDown | TextAnimationMotion::LiquidDrop => {
            frame.alpha_mul *= e;
            frame.offset_norm[1] -= (1.0 - e) * 0.18;
        }
        TextAnimationMotion::SlantedOpen => {
            frame.alpha_mul *= e;
            frame.offset_norm[0] -= (1.0 - e) * 0.16;
            frame.rotation_delta_deg -= (1.0 - e) * 14.0;
        }
        TextAnimationMotion::SpaceFlip | TextAnimationMotion::OrbitSpin => {
            frame.alpha_mul *= e;
            frame.scale_mul *= 0.5 + 0.5 * e;
            frame.rotation_delta_deg += (1.0 - e) * 90.0;
        }
        TextAnimationMotion::WaveMotion | TextAnimationMotion::FloatDrift => {
            frame.alpha_mul *= e;
            frame.offset_norm[1] += (1.0 - e) * (p * std::f32::consts::TAU).sin() * 0.08;
        }
        TextAnimationMotion::Glitch => {
            frame.alpha_mul *= if p < 0.12 { 0.25 } else { 1.0 };
            let step = ((p * 18.0) as i32) % 3 - 1;
            frame.offset_norm[0] += (step as f32) * (1.0 - p) * 0.035;
        }
        TextAnimationMotion::RadarPulse => {
            frame.alpha_mul *= e;
            frame.scale_mul *= 0.8 + 0.2 * ease_out_back(p) + (p * std::f32::consts::TAU).sin() * 0.06 * (1.0 - p);
        }
        TextAnimationMotion::FlickerGlow => {
            let blink = (((p * 12.0).sin() * 0.5 + 0.5) * (1.0 - p)) + p;
            frame.alpha_mul *= blink.clamp(0.15, 1.0);
        }
        TextAnimationMotion::SwingTilt => {
            frame.alpha_mul *= e;
            frame.rotation_delta_deg += (1.0 - e) * 18.0 * (p * 9.0).sin();
        }
        TextAnimationMotion::SprayParticle | TextAnimationMotion::StarFlow => {
            frame.alpha_mul *= e;
            frame.scale_mul *= 0.86 + 0.14 * ease_out_back(p);
            frame.offset_norm[1] += (1.0 - e) * 0.04;
        }
        TextAnimationMotion::FireBurn
        | TextAnimationMotion::ScanlineWarp
        | TextAnimationMotion::HeartBurst => {
            frame.alpha_mul *= e;
            frame.scale_mul *= 0.78 + 0.22 * e;
            frame.offset_norm[1] += (1.0 - e) * 0.06;
        }
    }
}

fn apply_loop_motion(motion: TextAnimationMotion, phase: f32, frame: &mut TextAnimationFrame) {
    let s = phase.sin();
    let c = phase.cos();
    match motion {
        TextAnimationMotion::SwingTilt => {
            frame.rotation_delta_deg += s * 8.5;
        }
        TextAnimationMotion::WaveMotion => {
            frame.offset_norm[1] += s * 0.025;
            frame.rotation_delta_deg += c * 3.0;
        }
        TextAnimationMotion::FloatDrift => {
            frame.offset_norm[1] += s * 0.032;
            frame.offset_norm[0] += (phase * 0.5).cos() * 0.012;
        }
        TextAnimationMotion::RadarPulse | TextAnimationMotion::HeartBurst => {
            frame.scale_mul *= 1.0 + 0.10 * s.abs();
        }
        TextAnimationMotion::Bounce => {
            frame.offset_norm[1] -= s.abs() * 0.045;
        }
        TextAnimationMotion::Glitch => {
            if s > 0.78 {
                frame.offset_norm[0] += c * 0.022;
                frame.offset_norm[1] += s * 0.012;
            }
        }
        TextAnimationMotion::FlickerGlow | TextAnimationMotion::SmokeReveal => {
            frame.alpha_mul *= (0.45 + 0.55 * (0.5 + 0.5 * s)).clamp(0.2, 1.0);
        }
        TextAnimationMotion::Typewriter | TextAnimationMotion::TypewriterCursor => {
            frame.show_typewriter_cursor = s >= 0.0;
        }
        TextAnimationMotion::OrbitSpin | TextAnimationMotion::SpaceFlip => {
            frame.offset_norm[0] += c * 0.03;
            frame.offset_norm[1] += s * 0.03;
        }
        _ => {
            frame.scale_mul *= 1.0 + 0.06 * s;
            frame.alpha_mul *= (0.78 + 0.22 * c).clamp(0.3, 1.0);
        }
    }
}

/// Slices `text` progressively by UTF-8 character count (`0.0..=1.0`) for Typewriter animations.
#[must_use]
pub fn slice_chars_by_fraction(text: &str, frac: f32, show_cursor: bool) -> String {
    let f = frac.clamp(0.0, 1.0);
    if f >= 0.999 && !show_cursor {
        return text.to_owned();
    }
    let total_chars = text.chars().count();
    let keep = ((total_chars as f32) * f).round() as usize;
    let mut out: String = text.chars().take(keep.min(total_chars)).collect();
    if show_cursor && f < 0.999 {
        out.push('|');
    }
    out
}

/// Evaluates interpolated `(pos_offset_norm, scale_mul)` from `Motion tracking` keyframes at `playhead_secs`.
#[must_use]
pub fn evaluate_text_motion_tracking(style: &CaptionStyle, playhead_secs: f64) -> ([f32; 2], f32) {
    if !style.tracking_enabled
        || style.tracking_mode == TextTrackingMode::None
        || !style.tracking_applied
        || style.tracking_keyframes.is_empty()
    {
        return ([0.0, 0.0], 1.0);
    }
    let kfs = &style.tracking_keyframes;
    let resolve_scale = |s: f32| if style.tracking_scale_enabled { s.clamp(0.4, 2.5) } else { 1.0 };
    if playhead_secs <= kfs[0].time_secs || kfs.len() == 1 {
        let off = if style.tracking_distance_enabled {
            kfs[0].pos_offset_norm
        } else {
            [kfs[0].pos_offset_norm[0] * 0.5, kfs[0].pos_offset_norm[1] * 0.5]
        };
        return (off, resolve_scale(kfs[0].scale_mul));
    }
    let last = kfs.len() - 1;
    if playhead_secs >= kfs[last].time_secs {
        let off = if style.tracking_distance_enabled {
            kfs[last].pos_offset_norm
        } else {
            [kfs[last].pos_offset_norm[0] * 0.5, kfs[last].pos_offset_norm[1] * 0.5]
        };
        return (off, resolve_scale(kfs[last].scale_mul));
    }
    let hi = kfs.partition_point(|k| k.time_secs <= playhead_secs).min(last);
    let lo = hi.saturating_sub(1);
    let a = kfs[lo];
    let b = kfs[hi];
    let dt = (b.time_secs - a.time_secs).max(1e-6);
    let frac = ((playhead_secs - a.time_secs) / dt).clamp(0.0, 1.0) as f32;
    let dx = a.pos_offset_norm[0] + (b.pos_offset_norm[0] - a.pos_offset_norm[0]) * frac;
    let dy = a.pos_offset_norm[1] + (b.pos_offset_norm[1] - a.pos_offset_norm[1]) * frac;
    let sc = a.scale_mul + (b.scale_mul - a.scale_mul) * frac;
    let off = if style.tracking_distance_enabled {
        [dx, dy]
    } else {
        [dx * 0.5, dy * 0.5]
    };
    (off, resolve_scale(sc))
}

/// Converts grayscale video frames + target ROI into relative `TextMotionTrackKeyframe`s by
/// reusing `video_basic_ops::track_template_sequence_luma`.
#[must_use]
pub fn compute_text_tracking_keyframes_from_luma(
    frames: &[Vec<u8>],
    w: usize,
    h: usize,
    start_secs: f64,
    fps: f64,
    anchor_index: usize,
    roi_norm: [f32; 4],
    direction: TextTrackingDirection,
) -> Vec<TextMotionTrackKeyframe> {
    if frames.is_empty() || fps <= 0.0 {
        return Vec::new();
    }
    let anchor = anchor_index.min(frames.len() - 1);
    let mut indexed_centers: Vec<(usize, (f32, f32))> = Vec::with_capacity(frames.len());

    if matches!(direction, TextTrackingDirection::Forward | TextTrackingDirection::Both) {
        let slice = &frames[anchor..];
        let centers = crate::video_basic_ops::track_template_sequence_luma(slice, w, h, roi_norm);
        for (i, c) in centers.into_iter().enumerate() {
            indexed_centers.push((anchor + i, c));
        }
    }
    if matches!(direction, TextTrackingDirection::Backward | TextTrackingDirection::Both)
        && anchor > 0
    {
        let mut rev_slice: Vec<Vec<u8>> = frames[..=anchor].iter().rev().cloned().collect();
        let centers =
            crate::video_basic_ops::track_template_sequence_luma(&rev_slice, w, h, roi_norm);
        rev_slice.clear();
        for (i, c) in centers.into_iter().enumerate() {
            let orig_idx = anchor - i;
            if !(direction == TextTrackingDirection::Both && orig_idx == anchor) {
                indexed_centers.push((orig_idx, c));
            }
        }
    } else if direction == TextTrackingDirection::Backward {
        indexed_centers.push((anchor, (roi_norm[0], roi_norm[1])));
    }

    indexed_centers.sort_by_key(|(idx, _)| *idx);
    indexed_centers
        .into_iter()
        .map(|(idx, (cx, cy))| TextMotionTrackKeyframe {
            time_secs: start_secs + (idx as f64) / fps,
            pos_offset_norm: [(cx - roi_norm[0]).clamp(-0.6, 0.6), (cy - roi_norm[1]).clamp(-0.6, 0.6)],
            scale_mul: 1.0,
        })
        .collect()
}

/// Declarative definition for one CapCut 10.0 `Text > Basic > Preset style` card (`0..22`),
/// extracted directly from `VECreator.dll` (`ic_font_update_two_cc_001..022.png`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextPresetStyleSpec {
    pub label: &'static str,
    pub fill_rgba: [u8; 4],
    /// `(stroke_rgba, thickness_0_100)`
    pub stroke_rgba: Option<([u8; 4], f32)>,
    /// `(background_rgba, opacity_0_100)`
    pub background_rgba: Option<([u8; 4], f32)>,
    /// `(glow_rgba, intensity_0_100, range_0_100)`
    pub glow_rgba: Option<([u8; 4], f32, f32)>,
    /// `(shadow_rgba, opacity_0_100, blur_0_100, distance_0_100, angle_deg)`
    pub shadow_rgba: Option<([u8; 4], f32, f32, f32, f32)>,
    /// Card surface tint inside Inspector thumbnail grid (`LVColor.Fill_Background_Level5` = `#3B3B3B`,
    /// or alpha-composited background fill for background presets).
    pub card_bg_rgba: [u8; 4],
}

/// All 22 non-empty CapCut 10.0 `Preset style` cards after the clear (`⊘`) card (matching the
/// 4-row 7-column gallery in CapCut's `Text > Basic > Preset style` inspector section,
/// `VECreator.dll` `0x18045a440..0x18045b570`).
pub const TEXT_PRESET_STYLES: &[TextPresetStyleSpec] = &[
    // Row 1 (cards 1..=6 after clear `⊘`)
    TextPresetStyleSpec {
        label: "White word black edge",
        fill_rgba: [0xFF, 0xFF, 0xFF, 0xFF],
        stroke_rgba: Some(([0x00, 0x00, 0x00, 0xFF], 30.0)),
        background_rgba: None,
        glow_rgba: None,
        shadow_rgba: None,
        card_bg_rgba: [0x3B, 0x3B, 0x3B, 0xFF],
    },
    TextPresetStyleSpec {
        label: "Black letters and white edges",
        fill_rgba: [0x00, 0x00, 0x00, 0xFF],
        stroke_rgba: Some(([0xFF, 0xFF, 0xFF, 0xFF], 30.0)),
        background_rgba: None,
        glow_rgba: None,
        shadow_rgba: None,
        card_bg_rgba: [0x3B, 0x3B, 0x3B, 0xFF],
    },
    TextPresetStyleSpec {
        label: "Black Shadow of White",
        fill_rgba: [0xFF, 0xFF, 0xFF, 0xFF],
        stroke_rgba: None,
        background_rgba: None,
        glow_rgba: None,
        shadow_rgba: Some(([0x00, 0x00, 0x00, 0xFF], 65.0, 0.0, 8.0, -45.0)),
        card_bg_rgba: [0x3B, 0x3B, 0x3B, 0xFF],
    },
    TextPresetStyleSpec {
        label: "Black fuzzy shadows in white",
        fill_rgba: [0xFF, 0xFF, 0xFF, 0xFF],
        stroke_rgba: None,
        background_rgba: None,
        glow_rgba: None,
        shadow_rgba: Some(([0x00, 0x00, 0x00, 0xFF], 100.0, 50.0, 0.0, 0.0)),
        card_bg_rgba: [0x3B, 0x3B, 0x3B, 0xFF],
    },
    TextPresetStyleSpec {
        label: "Yellow black edge",
        fill_rgba: [0xF0, 0xFF, 0x00, 0xFF],
        stroke_rgba: Some(([0x00, 0x00, 0x00, 0xFF], 30.0)),
        background_rgba: None,
        glow_rgba: None,
        shadow_rgba: None,
        card_bg_rgba: [0x3B, 0x3B, 0x3B, 0xFF],
    },
    TextPresetStyleSpec {
        label: "Red letters and white edges",
        fill_rgba: [0xEC, 0x1D, 0x1D, 0xFF],
        stroke_rgba: Some(([0xFF, 0xFF, 0xFF, 0xFF], 30.0)),
        background_rgba: None,
        glow_rgba: None,
        shadow_rgba: None,
        card_bg_rgba: [0x3B, 0x3B, 0x3B, 0xFF],
    },
    // Row 2 (cards 7..=13)
    TextPresetStyleSpec {
        label: "Orange word white edge",
        fill_rgba: [0xFF, 0x80, 0x00, 0xFF],
        stroke_rgba: Some(([0xFF, 0xFF, 0xFF, 0xFF], 30.0)),
        background_rgba: None,
        glow_rgba: None,
        shadow_rgba: None,
        card_bg_rgba: [0x3B, 0x3B, 0x3B, 0xFF],
    },
    TextPresetStyleSpec {
        label: "Blue word white edge",
        fill_rgba: [0x00, 0x8E, 0xFF, 0xFF],
        stroke_rgba: Some(([0xFF, 0xFF, 0xFF, 0xFF], 30.0)),
        background_rgba: None,
        glow_rgba: None,
        shadow_rgba: None,
        card_bg_rgba: [0x3B, 0x3B, 0x3B, 0xFF],
    },
    TextPresetStyleSpec {
        label: "Green black edge",
        fill_rgba: [0x00, 0xFF, 0x18, 0xFF],
        stroke_rgba: Some(([0x00, 0x00, 0x00, 0xFF], 30.0)),
        background_rgba: None,
        glow_rgba: None,
        shadow_rgba: None,
        card_bg_rgba: [0x3B, 0x3B, 0x3B, 0xFF],
    },
    TextPresetStyleSpec {
        label: "Black letters and white translucent bottom",
        fill_rgba: [0x00, 0x00, 0x00, 0xFF],
        stroke_rgba: None,
        background_rgba: Some(([0xFF, 0xFF, 0xFF, 0xFF], 50.0)),
        glow_rgba: None,
        shadow_rgba: None,
        card_bg_rgba: [0x9D, 0x9D, 0x9D, 0xFF],
    },
    TextPresetStyleSpec {
        label: "White letter white translucent bottom",
        fill_rgba: [0xFF, 0xFF, 0xFF, 0xFF],
        stroke_rgba: None,
        background_rgba: Some(([0xFF, 0xFF, 0xFF, 0xFF], 50.0)),
        glow_rgba: None,
        shadow_rgba: None,
        card_bg_rgba: [0x9D, 0x9D, 0x9D, 0xFF],
    },
    TextPresetStyleSpec {
        label: "Black letter yellow bottom",
        fill_rgba: [0x00, 0x00, 0x00, 0xFF],
        stroke_rgba: None,
        background_rgba: Some(([0xFF, 0xDC, 0x00, 0xFF], 100.0)),
        glow_rgba: None,
        shadow_rgba: None,
        card_bg_rgba: [0xFF, 0xDC, 0x00, 0xFF],
    },
    TextPresetStyleSpec {
        label: "White-shaped purple background",
        fill_rgba: [0xFF, 0xFF, 0xFF, 0xFF],
        stroke_rgba: None,
        background_rgba: Some(([0x81, 0x00, 0xFF, 0xFF], 100.0)),
        glow_rgba: None,
        shadow_rgba: None,
        card_bg_rgba: [0x81, 0x00, 0xFF, 0xFF],
    },
    // Row 3 (cards 14..=20)
    TextPresetStyleSpec {
        label: "Purple letters white background",
        fill_rgba: [0x81, 0x00, 0xFF, 0xFF],
        stroke_rgba: None,
        background_rgba: Some(([0xFF, 0xFF, 0xFF, 0xFF], 100.0)),
        glow_rgba: None,
        shadow_rgba: None,
        card_bg_rgba: [0xFF, 0xFF, 0xFF, 0xFF],
    },
    TextPresetStyleSpec {
        label: "Black letters on white",
        fill_rgba: [0x00, 0x00, 0x00, 0xFF],
        stroke_rgba: None,
        background_rgba: Some(([0xFF, 0xFF, 0xFF, 0xFF], 100.0)),
        glow_rgba: None,
        shadow_rgba: None,
        card_bg_rgba: [0xFF, 0xFF, 0xFF, 0xFF],
    },
    TextPresetStyleSpec {
        label: "White black background",
        fill_rgba: [0xFF, 0xFF, 0xFF, 0xFF],
        stroke_rgba: None,
        background_rgba: Some(([0x00, 0x00, 0x00, 0xFF], 100.0)),
        glow_rgba: None,
        shadow_rgba: None,
        card_bg_rgba: [0x00, 0x00, 0x00, 0xFF],
    },
    TextPresetStyleSpec {
        label: "Green word black background",
        fill_rgba: [0x00, 0xFF, 0x18, 0xFF],
        stroke_rgba: None,
        background_rgba: Some(([0x00, 0x00, 0x00, 0xFF], 100.0)),
        glow_rgba: None,
        shadow_rgba: None,
        card_bg_rgba: [0x00, 0x00, 0x00, 0xFF],
    },
    TextPresetStyleSpec {
        label: "Black letter green shadow",
        fill_rgba: [0x00, 0x00, 0x00, 0xFF],
        stroke_rgba: None,
        background_rgba: None,
        glow_rgba: None,
        shadow_rgba: Some(([0x00, 0xFF, 0x18, 0xFF], 100.0, 0.0, 8.0, -45.0)),
        card_bg_rgba: [0x3B, 0x3B, 0x3B, 0xFF],
    },
    TextPresetStyleSpec {
        label: "Dark yellow characters dark red shadow",
        fill_rgba: [0xF4, 0xC7, 0x0F, 0xFF],
        stroke_rgba: None,
        background_rgba: None,
        glow_rgba: None,
        shadow_rgba: Some(([0xB6, 0x1B, 0x1C, 0xFF], 100.0, 0.0, 8.0, -45.0)),
        card_bg_rgba: [0x3B, 0x3B, 0x3B, 0xFF],
    },
    TextPresetStyleSpec {
        label: "White letters red glow",
        fill_rgba: [0xFF, 0xFF, 0xFF, 0xFF],
        stroke_rgba: None,
        background_rgba: None,
        glow_rgba: Some(([0xFF, 0x08, 0x55, 0xFF], 40.0, 45.0)),
        shadow_rgba: None,
        card_bg_rgba: [0x3B, 0x3B, 0x3B, 0xFF],
    },
    // Row 4 (cards 21..=22)
    TextPresetStyleSpec {
        label: "White word yellow glow",
        fill_rgba: [0xFF, 0xFF, 0xFF, 0xFF],
        stroke_rgba: None,
        background_rgba: None,
        glow_rgba: Some(([0xFF, 0xDC, 0x00, 0xFF], 40.0, 45.0)),
        shadow_rgba: None,
        card_bg_rgba: [0x3B, 0x3B, 0x3B, 0xFF],
    },
    TextPresetStyleSpec {
        label: "White word green glow",
        fill_rgba: [0xFF, 0xFF, 0xFF, 0xFF],
        stroke_rgba: None,
        background_rgba: None,
        glow_rgba: Some(([0x00, 0xE2, 0x00, 0xFF], 40.0, 45.0)),
        shadow_rgba: None,
        card_bg_rgba: [0x3B, 0x3B, 0x3B, 0xFF],
    },
];

/// CapCut 10.0 `Text > Tracking` mode card selection (`None` | `Motion tracking`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TextTrackingMode {
    #[default]
    None,
    MotionTracking,
}

/// CapCut 10.0 `Motion tracking` direction selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TextTrackingDirection {
    #[default]
    Both,
    Forward,
    Backward,
}

impl TextTrackingDirection {
    pub const ALL: &[Self] = &[Self::Forward, Self::Backward, Self::Both];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Forward => "Forward",
            Self::Backward => "Backward",
            Self::Both => "Both",
        }
    }
}

/// Sampled target-lock motion tracking keyframe attached to a Text/Caption overlay clip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextMotionTrackKeyframe {
    pub time_secs: f64,
    pub pos_offset_norm: [f32; 2],
    pub scale_mul: f32,
}

/// Minimum uniform scale factor for Player caption transform (`EditControl.qml` corner dots).
pub const CAPTION_SCALE_MIN: f32 = 0.2;
/// Maximum uniform scale factor for Player caption transform (`EditControl.qml` corner dots).
pub const CAPTION_SCALE_MAX: f32 = 5.0;
/// Minimum explicit caption wrap width relative to Player canvas width (`leftHandle`/`rightHandle`).
pub const CAPTION_FIXED_WIDTH_MIN_NORM: f32 = 0.08;
/// Maximum explicit caption wrap width relative to Player canvas width (`leftHandle`/`rightHandle`).
pub const CAPTION_FIXED_WIDTH_MAX_NORM: f32 = 1.80;

/// CapCut 10.0 `TextFramePanel.qml` `FrameWrappingType` (`Square` uniform plate vs `Wrap` per-line plate).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CaptionBackgroundWrapMode {
    #[default]
    Square,
    Wrap,
}

/// CapCut 10.0 `TextGlowPanel.qml` `lightStyle` (`Rays` volumetric light rays with X/Y angle vs `Halo` soft bloom).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CaptionGlowStyle {
    #[default]
    Rays,
    Halo,
}

/// CapCut 10.0 `Captions > Text > Basic` & `Text > Basic` styling state.
#[derive(Debug, Clone, PartialEq)]
pub struct CaptionStyle {
    pub apply_to_all: bool,
    pub font_family: String,
    pub font_size: f32,
    pub bold: bool,
    pub underline: bool,
    pub italic: bool,
    pub case_mode: CaptionCaseMode,
    /// Primary text fill color (`[R, G, B, A]`, default opaque white `#FFFFFF`).
    pub color_rgba: [u8; 4],
    /// Keyframed primary text fill color stops (`KFTypeTextColor`, sorted by clip-local seconds).
    pub color_keyframes: Vec<crate::text_basic_ops::TextColorKeyframe>,
    /// Extra horizontal glyph tracking (`Character` spacing in UI units, default `0.0`).
    pub char_spacing: f32,
    /// Extra vertical line spacing (`Line` spacing in UI units, default `0.0`).
    pub line_spacing: f32,
    /// Text block alignment (`Left`, `Center`, `Right`, `VerticalLeft`, `VerticalCenter`, `VerticalRight`).
    pub alignment: CaptionTextAlignment,
    /// Selected index into `TEXT_PRESET_STYLES` (`None` = clear `⊘`).
    pub preset_style_index: Option<usize>,
    /// Selected index into `TEXT_BUBBLE_PRESETS` or live CapCut Bubble catalog (`None` = clear `⊘`).
    pub bubble_style_index: Option<usize>,
    /// Optional CapCut Desktop 10.0 `Text > Bubble` resource ID (e.g. `"7446994129516596485"`).
    pub bubble_asset_id: Option<String>,
    /// Selected index into `TEXT_EFFECT_PRESETS` or live CapCut Effects catalog (`None` = clear `⊘`).
    pub text_effect_index: Option<usize>,
    /// Optional CapCut Desktop 10.0 `Text > Effects` resource ID (e.g. `"7551385749896039741"`).
    pub text_effect_asset_id: Option<String>,
    /// Selected `In` animation ID (`None` = None `⊘`) + entrance duration (`0.1..=5.0s`).
    pub in_anim_id: Option<String>,
    pub in_anim_duration_secs: f32,
    /// Selected `Out` animation ID (`None` = None `⊘`) + exit duration (`0.1..=5.0s`).
    pub out_anim_id: Option<String>,
    pub out_anim_duration_secs: f32,
    /// Selected `Loop` animation ID (`None` = None `⊘`) + cycle duration (`0.1..=5.0s`).
    pub loop_anim_id: Option<String>,
    pub loop_anim_speed_secs: f32,
    /// Normalized offset `(dx, dy)` relative to player frame size for interactive Player drag.
    pub pos_offset_norm: [f32; 2],
    /// Uniform visual scale factor (`1.0` = 100%, modified by Player corner dots `dotRT`/`dotLB`/`dotRB`).
    pub scale: f32,
    /// When true, Scale X/Y move together (`Transform > Uniform scale` cyan toggle).
    pub uniform_scale: bool,
    /// Independent horizontal scale multiplier used when `uniform_scale` is false (`1.0` = 100%).
    pub scale_x: f32,
    /// Independent vertical scale multiplier used when `uniform_scale` is false (`1.0` = 100%).
    pub scale_y: f32,
    /// Optional explicit wrap-box width relative to player frame width (at `scale == 1.0`),
    /// set when dragging CapCut's left/right vertical white pill handles (`fixedWidthUndo`).
    pub fixed_width_norm: Option<f32>,
    pub rotation_deg: f32,
    /// `Blend` section enable toggle (`[✓] Blend`).
    pub blend_enabled: bool,
    /// Global overlay opacity (`0.0..=100.0`, default `100.0`).
    pub opacity: f32,
    /// `Stroke` section enable toggle + parameters.
    pub stroke_enabled: bool,
    pub stroke_color_rgba: [u8; 4],
    pub stroke_thickness: f32,
    /// `Background` section enable toggle + plate geometry parameters (`TextFramePanel.qml`).
    pub background_enabled: bool,
    pub background_wrap_mode: CaptionBackgroundWrapMode,
    pub background_color_rgba: [u8; 4],
    pub background_opacity: f32,
    pub background_radius: f32,
    pub background_padding_w: f32,
    pub background_padding_h: f32,
    pub background_offset_y: f32,
    pub background_offset_x: f32,
    /// `Glow` section enable toggle + style & halo/rays parameters (`TextGlowPanel.qml`).
    pub glow_enabled: bool,
    pub glow_style: CaptionGlowStyle,
    pub glow_color_rgba: [u8; 4],
    pub glow_intensity: f32,
    pub glow_range: f32,
    pub glow_offset_y: f32,
    pub glow_offset_x: f32,
    /// `Shadow` section enable toggle + drop-shadow parameters.
    pub shadow_enabled: bool,
    pub shadow_color_rgba: [u8; 4],
    pub shadow_opacity: f32,
    pub shadow_blur: f32,
    pub shadow_distance: f32,
    pub shadow_angle_deg: f32,
    /// `Curve` section enable toggle + arc curvature (`-100.0..=100.0`).
    pub curve_enabled: bool,
    pub curve_strength: f32,
    /// `Text > Tracking` tab state (`None` | `Motion tracking`, target ROI, tracked keyframes).
    pub tracking_enabled: bool,
    pub tracking_mode: TextTrackingMode,
    pub tracking_direction: TextTrackingDirection,
    pub tracking_scale_enabled: bool,
    pub tracking_distance_enabled: bool,
    pub tracking_roi: [f32; 4],
    pub tracking_applied: bool,
    pub tracking_keyframes: Vec<TextMotionTrackKeyframe>,
    /// `Text to speech` selected voice ID, optional custom cloned voice ID, and generated audio clip ID.
    pub tts_voice_id: Option<String>,
    pub tts_custom_voice_id: Option<String>,
    pub tts_audio_clip_id: Option<u64>,
    /// `Text > AI avatars` presenter selection, crop frame, background, and applied flag.
    pub ai_avatar_id: Option<String>,
    pub ai_avatar_custom_id: Option<String>,
    pub ai_avatar_frame: AiAvatarFrameMode,
    pub ai_avatar_bg: AiAvatarBackground,
    pub ai_avatar_applied: bool,
}

impl Default for CaptionStyle {
    fn default() -> Self {
        Self {
            apply_to_all: true,
            font_family: "System".to_owned(),
            font_size: 10.0,
            bold: false,
            underline: false,
            italic: false,
            case_mode: CaptionCaseMode::Original,
            color_rgba: [255, 255, 255, 255],
            color_keyframes: Vec::new(),
            char_spacing: 0.0,
            line_spacing: 0.0,
            alignment: CaptionTextAlignment::Center,
            preset_style_index: None,
            bubble_style_index: None,
            bubble_asset_id: None,
            text_effect_index: None,
            text_effect_asset_id: None,
            in_anim_id: None,
            in_anim_duration_secs: 0.5,
            out_anim_id: None,
            out_anim_duration_secs: 0.5,
            loop_anim_id: None,
            loop_anim_speed_secs: 0.8,
            pos_offset_norm: [0.0, 0.0],
            scale: 1.0,
            uniform_scale: true,
            scale_x: 1.0,
            scale_y: 1.0,
            fixed_width_norm: None,
            rotation_deg: 0.0,
            blend_enabled: true,
            opacity: 100.0,
            stroke_enabled: false,
            stroke_color_rgba: [0, 0, 0, 255],
            stroke_thickness: 40.0,
            background_enabled: false,
            background_wrap_mode: CaptionBackgroundWrapMode::Square,
            background_color_rgba: [0, 0, 0, 255],
            background_opacity: 100.0,
            background_radius: 0.0,
            background_padding_w: 14.0,
            background_padding_h: 14.0,
            background_offset_y: 50.0,
            background_offset_x: 50.0,
            glow_enabled: false,
            glow_style: CaptionGlowStyle::Rays,
            glow_color_rgba: [255, 255, 255, 255],
            glow_intensity: 30.0,
            glow_range: 20.0,
            glow_offset_y: 0.0,
            glow_offset_x: 0.0,
            shadow_enabled: false,
            shadow_color_rgba: [0, 0, 0, 255],
            shadow_opacity: 90.0,
            shadow_blur: 15.0,
            shadow_distance: 5.0,
            shadow_angle_deg: -45.0,
            curve_enabled: false,
            curve_strength: 72.0,
            tracking_enabled: true,
            tracking_mode: TextTrackingMode::None,
            tracking_direction: TextTrackingDirection::Both,
            tracking_scale_enabled: true,
            tracking_distance_enabled: true,
            tracking_roi: [0.5, 0.45, 0.24, 0.28],
            tracking_applied: false,
            tracking_keyframes: Vec::new(),
            tts_voice_id: None,
            tts_custom_voice_id: None,
            tts_audio_clip_id: None,
            ai_avatar_id: None,
            ai_avatar_custom_id: None,
            ai_avatar_frame: AiAvatarFrameMode::default(),
            ai_avatar_bg: AiAvatarBackground::default(),
            ai_avatar_applied: false,
        }
    }
}

impl CaptionStyle {
    /// Applies a CapCut `Text > Basic > Preset style` card (`None` resets to clean white text).
    pub fn apply_preset_style(&mut self, index: Option<usize>) {
        self.reset_stroke();
        self.reset_background();
        self.reset_glow();
        self.reset_shadow();
        let Some(idx) = index.and_then(|i| (i < TEXT_PRESET_STYLES.len()).then_some(i)) else {
            self.preset_style_index = None;
            self.color_rgba = [255, 255, 255, 255];
            return;
        };
        let spec = &TEXT_PRESET_STYLES[idx];
        self.preset_style_index = Some(idx);
        self.color_rgba = spec.fill_rgba;
        if let Some((col, thick)) = spec.stroke_rgba {
            self.stroke_enabled = true;
            self.stroke_color_rgba = col;
            self.stroke_thickness = thick;
        }
        if let Some((col, op)) = spec.background_rgba {
            self.background_enabled = true;
            self.background_wrap_mode = CaptionBackgroundWrapMode::Square;
            self.background_color_rgba = col;
            self.background_opacity = op;
            self.background_radius = 12.0;
            self.background_padding_w = 14.0;
            self.background_padding_h = 14.0;
            self.background_offset_y = 50.0;
            self.background_offset_x = 50.0;
        }
        if let Some((col, intensity, range)) = spec.glow_rgba {
            self.glow_enabled = true;
            self.glow_style = CaptionGlowStyle::Halo;
            self.glow_color_rgba = col;
            self.glow_intensity = intensity;
            self.glow_range = range;
            self.glow_offset_y = 0.0;
            self.glow_offset_x = 0.0;
        }
        if let Some((col, op, blur, dist, ang)) = spec.shadow_rgba {
            self.shadow_enabled = true;
            self.shadow_color_rgba = col;
            self.shadow_opacity = op;
            self.shadow_blur = blur;
            self.shadow_distance = dist;
            self.shadow_angle_deg = ang;
        }
    }

    pub fn reset_transform(&mut self) {
        self.pos_offset_norm = [0.0, 0.0];
        self.scale = 1.0;
        self.uniform_scale = true;
        self.scale_x = 1.0;
        self.scale_y = 1.0;
        self.rotation_deg = 0.0;
    }

    pub fn reset_blend(&mut self) {
        self.blend_enabled = true;
        self.opacity = 100.0;
    }

    pub fn reset_stroke(&mut self) {
        self.stroke_enabled = false;
        self.stroke_color_rgba = [0, 0, 0, 255];
        self.stroke_thickness = 40.0;
    }

    /// Exact CapCut `TextFramePanel.qml:58-60` `defaultFrameCircleAngle(type)` (`0%` Square, `30%` Wrap).
    #[must_use]
    pub const fn default_background_radius(mode: CaptionBackgroundWrapMode) -> f32 {
        match mode {
            CaptionBackgroundWrapMode::Square => 0.0,
            CaptionBackgroundWrapMode::Wrap => 30.0,
        }
    }

    /// Switches `Background` wrapping mode and syncs `Rounded rectangle` default (`TextFramePanel.qml:158-160`).
    pub fn set_background_wrap_mode(&mut self, mode: CaptionBackgroundWrapMode) {
        if self.background_wrap_mode != mode {
            self.background_wrap_mode = mode;
            self.background_radius = Self::default_background_radius(mode);
        }
    }

    pub fn reset_background(&mut self) {
        self.background_enabled = false;
        self.background_wrap_mode = CaptionBackgroundWrapMode::Square;
        self.background_color_rgba = [0, 0, 0, 255];
        self.background_opacity = 100.0;
        self.background_radius = 0.0;
        self.background_padding_w = 14.0;
        self.background_padding_h = 14.0;
        self.background_offset_y = 50.0;
        self.background_offset_x = 50.0;
    }

    pub fn reset_glow(&mut self) {
        self.glow_enabled = false;
        self.glow_style = CaptionGlowStyle::Rays;
        self.glow_color_rgba = [255, 255, 255, 255];
        self.glow_intensity = 30.0;
        self.glow_range = 20.0;
        self.glow_offset_y = 0.0;
        self.glow_offset_x = 0.0;
    }

    pub fn reset_shadow(&mut self) {
        self.shadow_enabled = false;
        self.shadow_color_rgba = [0, 0, 0, 255];
        self.shadow_opacity = 90.0;
        self.shadow_blur = 15.0;
        self.shadow_distance = 5.0;
        self.shadow_angle_deg = -45.0;
    }

    /// Applies or clears a CapCut 10.0 `Text > Bubble` shape preset (`None` resets to plain text).
    pub fn apply_bubble_style(&mut self, index: Option<usize>) {
        self.bubble_style_index =
            index.and_then(|i| (i < TEXT_BUBBLE_PRESETS.len()).then_some(i));
        self.bubble_asset_id = None;
    }

    /// Applies or clears a live CapCut 10.0 `Text > Bubble` catalog entry (`0..241`) with its asset ID.
    pub fn apply_bubble_asset(&mut self, index: Option<usize>, asset_id: Option<String>) {
        self.bubble_style_index = index;
        self.bubble_asset_id = asset_id;
    }

    pub fn reset_bubble(&mut self) {
        self.bubble_style_index = None;
        self.bubble_asset_id = None;
    }

    /// Applies or clears a CapCut 10.0 `Text > Effects` preset (`None` resets to plain text).
    pub fn apply_text_effect(&mut self, index: Option<usize>) {
        self.text_effect_index =
            index.and_then(|i| (i < TEXT_EFFECT_PRESETS.len()).then_some(i));
        self.text_effect_asset_id = None;
    }

    /// Applies or clears a live CapCut 10.0 `Text > Effects` catalog entry with its asset ID.
    pub fn apply_text_effect_asset(&mut self, index: Option<usize>, asset_id: Option<String>) {
        self.text_effect_index = index;
        self.text_effect_asset_id = asset_id;
    }

    /// Clears the active `Text > Effects` preset without altering unrelated properties.
    pub fn reset_text_effect(&mut self) {
        self.text_effect_index = None;
        self.text_effect_asset_id = None;
    }

    /// Sets the active `In` / `Out` / `Loop` animation ID (`None` = `None`) and defaults duration if unset.
    pub fn apply_text_animation(&mut self, kind: TextAnimationKind, anim_id: Option<&str>) {
        let valid_spec = anim_id.and_then(|id| {
            TEXT_ANIMATION_PRESETS
                .iter()
                .find(|s| s.id == id && s.kind == kind)
        });
        match kind {
            TextAnimationKind::In => {
                self.in_anim_id = valid_spec.map(|s| s.id.to_owned());
                if let Some(s) = valid_spec {
                    self.in_anim_duration_secs = s.default_duration_secs.clamp(0.1, 5.0);
                }
            }
            TextAnimationKind::Out => {
                self.out_anim_id = valid_spec.map(|s| s.id.to_owned());
                if let Some(s) = valid_spec {
                    self.out_anim_duration_secs = s.default_duration_secs.clamp(0.1, 5.0);
                }
            }
            TextAnimationKind::Loop => {
                self.loop_anim_id = valid_spec.map(|s| s.id.to_owned());
                if let Some(s) = valid_spec {
                    self.loop_anim_speed_secs = s.default_duration_secs.clamp(0.1, 5.0);
                }
            }
        }
    }

    /// Adjusts `Duration` (`0.1..=5.0s`) for `In`, `Out`, or `Loop` animation.
    pub fn set_text_animation_duration(&mut self, kind: TextAnimationKind, secs: f32) {
        let clamped = secs.clamp(0.1, 5.0);
        match kind {
            TextAnimationKind::In => self.in_anim_duration_secs = clamped,
            TextAnimationKind::Out => self.out_anim_duration_secs = clamped,
            TextAnimationKind::Loop => self.loop_anim_speed_secs = clamped,
        }
    }

    /// Returns the selected animation ID for `kind`.
    #[must_use]
    pub fn active_text_animation_id(&self, kind: TextAnimationKind) -> Option<&str> {
        match kind {
            TextAnimationKind::In => self.in_anim_id.as_deref(),
            TextAnimationKind::Out => self.out_anim_id.as_deref(),
            TextAnimationKind::Loop => self.loop_anim_id.as_deref(),
        }
    }

    /// Returns the configured duration/speed seconds for `kind`.
    #[must_use]
    pub fn text_animation_duration(&self, kind: TextAnimationKind) -> f32 {
        match kind {
            TextAnimationKind::In => self.in_anim_duration_secs,
            TextAnimationKind::Out => self.out_anim_duration_secs,
            TextAnimationKind::Loop => self.loop_anim_speed_secs,
        }
    }

    /// Selects `None` or `Motion tracking` on `Text > Tracking` (resets keyframes when cleared).
    pub fn set_motion_tracking_mode(&mut self, mode: TextTrackingMode) {
        self.tracking_mode = mode;
        if mode == TextTrackingMode::None {
            self.reset_motion_tracking();
        } else {
            self.tracking_enabled = true;
        }
    }

    /// Commits sorted tracked keyframes onto this text/caption style.
    pub fn apply_motion_tracking_keyframes(&mut self, mut keyframes: Vec<TextMotionTrackKeyframe>) {
        keyframes.sort_by(|a, b| a.time_secs.total_cmp(&b.time_secs));
        self.tracking_enabled = true;
        self.tracking_mode = TextTrackingMode::MotionTracking;
        self.tracking_applied = !keyframes.is_empty();
        self.tracking_keyframes = keyframes;
    }

    /// Clears motion tracking mode back to `None` and removes tracked keyframes.
    pub fn reset_motion_tracking(&mut self) {
        self.tracking_mode = TextTrackingMode::None;
        self.tracking_applied = false;
        self.tracking_keyframes.clear();
        self.tracking_roi = [0.5, 0.45, 0.24, 0.28];
    }

    pub fn reset_curve(&mut self) {
        self.curve_enabled = false;
        self.curve_strength = 72.0;
    }

    /// Selects a built-in `Text to speech` voice preset ID on this clip/caption style.
    pub fn set_tts_voice(&mut self, voice_id: Option<&str>) {
        self.tts_voice_id = voice_id.map(str::to_owned);
        if self.tts_voice_id.is_some() {
            self.tts_custom_voice_id = None;
        }
    }

    /// Selects a user-created `Custom voices` profile ID on this clip/caption style.
    pub fn set_custom_tts_voice(&mut self, custom_id: Option<&str>) {
        self.tts_custom_voice_id = custom_id.map(str::to_owned);
        if self.tts_custom_voice_id.is_some() {
            self.tts_voice_id = None;
        }
    }

    /// Clears `Text to speech` voice association metadata.
    pub fn clear_tts_voice(&mut self) {
        self.tts_voice_id = None;
        self.tts_custom_voice_id = None;
        self.tts_audio_clip_id = None;
    }

    /// Selects a built-in `AI avatars` presenter ID.
    pub fn set_ai_avatar(&mut self, avatar_id: Option<&str>) {
        self.ai_avatar_id = avatar_id.map(str::to_owned);
        if self.ai_avatar_id.is_some() {
            self.ai_avatar_custom_id = None;
        }
    }

    /// Selects a user-created `My avatars` custom AI avatar ID.
    pub fn set_custom_ai_avatar(&mut self, custom_id: Option<&str>) {
        self.ai_avatar_custom_id = custom_id.map(str::to_owned);
        if self.ai_avatar_custom_id.is_some() {
            self.ai_avatar_id = None;
        }
    }

    /// Clears `AI avatars` selection, framing, and backdrop settings back to defaults.
    pub fn reset_ai_avatar(&mut self) {
        self.ai_avatar_id = None;
        self.ai_avatar_custom_id = None;
        self.ai_avatar_frame = AiAvatarFrameMode::FullBody;
        self.ai_avatar_bg = AiAvatarBackground::None;
        self.ai_avatar_applied = false;
    }

    /// Applies the active `Case` (`TT` / `tt` / `Tt`) transformation to a caption string.
    #[must_use]
    pub fn transform_text(&self, raw: &str) -> String {
        match self.case_mode {
            CaptionCaseMode::Original => raw.to_owned(),
            CaptionCaseMode::Upper => raw.to_uppercase(),
            CaptionCaseMode::Lower => raw.to_lowercase(),
            CaptionCaseMode::Title => crate::text_basic_ops::transform_text_title_case(raw),
        }
    }
}

/// Default duration in seconds when inserting `Text > Add text > Default text` onto the Timeline.
pub const DEFAULT_TEXT_DURATION_SECS: f64 = 3.0;
/// Default font size for a CapCut 10.0 `Default text` clip (`Text > Basic > Font size`).
pub const DEFAULT_TEXT_FONT_SIZE: f32 = 15.0;

/// Distinguishes CapCut subtitle/caption clips from freeform `Text` overlay clips (`Default text`)
/// sharing the `#9C4937` upper text/caption timeline lanes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextOverlayKind {
    #[default]
    Caption,
    Text,
}

/// User-saved text styling preset created by `Save as preset` in the Text/Caption Inspector.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedTextPreset {
    pub name: String,
    pub style: CaptionStyle,
}

/// A timed caption/subtitle or text overlay segment on the Timeline (`LVColor.Track_Brown`
/// `#9C4937` bar, matching CapCut 10.0 `Auto captions` / `Auto lyrics` / `Local captions` / `Default text`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CaptionClip {
    pub id: u64,
    /// Distinguishes timed subtitle `Caption` clips from `Text` clips (`Default text`).
    pub kind: TextOverlayKind,
    /// Optional per-clip styling for `TextOverlayKind::Text` clips (default `font_size = 15.0`).
    pub text_style: Option<CaptionStyle>,
    /// Caption/Text lane (`0` = primary track above video tracks; `1+` stacked lanes).
    pub lane_index: usize,
    pub start_secs: f64,
    pub end_secs: f64,
    /// Primary caption or text overlay string.
    pub text: String,
    /// Optional translated second subtitle line when `Bilingual captions` is active.
    pub bilingual_text: Option<String>,
    /// Filler words detected in `text` when `Identify filler words` is enabled.
    pub filler_words: Vec<String>,
    /// 0-based whitespace-token indices in `text` currently marked for one-click deletion
    /// in CapCut 10.0 `FilterWordsView` (`Remove filler words`).
    pub filler_word_indices: Vec<usize>,
    /// Spoken language label used during recognition or import (e.g., `"Auto detect"`, `"English"`).
    pub spoken_language: String,
    pub hidden: bool,
    /// Optional per-clip Player position offset override when `Apply to all` is OFF.
    pub pos_offset_norm: Option<[f32; 2]>,
    /// Optional per-clip uniform Player scale override when `Apply to all` is OFF.
    pub scale: Option<f32>,
    /// Optional per-clip Player fixed wrap-width override when `Apply to all` is OFF.
    pub fixed_width_norm: Option<f32>,
    /// Optional per-clip Player rotation override in degrees when `Apply to all` is OFF.
    pub rotation_deg: Option<f32>,
}

impl CaptionClip {
    #[must_use]
    pub const fn is_text_overlay(&self) -> bool {
        matches!(self.kind, TextOverlayKind::Text)
    }

    /// Default CapCut 10.0 `Text > Basic` style for newly added `Default text` clips (`Font size = 15`).
    #[must_use]
    pub fn default_text_style() -> CaptionStyle {
        CaptionStyle {
            apply_to_all: false,
            font_size: DEFAULT_TEXT_FONT_SIZE,
            ..CaptionStyle::default()
        }
    }

    /// Returns the effective style for this clip (per-clip `text_style` for `Text` clips,
    /// or the shared `caption_style` for `Caption` clips).
    #[must_use]
    pub fn effective_style<'a>(&'a self, caption_style: &'a CaptionStyle) -> &'a CaptionStyle {
        if self.is_text_overlay() {
            self.text_style.as_ref().unwrap_or(caption_style)
        } else {
            caption_style
        }
    }

    #[must_use]
    pub fn duration_secs(&self) -> f64 {
        (self.end_secs - self.start_secs).max(0.1)
    }

    #[must_use]
    pub fn contains_time(&self, timeline_secs: f64) -> bool {
        !self.hidden && timeline_secs >= self.start_secs - 1e-6 && timeline_secs < self.end_secs
    }

    #[must_use]
    pub fn effective_pos_offset(&self, style: &CaptionStyle) -> [f32; 2] {
        self.pos_offset_norm
            .unwrap_or(self.effective_style(style).pos_offset_norm)
    }

    #[must_use]
    pub fn effective_scale(&self, style: &CaptionStyle) -> f32 {
        self.scale
            .unwrap_or(self.effective_style(style).scale)
            .clamp(CAPTION_SCALE_MIN, CAPTION_SCALE_MAX)
    }

    #[must_use]
    pub fn effective_fixed_width_norm(&self, style: &CaptionStyle) -> Option<f32> {
        self.fixed_width_norm
            .or(self.effective_style(style).fixed_width_norm)
            .map(|w| w.clamp(CAPTION_FIXED_WIDTH_MIN_NORM, CAPTION_FIXED_WIDTH_MAX_NORM))
    }

    #[must_use]
    pub fn effective_rotation_deg(&self, style: &CaptionStyle) -> f32 {
        self.rotation_deg
            .unwrap_or(self.effective_style(style).rotation_deg)
    }
}

/// Formats seconds into SRT timestamp `HH:MM:SS,mmm`.
#[must_use]
pub fn format_srt_timestamp(secs: f64) -> String {
    let total_ms = (secs.max(0.0) * 1000.0).round() as u64;
    let h = total_ms / 3_600_000;
    let m = (total_ms % 3_600_000) / 60_000;
    let s = (total_ms % 60_000) / 1_000;
    let ms = total_ms % 1_000;
    format!("{h:02}:{m:02}:{s:02},{ms:03}")
}

/// Formats timeline caption clips as standard UTF-8 `.srt` subtitle content matching CapCut 10.0
/// `TESrtSubtitleWriter::writeSubtitle` (`cccreator.dll` `0x1808eff40`) + `SubtitleManagerImpl`
/// (`videoeditor.dll` `0x1816271f2`): skips hidden and empty/whitespace-only clips, sorts
/// chronologically, writes 1-based indices with `HH:MM:SS,mmm --> HH:MM:SS,mmm`, primary (+ optional
/// bilingual) lines, and a blank line separator after each cue.
#[must_use]
pub fn format_captions_as_srt(clips: &[CaptionClip]) -> String {
    let mut sorted: Vec<&CaptionClip> = clips
        .iter()
        .filter(|c| !c.is_text_overlay() && !c.hidden && !c.text.trim().is_empty())
        .collect();
    sorted.sort_by(|a, b| {
        a.start_secs
            .total_cmp(&b.start_secs)
            .then_with(|| a.end_secs.total_cmp(&b.end_secs))
            .then_with(|| a.lane_index.cmp(&b.lane_index))
            .then_with(|| a.id.cmp(&b.id))
    });
    let mut out = String::new();
    for (idx, clip) in sorted.iter().enumerate() {
        let start_secs = clip.start_secs.max(0.0);
        let end_secs = clip.end_secs.max(start_secs + 0.001);
        let start = format_srt_timestamp(start_secs);
        let end = format_srt_timestamp(end_secs);
        out.push_str(&format!("{}\n{start} --> {end}\n{}\n", idx + 1, clip.text.trim()));
        if let Some(bi) = &clip.bilingual_text {
            let bi_trimmed = bi.trim();
            if !bi_trimmed.is_empty() {
                out.push_str(bi_trimmed);
                out.push('\n');
            }
        }
        out.push('\n');
    }
    out
}

/// Formats timeline caption clips as plain UTF-8 `.txt` lines matching CapCut 10.0
/// `TETxtSubtitleWriter::writeSubtitle` (`cccreator.dll` `0x1808f93a0`..`0x1808f94f5`): skips hidden
/// and empty/whitespace-only clips, sorts chronologically, and writes pure text lines (`text\n`)
/// with no timestamps, cue numbers, or blank lines.
#[must_use]
pub fn format_captions_as_txt(clips: &[CaptionClip]) -> String {
    let mut sorted: Vec<&CaptionClip> = clips
        .iter()
        .filter(|c| !c.is_text_overlay() && !c.hidden && !c.text.trim().is_empty())
        .collect();
    sorted.sort_by(|a, b| {
        a.start_secs
            .total_cmp(&b.start_secs)
            .then_with(|| a.end_secs.total_cmp(&b.end_secs))
            .then_with(|| a.lane_index.cmp(&b.lane_index))
            .then_with(|| a.id.cmp(&b.id))
    });
    let mut out = String::new();
    for clip in sorted {
        out.push_str(clip.text.trim());
        out.push('\n');
        if let Some(bi) = &clip.bilingual_text {
            let bi_trimmed = bi.trim();
            if !bi_trimmed.is_empty() {
                out.push_str(bi_trimmed);
                out.push('\n');
            }
        }
    }
    out
}

/// Parses `.srt`, `.lrc`, or `.ass` caption files into timed [`CaptionClip`] entries.
#[must_use]
pub fn parse_subtitle_file_content(ext_lower: &str, raw: &str) -> Vec<CaptionClip> {
    let content = raw.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    match ext_lower {
        "lrc" => parse_lrc_captions(&content),
        "ass" | "ssa" => parse_ass_captions(&content),
        _ => parse_srt_captions(&content),
    }
}

fn parse_hms_timestamp(token: &str) -> Option<f64> {
    let clean = token.trim().replace(',', ".");
    let mut parts = clean.split(':');
    let h: f64 = parts.next()?.trim().parse().ok()?;
    let m: f64 = parts.next()?.trim().parse().ok()?;
    let s: f64 = parts.next()?.trim().parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + s)
}

fn parse_srt_captions(content: &str) -> Vec<CaptionClip> {
    let mut out = Vec::new();
    for block in content.split("\n\n") {
        let lines: Vec<&str> = block.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        if lines.is_empty() {
            continue;
        }
        let Some(ts_idx) = lines.iter().position(|l| l.contains("-->")) else {
            continue;
        };
        let mut sides = lines[ts_idx].split("-->");
        let Some(start) = sides.next().and_then(parse_hms_timestamp) else {
            continue;
        };
        let Some(end) = sides.next().and_then(|s| parse_hms_timestamp(s.split_whitespace().next().unwrap_or(""))) else {
            continue;
        };
        let text_lines = &lines[ts_idx + 1..];
        if text_lines.is_empty() {
            continue;
        }
        let primary = text_lines[0].to_owned();
        let bilingual = if text_lines.len() > 1 {
            Some(text_lines[1..].join(" "))
        } else {
            None
        };
        out.push(CaptionClip {
            id: 0,
            lane_index: 0,
            start_secs: start.max(0.0),
            end_secs: end.max(start + 0.2),
            text: primary,
            bilingual_text: bilingual,
            filler_words: Vec::new(),
            filler_word_indices: Vec::new(),
            spoken_language: "Imported".to_owned(),
            hidden: false,
            ..CaptionClip::default()
        });
    }
    out
}

fn parse_lrc_captions(content: &str) -> Vec<CaptionClip> {
    let mut rows: Vec<(f64, String)> = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        let Some(rest) = trimmed.strip_prefix('[') else {
            continue;
        };
        let Some((ts, body)) = rest.split_once(']') else {
            continue;
        };
        let Some((m_str, s_str)) = ts.split_once(':') else {
            continue;
        };
        let (Ok(m), Ok(s)) = (m_str.trim().parse::<f64>(), s_str.trim().parse::<f64>()) else {
            continue;
        };
        let text = body.trim();
        if !text.is_empty() {
            rows.push(((m * 60.0 + s).max(0.0), text.to_owned()));
        }
    }
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Vec::with_capacity(rows.len());
    for (idx, (start, text)) in rows.iter().enumerate() {
        let next_start = rows.get(idx + 1).map(|(t, _)| *t).unwrap_or(*start + 2.5);
        let end = next_start.clamp(*start + 0.4, *start + 5.0);
        out.push(CaptionClip {
            id: 0,
            lane_index: 0,
            start_secs: *start,
            end_secs: end,
            text: text.clone(),
            bilingual_text: None,
            filler_words: Vec::new(),
            filler_word_indices: Vec::new(),
            spoken_language: "Imported".to_owned(),
            hidden: false,
            ..CaptionClip::default()
        });
    }
    out
}

fn parse_ass_captions(content: &str) -> Vec<CaptionClip> {
    let mut out = Vec::new();
    for line in content.lines() {
        let Some(body) = line.trim().strip_prefix("Dialogue:") else {
            continue;
        };
        let fields: Vec<&str> = body.splitn(10, ',').collect();
        if fields.len() < 10 {
            continue;
        }
        let Some(start) = parse_hms_timestamp(fields[1]) else {
            continue;
        };
        let Some(end) = parse_hms_timestamp(fields[2]) else {
            continue;
        };
        let raw_text = fields[9].replace("\\N", "\n").replace("\\n", "\n");
        let mut cleaned = String::with_capacity(raw_text.len());
        let mut in_tag = false;
        for ch in raw_text.chars() {
            match ch {
                '{' => in_tag = true,
                '}' => in_tag = false,
                _ if !in_tag => cleaned.push(ch),
                _ => {}
            }
        }
        let mut lines = cleaned.lines().map(str::trim).filter(|l| !l.is_empty());
        let Some(primary) = lines.next() else {
            continue;
        };
        let rest: Vec<&str> = lines.collect();
        out.push(CaptionClip {
            id: 0,
            lane_index: 0,
            start_secs: start.max(0.0),
            end_secs: end.max(start + 0.2),
            text: primary.to_owned(),
            bilingual_text: if rest.is_empty() { None } else { Some(rest.join(" ")) },
            filler_words: Vec::new(),
            filler_word_indices: Vec::new(),
            spoken_language: "Imported".to_owned(),
            hidden: false,
            ..CaptionClip::default()
        });
    }
    out
}
