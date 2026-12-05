//! Noise gate of the singer's voice before speech recognition (QA #8, SPEC-018): a guide
//! voice leaking into the microphone below the noise floor + margin becomes silence.

/// The gate stays open this long after a stretch above it (word tails, soft consonants).
pub const GATE_HOLD_MS: u64 = 150;

/// Streaming gate: each 10 ms stretch (aligned to the stream's sample index) whose mean
/// power is below the threshold becomes zeros, unless it falls within [`GATE_HOLD_MS`]
/// after a stretch above it.
// ponytail: no look-ahead, a soft consonant before a word's first vowel may be cut;
// delay the buffer by the hold if the sung-accuracy test shows it matters.
#[derive(Debug, Clone)]
pub struct NoiseGate {
    power: f64,
    hop: u64,
    hold: u64,
    open_until: u64,
}

impl NoiseGate {
    /// `threshold_dbfs` = noise floor + gate margin (`CaptureConfig`).
    pub fn new(sample_rate: u32, threshold_dbfs: f32) -> Self {
        Self {
            power: 10f64.powf(threshold_dbfs as f64 / 10.0),
            hop: (sample_rate as u64 / 100).max(1),
            hold: sample_rate as u64 * GATE_HOLD_MS / 1000,
            open_until: 0,
        }
    }

    /// Gates `block` in place; its first sample is the stream's sample `first`.
    pub fn apply(&mut self, first: u64, block: &mut [f32]) {
        let mut i = 0;
        while i < block.len() {
            let at = first + i as u64;
            let end = ((at / self.hop + 1) * self.hop - first).min(block.len() as u64) as usize;
            let part = &mut block[i..end];
            let power = part.iter().map(|&s| s as f64 * s as f64).sum::<f64>() / part.len() as f64;
            if power >= self.power {
                self.open_until = first + end as u64 + self.hold;
            } else if at >= self.open_until {
                part.fill(0.0);
            }
            i = end;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiet_stretches_close_after_the_hold_and_blocks_do_not_matter() {
        // 1 kHz: 100 ms at −20 dBFS, then 400 ms at −70 dBFS; threshold −50 dBFS.
        let x: Vec<f32> = (0..500)
            .map(|i| if i < 100 { 0.1 } else { 0.000_3 })
            .collect();
        let mut whole = x.clone();
        NoiseGate::new(1_000, -50.0).apply(0, &mut whole);
        assert!(
            whole[..250].iter().all(|&s| s != 0.0),
            "voice + 150 ms hold"
        );
        assert!(whole[250..].iter().all(|&s| s == 0.0), "then silence");
        let mut parts = x.clone();
        let mut g = NoiseGate::new(1_000, -50.0);
        for (k, c) in parts.chunks_mut(7).enumerate() {
            g.apply(k as u64 * 7, c);
        }
        assert_eq!(parts, whole, "any block split, same output");
    }
}
