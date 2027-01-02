use std::path::PathBuf;
use std::sync::atomic::Ordering;

use capcut_core::editor::{ImportedMediaAsset, MediaAssetKind, normalize_media_path_key};

use crate::cache::{
    MAX_SCRUB_CACHE_BYTES_PER_VIDEO, MAX_SCRUB_FRAMES_PER_VIDEO, MIN_SCRUB_FRAMES_PER_VIDEO,
};
use crate::*;

fn box_bytes(btype: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let size = (8 + payload.len()) as u32;
    let mut out = Vec::with_capacity(size as usize);
    out.extend_from_slice(&size.to_be_bytes());
    out.extend_from_slice(btype);
    out.extend_from_slice(payload);
    out
}

#[test]
fn pure_rust_mp4_header_parses_duration_dimensions_rotation_and_fps() {
    // Synthetic minimal MP4 with 14.0s duration, 1920x1080 rotated 90deg (-> 1080x1920 portrait), 30fps.
    let mut mvhd = vec![0u8; 24];
    mvhd[12..16].copy_from_slice(&1000_u32.to_be_bytes()); // timescale = 1000
    mvhd[16..20].copy_from_slice(&14_000_u32.to_be_bytes()); // duration = 14s

    let mut tkhd = vec![0u8; 84];
    // 90-degree rotation matrix: a=0, b=0x10000, c=-0x10000, d=0
    tkhd[44..48].copy_from_slice(&0x0001_0000_i32.to_be_bytes());
    tkhd[52..56].copy_from_slice(&(-0x0001_0000_i32).to_be_bytes());
    tkhd[76..80].copy_from_slice(&(1920_u32 << 16).to_be_bytes());
    tkhd[80..84].copy_from_slice(&(1080_u32 << 16).to_be_bytes());

    let mut hdlr = vec![0u8; 16];
    hdlr[8..12].copy_from_slice(b"vide");

    let mut mdhd = vec![0u8; 24];
    mdhd[12..16].copy_from_slice(&30_000_u32.to_be_bytes());
    mdhd[16..20].copy_from_slice(&420_000_u32.to_be_bytes()); // 14s

    let mut stts = vec![0u8; 16];
    stts[4..8].copy_from_slice(&1_u32.to_be_bytes()); // 1 entry
    stts[8..12].copy_from_slice(&420_u32.to_be_bytes()); // 420 frames
    stts[12..16].copy_from_slice(&1000_u32.to_be_bytes());

    let stbl = box_bytes(b"stbl", &box_bytes(b"stts", &stts));
    let minf = box_bytes(b"minf", &stbl);
    let mut mdia_p = Vec::new();
    mdia_p.extend_from_slice(&box_bytes(b"hdlr", &hdlr));
    mdia_p.extend_from_slice(&box_bytes(b"mdhd", &mdhd));
    mdia_p.extend_from_slice(&minf);
    let mdia = box_bytes(b"mdia", &mdia_p);

    let mut trak_p = Vec::new();
    trak_p.extend_from_slice(&box_bytes(b"tkhd", &tkhd));
    trak_p.extend_from_slice(&mdia);
    let trak = box_bytes(b"trak", &trak_p);

    let mut moov_p = Vec::new();
    moov_p.extend_from_slice(&box_bytes(b"mvhd", &mvhd));
    moov_p.extend_from_slice(&trak);

    let mut mp4 = Vec::new();
    mp4.extend_from_slice(&box_bytes(b"ftyp", b"isom\0\0\x02\0"));
    mp4.extend_from_slice(&box_bytes(b"mdat", &[0u8; 32]));
    mp4.extend_from_slice(&box_bytes(b"moov", &moov_p));

    let tmp = std::env::temp_dir().join("alurstudio_test_header.mp4");
    std::fs::write(&tmp, &mp4).expect("write temp mp4");
    let parsed = parse_mp4_header(&tmp).expect("parse synthetic mp4");
    let _ = std::fs::remove_file(&tmp);

    assert!((parsed.0 - 14.0).abs() < 1e-4);
    assert_eq!((parsed.1, parsed.2), (1080, 1920));
    assert!((parsed.3 - 30.0).abs() < 1e-2);
    assert_eq!(fit_even_dimensions(1080, 1920, 1080), Some((608, 1080)));
}

#[test]
fn pure_rust_wav_and_image_headers_parse_instantly_without_ffprobe() {
    // Synthetic 2.5s stereo 44.1kHz 16-bit WAV (byte_rate = 176400, data_size = 441000).
    let byte_rate = 44_100_u32 * 2 * 2;
    let data_size = byte_rate * 5 / 2;
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_size).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&2_u16.to_le_bytes()); // stereo
    wav.extend_from_slice(&44_100_u32.to_le_bytes());
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&4_u16.to_le_bytes()); // block align
    wav.extend_from_slice(&16_u16.to_le_bytes()); // bits per sample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_size.to_le_bytes());
    wav.resize(wav.len() + data_size as usize, 0);

    let wav_tmp = std::env::temp_dir().join("alurstudio_test_header.wav");
    std::fs::write(&wav_tmp, &wav).expect("write temp wav");
    let dur = parse_wav_header(&wav_tmp).expect("parse synthetic wav");
    let _ = std::fs::remove_file(&wav_tmp);
    assert!((dur - 2.5).abs() < 1e-4);

    // Minimal PNG header (1920x1080)
    let mut png = vec![0u8; 32];
    png[0..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");
    png[12..16].copy_from_slice(b"IHDR");
    png[16..20].copy_from_slice(&1920_u32.to_be_bytes());
    png[20..24].copy_from_slice(&1080_u32.to_be_bytes());
    let png_tmp = std::env::temp_dir().join("alurstudio_test_dim.png");
    std::fs::write(&png_tmp, &png).expect("write temp png");
    assert_eq!(parse_image_dimensions(&png_tmp), Some((1920, 1080)));
    let _ = std::fs::remove_file(&png_tmp);

    // Minimal JPEG with APP0 + SOF0 (1080x1920)
    let jpeg: Vec<u8> = vec![
        0xFF, 0xD8, // SOI
        0xFF, 0xE0, 0x00, 0x06, 0x4A, 0x46, 0x49, 0x46, // APP0
        0xFF, 0xC0, 0x00, 0x0B, 0x08, // SOF0, len=11, precision=8
        0x07, 0x80, // height = 1920
        0x04, 0x38, // width = 1080
        0x03, 0x01, 0x11, 0x00,
        0xFF, 0xD9,
    ];
    let jpg_tmp = std::env::temp_dir().join("alurstudio_test_dim.jpg");
    std::fs::write(&jpg_tmp, &jpeg).expect("write temp jpg");
    assert_eq!(parse_image_dimensions(&jpg_tmp), Some((1080, 1920)));
    let _ = std::fs::remove_file(&jpg_tmp);
}


