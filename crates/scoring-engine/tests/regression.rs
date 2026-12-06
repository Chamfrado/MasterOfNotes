//! SPEC-006 acceptance table (v1 rows + v2 targets), run through the full
//! pipeline: synthetic audio → audio_engine::analyze_buffer → Scorer (Normal
//! unless stated). All audio is generated in code.
//!
//! Voice model and several hard cases come from Agent 4's QA probes
//! (docs/testing/evidence/scoring-review.md, `qa_probe.rs` on agent-4/work).
//!
//! `golden_results_are_exact` pins the exact `ScoreResult` of representative
//! fixtures (A7): if it fails, the algorithm's output changed — bump
//! `ALGORITHM_VERSION`, update SPEC-006 and the golden values together.
//!
//! Print the measured numbers (copied into docs/testing/scoring-accuracy.md):
//! `cargo test -p scoring-engine --test regression -- --nocapture --test-threads=1`

use audio_engine::{CaptureConfig, analyze_buffer, window_len};
use scoring_engine::{
    ALGORITHM_VERSION, Difficulty, MelodyReference, Note, SYNC_TOLERANCE_MS, ScoreResult, Scorer,
    VoiceFrame, segment_notes,
};
use std::f64::consts::TAU;

const SR: u32 = 48_000;
/// Voice peak amplitude (sine RMS ≈ −17 dBFS).
const AMP: f64 = 0.2;
const TAIL_MS: f64 = 700.0;

/// (start_ms, dur_ms, midi)
type Song = Vec<(f64, f64, f64)>;

/// 10 notes of 1000 ms separated by 200 ms rests from 500 ms: C4 D4 E4 F4 G4 A4 G4 F4 E4 D4.
fn regression_song() -> Song {
    [60.0, 62.0, 64.0, 65.0, 67.0, 69.0, 67.0, 65.0, 64.0, 62.0]
        .iter()
        .enumerate()
        .map(|(i, &m)| (500.0 + i as f64 * 1200.0, 1000.0, m))
        .collect()
}

/// Tied notes (no rests) from 500 ms.
fn tied(pitches: &[f64], dur: f64) -> Song {
    pitches
        .iter()
        .enumerate()
        .map(|(i, &m)| (500.0 + i as f64 * dur, dur, m))
        .collect()
}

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

fn song_end(song: &Song) -> f64 {
    song.last().map_or(0.0, |&(s, d, _)| s + d) + TAIL_MS
}

/// Pitch of the note sounding at `t`.
fn at(song: &Song, t: f64) -> Option<f64> {
    song.iter()
        .find(|&&(s, d, _)| t >= s && t < s + d)
        .map(|n| n.2)
}

fn midi_hz(m: f64) -> f64 {
    440.0 * 2f64.powf((m - 69.0) / 12.0)
}

/// Fixed-seed xorshift, uniform in [-1, 1).
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        2.0 * ((self.0 >> 11) as f64 / (1u64 << 53) as f64) - 1.0
    }
}

/// Band-limited random value: new target every `step` samples, linear in between.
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

#[derive(Clone, Copy)]
struct Voice {
    /// Harmonics with 1/k amplitude (1 = sine). Ignored when `formants`.
    harmonics: u32,
    /// Vowel /a/ formant envelope over harmonics up to 4 kHz.
    formants: bool,
    /// Relative f0 perturbation (~5 ms), e.g. 0.01 = ±1%.
    jitter: f64,
    /// Relative amplitude perturbation (~5 ms).
    shimmer: f64,
    /// Slow pitch drift amplitude in cents (~0.5 s).
    drift_cents: f64,
    /// Breath noise while voiced, SNR in dB.
    breath_snr_db: Option<f64>,
}

const SINE: Voice = Voice {
    harmonics: 1,
    formants: false,
    jitter: 0.0,
    shimmer: 0.0,
    drift_cents: 0.0,
    breath_snr_db: None,
};
const HUMAN: Voice = Voice {
    harmonics: 1,
    formants: true,
    jitter: 0.01,
    shimmer: 0.1,
    drift_cents: 15.0,
    breath_snr_db: None,
};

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

/// Renders `pitch(t)` (MIDI, `None` = silence) for `len_ms`. Continuous phase.
fn render(len_ms: f64, pitch: impl Fn(f64) -> Option<f64>, amp: f64, v: Voice) -> Vec<f32> {
    let n = (len_ms / 1000.0 * SR as f64) as usize;
    let (mut jit, mut shim, mut drift) = (
        Wobble::new(0xA11CE, 240),
        Wobble::new(0xB0B, 240),
        Wobble::new(0xD21F7, 24_000),
    );
    let mut phase = 0.0f64;
    let mut voiced = vec![false; n];
    let mut out: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 * 1000.0 / SR as f64;
            let (j, s, d) = (jit.next(), shim.next(), drift.next());
            let Some(m) = pitch(t) else {
                phase = 0.0;
                return 0.0;
            };
            voiced[i] = true;
            let f0 = midi_hz(m + d * v.drift_cents / 100.0) * (1.0 + j * v.jitter);
            phase = (phase + TAU * f0 / SR as f64) % (TAU * 1e6);
            let a = amp * (1.0 + s * v.shimmer);
            let (mut acc, mut norm) = (0.0, 0.0);
            let hs = if v.formants {
                ((4000.0 / midi_hz(m)) as u32).max(1)
            } else {
                v.harmonics
            };
            for k in 1..=hs {
                let g = if v.formants {
                    formant_gain(midi_hz(m) * k as f64)
                } else {
                    1.0
                } / k as f64;
                acc += g * (phase * k as f64).sin();
                norm += g;
            }
            a * acc / norm
        })
        .collect();
    if let Some(snr) = v.breath_snr_db {
        let vs: Vec<f64> = out
            .iter()
            .zip(&voiced)
            .filter(|(_, v)| **v)
            .map(|(s, _)| *s)
            .collect();
        let rms = (vs.iter().map(|s| s * s).sum::<f64>() / vs.len().max(1) as f64).sqrt();
        let a = rms * 10f64.powf(-snr / 20.0) * 3f64.sqrt();
        let mut rng = Rng(0xB2EA7);
        for (s, v) in out.iter_mut().zip(&voiced) {
            if *v {
                *s += a * rng.next();
            }
        }
    }
    out.into_iter().map(|s| s as f32).collect()
}

fn score_with(song: &Song, d: Difficulty, samples: &[f32]) -> ScoreResult {
    let frames = analyze_buffer(samples, SR, &CaptureConfig::default());
    let centre = window_len(SR) as f64 / 2.0;
    let mut scorer = Scorer::new(&reference(song), 0, d);
    for f in frames {
        scorer.push(VoiceFrame {
            t_ms: (f.sample_index as f64 + centre) * 1000.0 / SR as f64,
            f0_hz: f.f0_hz,
            confidence: f.confidence,
            voiced: f.voiced,
        });
    }
    scorer.finish()
}

