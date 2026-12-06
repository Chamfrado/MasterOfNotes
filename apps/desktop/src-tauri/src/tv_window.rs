//! TV screen (SPEC-021, ADR-0008): a second window `tv` (`tv.html`), fullscreen on the first
//! monitor that is not the primary one. The TV window owns the run; the main window stays a
//! remote control with the keyboard.

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder};

use crate::error::{AppError, AppResult};

pub const LABEL: &str = "tv";

/// Serializes `open_tv_window` (QA Q13): two quick calls would both miss the window and the
/// second `build` would fail. The body never awaits, so a std lock is enough.
static OPENING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Index of the first monitor whose top-left corner is not the primary's (Windows puts the
/// primary at the origin; `primary` = its position when known). None = only one screen.
fn pick_tv_monitor(
    monitors: &[PhysicalPosition<i32>],
    primary: Option<PhysicalPosition<i32>>,
) -> Option<usize> {
    let primary = primary.unwrap_or(PhysicalPosition::new(0, 0));
    monitors.iter().position(|&m| m != primary)
}

/// Gives the keyboard back to the notebook: a fullscreen window is always activated by the
/// window system (to sit above the taskbar), whatever `focused(false)` asked.
fn refocus_main(app: &AppHandle) {
    if let Some(main) = app.get_webview_window("main")
        && let Err(e) = main.set_focus()
    {
        log::warn!("tv window: main window focus: {e}");
    }
}

/// Settings the TV page may write (the Stage: video volume, feedback overlay). The rest stays
/// the notebook's, even though `update_settings` is allowed for the TV window (Law 09).
const TV_SETTINGS: &[&str] = &["videoVolume", "feedbackOverlay"];

pub fn check_tv_settings(patch: &serde_json::Map<String, serde_json::Value>) -> AppResult<()> {
    match patch.keys().find(|k| !TV_SETTINGS.contains(&k.as_str())) {
        Some(k) => Err(AppError::invalid_input(format!(
            "A tela da TV não pode alterar o ajuste {k}."
        ))),
        None => Ok(()),
    }
}

fn window_err(e: tauri::Error) -> AppError {
    log::error!("tv window: {e}");
    AppError::new(
        "tv_window_failed",
        "Não foi possível abrir a tela da TV. Tente de novo.",
    )
}

/// Async on purpose: creating a window from a sync command deadlocks on Windows.
#[tauri::command]
pub async fn open_tv_window(app: AppHandle) -> AppResult<()> {
    let _opening = OPENING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(tv) = app.get_webview_window(LABEL) {
        tv.unminimize().map_err(window_err)?;
        tv.show().map_err(window_err)?;
        tv.set_focus().map_err(window_err)?; // raise it on the TV...
        refocus_main(&app); // ...and keep the keyboard on the notebook
        return Ok(());
    }
    let monitors = app.available_monitors().map_err(window_err)?;
    let primary = app.primary_monitor().map_err(window_err)?;
    let positions: Vec<_> = monitors.iter().map(|m| *m.position()).collect();
    let Some(i) = pick_tv_monitor(&positions, primary.map(|p| *p.position())) else {
        return Err(AppError::new(
            "single_monitor",
            "Conecte a TV como tela estendida (Windows + P → Estender).",
        ));
    };
    log::info!(
        "tv window on monitor {:?} at {:?} ({:?})",
        monitors[i].name(),
        positions[i],
        monitors[i].size()
    );
    // Hidden until it sits on the TV: moved in physical pixels (exact across DPI scales),
    // then fullscreen on the monitor it is on.
    let tv = WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::App("tv.html".into()))
        .title("Master Of Notes — TV")
        .visible(false)
        .focused(false)
        .build()
        .map_err(window_err)?;
    let placed = tv
        .set_position(positions[i])
        .and_then(|()| tv.set_fullscreen(true))
        .and_then(|()| tv.show());
    if let Err(e) = placed {
        // A hidden window left behind would make the next "open" just show it, off the TV.
        if let Err(d) = tv.destroy() {
            log::warn!("tv window: destroy after a failed open: {d}");
        }
        return Err(window_err(e));
    }
    refocus_main(&app);
    Ok(())
}

#[tauri::command]
pub async fn close_tv_window(app: AppHandle) -> AppResult<()> {
    if let Some(tv) = app.get_webview_window(LABEL) {
        tv.close().map_err(window_err)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn tv_window_open(app: AppHandle) -> bool {
    app.get_webview_window(LABEL).is_some()
}

/// R2 lifecycle, from `on_window_event`: closing the main window closes the TV; the TV gone
/// for any reason aborts its own run in progress (nothing saved; a run of the main window
/// is left alone, QA Q2) and emits `tv://closed`.
pub fn on_window_event(window: &tauri::Window, event: &tauri::WindowEvent) {
    if !matches!(event, tauri::WindowEvent::Destroyed) {
        return;
    }
    let app = window.app_handle().clone();
    match window.label() {
        "main" => {
            if let Some(tv) = app.get_webview_window(LABEL)
                && let Err(e) = tv.destroy()
            {
                log::warn!("tv window: close with main: {e}");
            }
        }
        LABEL => {
            tauri::async_runtime::spawn(async move {
                if let Err(e) = crate::live::abort_owned_by(app.clone(), LABEL.to_owned()).await {
                    log::warn!("tv window closed: abort: {e}");
                }
                if let Err(e) = app.emit("tv://closed", ()) {
                    log::warn!("emit tv://closed: {e}");
                }
            });
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: i32, y: i32) -> PhysicalPosition<i32> {
        PhysicalPosition::new(x, y)
    }

    #[test]
    fn the_tv_writes_only_its_own_settings() {
        let patch = |v: serde_json::Value| v.as_object().cloned().unwrap();
        let ok = |v| check_tv_settings(&patch(v)).is_ok();
        assert!(ok(serde_json::json!({"videoVolume": 0.5})));
        assert!(ok(serde_json::json!({"feedbackOverlay": false})));
        assert!(!ok(serde_json::json!({"lyricsOnline": false})));
        assert!(!ok(
            serde_json::json!({"videoVolume": 0.5, "micDeviceId": "x"})
        ));
    }

    #[test]
    fn tv_goes_on_the_first_screen_that_is_not_the_primary() {
        // One screen: nothing to open on.
        assert_eq!(pick_tv_monitor(&[at(0, 0)], Some(at(0, 0))), None);
        assert_eq!(pick_tv_monitor(&[], None), None);
        // TV left of the notebook (as on the owner's desk: x = −1920), listed first or second.
        assert_eq!(
            pick_tv_monitor(&[at(0, 0), at(-1920, 0)], Some(at(0, 0))),
            Some(1)
        );
        assert_eq!(
            pick_tv_monitor(&[at(-1920, 0), at(0, 0)], Some(at(0, 0))),
            Some(0)
        );
        // Three screens: the first non-primary one.
        assert_eq!(
            pick_tv_monitor(&[at(0, 0), at(2560, 0), at(-1920, 0)], Some(at(0, 0))),
            Some(1)
        );
        // Primary unknown: the origin is the primary on Windows.
        assert_eq!(pick_tv_monitor(&[at(0, 0), at(1920, 0)], None), Some(1));
    }
}
