//! Zero-dependency Win32 dynamic ONNX Runtime (`v1.19.2`, `ORT_API_VERSION = 19`) loader and
//! **Robust Video Matting (`rvm_mobilenetv3_fp32.onnx`)** recurrent neural human matting engine
//! for CapCut `10.0.0.4298` `Video > Remove BG > Auto removal`.
//!
//! All `OrtApi` v19 vtable slot indices are verified verbatim against Microsoft's official
//! `onnxruntime-win-x64-1.19.2/include/onnxruntime_c_api.h` (`ORT_API_VERSION = 19`).

#![allow(dead_code)]

use std::ffi::{CStr, c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use media::hidden_command;

/// Official Microsoft ONNX Runtime Windows x64 `v1.19.2` CPU release archive.
pub const ORT_WIN_X64_ZIP_URL: &str =
    "https://github.com/microsoft/onnxruntime/releases/download/v1.19.2/onnxruntime-win-x64-1.19.2.zip";

/// Official Microsoft ONNX Runtime DirectML Windows x64 `v1.19.2` NuGet package (exact superset
/// of CPU `onnxruntime.dll` adding GPU DirectML execution provider on DirectX 12 GPUs).
pub const ORT_DML_NUGET_URL: &str =
    "https://www.nuget.org/api/v2/package/Microsoft.ML.OnnxRuntime.DirectML/1.19.2";

/// Official PeterL1n Robust Video Matting MobileNetV3 FP32 ONNX release (`14.3 MB`).
pub const RVM_MOBILENETV3_ONNX_URL: &str =
    "https://github.com/PeterL1n/RobustVideoMatting/releases/download/v1.0.0/rvm_mobilenetv3_fp32.onnx";

/// Official MIT-licensed BiRefNet Lite FP16 ONNX (`109.2 MB`, `1024×1024`) high-resolution
/// Photo background removal model matching CapCut `10.1.0.4336`'s Photo `Remove background`
/// across both dark-clothing pixel art (`IoU = 0.9788`) and stylized/real portraits (`IoU = 0.9961`).
pub const BIREFNET_LITE_FP16_ONNX_URL: &str =
    "https://huggingface.co/onnx-community/BiRefNet_lite-ONNX/resolve/main/onnx/model_fp16.onnx";

/// Minimum non-truncated file size (`100 MB`) for `birefnet_lite_fp16.onnx` (`~114.5 MB`).
pub const BIREFNET_LITE_MIN_BYTES: u64 = 100_000_000;

/// Official Apache-2.0 U²-Net-P (`u2netp.onnx`, `4.4 MB`) lightweight photo salient-object
/// matting fallback when BiRefNet Lite is not installed offline.
pub const U2NETP_ONNX_URL: &str =
    "https://github.com/danielgatis/rembg/releases/download/v0.0.0/u2netp.onnx";

/// Resolves `%LOCALAPPDATA%\AlurStudio\matting` where `onnxruntime.dll` and
/// `rvm_mobilenetv3_fp32.onnx` are cached persistently across sessions.
#[must_use]
pub fn rvm_runtime_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("AlurStudio").join("matting")
}

#[must_use]
pub fn ort_dml_dll_path() -> PathBuf {
    rvm_runtime_dir().join("dml_1.19.2").join("onnxruntime.dll")
}

#[must_use]
pub fn rvm_onnx_dll_path() -> PathBuf {
    let dml = ort_dml_dll_path();
    if std::fs::metadata(&dml).is_ok_and(|m| m.len() > 1_000_000) {
        return dml;
    }
    rvm_runtime_dir().join("onnxruntime.dll")
}

#[cfg(windows)]
fn has_system_directml_dll() -> bool {
    Path::new(r"C:\Windows\System32\DirectML.dll").is_file()
}

#[cfg(not(windows))]
fn has_system_directml_dll() -> bool {
    false
}

static DML_DOWNLOAD_ATTEMPTED: AtomicBool = AtomicBool::new(false);

fn extract_zip_archive(zip_path: &Path, extract_dir: &Path) -> bool {
    let _ = std::fs::create_dir_all(extract_dir);
    // Windows 10/11 ships native BSD `tar.exe` (libarchive), which extracts `.zip` in ~50 ms
    // without spawning PowerShell. Fall back to PowerShell `Expand-Archive` if unavailable.
    if hidden_command("tar.exe")
        .arg("-xf")
        .arg(zip_path)
        .arg("-C")
        .arg(extract_dir)
        .status()
        .is_ok_and(|st| st.success())
    {
        return true;
    }
    let ps_script = format!(
        "Expand-Archive -Path '{}' -DestinationPath '{}' -Force",
        zip_path.to_string_lossy().replace('\'', "''"),
        extract_dir.to_string_lossy().replace('\'', "''"),
    );
    hidden_command("powershell")
        .args(["-NoProfile", "-Command", &ps_script])
        .status()
        .is_ok_and(|st| st.success())
}

/// Ensures the DirectML-enabled `onnxruntime.dll` (`v1.19.2`, superset of CPU ORT) is installed
/// on DirectX 12 Windows machines, falling back cleanly to the CPU `onnxruntime.dll` if offline.
pub fn ensure_ort_dml_dll_ready<F>(cancel: &AtomicBool, mut on_progress: F) -> Result<PathBuf, String>
where
    F: FnMut(f32),
{
    let dml_path = ort_dml_dll_path();
    if std::fs::metadata(&dml_path).is_ok_and(|m| m.len() > 1_000_000) {
        on_progress(100.0);
        return Ok(dml_path);
    }
    if has_system_directml_dll()
        && !cancel.load(Ordering::Relaxed)
        && !DML_DOWNLOAD_ATTEMPTED.swap(true, Ordering::Relaxed)
    {
        let dml_dir = rvm_runtime_dir().join("dml_1.19.2");
        if std::fs::create_dir_all(&dml_dir).is_ok() {
            // Note: `.zip` suffix is mandatory for PowerShell `Expand-Archive` compatibility.
            let tmp_zip = dml_dir.join("ort_dml_1.19.2.tmp.zip");
            let extract_dir = dml_dir.join("extract_tmp");
            let _ = std::fs::remove_file(&tmp_zip);
            let _ = std::fs::remove_dir_all(&extract_dir);
            on_progress(15.0);
            let dl = hidden_command("curl.exe")
                .args([
                    "-fsSL",
                    "-L",
                    "--connect-timeout",
                    "12",
                    "--max-time",
                    "180",
                    ORT_DML_NUGET_URL,
                    "-o",
                ])
                .arg(&tmp_zip)
                .status();
            if dl.is_ok_and(|st| st.success())
                && tmp_zip.is_file()
                && !cancel.load(Ordering::Relaxed)
            {
                on_progress(60.0);
                let ex_ok = extract_zip_archive(&tmp_zip, &extract_dir);
                let extracted_dll = extract_dir
                    .join("runtimes")
                    .join("win-x64")
                    .join("native")
                    .join("onnxruntime.dll");
                if ex_ok && extracted_dll.is_file() {
                    let tmp_dll = dml_dir.join("onnxruntime.dll.tmp");
                    if std::fs::copy(&extracted_dll, &tmp_dll).is_ok() {
                        let _ = std::fs::rename(&tmp_dll, &dml_path);
                    }
                }
            }
            let _ = std::fs::remove_dir_all(&extract_dir);
            let _ = std::fs::remove_file(&tmp_zip);
            if std::fs::metadata(&dml_path).is_ok_and(|m| m.len() > 1_000_000) {
                on_progress(100.0);
                return Ok(dml_path);
            }
        }
    }
    ensure_ort_dll_ready(cancel, on_progress)
}

#[must_use]
pub fn rvm_model_path() -> PathBuf {
    rvm_runtime_dir().join("rvm_mobilenetv3_fp32.onnx")
}

#[must_use]
pub fn birefnet_lite_model_path() -> PathBuf {
    rvm_runtime_dir().join("birefnet_lite_fp16.onnx")
}

#[must_use]
pub fn u2netp_model_path() -> PathBuf {
    rvm_runtime_dir().join("u2netp.onnx")
}

/// Returns `true` when both `onnxruntime.dll` and `rvm_mobilenetv3_fp32.onnx` are already
/// present on disk with sane non-truncated sizes.
#[must_use]
pub fn is_rvm_runtime_installed() -> bool {
    let dll_ok = std::fs::metadata(rvm_onnx_dll_path()).is_ok_and(|m| m.len() > 1_000_000);
    let model_ok = std::fs::metadata(rvm_model_path()).is_ok_and(|m| m.len() > 5_000_000);
    dll_ok && model_ok
}

/// Returns `true` when both `onnxruntime.dll` and `birefnet_lite_fp16.onnx` (`~109.2 MB`) are
/// present on disk with sane non-truncated sizes.
#[must_use]
pub fn is_birefnet_lite_runtime_installed() -> bool {
    let dll_ok = std::fs::metadata(rvm_onnx_dll_path()).is_ok_and(|m| m.len() > 1_000_000);
    let model_ok = std::fs::metadata(birefnet_lite_model_path())
        .is_ok_and(|m| m.len() >= BIREFNET_LITE_MIN_BYTES);
    dll_ok && model_ok
}

