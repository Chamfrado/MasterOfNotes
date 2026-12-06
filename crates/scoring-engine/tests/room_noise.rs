//! T-022-42 (SPEC-022), study only: room noise, a low voice and a laptop microphone, with real
//! voices. The local CC a cappellas a1–a4 (MON_ACAPELLA_DIR, aN.f32 mono 44.1 kHz, never
//! committed) mixed with synthetic room / fan noise (generated here) at SNR 20/10/5 dB, at the
//! gain as recorded and at −20 dB, plus the microphone's own hiss (−70 dBFS, not scaled by the
//! gain). The app's flow: 3 s of noise alone → `calibrate_noise` (floor = p90, `Noisy` above
//! −40 dBFS) → gate floor + 10 dB → `analyze_buffer` → Scorer Normal.
//!
//! Measured per condition:
//! - the in-tune singer: the voice against the notes of its own clean take (`segment_notes`),
//!   the drop from the clean score;
//! - false notes in silence: 60 s of noise alone (voiced share, notes per minute) and voice in
//!   the song's rests (voiced frames ≥ 150 ms from any clean voiced frame, per minute of rest);
//! - the warnings: `Noisy` from the calibration, and what `check_voice` (the unused voice test:
//!   `TooQuiet`) would say over the first 5 s of singing.
//!
//! `MON_ACAPELLA_DIR=… cargo test -p scoring-engine --release --test room_noise -- --ignored --nocapture`

use audio_engine::{
    AnalysisFrame, CalibrationIssue, CaptureConfig, analyze_buffer, calibrate_noise, check_voice,
    window_len,
};
use scoring_engine::{Difficulty, MelodyReference, Scorer, VoiceFrame, segment_notes};
use std::f64::consts::TAU;

const SR: u32 = 44_100;
const SRF: f64 = SR as f64;
/// The laptop microphone's own hiss, not scaled by the input gain.
const SELF_NOISE_DBFS: f64 = -70.0;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }
}

