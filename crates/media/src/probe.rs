use std::collections::HashSet;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use capcut_core::editor::normalize_media_path_key;

use crate::{MediaProbe, hidden_command};

/// Default media probe combining pure-Rust MP4 header parsing with `ffprobe` fallback.
#[derive(Debug, Default, Clone, Copy)]
pub struct DefaultMediaProbe;

impl MediaProbe for DefaultMediaProbe {
    fn probe_metadata(&self, path: &Path) -> (f64, u32, u32, f32) {
        if let Some(meta) = parse_mp4_header(path) {
            return meta;
        }
        probe_with_ffprobe(path)
    }
}

/// Partitions incoming file paths into unique entries (preserving first-seen order) and tags each
/// with whether its normalized key is already present in `existing_path_keys`.
pub fn dedup_import_batch_paths(
    paths: Vec<PathBuf>,
    existing_path_keys: &[String],
) -> Vec<(PathBuf, String, bool)> {
    let existing_set: HashSet<&str> = existing_path_keys.iter().map(String::as_str).collect();
    let mut seen_in_batch: HashSet<String> = HashSet::with_capacity(paths.len());
    let mut out = Vec::with_capacity(paths.len());
    for path in paths {
        let path_str = path.to_string_lossy().replace('\\', "/");
        let key = normalize_media_path_key(&path_str);
        if key.is_empty() || !seen_in_batch.insert(key.clone()) {
            continue;
        }
        let already_exists = existing_set.contains(key.as_str());
        out.push((path, path_str, already_exists));
    }
    out
}


/// Formats the current local wall-clock time as `HH:MM:SS` for `"Auto saved: HH:MM:SS"`.
pub fn local_time_hms() -> String {
    #[cfg(target_os = "windows")]
    {
        #[repr(C)]
        struct SystemTime {
            year: u16,
            month: u16,
            day_of_week: u16,
            day: u16,
            hour: u16,
            minute: u16,
            second: u16,
            milliseconds: u16,
        }
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetLocalTime(st: *mut SystemTime);
        }
        let mut st = SystemTime {
            year: 0,
            month: 0,
            day_of_week: 0,
            day: 0,
            hour: 0,
            minute: 0,
            second: 0,
            milliseconds: 0,
        };
        // SAFETY: `st` is a properly aligned stack-allocated `SYSTEMTIME`.
        unsafe {
            GetLocalTime(&mut st);
        }
        format!("{:02}:{:02}:{:02}", st.hour, st.minute, st.second)
    }
    #[cfg(not(target_os = "windows"))]
    {
        "00:00:00".to_owned()
    }
}

/// Ultra-fast (`<0.5ms`) pure-Rust ISO-BMFF (`mp4`/`mov`/`m4v`/`m4a`) header parser.
/// Walks only box headers via `Seek` so `mdat` media payloads are never read from disk.
pub fn parse_mp4_header(path: &Path) -> Option<(f64, u32, u32, f32)> {
    let mut f = File::open(path).ok()?;
    let file_size = f.seek(SeekFrom::End(0)).ok()?;
    if file_size < 16 {
        return None;
    }

    let mut pos = 0_u64;
    while pos + 8 <= file_size {
        let (btype, cstart, cend) = read_box_header(&mut f, pos, file_size)?;
        if &btype == b"moov" {
            return parse_moov(&mut f, cstart, cend);
        }
        pos = cend;
    }
    None
}

fn read_box_header(f: &mut File, pos: u64, end: u64) -> Option<([u8; 4], u64, u64)> {
    if pos + 8 > end {
        return None;
    }
    f.seek(SeekFrom::Start(pos)).ok()?;
    let mut hdr = [0u8; 8];
    f.read_exact(&mut hdr).ok()?;
    let raw_size = u32::from_be_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]) as u64;
    let btype = [hdr[4], hdr[5], hdr[6], hdr[7]];
    let (size, hdr_len) = if raw_size == 1 {
        if pos + 16 > end {
            return None;
        }
        let mut ext = [0u8; 8];
        f.read_exact(&mut ext).ok()?;
        (u64::from_be_bytes(ext), 16_u64)
    } else if raw_size == 0 {
        (end - pos, 8_u64)
    } else {
        (raw_size, 8_u64)
    };
    if size < hdr_len || pos.checked_add(size)? > end {
        return None;
    }
    Some((btype, pos + hdr_len, pos + size))
}

