//! Native Windows screen capture, DirectShow device discovery, filmstrip extraction,
//! and frame-accurate trim/export engine backing AlurStudio's CapCut 10.0-matched
//! built-in Screen Recorder.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use media::decode::decode_video_frame_at;
use media::probe::{fit_even_dimensions, probe_with_ffprobe};
use media::{RgbaFrame, hidden_command};
use timeline::{SCREEN_RECORD_DEFAULT_FPS, ScreenRecordRect, ScreenRecordTrimRange};

/// Discovered Windows DirectShow video & audio capture devices.
#[derive(Debug, Clone, Default)]
pub(crate) struct DshowDeviceInventory {
    pub cameras: Vec<String>,
    pub microphones: Vec<String>,
}

/// Metadata for a finished, finalized screen recording MP4 file.
#[derive(Debug, Clone)]
pub(crate) struct CompletedRecording {
    pub path: PathBuf,
    pub duration_secs: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f32,
}

/// Active FFmpeg `gdigrab` screen capture session supporting multi-segment Pause/Resume
/// and graceful `q\n` shutdown so MP4 `moov` atoms are always written cleanly.
pub(crate) struct ScreenCaptureSession {
    phys_rect: ScreenRecordRect,
    fps: u32,
    mic_device: Option<String>,
    session_dir: PathBuf,
    final_path: PathBuf,
    segments: Vec<PathBuf>,
    active_child: Option<Child>,
    active_segment: Option<PathBuf>,
    next_segment_idx: usize,
}

impl ScreenCaptureSession {
    /// Starts recording the given logical capture rect at display scale `ppp`.
    pub(crate) fn start(
        logical_rect: ScreenRecordRect,
        ppp: f32,
        mic_device: Option<String>,
    ) -> Result<Self, String> {
        let (screen_pw, screen_ph) = primary_screen_size_physical();
        let scale = ppp.clamp(0.5, 4.0) as f64;
        let phys_rect = timeline::clamp_even_capture_rect(
            logical_rect.x as f64 * scale,
            logical_rect.y as f64 * scale,
            logical_rect.w as f64 * scale,
            logical_rect.h as f64 * scale,
            screen_pw as f64,
            screen_ph as f64,
        );

        let recordings_root = recordings_storage_dir();
        std::fs::create_dir_all(&recordings_root)
            .map_err(|e| format!("Could not create recordings folder: {e}"))?;

        let stamp = unix_millis();
        let session_dir = recordings_root.join(format!(".session_{stamp}"));
        std::fs::create_dir_all(&session_dir)
            .map_err(|e| format!("Could not create capture session folder: {e}"))?;
        let final_path = recordings_root.join(format!("screen_{stamp}.mp4"));

        let mut session = Self {
            phys_rect,
            fps: SCREEN_RECORD_DEFAULT_FPS,
            mic_device,
            session_dir,
            final_path,
            segments: Vec::new(),
            active_child: None,
            active_segment: None,
            next_segment_idx: 0,
        };
        session.spawn_next_segment()?;
        Ok(session)
    }

    /// Gracefully stops the currently recording FFmpeg segment and keeps it for later concat.
    pub(crate) fn pause(&mut self) -> Result<(), String> {
        self.stop_active_segment()
    }

    /// Starts a new recording segment after a pause.
    pub(crate) fn resume(&mut self) -> Result<(), String> {
        if self.active_child.is_some() {
            return Ok(());
        }
        self.spawn_next_segment()
    }

