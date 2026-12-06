//! T-022-01 (SPEC-022): robustness bank for the pitch detector. Every voice is synthetic and
//! generated here (Law 19): formant-shaped harmonics with vibrato, portamento, breathiness,
//! male/child ranges, consonants and breaths, room noise and reverb.
//!
//! Per scenario: median |cents| error, octave errors (|error| > 600 cents), detection rate,
//! onset delay and false positives in silence. `bank_report` prints the table
//! (`cargo test -p audio-engine --test robustness -- --nocapture`); the targets below fail
//! if a scenario regresses.

use audio_engine::{AnalysisFrame, CaptureConfig, analyze_buffer, calibrate_noise, window_len};
use std::f64::consts::TAU;

const SR: u32 = 48_000;
const SRF: f64 = SR as f64;

fn hz(midi: f64) -> f64 {
    440.0 * 2f64.powf((midi - 69.0) / 12.0)
}

/// Deterministic xorshift noise in [-1, 1).
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    }
}

#[derive(Clone, Copy)]
enum Seg {
    /// MIDI from → to (glide over the first `glide_s`), vibrato (Hz, ±cents).
    Note {
        from: f64,
        to: f64,
        glide_s: f64,
        secs: f64,
        vib: (f64, f64),
    },
    Silence(f64),
    /// Unvoiced noise inside the phrase: (secs, dBFS RMS, high-pass?) — "s" = true, breath = false.
    Noise(f64, f64, bool),
}

fn note(midi: f64, secs: f64) -> Seg {
    Seg::Note {
        from: midi,
        to: midi,
        glide_s: 0.0,
        secs,
        vib: (0.0, 0.0),
    }
}

#[derive(Clone, Copy)]
struct Timbre {
    /// Formant centres (Hz) and bandwidths.
    formants: [(f64, f64); 3],
    /// Spectral tilt: harmonic k gets 1/k^tilt.
    tilt: f64,
    /// Aspiration noise mixed into the voiced parts, dB relative to the voice.
    breath_db: Option<f64>,
}

const ADULT: Timbre = Timbre {
    formants: [(700.0, 110.0), (1220.0, 120.0), (2600.0, 160.0)], // "a"
    tilt: 1.0,
    breath_db: None,
};
const CHILD: Timbre = Timbre {
    formants: [(1000.0, 150.0), (1600.0, 180.0), (3300.0, 250.0)],
    tilt: 1.0,
    breath_db: None,
};
/// Breathy: steep tilt (weak upper harmonics) and aspiration noise; HNR 8 dB.
const BREATHY: Timbre = Timbre {
    tilt: 2.0,
    breath_db: Some(-8.0),
    ..ADULT
};
/// Very breathy (almost whispered singing): HNR 3 dB.
const VERY_BREATHY: Timbre = Timbre {
    breath_db: Some(-3.0),
    ..BREATHY
};

fn formant_gain(t: &Timbre, f: f64) -> f64 {
    0.15 + t
        .formants
        .iter()
        .map(|&(c, b)| 1.0 / (1.0 + ((f - c) / b).powi(2)))
        .sum::<f64>()
}

/// A rendered take: samples and the true f0 per sample (None = no voice).
struct Take {
    x: Vec<f32>,
    truth: Vec<Option<f64>>,
}

fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|&v| (v as f64).powi(2)).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

fn dbfs(x: &[f32]) -> f64 {
    20.0 * rms(x).max(1e-12).log10()
}

/// One-pole low-pass (state carried), used for room noise, breath and the "s" (as residue).
fn lowpass(x: &mut [f64], cut_hz: f64) {
    let a = (-TAU * cut_hz / SRF).exp();
    let mut y = 0.0;
    for v in x {
        y = (1.0 - a) * *v + a * y;
        *v = y;
    }
}

fn noise(n: usize, seed: u64, high: bool) -> Vec<f64> {
    let mut rng = Rng(seed);
    let white: Vec<f64> = (0..n).map(|_| rng.next()).collect();
    let mut low = white.clone();
    lowpass(&mut low, if high { 3000.0 } else { 1200.0 });
    if high {
        white.iter().zip(&low).map(|(w, l)| w - l).collect()
    } else {
        low
    }
}

fn scale_to(x: &mut [f64], dbfs: f64) {
    let r = (x.iter().map(|v| v * v).sum::<f64>() / x.len().max(1) as f64).sqrt();
    let g = 10f64.powf(dbfs / 20.0) / r.max(1e-12);
    x.iter_mut().for_each(|v| *v *= g);
}

