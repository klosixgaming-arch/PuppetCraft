pub mod calibration;
pub mod events;
pub mod pipeline;

pub use calibration::{OneEuroFilter, PoseCalibrator};
pub use events::{ControlBinding, ControlEvent, ControlRouter, TriggerRoute};
pub use pipeline::CapturePipeline;
use puppetcraft_geom::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct FacePose {
    pub head_offset: Vec2,
    pub head_tilt_rad: f32,
    pub left_eye_open: f32,
    pub right_eye_open: f32,
    pub gaze: Vec2,
    pub brow_raise: f32,
}

impl FacePose {
    #[must_use]
    pub fn neutral() -> Self {
        Self { head_offset: Vec2::ZERO, head_tilt_rad: 0.0, left_eye_open: 1.0, right_eye_open: 1.0, gaze: Vec2::ZERO, brow_raise: 0.0 }
    }
}

pub trait CaptureSource {
    fn poll_pose(&mut self) -> Option<FacePose>;
}

#[derive(Debug, Default)]
pub struct StaticCaptureSource {
    pub pose: FacePose,
}

impl CaptureSource for StaticCaptureSource {
    fn poll_pose(&mut self) -> Option<FacePose> {
        Some(self.pose)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PoseSmoother {
    pub tau_seconds: f32,
    smoothed: Option<FacePose>,
}

impl Default for PoseSmoother {
    fn default() -> Self {
        Self { tau_seconds: 0.1, smoothed: None }
    }
}

impl PoseSmoother {
    #[must_use]
    pub fn new(tau_seconds: f32) -> Self {
        Self { tau_seconds: tau_seconds.max(0.0), smoothed: None }
    }

    pub fn step(&mut self, next: FacePose, dt_seconds: f32) -> FacePose {
        let alpha = if self.tau_seconds <= 0.0 { 1.0 } else { 1.0 - (-dt_seconds.max(0.0) / self.tau_seconds).exp() };
        let out = self.smoothed.map_or(next, |prev| lerp_face_pose(prev, next, alpha));
        self.smoothed = Some(out);
        out
    }

    pub fn reset(&mut self) {
        self.smoothed = None;
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp_face_pose(a: FacePose, b: FacePose, t: f32) -> FacePose {
    FacePose {
        head_offset: Vec2::new(lerp(a.head_offset.x, b.head_offset.x, t), lerp(a.head_offset.y, b.head_offset.y, t)),
        head_tilt_rad: lerp(a.head_tilt_rad, b.head_tilt_rad, t),
        left_eye_open: lerp(a.left_eye_open, b.left_eye_open, t),
        right_eye_open: lerp(a.right_eye_open, b.right_eye_open, t),
        gaze: Vec2::new(lerp(a.gaze.x, b.gaze.x, t), lerp(a.gaze.y, b.gaze.y, t)),
        brow_raise: lerp(a.brow_raise, b.brow_raise, t),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_source_returns_configured_pose() {
        let mut src = StaticCaptureSource { pose: FacePose::neutral() };
        let polled = src.poll_pose();
        assert!(polled.is_some());
        assert!(polled.unwrap().left_eye_open > 0.5);
    }
}
