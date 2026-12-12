use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{LipSyncFrame, Viseme};

#[derive(Debug, Error)]
pub enum AudioImportError {
    #[error("unsupported or unrecognized audio format (expected WAV or AIFF)")]
    UnsupportedFormat,
    #[error("invalid WAV container: {0}")]
    InvalidWav(String),
    #[error("invalid AIFF container: {0}")]
    InvalidAiff(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioClip {
    pub id: String,
    pub name: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub duration_secs: f32,
    pub samples_mono: Vec<f32>,
}

/// Auto-detect and decode a WAV (`RIFF`/`WAVE`) or AIFF (`FORM`/`AIFF`) audio buffer into mono `f32` samples.
pub fn import_audio_bytes(name: &str, bytes: &[u8]) -> Result<AudioClip, AudioImportError> {
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE" {
        parse_wav(name, bytes)
    } else if bytes.len() >= 12 && &bytes[0..4] == b"FORM" && &bytes[8..12] == b"AIFF" {
        parse_aiff(name, bytes)
    } else {
        Err(AudioImportError::UnsupportedFormat)
    }
}

/// Slice an `AudioClip` into frame-aligned windows at `fps` and classify each frame's `Viseme`.
#[must_use]
pub fn analyze_lip_sync(clip: &AudioClip, fps: f32) -> Vec<LipSyncFrame> {
    if clip.samples_mono.is_empty() || clip.sample_rate == 0 {
        return Vec::new();
    }
    let safe_fps = if fps > 0.0 { fps } else { 30.0 };
    let window = ((clip.sample_rate as f32 / safe_fps).round() as usize).max(1);
    clip.samples_mono.chunks(window).map(classify_window_with_zcr).collect()
}

fn classify_window_with_zcr(samples: &[f32]) -> LipSyncFrame {
    if samples.is_empty() {
        return LipSyncFrame { viseme: Viseme::Neutral, energy: 0.0 };
    }
    let sum_sq: f32 = samples.iter().map(|s| s * s).sum();
    let rms = (sum_sq / samples.len() as f32).sqrt();

    if rms < 0.02 {
        return LipSyncFrame { viseme: Viseme::Neutral, energy: rms };
    }

    let crossings = samples.windows(2).filter(|w| (w[0] >= 0.0) != (w[1] >= 0.0)).count();
    let zcr = if samples.len() > 1 { crossings as f32 / (samples.len() - 1) as f32 } else { 0.0 };

    let viseme = if zcr > 0.35 {
        if rms < 0.10 { Viseme::F } else { Viseme::S }
    } else if zcr > 0.18 {
        Viseme::Ee
    } else if rms >= 0.25 {
        Viseme::Ah
    } else if rms >= 0.12 {
        Viseme::Oh
    } else {
        Viseme::Uh
    };

    LipSyncFrame { viseme, energy: rms }
}

fn parse_wav(name: &str, bytes: &[u8]) -> Result<AudioClip, AudioImportError> {
    let mut pos = 12usize;
    let mut format_tag: Option<u16> = None;
    let mut channels: u16 = 0;
    let mut sample_rate: u32 = 0;
    let mut bits_per_sample: u16 = 0;
    let mut data_slice: Option<&[u8]> = None;

    while pos + 8 <= bytes.len() {
        let chunk_id = &bytes[pos..pos + 4];
        let chunk_size = u32::from_le_bytes([bytes[pos + 4], bytes[pos + 5], bytes[pos + 6], bytes[pos + 7]]) as usize;
        pos += 8;
        let end = pos.saturating_add(chunk_size).min(bytes.len());
        let body = &bytes[pos..end];

        if chunk_id == b"fmt " {
            if body.len() < 16 {
                return Err(AudioImportError::InvalidWav("truncated fmt chunk".to_owned()));
            }
            format_tag = Some(u16::from_le_bytes([body[0], body[1]]));
            channels = u16::from_le_bytes([body[2], body[3]]);
            sample_rate = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
            bits_per_sample = u16::from_le_bytes([body[14], body[15]]);
        } else if chunk_id == b"data" {
            data_slice = Some(body);
        }

        pos = end + (chunk_size % 2);
    }

    let fmt = format_tag.ok_or_else(|| AudioImportError::InvalidWav("missing fmt chunk".to_owned()))?;
    let data = data_slice.ok_or_else(|| AudioImportError::InvalidWav("missing data chunk".to_owned()))?;
    if channels == 0 || sample_rate == 0 {
        return Err(AudioImportError::InvalidWav("invalid channel count or sample rate".to_owned()));
    }

    let interleaved = match (fmt, bits_per_sample) {
        (1, 8) => data.iter().map(|&b| (f32::from(b) - 128.0) / 128.0).collect::<Vec<f32>>(),
        (1, 16) => data.chunks_exact(2).map(|c| f32::from(i16::from_le_bytes([c[0], c[1]])) / 32768.0).collect(),
        (1, 24) => data
            .chunks_exact(3)
            .map(|c| {
                let raw = i32::from_le_bytes([c[0], c[1], c[2], if c[2] & 0x80 != 0 { 0xFF } else { 0x00 }]);
                raw as f32 / 8_388_608.0
            })
            .collect(),
        (1, 32) => data.chunks_exact(4).map(|c| i32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f32 / 2_147_483_648.0).collect(),
        (3, 32) => data.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]).clamp(-1.0, 1.0)).collect(),
        (other_fmt, other_bits) => {
            return Err(AudioImportError::InvalidWav(format!("unsupported WAV format={other_fmt} bits={other_bits}")));
        }
    };

    let samples_mono = downmix_to_mono(&interleaved, channels);
    let duration_secs = samples_mono.len() as f32 / sample_rate as f32;

    Ok(AudioClip { id: slugify_audio_id(name), name: name.to_owned(), sample_rate, channels, duration_secs, samples_mono })
}

