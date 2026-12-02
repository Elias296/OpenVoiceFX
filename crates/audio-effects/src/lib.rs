mod filters;
mod processor;

pub use processor::Chain;

use serde::{Deserialize, Serialize};

pub const PRESET_SCHEMA: u32 = 1;
pub const MAX_EFFECTS: usize = 32;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Pitch,
    Formant,
    Equalizer,
    Reverb,
    Echo,
    Delay,
    Distortion,
    Chorus,
    Compressor,
    NoiseGate,
    Flanger,
    Vocoder,
    Bitcrusher,
    RingModulator,
    Autotune,
    NoiseSuppression,
}

#[derive(Clone, Copy, Serialize)]
pub struct Parameter {
    pub name: &'static str,
    pub de: &'static str,
    pub unit: &'static str,
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub default: f32,
}

const fn p(
    name: &'static str,
    de: &'static str,
    unit: &'static str,
    min: f32,
    max: f32,
    step: f32,
    default: f32,
) -> Parameter {
    Parameter {
        name,
        de,
        unit,
        min,
        max,
        step,
        default,
    }
}

const MIX: Parameter = p("Mix", "Anteil", "%", 0., 100., 1., 50.);
const RATE: Parameter = p("Rate", "Rate", "Hz", 0.1, 10., 0.1, 1.3);
const FEEDBACK: Parameter = p("Feedback", "Rückkopplung", "%", 0., 88., 1., 32.);
const TIME: Parameter = p("Time", "Zeit", "ms", 5., 1000., 1., 165.);
const THRESHOLD: Parameter = p("Threshold", "Schwelle", "dB", -72., -4., 1., -35.);

#[derive(Clone, Copy, Serialize)]
pub struct EffectInfo {
    pub kind: Kind,
    pub name: &'static str,
    pub de: &'static str,
    pub parameters: &'static [Parameter],
}

const fn effect(
    kind: Kind,
    name: &'static str,
    de: &'static str,
    parameters: &'static [Parameter],
) -> EffectInfo {
    EffectInfo {
        kind,
        name,
        de,
        parameters,
    }
}

pub const EFFECTS: &[EffectInfo] = &[
    effect(
        Kind::Pitch,
        "Pitch shift",
        "Pitch-Shifting",
        &[p("Semitones", "Halbtöne", "st", -18., 18., 0.1, 4.)],
    ),
    effect(
        Kind::Formant,
        "Formant shift",
        "Formant-Shifting",
        &[p("Semitones", "Halbtöne", "st", -12., 12., 0.1, 3.), MIX],
    ),
    effect(
        Kind::Equalizer,
        "Equalizer",
        "Equalizer",
        &[
            p("Low", "Tiefen", "dB", -24., 18., 0.5, 2.),
            p("Mid", "Mitten", "dB", -24., 18., 0.5, 0.),
            p("High", "Höhen", "dB", -24., 18., 0.5, 1.),
        ],
    ),
    effect(
        Kind::Reverb,
        "Reverb",
        "Hall",
        &[
            p("Size", "Raumgröße", "%", 10., 100., 1., 58.),
            p("Decay", "Abklang", "%", 10., 92., 1., 68.),
            MIX,
        ],
    ),
    effect(Kind::Echo, "Echo", "Echo", &[TIME, FEEDBACK, MIX]),
    effect(Kind::Delay, "Delay", "Delay", &[TIME, MIX]),
    effect(
        Kind::Distortion,
        "Distortion",
        "Verzerrung",
        &[p("Drive", "Drive", "dB", 0., 36., 0.5, 13.), MIX],
    ),
    effect(
        Kind::Chorus,
        "Chorus",
        "Chorus",
        &[RATE, p("Depth", "Tiefe", "ms", 1., 20., 0.1, 6.), MIX],
    ),
    effect(
        Kind::Compressor,
        "Compressor",
        "Kompressor",
        &[
            THRESHOLD,
            p("Ratio", "Verhältnis", ":1", 1., 12., 0.1, 3.),
            p("Release", "Ausklang", "ms", 20., 500., 1., 110.),
            p("Makeup", "Nachverstärkung", "dB", 0., 16., 0.5, 3.),
        ],
    ),
    effect(
        Kind::NoiseGate,
        "Noise gate",
        "Noise Gate",
        &[
            THRESHOLD,
            p("Release", "Ausklang", "ms", 20., 500., 1., 100.),
        ],
    ),
    effect(
        Kind::Flanger,
        "Flanger",
        "Flanger",
        &[
            RATE,
            p("Depth", "Tiefe", "ms", 0.2, 8., 0.1, 2.8),
            FEEDBACK,
            MIX,
        ],
    ),
    effect(
        Kind::Vocoder,
        "Vocoder",
        "Vocoder",
        &[
            p("Carrier", "Träger", "Hz", 50., 440., 1., 105.),
            p("Noise", "Rauschen", "%", 0., 100., 1., 24.),
            MIX,
        ],
    ),
    effect(
        Kind::Bitcrusher,
        "Bitcrusher",
        "Bitcrusher",
        &[
            p("Resolution", "Auflösung", "bit", 2., 16., 1., 7.),
            p("Sample hold", "Sample-Halten", "×", 1., 32., 1., 5.),
            MIX,
        ],
    ),
    effect(
        Kind::RingModulator,
        "Ring modulator",
        "Ringmodulator",
        &[p("Frequency", "Frequenz", "Hz", 12., 1300., 1., 82.), MIX],
    ),
    effect(
        Kind::Autotune,
        "Pitch correction",
        "Autotune",
        &[
            p(
                "Root (−1 = chromatic)",
                "Grundton (−1 = chromatisch)",
                "",
                -1.,
                11.,
                1.,
                -1.,
            ),
            p("Strength", "Stärke", "%", 0., 100., 1., 90.),
            p("Glide", "Übergang", "ms", 3., 250., 1., 32.),
        ],
    ),
    effect(
        Kind::NoiseSuppression,
        "Noise suppression",
        "Rauschunterdrückung",
        &[
            p("Strength", "Stärke", "%", 0., 100., 1., 65.),
            p("Floor", "Rauschpegel", "dB", -80., -30., 1., -57.),
        ],
    ),
];

