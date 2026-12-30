# audio

Status: active

## Tanggung Jawab
Engine audio bebas-UI untuk pencampuran (mixing) multi-track stereo, pemrosesan DSP lookahead peak limiting, VU metering `dBToRatio`, ekstraksi waveform 2100 Hz, dan pemutaran/scrub audio real-time.

## Modul Publik Saat Ini
- `dsp`: `AudioMasterLimiter` (limiter brickwall lookahead 5 ms stereo-linked + soft-knee ceiling), VU metering CapCut (`capcut_db_to_meter_ratio`, `capcut_meter_ratio_to_db`, `pcm16_stereo_levels`, `stereo_f32_peak_levels`), serta *scrub grain shaper* (`shape_audio_scrub_grain`).
- `mixer`: spesifikasi clip audio (`TimelineAudioClipSpec`), kalkulasi irisan sampel (`compute_chunk_overlap`), serta pencampuran stereo multi-track aditif dengan slew gain, fade-in, dan routing `Fill channel` (`mix_stereo_frames_into_bus`, `mix_stereo_frames_into_bus_with_fill`).
- `waveform`: akumulator puncak streaming 2100 Hz / 21 frame (`WaveformPeakFolder`, `WAVEFORM_FRAMES_PER_PEAK`, `MAX_WAVEFORM_PEAKS`) dan ekstraktor berbasis FFmpeg (`extract_audio_waveform_peaks`).
- `playback`: pembangun rantai filter `-af` (`build_clip_reader_audio_filter`), state VU bersama (`TimelineAudioShared`), loop playback & mixer multi-track (`run_audio_playback_loop`, `run_timeline_audio_mixer_loop`), serta worker hover-scrub (`AudioScrubWorker`; output `winmm` aktif di Windows, no-op aman di non-Windows).

## Trait Publik & Batas Dependensi
- **Bergantung pada**: `capcut-core`, `media` (tanpa dependensi UI maupun `timeline`).
- **Trait batas (`src/lib.rs`)**:
  - `AudioEffect` (`process_stereo_pcm16_in_place`) — diimplementasikan oleh `AudioMasterLimiter`.
  - `AudioSink` (`write_stereo_pcm16`) — kontrak keluaran perangkat audio OS.
  - `AudioEngine` (`set_clip_gain`, `peak_levels`) — kontrak kontrol gain & metering multi-track.
