//! Persistent crash & panic logger for AlurStudio (`%LOCALAPPDATA%\AlurStudio\crash.log`).
//!
//! Because release builds use `#![windows_subsystem = "windows"]` (no console stderr), any
//! uncaught Rust `panic!` or `eframe::run_native` error would otherwise exit silently with code
//! `101` and leave zero trace in Windows Event Viewer. Installing `install_crash_hooks()` at
//! startup records:
//! 1. All Rust panics (main UI thread and worker threads) with timestamp, PID, thread name,
//!    panic message, source `file:line:col`, and captured `Backtrace`.
//! 2. Fatal `eframe::run_native` return errors.
//! 3. Unhandled Win32 SEH exceptions (`0xC0000005`, `0xC00000FD`, `0xC0000409`, etc.) using a
//!    heap-free fixed-buffer `CreateFileW`/`WriteFile` writer safe even under stack overflow.

use std::backtrace::Backtrace;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

const MAX_CRASH_LOG_BYTES: u64 = 2 * 1024 * 1024;

static LOG_WRITE_LOCK: Mutex<()> = Mutex::new(());

#[cfg(target_os = "windows")]
static CRASH_LOG_WIDE_PATH: OnceLock<Vec<u16>> = OnceLock::new();

/// Returns `%LOCALAPPDATA%\AlurStudio\crash.log` (falling back to `%TEMP%\AlurStudio\crash.log`).
#[must_use]
pub fn crash_log_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("AlurStudio").join("crash.log")
}

/// Installs the global Rust panic hook and (on Windows) Win32 unhandled SEH exception filter.
pub fn install_crash_hooks() {
    let path = crash_log_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    rotate_if_oversized(&path);

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::ffi::OsStrExt;
        let _ = CRASH_LOG_WIDE_PATH.set(
            path.as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect(),
        );
        install_windows_seh_filter();
    }

    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let report = format_panic_report(info);
        append_report_to_path(&path, &report);
        prev_hook(info);
    }));
}

/// Records a non-panic fatal application error (e.g. `eframe::run_native` returning `Err`).
pub fn log_fatal_error(context: &str, message: &str) {
    let path = crash_log_path();
    log_fatal_error_to_path(&path, context, message);
}

fn log_fatal_error_to_path(path: &Path, context: &str, message: &str) {
    let ts = local_timestamp();
    let pid = std::process::id();
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    let version = env!("CARGO_PKG_VERSION");
    let bt = Backtrace::force_capture();
    let report = format!(
        "========================================================================\n\
         [{ts}] FATAL ERROR ({context})\n\
         App     : AlurStudio v{version} ({profile}) PID={pid}\n\
         Message : {message}\n\
         Backtrace:\n{bt}\n\n"
    );
    append_report_to_path(path, &report);
}

fn format_panic_report(info: &PanicHookInfo<'_>) -> String {
    let ts = local_timestamp();
    let pid = std::process::id();
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    let version = env!("CARGO_PKG_VERSION");
    let current = std::thread::current();
    let thread_name = current.name().unwrap_or("<unnamed>");
    let thread_id = current.id();
    let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
        (*s).to_owned()
    } else if let Some(s) = info.payload().downcast_ref::<String>() {
        s.clone()
    } else {
        "<non-string panic payload>".to_owned()
    };
    let location = info.location().map_or_else(
        || "<unknown location>".to_owned(),
        |loc| format!("{}:{}:{}", loc.file(), loc.line(), loc.column()),
    );
    let bt = Backtrace::force_capture();
    format!(
        "========================================================================\n\
         [{ts}] RUST PANIC\n\
         App      : AlurStudio v{version} ({profile}) PID={pid}\n\
         Thread   : {thread_name} ({thread_id:?})\n\
         Location : {location}\n\
         Message  : {payload}\n\
         Backtrace:\n{bt}\n\n"
    )
}

fn rotate_if_oversized(path: &Path) {
    if let Ok(meta) = fs::metadata(path)
        && meta.len() >= MAX_CRASH_LOG_BYTES
    {
        let prev = path.with_file_name("crash.prev.log");
        let _ = fs::remove_file(&prev);
        let _ = fs::rename(path, &prev);
    }
}

