//! Zero-dependency Windows WIC (`windowscodecs.dll` + `ole32.dll`) async PNG & WebP decoder for
//! CapCut `10.0.0.4298` `Cache/fontImage/<md5(effect_id)>.img` preview graphics.
//!
//! All GUIDs and COM vtable slot indices are verified directly from `wincodec.h`. Decoded images
//! preserve CapCut's exact `3:1` centered `fontNameImage` canvas (`VEFontSpinComboBoxItemView.qml`:
//! `height: 28; fillMode: Image.PreserveAspectFit`) and undergo high-quality separable
//! premultiplied-alpha area downsampling to exact native physical pixels (`28 * pixels_per_point`)
//! so thin serif strokes render razor-sharp and free of GPU bilinear decimation aliasing.

#![allow(dead_code)]

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use eframe::egui;
use ::timeline::FONT_PREVIEW_TEXTURE_LRU_MAX;

/// Decoded, DPI-native area-resampled RGBA8 `fontImage` bitmap ready for 1:1 GPU upload.
#[derive(Clone, Debug)]
pub struct DecodedFontPreview {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// One decoded composited RGBA8 animation frame (from animated WebP `.awebp` or GIF) with its
/// playback duration in milliseconds.
#[derive(Clone, Debug)]
pub struct DecodedAnimFrame {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
    pub duration_ms: u32,
}

/// Parses exact per-frame millisecond durations from RFC 9649 WebP `ANMF` chunks.
#[must_use]
pub fn parse_webp_anmf_durations_ms(bytes: &[u8]) -> Vec<u32> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut pos = 12usize;
    while pos + 8 <= bytes.len() {
        let tag = &bytes[pos..pos + 4];
        let sz = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let payload_start = pos + 8;
        let payload_end = payload_start.saturating_add(sz).min(bytes.len());
        if tag == b"ANMF" && payload_end >= payload_start + 16 {
            let p = &bytes[payload_start..payload_start + 16];
            let raw_dur = u32::from(p[12]) | (u32::from(p[13]) << 8) | (u32::from(p[14]) << 16);
            let dur = if raw_dur == 0 {
                100
            } else {
                raw_dur.clamp(16, 5000)
            };
            out.push(dur);
        }
        let step = 8usize.saturating_add(sz).saturating_add(sz & 1);
        if step == 0 {
            break;
        }
        pos = pos.saturating_add(step);
    }
    out
}

/// Decodes all frames (up to `max_frames`) of an animated WebP (`.awebp`) or GIF via Windows WIC,
/// area-downsampling each frame to fit within `max_dim × max_dim` while preserving transparency
/// and exact per-frame millisecond durations.
#[must_use]
pub fn decode_animated_image_frames_fitted(
    path: &Path,
    max_dim: usize,
    max_frames: usize,
) -> Option<Vec<DecodedAnimFrame>> {
    let raw_frames = decode_rgba_frames_via_wic(path, max_frames.clamp(1, 90))?;
    if raw_frames.is_empty() {
        return None;
    }
    let anmf_durs = std::fs::read(path)
        .ok()
        .map(|b| parse_webp_anmf_durations_ms(&b))
        .unwrap_or_default();
    let limit = max_dim.max(32);
    let mut out = Vec::with_capacity(raw_frames.len());
    for (idx, (w, h, rgba)) in raw_frames.into_iter().enumerate() {
        let src_w = w as usize;
        let src_h = h as usize;
        let dur_ms = anmf_durs.get(idx).copied().unwrap_or(100);
        if src_w <= limit && src_h <= limit {
            out.push(DecodedAnimFrame {
                width: src_w,
                height: src_h,
                rgba,
                duration_ms: dur_ms,
            });
        } else {
            let scale = (limit as f64) / (src_w.max(src_h) as f64);
            let dst_w = ((src_w as f64) * scale).round().max(1.0) as usize;
            let dst_h = ((src_h as f64) * scale).round().max(1.0) as usize;
            let res = resample_rgba_area_premul(src_w, src_h, &rgba, dst_w, dst_h);
            out.push(DecodedAnimFrame {
                width: res.width,
                height: res.height,
                rgba: res.rgba,
                duration_ms: dur_ms,
            });
        }
    }
    Some(out)
}