fn parse_moov(f: &mut File, start: u64, end: u64) -> Option<(f64, u32, u32, f32)> {
    let mut duration_secs = 0.0_f64;
    let mut width = 0_u32;
    let mut height = 0_u32;
    let mut fps = 30.0_f32;

    let mut pos = start;
    while pos + 8 <= end {
        let Some((btype, cstart, cend)) = read_box_header(f, pos, end) else {
            break;
        };
        if &btype == b"mvhd" && cend - cstart >= 20 {
            if let Ok((ts, dur)) = read_versioned_timescale_duration(f, cstart, cend) {
                if ts > 0 && dur > 0 {
                    duration_secs = dur as f64 / ts as f64;
                }
            }
        } else if &btype == b"trak" {
            let mut is_video = false;
            let mut tw = 0_u32;
            let mut th = 0_u32;
            let mut rot90 = false;
            let mut md_ts = 0_u32;
            let mut md_dur = 0_u64;
            let mut sample_count = 0_u64;

            let mut tpos = cstart;
            while tpos + 8 <= cend {
                let Some((ttype, ts_start, ts_end)) = read_box_header(f, tpos, cend) else {
                    break;
                };
                if &ttype == b"tkhd" && ts_end - ts_start >= 84 {
                    f.seek(SeekFrom::Start(ts_start)).ok()?;
                    let mut v = [0u8; 1];
                    f.read_exact(&mut v).ok()?;
                    let mat_off = ts_start + if v[0] == 0 { 40 } else { 52 };
                    if mat_off + 44 <= ts_end {
                        f.seek(SeekFrom::Start(mat_off)).ok()?;
                        let mut buf = [0u8; 44];
                        f.read_exact(&mut buf).ok()?;
                        let m = |idx: usize| {
                            i32::from_be_bytes([
                                buf[idx * 4],
                                buf[idx * 4 + 1],
                                buf[idx * 4 + 2],
                                buf[idx * 4 + 3],
                            ])
                        };
                        let (a, b, c, d) = (m(0), m(1), m(3), m(4));
                        rot90 = a == 0 && d == 0 && (b != 0 || c != 0);
                        tw = u32::from_be_bytes([buf[36], buf[37], buf[38], buf[39]]) >> 16;
                        th = u32::from_be_bytes([buf[40], buf[41], buf[42], buf[43]]) >> 16;
                    }
                } else if &ttype == b"mdia" {
                    let mut dpos = ts_start;
                    while dpos + 8 <= ts_end {
                        let Some((dtype, ds_start, ds_end)) = read_box_header(f, dpos, ts_end)
                        else {
                            break;
                        };
                        if &dtype == b"hdlr" && ds_end - ds_start >= 12 {
                            f.seek(SeekFrom::Start(ds_start + 8)).ok()?;
                            let mut htype = [0u8; 4];
                            f.read_exact(&mut htype).ok()?;
                            if &htype == b"vide" {
                                is_video = true;
                            }
                        } else if &dtype == b"mdhd" && ds_end - ds_start >= 20 {
                            if let Ok((mts, mdur)) = read_versioned_timescale_duration(f, ds_start, ds_end) {
                                md_ts = mts;
                                md_dur = mdur;
                            }
                        } else if &dtype == b"minf" {
                            sample_count = parse_minf_stts_count(f, ds_start, ds_end).unwrap_or(0);
                        }
                        dpos = ds_end;
                    }
                }
                tpos = ts_end;
            }
            if is_video && tw > 0 && th > 0 {
                (width, height) = if rot90 { (th, tw) } else { (tw, th) };
                if md_ts > 0 && md_dur > 0 && sample_count > 0 {
                    let est_fps = (sample_count as f64 / (md_dur as f64 / md_ts as f64)) as f32;
                    if est_fps.is_finite() && (1.0..=240.0).contains(&est_fps) {
                        fps = est_fps;
                    }
                }
            }
        }
        pos = cend;
    }

    if duration_secs > 0.0 || (width > 0 && height > 0) {
        Some((duration_secs, width, height, fps))
    } else {
        None
    }
}

