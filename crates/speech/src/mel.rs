//! Whisper's log-mel spectrogram (openai/whisper `audio.py`): 16 kHz, n_fft 400,
//! hop 160, periodic Hann, centred STFT with reflect padding, |X|², last frame
//! dropped, 80 Slaney mel bands (librosa `filters.mel`, Slaney norm), log10 with
//! a 1e-10 floor, clipped to max − 8, then (x + 4) / 4.

use rustfft::FftPlanner;
use rustfft::num_complex::Complex32;

pub const SAMPLE_RATE: u32 = 16_000;
pub const N_FFT: usize = 400;
pub const HOP: usize = 160;
pub const N_MELS: usize = 80;
/// Frames in one 30 s window.
pub const N_FRAMES: usize = 3000;
/// Samples in one 30 s window.
pub const N_SAMPLES: usize = N_FRAMES * HOP;

/// Log-mel of `audio` (16 kHz mono) followed by 30 s of silence, as
/// `whisper.transcribe` computes it. Layout `[N_MELS][frames]`; `frames` =
/// `audio.len() / HOP + N_FRAMES`.
pub(crate) struct LogMel {
    pub data: Vec<f32>,
    pub frames: usize,
}

impl LogMel {
    pub fn new(audio: &[f32]) -> Self {
        let mut x = audio.to_vec();
        x.resize(audio.len() + N_SAMPLES, 0.0);
        let frames = x.len() / HOP;
        let filters = mel_filters();
        let window: Vec<f32> = (0..N_FFT)
            .map(|i| (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / N_FFT as f64).cos()) as f32)
            .collect();
        let fft = FftPlanner::<f32>::new().plan_fft_forward(N_FFT);
        let bins = N_FFT / 2 + 1;
        let half = (N_FFT / 2) as isize;
        let last = x.len() as isize - 1;
        let reflect = |i: isize| -> f32 {
            let j = if i < 0 {
                -i
            } else if i > last {
                2 * last - i
            } else {
                i
            };
            x[j as usize]
        };
        let mut data = vec![0.0f32; N_MELS * frames];
        let mut buf = vec![Complex32::default(); N_FFT];
        let mut power = vec![0.0f32; bins];
        for t in 0..frames {
            let start = (t * HOP) as isize - half;
            for (k, b) in buf.iter_mut().enumerate() {
                *b = Complex32::new(reflect(start + k as isize) * window[k], 0.0);
            }
            fft.process(&mut buf);
            for (p, b) in power.iter_mut().zip(&buf) {
                *p = b.norm_sqr();
            }
            for m in 0..N_MELS {
                let row = &filters[m * bins..(m + 1) * bins];
                let e: f32 = row.iter().zip(&power).map(|(w, p)| w * p).sum();
                data[m * frames + t] = e.max(1e-10).log10();
            }
        }
        let max = data.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        for v in &mut data {
            *v = (v.max(max - 8.0) + 4.0) / 4.0;
        }
        Self { data, frames }
    }

    /// The 30 s window starting at frame `seek`, zero-padded (in log-mel units, as
    /// `pad_or_trim` does) past the end. Layout `[N_MELS][N_FRAMES]`.
    pub fn window(&self, seek: usize) -> Vec<f32> {
        let mut out = vec![0.0f32; N_MELS * N_FRAMES];
        let n = N_FRAMES.min(self.frames.saturating_sub(seek));
        for m in 0..N_MELS {
            let src = m * self.frames + seek;
            out[m * N_FRAMES..m * N_FRAMES + n].copy_from_slice(&self.data[src..src + n]);
        }
        out
    }
}

