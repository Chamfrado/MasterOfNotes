//! T-022-36 (SPEC-022): CPU budget on a weak computer. A 5 min song of 1000 notes, sung by a
//! 12-harmonic voice, through the live path: `analyze_packets` (gap fill + YIN + gate, 10 ms
//! packets, 2% lost), `Scorer::push` per frame, then `Scorer::finish` (sync search + singer's
//! key). Targets: live analysis < 10% of one core, finish < 2 s.
//!
//! Run on one core at low priority (Windows), release:
//! `cargo test -p scoring-engine --release --test cpu_budget --no-run`, then
//! `cmd /c start "" /b /wait /affinity 1 /low <exe> --ignored --nocapture`.

use audio_engine::{AnalysisFrame, CaptureConfig, analyze_packets, window_len};
use scoring_engine::{Difficulty, MelodyReference, Note, Scorer, VoiceFrame};
use std::f64::consts::TAU;
use std::time::{Duration, Instant};

const SR: u32 = 48_000;
const NOTES: u32 = 1000;
/// 250 ms notes + 50 ms rests: 1000 notes in 300 s.
const STEP_MS: u32 = 300;
const DUR_MS: u32 = 250;

fn midi_of(k: u32) -> f32 {
    55.0 + (k * 7 % 15) as f32
}

fn reference() -> MelodyReference {
    MelodyReference {
        format_version: 1,
        notes: (0..NOTES)
            .map(|k| Note {
                start_ms: 500 + k * STEP_MS,
                dur_ms: DUR_MS,
                midi: midi_of(k),
                lyric: None,
            })
            .collect(),
    }
}

/// The song sung `cents` off, 12 harmonics with 1/k amplitude.
fn sing(cents: f64) -> Vec<f32> {
    let end_ms = 500 + NOTES * STEP_MS + 500;
    let mut phase = 0.0f64;
    (0..(end_ms as u64 * u64::from(SR) / 1000))
        .map(|i| {
            let t = i as f64 * 1000.0 / f64::from(SR);
            let k = ((t - 500.0) / f64::from(STEP_MS)).floor();
            if k < 0.0
                || k >= f64::from(NOTES)
                || t - 500.0 - k * f64::from(STEP_MS) >= f64::from(DUR_MS)
            {
                phase = 0.0;
                return 0.0;
            }
            let m = f64::from(midi_of(k as u32)) + cents / 100.0;
            phase = (phase + 440.0 * 2f64.powf((m - 69.0) / 12.0) / f64::from(SR)) % 1.0;
            let x: f64 = (1..=12)
                .map(|h| (TAU * h as f64 * phase).sin() / h as f64)
                .sum();
            (0.1 * x) as f32
        })
        .collect()
}

/// Best of 3 (the least disturbed by other processes).
fn best<T>(mut f: impl FnMut() -> T) -> (Duration, T) {
    let mut out = None;
    let mut min = Duration::MAX;
    for _ in 0..3 {
        let t = Instant::now();
        let r = f();
        min = min.min(t.elapsed());
        out = Some(r);
    }
    (min, out.expect("ran"))
}

fn pushed(frames: &[AnalysisFrame]) -> Scorer {
    let centre = window_len(SR) as f64 / 2.0;
    let mut s = Scorer::new(&reference(), 0, Difficulty::Normal);
    for f in frames {
        s.push(VoiceFrame {
            t_ms: (f.sample_index as f64 + centre) * 1000.0 / f64::from(SR),
            f0_hz: f.f0_hz,
            confidence: f.confidence,
            voiced: f.voiced,
        });
    }
    s
}

#[test]
#[ignore = "CPU budget, release on one core: see the module doc"]
fn cpu_budget_on_one_core() {
    let cfg = CaptureConfig::default();
    for (label, cents) in [("cantor afinado", 0.0), ("cantor 150 c fora (tom)", 150.0)] {
        let audio = sing(cents);
        let secs = audio.len() as f64 / f64::from(SR);
        // 2% of the 10 ms packets lost by the driver: the gap fill works too.
        let packets = || {
            audio
                .chunks(480)
                .enumerate()
                .filter(|(k, _)| k % 50 != 25)
                .map(|(k, b)| (k as f64 * 0.01, b))
        };
        let (analysis, (frames, _)) = best(|| analyze_packets(packets(), SR, &cfg));
        let (push, _) = best(|| pushed(&frames));
        let (finish, r) = best(|| pushed(&frames).finish());
        let finish = finish.saturating_sub(push);
        let share = |d: Duration| 100.0 * d.as_secs_f64() / secs;
        println!(
            "{label}: {secs:.0} s, {} frames | análise ao vivo {:.2} s = {:.2}% de um núcleo | push {:.3} s = {:.3}% | finish {:.3} s | nota {:.1}",
            frames.len(),
            analysis.as_secs_f64(),
            share(analysis),
            push.as_secs_f64(),
            share(push),
            finish.as_secs_f64(),
            r.score
        );
        assert!(share(analysis + push) < 10.0, "live analysis over budget");
        assert!(finish < Duration::from_secs(2), "finish over budget");
    }
}
