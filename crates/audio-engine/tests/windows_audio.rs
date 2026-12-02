#![cfg(windows)]

use audio_effects::factory_presets;
use audio_engine::{Controls, Engine};
use audio_routing::{Route, host, list_devices, resolve};
use cpal::{
    FromSample, SampleFormat, SizedSample, Stream,
    traits::{DeviceTrait, StreamTrait},
};
use soundboard::{Clip, Playback, Sound};
use std::{
    f32::consts::TAU,
    sync::{
        Arc,
        atomic::{AtomicU32, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

const PROBE_HZ: f32 = 997.;

#[derive(Default)]
struct Observed {
    samples: AtomicUsize,
    tone: AtomicU32,
}

fn capture<T>(device: &cpal::Device, config: cpal::StreamConfig) -> (Stream, Arc<Observed>)
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let result = Arc::new(Observed::default());
    let reader = Arc::clone(&result);
    let channels = config.channels as usize;
    let radians = TAU * PROBE_HZ / config.sample_rate as f32;
    let window = config.sample_rate as usize / 40;
    let (mut index, mut phase, mut sine, mut cosine) = (0, 0_f32, 0_f32, 0_f32);
    let stream = device
        .build_input_stream(
            config,
            move |data: &[T], _| {
                reader.samples.fetch_add(data.len(), Ordering::Relaxed);
                for frame in data.chunks_exact(channels) {
                    let sample = frame[0].to_sample::<f32>();
                    let (p, q) = phase.sin_cos();
                    sine += sample * p;
                    cosine += sample * q;
                    phase = (phase + radians).rem_euclid(TAU);
                    index += 1;
                    if index == window {
                        let amplitude = 2. * sine.hypot(cosine) / window as f32;
                        if amplitude.is_finite() {
                            reader
                                .tone
                                .fetch_max(amplitude.to_bits(), Ordering::Relaxed);
                        }
                        (index, sine, cosine) = (0, 0., 0.);
                    }
                }
            },
            |error| eprintln!("Capture stream: {error}"),
            None,
        )
        .unwrap();
    stream.play().unwrap();
    (stream, result)
}

fn watch(device: &cpal::Device, loopback: bool) -> (Stream, Arc<Observed>) {
    let format = if loopback {
        device.default_output_config()
    } else {
        device.default_input_config()
    }
    .unwrap();
    match format.sample_format() {
        SampleFormat::F32 => capture::<f32>(device, format.config()),
        SampleFormat::I16 => capture::<i16>(device, format.config()),
        SampleFormat::I32 => capture::<i32>(device, format.config()),
        SampleFormat::I24 => capture::<cpal::I24>(device, format.config()),
        other => panic!("Add a probe for {other} on this workstation"),
    }
}

fn probe_sound() -> (Sound, Clip) {
    let rate = 48000;
    let clip = Clip::from_samples(
        rate,
        (0..24_000)
            .map(|i| (i as f32 * (TAU * PROBE_HZ / rate as f32)).sin() * 0.09)
            .collect(),
    )
    .unwrap();
    let sound = Sound::new(
        "probe".into(),
        "Probe".into(),
        "Test".into(),
        "MIT".into(),
        clip.duration(),
    );
    (sound, clip)
}

fn wait_until(timeout: Duration, condition: impl Fn() -> bool) {
    let began = Instant::now();
    loop {
        if condition() {
            return;
        }
        assert!(
            began.elapsed() < timeout,
            "Timed out while waiting for the audio endpoint"
        );
        thread::sleep(Duration::from_millis(32));
    }
}

#[test]
#[ignore = "Opens the machine's physical microphone, emits a short quiet test signal and reads WASAPI loopback"]
fn records_physical_input_and_verifies_native_playback() {
    let host = host();
    let output = resolve(&host, None, false, true).unwrap();
    let route = Route {
        monitor: Some(output.id().unwrap().to_string()),
        ..Route::standard()
    };
    let (_stream, observed) = watch(&output, true);
    let mut engine = Engine::default();
    let voices = factory_presets().unwrap();
    engine
        .start(route, Controls::default(), &voices[0].effects, None, true)
        .unwrap();
    wait_until(Duration::from_secs(3), || {
        let snapshot = engine.snapshot();
        snapshot.capturing
            && snapshot.block_frames.is_some()
            && snapshot.input_block_frames.is_some()
    });
    engine.record().unwrap();
    let (sound, clip) = probe_sound();
    engine
        .play(Playback::prepare(&sound, &clip, 48_000, false).unwrap())
        .unwrap();
    wait_until(Duration::from_secs(3), || {
        f32::from_bits(observed.tone.load(Ordering::Relaxed)) > 0.012
    });
    thread::sleep(Duration::from_millis(320));
    let recording = engine.finish_record().unwrap();
    assert!(recording.samples.len() > 9_600);
    let final_state = engine.snapshot();
    eprintln!(
        "WASAPI capture: {} frames, playback loopback: {} samples, 997 Hz amplitude {:.3}, latency estimate {:.2} ms, DSP block {:.3} ms, callback misses {}",
        recording.samples.len(),
        observed.samples.load(Ordering::Relaxed),
        f32::from_bits(observed.tone.load(Ordering::Relaxed)),
        final_state.latency_ms.unwrap_or_default(),
        final_state.dsp_ms.unwrap_or_default(),
        final_state.xruns
    );
    engine.stop();
    assert!(!engine.snapshot().capturing);
}

#[test]
#[ignore = "Needs a VB-CABLE or Steam Streaming Microphone endpoint pair"]
fn virtual_route_delivers_signal_to_a_second_capture_client() {
    let devices = list_devices().unwrap();
    let cable = devices
        .cables
        .first()
        .expect("No supported virtual endpoint pair is installed");
    let host = host();
    let capture = resolve(&host, Some(&cable.capture), true, false).unwrap();
    let (_stream, observed) = watch(&capture, false);
    let mut engine = Engine::default();
    let route = Route {
        cable: Some(cable.playback.clone()),
        ..Route::standard()
    };
    engine
        .start(route, Controls::default(), &[], None, false)
        .unwrap();
    let (mut sound, clip) = probe_sound();
    sound.local = false;
    engine
        .play(Playback::prepare(&sound, &clip, 48_000, false).unwrap())
        .unwrap();
    wait_until(Duration::from_secs(4), || {
        f32::from_bits(observed.tone.load(Ordering::Relaxed)) > 0.012
    });
    assert!(engine.snapshot().cable_open);
    eprintln!(
        "External virtual capture via {} verified at 997 Hz with amplitude {:.3}",
        cable.name,
        f32::from_bits(observed.tone.load(Ordering::Relaxed))
    );
}