/// librosa `filters.mel(sr=16000, n_fft=400, n_mels=80)` (Slaney scale and
/// norm): what whisper's `mel_filters.npz` holds. Layout `[N_MELS][201]`.
pub(crate) fn mel_filters() -> Vec<f32> {
    fn hz_to_mel(f: f64) -> f64 {
        let (f_sp, min_log_hz) = (200.0 / 3.0, 1000.0);
        let logstep = 6.4f64.ln() / 27.0;
        if f >= min_log_hz {
            min_log_hz / f_sp + (f / min_log_hz).ln() / logstep
        } else {
            f / f_sp
        }
    }
    fn mel_to_hz(m: f64) -> f64 {
        let (f_sp, min_log_hz) = (200.0 / 3.0, 1000.0);
        let min_log_mel = min_log_hz / f_sp;
        let logstep = 6.4f64.ln() / 27.0;
        if m >= min_log_mel {
            min_log_hz * (logstep * (m - min_log_mel)).exp()
        } else {
            f_sp * m
        }
    }
    let bins = N_FFT / 2 + 1;
    let nyquist = SAMPLE_RATE as f64 / 2.0;
    let top = hz_to_mel(nyquist);
    let pts: Vec<f64> = (0..N_MELS + 2)
        .map(|i| mel_to_hz(top * i as f64 / (N_MELS + 1) as f64))
        .collect();
    let mut w = vec![0.0f32; N_MELS * bins];
    for m in 0..N_MELS {
        let enorm = 2.0 / (pts[m + 2] - pts[m]);
        for k in 0..bins {
            let f = k as f64 * SAMPLE_RATE as f64 / N_FFT as f64;
            let lower = (f - pts[m]) / (pts[m + 1] - pts[m]);
            let upper = (pts[m + 2] - f) / (pts[m + 2] - pts[m + 1]);
            w[m * bins + k] = (lower.min(upper).max(0.0) * enorm) as f32;
        }
    }
    w
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_match_whisper_mel_filters_npz() {
        // Reference: openai/whisper whisper/assets/mel_filters.npz, array "mel_80"
        // (librosa 0.8 output), read with Python's zipfile + the .npy header.
        let w = mel_filters();
        let at = |m: usize, k: usize| w[m * 201 + k];
        for (m, k, want) in REFERENCE {
            assert!(
                (at(m, k) as f64 - want).abs() < 1e-6 * want.abs().max(1.0),
                "mel_80[{m}][{k}] = {} (want {want})",
                at(m, k)
            );
        }
        let total: f64 = w.iter().map(|v| *v as f64).sum();
        assert!((total - REFERENCE_SUM).abs() < 1e-4, "{total}");
    }

    /// (band, bin, value) samples of `mel_80` and the sum of all its entries.
    const REFERENCE: [(usize, usize, f64); 17] = [
        (0, 1, 0.02486259490251541),
        (0, 2, 0.0),
        (1, 3, 0.0),
        (10, 12, 0.0),
        (39, 52, 0.0),
        (40, 54, 0.0),
        (79, 200, 0.0),
        (79, 190, 0.0022320549469441175),
        (60, 100, 0.0),
        (57, 84, 0.004671447444707155),
        (38, 39, 0.006986402906477451),
        (62, 103, 0.0018387088784947991),
        (75, 169, 0.0015377833042293787),
        (12, 13, 0.0009727313299663365),
        (20, 19, 0.010972199961543083),
        (70, 139, 0.002288057701662183),
        (25, 25, 0.004040425643324852),
    ];
    const REFERENCE_SUM: f64 = 1.999024092387117;

    #[test]
    fn log_mel_matches_whisper_reference_values() {
        // Reference: an independent stdlib-Python port of whisper.audio.log_mel_spectrogram
        // (explicit DFT, the npz filters) on the same 0.5 s chirp, padding included.
        let audio: Vec<f32> = (0..8000)
            .map(|i| {
                let t = i as f64 / 16_000.0;
                (0.3 * (std::f64::consts::TAU * (200.0 * t + 3000.0 * t * t)).sin()) as f32
            })
            .collect();
        let mel = LogMel::new(&audio);
        assert_eq!(mel.frames, 50 + N_FRAMES);
        for (m, t, want) in LOG_MEL_REFERENCE {
            let got = mel.data[m * mel.frames + t];
            assert!(
                (got - want).abs() < 2e-4,
                "[{m}][{t}] = {got} (want {want})"
            );
        }
    }

    const LOG_MEL_REFERENCE: [(usize, usize, f32); 12] = [
        (0, 0, 1.052066),
        (5, 3, 0.502727),
        (20, 10, 1.280644),
        (40, 25, 1.271039),
        (60, 40, -0.679876),
        (79, 49, -0.390938),
        (30, 50, 0.291776),
        (10, 51, -0.249595),
        (50, 52, -0.679876),
        (0, 2000, -0.679876),
        (15, 30, -0.679876),
        (35, 45, -0.679876),
    ];
}
