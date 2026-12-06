// ARCHIVED COPY (not compiled): local harnesses of the sync tolerance study (T-022-11, step 2) and of
// SPEC-006 backlog M1. They live in crates/song-analysis/tests/ and need MON_ACAPELLA_DIR (CC a
// cappellas kept out of the repo, Law 19). The scorer copies (*.inc) are generated, never edited:
//
// 1) tol_NN.inc: the current scorer.rs with only SYNC_TOLERANCE_MS changed (script below).
// 2) noswing.inc: tol_40.inc with `const SWING_WEIGHT: f64 = 0.0;`.
// 3) m1fix.inc: tol_40.inc with the swing applied only to frames between the first and the last
//    turning point of their ±600 ms window (`reversal_span`, at the end of this file);
//    m1fixNN.inc: the same with a margin of NN frames: `(first.saturating_sub(NN)..=last + NN)`.
//
// Run: cargo test --release -p song-analysis --test <name> -- --include-ignored --nocapture

// ===== gen_tol_incs.sh =====
// #!/bin/sh
// # Generates crates/song-analysis/tests/tol_NN.inc: the current scorer.rs (non-test part) with
// # SYNC_TOLERANCE_MS = NN, as a module for the local harness qa_sync_tolerance.rs.
// set -e
// src=crates/scoring-engine/src/scorer.rs
// end=$(grep -n '^#\[cfg(test)\]' $src | head -1 | cut -d: -f1)
// for t in 40 20 15 10 0; do
//   head -n $((end - 1)) $src \
//     | sed 's/use crate::MelodyReference/use scoring_engine::MelodyReference/; s/crate::lyrics::/scoring_engine::/g; s|^//!|//|' \
//     | sed '/^use serde/d; /#\[serde(/d; s/, Serialize, Deserialize//; s/Serialize, Deserialize, //' \
//     | sed "s/pub const SYNC_TOLERANCE_MS: f64 = 40.0;/pub const SYNC_TOLERANCE_MS: f64 = $t.0;/" \
//     > crates/song-analysis/tests/tol_$t.inc
//   grep -q "SYNC_TOLERANCE_MS: f64 = $t.0" crates/song-analysis/tests/tol_$t.inc
// done

// ===== qa_sync_tolerance.rs =====
//! LOCAL harness (not committed; archived in docs/testing/evidence): which SYNC_TOLERANCE_MS keeps a
//! real voice stable? `tol_NN.inc` = the current scorer with only that constant changed (generated
//! by gen_tol_incs.sh). Same voice, constant offsets; plus synthetic singers on its reference.
//!
//! ```sh
//! MON_ACAPELLA_DIR=C:/tmp/mon-speech/align [MON_OFFSETS=-10,-5,0,5,10] \
//!   cargo test --release -p song-analysis --test qa_sync_tolerance -- --ignored --nocapture
//! ```
#![allow(dead_code)]
mod t40 {
    include!("tol_40.inc");
}
mod t20 {
    include!("tol_20.inc");
}
mod t15 {
    include!("tol_15.inc");
}
mod t10 {
    include!("tol_10.inc");
}
mod t0 {
    include!("tol_0.inc");
}

use audio_engine::{CaptureConfig, analyze_buffer, window_len};
use scoring_engine::{MelodyReference, Note};
use std::f64::consts::TAU;

const SR: u32 = 44_100;
const TOLS: [u32; 5] = [40, 20, 15, 10, 0];

/// (t_ms, f0_hz, confidence, voiced)
type Frame = (f64, Option<f32>, f32, bool);

fn frames(pcm: &[f32]) -> Vec<Frame> {
    let centre = window_len(SR) as f64 / 2.0;
    analyze_buffer(pcm, SR, &CaptureConfig::default())
        .iter()
        .map(|f| {
            (
                (f.sample_index as f64 + centre) * 1000.0 / SR as f64,
                f.f0_hz,
                f.confidence,
                f.voiced,
            )
        })
        .collect()
}

macro_rules! score_in {
    ($m:ident, $r:expr, $f:expr, $delta:expr) => {{
        let mut s = $m::Scorer::new($r, 0, $m::Difficulty::Normal);
        for &(t, f0_hz, confidence, voiced) in $f {
            s.push($m::VoiceFrame {
                t_ms: t + $delta,
                f0_hz,
                confidence,
                voiced,
            });
        }
        s.finish().score
    }};
}