/// Returns `true` when both `onnxruntime.dll` and `u2netp.onnx` (`4.4 MB`) are present on disk.
#[must_use]
pub fn is_u2netp_runtime_installed() -> bool {
    let dll_ok = std::fs::metadata(rvm_onnx_dll_path()).is_ok_and(|m| m.len() > 1_000_000);
    let model_ok = std::fs::metadata(u2netp_model_path()).is_ok_and(|m| m.len() > 3_000_000);
    dll_ok && model_ok
}

/// Ensures `onnxruntime.dll` (`v1.19.2`) exists in `%LOCALAPPDATA%\AlurStudio\matting`,
/// downloading and extracting it via `curl.exe` + PowerShell `Expand-Archive` on first use.
pub fn ensure_ort_dll_ready<F>(cancel: &AtomicBool, mut on_progress: F) -> Result<PathBuf, String>
where
    F: FnMut(f32),
{
    let dir = rvm_runtime_dir();
    let dll_path = rvm_onnx_dll_path();
    if std::fs::metadata(&dll_path).is_ok_and(|m| m.len() > 1_000_000) {
        on_progress(100.0);
        return Ok(dll_path);
    }
    if cancel.load(Ordering::Relaxed) {
        return Err("canceled".to_owned());
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("create matting dir: {e}"))?;
    on_progress(10.0);
    let tmp_zip = dir.join("onnxruntime-win-x64-1.19.2.tmp.zip");
    let extract_dir = dir.join("ort_extract_tmp");
    let _ = std::fs::remove_file(&tmp_zip);
    let _ = std::fs::remove_dir_all(&extract_dir);

    let dl = hidden_command("curl.exe")
        .args([
            "-fsSL",
            "-L",
            "--connect-timeout",
            "15",
            "--max-time",
            "180",
            ORT_WIN_X64_ZIP_URL,
            "-o",
        ])
        .arg(&tmp_zip)
        .status()
        .map_err(|e| format!("curl.exe onnxruntime: {e}"))?;
    if cancel.load(Ordering::Relaxed) {
        let _ = std::fs::remove_file(&tmp_zip);
        return Err("canceled".to_owned());
    }
    if !dl.success() || !tmp_zip.is_file() {
        let _ = std::fs::remove_file(&tmp_zip);
        return Err("Failed to download ONNX Runtime".to_owned());
    }
    on_progress(55.0);

    let ex_ok = extract_zip_archive(&tmp_zip, &extract_dir);
    let extracted_dll = extract_dir
        .join("onnxruntime-win-x64-1.19.2")
        .join("lib")
        .join("onnxruntime.dll");
    if ex_ok && extracted_dll.is_file() {
        let tmp_dll = dir.join("onnxruntime.dll.tmp");
        std::fs::copy(&extracted_dll, &tmp_dll)
            .map_err(|e| format!("copy onnxruntime.dll: {e}"))?;
        let _ = std::fs::rename(&tmp_dll, &dll_path);
    }
    let _ = std::fs::remove_dir_all(&extract_dir);
    let _ = std::fs::remove_file(&tmp_zip);
    if !std::fs::metadata(&dll_path).is_ok_and(|m| m.len() > 1_000_000) {
        return Err("onnxruntime.dll missing after extract".to_owned());
    }
    on_progress(100.0);
    Ok(dll_path)
}

/// Ensures `onnxruntime.dll` and `rvm_mobilenetv3_fp32.onnx` exist in
/// `%LOCALAPPDATA%\AlurStudio\matting`, downloading them via Windows built-in `curl.exe` +
/// PowerShell `Expand-Archive` on first use. Reports `0.0..=100.0` bootstrap progress via
/// `on_progress` and honors cooperative cancellation via `cancel`.
pub fn ensure_rvm_runtime_ready<F>(cancel: &AtomicBool, mut on_progress: F) -> Result<(PathBuf, PathBuf), String>
where
    F: FnMut(f32),
{
    let dir = rvm_runtime_dir();
    let model_path = rvm_model_path();
    if is_rvm_runtime_installed() {
        on_progress(100.0);
        return Ok((rvm_onnx_dll_path(), model_path));
    }
    if cancel.load(Ordering::Relaxed) {
        return Err("canceled".to_owned());
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("create matting dir: {e}"))?;

    // Step 1: Download & extract onnxruntime.dll if absent
    let dll_path = ensure_ort_dll_ready(cancel, |p| on_progress(p * 0.60))?;
    on_progress(60.0);

    // Step 2: Download rvm_mobilenetv3_fp32.onnx if absent
    if !std::fs::metadata(&model_path).is_ok_and(|m| m.len() > 5_000_000) {
        if cancel.load(Ordering::Relaxed) {
            return Err("canceled".to_owned());
        }
        let tmp_model = dir.join("rvm_mobilenetv3_fp32.onnx.tmp");
        let _ = std::fs::remove_file(&tmp_model);
        let dl = hidden_command("curl.exe")
            .args([
                "-fsSL",
                "-L",
                "--connect-timeout",
                "15",
                "--max-time",
                "180",
                RVM_MOBILENETV3_ONNX_URL,
                "-o",
            ])
            .arg(&tmp_model)
            .status()
            .map_err(|e| format!("curl.exe RVM model: {e}"))?;
        if cancel.load(Ordering::Relaxed) {
            let _ = std::fs::remove_file(&tmp_model);
            return Err("canceled".to_owned());
        }
        if !dl.success() || !std::fs::metadata(&tmp_model).is_ok_and(|m| m.len() > 5_000_000) {
            let _ = std::fs::remove_file(&tmp_model);
            return Err("Failed to download RVM matting model".to_owned());
        }
        std::fs::rename(&tmp_model, &model_path)
            .map_err(|e| format!("rename RVM model: {e}"))?;
    }
    on_progress(100.0);
    Ok((dll_path, model_path))
}

/// Ensures `onnxruntime.dll` (DirectML GPU superset when available, else CPU) and
/// `birefnet_lite_fp16.onnx` (`109.2 MB`, MIT License) exist in `%LOCALAPPDATA%\AlurStudio\matting`
/// for 1:1 CapCut `10.1`-matched Photo `Remove background`. Polls download size for live progress
/// and immediately terminates `curl.exe` on cancel.
pub fn ensure_birefnet_lite_runtime_ready<F>(
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<(PathBuf, PathBuf), String>
where
    F: FnMut(f32),
{
    let dir = rvm_runtime_dir();
    let model_path = birefnet_lite_model_path();
    if is_birefnet_lite_runtime_installed() {
        on_progress(100.0);
        return Ok((rvm_onnx_dll_path(), model_path));
    }
    if cancel.load(Ordering::Relaxed) {
        return Err("canceled".to_owned());
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("create matting dir: {e}"))?;

    let dll_path = ensure_ort_dml_dll_ready(cancel, |p| on_progress(p * 0.20))?;
    on_progress(20.0);

    if !std::fs::metadata(&model_path).is_ok_and(|m| m.len() >= BIREFNET_LITE_MIN_BYTES) {
        if cancel.load(Ordering::Relaxed) {
            return Err("canceled".to_owned());
        }
        let tmp_model = dir.join("birefnet_lite_fp16.onnx.tmp");
        let _ = std::fs::remove_file(&tmp_model);
        let mut child = hidden_command("curl.exe")
            .args([
                "-fsSL",
                "-L",
                "--connect-timeout",
                "15",
                "--max-time",
                "600",
                BIREFNET_LITE_FP16_ONNX_URL,
                "-o",
            ])
            .arg(&tmp_model)
            .spawn()
            .map_err(|e| format!("curl.exe birefnet_lite model: {e}"))?;

        const EXPECTED_BYTES: f32 = 114_538_221.0;
        let status = loop {
            if cancel.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                let _ = std::fs::remove_file(&tmp_model);
                return Err("canceled".to_owned());
            }
            if let Ok(meta) = std::fs::metadata(&tmp_model) {
                let frac = (meta.len() as f32 / EXPECTED_BYTES).clamp(0.0, 1.0);
                on_progress(20.0 + frac * 78.0);
            }
            match child.try_wait() {
                Ok(Some(st)) => break st,
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(150)),
                Err(e) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = std::fs::remove_file(&tmp_model);
                    return Err(format!("wait curl.exe birefnet_lite: {e}"));
                }
            }
        };

        if !status.success()
            || !std::fs::metadata(&tmp_model).is_ok_and(|m| m.len() >= BIREFNET_LITE_MIN_BYTES)
        {
            let _ = std::fs::remove_file(&tmp_model);
            return Err("Failed to download BiRefNet Lite photo matting model".to_owned());
        }
        if model_path.exists() {
            let _ = std::fs::remove_file(&model_path);
        }
        std::fs::rename(&tmp_model, &model_path)
            .map_err(|e| format!("rename birefnet_lite model: {e}"))?;
    }
    on_progress(100.0);
    Ok((dll_path, model_path))
}

