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
use puppetcraft_rig::{PartTag, PuppetLayer};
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
        draw_layer(&mut fb, &puppet.root, cx, cy, scale, evaluated);
    }
    fb
}

fn draw_layer(fb: &mut FrameBuffer, layer: &PuppetLayer, cx: f32, cy: f32, scale: f32, eval: &EvaluatedFrame) {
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
        let base_x = layer.bounds.map_or(0, |b| b.min.x.round() as i32) + dx;
        let base_y = layer.bounds.map_or(0, |b| b.min.y.round() as i32) + dy;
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
            for side in [-1.0_f32, 1.0_f32] {
                fb.fill_circle(hx + side * eye_dx, eye_y, eye_r, [255, 255, 255, alpha]);
                fb.fill_circle(hx + side * eye_dx + eval.pose.gaze.x * 6.0, eye_y + eval.pose.gaze.y * 6.0, eye_r * 0.48, [32, 22, 18, alpha]);
            }
        }
        if layer.tags.contains(&PartTag::Mouth) || layer.tags.contains(&PartTag::NeutralMouth) {
            let r = scale * 0.44;
            let mouth_w = (r * 0.28) as i32;
            let mouth_h = match eval.viseme {
                Viseme::Neutral => 3,
                Viseme::Ah | Viseme::Oh => 16,
                _ => 9,
            };
            let my = (hy + r * 0.42) as i32;
            fb.fill_rect(hx as i32 - mouth_w, my - mouth_h / 2, hx as i32 + mouth_w, my + mouth_h / 2, [184, 74, 82, alpha]);
        }
    }

    for child in &layer.children {
        draw_layer(fb, child, cx, cy, scale, eval);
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
}
