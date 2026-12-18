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

    /// Hover text of a timeline bar: its name, then what it records.
    pub fn bar_tooltip(name: &str, kind: &str) -> String {
        format!("{name} – {kind}")
    }

    /// Short label of a mouth shape in the mouth-shape row.
    pub fn viseme_letter(viseme: puppetcraft_lipsync::Viseme) -> &'static str {
        use puppetcraft_lipsync::Viseme;
        match viseme {
            Viseme::Neutral => "",
            Viseme::Ah => "Ah",
            Viseme::D => "D",
            Viseme::Ee => "Ee",
            Viseme::F => "F",
            Viseme::L => "L",
            Viseme::M => "M",
            Viseme::Oh => "Oh",
            Viseme::R => "R",
            Viseme::S => "S",
            Viseme::Uh => "Uh",
            Viseme::Woo => "W",
        }
    }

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

use puppetcraft_doc::{Take, TakePayload};
use puppetcraft_lipsync::Viseme;

/// A zoom asked for by a shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoomRequest {
    In,
    Out,
    /// The scene exactly fills the lanes.
    Fit,
}

/// One mouth shape held over `[start, end)` frames of the scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VisemeSegment {
    pub start: u64,
    pub end: u64,
    pub viseme: Viseme,
}

/// The mouth shapes of a mouth-sync take as consecutive segments in scene
/// frames, clipped to the take. Other takes have none.
#[must_use]
pub fn viseme_segments(take: &Take) -> Vec<VisemeSegment> {
    let TakePayload::LipSync(keys) = &take.payload else {
        return Vec::new();
    };
    let starts: Vec<(u64, Viseme)> =
        keys.iter().map(|k| (take.start_frame.saturating_add(k.frame), k.viseme)).filter(|(f, _)| *f < take.end_frame).collect();
    starts
        .iter()
        .enumerate()
        .map(|(i, &(start, viseme))| {
            let end = starts.get(i + 1).map_or(take.end_frame, |next| next.0).max(start);
            VisemeSegment { start, end, viseme }
        })
        .filter(|segment| segment.end > segment.start)
        .collect()
}

/// Zoom limits: from the whole scene squeezed to a few pixels per second, up to
/// this many pixels per frame.
pub const MAX_PX_PER_FRAME: f32 = 60.0;
pub const MIN_PX_PER_FRAME: f32 = 0.01;

/// Zooms by `factor` keeping `anchor_frame` at the same x (the playhead stays
/// put; later frames stretch to the right). The scale stays within the limits.
#[must_use]
pub fn zoom_anchored(axis: &TimeAxis, anchor_frame: f64, factor: f32) -> TimeAxis {
    let anchor_x = axis.x_of(anchor_frame);
    let factor = if factor.is_finite() && factor > 0.0 { factor } else { 1.0 };
    let px_per_frame = (axis.px_per_frame * factor).clamp(MIN_PX_PER_FRAME, MAX_PX_PER_FRAME);
    TimeAxis { origin_x: anchor_x - anchor_frame as f32 * px_per_frame, px_per_frame }
}

/// The axis that makes the scene exactly fill the lanes: frame 0 at the left
/// edge and the end of the scene at the right edge.
#[must_use]
pub fn fit_scene(lane_left: f32, lane_width: f32, duration_frames: u64) -> TimeAxis {
    TimeAxis::fit(lane_left, lane_width, duration_frames)
}

/// Unlabelled ticks between labels: a fifth of the label step where it divides
/// evenly, else a half, else none.
#[must_use]
pub fn minor_step(major: u64) -> Option<u64> {
    [5, 2].into_iter().find(|d| major >= *d && major % d == 0).map(|d| major / d)
}

/// Zoom slider position in `[0, 1]` to a scale between `fit` and `max` pixels
/// per frame. The curve is exponential, so a short drag from fit reaches frame level.
#[must_use]
pub fn slider_to_scale(position: f32, fit: f32, max: f32) -> f32 {
    let (fit, max) = (fit.max(MIN_PX_PER_FRAME), max.max(fit));
    fit * (max / fit).powf(position.clamp(0.0, 1.0))
}

/// The slider position showing `scale`; the inverse of [`slider_to_scale`].
#[must_use]
pub fn scale_to_slider(scale: f32, fit: f32, max: f32) -> f32 {
    let (fit, max) = (fit.max(MIN_PX_PER_FRAME), max.max(fit));
    if max <= fit { 0.0 } else { ((scale.max(fit) / fit).ln() / (max / fit).ln()).clamp(0.0, 1.0) }
}

