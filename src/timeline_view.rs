//! Mapping between timeline frames and screen x, and the tick steps of the two
//! rulers (frames above, minutes:seconds below). Kept free of egui so both
//! rulers, the lanes and the playhead provably share one mapping.

/// User-facing text of the timeline. The app has no translation system yet;
/// keeping the strings here lets one be added without hunting for them.
pub mod text {
    pub const FRAMES_UNIT: &str = "frames";
    pub const TIME_UNIT: &str = "m:ss";
    pub const PLAYHEAD: &str = "Playhead";
    pub const PUPPET_KIND: &str = "Puppet";

    /// Accessible name of a timeline bar: what it is, then its name.
    pub fn bar_name(kind: &str, name: &str) -> String {
        format!("{kind}: {name}")
    }
}

/// Frame-ruler label steps, in frames.
const FRAME_STEPS: [u64; 12] = [1, 2, 5, 10, 25, 50, 100, 250, 500, 1_000, 2_500, 5_000];
/// Time-ruler label steps, in seconds.
const SECOND_STEPS: [u64; 10] = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600];

/// Linear map from frames to x: `x = origin_x + frame * px_per_frame`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeAxis {
    pub origin_x: f32,
    pub px_per_frame: f32,
}

impl TimeAxis {
    /// Fits `visible_frames` into `width` pixels starting at `origin_x`.
    #[must_use]
    pub fn fit(origin_x: f32, width: f32, visible_frames: u64) -> Self {
        Self { origin_x, px_per_frame: width.max(1.0) / visible_frames.max(1) as f32 }
    }

    #[must_use]
    pub fn x_of(&self, frame: f64) -> f32 {
        self.origin_x + frame as f32 * self.px_per_frame
    }

    /// The whole frame nearest to `x`; never before frame 0.
    #[must_use]
    pub fn frame_at(&self, x: f32) -> u64 {
        let frame = ((x - self.origin_x) / self.px_per_frame).round();
        if frame.is_finite() && frame > 0.0 { frame as u64 } else { 0 }
    }

    /// x of the time-ruler tick for `seconds` at `fps` frames per second.
    #[must_use]
    pub fn x_of_seconds(&self, seconds: u64, fps: f32) -> f32 {
        self.x_of(seconds as f64 * f64::from(fps))
    }
}

/// Frames to show: the scene and some room past its end, where the lanes are
/// drawn darker, so the end of the scene is visible.
#[must_use]
pub fn visible_frames(duration_frames: u64) -> u64 {
    duration_frames.max(1) + (duration_frames / 8).max(1)
}

/// The smallest step whose labels stay at least `min_spacing_px` apart when
/// one unit is `px_per_unit` wide; the largest step when none is wide enough.
#[must_use]
fn step_for(steps: &[u64], px_per_unit: f32, min_spacing_px: f32) -> u64 {
    steps.iter().copied().find(|&step| step as f32 * px_per_unit >= min_spacing_px).or_else(|| steps.last().copied()).unwrap_or(1)
}

#[must_use]
pub fn frame_step(axis: &TimeAxis, min_spacing_px: f32) -> u64 {
    step_for(&FRAME_STEPS, axis.px_per_frame, min_spacing_px)
}

#[must_use]
pub fn second_step(axis: &TimeAxis, fps: f32, min_spacing_px: f32) -> u64 {
    let fps = if fps.is_finite() && fps > 0.0 { fps } else { 1.0 };
    step_for(&SECOND_STEPS, axis.px_per_frame * fps, min_spacing_px)
}

/// `m:ss` label of the time ruler.
#[must_use]
pub fn minutes_seconds(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_ruler_marks_each_second_where_the_frame_ruler_has_its_frame() {
        let axis = TimeAxis::fit(40.0, 800.0, 400);
        for fps in [24.0_f32, 30.0, 12.5] {
            for seconds in [1_u64, 5] {
                let frames = seconds as f64 * f64::from(fps);
                assert!((axis.x_of_seconds(seconds, fps) - axis.x_of(frames)).abs() < 0.01, "{fps} fps, {seconds} s");
            }
        }
        assert!(axis.x_of_seconds(1, 30.0) > axis.x_of_seconds(1, 24.0), "a second spans more frames at a higher rate");
    }

    #[test]
    fn clicking_lands_on_the_nearest_whole_frame_and_never_before_zero() {
        let axis = TimeAxis::fit(40.0, 800.0, 333);
        for frame in [0_u64, 1, 17, 332] {
            let x = axis.x_of(frame as f64);
            assert_eq!(axis.frame_at(x), frame);
            assert_eq!(axis.frame_at(x + axis.px_per_frame * 0.4), frame, "inside the frame's half");
        }
        assert_eq!(axis.frame_at(axis.origin_x - 500.0), 0);
    }

    #[test]
    fn ruler_labels_keep_their_spacing_at_every_zoom() {
        let min_spacing = 50.0;
        for width in [120.0_f32, 400.0, 1_600.0, 10_000.0] {
            for frames in [10_u64, 360, 20_000] {
                let axis = TimeAxis::fit(0.0, width, frames);
                let frames_step = frame_step(&axis, min_spacing);
                let seconds_step = second_step(&axis, 24.0, min_spacing);
                let frame_px = frames_step as f32 * axis.px_per_frame;
                let second_px = seconds_step as f32 * axis.px_per_frame * 24.0;
                let largest = (frames_step == *FRAME_STEPS.last().unwrap(), seconds_step == *SECOND_STEPS.last().unwrap());
                assert!(frame_px >= min_spacing || largest.0, "width {width}, {frames} frames: frame labels {frame_px}px apart");
                assert!(second_px >= min_spacing || largest.1, "width {width}, {frames} frames: time labels {second_px}px apart");
                if let Some(smaller) = FRAME_STEPS.iter().rev().find(|&&s| s < frames_step) {
                    assert!((*smaller as f32) * axis.px_per_frame < min_spacing, "a smaller frame step would also fit");
                }
            }
        }
    }
}
