use crate::*;

#[test]
fn waveform_peak_folder_matches_capcut_2100hz_wavedatav2_and_handles_split_reads() {
    // 3 consecutive 21-frame blocks (63 frames = 252 bytes) with distinct L/R peaks:
    // block 0: R = -16384 (0.50), block 1: L = +8192 (0.25), block 2: R = +24576 (0.75).
    let mut pcm = Vec::with_capacity(63 * 4);
    for _ in 0..21 {
        pcm.extend_from_slice(&0_i16.to_le_bytes());
        pcm.extend_from_slice(&(-16_384_i16).to_le_bytes());
    }
    for _ in 0..21 {
        pcm.extend_from_slice(&8_192_i16.to_le_bytes());
        pcm.extend_from_slice(&0_i16.to_le_bytes());
    }
    for _ in 0..21 {
        pcm.extend_from_slice(&1_000_i16.to_le_bytes());
        pcm.extend_from_slice(&24_576_i16.to_le_bytes());
    }
    // Feed through arbitrary unaligned 7-byte read chunks to test streaming tail reassembly.
    let mut folder = WaveformPeakFolder::new();
    for chunk in pcm.chunks(7) {
        folder.push_bytes(chunk);
    }
    let peaks = folder.finish(MAX_WAVEFORM_PEAKS);
    assert_eq!(peaks.len(), 3);
    assert!((peaks[0] - 0.50).abs() < 1e-4);
    assert!((peaks[1] - 0.25).abs() < 1e-4);
    assert!((peaks[2] - 0.75).abs() < 1e-4);

    // Downsampling when exceeding cap preserves peak maxima across pairs.
    let mut capped = WaveformPeakFolder::new();
    capped.push_bytes(&pcm);
    let folded = capped.finish(2);
    assert_eq!(folded.len(), 2);
    assert!((folded[0] - 0.50).abs() < 1e-4);
    assert!((folded[1] - 0.75).abs() < 1e-4);
}


#[test]
fn stereo_pcm_levels_map_silence_and_full_scale_cleanly() {
    let silent = vec![0u8; 64];
    assert_eq!(pcm16_stereo_levels(&silent), [0.0, 0.0]);

    let mut loud = Vec::with_capacity(64);
    for _ in 0..16 {
        loud.extend_from_slice(&i16::MAX.to_le_bytes());
        loud.extend_from_slice(&0i16.to_le_bytes());
    }
    let [l, r] = pcm16_stereo_levels(&loud);
    // CapCut `VECreator.dll` `0x9449701` `dBToRatio(0.0 dBFS) == 0.85` (red overload starts at 0 dB).
    assert!((l - 0.85).abs() < 0.01, "expected ~0.85 at 0 dBFS, got {l}");
    assert_eq!(r, 0.0);

    // Verify CapCut `ClimiterV2`-style 5ms lookahead limiter:
    // 1. At `0.0 dB` (`gain = 1.0`) moderate audio passes transparently without clipping.
    // 2. At `+20.0 dB` (`gain = 10.0`) a 440 Hz sine wave stays clean & loud (`> 27_000`) with
    //    ZERO samples hitting hard digital `i16::MAX` / `i16::MIN` clipping (no "gember").
    // 3. Muting (`gain = 0.0`) ramps smoothly to exact silence.
    let sample_rate = 44_100_u32;
    let frames = 2_205_usize; // 50 ms
    let make_sine = |amp: f32| -> Vec<u8> {
        let mut buf = Vec::with_capacity(frames * 4);
        for i in 0..frames {
            let t = (i as f32) / (sample_rate as f32);
            let s = ((2.0 * std::f32::consts::PI * 440.0 * t).sin() * amp * 32767.0).round() as i16;
            buf.extend_from_slice(&s.to_le_bytes());
            buf.extend_from_slice(&s.to_le_bytes());
        }
        buf
    };

    let mut limiter = AudioMasterLimiter::new(sample_rate, 1.0);
    let mut unity = make_sine(0.5);
    limiter.process_stereo_pcm16(&mut unity, 1.0);
    let unity_peak = unity
        .chunks_exact(2)
        .skip(600)
        .map(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs())
        .max()
        .unwrap_or(0);
    assert!(unity_peak >= 16_000 && unity_peak <= 16_600);

    let mut boosted = make_sine(0.5);
    limiter.process_stereo_pcm16(&mut boosted, 10.0);
    // Process a second 50ms chunk at steady +20 dB so the 10ms gain slew has settled.
    let mut boosted2 = make_sine(0.5);
    limiter.process_stereo_pcm16(&mut boosted2, 10.0);
    let max_boosted = boosted2
        .chunks_exact(2)
        .map(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs())
        .max()
        .unwrap_or(0);
    let hard_clipped = boosted2
        .chunks_exact(2)
        .filter(|c| {
            let s = i16::from_le_bytes([c[0], c[1]]);
            s == i16::MAX || s == i16::MIN
        })
        .count();
    assert_eq!(hard_clipped, 0, "lookahead limiter must prevent hard digital clipping");
    assert!(
        max_boosted >= 27_000 && max_boosted <= 31_500,
        "unexpected limited peak: {max_boosted}"
    );

    // Smooth decay to silence when muted (`gain = 0.0`).
    let mut muted = make_sine(0.5);
    limiter.process_stereo_pcm16(&mut muted, 0.0);
    let mut muted2 = make_sine(0.5);
    limiter.process_stereo_pcm16(&mut muted2, 0.0);
    let tail_peak = muted2
        .chunks_exact(2)
        .skip((frames - 200) * 2)
        .map(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs())
        .max()
        .unwrap_or(u16::MAX);
    assert!(tail_peak <= 20, "muted tail should decay cleanly to silence, got {tail_peak}");
}


