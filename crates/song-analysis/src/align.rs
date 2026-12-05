//! Reference ↔ video offset from chroma (SPEC-012 R5).
//!
//! The reference notes give an ideal chroma (one pitch class per frame); the
//! mix gives a measured one (STFT magnitudes folded onto 12 pitch classes,
//! mean-removed and unit-normalised per frame, so drums and silence weigh 0).
//! The offset is the lag that maximises their mean agreement over ±15 s,
//! after removing the slow part of that curve (see `DETREND_MS`). Each half
//! of the notes is searched again: halves that disagree (a reference whose
//! tempo differs from the video's) cap the confidence.
//!
//! The spike aligned two *recordings* with DTW (tempo could differ). Here the
//! correction is a single constant offset, so the exhaustive lag search is the
//! exact optimum of the same chroma match under that constraint, and its peak
//! shape gives the confidence. Evidence: docs/testing/auto-reference.md.

use rustfft::FftPlanner;
use rustfft::num_complex::Complex32;
use scoring_engine::Note;

/// Analysis hop (ms).
const HOP_MS: f64 = 10.0;
/// Analysis window ≈ 186 ms (enough resolution for semitones from ~110 Hz).
const WINDOW_S: f64 = 0.186;
/// Offsets searched: ±15 s.
const MAX_LAG_MS: f64 = 15_000.0;
/// Pitch range folded into the chroma (voice and its first harmonics).
const MIN_HZ: f64 = 80.0;
const MAX_HZ: f64 = 5_000.0;
/// A rival peak must be this far from the best to count as an alternative.
const RIVAL_MS: f64 = 1_000.0;
/// Halves of the notes whose lags differ by more than this (ms) mean the
/// reference's tempo differs from the video's (QA M1, T-012-07).
const HALVES_AGREE_MS: f64 = 100.0;
/// Confidence cap in that case (below the UI's 0.5 display threshold).
const DIVERGENT_CONFIDENCE: f64 = 0.3;
/// The halves check needs ≥ 3 s of notes in each half (short references skip it).
const MIN_HALF_FRAMES: usize = 300;
/// Each half is searched within ±3 s of the whole-song lag.
const HALF_SEARCH_MS: f64 = 3_000.0;
/// Audio ↔ audio: mean chroma cosine at the best lag below this means the two
/// do not sound alike (other key/arrangement). ❓ Synthetic evidence only
/// (same song ≈ 0.9+, a tone apart well below); revisit with real clips.
const MIN_SIMILARITY: f64 = 0.5;
/// Notes × audio: below this confidence (the UI's display threshold, contracts.md §2.5)
/// the best lag is arbitrary, so the proposal is "keep the current offset". Audio with no
/// melody (an instrumental, a karaoke) over a looping accompaniment fits every period
/// about as well: 1.2–17.6 s off at 0.03–0.19 (docs/testing/evidence/offset-alignment.md).
const MIN_CONFIDENCE: f64 = 0.5;
/// Half-width of the moving average removed from the lag scores.
const DETREND_MS: f64 = 500.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AlignResult {
    /// Add to the reference's current offset. [`align_offset_ms`] gives 0 (keep it)
    /// when the confidence is below 0.5.
    pub offset_ms: i32,
    /// 0..1: (peak − best rival more than 1 s away) ÷ peak; 0 = no peak or a
    /// tie; at most 0.3 when the two halves of the notes disagree.
    pub confidence: f32,
}

