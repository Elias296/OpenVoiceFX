use std::f32::consts::TAU;

pub fn amp(db: f32) -> f32 {
    10_f32.powf(db / 20.)
}

pub fn coefficient(hz: f32, rate: f32) -> f32 {
    1. - (-TAU * hz / rate).exp()
}

pub fn time_coefficient(ms: f32, rate: f32) -> f32 {
    1. - (-1000. / (ms * rate)).exp()
}

pub fn low(state: &mut f32, x: f32, coefficient: f32) -> f32 {
    *state += coefficient * (x - *state);
    *state
}

pub fn blend(dry: f32, wet: f32, mix: f32) -> f32 {
    dry + mix * (wet - dry)
}

pub struct DelayLine {
    data: Box<[f32]>,
    cursor: usize,
}

impl DelayLine {
    pub fn new(frames: usize) -> Self {
        Self {
            data: vec![0.; frames.max(4)].into_boxed_slice(),
            cursor: 0,
        }
    }

    pub fn write(&mut self, value: f32) {
        self.data[self.cursor] = value;
        self.cursor = (self.cursor + 1) % self.data.len();
    }

    pub fn read(&self, frames: f32) -> f32 {
        let offset = frames.clamp(1., (self.data.len() - 2) as f32);
        let whole = offset as usize;
        let newer = (self.cursor + self.data.len() - whole) % self.data.len();
        let older = if newer == 0 {
            self.data.len() - 1
        } else {
            newer - 1
        };
        blend(self.data[newer], self.data[older], offset.fract())
    }
}

pub struct Pitch {
    history: DelayLine,
    phase: f32,
    window: f32,
}

impl Pitch {
    pub fn new(rate: f32) -> Self {
        let window = rate * 0.024;
        Self {
            history: DelayLine::new(window as usize + 8),
            phase: 0.25,
            window,
        }
    }

    pub fn process(&mut self, x: f32, ratio: f32) -> f32 {
        self.history.write(x);
        if (ratio - 1.).abs() < 0.0005 {
            return x;
        }
        self.phase = (self.phase + (1. - ratio) / self.window).rem_euclid(1.);
        let other = (self.phase + 0.5).fract();
        let a = self.history.read(2. + self.phase * self.window);
        let b = self.history.read(2. + other * self.window);
        let w = 0.5 - 0.5 * (TAU * self.phase).cos();
        blend(b, a, w)
    }
}

#[derive(Clone, Copy)]
pub struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
    z: [f32; 2],
}

impl Biquad {
    pub fn bandpass(frequency: f32, q: f32, rate: f32) -> Self {
        let phase = TAU * frequency.min(rate * 0.46) / rate;
        let alpha = phase.sin() / (2. * q);
        let norm = 1. / (1. + alpha);
        Self {
            b: [alpha * norm, 0., -alpha * norm],
            a: [-2. * phase.cos() * norm, (1. - alpha) * norm],
            z: [0.; 2],
        }
    }

    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}
