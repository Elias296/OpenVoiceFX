use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Channel {
    pub volume: f32,
    pub mute: bool,
    pub solo: bool,
}

impl Channel {
    fn gain(self, include: bool) -> f32 {
        if self.mute || !include {
            0.
        } else {
            self.volume
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(transparent)]
pub struct Mix(pub [Channel; 6]);

impl Default for Mix {
    fn default() -> Self {
        Self([
            Channel {
                volume: 1.,
                mute: false,
                solo: false,
            },
            Channel {
                volume: 1.,
                mute: false,
                solo: false,
            },
            Channel {
                volume: 1.,
                mute: false,
                solo: false,
            },
            Channel {
                volume: 0.8,
                mute: false,
                solo: false,
            },
            Channel {
                volume: 0.65,
                mute: false,
                solo: false,
            },
            Channel {
                volume: 0.95,
                mute: false,
                solo: false,
            },
        ])
    }
}

impl Mix {
    pub fn validate(&self) -> Result<(), String> {
        if self
            .0
            .iter()
            .any(|channel| !channel.volume.is_finite() || !(0. ..=1.5).contains(&channel.volume))
        {
            return Err("Mixer gain is out of range.".into());
        }
        Ok(())
    }

    pub(crate) fn plan(&self, bypass: bool, model: bool) -> Gains {
        let c = self.0;
        let sources_solo = c[0..4].iter().any(|c| c.solo);
        let bus_solo = c[4].solo || c[5].solo;
        let dry = if sources_solo { c[0].solo } else { bypass };
        let classic = if sources_solo {
            c[1].solo
        } else {
            !bypass && !model
        };
        let ai = model && if sources_solo { c[2].solo } else { !bypass };
        Gains {
            input: c[0].gain(true),
            dry,
            classic: c[1].gain(classic),
            ai: c[2].gain(ai),
            sound: c[3].gain(!sources_solo || c[3].solo),
            monitor: c[4].gain(!bus_solo || c[4].solo),
            cable: c[5].gain(!bus_solo || c[5].solo),
        }
    }
}

pub(crate) struct Gains {
    pub input: f32,
    pub dry: bool,
    pub classic: f32,
    pub ai: f32,
    pub sound: f32,
    pub monitor: f32,
    pub cable: f32,
}

pub(crate) struct Guard {
    gain: f32,
}

impl Default for Guard {
    fn default() -> Self {
        Self { gain: 1. }
    }
}

impl Guard {
    pub fn process(&mut self, x: f32) -> f32 {
        let target = (0.9 / (x.abs() + 1e-12)).min(1.);
        self.gain = if target < self.gain {
            target
        } else {
            self.gain + (target - self.gain) * 0.002
        };
        x * self.gain
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn solo_plan_preserves_upstream_input_and_isolates_buses() {
        let mut m = Mix::default();
        m.0[1].solo = true;
        m.0[5].solo = true;
        let gains = m.plan(false, true);
        assert!(gains.classic > 0. && gains.input > 0. && gains.cable > 0.);
        assert_eq!([gains.ai, gains.sound, gains.monitor], [0.; 3]);
    }
    #[test]
    fn guard_rejects_loud_peaks() {
        let mut guard = Guard::default();
        for x in [-10., 9., 0., 1.4, -5.] {
            assert!(guard.process(x).abs() <= 0.900001);
        }
    }
}