/// Ultra-fast (`<0.05ms`) pure-Rust ISO-BMFF audio track detector (`moov -> trak -> mdia -> hdlr == b"soun"`).
/// Returns `Some(true)` if an audio track exists, `Some(false)` for a valid video-only MP4/MOV,
/// or `None` if `path` is not a standard ISO-BMFF container (caller falls back to `ffprobe`).
#[must_use]
pub fn mp4_has_audio_track(path: &Path) -> Option<bool> {
    let mut f = File::open(path).ok()?;
    let file_size = f.seek(SeekFrom::End(0)).ok()?;
    if file_size < 16 {
        return None;
    }

    let mut pos = 0_u64;
    while pos + 8 <= file_size {
        let (btype, cstart, cend) = read_box_header(&mut f, pos, file_size)?;
        if &btype == b"moov" {
            let mut mpos = cstart;
            while mpos + 8 <= cend {
                let Some((mtype, tstart, tend)) = read_box_header(&mut f, mpos, cend) else {
                    break;
                };
                if &mtype == b"trak" {
                    let mut tpos = tstart;
                    while tpos + 8 <= tend {
                        let Some((ttype, dstart, dend)) = read_box_header(&mut f, tpos, tend)
                        else {
                            break;
                        };
                        if &ttype == b"mdia" {
                            let mut dpos = dstart;
                            while dpos + 8 <= dend {
                                let Some((dtype, hstart, hend)) =
                                    read_box_header(&mut f, dpos, dend)
                                else {
                                    break;
                                };
                                if &dtype == b"hdlr" && hend - hstart >= 12 {
                                    f.seek(SeekFrom::Start(hstart + 8)).ok()?;
                                    let mut htype = [0u8; 4];
                                    f.read_exact(&mut htype).ok()?;
                                    if &htype == b"soun" {
                                        return Some(true);
                                    }
                                }
                                dpos = hend;
                            }
                        }
                        tpos = dend;
                    }
                }
                mpos = tend;
            }
            return Some(false);
        }
        pos = cend;
    }
    None
}

/// Ultra-fast (`<0.1ms`) pure-Rust RIFF/WAVE header parser returning exact audio duration in seconds
/// without spawning `ffprobe`.
pub fn parse_wav_header(path: &Path) -> Option<f64> {
    let mut f = File::open(path).ok()?;
    let file_size = f.seek(SeekFrom::End(0)).ok()?;
    if file_size < 44 {
        return None;
    }
    f.seek(SeekFrom::Start(0)).ok()?;
    let mut riff = [0u8; 12];
    f.read_exact(&mut riff).ok()?;
    if &riff[0..4] != b"RIFF" || &riff[8..12] != b"WAVE" {
        return None;
    }

    let mut byte_rate = 0_u32;
    let mut data_size = 0_u64;
    let mut pos = 12_u64;
    while pos + 8 <= file_size {
        f.seek(SeekFrom::Start(pos)).ok()?;
        let mut hdr = [0u8; 8];
        f.read_exact(&mut hdr).ok()?;
        let id = &hdr[0..4];
        let size = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as u64;
        let data_start = pos + 8;
        if id == b"fmt " && size >= 16 && data_start + 16 <= file_size {
            let mut fmt = [0u8; 16];
            f.read_exact(&mut fmt).ok()?;
            byte_rate = u32::from_le_bytes([fmt[8], fmt[9], fmt[10], fmt[11]]);
        } else if id == b"data" {
            data_size = size.min(file_size.saturating_sub(data_start));
        }
        if byte_rate > 0 && data_size > 0 {
            return Some(data_size as f64 / byte_rate as f64);
        }
        // RIFF chunks are 2-byte aligned.
        let padded = size + (size & 1);
        pos = data_start.checked_add(padded)?;
    }
    None
}