fn score(tol: u32, r: &MelodyReference, f: &[Frame], delta: f64) -> f32 {
    match tol {
        40 => score_in!(t40, r, f, delta),
        20 => score_in!(t20, r, f, delta),
        15 => score_in!(t15, r, f, delta),
        10 => score_in!(t10, r, f, delta),
        _ => score_in!(t0, r, f, delta),
    }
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

/// Synthetic singer on the reference (as in scoring-review-v6-acapella.rs).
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

fn range(xs: &[f32]) -> (f32, f32) {
    xs.iter()
        .fold((f32::MAX, f32::MIN), |(a, b), &x| (a.min(x), b.max(x)))
}

#[test]
#[ignore = "needs local CC a cappellas in MON_ACAPELLA_DIR"]
fn sync_tolerance_on_real_voices() {
    let dir =
        std::path::PathBuf::from(std::env::var("MON_ACAPELLA_DIR").expect("MON_ACAPELLA_DIR"));
    let offsets: Vec<f64> = std::env::var("MON_OFFSETS")
        .unwrap_or_else(|_| "-40,-30,-20,-15,-10,-5,0,5,10,15,20,30,40".into())
        .split(',')
        .map(|x| x.trim().parse().expect("MON_OFFSETS: comma-separated ms"))
        .collect();
    let spans = [5.0, 10.0, 20.0, 40.0];
    eprintln!(
        "\nDesvios: {offsets:?} ms. Faixa (máx − mín) da mesma voz dentro de ±5 / ±10 / ±20 / ±40 ms."
    );
    eprintln!(
        "\n| Voz | tolerância | nota em 0 ms | faixa ±5 | ±10 | ±20 | ±40 |\n|---|---|---|---|---|---|---|"
    );
    let mut synth = Vec::new();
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
        for tol in TOLS {
            let s: Vec<(f64, f32)> = offsets
                .iter()
                .map(|&d| (d, score(tol, &r, &f, d)))
                .collect();
            let at0 = s.iter().find(|x| x.0 == 0.0).map_or(f32::NAN, |x| x.1);
            let cells: Vec<String> = spans
                .iter()
                .map(|&w| {
                    let xs: Vec<f32> = s.iter().filter(|x| x.0.abs() <= w).map(|x| x.1).collect();
                    if xs.is_empty() {
                        "—".into()
                    } else {
                        let (lo, hi) = range(&xs);
                        format!("{:.1}", hi - lo)
                    }
                })
                .collect();
            eprintln!("| a{n} | {tol} ms | {at0:.1} | {} |", cells.join(" | "));
        }
        // Synthetic singers on the same reference, at offset 0.
        let len = pcm.len() as f64 * 1000.0 / SR as f64;
        let mut rng = Rng(0x5EED + n as u64);
        let jit: Vec<(f64, f64)> = notes.iter().map(|_| (rng.next(), rng.next())).collect();
        let late = |ms: f64, detune: f64, scoop: f64| {
            render(&notes, len, |i, into| {
                let late = ms * (1.0 + 0.5 * jit[i].0);
                (into >= late.min(notes[i].dur_ms as f64 / 2.0)).then(|| {
                    let x = into - late;
                    notes[i].midi as f64 + detune * (1.0 + 0.5 * jit[i].1)
                        - scoop * (1.0 - x / 80.0).max(0.0)
                })
            })
        };
        let wrong = render(&notes, len, |i, _| {
            Some(notes[i].midi as f64 + if i % 3 == 2 { 2.0 } else { 0.0 })
        });
        for (label, pcm) in [
            ("afinado, sempre 30 ms atrasado", late(30.0, 0.0, 0.0)),
            ("afinado, sempre 150 ms atrasado", late(150.0, 0.0, 0.0)),
            ("amador (+50 c, 150 ms, scoop)", late(150.0, 0.5, 1.5)),
            ("erra 1 nota em 3 (um tom)", wrong),
        ] {
            let f = frames(&pcm);
            let row: Vec<String> = TOLS
                .iter()
                .map(|&t| format!("{:.1}", score(t, &r, &f, 0.0)))
                .collect();
            synth.push(format!("| a{n}: {label} | {} |", row.join(" | ")));
        }
    }
    eprintln!(
        "\n| Sintético na referência da voz (desvio 0) | 40 | 20 | 15 | 10 | 0 ms |\n|---|---|---|---|---|---|"
    );
    for s in synth {
        eprintln!("{s}");
    }
}

