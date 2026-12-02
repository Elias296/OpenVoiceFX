use cpal::{
    BufferSize, Device, ErrorKind, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, StreamTrait},
};
use rtrb::{Consumer, Producer, RingBuffer};
use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, AtomicUsize, Ordering},
        mpsc::SyncSender,
    },
    thread::Thread,
    time::Duration,
};

pub const CAPACITY: usize = 16_384;
const INIT_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct Pulse {
    pub frames: AtomicUsize,
    pub xruns: AtomicU64,
}

pub struct Input {
    pub name: String,
    pub rate: u32,
    pub pulse: Arc<Pulse>,
    pub queue: Resampler,
    stream: Stream,
}

pub struct Output {
    pub name: String,
    pub rate: u32,
    pub pulse: Arc<Pulse>,
    pub queue: Producer<f32>,
    stream: Stream,
}

macro_rules! samples {
    ($format:expr, $function:ident, $($arg:expr),+ $(,)?) => {
        match $format {
            SampleFormat::F32 => $function::<f32>($($arg),+),
            SampleFormat::F64 => $function::<f64>($($arg),+),
            SampleFormat::I8 => $function::<i8>($($arg),+),
            SampleFormat::I16 => $function::<i16>($($arg),+),
            SampleFormat::I24 => $function::<cpal::I24>($($arg),+),
            SampleFormat::I32 => $function::<i32>($($arg),+),
            SampleFormat::I64 => $function::<i64>($($arg),+),
            SampleFormat::U8 => $function::<u8>($($arg),+),
            SampleFormat::U16 => $function::<u16>($($arg),+),
            SampleFormat::U24 => $function::<cpal::U24>($($arg),+),
            SampleFormat::U32 => $function::<u32>($($arg),+),
            SampleFormat::U64 => $function::<u64>($($arg),+),
            _ => Err("The device uses a non-PCM sample format.".into())
        }
    };
}

impl Input {
    pub fn open(
        device: &Device,
        rate: u32,
        buffer: u32,
        faults: SyncSender<String>,
    ) -> Result<Self, String> {
        let name = device
            .description()
            .map_err(|e| e.to_string())?
            .name()
            .to_owned();
        let (config, format) = audio_routing::configure(device, true, rate, buffer)?;
        let build = |c| samples!(format, build_input, device, c, faults.clone());
        let (stream, pulse, queue) = build(config).or_else(|error| {
            if buffer == 0 {
                Err(error)
            } else {
                build(StreamConfig {
                    buffer_size: BufferSize::Default,
                    ..config
                })
            }
        })?;
        Ok(Self {
            name,
            rate: config.sample_rate,
            pulse,
            queue: Resampler::new(queue, config.sample_rate as f64 / rate as f64),
            stream,
        })
    }

    pub fn play(&self) -> Result<(), String> {
        self.stream.play().map_err(|e| format!("Microphone: {e}"))
    }
}

impl Output {
    pub fn open(
        device: &Device,
        rate: u32,
        buffer: u32,
        secondary: bool,
        faults: SyncSender<String>,
    ) -> Result<Self, String> {
        let name = device
            .description()
            .map_err(|e| e.to_string())?
            .name()
            .to_owned();
        let (config, format) = audio_routing::configure(device, false, rate, buffer)?;
        let worker = std::thread::current();
        let build = |c| {
            samples!(
                format,
                build_output,
                device,
                c,
                rate,
                secondary,
                faults.clone(),
                worker.clone()
            )
        };
        let (stream, pulse, queue) = build(config).or_else(|error| {
            if buffer == 0 {
                Err(error)
            } else {
                build(StreamConfig {
                    buffer_size: BufferSize::Default,
                    ..config
                })
            }
        })?;
        Ok(Self {
            name,
            rate: config.sample_rate,
            pulse,
            queue,
            stream,
        })
    }

    pub fn play(&self) -> Result<(), String> {
        self.stream
            .play()
            .map_err(|e| format!("{}: {e}", self.name))
    }
    pub fn pending(&self) -> usize {
        CAPACITY - self.queue.slots()
    }
}

