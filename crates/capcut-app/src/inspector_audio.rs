//! CapCut 9.9-matched `Audio` inspector tab (`Basic | Voice changer`).
//!
//! Renders the complete scrollable `Audio > Basic` layout (`Volume`, `Fade in`, `Fade out`
//! sliders with `< ◇ >` keyframes, `Normalize loudness`, and 5 collapsible rows) and the
//! scrollable `Audio > Voice changer` layout (`Apply to all`, search box, category pills,
//! sticky `★ | All` bar, `Favorites` empty state, and 4-column `All` voice filter grid).

use capcut_core::editor::{
    AudioFillChannelMode, AudioInspectorTab, EditorLayoutMetrics, EditorPalette,
};
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};
use timeline::{
    snap_enhance_voice_intensity, AUDIO_FADE_MAX_SECS, AUDIO_TRANSLATOR_SOURCE_LANGUAGES,
    AUDIO_TRANSLATOR_TARGET_LANGUAGES, AudioVolumeKfStatus, ENHANCE_VOICE_DEFAULT_INTENSITY,
    ENHANCE_VOICE_STEP, EditorWorkspaceState, VOLUME_DB_MAX, VOLUME_DB_MIN,
};

use crate::app::rgb;
use crate::cleartype_text::{ClearTypeTextCache, CtWeight};
use crate::editor_icons::EditorIconTextures;
use crate::video_blend_ui::{paint_capcut_combo, paint_four_point_sparkle};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AudioBadge {
    None,
    Pro,
    Free,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AudioRight {
    None,
    ResetMuted,
    ResetAndKeyframe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct AudioSectionSpec {
    label: &'static str,
    has_help: bool,
    badge: AudioBadge,
    has_caret: bool,
    right: AudioRight,
}

const AUDIO_SUB_TABS: [&str; 2] = ["Basic", "Voice changer"];

/// CapCut 10.0 `VECreator.dll` `pc_voice_improve_pro` tooltip (`SoundEditSettingSubView.qml:501`).
const ENHANCE_VOICE_HELP_HINT: &str =
    "Automatically remove echoes, popping sounds, mouth clicks, and other noises, enhancing the voice to studio quality.";
/// CapCut 10.0 `en.po` `fill_voiced_side_to_silent` tooltip (`SoundEditSettingSubView.qml:1025`).
const FILL_CHANNEL_HELP_HINT: &str = "Fill one channel with the audio from the other channel.";

const AUDIO_SECTIONS: [AudioSectionSpec; 5] = [
    AudioSectionSpec { label: "Enhance voice", has_help: true, badge: AudioBadge::Pro, has_caret: true, right: AudioRight::ResetMuted },
    AudioSectionSpec { label: "Video translator", has_help: true, badge: AudioBadge::Pro, has_caret: true, right: AudioRight::ResetMuted },
    AudioSectionSpec { label: "Reduce noise", has_help: false, badge: AudioBadge::Pro, has_caret: false, right: AudioRight::None },
    AudioSectionSpec { label: "Isolate voice", has_help: false, badge: AudioBadge::Free, has_caret: true, right: AudioRight::None },
    AudioSectionSpec { label: "Fill channel", has_help: true, badge: AudioBadge::None, has_caret: true, right: AudioRight::ResetAndKeyframe },
];

#[derive(Clone, Copy, Debug)]
struct VoiceFilterSpec {
    label: &'static str,
    pro: bool,
    download: bool,
}

/// All 165 CapCut 9.9 `Audio > Voice changer > Voice filters` cards (41 full rows + 1 card).
const VOICE_FILTER_CARDS: [VoiceFilterSpec; 165] = [
    // Row 1
    VoiceFilterSpec { label: "Original", pro: false, download: false },
    VoiceFilterSpec { label: "Sweet", pro: true, download: false },
    VoiceFilterSpec { label: "Fuller Voice", pro: true, download: false },
    VoiceFilterSpec { label: "Bass Boost", pro: true, download: false },
    // Row 2
    VoiceFilterSpec { label: "Mic Malfunction", pro: true, download: true },
    VoiceFilterSpec { label: "High", pro: false, download: false },
    VoiceFilterSpec { label: "Phantom Echo", pro: false, download: true },
    VoiceFilterSpec { label: "Vintage Film", pro: true, download: true },
    // Row 3
    VoiceFilterSpec { label: "Double Trouble", pro: true, download: true },
    VoiceFilterSpec { label: "Cassette Tape", pro: true, download: true },
    VoiceFilterSpec { label: "Street Anthem", pro: true, download: true },
    VoiceFilterSpec { label: "Flat Bot", pro: false, download: true },
    // Row 4
    VoiceFilterSpec { label: "Echo Siren", pro: false, download: true },
    VoiceFilterSpec { label: "Radiant Echo", pro: true, download: true },
    VoiceFilterSpec { label: "Echo Plus", pro: true, download: false },
    VoiceFilterSpec { label: "Tube TV", pro: true, download: true },
    // Row 5
    VoiceFilterSpec { label: "Left Ear", pro: true, download: true },
    VoiceFilterSpec { label: "Shadow AI", pro: false, download: false },
    VoiceFilterSpec { label: "Cyber Pulse", pro: false, download: true },
    VoiceFilterSpec { label: "Roboto", pro: true, download: true },
    // Row 6
    VoiceFilterSpec { label: "Synth", pro: true, download: true },
    VoiceFilterSpec { label: "Tweeting", pro: true, download: true },
    VoiceFilterSpec { label: "Doomsday PA", pro: true, download: true },
    VoiceFilterSpec { label: "Phantom Face", pro: false, download: true },
    // Row 7
    VoiceFilterSpec { label: "Harmony Bot", pro: false, download: true },
    VoiceFilterSpec { label: "Flute Converter", pro: true, download: true },
    VoiceFilterSpec { label: "Indoor Voice", pro: true, download: true },
    VoiceFilterSpec { label: "Infinite Echoes", pro: true, download: true },
    // Row 8
    VoiceFilterSpec { label: "Archibald", pro: true, download: true },
    VoiceFilterSpec { label: "Shapeshifter Bot", pro: false, download: true },
    VoiceFilterSpec { label: "Water Siren", pro: false, download: true },
    VoiceFilterSpec { label: "Parking Lot", pro: true, download: true },
    // Row 9
    VoiceFilterSpec { label: "Voice Crisper", pro: true, download: true },
    VoiceFilterSpec { label: "Deep", pro: true, download: true },
    VoiceFilterSpec { label: "Super Bass", pro: true, download: true },
    VoiceFilterSpec { label: "Retro Droid", pro: false, download: true },
    // Row 10
    VoiceFilterSpec { label: "PA Announcer", pro: false, download: true },
    VoiceFilterSpec { label: "Voice Focus", pro: true, download: true },
    VoiceFilterSpec { label: "Wispy", pro: true, download: true },
    VoiceFilterSpec { label: "Ethereal", pro: true, download: true },
    // Row 11
    VoiceFilterSpec { label: "Reverb", pro: true, download: true },
    VoiceFilterSpec { label: "Fire Beast", pro: false, download: true },
    VoiceFilterSpec { label: "Mad Gremlin", pro: false, download: true },
    VoiceFilterSpec { label: "Echo", pro: true, download: true },
    // Row 12
    VoiceFilterSpec { label: "Super Reverb", pro: true, download: true },
    VoiceFilterSpec { label: "Broken Mic", pro: true, download: true },
    VoiceFilterSpec { label: "Teenager", pro: true, download: true },
    VoiceFilterSpec { label: "Mystic Echo", pro: false, download: true },
    // Row 13
    VoiceFilterSpec { label: "Magic Chords", pro: false, download: true },
    VoiceFilterSpec { label: "Mic Hog", pro: true, download: false },
    VoiceFilterSpec { label: "Helium", pro: true, download: true },
    VoiceFilterSpec { label: "Room", pro: true, download: true },
    // Row 14
    VoiceFilterSpec { label: "Muffler", pro: true, download: true },
    VoiceFilterSpec { label: "Church", pro: true, download: true },
    VoiceFilterSpec { label: "Bathroom", pro: true, download: true },
    VoiceFilterSpec { label: "Echoey", pro: true, download: true },
    // Row 15
    VoiceFilterSpec { label: "Energetic", pro: true, download: true },
    VoiceFilterSpec { label: "Cave", pro: true, download: true },
    VoiceFilterSpec { label: "Stumble Glitch", pro: false, download: true },
    VoiceFilterSpec { label: "Payphone", pro: false, download: true },
    // Row 16
    VoiceFilterSpec { label: "Vocal Enhancem...", pro: true, download: true },
    VoiceFilterSpec { label: "Autotune", pro: true, download: true },
    VoiceFilterSpec { label: "Deep 2", pro: true, download: true },
    VoiceFilterSpec { label: "Starship Intercom", pro: false, download: true },
    // Row 17
    VoiceFilterSpec { label: "Ghost Voice", pro: false, download: true },
    VoiceFilterSpec { label: "Echo II", pro: true, download: true },
    VoiceFilterSpec { label: "Music Enhancer", pro: true, download: true },
    VoiceFilterSpec { label: "High Resolution", pro: true, download: true },
    // Row 18
    VoiceFilterSpec { label: "Underwater", pro: true, download: true },
    VoiceFilterSpec { label: "Cute Droid", pro: false, download: true },
    VoiceFilterSpec { label: "Glitchy", pro: false, download: true },
    VoiceFilterSpec { label: "Singer Focus", pro: true, download: true },
    // Row 19
    VoiceFilterSpec { label: "Live Music", pro: true, download: true },
    VoiceFilterSpec { label: "Drip Vocals", pro: true, download: true },
    VoiceFilterSpec { label: "Crystal Clear", pro: true, download: true },
    VoiceFilterSpec { label: "Echo Titan", pro: false, download: true },
    // Row 20
    VoiceFilterSpec { label: "Echo Bell", pro: false, download: true },
    VoiceFilterSpec { label: "Memories", pro: true, download: true },
    VoiceFilterSpec { label: "3D Surround...", pro: true, download: true },
    VoiceFilterSpec { label: "The Voice", pro: true, download: true },
    // Row 21
    VoiceFilterSpec { label: "Booming", pro: true, download: true },
    VoiceFilterSpec { label: "Studio Mic", pro: false, download: true },
    VoiceFilterSpec { label: "Bass Mic", pro: false, download: true },
    VoiceFilterSpec { label: "Concert Hall", pro: true, download: true },
    // Row 22
    VoiceFilterSpec { label: "Classroom", pro: true, download: true },
    VoiceFilterSpec { label: "Music Hall", pro: true, download: true },
    VoiceFilterSpec { label: "Big House", pro: true, download: true },
    VoiceFilterSpec { label: "Dark Dragon", pro: false, download: true },
    // Row 23
    VoiceFilterSpec { label: "Buzz Droid", pro: false, download: true },
    VoiceFilterSpec { label: "Wide Spooky E...", pro: true, download: true },
    VoiceFilterSpec { label: "Via Speaker", pro: true, download: true },
    VoiceFilterSpec { label: "Sonic Destructor", pro: true, download: true },
    // Row 24
    VoiceFilterSpec { label: "Electro", pro: false, download: true },
    VoiceFilterSpec { label: "Meow Speaker", pro: false, download: false },
    VoiceFilterSpec { label: "Hamsters", pro: true, download: true },
    VoiceFilterSpec { label: "Desert", pro: true, download: true },
    // Row 25
    VoiceFilterSpec { label: "Boxed in", pro: false, download: true },
    VoiceFilterSpec { label: "Console Headset", pro: false, download: true },
    VoiceFilterSpec { label: "In The Wind", pro: true, download: true },
    VoiceFilterSpec { label: "Wave", pro: true, download: true },
    // Row 26
    VoiceFilterSpec { label: "Office", pro: true, download: true },
    VoiceFilterSpec { label: "DJ Warp", pro: true, download: false },
    VoiceFilterSpec { label: "Muted Beat", pro: false, download: true },
    VoiceFilterSpec { label: "Deep&Clear", pro: false, download: true },
    // Row 27
    VoiceFilterSpec { label: "Hell", pro: true, download: true },
    VoiceFilterSpec { label: "Losing Sanity", pro: true, download: false },
    VoiceFilterSpec { label: "Birthday Party", pro: false, download: true },
    VoiceFilterSpec { label: "Vintage Phone", pro: false, download: true },
    // Row 28
    VoiceFilterSpec { label: "Ice Cave", pro: true, download: true },
    VoiceFilterSpec { label: "Tremble", pro: true, download: true },
    VoiceFilterSpec { label: "Cat Translator", pro: true, download: true },
    VoiceFilterSpec { label: "Psychedelic", pro: true, download: false },
    // Row 29
    VoiceFilterSpec { label: "Phone Convo", pro: false, download: true },
    VoiceFilterSpec { label: "School PA", pro: false, download: true },
    VoiceFilterSpec { label: "Right Ear", pro: true, download: true },
    VoiceFilterSpec { label: "Guitar Delay", pro: true, download: true },
    // Row 30
    VoiceFilterSpec { label: "Pipa", pro: true, download: true },
    VoiceFilterSpec { label: "Bahh", pro: true, download: true },
    VoiceFilterSpec { label: "Alien Distorter", pro: false, download: true },
    VoiceFilterSpec { label: "Breakroom Party", pro: false, download: true },
    // Row 31
    VoiceFilterSpec { label: "Alien Radio", pro: true, download: true },
    VoiceFilterSpec { label: "Gravelly Alien", pro: true, download: true },
    VoiceFilterSpec { label: "Broadway 1", pro: true, download: true },
    VoiceFilterSpec { label: "Intercom", pro: true, download: false },
    // Row 32
    VoiceFilterSpec { label: "Drone Speaker", pro: false, download: true },
    VoiceFilterSpec { label: "Classic FM Radio", pro: false, download: true },
    VoiceFilterSpec { label: "Accordroid", pro: true, download: false },
    VoiceFilterSpec { label: "Out of Signal", pro: true, download: true },
    // Row 33
    VoiceFilterSpec { label: "Botilda", pro: true, download: true },
    VoiceFilterSpec { label: "Emergency", pro: false, download: true },
    VoiceFilterSpec { label: "Empty Studio", pro: false, download: true },
    VoiceFilterSpec { label: "Distrorted Electron", pro: true, download: true },
    // Row 34
    VoiceFilterSpec { label: "B&W TV", pro: true, download: true },
    VoiceFilterSpec { label: "Demonized", pro: true, download: true },
    VoiceFilterSpec { label: "Surround Blast", pro: false, download: true },
    VoiceFilterSpec { label: "Divine Echo", pro: false, download: true },
    // Row 35
    VoiceFilterSpec { label: "Guardian Doll", pro: true, download: true },
    VoiceFilterSpec { label: "Lo-Fi", pro: true, download: true },
    VoiceFilterSpec { label: "Stadium Announcer", pro: false, download: true },
    VoiceFilterSpec { label: "Distortion", pro: false, download: true },
    // Row 36
    VoiceFilterSpec { label: "Harmony", pro: true, download: true },
    VoiceFilterSpec { label: "Heavy Synth Dr...", pro: false, download: true },
    VoiceFilterSpec { label: "Electronic", pro: true, download: true },
    VoiceFilterSpec { label: "Bad Signal", pro: false, download: true },
    // Row 37
    VoiceFilterSpec { label: "Electronic Beats", pro: true, download: true },
    VoiceFilterSpec { label: "Low Battery", pro: false, download: true },
    VoiceFilterSpec { label: "Loud Breaths", pro: true, download: true },
    VoiceFilterSpec { label: "Android OG", pro: false, download: true },
    // Row 38
    VoiceFilterSpec { label: "Air Light", pro: false, download: true },
    VoiceFilterSpec { label: "Electro Shift", pro: true, download: true },
    VoiceFilterSpec { label: "Military Radio", pro: true, download: true },
    VoiceFilterSpec { label: "Villager Sim", pro: false, download: true },
    // Row 39
    VoiceFilterSpec { label: "Toy Mic", pro: false, download: true },
    VoiceFilterSpec { label: "Fan", pro: true, download: true },
    VoiceFilterSpec { label: "Bandpass Reverb", pro: true, download: true },
    VoiceFilterSpec { label: "Husky Backup", pro: false, download: true },
    // Row 40
    VoiceFilterSpec { label: "Talk to the Hand", pro: false, download: true },
    VoiceFilterSpec { label: "Vinnie", pro: true, download: true },
    VoiceFilterSpec { label: "Interference", pro: true, download: true },
    VoiceFilterSpec { label: "Time Machine", pro: true, download: true },
    // Row 41
    VoiceFilterSpec { label: "Metal Pipes", pro: true, download: true },
    VoiceFilterSpec { label: "Rider Helmet", pro: false, download: true },
    VoiceFilterSpec { label: "Bleep Censor", pro: false, download: true },
    VoiceFilterSpec { label: "Thunderstorm", pro: true, download: true },
    // Row 42
    VoiceFilterSpec { label: "Commuting", pro: true, download: true },
];

/// All 136 CapCut 9.9 `Audio > Voice changer > Voice characters` cards (34 rows × 4 columns).
const VOICE_CHARACTER_CARDS: [VoiceFilterSpec; 136] = [
    // Row 1
    VoiceFilterSpec { label: "Original", pro: false, download: false },
    VoiceFilterSpec { label: "GingerBread", pro: true, download: false },
    VoiceFilterSpec { label: "Grandma Rong", pro: true, download: false },
    VoiceFilterSpec { label: "Yingzi", pro: true, download: false },
    // Row 2
    VoiceFilterSpec { label: "Granny", pro: true, download: false },
    VoiceFilterSpec { label: "Dark Ruler", pro: false, download: false },
    VoiceFilterSpec { label: "Villain Whisper", pro: false, download: false },
    VoiceFilterSpec { label: "Simon", pro: true, download: false },
    // Row 3
    VoiceFilterSpec { label: "Ambitious Guy", pro: true, download: false },
    VoiceFilterSpec { label: "Tube TV", pro: true, download: true },
    VoiceFilterSpec { label: "Robot", pro: true, download: true },
    VoiceFilterSpec { label: "Smart Assistant", pro: false, download: false },
    // Row 4
    VoiceFilterSpec { label: "Grandpa Ancient", pro: false, download: false },
    VoiceFilterSpec { label: "Daniel", pro: true, download: false },
    VoiceFilterSpec { label: "Verse", pro: true, download: false },
    VoiceFilterSpec { label: "Narrative Male", pro: true, download: false },
    // Row 5
    VoiceFilterSpec { label: "Valley Girl", pro: true, download: false },
    VoiceFilterSpec { label: "Mellow Pilot", pro: false, download: false },
    VoiceFilterSpec { label: "Roba", pro: false, download: false },
    VoiceFilterSpec { label: "Trickster", pro: true, download: false },
    // Row 6
    VoiceFilterSpec { label: "Flirty Female", pro: true, download: false },
    VoiceFilterSpec { label: "Kiddo", pro: true, download: false },
    VoiceFilterSpec { label: "Radio Announcer", pro: true, download: true },
    VoiceFilterSpec { label: "Spark Host", pro: false, download: false },
    // Row 7
    VoiceFilterSpec { label: "Graceful Scholar", pro: false, download: false },
    VoiceFilterSpec { label: "Auditorium", pro: true, download: true },
    VoiceFilterSpec { label: "1950s Announcer", pro: true, download: true },
    VoiceFilterSpec { label: "Giant", pro: true, download: true },
    // Row 8
    VoiceFilterSpec { label: "Elf", pro: true, download: true },
    VoiceFilterSpec { label: "Manny Mouse", pro: false, download: false },
    VoiceFilterSpec { label: "Country Vlogger", pro: false, download: false },
    VoiceFilterSpec { label: "Gravelly Alien", pro: true, download: true },
    // Row 9
    VoiceFilterSpec { label: "Market Broadcast", pro: true, download: true },
    VoiceFilterSpec { label: "Female Sales", pro: true, download: false },
    VoiceFilterSpec { label: "Serious Critic", pro: true, download: false },
    VoiceFilterSpec { label: "TV Ad", pro: false, download: false },
    // Row 10
    VoiceFilterSpec { label: "Happy Kid", pro: false, download: false },
    VoiceFilterSpec { label: "Boxing Announcer", pro: true, download: true },
    VoiceFilterSpec { label: "Lingling", pro: true, download: false },
    VoiceFilterSpec { label: "TV Ad", pro: true, download: false },
    // Row 11
    VoiceFilterSpec { label: "Chipmunk", pro: true, download: true },
    VoiceFilterSpec { label: "Fussy Male", pro: false, download: false },
    VoiceFilterSpec { label: "Sassy Comedian", pro: false, download: false },
    VoiceFilterSpec { label: "Crayon Xiaoni", pro: true, download: false },
    // Row 12
    VoiceFilterSpec { label: "Old Hollywood", pro: true, download: true },
    VoiceFilterSpec { label: "Space Robot", pro: true, download: true },
    VoiceFilterSpec { label: "Tiny Teena", pro: true, download: false },
    VoiceFilterSpec { label: "Soft Allure", pro: false, download: false },
    // Row 13
    VoiceFilterSpec { label: "Bestie", pro: false, download: false },
    VoiceFilterSpec { label: "Yonrou", pro: true, download: false },
    VoiceFilterSpec { label: "Mermaid", pro: true, download: true },
    VoiceFilterSpec { label: "Postive Guy", pro: true, download: false },
    // Row 14
    VoiceFilterSpec { label: "American Male", pro: true, download: false },
    VoiceFilterSpec { label: "Graceful Empress", pro: false, download: false },
    VoiceFilterSpec { label: "Cozy Nana", pro: false, download: false },
    VoiceFilterSpec { label: "Distorted", pro: true, download: true },
    // Row 15
    VoiceFilterSpec { label: "Commentary Male", pro: true, download: false },
    VoiceFilterSpec { label: "John", pro: true, download: false },
    VoiceFilterSpec { label: "Energetic Female", pro: true, download: false },
    VoiceFilterSpec { label: "Ethereal Voice", pro: false, download: false },
    // Row 16
    VoiceFilterSpec { label: "Naive Girl", pro: true, download: false },
    VoiceFilterSpec { label: "Minion", pro: true, download: false },
    VoiceFilterSpec { label: "Caring Female", pro: true, download: false },
    VoiceFilterSpec { label: "eSport Comment...", pro: false, download: false },
    // Row 17
    VoiceFilterSpec { label: "Smart Boy", pro: true, download: false },
    VoiceFilterSpec { label: "Peaceful Female", pro: true, download: false },
    VoiceFilterSpec { label: "Sportscaster", pro: true, download: false },
    VoiceFilterSpec { label: "Freckled Lass", pro: false, download: false },
    // Row 18
    VoiceFilterSpec { label: "Excited Female", pro: true, download: false },
    VoiceFilterSpec { label: "ASMR", pro: true, download: false },
    VoiceFilterSpec { label: "Dainty", pro: false, download: false },
    VoiceFilterSpec { label: "Sweet Toddler", pro: false, download: false },
    // Row 19
    VoiceFilterSpec { label: "Elfy", pro: true, download: false },
    VoiceFilterSpec { label: "Flirty Male", pro: true, download: false },
    VoiceFilterSpec { label: "Bianca", pro: true, download: false },
    VoiceFilterSpec { label: "Santa", pro: true, download: false },
    // Row 20
    VoiceFilterSpec { label: "Queen", pro: false, download: false },
    VoiceFilterSpec { label: "Baby Squirrel", pro: false, download: false },
    VoiceFilterSpec { label: "Comedy Gil", pro: true, download: false },
    VoiceFilterSpec { label: "Playful", pro: true, download: false },
    // Row 21
    VoiceFilterSpec { label: "Werewolf", pro: true, download: false },
    VoiceFilterSpec { label: "Noble Chief", pro: false, download: false },
    VoiceFilterSpec { label: "Sports Anchor", pro: true, download: false },
    VoiceFilterSpec { label: "Tech Blogger", pro: true, download: false },
    // Row 22
    VoiceFilterSpec { label: "Buddha", pro: true, download: false },
    VoiceFilterSpec { label: "Cabin Guide", pro: false, download: false },
    VoiceFilterSpec { label: "Jessie", pro: false, download: false },
    VoiceFilterSpec { label: "Vibrant Baritone", pro: true, download: false },
    // Row 23
    VoiceFilterSpec { label: "Boman H", pro: true, download: false },
    VoiceFilterSpec { label: "Grim Rock", pro: true, download: false },
    VoiceFilterSpec { label: "Wukong", pro: true, download: false },
    VoiceFilterSpec { label: "Noble Leader", pro: false, download: false },
    // Row 24
    VoiceFilterSpec { label: "Kamile", pro: true, download: false },
    VoiceFilterSpec { label: "Cunning Minister", pro: false, download: false },
    VoiceFilterSpec { label: "Dramatic Storyteller", pro: false, download: false },
    VoiceFilterSpec { label: "Gnome", pro: true, download: false },
    // Row 25
    VoiceFilterSpec { label: "Mad Penguin", pro: true, download: false },
    VoiceFilterSpec { label: "Drag", pro: true, download: false },
    VoiceFilterSpec { label: "Timid Nerd", pro: false, download: false },
    VoiceFilterSpec { label: "Grumpy Rascal", pro: false, download: false },
    // Row 26
    VoiceFilterSpec { label: "Leo", pro: true, download: false },
    VoiceFilterSpec { label: "Police officer", pro: true, download: false },
    VoiceFilterSpec { label: "Thriller Narrator", pro: false, download: false },
    VoiceFilterSpec { label: "Witch", pro: false, download: false },
    // Row 27
    VoiceFilterSpec { label: "Frosty", pro: true, download: false },
    VoiceFilterSpec { label: "David", pro: true, download: false },
    VoiceFilterSpec { label: "Nail Tech", pro: false, download: false },
    VoiceFilterSpec { label: "Gordon Goose", pro: false, download: false },
    // Row 28
    VoiceFilterSpec { label: "Golden Monkey", pro: true, download: false },
    VoiceFilterSpec { label: "Daiyu", pro: true, download: false },
    VoiceFilterSpec { label: "Little Maruko", pro: true, download: false },
    VoiceFilterSpec { label: "Stoic Elite", pro: false, download: false },
    // Row 29
    VoiceFilterSpec { label: "Mr. Emo", pro: true, download: false },
    VoiceFilterSpec { label: "Bibble", pro: false, download: false },
    VoiceFilterSpec { label: "Lois", pro: false, download: false },
    VoiceFilterSpec { label: "Excited Male", pro: true, download: false },
    // Row 30
    VoiceFilterSpec { label: "Anime Youth", pro: true, download: false },
    VoiceFilterSpec { label: "Dramarama", pro: false, download: false },
    VoiceFilterSpec { label: "Bold Warrior", pro: false, download: false },
    VoiceFilterSpec { label: "Rick", pro: true, download: false },
    // Row 31
    VoiceFilterSpec { label: "Pam", pro: true, download: false },
    VoiceFilterSpec { label: "Silky Diva", pro: false, download: false },
    VoiceFilterSpec { label: "Creepy Podcast", pro: false, download: false },
    VoiceFilterSpec { label: "Roar", pro: true, download: false },
    // Row 32
    VoiceFilterSpec { label: "Bouncer", pro: true, download: false },
    VoiceFilterSpec { label: "Pierce G", pro: false, download: false },
    VoiceFilterSpec { label: "Dark Lord", pro: false, download: false },
    VoiceFilterSpec { label: "Mumble", pro: true, download: false },
    // Row 33
    VoiceFilterSpec { label: "Yaya", pro: true, download: false },
    VoiceFilterSpec { label: "Cool Thinker", pro: false, download: false },
    VoiceFilterSpec { label: "Ms. Gu", pro: false, download: false },
    VoiceFilterSpec { label: "Spill the Tea", pro: false, download: false },
    // Row 34
    VoiceFilterSpec { label: "Sorrow", pro: true, download: false },
    VoiceFilterSpec { label: "Chill Girl", pro: true, download: false },
    VoiceFilterSpec { label: "Psychic", pro: false, download: false },
    VoiceFilterSpec { label: "Uncle Nonchalant", pro: false, download: false },
];

/// All 6 CapCut 9.9 `Audio > Voice changer > Speech to song` cards.
/// Empty `label` renders the `∅` (None) circle-slash icon.
const SPEECH_TO_SONG_CARDS: [VoiceFilterSpec; 6] = [
    VoiceFilterSpec { label: "", pro: false, download: false },
    VoiceFilterSpec { label: "R&B", pro: true, download: false },
    VoiceFilterSpec { label: "Jazz", pro: true, download: false },
    VoiceFilterSpec { label: "Hip-Hop", pro: true, download: false },
    VoiceFilterSpec { label: "Reggae", pro: true, download: false },
    VoiceFilterSpec { label: "Folk", pro: false, download: false },
];

/// Side-effect signals emitted by the `Audio` inspector back to the editor shell.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct AudioInspectorFeedback {
    /// User clicked the enabled `Apply` button under `Audio translator` / `Video translator`.
    pub apply_audio_translator: bool,
    /// User clicked `"Credits left N >"` inside `Audio translator` / `Video translator`.
    pub open_credits_usage: bool,
}

/// Renders CapCut 10.0's standalone Audio Clip Inspector (`DraftInspectorAudio.qml`:
/// 3 top-level header tabs `Basic | Voice changer | Speed`, matching `f_126`, `f_130`, `f_202`),
/// shown automatically in Panel 2 whenever a Timeline Audio clip is selected.
#[allow(clippy::too_many_arguments)]
pub fn show_audio_inspector_panel(
    ui: &mut egui::Ui,
    rect: Rect,
    state: &mut EditorWorkspaceState,
    scroll_y: &mut f32,
    normalize_progress_pct: Option<u8>,
    enhance_voice_progress_pct: Option<f32>,
    isolate_voice_progress_pct: Option<f32>,
    audio_translator_progress_pct: Option<f32>,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
) -> AudioInspectorFeedback {
    let header_h = EditorLayoutMetrics::PANEL_HEADER_HEIGHT;
    let r = EditorLayoutMetrics::PANEL_RADIUS;
    let header_bg = rgb(EditorPalette::PANEL_HEADER_BG);
    let panel_bg = rgb(EditorPalette::PANEL_BG);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

    let header_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), header_h));
    let body_rect = Rect::from_min_max(
        Pos2::new(rect.min.x, (rect.min.y + header_h).min(rect.max.y)),
        rect.max,
    );

    // Panel shell (`#252527` header + `#242426` body, rounded 8px corners).
    ui.painter().rect_filled(
        header_rect,
        CornerRadius { nw: r, ne: r, sw: 0, se: 0 },
        header_bg,
    );
    ui.painter().rect_filled(
        body_rect,
        CornerRadius { nw: 0, ne: 0, sw: r, se: r },
        panel_bg,
    );
    ui.painter().rect_filled(
        Rect::from_min_size(
            Pos2::new(rect.min.x, (rect.min.y + header_h - 1.0).round()),
            Vec2::new(rect.width(), 1.0),
        ),
        CornerRadius::ZERO,
        Color32::from_rgb(0x1B, 0x1B, 0x1C),
    );

    // 3 Top-level tabs: `Basic | Voice changer | Speed` (`DraftInspectorAudio.qml` + `PanelSettingCommonView.qml`).
    let tab_cy = header_rect.center().y.round();
    let tab_gap = 24.0;
    let mut tx = header_rect.min.x + 12.0;
    for tab in AudioInspectorTab::ALL {
        let active = state.audio_inspector_tab == tab;
        let label = tab.label();
        let tw = cleartype_text.measure_width(
            ui,
            label,
            12.0,
            CtWeight::SemiBold,
            rgb(EditorPalette::TEXT_PRIMARY),
            header_bg,
        );
        let trect = Rect::from_min_size(
            Pos2::new((tx - 4.0).round(), header_rect.min.y + 4.0),
            Vec2::new((tw + 8.0).round(), header_rect.height() - 8.0),
        );
        let hit = trect.intersect(header_rect);
        let resp = if hit.is_positive() {
            ui.interact(
                hit,
                egui::Id::NULL.with(("ed_ainsp_top_tab", tab as u8)),
                Sense::click(),
            )
        } else {
            ui.interact(
                Rect::NOTHING,
                egui::Id::NULL.with(("ed_ainsp_top_tab", tab as u8)),
                Sense::hover(),
            )
        };
        let fg = if active {
            rgb(EditorPalette::BRAND_CYAN)
        } else {
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            rgb(EditorPalette::TEXT_PRIMARY)
        };
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(tx.round(), tab_cy),
            label,
            12.0,
            if active { CtWeight::SemiBold } else { CtWeight::Regular },
            fg,
            header_bg,
        );
        if resp.clicked() {
            state.audio_inspector_tab = tab;
        }
        tx += tw + tab_gap;
    }

    match state.audio_inspector_tab {
        AudioInspectorTab::Basic => {
            let scroll_rect = Rect::from_min_max(
                Pos2::new(body_rect.min.x, body_rect.min.y),
                Pos2::new(body_rect.max.x, (body_rect.max.y - 4.0).max(body_rect.min.y)),
            );
            render_audio_basic_scroll_body(
                ui,
                scroll_rect,
                state,
                scroll_y,
                normalize_progress_pct,
                enhance_voice_progress_pct,
                isolate_voice_progress_pct,
                audio_translator_progress_pct,
                true,
                panel_bg,
                editor_icons,
                cleartype_text,
                uv,
            )
        }
        AudioInspectorTab::VoiceChanger => {
            let scroll_rect = Rect::from_min_max(
                Pos2::new(body_rect.min.x, body_rect.min.y),
                Pos2::new(body_rect.max.x, (body_rect.max.y - 4.0).max(body_rect.min.y)),
            );
            render_voice_changer_sub_tab(
                ui,
                scroll_rect,
                panel_bg,
                editor_icons,
                cleartype_text,
                uv,
            );
            AudioInspectorFeedback::default()
        }
        AudioInspectorTab::Speed => {
            crate::inspector_speed::render_speed_inspector_tab(
                ui,
                body_rect,
                panel_bg,
                editor_icons,
                cleartype_text,
                uv,
            );
            AudioInspectorFeedback::default()
        }
    }
}