/// Offset (ms) that moves `notes` onto the melody/harmony of `mix`; 0 when not confident.
pub fn align_offset_ms(notes: &[Note], mix: &[f32], sample_rate: u32) -> AlignResult {
    const NONE: AlignResult = AlignResult {
        offset_ms: 0,
        confidence: 0.0,
    };
    let sr = sample_rate as f64;
    let hop = (sr * HOP_MS / 1000.0).round() as usize;
    let n_fft = (sr * WINDOW_S).round() as usize;
    if hop == 0 || mix.len() < n_fft || notes.is_empty() {
        return NONE;
    }
    let chroma = mix_chroma(mix, sr, n_fft, hop);
    let marks = note_marks(notes, sr, n_fft, hop);
    if marks.is_empty() {
        return NONE;
    }
    let max_lag = (MAX_LAG_MS / HOP_MS) as isize;
    let Some((lag, mut confidence)) =
        search(-max_lag, max_lag, |l| marks_score(&marks, &chroma, l))
    else {
        return NONE;
    };
    // A reference whose tempo differs from the video's has no single offset:
    // the whole-song search then settles on a compromise. Each half of the
    // notes finds its own lag; if they disagree, the proposal is not reliable.
    let (first, second) = marks.split_at(marks.len() / 2);
    if second.len() >= MIN_HALF_FRAMES && first.len() >= MIN_HALF_FRAMES {
        let near = (HALF_SEARCH_MS / HOP_MS) as isize;
        let (lo, hi) = (lag.round() as isize - near, lag.round() as isize + near);
        if let (Some((a, _)), Some((b, _))) = (
            search(lo, hi, |l| marks_score(first, &chroma, l)),
            search(lo, hi, |l| marks_score(second, &chroma, l)),
        ) && (a - b).abs() * HOP_MS > HALVES_AGREE_MS
        {
            confidence = confidence.min(DIVERGENT_CONFIDENCE);
        }
    }
    AlignResult {
        offset_ms: if confidence < MIN_CONFIDENCE {
            0
        } else {
            (lag * HOP_MS).round() as i32
        },
        confidence: confidence as f32,
    }
}

/// Offset (ms) that moves `reference` audio onto `target` audio (SPEC-016 R4:
/// an official clip's instrumental onto a karaoke of the same song). Same
/// search, confidence and halves check as [`align_offset_ms`], on chroma ×
/// chroma, so it works without any melody in the target. When the two do not
/// sound alike at the best lag (another key or arrangement), the confidence is
/// capped below the 0.5 display threshold.
pub fn align_audio_ms(reference: &[f32], target: &[f32], sample_rate: u32) -> AlignResult {
    const NONE: AlignResult = AlignResult {
        offset_ms: 0,
        confidence: 0.0,
    };
    let sr = sample_rate as f64;
    let hop = (sr * HOP_MS / 1000.0).round() as usize;
    let n_fft = (sr * WINDOW_S).round() as usize;
    if hop == 0 || reference.len() < n_fft || target.len() < n_fft {
        return NONE;
    }
    let a = mix_chroma(reference, sr, n_fft, hop);
    let b = mix_chroma(target, sr, n_fft, hop);
    let max_lag = (MAX_LAG_MS / HOP_MS) as isize;
    let all = 0..a.len();
    let Some((lag, mut confidence)) =
        search(-max_lag, max_lag, |l| chroma_score(&a, all.clone(), &b, l))
    else {
        return NONE;
    };
    if chroma_score(&a, all, &b, lag.round() as isize) < MIN_SIMILARITY {
        confidence = confidence.min(DIVERGENT_CONFIDENCE);
    }
    let mid = a.len() / 2;
    if mid >= MIN_HALF_FRAMES && a.len() - mid >= MIN_HALF_FRAMES {
        let near = (HALF_SEARCH_MS / HOP_MS) as isize;
        let (lo, hi) = (lag.round() as isize - near, lag.round() as isize + near);
        if let (Some((x, _)), Some((y, _))) = (
            search(lo, hi, |l| chroma_score(&a, 0..mid, &b, l)),
            search(lo, hi, |l| chroma_score(&a, mid..a.len(), &b, l)),
        ) && (x - y).abs() * HOP_MS > HALVES_AGREE_MS
        {
            confidence = confidence.min(DIVERGENT_CONFIDENCE);
        }
    }
    AlignResult {
        offset_ms: (lag * HOP_MS).round() as i32,
        confidence: confidence as f32,
    }
}

/// (frame, pitch class) of every analysis frame that falls inside a note.
fn note_marks(notes: &[Note], sr: f64, n_fft: usize, hop: usize) -> Vec<(isize, usize)> {
    // Reference chroma on the same frame grid: frame u is centred at
    // (u·hop + n_fft/2) / sr.
    let centre_ms = |u: usize| (u * hop + n_fft / 2) as f64 * 1000.0 / sr;
    let mut sorted: Vec<&Note> = notes.iter().collect();
    sorted.sort_by_key(|n| n.start_ms);
    let mut marks: Vec<(isize, usize)> = Vec::new(); // (frame, pitch class)
    let mut k = 0;
    let last_end = sorted
        .iter()
        .map(|n| (n.start_ms + n.dur_ms) as f64)
        .fold(0.0, f64::max);
    let frames_needed = ((last_end * sr / 1000.0) as usize).div_ceil(hop) + 1;
    for u in 0..frames_needed {
        let t = centre_ms(u);
        while k < sorted.len() && (sorted[k].start_ms + sorted[k].dur_ms) as f64 <= t {
            k += 1;
        }
        if let Some(n) = sorted.get(k).filter(|n| n.start_ms as f64 <= t) {
            marks.push((u as isize, pitch_class(n.midi as f64)));
        }
    }
    marks
}

