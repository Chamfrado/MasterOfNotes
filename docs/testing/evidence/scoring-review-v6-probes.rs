// ARCHIVED COPY (not compiled). To reproduce: copy to crates/scoring-engine/tests/qa_probe.rs and create
// crates/scoring-engine/tests/old_scorer.inc from `git show ede881c:crates/scoring-engine/src/scorer.rs` (the v5 scorer):
// keep lines 1–730 (drop the #[cfg(test)] module), replace `use crate::MelodyReference` with `use scoring_engine::MelodyReference`,
// `crate::lyrics::` with `scoring_engine::`, and turn `//!` into `//`.

//! QA probes v6 (Agent 4, T-022-02): fairness of the score. `old` = scorer.rs v5 (main @ ede881c)
//! included as a module, `new` = the working copy. MEASUREMENT ONLY, local, not committed in the crate.
//! Run: cargo test -p scoring-engine --test qa_probe -- --nocapture --test-threads=1
//! Report: docs/testing/evidence/scoring-review-v6.md

#[allow(dead_code)]
mod old {
    include!("old_scorer.inc");
}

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

#[derive(Clone, Copy, Debug)]
struct R {
    score: f32,
    p: f32,
    r: f32,
    s: f32,
}

fn score(song: &Song, d: Difficulty, frames: &[VoiceFrame]) -> (R, R) {
    let od = match d {
        Difficulty::Easy => old::Difficulty::Easy,
        Difficulty::Normal => old::Difficulty::Normal,
        Difficulty::Hard => old::Difficulty::Hard,
    };
    let mut a = old::Scorer::new(&reference(song), 0, od);
    let mut b = Scorer::new(&reference(song), 0, d);
    for f in frames {
        a.push(old::VoiceFrame {
            t_ms: f.t_ms,
            f0_hz: f.f0_hz,
            confidence: f.confidence,
            voiced: f.voiced,
        });
        b.push(*f);
    }
    let (x, y) = (a.finish(), b.finish());
    (
        R {
            score: x.score,
            p: x.pitch,
            r: x.rhythm,
            s: x.sustain,
        },
        R {
            score: y.score,
            p: y.pitch,
            r: y.rhythm,
            s: y.sustain,
        },
    )
}

fn sc(song: &Song, frames: &[VoiceFrame]) -> (R, R) {
    score(song, Difficulty::Normal, frames)
}

fn cell(r: &R) -> String {
    format!("{:.1} ({:.2}/{:.2}/{:.2})", r.score, r.p, r.r, r.s)
}

fn row(label: &str, (o, n): (R, R)) {
    eprintln!(
        "| {label} | {} | {} | {:+.1} |",
        cell(&o),
        cell(&n),
        n.score - o.score
    );
}

fn header(title: &str) {
    eprintln!(
        "\n### {title}\n| Caso | v5 score (P/R/S) | v6 score (P/R/S) | Δ |\n|---|---|---|---|"
    );
}

/// (min, max) of the old and the new scores.
fn ranges(rs: &[(R, R)]) -> ((f32, f32), (f32, f32)) {
    let mm = |f: &dyn Fn(&(R, R)) -> f32| {
        rs.iter()
            .map(f)
            .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
    };
    (mm(&|r| r.0.score), mm(&|r| r.1.score))
}

fn range_row(label: &str, rs: &[(R, R)]) {
    let ((a, b), (c, d)) = ranges(rs);
    eprintln!(
        "| **{label}: faixa** | {a:.1}–{b:.1} (Δ {:.1}) | {c:.1}–{d:.1} (Δ {:.1}) | |",
        b - a,
        d - c
    );
}

const DELTAS: [f64; 9] = [-40.0, -30.0, -20.0, -10.0, 0.0, 10.0, 20.0, 30.0, 40.0];

#[test]
fn p1_residual_latency() {
    for (name, song) in [
        ("regressão (1 s, pausas)", regression_song()),
        ("frase (150–1200 ms, ligada)", phrase_song()),
        ("corrida de 150 ms", fast_song(150.0)),
        ("corrida de 100 ms", fast_song(100.0)),
    ] {
        header(&format!(
            "P1 latência residual constante: {name}, cantor perfeito"
        ));
        let f = pipeline(&render(song_end(&song), perfect(&song), |_| 1.0, 1));
        let rs: Vec<_> = DELTAS
            .iter()
            .map(|&d| {
                let r = sc(&song, &shifted(&f, |_| d));
                row(&format!("{d:+.0} ms"), r);
                r
            })
            .collect();
        range_row("±40 ms", &rs);
        // Drift inside the tolerance: the anchor slides 0 → +40 ms over 4 s, then re-anchors (jump back).
        row(
            "serra 0→+40 ms a cada 4 s",
            sc(&song, &shifted(&f, |t| 40.0 * ((t / 4000.0) % 1.0))),
        );
        row(
            "serra 0→−40 ms a cada 4 s",
            sc(&song, &shifted(&f, |t| -40.0 * ((t / 4000.0) % 1.0))),
        );
    }
}

