use puppetcraft_geom::{Mesh2D, Vec2};

use crate::RigPin;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PinControl {
    pub rest_pos: Vec2,
    pub target_pos: Vec2,
    pub fixed: bool,
}

impl PinControl {
    #[must_use]
    pub fn from_rig_pin(pin: &RigPin, target_pos: Vec2) -> Self {
        Self { rest_pos: pin.position, target_pos: if pin.fixed { pin.position } else { target_pos }, fixed: pin.fixed }
    }
}

/// Pure-Rust smooth inverse-distance-weighted 2D mesh warp driven by fixed and movable rig pins.
/// Fixed pins anchor nearby vertices with zero displacement while movable pins smoothly pull the mesh.
#[must_use]
pub fn deform_mesh_with_pins(rest_mesh: &Mesh2D, controls: &[PinControl], falloff_power: f32) -> Mesh2D {
    if controls.is_empty() || rest_mesh.vertices.is_empty() {
        return rest_mesh.clone();
    }
    let power = falloff_power.clamp(1.0, 6.0);
    let epsilon = 1e-3_f32;
    let mut deformed = rest_mesh.clone();

    for (dst, &rest_v) in deformed.vertices.iter_mut().zip(&rest_mesh.vertices) {
        let mut weighted_disp = Vec2::ZERO;
        let mut total_weight = 0.0_f32;
        let mut exact_match: Option<Vec2> = None;

        for ctrl in controls {
            let d = (rest_v - ctrl.rest_pos).length();
            let disp = if ctrl.fixed { Vec2::ZERO } else { ctrl.target_pos - ctrl.rest_pos };
            if d < epsilon {
                exact_match = Some(disp);
                break;
            }
            let w = 1.0 / d.powf(power);
            weighted_disp = weighted_disp + disp.scale(w);
            total_weight += w;
        }

        let final_disp = if let Some(exact) = exact_match {
            exact
        } else if total_weight > 0.0 {
            weighted_disp.scale(1.0 / total_weight)
        } else {
            Vec2::ZERO
        };

        *dst = rest_v + final_disp;
    }

    deformed
}

#[cfg(test)]
mod tests {
    use super::*;
    use puppetcraft_geom::Rect;

    #[test]
    fn fixed_pin_anchors_nearby_vertices_while_movable_pin_warps_mesh() {
        let mesh = Mesh2D::grid(Rect::from_min_size(Vec2::ZERO, Vec2::new(100.0, 100.0)), 4, 4);
        let controls = [
            PinControl { rest_pos: Vec2::new(0.0, 0.0), target_pos: Vec2::new(0.0, 0.0), fixed: true },
            PinControl { rest_pos: Vec2::new(100.0, 100.0), target_pos: Vec2::new(130.0, 120.0), fixed: false },
        ];
        let warped = deform_mesh_with_pins(&mesh, &controls, 2.0);

        let anchor_v = warped.vertices[0];
        let tip_v = *warped.vertices.last().unwrap();
        assert!((anchor_v - Vec2::ZERO).length() < 1e-3);
        assert!((tip_v - Vec2::new(130.0, 120.0)).length() < 1e-3);

        // Midpoint should move more than anchor and less than tip
        let mid_idx = warped.vertices.len() / 2;
        let mid_disp = (warped.vertices[mid_idx] - mesh.vertices[mid_idx]).length();
        let tip_disp = (tip_v - *mesh.vertices.last().unwrap()).length();
        assert!(mid_disp > 1.0 && mid_disp < tip_disp);
    }
}
