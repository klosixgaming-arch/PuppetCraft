use puppetcraft_geom::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct IkSolution {
    pub joint: Vec2,
    pub end: Vec2,
}

/// Analytical 2-bone inverse kinematics solver for arms and legs.
/// `bend_sign`: `+1.0` or `-1.0` selects the elbow/knee bend side.
/// `stretchiness`: `0.0..=1.0` allows soft limb extension past rest length.
#[must_use]
pub fn solve_two_bone_ik(root: Vec2, target: Vec2, upper_len: f32, lower_len: f32, bend_sign: f32, stretchiness: f32) -> IkSolution {
    let l1 = upper_len.max(1e-4);
    let l2 = lower_len.max(1e-4);
    let delta = target - root;
    let raw_dist = delta.length();
    let max_reach = (l1 + l2) * (1.0 + stretchiness.clamp(0.0, 1.0) * 0.25);
    let min_reach = (l1 - l2).abs().max(1e-4);

    if raw_dist < 1e-5 {
        let joint = root + Vec2::new(l1, 0.0);
        let end = joint + Vec2::new(-l2, 0.0);
        return IkSolution { joint, end };
    }

    let dir = Vec2::new(delta.x / raw_dist, delta.y / raw_dist);
    let clamped_dist = raw_dist.clamp(min_reach, max_reach);

    // If stretched past rest reach, scale bone lengths proportionally along the line to target.
    let rest_max = l1 + l2;
    if clamped_dist >= rest_max - 1e-4 {
        let ratio = clamped_dist / rest_max;
        let joint = root + dir.scale(l1 * ratio);
        let end = root + dir.scale(clamped_dist);
        return IkSolution { joint, end };
    }

    let cos_angle = ((l1 * l1 + clamped_dist * clamped_dist - l2 * l2) / (2.0 * l1 * clamped_dist)).clamp(-1.0, 1.0);
    let sin_angle = (1.0 - cos_angle * cos_angle).max(0.0).sqrt() * if bend_sign >= 0.0 { 1.0 } else { -1.0 };
    let perp = Vec2::new(-dir.y, dir.x);

    let joint = root + dir.scale(l1 * cos_angle) + perp.scale(l1 * sin_angle);
    let end = root + dir.scale(clamped_dist);
    IkSolution { joint, end }
}

/// Smoothstep easing progress (0..=1) for a motion that should take `duration_seconds`:
/// zero or negative duration completes at once, and elapsed time clamps at both ends.
#[must_use]
pub fn ease_progress(elapsed_seconds: f32, duration_seconds: f32) -> f32 {
    if duration_seconds <= 0.0 {
        return 1.0;
    }
    let t = (elapsed_seconds / duration_seconds).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_bone_ik_reaches_interior_target_and_respects_bend_sign() {
        let root = Vec2::ZERO;
        let target = Vec2::new(100.0, 0.0);
        let pos_bend = solve_two_bone_ik(root, target, 80.0, 80.0, 1.0, 0.0);
        let neg_bend = solve_two_bone_ik(root, target, 80.0, 80.0, -1.0, 0.0);

        assert!((pos_bend.end - target).length() < 1e-3);
        assert!((pos_bend.joint - root).length() - 80.0 < 1e-3);
        assert!(pos_bend.joint.y > 0.0);
        assert!(neg_bend.joint.y < 0.0);
    }

    #[test]
    fn two_bone_ik_clamps_beyond_max_reach_without_nan() {
        let sol = solve_two_bone_ik(Vec2::ZERO, Vec2::new(500.0, 0.0), 60.0, 40.0, 1.0, 0.0);
        assert!(sol.end.x <= 100.1);
        assert!(sol.joint.x.is_finite() && sol.end.y.is_finite());
    }

    #[test]
    fn ease_progress_runs_zero_to_one_smoothly_and_clamps() {
        assert_eq!(ease_progress(0.0, 0.2), 0.0);
        assert_eq!(ease_progress(0.2, 0.2), 1.0);
        assert_eq!(ease_progress(-1.0, 0.2), 0.0, "negative elapsed clamps at the start");
        assert_eq!(ease_progress(5.0, 0.2), 1.0, "overshoot clamps at the end");
        assert_eq!(ease_progress(0.1, 0.0), 1.0, "zero duration completes at once");

        let mut previous = -1.0_f32;
        for step in 0..=10 {
            let progress = ease_progress(step as f32 * 0.02, 0.2);
            assert!(progress >= previous, "progress never decreases at step {step}");
            previous = progress;
        }
        let midpoint = ease_progress(0.1, 0.2);
        assert!(midpoint > 0.4 && midpoint < 0.6, "smoothstep sits near the middle at half time: {midpoint}");
    }
}
