use puppetcraft_geom::{SplitMix64, Vec2};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EyeGazeParams {
    pub horizontal_radius: f32,
    pub vertical_radius: f32,
    pub smoothing: f32,
    pub micro_saccade_strength: f32,
}

impl Default for EyeGazeParams {
    fn default() -> Self {
        Self { horizontal_radius: 14.0, vertical_radius: 9.0, smoothing: 0.25, micro_saccade_strength: 0.08 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EyeGazeState {
    pub pupil_offset: Vec2,
    rng: SplitMix64,
    saccade_timer: f32,
    saccade_offset: Vec2,
}

impl EyeGazeState {
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self { pupil_offset: Vec2::ZERO, rng: SplitMix64::new(seed), saccade_timer: 0.8, saccade_offset: Vec2::ZERO }
    }

    /// Step gaze toward normalized `target` in `[-1.0, 1.0]^2` clamped to the elliptical socket.
    pub fn step(&mut self, target: Vec2, dt: f32, params: EyeGazeParams) -> Vec2 {
        let rx = params.horizontal_radius.max(0.0);
        let ry = params.vertical_radius.max(0.0);
        if dt.is_finite() && dt > 0.0 {
            self.saccade_timer -= dt;
            if self.saccade_timer <= 0.0 {
                self.saccade_timer = self.rng.range_f32(0.4, 2.2);
                let s = params.micro_saccade_strength.clamp(0.0, 0.5);
                self.saccade_offset = Vec2::new(self.rng.next_f32_signed() * s, self.rng.next_f32_signed() * s);
            }
        }
        let tx = if target.x.is_finite() { target.x } else { 0.0 } + self.saccade_offset.x;
        let ty = if target.y.is_finite() { target.y } else { 0.0 } + self.saccade_offset.y;
        let mag = (tx * tx + ty * ty).sqrt();
        let (nx, ny) = if mag > 1.0 { (tx / mag, ty / mag) } else { (tx, ty) };
        let desired = Vec2::new(nx * rx, ny * ry);
        let alpha = (1.0 - params.smoothing.clamp(0.0, 0.98)).clamp(0.02, 1.0);
        self.pupil_offset = Vec2::new(
            self.pupil_offset.x + (desired.x - self.pupil_offset.x) * alpha,
            self.pupil_offset.y + (desired.y - self.pupil_offset.y) * alpha,
        );
        self.pupil_offset
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eye_gaze_clamps_inside_ellipse() {
        let params = EyeGazeParams { horizontal_radius: 10.0, vertical_radius: 5.0, smoothing: 0.0, micro_saccade_strength: 0.0 };
        let mut state = EyeGazeState::new(1);
        let out = state.step(Vec2::new(10.0, 10.0), 0.033, params);
        let ell = (out.x / 10.0).powi(2) + (out.y / 5.0).powi(2);
        assert!(ell <= 1.001);
    }
}
