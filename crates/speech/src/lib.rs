//! Offline speech recognition for lyrics scoring (SPEC-019): Whisper through
//! ONNX Runtime (the process-wide environment of `song-analysis`).
//!
//! SPIKE (T-019-01): prototype used to pick the model; the API follows
//! contracts.md §2.10 where it already can. No network I/O, no expected lyrics
//! as prompt (that would favour whoever did not sing them).

mod mel;
mod resample;
mod tokenizer;
mod whisper;

pub use mel::{LogMel, mel_filters};
pub use resample::{Resampler16k, resample};
pub use whisper::{Recognizer, WindowStats, compression_ratio};

/// Recognized text, ms from the start of the buffer.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub start_ms: u32,
    pub end_ms: u32,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Transcript {
    /// ISO code used or detected ("pt", "en").
    pub language: String,
    pub segments: Vec<Segment>,
}

#[derive(Debug, thiserror::Error)]
pub enum SpeechError {
    #[error("Modelo de reconhecimento de fala: {0}")]
    Model(String),
    #[error("{0}")]
    Input(String),
    #[error("Reconhecimento cancelado.")]
    Cancelled,
}

/// Mono audio at 44.1/48 kHz (any rate) → 16 kHz, Whisper's rate, in one go
/// (streaming: [`Resampler16k`]).
pub fn resample_to_16k(samples: &[f32], sample_rate: u32) -> Vec<f32> {
    resample(samples, sample_rate, mel::SAMPLE_RATE)
}
