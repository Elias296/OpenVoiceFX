use crate::{Clip, MAX_AUDIO_BYTES, MAX_CLIP_FRAMES};
use std::{
    fs::File,
    io::{Cursor, Read, Seek, Write},
    path::Path,
};
use symphonia::core::{
    audio::SampleBuffer,
    codecs::{CODEC_TYPE_NULL, DecoderOptions},
    errors::Error,
    formats::FormatOptions,
    io::{MediaSource, MediaSourceStream},
    meta::MetadataOptions,
    probe::Hint,
};

pub fn decode(path: &Path) -> Result<Clip, String> {
    let extension = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !["wav", "mp3", "ogg", "flac"].contains(&extension.as_str()) {
        return Err("Choose a WAV, MP3, OGG Vorbis or FLAC audio file.".into());
    }
    let file = File::open(path).map_err(|e| e.to_string())?;
    let metadata = file.metadata().map_err(|e| e.to_string())?;
    if !metadata.is_file() || metadata.len() > MAX_AUDIO_BYTES {
        return Err("Invalid audio file or file too large to import.".into());
    }
    read_source(Box::new(file), &extension)
}

pub fn decode_wav(bytes: &'static [u8]) -> Result<Clip, String> {
    read_source(Box::new(Cursor::new(bytes)), "wav")
}

fn read_source(source: Box<dyn MediaSource>, ext: &str) -> Result<Clip, String> {
    let mut hint = Hint::new();
    hint.with_extension(ext);
    let probe = symphonia::default::get_probe()
        .format(
            &hint,
            MediaSourceStream::new(source, Default::default()),
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| format!("Unable to read audio: {e}"))?;
    let mut format = probe.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or("The file contains no supported audio track.")?;
    let track_id = track.id;
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions { verify: true })
        .map_err(|e| e.to_string())?;
    let mut rate = None;
    let mut samples = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(format!("Invalid or damaged audio: {e}")),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = decoder
            .decode(&packet)
            .map_err(|e| format!("Could not decode audio: {e}"))?;
        let spec = *decoded.spec();
        let channels = spec.channels.count();
        if rate.is_some_and(|prev| prev != spec.rate)
            || channels == 0
            || channels > 32
            || !(8_000..=192_000).contains(&spec.rate)
            || decoded.capacity() > 262_144
        {
            return Err("Unsupported rate, channel count or decoded frame size.".into());
        }
        rate = Some(spec.rate);
        let mut buffer = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        buffer.copy_interleaved_ref(decoded);
        if samples.len() + buffer.samples().len() / channels > MAX_CLIP_FRAMES {
            return Err("Decoded sound exceeds the import size limit.".into());
        }
        samples.extend(
            buffer
                .samples()
                .chunks_exact(channels)
                .map(|frame| frame.iter().sum::<f32>() / channels as f32),
        );
    }
    if decoder.finalize().verify_ok == Some(false) {
        return Err("The decoded audio failed its integrity check.".into());
    }
    Clip::from_samples(rate.unwrap_or(0), samples)
}

pub fn write_wav(writer: impl Write + Seek, clip: &Clip) -> Result<(), String> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: clip.rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut wav = hound::WavWriter::new(writer, spec).map_err(|e| e.to_string())?;
    for &sample in clip.samples.iter() {
        wav.write_sample((sample.clamp(-1., 1.) * 32767.).round() as i16)
            .map_err(|e| e.to_string())?;
    }
    wav.finalize().map_err(|e| e.to_string())
}

pub(crate) fn read_exact<const N: usize>(source: &mut impl Read) -> Result<[u8; N], String> {
    let mut bytes = [0; N];
    source
        .read_exact(&mut bytes)
        .map_err(|e| format!("Incomplete board: {e}"))?;
    Ok(bytes)
}
