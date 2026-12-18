pub mod apng;
pub mod blend;
pub mod export;
pub mod gif;
pub mod raster;
pub mod spritesheet;

pub use apng::encode_apng;
pub use blend::{BlendMode, blend_rgba, linear_to_srgb, srgb_to_linear};
pub use export::{encode_pam, encode_ppm, encode_tga};
pub use gif::encode_gif;
use puppetcraft_doc::{Document, EvaluatedFrame};
use puppetcraft_lipsync::Viseme;
use puppetcraft_rig::{
    PartTag, PuppetLayer,
    behavior::{self, BehaviorKind},
};
pub use spritesheet::{SpriteRect, SpriteSheet, pack_sprite_sheet};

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

    pub fn blend_pixel(&mut self, x: i32, y: i32, color: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let idx = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
        let sa = f32::from(color[3]) / 255.0;
        let inv = 1.0 - sa;
        self.rgba[idx] = (f32::from(color[0]) * sa + f32::from(self.rgba[idx]) * inv).round() as u8;
        self.rgba[idx + 1] = (f32::from(color[1]) * sa + f32::from(self.rgba[idx + 1]) * inv).round() as u8;
        self.rgba[idx + 2] = (f32::from(color[2]) * sa + f32::from(self.rgba[idx + 2]) * inv).round() as u8;
        self.rgba[idx + 3] = 255;
    }

    pub fn fill_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: [u8; 4]) {
        let min_x = x0.max(0);
        let min_y = y0.max(0);
        let max_x = x1.min(self.width as i32);
        let max_y = y1.min(self.height as i32);
        for y in min_y..max_y {
            for x in min_x..max_x {
                self.blend_pixel(x, y, color);
            }
        }
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, radius: f32, color: [u8; 4]) {
        if radius <= 0.0 {
            return;
        }
        let r2 = radius * radius;
        let min_x = (cx - radius).floor() as i32;
        let max_x = (cx + radius).ceil() as i32;
        let min_y = (cy - radius).floor() as i32;
        let max_y = (cy + radius).ceil() as i32;
        for y in min_y..=max_y {
            let dy = y as f32 - cy;
            for x in min_x..=max_x {
                let dx = x as f32 - cx;
                if dx * dx + dy * dy <= r2 {
                    self.blend_pixel(x, y, color);
                }
            }
        }
    }
}

#[must_use]
pub fn render_frame(doc: &Document, evaluated: &EvaluatedFrame) -> FrameBuffer {
    let Some(scene) = doc.scenes.get(evaluated.scene_index) else {
        return FrameBuffer::filled(640, 360, [24, 24, 30, 255]);
    };
    let mut fb = FrameBuffer::filled(scene.width, scene.height, [24, 24, 30, 255]);
    let cx = scene.width as f32 * 0.5;
    let cy = scene.height as f32 * 0.5;
    let scale = (scene.width.min(scene.height) as f32) * 0.35;
    for puppet in &scene.puppets {
        let jaw_scale =
            puppet.behaviors.iter().find(|b| b.kind == BehaviorKind::MouthSync && b.enabled).map(behavior::mouth_jaw_scale).unwrap_or(1.0);
        draw_layer(&mut fb, &puppet.root, cx, cy, scale, evaluated, jaw_scale);
    }
    fb
}

