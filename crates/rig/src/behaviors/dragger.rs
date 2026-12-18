use puppetcraft_geom::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AfterDrag {
    HoldInPlace,
    #[default]
    ReturnToRest,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DraggerParams {
    pub after_drag: AfterDrag,
    pub return_stiffness: f32,
    pub damping: f32,
}

impl Default for DraggerParams {
    fn default() -> Self {
        Self { after_drag: AfterDrag::ReturnToRest, return_stiffness: 18.0, damping: 6.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct DraggerState {
    pub rest: Vec2,
    pub position: Vec2,
    pub velocity: Vec2,
    pub dragging: bool,
}

impl DraggerState {
    #[must_use]
    pub const fn new(rest: Vec2) -> Self {
        Self { rest, position: rest, velocity: Vec2::ZERO, dragging: false }
    }

    pub fn begin_drag(&mut self, pointer: Vec2) {
        if pointer.x.is_finite() && pointer.y.is_finite() {
            self.dragging = true;
            self.position = pointer;
            self.velocity = Vec2::ZERO;
        }
    }

    pub fn update_drag(&mut self, pointer: Vec2) {
        if self.dragging && pointer.x.is_finite() && pointer.y.is_finite() {
            self.position = pointer;
        }
    }

    pub fn end_drag(&mut self) {
        self.dragging = false;
    }

    pub fn step(&mut self, dt: f32, params: DraggerParams) -> Vec2 {
        if self.dragging || !dt.is_finite() || dt <= 0.0 {
            return self.position;
        }
        if params.after_drag == AfterDrag::ReturnToRest {
            let dt = dt.min(0.05);
            let k = params.return_stiffness.clamp(0.1, 200.0);
            let c = params.damping.clamp(0.1, 50.0);
            let disp = self.rest - self.position;
            let acc = Vec2::new(disp.x * k - self.velocity.x * c, disp.y * k - self.velocity.y * c);
            self.velocity = self.velocity + acc.scale(dt);
            self.position = self.position + self.velocity.scale(dt);
        }
        self.position
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragger_returns_to_rest_after_release() {
        let mut d = DraggerState::new(Vec2::ZERO);
        d.begin_drag(Vec2::new(100.0, 0.0));
        d.end_drag();
        for _ in 0..180 {
            d.step(1.0 / 60.0, DraggerParams::default());
        }
        assert!(d.position.length() < 1.0);
    }
}
