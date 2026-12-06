//! Song preparation for the queue (SPEC-016 R3/R4, contracts.md §2.7): vocal separation,
//! transcription, instrumental and clip alignment on in-memory PCM (44.1 kHz). No network,
//! no database: `jobs.rs` downloads, decodes, stores, applies the thresholds and remuxes.
// Used by the job worker (jobs.rs, Agent 1), which lands after this module.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use scoring_engine::Note;
use serde::Serialize;
use song_analysis::{AnalysisError, KnownModel, NO_VOICE_DB, Separator};

const SAMPLE_RATE: u32 = 44_100;

/// Job progress stage (`queue://changed`). Only Separate/Transcribe/Align are reported here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum JobStage {
    Download,
    Decode,
    Separate,
    Transcribe,
    /// Lyrics for the song (LRCLIB lookup or recognized from the voice, SPEC-018).
    Lyrics,
    Align,
    Remux,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Prepared {
    /// `left`/`right`: the instrumental (L − v, R − v), 44.1 kHz, same length as the input.
    Voice {
        notes: Vec<Note>,
        voice_level_db: f32,
        left: Vec<f32>,
        right: Vec<f32>,
        /// The separated voice, mono 44.1 kHz: the job recognizes the lyrics in it
        /// (SPEC-018 R4) before dropping it. Never written anywhere.
        vocals: Vec<f32>,
    },
    /// Voice below [`NO_VOICE_DB`]: a karaoke video (R4).
    NoVoice { voice_level_db: f32 },
}

/// SPEC-016 R4: below this the clip does not match the karaoke.
const MIN_CLIP_CONFIDENCE: f32 = 0.5;
/// `reference::set_offset` accepts ±10 s.
const MAX_CLIP_OFFSET_MS: i32 = 10_000;