/// Voice at −18 dBFS RMS (while singing), 15 ms attack/release per note.
fn render(segs: &[Seg], timbre: Timbre, seed: u64) -> Take {
    let mut x: Vec<f32> = Vec::new();
    let mut truth = Vec::new();
    let mut phase = 0.0f64;
    let level = 10f64.powf(-18.0 / 20.0) * 2f64.sqrt() * 0.35;
    let mut seed = seed;
    for seg in segs {
        seed += 1;
        match *seg {
            Seg::Silence(s) => {
                let n = (s * SRF) as usize;
                x.extend(std::iter::repeat_n(0.0, n));
                truth.extend(std::iter::repeat_n(None, n));
            }
            Seg::Noise(s, db, high) => {
                let mut v = noise((s * SRF) as usize, seed, high);
                scale_to(&mut v, db);
                truth.extend(std::iter::repeat_n(None, v.len()));
                x.extend(v.iter().map(|&s| s as f32));
            }
            Seg::Note {
                from,
                to,
                glide_s,
                secs,
                vib,
            } => {
                let n = (secs * SRF) as usize;
                let ramp = (0.015 * SRF) as usize;
                let mut voice = Vec::with_capacity(n);
                for i in 0..n {
                    let t = i as f64 / SRF;
                    let base = if t < glide_s {
                        // Smooth (cosine) glide, like a sung portamento.
                        from + (to - from) * (1.0 - (std::f64::consts::PI * t / glide_s).cos())
                            / 2.0
                    } else {
                        to
                    };
                    let cents = vib.1 * (TAU * vib.0 * t).sin();
                    let f0 = hz(base) * 2f64.powf(cents / 1200.0);
                    phase += f0 / SRF;
                    let mut s = 0.0;
                    let mut k = 1;
                    while (k as f64) * f0 < 5000.0 {
                        let f = k as f64 * f0;
                        s += formant_gain(&timbre, f) / (k as f64).powf(timbre.tilt)
                            * (TAU * k as f64 * phase).sin();
                        k += 1;
                    }
                    voice.push(level * s);
                    truth.push(Some(f0));
                }
                // Aspiration noise at `breath_db` relative to the harmonics (HNR = −breath_db).
                if let Some(db) = timbre.breath_db {
                    let r = (voice.iter().map(|v| v * v).sum::<f64>() / n as f64).sqrt();
                    let mut breath = noise(n, seed, false);
                    scale_to(&mut breath, 20.0 * r.log10() + db);
                    voice.iter_mut().zip(&breath).for_each(|(v, b)| *v += b);
                }
                for (i, v) in voice.iter().enumerate() {
                    let env = (i.min(n - 1 - i) as f64 / ramp as f64).min(1.0);
                    x.push((env * v) as f32);
                }
            }
        }
    }
    let mut t = Take { x, truth };
    normalize(&mut t);
    t
}

/// The sung parts at −18 dBFS RMS (after any filtering, like the mic gain would).
fn normalize(t: &mut Take) {
    let voiced: Vec<f32> =
        t.x.iter()
            .zip(&t.truth)
            .filter(|(_, t)| t.is_some())
            .map(|(v, _)| *v)
            .collect();
    let g = 10f64.powf((-18.0 - dbfs(&voiced)) / 20.0) as f32;
    t.x.iter_mut().for_each(|v| *v *= g);
}

/// Continuous room noise (pink-ish) at `snr_db` below the sung level; returns its dBFS.
fn add_room_noise(t: &mut Take, snr_db: f64, seed: u64) -> f64 {
    let mut v = noise(t.x.len(), seed, false);
    lowpass(&mut v, 600.0);
    scale_to(&mut v, -18.0 - snr_db);
    for (x, n) in t.x.iter_mut().zip(&v) {
        *x += *n as f32;
    }
    -18.0 - snr_db
}

/// Reverb: direct sound + velvet-noise tail (2000 taps/s) decaying 60 dB in `rt60` s.
fn add_reverb(t: &mut Take, rt60: f64, seed: u64) {
    let mut rng = Rng(seed);
    let len = (rt60 * SRF) as usize;
    let step = (SRF / 2000.0) as usize;
    let mut taps = Vec::new();
    let mut at = (0.005 * SRF) as usize; // first reflection after 5 ms
    while at < len {
        let pos = at + ((rng.next() + 1.0) * 0.5 * step as f64) as usize;
        let decay = 10f64.powf(-3.0 * pos as f64 / len as f64);
        taps.push((pos, (rng.next().signum() * decay * 0.12) as f32));
        at += step;
    }
    let dry = t.x.clone();
    let mut wet = dry.clone();
    wet.extend(std::iter::repeat_n(0.0, len));
    for (pos, g) in taps {
        for (i, &d) in dry.iter().enumerate() {
            wet[i + pos] += g * d;
        }
    }
    t.truth.extend(std::iter::repeat_n(None, len));
    t.x = wet;
}

/// High-pass (2nd order, Butterworth) like a laptop microphone's bass roll-off.
fn highpass(t: &mut Take, cut_hz: f64) {
    let w = TAU * cut_hz / SRF;
    let (cw, sw) = (w.cos(), w.sin());
    let alpha = sw / 2f64.sqrt();
    let a0 = 1.0 + alpha;
    let b = [
        (1.0 + cw) / 2.0 / a0,
        -(1.0 + cw) / a0,
        (1.0 + cw) / 2.0 / a0,
    ];
    let a = [-2.0 * cw / a0, (1.0 - alpha) / a0];
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    for v in &mut t.x {
        let x0 = *v as f64;
        let y0 = b[0] * x0 + b[1] * x1 + b[2] * x2 - a[0] * y1 - a[1] * y2;
        (x2, x1, y2, y1) = (x1, x0, y1, y0);
        *v = y0 as f32;
    }
    normalize(t);
}

#[derive(Debug, Default)]
struct Stats {
    frames: usize,
    detected: f64,
    median_cents: f64,
    p90_cents: f64,
    octave: f64,
    delay_ms: f64,
    false_pos: f64,
}

fn cents(f: f64, truth: f64) -> f64 {
    1200.0 * (f / truth).log2()
}

/// `guard_s`: frames this long after voice ends are neither voice nor silence (reverb tail).
fn measure(t: &Take, noise_floor_dbfs: f64, guard_s: f64) -> Stats {
    measure_at(t, noise_floor_dbfs, guard_s, 10.0)
}