/// Decodes any PNG or WebP `fontImage` file into straight RGBA8 using Windows Imaging Component
/// (WIC), preserving CapCut's centered `3:1` canvas and downsampling via separable premultiplied
/// exact area integration to `target_height_px` (exact physical display pixels for `28pt` rows).
#[must_use]
pub fn decode_font_preview_image_scaled(
    path: &Path,
    target_height_px: usize,
) -> Option<DecodedFontPreview> {
    let (w, h, rgba) = decode_rgba_via_wic(path)?;
    let src_w = w as usize;
    let src_h = h as usize;
    let dst_h = target_height_px.clamp(28, 112).min(src_h).max(1);
    let dst_w = ((src_w as f64) * (dst_h as f64) / (src_h as f64))
        .round()
        .max(1.0) as usize;
    if dst_w == src_w && dst_h == src_h {
        Some(DecodedFontPreview {
            width: src_w,
            height: src_h,
            rgba,
        })
    } else {
        Some(resample_rgba_area_premul(src_w, src_h, &rgba, dst_w, dst_h))
    }
}

/// Decodes any PNG or WebP image file into straight RGBA8 at default `56px` (2× CapCut `28pt`
/// `sourceSize: Qt.size(width * 2, height * 2)`) resolution using WIC + area downsampling.
#[must_use]
pub fn decode_font_preview_image(path: &Path) -> Option<DecodedFontPreview> {
    decode_font_preview_image_scaled(path, 56)
}

/// Decodes any PNG or WebP file at full native pixel resolution via Windows WIC.
#[must_use]
pub fn decode_image_rgba_native(path: &Path) -> Option<DecodedFontPreview> {
    let (w, h, rgba) = decode_rgba_via_wic(path)?;
    Some(DecodedFontPreview {
        width: w as usize,
        height: h as usize,
        rgba,
    })
}

/// Decodes any PNG or WebP file via Windows WIC and area-downsamples to fit within `max_dim × max_dim`
/// while preserving exact aspect ratio (used for crisp 2× Retina `Text > Bubble` card thumbnails).
#[must_use]
pub fn decode_image_rgba_fitted(path: &Path, max_dim: usize) -> Option<DecodedFontPreview> {
    let (w, h, rgba) = decode_rgba_via_wic(path)?;
    let src_w = w as usize;
    let src_h = h as usize;
    let limit = max_dim.max(16);
    if src_w <= limit && src_h <= limit {
        return Some(DecodedFontPreview {
            width: src_w,
            height: src_h,
            rgba,
        });
    }
    let scale = (limit as f64) / (src_w.max(src_h) as f64);
    let dst_w = ((src_w as f64) * scale).round().max(1.0) as usize;
    let dst_h = ((src_h as f64) * scale).round().max(1.0) as usize;
    Some(resample_rgba_area_premul(src_w, src_h, &rgba, dst_w, dst_h))
}

