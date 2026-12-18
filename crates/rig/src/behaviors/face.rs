use puppetcraft_geom::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FaceParams {
    pub head_position_strength: f32,
    pub head_tilt_strength: f32,
    pub head_scale_strength: f32,
    pub eyebrow_strength: f32,
    pub smoothing: f32,
    pub deadzone: f32,
}

impl Default for FaceParams {
    fn default() -> Self {
        Self {
            head_position_strength: 1.0,
            head_tilt_strength: 1.0,
            head_scale_strength: 0.5,
            eyebrow_strength: 1.0,
            smoothing: 0.35,
            deadzone: 0.02,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct FaceInput {
    pub head_offset: Vec2,
    pub head_tilt_rad: f32,
    pub head_scale_delta: f32,
    pub eyebrow_raise: f32,
    pub smile: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct FaceSolvedPose {
    pub head_offset: Vec2,
    pub head_tilt_rad: f32,
    pub head_scale: f32,
    pub eyebrow_raise: f32,
    pub smile: f32,
}

fn apply_deadzone(v: f32, dz: f32) -> f32 {
    if !v.is_finite() || v.abs() <= dz { 0.0 } else { v - v.signum() * dz }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FaceSolver {
    state: FaceSolvedPose,
}

impl Default for FaceSolver {
    fn default() -> Self {
        Self { state: FaceSolvedPose { head_scale: 1.0, ..FaceSolvedPose::default() } }
    }
}

impl FaceSolver {
    pub fn step(&mut self, input: FaceInput, params: FaceParams) -> FaceSolvedPose {
        let dz = params.deadzone.clamp(0.0, 0.25);
        let alpha = (1.0 - params.smoothing.clamp(0.0, 0.98)).clamp(0.02, 1.0);
        let tx = apply_deadzone(input.head_offset.x, dz) * params.head_position_strength;
        let ty = apply_deadzone(input.head_offset.y, dz) * params.head_position_strength;
        let tilt = apply_deadzone(input.head_tilt_rad, dz) * params.head_tilt_strength;
        let scale = (1.0 + apply_deadzone(input.head_scale_delta, dz) * params.head_scale_strength).clamp(0.5, 2.0);
        let brow = (apply_deadzone(input.eyebrow_raise, dz) * params.eyebrow_strength).clamp(-1.0, 1.0);
        let smile = apply_deadzone(input.smile, dz).clamp(-1.0, 1.0);

        self.state.head_offset.x += (tx - self.state.head_offset.x) * alpha;
        self.state.head_offset.y += (ty - self.state.head_offset.y) * alpha;
        self.state.head_tilt_rad += (tilt - self.state.head_tilt_rad) * alpha;
        self.state.head_scale += (scale - self.state.head_scale) * alpha;
        self.state.eyebrow_raise += (brow - self.state.eyebrow_raise) * alpha;
        self.state.smile += (smile - self.state.smile) * alpha;
        self.state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn face_solver_applies_deadzone_and_smoothing() {
        let mut solver = FaceSolver::default();
        let params = FaceParams::default();
        let tiny = FaceInput { head_offset: Vec2::new(0.01, -0.01), ..FaceInput::default() };
        let out = solver.step(tiny, params);
        assert_eq!(out.head_offset, Vec2::ZERO);

        let big = FaceInput { head_offset: Vec2::new(10.0, 0.0), head_tilt_rad: 0.4, eyebrow_raise: 0.8, ..FaceInput::default() };
        let moved = solver.step(big, params);
        assert!(moved.head_offset.x > 0.0);
        assert!(moved.eyebrow_raise > 0.0);
    }
}