fn measure_at(t: &Take, noise_floor_dbfs: f64, guard_s: f64, margin_db: f32) -> Stats {
    let cfg = CaptureConfig {
        noise_floor_dbfs: noise_floor_dbfs as f32,
        gate_margin_db: margin_db,
    };
    let frames: Vec<AnalysisFrame> = analyze_buffer(&t.x, SR, &cfg);
    let win = window_len(SR);
    let guard = (guard_s * SRF) as usize;
    // Last voice sample at or before i (for the guard).
    let mut last_voice = vec![None; t.truth.len()];
    let mut lv = None;
    for (i, v) in t.truth.iter().enumerate() {
        if v.is_some() {
            lv = Some(i);
        }
        last_voice[i] = lv;
    }
    let (mut errs, mut voice_frames, mut detected, mut octave) = (Vec::new(), 0, 0, 0);
    let (mut silent, mut fp) = (0, 0);
    for f in &frames {
        let (a, b) = (f.sample_index as usize, f.sample_index as usize + win);
        if b > t.truth.len() {
            break;
        }
        let w = &t.truth[a..b];
        if w.iter().all(Option::is_some) {
            voice_frames += 1;
            let truth = t.truth[a + win / 2].unwrap_or(0.0);
            if let (true, Some(f0)) = (f.voiced, f.f0_hz) {
                detected += 1;
                let c = cents(f0 as f64, truth);
                if c.abs() > 600.0 {
                    octave += 1;
                } else {
                    errs.push(c.abs());
                }
            }
        } else if w.iter().all(Option::is_none)
            && last_voice[b - 1].is_none_or(|l| b - 1 - l > guard + win)
        {
            silent += 1;
            if f.voiced {
                fp += 1;
            }
        }
    }
    // Onset delay: from a note start after ≥ 100 ms without voice to the centre of the first
    // frame reading it within 50 cents.
    let mut delays = Vec::new();
    let gap = (0.1 * SRF) as usize;
    for i in gap..t.truth.len() {
        if t.truth[i].is_some() && t.truth[i - gap..i].iter().all(Option::is_none) {
            let hit = frames.iter().find(|f| {
                let c = f.sample_index as usize + win / 2;
                c + win / 2 > i
                    && c < t.truth.len()
                    && f.voiced
                    && t.truth[c]
                        .zip(f.f0_hz)
                        .is_some_and(|(tr, f0)| cents(f0 as f64, tr).abs() <= 50.0)
            });
            if let Some(h) = hit {
                delays.push((h.sample_index as f64 + win as f64 / 2.0 - i as f64) / SRF * 1000.0);
            }
        }
    }
    let pct = |v: &mut Vec<f64>, q: f64| {
        v.sort_by(f64::total_cmp);
        v.get(((v.len() as f64 - 1.0) * q).round() as usize)
            .copied()
            .unwrap_or(f64::NAN)
    };
    Stats {
        frames: voice_frames,
        detected: detected as f64 / voice_frames.max(1) as f64,
        median_cents: pct(&mut errs, 0.5),
        p90_cents: pct(&mut errs, 0.9),
        octave: octave as f64 / detected.max(1) as f64,
        delay_ms: pct(&mut delays, 0.5),
        false_pos: fp as f64 / silent.max(1) as f64,
    }
}

/// A short phrase with rests: three notes around `center` (MIDI).
fn phrase(center: f64) -> Vec<Seg> {
    vec![
        Seg::Silence(0.3),
        note(center, 0.8),
        Seg::Silence(0.25),
        note(center + 4.0, 0.6),
        Seg::Silence(0.3),
        note(center - 3.0, 0.9),
        Seg::Silence(0.4),
    ]
}

fn vibrato(center: f64, rate: f64, depth: f64) -> Vec<Seg> {
    let v = |m: f64, s: f64| Seg::Note {
        from: m,
        to: m,
        glide_s: 0.0,
        secs: s,
        vib: (rate, depth),
    };
    vec![
        Seg::Silence(0.3),
        v(center, 1.2),
        Seg::Silence(0.3),
        v(center + 5.0, 1.2),
        Seg::Silence(0.4),
    ]
}

