use std::collections::VecDeque;

use crate::AudioEffect;

/// CapCut 9.9 master output peak limiter matched to `audioeffect.dll` (`ae_climiter.cpp` / `ClimiterV2`:
/// `lookahead_time_ms` + `setHardlimit`): stereo-linked `5.0 ms` lookahead brickwall peak limiter
/// with `10 ms` per-sample gain smoothing, `0.9 ms` lookahead attack, `85 ms` distortion-free release,
/// and `-1.0 dBFS` ceiling + smooth `tanh` soft-knee safety ceiling so boosting clips to `+20.0 dB`
/// (`10.0×` gain) stays loud and clean with zero harsh square-wave clipping ("gember") or zipper clicks.
pub struct AudioMasterLimiter {
    delay_line: Vec<(f32, f32)>,
    delay_pos: usize,
    peak_window: VecDeque<(u64, f32)>,
    sample_index: u64,
    smoothed_gain: f32,
    limiter_gain: f32,
    gain_slew_alpha: f32,
    attack_alpha: f32,
    release_alpha: f32,
}

impl AudioMasterLimiter {
    /// Target peak ceiling (`-1.0 dBFS` ≈ `0.8913`) preserving `1.0 dBTP` headroom for Windows
    /// audio mixing and laptop speaker amplifiers.
    pub const CEILING: f32 = 0.891_25;
    /// Absolute soft-knee safety ceiling (`-0.4 dBFS` ≈ `0.955`) preventing digital `i16::MAX` clipping.
    pub const HARD_MAX: f32 = 0.955;

    pub fn new(sample_rate: u32, initial_gain: f32) -> Self {
        let sr = sample_rate.max(8_000) as f32;
        // 5.0 ms lookahead (`220` stereo frames @ 44.1 kHz).
        let lookahead_frames = ((sr * 0.005).round() as usize).max(16);
        let alpha_from_ms = |ms: f32| -> f32 {
            1.0 - (-1.0_f32 / ((ms * 0.001) * sr).max(1.0)).exp()
        };
        Self {
            delay_line: vec![(0.0, 0.0); lookahead_frames],
            delay_pos: 0,
            peak_window: VecDeque::with_capacity(lookahead_frames + 2),
            sample_index: 0,
            smoothed_gain: initial_gain.max(0.0),
            limiter_gain: 1.0,
            gain_slew_alpha: alpha_from_ms(10.0),
            // Matched to CapCut 10.1 `audioeffect.dll` `CLimiter::Process` (`0x1801AE670`:
            // `0.8999/0.0999` fast attack + `0.9999/0.0001` ~220 ms smooth non-pumping release).
            attack_alpha: alpha_from_ms(0.5),
            release_alpha: alpha_from_ms(220.0),
        }
    }

    #[inline]
    fn soft_clip_ceiling(x: f32) -> f32 {
        let ax = x.abs();
        if ax <= Self::CEILING {
            x
        } else {
            let knee = Self::HARD_MAX - Self::CEILING;
            let excess = (ax - Self::CEILING) / knee;
            x.signum() * (Self::CEILING + knee * excess.tanh())
        }
    }

    /// Processes an interleaved little-endian 16-bit stereo PCM buffer in-place with smooth gain
    /// ramping toward `target_gain` (`0.0` = mute, `1.0` = `0.0 dB`, `10.0` = `+20.0 dB`) followed
    /// by stereo-linked lookahead brickwall peak limiting.
    pub fn process_stereo_pcm16(&mut self, bytes: &mut [u8], target_gain: f32) {
        let target_gain = target_gain.max(0.0);
        for frame in bytes.chunks_exact_mut(4) {
            let in_l = i16::from_le_bytes([frame[0], frame[1]]) as f32 / 32768.0;
            let in_r = i16::from_le_bytes([frame[2], frame[3]]) as f32 / 32768.0;

            // Smooth per-sample volume ramp (`10 ms`) eliminates clicks/zipper noise while dragging.
            self.smoothed_gain += (target_gain - self.smoothed_gain) * self.gain_slew_alpha;
            if self.smoothed_gain < 1e-6 && target_gain <= 1e-6 {
                self.smoothed_gain = 0.0;
            }
            let (s_l, s_r) = self.process_sample_pair(
                in_l * self.smoothed_gain,
                in_r * self.smoothed_gain,
            );
            frame[0..2].copy_from_slice(&s_l.to_le_bytes());
            frame[2..4].copy_from_slice(&s_r.to_le_bytes());
        }
    }

