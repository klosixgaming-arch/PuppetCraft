//! Playback transport: play/stop state, the playhead, playback speed, and the
//! `MM:SS:FF` timecode shown next to the transport controls.
//!
//! Everything here is pure: the GUI and automation drive it through the
//! `transport.*` commands registered on [`crate::Session`].

use std::fmt;

use serde::Serialize;

/// Slowest playback speed the transport accepts, as a multiple of real time.
pub const MIN_SPEED: f32 = 0.1;
/// Fastest playback speed the transport accepts, as a multiple of real time.
pub const MAX_SPEED: f32 = 4.0;

/// Whole frames per second used to split a frame number into seconds and frames.
///
/// Scene rates are stored as `f32`; the readout counts in whole frames, so a
/// rate is rounded to the nearest whole number. Rates that are not finite or
/// below one frame per second count as one, so the readout stays well formed.
#[must_use]
pub fn nominal_rate(fps: f32) -> u64 {
    if fps.is_finite() && fps >= 1.0 { fps.round() as u64 } else { 1 }
}

/// A frame number split into minutes, seconds and frames at a scene's rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timecode {
    pub minutes: u64,
    pub seconds: u64,
    pub frames: u64,
}

impl Timecode {
    #[must_use]
    pub fn from_frame(frame: u64, fps: f32) -> Self {
        let rate = nominal_rate(fps);
        let total_seconds = frame / rate;
        Self { minutes: total_seconds / 60, seconds: total_seconds % 60, frames: frame % rate }
    }
}

impl fmt::Display for Timecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}:{:02}", self.minutes, self.seconds, self.frames)
    }
}

/// Play/stop state, playhead and speed for the active scene.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Transport {
    playing: bool,
    frame: u64,
    speed: f32,
    /// Part of a frame carried between [`Transport::advance`] calls, in `[0, 1)`.
    #[serde(skip)]
    carry: f64,
}

impl Default for Transport {
    fn default() -> Self {
        Self { playing: false, frame: 0, speed: 1.0, carry: 0.0 }
    }
}

impl Transport {
    #[must_use]
    pub fn playing(&self) -> bool {
        self.playing
    }

    #[must_use]
    pub fn frame(&self) -> u64 {
        self.frame
    }

    #[must_use]
    pub fn speed(&self) -> f32 {
        self.speed
    }

    pub fn set_playing(&mut self, playing: bool) {
        self.playing = playing;
        self.carry = 0.0;
    }

    /// Moves the playhead to `frame`, clamped to the scene's frames `[0, duration - 1]`.
    pub fn set_frame(&mut self, frame: u64, duration_frames: u64) {
        self.frame = frame.min(last_frame(duration_frames));
        self.carry = 0.0;
    }

    /// Moves the playhead by `delta` frames, clamped to the scene's frames.
    pub fn step(&mut self, delta: i64, duration_frames: u64) {
        let target = if delta < 0 { self.frame.saturating_sub(delta.unsigned_abs()) } else { self.frame.saturating_add(delta.unsigned_abs()) };
        self.set_frame(target, duration_frames);
    }

    /// Sets the playback speed, clamped to [`MIN_SPEED`]..=[`MAX_SPEED`].
    /// Returns `false` and keeps the old speed when `speed` is not a positive finite number.
    pub fn set_speed(&mut self, speed: f32) -> bool {
        if !(speed.is_finite() && speed > 0.0) {
            return false;
        }
        self.speed = speed.clamp(MIN_SPEED, MAX_SPEED);
        true
    }

