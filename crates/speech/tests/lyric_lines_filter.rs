//! T-022-20 (SPEC-022), proposal: drop the notes of a generated reference that are far from
//! every line of synced lyrics, to remove an instrumental solo the separation kept as voice.
//! Gain = false notes removed; cost = real notes removed (vocalises without words, phrases a
//! line does not cover). Ignored: needs the speech model, onnxruntime and the stems written
//! by song-analysis's `real_voice` test (SA_OUT/clean.f32, SA_OUT/sep_+3.f32, never committed).
//!
//! The lines are what the recognizer hears in the CLEAN voice (only where there are words, as
//! in real lyrics), in two shapes the app accepts (lyrics.rs): captions (each line with its own
//! end) and LRC (a line ends at the next one, at most 10 s).
//!
//! ```sh
//! MON_SPEECH_MODEL_DIR=.../installed ORT_DYLIB_PATH=.../onnxruntime.dll SA_OUT=... \
//!   cargo test --release -p speech --test lyric_lines_filter -- --ignored --nocapture
//! ```

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use audio_engine::{CaptureConfig, analyze_buffer, window_len};
use scoring_engine::{Difficulty, MelodyReference, Note, Scorer, VoiceFrame};
use speech::{Recognizer, known_speech_models, resample_to_16k};

const SR: u32 = 44_100;
/// lyrics.rs `MAX_LINE_MS`: an LRC line lasts until the next one, at most this.
const MAX_LINE_MS: u32 = 10_000;

fn var(k: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(k).unwrap_or_else(|| panic!("set {k}")))
}

fn read_f32(name: &str) -> Vec<f32> {
    std::fs::read(var("SA_OUT").join(name))
        .unwrap()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes(*c))
        .collect()
}

fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|&s| s as f64 * s as f64).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

/// 10 ms blocks where the clean voice is above −45 dBFS (as in `real_voice`).
fn voice_on(clean: &[f32]) -> Vec<bool> {
    clean
        .chunks(SR as usize / 100)
        .map(|c| 20.0 * rms(c).max(1e-10).log10() > -45.0)
        .collect()
}

fn is_false(n: &Note, on: &[bool]) -> bool {
    let (a, b) = (
        n.start_ms as usize / 10,
        (n.start_ms + n.dur_ms) as usize / 10,
    );
    let b = b.min(on.len()).max(a + 1);
    let sung = on[a.min(on.len() - 1)..b].iter().filter(|&&v| v).count();
    (sung as f64) < 0.2 * (b - a) as f64
}

fn perfect_singer(clean: &[f32], notes: &[Note]) -> f32 {
    let r = MelodyReference {
        format_version: 1,
        notes: notes.to_vec(),
    };
    let centre = window_len(SR) as f64 / 2.0;
    let mut s = Scorer::new(&r, 0, Difficulty::Normal);
    for f in analyze_buffer(clean, SR, &CaptureConfig::default()) {
        s.push(VoiceFrame {
            t_ms: (f.sample_index as f64 + centre) * 1000.0 / SR as f64,
            f0_hz: f.f0_hz,
            confidence: f.confidence,
            voiced: f.voiced,
        });
    }
    s.finish().score
}

/// The proposed rule: keep a note whose middle is within `margin` of some line.
fn keep(notes: &[Note], lines: &[(u32, u32)], margin: u32) -> Vec<Note> {
    notes
        .iter()
        .filter(|n| {
            let mid = n.start_ms + n.dur_ms / 2;
            lines
                .iter()
                .any(|&(s, e)| mid + margin >= s && mid <= e.saturating_add(margin))
        })
        .cloned()
        .collect()
}

#[test]
#[ignore = "needs the speech model, onnxruntime and the stems in SA_OUT (see the module doc)"]
fn dropping_notes_far_from_the_lyrics() {
    let clean = read_f32("clean.f32");
    let sep = read_f32("sep_+3.f32");
    let on = voice_on(&clean);
    let mut r = Recognizer::load(&var("MON_SPEECH_MODEL_DIR"), &known_speech_models()[0], 3)
        .expect("the speech model loads");
    let heard = r
        .transcribe(
            &resample_to_16k(&clean, SR),
            Some("en"),
            &mut |_| {},
            &AtomicBool::new(false),
        )
        .expect("transcribes");
    let captions: Vec<(u32, u32)> = heard
        .segments
        .iter()
        .filter(|s| s.text.chars().any(char::is_alphabetic))
        .map(|s| (s.start_ms, s.end_ms.max(s.start_ms + 1)))
        .collect();
    let lrc: Vec<(u32, u32)> = captions
        .iter()
        .enumerate()
        .map(|(i, &(s, _))| {
            let next = captions.get(i + 1).map_or(u32::MAX, |n| n.0);
            (s, next.min(s + MAX_LINE_MS))
        })
        .collect();
    let covered = |lines: &[(u32, u32)]| {
        let mut c = vec![false; on.len()];
        for &(s, e) in lines {
            for v in c.iter_mut().take((e / 10) as usize).skip((s / 10) as usize) {
                *v = true;
            }
        }
        let voice = on.iter().filter(|&&v| v).count();
        let voice_out = on.iter().zip(&c).filter(|(v, c)| **v && !**c).count();
        (
            100.0 * c.iter().filter(|&&v| v).count() as f64 / c.len() as f64,
            100.0 * voice_out as f64 / voice as f64,
        )
    };

    let clean_notes = song_analysis::transcribe(&clean, SR);
    let sep_notes = song_analysis::transcribe(&sep, SR);
    let sep_false = sep_notes.iter().filter(|n| is_false(n, &on)).count();
    eprintln!(
        "\n{} lines heard; clean {} notes; separated {} notes ({} false); perfect singer: clean {:.1}, separated {:.1}",
        captions.len(),
        clean_notes.len(),
        sep_notes.len(),
        sep_false,
        perfect_singer(&clean, &clean_notes),
        perfect_singer(&clean, &sep_notes),
    );
    eprintln!(
        "\n| Linhas | Margem | Tempo coberto | Voz fora das linhas | Falsas removidas | Reais removidas (separada) | Reais removidas (limpa) | Cantor perfeito |\n|---|---|---|---|---|---|---|---|"
    );
    for (name, lines) in [("legenda", &captions), ("LRC", &lrc)] {
        let (time, voice_out) = covered(lines);
        for margin in [0, 1000, 2000] {
            let kept = keep(&sep_notes, lines, margin);
            let kept_false = kept.iter().filter(|n| is_false(n, &on)).count();
            let real_removed = (sep_notes.len() - sep_false) - (kept.len() - kept_false);
            let clean_removed = clean_notes.len() - keep(&clean_notes, lines, margin).len();
            eprintln!(
                "| {name} | {} s | {time:.0}% | {voice_out:.1}% | {} de {sep_false} ({:.0}%) | {real_removed} ({:.1}%) | {clean_removed} ({:.1}%) | {:.1} |",
                margin / 1000,
                sep_false - kept_false,
                100.0 * (sep_false - kept_false) as f64 / sep_false.max(1) as f64,
                100.0 * real_removed as f64 / (sep_notes.len() - sep_false).max(1) as f64,
                100.0 * clean_removed as f64 / clean_notes.len().max(1) as f64,
                perfect_singer(&clean, &kept),
            );
        }
    }
}