/// Renders CapCut 10.0 `Audio` inspector body inside `body_rect` (nested under Video -> Audio tab).
#[allow(clippy::too_many_arguments)]
pub fn render_audio_inspector_tab(
    ui: &mut egui::Ui,
    body_rect: Rect,
    state: &mut EditorWorkspaceState,
    scroll_y: &mut f32,
    normalize_progress_pct: Option<u8>,
    enhance_voice_progress_pct: Option<f32>,
    isolate_voice_progress_pct: Option<f32>,
    audio_translator_progress_pct: Option<f32>,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
) -> AudioInspectorFeedback {
    // --- Sub-tab segmented pill bar: `Basic | Voice changer` ---
    let sub_id = egui::Id::NULL.with("ed_ainsp_sub_tab");
    let mut active_sub = ui.ctx().data(|d| d.get_temp::<usize>(sub_id)).unwrap_or(0);
    let seg_rect = Rect::from_min_size(
        Pos2::new((body_rect.min.x + 12.0).round(), (body_rect.min.y + 10.0).round()),
        Vec2::new((body_rect.width() - 24.0).max(80.0).round(), 26.0),
    );
    let seg_bg = Color32::from_rgb(0x1D, 0x1D, 0x1F);
    ui.painter().rect_filled(seg_rect, CornerRadius::same(5), seg_bg);
    let cell_w = seg_rect.width() / (AUDIO_SUB_TABS.len() as f32);
    for (i, &lbl) in AUDIO_SUB_TABS.iter().enumerate() {
        let cell = Rect::from_min_size(
            Pos2::new(seg_rect.min.x + (i as f32) * cell_w, seg_rect.min.y),
            Vec2::new(cell_w, seg_rect.height()),
        );
        let resp = ui.interact(cell, egui::Id::NULL.with(("ed_ainsp_sub", i)), Sense::click());
        let active = active_sub == i;
        let cbg = if active {
            let fill = Color32::from_rgb(0x38, 0x38, 0x3C);
            ui.painter().rect_filled(cell.shrink(2.0), CornerRadius::same(4), fill);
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
            Color32::from_rgb(0xA4, 0xA4, 0xAC)
        };
        cleartype_text.paint_center_w(
            ui,
            cell.center().round(),
            lbl,
            11.0,
            if active { CtWeight::Medium } else { CtWeight::Regular },
            fg,
            cbg,
        );
        if resp.clicked() {
            active_sub = i;
            ui.ctx().data_mut(|d| d.insert_temp(sub_id, active_sub));
        }
    }
    let sep_y = (seg_rect.max.y + 10.0).round();
    if active_sub == 0 {
        ui.painter().rect_filled(
            Rect::from_min_size(
                Pos2::new(body_rect.min.x + 12.0, sep_y),
                Vec2::new((body_rect.width() - 24.0).max(0.0), 1.0),
            ),
            CornerRadius::ZERO,
            Color32::from_rgb(0x2D, 0x2D, 0x31),
        );
    }

    let scroll_rect = Rect::from_min_max(
        Pos2::new(body_rect.min.x, if active_sub == 0 { sep_y + 1.0 } else { seg_rect.max.y + 4.0 }),
        Pos2::new(body_rect.max.x, (body_rect.max.y - 4.0).max(sep_y + 1.0)),
    );

    if active_sub != 0 {
        render_voice_changer_sub_tab(ui, scroll_rect, panel_bg, editor_icons, cleartype_text, uv);
        return AudioInspectorFeedback::default();
    }

    render_audio_basic_scroll_body(
        ui,
        scroll_rect,
        state,
        scroll_y,
        normalize_progress_pct,
        enhance_voice_progress_pct,
        isolate_voice_progress_pct,
        audio_translator_progress_pct,
        false,
        panel_bg,
        editor_icons,
        cleartype_text,
        uv,
    )
}