    /// Runs a pre-mixed floating-point stereo bus `(mix_l, mix_r)` through the stereo-linked
    /// `5.0 ms` lookahead brickwall peak limiter and encodes into interleaved little-endian
    /// 16-bit stereo PCM (`out_pcm16.len() >= mix_l.len() * 4`).
    pub fn process_stereo_f32_to_pcm16(
        &mut self,
        mix_l: &[f32],
        mix_r: &[f32],
        out_pcm16: &mut [u8],
    ) {
        let frames = mix_l.len().min(mix_r.len()).min(out_pcm16.len() / 4);
        for i in 0..frames {
            let (s_l, s_r) = self.process_sample_pair(mix_l[i], mix_r[i]);
            let off = i * 4;
            out_pcm16[off..off + 2].copy_from_slice(&s_l.to_le_bytes());
            out_pcm16[off + 2..off + 4].copy_from_slice(&s_r.to_le_bytes());
        }
    }

    #[inline]
    fn process_sample_pair(&mut self, scaled_l: f32, scaled_r: f32) -> (i16, i16) {
        let lookahead = self.delay_line.len();
        let lookahead_u64 = lookahead as u64;

        // Push incoming stereo peak into O(1) monotonic sliding-window max covering `[idx - L ..= idx]`.
        let peak = scaled_l.abs().max(scaled_r.abs());
        let idx = self.sample_index;
        self.sample_index = self.sample_index.wrapping_add(1);
        while let Some(&(_, back_peak)) = self.peak_window.back() {
            if back_peak <= peak {
                self.peak_window.pop_back();
            } else {
                break;
            }
        }
        self.peak_window.push_back((idx, peak));
        while let Some(&(front_idx, _)) = self.peak_window.front() {
            if idx.wrapping_sub(front_idx) > lookahead_u64 {
                self.peak_window.pop_front();
            } else {
                break;
            }
        }
        let window_peak = self.peak_window.front().map_or(0.0, |&(_, p)| p);
        let desired_lim = if window_peak > Self::CEILING {
            Self::CEILING / window_peak
        } else {
            1.0
        };

        // Fast lookahead attack (`0.9 ms`) attenuates before the transient exits the `5.0 ms`
        // delay line; smooth `85 ms` release avoids low-frequency bass/vocal ripple ("gember").
        let coeff = if desired_lim < self.limiter_gain {
            self.attack_alpha
        } else {
            self.release_alpha
        };
        self.limiter_gain += (desired_lim - self.limiter_gain) * coeff;

        // Emit the `5.0 ms`-delayed stereo sample through the limiter gain + safety soft-knee.
        let (delayed_l, delayed_r) = self.delay_line[self.delay_pos];
        self.delay_line[self.delay_pos] = (scaled_l, scaled_r);
        self.delay_pos += 1;
        if self.delay_pos >= lookahead {
            self.delay_pos = 0;
        }

        let out_l = Self::soft_clip_ceiling(delayed_l * self.limiter_gain);
        let out_r = Self::soft_clip_ceiling(delayed_r * self.limiter_gain);
        let s_l = (out_l * 32767.0)
            .round()
            .clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16;
        let s_r = (out_r * 32767.0)
            .round()
            .clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16;
        (s_l, s_r)
    }
}

/// CapCut 10.0 `AudioIndicatorIcon.qml` (`VECreator.dll` `0x9449701`) exact `dBToRatio(db)`:
/// - `db > 6.0`  => `1.0`
/// - `db >= 0.0` => `0.15 * db / 6.0 + 0.85` (linear overload range `+0..+6 dB`)
/// - `db < 0.0`  => `10.0^(db / 51.5) * 0.85` (logarithmic range `< 0 dB`)
pub fn capcut_db_to_meter_ratio(db: f64) -> f32 {
    if !db.is_finite() || db <= -80.0 {
        return 0.0;
    }
    let ratio = if db > 6.0 {
        1.0
    } else if db >= 0.0 {
        0.15 * db / 6.0 + 0.85
    } else {
        10.0_f64.powf(db / 51.5) * 0.85
    };
    ratio.clamp(0.0, 1.0) as f32
}