fn draw_layer(fb: &mut FrameBuffer, layer: &PuppetLayer, cx: f32, cy: f32, scale: f32, eval: &EvaluatedFrame, jaw_scale: f32) {
    if !layer.visible || layer.opacity <= 0.0 {
        return;
    }
    let alpha_scale = layer.opacity.clamp(0.0, 1.0);
    let alpha = (alpha_scale * 255.0).round() as u8;
    let hx = cx + eval.pose.head_offset.x * 40.0;
    let hy = cy - scale * 0.28 + eval.pose.head_offset.y * 40.0;

    if let Some(ref pix) = layer.pixels {
        let dx = if layer.tags.contains(&PartTag::Head) { (eval.pose.head_offset.x * 40.0).round() as i32 } else { 0 };
        let dy = if layer.tags.contains(&PartTag::Head) { (eval.pose.head_offset.y * 40.0).round() as i32 } else { 0 };
        // Eyebrow layers ride the tracked brow raise, like Head layers ride head offset.
        let brow_dy = if layer.tags.contains(&PartTag::LeftEyebrow) || layer.tags.contains(&PartTag::RightEyebrow) {
            (-eval.pose.brow_raise.clamp(-1.0, 1.0) * 24.0).round() as i32
        } else {
            0
        };
        let base_x = layer.bounds.map_or(0, |b| b.min.x.round() as i32) + dx;
        let base_y = layer.bounds.map_or(0, |b| b.min.y.round() as i32) + dy + brow_dy;
        for py in 0..pix.height {
            for px in 0..pix.width {
                let idx = ((py as usize) * (pix.width as usize) + (px as usize)) * 4;
                if idx + 3 < pix.rgba.len() {
                    let a = (f32::from(pix.rgba[idx + 3]) * alpha_scale).round() as u8;
                    if a > 0 {
                        fb.blend_pixel(base_x + px as i32, base_y + py as i32, [pix.rgba[idx], pix.rgba[idx + 1], pix.rgba[idx + 2], a]);
                    }
                }
            }
        }
    } else {
        if layer.tags.contains(&PartTag::Torso) {
            let w = (scale * 0.5) as i32;
            let h = (scale * 0.55) as i32;
            fb.fill_rect(cx as i32 - w, cy as i32, cx as i32 + w, cy as i32 + h * 2, [116, 184, 68, alpha]);
        }
        if layer.tags.contains(&PartTag::Head) {
            let r = scale * 0.44;
            fb.fill_circle(hx, hy, r, [154, 91, 54, alpha]);
            let eye_dx = r * 0.34;
            let eye_y = hy - r * 0.1;
            let eye_r = r * 0.18;
            // Tracked head tilt shears the eyes around the head centre — a cheap stand-in for
            // rotating raster artwork until per-layer rotation lands. Sides are viewer-relative:
            // the screen-left eye reads left_eye_open, matching how the live controls label them.
            let tilt_dy = eval.pose.head_tilt_rad.sin() * eye_dx;
            let brow_lift = eval.pose.brow_raise.clamp(-1.0, 1.0) * eye_r * 0.5;
            for (side, open) in [(-1.0_f32, eval.pose.left_eye_open), (1.0_f32, eval.pose.right_eye_open)] {
                let eye_cx = hx + side * eye_dx;
                let eye_cy = eye_y - side * tilt_dy;
                fb.fill_circle(eye_cx, eye_cy, eye_r, [255, 255, 255, alpha]);
                fb.fill_circle(eye_cx + eval.pose.gaze.x * 6.0, eye_cy + eval.pose.gaze.y * 6.0, eye_r * 0.48, [32, 22, 18, alpha]);
                // A blink: an eyelid in the head's own skin colour covers the top of the eye as
                // openness falls; fully closed hides the white entirely.
                let lid = ((1.0 - open.clamp(0.0, 1.0)) * 2.0 * eye_r).round() as i32;
                if lid > 0 {
                    fb.fill_rect(
                        (eye_cx - eye_r) as i32,
                        (eye_cy - eye_r) as i32,
                        (eye_cx + eye_r) as i32,
                        (eye_cy - eye_r + lid as f32) as i32,
                        [154, 91, 54, alpha],
                    );
                }
                // Simple brows sit above each eye and follow brow raise.
                let brow_y = eye_cy - eye_r * 1.4 - brow_lift;
                fb.fill_rect((eye_cx - eye_r * 0.8) as i32, brow_y as i32, (eye_cx + eye_r * 0.8) as i32, (brow_y + 2.0) as i32, [60, 40, 30, alpha]);
            }
        }
        if layer.tags.contains(&PartTag::Mouth) || layer.tags.contains(&PartTag::NeutralMouth) {
            let r = scale * 0.44;
            let mouth_w = (r * 0.28) as i32;
            // Illustrative opening profile per shape; kept in step with the stage's demo puppet
            // so exports and the live view agree on which shapes read as open.
            let base_h = match eval.viseme {
                Viseme::Neutral => 3,
                Viseme::M => 4,
                Viseme::F => 6,
                Viseme::S => 7,
                Viseme::Woo => 8,
                Viseme::R => 9,
                Viseme::L => 10,
                Viseme::D => 11,
                Viseme::Uh => 12,
                Viseme::Ee => 13,
                Viseme::Oh => 15,
                Viseme::Ah => 17,
            };
            // Jaw Scale stretches or shrinks every opening; the stage's table keeps this ratio in step.
            let mouth_h = ((base_h as f32) * jaw_scale).round().max(1.0) as i32;
            let my = (hy + r * 0.42) as i32;
            fb.fill_rect(hx as i32 - mouth_w, my - mouth_h / 2, hx as i32 + mouth_w, my + mouth_h / 2, [184, 74, 82, alpha]);
        }
    }

    for child in &layer.children {
        draw_layer(fb, child, cx, cy, scale, eval, jaw_scale);
    }
}

