//! T-019-01 measurement harness (spike; nothing here ships).
//!
//! cargo run --release -p speech --example spike -- <model_dir> <fp32|q> <audio> <lang|auto> [options]
//!   --lyrics <txt>        word accuracy against these lyrics (SPEC-018 R8 matching)
//!   --threads <n>         intra-op threads (default 3 = intra_threads() on the reference machine)
//!   --separate <onnx>     run our Separator first (the "auto" source) and transcribe its vocals
//!   --bg-separate <onnx>  keep a separation loop running on another thread meanwhile
//!   --mix <audio> <db>    add this audio (e.g. instrumental) with the input at <db> relative RMS
//!   --synth <la|aa>       replace the input by a synthetic "la"/"a" vowel following its melody
//!   --repeat-to <secs>    loop the input up to this length (timing runs)
//!   --dump <file>         also write the 16 kHz recognizer input as f32le
//!
//! ORT_DYLIB_PATH must point at onnxruntime.dll.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use speech::{Recognizer, resample};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let pos: Vec<&String> = args.iter().take(4).collect();
    if pos.len() < 4 {
        eprintln!("usage: spike <model_dir> <fp32|q> <audio> <lang|auto> [options]");
        std::process::exit(2);
    }
    let opt = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .map(|i| args[i + 1..].to_vec())
    };
    let dir = PathBuf::from(pos[0]);
    let variant = pos[1].as_str();
    let lang = (pos[3] != "auto").then_some(pos[3].as_str());
    let threads: usize = opt("--threads").map_or(3, |v| v[0].parse().expect("threads"));

    let (mut audio, sr) = decode(Path::new(pos[2]));
    if let Some(r) = opt("--repeat-to") {
        let n = (r[0].parse::<f32>().expect("secs") * sr as f32) as usize;
        audio = audio.iter().copied().cycle().take(n).collect();
    }
    if let Some(v) = opt("--mix") {
        let (other, osr) = decode(Path::new(&v[0]));
        let other = resample(&other, osr, sr);
        let db: f32 = v[1].parse().expect("db");
        let g = 10f32.powf(db / 20.0) * rms(&other) / rms(&audio).max(1e-9);
        audio = (0..audio.len().max(other.len()))
            .map(|i| audio.get(i).map_or(0.0, |s| s * g) + other.get(i).copied().unwrap_or(0.0))
            .collect();
        let peak = audio.iter().fold(0f32, |m, s| m.max(s.abs()));
        if peak > 1.0 {
            audio.iter_mut().for_each(|s| *s /= peak);
        }
    }
    if let Some(kind) = opt("--synth") {
        audio = synth_vowel(&audio, sr, &kind[0]);
    }
    let secs = audio.len() as f32 / sr as f32;

    let stop = Arc::new(AtomicBool::new(false));
    let bg = opt("--bg-separate").map(|v| {
        let model = PathBuf::from(&v[0]);
        let mono44 = resample(&audio, sr, 44_100);
        let stop = stop.clone();
        std::thread::spawn(move || {
            let known = song_analysis::known_models()[0];
            let mut sep = song_analysis::Separator::load_with_threads(&model, &known, threads)
                .expect("separator");
            let mut loops = 0;
            while !stop.load(Ordering::Relaxed) {
                sep.vocals(&mono44, 44_100, &mut |_| {}, &stop).ok();
                loops += 1;
            }
            loops
        })
    });

    let mut source = audio.clone();
    let mut sep_s = 0.0;
    if let Some(v) = opt("--separate") {
        let t = Instant::now();
        let known = song_analysis::known_models()[0];
        let mut sep =
            song_analysis::Separator::load_with_threads(Path::new(&v[0]), &known, threads)
                .expect("separator");
        let mono44 = resample(&audio, sr, 44_100);
        let vocals = sep
            .vocals(&mono44, 44_100, &mut |_| {}, &AtomicBool::new(false))
            .expect("separate");
        source = resample(&vocals, 44_100, sr);
        sep_s = t.elapsed().as_secs_f32();
    }

    let t = Instant::now();
    let pcm = speech::resample_to_16k(&source, sr);
    let resample_s = t.elapsed().as_secs_f32();
    if let Some(path) = opt("--dump") {
        // 16 kHz f32le of the recognizer input (the app's perf_lyrics_end_of_song reads it).
        let bytes: Vec<u8> = pcm.iter().flat_map(|s| s.to_le_bytes()).collect();
        std::fs::write(&path[0], bytes).expect("dump");
    }
    let (enc, dec) = match variant {
        "fp32" => ("encoder_model.onnx", "decoder_model_merged.onnx"),
        "q" => (
            "encoder_model_quantized.onnx",
            "decoder_model_merged_quantized.onnx",
        ),
        "int8" => (
            "encoder_model_int8.onnx",
            "decoder_model_merged_quantized.onnx",
        ),
        // Quantized encoder (faster) + fp32 decoder (one-token steps: int8 is slower there).
        "mix" => ("encoder_model_quantized.onnx", "decoder_model_merged.onnx"),
        other => panic!("variant {other}"),
    };
    let t = Instant::now();
    let mut rec = Recognizer::load_files(
        &dir.join("onnx").join(enc),
        &dir.join("onnx").join(dec),
        &dir,
        threads,
    )
    .expect("load");
    let load_s = t.elapsed().as_secs_f32();
    let t = Instant::now();
    let (tr, stats) = rec
        .transcribe_detailed(&pcm, lang, &mut |_| {}, &AtomicBool::new(false))
        .expect("transcribe");
    let asr_s = t.elapsed().as_secs_f32();
    stop.store(true, Ordering::Relaxed);
    let bg_loops = bg.map(|h| h.join().expect("background separation died"));

    for w in &stats {
        println!(
            "WIN {:>6.1}s nsp={:.2} lp={:+.2} cr={:.2} {} | {}",
            w.start_ms as f32 / 1000.0,
            w.no_speech_prob,
            w.avg_logprob,
            w.compression_ratio,
            if w.kept { "KEEP" } else { "DROP" },
            w.text.trim()
        );
    }
    let (toks, enc_ms, dec_ms) = stats.iter().fold((0, 0, 0), |(a, b, c), w| {
        (a + w.tokens, b + w.encode_ms, c + w.decode_ms)
    });
    println!(
        "PROFILE windows={} tokens={toks} encode={:.2}s decode={:.2}s ms/token={:.1}",
        stats.len(),
        enc_ms as f32 / 1000.0,
        dec_ms as f32 / 1000.0,
        dec_ms as f32 / toks.max(1) as f32
    );
    for s in &tr.segments {
        println!(
            "SEG [{:>7.2} → {:>7.2}] {}",
            s.start_ms as f32 / 1000.0,
            s.end_ms as f32 / 1000.0,
            s.text
        );
    }
    let hyp: String = tr
        .segments
        .iter()
        .map(|s| s.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let raw: String = stats
        .iter()
        .map(|w| w.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    print!(
        "RESULT model={} variant={variant} lang={} audio={secs:.1}s threads={threads} load={load_s:.2}s resample={resample_s:.2}s separate={sep_s:.1}s asr={asr_s:.2}s rtf={:.3} peak_mb={:.0} bg_loops={:?}",
        dir.file_name().unwrap().to_string_lossy(),
        tr.language,
        asr_s / secs,
        peak_mb(),
        bg_loops
    );
    if let Some(l) = opt("--lyrics") {
        let text = std::fs::read_to_string(&l[0]).expect("lyrics");
        let r = words(&text);
        for (name, h) in [("kept", &hyp), ("raw", &raw)] {
            let h = words(h);
            println!();
            print!(
                " {name}: ref={} hyp={} acerto={:.3} precisao={:.3} wer={:.3}",
                r.len(),
                h.len(),
                fuzzy_lcs(&r, &h) as f32 / r.len().max(1) as f32,
                fuzzy_lcs(&r, &h) as f32 / h.len().max(1) as f32,
                levenshtein(&r, &h) as f32 / r.len().max(1) as f32
            );
        }
    }
    println!();
}

fn decode(path: &Path) -> (Vec<f32>, u32) {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::DecoderOptions;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;
    let file = std::fs::File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .expect("format");
    let mut format = probed.format;
    let track = format.default_track().expect("track").clone();
    let mut dec = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .expect("codec");
    let mut out = Vec::new();
    let mut sr = track.codec_params.sample_rate.unwrap_or(44_100);
    while let Ok(packet) = format.next_packet() {
        if packet.track_id() != track.id {
            continue;
        }
        let Ok(buf) = dec.decode(&packet) else {
            continue;
        };
        let spec = *buf.spec();
        sr = spec.rate;
        let ch = spec.channels.count();
        let mut sb = SampleBuffer::<f32>::new(buf.capacity() as u64, spec);
        sb.copy_interleaved_ref(buf);
        out.extend(
            sb.samples()
                .chunks(ch)
                .map(|f| f.iter().sum::<f32>() / ch as f32),
        );
    }
    (out, sr)
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|s| s * s).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

/// Lowercase words, punctuation stripped (apostrophes inside words kept).
fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .replace(['’', '‘'], "'")
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .map(|w| w.trim_matches('\'').to_owned())
        .filter(|w| !w.is_empty())
        .collect()
}

