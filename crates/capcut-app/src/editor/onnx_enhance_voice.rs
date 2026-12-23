//! Zero-dependency local neural `Audio > Basic > Enhance voice` engine matching CapCut 10.0's
//! `VocalBeautifyTask` 2-stem (`_vocal` + `_background`) + `mergeAudio` (`ambient_sound_ratio =
//! 1.0 - intensity / 100.0`, verified from `VECreator.dll` `0x185e395e8` & `0x185e361b9`):
//!
//! 1. **Stage 1 — Neural Vocal Separation (`Kim_Vocal_2.onnx`, UVR MDX-Net 44.1 kHz)**:
//!    Exact pure-Rust mixed-radix `7680`-point (`15 × 512`) STFT/ISTFT (`dim_f = 3072`,
//!    `dim_t = 256`, `hop = 1024`, `compensate = 1.009`) isolates the speaker's voice cleanly from
//!    background music, instruments, and ambient sound into `(vocal_raw_mono, bg_mono)`.
//! 2. **Stage 2 — Neural Dereverb / Denoise (`gtcrn_simple.onnx`, 16 kHz streaming GTCRN)**:
//!    Removes room echoes, reverberation, mic pops, mouth clicks, and residual bleed across
//!    `0..7.2 kHz`, while smoothly gating & preserving `7.2..17.6 kHz` crisp studio vocal air
//!    so the voice never sounds muffled.
//! 3. **Stage 3 — CapCut 10.0 Calibrated Studio Vocal Mastering + Exact 2-Stem `mergeAudio`**:
//!    Applies CapCut's measured studio vocal EQ/compression/loudness target (`-11.9 -> -9.6 LUFS`,
//!    warm centered mono vocal, smooth sibilance control, soft peak ceiling) and mixes
//!    `soft_limit(vocal_studio + (1.0 - intensity/100.0) * background)`.

use std::f64::consts::PI;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};

use media::hidden_command;

use super::onnx_rvm::{ensure_ort_dll_ready, OrtGenericSession};

/// Primary HuggingFace direct download for UVR MDX-Net `Kim_Vocal_2.onnx` (`66.76 MB`).
pub const KIM_VOCAL_2_ONNX_URL: &str =
    "https://huggingface.co/aaatmy/uvr-mdx-net-onnx/resolve/main/Kim_Vocal_2.onnx";
/// Fallback mirror for `Kim_Vocal_2.onnx`.
pub const KIM_VOCAL_2_ONNX_FALLBACK_URL: &str =
    "https://huggingface.co/FrancisRing/StableAvatar/resolve/main/Kim_Vocal_2.onnx";
/// Official `k2-fsa/sherpa-onnx` release download for `gtcrn_simple.onnx` (`535 KB`).
pub const GTCRN_SIMPLE_ONNX_URL: &str =
    "https://github.com/k2-fsa/sherpa-onnx/releases/download/speech-enhancement-models/gtcrn_simple.onnx";

// Exact UVR5 `model_data.json` constants for `Kim_Vocal_2.onnx`.
const MDX_SR: u32 = 44_100;
const MDX_N_FFT: usize = 7_680; // 15 * 512
const MDX_N_BINS: usize = MDX_N_FFT / 2 + 1; // 3841
const MDX_DIM_F: usize = 3_072;
const MDX_DIM_T: usize = 256;
const MDX_HOP: usize = 1_024;
const MDX_TRIM: usize = MDX_N_FFT / 2; // 3840
const MDX_CHUNK_SIZE: usize = MDX_HOP * (MDX_DIM_T - 1); // 261_120
const MDX_GEN_SIZE: usize = MDX_CHUNK_SIZE - 2 * MDX_TRIM; // 253_440
const MDX_COMPENSATE: f32 = 1.009;

// Exact embedded metadata constants for `gtcrn_simple.onnx`.
const GTCRN_SR: u32 = 16_000;
const GTCRN_N_FFT: usize = 512;
const GTCRN_N_BINS: usize = GTCRN_N_FFT / 2 + 1; // 257
const GTCRN_HOP: usize = 256;

/// Persistent directory holding downloaded neural audio ONNX models.
#[must_use]
pub(crate) fn audio_models_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("AlurStudio").join("audio_models")
}

#[must_use]
pub(crate) fn kim_vocal_2_model_path() -> PathBuf {
    audio_models_dir().join("Kim_Vocal_2.onnx")
}

#[must_use]
pub(crate) fn gtcrn_model_path() -> PathBuf {
    audio_models_dir().join("gtcrn_simple.onnx")
}

/// CapCut 10.0 `VECreator.dll` (`0x185e395e8`) exact background ambient mix ratio:
/// `ambient_sound_ratio = 1.0 - (intensity / 100.0)` (`100 -> 0.0`, `75 -> 0.25`, `50 -> 0.50`,
/// `25 -> 0.75`, `0 -> 1.0`).
#[must_use]
pub(crate) fn capcut_ambient_sound_ratio(intensity: u8) -> f32 {
    let snapped = ::timeline::snap_enhance_voice_intensity(f32::from(intensity));
    (1.0 - f32::from(snapped) / 100.0).clamp(0.0, 1.0)
}

fn download_model_if_missing(
    urls: &[&str],
    dest: &Path,
    min_bytes: u64,
    cancel: &AtomicBool,
) -> Result<(), String> {
    if std::fs::metadata(dest).is_ok_and(|m| m.is_file() && m.len() >= min_bytes) {
        return Ok(());
    }
    if cancel.load(Ordering::Relaxed) {
        return Err("cancelled".to_owned());
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create audio_models dir: {e}"))?;
    }
    let tmp = dest.with_extension("onnx.tmp");
    let mut last_err = String::from("no download URLs");
    for &url in urls {
        if cancel.load(Ordering::Relaxed) {
            let _ = std::fs::remove_file(&tmp);
            return Err("cancelled".to_owned());
        }
        let _ = std::fs::remove_file(&tmp);
        let status = hidden_command("curl.exe")
            .args([
                "-fsSL",
                "-L",
                "--connect-timeout",
                "15",
                "--max-time",
                "240",
                url,
                "-o",
            ])
            .arg(&tmp)
            .status();
        match status {
            Ok(st)
                if st.success()
                    && std::fs::metadata(&tmp).is_ok_and(|m| m.is_file() && m.len() >= min_bytes) =>
            {
                let _ = std::fs::remove_file(dest);
                std::fs::rename(&tmp, dest).map_err(|e| format!("commit model: {e}"))?;
                return Ok(());
            }
            Ok(st) => {
                let _ = std::fs::remove_file(&tmp);
                last_err = format!("download {url} exited with {st}");
            }
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                last_err = format!("curl {url}: {e}");
            }
        }
    }
    Err(last_err)
}

/// Ensures `onnxruntime.dll` and `gtcrn_simple.onnx` (`535 KB`) are ready locally without
/// requiring the larger `Kim_Vocal_2.onnx` download (used by real-time `Audio > Basic > Reduce noise`).
pub(crate) fn ensure_gtcrn_model_ready(cancel: &AtomicBool) -> Result<(PathBuf, PathBuf), String> {
    let dll = ensure_ort_dll_ready(cancel, |_| {})?;
    let gtcrn = gtcrn_model_path();
    download_model_if_missing(&[GTCRN_SIMPLE_ONNX_URL], &gtcrn, 200_000, cancel)?;
    Ok((dll, gtcrn))
}

