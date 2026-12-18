use crate::FrameBuffer;

fn build_256_palette() -> [u8; 256 * 3] {
    let mut pal = [0_u8; 256 * 3];
    let mut idx = 0_usize;
    for r in 0..6_u8 {
        for g in 0..6_u8 {
            for b in 0..6_u8 {
                pal[idx * 3] = r * 51;
                pal[idx * 3 + 1] = g * 51;
                pal[idx * 3 + 2] = b * 51;
                idx += 1;
            }
        }
    }
    for i in 0..40_u8 {
        let v = ((u16::from(i) * 255) / 39) as u8;
        pal[idx * 3] = v;
        pal[idx * 3 + 1] = v;
        pal[idx * 3 + 2] = v;
        idx += 1;
    }
    pal
}

fn quantize_rgb(r: u8, g: u8, b: u8) -> u8 {
    let ri = ((u16::from(r) * 5 + 127) / 255) as u8;
    let gi = ((u16::from(g) * 5 + 127) / 255) as u8;
    let bi = ((u16::from(b) * 5 + 127) / 255) as u8;
    ri * 36 + gi * 6 + bi
}

/// Emit spec-compliant 9-bit uncompressed-style GIF LZW stream (clear code every 250 symbols).
fn encode_lzw_indices(indices: &[u8]) -> Vec<u8> {
    let mut bit_buf = 0_u32;
    let mut bit_count = 0_u32;
    let mut raw = Vec::with_capacity(indices.len() + indices.len() / 6 + 16);

    let mut push_code = |code: u16| {
        bit_buf |= u32::from(code) << bit_count;
        bit_count += 9;
        while bit_count >= 8 {
            raw.push((bit_buf & 0xFF) as u8);
            bit_buf >>= 8;
            bit_count -= 8;
        }
    };

    push_code(256); // clear
    let mut since_clear = 0_u16;
    for &idx in indices {
        push_code(u16::from(idx));
        since_clear += 1;
        if since_clear >= 250 {
            push_code(256);
            since_clear = 0;
        }
    }
    push_code(257); // EOI
    if bit_count > 0 {
        raw.push((bit_buf & 0xFF) as u8);
    }

    let mut sub_blocks = Vec::with_capacity(raw.len() + raw.len() / 255 + 4);
    sub_blocks.push(8); // min code size
    for chunk in raw.chunks(255) {
        sub_blocks.push(chunk.len() as u8);
        sub_blocks.extend_from_slice(chunk);
    }
    sub_blocks.push(0); // block terminator
    sub_blocks
}

/// Encode a sequence of equal-sized frames as an animated GIF89a (`delay_cs` in 1/100 s).
#[must_use]
pub fn encode_gif(frames: &[FrameBuffer], delay_cs: u16, loop_count: u16) -> Vec<u8> {
    let Some(first) = frames.first() else {
        return Vec::new();
    };
    let w = first.width.min(u32::from(u16::MAX)) as u16;
    let h = first.height.min(u32::from(u16::MAX)) as u16;
    let palette = build_256_palette();

    let mut out = Vec::new();
    out.extend_from_slice(b"GIF89a");
    out.extend_from_slice(&w.to_le_bytes());
    out.extend_from_slice(&h.to_le_bytes());
    out.push(0xF7); // global color table, 8-bit, 256 colors
    out.push(0); // background color index
    out.push(0); // pixel aspect ratio
    out.extend_from_slice(&palette);

    // NETSCAPE2.0 looping extension
    out.extend_from_slice(&[0x21, 0xFF, 0x0B]);
    out.extend_from_slice(b"NETSCAPE2.0");
    out.extend_from_slice(&[0x03, 0x01]);
    out.extend_from_slice(&loop_count.to_le_bytes());
    out.push(0x00);

    let pixel_count = usize::from(w) * usize::from(h);
    let mut indices = Vec::with_capacity(pixel_count);
    for frame in frames {
        // Graphic Control Extension
        out.extend_from_slice(&[0x21, 0xF9, 0x04, 0x04]);
        out.extend_from_slice(&delay_cs.to_le_bytes());
        out.extend_from_slice(&[0x00, 0x00]);

        // Image Descriptor
        out.push(0x2C);
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(&w.to_le_bytes());
        out.extend_from_slice(&h.to_le_bytes());
        out.push(0x00);

        indices.clear();
        for px in frame.rgba.chunks_exact(4).take(pixel_count) {
            indices.push(quantize_rgb(px[0], px[1], px[2]));
        }
        indices.resize(pixel_count, 0);
        out.extend_from_slice(&encode_lzw_indices(&indices));
    }

    out.push(0x3B); // trailer
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_valid_animated_gif89a() {
        let f0 = FrameBuffer::filled(4, 4, [255, 0, 0, 255]);
        let f1 = FrameBuffer::filled(4, 4, [0, 0, 255, 255]);
        let gif = encode_gif(&[f0, f1], 4, 0);
        assert!(gif.starts_with(b"GIF89a"));
        assert!(gif.windows(11).any(|w| w == b"NETSCAPE2.0"));
        assert_eq!(gif.last().copied(), Some(0x3B));
    }
}