/// Separable exact box/area-integration resampler in premultiplied RGBA space.
/// Eliminates GPU single-tap bilinear decimation artifacts when downscaling CapCut's `321×108`
/// Retina `fontImage` graphics to `28..56px` physical height while keeping thin serif strokes crisp.
#[must_use]
pub fn resample_rgba_area_premul(
    src_w: usize,
    src_h: usize,
    rgba: &[u8],
    dst_w: usize,
    dst_h: usize,
) -> DecodedFontPreview {
    if src_w == 0 || src_h == 0 || dst_w == 0 || dst_h == 0 || rgba.len() < src_w * src_h * 4 {
        return DecodedFontPreview {
            width: dst_w.max(1),
            height: dst_h.max(1),
            rgba: vec![0; dst_w.max(1) * dst_h.max(1) * 4],
        };
    }

    // Pass 1: Horizontal area integration (`src_w -> dst_w`) in premultiplied float RGBA.
    let mut horiz = vec![[0.0_f32; 4]; dst_w * src_h];
    let scale_x = (src_w as f64) / (dst_w as f64);
    for dx in 0..dst_w {
        let sx0 = (dx as f64) * scale_x;
        let sx1 = ((dx + 1) as f64) * scale_x;
        let ix0 = (sx0.floor() as usize).min(src_w - 1);
        let ix1 = ((sx1.ceil() as usize).saturating_sub(1)).min(src_w - 1);
        let inv_span = 1.0 / (sx1 - sx0).max(1e-9);
        for y in 0..src_h {
            let mut acc = [0.0_f64; 4];
            let row_base = y * src_w * 4;
            for sx in ix0..=ix1 {
                let left = (sx as f64).max(sx0);
                let right = ((sx + 1) as f64).min(sx1);
                let w = (right - left).max(0.0);
                if w <= 0.0 {
                    continue;
                }
                let p = row_base + sx * 4;
                let a = (rgba[p + 3] as f64) / 255.0;
                let wa = w * a;
                acc[0] += (rgba[p] as f64) * wa;
                acc[1] += (rgba[p + 1] as f64) * wa;
                acc[2] += (rgba[p + 2] as f64) * wa;
                acc[3] += wa;
            }
            let h_idx = y * dst_w + dx;
            horiz[h_idx] = [
                (acc[0] * inv_span) as f32,
                (acc[1] * inv_span) as f32,
                (acc[2] * inv_span) as f32,
                (acc[3] * inv_span) as f32,
            ];
        }
    }

    // Pass 2: Vertical area integration (`src_h -> dst_h`) + clean unpremultiply.
    let mut out = vec![0u8; dst_w * dst_h * 4];
    let scale_y = (src_h as f64) / (dst_h as f64);
    for dy in 0..dst_h {
        let sy0 = (dy as f64) * scale_y;
        let sy1 = ((dy + 1) as f64) * scale_y;
        let iy0 = (sy0.floor() as usize).min(src_h - 1);
        let iy1 = ((sy1.ceil() as usize).saturating_sub(1)).min(src_h - 1);
        let inv_span = 1.0 / (sy1 - sy0).max(1e-9);
        for dx in 0..dst_w {
            let mut acc = [0.0_f64; 4];
            for sy in iy0..=iy1 {
                let top = (sy as f64).max(sy0);
                let bot = ((sy + 1) as f64).min(sy1);
                let w = (bot - top).max(0.0);
                if w <= 0.0 {
                    continue;
                }
                let px = horiz[sy * dst_w + dx];
                acc[0] += (px[0] as f64) * w;
                acc[1] += (px[1] as f64) * w;
                acc[2] += (px[2] as f64) * w;
                acc[3] += (px[3] as f64) * w;
            }
            let a_lin = (acc[3] * inv_span).clamp(0.0, 1.0);
            let p = (dy * dst_w + dx) * 4;
            if a_lin > 1e-4 {
                let inv_a = 1.0 / a_lin;
                let r = ((acc[0] * inv_span) * inv_a).round().clamp(0.0, 255.0) as u8;
                let g = ((acc[1] * inv_span) * inv_a).round().clamp(0.0, 255.0) as u8;
                let b = ((acc[2] * inv_span) * inv_a).round().clamp(0.0, 255.0) as u8;
                // Gentle coverage boost (`pow(0.92)`) keeps 1px serif hairlines clearly legible
                // against `#2F2F2F` matching Qt's gamma-corrected fontImage compositing.
                let a_byte = (a_lin.powf(0.92) * 255.0).round().clamp(0.0, 255.0) as u8;
                out[p] = r;
                out[p + 1] = g;
                out[p + 2] = b;
                out[p + 3] = a_byte;
            }
        }
    }

    DecodedFontPreview {
        width: dst_w,
        height: dst_h,
        rgba: out,
    }
}

/// Crops leading and trailing fully transparent columns (`alpha <= 8`) with a `2px` safety pad
/// so every CapCut `fontImage` aligns tightly on the left and positions the Pro diamond snugly
/// after the last visible glyph stroke.
#[must_use]
pub fn trim_horizontal_alpha_margins(w: usize, h: usize, rgba: &[u8]) -> DecodedFontPreview {
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return DecodedFontPreview {
            width: w.max(1),
            height: h.max(1),
            rgba: vec![0; w.max(1) * h.max(1) * 4],
        };
    }
    let mut min_x = w;
    let mut max_x = 0usize;
    for y in 0..h {
        let row_off = y * w * 4;
        for x in 0..w {
            if rgba[row_off + x * 4 + 3] > 8 {
                if x < min_x {
                    min_x = x;
                }
                if x > max_x {
                    max_x = x;
                }
            }
        }
    }
    if min_x > max_x {
        return DecodedFontPreview {
            width: w,
            height: h,
            rgba: rgba[..w * h * 4].to_vec(),
        };
    }
    let x0 = min_x.saturating_sub(2);
    let x1 = (max_x + 2).min(w - 1);
    let out_w = (x1 - x0 + 1).max(1);
    let mut out = vec![0u8; out_w * h * 4];
    for y in 0..h {
        let src_start = (y * w + x0) * 4;
        let dst_start = y * out_w * 4;
        out[dst_start..dst_start + out_w * 4]
            .copy_from_slice(&rgba[src_start..src_start + out_w * 4]);
    }
    DecodedFontPreview {
        width: out_w,
        height: h,
        rgba: out,
    }
}