fn score(song: &Song, samples: &[f32]) -> ScoreResult {
    score_with(song, Difficulty::Normal, samples)
}

/// Sings `song` through `pitch(song, t)` with the sine voice.
fn sing(song: &Song, pitch: impl Fn(f64) -> Option<f64>) -> ScoreResult {
    score(song, &render(song_end(song), pitch, AMP, SINE))
}

fn report(case: &str, r: &ScoreResult) {
    eprintln!(
        "| {case} | {:.1} | {:.3} | {:.3} | {:.3} | {}/{} |",
        r.score, r.pitch, r.rhythm, r.sustain, r.notes_hit, r.notes_total
    );
}

fn siren(t: f64) -> Option<f64> {
    let x = (t % 400.0) / 400.0;
    Some(60.0 + 12.0 * (1.0 - (2.0 * x - 1.0).abs()))
}

// ---------- v1 table (still valid) ----------

#[test]
fn perfect_sine_scores_at_least_98() {
    let s = regression_song();
    let r = sing(&s, |t| at(&s, t));
    report("Perfeito (senoide)", &r);
    assert!(r.score >= 98.0, "{r:?}");
    assert_eq!(r.notes_hit, 10);
    assert_eq!(r.algorithm_version, ALGORITHM_VERSION);
}

#[test]
fn perfect_one_octave_below_scores_at_least_98() {
    let s = regression_song();
    let r = sing(&s, |t| at(&s, t).map(|m| m - 12.0));
    report("Perfeito uma oitava abaixo", &r);
    assert!(r.score >= 98.0, "{r:?}");
}

#[test]
fn plus_100_cents_gives_half_pitch() {
    let s = regression_song();
    let r = sing(&s, |t| at(&s, t).map(|m| m + 1.0));
    report("+100 cents constante", &r);
    assert!((0.45..=0.55).contains(&r.pitch), "{r:?}");
}

#[test]
fn plus_200_cents_scores_zero_pitch() {
    let s = regression_song();
    let r = sing(&s, |t| at(&s, t).map(|m| m + 2.0));
    report("+200 cents constante", &r);
    assert_eq!(r.pitch, 0.0, "{r:?}");
    assert!(r.score <= 25.0, "{r:?}");
}

#[test]
fn silence_scores_zero() {
    let s = regression_song();
    let r = sing(&s, |_| None);
    report("Silêncio", &r);
    assert_eq!(r.score, 0.0, "{r:?}");
}

#[test]
fn white_noise_scores_at_most_5() {
    let s = regression_song();
    let n = (song_end(&s) / 1000.0 * SR as f64) as usize;
    let mut rng = Rng(0x5EED);
    let noise: Vec<f32> = (0..n).map(|_| (0.3 * rng.next()) as f32).collect();
    let r = score(&s, &noise);
    report("Ruído branco", &r);
    assert!(r.score <= 5.0, "{r:?}");
}

#[test]
fn delay_of_200ms_costs_rhythm_not_pitch() {
    // v6: a delay held through the whole run is forgiven up to the sync tolerance
    // (40 ms, the anchor's error); the target is for 200 ms beyond it.
    let s = regression_song();
    let r = sing(&s, |t| at(&s, t - 200.0 - SYNC_TOLERANCE_MS));
    report("Atraso de 200 ms", &r);
    assert!((0.3..=0.6).contains(&r.rhythm), "{r:?}");
    assert!(r.pitch >= 0.7, "{r:?}");
}

#[test]
fn one_of_ten_notes_scores_at_most_15() {
    let s = regression_song();
    let r = sing(&s, |t| at(&s, t).filter(|_| t < 1500.0));
    report("Só 1 de 10 notas cantada", &r);
    assert!(r.score <= 15.0, "{r:?}");
    assert_eq!(r.notes_hit, 1);
}

#[test]
fn four_times_louder_is_identical() {
    let s = regression_song();
    let base = render(song_end(&s), |t| at(&s, t), AMP, SINE);
    let loud: Vec<f32> = base.iter().map(|x| x * 4.0).collect();
    let (a, b) = (score(&s, &base), score(&s, &loud));
    report("Perfeito com volume 4×", &b);
    assert_eq!(a, b);
}

#[test]
fn vibrato_50_cents_6hz_scores_at_least_90() {
    let s = regression_song();
    let r = sing(&s, |t| {
        at(&s, t).map(|m| m + 0.5 * (TAU * 6.0 * t / 1000.0).sin())
    });
    report("Vibrato ±50 cents a 6 Hz", &r);
    assert!(r.score >= 90.0, "{r:?}");
}

#[test]
fn voice_with_accompaniment_at_minus_12db_scores_at_least_85() {
    // Voice-like tone + major triad one octave below the current note, held
    // through the following rest, total RMS 12 dB below the voice.
    let s = regression_song();
    let end = song_end(&s);
    let voice_tone = Voice {
        harmonics: 8,
        ..SINE
    };
    let voice = render(end, |t| at(&s, t), AMP, voice_tone);
    let voiced: Vec<f64> = voice
        .iter()
        .filter(|x| **x != 0.0)
        .map(|&x| x as f64)
        .collect();
    let voice_rms = (voiced.iter().map(|x| x * x).sum::<f64>() / voiced.len() as f64).sqrt();
    let chord_amp = voice_rms * 10f64.powf(-12.0 / 20.0) / 1.5f64.sqrt();
    let chord_root = |t: f64| s.iter().rev().find(|n| t >= n.0).map(|n| n.2 - 12.0);
    let parts: Vec<Vec<f32>> = [0.0, 4.0, 7.0]
        .iter()
        .map(|&iv| render(end, |t| chord_root(t).map(|m| m + iv), chord_amp, SINE))
        .collect();
    let mix: Vec<f32> = (0..voice.len())
        .map(|i| voice[i] + parts.iter().map(|p| p[i]).sum::<f32>())
        .collect();
    let r = score(&s, &mix);
    report("Voz + acompanhamento a −12 dB", &r);
    assert!(r.score >= 85.0, "{r:?}");
}

#[test]
fn glissando_of_80ms_into_each_note_scores_at_least_92() {
    let s = regression_song();
    let r = sing(&s, |t| {
        let i = s.iter().position(|&(st, d, _)| t >= st && t < st + d)?;
        let from = s[i.saturating_sub(1)].2;
        let x = ((t - s[i].0) / 80.0).min(1.0);
        Some(from + (s[i].2 - from) * x)
    });
    report("Perfeito com glissando de 80 ms entre notas", &r);
    assert!(r.score >= 92.0, "{r:?}");
}

// ---------- v2 targets (SPEC-006 "Algoritmo v2") ----------

