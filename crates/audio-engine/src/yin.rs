//! YIN fundamental-frequency estimator (de Cheveigné & Kawahara, 2002).
//! Steps: difference function → cumulative mean normalized difference (CMND) →
//! absolute threshold (else the first dip near the global minimum) → parabolic interpolation.

use crate::{MAX_F0_HZ, MIN_CONFIDENCE, MIN_F0_HZ, YIN_THRESHOLD};

/// T-022-01: without a dip under the threshold, the first dip within this factor of the
/// global minimum is the period (noise flattens the CMND, and its global minimum then often
/// lands on 2 or 3 periods: an octave or more down). Measured in docs/testing/pitch-robustness.md.
const SUBHARMONIC_MARGIN: f32 = 1.5;
/// T-022-10: a dip this deep is a period beyond doubt (a clean tone: float noise alone
/// decides which of its multiples is deepest).
const EXACT_PERIOD: f32 = 0.01;

pub(crate) struct Yin {
    sample_rate: f32,
    tau_min: usize,
    tau_max: usize,
    /// CMND, reused between frames (no per-frame allocation).
    cmnd: Vec<f32>,
}

impl Yin {
    pub(crate) fn new(sample_rate: u32) -> Self {
        let sr = sample_rate as f32;
        let tau_min = ((sr / MAX_F0_HZ).floor() as usize).max(2);
        let tau_max = (sr / MIN_F0_HZ).ceil() as usize;
        Self {
            sample_rate: sr,
            tau_min,
            tau_max,
            cmnd: vec![0.0; tau_max + 2],
        }
    }

    /// Returns `(f0, confidence)`; `f0` is `None` when the frame has no reliable
    /// periodicity in 70–1100 Hz. Confidence = 1 − CMND at the chosen lag, so it
    /// is independent of signal level.
    pub(crate) fn detect(&mut self, x: &[f32]) -> (Option<f32>, f32) {
        let last_tau = self.tau_max + 1; // +1 so the parabola has a right neighbour
        if x.len() <= last_tau + 1 {
            return (None, 0.0);
        }
        let w = x.len() - last_tau;

        self.cmnd[0] = 1.0;
        let mut running = 0.0f64;
        for tau in 1..=last_tau {
            let d = diff(&x[..w], &x[tau..tau + w]);
            running += d;
            self.cmnd[tau] = if running > 0.0 {
                (d * tau as f64 / running) as f32
            } else {
                1.0 // digital silence: no periodicity
            };
        }

        let c = &self.cmnd;
        let global = (self.tau_min..=self.tau_max)
            .min_by(|&a, &b| c[a].total_cmp(&c[b]))
            .unwrap_or(self.tau_min);
        let near_global = c[global] * SUBHARMONIC_MARGIN;
        // T-022-10: a clear period shorter than the range (bottom under `tau_min`).
        let short = (2..self.tau_min)
            .find(|&t| c[t] <= YIN_THRESHOLD)
            .map(|mut t| {
                while t < self.tau_max && c[t + 1] < c[t] {
                    t += 1;
                }
                t
            })
            .filter(|&t| t < self.tau_min);
        let threshold = match short {
            // Nearly as deep as anything in range: that is the period (a key's ring, a beep),
            // and its in-range multiples would read it as a voice.
            Some(t) if c[t] <= near_global.max(EXACT_PERIOD) => {
                return (None, (1.0 - c[t]).clamp(0.0, 1.0));
            }
            // Far shallower: a strong upper harmonic of an in-range period, whose fractions
            // also dip under the threshold. The period is the first dip clearly deeper than
            // it. Measured on a real voice: dips at 1/3 and 2/3 of the period (~0.1) against
            // ~0.002 at the period, which the plain threshold read a fifth up.
            Some(t) => c[t] / SUBHARMONIC_MARGIN,
            // No dip under the threshold (breathy or noisy voice): the first dip nearly as
            // deep as the global minimum, never a later multiple of it.
            None => YIN_THRESHOLD.max(near_global),
        };
        let mut tau = (self.tau_min..=self.tau_max)
            .find(|&t| c[t] <= threshold)
            .unwrap_or(global);
        // Walk down to the bottom of the dip that crossed the threshold.
        while tau < self.tau_max && c[tau + 1] < c[tau] {
            tau += 1;
        }
        let (a, b, cc) = (c[tau - 1], c[tau], c[tau + 1]);
        let denom = a - 2.0 * b + cc;
        let shift = if denom.abs() > f32::EPSILON {
            (0.5 * (a - cc) / denom).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        let confidence = (1.0 - b).clamp(0.0, 1.0);
        let f0 = self.sample_rate / (tau as f32 + shift);
        let valid = confidence >= MIN_CONFIDENCE && (MIN_F0_HZ..=MAX_F0_HZ).contains(&f0);
        (valid.then_some(f0), confidence)
    }
}

/// Σ (a[j] − b[j])², accumulated in 8 independent lanes so the compiler can
/// vectorise it; the final sum is in f64 for precision. Deterministic order.
fn diff(a: &[f32], b: &[f32]) -> f64 {
    let mut lanes = [0.0f32; 8];
    let ((ca, ra), (cb, rb)) = (a.as_chunks::<8>(), b.as_chunks::<8>());
    let tail: f32 = ra.iter().zip(rb).map(|(x, y)| (x - y) * (x - y)).sum();
    for (xa, xb) in ca.iter().zip(cb) {
        for i in 0..8 {
            let d = xa[i] - xb[i];
            lanes[i] += d * d;
        }
    }
    lanes.iter().map(|&v| v as f64).sum::<f64>() + tail as f64
}