#[test]
fn dedup_import_batch_paths_skips_already_imported_and_in_batch_duplicates() {
    let existing = vec![normalize_media_path_key(
        r"C:\Users\agung\Downloads\1212_jernih_hd_1080p.mp4",
    )];
    let incoming = vec![
        PathBuf::from(r"c:\users\agung\downloads\1212_JERNIH_HD_1080P.MP4"),
        PathBuf::from(r"C:\Users\agung\Downloads\kalo_kamu.mp4"),
        PathBuf::from("C:/Users/agung/Downloads/kalo_kamu.mp4"),
    ];
    let deduped = dedup_import_batch_paths(incoming, &existing);
    assert_eq!(deduped.len(), 2);
    assert!(deduped[0].2, "existing path must be flagged already_exists=true");
    assert!(!deduped[1].2, "new unique path must be flagged already_exists=false");
}

#[test]
fn playback_dimensions_preserve_aspect_and_even_alignment() {
    assert_eq!(compute_playback_dimensions(1080, 1920, 540), (304, 540));
    assert_eq!(compute_playback_dimensions(1920, 1080, 540), (540, 304));
    assert_eq!(compute_playback_dimensions(360, 640, 540), (304, 540));
    assert_eq!(compute_playback_dimensions(0, 0, 540), (480, 270));

    // 1:1 physical-pixel viewport matching (never upscales small video, supports HiDPI sharply).
    assert_eq!(compute_viewport_playback_dimensions(576, 1080, 294, 552), (294, 552));
    assert_eq!(compute_viewport_playback_dimensions(1080, 1920, 442, 828), (442, 786));
    assert_eq!(compute_viewport_playback_dimensions(400, 720, 800, 1440), (400, 720));
    assert_eq!(compute_viewport_playback_dimensions(2160, 3840, 1200, 2000), (810, 1440));
}


#[test]
fn scrub_cache_plan_matches_viewport_1to1_and_ram_budget() {
    // 20s 1080p vertical video in a maximized 1080p Player viewport (`480×854` physical px):
    // caps scrub resolution to `360px` long edge (`202×360` YUV420p = 109 KB/frame) and strictly
    // honors the ultra-compact `24 MB` RAM budget (`<= 220` frames -> ~10.9 fps smooth scrub).
    let hi = compute_scrub_cache_plan(20.2, 1080, 1920, (480, 854));
    assert_eq!((hi.width, hi.height), (202, 360));
    assert!(!hi.keyframe_only);
    assert_eq!(hi.max_frames, MAX_SCRUB_FRAMES_PER_VIDEO);
    assert!(hi.sample_fps >= 10.0 && hi.sample_fps <= 15.0);
    assert!(
        ((hi.width as usize) * (hi.height as usize) * 3 / 2) * hi.max_frames
            <= MAX_SCRUB_CACHE_BYTES_PER_VIDEO
    );

    // Compact window (`304×540`) also caps cleanly at `360px` long edge (`202×360`).
    let compact = compute_scrub_cache_plan(20.2, 1080, 1920, (304, 540));
    assert_eq!((compact.width, compact.height), (202, 360));
    assert_eq!(compact.max_frames, MAX_SCRUB_FRAMES_PER_VIDEO);

    // Long 10-minute video switches to keyframe-only fast sampling at `360×202`.
    let long = compute_scrub_cache_plan(600.0, 1920, 1080, (720, 406));
    assert_eq!((long.width, long.height), (360, 202));
    assert!(long.keyframe_only);
    assert!(long.sample_fps >= 0.15 && long.sample_fps <= 0.5);

    // Verify pure-Rust BT.709 YUV420p -> RGBA8 conversion on black, white, and neutral mid-gray.
    let black = RgbaFrame::from_yuv420p(2, 2, &[16, 16, 16, 16, 128, 128]);
    assert_eq!(&black.rgba[0..4], &[0, 0, 0, 255]);
    let white = RgbaFrame::from_yuv420p(2, 2, &[235, 235, 235, 235, 128, 128]);
    assert!(white.rgba[0] >= 253 && white.rgba[1] >= 253 && white.rgba[2] >= 253 && white.rgba[3] == 255);
}

#[test]
fn scrub_cache_binary_search_finds_nearest_frame_within_tolerance() {
    let mut mgr = ScrubCacheManager::default();
    mgr.insert_test_frames(7, &[0.0, 0.1, 0.2, 0.3, 0.4, 0.5]);

    assert_eq!(mgr.lookup_nearest_key(7, 0.0, 0.2).map(|(_, i)| i), Some(0));
    assert_eq!(mgr.lookup_nearest_key(7, 0.24, 0.2).map(|(_, i)| i), Some(2));
    assert_eq!(mgr.lookup_nearest_key(7, 0.26, 0.2).map(|(_, i)| i), Some(3));
    assert_eq!(mgr.lookup_nearest_key(7, 0.55, 0.2).map(|(_, i)| i), Some(5));
    // Beyond tolerance returns None so FastScrub fallback triggers while cache is still streaming.
    assert_eq!(mgr.lookup_nearest_key(7, 5.0, 0.35), None);
    assert!(mgr.lookup_nearest(7, 0.31, 0.2).is_some());
}


#[test]
fn seek_worker_coalesces_latest_and_flush_discards_stale_results() {
    let mut worker = SeekFrameWorker::default();
    worker.enqueue_without_spawn_for_test(1, 1.0, SeekMode::FastScrub);
    worker.enqueue_without_spawn_for_test(1, 4.5, SeekMode::FastScrub);
    worker.enqueue_without_spawn_for_test(1, 7.2, SeekMode::Exact);

    // Latest-wins: only the newest seek (`7.2s`, `Exact`) remains queued for slot 0.
    {
        let g = worker.state.0.lock().unwrap();
        assert_eq!(g.pending.len(), 1);
        let req = &g.pending[0];
        assert!((req.time_secs - 7.2).abs() < 1e-6);
        assert_eq!(req.mode, SeekMode::Exact);
    }

    // Simulate a completed frame from generation 1, then FlushSeekCmd (`flush_and_cancel`).
    let gen_before = worker.generation.load(Ordering::Acquire);
    {
        let mut out = worker.latest_results.lock().unwrap();
        out.push((
            gen_before,
            SeekResult {
                slot_key: 0,
                asset_id: 1,
                mode: SeekMode::Exact,
                time_secs: 7.2,
                image: RgbaFrame::from_rgba(2, 2, vec![0; 16]),
            },
        ));
    }
    worker.flush_and_cancel();
    assert!(worker.state.0.lock().unwrap().pending.is_empty());
    assert!(worker.poll_result().is_none());
    assert!(worker.generation.load(Ordering::Acquire) > gen_before);
}

