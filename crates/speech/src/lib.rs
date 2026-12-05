//! Offline speech recognition for lyrics scoring (SPEC-019): Whisper through
//! ONNX Runtime (the process-wide environment of `song-analysis`).
//!
//! API: contracts.md §2.10. Model choice and every constant's evidence:
//! docs/testing/speech-model.md. No network I/O; the expected lyrics are never
//! a prompt (that would favour whoever did not sing them).

mod mel;
mod resample;
mod tokenizer;
mod whisper;

pub use resample::{Resampler16k, resample};
pub use whisper::{Recognizer, WindowStats, collapse_segment_loops};

/// A speech model the app accepts. `id` = SHA-256 of the lines `"name:sha256\n"`
/// of its files, sorted by name: any file change gives a new id (and install folder).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnownSpeechModel {
    pub id: &'static str,
    pub name: &'static str,
    /// (local name, HTTPS url, exact size in bytes, SHA-256 lowercase hex).
    pub files: &'static [(&'static str, &'static str, u64, &'static str)],
    pub page_url: &'static str,
    /// License summary in pt-BR (shown to the user).
    pub license: &'static str,
    /// Lyrics languages measured with this model (ISO 639-1).
    pub languages: &'static [&'static str],
}

/// Files of the pinned onnx-community/whisper-base commit.
macro_rules! hf_url {
    ($path:literal) => {
        concat!(
            "https://huggingface.co/onnx-community/whisper-base/resolve/27a07b4b52b3a4c5886134bb4320e93e1a4bbc7c/",
            $path
        )
    };
}

/// whisper-base, quantized encoder + fp32 decoder: 4 min in ~22 s with a
/// separation running alongside (docs/testing/speech-model.md, T-019-01).
const MODELS: &[KnownSpeechModel] = &[KnownSpeechModel {
    id: "e627386cf16b3a06e088be650c030be5b17ba5391250ed5fcbebc018226a8824",
    name: "Whisper base (OpenAI)",
    files: &[
        (
            "encoder_model_quantized.onnx",
            hf_url!("onnx/encoder_model_quantized.onnx"),
            23_201_314,
            "5862993336bf33acd23736071aae2b32261d3b1b2f37780194460d4ef974dd46",
        ),
        (
            "decoder_model_merged.onnx",
            hf_url!("onnx/decoder_model_merged.onnx"),
            208_521_528,
            "514903744bb1b45803ec571af99b31110491c6f77b0a154825866995fb124b73",
        ),
        (
            "config.json",
            hf_url!("config.json"),
            2_243,
            "f4d0608f7d918166da7edb3e188de5ef1bfe70d9802e785d271fd88111e9cf4b",
        ),
        (
            "generation_config.json",
            hf_url!("generation_config.json"),
            3_832,
            "61070cf8de25b1e9256e8e102ded49d8d24a8369ed36ef84fdf21549e68125a0",
        ),
        (
            "vocab.json",
            hf_url!("vocab.json"),
            1_036_584,
            "50d6a919f0a0601d56a04eb583c780d18553aa388254ba3158eb6a00f13e2c1a",
        ),
    ],
    page_url: "https://huggingface.co/onnx-community/whisper-base",
    license: "Modelo Whisper da OpenAI, licença MIT (repositório oficial github.com/openai/whisper), convertido para ONNX pela comunidade onnx-community. Roda só neste computador: nenhum áudio sai daqui.",
    languages: &["pt", "en"],
}];

/// Models the app accepts.
pub fn known_speech_models() -> &'static [KnownSpeechModel] {
    MODELS
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    #[test]
    fn package_id_is_the_hash_of_its_file_list() {
        for m in known_speech_models() {
            let mut files: Vec<_> = m.files.iter().collect();
            files.sort_by_key(|f| f.0);
            let list: String = files.iter().map(|f| format!("{}:{}\n", f.0, f.3)).collect();
            let id: String = Sha256::digest(list.as_bytes())
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            assert_eq!(m.id, id, "{}", m.name);
            for (name, url, bytes, sha) in m.files {
                assert!(url.starts_with("https://") && url.ends_with(name), "{url}");
                assert!(*bytes > 0 && sha.len() == 64, "{name}");
            }
        }
    }

    #[test]
    fn recognizer_can_move_to_a_job_thread() {
        fn send<T: Send>() {}
        send::<Recognizer>();
        send::<SpeechError>();
    }

    #[test]
    fn unknown_model_is_refused_before_touching_the_disk() {
        let fake = KnownSpeechModel {
            id: "x",
            ..known_speech_models()[0]
        };
        let e = Recognizer::load(std::path::Path::new("nowhere"), &fake, 1)
            .err()
            .unwrap();
        assert!(matches!(e, SpeechError::Model(_)), "{e}");
    }
}
