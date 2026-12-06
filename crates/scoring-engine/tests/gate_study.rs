//! T-022-08 (SPEC-022): how the gate margin (SPEC-004 R4: voiced = RMS ≥ floor + margin)
//! changes the leak check (SPEC-006 A2) and soft humming, through the real pipeline:
//! synthetic audio → audio_engine::analyze_buffer → Scorer (Normal).
//!
//! Leak check: the singer stays silent while the video's music (accompaniment + the original
//! voice singing the reference) leaks into the microphone; it fails when the reference is
//! matched (`pitch` > 0.05, performance.rs `LEAK_MAX_GUIDE_SCORE`). A smaller margin may only
//! make it stricter: a leak that fails at +10 dB must fail at every margin.
//!
//! `cargo test -p scoring-engine --test gate_study -- --nocapture`

use audio_engine::{CaptureConfig, analyze_buffer, calibrate_noise, window_len};
use scoring_engine::{Difficulty, MelodyReference, Note, ScoreResult, Scorer, VoiceFrame};
use std::f64::consts::TAU;

const SR: u32 = 48_000;
const SRF: f64 = SR as f64;
const MARGINS: [f32; 4] = [4.0, 6.0, 8.0, 10.0];
/// performance.rs: the leak check fails above this pitch score.
const LEAK_MAX_GUIDE_SCORE: f32 = 0.05;

/// 10 notes of 1000 ms with 200 ms rests from 500 ms (the regression song).
const MELODY: [f64; 10] = [60.0, 62.0, 64.0, 65.0, 67.0, 69.0, 67.0, 65.0, 64.0, 62.0];

fn hz(m: f64) -> f64 {
    440.0 * 2f64.powf((m - 69.0) / 12.0)
}

fn note_at(t_ms: f64) -> Option<f64> {
    let i = ((t_ms - 500.0) / 1200.0).floor();
    (i >= 0.0 && (i as usize) < MELODY.len() && t_ms - 500.0 - i * 1200.0 < 1000.0)
        .then(|| MELODY[i as usize])
}

fn reference() -> MelodyReference {
    MelodyReference {
        format_version: 1,
        notes: MELODY
            .iter()
            .enumerate()
            .map(|(i, &m)| Note {
                start_ms: 500 + i as u32 * 1200,
                dur_ms: 1000,
                midi: m as f32,
                lyric: None,
            })
            .collect(),
    }
}

const LEN_S: f64 = 12.7;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    }
}

fn scale_to(x: &mut [f64], dbfs: f64) {
    let r = (x.iter().map(|v| v * v).sum::<f64>() / x.len().max(1) as f64).sqrt();
    let g = 10f64.powf(dbfs / 20.0) / r.max(1e-12);
    x.iter_mut().for_each(|v| *v *= g);
}

/// A voice on the reference melody: `harmonics` with 1/k amplitude (1–2 = a hum, 12 = sung).
fn voice(harmonics: u32) -> Vec<f64> {
    let mut phase = 0.0;
    (0..(LEN_S * SRF) as usize)
        .map(|i| {
            let Some(m) = note_at(i as f64 * 1000.0 / SRF) else {
                return 0.0;
            };
            phase += hz(m) / SRF;
            (1..=harmonics)
                .map(|k| (TAU * k as f64 * phase).sin() / k as f64)
                .sum()
        })
        .collect()
}

/// The video's music: a chord every 2 s, never stopping, plus the original voice (6 dB above).
fn music() -> Vec<f64> {
    let chords = [
        [48.0, 52.0, 55.0],
        [45.0, 48.0, 52.0],
        [41.0, 45.0, 48.0],
        [43.0, 47.0, 50.0],
    ];
    let mut acc: Vec<f64> = (0..(LEN_S * SRF) as usize)
        .map(|i| {
            let t = i as f64 / SRF;
            chords[(t / 2.0) as usize % 4]
                .iter()
                .map(|&m| {
                    (1..=4)
                        .map(|k| (TAU * hz(m) * k as f64 * t).sin() / k as f64)
                        .sum::<f64>()
                })
                .sum()
        })
        .collect();
    let mut v = voice(12);
    scale_to(&mut acc, -24.0);
    scale_to(&mut v, -18.0);
    acc.iter().zip(&v).map(|(a, b)| a + b).collect()
}