#[test]
fn seek_worker_multi_slot_coalesces_per_layer_without_dropping_siblings() {
    let mut worker = SeekFrameWorker::default();
    worker.enqueue_slot_without_spawn_for_test(10, 1, 1.0, SeekMode::FastScrub);
    worker.enqueue_slot_without_spawn_for_test(11, 2, 2.0, SeekMode::FastScrub);
    // Repeated update for slot 10 overwrites slot 10 in-place while preserving slot 11!
    worker.enqueue_slot_without_spawn_for_test(10, 1, 3.5, SeekMode::Exact);

    {
        let g = worker.state.0.lock().unwrap();
        assert_eq!(g.pending.len(), 2);
        let s10 = g.pending.iter().find(|r| r.slot_key == 10).unwrap();
        let s11 = g.pending.iter().find(|r| r.slot_key == 11).unwrap();
        assert!((s10.time_secs - 3.5).abs() < 1e-6);
        assert_eq!(s10.mode, SeekMode::Exact);
        assert!((s11.time_secs - 2.0).abs() < 1e-6);
        assert_eq!(s11.mode, SeekMode::FastScrub);
    }

    // `retain_slots` drops inactive layers while keeping active sibling slots queued.
    worker.retain_slots(&[11]);
    {
        let g = worker.state.0.lock().unwrap();
        assert_eq!(g.pending.len(), 1);
        assert_eq!(g.pending[0].slot_key, 11);
    }

    // Completed results from multiple overlapping layers drain together via `poll_results`.
    let cur_gen = worker.generation.load(Ordering::Acquire);
    {
        let mut out = worker.latest_results.lock().unwrap();
        out.push((
            cur_gen,
            SeekResult {
                slot_key: 10,
                asset_id: 1,
                mode: SeekMode::Exact,
                time_secs: 3.5,
                image: RgbaFrame::from_rgba(2, 2, vec![0; 16]),
            },
        ));
        out.push((
            cur_gen,
            SeekResult {
                slot_key: 11,
                asset_id: 2,
                mode: SeekMode::Exact,
                time_secs: 2.0,
                image: RgbaFrame::from_rgba(2, 2, vec![255; 16]),
            },
        ));
    }
    let drained = worker.poll_results();
    assert_eq!(drained.len(), 2);
    assert_eq!(drained[0].slot_key, 10);
    assert_eq!(drained[1].slot_key, 11);
    assert!(worker.poll_results().is_empty());
}

#[test]
fn reverse_playback_windows_cover_source_backwards_cleanly_at_any_speed() {
    let spec = TimelineVideoClipSpec {
        clip_id: 1,
        asset_id: 1,
        path: "clip.mp4".to_owned(),
        start_secs: 2.0,
        end_secs: 8.0,
        trim_in_secs: 1.0,
        trim_out_secs: 7.0,
        fps: 30.0,
        target_w: 320,
        target_h: 180,
        frozen_frame_secs: None,
        speed_rate: 1.0,
        reversed: true,
    };
    let wins = compute_reverse_playback_windows(&spec, 2.0, 30.0);
    assert_eq!(wins.len(), 4);
    assert!((wins[0].tl_start - 2.0).abs() < 1e-6);
    assert!((wins[0].tl_end - 2.45).abs() < 1e-6);
    assert!((wins[0].src_start - 6.55).abs() < 1e-6);
    assert!((wins[0].src_dur - 0.45).abs() < 1e-6);
    // Strict continuity from tail (`7.0s`) down to head (`1.0s`).
    for w in wins.windows(2) {
        assert!((w[0].tl_end - w[1].tl_start).abs() < 1e-6);
        assert!((w[0].src_start - (w[1].src_start + w[1].src_dur)).abs() < 1e-6);
    }
    let last = wins.last().unwrap();
    assert!((last.tl_end - 8.0).abs() < 1e-6);
    assert!((last.src_start - 1.0).abs() < 1e-6);

    // Mid-clip start (`t = 5.0` -> source `4.0s` down to `1.0s`).
    let mid_wins = compute_reverse_playback_windows(&spec, 5.0, 30.0);
    assert!((mid_wins[0].tl_start - 5.0).abs() < 1e-6);
    assert!((mid_wins[0].src_start + mid_wins[0].src_dur - 4.0).abs() < 1e-6);
    assert!((mid_wins.last().unwrap().src_start - 1.0).abs() < 1e-6);

    // 2.0x speed reverses twice the source span per timeline second.
    let mut fast = spec.clone();
    fast.end_secs = 5.0;
    fast.speed_rate = 2.0;
    let fast_wins = compute_reverse_playback_windows(&fast, 2.0, 30.0);
    assert!((fast_wins[0].src_start + fast_wins[0].src_dur - 7.0).abs() < 1e-6);
    assert!((fast_wins.last().unwrap().src_start - 1.0).abs() < 1e-6);
}