#[allow(clippy::too_many_arguments)]
fn render_audio_basic_scroll_body(
    ui: &mut egui::Ui,
    scroll_rect: Rect,
    state: &mut EditorWorkspaceState,
    scroll_y: &mut f32,
    normalize_progress_pct: Option<u8>,
    enhance_voice_progress_pct: Option<f32>,
    isolate_voice_progress_pct: Option<f32>,
    audio_translator_progress_pct: Option<f32>,
    is_audio_clip: bool,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
) -> AudioInspectorFeedback {
    let mut feedback = AudioInspectorFeedback::default();
    // --- `Audio > Basic` scrollable content (`SoundEditSettingSubView.qml` + `PanelSettingsGroup.qml`) ---
    let basic_exp_id = egui::Id::NULL.with("ed_audio_basic_exp");
    let mut basic_exp = ui.ctx().data(|d| d.get_temp::<bool>(basic_exp_id)).unwrap_or(true);
    let snap = state.selected_clip_audio_basic_snapshot();
    let mut basic_on = snap.basic_enabled;

    let enhv_exp_id = egui::Id::NULL.with("ed_audio_enhv_exp");
    let enhv_prev_on_id = egui::Id::NULL.with("ed_audio_enhv_prev_on");
    let prev_enhv_on = ui.ctx().data(|d| d.get_temp::<bool>(enhv_prev_on_id)).unwrap_or(false);
    if snap.enhance_voice && !prev_enhv_on {
        ui.ctx().data_mut(|d| d.insert_temp(enhv_exp_id, true));
    }
    ui.ctx().data_mut(|d| d.insert_temp(enhv_prev_on_id, snap.enhance_voice));
    let enhv_exp = ui.ctx().data(|d| d.get_temp::<bool>(enhv_exp_id)).unwrap_or(false);
    let vtrans_exp_id = egui::Id::NULL.with("ed_audio_vtrans_exp");
    let vtrans_prev_on_id = egui::Id::NULL.with("ed_audio_vtrans_prev_on");
    let prev_vtrans_on = ui.ctx().data(|d| d.get_temp::<bool>(vtrans_prev_on_id)).unwrap_or(false);
    if snap.audio_translator_enabled && !prev_vtrans_on {
        ui.ctx().data_mut(|d| d.insert_temp(vtrans_exp_id, true));
    }
    ui.ctx().data_mut(|d| d.insert_temp(vtrans_prev_on_id, snap.audio_translator_enabled));
    let vtrans_exp = ui.ctx().data(|d| d.get_temp::<bool>(vtrans_exp_id)).unwrap_or(false);
    let iso_exp_id = egui::Id::NULL.with("ed_audio_iso_exp");
    let iso_prev_on_id = egui::Id::NULL.with("ed_audio_iso_prev_on");
    let prev_iso_on = ui.ctx().data(|d| d.get_temp::<bool>(iso_prev_on_id)).unwrap_or(false);
    if snap.isolate_voice && !prev_iso_on {
        ui.ctx().data_mut(|d| d.insert_temp(iso_exp_id, true));
    }
    ui.ctx().data_mut(|d| d.insert_temp(iso_prev_on_id, snap.isolate_voice));
    let iso_exp = ui.ctx().data(|d| d.get_temp::<bool>(iso_exp_id)).unwrap_or(false);
    let fill_exp_id = egui::Id::NULL.with("ed_audio_fill_exp");
    let fill_prev_on_id = egui::Id::NULL.with("ed_audio_fill_prev_on");
    let prev_fill_on = ui.ctx().data(|d| d.get_temp::<bool>(fill_prev_on_id)).unwrap_or(false);
    if snap.fill_channel_enabled && !prev_fill_on {
        ui.ctx().data_mut(|d| d.insert_temp(fill_exp_id, true));
    }
    ui.ctx().data_mut(|d| d.insert_temp(fill_prev_on_id, snap.fill_channel_enabled));
    let fill_exp = ui.ctx().data(|d| d.get_temp::<bool>(fill_exp_id)).unwrap_or(false);
    let vtrans_body_h = if !vtrans_exp {
        0.0
    } else if is_audio_clip {
        152.0
    } else {
        186.0
    };
    let total_h = 16.0
        + if basic_exp { 176.0 } else { 38.0 }
        + 86.0
        + if enhv_exp { 106.0 } else { 54.0 }
        + if vtrans_exp { 48.0 + vtrans_body_h } else { 54.0 }
        + 55.0
        + if iso_exp { 93.0 } else { 55.0 }
        + if fill_exp { 93.0 } else { 55.0 }
        + 16.0;
    let max_scroll = (total_h - scroll_rect.height()).max(0.0);
    if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| scroll_rect.contains(p))) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.1 {
            *scroll_y = (*scroll_y - dy).clamp(0.0, max_scroll);
        }
    } else {
        *scroll_y = scroll_y.clamp(0.0, max_scroll);
    }

    let left_x = (scroll_rect.min.x + 12.0).round();
    let right_x = (scroll_rect.max.x - 12.0).round();
    let content_w = (right_x - left_x).max(120.0);
    let div_color = Color32::from_rgb(0x37, 0x37, 0x37);
    // `VEKeyFrame.qml:75` & `PanelSettingsGroup.qml:392`: `width: 32`.
    let kf_w = 32.0;

    ui.scope_builder(egui::UiBuilder::new().max_rect(scroll_rect), |ui| {
        ui.set_clip_rect(scroll_rect);
        // `SoundEditSettingSubView.qml:211`: `contentColumn.y = root.rowSpacing = 16`.
        let mut y = (scroll_rect.min.y + 16.0 - *scroll_y).round();

        // 1. `Basic ▲` header (`PanelSettingsGroup.qml`: `titleBar.height = 22`, `spacing = 8`).
        let hdr_cy = (y + 11.0).round();
        let chk_rect = Rect::from_min_size(Pos2::new(left_x, (hdr_cy - 6.0).round()), Vec2::splat(12.0));
        let prev_basic_on = basic_on;
        paint_checkbox_hit(ui, "ed_audio_basic_c", chk_rect, scroll_rect, &mut basic_on);
        if basic_on != prev_basic_on {
            let _ = state.set_selected_clip_audio_basic_enabled(basic_on);
        }

        let lbl_x = (chk_rect.max.x + 8.0).round();
        let lbl_w = cleartype_text.measure_width(ui, "Basic", 11.5, CtWeight::SemiBold, rgb(EditorPalette::TEXT_PRIMARY), panel_bg);
        let fold_hit = Rect::from_min_size(Pos2::new(lbl_x, y), Vec2::new(lbl_w + 18.0, 22.0)).intersect(scroll_rect);
        if fold_hit.is_positive() {
            let r = ui.interact(fold_hit, egui::Id::NULL.with("ed_audio_basic_fold"), Sense::click());
            if r.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if r.clicked() {
                basic_exp = !basic_exp;
                ui.ctx().data_mut(|d| d.insert_temp(basic_exp_id, basic_exp));
            }
        }
        cleartype_text.paint_left_center_w(ui, Pos2::new(lbl_x, hdr_cy), "Basic", 11.5, CtWeight::SemiBold, rgb(EditorPalette::TEXT_PRIMARY), panel_bg);
        paint_caret(ui.painter(), Pos2::new((lbl_x + lbl_w + 7.0).round(), hdr_cy), basic_exp, Color32::from_rgb(0x9A, 0x9A, 0xA2));

        let kfr = Rect::from_min_size(Pos2::new(right_x - kf_w, (hdr_cy - 11.0).round()), Vec2::new(kf_w, 22.0));
        match paint_audio_keyframe_cluster(
            ui,
            "ed_audio_basic_kf_hdr",
            kfr,
            scroll_rect,
            basic_on && snap.has_clip,
            snap.kf,
        ) {
            AudioKfClick::None => {}
            AudioKfClick::Prev => {
                let _ = state.jump_selected_clip_volume_keyframe(false);
            }
            AudioKfClick::Toggle => {
                let _ = state.toggle_selected_clip_volume_keyframe();
            }
            AudioKfClick::Next => {
                let _ = state.jump_selected_clip_volume_keyframe(true);
            }
        }
        // `PanelSettingsGroup.qml:385`: `rightBtns.spacing = 8` (`18×18` reset icon `8px` left of `< ◇ >`).
        let rr = Rect::from_min_size(Pos2::new((kfr.min.x - 8.0 - 18.0).round(), (hdr_cy - 9.0).round()), Vec2::splat(18.0));
        let r_hit = rr.intersect(scroll_rect);
        let r_resp = if r_hit.is_positive() {
            Some(
                ui.interact(
                    r_hit,
                    egui::Id::NULL.with("ed_audio_basic_rst"),
                    if basic_on { Sense::click() } else { Sense::hover() },
                )
                .on_hover_text("Reset"),
            )
        } else {
            None
        };
        if basic_on && r_resp.as_ref().is_some_and(egui::Response::hovered) {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if basic_on && r_resp.as_ref().is_some_and(egui::Response::clicked) {
            let _ = state.reset_selected_clip_audio_basic();
        }
        ui.painter().image(
            editor_icons.insp_reset.id(),
            rr,
            uv,
            if basic_on {
                if r_resp.as_ref().is_some_and(egui::Response::hovered) {
                    Color32::WHITE
                } else {
                    Color32::from_rgb(0xCC, 0xCC, 0xD2)
                }
            } else {
                Color32::from_rgba_unmultiplied(0xC8, 0xC8, 0xCE, 76)
            },
        );
        // `PanelSettingsGroup.qml:26`: `dataY: titleHeight (22) + 16 = 38`.
        y += 38.0;

        if basic_exp {
            let snap_now = state.selected_clip_audio_basic_snapshot();
            let max_fade = snap_now.max_fade_secs.clamp(0.1, AUDIO_FADE_MAX_SECS);
            // 1. `Volume` (`-60..+20 dB`, `0.0dB` DualWay origin at 75%, interactive `KFTypeVolume` `< ◇ >`).
            let (vol_change, vol_kf_click) = paint_audio_basic_slider_row(
                ui,
                "ed_audio_vol",
                "Volume",
                snap_now.volume_db,
                VOLUME_DB_MIN,
                VOLUME_DB_MAX,
                0.0,
                true,
                "dB",
                basic_on,
                true,
                snap_now.kf,
                left_x,
                right_x,
                &mut y,
                scroll_rect,
                panel_bg,
                cleartype_text,
            );
            if let Some((nv, record_undo)) = vol_change {
                let _ = state.set_selected_clip_volume_db(nv, record_undo);
            }
            match vol_kf_click {
                AudioKfClick::None => {}
                AudioKfClick::Prev => {
                    let _ = state.jump_selected_clip_volume_keyframe(false);
                }
                AudioKfClick::Toggle => {
                    let _ = state.toggle_selected_clip_volume_keyframe();
                }
                AudioKfClick::Next => {
                    let _ = state.jump_selected_clip_volume_keyframe(true);
                }
            }
            // 2. `Fade in` (`0..min(10s, clip_dur)`, `keyFrameEnabled: false` per `SoundEditSettingSubView.qml:373`).
            let (fi_change, _) = paint_audio_basic_slider_row(
                ui,
                "ed_audio_fade_in",
                "Fade in",
                snap_now.fade_in_secs,
                0.0,
                max_fade,
                0.0,
                false,
                "s",
                basic_on,
                false,
                AudioVolumeKfStatus::default(),
                left_x,
                right_x,
                &mut y,
                scroll_rect,
                panel_bg,
                cleartype_text,
            );
            if let Some((nv, record_undo)) = fi_change {
                let _ = state.set_selected_clip_fade_in_secs(nv, record_undo);
            }
            // 3. `Fade out` (`0..min(10s, clip_dur)`, `keyFrameEnabled: false` per `SoundEditSettingSubView.qml:415`).
            let (fo_change, _) = paint_audio_basic_slider_row(
                ui,
                "ed_audio_fade_out",
                "Fade out",
                snap_now.fade_out_secs,
                0.0,
                max_fade,
                0.0,
                false,
                "s",
                basic_on,
                false,
                AudioVolumeKfStatus::default(),
                left_x,
                right_x,
                &mut y,
                scroll_rect,
                panel_bg,
                cleartype_text,
            );
            if let Some((nv, record_undo)) = fo_change {
                let _ = state.set_selected_clip_fade_out_secs(nv, record_undo);
            }
            y += 8.0;
        }

        // 2. `Normalize loudness` (`SoundEditSettingSubView.qml:444-491`, `LoudnessViewModel`):
        //    - Divider -> `16px` top gap -> `22px` titleBar (`checkbox + Normalize loudness + Pro diamond`,
        //      plus right-aligned `"Processing XX%"` while analyzing, aligned left of `32px` keyframe column)
        //    - `4px` gap -> `standaloneUnderSummary`:
        //      * Checked & finished: `"Normalized loudness to -23 LUFS"` (1 line -> `72px` divider-to-divider)
        //      * Unchecked / processing: `"Normalize the loudness of the selected clip or clips to a target level."`
        ui.painter().rect_filled(Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, 1.0)), CornerRadius::ZERO, div_color);
        y += 16.0;
        let norm_snap = state.selected_clip_audio_basic_snapshot();
        let mut norm_on = norm_snap.normalize_loudness;
        let prev_norm = norm_on;
        let n_cy = (y + 11.0).round();
        let n_chk = Rect::from_min_size(Pos2::new(left_x, (n_cy - 6.0).round()), Vec2::splat(12.0));
        paint_checkbox_hit(ui, "ed_audio_norm_c", n_chk, scroll_rect, &mut norm_on);
        if norm_on != prev_norm {
            let _ = state.set_selected_clip_normalize_loudness(norm_on);
        }
        let n_lbl_x = (n_chk.max.x + 8.0).round();
        let n_lbl_w = cleartype_text.measure_width(ui, "Normalize loudness", 11.5, CtWeight::SemiBold, rgb(EditorPalette::TEXT_PRIMARY), panel_bg);
        cleartype_text.paint_left_center_w(ui, Pos2::new(n_lbl_x, n_cy), "Normalize loudness", 11.5, CtWeight::SemiBold, rgb(EditorPalette::TEXT_PRIMARY), panel_bg);
        ui.painter().image(
            editor_icons.proj_vip_diamond.id(),
            Rect::from_min_size(Pos2::new((n_lbl_x + n_lbl_w + 6.0).round(), (n_cy - 7.0).round()), Vec2::splat(14.0)),
            uv,
            Color32::WHITE,
        );
        let desc_fg = Color32::from_rgb(0x88, 0x88, 0x90);
        if norm_on {
            if let Some(pct) = normalize_progress_pct {
                let proc_txt = format!("Processing {}%", pct.min(100));
                let pw = cleartype_text.measure_width(ui, &proc_txt, 11.0, CtWeight::Regular, desc_fg, panel_bg);
                // `PanelSettingsGroup.qml`: `alignKeyFrame: true` reserves `32px` + `8px` spacing on right.
                let px = (right_x - 40.0 - pw).max(n_lbl_x + n_lbl_w + 26.0).round();
                cleartype_text.paint_left_center_w(ui, Pos2::new(px, n_cy), &proc_txt, 11.0, CtWeight::Regular, desc_fg, panel_bg);
            }
        }
        let norm_done = norm_on && normalize_progress_pct.is_none_or(|p| p >= 100);
        let norm_desc_owned;
        let norm_desc: &str = if norm_done {
            let target_int = norm_snap.target_loudness_lufs.round() as i32;
            norm_desc_owned = format!("Normalized loudness to {target_int} LUFS");
            &norm_desc_owned
        } else {
            "Normalize the loudness of the selected clip or clips to a target level."
        };
        let (dl1, dl2) = wrap_two_lines(ui, cleartype_text, norm_desc, 11.0, content_w, panel_bg);
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new(left_x, (n_cy + 22.0).round()),
            &dl1,
            11.0,
            CtWeight::Regular,
            desc_fg,
            panel_bg,
        );
        if let Some(second) = dl2 {
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(left_x, (n_cy + 36.0).round()),
                &second,
                11.0,
                CtWeight::Regular,
                desc_fg,
                panel_bg,
            );
            y += 70.0;
        } else {
            y += 56.0;
        }

        // 3. 5 collapsible rows below `Normalize loudness` (`Enhance voice`, `Audio/Video translator`,
        //    `Reduce noise`, `Isolate voice`, `Fill channel`).
        for (idx, sec) in AUDIO_SECTIONS.iter().enumerate() {
            let sec_div_y = y.round();
            ui.painter().rect_filled(Rect::from_min_size(Pos2::new(left_x, sec_div_y), Vec2::new(content_w, 1.0)), CornerRadius::ZERO, div_color);
            if idx == 0 {
                // CapCut 10.0 `SoundEditSettingSubView.qml:497-658` (`vocalBeautifyGroup`):
                // Exact divider-to-divider geometry (`media_1797951136135_3decae13.png`):
                // `16px` top gap + `22px` titleBar (`row_cy = y + 27`) -> collapsed `54px`,
                // expanded `106px` (`Intensity` label at `y+60`, `22px` `VEDegreeSlider` + `VESpinBox` at `y+67..89`, `17px` bottom gap).
                let row_cy = (sec_div_y + 27.0).round();
                let enh_snap = state.selected_clip_audio_basic_snapshot();
                let prev_checked = enh_snap.enhance_voice;
                let mut checked = prev_checked;
                let cr = Rect::from_min_size(Pos2::new(left_x, (row_cy - 6.0).round()), Vec2::splat(12.0));
                paint_checkbox_hit(ui, "ed_audio_s_0", cr, scroll_rect, &mut checked);
                if checked != prev_checked {
                    let _ = state.set_selected_clip_enhance_voice(checked);
                    if checked {
                        ui.ctx().data_mut(|d| d.insert_temp(enhv_exp_id, true));
                    }
                }
                let mut tx = (cr.max.x + 8.0).round();
                let lw = cleartype_text.measure_width(ui, sec.label, 11.5, CtWeight::SemiBold, rgb(EditorPalette::TEXT_PRIMARY), panel_bg);
                cleartype_text.paint_left_center_w(ui, Pos2::new(tx, row_cy), sec.label, 11.5, CtWeight::SemiBold, rgb(EditorPalette::TEXT_PRIMARY), panel_bg);
                let title_end_x = tx + lw;
                tx += lw + 6.0;

                // `?` help icon with CapCut 10.0 `pc_voice_improve_pro` hover tooltip.
                let help_r = Rect::from_min_size(Pos2::new(tx.round(), (row_cy - 5.5).round()), Vec2::splat(11.0));
                let help_hit = help_r.expand(2.0).intersect(scroll_rect);
                let help_hovered = if help_hit.is_positive() {
                    let hr = ui
                        .interact(help_hit, egui::Id::NULL.with("ed_audio_enhv_help"), Sense::hover())
                        .on_hover_text(ENHANCE_VOICE_HELP_HINT);
                    hr.hovered()
                } else {
                    false
                };
                ui.painter().image(
                    editor_icons.help_tip.id(),
                    help_r,
                    uv,
                    if help_hovered {
                        Color32::from_rgb(0xCC, 0xCC, 0xD2)
                    } else {
                        Color32::from_rgb(0x88, 0x88, 0x90)
                    },
                );
                tx += 16.0;

                // Pro diamond badge (`proj_vip_diamond`).
                ui.painter().image(
                    editor_icons.proj_vip_diamond.id(),
                    Rect::from_min_size(Pos2::new(tx.round(), (row_cy - 7.0).round()), Vec2::splat(14.0)),
                    uv,
                    Color32::WHITE,
                );
                tx += 18.0;

                // Expand/collapse caret (`▲` when expanded, `▼` when collapsed).
                paint_caret(ui.painter(), Pos2::new((tx + 2.0).round(), row_cy), enhv_exp, Color32::from_rgb(0x98, 0x98, 0xA0));
                let header_end_x = tx + 10.0;

                // Right-aligned Reset button (`18×18`, flush with `right_x`, aligned to spinbox right edge).
                let rr = Rect::from_min_size(Pos2::new((right_x - 18.0).round(), (row_cy - 9.0).round()), Vec2::splat(18.0));
                let rhit = rr.intersect(scroll_rect);
                let rresp = if rhit.is_positive() {
                    Some(
                        ui.interact(
                            rhit,
                            egui::Id::NULL.with(("ed_audio_sec_rst", 0usize)),
                            if checked { Sense::click() } else { Sense::hover() },
                        )
                        .on_hover_text("Reset"),
                    )
                } else {
                    None
                };
                let rtint = if checked && rresp.as_ref().is_some_and(egui::Response::hovered) {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    Color32::WHITE
                } else if checked {
                    Color32::from_rgb(0xDC, 0xDC, 0xE2)
                } else {
                    Color32::from_rgba_unmultiplied(0xC8, 0xC8, 0xCE, 95)
                };
                ui.painter().image(editor_icons.insp_reset.id(), rr, uv, rtint);
                if checked && rresp.is_some_and(|r| r.clicked()) {
                    let _ = state.reset_selected_clip_enhance_voice();
                }

                // Live progress summary `"Enhancing voice... 7.8%"` (`8px` left of Reset icon, `f_028.png`).
                if checked {
                    if let Some(pct) = enhance_voice_progress_pct {
                        let proc_txt = format!("Enhancing voice... {:.1}%", pct.clamp(0.0, 99.9));
                        let pw = cleartype_text.measure_width(ui, &proc_txt, 11.0, CtWeight::Regular, desc_fg, panel_bg);
                        let px = (rr.min.x - 8.0 - pw).max(header_end_x + 6.0).round();
                        cleartype_text.paint_left_center_w(ui, Pos2::new(px, row_cy), &proc_txt, 11.0, CtWeight::Regular, desc_fg, panel_bg);
                    }
                }

                // Click title/diamond/caret (excluding `?` help icon) to fold/unfold.
                let fold_left = Rect::from_min_max(Pos2::new(cr.max.x + 6.0, sec_div_y + 14.0), Pos2::new(title_end_x + 4.0, sec_div_y + 40.0)).intersect(scroll_rect);
                let fold_right = Rect::from_min_max(Pos2::new(help_r.max.x + 3.0, sec_div_y + 14.0), Pos2::new(header_end_x + 6.0, sec_div_y + 40.0)).intersect(scroll_rect);
                let mut fold_clicked = false;
                if fold_left.is_positive() {
                    let fr = ui.interact(fold_left, egui::Id::NULL.with("ed_audio_fold_enhv_l"), Sense::click());
                    if fr.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    fold_clicked |= fr.clicked();
                }
                if fold_right.is_positive() {
                    let fr = ui.interact(fold_right, egui::Id::NULL.with("ed_audio_fold_enhv_r"), Sense::click());
                    if fr.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    fold_clicked |= fr.clicked();
                }
                if fold_clicked {
                    ui.ctx().data_mut(|d| d.insert_temp(enhv_exp_id, !enhv_exp));
                }

                if enhv_exp {
                    let cur_int = state.selected_clip_audio_basic_snapshot().enhance_voice_intensity;
                    if let Some((new_int, record_undo)) = paint_enhance_voice_degree_slider_row(
                        ui,
                        sec_div_y,
                        left_x,
                        right_x,
                        checked,
                        cur_int,
                        scroll_rect,
                        panel_bg,
                        cleartype_text,
                    ) {
                        let _ = state.set_selected_clip_enhance_voice_intensity(new_int, record_undo);
                    }
                    y = sec_div_y + 106.0;
                } else {
                    y = sec_div_y + 54.0;
                }
                continue;
            }
            if idx == 2 {
                // CapCut 10.0 `SoundEditSettingSubView.qml:755-788` (`denoiseSwitch` / `Reduce noise`):
                // Exact pixel-audited divider-to-divider height `55px` (`media_1797981830776_dd6cec5d.png`:
                // dividers `y=6` & `y=61`, `12×12` cyan checkbox `y=28..39` -> `row_cy = sec_div_y + 27.5`),
                // `SemiBold` title + `14×14` Pro diamond, non-collapsible, no Reset/Keyframe,
                // multi-clip mixed summary `"Not turned on for all clips"` (`pc_partially_open`).
                let row_cy = (sec_div_y + 27.5).round();
                let rn_snap = state.selected_clip_audio_basic_snapshot();
                let prev_checked = rn_snap.reduce_noise;
                let mut checked = prev_checked;
                let cr = Rect::from_min_size(Pos2::new(left_x, (row_cy - 6.0).round()), Vec2::splat(12.0));
                paint_checkbox_hit(ui, "ed_audio_s_2", cr, scroll_rect, &mut checked);
                if checked != prev_checked {
                    let _ = state.set_selected_clip_reduce_noise(checked);
                }
                let tx = (cr.max.x + 8.0).round();
                let lw = cleartype_text.measure_width(ui, sec.label, 11.5, CtWeight::SemiBold, rgb(EditorPalette::TEXT_PRIMARY), panel_bg);
                cleartype_text.paint_left_center_w(ui, Pos2::new(tx, row_cy), sec.label, 11.5, CtWeight::SemiBold, rgb(EditorPalette::TEXT_PRIMARY), panel_bg);
                let badge_x = (tx + lw + 6.0).round();
                ui.painter().image(
                    editor_icons.proj_vip_diamond.id(),
                    Rect::from_min_size(Pos2::new(badge_x, (row_cy - 7.0).round()), Vec2::splat(14.0)),
                    uv,
                    Color32::WHITE,
                );
                if rn_snap.reduce_noise_mixed {
                    let mix_txt = "Not turned on for all clips";
                    let mw = cleartype_text.measure_width(ui, mix_txt, 11.0, CtWeight::Regular, desc_fg, panel_bg);
                    let mx = (right_x - 40.0 - mw).max(badge_x + 20.0).round();
                    cleartype_text.paint_left_center_w(ui, Pos2::new(mx, row_cy), mix_txt, 11.0, CtWeight::Regular, desc_fg, panel_bg);
                }
                y = sec_div_y + 55.0;
                continue;
            }
            if idx == 1 {
                // CapCut 10.0 `AITranslateGroup.qml` (`Audio translator` on Audio clips,
                // `Video translator` on Video clips; verified `f_075`, `f_080`, `f_084`, `f_100`, `f_115`).
                let row_cy = (sec_div_y + 27.0).round();
                let at_snap = state.selected_clip_audio_basic_snapshot();
                let prev_checked = at_snap.audio_translator_enabled;
                let mut checked = prev_checked;
                let cr = Rect::from_min_size(Pos2::new(left_x, (row_cy - 6.0).round()), Vec2::splat(12.0));
                paint_checkbox_hit(ui, "ed_audio_s_1", cr, scroll_rect, &mut checked);
                if checked != prev_checked {
                    let target_on = at_snap.audio_translator_mixed || checked;
                    let _ = state.set_selected_clip_audio_translator_enabled(target_on);
                    if target_on {
                        ui.ctx().data_mut(|d| d.insert_temp(vtrans_exp_id, true));
                    }
                }

                let sec_label = if is_audio_clip {
                    "Audio translator"
                } else {
                    "Video translator"
                };
                let mut tx = (cr.max.x + 8.0).round();
                let lw = cleartype_text.measure_width(ui, sec_label, 11.5, CtWeight::SemiBold, rgb(EditorPalette::TEXT_PRIMARY), panel_bg);
                cleartype_text.paint_left_center_w(ui, Pos2::new(tx, row_cy), sec_label, 11.5, CtWeight::SemiBold, rgb(EditorPalette::TEXT_PRIMARY), panel_bg);
                let title_end_x = tx + lw;
                tx += lw + 6.0;

                // `AITranslateGroup.qml:26`: `useHelp: aiTranslateViewModel.isAudio ? false : true`
                let mut help_r = Rect::NOTHING;
                if !is_audio_clip {
                    help_r = Rect::from_min_size(Pos2::new(tx.round(), (row_cy - 5.5).round()), Vec2::splat(11.0));
                    let help_hit = help_r.expand(2.0).intersect(scroll_rect);
                    let help_hovered = if help_hit.is_positive() {
                        ui.interact(help_hit, egui::Id::NULL.with("ed_audio_vtrans_help"), Sense::hover())
                            .on_hover_text("Translate speech in your video to another language")
                            .hovered()
                    } else {
                        false
                    };
                    ui.painter().image(
                        editor_icons.help_tip.id(),
                        help_r,
                        uv,
                        if help_hovered {
                            Color32::from_rgb(0xCC, 0xCC, 0xD2)
                        } else {
                            Color32::from_rgb(0x88, 0x88, 0x90)
                        },
                    );
                    tx += 16.0;
                }

                // Pro diamond badge (`proj_vip_diamond`).
                ui.painter().image(
                    editor_icons.proj_vip_diamond.id(),
                    Rect::from_min_size(Pos2::new(tx.round(), (row_cy - 7.0).round()), Vec2::splat(14.0)),
                    uv,
                    Color32::WHITE,
                );
                tx += 18.0;

                // Expand/collapse caret (`▲` when expanded, `▼` when collapsed).
                paint_caret(ui.painter(), Pos2::new((tx + 2.0).round(), row_cy), vtrans_exp, Color32::from_rgb(0x98, 0x98, 0xA0));
                let header_end_x = tx + 10.0;

                // Right side (`AITranslateGroup.qml:25,35-38`):
                // While running (`audio_translator_progress_pct`), show `"Translate your media... XX.X %"`
                // and hide the `Reset` icon (`f_100.png`); when idle/done, show `18×18` `Reset` (`f_115.png`).
                if let Some(pct) = audio_translator_progress_pct {
                    let proc_txt = format!("Translate your media... {:.1} %", pct.clamp(0.0, 99.9));
                    let pw = cleartype_text.measure_width(ui, &proc_txt, 11.0, CtWeight::Regular, desc_fg, panel_bg);
                    let px = (right_x - pw).max(header_end_x + 6.0).round();
                    cleartype_text.paint_left_center_w(ui, Pos2::new(px, row_cy), &proc_txt, 11.0, CtWeight::Regular, desc_fg, panel_bg);
                } else if at_snap.audio_translator_mixed {
                    let mix_txt = "Not turned on for all clips";
                    let mw = cleartype_text.measure_width(ui, mix_txt, 11.0, CtWeight::Regular, desc_fg, panel_bg);
                    let mx = (right_x - mw).max(header_end_x + 6.0).round();
                    cleartype_text.paint_left_center_w(ui, Pos2::new(mx, row_cy), mix_txt, 11.0, CtWeight::Regular, desc_fg, panel_bg);
                } else {
                    let rr = Rect::from_min_size(Pos2::new((right_x - 18.0).round(), (row_cy - 9.0).round()), Vec2::splat(18.0));
                    let rhit = rr.intersect(scroll_rect);
                    let rresp = if rhit.is_positive() {
                        Some(
                            ui.interact(
                                rhit,
                                egui::Id::NULL.with(("ed_audio_sec_rst", 1usize)),
                                if checked { Sense::click() } else { Sense::hover() },
                            )
                            .on_hover_text("Reset"),
                        )
                    } else {
                        None
                    };
                    let rtint = if checked && rresp.as_ref().is_some_and(egui::Response::hovered) {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        Color32::WHITE
                    } else if checked {
                        Color32::from_rgb(0xDC, 0xDC, 0xE2)
                    } else {
                        Color32::from_rgba_unmultiplied(0xC8, 0xC8, 0xCE, 95)
                    };
                    ui.painter().image(editor_icons.insp_reset.id(), rr, uv, rtint);
                    if checked && rresp.is_some_and(|r| r.clicked()) {
                        let _ = state.reset_selected_clip_audio_translator();
                    }
                }

                // Click title/diamond/caret (excluding `?` help icon) to fold/unfold.
                let fold_left = Rect::from_min_max(
                    Pos2::new(cr.max.x + 6.0, sec_div_y + 14.0),
                    Pos2::new(if is_audio_clip { header_end_x + 6.0 } else { title_end_x + 4.0 }, sec_div_y + 40.0),
                )
                .intersect(scroll_rect);
                let mut fold_clicked = false;
                if fold_left.is_positive() {
                    let fr = ui.interact(fold_left, egui::Id::NULL.with("ed_audio_fold_vtrans_l"), Sense::click());
                    if fr.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    fold_clicked |= fr.clicked();
                }
                if !is_audio_clip {
                    let fold_right = Rect::from_min_max(
                        Pos2::new(help_r.max.x + 3.0, sec_div_y + 14.0),
                        Pos2::new(header_end_x + 6.0, sec_div_y + 40.0),
                    )
                    .intersect(scroll_rect);
                    if fold_right.is_positive() {
                        let fr = ui.interact(fold_right, egui::Id::NULL.with("ed_audio_fold_vtrans_r"), Sense::click());
                        if fr.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        fold_clicked |= fr.clicked();
                    }
                }
                if fold_clicked {
                    ui.ctx().data_mut(|d| d.insert_temp(vtrans_exp_id, !vtrans_exp));
                }

                if vtrans_exp {
                    y = sec_div_y + 48.0;
                    let body_fb = render_video_translator_body(
                        ui,
                        scroll_rect,
                        state,
                        is_audio_clip,
                        audio_translator_progress_pct.is_some(),
                        left_x,
                        right_x,
                        content_w,
                        &mut y,
                        panel_bg,
                        editor_icons,
                        cleartype_text,
                        uv,
                    );
                    feedback.apply_audio_translator |= body_fb.apply_audio_translator;
                    feedback.open_credits_usage |= body_fb.open_credits_usage;
                } else {
                    y = sec_div_y + 54.0;
                }
                continue;
            }
            if idx == 3 {
                // CapCut 10.0 `SoundEditSettingSubView.qml:794-872` (`vocalSeparationGroup` / `Isolate voice`):
                // Exact pixel-audited divider-to-divider geometry (`media_1797986140287_400c2ab7.png`):
                // top divider `sec_div_y`, `12×12` cyan checkbox centered at `row_cy = sec_div_y + 27.5`,
                // `SemiBold` `"Isolate voice"` + purple `"Free"` badge `#877BF4` + caret `▲`/`▼`,
                // right-aligned `"Isolating voice... XX.X%"` while running (`f_058.png`) or
                // `"Not turned on for all clips"` when mixed, collapsed `55px`, expanded `93px`
                // (`22px` full-width `VEComboBox` at `sec_div_y + 55.0` showing `Keep vocal` / `Remove vocal`).
                let row_cy = (sec_div_y + 27.5).round();
                let iso_snap = state.selected_clip_audio_basic_snapshot();
                let prev_checked = iso_snap.isolate_voice;
                let mut checked = prev_checked;
                let cr = Rect::from_min_size(Pos2::new(left_x, (row_cy - 6.0).round()), Vec2::splat(12.0));
                paint_checkbox_hit(ui, "ed_audio_s_3", cr, scroll_rect, &mut checked);
                if checked != prev_checked {
                    let target_on = iso_snap.isolate_voice_mixed || checked;
                    let _ = state.set_selected_clip_isolate_voice(target_on);
                    if target_on {
                        ui.ctx().data_mut(|d| d.insert_temp(iso_exp_id, true));
                    }
                }
                let mut tx = (cr.max.x + 8.0).round();
                let lw = cleartype_text.measure_width(
                    ui,
                    sec.label,
                    11.5,
                    CtWeight::SemiBold,
                    rgb(EditorPalette::TEXT_PRIMARY),
                    panel_bg,
                );
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(tx, row_cy),
                    sec.label,
                    11.5,
                    CtWeight::SemiBold,
                    rgb(EditorPalette::TEXT_PRIMARY),
                    panel_bg,
                );
                tx += lw + 6.0;

                let bfill = Color32::from_rgb(0x87, 0x7B, 0xF4);
                let bw = cleartype_text.measure_width(ui, "Free", 9.5, CtWeight::SemiBold, Color32::WHITE, bfill) + 10.0;
                let br = Rect::from_min_size(Pos2::new(tx.round(), (row_cy - 7.0).round()), Vec2::new(bw.round(), 14.0));
                ui.painter().rect_filled(br, CornerRadius::same(4), bfill);
                cleartype_text.paint_center_w(ui, br.center().round(), "Free", 9.5, CtWeight::SemiBold, Color32::WHITE, bfill);
                tx += br.width() + 5.0;

                paint_caret(
                    ui.painter(),
                    Pos2::new((tx + 2.0).round(), row_cy),
                    iso_exp,
                    Color32::from_rgb(0x98, 0x98, 0xA0),
                );
                let header_end_x = tx + 10.0;

                if iso_snap.isolate_voice_mixed {
                    let mix_txt = "Not turned on for all clips";
                    let mw = cleartype_text.measure_width(ui, mix_txt, 11.0, CtWeight::Regular, desc_fg, panel_bg);
                    let mx = (right_x - mw).max(header_end_x + 6.0).round();
                    cleartype_text.paint_left_center_w(ui, Pos2::new(mx, row_cy), mix_txt, 11.0, CtWeight::Regular, desc_fg, panel_bg);
                } else if let Some(pct) = isolate_voice_progress_pct {
                    let proc_txt = format!("Isolating voice... {:.1}%", pct.clamp(0.0, 99.9));
                    let pw = cleartype_text.measure_width(ui, &proc_txt, 11.0, CtWeight::Regular, desc_fg, panel_bg);
                    let px = (right_x - pw).max(header_end_x + 6.0).round();
                    cleartype_text.paint_left_center_w(ui, Pos2::new(px, row_cy), &proc_txt, 11.0, CtWeight::Regular, desc_fg, panel_bg);
                }

                let fold_hit = Rect::from_min_max(
                    Pos2::new(cr.max.x + 6.0, sec_div_y + 14.0),
                    Pos2::new(header_end_x + 6.0, sec_div_y + 40.0),
                )
                .intersect(scroll_rect);
                if fold_hit.is_positive() {
                    let fr = ui.interact(fold_hit, egui::Id::NULL.with(("ed_audio_fold", 3usize)), Sense::click());
                    if fr.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if fr.clicked() {
                        ui.ctx().data_mut(|d| d.insert_temp(iso_exp_id, !iso_exp));
                    }
                }

                if iso_exp {
                    let iso_now = state.selected_clip_audio_basic_snapshot();
                    let combo_enabled = iso_now.isolate_voice && !iso_now.isolate_voice_mixed;
                    let iso_mode = usize::from(iso_now.isolate_voice_keep);
                    let text_primary = rgb(EditorPalette::TEXT_PRIMARY);
                    let fg = if combo_enabled {
                        text_primary
                    } else {
                        Color32::from_rgba_unmultiplied(text_primary.r(), text_primary.g(), text_primary.b(), 90)
                    };
                    let combo_rect = Rect::from_min_size(
                        Pos2::new(left_x, (sec_div_y + 55.0).round()),
                        Vec2::new(content_w, 22.0),
                    );
                    if let Some(nm) = paint_capcut_combo(
                        ui,
                        "ed_audio_iso_cb",
                        scroll_rect,
                        combo_rect,
                        combo_enabled,
                        iso_mode,
                        iso_now.isolate_voice_mode_mixed,
                        &[0usize, 1],
                        |i| if i == 0 { "Remove vocal" } else { "Keep vocal" },
                        fg,
                        text_primary,
                        cleartype_text,
                    ) {
                        let _ = state.set_selected_clip_isolate_voice_keep(nm == 1);
                    }
                    y = sec_div_y + 93.0;
                } else {
                    y = sec_div_y + 55.0;
                }
                continue;
            }
            // CapCut 10.0 `SoundEditSettingSubView.qml:1016-1091` (`channelConfigGroup` / `Fill channel`):
            // Exact pixel-audited divider-to-divider geometry (`media_1797987517248_f6a4755e.png` &
            // `media_1797987531313_7be2da0c.png`): top divider `sec_div_y`, `12×12` cyan checkbox
            // centered at `row_cy = sec_div_y + 27.5`, `SemiBold` `"Fill channel"` + `?` help icon
            // (`"Fill one channel with the audio from the other channel."`) + caret `▲`/`▼`,
            // right-aligned `18×18` `Reset (↺)` `8px` left of `32px` disabled `< ◇ >` cluster,
            // collapsed `55px`, expanded `93px` (`22px` full-width `VEComboBox` at `sec_div_y + 55.0`
            // listing `None` / `Fill right with left` / `Fill left with right`).
            let _spec_meta_check = (sec.has_help, sec.badge, sec.has_caret, sec.right);
            let row_cy = (sec_div_y + 27.5).round();
            let fc_snap = state.selected_clip_audio_basic_snapshot();
            let prev_checked = fc_snap.fill_channel_enabled;
            let mut checked = prev_checked;
            let cr = Rect::from_min_size(Pos2::new(left_x, (row_cy - 6.0).round()), Vec2::splat(12.0));
            paint_checkbox_hit(ui, "ed_audio_s_4", cr, scroll_rect, &mut checked);
            if checked != prev_checked {
                let target_on = fc_snap.fill_channel_mixed || checked;
                let _ = state.set_selected_clip_fill_channel_enabled(target_on);
                if target_on {
                    ui.ctx().data_mut(|d| d.insert_temp(fill_exp_id, true));
                }
            }

            let mut tx = (cr.max.x + 8.0).round();
            let lw = cleartype_text.measure_width(
                ui,
                sec.label,
                11.5,
                CtWeight::SemiBold,
                rgb(EditorPalette::TEXT_PRIMARY),
                panel_bg,
            );
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(tx, row_cy),
                sec.label,
                11.5,
                CtWeight::SemiBold,
                rgb(EditorPalette::TEXT_PRIMARY),
                panel_bg,
            );
            let title_end_x = tx + lw;
            tx += lw + 6.0;

            let mut help_r = Rect::NOTHING;
            if sec.has_help {
                help_r = Rect::from_min_size(Pos2::new(tx.round(), (row_cy - 5.5).round()), Vec2::splat(11.0));
                let help_hit = help_r.expand(2.0).intersect(scroll_rect);
                let help_hovered = if help_hit.is_positive() {
                    ui.interact(help_hit, egui::Id::NULL.with("ed_audio_fill_help"), Sense::hover())
                        .on_hover_text(FILL_CHANNEL_HELP_HINT)
                        .hovered()
                } else {
                    false
                };
                ui.painter().image(
                    editor_icons.help_tip.id(),
                    help_r,
                    uv,
                    if help_hovered {
                        Color32::from_rgb(0xCC, 0xCC, 0xD2)
                    } else {
                        Color32::from_rgb(0x88, 0x88, 0x90)
                    },
                );
                tx += 15.0;
            }
            if sec.has_caret {
                paint_caret(
                    ui.painter(),
                    Pos2::new((tx + 2.0).round(), row_cy),
                    fill_exp,
                    Color32::from_rgb(0x98, 0x98, 0xA0),
                );
            }
            let header_end_x = tx + 10.0;

            // Right cluster (`alignKeyFrame: true` + `useReset: true`):
            // Disabled `< ◇ >` (`32px`) at `right_x` + `8px` gap + `18×18` Reset (`↺`).
            let kfr = Rect::from_min_size(Pos2::new(right_x - kf_w, (row_cy - 11.0).round()), Vec2::new(kf_w, 22.0));
            let _ = paint_audio_keyframe_cluster(
                ui,
                "ed_audio_fill_kf_disabled",
                kfr,
                scroll_rect,
                false,
                AudioVolumeKfStatus::default(),
            );
            let reset_enabled = checked && !fc_snap.fill_channel_mixed;
            let rr = Rect::from_min_size(Pos2::new((kfr.min.x - 8.0 - 18.0).round(), (row_cy - 9.0).round()), Vec2::splat(18.0));
            let rhit = rr.intersect(scroll_rect);
            let rresp = if rhit.is_positive() {
                Some(
                    ui.interact(
                        rhit,
                        egui::Id::NULL.with(("ed_audio_sec_rst_kf", 4usize)),
                        if reset_enabled { Sense::click() } else { Sense::hover() },
                    )
                    .on_hover_text("Reset"),
                )
            } else {
                None
            };
            let rtint = if reset_enabled && rresp.as_ref().is_some_and(egui::Response::hovered) {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::WHITE
            } else if reset_enabled {
                Color32::from_rgb(0xDC, 0xDC, 0xE2)
            } else {
                Color32::from_rgba_unmultiplied(0xC8, 0xC8, 0xCE, 95)
            };
            ui.painter().image(editor_icons.insp_reset.id(), rr, uv, rtint);
            if reset_enabled && rresp.is_some_and(|r| r.clicked()) {
                let _ = state.reset_selected_clip_fill_channel();
            }

            if fc_snap.fill_channel_mixed {
                let mix_txt = "Not turned on for all clips";
                let mw = cleartype_text.measure_width(ui, mix_txt, 11.0, CtWeight::Regular, desc_fg, panel_bg);
                let mx = (rr.min.x - 8.0 - mw).max(header_end_x + 6.0).round();
                cleartype_text.paint_left_center_w(ui, Pos2::new(mx, row_cy), mix_txt, 11.0, CtWeight::Regular, desc_fg, panel_bg);
            }

            // Click title or caret (excluding `?` help icon) to fold/unfold.
            let fold_left = Rect::from_min_max(
                Pos2::new(cr.max.x + 6.0, sec_div_y + 14.0),
                Pos2::new(title_end_x + 4.0, sec_div_y + 40.0),
            )
            .intersect(scroll_rect);
            let fold_right = Rect::from_min_max(
                Pos2::new(help_r.max.x + 3.0, sec_div_y + 14.0),
                Pos2::new(header_end_x + 6.0, sec_div_y + 40.0),
            )
            .intersect(scroll_rect);
            let mut fold_clicked = false;
            if fold_left.is_positive() {
                let fr = ui.interact(fold_left, egui::Id::NULL.with("ed_audio_fold_fill_l"), Sense::click());
                if fr.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                fold_clicked |= fr.clicked();
            }
            if fold_right.is_positive() {
                let fr = ui.interact(fold_right, egui::Id::NULL.with("ed_audio_fold_fill_r"), Sense::click());
                if fr.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                fold_clicked |= fr.clicked();
            }
            if fold_clicked {
                ui.ctx().data_mut(|d| d.insert_temp(fill_exp_id, !fill_exp));
            }

            if fill_exp {
                let fc_now = state.selected_clip_audio_basic_snapshot();
                let combo_enabled = fc_now.fill_channel_enabled && !fc_now.fill_channel_mixed;
                let text_primary = rgb(EditorPalette::TEXT_PRIMARY);
                let fg = if combo_enabled {
                    text_primary
                } else {
                    Color32::from_rgba_unmultiplied(text_primary.r(), text_primary.g(), text_primary.b(), 77)
                };
                let combo_rect = Rect::from_min_size(
                    Pos2::new(left_x, (sec_div_y + 55.0).round()),
                    Vec2::new(content_w, 22.0),
                );
                if let Some(nm) = paint_capcut_combo(
                    ui,
                    "ed_audio_fill_cb",
                    scroll_rect,
                    combo_rect,
                    combo_enabled,
                    fc_now.fill_channel_mode,
                    fc_now.fill_channel_mode_mixed,
                    &AudioFillChannelMode::ALL,
                    AudioFillChannelMode::label,
                    fg,
                    text_primary,
                    cleartype_text,
                ) {
                    let _ = state.set_selected_clip_fill_channel_mode(nm);
                }
                y = sec_div_y + 93.0;
            } else {
                y = sec_div_y + 55.0;
            }
        }

        // Floating right-edge overlay scrollbar when content overflows.
        if max_scroll > 0.5 {
            let track_h = (scroll_rect.height() - 16.0).max(20.0);
            let ratio = (scroll_rect.height() / total_h).clamp(0.14, 0.9);
            let thumb_h = (track_h * ratio).max(24.0);
            let t = (*scroll_y / max_scroll).clamp(0.0, 1.0);
            let ty = scroll_rect.min.y + 8.0 + t * (track_h - thumb_h);
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(scroll_rect.max.x - 6.0, ty), Vec2::new(4.0, thumb_h)),
                CornerRadius::same(2),
                Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 76),
            );
        }
    });
    feedback
}

