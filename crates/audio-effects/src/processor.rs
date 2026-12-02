use crate::{Effect, Kind, MAX_EFFECTS, filters::*};
use std::f32::consts::TAU;

pub struct Chain {
    stages: Vec<Stage>,
}

impl Chain {
    pub fn new(sample_rate: u32, effects: &[Effect]) -> Result<Self, String> {
        if !(8_000..=192_000).contains(&sample_rate) || effects.len() > MAX_EFFECTS {
            return Err("Sample rate or effect count is out of range.".into());
        }
        for effect in effects {
            effect.validate()?;
        }
        Ok(Self {
            stages: effects
                .iter()
                .filter(|effect| effect.enabled)
                .map(|effect| Stage::new(sample_rate as f32, effect))
                .collect(),
        })
    }

    pub fn process(&mut self, input: f32) -> f32 {
        self.stages.iter_mut().fold(input, |x, effect| {
            let y = effect.process(x);
            if y.is_finite() { y.clamp(-4., 4.) } else { 0. }
        })
    }
}

enum Stage {
    Pitch(Pitch, f32),
    Formant(Bands, f32, f32),
    Equalizer {
        states: [f32; 2],
        coefficients: [f32; 2],
        gains: [f32; 3],
    },
    Space {
        lines: [DelayLine; 4],
        damping: [f32; 4],
        times: [f32; 4],
        feedback: f32,
        mix: f32,
    },
    Echo(DelayLine, f32, f32, f32),
    Distortion(f32, f32, f32),
    ModDelay {
        line: DelayLine,
        phase: f32,
        increment: f32,
        depth: f32,
        base: f32,
        feedback: f32,
        mix: f32,
    },
    Dynamics {
        envelope: f32,
        gain: f32,
        attack: f32,
        release: f32,
        threshold: f32,
        ratio: f32,
        makeup: f32,
        gate: bool,
    },
    Vocoder {
        bands: Bands,
        carrier: [Biquad; 8],
        phase: f32,
        increment: f32,
        noise: u32,
        noise_mix: f32,
        mix: f32,
    },
    Crush {
        multiplier: f32,
        hold: u32,
        left: u32,
        current: f32,
        mix: f32,
    },
    Ring {
        phase: f32,
        increment: f32,
        mix: f32,
    },
    Tune(Box<Tune>),
    Suppress(Bands, f32, f32),
}

impl Stage {
    fn new(rate: f32, effect: &Effect) -> Self {
        let [a, b, c, d] = effect.values;
        let ms = |time| rate * time / 1000.;
        let wet = |x| x * 0.01;
        match effect.kind {
            Kind::Pitch => Self::Pitch(Pitch::new(rate), (a / 12.).exp2()),
            Kind::Formant => Self::Formant(Bands::new(rate), a / 12., wet(b)),
            Kind::Equalizer => Self::Equalizer {
                states: [0.; 2],
                coefficients: [coefficient(270., rate), coefficient(2800., rate)],
                gains: [amp(a), amp(b), amp(c)],
            },
            Kind::Reverb => {
                let times = [29.7, 37.1, 41.1, 53.1].map(|t| ms(t * (0.45 + wet(a))));
                Self::Space {
                    lines: times.map(|t| DelayLine::new(t as usize + 8)),
                    damping: [0.; 4],
                    times,
                    feedback: wet(b),
                    mix: wet(c),
                }
            }
            Kind::Echo | Kind::Delay => {
                let (feedback, mix) = if effect.kind == Kind::Echo {
                    (wet(b), wet(c))
                } else {
                    (0., wet(b))
                };
                Self::Echo(DelayLine::new(ms(a) as usize + 8), ms(a), feedback, mix)
            }
            Kind::Distortion => Self::Distortion(amp(a), amp(a).tanh().recip(), wet(b)),
            Kind::Chorus | Kind::Flanger => {
                let (base, feedback, mix) = if effect.kind == Kind::Chorus {
                    (10., 0., wet(c))
                } else {
                    (0.6, wet(c), wet(d))
                };
                Self::ModDelay {
                    line: DelayLine::new(ms(base + b) as usize + 8),
                    phase: 0.,
                    increment: a / rate,
                    depth: ms(b),
                    base: ms(base),
                    feedback,
                    mix,
                }
            }
            Kind::Compressor | Kind::NoiseGate => {
                let gate = effect.kind == Kind::NoiseGate;
                Self::Dynamics {
                    envelope: 0.,
                    gain: if gate { 0. } else { 1. },
                    attack: time_coefficient(4., rate),
                    release: time_coefficient(if gate { b } else { c }, rate),
                    threshold: amp(a),
                    ratio: b,
                    makeup: if gate { 1. } else { amp(d) },
                    gate,
                }
            }
            Kind::Vocoder => Self::Vocoder {
                bands: Bands::new(rate),
                carrier: BANDS.map(|hz| Biquad::bandpass(hz, 1.45, rate)),
                phase: 0.,
                increment: a / rate,
                noise: 0x341e_a219,
                noise_mix: wet(b),
                mix: wet(c),
            },
            Kind::Bitcrusher => Self::Crush {
                multiplier: (a - 1.).exp2() - 1.,
                hold: b.round() as u32,
                left: 0,
                current: 0.,
                mix: wet(c),
            },
            Kind::RingModulator => Self::Ring {
                phase: 0.,
                increment: a / rate,
                mix: wet(b),
            },
            Kind::Autotune => Self::Tune(Box::new(Tune::new(rate, a.round() as i32, wet(b), c))),
            Kind::NoiseSuppression => Self::Suppress(Bands::new(rate), wet(a), amp(b)),
        }
    }