/// Each scenario: name, take, noise floor for the gate (calibration), reverb guard.
fn bank() -> Vec<(&'static str, Take, f64, f64)> {
    let quiet = |name, take| (name, take, -60.0, 0.0);
    let mut v = vec![
        quiet("limpa A3–C#4", render(&phrase(57.0), ADULT, 1)),
        quiet(
            "vibrato 5 Hz ±100c",
            render(&vibrato(57.0, 5.0, 100.0), ADULT, 2),
        ),
        quiet(
            "vibrato 6 Hz ±80c",
            render(&vibrato(62.0, 6.0, 80.0), ADULT, 3),
        ),
        quiet(
            "vibrato 7 Hz ±50c",
            render(&vibrato(64.0, 7.0, 50.0), ADULT, 4),
        ),
        quiet("soprosa (HNR 8 dB)", render(&phrase(57.0), BREATHY, 5)),
        quiet(
            "muito soprosa (HNR 3 dB)",
            render(&phrase(57.0), VERY_BREATHY, 15),
        ),
    ];
    // E2 (40) .. A2 (45): male low range.
    let low = vec![
        Seg::Silence(0.3),
        note(40.0, 0.8),
        Seg::Silence(0.25),
        note(43.0, 0.8),
        Seg::Silence(0.25),
        note(45.0, 0.8),
        Seg::Silence(0.4),
    ];
    v.push(("grave E2–A2", render(&low, ADULT, 6), -60.0, 0.0));
    let mut laptop = render(&low, ADULT, 7);
    highpass(&mut laptop, 200.0);
    v.push(("grave E2–A2, mic. de notebook", laptop, -60.0, 0.0));
    let high = vec![
        Seg::Silence(0.3),
        note(72.0, 0.8),
        Seg::Silence(0.25),
        note(79.0, 0.8),
        Seg::Silence(0.25),
        note(84.0, 0.8),
        Seg::Silence(0.4),
    ];
    v.push(("aguda C5–C6", render(&high, CHILD, 8), -60.0, 0.0));
    let glide = |from: f64, to: f64, s: f64| Seg::Note {
        from,
        to,
        glide_s: 0.15,
        secs: s,
        vib: (0.0, 0.0),
    };
    let port = vec![
        Seg::Silence(0.3),
        note(57.0, 0.6),
        glide(57.0, 64.0, 0.7),
        glide(64.0, 60.0, 0.7),
        Seg::Silence(0.4),
    ];
    v.push(("portamento", render(&port, ADULT, 9), -60.0, 0.0));
    let cons = vec![
        Seg::Silence(0.3),
        note(57.0, 0.5),
        Seg::Noise(0.12, -30.0, true), // "s"
        note(60.0, 0.5),
        Seg::Noise(0.3, -40.0, false), // breath
        Seg::Silence(0.15),
        note(62.0, 0.5),
        Seg::Noise(0.03, -24.0, true), // "t" burst
        Seg::Silence(0.12),
        note(59.0, 0.5),
        Seg::Silence(0.4),
    ];
    v.push((
        "consoantes e respiração",
        render(&cons, ADULT, 10),
        -60.0,
        0.0,
    ));
    for (snr, name) in [
        (20.0, "ruído de sala SNR 20 dB"),
        (10.0, "ruído de sala SNR 10 dB"),
    ] {
        let mut t = render(&phrase(57.0), ADULT, 11);
        let floor = add_room_noise(&mut t, snr, 12);
        v.push((name, t, floor, 0.0));
    }
    let mut t = render(&low, ADULT, 16);
    let floor = add_room_noise(&mut t, 10.0, 17);
    v.push(("grave E2–A2 + ruído SNR 10 dB", t, floor, 0.0));
    let mut t = render(&vibrato(62.0, 6.0, 80.0), ADULT, 18);
    let floor = add_room_noise(&mut t, 10.0, 19);
    v.push(("vibrato 6 Hz + ruído SNR 10 dB", t, floor, 0.0));
    // Weak fundamental + noise: the octave-UP risk of a looser period choice.
    let mut t = render(&low, BREATHY, 20);
    highpass(&mut t, 200.0);
    v.push(("grave soprosa, mic. de notebook", t, -60.0, 0.0));
    let mut t = render(&low, ADULT, 21);
    highpass(&mut t, 200.0);
    let floor = add_room_noise(&mut t, 10.0, 22);
    v.push(("grave, notebook + ruído SNR 10 dB", t, floor, 0.0));
    let mut rev = render(&phrase(57.0), ADULT, 13);
    add_reverb(&mut rev, 0.4, 14);
    v.push(("eco RT60 0,4 s", rev, -60.0, 0.4));
    // T-022-28: household noise at SNR 20 dB, the floor calibrated as the app does.
    let mut t = render(&phrase(57.0), ADULT, 23);
    let floor = add_noise(&mut t, &|n| air_conditioner(n, 60.0, 24), 20.0);
    v.push(("ar-condicionado 60 Hz SNR 20 dB", t, floor, 0.0));
    let mut t = render(&low, ADULT, 25);
    let floor = add_noise(&mut t, &|n| power_supply(n, 2200.0, 26), 20.0);
    v.push(("grave + fonte 2,2 kHz SNR 20 dB", t, floor, 0.0));
    let mut t = render(&high, CHILD, 27);
    small_room(&mut t, 28);
    highpass(&mut t, 200.0);
    let floor = add_noise(&mut t, &|n| fan_unit(n, 29), 20.0);
    v.push((
        "aguda, sala pequena + notebook + ventilador SNR 20 dB",
        t,
        floor,
        0.25,
    ));
    v
}

/// Minimum detection per scenario. Below 95% only where the limit is not the detector:
/// at SNR 10 dB the voice sits at the noise gate (SPEC-004 R4: floor + 10 dB), and a low breathy
/// voice through a laptop mic has no reliable period left (confidence < 0.6, by design).
fn min_detected(name: &str) -> f64 {
    if name.contains("grave soprosa, mic.") {
        0.0
    } else if name.contains("SNR 10") {
        0.6
    } else if name.contains("muito soprosa") {
        0.9
    } else {
        0.95
    }
}

/// Prints the table (docs/testing/pitch-robustness.md) and checks every scenario: no octave
/// errors (≤ 1%), no voice in silence (≤ 1%), median ≤ 15 cents, onset ≤ 50 ms.
#[test]
fn bank_meets_the_targets() {
    println!(
        "| Cenário | Quadros | Detectado | Mediana (c) | p90 (c) | Oitava | Atraso (ms) | Falso positivo |"
    );
    println!("|---|---|---|---|---|---|---|---|");
    let mut failed = Vec::new();
    for (name, take, floor, guard) in bank() {
        let s = measure(&take, floor, guard);
        println!(
            "| {name} | {} | {:.1}% | {:.1} | {:.1} | {:.1}% | {:.0} | {:.1}% |",
            s.frames,
            s.detected * 100.0,
            s.median_cents,
            s.p90_cents,
            s.octave * 100.0,
            s.delay_ms,
            s.false_pos * 100.0
        );
        let min = min_detected(name);
        let ok = s.detected >= min
            && s.octave <= 0.01
            && s.false_pos <= 0.01
            && (s.detected == 0.0 || s.median_cents <= 15.0)
            && (min < 0.9 || s.delay_ms <= 50.0);
        if !ok {
            failed.push(name);
        }
    }
    assert!(failed.is_empty(), "below target: {failed:?}");
}

