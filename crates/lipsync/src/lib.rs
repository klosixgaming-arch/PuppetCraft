pub mod head_motion;
pub mod live;
pub mod transcript;
pub mod waveform;

pub use head_motion::{HeadMotionKey, compute_head_motion_from_speech};
use serde::{Deserialize, Serialize};
use thiserror::Error;
pub use transcript::{TranscriptCue, parse_subtitles, text_to_visemes, viseme_track_from_cues};
pub use waveform::{LevelMeter, WaveformBucket, compute_waveform_peaks, linear_to_dbfs, measure_dbfs};

const MAX_WAV_BYTES: usize = 64 * 1024 * 1024;
const MAX_SAMPLE_RATE: u32 = 384_000;

#[derive(Debug, Error)]
pub enum LipSyncError {
    #[error("WAV payload exceeds maximum supported size ({0} bytes)")]
    TooLarge(usize),
    #[error("invalid or truncated WAV header")]
    InvalidHeader,
    #[error("unsupported WAV format (code {format_code}, {bits_per_sample}-bit, {channels} ch)")]
    UnsupportedFormat { format_code: u16, bits_per_sample: u16, channels: u16 },
    #[error("WAV file has no audio data chunk")]
    MissingDataChunk,
}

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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioBuffer {
    pub sample_rate: u32,
    pub mono_samples: Vec<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct VisemeKey {
    pub frame: u64,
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
    let zcr = zero_crossing_rate(samples);
    let viseme = classify_features(rms, zcr);
    LipSyncFrame { viseme, energy: rms }
}

#[must_use]
pub fn compute_viseme_track(audio: &AudioBuffer, fps: f32) -> Vec<VisemeKey> {
    if audio.mono_samples.is_empty() || audio.sample_rate == 0 || !fps.is_finite() || fps <= 0.0 {
        return Vec::new();
    }
    let samples_per_frame = ((audio.sample_rate as f32) / fps).round().max(1.0) as usize;
    let mut keys = Vec::new();
    let mut prev_viseme: Option<Viseme> = None;

    for (idx, chunk) in audio.mono_samples.chunks(samples_per_frame).enumerate() {
        let analyzed = classify_rms_frame(chunk);
        if prev_viseme != Some(analyzed.viseme) {
            keys.push(VisemeKey { frame: idx as u64, viseme: analyzed.viseme, energy: analyzed.energy });
            prev_viseme = Some(analyzed.viseme);
        }
    }
    keys
}

pub fn decode_audio_auto(bytes: &[u8]) -> Result<AudioBuffer, LipSyncError> {
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE" {
        decode_wav_mono_f32(bytes)
    } else if bytes.len() >= 12 && &bytes[0..4] == b"FORM" && &bytes[8..12] == b"AIFF" {
        decode_aiff_mono_f32(bytes)
    } else {
        Err(LipSyncError::InvalidHeader)
    }
}

