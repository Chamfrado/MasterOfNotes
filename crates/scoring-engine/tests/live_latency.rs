//! T-022-38 (SPEC-022), study only: how late the live pitch feedback reaches the screen, and
//! whether a provisional note without the centred median (±2 frames) would show it sooner
//! without flicker. Production is not changed.
//!
//! Path modelled (performance.rs / live panel): driver packets of 10 ms → `analyze_packets`
//! (a frame is ready when the packet with its last sample arrives) → `Scorer::push` (the
//! feedback of frame i comes with frame i + 2) → a `LiveTick` every 3rd frame (TICK_EVERY)
//! carrying the latest feedback → the note lane draws it at the frame's own song time.
//! IPC and the WebView's frame (≤ 16.7 ms) come on top of every variant alike.
//!
//! `cargo test -p scoring-engine --release --test live_latency -- --ignored --nocapture`
//! (MON_ACAPELLA_DIR = local CC a cappellas aN.f32, mono 44.1 kHz, never committed; optional).

use audio_engine::{AnalysisFrame, CaptureConfig, analyze_packets, window_len};
use scoring_engine::{Difficulty, MelodyReference, Note, Scorer, VoiceFrame};
use std::f64::consts::TAU;

/// performance.rs `TICK_EVERY`.
const TICK_EVERY: usize = 3;
const STEP_MS: f64 = 400.0;

fn hz_to_midi(hz: f64) -> f64 {
    69.0 + 12.0 * (hz / 440.0).log2()
}

fn fold_to(m: f64, near: f64) -> f64 {
    m - 12.0 * ((m - near) / 12.0).round()
}

fn median(v: &mut [f64]) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    let m = v.len() / 2;
    Some(if v.len() % 2 == 1 {
        v[m]
    } else {
        (v[m - 1] + v[m]) / 2.0
    })
}

/// What a display variant shows for frame `i`: the median of the voiced pitches within ±`half`
/// frames, folded to frame i's octave (the Scorer's `smoothed_midi` without note bounds);
/// `half` = 0 is the raw pitch. None if frame i is unvoiced.
fn shown(fr: &[AnalysisFrame], i: usize, half: usize) -> Option<f64> {
    let own = fr[i]
        .f0_hz
        .filter(|_| fr[i].voiced)
        .map(|h| hz_to_midi(f64::from(h)))?;
    let hi = (i + half).min(fr.len() - 1);
    let mut v: Vec<f64> = fr[i.saturating_sub(half)..=hi]
        .iter()
        .filter(|f| f.voiced)
        .filter_map(|f| f.f0_hz)
        .map(|h| fold_to(hz_to_midi(f64::from(h)), own))
        .collect();
    median(&mut v)
}

/// The ticks of a variant with lookahead `half`: at the arrival of every 3rd frame j (ms, the
/// packet holding its last sample has come), the value of frame j − half.
fn ticks(
    fr: &[AnalysisFrame],
    sr: u32,
    packet: u64,
    half: usize,
) -> Vec<(f64, usize, Option<f64>)> {
    let window = window_len(sr) as u64;
    (0..fr.len())
        .filter(|j| (j + 1) % TICK_EVERY == 0 && *j >= half)
        .map(|j| {
            let end = (fr[j].sample_index + window).div_ceil(packet) * packet;
            let i = j - half;
            (end as f64 * 1000.0 / f64::from(sr), i, shown(fr, i, half))
        })
        .collect()
}

/// Display-only octave hysteresis on top of the ticks: a value about an octave (or more) from
/// the last one shown is folded back to it, unless the next tick confirms the new octave (then it
/// shows from that tick on, one tick late).
fn octave_hold(t: &[(f64, usize, Option<f64>)]) -> Vec<(f64, usize, Option<f64>)> {
    let mut last: Option<f64> = None;
    let mut pending: Option<f64> = None;
    t.iter()
        .map(|&(at, i, v)| {
            let shown = v.map(|v| match last {
                // An octave-ish jump (≥ 10 st, within 2 st of whole octaves); melody moves
                // smaller than that show at once.
                Some(l) if (v - l).abs() >= 10.0 && (fold_to(v, l) - l).abs() <= 2.0 => {
                    // Confirmed when the previous tick already jumped to this octave too.
                    if pending.is_some_and(|p| (p - v).abs() < 2.0) {
                        v
                    } else {
                        pending = Some(v);
                        fold_to(v, l)
                    }
                }
                _ => v,
            });
            if shown == v {
                pending = None;
            }
            last = shown.or(last);
            (at, i, shown)
        })
        .collect()
}