/// Real voices, local only (Law 19: CC a cappellas never committed). MON_ACAPELLA_DIR holds
/// aN.f32 (mono f32 LE, 44.1 kHz). No ground truth: counts voiced frames more than 900 cents
/// from the median of their ±100 ms voiced neighbourhood (octave outliers).
#[test]
#[ignore = "needs local CC a cappellas in MON_ACAPELLA_DIR"]
fn real_voices_octave_outliers() {
    let dir =
        std::path::PathBuf::from(std::env::var("MON_ACAPELLA_DIR").expect("MON_ACAPELLA_DIR"));
    for n in 1..=4 {
        let Ok(bytes) = std::fs::read(dir.join(format!("a{n}.f32"))) else {
            continue;
        };
        let x: Vec<f32> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect();
        let frames = analyze_buffer(&x, 44_100, &CaptureConfig::default());
        let pitch: Vec<Option<f64>> = frames
            .iter()
            .map(|f| {
                f.voiced
                    .then_some(f.f0_hz)
                    .flatten()
                    .map(|h| 1200.0 * (h as f64 / 440.0).log2())
            })
            .collect();
        let (mut voiced, mut outliers) = (0, 0);
        for i in 0..pitch.len() {
            let Some(c) = pitch[i] else { continue };
            voiced += 1;
            let mut near: Vec<f64> = pitch[i.saturating_sub(10)..(i + 11).min(pitch.len())]
                .iter()
                .flatten()
                .copied()
                .collect();
            near.sort_by(f64::total_cmp);
            if (c - near[near.len() / 2]).abs() > 900.0 {
                outliers += 1;
            }
        }
        println!(
            "a{n}: {voiced} voiced frames, {outliers} octave outliers ({:.2}%)",
            outliers as f64 * 100.0 / voiced.max(1) as f64
        );
    }
}

// ---------- T-022-08: gate margin study (SPEC-004 R4: voiced = RMS ≥ floor + margin) ----------

const MARGINS: [f32; 4] = [4.0, 6.0, 8.0, 10.0];

/// The app's calibration (SPEC-004 R6): p90 of the frame RMS over 3 s of the noise alone.
fn calibrated(noise: &[f32]) -> f64 {
    let frames = analyze_buffer(noise, SR, &CaptureConfig::default());
    f64::from(calibrate_noise(&frames).noise_floor_dbfs)
}

fn to_f32(v: &[f64]) -> Vec<f32> {
    v.iter().map(|&s| s as f32).collect()
}

/// Room noise (the bank's pink-ish one) at `dbfs`, `secs` long.
fn room(secs: f64, dbfs: f64, seed: u64) -> Vec<f32> {
    let mut v = noise((secs * SRF) as usize, seed, false);
    lowpass(&mut v, 600.0);
    scale_to(&mut v, dbfs);
    to_f32(&v)
}

/// Laptop microphone self-noise: white, `dbfs`.
fn hiss(secs: f64, dbfs: f64, seed: u64) -> Vec<f32> {
    let mut rng = Rng(seed);
    let mut v: Vec<f64> = (0..(secs * SRF) as usize).map(|_| rng.next()).collect();
    scale_to(&mut v, dbfs);
    to_f32(&v)
}

/// A fan: broadband rumble plus its blade-pass hum (90 Hz and harmonics, 6 dB under the
/// rumble), slowly wavering in level (±1 dB, 0.3 Hz).
fn fan(secs: f64, dbfs: f64, seed: u64) -> Vec<f32> {
    let n = (secs * SRF) as usize;
    let mut rumble = noise(n, seed, false);
    lowpass(&mut rumble, 400.0);
    scale_to(&mut rumble, 0.0);
    let hum_amp = 10f64.powf(-6.0 / 20.0) * 2f64.sqrt() / 1.5;
    let mut v: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 / SRF;
            let hum: f64 = (1..=3)
                .map(|k| (TAU * 90.0 * k as f64 * t).sin() / k as f64)
                .sum();
            (rumble[i] + hum_amp * hum) * 10f64.powf((TAU * 0.3 * t).sin() / 20.0)
        })
        .collect();
    scale_to(&mut v, dbfs);
    to_f32(&v)
}

/// Typing: 6 key clicks per second (2 ms burst through a 3 kHz ring, 20 ms decay), `peak_dbfs`.
fn keyboard(secs: f64, peak_dbfs: f64, seed: u64) -> Vec<f32> {
    let n = (secs * SRF) as usize;
    let mut rng = Rng(seed);
    let mut v = vec![0.0f64; n];
    let step = (SRF / 6.0) as usize;
    let amp = 10f64.powf(peak_dbfs / 20.0);
    let mut at = (0.05 * SRF) as usize;
    while at + 2000 < n {
        let jitter = ((rng.next() + 1.0) * 0.3 * step as f64) as usize;
        for j in 0..(0.04 * SRF) as usize {
            let t = j as f64 / SRF;
            let burst = if t < 0.002 { rng.next() } else { 0.0 };
            v[at + jitter + j] +=
                amp * ((TAU * 3000.0 * t).sin() * (-t / 0.02).exp() * 0.7 + burst * 0.3);
        }
        at += step;
    }
    to_f32(&v)
}

