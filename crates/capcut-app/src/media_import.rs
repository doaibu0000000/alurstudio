//! Native Windows file picker ("Select a media resource") + CapCut 10.1 realtime 2-stage
//! media import:
//! - Strictly on-demand `IFileOpenDialog` on an STA thread (zero Explorer/Shell COM DLL overhead
//!   until the user clicks `Import` or presses `Ctrl+I`, followed by `CoFreeUnusedLibraries`).
//! - Exact CapCut 10.1 (`VECreator.dll` `ImportDialog::open` / `ImportDialogEventHandler` +
//!   `videoeditor.dll` `lvve::supported{Video,Audio,Image}Suffix`) dialog configuration:
//!   single `"Media files (*.mpg;*.f4v;*.mov;...)"` filter, custom `"Import folder"` button
//!   (`0x259`) via `IFileDialogCustomize` that enables iff filesystem folder(s) are selected,
//!   and recursive folder traversal matching `VECreator.dll` `0x186db3490`.
//! - `<5ms` Stage 1 pure-Rust header parsing (MP4/MOV, WAV, PNG/JPEG/BMP/WebP) + Win32 Shell
//!   cached thumbnail (parallelized across cores on multi-file batches).
//! - Bounded Stage 2 enrichment (at most `MAX_CONCURRENT_IMPORT_FFMPEG = 2` concurrent worker
//!   threads & `ffmpeg`/`ffprobe` subprocesses, prioritized Preview -> Filmstrip/Waveform ->
//!   64-tile TimelineAtlas with instant cancellation if the project closes).

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, mpsc};

use audio::extract_audio_waveform_peaks;
use capcut_core::editor::MediaAssetKind;
use eframe::egui;
use media::{
    RgbaFrame, decode_video_filmstrip, decode_video_frame_fast, decode_video_timeline_atlas,
    dedup_import_batch_paths, extract_shell_thumbnail, hidden_command, parse_image_dimensions,
    parse_mp4_header, parse_wav_header, probe_with_ffprobe,
};
pub use media::local_time_hms;

#[inline]
fn rgba_to_color_image(frame: RgbaFrame) -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied(frame.dimensions(), &frame.rgba)
}

static NEXT_IMPORT_JOB_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_IMPORT_BATCH_ID: AtomicU64 = AtomicU64::new(1);
static OTHER_DIALOG_ACTIVE: AtomicBool = AtomicBool::new(false);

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
    /// Stage 2c (parallel background): 12-tile filmstrip for Media panel & instant Timeline paint.
    Filmstrip {
        job_id: u64,
        image: egui::ColorImage,
    },
    /// Stage 2c+ (parallel background): `8×8` (`64`-tile) crisp Timeline filmstrip atlas.
    TimelineAtlas {
        job_id: u64,
        image: egui::ColorImage,
    },
    /// Stage 2d (parallel background): 2,100 Hz PCM waveform peaks for Timeline clips.
    Waveform {
        job_id: u64,
        peaks: Vec<f32>,
    },
}

/// Native media picker window title (`VECreator.dll` `ImportDialog::open`).
pub const MEDIA_DIALOG_TITLE: &str = "Select a media resource";

/// Exact CapCut 10.1 `IFileDialogCustomize` control ID for `"Import folder"`
/// (`VECreator.dll` `0x186a1b072`, `0x186ddd064`, `0x1835738da`).
pub const MEDIA_IMPORT_FOLDER_BUTTON_ID: u32 = 0x259;

/// Exact CapCut 10.1 custom button label (`VECreator.dll` `tr("import_folder")`).
pub const MEDIA_IMPORT_FOLDER_BUTTON_LABEL: &str = "Import folder";

/// Exact CapCut 10.1 supported media extensions extracted from `videoeditor.dll`
/// (`lvve::supportedVideoSuffix`, `lvve::supportedAudioSuffix`, `lvve::supportedImageSuffix`),
/// preserving the leading `mpg;f4v;mov;...` ordering shown in the native filter combo box.
pub const CAPCUT_MEDIA_EXTENSIONS: &[&str] = &[
    // Video (`0x1848599b0` + `0x1848599c8`)
    "mpg", "f4v", "mov", "mp4", "m4v", "mpeg4", "mts", "m2ts", "m2t", "ts", "mxf", "webm", "flv",
    "mkv", "avi", "rmvb", "wmv", "mpeg", "m2v", "vob",
    // Audio (`0x1848599e0` + `0x1848599f8` + `0x184859a10` + `0x184859a28`)
    "wma", "aac", "m4a", "mp3", "wav", "flac", "ac3", "opus", "spx", "ogg", "aif", "aiff", "aifc",
    // Image (`0x184859a40` + `0x184859a58` + `0x184859a70` + `0x184859a88` + `0x184859aa0`)
    "jpg", "png", "jpeg", "gif", "heif", "heic", "hif", "webp", "bmp", "tif", "tiff", "cr2", "cr3",
    "arw", "ico", "psd", "raf", "nef", "rw2", "dng", "jfif", "avif", "jxl",
];

/// Exact CapCut 10.1 `"Media files (...)"` filter spec (`VECreator.dll` `0x1869dccf0` + `0x186af7f72`).
pub const MEDIA_DIALOG_FILTER_SPEC: &str = "*.mpg;*.f4v;*.mov;*.mp4;*.m4v;*.mpeg4;*.mts;*.m2ts;*.m2t;*.ts;*.mxf;*.webm;*.flv;*.mkv;*.avi;*.rmvb;*.wmv;*.mpeg;*.m2v;*.vob;*.wma;*.aac;*.m4a;*.mp3;*.wav;*.flac;*.ac3;*.opus;*.spx;*.ogg;*.aif;*.aiff;*.aifc;*.jpg;*.png;*.jpeg;*.gif;*.heif;*.heic;*.hif;*.webp;*.bmp;*.tif;*.tiff;*.cr2;*.cr3;*.arw;*.ico;*.psd;*.raf;*.nef;*.rw2;*.dng;*.jfif;*.avif;*.jxl";

/// Exact CapCut 10.1 single filter label passed to `IFileDialog::SetFileTypes(1, &spec)`.
pub const MEDIA_DIALOG_FILTER_NAME: &str = "Media files (*.mpg;*.f4v;*.mov;*.mp4;*.m4v;*.mpeg4;*.mts;*.m2ts;*.m2t;*.ts;*.mxf;*.webm;*.flv;*.mkv;*.avi;*.rmvb;*.wmv;*.mpeg;*.m2v;*.vob;*.wma;*.aac;*.m4a;*.mp3;*.wav;*.flac;*.ac3;*.opus;*.spx;*.ogg;*.aif;*.aiff;*.aifc;*.jpg;*.png;*.jpeg;*.gif;*.heif;*.heic;*.hif;*.webp;*.bmp;*.tif;*.tiff;*.cr2;*.cr3;*.arw;*.ico;*.psd;*.raf;*.nef;*.rw2;*.dng;*.jfif;*.avif;*.jxl)";

/// Exact single-entry filter slice matching `VECreator.dll` `0x186a1b0bf` (`SetFileTypes(1, &spec)`).
pub const MEDIA_DIALOG_FILTERS: &[(&str, &str)] =
    &[(MEDIA_DIALOG_FILTER_NAME, MEDIA_DIALOG_FILTER_SPEC)];

const MAX_IMPORT_FOLDER_DEPTH: usize = 32;

/// Returns `true` when `path` carries one of CapCut 10.1's supported video, audio, or image
/// extensions (case-insensitive).
#[must_use]
pub fn is_supported_media_import_path(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    CAPCUT_MEDIA_EXTENSIONS
        .iter()
        .any(|supported| ext.eq_ignore_ascii_case(supported))
}

fn is_hidden_dir_entry(entry: &std::fs::DirEntry) -> bool {
    if entry
        .file_name()
        .to_str()
        .is_some_and(|name| name.starts_with('.'))
    {
        return true;
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
        if let Ok(meta) = entry.metadata() {
            if (meta.file_attributes() & FILE_ATTRIBUTE_HIDDEN) != 0 {
                return true;
            }
        }
    }
    false
}