fn build_input<T>(
    device: &Device,
    config: StreamConfig,
    faults: SyncSender<String>,
) -> Result<(Stream, Arc<Pulse>, Consumer<f32>), String>
where
    T: SizedSample,
    f32: cpal::FromSample<T>,
{
    let size = config.channels as usize;
    let (mut send, receive) = RingBuffer::new(CAPACITY);
    let pulse = Arc::new(Pulse::default());
    let stats = Arc::clone(&pulse);
    let recoveries = Arc::clone(&pulse);
    let stream = device
        .build_input_stream(
            config,
            move |data: &[T], _| {
                stats.frames.store(data.len() / size, Ordering::Relaxed);
                for frame in data.chunks_exact(size) {
                    let sample =
                        frame.iter().map(|x| x.to_sample::<f32>()).sum::<f32>() / size as f32;
                    let sample = if sample.is_finite() {
                        sample.clamp(-1., 1.)
                    } else {
                        0.
                    };
                    if send.push(sample).is_err() {
                        stats.xruns.fetch_add(1, Ordering::Relaxed);
                        break;
                    }
                }
            },
            move |e| stream_error(e, "Microphone", &recoveries, &faults),
            Some(INIT_TIMEOUT),
        )
        .map_err(|e| format!("Microphone: {e}"))?;
    Ok((stream, pulse, receive))
}

fn build_output<T>(
    device: &Device,
    config: StreamConfig,
    rate: u32,
    secondary: bool,
    faults: SyncSender<String>,
    worker: Thread,
) -> Result<(Stream, Arc<Pulse>, Producer<f32>), String>
where
    T: SizedSample + cpal::FromSample<f32>,
{
    let size = config.channels as usize;
    let (send, receive) = RingBuffer::new(CAPACITY);
    let pulse = Arc::new(Pulse::default());
    let stats = Arc::clone(&pulse);
    let recoveries = Arc::clone(&pulse);
    let mut resample = Resampler::new(receive, rate as f64 / config.sample_rate as f64);
    let stream = device
        .build_output_stream(
            config,
            move |data: &mut [T], _| {
                let count = data.len() / size;
                stats.frames.store(count, Ordering::Relaxed);
                let wanted = ((count as f64 * resample.nominal).ceil() as usize + 8).max(64);
                resample.prepare(wanted, secondary);
                let mut missed = false;
                for frame in data.chunks_exact_mut(size) {
                    let sample = resample.read();
                    missed |= sample.is_none();
                    frame.fill(T::from_sample(sample.unwrap_or(0.)));
                }
                if missed && resample.has_run {
                    stats.xruns.fetch_add(1, Ordering::Relaxed);
                }
                if !secondary {
                    worker.unpark();
                }
            },
            move |e| stream_error(e, "Output", &recoveries, &faults),
            Some(INIT_TIMEOUT),
        )
        .map_err(|e| format!("Output: {e}"))?;
    Ok((stream, pulse, send))
}

fn stream_error(error: cpal::Error, source: &str, pulse: &Pulse, faults: &SyncSender<String>) {
    if error.kind() == ErrorKind::Xrun {
        // WASAPI can report a packet discontinuity at start or after a busy period.
        // Its callback remains available, so keep the stream and count the gap.
        pulse.xruns.fetch_add(1, Ordering::Relaxed);
    } else {
        let _ = faults.try_send(format!("{source} stream: {error}"));
    }
}

pub struct Resampler {
    source: Consumer<f32>,
    pub nominal: f64,
    has_run: bool,
    primed: bool,
    next: f32,
    last: f32,
    phase: f64,
    increment: f64,
}

impl Resampler {
    pub fn new(source: Consumer<f32>, nominal: f64) -> Self {
        Self {
            source,
            nominal,
            has_run: false,
            primed: false,
            next: 0.,
            last: 0.,
            phase: 0.,
            increment: nominal,
        }
    }

    pub fn prepare(&mut self, wanted: usize, adaptive: bool) {
        let available = self.source.slots();
        if available > 4 * wanted.max(300) {
            for _ in 0..(available - 2 * wanted) {
                let _ = self.source.pop();
            }
            self.primed = false;
        }
        if !self.primed && available >= wanted {
            self.last = self.source.pop().unwrap_or(0.);
            self.next = self.source.pop().unwrap_or(0.);
            self.phase = 0.;
            self.primed = true;
        }
        let correction = if adaptive {
            ((available as f64 / wanted as f64) - 1.15).clamp(-1., 1.) * 0.007
        } else {
            0.
        };
        self.increment = self.nominal * (1. + correction);
    }

    pub fn read(&mut self) -> Option<f32> {
        if !self.primed {
            return None;
        }
        while self.phase >= 1. {
            let Ok(new) = self.source.pop() else {
                self.primed = false;
                return None;
            };
            self.last = self.next;
            self.next = new;
            self.phase -= 1.;
        }
        let sample = self.last + (self.next - self.last) * self.phase as f32;
        self.phase += self.increment;
        self.has_run = true;
        Some(sample)
    }
}
