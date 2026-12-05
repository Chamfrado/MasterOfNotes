//! Whisper (encoder + merged decoder with KV cache, onnx-community export):
//! greedy decoding with timestamp tokens, 30 s windows, OpenAI's sequential
//! long-form loop, without conditioning on previous text (no prompt of any kind).

use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use ort::session::{Session, SessionInputValue};
use ort::value::{DynValue, Tensor};

use crate::mel::{HOP, LogMel, N_FRAMES, N_MELS, SAMPLE_RATE};
use crate::tokenizer::Vocab;
use crate::{KnownSpeechModel, Segment, SpeechError, Transcript};

const EOT: u32 = 50_257;
const SOT: u32 = 50_258;
const TRANSCRIBE: u32 = 50_359;
const NO_SPEECH: u32 = 50_362;
const NO_TIMESTAMPS: u32 = 50_363;
const TS_BEGIN: u32 = 50_364;
/// Initial timestamp at most 1 s into the window (`max_initial_timestamp`).
const MAX_INITIAL_TS: u32 = 50;
/// Sampled tokens per window (`n_text_ctx / 2`).
const SAMPLE_LEN: usize = 224;
/// Mel frames per timestamp step (0.02 s).
const INPUT_STRIDE: usize = 2;
/// OpenAI's silence gate: a window is silence when both hold.
const NO_SPEECH_THRESHOLD: f32 = 0.6;
const LOGPROB_THRESHOLD: f32 = -1.0;
/// Repetition gates (docs/testing/speech-model.md). OpenAI's 2.4 dropped
/// correct choruses (2.52); decoder loops ("la la la…", "Oooo…") measured 9–32.
const COMPRESSION_THRESHOLD: f32 = 4.0;
/// A unit of 1–4 words repeated back to back this many times is a decoder loop
/// ("Lá, lá, lá, lá, lá, lá", "and with you and with you…"); a sung line repeated
/// as a chorus is longer than 4 words.
const LOOP_MAX_WORDS: usize = 4;
const LOOP_REPEATS: usize = 5;

/// One decoded 30 s window, kept or not (spike diagnostics).
#[derive(Debug, Clone)]
pub struct WindowStats {
    pub start_ms: u32,
    pub text: String,
    pub no_speech_prob: f32,
    pub avg_logprob: f32,
    pub compression_ratio: f32,
    pub kept: bool,
    pub tokens: usize,
    pub encode_ms: u32,
    pub decode_ms: u32,
}

pub struct Recognizer {
    encoder: Session,
    decoder: Session,
    vocab: Vocab,
    langs: Vec<(String, u32)>,
    suppress: Vec<u32>,
    layers: usize,
    heads: usize,
    head_dim: usize,
}

fn model_err(e: impl std::fmt::Display) -> SpeechError {
    SpeechError::Model(format!("não foi possível usar o modelo de fala ({e})."))
}

fn session(path: &Path, intra_threads: usize) -> Result<Session, SpeechError> {
    let env = song_analysis::onnx_environment().map_err(|e| SpeechError::Model(e.to_string()))?;
    Session::builder(env)
        .map_err(model_err)?
        .with_memory_pattern(false)
        .map_err(model_err)?
        .with_intra_threads(intra_threads)
        .map_err(model_err)?
        .with_intra_op_spinning(false)
        .map_err(model_err)?
        .with_execution_providers([ort::ep::CPU::default().with_arena_allocator(false).build()])
        .map_err(model_err)?
        .commit_from_file(path)
        .map_err(model_err)
}

fn json(path: &Path) -> Result<serde_json::Value, SpeechError> {
    let text = std::fs::read_to_string(path).map_err(model_err)?;
    serde_json::from_str(&text).map_err(model_err)
}

impl Recognizer {
    /// Loads an installed model: `dir` holds `model.files` (checked against their
    /// SHA-256 at install, not here). `intra_threads`: ONNX intra-op threads
    /// (`prepare::intra_threads()`); idle workers sleep (no spinning).
    pub fn load(
        dir: &Path,
        model: &KnownSpeechModel,
        intra_threads: usize,
    ) -> Result<Self, SpeechError> {
        if !crate::known_speech_models()
            .iter()
            .any(|k| k.id == model.id)
        {
            return Err(SpeechError::Model(format!(
                "\"{}\" não é um modelo conhecido.",
                model.name
            )));
        }
        let file = |prefix: &str| {
            model
                .files
                .iter()
                .find(|f| f.0.starts_with(prefix) && f.0.ends_with(".onnx"))
                .map(|f| dir.join(f.0))
                .ok_or_else(|| model_err(format!("o pacote não tem {prefix}")))
        };
        Self::load_files(&file("encoder")?, &file("decoder")?, dir, intra_threads)
    }