fn with_temp_file<F: FnOnce(&std::path::Path)>(name: &str, bytes: &[u8], f: F) {
    let path = std::env::temp_dir().join(format!("alurstudio_media_edge_{name}"));
    std::fs::write(&path, bytes).expect("write temp media fixture");
    f(&path);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn mp4_header_and_audio_track_parsers_handle_empty_truncated_corrupt_64bit_and_soun_boxes() {
    let missing = std::env::temp_dir().join("alurstudio_media_edge_missing_file.mp4");
    let _ = std::fs::remove_file(&missing);
    assert_eq!(parse_mp4_header(&missing), None);
    assert_eq!(mp4_has_audio_track(&missing), None);

    // Empty and <16-byte files fail cleanly.
    with_temp_file("empty.mp4", &[], |p| {
        assert_eq!(parse_mp4_header(p), None);
        assert_eq!(mp4_has_audio_track(p), None);
    });
    with_temp_file("tiny.mp4", b"0123456789abcde", |p| {
        assert_eq!(parse_mp4_header(p), None);
        assert_eq!(mp4_has_audio_track(p), None);
    });

    // Corrupt box size (<8), oversized box (> file len), and truncated 64-bit extended box.
    with_temp_file("bad_small_box.mp4", &[0, 0, 0, 4, b'f', b't', b'y', b'p', 0, 0, 0, 0, 0, 0, 0, 0], |p| {
        assert_eq!(parse_mp4_header(p), None);
        assert_eq!(mp4_has_audio_track(p), None);
    });
    with_temp_file("oversized_box.mp4", &[0, 0, 0x10, 0, b'm', b'o', b'o', b'v', 0, 0, 0, 0, 0, 0, 0, 0], |p| {
        assert_eq!(parse_mp4_header(p), None);
        assert_eq!(mp4_has_audio_track(p), None);
    });
    let mut trunc_ext = box_bytes(b"ftyp", b"isom");
    trunc_ext.extend_from_slice(&1_u32.to_be_bytes());
    trunc_ext.extend_from_slice(b"moov");
    trunc_ext.extend_from_slice(&[0u8; 4]); // missing lower 4 bytes of 64-bit size
    with_temp_file("trunc_ext.mp4", &trunc_ext, |p| {
        assert_eq!(parse_mp4_header(p), None);
        assert_eq!(mp4_has_audio_track(p), None);
    });

    // Valid container without `moov` returns None.
    let mut no_moov = box_bytes(b"ftyp", b"isom\0\0\x02\0");
    no_moov.extend_from_slice(&box_bytes(b"mdat", &[0u8; 16]));
    with_temp_file("no_moov.mp4", &no_moov, |p| {
        assert_eq!(parse_mp4_header(p), None);
        assert_eq!(mp4_has_audio_track(p), None);
    });

    // 64-bit extended `moov` box + `mvhd` v1 (64-bit duration = 25.0s) + `soun` audio track.
    let mut mvhd_v1 = vec![0u8; 32];
    mvhd_v1[0] = 1; // version 1
    mvhd_v1[20..24].copy_from_slice(&1_000_u32.to_be_bytes());
    mvhd_v1[24..32].copy_from_slice(&25_000_u64.to_be_bytes());
    let mut hdlr_soun = vec![0u8; 16];
    hdlr_soun[8..12].copy_from_slice(b"soun");
    let audio_trak = box_bytes(b"trak", &box_bytes(b"mdia", &box_bytes(b"hdlr", &hdlr_soun)));
    let mut moov_payload = box_bytes(b"mvhd", &mvhd_v1);
    moov_payload.extend_from_slice(&audio_trak);

    let mut mp4_soun = box_bytes(b"ftyp", b"isom\0\0\x02\0");
    mp4_soun.extend_from_slice(&1_u32.to_be_bytes());
    mp4_soun.extend_from_slice(b"moov");
    mp4_soun.extend_from_slice(&((16 + moov_payload.len()) as u64).to_be_bytes());
    mp4_soun.extend_from_slice(&moov_payload);
    with_temp_file("v1_soun.mp4", &mp4_soun, |p| {
        let meta = parse_mp4_header(p).expect("parse v1 64-bit moov");
        assert!((meta.0 - 25.0).abs() < 1e-4);
        assert_eq!(mp4_has_audio_track(p), Some(true));
    });

    // Empty `moov` (no duration/dims/audio) -> `parse_mp4_header` is None, `mp4_has_audio_track` is Some(false).
    let mut empty_moov = box_bytes(b"ftyp", b"isom\0\0\x02\0");
    empty_moov.extend_from_slice(&box_bytes(b"moov", &[]));
    with_temp_file("empty_moov.mp4", &empty_moov, |p| {
        assert_eq!(parse_mp4_header(p), None);
        assert_eq!(mp4_has_audio_track(p), Some(false));
    });
}

#[test]
fn wav_header_parser_handles_empty_truncated_invalid_zero_bitrate_and_odd_padded_chunks() {
    let missing = std::env::temp_dir().join("alurstudio_media_edge_missing_file.wav");
    let _ = std::fs::remove_file(&missing);
    assert_eq!(parse_wav_header(&missing), None);

    with_temp_file("empty.wav", &[], |p| assert_eq!(parse_wav_header(p), None));
    with_temp_file("short.wav", &[0u8; 43], |p| assert_eq!(parse_wav_header(p), None));
    with_temp_file("not_wave.wav", &[b'R', b'I', b'F', b'F', 40, 0, 0, 0, b'A', b'V', b'I', b' ', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], |p| {
        assert_eq!(parse_wav_header(p), None);
    });

    let make_wav = |byte_rate: u32, declared_data: u32, actual_data: usize, odd_junk: bool| -> Vec<u8> {
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&0_u32.to_le_bytes()); // size placeholder
        wav.extend_from_slice(b"WAVE");
        if odd_junk {
            // 5-byte odd chunk must be padded by 1 alignment byte before `fmt `.
            wav.extend_from_slice(b"JUNK");
            wav.extend_from_slice(&5_u32.to_le_bytes());
            wav.extend_from_slice(&[0u8; 6]);
        }
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&16_u32.to_le_bytes());
        wav.extend_from_slice(&1_u16.to_le_bytes());
        wav.extend_from_slice(&2_u16.to_le_bytes());
        wav.extend_from_slice(&44_100_u32.to_le_bytes());
        wav.extend_from_slice(&byte_rate.to_le_bytes());
        wav.extend_from_slice(&4_u16.to_le_bytes());
        wav.extend_from_slice(&16_u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&declared_data.to_le_bytes());
        wav.resize(wav.len() + actual_data, 0);
        let riff_len = (wav.len() - 8) as u32;
        wav[4..8].copy_from_slice(&riff_len.to_le_bytes());
        wav
    };

    // Zero byte_rate or zero data_size must never divide by zero.
    with_temp_file("zero_br.wav", &make_wav(0, 1000, 1000, false), |p| {
        assert_eq!(parse_wav_header(p), None);
    });
    with_temp_file("zero_data.wav", &make_wav(176_400, 0, 0, false), |p| {
        assert_eq!(parse_wav_header(p), None);
    });

    // Truncated `data` payload clamps to actual bytes on disk (`88_200 / 176_400 == 0.5s`)
    // even after an odd-length 5-byte `JUNK` chunk requiring 2-byte RIFF padding.
    with_temp_file("trunc_junk.wav", &make_wav(176_400, 176_400, 88_200, true), |p| {
        let dur = parse_wav_header(p).expect("parse padded truncated wav");
        assert!((dur - 0.5).abs() < 1e-4, "expected 0.5s, got {dur}");
    });
}