/// Background-threaded, LRU-bounded `egui::TextureHandle` cache for visible CapCut `fontImage` rows.
pub struct FontPreviewTextureCache {
    textures: HashMap<String, (egui::TextureHandle, [usize; 2])>,
    lru_order: VecDeque<String>,
    in_flight: HashSet<String>,
    failed: HashSet<String>,
    target_height_px: usize,
    req_tx: Option<mpsc::Sender<(String, PathBuf, usize, egui::Context)>>,
    res_rx: Option<mpsc::Receiver<(String, usize, Option<DecodedFontPreview>)>>,
}

impl Default for FontPreviewTextureCache {
    fn default() -> Self {
        Self {
            textures: HashMap::new(),
            lru_order: VecDeque::new(),
            in_flight: HashSet::new(),
            failed: HashSet::new(),
            target_height_px: 28,
            req_tx: None,
            res_rx: None,
        }
    }
}

impl FontPreviewTextureCache {
    fn ensure_worker(&mut self) {
        if self.req_tx.is_some() {
            return;
        }
        let (req_tx, req_rx) = mpsc::channel::<(String, PathBuf, usize, egui::Context)>();
        let (res_tx, res_rx) = mpsc::channel::<(String, usize, Option<DecodedFontPreview>)>();
        std::thread::Builder::new()
            .name("alur-font-preview-wic".to_owned())
            .spawn(move || {
                while let Ok((key, path, target_h, ctx)) = req_rx.recv() {
                    let decoded = decode_font_preview_image_scaled(&path, target_h);
                    let _ = res_tx.send((key, target_h, decoded));
                    ctx.request_repaint();
                }
            })
            .ok();
        self.req_tx = Some(req_tx);
        self.res_rx = Some(res_rx);
    }

    fn sync_target_height(&mut self, ctx: &egui::Context) -> usize {
        let ppp = ctx.pixels_per_point().clamp(1.0, 4.0);
        let h = (::timeline::FONT_PICKER_ROW_HEIGHT * ppp).round().clamp(28.0, 112.0) as usize;
        if h != self.target_height_px {
            self.target_height_px = h;
            self.textures.clear();
            self.lru_order.clear();
            self.in_flight.clear();
            self.failed.clear();
        }
        h
    }

    /// Drains any finished background WIC decodes and uploads them as crisp 1:1 linear GPU textures.
    pub fn poll_uploads(&mut self, ctx: &egui::Context) {
        let cur_target_h = self.sync_target_height(ctx);
        let mut ready = Vec::new();
        if let Some(ref rx) = self.res_rx {
            while let Ok(item) = rx.try_recv() {
                ready.push(item);
            }
        }
        for (key, decoded_h, decoded) in ready {
            self.in_flight.remove(&key);
            if decoded_h != cur_target_h {
                continue;
            }
            let Some(img) = decoded else {
                self.failed.insert(key);
                continue;
            };
            let dims = [img.width, img.height];
            let color_img = egui::ColorImage::from_rgba_unmultiplied(dims, &img.rgba);
            let tex = ctx.load_texture(
                format!("ed_font_img_{key}_{cur_target_h}"),
                color_img,
                egui::TextureOptions::LINEAR,
            );
            self.textures.insert(key.clone(), (tex, dims));
            self.touch_lru(&key);
            while self.textures.len() > FONT_PREVIEW_TEXTURE_LRU_MAX {
                if let Some(oldest) = self.lru_order.pop_front() {
                    self.textures.remove(&oldest);
                } else {
                    break;
                }
            }
        }
    }

    fn touch_lru(&mut self, key: &str) {
        if let Some(pos) = self.lru_order.iter().position(|k| k == key) {
            self.lru_order.remove(pos);
        }
        self.lru_order.push_back(key.to_owned());
    }

    /// Returns cached `(TextureId, [width, height])` for `key`, or enqueues an async WIC decode
    /// from `image_path` at exact DPI-native physical row height if not yet decoded.
    pub fn get_or_request(
        &mut self,
        ctx: &egui::Context,
        key: &str,
        image_path: &str,
    ) -> Option<(egui::TextureId, [usize; 2])> {
        let target_h = self.sync_target_height(ctx);
        if image_path.is_empty() || self.failed.contains(key) {
            return None;
        }
        if let Some((tex, dims)) = self.textures.get(key) {
            let out = (tex.id(), *dims);
            self.touch_lru(key);
            return Some(out);
        }
        if !self.in_flight.contains(key) {
            self.ensure_worker();
            if let Some(ref tx) = self.req_tx {
                self.in_flight.insert(key.to_owned());
                let _ = tx.send((key.to_owned(), PathBuf::from(image_path), target_h, ctx.clone()));
            }
        }
        None
    }
}

