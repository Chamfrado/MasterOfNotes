mod analysis;
mod commands;
mod db;
mod error;
mod guide;
mod jobs;
mod lan;
mod library;
mod live;
mod lyrics;
mod mic;
mod performance;
mod prepare;
mod queue;
mod reference;
mod sessions;
mod settings;
mod speech_model;
mod tools;
mod tv_window;
mod youtube;

use tauri::Manager;

/// The updater only runs with a real signing key in the config (SPEC-009 R3). Without one the
/// app keeps working offline and the UI's update check fails with "plugin not found" (R7).
fn updater_pubkey<R: tauri::Runtime>(context: &tauri::Context<R>) -> Option<&str> {
    context
        .config()
        .plugins
        .0
        .get("updater")?
        .get("pubkey")?
        .as_str()
        .filter(|k| !k.trim().is_empty())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let context = tauri::generate_context!();
    // SPEC-012: ONNX Runtime ships as a resource (release builds only). Without it the
    // `song-analysis` crate falls back to the exe folder and reports a clear error.
    if std::env::var_os("ORT_DYLIB_PATH").is_none()
        && let Ok(dir) =
            tauri::utils::platform::resource_dir(context.package_info(), &tauri::Env::default())
        && dir.join("onnxruntime.dll").is_file()
    {
        // SAFETY: first thing in `run`, before Tauri or any plugin spawns a thread.
        unsafe { std::env::set_var("ORT_DYLIB_PATH", dir.join("onnxruntime.dll")) };
    }
    let updater = updater_pubkey(&context).is_some();
    let mut builder = tauri::Builder::default()
        .plugin(
            // The plugin's default (40 KB, KeepOne) deletes the whole log at each rotation:
            // a night's history was gone in minutes. Now at most 1 MB + 3 rotated files.
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .max_file_size(1_000_000)
                .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepSome(3))
                .build(),
        )
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init());
    if updater {
        builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    }
    builder
        .setup(move |app| {
            if !updater {
                log::warn!("updater desativado: sem chave pública na configuração");
            }
            let db = app
                .path()
                .app_data_dir()
                .map_err(error::data_dir_err)
                .and_then(|dir| {
                    std::fs::create_dir_all(&dir)?;
                    db::open(&dir.join("masterofnotes.db"))
                });
            if let Err(e) = &db {
                log::error!("database unavailable: {e}");
            }
            app.manage(commands::AppState::new(db));
            app.manage(mic::MicMonitor::default());
            app.manage(live::LiveState::default());
            app.manage(analysis::AnalysisState::default());
            app.manage(lan::LanState::default());
            app.manage(jobs::JobSignal::default());
            settings::emit_changes(app.handle());
            commands::restore_library(app.handle());
            jobs::start_worker(app.handle());
            Ok(())
        })
        .on_window_event(tv_window::on_window_event)
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::update_settings,
            commands::set_library_folder,
            commands::rescan_library,
            commands::list_songs,
            commands::update_song,
            mic::list_input_devices,
            mic::start_mic_monitor,
            mic::stop_mic_monitor,
            mic::calibrate_noise,
            reference::get_reference,
            reference::list_midi_tracks,
            reference::import_reference,
            reference::set_reference_offset,
            reference::set_reference_status,
            sessions::cmd::list_participants,
            sessions::cmd::create_participant,
            sessions::cmd::create_session,
            sessions::cmd::get_session,
            sessions::cmd::list_sessions,
            sessions::cmd::set_round_status,
            sessions::cmd::complete_session,
            sessions::cmd::get_leaderboard,
            sessions::cmd::list_performances,
            queue::cmd::get_queue,
            queue::cmd::add_to_queue,
            queue::cmd::remove_queue_item,
            queue::cmd::move_queue_item,
            queue::cmd::skip_queue_item,
            queue::cmd::start_queue_item,
            queue::cmd::end_queue,
            lan::cmd::get_lan_status,
            lan::cmd::start_lan_server,
            lan::cmd::stop_lan_server,
            lan::cmd::regenerate_lan_code,
            live::start_performance,
            live::sync_performance,
            live::finish_performance,
            live::abort_performance,
            analysis::list_known_separation_models,
            analysis::install_separation_model,
            analysis::remove_separation_model,
            analysis::upload_song_audio,
            analysis::generate_reference,
            analysis::cancel_generate_reference,
            analysis::auto_align_reference,
            analysis::generate_lyrics,
            guide::get_guide_vocal,
            guide::prepare_guide_vocal,
            guide::delete_guide_vocal,
            guide::get_guide_vocal_usage,
            guide::delete_all_guide_vocals,
            tv_window::open_tv_window,
            tv_window::close_tv_window,
            tv_window::tv_window_open,
            tools::get_tools_status,
            tools::install_tools,
            tools::update_yt_dlp,
            tools::remove_tools,
            speech_model::get_speech_model_status,
            speech_model::install_speech_model,
            speech_model::remove_speech_model,
            lyrics::cmd::get_lyrics,
            lyrics::cmd::find_lyrics,
            lyrics::cmd::fetch_captions,
            lyrics::cmd::save_lyrics,
            lyrics::cmd::shift_lyrics,
            lyrics::cmd::set_active_lyrics,
            lyrics::cmd::validate_lyrics,
            youtube::search_youtube,
            jobs::cmd::add_youtube_song,
            jobs::cmd::list_song_jobs,
            jobs::cmd::suggest_original_clips,
            jobs::cmd::choose_original_clip,
            jobs::cmd::retry_song_job,
        ])
        .run(context)
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updater_needs_a_real_key() {
        let mut ctx: tauri::Context<tauri::test::MockRuntime> =
            tauri::test::mock_context(tauri::test::noop_assets());
        assert_eq!(updater_pubkey(&ctx), None, "no updater section");
        let plugins = &mut ctx.config_mut().plugins.0;
        plugins.insert("updater".into(), serde_json::json!({"pubkey": "  "}));
        assert_eq!(updater_pubkey(&ctx), None, "blank key");
        let plugins = &mut ctx.config_mut().plugins.0;
        plugins.insert(
            "updater".into(),
            serde_json::json!({"pubkey": "dW50cnVzdGVk"}),
        );
        assert_eq!(updater_pubkey(&ctx), Some("dW50cnVzdGVk"));
    }
}