fn collect_media_files_from_dir(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > MAX_IMPORT_FOLDER_DEPTH {
        return;
    }
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<(String, PathBuf, bool)> = Vec::new();
    for entry in read_dir.flatten() {
        if is_hidden_dir_entry(&entry) {
            continue;
        }
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        let path = entry.path();
        let sort_key = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if file_type.is_dir() {
            entries.push((sort_key, path, true));
        } else if file_type.is_file() && is_supported_media_import_path(&path) {
            entries.push((sort_key, path, false));
        }
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    for (_, path, is_dir) in entries {
        if is_dir {
            collect_media_files_from_dir(&path, depth + 1, out);
        } else {
            out.push(path);
        }
    }
}

/// Expands any directory paths returned by `"Import folder"` (or folder drag-and-drop) recursively
/// into supported media files, matching CapCut 10.1 `VECreator.dll` `0x186db3490`
/// (`QDir::AllEntries | QDir::NoDotAndDotDot`, skipping hidden entries), while keeping directly
/// selected file paths intact.
#[must_use]
pub fn expand_import_paths(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut expanded = Vec::with_capacity(paths.len());
    for path in paths {
        if path.is_dir() {
            collect_media_files_from_dir(&path, 0, &mut expanded);
        } else if path.is_file() {
            expanded.push(path);
        }
    }
    expanded
}

/// Enables process-wide Windows 10/11 Dark Mode (`uxtheme.dll` `SetPreferredAppMode(ForceDark)`
/// + `FlushMenuThemes`) so every native Explorer `IFileOpenDialog` renders in dark theme matching
/// CapCut 10.1 (`qwindows.dll` `darkmode=2`). Safe to call repeatedly; runs once per process.
pub fn enable_windows_dark_mode_for_app() {
    #[cfg(target_os = "windows")]
    win_dialog::enable_windows_dark_mode_for_app();
}

/// Gracefully wakes/stops the on-demand media dialog STA worker on application shutdown.
pub fn shutdown_media_file_dialog() {
    #[cfg(target_os = "windows")]
    win_dialog::shutdown_media_dialog();
}

/// Opens the native Windows `"Select a media resource"` file dialog strictly on-demand (avoiding
/// loading 87 Explorer/Shell/OneDrive COM DLLs into RAM until the user clicks `Import`) and
/// streams selected files into `tx` in realtime, deduplicating any paths in `existing_path_keys`.
pub fn open_media_file_dialog_async(
    tx: mpsc::Sender<MediaImportEvent>,
    ctx: egui::Context,
    existing_path_keys: Vec<String>,
) {
    #[cfg(target_os = "windows")]
    {
        let owner_hwnd = current_active_hwnd();
        win_dialog::open_media_dialog_on_demand(owner_hwnd, tx, ctx, existing_path_keys);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (tx, ctx, existing_path_keys);
    }
}

/// Opens the native Windows `"Select a timeline resource"` file picker for XML, FCPXML, and AAF
/// files (`SubDraftGridView2.qml` `timelineMode: true`) on a background thread.
pub fn open_timeline_file_dialog_async(tx: mpsc::Sender<Vec<PathBuf>>, ctx: egui::Context) {
    if OTHER_DIALOG_ACTIVE.swap(true, Ordering::SeqCst) {
        return;
    }
    #[cfg(target_os = "windows")]
    let owner_hwnd = current_active_hwnd();

    std::thread::spawn(move || {
        #[cfg(target_os = "windows")]
        let paths = win_dialog::pick_files_ifileopendialog(
            owner_hwnd,
            "Select a timeline resource",
            &[
                ("Timeline files (*.xml;*.fcpxml;*.aaf)", "*.xml;*.fcpxml;*.aaf"),
                ("All files (*.*)", "*.*"),
            ],
            None,
        );
        #[cfg(not(target_os = "windows"))]
        let paths: Vec<PathBuf> = Vec::new();
        OTHER_DIALOG_ACTIVE.store(false, Ordering::SeqCst);

        if !paths.is_empty() {
            let _ = tx.send(paths);
            ctx.request_repaint();
        }
    });
}

/// Opens a native Windows file picker for importing external subproject / compound clip files
/// (`LocalDraftSelectDialog` browse fallback) on a background thread.
pub fn open_subproject_file_dialog_async(tx: mpsc::Sender<Vec<PathBuf>>, ctx: egui::Context) {
    if OTHER_DIALOG_ACTIVE.swap(true, Ordering::SeqCst) {
        return;
    }
    #[cfg(target_os = "windows")]
    let owner_hwnd = current_active_hwnd();

    std::thread::spawn(move || {
        #[cfg(target_os = "windows")]
        let paths = win_dialog::pick_files_ifileopendialog(
            owner_hwnd,
            "Select a subproject",
            &[
                (
                    "Project & compound files (*.alur;*.json;*.mp4;*.mov;*.mkv;*.webm)",
                    "*.alur;*.json;*.mp4;*.mov;*.mkv;*.webm",
                ),
                ("All files (*.*)", "*.*"),
            ],
            None,
        );
        #[cfg(not(target_os = "windows"))]
        let paths: Vec<PathBuf> = Vec::new();
        OTHER_DIALOG_ACTIVE.store(false, Ordering::SeqCst);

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
    if OTHER_DIALOG_ACTIVE.swap(true, Ordering::SeqCst) {
        return;
    }
    #[cfg(target_os = "windows")]
    let owner_hwnd = current_active_hwnd();

    std::thread::spawn(move || {
        #[cfg(target_os = "windows")]
        let paths = win_dialog::pick_files_ifileopendialog(
            owner_hwnd,
            "Select a video or audio file",
            &[
                (
                    "Video & Audio files (*.mp4;*.mov;*.avi;*.mkv;*.webm;*.m4v;*.wmv;*.flv;*.mpg;*.mpeg;*.ts;*.3gp;*.mp3;*.wav;*.aac;*.m4a;*.flac;*.ogg)",
                    "*.mp4;*.mov;*.avi;*.mkv;*.webm;*.m4v;*.wmv;*.flv;*.mpg;*.mpeg;*.ts;*.3gp;*.mp3;*.wav;*.aac;*.m4a;*.flac;*.ogg",
                ),
                (
                    "Video files (*.mp4;*.mov;*.avi;*.mkv;*.webm;*.m4v;*.wmv;*.flv;*.mpg;*.mpeg;*.ts;*.3gp)",
                    "*.mp4;*.mov;*.avi;*.mkv;*.webm;*.m4v;*.wmv;*.flv;*.mpg;*.mpeg;*.ts;*.3gp",
                ),
                (
                    "Audio files (*.mp3;*.wav;*.aac;*.m4a;*.flac;*.ogg)",
                    "*.mp3;*.wav;*.aac;*.m4a;*.flac;*.ogg",
                ),
                ("All files (*.*)", "*.*"),
            ],
            None,
        );
        #[cfg(not(target_os = "windows"))]
        let paths: Vec<PathBuf> = Vec::new();
        OTHER_DIALOG_ACTIVE.store(false, Ordering::SeqCst);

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

/// Allocates background hydration jobs for already-saved `ImportedMediaAsset` records when
/// reopening a project from Home, returning `(job_id, asset_id)` pairs so the Editor can bind
/// `MediaImportEvent::{PreviewFrame, Filmstrip, TimelineAtlas, Waveform}` directly onto the
/// existing asset IDs across all CPU cores without duplicating media cards.
pub fn hydrate_existing_media_async(
    assets: Vec<(u64, PathBuf, MediaAssetKind, f64, u32, u32)>,
    tx: mpsc::Sender<MediaImportEvent>,
    ctx: egui::Context,
) -> Vec<(u64, u64)> {
    let mut mapping = Vec::with_capacity(assets.len());
    let mut jobs: Vec<Stage2Job> = Vec::with_capacity(assets.len());
    for (asset_id, path, kind, dur, w, h) in assets {
        if !path.is_file() {
            continue;
        }
        let job_id = NEXT_IMPORT_JOB_ID.fetch_add(1, Ordering::Relaxed);
        mapping.push((job_id, asset_id));
        jobs.push((job_id, path, kind, dur, w, h, true));
    }
    if jobs.is_empty() {
        return mapping;
    }
    std::thread::spawn(move || {
        // Stage 1 fast preview: immediate Windows Shell cached thumbnail (`~1-5ms`) before Stage 2 upgrade.
        for job in &mut jobs {
            let (job_id, ref path, kind, _, _, _, ref mut thumb_needs_upgrade) = *job;
            let quick = match kind {
                MediaAssetKind::Video => extract_shell_thumbnail(path, true).map(rgba_to_color_image),
                MediaAssetKind::Photo => extract_shell_thumbnail(path, true)
                    .map(rgba_to_color_image)
                    .or_else(|| decode_photo_fast_inproc(path)),
                MediaAssetKind::Audio => None,
            };
            if let Some(img) = quick {
                let [tw, th] = img.resolution();
                let min_hi = if kind == MediaAssetKind::Photo { 720 } else { 480 };
                if tw.max(th) >= min_hi {
                    *thumb_needs_upgrade = false;
                }
                if tx
                    .send(MediaImportEvent::PreviewFrame { job_id, image: img })
                    .is_err()
                {
                    return;
                }
                ctx.request_repaint();
            }
        }
        run_stage2_enrichment(jobs, tx, ctx);
    });
    mapping
}

type Stage2Job = (u64, PathBuf, MediaAssetKind, f64, u32, u32, bool);

fn process_stage1_entry(
    batch_id: u64,
    batch_total: usize,
    saved_hms: &str,
    path: PathBuf,
    path_str: String,
    already_exists: bool,
    tx: &mpsc::Sender<MediaImportEvent>,
    ctx: &egui::Context,
) -> Option<Stage2Job> {
    if already_exists {
        let _ = tx.send(MediaImportEvent::AlreadyImported {
            batch_id,
            batch_total,
            path: path_str,
            saved_hms: saved_hms.to_owned(),
        });
        ctx.request_repaint();
        return None;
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
    let ext_lower = ext.to_ascii_lowercase();
    let kind = MediaAssetKind::from_extension(&ext);

    let mut duration_secs = if kind == MediaAssetKind::Photo { 5.0 } else { 0.0 };
    let mut width = 0_u32;
    let mut height = 0_u32;
    let mut fps = 30.0_f32;

    match kind {
        MediaAssetKind::Video | MediaAssetKind::Audio => {
            if matches!(ext_lower.as_str(), "mp4" | "mov" | "m4v" | "m4a" | "3gp") {
                if let Some((d, w, h, f)) = parse_mp4_header(&path) {
                    duration_secs = d;
                    width = w;
                    height = h;
                    fps = f;
                }
            } else if ext_lower == "wav" {
                if let Some(d) = parse_wav_header(&path) {
                    duration_secs = d;
                }
            }
        }
        MediaAssetKind::Photo => {
            if let Some((w, h)) = parse_image_dimensions(&path) {
                width = w;
                height = h;
            }
        }
    }

    let preview_image = match kind {
        MediaAssetKind::Video => extract_shell_thumbnail(&path, true).map(rgba_to_color_image),
        MediaAssetKind::Photo => extract_shell_thumbnail(&path, true)
            .map(rgba_to_color_image)
            .or_else(|| decode_photo_fast_inproc(&path)),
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
        saved_hms: saved_hms.to_owned(),
    }));
    ctx.request_repaint();

    Some((
        job_id,
        path,
        kind,
        duration_secs,
        width,
        height,
        thumb_needs_upgrade,
    ))
}

fn ingest_media_paths_staged(
    paths: Vec<PathBuf>,
    existing_path_keys: Vec<String>,
    tx: mpsc::Sender<MediaImportEvent>,
    ctx: egui::Context,
) {
    let paths = expand_import_paths(paths);
    let deduped = dedup_import_batch_paths(paths, &existing_path_keys);
    if deduped.is_empty() {
        return;
    }
    let batch_id = NEXT_IMPORT_BATCH_ID.fetch_add(1, Ordering::Relaxed);
    let batch_total = deduped.len();
    let saved_hms = local_time_hms();

    // Stage 1: instant pure-Rust headers + Win32 Shell cached thumbnail (`<5ms` per file).
    // Parallelize across cores when importing multiple files simultaneously.
    let jobs: Vec<Stage2Job> = if deduped.len() == 1 {
        let (path, path_str, already_exists) = deduped.into_iter().next().expect("single item");
        process_stage1_entry(
            batch_id,
            batch_total,
            &saved_hms,
            path,
            path_str,
            already_exists,
            &tx,
            &ctx,
        )
        .into_iter()
        .collect()
    } else {
        let workers = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4)
            .min(deduped.len())
            .min(8);
        let chunk_size = deduped.len().div_ceil(workers);
        let mut all_jobs = Vec::with_capacity(deduped.len());
        let mut chunks: Vec<Vec<(PathBuf, String, bool)>> = Vec::with_capacity(workers);
        let mut iter = deduped.into_iter();
        loop {
            let chunk: Vec<_> = iter.by_ref().take(chunk_size).collect();
            if chunk.is_empty() {
                break;
            }
            chunks.push(chunk);
        }
        std::thread::scope(|s| {
            let mut handles = Vec::with_capacity(chunks.len());
            for chunk in chunks {
                let tx_ref = &tx;
                let ctx_ref = &ctx;
                let hms_ref = saved_hms.as_str();
                handles.push(s.spawn(move || {
                    let mut local = Vec::with_capacity(chunk.len());
                    for (path, path_str, already_exists) in chunk {
                        if let Some(job) = process_stage1_entry(
                            batch_id,
                            batch_total,
                            hms_ref,
                            path,
                            path_str,
                            already_exists,
                            tx_ref,
                            ctx_ref,
                        ) {
                            local.push(job);
                        }
                    }
                    local
                }));
            }
            for h in handles {
                if let Ok(mut local) = h.join() {
                    all_jobs.append(&mut local);
                }
            }
        });
        all_jobs
    };

    // Stage 2: fully parallel background refinement — frame 0 preview, 12-tile filmstrip, and
    // 2,100 Hz PCM waveform run concurrently instead of serially.
    run_stage2_enrichment(jobs, tx, ctx);
}

/// Maximum concurrent Stage-2 background `ffmpeg` / `ffprobe` enrichment subprocesses across all
/// active media-import & project-hydration batches. Bounding concurrency to 2 prevents multi-video
/// project opens from spawning 5-20 simultaneous FFmpeg processes and spiking CPU/RAM.
const MAX_CONCURRENT_IMPORT_FFMPEG: usize = 2;

struct FfmpegImportGate {
    active: Mutex<usize>,
    cv: Condvar,
    limit: usize,
}

struct ImportFfmpegPermit<'a> {
    gate: &'a FfmpegImportGate,
}

impl Drop for ImportFfmpegPermit<'_> {
    fn drop(&mut self) {
        let mut active = self.gate.active.lock().unwrap_or_else(|e| e.into_inner());
        *active = active.saturating_sub(1);
        self.gate.cv.notify_one();
    }
}

impl FfmpegImportGate {
    fn new(limit: usize) -> Self {
        Self {
            active: Mutex::new(0),
            cv: Condvar::new(),
            limit: limit.max(1),
        }
    }

    fn global() -> &'static Self {
        static GATE: OnceLock<FfmpegImportGate> = OnceLock::new();
        GATE.get_or_init(|| FfmpegImportGate::new(MAX_CONCURRENT_IMPORT_FFMPEG))
    }

    fn acquire(&self) -> ImportFfmpegPermit<'_> {
        let mut active = self.active.lock().unwrap_or_else(|e| e.into_inner());
        while *active >= self.limit {
            active = self.cv.wait(active).unwrap_or_else(|e| e.into_inner());
        }
        *active += 1;
        ImportFfmpegPermit { gate: self }
    }
}

enum Stage2Task {
    PreviewVideo {
        job_id: u64,
        path: PathBuf,
        w: u32,
        h: u32,
    },
    PreviewPhoto {
        job_id: u64,
        path: PathBuf,
        init_w: u32,
        init_h: u32,
    },
    ProbeAndEnrich {
        job_id: u64,
        path: PathBuf,
        kind: MediaAssetKind,
        init_dur: f64,
        init_w: u32,
        init_h: u32,
        thumb_needs_upgrade: bool,
    },
    Filmstrip {
        job_id: u64,
        path: PathBuf,
        dur: f64,
    },
    Waveform {
        job_id: u64,
        path: PathBuf,
    },
    TimelineAtlas {
        job_id: u64,
        path: PathBuf,
        dur: f64,
    },
}