/// Mean agreement of `marks` with `chroma` shifted by `lag` frames.
fn marks_score(marks: &[(isize, usize)], chroma: &[[f32; 12]], lag: isize) -> f64 {
    let (mut sum, mut valid) = (0.0, 0usize);
    for &(u, pc) in marks {
        if let Some(c) = usize::try_from(u + lag).ok().and_then(|i| chroma.get(i)) {
            sum += c[pc] as f64;
            valid += 1;
        }
    }
    // A lag that leaves most of the notes outside the video is no match.
    if valid * 2 < marks.len() {
        f64::NEG_INFINITY
    } else {
        sum / valid as f64
    }
}

/// Mean cosine of `a[range]` with `b` shifted by `lag` frames (chroma frames are unit or 0).
fn chroma_score(
    a: &[[f32; 12]],
    range: std::ops::Range<usize>,
    b: &[[f32; 12]],
    lag: isize,
) -> f64 {
    let (mut sum, mut valid) = (0.0, 0usize);
    for u in range.clone() {
        if let Some(y) = usize::try_from(u as isize + lag)
            .ok()
            .and_then(|i| b.get(i))
        {
            sum += a[u].iter().zip(y).map(|(p, q)| (p * q) as f64).sum::<f64>();
            valid += 1;
        }
    }
    // A lag that leaves most of the reference outside the target is no match.
    if valid * 2 < range.len() {
        f64::NEG_INFINITY
    } else {
        sum / valid as f64
    }
}

/// Best lag (frames, sub-frame) within `lo..=hi` of the per-lag `score`, and
/// its confidence; `None` when nothing matches.
fn search(lo: isize, hi: isize, score: impl Fn(isize) -> f64) -> Option<(f64, f64)> {
    let scores = detrend((lo..=hi).map(score).collect());
    let (best, &peak) = scores
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))?;
    if peak <= 1e-9 {
        return None;
    }
    // Sub-frame peak (parabola through the neighbours).
    let frac = match (scores.get(best.wrapping_sub(1)), scores.get(best + 1)) {
        (Some(&a), Some(&c)) if a.is_finite() && c.is_finite() => {
            let d = a - 2.0 * peak + c;
            if d < 0.0 { 0.5 * (a - c) / d } else { 0.0 }
        }
        _ => 0.0,
    };
    let rival_frames = (RIVAL_MS / HOP_MS) as usize;
    let rival = scores
        .iter()
        .enumerate()
        .filter(|(i, _)| i.abs_diff(best) > rival_frames)
        .map(|(_, &s)| s)
        .fold(0.0, f64::max);
    Some((
        lo as f64 + best as f64 + frac,
        ((peak - rival) / peak).clamp(0.0, 1.0),
    ))
}

/// Per-lag scores minus their moving average (see the comment inside).
fn detrend(scores: Vec<f64>) -> Vec<f64> {
    // Sustained harmony (chords lasting seconds) adds a broad bump whose slope
    // drags the peak; minus its ±500 ms moving average, only the note-level
    // match remains (a linear trend minus its symmetric mean is 0).
    let half = (DETREND_MS / HOP_MS) as usize;
    (0..scores.len())
        .map(|i| {
            if !scores[i].is_finite() {
                return f64::NEG_INFINITY;
            }
            let w = &scores[i.saturating_sub(half)..(i + half + 1).min(scores.len())];
            let (sum, n) = w
                .iter()
                .filter(|s| s.is_finite())
                .fold((0.0, 0usize), |(a, n), s| (a + s, n + 1));
            scores[i] - sum / n as f64
        })
        .collect()
}

fn pitch_class(midi: f64) -> usize {
    (midi.round() as i64).rem_euclid(12) as usize
}

