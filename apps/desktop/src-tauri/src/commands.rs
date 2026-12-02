use crate::{
    catalog::{self, Catalog},
    core::{Boot, LiveStatus, Studio},
    store::{self, AiEntry, AiSettings, Settings},
};
use audio_effects::{Effect, Preset};
use serde::Serialize;
use soundboard::Sound;
use std::{
    path::PathBuf,
    sync::{Mutex, MutexGuard},
};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_dialog::{DialogExt, FilePath};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

pub type Shared = Mutex<Studio>;

pub fn lock<'a>(state: &'a Shared) -> Result<MutexGuard<'a, Studio>, String> {
    state
        .lock()
        .map_err(|_| "The studio is unavailable. Restart OpenVoiceFX.".into())
}

pub fn changed(app: &AppHandle) {
    let _ = app.emit("studio-changed", ());
}

#[tauri::command]
pub async fn boot(state: State<'_, Shared>) -> Result<Boot, String> {
    Ok(lock(&state)?.boot())
}

#[tauri::command]
pub async fn devices() -> Result<audio_routing::Devices, String> {
    audio_routing::list_devices()
}

#[tauri::command]
pub async fn live(state: State<'_, Shared>) -> Result<LiveStatus, String> {
    Ok(lock(&state)?.live())
}

#[tauri::command]
pub async fn start_audio(state: State<'_, Shared>) -> Result<(), String> {
    lock(&state)?.start(true)
}

#[tauri::command]
pub async fn stop_audio(state: State<'_, Shared>) -> Result<(), String> {
    lock(&state)?.stop();
    Ok(())
}

