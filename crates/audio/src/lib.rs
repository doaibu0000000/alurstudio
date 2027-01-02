//! Multi-track audio mixing, DSP lookahead peak limiting, CapCut 2100 Hz waveform peak folding,
//! and real-time stereo playback/scrub audio output (`crates/audio/README.md`).

pub mod dsp;
#[cfg(target_os = "windows")]
pub mod mf_audio;
pub mod mixer;
pub mod playback;
pub mod waveform;
#[cfg(test)]
mod tests;

pub use dsp::{
    AudioMasterLimiter, capcut_db_to_meter_ratio, capcut_meter_ratio_to_db, pcm16_stereo_levels,
    shape_audio_scrub_grain, stereo_f32_peak_levels,
};
pub use mixer::{
    TimelineAudioClipSpec, compute_chunk_overlap, mix_stereo_frames_into_bus,
    mix_stereo_frames_into_bus_with_fill,
};
pub use playback::{
    AudioScrubWorker, TimelineAudioShared, build_clip_reader_audio_filter, run_audio_playback_loop,
    run_timeline_audio_mixer_loop,
};
pub use waveform::{
    MAX_WAVEFORM_PEAKS, WAVEFORM_FRAMES_PER_PEAK, WaveformPeakFolder, extract_audio_waveform_peaks,
    extract_stereo_f32_waveform_peaks,
};

/// Trait boundary (`crates/audio/README.md`) for real-time audio effects / master limiters.
pub trait AudioEffect {
    fn process_stereo_pcm16_in_place(&mut self, bytes: &mut [u8], target_gain: f32);
}

/// Trait boundary (`crates/audio/README.md`) for platform audio output sinks.
pub trait AudioSink {
    fn write_stereo_pcm16(&mut self, pcm: &[u8]) -> bool;
}

/// Trait boundary (`crates/audio/README.md`) for live multi-track gain & meter queries.
pub trait AudioEngine {
    fn set_clip_gain(&self, clip_id: u64, gain: f32);
    fn peak_levels(&self) -> [f32; 2];
}