#[test]
fn capcut_db_to_ratio_and_multitrack_audio_mixing_match_rea() {
    // Exact piecewise checks against CapCut `AudioIndicatorIcon.qml` (`VECreator.dll` `0x9449701`):
    assert_eq!(capcut_db_to_meter_ratio(-90.0), 0.0);
    // Single clip typical peak (-5.6 dB -> ~0.66 = green only, below 0.70 orange threshold).
    let single_ratio = capcut_db_to_meter_ratio(-5.6);
    assert!(single_ratio > 0.63 && single_ratio < 0.68, "single={single_ratio}");
    // Overlapping dual-track peak (-3.5 dB -> ~0.73 = orange lit, below 0.85 red threshold).
    let dual_ratio = capcut_db_to_meter_ratio(-3.5);
    assert!(dual_ratio >= 0.70 && dual_ratio < 0.85, "dual={dual_ratio}");
    // Piecewise breakpoint at 0.0 dBFS == 0.85, +6.0 dBFS == 1.0.
    assert!((capcut_db_to_meter_ratio(0.0) - 0.85).abs() < 1e-4);
    assert!((capcut_db_to_meter_ratio(6.0) - 1.0).abs() < 1e-4);
    assert!((capcut_db_to_meter_ratio(12.0) - 1.0).abs() < 1e-4);
    // Exact inverse round-trip for `AudioIndicatorPanel.qml` scale ticks (`6, 0, -6, -12, -20, -30, -50, -∞`).
    assert!(capcut_meter_ratio_to_db(0.0) < -100.0);
    for db in [6.0_f64, 3.0, 0.0, -6.0, -12.0, -20.0, -30.0, -50.0] {
        let ratio = capcut_db_to_meter_ratio(db);
        let back = capcut_meter_ratio_to_db(ratio);
        assert!((back - db).abs() < 0.05, "roundtrip failed for {db} dB -> {ratio} -> {back}");
    }

    // Sample-exact overlap computation across a 1024-frame mixer chunk.
    assert_eq!(compute_chunk_overlap(0, 1024, 2000, 5000), None);
    assert_eq!(compute_chunk_overlap(1500, 1024, 2000, 5000), Some((500, 1024)));
    assert_eq!(compute_chunk_overlap(4800, 1024, 2000, 5000), Some((0, 200)));

    // Sum two simultaneous 440 Hz + 660 Hz tracks at amplitude 0.55 each:
    // Single track peaks at 0.55 (-5.2 dBFS -> green < 0.70);
    // Both tracks summed peak > 1.0 (+0.8 dBFS -> orange/red >= 0.85), while the lookahead
    // master limiter emits loud, clean PCM16 with ZERO hard `i16::MAX` / `i16::MIN` clipping.
    let sample_rate = 44_100_u32;
    let frames = 2_048_usize;
    let make_track = |freq: f32, amp: f32| -> Vec<(i16, i16)> {
        (0..frames)
            .map(|i| {
                let t = (i as f32) / (sample_rate as f32);
                let s = ((2.0 * std::f32::consts::PI * freq * t).sin() * amp * 32767.0).round() as i16;
                (s, s)
            })
            .collect()
    };
    let track_a = make_track(440.0, 0.50);
    let track_b = make_track(660.0, 0.50);

    let mut single_l = vec![0.0_f32; frames];
    let mut single_r = vec![0.0_f32; frames];
    let mut gain_a = 1.0_f32;
    let mut fade_a = 0_usize;
    mix_stereo_frames_into_bus(&track_a, 0, &mut single_l, &mut single_r, &mut gain_a, 1.0, 1.0, &mut fade_a, 64);
    let [s_l, _] = stereo_f32_peak_levels(&single_l, &single_r);
    assert!(s_l > 0.60 && s_l < 0.69, "single track should stay in green band, got {s_l}");

    let mut mix_l = single_l.clone();
    let mut mix_r = single_r.clone();
    let mut gain_b = 1.0_f32;
    let mut fade_b = 0_usize;
    mix_stereo_frames_into_bus(&track_b, 0, &mut mix_l, &mut mix_r, &mut gain_b, 1.0, 1.0, &mut fade_b, 64);
    let [m_l, _] = stereo_f32_peak_levels(&mix_l, &mix_r);
    assert!(m_l >= 0.78, "summed dual track should climb into orange/red band, got {m_l}");

    let mut limiter = AudioMasterLimiter::new(sample_rate, 1.0);
    let mut out_pcm = vec![0u8; frames * 4];
    limiter.process_stereo_f32_to_pcm16(&mix_l, &mix_r, &mut out_pcm);
    let hard_clipped = out_pcm
        .chunks_exact(2)
        .filter(|c| {
            let s = i16::from_le_bytes([c[0], c[1]]);
            s == i16::MAX || s == i16::MIN
        })
        .count();
    assert_eq!(hard_clipped, 0, "multi-track limiter must prevent hard digital clipping");
}