#[test]
fn p2_wide_vibrato_long_notes() {
    let song = long_song();
    header("P2 vibrato em notas de 3 s (pipeline)");
    for (cents, hz) in [
        (0.0, 5.5),
        (50.0, 5.5),
        (100.0, 5.5),
        (120.0, 5.5),
        (130.0, 5.5),
        (150.0, 5.5),
        (200.0, 5.5),
        (100.0, 4.5),
        (130.0, 4.5),
        (100.0, 7.0),
        (130.0, 7.0),
    ] {
        let pitch =
            |t: f64| note_at(&song, t).map(|n| n.2 + cents / 100.0 * (TAU * hz * t / 1000.0).sin());
        row(
            &format!("±{cents:.0} c a {hz} Hz"),
            sc(
                &song,
                &pipeline(&render(song_end(&song), pitch, |_| 1.0, 1)),
            ),
        );
    }
    // Vibrato that starts after a straight onset (classical singers: 300 ms straight, then ±130 c).
    let late = |t: f64| {
        note_at(&song, t).map(|(s, _, m)| {
            let x = ((t - s - 300.0) / 300.0).clamp(0.0, 1.0);
            m + x * 1.3 * (TAU * 5.5 * t / 1000.0).sin()
        })
    };
    row(
        "reto 300 ms, depois ±130 c a 5,5 Hz",
        sc(&song, &pipeline(&render(song_end(&song), late, |_| 1.0, 1))),
    );
}

#[test]
fn p3_short_notes() {
    header("P3 notas curtas (corrida ligada de 24 notas, cantor perfeito, pipeline)");
    for d in [60.0, 80.0, 100.0, 120.0, 150.0, 200.0] {
        let song = fast_song(d);
        let f = pipeline(&render(song_end(&song), perfect(&song), |_| 1.0, 1));
        let rs: Vec<_> = [-40.0, 0.0, 40.0]
            .iter()
            .map(|&x| sc(&song, &shifted(&f, |_| x)))
            .collect();
        row(&format!("{d:.0} ms, 0 ms"), rs[1]);
        row(&format!("{d:.0} ms, −40 ms"), rs[0]);
        row(&format!("{d:.0} ms, +40 ms"), rs[2]);
    }
    // Staccato: the same short notes with 60 ms rests between them.
    header("P3b notas curtas destacadas (pausa de 60 ms)");
    for d in [80.0, 100.0, 120.0] {
        let song: Song = (0..24)
            .map(|i| {
                (
                    500.0 + i as f64 * (d + 60.0),
                    d,
                    [60.0, 62.0, 64.0, 65.0, 67.0, 65.0, 64.0, 62.0][i % 8],
                )
            })
            .collect();
        let f = pipeline(&render(song_end(&song), perfect(&song), |_| 1.0, 1));
        for x in [-40.0, 0.0, 40.0] {
            row(
                &format!("{d:.0} ms, {x:+.0} ms"),
                sc(&song, &shifted(&f, |_| x)),
            );
        }
    }
}

#[test]
fn p4_sustain_falling_at_the_end() {
    for (name, song) in [
        ("regressão (1 s)", regression_song()),
        ("notas de 3 s", long_song()),
    ] {
        header(&format!("P4 sustentação que cai no fim: {name}"));
        let end = song_end(&song);
        let base = sc(&song, &pipeline(&render(end, perfect(&song), |_| 1.0, 1)));
        row("perfeito", base);
        // Pitch sags over the last 25 % of each note.
        for c in [-30.0, -60.0, -100.0] {
            let sag = |t: f64| {
                note_at(&song, t).map(|(s, d, m)| {
                    let x = ((t - s - 0.75 * d) / (0.25 * d)).clamp(0.0, 1.0);
                    m + x * c / 100.0
                })
            };
            row(
                &format!("afinação cai {c:.0} c no último quarto"),
                sc(&song, &pipeline(&render(end, sag, |_| 1.0, 1))),
            );
        }
        // Loudness fades out over the last 30 % (−40 dB at the end).
        let fade = |t: f64| {
            note_at(&song, t).map_or(1.0, |(s, d, _)| {
                let x = ((t - s - 0.7 * d) / (0.3 * d)).clamp(0.0, 1.0);
                10f64.powf(-2.0 * x)
            })
        };
        row(
            "volume cai −40 dB no último 30 %",
            sc(&song, &pipeline(&render(end, perfect(&song), fade, 1))),
        );
        // Stops early: the last 15 % / 30 % of each note silent.
        for k in [0.15, 0.3] {
            let early = |t: f64| {
                note_at(&song, t)
                    .filter(|&(s, d, _)| t < s + (1.0 - k) * d)
                    .map(|n| n.2)
            };
            row(
                &format!("para {:.0} % antes", k * 100.0),
                sc(&song, &pipeline(&render(end, early, |_| 1.0, 1))),
            );
        }
    }
}

