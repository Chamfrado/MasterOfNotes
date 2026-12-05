//! Synthetic "la" / sustained "a" sung on the melody of a real voice (anti-cheat input,
//! SPEC-018 R8): our own synthesis, shared by the spike and the a cappella test.

/// The notes of `voice` (`song_analysis::transcribe`) re-sung as /la/ (70 ms of /l/, then
/// /a/) or a sustained /a/, with formant filters and a light vibrato; peak 0.5.
pub fn synth_vowel(voice: &[f32], sr: u32, kind: &str) -> Vec<f32> {
    let notes = song_analysis::transcribe(voice, sr);
    let mut out = vec![0f32; voice.len()];
    let a = [(800.0, 80.0), (1150.0, 90.0), (2900.0, 120.0)];
    let l = [(360.0, 60.0), (1300.0, 90.0), (2700.0, 120.0)];
    let gain = |f: f64, fm: &[(f64, f64)]| -> f64 {
        fm.iter()
            .map(|(fc, bw)| {
                1.0 / (((1.0 - (f / fc).powi(2)).powi(2) + (f * bw / (fc * fc)).powi(2)).sqrt())
            })
            .product()
    };
    let sr_f = sr as f64;
    for n in &notes {
        let start = (n.start_ms as f64 * sr_f / 1000.0) as usize;
        let len = (n.dur_ms as f64 * sr_f / 1000.0) as usize;
        let f0 = 440.0 * 2f64.powf((n.midi as f64 - 69.0) / 12.0);
        let mut phase = 0.0f64;
        for i in 0..len {
            let t = i as f64 / sr_f;
            let vib = if t > 0.2 {
                2f64.powf(0.3 / 12.0 * (std::f64::consts::TAU * 5.5 * t).sin())
            } else {
                1.0
            };
            let f = f0 * vib;
            phase += std::f64::consts::TAU * f / sr_f;
            // /l/ for the first 70 ms, 40 ms glide into /a/.
            let mix = if kind == "la" {
                ((t - 0.07) / 0.04).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let mut s = 0.0;
            let mut k = 1.0;
            while k * f < 5000.0 {
                let fk = k * f;
                let g = (1.0 - mix) * 0.4 * gain(fk, &l) + mix * gain(fk, &a);
                s += g / k.powf(1.5) * (k * phase).sin();
                k += 1.0;
            }
            let env = (t / 0.02).min(1.0) * ((len - i) as f64 / (0.05 * sr_f)).min(1.0);
            if let Some(o) = out.get_mut(start + i) {
                *o += (s * env) as f32;
            }
        }
    }
    let peak = out.iter().fold(0f32, |m, s| m.max(s.abs())).max(1e-9);
    out.iter().map(|s| s / peak * 0.5).collect()
}
