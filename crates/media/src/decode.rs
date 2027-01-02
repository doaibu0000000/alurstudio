use std::path::Path;

use crate::probe::{fit_even_dimensions, probe_with_ffprobe};
use crate::{RgbaFrame, VideoDecoder, hidden_command};

/// Default `ffmpeg`-backed `VideoDecoder` implementation.
#[derive(Debug, Default, Clone, Copy)]
pub struct FfmpegVideoDecoder;

impl VideoDecoder for FfmpegVideoDecoder {
    fn decode_frame(&self, path: &Path, time_secs: f64, src_w: u32, src_h: u32) -> Option<RgbaFrame> {
        let target = fit_even_dimensions(src_w, src_h, 1080);
        decode_video_frame_at(path, time_secs, target)
    }
}

/// Fetches a Windows Shell cached thumbnail via `IShellItemImageFactory::GetImage` (`~1–5ms` when
/// warmed by the Explorer Open dialog, zero subprocess spawn).
#[cfg(target_os = "windows")]
pub fn extract_shell_thumbnail(path: &Path, cache_only: bool) -> Option<RgbaFrame> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Size {
        cx: i32,
        cy: i32,
    }

    #[repr(C)]
    struct Bitmap {
        bm_type: i32,
        bm_width: i32,
        bm_height: i32,
        bm_width_bytes: i32,
        bm_planes: u16,
        bm_bits_pixel: u16,
        bm_bits: *mut c_void,
    }

    #[repr(C)]
    struct BitmapInfoHeader {
        bi_size: u32,
        bi_width: i32,
        bi_height: i32,
        bi_planes: u16,
        bi_bit_count: u16,
        bi_compression: u32,
        bi_size_image: u32,
        bi_x_pels_per_meter: i32,
        bi_y_pels_per_meter: i32,
        bi_clr_used: u32,
        bi_clr_important: u32,
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(pv_reserved: *mut c_void, dw_co_init: u32) -> i32;
        fn CoUninitialize();
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHCreateItemFromParsingName(
            psz_path: *const u16,
            pbc: *mut c_void,
            riid: *const Guid,
            ppv: *mut *mut c_void,
        ) -> i32;
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn GetObjectW(h: isize, c: i32, pv: *mut c_void) -> i32;
        fn CreateCompatibleDC(hdc: isize) -> isize;
        fn DeleteDC(hdc: isize) -> i32;
        fn GetDIBits(
            hdc: isize,
            hbm: isize,
            start: u32,
            c_lines: u32,
            lpv_bits: *mut c_void,
            lpbmi: *mut c_void,
            usage: u32,
        ) -> i32;
        fn DeleteObject(ho: isize) -> i32;
    }

    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    const COINIT_DISABLE_OLE1DDE: u32 = 0x4;
    const SIIGBF_BIGGERSIZEOK: u32 = 0x01;
    const SIIGBF_THUMBNAILONLY: u32 = 0x08;
    const SIIGBF_INCACHEONLY: u32 = 0x10;
    const BI_RGB: u32 = 0;
    const DIB_RGB_COLORS: u32 = 0;

    const IID_ISHELL_ITEM_IMAGE_FACTORY: Guid = Guid {
        data1: 0xbcc1_8b79,
        data2: 0xba16,
        data3: 0x442f,
        data4: [0x80, 0xc4, 0x8a, 0x59, 0xc3, 0x0c, 0x46, 0x3b],
    };

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    // SAFETY: Standard Win32 COM + GDI calls with validated pointers and guaranteed cleanup.
    unsafe {
        let co_hr = CoInitializeEx(
            std::ptr::null_mut(),
            COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE,
        );
        let must_uninit = co_hr == 0 || co_hr == 1; // S_OK or S_FALSE

        let mut factory: *mut c_void = std::ptr::null_mut();
        let hr = SHCreateItemFromParsingName(
            wide.as_ptr(),
            std::ptr::null_mut(),
            &IID_ISHELL_ITEM_IMAGE_FACTORY,
            &mut factory,
        );
        if hr < 0 || factory.is_null() {
            if must_uninit {
                CoUninitialize();
            }
            return None;
        }

        let vtbl = *(factory as *const *const *const c_void);
        let release: unsafe extern "system" fn(*mut c_void) -> u32 =
            std::mem::transmute(*vtbl.add(2));
        let get_image: unsafe extern "system" fn(*mut c_void, Size, u32, *mut isize) -> i32 =
            std::mem::transmute(*vtbl.add(3));

        let mut flags = SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK;
        if cache_only {
            flags |= SIIGBF_INCACHEONLY;
        }
        let mut hbmp: isize = 0;
        let hr2 = get_image(factory, Size { cx: 1080, cy: 1080 }, flags, &mut hbmp);
        release(factory);

        let result = if hr2 >= 0 && hbmp != 0 {
            let mut bm = Bitmap {
                bm_type: 0,
                bm_width: 0,
                bm_height: 0,
                bm_width_bytes: 0,
                bm_planes: 0,
                bm_bits_pixel: 0,
                bm_bits: std::ptr::null_mut(),
            };
            let got = GetObjectW(
                hbmp,
                std::mem::size_of::<Bitmap>() as i32,
                (&mut bm as *mut Bitmap).cast(),
            );
            let w = bm.bm_width.max(0) as usize;
            let h = bm.bm_height.unsigned_abs() as usize;
            let img = if got > 0 && w >= 2 && h >= 2 && w <= 4096 && h <= 4096 {
                let hdc = CreateCompatibleDC(0);
                if hdc != 0 {
                    let mut bmi = BitmapInfoHeader {
                        bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
                        bi_width: w as i32,
                        bi_height: -(h as i32), // Top-down rows
                        bi_planes: 1,
                        bi_bit_count: 32,
                        bi_compression: BI_RGB,
                        bi_size_image: 0,
                        bi_x_pels_per_meter: 0,
                        bi_y_pels_per_meter: 0,
                        bi_clr_used: 0,
                        bi_clr_important: 0,
                    };
                    let mut bgra = vec![0u8; w * h * 4];
                    let lines = GetDIBits(
                        hdc,
                        hbmp,
                        0,
                        h as u32,
                        bgra.as_mut_ptr().cast(),
                        (&mut bmi as *mut BitmapInfoHeader).cast(),
                        DIB_RGB_COLORS,
                    );
                    DeleteDC(hdc);
                    if lines > 0 {
                        // Windows video thumbnail handlers often leave the alpha byte 0 for opaque frames.
                        // Convert BGRA -> RGBA in-place to avoid a second multi-MB heap allocation.
                        let any_alpha = bgra.chunks_exact(4).any(|px| px[3] != 0);
                        if any_alpha {
                            for px in bgra.chunks_exact_mut(4) {
                                px.swap(0, 2);
                            }
                        } else {
                            for px in bgra.chunks_exact_mut(4) {
                                px.swap(0, 2);
                                px[3] = 255;
                            }
                        }
                        Some(RgbaFrame::from_rgba(w as u32, h as u32, bgra))
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            };
            DeleteObject(hbmp);
            img
        } else {
            None
        };

        if must_uninit {
            CoUninitialize();
        }
        result
    }
}

#[cfg(not(target_os = "windows"))]
pub fn extract_shell_thumbnail(_path: &Path, _cache_only: bool) -> Option<RgbaFrame> {
    None
}



pub fn decode_video_frame_fast(path: &Path, src_w: u32, src_h: u32) -> Option<RgbaFrame> {
    // Media bin cards render at ~110×62 logical px (~220×124 at 2× HiDPI). Capping the thumbnail
    // long edge at 480 px keeps cards >2× supersampled while shrinking per-video thumbnail GPU/CPU
    // memory by ~5× and accelerating initial import decode (Player still decodes viewport-exact
    // frames on demand via `SeekMode::Exact`).
    let target = fit_even_dimensions(src_w, src_h, 480);
    for seek in [0.05_f64, 0.0_f64] {
        if let Some(img) = decode_video_frame_at(path, seek, target) {
            return Some(img);
        }
    }
    None
}

pub fn decode_video_frame_at(
    path: &Path,
    time_secs: f64,
    target_phys: Option<(u32, u32)>,
) -> Option<RgbaFrame> {
    let seek = format!("{:.3}", time_secs.max(0.0));
    let resolved = target_phys
        .filter(|&(w, h)| w >= 2 && h >= 2)
        .or_else(|| {
            let (_, pw, ph, _) = probe_with_ffprobe(path);
            fit_even_dimensions(pw, ph, 1080)
        })
        .unwrap_or((640, 360));
    let (tw, th) = resolved;
    let cw = (tw.min(1920) & !1).max(2);
    let ch = (th.min(1920) & !1).max(2);
    let vf = format!("scale={cw}:{ch}:flags=lanczos+accurate_rnd+full_chroma_int");
    let out = hidden_command("ffmpeg")
        .args(["-nostdin", "-v", "error", "-threads", "1", "-ss", &seek, "-i"])
        .arg(path)
        .args([
            "-an",
            "-sn",
            "-dn",
            "-frames:v",
            "1",
            "-vf",
            &vf,
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "pipe:1",
        ])
        .output()
        .ok()?;
    let expected = (cw as usize) * (ch as usize) * 4;
    if out.status.success() && out.stdout.len() == expected {
        return Some(RgbaFrame::from_rgba(cw, ch, out.stdout));
    }
    None
}

/// CapCut `.waveDataV2` (`V3_jianyingpro`) exact waveform decimation: `21` stereo frames at
/// `44,100 Hz` = `2,100` peak buckets/sec (`0.476 ms`/bucket), preserving frame-zoom vocal ripples.

/// Number of evenly-spaced tiles decoded into each video's horizontal filmstrip sprite sheet.
/// Uses `12` tiles at `100×92` (exact 2× HiDPI of CapCut's `50×46` `kResourceFrameWidth × kResourceFrameHeight`,
/// `VECreator.dll` `0x1811c7c10` / `0x1811c7f80`), covering wide Media List strips & Timeline clips cleanly.
pub const VIDEO_FILMSTRIP_TILE_COUNT: usize = 12;

/// Columns in the high-density 2D timeline filmstrip atlas (`8×8 = 64` crisp `100×92` frames in a
/// GPU-safe `800×736` texture so short split clips display their own exact scene thumbnails).
pub const VIDEO_TIMELINE_ATLAS_COLS: usize = 8;
/// Rows in the high-density 2D timeline filmstrip atlas (`8×8 = 64` tiles).
pub const VIDEO_TIMELINE_ATLAS_ROWS: usize = 8;
/// Total tiles in the high-density 2D timeline filmstrip atlas (`64` tiles).
pub const VIDEO_TIMELINE_ATLAS_TILES: usize = VIDEO_TIMELINE_ATLAS_COLS * VIDEO_TIMELINE_ATLAS_ROWS;

/// Returns `true` when the rightmost tile in a horizontal `strip_w × tile_h` RGBA filmstrip is
/// completely zeroed (solid black padding emitted by FFmpeg `tile=` when `-skip_frame nokey`
/// produced fewer keyframes than requested tiles).
fn last_horizontal_tile_is_blank(rgba: &[u8], strip_w: usize, tile_w: usize, tile_h: usize) -> bool {
    if strip_w < tile_w || tile_h == 0 || rgba.len() < strip_w * tile_h * 4 {
        return true;
    }
    let x0 = strip_w - tile_w;
    let mut sum: u64 = 0;
    for y in (0..tile_h).step_by(4) {
        let row = y * strip_w;
        for x in (x0..strip_w).step_by(4) {
            let off = (row + x) * 4;
            sum += u64::from(rgba[off]) + u64::from(rgba[off + 1]) + u64::from(rgba[off + 2]);
        }
    }
    sum == 0
}

/// Decodes a 12-tile horizontal video filmstrip directly to raw RGBA (using `-skip_frame nokey` +
/// `tpad=stop_mode=clone` fast path on clips `>= 4s` so sparse keyframes never leave trailing
/// black tiles, falling back to fast full-stream decode if the last tile is still blank).
pub fn decode_video_filmstrip(path: &Path, duration_secs: f64) -> Option<RgbaFrame> {
    const TILES: usize = VIDEO_FILMSTRIP_TILE_COUNT;
    const TILE_W: usize = 100;
    const TILE_H: usize = 92;
    let strip_w = TILE_W * TILES;
    let expected = strip_w * TILE_H * 4;
    let sample_fps = ((TILES as f64) / duration_secs.max(0.5)).clamp(0.05, 24.0);
    let vf = format!(
        "fps={sample_fps:.4},scale={TILE_W}:{TILE_H}:force_original_aspect_ratio=increase,crop={TILE_W}:{TILE_H},tpad=stop_mode=clone:stop={TILES},tile={TILES}x1"
    );

    if duration_secs >= 4.0 {
        if let Ok(out) = hidden_command("ffmpeg")
            .args([
                "-nostdin",
                "-v",
                "error",
                "-threads",
                "1",
                "-skip_frame",
                "nokey",
                "-i",
            ])
            .arg(path)
            .args([
                "-an", "-sn", "-dn", "-vf", &vf, "-frames:v", "1", "-f", "rawvideo", "-pix_fmt",
                "rgba", "pipe:1",
            ])
            .output()
        {
            if out.status.success()
                && out.stdout.len() == expected
                && !last_horizontal_tile_is_blank(&out.stdout, strip_w, TILE_W, TILE_H)
            {
                return Some(RgbaFrame::from_rgba(strip_w as u32, TILE_H as u32, out.stdout));
            }
        }
    }

    let out = hidden_command("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-threads",
            "1",
            "-flags2",
            "+fast",
            "-skip_loop_filter",
            "all",
            "-i",
        ])
        .arg(path)
        .args([
            "-an", "-sn", "-dn", "-vf", &vf, "-frames:v", "1", "-f", "rawvideo", "-pix_fmt",
            "rgba", "pipe:1",
        ])
        .output()
        .ok()?;
    if out.status.success() && out.stdout.len() == expected {
        return Some(RgbaFrame::from_rgba(strip_w as u32, TILE_H as u32, out.stdout));
    }
    None
}