#[test]
fn capcut_10_fill_channel_stereo_bus_routing_and_vu_meter_parity() {
    use capcut_core::editor::AudioFillChannelMode;

    assert_eq!(AudioFillChannelMode::ALL.len(), 3);
    assert_eq!(AudioFillChannelMode::None.label(), "None");
    assert_eq!(AudioFillChannelMode::FillRightWithLeft.label(), "Fill right with left");
    assert_eq!(AudioFillChannelMode::FillLeftWithRight.label(), "Fill left with right");
    assert_eq!(AudioFillChannelMode::None.ffmpeg_pan_filter(), None);
    assert_eq!(
        AudioFillChannelMode::FillRightWithLeft.ffmpeg_pan_filter(),
        Some("pan=stereo|c0=c0|c1=c0")
    );
    assert_eq!(
        AudioFillChannelMode::FillLeftWithRight.ffmpeg_pan_filter(),
        Some("pan=stereo|c0=c1|c1=c1")
    );

    // 1. Left-only clip `[+16384, 0]` (`0.50` Left, silent Right).
    let left_only = vec![(16_384_i16, 0_i16); 128];
    let (mut l_none, mut r_none) = (vec![0.0_f32; 128], vec![0.0_f32; 128]);
    let (mut g, mut fade) = (1.0_f32, 0_usize);
    mix_stereo_frames_into_bus_with_fill(
        &left_only,
        0,
        &mut l_none,
        &mut r_none,
        &mut g,
        1.0,
        1.0,
        &mut fade,
        0,
        AudioFillChannelMode::None,
    );
    assert!((l_none[64] - 0.5).abs() < 1e-4);
    assert_eq!(r_none[64], 0.0);

    // 2. `Fill right with left` copies Left channel cleanly into Right -> identical stereo + VU bars!
    let (mut l_rwl, mut r_rwl) = (vec![0.0_f32; 128], vec![0.0_f32; 128]);
    mix_stereo_frames_into_bus_with_fill(
        &left_only,
        0,
        &mut l_rwl,
        &mut r_rwl,
        &mut g,
        1.0,
        1.0,
        &mut fade,
        0,
        AudioFillChannelMode::FillRightWithLeft,
    );
    assert!((l_rwl[64] - 0.5).abs() < 1e-4);
    assert!((r_rwl[64] - 0.5).abs() < 1e-4);
    let [vu_l, vu_r] = stereo_f32_peak_levels(&l_rwl, &r_rwl);
    assert!(vu_l > 0.5 && (vu_l - vu_r).abs() < 1e-5);

    // 3. `Fill left with right` on Right-only clip `[0, -16384]` fills Left cleanly with Right.
    let right_only = vec![(0_i16, -16_384_i16); 128];
    let (mut l_lwr, mut r_lwr) = (vec![0.0_f32; 128], vec![0.0_f32; 128]);
    mix_stereo_frames_into_bus_with_fill(
        &right_only,
        0,
        &mut l_lwr,
        &mut r_lwr,
        &mut g,
        1.0,
        1.0,
        &mut fade,
        0,
        AudioFillChannelMode::FillLeftWithRight,
    );
    assert!((l_lwr[64] - (-0.5)).abs() < 1e-4);
    assert!((r_lwr[64] - (-0.5)).abs() < 1e-4);
}

#[test]
fn capcut_10_voice_filter_clip_reader_af_chains_with_speed_and_passes_ffmpeg() {
    use capcut_core::editor::{voice_filter_by_title, voice_filter_ffmpeg_chain};

    assert_eq!(build_clip_reader_audio_filter(None, None, 1.0, false), None);

    for title in [
        "Full Voice",
        "Vocal Enhancement",
        "Echo",
        "Telephone",
        "Left Ear",
        "Cave",
        "8-bit",
        "3D Surround Sound",
        "Parking Lot",
    ] {
        let preset = voice_filter_by_title(title).expect("preset exists");
        let vf_af = voice_filter_ffmpeg_chain(
            preset.id,
            preset.default_param_pct(0).max(50.0),
            preset.default_param_pct(1),
            44_100,
        )
        .expect("non-original preset returns filter chain");
        let full_af = build_clip_reader_audio_filter(None, Some(&vf_af), 1.5, false)
            .expect("combined filter");
        assert!(full_af.starts_with("aresample=44100,aformat=channel_layouts=stereo,"));
        assert!(full_af.ends_with(",atempo=1.50000"));

        let status = media::hidden_ffmpeg()
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "sine=f=440:r=48000:d=0.12",
                "-ac",
                "2",
                "-af",
                &full_af,
                "-f",
                "null",
                "-",
            ])
            .status()
            .expect("ffmpeg voice filter probe");
        assert!(status.success(), "FFmpeg playback chain failed for {title}: {full_af}");
    }
}

