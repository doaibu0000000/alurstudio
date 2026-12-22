//! Native Windows file picker ("Select a media resource") + CapCut-style realtime 2-stage
//! media import (`<5ms` pure-Rust MP4 header + Win32 Shell cached thumbnail, followed by parallel
//! background raw-RGBA keyframe, filmstrip, and PCM audio waveform enrichment).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;

use audio::extract_audio_waveform_peaks;
use capcut_core::editor::MediaAssetKind;
use eframe::egui;
use media::{
    RgbaFrame, decode_video_filmstrip, decode_video_frame_fast, dedup_import_batch_paths,
    extract_shell_thumbnail, hidden_command, parse_mp4_header, probe_with_ffprobe,
};
pub use media::local_time_hms;

#[inline]
fn rgba_to_color_image(frame: RgbaFrame) -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied(frame.dimensions(), &frame.rgba)
}

static NEXT_IMPORT_JOB_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_IMPORT_BATCH_ID: AtomicU64 = AtomicU64::new(1);
static OPEN_DIALOG_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Instant registration payload emitted milliseconds after clicking `Open` or dropping files.
pub struct InstantMediaFile {
    pub batch_id: u64,
    pub batch_total: usize,
    pub job_id: u64,
    pub path: String,
    pub file_name: String,
    pub kind: MediaAssetKind,
    pub duration_secs: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f32,
    pub preview_image: Option<egui::ColorImage>,
    pub saved_hms: String,
}

/// Realtime staged import events streamed from background workers into the Editor UI.
pub enum MediaImportEvent {
    /// Stage 1 (`<5ms`): Card appears immediately in Media bin + Player previews right away.
    Added(InstantMediaFile),
    /// Duplicate path already present in the Media bin (`VECreator.dll` `0x182d80ae0..0x182d80e6e`):
    /// skips duplicate card creation and background decoding while refreshing selection & Auto saved.
    AlreadyImported {
        batch_id: u64,
        batch_total: usize,
        path: String,
        saved_hms: String,
    },
    /// Stage 2a: Exact `ffprobe` metadata refinement (non-MP4 containers or missing fields).
    Metadata {
        job_id: u64,
        duration_secs: f64,
        width: u32,
        height: u32,
        fps: f32,
    },
    /// Stage 2b (`~50ms`): Native-resolution keyframe 0 upgrade for razor-sharp card & Player still.
    PreviewFrame {
        job_id: u64,
        image: egui::ColorImage,
    },
    /// Stage 2c (parallel background): 8-tile filmstrip for Timeline clip rendering.
    Filmstrip {
        job_id: u64,
        image: egui::ColorImage,
    },
    /// Stage 2d (parallel background): 96-bucket mono PCM waveform peaks for Timeline clips.
    Waveform {
        job_id: u64,
        peaks: Vec<f32>,
    },
}

/// Opens the native Windows `"Select a media resource"` file dialog on a background thread and
/// streams selected files into `tx` in realtime (Stage 1 `<5ms`, Stage 2 parallel background),
/// deduplicating any paths already listed in `existing_path_keys` (`VECreator.dll` `0x182d80ae0`).
pub fn open_media_file_dialog_async(
    tx: mpsc::Sender<MediaImportEvent>,
    ctx: egui::Context,
    existing_path_keys: Vec<String>,
) {
    if OPEN_DIALOG_ACTIVE.swap(true, Ordering::SeqCst) {
        return;
    }
    #[cfg(target_os = "windows")]
    let owner_hwnd = current_active_hwnd();

    std::thread::spawn(move || {
        #[cfg(target_os = "windows")]
        let paths = pick_media_files_win32(owner_hwnd);
        #[cfg(not(target_os = "windows"))]
        let paths: Vec<PathBuf> = Vec::new();
        OPEN_DIALOG_ACTIVE.store(false, Ordering::SeqCst);

        if !paths.is_empty() {
            ingest_media_paths_staged(paths, existing_path_keys, tx, ctx);
        }
    });
}

/// Opens the native Windows `"Select a timeline resource"` file picker for XML, FCPXML, and AAF
/// files (`SubDraftGridView2.qml` `timelineMode: true`) on a background thread.
pub fn open_timeline_file_dialog_async(tx: mpsc::Sender<Vec<PathBuf>>, ctx: egui::Context) {
    if OPEN_DIALOG_ACTIVE.swap(true, Ordering::SeqCst) {
        return;
    }
    #[cfg(target_os = "windows")]
    let owner_hwnd = current_active_hwnd();

    std::thread::spawn(move || {
        #[cfg(target_os = "windows")]
        let paths = pick_files_win32_with_filter(
            owner_hwnd,
            "Select a timeline resource\0",
            "Timeline files (*.xml;*.fcpxml;*.aaf)\0*.xml;*.fcpxml;*.aaf\0All files (*.*)\0*.*\0\0",
        );
        #[cfg(not(target_os = "windows"))]
        let paths: Vec<PathBuf> = Vec::new();
        OPEN_DIALOG_ACTIVE.store(false, Ordering::SeqCst);

        if !paths.is_empty() {
            let _ = tx.send(paths);
            ctx.request_repaint();
        }
    });
}