/// Background conversation: syllables of a formant voice (100–220 Hz, falling intonation,
/// 120–260 ms) with pauses, at `dbfs` RMS while talking.
fn conversation(secs: f64, dbfs: f64, seed: u64) -> Vec<f32> {
    let mut rng = Rng(seed);
    let mut segs = Vec::new();
    let mut t = 0.0;
    while t < secs {
        let d = 0.12 + 0.07 * (rng.next() + 1.0);
        let m = 45.0 + 4.5 * (rng.next() + 1.0); // ~110–200 Hz
        segs.push(Seg::Note {
            from: m + 1.5,
            to: m,
            glide_s: d,
            secs: d,
            vib: (0.0, 0.0),
        });
        t += d;
        if rng.next() > 0.2 {
            let p = 0.05 + 0.15 * (rng.next() + 1.0);
            segs.push(Seg::Silence(p));
            t += p;
        }
    }
    let mut take = render(&segs, ADULT, seed);
    let g = 10f64.powf((dbfs + 18.0) / 20.0) as f32; // render() puts speech at −18 dBFS
    take.x.iter_mut().for_each(|v| *v *= g);
    take.x.truncate((secs * SRF) as usize);
    take.x
}

/// The video's music leaking from the speakers: a chord every 2 s plus the sung melody
/// (formant voice), `dbfs` RMS.
fn music(secs: f64, dbfs: f64, seed: u64) -> Vec<f32> {
    let n = (secs * SRF) as usize;
    let chords = [
        [48.0, 52.0, 55.0],
        [45.0, 48.0, 52.0],
        [41.0, 45.0, 48.0],
        [43.0, 47.0, 50.0],
    ];
    let mut v: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 / SRF;
            chords[(t / 2.0) as usize % 4]
                .iter()
                .map(|&m| {
                    (1..=4)
                        .map(|k| (TAU * hz(m) * k as f64 * t).sin() / k as f64)
                        .sum::<f64>()
                })
                .sum::<f64>()
        })
        .collect();
    let mut melody = Vec::new();
    let mut rng = Rng(seed);
    let mut t = 0.0;
    while t < secs {
        let d = 0.3 + 0.2 * (rng.next() + 1.0);
        melody.push(note(60.0 + (4.0 * (rng.next() + 1.0)).round(), d));
        melody.push(Seg::Silence(0.1));
        t += d + 0.1;
    }
    let sung = render(&melody, ADULT, seed);
    scale_to(&mut v, -18.0);
    for (a, b) in v.iter_mut().zip(&sung.x) {
        *a += f64::from(*b);
    }
    scale_to(&mut v, dbfs);
    to_f32(&v)
}

fn voiced_fraction(x: &[f32], floor: f64, margin: f32) -> f64 {
    let cfg = CaptureConfig {
        noise_floor_dbfs: floor as f32,
        gate_margin_db: margin,
    };
    let frames = analyze_buffer(x, SR, &cfg);
    frames.iter().filter(|f| f.voiced).count() as f64 / frames.len().max(1) as f64
}

fn mix(a: &[f32], b: &[f32]) -> Vec<f32> {
    a.iter().zip(b).map(|(x, y)| x + y).collect()
}

/// T-022-08: detection in voice and voice-like false positives for each margin. Prints the
/// tables of docs/testing/pitch-robustness.md ("Margem do gate").
#[test]
#[ignore = "study: cargo test -p audio-engine --test robustness gate -- --ignored --nocapture"]
fn gate_margin_study() {
    let head = |what: &str| {
        println!("\n| {what} | +4 dB | +6 dB | +8 dB | +10 dB |\n|---|---|---|---|---|");
    };
    head("Voz com ruído de sala (detectado / oitava)");
    let low = vec![
        Seg::Silence(0.3),
        note(40.0, 0.8),
        Seg::Silence(0.25),
        note(43.0, 0.8),
        Seg::Silence(0.25),
        note(45.0, 0.8),
        Seg::Silence(0.4),
    ];
    let voices: [(&str, Vec<Seg>); 3] = [
        ("frase A3", phrase(57.0)),
        ("grave E2–A2", low),
        ("vibrato 6 Hz", vibrato(62.0, 6.0, 80.0)),
    ];
    for snr in [20.0, 15.0, 10.0, 6.0] {
        for (i, (name, segs)) in voices.iter().enumerate() {
            let mut t = render(segs, ADULT, 30 + i as u64);
            let floor = calibrated(&room(3.0, -18.0 - snr, 99));
            let n = room(t.x.len() as f64 / SRF, -18.0 - snr, 40 + i as u64);
            t.x = mix(&t.x, &n);
            let cells: Vec<String> = MARGINS
                .iter()
                .map(|&m| {
                    let s = measure_at(&t, floor, 0.0, m);
                    format!("{:.0}% / {:.1}%", s.detected * 100.0, s.octave * 100.0)
                })
                .collect();
            println!("| {name}, SNR {snr} dB | {} |", cells.join(" | "));
        }
    }

    head("Só ruído, calibrado no próprio ruído (quadros com voz)");
    let secs = 10.0;
    let stationary: [(&str, Vec<f32>, Vec<f32>); 3] = [
        (
            "chiado do mic. de notebook (−65 dBFS)",
            hiss(3.0, -65.0, 1),
            hiss(secs, -65.0, 2),
        ),
        (
            "ruído de sala (−45 dBFS)",
            room(3.0, -45.0, 3),
            room(secs, -45.0, 4),
        ),
        (
            "ventilador com zumbido de 90 Hz (−45 dBFS)",
            fan(3.0, -45.0, 5),
            fan(secs, -45.0, 6),
        ),
    ];
    for (name, cal, x) in stationary {
        let floor = calibrated(&cal);
        let cells: Vec<String> = MARGINS
            .iter()
            .map(|&m| format!("{:.1}%", voiced_fraction(&x, floor, m) * 100.0))
            .collect();
        println!("| {name} | {} |", cells.join(" | "));
    }

    head("Eventos acima do piso calibrado (chiado a −60 dBFS; quadros com voz)");
    let base = hiss(secs, -60.0, 7);
    let floor = calibrated(&hiss(3.0, -60.0, 8));
    let mut events: Vec<(String, Vec<f32>)> = vec![(
        "teclado, cliques a −30 dBFS de pico".into(),
        mix(&base, &keyboard(secs, -30.0, 9)),
    )];
    for above in [3.0, 6.0, 9.0, 12.0] {
        events.push((
            format!("conversa ao fundo, piso + {above} dB"),
            mix(&base, &conversation(secs, floor + above, 10)),
        ));
    }
    for above in [3.0, 6.0, 9.0, 12.0] {
        events.push((
            format!("música vazando, piso + {above} dB"),
            mix(&base, &music(secs, floor + above, 11)),
        ));
    }
    for (name, x) in events {
        let cells: Vec<String> = MARGINS
            .iter()
            .map(|&m| format!("{:.1}%", voiced_fraction(&x, floor, m) * 100.0))
            .collect();
        println!("| {name} | {} |", cells.join(" | "));
    }
}

