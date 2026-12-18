use puppetcraft_geom::Vec2;
use serde::{Deserialize, Serialize};

use crate::FacePose;
use crate::calibration::{OneEuroFilter, PoseCalibrator};
use crate::events::{ControlBinding, ControlEvent, ControlRouter};

/// Unified live capture pipeline combining rest-pose calibration, per-axis One-Euro smoothing, and Key/MIDI/OSC routing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CapturePipeline {
    pub calibrator: PoseCalibrator,
    pub router: ControlRouter,
    pub filter_enabled: bool,
    pub min_cutoff_hz: f32,
    pub beta: f32,
    head_x: OneEuroFilter,
    head_y: OneEuroFilter,
    head_tilt: OneEuroFilter,
    gaze_x: OneEuroFilter,
    gaze_y: OneEuroFilter,
    brow: OneEuroFilter,
}

impl Default for CapturePipeline {
    fn default() -> Self {
        let mut router = ControlRouter::default();
        router.bind(ControlBinding::Key("1".to_owned()), "expr-happy", true);
        router.bind(ControlBinding::Key("2".to_owned()), "expr-surprised", true);
        router.bind(ControlBinding::MidiNote { channel: 0, note: 60 }, "wave-hand", false);
        router.bind(ControlBinding::Osc("/puppet/blink".to_owned()), "manual-blink", false);
        Self {
            calibrator: PoseCalibrator::default(),
            router,
            filter_enabled: true,
            min_cutoff_hz: 1.2,
            beta: 0.08,
            head_x: OneEuroFilter::default(),
            head_y: OneEuroFilter::default(),
            head_tilt: OneEuroFilter::default(),
            gaze_x: OneEuroFilter::default(),
            gaze_y: OneEuroFilter::default(),
            brow: OneEuroFilter::default(),
        }
    }
}

impl CapturePipeline {
    pub fn sync_filter_params(&mut self) {
        for f in [&mut self.head_x, &mut self.head_y, &mut self.head_tilt, &mut self.gaze_x, &mut self.gaze_y, &mut self.brow] {
            f.min_cutoff_hz = self.min_cutoff_hz;
            f.beta = self.beta;
        }
    }

    pub fn calibrate_neutral(&mut self, current_raw: FacePose) {
        self.calibrator.set_rest_pose(current_raw);
        for f in [&mut self.head_x, &mut self.head_y, &mut self.head_tilt, &mut self.gaze_x, &mut self.gaze_y, &mut self.brow] {
            f.reset();
        }
    }

    pub fn reset_calibration(&mut self) {
        self.calibrator.calibrated = false;
    }

    pub fn process_pose(&mut self, raw: FacePose, dt: f32) -> FacePose {
        let calibrated = self.calibrator.apply(raw);
        if !self.filter_enabled {
            return calibrated;
        }
        self.sync_filter_params();
        FacePose {
            head_offset: Vec2::new(self.head_x.filter(calibrated.head_offset.x, dt), self.head_y.filter(calibrated.head_offset.y, dt)),
            head_tilt_rad: self.head_tilt.filter(calibrated.head_tilt_rad, dt),
            left_eye_open: calibrated.left_eye_open,
            right_eye_open: calibrated.right_eye_open,
            gaze: Vec2::new(self.gaze_x.filter(calibrated.gaze.x, dt), self.gaze_y.filter(calibrated.gaze.y, dt)),
            brow_raise: self.brow.filter(calibrated.brow_raise, dt),
        }
    }

    pub fn dispatch_event(&mut self, event: &ControlEvent) -> Option<String> {
        self.router.dispatch(event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_pipeline_calibrates_smooths_and_routes() {
        let mut pipe = CapturePipeline::default();
        let rest = FacePose { head_offset: Vec2::new(5.0, -3.0), head_tilt_rad: 0.15, ..FacePose::neutral() };
        pipe.calibrate_neutral(rest);
        let smoothed = pipe.process_pose(rest, 1.0 / 60.0);
        assert!(smoothed.head_offset.length() < 1e-4);

        let hit = pipe.dispatch_event(&ControlEvent::MidiNoteOn { channel: 0, note: 60, velocity: 127 });
        assert_eq!(hit.as_deref(), Some("wave-hand"));
        assert!(pipe.router.is_active("wave-hand"));
    }
}
