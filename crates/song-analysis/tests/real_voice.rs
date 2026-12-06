//! T-022-20 (SPEC-022): the separation and the transcription with REAL voices. Ignored: needs
//! the real model, onnxruntime and local CC a cappellas (Law 19: never committed).
//!
//! The four a cappellas (MON_ACAPELLA_DIR/a1..a4.f32, mono f32 LE 44.1 kHz) play in sequence
//! over an accompaniment generated here (chords, bass, drums, a piano arpeggio, and an
//! instrumental melody where the voice rests). The mix is separated by the real model and:
//! - (a) the separated voice is transcribed and compared with the transcription of the clean
//!   a cappella: notes found, false notes (where the clean voice is silent), and the score of
//!   the clean voice (a perfect singer) against each reference;
//! - (b) the separated voice is located in time against the clean voice, every 10 s.
//!
//! With SA_OUT set, writes `SA_OUT/sep_<level>.f32` and `SA_OUT/clean.f32` for the guide test
//! (`guide::tests::real_separated_voice_stays_in_sync`, app crate).
//!
//! ```sh
//! SA_MODEL=.../UVR-MDX-NET-Voc_FT.onnx ORT_DYLIB_PATH=.../onnxruntime.dll \
//!   MON_ACAPELLA_DIR=C:/tmp/mon-speech/align SA_OUT=... \
//!   cargo test -p song-analysis --release --test real_voice -- --ignored --nocapture
//! ```

use std::f64::consts::TAU;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use audio_engine::{CaptureConfig, analyze_buffer, window_len};
use scoring_engine::{Difficulty, MelodyReference, Note, Scorer, VoiceFrame};
use song_analysis::{Separator, known_models, sha256_file, transcribe, voice_level_db};

const SR: u32 = 44_100;
const SRF: f64 = SR as f64;
/// Silence between the a cappellas (s).
const GAP_S: f64 = 2.0;

fn env_path(k: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(k).unwrap_or_else(|| panic!("set {k}")))
}

fn read_f32(path: &PathBuf) -> Vec<f32> {
    std::fs::read(path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes(*c))
        .collect()
}

fn write_f32(path: PathBuf, x: &[f32]) {
    let bytes: Vec<u8> = x.iter().flat_map(|s| s.to_le_bytes()).collect();
    std::fs::write(path, bytes).unwrap();
}

fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|&s| s as f64 * s as f64).sum::<f64>() / x.len().max(1) as f64).sqrt()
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

fn hz(midi: f64) -> f64 {
    440.0 * 2f64.powf((midi - 69.0) / 12.0)
}

/// 10 ms blocks where the clean voice is above −45 dBFS: the voice is (roughly) on.
fn voice_on(clean: &[f32]) -> Vec<bool> {
    clean
        .chunks(SR as usize / 100)
        .map(|c| 20.0 * rms(c).max(1e-10).log10() > -45.0)
        .collect()
}

