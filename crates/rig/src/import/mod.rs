pub mod psd;
pub mod svg;

#[cfg(test)]
mod tests;

use puppetcraft_geom::Vec2;
use thiserror::Error;

use crate::{PartTag, Puppet};

#[derive(Debug, Error)]
pub enum ImportError {
    #[error("unsupported or unrecognized puppet file format")]
    UnsupportedFormat,
    #[error("invalid PSD header or structure: {0}")]
    InvalidPsd(String),
    #[error("invalid SVG artwork: {0}")]
    InvalidSvg(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportedPuppet {
    pub puppet: Puppet,
    pub canvas_size: Vec2,
    pub warnings: Vec<String>,
}

/// Auto-detect and import a supported layered artwork file (`8BPS` v1 PSD or W3C SVG).
pub fn import_bytes(default_name: &str, bytes: &[u8]) -> Result<ImportedPuppet, ImportError> {
    if bytes.starts_with(b"8BPS") {
        import_psd_bytes(default_name, bytes)
    } else if looks_like_svg(bytes) {
        import_svg_bytes(default_name, bytes)
    } else {
        Err(ImportError::UnsupportedFormat)
    }
}

/// Import a layered PSD file (`8BPS` v1 public specification) and auto-tag its layer hierarchy.
pub fn import_psd_bytes(default_name: &str, bytes: &[u8]) -> Result<ImportedPuppet, ImportError> {
    psd::parse_psd_puppet(default_name, bytes)
}

/// Import a layered SVG file (W3C SVG public specification) and auto-tag its `<g>` hierarchy.
pub fn import_svg_bytes(default_name: &str, bytes: &[u8]) -> Result<ImportedPuppet, ImportError> {
    svg::parse_svg_puppet(default_name, bytes)
}

fn looks_like_svg(bytes: &[u8]) -> bool {
    let prefix_len = bytes.len().min(512);
    std::str::from_utf8(&bytes[..prefix_len]).is_ok_and(|s| s.contains("<svg"))
}

/// Strip common independence prefix (`+`) from a layer name and return `(clean_name, independent)`.
#[must_use]
pub fn strip_independence_prefix(raw_name: &str) -> (&str, bool) {
    if let Some(stripped) = raw_name.strip_prefix('+') { (stripped.trim(), true) } else { (raw_name.trim(), false) }
}

/// Infer semantic `PartTag`s from a clean layer name using standard 2D rigging naming conventions.
#[must_use]
pub fn infer_tags_from_layer_name(raw_name: &str) -> Vec<PartTag> {
    let (clean, _) = strip_independence_prefix(raw_name);
    let lower = clean.to_ascii_lowercase();
    let mut tags = Vec::new();

    let mut push = |tag: PartTag| {
        if !tags.contains(&tag) {
            tags.push(tag);
        }
    };

    if lower == "head" || lower.ends_with(" head") {
        push(PartTag::Head);
    }
    if lower.contains("left eyebrow") || lower.contains("l eyebrow") {
        push(PartTag::LeftEyebrow);
    }
    if lower.contains("right eyebrow") || lower.contains("r eyebrow") {
        push(PartTag::RightEyebrow);
    }
    if lower.contains("left blink") {
        push(PartTag::LeftBlink);
    }
    if lower.contains("right blink") {
        push(PartTag::RightBlink);
    }
    if lower.contains("left pupil") {
        push(PartTag::LeftPupil);
    }
    if lower.contains("right pupil") {
        push(PartTag::RightPupil);
    }
    if lower.contains("left eye range") || lower.contains("left eyeball") {
        push(PartTag::LeftEyeRange);
    } else if lower.contains("left eye") && !lower.contains("eyebrow") {
        push(PartTag::LeftEye);
    }
    if lower.contains("right eye range") || lower.contains("right eyeball") {
        push(PartTag::RightEyeRange);
    } else if lower.contains("right eye") && !lower.contains("eyebrow") {
        push(PartTag::RightEye);
    }
    if lower.contains("neutral mouth") {
        push(PartTag::NeutralMouth);
        push(PartTag::Mouth);
    } else if lower == "mouth" || lower.contains("mouth") {
        push(PartTag::Mouth);
    }
    if lower == "body" || lower == "torso" {
        push(PartTag::Torso);
    }
    if lower.contains("left arm") {
        push(PartTag::LeftArm);
    }
    if lower.contains("right arm") {
        push(PartTag::RightArm);
    }
    if lower.contains("left leg") {
        push(PartTag::LeftLeg);
    }
    if lower.contains("right leg") {
        push(PartTag::RightLeg);
    }

    tags
}

pub(crate) fn slugify_id(input: &str) -> String {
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
    if trimmed.is_empty() { "layer".to_owned() } else { trimmed.to_owned() }
}