/// Exact inverse of `capcut_db_to_meter_ratio` (`AudioIndicatorFunc.js` `VECreator.dll` `0x9449701`),
/// used by CapCut's `AudioIndicatorPanel.qml` top peak dB readout (`-∞` when `< -100`).
pub fn capcut_meter_ratio_to_db(ratio: f32) -> f64 {
    if !ratio.is_finite() || ratio <= 1e-4 {
        return -99_999.0;
    }
    let r = f64::from(ratio.clamp(0.0, 1.0));
    if r >= 0.85 {
        ((r - 0.85) / 0.15) * 6.0
    } else {
        (51.5 * (r / 0.85).log10()).max(-99_999.0)
    }
}

/// Maps a pre-limiter floating-point stereo mix buffer `(mix_l, mix_r)` to `[left, right]` meter
/// ratios in `0.0..=1.0` using CapCut's exact peak-dBFS `dBToRatio` (`VECreator.dll` `0x9449701`).
/// Summing multiple tracks cleanly drives peaks into `0.70+` (orange) and `0.85+` (red).
pub fn stereo_f32_peak_levels(mix_l: &[f32], mix_r: &[f32]) -> [f32; 2] {
    let frames = mix_l.len().min(mix_r.len());
    if frames == 0 {
        return [0.0, 0.0];
    }
    let mut peak_l = 0.0_f32;
    let mut peak_r = 0.0_f32;
    for i in 0..frames {
        peak_l = peak_l.max(mix_l[i].abs());
        peak_r = peak_r.max(mix_r[i].abs());
    }
    let to_ratio = |peak: f32| -> f32 {
        if peak <= 1e-5 {
            return 0.0;
        }
        capcut_db_to_meter_ratio(20.0 * f64::from(peak).log10())
    };
    [to_ratio(peak_l), to_ratio(peak_r)]
}

/// Maps a 16-bit PCM stereo chunk to `[left, right]` meter ratios in `0.0..=1.0` using CapCut's
/// exact `dBToRatio(db)` (`AudioIndicatorIcon.qml` / `VECreator.dll` `0x9449701`).
pub fn pcm16_stereo_levels(bytes: &[u8]) -> [f32; 2] {
    if bytes.len() < 4 {
        return [0.0, 0.0];
    }
    let mut peak_l = 0.0_f64;
    let mut peak_r = 0.0_f64;
    for chunk in bytes.chunks_exact(4) {
        let l = (i16::from_le_bytes([chunk[0], chunk[1]]) as f64 / 32768.0).abs();
        let r = (i16::from_le_bytes([chunk[2], chunk[3]]) as f64 / 32768.0).abs();
        if l > peak_l {
            peak_l = l;
        }
        if r > peak_r {
            peak_r = r;
        }
    }
    let to_ratio = |peak: f64| -> f32 {
        if peak <= 1e-5 {
            return 0.0;
        }
        capcut_db_to_meter_ratio(20.0 * peak.log10())
    };
    [to_ratio(peak_l), to_ratio(peak_r)]
}



impl AudioEffect for AudioMasterLimiter {
    fn process_stereo_pcm16_in_place(&mut self, bytes: &mut [u8], target_gain: f32) {
        self.process_stereo_pcm16(bytes, target_gain);
    }
}

/// Applies a smooth 6ms linear fade-in & fade-out envelope plus gain to stereo 16-bit PCM bytes
/// so short hover-scrub grains never produce speaker pops or clicks.
pub fn shape_audio_scrub_grain(pcm: &mut [u8], gain: f32, sample_rate: u32) {
    let total_frames = pcm.len() / 4;
    if total_frames == 0 {
        return;
    }
    let fade_frames = ((sample_rate as usize) * 6 / 1000).min(total_frames / 2).max(1);
    for frame in 0..total_frames {
        let env = if frame < fade_frames {
            (frame as f32) / (fade_frames as f32)
        } else if frame + fade_frames >= total_frames {
            ((total_frames - 1 - frame) as f32) / (fade_frames as f32)
        } else {
            1.0
        };
        let scale = (gain * env).clamp(0.0, 1.5);
        for ch in 0..2 {
            let off = frame * 4 + ch * 2;
            let s = i16::from_le_bytes([pcm[off], pcm[off + 1]]) as f32;
            let out = (s * scale).clamp(-30_000.0, 30_000.0).round() as i16;
            let b = out.to_le_bytes();
            pcm[off] = b[0];
            pcm[off + 1] = b[1];
        }
    }
}