#[test]
fn image_dimension_parser_handles_empty_truncated_corrupt_bmp_and_webp_variants() {
    let missing = std::env::temp_dir().join("alurstudio_media_edge_missing_file.png");
    let _ = std::fs::remove_file(&missing);
    assert_eq!(parse_image_dimensions(&missing), None);

    // Empty, short (<12 bytes), and unknown signature.
    with_temp_file("empty.img", &[], |p| assert_eq!(parse_image_dimensions(p), None));
    with_temp_file("short.img", &[0x89, b'P', b'N', b'G'], |p| assert_eq!(parse_image_dimensions(p), None));
    with_temp_file("garbage.img", &[0x42; 32], |p| assert_eq!(parse_image_dimensions(p), None));

    // Truncated PNG and zero-dimension PNG.
    with_temp_file("trunc.png", b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00", |p| {
        assert_eq!(parse_image_dimensions(p), None);
    });
    let mut zero_png = vec![0u8; 24];
    zero_png[0..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");
    zero_png[12..16].copy_from_slice(b"IHDR");
    with_temp_file("zero.png", &zero_png, |p| assert_eq!(parse_image_dimensions(p), None));

    // Truncated JPEG (SOI only, bad segment length < 2, EOI without SOF).
    with_temp_file("trunc_soi.jpg", &[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, 0, 0, 0, 0, 0, 0], |p| {
        assert_eq!(parse_image_dimensions(p), None);
    });
    with_temp_file("bad_seg.jpg", &[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x01, 0, 0, 0, 0, 0, 0], |p| {
        assert_eq!(parse_image_dimensions(p), None);
    });
    with_temp_file("no_sof.jpg", &[0xFF, 0xD8, 0xFF, 0xD9, 0, 0, 0, 0, 0, 0, 0, 0], |p| {
        assert_eq!(parse_image_dimensions(p), None);
    });

    // BMP with top-down negative height (`640 x -360 -> 640x360`) and invalid small DIB header.
    let mut bmp = vec![0u8; 26];
    bmp[0..2].copy_from_slice(b"BM");
    bmp[14..18].copy_from_slice(&40_u32.to_le_bytes());
    bmp[18..22].copy_from_slice(&640_i32.to_le_bytes());
    bmp[22..26].copy_from_slice(&(-360_i32).to_le_bytes());
    with_temp_file("topdown.bmp", &bmp, |p| {
        assert_eq!(parse_image_dimensions(p), Some((640, 360)));
    });
    bmp[14..18].copy_from_slice(&12_u32.to_le_bytes()); // BITMAPCOREHEADER (< 40)
    with_temp_file("small_dib.bmp", &bmp, |p| assert_eq!(parse_image_dimensions(p), None));

    // WebP VP8X (`1280x720`), VP8L (`800x600`), VP8 lossy (`640x480`), and truncated WebP.
    let mut vp8x = vec![0u8; 30];
    vp8x[0..4].copy_from_slice(b"RIFF");
    vp8x[8..12].copy_from_slice(b"WEBP");
    vp8x[12..16].copy_from_slice(b"VP8X");
    vp8x[24..27].copy_from_slice(&[0xFF, 0x04, 0x00]); // 1279 + 1 = 1280
    vp8x[27..30].copy_from_slice(&[0xCF, 0x02, 0x00]); // 719 + 1 = 720
    with_temp_file("vp8x.webp", &vp8x, |p| {
        assert_eq!(parse_image_dimensions(p), Some((1280, 720)));
    });
    with_temp_file("trunc.webp", &vp8x[..20], |p| assert_eq!(parse_image_dimensions(p), None));

    let mut vp8l = vec![0u8; 30];
    vp8l[0..4].copy_from_slice(b"RIFF");
    vp8l[8..12].copy_from_slice(b"WEBP");
    vp8l[12..16].copy_from_slice(b"VP8L");
    vp8l[20] = 0x2F;
    let bits: u32 = (800 - 1) | ((600 - 1) << 14);
    vp8l[21..25].copy_from_slice(&bits.to_le_bytes());
    with_temp_file("vp8l.webp", &vp8l, |p| {
        assert_eq!(parse_image_dimensions(p), Some((800, 600)));
    });

    let mut vp8 = vec![0u8; 30];
    vp8[0..4].copy_from_slice(b"RIFF");
    vp8[8..12].copy_from_slice(b"WEBP");
    vp8[12..16].copy_from_slice(b"VP8 ");
    vp8[23..26].copy_from_slice(&[0x9D, 0x01, 0x2A]);
    vp8[26..28].copy_from_slice(&640_u16.to_le_bytes());
    vp8[28..30].copy_from_slice(&480_u16.to_le_bytes());
    with_temp_file("vp8.webp", &vp8, |p| {
        assert_eq!(parse_image_dimensions(p), Some((640, 480)));
    });
}

