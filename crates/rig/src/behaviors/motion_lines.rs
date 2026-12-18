use std::collections::VecDeque;

use puppetcraft_geom::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MotionLinesParams {
    pub min_speed_px_per_sec: f32,
    pub max_trail_points: usize,
    pub base_width: f32,
}

impl Default for MotionLinesParams {
    fn default() -> Self {
        Self { min_speed_px_per_sec: 120.0, max_trail_points: 12, base_width: 4.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TrailSegment {
    pub start: Vec2,
    pub end: Vec2,
    pub width: f32,
    pub alpha: f32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MotionLinesState {
    history: VecDeque<Vec2>,
    active_speed: f32,
}

impl MotionLinesState {
    pub fn push_sample(&mut self, position: Vec2, dt: f32, params: MotionLinesParams) {
        if !position.x.is_finite() || !position.y.is_finite() || !dt.is_finite() || dt <= 0.0 {
            return;
        }
        if let Some(&prev) = self.history.back() {
            self.active_speed = (position - prev).length() / dt;
        }
        self.history.push_back(position);
        let cap = params.max_trail_points.clamp(2, 64);
        while self.history.len() > cap {
            self.history.pop_front();
        }
    }

    #[must_use]
    pub fn segments(&self, params: MotionLinesParams) -> Vec<TrailSegment> {
        if self.history.len() < 2 || self.active_speed < params.min_speed_px_per_sec.max(0.0) {
            return Vec::new();
        }
        let n = self.history.len() - 1;
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let t = (i + 1) as f32 / (n as f32);
            out.push(TrailSegment { start: self.history[i], end: self.history[i + 1], width: params.base_width.max(0.5) * t, alpha: t });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motion_lines_emit_only_above_speed_threshold() {
        let params = MotionLinesParams { min_speed_px_per_sec: 100.0, max_trail_points: 6, base_width: 4.0 };
        let mut ml = MotionLinesState::default();
        ml.push_sample(Vec2::new(0.0, 0.0), 0.1, params);
        ml.push_sample(Vec2::new(2.0, 0.0), 0.1, params);
        assert!(ml.segments(params).is_empty());
        ml.push_sample(Vec2::new(50.0, 0.0), 0.1, params);
        let segs = ml.segments(params);
        assert_eq!(segs.len(), 2);
        assert!(segs[1].alpha > segs[0].alpha);
    }
}