/// Scene-panel zoom levels: doubling from 1/64 (about 1.6%) to 64 (6400%).
pub const SCENE_ZOOM_LADDER: [f32; 13] = [1.0 / 64.0, 1.0 / 32.0, 1.0 / 16.0, 0.125, 0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0];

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

    #[test]
    fn zooming_keeps_the_anchor_frame_in_place_and_stretches_later_frames_right() {
        let axis = TimeAxis::fit(40.0, 800.0, 400);
        let anchor = 123.0;
        for factor in [2.0_f32, 0.5] {
            let zoomed = zoom_anchored(&axis, anchor, factor);
            assert!((zoomed.x_of(anchor) - axis.x_of(anchor)).abs() < 0.01, "factor {factor}");
            let later = anchor + 50.0;
            if factor > 1.0 {
                assert!(zoomed.x_of(later) > axis.x_of(later), "zoom in moves later frames right");
            } else {
                assert!(zoomed.x_of(later) < axis.x_of(later), "zoom out pulls later frames left");
            }
        }
    }

    #[test]
    fn zoom_stops_at_its_limits_without_moving_the_anchor() {
        let mut axis = TimeAxis::fit(40.0, 800.0, 400);
        for _ in 0..40 {
            axis = zoom_anchored(&axis, 10.0, 2.0);
        }
        assert!(axis.px_per_frame <= MAX_PX_PER_FRAME);
        for _ in 0..80 {
            axis = zoom_anchored(&axis, 10.0, 0.5);
        }
        assert!(axis.px_per_frame >= MIN_PX_PER_FRAME);
        assert!(axis.x_of(10.0).is_finite());
    }

    #[test]
    fn fit_puts_the_scene_end_on_the_right_edge() {
        for duration in [1_u64, 24, 361, 9_999] {
            let axis = fit_scene(40.0, 800.0, duration);
            assert!((axis.x_of(0.0) - 40.0).abs() < 0.01);
            assert!((axis.x_of(duration as f64) - 840.0).abs() < 0.05, "{duration}");
        }
    }

    #[test]
    fn minor_ticks_divide_the_label_step() {
        for major in [1_u64, 2, 5, 10, 25, 50, 100, 250, 1_000] {
            if let Some(minor) = minor_step(major) {
                assert!(minor < major && major % minor == 0, "{major} / {minor}");
            }
        }
        assert!(minor_step(5).is_some(), "label steps of 5 get minor ticks");
    }

    #[test]
    fn mouth_shape_segments_tile_the_take_in_order_and_stop_at_its_end() {
        use puppetcraft_lipsync::VisemeKey;
        let key = |frame, viseme| VisemeKey { frame, viseme, energy: 0.5 };
        let take = Take {
            id: "t".to_owned(),
            track: puppetcraft_doc::TrackKind::LipSync,
            name: "t".to_owned(),
            start_frame: 100,
            end_frame: 130,
            blend_in_frames: 0,
            blend_out_frames: 0,
            muted: false,
            locked: false,
            payload: TakePayload::LipSync(vec![key(0, Viseme::Ah), key(10, Viseme::Neutral), key(12, Viseme::Oh), key(40, Viseme::Ee)]),
        };
        let segments = viseme_segments(&take);
        assert!(!segments.is_empty());
        assert_eq!(segments.first().map(|s| s.start), Some(take.start_frame));
        assert_eq!(segments.last().map(|s| s.end), Some(take.end_frame), "the last shape is held to the take's end");
        assert!(segments.windows(2).all(|w| w[0].end == w[1].start), "no gaps or overlaps between segments");
        assert!(segments.iter().all(|s| s.viseme != Viseme::Ee), "a key after the take's end is dropped");
    }

    #[test]
    fn the_zoom_slider_runs_from_fit_to_the_limit_and_back() {
        let (fit, max) = (0.8_f32, MAX_PX_PER_FRAME);
        assert!((slider_to_scale(0.0, fit, max) - fit).abs() < 1e-4);
        assert!((slider_to_scale(1.0, fit, max) - max).abs() < 1e-3);
        let mut last = 0.0;
        for step in 0..=20 {
            let t = step as f32 / 20.0;
            let scale = slider_to_scale(t, fit, max);
            assert!(scale >= last, "monotonic");
            last = scale;
            assert!((scale_to_slider(scale, fit, max) - t).abs() < 1e-3, "round trip at {t}");
        }
        assert!(slider_to_scale(0.5, fit, max) < (fit + max) / 2.0, "non-linear: half way is well below the middle scale");
    }
}
