//! Zero-dependency Windows WIC (`windowscodecs.dll` + `ole32.dll`) async PNG & WebP decoder for
//! CapCut `10.0.0.4298` `Cache/fontImage/<md5(effect_id)>.img` preview graphics.
//!
//! All GUIDs and COM vtable slot indices are verified directly from `wincodec.h`. Decoded images
//! are horizontally alpha-trimmed so every font row aligns cleanly at the left text gutter and
//! places CapCut's purple Pro diamond badge immediately right of the visible glyphs.

#![allow(dead_code)]

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use eframe::egui;
use ::timeline::FONT_PREVIEW_TEXTURE_LRU_MAX;

/// Decoded, horizontally alpha-trimmed RGBA8 `fontImage` bitmap ready for GPU upload.
#[derive(Clone, Debug)]
pub struct DecodedFontPreview {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// Decodes any PNG or WebP image file into straight RGBA8 using Windows Imaging Component (WIC),
/// then trims redundant transparent left/right padding while preserving row vertical proportions.
#[must_use]
pub fn decode_font_preview_image(path: &Path) -> Option<DecodedFontPreview> {
    let (w, h, rgba) = decode_rgba_via_wic(path)?;
    Some(trim_horizontal_alpha_margins(w as usize, h as usize, &rgba))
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
    req_tx: Option<mpsc::Sender<(String, PathBuf, egui::Context)>>,
    res_rx: Option<mpsc::Receiver<(String, Option<DecodedFontPreview>)>>,
}

impl Default for FontPreviewTextureCache {
    fn default() -> Self {
        Self {
            textures: HashMap::new(),
            lru_order: VecDeque::new(),
            in_flight: HashSet::new(),
            failed: HashSet::new(),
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
        let (req_tx, req_rx) = mpsc::channel::<(String, PathBuf, egui::Context)>();
        let (res_tx, res_rx) = mpsc::channel::<(String, Option<DecodedFontPreview>)>();
        std::thread::Builder::new()
            .name("alur-font-preview-wic".to_owned())
            .spawn(move || {
                while let Ok((key, path, ctx)) = req_rx.recv() {
                    let decoded = decode_font_preview_image(&path);
                    let _ = res_tx.send((key, decoded));
                    ctx.request_repaint();
                }
            })
            .ok();
        self.req_tx = Some(req_tx);
        self.res_rx = Some(res_rx);
    }

    /// Drains any finished background WIC decodes and uploads them as linear GPU textures.
    pub fn poll_uploads(&mut self, ctx: &egui::Context) {
        let mut ready = Vec::new();
        if let Some(ref rx) = self.res_rx {
            while let Ok(item) = rx.try_recv() {
                ready.push(item);
            }
        }
        for (key, decoded) in ready {
            self.in_flight.remove(&key);
            let Some(img) = decoded else {
                self.failed.insert(key);
                continue;
            };
            let dims = [img.width, img.height];
            let color_img = egui::ColorImage::from_rgba_unmultiplied(dims, &img.rgba);
            let tex = ctx.load_texture(
                format!("ed_font_img_{key}"),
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
    /// from `image_path` if not yet decoded.
    pub fn get_or_request(
        &mut self,
        ctx: &egui::Context,
        key: &str,
        image_path: &str,
    ) -> Option<(egui::TextureId, [usize; 2])> {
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
                let _ = tx.send((key.to_owned(), PathBuf::from(image_path), ctx.clone()));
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
