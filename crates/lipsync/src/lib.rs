pub mod audio;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Viseme {
    #[default]
    Neutral,
    Ah,
    D,
    Ee,
    F,
    L,
    M,
    Oh,
    R,
    S,
    Uh,
    Woo,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LipSyncFrame {
    pub viseme: Viseme,
    pub energy: f32,
}

#[must_use]
pub fn classify_rms_frame(samples: &[f32]) -> LipSyncFrame {
    if samples.is_empty() {
        return LipSyncFrame { viseme: Viseme::Neutral, energy: 0.0 };
    }
    let sum_sq: f32 = samples.iter().map(|s| s * s).sum();
    let rms = (sum_sq / samples.len() as f32).sqrt();
    let viseme = if rms < 0.02 {
        Viseme::Neutral
    } else if rms < 0.12 {
        Viseme::Uh
    } else if rms < 0.25 {
        Viseme::Oh
    } else {
        Viseme::Ah
    };
    LipSyncFrame { viseme, energy: rms }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn louder_signal_has_higher_energy_than_silence() {
        let silent = classify_rms_frame(&[0.0; 64]);
        let loud = classify_rms_frame(&[0.5; 64]);
        assert!(loud.energy > silent.energy);
        assert_eq!(silent.viseme, Viseme::Neutral);
        assert_ne!(loud.viseme, Viseme::Neutral);
    }
}