#[allow(clippy::too_many_arguments)]
fn render_video_translator_body(
    ui: &mut egui::Ui,
    scroll_rect: Rect,
    state: &mut EditorWorkspaceState,
    is_audio_clip: bool,
    is_running: bool,
    left_x: f32,
    right_x: f32,
    content_w: f32,
    y: &mut f32,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
) -> AudioInspectorFeedback {
    let mut feedback = AudioInspectorFeedback::default();
    let snap = state.selected_clip_audio_basic_snapshot();
    let enabled = snap.audio_translator_enabled && !snap.audio_translator_mixed;
    let text_primary = rgb(EditorPalette::TEXT_PRIMARY);
    let fg = if enabled {
        text_primary
    } else {
        Color32::from_rgba_unmultiplied(text_primary.r(), text_primary.g(), text_primary.b(), 90)
    };
    let muted_fg = Color32::from_rgb(0x88, 0x88, 0x90);

    let src_idx = snap
        .audio_translator_source_idx
        .min(AUDIO_TRANSLATOR_SOURCE_LANGUAGES.len() - 1);
    let tgt_idx = snap.audio_translator_target_idx;
    let lip_sync = snap.audio_translator_lip_sync;

    // --- 1. `Language` (`85px`) + borderless `Detect source language ∨` (`AITranslateGroup.qml:126-184`) ---
    let r1_cy = (*y + 10.0).round();
    let lbl_rect = Rect::from_min_size(Pos2::new(left_x, *y), Vec2::new(85.0, 20.0)).intersect(scroll_rect);
    if enabled && lbl_rect.is_positive() {
        let lr = ui
            .interact(lbl_rect, egui::Id::NULL.with("ed_audio_vt_lang_lbl"), Sense::click())
            .on_hover_text("Language");
        if lr.double_clicked() {
            let _ = state.set_selected_clip_audio_translator_target(None);
        }
    }
    cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, r1_cy), "Language", 11.0, CtWeight::Regular, fg, panel_bg);

    let src_rect = Rect::from_min_size(
        Pos2::new((left_x + 88.0).round(), *y),
        Vec2::new((right_x - left_x - 88.0).max(116.0), 20.0),
    );
    let src_open_id = egui::Id::NULL.with("ed_audio_vt_src_open");
    let mut src_open = enabled && !is_running && ui.ctx().data(|d| d.get_temp::<bool>(src_open_id)).unwrap_or(false);
    let shit = src_rect.intersect(scroll_rect);
    let sresp = if enabled && !is_running && shit.is_positive() {
        Some(
            ui.interact(shit, egui::Id::NULL.with("ed_audio_vt_src_btn"), Sense::click())
                .on_hover_text("Original language"),
        )
    } else {
        None
    };
    if sresp.as_ref().is_some_and(egui::Response::hovered) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if sresp.as_ref().is_some_and(egui::Response::clicked) {
        src_open = !src_open;
        ui.ctx().data_mut(|d| d.insert_temp(src_open_id, src_open));
    }
    let src_lbl = AUDIO_TRANSLATOR_SOURCE_LANGUAGES[src_idx].name;
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(src_rect.min.x + 2.0, r1_cy),
        src_lbl,
        11.0,
        CtWeight::Regular,
        if src_idx == 0 { muted_fg } else { fg },
        panel_bg,
    );
    let scx = right_x - 8.0;
    let cst = Stroke::new(
        1.3,
        if enabled {
            Color32::from_rgb(0xC0, 0xC0, 0xC6)
        } else {
            Color32::from_rgba_unmultiplied(0xC0, 0xC0, 0xC6, 90)
        },
    );
    if src_open {
        ui.painter().line_segment([Pos2::new(scx - 3.2, r1_cy + 1.5), Pos2::new(scx, r1_cy - 1.8)], cst);
        ui.painter().line_segment([Pos2::new(scx, r1_cy - 1.8), Pos2::new(scx + 3.2, r1_cy + 1.5)], cst);
        let src_names: Vec<&str> = AUDIO_TRANSLATOR_SOURCE_LANGUAGES.iter().map(|s| s.name).collect();
        if let Some(picked) = paint_lang_scroll_popup(
            ui,
            "ed_audio_vt_src_pop",
            src_rect,
            src_open_id,
            &src_names,
            Some(src_idx),
            text_primary,
            cleartype_text,
        ) {
            let _ = state.set_selected_clip_audio_translator_source(picked);
        }
    } else {
        ui.painter().line_segment([Pos2::new(scx - 3.2, r1_cy - 1.5), Pos2::new(scx, r1_cy + 1.8)], cst);
        ui.painter().line_segment([Pos2::new(scx, r1_cy + 1.8), Pos2::new(scx + 3.2, r1_cy - 1.5)], cst);
    }
    *y += 32.0;

    // --- 2. Full-width `Select target language` / `Translate to <Lang>` combo (`28px`, `f_080`/`f_084`) ---
    let tgt_rect = Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(content_w, 28.0));
    let tgt_open_id = egui::Id::NULL.with("ed_audio_vt_tgt_open");
    let mut tgt_open = enabled && !is_running && ui.ctx().data(|d| d.get_temp::<bool>(tgt_open_id)).unwrap_or(false);
    let thit = tgt_rect.intersect(scroll_rect);
    let tresp = if enabled && !is_running && thit.is_positive() {
        Some(ui.interact(thit, egui::Id::NULL.with("ed_audio_vt_tgt_btn"), Sense::click()))
    } else {
        None
    };
    if tresp.as_ref().is_some_and(egui::Response::hovered) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if tresp.as_ref().is_some_and(egui::Response::clicked) {
        tgt_open = !tgt_open;
        ui.ctx().data_mut(|d| d.insert_temp(tgt_open_id, tgt_open));
    }
    let tbg = if tgt_open || tresp.as_ref().is_some_and(egui::Response::hovered) {
        Color32::from_rgb(0x3B, 0x3B, 0x40)
    } else {
        Color32::from_rgb(0x33, 0x33, 0x37)
    };
    ui.painter().rect_filled(tgt_rect, CornerRadius::same(4), tbg);
    let tgt_owned: String;
    let tgt_lbl: &str = match tgt_idx.and_then(|i| AUDIO_TRANSLATOR_TARGET_LANGUAGES.get(i)) {
        Some(spec) => {
            tgt_owned = format!("Translate to {}", spec.name);
            &tgt_owned
        }
        None => "Select target language",
    };
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(tgt_rect.min.x + 10.0, tgt_rect.center().y.round()),
        tgt_lbl,
        11.0,
        CtWeight::Regular,
        if tgt_idx.is_none() { muted_fg } else { fg },
        tbg,
    );
    let tcy = tgt_rect.center().y;
    if tgt_open {
        ui.painter().line_segment([Pos2::new(scx - 3.2, tcy + 1.5), Pos2::new(scx, tcy - 1.8)], cst);
        ui.painter().line_segment([Pos2::new(scx, tcy - 1.8), Pos2::new(scx + 3.2, tcy + 1.5)], cst);
        let tgt_names: Vec<&str> = AUDIO_TRANSLATOR_TARGET_LANGUAGES.iter().map(|s| s.name).collect();
        if let Some(picked) = paint_lang_scroll_popup(
            ui,
            "ed_audio_vt_tgt_pop",
            tgt_rect,
            tgt_open_id,
            &tgt_names,
            tgt_idx,
            text_primary,
            cleartype_text,
        ) {
            let _ = state.set_selected_clip_audio_translator_target(Some(picked));
        }
    } else {
        ui.painter().line_segment([Pos2::new(scx - 3.2, tcy - 1.5), Pos2::new(scx, tcy + 1.8)], cst);
        ui.painter().line_segment([Pos2::new(scx, tcy + 1.8), Pos2::new(scx + 3.2, tcy - 1.5)], cst);
    }
    *y += 42.0;

    // --- 3. `Lip sync ?` switch (ONLY on Video clips per `AITranslateGroup.qml:273`) ---
    if !is_audio_clip {
        let ls_cy = (*y + 10.0).round();
        let lsw = cleartype_text.measure_width(ui, "Lip sync", 11.0, CtWeight::Regular, fg, panel_bg);
        cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, ls_cy), "Lip sync", 11.0, CtWeight::Regular, fg, panel_bg);
        let help_r = Rect::from_min_size(Pos2::new((left_x + lsw + 5.0).round(), (ls_cy - 5.0).round()), Vec2::splat(10.0));
        let hhit = help_r.expand(2.0).intersect(scroll_rect);
        if hhit.is_positive() {
            let _ = ui
                .interact(hhit, egui::Id::NULL.with("ed_audio_vt_ls_help"), Sense::hover())
                .on_hover_text("You can turn off lip sync if there's no face in your video");
        }
        ui.painter().image(editor_icons.help_tip.id(), help_r, uv, muted_fg);
        let sw_r = Rect::from_min_size(Pos2::new((right_x - 30.0).round(), (ls_cy - 8.0).round()), Vec2::new(30.0, 16.0));
        let swhit = sw_r.intersect(scroll_rect);
        let swresp = if enabled && !is_running && swhit.is_positive() {
            Some(ui.interact(swhit, egui::Id::NULL.with("ed_audio_vt_ls_sw"), Sense::click()))
        } else {
            None
        };
        if swresp.as_ref().is_some_and(egui::Response::hovered) {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        ui.painter().rect_filled(
            sw_r,
            CornerRadius::same(8),
            if lip_sync { rgb(EditorPalette::BRAND_CYAN) } else { Color32::from_rgb(0x4A, 0x4A, 0x50) },
        );
        ui.painter().circle_filled(
            Pos2::new(if lip_sync { sw_r.max.x - 8.0 } else { sw_r.min.x + 8.0 }, sw_r.center().y),
            5.5,
            Color32::WHITE,
        );
        if swresp.is_some_and(|r| r.clicked()) {
            let _ = state.set_selected_clip_audio_translator_lip_sync(!lip_sync);
        }
        *y += 34.0;
    }

    // --- 4. Credits bar (`AITranslateGroup.qml:319-330`, `f_084`/`f_100`/`f_115`):
    //        `Estimated credits needed ✦ <N> (i)` ... `Credits left <M> >` ---
    let cred_cy = (*y + 7.0).round();
    let est = "Estimated credits needed";
    let est_w = cleartype_text.measure_width(ui, est, 11.0, CtWeight::Regular, fg, panel_bg);
    cleartype_text.paint_left_center_w(ui, Pos2::new(left_x, cred_cy), est, 11.0, CtWeight::Regular, fg, panel_bg);
    let sp_x = (left_x + est_w + 10.0).round();
    paint_four_point_sparkle(ui.painter(), Pos2::new(sp_x, cred_cy), 4.5, rgb(EditorPalette::BRAND_CYAN));
    let cost_str = snap.audio_translator_estimated_credits.to_string();
    let cost_w = cleartype_text.measure_width(ui, &cost_str, 11.0, CtWeight::Regular, fg, panel_bg);
    cleartype_text.paint_left_center_w(ui, Pos2::new(sp_x + 8.0, cred_cy), &cost_str, 11.0, CtWeight::Regular, fg, panel_bg);
    let info_r = Rect::from_min_size(Pos2::new((sp_x + 12.0 + cost_w).round(), (cred_cy - 5.0).round()), Vec2::splat(10.0));
    let info_hit = info_r.expand(2.0).intersect(scroll_rect);
    if info_hit.is_positive() {
        let _ = ui
            .interact(info_hit, egui::Id::NULL.with("ed_audio_vt_cred_info"), Sense::hover())
            .on_hover_text("2 credits per second of audio");
    }
    ui.painter().image(editor_icons.help_tip.id(), info_r, uv, muted_fg);

    let cr_txt = format!("Credits left {} >", state.credits_balance);
    let cr_w = cleartype_text.measure_width(ui, &cr_txt, 11.0, CtWeight::Regular, muted_fg, panel_bg);
    let cr_rect = Rect::from_min_size(Pos2::new((right_x - cr_w).round(), (cred_cy - 8.0).round()), Vec2::new(cr_w, 16.0));
    let cr_hit = cr_rect.intersect(scroll_rect);
    let cr_resp = if cr_hit.is_positive() {
        Some(ui.interact(cr_hit, egui::Id::NULL.with("ed_audio_vt_cred_left"), Sense::click()))
    } else {
        None
    };
    let cr_fg = if cr_resp.as_ref().is_some_and(egui::Response::hovered) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        text_primary
    } else {
        muted_fg
    };
    cleartype_text.paint_left_center_w(ui, Pos2::new(cr_rect.min.x, cred_cy), &cr_txt, 11.0, CtWeight::Regular, cr_fg, panel_bg);
    if cr_resp.is_some_and(|r| r.clicked()) {
        feedback.open_credits_usage = true;
    }
    *y += 28.0;

    // --- 5. `Apply` button (`AITranslateGroup.qml:398-420`, `72×24`, bright cyan when ready,
    //        muted teal while running/applied per `f_084`/`f_100`/`f_115`) ---
    let btn_w = 72.0;
    let btn_h = 24.0;
    let btn_r = Rect::from_min_size(Pos2::new((right_x - btn_w).round(), y.round()), Vec2::new(btn_w, btn_h));
    let can_apply = enabled && snap.audio_translator_allow_apply && !is_running;
    let bhit = btn_r.intersect(scroll_rect);
    let bresp = if can_apply && bhit.is_positive() {
        Some(ui.interact(bhit, egui::Id::NULL.with("ed_audio_vt_apply_btn"), Sense::click()))
    } else {
        None
    };
    let bbg = if can_apply {
        if bresp.as_ref().is_some_and(egui::Response::hovered) {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            Color32::from_rgb(0x18, 0xD2, 0xDE)
        } else {
            rgb(EditorPalette::BRAND_CYAN)
        }
    } else if enabled {
        Color32::from_rgb(0x1B, 0x3D, 0x41)
    } else {
        Color32::from_rgb(0x2C, 0x2C, 0x32)
    };
    let bfg = if can_apply {
        Color32::from_rgb(0x10, 0x10, 0x12)
    } else if enabled {
        Color32::from_rgb(0x52, 0x7A, 0x7E)
    } else {
        Color32::from_rgb(0x64, 0x64, 0x6C)
    };
    ui.painter().rect_filled(btn_r, CornerRadius::same(4), bbg);
    cleartype_text.paint_center_w(ui, btn_r.center(), "Apply", 11.0, CtWeight::Medium, bfg, bbg);
    if bresp.is_some_and(|r| r.clicked()) {
        feedback.apply_audio_translator = true;
    }
    *y += 38.0;
    feedback
}

/// Renders CapCut 10.0's `"Credits will be consumed"` confirmation modal (`f_090.png`) before
/// starting `Audio translator` / `Video translator`. Returns `Some(true)` on Apply, `Some(false)`
/// on Cancel/Escape, and `None` while still open.
pub fn show_audio_translator_credits_modal(
    ui: &mut egui::Ui,
    full_rect: Rect,
    credits_needed: u32,
    credits_left: u32,
    dont_ask_again: &mut bool,
    cleartype_text: &mut ClearTypeTextCache,
) -> Option<bool> {
    let mut decision = None;
    let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));

    egui::Area::new(egui::Id::NULL.with("ed_audio_vt_credits_modal"))
        .order(egui::Order::Foreground)
        .fixed_pos(full_rect.min)
        .show(ui.ctx(), |ui| {
            let (bg_rect, _) = ui.allocate_exact_size(full_rect.size(), Sense::click());
            ui.painter().rect_filled(
                bg_rect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 128),
            );

            let dlg_w = 332.0;
            let dlg_h = 158.0;
            let dlg_rect = Rect::from_center_size(full_rect.center().round(), Vec2::new(dlg_w, dlg_h));
            let dlg_bg = Color32::from_rgb(0x28, 0x28, 0x2B);
            ui.painter().rect_filled(
                dlg_rect.translate(Vec2::new(0.0, 6.0)),
                CornerRadius::same(10),
                Color32::from_rgba_unmultiplied(0, 0, 0, 96),
            );
            ui.painter().rect_filled(dlg_rect, CornerRadius::same(8), dlg_bg);
            ui.painter().rect_stroke(
                dlg_rect,
                CornerRadius::same(8),
                Stroke::new(1.0, Color32::from_rgb(0x3A, 0x3A, 0x40)),
                eframe::egui::StrokeKind::Inside,
            );

            let pad_x = dlg_rect.min.x + 20.0;
            let text_primary = rgb(EditorPalette::TEXT_PRIMARY);
            let muted = Color32::from_rgb(0x9E, 0x9E, 0xA6);
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(pad_x, dlg_rect.min.y + 30.0),
                "Credits will be consumed",
                15.0,
                CtWeight::SemiBold,
                text_primary,
                dlg_bg,
            );

            // Exact CapCut 10.0 `f_090.png` copy wrapped neatly inside dialog width.
            let body = format!(
                "Applying  will consume {credits_needed} credit.You have {credits_left} credit left."
            );
            let (l1, l2) = wrap_two_lines(ui, cleartype_text, &body, 11.5, dlg_w - 40.0, dlg_bg);
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(pad_x, dlg_rect.min.y + 58.0),
                &l1,
                11.5,
                CtWeight::Regular,
                muted,
                dlg_bg,
            );
            if let Some(second) = l2 {
                cleartype_text.paint_left_center_w(
                    ui,
                    Pos2::new(pad_x, dlg_rect.min.y + 74.0),
                    &second,
                    11.5,
                    CtWeight::Regular,
                    muted,
                    dlg_bg,
                );
            }

            // Bottom row: `[ ] Don't ask again` ... `[Apply]` `[Cancel]`
            let row_cy = (dlg_rect.max.y - 30.0).round();
            let chk_r = Rect::from_min_size(Pos2::new(pad_x, (row_cy - 6.0).round()), Vec2::splat(12.0));
            let chk_hit = Rect::from_min_size(Pos2::new(pad_x - 2.0, row_cy - 10.0), Vec2::new(124.0, 20.0));
            let cresp = ui.interact(chk_hit, egui::Id::NULL.with("ed_audio_vt_dont_ask"), Sense::click());
            if cresp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if cresp.clicked() {
                *dont_ask_again = !*dont_ask_again;
            }
            if *dont_ask_again {
                ui.painter().rect_filled(chk_r, CornerRadius::same(2), rgb(EditorPalette::BRAND_CYAN));
                let st = Stroke::new(1.5, Color32::from_rgb(0x10, 0x10, 0x12));
                ui.painter().line_segment([Pos2::new(chk_r.min.x + 2.8, chk_r.center().y), Pos2::new(chk_r.min.x + 5.2, chk_r.max.y - 3.0)], st);
                ui.painter().line_segment([Pos2::new(chk_r.min.x + 5.2, chk_r.max.y - 3.0), Pos2::new(chk_r.max.x - 2.6, chk_r.min.y + 3.0)], st);
            } else {
                ui.painter().rect_filled(chk_r, CornerRadius::same(2), Color32::from_rgb(0x3B, 0x3B, 0x42));
            }
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(chk_r.max.x + 7.0, row_cy),
                "Don't ask again",
                11.5,
                CtWeight::Regular,
                text_primary,
                dlg_bg,
            );

            let btn_w = 76.0;
            let btn_h = 28.0;
            let cancel_r = Rect::from_min_size(
                Pos2::new(dlg_rect.max.x - 20.0 - btn_w, (row_cy - btn_h * 0.5).round()),
                Vec2::new(btn_w, btn_h),
            );
            let apply_r = Rect::from_min_size(
                Pos2::new(cancel_r.min.x - 8.0 - btn_w, cancel_r.min.y),
                Vec2::new(btn_w, btn_h),
            );

            let aresp = ui.interact(apply_r, egui::Id::NULL.with("ed_audio_vt_modal_apply"), Sense::click());
            let abg = if aresp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x18, 0xD2, 0xDE)
            } else {
                rgb(EditorPalette::BRAND_CYAN)
            };
            ui.painter().rect_filled(apply_r, CornerRadius::same(5), abg);
            cleartype_text.paint_center_w(ui, apply_r.center(), "Apply", 11.5, CtWeight::Medium, Color32::from_rgb(0x10, 0x10, 0x12), abg);

            let kresp = ui.interact(cancel_r, egui::Id::NULL.with("ed_audio_vt_modal_cancel"), Sense::click());
            let kbg = if kresp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                Color32::from_rgb(0x4A, 0x4A, 0x52)
            } else {
                Color32::from_rgb(0x3C, 0x3C, 0x42)
            };
            ui.painter().rect_filled(cancel_r, CornerRadius::same(5), kbg);
            cleartype_text.paint_center_w(ui, cancel_r.center(), "Cancel", 11.5, CtWeight::Medium, text_primary, kbg);

            if aresp.clicked() || enter {
                decision = Some(true);
            } else if kresp.clicked() || esc {
                decision = Some(false);
            }
        });
    decision
}

/// Paints CapCut 10.0's floating white `"Translation completed"` toast capsule (`f_115.png`)
/// centered above the Timeline workspace.
pub fn paint_audio_translator_completed_toast(
    ui: &mut egui::Ui,
    timeline_rect: Rect,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let label = "Translation completed";
    let pill_bg = Color32::WHITE;
    let pill_fg = Color32::from_rgb(0x18, 0x18, 0x1C);
    let tw = cleartype_text.measure_width(ui, label, 12.0, CtWeight::Medium, pill_fg, pill_bg);
    let pill_w = (tw + 36.0).round();
    let pill_h = 34.0;
    let center = Pos2::new(
        timeline_rect.center().x.round(),
        (timeline_rect.min.y + 84.0).round(),
    );
    let pill_r = Rect::from_center_size(center, Vec2::new(pill_w, pill_h));
    egui::Area::new(egui::Id::NULL.with("ed_audio_vt_done_toast"))
        .order(egui::Order::Tooltip)
        .interactable(false)
        .fixed_pos(pill_r.min)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(pill_r.size(), Sense::hover());
            ui.painter().rect_filled(
                rect.translate(Vec2::new(0.0, 4.0)),
                CornerRadius::same(8),
                Color32::from_rgba_unmultiplied(0, 0, 0, 68),
            );
            ui.painter().rect_filled(rect, CornerRadius::same(8), pill_bg);
            cleartype_text.paint_center_w(ui, rect.center(), label, 12.0, CtWeight::Medium, pill_fg, pill_bg);
        });
}