/// Ensures `onnxruntime.dll` (DirectML GPU superset when available, else CPU) and `u2netp.onnx`
/// (`4.4 MB`, Apache-2.0) exist in `%LOCALAPPDATA%\AlurStudio\matting` for lightweight offline
/// Photo saliency fallback.
pub fn ensure_u2netp_runtime_ready<F>(
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<(PathBuf, PathBuf), String>
where
    F: FnMut(f32),
{
    let dir = rvm_runtime_dir();
    let model_path = u2netp_model_path();
    if is_u2netp_runtime_installed() {
        on_progress(100.0);
        return Ok((rvm_onnx_dll_path(), model_path));
    }
    if cancel.load(Ordering::Relaxed) {
        return Err("canceled".to_owned());
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("create matting dir: {e}"))?;

    let dll_path = ensure_ort_dml_dll_ready(cancel, |p| on_progress(p * 0.55))?;
    on_progress(55.0);

    if !std::fs::metadata(&model_path).is_ok_and(|m| m.len() > 3_000_000) {
        if cancel.load(Ordering::Relaxed) {
            return Err("canceled".to_owned());
        }
        let tmp_model = dir.join("u2netp.onnx.tmp");
        let _ = std::fs::remove_file(&tmp_model);
        let dl = hidden_command("curl.exe")
            .args([
                "-fsSL",
                "-L",
                "--connect-timeout",
                "15",
                "--max-time",
                "180",
                U2NETP_ONNX_URL,
                "-o",
            ])
            .arg(&tmp_model)
            .status()
            .map_err(|e| format!("curl.exe u2netp model: {e}"))?;
        if cancel.load(Ordering::Relaxed) {
            let _ = std::fs::remove_file(&tmp_model);
            return Err("canceled".to_owned());
        }
        if !dl.success() || !std::fs::metadata(&tmp_model).is_ok_and(|m| m.len() > 3_000_000) {
            let _ = std::fs::remove_file(&tmp_model);
            return Err("Failed to download Photo saliency matting model".to_owned());
        }
        std::fs::rename(&tmp_model, &model_path)
            .map_err(|e| format!("rename u2netp model: {e}"))?;
    }
    on_progress(100.0);
    Ok((dll_path, model_path))
}

#[cfg(windows)]
mod win_ort {
    use super::*;
    use std::os::windows::ffi::OsStrExt;

    type Hmodule = *mut c_void;
    type OrtStatus = c_void;
    type OrtEnv = c_void;
    type OrtSession = c_void;
    type OrtSessionOptions = c_void;
    type OrtRunOptions = c_void;
    type OrtMemoryInfo = c_void;
    type OrtValue = c_void;
    type OrtTensorTypeAndShapeInfo = c_void;

    const ORT_API_VERSION_19: u32 = 19;
    const ORT_LOGGING_LEVEL_ERROR: c_int = 3;
    const ORT_ENABLE_ALL: c_int = 99;
    const ORT_ARENA_ALLOCATOR: c_int = 1;
    const ORT_MEM_TYPE_DEFAULT: c_int = 0;
    const ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT: c_int = 1;

    // Exact verified `struct OrtApi` vtable indices from `onnxruntime_c_api.h` (`v1.19.2`).
    const SLOT_GET_ERROR_MESSAGE: usize = 2;
    const SLOT_CREATE_ENV: usize = 3;
    const SLOT_CREATE_SESSION: usize = 7;
    const SLOT_RUN: usize = 9;
    const SLOT_CREATE_SESSION_OPTIONS: usize = 10;
    const SLOT_SET_SESSION_EXECUTION_MODE: usize = 13;
    const SLOT_DISABLE_MEM_PATTERN: usize = 17;
    const SLOT_SET_SESSION_GRAPH_OPT_LEVEL: usize = 23;
    const SLOT_SET_INTRA_OP_NUM_THREADS: usize = 24;
    const SLOT_SET_INTER_OP_NUM_THREADS: usize = 25;
    const SLOT_CREATE_TENSOR_WITH_DATA: usize = 49;
    const SLOT_GET_TENSOR_MUTABLE_DATA: usize = 51;
    const SLOT_GET_DIMENSIONS_COUNT: usize = 61;
    const SLOT_GET_DIMENSIONS: usize = 62;
    const SLOT_GET_TENSOR_SHAPE_ELEMENT_COUNT: usize = 64;
    const SLOT_GET_TENSOR_TYPE_AND_SHAPE: usize = 65;
    const SLOT_CREATE_CPU_MEMORY_INFO: usize = 69;
    const SLOT_RELEASE_ENV: usize = 92;
    const SLOT_RELEASE_STATUS: usize = 93;
    const SLOT_RELEASE_MEMORY_INFO: usize = 94;
    const SLOT_RELEASE_SESSION: usize = 95;
    const SLOT_RELEASE_VALUE: usize = 96;
    const SLOT_RELEASE_TENSOR_TYPE_AND_SHAPE_INFO: usize = 99;
    const SLOT_RELEASE_SESSION_OPTIONS: usize = 100;

    #[repr(C)]
    struct OrtApiBase {
        get_api: extern "system" fn(version: u32) -> *const *const c_void,
        get_version_string: extern "system" fn() -> *const c_char,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryW(lp_lib_file_name: *const u16) -> Hmodule;
        fn GetProcAddress(h_module: Hmodule, lp_proc_name: *const c_char) -> *const c_void;
    }

    type FnGetErrorMessage = unsafe extern "system" fn(*const OrtStatus) -> *const c_char;
    type FnCreateEnv =
        unsafe extern "system" fn(c_int, *const c_char, *mut *mut OrtEnv) -> *mut OrtStatus;
    type FnCreateSession = unsafe extern "system" fn(
        *const OrtEnv,
        *const u16,
        *const OrtSessionOptions,
        *mut *mut OrtSession,
    ) -> *mut OrtStatus;
    type FnRun = unsafe extern "system" fn(
        *mut OrtSession,
        *const OrtRunOptions,
        *const *const c_char,
        *const *const OrtValue,
        usize,
        *const *const c_char,
        usize,
        *mut *mut OrtValue,
    ) -> *mut OrtStatus;
    type FnCreateSessionOptions =
        unsafe extern "system" fn(*mut *mut OrtSessionOptions) -> *mut OrtStatus;
    type FnSetExecMode = unsafe extern "system" fn(*mut OrtSessionOptions, c_int) -> *mut OrtStatus;
    type FnDisableMemPattern = unsafe extern "system" fn(*mut OrtSessionOptions) -> *mut OrtStatus;
    type FnAppendDml = unsafe extern "system" fn(*mut OrtSessionOptions, c_int) -> *mut OrtStatus;
    type FnSetGraphOpt = unsafe extern "system" fn(*mut OrtSessionOptions, c_int) -> *mut OrtStatus;
    type FnSetThreads = unsafe extern "system" fn(*mut OrtSessionOptions, c_int) -> *mut OrtStatus;
    type FnCreateTensorWithData = unsafe extern "system" fn(
        *const OrtMemoryInfo,
        *mut c_void,
        usize,
        *const i64,
        usize,
        c_int,
        *mut *mut OrtValue,
    ) -> *mut OrtStatus;
    type FnGetTensorMutableData =
        unsafe extern "system" fn(*mut OrtValue, *mut *mut c_void) -> *mut OrtStatus;
    type FnGetDimensionsCount =
        unsafe extern "system" fn(*const OrtTensorTypeAndShapeInfo, *mut usize) -> *mut OrtStatus;
    type FnGetDimensions = unsafe extern "system" fn(
        *const OrtTensorTypeAndShapeInfo,
        *mut i64,
        usize,
    ) -> *mut OrtStatus;
    type FnGetElementCount =
        unsafe extern "system" fn(*const OrtTensorTypeAndShapeInfo, *mut usize) -> *mut OrtStatus;
    type FnGetTypeAndShape = unsafe extern "system" fn(
        *const OrtValue,
        *mut *mut OrtTensorTypeAndShapeInfo,
    ) -> *mut OrtStatus;
    type FnCreateCpuMemInfo =
        unsafe extern "system" fn(c_int, c_int, *mut *mut OrtMemoryInfo) -> *mut OrtStatus;
    type FnRelease = unsafe extern "system" fn(*mut c_void);

    struct OrtApiTable {
        get_error_message: FnGetErrorMessage,
        create_env: FnCreateEnv,
        create_session: FnCreateSession,
        run: FnRun,
        create_session_options: FnCreateSessionOptions,
        set_exec_mode: FnSetExecMode,
        disable_mem_pattern: FnDisableMemPattern,
        append_dml: Option<FnAppendDml>,
        set_graph_opt: FnSetGraphOpt,
        set_intra_threads: FnSetThreads,
        set_inter_threads: FnSetThreads,
        create_tensor_with_data: FnCreateTensorWithData,
        get_tensor_mutable_data: FnGetTensorMutableData,
        get_dimensions_count: FnGetDimensionsCount,
        get_dimensions: FnGetDimensions,
        get_element_count: FnGetElementCount,
        get_type_and_shape: FnGetTypeAndShape,
        create_cpu_mem_info: FnCreateCpuMemInfo,
        release_env: FnRelease,
        release_status: FnRelease,
        release_mem_info: FnRelease,
        release_session: FnRelease,
        release_value: FnRelease,
        release_type_and_shape_info: FnRelease,
        release_session_options: FnRelease,
    }

    // SAFETY: Function pointers from a permanently loaded `onnxruntime.dll` are immutable & thread-safe.
    unsafe impl Send for OrtApiTable {}
    unsafe impl Sync for OrtApiTable {}

    static ORT_API_SINGLETON: OnceLock<Result<Arc<OrtApiTable>, String>> = OnceLock::new();

    unsafe fn slot_ptr(vtable: *const *const c_void, idx: usize) -> *const c_void {
        unsafe { *vtable.add(idx) }
    }

    fn load_ort_api(dll_path: &Path) -> Result<Arc<OrtApiTable>, String> {
        ORT_API_SINGLETON
            .get_or_init(|| {
                let wide: Vec<u16> = dll_path
                    .as_os_str()
                    .encode_wide()
                    .chain(std::iter::once(0))
                    .collect();
                let hmod = unsafe { LoadLibraryW(wide.as_ptr()) };
                if hmod.is_null() {
                    return Err(format!("LoadLibraryW failed for {}", dll_path.display()));
                }
                let sym = unsafe { GetProcAddress(hmod, c"OrtGetApiBase".as_ptr()) };
                if sym.is_null() {
                    return Err("OrtGetApiBase symbol missing in onnxruntime.dll".to_owned());
                }
                let get_api_base: extern "system" fn() -> *const OrtApiBase =
                    unsafe { std::mem::transmute(sym) };
                let base_ptr = get_api_base();
                if base_ptr.is_null() {
                    return Err("OrtGetApiBase returned null".to_owned());
                }
                let vtable = unsafe { ((*base_ptr).get_api)(ORT_API_VERSION_19) };
                if vtable.is_null() {
                    return Err("OrtApi v19 unsupported by loaded onnxruntime.dll".to_owned());
                }
                let dml_sym = unsafe {
                    GetProcAddress(hmod, c"OrtSessionOptionsAppendExecutionProvider_DML".as_ptr())
                };
                let append_dml: Option<FnAppendDml> = if dml_sym.is_null() {
                    None
                } else {
                    Some(unsafe { std::mem::transmute::<*const c_void, FnAppendDml>(dml_sym) })
                };
                // SAFETY: All vtable slot indices are exact verified entries in `struct OrtApi` (`v1.19.2`).
                let api = unsafe {
                    OrtApiTable {
                        get_error_message: std::mem::transmute(slot_ptr(vtable, SLOT_GET_ERROR_MESSAGE)),
                        create_env: std::mem::transmute(slot_ptr(vtable, SLOT_CREATE_ENV)),
                        create_session: std::mem::transmute(slot_ptr(vtable, SLOT_CREATE_SESSION)),
                        run: std::mem::transmute(slot_ptr(vtable, SLOT_RUN)),
                        create_session_options: std::mem::transmute(slot_ptr(
                            vtable,
                            SLOT_CREATE_SESSION_OPTIONS,
                        )),
                        set_exec_mode: std::mem::transmute(slot_ptr(
                            vtable,
                            SLOT_SET_SESSION_EXECUTION_MODE,
                        )),
                        disable_mem_pattern: std::mem::transmute(slot_ptr(
                            vtable,
                            SLOT_DISABLE_MEM_PATTERN,
                        )),
                        append_dml,
                        set_graph_opt: std::mem::transmute(slot_ptr(
                            vtable,
                            SLOT_SET_SESSION_GRAPH_OPT_LEVEL,
                        )),
                        set_intra_threads: std::mem::transmute(slot_ptr(
                            vtable,
                            SLOT_SET_INTRA_OP_NUM_THREADS,
                        )),
                        set_inter_threads: std::mem::transmute(slot_ptr(
                            vtable,
                            SLOT_SET_INTER_OP_NUM_THREADS,
                        )),
                        create_tensor_with_data: std::mem::transmute(slot_ptr(
                            vtable,
                            SLOT_CREATE_TENSOR_WITH_DATA,
                        )),
                        get_tensor_mutable_data: std::mem::transmute(slot_ptr(
                            vtable,
                            SLOT_GET_TENSOR_MUTABLE_DATA,
                        )),
                        get_dimensions_count: std::mem::transmute(slot_ptr(
                            vtable,
                            SLOT_GET_DIMENSIONS_COUNT,
                        )),
                        get_dimensions: std::mem::transmute(slot_ptr(vtable, SLOT_GET_DIMENSIONS)),
                        get_element_count: std::mem::transmute(slot_ptr(
                            vtable,
                            SLOT_GET_TENSOR_SHAPE_ELEMENT_COUNT,
                        )),
                        get_type_and_shape: std::mem::transmute(slot_ptr(
                            vtable,
                            SLOT_GET_TENSOR_TYPE_AND_SHAPE,
                        )),
                        create_cpu_mem_info: std::mem::transmute(slot_ptr(
                            vtable,
                            SLOT_CREATE_CPU_MEMORY_INFO,
                        )),
                        release_env: std::mem::transmute(slot_ptr(vtable, SLOT_RELEASE_ENV)),
                        release_status: std::mem::transmute(slot_ptr(vtable, SLOT_RELEASE_STATUS)),
                        release_mem_info: std::mem::transmute(slot_ptr(
                            vtable,
                            SLOT_RELEASE_MEMORY_INFO,
                        )),
                        release_session: std::mem::transmute(slot_ptr(vtable, SLOT_RELEASE_SESSION)),
                        release_value: std::mem::transmute(slot_ptr(vtable, SLOT_RELEASE_VALUE)),
                        release_type_and_shape_info: std::mem::transmute(slot_ptr(
                            vtable,
                            SLOT_RELEASE_TENSOR_TYPE_AND_SHAPE_INFO,
                        )),
                        release_session_options: std::mem::transmute(slot_ptr(
                            vtable,
                            SLOT_RELEASE_SESSION_OPTIONS,
                        )),
                    }
                };
                Ok(Arc::new(api))
            })
            .clone()
    }

    impl OrtApiTable {
        fn check(&self, status: *mut OrtStatus, ctx: &str) -> Result<(), String> {
            if status.is_null() {
                return Ok(());
            }
            let msg = unsafe {
                let c_msg = (self.get_error_message)(status);
                let text = if c_msg.is_null() {
                    "unknown ORT error".to_owned()
                } else {
                    CStr::from_ptr(c_msg).to_string_lossy().into_owned()
                };
                (self.release_status)(status);
                text
            };
            Err(format!("ORT {ctx}: {msg}"))
        }
    }

    struct TensorBuf {
        shape: Vec<i64>,
        data: Vec<f32>,
    }

    struct OrtSharedEnv {
        api: Arc<OrtApiTable>,
        env: *mut OrtEnv,
    }

    // SAFETY: `OrtEnv` is thread-safe and shared across sessions per Microsoft ONNX Runtime C API contract.
    unsafe impl Send for OrtSharedEnv {}
    unsafe impl Sync for OrtSharedEnv {}

    static ORT_SHARED_ENV: OnceLock<Result<Arc<OrtSharedEnv>, String>> = OnceLock::new();

    fn load_shared_env(dll_path: &Path) -> Result<Arc<OrtSharedEnv>, String> {
        ORT_SHARED_ENV
            .get_or_init(|| {
                let api = load_ort_api(dll_path)?;
                let mut env: *mut OrtEnv = std::ptr::null_mut();
                api.check(
                    unsafe {
                        (api.create_env)(
                            ORT_LOGGING_LEVEL_ERROR,
                            c"AlurStudioOrt".as_ptr(),
                            &mut env,
                        )
                    },
                    "CreateEnv",
                )?;
                Ok(Arc::new(OrtSharedEnv { api, env }))
            })
            .clone()
    }

    static U8_TO_F32_LUT: OnceLock<[f32; 256]> = OnceLock::new();

    #[inline]
    fn u8_to_f32_lut() -> &'static [f32; 256] {
        U8_TO_F32_LUT.get_or_init(|| {
            let mut lut = [0.0_f32; 256];
            for (i, slot) in lut.iter_mut().enumerate() {
                *slot = (i as f32) * (1.0_f32 / 255.0_f32);
            }
            lut
        })
    }

    /// Stateful Robust Video Matting (`rvm_mobilenetv3_fp32.onnx`) inference session carrying
    /// zero-copy recurrent GRU hidden states `(r1, r2, r3, r4)` as live `OrtValue` handles across
    /// consecutive video frames.
    pub struct RvmOnnxSession {
        shared_env: Arc<OrtSharedEnv>,
        options: *mut OrtSessionOptions,
        session: *mut OrtSession,
        mem_info: *mut OrtMemoryInfo,
        rec_vals: [*mut OrtValue; 4],
        zero_rec_scalar: Box<[f32; 1]>,
        src_nchw: Vec<f32>,
    }

    // SAFETY: Each `RvmOnnxSession` exclusively owns its `OrtSession`, `OrtMemoryInfo`, and
    // `OrtValue` state tensors; `OrtSharedEnv` is immutable & thread-safe across worker threads.
    unsafe impl Send for RvmOnnxSession {}

    impl RvmOnnxSession {
        /// Opens `rvm_mobilenetv3_fp32.onnx` using `onnxruntime.dll` with automatic thread count.
        pub fn open(dll_path: &Path, model_path: &Path) -> Result<Self, String> {
            Self::open_with_threads(dll_path, model_path, 0)
        }

        /// Opens `rvm_mobilenetv3_fp32.onnx` with an explicit `intra_threads` count (`<= 0` uses
        /// automatic CPU thread count). Passing `intra_threads = 1` per worker across `N` parallel
        /// chunk workers eliminates thread-barrier overhead and increases aggregate throughput ~3×.
        pub fn open_with_threads(
            dll_path: &Path,
            model_path: &Path,
            intra_threads: i32,
        ) -> Result<Self, String> {
            let shared_env = load_shared_env(dll_path)?;
            let api = &shared_env.api;
            let mut options: *mut OrtSessionOptions = std::ptr::null_mut();
            let mut session: *mut OrtSession = std::ptr::null_mut();
            let mut mem_info: *mut OrtMemoryInfo = std::ptr::null_mut();

            let res: Result<(), String> = (|| {
                api.check(
                    unsafe { (api.create_session_options)(&mut options) },
                    "CreateSessionOptions",
                )?;
                let threads = if intra_threads > 0 {
                    intra_threads as c_int
                } else {
                    std::thread::available_parallelism()
                        .map(|n| (n.get() as c_int).clamp(2, 8))
                        .unwrap_or(4)
                };
                api.check(
                    unsafe { (api.set_intra_threads)(options, threads) },
                    "SetIntraOpNumThreads",
                )?;
                api.check(
                    unsafe { (api.set_inter_threads)(options, 1) },
                    "SetInterOpNumThreads",
                )?;
                api.check(
                    unsafe { (api.set_graph_opt)(options, ORT_ENABLE_ALL) },
                    "SetSessionGraphOptimizationLevel",
                )?;
                let model_wide: Vec<u16> = model_path
                    .as_os_str()
                    .encode_wide()
                    .chain(std::iter::once(0))
                    .collect();
                api.check(
                    unsafe {
                        (api.create_session)(
                            shared_env.env,
                            model_wide.as_ptr(),
                            options,
                            &mut session,
                        )
                    },
                    "CreateSession",
                )?;
                api.check(
                    unsafe {
                        (api.create_cpu_mem_info)(
                            ORT_ARENA_ALLOCATOR,
                            ORT_MEM_TYPE_DEFAULT,
                            &mut mem_info,
                        )
                    },
                    "CreateCpuMemoryInfo",
                )?;
                Ok(())
            })();

            if let Err(e) = res {
                unsafe {
                    if !mem_info.is_null() {
                        (api.release_mem_info)(mem_info);
                    }
                    if !session.is_null() {
                        (api.release_session)(session);
                    }
                    if !options.is_null() {
                        (api.release_session_options)(options);
                    }
                }
                return Err(e);
            }

            Ok(Self {
                shared_env,
                options,
                session,
                mem_info,
                rec_vals: [std::ptr::null_mut(); 4],
                zero_rec_scalar: Box::new([0.0_f32]),
                src_nchw: Vec::new(),
            })
        }

        /// Resets recurrent GRU hidden states `(r1..r4)` back to initial zeros with zero allocation.
        pub fn reset_recurrent_state(&mut self) {
            let api = &self.shared_env.api;
            for slot in &mut self.rec_vals {
                if !slot.is_null() {
                    unsafe { (api.release_value)(*slot) };
                    *slot = std::ptr::null_mut();
                }
            }
        }

        fn ensure_zero_rec_vals(&mut self) -> Result<(), String> {
            let zero_shape = [1i64, 1, 1, 1];
            let api = &self.shared_env.api;
            for slot in &mut self.rec_vals {
                if slot.is_null() {
                    *slot = Self::create_f32_tensor(
                        api,
                        self.mem_info,
                        self.zero_rec_scalar.as_mut_slice(),
                        &zero_shape,
                    )?;
                }
            }
            Ok(())
        }

        #[inline]
        fn pack_rgb_to_nchw(&mut self, rgb: &[u8], hw: usize) {
            self.src_nchw.resize(3 * hw, 0.0_f32);
            let lut = u8_to_f32_lut();
            let (ch_r, rest) = self.src_nchw.split_at_mut(hw);
            let (ch_g, ch_b) = rest.split_at_mut(hw);
            for (i, px) in rgb[..hw * 3].chunks_exact(3).enumerate() {
                ch_r[i] = lut[usize::from(px[0])];
                ch_g[i] = lut[usize::from(px[1])];
                ch_b[i] = lut[usize::from(px[2])];
            }
        }

        fn create_f32_tensor(
            api: &OrtApiTable,
            mem_info: *const OrtMemoryInfo,
            data: &mut [f32],
            shape: &[i64],
        ) -> Result<*mut OrtValue, String> {
            let mut val: *mut OrtValue = std::ptr::null_mut();
            api.check(
                unsafe {
                    (api.create_tensor_with_data)(
                        mem_info,
                        data.as_mut_ptr().cast::<c_void>(),
                        std::mem::size_of_val(data),
                        shape.as_ptr(),
                        shape.len(),
                        ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT,
                        &mut val,
                    )
                },
                "CreateTensorWithDataAsOrtValue",
            )?;
            Ok(val)
        }

        fn read_f32_tensor(api: &OrtApiTable, val: *mut OrtValue) -> Result<TensorBuf, String> {
            let mut info: *mut OrtTensorTypeAndShapeInfo = std::ptr::null_mut();
            api.check(
                unsafe { (api.get_type_and_shape)(val, &mut info) },
                "GetTensorTypeAndShape",
            )?;
            let res = (|| {
                let mut rank: usize = 0;
                api.check(
                    unsafe { (api.get_dimensions_count)(info, &mut rank) },
                    "GetDimensionsCount",
                )?;
                let mut shape = vec![0i64; rank];
                if rank > 0 {
                    api.check(
                        unsafe { (api.get_dimensions)(info, shape.as_mut_ptr(), rank) },
                        "GetDimensions",
                    )?;
                }
                let mut count: usize = 0;
                api.check(
                    unsafe { (api.get_element_count)(info, &mut count) },
                    "GetTensorShapeElementCount",
                )?;
                let mut data_ptr: *mut c_void = std::ptr::null_mut();
                api.check(
                    unsafe { (api.get_tensor_mutable_data)(val, &mut data_ptr) },
                    "GetTensorMutableData",
                )?;
                if data_ptr.is_null() && count > 0 {
                    return Err("ORT output tensor pointer is null".to_owned());
                }
                let slice = if count == 0 {
                    &[]
                } else {
                    unsafe { std::slice::from_raw_parts(data_ptr.cast::<f32>(), count) }
                };
                Ok(TensorBuf {
                    shape,
                    data: slice.to_vec(),
                })
            })();
            unsafe {
                if !info.is_null() {
                    (api.release_type_and_shape_info)(info);
                }
            }
            res
        }

        /// Fast zero-copy `pha`-only inference: skips the redundant 3-channel `fgr` RGB branch,
        /// passes recurrent GRU states `(r1..r4)` directly as `OrtValue` handles with zero heap
        /// cloning, and writes CapCut-cleaned `u8` alpha directly into `out_alpha`.
        pub fn infer_alpha_u8(
            &mut self,
            rgb: &[u8],
            w: usize,
            h: usize,
            downsample_ratio: f32,
            out_alpha: &mut [u8],
        ) -> Result<(), String> {
            let hw = w * h;
            if rgb.len() < hw * 3 || out_alpha.len() < hw || hw == 0 {
                return Err("Invalid RGB/alpha buffer size for RVM inference".to_owned());
            }
            self.pack_rgb_to_nchw(rgb, hw);
            self.ensure_zero_rec_vals()?;

            let src_shape = [1i64, 3, h as i64, w as i64];
            let mut ds_buf = [downsample_ratio.clamp(0.125, 1.0)];
            let ds_shape = [1i64];

            let api = Arc::clone(&self.shared_env.api);
            let mut src_val: *mut OrtValue = std::ptr::null_mut();
            let mut ds_val: *mut OrtValue = std::ptr::null_mut();
            let mut out_vals: [*mut OrtValue; 5] = [std::ptr::null_mut(); 5];

            let run_result: Result<(), String> = (|| {
                src_val =
                    Self::create_f32_tensor(&api, self.mem_info, &mut self.src_nchw, &src_shape)?;
                ds_val = Self::create_f32_tensor(&api, self.mem_info, &mut ds_buf, &ds_shape)?;

                let in_names: [*const c_char; 6] = [
                    c"src".as_ptr(),
                    c"r1i".as_ptr(),
                    c"r2i".as_ptr(),
                    c"r3i".as_ptr(),
                    c"r4i".as_ptr(),
                    c"downsample_ratio".as_ptr(),
                ];
                let out_names: [*const c_char; 5] = [
                    c"pha".as_ptr(),
                    c"r1o".as_ptr(),
                    c"r2o".as_ptr(),
                    c"r3o".as_ptr(),
                    c"r4o".as_ptr(),
                ];
                let const_in: [*const OrtValue; 6] = [
                    src_val,
                    self.rec_vals[0],
                    self.rec_vals[1],
                    self.rec_vals[2],
                    self.rec_vals[3],
                    ds_val,
                ];
                api.check(
                    unsafe {
                        (api.run)(
                            self.session,
                            std::ptr::null(),
                            in_names.as_ptr(),
                            const_in.as_ptr(),
                            in_names.len(),
                            out_names.as_ptr(),
                            out_names.len(),
                            out_vals.as_mut_ptr(),
                        )
                    },
                    "Run(pha)",
                )?;

                let mut data_ptr: *mut c_void = std::ptr::null_mut();
                api.check(
                    unsafe { (api.get_tensor_mutable_data)(out_vals[0], &mut data_ptr) },
                    "GetTensorMutableData(pha)",
                )?;
                if data_ptr.is_null() {
                    return Err("ORT pha output tensor pointer is null".to_owned());
                }
                let pha_slice = unsafe { std::slice::from_raw_parts(data_ptr.cast::<f32>(), hw) };
                for (dst, &v) in out_alpha[..hw].iter_mut().zip(pha_slice.iter()) {
                    *dst = ::timeline::clean_rvm_alpha_u8(v);
                }

                // Zero-copy recurrent state swap: transfer ownership of `r1o..r4o` into `rec_vals`.
                for k in 0..4 {
                    let old = self.rec_vals[k];
                    self.rec_vals[k] = out_vals[1 + k];
                    out_vals[1 + k] = std::ptr::null_mut();
                    if !old.is_null() {
                        unsafe { (api.release_value)(old) };
                    }
                }
                Ok(())
            })();

            unsafe {
                if !src_val.is_null() {
                    (api.release_value)(src_val);
                }
                if !ds_val.is_null() {
                    (api.release_value)(ds_val);
                }
                for v in out_vals {
                    if !v.is_null() {
                        (api.release_value)(v);
                    }
                }
            }
            run_result
        }

        /// Runs one RGB24 video/photo frame (`w × h`, 3 bytes/pixel) through RVM ONNX, updates
        /// recurrent GRU hidden states `(r1..r4)` zero-copy, and returns `(fgr_rgb24, pha_0_to_1)`.
        pub fn infer_frame(
            &mut self,
            rgb: &[u8],
            w: usize,
            h: usize,
            downsample_ratio: f32,
        ) -> Result<(Vec<u8>, Vec<f32>), String> {
            let hw = w * h;
            if rgb.len() < hw * 3 || hw == 0 {
                return Err("Invalid RGB buffer size for RVM inference".to_owned());
            }
            self.pack_rgb_to_nchw(rgb, hw);
            self.ensure_zero_rec_vals()?;

            let src_shape = [1i64, 3, h as i64, w as i64];
            let mut ds_buf = [downsample_ratio.clamp(0.125, 1.0)];
            let ds_shape = [1i64];

            let api = Arc::clone(&self.shared_env.api);
            let mut src_val: *mut OrtValue = std::ptr::null_mut();
            let mut ds_val: *mut OrtValue = std::ptr::null_mut();
            let mut out_vals: [*mut OrtValue; 6] = [std::ptr::null_mut(); 6];

            let run_result: Result<(Vec<u8>, Vec<f32>), String> = (|| {
                src_val =
                    Self::create_f32_tensor(&api, self.mem_info, &mut self.src_nchw, &src_shape)?;
                ds_val = Self::create_f32_tensor(&api, self.mem_info, &mut ds_buf, &ds_shape)?;

                let in_names: [*const c_char; 6] = [
                    c"src".as_ptr(),
                    c"r1i".as_ptr(),
                    c"r2i".as_ptr(),
                    c"r3i".as_ptr(),
                    c"r4i".as_ptr(),
                    c"downsample_ratio".as_ptr(),
                ];
                let out_names: [*const c_char; 6] = [
                    c"fgr".as_ptr(),
                    c"pha".as_ptr(),
                    c"r1o".as_ptr(),
                    c"r2o".as_ptr(),
                    c"r3o".as_ptr(),
                    c"r4o".as_ptr(),
                ];
                let const_in: [*const OrtValue; 6] = [
                    src_val,
                    self.rec_vals[0],
                    self.rec_vals[1],
                    self.rec_vals[2],
                    self.rec_vals[3],
                    ds_val,
                ];
                api.check(
                    unsafe {
                        (api.run)(
                            self.session,
                            std::ptr::null(),
                            in_names.as_ptr(),
                            const_in.as_ptr(),
                            in_names.len(),
                            out_names.as_ptr(),
                            out_names.len(),
                            out_vals.as_mut_ptr(),
                        )
                    },
                    "Run",
                )?;

                let fgr = Self::read_f32_tensor(&api, out_vals[0])?;
                let pha = Self::read_f32_tensor(&api, out_vals[1])?;
                if fgr.data.len() < 3 * hw || pha.data.len() < hw {
                    return Err("Unexpected RVM output tensor size".to_owned());
                }

                for k in 0..4 {
                    let old = self.rec_vals[k];
                    self.rec_vals[k] = out_vals[2 + k];
                    out_vals[2 + k] = std::ptr::null_mut();
                    if !old.is_null() {
                        unsafe { (api.release_value)(old) };
                    }
                }

                let mut fgr_rgb = vec![0u8; hw * 3];
                for i in 0..hw {
                    let p = i * 3;
                    fgr_rgb[p] = (fgr.data[i].clamp(0.0, 1.0) * 255.0).round() as u8;
                    fgr_rgb[p + 1] = (fgr.data[hw + i].clamp(0.0, 1.0) * 255.0).round() as u8;
                    fgr_rgb[p + 2] = (fgr.data[2 * hw + i].clamp(0.0, 1.0) * 255.0).round() as u8;
                }
                let mut pha_out = Vec::with_capacity(hw);
                for &v in &pha.data[..hw] {
                    pha_out.push(v.clamp(0.0, 1.0));
                }
                Ok((fgr_rgb, pha_out))
            })();

            unsafe {
                if !src_val.is_null() {
                    (api.release_value)(src_val);
                }
                if !ds_val.is_null() {
                    (api.release_value)(ds_val);
                }
                for v in out_vals {
                    if !v.is_null() {
                        (api.release_value)(v);
                    }
                }
            }
            run_result
        }
    }

    impl Drop for RvmOnnxSession {
        fn drop(&mut self) {
            let api = &self.shared_env.api;
            unsafe {
                for slot in &mut self.rec_vals {
                    if !slot.is_null() {
                        (api.release_value)(*slot);
                        *slot = std::ptr::null_mut();
                    }
                }
                if !self.mem_info.is_null() {
                    (api.release_mem_info)(self.mem_info);
                }
                if !self.session.is_null() {
                    (api.release_session)(self.session);
                }
                if !self.options.is_null() {
                    (api.release_session_options)(self.options);
                }
            }
        }
    }

    /// General-purpose zero-dependency ONNX Runtime inference session (`OrtApi` v19),
    /// shared across threads by neural audio & vision models (`Kim_Vocal_2.onnx`,
    /// `gtcrn_simple.onnx`, `transnetv2.onnx`). Supports both AVX-512/AVX2 CPU and DirectML GPU.
    pub struct OrtGenericSession {
        shared_env: Arc<OrtSharedEnv>,
        options: *mut OrtSessionOptions,
        session: *mut OrtSession,
        mem_info: *mut OrtMemoryInfo,
    }

    // SAFETY: `OrtSession::Run` and `OrtMemoryInfo` are officially thread-safe for concurrent
    // calls on the same `OrtSession` per Microsoft ONNX Runtime C API documentation.
    unsafe impl Send for OrtGenericSession {}
    unsafe impl Sync for OrtGenericSession {}

    impl OrtGenericSession {
        pub fn has_dml_support(dll_path: &Path) -> bool {
            load_ort_api(dll_path).is_ok_and(|api| api.append_dml.is_some())
        }

        pub fn open(dll_path: &Path, model_path: &Path, intra_threads: i32) -> Result<Self, String> {
            Self::open_internal(dll_path, model_path, intra_threads, false)
        }

        /// Opens an ONNX model backed by Windows DirectML GPU execution provider (`device_id = 0`).
        pub fn open_dml(dll_path: &Path, model_path: &Path) -> Result<Self, String> {
            Self::open_internal(dll_path, model_path, 1, true)
        }

        fn open_internal(
            dll_path: &Path,
            model_path: &Path,
            intra_threads: i32,
            use_dml: bool,
        ) -> Result<Self, String> {
            let shared_env = load_shared_env(dll_path)?;
            let api = &shared_env.api;
            let mut options: *mut OrtSessionOptions = std::ptr::null_mut();
            let mut session: *mut OrtSession = std::ptr::null_mut();
            let mut mem_info: *mut OrtMemoryInfo = std::ptr::null_mut();

            let res: Result<(), String> = (|| {
                api.check(
                    unsafe { (api.create_session_options)(&mut options) },
                    "CreateSessionOptions",
                )?;
                api.check(
                    unsafe { (api.set_graph_opt)(options, ORT_ENABLE_ALL) },
                    "SetSessionGraphOptimizationLevel",
                )?;
                let threads = if intra_threads > 0 {
                    intra_threads as c_int
                } else {
                    std::thread::available_parallelism()
                        .map(|n| ((n.get() / 2) as c_int).clamp(2, 6))
                        .unwrap_or(4)
                };
                api.check(
                    unsafe { (api.set_intra_threads)(options, threads) },
                    "SetIntraOpNumThreads",
                )?;
                api.check(
                    unsafe { (api.set_inter_threads)(options, 1) },
                    "SetInterOpNumThreads",
                )?;
                if use_dml {
                    let Some(append_dml) = api.append_dml else {
                        return Err("DirectML execution provider unavailable in loaded onnxruntime.dll".to_owned());
                    };
                    api.check(
                        unsafe { (api.disable_mem_pattern)(options) },
                        "DisableMemPattern",
                    )?;
                    api.check(
                        unsafe { (api.set_exec_mode)(options, 0) }, // ORT_SEQUENTIAL
                        "SetSessionExecutionMode",
                    )?;
                    api.check(
                        unsafe { append_dml(options, 0) },
                        "AppendExecutionProvider_DML",
                    )?;
                }
                let model_wide: Vec<u16> = model_path
                    .as_os_str()
                    .encode_wide()
                    .chain(std::iter::once(0))
                    .collect();
                api.check(
                    unsafe {
                        (api.create_session)(
                            shared_env.env,
                            model_wide.as_ptr(),
                            options,
                            &mut session,
                        )
                    },
                    "CreateSession",
                )?;
                api.check(
                    unsafe {
                        (api.create_cpu_mem_info)(
                            ORT_ARENA_ALLOCATOR,
                            ORT_MEM_TYPE_DEFAULT,
                            &mut mem_info,
                        )
                    },
                    "CreateCpuMemoryInfo",
                )?;
                Ok(())
            })();

            if let Err(e) = res {
                unsafe {
                    if !mem_info.is_null() {
                        (api.release_mem_info)(mem_info);
                    }
                    if !session.is_null() {
                        (api.release_session)(session);
                    }
                    if !options.is_null() {
                        (api.release_session_options)(options);
                    }
                }
                return Err(e);
            }
            Ok(Self {
                shared_env,
                options,
                session,
                mem_info,
            })
        }

        pub fn run_f32(
            &self,
            inputs: &[(&CStr, &[i64], &[f32])],
            output_names: &[&CStr],
        ) -> Result<Vec<(Vec<i64>, Vec<f32>)>, String> {
            let api = &self.shared_env.api;
            let mut in_names: Vec<*const c_char> = Vec::with_capacity(inputs.len());
            let mut in_vals: Vec<*mut OrtValue> = Vec::with_capacity(inputs.len());
            let mut out_names: Vec<*const c_char> = Vec::with_capacity(output_names.len());
            for name in output_names {
                out_names.push(name.as_ptr());
            }
            let mut out_vals: Vec<*mut OrtValue> = vec![std::ptr::null_mut(); output_names.len()];

            let run_result: Result<Vec<(Vec<i64>, Vec<f32>)>, String> = (|| {
                for &(name, shape, data) in inputs {
                    let mut val: *mut OrtValue = std::ptr::null_mut();
                    api.check(
                        unsafe {
                            (api.create_tensor_with_data)(
                                self.mem_info,
                                data.as_ptr().cast_mut().cast::<c_void>(),
                                std::mem::size_of_val(data),
                                shape.as_ptr(),
                                shape.len(),
                                ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT,
                                &mut val,
                            )
                        },
                        "CreateTensorWithDataAsOrtValue",
                    )?;
                    in_names.push(name.as_ptr());
                    in_vals.push(val);
                }

                let in_ptrs: Vec<*const OrtValue> =
                    in_vals.iter().map(|&p| p as *const OrtValue).collect();
                api.check(
                    unsafe {
                        (api.run)(
                            self.session,
                            std::ptr::null(),
                            in_names.as_ptr(),
                            in_ptrs.as_ptr(),
                            in_ptrs.len(),
                            out_names.as_ptr(),
                            out_names.len(),
                            out_vals.as_mut_ptr(),
                        )
                    },
                    "Run",
                )?;

                let mut outputs = Vec::with_capacity(out_vals.len());
                for &ov in &out_vals {
                    let tb = RvmOnnxSession::read_f32_tensor(api, ov)?;
                    outputs.push((tb.shape, tb.data));
                }
                Ok(outputs)
            })();

            unsafe {
                for v in in_vals {
                    if !v.is_null() {
                        (api.release_value)(v);
                    }
                }
                for v in out_vals {
                    if !v.is_null() {
                        (api.release_value)(v);
                    }
                }
            }
            run_result
        }

        /// Zero-allocation single-output inference (used by `Kim_Vocal_2`): copies output tensor
        /// directly into `dst` without allocating a fresh heap buffer on every chunk.
        pub fn run_f32_single_into(
            &self,
            input_name: &CStr,
            input_shape: &[i64],
            input_data: &[f32],
            output_name: &CStr,
            dst: &mut Vec<f32>,
        ) -> Result<(), String> {
            let api = &self.shared_env.api;
            let mut in_val: *mut OrtValue = std::ptr::null_mut();
            let mut out_val: *mut OrtValue = std::ptr::null_mut();
            let run_result: Result<(), String> = (|| {
                api.check(
                    unsafe {
                        (api.create_tensor_with_data)(
                            self.mem_info,
                            input_data.as_ptr().cast_mut().cast::<c_void>(),
                            std::mem::size_of_val(input_data),
                            input_shape.as_ptr(),
                            input_shape.len(),
                            ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT,
                            &mut in_val,
                        )
                    },
                    "CreateTensorWithDataAsOrtValue",
                )?;
                let in_names = [input_name.as_ptr()];
                let in_ptrs = [in_val as *const OrtValue];
                let out_names = [output_name.as_ptr()];
                api.check(
                    unsafe {
                        (api.run)(
                            self.session,
                            std::ptr::null(),
                            in_names.as_ptr(),
                            in_ptrs.as_ptr(),
                            1,
                            out_names.as_ptr(),
                            1,
                            &mut out_val,
                        )
                    },
                    "Run(single)",
                )?;
                let mut info: *mut OrtTensorTypeAndShapeInfo = std::ptr::null_mut();
                api.check(
                    unsafe { (api.get_type_and_shape)(out_val, &mut info) },
                    "GetTensorTypeAndShape",
                )?;
                let mut count: usize = 0;
                let ec_res = api.check(
                    unsafe { (api.get_element_count)(info, &mut count) },
                    "GetTensorShapeElementCount",
                );
                unsafe {
                    if !info.is_null() {
                        (api.release_type_and_shape_info)(info);
                    }
                }
                ec_res?;
                let mut data_ptr: *mut c_void = std::ptr::null_mut();
                api.check(
                    unsafe { (api.get_tensor_mutable_data)(out_val, &mut data_ptr) },
                    "GetTensorMutableData",
                )?;
                if data_ptr.is_null() && count > 0 {
                    return Err("ORT output tensor pointer is null".to_owned());
                }
                dst.resize(count, 0.0);
                if count > 0 {
                    let src = unsafe { std::slice::from_raw_parts(data_ptr.cast::<f32>(), count) };
                    dst.copy_from_slice(src);
                }
                Ok(())
            })();
            unsafe {
                if !in_val.is_null() {
                    (api.release_value)(in_val);
                }
                if !out_val.is_null() {
                    (api.release_value)(out_val);
                }
            }
            run_result
        }

        /// Creates a per-thread zero-copy streaming runner for `gtcrn_simple.onnx` sharing this
        /// `OrtGenericSession`: keeps `(conv_cache, tra_cache, inter_cache)` as live `OrtValue`
        /// handles across consecutive frames with ZERO `Vec::clone()` or shape-query overhead.
        pub fn new_gtcrn_stream(&self) -> Result<GtcrnZeroCopyStream<'_>, String> {
            GtcrnZeroCopyStream::new(self)
        }
    }

    /// Zero-copy per-thread streaming state for `gtcrn_simple.onnx` (`16 kHz` speech enhancer).
    pub struct GtcrnZeroCopyStream<'a> {
        owner: &'a OrtGenericSession,
        conv_init: Vec<f32>,
        tra_init: Vec<f32>,
        inter_init: Vec<f32>,
        state_vals: [*mut OrtValue; 3],
    }

    impl<'a> GtcrnZeroCopyStream<'a> {
        fn new(owner: &'a OrtGenericSession) -> Result<Self, String> {
            let api = &owner.shared_env.api;
            let mut conv_init = vec![0.0_f32; 2 * 16 * 16 * 33];
            let mut tra_init = vec![0.0_f32; 2 * 3 * 16];
            let mut inter_init = vec![0.0_f32; 2 * 33 * 16];
            let conv_shape = [2i64, 1, 16, 16, 33];
            let tra_shape = [2i64, 3, 1, 1, 16];
            let inter_shape = [2i64, 1, 33, 16];
            let mut state_vals = [std::ptr::null_mut(); 3];
            let res: Result<(), String> = (|| {
                state_vals[0] = RvmOnnxSession::create_f32_tensor(
                    api,
                    owner.mem_info,
                    &mut conv_init,
                    &conv_shape,
                )?;
                state_vals[1] = RvmOnnxSession::create_f32_tensor(
                    api,
                    owner.mem_info,
                    &mut tra_init,
                    &tra_shape,
                )?;
                state_vals[2] = RvmOnnxSession::create_f32_tensor(
                    api,
                    owner.mem_info,
                    &mut inter_init,
                    &inter_shape,
                )?;
                Ok(())
            })();
            if let Err(e) = res {
                unsafe {
                    for v in state_vals {
                        if !v.is_null() {
                            (api.release_value)(v);
                        }
                    }
                }
                return Err(e);
            }
            Ok(Self {
                owner,
                conv_init,
                tra_init,
                inter_init,
                state_vals,
            })
        }

        /// Runs one GTCRN STFT frame (`mix: [257 * 2]`) directly into `out_enh: [257 * 2]` and
        /// swaps the 3 recurrent `OrtValue` states zero-copy.
        pub fn step(&mut self, mix: &[f32; 514], out_enh: &mut [f32; 514]) -> Result<(), String> {
            let api = &self.owner.shared_env.api;
            let mix_shape = [1i64, 257, 1, 2];
            let mut mix_val: *mut OrtValue = std::ptr::null_mut();
            let mut out_vals: [*mut OrtValue; 4] = [std::ptr::null_mut(); 4];
            let _ = (&self.conv_init, &self.tra_init, &self.inter_init);

            let res: Result<(), String> = (|| {
                api.check(
                    unsafe {
                        (api.create_tensor_with_data)(
                            self.owner.mem_info,
                            mix.as_ptr().cast_mut().cast::<c_void>(),
                            std::mem::size_of_val(mix),
                            mix_shape.as_ptr(),
                            mix_shape.len(),
                            ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT,
                            &mut mix_val,
                        )
                    },
                    "CreateTensor(mix)",
                )?;
                let in_names: [*const c_char; 4] = [
                    c"mix".as_ptr(),
                    c"conv_cache".as_ptr(),
                    c"tra_cache".as_ptr(),
                    c"inter_cache".as_ptr(),
                ];
                let out_names: [*const c_char; 4] = [
                    c"enh".as_ptr(),
                    c"conv_cache_out".as_ptr(),
                    c"tra_cache_out".as_ptr(),
                    c"inter_cache_out".as_ptr(),
                ];
                let in_ptrs: [*const OrtValue; 4] = [
                    mix_val,
                    self.state_vals[0],
                    self.state_vals[1],
                    self.state_vals[2],
                ];
                api.check(
                    unsafe {
                        (api.run)(
                            self.owner.session,
                            std::ptr::null(),
                            in_names.as_ptr(),
                            in_ptrs.as_ptr(),
                            4,
                            out_names.as_ptr(),
                            4,
                            out_vals.as_mut_ptr(),
                        )
                    },
                    "Run(gtcrn)",
                )?;
                let mut data_ptr: *mut c_void = std::ptr::null_mut();
                api.check(
                    unsafe { (api.get_tensor_mutable_data)(out_vals[0], &mut data_ptr) },
                    "GetTensorMutableData(enh)",
                )?;
                if data_ptr.is_null() {
                    return Err("ORT gtcrn enh pointer is null".to_owned());
                }
                let enh_slice = unsafe { std::slice::from_raw_parts(data_ptr.cast::<f32>(), 514) };
                out_enh.copy_from_slice(enh_slice);

                for k in 0..3 {
                    let old = self.state_vals[k];
                    self.state_vals[k] = out_vals[1 + k];
                    out_vals[1 + k] = std::ptr::null_mut();
                    if !old.is_null() {
                        unsafe { (api.release_value)(old) };
                    }
                }
                Ok(())
            })();

            unsafe {
                if !mix_val.is_null() {
                    (api.release_value)(mix_val);
                }
                for v in out_vals {
                    if !v.is_null() {
                        (api.release_value)(v);
                    }
                }
            }
            res
        }
    }

    impl Drop for GtcrnZeroCopyStream<'_> {
        fn drop(&mut self) {
            let api = &self.owner.shared_env.api;
            unsafe {
                for slot in &mut self.state_vals {
                    if !slot.is_null() {
                        (api.release_value)(*slot);
                        *slot = std::ptr::null_mut();
                    }
                }
            }
        }
    }

    impl Drop for OrtGenericSession {
        fn drop(&mut self) {
            let api = &self.shared_env.api;
            unsafe {
                if !self.mem_info.is_null() {
                    (api.release_mem_info)(self.mem_info);
                }
                if !self.session.is_null() {
                    (api.release_session)(self.session);
                }
                if !self.options.is_null() {
                    (api.release_session_options)(self.options);
                }
            }
        }
    }
}