#[test]
fn audio_master_limiter_handles_empty_short_negative_gain_mismatched_slices_and_audio_effect_trait() {
    // Low sample rate (`0`) and negative initial/target gain must clamp safely to silence.
    let mut lim_zero = AudioMasterLimiter::new(0, -2.0);
    let mut empty: [u8; 0] = [];
    lim_zero.process_stereo_pcm16(&mut empty, 1.0);

    let mut short = [0xAA_u8, 0xBB, 0xCC];
    lim_zero.process_stereo_pcm16(&mut short, 1.0);
    assert_eq!(short, [0xAA, 0xBB, 0xCC]);

    // Trailing unaligned bytes beyond whole 4-byte stereo frames stay untouched.
    let mut unaligned = [0x00, 0x40, 0x00, 0xC0, 0xDE, 0xAD, 0xBE];
    lim_zero.process_stereo_pcm16(&mut unaligned, -5.0);
    assert_eq!(&unaligned[0..4], &[0, 0, 0, 0]);
    assert_eq!(&unaligned[4..7], &[0xDE, 0xAD, 0xBE]);

    // `AudioEffect` trait dispatch must match `process_stereo_pcm16` byte-for-byte.
    let mut direct = AudioMasterLimiter::new(44_100, 1.0);
    let mut via_trait = AudioMasterLimiter::new(44_100, 1.0);
    let mut buf_a = Vec::with_capacity(400 * 4);
    for i in 0..400_usize {
        let s = (((i % 32) as i16) - 16) * 800;
        buf_a.extend_from_slice(&s.to_le_bytes());
        buf_a.extend_from_slice(&(-s).to_le_bytes());
    }
    let mut buf_b = buf_a.clone();
    direct.process_stereo_pcm16(&mut buf_a, 2.0);
    let effect: &mut dyn AudioEffect = &mut via_trait;
    effect.process_stereo_pcm16_in_place(&mut buf_b, 2.0);
    assert_eq!(buf_a, buf_b);

    // Mismatched f32 / output buffer sizes process only `min(l, r, out/4)` frames.
    let mut lim_slice = AudioMasterLimiter::new(44_100, 1.0);
    let mut out = [0xAB_u8; 40];
    lim_slice.process_stereo_f32_to_pcm16(&[0.5; 10], &[0.25; 4], &mut out);
    assert!(out[16..].iter().all(|&b| b == 0xAB));

    let mut small_out = [0xAB_u8; 10];
    lim_slice.process_stereo_f32_to_pcm16(&[0.5; 4], &[0.5; 4], &mut small_out);
    assert_eq!(&small_out[8..10], &[0xAB, 0xAB]);

    // Stereo-linked limiting: a hot Left channel (`4.0`) attenuates Right (`0.4`) proportionally.
    let mut stereo_lim = AudioMasterLimiter::new(44_100, 1.0);
    let frames = 400_usize;
    let mix_l = vec![4.0_f32; frames];
    let mix_r = vec![0.4_f32; frames];
    let mut out_stereo = vec![0_u8; frames * 4];
    stereo_lim.process_stereo_f32_to_pcm16(&mix_l, &mix_r, &mut out_stereo);
    let tail_off = 350 * 4;
    let out_l = i16::from_le_bytes([out_stereo[tail_off], out_stereo[tail_off + 1]]);
    let out_r = i16::from_le_bytes([out_stereo[tail_off + 2], out_stereo[tail_off + 3]]);
    assert!(out_l > 25_000 && out_l <= 31_300, "unexpected limited L={out_l}");
    assert!(out_r > 2_000 && out_r < 4_000, "expected stereo-linked attenuation on R, got {out_r}");
}

#[test]
fn shape_audio_scrub_grain_envelopes_edges_clamps_gain_and_handles_tiny_buffers() {
    // Empty and sub-frame buffers are safe no-ops.
    let mut empty: [u8; 0] = [];
    shape_audio_scrub_grain(&mut empty, 1.0, 44_100);
    let mut short = [1_u8, 2, 3];
    shape_audio_scrub_grain(&mut short, 1.0, 44_100);
    assert_eq!(short, [1, 2, 3]);

    // Single-frame buffer fades cleanly to silence without panic or division by zero.
    let mut single = Vec::with_capacity(4);
    single.extend_from_slice(&10_000_i16.to_le_bytes());
    single.extend_from_slice(&(-10_000_i16).to_le_bytes());
    shape_audio_scrub_grain(&mut single, 1.0, 44_100);
    assert_eq!(single, [0, 0, 0, 0]);

    // 60ms stereo grain at 44.1 kHz (`fade_frames = 264`): zeroed ends, linear ramps, untouched tail.
    let total_frames = 2_646_usize;
    let mut pcm = Vec::with_capacity(total_frames * 4 + 3);
    for _ in 0..total_frames {
        pcm.extend_from_slice(&10_000_i16.to_le_bytes());
        pcm.extend_from_slice(&(-10_000_i16).to_le_bytes());
    }
    pcm.extend_from_slice(&[0x11, 0x22, 0x33]);
    shape_audio_scrub_grain(&mut pcm, 1.0, 44_100);

    let read_lr = |buf: &[u8], frame: usize| -> (i16, i16) {
        let off = frame * 4;
        (
            i16::from_le_bytes([buf[off], buf[off + 1]]),
            i16::from_le_bytes([buf[off + 2], buf[off + 3]]),
        )
    };
    assert_eq!(read_lr(&pcm, 0), (0, 0));
    assert_eq!(read_lr(&pcm, 132), (5_000, -5_000));
    assert_eq!(read_lr(&pcm, total_frames / 2), (10_000, -10_000));
    assert_eq!(read_lr(&pcm, total_frames - 1 - 132), (5_000, -5_000));
    assert_eq!(read_lr(&pcm, total_frames - 1), (0, 0));
    assert_eq!(&pcm[total_frames * 4..], &[0x11, 0x22, 0x33]);

    // Negative gain produces exact silence; excessive gain clamps sample output at +-30_000.
    let mut neg = Vec::with_capacity(40 * 4);
    for _ in 0..40 {
        neg.extend_from_slice(&12_000_i16.to_le_bytes());
        neg.extend_from_slice(&(-12_000_i16).to_le_bytes());
    }
    shape_audio_scrub_grain(&mut neg, -2.0, 1_000);
    assert!(neg.iter().all(|&b| b == 0));

    let mut loud = Vec::with_capacity(100 * 4);
    for _ in 0..100 {
        loud.extend_from_slice(&25_000_i16.to_le_bytes());
        loud.extend_from_slice(&(-25_000_i16).to_le_bytes());
    }
    shape_audio_scrub_grain(&mut loud, 5.0, 1_000);
    assert_eq!(read_lr(&loud, 50), (30_000, -30_000));
}