fn paint_lang_scroll_popup(
    ui: &mut egui::Ui,
    id: &str,
    anchor: Rect,
    open_id: egui::Id,
    items: &[&str],
    selected: Option<usize>,
    text_primary: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) -> Option<usize> {
    let mut picked = None;
    let screen = ui.ctx().content_rect();
    let pw = anchor.width().max(200.0);
    let ph = ((items.len() as f32) * 30.0 + 14.0).min(316.0);
    let py = if anchor.max.y + 4.0 + ph <= screen.max.y - 8.0 {
        anchor.max.y + 4.0
    } else {
        (anchor.min.y - 4.0 - ph).max(screen.min.y + 8.0)
    };
    let popup_rect = Rect::from_min_size(Pos2::new(anchor.min.x, py), Vec2::new(pw, ph));
    let bg = Color32::from_rgb(0x28, 0x28, 0x2B);

    if ui.input(|i| i.key_pressed(egui::Key::Escape))
        || ui.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|p| !popup_rect.contains(p) && !anchor.contains(p)))
    {
        ui.ctx().data_mut(|d| d.insert_temp(open_id, false));
        return None;
    }

    egui::Area::new(egui::Id::NULL.with(id))
        .order(egui::Order::Debug)
        .fixed_pos(popup_rect.min)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(popup_rect.size(), Sense::click());
            ui.painter().rect_filled(rect, CornerRadius::same(6), bg);
            ui.painter().rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0, Color32::from_rgb(0x3E, 0x3E, 0x44)), eframe::egui::StrokeKind::Inside);

            let inner = rect.shrink2(Vec2::new(4.0, 6.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                egui::ScrollArea::vertical().max_height(inner.height()).show(ui, |ui| {
                    for (idx, &lang) in items.iter().enumerate() {
                        let (ir, iresp) = ui.allocate_exact_size(Vec2::new(inner.width() - 8.0, 30.0), Sense::click());
                        let ibg = if iresp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            let hbg = Color32::from_rgb(0x38, 0x38, 0x3E);
                            ui.painter().rect_filled(ir, CornerRadius::same(4), hbg);
                            hbg
                        } else {
                            bg
                        };
                        if selected == Some(idx) {
                            let cx = ir.min.x + 12.0;
                            let cy = ir.center().y;
                            let cyan = rgb(EditorPalette::BRAND_CYAN);
                            ui.painter().line_segment([Pos2::new(cx - 3.2, cy + 0.2), Pos2::new(cx - 0.8, cy + 2.6)], Stroke::new(1.6, cyan));
                            ui.painter().line_segment([Pos2::new(cx - 0.8, cy + 2.6), Pos2::new(cx + 3.6, cy - 2.2)], Stroke::new(1.6, cyan));
                        }
                        cleartype_text.paint_left_center_w(ui, Pos2::new(ir.min.x + 28.0, ir.center().y.round()), lang, 11.5, CtWeight::Regular, text_primary, ibg);
                        if iresp.clicked() {
                            picked = Some(idx);
                            ui.ctx().data_mut(|d| d.insert_temp(open_id, false));
                        }
                    }
                });
            });
        });
    picked
}

/// Renders CapCut 9.9 `Audio > Voice changer` (`Apply to all`, search box, category pills + filter,
/// sticky `★ | All` sub-pills bar, `Favorites` empty state, and scrollable 4-column `All` grid).
fn render_voice_changer_sub_tab(
    ui: &mut egui::Ui,
    rect: Rect,
    panel_bg: Color32,
    editor_icons: &EditorIconTextures,
    cleartype_text: &mut ClearTypeTextCache,
    uv: Rect,
) {
    let left_x = (rect.min.x + 12.0).round();
    let right_x = (rect.max.x - 12.0).round();
    let content_w = (right_x - left_x).max(120.0);

    let scroll_id = egui::Id::NULL.with("ed_vc_scroll_y");
    let mut vc_scroll_y = ui.ctx().data(|d| d.get_temp::<f32>(scroll_id)).unwrap_or(0.0);
    let sub_id = egui::Id::NULL.with("ed_vc_sub");
    let active_fav = ui.ctx().data(|d| d.get_temp::<bool>(sub_id)).unwrap_or(true);
    let cat_id = egui::Id::NULL.with("ed_vc_cat");
    let mut active_cat = ui.ctx().data(|d| d.get_temp::<usize>(cat_id)).unwrap_or(0);
    let sel_id = egui::Id::NULL.with(("ed_vc_selected", active_cat));
    let mut selected_idx = ui.ctx().data(|d| d.get_temp::<usize>(sel_id)).unwrap_or(0);
    let active_cards: Option<&[VoiceFilterSpec]> = match active_cat {
        0 => Some(&VOICE_FILTER_CARDS),
        1 => Some(&VOICE_CHARACTER_CARDS),
        2 => Some(&SPEECH_TO_SONG_CARDS),
        _ => None,
    };
    let has_sub_bar = active_cat != 2;
    let filter_open_id = egui::Id::NULL.with("ed_vc_filter_open");
    let mut filter_open = ui.ctx().data(|d| d.get_temp::<bool>(filter_open_id)).unwrap_or(false);
    let filter_mode_id = egui::Id::NULL.with("ed_vc_filter_mode");
    let mut filter_mode = ui.ctx().data(|d| d.get_temp::<usize>(filter_mode_id)).unwrap_or(0);

    // Measure category pills wrapping so total scroll height is exact.
    let pill_labels = ["Voice filters", "Voice characters", "Speech to song"];
    let max_pill_x = (right_x - 24.0).round() - 8.0;
    let mut pill_rows = 1usize;
    let mut px_m = left_x;
    let mut pill_widths = [0.0f32; 3];
    for (i, &lbl) in pill_labels.iter().enumerate() {
        let tw = cleartype_text.measure_width(ui, lbl, 10.5, CtWeight::Medium, Color32::WHITE, Color32::from_rgb(0x3A, 0x3A, 0x3E));
        let pw = (tw + 22.0).round();
        pill_widths[i] = pw;
        if px_m + pw > max_pill_x && px_m > left_x {
            px_m = left_x;
            pill_rows += 1;
        }
        px_m += pw + 6.0;
    }

    // 4-column grid geometry matching CapCut 9.9 Voice filters cards.
    let gap = 9.0;
    let cols = 4usize;
    let card_w = ((content_w - (cols as f32 - 1.0) * gap) / cols as f32).floor().max(48.0);
    let card_h = (card_w * 1.08).round().clamp(58.0, 72.0);
    let grid_h = if let Some(cards) = active_cards {
        let rows = cards.len().div_ceil(cols);
        (rows as f32) * card_h + ((rows.saturating_sub(1)) as f32) * gap + 12.0
    } else {
        80.0
    };

    // Heights of sections above the grid.
    let top_before_sub = 12.0 + 28.0 + 40.0 + 14.0 + ((pill_rows as f32 - 1.0) * 30.0) + 34.0;
    let sub_bar_h = if has_sub_bar { 34.0 } else { 0.0 };
    let fav_block_h = if has_sub_bar && active_fav { 78.0 } else { 0.0 };
    let all_hdr_h = if has_sub_bar { 24.0 } else { 4.0 };
    let total_h = top_before_sub + sub_bar_h + fav_block_h + all_hdr_h + grid_h;
    let max_scroll = (total_h - rect.height()).max(0.0);

    if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| rect.contains(p))) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.1 {
            vc_scroll_y = (vc_scroll_y - dy).clamp(0.0, max_scroll);
        }
    }
    vc_scroll_y = vc_scroll_y.clamp(0.0, max_scroll);
    ui.ctx().data_mut(|d| d.insert_temp(scroll_id, vc_scroll_y));

    let sticky_trigger = (top_before_sub - 6.0).max(0.0);
    let is_sub_sticky = has_sub_bar && vc_scroll_y > sticky_trigger;
    let mut filter_btn_rect = Rect::NOTHING;

    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.set_clip_rect(rect);
        let mut y = (rect.min.y + 12.0 - vc_scroll_y).round();

        // 1. `[ ] Apply to all` checkbox row.
        let apply_id = egui::Id::NULL.with("ed_vc_apply_all");
        let mut apply_all = ui.ctx().data(|d| d.get_temp::<bool>(apply_id)).unwrap_or(false);
        let c_cy = (y + 9.0).round();
        let chk_rect = Rect::from_min_size(Pos2::new(left_x, (c_cy - 6.0).round()), Vec2::splat(12.0));
        paint_checkbox_hit(ui, "ed_vc_apply_c", chk_rect, rect, &mut apply_all);
        ui.ctx().data_mut(|d| d.insert_temp(apply_id, apply_all));
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new((chk_rect.max.x + 8.0).round(), c_cy),
            "Apply to all",
            11.0,
            CtWeight::Regular,
            rgb(EditorPalette::TEXT_PRIMARY),
            panel_bg,
        );
        y += 28.0;

        // 2. Search input box (`People are searching Podcast`).
        let s_rect = Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(content_w, 26.0));
        let s_bg = Color32::from_rgb(0x1E, 0x1E, 0x20);
        ui.painter().rect(
            s_rect,
            CornerRadius::same(4),
            s_bg,
            Stroke::new(1.0, Color32::from_rgb(0x38, 0x38, 0x3C)),
            egui::StrokeKind::Inside,
        );
        ui.painter().image(
            editor_icons.media_bar_search.id(),
            Rect::from_min_size(Pos2::new((s_rect.min.x + 7.0).round(), (s_rect.center().y - 7.0).round()), Vec2::splat(14.0)),
            uv,
            Color32::from_rgb(0x78, 0x78, 0x7E),
        );
        cleartype_text.paint_left_center_w(
            ui,
            Pos2::new((s_rect.min.x + 26.0).round(), s_rect.center().y.round()),
            "People are searching Podcast",
            10.5,
            CtWeight::Regular,
            Color32::from_rgb(0x7E, 0x7E, 0x84),
            s_bg,
        );
        y += 40.0;

        // 3. `1px` `#373737` divider.
        ui.painter().rect_filled(
            Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(content_w, 1.0)),
            CornerRadius::ZERO,
            Color32::from_rgb(0x37, 0x37, 0x37),
        );
        y += 14.0;

        // 4. Category pills (`Voice filters`, `Voice characters`, `Speech to song`) + right filter button.
        let filter_btn = Rect::from_min_size(Pos2::new((right_x - 24.0).round(), y), Vec2::splat(24.0));
        filter_btn_rect = filter_btn;
        let f_hit = filter_btn.intersect(rect);
        let f_hovered = if f_hit.is_positive() {
            let f_resp = ui.interact(f_hit, egui::Id::NULL.with("ed_vc_filter"), Sense::click());
            if f_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if f_resp.clicked() {
                filter_open = !filter_open;
                ui.ctx().data_mut(|d| d.insert_temp(filter_open_id, filter_open));
            }
            f_resp.hovered()
        } else {
            false
        };
        let f_bg = if f_hovered || filter_open { Color32::from_rgb(0x46, 0x46, 0x4B) } else { Color32::from_rgb(0x38, 0x38, 0x3C) };
        ui.painter().rect_filled(filter_btn, CornerRadius::same(4), f_bg);
        ui.painter().image(
            editor_icons.filter_funnel_bars.id(),
            Rect::from_center_size(filter_btn.center(), Vec2::splat(14.0)),
            uv,
            Color32::from_rgb(0xE0, 0xE0, 0xE4),
        );

        let mut px = left_x;
        for (i, &lbl) in pill_labels.iter().enumerate() {
            let pw = pill_widths[i];
            if px + pw > max_pill_x && px > left_x {
                px = left_x;
                y += 30.0;
            }
            let pr = Rect::from_min_size(Pos2::new(px.round(), y), Vec2::new(pw, 24.0));
            let hit = pr.intersect(rect);
            if hit.is_positive() && !is_sub_sticky {
                let resp = ui.interact(hit, egui::Id::NULL.with(("ed_vc_cat_p", i)), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    if active_cat != i {
                        active_cat = i;
                        vc_scroll_y = 0.0;
                        ui.ctx().data_mut(|d| {
                            d.insert_temp(cat_id, active_cat);
                            d.insert_temp(scroll_id, 0.0_f32);
                        });
                    }
                }
            }
            let active = active_cat == i;
            let bg = if active { Color32::from_rgb(0x46, 0x46, 0x4B) } else { Color32::from_rgb(0x33, 0x33, 0x36) };
            let fg = if active { Color32::from_rgb(0xF0, 0xF0, 0xF4) } else { Color32::from_rgb(0xB8, 0xB8, 0xBE) };
            ui.painter().rect_filled(pr, CornerRadius::same(12), bg);
            cleartype_text.paint_center_w(ui, pr.center().round(), lbl, 10.5, CtWeight::Medium, fg, bg);
            px += pw + 6.0;
        }
        y += 34.0;

        // Reserve space for `★ | All` sub-pills bar (drawn below if sticky so it stays on top).
        let sub_bar_y = y;
        y += sub_bar_h;

        // 5. `Favorites` heading + empty state when `★` is active.
        if has_sub_bar && active_fav {
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(left_x, (y + 8.0).round()),
                "Favorites",
                11.0,
                CtWeight::Medium,
                rgb(EditorPalette::TEXT_PRIMARY),
                panel_bg,
            );
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(rect.center().x.round(), (y + 42.0).round()),
                "No favorites yet",
                11.0,
                CtWeight::Regular,
                Color32::from_rgb(0x7E, 0x7E, 0x84),
                panel_bg,
            );
            y += fav_block_h;
        }

        // 6. `All` heading + 4-column scrollable grid.
        if has_sub_bar {
            cleartype_text.paint_left_center_w(
                ui,
                Pos2::new(left_x, (y + 8.0).round()),
                "All",
                11.0,
                CtWeight::Medium,
                rgb(EditorPalette::TEXT_PRIMARY),
                panel_bg,
            );
        }
        y += all_hdr_h;

        let grid_top_y = y;
        let sticky_top_guard = if is_sub_sticky { rect.min.y + sub_bar_h + 2.0 } else { rect.min.y };
        let card_clip = Rect::from_min_max(Pos2::new(rect.min.x, sticky_top_guard), rect.max);

        if let Some(cards) = active_cards {
            let total_grid_w = cols as f32 * card_w + (cols as f32 - 1.0) * gap;
            let gx0 = (left_x + ((content_w - total_grid_w) * 0.5).max(0.0)).round();
            for (idx, item) in cards.iter().enumerate() {
                let row = idx / cols;
                let col = idx % cols;
                let cy = (grid_top_y + (row as f32) * (card_h + gap)).round();
                if cy + card_h < rect.min.y - 8.0 || cy > rect.max.y + 8.0 {
                    continue;
                }
                let cx = (gx0 + (col as f32) * (card_w + gap)).round();
                let card = Rect::from_min_size(Pos2::new(cx, cy), Vec2::new(card_w, card_h));
                let hit = card.intersect(card_clip);
                let hovered = if hit.is_positive() {
                    let r = ui.interact(hit, egui::Id::NULL.with(("ed_vc_card", idx)), Sense::click());
                    if r.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if r.clicked() {
                        selected_idx = idx;
                        ui.ctx().data_mut(|d| d.insert_temp(sel_id, selected_idx));
                    }
                    r.hovered()
                } else {
                    false
                };

                let is_sel = selected_idx == idx;
                let bg = if hovered && !is_sel {
                    Color32::from_rgb(0x3B, 0x3B, 0x3F)
                } else {
                    Color32::from_rgb(0x32, 0x32, 0x35)
                };
                ui.painter().rect_filled(card, CornerRadius::same(7), bg);
                if is_sel {
                    ui.painter().rect_stroke(
                        card,
                        CornerRadius::same(7),
                        Stroke::new(1.6, rgb(EditorPalette::BRAND_CYAN)),
                        egui::StrokeKind::Inside,
                    );
                }

                // Pro diamond badge (top-left).
                if item.pro {
                    ui.painter().image(
                        editor_icons.proj_vip_diamond.id(),
                        Rect::from_min_size(Pos2::new(card.min.x + 5.0, card.min.y + 4.0), Vec2::splat(12.0)),
                        uv,
                        Color32::WHITE,
                    );
                }

                // Download icon badge (bottom-right).
                if item.download {
                    paint_download_badge(ui.painter(), Pos2::new(card.max.x - 10.5, card.max.y - 10.5));
                }

                // Centered `∅` none icon (Speech to song) or 1-/2-line label.
                if item.label.is_empty() {
                    let cc = card.center();
                    let r = 10.5;
                    let stroke = Stroke::new(1.5, Color32::from_rgb(0xA4, 0xA4, 0xAE));
                    ui.painter().circle_stroke(cc, r, stroke);
                    let d = r * std::f32::consts::FRAC_1_SQRT_2;
                    ui.painter().line_segment(
                        [Pos2::new(cc.x - d, cc.y - d), Pos2::new(cc.x + d, cc.y + d)],
                        stroke,
                    );
                } else {
                    let (l1, l2) = wrap_two_lines(ui, cleartype_text, item.label, 10.0, card_w - 8.0, bg);
                    let fg = Color32::from_rgb(0xE8, 0xE8, 0xEC);
                    if let Some(second) = l2 {
                        let cc = card.center();
                        cleartype_text.paint_center_w(ui, Pos2::new(cc.x.round(), (cc.y - 6.0).round()), &l1, 10.0, CtWeight::Regular, fg, bg);
                        cleartype_text.paint_center_w(ui, Pos2::new(cc.x.round(), (cc.y + 6.5).round()), &second, 10.0, CtWeight::Regular, fg, bg);
                    } else {
                        cleartype_text.paint_center_w(ui, card.center().round(), &l1, 10.0, CtWeight::Regular, fg, bg);
                    }
                }
            }
        } else {
            cleartype_text.paint_center_w(
                ui,
                Pos2::new(rect.center().x.round(), (grid_top_y + 32.0).round()),
                if active_cat == 1 { "No voice characters loaded" } else { "No speech to song loaded" },
                11.0,
                CtWeight::Regular,
                Color32::from_rgb(0x7E, 0x7E, 0x84),
                panel_bg,
            );
        }

        // Paint `★ | All` sub-pills bar (sticky at top of scroll viewport when scrolled past).
        if has_sub_bar {
            let bar_y = if is_sub_sticky { rect.min.y + 6.0 } else { sub_bar_y };
            if is_sub_sticky {
                ui.painter().rect_filled(
                    Rect::from_min_size(Pos2::new(rect.min.x, rect.min.y), Vec2::new(rect.width(), sub_bar_h + 2.0)),
                    CornerRadius::ZERO,
                    panel_bg,
                );
            }
            paint_vc_sub_pills(ui, left_x, bar_y, rect, sub_id, active_fav, cleartype_text);
        }

        // Floating right-edge overlay scrollbar when content overflows.
        if max_scroll > 0.5 {
            let track_h = (rect.height() - 16.0).max(20.0);
            let ratio = (rect.height() / total_h).clamp(0.08, 0.9);
            let thumb_h = (track_h * ratio).max(26.0);
            let t = (vc_scroll_y / max_scroll).clamp(0.0, 1.0);
            let ty = rect.min.y + 8.0 + t * (track_h - thumb_h);
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(rect.max.x - 5.5, ty), Vec2::new(4.0, thumb_h)),
                CornerRadius::same(2),
                Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 76),
            );
        }
    });

    // Floating filter dropdown popup (`All` / `Commercial`) anchored below the funnel button.
    if filter_open && filter_btn_rect.is_positive() {
        let popup_w = 114.0;
        let popup_h = 68.0;
        let popup_pos = Pos2::new(
            (filter_btn_rect.max.x - popup_w).round(),
            (filter_btn_rect.max.y + 4.0).round(),
        );
        let popup_rect = Rect::from_min_size(popup_pos, Vec2::new(popup_w, popup_h));
        let _ = egui::Area::new(egui::Id::NULL.with("ed_vc_filter_popup"))
            .order(egui::Order::Foreground)
            .fixed_pos(popup_pos)
            .show(ui.ctx(), |ui| {
                let p_bg = Color32::from_rgb(0x28, 0x28, 0x2B);
                ui.painter().rect(
                    popup_rect,
                    CornerRadius::same(7),
                    p_bg,
                    Stroke::new(1.0, Color32::from_rgb(0x3A, 0x3A, 0x3E)),
                    egui::StrokeKind::Inside,
                );
                for (oi, &olbl) in ["All", "Commercial"].iter().enumerate() {
                    let row = Rect::from_min_size(
                        Pos2::new(popup_rect.min.x + 4.0, popup_rect.min.y + 6.0 + (oi as f32) * 28.0),
                        Vec2::new(popup_w - 8.0, 28.0),
                    );
                    let r = ui.interact(row, egui::Id::NULL.with(("ed_vc_filt_opt", oi)), Sense::click());
                    let r_bg = if r.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        let fill = Color32::from_rgb(0x35, 0x35, 0x39);
                        ui.painter().rect_filled(row, CornerRadius::same(4), fill);
                        fill
                    } else {
                        p_bg
                    };
                    if filter_mode == oi {
                        let ck = Pos2::new(row.min.x + 13.0, row.center().y);
                        let c = rgb(EditorPalette::BRAND_CYAN);
                        ui.painter().line_segment([Pos2::new(ck.x - 3.5, ck.y + 0.2), Pos2::new(ck.x - 0.8, ck.y + 2.8)], Stroke::new(1.5, c));
                        ui.painter().line_segment([Pos2::new(ck.x - 0.8, ck.y + 2.8), Pos2::new(ck.x + 3.8, ck.y - 2.6)], Stroke::new(1.5, c));
                    }
                    cleartype_text.paint_left_center_w(
                        ui,
                        Pos2::new(row.min.x + 28.0, row.center().y.round()),
                        olbl,
                        11.0,
                        CtWeight::Medium,
                        rgb(EditorPalette::TEXT_PRIMARY),
                        r_bg,
                    );
                    if r.clicked() {
                        filter_mode = oi;
                        ui.ctx().data_mut(|d| {
                            d.insert_temp(filter_mode_id, filter_mode);
                            d.insert_temp(filter_open_id, false);
                        });
                    }
                }
            });
        // Close popup when clicking outside both the popup and the filter button.
        let clicked_outside = ui.input(|i| {
            i.pointer.primary_clicked()
                && i.pointer.interact_pos().is_some_and(|p| !popup_rect.contains(p) && !filter_btn_rect.contains(p))
        });
        if clicked_outside {
            ui.ctx().data_mut(|d| d.insert_temp(filter_open_id, false));
        }
    }
}

fn paint_vc_sub_pills(
    ui: &mut egui::Ui,
    left_x: f32,
    y: f32,
    clip: Rect,
    sub_id: egui::Id,
    active_fav: bool,
    cleartype_text: &mut ClearTypeTextCache,
) {
    let star_r = Rect::from_min_size(Pos2::new(left_x, y.round()), Vec2::new(34.0, 22.0));
    let s_hit = star_r.intersect(clip);
    if s_hit.is_positive() {
        let s_resp = ui.interact(s_hit, egui::Id::NULL.with("ed_vc_star"), Sense::click());
        if s_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if s_resp.clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(sub_id, true));
        }
    }
    let st_bg = if active_fav { Color32::from_rgb(0x46, 0x46, 0x4B) } else { Color32::from_rgb(0x33, 0x33, 0x36) };
    ui.painter().rect_filled(star_r, CornerRadius::same(11), st_bg);
    // Crisp 5-point filled star (triangle fan so concave valleys render accurately).
    let sc = star_r.center();
    let star_fg = if active_fav { Color32::from_rgb(0xF0, 0xF0, 0xF4) } else { Color32::from_rgb(0xB8, 0xB8, 0xBE) };
    let mut star_mesh = egui::Mesh::default();
    star_mesh.colored_vertex(sc, star_fg);
    for k in 0..10 {
        let ang = -std::f32::consts::FRAC_PI_2 + (k as f32) * std::f32::consts::PI / 5.0;
        let rad = if k % 2 == 0 { 5.2 } else { 2.3 };
        star_mesh.colored_vertex(Pos2::new(sc.x + ang.cos() * rad, sc.y + ang.sin() * rad), star_fg);
    }
    for k in 0..10u32 {
        let next = (k + 1) % 10;
        star_mesh.add_triangle(0, 1 + k, 1 + next);
    }
    ui.painter().add(egui::Shape::mesh(star_mesh));

    let all_r = Rect::from_min_size(Pos2::new(star_r.max.x + 6.0, y.round()), Vec2::new(36.0, 22.0));
    let a_hit = all_r.intersect(clip);
    if a_hit.is_positive() {
        let a_resp = ui.interact(a_hit, egui::Id::NULL.with("ed_vc_all"), Sense::click());
        if a_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if a_resp.clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(sub_id, false));
        }
    }
    let all_bg = if !active_fav { Color32::from_rgb(0x46, 0x46, 0x4B) } else { Color32::from_rgb(0x33, 0x33, 0x36) };
    let all_fg = if !active_fav { Color32::from_rgb(0xF0, 0xF0, 0xF4) } else { Color32::from_rgb(0xB8, 0xB8, 0xBE) };
    ui.painter().rect_filled(all_r, CornerRadius::same(11), all_bg);
    cleartype_text.paint_center_w(ui, all_r.center().round(), "All", 10.5, CtWeight::Medium, all_fg, all_bg);
}

fn paint_download_badge(painter: &egui::Painter, center: Pos2) {
    painter.circle_filled(center, 7.5, Color32::from_rgba_unmultiplied(0x14, 0x14, 0x16, 175));
    let stroke = Stroke::new(1.2, Color32::from_rgb(0xE8, 0xE8, 0xEC));
    // Vertical arrow shaft + chevron head.
    painter.line_segment([Pos2::new(center.x, center.y - 3.6), Pos2::new(center.x, center.y + 1.4)], stroke);
    painter.line_segment([Pos2::new(center.x - 2.3, center.y - 0.6), Pos2::new(center.x, center.y + 1.7)], stroke);
    painter.line_segment([Pos2::new(center.x + 2.3, center.y - 0.6), Pos2::new(center.x, center.y + 1.7)], stroke);
    // Flat bottom tray.
    painter.line_segment([Pos2::new(center.x - 3.0, center.y + 3.4), Pos2::new(center.x + 3.0, center.y + 3.4)], stroke);
}

fn wrap_two_lines(
    ui: &egui::Ui,
    cleartype_text: &mut ClearTypeTextCache,
    text: &str,
    size: f32,
    max_w: f32,
    bg: Color32,
) -> (String, Option<String>) {
    let fg = Color32::from_rgb(0xE8, 0xE8, 0xEC);
    if cleartype_text.measure_width(ui, text, size, CtWeight::Regular, fg, bg) <= max_w {
        return (text.to_string(), None);
    }
    if let Some(pos) = text.find(' ') {
        let first = text[..pos].trim().to_string();
        let rest = text[pos + 1..].trim().to_string();
        if !first.is_empty() && !rest.is_empty() {
            return (first, Some(rest));
        }
    }
    // Single long word fallback: split near max_w.
    if text.len() > 10 {
        let mid = text.len().saturating_sub(2);
        return (text[..mid].to_string(), Some(text[mid..].to_string()));
    }
    (text.to_string(), None)
}

fn paint_checkbox_hit(ui: &mut egui::Ui, id_key: &str, rect: Rect, clip: Rect, checked: &mut bool) {
    let hit = rect.expand(4.0).intersect(clip);
    if hit.is_positive() {
        let tip = if *checked { "Hide" } else { "Show" };
        let resp = ui
            .interact(hit, egui::Id::NULL.with(id_key), Sense::click())
            .on_hover_text(tip);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if resp.clicked() {
            *checked = !*checked;
        }
    }
    if *checked {
        ui.painter().rect_filled(rect, CornerRadius::same(3), rgb(EditorPalette::BRAND_CYAN));
        let c = rect.center();
        ui.painter().line_segment([Pos2::new(c.x - 2.6, c.y + 0.2), Pos2::new(c.x - 0.6, c.y + 2.2)], Stroke::new(1.4, Color32::WHITE));
        ui.painter().line_segment([Pos2::new(c.x - 0.6, c.y + 2.2), Pos2::new(c.x + 3.0, c.y - 1.6)], Stroke::new(1.4, Color32::WHITE));
    } else {
        ui.painter().rect_filled(rect, CornerRadius::same(3), Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 58));
    }
}