/// Pure-Rust deterministic PNG encoder (ISO/IEC 15948, stored zlib deflate blocks, zero external dependencies).
#[must_use]
pub fn encode_png(fb: &FrameBuffer) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&fb.width.to_be_bytes());
    ihdr.extend_from_slice(&fb.height.to_be_bytes());
    ihdr.push(8);
    ihdr.push(6);
    ihdr.push(0);
    ihdr.push(0);
    ihdr.push(0);
    write_png_chunk(&mut out, b"IHDR", &ihdr);

    let row_bytes = (fb.width as usize).saturating_mul(4);
    let mut raw_scanlines = Vec::with_capacity((row_bytes + 1).saturating_mul(fb.height as usize));
    for y in 0..(fb.height as usize) {
        raw_scanlines.push(0);
        let start = y * row_bytes;
        let end = (start + row_bytes).min(fb.rgba.len());
        raw_scanlines.extend_from_slice(&fb.rgba[start..end]);
    }
    let zlib_data = wrap_stored_zlib(&raw_scanlines);
    write_png_chunk(&mut out, b"IDAT", &zlib_data);
    write_png_chunk(&mut out, b"IEND", &[]);
    out
}

fn write_png_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    let mut crc = crc32_update(0xFFFF_FFFF, chunk_type);
    crc = crc32_update(crc, data);
    out.extend_from_slice(&(!crc).to_be_bytes());
}

fn wrap_stored_zlib(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + 16);
    out.push(0x78);
    out.push(0x01);
    let chunks: Vec<&[u8]> = if data.is_empty() { vec![&[][..]] } else { data.chunks(65_535).collect() };
    for (idx, chunk) in chunks.iter().enumerate() {
        let is_final = u8::from(idx + 1 == chunks.len());
        out.push(is_final);
        let len = chunk.len() as u16;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(chunk);
    }
    let adler = adler32(data);
    out.extend_from_slice(&adler.to_be_bytes());
    out
}

