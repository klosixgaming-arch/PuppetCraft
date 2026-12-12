use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum WalkStyle {
    #[default]
    Walk,
    Strut,
    Sneak,
    Run,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WalkParams {
    pub style: WalkStyle,
    pub steps_per_second: f32,
    pub stride_length: f32,
    pub arm_swing: f32,
    pub body_bob: f32,
}

impl Default for WalkParams {
    fn default() -> Self {
        Self { style: WalkStyle::Walk, steps_per_second: 1.8, stride_length: 40.0, arm_swing: 0.45, body_bob: 6.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct WalkPose {
    pub left_leg_rad: f32,
    pub right_leg_rad: f32,
    pub left_arm_rad: f32,
    pub right_arm_rad: f32,
    pub body_bob_y: f32,
    pub torso_lean_rad: f32,
}

/// Pure 2D procedural walk-cycle kinematics.
/// `direction`: `-1.0` (left), `0.0` (idle), `+1.0` (right).
#[must_use]
pub fn sample_walk_cycle(time_sec: f32, direction: f32, params: WalkParams) -> WalkPose {
    let dir = direction.clamp(-1.0, 1.0);
    if dir.abs() < 1e-4 || params.steps_per_second <= 0.0 {
        return WalkPose::default();
    }
    let style_mul = match params.style {
        WalkStyle::Walk => 1.0,
        WalkStyle::Strut => 1.25,
        WalkStyle::Sneak => 0.65,
        WalkStyle::Run => 1.6,
    };
    let phase = time_sec * params.steps_per_second * std::f32::consts::PI;
    let swing = phase.sin() * dir * style_mul;
    let leg_amp = (params.stride_length / 80.0).clamp(0.1, 1.2);
    let arm_amp = params.arm_swing.clamp(0.0, 1.5);
    let bob = -((phase * 2.0).sin().abs()) * params.body_bob * dir.abs() * style_mul;
    let lean = dir * 0.08 * style_mul;

    WalkPose {
        left_leg_rad: swing * leg_amp,
        right_leg_rad: -swing * leg_amp,
        left_arm_rad: -swing * arm_amp,
        right_arm_rad: swing * arm_amp,
        body_bob_y: bob,
        torso_lean_rad: lean,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walk_cycle_swings_limbs_in_opposition_and_bobs_body() {
        let params = WalkParams::default();
        let idle = sample_walk_cycle(0.5, 0.0, params);
        assert_eq!(idle, WalkPose::default());

        let active = sample_walk_cycle(0.25, 1.0, params);
        assert!(active.left_leg_rad * active.right_leg_rad < 0.0);
        assert!(active.left_arm_rad * active.left_leg_rad < 0.0);
        assert!(active.body_bob_y <= 0.0);
        assert!(active.torso_lean_rad > 0.0);
    }
}