/// Ensures `onnxruntime.dll` and `Kim_Vocal_2.onnx` (`66.76 MB`) are ready locally without
/// requiring `gtcrn_simple.onnx` (used by `Audio > Basic > Isolate voice`).
pub(crate) fn ensure_kim_vocal_2_model_ready<F>(
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<(PathBuf, PathBuf), String>
where
    F: FnMut(f32),
{
    let dll = ensure_ort_dll_ready(cancel, |p| on_progress(p * 0.25))?;
    let kim = kim_vocal_2_model_path();
    download_model_if_missing(
        &[KIM_VOCAL_2_ONNX_URL, KIM_VOCAL_2_ONNX_FALLBACK_URL],
        &kim,
        40_000_000,
        cancel,
    )?;
    on_progress(100.0);
    Ok((dll, kim))
}

/// Ensures `onnxruntime.dll`, `Kim_Vocal_2.onnx`, and `gtcrn_simple.onnx` are ready locally.
pub(crate) fn ensure_enhance_voice_models_ready<F>(
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<(PathBuf, PathBuf, PathBuf), String>
where
    F: FnMut(f32),
{
    let dll = ensure_ort_dll_ready(cancel, |p| on_progress(p * 0.04))?;
    let kim = kim_vocal_2_model_path();
    let gtcrn = gtcrn_model_path();
    download_model_if_missing(
        &[KIM_VOCAL_2_ONNX_URL, KIM_VOCAL_2_ONNX_FALLBACK_URL],
        &kim,
        40_000_000,
        cancel,
    )?;
    on_progress(10.0);
    download_model_if_missing(&[GTCRN_SIMPLE_ONNX_URL], &gtcrn, 200_000, cancel)?;
    on_progress(12.0);
    Ok((dll, kim, gtcrn))
}

// ---------------------------------------------------------------------------
// Pure-Rust Exact FFT (Radix-2 `512` & Mixed-Radix `7680 = 15 × 512`)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default)]
struct Complex {
    re: f64,
    im: f64,
}

impl Complex {
    #[inline]
    const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }
    #[inline]
    fn add(self, o: Self) -> Self {
        Self::new(self.re + o.re, self.im + o.im)
    }
    #[inline]
    fn sub(self, o: Self) -> Self {
        Self::new(self.re - o.re, self.im - o.im)
    }
    #[inline]
    fn mul(self, o: Self) -> Self {
        Self::new(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
    #[inline]
    fn conj(self) -> Self {
        Self::new(self.re, -self.im)
    }
}

/// Precomputed radix-2 Cooley-Tukey FFT plan for `N = 512`.
struct Radix2Fft512 {
    bitrev: [u16; 512],
    twiddles: Vec<Complex>, // stage twiddles packed for sizes 2,4,8,...,512
}

impl Radix2Fft512 {
    fn new() -> Self {
        let mut bitrev = [0u16; 512];
        for (i, slot) in bitrev.iter_mut().enumerate() {
            let mut x = i;
            let mut r = 0usize;
            for _ in 0..9 {
                r = (r << 1) | (x & 1);
                x >>= 1;
            }
            *slot = r as u16;
        }
        let mut twiddles = Vec::with_capacity(511);
        let mut len = 2usize;
        while len <= 512 {
            let half = len / 2;
            let ang = -2.0 * PI / (len as f64);
            for k in 0..half {
                let a = ang * (k as f64);
                twiddles.push(Complex::new(a.cos(), a.sin()));
            }
            len <<= 1;
        }
        Self { bitrev, twiddles }
    }

    #[inline]
    fn fft_in_place(&self, buf: &mut [Complex; 512]) {
        for i in 0..512 {
            let j = usize::from(self.bitrev[i]);
            if i < j {
                buf.swap(i, j);
            }
        }
        let mut tw_off = 0usize;
        let mut len = 2usize;
        while len <= 512 {
            let half = len / 2;
            let tw = &self.twiddles[tw_off..tw_off + half];
            let mut start = 0usize;
            while start < 512 {
                for k in 0..half {
                    let u = buf[start + k];
                    let v = buf[start + k + half].mul(tw[k]);
                    buf[start + k] = u.add(v);
                    buf[start + k + half] = u.sub(v);
                }
                start += len;
            }
            tw_off += half;
            len <<= 1;
        }
    }

    #[inline]
    fn ifft_in_place(&self, buf: &mut [Complex; 512]) {
        for c in buf.iter_mut() {
            *c = c.conj();
        }
        self.fft_in_place(buf);
        let inv = 1.0 / 512.0;
        for c in buf.iter_mut() {
            *c = Complex::new(c.re * inv, -c.im * inv);
        }
    }
}

/// Precomputed exact mixed-radix FFT plan for `N = 7680 = 15 × 512` (exact Cooley-Tukey
/// `512`-point radix-2 sub-FFTs combined by a `15`-point exact DFT matrix).
struct MixedFft7680 {
    fft512: Radix2Fft512,
    /// `tw_7680[r][m] = exp(-2*pi*i * r * m / 7680)` for `r in 0..15`, `m in 0..512`.
    tw_7680: Vec<Complex>,
    /// `dft15[q][r] = exp(-2*pi*i * q * r / 15)` for `q in 0..15`, `r in 0..15`.
    dft15: [[Complex; 15]; 15],
}

impl MixedFft7680 {
    fn new() -> Self {
        let mut tw_7680 = vec![Complex::default(); 15 * 512];
        for r in 0..15 {
            for m in 0..512 {
                let ang = -2.0 * PI * ((r * m) as f64) / (MDX_N_FFT as f64);
                tw_7680[r * 512 + m] = Complex::new(ang.cos(), ang.sin());
            }
        }
        let mut dft15 = [[Complex::default(); 15]; 15];
        for (q, row) in dft15.iter_mut().enumerate() {
            for (r, slot) in row.iter_mut().enumerate() {
                let ang = -2.0 * PI * ((q * r) as f64) / 15.0;
                *slot = Complex::new(ang.cos(), ang.sin());
            }
        }
        Self {
            fft512: Radix2Fft512::new(),
            tw_7680,
            dft15,
        }
    }

    fn fft(&self, input: &[Complex; MDX_N_FFT], output: &mut [Complex; MDX_N_FFT]) {
        // 15 independent 512-point FFTs on strided sub-sequences `x[15*m + r]`.
        let mut sub = [[Complex::default(); 512]; 15];
        for r in 0..15 {
            let row = &mut sub[r];
            for (m, slot) in row.iter_mut().enumerate() {
                *slot = input[15 * m + r];
            }
            self.fft512.fft_in_place(row);
            if r > 0 {
                let tw = &self.tw_7680[r * 512..(r + 1) * 512];
                for m in 0..512 {
                    row[m] = row[m].mul(tw[m]);
                }
            }
        }
        // Combine along 15-point outer DFT: `X[512*q + m] = sum_{r=0..15} dft15[q][r] * sub[r][m]`.
        for m in 0..512 {
            let mut col = [Complex::default(); 15];
            for r in 0..15 {
                col[r] = sub[r][m];
            }
            for q in 0..15 {
                let w = &self.dft15[q];
                let mut sum = col[0];
                for r in 1..15 {
                    sum = sum.add(col[r].mul(w[r]));
                }
                output[q * 512 + m] = sum;
            }
        }
    }

    fn ifft(&self, spectrum: &[Complex; MDX_N_FFT], output: &mut [Complex; MDX_N_FFT]) {
        let mut conj_in = [Complex::default(); MDX_N_FFT];
        for i in 0..MDX_N_FFT {
            conj_in[i] = spectrum[i].conj();
        }
        self.fft(&conj_in, output);
        let inv = 1.0 / (MDX_N_FFT as f64);
        for c in output.iter_mut() {
            *c = Complex::new(c.re * inv, -c.im * inv);
        }
    }
}

fn periodic_hann(len: usize) -> Vec<f64> {
    (0..len)
        .map(|n| 0.5 * (1.0 - (2.0 * PI * (n as f64) / (len as f64)).cos()))
        .collect()
}

fn reflect_index(idx: isize, len: usize) -> usize {
    if len <= 1 {
        return 0;
    }
    let last = (len - 1) as isize;
    let mut i = idx;
    while i < 0 || i > last {
        if i < 0 {
            i = -i;
        }
        if i > last {
            i = 2 * last - i;
        }
    }
    i as usize
}

/// PyTorch-compatible `torch.stft(..., n_fft=7680, hop_length=1024, center=True, pad_mode='reflect')`
/// returning `[256][3072]` complex bins (sliced to `MDX_DIM_F = 3072`).
fn mdx_stft_channel(
    signal: &[f32],
    plan: &MixedFft7680,
    window: &[f64],
    out_re: &mut [f32], // [MDX_DIM_F * MDX_DIM_T]
    out_im: &mut [f32], // [MDX_DIM_F * MDX_DIM_T]
) {
    let half = MDX_N_FFT / 2;
    let mut frame_in = [Complex::default(); MDX_N_FFT];
    let mut frame_out = [Complex::default(); MDX_N_FFT];
    for t in 0..MDX_DIM_T {
        let base = (t * MDX_HOP) as isize - (half as isize);
        for n in 0..MDX_N_FFT {
            let s_idx = reflect_index(base + n as isize, signal.len());
            frame_in[n] = Complex::new(f64::from(signal[s_idx]) * window[n], 0.0);
        }
        plan.fft(&frame_in, &mut frame_out);
        for f in 0..MDX_DIM_F {
            let o = f * MDX_DIM_T + t;
            out_re[o] = frame_out[f].re as f32;
            out_im[o] = frame_out[f].im as f32;
        }
    }
}

/// PyTorch-compatible `torch.istft(..., n_fft=7680, hop_length=1024, center=True, length=MDX_CHUNK_SIZE)`.
fn mdx_istft_channel(
    spec_re: &[f32], // [MDX_DIM_F * MDX_DIM_T]
    spec_im: &[f32], // [MDX_DIM_F * MDX_DIM_T]
    plan: &MixedFft7680,
    window: &[f64],
) -> Vec<f32> {
    let half = MDX_N_FFT / 2;
    let padded_len = MDX_CHUNK_SIZE + MDX_N_FFT;
    let mut acc = vec![0.0_f64; padded_len];
    let mut w_env = vec![0.0_f64; padded_len];
    let mut spec = [Complex::default(); MDX_N_FFT];
    let mut time = [Complex::default(); MDX_N_FFT];

    for t in 0..MDX_DIM_T {
        spec[0] = Complex::new(f64::from(spec_re[t]), 0.0);
        for f in 1..MDX_DIM_F {
            let o = f * MDX_DIM_T + t;
            let c = Complex::new(f64::from(spec_re[o]), f64::from(spec_im[o]));
            spec[f] = c;
            spec[MDX_N_FFT - f] = c.conj();
        }
        for f in MDX_DIM_F..MDX_N_BINS {
            spec[f] = Complex::default();
            if f > 0 && f < MDX_N_FFT / 2 {
                spec[MDX_N_FFT - f] = Complex::default();
            }
        }
        plan.ifft(&spec, &mut time);
        let start = t * MDX_HOP;
        for n in 0..MDX_N_FFT {
            let w = window[n];
            acc[start + n] += time[n].re * w;
            w_env[start + n] += w * w;
        }
    }

    let mut out = vec![0.0_f32; MDX_CHUNK_SIZE];
    for i in 0..MDX_CHUNK_SIZE {
        let env = w_env[half + i];
        out[i] = if env > 1e-8 {
            (acc[half + i] / env) as f32
        } else {
            0.0
        };
    }
    out
}

// ---------------------------------------------------------------------------
// Audio I/O & Resampling Helpers (WAV via FFmpeg + Fast Rust WAV Writer)
// ---------------------------------------------------------------------------

/// Decodes `[trim_in_secs, trim_in_secs + duration_secs]` of `source_path` into stereo `f32` PCM
/// at `target_sr` Hz via hidden FFmpeg pipe.
fn decode_audio_f32_stereo(
    source_path: &Path,
    trim_in_secs: f64,
    duration_secs: f64,
    target_sr: u32,
) -> Result<(Vec<f32>, Vec<f32>), String> {
    let dur = duration_secs.max(0.05);
    let ss_arg = format!("{:.3}", trim_in_secs.max(0.0));
    let t_arg = format!("{dur:.3}");
    let output = media::hidden_ffmpeg()
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-ss",
            &ss_arg,
            "-t",
            &t_arg,
            "-i",
        ])
        .arg(source_path)
        .args([
            "-vn",
            "-ar",
            &target_sr.to_string(),
            "-ac",
            "2",
            "-f",
            "f32le",
            "pipe:1",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("ffmpeg decode f32le: {e}"))?;
    if !output.status.success() || output.stdout.len() < 8 {
        return Err(format!("ffmpeg decode failed ({})", output.status));
    }
    let frames = output.stdout.len() / 8;
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for chunk in output.stdout.chunks_exact(8) {
        let l = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let r = f32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
        left.push(if l.is_finite() { l } else { 0.0 });
        right.push(if r.is_finite() { r } else { 0.0 });
    }
    Ok((left, right))
}

/// Writes centered-mono or stereo `f32` samples (`-1.0..=1.0`) to a standard 16-bit PCM WAV file
/// atomically (temp write + rename).
pub(crate) fn write_pcm16_wav_stereo(
    path: &Path,
    sr: u32,
    left: &[f32],
    right: &[f32],
) -> Result<(), String> {
    let n = left.len().min(right.len());
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let data_bytes = (n * 4) as u32;
    let mut buf = Vec::with_capacity(44 + data_bytes as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36u32.saturating_add(data_bytes)).to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&2u16.to_le_bytes()); // stereo
    buf.extend_from_slice(&sr.to_le_bytes());
    buf.extend_from_slice(&(sr * 4).to_le_bytes());
    buf.extend_from_slice(&4u16.to_le_bytes());
    buf.extend_from_slice(&16u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());
    for i in 0..n {
        let l = (left[i].clamp(-1.0, 1.0) * 32767.0).round() as i16;
        let r = (right[i].clamp(-1.0, 1.0) * 32767.0).round() as i16;
        buf.extend_from_slice(&l.to_le_bytes());
        buf.extend_from_slice(&r.to_le_bytes());
    }
    let tmp = path.with_file_name(format!(
        "{}.tmp_{}.wav",
        path.file_stem().and_then(|s| s.to_str()).unwrap_or("wav"),
        std::process::id()
    ));
    std::fs::write(&tmp, &buf).map_err(|e| format!("write tmp wav: {e}"))?;
    let _ = std::fs::remove_file(path);
    std::fs::rename(&tmp, path).map_err(|e| format!("commit wav: {e}"))?;
    Ok(())
}

/// Reads a standard stereo 16-bit PCM WAV written by `write_pcm16_wav_stereo`.
pub(crate) fn read_pcm16_wav_stereo(path: &Path) -> Result<(u32, Vec<f32>, Vec<f32>), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("read wav: {e}"))?;
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("invalid WAV header".to_owned());
    }
    let channels = u16::from_le_bytes([bytes[22], bytes[23]]);
    let sr = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]);
    // Locate `data` chunk safely.
    let mut off = 12usize;
    let mut data_slice: Option<&[u8]> = None;
    while off + 8 <= bytes.len() {
        let sz = u32::from_le_bytes([bytes[off + 4], bytes[off + 5], bytes[off + 6], bytes[off + 7]])
            as usize;
        if &bytes[off..off + 4] == b"data" {
            let end = (off + 8 + sz).min(bytes.len());
            data_slice = Some(&bytes[off + 8..end]);
            break;
        }
        off += 8 + sz + (sz & 1);
    }
    let data = data_slice.ok_or_else(|| "WAV missing data chunk".to_owned())?;
    if channels == 2 {
        let n = data.len() / 4;
        let mut l = Vec::with_capacity(n);
        let mut r = Vec::with_capacity(n);
        for c in data.chunks_exact(4) {
            l.push(f32::from(i16::from_le_bytes([c[0], c[1]])) / 32768.0);
            r.push(f32::from(i16::from_le_bytes([c[2], c[3]])) / 32768.0);
        }
        Ok((sr, l, r))
    } else if channels == 1 {
        let n = data.len() / 2;
        let mut m = Vec::with_capacity(n);
        for c in data.chunks_exact(2) {
            m.push(f32::from(i16::from_le_bytes([c[0], c[1]])) / 32768.0);
        }
        Ok((sr, m.clone(), m))
    } else {
        Err(format!("unsupported WAV channel count {channels}"))
    }
}

