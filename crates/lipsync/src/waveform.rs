use serde::{Deserialize, Serialize};

use crate::AudioBuffer;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WaveformBucket {
    pub min: f32,
    pub max: f32,
    pub rms: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LevelMeter {
    pub peak_linear: f32,
    pub rms_linear: f32,
    pub peak_dbfs: f32,
    pub rms_dbfs: f32,
}

#[must_use]
pub fn linear_to_dbfs(linear: f32) -> f32 {
    if !linear.is_finite() || linear <= 1e-6 { -120.0 } else { (20.0 * linear.log10()).clamp(-120.0, 0.0) }
}

/// Measure peak & RMS audio levels in both linear and dBFS scales.
#[must_use]
pub fn measure_dbfs(samples: &[f32]) -> LevelMeter {
    if samples.is_empty() {
        return LevelMeter { peak_linear: 0.0, rms_linear: 0.0, peak_dbfs: -120.0, rms_dbfs: -120.0 };
    }
    let mut peak = 0.0_f32;
    let mut sum_sq = 0.0_f32;
    for &s in samples {
        let v = if s.is_finite() { s.abs() } else { 0.0 };
        peak = peak.max(v);
        sum_sq += v * v;
    }
    let rms = (sum_sq / samples.len() as f32).sqrt();
    LevelMeter { peak_linear: peak, rms_linear: rms, peak_dbfs: linear_to_dbfs(peak), rms_dbfs: linear_to_dbfs(rms) }
}

/// Downsample audio samples into `bucket_count` min/max/RMS waveform peaks for timeline rendering.
#[must_use]
pub fn compute_waveform_peaks(audio: &AudioBuffer, bucket_count: usize) -> Vec<WaveformBucket> {
    if audio.mono_samples.is_empty() || bucket_count == 0 {
        return Vec::new();
    }
    let buckets = bucket_count.min(audio.mono_samples.len()).min(16_384);
    let step = (audio.mono_samples.len() as f64) / (buckets as f64);
    let mut out = Vec::with_capacity(buckets);
    for i in 0..buckets {
        let start = ((i as f64) * step).floor() as usize;
        let end = (((i + 1) as f64) * step).ceil() as usize;
        let slice = &audio.mono_samples[start..end.min(audio.mono_samples.len())];
        if slice.is_empty() {
            out.push(WaveformBucket { min: 0.0, max: 0.0, rms: 0.0 });
            continue;
        }
        let mut min_v = f32::INFINITY;
        let mut max_v = f32::NEG_INFINITY;
        let mut sum_sq = 0.0_f32;
        for &s in slice {
            let v = if s.is_finite() { s } else { 0.0 };
            min_v = min_v.min(v);
            max_v = max_v.max(v);
            sum_sq += v * v;
        }
        out.push(WaveformBucket { min: min_v, max: max_v, rms: (sum_sq / slice.len() as f32).sqrt() });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waveform_peaks_and_dbfs_meter_work() {
        let audio = AudioBuffer { sample_rate: 8000, mono_samples: vec![0.0, 0.5, -0.5, 1.0, -1.0, 0.25, -0.25, 0.0] };
        let peaks = compute_waveform_peaks(&audio, 4);
        assert_eq!(peaks.len(), 4);
        assert!((peaks[1].max - 1.0).abs() < 1e-5);
        let meter = measure_dbfs(&audio.mono_samples);
        assert!((meter.peak_dbfs - 0.0).abs() < 1e-4);
        assert!(meter.rms_dbfs < 0.0);
    }
}
