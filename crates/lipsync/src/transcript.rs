use serde::{Deserialize, Serialize};

use crate::{Viseme, VisemeKey};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TranscriptCue {
    pub start_secs: f32,
    pub end_secs: f32,
    pub text: String,
}

fn parse_timestamp_secs(raw: &str) -> Option<f32> {
    let cleaned = raw.trim().replace(',', ".");
    let parts: Vec<&str> = cleaned.split(':').collect();
    match parts.as_slice() {
        [mm, ss] => {
            let m: f32 = mm.parse().ok()?;
            let s: f32 = ss.parse().ok()?;
            Some(m * 60.0 + s)
        }
        [hh, mm, ss] => {
            let h: f32 = hh.parse().ok()?;
            let m: f32 = mm.parse().ok()?;
            let s: f32 = ss.parse().ok()?;
            Some(h * 3600.0 + m * 60.0 + s)
        }
        _ => None,
    }
}

/// Parse SubRip (`.srt`) or WebVTT (`.vtt`) timecoded transcript text into cues.
#[must_use]
pub fn parse_subtitles(input: &str) -> Vec<TranscriptCue> {
    let mut cues = Vec::new();
    let lines: Vec<&str> = input.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].trim();
        if let Some((left, right)) = line.split_once("-->") {
            let right_ts = right.split_whitespace().next().unwrap_or("");
            if let (Some(start), Some(end)) = (parse_timestamp_secs(left), parse_timestamp_secs(right_ts)) {
                i += 1;
                let mut text_lines = Vec::new();
                while i < lines.len() && !lines[i].trim().is_empty() {
                    text_lines.push(lines[i].trim());
                    i += 1;
                }
                let text = text_lines.join(" ");
                if !text.is_empty() && end >= start {
                    cues.push(TranscriptCue { start_secs: start, end_secs: end, text });
                }
                continue;
            }
        }
        i += 1;
    }
    cues
}

/// Rule-based clean-room grapheme-to-viseme mapper for English transcript cues.
#[must_use]
pub fn text_to_visemes(text: &str) -> Vec<Viseme> {
    let chars: Vec<char> = text.to_ascii_lowercase().chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        let next = chars.get(i + 1).copied();
        let viseme = match (ch, next) {
            ('t', Some('h')) | ('d', _) | ('t', _) | ('n', _) => {
                if ch == 't' && next == Some('h') {
                    i += 1;
                }
                Some(Viseme::D)
            }
            ('o', Some('o')) | ('w', _) => {
                if ch == 'o' && next == Some('o') {
                    i += 1;
                }
                Some(Viseme::Woo)
            }
            ('e', Some('e')) | ('i', _) | ('y', _) => {
                if ch == 'e' && next == Some('e') {
                    i += 1;
                }
                Some(Viseme::Ee)
            }
            ('a', _) => Some(Viseme::Ah),
            ('e', _) => Some(Viseme::Ee),
            ('o', _) => Some(Viseme::Oh),
            ('u', _) => Some(Viseme::Uh),
            ('f', _) | ('v', _) => Some(Viseme::F),
            ('l', _) => Some(Viseme::L),
            ('m', _) | ('b', _) | ('p', _) => Some(Viseme::M),
            ('r', _) => Some(Viseme::R),
            ('s', _) | ('z', _) | ('c', _) | ('x', _) => Some(Viseme::S),
            (' ', _) | ('.', _) | (',', _) | ('!', _) | ('?', _) => Some(Viseme::Neutral),
            _ => None,
        };
        if let Some(v) = viseme {
            if out.last().copied() != Some(v) {
                out.push(v);
            }
        }
        i += 1;
    }
    out
}

/// Convert timed transcript cues into a frame-indexed viseme key track.
#[must_use]
pub fn viseme_track_from_cues(cues: &[TranscriptCue], fps: f32) -> Vec<VisemeKey> {
    if cues.is_empty() || !fps.is_finite() || fps <= 0.0 {
        return Vec::new();
    }
    let mut keys = Vec::new();
    for cue in cues {
        let visemes = text_to_visemes(&cue.text);
        if visemes.is_empty() {
            continue;
        }
        let duration = (cue.end_secs - cue.start_secs).max(0.04);
        let step = duration / (visemes.len() as f32);
        for (idx, viseme) in visemes.into_iter().enumerate() {
            let t = cue.start_secs + step * (idx as f32);
            let frame = (t.max(0.0) * fps).round() as u64;
            let energy = if viseme == Viseme::Neutral { 0.0 } else { 0.75 };
            if keys.last().map(|k: &VisemeKey| k.viseme) != Some(viseme) {
                keys.push(VisemeKey { frame, viseme, energy });
            }
        }
        let end_frame = (cue.end_secs.max(0.0) * fps).round() as u64;
        if keys.last().map(|k| k.viseme) != Some(Viseme::Neutral) {
            keys.push(VisemeKey { frame: end_frame, viseme: Viseme::Neutral, energy: 0.0 });
        }
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_srt_and_vtt_into_viseme_keys() {
        let srt = "1\n00:00:00,500 --> 00:00:01,500\nHello world!\n\n2\n00:00:02,000 --> 00:00:03,000\nPuppet craft.\n";
        let cues = parse_subtitles(srt);
        assert_eq!(cues.len(), 2);
        assert!((cues[0].start_secs - 0.5).abs() < 1e-4);

        let vtt = "WEBVTT\n\n00:01.000 --> 00:02.250 align:start\nLook up!\n";
        let vtt_cues = parse_subtitles(vtt);
        assert_eq!(vtt_cues.len(), 1);
        assert_eq!(vtt_cues[0].text, "Look up!");

        let track = viseme_track_from_cues(&cues, 24.0);
        assert!(track.len() >= 4);
        assert_eq!(track.last().unwrap().viseme, Viseme::Neutral);
    }
}