/// Accompaniment, 100 BPM in C (I–V–vi–IV, one chord per bar): a soft pad, a plucked bass,
/// kick/snare/hi-hat, an eighth-note piano arpeggio (C4–C5, the voice's range), and a lead
/// synth melody in every rest of the voice longer than 1.5 s, with `lead` = its vibrato depth
/// (fraction of the frequency, 5.5 Hz; `None` = no lead). RMS 1.0.
fn accompaniment(n: usize, on: &[bool], lead: Option<f64>) -> Vec<f32> {
    let beat = 0.6;
    let chords = [
        [48.0, 52.0, 55.0],
        [43.0, 47.0, 50.0],
        [45.0, 48.0, 52.0],
        [41.0, 45.0, 48.0],
    ];
    let mut rng = Rng(7);
    let mut x = vec![0.0f64; n];
    let mut add = |at: f64, dur: f64, f: &mut dyn FnMut(f64) -> f64| {
        let a = (at * SRF) as usize;
        for j in 0..(dur * SRF) as usize {
            if a + j < n {
                x[a + j] += f(j as f64 / SRF);
            }
        }
    };
    let bars = (n as f64 / SRF / (4.0 * beat)) as usize + 1;
    for bar in 0..bars {
        let t0 = bar as f64 * 4.0 * beat;
        let ch = chords[bar % 4];
        // Pad: 4 harmonics per note, slow attack.
        for &m in &ch {
            let f = hz(m + 12.0);
            add(t0, 4.0 * beat, &mut |t| {
                let env = (t / 0.2).min(1.0) * 0.12;
                (1..=4)
                    .map(|k| (TAU * f * k as f64 * t).sin() / k as f64)
                    .sum::<f64>()
                    * env
            });
        }
        for b in 0..4u64 {
            let tb = t0 + b as f64 * beat;
            // Bass on every beat.
            let fb = hz(ch[0] - 12.0);
            add(tb, beat, &mut |t| {
                (1..=3)
                    .map(|k| (TAU * fb * k as f64 * t).sin() / k as f64)
                    .sum::<f64>()
                    * (-t / 0.25).exp()
                    * 0.5
            });
            // Kick on 1 and 3, snare on 2 and 4.
            if b % 2 == 0 {
                add(tb, 0.25, &mut |t| {
                    (TAU * (50.0 * t + 70.0 * 0.03 * (1.0 - (-t / 0.03).exp()))).sin()
                        * (-t / 0.08).exp()
                        * 0.9
                });
            } else {
                let mut r = Rng(1000 + bar as u64 * 4 + b);
                add(tb, 0.2, &mut |t| {
                    (0.6 * r.next() + 0.4 * (TAU * 185.0 * t).sin()) * (-t / 0.05).exp() * 0.6
                });
            }
            // Hi-hat on eighths.
            for e in 0..2u64 {
                let mut r = Rng(5000 + bar as u64 * 8 + b * 2 + e);
                let mut last = 0.0;
                add(tb + e as f64 * beat / 2.0, 0.05, &mut |t| {
                    let w = r.next();
                    let hp = w - last;
                    last = w;
                    hp * (-t / 0.01).exp() * 0.15
                });
            }
            // Piano arpeggio on eighths: chord tones an octave up (C4–C5).
            for e in 0..2u64 {
                let m = ch[((b * 2 + e) % 3) as usize] + 12.0;
                let f = hz(m);
                add(tb + e as f64 * beat / 2.0, 0.6, &mut |t| {
                    (1..=6)
                        .map(|k| (TAU * f * k as f64 * t).sin() / (k * k) as f64)
                        .sum::<f64>()
                        * (-t / 0.3).exp()
                        * 0.25
                });
            }
        }
    }
    // Lead melody in the voice's rests (> 1.5 s): notes of 0.4 s from the C major scale.
    let scale = [60.0, 62.0, 64.0, 65.0, 67.0, 69.0, 71.0, 72.0];
    let mut i = if lead.is_some() { 0 } else { on.len() };
    let depth = lead.unwrap_or(0.0);
    while i < on.len() {
        if on[i] {
            i += 1;
            continue;
        }
        let j = (i..on.len()).find(|&k| on[k]).unwrap_or(on.len());
        let (from, to) = (i as f64 / 100.0 + 0.3, j as f64 / 100.0 - 0.3);
        let mut t = from;
        while to - from > 1.5 && t + 0.4 <= to {
            let f = hz(scale[((rng.next() + 1.0) * 3.99) as usize]);
            add(t, 0.4, &mut |s| {
                let ph = f * s + depth * f / (TAU * 5.5) * (TAU * 5.5 * s).sin();
                let env = (s / 0.03).min(1.0) * ((0.4 - s) / 0.05).min(1.0);
                (1..=8)
                    .map(|k| (TAU * ph * k as f64).sin() / k as f64)
                    .sum::<f64>()
                    * env
                    * 0.3
            });
            t += 0.4;
        }
        i = j;
    }
    let r = (x.iter().map(|v| v * v).sum::<f64>() / n as f64).sqrt();
    x.iter().map(|v| (v / r) as f32).collect()
}