#[cfg(target_os = "windows")]
fn decode_rgba_via_wic(path: &Path) -> Option<(u32, u32, Vec<u8>)> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    // Verified verbatim from `wincodec.h`:
    const CLSID_WIC_IMAGING_FACTORY: Guid = Guid {
        data1: 0xcaca_f262,
        data2: 0x9370,
        data3: 0x4615,
        data4: [0xa1, 0x3b, 0x9f, 0x55, 0x39, 0xda, 0x4c, 0x0a],
    };
    const IID_IWIC_IMAGING_FACTORY: Guid = Guid {
        data1: 0xec5e_c8a9,
        data2: 0xc395,
        data3: 0x4314,
        data4: [0x9c, 0x77, 0x54, 0xd7, 0xa9, 0x35, 0xff, 0x70],
    };
    const GUID_WIC_PIXEL_FORMAT_32BPP_RGBA: Guid = Guid {
        data1: 0xf5c7_ad2d,
        data2: 0x6a8d,
        data3: 0x43dd,
        data4: [0xa7, 0xa8, 0xa2, 0x99, 0x35, 0x26, 0x1a, 0xe9],
    };
    const GUID_WIC_PIXEL_FORMAT_32BPP_BGRA: Guid = Guid {
        data1: 0x6fdd_c324,
        data2: 0x4e03,
        data3: 0x4bfe,
        data4: [0xb1, 0x85, 0x3d, 0x77, 0x76, 0x8d, 0xc9, 0x0f],
    };

    const CLSCTX_INPROC_SERVER: u32 = 1;
    const GENERIC_READ: u32 = 0x8000_0000;
    const WIC_DECODE_METADATA_CACHE_ON_LOAD: u32 = 1;

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(pv_reserved: *mut c_void, dw_co_init: u32) -> i32;
        fn CoCreateInstance(
            rclsid: *const Guid,
            p_unk_outer: *mut c_void,
            dw_cls_context: u32,
            riid: *const Guid,
            ppv: *mut *mut c_void,
        ) -> i32;
    }

    #[inline]
    unsafe fn vtable_fn(obj: *mut c_void, slot: usize) -> *const c_void {
        let vt = unsafe { *(obj as *const *const *const c_void) };
        unsafe { *vt.add(slot) }
    }

    #[inline]
    unsafe fn release(obj: *mut c_void) {
        if !obj.is_null() {
            let f: extern "system" fn(*mut c_void) -> u32 =
                unsafe { std::mem::transmute(vtable_fn(obj, 2)) };
            f(obj);
        }
    }

    // Ensure COM is initialized on this worker thread (COINIT_MULTITHREADED = 0; ignore RPC_E_CHANGED_MODE).
    let _ = unsafe { CoInitializeEx(std::ptr::null_mut(), 0) };

    let mut factory: *mut c_void = std::ptr::null_mut();
    let hr = unsafe {
        CoCreateInstance(
            &CLSID_WIC_IMAGING_FACTORY,
            std::ptr::null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_IWIC_IMAGING_FACTORY,
            &mut factory,
        )
    };
    if hr < 0 || factory.is_null() {
        return None;
    }

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut decoder: *mut c_void = std::ptr::null_mut();
    let mut frame: *mut c_void = std::ptr::null_mut();
    let mut converter: *mut c_void = std::ptr::null_mut();
    let mut out: Option<(u32, u32, Vec<u8>)> = None;

    // IWICImagingFactory::CreateDecoderFromFilename (slot 3)
    let create_dec: extern "system" fn(
        *mut c_void,
        *const u16,
        *const Guid,
        u32,
        u32,
        *mut *mut c_void,
    ) -> i32 = unsafe { std::mem::transmute(vtable_fn(factory, 3)) };

    if create_dec(
        factory,
        wide.as_ptr(),
        std::ptr::null(),
        GENERIC_READ,
        WIC_DECODE_METADATA_CACHE_ON_LOAD,
        &mut decoder,
    ) >= 0
        && !decoder.is_null()
    {
        // IWICBitmapDecoder::GetFrame (slot 13)
        let get_frame: extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32 =
            unsafe { std::mem::transmute(vtable_fn(decoder, 13)) };
        if get_frame(decoder, 0, &mut frame) >= 0 && !frame.is_null() {
            // IWICImagingFactory::CreateFormatConverter (slot 10)
            let create_conv: extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 =
                unsafe { std::mem::transmute(vtable_fn(factory, 10)) };
            if create_conv(factory, &mut converter) >= 0 && !converter.is_null() {
                // IWICFormatConverter::Initialize (slot 8)
                let init_conv: extern "system" fn(
                    *mut c_void,
                    *mut c_void,
                    *const Guid,
                    u32,
                    *mut c_void,
                    f64,
                    u32,
                ) -> i32 = unsafe { std::mem::transmute(vtable_fn(converter, 8)) };

                let (ok, is_bgra) = if init_conv(
                    converter,
                    frame,
                    &GUID_WIC_PIXEL_FORMAT_32BPP_RGBA,
                    0,
                    std::ptr::null_mut(),
                    0.0,
                    0,
                ) >= 0
                {
                    (true, false)
                } else if init_conv(
                    converter,
                    frame,
                    &GUID_WIC_PIXEL_FORMAT_32BPP_BGRA,
                    0,
                    std::ptr::null_mut(),
                    0.0,
                    0,
                ) >= 0
                {
                    (true, true)
                } else {
                    (false, false)
                };

                if ok {
                    // IWICBitmapSource::GetSize (slot 3) & CopyPixels (slot 7)
                    let get_size: extern "system" fn(*mut c_void, *mut u32, *mut u32) -> i32 =
                        unsafe { std::mem::transmute(vtable_fn(converter, 3)) };
                    let copy_pixels: extern "system" fn(
                        *mut c_void,
                        *const c_void,
                        u32,
                        u32,
                        *mut u8,
                    ) -> i32 = unsafe { std::mem::transmute(vtable_fn(converter, 7)) };
                    let mut w = 0u32;
                    let mut h = 0u32;
                    if get_size(converter, &mut w, &mut h) >= 0
                        && w > 0
                        && h > 0
                        && w <= 4096
                        && h <= 4096
                    {
                        let stride = w * 4;
                        let buf_len = (stride as usize) * (h as usize);
                        let mut buf = vec![0u8; buf_len];
                        if copy_pixels(
                            converter,
                            std::ptr::null(),
                            stride,
                            buf_len as u32,
                            buf.as_mut_ptr(),
                        ) >= 0
                        {
                            if is_bgra {
                                for px in buf.chunks_exact_mut(4) {
                                    px.swap(0, 2);
                                }
                            }
                            out = Some((w, h, buf));
                        }
                    }
                }
            }
        }
    }

    unsafe {
        release(converter);
        release(frame);
        release(decoder);
        release(factory);
    }
    out
}