#[test]
fn a1_tied_repeated_and_semitone_notes_keep_rhythm() {
    for (label, pitches) in [
        (
            "A1 ligadas repetidas aos pares",
            vec![60.0, 60.0, 62.0, 62.0, 64.0, 64.0, 62.0, 62.0, 60.0, 60.0],
        ),
        (
            "A1 ligadas em semitons alternados",
            vec![60.0, 61.0, 60.0, 61.0, 60.0, 61.0, 60.0, 61.0, 60.0, 61.0],
        ),
        (
            "A1 ligadas, tons distintos",
            vec![60.0, 62.0, 64.0, 62.0, 60.0, 62.0, 64.0, 62.0, 60.0, 62.0],
        ),
    ] {
        let s = tied(&pitches, 500.0);
        let r = sing(&s, |t| at(&s, t));
        report(label, &r);
        assert!(r.rhythm >= 0.95, "{label}: {r:?}");
        assert!(r.score >= 95.0, "{label}: {r:?}");
    }
}

#[test]
fn a3_early_and_late_cost_the_same_rhythm() {
    // Notes 1000 ms apart from rests of 400 ms so the ±300 ms window is not clipped.
    let s: Song = [60.0, 62.0, 64.0, 65.0, 67.0]
        .iter()
        .enumerate()
        .map(|(i, &m)| (500.0 + i as f64 * 1400.0, 1000.0, m))
        .collect();
    // v6: shifts beyond the 40 ms sync tolerance (the run-wide offset it forgives).
    for shift in [100.0, 200.0, 300.0] {
        let late = sing(&s, |t| at(&s, t - shift - SYNC_TOLERANCE_MS));
        let early = sing(&s, |t| at(&s, t + shift + SYNC_TOLERANCE_MS));
        report(&format!("A3 atrasado {shift} ms"), &late);
        report(&format!("A3 adiantado {shift} ms"), &early);
        assert!(
            (late.rhythm - early.rhythm).abs() <= 0.06,
            "{shift}: {late:?} vs {early:?}"
        );
    }
    // Entering early and holding to the end no longer escapes the rhythm penalty.
    let hold = sing(&s, |t| {
        s.iter()
            .find(|&&(st, d, _)| t >= st - 190.0 - SYNC_TOLERANCE_MS && t < st + d)
            .map(|n| n.2)
    });
    report("A3 entra 190 ms antes e segura", &hold);
    assert!(hold.rhythm <= 0.6, "{hold:?}");
}

/// A4 as revised by T-022-18 (was "+90 c ≤ 40"): a constant semitone is charged
/// by pitch, not by rhythm and sustain too, and lands at 45–55 on Normal.
#[test]
fn a4_constant_semitone_scores_45_to_55() {
    let s = regression_song();
    for c in [50.0, 75.0, 90.0, 100.0, 125.0] {
        let r = sing(&s, |t| at(&s, t).map(|m| m + c / 100.0));
        report(&format!("A4 +{c} cents constante"), &r);
        if c == 100.0 {
            assert!((45.0..=55.0).contains(&r.score), "{r:?}");
        }
    }
}

#[test]
fn a5_siren_scores_at_most_15() {
    let s = regression_song();
    let r = sing(&s, siren);
    report("A5 sirene de 1 oitava, período 400 ms", &r);
    assert!(r.score <= 15.0, "{r:?}");
}

/// A5 "nota fixa ≤ 15" is NOT met by design: a drone on E4 genuinely sings the two
/// E4 notes of the song (20% of its duration). Measured and reported, not asserted
/// (see docs/testing/scoring-accuracy.md).
#[test]
fn a5_fixed_note_is_measured() {
    let s = regression_song();
    let best = (0..12)
        .map(|pc| (pc, sing(&s, |_| Some(60.0 + pc as f64))))
        .max_by(|a, b| a.1.score.total_cmp(&b.1.score));
    if let Some((pc, r)) = best {
        report(&format!("A5 nota fixa contínua (melhor: +{pc} st)"), &r);
        assert!(r.score <= 25.0, "{r:?}");
    }
}

#[test]
fn a6_short_tied_notes() {
    let pitches: Vec<f64> = (0..20)
        .map(|i| if i % 2 == 0 { 60.0 } else { 64.0 })
        .collect();
    for (dur, min) in [(30.0, 0.0), (50.0, 85.0), (100.0, 92.0), (250.0, 95.0)] {
        let s = tied(&pitches, dur);
        let r = sing(&s, |t| at(&s, t));
        report(&format!("A6 notas ligadas de {dur} ms"), &r);
        assert!(r.score >= min, "{dur} ms: {r:?}");
    }
}

#[test]
fn a9_realistic_voice_in_three_registers() {
    let base = regression_song();
    for (reg, shift) in [("grave", -12.0), ("médio", 0.0), ("agudo", 12.0)] {
        let s: Song = base.iter().map(|&(st, d, m)| (st, d, m + shift)).collect();
        for (label, v) in [
            ("voz humana", HUMAN),
            (
                "voz humana + sopro SNR 10 dB",
                Voice {
                    breath_snr_db: Some(10.0),
                    ..HUMAN
                },
            ),
        ] {
            let audio = render(song_end(&s), |t| at(&s, t), AMP, v);
            for d in [Difficulty::Normal, Difficulty::Hard] {
                let r = score_with(&s, d, &audio);
                report(&format!("A9 {label}, {reg}, {d:?}"), &r);
                assert!(r.score >= 95.0, "{label} {reg} {d:?}: {r:?}");
            }
        }
    }
}

#[test]
fn a2_guide_vocal_leak_is_measured() {
    // User silent; the mic picks up the video's guide vocal. Not solvable in the
    // scorer: the leak check (T-004-06) makes such runs non-competitive.
    let s = regression_song();
    for atten in [20.0, 30.0, 40.0] {
        let vowel = Voice {
            jitter: 0.0,
            shimmer: 0.0,
            drift_cents: 0.0,
            ..HUMAN
        };
        let audio = render(
            song_end(&s),
            |t| at(&s, t),
            AMP * 10f64.powf(-atten / 20.0),
            vowel,
        );
        report(
            &format!("A2 voz-guia vazando −{atten} dB (informativo)"),
            &score(&s, &audio),
        );
    }
}

#[test]
fn scoring_is_deterministic() {
    let s = regression_song();
    let audio = render(song_end(&s), |t| at(&s, t), AMP, HUMAN);
    assert_eq!(score(&s, &audio), score(&s, &audio));
}

// ---------- v3 targets (SPEC-006 "Algoritmo v3"; probes from scoring-review-v2) ----------

/// The T-003-05 test song (frozen copy): legato, repeated notes, a 150 ms note, a rest, a fifth leap.
fn test_song() -> Song {
    let json = include_str!("../../../tests/fixtures/references/test-song.json");
    scoring_engine::parse_reference_json(json)
        .expect("test song")
        .notes
        .iter()
        .map(|n| (n.start_ms as f64, n.dur_ms as f64, n.midi as f64))
        .collect()
}