    fn process(&mut self, x: f32) -> f32 {
        match self {
            Self::Pitch(pitch, ratio) => pitch.process(x, *ratio),
            Self::Formant(bands, steps, mix) => blend(x, bands.warp(x, *steps), *mix),
            Self::Equalizer {
                states,
                coefficients,
                gains,
            } => {
                let bass = low(&mut states[0], x, coefficients[0]);
                let bottom = low(&mut states[1], x, coefficients[1]);
                bass * gains[0] + (bottom - bass) * gains[1] + (x - bottom) * gains[2]
            }
            Self::Space {
                lines,
                damping,
                times,
                feedback,
                mix,
            } => {
                let mut sum = 0.;
                for i in 0..4 {
                    let delayed = lines[i].read(times[i]);
                    let tail = low(&mut damping[i], delayed, 0.16);
                    lines[i].write(x + tail * *feedback);
                    sum += delayed;
                }
                blend(x, sum * 0.5, *mix)
            }
            Self::Echo(line, time, feedback, mix) => {
                let delayed = line.read(*time);
                line.write(x + delayed * *feedback);
                blend(x, delayed, *mix)
            }
            Self::Distortion(drive, normalize, mix) => {
                blend(x, (x * *drive).tanh() * *normalize, *mix)
            }
            Self::ModDelay {
                line,
                phase,
                increment,
                depth,
                base,
                feedback,
                mix,
            } => {
                let modulated = 0.5 + 0.5 * (TAU * *phase).sin();
                let delayed = line.read(*base + *depth * modulated);
                line.write(x + delayed * *feedback);
                *phase = (*phase + *increment).fract();
                blend(x, delayed, *mix)
            }
            Self::Dynamics {
                envelope,
                gain,
                attack,
                release,
                threshold,
                ratio,
                makeup,
                gate,
            } => {
                let abs = x.abs();
                let strength = low(
                    envelope,
                    abs,
                    if abs > *envelope { *attack } else { *release },
                );
                let target = if *gate {
                    (strength / *threshold - 0.55).clamp(0., 1.)
                } else if strength > *threshold {
                    (strength / *threshold).powf(1. / *ratio - 1.)
                } else {
                    1.
                };
                *gain += (target - *gain)
                    * if *gate == (target > *gain) {
                        *attack
                    } else {
                        *release
                    };
                x * *gain * *makeup
            }
            Self::Vocoder {
                bands,
                carrier,
                phase,
                increment,
                noise,
                noise_mix,
                mix,
            } => {
                bands.analyze(x);
                *phase = (*phase + *increment).fract();
                *noise ^= *noise << 13;
                *noise ^= *noise >> 17;
                *noise ^= *noise << 5;
                let noise = *noise as f32 / u32::MAX as f32 * 2. - 1.;
                let excitation = blend(if *phase < 0.19 { 0.85 } else { -0.2 }, noise, *noise_mix);
                let mut output = 0.;
                for (index, filter) in carrier.iter_mut().enumerate() {
                    output += filter.process(excitation) * bands.envelope[index];
                }
                blend(x, 2.5 * output, *mix)
            }
            Self::Crush {
                multiplier,
                hold,
                left,
                current,
                mix,
            } => {
                if *left == 0 {
                    *current = (x * *multiplier).round() / *multiplier;
                    *left = *hold;
                }
                *left -= 1;
                blend(x, *current, *mix)
            }
            Self::Ring {
                phase,
                increment,
                mix,
            } => {
                let carrier = (*phase * TAU).sin();
                *phase = (*phase + *increment).fract();
                blend(x, x * carrier, *mix)
            }
            Self::Tune(tune) => tune.process(x),
            Self::Suppress(bands, amount, floor) => blend(x, bands.suppress(x, *floor), *amount),
        }
    }
}

const BANDS: [f32; 8] = [135., 235., 410., 710., 1230., 2130., 3690., 6410.];

struct Bands {
    filters: [Biquad; 8],
    envelope: [f32; 8],
    signal: [f32; 8],
    noise: [f32; 8],
    coefficient: f32,
    rise: f32,
    fall: f32,
}

impl Bands {
    fn new(rate: f32) -> Self {
        Self {
            filters: BANDS.map(|hz| Biquad::bandpass(hz, 1.45, rate)),
            envelope: [0.; 8],
            signal: [0.; 8],
            noise: [0.; 8],
            coefficient: time_coefficient(15., rate),
            rise: time_coefficient(1300., rate),
            fall: time_coefficient(120., rate),
        }
    }