/// Opens a native Windows file picker for importing external subproject / compound clip files
/// (`LocalDraftSelectDialog` browse fallback) on a background thread.
pub fn open_subproject_file_dialog_async(tx: mpsc::Sender<Vec<PathBuf>>, ctx: egui::Context) {
    if OPEN_DIALOG_ACTIVE.swap(true, Ordering::SeqCst) {
        return;
    }
    #[cfg(target_os = "windows")]
    let owner_hwnd = current_active_hwnd();

    std::thread::spawn(move || {
        #[cfg(target_os = "windows")]
        let paths = pick_files_win32_with_filter(
            owner_hwnd,
            "Select a subproject\0",
            "Project & compound files (*.alur;*.json;*.mp4;*.mov;*.mkv;*.webm)\0*.alur;*.json;*.mp4;*.mov;*.mkv;*.webm\0All files (*.*)\0*.*\0\0",
        );
        #[cfg(not(target_os = "windows"))]
        let paths: Vec<PathBuf> = Vec::new();
        OPEN_DIALOG_ACTIVE.store(false, Ordering::SeqCst);

        if !paths.is_empty() {
            let _ = tx.send(paths);
            ctx.request_repaint();
        }
    });
}

/// Returns `true` when `path` has a direct audio file extension (`Audio > Import` fast path).
#[must_use]
pub fn is_direct_audio_path(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "mp3" | "wav" | "aac" | "m4a" | "flac" | "ogg" | "oga" | "opus" | "wma"
    )
}

/// Returns `true` when `path` is a video container from which FFmpeg can extract an audio track
/// (`CreateAudioExtractImporterImpl` / `LocalAudioLibraryViewModel::checkSuffix`).
#[must_use]
pub fn is_extractable_video_path(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "mp4" | "mov" | "avi" | "mkv" | "webm" | "m4v" | "wmv" | "flv" | "f4v" | "mpg" | "mpeg"
            | "ts" | "mts" | "m2ts" | "3gp" | "asf" | "vob" | "ogv"
    )
}

/// Returns `true` when `path` is accepted by CapCut's `Audio > Import` (`Extract audio`) drop zone
/// or file picker (either a video to extract audio from, or a direct audio file).
#[must_use]
pub fn is_extractable_video_or_audio_path(path: &Path) -> bool {
    is_extractable_video_path(path) || is_direct_audio_path(path)
}

/// Opens the native Windows file picker for CapCut 10.0 `Audio > Import` (`Extract audio from video`,
/// `LocalAudioLibraryViewModel::importButtonClicked` / `CreateAudioExtractImporterImpl`).
/// Sends selected file paths back on `tx` without forcing a tab switch back to `Media`.
pub fn open_audio_extract_file_dialog_async(tx: mpsc::Sender<Vec<PathBuf>>, ctx: egui::Context) {
    if OPEN_DIALOG_ACTIVE.swap(true, Ordering::SeqCst) {
        return;
    }
    #[cfg(target_os = "windows")]
    let owner_hwnd = current_active_hwnd();

    std::thread::spawn(move || {
        #[cfg(target_os = "windows")]
        let paths = pick_files_win32_with_filter(
            owner_hwnd,
            "Select a video or audio file\0",
            "Video & Audio files (*.mp4;*.mov;*.avi;*.mkv;*.webm;*.m4v;*.wmv;*.flv;*.mpg;*.mpeg;*.ts;*.3gp;*.mp3;*.wav;*.aac;*.m4a;*.flac;*.ogg)\0*.mp4;*.mov;*.avi;*.mkv;*.webm;*.m4v;*.wmv;*.flv;*.mpg;*.mpeg;*.ts;*.3gp;*.mp3;*.wav;*.aac;*.m4a;*.flac;*.ogg\0Video files (*.mp4;*.mov;*.avi;*.mkv;*.webm;*.m4v;*.wmv;*.flv;*.mpg;*.mpeg;*.ts;*.3gp)\0*.mp4;*.mov;*.avi;*.mkv;*.webm;*.m4v;*.wmv;*.flv;*.mpg;*.mpeg;*.ts;*.3gp\0Audio files (*.mp3;*.wav;*.aac;*.m4a;*.flac;*.ogg)\0*.mp3;*.wav;*.aac;*.m4a;*.flac;*.ogg\0All files (*.*)\0*.*\0\0",
        );
        #[cfg(not(target_os = "windows"))]
        let paths: Vec<PathBuf> = Vec::new();
        OPEN_DIALOG_ACTIVE.store(false, Ordering::SeqCst);

        if !paths.is_empty() {
            let _ = tx.send(paths);
            ctx.request_repaint();
        }
    });
}