/// Realistic voice (formants, jitter, shimmer) with drift up to ±`drift` cents,
/// vibrato ±`vib` cents at 5.5 Hz and a constant `bias` (probe P9).
fn amateur(song: &Song, d: Difficulty, drift: f64, vib: f64, bias: f64) -> ScoreResult {
    let v = Voice {
        drift_cents: drift,
        ..HUMAN
    };
    let audio = render(
        song_end(song),
        |t| at(song, t).map(|m| m + (bias + vib * (TAU * 5.5 * t / 1000.0).sin()) / 100.0),
        AMP,
        v,
    );
    score_with(song, d, &audio)
}

/// Scorer only: ideal frames every 10 ms, kept by `keep(index, t)`.
fn ideal(
    song: &Song,
    d: Difficulty,
    keep: impl Fn(usize, f64) -> bool,
    pitch: impl Fn(f64) -> Option<f64>,
) -> ScoreResult {
    let mut s = Scorer::new(&reference(song), 0, d);
    for (i, t) in (0..(song_end(song) / 10.0) as usize).map(|i| (i, i as f64 * 10.0)) {
        if keep(i, t) {
            let m = pitch(t);
            s.push(VoiceFrame {
                t_ms: t,
                f0_hz: m.map(|m| midi_hz(m) as f32),
                confidence: 0.95,
                voiced: m.is_some(),
            });
        }
    }
    s.finish()
}

#[test]
fn n1_vibrato_is_not_detune() {
    for (name, s) in [
        ("regressão", regression_song()),
        ("música de teste", test_song()),
    ] {
        for (vib, min) in [(50.0, 95.0), (75.0, 92.0), (100.0, 88.0)] {
            let r = amateur(&s, Difficulty::Normal, 0.0, vib, 0.0);
            report(
                &format!("N1 voz humana centrada, vibrato ±{vib} c, {name}"),
                &r,
            );
            assert!(r.score >= min, "±{vib} {name}: {r:?}");
            let drifting = amateur(&s, Difficulty::Normal, 25.0, vib, 0.0);
            report(
                &format!("N1 idem com drift ±25 c (informativo), {name}"),
                &drifting,
            );
        }
    }
}

/// Probe P9b: the amateur curve that triggers the tolerance calibration (informative).
#[test]
fn amateur_curve_is_measured() {
    let s = test_song();
    for bias in [0.0, 20.0, 30.0, -40.0] {
        for d in [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard] {
            let r = amateur(&s, d, 20.0, 50.0, bias);
            report(
                &format!("Amador drift ±20 + vibrato ±50, desvio {bias:+} c, {d:?} (informativo)"),
                &r,
            );
        }
    }
}

#[test]
fn n2_frames_that_never_arrived_do_not_count() {
    let s = regression_song();
    let sing = |t: f64| at(&s, t);
    for (pct, thr) in [(5, -0.9), (10, -0.8), (15, -0.7)] {
        let mut rng = Rng(0xD20B + pct);
        let drop: Vec<bool> = (0..2000).map(|_| rng.next() < thr).collect();
        let r = ideal(&s, Difficulty::Normal, |i, _| !drop[i], sing);
        report(
            &format!("N2 ~{pct}% dos frames perdidos, canto perfeito"),
            &r,
        );
        assert_eq!(r.score, 100.0, "{pct}%: {r:?}");
    }
    let burst = ideal(&s, Difficulty::Normal, |_, t| t % 5000.0 >= 200.0, sing);
    report("N2 rajada de 200 ms perdida a cada 5 s", &burst);
    assert!(burst.score >= 99.0, "{burst:?}");
    // Silence that did arrive still counts 0 (A8 stays solved by the training rule).
    let first_100 = ideal(
        &s,
        Difficulty::Normal,
        |_, _| true,
        |t| {
            s.iter()
                .any(|&(st, _, _)| t >= st && t < st + 100.0)
                .then(|| at(&s, t))
                .flatten()
        },
    );
    report(
        "N2 só os 100 ms iniciais cantados, resto calado",
        &first_100,
    );
    assert!(first_100.score <= 20.0, "{first_100:?}");
}

#[test]
fn n3_holding_the_previous_note_costs_like_arriving_late_in_silence() {
    let s = tied(
        &[60.0, 62.0, 64.0, 62.0, 60.0, 62.0, 64.0, 62.0, 60.0, 62.0],
        500.0,
    );
    for hold in [80.0, 150.0] {
        let sung = |held: bool| {
            sing(&s, |t| {
                let i = s.iter().position(|&(st, d, _)| t >= st && t < st + d)?;
                if i > 0 && t < s[i].0 + hold {
                    held.then_some(s[i - 1].2)
                } else {
                    Some(s[i].2)
                }
            })
        };
        let (held, silent) = (sung(true), sung(false));
        report(&format!("N3 segura a nota anterior {hold} ms"), &held);
        report(&format!("N3 calado {hold} ms e entra"), &silent);
        assert!(
            held.score >= silent.score - 3.0,
            "{hold}: {held:?} vs {silent:?}"
        );
    }
}

#[test]
fn n4_short_tied_notes_tolerate_latency_error() {
    let pitches: Vec<f64> = (0..20)
        .map(|i| if i % 2 == 0 { 60.0 } else { 64.0 })
        .collect();
    for (dur, min) in [(50.0, 70.0), (100.0, 85.0), (150.0, 0.0)] {
        let s = tied(&pitches, dur);
        for late in [25.0, 50.0] {
            // The formant voice makes YIN jump octaves on fast changes: the
            // in-note median must keep the pitch class.
            for (voice, v) in [("senoide", SINE), ("voz humana", HUMAN)] {
                let audio = render(song_end(&s), |t| at(&s, t - late), AMP, v);
                let r = score(&s, &audio);
                report(
                    &format!("N4 ligadas de {dur} ms, {late} ms atrasadas, {voice}"),
                    &r,
                );
                if late == 25.0 {
                    assert!(r.score >= min, "{dur} ms {voice}: {r:?}");
                }
            }
        }
    }
}

