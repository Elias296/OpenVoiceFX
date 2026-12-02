use crate::{
    catalog::Catalog,
    store::{self, AiEntry, AiSettings, Profile, Settings, Store},
    system_meter::{SystemMeter, SystemUsage},
};
use audio_effects::{Effect, Preset};
use audio_engine::{Controls, Engine, ModelConfig, Snapshot};
use serde::Serialize;
use soundboard::{Clip, Playback, Sound};
use std::{
    collections::VecDeque,
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use voice_conversion::{MAX_MODEL_BYTES, Model};

const GRAPHITE: &[u8] = include_bytes!("../../../../models/graphite.onnx");
const VOICE: &[u8] = include_bytes!("../../../../presets/soundboards/voice-preview.wav");
const STARTER: &[u8] = include_bytes!("../../../../presets/soundboards/starter.ovfxboard");

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Boot {
    settings: Settings,
    voices: Vec<Preset>,
    favorites: Vec<String>,
    recent: Vec<String>,
    sounds: Vec<Sound>,
    models: Vec<AiEntry>,
    effects: &'static [audio_effects::EffectInfo],
    runtime_available: bool,
    portable: bool,
    warning: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveStatus {
    #[serde(flatten)]
    audio: Snapshot,
    system: SystemUsage,
    muted: bool,
    monitoring: bool,
    bypass: bool,
    ai_enabled: bool,
}

pub struct Studio {
    pub profile: Profile,
    pub store: Store,
    pub engine: Engine,
    pub catalog: Catalog,
    pub runtime: PathBuf,
    portable: bool,
    factory: Vec<Preset>,
    factory_sounds: Vec<(Sound, Clip)>,
    pub controls: Controls,
    pub ai: Option<ModelConfig>,
    pub edit_effects: Option<Vec<Effect>>,
    meter: SystemMeter,
    preview: Clip,
    history: VecDeque<(String, Clip)>,
    pub warning: Option<String>,
}

impl Studio {
    pub fn new(root: PathBuf, runtime: PathBuf, portable: bool) -> Result<Self, String> {
        let store = Store::new(root)?;
        let profile = store.read()?.unwrap_or_default();
        let controls = Controls {
            mix: profile.settings.mix.clone(),
            bypass: profile.settings.bypass,
            ..Default::default()
        };
        Ok(Self {
            profile,
            store,
            engine: Engine::default(),
            catalog: Catalog::bundled()?,
            runtime,
            portable,
            factory: audio_effects::factory_presets()?,
            factory_sounds: soundboard::read_board(STARTER)?,
            controls,
            ai: None,
            edit_effects: None,
            meter: SystemMeter::new(),
            preview: soundboard::decode_wav(VOICE)?,
            history: VecDeque::new(),
            warning: None,
        })
    }

    pub fn boot(&self) -> Boot {
        let mut models = vec![AiEntry {
            id: "graphite".into(),
            name: "Graphite".into(),
            license: "MIT".into(),
        }];
        models.extend(self.profile.models.clone());
        Boot {
            settings: self.profile.settings.clone(),
            voices: self
                .factory
                .iter()
                .chain(&self.profile.custom)
                .cloned()
                .collect(),
            favorites: self.profile.favorites.clone(),
            recent: self.profile.recent.clone(),
            sounds: self.sounds(),
            models,
            effects: audio_effects::EFFECTS,
            runtime_available: self.runtime.is_file(),
            portable: self.portable,
            warning: self.warning.clone(),
        }
    }

    pub fn live(&mut self) -> LiveStatus {
        let audio = self.engine.snapshot();
        if audio
            .error
            .as_ref()
            .is_some_and(|e| e.starts_with("ONNX inference stopped"))
        {
            self.ai = None;
            self.controls.muted = true;
        }
        let system = self.meter.read();
        LiveStatus {
            audio,
            system,
            muted: self.controls.muted,
            monitoring: self.controls.monitoring,
            bypass: self.controls.bypass,
            ai_enabled: self.ai.is_some(),
        }
    }

    pub fn change(&mut self, update: impl FnOnce(&mut Profile)) -> Result<(), String> {
        let mut next = self.profile.clone();
        update(&mut next);
        self.store.save(&next)?;
        self.profile = next;
        Ok(())
    }

    pub fn preset(&self, id: &str) -> Option<&Preset> {
        self.factory
            .iter()
            .chain(&self.profile.custom)
            .find(|p| p.id == id)
    }

    fn effects(&self) -> Vec<Effect> {
        self.edit_effects
            .clone()
            .or_else(|| {
                self.preset(&self.profile.settings.selected_voice)
                    .map(|p| p.effects.clone())
            })
            .unwrap_or_default()
    }

    pub fn start(&mut self, capture: bool) -> Result<(), String> {
        let snapshot = self.engine.snapshot();
        if snapshot.running && (snapshot.capturing || !capture) {
            return Ok(());
        }
        self.engine.start(
            self.profile.settings.route.clone(),
            self.controls.clone(),
            &self.effects(),
            self.ai.clone(),
            capture,
        )
    }

    pub fn stop(&mut self) {
        self.engine.stop();
        self.controls.monitoring = false;
    }

    pub fn apply_settings(&mut self, mut next: Settings) -> Result<(), String> {
        let previous = self.profile.settings.clone();
        next.selected_voice.clone_from(&previous.selected_voice);
        next.autostart = previous.autostart;
        next.stop_hotkey.clone_from(&previous.stop_hotkey);
        next.bypass = previous.bypass;
        next.ai = previous.ai.clone();
        next.validate()?;
        let running = self.engine.snapshot();
        let routed = running.running && previous.route != next.route;
        if routed && running.recording {
            return Err("Finish recording before changing audio devices.".into());
        }
        let old_controls = self.controls.clone();
        self.controls.mix = next.mix.clone();
        if routed {
            self.controls.monitoring = false;
            if let Err(error) = self.engine.start(
                next.route.clone(),
                self.controls.clone(),
                &self.effects(),
                self.ai.clone(),
                running.capturing,
            ) {
                self.controls = old_controls;
                let _ = self.engine.start(
                    previous.route,
                    self.controls.clone(),
                    &self.effects(),
                    self.ai.clone(),
                    running.capturing,
                );
                return Err(error);
            }
        } else if let Err(error) = self.engine.controls(self.controls.clone()) {
            self.controls = old_controls;
            return Err(error);
        }
        if let Err(error) = self.change(|p| p.settings = next) {
            self.controls = old_controls;
            if routed {
                let _ = self.engine.start(
                    previous.route,
                    self.controls.clone(),
                    &self.effects(),
                    self.ai.clone(),
                    running.capturing,
                );
            } else {
                let _ = self.engine.controls(self.controls.clone());
            }
            return Err(error);
        }
        Ok(())
    }

    pub fn control(&mut self, kind: &str, value: bool) -> Result<(), String> {
        let mut current = self.controls.clone();
        match kind {
            "mute" => current.muted = value,
            "monitor" => {
                if value && !self.engine.snapshot().capturing {
                    return Err("Start the microphone before monitoring.".into());
                }
                current.monitoring = value;
            }
            "bypass" => current.bypass = value,
            _ => return Err("Unrecognized audio control.".into()),
        }
        self.engine.controls(current.clone())?;
        if kind == "bypass"
            && let Err(error) = self.change(|p| p.settings.bypass = value)
        {
            let _ = self.engine.controls(self.controls.clone());
            return Err(error);
        }
        self.controls = current;
        Ok(())
    }

    pub fn select(&mut self, id: &str) -> Result<(), String> {
        let effects = self.preset(id).ok_or("Voice not found.")?.effects.clone();
        self.engine.chain(&effects)?;
        if let Err(error) = self.change(|p| {
            p.settings.selected_voice = id.into();
            p.recent.retain(|voice| voice != id);
            p.recent.insert(0, id.into());
            p.recent.truncate(20);
        }) {
            let _ = self.engine.chain(&self.effects());
            return Err(error);
        }
        self.edit_effects = None;
        Ok(())
    }

    pub fn draft(&mut self, effects: Option<Vec<Effect>>) -> Result<(), String> {
        let next = if let Some(list) = &effects {
            list.clone()
        } else {
            self.preset(&self.profile.settings.selected_voice)
                .map(|p| p.effects.clone())
                .unwrap_or_default()
        };
        audio_effects::Chain::new(self.profile.settings.route.sample_rate, &next)?;
        self.engine.chain(&next)?;
        self.edit_effects = effects;
        Ok(())
    }

    pub fn save_voice(
        &mut self,
        mut preset: Preset,
        replace: Option<String>,
    ) -> Result<Preset, String> {
        preset.category = "custom".into();
        preset.id = if let Some(id) = replace {
            if !self.profile.custom.iter().any(|v| v.id == id) {
                return Err("Only your saved voices can be edited.".into());
            }
            id
        } else {
            store::unique("voice")
        };
        preset.validate()?;
        let new = preset.clone();
        self.change(|p| {
            if let Some(old) = p.custom.iter_mut().find(|v| v.id == new.id) {
                *old = new;
            } else {
                p.custom.push(new);
            }
        })?;
        if self.profile.settings.selected_voice == preset.id && self.edit_effects.is_none() {
            self.engine.chain(&preset.effects)?;
        }
        Ok(preset)
    }

    pub fn remove_voice(&mut self, id: &str) -> Result<(), String> {
        if !self.profile.custom.iter().any(|v| v.id == id) {
            return Err("Select a saved voice to remove.".into());
        }
        if self.profile.settings.selected_voice == id {
            self.select("robot")?;
        }
        self.change(|p| {
            p.custom.retain(|v| v.id != id);
            p.recent.retain(|v| v != id);
            p.favorites.retain(|v| v != id);
        })
    }

    pub fn favorite(&mut self, id: &str) -> Result<(), String> {
        if self.preset(id).is_none() {
            return Err("Voice not found.".into());
        }
        self.change(|p| {
            if let Some(i) = p.favorites.iter().position(|v| v == id) {
                p.favorites.remove(i);
            } else {
                p.favorites.push(id.into());
            }
        })
    }

    pub fn preview_voice(&mut self, effects: &[Effect]) -> Result<(), String> {
        let mut chain = audio_effects::Chain::new(self.preview.rate, effects)?;
        let samples = self
            .preview
            .samples
            .iter()
            .copied()
            .chain(std::iter::repeat_n(0., self.preview.rate as usize / 2))
            .map(|x| chain.process(x) * 0.62)
            .collect();
        let clip = Clip::from_samples(self.preview.rate, samples)?;
        let sound = Sound::new(
            "preview".into(),
            "Preview".into(),
            "Preview".into(),
            "MIT".into(),
            clip.duration(),
        );
        self.start(false)?;
        self.engine.play(Playback::prepare(
            &sound,
            &clip,
            self.profile.settings.route.sample_rate,
            true,
        )?)
    }

    pub fn cable_tone(&mut self) -> Result<(), String> {
        if self.profile.settings.route.cable.is_none() {
            return Err("Select a virtual cable playback endpoint first.".into());
        }
        self.start(false)?;
        let clip = self
            .factory_sounds
            .first()
            .ok_or("The test sound is unavailable.")?
            .1
            .clone();
        let mut sound = Sound::new(
            "cable-test".into(),
            "Cable test".into(),
            "Setup".into(),
            "MIT".into(),
            clip.duration(),
        );
        sound.volume = 0.45;
        sound.local = false;
        self.engine.play(Playback::prepare(
            &sound,
            &clip,
            self.profile.settings.route.sample_rate,
            false,
        )?)
    }

    pub fn sounds(&self) -> Vec<Sound> {
        let mut sounds = self.profile.sounds.clone();
        // The bundled board is available on a new profile and kept in the normal
        // library thereafter so every example can be edited or deleted.
        if self.profile.sounds.is_empty()
            && !self.profile.settings.onboarding_done
            && !self.store.sound_file("starter-initialized").exists()
        {
            sounds.extend(self.factory_sounds.iter().map(|(sound, _)| sound.clone()));
        }
        sounds
    }

    pub fn seed(&mut self) -> Result<(), String> {
        if self.store.sound_file("starter-initialized").exists() {
            return Ok(());
        }
        if self.profile.sounds.is_empty() {
            let items = self.factory_sounds.clone();
            for (sound, clip) in &items {
                self.store.save_clip(&sound.id, clip)?;
            }
            self.change(|p| p.sounds = items.into_iter().map(|x| x.0).collect())?;
        }
        store::write_atomic(&self.store.sound_file("starter-initialized"), |f| {
            f.write_all(b"1").map_err(|e| e.to_string())
        })
    }

    pub fn get_sound(&self, id: &str) -> Result<Sound, String> {
        self.profile
            .sounds
            .iter()
            .find(|s| s.id == id)
            .cloned()
            .ok_or_else(|| "Sound not found.".into())
    }

    fn clip(&mut self, id: &str) -> Result<Clip, String> {
        if let Some(index) = self.history.iter().position(|item| item.0 == id) {
            if let Some(entry) = self.history.remove(index) {
                let clip = entry.1.clone();
                self.history.push_front(entry);
                return Ok(clip);
            }
        }
        let clip = soundboard::decode(&self.store.sound_file(id))?;
        let mut budget: usize = self.history.iter().map(|item| item.1.samples.len()).sum();
        while budget + clip.samples.len() > 5_000_000 {
            let Some(entry) = self.history.pop_back() else {
                break;
            };
            budget -= entry.1.samples.len();
        }
        if clip.samples.len() <= 5_000_000 {
            self.history.push_front((id.into(), clip.clone()));
        }
        Ok(clip)
    }

    pub fn add_audio(&mut self, path: &Path) -> Result<Sound, String> {
        let name = path
            .file_stem()
            .and_then(|n| n.to_str())
            .unwrap_or("Imported sound");
        let name: String = name.chars().filter(|c| !c.is_control()).take(100).collect();
        let clip = soundboard::decode(path)?;
        let name = if name.trim().is_empty() {
            "Imported sound".into()
        } else {
            name
        };
        let sound = Sound::new(
            store::unique("sound"),
            name,
            "Imported".into(),
            "User-provided".into(),
            clip.duration(),
        );
        self.add_items(vec![(sound.clone(), clip)], false)?;
        Ok(sound)
    }

    pub fn add_recording(&mut self, name: String) -> Result<Sound, String> {
        let clip = self.engine.finish_record()?;
        let sound = Sound::new(
            store::unique("recording"),
            name,
            "Recordings".into(),
            "User-provided".into(),
            clip.duration(),
        );
        self.add_items(vec![(sound.clone(), clip)], false)?;
        Ok(sound)
    }

    pub fn add_items(
        &mut self,
        mut items: Vec<(Sound, Clip)>,
        fresh_ids: bool,
    ) -> Result<Vec<Sound>, String> {
        let mut staged: Vec<String> = Vec::new();
        for (index, (sound, clip)) in items.iter_mut().enumerate() {
            if fresh_ids {
                sound.id = format!("{}-{index}", store::unique("sound"));
                sound.hotkey = None;
            }
            if let Err(error) = sound
                .validate()
                .and_then(|_| self.store.save_clip(&sound.id, clip))
            {
                for id in &staged {
                    let _ = fs::remove_file(self.store.sound_file(id));
                }
                return Err(error);
            }
            staged.push(sound.id.clone());
        }
        let sounds: Vec<_> = items.into_iter().map(|(sound, _)| sound).collect();
        if let Err(error) = self.change(|p| p.sounds.extend(sounds.clone())) {
            for id in &staged {
                let _ = fs::remove_file(self.store.sound_file(id));
            }
            return Err(error);
        }
        Ok(sounds)
    }

    pub fn edit_sound(&mut self, sound: Sound) -> Result<(), String> {
        sound.validate()?;
        let old = self.get_sound(&sound.id)?;
        if old.duration_ms != sound.duration_ms {
            return Err("Sound duration is derived from the source file.".into());
        }
        self.change(|p| {
            if let Some(existing) = p.sounds.iter_mut().find(|s| s.id == sound.id) {
                *existing = sound;
            }
        })
    }

    pub fn remove_sound(&mut self, id: &str) -> Result<(), String> {
        self.get_sound(id)?;
        self.engine.stop_sound(id.into())?;
        self.change(|p| p.sounds.retain(|s| s.id != id))?;
        self.history.retain(|(cached, _)| cached != id);
        if self.store.sound_file(id).exists() {
            fs::remove_file(self.store.sound_file(id)).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn play(&mut self, id: &str) -> Result<(), String> {
        let sound = self.get_sound(id)?;
        let clip = self.clip(id)?;
        self.start(false)?;
        self.engine.play(Playback::prepare(
            &sound,
            &clip,
            self.profile.settings.route.sample_rate,
            false,
        )?)
    }

    pub fn sound_wave(&mut self, id: &str) -> Result<Vec<f32>, String> {
        self.get_sound(id)?;
        let clip = self.clip(id)?;
        let count = 80;
        Ok((0..count)
            .map(|i| {
                let start = i * clip.samples.len() / count;
                let end = ((i + 1) * clip.samples.len() / count)
                    .max(start + 1)
                    .min(clip.samples.len());
                clip.samples[start..end]
                    .iter()
                    .map(|s| s.abs())
                    .fold(0., f32::max)
            })
            .collect())
    }

    pub fn board_items(&mut self) -> Result<Vec<(Sound, Clip)>, String> {
        let sounds = self.profile.sounds.clone();
        sounds
            .into_iter()
            .map(|sound| self.clip(&sound.id).map(|audio| (sound, audio)))
            .collect()
    }

    pub fn load_ai(&self, settings: &AiSettings) -> Result<ModelConfig, String> {
        let runtime = &self.runtime;
        let model = if settings.id == "graphite" {
            Model::load(runtime, GRAPHITE, settings.device)?
        } else {
            if !self.profile.models.iter().any(|m| m.id == settings.id) {
                return Err("Select an imported voice model.".into());
            }
            let bytes =
                store::read_bytes(&self.store.model_file(&settings.id), MAX_MODEL_BYTES as u64)?;
            Model::load(runtime, &bytes, settings.device)?
        };
        Ok(ModelConfig {
            model,
            pitch: settings.pitch,
            quality: settings.quality,
        })
    }

    pub fn set_ai(&mut self, enabled: bool, settings: AiSettings) -> Result<(), String> {
        let mut profile = self.profile.settings.clone();
        profile.ai = settings.clone();
        profile.validate()?;
        if !enabled && self.ai.is_some() {
            self.engine.model(None)?;
            self.ai = None;
        }
        let config = if enabled {
            let old = &self.profile.settings.ai;
            if let Some(config) = &self.ai
                && old.id == settings.id
                && old.device == settings.device
            {
                Some(ModelConfig {
                    model: config.model.clone(),
                    pitch: settings.pitch,
                    quality: settings.quality,
                })
            } else {
                Some(self.load_ai(&settings)?)
            }
        } else {
            None
        };
        self.engine.model(config.clone())?;
        self.change(|p| p.settings.ai = settings)?;
        self.ai = config;
        Ok(())
    }

    pub fn import_model(
        &mut self,
        path: &Path,
        name: String,
        license: String,
    ) -> Result<AiEntry, String> {
        let metadata =
            |s: &str| !s.trim().is_empty() && s.len() <= 100 && !s.chars().any(char::is_control);
        if !metadata(&name) || !metadata(&license) {
            return Err("Enter a model name and license.".into());
        }
        let bytes = store::read_bytes(path, MAX_MODEL_BYTES as u64)?;
        Model::load(
            &self.runtime,
            &bytes,
            voice_conversion::DevicePreference::Cpu,
        )?;
        let entry = AiEntry {
            id: store::unique("model"),
            name,
            license,
        };
        let dest = self.store.model_file(&entry.id);
        store::write_atomic(&dest, |f| f.write_all(&bytes).map_err(|e| e.to_string()))?;
        if let Err(error) = self.change(|p| p.models.push(entry.clone())) {
            let _ = fs::remove_file(dest);
            return Err(error);
        }
        Ok(entry)
    }
}