#[derive(Clone, Debug)]
struct AudioSpinBoxEditState {
    field_id: egui::Id,
    buffer: String,
    just_focused: bool,
}

/// Exact CapCut 10.0 `VESpinBoxSlider` geometry (`cd3e5c9c.png` pixel-verified):
/// `54×22` dark value box (`#1A1A1C`, `r=4`) + `3px` gap + `16×22` stepper pill (`#3B3B3E`, `r=4`),
/// `8px` left of the `34px` `< ◇ >` keyframe cluster.
#[derive(Debug, Clone, Copy)]
struct AudioSliderRowLayout {
    track_min_x: f32,
    track_max_x: f32,
    val_rect: Rect,
    step_rect: Rect,
    kf_rect: Rect,
}

/// CapCut 10.0 `ParamSettingSliderView.qml` + `VESpinBoxSlider.qml` + `VEKeyFrame.qml` row layout:
/// - Track spans `left_x .. (val_rect.min.x - 18)` (`spinBoxLeftMargin: 18`, flush with row label).
/// - Separate dark value box `54×22` + `2px` gap + stepper pill `16×22` (`VESpinBox.width = 72`).
/// - `4px` `kRightMargin` (`ParamSettingSliderView.qml:56`) before the `32px` `VEKeyFrame` `< ◇ >`.
fn compute_audio_slider_row_layout(left_x: f32, right_x: f32, sy: f32) -> AudioSliderRowLayout {
    const KF_W: f32 = 32.0;
    const GAP_STEP_KF: f32 = 4.0;
    const STEP_W: f32 = 16.0;
    const GAP_SB_STEP: f32 = 2.0;
    const VAL_W: f32 = 54.0;
    const BOX_H: f32 = 22.0;
    const SPINBOX_LEFT_MARGIN: f32 = 18.0;

    let kf_rect = Rect::from_min_size(
        Pos2::new((right_x - KF_W).round(), (sy - BOX_H * 0.5).round()),
        Vec2::new(KF_W, BOX_H),
    );
    let step_rect = Rect::from_min_size(
        Pos2::new((kf_rect.min.x - GAP_STEP_KF - STEP_W).round(), (sy - BOX_H * 0.5).round()),
        Vec2::new(STEP_W, BOX_H),
    );
    let val_rect = Rect::from_min_size(
        Pos2::new((step_rect.min.x - GAP_SB_STEP - VAL_W).round(), (sy - BOX_H * 0.5).round()),
        Vec2::new(VAL_W, BOX_H),
    );
    let track_min_x = left_x.round();
    let track_max_x = (val_rect.min.x - SPINBOX_LEFT_MARGIN)
        .max(track_min_x + 30.0)
        .round();
    AudioSliderRowLayout {
        track_min_x,
        track_max_x,
        val_rect,
        step_rect,
        kf_rect,
    }
}

fn format_audio_spinbox_value(val: f32, min_val: f32, unit: &str) -> String {
    if unit == "dB" && val <= min_val + 0.05 {
        "-∞dB".to_owned()
    } else if val.abs() < 0.05 {
        format!("0.0{unit}")
    } else {
        format!("{val:.1}{unit}")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AudioKfClick {
    None,
    Prev,
    Toggle,
    Next,
}

/// Interactive CapCut 10.0 `VEKeyFrame` `< ◇ >` cluster (`SoundEditSettingSubView.qml` + `cd3e5c9c.png`):
/// - When `keyframe_enabled == true` (`Basic` header & `Volume` row): bright `#A2A2A8` outline diamond
///   (solid `#00C1CD` cyan fill when playhead sits on a Volume keyframe) and clickable `<`/`>` jump chevrons.
/// - When `keyframe_enabled == false` (`Fade in` & `Fade out` rows): uniformly dim `#525256`, non-interactive.
fn paint_audio_keyframe_cluster(
    ui: &mut egui::Ui,
    id_key: &str,
    rect: Rect,
    clip: Rect,
    keyframe_enabled: bool,
    status: AudioVolumeKfStatus,
) -> AudioKfClick {
    let mut click = AudioKfClick::None;
    let cy = rect.center().y.round();
    let cx = rect.center().x.round();
    let dim_col = Color32::from_rgb(0x52, 0x52, 0x56);

    let prev_rect = Rect::from_center_size(Pos2::new(cx - 11.5, cy), Vec2::new(9.0, 18.0));
    let mid_rect = Rect::from_center_size(Pos2::new(cx, cy), Vec2::new(12.0, 18.0));
    let next_rect = Rect::from_center_size(Pos2::new(cx + 11.5, cy), Vec2::new(9.0, 18.0));

    let prev_active = keyframe_enabled && status.has_prev;
    let next_active = keyframe_enabled && status.has_next;

    let mut prev_hovered = false;
    if prev_active {
        let hit = prev_rect.intersect(clip);
        if hit.is_positive() {
            let r = ui
                .interact(hit, egui::Id::NULL.with((id_key, "prev")), Sense::click())
                .on_hover_text("Previous keyframe");
            if r.hovered() {
                prev_hovered = true;
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if r.clicked() {
                click = AudioKfClick::Prev;
            }
        }
    }

    let mut mid_hovered = false;
    if keyframe_enabled {
        let hit = mid_rect.intersect(clip);
        if hit.is_positive() {
            let tip = if status.at_playhead {
                "Delete keyframe"
            } else {
                "Add keyframe"
            };
            let r = ui
                .interact(hit, egui::Id::NULL.with((id_key, "mid")), Sense::click())
                .on_hover_text(tip);
            if r.hovered() {
                mid_hovered = true;
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if r.clicked() {
                click = AudioKfClick::Toggle;
            }
        }
    }

    let mut next_hovered = false;
    if next_active {
        let hit = next_rect.intersect(clip);
        if hit.is_positive() {
            let r = ui
                .interact(hit, egui::Id::NULL.with((id_key, "next")), Sense::click())
                .on_hover_text("Next keyframe");
            if r.hovered() {
                next_hovered = true;
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if r.clicked() {
                click = AudioKfClick::Next;
            }
        }
    }

    let prev_col = if prev_hovered {
        Color32::WHITE
    } else if prev_active {
        Color32::from_rgb(0xC8, 0xC8, 0xCE)
    } else {
        dim_col
    };
    let next_col = if next_hovered {
        Color32::WHITE
    } else if next_active {
        Color32::from_rgb(0xC8, 0xC8, 0xCE)
    } else {
        dim_col
    };

    let pst = Stroke::new(1.15, prev_col);
    ui.painter().line_segment([Pos2::new(cx - 10.0, cy - 3.0), Pos2::new(cx - 13.0, cy)], pst);
    ui.painter().line_segment([Pos2::new(cx - 13.0, cy), Pos2::new(cx - 10.0, cy + 3.0)], pst);

    let nst = Stroke::new(1.15, next_col);
    ui.painter().line_segment([Pos2::new(cx + 10.0, cy - 3.0), Pos2::new(cx + 13.0, cy)], nst);
    ui.painter().line_segment([Pos2::new(cx + 13.0, cy), Pos2::new(cx + 10.0, cy + 3.0)], nst);

    let d = 3.9;
    let pts = [
        Pos2::new(cx, cy - d),
        Pos2::new(cx + d, cy),
        Pos2::new(cx, cy + d),
        Pos2::new(cx - d, cy),
    ];
    if keyframe_enabled && status.at_playhead {
        ui.painter().add(egui::Shape::convex_polygon(
            pts.to_vec(),
            rgb(EditorPalette::BRAND_CYAN),
            Stroke::NONE,
        ));
    } else {
        let d_col = if !keyframe_enabled {
            dim_col
        } else if mid_hovered {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xA2, 0xA2, 0xA8)
        };
        let ds = Stroke::new(1.25, d_col);
        for i in 0..4 {
            ui.painter().line_segment([pts[i], pts[(i + 1) % 4]], ds);
        }
    }

    click
}

/// CapCut 10.0 `ParamSettingSliderView` + `VESpinBoxSlider` (`SoundEditSettingSubView.qml:307-439`,
/// `cd3e5c9c.png` 1:1): `2px #404040` track, `8×12` `#FFFFFF` capsule thumb, double-click reset to
/// `default_val`, separate `#1A1A1C` `54×22` editable/draggable value box + `3px` gap + `#3B3B3E`
/// `16×22` stepper pill with crisp white `^`/`v` chevrons, and per-row `< ◇ >` keyframe cluster.
#[allow(clippy::too_many_arguments)]
fn paint_audio_basic_slider_row(
    ui: &mut egui::Ui,
    id_key: &str,
    label: &str,
    value: f32,
    min_val: f32,
    max_val: f32,
    default_val: f32,
    dual_way: bool,
    unit: &str,
    enabled: bool,
    keyframe_enabled: bool,
    kf_status: AudioVolumeKfStatus,
    left_x: f32,
    right_x: f32,
    y: &mut f32,
    clip: Rect,
    panel_bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) -> (Option<(f32, bool)>, AudioKfClick) {
    let label_fg = if enabled {
        Color32::from_rgb(0xDC, 0xDC, 0xE2)
    } else {
        Color32::from_rgb(0x68, 0x68, 0x6E)
    };
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, (*y + 6.0).round()),
        label,
        11.0,
        CtWeight::Regular,
        label_fg,
        panel_bg,
    );

    let sy = (*y + 23.0).round();
    let row = compute_audio_slider_row_layout(left_x, right_x, sy);
    let kf_click = paint_audio_keyframe_cluster(
        ui,
        id_key,
        row.kf_rect,
        clip,
        enabled && keyframe_enabled,
        kf_status,
    );

    let mut out_val: Option<(f32, bool)> = None;
    let span = (max_val - min_val).max(0.001);
    let round_tenth = |v: f32| -> f32 {
        let r = (v * 10.0).round() / 10.0;
        if r.abs() < 0.05 { 0.0 } else { r }
    };

    // --- 1. Interactive Slider (`#404040` `2px` track, `#FAFAFA` active fill, `8×11` white capsule) ---
    let knob_min_x = row.track_min_x + 4.0;
    let knob_max_x = (row.track_max_x - 4.0).max(knob_min_x + 1.0);
    let sl_hit = Rect::from_min_max(
        Pos2::new(row.track_min_x - 2.0, sy - 9.0),
        Pos2::new(row.track_max_x + 2.0, sy + 9.0),
    )
    .intersect(clip);
    let mut display_val = value.clamp(min_val, max_val);
    if enabled && sl_hit.is_positive() {
        let sr = ui.interact(sl_hit, egui::Id::NULL.with((id_key, "sl")), Sense::click_and_drag());
        if sr.hovered() || sr.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if sr.double_clicked() {
            display_val = default_val;
            out_val = Some((default_val, true));
        } else if sr.clicked() || sr.dragged() {
            if let Some(p) = sr.interact_pointer_pos() {
                let t = ((p.x - knob_min_x) / (knob_max_x - knob_min_x).max(1.0)).clamp(0.0, 1.0);
                let nv = round_tenth((min_val + t * span).clamp(min_val, max_val));
                display_val = nv;
                let record_undo = sr.clicked() || sr.drag_started();
                out_val = Some((nv, record_undo));
            }
        }
    }

    let track_r = Rect::from_min_max(
        Pos2::new(row.track_min_x, sy - 1.0),
        Pos2::new(row.track_max_x, sy + 1.0),
    );
    ui.painter()
        .rect_filled(track_r, CornerRadius::same(1), Color32::from_rgb(0x40, 0x40, 0x40));
    let frac = ((display_val - min_val) / span).clamp(0.0, 1.0);
    let kx = (knob_min_x + frac * (knob_max_x - knob_min_x)).round();
    // `VESpinBoxSlider.qml:86`: `progressColor: LVColor.White0` (`#FAFAFA`, pixel-measured `(250,250,250)`).
    let active_fill = if enabled {
        Color32::from_rgb(0xFA, 0xFA, 0xFA)
    } else {
        Color32::from_rgb(0x5A, 0x5A, 0x60)
    };
    if dual_way {
        let zero_frac = ((default_val - min_val) / span).clamp(0.0, 1.0);
        let zero_x = (knob_min_x + zero_frac * (knob_max_x - knob_min_x)).round();
        if (kx - zero_x).abs() >= 1.0 {
            ui.painter().rect_filled(
                Rect::from_min_max(Pos2::new(kx.min(zero_x), sy - 1.0), Pos2::new(kx.max(zero_x), sy + 1.0)),
                CornerRadius::same(1),
                active_fill,
            );
        }
    } else if kx > row.track_min_x + 4.5 {
        ui.painter().rect_filled(
            Rect::from_min_max(Pos2::new(row.track_min_x, sy - 1.0), Pos2::new(kx, sy + 1.0)),
            CornerRadius::same(1),
            active_fill,
        );
    }
    let knob_col = if enabled {
        Color32::WHITE
    } else {
        Color32::from_rgb(0x6E, 0x6E, 0x74)
    };
    ui.painter().rect_filled(
        Rect::from_center_size(Pos2::new(kx, sy), Vec2::new(8.0, 11.0)),
        CornerRadius::same(3),
        knob_col,
    );

    // --- 2. Separate Dark Editable Value Box (`54×22`, `#1A1A1C`, `r=4`) ---
    let field_id = egui::Id::NULL.with((id_key, "valbox"));
    let edit_key = egui::Id::NULL.with("ed_audio_active_spinbox_edit");
    let mut active_edit: Option<AudioSpinBoxEditState> = ui
        .ctx()
        .data_mut(|d| d.get_temp::<Option<AudioSpinBoxEditState>>(edit_key).flatten());
    let is_editing = enabled && active_edit.as_ref().is_some_and(|e| e.field_id == field_id);
    let shift_held = ui.input(|i| i.modifiers.shift);
    let step = if shift_held { 1.0 } else { 0.1 };

    let val_fg = if enabled {
        Color32::from_rgb(0xF0, 0xF0, 0xF4)
    } else {
        Color32::from_rgb(0x68, 0x68, 0x6E)
    };

    if is_editing {
        let mut edit = active_edit.take().unwrap();
        let edit_bg = Color32::from_rgb(0x1E, 0x1E, 0x22);
        ui.painter().rect(
            row.val_rect,
            CornerRadius::same(4),
            edit_bg,
            Stroke::new(1.0, rgb(EditorPalette::BRAND_CYAN)),
            StrokeKind::Inside,
        );
        let te_rect = Rect::from_min_max(
            Pos2::new(row.val_rect.min.x + 3.0, row.val_rect.min.y + 2.0),
            Pos2::new((row.val_rect.max.x - 3.0).max(row.val_rect.min.x + 12.0), row.val_rect.max.y - 2.0),
        );
        let te_id = field_id.with("te");
        if edit.just_focused {
            ui.memory_mut(|m| m.request_focus(te_id));
            let mut state_te = egui::TextEdit::load_state(ui.ctx(), te_id).unwrap_or_default();
            let ccr = egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(edit.buffer.chars().count()),
            );
            state_te.cursor.set_char_range(Some(ccr));
            state_te.store(ui.ctx(), te_id);
            edit.just_focused = false;
        }
        let te_resp = ui.put(
            te_rect,
            egui::TextEdit::singleline(&mut edit.buffer)
                .id(te_id)
                .frame(egui::Frame::NONE)
                .font(egui::FontId::proportional(11.0))
                .text_color(val_fg),
        );
        let (enter, esc, up, down) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::Enter),
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown),
            )
        });
        let parse_buf = |buf: &str| -> Option<f32> {
            let trimmed = buf.trim();
            if trimmed == "-∞" || trimmed.eq_ignore_ascii_case("-inf") {
                return Some(min_val);
            }
            let cleaned = trimmed
                .trim_end_matches("dB")
                .trim_end_matches("db")
                .trim_end_matches('s')
                .trim_end_matches('S')
                .trim();
            cleaned.parse::<f32>().ok().filter(|v| v.is_finite())
        };
        if esc {
            ui.ctx()
                .data_mut(|d| d.insert_temp::<Option<AudioSpinBoxEditState>>(edit_key, None));
        } else if up || down {
            let base = parse_buf(&edit.buffer).unwrap_or(display_val);
            let dir = if up { 1.0 } else { -1.0 };
            let nv = round_tenth((base + dir * step).clamp(min_val, max_val));
            edit.buffer = format!("{nv:.1}");
            out_val = Some((nv, true));
            ui.ctx().data_mut(|d| d.insert_temp(edit_key, Some(edit)));
        } else if enter || te_resp.lost_focus() {
            if let Some(parsed) = parse_buf(&edit.buffer) {
                let nv = round_tenth(parsed.clamp(min_val, max_val));
                if (nv - value).abs() > 1e-4 {
                    out_val = Some((nv, true));
                }
            }
            ui.ctx()
                .data_mut(|d| d.insert_temp::<Option<AudioSpinBoxEditState>>(edit_key, None));
        } else {
            ui.ctx().data_mut(|d| d.insert_temp(edit_key, Some(edit)));
        }
    } else {
        let val_hit = row.val_rect.intersect(clip);
        let val_resp = if enabled && val_hit.is_positive() {
            Some(ui.interact(val_hit, field_id, Sense::click_and_drag()))
        } else {
            None
        };
        let val_hovered = val_resp.as_ref().is_some_and(|r| r.hovered() || r.dragged());
        if let Some(ref vr) = val_resp {
            if vr.dragged() {
                ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                let delta_scale = if unit == "dB" { 0.25 } else { 0.05 };
                let dx = vr.drag_delta().x;
                if dx.abs() > 0.1 {
                    let nv = round_tenth((display_val + dx * delta_scale).clamp(min_val, max_val));
                    display_val = nv;
                    out_val = Some((nv, vr.drag_started()));
                }
            } else if vr.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::Text);
                let wheel_y = ui.input(|i| i.smooth_scroll_delta.y);
                if wheel_y.abs() > 1.0 {
                    let dir = if wheel_y > 0.0 { 1.0 } else { -1.0 };
                    let nv = round_tenth((display_val + dir * step).clamp(min_val, max_val));
                    display_val = nv;
                    out_val = Some((nv, true));
                }
            }
            if vr.clicked() {
                ui.ctx().data_mut(|d| {
                    d.insert_temp(
                        edit_key,
                        Some(AudioSpinBoxEditState {
                            field_id,
                            buffer: format!("{display_val:.1}"),
                            just_focused: true,
                        }),
                    );
                });
            }
        }
        let val_bg = if val_hovered {
            Color32::from_rgb(0x22, 0x22, 0x25)
        } else {
            Color32::from_rgb(0x1A, 0x1A, 0x1C)
        };
        ui.painter()
            .rect_filled(row.val_rect, CornerRadius::same(4), val_bg);
        let txt = format_audio_spinbox_value(display_val, min_val, unit);
        cleartype_text.paint_center_w(
            ui,
            row.val_rect.center().round(),
            &txt,
            11.0,
            CtWeight::Regular,
            val_fg,
            val_bg,
        );
    }

    // --- 3. Separate Vertical Stepper Pill (`16×22`, `#3B3B3E`, `r=4`, crisp white `^`/`v`) ---
    let step_hit = row.step_rect.intersect(clip);
    let step_resp = if enabled && step_hit.is_positive() {
        Some(ui.interact(step_hit, egui::Id::NULL.with((id_key, "stepper")), Sense::click()))
    } else {
        None
    };
    let step_hovered = step_resp.as_ref().is_some_and(egui::Response::hovered);
    if step_hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if let Some(ref sr) = step_resp {
        if sr.clicked() {
            if let Some(p) = sr.interact_pointer_pos() {
                let dir = if p.y < row.step_rect.center().y { 1.0 } else { -1.0 };
                let nv = round_tenth((display_val + dir * step).clamp(min_val, max_val));
                out_val = Some((nv, true));
            }
        }
    }
    let step_bg = if !enabled {
        Color32::from_rgb(0x2D, 0x2D, 0x30)
    } else if step_hovered {
        Color32::from_rgb(0x4A, 0x4A, 0x4F)
    } else {
        Color32::from_rgb(0x3B, 0x3B, 0x3E)
    };
    ui.painter()
        .rect_filled(row.step_rect, CornerRadius::same(4), step_bg);
    let scx = row.step_rect.center().x;
    let scy = row.step_rect.center().y;
    let chev_col = if enabled {
        Color32::from_rgb(0xEA, 0xEA, 0xEE)
    } else {
        Color32::from_rgb(0x6E, 0x6E, 0x74)
    };
    let cst = Stroke::new(1.4, chev_col);
    ui.painter().line_segment([Pos2::new(scx - 2.6, scy - 2.2), Pos2::new(scx, scy - 4.8)], cst);
    ui.painter().line_segment([Pos2::new(scx, scy - 4.8), Pos2::new(scx + 2.6, scy - 2.2)], cst);
    ui.painter().line_segment([Pos2::new(scx - 2.6, scy + 2.2), Pos2::new(scx, scy + 4.8)], cst);
    ui.painter().line_segment([Pos2::new(scx, scy + 4.8), Pos2::new(scx + 2.6, scy + 2.2)], cst);

    *y += 43.0;
    (out_val, kf_click)
}