    /// Loads an encoder and a merged decoder (measurement harness: any export); `config_dir` holds `config.json`,
    /// `generation_config.json` and `vocab.json` of the same export.
    pub fn load_files(
        encoder: &Path,
        decoder: &Path,
        config_dir: &Path,
        intra_threads: usize,
    ) -> Result<Self, SpeechError> {
        let config = json(&config_dir.join("config.json"))?;
        let generation = json(&config_dir.join("generation_config.json"))?;
        let num = |k: &str| {
            config[k]
                .as_u64()
                .map(|v| v as usize)
                .ok_or_else(|| model_err(format!("config.json sem {k}")))
        };
        let (layers, heads, d_model) = (
            num("decoder_layers")?,
            num("decoder_attention_heads")?,
            num("d_model")?,
        );
        let ids = |v: &serde_json::Value| -> Vec<u32> {
            v.as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_u64().map(|x| x as u32))
                        .collect()
                })
                .unwrap_or_default()
        };
        let mut suppress = ids(&generation["suppress_tokens"]);
        suppress.push(NO_TIMESTAMPS);
        let langs = generation["lang_to_id"]
            .as_object()
            .map(|o| {
                o.iter()
                    .filter_map(|(k, v)| {
                        Some((
                            k.trim_start_matches("<|").trim_end_matches("|>").to_owned(),
                            v.as_u64()? as u32,
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let decoder = session(decoder, intra_threads)?;
        let want = format!("past_key_values.{}.encoder.value", layers.saturating_sub(1));
        if !decoder.inputs().iter().any(|i| i.name() == want)
            || !decoder
                .inputs()
                .iter()
                .any(|i| i.name() == "use_cache_branch")
        {
            return Err(model_err(
                "o decodificador não é um export 'merged' com cache KV",
            ));
        }
        Ok(Self {
            encoder: session(encoder, intra_threads)?,
            decoder,
            vocab: Vocab::load(&config_dir.join("vocab.json"))?,
            langs,
            suppress,
            layers,
            heads,
            head_dim: d_model / heads,
        })
    }

    /// Transcribes 16 kHz mono audio. `language`: ISO code ("pt", "en"), or
    /// None to detect it on the first window.
    pub fn transcribe(
        &mut self,
        pcm16k: &[f32],
        language: Option<&str>,
        progress: &mut dyn FnMut(f32),
        cancel: &AtomicBool,
    ) -> Result<Transcript, SpeechError> {
        self.transcribe_detailed(pcm16k, language, progress, cancel)
            .map(|(t, _)| t)
    }

    /// [`Recognizer::transcribe`] plus every window's statistics (spike).
    pub fn transcribe_detailed(
        &mut self,
        pcm16k: &[f32],
        language: Option<&str>,
        progress: &mut dyn FnMut(f32),
        cancel: &AtomicBool,
    ) -> Result<(Transcript, Vec<WindowStats>), SpeechError> {
        let mel = LogMel::new(pcm16k);
        let content = pcm16k.len() / HOP;
        let mut lang = match language {
            Some(code) => Some(self.lang_token(code)?),
            None => None,
        };
        let mut segments = Vec::new();
        let mut stats = Vec::new();
        let mut seek = 0;
        progress(0.0);
        while seek < content {
            if cancel.load(Ordering::Relaxed) {
                return Err(SpeechError::Cancelled);
            }
            let window_frames = N_FRAMES.min(content - seek);
            let t0 = std::time::Instant::now();
            let enc = self.encode(&mel.window(seek))?;
            let encode_ms = t0.elapsed().as_millis() as u32;
            let t0 = std::time::Instant::now();
            let lang_tok = match lang {
                Some(t) => t,
                None => *lang.insert(self.detect_language(&enc)?),
            };
            let (tokens, no_speech_prob, avg_logprob) = self.decode(&enc, lang_tok, cancel)?;
            let decode_ms = t0.elapsed().as_millis() as u32;
            let text = self.vocab.decode(&tokens);
            let compression_ratio = compression_ratio(&text);
            let silent = no_speech_prob > NO_SPEECH_THRESHOLD && avg_logprob < LOGPROB_THRESHOLD;
            let kept = !silent && compression_ratio <= COMPRESSION_THRESHOLD;
            let base_ms = (seek * 10) as u32;
            stats.push(WindowStats {
                start_ms: base_ms,
                text: text.clone(),
                no_speech_prob,
                avg_logprob,
                compression_ratio,
                kept,
                tokens: tokens.len(),
                encode_ms,
                decode_ms,
            });

            let is_ts = |t: u32| t >= TS_BEGIN;
            let ts_ms = |t: u32| base_ms + (t - TS_BEGIN) * 20;
            let single_ending = tokens.len() >= 2
                && is_ts(tokens[tokens.len() - 1])
                && !is_ts(tokens[tokens.len() - 2]);
            let cuts: Vec<usize> = (1..tokens.len())
                .filter(|&i| is_ts(tokens[i - 1]) && is_ts(tokens[i]))
                .collect();
            let mut advance = window_frames;
            if !cuts.is_empty() {
                let mut bounds = cuts.clone();
                if single_ending {
                    bounds.push(tokens.len());
                }
                let mut last = 0;
                for &end in &bounds {
                    let part = &tokens[last..end];
                    if kept && part.len() >= 2 && !is_loop(&self.vocab.decode(part)) {
                        push(
                            &mut segments,
                            ts_ms(part[0]),
                            ts_ms(part[part.len() - 1]),
                            self.vocab.decode(part),
                        );
                    }
                    last = end;
                }
                if !single_ending {
                    advance = (tokens[last - 1] - TS_BEGIN) as usize * INPUT_STRIDE;
                }
            } else if kept && !is_loop(&text) {
                let tss: Vec<u32> = tokens.iter().copied().filter(|&t| is_ts(t)).collect();
                let end = match tss.last() {
                    Some(&t) if t > TS_BEGIN => ts_ms(t),
                    _ => base_ms + (window_frames * 10) as u32,
                };
                push(&mut segments, base_ms, end, text);
            }
            // A window must always move forward (a "<|0.00|><|0.00|>" pair would stall it).
            seek += advance.max(1).min(window_frames.max(1));
            progress(seek.min(content) as f32 / content as f32);
        }
        let language = lang
            .and_then(|t| self.langs.iter().find(|(_, id)| *id == t))
            .map(|(c, _)| c.clone())
            .unwrap_or_default();
        Ok((Transcript { language, segments }, stats))
    }

    fn lang_token(&self, code: &str) -> Result<u32, SpeechError> {
        self.langs
            .iter()
            .find(|(c, _)| c == code)
            .map(|(_, t)| *t)
            .ok_or_else(|| SpeechError::Input(format!("Idioma não suportado: \"{code}\".")))
    }

    fn encode(&mut self, window: &[f32]) -> Result<DynValue, SpeechError> {
        let x =
            Tensor::from_array(([1usize, N_MELS, N_FRAMES], window.to_vec())).map_err(model_err)?;
        let mut out = self
            .encoder
            .run(ort::inputs!["input_features" => x])
            .map_err(model_err)?;
        out.remove("last_hidden_state")
            .ok_or_else(|| model_err("o encoder não devolveu last_hidden_state"))
    }

    /// One decoder pass. `past` = None: first pass (computes the cross-attention cache).
    /// Returns logits (all positions) and the new self- and cross-attention caches.
    #[allow(clippy::type_complexity)]
    fn step(
        &mut self,
        enc: &DynValue,
        ids: &[u32],
        past: Option<(Vec<DynValue>, &[DynValue])>,
    ) -> Result<(Vec<f32>, Vec<DynValue>, Vec<DynValue>), SpeechError> {
        let ids_t = Tensor::from_array((
            [1usize, ids.len()],
            ids.iter().map(|&i| i as i64).collect::<Vec<_>>(),
        ))
        .map_err(model_err)?;
        let mut inputs: Vec<(String, SessionInputValue)> = vec![
            ("input_ids".into(), ids_t.into()),
            ("encoder_hidden_states".into(), enc.into()),
            (
                "use_cache_branch".into(),
                Tensor::from_array(([1usize], vec![past.is_some()]))
                    .map_err(model_err)?
                    .into(),
            ),
        ];
        let empty = |n: usize| {
            Tensor::<f32>::from_array(([1usize, self.heads, n, self.head_dim], Vec::new()))
        };
        match past {
            Some((dec, cross)) => {
                for (i, d) in dec.into_iter().enumerate() {
                    let kind = if i % 2 == 0 { "key" } else { "value" };
                    inputs.push((
                        format!("past_key_values.{}.decoder.{kind}", i / 2),
                        d.into(),
                    ));
                }
                for (i, c) in cross.iter().enumerate() {
                    let kind = if i % 2 == 0 { "key" } else { "value" };
                    inputs.push((
                        format!("past_key_values.{}.encoder.{kind}", i / 2),
                        c.into(),
                    ));
                }
            }
            None => {
                for layer in 0..self.layers {
                    for kind in ["key", "value"] {
                        inputs.push((
                            format!("past_key_values.{layer}.decoder.{kind}"),
                            empty(0).map_err(model_err)?.into(),
                        ));
                        inputs.push((
                            format!("past_key_values.{layer}.encoder.{kind}"),
                            empty(0).map_err(model_err)?.into(),
                        ));
                    }
                }
            }
        }
        let mut out = self.decoder.run(inputs).map_err(model_err)?;
        let logits = out["logits"]
            .try_extract_tensor::<f32>()
            .map_err(model_err)?
            .1
            .to_vec();
        let mut take = |name: String| {
            out.remove(&name)
                .ok_or_else(|| model_err(format!("saída {name} ausente")))
        };
        let mut dec = Vec::with_capacity(2 * self.layers);
        let mut cross = Vec::with_capacity(2 * self.layers);
        for layer in 0..self.layers {
            for kind in ["key", "value"] {
                dec.push(take(format!("present.{layer}.decoder.{kind}"))?);
                cross.push(take(format!("present.{layer}.encoder.{kind}"))?);
            }
        }
        Ok((logits, dec, cross))
    }

    fn detect_language(&mut self, enc: &DynValue) -> Result<u32, SpeechError> {
        let (logits, _, _) = self.step(enc, &[SOT], None)?;
        self.langs
            .iter()
            .map(|(_, t)| *t)
            .max_by(|a, b| logits[*a as usize].total_cmp(&logits[*b as usize]))
            .ok_or_else(|| model_err("sem lista de idiomas"))
    }

    /// Greedy decoding of one window: (sampled tokens without EOT, no-speech
    /// probability, average log-probability).
    fn decode(
        &mut self,
        enc: &DynValue,
        lang: u32,
        cancel: &AtomicBool,
    ) -> Result<(Vec<u32>, f32, f32), SpeechError> {
        let prompt = [SOT, lang, TRANSCRIBE];
        let (logits, mut dec, cross) = self.step(enc, &prompt, None)?;
        let vocab = logits.len() / prompt.len();
        let no_speech_prob = softmax_at(&logits[..vocab], NO_SPEECH as usize);
        let mut last = logits[(prompt.len() - 1) * vocab..].to_vec();
        let mut tokens: Vec<u32> = Vec::new();
        let mut sum_logprob = 0.0f32;
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(SpeechError::Cancelled);
            }
            self.filter(&mut last, &tokens);
            let lp = log_softmax(&last);
            let next = (0..lp.len())
                .max_by(|&a, &b| lp[a].total_cmp(&lp[b]))
                .unwrap_or(EOT as usize) as u32;
            if next == EOT {
                break;
            }
            sum_logprob += lp[next as usize];
            tokens.push(next);
            if tokens.len() >= SAMPLE_LEN {
                break;
            }
            let (l, d, _) = self.step(enc, &[next], Some((dec, &cross)))?;
            dec = d;
            last = l;
        }
        let avg_logprob = sum_logprob / tokens.len().max(1) as f32;
        Ok((tokens, no_speech_prob, avg_logprob))
    }

    /// SuppressTokens, SuppressBlank and ApplyTimestampRules of openai/whisper.
    fn filter(&self, logits: &mut [f32], tokens: &[u32]) {
        let ninf = f32::NEG_INFINITY;
        for &t in &self.suppress {
            if let Some(l) = logits.get_mut(t as usize) {
                *l = ninf;
            }
        }
        let tb = TS_BEGIN as usize;
        if tokens.is_empty() {
            logits[220] = ninf;
            logits[EOT as usize] = ninf;
            logits[..tb].fill(ninf);
            let cap = (tb + MAX_INITIAL_TS as usize + 1).min(logits.len());
            logits[cap..].fill(ninf);
            return;
        }
        let is_ts = |t: u32| t >= TS_BEGIN;
        let last_ts = is_ts(tokens[tokens.len() - 1]);
        let penult_ts = tokens.len() < 2 || is_ts(tokens[tokens.len() - 2]);
        if last_ts {
            if penult_ts {
                logits[tb..].fill(ninf);
            } else {
                logits[..EOT as usize].fill(ninf);
            }
        }
        if let Some(&prev) = tokens.iter().rev().find(|&&t| is_ts(t)) {
            let floor = if last_ts && !penult_ts {
                prev
            } else {
                prev + 1
            } as usize;
            let end = floor.min(logits.len());
            logits[tb..end].fill(ninf);
        }
        let lp = log_softmax(logits);
        let ts_mass = log_sum_exp(&lp[tb..]);
        let text_max = lp[..tb].iter().copied().fold(ninf, f32::max);
        if ts_mass > text_max {
            logits[..tb].fill(ninf);
        }
    }
}

/// A run of [`LOOP_REPEATS`] identical 1–[`LOOP_MAX_WORDS`]-word units, back to back.
fn is_loop(text: &str) -> bool {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    (1..=LOOP_MAX_WORDS).any(|n| {
        (0..words.len()).any(|i| {
            let unit = &words[i..(i + n).min(words.len())];
            unit.len() == n
                && (1..LOOP_REPEATS).all(|k| words.get(i + k * n..i + (k + 1) * n) == Some(unit))
        })
    })
}

fn push(segments: &mut Vec<Segment>, start_ms: u32, end_ms: u32, text: String) {
    let text = text.trim().to_owned();
    if !text.is_empty() {
        segments.push(Segment {
            start_ms,
            end_ms: end_ms.max(start_ms),
            text,
        });
    }
}

fn log_sum_exp(x: &[f32]) -> f32 {
    let m = x.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    if m == f32::NEG_INFINITY {
        return m;
    }
    m + x.iter().map(|v| (v - m).exp()).sum::<f32>().ln()
}

fn log_softmax(x: &[f32]) -> Vec<f32> {
    let z = log_sum_exp(x);
    x.iter().map(|v| v - z).collect()
}

fn softmax_at(x: &[f32], i: usize) -> f32 {
    (x[i] - log_sum_exp(x)).exp()
}

/// len(text) / len(zlib(text)), OpenAI's repetition measure.
fn compression_ratio(text: &str) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    let packed = z
        .write_all(text.as_bytes())
        .and_then(|_| z.finish())
        .map(|v| v.len())
        .unwrap_or(text.len());
    text.len() as f32 / packed.max(1) as f32
}

const _: () = assert!(SAMPLE_RATE == 16_000);

#[cfg(test)]
mod tests {
    use super::*;

    /// Window-level and segment-level repetition gates together.
    fn dropped(text: &str) -> bool {
        compression_ratio(text) > COMPRESSION_THRESHOLD || is_loop(text)
    }

    #[test]
    fn choruses_and_repeated_lines_pass_the_repetition_gates() {
        // A 30 s window of 3 min JFK in a loop (base, docs/testing/speech-model.md):
        // ratio 2.52, dropped by OpenAI's 2.4.
        let jfk = "And so my fellow Americans ask not what your country can do for you, \
                   ask what you can do for your country. ";
        let window = format!("{jfk}{jfk}And so my fellow Americans ask not what your country");
        assert!(compression_ratio(&window) > 2.4);
        assert!(!dropped(&window));
        // A chorus sung twice, and short words repeated a few times.
        let chorus = "Eu vou cantar até o sol nascer, eu vou cantar só pra você. ";
        assert!(!dropped(&chorus.repeat(3)));
        assert!(!dropped("oh, oh, oh, meu amor, volta pra mim"));
        assert!(!dropped("baby, baby, baby, oh"));
    }

    #[test]
    fn decoder_loops_on_la_and_vowels_are_dropped() {
        // Raw windows of synthetic "la"/"a" sung on a melody (same doc). Not here on
        // purpose: 4 repeats ("and with you" ×4, base q on a leaked guide vocal) pass, as
        // "I love you" ×4 must; the leaked guide is stopped by the leak check (SPEC-018).
        for text in [
            "Lá, lá, lá, lá, lá, lá",
            &"La, la, ".repeat(40),
            &"Má ".repeat(40),
            &format!("O{}", "o".repeat(150)),
            &"Ma, ma, ".repeat(11),
        ] {
            assert!(dropped(text), "{text}");
        }
    }
}
