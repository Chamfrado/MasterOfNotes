//! Microphone capture and voice analysis (pitch, VAD, level). Owner: Agent 2. Spec: SPEC-004.
//!
//! Analysis parameters (SPEC-004 R3–R5): mono input, window ≈ 42.7 ms
//! (2048 samples @ 48 kHz, proportional at other rates), hop 10 ms, YIN with
//! threshold 0.15 + parabolic interpolation, 70–1100 Hz. Volume never changes
//! pitch or confidence; it only matters through the noise gate.

mod calibration;
mod capture;
mod gate;
mod latency;
mod yin;

pub use calibration::{CalibrationIssue, NoiseCalibration, calibrate_noise, check_voice};
pub use capture::{Capture, InputDevice, analyze_packets, list_input_devices};
pub use gate::{GATE_HOLD_MS, NoiseGate};
pub use latency::{LatencyResult, detect_onsets, latency_from};

use serde::{Deserialize, Serialize};

pub const YIN_THRESHOLD: f32 = 0.15;
pub const MIN_F0_HZ: f32 = 70.0;
pub const MAX_F0_HZ: f32 = 1100.0;
/// Frames below this YIN confidence report `f0_hz = None`.
pub const MIN_CONFIDENCE: f32 = 0.6;
/// |sample| at or above this marks the frame as clipped.
pub const CLIP_LEVEL: f32 = 0.99;
/// Floor reported for digital silence.
pub const SILENCE_DBFS: f32 = -120.0;

#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    #[error("erro no dispositivo de áudio: {0}")]
    Device(String),
}

/// Analysis window length in samples (2048 @ 48 kHz).
pub fn window_len(sample_rate: u32) -> usize {
    ((2048 * sample_rate as u64 + 24_000) / 48_000) as usize
}

/// Hop length in samples (10 ms).
pub fn hop_len(sample_rate: u32) -> usize {
    ((sample_rate as u64 + 50) / 100) as usize
}

/// One analysis frame per hop (10 ms). Volume does NOT influence pitch/confidence.
/// The frame covers samples `[sample_index, sample_index + window_len)`; its
/// time centre is `sample_index + window_len / 2`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisFrame {
    /// Index of the frame's first sample in the stream (monotonic).
    pub sample_index: u64,
    pub sample_rate: u32,
    /// `None` = no detectable pitch (silence, noise, fricative).
    pub f0_hz: Option<f32>,
    /// 0..1 (YIN: 1 − aperiodicity).
    pub confidence: f32,
    pub rms_dbfs: f32,
    /// VAD: above the noise gate AND with reliable pitch.
    pub voiced: bool,
    /// Some |sample| ≥ 0.99 within this frame's hop.
    pub clipped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureConfig {
    /// From noise calibration.
    pub noise_floor_dbfs: f32,
    pub gate_margin_db: f32,
}

impl Default for CaptureConfig {
    /// Uncalibrated default: a quiet room (−60 dBFS) with the 10 dB margin of SPEC-004 R4.
    fn default() -> Self {
        Self {
            noise_floor_dbfs: -60.0,
            gate_margin_db: 10.0,
        }
    }
}

/// Streaming analyzer: feed mono samples in any chunk size, get one frame per hop.
/// Shared by [`analyze_buffer`] and the live capture so both run the same code.
pub(crate) struct Analyzer {
    sample_rate: u32,
    cfg: CaptureConfig,
    window: usize,
    hop: usize,
    buf: Vec<f32>,
    buf_start: u64,
    yin: yin::Yin,
}

impl Analyzer {
    pub(crate) fn new(sample_rate: u32, cfg: CaptureConfig) -> Self {
        let window = window_len(sample_rate);
        Self {
            sample_rate,
            cfg,
            window,
            hop: hop_len(sample_rate),
            buf: Vec::with_capacity(window * 4),
            buf_start: 0,
            yin: yin::Yin::new(sample_rate),
        }
    }

    /// The next sample pushed is stream sample `first`. After a gap (audio the driver lost,
    /// T-022-31) the partial window is dropped: no frame spans missing audio.
    pub(crate) fn resume_at(&mut self, first: u64) {
        if first != self.buf_start + self.buf.len() as u64 {
            self.buf.clear();
            self.buf_start = first;
        }
    }

    pub(crate) fn push(&mut self, samples: &[f32], mut on_frame: impl FnMut(AnalysisFrame)) {
        self.buf.extend_from_slice(samples);
        let mut pos = 0;
        while pos + self.window <= self.buf.len() {
            let frame = self.analyze(pos);
            on_frame(frame);
            pos += self.hop;
        }
        self.buf.drain(..pos);
        self.buf_start += pos as u64;
    }

