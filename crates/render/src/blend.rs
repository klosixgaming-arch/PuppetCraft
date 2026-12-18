use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum BlendMode {
    #[default]
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    Add,
    Difference,
}

#[must_use]
pub fn srgb_to_linear(channel: u8) -> f32 {
    let s = f32::from(channel) / 255.0;
    if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
}

#[must_use]
pub fn linear_to_srgb(linear: f32) -> u8 {
    let c = if linear.is_finite() { linear.clamp(0.0, 1.0) } else { 0.0 };
    let s = if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (s.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[must_use]
fn blend_channel(dst: f32, src: f32, mode: BlendMode) -> f32 {
    match mode {
        BlendMode::Normal => src,
        BlendMode::Multiply => dst * src,
        BlendMode::Screen => 1.0 - (1.0 - dst) * (1.0 - src),
        BlendMode::Overlay => {
            if dst < 0.5 {
                2.0 * dst * src
            } else {
                1.0 - 2.0 * (1.0 - dst) * (1.0 - src)
            }
        }
        BlendMode::Darken => dst.min(src),
        BlendMode::Lighten => dst.max(src),
        BlendMode::Add => (dst + src).min(1.0),
        BlendMode::Difference => (dst - src).abs(),
    }
}

/// Composite straight-alpha `src` over `dst` using Porter-Duff alpha and `mode`.
#[must_use]
pub fn blend_rgba(dst: [u8; 4], src: [u8; 4], mode: BlendMode) -> [u8; 4] {
    let sa = f32::from(src[3]) / 255.0;
    if sa <= 0.0 {
        return dst;
    }
    let da = f32::from(dst[3]) / 255.0;
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 0.0 {
        return [0, 0, 0, 0];
    }
    let mut out = [0_u8; 4];
    for c in 0..3 {
        let s = f32::from(src[c]) / 255.0;
        let d = f32::from(dst[c]) / 255.0;
        let mixed = blend_channel(d, s, mode);
        let premul = sa * (1.0 - da) * s + sa * da * mixed + da * (1.0 - sa) * d;
        out[c] = ((premul / out_a).clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    out[3] = (out_a.clamp(0.0, 1.0) * 255.0).round() as u8;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blend_modes_and_srgb_round_trip() {
        for v in [0_u8, 12, 64, 128, 200, 255] {
            let back = linear_to_srgb(srgb_to_linear(v));
            assert!((i16::from(back) - i16::from(v)).abs() <= 1);
        }
        let dst = [100, 150, 200, 255];
        let src = [200, 100, 50, 255];
        assert_eq!(blend_rgba(dst, src, BlendMode::Normal), src);
        assert_eq!(blend_rgba(dst, src, BlendMode::Darken), [100, 100, 50, 255]);
        assert_eq!(blend_rgba(dst, src, BlendMode::Lighten), [200, 150, 200, 255]);
        assert_eq!(blend_rgba(dst, src, BlendMode::Add), [255, 250, 250, 255]);
        assert_eq!(blend_rgba(dst, src, BlendMode::Difference), [100, 50, 150, 255]);
        assert_eq!(blend_rgba(dst, [255, 0, 0, 0], BlendMode::Multiply), dst);
    }
}