    /// Advances a playing transport by `elapsed_secs` of wall-clock time at
    /// `fps` frames per second times the playback speed. Parts of a frame carry
    /// over to the next call, so short, frequent ticks still add up.
    ///
    /// Playback stops on the scene's last frame. Returns whether the playhead moved.
    pub fn advance(&mut self, elapsed_secs: f64, fps: f32, duration_frames: u64) -> bool {
        if !self.playing || !(elapsed_secs.is_finite() && elapsed_secs > 0.0) || !(fps.is_finite() && fps > 0.0) {
            return false;
        }
        let exact = self.carry + elapsed_secs * f64::from(fps) * f64::from(self.speed);
        let whole = exact.floor();
        self.carry = exact - whole;
        let before = self.frame;
        // `as` saturates, so a huge elapsed time lands on the last frame instead of wrapping.
        let target = self.frame.saturating_add(whole as u64);
        let last = last_frame(duration_frames);
        if target >= last {
            self.frame = last;
            self.playing = false;
            self.carry = 0.0;
        } else {
            self.frame = target;
        }
        self.frame != before
    }

    /// Keeps the playhead inside a scene whose length may have changed.
    pub fn clamp_to(&mut self, duration_frames: u64) {
        self.frame = self.frame.min(last_frame(duration_frames));
    }
}

fn last_frame(duration_frames: u64) -> u64 {
    duration_frames.saturating_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timecode_rolls_frames_into_seconds_at_the_scene_rate() {
        for fps in [24.0_f32, 30.0] {
            let rate = nominal_rate(fps);
            let before = Timecode::from_frame(rate - 1, fps);
            let at = Timecode::from_frame(rate, fps);
            assert_eq!((before.seconds, before.frames), (0, rate - 1), "{fps} fps");
            assert_eq!((at.seconds, at.frames), (1, 0), "{fps} fps");
            let minute = Timecode::from_frame(rate * 60, fps);
            assert_eq!((minute.minutes, minute.seconds, minute.frames), (1, 0, 0), "{fps} fps");
        }
    }

    #[test]
    fn timecode_stays_well_formed_for_unusable_rates() {
        for fps in [0.0_f32, -24.0, 0.5, f32::NAN, f32::INFINITY] {
            let text = Timecode::from_frame(1_000, fps).to_string();
            let parts: Vec<&str> = text.split(':').collect();
            assert_eq!(parts.len(), 3, "{fps}: {text}");
            assert!(parts.iter().all(|p| p.len() >= 2 && p.chars().all(|c| c.is_ascii_digit())), "{fps}: {text}");
        }
    }

    #[test]
    fn stepping_stays_inside_the_scene() {
        let duration = 10;
        let mut transport = Transport::default();
        transport.step(-1, duration);
        assert_eq!(transport.frame(), 0);
        transport.set_frame(u64::MAX, duration);
        let last = transport.frame();
        assert!(last < duration);
        transport.step(1, duration);
        assert_eq!(transport.frame(), last);
        transport.step(-1, duration);
        assert!(transport.frame() < last);
    }

    #[test]
    fn short_ticks_add_up_to_real_time() {
        let fps = 24.0;
        let mut transport = Transport::default();
        transport.set_playing(true);
        for _ in 0..60 {
            transport.advance(1.0 / 60.0, fps, 10_000);
        }
        // One second of ticks moves about one second of frames, however small each tick is.
        let moved = transport.frame();
        assert!(moved + 1 >= nominal_rate(fps) && moved <= nominal_rate(fps), "moved {moved}");
    }

    #[test]
    fn speed_scales_how_far_playback_moves() {
        let advance_at = |speed: f32| {
            let mut transport = Transport::default();
            assert!(transport.set_speed(speed));
            transport.set_playing(true);
            transport.advance(1.0, 24.0, 10_000);
            transport.frame()
        };
        let normal = advance_at(1.0);
        assert!(advance_at(2.0) > normal);
        assert!(advance_at(0.5) < normal);
    }

    #[test]
    fn playback_stops_on_the_last_frame() {
        let duration = 48;
        let mut transport = Transport::default();
        transport.set_playing(true);
        transport.advance(1e9, 24.0, duration);
        assert!(!transport.playing());
        assert!(transport.frame() < duration);
        assert!(!transport.advance(1.0, 24.0, duration), "a stopped transport does not move");
    }
}
