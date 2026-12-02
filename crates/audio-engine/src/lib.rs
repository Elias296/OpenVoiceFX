mod io;
mod meter;
mod mixer;
mod pipeline;

use audio_effects::{Chain, Effect};
use audio_routing::Route;
pub use mixer::{Channel, Mix};
use serde::Serialize;
use soundboard::{Clip, Playback};
use std::{
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, SyncSender},
    },
    thread::{self, JoinHandle},
    time::Duration,
};
use voice_conversion::{Model, Provider, Quality};

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub running: bool,
    pub capturing: bool,
    pub cable_open: bool,
    pub input_name: Option<String>,
    pub output_name: Option<String>,
    pub cable_name: Option<String>,
    pub sample_rate: Option<u32>,
    pub block_frames: Option<usize>,
    pub input_block_frames: Option<usize>,
    pub latency_ms: Option<f32>,
    pub dsp_ms: Option<f32>,
    pub xruns: u64,
    pub levels: [f32; 6],
    pub wave: Vec<f32>,
    pub spectrum: Vec<f32>,
    pub playing: Vec<String>,
    pub recording: bool,
    pub recording_ms: u32,
    pub feedback_guard: bool,
    pub provider: Option<Provider>,
    pub model_drops: u64,
    pub error: Option<String>,
}

#[derive(Clone, Default)]
pub struct Controls {
    pub muted: bool,
    pub bypass: bool,
    pub monitoring: bool,
    pub mix: Mix,
}

#[derive(Clone)]
pub struct ModelConfig {
    pub model: Model,
    pub pitch: f32,
    pub quality: Quality,
}

enum Message {
    Controls(Controls),
    Chain(Chain),
    Model(Option<ModelConfig>),
    Play(Playback),
    StopSound(String),
    StopAll,
    Record,
    FinishRecord(SyncSender<Result<Clip, String>>),
    CancelRecord,
    Quit,
}

struct Live {
    tx: SyncSender<Message>,
    thread: JoinHandle<()>,
    snapshot: Arc<Mutex<Snapshot>>,
    route: Route,
}

pub const MAX_ACTIVE_SOUNDS: usize = 96;

#[derive(Default)]
pub struct Engine {
    live: Option<Live>,
}

impl Engine {
    pub fn snapshot(&self) -> Snapshot {
        self.live
            .as_ref()
            .and_then(|live| live.snapshot.lock().ok().map(|view| view.clone()))
            .unwrap_or_default()
    }

    pub fn start(
        &mut self,
        route: Route,
        controls: Controls,
        effects: &[Effect],
        model: Option<ModelConfig>,
        capture: bool,
    ) -> Result<(), String> {
        route.validate()?;
        controls.mix.validate()?;
        let chain = Chain::new(route.sample_rate, effects)?;
        self.stop();
        let state = Arc::new(Mutex::new(Snapshot::default()));
        let snapshot = Arc::clone(&state);
        let (tx, rx) = mpsc::sync_channel(128);
        let (ready, result) = mpsc::sync_channel(1);
        let requested = route.clone();
        let thread = thread::Builder::new()
            .name("ovfx-dsp".into())
            .spawn(move || {
                match pipeline::Pipeline::open(requested, controls, chain, model, capture) {
                    Ok(mut pipeline) => {
                        pipeline.publish(&snapshot);
                        let _ = ready.send(Ok(()));
                        pipeline.run(rx, snapshot);
                    }
                    Err(error) => {
                        let _ = ready.send(Err(error));
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        match result.recv() {
            Ok(Ok(())) => {
                self.live = Some(Live {
                    tx,
                    thread,
                    snapshot: state,
                    route,
                });
                Ok(())
            }
            Ok(Err(err)) => {
                let _ = thread.join();
                Err(err)
            }
            Err(_) => {
                let _ = thread.join();
                Err("The Windows audio worker stopped during startup.".into())
            }
        }
    }

    pub fn stop(&mut self) {
        if let Some(live) = self.live.take() {
            let _ = live.tx.send(Message::Quit);
            live.thread.thread().unpark();
            let _ = live.thread.join();
        }
    }

    fn send(&self, action: Message) -> Result<(), String> {
        let live = self.live.as_ref().ok_or("Start audio first.")?;
        live.tx
            .try_send(action)
            .map_err(|e| format!("The audio worker is unavailable: {e}"))?;
        live.thread.thread().unpark();
        Ok(())
    }

    pub fn controls(&self, controls: Controls) -> Result<(), String> {
        controls.mix.validate()?;
        if self.snapshot().running {
            self.send(Message::Controls(controls))?;
        }
        Ok(())
    }

    pub fn chain(&self, effects: &[Effect]) -> Result<(), String> {
        if let Some(live) = &self.live
            && self.snapshot().running
        {
            self.send(Message::Chain(Chain::new(live.route.sample_rate, effects)?))?;
        }
        Ok(())
    }

    pub fn model(&self, model: Option<ModelConfig>) -> Result<(), String> {
        if self.snapshot().running {
            self.send(Message::Model(model))?;
        }
        Ok(())
    }

    pub fn play(&self, sound: Playback) -> Result<(), String> {
        if self.snapshot().playing.len() >= MAX_ACTIVE_SOUNDS {
            return Err("The current output is busy. Stop a sound before playing more.".into());
        }
        self.send(Message::Play(sound))
    }
    pub fn stop_sound(&self, id: String) -> Result<(), String> {
        if self.snapshot().running {
            self.send(Message::StopSound(id))?;
        }
        Ok(())
    }
    pub fn stop_all(&self) -> Result<(), String> {
        if self.snapshot().running {
            self.send(Message::StopAll)?;
        }
        Ok(())
    }
    pub fn record(&self) -> Result<(), String> {
        if !self.snapshot().capturing {
            return Err("Start the microphone before recording.".into());
        }
        self.send(Message::Record)
    }
    pub fn finish_record(&self) -> Result<Clip, String> {
        let (send, receive): (_, Receiver<Result<Clip, String>>) = mpsc::sync_channel(1);
        self.send(Message::FinishRecord(send))?;
        receive
            .recv_timeout(Duration::from_secs(3))
            .map_err(|_| "The audio worker did not return the recording.")?
    }
    pub fn cancel_record(&self) -> Result<(), String> {
        self.send(Message::CancelRecord)
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.stop();
    }
}