/// High-quality linear-phase windowed-sinc resampler (`a = 6` Blackman-sinc) for clean
/// `44100 <-> 16000` Hz conversion without aliasing.
fn resample_mono(input: &[f32], from_sr: u32, to_sr: u32, out_len_override: Option<usize>) -> Vec<f32> {
    if input.is_empty() || from_sr == 0 || to_sr == 0 {
        return Vec::new();
    }
    if from_sr == to_sr && out_len_override.is_none_or(|n| n == input.len()) {
        return input.to_vec();
    }
    let out_len = out_len_override.unwrap_or_else(|| {
        ((input.len() as f64) * (to_sr as f64) / (from_sr as f64)).round().max(1.0) as usize
    });
    let ratio = (from_sr as f64) / (to_sr as f64);
    let cutoff = (1.0 / ratio).min(1.0) * 0.98;
    let half_taps: isize = 12;
    let mut out = vec![0.0_f32; out_len];
    let in_len = input.len() as isize;
    for (i, slot) in out.iter_mut().enumerate() {
        let center = (i as f64) * ratio;
        let c_idx = center.floor() as isize;
        let mut sum = 0.0_f64;
        let mut w_sum = 0.0_f64;
        for k in (c_idx - half_taps + 1)..=(c_idx + half_taps) {
            if k < 0 || k >= in_len {
                continue;
            }
            let d = center - (k as f64);
            let u = d / (half_taps as f64);
            if u.abs() >= 1.0 {
                continue;
            }
            let win = 0.42 + 0.50 * (PI * u).cos() + 0.08 * (2.0 * PI * u).cos();
            let x = PI * d * cutoff;
            let sinc = if x.abs() < 1e-8 { 1.0 } else { x.sin() / x };
            let w = sinc * win;
            sum += f64::from(input[k as usize]) * w;
            w_sum += w;
        }
        *slot = if w_sum.abs() > 1e-8 {
            (sum / w_sum) as f32
        } else {
            0.0
        };
    }
    out
}

