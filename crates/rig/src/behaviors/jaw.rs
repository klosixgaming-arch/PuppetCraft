use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct JawParams {
    pub max_drop_px: f32,
    pub max_rotation_rad: f32,
    pub smoothing: f32,
}

impl Default for JawParams {
    fn default() -> Self {
        Self { max_drop_px: 24.0, max_rotation_rad: 0.22, smoothing: 0.25 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct JawPose {
    pub drop_px: f32,
    pub rotation_rad: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct JawState {
    openness: f32,
}

impl JawState {
    /// Step Nutcracker Jaw from normalized speech amplitude `0.0..=1.0`.
    pub fn step(&mut self, amplitude: f32, params: JawParams) -> JawPose {
        let target = if amplitude.is_finite() { amplitude.clamp(0.0, 1.0) } else { 0.0 };
        let alpha = (1.0 - params.smoothing.clamp(0.0, 0.98)).clamp(0.02, 1.0);
        self.openness += (target - self.openness) * alpha;
        JawPose { drop_px: self.openness * params.max_drop_px.max(0.0), rotation_rad: self.openness * params.max_rotation_rad }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jaw_opens_and_closes_smoothly() {
        let mut jaw = JawState::default();
        let params = JawParams::default();
        let open = jaw.step(1.0, params);
        assert!(open.drop_px > 0.0);
        let nan = jaw.step(f32::NAN, params);
        assert!(nan.drop_px.is_finite());
    }
}