#[test]
fn meter_helpers_handle_non_finite_empty_subframe_and_negative_full_scale_edges() {
    assert_eq!(capcut_db_to_meter_ratio(f64::NAN), 0.0);
    assert_eq!(capcut_db_to_meter_ratio(f64::INFINITY), 0.0);
    assert_eq!(capcut_db_to_meter_ratio(f64::NEG_INFINITY), 0.0);
    assert_eq!(capcut_db_to_meter_ratio(-80.0), 0.0);
    assert!(capcut_db_to_meter_ratio(-79.9) > 0.0);

    assert!(capcut_meter_ratio_to_db(f32::NAN) < -100.0);
    assert!(capcut_meter_ratio_to_db(f32::INFINITY) < -100.0);
    assert!(capcut_meter_ratio_to_db(f32::NEG_INFINITY) < -100.0);
    assert!(capcut_meter_ratio_to_db(-0.5) < -100.0);
    assert!(capcut_meter_ratio_to_db(1e-4) < -100.0);
    assert!((capcut_meter_ratio_to_db(1.5) - 6.0).abs() < 1e-4);

    assert_eq!(pcm16_stereo_levels(&[]), [0.0, 0.0]);
    assert_eq!(pcm16_stereo_levels(&[0xFF, 0x7F, 0xFF]), [0.0, 0.0]);
    let mut neg_full = Vec::with_capacity(4);
    neg_full.extend_from_slice(&i16::MIN.to_le_bytes());
    neg_full.extend_from_slice(&0_i16.to_le_bytes());
    let [neg_l, neg_r] = pcm16_stereo_levels(&neg_full);
    assert!((neg_l - 0.85).abs() < 1e-4, "expected 0.85 at i16::MIN full scale, got {neg_l}");
    assert_eq!(neg_r, 0.0);

    assert_eq!(stereo_f32_peak_levels(&[], &[]), [0.0, 0.0]);
    let [mm_l, mm_r] = stereo_f32_peak_levels(&[0.0, 1.0], &[0.5]);
    assert_eq!(mm_l, 0.0);
    assert!(mm_r > 0.60 && mm_r < 0.70, "expected -6 dBFS ratio on R, got {mm_r}");
}

#[test]
fn compute_chunk_overlap_handles_zero_inverted_boundary_contained_spanning_and_negative_ranges() {
    // Zero-length chunk or zero/inverted clip range never overlaps.
    assert_eq!(compute_chunk_overlap(1_000, 0, 500, 2_000), None);
    assert_eq!(compute_chunk_overlap(1_000, 1_024, 1_200, 1_200), None);
    assert_eq!(compute_chunk_overlap(1_000, 1_024, 1_500, 1_200), None);

    // Exact half-open boundary touches produce None; 1-sample overlaps produce exact indices.
    assert_eq!(compute_chunk_overlap(1_000, 1_024, 0, 1_000), None);
    assert_eq!(compute_chunk_overlap(1_000, 1_024, 2_024, 3_000), None);
    assert_eq!(compute_chunk_overlap(1_000, 1_024, 500, 1_001), Some((0, 1)));
    assert_eq!(compute_chunk_overlap(1_000, 1_024, 2_023, 3_000), Some((1_023, 1_024)));

    // Strictly contained, fully spanning, and negative sample offsets.
    assert_eq!(compute_chunk_overlap(1_000, 1_024, 1_200, 1_500), Some((200, 500)));
    assert_eq!(compute_chunk_overlap(1_000, 1_024, 0, 5_000), Some((0, 1_024)));
    assert_eq!(compute_chunk_overlap(-100, 200, -50, 50), Some((50, 150)));
}

#[test]
fn mix_stereo_frames_handles_offsets_bounds_additive_fade_in_and_gain_slew_edges() {
    use capcut_core::editor::AudioFillChannelMode;

    // 1. Out-of-bounds `from` and empty `frames` are safe no-ops without mutating state.
    let frames = vec![(16_384_i16, -16_384_i16); 6];
    let mut mix_l = vec![0.25_f32; 4];
    let mut mix_r = vec![-0.25_f32; 4];
    let mut gain = 1.0_f32;
    let mut fade = 4_usize;
    mix_stereo_frames_into_bus(&frames, 4, &mut mix_l, &mut mix_r, &mut gain, 0.5, 0.5, &mut fade, 4);
    mix_stereo_frames_into_bus(&[], 0, &mut mix_l, &mut mix_r, &mut gain, 0.5, 0.5, &mut fade, 4);
    assert_eq!(mix_l, vec![0.25; 4]);
    assert_eq!(mix_r, vec![-0.25; 4]);
    assert_eq!(gain, 1.0);
    assert_eq!(fade, 4);

    // 2. Non-zero `from` + mismatched bus lengths mix additively only into the valid range.
    let mut l_long = vec![0.1_f32; 6];
    let mut r_short = vec![0.2_f32; 4];
    let mut g = 1.0_f32;
    let mut f_zero = 0_usize;
    mix_stereo_frames_into_bus(&frames, 2, &mut l_long, &mut r_short, &mut g, 1.0, 1.0, &mut f_zero, 0);
    assert!((l_long[0] - 0.1).abs() < 1e-6 && (l_long[1] - 0.1).abs() < 1e-6);
    assert!((l_long[2] - 0.6).abs() < 1e-5 && (l_long[3] - 0.6).abs() < 1e-5);
    assert!((l_long[4] - 0.1).abs() < 1e-6 && (l_long[5] - 0.1).abs() < 1e-6);
    assert!((r_short[2] - (-0.3)).abs() < 1e-5 && (r_short[3] - (-0.3)).abs() < 1e-5);

    // 3. Exact 4-sample click-free linear fade-in ramp (`0.0, 0.25, 0.50, 0.75, 1.0`).
    let mut fl = vec![0.0_f32; 5];
    let mut fr = vec![0.0_f32; 5];
    let mut fg = 1.0_f32;
    let mut f_rem = 4_usize;
    mix_stereo_frames_into_bus(&frames[..5], 0, &mut fl, &mut fr, &mut fg, 1.0, 1.0, &mut f_rem, 4);
    assert_eq!(f_rem, 0);
    for (i, expected) in [0.0_f32, 0.125, 0.25, 0.375, 0.5].into_iter().enumerate() {
        assert!((fl[i] - expected).abs() < 1e-5, "frame {i} L mismatch: {}", fl[i]);
        assert!((fr[i] + expected).abs() < 1e-5, "frame {i} R mismatch: {}", fr[i]);
    }

    // 4. `fade_in_total == 0` bypasses fade safely even if `fade_in_rem > 0`.
    let mut no_fade_l = vec![0.0_f32; 2];
    let mut no_fade_r = vec![0.0_f32; 2];
    let mut nf_gain = 1.0_f32;
    let mut nf_rem = 8_usize;
    mix_stereo_frames_into_bus(&frames[..2], 0, &mut no_fade_l, &mut no_fade_r, &mut nf_gain, 1.0, 1.0, &mut nf_rem, 0);
    assert!((no_fade_l[0] - 0.5).abs() < 1e-5);
    assert_eq!(nf_rem, 8);

    // 5. Geometric per-sample gain slew (`alpha = 0.5`) and sub-1e-6 negative-target mute snap.
    let mut sl = vec![0.0_f32; 3];
    let mut sr = vec![0.0_f32; 3];
    let mut slew_g = 0.0_f32;
    let mut no_rem = 0_usize;
    mix_stereo_frames_into_bus_with_fill(
        &frames[..3],
        0,
        &mut sl,
        &mut sr,
        &mut slew_g,
        1.0,
        0.5,
        &mut no_rem,
        0,
        AudioFillChannelMode::FillRightWithLeft,
    );
    for (i, expected_g) in [0.5_f32, 0.75, 0.875].into_iter().enumerate() {
        let expected_v = 0.5 * expected_g;
        assert!((sl[i] - expected_v).abs() < 1e-5);
        assert!((sr[i] - expected_v).abs() < 1e-5);
    }

    let mut mute_l = vec![0.0_f32; 1];
    let mut mute_r = vec![0.0_f32; 1];
    let mut tiny_g = 5e-7_f32;
    mix_stereo_frames_into_bus(&frames[..1], 0, &mut mute_l, &mut mute_r, &mut tiny_g, -3.0, 0.1, &mut no_rem, 0);
    assert_eq!(tiny_g, 0.0);
    assert_eq!(mute_l[0], 0.0);
    assert_eq!(mute_r[0], 0.0);
}