    /// Gracefully stops recording, stitches multi-segment pauses into a single MP4, and probes metadata.
    pub(crate) fn finish(mut self) -> Result<CompletedRecording, String> {
        self.stop_active_segment()?;

        let valid_segments: Vec<PathBuf> = self
            .segments
            .iter()
            .filter(|p| std::fs::metadata(p).map(|m| m.len() > 512).unwrap_or(false))
            .cloned()
            .collect();

        if valid_segments.is_empty() {
            let _ = std::fs::remove_dir_all(&self.session_dir);
            return Err("Couldn't record: no video frames were captured.".to_string());
        }

        if valid_segments.len() == 1 {
            if std::fs::rename(&valid_segments[0], &self.final_path).is_err() {
                std::fs::copy(&valid_segments[0], &self.final_path)
                    .map_err(|e| format!("Failed to finalize screen recording: {e}"))?;
            }
        } else {
            let list_path = self.session_dir.join("concat_list.txt");
            let mut list_content = String::new();
            for seg in &valid_segments {
                let escaped = seg.to_string_lossy().replace('\\', "/").replace('\'', "'\\''");
                list_content.push_str(&format!("file '{escaped}'\n"));
            }
            std::fs::write(&list_path, list_content)
                .map_err(|e| format!("Failed to write concat manifest: {e}"))?;

            let status = hidden_command("ffmpeg")
                .args(["-y", "-hide_banner", "-loglevel", "error", "-f", "concat", "-safe", "0", "-i"])
                .arg(&list_path)
                .args(["-c", "copy", "-movflags", "+faststart"])
                .arg(&self.final_path)
                .status()
                .map_err(|e| format!("Failed to launch FFmpeg concat: {e}"))?;
            if !status.success() {
                return Err("Failed to merge paused screen recording segments.".to_string());
            }
        }

        let _ = std::fs::remove_dir_all(&self.session_dir);

        let (dur, w, h, fps) = probe_with_ffprobe(&self.final_path);
        Ok(CompletedRecording {
            path: self.final_path.clone(),
            duration_secs: dur.max(0.2),
            width: if w > 0 { w } else { self.phys_rect.w as u32 },
            height: if h > 0 { h } else { self.phys_rect.h as u32 },
            fps: if fps > 0.5 {
                fps
            } else {
                SCREEN_RECORD_DEFAULT_FPS as f32
            },
        })
    }

    /// Aborts the recording session and removes all temporary files.
    pub(crate) fn cancel(mut self) {
        if let Some(mut child) = self.active_child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = std::fs::remove_dir_all(&self.session_dir);
    }

    fn spawn_next_segment(&mut self) -> Result<(), String> {
        let seg_path = self
            .session_dir
            .join(format!("seg_{:03}.mp4", self.next_segment_idx));
        self.next_segment_idx += 1;

        let mut cmd = hidden_command("ffmpeg");
        cmd.args(["-y", "-hide_banner", "-loglevel", "error"]);

        #[cfg(target_os = "windows")]
        {
            cmd.args([
                "-f",
                "gdigrab",
                "-framerate",
                &self.fps.to_string(),
                "-draw_mouse",
                "1",
                "-offset_x",
                &self.phys_rect.x.to_string(),
                "-offset_y",
                &self.phys_rect.y.to_string(),
                "-video_size",
                &format!("{}x{}", self.phys_rect.w, self.phys_rect.h),
                "-i",
                "desktop",
            ]);
            if let Some(ref mic) = self.mic_device {
                if !mic.trim().is_empty() {
                    cmd.args(["-f", "dshow", "-i", &format!("audio={mic}")]);
                }
            }
        }

        #[cfg(not(target_os = "windows"))]
        {
            cmd.args([
                "-f",
                "lavfi",
                "-i",
                &format!(
                    "color=c=#18181b:s={}x{}:r={}",
                    self.phys_rect.w, self.phys_rect.h, self.fps
                ),
            ]);
        }

        cmd.args([
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-tune",
            "zerolatency",
            "-crf",
            "22",
            "-pix_fmt",
            "yuv420p",
        ]);
        if self.mic_device.as_deref().is_some_and(|m| !m.trim().is_empty()) {
            cmd.args(["-c:a", "aac", "-b:a", "128k"]);
        }
        cmd.args(["-movflags", "+faststart"])
            .arg(&seg_path)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        let child = cmd
            .spawn()
            .map_err(|e| format!("Couldn't start FFmpeg screen capture: {e}"))?;
        self.active_child = Some(child);
        self.active_segment = Some(seg_path);
        Ok(())
    }

    fn stop_active_segment(&mut self) -> Result<(), String> {
        let Some(mut child) = self.active_child.take() else {
            return Ok(());
        };
        let seg_path = self.active_segment.take();

        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(b"q\n");
            let _ = stdin.flush();
        }

        let deadline = Instant::now() + Duration::from_secs(6);
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(25));
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                }
            }
        }

        if let Some(path) = seg_path {
            self.segments.push(path);
        }
        Ok(())
    }
}

