//! Non-destructive multi-track timeline domain model, evaluator, and editing operations.

pub mod ai_avatar;
pub mod audio_basic_ops;
pub mod audio_library;
pub mod auto_adjust;
pub mod auto_removal;
pub mod clip;
pub mod clip_menu_ops;
pub mod color_match;
pub mod cover;
pub mod custom_removal;
pub mod edit_ops;
pub mod effects_library;
pub mod enhance_quality;
pub mod evaluator;
pub mod filters_library;
pub mod font_catalog_domain;
pub mod linkage;
pub mod markers;
pub mod multi_timeline;
pub mod project_store;
pub mod scene_detect;
pub mod screen_record;
pub mod stabilize;
pub mod sticker_library;
pub mod templates_library;
pub mod text_basic_ops;
pub mod text_font_size;
pub mod text_library;
pub mod track;
pub mod transcript_edit;
pub mod transform_ops;
pub mod transitions_library;
pub mod tts;
pub mod video_basic_ops;
pub mod workspace;
#[cfg(test)]
mod tests;

pub use ai_avatar::*;
pub use audio_basic_ops::*;
pub use audio_library::*;
pub use auto_adjust::*;
pub use auto_removal::*;
pub use clip::*;
pub use clip_menu_ops::*;
pub use color_match::*;
pub use cover::*;
pub use custom_removal::*;
pub use edit_ops::{
    EditCommand, FREEZE_DEFAULT_DURATION_SECS, FreezeClipOutcome, PHOTO_MAX_DURATION_SECS,
    TIMELINE_MIN_CLIP_DURATION_SECS, TOAST_CLIP_TOO_SHORT_TO_FREEZE,
};
pub use effects_library::*;
pub use enhance_quality::*;
pub use evaluator::TimelineEvaluator;
pub use filters_library::*;
pub use font_catalog_domain::*;
pub use linkage::*;
pub use markers::*;
pub use multi_timeline::*;
pub use project_store::*;
pub use scene_detect::*;
pub use screen_record::*;
pub use stabilize::*;
pub use sticker_library::*;
pub use templates_library::*;
pub use text_basic_ops::*;
pub use text_font_size::*;
pub use text_library::*;
pub use track::*;
pub use transcript_edit::*;
pub use transform_ops::*;
pub use transitions_library::*;
pub use tts::*;
pub use video_basic_ops::*;
pub use workspace::*;