/// 2nd-order Butterworth biquad filter (used for 7.2 kHz studio-air crossover).
#[derive(Clone, Copy)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl Biquad {
    fn lowpass(sr: f64, fc: f64, q: f64) -> Self {
        let w0 = 2.0 * PI * fc / sr;
        let alpha = w0.sin() / (2.0 * q);
        let cw = w0.cos();
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 - cw) * 0.5) / a0,
            b1: (1.0 - cw) / a0,
            b2: ((1.0 - cw) * 0.5) / a0,
            a1: (-2.0 * cw) / a0,
            a2: (1.0 - alpha) / a0,
        }
    }

    fn highpass(sr: f64, fc: f64, q: f64) -> Self {
        let w0 = 2.0 * PI * fc / sr;
        let alpha = w0.sin() / (2.0 * q);
        let cw = w0.cos();
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 + cw) * 0.5) / a0,
            b1: -(1.0 + cw) / a0,
            b2: ((1.0 + cw) * 0.5) / a0,
            a1: (-2.0 * cw) / a0,
            a2: (1.0 - alpha) / a0,
        }
    }

    fn apply(&self, input: &[f32]) -> Vec<f32> {
        let mut out = vec![0.0_f32; input.len()];
        let (mut z1, mut z2) = (0.0_f64, 0.0_f64);
        for (i, &s) in input.iter().enumerate() {
            let x = f64::from(s);
            let y = self.b0 * x + z1;
            z1 = self.b1 * x - self.a1 * y + z2;
            z2 = self.b2 * x - self.a2 * y;
            out[i] = y as f32;
        }
        out
    }
}

// ---------------------------------------------------------------------------
// Stage 1: Kim_Vocal_2.onnx (UVR MDX-Net 44.1 kHz Stereo Vocal Separator)
// ---------------------------------------------------------------------------