/// Whether a clip's alignment to the karaoke is usable, for the reference (job) and the guide
/// vocal alike. NaN confidence never matches.
pub fn clip_matches(confidence: f32, offset_ms: i32) -> bool {
    confidence >= MIN_CLIP_CONFIDENCE && offset_ms.abs() <= MAX_CLIP_OFFSET_MS
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipReference {
    /// In clip time; `offset_ms` moves them onto the karaoke.
    pub notes: Vec<Note>,
    pub offset_ms: i32,
    pub confidence: f32,
    pub voice_level_db: f32,
    /// The clip's separated voice (mono 44.1 kHz, clip time): the guide vocal, played at
    /// `offset_ms` in the karaoke (SPEC-020 R1).
    pub vocals: Vec<f32>,
}

/// Splits the stereo mix (44.1 kHz): voice → notes + instrumental; below `NO_VOICE_DB` → NoVoice.
pub fn prepare_song(
    model_path: &Path,
    model: &KnownModel,
    left: &[f32],
    right: &[f32],
    progress: &mut dyn FnMut(JobStage, f32),
    cancel: &AtomicBool,
) -> Result<Prepared, AnalysisError> {
    if left.len() != right.len() {
        return Err(AnalysisError::Input(
            "Áudio inválido: os canais têm tamanhos diferentes.".into(),
        ));
    }
    let mono = mono(left, right);
    let vocals = separate(model_path, model, &mono, progress, cancel)?;
    from_vocals(vocals, &mono, left, right, progress, cancel)
}

/// A karaoke's reference from the official clip's audio, aligned to the karaoke's audio
/// (both mono 44.1 kHz). `None` = the clip has no voice.
pub fn reference_from_clip(
    model_path: &Path,
    model: &KnownModel,
    clip_mono: &[f32],
    karaoke_mono: &[f32],
    progress: &mut dyn FnMut(JobStage, f32),
    cancel: &AtomicBool,
) -> Result<Option<ClipReference>, AnalysisError> {
    let vocals = separate(model_path, model, clip_mono, progress, cancel)?;
    clip_from_vocals(vocals, clip_mono, karaoke_mono, progress, cancel)
}

/// SPEC-016 R7: ONNX threads for background preparation = a quarter of the logical cores (about
/// half the physical ones with SMT), at least one. Measured on 6 cores / 12 threads
/// (docs/testing/performance.md, T-016-03): 3 threads separate at 1.3–1.5× real time with the
/// live capture intact. 6 threads add little speed (1.5×) for twice the CPU, and lose more
/// microphone audio under load.
pub(crate) fn intra_threads() -> usize {
    std::thread::available_parallelism()
        .map_or(1, |n| n.get() / 4)
        .max(1)
}

/// The separator is dropped on return (~1.2 GB) before transcription.
/// Stereo → mono, the mean of the channels.
pub(crate) fn mono(left: &[f32], right: &[f32]) -> Vec<f32> {
    left.iter().zip(right).map(|(l, r)| 0.5 * (l + r)).collect()
}

pub(crate) fn separate(
    model_path: &Path,
    model: &KnownModel,
    mono: &[f32],
    progress: &mut dyn FnMut(JobStage, f32),
    cancel: &AtomicBool,
) -> Result<Vec<f32>, AnalysisError> {
    progress(JobStage::Separate, 0.0);
    let mut separator = Separator::load_with_threads(model_path, model, intra_threads())?;
    separator.vocals(
        mono,
        SAMPLE_RATE,
        &mut |f| progress(JobStage::Separate, f),
        cancel,
    )
}

/// NaN never counts as voice (same rule as `analysis::generate_reference`).
fn has_voice(voice_level_db: f32) -> bool {
    voice_level_db >= NO_VOICE_DB
}

fn check(cancel: &AtomicBool) -> Result<(), AnalysisError> {
    if cancel.load(Ordering::SeqCst) {
        return Err(AnalysisError::Cancelled);
    }
    Ok(())
}

fn from_vocals(
    vocals: Vec<f32>,
    mono: &[f32],
    left: &[f32],
    right: &[f32],
    progress: &mut dyn FnMut(JobStage, f32),
    cancel: &AtomicBool,
) -> Result<Prepared, AnalysisError> {
    let voice_level_db = song_analysis::voice_level_db(&vocals, mono);
    if !has_voice(voice_level_db) {
        return Ok(Prepared::NoVoice { voice_level_db });
    }
    progress(JobStage::Transcribe, 0.0);
    let notes = song_analysis::transcribe(&vocals, SAMPLE_RATE);
    check(cancel)?;
    let (left, right) = song_analysis::instrumental(left, right, &vocals);
    progress(JobStage::Transcribe, 1.0);
    Ok(Prepared::Voice {
        notes,
        voice_level_db,
        left,
        right,
        vocals,
    })
}

fn clip_from_vocals(
    vocals: Vec<f32>,
    clip: &[f32],
    karaoke: &[f32],
    progress: &mut dyn FnMut(JobStage, f32),
    cancel: &AtomicBool,
) -> Result<Option<ClipReference>, AnalysisError> {
    let voice_level_db = song_analysis::voice_level_db(&vocals, clip);
    if !has_voice(voice_level_db) {
        return Ok(None);
    }
    progress(JobStage::Transcribe, 0.0);
    let notes = song_analysis::transcribe(&vocals, SAMPLE_RATE);
    check(cancel)?;
    progress(JobStage::Transcribe, 1.0);
    progress(JobStage::Align, 0.0);
    // The karaoke usually has no melody to match the notes against (R5: confidence ~0), but it
    // has the clip's accompaniment: align the clip minus its voice, audio to audio.
    let accompaniment: Vec<f32> = clip.iter().zip(&vocals).map(|(c, v)| c - v).collect();
    let aligned = song_analysis::align_audio_ms(&accompaniment, karaoke, SAMPLE_RATE);
    check(cancel)?;
    progress(JobStage::Align, 1.0);
    Ok(Some(ClipReference {
        notes,
        offset_ms: aligned.offset_ms,
        confidence: aligned.confidence,
        voice_level_db,
        vocals,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    const SR: usize = SAMPLE_RATE as usize;

    fn hz(midi: f64) -> f64 {
        440.0 * 2f64.powf((midi - 69.0) / 12.0)
    }

    /// Harmonic tone (4 partials), like a voice or a piano.
    fn tone(midi: f64, i: usize) -> f64 {
        (1..=4)
            .map(|h| (TAU * hz(midi) * h as f64 * i as f64 / SR as f64).sin() / h as f64)
            .sum()
    }

    /// `secs` of a synthetic song: a chord every 2 s (C, Am, F, G in a non-repeating order, so
    /// the karaoke has one clear offset) and a melody on chord tones. Returns (accompaniment, voice).
    fn song(secs: f64) -> (Vec<f32>, Vec<f32>) {
        let n = (secs * SR as f64) as usize;
        let chords = [
            [48.0, 52.0, 55.0],
            [45.0, 48.0, 52.0],
            [41.0, 45.0, 48.0],
            [43.0, 47.0, 50.0],
        ];
        const ORDER: [usize; 16] = [0, 2, 1, 3, 1, 3, 0, 2, 3, 1, 2, 0, 2, 0, 3, 1];
        let chord_at = |i: usize| chords[ORDER[(i / (2 * SR)) % 16]];
        let acc: Vec<f32> = (0..n)
            .map(|i| (chord_at(i).iter().map(|&m| tone(m, i)).sum::<f64>() * 0.08) as f32)
            .collect();
        let mut voice = vec![0.0f32; n];
        let (mut seed, mut start) = (0x5EEDu64, SR);
        while start + SR < n {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let dur = SR / 5 + (seed >> 33) as usize % (SR / 2);
            let midi = chord_at(start)[(seed >> 20) as usize % 3] + 12.0;
            for (i, s) in voice
                .iter_mut()
                .enumerate()
                .skip(start)
                .take(dur.min(n - start))
            {
                *s = (0.25 * tone(midi, i)) as f32;
            }
            start += dur + SR / 20;
        }
        (acc, voice)
    }

    fn quiet() -> (AtomicBool, impl FnMut(JobStage, f32)) {
        (AtomicBool::new(false), |_, _| {})
    }

    #[test]
    fn threads_are_a_quarter_of_the_logical_cores_and_at_least_one() {
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        let t = intra_threads();
        assert!(t >= 1 && t <= (cores / 4).max(1), "{t} of {cores}");
    }

    #[test]
    fn only_a_confident_clip_within_ten_seconds_matches() {
        assert!(clip_matches(0.5, 0) && clip_matches(0.9, -10_000) && clip_matches(1.0, 10_000));
        assert!(!clip_matches(0.1, 120), "low confidence");
        assert!(
            !clip_matches(0.9, 40_000) && !clip_matches(0.9, -10_001),
            "offset too far"
        );
        assert!(!clip_matches(f32::NAN, 0), "NaN");
    }

    #[test]
    fn stages_serialize_in_camel_case() {
        let json = serde_json::to_value([JobStage::Download, JobStage::Separate, JobStage::Remux])
            .unwrap();
        assert_eq!(json, serde_json::json!(["download", "separate", "remux"]));
    }

    #[test]
    fn bad_input_or_unknown_model_fails_before_any_separation() {
        let (cancel, mut progress) = quiet();
        let m = song_analysis::known_models()[0];
        let r = prepare_song(
            Path::new("x.onnx"),
            &m,
            &[0.0; 3],
            &[0.0; 2],
            &mut progress,
            &cancel,
        );
        assert!(matches!(r, Err(AnalysisError::Input(_))), "{r:?}");

        let mut unknown = m;
        unknown.id = "0000000000000000000000000000000000000000000000000000000000000000";
        let r = prepare_song(
            Path::new("x.onnx"),
            &unknown,
            &[0.0; 2],
            &[0.0; 2],
            &mut progress,
            &cancel,
        );
        assert!(matches!(r, Err(AnalysisError::Model(_))), "{r:?}");
        let r = reference_from_clip(
            Path::new("x.onnx"),
            &unknown,
            &[0.0; 2],
            &[0.0; 2],
            &mut progress,
            &cancel,
        );
        assert!(matches!(r, Err(AnalysisError::Model(_))), "{r:?}");
    }

    #[test]
    fn voice_gives_notes_and_the_instrumental_without_it() {
        let (acc, voice) = song(12.0);
        // Accompaniment slightly off-centre, voice in the centre.
        let left: Vec<f32> = acc.iter().zip(&voice).map(|(a, v)| 0.6 * a + v).collect();
        let right: Vec<f32> = acc.iter().zip(&voice).map(|(a, v)| 0.4 * a + v).collect();
        let mono: Vec<f32> = left
            .iter()
            .zip(&right)
            .map(|(l, r)| 0.5 * (l + r))
            .collect();
        let mut stages = Vec::new();
        let cancel = AtomicBool::new(false);
        let p = from_vocals(
            voice.clone(),
            &mono,
            &left,
            &right,
            &mut |s, f| stages.push((s, f)),
            &cancel,
        )
        .unwrap();
        let Prepared::Voice {
            notes,
            voice_level_db,
            left: l,
            right: r,
            ..
        } = p
        else {
            panic!("voice expected")
        };
        assert!(voice_level_db > NO_VOICE_DB, "{voice_level_db}");
        assert!(notes.len() >= 10, "{notes:?}");
        assert_eq!((l.len(), r.len()), (left.len(), right.len()));
        let err = l
            .iter()
            .zip(&acc)
            .map(|(x, a)| (x - 0.6 * a).abs())
            .fold(0.0f32, f32::max);
        assert!(err < 1e-5, "voice left in the instrumental: {err}");
        assert_eq!(
            stages,
            vec![(JobStage::Transcribe, 0.0), (JobStage::Transcribe, 1.0)]
        );

        cancel.store(true, Ordering::SeqCst);
        let r = from_vocals(voice.clone(), &mono, &left, &right, &mut |_, _| {}, &cancel);
        assert!(matches!(r, Err(AnalysisError::Cancelled)));
    }

    #[test]
    fn karaoke_without_voice_is_no_voice() {
        let (acc, _) = song(4.0);
        let residue: Vec<f32> = acc.iter().map(|a| a * 0.01).collect(); // −40 dB
        let (cancel, mut progress) = quiet();
        let p = from_vocals(residue.clone(), &acc, &acc, &acc, &mut progress, &cancel).unwrap();
        assert!(
            matches!(p, Prepared::NoVoice { voice_level_db } if voice_level_db < NO_VOICE_DB),
            "{p:?}"
        );
        assert!(!has_voice(f32::NAN));
        let r = clip_from_vocals(residue, &acc, &acc, &mut progress, &cancel).unwrap();
        assert_eq!(r, None, "clip without voice");
    }

    /// SPEC-016 criterion: a compatible clip aligns the reference to the karaoke within ±50 ms.
    #[test]
    fn clip_reference_is_aligned_to_the_karaoke_within_50_ms() {
        let (acc, voice) = song(30.0);
        let clip: Vec<f32> = acc.iter().zip(&voice).map(|(a, v)| a + v).collect();
        for delay_ms in [1200usize, 3500] {
            // The karaoke: same accompaniment, no voice, starting `delay_ms` later.
            let mut karaoke = vec![0.0f32; delay_ms * SR / 1000];
            karaoke.extend(&acc);
            let (cancel, mut progress) = quiet();
            let r = clip_from_vocals(voice.clone(), &clip, &karaoke, &mut progress, &cancel)
                .unwrap()
                .expect("clip has voice");
            assert_eq!(r.vocals, voice, "the clip's voice goes to the guide vocal");
            assert!(r.notes.len() >= 10, "{:?}", r.notes);
            assert!(
                (r.offset_ms as i64 - delay_ms as i64).abs() <= 50,
                "{delay_ms}: {r:?}"
            );
            assert!(
                r.confidence >= 0.5,
                "{delay_ms}: confidence {}",
                r.confidence
            );
        }
    }

    /// The whole pipeline with the real model (see crates/song-analysis/tests/real_model.rs).
    /// SA_MODEL=… ORT_DYLIB_PATH=… cargo test -p master-of-notes --release prepare -- --ignored --nocapture
    #[test]
    #[ignore = "needs the real model and onnxruntime"]
    fn real_model_prepares_a_synthetic_song() {
        let path = std::path::PathBuf::from(std::env::var_os("SA_MODEL").expect("set SA_MODEL"));
        let m = song_analysis::known_models()[0];
        let (acc, voice) = song(30.0);
        let left: Vec<f32> = acc.iter().zip(&voice).map(|(a, v)| 0.6 * a + v).collect();
        let right: Vec<f32> = acc.iter().zip(&voice).map(|(a, v)| 0.4 * a + v).collect();
        let mut last = None;
        let t = std::time::Instant::now();
        let p = prepare_song(
            &path,
            &m,
            &left,
            &right,
            &mut |s, f| last = Some((s, f)),
            &AtomicBool::new(false),
        )
        .unwrap();
        eprintln!(
            "{} threads, {:.1} s: {:?}",
            intra_threads(),
            t.elapsed().as_secs_f64(),
            match &p {
                Prepared::Voice {
                    notes,
                    voice_level_db,
                    ..
                } => format!("voice {voice_level_db:.1} dB, {} notes", notes.len()),
                Prepared::NoVoice { voice_level_db } => format!("no voice {voice_level_db:.1} dB"),
            }
        );
        if let Prepared::Voice {
            left: l, right: r, ..
        } = &p
        {
            assert_eq!((l.len(), r.len()), (left.len(), right.len()));
        }
        assert!(last.is_some());
    }
}
