use puppetcraft_geom::SplitMix64;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AutoBlinkParams {
    pub blinks_per_minute: f32,
    pub blink_duration_secs: f32,
    pub randomness: f32,
}

impl Default for AutoBlinkParams {
    fn default() -> Self {
        Self { blinks_per_minute: 15.0, blink_duration_secs: 0.16, randomness: 0.35 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AutoBlinkState {
    rng: SplitMix64,
    time_until_blink: f32,
    blink_elapsed: Option<f32>,
}

impl AutoBlinkState {
    #[must_use]
    pub fn new(seed: u64, params: AutoBlinkParams) -> Self {
        let mut rng = SplitMix64::new(seed);
        let next = next_interval(&mut rng, params);
        Self { rng, time_until_blink: next, blink_elapsed: None }
    }

    pub fn trigger_manual_blink(&mut self) {
        self.blink_elapsed = Some(0.0);
    }

    /// Advance by `dt` seconds and return blink closure in `0.0..=1.0`.
    pub fn step(&mut self, dt: f32, params: AutoBlinkParams) -> f32 {
        if !dt.is_finite() || dt <= 0.0 {
            return 0.0;
        }
        let duration = params.blink_duration_secs.clamp(0.04, 2.0);
        if let Some(elapsed) = self.blink_elapsed.as_mut() {
            *elapsed += dt;
            if *elapsed >= duration {
                self.blink_elapsed = None;
                self.time_until_blink = next_interval(&mut self.rng, params);
                return 0.0;
            }
            let u = *elapsed / duration;
            return if u < 0.4 {
                u / 0.4
            } else if u < 0.6 {
                1.0
            } else {
                (1.0 - u) / 0.4
            }
            .clamp(0.0, 1.0);
        }
        self.time_until_blink -= dt;
        if self.time_until_blink <= 0.0 {
            self.blink_elapsed = Some(0.0);
            return 0.1;
        }
        0.0
    }
}

fn next_interval(rng: &mut SplitMix64, params: AutoBlinkParams) -> f32 {
    let bpm = params.blinks_per_minute.clamp(1.0, 120.0);
    let base = 60.0 / bpm;
    let spread = params.randomness.clamp(0.0, 0.9) * base;
    (base + rng.next_f32_signed() * spread).max(0.25)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_blink_is_deterministic_and_bounded() {
        let params = AutoBlinkParams::default();
        let mut a = AutoBlinkState::new(7, params);
        let mut b = AutoBlinkState::new(7, params);
        let mut blinked = false;
        for _ in 0..600 {
            let va = a.step(1.0 / 30.0, params);
            let vb = b.step(1.0 / 30.0, params);
            assert_eq!(va, vb);
            assert!((0.0..=1.0).contains(&va));
            if va > 0.9 {
                blinked = true;
            }
        }
        assert!(blinked);
    }
}