// ===== qa_m1.rs =====
//! LOCAL (not committed): SPEC-006 backlog M1 on real voices. Upper bound of what the E1 swing term
//! costs a real voice: current scorer vs the same with SWING_WEIGHT = 0, per note.
#![allow(dead_code)]
mod cur { include!("tol_40.inc"); }
mod nos { include!("noswing.inc"); }
use audio_engine::{CaptureConfig, analyze_buffer, window_len};
use scoring_engine::MelodyReference;
const SR: u32 = 44_100;

macro_rules! run {
    ($m:ident, $r:expr, $f:expr) => {{
        let mut s = $m::Scorer::new($r, 0, $m::Difficulty::Normal);
        for f in $f {
            s.push($m::VoiceFrame { t_ms: f.0, f0_hz: f.1, confidence: f.2, voiced: f.3 });
        }
        s.finish()
    }};
}

#[test]
#[ignore = "local a cappellas"]
fn m1_swing_cost_on_real_voices() {
    let dir = std::path::PathBuf::from(std::env::var("MON_ACAPELLA_DIR").unwrap());
    eprintln!("\n| Voz | notas | nota atual | sem o termo de balanço | Δ | notas que perdem > 10 pontos (> 25) | pior nota |\n|---|---|---|---|---|---|---|");
    for n in 1..=4 {
        let Ok(bytes) = std::fs::read(dir.join(format!("a{n}.f32"))) else { continue };
        let pcm: Vec<f32> = bytes.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect();
        let r = MelodyReference { format_version: 1, notes: song_analysis::transcribe(&pcm, SR) };
        let centre = window_len(SR) as f64 / 2.0;
        let f: Vec<(f64, Option<f32>, f32, bool)> = analyze_buffer(&pcm, SR, &CaptureConfig::default())
            .iter()
            .map(|a| ((a.sample_index as f64 + centre) * 1000.0 / SR as f64, a.f0_hz, a.confidence, a.voiced))
            .collect();
        let (a, b) = (run!(cur, &r, &f), run!(nos, &r, &f));
        let mut losses: Vec<(f32, u32, u32)> = a
            .notes
            .iter()
            .zip(&b.notes)
            .map(|(x, y)| (100.0 * (y.points - x.points), x.start_ms, x.dur_ms))
            .collect();
        losses.sort_by(|x, y| y.0.total_cmp(&x.0));
        let over = |t: f32| losses.iter().filter(|l| l.0 > t).count();
        let w = losses.first().copied().unwrap_or((0.0, 0, 0));
        eprintln!(
            "| a{n} | {} | {:.1} | {:.1} | {:+.1} | {} ({}) | −{:.0} pts, nota de {} ms em {} ms |",
            a.notes.len(), a.score, b.score, b.score - a.score, over(10.0), over(25.0), w.0, w.2, w.1
        );
        for l in losses.iter().take(5) {
            eprintln!("    a{n}: −{:.1} pts, nota de {} ms em {:.1} s", l.0, l.2, l.1 as f64 / 1000.0);
        }
    }
}

#[test]
#[ignore = "local a cappellas"]
fn m1_contours_of_the_worst_notes() {
    let dir = std::path::PathBuf::from(std::env::var("MON_ACAPELLA_DIR").unwrap());
    for (n, at_ms) in [(1, 91136u32), (1, 83800), (3, 42596), (2, 24706), (4, 35516)] {
        let bytes = std::fs::read(dir.join(format!("a{n}.f32"))).unwrap();
        let pcm: Vec<f32> = bytes.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect();
        let notes = song_analysis::transcribe(&pcm, SR);
        let Some(k) = notes.iter().position(|x| x.start_ms + 60 >= at_ms && x.start_ms <= at_ms + 60) else { continue };
        let centre = window_len(SR) as f64 / 2.0;
        let frames = analyze_buffer(&pcm, SR, &CaptureConfig::default());
        let lo = notes[k.saturating_sub(1)].start_ms as f64;
        let hi = notes.get(k + 1).map_or(at_ms as f64 + 2000.0, |x| (x.start_ms + x.dur_ms) as f64);
        eprintln!("\na{n}: notas {:?}", &notes[k.saturating_sub(1)..(k + 2).min(notes.len())].iter().map(|x| (x.start_ms, x.dur_ms, x.midi)).collect::<Vec<_>>());
        let mut line = String::new();
        for f in frames.iter().step_by(2) {
            let t = (f.sample_index as f64 + centre) * 1000.0 / SR as f64;
            if t < lo || t > hi { continue; }
            let target = notes.iter().find(|x| t >= x.start_ms as f64 && t < (x.start_ms + x.dur_ms) as f64).map(|x| x.midi as f64);
            let c = match (f.f0_hz.filter(|_| f.voiced), target) {
                (Some(h), Some(m)) => format!("{:+.0}", 100.0 * (69.0 + 12.0 * (h as f64 / 440.0).log2() - m)),
                (Some(_), None) => "·v".into(),
                _ => "·".into(),
            };
            line.push_str(&format!("{c} "));
        }
        eprintln!("cents a cada 20 ms: {line}");
    }
}