#[test]
fn a3_short_rests_do_not_cap_the_early_penalty() {
    // The regression song has 200 ms rests: shifting ±300 ms must cost the same.
    let s = regression_song();
    // v6: shifts beyond the 40 ms sync tolerance (the run-wide offset it forgives).
    for shift in [150.0, 200.0, 300.0] {
        let late = sing(&s, |t| at(&s, t - shift - SYNC_TOLERANCE_MS));
        let early = sing(&s, |t| at(&s, t + shift + SYNC_TOLERANCE_MS));
        report(&format!("A3 pausas de 200 ms, atrasado {shift} ms"), &late);
        report(
            &format!("A3 pausas de 200 ms, adiantado {shift} ms"),
            &early,
        );
        assert!(
            (late.rhythm - early.rhythm).abs() <= 0.06,
            "{shift}: {late:?} vs {early:?}"
        );
    }
    // Enters each note `early` ms before its start and holds it to the end,
    // cutting the previous note short when the rest is shorter than that.
    let enter = |early: f64| {
        sing(&s, |t| {
            s.iter()
                .rev()
                .find(|&&(st, d, _)| t >= st - early && t < st + d)
                .map(|n| n.2)
        })
    };
    let (e190, e400) = (enter(190.0 + SYNC_TOLERANCE_MS), enter(400.0));
    report("A3 pausas de 200 ms, entra 190 ms antes e segura", &e190);
    report(
        "A3 pausas de 200 ms, entra 400 ms antes (corta a anterior)",
        &e400,
    );
    assert!((0.4..=0.6).contains(&e190.rhythm), "{e190:?}");
    assert!(e400.rhythm <= 0.05, "{e400:?}");
    // Rests ≤ 105 ms: filling the rest with the next note is an early entry.
    let short: Song = [60.0, 62.0, 64.0, 65.0, 67.0]
        .iter()
        .enumerate()
        .map(|(i, &m)| (500.0 + i as f64 * 1100.0, 1000.0, m))
        .collect();
    let late = sing(&short, |t| at(&short, t - 200.0 - SYNC_TOLERANCE_MS));
    let early = sing(&short, |t| at(&short, t + 200.0 + SYNC_TOLERANCE_MS));
    report("A3 pausas de 100 ms, atrasado 200 ms", &late);
    report("A3 pausas de 100 ms, adiantado 200 ms", &early);
    assert!(
        (late.rhythm - early.rhythm).abs() <= 0.06,
        "{late:?} vs {early:?}"
    );
}

#[test]
fn a4_constant_detune_on_the_regression_song() {
    // A4 (a)/(b)/(c) with ideal frames on the 10-note song, every cent 0..300.
    let s = regression_song();
    for d in [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard] {
        let curve: Vec<f32> = (0..=300)
            .map(|c| {
                ideal(
                    &s,
                    d,
                    |_, _| true,
                    |t| at(&s, t).map(|m| m + c as f64 / 100.0),
                )
                .score
            })
            .collect();
        let max_jump = (10..curve.len())
            .map(|c| curve[c - 10] - curve[c])
            .fold(0f32, f32::max);
        eprintln!(
            "A4 {d:?}: maior queda em 10 cents = {max_jump:.1}; +100 = {}",
            curve[100]
        );
        assert!(curve.windows(2).all(|w| w[1] <= w[0]), "{d:?} not monotone");
        assert!(max_jump <= 10.0, "{d:?}: {max_jump}");
        if d == Difficulty::Normal {
            assert!((45.0..=55.0).contains(&curve[100]), "+100 = {}", curve[100]);
        }
    }
}

// ---------- v4 targets (SPEC-006 "Algoritmo v4"; probes from scoring-review-v3) ----------

fn trill(t: f64, hz: f64, lo: f64, hi: f64) -> f64 {
    if ((t / 1000.0) * hz * 2.0) as i64 % 2 == 0 {
        lo
    } else {
        hi
    }
}

/// E1 cases: deviation (cents) from the target over time. None of them is a vibrato.
type Deviation = Box<dyn Fn(f64) -> f64>;
/// Pitch offset (cents) by time since the note start (ms).
type Drift = fn(f64) -> f64;

fn e1_cases() -> Vec<(&'static str, Deviation)> {
    let mut w = Wobble::new(0x5EED, 8); // a new random value every 80 ms
    let wob: Vec<f64> = (0..3000).map(|_| w.next()).collect();
    vec![
        (
            "trinado quadrado ±100 c a 6 Hz",
            Box::new(|t| trill(t, 6.0, -100.0, 100.0)),
        ),
        (
            "senoide ±150 c a 5,5 Hz",
            Box::new(|t| 150.0 * (TAU * 5.5 * t / 1000.0).sin()),
        ),
        (
            "aleatória até ±150 c (80 ms)",
            Box::new(move |t| 150.0 * wob[(t / 10.0) as usize]),
        ),
        (
            "alterna +1 st / +11 st a cada 100 ms",
            Box::new(|t| {
                if (t / 100.0) as i64 % 2 == 0 {
                    100.0
                } else {
                    1100.0
                }
            }),
        ),
    ]
}

#[test]
fn e1_oscillating_around_the_target_is_not_singing_it() {
    let s = regression_song();
    for (label, dev) in e1_cases() {
        let pitch = |t: f64| at(&s, t).map(|m| m + dev(t) / 100.0);
        let human = Voice {
            drift_cents: 0.0,
            ..HUMAN
        };
        let r = score(&s, &render(song_end(&s), pitch, AMP, human));
        report(&format!("E1 {label}, voz humana"), &r);
        assert!(r.score <= 50.0, "{label}: {r:?}");
        let r = ideal(&s, Difficulty::Normal, |_, _| true, pitch);
        report(&format!("E1 {label}, frames ideais"), &r);
        assert!(r.score <= 50.0, "{label} (ideal): {r:?}");
    }
}

/// Coordinator check for the E1 terms: legitimate pitch movement inside a note
/// (realistic voice, Normal) must not cost much more than in v3.
#[test]
fn e1_legitimate_movement_is_not_penalised() {
    let ts = test_song();
    let voice = |s: &Song, f: &dyn Fn(f64) -> Option<f64>| {
        score(
            s,
            &render(
                song_end(s),
                f,
                AMP,
                Voice {
                    drift_cents: 0.0,
                    ..HUMAN
                },
            ),
        )
    };
    let vib = |t: f64, a: f64, hz: f64| a * (TAU * hz * t / 1000.0).sin();
    // Scoop: every note starts 150 c low and glides up over 100 ms (+ vibrato ±50).
    let plain = voice(&ts, &|t| at(&ts, t).map(|m| m + vib(t, 50.0, 5.5) / 100.0));
    let scoop = voice(&ts, &|t| {
        let (s0, _, m) = ts
            .iter()
            .copied()
            .find(|&(st, d, _)| t >= st && t < st + d)?;
        Some(m + (-150.0 * (1.0 - ((t - s0) / 100.0).min(1.0)) + vib(t, 50.0, 5.5)) / 100.0)
    });
    report("E1 legítimo: scoop 150 c em 100 ms + vibrato ±50", &scoop);
    assert!(plain.score - scoop.score <= 4.0, "{plain:?} vs {scoop:?}");
    // Slow vibrato: period longer than the 190 ms contour window.
    for hz in [4.0, 4.5] {
        let r = voice(&ts, &|t| at(&ts, t).map(|m| m + vib(t, 75.0, hz) / 100.0));
        report(&format!("E1 legítimo: vibrato lento ±75 c a {hz} Hz"), &r);
        assert!(r.score >= 92.0, "{hz} Hz: {r:?}");
    }
    // Slow drift inside 2 s notes (a tiring amateur).
    let long: Song = [60.0, 62.0, 64.0, 65.0, 67.0, 65.0, 64.0, 62.0]
        .iter()
        .enumerate()
        .map(|(i, &m)| (500.0 + i as f64 * 2200.0, 2000.0, m))
        .collect();
    let drifts: [(&str, Drift); 3] = [
        ("cai 30 c ao longo da nota", |x| -30.0 * x / 2000.0),
        ("ondula ±30 c, período 2 s", |x| {
            30.0 * (TAU * x / 2000.0).sin()
        }),
        ("ondula ±30 c, período 1 s", |x| {
            30.0 * (TAU * x / 1000.0).sin()
        }),
    ];
    for (label, f) in drifts {
        let r = voice(&long, &|t| {
            let (s0, _, m) = long
                .iter()
                .copied()
                .find(|&(st, d, _)| t >= st && t < st + d)?;
            Some(m + f(t - s0) / 100.0)
        });
        report(&format!("E1 legítimo: notas de 2 s, {label}"), &r);
        assert!(r.score >= 94.0, "{label}: {r:?}");
    }
}