/// One-to-one, onset within ±100 ms, pitch within ±50 c (the spike metric).
fn matched(truth: &[Note], got: &[Note]) -> usize {
    let mut used = vec![false; got.len()];
    let mut n = 0;
    for t in truth {
        let best = got
            .iter()
            .enumerate()
            .filter(|(j, g)| {
                !used[*j]
                    && (g.start_ms as f64 - t.start_ms as f64).abs() <= 100.0
                    && (g.midi - t.midi).abs() <= 0.5
            })
            .min_by_key(|(_, g)| (g.start_ms as i64 - t.start_ms as i64).abs())
            .map(|(j, _)| j);
        if let Some(j) = best {
            used[j] = true;
            n += 1;
        }
    }
    n
}

/// Notes where the clean voice is on in less than 20% of the note: not sung at all.
fn false_notes<'a>(got: &'a [Note], on: &[bool]) -> Vec<&'a Note> {
    got.iter()
        .filter(|g| {
            let (a, b) = (
                g.start_ms as usize / 10,
                (g.start_ms + g.dur_ms) as usize / 10,
            );
            let b = b.min(on.len()).max(a + 1);
            let sung = on[a.min(on.len() - 1)..b].iter().filter(|&&v| v).count();
            (sung as f64) < 0.2 * (b - a) as f64
        })
        .collect()
}

/// The clean voice itself, as heard by the app's microphone path, scored against `notes`.
fn perfect_singer(clean: &[f32], notes: &[Note]) -> f32 {
    let r = MelodyReference {
        format_version: 1,
        notes: notes.to_vec(),
    };
    let centre = window_len(SR) as f64 / 2.0;
    let mut s = Scorer::new(&r, 0, Difficulty::Normal);
    for f in analyze_buffer(clean, SR, &CaptureConfig::default()) {
        s.push(VoiceFrame {
            t_ms: (f.sample_index as f64 + centre) * 1000.0 / SRF,
            f0_hz: f.f0_hz,
            confidence: f.confidence,
            voiced: f.voiced,
        });
    }
    s.finish().score
}

/// Lag (ms) of `y` against `x` around `at` (10 s window, ±100 ms), by normalised
/// cross-correlation: coarse on 10-sample block means, then exact around the coarse peak.
/// `None` when the window is quiet or the peak is weak (< 0.5).
fn lag_ms(x: &[f32], y: &[f32], at: usize) -> Option<(f64, f64)> {
    let w = 10 * SR as usize;
    let max = SR as usize / 10;
    if at < max || at + w + max > x.len().min(y.len()) || rms(&x[at..at + w]) < 1e-3 {
        return None;
    }
    let corr = |lag: isize| -> f64 {
        let xs = &x[at..at + w];
        let ys = &y[(at as isize + lag) as usize..(at as isize + lag) as usize + w];
        let (mut xy, mut xx, mut yy) = (0.0f64, 0.0f64, 0.0f64);
        for (&a, &b) in xs.iter().zip(ys) {
            xy += a as f64 * b as f64;
            xx += a as f64 * a as f64;
            yy += b as f64 * b as f64;
        }
        xy / (xx * yy).sqrt().max(1e-12)
    };
    let coarse = (-(max as isize) / 10..=max as isize / 10)
        .map(|k| k * 10)
        .max_by(|&a, &b| corr(a).total_cmp(&corr(b)))?;
    let fine = (coarse - 10..=coarse + 10).max_by(|&a, &b| corr(a).total_cmp(&corr(b)))?;
    let c = corr(fine);
    (c >= 0.5).then(|| (fine as f64 * 1000.0 / SRF, c))
}