#[cfg(target_os = "windows")]
fn decode_rgba_frames_via_wic(path: &Path, max_frames: usize) -> Option<Vec<(u32, u32, Vec<u8>)>> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

    #[repr(C)]
    struct Guid {
        d1: u32,
        d2: u16,
        d3: u16,
        d4: [u8; 8],
    }

    const CLSID_WIC_IMAGING_FACTORY: Guid = Guid {
        d1: 0xCACAF262,
        d2: 0x9370,
        d3: 0x4615,
        d4: [0xA1, 0x3B, 0x9F, 0x55, 0x39, 0xDA, 0x4C, 0x0A],
    };
    const IID_IWIC_IMAGING_FACTORY: Guid = Guid {
        d1: 0xEC5EC8A9,
        d2: 0xC395,
        d3: 0x4314,
        d4: [0x9C, 0x77, 0x54, 0xD7, 0xA9, 0x35, 0xFF, 0x70],
    };
    const GUID_WIC_PIXEL_FORMAT_32BPP_RGBA: Guid = Guid {
        d1: 0xF5C7AD2D,
        d2: 0x6A8D,
        d3: 0x43DD,
        d4: [0xA7, 0xA8, 0xA2, 0x99, 0x35, 0x26, 0x1A, 0xE9],
    };
    const GUID_WIC_PIXEL_FORMAT_32BPP_BGRA: Guid = Guid {
        d1: 0x6FDDC324,
        d2: 0x4E03,
        d3: 0x4BFE,
        d4: [0xB1, 0x85, 0x3D, 0x77, 0x76, 0x8D, 0xC9, 0x0F],
    };
    const CLSCTX_INPROC_SERVER: u32 = 1;
    const GENERIC_READ: u32 = 0x8000_0000;
    const WIC_DECODE_METADATA_CACHE_ON_LOAD: u32 = 1;

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(pv_reserved: *mut c_void, dw_co_init: u32) -> i32;
        fn CoCreateInstance(
            rclsid: *const Guid,
            p_unk_outer: *mut c_void,
            dw_cls_context: u32,
            riid: *const Guid,
            ppv: *mut *mut c_void,
        ) -> i32;
    }

    #[inline]
    unsafe fn vtable_fn(obj: *mut c_void, slot: usize) -> *const c_void {
        let vt = unsafe { *(obj as *const *const *const c_void) };
        unsafe { *vt.add(slot) }
    }

    #[inline]
    unsafe fn release(obj: *mut c_void) {
        if !obj.is_null() {
            let f: extern "system" fn(*mut c_void) -> u32 =
                unsafe { std::mem::transmute(vtable_fn(obj, 2)) };
            f(obj);
        }
    }

    let _ = unsafe { CoInitializeEx(std::ptr::null_mut(), 0) };
    let mut factory: *mut c_void = std::ptr::null_mut();
    let hr = unsafe {
        CoCreateInstance(
            &CLSID_WIC_IMAGING_FACTORY,
            std::ptr::null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_IWIC_IMAGING_FACTORY,
            &mut factory,
        )
    };
    if hr < 0 || factory.is_null() {
        return None;
    }

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut decoder: *mut c_void = std::ptr::null_mut();
    let mut frames_out: Vec<(u32, u32, Vec<u8>)> = Vec::new();

    // IWICImagingFactory::CreateDecoderFromFilename (slot 3)
    let create_dec: extern "system" fn(
        *mut c_void,
        *const u16,
        *const Guid,
        u32,
        u32,
        *mut *mut c_void,
    ) -> i32 = unsafe { std::mem::transmute(vtable_fn(factory, 3)) };

    if create_dec(
        factory,
        wide.as_ptr(),
        std::ptr::null(),
        GENERIC_READ,
        WIC_DECODE_METADATA_CACHE_ON_LOAD,
        &mut decoder,
    ) >= 0
        && !decoder.is_null()
    {
        // IWICBitmapDecoder::GetFrameCount (slot 12) & GetFrame (slot 13)
        let get_cnt: extern "system" fn(*mut c_void, *mut u32) -> i32 =
            unsafe { std::mem::transmute(vtable_fn(decoder, 12)) };
        let get_frame: extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32 =
            unsafe { std::mem::transmute(vtable_fn(decoder, 13)) };
        let create_conv: extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 =
            unsafe { std::mem::transmute(vtable_fn(factory, 10)) };

        let mut total_count = 0u32;
        if get_cnt(decoder, &mut total_count) >= 0 && total_count > 0 {
            let take = (total_count as usize).min(max_frames.max(1));
            for idx in 0..take {
                let mut frame: *mut c_void = std::ptr::null_mut();
                let mut converter: *mut c_void = std::ptr::null_mut();
                if get_frame(decoder, idx as u32, &mut frame) >= 0
                    && !frame.is_null()
                    && create_conv(factory, &mut converter) >= 0
                    && !converter.is_null()
                {
                    let init_conv: extern "system" fn(
                        *mut c_void,
                        *mut c_void,
                        *const Guid,
                        u32,
                        *mut c_void,
                        f64,
                        u32,
                    ) -> i32 = unsafe { std::mem::transmute(vtable_fn(converter, 8)) };
                    let (ok, is_bgra) = if init_conv(
                        converter,
                        frame,
                        &GUID_WIC_PIXEL_FORMAT_32BPP_RGBA,
                        0,
                        std::ptr::null_mut(),
                        0.0,
                        0,
                    ) >= 0
                    {
                        (true, false)
                    } else if init_conv(
                        converter,
                        frame,
                        &GUID_WIC_PIXEL_FORMAT_32BPP_BGRA,
                        0,
                        std::ptr::null_mut(),
                        0.0,
                        0,
                    ) >= 0
                    {
                        (true, true)
                    } else {
                        (false, false)
                    };
                    if ok {
                        let get_size: extern "system" fn(*mut c_void, *mut u32, *mut u32) -> i32 =
                            unsafe { std::mem::transmute(vtable_fn(converter, 3)) };
                        let copy_pixels: extern "system" fn(
                            *mut c_void,
                            *const c_void,
                            u32,
                            u32,
                            *mut u8,
                        ) -> i32 = unsafe { std::mem::transmute(vtable_fn(converter, 7)) };
                        let mut w = 0u32;
                        let mut h = 0u32;
                        if get_size(converter, &mut w, &mut h) >= 0
                            && w > 0
                            && h > 0
                            && w <= 4096
                            && h <= 4096
                        {
                            let stride = w * 4;
                            let buf_len = (stride as usize) * (h as usize);
                            let mut buf = vec![0u8; buf_len];
                            if copy_pixels(
                                converter,
                                std::ptr::null(),
                                stride,
                                buf_len as u32,
                                buf.as_mut_ptr(),
                            ) >= 0
                            {
                                if is_bgra {
                                    for px in buf.chunks_exact_mut(4) {
                                        px.swap(0, 2);
                                    }
                                }
                                frames_out.push((w, h, buf));
                            }
                        }
                    }
                }
                unsafe {
                    release(converter);
                    release(frame);
                }
            }
        }
    }

    unsafe {
        release(decoder);
        release(factory);
    }
    (!frames_out.is_empty()).then_some(frames_out)
}

