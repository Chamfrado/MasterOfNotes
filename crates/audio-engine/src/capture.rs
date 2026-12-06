//! Live microphone capture (SPEC-004 R1, R8): cpal (WASAPI on Windows) → lock-free
//! SPSC ring buffer → analysis thread → `on_frame`. The audio callback only
//! downmixes to mono and pushes into the ring: no allocation, no locks, no DSP.

use crate::{AnalysisFrame, Analyzer, AudioError, CaptureConfig};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Ring capacity in seconds of mono audio: the analysis thread may lag this much.
const RING_SECONDS: usize = 2;
const IDLE_SLEEP: Duration = Duration::from_millis(5);
/// T-022-31 diagnostics queue, in driver packets (~10 ms each): the analysis thread may lag
/// this much before records are lost (the audio is not).
const PACKET_QUEUE: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InputDevice {
    /// cpal 0.15 has no stable device id; the device name is used.
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub sample_rate: u32,
    pub channels: u16,
}

fn device_err(e: impl std::fmt::Display) -> AudioError {
    AudioError::Device(e.to_string())
}

/// Input devices of the default host (WASAPI on Windows). Devices that report
/// no default input configuration are unusable and are skipped.
pub fn list_input_devices() -> Result<Vec<InputDevice>, AudioError> {
    let host = cpal::default_host();
    let default = host.default_input_device().and_then(|d| d.name().ok());
    Ok(host
        .input_devices()
        .map_err(device_err)?
        .filter_map(|d| {
            let name = d.name().ok()?;
            let cfg = d.default_input_config().ok()?;
            Some(InputDevice {
                id: name.clone(),
                is_default: default.as_deref() == Some(name.as_str()),
                name,
                sample_rate: cfg.sample_rate().0,
                channels: cfg.channels(),
            })
        })
        .collect())
}

/// Shared with the audio callback.
#[derive(Default)]
struct Counters {
    /// Mono samples delivered by the driver.
    captured: AtomicU64,
    /// Of those, samples dropped because the ring was full.
    dropped: AtomicU64,
}

/// T-022-31 diagnostics, only with `MON_ANCHOR_LOG`: one record per driver packet.
#[derive(Clone, Copy, Debug)]
struct Packet {
    /// The packet's capture timestamp (QPC on WASAPI) since the first packet's.
    since_first: Duration,
    /// Samples counted before this packet (the `captured_samples` of its first sample).
    counted: u64,
}

/// Gap = where the driver's timestamp puts a packet − where the sample counter puts it, i.e.
/// (capture − capture₀) × rate − counted. Grows when the driver loses samples the counter never
/// saw; a steady slope is clock drift between the device and QPC.
#[derive(Default)]
struct GapLog {
    packets: u64,
    elapsed_s: f64,
    gap_samples: f64,
    max_jump_ms: f64,
    jumps_over_1ms: u64,
}

impl GapLog {
    /// Records `p` and returns its log line.
    fn packet(&mut self, p: Packet, rate: u32) -> String {
        let rate = f64::from(rate.max(1));
        let gap = p.since_first.as_secs_f64() * rate - p.counted as f64;
        let jump_ms = (gap - self.gap_samples) * 1000.0 / rate;
        if jump_ms.abs() > self.max_jump_ms.abs() {
            self.max_jump_ms = jump_ms;
        }
        self.jumps_over_1ms += u64::from(jump_ms.abs() > 1.0);
        self.packets += 1;
        self.elapsed_s = p.since_first.as_secs_f64();
        self.gap_samples = gap;
        format!(
            "capture packet: sample {} gap {gap:+.1} samples ({:+.2} ms) jump {jump_ms:+.2} ms",
            p.counted,
            gap * 1000.0 / rate
        )
    }

    fn summary(&self, rate: u32) -> String {
        format!(
            "capture gap summary: packets={} over {:.1} s, total gap {:+.1} samples ({:+.2} ms), largest jump {:+.2} ms, jumps > 1 ms: {}",
            self.packets,
            self.elapsed_s,
            self.gap_samples,
            self.gap_samples * 1000.0 / f64::from(rate.max(1)),
            self.max_jump_ms,
            self.jumps_over_1ms
        )
    }
}

/// Running capture. Analysis runs on its own thread (which also owns the cpal
/// stream, so `Capture` is `Send`). Drop = stop.
pub struct Capture {
    stop: Arc<AtomicBool>,
    error: Arc<Mutex<Option<String>>>,
    counters: Arc<Counters>,
    thread: Option<JoinHandle<()>>,
    sample_rate: u32,
}