#[test]
fn scrub_cache_handles_plan_boundaries_empty_single_midpoint_trait_and_invalid_assets() {
    // Plan edge cases: zero/negative duration, exact 120s keyframe boundary, 10h floor, tiny viewport.
    let zero_dur = compute_scrub_cache_plan(0.0, 1920, 1080, (640, 360));
    assert!(!zero_dur.keyframe_only);
    assert!((zero_dur.sample_fps - 15.0).abs() < 1e-6);

    let neg_dur = compute_scrub_cache_plan(-5.0, 1920, 1080, (0, 0));
    assert_eq!(
        (neg_dur.width, neg_dur.height),
        compute_playback_dimensions(1920, 1080, crate::cache::MAX_SCRUB_LONG_EDGE)
    );
    assert!(!neg_dur.keyframe_only);

    let at_120 = compute_scrub_cache_plan(120.0, 1920, 1080, (640, 360));
    let over_120 = compute_scrub_cache_plan(120.01, 1920, 1080, (640, 360));
    assert!(!at_120.keyframe_only);
    assert!(over_120.keyframe_only);

    let ten_hours = compute_scrub_cache_plan(36_000.0, 1920, 1080, (640, 360));
    assert!(ten_hours.keyframe_only);
    assert!((ten_hours.sample_fps - 0.15).abs() < 1e-6);

    let hi_res = compute_scrub_cache_plan(30.0, 2000, 2000, (1440, 1440));
    assert!(hi_res.max_frames >= MIN_SCRUB_FRAMES_PER_VIDEO);
    assert!(hi_res.max_frames <= MAX_SCRUB_FRAMES_PER_VIDEO);

    // Lookup edge cases: unknown asset, empty frame vec, single frame, exact midpoint tie-break.
    let mut mgr = ScrubCacheManager::default();
    assert_eq!(mgr.lookup_nearest_key(999, 0.0, 1.0), None);
    assert!(mgr.frame_image(999, 1, 0).is_none());

    mgr.insert_test_frames(1, &[]);
    assert_eq!(mgr.lookup_nearest_key(1, 0.0, 1.0), None);

    mgr.insert_test_frames(2, &[2.0]);
    assert_eq!(mgr.lookup_nearest_key(2, 1.9, 0.2).map(|(_, i)| i), Some(0));
    assert_eq!(mgr.lookup_nearest_key(2, 2.1, 0.2).map(|(_, i)| i), Some(0));
    assert_eq!(mgr.lookup_nearest_key(2, 2.5, 0.2), None);

    mgr.insert_test_frames(3, &[1.0, 2.0]);
    let (gen_id, mid_idx) = mgr.lookup_nearest_key(3, 1.5, 0.6).expect("midpoint hit");
    assert_eq!(mid_idx, 0, "exact midpoint tie-breaker should select left frame");
    assert!(mgr.frame_image(3, gen_id + 1, 0).is_none(), "stale generation must return None");
    assert!(mgr.frame_image(3, gen_id, 99).is_none(), "out-of-bounds index must return None");
    let frame = mgr.frame_image(3, gen_id, 0).expect("valid cached frame");
    assert_eq!(frame.dimensions(), [2, 2]);
    assert_eq!(frame.rgba.len(), 16);
    assert_eq!(frame.rgba[3], 255);

    // Negative query time within tolerance hits frame 0; `FrameCache` trait dispatch works identically.
    mgr.insert_test_frames(4, &[0.0, 0.5]);
    assert_eq!(mgr.lookup_nearest_key(4, -0.05, 0.1).map(|(_, i)| i), Some(0));
    let cache_trait: &mut dyn FrameCache = &mut mgr;
    let trait_frame = cache_trait.lookup_nearest(4, 0.48, 0.1).expect("trait lookup hit");
    assert_eq!(trait_frame.dimensions(), [2, 2]);

    // `ensure_cached` ignores non-video, ultra-short, and zero-dimension assets without inserting slots.
    let make_asset = |id: u64, kind: MediaAssetKind, dur: f64, w: u32, h: u32| ImportedMediaAsset {
        id,
        path: "unused.bin".to_owned(),
        file_name: "unused.bin".to_owned(),
        kind,
        duration_secs: dur,
        width: w,
        height: h,
        fps: 30.0,
        created_at_unix_ms: 0,
    };
    mgr.ensure_cached(&make_asset(100, MediaAssetKind::Photo, 5.0, 1920, 1080), (640, 360), noop_notifier());
    mgr.ensure_cached(&make_asset(101, MediaAssetKind::Audio, 10.0, 0, 0), (640, 360), noop_notifier());
    mgr.ensure_cached(&make_asset(102, MediaAssetKind::Video, 0.05, 1920, 1080), (640, 360), noop_notifier());
    mgr.ensure_cached(&make_asset(103, MediaAssetKind::Video, 10.0, 0, 1080), (640, 360), noop_notifier());
    for id in [100, 101, 102, 103] {
        assert_eq!(mgr.lookup_nearest_key(id, 0.0, 10.0), None);
    }
}

#[test]
fn seek_worker_filters_stale_generations_preserves_media_slot_and_handles_empty_flushes() {
    let mut worker = SeekFrameWorker::default();

    // `retain_slots` always preserves slot 0 (Media bin preview) while dropping inactive timeline slots.
    worker.enqueue_slot_without_spawn_for_test(0, 1, 1.0, SeekMode::FastScrub);
    worker.enqueue_slot_without_spawn_for_test(10, 2, 2.0, SeekMode::FastScrub);
    worker.enqueue_slot_without_spawn_for_test(11, 3, 3.0, SeekMode::Exact);
    worker.retain_slots(&[11]);
    {
        let g = worker.state.0.lock().unwrap();
        let keys: Vec<u64> = g.pending.iter().map(|r| r.slot_key).collect();
        assert_eq!(keys, vec![0, 11]);
    }
    worker.retain_slots(&[]);
    {
        let g = worker.state.0.lock().unwrap();
        let keys: Vec<u64> = g.pending.iter().map(|r| r.slot_key).collect();
        assert_eq!(keys, vec![0]);
    }

    // `poll_result` skips stale-generation entries and returns only current-generation frames.
    let cur_gen = worker.generation.load(Ordering::Acquire);
    {
        let mut out = worker.latest_results.lock().unwrap();
        out.push((
            cur_gen,
            SeekResult {
                slot_key: 10,
                asset_id: 2,
                mode: SeekMode::Exact,
                time_secs: 2.0,
                image: RgbaFrame::from_rgba(2, 2, vec![1; 16]),
            },
        ));
        out.push((
            cur_gen.saturating_sub(1),
            SeekResult {
                slot_key: 99,
                asset_id: 9,
                mode: SeekMode::FastScrub,
                time_secs: 1.0,
                image: RgbaFrame::from_rgba(2, 2, vec![2; 16]),
            },
        ));
    }
    let got = worker.poll_result().expect("current-gen result returned after skipping stale");
    assert_eq!(got.slot_key, 10);
    assert!(worker.poll_result().is_none());

    // `poll_results` filters stale generations while draining all fresh sibling slots.
    {
        let mut out = worker.latest_results.lock().unwrap();
        out.push((
            cur_gen.saturating_sub(1),
            SeekResult {
                slot_key: 50,
                asset_id: 5,
                mode: SeekMode::FastScrub,
                time_secs: 3.0,
                image: RgbaFrame::from_rgba(2, 2, vec![0; 16]),
            },
        ));
        out.push((
            cur_gen,
            SeekResult {
                slot_key: 20,
                asset_id: 4,
                mode: SeekMode::Exact,
                time_secs: 4.0,
                image: RgbaFrame::from_rgba(2, 2, vec![3; 16]),
            },
        ));
    }
    let fresh = worker.poll_results();
    assert_eq!(fresh.len(), 1);
    assert_eq!(fresh[0].slot_key, 20);
    assert!(worker.poll_results().is_empty());

    // Repeated flushes bump generation monotonically; empty `ChildHandle` ops are safe no-ops.
    worker.flush_and_cancel();
    let gen_after_1 = worker.generation.load(Ordering::Acquire);
    worker.flush_and_cancel();
    let gen_after_2 = worker.generation.load(Ordering::Acquire);
    assert!(gen_after_1 > cur_gen && gen_after_2 > gen_after_1);

    let handle = ChildHandle::default();
    handle.kill_now();
    handle.take_and_reap();
}

