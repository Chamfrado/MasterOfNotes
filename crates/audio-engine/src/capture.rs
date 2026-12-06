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
    /// Mono samples delivered by the driver, plus the ones it lost (T-022-31 fill).
    captured: AtomicU64,
    /// Of those, samples never analysed: lost by the driver or dropped by a full ring.
    dropped: AtomicU64,
}

/// T-022-31: a gap shorter than this (ms) is timestamp jitter (measured ≤ 0.1 ms on WASAPI).
const FILL_MIN_MS: f64 = 1.0;
/// T-022-31: a longer gap is a device restart, not lost packets: nothing is filled and the
/// music clock's resync takes over.
const FILL_MAX_MS: f64 = 500.0;
/// Marks a sample the driver lost ("no audio") in the ring; never analysed.
const NO_AUDIO: f32 = f32::NAN;

/// T-022-31: places each driver packet by its capture timestamp (QPC on WASAPI). When a packet
/// starts later than the samples counted so far say, the driver lost audio the callback never
/// saw: those samples are filled as "no audio", so the counter (the music clock's anchor) and
/// the frames' `sample_index` stay on real time, and the loss counts as missing audio.
struct GapClock {
    rate: f64,
    /// (seconds since the first packet, samples counted) the gap is measured from.
    origin: Option<(f64, u64)>,
    /// The previous packet was already late: a gap is filled only when it holds for two
    /// packets, so one late timestamp (jitter) never inserts a hole.
    late: bool,
}

impl GapClock {
    fn new(sample_rate: u32) -> Self {
        Self {
            rate: f64::from(sample_rate.max(1)),
            origin: None,
            late: false,
        }
    }

    /// For a packet stamped `t` s after the first, with `counted` samples before it: its gap in
    /// samples (+ = later than counted) and how many "no audio" samples go before it.
    /// A device clock running ahead (gap < −1 ms) or a restart (> 500 ms) removes nothing and
    /// fills nothing: the gap is measured from that packet on.
    fn packet(&mut self, t: f64, counted: u64) -> (f64, u64) {
        let (t0, c0) = *self.origin.get_or_insert((t, counted));
        let gap = (t - t0) * self.rate - counted.saturating_sub(c0) as f64;
        let ms = gap * 1000.0 / self.rate;
        if !(-FILL_MIN_MS..=FILL_MAX_MS).contains(&ms) {
            self.origin = Some((t, counted));
            self.late = false;
            return (gap, 0);
        }
        let late = ms > FILL_MIN_MS;
        let fill = if late && self.late {
            gap.round() as u64
        } else {
            0
        };
        self.late = late && fill == 0;
        (gap, fill)
    }
}

/// T-022-31 diagnostics, only with `MON_ANCHOR_LOG`: one record per driver packet.
#[derive(Clone, Copy, Debug)]
struct Packet {
    /// Capture timestamp, seconds since the first packet's.
    t: f64,
    /// Samples counted before this packet, fill included (its first sample's index).
    counted: u64,
    /// [`GapClock::packet`]'s gap and fill.
    gap: f64,
    fill: u64,
}

#[derive(Default)]
struct GapLog {
    packets: u64,
    elapsed_s: f64,
    filled: u64,
    fills: u64,
    /// Most late and most early gap (samples).
    max_gap: f64,
    min_gap: f64,
    gaps_over_1ms: u64,
}

impl GapLog {
    /// Records `p`; returns its log line only for a gap over `FILL_MIN_MS` or a fill (one line
    /// per packet, ~6500 a song, would rotate the summaries out of the log).
    fn packet(&mut self, p: Packet, rate: u32) -> Option<String> {
        let ms = p.gap * 1000.0 / f64::from(rate.max(1));
        self.packets += 1;
        self.elapsed_s = p.t;
        self.filled += p.fill;
        self.fills += u64::from(p.fill > 0);
        self.max_gap = self.max_gap.max(p.gap);
        self.min_gap = self.min_gap.min(p.gap);
        let jump = ms.abs() > FILL_MIN_MS || p.fill > 0;
        self.gaps_over_1ms += u64::from(ms.abs() > FILL_MIN_MS);
        jump.then(|| {
            format!(
                "capture packet: sample {} at {:.3} s gap {:+.1} samples ({ms:+.2} ms) filled {}",
                p.counted, p.t, p.gap, p.fill
            )
        })
    }

