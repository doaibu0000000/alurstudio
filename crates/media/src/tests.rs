use std::path::PathBuf;
use std::sync::atomic::Ordering;

use capcut_core::editor::normalize_media_path_key;

use crate::cache::{
    MAX_SCRUB_CACHE_BYTES_PER_VIDEO, MAX_SCRUB_FRAMES_PER_VIDEO,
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
    // locks 1:1 to exact playback resolution (zero scrub blur) while honoring 220 MB RAM cap.
    let hi = compute_scrub_cache_plan(20.2, 1080, 1920, (480, 854));
    assert_eq!((hi.width, hi.height), (480, 854));
    assert!(!hi.keyframe_only);
    assert!(hi.max_frames >= 160 && hi.max_frames <= MAX_SCRUB_FRAMES_PER_VIDEO);
    assert!(hi.sample_fps >= 8.0 && hi.sample_fps <= 15.0);
    assert!((hi.width as usize) * (hi.height as usize) * 3 * hi.max_frames <= MAX_SCRUB_CACHE_BYTES_PER_VIDEO);

    // Standard compact window (`304×540`) fits full 240 frames (~11.9 fps).
    let compact = compute_scrub_cache_plan(20.2, 1080, 1920, (304, 540));
    assert_eq!((compact.width, compact.height), (304, 540));
    assert_eq!(compact.max_frames, MAX_SCRUB_FRAMES_PER_VIDEO);

    // Long 10-minute video switches to keyframe-only fast sampling
    let long = compute_scrub_cache_plan(600.0, 1920, 1080, (720, 406));
    assert_eq!((long.width, long.height), (720, 406));
    assert!(long.keyframe_only);
    assert!(long.sample_fps >= 0.3 && long.sample_fps <= 0.5);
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
                image: RgbaFrame::from_rgba(2, 2, vec![0; 16]),
            },
        ));
        out.push((
            cur_gen,
            SeekResult {
                slot_key: 11,
                asset_id: 2,
                mode: SeekMode::Exact,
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