impl Capture {
    /// `device_id = None` uses the system default input.
    pub fn start(
        device_id: Option<&str>,
        cfg: CaptureConfig,
        mut on_frame: impl FnMut(AnalysisFrame) + Send + 'static,
    ) -> Result<Capture, AudioError> {
        Self::spawn(device_id, move |sample_rate| {
            let mut analyzer = Analyzer::new(sample_rate, cfg);
            move |_: u64, block: &[f32]| analyzer.push(block, &mut on_frame)
        })
    }

    /// Like [`Capture::start`], also handing each raw mono block to `on_block`
    /// (index of its first sample, as `captured_samples`; device rate) on the same
    /// analysis thread, before its frames. SPEC-018: the lyrics voice buffer.
    pub fn start_tapped(
        device_id: Option<&str>,
        cfg: CaptureConfig,
        mut on_block: impl FnMut(u64, u32, &[f32]) + Send + 'static,
        mut on_frame: impl FnMut(AnalysisFrame) + Send + 'static,
    ) -> Result<Capture, AudioError> {
        Self::spawn(device_id, move |sample_rate| {
            let mut analyzer = Analyzer::new(sample_rate, cfg);
            move |first: u64, block: &[f32]| {
                on_block(first, sample_rate, block);
                analyzer.push(block, &mut on_frame)
            }
        })
    }

    /// Same device, ring and thread, without analysis: delivers mono blocks with
    /// the index of their first sample (same numbering as `captured_samples`).
    pub fn start_raw(
        device_id: Option<&str>,
        on_samples: impl FnMut(u64, &[f32]) + Send + 'static,
    ) -> Result<Capture, AudioError> {
        Self::spawn(device_id, move |_| on_samples)
    }