fn hiss(n: usize, dbfs: f64, seed: u64) -> Vec<f64> {
    let mut rng = Rng(seed);
    let mut v: Vec<f64> = (0..n).map(|_| rng.next()).collect();
    scale_to(&mut v, dbfs);
    v
}

fn to_f32(v: &[f64]) -> Vec<f32> {
    v.iter().map(|&s| s as f32).collect()
}

fn score(x: &[f32], floor: f32, margin: f32) -> ScoreResult {
    let cfg = CaptureConfig {
        noise_floor_dbfs: floor,
        gate_margin_db: margin,
    };
    let centre = window_len(SR) as f64 / 2.0;
    let mut scorer = Scorer::new(&reference(), 0, Difficulty::Normal);
    for f in analyze_buffer(x, SR, &cfg) {
        scorer.push(VoiceFrame {
            t_ms: (f.sample_index as f64 + centre) * 1000.0 / SRF,
            f0_hz: f.f0_hz,
            confidence: f.confidence,
            voiced: f.voiced,
        });
    }
    scorer.finish()
}

/// `signal` scaled to `above` dB over the calibrated floor of a −60 dBFS hiss, plus the hiss.
fn over_floor(signal: &[f64], above: f64) -> (Vec<f32>, f32) {
    let cal = to_f32(&hiss(3 * SR as usize, -60.0, 1));
    let floor =
        calibrate_noise(&analyze_buffer(&cal, SR, &CaptureConfig::default())).noise_floor_dbfs;
    let mut s = signal.to_vec();
    scale_to(&mut s, f64::from(floor) + above);
    let h = hiss(s.len(), -60.0, 2);
    (
        to_f32(&s.iter().zip(&h).map(|(a, b)| a + b).collect::<Vec<_>>()),
        floor,
    )
}

#[test]
fn a_smaller_margin_never_passes_a_leak_that_fails_today() {
    println!(
        "\n| Vazamento (música, piso + X dB) | +4 dB | +6 dB | +8 dB | +10 dB |\n|---|---|---|---|---|"
    );
    let music = music();
    for above in [3.0, 6.0, 9.0, 12.0, 15.0, 20.0] {
        let (x, floor) = over_floor(&music, above);
        let pitch: Vec<f32> = MARGINS.iter().map(|&m| score(&x, floor, m).pitch).collect();
        let cell = |p: f32| {
            let verdict = if p > LEAK_MAX_GUIDE_SCORE {
                "reprova"
            } else {
                "passa"
            };
            format!("{p:.2} ({verdict})")
        };
        println!(
            "| piso + {above} dB | {} |",
            pitch
                .iter()
                .map(|&p| cell(p))
                .collect::<Vec<_>>()
                .join(" | ")
        );
        let fails_today = pitch[3] > LEAK_MAX_GUIDE_SCORE;
        for (m, p) in MARGINS.iter().zip(&pitch) {
            assert!(
                !fails_today || *p > LEAK_MAX_GUIDE_SCORE,
                "+{above} dB: fails at +10 dB margin but passes at +{m} ({p})"
            );
        }
    }
}

/// Soft humming of the right melody (volume ≠ quality, SPEC-004): where each margin starts
/// to score it. Printed only.
#[test]
#[ignore = "study: cargo test -p scoring-engine --test gate_study -- --ignored --nocapture"]
fn soft_humming_by_margin() {
    println!(
        "\n| Murmúrio na melodia (piso + X dB) | +4 dB | +6 dB | +8 dB | +10 dB |\n|---|---|---|---|---|"
    );
    let hum = voice(2);
    for above in [3.0, 6.0, 9.0, 12.0] {
        let (x, floor) = over_floor(&hum, above);
        let cells: Vec<String> = MARGINS
            .iter()
            .map(|&m| format!("{:.0}", score(&x, floor, m).score))
            .collect();
        println!("| piso + {above} dB | {} |", cells.join(" | "));
    }
}
