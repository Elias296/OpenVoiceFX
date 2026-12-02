mod model_format;

use ort::{
    ep::{CUDA, ExecutionProvider},
    session::{Session, builder::GraphOptimizationLevel},
    value::TensorRef,
};
use rtrb::{Consumer, Producer, RingBuffer};
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::Duration,
};

const FRAME_RATE: usize = 16_000;
pub const MAX_MODEL_BYTES: usize = 64 * 1024 * 1024;
static RUNTIME: OnceLock<Result<(), String>> = OnceLock::new();

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DevicePreference {
    #[default]
    Auto,
    Cpu,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    #[default]
    Fast,
    Balanced,
    Smooth,
}

impl Quality {
    fn frames(self) -> usize {
        match self {
            Self::Fast => 512,
            Self::Balanced => 1024,
            Self::Smooth => 2048,
        }
    }

    pub fn latency_ms(self) -> f32 {
        self.frames() as f32 * 1000. / FRAME_RATE as f32
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Cpu,
    Cuda,
}

#[derive(Clone)]
pub struct Model {
    session: Arc<Mutex<Session>>,
    pub provider: Provider,
}

fn build(bytes: &[u8], cuda: bool) -> Result<Session, String> {
    let display = |e: &dyn std::fmt::Display| e.to_string();
    let mut builder = Session::builder()
        .map_err(|e| display(&e))?
        .with_intra_threads(1)
        .map_err(|e| display(&e))?
        .with_optimization_level(GraphOptimizationLevel::Level2)
        .map_err(|e| display(&e))?;
    if cuda {
        builder = builder
            .with_execution_providers([CUDA::default().build().error_on_failure()])
            .map_err(|e| display(&e))?;
    }
    builder.commit_from_memory(bytes).map_err(|e| display(&e))
}

impl Model {
    pub fn load(runtime: &Path, bytes: &[u8], device: DevicePreference) -> Result<Self, String> {
        if bytes.is_empty() || bytes.len() > MAX_MODEL_BYTES {
            return Err("The ONNX model is empty or too large.".into());
        }
        model_format::validate(bytes)?;
        if !runtime.is_absolute() || !runtime.is_file() {
            return Err("ONNX Runtime is missing. Install the optional CPU runtime and restart OpenVoiceFX.".into());
        }
        RUNTIME
            .get_or_init(|| {
                let config = ort::init_from(runtime)
                    .map_err(|e| format!("ONNX Runtime could not be opened: {e}"))?;
                config
                    .with_name("OpenVoiceFX")
                    .with_telemetry(false)
                    .commit();
                Ok(())
            })
            .clone()?;
        if device == DevicePreference::Auto
            && CUDA::default().is_available().unwrap_or(false)
            && let Ok(model) = Self::validated(bytes, true)
        {
            return Ok(model);
        }
        Self::validated(bytes, false)
    }

    fn validated(bytes: &[u8], cuda: bool) -> Result<Self, String> {
        let mut session = build(bytes, cuda)?;
        if session.inputs().len() != 1
            || session.inputs()[0].name() != "audio"
            || session.outputs().len() != 1
            || session.outputs()[0].name() != "converted"
        {
            return Err("Expected OpenVoiceFX Waveform v1 tensors audio and converted.".into());
        }
        for quality in [Quality::Fast, Quality::Balanced, Quality::Smooth] {
            let input = vec![0.; quality.frames()];
            let mut output = vec![0.; input.len()];
            infer(&mut session, &input, &mut output)?;
        }
        Ok(Self {
            session: Arc::new(Mutex::new(session)),
            provider: if cuda { Provider::Cuda } else { Provider::Cpu },
        })
    }