    fn analyze(&mut self, x: f32) {
        for i in 0..8 {
            self.signal[i] = self.filters[i].process(x);
            low(
                &mut self.envelope[i],
                self.signal[i].abs(),
                self.coefficient,
            );
        }
    }

    fn warp(&mut self, x: f32, steps: f32) -> f32 {
        self.analyze(x);
        let mut shaped = x;
        let displacement = steps / 0.791;
        for i in 1..8 {
            let from = (i as f32 - displacement).clamp(0., 6.999);
            let band = from as usize;
            let source = blend(self.envelope[band], self.envelope[band + 1], from.fract());
            let gain = ((source + 0.002) / (self.envelope[i] + 0.002)).clamp(0.35, 2.8);
            shaped += self.signal[i] * (gain - 1.) * 0.65;
        }
        shaped
    }

    fn suppress(&mut self, x: f32, floor: f32) -> f32 {
        self.analyze(x);
        let mut shaped = x;
        for i in 0..8 {
            let env = self.envelope[i];
            let tracked = env.min(floor * 10.);
            let speed = if tracked > self.noise[i] {
                self.rise
            } else {
                self.fall
            };
            let noise = low(&mut self.noise[i], tracked, speed);
            let attenuation = ((noise + floor * 0.35) / (env + 0.00001)).clamp(0., 1.);
            shaped -= self.signal[i] * attenuation * 0.85;
        }
        shaped
    }
}

struct Tune {
    pitch: Pitch,
    history: [f32; 384],
    linear: [f32; 384],
    scores: [f32; 101],
    written: usize,
    cursor: usize,
    downsample: usize,
    rate: f32,
    filtered: f32,
    filter: f32,
    cycles: usize,
    root: i32,
    strength: f32,
    glide: f32,
    ratio: f32,
    target: f32,
}

impl Tune {
    fn new(rate: f32, root: i32, strength: f32, glide: f32) -> Self {
        let downsample = ((rate / 6000.).round() as usize).max(1);
        Self {
            pitch: Pitch::new(rate),
            history: [0.; 384],
            linear: [0.; 384],
            scores: [0.; 101],
            written: 0,
            cursor: 0,
            downsample,
            rate: rate / downsample as f32,
            filtered: 0.,
            filter: coefficient(1600., rate),
            cycles: 0,
            root,
            strength,
            glide: time_coefficient(glide, rate),
            ratio: 1.,
            target: 1.,
        }
    }

    fn process(&mut self, x: f32) -> f32 {
        low(&mut self.filtered, x, self.filter);
        self.cycles += 1;
        if self.cycles == self.downsample {
            self.cycles = 0;
            self.history[self.cursor] = self.filtered;
            self.cursor = (self.cursor + 1) % self.history.len();
            self.written += 1;
            if self.written >= self.history.len()
                && self.written.is_multiple_of(96)
                && self.strength > 0.
            {
                self.target = self.detect();
            }
        }
        low(&mut self.ratio, self.target, self.glide);
        self.pitch.process(x, self.ratio)
    }

    fn detect(&mut self) -> f32 {
        for (index, item) in self.linear.iter_mut().enumerate() {
            *item = self.history[(self.cursor + index) % self.history.len()];
        }
        let window = &self.linear[100..];
        let energy: f32 = window.iter().map(|x| x * x).sum();
        if energy < 0.001 {
            return 1.;
        }
        let min = (self.rate / 480.) as usize;
        let max = (self.rate / 65.) as usize;
        for lag in (min - 1)..=(max + 1).min(100) {
            let back = &self.linear[100 - lag..][..window.len()];
            let (dot, other) = window
                .iter()
                .zip(back)
                .fold((0., 0.), |(dot, sums), (a, b)| (dot + a * b, sums + b * b));
            self.scores[lag] = dot / ((energy * other).sqrt() + 1e-8);
        }
        let max = max.min(99);
        let best = self.scores[min..=max].iter().copied().fold(0., f32::max);
        let Some(lag) = (min..=max).find(|&j| {
            self.scores[j] > (0.91 * best).max(0.62)
                && self.scores[j] >= self.scores[j - 1]
                && self.scores[j] >= self.scores[j + 1]
        }) else {
            return 1.;
        };
        let [a, b, c] = [self.scores[lag - 1], self.scores[lag], self.scores[lag + 1]];
        let curvature = a - 2. * b + c;
        let fractional = if curvature.abs() > 0.00001 {
            (0.5 * (a - c) / curvature).clamp(-0.5, 0.5)
        } else {
            0.
        };
        let hz = self.rate / (lag as f32 + fractional);
        let midi = 69. + 12. * (hz / 440.).log2();
        let nearest = midi.round() as i32;
        let note = if self.root < 0 {
            nearest
        } else {
            ((nearest - 2)..=(nearest + 2))
                .filter(|n| [0, 2, 4, 5, 7, 9, 11].contains(&(n - self.root).rem_euclid(12)))
                .min_by(|a, b| {
                    (*a as f32 - midi)
                        .abs()
                        .total_cmp(&(*b as f32 - midi).abs())
                })
                .unwrap_or(nearest)
        };
        ((note as f32 - midi) * self.strength / 12.).exp2()
    }
}