/// Decodes a high-density `8×8` (`64`-tile, `800×736` RGBA) timeline filmstrip atlas directly from
/// actual video frames (`~0.45s` background decode on a 53s 720p clip) so split timeline clips
/// display crisp per-scene thumbnails with zero sparse-keyframe drift or black trailing tiles.
pub fn decode_video_timeline_atlas(path: &Path, duration_secs: f64) -> Option<RgbaFrame> {
    const COLS: usize = VIDEO_TIMELINE_ATLAS_COLS;
    const ROWS: usize = VIDEO_TIMELINE_ATLAS_ROWS;
    const TILES: usize = VIDEO_TIMELINE_ATLAS_TILES;
    const TILE_W: usize = 100;
    const TILE_H: usize = 92;
    let atlas_w = TILE_W * COLS;
    let atlas_h = TILE_H * ROWS;
    let expected = atlas_w * atlas_h * 4;
    let sample_fps = ((TILES as f64) / duration_secs.max(0.5)).clamp(0.05, 30.0);
    let vf = format!(
        "fps={sample_fps:.4},scale={TILE_W}:{TILE_H}:force_original_aspect_ratio=increase,crop={TILE_W}:{TILE_H},tpad=stop_mode=clone:stop={TILES},tile={COLS}x{ROWS}"
    );
    let out = hidden_command("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-threads",
            "1",
            "-flags2",
            "+fast",
            "-skip_loop_filter",
            "all",
            "-i",
        ])
        .arg(path)
        .args([
            "-an", "-sn", "-dn", "-vf", &vf, "-frames:v", "1", "-f", "rawvideo", "-pix_fmt",
            "rgba", "pipe:1",
        ])
        .output()
        .ok()?;
    if out.status.success() && out.stdout.len() == expected {
        return Some(RgbaFrame::from_rgba(
            atlas_w as u32,
            atlas_h as u32,
            out.stdout,
        ));
    }
    None
}