/// Ultra-fast (`<0.05ms`) pure-Rust image header dimension parser for PNG, JPEG, BMP, and WebP.
pub fn parse_image_dimensions(path: &Path) -> Option<(u32, u32)> {
    let mut f = File::open(path).ok()?;
    let mut head = [0u8; 32];
    let n = f.read(&mut head).ok()?;
    if n < 12 {
        return None;
    }

    // PNG: 8-byte signature + IHDR length(4) + "IHDR"(4) + width(4) + height(4)
    if n >= 24 && &head[0..8] == b"\x89PNG\r\n\x1a\n" && &head[12..16] == b"IHDR" {
        let w = u32::from_be_bytes([head[16], head[17], head[18], head[19]]);
        let h = u32::from_be_bytes([head[20], head[21], head[22], head[23]]);
        return (w > 0 && h > 0).then_some((w, h));
    }

    // BMP: "BM" + BITMAPINFOHEADER at offset 14 (width at 18..22, height at 22..26)
    if n >= 26 && &head[0..2] == b"BM" {
        let dib_size = u32::from_le_bytes([head[14], head[15], head[16], head[17]]);
        if dib_size >= 40 {
            let w = i32::from_le_bytes([head[18], head[19], head[20], head[21]]).unsigned_abs();
            let h = i32::from_le_bytes([head[22], head[23], head[24], head[25]]).unsigned_abs();
            return (w > 0 && h > 0).then_some((w, h));
        }
    }

    // WebP: RIFF....WEBP followed by VP8X / VP8L / VP8 chunk
    if n >= 30 && &head[0..4] == b"RIFF" && &head[8..12] == b"WEBP" {
        match &head[12..16] {
            b"VP8X" => {
                let w = 1 + (head[24] as u32 | ((head[25] as u32) << 8) | ((head[26] as u32) << 16));
                let h = 1 + (head[27] as u32 | ((head[28] as u32) << 8) | ((head[29] as u32) << 16));
                return (w > 0 && h > 0).then_some((w, h));
            }
            b"VP8L" if head[20] == 0x2F => {
                let bits = u32::from_le_bytes([head[21], head[22], head[23], head[24]]);
                let w = 1 + (bits & 0x3FFF);
                let h = 1 + ((bits >> 14) & 0x3FFF);
                return (w > 0 && h > 0).then_some((w, h));
            }
            b"VP8 " if head[23..26] == [0x9D, 0x01, 0x2A] => {
                let w = (u16::from_le_bytes([head[26], head[27]]) & 0x3FFF) as u32;
                let h = (u16::from_le_bytes([head[28], head[29]]) & 0x3FFF) as u32;
                return (w > 0 && h > 0).then_some((w, h));
            }
            _ => {}
        }
    }

    // JPEG: SOI (FF D8) followed by marker segments until SOF*
    if head[0] == 0xFF && head[1] == 0xD8 {
        f.seek(SeekFrom::Start(2)).ok()?;
        let mut b = [0u8; 2];
        for _ in 0..256 {
            // Find next 0xFF marker prefix (skip padding bytes)
            let marker = loop {
                let mut byte = [0u8; 1];
                if f.read_exact(&mut byte).is_err() {
                    return None;
                }
                if byte[0] == 0xFF {
                    break loop {
                        if f.read_exact(&mut byte).is_err() {
                            return None;
                        }
                        if byte[0] != 0xFF {
                            break byte[0];
                        }
                    };
                }
            };
            if marker == 0xD9 || marker == 0xDA {
                break; // EOI or SOS (start of scan)
            }
            if (0xD0..=0xD8).contains(&marker) || marker == 0x01 {
                continue; // Standalone markers with no payload length
            }
            f.read_exact(&mut b).ok()?;
            let seg_len = u16::from_be_bytes(b) as i64;
            if seg_len < 2 {
                return None;
            }
            let is_sof = matches!(
                marker,
                0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF
            );
            if is_sof && seg_len >= 7 {
                let mut sof = [0u8; 5];
                f.read_exact(&mut sof).ok()?;
                let h = u16::from_be_bytes([sof[1], sof[2]]) as u32;
                let w = u16::from_be_bytes([sof[3], sof[4]]) as u32;
                return (w > 0 && h > 0).then_some((w, h));
            }
            f.seek(SeekFrom::Current(seg_len - 2)).ok()?;
        }
    }

    None
}

