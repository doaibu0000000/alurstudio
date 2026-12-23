use capcut_core::editor::AudioFillChannelMode;

/// Audio stream specification for one audio-bearing Timeline clip (`Video` or `Audio`).
#[derive(Clone, Debug)]
pub struct TimelineAudioClipSpec {
    pub clip_id: u64,
    pub path: String,
    pub start_secs: f64,
    pub end_secs: f64,
    pub trim_in_secs: f64,
    pub trim_out_secs: f64,
    pub gain: f32,
    /// Optional real-time FFmpeg vocal isolation DSP (`None` = off, `Some(true)` = Keep vocal,
    /// `Some(false)` = Remove vocal).
    pub vocal_isolation: Option<bool>,
    /// Real-time stereo channel duplication (`Audio > Basic > Fill channel`).
    pub fill_channel: AudioFillChannelMode,
    /// Playback speed multiplier (`0.10..=100.00`, default `1.0`, `Audio > Speed`).
    pub speed_rate: f32,
    /// When `true`, shifts audio pitch proportionally with `speed_rate` (`Change audio pitch`).
    pub change_audio_pitch: bool,
    /// Optional real-time CapCut 10.0 `Audio > Voice changer > Voice filters` linear FFmpeg `-af`
    /// chain (`None` for `Original` dry bypass).
    pub voice_filter_af: Option<String>,
}


/// Computes the sample-index slice `[from, to)` inside a `chunk_frames` audio buffer where a
/// Timeline clip `[clip_start_sample, clip_end_sample)` overlaps `[bus_sample_pos, bus_sample_pos + chunk_frames)`.
pub fn compute_chunk_overlap(
    bus_sample_pos: i64,
    chunk_frames: usize,
    clip_start_sample: i64,
    clip_end_sample: i64,
) -> Option<(usize, usize)> {
    let bus_end = bus_sample_pos + (chunk_frames as i64);
    if clip_end_sample <= bus_sample_pos || clip_start_sample >= bus_end {
        return None;
    }
    let from = (clip_start_sample - bus_sample_pos).max(0) as usize;
    let to = (clip_end_sample - bus_sample_pos).clamp(0, chunk_frames as i64) as usize;
    (to > from).then_some((from, to))
}

/// Mixes decoded stereo `i16` frames into floating-point master bus slices `(mix_l, mix_r)` starting
/// at `from`, applying smooth per-sample clip gain slew (`10 ms`) and a `64`-sample (`1.45 ms`)
/// click-free entry fade-in.
#[allow(clippy::too_many_arguments)]
pub fn mix_stereo_frames_into_bus(
    frames: &[(i16, i16)],
    from: usize,
    mix_l: &mut [f32],
    mix_r: &mut [f32],
    smoothed_gain: &mut f32,
    target_gain: f32,
    gain_slew_alpha: f32,
    fade_in_rem: &mut usize,
    fade_in_total: usize,
) {
    mix_stereo_frames_into_bus_with_fill(
        frames,
        from,
        mix_l,
        mix_r,
        smoothed_gain,
        target_gain,
        gain_slew_alpha,
        fade_in_rem,
        fade_in_total,
        AudioFillChannelMode::None,
    );
}

/// Mixes decoded stereo `i16` frames into `(mix_l, mix_r)` with zero-latency real-time
/// `AudioFillChannelMode` channel routing (`None`, `FillRightWithLeft`, `FillLeftWithRight`).
#[allow(clippy::too_many_arguments)]
pub fn mix_stereo_frames_into_bus_with_fill(
    frames: &[(i16, i16)],
    from: usize,
    mix_l: &mut [f32],
    mix_r: &mut [f32],
    smoothed_gain: &mut f32,
    target_gain: f32,
    gain_slew_alpha: f32,
    fade_in_rem: &mut usize,
    fade_in_total: usize,
    fill_channel: AudioFillChannelMode,
) {
    let target_gain = target_gain.max(0.0);
    let max_n = frames
        .len()
        .min(mix_l.len().saturating_sub(from))
        .min(mix_r.len().saturating_sub(from));
    for (offset, &(raw_l, raw_r)) in frames.iter().take(max_n).enumerate() {
        let (sl, sr) = fill_channel.apply_stereo_i16(raw_l, raw_r);
        *smoothed_gain += (target_gain - *smoothed_gain) * gain_slew_alpha;
        if *smoothed_gain < 1e-6 && target_gain <= 1e-6 {
            *smoothed_gain = 0.0;
        }
        let fade = if *fade_in_rem > 0 && fade_in_total > 0 {
            let done = fade_in_total.saturating_sub(*fade_in_rem);
            *fade_in_rem -= 1;
            (done as f32) / (fade_in_total as f32)
        } else {
            1.0
        };
        let g = *smoothed_gain * fade;
        let idx = from + offset;
        mix_l[idx] += (sl as f32 / 32768.0) * g;
        mix_r[idx] += (sr as f32 / 32768.0) * g;
    }
}