#[test]
fn nv12_downscale_to_rgba_preserves_bt709_colors_crop_and_rotations() {
    use crate::mf_video::nv12_downscale_to_rgba;

    // 8x8 synthetic NV12 frame with left half white (Y=235, U=128, V=128) and right half red-ish
    // (Y=63, U=102, V=240 in BT.709 studio range -> R~255, G~0, B~0).
    let stride = 8;
    let h = 8;
    let mut y = vec![0u8; stride * h];
    let mut uv = vec![128u8; stride * (h / 2)];
    for row in 0..h {
        for col in 0..stride {
            y[row * stride + col] = if col < 4 { 235 } else { 63 };
        }
    }
    for row in 0..(h / 2) {
        for cx in 0..(stride / 2) {
            let (u, v) = if cx < 2 { (128, 128) } else { (102, 240) };
            uv[row * stride + cx * 2] = u;
            uv[row * stride + cx * 2 + 1] = v;
        }
    }

    // 0° downscale to 4x4: left pixel white, right pixel red.
    let mut dst = vec![0u8; 4 * 4 * 4];
    assert!(nv12_downscale_to_rgba(
        &y, &uv, stride, 0, 0, 8, 8, 0, false, false, 4, 4, &mut dst
    ));
    let left_px = &dst[0..4];
    let right_px = &dst[3 * 4..4 * 4];
    assert!(left_px[0] > 245 && left_px[1] > 245 && left_px[2] > 245 && left_px[3] == 255);
    assert!(right_px[0] > 235 && right_px[1] < 25 && right_px[2] < 25 && right_px[3] == 255);

    // 90° clockwise rotation moves the right (red) half to the bottom half!
    let mut rot90 = vec![0u8; 4 * 4 * 4];
    assert!(nv12_downscale_to_rgba(
        &y, &uv, stride, 0, 0, 8, 8, 90, false, false, 4, 4, &mut rot90
    ));
    let top_px = &rot90[0..4];
    let bot_px = &rot90[(3 * 4) * 4..(3 * 4 + 1) * 4];
    assert!(top_px[0] > 245 && top_px[1] > 245 && top_px[2] > 245);
    assert!(bot_px[0] > 235 && bot_px[1] < 25 && bot_px[2] < 25);
}

#[cfg(target_os = "windows")]
#[test]
fn mf_video_reader_decodes_real_h264_mp4_in_process_with_accurate_seek() {
    use crate::mf_video::MfVideoReader;

    assert!(MfVideoReader::open("C:/does/not/exist/missing.mp4", 0.0).is_none());

    for path in [
        "C:/Users/agung/Pictures/SahamSummary_video_no_watermark.mp4",
        "C:/Users/agung/Pictures/ClipDown.App_CA48C252F9E6E622BD38F09C8C848BAF_video_dashinit.mp4",
    ] {
        if !std::path::Path::new(path).is_file() {
            continue;
        }
        let mut reader = MfVideoReader::open(path, 25.0).expect("MF should open H.264 MP4");
        let (w, h) = (360_u32, 640_u32);
        let mut rgba = vec![0u8; (w as usize) * (h as usize) * 4];
        let pts0 = reader
            .read_next_rgba_frame(Some(24.97), w, h, &mut rgba)
            .expect("frame 0 at 25.0s");
        assert!(
            (pts0 - 25.0).abs() <= 0.15,
            "seek to 25.0s should land near 25.0s, got {pts0:.3}s on {path}"
        );
        // Verify real non-blank, non-uniform video pixels (no green stride corruption!).
        let mut min_luma = 255u8;
        let mut max_luma = 0u8;
        for px in rgba.chunks_exact(4).step_by(17) {
            assert_eq!(px[3], 255);
            let l = ((u16::from(px[0]) + u16::from(px[1]) * 2 + u16::from(px[2])) / 4) as u8;
            min_luma = min_luma.min(l);
            max_luma = max_luma.max(l);
        }
        assert!(
            max_luma.saturating_sub(min_luma) >= 30,
            "expected varied real video frame on {path}, min={min_luma} max={max_luma}"
        );
        // Decode 10 more consecutive frames and verify monotonic PTS.
        let mut prev_pts = pts0;
        for _ in 0..10 {
            let pts = reader
                .read_next_rgba_frame(None, w, h, &mut rgba)
                .expect("consecutive frame");
            assert!(pts > prev_pts, "PTS must advance monotonically: {prev_pts} -> {pts}");
            prev_pts = pts;
        }
        drop(reader);
    }
}

#[test]
fn pure_rust_mp4_keyframe_parser_extracts_exact_stss_timestamps() {
    // Synthetic MP4: 30fps (timescale 30_000, delta 1_000), 300 samples, keyframes at 1, 91 (3.0s), 241 (8.0s).
    let mut hdlr = vec![0u8; 16];
    hdlr[8..12].copy_from_slice(b"vide");
    let mut mdhd = vec![0u8; 24];
    mdhd[12..16].copy_from_slice(&30_000_u32.to_be_bytes());
    mdhd[16..20].copy_from_slice(&300_000_u32.to_be_bytes());

    let mut stts = vec![0u8; 16];
    stts[4..8].copy_from_slice(&1_u32.to_be_bytes());
    stts[8..12].copy_from_slice(&300_u32.to_be_bytes());
    stts[12..16].copy_from_slice(&1_000_u32.to_be_bytes());

    let mut stss = vec![0u8; 8 + 3 * 4];
    stss[4..8].copy_from_slice(&3_u32.to_be_bytes());
    stss[8..12].copy_from_slice(&1_u32.to_be_bytes());
    stss[12..16].copy_from_slice(&91_u32.to_be_bytes());
    stss[16..20].copy_from_slice(&241_u32.to_be_bytes());

    let mut stbl_p = Vec::new();
    stbl_p.extend_from_slice(&box_bytes(b"stts", &stts));
    stbl_p.extend_from_slice(&box_bytes(b"stss", &stss));
    let minf = box_bytes(b"minf", &box_bytes(b"stbl", &stbl_p));
    let mut mdia_p = Vec::new();
    mdia_p.extend_from_slice(&box_bytes(b"hdlr", &hdlr));
    mdia_p.extend_from_slice(&box_bytes(b"mdhd", &mdhd));
    mdia_p.extend_from_slice(&minf);
    let trak = box_bytes(b"trak", &box_bytes(b"mdia", &mdia_p));
    let moov = box_bytes(b"moov", &trak);

    let mut mp4 = Vec::new();
    mp4.extend_from_slice(&box_bytes(b"ftyp", b"isom\0\0\x02\0"));
    mp4.extend_from_slice(&moov);

    let tmp = std::env::temp_dir().join("alurstudio_test_stss.mp4");
    std::fs::write(&tmp, &mp4).expect("write temp stss mp4");
    let kfs = parse_mp4_keyframe_times(&tmp).expect("parse synthetic stss keyframes");
    let _ = std::fs::remove_file(&tmp);

    assert_eq!(kfs.len(), 3);
    assert!((kfs[0] - 0.0).abs() < 1e-4);
    assert!((kfs[1] - 3.0).abs() < 1e-4);
    assert!((kfs[2] - 8.0).abs() < 1e-4);

    // Also verify against the real long-GOP MP4 when present on disk.
    let real = std::path::Path::new("C:/Users/agung/Pictures/SahamSummary_video_no_watermark.mp4");
    if real.is_file() {
        let t0 = std::time::Instant::now();
        let real_kfs = parse_mp4_keyframe_times(real).expect("parse real stss keyframes");
        assert!(t0.elapsed().as_millis() < 25, "MP4 stss parse should be sub-millisecond");
        assert_eq!(real_kfs.len(), 9);
        assert!((real_kfs[0] - 0.0).abs() < 1e-3);
        assert!((real_kfs[5] - 24.1667).abs() < 0.05);
        assert!((real_kfs[6] - 30.1000).abs() < 0.05);
    }
}

