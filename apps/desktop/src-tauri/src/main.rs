#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod catalog;
mod commands;
mod core;
mod store;
mod system_meter;

use commands::Shared;
use std::sync::Mutex;
use tauri::{
    Emitter, Manager, WebviewEvent, WindowEvent,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::Builder::new().arg("--tray").build())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state != ShortcutState::Pressed {
                        return;
                    }
                    let app = app.clone();
                    let shortcut = *shortcut;
                    tauri::async_runtime::spawn_blocking(move || {
                        let state = app.state::<Shared>();
                        let Ok(mut studio) = commands::lock(&state) else {
                            return;
                        };
                        let matches =
                            |value: &str| commands::parse_shortcut(value).ok() == Some(shortcut);
                        let result = if studio
                            .profile
                            .settings
                            .stop_hotkey
                            .as_deref()
                            .is_some_and(matches)
                        {
                            studio.engine.stop_all()
                        } else {
                            let sound = studio
                                .profile
                                .sounds
                                .iter()
                                .find(|s| s.hotkey.as_deref().is_some_and(matches))
                                .map(|s| s.id.clone());
                            sound.map_or(Ok(()), |id| studio.play(&id))
                        };
                        if let Err(error) = result {
                            let _ = app.emit("studio-error", error);
                        }
                    });
                })
                .build(),
        )
        .setup(|app| {
            let resource_dir = app.path().resource_dir()?;
            let exe = std::env::current_exe()?;
            let binary_dir = exe.parent().ok_or("Executable directory is missing.")?;
            let portable = binary_dir.join(".portable").is_file();
            let root = if portable {
                binary_dir.join("data")
            } else {
                app.path().app_local_data_dir()?
            };
            let runtime = [
                binary_dir.join("runtime/cuda/onnxruntime.dll"),
                resource_dir.join("runtime/cuda/onnxruntime.dll"),
                binary_dir.join("runtime/onnxruntime.dll"),
                resource_dir.join("runtime/onnxruntime.dll"),
            ]
            .into_iter()
            .find(|path| path.is_file())
            .unwrap_or_else(|| resource_dir.join("runtime/onnxruntime.dll"));
            let mut studio = core::Studio::new(root, runtime, portable)?;
            studio.seed()?;
            for key in studio
                .profile
                .sounds
                .iter()
                .filter_map(|s| s.hotkey.as_deref())
                .chain(studio.profile.settings.stop_hotkey.as_deref())
            {
                let result = commands::parse_shortcut(key).and_then(|shortcut| {
                    app.global_shortcut()
                        .register(shortcut)
                        .map_err(|e| e.to_string())
                });
                if let Err(error) = result {
                    studio.warning = Some(format!("Global shortcut {key}: {error}"));
                }
            }
            let tray_enabled = studio.profile.settings.tray;
            app.manage(Mutex::new(studio));
            let handle = app.handle();
            let show = MenuItem::with_id(handle, "open", "OpenVoiceFX", true, None::<&str>)?;
            let stop = MenuItem::with_id(handle, "stop", "Stop audio", true, None::<&str>)?;
            let quit = MenuItem::with_id(handle, "quit", "Exit / Beenden", true, None::<&str>)?;
            let menu = Menu::with_items(handle, &[&show, &stop, &quit])?;
            let mut builder = TrayIconBuilder::with_id("studio")
                .menu(&menu)
                .tooltip("OpenVoiceFX")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "open" => show_main(app),
                    "stop" => {
                        let app = app.clone();
                        tauri::async_runtime::spawn_blocking(move || {
                            let state = app.state::<Shared>();
                            if let Ok(mut studio) = commands::lock(&state) {
                                studio.stop();
                            }
                        });
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if matches!(
                        event,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    ) {
                        show_main(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                builder = builder.icon(icon.clone());
            }
            builder.build(app)?;
            if tray_enabled
                && std::env::args().any(|arg| arg == "--tray")
                && let Some(window) = app.get_webview_window("main")
            {
                window.hide()?;
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
            }
            if let WindowEvent::CloseRequested { api, .. } = event
                && window
                    .try_state::<Shared>()
                    .and_then(|state| {
                        state
                            .try_lock()
                            .ok()
                            .map(|studio| studio.profile.settings.tray)
                    })
                    .unwrap_or(false)
            {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .on_webview_event(|view, event| {
            if view.label() != "main" {
                return;
            }
            if let WebviewEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) = event {
                let paths = paths.clone();
                let app = view.app_handle().clone();
                tauri::async_runtime::spawn_blocking(move || {
                    let state = app.state::<Shared>();
                    let mut errors = Vec::new();
                    for path in paths {
                        if let Err(error) = commands::lock(&state)
                            .and_then(|mut studio| commands::import_dropped(path, &mut studio))
                        {
                            errors.push(error);
                        }
                    }
                    commands::changed(&app);
                    if !errors.is_empty() {
                        let _ = app.emit("studio-error", errors.join("\n"));
                    }
                });
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::boot,
            commands::devices,
            commands::live,
            commands::start_audio,
            commands::stop_audio,
            commands::audio_control,
            commands::save_settings,
            commands::set_autostart,
            commands::show_overlay,
            commands::select_voice,
            commands::toggle_favorite,
            commands::voice_preview,
            commands::draft_voice,
            commands::save_voice,
            commands::remove_voice,
            commands::import_voice,
            commands::export_voice,
            commands::import_sounds,
            commands::edit_sound,
            commands::remove_sound,
            commands::play_sound,
            commands::stop_sound,
            commands::stop_sounds,
            commands::sound_wave,
            commands::record_begin,
            commands::record_cancel,
            commands::record_save,
            commands::import_board,
            commands::export_board,
            commands::set_stop_hotkey,
            commands::ai_enable,
            commands::import_model,
            commands::community_catalog,
            commands::install_voice,
            commands::install_board,
            commands::cable_tone
        ])
        .run(tauri::generate_context!())
        .expect("OpenVoiceFX failed to start.");
}

fn show_main(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}