#[test]
fn waveform_peak_folder_handles_empty_subframe_byte_streaming_partial_bucket_and_i16_min() {
    // Empty input returns empty regardless of `max_peaks` (including `0`).
    assert!(WaveformPeakFolder::new().finish(MAX_WAVEFORM_PEAKS).is_empty());
    assert!(WaveformPeakFolder::new().finish(0).is_empty());

    // Fewer than 4 total bytes across calls never emits a frame.
    let mut sub = WaveformPeakFolder::new();
    sub.push_bytes(&[]);
    sub.push_bytes(&[0xFF]);
    sub.push_bytes(&[0x7F, 0x00]);
    assert!(sub.finish(MAX_WAVEFORM_PEAKS).is_empty());

    // Partial silent bucket (3 frames < `WAVEFORM_FRAMES_PER_PEAK`) flushes to `[0.0]`.
    let mut silent_partial = WaveformPeakFolder::new();
    silent_partial.push_bytes(&[0_u8; 12]);
    assert_eq!(silent_partial.finish(MAX_WAVEFORM_PEAKS), vec![0.0]);

    // 21 frames (`0.25`) + 1 partial-bucket frame (`i16::MIN` -> exact `1.0`) + 2 dangling bytes,
    // streamed 1 byte at a time to exercise tail reassembly on every byte boundary.
    let mut raw = Vec::with_capacity((WAVEFORM_FRAMES_PER_PEAK + 1) * 4 + 2);
    for _ in 0..WAVEFORM_FRAMES_PER_PEAK {
        raw.extend_from_slice(&8_192_i16.to_le_bytes());
        raw.extend_from_slice(&0_i16.to_le_bytes());
    }
    raw.extend_from_slice(&i16::MIN.to_le_bytes());
    raw.extend_from_slice(&0_i16.to_le_bytes());
    raw.extend_from_slice(&[0xFF, 0x7F]); // incomplete trailing frame ignored

    let mut folder = WaveformPeakFolder::new();
    for b in &raw {
        folder.push_bytes(std::slice::from_ref(b));
    }
    let peaks = folder.finish(MAX_WAVEFORM_PEAKS);
    assert_eq!(peaks.len(), 2);
    assert!((peaks[0] - 0.25).abs() < 1e-6);
    assert!((peaks[1] - 1.0).abs() < 1e-6);
}

#[test]
fn waveform_peak_folder_downsampling_handles_zero_cap_odd_buckets_and_multi_pass_folding() {
    let make_buckets = |samples: &[i16]| -> Vec<u8> {
        let mut pcm = Vec::with_capacity(samples.len() * WAVEFORM_FRAMES_PER_PEAK * 4);
        for &s in samples {
            for _ in 0..WAVEFORM_FRAMES_PER_PEAK {
                pcm.extend_from_slice(&s.to_le_bytes());
                pcm.extend_from_slice(&0_i16.to_le_bytes());
            }
        }
        pcm
    };

    // Odd bucket count (5 -> 3) preserves the unpaired trailing bucket's peak cleanly.
    let odd_pcm = make_buckets(&[3_277, 13_107, 6_554, 9_830, 29_491]);
    let mut f_odd = WaveformPeakFolder::new();
    f_odd.push_bytes(&odd_pcm);
    let folded_3 = f_odd.finish(3);
    assert_eq!(folded_3.len(), 3);
    assert!((folded_3[0] - 13_107.0 / 32_768.0).abs() < 1e-5);
    assert!((folded_3[1] - 9_830.0 / 32_768.0).abs() < 1e-5);
    assert!((folded_3[2] - 29_491.0 / 32_768.0).abs() < 1e-5);

    // `max_peaks == 0` clamps to `1`, collapsing all buckets to the global maximum.
    let mut f_zero = WaveformPeakFolder::new();
    f_zero.push_bytes(&odd_pcm);
    let folded_1 = f_zero.finish(0);
    assert_eq!(folded_1.len(), 1);
    assert!((folded_1[0] - 29_491.0 / 32_768.0).abs() < 1e-5);

    // Multi-pass folding (7 -> 4 -> 2) preserves per-half maxima cleanly.
    let seven_pcm = make_buckets(&[4_096, 16_384, 4_096, 4_096, 4_096, 24_576, 4_096]);
    let mut f_multi = WaveformPeakFolder::new();
    f_multi.push_bytes(&seven_pcm);
    let folded_2 = f_multi.finish(2);
    assert_eq!(folded_2.len(), 2);
    assert!((folded_2[0] - 0.50).abs() < 1e-5);
    assert!((folded_2[1] - 0.75).abs() < 1e-5);
}

