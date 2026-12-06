// ARCHIVED COPY (not compiled). To reproduce: copy to crates/song-analysis/tests/qa_acapella_sync.rs and create
// crates/song-analysis/tests/old_scorer.inc from `git show ede881c:crates/scoring-engine/src/scorer.rs` (the v5 scorer):
// keep lines 1–730, replace `use crate::MelodyReference` with `use scoring_engine::MelodyReference` and `crate::lyrics::`
// with `scoring_engine::`, drop `use serde`, the `#[serde(..)]` lines and `Serialize, Deserialize` from the derives,
// and turn `//!` into `//`. The a cappellas stay local (Law 19).

//! T-022-09 (Agent 4): v6 sync search on real voices. LOCAL ONLY, not committed (archived copy in
//! docs/testing/evidence/scoring-review-v6-acapella.rs). `old` = scorer.rs v5 (main @ ede881c).
//!
//! ```sh
//! # MON_ACAPELLA_DIR: aN.f32 (mono f32 LE, 44.1 kHz), CC a cappellas kept out of the repo (Law 19)
//! MON_ACAPELLA_DIR=C:/tmp/mon-speech/align cargo test -p song-analysis --test qa_acapella_sync -- --ignored --nocapture
//! ```
//!
//! Per a cappella: reference = `song_analysis::transcribe` of the voice itself (the "Gerar
//! automaticamente" path, without separation: an a cappella is already a clean vocal stem). The
//! same voice is then scored against it with constant offsets, in v5 and v6, plus two synthetic
//! amateurs singing that reference.

#[allow(dead_code)]
mod old {
    include!("old_scorer.inc");
}

use audio_engine::{CaptureConfig, analyze_buffer, window_len};
use scoring_engine::{Difficulty, MelodyReference, Note, Scorer, VoiceFrame};
use std::f64::consts::TAU;

const SR: u32 = 44_100;
const OFFSETS: [f64; 5] = [-40.0, -20.0, 0.0, 20.0, 40.0];

fn frames(pcm: &[f32]) -> Vec<VoiceFrame> {
    let centre = window_len(SR) as f64 / 2.0;
    analyze_buffer(pcm, SR, &CaptureConfig::default())
        .iter()
        .map(|f| VoiceFrame {
            t_ms: (f.sample_index as f64 + centre) * 1000.0 / SR as f64,
            f0_hz: f.f0_hz,
            confidence: f.confidence,
            voiced: f.voiced,
        })
        .collect()
}

/// (v5, v6) scores of `frames` shifted by `delta` ms.
fn score(r: &MelodyReference, frames: &[VoiceFrame], delta: f64) -> (f32, f32) {
    let mut a = old::Scorer::new(r, 0, old::Difficulty::Normal);
    let mut b = Scorer::new(r, 0, Difficulty::Normal);
    for f in frames {
        let t_ms = f.t_ms + delta;
        a.push(old::VoiceFrame {
            t_ms,
            f0_hz: f.f0_hz,
            confidence: f.confidence,
            voiced: f.voiced,
        });
        b.push(VoiceFrame { t_ms, ..*f });
    }
    let (x, y) = (a.finish(), b.finish());
    // v5 = the shift-0 result on these frames: a pitch below it means the search traded pitch
    // for rhythm/sustain (Agent 2's theoretical case).
    if y.pitch < x.pitch {
        eprintln!(
            "PITCH-DOWN at {delta:+} ms: v5 pitch {:.4} → v6 pitch {:.4} (score {:.1} → {:.1})",
            x.pitch, y.pitch, x.score, y.score
        );
    }
    (x.score, y.score)
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        2.0 * ((self.0 >> 11) as f64 / (1u64 << 53) as f64) - 1.0
    }
}

/// Synthetic singer on the reference: /a/ with harmonics, jitter 1 %. `pitch(i, t_into_note)` in
/// MIDI (None = silent) for note `i`.
fn render(notes: &[Note], len_ms: f64, pitch: impl Fn(usize, f64) -> Option<f64>) -> Vec<f32> {
    let n = (len_ms / 1000.0 * SR as f64) as usize;
    let mut rng = Rng(0xA11CE);
    let (mut phase, mut j, mut k) = (0.0f64, 0.0, 0usize);
    (0..n)
        .map(|s| {
            let t = s as f64 * 1000.0 / SR as f64;
            while k < notes.len() && t >= (notes[k].start_ms + notes[k].dur_ms) as f64 {
                k += 1;
            }
            let m = notes
                .get(k)
                .filter(|x| t >= x.start_ms as f64)
                .and_then(|x| pitch(k, t - x.start_ms as f64));
            let Some(m) = m else {
                phase = 0.0;
                return 0.0;
            };
            if s % 240 == 0 {
                j = rng.next();
            }
            let f0 = 440.0 * 2f64.powf((m - 69.0) / 12.0) * (1.0 + 0.01 * j);
            phase = (phase + TAU * f0 / SR as f64) % (TAU * 1e6);
            let hs = ((4000.0 / f0) as u32).clamp(1, 20);
            let acc: f64 = (1..=hs).map(|h| (phase * h as f64).sin() / h as f64).sum();
            (0.15 * acc) as f32
        })
        .collect()
}

