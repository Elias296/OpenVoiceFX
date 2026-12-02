use audio_effects::{Preset, valid_id};
use audio_engine::Mix;
use audio_routing::Route;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use soundboard::{Clip, Sound};
use std::{
    fs::{self, File},
    io::{BufReader, Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use voice_conversion::{DevicePreference, Quality};

pub fn unique(prefix: &str) -> String {
    format!(
        "{prefix}-{:x}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    )
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub route: Route,
    pub mix: Mix,
    pub language: String,
    pub theme: String,
    pub tray: bool,
    pub autostart: bool,
    pub bypass: bool,
    pub onboarding_done: bool,
    pub selected_voice: String,
    pub ai: AiSettings,
    pub stop_hotkey: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            route: Route::standard(),
            mix: Mix::default(),
            language: "en".into(),
            theme: "dark".into(),
            tray: false,
            autostart: false,
            bypass: false,
            onboarding_done: false,
            selected_voice: "robot".into(),
            ai: AiSettings::default(),
            stop_hotkey: None,
        }
    }
}

impl Settings {
    pub fn validate(&self) -> Result<(), String> {
        self.route.validate()?;
        self.mix.validate()?;
        if !["dark", "light"].contains(&self.theme.as_str())
            || !["de", "en"].contains(&self.language.as_str())
            || !valid_id(&self.selected_voice)
            || !valid_id(&self.ai.id)
            || !self.ai.pitch.is_finite()
            || !(-18. ..=18.).contains(&self.ai.pitch)
            || self.stop_hotkey.as_ref().is_some_and(|s| s.len() > 64)
        {
            return Err("Settings contain an unsupported value.".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct AiSettings {
    pub id: String,
    pub pitch: f32,
    pub quality: Quality,
    pub device: DevicePreference,
}

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            id: "graphite".into(),
            pitch: 0.,
            quality: Quality::Fast,
            device: DevicePreference::Auto,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AiEntry {
    pub id: String,
    pub name: String,
    pub license: String,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Profile {
    pub settings: Settings,
    pub custom: Vec<Preset>,
    pub favorites: Vec<String>,
    pub recent: Vec<String>,
    pub sounds: Vec<Sound>,
    pub models: Vec<AiEntry>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    schema: u32,
    profile: Profile,
}

#[derive(Clone)]
pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn new(root: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(root.join("clips")).map_err(|e| e.to_string())?;
        fs::create_dir_all(root.join("models")).map_err(|e| e.to_string())?;
        Ok(Self { root })
    }

    pub fn read(&self) -> Result<Option<Profile>, String> {
        let path = self.root.join("studio.json");
        if !path.exists() {
            return Ok(None);
        }
        let document: Envelope = read_json(&path, 24 * 1024 * 1024)?;
        if document.schema != 1 {
            return Err("Unsupported local settings version.".into());
        }
        let profile = document.profile;
        profile.settings.validate()?;
        profile.custom.iter().try_for_each(Preset::validate)?;
        profile.sounds.iter().try_for_each(Sound::validate)?;
        if profile.models.iter().any(|entry| !valid_id(&entry.id)) {
            return Err("Invalid model identifier in local settings.".into());
        }
        Ok(Some(profile))
    }

    pub fn save(&self, profile: &Profile) -> Result<(), String> {
        save_json(
            &self.root.join("studio.json"),
            &Envelope {
                schema: 1,
                profile: profile.clone(),
            },
        )
    }

    pub fn model_file(&self, id: &str) -> PathBuf {
        self.root.join("models").join(format!("{id}.onnx"))
    }
    pub fn sound_file(&self, id: &str) -> PathBuf {
        self.root.join("clips").join(format!("{id}.wav"))
    }

    pub fn save_clip(&self, id: &str, clip: &Clip) -> Result<(), String> {
        write_atomic(&self.sound_file(id), |file| {
            soundboard::write_wav(file, clip)
        })
    }
}

pub fn read_bytes(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    let source = File::open(path).map_err(|e| e.to_string())?;
    let metadata = source.metadata().map_err(|e| e.to_string())?;
    if !metadata.is_file() || metadata.len() > limit {
        return Err("Invalid file or file too large.".into());
    }
    let mut result = Vec::new();
    source
        .take(limit + 1)
        .read_to_end(&mut result)
        .map_err(|e| e.to_string())?;
    if result.len() as u64 > limit {
        return Err("File is too large.".into());
    }
    Ok(result)
}

pub fn read_json<T: DeserializeOwned>(path: &Path, limit: u64) -> Result<T, String> {
    serde_json::from_slice(&read_bytes(path, limit)?).map_err(|e| format!("Invalid JSON: {e}"))
}

pub fn save_json<T: Serialize>(path: &Path, data: &T) -> Result<(), String> {
    write_atomic(path, |file| {
        serde_json::to_writer_pretty(file, data).map_err(|e| e.to_string())
    })
}

pub fn write_atomic(
    path: &Path,
    prepare: impl FnOnce(&mut File) -> Result<(), String>,
) -> Result<(), String> {
    let directory = path.parent().ok_or("Select a destination folder.")?;
    let mut temporary = tempfile::NamedTempFile::new_in(directory).map_err(|e| e.to_string())?;
    prepare(temporary.as_file_mut())?;
    temporary.as_file_mut().flush().map_err(|e| e.to_string())?;
    temporary.as_file().sync_all().map_err(|e| e.to_string())?;
    temporary.persist(path).map_err(|e| e.error.to_string())?;
    Ok(())
}

pub fn read_board(path: &Path) -> Result<Vec<(Sound, Clip)>, String> {
    let source = File::open(path).map_err(|e| e.to_string())?;
    let size = source.metadata().map_err(|e| e.to_string())?.len();
    if size > 130 * 1024 * 1024 {
        return Err("Soundboard is too large.".into());
    }
    soundboard::read_board(BufReader::new(source))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profile_can_be_replaced_atomically() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        assert!(store.read().unwrap().is_none());
        let mut profile = Profile::default();
        store.save(&profile).unwrap();
        profile.settings.theme = "light".into();
        store.save(&profile).unwrap();
        let copy = store.read().unwrap().unwrap();
        assert_eq!(copy.settings.theme, "light");
    }
}
