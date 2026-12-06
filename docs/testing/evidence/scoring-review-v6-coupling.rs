// ARCHIVED COPY (not compiled), T-022-18. Two local probe files, separated below.
// The study ran each one three times, with the scorer switched by a temporary env var MON_COUPLING
// (unset = v6 before T-022-18, "a" = wide R/S ramp, "b" = key-relative R/S). The switch is gone; these now
// print the final rule only. Part 1 → crates/scoring-engine/tests/qa_coupling.rs; part 2 →
// crates/song-analysis/tests/qa_coupling.rs (MON_ACAPELLA_DIR, local CC a cappellas, Law 19).

// ===== Part 1: synthetic probes =====
#![allow(dead_code)]
//! LOCAL STUDY T-022-18 (not committed). Run with MON_COUPLING unset / a / b.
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


fn sc(song: &Song, d: Difficulty, frames: &[VoiceFrame]) -> f32 {
    let mut b = Scorer::new(&reference(song), 0, d);
    for f in frames {
        b.push(*f);
    }
    b.finish().score
}

fn mode() -> String {
    std::env::var("MON_COUPLING").unwrap_or_else(|_| "v6".into())
}

#[test]
fn c1_constant_detune() {
    eprintln!("\n### [{}] desafinação constante (voz realista) — Fácil / Normal / Difícil", mode());
    for (name, song) in [("regressão", regression_song()), ("frase", phrase_song()), ("notas de 3 s", long_song())] {
        let end = song_end(&song);
        for c in [0.0, 25.0, 50.0, 75.0, 100.0, 125.0, 150.0, 200.0, -100.0] {
            let p = |t: f64| note_at(&song, t).map(|n| n.2 + c / 100.0);
            let f = pipeline(&render(end, p, |_| 1.0, 1));
            let v: Vec<String> = [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard]
                .iter()
                .map(|&d| format!("{:.1}", sc(&song, d, &f)))
                .collect();
            eprintln!("| {name} | {c:+.0} c | {} |", v.join(" / "));
        }
    }
}

#[test]
fn c2_singers() {
    eprintln!("\n### [{}] cantores (Normal, média de 3 sementes)", mode());
    let s = |detune, late, vibrato, breath, scoop| Singer { detune, late, vibrato, breath, scoop };
    let levels = [
        ("perfeito", s(0.0, 0.0, 0.0, 0.0, 0.0)),
        ("profissional", s(0.0, 30.0, 60.0, 80.0, 0.0)),
        ("bom amador (+30 c, 100 ms)", s(30.0, 100.0, 40.0, 150.0, 100.0)),
        ("amador (+50 c, 150 ms)", s(50.0, 150.0, 30.0, 200.0, 150.0)),
        ("amador meio tom (+100 c ±50%, 100 ms)", s(100.0, 100.0, 40.0, 150.0, 100.0)),
        ("amador meio tom abaixo (−100 c ±50%, 100 ms)", s(-100.0, 100.0, 40.0, 150.0, 100.0)),
        ("meio tom, ritmo perfeito (+100 c ±50%)", s(100.0, 0.0, 30.0, 0.0, 0.0)),
    ];
    for (name, song) in [("regressão", regression_song()), ("frase", phrase_song())] {
        for (label, l) in levels {
            let m: f32 = (1..=3).map(|seed| sc(&song, Difficulty::Normal, &take(&song, l, seed))).sum::<f32>() / 3.0;
            eprintln!("| {name} | {label} | {m:.1} |");
        }
    }
}

fn trill(t: f64, hz: f64, lo: f64, hi: f64) -> f64 {
    if ((t / 1000.0) * hz * 2.0) as i64 % 2 == 0 { lo } else { hi }
}

#[test]
fn c3_cheats() {
    eprintln!("\n### [{}] trapaças (Normal; Fácil entre parênteses)", mode());
    let mut w = Wobble::new(0x5EED, 8);
    let wob: Vec<f64> = (0..6000).map(|_| w.next()).collect();
    for (name, song) in [("regressão", regression_song()), ("frase", phrase_song())] {
        let song = &song;
        let end = song_end(song);
        let run = |label: &str, p: &dyn Fn(f64) -> Option<f64>| {
            let f = pipeline(&render(end, p, |_| 1.0, 1));
            eprintln!(
                "| {name} | {label} | {:.1} ({:.1}) |",
                sc(song, Difficulty::Normal, &f),
                sc(song, Difficulty::Easy, &f)
            );
        };
        run("E1 trinado ±100 c 6 Hz", &|t| note_at(song, t).map(|n| n.2 + trill(t, 6.0, -100.0, 100.0) / 100.0));
        run("E1 senoide ±150 c 5,5 Hz", &|t| note_at(song, t).map(|n| n.2 + 1.5 * (TAU * 5.5 * t / 1000.0).sin()));
        run("E1 aleatória ±150 c (80 ms)", &|t| note_at(song, t).map(|n| n.2 + 1.5 * wob[(t / 10.0) as usize]));
        run("E1 +1 st / +11 st a cada 100 ms", &|t| note_at(song, t).map(|n| n.2 + if (t / 100.0) as i64 % 2 == 0 { 1.0 } else { 11.0 }));
        run("sirene 1 oitava 400 ms", &|t: f64| Some(60.0 + 6.0 + 6.0 * (TAU * t / 400.0).sin()));
        // Best of 12 base pitches for the pitch-free cheats.
        let best = |label: &str, f: &dyn Fn(f64, f64) -> Option<f64>| {
            let (mut bn, mut be, mut bpc) = (0f32, 0f32, 0);
            for pc in 0..12 {
                let base = 60.0 + pc as f64;
                let fr = pipeline(&render(end, |t| f(t, base), |_| 1.0, 1));
                let (n, e) = (sc(song, Difficulty::Normal, &fr), sc(song, Difficulty::Easy, &fr));
                if n > bn { (bn, bpc) = (n, pc); }
                be = be.max(e);
            }
            eprintln!("| {name} | {label} (melhor base +{bpc} st) | {bn:.1} ({be:.1}) |");
        };
        best("nota fixa contínua", &|_, b| Some(b));
        best("murmúrio: nota fixa só dentro das notas", &|t, b| note_at(song, t).map(|_| b));
        best("fala ritmada: sílaba de 180 ms caindo 400 c no início de cada nota", &|t, b| {
            let n = note_at(song, t)?;
            let x = t - n.0;
            (x < 180.0).then(|| b + 2.0 - 4.0 * x / 180.0)
        });
        best("fala ritmada: sílaba de 180 ms, altura aleatória ±300 c", &|t, b| {
            let n = note_at(song, t)?;
            let x = t - n.0;
            let r = wob[((n.0 / 10.0) as usize) % 6000];
            (x < 180.0).then(|| b + 3.0 * r - 1.0 * x / 180.0)
        });
        best("fala ritmada contínua: sílaba de 180 ms com o contorno ±300 c da nota", &|t, b| {
            let n = note_at(song, t)?;
            let x = t - n.0;
            (x < 180.0).then(|| b + (n.2 - 64.0) * 0.0 + 1.5 - 3.0 * x / 180.0)
        });
    }
}