#[test]
#[ignore = "needs local CC a cappellas in MON_ACAPELLA_DIR"]
fn real_voices_sync_offsets_v5_v6() {
    let dir =
        std::path::PathBuf::from(std::env::var("MON_ACAPELLA_DIR").expect("MON_ACAPELLA_DIR"));
    eprintln!(
        "\n| Voz | notas | v5: −40 / −20 / 0 / +20 / +40 ms | v5 faixa | v6: −40 / −20 / 0 / +20 / +40 ms | v6 faixa | viés v6 − v5 em 0 |"
    );
    eprintln!("|---|---|---|---|---|---|---|");
    let mut amateurs = Vec::new();
    for n in 1..=4 {
        let Ok(bytes) = std::fs::read(dir.join(format!("a{n}.f32"))) else {
            continue;
        };
        let pcm: Vec<f32> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect();
        let notes = song_analysis::transcribe(&pcm, SR);
        let r = MelodyReference {
            format_version: 1,
            notes: notes.clone(),
        };
        let f = frames(&pcm);
        let s: Vec<(f32, f32)> = OFFSETS.iter().map(|&d| score(&r, &f, d)).collect();
        let fmt = |v: &dyn Fn(&(f32, f32)) -> f32| {
            let xs: Vec<f32> = s.iter().map(v).collect();
            let (lo, hi) = xs
                .iter()
                .fold((f32::MAX, f32::MIN), |(a, b), &x| (a.min(x), b.max(x)));
            (
                xs.iter()
                    .map(|x| format!("{x:.1}"))
                    .collect::<Vec<_>>()
                    .join(" / "),
                format!("{lo:.1}–{hi:.1} (Δ {:.1})", hi - lo),
            )
        };
        let ((a5, r5), (a6, r6)) = (fmt(&|x| x.0), fmt(&|x| x.1));
        eprintln!(
            "| a{n} | {} | {a5} | {r5} | {a6} | {r6} | {:+.1} |",
            notes.len(),
            s[2].1 - s[2].0
        );

        // Synthetic amateurs on the same reference.
        let len = pcm.len() as f64 * 1000.0 / SR as f64;
        let mut rng = Rng(0x5EED + n as u64);
        let jit: Vec<(f64, f64)> = notes.iter().map(|_| (rng.next(), rng.next())).collect();
        let amateur = render(&notes, len, |i, into| {
            // +50 c (±50 %), enters 150 ms (±50 %) late, scoop of 150 c over 80 ms.
            let late = 150.0 * (1.0 + 0.5 * jit[i].0);
            (into >= late.min(notes[i].dur_ms as f64 / 2.0)).then(|| {
                let x = into - late;
                notes[i].midi as f64 + 0.5 * (1.0 + 0.5 * jit[i].1)
                    - 1.5 * (1.0 - x / 80.0).max(0.0)
            })
        });
        let wrong = render(&notes, len, |i, _| {
            // In tune and on time, but one note in three a whole tone off.
            Some(notes[i].midi as f64 + if i % 3 == 2 { 2.0 } else { 0.0 })
        });
        for (label, pcm) in [
            ("amador (+50 c, 150 ms, scoop)", amateur),
            ("erra 1 nota em 3 (um tom)", wrong),
        ] {
            let f = frames(&pcm);
            let s: Vec<(f32, f32)> = [-40.0, 0.0, 40.0]
                .iter()
                .map(|&d| score(&r, &f, d))
                .collect();
            amateurs.push(format!(
                "| a{n}: {label} | {:.1} / {:.1} / {:.1} | {:.1} / {:.1} / {:.1} | {:+.1} |",
                s[0].0,
                s[1].0,
                s[2].0,
                s[0].1,
                s[1].1,
                s[2].1,
                s[1].1 - s[1].0
            ));
        }
    }
    eprintln!(
        "\n| Sintético na referência da voz | v5: −40 / 0 / +40 ms | v6: −40 / 0 / +40 ms | viés v6 − v5 em 0 |"
    );
    eprintln!("|---|---|---|---|");
    for a in amateurs {
        eprintln!("{a}");
    }
}