fn append_report_to_path(path: &Path, report: &str) {
    let _guard = LOG_WRITE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    rotate_if_oversized(path);
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(report.as_bytes());
        let _ = file.flush();
        let _ = file.sync_all();
    }
}

fn local_timestamp() -> String {
    #[cfg(target_os = "windows")]
    {
        #[repr(C)]
        #[derive(Default)]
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
            fn GetLocalTime(lp_system_time: *mut SystemTime);
        }
        let mut st = SystemTime::default();
        // SAFETY: `st` is a valid stack-allocated Win32 SYSTEMTIME struct.
        unsafe { GetLocalTime(&mut st) };
        return format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
            st.year, st.month, st.day, st.hour, st.minute, st.second, st.milliseconds
        );
    }
    #[cfg(not(target_os = "windows"))]
    {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        format!("unix:{secs}")
    }
}

/// Formats a heap-free fixed-buffer ASCII SEH crash header for native Win32 exceptions.
fn format_seh_exception_line<'a>(
    buf: &'a mut [u8; 256],
    code: u32,
    address: usize,
    pid: u32,
) -> &'a [u8] {
    struct FixedWriter<'b> {
        buf: &'b mut [u8],
        pos: usize,
    }
    impl FixedWriter<'_> {
        fn push_bytes(&mut self, src: &[u8]) {
            let avail = self.buf.len().saturating_sub(self.pos);
            let n = src.len().min(avail);
            self.buf[self.pos..self.pos + n].copy_from_slice(&src[..n]);
            self.pos += n;
        }
        fn push_hex(&mut self, val: u64, digits: usize) {
            const HEX: &[u8; 16] = b"0123456789ABCDEF";
            self.push_bytes(b"0x");
            for shift in (0..digits).rev() {
                let nib = ((val >> (shift * 4)) & 0xF) as usize;
                self.push_bytes(&[HEX[nib]]);
            }
        }
        fn push_dec(&mut self, mut val: u32) {
            let mut tmp = [0u8; 10];
            let mut n = 0usize;
            if val == 0 {
                self.push_bytes(b"0");
                return;
            }
            while val > 0 && n < tmp.len() {
                tmp[n] = b'0' + (val % 10) as u8;
                val /= 10;
                n += 1;
            }
            while n > 0 {
                n -= 1;
                self.push_bytes(&[tmp[n]]);
            }
        }
    }

    let label: &[u8] = match code {
        0xC000_0005 => b"ACCESS_VIOLATION",
        0xC000_00FD => b"STACK_OVERFLOW",
        0xC000_0409 => b"STACK_BUFFER_OVERRUN/FAST_FAIL",
        0xC000_0374 => b"HEAP_CORRUPTION",
        0xC000_001D => b"ILLEGAL_INSTRUCTION",
        0xC000_0094 => b"INTEGER_DIVIDE_BY_ZERO",
        _ => b"WIN32_SEH",
    };

    let mut w = FixedWriter { buf, pos: 0 };
    w.push_bytes(b"========================================================================\n");
    w.push_bytes(b"WIN32 UNHANDLED EXCEPTION (");
    w.push_bytes(label);
    w.push_bytes(b")\nPID=");
    w.push_dec(pid);
    w.push_bytes(b" Code=");
    w.push_hex(u64::from(code), 8);
    w.push_bytes(b" Addr=");
    w.push_hex(address as u64, std::mem::size_of::<usize>() * 2);
    w.push_bytes(b"\n\n");
    let len = w.pos;
    &buf[..len]
}