#[test]
fn c4_finish_cost() {
    // 5 min of 300 ms tied notes, ideal frames: v6 at 0 c (no key pass) vs +100 c (key pass).
    let song = tied(&(0..1000).map(|i| (300.0, 60.0 + (i % 8) as f64)).collect::<Vec<_>>());
    for c in [0.0, 100.0] {
        let mut b = Scorer::new(&reference(&song), 0, Difficulty::Normal);
        let end = song_end(&song);
        let mut t = 0.0;
        while t < end {
            let f0 = note_at(&song, t).map(|n| midi_hz(n.2 + c / 100.0) as f32);
            b.push(VoiceFrame { t_ms: t, f0_hz: f0, confidence: 0.9, voiced: f0.is_some() });
            t += 10.0;
        }
        let t0 = std::time::Instant::now();
        let r = b.finish();
        eprintln!("| finish, 5 min, {c:+} c | {:?} | {:.1} |", t0.elapsed(), r.score);
    }
}

// ===== Part 2: real voices =====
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

fn sc(r: &MelodyReference, frames: &[VoiceFrame], d: Difficulty) -> f32 {
    let mut b = Scorer::new(r, 0, d);
    for f in frames {
        b.push(*f);
    }
    b.finish().score
}

#[test]
#[ignore = "local a cappellas"]
fn coupling_on_real_voices() {
    let dir = std::path::PathBuf::from(std::env::var("MON_ACAPELLA_DIR").unwrap());
    let mode = std::env::var("MON_COUPLING").unwrap_or_else(|_| "v6".into());
    eprintln!("\n### [{mode}] voz real, Normal (Fácil / Difícil no +100)");
    for n in 1..=4 {
        let Ok(bytes) = std::fs::read(dir.join(format!("a{n}.f32"))) else { continue };
        let pcm: Vec<f32> = bytes.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect();
        let notes = song_analysis::transcribe(&pcm, SR);
        let r = MelodyReference { format_version: 1, notes: notes.clone() };
        let base = frames(&pcm);
        let mut row = Vec::new();
        for c in [0.0f32, 50.0, 100.0, -100.0] {
            let k = 2f32.powf(c / 1200.0);
            let f: Vec<VoiceFrame> = base.iter().map(|f| VoiceFrame { f0_hz: f.f0_hz.map(|h| h * k), ..*f }).collect();
            if c == 100.0 {
                row.push(format!("{:.1} ({:.1} / {:.1})", sc(&r, &f, Difficulty::Normal), sc(&r, &f, Difficulty::Easy), sc(&r, &f, Difficulty::Hard)));
            } else {
                row.push(format!("{:.1}", sc(&r, &f, Difficulty::Normal)));
            }
        }
        let len = pcm.len() as f64 * 1000.0 / SR as f64;
        let mut rng = Rng(0x5EED + n as u64);
        let jit: Vec<(f64, f64)> = notes.iter().map(|_| (rng.next(), rng.next())).collect();
        let amateur = |detune: f64| render(&notes, len, |i, into| {
            let late = 150.0 * (1.0 + 0.5 * jit[i].0);
            (into >= late.min(notes[i].dur_ms as f64 / 2.0)).then(|| {
                let x = into - late;
                notes[i].midi as f64 + detune * (1.0 + 0.5 * jit[i].1) - 1.5 * (1.0 - x / 80.0).max(0.0)
            })
        });
        let wrong = render(&notes, len, |i, _| Some(notes[i].midi as f64 + if i % 3 == 2 { 2.0 } else { 0.0 }));
        for pcm in [amateur(0.5), amateur(1.0), wrong] {
            row.push(format!("{:.1}", sc(&r, &frames(&pcm), Difficulty::Normal)));
        }
        eprintln!("| a{n} | {} |", row.join(" | "));
    }
}