#[tauri::command]
pub async fn audio_control(
    app: AppHandle,
    state: State<'_, Shared>,
    kind: String,
    value: bool,
) -> Result<(), String> {
    lock(&state)?.control(&kind, value)?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub async fn save_settings(
    app: AppHandle,
    state: State<'_, Shared>,
    settings: Settings,
) -> Result<Boot, String> {
    let mut studio = lock(&state)?;
    studio.apply_settings(settings)?;
    let snapshot = studio.boot();
    drop(studio);
    changed(&app);
    Ok(snapshot)
}

#[tauri::command]
pub async fn set_autostart(
    app: AppHandle,
    state: State<'_, Shared>,
    enabled: bool,
) -> Result<Boot, String> {
    let manager = app.autolaunch();
    let mut studio = lock(&state)?;
    let apply = |on| {
        if on {
            manager.enable()
        } else {
            manager.disable()
        }
    };
    let old = studio.profile.settings.autostart;
    apply(enabled).map_err(|e| e.to_string())?;
    if let Err(error) = studio.change(|p| p.settings.autostart = enabled) {
        let _ = apply(old);
        return Err(error);
    }
    Ok(studio.boot())
}

#[tauri::command]
pub async fn show_overlay(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("overlay") {
        window.show().map_err(|e| e.to_string())?;
        return window.set_focus().map_err(|e| e.to_string());
    }
    WebviewWindowBuilder::new(
        &app,
        "overlay",
        WebviewUrl::App("index.html#overlay".into()),
    )
    .title("OpenVoiceFX Mini")
    .inner_size(424., 166.)
    .min_inner_size(424., 166.)
    .decorations(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(false)
    .build()
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn select_voice(
    app: AppHandle,
    state: State<'_, Shared>,
    id: String,
) -> Result<Boot, String> {
    let mut studio = lock(&state)?;
    studio.select(&id)?;
    let data = studio.boot();
    drop(studio);
    changed(&app);
    Ok(data)
}

#[tauri::command]
pub async fn toggle_favorite(state: State<'_, Shared>, id: String) -> Result<Boot, String> {
    let mut studio = lock(&state)?;
    studio.favorite(&id)?;
    Ok(studio.boot())
}

#[tauri::command]
pub async fn voice_preview(state: State<'_, Shared>, effects: Vec<Effect>) -> Result<(), String> {
    lock(&state)?.preview_voice(&effects)
}

#[tauri::command]
pub async fn draft_voice(
    state: State<'_, Shared>,
    effects: Option<Vec<Effect>>,
) -> Result<(), String> {
    lock(&state)?.draft(effects)
}

#[tauri::command]
pub async fn save_voice(
    state: State<'_, Shared>,
    preset: Preset,
    replace: Option<String>,
) -> Result<Preset, String> {
    lock(&state)?.save_voice(preset, replace)
}

#[tauri::command]
pub async fn remove_voice(state: State<'_, Shared>, id: String) -> Result<Boot, String> {
    let mut studio = lock(&state)?;
    studio.remove_voice(&id)?;
    Ok(studio.boot())
}

fn selected(path: Option<FilePath>) -> Result<Option<PathBuf>, String> {
    path.map(|file| file.into_path().map_err(|error| error.to_string()))
        .transpose()
}

#[tauri::command]
pub async fn import_voice(
    app: AppHandle,
    state: State<'_, Shared>,
) -> Result<Option<Preset>, String> {
    let Some(path) = selected(
        app.dialog()
            .file()
            .add_filter("OpenVoiceFX voice", &["ovfxvoice", "json"])
            .blocking_pick_file(),
    )?
    else {
        return Ok(None);
    };
    let preset = store::read_json(&path, 512 * 1024)?;
    lock(&state)?.save_voice(preset, None).map(Some)
}

#[tauri::command]
pub async fn export_voice(app: AppHandle, preset: Preset) -> Result<bool, String> {
    preset.validate()?;
    let Some(path) = selected(
        app.dialog()
            .file()
            .add_filter("OpenVoiceFX voice", &["ovfxvoice"])
            .set_file_name(format!("{}.ovfxvoice", preset.id))
            .blocking_save_file(),
    )?
    else {
        return Ok(false);
    };
    store::save_json(&path, &preset)?;
    Ok(true)
}

#[tauri::command]
pub async fn import_sounds(app: AppHandle, state: State<'_, Shared>) -> Result<Boot, String> {
    let Some(files) = app
        .dialog()
        .file()
        .add_filter("Audio", &["wav", "mp3", "ogg", "flac"])
        .blocking_pick_files()
    else {
        return Ok(lock(&state)?.boot());
    };
    let mut errors = Vec::new();
    for file in files {
        if let Err(error) = file
            .into_path()
            .map_err(|e| e.to_string())
            .and_then(|path| lock(&state)?.add_audio(&path).map(|_| ()))
        {
            errors.push(error);
        }
    }
    changed(&app);
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    Ok(lock(&state)?.boot())
}

#[tauri::command]
pub async fn edit_sound(
    app: AppHandle,
    state: State<'_, Shared>,
    mut sound: Sound,
) -> Result<Boot, String> {
    let mut studio = lock(&state)?;
    let old = studio.get_sound(&sound.id)?;
    sound.hotkey = sound
        .hotkey
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    change_hotkey(&app, old.hotkey.as_deref(), sound.hotkey.as_deref())?;
    if let Err(error) = studio.edit_sound(sound.clone()) {
        let _ = change_hotkey(&app, sound.hotkey.as_deref(), old.hotkey.as_deref());
        return Err(error);
    }
    Ok(studio.boot())
}

#[tauri::command]
pub async fn remove_sound(
    app: AppHandle,
    state: State<'_, Shared>,
    id: String,
) -> Result<Boot, String> {
    let mut studio = lock(&state)?;
    let old = studio.get_sound(&id)?;
    studio.remove_sound(&id)?;
    if let Some(hotkey) = old.hotkey.as_deref() {
        let _ = change_hotkey(&app, Some(hotkey), None);
    }
    Ok(studio.boot())
}

#[tauri::command]
pub async fn play_sound(state: State<'_, Shared>, id: String) -> Result<(), String> {
    lock(&state)?.play(&id)
}

#[tauri::command]
pub async fn stop_sound(state: State<'_, Shared>, id: String) -> Result<(), String> {
    lock(&state)?.engine.stop_sound(id)
}

#[tauri::command]
pub async fn stop_sounds(state: State<'_, Shared>) -> Result<(), String> {
    lock(&state)?.engine.stop_all()
}

#[tauri::command]
pub async fn sound_wave(state: State<'_, Shared>, id: String) -> Result<Vec<f32>, String> {
    lock(&state)?.sound_wave(&id)
}

#[tauri::command]
pub async fn record_begin(state: State<'_, Shared>) -> Result<(), String> {
    let mut studio = lock(&state)?;
    studio.start(true)?;
    studio.engine.record()
}

#[tauri::command]
pub async fn record_cancel(state: State<'_, Shared>) -> Result<(), String> {
    lock(&state)?.engine.cancel_record()
}

#[tauri::command]
pub async fn record_save(state: State<'_, Shared>, name: String) -> Result<Boot, String> {
    let mut studio = lock(&state)?;
    if name.trim().is_empty() || name.chars().count() > 100 || name.chars().any(char::is_control) {
        return Err("Enter a valid recording name.".into());
    }
    studio.add_recording(name)?;
    Ok(studio.boot())
}

#[tauri::command]
pub async fn import_board(app: AppHandle, state: State<'_, Shared>) -> Result<Boot, String> {
    let path = selected(
        app.dialog()
            .file()
            .add_filter("OpenVoiceFX soundboard", &["ovfxboard"])
            .blocking_pick_file(),
    )?;
    if let Some(file) = path {
        let items = store::read_board(&file)?;
        lock(&state)?.add_items(items, true)?;
    }
    Ok(lock(&state)?.boot())
}

#[tauri::command]
pub async fn export_board(app: AppHandle, state: State<'_, Shared>) -> Result<bool, String> {
    let Some(path) = selected(
        app.dialog()
            .file()
            .add_filter("OpenVoiceFX soundboard", &["ovfxboard"])
            .set_file_name("openvoicefx.ovfxboard")
            .blocking_save_file(),
    )?
    else {
        return Ok(false);
    };
    let items = lock(&state)?.board_items()?;
    store::write_atomic(&path, |f| {
        soundboard::write_board(std::io::BufWriter::new(f), items)
    })?;
    Ok(true)
}

#[tauri::command]
pub async fn set_stop_hotkey(
    app: AppHandle,
    state: State<'_, Shared>,
    value: Option<String>,
) -> Result<Boot, String> {
    let mut studio = lock(&state)?;
    let old = studio.profile.settings.stop_hotkey.clone();
    let value = value.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
    change_hotkey(&app, old.as_deref(), value.as_deref())?;
    if let Err(error) = studio.change(|p| p.settings.stop_hotkey.clone_from(&value)) {
        let _ = change_hotkey(&app, value.as_deref(), old.as_deref());
        return Err(error);
    }
    Ok(studio.boot())
}

pub fn parse_shortcut(text: &str) -> Result<Shortcut, String> {
    if text.len() > 64 || !text.contains('+') {
        return Err("Use a shortcut with Ctrl, Alt or Shift, for example Ctrl+Alt+1.".into());
    }
    text.parse()
        .map_err(|_| "Use a shortcut such as Ctrl+Alt+1.".into())
}

fn change_hotkey(app: &AppHandle, old: Option<&str>, new: Option<&str>) -> Result<(), String> {
    let old = old.map(parse_shortcut).transpose()?;
    let new = new.map(parse_shortcut).transpose()?;
    if old == new {
        return Ok(());
    }
    let shortcuts = app.global_shortcut();
    if let Some(new) = new {
        if shortcuts.is_registered(new) {
            return Err("That shortcut is already in use in OpenVoiceFX.".into());
        }
        shortcuts
            .register(new)
            .map_err(|e| format!("The shortcut is unavailable: {e}"))?;
    }
    if let Some(old) = old
        && shortcuts.is_registered(old)
        && let Err(error) = shortcuts.unregister(old)
    {
        if let Some(new) = new {
            let _ = shortcuts.unregister(new);
        }
        return Err(error.to_string());
    }
    Ok(())
}

#[tauri::command]
pub async fn ai_enable(
    app: AppHandle,
    state: State<'_, Shared>,
    enabled: bool,
    settings: AiSettings,
) -> Result<Boot, String> {
    let mut studio = lock(&state)?;
    studio.set_ai(enabled, settings)?;
    let snapshot = studio.boot();
    drop(studio);
    changed(&app);
    Ok(snapshot)
}

#[tauri::command]
pub async fn import_model(
    app: AppHandle,
    state: State<'_, Shared>,
    name: String,
    license: String,
    authorized: bool,
) -> Result<Option<AiEntry>, String> {
    if !authorized {
        return Err("Confirm you are authorized to use this model and voice.".into());
    }
    let Some(path) = selected(
        app.dialog()
            .file()
            .add_filter("ONNX voice conversion", &["onnx"])
            .blocking_pick_file(),
    )?
    else {
        return Ok(None);
    };
    if path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_none_or(|ext| !ext.eq_ignore_ascii_case("onnx"))
    {
        return Err("Select an ONNX file.".into());
    }
    lock(&state)?.import_model(&path, name, license).map(Some)
}

#[derive(Serialize)]
pub struct CatalogStatus {
    catalog: Catalog,
    online: bool,
}

#[tauri::command]
pub async fn community_catalog(
    state: State<'_, Shared>,
    refresh: bool,
) -> Result<CatalogStatus, String> {
    if refresh {
        let catalog = Catalog::refresh()?;
        lock(&state)?.catalog = catalog.clone();
        Ok(CatalogStatus {
            catalog,
            online: true,
        })
    } else {
        Ok(CatalogStatus {
            catalog: lock(&state)?.catalog.clone(),
            online: false,
        })
    }
}

#[tauri::command]
pub async fn install_voice(state: State<'_, Shared>, id: String) -> Result<Preset, String> {
    let mut studio = lock(&state)?;
    let preset = studio
        .catalog
        .voices
        .iter()
        .find(|p| p.id == id)
        .ok_or("Voice not found in the validated catalog.")?
        .clone();
    studio.save_voice(preset, None)
}

#[tauri::command]
pub async fn install_board(state: State<'_, Shared>, id: String) -> Result<Boot, String> {
    if !lock(&state)?.catalog.boards.iter().any(|b| b.id == id) {
        return Err("Soundboard not found in the validated catalog.".into());
    }
    let items = catalog::board(&id)?;
    let mut studio = lock(&state)?;
    studio.add_items(items, true)?;
    Ok(studio.boot())
}

#[tauri::command]
pub async fn cable_tone(state: State<'_, Shared>) -> Result<(), String> {
    lock(&state)?.cable_tone()
}

pub fn import_dropped(path: PathBuf, studio: &mut Studio) -> Result<(), String> {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "wav" | "mp3" | "ogg" | "flac" => studio.add_audio(&path).map(|_| ()),
        "ovfxboard" => studio
            .add_items(store::read_board(&path)?, true)
            .map(|_| ()),
        "ovfxvoice" | "json" => studio
            .save_voice(store::read_json(&path, 512 * 1024)?, None)
            .map(|_| ()),
        "onnx" => Err(
            "Use Import ONNX Model in AI Voices to record the license and authorization.".into(),
        ),
        _ => Err("Drop WAV, MP3, OGG Vorbis, FLAC, OVFXVOICE or OVFXBOARD files.".into()),
    }
}