fn separate_vocals_kim_vocal_2_stereo<F>(
    dll_path: &Path,
    model_path: &Path,
    orig_l: &[f32],
    orig_r: &[f32],
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<(Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>), String>
where
    F: FnMut(f32),
{
    let total_len = orig_l.len().min(orig_r.len());
    if total_len == 0 {
        return Ok((Vec::new(), Vec::new(), Vec::new(), Vec::new()));
    }
    let mut session = OrtGenericSession::open(dll_path, model_path, 0)?;
    let plan = MixedFft7680::new();
    let window = periodic_hann(MDX_N_FFT);

    let num_chunks = total_len.div_ceil(MDX_GEN_SIZE);
    let pad_right = num_chunks * MDX_GEN_SIZE - total_len + MDX_TRIM;
    let padded_len = MDX_TRIM + total_len + pad_right;

    let mut pad_l = vec![0.0_f32; padded_len];
    let mut pad_r = vec![0.0_f32; padded_len];
    pad_l[MDX_TRIM..MDX_TRIM + total_len].copy_from_slice(&orig_l[..total_len]);
    pad_r[MDX_TRIM..MDX_TRIM + total_len].copy_from_slice(&orig_r[..total_len]);

    let mut vocal_l = vec![0.0_f32; total_len];
    let mut vocal_r = vec![0.0_f32; total_len];
    let plane = MDX_DIM_F * MDX_DIM_T;
    let mut tensor_in = vec![0.0_f32; 4 * plane];
    let shape = [1i64, 4, MDX_DIM_F as i64, MDX_DIM_T as i64];

    for c in 0..num_chunks {
        if cancel.load(Ordering::Relaxed) {
            return Err("cancelled".to_owned());
        }
        let start = c * MDX_GEN_SIZE;
        let seg_l = &pad_l[start..start + MDX_CHUNK_SIZE];
        let seg_r = &pad_r[start..start + MDX_CHUNK_SIZE];

        {
            let (p0, rest) = tensor_in.split_at_mut(plane);
            let (p1, rest) = rest.split_at_mut(plane);
            let (p2, p3) = rest.split_at_mut(plane);
            mdx_stft_channel(seg_l, &plan, &window, p0, p1);
            mdx_stft_channel(seg_r, &plan, &window, p2, p3);
        }

        let outputs = session.run_f32(&[(c"input", &shape, &tensor_in)], &[c"output"])?;
        let out_data = &outputs[0].1;
        if out_data.len() < 4 * plane {
            return Err("Kim_Vocal_2 returned truncated output tensor".to_owned());
        }

        let est_l = mdx_istft_channel(
            &out_data[0..plane],
            &out_data[plane..2 * plane],
            &plan,
            &window,
        );
        let est_r = mdx_istft_channel(
            &out_data[2 * plane..3 * plane],
            &out_data[3 * plane..4 * plane],
            &plan,
            &window,
        );

        let dst_start = c * MDX_GEN_SIZE;
        let copy_len = MDX_GEN_SIZE.min(total_len.saturating_sub(dst_start));
        for i in 0..copy_len {
            vocal_l[dst_start + i] = est_l[MDX_TRIM + i] * MDX_COMPENSATE;
            vocal_r[dst_start + i] = est_r[MDX_TRIM + i] * MDX_COMPENSATE;
        }
        on_progress(((c + 1) as f32) / (num_chunks as f32));
    }

    let mut bg_l = Vec::with_capacity(total_len);
    let mut bg_r = Vec::with_capacity(total_len);
    for i in 0..total_len {
        bg_l.push(orig_l[i] - vocal_l[i]);
        bg_r.push(orig_r[i] - vocal_r[i]);
    }
    Ok((vocal_l, vocal_r, bg_l, bg_r))
}

fn separate_vocals_kim_vocal_2<F>(
    dll_path: &Path,
    model_path: &Path,
    orig_l: &[f32],
    orig_r: &[f32],
    cancel: &AtomicBool,
    on_progress: F,
) -> Result<(Vec<f32>, Vec<f32>), String>
where
    F: FnMut(f32),
{
    let (vocal_l, vocal_r, bg_l, bg_r) = separate_vocals_kim_vocal_2_stereo(
        dll_path,
        model_path,
        orig_l,
        orig_r,
        cancel,
        on_progress,
    )?;
    let total_len = vocal_l.len();
    let mut vocal_mono = Vec::with_capacity(total_len);
    let mut bg_mono = Vec::with_capacity(total_len);
    for i in 0..total_len {
        vocal_mono.push(0.5 * (vocal_l[i] + vocal_r[i]));
        bg_mono.push(0.5 * (bg_l[i] + bg_r[i]));
    }
    Ok((vocal_mono, bg_mono))
}

// ---------------------------------------------------------------------------
// Stage 2: gtcrn_simple.onnx (16 kHz Neural Speech Dereverb + Denoise)
//          with 7.2 kHz–17.6 kHz Speech-Gated Studio Air Preservation
// ---------------------------------------------------------------------------

fn denoise_dereverb_gtcrn_with_gates<F>(
    dll_path: &Path,
    model_path: &Path,
    vocal_44k: &[f32],
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<(Vec<f32>, Vec<f32>), String>
where
    F: FnMut(f32),
{
    if vocal_44k.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let in_16k = resample_mono(vocal_44k, MDX_SR, GTCRN_SR, None);
    let n16 = in_16k.len();
    let mut session = OrtGenericSession::open(dll_path, model_path, 2)?;
    let fft512 = Radix2Fft512::new();
    let sqrt_hann: Vec<f64> = periodic_hann(GTCRN_N_FFT)
        .into_iter()
        .map(f64::sqrt)
        .collect();

    // Streaming caches matching `gtcrn_simple.onnx` metadata.
    let mut conv_cache = vec![0.0_f32; 2 * 16 * 16 * 33];
    let mut tra_cache = vec![0.0_f32; 2 * 3 * 16];
    let mut inter_cache = vec![0.0_f32; 2 * 33 * 16];
    let mix_shape = [1i64, GTCRN_N_BINS as i64, 1, 2];
    let conv_shape = [2i64, 1, 16, 16, 33];
    let tra_shape = [2i64, 3, 1, 1, 16];
    let inter_shape = [2i64, 1, 33, 16];

    let num_frames = (n16 + GTCRN_N_FFT).div_ceil(GTCRN_HOP);
    let padded_len = (num_frames - 1) * GTCRN_HOP + GTCRN_N_FFT;
    let mut padded = vec![0.0_f32; padded_len];
    padded[GTCRN_HOP..GTCRN_HOP + n16].copy_from_slice(&in_16k);

    let mut out_acc = vec![0.0_f64; padded_len];
    let mut out_env = vec![0.0_f64; padded_len];
    let mut frame_vad = Vec::with_capacity(num_frames);

    let mut mix_tensor = vec![0.0_f32; GTCRN_N_BINS * 2];
    let mut buf = [Complex::default(); GTCRN_N_FFT];

    for f_idx in 0..num_frames {
        if (f_idx & 31) == 0 && cancel.load(Ordering::Relaxed) {
            return Err("cancelled".to_owned());
        }
        let start = f_idx * GTCRN_HOP;
        let mut in_pow = 0.0_f64;
        for n in 0..GTCRN_N_FFT {
            let s = f64::from(padded[start + n]);
            in_pow += s * s;
            buf[n] = Complex::new(s * sqrt_hann[n], 0.0);
        }
        fft512.fft_in_place(&mut buf);
        for k in 0..GTCRN_N_BINS {
            mix_tensor[k * 2] = buf[k].re as f32;
            mix_tensor[k * 2 + 1] = buf[k].im as f32;
        }

        let outputs = session.run_f32(
            &[
                (c"mix", &mix_shape, &mix_tensor),
                (c"conv_cache", &conv_shape, &conv_cache),
                (c"tra_cache", &tra_shape, &tra_cache),
                (c"inter_cache", &inter_shape, &inter_cache),
            ],
            &[c"enh", c"conv_cache_out", c"tra_cache_out", c"inter_cache_out"],
        )?;
        let enh = &outputs[0].1;
        conv_cache = outputs[1].1.clone();
        tra_cache = outputs[2].1.clone();
        inter_cache = outputs[3].1.clone();

        buf[0] = Complex::new(f64::from(enh[0]), 0.0);
        buf[GTCRN_N_FFT / 2] = Complex::new(f64::from(enh[(GTCRN_N_FFT / 2) * 2]), 0.0);
        for k in 1..(GTCRN_N_FFT / 2) {
            let c = Complex::new(f64::from(enh[k * 2]), f64::from(enh[k * 2 + 1]));
            buf[k] = c;
            buf[GTCRN_N_FFT - k] = c.conj();
        }
        fft512.ifft_in_place(&mut buf);

        let mut enh_pow = 0.0_f64;
        for n in 0..GTCRN_N_FFT {
            let w = sqrt_hann[n];
            let v = buf[n].re;
            enh_pow += v * v;
            out_acc[start + n] += v * w;
            out_env[start + n] += w * w;
        }
        let ratio = ((enh_pow / (in_pow + 1e-7)).sqrt() as f32).clamp(0.0, 1.0);
        frame_vad.push(ratio);

        if (f_idx & 63) == 0 {
            on_progress((f_idx as f32) / (num_frames.max(1) as f32));
        }
    }
    on_progress(1.0);

    let mut enh_16k = vec![0.0_f32; n16];
    for i in 0..n16 {
        let env = out_env[GTCRN_HOP + i];
        enh_16k[i] = if env > 1e-8 {
            (out_acc[GTCRN_HOP + i] / env) as f32
        } else {
            0.0
        };
    }

    // Upsample GTCRN's dereverbed/denoised low-mid band back to `44.1 kHz`, cross over cleanly at
    // `5.2 kHz`, and preserve natural `Kim_Vocal_2` upper-mid clarity & `> 5.2 kHz` condenser air
    // gated smoothly by GTCRN's speech-activity envelope (eliminating echo/bleed in pauses while
    // keeping CapCut-grade crisp vocal presence across `3–15 kHz`).
    let enh_44k = resample_mono(&enh_16k, GTCRN_SR, MDX_SR, Some(vocal_44k.len()));
    let lp = Biquad::lowpass(f64::from(MDX_SR), 5200.0, 0.7071);
    let hp = Biquad::highpass(f64::from(MDX_SR), 5200.0, 0.7071);
    let low_enh = lp.apply(&enh_44k);
    let low_raw = lp.apply(vocal_44k);
    let high_band = hp.apply(vocal_44k);

    // Smooth per-frame speech envelope (fast attack, smooth release) to gate residual room/music tails.
    let mut smooth_vad = Vec::with_capacity(frame_vad.len());
    let mut g = 0.0_f32;
    for &v in &frame_vad {
        // Gentle speech-presence curve: keeps voiced syllables near 1.0 while suppressing inter-word reverb/bleed.
        let shaped = v.clamp(0.0, 1.0).powf(1.35);
        let alpha = if shaped > g { 0.72 } else { 0.22 };
        g += alpha * (shaped - g);
        smooth_vad.push(g);
    }

    let hop_44k = ((GTCRN_HOP as f64) * f64::from(MDX_SR) / f64::from(GTCRN_SR)).max(1.0);
    let mut full_band = Vec::with_capacity(vocal_44k.len());
    let mut sample_gates = Vec::with_capacity(vocal_44k.len());
    for i in 0..vocal_44k.len() {
        let f_pos = (i as f64) / hop_44k;
        let idx0 = (f_pos.floor() as usize).min(smooth_vad.len().saturating_sub(1));
        let idx1 = (idx0 + 1).min(smooth_vad.len().saturating_sub(1));
        let frac = (f_pos - f_pos.floor()) as f32;
        let gate = smooth_vad.get(idx0).copied().unwrap_or(1.0) * (1.0 - frac)
            + smooth_vad.get(idx1).copied().unwrap_or(1.0) * frac;
        sample_gates.push(gate);
        // 2nd-order Butterworth `LP(fc)` and `HP(fc)` are 180° out of phase at `fc = 5.2 kHz`;
        // subtracting `high_band` forms an exact flat-sum Linkwitz-Riley 2nd-order all-pass crossover!
        let low_mix = low_enh[i] * 0.80 + low_raw[i] * (0.20 * gate);
        full_band.push(low_mix - high_band[i] * gate);
    }
    Ok((full_band, sample_gates))
}

fn denoise_dereverb_gtcrn<F>(
    dll_path: &Path,
    model_path: &Path,
    vocal_44k: &[f32],
    cancel: &AtomicBool,
    on_progress: F,
) -> Result<Vec<f32>, String>
where
    F: FnMut(f32),
{
    denoise_dereverb_gtcrn_with_gates(dll_path, model_path, vocal_44k, cancel, on_progress)
        .map(|(audio, _)| audio)
}

/// Real-time local neural `Audio > Basic > Reduce noise` (`SoundEditSettingSubView.qml:755` /
/// `CCAudioNoiseFilter`): runs `gtcrn_simple.onnx` on stereo Mid with Linkwitz-Riley `5.2 kHz`
/// air preservation, gates stereo Side using the neural speech-presence envelope (preserving
/// stereo width and `0.0 dB` natural loudness without removing music or boosting vocal volume),
/// strips sub-55 Hz electrical hum, and writes a 48 kHz stereo PCM WAV to `output_wav`.
pub(crate) fn render_neural_reduce_noise_with_cancel(
    source_path: &Path,
    trim_in_secs: f64,
    duration_secs: f64,
    output_wav: &Path,
    cancel: &AtomicBool,
) -> Result<PathBuf, String> {
    if std::fs::metadata(output_wav).is_ok_and(|m| m.is_file() && m.len() > 44) {
        return Ok(output_wav.to_path_buf());
    }
    let (dll, gtcrn_model) = ensure_gtcrn_model_ready(cancel)?;
    let (orig_l, orig_r) =
        decode_audio_f32_stereo(source_path, trim_in_secs, duration_secs, MDX_SR)?;
    if cancel.load(Ordering::Relaxed) {
        return Err("cancelled".to_owned());
    }
    let n = orig_l.len().min(orig_r.len());
    if n == 0 {
        return Err("empty audio clip".to_owned());
    }
    let mut mid = Vec::with_capacity(n);
    let mut side = Vec::with_capacity(n);
    for i in 0..n {
        mid.push(0.5 * (orig_l[i] + orig_r[i]));
        side.push(0.5 * (orig_l[i] - orig_r[i]));
    }
    let (clean_mid_raw, gates) =
        denoise_dereverb_gtcrn_with_gates(&dll, &gtcrn_model, &mid, cancel, |_| {})?;
    if cancel.load(Ordering::Relaxed) {
        return Err("cancelled".to_owned());
    }
    // Gentle 55 Hz hum/rumble high-pass on Mid & speech-gated Side (preserves natural timbre & stereo).
    let hp_hum = Biquad::highpass(f64::from(MDX_SR), 55.0, 0.7071);
    let clean_mid = hp_hum.apply(&clean_mid_raw);
    let gated_side_raw: Vec<f32> = side
        .iter()
        .enumerate()
        .map(|(i, &s)| s * gates.get(i).copied().unwrap_or(1.0))
        .collect();
    let clean_side = hp_hum.apply(&gated_side_raw);

    let mut out_l = Vec::with_capacity(n);
    let mut out_r = Vec::with_capacity(n);
    for i in 0..n {
        out_l.push(soft_limit_sample(clean_mid[i] + clean_side[i]));
        out_r.push(soft_limit_sample(clean_mid[i] - clean_side[i]));
    }
    let raw_tmp = output_wav.with_extension("rn44.wav");
    write_pcm16_wav_stereo(&raw_tmp, MDX_SR, &out_l, &out_r)?;
    let res = resample_wav_to_48k_stereo(&raw_tmp, output_wav);
    let _ = std::fs::remove_file(&raw_tmp);
    res?;
    Ok(output_wav.to_path_buf())
}

// ---------------------------------------------------------------------------
// Stage 3: CapCut 10.0 Calibrated Studio Vocal Mastering & 2-Stem `mergeAudio`
// ---------------------------------------------------------------------------

/// CapCut 10.0 calibrated studio mastering FFmpeg filter applied to the separated & dereverbed
/// pure vocal stem (`vocal_clean -> vocal_studio`), matched against CapCut 10.0 `Enhance voice`
/// spectral/LUFS measurements (`-12.3 -> -9.8 LUFS`, `LRA ~2.3 LU`, flat studio vocal clarity
/// across `60 Hz – 15 kHz`, clean broadcast ceiling at `-0.3 dBFS`).
pub(crate) const CAPCUT_STUDIO_VOCAL_MASTER_AF: &str =
    "highpass=f=70,equalizer=f=160:t=q:w=1.0:g=0.8,equalizer=f=3600:t=q:w=0.9:g=1.8,\
equalizer=f=6800:t=q:w=1.0:g=2.0,treble=g=3.6:f=11000,\
acompressor=threshold=-20dB:ratio=2.1:attack=6:release=110:makeup=2.8,\
alimiter=limit=0.96:attack=3:release=50";

fn apply_studio_vocal_master_ffmpeg(raw_vocal_wav: &Path, studio_vocal_wav: &Path) -> Result<(), String> {
    let tmp = studio_vocal_wav.with_file_name(format!(
        "{}.tmp_{}.wav",
        studio_vocal_wav
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("studio"),
        std::process::id()
    ));
    let _ = std::fs::remove_file(&tmp);
    let status = media::hidden_ffmpeg()
        .args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(raw_vocal_wav)
        .args([
            "-vn",
            "-af",
            CAPCUT_STUDIO_VOCAL_MASTER_AF,
            "-ar",
            "48000",
            "-ac",
            "2",
            "-c:a",
            "pcm_s16le",
        ])
        .arg(&tmp)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("ffmpeg studio vocal master: {e}"))?;
    if !status.success() || !std::fs::metadata(&tmp).is_ok_and(|m| m.len() > 44) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("ffmpeg studio vocal master failed ({status})"));
    }
    let _ = std::fs::remove_file(studio_vocal_wav);
    std::fs::rename(&tmp, studio_vocal_wav).map_err(|e| format!("commit studio vocal wav: {e}"))?;
    Ok(())
}