pub fn decode_aiff_mono_f32(bytes: &[u8]) -> Result<AudioBuffer, LipSyncError> {
    if bytes.len() > MAX_WAV_BYTES {
        return Err(LipSyncError::TooLarge(bytes.len()));
    }
    if bytes.len() < 12 || &bytes[0..4] != b"FORM" || &bytes[8..12] != b"AIFF" {
        return Err(LipSyncError::InvalidHeader);
    }

    let mut offset = 12_usize;
    let mut channels = 0_u16;
    let mut bits_per_sample = 0_u16;
    let mut sample_rate = 0_u32;
    let mut found_comm = false;
    let mut ssnd_slice: Option<&[u8]> = None;

    while offset + 8 <= bytes.len() {
        let chunk_id = &bytes[offset..offset + 4];
        let chunk_len = u32::from_be_bytes([bytes[offset + 4], bytes[offset + 5], bytes[offset + 6], bytes[offset + 7]]) as usize;
        offset += 8;
        let Some(chunk_end) = offset.checked_add(chunk_len) else {
            return Err(LipSyncError::InvalidHeader);
        };
        if chunk_end > bytes.len() {
            return Err(LipSyncError::InvalidHeader);
        }
        let chunk = &bytes[offset..chunk_end];

        if chunk_id == b"COMM" {
            if chunk.len() < 18 {
                return Err(LipSyncError::InvalidHeader);
            }
            channels = u16::from_be_bytes([chunk[0], chunk[1]]);
            bits_per_sample = u16::from_be_bytes([chunk[6], chunk[7]]);
            sample_rate = decode_ieee80_sample_rate(&chunk[8..18]);
            found_comm = true;
        } else if chunk_id == b"SSND" {
            if chunk.len() < 8 {
                return Err(LipSyncError::InvalidHeader);
            }
            let ssnd_offset = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as usize;
            let start = 8_usize.saturating_add(ssnd_offset).min(chunk.len());
            ssnd_slice = Some(&chunk[start..]);
        }

        offset = chunk_end.saturating_add(chunk_len % 2);
    }

    if !found_comm || channels == 0 || sample_rate == 0 || sample_rate > MAX_SAMPLE_RATE {
        return Err(LipSyncError::InvalidHeader);
    }
    if bits_per_sample != 16 {
        return Err(LipSyncError::UnsupportedFormat { format_code: 1, bits_per_sample, channels });
    }
    let data = ssnd_slice.ok_or(LipSyncError::MissingDataChunk)?;
    let frame_bytes = (channels as usize).saturating_mul(2);
    let inv_channels = 1.0 / (channels as f32);
    let mono_samples = data
        .chunks_exact(frame_bytes)
        .map(|frame| {
            let sum: f32 = frame.chunks_exact(2).map(|b| f32::from(i16::from_be_bytes([b[0], b[1]])) / 32768.0).sum();
            sum * inv_channels
        })
        .collect();

    Ok(AudioBuffer { sample_rate, mono_samples })
}

fn decode_ieee80_sample_rate(bytes: &[u8]) -> u32 {
    if bytes.len() < 10 {
        return 0;
    }
    let exp = u16::from_be_bytes([bytes[0], bytes[1]]) & 0x7FFF;
    let mantissa = u64::from_be_bytes([bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7], bytes[8], bytes[9]]);
    if exp == 0 && mantissa == 0 {
        return 0;
    }
    let shift = i32::from(exp) - 16383 - 63;
    let val = (mantissa as f64) * 2.0_f64.powi(shift);
    if val.is_finite() && val > 0.0 && val <= f64::from(MAX_SAMPLE_RATE) { val.round() as u32 } else { 0 }
}

pub fn decode_wav_mono_f32(bytes: &[u8]) -> Result<AudioBuffer, LipSyncError> {
    if bytes.len() > MAX_WAV_BYTES {
        return Err(LipSyncError::TooLarge(bytes.len()));
    }
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(LipSyncError::InvalidHeader);
    }

    let mut offset = 12_usize;
    let mut format_code = 0_u16;
    let mut channels = 0_u16;
    let mut sample_rate = 0_u32;
    let mut bits_per_sample = 0_u16;
    let mut found_fmt = false;
    let mut data_slice: Option<&[u8]> = None;

    while offset + 8 <= bytes.len() {
        let chunk_id = &bytes[offset..offset + 4];
        let chunk_len = u32::from_le_bytes([bytes[offset + 4], bytes[offset + 5], bytes[offset + 6], bytes[offset + 7]]) as usize;
        offset += 8;
        let Some(chunk_end) = offset.checked_add(chunk_len) else {
            return Err(LipSyncError::InvalidHeader);
        };
        if chunk_end > bytes.len() {
            return Err(LipSyncError::InvalidHeader);
        }
        let chunk = &bytes[offset..chunk_end];

        if chunk_id == b"fmt " {
            if chunk.len() < 16 {
                return Err(LipSyncError::InvalidHeader);
            }
            format_code = u16::from_le_bytes([chunk[0], chunk[1]]);
            channels = u16::from_le_bytes([chunk[2], chunk[3]]);
            sample_rate = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
            bits_per_sample = u16::from_le_bytes([chunk[14], chunk[15]]);
            found_fmt = true;
        } else if chunk_id == b"data" {
            data_slice = Some(chunk);
        }

        offset = chunk_end.saturating_add(chunk_len % 2);
    }

    if !found_fmt || channels == 0 || sample_rate == 0 || sample_rate > MAX_SAMPLE_RATE {
        return Err(LipSyncError::InvalidHeader);
    }
    let data = data_slice.ok_or(LipSyncError::MissingDataChunk)?;

    let mono_samples = match (format_code, bits_per_sample) {
        (1, 16) => decode_pcm_i16(data, channels as usize),
        (3, 32) => decode_ieee_f32(data, channels as usize),
        _ => return Err(LipSyncError::UnsupportedFormat { format_code, bits_per_sample, channels }),
    };

    Ok(AudioBuffer { sample_rate, mono_samples })
}

