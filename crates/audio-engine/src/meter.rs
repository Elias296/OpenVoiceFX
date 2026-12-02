use rustfft::{Fft, FftPlanner, num_complex::Complex32};
use std::sync::Arc;

pub const FFT_SIZE: usize = 512;
pub const WAVE_POINTS: usize = 84;
pub const BINS: usize = 34;

pub struct Meter {
    fft: Arc<dyn Fft<f32>>,
    raw: [f32; FFT_SIZE],
    window: [f32; FFT_SIZE],
    bins: [Complex32; FFT_SIZE],
    scratch: Vec<Complex32>,
    cursor: usize,
}

impl Meter {
    pub fn new() -> Self {
        let fft = FftPlanner::new().plan_fft_forward(FFT_SIZE);
        let scratch = vec![Complex32::default(); fft.get_inplace_scratch_len()];
        Self {
            fft,
            scratch,
            raw: [0.; FFT_SIZE],
            bins: [Complex32::default(); FFT_SIZE],
            window: std::array::from_fn(|i| {
                (1. - (std::f32::consts::TAU * i as f32 / FFT_SIZE as f32).cos()) * 0.5
            }),
            cursor: 0,
        }
    }

    pub fn write(&mut self, value: f32) {
        self.raw[self.cursor] = value;
        self.cursor = (self.cursor + 1) % FFT_SIZE;
    }

    pub fn read(&mut self, wave: &mut Vec<f32>, spectrum: &mut Vec<f32>) {
        wave.resize(WAVE_POINTS, 0.);
        for (i, sample) in wave.iter_mut().enumerate() {
            *sample = self.raw[(self.cursor + i * FFT_SIZE / WAVE_POINTS) % FFT_SIZE];
        }
        spectrum.resize(BINS, 0.);
        for i in 0..FFT_SIZE {
            self.bins[i] =
                Complex32::new(self.raw[(self.cursor + i) % FFT_SIZE] * self.window[i], 0.);
        }
        self.fft
            .process_with_scratch(&mut self.bins, &mut self.scratch);
        for (i, slot) in spectrum.iter_mut().enumerate() {
            let edge = |n: usize| {
                (1.17_f32.powf(n as f32) as usize)
                    .min(FFT_SIZE / 2 - 1)
                    .max(1)
            };
            let start = edge(i);
            let end = edge(i + 1).max(start + 1);
            let amplitude = self.bins[start..end]
                .iter()
                .map(|x| x.norm())
                .fold(0., f32::max)
                * (4. / FFT_SIZE as f32);
            *slot = ((20. * amplitude.max(1e-7).log10() + 75.) / 75.).clamp(0., 1.);
        }
    }
}