#[test]
fn extract_audio_waveform_peaks_uses_pure_rust_fast_path_for_pcm16_wav() {
    let dir = std::env::temp_dir().join("alurstudio_audio_wav_fast_peaks_test");
    let _ = std::fs::create_dir_all(&dir);
    let wav_path = dir.join("stereo_48k.wav");

    // 48 kHz stereo PCM16, 4800 frames (0.1 s): first half 0.25 amplitude, second half 0.75.
    let sr: u32 = 48_000;
    let channels: u16 = 2;
    let total_frames: usize = 4_800;
    let data_bytes: u32 = (total_frames * 4) as u32;
    let mut bytes = Vec::with_capacity(44 + data_bytes as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    bytes.extend_from_slice(b"WAVE");
    bytes.extend_from_slice(b"fmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes()); // PCM
    bytes.extend_from_slice(&channels.to_le_bytes());
    bytes.extend_from_slice(&sr.to_le_bytes());
    bytes.extend_from_slice(&(sr * 4).to_le_bytes());
    bytes.extend_from_slice(&4_u16.to_le_bytes());
    bytes.extend_from_slice(&16_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_bytes.to_le_bytes());
    for i in 0..total_frames {
        let s: i16 = if i < total_frames / 2 { 8_192 } else { -24_576 };
        bytes.extend_from_slice(&s.to_le_bytes());
        bytes.extend_from_slice(&0_i16.to_le_bytes());
    }
    std::fs::write(&wav_path, &bytes).expect("write test wav");

    let peaks = extract_audio_waveform_peaks(&wav_path);
    let _ = std::fs::remove_dir_all(&dir);

    assert!(peaks.len() >= 180 && peaks.len() <= 240, "expected ~210 peaks for 0.1s at 2100 Hz, got {}", peaks.len());
    assert!((peaks[0] - 0.25).abs() < 1e-4, "first-half peak should be 0.25, got {}", peaks[0]);
    assert!((peaks[peaks.len() - 1] - 0.75).abs() < 1e-4, "second-half peak should be 0.75, got {}", peaks[peaks.len() - 1]);
}

#[test]
fn extract_stereo_f32_waveform_peaks_matches_wav_fast_path_and_handles_edges() {
    assert!(extract_stereo_f32_waveform_peaks(&[], &[], 48_000).is_empty());
    assert!(extract_stereo_f32_waveform_peaks(&[0.5; 64], &[0.5; 64], 0).is_empty());

    // Build a 0.25 s 48 kHz stereo signal with asymmetric L/R envelopes and clipping edges.
    let sr: u32 = 48_000;
    let total_frames: usize = 12_000;
    let mut left = Vec::with_capacity(total_frames);
    let mut right = Vec::with_capacity(total_frames);
    for i in 0..total_frames {
        let t = (i as f32) / (sr as f32);
        let l = if i < total_frames / 3 {
            0.25 * (2.0 * std::f32::consts::PI * 320.0 * t).sin()
        } else if i < 2 * total_frames / 3 {
            0.0
        } else {
            1.4 // clamps cleanly to full-scale 1.0
        };
        let r = if i >= total_frames / 3 && i < 2 * total_frames / 3 {
            -0.75 * (2.0 * std::f32::consts::PI * 740.0 * t).cos()
        } else {
            0.0
        };
        left.push(l);
        right.push(r);
    }

    let dir = std::env::temp_dir().join(format!("alurstudio_f32_peaks_parity_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let wav_path = dir.join("parity_48k.wav");
    let data_bytes = (total_frames * 4) as u32;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes());
    wav.extend_from_slice(&2_u16.to_le_bytes());
    wav.extend_from_slice(&sr.to_le_bytes());
    wav.extend_from_slice(&(sr * 4).to_le_bytes());
    wav.extend_from_slice(&4_u16.to_le_bytes());
    wav.extend_from_slice(&16_u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for i in 0..total_frames {
        let sl = (left[i].clamp(-1.0, 1.0) * 32767.0).round() as i16;
        let sr_s = (right[i].clamp(-1.0, 1.0) * 32767.0).round() as i16;
        wav.extend_from_slice(&sl.to_le_bytes());
        wav.extend_from_slice(&sr_s.to_le_bytes());
    }
    std::fs::write(&wav_path, &wav).expect("write parity wav");

    let wav_peaks = extract_audio_waveform_peaks(&wav_path);
    let mem_peaks = extract_stereo_f32_waveform_peaks(&left, &right, sr);
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(wav_peaks.len(), mem_peaks.len());
    let max_diff = wav_peaks
        .iter()
        .zip(mem_peaks.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        max_diff < 1e-6,
        "in-memory f32 waveform peaks must match WAV fast path bit-for-bit, max_diff={max_diff}"
    );
}

#[cfg(target_os = "windows")]
#[test]
fn mf_audio_reader_decodes_wav_and_mp4_aac_in_process_with_accurate_seek() {
    use crate::mf_audio::MfAudioReader;

    assert!(MfAudioReader::open("C:/does/not/exist/missing.mp4", 0.0).is_none());

    let dir = std::env::temp_dir().join(format!(
        "alur_mf_audio_test_{}",
        std::process::id()
    ));
    let _ = std::fs::create_dir_all(&dir);
    let wav_path = dir.join("tone_1s.wav");

    let sr = 44_100_u32;
    let total_frames = sr as usize;
    let data_bytes = (total_frames * 4) as u32;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes());
    wav.extend_from_slice(&2_u16.to_le_bytes());
    wav.extend_from_slice(&sr.to_le_bytes());
    wav.extend_from_slice(&(sr * 4).to_le_bytes());
    wav.extend_from_slice(&4_u16.to_le_bytes());
    wav.extend_from_slice(&16_u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for i in 0..total_frames {
        let t = i as f32 / sr as f32;
        let sl = ((t * 440.0 * std::f32::consts::TAU).sin() * 16000.0) as i16;
        let sr_s = ((t * 880.0 * std::f32::consts::TAU).sin() * 12000.0) as i16;
        wav.extend_from_slice(&sl.to_le_bytes());
        wav.extend_from_slice(&sr_s.to_le_bytes());
    }
    std::fs::write(&wav_path, &wav).expect("write test wav");
    let wav_str = wav_path.to_string_lossy().into_owned();

    // 1. Full decode from t=0.0s
    let mut mf = MfAudioReader::open(&wav_str, 0.0).expect("MF should open 44.1kHz WAV");
    let mut buf = Vec::new();
    let mut total_decoded = 0_usize;
    let mut peak: i32 = 0;
    while mf.read_next_stereo_frames(&mut buf) {
        total_decoded += buf.len();
        for &(l, r) in &buf {
            peak = peak.max(i32::from(l).abs()).max(i32::from(r).abs());
        }
    }
    drop(mf);
    assert!(
        (total_decoded as isize - total_frames as isize).abs() <= 2048,
        "expected ~{total_frames} frames, got {total_decoded}"
    );
    assert!(peak > 10_000, "decoded PCM should preserve tone amplitude, peak={peak}");

    // 2. Mid-file seek to t=0.50s -> ~half frames remaining
    let mut mf_seek = MfAudioReader::open(&wav_str, 0.50).expect("MF should seek WAV to 0.5s");
    let mut seek_decoded = 0_usize;
    while mf_seek.read_next_stereo_frames(&mut buf) {
        seek_decoded += buf.len();
    }
    drop(mf_seek);
    assert!(
        (seek_decoded as isize - (total_frames / 2) as isize).abs() <= 4096,
        "seek to 0.5s expected ~22050 frames, got {seek_decoded}"
    );

    // 3. Rapid 10x open/read/drop stress test (verifies clean COM/MF refcounting)
    for _ in 0..10 {
        let mut r = MfAudioReader::open(&wav_str, 0.25).expect("stress open");
        assert!(r.read_next_stereo_frames(&mut buf) && !buf.is_empty());
    }

    // 4. Real MP4/AAC decode check when Project 0102 fixture is present on disk
    let mp4_path = "C:/Users/agung/Pictures/SahamSummary_video_no_watermark.mp4";
    if std::path::Path::new(mp4_path).is_file() {
        let mut mp4_mf = MfAudioReader::open(mp4_path, 25.0).expect("MF should decode MP4/AAC");
        let mut mp4_frames = 0_usize;
        let mut mp4_peak: i32 = 0;
        while mp4_frames < 44_100 && mp4_mf.read_next_stereo_frames(&mut buf) {
            mp4_frames += buf.len();
            for &(l, r) in &buf {
                mp4_peak = mp4_peak.max(i32::from(l).abs()).max(i32::from(r).abs());
            }
        }
        assert!(mp4_frames >= 44_100, "expected >= 1s AAC audio, got {mp4_frames}");
        assert!(mp4_peak > 200, "expected non-silent MP4/AAC audio, peak={mp4_peak}");
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn waveform_peak_folder_push_stereo_frames_matches_push_bytes_bit_for_bit() {
    let mut frames = Vec::with_capacity(500);
    let mut bytes = Vec::with_capacity(2000);
    for i in 0..500_usize {
        let l = ((i as i32 * 97 - 20_000) % 30_000) as i16;
        let r = ((-((i as i32) * 131) + 15_000) % 30_000) as i16;
        frames.push((l, r));
        bytes.extend_from_slice(&l.to_le_bytes());
        bytes.extend_from_slice(&r.to_le_bytes());
    }
    let mut via_bytes = WaveformPeakFolder::new();
    via_bytes.push_bytes(&bytes[..37]);
    via_bytes.push_bytes(&bytes[37..]);
    let mut via_frames = WaveformPeakFolder::new();
    via_frames.push_stereo_frames(&frames[..13]);
    via_frames.push_stereo_frames(&frames[13..]);
    assert_eq!(
        via_bytes.finish(MAX_WAVEFORM_PEAKS),
        via_frames.finish(MAX_WAVEFORM_PEAKS)
    );

    #[cfg(target_os = "windows")]
    {
        let mp4 = std::path::Path::new("C:/Users/agung/Pictures/SahamSummary_video_no_watermark.mp4");
        if mp4.is_file() {
            let peaks = extract_audio_waveform_peaks(mp4);
            assert!(
                peaks.len() > 20_000,
                "expected >20k 2100Hz waveform peaks for 46s MP4, got {}",
                peaks.len()
            );
            assert!(
                peaks.iter().any(|&p| p > 0.25),
                "expected audible peak energy > 0.25"
            );
        }
    }
}