/// SPEC-006 v5: single expressive gestures cost at most 2 points more than in
/// v3 (QA probe P17: 2 s notes, realistic voice, the gesture on every note).
#[test]
fn v5_expressive_gestures_are_style_not_error() {
    let long: Song = [60.0, 64.0, 62.0, 67.0, 65.0, 60.0]
        .iter()
        .enumerate()
        .map(|(i, &m)| (500.0 + i as f64 * 2300.0, 2000.0, m))
        .collect();
    let calm = Voice {
        drift_cents: 0.0,
        ..HUMAN
    };
    let irregular: Drift = |x| {
        let rate = 5.5 + 1.5 * (TAU * 0.7 * x / 1000.0).sin();
        let ext = 60.0 + 30.0 * (TAU * 0.4 * x / 1000.0 + 1.0).sin();
        ext * (TAU * rate * x / 1000.0).sin()
    };
    // (label, deviation by time since the note start, v3 score); notes last 2000 ms.
    let gestures: [(&str, Drift, f32); 4] = [
        (
            "scoop lento −100 c em 400 ms",
            |x| -100.0 * (1.0 - (x / 400.0).min(1.0)),
            95.3,
        ),
        (
            "fall −300 c nos últimos 250 ms",
            |x| {
                if x > 1750.0 {
                    -300.0 * (x - 1750.0) / 250.0
                } else {
                    0.0
                }
            },
            88.1,
        ),
        (
            "bend +100 c e volta em 300 ms",
            |x| {
                let d = (x - 1000.0).abs();
                if d < 150.0 {
                    100.0 * (1.0 - d / 150.0)
                } else {
                    0.0
                }
            },
            96.8,
        ),
        ("vibrato irregular 4–7 Hz / 30–90 c", irregular, 98.4),
    ];
    for (label, f, v3) in gestures {
        let audio = render(
            song_end(&long),
            |t| {
                let (s0, _, m) = long
                    .iter()
                    .copied()
                    .find(|&(st, d, _)| t >= st && t < st + d)?;
                Some(m + f(t - s0) / 100.0)
            },
            AMP,
            calm,
        );
        let r = score(&long, &audio);
        report(&format!("v5 gesto: {label} (v3 {v3})"), &r);
        assert!(r.score >= v3 - 2.0, "{label}: {r:?}");
    }
}

// ---------- T-005-07: sung reference capture (segment_notes) ----------

/// Spike metric (docs/research/auto-reference-spike.md): one-to-one matching,
/// onset within ±100 ms and pitch within ±50 c. Returns (correct, generated, truth).
fn note_match(truth: &Song, got: &[Note]) -> (usize, usize, usize) {
    let mut used = vec![false; got.len()];
    let mut correct = 0;
    for &(s, _, m) in truth {
        let best = got
            .iter()
            .enumerate()
            .filter(|(j, g)| {
                !used[*j]
                    && (g.start_ms as f64 - s).abs() <= 100.0
                    && (g.midi as f64 - m).abs() <= 0.5
            })
            .min_by(|a, b| {
                (a.1.start_ms as f64 - s)
                    .abs()
                    .total_cmp(&(b.1.start_ms as f64 - s).abs())
            })
            .map(|(j, _)| j);
        if let Some(j) = best {
            used[j] = true;
            correct += 1;
        }
    }
    (correct, got.len(), truth.len())
}

/// A singer who follows the TRUE melody perfectly, scored against `generated`.
fn perfect_singer_against(truth: &Song, generated: Vec<Note>) -> ScoreResult {
    let r = MelodyReference {
        format_version: 1,
        notes: generated,
    };
    let mut s = Scorer::new(&r, 0, Difficulty::Normal);
    let mut t = 0.0;
    while t < song_end(truth) {
        let m = at(truth, t);
        s.push(VoiceFrame {
            t_ms: t,
            f0_hz: m.map(|m| midi_hz(m) as f32),
            confidence: 0.95,
            voiced: m.is_some(),
        });
        t += 10.0;
    }
    s.finish()
}

/// The person recording the reference: realistic voice (formants, jitter,
/// shimmer, 15 c drift), delayed vibrato ±`vib` c at 5.5 Hz, a −60 c scoop on
/// every third note, a 40 ms consonant before a repeated pitch, and a timing
/// error of up to ±40 ms on each note edge. Returns the analysed frames.
fn record(song: &Song, vib: f64) -> Vec<VoiceFrame> {
    let err = |k: usize| 40.0 * [0.9, -0.5, 0.2, -1.0, 0.6, -0.3, 0.8, -0.7][k % 8];
    let repeated = |k: usize| {
        k > 0
            && k < song.len()
            && song[k - 1].2 == song[k].2
            && song[k].0 - (song[k - 1].0 + song[k - 1].1) < 30.0
    };
    let starts: Vec<f64> = (0..song.len()).map(|k| song[k].0 + err(k)).collect();
    let sung: Vec<(f64, f64, f64)> = song
        .iter()
        .enumerate()
        .map(|(k, &(_, d, m))| {
            let mut end = (song[k].0 + d + err(k + 3)).max(starts[k] + 60.0);
            if repeated(k + 1) {
                end = end.min(starts[k + 1] - 40.0); // consonant before the repeated pitch
            }
            (starts[k], end, m)
        })
        .collect();
    let audio = render(
        song_end(song),
        |t| {
            sung.iter()
                .enumerate()
                .find(|(_, n)| t >= n.0 && t < n.1)
                .map(|(k, &(s, _, m))| {
                    let x = t - s;
                    let scoop = if k % 3 == 0 {
                        -60.0 * (1.0 - (x / 60.0).min(1.0))
                    } else {
                        0.0
                    };
                    let v = vib
                        * ((x - 200.0) / 150.0).clamp(0.0, 1.0)
                        * (TAU * 5.5 * t / 1000.0).sin();
                    m + (scoop + v) / 100.0
                })
        },
        AMP,
        HUMAN,
    );
    let centre = window_len(SR) as f64 / 2.0;
    analyze_buffer(&audio, SR, &CaptureConfig::default())
        .iter()
        .map(|f| VoiceFrame {
            t_ms: (f.sample_index as f64 + centre) * 1000.0 / SR as f64,
            f0_hz: f.f0_hz,
            confidence: f.confidence,
            voiced: f.voiced,
        })
        .collect()
}