impl Kind {
    pub fn info(self) -> &'static EffectInfo {
        &EFFECTS[self as usize]
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Effect {
    pub kind: Kind,
    pub enabled: bool,
    pub values: [f32; 4],
}

impl Effect {
    pub fn validate(&self) -> Result<(), String> {
        for (index, value) in self.values.iter().enumerate() {
            if !value.is_finite() {
                return Err("Effect values must be finite.".into());
            }
            if let Some(spec) = self.kind.info().parameters.get(index) {
                if *value < spec.min || *value > spec.max {
                    return Err(format!(
                        "{} is outside {} to {}.",
                        spec.name, spec.min, spec.max
                    ));
                }
            } else if *value != 0. {
                return Err("Unexpected effect parameter.".into());
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Preset {
    pub schema: u32,
    pub id: String,
    pub name: String,
    pub name_de: String,
    pub category: String,
    pub description: String,
    pub description_de: String,
    pub license: String,
    pub version: String,
    pub effects: Vec<Effect>,
}

impl Preset {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema != PRESET_SCHEMA || !valid_id(&self.id) {
            return Err("Unsupported voice format or invalid identifier.".into());
        }
        if !["characters", "timbre", "devices", "spaces", "custom"]
            .contains(&self.category.as_str())
        {
            return Err("Unknown voice category.".into());
        }
        for (text, max) in [
            (&self.name, 80),
            (&self.name_de, 80),
            (&self.description, 260),
            (&self.description_de, 260),
            (&self.version, 32),
            (&self.license, 64),
        ] {
            if text.trim().is_empty()
                || text.chars().count() > max
                || text.chars().any(char::is_control)
            {
                return Err("Voice metadata is missing or invalid.".into());
            }
        }
        if self.effects.len() > MAX_EFFECTS {
            return Err(format!(
                "An effect chain supports up to {MAX_EFFECTS} stages."
            ));
        }
        self.effects.iter().try_for_each(Effect::validate)
    }
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub fn factory_presets() -> Result<Vec<Preset>, String> {
    let list: Vec<Preset> =
        serde_json::from_str(include_str!("../../../presets/voices/factory.json"))
            .map_err(|error| error.to_string())?;
    for preset in &list {
        preset.validate()?;
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn catalog_has_distinct_valid_voices() {
        let list = factory_presets().unwrap();
        assert_eq!(list.len(), 25);
        assert_eq!(
            list.iter().map(|p| &p.id).collect::<BTreeSet<_>>().len(),
            list.len()
        );
        let frames: Vec<_> = (0..24_000)
            .map(|i| (i as f32 * 0.022).sin() * 0.16)
            .collect();
        let mut fingerprints = BTreeSet::new();
        for preset in list {
            let mut chain = Chain::new(48_000, &preset.effects).unwrap();
            let output: Vec<_> = frames.iter().map(|&x| chain.process(x)).collect();
            assert!(output.iter().all(|x| x.is_finite()));
            let deviation: f32 = output
                .iter()
                .zip(frames.iter())
                .map(|(y, x)| (y - x).abs())
                .sum();
            assert!(deviation > 4., "{}", preset.id);
            let fingerprint: Vec<_> = output
                .iter()
                .step_by(101)
                .map(|x| (x * 1024.) as i32)
                .collect();
            assert!(fingerprints.insert(fingerprint), "{}", preset.id);
        }
    }

    #[test]
    fn invalid_effect_parameters_fail_closed() {
        let mut preset = factory_presets().unwrap().remove(0);
        preset.effects[0].values[0] = f32::NAN;
        assert!(preset.validate().is_err());
        assert!(!valid_id("../voice"));
    }
}