    pub fn convert(&self, input: &[f32]) -> Result<Vec<f32>, String> {
        if ![512, 1024, 2048].contains(&input.len()) {
            return Err("Unsupported inference block length.".into());
        }
        let mut output = vec![0.; input.len()];
        let mut session = self
            .session
            .lock()
            .map_err(|_| "The model session failed.")?;
        infer(&mut session, input, &mut output)?;
        Ok(output)
    }
}

fn infer(session: &mut Session, input: &[f32], output: &mut [f32]) -> Result<(), String> {
    let value =
        TensorRef::from_array_view(([1usize, input.len()], input)).map_err(|e| e.to_string())?;
    let result = session
        .run(ort::inputs!["audio" => value])
        .map_err(|e| format!("ONNX inference: {e}"))?;
    let value = result.get("converted").ok_or("Missing converted tensor.")?;
    let (shape, samples) = value
        .try_extract_tensor::<f32>()
        .map_err(|e| e.to_string())?;
    if shape.as_ref() != [1, input.len() as i64]
        || samples.len() != output.len()
        || samples.iter().any(|s| !s.is_finite())
    {
        return Err(
            "Model output must be a finite float32 waveform with the same length as its input."
                .into(),
        );
    }
    for (out, &sample) in output.iter_mut().zip(samples) {
        *out = sample.clamp(-1., 1.);
    }
    Ok(())
}

pub struct Inference {
    pub provider: Provider,
    pub quality: Quality,
    input: Producer<f32>,
    output: Consumer<f32>,
    quit: Arc<AtomicBool>,
    failed: Arc<AtomicBool>,
    pub drops: Arc<AtomicU64>,
    warmed: bool,
}

impl Inference {
    pub fn spawn(model: Model, quality: Quality, rate: u32) -> Result<Self, String> {
        let frames = quality.frames();
        let host_frames = (frames * rate as usize).div_ceil(FRAME_RATE);
        let capacity = host_frames * 4;
        let (input, receiver) = RingBuffer::new(capacity);
        let (sender, output) = RingBuffer::new(capacity);
        let provider = model.provider;
        let quit = Arc::new(AtomicBool::new(false));
        let failed = Arc::new(AtomicBool::new(false));
        let runner = Arc::clone(&quit);
        let fault = Arc::clone(&failed);
        thread::Builder::new()
            .name("ovfx-inference".into())
            .spawn(move || {
                run(model, frames, host_frames, receiver, sender, runner, fault);
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            provider,
            quality,
            input,
            output,
            quit,
            failed,
            drops: Arc::new(AtomicU64::new(0)),
            warmed: false,
        })
    }

    pub fn sample(&mut self, input: f32) -> f32 {
        if self.failed() {
            return 0.;
        }
        if self.input.push(input).is_err() {
            self.drops.fetch_add(1, Ordering::Relaxed);
        }
        match self.output.pop() {
            Ok(x) => {
                self.warmed = true;
                x
            }
            Err(_) => {
                if self.warmed {
                    self.drops.fetch_add(1, Ordering::Relaxed);
                }
                0.
            }
        }
    }

    pub fn failed(&self) -> bool {
        self.failed.load(Ordering::Relaxed)
    }
}

impl Drop for Inference {
    fn drop(&mut self) {
        self.quit.store(true, Ordering::Relaxed);
    }
}

fn run(
    model: Model,
    frames: usize,
    host_frames: usize,
    mut receiver: Consumer<f32>,
    mut sender: Producer<f32>,
    quit: Arc<AtomicBool>,
    failed: Arc<AtomicBool>,
) {
    let mut source = vec![0.; host_frames];
    let mut in_model = vec![0.; frames];
    let mut out_model = vec![0.; frames];
    let mut output = vec![0.; host_frames];
    let mut last_output = 0.;
    let seam = 16.min(host_frames);
    while !quit.load(Ordering::Relaxed) {
        if receiver.slots() < host_frames || sender.slots() < host_frames {
            thread::sleep(Duration::from_micros(450));
            continue;
        }
        for sample in &mut source {
            *sample = receiver.pop().unwrap_or(0.);
        }
        resample(&source, &mut in_model);
        let success = model
            .session
            .lock()
            .is_ok_and(|mut session| infer(&mut session, &in_model, &mut out_model).is_ok());
        if !success {
            failed.store(true, Ordering::Relaxed);
            break;
        }
        resample(&out_model, &mut output);
        for (i, sample) in output.iter_mut().take(seam).enumerate() {
            *sample = last_output + (*sample - last_output) * ((i + 1) as f32 / seam as f32);
        }
        last_output = output[host_frames - 1];
        for &sample in &output {
            let _ = sender.push(sample);
        }
    }
}

fn resample(input: &[f32], output: &mut [f32]) {
    let ratio = input.len() as f32 / output.len() as f32;
    for (i, sample) in output.iter_mut().enumerate() {
        let phase = i as f32 * ratio;
        let index = phase as usize;
        let next = (index + 1).min(input.len() - 1);
        *sample = input[index] + (input[next] - input[index]) * phase.fract();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn graphite_converts_original_signal_on_cpu() {
        let Some(runtime) = std::env::var_os("OVFX_TEST_ORT") else {
            return;
        };
        let model = Model::load(
            Path::new(&runtime),
            include_bytes!("../../../models/graphite.onnx"),
            DevicePreference::Cpu,
        )
        .unwrap();
        assert_eq!(model.provider, Provider::Cpu);
        let source: Vec<_> = (0..512).map(|i| (i as f32 * 0.06).sin() * 0.4).collect();
        let output = model.convert(&source).unwrap();
        assert!(
            output
                .iter()
                .zip(source)
                .map(|(a, b)| (a - b).abs())
                .sum::<f32>()
                > 10.
        );
    }
}