/// Streams dropped/pre-selected file paths into `tx` in realtime (Stage 1 `<5ms`, Stage 2 parallel),
/// skipping decode work for paths already listed in `existing_path_keys`.
pub fn load_media_paths_async(
    paths: Vec<PathBuf>,
    existing_path_keys: Vec<String>,
    tx: mpsc::Sender<MediaImportEvent>,
    ctx: egui::Context,
) {
    if paths.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        ingest_media_paths_staged(paths, existing_path_keys, tx, ctx);
    });
}

fn ingest_media_paths_staged(
    paths: Vec<PathBuf>,
    existing_path_keys: Vec<String>,
    tx: mpsc::Sender<MediaImportEvent>,
    ctx: egui::Context,
) {
    let deduped = dedup_import_batch_paths(paths, &existing_path_keys);
    if deduped.is_empty() {
        return;
    }
    let batch_id = NEXT_IMPORT_BATCH_ID.fetch_add(1, Ordering::Relaxed);
    let batch_total = deduped.len();
    let saved_hms = local_time_hms();
    let mut jobs: Vec<(u64, PathBuf, MediaAssetKind, f64, u32, u32, bool)> =
        Vec::with_capacity(deduped.len());

    // Stage 1: instant pure-Rust header + Win32 Shell cached thumbnail (`<5ms` per file).
    for (path, path_str, already_exists) in deduped {
        if already_exists {
            let _ = tx.send(MediaImportEvent::AlreadyImported {
                batch_id,
                batch_total,
                path: path_str,
                saved_hms: saved_hms.clone(),
            });
            ctx.request_repaint();
            continue;
        }
        let job_id = NEXT_IMPORT_JOB_ID.fetch_add(1, Ordering::Relaxed);
        let file_name = path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| path_str.clone());
        let ext = path
            .extension()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let kind = MediaAssetKind::from_extension(&ext);

        let mut duration_secs = if kind == MediaAssetKind::Photo { 5.0 } else { 0.0 };
        let mut width = 0_u32;
        let mut height = 0_u32;
        let mut fps = 30.0_f32;
        if matches!(kind, MediaAssetKind::Video | MediaAssetKind::Audio)
            && matches!(
                ext.to_ascii_lowercase().as_str(),
                "mp4" | "mov" | "m4v" | "m4a" | "3gp"
            )
        {
            if let Some((d, w, h, f)) = parse_mp4_header(&path) {
                duration_secs = d;
                width = w;
                height = h;
                fps = f;
            }
        }

        let preview_image = match kind {
            MediaAssetKind::Video => extract_shell_thumbnail(&path, true).map(rgba_to_color_image),
            MediaAssetKind::Photo => {
                if ext.eq_ignore_ascii_case("png") {
                    std::fs::read(&path)
                        .ok()
                        .and_then(|raw| decode_png_to_color_image(&raw))
                } else {
                    extract_shell_thumbnail(&path, true).map(rgba_to_color_image)
                }
            }
            MediaAssetKind::Audio => None,
        };

        let mut thumb_needs_upgrade = preview_image.is_none();
        if let Some(ref img) = preview_image {
            let [tw, th] = img.resolution();
            if width == 0 || height == 0 {
                width = tw as u32;
                height = th as u32;
            }
            let min_hi = if kind == MediaAssetKind::Photo { 720 } else { 480 };
            if tw.max(th) < min_hi {
                thumb_needs_upgrade = true;
            }
        }
        if !fps.is_finite() || fps < 1.0 {
            fps = 30.0;
        }

        let _ = tx.send(MediaImportEvent::Added(InstantMediaFile {
            batch_id,
            batch_total,
            job_id,
            path: path_str,
            file_name,
            kind,
            duration_secs,
            width,
            height,
            fps,
            preview_image,
            saved_hms: saved_hms.clone(),
        }));
        ctx.request_repaint();

        jobs.push((job_id, path, kind, duration_secs, width, height, thumb_needs_upgrade));
    }

    // Stage 2: parallel background metadata refinement, crisp frame 0, filmstrip, and waveform.
    for (job_id, path, kind, init_dur, init_w, init_h, thumb_needs_upgrade) in jobs {
        // Worker A: metadata probe (only if Stage 1 lacked exact info) + crisp native preview frame + filmstrip.
        {
            let tx_a = tx.clone();
            let ctx_a = ctx.clone();
            let path_a = path.clone();
            std::thread::spawn(move || {
                let mut dur = init_dur;
                let mut w = init_w;
                let mut h = init_h;
                let needs_probe = match kind {
                    MediaAssetKind::Video => dur <= 0.0 || w == 0 || h == 0,
                    MediaAssetKind::Audio => dur <= 0.0,
                    MediaAssetKind::Photo => false,
                };
                if needs_probe {
                    let (pd, pw, ph, pfps) = probe_with_ffprobe(&path_a);
                    if pd > 0.0 {
                        dur = pd;
                    }
                    if pw > 0 && ph > 0 {
                        w = pw;
                        h = ph;
                    }
                    let final_dur = if kind == MediaAssetKind::Video && dur <= 0.0 {
                        5.0
                    } else {
                        dur
                    };
                    let final_fps = if pfps.is_finite() && pfps >= 1.0 { pfps } else { 30.0 };
                    let _ = tx_a.send(MediaImportEvent::Metadata {
                        job_id,
                        duration_secs: final_dur,
                        width: w,
                        height: h,
                        fps: final_fps,
                    });
                    ctx_a.request_repaint();
                }

                if thumb_needs_upgrade {
                    let upgraded = match kind {
                        MediaAssetKind::Video => decode_video_frame_fast(&path_a, w, h).map(rgba_to_color_image),
                        MediaAssetKind::Photo => decode_photo_image(&path_a),
                        MediaAssetKind::Audio => None,
                    };
                    if let Some(img) = upgraded {
                        if kind == MediaAssetKind::Photo && (w == 0 || h == 0) {
                            let [iw, ih] = img.resolution();
                            let _ = tx_a.send(MediaImportEvent::Metadata {
                                job_id,
                                duration_secs: 5.0,
                                width: iw as u32,
                                height: ih as u32,
                                fps: 30.0,
                            });
                        }
                        let _ = tx_a.send(MediaImportEvent::PreviewFrame { job_id, image: img });
                        ctx_a.request_repaint();
                    }
                }

                if kind == MediaAssetKind::Video {
                    let film_dur = if dur > 0.0 { dur } else { 5.0 };
                    if let Some(strip) = decode_video_filmstrip(&path_a, film_dur).map(rgba_to_color_image) {
                        let _ = tx_a.send(MediaImportEvent::Filmstrip { job_id, image: strip });
                        ctx_a.request_repaint();
                    }
                }
            });
        }

        // Worker B: parallel audio waveform extraction for Timeline clips.
        if matches!(kind, MediaAssetKind::Video | MediaAssetKind::Audio) {
            let tx_b = tx.clone();
            let ctx_b = ctx.clone();
            let path_b = path;
            std::thread::spawn(move || {
                let peaks = extract_audio_waveform_peaks(&path_b);
                if !peaks.is_empty() {
                    let _ = tx_b.send(MediaImportEvent::Waveform { job_id, peaks });
                    ctx_b.request_repaint();
                }
            });
        }
    }
}