// ===== qa_m1b.rs =====
//! LOCAL (not committed): SPEC-006 M1. `cur` = current scorer, `fix` = swing only for frames between
//! the first and last turning point of their window (m1fix.inc). Synthetic probes + real voices.
#![allow(dead_code)]
mod cur { include!("tol_40.inc"); }
mod fix { include!("m1fix.inc"); }
mod f10 { include!("m1fix10.inc"); }
mod f15 { include!("m1fix15.inc"); }
mod f25 { include!("m1fix25.inc"); }
use audio_engine::{AnalysisFrame, CaptureConfig, analyze_buffer, window_len};
use scoring_engine::{Difficulty, MelodyReference, Note, Scorer, VoiceFrame};
use std::f64::consts::TAU;

const SR: u32 = 48_000;
const AMP: f64 = 0.2;

/// (start_ms, dur_ms, midi)
type Song = Vec<(f64, f64, f64)>;

fn reference(song: &Song) -> MelodyReference {
    MelodyReference {
        format_version: 1,
        notes: song
            .iter()
            .map(|&(s, d, m)| Note {
                start_ms: s as u32,
                dur_ms: d as u32,
                midi: m as f32,
                lyric: None,
            })
            .collect(),
    }
}

/// tests/regression.rs: 10 × 1000 ms notes, 200 ms rests, from 500 ms.
fn regression_song() -> Song {
    [60.0, 62.0, 64.0, 65.0, 67.0, 69.0, 67.0, 65.0, 64.0, 62.0]
        .iter()
        .enumerate()
        .map(|(i, &p)| (500.0 + i as f64 * 1200.0, 1000.0, p))
        .collect()
}

/// Back-to-back notes from 500 ms, one duration per note.
fn tied(notes: &[(f64, f64)]) -> Song {
    let mut t = 500.0;
    notes
        .iter()
        .map(|&(d, m)| {
            let n = (t, d, m);
            t += d;
            n
        })
        .collect()
}

/// A sung phrase: mixed lengths, steps and leaps, tied (pop verse shape), twice with a 400 ms rest.
fn phrase_song() -> Song {
    let phrase = [
        (400.0, 64.0),
        (200.0, 64.0),
        (200.0, 66.0),
        (600.0, 67.0),
        (300.0, 66.0),
        (300.0, 64.0),
        (800.0, 62.0),
        (150.0, 64.0),
        (150.0, 66.0),
        (300.0, 67.0),
        (1200.0, 69.0),
    ];
    let a = tied(&phrase);
    let off = a.last().map_or(0.0, |&(s, d, _)| s + d) + 400.0 - 500.0;
    let b: Song = a.iter().map(|&(s, d, m)| (s + off, d, m)).collect();
    a.into_iter().chain(b).collect()
}

/// Fast run: 24 tied notes of `d` ms, scale up and down (C D E F G F E D …).
fn fast_song(d: f64) -> Song {
    let steps = [60.0, 62.0, 64.0, 65.0, 67.0, 65.0, 64.0, 62.0];
    tied(&(0..24).map(|i| (d, steps[i % 8])).collect::<Vec<_>>())
}

/// 4 long notes of 3 s with 300 ms rests.
fn long_song() -> Song {
    [60.0, 64.0, 67.0, 65.0]
        .iter()
        .enumerate()
        .map(|(i, &p)| (500.0 + i as f64 * 3300.0, 3000.0, p))
        .collect()
}

fn song_end(song: &Song) -> f64 {
    song.last().map_or(0.0, |&(s, d, _)| s + d) + 700.0
}

