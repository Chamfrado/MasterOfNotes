//! T-019-02 / SPEC-019 R3: sung lyrics with the real model. Ignored in CI: the model, the
//! DLL and the CC BY a cappellas never enter the repo (Law 19).
//!
//! ```sh
//! # MON_ACAPELLA_DIR: aN.f32 (f32 LE mono 44.1 kHz) + aN.txt (the published lyrics)
//! MON_SPEECH_MODEL_DIR=.../installed ORT_DYLIB_PATH=.../onnxruntime.dll MON_ACAPELLA_DIR=... \
//!   cargo test --release -p speech --test acapella -- --ignored --nocapture
//! ```

mod synth;

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use scoring_engine::{LyricLine, Segment, score_lyrics};
use speech::{Recognizer, Transcript, known_speech_models, resample_to_16k};

/// Share of the lyrics' words the recognizer heard, with the app's own matching
/// (SPEC-018 R8, one line over the whole song, the singer always voiced).
fn accuracy(lyrics: &str, t: &Transcript) -> f32 {
    let line = LyricLine {
        start_ms: 0,
        end_ms: u32::MAX,
        text: lyrics.into(),
    };
    let heard: Vec<Segment> = t
        .segments
        .iter()
        .map(|s| Segment {
            start_ms: s.start_ms,
            end_ms: s.end_ms.max(s.start_ms + 1),
            text: s.text.clone(),
        })
        .collect();
    score_lyrics(&[line], &heard, &[], &|_, _| 1.0).ratio
}

#[test]
#[ignore = "needs the speech model, onnxruntime and the CC a cappellas (see the module doc)"]
fn sung_lyrics_are_heard_and_vowels_are_not() {
    let var = |k: &str| PathBuf::from(std::env::var_os(k).unwrap_or_else(|| panic!("set {k}")));
    let dir = var("MON_ACAPELLA_DIR");
    let mut r = Recognizer::load(&var("MON_SPEECH_MODEL_DIR"), &known_speech_models()[0], 3)
        .expect("the speech model loads");
    let mut voices: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "f32") && p.with_extension("txt").exists())
        .collect();
    voices.sort();
    assert!(
        !voices.is_empty(),
        "no aN.f32 + aN.txt in {}",
        dir.display()
    );
    let mut heard_in = |pcm44k: &[f32], language: Option<&str>| {
        r.transcribe(
            &resample_to_16k(pcm44k, 44_100),
            language,
            &mut |_| {},
            &AtomicBool::new(false),
        )
        .expect("transcribes")
    };
    let mut rng = 0x2545_F491u32;
    let mut noise = |secs: usize| -> Vec<f32> {
        // Microphone hiss around −50 dBFS (QA #4: a noisy intro before the voice).
        (0..secs * 44_100)
            .map(|_| {
                rng ^= rng << 13;
                rng ^= rng >> 17;
                rng ^= rng << 5;
                0.005 * (rng as f32 / u32::MAX as f32 * 2.0 - 1.0)
            })
            .collect()
    };
    for v in voices {
        let name = v.file_stem().unwrap().to_string_lossy().into_owned();
        let lyrics = std::fs::read_to_string(v.with_extension("txt")).unwrap();
        let voice: Vec<f32> = std::fs::read(&v)
            .unwrap()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect();
        let en = Some("en");
        let sung = accuracy(&lyrics, &heard_in(&voice, en));
        // QA #8: the live buffer passes the noise gate first (typical floor −60 dBFS,
        // margin 10 dB); it must not cut the consonants enough to cost the singer.
        let mut gated_voice = voice.clone();
        audio_engine::NoiseGate::new(44_100, -60.0 + 10.0).apply(0, &mut gated_voice);
        let zeroed = gated_voice.iter().filter(|&&s| s == 0.0).count() as f32 / voice.len() as f32;
        let gated = accuracy(&lyrics, &heard_in(&gated_voice, en));
        let la = accuracy(
            &lyrics,
            &heard_in(&synth::synth_vowel(&voice, 44_100, "la"), en),
        );
        let aa = accuracy(
            &lyrics,
            &heard_in(&synth::synth_vowel(&voice, 44_100, "aa"), en),
        );
        // No language hint, 20 s of hiss first: detected where the voice starts, among
        // the package's languages (QA #4).
        let intro = [noise(20), voice[..voice.len().min(60 * 44_100)].to_vec()].concat();
        let detected = heard_in(&intro, None).language;
        eprintln!(
            "| {name} | letra cantada {:.0}% | com o noise gate {:.0}% ({:.0}% do áudio zerado) | \"la\" {:.0}% | \"a\" {:.0}% | idioma após 20 s de chiado: {detected} |",
            sung * 100.0,
            gated * 100.0,
            zeroed * 100.0,
            la * 100.0,
            aa * 100.0
        );
        assert!(sung >= 0.80, "{name}: sung lyrics heard {sung:.2} < 0.80");
        assert!(
            gated >= 0.80,
            "{name}: gated lyrics heard {gated:.2} < 0.80"
        );
        assert!(
            la <= 0.15 && aa <= 0.15,
            "{name}: vowels scored la {la:.2} / a {aa:.2} > 0.15"
        );
        assert_eq!(detected, "en", "{name}: language after a noisy intro");
    }
}