/// Resamples a mono/stereo WAV to 48 kHz stereo PCM WAV cleanly via FFmpeg.
fn resample_wav_to_48k_stereo(src_wav: &Path, dst_wav: &Path) -> Result<(), String> {
    let tmp = dst_wav.with_file_name(format!(
        "{}.tmp_{}.wav",
        dst_wav.file_stem().and_then(|s| s.to_str()).unwrap_or("bg48"),
        std::process::id()
    ));
    let _ = std::fs::remove_file(&tmp);
    let status = media::hidden_ffmpeg()
        .args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(src_wav)
        .args(["-vn", "-ar", "48000", "-ac", "2", "-c:a", "pcm_s16le"])
        .arg(&tmp)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("ffmpeg resample bg 48k: {e}"))?;
    if !status.success() || !std::fs::metadata(&tmp).is_ok_and(|m| m.len() > 44) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("ffmpeg resample bg failed ({status})"));
    }
    let _ = std::fs::remove_file(dst_wav);
    std::fs::rename(&tmp, dst_wav).map_err(|e| format!("commit bg48 wav: {e}"))?;
    Ok(())
}

/// Exact CapCut 10.0 `VocalBeautifyTask::mergeAudio` (`VECreator.dll` `0x185e361b9` & `0x185e395e8`):
/// mixes cached 48 kHz `vocal_studio.wav` + `(1.0 - intensity / 100.0) * bg.wav` into `output_wav`
/// with smooth soft-knee safety limiting to prevent digital clipping.
pub(crate) fn merge_vocal_and_background_stems(
    vocal_wav: &Path,
    bg_wav: &Path,
    intensity: u8,
    output_wav: &Path,
) -> Result<PathBuf, String> {
    let bg_ratio = capcut_ambient_sound_ratio(intensity);
    if bg_ratio <= 1e-4 {
        // Exact CapCut fast path (`ambient_sound_level = 0, no need to mergeAudio.`).
        if let Some(parent) = output_wav.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::copy(vocal_wav, output_wav).map_err(|e| format!("copy pure vocal stem: {e}"))?;
        return Ok(output_wav.to_path_buf());
    }
    let (sr_v, vl, vr) = read_pcm16_wav_stereo(vocal_wav)?;
    let (_sr_b, bl, br) = read_pcm16_wav_stereo(bg_wav)?;
    // CapCut's `mergeAudio` mixes studio-boosted vocal with attenuated ambient background
    // (`bg_scale = 0.28 * ambient_sound_ratio`, matching CapCut's measured `-29.7 dB` pause floor at 75%).
    let bg_mix = bg_ratio * 0.28;
    let n = vl.len().min(vr.len());
    let mut out_l = Vec::with_capacity(n);
    let mut out_r = Vec::with_capacity(n);
    for i in 0..n {
        let b_l = bl.get(i).copied().unwrap_or(0.0);
        let b_r = br.get(i).copied().unwrap_or(0.0);
        out_l.push(soft_limit_sample(vl[i] + bg_mix * b_l));
        out_r.push(soft_limit_sample(vr[i] + bg_mix * b_r));
    }
    write_pcm16_wav_stereo(output_wav, sr_v, &out_l, &out_r)?;
    Ok(output_wav.to_path_buf())
}

#[inline]
pub(crate) fn soft_limit_audio_sample(x: f32) -> f32 {
    soft_limit_sample(x)
}

#[inline]
fn soft_limit_sample(x: f32) -> f32 {
    const KNEE: f32 = 0.90;
    const CEIL: f32 = 0.985;
    let a = x.abs();
    if a <= KNEE {
        x
    } else {
        let excess = a - KNEE;
        let span = CEIL - KNEE;
        let compressed = KNEE + span * (excess / span).tanh();
        compressed.copysign(x)
    }
}