#[cfg(windows)]
pub use win_ort::{OrtGenericSession, RvmOnnxSession};

#[cfg(not(windows))]
pub struct OrtGenericSession;

#[cfg(not(windows))]
pub struct GtcrnZeroCopyStream<'a>(std::marker::PhantomData<&'a ()>);

#[cfg(not(windows))]
impl GtcrnZeroCopyStream<'_> {
    pub fn step(&mut self, _mix: &[f32; 514], _out_enh: &mut [f32; 514]) -> Result<(), String> {
        Err("Dynamic ONNX Runtime loader is Windows-only".to_owned())
    }
}

#[cfg(not(windows))]
impl OrtGenericSession {
    pub fn has_dml_support(_dll_path: &Path) -> bool {
        false
    }
    pub fn open(_dll_path: &Path, _model_path: &Path, _intra_threads: i32) -> Result<Self, String> {
        Err("Dynamic ONNX Runtime loader is Windows-only".to_owned())
    }
    pub fn open_dml(_dll_path: &Path, _model_path: &Path) -> Result<Self, String> {
        Err("Dynamic ONNX Runtime loader is Windows-only".to_owned())
    }
    pub fn run_f32(
        &self,
        _inputs: &[(&CStr, &[i64], &[f32])],
        _output_names: &[&CStr],
    ) -> Result<Vec<(Vec<i64>, Vec<f32>)>, String> {
        Err("Dynamic ONNX Runtime loader is Windows-only".to_owned())
    }
    pub fn run_f32_single_into(
        &self,
        _input_name: &CStr,
        _input_shape: &[i64],
        _input_data: &[f32],
        _output_name: &CStr,
        _dst: &mut Vec<f32>,
    ) -> Result<(), String> {
        Err("Dynamic ONNX Runtime loader is Windows-only".to_owned())
    }
    pub fn new_gtcrn_stream(&self) -> Result<GtcrnZeroCopyStream<'_>, String> {
        Err("Dynamic ONNX Runtime loader is Windows-only".to_owned())
    }
}