/// Blips per minute of voiced ticks: a value standing out of both neighbours by > `cents` on
/// the same side (a spike the lane draws for one tick), and a single silent tick between two
/// voiced ones (the trail blinks).
fn flicker(
    t: &[(f64, usize, Option<f64>)],
    cents: f64,
    skip: impl Fn(usize) -> bool,
) -> (f64, f64) {
    let (mut spikes, mut blinks) = (0u32, 0u32);
    for w in t.windows(3).filter(|w| !skip(w[1].1)) {
        match (w[0].2, w[1].2, w[2].2) {
            (Some(a), Some(b), Some(c)) => {
                let (d1, d2) = (100.0 * (b - a), 100.0 * (b - c));
                spikes +=
                    u32::from(d1.abs() > cents && d2.abs() > cents && d1.signum() == d2.signum());
            }
            (Some(_), None, Some(_)) => blinks += 1,
            _ => {}
        }
    }
    let voiced_min =
        t.iter().filter(|x| x.2.is_some()).count() as f64 * TICK_EVERY as f64 * 0.01 / 60.0;
    (
        f64::from(spikes) / voiced_min.max(1e-9),
        f64::from(blinks) / voiced_min.max(1e-9),
    )
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }
}

/// Legato steps A3 ↔ E4 every 400 ms for 20 s, 12 harmonics, breath noise at `snr_db`.
fn steps(sr: u32, snr_db: Option<f64>) -> (Vec<f32>, Vec<(f64, f64)>) {
    let n = 20 * sr as usize;
    let pitch = |t_ms: f64| {
        if ((t_ms / STEP_MS) as u32).is_multiple_of(2) {
            57.0
        } else {
            64.0
        }
    };
    let (mut phase, mut rng) = (0.0f64, Rng(7));
    // Voice RMS ≈ 0.1/3 · 0.9 (12 harmonics at 1/k); uniform noise of that RMS − snr.
    let g = snr_db.map_or(0.0, |s| 0.03 * 10f64.powf(-s / 20.0) * 3f64.sqrt());
    let x = (0..n)
        .map(|i| {
            let t = i as f64 * 1000.0 / f64::from(sr);
            phase = (phase + 440.0 * 2f64.powf((pitch(t) - 69.0) / 12.0) / f64::from(sr)) % 1.0;
            let v: f64 = (1..=12)
                .map(|h| (TAU * h as f64 * phase).sin() / h as f64)
                .sum();
            (0.1 * v / 3.0 + g * rng.next()) as f32
        })
        .collect();
    let changes = (1..(20_000.0 / STEP_MS) as u32)
        .map(|k| (f64::from(k) * STEP_MS, pitch(f64::from(k) * STEP_MS)))
        .collect();
    (x, changes)
}

fn frames(x: &[f32], sr: u32) -> Vec<AnalysisFrame> {
    let p = (sr / 100) as usize;
    analyze_packets(
        x.chunks(p).enumerate().map(|(k, b)| (k as f64 * 0.01, b)),
        sr,
        &CaptureConfig::default(),
    )
    .0
}

/// Delay (ms) from each pitch change to the first tick showing the new note (±50 c).
fn step_delays(t: &[(f64, usize, Option<f64>)], changes: &[(f64, f64)]) -> Vec<f64> {
    changes
        .iter()
        .filter_map(|&(at, m)| {
            t.iter()
                .find(|x| x.0 >= at && x.2.is_some_and(|v| (v - m).abs() < 0.5))
                .map(|x| x.0 - at)
        })
        .collect()
}

fn pct(v: &mut [f64], p: f64) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(((v.len() as f64 - 1.0) * p).round() as usize)
        .copied()
        .unwrap_or(f64::NAN)
}

/// (name, median half-width, octave hysteresis on the display).
const VARIANTS: [(&str, usize, bool); 4] = [
    ("hoje: mediana ±2", 2, false),
    ("provisória: bruta", 0, false),
    ("mediana ±1", 1, false),
    ("mediana ±2 + histerese de oitava na tela", 2, true),
];

