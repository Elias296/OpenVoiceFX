mod media;
mod package;
pub use media::{decode, decode_wav, write_wav};
pub use package::{read_board, write_board};

use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub const MAX_CLIP_FRAMES: usize = 32_000_000;
pub const MAX_AUDIO_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Clone)]
pub struct Clip {
    pub rate: u32,
    pub samples: Arc<[f32]>,
}

impl Clip {
    pub fn from_samples(rate: u32, mut samples: Vec<f32>) -> Result<Self, String> {
        if !(8000..=192_000).contains(&rate)
            || samples.is_empty()
            || samples.len() > MAX_CLIP_FRAMES
        {
            return Err("The sound is empty or outside the supported rate or length.".into());
        }
        for sample in &mut samples {
            *sample = if sample.is_finite() {
                sample.clamp(-1., 1.)
            } else {
                0.
            };
        }
        Ok(Self {
            rate,
            samples: samples.into(),
        })
    }

    pub fn duration(&self) -> u32 {
        (self.samples.len() as u64 * 1000).div_ceil(self.rate as u64) as u32
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Sound {
    pub id: String,
    pub name: String,
    pub category: String,
    pub license: String,
    pub duration_ms: u32,
    pub volume: f32,
    pub start_ms: u32,
    pub end_ms: u32,
    pub fade_in_ms: u32,
    pub fade_out_ms: u32,
    pub looped: bool,
    pub favorite: bool,
    pub local: bool,
    pub cable: bool,
    pub hotkey: Option<String>,
}

impl Sound {
    pub fn new(id: String, name: String, category: String, license: String, duration: u32) -> Self {
        Self {
            id,
            name,
            category,
            license,
            duration_ms: duration,
            volume: 0.72,
            start_ms: 0,
            end_ms: duration,
            fade_in_ms: 0,
            fade_out_ms: 0,
            looped: false,
            favorite: false,
            local: true,
            cable: true,
            hotkey: None,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        let valid = |s: &str, limit| {
            !s.trim().is_empty() && s.chars().count() <= limit && !s.chars().any(char::is_control)
        };
        if self.id.is_empty()
            || self.id.len() > 64
            || !self
                .id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            || !valid(&self.name, 100)
            || !valid(&self.category, 64)
            || !valid(&self.license, 64)
            || self.hotkey.as_ref().is_some_and(|k| !valid(k, 64))
        {
            return Err("Sound metadata contains an invalid name, category or identifier.".into());
        }
        if self.start_ms >= self.end_ms
            || self.end_ms > self.duration_ms
            || self.fade_in_ms.saturating_add(self.fade_out_ms) > self.end_ms - self.start_ms
            || !self.volume.is_finite()
            || !(0. ..=1.5).contains(&self.volume)
        {
            return Err("Sound trim, fades or volume are out of range.".into());
        }
        Ok(())
    }
}

pub struct Playback {
    pub id: String,
    pub local: bool,
    pub cable: bool,
    samples: Arc<[f32]>,
    start: usize,
    end: usize,
    position: f64,
    increment: f64,
    attack: f64,
    release: f64,
    volume: f32,
    looped: bool,
    pub preview: bool,
}

impl Playback {
    pub fn prepare(
        sound: &Sound,
        clip: &Clip,
        output_rate: u32,
        preview: bool,
    ) -> Result<Self, String> {
        sound.validate()?;
        if sound.duration_ms != clip.duration() || !(8_000..=192_000).contains(&output_rate) {
            return Err("Sound metadata differs from the audio file.".into());
        }
        let frames = |ms| ms as f64 * clip.rate as f64 / 1000.;
        let start = (frames(sound.start_ms) as usize).min(clip.samples.len() - 1);
        let end = (frames(sound.end_ms).ceil() as usize)
            .min(clip.samples.len())
            .max(start + 1);
        Ok(Self {
            id: sound.id.clone(),
            samples: Arc::clone(&clip.samples),
            local: sound.local,
            cable: sound.cable && !preview,
            start,
            end,
            position: start as f64,
            increment: clip.rate as f64 / output_rate as f64,
            attack: frames(sound.fade_in_ms),
            release: frames(sound.fade_out_ms),
            volume: sound.volume,
            looped: sound.looped && !preview,
            preview,
        })
    }

    pub fn sample(&mut self) -> Option<f32> {
        if self.position >= self.end as f64 {
            if !self.looped {
                return None;
            }
            self.position = self.start as f64
                + (self.position - self.end as f64) % (self.end - self.start) as f64;
        }
        let position = self.position;
        let index = position as usize;
        let newer = self.samples[(index + 1).min(self.end - 1)];
        let x = self.samples[index] + (newer - self.samples[index]) * position.fract() as f32;
        let attack = if self.attack > 0. {
            ((position - self.start as f64) / self.attack).clamp(0., 1.)
        } else {
            1.
        };
        let release = if self.release > 0. {
            ((self.end as f64 - 1. - position) / self.release).clamp(0., 1.)
        } else {
            1.
        };
        self.position += self.increment;
        Some(x * self.volume * attack.min(release) as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn trimmed_loop_has_fades_and_correct_period() {
        let clip = Clip::from_samples(8000, vec![1.; 320]).unwrap();
        let mut sound = Sound::new(
            "loop".into(),
            "Loop".into(),
            "Test".into(),
            "MIT".into(),
            40,
        );
        sound.start_ms = 10;
        sound.end_ms = 20;
        sound.fade_in_ms = 3;
        sound.fade_out_ms = 3;
        sound.looped = true;
        let mut play = Playback::prepare(&sound, &clip, 8000, false).unwrap();
        let frames: Vec<_> = (0..160).map(|_| play.sample().unwrap()).collect();
        assert_eq!(&frames[..80], &frames[80..]);
        assert_eq!(frames[0], 0.);
        assert_eq!(frames[79], 0.);
        assert_eq!(frames[40], sound.volume);
    }

    #[test]
    fn board_roundtrip_and_rejects_trailing_data() {
        let clip = Clip::from_samples(8000, vec![0.4; 320]).unwrap();
        let sound = Sound::new(
            "save".into(),
            "Save".into(),
            "Test".into(),
            "MIT".into(),
            40,
        );
        let mut bytes = vec![];
        write_board(&mut bytes, [(sound, clip)]).unwrap();
        let out = read_board(Cursor::new(&bytes)).unwrap();
        assert_eq!(out[0].0.name, "Save");
        assert!((out[0].1.samples[1] - 0.4).abs() < 0.0001);
        bytes.push(42);
        assert!(read_board(Cursor::new(&bytes)).is_err());
    }
}