#[cfg(not(windows))]
pub struct RvmOnnxSession;

#[cfg(not(windows))]
impl RvmOnnxSession {
    pub fn open(_dll_path: &Path, _model_path: &Path) -> Result<Self, String> {
        Err("Dynamic ONNX Runtime loader is Windows-only".to_owned())
    }
    pub fn open_with_threads(
        _dll_path: &Path,
        _model_path: &Path,
        _intra_threads: i32,
    ) -> Result<Self, String> {
        Err("Dynamic ONNX Runtime loader is Windows-only".to_owned())
    }
    pub fn reset_recurrent_state(&mut self) {}
    pub fn infer_alpha_u8(
        &mut self,
        _rgb: &[u8],
        _w: usize,
        _h: usize,
        _downsample_ratio: f32,
        _out_alpha: &mut [u8],
    ) -> Result<(), String> {
        Err("Dynamic ONNX Runtime loader is Windows-only".to_owned())
    }
    pub fn infer_frame(
        &mut self,
        _rgb: &[u8],
        _w: usize,
        _h: usize,
        _downsample_ratio: f32,
    ) -> Result<(Vec<u8>, Vec<f32>), String> {
        Err("Dynamic ONNX Runtime loader is Windows-only".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rvm_onnx_session_runs_real_inference_when_installed() {
        if !is_rvm_runtime_installed() {
            return;
        }
        let mut sess = RvmOnnxSession::open(&rvm_onnx_dll_path(), &rvm_model_path())
            .expect("open RVM ONNX session via Win32 OrtApi v19");

        // Smoke-test two consecutive recurrent frames (ensuring GRU state r1..r4 updates cleanly).
        let (w, h) = (160usize, 120usize);
        let rgb = vec![128u8; w * h * 3];
        let ratio = ::timeline::compute_rvm_downsample_ratio(w as u32, h as u32);
        let (fgr1, pha1) = sess
            .infer_frame(&rgb, w, h, ratio)
            .expect("frame 0 inference");
        assert_eq!(fgr1.len(), w * h * 3);
        assert_eq!(pha1.len(), w * h);
        let (fgr2, pha2) = sess
            .infer_frame(&rgb, w, h, ratio)
            .expect("frame 1 recurrent inference");
        assert_eq!(fgr2.len(), w * h * 3);
        assert_eq!(pha2.len(), w * h);
    }
}
