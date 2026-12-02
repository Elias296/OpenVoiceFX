use cpal::{
    BufferSize, Device, Host, SampleFormat, StreamConfig, SupportedBufferSize,
    traits::{DeviceTrait, HostTrait},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Route {
    pub input: Option<String>,
    pub monitor: Option<String>,
    pub cable: Option<String>,
    pub sample_rate: u32,
    pub buffer_size: u32,
}

impl Route {
    pub fn standard() -> Self {
        Self {
            sample_rate: 48_000,
            buffer_size: 256,
            ..Self::default()
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if ![16_000, 32_000, 44_100, 48_000, 88_200, 96_000].contains(&self.sample_rate)
            || ![0, 64, 128, 256, 512, 1024].contains(&self.buffer_size)
        {
            return Err("Choose a supported sample rate and buffer size.".into());
        }
        for id in [&self.input, &self.monitor, &self.cable]
            .into_iter()
            .flatten()
        {
            if id.len() > 512 || id.parse::<cpal::DeviceId>().is_err() {
                return Err("Invalid audio endpoint identifier.".into());
            }
        }
        if self.cable.is_some() && self.cable == self.monitor {
            return Err(
                "Select different devices for monitoring and the virtual microphone.".into(),
            );
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Endpoint {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub is_virtual: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CablePair {
    pub name: String,
    pub playback: String,
    pub capture: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Devices {
    pub inputs: Vec<Endpoint>,
    pub outputs: Vec<Endpoint>,
    pub cables: Vec<CablePair>,
}

#[derive(PartialEq, Eq)]
enum CableSide {
    Playback,
    Capture,
}

fn cable_id(name: &str, side: CableSide) -> Option<String> {
    let name = name.to_ascii_lowercase();
    let (a, b) = name.split_once(" (").unwrap_or((&name, ""));
    if a == "steam streaming microphone" || b.trim_end_matches(')') == "steam streaming microphone"
    {
        return Some("steam-streaming-microphone".into());
    }
    let expected = match side {
        CableSide::Playback => " input",
        CableSide::Capture => " output",
    };
    if (b.contains("vb-audio") || b.is_empty())
        && (a.starts_with("cable") || a.starts_with("vb-cable"))
        && let Some(base) = a.strip_suffix(expected)
    {
        return Some(base.to_owned());
    }
    None
}

fn likely_virtual(name: &str, input: bool) -> bool {
    let lower = name.to_ascii_lowercase();
    cable_id(
        name,
        if input {
            CableSide::Capture
        } else {
            CableSide::Playback
        },
    )
    .is_some()
        || [
            "virtual audio",
            "voicemeeter",
            "voicemod",
            "steam streaming",
            "sonar",
        ]
        .iter()
        .any(|label| lower.contains(label))
}

pub fn host() -> Host {
    cpal::default_host()
}

pub fn list_devices() -> Result<Devices, String> {
    let host = host();
    let collect = |devices: Vec<Device>, default: Option<Device>, input: bool| {
        let default = default.and_then(|d| d.id().ok());
        devices
            .into_iter()
            .filter_map(|device| {
                let id = device.id().ok()?;
                let name = device.description().ok()?.name().to_owned();
                Some(Endpoint {
                    is_default: default.as_ref() == Some(&id),
                    is_virtual: likely_virtual(&name, input),
                    id: id.to_string(),
                    name,
                })
            })
            .collect::<Vec<_>>()
    };
    let inputs = collect(
        host.input_devices().map_err(|e| e.to_string())?.collect(),
        host.default_input_device(),
        true,
    );
    let outputs = collect(
        host.output_devices().map_err(|e| e.to_string())?.collect(),
        host.default_output_device(),
        false,
    );
    let mut cables = Vec::new();
    for output in &outputs {
        if let Some(key) = cable_id(&output.name, CableSide::Playback)
            && let Some(input) = inputs
                .iter()
                .find(|i| cable_id(&i.name, CableSide::Capture).as_ref() == Some(&key))
        {
            cables.push(CablePair {
                name: input.name.clone(),
                playback: output.id.clone(),
                capture: input.id.clone(),
            });
        }
    }
    Ok(Devices {
        inputs,
        outputs,
        cables,
    })
}

pub fn resolve(
    host: &Host,
    id: Option<&str>,
    input: bool,
    prefer_physical: bool,
) -> Result<Device, String> {
    let kind = if input { "input" } else { "output" };
    let candidates: Vec<_> = if input {
        host.input_devices().map_err(|e| e.to_string())?.collect()
    } else {
        host.output_devices().map_err(|e| e.to_string())?.collect()
    };
    if let Some(id) = id {
        let id = id.parse::<cpal::DeviceId>().map_err(|e| e.to_string())?;
        return candidates
            .into_iter()
            .find(|d| d.id().ok().as_ref() == Some(&id))
            .ok_or_else(|| {
                format!("Selected {kind} is unavailable. Reconnect it or choose another device.")
            });
    }
    let preferred = if input {
        host.default_input_device()
    } else {
        host.default_output_device()
    };
    let physical = |device: &Device| {
        device
            .description()
            .is_ok_and(|d| !likely_virtual(d.name(), input))
    };
    if prefer_physical {
        return preferred
            .filter(physical)
            .or_else(|| candidates.into_iter().find(physical))
            .ok_or_else(|| {
                format!(
                    "No physical {kind} found. Connect a device or choose an endpoint in Settings."
                )
            });
    }
    preferred.ok_or_else(|| format!("No default {kind} device available."))
}

pub fn configure(
    device: &Device,
    input: bool,
    rate: u32,
    buffer: u32,
) -> Result<(StreamConfig, SampleFormat), String> {
    let default = if input {
        device.default_input_config()
    } else {
        device.default_output_config()
    }
    .map_err(|e| e.to_string())?;
    let ranges: Vec<_> = if input {
        device.supported_input_configs().map(|r| r.collect())
    } else {
        device.supported_output_configs().map(|r| r.collect())
    }
    .unwrap_or_default();
    let chosen = if default.sample_rate() == rate {
        default
    } else {
        ranges
            .iter()
            .copied()
            .filter(|f| {
                f.sample_format().is_float()
                    || f.sample_format().is_int()
                    || f.sample_format().is_uint()
            })
            .filter_map(|f| f.try_with_sample_rate(rate))
            .min_by_key(|f| {
                (
                    f.channels().abs_diff(default.channels()),
                    f.sample_format() != default.sample_format(),
                )
            })
            .unwrap_or(default)
    };
    let mut config = chosen.config();
    if buffer > 0 {
        config.buffer_size = BufferSize::Fixed(match chosen.buffer_size() {
            SupportedBufferSize::Range { min, max } => buffer.clamp(*min, *max),
            SupportedBufferSize::Unknown => buffer,
        });
    }
    Ok((config, chosen.sample_format()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs_directions_and_rejects_spoofing_by_generic_endpoint() {
        let a = cable_id("CABLE Input (VB-Audio Virtual Cable)", CableSide::Playback);
        let b = cable_id("CABLE Output (VB-Audio Virtual Cable)", CableSide::Capture);
        assert!(a.is_some());
        assert_eq!(a, b);
        assert_ne!(
            a,
            cable_id("CABLE-A Output (VB-Audio Cable A)", CableSide::Capture)
        );
        assert!(cable_id("CABLE Output (VB-Audio Virtual Cable)", CableSide::Playback).is_none());
        assert!(cable_id("Headphones (Realtek)", CableSide::Playback).is_none());
        assert_eq!(
            cable_id(
                "Lautsprecher (Steam Streaming Microphone)",
                CableSide::Playback
            ),
            cable_id("Mikrofon (Steam Streaming Microphone)", CableSide::Capture)
        );
    }
}