/// Exact CapCut 10.0 `SoundEditSettingSubView.qml:612-658` + `VEDegreeSlider.qml` `Intensity` row
/// (`degreeTable: [0, 25, 50, 75, 100]`, `stepSize: 25`, `5` crisp `1×8px` vertical ticks,
/// `#FAFAFA` filled track, `8×11` vertical capsule thumb, `72px` `VESpinBox` = `54×22` `#1A1A1C` +
/// `2px` gap + `16×22` `#3B3B3E` stepper flush at `right_x`, `spinBoxLeftMargin: 18px`).
#[allow(clippy::too_many_arguments)]
fn paint_enhance_voice_degree_slider_row(
    ui: &mut egui::Ui,
    sec_div_y: f32,
    left_x: f32,
    right_x: f32,
    enabled: bool,
    intensity: u8,
    clip: Rect,
    panel_bg: Color32,
    cleartype_text: &mut ClearTypeTextCache,
) -> Option<(u8, bool)> {
    let mut out_val: Option<(u8, bool)> = None;
    let mut display_val = snap_enhance_voice_intensity(f32::from(intensity));

    let label_fg = if enabled {
        rgb(EditorPalette::TEXT_PRIMARY)
    } else {
        Color32::from_rgba_unmultiplied(0xE8, 0xE8, 0xEC, 90)
    };
    let label_cy = (sec_div_y + 60.0).round();
    let label_w = cleartype_text.measure_width(ui, "Intensity", 11.0, CtWeight::Regular, label_fg, panel_bg);
    cleartype_text.paint_left_center_w(
        ui,
        Pos2::new(left_x, label_cy),
        "Intensity",
        11.0,
        CtWeight::Regular,
        label_fg,
        panel_bg,
    );
    if enabled {
        let lbl_hit = Rect::from_min_size(Pos2::new(left_x, label_cy - 8.0), Vec2::new(label_w + 6.0, 16.0))
            .intersect(clip);
        if lbl_hit.is_positive() {
            let lr = ui.interact(lbl_hit, egui::Id::NULL.with("ed_audio_enhv_int_lbl"), Sense::click());
            if lr.double_clicked() && display_val != ENHANCE_VOICE_DEFAULT_INTENSITY {
                display_val = ENHANCE_VOICE_DEFAULT_INTENSITY;
                out_val = Some((display_val, true));
            }
        }
    }

    // `VESpinBox` (`width: 72` = `54×22` value box + `2px` gap + `16×22` stepper) flush with `right_x`
    // (no keyframe cluster because `useKeyFrame: false, alignKeyFrame: false` on `vocalBeautifyGroup`).
    let row_y = (sec_div_y + 67.0).round();
    let sy = (row_y + 11.0).round();
    let step_rect = Rect::from_min_size(Pos2::new((right_x - 16.0).round(), row_y), Vec2::new(16.0, 22.0));
    let val_rect = Rect::from_min_size(Pos2::new((step_rect.min.x - 2.0 - 54.0).round(), row_y), Vec2::new(54.0, 22.0));
    let track_min_x = left_x;
    let track_max_x = (val_rect.min.x - 18.0).max(track_min_x + 40.0).round();
    let slider_rect = Rect::from_min_max(Pos2::new(track_min_x, row_y), Pos2::new(track_max_x, row_y + 22.0));

    // --- 1. Interactive `VEDegreeSlider` (`0 / 25 / 50 / 75 / 100` snap) ---
    let slider_hit = slider_rect.expand2(Vec2::new(4.0, 0.0)).intersect(clip);
    if enabled && slider_hit.is_positive() {
        let sr = ui.interact(slider_hit, egui::Id::NULL.with("ed_audio_enhv_sl"), Sense::click_and_drag());
        if sr.hovered() || sr.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if sr.double_clicked() {
            display_val = ENHANCE_VOICE_DEFAULT_INTENSITY;
            out_val = Some((display_val, true));
        } else if sr.clicked() || sr.dragged() {
            if let Some(p) = sr.interact_pointer_pos() {
                let t = ((p.x - track_min_x) / (track_max_x - track_min_x).max(1.0)).clamp(0.0, 1.0);
                let snapped = snap_enhance_voice_intensity(t * 100.0);
                display_val = snapped;
                let record_undo = sr.clicked() || sr.drag_started();
                out_val = Some((snapped, record_undo));
            }
        }
    }

    let track_r = Rect::from_min_max(Pos2::new(track_min_x, sy - 1.0), Pos2::new(track_max_x, sy + 1.0));
    ui.painter()
        .rect_filled(track_r, CornerRadius::same(1), Color32::from_rgb(0x40, 0x40, 0x40));
    let frac = (f32::from(display_val) / 100.0).clamp(0.0, 1.0);
    let kx = (track_min_x + frac * (track_max_x - track_min_x)).round();
    let active_fill = if enabled {
        Color32::from_rgb(0xFA, 0xFA, 0xFA)
    } else {
        Color32::from_rgb(0x5A, 0x5A, 0x60)
    };
    if kx > track_min_x + 0.5 {
        ui.painter().rect_filled(
            Rect::from_min_max(Pos2::new(track_min_x, sy - 1.0), Pos2::new(kx, sy + 1.0)),
            CornerRadius::same(1),
            active_fill,
        );
    }

    // 5 crisp `1×8px` vertical tick marks at `0%, 25%, 50%, 75%, 100%` (`VEDegreeSlider.qml`).
    for step in 0..=4 {
        let step_val = (step as u8) * ENHANCE_VOICE_STEP;
        let tx_tick = (track_min_x + (step as f32 / 4.0) * (track_max_x - track_min_x)).round();
        let tick_col = if !enabled {
            Color32::from_rgba_unmultiplied(0xFA, 0xFA, 0xFA, 56)
        } else if step_val <= display_val {
            Color32::from_rgb(0xFA, 0xFA, 0xFA)
        } else {
            Color32::from_rgb(0x8A, 0x8A, 0x90)
        };
        ui.painter().rect_filled(
            Rect::from_min_max(Pos2::new(tx_tick, sy - 4.0), Pos2::new(tx_tick + 1.0, sy + 4.0)),
            CornerRadius::ZERO,
            tick_col,
        );
    }

    let knob_col = if enabled {
        Color32::WHITE
    } else {
        Color32::from_rgb(0x6E, 0x6E, 0x74)
    };
    ui.painter().rect_filled(
        Rect::from_center_size(Pos2::new(kx, sy), Vec2::new(8.0, 11.0)),
        CornerRadius::same(3),
        knob_col,
    );

    // --- 2. Dark Editable Value Box (`54×22`, `#1A1A1C`, integer `"75"`) ---
    let field_id = egui::Id::NULL.with("ed_audio_enhv_int_valbox");
    let edit_key = egui::Id::NULL.with("ed_audio_active_spinbox_edit");
    let mut active_edit: Option<AudioSpinBoxEditState> = ui
        .ctx()
        .data_mut(|d| d.get_temp::<Option<AudioSpinBoxEditState>>(edit_key).flatten());
    let is_editing = enabled && active_edit.as_ref().is_some_and(|e| e.field_id == field_id);
    let val_fg = if enabled {
        Color32::from_rgb(0xF0, 0xF0, 0xF4)
    } else {
        Color32::from_rgb(0x68, 0x68, 0x6E)
    };

    if is_editing {
        let mut edit = active_edit.take().unwrap();
        let edit_bg = Color32::from_rgb(0x1E, 0x1E, 0x22);
        ui.painter().rect(
            val_rect,
            CornerRadius::same(4),
            edit_bg,
            Stroke::new(1.0, rgb(EditorPalette::BRAND_CYAN)),
            StrokeKind::Inside,
        );
        let te_rect = Rect::from_min_max(
            Pos2::new(val_rect.min.x + 3.0, val_rect.min.y + 2.0),
            Pos2::new((val_rect.max.x - 3.0).max(val_rect.min.x + 12.0), val_rect.max.y - 2.0),
        );
        let te_id = field_id.with("te");
        if edit.just_focused {
            ui.memory_mut(|m| m.request_focus(te_id));
            let mut state_te = egui::TextEdit::load_state(ui.ctx(), te_id).unwrap_or_default();
            let ccr = egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(edit.buffer.chars().count()),
            );
            state_te.cursor.set_char_range(Some(ccr));
            state_te.store(ui.ctx(), te_id);
            edit.just_focused = false;
        }
        let te_resp = ui.put(
            te_rect,
            egui::TextEdit::singleline(&mut edit.buffer)
                .id(te_id)
                .frame(egui::Frame::NONE)
                .font(egui::FontId::proportional(11.0))
                .text_color(val_fg),
        );
        let (enter, esc, up, down) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::Enter),
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown),
            )
        });
        if esc {
            ui.ctx()
                .data_mut(|d| d.insert_temp::<Option<AudioSpinBoxEditState>>(edit_key, None));
        } else if up || down {
            let base = edit
                .buffer
                .trim()
                .parse::<f32>()
                .ok()
                .map(snap_enhance_voice_intensity)
                .unwrap_or(display_val);
            let nv = if up {
                base.saturating_add(ENHANCE_VOICE_STEP).min(100)
            } else {
                base.saturating_sub(ENHANCE_VOICE_STEP)
            };
            edit.buffer = format!("{nv}");
            out_val = Some((nv, true));
            ui.ctx().data_mut(|d| d.insert_temp(edit_key, Some(edit)));
        } else if enter || te_resp.lost_focus() {
            if let Ok(parsed) = edit.buffer.trim().parse::<f32>() {
                let snapped = snap_enhance_voice_intensity(parsed);
                if snapped != intensity {
                    out_val = Some((snapped, true));
                }
            }
            ui.ctx()
                .data_mut(|d| d.insert_temp::<Option<AudioSpinBoxEditState>>(edit_key, None));
        } else {
            ui.ctx().data_mut(|d| d.insert_temp(edit_key, Some(edit)));
        }
    } else {
        let val_hit = val_rect.intersect(clip);
        let val_resp = if enabled && val_hit.is_positive() {
            Some(ui.interact(val_hit, field_id, Sense::click_and_drag()))
        } else {
            None
        };
        let val_hovered = val_resp.as_ref().is_some_and(|r| r.hovered() || r.dragged());
        if let Some(ref vr) = val_resp {
            if vr.dragged() {
                ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                let dx = vr.drag_delta().x;
                if dx.abs() >= 10.0 {
                    let nv = if dx > 0.0 {
                        display_val.saturating_add(ENHANCE_VOICE_STEP).min(100)
                    } else {
                        display_val.saturating_sub(ENHANCE_VOICE_STEP)
                    };
                    if nv != display_val {
                        display_val = nv;
                        out_val = Some((nv, vr.drag_started()));
                    }
                }
            } else if vr.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::Text);
                let wheel_y = ui.input(|i| i.smooth_scroll_delta.y);
                if wheel_y.abs() > 1.0 {
                    let nv = if wheel_y > 0.0 {
                        display_val.saturating_add(ENHANCE_VOICE_STEP).min(100)
                    } else {
                        display_val.saturating_sub(ENHANCE_VOICE_STEP)
                    };
                    if nv != display_val {
                        display_val = nv;
                        out_val = Some((nv, true));
                    }
                }
            }
            if vr.clicked() {
                ui.ctx().data_mut(|d| {
                    d.insert_temp(
                        edit_key,
                        Some(AudioSpinBoxEditState {
                            field_id,
                            buffer: format!("{display_val}"),
                            just_focused: true,
                        }),
                    );
                });
            }
        }
        let val_bg = if val_hovered {
            Color32::from_rgb(0x22, 0x22, 0x25)
        } else {
            Color32::from_rgb(0x1A, 0x1A, 0x1C)
        };
        ui.painter()
            .rect_filled(val_rect, CornerRadius::same(4), val_bg);
        let txt = format!("{display_val}");
        cleartype_text.paint_center_w(
            ui,
            val_rect.center().round(),
            &txt,
            11.0,
            CtWeight::Regular,
            val_fg,
            val_bg,
        );
    }

    // --- 3. Separate Vertical Stepper Pill (`16×22`, `#3B3B3E`, `±25` degree steps) ---
    let step_hit = step_rect.intersect(clip);
    let step_resp = if enabled && step_hit.is_positive() {
        Some(ui.interact(step_hit, egui::Id::NULL.with("ed_audio_enhv_int_stepper"), Sense::click()))
    } else {
        None
    };
    let step_hovered = step_resp.as_ref().is_some_and(egui::Response::hovered);
    if step_hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if let Some(ref sr) = step_resp {
        if sr.clicked() {
            if let Some(p) = sr.interact_pointer_pos() {
                let nv = if p.y < step_rect.center().y {
                    display_val.saturating_add(ENHANCE_VOICE_STEP).min(100)
                } else {
                    display_val.saturating_sub(ENHANCE_VOICE_STEP)
                };
                if nv != display_val {
                    out_val = Some((nv, true));
                }
            }
        }
    }
    let step_bg = if !enabled {
        Color32::from_rgb(0x2D, 0x2D, 0x30)
    } else if step_hovered {
        Color32::from_rgb(0x4A, 0x4A, 0x4F)
    } else {
        Color32::from_rgb(0x3B, 0x3B, 0x3E)
    };
    ui.painter()
        .rect_filled(step_rect, CornerRadius::same(4), step_bg);
    let scx = step_rect.center().x;
    let scy = step_rect.center().y;
    let chev_col = if enabled {
        Color32::from_rgb(0xEA, 0xEA, 0xEE)
    } else {
        Color32::from_rgb(0x6E, 0x6E, 0x74)
    };
    let cst = Stroke::new(1.4, chev_col);
    ui.painter().line_segment([Pos2::new(scx - 2.6, scy - 2.2), Pos2::new(scx, scy - 4.8)], cst);
    ui.painter().line_segment([Pos2::new(scx, scy - 4.8), Pos2::new(scx + 2.6, scy - 2.2)], cst);
    ui.painter().line_segment([Pos2::new(scx - 2.6, scy + 2.2), Pos2::new(scx, scy + 4.8)], cst);
    ui.painter().line_segment([Pos2::new(scx, scy + 4.8), Pos2::new(scx + 2.6, scy + 2.2)], cst);

    out_val
}

