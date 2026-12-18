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