fn read_versioned_timescale_duration(
    f: &mut File,
    start: u64,
    end: u64,
) -> std::io::Result<(u32, u64)> {
    f.seek(SeekFrom::Start(start))?;
    let mut ver = [0u8; 1];
    f.read_exact(&mut ver)?;
    if ver[0] == 0 {
        if start + 20 > end {
            return Ok((0, 0));
        }
        f.seek(SeekFrom::Start(start + 12))?;
        let mut b = [0u8; 8];
        f.read_exact(&mut b)?;
        let ts = u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
        let dur = u32::from_be_bytes([b[4], b[5], b[6], b[7]]) as u64;
        Ok((ts, dur))
    } else {
        if start + 32 > end {
            return Ok((0, 0));
        }
        f.seek(SeekFrom::Start(start + 20))?;
        let mut b = [0u8; 12];
        f.read_exact(&mut b)?;
        let ts = u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
        let dur = u64::from_be_bytes([b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11]]);
        Ok((ts, dur))
    }
}

fn parse_minf_stts_count(f: &mut File, start: u64, end: u64) -> Option<u64> {
    let mut pos = start;
    while pos + 8 <= end {
        let (btype, cstart, cend) = read_box_header(f, pos, end)?;
        if &btype == b"stbl" {
            let mut spos = cstart;
            while spos + 8 <= cend {
                let (stype, sstart, send) = read_box_header(f, spos, cend)?;
                if &stype == b"stts" && send - sstart >= 8 {
                    f.seek(SeekFrom::Start(sstart + 4)).ok()?;
                    let mut cnt_b = [0u8; 4];
                    f.read_exact(&mut cnt_b).ok()?;
                    let cnt = u32::from_be_bytes(cnt_b).min(4096) as usize;
                    let avail = ((send - sstart - 8) / 8) as usize;
                    let n = cnt.min(avail);
                    let mut entries = vec![0u8; n * 8];
                    f.read_exact(&mut entries).ok()?;
                    let mut total = 0_u64;
                    for chunk in entries.chunks_exact(8) {
                        total += u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as u64;
                    }
                    return Some(total);
                }
                spos = send;
            }
        }
        pos = cend;
    }
    None
}

/// Ultra-fast (`< 0.1ms`) pure-Rust ISO-BMFF keyframe timestamp extractor (`moov -> trak ->
/// mdia -> mdhd + minf/stbl/(stts + stss)`). Returns sorted keyframe timestamps in seconds for
/// the primary video track, or `None` if `path` is not a standard MP4/MOV or has no `stss` box
/// (all-intra streams).
#[must_use]
pub fn parse_mp4_keyframe_times(path: &Path) -> Option<Vec<f64>> {
    let mut f = File::open(path).ok()?;
    let file_size = f.seek(SeekFrom::End(0)).ok()?;
    if file_size < 16 {
        return None;
    }
    let mut pos = 0_u64;
    while pos + 8 <= file_size {
        let (btype, cstart, cend) = read_box_header(&mut f, pos, file_size)?;
        if &btype == b"moov" {
            let mut mpos = cstart;
            while mpos + 8 <= cend {
                let Some((mtype, tstart, tend)) = read_box_header(&mut f, mpos, cend) else {
                    break;
                };
                if &mtype == b"trak" {
                    let mut is_video = false;
                    let mut md_ts = 0_u32;
                    let mut stbl_bounds: Option<(u64, u64)> = None;
                    let mut tpos = tstart;
                    while tpos + 8 <= tend {
                        let Some((ttype, dstart, dend)) = read_box_header(&mut f, tpos, tend)
                        else {
                            break;
                        };
                        if &ttype == b"mdia" {
                            let mut dpos = dstart;
                            while dpos + 8 <= dend {
                                let Some((dtype, sstart, send)) =
                                    read_box_header(&mut f, dpos, dend)
                                else {
                                    break;
                                };
                                if &dtype == b"hdlr" && send - sstart >= 12 {
                                    f.seek(SeekFrom::Start(sstart + 8)).ok()?;
                                    let mut htype = [0u8; 4];
                                    f.read_exact(&mut htype).ok()?;
                                    if &htype == b"vide" {
                                        is_video = true;
                                    }
                                } else if &dtype == b"mdhd" && send - sstart >= 20 {
                                    if let Ok((mts, _)) =
                                        read_versioned_timescale_duration(&mut f, sstart, send)
                                    {
                                        md_ts = mts;
                                    }
                                } else if &dtype == b"minf" {
                                    let mut ipos = sstart;
                                    while ipos + 8 <= send {
                                        let Some((itype, bstart, bend)) =
                                            read_box_header(&mut f, ipos, send)
                                        else {
                                            break;
                                        };
                                        if &itype == b"stbl" {
                                            stbl_bounds = Some((bstart, bend));
                                            break;
                                        }
                                        ipos = bend;
                                    }
                                }
                                dpos = send;
                            }
                        }
                        tpos = dend;
                    }
                    if is_video && md_ts > 0 {
                        if let Some((stbl_s, stbl_e)) = stbl_bounds {
                            return parse_stbl_keyframes(&mut f, stbl_s, stbl_e, md_ts);
                        }
                    }
                }
                mpos = tend;
            }
            return None;
        }
        pos = cend;
    }
    None
}