#[cfg(target_os = "windows")]
fn current_active_hwnd() -> isize {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetActiveWindow() -> isize;
    }
    // SAFETY: `GetActiveWindow` takes no arguments and returns a handle or 0.
    unsafe { GetActiveWindow() }
}

#[cfg(target_os = "windows")]
fn pick_media_files_win32(owner_hwnd: isize) -> Vec<PathBuf> {
    pick_files_win32_with_filter(
        owner_hwnd,
        "Select a media resource\0",
        "Media files (*.mpg;*.f4v;*.mov;*.mp4;*.mkv;*.avi;*.webm;*.wmv;*.m4v;*.jpg;*.jpeg;*.png;*.webp;*.bmp;*.mp3;*.wav;*.aac;*.flac;*.m4a)\0*.mpg;*.f4v;*.mov;*.mp4;*.mkv;*.avi;*.webm;*.wmv;*.m4v;*.jpg;*.jpeg;*.png;*.webp;*.bmp;*.mp3;*.wav;*.aac;*.flac;*.m4a\0All files (*.*)\0*.*\0\0",
    )
}

#[cfg(target_os = "windows")]
fn pick_files_win32_with_filter(
    owner_hwnd: isize,
    title_nul: &str,
    filter_double_nul: &str,
) -> Vec<PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    #[repr(C)]
    struct OpenFileNameW {
        struct_size: u32,
        hwnd_owner: isize,
        h_instance: isize,
        lpstr_filter: *const u16,
        lpstr_custom_filter: *mut u16,
        n_max_cust_filter: u32,
        n_filter_index: u32,
        lpstr_file: *mut u16,
        n_max_file: u32,
        lpstr_file_title: *mut u16,
        n_max_file_title: u32,
        lpstr_initial_dir: *const u16,
        lpstr_title: *const u16,
        flags: u32,
        n_file_offset: u16,
        n_file_extension: u16,
        lpstr_def_ext: *const u16,
        l_cust_data: isize,
        lpfn_hook: isize,
        lp_template_name: *const u16,
        pv_reserved: *mut core::ffi::c_void,
        dw_reserved: u32,
        flags_ex: u32,
    }

    #[link(name = "comdlg32")]
    unsafe extern "system" {
        fn GetOpenFileNameW(lpofn: *mut OpenFileNameW) -> i32;
    }

    const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
    const OFN_ALLOWMULTISELECT: u32 = 0x0000_0200;
    const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
    const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
    const OFN_EXPLORER: u32 = 0x0008_0000;

    let filter: Vec<u16> = filter_double_nul.encode_utf16().collect();
    let title: Vec<u16> = title_nul.encode_utf16().collect();
    let mut file_buf = vec![0u16; 32_768];

    let mut ofn = OpenFileNameW {
        struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
        hwnd_owner: owner_hwnd,
        h_instance: 0,
        lpstr_filter: filter.as_ptr(),
        lpstr_custom_filter: std::ptr::null_mut(),
        n_max_cust_filter: 0,
        n_filter_index: 1,
        lpstr_file: file_buf.as_mut_ptr(),
        n_max_file: file_buf.len() as u32,
        lpstr_file_title: std::ptr::null_mut(),
        n_max_file_title: 0,
        lpstr_initial_dir: std::ptr::null(),
        lpstr_title: title.as_ptr(),
        flags: OFN_EXPLORER
            | OFN_ALLOWMULTISELECT
            | OFN_FILEMUSTEXIST
            | OFN_PATHMUSTEXIST
            | OFN_NOCHANGEDIR,
        n_file_offset: 0,
        n_file_extension: 0,
        lpstr_def_ext: std::ptr::null(),
        l_cust_data: 0,
        lpfn_hook: 0,
        lp_template_name: std::ptr::null(),
        pv_reserved: std::ptr::null_mut(),
        dw_reserved: 0,
        flags_ex: 0,
    };

    // SAFETY: All pointers in `ofn` reference valid, NUL-terminated UTF-16 buffers that outlive the call.
    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if ok == 0 {
        return Vec::new();
    }

    // Parse single-selection (`path\0\0`) vs multi-selection (`dir\0file1\0file2\0\0`).
    let mut parts: Vec<OsString> = Vec::new();
    let mut start = 0;
    while start < file_buf.len() {
        let end = file_buf[start..]
            .iter()
            .position(|&c| c == 0)
            .map_or(file_buf.len(), |i| start + i);
        if end == start {
            break;
        }
        parts.push(OsString::from_wide(&file_buf[start..end]));
        start = end + 1;
    }
    if parts.is_empty() {
        return Vec::new();
    }
    if parts.len() == 1 {
        return vec![PathBuf::from(&parts[0])];
    }
    let dir = PathBuf::from(&parts[0]);
    parts[1..].iter().map(|name| dir.join(name)).collect()
}


fn decode_png_to_color_image(bytes: &[u8]) -> Option<egui::ColorImage> {
    let icon = eframe::icon_data::from_png_bytes(bytes).ok()?;
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [icon.width as usize, icon.height as usize],
        &icon.rgba,
    ))
}

/// Computes an even-aligned preview size bounded by `max_edge` while preserving aspect ratio.

fn decode_photo_image(path: &Path) -> Option<egui::ColorImage> {
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
    {
        if let Ok(raw) = std::fs::read(path) {
            if let Some(img) = decode_png_to_color_image(&raw) {
                return Some(img);
            }
        }
    }
    let out = hidden_command("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(path)
        .args([
            "-frames:v",
            "1",
            "-vf",
            "scale='min(1440,iw)':'min(1440,ih)':force_original_aspect_ratio=decrease:flags=lanczos+accurate_rnd+full_chroma_int",
            "-f",
            "image2pipe",
            "-vcodec",
            "png",
            "-",
        ])
        .output()
        .ok()?;
    if out.status.success() && !out.stdout.is_empty() {
        return decode_png_to_color_image(&out.stdout);
    }
    None
}