#[test]
fn p5_breaths_inside_phrases() {
    let song = phrase_song();
    let end = song_end(&song);
    header("P5 respirações dentro da frase (frase ligada)");
    row(
        "sem respirar",
        sc(&song, &pipeline(&render(end, perfect(&song), |_| 1.0, 1))),
    );
    // Breath = silence cut from the end of the note before a note ≥ 300 ms (where singers breathe).
    for b in [100.0f64, 150.0, 250.0] {
        let breath = |t: f64| {
            let n = note_at(&song, t)?;
            let i = song.iter().position(|&x| x == n)?;
            let before_long = song
                .get(i + 1)
                .is_some_and(|x| x.1 >= 300.0 && (x.0 - (n.0 + n.1)).abs() < 1.0);
            (!(before_long && t >= n.0 + n.1 - b.min(n.1 / 2.0))).then_some(n.2)
        };
        row(
            &format!("respira {b:.0} ms antes de cada nota ≥ 300 ms"),
            sc(&song, &pipeline(&render(end, breath, |_| 1.0, 1))),
        );
    }
    // A breath taken late: it eats the first 150 ms of the next note instead.
    let late = |t: f64| {
        let n = note_at(&song, t)?;
        let i = song.iter().position(|&x| x == n)?;
        let after_breath = i > 0 && n.1 >= 300.0 && i % 3 == 0;
        (!(after_breath && t < n.0 + 150.0)).then_some(n.2)
    };
    row(
        "entra 150 ms atrasado depois de respirar (1 nota em 3)",
        sc(&song, &pipeline(&render(end, late, |_| 1.0, 1))),
    );
}

#[test]
fn p6_octave() {
    for (name, song) in [("regressão", regression_song()), ("frase", phrase_song())] {
        header(&format!("P6 oitava trocada: {name}"));
        let end = song_end(&song);
        for (label, k) in [
            ("na oitava", 0.0),
            ("−12 (homem, melodia de mulher)", -12.0),
            ("+12", 12.0),
            ("−24", -24.0),
        ] {
            let p = |t: f64| note_at(&song, t).map(|n| n.2 + k);
            row(label, sc(&song, &pipeline(&render(end, p, |_| 1.0, 1))));
        }
        // Switches octave halfway through the song, and inside notes (at their middle).
        let half = end / 2.0;
        let mid_song = |t: f64| note_at(&song, t).map(|n| n.2 - if t < half { 12.0 } else { 0.0 });
        row(
            "−12 na 1ª metade, na oitava depois",
            sc(&song, &pipeline(&render(end, mid_song, |_| 1.0, 1))),
        );
        let mid_note = |t: f64| {
            note_at(&song, t).map(|(s, d, m)| m - if t < s + d / 2.0 { 0.0 } else { 12.0 })
        };
        row(
            "desce a oitava no meio de cada nota",
            sc(&song, &pipeline(&render(end, mid_note, |_| 1.0, 1))),
        );
    }
}

#[test]
fn p7_constant_detune() {
    for (name, song) in [
        ("regressão", regression_song()),
        ("frase", phrase_song()),
        ("notas de 3 s", long_song()),
    ] {
        header(&format!("P7 desafinação constante: {name}"));
        let end = song_end(&song);
        for c in [0.0, 15.0, 30.0, -30.0, 45.0] {
            let p = |t: f64| note_at(&song, t).map(|n| n.2 + c / 100.0);
            let f = pipeline(&render(end, p, |_| 1.0, 1));
            for d in [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard] {
                row(&format!("{c:+.0} c, {d:?}"), score(&song, d, &f));
            }
        }
    }
}

/// A take of a singer of a given level on `song`: detune (c), late entry (ms), vibrato (±c), breath
/// cut at the end of notes (ms), scoop into each note (c below, over 80 ms).
#[derive(Clone, Copy)]
struct Singer {
    detune: f64,
    late: f64,
    vibrato: f64,
    breath: f64,
    scoop: f64,
}

