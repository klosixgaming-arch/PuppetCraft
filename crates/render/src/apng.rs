use crate::FrameBuffer;

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn adler32(bytes: &[u8]) -> u32 {
    let mut s1 = 1_u32;
    let mut s2 = 0_u32;
    for &b in bytes {
        s1 = (s1 + u32::from(b)) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    (s2 << 16) | s1
}

fn write_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(tag);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn zlib_stored(fb: &FrameBuffer) -> Vec<u8> {
    let row_bytes = (fb.width as usize).saturating_mul(4);
    let mut raw = Vec::with_capacity((row_bytes + 1).saturating_mul(fb.height as usize));
    for y in 0..fb.height as usize {
        raw.push(0); // filter type None
        let start = y * row_bytes;
        let end = (start + row_bytes).min(fb.rgba.len());
        raw.extend_from_slice(&fb.rgba[start..end]);
    }
    let mut zlib = Vec::with_capacity(raw.len() + 64);
    zlib.extend_from_slice(&[0x78, 0x01]);
    let mut offset = 0;
    while offset < raw.len() {
        let len = (raw.len() - offset).min(65535);
        let is_last = u8::from(offset + len >= raw.len());
        zlib.push(is_last);
        let l16 = len as u16;
        zlib.extend_from_slice(&l16.to_le_bytes());
        zlib.extend_from_slice(&(!l16).to_le_bytes());
        zlib.extend_from_slice(&raw[offset..offset + len]);
        offset += len;
    }
    if raw.is_empty() {
        zlib.extend_from_slice(&[0x01, 0x00, 0x00, 0xFF, 0xFF]);
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());
    zlib
}

fn make_fctl(seq: u32, w: u32, h: u32, delay_num: u16, delay_den: u16) -> [u8; 26] {
    let mut d = [0_u8; 26];
    d[0..4].copy_from_slice(&seq.to_be_bytes());
    d[4..8].copy_from_slice(&w.to_be_bytes());
    d[8..12].copy_from_slice(&h.to_be_bytes());
    d[20..22].copy_from_slice(&delay_num.to_be_bytes());
    d[22..24].copy_from_slice(&delay_den.to_be_bytes());
    d[24] = 0; // dispose: none
    d[25] = 0; // blend: source
    d
}

/// Encode a sequence of equal-sized frames as a spec-compliant Animated PNG (APNG).
#[must_use]
pub fn encode_apng(frames: &[FrameBuffer], fps: u16, loop_count: u32) -> Vec<u8> {
    let Some(first) = frames.first() else {
        return Vec::new();
    };
    let w = first.width;
    let h = first.height;
    let fps = fps.max(1);
    let mut out = Vec::new();
    out.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);

    let mut ihdr = [0_u8; 13];
    ihdr[0..4].copy_from_slice(&w.to_be_bytes());
    ihdr[4..8].copy_from_slice(&h.to_be_bytes());
    ihdr[8] = 8; // bit depth
    ihdr[9] = 6; // RGBA
    write_chunk(&mut out, b"IHDR", &ihdr);

    let mut actl = [0_u8; 8];
    actl[0..4].copy_from_slice(&(frames.len() as u32).to_be_bytes());
    actl[4..8].copy_from_slice(&loop_count.to_be_bytes());
    write_chunk(&mut out, b"acTL", &actl);

    let mut seq = 0_u32;
    for (idx, frame) in frames.iter().enumerate() {
        let fctl = make_fctl(seq, w, h, 1, fps);
        seq += 1;
        write_chunk(&mut out, b"fcTL", &fctl);
        let z = zlib_stored(frame);
        if idx == 0 {
            write_chunk(&mut out, b"IDAT", &z);
        } else {
            let mut fdat = Vec::with_capacity(4 + z.len());
            fdat.extend_from_slice(&seq.to_be_bytes());
            seq += 1;
            fdat.extend_from_slice(&z);
            write_chunk(&mut out, b"fdAT", &fdat);
        }
    }

    write_chunk(&mut out, b"IEND", &[]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_valid_apng_chunks() {
        let f0 = FrameBuffer::filled(4, 4, [255, 0, 0, 255]);
        let f1 = FrameBuffer::filled(4, 4, [0, 255, 0, 255]);
        let bytes = encode_apng(&[f0, f1], 24, 0);
        assert!(bytes.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]));
        assert!(bytes.windows(4).any(|w| w == b"acTL"));
        assert!(bytes.windows(4).any(|w| w == b"fcTL"));
        assert!(bytes.windows(4).any(|w| w == b"fdAT"));
        assert!(bytes.windows(4).any(|w| w == b"IEND"));
    }
}