/// Local CC a cappellas with room noise added (MON_ACAPELLA_DIR, aN.f32 mono 44.1 kHz):
/// voiced frames per margin, relative to the clean take at +10 dB.
#[test]
#[ignore = "needs local CC a cappellas in MON_ACAPELLA_DIR"]
fn gate_margin_real_voices() {
    let dir =
        std::path::PathBuf::from(std::env::var("MON_ACAPELLA_DIR").expect("MON_ACAPELLA_DIR"));
    println!("\n| Acapella + ruído | +4 dB | +6 dB | +8 dB | +10 dB |\n|---|---|---|---|---|");
    for n in 1..=4 {
        let Ok(bytes) = std::fs::read(dir.join(format!("a{n}.f32"))) else {
            continue;
        };
        let x: Vec<f32> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect();
        let sr = 44_100u32;
        let clean = analyze_buffer(&x, sr, &CaptureConfig::default());
        let reference = clean.iter().filter(|f| f.voiced).count() as f64;
        // Sung level: p90 of the frame RMS of the voiced frames.
        let mut lv: Vec<f32> = clean
            .iter()
            .filter(|f| f.voiced)
            .map(|f| f.rms_dbfs)
            .collect();
        lv.sort_by(f32::total_cmp);
        let sung = f64::from(lv[lv.len() / 2]);
        for snr in [20.0, 10.0] {
            let mut nz = noise(x.len(), 50 + n, false);
            lowpass(&mut nz, 600.0);
            scale_to(&mut nz, sung - snr);
            let noisy: Vec<f32> = x.iter().zip(&nz).map(|(a, b)| a + *b as f32).collect();
            let cal: Vec<f32> = nz[..3 * sr as usize].iter().map(|&v| v as f32).collect();
            let floor = f64::from(
                calibrate_noise(&analyze_buffer(&cal, sr, &CaptureConfig::default()))
                    .noise_floor_dbfs,
            );
            let cells: Vec<String> = MARGINS
                .iter()
                .map(|&m| {
                    let cfg = CaptureConfig {
                        noise_floor_dbfs: floor as f32,
                        gate_margin_db: m,
                    };
                    let v = analyze_buffer(&noisy, sr, &cfg)
                        .iter()
                        .filter(|f| f.voiced)
                        .count();
                    format!("{:.0}%", v as f64 * 100.0 / reference)
                })
                .collect();
            println!(
                "| a{n}, SNR {snr} dB (mediana do canto) | {} |",
                cells.join(" | ")
            );
        }
    }
}

// ---------- T-022-28: fan / air conditioner / power supply noise, small-room echo ----------

/// An air conditioner: broadband (pink-ish, below 1.2 kHz) plus the compressor's mains hum
/// (`mains` Hz and harmonics, strongest at 2× as in a transformer), 6 dB under the broadband,
/// slowly wavering (±1 dB, 0.2 Hz). Unit RMS.
fn air_conditioner(n: usize, mains: f64, seed: u64) -> Vec<f64> {
    let mut v = noise(n, seed, false);
    scale_to(&mut v, 0.0);
    let hum = [(1.0, 0.5), (2.0, 1.0), (3.0, 0.4), (4.0, 0.25)];
    let norm = hum.iter().map(|h| h.1 * h.1 / 2.0).sum::<f64>().sqrt();
    let g = 10f64.powf(-6.0 / 20.0) / norm;
    for (i, x) in v.iter_mut().enumerate() {
        let t = i as f64 / SRF;
        let h: f64 = hum
            .iter()
            .map(|&(k, a)| a * (TAU * mains * k * t).sin())
            .sum();
        *x = (*x + g * h) * 10f64.powf((TAU * 0.2 * t).sin() / 20.0);
    }
    scale_to(&mut v, 0.0);
    v
}

