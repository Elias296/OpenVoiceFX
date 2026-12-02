use audio_effects::{Preset, valid_id};
use serde::{Deserialize, Serialize};
use std::{io::Read, time::Duration};

const CATALOG: &[u8] = include_bytes!("../../../../presets/voices/community.json");
const STARTER: &[u8] = include_bytes!("../../../../presets/soundboards/starter.ovfxboard");
const ORIGIN: &str = "https://raw.githubusercontent.com/Elias296/OpenVoiceFX/main/presets";
const MAX_CATALOG: usize = 2 * 1024 * 1024;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoardEntry {
    pub id: String,
    pub name: String,
    pub license: String,
    pub version: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    schema: u32,
    pub name: String,
    pub voices: Vec<Preset>,
    #[serde(default)]
    pub boards: Vec<BoardEntry>,
}

impl Catalog {
    pub fn bundled() -> Result<Self, String> {
        Self::parse(CATALOG)
    }
    pub fn refresh() -> Result<Self, String> {
        let bytes = fetch("voices/community.json", MAX_CATALOG)?;
        Self::parse(&bytes)
    }

    fn parse(bytes: &[u8]) -> Result<Self, String> {
        let catalog: Self =
            serde_json::from_slice(bytes).map_err(|e| format!("Catalog is not compatible: {e}"))?;
        if catalog.schema != 1 || catalog.name.is_empty() || catalog.name.len() > 100 {
            return Err("Unsupported catalog version or name.".into());
        }
        let mut ids = std::collections::HashSet::new();
        for voice in &catalog.voices {
            voice.validate()?;
            if !ids.insert(&voice.id) {
                return Err("Duplicate voice in catalog.".into());
            }
        }
        ids.clear();
        for board in &catalog.boards {
            let valid =
                |x: &str| !x.trim().is_empty() && x.len() < 100 && !x.chars().any(char::is_control);
            if !valid_id(&board.id)
                || !ids.insert(&board.id)
                || !valid(&board.name)
                || !valid(&board.license)
                || !valid(&board.version)
            {
                return Err("Invalid soundboard metadata.".into());
            }
        }
        Ok(catalog)
    }
}

pub fn board(id: &str) -> Result<Vec<(soundboard::Sound, soundboard::Clip)>, String> {
    if id == "starter" {
        return soundboard::read_board(STARTER);
    }
    if !valid_id(id) {
        return Err("Invalid board identifier.".into());
    }
    let bytes = fetch(&format!("soundboards/{id}.ovfxboard"), 130 * 1024 * 1024)?;
    soundboard::read_board(bytes.as_slice())
}

fn fetch(file: &str, limit: usize) -> Result<Vec<u8>, String> {
    use ureq::tls::{TlsConfig, TlsProvider};
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .max_redirects(0)
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .build(),
        )
        .build();
    let mut response = ureq::Agent::new_with_config(config)
        .get(format!("{ORIGIN}/{file}"))
        .call()
        .map_err(|e| format!("GitHub catalog unavailable: {e}"))?;
    if !response.status().is_success() {
        return Err("GitHub catalog returned an unexpected response.".into());
    }
    let mut bytes = Vec::new();
    response
        .body_mut()
        .as_reader()
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > limit {
        return Err("Catalog download exceeds the data limit.".into());
    }
    Ok(bytes)
}
