use puppetcraft_doc::{Document, EvaluatedFrame};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameBuffer {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl FrameBuffer {
    #[must_use]
    pub fn filled(width: u32, height: u32, color: [u8; 4]) -> Self {
        let pixel_count = (width as usize).saturating_mul(height as usize);
        let mut rgba = Vec::with_capacity(pixel_count.saturating_mul(4));
        for _ in 0..pixel_count {
            rgba.extend_from_slice(&color);
        }
        Self { width, height, rgba }
    }
}

#[must_use]
pub fn render_frame(doc: &Document, evaluated: &EvaluatedFrame) -> FrameBuffer {
    let (width, height) = doc.scenes.get(evaluated.scene_index).map_or((640, 360), |s| (s.width, s.height));
    FrameBuffer::filled(width, height, [24, 24, 30, 255])
}

#[cfg(test)]
mod tests {
    use super::*;
    use puppetcraft_capture::FacePose;
    use puppetcraft_lipsync::Viseme;

    #[test]
    fn render_frame_matches_scene_dimensions() {
        let doc = Document::sample();
        let eval = doc.evaluate(0, FacePose::neutral(), Viseme::Neutral);
        let fb = render_frame(&doc, &eval);
        assert_eq!(fb.width, 1280);
        assert_eq!(fb.height, 720);
        assert_eq!(fb.rgba.len(), (1280 * 720 * 4) as usize);
    }
}