#[inline]
fn send_or_cancel(
    tx: &mpsc::Sender<MediaImportEvent>,
    ctx: &egui::Context,
    cancelled: &AtomicBool,
    event: MediaImportEvent,
) -> bool {
    if tx.send(event).is_ok() {
        ctx.request_repaint();
        true
    } else {
        cancelled.store(true, Ordering::Relaxed);
        false
    }
}

fn run_stage2_enrichment(
    jobs: Vec<Stage2Job>,
    tx: mpsc::Sender<MediaImportEvent>,
    ctx: egui::Context,
) {
    // Prioritize visual readiness: Tier 1 (thumbnails + metadata probe) runs before Tier 2
    // (12-tile filmstrip + waveform), which runs before Tier 3 (64-tile split atlas).
    let mut tier1 = Vec::new();
    let mut tier2 = Vec::new();
    let mut tier3 = Vec::new();

    for (job_id, path, kind, init_dur, init_w, init_h, thumb_needs_upgrade) in jobs {
        let needs_probe = match kind {
            MediaAssetKind::Video => init_dur <= 0.0 || init_w == 0 || init_h == 0,
            MediaAssetKind::Audio => init_dur <= 0.0,
            MediaAssetKind::Photo => false,
        };

        if !needs_probe && kind == MediaAssetKind::Video {
            let film_dur = if init_dur > 0.0 { init_dur } else { 5.0 };
            if thumb_needs_upgrade {
                tier1.push(Stage2Task::PreviewVideo {
                    job_id,
                    path: path.clone(),
                    w: init_w,
                    h: init_h,
                });
            }
            tier2.push(Stage2Task::Filmstrip {
                job_id,
                path: path.clone(),
                dur: film_dur,
            });
            tier2.push(Stage2Task::Waveform {
                job_id,
                path: path.clone(),
            });
            tier3.push(Stage2Task::TimelineAtlas {
                job_id,
                path,
                dur: film_dur,
            });
        } else if kind == MediaAssetKind::Photo {
            if thumb_needs_upgrade {
                tier1.push(Stage2Task::PreviewPhoto {
                    job_id,
                    path,
                    init_w,
                    init_h,
                });
            }
        } else if needs_probe {
            if matches!(kind, MediaAssetKind::Video | MediaAssetKind::Audio) {
                tier2.push(Stage2Task::Waveform {
                    job_id,
                    path: path.clone(),
                });
            }
            tier1.push(Stage2Task::ProbeAndEnrich {
                job_id,
                path,
                kind,
                init_dur,
                init_w,
                init_h,
                thumb_needs_upgrade,
            });
        } else if kind == MediaAssetKind::Audio {
            tier2.push(Stage2Task::Waveform { job_id, path });
        }
    }

    let total_tasks = tier1.len() + tier2.len() + tier3.len();
    if total_tasks == 0 {
        return;
    }

    let mut ordered = VecDeque::with_capacity(total_tasks);
    ordered.extend(tier1);
    ordered.extend(tier2);
    ordered.extend(tier3);

    let queue = Arc::new(Mutex::new(ordered));
    let cancelled = Arc::new(AtomicBool::new(false));
    let worker_count = total_tasks.min(MAX_CONCURRENT_IMPORT_FFMPEG);

    for _ in 0..worker_count {
        let q = Arc::clone(&queue);
        let cancel = Arc::clone(&cancelled);
        let tx_w = tx.clone();
        let ctx_w = ctx.clone();
        std::thread::spawn(move || {
            loop {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let task = {
                    let mut guard = q.lock().unwrap_or_else(|e| e.into_inner());
                    guard.pop_front()
                };
                let Some(task) = task else {
                    break;
                };
                match task {
                    Stage2Task::PreviewVideo { job_id, path, w, h } => {
                        let img = {
                            let _permit = FfmpegImportGate::global().acquire();
                            if cancel.load(Ordering::Relaxed) {
                                break;
                            }
                            decode_video_frame_fast(&path, w, h).map(rgba_to_color_image)
                        };
                        if let Some(img) = img {
                            if !send_or_cancel(
                                &tx_w,
                                &ctx_w,
                                &cancel,
                                MediaImportEvent::PreviewFrame { job_id, image: img },
                            ) {
                                break;
                            }
                        }
                    }
                    Stage2Task::PreviewPhoto {
                        job_id,
                        path,
                        init_w,
                        init_h,
                    } => {
                        // Prefer fast in-process WIC decode (no FFmpeg permit needed); only gate
                        // if falling back to the FFmpeg decoder.
                        let img = decode_photo_fast_inproc(&path).or_else(|| {
                            let _permit = FfmpegImportGate::global().acquire();
                            if cancel.load(Ordering::Relaxed) {
                                return None;
                            }
                            decode_photo_image(&path)
                        });
                        if let Some(img) = img {
                            if init_w == 0 || init_h == 0 {
                                let [iw, ih] = img.resolution();
                                if !send_or_cancel(
                                    &tx_w,
                                    &ctx_w,
                                    &cancel,
                                    MediaImportEvent::Metadata {
                                        job_id,
                                        duration_secs: 5.0,
                                        width: iw as u32,
                                        height: ih as u32,
                                        fps: 30.0,
                                    },
                                ) {
                                    break;
                                }
                            }
                            if !send_or_cancel(
                                &tx_w,
                                &ctx_w,
                                &cancel,
                                MediaImportEvent::PreviewFrame { job_id, image: img },
                            ) {
                                break;
                            }
                        }
                    }
                    Stage2Task::ProbeAndEnrich {
                        job_id,
                        path,
                        kind,
                        init_dur,
                        init_w,
                        init_h,
                        thumb_needs_upgrade,
                    } => {
                        let (pd, pw, ph, pfps) = {
                            let _permit = FfmpegImportGate::global().acquire();
                            if cancel.load(Ordering::Relaxed) {
                                break;
                            }
                            probe_with_ffprobe(&path)
                        };
                        let dur = if pd > 0.0 { pd } else { init_dur };
                        let w = if pw > 0 && ph > 0 { pw } else { init_w };
                        let h = if pw > 0 && ph > 0 { ph } else { init_h };
                        let final_dur = if kind == MediaAssetKind::Video && dur <= 0.0 {
                            5.0
                        } else {
                            dur
                        };
                        let final_fps = if pfps.is_finite() && pfps >= 1.0 {
                            pfps
                        } else {
                            30.0
                        };
                        if !send_or_cancel(
                            &tx_w,
                            &ctx_w,
                            &cancel,
                            MediaImportEvent::Metadata {
                                job_id,
                                duration_secs: final_dur,
                                width: w,
                                height: h,
                                fps: final_fps,
                            },
                        ) {
                            break;
                        }
                        if kind == MediaAssetKind::Video {
                            let film_dur = if final_dur > 0.0 { final_dur } else { 5.0 };
                            let mut guard = q.lock().unwrap_or_else(|e| e.into_inner());
                            if thumb_needs_upgrade {
                                guard.push_front(Stage2Task::PreviewVideo {
                                    job_id,
                                    path: path.clone(),
                                    w,
                                    h,
                                });
                            }
                            guard.push_back(Stage2Task::Filmstrip {
                                job_id,
                                path: path.clone(),
                                dur: film_dur,
                            });
                            guard.push_back(Stage2Task::TimelineAtlas {
                                job_id,
                                path,
                                dur: film_dur,
                            });
                        }
                    }
                    Stage2Task::Filmstrip { job_id, path, dur } => {
                        let strip = {
                            let _permit = FfmpegImportGate::global().acquire();
                            if cancel.load(Ordering::Relaxed) {
                                break;
                            }
                            decode_video_filmstrip(&path, dur).map(rgba_to_color_image)
                        };
                        if let Some(strip) = strip {
                            if !send_or_cancel(
                                &tx_w,
                                &ctx_w,
                                &cancel,
                                MediaImportEvent::Filmstrip {
                                    job_id,
                                    image: strip,
                                },
                            ) {
                                break;
                            }
                        }
                    }
                    Stage2Task::Waveform { job_id, path } => {
                        let peaks = {
                            let _permit = FfmpegImportGate::global().acquire();
                            if cancel.load(Ordering::Relaxed) {
                                break;
                            }
                            extract_audio_waveform_peaks(&path)
                        };
                        if !peaks.is_empty() {
                            if !send_or_cancel(
                                &tx_w,
                                &ctx_w,
                                &cancel,
                                MediaImportEvent::Waveform { job_id, peaks },
                            ) {
                                break;
                            }
                        }
                    }
                    Stage2Task::TimelineAtlas { job_id, path, dur } => {
                        let atlas = {
                            let _permit = FfmpegImportGate::global().acquire();
                            if cancel.load(Ordering::Relaxed) {
                                break;
                            }
                            decode_video_timeline_atlas(&path, dur).map(rgba_to_color_image)
                        };
                        if let Some(atlas) = atlas {
                            if !send_or_cancel(
                                &tx_w,
                                &ctx_w,
                                &cancel,
                                MediaImportEvent::TimelineAtlas {
                                    job_id,
                                    image: atlas,
                                },
                            ) {
                                break;
                            }
                        }
                    }
                }
            }
        });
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

/// Fast in-process photo decoder (`WIC` on Windows -> `~5-15ms` for JPEG/PNG/BMP/WebP/GIF/TIFF
/// with zero subprocess overhead; falls back to PNG decoder on non-Windows).
fn decode_photo_fast_inproc(path: &Path) -> Option<egui::ColorImage> {
    #[cfg(target_os = "windows")]
    if let Some(img) = win_wic::decode_photo_wic(path, 1440) {
        return Some(img);
    }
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
    None
}

fn decode_png_to_color_image(bytes: &[u8]) -> Option<egui::ColorImage> {
    let icon = eframe::icon_data::from_png_bytes(bytes).ok()?;
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [icon.width as usize, icon.height as usize],
        &icon.rgba,
    ))
}

