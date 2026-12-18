use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum HeadView {
    #[default]
    Frontal,
    LeftQuarter,
    RightQuarter,
    LeftProfile,
    RightProfile,
    Upward,
    Downward,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HeadTurnerParams {
    pub quarter_threshold: f32,
    pub profile_threshold: f32,
    pub pitch_threshold: f32,
    pub hysteresis: f32,
}

impl Default for HeadTurnerParams {
    fn default() -> Self {
        Self { quarter_threshold: 0.25, profile_threshold: 0.65, pitch_threshold: 0.45, hysteresis: 0.06 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct HeadTurnerState {
    pub active_view: HeadView,
}

impl HeadTurnerState {
    /// Update active view from normalized `yaw` (`-1` left .. `+1` right) and `pitch` (`-1` down .. `+1` up).
    pub fn step(&mut self, yaw: f32, pitch: f32, params: HeadTurnerParams) -> HeadView {
        if !yaw.is_finite() || !pitch.is_finite() {
            return self.active_view;
        }
        let h = params.hysteresis.clamp(0.0, 0.2);
        let q = params.quarter_threshold.clamp(0.05, 0.8);
        let p = params.profile_threshold.clamp(q + 0.05, 0.98);
        let v = params.pitch_threshold.clamp(0.1, 0.95);

        let next = if yaw <= -p || (self.active_view == HeadView::LeftProfile && yaw <= -(p - h)) {
            HeadView::LeftProfile
        } else if yaw >= p || (self.active_view == HeadView::RightProfile && yaw >= (p - h)) {
            HeadView::RightProfile
        } else if yaw <= -q || (self.active_view == HeadView::LeftQuarter && yaw <= -(q - h)) {
            HeadView::LeftQuarter
        } else if yaw >= q || (self.active_view == HeadView::RightQuarter && yaw >= (q - h)) {
            HeadView::RightQuarter
        } else if pitch >= v || (self.active_view == HeadView::Upward && pitch >= (v - h)) {
            HeadView::Upward
        } else if pitch <= -v || (self.active_view == HeadView::Downward && pitch <= -(v - h)) {
            HeadView::Downward
        } else {
            HeadView::Frontal
        };

        self.active_view = next;
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn head_turner_switches_views_with_hysteresis() {
        let params = HeadTurnerParams::default();
        let mut ht = HeadTurnerState::default();
        assert_eq!(ht.step(0.0, 0.0, params), HeadView::Frontal);
        assert_eq!(ht.step(0.30, 0.0, params), HeadView::RightQuarter);
        assert_eq!(ht.step(0.22, 0.0, params), HeadView::RightQuarter);
        assert_eq!(ht.step(0.10, 0.0, params), HeadView::Frontal);
        assert_eq!(ht.step(-0.75, 0.0, params), HeadView::LeftProfile);
        assert_eq!(ht.step(0.0, 0.6, params), HeadView::Upward);
    }
}