/// A power supply / charger: coil whine (a steady tone at `whine` Hz, the loudest part), mains
/// hum at 120 Hz, and a faint hiss 20 dB under the whine. Unit RMS.
fn power_supply(n: usize, whine: f64, seed: u64) -> Vec<f64> {
    let mut rng = Rng(seed);
    let mut v: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 / SRF;
            (TAU * whine * t).sin() + 0.3 * (TAU * 120.0 * t).sin() + 0.07 * rng.next()
        })
        .collect();
    scale_to(&mut v, 0.0);
    v
}

/// The fan of T-022-08 (rumble + 90 Hz blade hum), unit RMS.
fn fan_unit(n: usize, seed: u64) -> Vec<f64> {
    let mut v: Vec<f64> = fan(n as f64 / SRF + 0.01, 0.0, seed)
        .iter()
        .take(n)
        .map(|&s| f64::from(s))
        .collect();
    scale_to(&mut v, 0.0);
    v
}

/// `noise` (unit RMS) at `snr_db` under the sung level (−18 dBFS); returns the floor the
/// app's calibration measures on 3 s of that noise alone (p90 of the frames).
fn add_noise(t: &mut Take, noise: &dyn Fn(usize) -> Vec<f64>, snr_db: f64) -> f64 {
    let g = 10f64.powf((-18.0 - snr_db) / 20.0);
    let v = noise(t.x.len());
    for (x, n) in t.x.iter_mut().zip(&v) {
        *x += (n * g) as f32;
    }
    let cal: Vec<f32> = noise(3 * SR as usize)
        .iter()
        .map(|n| (n * g) as f32)
        .collect();
    calibrated(&cal)
}

/// A small room (a bedroom, the laptop on a desk): early reflections at 3–12 ms plus a short
/// tail (RT60 0.25 s).
fn small_room(t: &mut Take, seed: u64) {
    let dry = t.x.clone();
    for (ms, g) in [(3.1, 0.5), (5.7, 0.4), (8.9, 0.3), (12.3, 0.25)] {
        let d = (ms / 1000.0 * SRF) as usize;
        for i in d..t.x.len() {
            t.x[i] += g * dry[i - d];
        }
    }
    add_reverb(t, 0.25, seed);
}

/// T-022-28: the bank's voices with fan, air-conditioner and power-supply noise (SNR 20 and
/// 10 dB, floor calibrated as the app does), alone and with a small room + laptop mic.
#[test]
#[ignore = "study: cargo test -p audio-engine --release --test robustness room -- --ignored --nocapture"]
fn room_noise_study() {
    let low = vec![
        Seg::Silence(0.3),
        note(40.0, 0.8),
        Seg::Silence(0.25),
        note(43.0, 0.8),
        Seg::Silence(0.25),
        note(45.0, 0.8),
        Seg::Silence(0.4),
    ];
    let high = vec![
        Seg::Silence(0.3),
        note(72.0, 0.8),
        Seg::Silence(0.25),
        note(79.0, 0.8),
        Seg::Silence(0.25),
        note(84.0, 0.8),
        Seg::Silence(0.4),
    ];
    let voices: [(&str, Vec<Seg>, Timbre); 5] = [
        ("frase A3", phrase(57.0), ADULT),
        ("grave E2–A2", low, ADULT),
        ("aguda C5–C6", high, CHILD),
        ("vibrato 6 Hz", vibrato(62.0, 6.0, 80.0), ADULT),
        ("soprosa", phrase(57.0), BREATHY),
    ];
    type Noise = (&'static str, Box<dyn Fn(usize) -> Vec<f64>>);
    let noises: Vec<Noise> = vec![
        ("ventilador", Box::new(|n| fan_unit(n, 31))),
        ("ar-cond. 60 Hz", Box::new(|n| air_conditioner(n, 60.0, 32))),
        ("ar-cond. 50 Hz", Box::new(|n| air_conditioner(n, 50.0, 33))),
        ("fonte 2,2 kHz", Box::new(|n| power_supply(n, 2200.0, 34))),
        ("fonte 8 kHz", Box::new(|n| power_supply(n, 8000.0, 35))),
    ];
    println!(
        "\n| Voz | Ruído | SNR | Ambiente | Detectado | Mediana (c) | Oitava | Atraso (ms) | Falso positivo |\n|---|---|---|---|---|---|---|---|---|"
    );
    for (vname, segs, timbre) in &voices {
        for (nname, noise) in &noises {
            for snr in [20.0, 10.0] {
                for room in [false, true] {
                    let mut t = render(segs, *timbre, 40);
                    if room {
                        small_room(&mut t, 41);
                        highpass(&mut t, 200.0);
                    }
                    let floor = add_noise(&mut t, noise.as_ref(), snr);
                    let s = measure(&t, floor, if room { 0.25 } else { 0.0 });
                    println!(
                        "| {vname} | {nname} | {snr} dB | {} | {:.1}% | {:.1} | {:.1}% | {:.0} | {:.1}% |",
                        if room {
                            "sala pequena + notebook"
                        } else {
                            "seco"
                        },
                        s.detected * 100.0,
                        s.median_cents,
                        s.octave * 100.0,
                        s.delay_ms,
                        s.false_pos * 100.0
                    );
                }
            }
        }
    }
}
