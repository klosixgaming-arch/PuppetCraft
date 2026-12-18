pub mod camera;
pub mod easing;
pub mod mesh;
pub mod rng;

use std::ops::{Add, Sub};

pub use camera::Camera2D;
pub use easing::{CurveTrack, Easing, Keyframe};
pub use mesh::Mesh2D;
pub use rng::SplitMix64;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    #[must_use]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    #[must_use]
    pub fn scale(self, s: f32) -> Self {
        Self { x: self.x * s, y: self.y * s }
    }

    #[must_use]
    pub fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
}

impl Add for Vec2 {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self { x: self.x + other.x, y: self.y + other.y }
    }
}

impl Sub for Vec2 {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self { x: self.x - other.x, y: self.y - other.y }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Transform2D {
    pub position: Vec2,
    pub rotation_rad: f32,
    pub scale: Vec2,
    pub anchor: Vec2,
}

impl Default for Transform2D {
    fn default() -> Self {
        Self { position: Vec2::ZERO, rotation_rad: 0.0, scale: Vec2::new(1.0, 1.0), anchor: Vec2::ZERO }
    }
}

impl Transform2D {
    #[must_use]
    pub fn apply_point(self, point: Vec2) -> Vec2 {
        let local = point - self.anchor;
        let scaled = Vec2::new(local.x * self.scale.x, local.y * self.scale.y);
        let (sin, cos) = self.rotation_rad.sin_cos();
        let rotated = Vec2::new(scaled.x * cos - scaled.y * sin, scaled.x * sin + scaled.y * cos);
        rotated + self.position
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Rect {
    pub min: Vec2,
    pub max: Vec2,
}

impl Rect {
    #[must_use]
    pub const fn from_min_size(min: Vec2, size: Vec2) -> Self {
        Self { min, max: Vec2::new(min.x + size.x, min.y + size.y) }
    }

    #[must_use]
    pub fn width(self) -> f32 {
        (self.max.x - self.min.x).max(0.0)
    }

    #[must_use]
    pub fn height(self) -> f32 {
        (self.max.y - self.min.y).max(0.0)
    }

    #[must_use]
    pub fn contains(self, point: Vec2) -> bool {
        point.x >= self.min.x && point.x <= self.max.x && point.y >= self.min.y && point.y <= self.max.y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transform_moves_and_rotates_point() {
        let t =
            Transform2D { position: Vec2::new(10.0, 5.0), rotation_rad: std::f32::consts::FRAC_PI_2, scale: Vec2::new(2.0, 1.0), anchor: Vec2::ZERO };
        let out = t.apply_point(Vec2::new(1.0, 0.0));
        assert!((out.x - 10.0).abs() < 1e-4);
        assert!(out.y > 6.5);
    }

    #[test]
    fn rect_contains_interior_point() {
        let r = Rect::from_min_size(Vec2::new(0.0, 0.0), Vec2::new(100.0, 50.0));
        assert!(r.contains(Vec2::new(50.0, 25.0)));
        assert!(!r.contains(Vec2::new(120.0, 25.0)));
    }
}
