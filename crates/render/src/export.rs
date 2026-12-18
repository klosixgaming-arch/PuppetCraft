use crate::FrameBuffer;

/// Encode `FrameBuffer` as binary PPM (P6, RGB, 8-bit per channel).
#[must_use]
pub fn encode_ppm(fb: &FrameBuffer) -> Vec<u8> {
    let header = format!("P6\n{} {}\n255\n", fb.width, fb.height);
    let pixel_count = (fb.width as usize).saturating_mul(fb.height as usize);
    let mut out = Vec::with_capacity(header.len() + pixel_count.saturating_mul(3));
    out.extend_from_slice(header.as_bytes());
    for chunk in fb.rgba.chunks_exact(4).take(pixel_count) {
        out.extend_from_slice(&chunk[0..3]);
    }
    out
}

/// Encode `FrameBuffer` as binary PAM (P7, RGB_ALPHA, 8-bit per channel).
#[must_use]
pub fn encode_pam(fb: &FrameBuffer) -> Vec<u8> {
    let header = format!("P7\nWIDTH {}\nHEIGHT {}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n", fb.width, fb.height);
    let expected = (fb.width as usize).saturating_mul(fb.height as usize).saturating_mul(4);
    let mut out = Vec::with_capacity(header.len() + expected);
    out.extend_from_slice(header.as_bytes());
    out.extend_from_slice(&fb.rgba[..expected.min(fb.rgba.len())]);
    out
}

/// Encode `FrameBuffer` as an uncompressed top-down 32-bit BGRA Truevision TGA image.
#[must_use]
pub fn encode_tga(fb: &FrameBuffer) -> Vec<u8> {
    let w = fb.width.min(u32::from(u16::MAX)) as u16;
    let h = fb.height.min(u32::from(u16::MAX)) as u16;
    let pixel_count = usize::from(w) * usize::from(h);
    let mut out = Vec::with_capacity(18 + pixel_count * 4);
    let mut header = [0_u8; 18];
    header[2] = 2; // uncompressed true-color
    header[12..14].copy_from_slice(&w.to_le_bytes());
    header[14..16].copy_from_slice(&h.to_le_bytes());
    header[16] = 32; // 32-bit BGRA
    header[17] = 0x28; // top-left origin + 8-bit alpha
    out.extend_from_slice(&header);
    for px in fb.rgba.chunks_exact(4).take(pixel_count) {
        out.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_ppm_pam_and_tga_headers_and_payloads() {
        let fb = FrameBuffer::filled(4, 3, [10, 20, 30, 255]);
        let ppm = encode_ppm(&fb);
        assert!(ppm.starts_with(b"P6\n4 3\n255\n"));
        assert_eq!(ppm.len(), "P6\n4 3\n255\n".len() + 4 * 3 * 3);

        let pam = encode_pam(&fb);
        assert!(pam.starts_with(b"P7\nWIDTH 4\nHEIGHT 3\n"));

        let tga = encode_tga(&fb);
        assert_eq!(tga.len(), 18 + 4 * 3 * 4);
        assert_eq!(tga[2], 2);
        assert_eq!(&tga[18..22], &[30, 20, 10, 255]);
    }
}