fn edit<T: PartialEq>(a: &[T], b: &[T]) -> usize {
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut cur = vec![i + 1; b.len() + 1];
        for (j, y) in b.iter().enumerate() {
            cur[j + 1] = (prev[j] + usize::from(x != y))
                .min(prev[j + 1] + 1)
                .min(cur[j] + 1);
        }
        prev = cur;
    }
    prev[b.len()]
}

fn levenshtein(a: &[String], b: &[String]) -> usize {
    edit(a, b)
}

/// SPEC-018 R8: a word hits when its normalised Levenshtein similarity is ≥ 0.75.
fn similar(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let n = a.len().max(b.len()).max(1);
    1.0 - edit(&a, &b) as f32 / n as f32 >= 0.75
}

/// Hits of the best monotonic alignment (LCS under `similar`).
fn fuzzy_lcs(r: &[String], h: &[String]) -> usize {
    let mut prev = vec![0usize; h.len() + 1];
    for x in r {
        let mut cur = vec![0usize; h.len() + 1];
        for (j, y) in h.iter().enumerate() {
            cur[j + 1] = if similar(x, y) {
                prev[j] + 1
            } else {
                prev[j + 1].max(cur[j])
            };
        }
        prev = cur;
    }
    prev[h.len()]
}

/// Sung "la"/"a" on the melody of `voice` (our YIN notes): harmonic source
/// shaped by vowel formants, vibrato, short attack/release.
fn synth_vowel(voice: &[f32], sr: u32, kind: &str) -> Vec<f32> {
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

#[cfg(windows)]
fn peak_mb() -> f64 {
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut c: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
    c.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    // SAFETY: valid pseudo-handle and a correctly sized out struct.
    let ok = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
    if ok == 0 {
        f64::NAN
    } else {
        c.PeakWorkingSetSize as f64 / 1_048_576.0
    }
}

#[cfg(not(windows))]
fn peak_mb() -> f64 {
    f64::NAN
}
