use crate::{
    Controls, MAX_ACTIVE_SOUNDS, Message, ModelConfig, Snapshot,
    io::{Input, Output},
    meter::Meter,
    mixer::Guard,
};
use audio_effects::{Chain, Effect, Kind};
use audio_routing::Route;
use cpal::traits::DeviceTrait;
use soundboard::{Clip, Playback};
use std::{
    sync::{
        Arc, Mutex,
        atomic::Ordering,
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};
use voice_conversion::Inference;

const QUANTUM: usize = 64;
const PUBLISH: Duration = Duration::from_millis(52);
const WAIT: Duration = Duration::from_micros(1100);

pub struct Pipeline {
    input: Option<Input>,
    local: Output,
    cable: Option<Output>,
    fault: Receiver<String>,
    model: Option<Inference>,
    pitch: Option<Chain>,
    chain: Chain,
    controls: Controls,
    rate: u32,
    buffer: usize,
    voices: Vec<Playback>,
    recording: Option<Vec<f32>>,
    envelope: [f32; 6],
    feedback_frames: u32,
    feedback_guard: bool,
    meter: Meter,
    limits: [Guard; 2],
    work_ms: f32,
    fault_text: Option<String>,
}

impl Pipeline {
    pub fn open(
        route: Route,
        controls: Controls,
        chain: Chain,
        model: Option<ModelConfig>,
        capture: bool,
    ) -> Result<Self, String> {
        let host = audio_routing::host();
        let (send, fault) = mpsc::sync_channel(4);
        let monitor = audio_routing::resolve(&host, route.monitor.as_deref(), false, true)?;
        let cable_device = route
            .cable
            .as_ref()
            .map(|id| audio_routing::resolve(&host, Some(id), false, false))
            .transpose()?;
        let input_device = if capture {
            Some(audio_routing::resolve(
                &host,
                route.input.as_deref(),
                true,
                true,
            )?)
        } else {
            None
        };
        let monitor_id = monitor.id().map_err(|e| e.to_string())?.to_string();
        if route.cable.as_ref() == Some(&monitor_id) {
            return Err("The monitoring output and cable must be different devices.".into());
        }
        if let Some(input) = &input_device {
            let input_id = input.id().map_err(|e| e.to_string())?.to_string();
            if audio_routing::list_devices()?.cables.iter().any(|pair| {
                pair.capture == input_id
                    && (pair.playback == monitor_id || route.cable.as_ref() == Some(&pair.playback))
            }) {
                return Err("The cable output cannot be used as its own microphone.".into());
            }
        }
        let rate = route.sample_rate;
        let local = Output::open(&monitor, rate, route.buffer_size, false, send.clone())?;
        let cable = cable_device
            .as_ref()
            .map(|d| Output::open(d, rate, route.buffer_size, true, send.clone()))
            .transpose()?;
        let input = input_device
            .as_ref()
            .map(|d| Input::open(d, rate, route.buffer_size, send))
            .transpose()?;
        let mut processor = Self {
            input,
            local,
            cable,
            fault,
            model: None,
            pitch: None,
            chain,
            controls,
            rate,
            buffer: route.buffer_size as usize,
            voices: Vec::with_capacity(MAX_ACTIVE_SOUNDS),
            recording: None,
            envelope: [0.; 6],
            feedback_frames: 0,
            feedback_guard: false,
            meter: Meter::new(),
            limits: Default::default(),
            work_ms: 0.,
            fault_text: None,
        };
        processor.set_model(model)?;
        if let Some(stream) = &processor.input {
            stream.play()?;
        }
        processor.local.play()?;
        if let Some(stream) = &processor.cable {
            stream.play()?;
        }
        Ok(processor)
    }

    pub fn run(mut self, inbox: Receiver<Message>, snapshot: Arc<Mutex<Snapshot>>) {
        let mut last_ui = Instant::now();
        let mut last_payload = Instant::now();
        'worker: loop {
            for _ in 0..64 {
                match inbox.try_recv() {
                    Ok(Message::Quit) | Err(TryRecvError::Disconnected) => break 'worker,
                    Ok(message) => self.respond(message),
                    Err(TryRecvError::Empty) => break,
                }
            }
            if self.input.is_some() || !self.voices.is_empty() {
                last_payload = Instant::now();
            }
            if last_payload.elapsed() >= Duration::from_secs(3) {
                break;
            }
            if let Ok(error) = self.fault.try_recv() {
                self.fault_text = Some(error);
                break;
            }
            if self.model.as_ref().is_some_and(|model| model.failed()) {
                self.model = None;
                self.pitch = None;
                self.controls.muted = true;
                self.fault_text = Some("ONNX inference stopped. The microphone was muted. Select a different model or switch AI off.".into());
            }
            let block = self.local.pulse.frames.load(Ordering::Relaxed);
            let block_in_engine = (block * self.rate as usize).div_ceil(self.local.rate as usize);
            let target = (block_in_engine + 2 * QUANTUM)
                .max(self.buffer + QUANTUM)
                .clamp(QUANTUM * 3, 4096);
            let pending = self.local.pending();
            if pending < target && self.local.queue.slots() >= QUANTUM {
                let then = Instant::now();
                self.block();
                self.work_ms = self.work_ms * 0.95 + then.elapsed().as_secs_f32() * 50.;
            } else {
                thread::park_timeout(WAIT);
            }
            if last_ui.elapsed() >= PUBLISH {
                self.publish(&snapshot);
                last_ui = Instant::now();
            }
        }
        if let Ok(mut view) = snapshot.lock() {
            *view = Snapshot {
                error: self.fault_text,
                ..Snapshot::default()
            };
        }
    }

    fn respond(&mut self, message: Message) {
        match message {
            Message::Controls(controls) => {
                if controls.monitoring != self.controls.monitoring {
                    self.feedback_frames = 0;
                    self.feedback_guard = false;
                }
                self.controls = controls;
            }
            Message::Chain(chain) => self.chain = chain,
            Message::Model(model) => {
                self.fault_text = self.set_model(model).err();
            }
            Message::Play(voice) => {
                if voice.preview {
                    self.voices.retain(|v| !v.preview);
                }
                if self.voices.len() < MAX_ACTIVE_SOUNDS {
                    self.voices.push(voice);
                }
            }
            Message::StopSound(id) => self.voices.retain(|v| v.id != id),
            Message::StopAll => self.voices.clear(),
            Message::Record => {
                if self.input.is_some() && self.recording.is_none() {
                    let limit = self.recording_limit();
                    self.recording = Some(Vec::with_capacity(limit));
                }
            }
            Message::FinishRecord(sender) => {
                let recording = self
                    .recording
                    .take()
                    .ok_or_else(|| "No recording is in progress.".into())
                    .and_then(|samples| Clip::from_samples(self.rate, samples));
                let _ = sender.try_send(recording);
            }
            Message::CancelRecord => self.recording = None,
            Message::Quit => {}
        }
    }

    fn recording_limit(&self) -> usize {
        (self.rate as usize * 300).min(soundboard::MAX_CLIP_FRAMES)
    }

    fn set_model(&mut self, config: Option<ModelConfig>) -> Result<(), String> {
        let Some(config) = config else {
            self.model = None;
            self.pitch = None;
            return Ok(());
        };
        let pitch = Chain::new(
            self.rate,
            &[Effect {
                kind: Kind::Pitch,
                enabled: true,
                values: [config.pitch, 0., 0., 0.],
            }],
        )?;
        self.model = Some(Inference::spawn(config.model, config.quality, self.rate)?);
        self.pitch = Some(pitch);
        Ok(())
    }

    fn block(&mut self) {
        let gain = self
            .controls
            .mix
            .plan(self.controls.bypass, self.model.is_some());
        if let Some(input) = &mut self.input {
            let actual = input.pulse.frames.load(Ordering::Relaxed);
            input.queue.prepare(actual.max(QUANTUM) + QUANTUM, true);
        }
        let record_limit = self.recording_limit();
        for _ in 0..QUANTUM {
            let incoming = self
                .input
                .as_mut()
                .and_then(|input| input.queue.read())
                .unwrap_or_default();
            if let Some(buffer) = &mut self.recording
                && buffer.len() < record_limit
            {
                buffer.push(if self.controls.muted { 0. } else { incoming });
            }
            let raw = if self.controls.muted {
                0.
            } else {
                incoming * gain.input
            };
            let classical = if self.controls.muted || gain.classic <= 0. {
                0.
            } else {
                self.chain.process(raw) * gain.classic
            };
            let mut neural = 0.;
            if let (Some(model), Some(pitch)) = (&mut self.model, &mut self.pitch) {
                let modeled = model.sample(pitch.process(raw));
                if !self.controls.muted {
                    neural = modeled * gain.ai;
                }
            }
            let voice = (if gain.dry { raw } else { 0. }) + classical + neural;
            let (mut local_sound, mut cable_sound, mut preview) = (0., 0., 0.);
            self.voices.retain_mut(|sound| {
                let Some(sample) = sound.sample() else {
                    return false;
                };
                if sound.preview {
                    preview += sample;
                } else {
                    if sound.local {
                        local_sound += sample * gain.sound;
                    }
                    if sound.cable {
                        cable_sound += sample * gain.sound;
                    }
                }
                true
            });
            if self.controls.monitoring && raw.abs() > 0.82 && voice.abs() > 0.30 {
                self.feedback_frames = self.feedback_frames.saturating_add(5);
                self.feedback_guard |= self.feedback_frames > self.rate;
            } else {
                self.feedback_frames = self.feedback_frames.saturating_sub(1);
            }
            let monitored = if self.controls.monitoring && !self.feedback_guard {
                voice
            } else {
                0.
            };
            let local = self.limits[0].process((monitored + local_sound + preview) * gain.monitor);
            let sent = if self.cable.is_some() {
                self.limits[1].process((voice + cable_sound) * gain.cable)
            } else {
                0.
            };
            let _ = self.local.queue.push(local);
            if let Some(cable) = &mut self.cable {
                let _ = cable.queue.push(sent);
            }
            self.meter.write(raw);
            let phases = [
                raw,
                classical,
                neural,
                local_sound.abs().max(cable_sound.abs()),
                local,
                sent,
            ];
            for (env, sample) in self.envelope.iter_mut().zip(phases) {
                *env = (*env * 0.99988).max(sample.abs()).clamp(0., 1.);
            }
        }
    }

    pub(super) fn publish(&mut self, state: &Mutex<Snapshot>) {
        let Ok(mut ui) = state.try_lock() else {
            return;
        };
        ui.running = true;
        ui.capturing = self.input.is_some();
        ui.cable_open = self.cable.is_some();
        if ui.output_name.is_none() {
            ui.input_name = self.input.as_ref().map(|s| s.name.clone());
            ui.output_name = Some(self.local.name.clone());
            ui.cable_name = self.cable.as_ref().map(|s| s.name.clone());
        }
        ui.sample_rate = Some(self.rate);
        let frame_time = |rate| 1000. / rate as f32;
        let local_samples = self.local.pulse.frames.load(Ordering::Relaxed);
        ui.block_frames = (local_samples > 0).then_some(local_samples);
        ui.input_block_frames = self
            .input
            .as_ref()
            .map(|s| s.pulse.frames.load(Ordering::Relaxed))
            .filter(|&frames| frames > 0);
        let capture_ms = self
            .input
            .as_ref()
            .zip(ui.input_block_frames)
            .map(|(stream, frames)| frames as f32 * frame_time(stream.rate))
            .unwrap_or(0.);
        ui.latency_ms = (local_samples > 0).then(|| {
            capture_ms
                + self.local.pending() as f32 * frame_time(self.rate)
                + local_samples as f32 * frame_time(self.local.rate)
                + self
                    .model
                    .as_ref()
                    .filter(|_| !self.controls.bypass)
                    .map(|m| m.quality.latency_ms())
                    .unwrap_or_default()
        });
        ui.dsp_ms = Some(self.work_ms);
        let xruns = self.local.pulse.xruns.load(Ordering::Relaxed);
        ui.xruns = xruns
            + self
                .input
                .as_ref()
                .map_or(0, |x| x.pulse.xruns.load(Ordering::Relaxed))
            + self
                .cable
                .as_ref()
                .map_or(0, |x| x.pulse.xruns.load(Ordering::Relaxed));
        ui.levels = self.envelope;
        ui.playing.clear();
        ui.playing.extend(
            self.voices
                .iter()
                .filter(|s| !s.preview)
                .map(|s| s.id.clone()),
        );
        ui.recording = self.recording.is_some();
        ui.recording_ms = self
            .recording
            .as_ref()
            .map_or(0, |x| (x.len() as u64 * 1000 / self.rate as u64) as u32);
        ui.feedback_guard = self.feedback_guard;
        ui.provider = self.model.as_ref().map(|m| m.provider);
        ui.model_drops = self
            .model
            .as_ref()
            .map_or(0, |m| m.drops.load(Ordering::Relaxed));
        ui.error.clone_from(&self.fault_text);
        let Snapshot { wave, spectrum, .. } = &mut *ui;
        self.meter.read(wave, spectrum);
    }
}