fn parse_aiff(name: &str, bytes: &[u8]) -> Result<AudioClip, AudioImportError> {
    let mut pos = 12usize;
    let mut channels: u16 = 0;
    let mut sample_rate: u32 = 0;
    let mut bits_per_sample: u16 = 0;
    let mut ssnd_slice: Option<&[u8]> = None;

    while pos + 8 <= bytes.len() {
        let chunk_id = &bytes[pos..pos + 4];
        let chunk_size = u32::from_be_bytes([bytes[pos + 4], bytes[pos + 5], bytes[pos + 6], bytes[pos + 7]]) as usize;
        pos += 8;
        let end = pos.saturating_add(chunk_size).min(bytes.len());
        let body = &bytes[pos..end];

        if chunk_id == b"COMM" {
            if body.len() < 18 {
                return Err(AudioImportError::InvalidAiff("truncated COMM chunk".to_owned()));
            }
            channels = u16::from_be_bytes([body[0], body[1]]);
            bits_per_sample = u16::from_be_bytes([body[6], body[7]]);
            sample_rate = decode_ieee80_sample_rate(&body[8..18]);
        } else if chunk_id == b"SSND" {
            if body.len() < 8 {
                return Err(AudioImportError::InvalidAiff("truncated SSND chunk".to_owned()));
            }
            let offset = u32::from_be_bytes([body[0], body[1], body[2], body[3]]) as usize;
            let data_start = 8usize.saturating_add(offset).min(body.len());
            ssnd_slice = Some(&body[data_start..]);
        }

        pos = end + (chunk_size % 2);
    }

    let data = ssnd_slice.ok_or_else(|| AudioImportError::InvalidAiff("missing SSND chunk".to_owned()))?;
    if channels == 0 || sample_rate == 0 {
        return Err(AudioImportError::InvalidAiff("invalid COMM metadata".to_owned()));
    }

    let interleaved = match bits_per_sample {
        8 => data.iter().map(|&b| f32::from(b as i8) / 128.0).collect::<Vec<f32>>(),
        16 => data.chunks_exact(2).map(|c| f32::from(i16::from_be_bytes([c[0], c[1]])) / 32768.0).collect(),
        24 => data
            .chunks_exact(3)
            .map(|c| {
                let raw = i32::from_be_bytes([if c[0] & 0x80 != 0 { 0xFF } else { 0x00 }, c[0], c[1], c[2]]);
                raw as f32 / 8_388_608.0
            })
            .collect(),
        32 => data.chunks_exact(4).map(|c| i32::from_be_bytes([c[0], c[1], c[2], c[3]]) as f32 / 2_147_483_648.0).collect(),
        other => return Err(AudioImportError::InvalidAiff(format!("unsupported AIFF bit depth {other}"))),
    };

    let samples_mono = downmix_to_mono(&interleaved, channels);
    let duration_secs = samples_mono.len() as f32 / sample_rate as f32;

    Ok(AudioClip { id: slugify_audio_id(name), name: name.to_owned(), sample_rate, channels, duration_secs, samples_mono })
}

fn decode_ieee80_sample_rate(bytes: &[u8]) -> u32 {
    if bytes.len() < 10 {
        return 0;
    }
    let exp = i32::from(u16::from_be_bytes([bytes[0] & 0x7F, bytes[1]])) - 16383;
    let mantissa = u64::from_be_bytes([bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7], bytes[8], bytes[9]]);
    if !(0..=31).contains(&exp) {
        return 0;
    }
    let val = (mantissa as f64) * 2.0_f64.powi(exp - 63);
    val.round().clamp(0.0, f64::from(u32::MAX)) as u32
}