    /// `make` builds the block consumer on the capture thread once the sample
    /// rate is known.
    fn spawn<P: FnMut(u64, &[f32])>(
        device_id: Option<&str>,
        make: impl FnOnce(u32) -> P + Send + 'static,
    ) -> Result<Capture, AudioError> {
        let stop = Arc::new(AtomicBool::new(false));
        let error = Arc::new(Mutex::new(None));
        let counters = Arc::new(Counters::default());
        let (ready_tx, ready_rx) = mpsc::sync_channel(1);
        let id = device_id.map(str::to_owned);
        let (stop2, error2, counters2) = (stop.clone(), error.clone(), counters.clone());
        let thread = thread::Builder::new()
            .name("mic-analysis".into())
            .spawn(move || run(id, make, stop2, error2, counters2, ready_tx))
            .map_err(device_err)?;
        match ready_rx.recv() {
            Ok(Ok(sample_rate)) => Ok(Capture {
                stop,
                error,
                counters,
                thread: Some(thread),
                sample_rate,
            }),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(_) => {
                let _ = thread.join();
                Err(AudioError::Device(
                    "a thread de análise terminou inesperadamente".into(),
                ))
            }
        }
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Mono samples delivered by the driver so far, counted inside the audio
    /// callback. Use it to anchor the music clock: unlike the `sample_index` of
    /// the latest analysed frame, it carries no ring-buffer/analysis delay.
    /// Sample `n` here is sample `n` of `AnalysisFrame::sample_index`.
    pub fn captured_samples(&self) -> u64 {
        self.counters.captured.load(Ordering::Acquire)
    }

    /// Samples the callback counted in `captured_samples` but could not hand to
    /// the analysis (ring full: analysis stalled > RING_SECONDS). They were never
    /// analysed: count them as missing audio.
    pub fn dropped_samples(&self) -> u64 {
        self.counters.dropped.load(Ordering::Acquire)
    }

    /// Stream error reported by the driver (e.g. device unplugged), if any.
    /// After an error the capture stops producing frames.
    pub fn take_error(&self) -> Option<AudioError> {
        self.error.lock().ok()?.take().map(AudioError::Device)
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn run<P: FnMut(u64, &[f32])>(
    device_id: Option<String>,
    make: impl FnOnce(u32) -> P,
    stop: Arc<AtomicBool>,
    error: Arc<Mutex<Option<String>>>,
    counters: Arc<Counters>,
    ready: mpsc::SyncSender<Result<u32, AudioError>>,
) {
    let log_gaps = std::env::var_os("MON_ANCHOR_LOG").is_some();
    let (stream, mut consumer, sample_rate, mut packets) =
        match open(device_id.as_deref(), error.clone(), counters, log_gaps) {
            Ok(v) => v,
            Err(e) => {
                let _ = ready.send(Err(e));
                return;
            }
        };
    if let Err(e) = stream.play() {
        let _ = ready.send(Err(device_err(e)));
        return;
    }
    let _ = ready.send(Ok(sample_rate));

    let mut process = make(sample_rate);
    let mut consumed = 0u64;
    let mut gaps = GapLog::default();
    while !stop.load(Ordering::Relaxed) {
        if let Some(rx) = &mut packets {
            while let Ok(p) = rx.pop() {
                log::info!("{}", gaps.packet(p, sample_rate));
            }
        }
        if error.lock().map(|e| e.is_some()).unwrap_or(true) {
            break;
        }
        let n = consumer.slots();
        if n == 0 {
            thread::sleep(IDLE_SLEEP);
            continue;
        }
        if let Ok(chunk) = consumer.read_chunk(n) {
            let (a, b) = chunk.as_slices();
            for block in [a, b].into_iter().filter(|b| !b.is_empty()) {
                process(consumed, block);
                consumed += block.len() as u64;
            }
            chunk.commit_all();
        }
    }
    drop(stream);
    if packets.is_some() {
        log::info!("{}", gaps.summary(sample_rate));
    }
}

type Opened = (
    cpal::Stream,
    rtrb::Consumer<f32>,
    u32,
    Option<rtrb::Consumer<Packet>>,
);

fn open(
    device_id: Option<&str>,
    error: Arc<Mutex<Option<String>>>,
    counters: Arc<Counters>,
    log_gaps: bool,
) -> Result<Opened, AudioError> {
    let host = cpal::default_host();
    let device = match device_id {
        None => host.default_input_device(),
        Some(id) => host
            .input_devices()
            .map_err(device_err)?
            .find(|d| d.name().is_ok_and(|n| n == id)),
    }
    .ok_or_else(|| AudioError::Device("microfone não encontrado".into()))?;
    let supported = device.default_input_config().map_err(device_err)?;
    let sample_rate = supported.sample_rate().0;
    let channels = supported.channels() as usize;
    let config: cpal::StreamConfig = supported.config();
    let (producer, consumer) = rtrb::RingBuffer::new(sample_rate as usize * RING_SECONDS);
    let (tx, rx) = log_gaps
        .then(|| rtrb::RingBuffer::new(PACKET_QUEUE))
        .unzip();
    let on_error = move |e: cpal::StreamError| {
        if let Ok(mut slot) = error.lock() {
            slot.get_or_insert(e.to_string());
        }
    };
    use cpal::SampleFormat as F;
    let stream = match supported.sample_format() {
        F::F32 => build::<f32>(&device, &config, channels, producer, tx, counters, on_error),
        F::I16 => build::<i16>(&device, &config, channels, producer, tx, counters, on_error),
        F::U16 => build::<u16>(&device, &config, channels, producer, tx, counters, on_error),
        F::I32 => build::<i32>(&device, &config, channels, producer, tx, counters, on_error),
        other => {
            return Err(AudioError::Device(format!(
                "formato de amostra não suportado: {other}"
            )));
        }
    }?;
    Ok((stream, consumer, sample_rate, rx))
}

/// Runs the driver's capture thread at TIME_CRITICAL, as cpal intends: cpal 0.15.3 passes the
/// thread *id* as the handle (src/host/wasapi/stream.rs:324-333, `boost_current_thread_priority`),
/// so its call fails silently and capture competes with background work (song preparation,
/// SPEC-016 R7) at normal priority. Remove when cpal fixes it.
#[cfg(windows)]
fn boost_capture_thread() {
    use windows_sys::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL,
    };
    // SAFETY: GetCurrentThread is a pseudo-handle for the calling thread; no memory involved.
    if unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) } == 0 {
        log::warn!(
            "capture thread priority not raised: {}",
            std::io::Error::last_os_error()
        );
    }
}

#[cfg(not(windows))]
fn boost_capture_thread() {}

fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    channels: usize,
    mut producer: rtrb::Producer<f32>,
    mut packets: Option<rtrb::Producer<Packet>>,
    counters: Arc<Counters>,
    on_error: impl FnMut(cpal::StreamError) + Send + 'static,
) -> Result<cpal::Stream, AudioError>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = channels.max(1);
    let scale = 1.0 / channels as f32;
    let mut boosted = false;
    let mut first: Option<cpal::StreamInstant> = None;
    device
        .build_input_stream(
            config,
            // Real-time callback: downmix + push only. A full ring drops samples
            // (analysis lagging > RING_SECONDS) instead of blocking the driver.
            move |data: &[T], info: &cpal::InputCallbackInfo| {
                if !boosted {
                    boosted = true;
                    boost_capture_thread();
                }
                let mut lost = 0u64;
                for frame in data.chunks_exact(channels) {
                    let mono = frame.iter().map(|s| s.to_sample::<f32>()).sum::<f32>() * scale;
                    lost += u64::from(producer.push(mono).is_err());
                }
                // ponytail: a dropped push also desyncs sample_index from `captured`
                // (frames after it map earlier); only if analysis stalls > RING_SECONDS.
                // Drops are counted so the session can treat them as missing audio.
                if lost > 0 {
                    counters.dropped.fetch_add(lost, Ordering::Release);
                }
                let counted = counters
                    .captured
                    .fetch_add((data.len() / channels) as u64, Ordering::Release);
                if let Some(tx) = &mut packets {
                    let at = info.timestamp().capture;
                    let first = *first.get_or_insert(at);
                    // A full queue loses the record, never the audio.
                    let _ = tx.push(Packet {
                        since_first: at.duration_since(&first).unwrap_or_default(),
                        counted,
                    });
                }
            },
            on_error,
            None,
        )
        .map_err(device_err)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: f64, counted: u64) -> Packet {
        Packet {
            since_first: Duration::from_secs_f64(ms / 1000.0),
            counted,
        }
    }

    #[test]
    fn gap_is_zero_while_timestamps_match_the_counter() {
        let mut g = GapLog::default();
        for k in 0..100u64 {
            g.packet(at(k as f64 * 10.0, k * 480), 48_000);
        }
        assert_eq!(g.packets, 100);
        assert!(g.gap_samples.abs() < 0.01, "{}", g.gap_samples);
        assert_eq!(g.jumps_over_1ms, 0);
    }

    #[test]
    fn lost_packet_shows_as_a_jump_and_stays_in_the_total() {
        let mut g = GapLog::default();
        // 10 ms packets; the driver drops the one at 50 ms (480 samples the counter never saw),
        // and timestamps jitter ±0.3 ms (not a jump).
        let mut counted = 0;
        for k in 0..20u64 {
            if k == 5 {
                continue;
            }
            let jitter = if k % 2 == 0 { 0.3 } else { -0.3 };
            let line = g.packet(at(k as f64 * 10.0 + jitter, counted), 48_000);
            if k == 6 {
                assert!(line.contains("jump +10.00"), "{line}");
            }
            counted += 480;
        }
        assert!((g.gap_samples - (480.0 - 0.3 * 48.0)).abs() < 0.01);
        assert_eq!(g.jumps_over_1ms, 1);
        assert!((g.max_jump_ms - 10.0).abs() < 0.01, "{}", g.max_jump_ms);
        let s = g.summary(48_000);
        assert!(
            s.contains("packets=19") && s.contains("jumps > 1 ms: 1"),
            "{s}"
        );
    }

    /// The default microphone for 5 s, gap logging on (as with `MON_ANCHOR_LOG`).
    #[test]
    #[ignore = "real microphone: cargo test -p audio-engine --lib capture -- --ignored --nocapture"]
    fn default_microphone_gap() {
        let counters = Arc::new(Counters::default());
        let (stream, _consumer, rate, rx) =
            open(None, Arc::default(), counters.clone(), true).expect("default microphone");
        stream.play().expect("play");
        thread::sleep(Duration::from_secs(5));
        drop(stream);
        let mut g = GapLog::default();
        let mut rx = rx.expect("gap queue");
        while let Ok(p) = rx.pop() {
            let before = g.jumps_over_1ms;
            let line = g.packet(p, rate);
            if g.packets <= 3 || g.jumps_over_1ms > before {
                println!("{line}");
            }
        }
        println!("{}", g.summary(rate));
        println!(
            "rate {rate} Hz, counted {} samples",
            counters.captured.load(Ordering::Acquire)
        );
        assert!(g.packets > 0 && g.elapsed_s > 4.0);
    }
}