fn parse_stbl_keyframes(
    f: &mut File,
    start: u64,
    end: u64,
    timescale: u32,
) -> Option<Vec<f64>> {
    let mut stts: Vec<(u64, u64)> = Vec::new();
    let mut sync_samples: Vec<u64> = Vec::new();

    let mut pos = start;
    while pos + 8 <= end {
        let Some((stype, sstart, send)) = read_box_header(f, pos, end) else {
            break;
        };
        if &stype == b"stts" && send - sstart >= 8 {
            f.seek(SeekFrom::Start(sstart + 4)).ok()?;
            let mut cnt_b = [0u8; 4];
            f.read_exact(&mut cnt_b).ok()?;
            let cnt = u32::from_be_bytes(cnt_b).min(65_536) as usize;
            let avail = ((send - sstart - 8) / 8) as usize;
            let n = cnt.min(avail);
            let mut entries = vec![0u8; n * 8];
            f.read_exact(&mut entries).ok()?;
            stts.reserve(n);
            for chunk in entries.chunks_exact(8) {
                let sc = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as u64;
                let sd = u32::from_be_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]) as u64;
                if sc > 0 {
                    stts.push((sc, sd));
                }
            }
        } else if &stype == b"stss" && send - sstart >= 8 {
            f.seek(SeekFrom::Start(sstart + 4)).ok()?;
            let mut cnt_b = [0u8; 4];
            f.read_exact(&mut cnt_b).ok()?;
            let cnt = u32::from_be_bytes(cnt_b).min(65_536) as usize;
            let avail = ((send - sstart - 8) / 4) as usize;
            let n = cnt.min(avail);
            let mut entries = vec![0u8; n * 4];
            f.read_exact(&mut entries).ok()?;
            sync_samples.reserve(n);
            for chunk in entries.chunks_exact(4) {
                let idx1 = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as u64;
                if idx1 >= 1 {
                    sync_samples.push(idx1 - 1); // 0-based sample index
                }
            }
        }
        pos = send;
    }

    if stts.is_empty() || sync_samples.is_empty() {
        return None;
    }
    sync_samples.sort_unstable();
    sync_samples.dedup();

    let inv_ts = 1.0 / f64::from(timescale);
    let mut times = Vec::with_capacity(sync_samples.len());
    let mut run_idx = 0usize;
    let mut sample_cursor = 0_u64;
    let mut dts_ticks = 0_u64;

    for target_sample in sync_samples {
        while run_idx < stts.len() {
            let (run_cnt, run_dur) = stts[run_idx];
            if sample_cursor + run_cnt > target_sample {
                let offset = target_sample - sample_cursor;
                let ticks = dts_ticks.saturating_add(offset.saturating_mul(run_dur));
                times.push((ticks as f64) * inv_ts);
                break;
            }
            sample_cursor = sample_cursor.saturating_add(run_cnt);
            dts_ticks = dts_ticks.saturating_add(run_cnt.saturating_mul(run_dur));
            run_idx += 1;
        }
    }
    (!times.is_empty()).then_some(times)
}