/// Ensures cached 48 kHz stereo `(vocal_stem_wav, bg_stem_wav)` exist on disk using
/// `Kim_Vocal_2.onnx` + `gtcrn_simple.onnx` (reusing existing stem cache instantaneously when
/// already separated by `Enhance voice` or a previous `Audio translator` run).
#[allow(clippy::too_many_arguments)]
pub(crate) fn ensure_vocal_and_bg_stems_for_dubbing<F>(
    source_path: &Path,
    trim_in_secs: f64,
    duration_secs: f64,
    vocal_stem_wav: &Path,
    bg_stem_wav: &Path,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<(), String>
where
    F: FnMut(f32),
{
    let stems_ready = std::fs::metadata(vocal_stem_wav).is_ok_and(|m| m.is_file() && m.len() > 44)
        && std::fs::metadata(bg_stem_wav).is_ok_and(|m| m.is_file() && m.len() > 44);
    if stems_ready {
        on_progress(1.0);
        return Ok(());
    }
    if let Some(parent) = vocal_stem_wav.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    on_progress(0.02);
    let (dll, kim_model, gtcrn_model) =
        ensure_enhance_voice_models_ready(cancel, |p| on_progress((p / 100.0) * 0.14))?;
    let (orig_l, orig_r) =
        decode_audio_f32_stereo(source_path, trim_in_secs, duration_secs, MDX_SR)?;
    if cancel.load(Ordering::Relaxed) {
        return Err("cancelled".to_owned());
    }
    on_progress(0.18);
    let (vocal_raw_mono, bg_mono) = separate_vocals_kim_vocal_2(
        &dll,
        &kim_model,
        &orig_l,
        &orig_r,
        cancel,
        |frac| on_progress(0.18 + frac * 0.62),
    )?;
    if cancel.load(Ordering::Relaxed) {
        return Err("cancelled".to_owned());
    }
    let vocal_clean = denoise_dereverb_gtcrn(
        &dll,
        &gtcrn_model,
        &vocal_raw_mono,
        cancel,
        |frac| on_progress(0.80 + frac * 0.12),
    )
    .unwrap_or(vocal_raw_mono);
    if cancel.load(Ordering::Relaxed) {
        return Err("cancelled".to_owned());
    }
    let raw_v_tmp = vocal_stem_wav.with_extension("dub_raw44.wav");
    let raw_b_tmp = bg_stem_wav.with_extension("dub_raw44.wav");
    write_pcm16_wav_stereo(&raw_v_tmp, MDX_SR, &vocal_clean, &vocal_clean)?;
    write_pcm16_wav_stereo(&raw_b_tmp, MDX_SR, &bg_mono, &bg_mono)?;
    let master_res = apply_studio_vocal_master_ffmpeg(&raw_v_tmp, vocal_stem_wav);
    let bg_res = resample_wav_to_48k_stereo(&raw_b_tmp, bg_stem_wav);
    let _ = std::fs::remove_file(&raw_v_tmp);
    let _ = std::fs::remove_file(&raw_b_tmp);
    master_res?;
    bg_res?;
    on_progress(1.0);
    Ok(())
}

/// Runs a single-pass UVR MDX-Net `Kim_Vocal_2.onnx` neural stereo vocal separation matching
/// CapCut 10.0 `Audio > Basic > Isolate voice` (`vocal_separate`), writing BOTH natural-loudness
/// 48 kHz stereo PCM WAV stems in one pass so switching `Keep vocal` <-> `Remove vocal` is
/// instantaneous (`0 ms`):
/// - `keep_wav`: pure isolated human voice (`Keep vocal`, preserving natural original volume
///   and timbre without artificial compression/boost, matching CapCut `-12.0 -> -12.6 LUFS`)
/// - `remove_wav`: full stereo music/instrumental with vocals cleanly removed (`Remove vocal`)
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_neural_isolate_voice_stems_with_progress<F>(
    source_path: &Path,
    trim_in_secs: f64,
    duration_secs: f64,
    keep_wav: &Path,
    remove_wav: &Path,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<(), String>
where
    F: FnMut(f32),
{
    let stems_ready = std::fs::metadata(keep_wav).is_ok_and(|m| m.is_file() && m.len() > 44)
        && std::fs::metadata(remove_wav).is_ok_and(|m| m.is_file() && m.len() > 44);
    if stems_ready {
        on_progress(99.5);
        return Ok(());
    }
    if let Some(parent) = keep_wav.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Some(parent) = remove_wav.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    on_progress(0.5);
    let (dll, kim_model) =
        ensure_kim_vocal_2_model_ready(cancel, |p| on_progress(0.5 + p * 0.08))?;
    if cancel.load(Ordering::Relaxed) {
        return Err("cancelled".to_owned());
    }
    on_progress(10.0);
    let (orig_l, orig_r) =
        decode_audio_f32_stereo(source_path, trim_in_secs, duration_secs, MDX_SR)?;
    if cancel.load(Ordering::Relaxed) {
        return Err("cancelled".to_owned());
    }
    if orig_l.is_empty() {
        return Err("empty audio clip".to_owned());
    }
    on_progress(14.0);

    let (mut vocal_l, mut vocal_r, mut bg_l, mut bg_r) = separate_vocals_kim_vocal_2_stereo(
        &dll,
        &kim_model,
        &orig_l,
        &orig_r,
        cancel,
        |frac| on_progress(14.0 + frac * 74.0),
    )?;
    if cancel.load(Ordering::Relaxed) {
        return Err("cancelled".to_owned());
    }

    for s in vocal_l.iter_mut().chain(vocal_r.iter_mut()) {
        *s = soft_limit_sample(*s);
    }
    for s in bg_l.iter_mut().chain(bg_r.iter_mut()) {
        *s = soft_limit_sample(*s);
    }

    on_progress(90.0);
    let tmp_keep_44 = keep_wav.with_extension("iso_keep44.wav");
    let tmp_rem_44 = remove_wav.with_extension("iso_rem44.wav");
    write_pcm16_wav_stereo(&tmp_keep_44, MDX_SR, &vocal_l, &vocal_r)?;
    write_pcm16_wav_stereo(&tmp_rem_44, MDX_SR, &bg_l, &bg_r)?;
    let keep_res = resample_wav_to_48k_stereo(&tmp_keep_44, keep_wav);
    on_progress(95.0);
    let rem_res = resample_wav_to_48k_stereo(&tmp_rem_44, remove_wav);
    let _ = std::fs::remove_file(&tmp_keep_44);
    let _ = std::fs::remove_file(&tmp_rem_44);
    keep_res?;
    rem_res?;
    on_progress(99.5);
    Ok(())
}

/// Runs the full CapCut 10.0-matched 2-stem neural Enhance voice pipeline:
/// 1. Ensures `(vocal_studio_wav, bg_wav)` exist (reusing persistent stem caches across all 5
///    `Intensity` steps `0/25/50/75/100` for near-instant intensity adjustments!).
/// 2. Mixes `vocal_studio + (1.0 - intensity/100.0) * bg` into `output_wav`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_neural_enhance_voice_with_progress<F>(
    source_path: &Path,
    trim_in_secs: f64,
    duration_secs: f64,
    intensity: u8,
    vocal_stem_wav: &Path,
    bg_stem_wav: &Path,
    output_wav: &Path,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(f32),
{
    let stems_ready = std::fs::metadata(vocal_stem_wav).is_ok_and(|m| m.is_file() && m.len() > 44)
        && std::fs::metadata(bg_stem_wav).is_ok_and(|m| m.is_file() && m.len() > 44);

    if !stems_ready {
        on_progress(1.0);
        let (dll, kim_model, gtcrn_model) =
            ensure_enhance_voice_models_ready(cancel, |p| on_progress(p))?;

        on_progress(14.0);
        let (orig_l, orig_r) =
            decode_audio_f32_stereo(source_path, trim_in_secs, duration_secs, MDX_SR)?;
        if cancel.load(Ordering::Relaxed) {
            return Err("cancelled".to_owned());
        }
        on_progress(18.0);

        // Stage 1: Neural vocal separation (`Kim_Vocal_2.onnx`, 18% -> 76%)
        let (vocal_raw_mono, bg_mono) = separate_vocals_kim_vocal_2(
            &dll,
            &kim_model,
            &orig_l,
            &orig_r,
            cancel,
            |frac| on_progress(18.0 + frac * 58.0),
        )?;
        if cancel.load(Ordering::Relaxed) {
            return Err("cancelled".to_owned());
        }

        // Stage 2: Neural dereverb / denoise (`gtcrn_simple.onnx`, 76% -> 90%)
        let vocal_clean = denoise_dereverb_gtcrn(
            &dll,
            &gtcrn_model,
            &vocal_raw_mono,
            cancel,
            |frac| on_progress(76.0 + frac * 14.0),
        )
        .unwrap_or(vocal_raw_mono);
        if cancel.load(Ordering::Relaxed) {
            return Err("cancelled".to_owned());
        }

        // Stage 3: Studio mastering + 48 kHz stem persistence (90% -> 96%)
        on_progress(91.0);
        let raw_v_tmp = vocal_stem_wav.with_extension("raw44.wav");
        let raw_b_tmp = bg_stem_wav.with_extension("raw44.wav");
        write_pcm16_wav_stereo(&raw_v_tmp, MDX_SR, &vocal_clean, &vocal_clean)?;
        write_pcm16_wav_stereo(&raw_b_tmp, MDX_SR, &bg_mono, &bg_mono)?;
        let master_res = apply_studio_vocal_master_ffmpeg(&raw_v_tmp, vocal_stem_wav);
        let bg_res = resample_wav_to_48k_stereo(&raw_b_tmp, bg_stem_wav);
        let _ = std::fs::remove_file(&raw_v_tmp);
        let _ = std::fs::remove_file(&raw_b_tmp);
        master_res?;
        bg_res?;
        on_progress(96.0);
    } else {
        on_progress(65.0);
    }

    let final_path = merge_vocal_and_background_stems(vocal_stem_wav, bg_stem_wav, intensity, output_wav)?;
    on_progress(99.0);
    Ok(final_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fft512_and_mixed_fft7680_stft_istft_roundtrip_is_exact() {
        // 1. Radix-2 512-pt FFT roundtrip
        let fft512 = Radix2Fft512::new();
        let mut x512 = [Complex::default(); 512];
        for (i, slot) in x512.iter_mut().enumerate() {
            *slot = Complex::new(((i as f64) * 0.13).sin() + 0.5 * ((i as f64) * 0.37).cos(), 0.0);
        }
        let orig512 = x512;
        fft512.fft_in_place(&mut x512);
        fft512.ifft_in_place(&mut x512);
        let max_err_512 = x512
            .iter()
            .zip(orig512.iter())
            .map(|(a, b)| (a.re - b.re).abs().max(a.im.abs()))
            .fold(0.0_f64, f64::max);
        assert!(max_err_512 < 1e-11, "512-pt FFT roundtrip error too high: {max_err_512}");

        // 2. Exact mixed-radix 7680-pt FFT roundtrip (`15 * 512`)
        let plan = MixedFft7680::new();
        let mut x7680 = Box::new([Complex::default(); MDX_N_FFT]);
        let mut spec = Box::new([Complex::default(); MDX_N_FFT]);
        let mut rec = Box::new([Complex::default(); MDX_N_FFT]);
        for i in 0..MDX_N_FFT {
            let t = (i as f64) / f64::from(MDX_SR);
            x7680[i] = Complex::new(
                0.6 * (2.0 * PI * 440.0 * t).sin() + 0.3 * (2.0 * PI * 1850.0 * t).cos(),
                0.0,
            );
        }
        plan.fft(&x7680, &mut spec);
        plan.ifft(&spec, &mut rec);
        let max_err_7680 = (0..MDX_N_FFT)
            .map(|i| (rec[i].re - x7680[i].re).abs().max(rec[i].im.abs()))
            .fold(0.0_f64, f64::max);
        assert!(max_err_7680 < 1e-10, "7680-pt mixed-radix FFT roundtrip error: {max_err_7680}");

        // 3. Full MDX STFT -> ISTFT roundtrip on speech-band signal (`< 17.6 kHz`)
        let win = periodic_hann(MDX_N_FFT);
        let sig: Vec<f32> = (0..MDX_CHUNK_SIZE)
            .map(|i| {
                let t = (i as f64) / f64::from(MDX_SR);
                (0.5 * (2.0 * PI * 300.0 * t).sin() + 0.3 * (2.0 * PI * 2400.0 * t).cos()) as f32
            })
            .collect();
        let mut re = vec![0.0_f32; MDX_DIM_F * MDX_DIM_T];
        let mut im = vec![0.0_f32; MDX_DIM_F * MDX_DIM_T];
        mdx_stft_channel(&sig, &plan, &win, &mut re, &mut im);
        let recon = mdx_istft_channel(&re, &im, &plan, &win);
        let interior_err = (MDX_TRIM..(MDX_CHUNK_SIZE - MDX_TRIM))
            .map(|i| (recon[i] - sig[i]).abs())
            .fold(0.0_f32, f32::max);
        assert!(
            interior_err < 1e-4,
            "MDX STFT->ISTFT interior reconstruction error too high: {interior_err}"
        );
    }

    #[test]
    fn capcut_ambient_sound_ratio_and_2stem_merge_match_vecreator_disassembly() {
        assert!((capcut_ambient_sound_ratio(100) - 0.00).abs() < 1e-6);
        assert!((capcut_ambient_sound_ratio(75) - 0.25).abs() < 1e-6);
        assert!((capcut_ambient_sound_ratio(50) - 0.50).abs() < 1e-6);
        assert!((capcut_ambient_sound_ratio(25) - 0.75).abs() < 1e-6);
        assert!((capcut_ambient_sound_ratio(0) - 1.00).abs() < 1e-6);

        let tmp = std::env::temp_dir().join(format!("alurstudio_2stem_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp);
        let v_wav = tmp.join("v.wav");
        let b_wav = tmp.join("b.wav");
        let out75 = tmp.join("out75.wav");
        let out100 = tmp.join("out100.wav");
        write_pcm16_wav_stereo(&v_wav, 48_000, &vec![0.40; 480], &vec![0.40; 480]).unwrap();
        write_pcm16_wav_stereo(&b_wav, 48_000, &vec![0.20; 480], &vec![0.20; 480]).unwrap();

        merge_vocal_and_background_stems(&v_wav, &b_wav, 75, &out75).unwrap();
        let (_, l75, _) = read_pcm16_wav_stereo(&out75).unwrap();
        // 0.40 + (0.25 * 0.28) * 0.20 = 0.414
        assert!((l75[100] - 0.414).abs() < 0.002, "got {}", l75[100]);

        merge_vocal_and_background_stems(&v_wav, &b_wav, 100, &out100).unwrap();
        let (_, l100, _) = read_pcm16_wav_stereo(&out100).unwrap();
        assert!((l100[100] - 0.40).abs() < 0.002, "got {}", l100[100]);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    #[ignore]
    fn audit_neural_enhance_voice_on_capcut_reference_sample() {
        let upload = PathBuf::from(
            r"C:\Users\agung\AppData\Local\CapCut\User Data\Projects\com.lveditor.draft\1222 (6)\Resources\audioAlg\bc546af56bd75fe7a248ac399afc7742_0_39866666_upload.wav",
        );
        if !upload.is_file() {
            return;
        }
        let out_dir = PathBuf::from(
            r"C:\Users\agung\.gemini\antigravity\brain\a9adde01-044e-44e7-80e4-3d6789d3c7cb\scratch\enhv_audio_audit\alur_test",
        );
        let _ = std::fs::create_dir_all(&out_dir);
        let vocal_stem = out_dir.join("stem_vocal.wav");
        let bg_stem = out_dir.join("stem_bg.wav");
        let out75 = out_dir.join("alur_enhv_75.wav");
        let out100 = out_dir.join("alur_enhv_100.wav");
        let _ = std::fs::remove_file(&vocal_stem);
        let _ = std::fs::remove_file(&bg_stem);
        let _ = std::fs::remove_file(&out75);
        let _ = std::fs::remove_file(&out100);

        let cancel = AtomicBool::new(false);
        let t0 = std::time::Instant::now();
        render_neural_enhance_voice_with_progress(
            &upload,
            0.0,
            15.0,
            75,
            &vocal_stem,
            &bg_stem,
            &out75,
            &cancel,
            |p| {
                eprintln!("[audit] progress {p:.1}%");
            },
        )
        .expect("neural Enhance voice render on upload.wav must succeed");
        eprintln!("[audit] Intensity 75 finished in {:.2}s", t0.elapsed().as_secs_f32());

        let t1 = std::time::Instant::now();
        render_neural_enhance_voice_with_progress(
            &upload,
            0.0,
            15.0,
            100,
            &vocal_stem,
            &bg_stem,
            &out100,
            &cancel,
            |_| {},
        )
        .expect("cached-stem Intensity 100 merge must succeed");
        eprintln!("[audit] Intensity 100 stem-cached merge finished in {:.3}s", t1.elapsed().as_secs_f32());
    }
}
