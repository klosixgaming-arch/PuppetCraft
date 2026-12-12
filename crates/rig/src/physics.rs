use puppetcraft_geom::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DangleSpring {
    pub offset: Vec2,
    pub velocity: Vec2,
    pub stiffness: f32,
    pub damping: f32,
    pub max_displacement: f32,
}

impl Default for DangleSpring {
    fn default() -> Self {
        Self { offset: Vec2::ZERO, velocity: Vec2::ZERO, stiffness: 45.0, damping: 6.0, max_displacement: 48.0 }
    }
}

impl DangleSpring {
    pub fn step(&mut self, external_accel: Vec2, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        if dt <= 0.0 {
            return;
        }
        let spring_force = self.offset.scale(-self.stiffness);
        let damp_force = self.velocity.scale(-self.damping);
        let accel = external_accel + spring_force + damp_force;
        self.velocity = self.velocity + accel.scale(dt);
        self.offset = self.offset + self.velocity.scale(dt);

        let dist = self.offset.length();
        if dist > self.max_displacement && dist > 1e-5 {
            self.offset = self.offset.scale(self.max_displacement / dist);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BreathingParams {
    pub rate_hz: f32,
    pub scale_amplitude: f32,
    pub vertical_amplitude: f32,
}

impl Default for BreathingParams {
    fn default() -> Self {
        Self { rate_hz: 0.25, scale_amplitude: 0.02, vertical_amplitude: 3.0 }
    }
}

impl BreathingParams {
    #[must_use]
    pub fn sample(self, time_sec: f32) -> (f32, f32) {
        let phase = (time_sec * self.rate_hz * std::f32::consts::TAU).sin();
        (1.0 + phase * self.scale_amplitude, -phase * self.vertical_amplitude)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dangle_spring_settles_toward_rest_after_impulse() {
        let mut spring = DangleSpring { offset: Vec2::new(25.0, 0.0), ..DangleSpring::default() };
        let initial = spring.offset.length();
        for _ in 0..180 {
            spring.step(Vec2::ZERO, 1.0 / 60.0);
        }
        assert!(spring.offset.length() < initial * 0.1);
    }

    #[test]
    fn breathing_oscillates_around_unit_scale() {
        let b = BreathingParams::default();
        let (s0, _) = b.sample(0.0);
        let (s_peak, y_peak) = b.sample(1.0);
        assert!((s0 - 1.0).abs() < 1e-4);
        assert!(s_peak > 1.0);
        assert!(y_peak < 0.0);
    }
}