#[cfg(not(target_os = "windows"))]
fn decode_rgba_frames_via_wic(_path: &Path, _max_frames: usize) -> Option<Vec<(u32, u32, Vec<u8>)>> {
    None
}

#[cfg(not(target_os = "windows"))]
fn decode_rgba_via_wic(_path: &Path) -> Option<(u32, u32, Vec<u8>)> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trim_horizontal_alpha_margins_crops_empty_edges_cleanly() {
        let (w, h) = (20usize, 4usize);
        let mut rgba = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 6..12 {
                let p = (y * w + x) * 4;
                rgba[p] = 255;
                rgba[p + 1] = 255;
                rgba[p + 2] = 255;
                rgba[p + 3] = 255;
            }
        }
        let trimmed = trim_horizontal_alpha_margins(w, h, &rgba);
        // Active cols 6..=11 padded by 2px on each side -> 4..=13 (width 10).
        assert_eq!(trimmed.width, 10);
        assert_eq!(trimmed.height, 4);
        assert_eq!(trimmed.rgba.len(), 10 * 4 * 4);
    }

    #[test]
    fn area_resampler_preserves_thin_strokes_and_capcut_3to1_aspect() {
        // Simulate a 321×108 CapCut fontImage containing a continuous 2px-wide horizontal white bar
        // across the center (typical thin serif hairline). Naive downscaling drops it; area resampling preserves it.
        let (sw, sh) = (321usize, 108usize);
        let mut rgba = vec![0u8; sw * sh * 4];
        for y in 52..54 {
            for x in 60..260 {
                let p = (y * sw + x) * 4;
                rgba[p] = 255;
                rgba[p + 1] = 255;
                rgba[p + 2] = 255;
                rgba[p + 3] = 255;
            }
        }
        let dst = resample_rgba_area_premul(sw, sh, &rgba, 83, 28);
        assert_eq!(dst.width, 83);
        assert_eq!(dst.height, 28);
        // Every column across the middle of the bar must retain smooth non-zero anti-aliased alpha!
        for dx in 20..62 {
            let max_col_a = (0..28)
                .map(|dy| dst.rgba[(dy * 83 + dx) * 4 + 3])
                .max()
                .unwrap_or(0);
            assert!(
                max_col_a >= 80,
                "Thin stroke broken at col {dx} (max_alpha={max_col_a})"
            );
        }
    }

    #[test]
    fn wic_decodes_real_capcut_png_and_webp_fontimages_when_present() {
        let Ok(local) = std::env::var("LOCALAPPDATA") else {
            return;
        };
        let fimg_dir = PathBuf::from(local)
            .join("CapCut")
            .join("User Data")
            .join("Cache")
            .join("fontImage");
        if !fimg_dir.is_dir() {
            return;
        }
        let mut tested_png = false;
        let mut tested_webp = false;
        if let Ok(rd) = std::fs::read_dir(&fimg_dir) {
            for ent in rd.flatten() {
                let p = ent.path();
                let Ok(hdr) = std::fs::read(&p) else {
                    continue;
                };
                if !tested_png && hdr.starts_with(b"\x89PNG") {
                    let dec = decode_font_preview_image(&p).expect("WIC PNG decode must succeed");
                    assert!(dec.width > 10 && dec.height > 10);
                    assert!(dec.rgba.chunks_exact(4).any(|px| px[3] > 200));
                    tested_png = true;
                } else if !tested_webp && hdr.starts_with(b"RIFF") && hdr.len() > 12 && &hdr[8..12] == b"WEBP" {
                    let dec = decode_font_preview_image(&p).expect("WIC WebP decode must succeed");
                    assert!(dec.width > 10 && dec.height > 10);
                    assert!(dec.rgba.chunks_exact(4).any(|px| px[3] > 200));
                    tested_webp = true;
                }
                if tested_png && tested_webp {
                    break;
                }
            }
        }
        assert!(tested_png, "must decode at least one real CapCut PNG fontImage");
        assert!(tested_webp, "must decode at least one real CapCut WebP fontImage");
    }
}