fn decode_photo_image(path: &Path) -> Option<egui::ColorImage> {
    if let Some(img) = decode_photo_fast_inproc(path) {
        return Some(img);
    }
    let out = hidden_command("ffmpeg")
        .args(["-nostdin", "-v", "error", "-i"])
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

#[cfg(target_os = "windows")]
mod win_dialog {
    use std::cell::Cell;
    use std::ffi::{OsString, c_void};
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::{Arc, Condvar, Mutex, OnceLock, mpsc};

    use eframe::egui;

    use super::{
        MEDIA_DIALOG_FILTERS, MEDIA_DIALOG_TITLE, MEDIA_IMPORT_FOLDER_BUTTON_ID,
        MEDIA_IMPORT_FOLDER_BUTTON_LABEL, MediaImportEvent, ingest_media_paths_staged,
    };

    #[repr(C)]
    #[derive(Clone, Copy, PartialEq, Eq)]
    pub(super) struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    #[repr(C)]
    struct ComdlgFilterSpec {
        psz_name: *const u16,
        psz_spec: *const u16,
    }

    const CLSCTX_INPROC_SERVER: u32 = 0x1;
    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    const COINIT_DISABLE_OLE1DDE: u32 = 0x4;

    const FOS_NOCHANGEDIR: u32 = 0x0000_0008;
    const FOS_FORCEFILESYSTEM: u32 = 0x0000_0040;
    const FOS_ALLOWMULTISELECT: u32 = 0x0000_0200;
    const FOS_PATHMUSTEXIST: u32 = 0x0000_0800;
    const FOS_FILEMUSTEXIST: u32 = 0x0000_1000;
    const SIGDN_FILESYSPATH: u32 = 0x8005_8000;
    const SFGAO_FOLDER: u32 = 0x2000_0000;
    const SFGAO_FILESYSTEM: u32 = 0x4000_0000;
    const CDCS_VISIBLE: u32 = 0x0000_0002;
    const CDCS_ENABLEDVISIBLE: u32 = 0x0000_0003;

    const S_OK: i32 = 0;
    const E_NOTIMPL: i32 = 0x8000_4001_u32 as i32;
    const E_NOINTERFACE: i32 = 0x8000_4002_u32 as i32;
    const E_POINTER: i32 = 0x8000_4003_u32 as i32;

    const GWL_STYLE: i32 = -16;

    const WS_CHILD: isize = 0x4000_0000;

    const WH_CBT: i32 = 5;
    const HCBT_CREATEWND: i32 = 3;

    const WM_CLOSE: u32 = 0x0010;
    const WM_SETICON: u32 = 0x0080;

    const ICON_SMALL: usize = 0;
    const ICON_BIG: usize = 1;
    const IMAGE_ICON: u32 = 1;
    const LR_SHARED: u32 = 0x0000_8000;
    const SM_CXICON: i32 = 11;
    const SM_CYICON: i32 = 12;
    const SM_CXSMICON: i32 = 49;
    const SM_CYSMICON: i32 = 50;
    const EMBEDDED_APP_ICON_RESOURCE_ID: usize = 1;

    const PREFERRED_APP_MODE_FORCE_DARK: i32 = 2;
    const UXTHEME_ORDINAL_ALLOW_DARK_MODE_FOR_APP: usize = 132;
    const UXTHEME_ORDINAL_ALLOW_DARK_MODE_FOR_WINDOW: usize = 133;
    const UXTHEME_ORDINAL_SET_PREFERRED_APP_MODE: usize = 135;
    const UXTHEME_ORDINAL_FLUSH_MENU_THEMES: usize = 136;

    const DWMWA_USE_IMMERSIVE_DARK_MODE_BEFORE_20H1: u32 = 19;
    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;

    const IID_IUNKNOWN: Guid = Guid {
        data1: 0x0000_0000,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };
    const CLSID_FILE_OPEN_DIALOG: Guid = Guid {
        data1: 0xDC1C_5A9C,
        data2: 0xE88A,
        data3: 0x4DDE,
        data4: [0xA5, 0xA1, 0x60, 0xF8, 0x2A, 0x20, 0xAE, 0xF7],
    };
    const IID_IFILE_DIALOG: Guid = Guid {
        data1: 0x42F8_5136,
        data2: 0xDB7E,
        data3: 0x439C,
        data4: [0x85, 0xF1, 0xE4, 0x07, 0x5D, 0x13, 0x5F, 0xC8],
    };
    const IID_IFILE_OPEN_DIALOG: Guid = Guid {
        data1: 0xD57C_7288,
        data2: 0xD4AD,
        data3: 0x4768,
        data4: [0xBE, 0x02, 0x9D, 0x96, 0x95, 0x32, 0xD9, 0x60],
    };
    const IID_IFILE_DIALOG_EVENTS: Guid = Guid {
        data1: 0x9735_10DB,
        data2: 0x7D7F,
        data3: 0x452B,
        data4: [0x89, 0x75, 0x74, 0xA8, 0x58, 0x28, 0xD3, 0x54],
    };
    const IID_IFILE_DIALOG_CONTROL_EVENTS: Guid = Guid {
        data1: 0x3611_6642,
        data2: 0xD713,
        data3: 0x4B97,
        data4: [0x9B, 0x83, 0x74, 0x84, 0xA9, 0xD0, 0x04, 0x33],
    };
    const IID_IFILE_DIALOG_CUSTOMIZE: Guid = Guid {
        data1: 0xE6FD_D21A,
        data2: 0x163F,
        data3: 0x4975,
        data4: [0x9C, 0x8C, 0xA6, 0x9F, 0x1B, 0xA3, 0x70, 0x34],
    };
    const SID_SFOLDER_VIEW: Guid = Guid {
        data1: 0xCDE7_25B0,
        data2: 0xCCC9,
        data3: 0x4519,
        data4: [0x91, 0x7E, 0x32, 0x5D, 0x72, 0xFA, 0xB4, 0xCE],
    };
    const IID_IFOLDER_VIEW2: Guid = Guid {
        data1: 0x1AF3_A467,
        data2: 0x214F,
        data3: 0x4298,
        data4: [0x90, 0x8E, 0x06, 0xB0, 0x3E, 0x0B, 0x39, 0xF9],
    };
    const GUID_ALUR_MEDIA_OPEN_DIALOG: Guid = Guid {
        data1: 0x7B5E_3A19,
        data2: 0x4C2D,
        data3: 0x4F81,
        data4: [0x9A, 0x3E, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66],
    };

    #[link(name = "shlwapi")]
    unsafe extern "system" {
        fn IUnknown_QueryService(
            punk: *mut c_void,
            guid_service: *const Guid,
            riid: *const Guid,
            ppv_out: *mut *mut c_void,
        ) -> i32;
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(pv_reserved: *mut c_void, dw_co_init: u32) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(
            rclsid: *const Guid,
            p_unk_outer: *mut c_void,
            dw_cls_context: u32,
            riid: *const Guid,
            ppv: *mut *mut c_void,
        ) -> i32;
        fn CoTaskMemFree(pv: *mut c_void);
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThreadId() -> u32;
        fn GetModuleHandleW(lp_module_name: *const u16) -> isize;
        fn LoadLibraryW(lp_lib_file_name: *const u16) -> *mut c_void;
        fn GetProcAddress(
            h_module: *mut c_void,
            lp_proc_name: *const std::ffi::c_char,
        ) -> *const c_void;
    }

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: isize,
            attribute: u32,
            pv_attribute: *const u32,
            cb_attribute: u32,
        ) -> i32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn SetWindowsHookExW(
            id_hook: i32,
            lpfn: unsafe extern "system" fn(i32, usize, isize) -> isize,
            hmod: isize,
            dw_thread_id: u32,
        ) -> isize;
        fn UnhookWindowsHookEx(hhk: isize) -> i32;
        fn CallNextHookEx(hhk: isize, n_code: i32, wparam: usize, lparam: isize) -> isize;
        fn GetClassNameW(hwnd: isize, lp_class_name: *mut u16, n_max_count: i32) -> i32;
        fn GetWindowLongPtrW(hwnd: isize, n_index: i32) -> isize;
        fn SetForegroundWindow(hwnd: isize) -> i32;
        fn PostMessageW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> i32;
        fn SendMessageW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize;
        fn LoadImageW(
            h_inst: isize,
            name: *const u16,
            r#type: u32,
            cx: i32,
            cy: i32,
            fu_load: u32,
        ) -> isize;
        fn GetSystemMetrics(n_index: i32) -> i32;
    }

    struct UxThemeDarkApi {
        allow_dark_for_window: Option<unsafe extern "system" fn(isize, i32) -> i32>,
    }

    static UXTHEME_DARK_API: OnceLock<UxThemeDarkApi> = OnceLock::new();
    static EMBEDDED_APP_ICONS: OnceLock<(isize, isize)> = OnceLock::new();

    fn uxtheme_dark_api() -> &'static UxThemeDarkApi {
        UXTHEME_DARK_API.get_or_init(|| {
            // SAFETY: Dynamically loads system `uxtheme.dll` and resolves documented Windows 10/11
            // dark-mode ordinals (135 SetPreferredAppMode, 132 AllowDarkModeForApp,
            // 133 AllowDarkModeForWindow, 136 FlushMenuThemes).
            unsafe {
                let dll_name = to_wide_nul("uxtheme.dll");
                let h_uxtheme = LoadLibraryW(dll_name.as_ptr());
                if h_uxtheme.is_null() {
                    return UxThemeDarkApi {
                        allow_dark_for_window: None,
                    };
                }

                let p_set_preferred = GetProcAddress(
                    h_uxtheme,
                    UXTHEME_ORDINAL_SET_PREFERRED_APP_MODE as *const std::ffi::c_char,
                );
                if !p_set_preferred.is_null() {
                    let set_preferred_app_mode: unsafe extern "system" fn(i32) -> i32 =
                        std::mem::transmute(p_set_preferred);
                    let _ = set_preferred_app_mode(PREFERRED_APP_MODE_FORCE_DARK);
                } else {
                    let p_allow_app = GetProcAddress(
                        h_uxtheme,
                        UXTHEME_ORDINAL_ALLOW_DARK_MODE_FOR_APP as *const std::ffi::c_char,
                    );
                    if !p_allow_app.is_null() {
                        let allow_dark_mode_for_app: unsafe extern "system" fn(i32) -> i32 =
                            std::mem::transmute(p_allow_app);
                        let _ = allow_dark_mode_for_app(1);
                    }
                }

                let p_flush = GetProcAddress(
                    h_uxtheme,
                    UXTHEME_ORDINAL_FLUSH_MENU_THEMES as *const std::ffi::c_char,
                );
                if !p_flush.is_null() {
                    let flush_menu_themes: unsafe extern "system" fn() =
                        std::mem::transmute(p_flush);
                    flush_menu_themes();
                }

                let p_allow_win = GetProcAddress(
                    h_uxtheme,
                    UXTHEME_ORDINAL_ALLOW_DARK_MODE_FOR_WINDOW as *const std::ffi::c_char,
                );
                let allow_dark_for_window = if p_allow_win.is_null() {
                    None
                } else {
                    Some(std::mem::transmute::<
                        *const c_void,
                        unsafe extern "system" fn(isize, i32) -> i32,
                    >(p_allow_win))
                };

                UxThemeDarkApi {
                    allow_dark_for_window,
                }
            }
        })
    }

    /// Initializes Windows 10/11 process-wide ForceDark mode once per process so all native
    /// Explorer `IFileOpenDialog` controls render in dark mode matching CapCut 10.1.
    pub(super) fn enable_windows_dark_mode_for_app() {
        let _ = uxtheme_dark_api();
    }

    fn load_embedded_app_icons() -> (isize, isize) {
        *EMBEDDED_APP_ICONS.get_or_init(|| {
            // SAFETY: Loads the shared embedded `RT_GROUP_ICON` resource (`ID = 1`, `assets/app.ico`)
            // from the current executable module; `LR_SHARED` handles are process-owned.
            unsafe {
                let hinst = GetModuleHandleW(std::ptr::null());
                if hinst == 0 {
                    return (0, 0);
                }
                let cx_sm = GetSystemMetrics(SM_CXSMICON).max(16);
                let cy_sm = GetSystemMetrics(SM_CYSMICON).max(16);
                let cx_big = GetSystemMetrics(SM_CXICON).max(32);
                let cy_big = GetSystemMetrics(SM_CYICON).max(32);
                let small = LoadImageW(
                    hinst,
                    EMBEDDED_APP_ICON_RESOURCE_ID as *const u16,
                    IMAGE_ICON,
                    cx_sm,
                    cy_sm,
                    LR_SHARED,
                );
                let big = LoadImageW(
                    hinst,
                    EMBEDDED_APP_ICON_RESOURCE_ID as *const u16,
                    IMAGE_ICON,
                    cx_big,
                    cy_big,
                    LR_SHARED,
                );
                (small, big)
            }
        })
    }

    unsafe fn apply_dialog_dark_mode_and_icon(hwnd: isize) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            if let Some(allow_win) = uxtheme_dark_api().allow_dark_for_window {
                let _ = allow_win(hwnd, 1);
            }
            let dark: u32 = 1;
            let hr = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark,
                std::mem::size_of::<u32>() as u32,
            );
            if hr < 0 {
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_USE_IMMERSIVE_DARK_MODE_BEFORE_20H1,
                    &dark,
                    std::mem::size_of::<u32>() as u32,
                );
            }
            let (small_icon, big_icon) = load_embedded_app_icons();
            if small_icon != 0 {
                SendMessageW(hwnd, WM_SETICON, ICON_SMALL, small_icon);
            }
            if big_icon != 0 {
                SendMessageW(hwnd, WM_SETICON, ICON_BIG, big_icon);
            }
        }
    }

    unsafe fn is_top_level_dialog_hwnd(hwnd: isize) -> bool {
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            if (style & WS_CHILD) != 0 {
                return false;
            }
            let mut cls = [0u16; 32];
            let len = GetClassNameW(hwnd, cls.as_mut_ptr(), cls.len() as i32);
            len == 6
                && cls[..6]
                    == [
                        b'#' as u16,
                        b'3' as u16,
                        b'2' as u16,
                        b'7' as u16,
                        b'7' as u16,
                        b'0' as u16,
                    ]
        }
    }

    thread_local! {
        static TL_DIRECT_HOOK_HANDLE: Cell<isize> = const { Cell::new(0) };
    }

    unsafe extern "system" fn direct_dialog_cbt_proc(
        code: i32,
        wparam: usize,
        lparam: isize,
    ) -> isize {
        unsafe {
            if code == HCBT_CREATEWND {
                let hwnd = wparam as isize;
                if is_top_level_dialog_hwnd(hwnd) {
                    apply_dialog_dark_mode_and_icon(hwnd);
                    if let Some(slot) = ON_DEMAND_DIALOG.get()
                        && let Ok(mut guard) = slot.state.try_lock()
                        && guard.visible_active
                        && guard.active_dlg_hwnd == 0
                    {
                        guard.active_dlg_hwnd = hwnd;
                    }
                }
            }
            CallNextHookEx(TL_DIRECT_HOOK_HANDLE.get(), code, wparam, lparam)
        }
    }

    struct DirectDialogThemeHook(isize);

    impl DirectDialogThemeHook {
        unsafe fn install() -> Self {
            unsafe {
                let hhk = SetWindowsHookExW(WH_CBT, direct_dialog_cbt_proc, 0, GetCurrentThreadId());
                TL_DIRECT_HOOK_HANDLE.set(hhk);
                Self(hhk)
            }
        }
    }

    impl Drop for DirectDialogThemeHook {
        fn drop(&mut self) {
            TL_DIRECT_HOOK_HANDLE.set(0);
            if self.0 != 0 {
                // SAFETY: Valid hook handle created on the current thread by `SetWindowsHookExW`.
                unsafe {
                    UnhookWindowsHookEx(self.0);
                }
            }
        }
    }

    fn to_wide_nul(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    unsafe fn com_release(ptr: *mut c_void) {
        if !ptr.is_null() {
            unsafe {
                let vtbl = *(ptr as *const *const *const c_void);
                let release: unsafe extern "system" fn(*mut c_void) -> u32 =
                    std::mem::transmute(*vtbl.add(2));
                release(ptr);
            }
        }
    }

    unsafe fn com_query_interface(ptr: *mut c_void, riid: &Guid) -> *mut c_void {
        if ptr.is_null() {
            return std::ptr::null_mut();
        }
        unsafe {
            let vtbl = *(ptr as *const *const *const c_void);
            let qi: unsafe extern "system" fn(
                *mut c_void,
                *const Guid,
                *mut *mut c_void,
            ) -> i32 = std::mem::transmute(*vtbl.add(0));
            let mut out: *mut c_void = std::ptr::null_mut();
            if qi(ptr, riid, &mut out) >= 0 {
                out
            } else {
                std::ptr::null_mut()
            }
        }
    }

    /// Reads filesystem paths from an `IShellItemArray`, optionally skipping folders.
    unsafe fn read_shell_item_array_paths(p_arr: *mut c_void, skip_folders: bool) -> Vec<PathBuf> {
        if p_arr.is_null() {
            return Vec::new();
        }
        unsafe {
            let arr_vtbl = *(p_arr as *const *const *const c_void);
            let get_count: unsafe extern "system" fn(*mut c_void, *mut u32) -> i32 =
                std::mem::transmute(*arr_vtbl.add(7));
            let get_item_at: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32 =
                std::mem::transmute(*arr_vtbl.add(8));

            let mut count = 0_u32;
            let mut out = Vec::new();
            if get_count(p_arr, &mut count) >= 0 && count > 0 {
                out.reserve(count as usize);
                for idx in 0..count {
                    let mut p_item: *mut c_void = std::ptr::null_mut();
                    if get_item_at(p_arr, idx, &mut p_item) < 0 || p_item.is_null() {
                        continue;
                    }
                    let item_vtbl = *(p_item as *const *const *const c_void);
                    let get_display_name: unsafe extern "system" fn(
                        *mut c_void,
                        u32,
                        *mut *mut u16,
                    ) -> i32 = std::mem::transmute(*item_vtbl.add(5));
                    let get_attributes: unsafe extern "system" fn(
                        *mut c_void,
                        u32,
                        *mut u32,
                    ) -> i32 = std::mem::transmute(*item_vtbl.add(6));

                    let mut keep = true;
                    if skip_folders {
                        let mut attrs = 0_u32;
                        if get_attributes(p_item, SFGAO_FOLDER, &mut attrs) == S_OK {
                            keep = false;
                        }
                    }
                    if keep {
                        let mut psz: *mut u16 = std::ptr::null_mut();
                        if get_display_name(p_item, SIGDN_FILESYSPATH, &mut psz) >= 0
                            && !psz.is_null()
                        {
                            let mut len = 0usize;
                            while *psz.add(len) != 0 {
                                len += 1;
                            }
                            let slice = std::slice::from_raw_parts(psz, len);
                            out.push(PathBuf::from(OsString::from_wide(slice)));
                            CoTaskMemFree(psz.cast());
                        }
                    }
                    com_release(p_item);
                }
            }
            out
        }
    }

    /// Reads all selected filesystem paths from a completed `IFileOpenDialog`.
    unsafe fn read_dialog_results(p_dlg: *mut c_void) -> Vec<PathBuf> {
        unsafe {
            let vtbl = *(p_dlg as *const *const *const c_void);
            let get_results: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 =
                std::mem::transmute(*vtbl.add(27));
            let mut p_arr: *mut c_void = std::ptr::null_mut();
            if get_results(p_dlg, &mut p_arr) < 0 || p_arr.is_null() {
                return Vec::new();
            }
            let out = read_shell_item_array_paths(p_arr, false);
            com_release(p_arr);
            out
        }
    }

    // -------------------------------------------------------------------------
    // Exact CapCut 10.1 COM `ImportDialogEventHandler`
    // (`VECreator.dll` `0x1835737b0` OnSelectionChange + `0x186ddd020` OnButtonClicked)
    // -------------------------------------------------------------------------

    #[repr(C)]
    struct IFileDialogEventsVtbl {
        query_interface:
            unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        on_file_ok: unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32,
        on_folder_changing: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> i32,
        on_folder_change: unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32,
        on_selection_change: unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32,
        on_share_violation:
            unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void, *mut u32) -> i32,
        on_type_change: unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32,
        on_overwrite:
            unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void, *mut u32) -> i32,
    }

    #[repr(C)]
    struct IFileDialogControlEventsVtbl {
        query_interface:
            unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        on_item_selected: unsafe extern "system" fn(*mut c_void, *mut c_void, u32, u32) -> i32,
        on_button_clicked: unsafe extern "system" fn(*mut c_void, *mut c_void, u32) -> i32,
        on_check_button_toggled:
            unsafe extern "system" fn(*mut c_void, *mut c_void, u32, i32) -> i32,
        on_control_activating: unsafe extern "system" fn(*mut c_void, *mut c_void, u32) -> i32,
    }

    #[repr(C)]
    struct ImportDialogEventHandler {
        events_vtbl: *const IFileDialogEventsVtbl,
        control_events_vtbl: *const IFileDialogControlEventsVtbl,
        ref_count: AtomicU32,
        captured_paths: Arc<Mutex<Vec<PathBuf>>>,
    }

    static EVENTS_VTBL: IFileDialogEventsVtbl = IFileDialogEventsVtbl {
        query_interface: handler_events_qi,
        add_ref: handler_events_add_ref,
        release: handler_events_release,
        on_file_ok: handler_on_file_ok,
        on_folder_changing: handler_on_folder_changing,
        on_folder_change: handler_on_folder_change,
        on_selection_change: handler_on_selection_change,
        on_share_violation: handler_on_share_violation,
        on_type_change: handler_on_type_change,
        on_overwrite: handler_on_overwrite,
    };

    static CONTROL_EVENTS_VTBL: IFileDialogControlEventsVtbl = IFileDialogControlEventsVtbl {
        query_interface: handler_ctrl_qi,
        add_ref: handler_ctrl_add_ref,
        release: handler_ctrl_release,
        on_item_selected: handler_on_item_selected,
        on_button_clicked: handler_on_button_clicked,
        on_check_button_toggled: handler_on_check_button_toggled,
        on_control_activating: handler_on_control_activating,
    };

    impl ImportDialogEventHandler {
        fn new_raw(captured_paths: Arc<Mutex<Vec<PathBuf>>>) -> *mut Self {
            Box::into_raw(Box::new(Self {
                events_vtbl: &EVENTS_VTBL,
                control_events_vtbl: &CONTROL_EVENTS_VTBL,
                ref_count: AtomicU32::new(1),
                captured_paths,
            }))
        }

        unsafe fn from_ctrl_ptr(this_ctrl: *mut c_void) -> *mut Self {
            unsafe {
                (this_ctrl as *mut u8)
                    .sub(std::mem::offset_of!(Self, control_events_vtbl))
                    .cast::<Self>()
            }
        }
    }

    unsafe fn handler_qi_impl(
        this: *mut ImportDialogEventHandler,
        riid: *const Guid,
        ppv: *mut *mut c_void,
    ) -> i32 {
        if ppv.is_null() {
            return E_POINTER;
        }
        unsafe {
            *ppv = std::ptr::null_mut();
            if riid.is_null() {
                return E_NOINTERFACE;
            }
            let iid = *riid;
            if iid == IID_IUNKNOWN || iid == IID_IFILE_DIALOG_EVENTS {
                *ppv = this.cast();
                (*this).ref_count.fetch_add(1, Ordering::Relaxed);
                S_OK
            } else if iid == IID_IFILE_DIALOG_CONTROL_EVENTS {
                *ppv = (this as *mut u8)
                    .add(std::mem::offset_of!(
                        ImportDialogEventHandler,
                        control_events_vtbl
                    ))
                    .cast();
                (*this).ref_count.fetch_add(1, Ordering::Relaxed);
                S_OK
            } else {
                E_NOINTERFACE
            }
        }
    }

    unsafe fn handler_add_ref_impl(this: *mut ImportDialogEventHandler) -> u32 {
        unsafe { (*this).ref_count.fetch_add(1, Ordering::Relaxed) + 1 }
    }

    unsafe fn handler_release_impl(this: *mut ImportDialogEventHandler) -> u32 {
        unsafe {
            let prev = (*this).ref_count.fetch_sub(1, Ordering::Release);
            if prev == 1 {
                std::sync::atomic::fence(Ordering::Acquire);
                drop(Box::from_raw(this));
                0
            } else {
                prev - 1
            }
        }
    }

    unsafe extern "system" fn handler_events_qi(
        this: *mut c_void,
        riid: *const Guid,
        ppv: *mut *mut c_void,
    ) -> i32 {
        unsafe { handler_qi_impl(this.cast(), riid, ppv) }
    }

    unsafe extern "system" fn handler_events_add_ref(this: *mut c_void) -> u32 {
        unsafe { handler_add_ref_impl(this.cast()) }
    }

    unsafe extern "system" fn handler_events_release(this: *mut c_void) -> u32 {
        unsafe { handler_release_impl(this.cast()) }
    }

    unsafe extern "system" fn handler_ctrl_qi(
        this_ctrl: *mut c_void,
        riid: *const Guid,
        ppv: *mut *mut c_void,
    ) -> i32 {
        unsafe { handler_qi_impl(ImportDialogEventHandler::from_ctrl_ptr(this_ctrl), riid, ppv) }
    }

    unsafe extern "system" fn handler_ctrl_add_ref(this_ctrl: *mut c_void) -> u32 {
        unsafe { handler_add_ref_impl(ImportDialogEventHandler::from_ctrl_ptr(this_ctrl)) }
    }

    unsafe extern "system" fn handler_ctrl_release(this_ctrl: *mut c_void) -> u32 {
        unsafe { handler_release_impl(ImportDialogEventHandler::from_ctrl_ptr(this_ctrl)) }
    }

    /// Mirrors CapCut 10.1 `VECreator.dll` `0x1835737b0`: enables `"Import folder"` (`0x259`)
    /// iff at least one item is selected in the Explorer view and EVERY selected item has both
    /// `SFGAO_FOLDER` and `SFGAO_FILESYSTEM`; otherwise keeps it visible and disabled.
    unsafe fn update_import_folder_button_state(pfd: *mut c_void) {
        if pfd.is_null() {
            return;
        }
        unsafe {
            let pfdc = com_query_interface(pfd, &IID_IFILE_DIALOG_CUSTOMIZE);
            if pfdc.is_null() {
                return;
            }
            let mut all_folders = false;
            let mut pfv2: *mut c_void = std::ptr::null_mut();
            if IUnknown_QueryService(pfd, &SID_SFOLDER_VIEW, &IID_IFOLDER_VIEW2, &mut pfv2) >= 0
                && !pfv2.is_null()
            {
                let fv_vtbl = *(pfv2 as *const *const *const c_void);
                let get_selection: unsafe extern "system" fn(
                    *mut c_void,
                    i32,
                    *mut *mut c_void,
                ) -> i32 = std::mem::transmute(*fv_vtbl.add(32));
                let mut psia: *mut c_void = std::ptr::null_mut();
                let hr = get_selection(pfv2, 0, &mut psia);
                com_release(pfv2);

                if hr >= 0 && !psia.is_null() {
                    let arr_vtbl = *(psia as *const *const *const c_void);
                    let get_count: unsafe extern "system" fn(*mut c_void, *mut u32) -> i32 =
                        std::mem::transmute(*arr_vtbl.add(7));
                    let get_item_at: unsafe extern "system" fn(
                        *mut c_void,
                        u32,
                        *mut *mut c_void,
                    ) -> i32 = std::mem::transmute(*arr_vtbl.add(8));

                    let mut count = 0_u32;
                    if get_count(psia, &mut count) >= 0 && count > 0 {
                        let mut any_checked = false;
                        all_folders = true;
                        for idx in 0..count {
                            let mut p_item: *mut c_void = std::ptr::null_mut();
                            if get_item_at(psia, idx, &mut p_item) < 0 || p_item.is_null() {
                                continue;
                            }
                            any_checked = true;
                            let item_vtbl = *(p_item as *const *const *const c_void);
                            let get_attributes: unsafe extern "system" fn(
                                *mut c_void,
                                u32,
                                *mut u32,
                            ) -> i32 = std::mem::transmute(*item_vtbl.add(6));
                            let mut attr = 0_u32;
                            let is_folder =
                                get_attributes(p_item, SFGAO_FOLDER, &mut attr) == S_OK;
                            let is_fs = is_folder
                                && get_attributes(p_item, SFGAO_FILESYSTEM, &mut attr) == S_OK;
                            com_release(p_item);
                            if !is_fs {
                                all_folders = false;
                                break;
                            }
                        }
                        if !any_checked {
                            all_folders = false;
                        }
                    }
                    com_release(psia);
                }
            }

            let c_vtbl = *(pfdc as *const *const *const c_void);
            let set_control_state: unsafe extern "system" fn(*mut c_void, u32, u32) -> i32 =
                std::mem::transmute(*c_vtbl.add(14));
            let state = if all_folders {
                CDCS_ENABLEDVISIBLE
            } else {
                CDCS_VISIBLE
            };
            let _ = set_control_state(pfdc, MEDIA_IMPORT_FOLDER_BUTTON_ID, state);
            com_release(pfdc);
        }
    }

    unsafe extern "system" fn handler_on_file_ok(_this: *mut c_void, _pfd: *mut c_void) -> i32 {
        S_OK
    }

    unsafe extern "system" fn handler_on_folder_changing(
        _this: *mut c_void,
        _pfd: *mut c_void,
        _psi_folder: *mut c_void,
    ) -> i32 {
        S_OK
    }

    unsafe extern "system" fn handler_on_folder_change(
        _this: *mut c_void,
        pfd: *mut c_void,
    ) -> i32 {
        unsafe { update_import_folder_button_state(pfd) };
        S_OK
    }

    unsafe extern "system" fn handler_on_selection_change(
        _this: *mut c_void,
        pfd: *mut c_void,
    ) -> i32 {
        unsafe { update_import_folder_button_state(pfd) };
        S_OK
    }

    unsafe extern "system" fn handler_on_share_violation(
        _this: *mut c_void,
        _pfd: *mut c_void,
        _psi: *mut c_void,
        _p_response: *mut u32,
    ) -> i32 {
        E_NOTIMPL
    }

    unsafe extern "system" fn handler_on_type_change(
        _this: *mut c_void,
        _pfd: *mut c_void,
    ) -> i32 {
        S_OK
    }

    unsafe extern "system" fn handler_on_overwrite(
        _this: *mut c_void,
        _pfd: *mut c_void,
        _psi: *mut c_void,
        _p_response: *mut u32,
    ) -> i32 {
        E_NOTIMPL
    }

    unsafe extern "system" fn handler_on_item_selected(
        _this_ctrl: *mut c_void,
        _pfdc: *mut c_void,
        _dw_id_ctl: u32,
        _dw_id_item: u32,
    ) -> i32 {
        E_NOTIMPL
    }

    /// Mirrors CapCut 10.1 `VECreator.dll` `0x186ddd020`: when `"Import folder"` (`0x259`) is
    /// clicked, reads the selected folder path(s) via `IFolderView2::GetSelection(TRUE)` and
    /// immediately closes the dialog with `IFileDialog::Close(S_OK)`.
    unsafe extern "system" fn handler_on_button_clicked(
        this_ctrl: *mut c_void,
        pfdc: *mut c_void,
        dw_id_ctl: u32,
    ) -> i32 {
        if pfdc.is_null() {
            return S_OK;
        }
        unsafe {
            let pfd = com_query_interface(pfdc, &IID_IFILE_DIALOG);
            if pfd.is_null() {
                return S_OK;
            }
            if dw_id_ctl == MEDIA_IMPORT_FOLDER_BUTTON_ID {
                let this = ImportDialogEventHandler::from_ctrl_ptr(this_ctrl);
                let mut pfv2: *mut c_void = std::ptr::null_mut();
                if IUnknown_QueryService(pfdc, &SID_SFOLDER_VIEW, &IID_IFOLDER_VIEW2, &mut pfv2)
                    >= 0
                    && !pfv2.is_null()
                {
                    let fv_vtbl = *(pfv2 as *const *const *const c_void);
                    let get_selection: unsafe extern "system" fn(
                        *mut c_void,
                        i32,
                        *mut *mut c_void,
                    ) -> i32 = std::mem::transmute(*fv_vtbl.add(32));
                    let mut psia: *mut c_void = std::ptr::null_mut();
                    let hr = get_selection(pfv2, 1, &mut psia);
                    com_release(pfv2);

                    if hr >= 0 && !psia.is_null() {
                        let paths = read_shell_item_array_paths(psia, false);
                        com_release(psia);
                        if let Ok(mut guard) = (*this).captured_paths.lock() {
                            *guard = paths;
                        }
                    }
                }
                let fd_vtbl = *(pfd as *const *const *const c_void);
                let close: unsafe extern "system" fn(*mut c_void, i32) -> i32 =
                    std::mem::transmute(*fd_vtbl.add(23));
                let _ = close(pfd, S_OK);
            }
            com_release(pfd);
        }
        S_OK
    }

    unsafe extern "system" fn handler_on_check_button_toggled(
        _this_ctrl: *mut c_void,
        _pfdc: *mut c_void,
        _dw_id_ctl: u32,
        _b_checked: i32,
    ) -> i32 {
        E_NOTIMPL
    }

    unsafe extern "system" fn handler_on_control_activating(
        _this_ctrl: *mut c_void,
        _pfdc: *mut c_void,
        _dw_id_ctl: u32,
    ) -> i32 {
        E_NOTIMPL
    }

    /// Creates and configures a modern Windows `IFileOpenDialog` (`CLSID_FileOpenDialog`),
    /// optionally attaching CapCut 10.1's `"Import folder"` custom button (`0x259`).
    unsafe fn create_configured_dialog(
        title: &str,
        filters: &[(&str, &str)],
        client_guid: Option<&Guid>,
        enable_import_folder: bool,
    ) -> Option<*mut c_void> {
        unsafe {
            let mut p_dlg: *mut c_void = std::ptr::null_mut();
            let hr = CoCreateInstance(
                &CLSID_FILE_OPEN_DIALOG,
                std::ptr::null_mut(),
                CLSCTX_INPROC_SERVER,
                &IID_IFILE_OPEN_DIALOG,
                &mut p_dlg,
            );
            if hr < 0 || p_dlg.is_null() {
                return None;
            }
            let vtbl = *(p_dlg as *const *const *const c_void);
            let set_file_types: unsafe extern "system" fn(
                *mut c_void,
                u32,
                *const ComdlgFilterSpec,
            ) -> i32 = std::mem::transmute(*vtbl.add(4));
            let set_file_type_index: unsafe extern "system" fn(*mut c_void, u32) -> i32 =
                std::mem::transmute(*vtbl.add(5));
            let set_options: unsafe extern "system" fn(*mut c_void, u32) -> i32 =
                std::mem::transmute(*vtbl.add(9));
            let get_options: unsafe extern "system" fn(*mut c_void, *mut u32) -> i32 =
                std::mem::transmute(*vtbl.add(10));
            let set_title: unsafe extern "system" fn(*mut c_void, *const u16) -> i32 =
                std::mem::transmute(*vtbl.add(17));
            let set_client_guid: unsafe extern "system" fn(*mut c_void, *const Guid) -> i32 =
                std::mem::transmute(*vtbl.add(24));

            if let Some(guid) = client_guid {
                let _ = set_client_guid(p_dlg, guid);
            }
            let mut opts = 0_u32;
            let _ = get_options(p_dlg, &mut opts);
            let extra_opts = if enable_import_folder {
                // Exact CapCut 10.1 (`VECreator.dll` `0x186a1afcb`): `FOS_ALLOWMULTISELECT |
                // FOS_FORCEFILESYSTEM` plus `FOS_NOCHANGEDIR` so cwd never mutates.
                FOS_FORCEFILESYSTEM | FOS_ALLOWMULTISELECT | FOS_NOCHANGEDIR
            } else {
                FOS_FORCEFILESYSTEM
                    | FOS_ALLOWMULTISELECT
                    | FOS_PATHMUSTEXIST
                    | FOS_FILEMUSTEXIST
                    | FOS_NOCHANGEDIR
            };
            let _ = set_options(p_dlg, opts | extra_opts);

            if enable_import_folder {
                let pfdc = com_query_interface(p_dlg, &IID_IFILE_DIALOG_CUSTOMIZE);
                if !pfdc.is_null() {
                    let c_vtbl = *(pfdc as *const *const *const c_void);
                    let add_push_button: unsafe extern "system" fn(
                        *mut c_void,
                        u32,
                        *const u16,
                    ) -> i32 = std::mem::transmute(*c_vtbl.add(5));
                    let set_control_state: unsafe extern "system" fn(
                        *mut c_void,
                        u32,
                        u32,
                    ) -> i32 = std::mem::transmute(*c_vtbl.add(14));
                    let label_w = to_wide_nul(MEDIA_IMPORT_FOLDER_BUTTON_LABEL);
                    let _ = add_push_button(pfdc, MEDIA_IMPORT_FOLDER_BUTTON_ID, label_w.as_ptr());
                    let _ = set_control_state(pfdc, MEDIA_IMPORT_FOLDER_BUTTON_ID, CDCS_VISIBLE);
                    com_release(pfdc);
                }
            }

            let wide_pairs: Vec<(Vec<u16>, Vec<u16>)> = filters
                .iter()
                .map(|(n, s)| (to_wide_nul(n), to_wide_nul(s)))
                .collect();
            let specs: Vec<ComdlgFilterSpec> = wide_pairs
                .iter()
                .map(|(n, s)| ComdlgFilterSpec {
                    psz_name: n.as_ptr(),
                    psz_spec: s.as_ptr(),
                })
                .collect();
            if !specs.is_empty() {
                let _ = set_file_types(p_dlg, specs.len() as u32, specs.as_ptr());
                let _ = set_file_type_index(p_dlg, 1);
            }

            let title_w = to_wide_nul(title);
            let _ = set_title(p_dlg, title_w.as_ptr());
            Some(p_dlg)
        }
    }

    /// Direct modern `IFileOpenDialog` picker (2.4× faster than legacy `GetOpenFileNameW` and
    /// free of the 32 KB multi-select buffer cap).
    pub(super) fn pick_files_ifileopendialog(
        owner_hwnd: isize,
        title: &str,
        filters: &[(&str, &str)],
        client_guid: Option<&Guid>,
    ) -> Vec<PathBuf> {
        enable_windows_dark_mode_for_app();
        unsafe {
            let co_hr = CoInitializeEx(
                std::ptr::null_mut(),
                COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE,
            );
            let must_uninit = co_hr == 0 || co_hr == 1;
            let mut out = Vec::new();
            if let Some(p_dlg) = create_configured_dialog(title, filters, client_guid, false) {
                let _theme_hook = DirectDialogThemeHook::install();
                let vtbl = *(p_dlg as *const *const *const c_void);
                let show: unsafe extern "system" fn(*mut c_void, isize) -> i32 =
                    std::mem::transmute(*vtbl.add(3));
                if show(p_dlg, owner_hwnd) >= 0 {
                    out = read_dialog_results(p_dlg);
                }
                drop(_theme_hook);
                com_release(p_dlg);
            }
            if must_uninit {
                CoUninitialize();
            }
            out
        }
    }

    // -------------------------------------------------------------------------
    // Strictly On-Demand `IFileOpenDialog` (dedicated STA worker, zero idle Explorer RAM)
    // -------------------------------------------------------------------------

    struct RevealRequest {
        owner_hwnd: isize,
        tx: mpsc::Sender<MediaImportEvent>,
        ctx: egui::Context,
        existing_path_keys: Vec<String>,
    }

    struct MediaDialogState {
        worker_started: bool,
        active_dlg_hwnd: isize,
        visible_active: bool,
        pending_open: Option<RevealRequest>,
        shutting_down: bool,
    }

    struct OnDemandMediaDialog {
        state: Mutex<MediaDialogState>,
        cv: Condvar,
    }

    static ON_DEMAND_DIALOG: OnceLock<OnDemandMediaDialog> = OnceLock::new();

    fn dialog_slot() -> &'static OnDemandMediaDialog {
        ON_DEMAND_DIALOG.get_or_init(|| OnDemandMediaDialog {
            state: Mutex::new(MediaDialogState {
                worker_started: false,
                active_dlg_hwnd: 0,
                visible_active: false,
                pending_open: None,
                shutting_down: false,
            }),
            cv: Condvar::new(),
        })
    }

    fn ensure_worker_started() {
        let slot = dialog_slot();
        let mut guard = slot.state.lock().unwrap_or_else(|e| e.into_inner());
        if guard.worker_started || guard.shutting_down {
            return;
        }
        guard.worker_started = true;
        drop(guard);

        let _ = std::thread::Builder::new()
            .name("alur-media-file-dialog-sta".to_owned())
            .spawn(on_demand_worker_loop);
    }

    fn on_demand_worker_loop() {
        enable_windows_dark_mode_for_app();
        #[link(name = "ole32")]
        unsafe extern "system" {
            fn CoFreeUnusedLibraries();
        }
        // SAFETY: Dedicated STA thread owning its COM apartment; `IFileOpenDialog` is created
        // strictly on demand and released immediately upon close.
        unsafe {
            let co_hr = CoInitializeEx(
                std::ptr::null_mut(),
                COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE,
            );
            let must_uninit = co_hr == 0 || co_hr == 1;
            let slot = dialog_slot();

            loop {
                let req = {
                    let mut guard = slot.state.lock().unwrap_or_else(|e| e.into_inner());
                    loop {
                        if guard.shutting_down {
                            break None;
                        }
                        if let Some(req) = guard.pending_open.take() {
                            break Some(req);
                        }
                        guard = slot.cv.wait(guard).unwrap_or_else(|e| e.into_inner());
                    }
                };

                let Some(req) = req else {
                    break;
                };

                let paths = show_dialog_once(req.owner_hwnd);
                {
                    let mut guard = slot.state.lock().unwrap_or_else(|e| e.into_inner());
                    guard.visible_active = false;
                    guard.active_dlg_hwnd = 0;
                }
                // Release idle COM in-proc servers promptly after closing Explorer dialog.
                CoFreeUnusedLibraries();

                if !paths.is_empty() {
                    std::thread::spawn(move || {
                        ingest_media_paths_staged(
                            paths,
                            req.existing_path_keys,
                            req.tx,
                            req.ctx,
                        );
                    });
                }
            }

            if must_uninit {
                CoUninitialize();
            }
        }
    }

    unsafe fn show_dialog_once(owner_hwnd: isize) -> Vec<PathBuf> {
        unsafe {
            let Some(p_dlg) = create_configured_dialog(
                MEDIA_DIALOG_TITLE,
                MEDIA_DIALOG_FILTERS,
                Some(&GUID_ALUR_MEDIA_OPEN_DIALOG),
                true,
            ) else {
                return Vec::new();
            };

            let vtbl = *(p_dlg as *const *const *const c_void);
            let show: unsafe extern "system" fn(*mut c_void, isize) -> i32 =
                std::mem::transmute(*vtbl.add(3));
            let advise: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut u32) -> i32 =
                std::mem::transmute(*vtbl.add(7));
            let unadvise: unsafe extern "system" fn(*mut c_void, u32) -> i32 =
                std::mem::transmute(*vtbl.add(8));

            let captured_paths = Arc::new(Mutex::new(Vec::<PathBuf>::new()));
            let handler = ImportDialogEventHandler::new_raw(Arc::clone(&captured_paths));
            let mut advise_cookie = 0_u32;
            let advised = advise(p_dlg, handler.cast(), &mut advise_cookie) >= 0;

            let direct_hook = DirectDialogThemeHook::install();
            let hr = show(p_dlg, owner_hwnd);
            drop(direct_hook);
            let paths = if hr >= 0 {
                let folder_paths = captured_paths
                    .lock()
                    .map(|mut guard| std::mem::take(&mut *guard))
                    .unwrap_or_default();
                if !folder_paths.is_empty() {
                    folder_paths
                } else {
                    read_dialog_results(p_dlg)
                }
            } else {
                Vec::new()
            };

            if advised && advise_cookie != 0 {
                let _ = unadvise(p_dlg, advise_cookie);
            }
            com_release(p_dlg);
            handler_events_release(handler.cast());
            paths
        }
    }

    pub(super) fn open_media_dialog_on_demand(
        owner_hwnd: isize,
        tx: mpsc::Sender<MediaImportEvent>,
        ctx: egui::Context,
        existing_path_keys: Vec<String>,
    ) {
        ensure_worker_started();
        let slot = dialog_slot();
        let already_open_hwnd = {
            let mut guard = slot.state.lock().unwrap_or_else(|e| e.into_inner());
            if guard.shutting_down {
                return;
            }
            if guard.visible_active {
                guard.active_dlg_hwnd
            } else {
                guard.visible_active = true;
                guard.pending_open = Some(RevealRequest {
                    owner_hwnd,
                    tx,
                    ctx,
                    existing_path_keys,
                });
                slot.cv.notify_all();
                0
            }
        };

        if already_open_hwnd != 0 {
            // SAFETY: Valid Win32 HWND of the already-open dialog.
            unsafe {
                SetForegroundWindow(already_open_hwnd);
            }
        }
    }

    pub(super) fn shutdown_media_dialog() {
        let Some(slot) = ON_DEMAND_DIALOG.get() else {
            return;
        };
        let close_hwnd = {
            let mut guard = slot.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.shutting_down = true;
            slot.cv.notify_all();
            guard.active_dlg_hwnd
        };
        if close_hwnd != 0 {
            // SAFETY: Cleanly closes any open dialog before process teardown.
            unsafe {
                PostMessageW(close_hwnd, WM_CLOSE, 0, 0);
            }
        }
    }

    #[cfg(test)]
    pub(super) fn test_create_event_handler(
        captured_paths: Arc<Mutex<Vec<PathBuf>>>,
    ) -> *mut c_void {
        ImportDialogEventHandler::new_raw(captured_paths).cast()
    }

    #[cfg(test)]
    pub(super) unsafe fn test_verify_event_handler_qi_and_release(events_ptr: *mut c_void) {
        unsafe {
            let mut ctrl_ptr: *mut c_void = std::ptr::null_mut();
            let hr_ctrl =
                handler_events_qi(events_ptr, &IID_IFILE_DIALOG_CONTROL_EVENTS, &mut ctrl_ptr);
            assert_eq!(hr_ctrl, S_OK);
            assert!(!ctrl_ptr.is_null());
            assert_eq!(
                (ctrl_ptr as usize) - (events_ptr as usize),
                std::mem::offset_of!(ImportDialogEventHandler, control_events_vtbl)
            );

            // Round-trip QI from the secondary `IFileDialogControlEvents` interface back to
            // `IFileDialogEvents` and verify unknown IIDs return `E_NOINTERFACE`.
            let mut back_ptr: *mut c_void = std::ptr::null_mut();
            let hr_back = handler_ctrl_qi(ctrl_ptr, &IID_IFILE_DIALOG_EVENTS, &mut back_ptr);
            assert_eq!(hr_back, S_OK);
            assert_eq!(back_ptr, events_ptr);

            let mut unknown_ptr: *mut c_void = std::ptr::null_mut();
            let hr_unk = handler_ctrl_qi(ctrl_ptr, &CLSID_FILE_OPEN_DIALOG, &mut unknown_ptr);
            assert_eq!(hr_unk, E_NOINTERFACE);
            assert!(unknown_ptr.is_null());

            // Release all 3 references cleanly (`back_ptr`, `ctrl_ptr`, initial `events_ptr`).
            assert_eq!(handler_events_release(back_ptr), 2);
            assert_eq!(handler_ctrl_release(ctrl_ptr), 1);
            assert_eq!(handler_events_release(events_ptr), 0);
        }
    }

    #[cfg(test)]
    pub(super) fn test_verify_dark_mode_and_icon_helpers() {
        enable_windows_dark_mode_for_app();
        enable_windows_dark_mode_for_app();
        let _ = load_embedded_app_icons();
        // SAFETY: Passing `0` is explicitly a safe no-op guard.
        unsafe {
            apply_dialog_dark_mode_and_icon(0);
        }
    }
}