impl Drop for ScreenCaptureSession {
    fn drop(&mut self) {
        if let Some(mut child) = self.active_child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Exports the recorded video (full fast copy or frame-accurate trimmed re-encode) to `dest_path`.
pub(crate) fn export_trimmed_recording(
    src_path: &Path,
    dest_path: &Path,
    trim: ScreenRecordTrimRange,
) -> Result<PathBuf, String> {
    if let Some(parent) = dest_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Could not prepare destination folder: {e}"))?;
    }

    if !trim.needs_trim {
        if src_path != dest_path {
            std::fs::copy(src_path, dest_path)
                .map_err(|e| format!("Failed to save recording copy: {e}"))?;
        }
        return Ok(dest_path.to_path_buf());
    }

    let start = format!("{:.3}", trim.start_secs.max(0.0));
    let dur = format!("{:.3}", trim.trimmed_secs.max(0.1));
    let output = hidden_command("ffmpeg")
        .args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-ss",
            &start,
            "-i",
        ])
        .arg(src_path)
        .args([
            "-t",
            &dur,
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "20",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "128k",
            "-movflags",
            "+faststart",
        ])
        .arg(dest_path)
        .output()
        .map_err(|e| format!("Failed to invoke FFmpeg trim: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Trim export failed: {}", stderr.trim()));
    }
    Ok(dest_path.to_path_buf())
}

/// Decodes `count` evenly spaced thumbnails (`96×54`) for `RecordPlaybackWindow`'s filmstrip bar.
pub(crate) fn extract_filmstrip_thumbnails(
    path: &Path,
    duration_secs: f64,
    count: usize,
) -> Vec<RgbaFrame> {
    let n = count.clamp(1, 16);
    let dur = duration_secs.max(0.1);
    let mut frames = Vec::with_capacity(n);
    for i in 0..n {
        let frac = if n == 1 {
            0.0
        } else {
            (i as f64 + 0.5) / n as f64
        };
        let ts = (frac * dur).min((dur - 0.04).max(0.0));
        if let Some(frame) = decode_video_frame_at(path, ts, Some((96, 54))) {
            frames.push(frame);
        }
    }
    frames
}

/// Decodes a single preview frame for `RecordPlaybackWindow`'s 16:9 stage.
pub(crate) fn decode_review_preview_frame(
    path: &Path,
    time_secs: f64,
    src_w: u32,
    src_h: u32,
) -> Option<RgbaFrame> {
    let target = fit_even_dimensions(src_w, src_h, 720).or(Some((640, 360)));
    decode_video_frame_at(path, time_secs.max(0.0), target)
}

/// Enumerates Windows DirectShow camera & microphone devices without failing if none exist.
pub(crate) fn enumerate_dshow_devices() -> DshowDeviceInventory {
    let mut inv = DshowDeviceInventory::default();
    #[cfg(target_os = "windows")]
    {
        if let Ok(out) = hidden_command("ffmpeg")
            .args([
                "-hide_banner",
                "-list_devices",
                "true",
                "-f",
                "dshow",
                "-i",
                "dummy",
            ])
            .output()
        {
            let stderr = String::from_utf8_lossy(&out.stderr);
            inv = parse_dshow_device_list(&stderr);
        }
    }
    inv
}

/// Parses FFmpeg DirectShow `-list_devices true` output into camera and microphone lists.
pub(crate) fn parse_dshow_device_list(stderr: &str) -> DshowDeviceInventory {
    let mut inv = DshowDeviceInventory::default();
    for line in stderr.lines() {
        let trimmed = line.trim();
        if trimmed.contains("Alternative name") {
            continue;
        }
        let Some(first_q) = trimmed.find('"') else {
            continue;
        };
        let rest = &trimmed[first_q + 1..];
        let Some(end_q) = rest.find('"') else {
            continue;
        };
        let name = rest[..end_q].trim();
        if name.is_empty() {
            continue;
        }
        let after = &rest[end_q + 1..];
        if after.contains("(video)") {
            inv.cameras.push(name.to_string());
        } else if after.contains("(audio)") {
            inv.microphones.push(name.to_string());
        }
    }
    inv
}

/// Returns the default AlurStudio recordings folder (`%LOCALAPPDATA%\AlurStudio\User Data\Recordings`).
pub(crate) fn recordings_storage_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local)
            .join("AlurStudio")
            .join("User Data")
            .join("Recordings");
    }
    std::env::temp_dir().join("AlurStudioRecordings")
}