#[test]
fn t005_07_sung_reference_capture_recovers_the_melody() {
    for (name, song) in [
        ("música de teste", test_song()),
        ("regressão", regression_song()),
    ] {
        for vib in [0.0, 50.0, 100.0] {
            let notes = segment_notes(&record(&song, vib));
            let (correct, got, truth) = note_match(&song, &notes);
            let (recall, precision) = (
                correct as f64 / truth as f64,
                correct as f64 / got.max(1) as f64,
            );
            let r = perfect_singer_against(&song, notes);
            eprintln!(
                "| gravação cantada, {name}, vibrato ±{vib} c | {correct}/{truth} (recall {:.0}%) | precisão {:.0}% | {} geradas | cantor perfeito {} |",
                100.0 * recall,
                100.0 * precision,
                got,
                r.score
            );
            // Wide vibrato (±100 c) costs some extra notes; still a usable reference.
            let (min_p, min_score) = if vib <= 50.0 {
                (0.9, 95.0)
            } else {
                (0.8, 94.0)
            };
            assert!(
                recall >= 0.85 && precision >= min_p,
                "{name} ±{vib}: {correct}/{got}/{truth}"
            );
            assert!(r.score >= min_score, "{name} ±{vib}: {r:?}");
        }
    }
}

// ---------- A7: golden values ----------

fn golden_cases() -> Vec<(&'static str, ScoreResult)> {
    let s = regression_song();
    let legato = tied(
        &[60.0, 60.0, 62.0, 62.0, 64.0, 64.0, 62.0, 62.0, 60.0, 60.0],
        500.0,
    );
    vec![
        ("perfect", sing(&s, |t| at(&s, t))),
        ("plus_75_cents", sing(&s, |t| at(&s, t).map(|m| m + 0.75))),
        ("delay_200", sing(&s, |t| at(&s, t - 200.0))),
        (
            "vibrato",
            sing(&s, |t| {
                at(&s, t).map(|m| m + 0.5 * (TAU * 6.0 * t / 1000.0).sin())
            }),
        ),
        ("siren", sing(&s, siren)),
        ("tied_repeated", sing(&legato, |t| at(&legato, t))),
        (
            "human_voice",
            score(&s, &render(song_end(&s), |t| at(&s, t), AMP, HUMAN)),
        ),
        (
            "human_vibrato_75",
            amateur(&s, Difficulty::Normal, 0.0, 75.0, 0.0),
        ),
        ("hold_previous_150", {
            let l = tied(
                &[60.0, 62.0, 64.0, 62.0, 60.0, 62.0, 64.0, 62.0, 60.0, 62.0],
                500.0,
            );
            sing(&l, |t| {
                let i = l.iter().position(|&(st, d, _)| t >= st && t < st + d)?;
                Some(if i > 0 && t < l[i].0 + 150.0 {
                    l[i - 1].2
                } else {
                    l[i].2
                })
            })
        }),
        ("short_50_late_25", {
            let p: Vec<f64> = (0..20)
                .map(|i| if i % 2 == 0 { 60.0 } else { 64.0 })
                .collect();
            let l = tied(&p, 50.0);
            sing(&l, |t| at(&l, t - 25.0))
        }),
        ("missing_10_percent", {
            let mut rng = Rng(0xD20B + 10);
            let drop: Vec<bool> = (0..2000).map(|_| rng.next() < -0.8).collect();
            ideal(&s, Difficulty::Normal, |i, _| !drop[i], |t| at(&s, t))
        }),
        ("e1_trill_100", {
            let audio = render(
                song_end(&s),
                |t| at(&s, t).map(|m| m + trill(t, 6.0, -1.0, 1.0)),
                AMP,
                HUMAN,
            );
            score(&s, &audio)
        }),
        ("e1_random_150", {
            let dev = e1_cases().swap_remove(2).1;
            ideal(
                &s,
                Difficulty::Normal,
                |_, _| true,
                |t| at(&s, t).map(|m| m + dev(t) / 100.0),
            )
        }),
        (
            "early_400",
            sing(&s, |t| {
                s.iter()
                    .rev()
                    .find(|&&(st, d, _)| t >= st - 400.0 && t < st + d)
                    .map(|n| n.2)
            }),
        ),
    ]
}

/// Exact expected results for ALGORITHM_VERSION 6. Regenerate only together
/// with a version bump: run with `-- --nocapture golden` and paste.
fn golden_expected() -> Vec<(&'static str, ScoreResult)> {
    let r = |score, pitch, rhythm, sustain, coverage, notes_hit, notes_total| ScoreResult {
        score,
        pitch,
        rhythm,
        sustain,
        coverage,
        notes_total,
        notes_hit,
        algorithm_version: 6,
        ..Default::default()
    };
    vec![
        ("perfect", r(100.0, 1.0, 1.0, 1.0, 1.0, 10, 10)),
        (
            "plus_75_cents",
            r(66.8, 0.6424838, 0.71413606, 0.71413606, 1.0, 10, 10),
        ),
        ("delay_200", r(79.8, 0.84, 0.630303, 0.84, 1.0, 10, 10)),
        ("vibrato", r(100.0, 1.0, 1.0, 1.0, 1.0, 10, 10)),
        ("siren", r(0.1, 0.0016104971, 0.0, 0.0, 0.0, 0, 10)),
        ("tied_repeated", r(100.0, 1.0, 1.0, 1.0, 1.0, 10, 10)),
        ("human_voice", r(100.0, 1.0, 1.0, 1.0, 1.0, 10, 10)),
        (
            "human_vibrato_75",
            r(99.9, 0.9987281, 1.0, 1.0, 1.0, 10, 10),
        ),
        (
            "hold_previous_150",
            r(81.9, 0.81659573, 0.8309091, 0.81659573, 1.0, 10, 10),
        ),
        (
            "short_50_late_25",
            r(95.8, 0.9685284, 0.9370568, 0.9370568, 1.0, 20, 20),
        ),
        ("missing_10_percent", r(100.0, 1.0, 1.0, 1.0, 1.0, 10, 10)),
        // v6: YIN subharmonic fix (T-022-01, alone 27.1) + sync search (T-022-02, alone 26.6); v5 26.5.
        (
            "e1_trill_100",
            r(27.3, 0.40234023, 0.034094017, 0.034094017, 0.4, 4, 10),
        ),
        (
            "e1_random_150",
            r(39.6, 0.4519429, 0.2870239, 0.30005884, 0.5, 5, 10),
        ),
        ("early_400", r(70.6, 0.8793607, 0.0, 0.895, 1.0, 10, 10)),
    ]
}

