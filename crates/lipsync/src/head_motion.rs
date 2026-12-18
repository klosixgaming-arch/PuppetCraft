use serde::{Deserialize, Serialize};

use crate::{AudioBuffer, classify_rms_frame};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HeadMotionKey {
    pub frame: u64,
    pub nod_rad: f32,
    pub tilt_rad: f32,
}

/// Derive subtle head nod & tilt motion from speech syllable energy peaks.
#[must_use]
pub fn compute_head_motion_from_speech(audio: &AudioBuffer, fps: f32, strength: f32) -> Vec<HeadMotionKey> {
    if audio.mono_samples.is_empty() || audio.sample_rate == 0 || !fps.is_finite() || fps <= 0.0 {
        return Vec::new();
    }
    let scale = if strength.is_finite() { strength.clamp(0.0, 2.0) } else { 1.0 };
    let spf = ((audio.sample_rate as f32) / fps).round().max(1.0) as usize;
    let mut keys = Vec::new();
    let mut prev_energy = 0.0_f32;
    let mut tilt_sign = 1.0_f32;

    for (idx, chunk) in audio.mono_samples.chunks(spf).enumerate() {
        let energy = classify_rms_frame(chunk).energy;
        let onset = (energy - prev_energy).max(0.0);
        if onset > 0.04 {
            tilt_sign = -tilt_sign;
            keys.push(HeadMotionKey {
                frame: idx as u64,
                nod_rad: (onset * 0.6 * scale).clamp(0.0, 0.25),
                tilt_rad: (onset * 0.35 * scale * tilt_sign).clamp(-0.2, 0.2),
            });
        }
        prev_energy = energy * 0.7 + prev_energy * 0.3;
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speech_energy_peaks_generate_head_motion_keys() {
        let sr = 8000_u32;
        let mut samples = vec![0.0_f32; sr as usize];
        for (i, s) in samples.iter_mut().enumerate().skip(1000).take(1200) {
            *s = ((i as f32) * 0.25).sin() * 0.6;
        }
        let keys = compute_head_motion_from_speech(&AudioBuffer { sample_rate: sr, mono_samples: samples }, 24.0, 1.0);
        assert!(!keys.is_empty());
        assert!(keys.iter().all(|k| k.nod_rad.is_finite() && k.tilt_rad.is_finite()));
    }
}
