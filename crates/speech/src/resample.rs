//! Band-limited resampling by a rational factor (windowed sinc, polyphase table),
//! streaming: the FIR history is carried between blocks, so any block split
//! gives the same samples as one call.

/// Zero crossings of the sinc on each side, at the output rate when downsampling.
const ZEROS: f64 = 16.0;
/// Cut-off as a fraction of the lower Nyquist: keeps the transition band below it.
const ROLLOFF: f64 = 0.94;

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// Streaming resampler to 16 kHz (or any rate, [`Resampler16k::with_rates`]).
/// Stop band ≈ −70 dB (Blackman window). Delay: none (the filter is centred;
/// the last ~1 ms of input waits for the next block).
pub struct Resampler16k {
    up: u64,
    down: u64,
    half: i64,
    taps: usize,
    /// `[up][taps]`: weight of input sample `i0 - half + 1 + k` for output phase `p/up`.
    table: Vec<f32>,
    /// Input not yet fully used; `hist[0]` is input index `base` (negative = leading zeros).
    hist: Vec<f32>,
    base: i64,
    /// Next output index.
    next: u64,
}

impl Resampler16k {
    /// From `sample_rate` (44.1 k, 48 k, …) to 16 kHz.
    pub fn new(sample_rate: u32) -> Self {
        Self::with_rates(sample_rate, crate::mel::SAMPLE_RATE)
    }

    pub fn with_rates(from: u32, to: u32) -> Self {
        assert!(from > 0 && to > 0, "sample rates must be positive");
        let g = gcd(from as u64, to as u64);
        let (up, down) = (to as u64 / g, from as u64 / g);
        let scale = (up as f64 / down as f64).min(1.0) * ROLLOFF;
        let half = (ZEROS / scale).ceil() as i64;
        let taps = 2 * half as usize;
        let table = (0..up)
            .flat_map(|p| {
                let frac = p as f64 / up as f64;
                (0..taps).map(move |k| {
                    let t = (k as i64 - half + 1) as f64 - frac;
                    let w = if t.abs() >= half as f64 {
                        0.0
                    } else {
                        let a = std::f64::consts::PI * t / half as f64;
                        0.42 + 0.5 * a.cos() + 0.08 * (2.0 * a).cos()
                    };
                    let st = std::f64::consts::PI * scale * t;
                    let sinc = if st == 0.0 { 1.0 } else { st.sin() / st };
                    (scale * sinc * w) as f32
                })
            })
            .collect();
        Self {
            up,
            down,
            half,
            taps,
            table,
            hist: vec![0.0; (half - 1) as usize],
            base: 1 - half,
            next: 0,
        }
    }

    /// Appends to `out` every output sample whose input window is complete.
    pub fn push(&mut self, block: &[f32], out: &mut Vec<f32>) {
        self.hist.extend_from_slice(block);
        let end = self.base + self.hist.len() as i64; // one past the last input index
        loop {
            let pos = self.next * self.down;
            let (i0, p) = ((pos / self.up) as i64, (pos % self.up) as usize);
            let first = i0 - self.half + 1;
            if first + self.taps as i64 > end {
                break;
            }
            let row = &self.table[p * self.taps..(p + 1) * self.taps];
            let src = &self.hist[(first - self.base) as usize..][..self.taps];
            out.push(row.iter().zip(src).map(|(w, s)| w * s).sum());
            self.next += 1;
        }
        // Drop input no future output needs.
        let pos = self.next * self.down;
        let keep_from = (pos / self.up) as i64 - self.half + 1;
        let drop = (keep_from - self.base).clamp(0, self.hist.len() as i64) as usize;
        self.hist.drain(..drop);
        self.base += drop as i64;
    }
}

/// `x` at `from` Hz resampled to `to` Hz in one go; length `ceil(len · to / from)`
/// (the tail is filtered against silence).
pub fn resample(x: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to {
        return x.to_vec();
    }
    let mut r = Resampler16k::with_rates(from, to);
    let n = (x.len() as u64 * r.up).div_ceil(r.down) as usize;
    let mut out = Vec::with_capacity(n + 1);
    r.push(x, &mut out);
    r.push(&vec![0.0; r.taps], &mut out);
    out.truncate(n);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(f: f64, sr: u32, secs: f64) -> Vec<f32> {
        (0..(sr as f64 * secs) as usize)
            .map(|i| (std::f64::consts::TAU * f * i as f64 / sr as f64).sin() as f32 * 0.5)
            .collect()
    }

    /// Amplitude of frequency `f` in `x` (single-bin DFT over the steady middle).
    fn amp(x: &[f32], f: f64, sr: u32) -> f64 {
        let m = &x[x.len() / 4..3 * x.len() / 4];
        let (mut re, mut im) = (0.0, 0.0);
        for (i, s) in m.iter().enumerate() {
            let a = std::f64::consts::TAU * f * i as f64 / sr as f64;
            re += *s as f64 * a.cos();
            im += *s as f64 * a.sin();
        }
        2.0 * (re * re + im * im).sqrt() / m.len() as f64
    }

    #[test]
    fn passband_tone_keeps_frequency_and_level() {
        for from in [44_100, 48_000] {
            let y = resample(&sine(1000.0, from, 1.0), from, 16_000);
            assert_eq!(y.len(), 16_000);
            let a = amp(&y, 1000.0, 16_000);
            assert!((a - 0.5).abs() < 0.005, "{from}: {a}");
        }
    }

    #[test]
    fn tones_above_the_new_nyquist_do_not_alias() {
        // 10 kHz at 44.1 k would fold to 6 kHz at 16 k.
        let y = resample(&sine(10_000.0, 44_100, 1.0), 44_100, 16_000);
        let folded = amp(&y, 6000.0, 16_000);
        assert!(folded < 0.5 * 10f64.powf(-60.0 / 20.0), "{folded}");
    }

    #[test]
    fn same_rate_is_a_copy() {
        assert_eq!(resample(&[0.1, 0.2], 16_000, 16_000), vec![0.1, 0.2]);
    }

    #[test]
    fn any_block_split_gives_the_same_samples() {
        for from in [44_100, 48_000] {
            let x = sine(440.0, from, 1.3);
            let mut whole = Vec::new();
            Resampler16k::new(from).push(&x, &mut whole);
            let mut r = Resampler16k::new(from);
            let mut parts = Vec::new();
            let mut rest = &x[..];
            for n in [1, 7, 441, 1000, 4410, 17, 48_000].iter().cycle() {
                if rest.is_empty() {
                    break;
                }
                let (a, b) = rest.split_at((*n).min(rest.len()));
                r.push(a, &mut parts);
                rest = b;
            }
            assert_eq!(parts, whole, "{from}");
            // Only the last ~1 ms waits for more input; the buffer stays small.
            assert!(x.len() as u64 * 16_000 / from as u64 - whole.len() as u64 <= 50);
            assert!(r.hist.len() <= r.taps + 3);
        }
    }
}
