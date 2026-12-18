use std::fmt::Write;

use crate::FrameBuffer;
use crate::blend::BlendMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpriteRect {
    pub frame_index: usize,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpriteSheet {
    pub image: FrameBuffer,
    pub rects: Vec<SpriteRect>,
}

impl SpriteSheet {
    /// Serialize the sprite atlas rects into a clean JSON document (zero external deps).
    #[must_use]
    pub fn to_atlas_json(&self) -> String {
        let mut out = format!("{{\"width\":{},\"height\":{},\"frames\":[", self.image.width, self.image.height);
        for (i, r) in self.rects.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "{{\"frame\":{},\"x\":{},\"y\":{},\"w\":{},\"h\":{}}}", r.frame_index, r.x, r.y, r.width, r.height);
        }
        out.push_str("]}");
        out
    }
}

/// Pack a sequence of equal-sized frames into a grid sprite sheet with `columns` per row.
#[must_use]
pub fn pack_sprite_sheet(frames: &[FrameBuffer], columns: u32) -> SpriteSheet {
    if frames.is_empty() {
        return SpriteSheet { image: FrameBuffer::filled(0, 0, [0, 0, 0, 0]), rects: Vec::new() };
    }
    let cols = columns.max(1).min(frames.len() as u32);
    let rows = (frames.len() as u32).div_ceil(cols);
    let cell_w = frames.iter().map(|f| f.width).max().unwrap_or(0);
    let cell_h = frames.iter().map(|f| f.height).max().unwrap_or(0);
    let total_w = cell_w.saturating_mul(cols);
    let total_h = cell_h.saturating_mul(rows);

    let mut image = FrameBuffer::filled(total_w, total_h, [0, 0, 0, 0]);
    let mut rects = Vec::with_capacity(frames.len());
    for (idx, frame) in frames.iter().enumerate() {
        let col = (idx as u32) % cols;
        let row = (idx as u32) / cols;
        let x = col * cell_w;
        let y = row * cell_h;
        image.blit(frame, x as i32, y as i32, BlendMode::Normal);
        rects.push(SpriteRect { frame_index: idx, x, y, width: frame.width, height: frame.height });
    }
    SpriteSheet { image, rects }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packs_frames_into_grid_and_emits_atlas_json() {
        let frames = vec![
            FrameBuffer::filled(4, 4, [255, 0, 0, 255]),
            FrameBuffer::filled(4, 4, [0, 255, 0, 255]),
            FrameBuffer::filled(4, 4, [0, 0, 255, 255]),
        ];
        let sheet = pack_sprite_sheet(&frames, 2);
        assert_eq!((sheet.image.width, sheet.image.height), (8, 8));
        assert_eq!(sheet.rects.len(), 3);
        assert_eq!(sheet.image.get_pixel(5, 1), Some([0, 255, 0, 255]));
        assert_eq!(sheet.image.get_pixel(1, 5), Some([0, 0, 255, 255]));
        let json = sheet.to_atlas_json();
        assert!(json.contains("\"width\":8"));
        assert!(json.contains("\"frame\":2"));
    }
}