    fn summary(&self, rate: u32) -> String {
        let ms = |n: f64| n * 1000.0 / f64::from(rate.max(1));
        format!(
            "capture gap summary: packets={} over {:.1} s, filled {} samples ({:.2} ms) in {} fills, gap max {:+.2} ms min {:+.2} ms, gaps > 1 ms: {}",
            self.packets,
            self.elapsed_s,
            self.filled,
            ms(self.filled as f64),
            self.fills,
            ms(self.max_gap),
            ms(self.min_gap),
            self.gaps_over_1ms
        )
    }
}

/// The analysis side of the ring: blocks (index of their first sample) → frames; a jump in the
/// index is audio the driver lost, and no frame spans it.
fn analysis(
    sample_rate: u32,
    cfg: CaptureConfig,
    mut on_frame: impl FnMut(AnalysisFrame),
) -> impl FnMut(u64, &[f32]) {
    let mut analyzer = Analyzer::new(sample_rate, cfg);
    move |first, block| {
        analyzer.resume_at(first);
        analyzer.push(block, &mut on_frame)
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
        on_frame: impl FnMut(AnalysisFrame) + Send + 'static,
    ) -> Result<Capture, AudioError> {
        Self::spawn(device_id, move |sample_rate| {
            analysis(sample_rate, cfg, on_frame)
        })
    }

    /// Like [`Capture::start`], also handing each raw mono block to `on_block`
    /// (index of its first sample, as `captured_samples`; device rate) on the same
    /// analysis thread, before its frames. SPEC-018: the lyrics voice buffer.
    pub fn start_tapped(
        device_id: Option<&str>,
        cfg: CaptureConfig,
        mut on_block: impl FnMut(u64, u32, &[f32]) + Send + 'static,
        on_frame: impl FnMut(AnalysisFrame) + Send + 'static,
    ) -> Result<Capture, AudioError> {
        Self::spawn(device_id, move |sample_rate| {
            let mut analyze = analysis(sample_rate, cfg, on_frame);
            move |first: u64, block: &[f32]| {
                on_block(first, sample_rate, block);
                analyze(first, block)
            }
        })
    }

    /// Same device, ring and thread, without analysis: delivers mono blocks with
    /// the index of their first sample (same numbering as `captured_samples`). The
    /// numbering skips audio the driver lost (T-022-31): the next block starts later.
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
    /// Sample `n` here is sample `n` of `AnalysisFrame::sample_index`. Audio the
    /// driver lost (seen in its capture timestamps, T-022-31) is counted too, so the
    /// count follows real time; it is also in `dropped_samples` (missing audio).
    pub fn captured_samples(&self) -> u64 {
        self.counters.captured.load(Ordering::Acquire)
    }

    /// Samples counted in `captured_samples` that were never analysed: lost by the
    /// driver (T-022-31) or dropped by a full ring (analysis stalled > RING_SECONDS).
    /// Count them as missing audio.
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
                if let Some(line) = gaps.packet(p, sample_rate) {
                    log::info!("{line}");
                }
            }
        }
        if error.lock().map(|e| e.is_some()).unwrap_or(true) {
            break;
        }
        if !drain(&mut consumer, &mut consumed, &mut process) {
            thread::sleep(IDLE_SLEEP);
        }
    }
    drop(stream);
    if packets.is_some() {
        log::info!("{}", gaps.summary(sample_rate));
    }
}