fn rms(x: &[f64]) -> f64 {
    (x.iter().map(|v| v * v).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

fn scaled(mut x: Vec<f64>, to_rms: f64) -> Vec<f64> {
    let g = to_rms / rms(&x).max(1e-12);
    x.iter_mut().for_each(|v| *v *= g);
    x
}

/// One-pole low-pass.
fn lowpass(x: &mut [f64], cut: f64) {
    let a = (-TAU * cut / SRF).exp();
    let mut y = 0.0;
    for v in x {
        y = (1.0 - a) * *v + a * y;
        *v = y;
    }
}

/// Room: pink-ish rumble (white low-passed at 800 Hz) plus a thinner white layer. Unit RMS.
fn room(n: usize, seed: u64) -> Vec<f64> {
    let mut rng = Rng(seed);
    let mut lo: Vec<f64> = (0..n).map(|_| rng.next()).collect();
    lowpass(&mut lo, 800.0);
    let lo = scaled(lo, 0.9);
    let v = lo.iter().map(|l| l + 0.3 * rng.next()).collect();
    scaled(v, 1.0)
}

/// Fan: rumble below 200 Hz, a 90 Hz blade hum with harmonics, a slow 0.5 Hz swell. Unit RMS.
fn fan(n: usize, seed: u64) -> Vec<f64> {
    let mut rng = Rng(seed);
    let mut lo: Vec<f64> = (0..n).map(|_| rng.next()).collect();
    lowpass(&mut lo, 200.0);
    let lo = scaled(lo, 1.0);
    let v = (0..n)
        .map(|i| {
            let t = i as f64 / SRF;
            let hum: f64 = [(1.0, 0.6), (2.0, 0.3), (3.0, 0.15)]
                .iter()
                .map(|&(k, a)| a * (TAU * 90.0 * k * t).sin())
                .sum();
            (lo[i] + hum + 0.05 * rng.next()) * (1.0 + 0.15 * (TAU * 0.5 * t).sin())
        })
        .collect();
    scaled(v, 1.0)
}

/// No room noise: only the microphone hiss (a quiet room, a low voice).
fn none(n: usize, _: u64) -> Vec<f64> {
    vec![0.0; n]
}

fn hiss(n: usize, seed: u64) -> Vec<f64> {
    let mut rng = Rng(seed);
    scaled(
        (0..n).map(|_| rng.next()).collect(),
        10f64.powf(SELF_NOISE_DBFS / 20.0),
    )
}

fn to_f32(x: &[f64]) -> Vec<f32> {
    x.iter().map(|&v| v as f32).collect()
}

fn voice_frames(frames: &[AnalysisFrame]) -> Vec<VoiceFrame> {
    let half = window_len(SR) as f64 / 2.0;
    frames
        .iter()
        .map(|f| VoiceFrame {
            t_ms: (f.sample_index as f64 + half) * 1000.0 / SRF,
            f0_hz: f.f0_hz,
            confidence: f.confidence,
            voiced: f.voiced,
        })
        .collect()
}

fn score(frames: &[AnalysisFrame], r: &MelodyReference) -> f32 {
    let mut s = Scorer::new(r, 0, Difficulty::Normal);
    for v in voice_frames(frames) {
        s.push(v);
    }
    s.finish().score
}

/// The app's calibration on 3 s of `noise` alone: the gate config and whether it says `Noisy`.
fn calibrate(noise: &[f64]) -> (CaptureConfig, bool) {
    let c = calibrate_noise(&analyze_buffer(
        &to_f32(noise),
        SR,
        &CaptureConfig::default(),
    ));
    let noisy = c.issues.contains(&CalibrationIssue::Noisy);
    (
        CaptureConfig {
            noise_floor_dbfs: c.noise_floor_dbfs,
            gate_margin_db: 10.0,
        },
        noisy,
    )
}

#[derive(Default)]
struct Row {
    drop: Vec<f64>,
    floor: Vec<f64>,
    noisy: u32,
    too_quiet: u32,
    noise_voiced: Vec<f64>,
    /// The voice test's p90 over the calibrated floor (dB).
    margin: Vec<f64>,
    /// With a 6 dB gate margin instead of 10 (evidence for v7 only).
    drop6: Vec<f64>,
    noise_voiced6: Vec<f64>,
    noise_notes_min: Vec<f64>,
    rest_voiced_min: Vec<f64>,
}

#[test]
#[ignore = "study, needs MON_ACAPELLA_DIR: see the module doc"]
fn room_noise_low_voice_laptop_study() {
    let Some(dir) = std::env::var_os("MON_ACAPELLA_DIR") else {
        println!("sem MON_ACAPELLA_DIR: nada a medir");
        return;
    };
    type Noise = fn(usize, u64) -> Vec<f64>;
    let noises: [(&str, Noise); 2] = [("sala", room), ("ventilador", fan)];
    let mut conditions: Vec<(&str, Noise, f64, f64)> = [-20.0, -30.0, -40.0]
        .map(|g| ("nenhum (só o chiado)", none as Noise, f64::INFINITY, g))
        .to_vec();
    conditions.extend(noises.iter().flat_map(|&(name, f)| {
        [20.0, 10.0, 5.0]
            .into_iter()
            .flat_map(move |snr| [0.0, -20.0].map(|g| (name, f, snr, g)))
    }));
    let mut rows: Vec<Row> = conditions.iter().map(|_| Row::default()).collect();
    println!("\n| Voz | Duração | Voz ativa (dBFS RMS) | Notas limpas | Nota limpa |");
    println!("|---|---|---|---|---|");
    for n in 1..=4 {
        let Ok(bytes) = std::fs::read(std::path::Path::new(&dir).join(format!("a{n}.f32"))) else {
            continue;
        };
        let x: Vec<f64> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f64::from(f32::from_le_bytes(*c)))
            .collect();
        let len = x.len();
        // The clean take, calibrated on the microphone hiss alone.
        let (cfg0, _) = calibrate(&hiss(3 * SR as usize, 90 + n));
        let clean_audio: Vec<f64> = x
            .iter()
            .zip(hiss(len, 80 + n))
            .map(|(a, b)| a + b)
            .collect();
        let clean = analyze_buffer(&to_f32(&clean_audio), SR, &cfg0);
        let r = MelodyReference {
            format_version: 1,
            notes: segment_notes(&voice_frames(&clean)),
        };
        let base = score(&clean, &r);
        // Active voice level: the samples of the clean voiced frames' hops.
        let hop = (SR / 100) as usize;
        let active: Vec<f64> = clean
            .iter()
            .filter(|f| f.voiced)
            .flat_map(|f| {
                x[f.sample_index as usize..(f.sample_index as usize + hop).min(len)]
                    .iter()
                    .copied()
            })
            .collect();
        let v_rms = rms(&active);
        println!(
            "| a{n} | {:.0} s | {:.1} | {} | {base:.1} |",
            len as f64 / SRF,
            20.0 * v_rms.log10(),
            r.notes.len()
        );
        // Rest frames: ≥ 150 ms from any clean voiced frame.
        let voiced_at: Vec<bool> = clean.iter().map(|f| f.voiced).collect();
        let rest: Vec<bool> = (0..clean.len())
            .map(|i| {
                !voiced_at[i.saturating_sub(15)..(i + 16).min(clean.len())]
                    .iter()
                    .any(|&v| v)
            })
            .collect();
        let rest_min = rest.iter().filter(|&&r| r).count() as f64 * 0.01 / 60.0;
        let first_voice = clean
            .iter()
            .find(|f| f.voiced)
            .map_or(0, |f| f.sample_index as usize);
        for (k, &(_, noise, snr, gain_db)) in conditions.iter().enumerate() {
            let g = 10f64.powf(gain_db / 20.0);
            let nz = scaled(
                noise(len + 63 * SR as usize, 100 + n),
                v_rms * 10f64.powf(-snr / 20.0),
            );
            let me = hiss(len + 63 * SR as usize, 200 + n);
            let mix: Vec<f64> = (0..len).map(|i| g * (x[i] + nz[i]) + me[i]).collect();
            let alone = |from: usize, to: usize| -> Vec<f64> {
                (from..to).map(|i| g * nz[i] + me[i]).collect()
            };
            let (cfg, noisy) = calibrate(&alone(len, len + 3 * SR as usize));
            let frames = analyze_buffer(&to_f32(&mix), SR, &cfg);
            let row = &mut rows[k];
            row.drop.push(f64::from(base - score(&frames, &r)));
            row.floor.push(f64::from(cfg.noise_floor_dbfs));
            row.noisy += u32::from(noisy);
            let test_end = (first_voice + 5 * SR as usize).min(len);
            let test: Vec<AnalysisFrame> = frames
                .iter()
                .filter(|f| (first_voice..test_end).contains(&(f.sample_index as usize)))
                .copied()
                .collect();
            row.too_quiet +=
                u32::from(check_voice(&test, &cfg).contains(&CalibrationIssue::TooQuiet));
            let mut lv: Vec<f32> = test.iter().map(|f| f.rms_dbfs).collect();
            lv.sort_by(f32::total_cmp);
            let p90 = lv
                .get((lv.len() * 9).div_ceil(10).saturating_sub(1))
                .copied()
                .unwrap_or(-100.0);
            row.margin.push(f64::from(p90 - cfg.noise_floor_dbfs));
            let cfg6 = CaptureConfig {
                gate_margin_db: 6.0,
                ..cfg
            };
            row.drop6.push(f64::from(
                base - score(&analyze_buffer(&to_f32(&mix), SR, &cfg6), &r),
            ));
            let silent = analyze_buffer(
                &to_f32(&alone(len + 3 * SR as usize, len + 63 * SR as usize)),
                SR,
                &cfg,
            );
            row.noise_voiced
                .push(silent.iter().filter(|f| f.voiced).count() as f64 / silent.len() as f64);
            let silent6 = analyze_buffer(
                &to_f32(&alone(len + 3 * SR as usize, len + 63 * SR as usize)),
                SR,
                &cfg6,
            );
            row.noise_voiced6
                .push(silent6.iter().filter(|f| f.voiced).count() as f64 / silent6.len() as f64);
            row.noise_notes_min
                .push(segment_notes(&voice_frames(&silent)).len() as f64);
            let in_rest = frames
                .iter()
                .zip(&rest)
                .filter(|(f, r)| **r && f.voiced)
                .count() as f64;
            row.rest_voiced_min
                .push(in_rest * 0.01 / rest_min.max(1e-9));
        }
    }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    let max = |v: &[f64]| v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    println!(
        "\n| Ruído | SNR | Ganho | Piso calibrado (dBFS) | Teste de voz: p90 − piso (dB) | Queda da nota do cantor afinado: média / pior | `Noisy` | `TooQuiet` | Só ruído: quadros com voz / notas por min | Voz nas pausas (s por min de pausa) | Margem 6 dB: queda média / só ruído com voz |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|");
    for ((name, _, snr, gain), row) in conditions.iter().zip(&rows) {
        let voices = row.drop.len();
        println!(
            "| {name} | {snr} dB | {gain} dB | {:.0} | {:.0} | {:.1} / {:.1} | {}/{voices} | {}/{voices} | {:.1}% / {:.1} | {:.2} | {:.1} / {:.1}% |",
            mean(&row.floor),
            mean(&row.margin),
            mean(&row.drop),
            max(&row.drop),
            row.noisy,
            row.too_quiet,
            100.0 * mean(&row.noise_voiced),
            mean(&row.noise_notes_min),
            mean(&row.rest_voiced_min),
            mean(&row.drop6),
            100.0 * mean(&row.noise_voiced6),
        );
    }
}