fn downmix_to_mono(interleaved: &[f32], channels: u16) -> Vec<f32> {
    let ch = usize::from(channels);
    if ch <= 1 {
        return interleaved.to_vec();
    }
    interleaved.chunks_exact(ch).map(|frame| frame.iter().sum::<f32>() / ch as f32).collect()
}

fn slugify_audio_id(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_dash = false;
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_end_matches('-');
    if trimmed.is_empty() { "audio-clip".to_owned() } else { trimmed.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_wav_pcm16(sample_rate: u32, channels: u16, samples: &[i16]) -> Vec<u8> {
        let data_len = u32::try_from(samples.len() * 2).unwrap();
        let riff_len = 36 + data_len;
        let byte_rate = sample_rate * u32::from(channels) * 2;
        let block_align = channels * 2;

        let mut out = Vec::with_capacity((riff_len + 8) as usize);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&riff_len.to_le_bytes());
        out.extend_from_slice(b"WAVE");
        out.extend_from_slice(b"fmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes()); // PCM
        out.extend_from_slice(&channels.to_le_bytes());
        out.extend_from_slice(&sample_rate.to_le_bytes());
        out.extend_from_slice(&byte_rate.to_le_bytes());
        out.extend_from_slice(&block_align.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&data_len.to_le_bytes());
        for &s in samples {
            out.extend_from_slice(&s.to_le_bytes());
        }
        out
    }

    fn build_aiff_pcm16_44100(samples: &[i16]) -> Vec<u8> {
        let ssnd_data_len = u32::try_from(samples.len() * 2).unwrap();
        let ssnd_chunk_size = 8 + ssnd_data_len;
        let form_size = 4 + (8 + 18) + (8 + ssnd_chunk_size);
        let mut out = Vec::new();
        out.extend_from_slice(b"FORM");
        out.extend_from_slice(&form_size.to_be_bytes());
        out.extend_from_slice(b"AIFF");
        // COMM chunk (18 bytes)
        out.extend_from_slice(b"COMM");
        out.extend_from_slice(&18u32.to_be_bytes());
        out.extend_from_slice(&1u16.to_be_bytes()); // 1 channel
        out.extend_from_slice(&u32::try_from(samples.len()).unwrap().to_be_bytes());
        out.extend_from_slice(&16u16.to_be_bytes()); // 16-bit
        // 44100.0 in IEEE 80-bit extended: 0x400E AC44 0000 0000 0000
        out.extend_from_slice(&[0x40, 0x0E, 0xAC, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
        // SSND chunk
        out.extend_from_slice(b"SSND");
        out.extend_from_slice(&ssnd_chunk_size.to_be_bytes());
        out.extend_from_slice(&0u32.to_be_bytes()); // offset
        out.extend_from_slice(&0u32.to_be_bytes()); // blockSize
        for &s in samples {
            out.extend_from_slice(&s.to_be_bytes());
        }
        out
    }

    #[test]
    fn wav_importer_decodes_and_extracts_lip_sync_visemes() {
        // 0.1s at 16kHz = 1600 samples: first half silence, second half loud low-freq wave
        let mut pcm = vec![0i16; 800];
        for i in 0..800 {
            let phase = 2.0 * std::f32::consts::PI * 200.0 * (i as f32 / 16_000.0);
            pcm.push((phase.sin() * 20_000.0) as i16);
        }
        let wav = build_wav_pcm16(16_000, 1, &pcm);
        let clip = import_audio_bytes("Voice Take 1", &wav).expect("valid WAV");
        assert_eq!(clip.sample_rate, 16_000);
        assert_eq!(clip.channels, 1);
        assert!((clip.duration_secs - 0.1).abs() < 1e-3);

        let frames = analyze_lip_sync(&clip, 20.0);
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].viseme, Viseme::Neutral);
        assert_eq!(frames[1].viseme, Viseme::Ah);
    }

    #[test]
    fn aiff_importer_decodes_big_endian_pcm() {
        let aiff = build_aiff_pcm16_44100(&[0, 16_384, -16_384, 0]);
        let clip = import_audio_bytes("Mac Take", &aiff).expect("valid AIFF");
        assert_eq!(clip.sample_rate, 44_100);
        assert_eq!(clip.samples_mono.len(), 4);
        assert!((clip.samples_mono[1] - 0.5).abs() < 1e-3);
    }

    #[test]
    fn invalid_audio_returns_unsupported() {
        assert!(matches!(import_audio_bytes("bad", b"nope"), Err(AudioImportError::UnsupportedFormat)));
    }
}