#[test]
#[ignore = "needs the real model, onnxruntime and MON_ACAPELLA_DIR (see the module doc)"]
fn separation_and_transcription_with_real_voices() {
    let dir = env_path("MON_ACAPELLA_DIR");
    let gap = vec![0.0f32; (GAP_S * SRF) as usize];
    let mut clean = Vec::new();
    let mut bounds = Vec::new();
    for n in 1..=4 {
        let a = read_f32(&dir.join(format!("a{n}.f32")));
        // Every a cappella at −20 dBFS RMS, as a mastered lead vocal.
        let g = 0.1 / rms(&a);
        let start = clean.len();
        clean.extend(a.iter().map(|s| (*s as f64 * g) as f32));
        bounds.push((format!("a{n}"), start, clean.len()));
        clean.extend_from_slice(&gap);
    }
    let on = voice_on(&clean);
    let acc = accompaniment(clean.len(), &on, Some(0.02));
    let model = env_path("SA_MODEL");
    let m = known_models()[0];
    assert_eq!(sha256_file(&model).unwrap(), m.id, "not the known model");
    let mut sep = Separator::load(&model, &m).unwrap();
    let out = std::env::var_os("SA_OUT").map(PathBuf::from);
    if let Some(o) = &out {
        write_f32(o.join("clean.f32"), &clean);
    }

    let clean_notes = transcribe(&clean, SR);
    eprintln!(
        "\n{:.1} min; clean: {} notes; voice on {:.0}% of the time; perfect singer vs clean notes: {:.1}",
        clean.len() as f64 / SRF / 60.0,
        clean_notes.len(),
        100.0 * on.iter().filter(|&&v| v).count() as f64 / on.len() as f64,
        perfect_singer(&clean, &clean_notes)
    );
    eprintln!(
        "\n| Acompanhamento | Separação | Voz ÷ mistura | Notas | Achadas / recall | Precisão | Notas falsas (s) | Cantor perfeito |\n|---|---|---|---|---|---|---|---|"
    );
    // Voice over accompaniment: +3 dB (voice on top) and −3 dB (accompaniment louder).
    for voice_db in [3.0f64, -3.0] {
        let g = 0.1 * 10f64.powf(-voice_db / 20.0);
        let mix: Vec<f32> = clean
            .iter()
            .zip(&acc)
            .map(|(v, a)| v + (*a as f64 * g) as f32)
            .collect();
        let t = Instant::now();
        let vocals = sep
            .vocals(&mix, SR, &mut |_| {}, &AtomicBool::new(false))
            .unwrap();
        let secs = t.elapsed().as_secs_f64();
        if let Some(o) = &out {
            write_f32(o.join(format!("sep_{voice_db:+.0}.f32")), &vocals);
        }
        let notes = transcribe(&vocals, SR);
        let hit = matched(&clean_notes, &notes);
        let fake = false_notes(&notes, &on);
        let fake_s: f64 = fake.iter().map(|n| n.dur_ms as f64 / 1000.0).sum();
        eprintln!(
            "| voz {voice_db:+.0} dB | {secs:.0} s | {:+.1} dB | {} | {hit} / {:.1}% | {:.1}% | {} ({fake_s:.1} s) | {:.1} |",
            voice_level_db(&vocals, &mix),
            notes.len(),
            100.0 * hit as f64 / clean_notes.len() as f64,
            100.0 * hit as f64 / notes.len().max(1) as f64,
            fake.len(),
            perfect_singer(&clean, &notes),
        );
        for n in fake.iter().take(12) {
            eprintln!(
                "    falsa: {:.2} s, {} ms, midi {:.1}",
                n.start_ms as f64 / 1000.0,
                n.dur_ms,
                n.midi
            );
        }
        // Residue where the voice rests: level of the separated stem vs the voice's level.
        let blocks: Vec<(bool, f64)> = vocals
            .chunks(SR as usize / 100)
            .zip(&on)
            .map(|(c, &v)| (v, rms(c)))
            .collect();
        let level = |want: bool| {
            let v: Vec<f64> = blocks
                .iter()
                .filter(|b| b.0 == want)
                .map(|b| b.1 * b.1)
                .collect();
            10.0 * (v.iter().sum::<f64>() / v.len().max(1) as f64)
                .max(1e-20)
                .log10()
        };
        eprintln!(
            "    resíduo onde a voz descansa: {:.1} dB abaixo da voz",
            level(true) - level(false)
        );
        // (b) Timing of the separated voice, every 10 s.
        let lags: Vec<(f64, f64)> = (0..clean.len())
            .step_by(10 * SR as usize)
            .filter_map(|at| lag_ms(&clean, &vocals, at))
            .collect();
        let ms: Vec<f64> = lags.iter().map(|l| l.0).collect();
        let (lo, hi) = ms
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), &v| (a.min(v), b.max(v)));
        eprintln!(
            "    sincronia: {} janelas de 10 s; atraso {lo:+.2} a {hi:+.2} ms; correlação mínima {:.2}",
            lags.len(),
            lags.iter().map(|l| l.1).fold(1.0, f64::min)
        );
        for (name, a, b) in &bounds {
            let seg = |n: &&Note| {
                (n.start_ms as usize * 441 / 10) >= *a && (n.start_ms as usize * 441 / 10) < *b
            };
            let c: Vec<Note> = clean_notes.iter().filter(seg).cloned().collect();
            let s: Vec<Note> = notes.iter().filter(seg).cloned().collect();
            eprintln!(
                "    {name}: {} notas limpas, {} separadas, {} achadas",
                c.len(),
                s.len(),
                matched(&c, &s)
            );
        }
    }
}