#[test]
fn playback_start_gate_holds_clock_until_video_ready_and_releases_atomically() {
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use std::time::Duration;

    // 0 pending video slots latches immediately.
    let immediate = PlaybackStartGate::new(0);
    assert!(immediate.elapsed_secs() >= 0.0);

    // 1 pending video slot holds elapsed at 0.0 until signaled, then releases waiter atomically.
    let gate = Arc::new(PlaybackStartGate::with_max_wait(1, Duration::from_millis(500)));
    assert_eq!(gate.elapsed_secs(), 0.0);
    let g_wait = Arc::clone(&gate);
    let stop = Arc::new(AtomicBool::new(false));
    let s_wait = Arc::clone(&stop);
    let waiter = std::thread::spawn(move || g_wait.wait_until_released(&s_wait));

    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(gate.elapsed_secs(), 0.0, "clock must not advance while video frame #0 warms up");
    gate.signal_video_ready();

    let anchor = waiter.join().expect("waiter released");
    assert!(anchor.elapsed() < Duration::from_millis(100));
    std::thread::sleep(Duration::from_millis(12));
    assert!(gate.elapsed_secs() >= 0.008);

    // `cancel()` unblocks waiters immediately.
    let g2 = Arc::new(PlaybackStartGate::with_max_wait(1, Duration::from_secs(5)));
    let g2_w = Arc::clone(&g2);
    let s2 = Arc::new(AtomicBool::new(false));
    let s2_w = Arc::clone(&s2);
    let w2 = std::thread::spawn(move || g2_w.wait_until_released(&s2_w));
    std::thread::sleep(Duration::from_millis(5));
    g2.cancel();
    let _ = w2.join().expect("cancelled waiter unblocked immediately");
}

#[cfg(target_os = "windows")]
#[test]
fn mf_video_reader_persistent_seek_same_gop_and_cross_thread_warm_handoff() {
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use std::time::{Duration, Instant};

    use crate::mf_video::{MfVideoReader, clear_warm_readers, return_warm_reader, take_warm_reader};

    let path = "C:/Users/agung/Pictures/SahamSummary_video_no_watermark.mp4";
    if !std::path::Path::new(path).is_file() {
        return;
    }
    clear_warm_readers();

    let (w, h) = (270_u32, 480_u32);
    let mut rgba = vec![0u8; (w as usize) * (h as usize) * 4];
    let mut mf = MfVideoReader::open(path, 37.20).expect("open MF reader");

    // Initial seek to 37.20s inside the 7.6s GOP [30.10..37.73].
    let pts1 = mf
        .seek_and_read_rgba(37.20, None, w, h, &mut rgba)
        .expect("decode 37.20s");
    assert!((pts1 - 37.20).abs() <= 0.10, "expected ~37.20s, got {pts1:.3}s");

    // Forward scrub within the SAME GOP (`37.20s -> 37.50s` = 9 frames) must NOT re-seek to 30.10s!
    let t_fwd = Instant::now();
    let pts2 = mf
        .seek_and_read_rgba(37.50, None, w, h, &mut rgba)
        .expect("same-GOP forward delta seek 37.50s");
    let fwd_ms = t_fwd.elapsed().as_secs_f64() * 1000.0;
    assert!((pts2 - 37.50).abs() <= 0.10, "expected ~37.50s, got {pts2:.3}s");
    assert!(
        fwd_ms < 120.0,
        "same-GOP forward seek should avoid 220-frame re-decode (got {fwd_ms:.1}ms)"
    );

    // Hand warm reader across threads into a live `TimelineVideoSlot` at 37.50s:
    // Play start must release `PlaybackStartGate` in < 80ms (vs ~1,400ms cold 1-thread)!
    return_warm_reader(mf);
    let path_owned = path.to_owned();
    let gate = Arc::new(PlaybackStartGate::with_max_wait(1, Duration::from_secs(2)));
    let started_at = Instant::now();
    let spec = TimelineVideoClipSpec {
        clip_id: 99,
        asset_id: 1,
        path: path_owned.clone(),
        start_secs: 0.0,
        end_secs: 46.7,
        trim_in_secs: 0.0,
        trim_out_secs: 46.7,
        fps: 30.0,
        target_w: w,
        target_h: h,
        frozen_frame_secs: None,
        speed_rate: 1.0,
        reversed: false,
    };
    let mut slot = TimelineVideoSlot::start(
        spec,
        37.50,
        37.50,
        started_at,
        Some(Arc::clone(&gate)),
        noop_notifier(),
    );
    let stop = AtomicBool::new(false);
    let _anchor = gate.wait_until_released(&stop);
    let warm_start_ms = started_at.elapsed().as_secs_f64() * 1000.0;
    eprintln!("[BENCH] same-GOP fwd={fwd_ms:.1}ms | warm Play start @37.50s={warm_start_ms:.1}ms");
    assert!(
        warm_start_ms < 120.0,
        "warm handoff Play start @37.50s (222f into GOP!) must be instant, got {warm_start_ms:.1}ms"
    );

    slot.stop_nonblocking();
    std::thread::sleep(Duration::from_millis(40));
    // Verify clean cross-thread COM MTA reuse & pool cleanup.
    let _reused = take_warm_reader(&path_owned, 37.55, 1.5);
    clear_warm_readers();
}



