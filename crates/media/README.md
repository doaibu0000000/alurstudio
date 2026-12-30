# media

Status: active

## Tanggung Jawab
Engine media bebas-UI untuk probing metadata pure-Rust & `ffprobe`, decoding frame/filmstrip video, scrub frame cache in-memory 1:1, seek worker yang dapat dibatalkan, serta primitif pemutaran video multi-track.

## Modul & Primitif Publik Saat Ini
- **Root (`src/lib.rs`)**: `RgbaFrame`, `RepaintNotifier`, `noop_notifier`, `ChildHandle`, `hidden_command`, `hidden_ffmpeg`, `PLAYBACK_BRIDGE_MAX_SECS`, dan `TIMELINE_PREWARM_SECS`.
- `probe`: `DefaultMediaProbe`, parser header pure-Rust (`parse_mp4_header`, `mp4_has_audio_track`, `parse_wav_header`, `parse_image_dimensions` untuk PNG/JPEG/BMP/WebP), fallback `probe_with_ffprobe`, deduplikasi batch impor (`dedup_import_batch_paths`), kalkulasi dimensi genap/viewport (`fit_even_dimensions`, `compute_playback_dimensions`, `compute_viewport_playback_dimensions`), dan `local_time_hms`.
- `decode`: `FfmpegVideoDecoder`, decode frame & filmstrip/atlas timeline (`decode_video_frame_at`, `decode_video_frame_fast`, `decode_video_filmstrip`, `decode_video_timeline_atlas`, konstanta `VIDEO_FILMSTRIP_TILE_COUNT` / `VIDEO_TIMELINE_ATLAS_*`), serta ekstraksi thumbnail Shell OS (`extract_shell_thumbnail`).
- `cache`: cache frame scrub in-memory 1:1 adaptif (`ScrubCacheManager`, `ScrubCachePlan`, `compute_scrub_cache_plan`).
- `seek`: worker seek satu-proses *latest-wins* per slot yang dapat dibatalkan (`SeekFrameWorker`, `SeekMode`, `SeekResult`).
- `video_slot`: slot pemutaran video multi-track & jendela pemutaran mundur (`TimelineVideoSlot`, `TimelineVideoClipSpec`, `PlaybackShared`, `ReversePlaybackWindow`, `compute_reverse_playback_windows`, `run_video_decode_loop`).

## Trait Publik & Batas Dependensi
- **Bergantung pada**: `capcut-core` (tanpa dependensi UI maupun crate fitur lain).
- **Trait batas (`src/lib.rs`)**:
  - `MediaProbe` (`probe_metadata`) — diimplementasikan oleh `DefaultMediaProbe`.
  - `VideoDecoder` (`decode_frame`) — diimplementasikan oleh `FfmpegVideoDecoder`.
  - `FrameCache` (`lookup_nearest`) — diimplementasikan oleh `ScrubCacheManager`.
  - *(Batas terencana di Tingkat 5: `AudioDecoder`, `VideoEncoder`, `Muxer`.)*