/// Per-frame chroma of `mix`: mean-removed, unit L2 norm (zeros when flat).
fn mix_chroma(mix: &[f32], sr: f64, n_fft: usize, hop: usize) -> Vec<[f32; 12]> {
    let fft = FftPlanner::<f32>::new().plan_fft_forward(n_fft);
    let window = crate::hann(n_fft);
    let bins: Vec<(usize, usize)> = (1..n_fft / 2)
        .filter_map(|k| {
            let hz = k as f64 * sr / n_fft as f64;
            (MIN_HZ..=MAX_HZ)
                .contains(&hz)
                .then(|| (k, pitch_class(69.0 + 12.0 * (hz / 440.0).log2())))
        })
        .collect();
    let mut buf = vec![Complex32::default(); n_fft];
    let frames = (mix.len() - n_fft) / hop + 1;
    (0..frames)
        .map(|u| {
            let seg = &mix[u * hop..u * hop + n_fft];
            for ((b, &s), &w) in buf.iter_mut().zip(seg).zip(&window) {
                *b = Complex32::new(s * w, 0.0);
            }
            fft.process(&mut buf);
            let mut c = [0.0f32; 12];
            for &(k, pc) in &bins {
                c[pc] += buf[k].norm();
            }
            let mean = c.iter().sum::<f32>() / 12.0;
            c.iter_mut().for_each(|v| *v -= mean);
            let norm = c.iter().map(|v| v * v).sum::<f32>().sqrt();
            if norm > 1e-6 {
                c.iter_mut().for_each(|v| *v /= norm);
            } else {
                c = [0.0; 12];
            }
            c
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    /// The UI's display threshold (contracts.md §2.5): with a voice the
    /// confidence was 0.82–0.95; without a melody, or on unrelated audio, below it.
    const LOW_CONFIDENCE: f32 = 0.5;

    const SR: u32 = 22_050;

    /// xorshift64 in [0, 1).
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> f64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    /// A song of `secs`: a chord every 2 s (I–vi–IV–V in C) as piano-like
    /// harmonic tones, a melody mostly on chord tones (plus passing notes),
    /// a kick/snare noise pattern. Returns (melody notes, accompaniment, voice).
    fn song(secs: f64) -> (Vec<Note>, Vec<f32>, Vec<f32>) {
        let n = (secs * SR as f64) as usize;
        let chords: [[f64; 3]; 4] = [
            [48.0, 52.0, 55.0],
            [45.0, 48.0, 52.0],
            [41.0, 45.0, 48.0],
            [43.0, 47.0, 50.0],
        ];
        let mut rng = Rng(0x5EED_1234_ABCD);
        let mut notes = Vec::new();
        let mut t = 1500.0;
        while t < secs * 1000.0 - 1000.0 {
            let chord = chords[((t / 2000.0) as usize) % 4];
            let dur = 200.0 + 400.0 * rng.next();
            let midi = if rng.next() < 0.8 {
                chord[(rng.next() * 3.0) as usize]
                    + 12.0
                    + if rng.next() < 0.3 { 12.0 } else { 0.0 }
            } else {
                [60.0, 62.0, 64.0, 65.0, 67.0, 69.0, 71.0][(rng.next() * 7.0) as usize]
            };
            notes.push(Note {
                start_ms: t as u32,
                dur_ms: dur as u32,
                midi: midi as f32,
                lyric: None,
            });
            t += dur + if rng.next() < 0.3 { 150.0 } else { 20.0 };
        }
        let tone = |hz: f64, i: usize| -> f64 {
            (1..=4)
                .map(|h| (TAU * hz * h as f64 * i as f64 / SR as f64).sin() / h as f64)
                .sum()
        };
        let hz = |m: f64| 440.0 * 2f64.powf((m - 69.0) / 12.0);
        let mut acc = vec![0.0f32; n];
        let mut noise = Rng(99);
        for (i, s) in acc.iter_mut().enumerate() {
            let ms = i as f64 * 1000.0 / SR as f64;
            let chord = chords[((ms / 2000.0) as usize) % 4];
            let decay = (-((ms % 500.0) / 400.0)).exp();
            let harm: f64 =
                chord.iter().map(|&m| tone(hz(m), i)).sum::<f64>() * 0.08 * (0.4 + 0.6 * decay);
            let beat = ms % 500.0;
            let drum = if beat < 60.0 {
                (noise.next() - 0.5) * 0.5 * (1.0 - beat / 60.0)
            } else {
                0.0
            };
            *s = (harm + drum) as f32;
        }
        let mut voice = vec![0.0f32; n];
        for note in &notes {
            let a = (note.start_ms as f64 * SR as f64 / 1000.0) as usize;
            let b = (((note.start_ms + note.dur_ms) as f64) * SR as f64 / 1000.0) as usize;
            let mut phase = 0.0;
            for (i, s) in voice.iter_mut().enumerate().take(b.min(n)).skip(a) {
                let x = (i - a) as f64 / SR as f64;
                let vib = 0.3 * (TAU * 5.5 * x).sin() * (x / 0.3).min(1.0);
                phase += TAU * hz(note.midi as f64 + vib) / SR as f64;
                *s += (0.25
                    * (1..=4)
                        .map(|h| (h as f64 * phase).sin() / h as f64)
                        .sum::<f64>()) as f32;
            }
        }
        (notes, acc, voice)
    }

    fn shifted(notes: &[Note], by_ms: i64) -> Vec<Note> {
        notes
            .iter()
            .filter_map(|n| {
                let s = n.start_ms as i64 + by_ms;
                (s >= 0).then(|| Note {
                    start_ms: s as u32,
                    ..n.clone()
                })
            })
            .collect()
    }

    #[test]
    fn midi_shifted_by_1_2_s_is_proposed_within_30_ms() {
        let (notes, acc, voice) = song(40.0);
        let mix: Vec<f32> = acc.iter().zip(&voice).map(|(a, v)| a + v).collect();
        for (shift, label) in [(-1200i64, "com voz"), (1200, "com voz"), (-1234, "com voz")] {
            let r = align_offset_ms(&shifted(&notes, shift), &mix, SR);
            eprintln!(
                "| {label}, MIDI {shift:+} ms | proposta {:+} ms | confiança {:.2} |",
                r.offset_ms, r.confidence
            );
            assert!((r.offset_ms as i64 + shift).abs() <= 30, "{shift}: {r:?}");
            assert!(r.confidence >= 0.5, "{shift}: {r:?}");
        }
        let r = align_offset_ms(&shifted(&notes, -1200), &voice, SR);
        eprintln!(
            "| só a voz, MIDI -1200 ms | proposta {:+} ms | confiança {:.2} |",
            r.offset_ms, r.confidence
        );
        assert!(
            (r.offset_ms - 1200).abs() <= 30 && r.confidence >= 0.5,
            "{r:?}"
        );
    }

    #[test]
    fn reference_at_a_different_tempo_is_not_confident() {
        // QA M1: a reference 0.25–1 % off the video's tempo has no single
        // offset; the halves disagree and the confidence drops below 0.5.
        let (notes, acc, voice) = song(120.0);
        let mix: Vec<f32> = acc.iter().zip(&voice).map(|(a, v)| a + v).collect();
        for pct in [0.0, 0.25, 0.5, 1.0] {
            let k = 1.0 + pct / 100.0;
            let stretched: Vec<Note> = notes
                .iter()
                .map(|n| Note {
                    start_ms: (n.start_ms as f64 * k) as u32,
                    dur_ms: (n.dur_ms as f64 * k) as u32,
                    ..n.clone()
                })
                .collect();
            let r = align_offset_ms(&shifted(&stretched, -1200), &mix, SR);
            // Error at the first and the last note with the proposed offset.
            let err = |n: &Note| {
                let moved = (n.start_ms as f64 * k - 1200.0) + r.offset_ms as f64;
                (moved - n.start_ms as f64).abs()
            };
            let worst = err(&notes[0]).max(err(&notes[notes.len() - 1]));
            eprintln!(
                "| andamento {pct}% | proposta {:+} ms | erro nas pontas até {worst:.0} ms | confiança {:.2} |",
                r.offset_ms, r.confidence
            );
            if pct == 0.0 {
                assert!(worst <= 30.0 && r.confidence >= LOW_CONFIDENCE, "{r:?}");
            } else {
                assert!(r.confidence < LOW_CONFIDENCE, "{pct}%: {r:?}");
            }
        }
    }

    #[test]
    fn karaoke_without_a_melody_keeps_the_current_offset() {
        // Accompaniment only (no guide voice): the chord loop repeats every 8 s, so several
        // offsets fit about as well. Owner's report: a guess seconds off was proposed; now
        // the answer is "keep the current offset" with its low confidence.
        let (notes, acc, _) = song(40.0);
        for shift in [-1200i64, 0, 1200] {
            let r = align_offset_ms(&shifted(&notes, shift), &acc, SR);
            eprintln!(
                "| só acompanhamento, MIDI {shift:+} ms | proposta {:+} ms | confiança {:.2} |",
                r.offset_ms, r.confidence
            );
            assert!(
                r.offset_ms == 0 && r.confidence < LOW_CONFIDENCE,
                "{shift}: {r:?}"
            );
        }
    }

    #[test]
    fn unrelated_audio_gives_low_confidence() {
        let (notes, ..) = song(40.0);
        let mut rng = Rng(7);
        let noise: Vec<f32> = (0..40 * SR as usize)
            .map(|_| (rng.next() - 0.5) as f32 * 0.3)
            .collect();
        let r = align_offset_ms(&notes, &noise, SR);
        eprintln!(
            "| ruído | proposta {:+} ms | confiança {:.2} |",
            r.offset_ms, r.confidence
        );
        assert!(r.confidence < LOW_CONFIDENCE, "{r:?}");
        let silent = align_offset_ms(&notes, &vec![0.0; 40 * SR as usize], SR);
        assert_eq!(
            silent,
            AlignResult {
                offset_ms: 0,
                confidence: 0.0
            }
        );
        assert_eq!(align_offset_ms(&[], &noise, SR).confidence, 0.0);
    }

    /// Accompaniment of `secs`: a chord every `bar_s` seconds in a fixed,
    /// non-looping order (C/Am/F/G), each tone with `partials` harmonics and a
    /// per-bar decay, transposed by `semitones`.
    fn backing(secs: f64, bar_s: f64, semitones: f64, partials: usize) -> Vec<f32> {
        let chords: [[f64; 3]; 4] = [
            [48.0, 52.0, 55.0],
            [45.0, 48.0, 52.0],
            [41.0, 45.0, 48.0],
            [43.0, 47.0, 50.0],
        ];
        let mut rng = Rng(0xC40D);
        let order: Vec<usize> = (0..64).map(|_| (rng.next() * 4.0) as usize).collect();
        let hz = |m: f64| 440.0 * 2f64.powf((m + semitones - 69.0) / 12.0);
        (0..(secs * SR as f64) as usize)
            .map(|i| {
                let t = i as f64 / SR as f64;
                let bar = (t / bar_s) as usize;
                let decay = 0.4 + 0.6 * (-(t - bar as f64 * bar_s) / 0.8).exp();
                let v: f64 = chords[order[bar % 64]]
                    .iter()
                    .flat_map(|&m| {
                        (1..=partials).map(move |h| (TAU * hz(m) * h as f64 * t).sin() / h as f64)
                    })
                    .sum();
                (0.08 * decay * v) as f32
            })
            .collect()
    }

    fn delayed(x: &[f32], ms: i64) -> Vec<f32> {
        let n = (ms.unsigned_abs() as usize) * SR as usize / 1000;
        if ms >= 0 {
            let mut y = vec![0.0; n];
            y.extend_from_slice(x);
            y
        } else {
            x[n..].to_vec()
        }
    }

    #[test]
    fn audio_alignment_finds_a_known_offset_within_50_ms() {
        let clip = backing(40.0, 2.0, 0.0, 4);
        for delay in [1200i64, 3500, -2300] {
            let r = align_audio_ms(&clip, &delayed(&clip, delay), SR);
            eprintln!(
                "| mesmo áudio, {delay:+} ms | proposta {:+} ms | confiança {:.2} |",
                r.offset_ms, r.confidence
            );
            assert!((r.offset_ms as i64 - delay).abs() <= 50, "{delay}: {r:?}");
            assert!(r.confidence >= LOW_CONFIDENCE, "{delay}: {r:?}");
        }
    }

    #[test]
    fn audio_alignment_survives_a_re_recorded_karaoke() {
        // Same key and tempo, another synthesis (2 partials instead of 4).
        let clip = backing(40.0, 2.0, 0.0, 4);
        let karaoke = delayed(&backing(40.0, 2.0, 0.0, 2), 1200);
        let r = align_audio_ms(&clip, &karaoke, SR);
        eprintln!(
            "| re-gravado, +1200 ms | proposta {:+} ms | confiança {:.2} |",
            r.offset_ms, r.confidence
        );
        assert!((r.offset_ms - 1200).abs() <= 50, "{r:?}");
        assert!(r.confidence >= LOW_CONFIDENCE, "{r:?}");
    }

    #[test]
    fn audio_in_another_key_or_tempo_is_not_confident() {
        let clip = backing(40.0, 2.0, 0.0, 4);
        for (label, karaoke) in [
            ("um tom acima", backing(40.0, 2.0, 2.0, 4)),
            ("meio tom abaixo", backing(40.0, 2.0, -1.0, 4)),
            ("3% mais lento", backing(41.2, 2.06, 0.0, 4)),
        ] {
            let r = align_audio_ms(&clip, &delayed(&karaoke, 1200), SR);
            eprintln!(
                "| {label} | proposta {:+} ms | confiança {:.2} |",
                r.offset_ms, r.confidence
            );
            assert!(r.confidence < LOW_CONFIDENCE, "{label}: {r:?}");
        }
        let silent = align_audio_ms(&clip, &[0.0; 100], SR);
        assert_eq!(silent.confidence, 0.0);
    }

    /// Best peak and best rival more than [`RIVAL_MS`] away, as (lag ms, score).
    fn peaks(scores: &[f64], lo: isize) -> ((f64, f64), (f64, f64)) {
        let (best, &peak) = scores
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap();
        let far = (RIVAL_MS / HOP_MS) as usize;
        let (rb, &rival) = scores
            .iter()
            .enumerate()
            .filter(|(i, _)| i.abs_diff(best) > far)
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap();
        let ms = |i: usize| (lo + i as isize) as f64 * HOP_MS;
        ((ms(best), peak), (ms(rb), rival))
    }

    /// Triads that follow `notes`' pitch classes bar by bar (`bar_ms`), so the backing's
    /// harmony repeats wherever the melody does; `loop_bars` > 0 repeats the first bars
    /// with chords instead (loop-based music). 44.1 kHz.
    fn backing_for(
        notes: &[Note],
        len: usize,
        bar_ms: f64,
        loop_bars: usize,
        partials: usize,
    ) -> Vec<f32> {
        let sr = 44_100.0;
        let bars = (len as f64 * 1000.0 / sr / bar_ms) as usize + 1;
        let mut chords: Vec<[f64; 3]> = Vec::with_capacity(bars);
        let mut last = [48.0, 52.0, 55.0];
        for b in 0..bars {
            let (t0, t1) = (b as f64 * bar_ms, (b + 1) as f64 * bar_ms);
            let mut w = [0.0f64; 12];
            for n in notes {
                let (s, e) = (n.start_ms as f64, (n.start_ms + n.dur_ms) as f64);
                let o = (e.min(t1) - s.max(t0)).max(0.0);
                w[pitch_class(n.midi as f64)] += o;
            }
            if w.iter().sum::<f64>() > 0.0 {
                let root = (0..12).max_by(|&a, &b| w[a].total_cmp(&w[b])).unwrap();
                let third = if w[(root + 3) % 12] > w[(root + 4) % 12] {
                    3.0
                } else {
                    4.0
                };
                let r = 48.0 + root as f64;
                last = [r, r + third, r + 7.0];
            }
            chords.push(last);
        }
        if loop_bars > 0 {
            let first = notes
                .first()
                .map_or(0, |n| (n.start_ms as f64 / bar_ms) as usize);
            for b in first + loop_bars..bars {
                chords[b] = chords[first + (b - first) % loop_bars];
            }
        }
        let hz = |m: f64| 440.0 * 2f64.powf((m - 69.0) / 12.0);
        (0..len)
            .map(|i| {
                let t = i as f64 / sr;
                let b = (t * 1000.0 / bar_ms) as usize;
                let tb = t - b as f64 * bar_ms / 1000.0;
                let decay = 0.4 + 0.6 * (-tb / 0.8).exp();
                let v: f64 = chords[b]
                    .iter()
                    .flat_map(|&m| {
                        (1..=partials).map(move |h| (TAU * hz(m) * h as f64 * t).sin() / h as f64)
                    })
                    .sum();
                (0.08 * decay * v) as f32
            })
            .collect()
    }

    fn rms(x: &[f32]) -> f64 {
        (x.iter().map(|&s| s as f64 * s as f64).sum::<f64>() / x.len().max(1) as f64).sqrt()
    }

    /// Diagnosis of the owner's report (offset off by ~4.7 s): real CC BY a cappellas
    /// (never in the repo), their own transcribed notes as the reference, mixed with a
    /// backing that follows their harmony. ALIGN_MATERIAL = folder of raw f32 LE mono
    /// 44.1 kHz files.
    #[test]
    #[ignore = "needs ALIGN_MATERIAL (CC voices, outside the repo)"]
    fn diagnose_alignment_on_real_voices() {
        let dir =
            std::path::PathBuf::from(std::env::var("ALIGN_MATERIAL").expect("ALIGN_MATERIAL"));
        let mut files: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "f32"))
            .collect();
        files.sort();
        let (sr, hop, n_fft) = (44_100.0, 441, (44_100.0 * WINDOW_S).round() as usize);
        let max_lag = (MAX_LAG_MS / HOP_MS) as isize;
        eprintln!(
            "| voz | fluxo | áudio | deslocamento | proposta | erro | confiança | 1º pico | rival (lag) | rival/pico |"
        );
        for f in files {
            let name = f.file_stem().unwrap().to_string_lossy().into_owned();
            let voice: Vec<f32> = std::fs::read(&f)
                .unwrap()
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| f32::from_le_bytes(*c))
                .collect();
            let notes = crate::transcribe(&voice, 44_100);
            let song = backing_for(&notes, voice.len(), 2_000.0, 0, 4);
            let looped = backing_for(&notes, voice.len(), 2_000.0, 4, 4);
            let gain = (rms(&song) / rms(&voice).max(1e-9)) as f32; // voice at the backing's level
            let mix = |b: &[f32], db: f32| -> Vec<f32> {
                let g = gain * 10f32.powf(db / 20.0);
                voice.iter().zip(b).map(|(v, a)| v * g + a).collect()
            };
            let cases: Vec<(&str, Vec<f32>)> = vec![
                ("só voz", voice.clone()),
                ("voz 0 dB + acomp.", mix(&song, 0.0)),
                ("voz −12 dB + acomp.", mix(&song, -12.0)),
                ("só acomp. (karaokê)", song.clone()),
                ("só acomp. em loop", looped.clone()),
            ];
            for (label, audio) in &cases {
                let chroma = mix_chroma(audio, sr, n_fft, hop);
                for shift in [-1200i64, 2500, -4321] {
                    let moved = shifted(&notes, shift);
                    let r = align_offset_ms(&moved, audio, 44_100);
                    let marks = note_marks(&moved, sr, n_fft, hop);
                    let scores = detrend(
                        (-max_lag..=max_lag)
                            .map(|l| marks_score(&marks, &chroma, l))
                            .collect(),
                    );
                    let ((pl, p), (rl, rv)) = peaks(&scores, -max_lag);
                    eprintln!(
                        "| {name} ({} notas) | (a) notas × áudio | {label} | {shift:+} | {:+} | {} ms | {:.2} | {pl:+.0} ms | {rl:+.0} ms | {:.2} |",
                        notes.len(),
                        r.offset_ms,
                        (r.offset_ms as i64 + shift).abs(),
                        r.confidence,
                        rv / p
                    );
                }
            }
            // (b) clip accompaniment × karaoke (re-synthesised, delayed; optionally another intro).
            let karaoke2 = backing_for(&notes, voice.len(), 2_000.0, 0, 2);
            let intro: Vec<f32> = backing(16.0, 2.0, 0.0, 2); // 22.05 kHz samples: 8 s at 44.1 kHz
            for (label, clip, karaoke) in [
                ("mesma intro", song.clone(), karaoke2.clone()),
                (
                    "karaokê com 8 s de intro a mais",
                    song.clone(),
                    [intro.clone(), karaoke2.clone()].concat(),
                ),
                (
                    "em loop",
                    looped.clone(),
                    backing_for(&notes, voice.len(), 2_000.0, 4, 2),
                ),
            ] {
                for delay in [1200i64, 4321] {
                    let target = delayed(&karaoke, delay * 2); // delayed() counts 22.05 kHz ms
                    let extra = if label.starts_with("karaokê") {
                        8_000
                    } else {
                        0
                    };
                    let r = align_audio_ms(&clip, &target, 44_100);
                    let a = mix_chroma(&clip, sr, n_fft, hop);
                    let b = mix_chroma(&target, sr, n_fft, hop);
                    let scores = detrend(
                        (-max_lag..=max_lag)
                            .map(|l| chroma_score(&a, 0..a.len(), &b, l))
                            .collect(),
                    );
                    let ((pl, p), (rl, rv)) = peaks(&scores, -max_lag);
                    eprintln!(
                        "| {name} | (b) áudio × áudio | {label} | {:+} | {:+} | {} ms | {:.2} | {pl:+.0} ms | {rl:+.0} ms | {:.2} |",
                        delay + extra,
                        r.offset_ms,
                        (r.offset_ms as i64 - delay - extra).abs(),
                        r.confidence,
                        rv / p
                    );
                }
            }
        }
    }
}