fn decode_pcm_i16(data: &[u8], channels: usize) -> Vec<f32> {
    let frame_bytes = channels.saturating_mul(2);
    if frame_bytes == 0 {
        return Vec::new();
    }
    let inv_channels = 1.0 / (channels as f32);
    data.chunks_exact(frame_bytes)
        .map(|frame| {
            let sum: f32 = frame.chunks_exact(2).map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0).sum();
            sum * inv_channels
        })
        .collect()
}

fn decode_ieee_f32(data: &[u8], channels: usize) -> Vec<f32> {
    let frame_bytes = channels.saturating_mul(4);
    if frame_bytes == 0 {
        return Vec::new();
    }
    let inv_channels = 1.0 / (channels as f32);
    data.chunks_exact(frame_bytes)
        .map(|frame| {
            let sum: f32 = frame.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]).clamp(-1.0, 1.0)).sum();
            sum * inv_channels
        })
        .collect()
}

fn zero_crossing_rate(samples: &[f32]) -> f32 {
    if samples.len() < 2 {
        return 0.0;
    }
    let crossings = samples.windows(2).filter(|w| (w[0] >= 0.0) != (w[1] >= 0.0)).count();
    crossings as f32 / (samples.len() - 1) as f32
}

fn classify_features(rms: f32, zcr: f32) -> Viseme {
    if rms < 0.02 {
        return Viseme::Neutral;
    }
    if zcr > 0.35 {
        return if rms > 0.12 { Viseme::S } else { Viseme::F };
    }
    if zcr > 0.20 {
        return if rms > 0.18 { Viseme::Ee } else { Viseme::D };
    }
    if rms > 0.28 {
        Viseme::Ah
    } else if rms > 0.14 {
        Viseme::Oh
    } else if rms > 0.06 {
        Viseme::Uh
    } else {
        Viseme::M
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_pcm16_wav(sample_rate: u32, samples: &[f32]) -> Vec<u8> {
        let data_len = (samples.len() * 2) as u32;
        let riff_len = 36 + data_len;
        let mut out = Vec::with_capacity((44 + data_len) as usize);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&riff_len.to_le_bytes());
        out.extend_from_slice(b"WAVE");
        out.extend_from_slice(b"fmt ");
        out.extend_from_slice(&16_u32.to_le_bytes());
        out.extend_from_slice(&1_u16.to_le_bytes());
        out.extend_from_slice(&1_u16.to_le_bytes());
        out.extend_from_slice(&sample_rate.to_le_bytes());
        out.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        out.extend_from_slice(&2_u16.to_le_bytes());
        out.extend_from_slice(&16_u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&data_len.to_le_bytes());
        for &s in samples {
            let quantized = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
            out.extend_from_slice(&quantized.to_le_bytes());
        }
        out
    }

    #[test]
    fn louder_signal_has_higher_energy_than_silence() {
        let silent = classify_rms_frame(&[0.0; 64]);
        let loud = classify_rms_frame(&[0.5; 64]);
        assert!(loud.energy > silent.energy);
        assert_eq!(silent.viseme, Viseme::Neutral);
        assert_ne!(loud.viseme, Viseme::Neutral);
    }

    #[test]
    fn high_frequency_sibilant_distinguishes_from_low_vowel() {
        let sibilant: Vec<f32> = (0..128).map(|i| if i % 2 == 0 { 0.25 } else { -0.25 }).collect();
        let vowel: Vec<f32> = (0..128).map(|i| 0.45 * (i as f32 * 0.1).sin()).collect();
        let s_frame = classify_rms_frame(&sibilant);
        let v_frame = classify_rms_frame(&vowel);
        assert_eq!(s_frame.viseme, Viseme::S);
        assert_eq!(v_frame.viseme, Viseme::Ah);
    }

    #[test]
    fn wav_decode_and_track_computation_produce_viseme_transitions() {
        let sr = 8000_u32;
        let mut samples = vec![0.0_f32; 800];
        samples.extend((0..1600).map(|i| 0.5 * (i as f32 * 0.08).sin()));
        samples.extend(vec![0.0_f32; 800]);
        let wav = make_pcm16_wav(sr, &samples);
        let buf = decode_wav_mono_f32(&wav).expect("valid synthetic wav");
        assert_eq!(buf.sample_rate, sr);
        assert_eq!(buf.mono_samples.len(), samples.len());

        let track = compute_viseme_track(&buf, 24.0);
        assert!(track.len() >= 3);
        assert_eq!(track.first().unwrap().viseme, Viseme::Neutral);
        assert!(track.iter().any(|k| k.viseme != Viseme::Neutral));
        assert_eq!(track.last().unwrap().viseme, Viseme::Neutral);
    }

    #[test]
    fn aiff_decode_reads_big_endian_pcm16_samples() {
        let mut aiff = Vec::new();
        let samples: [i16; 4] = [0, 16384, -16384, 0];
        let ssnd_len = (8 + samples.len() * 2) as u32;
        let comm_len = 18_u32;
        let form_len = 4 + (8 + comm_len) + (8 + ssnd_len);
        aiff.extend_from_slice(b"FORM");
        aiff.extend_from_slice(&form_len.to_be_bytes());
        aiff.extend_from_slice(b"AIFF");
        aiff.extend_from_slice(b"COMM");
        aiff.extend_from_slice(&comm_len.to_be_bytes());
        aiff.extend_from_slice(&1_u16.to_be_bytes());
        aiff.extend_from_slice(&(samples.len() as u32).to_be_bytes());
        aiff.extend_from_slice(&16_u16.to_be_bytes());
        // 80-bit extended IEEE 754 for 44100.0 Hz: exp=0x400E, mantissa=0xAC44000000000000
        aiff.extend_from_slice(&[0x40, 0x0E, 0xAC, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
        aiff.extend_from_slice(b"SSND");
        aiff.extend_from_slice(&ssnd_len.to_be_bytes());
        aiff.extend_from_slice(&0_u32.to_be_bytes());
        aiff.extend_from_slice(&0_u32.to_be_bytes());
        for s in samples {
            aiff.extend_from_slice(&s.to_be_bytes());
        }

        let buf = decode_audio_auto(&aiff).expect("valid synthetic AIFF");
        assert_eq!(buf.sample_rate, 44100);
        assert_eq!(buf.mono_samples.len(), 4);
        assert!(buf.mono_samples[1] > 0.45);
        assert!(buf.mono_samples[2] < -0.45);
    }

    #[test]
    fn truncated_wav_returns_error_without_panicking() {
        assert!(decode_wav_mono_f32(b"RIFF").is_err());
        assert!(decode_wav_mono_f32(b"NOT_A_WAV_FILE_AT_ALL").is_err());
    }
}
