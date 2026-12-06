//! Microphone commands (SPEC-004, T-004-04): device list, live meter, noise calibration.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use audio_engine::{AnalysisFrame, Capture, CaptureConfig, InputDevice, NoiseCalibration};
use serde_json::json;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};

use crate::commands::{AppState, blocking};
use crate::error::{AppError, AppResult};
use crate::library::lock;
use crate::live::spawn_error_watch;
use crate::performance::MicFrame;
use crate::settings;

/// The running meter, if any (generation, capture). Drop = stop capturing.
#[derive(Default)]
pub struct MicMonitor {
    capture: Mutex<Option<(u64, Capture)>>,
    generation: AtomicU64,
}

impl MicMonitor {
    fn slot(&self) -> MutexGuard<'_, Option<(u64, Capture)>> {
        lock(&self.capture)
    }

    /// Stops the meter (also used before a performance takes the microphone).
    pub fn stop(&self) {
        self.slot().take();
    }
}

/// Frames arrive every 10 ms; the meter gets every 3rd (~33 Hz), with clipping
/// OR-ed over the skipped frames so short clips are not hidden.
const METER_EVERY: u32 = 3;

/// MSG-02/30: the device text (cpal, in English) goes to the log; the user gets what to do.
pub fn audio_err(e: audio_engine::AudioError) -> AppError {
    log::error!("audio: {e}");
    let audio_engine::AudioError::Device(detail) = &e;
    // ponytail: matches the text of audio-engine's capture.rs; a variant there if it grows.
    let message = if detail == "microfone não encontrado" {
        "O microfone escolhido não foi encontrado. Conecte-o ou escolha outro na tela Microfone."
    } else {
        "O microfone parou de responder. Confira o cabo e se o Windows libera o microfone para apps (Configurações → Privacidade → Microfone)."
    };
    AppError::new("audio_device", message)
}

fn capture_config(app: &AppHandle) -> AppResult<CaptureConfig> {
    Ok(settings::load(&lock(app.state::<AppState>().db()?))?.capture_config())
}

#[tauri::command]
pub async fn list_input_devices() -> AppResult<Vec<InputDevice>> {
    blocking(|| audio_engine::list_input_devices().map_err(audio_err)).await
}

#[tauri::command]
pub async fn start_mic_monitor(
    app: AppHandle,
    device_id: Option<String>,
    on_frame: Channel<MicFrame>,
) -> AppResult<()> {
    blocking(move || {
        let monitor = app.state::<MicMonitor>();
        monitor.stop();
        let cfg = capture_config(&app)?;
        let mut n = 0u32;
        let mut clipped = false;
        let capture = Capture::start(device_id.as_deref(), cfg, move |f| {
            n += 1;
            clipped |= f.clipped;
            if n.is_multiple_of(METER_EVERY) {
                let mut frame = MicFrame::from(&f);
                frame.clipped = clipped;
                clipped = false;
                // The UI may have gone away; the meter keeps running until stop.
                let _ = on_frame.send(frame);
            }
        })
        .map_err(audio_err)?;
        let generation = monitor.generation.fetch_add(1, Ordering::Relaxed) + 1;
        *monitor.slot() = Some((generation, capture));
        // Device failure (e.g. unplugged) → stop the meter and emit `audio://error`.
        spawn_error_watch(app.clone(), move |app| {
            let monitor = app.state::<MicMonitor>();
            let mut slot = monitor.slot();
            let (_, capture) = slot.as_ref().filter(|(g, _)| *g == generation)?;
            let err = audio_err(capture.take_error()?);
            slot.take();
            Some(Some(err))
        });
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn stop_mic_monitor(app: AppHandle) -> AppResult<()> {
    // Dropping the capture joins the audio thread: keep it off the async workers.
    blocking(move || {
        app.state::<MicMonitor>().stop();
        Ok(())
    })
    .await
}

/// Records `seconds` of room noise (user silent) and saves `noiseFloorDbfs`.
#[tauri::command]
pub async fn calibrate_noise(
    app: AppHandle,
    device_id: Option<String>,
    seconds: f64,
) -> AppResult<NoiseCalibration> {
    if !(1.0..=10.0).contains(&seconds) {
        return Err(AppError::invalid_input(
            "A calibração deve durar entre 1 e 10 segundos.",
        ));
    }
    blocking(move || {
        let frames = Arc::new(Mutex::new(Vec::<AnalysisFrame>::new()));
        let sink = frames.clone();
        let capture = Capture::start(
            device_id.as_deref(),
            CaptureConfig::default(),
            move |f| {
                if let Ok(mut v) = sink.lock() {
                    v.push(f);
                }
            },
        )
        .map_err(audio_err)?;
        std::thread::sleep(Duration::from_secs_f64(seconds));
        let device_error = capture.take_error();
        drop(capture);
        if let Some(e) = device_error {
            return Err(audio_err(e));
        }
        let frames = std::mem::take(&mut *lock(&frames));
        if frames.is_empty() {
            return Err(AppError::new(
                "audio_device",
                "O microfone não enviou áudio durante a calibração. Verifique a conexão e tente de novo.",
            ));
        }
        let result = audio_engine::calibrate_noise(&frames);
        let state = app.state::<AppState>();
        settings::write(
            &mut lock(state.db()?),
            json!({ "noiseFloorDbfs": result.noise_floor_dbfs })
                .as_object()
                .cloned()
                .unwrap_or_default(),
        )?;
        Ok(result)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn microphone_errors_say_what_to_do() {
        let err = |d: &str| audio_err(audio_engine::AudioError::Device(d.into())).message;
        assert!(
            err("microfone não encontrado").starts_with("O microfone escolhido não foi encontrado")
        );
        let other = err("The requested device is no longer available");
        assert!(other.starts_with("O microfone parou de responder") && !other.contains("device"));
    }
}