#[cfg(target_os = "windows")]
mod win_wic {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    use eframe::egui;

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    const CLSCTX_INPROC_SERVER: u32 = 0x1;
    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    const COINIT_DISABLE_OLE1DDE: u32 = 0x4;
    const GENERIC_READ: u32 = 0x8000_0000;
    const WIC_DECODE_METADATA_CACHE_ON_DEMAND: u32 = 0;
    const WIC_BITMAP_DITHER_TYPE_NONE: u32 = 0;
    const WIC_BITMAP_PALETTE_TYPE_CUSTOM: u32 = 0;
    const WIC_BITMAP_INTERPOLATION_MODE_FANT: u32 = 3;

    const CLSID_WIC_IMAGING_FACTORY: Guid = Guid {
        data1: 0xCACA_F262,
        data2: 0x9370,
        data3: 0x4615,
        data4: [0xA1, 0x3B, 0x9F, 0x55, 0x39, 0xDA, 0x4C, 0x0A],
    };
    const IID_IWIC_IMAGING_FACTORY: Guid = Guid {
        data1: 0xEC5E_C8A9,
        data2: 0xC395,
        data3: 0x4314,
        data4: [0x9C, 0x77, 0x54, 0xD7, 0xA9, 0x35, 0xFF, 0x70],
    };
    const GUID_WIC_PIXEL_FORMAT_32BPP_RGBA: Guid = Guid {
        data1: 0xF5C7_AD2D,
        data2: 0x6A8D,
        data3: 0x43DD,
        data4: [0xA7, 0xA8, 0xA2, 0x99, 0x35, 0x26, 0x1A, 0xE9],
    };

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(pv_reserved: *mut c_void, dw_co_init: u32) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(
            rclsid: *const Guid,
            p_unk_outer: *mut c_void,
            dw_cls_context: u32,
            riid: *const Guid,
            ppv: *mut *mut c_void,
        ) -> i32;
    }

    unsafe fn release_com(ptr: *mut c_void) {
        if !ptr.is_null() {
            unsafe {
                let vtbl = *(ptr as *const *const *const c_void);
                let release: unsafe extern "system" fn(*mut c_void) -> u32 =
                    std::mem::transmute(*vtbl.add(2));
                release(ptr);
            }
        }
    }

    /// Decodes JPEG/PNG/BMP/WebP/GIF/TIFF images in-process via Windows Imaging Component (WIC)
    /// scaled to fit `max_edge`, eliminating `ffmpeg.exe` subprocess latency (~5-15ms vs ~150ms).
    pub(super) fn decode_photo_wic(path: &Path, max_edge: u32) -> Option<egui::ColorImage> {
        let wide: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        // SAFETY: Standard Win32 WIC COM pipeline with strict refcount cleanup on every branch.
        unsafe {
            let co_hr = CoInitializeEx(
                std::ptr::null_mut(),
                COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE,
            );
            let must_uninit = co_hr == 0 || co_hr == 1;

            let result = (|| -> Option<egui::ColorImage> {
                let mut factory: *mut c_void = std::ptr::null_mut();
                if CoCreateInstance(
                    &CLSID_WIC_IMAGING_FACTORY,
                    std::ptr::null_mut(),
                    CLSCTX_INPROC_SERVER,
                    &IID_IWIC_IMAGING_FACTORY,
                    &mut factory,
                ) < 0
                    || factory.is_null()
                {
                    return None;
                }

                let f_vtbl = *(factory as *const *const *const c_void);
                let create_decoder: unsafe extern "system" fn(
                    *mut c_void,
                    *const u16,
                    *const Guid,
                    u32,
                    u32,
                    *mut *mut c_void,
                ) -> i32 = std::mem::transmute(*f_vtbl.add(3));
                let create_converter: unsafe extern "system" fn(
                    *mut c_void,
                    *mut *mut c_void,
                ) -> i32 = std::mem::transmute(*f_vtbl.add(10));
                let create_scaler: unsafe extern "system" fn(
                    *mut c_void,
                    *mut *mut c_void,
                ) -> i32 = std::mem::transmute(*f_vtbl.add(11));

                let mut decoder: *mut c_void = std::ptr::null_mut();
                let mut frame: *mut c_void = std::ptr::null_mut();
                let mut scaler: *mut c_void = std::ptr::null_mut();
                let mut converter: *mut c_void = std::ptr::null_mut();

                let decoded = (|| -> Option<egui::ColorImage> {
                    if create_decoder(
                        factory,
                        wide.as_ptr(),
                        std::ptr::null(),
                        GENERIC_READ,
                        WIC_DECODE_METADATA_CACHE_ON_DEMAND,
                        &mut decoder,
                    ) < 0
                        || decoder.is_null()
                    {
                        return None;
                    }

                    let d_vtbl = *(decoder as *const *const *const c_void);
                    let get_frame: unsafe extern "system" fn(
                        *mut c_void,
                        u32,
                        *mut *mut c_void,
                    ) -> i32 = std::mem::transmute(*d_vtbl.add(13));
                    if get_frame(decoder, 0, &mut frame) < 0 || frame.is_null() {
                        return None;
                    }

                    let fr_vtbl = *(frame as *const *const *const c_void);
                    let get_size: unsafe extern "system" fn(
                        *mut c_void,
                        *mut u32,
                        *mut u32,
                    ) -> i32 = std::mem::transmute(*fr_vtbl.add(3));
                    let (mut src_w, mut src_h) = (0_u32, 0_u32);
                    if get_size(frame, &mut src_w, &mut src_h) < 0
                        || src_w == 0
                        || src_h == 0
                        || src_w > 32_768
                        || src_h > 32_768
                    {
                        return None;
                    }

                    let (dst_w, dst_h, source_for_conv) = if src_w.max(src_h) > max_edge {
                        let scale = max_edge as f64 / src_w.max(src_h) as f64;
                        let tw = ((src_w as f64 * scale).round() as u32).max(1);
                        let th = ((src_h as f64 * scale).round() as u32).max(1);
                        if create_scaler(factory, &mut scaler) < 0 || scaler.is_null() {
                            return None;
                        }
                        let sc_vtbl = *(scaler as *const *const *const c_void);
                        let sc_init: unsafe extern "system" fn(
                            *mut c_void,
                            *mut c_void,
                            u32,
                            u32,
                            u32,
                        ) -> i32 = std::mem::transmute(*sc_vtbl.add(8));
                        if sc_init(scaler, frame, tw, th, WIC_BITMAP_INTERPOLATION_MODE_FANT) < 0 {
                            return None;
                        }
                        (tw, th, scaler)
                    } else {
                        (src_w, src_h, frame)
                    };

                    if create_converter(factory, &mut converter) < 0 || converter.is_null() {
                        return None;
                    }
                    let c_vtbl = *(converter as *const *const *const c_void);
                    let conv_init: unsafe extern "system" fn(
                        *mut c_void,
                        *mut c_void,
                        *const Guid,
                        u32,
                        *mut c_void,
                        f64,
                        u32,
                    ) -> i32 = std::mem::transmute(*c_vtbl.add(8));
                    let copy_pixels: unsafe extern "system" fn(
                        *mut c_void,
                        *const c_void,
                        u32,
                        u32,
                        *mut u8,
                    ) -> i32 = std::mem::transmute(*c_vtbl.add(7));

                    if conv_init(
                        converter,
                        source_for_conv,
                        &GUID_WIC_PIXEL_FORMAT_32BPP_RGBA,
                        WIC_BITMAP_DITHER_TYPE_NONE,
                        std::ptr::null_mut(),
                        0.0,
                        WIC_BITMAP_PALETTE_TYPE_CUSTOM,
                    ) < 0
                    {
                        return None;
                    }

                    let stride = dst_w.checked_mul(4)?;
                    let buf_len = (stride as usize).checked_mul(dst_h as usize)?;
                    let mut rgba = vec![0u8; buf_len];
                    if copy_pixels(
                        converter,
                        std::ptr::null(),
                        stride,
                        buf_len as u32,
                        rgba.as_mut_ptr(),
                    ) < 0
                    {
                        return None;
                    }
                    Some(egui::ColorImage::from_rgba_unmultiplied(
                        [dst_w as usize, dst_h as usize],
                        &rgba,
                    ))
                })();

                release_com(converter);
                release_com(scaler);
                release_com(frame);
                release_com(decoder);
                release_com(factory);
                decoded
            })();

            if must_uninit {
                CoUninitialize();
            }
            result
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn capcut_10_1_media_dialog_filter_matches_rea_specification() {
        assert_eq!(MEDIA_DIALOG_TITLE, "Select a media resource");
        assert_eq!(MEDIA_IMPORT_FOLDER_BUTTON_ID, 0x259);
        assert_eq!(MEDIA_IMPORT_FOLDER_BUTTON_LABEL, "Import folder");
        assert_eq!(
            MEDIA_DIALOG_FILTERS.len(),
            1,
            "CapCut 10.1 SetFileTypes passes a single Media files filter entry"
        );
        assert!(
            MEDIA_DIALOG_FILTER_NAME.starts_with("Media files (*.mpg;*.f4v;*.mov;"),
            "unexpected filter prefix: {MEDIA_DIALOG_FILTER_NAME}"
        );
        assert_eq!(
            MEDIA_DIALOG_FILTER_NAME,
            format!("Media files ({MEDIA_DIALOG_FILTER_SPEC})")
        );
        let expected_spec = CAPCUT_MEDIA_EXTENSIONS
            .iter()
            .map(|ext| format!("*.{ext}"))
            .collect::<Vec<_>>()
            .join(";");
        assert_eq!(MEDIA_DIALOG_FILTER_SPEC, expected_spec);
    }

    #[test]
    fn expand_import_paths_walks_folders_recursively_and_filters_media() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("alur_import_folder_test_{nanos}"));
        let nested = root.join("SubFolder");
        let hidden_dir = root.join(".hidden");
        std::fs::create_dir_all(&nested).expect("create nested dir");
        std::fs::create_dir_all(&hidden_dir).expect("create hidden dir");

        let direct_file = root.join("01_clip.MP4");
        let nested_photo = nested.join("02_still.heic");
        let nested_audio = nested.join("03_voice.opus");
        let unsupported_txt = nested.join("notes.txt");
        let hidden_dotfile = root.join(".secret.mp4");
        let hidden_subdir_video = hidden_dir.join("ignored.mp4");
        for p in [
            &direct_file,
            &nested_photo,
            &nested_audio,
            &unsupported_txt,
            &hidden_dotfile,
            &hidden_subdir_video,
        ] {
            std::fs::write(p, b"test").expect("write test fixture");
        }

        // Expanding the folder recursively collects only supported, non-hidden media files.
        let from_folder = expand_import_paths(vec![root.clone()]);
        assert_eq!(
            from_folder,
            vec![
                direct_file.clone(),
                nested_photo.clone(),
                nested_audio.clone()
            ]
        );

        // Directly selecting a single file keeps it intact without altering it.
        let from_direct = expand_import_paths(vec![direct_file.clone()]);
        assert_eq!(from_direct, vec![direct_file]);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn com_import_dialog_event_handler_qi_and_refcount_are_sound() {
        use std::sync::{Arc, Mutex};

        let captured = Arc::new(Mutex::new(Vec::<PathBuf>::new()));
        // SAFETY: Exercising our own COM vtable QI/AddRef/Release lifecycle on a stack test.
        unsafe {
            let raw = win_dialog::test_create_event_handler(Arc::clone(&captured));
            assert!(!raw.is_null());
            win_dialog::test_verify_event_handler_qi_and_release(raw);
        }
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_dark_mode_and_dialog_icon_helpers_are_idempotent() {
        enable_windows_dark_mode_for_app();
        win_dialog::test_verify_dark_mode_and_icon_helpers();
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn wic_photo_decoder_decodes_png_in_process_without_ffmpeg() {
        let logo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("docs")
            .join("logo.png");
        let img = win_wic::decode_photo_wic(&logo, 1440).expect("WIC should decode docs/logo.png");
        let [w, h] = img.resolution();
        assert!(w >= 16 && h >= 16, "unexpected logo dimensions {w}x{h}");
        // Verify downscale cap works cleanly too.
        let scaled = win_wic::decode_photo_wic(&logo, 64).expect("WIC scaler should downscale");
        let [sw, sh] = scaled.resolution();
        assert!(sw.max(sh) <= 64 && sw > 0 && sh > 0);
    }

    #[test]
    fn ffmpeg_import_gate_strictly_bounds_concurrency_to_limit() {
        use std::sync::atomic::AtomicUsize;

        let gate = Arc::new(FfmpegImportGate::new(MAX_CONCURRENT_IMPORT_FFMPEG));
        let current = Arc::new(AtomicUsize::new(0));
        let peak = Arc::new(AtomicUsize::new(0));
        let completed = Arc::new(AtomicUsize::new(0));

        let mut handles = Vec::new();
        for _ in 0..8 {
            let g = Arc::clone(&gate);
            let cur = Arc::clone(&current);
            let pk = Arc::clone(&peak);
            let done = Arc::clone(&completed);
            handles.push(std::thread::spawn(move || {
                let _permit = g.acquire();
                let now = cur.fetch_add(1, Ordering::SeqCst) + 1;
                pk.fetch_max(now, Ordering::SeqCst);
                std::thread::sleep(std::time::Duration::from_millis(8));
                cur.fetch_sub(1, Ordering::SeqCst);
                done.fetch_add(1, Ordering::SeqCst);
            }));
        }
        for h in handles {
            h.join().expect("gate worker thread");
        }
        assert_eq!(completed.load(Ordering::SeqCst), 8);
        assert_eq!(current.load(Ordering::SeqCst), 0);
        assert!(
            peak.load(Ordering::SeqCst) <= MAX_CONCURRENT_IMPORT_FFMPEG,
            "peak concurrency {} exceeded limit {}",
            peak.load(Ordering::SeqCst),
            MAX_CONCURRENT_IMPORT_FFMPEG
        );
        assert_eq!(
            *gate.active.lock().unwrap(),
            0,
            "all permits must be released on drop"
        );
    }
}