/// Everything in the ring to `process`; false when it was empty.
fn drain(
    consumer: &mut rtrb::Consumer<f32>,
    consumed: &mut u64,
    process: &mut impl FnMut(u64, &[f32]),
) -> bool {
    let n = consumer.slots();
    if n == 0 {
        return false;
    }
    let Ok(chunk) = consumer.read_chunk(n) else {
        return false;
    };
    let (a, b) = chunk.as_slices();
    deliver(a, consumed, process);
    deliver(b, consumed, process);
    chunk.commit_all();
    true
}

/// Hands the audio runs of `block` to `process` (index of their first sample); "no audio"
/// runs only advance the numbering.
fn deliver(block: &[f32], consumed: &mut u64, process: &mut impl FnMut(u64, &[f32])) {
    for run in block.chunk_by(|a, b| a.is_nan() == b.is_nan()) {
        if !run[0].is_nan() {
            process(*consumed, run);
        }
        *consumed += run.len() as u64;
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
    let intake = Intake::new(sample_rate, producer, tx, counters);
    let stream = match supported.sample_format() {
        F::F32 => build::<f32>(&device, &config, channels, intake, on_error),
        F::I16 => build::<i16>(&device, &config, channels, intake, on_error),
        F::U16 => build::<u16>(&device, &config, channels, intake, on_error),
        F::I32 => build::<i32>(&device, &config, channels, intake, on_error),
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
    mut intake: Intake,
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
            move |data: &[T], info: &cpal::InputCallbackInfo| {
                if !boosted {
                    boosted = true;
                    boost_capture_thread();
                }
                let at = info.timestamp().capture;
                let t = at
                    .duration_since(first.get_or_insert(at))
                    .unwrap_or_default()
                    .as_secs_f64();
                intake.packet(
                    t,
                    data.chunks_exact(channels)
                        .map(|f| f.iter().map(|s| s.to_sample::<f32>()).sum::<f32>() * scale),
                );
            },
            on_error,
            None,
        )
        .map_err(device_err)
}

/// One driver packet into the ring, in the real-time callback: the T-022-31 gap fill, then the
/// mono samples, and the counters. Downmix + push only: no allocation, no lock, no DSP. Shared
/// by the cpal callback and [`analyze_packets`].
struct Intake {
    clock: GapClock,
    /// Samples counted so far (`Counters::captured`, kept here without a load).
    counted: u64,
    producer: rtrb::Producer<f32>,
    /// `MON_ANCHOR_LOG` diagnostics.
    packets: Option<rtrb::Producer<Packet>>,
    counters: Arc<Counters>,
}

impl Intake {
    fn new(
        sample_rate: u32,
        producer: rtrb::Producer<f32>,
        packets: Option<rtrb::Producer<Packet>>,
        counters: Arc<Counters>,
    ) -> Self {
        Self {
            clock: GapClock::new(sample_rate),
            counted: 0,
            producer,
            packets,
            counters,
        }
    }

    /// A packet stamped `t` s after the first, `mono` its samples.
    fn packet(&mut self, t: f64, mono: impl ExactSizeIterator<Item = f32>) {
        let (gap, fill) = self.clock.packet(t, self.counted);
        if fill > 0 {
            // Lost by the driver: "no audio" in the ring (a full ring loses the marks, as it
            // loses samples), counted and missing.
            for _ in 0..fill {
                let _ = self.producer.push(NO_AUDIO);
            }
            self.counters.dropped.fetch_add(fill, Ordering::Release);
            self.counters.captured.fetch_add(fill, Ordering::Release);
            self.counted += fill;
        }
        if let Some(tx) = &mut self.packets {
            // A full queue loses the record, never the audio.
            let _ = tx.push(Packet {
                t,
                counted: self.counted,
                gap,
                fill,
            });
        }
        let n = mono.len() as u64;
        let mut lost = 0u64;
        for x in mono {
            lost += u64::from(self.producer.push(x).is_err());
        }
        // ponytail: a dropped push also desyncs sample_index from `captured`
        // (frames after it map earlier); only if analysis stalls > RING_SECONDS.
        // Drops are counted so the session can treat them as missing audio.
        if lost > 0 {
            self.counters.dropped.fetch_add(lost, Ordering::Release);
        }
        self.counters.captured.fetch_add(n, Ordering::Release);
        self.counted += n;
    }
}

/// The capture path without a device (T-022-31, for tests of the whole chain): each packet is
/// (capture timestamp in s since the first packet, its mono samples), through the same gap
/// fill, ring and analysis as [`Capture::start`]. Returns the frames and, after each packet,
/// (`captured_samples`, `dropped_samples`).
pub fn analyze_packets<'a>(
    packets: impl IntoIterator<Item = (f64, &'a [f32])>,
    sample_rate: u32,
    cfg: &CaptureConfig,
) -> (Vec<AnalysisFrame>, Vec<(u64, u64)>) {
    let counters = Arc::new(Counters::default());
    let (producer, mut consumer) = rtrb::RingBuffer::new(sample_rate as usize * RING_SECONDS);
    let mut intake = Intake::new(sample_rate, producer, None, counters.clone());
    let mut frames = Vec::new();
    let mut process = analysis(sample_rate, *cfg, |f| frames.push(f));
    let (mut consumed, mut counts) = (0u64, Vec::new());
    for (t, block) in packets {
        intake.packet(t, block.iter().copied());
        drain(&mut consumer, &mut consumed, &mut process);
        counts.push((
            counters.captured.load(Ordering::Acquire),
            counters.dropped.load(Ordering::Acquire),
        ));
    }
    drop(process);
    (frames, counts)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Feeds 10 ms packets of 480 samples at 48 kHz: `stamp(k)` = packet k's timestamp (ms),
    /// `None` = the driver lost it. Returns the fill before each delivered packet and the
    /// final count.
    fn run(packets: u64, stamp: impl Fn(u64) -> Option<f64>) -> (Vec<(u64, u64)>, u64) {
        let mut clock = GapClock::new(48_000);
        let (mut counted, mut fills) = (0u64, Vec::new());
        for k in 0..packets {
            let Some(ms) = stamp(k) else { continue };
            let (_, fill) = clock.packet(ms / 1000.0, counted);
            if fill > 0 {
                fills.push((k, fill));
            }
            counted += fill + 480;
        }
        (fills, counted)
    }

    #[test]
    fn steady_packets_and_jitter_fill_nothing() {
        let (fills, counted) = run(500, |k| Some(k as f64 * 10.0));
        assert!(fills.is_empty() && counted == 500 * 480);
        // ±0.4 ms jitter and one timestamp 3 ms late: one packet, not a loss.
        let (fills, _) = run(500, |k| {
            Some(
                k as f64 * 10.0
                    + if k == 200 {
                        3.0
                    } else if k % 2 == 0 {
                        0.4
                    } else {
                        -0.4
                    },
            )
        });
        assert!(fills.is_empty(), "{fills:?}");
    }

    #[test]
    fn lost_packets_are_filled_and_the_count_follows_real_time() {
        // The driver loses packets 100–102 (30 ms) and 300 (10 ms).
        let (fills, counted) = run(500, |k| {
            (!(100..=102).contains(&k) && k != 300).then_some(k as f64 * 10.0)
        });
        // Confirmed on the second late packet, so filled one packet late.
        assert_eq!(fills, vec![(104, 1440), (302, 480)]);
        assert_eq!(counted, 500 * 480, "the count is real time again");
    }

    #[test]
    fn a_device_clock_ahead_removes_nothing_and_does_not_hide_a_later_loss() {
        // The device delivers 0.2% more samples than its timestamps say (−2 ms per s)…
        let fast = |k: u64| k as f64 * 10.0 * 0.998;
        let (fills, counted) = run(500, |k| Some(fast(k)));
        assert!(fills.is_empty() && counted == 500 * 480);
        // …and still loses packet 400: the 10 ms is found, not absorbed by the credit.
        let (fills, _) = run(500, |k| (k != 400).then(|| fast(k)));
        assert_eq!(fills.len(), 1, "{fills:?}");
        // Within the 1 ms of credit left since the last rebase (without it: ~8 ms by now).
        assert!((fills[0].1 as i64 - 480).abs() <= 48, "{fills:?}");
    }

    #[test]
    fn a_device_restart_is_not_filled() {
        // 2 s without packets (device restart): no fill; a later loss is still found.
        let (fills, _) = run(600, |k| match k {
            100..300 => None,
            450 => None,
            _ => Some(k as f64 * 10.0),
        });
        assert_eq!(fills, vec![(452, 480)]);
    }

    #[test]
    fn no_audio_runs_only_advance_the_numbering() {
        let mut block = vec![0.1f32; 5];
        block.extend([NO_AUDIO; 3]);
        block.extend([0.2f32; 4]);
        let (mut consumed, mut got) = (10u64, Vec::new());
        deliver(&block, &mut consumed, &mut |i, b: &[f32]| {
            got.push((i, b.len()))
        });
        assert_eq!(got, vec![(10, 5), (18, 4)]);
        assert_eq!(consumed, 22);
        deliver(&[], &mut consumed, &mut |i, b: &[f32]| {
            got.push((i, b.len()))
        });
        assert_eq!(consumed, 22);
    }

    #[test]
    fn gap_log_sums_fills() {
        let mut g = GapLog::default();
        let p = |t: f64, gap: f64, fill: u64| Packet {
            t,
            counted: 0,
            gap,
            fill,
        };
        assert_eq!(g.packet(p(0.0, 0.0, 0), 48_000), None, "no gap, no line");
        assert_eq!(
            g.packet(p(0.005, 40.0, 0), 48_000),
            None,
            "jitter under 1 ms"
        );
        assert!(g.packet(p(0.01, 1440.0, 0), 48_000).is_some());
        let line = g.packet(p(0.02, 1440.0, 1440), 48_000).unwrap_or_default();
        assert!(line.contains("(+30.00 ms) filled 1440"), "{line}");
        assert!(g.packet(p(0.03, -96.0, 0), 48_000).is_some());
        let s = g.summary(48_000);
        assert!(
            s.contains("filled 1440 samples (30.00 ms) in 1 fills")
                && s.contains("max +30.00 ms min -2.00 ms")
                && s.contains("gaps > 1 ms: 3"),
            "{s}"
        );
    }

    /// Rising 3 octaves (110 → 880 Hz) every 1.5 s: 2400 cents/s, so 10 ms early or late on
    /// the timeline reads 24 cents off.
    fn chirp(i: usize) -> (f64, f32) {
        let t = (i as f64 / 48_000.0) % 1.5;
        let hz = 110.0 * 2f64.powf(2.0 * t);
        let phase = 110.0 * (2f64.powf(2.0 * t) - 1.0) / (2.0 * std::f64::consts::LN_2);
        let cycles =
            (i as f64 / 48_000.0 / 1.5).floor() * 110.0 * 63.0 / (2.0 * std::f64::consts::LN_2);
        (
            hz,
            (0.3 * (std::f64::consts::TAU * (phase + cycles)).sin()) as f32,
        )
    }

    #[test]
    fn packets_without_loss_analyse_like_the_buffer() {
        let x: Vec<f32> = (0..96_000).map(|i| chirp(i).1).collect();
        let cfg = CaptureConfig::default();
        let packets = x.chunks(480).enumerate().map(|(k, b)| (k as f64 * 0.01, b));
        let (frames, counts) = analyze_packets(packets, 48_000, &cfg);
        assert_eq!(frames, crate::analyze_buffer(&x, 48_000, &cfg));
        assert_eq!(counts.last(), Some(&(96_000, 0)));
    }

    #[test]
    fn lost_packets_keep_frames_on_real_time() {
        // 6 s of 10 ms packets, every 20th lost by the driver (5%).
        let n = 6 * 48_000;
        let x: Vec<(f64, f32)> = (0..n).map(chirp).collect();
        let mono: Vec<f32> = x.iter().map(|s| s.1).collect();
        let cfg = CaptureConfig::default();
        let half = crate::window_len(48_000) / 2;
        // Median signed error (cents) of the frames against the chirp at their own time; YIN
        // reads a fast chirp with a steady bias, so it is compared with the run without loss.
        let bias = |frames: &[AnalysisFrame]| {
            let mut e: Vec<f64> = frames
                .iter()
                .filter_map(|f| {
                    let truth = x[f.sample_index as usize + half].0;
                    f.f0_hz.map(|hz| 1200.0 * (f64::from(hz) / truth).log2())
                })
                .filter(|e| e.abs() < 600.0) // not the reset of the chirp
                .collect();
            e.sort_by(f64::total_cmp);
            (e[e.len() / 2], e.len())
        };
        let all = mono
            .chunks(480)
            .enumerate()
            .map(|(k, b)| (k as f64 * 0.01, b));
        let (clean, _) = analyze_packets(all, 48_000, &cfg);
        let lossy = mono
            .chunks(480)
            .enumerate()
            .filter(|(k, _)| k % 20 != 10)
            .map(|(k, b)| (k as f64 * 0.01, b));
        let (frames, counts) = analyze_packets(lossy, 48_000, &cfg);
        let ((want, _), (got, voiced)) = (bias(&clean), bias(&frames));
        assert!(voiced > 400, "{voiced} frames with pitch");
        assert!(
            (got - want).abs() < 2.0,
            "frames off real time: {got:+.1} c vs {want:+.1} c without loss"
        );
        let (captured, dropped) = *counts.last().unwrap();
        assert_eq!(captured, n as u64, "the count follows real time");
        assert_eq!(dropped, 30 * 480, "the 30 lost packets are missing audio");
    }

    /// The default microphone for 5 s, gap logging on (as with `MON_ANCHOR_LOG`).
    #[test]
    #[ignore = "real microphone: cargo test -p audio-engine --lib capture -- --ignored --nocapture"]
    fn default_microphone_gap() {
        let counters = Arc::new(Counters::default());
        let (stream, mut consumer, rate, rx) =
            open(None, Arc::default(), counters.clone(), true).expect("default microphone");
        stream.play().expect("play");
        let (end, mut marks) = (std::time::Instant::now() + Duration::from_secs(5), 0u64);
        while std::time::Instant::now() < end {
            while let Ok(x) = consumer.pop() {
                marks += u64::from(x.is_nan());
            }
            thread::sleep(IDLE_SLEEP);
        }
        drop(stream);
        while let Ok(x) = consumer.pop() {
            marks += u64::from(x.is_nan());
        }
        let mut g = GapLog::default();
        let mut rx = rx.expect("gap queue");
        while let Ok(p) = rx.pop() {
            if let Some(line) = g.packet(p, rate) {
                println!("{line}");
            }
        }
        println!("{}", g.summary(rate));
        let (captured, dropped) = (
            counters.captured.load(Ordering::Acquire),
            counters.dropped.load(Ordering::Acquire),
        );
        println!("rate {rate} Hz, counted {captured} samples, {dropped} never analysed");
        assert!(g.packets > 0 && g.elapsed_s > 4.0);
        assert_eq!(dropped, g.filled, "the ring never filled up in 5 s");
        assert_eq!(
            marks, g.filled,
            "every filled sample reached the ring as no audio"
        );
        // The count follows the timestamps: what is left is < 1 ms (jitter) or a restart.
        let left_ms = (g.elapsed_s * f64::from(rate) - captured as f64) * 1000.0 / f64::from(rate);
        println!("count vs timestamps at the end: {left_ms:+.2} ms (last packet's length aside)");
    }
}
