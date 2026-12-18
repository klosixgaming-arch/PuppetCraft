use serde::{Deserialize, Serialize};

use crate::rng::SplitMix64;
use crate::{Rect, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Camera2D {
    pub position: Vec2,
    pub zoom: f32,
    pub rotation_rad: f32,
    pub viewport_width: f32,
    pub viewport_height: f32,
}

impl Default for Camera2D {
    fn default() -> Self {
        Self { position: Vec2::ZERO, zoom: 1.0, rotation_rad: 0.0, viewport_width: 1920.0, viewport_height: 1080.0 }
    }
}

impl Camera2D {
    #[must_use]
    pub fn safe_zoom(self) -> f32 {
        if self.zoom.is_finite() { self.zoom.clamp(0.05, 64.0) } else { 1.0 }
    }

    #[must_use]
    pub fn world_to_screen(self, world: Vec2) -> Vec2 {
        let rel = world - self.position;
        let (sin, cos) = (-self.rotation_rad).sin_cos();
        let rot = Vec2::new(rel.x * cos - rel.y * sin, rel.x * sin + rel.y * cos);
        let z = self.safe_zoom();
        Vec2::new(rot.x * z + self.viewport_width * 0.5, rot.y * z + self.viewport_height * 0.5)
    }

    #[must_use]
    pub fn screen_to_world(self, screen: Vec2) -> Vec2 {
        let z = self.safe_zoom();
        let centered = Vec2::new((screen.x - self.viewport_width * 0.5) / z, (screen.y - self.viewport_height * 0.5) / z);
        let (sin, cos) = self.rotation_rad.sin_cos();
        let rot = Vec2::new(centered.x * cos - centered.y * sin, centered.x * sin + centered.y * cos);
        rot + self.position
    }

    /// Deterministic handheld camera offset for frame index `frame`.
    #[must_use]
    pub fn with_handheld_shake(self, frame: u64, amplitude_px: f32, seed: u64) -> Self {
        if !amplitude_px.is_finite() || amplitude_px <= 0.0 {
            return self;
        }
        let mut rng = SplitMix64::new(seed ^ frame.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let dx = rng.next_f32_signed() * amplitude_px;
        let dy = rng.next_f32_signed() * amplitude_px;
        let drot = rng.next_f32_signed() * (amplitude_px * 0.001);
        Self { position: self.position + Vec2::new(dx, dy), rotation_rad: self.rotation_rad + drot, ..self }
    }

    /// Broadcast action-safe or title-safe inner rectangle (`margin_ratio` in `0.0..0.45`).
    #[must_use]
    pub fn safe_zone_rect(self, margin_ratio: f32) -> Rect {
        let m = if margin_ratio.is_finite() { margin_ratio.clamp(0.0, 0.45) } else { 0.05 };
        let mx = self.viewport_width * m;
        let my = self.viewport_height * m;
        Rect { min: Vec2::new(mx, my), max: Vec2::new(self.viewport_width - mx, self.viewport_height - my) }
    }

    /// Rule-of-thirds vertical and horizontal guide coordinates in screen pixels.
    #[must_use]
    pub fn rule_of_thirds_lines(self) -> ([f32; 2], [f32; 2]) {
        ([self.viewport_width / 3.0, self.viewport_width * (2.0 / 3.0)], [self.viewport_height / 3.0, self.viewport_height * (2.0 / 3.0)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_world_screen_round_trips() {
        let cam = Camera2D { position: Vec2::new(120.0, -45.0), zoom: 2.0, rotation_rad: 0.35, viewport_width: 1280.0, viewport_height: 720.0 };
        let world = Vec2::new(250.0, 90.0);
        let screen = cam.world_to_screen(world);
        let back = cam.screen_to_world(screen);
        assert!((back.x - world.x).abs() < 1e-3);
        assert!((back.y - world.y).abs() < 1e-3);

        let shaken = cam.with_handheld_shake(12, 4.0, 99);
        assert_eq!(shaken, cam.with_handheld_shake(12, 4.0, 99));
        assert_ne!(shaken.position, cam.position);

        let safe = cam.safe_zone_rect(0.1);
        assert!((safe.min.x - 128.0).abs() < 1e-3);
    }
}