#[test]
#[ignore = "study: cargo test -p scoring-engine --release --test live_latency -- --ignored --nocapture"]
fn live_feedback_latency_study() {
    let sr = 48_000;
    // The production median is this study's `shown(.., 2)` inside a note.
    let (x, _) = steps(sr, None);
    let fr = frames(&x, sr);
    let centre = window_len(sr) as f64 / 2.0;
    let t_of = |f: &AnalysisFrame| (f.sample_index as f64 + centre) * 1000.0 / f64::from(sr);
    let notes: Vec<Note> = (0..50)
        .map(|k| Note {
            start_ms: k * STEP_MS as u32,
            dur_ms: STEP_MS as u32,
            midi: if k % 2 == 0 { 57.0 } else { 64.0 },
            lyric: None,
        })
        .collect();
    let mut scorer = Scorer::new(
        &MelodyReference {
            format_version: 1,
            notes,
        },
        0,
        Difficulty::Normal,
    );
    let mut checked = 0;
    for f in &fr {
        let Some(fb) = scorer.push(VoiceFrame {
            t_ms: t_of(f),
            f0_hz: f.f0_hz,
            confidence: f.confidence,
            voiced: f.voiced,
        }) else {
            continue;
        };
        let i = fr
            .iter()
            .position(|g| t_of(g) == fb.t_ms)
            .expect("frame of the feedback");
        let inside = (fb.t_ms % STEP_MS) > 40.0 && (fb.t_ms % STEP_MS) < STEP_MS - 40.0;
        if let (true, Some(s)) = (inside, fb.sung_midi) {
            assert!((f64::from(s) - shown(&fr, i, 2).expect("voiced")).abs() < 1e-3);
            checked += 1;
        }
    }
    assert!(checked > 1000, "{checked}");

    println!(
        "\n| Sinal | Variante | Atraso do passo até a tela: mediana / p90 (ms) | Cabeça do rastro atrás do quadro (ms) | Picos > 100 c / min | Picos de oitava / min | Piscadas / min |"
    );
    println!("|---|---|---|---|---|---|---|");
    for (sname, snr) in [
        ("passos A3↔E4, limpa", None),
        ("passos A3↔E4, sopro SNR 10 dB", Some(10.0)),
    ] {
        let (x, changes) = steps(sr, snr);
        let fr = frames(&x, sr);
        for (vname, half, hold) in VARIANTS {
            let t = ticks(&fr, sr, 480, half);
            let t = if hold { octave_hold(&t) } else { t };
            let mut d = step_delays(&t, &changes);
            let mut head: Vec<f64> = t.iter().map(|x| x.0 - t_of(&fr[x.1])).collect();
            // Away from the note changes (±60 ms): a step is not flicker.
            let near = |i: usize| {
                let m = t_of(&fr[i]) % STEP_MS;
                !(60.0..=STEP_MS - 60.0).contains(&m)
            };
            let (spk, blink) = flicker(&t, 100.0, near);
            let (oct, _) = flicker(&t, 600.0, near);
            let (all_oct, all_blink) = flicker(&t, 600.0, |_| false);
            println!(
                "| {sname} (nas trocas: oitava {all_oct:.1}, piscadas {all_blink:.1}) | {vname} | {:.0} / {:.0} | {:.0} | {spk:.1} | {oct:.1} | {blink:.1} |",
                pct(&mut d, 0.5),
                pct(&mut d, 0.9),
                pct(&mut head, 0.5)
            );
        }
    }
    let Some(dir) = std::env::var_os("MON_ACAPELLA_DIR") else {
        println!("(sem MON_ACAPELLA_DIR: vozes reais puladas)");
        return;
    };
    for n in 1..=4 {
        let Ok(bytes) = std::fs::read(std::path::Path::new(&dir).join(format!("a{n}.f32"))) else {
            continue;
        };
        let x: Vec<f32> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect();
        let sr = 44_100;
        let fr = frames(&x, sr);
        let t_of = |f: &AnalysisFrame| {
            (f.sample_index as f64 + window_len(sr) as f64 / 2.0) * 1000.0 / f64::from(sr)
        };
        for (vname, half, hold) in VARIANTS {
            let t = ticks(&fr, sr, 441, half);
            let t = if hold { octave_hold(&t) } else { t };
            let mut head: Vec<f64> = t.iter().map(|x| x.0 - t_of(&fr[x.1])).collect();
            let (spk, blink) = flicker(&t, 100.0, |_| false);
            let (oct, _) = flicker(&t, 600.0, |_| false);
            println!(
                "| a{n} (voz real) | {vname} | — | {:.0} | {spk:.1} | {oct:.1} | {blink:.1} |",
                pct(&mut head, 0.5)
            );
        }
    }
}
