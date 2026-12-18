use crate::FrameBuffer;
use crate::blend::{BlendMode, blend_rgba};

impl FrameBuffer {
    pub fn get_pixel(&self, x: i32, y: i32) -> Option<[u8; 4]> {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return None;
        }
        let idx = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
        Some([self.rgba[idx], self.rgba[idx + 1], self.rgba[idx + 2], self.rgba[idx + 3]])
    }

    pub fn blend_pixel_with_mode(&mut self, x: i32, y: i32, color: [u8; 4], mode: BlendMode) {
        if let Some(dst) = self.get_pixel(x, y) {
            let out = blend_rgba(dst, color, mode);
            let idx = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
            self.rgba[idx..idx + 4].copy_from_slice(&out);
        }
    }

    /// Bresenham line rasterizer.
    pub fn draw_line(&mut self, mut x0: i32, mut y0: i32, x1: i32, y1: i32, color: [u8; 4]) {
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.blend_pixel(x0, y0, color);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    pub fn draw_rect_outline(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: [u8; 4]) {
        self.draw_line(x0, y0, x1, y0, color);
        self.draw_line(x1, y0, x1, y1, color);
        self.draw_line(x1, y1, x0, y1, color);
        self.draw_line(x0, y1, x0, y0, color);
    }

    pub fn blit(&mut self, src: &Self, dst_x: i32, dst_y: i32, mode: BlendMode) {
        for sy in 0..src.height as i32 {
            for sx in 0..src.width as i32 {
                if let Some(px) = src.get_pixel(sx, sy) {
                    self.blend_pixel_with_mode(dst_x + sx, dst_y + sy, px, mode);
                }
            }
        }
    }

    #[must_use]
    pub fn flip_horizontal(&self) -> Self {
        let mut out = Self::filled(self.width, self.height, [0, 0, 0, 0]);
        for y in 0..self.height as usize {
            for x in 0..self.width as usize {
                let src_i = (y * self.width as usize + x) * 4;
                let dst_x = self.width as usize - 1 - x;
                let dst_i = (y * self.width as usize + dst_x) * 4;
                out.rgba[dst_i..dst_i + 4].copy_from_slice(&self.rgba[src_i..src_i + 4]);
            }
        }
        out
    }

    #[must_use]
    pub fn scale_nearest(&self, new_width: u32, new_height: u32) -> Self {
        if self.width == 0 || self.height == 0 || new_width == 0 || new_height == 0 {
            return Self::filled(new_width, new_height, [0, 0, 0, 0]);
        }
        let mut out = Self::filled(new_width, new_height, [0, 0, 0, 0]);
        for y in 0..new_height {
            let sy = (u64::from(y) * u64::from(self.height) / u64::from(new_height)) as usize;
            for x in 0..new_width {
                let sx = (u64::from(x) * u64::from(self.width) / u64::from(new_width)) as usize;
                let src_i = (sy * self.width as usize + sx) * 4;
                let dst_i = (y as usize * new_width as usize + x as usize) * 4;
                out.rgba[dst_i..dst_i + 4].copy_from_slice(&self.rgba[src_i..src_i + 4]);
            }
        }
        out
    }

    #[must_use]
    pub fn scale_bilinear(&self, new_width: u32, new_height: u32) -> Self {
        if self.width == 0 || self.height == 0 || new_width == 0 || new_height == 0 {
            return Self::filled(new_width, new_height, [0, 0, 0, 0]);
        }
        let mut out = Self::filled(new_width, new_height, [0, 0, 0, 0]);
        let max_x = (self.width - 1) as f32;
        let max_y = (self.height - 1) as f32;
        for y in 0..new_height {
            let fy = if new_height > 1 { (y as f32) * max_y / ((new_height - 1) as f32) } else { 0.0 };
            let y0 = fy.floor() as i32;
            let y1 = (y0 + 1).min(self.height as i32 - 1);
            let ty = fy - y0 as f32;
            for x in 0..new_width {
                let fx = if new_width > 1 { (x as f32) * max_x / ((new_width - 1) as f32) } else { 0.0 };
                let x0 = fx.floor() as i32;
                let x1 = (x0 + 1).min(self.width as i32 - 1);
                let tx = fx - x0 as f32;
                let p00 = self.get_pixel(x0, y0).unwrap_or([0; 4]);
                let p10 = self.get_pixel(x1, y0).unwrap_or([0; 4]);
                let p01 = self.get_pixel(x0, y1).unwrap_or([0; 4]);
                let p11 = self.get_pixel(x1, y1).unwrap_or([0; 4]);
                let dst_i = (y as usize * new_width as usize + x as usize) * 4;
                for c in 0..4 {
                    let top = f32::from(p00[c]) * (1.0 - tx) + f32::from(p10[c]) * tx;
                    let bot = f32::from(p01[c]) * (1.0 - tx) + f32::from(p11[c]) * tx;
                    out.rgba[dst_i + c] = (top * (1.0 - ty) + bot * ty).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raster_primitives_scale_and_flip() {
        let mut fb = FrameBuffer::filled(8, 8, [0, 0, 0, 255]);
        fb.draw_line(0, 0, 7, 7, [255, 0, 0, 255]);
        assert_eq!(fb.get_pixel(3, 3), Some([255, 0, 0, 255]));

        let flipped = fb.flip_horizontal();
        assert_eq!(flipped.get_pixel(4, 3), Some([255, 0, 0, 255]));

        let up = fb.scale_nearest(16, 16);
        assert_eq!((up.width, up.height), (16, 16));
        let smooth = fb.scale_bilinear(16, 16);
        assert_eq!((smooth.width, smooth.height), (16, 16));
    }
}