/// T-022-20: which lead the model keeps as voice. The first 60 s of a1 (voice rests at 0–1.5
/// and 42–46 s) over the accompaniment with no lead, a lead without vibrato, and leads with
/// vibrato of ±1% and ±2% (≈ ±17 and ±34 cents, 5.5 Hz).
#[test]
#[ignore = "needs the real model, onnxruntime and MON_ACAPELLA_DIR (see the module doc)"]
fn which_lead_the_separation_keeps() {
    let a = read_f32(&env_path("MON_ACAPELLA_DIR").join("a1.f32"));
    let g = 0.1 / rms(&a);
    let clean: Vec<f32> = a[..60 * SR as usize]
        .iter()
        .map(|s| (*s as f64 * g) as f32)
        .collect();
    let on = voice_on(&clean);
    let model = env_path("SA_MODEL");
    let mut sep = Separator::load(&model, &known_models()[0]).unwrap();
    let clean_notes = transcribe(&clean, SR);
    eprintln!(
        "
| Melodia instrumental nos descansos | Notas | Notas falsas (s) | Resíduo nos descansos | Cantor perfeito |
|---|---|---|---|---|"
    );
    for (name, lead) in [
        ("nenhuma", None),
        ("sem vibrato", Some(0.0)),
        ("vibrato ±1%", Some(0.01)),
        ("vibrato ±2%", Some(0.02)),
    ] {
        let acc = accompaniment(clean.len(), &on, lead);
        let mix: Vec<f32> = clean.iter().zip(&acc).map(|(v, a)| v + a * 0.07).collect();
        let vocals = sep
            .vocals(&mix, SR, &mut |_| {}, &AtomicBool::new(false))
            .unwrap();
        let notes = transcribe(&vocals, SR);
        let fake = false_notes(&notes, &on);
        let blocks: Vec<(bool, f64)> = vocals
            .chunks(SR as usize / 100)
            .zip(&on)
            .map(|(c, &v)| (v, rms(c)))
            .collect();
        let level = |want: bool| {
            let v: Vec<f64> = blocks
                .iter()
                .filter(|b| b.0 == want)
                .map(|b| b.1 * b.1)
                .collect();
            10.0 * (v.iter().sum::<f64>() / v.len().max(1) as f64)
                .max(1e-20)
                .log10()
        };
        eprintln!(
            "| {name} | {} | {} ({:.1} s) | {:.1} dB abaixo da voz | {:.1} (limpa: {:.1}) |",
            notes.len(),
            fake.len(),
            fake.iter().map(|n| n.dur_ms as f64 / 1000.0).sum::<f64>() + 0.0, // never "-0.0"
            level(true) - level(false),
            perfect_singer(&clean, &notes),
            perfect_singer(&clean, &clean_notes),
        );
    }
}