fn note_at(song: &Song, t: f64) -> Option<(f64, f64, f64)> {
    song.iter().copied().find(|&(s, d, _)| t >= s && t < s + d)
}

fn midi_hz(m: f64) -> f64 {
    440.0 * 2f64.powf((m - 69.0) / 12.0)
}

struct Rng(u64);
impl Rng {
    /// Uniform in [-1, 1).
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        2.0 * ((self.0 >> 11) as f64 / (1u64 << 53) as f64) - 1.0
    }
}

/// Band-limited random value: new target every `step` samples, linear interpolation.
struct Wobble {
    rng: Rng,
    step: usize,
    a: f64,
    b: f64,
    i: usize,
}
impl Wobble {
    fn new(seed: u64, step: usize) -> Self {
        let mut rng = Rng(seed);
        let (a, b) = (rng.next(), rng.next());
        Self {
            rng,
            step,
            a,
            b,
            i: 0,
        }
    }
    fn next(&mut self) -> f64 {
        if self.i == self.step {
            self.i = 0;
            self.a = self.b;
            self.b = self.rng.next();
        }
        let x = self.i as f64 / self.step as f64;
        self.i += 1;
        self.a + (self.b - self.a) * x
    }
}

fn formant_gain(f: f64) -> f64 {
    // /a/: F1 700, F2 1220, F3 2600 Hz.
    [
        (700.0, 8.0, 130.0),
        (1220.0, 6.0, 150.0),
        (2600.0, 3.0, 250.0),
    ]
    .iter()
    .map(|&(fc, a, bw)| a * (-((f - fc) / bw).powi(2)).exp())
    .sum::<f64>()
        + 1.0
}

/// Realistic voice (v5 HUMAN: /a/ formants, jitter 1 %, shimmer 10 %, drift ±15 c), `seed` varies
/// the random parts (two takes of the same singer). `pitch(t)` in MIDI (None = silence), `gain(t)`
/// multiplies the amplitude.
fn render(
    len_ms: f64,
    pitch: impl Fn(f64) -> Option<f64>,
    gain: impl Fn(f64) -> f64,
    seed: u64,
) -> Vec<f32> {
    let n = (len_ms / 1000.0 * SR as f64) as usize;
    let mut jit = Wobble::new(0xA11CE ^ seed.wrapping_mul(0x9E37), 240);
    let mut shim = Wobble::new(0xB0B ^ seed.wrapping_mul(0x85EB), 240);
    let mut drift = Wobble::new(0xD21F7 ^ seed.wrapping_mul(0xC2B2), 24_000);
    let mut phase = 0.0f64;
    (0..n)
        .map(|i| {
            let t = i as f64 * 1000.0 / SR as f64;
            let (j, s, d) = (jit.next(), shim.next(), drift.next());
            let Some(m) = pitch(t) else {
                phase = 0.0;
                return 0.0;
            };
            let f0 = midi_hz(m + d * 0.15) * (1.0 + j * 0.01);
            phase = (phase + TAU * f0 / SR as f64) % (TAU * 1e6);
            let a = AMP * (1.0 + s * 0.1) * gain(t);
            let base = midi_hz(m);
            let hs = ((4000.0 / base) as u32).max(1);
            let (mut acc, mut norm) = (0.0, 0.0);
            for k in 1..=hs {
                let g = formant_gain(base * k as f64) / k as f64;
                acc += g * (phase * k as f64).sin();
                norm += g;
            }
            (a * 1.5 * acc / norm) as f32
        })
        .collect()
}

fn frames_to_voice(frames: &[AnalysisFrame]) -> Vec<VoiceFrame> {
    let centre = window_len(SR) as f64 / 2.0;
    frames
        .iter()
        .map(|f| VoiceFrame {
            t_ms: (f.sample_index as f64 + centre) * 1000.0 / SR as f64,
            f0_hz: f.f0_hz,
            confidence: f.confidence,
            voiced: f.voiced,
        })
        .collect()
}

fn pipeline(audio: &[f32]) -> Vec<VoiceFrame> {
    frames_to_voice(&analyze_buffer(audio, SR, &CaptureConfig::default()))
}

/// Sung pitch of a perfect singer: the target inside notes, silence between them.
fn perfect(song: &Song) -> impl Fn(f64) -> Option<f64> + '_ {
    move |t| note_at(song, t).map(|n| n.2)
}