#[cfg(target_os = "windows")]
fn install_windows_seh_filter() {
    use std::ffi::c_void;

    #[repr(C)]
    struct ExceptionRecord {
        exception_code: u32,
        exception_flags: u32,
        exception_record: *mut ExceptionRecord,
        exception_address: *mut c_void,
        number_parameters: u32,
    }

    #[repr(C)]
    struct ExceptionPointers {
        exception_record: *mut ExceptionRecord,
        context_record: *mut c_void,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetThreadStackGuarantee(stack_size_in_bytes: *mut u32) -> i32;
        fn SetUnhandledExceptionFilter(
            filter: Option<unsafe extern "system" fn(*mut ExceptionPointers) -> i32>,
        ) -> *mut c_void;
        fn CreateFileW(
            file_name: *const u16,
            desired_access: u32,
            share_mode: u32,
            security_attributes: *mut c_void,
            creation_disposition: u32,
            flags_and_attributes: u32,
            template_file: isize,
        ) -> isize;
        fn WriteFile(
            file: isize,
            buffer: *const u8,
            bytes_to_write: u32,
            bytes_written: *mut u32,
            overlapped: *mut c_void,
        ) -> i32;
        fn CloseHandle(handle: isize) -> i32;
        fn GetCurrentProcessId() -> u32;
    }

    unsafe extern "system" fn unhandled_exception_filter(info: *mut ExceptionPointers) -> i32 {
        const EXCEPTION_CONTINUE_SEARCH: i32 = 0;
        const FILE_APPEND_DATA: u32 = 0x0004;
        const FILE_SHARE_READ_WRITE: u32 = 0x0001 | 0x0002;
        const OPEN_ALWAYS: u32 = 4;
        const FILE_ATTRIBUTE_NORMAL: u32 = 0x0080;
        const INVALID_HANDLE_VALUE: isize = -1;

        let (code, addr) = if !info.is_null() {
            // SAFETY: OS provides a valid `EXCEPTION_POINTERS` struct to the exception filter.
            let rec = unsafe { (*info).exception_record };
            if !rec.is_null() {
                unsafe { ((*rec).exception_code, (*rec).exception_address as usize) }
            } else {
                (0, 0)
            }
        } else {
            (0, 0)
        };

        if let Some(wide_path) = CRASH_LOG_WIDE_PATH.get() {
            // SAFETY: `GetCurrentProcessId` takes no pointers; `wide_path` is NUL-terminated UTF-16.
            let pid = unsafe { GetCurrentProcessId() };
            let mut stack_buf = [0u8; 256];
            let msg = format_seh_exception_line(&mut stack_buf, code, addr, pid);
            let h = unsafe {
                CreateFileW(
                    wide_path.as_ptr(),
                    FILE_APPEND_DATA,
                    FILE_SHARE_READ_WRITE,
                    std::ptr::null_mut(),
                    OPEN_ALWAYS,
                    FILE_ATTRIBUTE_NORMAL,
                    0,
                )
            };
            if h != INVALID_HANDLE_VALUE && h != 0 {
                let mut written = 0u32;
                let _ = unsafe {
                    WriteFile(
                        h,
                        msg.as_ptr(),
                        msg.len() as u32,
                        &mut written,
                        std::ptr::null_mut(),
                    )
                };
                let _ = unsafe { CloseHandle(h) };
            }
        }
        EXCEPTION_CONTINUE_SEARCH
    }

    let mut stack_guarantee: u32 = 32 * 1024;
    // SAFETY: Standard Win32 calls with valid stack pointer and static function pointer.
    unsafe {
        let _ = SetThreadStackGuarantee(&mut stack_guarantee);
        let _ = SetUnhandledExceptionFilter(Some(unhandled_exception_filter));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crash_log_records_fatal_error_and_formats_seh_lines_cleanly() {
        let dir = std::env::temp_dir().join(format!("alur_crash_log_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let log_path = dir.join("crash.log");

        log_fatal_error_to_path(&log_path, "eframe::run_native", "simulated OpenGL context loss");
        let content = fs::read_to_string(&log_path).expect("crash.log should be written");
        assert!(content.contains("FATAL ERROR (eframe::run_native)"));
        assert!(content.contains("simulated OpenGL context loss"));
        assert!(content.contains("Backtrace:"));

        let mut buf = [0u8; 256];
        let seh = format_seh_exception_line(&mut buf, 0xC000_0005, 0x0000_7FF6_1234_ABCD, 4242);
        let seh_str = std::str::from_utf8(seh).expect("valid ASCII SEH report");
        assert!(seh_str.contains("ACCESS_VIOLATION"));
        assert!(seh_str.contains("PID=4242"));
        assert!(seh_str.contains("Code=0xC0000005"));
        assert!(seh_str.contains("1234ABCD"));

        let _ = fs::remove_dir_all(&dir);
    }
}
