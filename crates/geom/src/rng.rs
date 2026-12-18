use serde::{Deserialize, Serialize};

/// Deterministic 64-bit SplitMix PRNG for reproducible procedural animation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    /// Uniform float in `[0.0, 1.0)`.
    pub fn next_f32_unit(&mut self) -> f32 {
        let bits = self.next_u32() >> 8;
        (bits as f32) / ((1_u32 << 24) as f32)
    }

    /// Uniform float in `[-1.0, 1.0)`.
    pub fn next_f32_signed(&mut self) -> f32 {
        self.next_f32_unit() * 2.0 - 1.0
    }

    /// Uniform float in `[min, max]` (safe if `min >= max`).
    pub fn range_f32(&mut self, min: f32, max: f32) -> f32 {
        if !min.is_finite() || !max.is_finite() || max <= min {
            return min;
        }
        min + self.next_f32_unit() * (max - min)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitmix64_is_deterministic_and_bounded() {
        let mut a = SplitMix64::new(42);
        let mut b = SplitMix64::new(42);
        for _ in 0..500 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
        let mut rng = SplitMix64::new(1337);
        for _ in 0..1000 {
            let u = rng.next_f32_unit();
            assert!((0.0..1.0).contains(&u));
            let s = rng.next_f32_signed();
            assert!((-1.0..1.0).contains(&s));
            let r = rng.range_f32(2.0, 5.0);
            assert!((2.0..=5.0).contains(&r));
        }
        assert_eq!(rng.range_f32(5.0, 2.0), 5.0);
    }
}