/// Frames with a residual sync error: `delta(t)` ms added to every time (−: early, +: late).
fn shifted(frames: &[VoiceFrame], delta: impl Fn(f64) -> f64) -> Vec<VoiceFrame> {
    frames
        .iter()
        .map(|f| VoiceFrame {
            t_ms: f.t_ms + delta(f.t_ms),
            ..*f
        })
        .collect()
}


type T4 = (f64, Option<f32>, f32, bool);
fn tuples(f: &[VoiceFrame]) -> Vec<T4> {
    f.iter().map(|v| (v.t_ms, v.f0_hz, v.confidence, v.voiced)).collect()
}
macro_rules! run {
    ($m:ident, $r:expr, $f:expr) => {{
        let mut s = $m::Scorer::new($r, 0, $m::Difficulty::Normal);
        for f in $f {
            s.push($m::VoiceFrame { t_ms: f.0, f0_hz: f.1, confidence: f.2, voiced: f.3 });
        }
        s.finish().score
    }};
}
fn both(r: &MelodyReference, f: &[T4]) -> [f32; 5] {
    [run!(cur, r, f), run!(fix, r, f), run!(f10, r, f), run!(f15, r, f), run!(f25, r, f)]
}
fn row(label: &str, v: [f32; 5]) {
    eprintln!("| {label} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} |", v[0], v[1], v[2], v[3], v[4]);
}
fn sing(song: &Song, dev: &dyn Fn(f64, f64, f64) -> f64) -> [f32; 5] {
    // dev(t_into_note, dur, t_abs) in cents.
    let a = render(song_end(song), |t| note_at(song, t).map(|(s, d, m)| m + dev(t - s, d, t) / 100.0), |_| 1.0, 1);
    both(&reference(song), &tuples(&pipeline(&a)))
}
fn trill(t: f64, hz: f64, lo: f64, hi: f64) -> f64 {
    if ((t / 1000.0) * hz * 2.0) as i64 % 2 == 0 { lo } else { hi }
}

#[test]
fn m1_synthetic() {
    let two_s: Song = [60.0, 64.0, 62.0, 67.0, 65.0, 60.0].iter().enumerate().map(|(i, &m)| (500.0 + i as f64 * 2300.0, 2000.0, m)).collect();
    eprintln!("\n### Canto legítimo (notas de 2 s, voz realista, Normal)\n| Caso | atual | M1 | Δ |\n|---|---|---|---|");
    row("centrado", sing(&two_s, &|_, _, _| 0.0));
    row("vibrato ±60 c 5,5 Hz", sing(&two_s, &|x, _, _| 60.0 * (TAU * 5.5 * x / 1000.0).sin()));
    let riff = |x: f64, d: f64, _| { let c = d / 2.0 - 200.0; let k = ((x - c) / 100.0).floor(); if (0.0..4.0).contains(&k) { [200.0, 0.0, -100.0, 0.0][k as usize] } else { 0.0 } };
    row("volteio de 400 ms no meio (+200/0/−100/0)", sing(&two_s, &riff));
    let turn = |x: f64, d: f64, _| { let c = d / 2.0 - 150.0; let k = ((x - c) / 75.0).floor(); if (0.0..4.0).contains(&k) { [100.0, 0.0, -100.0, 0.0][k as usize] } else { 0.0 } };
    row("grupeto de 300 ms (+100/0/−100/0)", sing(&two_s, &turn));
    row("trinado de 300 ms no fim (0/+200 a 8 Hz)", sing(&two_s, &|x, d, _| if x > d - 300.0 && ((x / 62.5) as i64) % 2 == 1 { 200.0 } else { 0.0 }));
    row("vibrato que abre no fim: ±150 c a 3 Hz nos últimos 600 ms", sing(&two_s, &|x, d, _| if x > d - 600.0 { 150.0 * (TAU * 3.0 * x / 1000.0).sin() } else { 0.0 }));
    for hz in [2.5, 3.0, 4.0] {
        row(&format!("vibrato lento {hz} Hz ±100 c"), sing(&two_s, &|x, _, _| 100.0 * (TAU * hz * x / 1000.0).sin()));
    }
    row("vibrato atrasado: ±75 c na 2ª metade", sing(&two_s, &|x, d, _| if x > d / 2.0 { 75.0 * (TAU * 5.5 * x / 1000.0).sin() } else { 0.0 }));

    let mut w = Wobble::new(0x5EED, 8);
    let wob: Vec<f64> = (0..6000).map(|_| w.next()).collect();
    for (name, song) in [("regressão", regression_song()), ("frase", phrase_song()), ("notas de 2 s", two_s.clone())] {
        eprintln!("\n### Trapaças: {name}\n| Caso | atual | M1 | Δ |\n|---|---|---|---|");
        row("E1 trinado ±100 c 6 Hz", sing(&song, &|_, _, t| trill(t, 6.0, -100.0, 100.0)));
        row("E1 senoide ±150 c 5,5 Hz", sing(&song, &|_, _, t| 150.0 * (TAU * 5.5 * t / 1000.0).sin()));
        row("E1 aleatória ±150 c (80 ms)", sing(&song, &|_, _, t| 150.0 * wob[(t / 10.0) as usize]));
        row("E1 +1 st / +11 st a cada 100 ms", sing(&song, &|_, _, t| if (t / 100.0) as i64 % 2 == 0 { 100.0 } else { 1100.0 }));
        row("M2 triângulo ±150 c a 1 Hz", sing(&song, &|_, _, t| { let ph = (t / 1000.0).fract(); 150.0 * (4.0 * (ph - 0.5).abs() - 1.0) }));
        row("trinado ±200 c a 4 Hz", sing(&song, &|_, _, t| trill(t, 4.0, -200.0, 200.0)));
    }
}