    fn analyze(&mut self, pos: usize) -> AnalysisFrame {
        let w = &self.buf[pos..pos + self.window];
        let rms_dbfs = latency::level_dbfs(w).max(SILENCE_DBFS);
        let clipped = w[..self.hop].iter().any(|s| s.abs() >= CLIP_LEVEL);
        let (f0_hz, confidence) = self.yin.detect(w);
        let above_gate = rms_dbfs >= self.cfg.noise_floor_dbfs + self.cfg.gate_margin_db;
        AnalysisFrame {
            sample_index: self.buf_start + pos as u64,
            sample_rate: self.sample_rate,
            f0_hz,
            confidence,
            rms_dbfs,
            voiced: above_gate && f0_hz.is_some(),
            clipped,
        }
    }
}

/// Pure offline analysis of a mono buffer (same code path as the live capture).
pub fn analyze_buffer(
    samples: &[f32],
    sample_rate: u32,
    cfg: &CaptureConfig,
) -> Vec<AnalysisFrame> {
    let mut frames = Vec::with_capacity(samples.len() / hop_len(sample_rate).max(1) + 1);
    Analyzer::new(sample_rate, *cfg).push(samples, |f| frames.push(f));
    frames
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    /// Counts allocations of the current thread only (tests run in parallel).
    struct Counting;
    thread_local! {
        static ALLOCS: Cell<u64> = const { Cell::new(0) };
    }
    // SAFETY: forwards to the system allocator; only bumps a thread-local counter.
    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            ALLOCS.with(|c| c.set(c.get() + 1));
            unsafe { System.alloc(l) }
        }
        unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
            ALLOCS.with(|c| c.set(c.get() + 1));
            unsafe { System.realloc(p, l, n) }
        }
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
            unsafe { System.dealloc(p, l) }
        }
    }
    #[global_allocator]
    static COUNTING: Counting = Counting;

    #[test]
    fn live_analysis_does_not_allocate_per_frame() {
        // Law 08: voice with harmonics and vibrato, a gap, noise, clipping and silence, in
        // callback-sized blocks; after the first second nothing allocates.
        let sr = 48_000;
        let mut seed = 1u32;
        let x: Vec<f32> = (0..11 * sr)
            .map(|i| {
                let t = i as f32 / sr as f32;
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let noise = (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5;
                let f = 220.0 * (1.0 + 0.01 * (6.0 * std::f32::consts::TAU * t).sin());
                let voice = (1..6)
                    .map(|k| (std::f32::consts::TAU * f * k as f32 * t).sin() / k as f32)
                    .sum::<f32>();
                match (t as u32) % 4 {
                    0 => 0.3 * voice,
                    1 => 0.2 * noise,
                    2 => (2.0 * voice).clamp(-1.0, 1.0),
                    _ => 0.0,
                }
            })
            .collect();
        let mut a = Analyzer::new(sr as u32, CaptureConfig::default());
        let (mut frames, mut first) = (0u64, 0u64);
        let mut feed = |samples: &[f32], first: &mut u64| {
            for block in samples.chunks(480) {
                a.resume_at(*first);
                a.push(block, |_| frames += 1);
                *first += block.len() as u64;
            }
        };
        feed(&x[..sr], &mut first);
        first += 1200; // a 25 ms hole (T-022-31) inside the measured stretch
        let before = ALLOCS.with(Cell::get);
        feed(&x[sr..], &mut first);
        let allocs = ALLOCS.with(Cell::get) - before;
        assert!(frames > 1000);
        assert_eq!(allocs, 0, "{allocs} allocations over {frames} frames");
    }

    #[test]
    fn streaming_in_odd_chunks_matches_one_shot() {
        let s: Vec<f32> = (0..48_000)
            .map(|i| (i as f32 * 0.037).sin() * 0.3)
            .collect();
        let whole = analyze_buffer(&s, 48_000, &CaptureConfig::default());
        let mut chunked = Vec::new();
        let mut a = Analyzer::new(48_000, CaptureConfig::default());
        for c in s.chunks(333) {
            a.push(c, |f| chunked.push(f));
        }
        assert_eq!(whole, chunked);
    }

    #[test]
    fn no_frame_spans_a_gap_and_numbering_continues_after_it() {
        let tone =
            |n: usize| -> Vec<f32> { (0..n).map(|i| (i as f32 * 0.037).sin() * 0.3).collect() };
        let mut a = Analyzer::new(48_000, CaptureConfig::default());
        let mut frames = Vec::new();
        a.resume_at(0);
        a.push(&tone(10_000), |f| frames.push(f));
        let (gap_from, gap_to) = (10_000u64, 11_200u64); // 25 ms lost by the driver
        a.resume_at(gap_to);
        a.push(&tone(10_000), |f| frames.push(f));
        let w = window_len(48_000) as u64;
        assert!(
            frames
                .iter()
                .all(|f| f.sample_index + w <= gap_from || f.sample_index >= gap_to),
            "a frame covers the gap"
        );
        let after: Vec<u64> = frames
            .iter()
            .map(|f| f.sample_index)
            .filter(|&i| i >= gap_to)
            .collect();
        assert_eq!(after.first(), Some(&gap_to));
        assert!(
            after
                .windows(2)
                .all(|p| p[1] - p[0] == hop_len(48_000) as u64)
        );
    }
}
