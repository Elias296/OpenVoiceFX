use crate::{Clip, MAX_CLIP_FRAMES, Sound, media::read_exact};
use std::{
    collections::HashSet,
    io::{Read, Write},
};

const HEADER: &[u8; 8] = b"OVFXB001";
const MAX_MANIFEST: usize = 4 * 1024 * 1024;
const MAX_BOARD_FRAMES: usize = 60_000_000;

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    sound: Sound,
    rate: u32,
    frames: usize,
}

type Item = (Sound, Clip);

fn validate_entries(entries: &[Entry]) -> Result<(), String> {
    let mut frames = 0usize;
    let mut unique = HashSet::new();
    for entry in entries {
        entry.sound.validate()?;
        if !(8000..=192_000).contains(&entry.rate)
            || entry.frames == 0
            || entry.frames > MAX_CLIP_FRAMES
            || (entry.frames as u64 * 1000).div_ceil(entry.rate as u64) as u32
                != entry.sound.duration_ms
            || !unique.insert(&entry.sound.id)
        {
            return Err("Soundboard contains inconsistent or duplicate entries.".into());
        }
        frames = frames.saturating_add(entry.frames);
        if frames > MAX_BOARD_FRAMES {
            return Err("The board file exceeds its decoded data budget.".into());
        }
    }
    Ok(())
}

pub fn write_board(
    mut target: impl Write,
    sounds: impl IntoIterator<Item = Item>,
) -> Result<(), String> {
    let (entries, clips): (Vec<_>, Vec<_>) = sounds
        .into_iter()
        .map(|(sound, clip)| {
            (
                Entry {
                    sound,
                    rate: clip.rate,
                    frames: clip.samples.len(),
                },
                clip,
            )
        })
        .unzip();
    validate_entries(&entries)?;
    let manifest = serde_json::to_vec(&entries).map_err(|e| e.to_string())?;
    if manifest.len() > MAX_MANIFEST {
        return Err("Board manifest is too large.".into());
    }
    let io = |e: std::io::Error| e.to_string();
    target.write_all(HEADER).map_err(io)?;
    target
        .write_all(&(manifest.len() as u32).to_le_bytes())
        .map_err(io)?;
    target.write_all(&manifest).map_err(io)?;
    let mut bytes = [0u8; 4096];
    for clip in clips {
        for samples in clip.samples.chunks(bytes.len() / 2) {
            for (dst, &src) in bytes.chunks_exact_mut(2).zip(samples.iter()) {
                dst.copy_from_slice(&((src * 32767.).round() as i16).to_le_bytes());
            }
            target.write_all(&bytes[..samples.len() * 2]).map_err(io)?;
        }
    }
    Ok(())
}

pub fn read_board(mut input: impl Read) -> Result<Vec<Item>, String> {
    if &read_exact::<8>(&mut input)? != HEADER {
        return Err("Unsupported soundboard format.".into());
    }
    let length = u32::from_le_bytes(read_exact(&mut input)?) as usize;
    if length > MAX_MANIFEST {
        return Err("Board manifest is too large.".into());
    }
    let mut manifest = vec![0; length];
    input.read_exact(&mut manifest).map_err(|e| e.to_string())?;
    let entries: Vec<Entry> = serde_json::from_slice(&manifest).map_err(|e| e.to_string())?;
    validate_entries(&entries)?;
    let mut board = Vec::with_capacity(entries.len());
    let mut bytes = [0u8; 4096];
    for item in entries {
        let mut samples = Vec::with_capacity(item.frames);
        while samples.len() < item.frames {
            let count = (item.frames - samples.len()).min(bytes.len() / 2);
            let block = &mut bytes[..count * 2];
            input.read_exact(block).map_err(|e| e.to_string())?;
            samples.extend(
                block
                    .chunks_exact(2)
                    .map(|x| i16::from_le_bytes([x[0], x[1]]) as f32 / 32767.),
            );
        }
        board.push((item.sound, Clip::from_samples(item.rate, samples)?));
    }
    if input.read(&mut bytes[..1]).map_err(|e| e.to_string())? > 0 {
        return Err("Unexpected data after the soundboard entries.".into());
    }
    Ok(board)
}