/// Returns the default folder for `RecordPlaybackWindow`'s `Download` button.
pub(crate) fn default_download_dir() -> String {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let dl = PathBuf::from(&profile).join("Downloads");
        if dl.exists() {
            return dl.to_string_lossy().into_owned();
        }
        let vids = PathBuf::from(&profile).join("Videos");
        if vids.exists() {
            return vids.to_string_lossy().into_owned();
        }
        return profile;
    }
    recordings_storage_dir().to_string_lossy().into_owned()
}

/// Generates a fresh CapCut-style recording filename (`screen_<unix_ms>.mp4`).
pub(crate) fn next_recording_filename() -> String {
    format!("screen_{}.mp4", unix_millis())
}

fn unix_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// Returns the primary display physical pixel dimensions `(width, height)`.
pub(crate) fn primary_screen_size_physical() -> (u32, u32) {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetSystemMetrics(n_index: i32) -> i32;
        }
        const SM_CXSCREEN: i32 = 0;
        const SM_CYSCREEN: i32 = 1;
        // SAFETY: `GetSystemMetrics` is a pure Win32 query with constant metric indices.
        let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        if w >= 320 && h >= 240 {
            return (w as u32, h as u32);
        }
    }
    (1920, 1080)
}

/// Returns the primary display logical dimensions `(width, height)` for `pixels_per_point`.
pub(crate) fn primary_screen_size_logical(ppp: f32) -> (f32, f32) {
    let (pw, ph) = primary_screen_size_physical();
    let scale = ppp.clamp(0.5, 4.0);
    (pw as f32 / scale, ph as f32 / scale)
}

/// Marks a top-level viewport window (found by unique title) with Win32
/// `WDA_EXCLUDEFROMCAPTURE` (`0x11`) so `gdigrab` & OBS exclude the overlay and control bar
/// from recorded video frames (matching CapCut 10.0 `VideoRecordPanel` / `RecordArea`).
#[cfg(target_os = "windows")]
pub(crate) fn set_window_exclude_from_capture(window_title: &str, last_hwnd: isize) -> isize {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowW(class_name: *const u16, window_name: *const u16) -> isize;
        fn SetWindowDisplayAffinity(hwnd: isize, dw_affinity: u32) -> i32;
    }

    let wide: Vec<u16> = OsStr::new(window_title)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `wide` is NUL-terminated UTF-16 alive for the duration of `FindWindowW`.
    let hwnd = unsafe { FindWindowW(std::ptr::null(), wide.as_ptr()) };
    if hwnd == 0 || hwnd == last_hwnd {
        return hwnd;
    }

    const WDA_EXCLUDEFROMCAPTURE: u32 = 0x0000_0011;
    // SAFETY: `hwnd` is a valid top-level window owned by the current process.
    unsafe {
        let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
    }
    hwnd
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn set_window_exclude_from_capture(_window_title: &str, last_hwnd: isize) -> isize {
    last_hwnd
}

/// Opens Windows Explorer with the saved recording file highlighted (`explorer /select,<path>`),
/// matching CapCut Desktop 10.0's post-Download behavior.
pub(crate) fn reveal_recording_in_explorer(path: &Path) {
    #[cfg(target_os = "windows")]
    {
        let win_path = path.to_string_lossy().replace('/', "\\");
        let _ = std::process::Command::new("explorer")
            .arg(format!("/select,{win_path}"))
            .spawn();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
    }
}

/// Returns the current global cursor position in logical screen pixels (`GetCursorPos / ppp`).
#[allow(dead_code)]
pub(crate) fn current_cursor_pos_logical(ppp: f32) -> Option<(f32, f32)> {
    #[cfg(target_os = "windows")]
    {
        #[repr(C)]
        #[derive(Default)]
        struct Point {
            x: i32,
            y: i32,
        }
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetCursorPos(lp_point: *mut Point) -> i32;
        }
        let mut pt = Point::default();
        // SAFETY: `pt` is a valid stack `POINT` struct.
        let ok = unsafe { GetCursorPos(&mut pt) };
        if ok != 0 {
            let scale = ppp.clamp(0.5, 4.0);
            return Some((pt.x as f32 / scale, pt.y as f32 / scale));
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = ppp;
    }
    None
}