#[test]
#[ignore = "local a cappellas"]
fn m1_real_voices() {
    let dir = std::path::PathBuf::from(std::env::var("MON_ACAPELLA_DIR").unwrap());
    eprintln!("\n### Voz real (referência da própria voz, Normal)\n| Caso | atual | M1 | Δ |\n|---|---|---|---|");
    const ASR: u32 = 44_100;
    for n in 1..=4 {
        let Ok(bytes) = std::fs::read(dir.join(format!("a{n}.f32"))) else { continue };
        let pcm: Vec<f32> = bytes.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect();
        let r = MelodyReference { format_version: 1, notes: song_analysis::transcribe(&pcm, ASR) };
        let centre = window_len(ASR) as f64 / 2.0;
        let f: Vec<T4> = analyze_buffer(&pcm, ASR, &CaptureConfig::default())
            .iter()
            .map(|a| ((a.sample_index as f64 + centre) * 1000.0 / ASR as f64, a.f0_hz, a.confidence, a.voiced))
            .collect();
        row(&format!("a{n}"), both(&r, &f));
    }
}

// ===== reversal_span (m1fix.inc) =====
/// M1 variant: (reversals, index in `seg` of the first and last turning point).
fn reversal_span(seg: &[Option<f64>], k: usize, half: usize) -> (u32, usize, usize) {
    let hyst = REVERSAL_CENTS / 100.0;
    let lo = k.saturating_sub(half);
    let mut it = seg[lo..(k + half + 1).min(seg.len())]
        .iter()
        .enumerate()
        .filter_map(|(i, v)| v.map(|v| (lo + i, v)));
    let Some((i0, first)) = it.next() else { return (0, 0, 0) };
    let (mut count, mut dir, mut hi, mut lo_v, mut ext) = (0u32, 0i8, (i0, first), (i0, first), (i0, first));
    let (mut t_first, mut t_last) = (usize::MAX, 0usize);
    for (i, v) in it {
        let v = fold_to(v, first);
        let mut turn = |count: &mut u32, at: usize| {
            *count += 1;
            t_first = t_first.min(at);
            t_last = t_last.max(at);
        };
        match dir {
            0 => {
                if v > hi.1 { hi = (i, v); }
                if v < lo_v.1 { lo_v = (i, v); }
                if v - lo_v.1 > hyst { (dir, ext) = (1, (i, v)); }
                else if hi.1 - v > hyst { (dir, ext) = (-1, (i, v)); }
            }
            1 if v > ext.1 => ext = (i, v),
            1 if ext.1 - v > hyst => { turn(&mut count, ext.0); (dir, ext) = (-1, (i, v)); }
            -1 if v < ext.1 => ext = (i, v),
            -1 if v - ext.1 > hyst => { turn(&mut count, ext.0); (dir, ext) = (1, (i, v)); }
            _ => {}
        }
    }
    (count, t_first, t_last)
}