fn take(song: &Song, s: Singer, seed: u64) -> Vec<VoiceFrame> {
    let mut rng = Rng(0x5EED ^ seed.wrapping_mul(0x2545F491));
    // Per-note randomness (late entry ±50 %, detune ±50 %), fixed per take.
    let jit: Vec<(f64, f64)> = song.iter().map(|_| (rng.next(), rng.next())).collect();
    let pitch = |t: f64| {
        let i = song.iter().position(|&(st, d, _)| t >= st && t < st + d)?;
        let (st, d, m) = song[i];
        let late = s.late * (1.0 + 0.5 * jit[i].0);
        if t < st + late || t >= st + d - s.breath.min(d / 3.0) {
            // Late entry: still on the previous note (legato) when it is tied, else silent.
            let prev = (i > 0 && t < st + late && (song[i - 1].0 + song[i - 1].1 - st).abs() < 1.0)
                .then(|| song[i - 1].2);
            return prev.map(|p| p + s.detune / 100.0);
        }
        let into = t - st - late;
        let scoop = s.scoop / 100.0 * (1.0 - into / 80.0).max(0.0);
        let vib = s.vibrato / 100.0 * (TAU * 5.5 * t / 1000.0).sin();
        Some(m + s.detune * (1.0 + 0.5 * jit[i].1) / 100.0 - scoop + vib)
    };
    pipeline(&render(song_end(song), pitch, |_| 1.0, seed))
}

#[test]
fn p8_perfect_versus_almost() {
    let levels = [
        (
            "perfeito",
            Singer {
                detune: 0.0,
                late: 0.0,
                vibrato: 0.0,
                breath: 0.0,
                scoop: 0.0,
            },
        ),
        (
            "profissional (vibrato ±60, entra 30 ms depois)",
            Singer {
                detune: 0.0,
                late: 30.0,
                vibrato: 60.0,
                breath: 80.0,
                scoop: 0.0,
            },
        ),
        (
            "quase (+15 c, entra 60 ms depois, scoop 50 c)",
            Singer {
                detune: 15.0,
                late: 60.0,
                vibrato: 40.0,
                breath: 120.0,
                scoop: 50.0,
            },
        ),
        (
            "bom amador (+30 c, 100 ms, scoop 100 c)",
            Singer {
                detune: 30.0,
                late: 100.0,
                vibrato: 40.0,
                breath: 150.0,
                scoop: 100.0,
            },
        ),
        (
            "amador (+50 c, 150 ms, scoop 150 c)",
            Singer {
                detune: 50.0,
                late: 150.0,
                vibrato: 30.0,
                breath: 200.0,
                scoop: 150.0,
            },
        ),
    ];
    for (name, song) in [("regressão", regression_song()), ("frase", phrase_song())] {
        header(&format!(
            "P8 escala: {name}, 5 execuções por nível (semente e latência ±40 ms variam)"
        ));
        for (label, s) in levels {
            let rs: Vec<_> = (1..=5u64)
                .map(|seed| {
                    let delta = DELTAS[(seed as usize * 2) % 9];
                    sc(&song, &shifted(&take(&song, s, seed), |_| delta))
                })
                .collect();
            let mean = |f: &dyn Fn(&(R, R)) -> f32| rs.iter().map(f).sum::<f32>() / rs.len() as f32;
            let ((a, b), (c, d)) = ranges(&rs);
            eprintln!(
                "| {label} | média {:.1}, {a:.1}–{b:.1} | média {:.1}, {c:.1}–{d:.1} | {:+.1} |",
                mean(&|r| r.0.score),
                mean(&|r| r.1.score),
                mean(&|r| r.1.score) - mean(&|r| r.0.score)
            );
        }
    }
}

#[test]
fn p9_finish_cost() {
    // 5-minute song of tied 300 ms notes, ideal frames (30 000): v5 finish vs v6 finish.
    let song = tied(
        &(0..1000)
            .map(|i| (300.0, 60.0 + (i % 7) as f64))
            .collect::<Vec<_>>(),
    );
    let frames: Vec<VoiceFrame> = (0..(song_end(&song) / 10.0) as usize)
        .map(|i| {
            let t = i as f64 * 10.0;
            let m = note_at(&song, t).map(|n| n.2 + 0.3 * (TAU * 5.5 * t / 1000.0).sin());
            VoiceFrame {
                t_ms: t,
                f0_hz: m.map(|m| midi_hz(m) as f32),
                confidence: 0.9,
                voiced: m.is_some(),
            }
        })
        .collect();
    let mut a = old::Scorer::new(&reference(&song), 0, old::Difficulty::Normal);
    let mut b = Scorer::new(&reference(&song), 0, Difficulty::Normal);
    for f in &frames {
        a.push(old::VoiceFrame {
            t_ms: f.t_ms,
            f0_hz: f.f0_hz,
            confidence: f.confidence,
            voiced: f.voiced,
        });
        b.push(*f);
    }
    let t = std::time::Instant::now();
    let x = a.finish();
    let ta = t.elapsed();
    let t = std::time::Instant::now();
    let y = b.finish();
    let tb = t.elapsed();
    eprintln!(
        "\n### P9 custo do finish (5 min, 1000 notas)\n| v5 | {ta:?} ({:.1}) |\n| v6 | {tb:?} ({:.1}) |",
        x.score, y.score
    );
}