fn paint_caret(painter: &egui::Painter, center: Pos2, up: bool, color: Color32) {
    let pts = if up {
        vec![Pos2::new(center.x, center.y - 2.5), Pos2::new(center.x - 3.5, center.y + 2.0), Pos2::new(center.x + 3.5, center.y + 2.0)]
    } else {
        vec![Pos2::new(center.x, center.y + 2.5), Pos2::new(center.x - 3.5, center.y - 2.0), Pos2::new(center.x + 3.5, center.y - 2.0)]
    };
    painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_tab_sections_match_capcut_screenshots() {
        assert_eq!(AUDIO_SUB_TABS, ["Basic", "Voice changer"]);
        assert_eq!(AUDIO_SECTIONS.len(), 5);
        assert_eq!(AUDIO_SECTIONS[0].label, "Enhance voice");
        assert!(AUDIO_SECTIONS[0].has_help);
        assert_eq!(AUDIO_SECTIONS[0].badge, AudioBadge::Pro);
        assert_eq!(AUDIO_SECTIONS[1].label, "Video translator");
        assert_eq!(AUDIO_SECTIONS[2].label, "Reduce noise");
        assert!(!AUDIO_SECTIONS[2].has_caret);
        assert_eq!(AUDIO_SECTIONS[3].label, "Isolate voice");
        assert_eq!(AUDIO_SECTIONS[3].badge, AudioBadge::Free);
        assert_eq!(AUDIO_SECTIONS[4].label, "Fill channel");
        assert_eq!(AUDIO_SECTIONS[4].right, AudioRight::ResetAndKeyframe);
        assert_eq!(VOICE_FILTER_CARDS.len(), 165);
        assert_eq!(VOICE_FILTER_CARDS[0].label, "Original");
        assert!(!VOICE_FILTER_CARDS[0].pro && !VOICE_FILTER_CARDS[0].download);
        assert_eq!(VOICE_FILTER_CARDS[1].label, "Sweet");
        assert!(VOICE_FILTER_CARDS[1].pro && !VOICE_FILTER_CARDS[1].download);
        assert_eq!(VOICE_FILTER_CARDS[4].label, "Mic Malfunction");
        assert!(VOICE_FILTER_CARDS[4].pro && VOICE_FILTER_CARDS[4].download);
        assert_eq!(VOICE_FILTER_CARDS[131].label, "Distrorted Electron");
        assert!(VOICE_FILTER_CARDS[131].pro && VOICE_FILTER_CARDS[131].download);
        assert_eq!(VOICE_FILTER_CARDS[132].label, "B&W TV");
        assert_eq!(VOICE_FILTER_CARDS[164].label, "Commuting");
        assert!(VOICE_FILTER_CARDS[164].pro && VOICE_FILTER_CARDS[164].download);
        assert_eq!(VOICE_CHARACTER_CARDS.len(), 136);
        assert_eq!(VOICE_CHARACTER_CARDS[0].label, "Original");
        assert!(!VOICE_CHARACTER_CARDS[0].pro && !VOICE_CHARACTER_CARDS[0].download);
        assert_eq!(VOICE_CHARACTER_CARDS[1].label, "GingerBread");
        assert!(VOICE_CHARACTER_CARDS[1].pro && !VOICE_CHARACTER_CARDS[1].download);
        assert_eq!(VOICE_CHARACTER_CARDS[135].label, "Uncle Nonchalant");
        assert!(!VOICE_CHARACTER_CARDS[135].pro && !VOICE_CHARACTER_CARDS[135].download);
        assert_eq!(SPEECH_TO_SONG_CARDS.len(), 6);
        assert!(SPEECH_TO_SONG_CARDS[0].label.is_empty());
        assert_eq!(SPEECH_TO_SONG_CARDS[1].label, "R&B");
        assert!(SPEECH_TO_SONG_CARDS[1].pro);
        assert_eq!(SPEECH_TO_SONG_CARDS[5].label, "Folk");
        assert!(!SPEECH_TO_SONG_CARDS[5].pro);
    }

    #[test]
    fn capcut_10_audio_basic_inspector_slider_split_spinbox_stepper_and_reset_work() {
        let ctx = egui::Context::default();
        let icons = EditorIconTextures::load(&ctx);
        let mut ct = ClearTypeTextCache::default();
        let mut st = EditorWorkspaceState::new_project("AudioBasicUi", "C:/Drafts");
        let mid = st.add_imported_media(
            "C:/tmp/sample.wav".to_owned(),
            "Extracted20261222-2".to_owned(),
            capcut_core::editor::MediaAssetKind::Audio,
            40.0,
            0,
            0,
            0.0,
            "20:44:00".to_owned(),
        );
        let _ = st.add_media_to_timeline_on_track(
            mid,
            0.0,
            1.0,
            timeline::audio_track_index(0),
            0.0,
            false,
            "20:44:01".to_owned(),
        );
        let mut scroll_y = 0.0_f32;
        let panel_rect = Rect::from_min_size(Pos2::new(488.0, 44.0), Vec2::new(368.0, 380.0));
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));

        let step = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    scroll_y: &mut f32,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    events: Vec<egui::Event>| {
            let mut raw = egui::RawInput::default();
            raw.screen_rect = Some(screen);
            raw.time = Some(t);
            raw.events = events;
            let mut out = ctx.run_ui(raw, |ui| {
                show_audio_inspector_panel(ui, panel_rect, st, scroll_y, None, None, None, None, &icons, ct);
            });
            out.textures_delta.clear();
            out.shapes
        };

        let shapes = step(&ctx, &mut st, &mut scroll_y, &mut ct, 0.0, vec![]);
        let dark_val_boxes = shapes
            .iter()
            .filter(|cs| {
                matches!(
                    &cs.shape,
                    egui::Shape::Rect(rs)
                        if rs.fill == Color32::from_rgb(0x1A, 0x1A, 0x1C)
                            && (rs.rect.width() - 54.0).abs() <= 1.0
                            && (rs.rect.height() - 22.0).abs() <= 1.0
                )
            })
            .count();
        let sep_steppers = shapes
            .iter()
            .filter(|cs| {
                matches!(
                    &cs.shape,
                    egui::Shape::Rect(rs)
                        if rs.fill == Color32::from_rgb(0x3B, 0x3B, 0x3E)
                            && (rs.rect.width() - 16.0).abs() <= 1.0
                            && (rs.rect.height() - 22.0).abs() <= 1.0
                )
            })
            .count();
        let white_capsules = shapes
            .iter()
            .filter(|cs| {
                matches!(
                    &cs.shape,
                    egui::Shape::Rect(rs)
                        if rs.fill == Color32::WHITE
                            && (rs.rect.width() - 8.0).abs() <= 0.5
                            && (rs.rect.height() - 11.0).abs() <= 0.5
                )
            })
            .count();
        assert_eq!(dark_val_boxes, 3, "expected 3 separate 54x22 #1A1A1C spinbox value fields");
        assert_eq!(sep_steppers, 3, "expected 3 separate 16x22 #3B3B3E stepper pills");
        assert_eq!(white_capsules, 3, "expected 3 crisp 8x11 white vertical capsule slider thumbs");

        // Verify exact CapCut QML geometry (`ParamSettingSliderView.qml`, `VESpinBoxSlider.qml`, `VEKeyFrame.qml`).
        let left_x = (panel_rect.min.x + 12.0).round();
        let right_x = (panel_rect.max.x - 12.0).round();
        let vol_sy = (panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT + 16.0 + 38.0 + 23.0).round();
        let vol_layout = compute_audio_slider_row_layout(left_x, right_x, vol_sy);
        assert_eq!(vol_layout.track_min_x, left_x, "track must start flush at left_x");
        assert_eq!(vol_layout.val_rect.min.x - vol_layout.track_max_x, 18.0, "spinBoxLeftMargin must be 18px");
        assert_eq!(vol_layout.step_rect.min.x - vol_layout.val_rect.max.x, 2.0, "value-stepper gap must be 2px (54+2+16=72)");
        assert_eq!(vol_layout.kf_rect.min.x - vol_layout.step_rect.max.x, 4.0, "kRightMargin before VEKeyFrame must be 4px");
        assert_eq!(vol_layout.kf_rect.width(), 32.0, "VEKeyFrame width must be 32px");

        // Verify pure `#FAFAFA` (`LVColor.White0`) active track fill when Fade in > 0.
        assert!(st.set_selected_clip_fade_in_secs(7.6, true));
        let fade_shapes = step(&ctx, &mut st, &mut scroll_y, &mut ct, 0.02, vec![]);
        let active_white_fills = fade_shapes
            .iter()
            .filter(|cs| {
                matches!(
                    &cs.shape,
                    egui::Shape::Rect(rs)
                        if rs.fill == Color32::from_rgb(0xFA, 0xFA, 0xFA)
                            && (rs.rect.height() - 2.0).abs() <= 0.5
                            && rs.rect.width() > 50.0
                )
            })
            .count();
        assert_eq!(active_white_fills, 1, "active Fade in slider fill must use CapCut #FAFAFA White0");

        // Click upper half of Volume stepper pill (`+0.1 dB`) and verify domain update.
        let step_up = Pos2::new(vol_layout.step_rect.center().x, vol_layout.step_rect.min.y + 4.0);
        let _ = step(&ctx, &mut st, &mut scroll_y, &mut ct, 0.05, vec![egui::Event::PointerMoved(step_up)]);
        let _ = step(
            &ctx,
            &mut st,
            &mut scroll_y,
            &mut ct,
            0.10,
            vec![
                egui::Event::PointerMoved(step_up),
                egui::Event::PointerButton {
                    pos: step_up,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let _ = step(
            &ctx,
            &mut st,
            &mut scroll_y,
            &mut ct,
            0.15,
            vec![
                egui::Event::PointerMoved(step_up),
                egui::Event::PointerButton {
                    pos: step_up,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        assert!(
            (st.selected_clip_audio_basic_snapshot().volume_db - 0.1).abs() < 0.02,
            "clicking Volume stepper up must increment by +0.1dB"
        );
    }

    #[test]
    fn capcut_10_audio_basic_volume_keyframes_interactive_and_fade_keyframes_disabled() {
        let ctx = egui::Context::default();
        let icons = EditorIconTextures::load(&ctx);
        let mut ct = ClearTypeTextCache::default();
        let mut st = EditorWorkspaceState::new_project("AudioBasicKf", "C:/Drafts");
        let mid = st.add_imported_media(
            "C:/tmp/kf_sample.wav".to_owned(),
            "Extracted20261222-2".to_owned(),
            capcut_core::editor::MediaAssetKind::Audio,
            40.0,
            0,
            0,
            0.0,
            "20:44:00".to_owned(),
        );
        let _ = st.add_media_to_timeline_on_track(
            mid,
            0.0,
            1.0,
            timeline::audio_track_index(0),
            0.0,
            false,
            "20:44:01".to_owned(),
        );
        let mut scroll_y = 0.0_f32;
        let panel_rect = Rect::from_min_size(Pos2::new(488.0, 44.0), Vec2::new(368.0, 380.0));
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));

        let step = |ctx: &egui::Context,
                    st: &mut EditorWorkspaceState,
                    scroll_y: &mut f32,
                    ct: &mut ClearTypeTextCache,
                    t: f64,
                    events: Vec<egui::Event>| {
            let mut raw = egui::RawInput::default();
            raw.screen_rect = Some(screen);
            raw.time = Some(t);
            raw.events = events;
            let mut out = ctx.run_ui(raw, |ui| {
                show_audio_inspector_panel(ui, panel_rect, st, scroll_y, None, None, None, None, &icons, ct);
            });
            out.textures_delta.clear();
            out.shapes
        };

        let left_x = (panel_rect.min.x + 12.0).round();
        let right_x = (panel_rect.max.x - 12.0).round();
        let vol_sy = (panel_rect.min.y + EditorLayoutMetrics::PANEL_HEADER_HEIGHT + 16.0 + 38.0 + 23.0).round();
        let fi_sy = vol_sy + 43.0;
        let vol_row = compute_audio_slider_row_layout(left_x, right_x, vol_sy);
        let fi_row = compute_audio_slider_row_layout(left_x, right_x, fi_sy);

        // 1. Clicking Fade in's disabled `< ◇ >` diamond must do nothing (`keyFrameEnabled: false`).
        let fi_mid = fi_row.kf_rect.center();
        let _ = step(&ctx, &mut st, &mut scroll_y, &mut ct, 0.0, vec![egui::Event::PointerMoved(fi_mid)]);
        let _ = step(
            &ctx,
            &mut st,
            &mut scroll_y,
            &mut ct,
            0.05,
            vec![
                egui::Event::PointerMoved(fi_mid),
                egui::Event::PointerButton {
                    pos: fi_mid,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let _ = step(
            &ctx,
            &mut st,
            &mut scroll_y,
            &mut ct,
            0.10,
            vec![
                egui::Event::PointerMoved(fi_mid),
                egui::Event::PointerButton {
                    pos: fi_mid,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        assert!(!st.selected_clip_audio_basic_snapshot().kf.has_any);

        // 2. Clicking Volume's `◇` adds a keyframe at playhead 0.0s and paints cyan diamonds on BOTH Basic header and Volume row.
        let vol_mid = vol_row.kf_rect.center();
        let _ = step(&ctx, &mut st, &mut scroll_y, &mut ct, 0.15, vec![egui::Event::PointerMoved(vol_mid)]);
        let _ = step(
            &ctx,
            &mut st,
            &mut scroll_y,
            &mut ct,
            0.20,
            vec![
                egui::Event::PointerMoved(vol_mid),
                egui::Event::PointerButton {
                    pos: vol_mid,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let _ = step(
            &ctx,
            &mut st,
            &mut scroll_y,
            &mut ct,
            0.25,
            vec![
                egui::Event::PointerMoved(vol_mid),
                egui::Event::PointerButton {
                    pos: vol_mid,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        assert!(st.selected_clip_audio_basic_snapshot().kf.at_playhead);
        let active_shapes = step(&ctx, &mut st, &mut scroll_y, &mut ct, 0.30, vec![]);
        let cyan_diamonds = active_shapes
            .iter()
            .filter(|cs| {
                matches!(
                    &cs.shape,
                    egui::Shape::Path(ps)
                        if ps.fill == rgb(EditorPalette::BRAND_CYAN) && ps.points.len() == 4
                )
            })
            .count();
        assert_eq!(cyan_diamonds, 2, "both Basic header and Volume row diamonds must turn cyan at keyframe");

        // 3. Seek to 5.0s, add 2nd keyframe (+6dB), click `<` on Volume row -> playhead jumps back to 0.0s!
        st.timeline_playhead_secs = 5.0;
        assert!(st.set_selected_clip_volume_db(6.0, true));
        let prev_pt = Pos2::new(vol_row.kf_rect.center().x - 11.5, vol_row.kf_rect.center().y);
        let _ = step(&ctx, &mut st, &mut scroll_y, &mut ct, 0.35, vec![egui::Event::PointerMoved(prev_pt)]);
        let _ = step(
            &ctx,
            &mut st,
            &mut scroll_y,
            &mut ct,
            0.40,
            vec![
                egui::Event::PointerMoved(prev_pt),
                egui::Event::PointerButton {
                    pos: prev_pt,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let _ = step(
            &ctx,
            &mut st,
            &mut scroll_y,
            &mut ct,
            0.45,
            vec![
                egui::Event::PointerMoved(prev_pt),
                egui::Event::PointerButton {
                    pos: prev_pt,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        assert!((st.timeline_playhead_secs - 0.0).abs() < 1e-4, "clicking '<' must jump playhead to previous Volume keyframe");
    }

    #[test]
    fn capcut_10_normalize_loudness_ui_states_processing_and_minus_23_lufs_subtitle() {
        let ctx = egui::Context::default();
        let icons = EditorIconTextures::load(&ctx);
        let mut ct = ClearTypeTextCache::default();
        let mut st = EditorWorkspaceState::new_project("NormUi", "C:/Drafts");
        let mid = st.add_imported_media(
            "C:/tmp/norm_ui.wav".to_owned(),
            "Extracted20261222-2".to_owned(),
            capcut_core::editor::MediaAssetKind::Audio,
            40.0,
            0,
            0,
            0.0,
            "21:30:00".to_owned(),
        );
        let _ = st.add_media_to_timeline_on_track(
            mid,
            0.0,
            1.0,
            timeline::audio_track_index(0),
            0.0,
            false,
            "21:30:01".to_owned(),
        );
        let mut scroll_y = 0.0_f32;
        let panel_rect = Rect::from_min_size(Pos2::new(488.0, 44.0), Vec2::new(368.0, 420.0));
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 650.0));

        let run_frame = |ctx: &egui::Context,
                         st: &mut EditorWorkspaceState,
                         scroll_y: &mut f32,
                         prog: Option<u8>,
                         ct: &mut ClearTypeTextCache,
                         t: f64,
                         events: Vec<egui::Event>| {
            let mut raw = egui::RawInput::default();
            raw.screen_rect = Some(screen);
            raw.time = Some(t);
            raw.events = events;
            let mut out = ctx.run_ui(raw, |ui| {
                show_audio_inspector_panel(ui, panel_rect, st, scroll_y, prog, None, None, None, &icons, ct);
            });
            out.textures_delta.clear();
            out.shapes
        };

        // 1. Unchecked state: section divider-to-divider height is 86px (2-line description).
        let div_col = Color32::from_rgb(0x37, 0x37, 0x37);
        let div_ys = |shapes: &[egui::epaint::ClippedShape]| -> Vec<f32> {
            shapes
                .iter()
                .filter_map(|cs| match &cs.shape {
                    egui::Shape::Rect(rs)
                        if rs.fill == div_col && (rs.rect.height() - 1.0).abs() <= 0.1 && rs.rect.width() > 200.0 =>
                    {
                        Some(rs.rect.min.y)
                    }
                    _ => None,
                })
                .collect()
        };
        let s_off = run_frame(&ctx, &mut st, &mut scroll_y, None, &mut ct, 0.0, vec![]);
        let ys_off = div_ys(&s_off);
        assert!(ys_off.len() >= 2);
        let norm_h_off = ys_off[1] - ys_off[0];
        assert!(
            (norm_h_off - 86.0).abs() <= 1.0,
            "unchecked 2-line Normalize loudness section must span 86px, got {norm_h_off}"
        );

        // 2. Click checkbox to enable Normalize loudness -> updates clip state cleanly.
        let left_x = (panel_rect.min.x + 12.0).round();
        let chk_center = Pos2::new(left_x + 6.0, ys_off[0] + 16.0 + 11.0);
        let _ = run_frame(&ctx, &mut st, &mut scroll_y, None, &mut ct, 0.05, vec![egui::Event::PointerMoved(chk_center)]);
        let _ = run_frame(
            &ctx,
            &mut st,
            &mut scroll_y,
            None,
            &mut ct,
            0.10,
            vec![
                egui::Event::PointerMoved(chk_center),
                egui::Event::PointerButton {
                    pos: chk_center,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let _ = run_frame(
            &ctx,
            &mut st,
            &mut scroll_y,
            None,
            &mut ct,
            0.15,
            vec![
                egui::Event::PointerMoved(chk_center),
                egui::Event::PointerButton {
                    pos: chk_center,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        assert!(st.selected_clip_audio_basic_snapshot().normalize_loudness);

        // 3. While processing (`Some(42)`), keeps 2-line pre-done description + renders `Processing 42%`.
        let s_proc = run_frame(&ctx, &mut st, &mut scroll_y, Some(42), &mut ct, 0.20, vec![]);
        let ys_proc = div_ys(&s_proc);
        assert!((ys_proc[1] - ys_proc[0] - 86.0).abs() <= 1.0);

        // 4. Finished (`None` with checked): switches to 1-line `"Normalized loudness to -23 LUFS"`
        //    matching CapCut's exact `72px` divider-to-divider height (`media_1797949833116_00dc37e5.png`).
        let s_done = run_frame(&ctx, &mut st, &mut scroll_y, None, &mut ct, 0.25, vec![]);
        let ys_done = div_ys(&s_done);
        let norm_h_done = ys_done[1] - ys_done[0];
        assert!(
            (norm_h_done - 72.0).abs() <= 1.0,
            "completed 1-line Normalized loudness to -23 LUFS section must span 72px, got {norm_h_done}"
        );
    }

    #[test]
    fn capcut_10_enhance_voice_ui_degree_slider_ticks_snap_progress_and_reset() {
        let ctx = egui::Context::default();
        let icons = EditorIconTextures::load(&ctx);
        let mut ct = ClearTypeTextCache::default();
        let mut st = EditorWorkspaceState::new_project("EnhVUi", "C:/Drafts");
        let mid = st.add_imported_media(
            "C:/tmp/enhv_ui.wav".to_owned(),
            "Extracted20261222-1".to_owned(),
            capcut_core::editor::MediaAssetKind::Audio,
            40.0,
            0,
            0,
            0.0,
            "21:55:00".to_owned(),
        );
        let _ = st.add_media_to_timeline_on_track(
            mid,
            0.0,
            1.0,
            timeline::audio_track_index(0),
            0.0,
            false,
            "21:55:01".to_owned(),
        );
        let mut scroll_y = 0.0_f32;
        let panel_rect = Rect::from_min_size(Pos2::new(488.0, 44.0), Vec2::new(368.0, 520.0));
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 720.0));

        let run_frame = |ctx: &egui::Context,
                         st: &mut EditorWorkspaceState,
                         scroll_y: &mut f32,
                         enh_prog: Option<f32>,
                         ct: &mut ClearTypeTextCache,
                         t: f64,
                         events: Vec<egui::Event>| {
            let mut raw = egui::RawInput::default();
            raw.screen_rect = Some(screen);
            raw.time = Some(t);
            raw.events = events;
            let mut out = ctx.run_ui(raw, |ui| {
                show_audio_inspector_panel(ui, panel_rect, st, scroll_y, None, enh_prog, None, None, &icons, ct);
            });
            out.textures_delta.clear();
            out.shapes
        };

        let div_col = Color32::from_rgb(0x37, 0x37, 0x37);
        let div_ys = |shapes: &[egui::epaint::ClippedShape]| -> Vec<f32> {
            shapes
                .iter()
                .filter_map(|cs| match &cs.shape {
                    egui::Shape::Rect(rs)
                        if rs.fill == div_col && (rs.rect.height() - 1.0).abs() <= 0.1 && rs.rect.width() > 200.0 =>
                    {
                        Some(rs.rect.min.y)
                    }
                    _ => None,
                })
                .collect()
        };

        // 1. Collapsed default height = 54px (`16 + 22 + 16`).
        let s0 = run_frame(&ctx, &mut st, &mut scroll_y, None, &mut ct, 0.0, vec![]);
        let ys0 = div_ys(&s0);
        assert!(ys0.len() >= 3);
        let enh_top = ys0[1];
        assert!(
            ((ys0[2] - ys0[1]) - 54.0).abs() <= 1.0,
            "collapsed Enhance voice section must span 54px, got {}",
            ys0[2] - ys0[1]
        );

        // 2. Click checkbox to enable Enhance voice -> auto-expands to exact 106px (`media_1797951136135_3decae13.png`)
        //    with 5 vertical `1×8px` ticks (`0/25/50/75/100`) and active `#FAFAFA` track.
        let left_x = (panel_rect.min.x + 12.0).round();
        let right_x = (panel_rect.max.x - 12.0).round();
        let chk_pt = Pos2::new(left_x + 6.0, enh_top + 27.0);
        let _ = run_frame(&ctx, &mut st, &mut scroll_y, None, &mut ct, 0.05, vec![egui::Event::PointerMoved(chk_pt)]);
        let _ = run_frame(
            &ctx,
            &mut st,
            &mut scroll_y,
            None,
            &mut ct,
            0.10,
            vec![
                egui::Event::PointerMoved(chk_pt),
                egui::Event::PointerButton {
                    pos: chk_pt,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let _ = run_frame(
            &ctx,
            &mut st,
            &mut scroll_y,
            None,
            &mut ct,
            0.15,
            vec![
                egui::Event::PointerMoved(chk_pt),
                egui::Event::PointerButton {
                    pos: chk_pt,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        assert!(st.selected_clip_audio_basic_snapshot().enhance_voice);
        assert_eq!(st.selected_clip_audio_basic_snapshot().enhance_voice_intensity, 75);

        let s_exp = run_frame(&ctx, &mut st, &mut scroll_y, Some(7.8), &mut ct, 0.20, vec![]);
        let ys_exp = div_ys(&s_exp);
        let exp_h = ys_exp[2] - ys_exp[1];
        assert!(
            (exp_h - 106.0).abs() <= 1.0,
            "expanded Enhance voice section must span exact CapCut 106px, got {exp_h}"
        );
        let tick_count = s_exp
            .iter()
            .filter(|cs| {
                matches!(
                    &cs.shape,
                    egui::Shape::Rect(rs)
                        if (rs.rect.width() - 1.0).abs() <= 0.1
                            && (rs.rect.height() - 8.0).abs() <= 0.1
                            && (rs.fill == Color32::from_rgb(0xFA, 0xFA, 0xFA)
                                || rs.fill == Color32::from_rgb(0x8A, 0x8A, 0x90))
                )
            })
            .count();
        assert_eq!(tick_count, 5, "VEDegreeSlider must render 5 vertical 1x8 ticks (0/25/50/75/100)");

        // 3. Click stepper upper half (`+25` -> `100`), then click Reset (`75`).
        let step_up = Pos2::new(right_x - 8.0, enh_top + 67.0 + 4.0);
        let _ = run_frame(&ctx, &mut st, &mut scroll_y, None, &mut ct, 0.25, vec![egui::Event::PointerMoved(step_up)]);
        let _ = run_frame(
            &ctx,
            &mut st,
            &mut scroll_y,
            None,
            &mut ct,
            0.30,
            vec![
                egui::Event::PointerMoved(step_up),
                egui::Event::PointerButton {
                    pos: step_up,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let _ = run_frame(
            &ctx,
            &mut st,
            &mut scroll_y,
            None,
            &mut ct,
            0.35,
            vec![
                egui::Event::PointerMoved(step_up),
                egui::Event::PointerButton {
                    pos: step_up,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        assert_eq!(
            st.selected_clip_audio_basic_snapshot().enhance_voice_intensity,
            100,
            "Enhance voice stepper up must step by +25 (75 -> 100)"
        );

        let reset_pt = Pos2::new(right_x - 9.0, enh_top + 27.0);
        let _ = run_frame(&ctx, &mut st, &mut scroll_y, None, &mut ct, 0.40, vec![egui::Event::PointerMoved(reset_pt)]);
        let _ = run_frame(
            &ctx,
            &mut st,
            &mut scroll_y,
            None,
            &mut ct,
            0.45,
            vec![
                egui::Event::PointerMoved(reset_pt),
                egui::Event::PointerButton {
                    pos: reset_pt,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let _ = run_frame(
            &ctx,
            &mut st,
            &mut scroll_y,
            None,
            &mut ct,
            0.50,
            vec![
                egui::Event::PointerMoved(reset_pt),
                egui::Event::PointerButton {
                    pos: reset_pt,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        assert_eq!(
            st.selected_clip_audio_basic_snapshot().enhance_voice_intensity,
            75,
            "clicking Enhance voice Reset must restore intensity to 75"
        );
    }

    #[test]
    fn capcut_10_reduce_noise_ui_55px_geometry_checkbox_and_mixed_summary() {
        let ctx = egui::Context::default();
        let icons = EditorIconTextures::load(&ctx);
        let mut ct = ClearTypeTextCache::default();
        let mut st = EditorWorkspaceState::new_project("ReduceNoiseUi", "C:/Drafts");
        let mid = st.add_imported_media(
            "C:/tmp/rn_ui.wav".to_owned(),
            "Extracted20261222-1".to_owned(),
            capcut_core::editor::MediaAssetKind::Audio,
            40.0,
            0,
            0,
            0.0,
            "06:25:00".to_owned(),
        );
        let _ = st.add_media_to_timeline_on_track(
            mid,
            0.0,
            1.0,
            timeline::audio_track_index(0),
            0.0,
            false,
            "06:25:01".to_owned(),
        );
        let mut scroll_y = 0.0_f32;
        let panel_rect = Rect::from_min_size(Pos2::new(488.0, 44.0), Vec2::new(368.0, 620.0));
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 760.0));

        let run_frame = |ctx: &egui::Context,
                         st: &mut EditorWorkspaceState,
                         scroll_y: &mut f32,
                         ct: &mut ClearTypeTextCache,
                         t: f64,
                         events: Vec<egui::Event>| {
            let mut raw = egui::RawInput::default();
            raw.screen_rect = Some(screen);
            raw.time = Some(t);
            raw.events = events;
            let mut out = ctx.run_ui(raw, |ui| {
                show_audio_inspector_panel(ui, panel_rect, st, scroll_y, None, None, None, None, &icons, ct);
            });
            out.textures_delta.clear();
            out.shapes
        };

        let div_col = Color32::from_rgb(0x37, 0x37, 0x37);
        let div_ys = |shapes: &[egui::epaint::ClippedShape]| -> Vec<f32> {
            shapes
                .iter()
                .filter_map(|cs| match &cs.shape {
                    egui::Shape::Rect(rs)
                        if rs.fill == div_col && (rs.rect.height() - 1.0).abs() <= 0.1 && rs.rect.width() > 200.0 =>
                    {
                        Some(rs.rect.min.y)
                    }
                    _ => None,
                })
                .collect()
        };

        // Dividers: [0]=Normalize, [1]=Enhance voice, [2]=Audio translator, [3]=Reduce noise, [4]=Isolate voice.
        let s0 = run_frame(&ctx, &mut st, &mut scroll_y, &mut ct, 0.0, vec![]);
        let ys = div_ys(&s0);
        assert!(ys.len() >= 5, "expected >= 5 section dividers, got {}", ys.len());
        let rn_top = ys[3];
        let rn_h = ys[4] - ys[3];
        assert!(
            (rn_h - 55.0).abs() <= 1.0,
            "Reduce noise section must match CapCut 55px divider-to-divider height, got {rn_h}"
        );

        // Click checkbox at exact `row_cy = rn_top + 27.5` -> toggles clip's `reduce_noise` ON.
        let left_x = (panel_rect.min.x + 12.0).round();
        let chk_pt = Pos2::new(left_x + 6.0, (rn_top + 27.5).round());
        let _ = run_frame(&ctx, &mut st, &mut scroll_y, &mut ct, 0.05, vec![egui::Event::PointerMoved(chk_pt)]);
        let _ = run_frame(
            &ctx,
            &mut st,
            &mut scroll_y,
            &mut ct,
            0.10,
            vec![
                egui::Event::PointerMoved(chk_pt),
                egui::Event::PointerButton {
                    pos: chk_pt,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let _ = run_frame(
            &ctx,
            &mut st,
            &mut scroll_y,
            &mut ct,
            0.15,
            vec![
                egui::Event::PointerMoved(chk_pt),
                egui::Event::PointerButton {
                    pos: chk_pt,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        assert!(
            st.selected_clip_audio_basic_snapshot().reduce_noise,
            "clicking Reduce noise checkbox must enable reduce_noise on selected clip"
        );
    }

    #[test]
    fn capcut_10_audio_translator_ui_apply_credits_modal_and_toast() {
        let ctx = egui::Context::default();
        let icons = EditorIconTextures::load(&ctx);
        let mut ct = ClearTypeTextCache::default();
        let mut st = EditorWorkspaceState::new_project("AudioTranslatorUi", "C:/Drafts");
        let mid = st.add_imported_media(
            "C:/tmp/saham.wav".to_owned(),
            "Extracted20261223-1".to_owned(),
            capcut_core::editor::MediaAssetKind::Audio,
            46.7,
            0,
            0,
            0.0,
            "06:40:00".to_owned(),
        );
        let _ = st.add_media_to_timeline_on_track(
            mid,
            0.0,
            1.0,
            timeline::track::audio_track_index(0),
            0.0,
            false,
            "06:40:01".to_owned(),
        );
        assert!(st.set_selected_clip_audio_translator_enabled(true));
        assert!(st.set_selected_clip_audio_translator_target(Some(0))); // Arabic

        let mut scroll_y = 200.0_f32;
        let panel_rect = Rect::from_min_size(Pos2::new(488.0, 44.0), Vec2::new(368.0, 620.0));
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 760.0));

        // 1. Render Audio translator expanded with Arabic target -> bright cyan Apply rect rendered.
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(screen);
        raw.time = Some(0.0);
        let mut fb_idle = AudioInspectorFeedback::default();
        let mut out = ctx.run_ui(raw, |ui| {
            fb_idle = show_audio_inspector_panel(
                ui,
                panel_rect,
                &mut st,
                &mut scroll_y,
                None,
                None,
                None,
                None,
                &icons,
                &mut ct,
            );
        });
        out.textures_delta.clear();
        assert!(!fb_idle.apply_audio_translator);
        let cyan = rgb(EditorPalette::BRAND_CYAN);
        let apply_rect = out
            .shapes
            .iter()
            .find_map(|cs| match &cs.shape {
                egui::Shape::Rect(rs)
                    if rs.fill == cyan && (rs.rect.width() - 72.0).abs() <= 1.0 && (rs.rect.height() - 24.0).abs() <= 1.0 =>
                {
                    Some(rs.rect)
                }
                _ => None,
            })
            .expect("enabled Apply button (72x24 cyan) must render when target language is selected");

        // 2. Click enabled Apply button -> emits `apply_audio_translator = true`.
        let click_pt = apply_rect.center();
        let mut raw_p = egui::RawInput::default();
        raw_p.screen_rect = Some(screen);
        raw_p.time = Some(0.05);
        raw_p.events = vec![
            egui::Event::PointerMoved(click_pt),
            egui::Event::PointerButton {
                pos: click_pt,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ];
        let mut out_p = ctx.run_ui(raw_p, |ui| {
            let _ = show_audio_inspector_panel(
                ui,
                panel_rect,
                &mut st,
                &mut scroll_y,
                None,
                None,
                None,
                None,
                &icons,
                &mut ct,
            );
        });
        out_p.textures_delta.clear();

        let mut raw_r = egui::RawInput::default();
        raw_r.screen_rect = Some(screen);
        raw_r.time = Some(0.10);
        raw_r.events = vec![
            egui::Event::PointerMoved(click_pt),
            egui::Event::PointerButton {
                pos: click_pt,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ];
        let mut fb_clicked = AudioInspectorFeedback::default();
        let mut out_r = ctx.run_ui(raw_r, |ui| {
            fb_clicked = show_audio_inspector_panel(
                ui,
                panel_rect,
                &mut st,
                &mut scroll_y,
                None,
                None,
                None,
                None,
                &icons,
                &mut ct,
            );
        });
        out_r.textures_delta.clear();
        assert!(
            fb_clicked.apply_audio_translator,
            "clicking Apply button must trigger apply_audio_translator feedback"
        );

        // 3. Credits confirmation modal accepts Enter -> `Some(true)`, and completed white toast renders cleanly.
        let mut dont_ask = false;
        let mut decision = None;
        let mut raw_m = egui::RawInput::default();
        raw_m.screen_rect = Some(screen);
        raw_m.time = Some(0.20);
        raw_m.events = vec![egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }];
        let mut out_m = ctx.run_ui(raw_m, |ui| {
            decision = show_audio_translator_credits_modal(ui, screen, 93, 500, &mut dont_ask, &mut ct);
            paint_audio_translator_completed_toast(
                ui,
                Rect::from_min_max(Pos2::new(0.0, 420.0), Pos2::new(900.0, 760.0)),
                &mut ct,
            );
        });
        out_m.textures_delta.clear();
        assert_eq!(decision, Some(true));
    }

    #[test]
    fn capcut_10_isolate_voice_ui_93px_geometry_checkbox_auto_expand_and_progress() {
        let ctx = egui::Context::default();
        let icons = EditorIconTextures::load(&ctx);
        let mut ct = ClearTypeTextCache::default();
        let mut st = EditorWorkspaceState::new_project("IsolateVoiceUi", "C:/Drafts");
        let mid = st.add_imported_media(
            "C:/tmp/iso_ui.wav".to_owned(),
            "Extracted20261223-1".to_owned(),
            capcut_core::editor::MediaAssetKind::Audio,
            39.87,
            0,
            0,
            0.0,
            "07:20:00".to_owned(),
        );
        let _ = st.add_media_to_timeline_on_track(
            mid,
            0.0,
            1.0,
            timeline::track::audio_track_index(0),
            0.0,
            false,
            "07:20:01".to_owned(),
        );
        let mut scroll_y = 0.0_f32;
        let panel_rect = Rect::from_min_size(Pos2::new(488.0, 44.0), Vec2::new(368.0, 720.0));
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 820.0));

        let run_frame = |ctx: &egui::Context,
                         st: &mut EditorWorkspaceState,
                         scroll_y: &mut f32,
                         iso_prog: Option<f32>,
                         ct: &mut ClearTypeTextCache,
                         t: f64,
                         events: Vec<egui::Event>| {
            let mut raw = egui::RawInput::default();
            raw.screen_rect = Some(screen);
            raw.time = Some(t);
            raw.events = events;
            let mut out = ctx.run_ui(raw, |ui| {
                let _ = show_audio_inspector_panel(
                    ui,
                    panel_rect,
                    st,
                    scroll_y,
                    None,
                    None,
                    iso_prog,
                    None,
                    &icons,
                    ct,
                );
            });
            out.textures_delta.clear();
            out.shapes
        };

        let div_col = Color32::from_rgb(0x37, 0x37, 0x37);
        let div_ys = |shapes: &[egui::epaint::ClippedShape]| -> Vec<f32> {
            shapes
                .iter()
                .filter_map(|cs| match &cs.shape {
                    egui::Shape::Rect(rs)
                        if rs.fill == div_col
                            && (rs.rect.height() - 1.0).abs() <= 0.1
                            && rs.rect.width() > 200.0 =>
                    {
                        Some(rs.rect.min.y)
                    }
                    _ => None,
                })
                .collect()
        };

        // Dividers: [0]=Normalize, [1]=Enhance voice, [2]=Audio translator, [3]=Reduce noise,
        // [4]=Isolate voice, [5]=Fill channel.
        let s0 = run_frame(&ctx, &mut st, &mut scroll_y, None, &mut ct, 0.0, vec![]);
        let ys0 = div_ys(&s0);
        assert!(ys0.len() >= 6, "expected >= 6 section dividers, got {}", ys0.len());
        let iso_top = ys0[4];
        let collapsed_h = ys0[5] - ys0[4];
        assert!(
            (collapsed_h - 55.0).abs() <= 1.0,
            "Collapsed Isolate voice height must be 55px, got {collapsed_h}"
        );

        // Click checkbox at exact `row_cy = iso_top + 27.5` -> enables `vocal_isolation` & auto-expands to `93px`.
        let left_x = (panel_rect.min.x + 12.0).round();
        let chk_pt = Pos2::new(left_x + 6.0, (iso_top + 27.5).round());
        let _ = run_frame(&ctx, &mut st, &mut scroll_y, None, &mut ct, 0.05, vec![egui::Event::PointerMoved(chk_pt)]);
        let _ = run_frame(
            &ctx,
            &mut st,
            &mut scroll_y,
            None,
            &mut ct,
            0.10,
            vec![
                egui::Event::PointerMoved(chk_pt),
                egui::Event::PointerButton {
                    pos: chk_pt,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let _ = run_frame(
            &ctx,
            &mut st,
            &mut scroll_y,
            None,
            &mut ct,
            0.15,
            vec![
                egui::Event::PointerMoved(chk_pt),
                egui::Event::PointerButton {
                    pos: chk_pt,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let snap_on = st.selected_clip_audio_basic_snapshot();
        assert!(snap_on.isolate_voice, "clicking Isolate voice checkbox must enable it");
        assert!(snap_on.isolate_voice_keep, "default Isolate voice mode must be Keep vocal");

        // Next frame with live progress `11.7%`: expanded height must match CapCut 10.0 `93px`!
        let s1 = run_frame(&ctx, &mut st, &mut scroll_y, Some(11.7), &mut ct, 0.20, vec![]);
        let ys1 = div_ys(&s1);
        assert!(ys1.len() >= 6);
        let expanded_h = ys1[5] - ys1[4];
        assert!(
            (expanded_h - 93.0).abs() <= 1.0,
            "Expanded Isolate voice height must match CapCut 93px (media_1797986140287_400c2ab7.png), got {expanded_h}"
        );
    }

    #[test]
    fn capcut_10_fill_channel_ui_93px_geometry_dropdown_reset_and_undo() {
        let ctx = egui::Context::default();
        let icons = EditorIconTextures::load(&ctx);
        let mut ct = ClearTypeTextCache::default();
        let mut st = EditorWorkspaceState::new_project("FillChannelUi", "C:/Drafts");
        let mid = st.add_imported_media(
            "C:/tmp/fill_ui.wav".to_owned(),
            "Extracted20261223-1".to_owned(),
            capcut_core::editor::MediaAssetKind::Audio,
            25.0,
            0,
            0,
            0.0,
            "07:55:00".to_owned(),
        );
        let _ = st.add_media_to_timeline_on_track(
            mid,
            0.0,
            1.0,
            timeline::track::audio_track_index(0),
            0.0,
            false,
            "07:55:01".to_owned(),
        );
        let mut scroll_y = 140.0_f32;
        let panel_rect = Rect::from_min_size(Pos2::new(488.0, 44.0), Vec2::new(368.0, 620.0));
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1268.0, 820.0));

        let run_frame = |ctx: &egui::Context,
                         st: &mut EditorWorkspaceState,
                         scroll_y: &mut f32,
                         ct: &mut ClearTypeTextCache,
                         t: f64,
                         events: Vec<egui::Event>| {
            let mut raw = egui::RawInput::default();
            raw.screen_rect = Some(screen);
            raw.time = Some(t);
            raw.events = events;
            let mut out = ctx.run_ui(raw, |ui| {
                let _ = show_audio_inspector_panel(
                    ui,
                    panel_rect,
                    st,
                    scroll_y,
                    None,
                    None,
                    None,
                    None,
                    &icons,
                    ct,
                );
            });
            out.textures_delta.clear();
            out.shapes
        };

        let click_at = |ctx: &egui::Context,
                        st: &mut EditorWorkspaceState,
                        scroll_y: &mut f32,
                        ct: &mut ClearTypeTextCache,
                        pt: Pos2,
                        t: f64| {
            let _ = run_frame(ctx, st, scroll_y, ct, t, vec![egui::Event::PointerMoved(pt)]);
            let _ = run_frame(
                ctx,
                st,
                scroll_y,
                ct,
                t + 0.02,
                vec![
                    egui::Event::PointerMoved(pt),
                    egui::Event::PointerButton {
                        pos: pt,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
            run_frame(
                ctx,
                st,
                scroll_y,
                ct,
                t + 0.04,
                vec![
                    egui::Event::PointerMoved(pt),
                    egui::Event::PointerButton {
                        pos: pt,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            )
        };

        let div_col = Color32::from_rgb(0x37, 0x37, 0x37);
        let div_ys = |shapes: &[egui::epaint::ClippedShape]| -> Vec<f32> {
            shapes
                .iter()
                .filter_map(|cs| match &cs.shape {
                    egui::Shape::Rect(rs)
                        if rs.fill == div_col
                            && (rs.rect.height() - 1.0).abs() <= 0.1
                            && rs.rect.width() > 200.0 =>
                    {
                        Some(rs.rect.min.y)
                    }
                    _ => None,
                })
                .collect()
        };

        // 1. Prime frame & locate Fill channel top divider (`ys[5]`).
        let s0 = run_frame(&ctx, &mut st, &mut scroll_y, &mut ct, 0.0, vec![]);
        let ys0 = div_ys(&s0);
        assert!(ys0.len() >= 6, "expected >= 6 dividers, got {}", ys0.len());
        let fc_top = ys0[5];

        // 2. Click checkbox at `row_cy = fc_top + 27.5` -> enables Fill channel & auto-expands 22px combo at `fc_top + 55.0`.
        let left_x = (panel_rect.min.x + 12.0).round();
        let right_x = (panel_rect.max.x - 12.0).round();
        let chk_pt = Pos2::new(left_x + 6.0, (fc_top + 27.5).round());
        let _ = click_at(&ctx, &mut st, &mut scroll_y, &mut ct, chk_pt, 0.10);
        assert!(st.selected_clip_audio_basic_snapshot().fill_channel_enabled);

        // Render frame so expanded combo button registers, verify exact `22px` height at `fc_top + 55`.
        let _ = run_frame(&ctx, &mut st, &mut scroll_y, &mut ct, 0.20, vec![]);
        let combo_rect = ctx
            .read_response(egui::Id::NULL.with(("ed_audio_fill_cb", "btn")))
            .expect("Fill channel combo button must register after auto-expand")
            .rect;
        assert!((combo_rect.height() - 22.0).abs() <= 1.0, "combo height must be 22px, got {}", combo_rect.height());
        assert!((combo_rect.min.y - (fc_top + 55.0).round()).abs() <= 1.0);

        // 3. Open combo popup and pick item 1 (`Fill right with left`).
        let _ = click_at(&ctx, &mut st, &mut scroll_y, &mut ct, combo_rect.center(), 0.30);
        let _ = run_frame(&ctx, &mut st, &mut scroll_y, &mut ct, 0.38, vec![]);
        let item1_rect = ctx
            .read_response(egui::Id::NULL.with(("ed_audio_fill_cb", "item", 1usize)))
            .expect("Fill right with left dropdown item must render in popup")
            .rect;
        assert!((item1_rect.height() - 32.0).abs() <= 1.0, "dropdown row height must match CapCut 32px");
        let _ = click_at(&ctx, &mut st, &mut scroll_y, &mut ct, item1_rect.center(), 0.45);
        assert_eq!(
            st.selected_clip_audio_basic_snapshot().fill_channel_mode,
            AudioFillChannelMode::FillRightWithLeft
        );

        // 4. Click Reset (`↺`, `8px` left of `32px` keyframe cluster) -> restores `None`, Undo restores `FillRightWithLeft`.
        let reset_pt = Pos2::new((right_x - 32.0 - 8.0 - 9.0).round(), (fc_top + 27.5).round());
        let _ = click_at(&ctx, &mut st, &mut scroll_y, &mut ct, reset_pt, 0.60);
        assert_eq!(
            st.selected_clip_audio_basic_snapshot().fill_channel_mode,
            AudioFillChannelMode::None
        );
        assert!(st.undo_timeline());
        assert_eq!(
            st.selected_clip_audio_basic_snapshot().fill_channel_mode,
            AudioFillChannelMode::FillRightWithLeft
        );
    }
}