#[test]
fn golden_results_are_exact() {
    let got = golden_cases();
    for (name, r) in &got {
        eprintln!(
            "        (\"{name}\", r({:?}, {:?}, {:?}, {:?}, {:?}, {}, {})),",
            r.score, r.pitch, r.rhythm, r.sustain, r.coverage, r.notes_hit, r.notes_total
        );
    }
    // Per-note points (SPEC-018, lyrics gate) are not part of the pitch golden.
    let got: Vec<_> = got
        .into_iter()
        .map(|(name, r)| (name, ScoreResult { notes: vec![], ..r }))
        .collect();
    assert_eq!(
        golden_expected(),
        got,
        "scoring output changed: bump ALGORITHM_VERSION, update SPEC-006 and these golden values"
    );
}

// ---------- T-022-34: range extremes end to end (analysis → Scorer) ----------

/// E2–A2, a bass's bottom.
const BASS: [f64; 10] = [40.0, 42.0, 43.0, 45.0, 43.0, 42.0, 40.0, 42.0, 43.0, 45.0];
/// C5–C6, a soprano's or a child's top.
const SOPRANO: [f64; 10] = [72.0, 74.0, 76.0, 77.0, 79.0, 81.0, 83.0, 84.0, 81.0, 77.0];

fn song_of(pitches: &[f64]) -> Song {
    pitches
        .iter()
        .enumerate()
        .map(|(i, &m)| (500.0 + i as f64 * 1200.0, 1000.0, m))
        .collect()
}

fn shifted(s: &Song, st: f64) -> Song {
    s.iter().map(|&(a, d, m)| (a, d, m + st)).collect()
}

/// A sung pitch curve (MIDI over ms, `None` = silence).
type Pitch<'a> = Box<dyn Fn(f64) -> Option<f64> + 'a>;

const BREATHY_HUMAN: Voice = Voice {
    breath_snr_db: Some(10.0),
    ..HUMAN
};

/// T-022-34: perfect singing in any octave scores ≥ 98 on Normal, end to end (the detector at
/// the range ends + the Scorer's octave folding + the octave-aware median): a bass two and three
/// octaves under a soprano song, a soprano two and three octaves over a bass song, and register
/// changes within a phrase or a note. Fast octave flips (every 150 ms) are a gesture, not one
/// octave: ≥ 95.
#[test]
fn t034_perfect_in_any_octave_scores_at_least_98() {
    let s = regression_song();
    let note = |t: f64| s.iter().find(|n| t >= n.0 && t < n.0 + n.1).copied();
    let register: [(&str, Pitch, f32); 4] = [
        (
            "troca de oitava na frase (5 notas −12, 5 notas 0)",
            Box::new(|t| at(&s, t).map(|m| if t < 6500.0 { m - 12.0 } else { m })),
            98.0,
        ),
        (
            "troca no meio da nota (−12 → 0)",
            Box::new(|t| note(t).map(|n| n.2 - if t < n.0 + 500.0 { 12.0 } else { 0.0 })),
            98.0,
        ),
        (
            "falsete no meio da nota (0 → +12)",
            Box::new(|t| note(t).map(|n| n.2 + if t < n.0 + 500.0 { 0.0 } else { 12.0 })),
            98.0,
        ),
        (
            "alterna oitava a cada 150 ms",
            Box::new(|t| at(&s, t).map(|m| m - 12.0 * ((t / 150.0) as u32 % 2) as f64)),
            95.0,
        ),
    ];
    for (vname, v) in [
        ("voz humana", HUMAN),
        ("voz humana + sopro SNR 10 dB", BREATHY_HUMAN),
    ] {
        for (sung, name, shifts) in [
            (BASS, "baixo E2–A2", [24.0, 36.0]),
            (SOPRANO, "soprano C5–C6", [-24.0, -36.0]),
        ] {
            let sung = song_of(&sung);
            let audio = render(song_end(&sung), |t| at(&sung, t), AMP, v);
            for st in shifts {
                let r = score(&shifted(&sung, st), &audio);
                report(
                    &format!("T-022-34 {name} contra música {st:+} st, {vname}"),
                    &r,
                );
                assert!(r.score >= 98.0, "{name} {st:+} {vname}: {r:?}");
            }
        }
        for (name, pitch, min) in &register {
            let r = score(&s, &render(song_end(&s), pitch, AMP, v));
            report(&format!("T-022-34 {name}, {vname}"), &r);
            assert!(r.score >= *min, "{name} {vname}: {r:?}");
        }
    }
}

/// T-022-34: octave folding gains a cheat nothing. A 3-octave siren (E2–E5) scores ≤ 15 like
/// the 1-octave A5 siren, against a song in any register; a fixed pitch class hopping over 3
/// octaves every 150 ms scores what the fixed note scores (≤ 25, A5).
#[test]
fn t034_octave_cheats_gain_nothing() {
    let siren3 = |period: f64| {
        move |t: f64| {
            let x = (t % period) / period;
            Some(40.0 + 36.0 * (1.0 - (2.0 * x - 1.0).abs()))
        }
    };
    for (name, song, period) in [
        ("música C4–A4, período 400 ms", regression_song(), 400.0),
        ("música C4–A4, período 1200 ms", regression_song(), 1200.0),
        ("música soprano, período 1200 ms", song_of(&SOPRANO), 1200.0),
        ("música baixo, período 400 ms", song_of(&BASS), 400.0),
    ] {
        let r = score(&song, &render(song_end(&song), siren3(period), AMP, HUMAN));
        report(&format!("T-022-34 sirene de 3 oitavas, {name}"), &r);
        assert!(r.score <= 15.0, "{name}: {r:?}");
    }
    let s = regression_song();
    for pc in [0.0, 2.0, 4.0, 5.0, 7.0, 9.0] {
        let hop = |t: f64| Some(48.0 + pc + 12.0 * ((t / 150.0) as u32 % 3) as f64);
        let r = score(&s, &render(song_end(&s), hop, AMP, HUMAN));
        report(
            &format!("T-022-34 nota fixa +{pc} st pulando 3 oitavas"),
            &r,
        );
        assert!(r.score <= 25.0, "+{pc}: {r:?}");
    }
}
