use std::io::Read;
use std::path::Path;
use std::process::Stdio;

use media::hidden_command;

pub const WAVEFORM_FRAMES_PER_PEAK: usize = 21;
pub const MAX_WAVEFORM_PEAKS: usize = 262_144;

/// Streaming peak accumulator matching CapCut `.waveDataV2` (`max(|L|, |R|) / 32768.0` per
/// `21` stereo `s16le` frames at `44.1 kHz` = `2,100 Hz`, verified `MAE = 0.00000`).
pub struct WaveformPeakFolder {
    peaks: Vec<f32>,
    tail: [u8; 4],
    tail_len: usize,
    frames_in_bucket: usize,
    bucket_peak: f32,
}

impl WaveformPeakFolder {
    pub fn new() -> Self {
        Self {
            peaks: Vec::with_capacity(44_100),
            tail: [0u8; 4],
            tail_len: 0,
            frames_in_bucket: 0,
            bucket_peak: 0.0,
        }
    }

    #[inline]
    fn push_frame(&mut self, frame: [u8; 4]) {
        let l = i16::from_le_bytes([frame[0], frame[1]]) as f32;
        let r = i16::from_le_bytes([frame[2], frame[3]]) as f32;
        let mag = (l.abs().max(r.abs()) / 32768.0).min(1.0);
        if mag > self.bucket_peak {
            self.bucket_peak = mag;
        }
        self.frames_in_bucket += 1;
        if self.frames_in_bucket >= WAVEFORM_FRAMES_PER_PEAK {
            self.peaks.push(self.bucket_peak);
            self.frames_in_bucket = 0;
            self.bucket_peak = 0.0;
        }
    }

    pub fn push_bytes(&mut self, mut chunk: &[u8]) {
        if self.tail_len > 0 {
            let need = 4 - self.tail_len;
            let take = need.min(chunk.len());
            self.tail[self.tail_len..self.tail_len + take].copy_from_slice(&chunk[..take]);
            self.tail_len += take;
            chunk = &chunk[take..];
            if self.tail_len == 4 {
                let frame = self.tail;
                self.tail_len = 0;
                self.push_frame(frame);
            }
        }
        let mut iter = chunk.chunks_exact(4);
        for f in &mut iter {
            self.push_frame([f[0], f[1], f[2], f[3]]);
        }
        let rem = iter.remainder();
        if !rem.is_empty() {
            self.tail[..rem.len()].copy_from_slice(rem);
            self.tail_len = rem.len();
        }
    }

    pub fn finish(mut self, max_peaks: usize) -> Vec<f32> {
        if self.frames_in_bucket > 0 {
            self.peaks.push(self.bucket_peak);
        }
        let limit = max_peaks.max(1);
        while self.peaks.len() > limit {
            let mut next = Vec::with_capacity(self.peaks.len().div_ceil(2));
            for pair in self.peaks.chunks(2) {
                next.push(if pair.len() == 2 {
                    pair[0].max(pair[1])
                } else {
                    pair[0]
                });
            }
            self.peaks = next;
        }
        self.peaks
    }
}

/// Streams native `44.1 kHz` stereo PCM from `ffmpeg` and folds every `21` frames (`2,100 Hz`)
/// into true full-scale `max(|L|, |R|) / 32768.0` peaks matching CapCut `.waveDataV2` (`V3_jianyingpro`).
pub fn extract_audio_waveform_peaks(path: &Path) -> Vec<f32> {
    let Ok(mut child) = hidden_command("ffmpeg")
        .args(["-nostdin", "-v", "error", "-i"])
        .arg(path)
        .args(["-vn", "-sn", "-dn", "-ac", "2", "-ar", "44100", "-f", "s16le", "pipe:1"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return Vec::new();
    };
    let Some(mut stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return Vec::new();
    };
    let mut folder = WaveformPeakFolder::new();
    let mut buf = vec![0u8; 65_536];
    loop {
        match stdout.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => folder.push_bytes(&buf[..n]),
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Vec::new();
            }
        }
    }
    let ok = child.wait().map(|s| s.success()).unwrap_or(false);
    if !ok {
        return Vec::new();
    }
    folder.finish(MAX_WAVEFORM_PEAKS)
}