pub fn probe_with_ffprobe(path: &Path) -> (f64, u32, u32, f32) {
    let out = hidden_command("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height,r_frame_rate:format=duration",
            "-of",
            "default=noprint_wrappers=1",
        ])
        .arg(path)
        .output();

    let Ok(out) = out else {
        return (0.0, 0, 0, 30.0);
    };
    if !out.status.success() {
        return (0.0, 0, 0, 30.0);
    }

    let text = String::from_utf8_lossy(&out.stdout);
    let mut duration = 0.0_f64;
    let mut width = 0_u32;
    let mut height = 0_u32;
    let mut fps = 30.0_f32;
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            match k.trim() {
                "duration" => {
                    if let Ok(d) = v.trim().parse::<f64>() {
                        if d.is_finite() && d > 0.0 {
                            duration = d;
                        }
                    }
                }
                "width" => {
                    if let Ok(w) = v.trim().parse::<u32>() {
                        width = w;
                    }
                }
                "height" => {
                    if let Ok(h) = v.trim().parse::<u32>() {
                        height = h;
                    }
                }
                "r_frame_rate" => {
                    if let Some((n, d)) = v.trim().split_once('/') {
                        if let (Ok(num), Ok(den)) = (n.parse::<f32>(), d.parse::<f32>()) {
                            if den > 0.0 && num > 0.0 {
                                fps = num / den;
                            }
                        }
                    } else if let Ok(rate) = v.trim().parse::<f32>() {
                        if rate > 0.0 {
                            fps = rate;
                        }
                    }
                }
                _ => {}
            }
        }
    }
    (duration, width, height, fps)
}


/// Computes an even-aligned preview size bounded by `max_edge` while preserving aspect ratio.
pub fn fit_even_dimensions(w: u32, h: u32, max_edge: u32) -> Option<(u32, u32)> {
    if w < 2 || h < 2 {
        return None;
    }
    let scale = (max_edge as f64 / w.max(h) as f64).min(1.0);
    let cw = (((w as f64 * scale).round() as u32) & !1).max(2);
    let ch = (((h as f64 * scale).round() as u32) & !1).max(2);
    Some((cw, ch))
}


/// Computes even-aligned `(width, height)` for live playback capped at `max_side` px.
pub fn compute_playback_dimensions(src_w: u32, src_h: u32, max_side: u32) -> (u32, u32) {
    if src_w == 0 || src_h == 0 {
        return (480, 270);
    }
    let scale = (max_side as f32 / src_w.max(src_h) as f32).min(1.0);
    let w = (((src_w as f32 * scale).round() as u32).max(2) / 2) * 2;
    let h = (((src_h as f32 * scale).round() as u32).max(2) / 2) * 2;
    (w.max(2), h.max(2))
}

/// Computes exact even-aligned physical-pixel `(width, height)` that fits `src_w × src_h` inside
/// the Player's physical viewport `target_phys_w × target_phys_h` without upscaling past native
/// source resolution (capped at `1440px` max side for smooth real-time 30fps playback).
pub fn compute_viewport_playback_dimensions(
    src_w: u32,
    src_h: u32,
    target_phys_w: u32,
    target_phys_h: u32,
) -> (u32, u32) {
    if src_w == 0 || src_h == 0 {
        return if target_phys_w >= 2 && target_phys_h >= 2 {
            ((target_phys_w & !1).max(2), (target_phys_h & !1).max(2))
        } else {
            (960, 540)
        };
    }
    if target_phys_w < 2 || target_phys_h < 2 {
        return compute_playback_dimensions(src_w, src_h, 1080);
    }
    let tw = (target_phys_w & !1).max(2);
    let th = (target_phys_h & !1).max(2);
    // If the caller already fitted `(tw, th)` to the video's aspect ratio (within 2px rounding)
    // and within both native resolution and the 1440px cap, lock 1:1 to exact display pixels so
    // GPU rendering performs zero fractional stretching.
    let aspect_diff = ((tw as i64) * (src_h as i64) - (th as i64) * (src_w as i64)).abs();
    if tw <= src_w
        && th <= src_h
        && tw <= 1440
        && th <= 1440
        && aspect_diff <= 2 * (src_w.max(src_h) as i64)
    {
        return (tw, th);
    }
    let fit_scale = (tw as f32 / src_w as f32).min(th as f32 / src_h as f32);
    let cap_scale = (1440.0 / src_w.max(src_h) as f32).min(1.0);
    let scale = fit_scale.min(cap_scale);
    let w = (((src_w as f32 * scale).round() as u32).max(2) / 2) * 2;
    let h = (((src_h as f32 * scale).round() as u32).max(2) / 2) * 2;
    (w.max(2), h.max(2))
}