fn adler32(data: &[u8]) -> u32 {
    let mut a = 1_u32;
    let mut b = 0_u32;
    for &byte in data {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

fn crc32_update(mut crc: u32, data: &[u8]) -> u32 {
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    crc
}

#[cfg(test)]
mod tests {
    use super::*;
    use puppetcraft_capture::FacePose;
    use puppetcraft_rig::behavior::ParamInput;

    #[test]
    fn jaw_scale_widens_the_drawn_mouth() {
        let mut doc = Document::sample();
        let mut counts = [0usize; 2];
        for (index, jaw_percent) in [50.0_f64, 200.0].into_iter().enumerate() {
            {
                // Scope the mutable borrow so rendering can re-borrow the document immutably afterwards.
                let mouth = doc
                    .scenes
                    .first_mut()
                    .and_then(|scene| scene.puppets.first_mut())
                    .and_then(|puppet| puppet.behaviors.iter_mut().find(|b| b.kind == BehaviorKind::MouthSync))
                    .expect("the sample puppet ships Mouth Sync");
                mouth.set_param("jaw-scale", ParamInput::Number(jaw_percent)).unwrap();
            }
            let frame = render_frame(&doc, &doc.evaluate(20, FacePose::neutral(), Viseme::Ah));
            counts[index] = frame.rgba.chunks_exact(4).filter(|pixel| pixel[0] == 184 && pixel[1] == 74 && pixel[2] == 82).count();
        }
        assert!(counts[1] > counts[0], "a wider jaw scale draws more mouth: {} vs {}", counts[0], counts[1]);
    }

    #[test]
    fn jaw_scale_is_computed_per_puppet_in_multi_puppet_scenes() {
        let mut doc = Document::sample();
        let set_jaw = |puppet: &mut puppetcraft_rig::Puppet, pct: f64| {
            let mouth = puppet.behaviors.iter_mut().find(|b| b.kind == BehaviorKind::MouthSync).unwrap();
            mouth.set_param("jaw-scale", ParamInput::Number(pct)).unwrap();
        };

        let mut both_narrow = doc.clone();
        set_jaw(&mut both_narrow.scenes[0].puppets[0], 50.0);
        let mut second_narrow = both_narrow.scenes[0].puppets[0].clone();
        second_narrow.id = "second".to_owned();
        both_narrow.scenes[0].puppets.push(second_narrow);
        let narrow_frame = render_frame(&both_narrow, &both_narrow.evaluate(20, FacePose::neutral(), Viseme::Ah));

        set_jaw(&mut doc.scenes[0].puppets[0], 50.0);
        let mut second_wide = doc.scenes[0].puppets[0].clone();
        second_wide.id = "second".to_owned();
        set_jaw(&mut second_wide, 200.0);
        doc.scenes[0].puppets.push(second_wide);
        let mixed_frame = render_frame(&doc, &doc.evaluate(20, FacePose::neutral(), Viseme::Ah));

        let mouth_pixels = |fb: &FrameBuffer| fb.rgba.chunks_exact(4).filter(|p| p[0] == 184 && p[1] == 74 && p[2] == 82).count();
        assert!(
            mouth_pixels(&mixed_frame) > mouth_pixels(&narrow_frame),
            "second puppet's wider jaw scale should render wider even when first puppet is narrow"
        );
    }

    #[test]
    fn render_frame_draws_puppet_and_changes_pixels_with_viseme() {
        let doc = Document::sample();
        let blank = FrameBuffer::filled(1280, 720, [24, 24, 30, 255]);
        let neutral = render_frame(&doc, &doc.evaluate(0, FacePose::neutral(), Viseme::Neutral));
        let ah = render_frame(&doc, &doc.evaluate(20, FacePose::neutral(), Viseme::Ah));

        assert_eq!(neutral.width, 1280);
        assert_eq!(neutral.height, 720);
        assert_ne!(neutral.rgba, blank.rgba);
        assert_ne!(neutral.rgba, ah.rgba);
    }

    #[test]
    fn encode_png_produces_valid_png_signature_and_chunks() {
        let fb = FrameBuffer::filled(8, 6, [100, 150, 200, 255]);
        let png = encode_png(&fb);
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(png.windows(4).any(|w| w == b"IHDR"));
        assert!(png.windows(4).any(|w| w == b"IDAT"));
        assert!(png.windows(4).any(|w| w == b"IEND"));
    }

    #[test]
    fn a_closed_blink_hides_sclera_and_head_tilt_changes_the_face() {
        let doc = Document::sample();
        let open_eyes = render_frame(&doc, &doc.evaluate(0, FacePose::neutral(), Viseme::Neutral));
        let mut blinked = FacePose::neutral();
        blinked.left_eye_open = 0.0;
        blinked.right_eye_open = 0.0;
        let closed = render_frame(&doc, &doc.evaluate(0, blinked, Viseme::Neutral));

        let sclera_pixels = |fb: &FrameBuffer| fb.rgba.chunks_exact(4).filter(|p| p[0] == 255 && p[1] == 255 && p[2] == 255).count();
        assert!(sclera_pixels(&closed) < sclera_pixels(&open_eyes), "a closed blink leaves fewer white eye pixels");

        let mut tilted = FacePose::neutral();
        tilted.head_tilt_rad = 0.3;
        let sheared = render_frame(&doc, &doc.evaluate(0, tilted, Viseme::Neutral));
        assert_ne!(sheared.rgba, open_eyes.rgba, "head tilt changes the rendered face");
    }
}