/// Enumerates visible, non-cloaked top-level desktop windows in exact Windows Z-order
/// (front-most first) using `DWMWA_EXTENDED_FRAME_BOUNDS` (shadow-free exact frame bounds),
/// converted to logical screen pixels and excluding any window title in `skip_titles`.
/// Matches CapCut 10.0 `RegionSelectViewModel::refreshWindowArea` (`RecordArea.qml:109-201`).
#[allow(dead_code)]
pub(crate) fn enumerate_visible_desktop_windows(
    ppp: f32,
    skip_titles: &[&str],
) -> Vec<ScreenRecordRect> {
    #[cfg(target_os = "windows")]
    {
        use core::ffi::c_void;

        #[repr(C)]
        #[derive(Default, Clone, Copy)]
        struct WinRect {
            left: i32,
            top: i32,
            right: i32,
            bottom: i32,
        }

        #[link(name = "user32")]
        unsafe extern "system" {
            fn EnumWindows(
                lp_enum_func: unsafe extern "system" fn(isize, isize) -> i32,
                l_param: isize,
            ) -> i32;
            fn IsWindowVisible(hwnd: isize) -> i32;
            fn IsIconic(hwnd: isize) -> i32;
            fn GetWindowLongPtrW(hwnd: isize, n_index: i32) -> isize;
            fn GetWindowTextW(hwnd: isize, lp_string: *mut u16, n_max_count: i32) -> i32;
            fn GetClassNameW(hwnd: isize, lp_class_name: *mut u16, n_max_count: i32) -> i32;
            fn GetWindowRect(hwnd: isize, lp_rect: *mut WinRect) -> i32;
        }

        #[link(name = "dwmapi")]
        unsafe extern "system" {
            fn DwmGetWindowAttribute(
                hwnd: isize,
                dw_attribute: u32,
                pv_attribute: *mut c_void,
                cb_attribute: u32,
            ) -> i32;
        }

        struct EnumCtx<'a> {
            scale: f64,
            phys_w: i32,
            phys_h: i32,
            logical_w: f64,
            logical_h: f64,
            skip_titles: &'a [&'a str],
            out: Vec<ScreenRecordRect>,
        }

        unsafe extern "system" fn enum_cb(hwnd: isize, l_param: isize) -> i32 {
            // SAFETY: `l_param` points to the live stack `EnumCtx` inside `EnumWindows`.
            let ctx = unsafe { &mut *(l_param as *mut EnumCtx<'_>) };
            // SAFETY: `hwnd` is provided directly by Win32 `EnumWindows`.
            unsafe {
                if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
                    return 1;
                }
                const GWL_EXSTYLE: i32 = -20;
                const WS_EX_TOOLWINDOW: isize = 0x0000_0080;
                const WS_EX_NOACTIVATE: isize = 0x0800_0000;
                let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                if (ex_style & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE)) != 0 {
                    return 1;
                }

                // Skip Windows 10/11 cloaked UWP/shell windows (`DWMWA_CLOAKED = 14`).
                const DWMWA_CLOAKED: u32 = 14;
                let mut cloaked: u32 = 0;
                if DwmGetWindowAttribute(
                    hwnd,
                    DWMWA_CLOAKED,
                    (&mut cloaked as *mut u32).cast::<c_void>(),
                    std::mem::size_of::<u32>() as u32,
                ) == 0
                    && cloaked != 0
                {
                    return 1;
                }

                // Read window title & skip untitled system helpers or our own recorder overlays.
                let mut title_buf = [0u16; 256];
                let tlen = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
                if tlen <= 0 {
                    return 1;
                }
                let title = String::from_utf16_lossy(&title_buf[..tlen as usize]);
                if ctx.skip_titles.iter().any(|s| *s == title) {
                    return 1;
                }

                // Skip desktop wallpaper / taskbar / Windows shell chrome classes.
                let mut class_buf = [0u16; 128];
                let clen = GetClassNameW(hwnd, class_buf.as_mut_ptr(), class_buf.len() as i32);
                if clen > 0 {
                    let cls = String::from_utf16_lossy(&class_buf[..clen as usize]);
                    if matches!(
                        cls.as_str(),
                        "Progman"
                            | "WorkerW"
                            | "Shell_TrayWnd"
                            | "Shell_SecondaryTrayWnd"
                            | "Windows.UI.Core.CoreWindow"
                            | "ApplicationManager_DesktopShellWindow"
                            | "EdgeUiInputTopWndClass"
                            | "DummyDWMListenerWindow"
                            | "ForegroundStaging"
                    ) {
                        return 1;
                    }
                }

                // Prefer shadow-free DWM extended frame bounds (`DWMWA_EXTENDED_FRAME_BOUNDS = 9`).
                const DWMWA_EXTENDED_FRAME_BOUNDS: u32 = 9;
                let mut wr = WinRect::default();
                let dwm_ok = DwmGetWindowAttribute(
                    hwnd,
                    DWMWA_EXTENDED_FRAME_BOUNDS,
                    (&mut wr as *mut WinRect).cast::<c_void>(),
                    std::mem::size_of::<WinRect>() as u32,
                ) == 0;
                if !dwm_ok && GetWindowRect(hwnd, &mut wr) == 0 {
                    return 1;
                }

                let left = wr.left.clamp(0, ctx.phys_w);
                let top = wr.top.clamp(0, ctx.phys_h);
                let right = wr.right.clamp(0, ctx.phys_w);
                let bottom = wr.bottom.clamp(0, ctx.phys_h);
                let pw = right - left;
                let ph = bottom - top;
                if pw < 64 || ph < 64 {
                    return 1;
                }

                let rect = timeline::clamp_even_capture_rect(
                    left as f64 / ctx.scale,
                    top as f64 / ctx.scale,
                    pw as f64 / ctx.scale,
                    ph as f64 / ctx.scale,
                    ctx.logical_w,
                    ctx.logical_h,
                );
                ctx.out.push(rect);
            }
            1
        }

        let (pw, ph) = primary_screen_size_physical();
        let scale = ppp.clamp(0.5, 4.0) as f64;
        let mut ctx = EnumCtx {
            scale,
            phys_w: pw as i32,
            phys_h: ph as i32,
            logical_w: pw as f64 / scale,
            logical_h: ph as f64 / scale,
            skip_titles,
            out: Vec::new(),
        };
        // SAFETY: `ctx` lives on the stack for the entire synchronous `EnumWindows` invocation.
        unsafe {
            let _ = EnumWindows(enum_cb, (&mut ctx as *mut EnumCtx<'_>) as isize);
        }
        ctx.out
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = (ppp, skip_titles);
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_dshow_device_list_extracts_cameras_and_microphones() {
        let sample = r#"
[dshow @ 000001] "Integrated Webcam" (video)
[dshow @ 000001]   Alternative name "@device_pnp_\\?\usb#vid"
[dshow @ 000001] "OBS Virtual Camera" (video)
[dshow @ 000001] "Microphone Array (Realtek(R) Audio)" (audio)
[dshow @ 000001]   Alternative name "@device_cm_{33d9a762}"
[dshow @ 000001] Could not enumerate audio only devices (or none found).
"#;
        let inv = parse_dshow_device_list(sample);
        assert_eq!(inv.cameras, vec!["Integrated Webcam", "OBS Virtual Camera"]);
        assert_eq!(inv.microphones, vec!["Microphone Array (Realtek(R) Audio)"]);
    }

    #[test]
    fn parse_dshow_device_list_handles_empty_gracefully() {
        let sample = "[dshow @ 000001] Could not enumerate video devices (or none found).\n";
        let inv = parse_dshow_device_list(sample);
        assert!(inv.cameras.is_empty());
        assert!(inv.microphones.is_empty());
    }

    #[test]
    fn primary_screen_dimensions_are_valid() {
        let (pw, ph) = primary_screen_size_physical();
        assert!(pw >= 320 && ph >= 240);
        let (lw, lh) = primary_screen_size_logical(1.0);
        assert_eq!(lw as u32, pw);
        assert_eq!(lh as u32, ph);
    }

    #[test]
    fn visible_desktop_window_enumeration_produces_even_in_bounds_rects() {
        let (lw, lh) = primary_screen_size_logical(1.0);
        let wins = enumerate_visible_desktop_windows(
            1.0,
            &["AlurStudio Record Area", "AlurStudio Record Panel"],
        );
        for w in &wins {
            assert!(w.x >= 0 && w.y >= 0);
            assert!(w.w >= 64 && w.h >= 64);
            assert_eq!(w.w % 2, 0);
            assert_eq!(w.h % 2, 0);
            assert!(w.right() <= lw.round() as i32 + 1);
            assert!(w.bottom() <= lh.round() as i32 + 1);
        }
    }
}
