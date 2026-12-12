use serde::{Deserialize, Serialize};

use crate::{Rect, Vec2};

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Mesh2D {
    pub vertices: Vec<Vec2>,
    pub uvs: Vec<Vec2>,
    pub triangles: Vec<[usize; 3]>,
}

impl Mesh2D {
    /// Subdivide a rectangular region into a regular 2D triangle mesh (`cols x rows` quads).
    #[must_use]
    pub fn grid(bounds: Rect, cols: usize, rows: usize) -> Self {
        let cols = cols.max(1);
        let rows = rows.max(1);
        let w = bounds.width();
        let h = bounds.height();
        let vx = cols + 1;
        let vy = rows + 1;

        let mut vertices = Vec::with_capacity(vx * vy);
        let mut uvs = Vec::with_capacity(vx * vy);
        for r in 0..vy {
            let v = r as f32 / rows as f32;
            for c in 0..vx {
                let u = c as f32 / cols as f32;
                vertices.push(Vec2::new(bounds.min.x + u * w, bounds.min.y + v * h));
                uvs.push(Vec2::new(u, v));
            }
        }

        let mut triangles = Vec::with_capacity(cols * rows * 2);
        for r in 0..rows {
            for c in 0..cols {
                let i0 = r * vx + c;
                let i1 = i0 + 1;
                let i2 = i0 + vx;
                let i3 = i2 + 1;
                triangles.push([i0, i1, i3]);
                triangles.push([i0, i3, i2]);
            }
        }

        Self { vertices, uvs, triangles }
    }

    #[must_use]
    pub fn bounds(&self) -> Option<Rect> {
        let first = *self.vertices.first()?;
        let mut min = first;
        let mut max = first;
        for &v in &self.vertices[1..] {
            min.x = min.x.min(v.x);
            min.y = min.y.min(v.y);
            max.x = max.x.max(v.x);
            max.y = max.y.max(v.y);
        }
        Some(Rect { min, max })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_mesh_generates_expected_vertex_and_triangle_counts() {
        let bounds = Rect::from_min_size(Vec2::new(10.0, 20.0), Vec2::new(100.0, 50.0));
        let mesh = Mesh2D::grid(bounds, 4, 2);
        assert_eq!(mesh.vertices.len(), 15);
        assert_eq!(mesh.uvs.len(), 15);
        assert_eq!(mesh.triangles.len(), 16);
        let computed = mesh.bounds().expect("non-empty mesh bounds");
        assert!((computed.width() - 100.0).abs() < 1e-4);
        assert!((computed.height() - 50.0).abs() < 1e-4);
    }
}
