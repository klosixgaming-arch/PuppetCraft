use serde::{Deserialize, Serialize};

use crate::FacePose;

/// Clean-room One-Euro adaptive low-pass filter for jitter-free real-time capture signals.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OneEuroFilter {
    pub min_cutoff_hz: f32,
    pub beta: f32,
    pub d_cutoff_hz: f32,
    prev_x: Option<f32>,
    prev_dx: f32,
}

impl Default for OneEuroFilter {
    fn default() -> Self {
        Self { min_cutoff_hz: 1.0, beta: 0.05, d_cutoff_hz: 1.0, prev_x: None, prev_dx: 0.0 }
    }
}

impl OneEuroFilter {
    fn alpha(cutoff_hz: f32, dt: f32) -> f32 {
        let tau = 1.0 / (2.0 * std::f32::consts::PI * cutoff_hz.max(0.001));
        1.0 / (1.0 + tau / dt)
    }

    pub fn filter(&mut self, value: f32, dt: f32) -> f32 {
        if !value.is_finite() {
            return self.prev_x.unwrap_or(0.0);
        }
        let Some(prev) = self.prev_x else {
            self.prev_x = Some(value);
            self.prev_dx = 0.0;
            return value;
        };
        if !dt.is_finite() || dt <= 1e-6 {
            return prev;
        }
        let dx = (value - prev) / dt;
        let a_d = Self::alpha(self.d_cutoff_hz, dt);
        let edx = a_d * dx + (1.0 - a_d) * self.prev_dx;
        self.prev_dx = edx;

        let cutoff = self.min_cutoff_hz.max(0.01) + self.beta.max(0.0) * edx.abs();
        let a = Self::alpha(cutoff, dt);
        let filtered = a * value + (1.0 - a) * prev;
        self.prev_x = Some(filtered);
        filtered
    }

    pub fn reset(&mut self) {
        self.prev_x = None;
        self.prev_dx = 0.0;
    }
}

/// Captures a performer's neutral rest pose and subtracts it from incoming poses.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct PoseCalibrator {
    pub baseline: FacePose,
    pub calibrated: bool,
}

impl PoseCalibrator {
    pub fn set_rest_pose(&mut self, pose: FacePose) {
        self.baseline = pose;
        self.calibrated = true;
    }

    #[must_use]
    pub fn apply(&self, raw: FacePose) -> FacePose {
        if !self.calibrated {
            return raw;
        }
        FacePose {
            head_offset: raw.head_offset - self.baseline.head_offset,
            head_tilt_rad: raw.head_tilt_rad - self.baseline.head_tilt_rad,
            left_eye_open: raw.left_eye_open,
            right_eye_open: raw.right_eye_open,
            gaze: raw.gaze - self.baseline.gaze,
            brow_raise: raw.brow_raise - self.baseline.brow_raise,
        }
    }
}

#[cfg(test)]
mod tests {
    use puppetcraft_geom::Vec2;

    use super::*;

    #[test]
    fn one_euro_filter_smooths_jitter_and_calibrator_zeros_pose() {
        let mut f = OneEuroFilter::default();
        let mut out = 0.0;
        for i in 0..100 {
            let noisy = if i % 2 == 0 { 1.0 } else { -1.0 };
            out = f.filter(noisy, 1.0 / 60.0);
        }
        assert!(out.abs() < 0.8);

        let mut cal = PoseCalibrator::default();
        let rest = FacePose { head_offset: Vec2::new(10.0, -5.0), head_tilt_rad: 0.2, ..FacePose::neutral() };
        cal.set_rest_pose(rest);
        let zeroed = cal.apply(rest);
        assert_eq!(zeroed.head_offset, Vec2::ZERO);
        assert!((zeroed.head_tilt_rad).abs() < 1e-6);
    }
}
