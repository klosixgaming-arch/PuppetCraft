pub mod image_import;
pub mod lua_table;
pub mod psd;
pub mod puppet_archive;
pub mod zip_reader;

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
    #[error("invalid raster image: {0}")]
    InvalidImage(String),
    #[error("invalid ZIP archive: {0}")]
    InvalidZip(String),
    #[error("invalid metadata table: {0}")]
    InvalidMetadata(String),
    #[error("archive does not contain a supported layered artwork file")]
    MissingArtwork,
    #[error("decompression error: {0}")]
    Decompress(#[from] std::io::Error),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportedPuppet {
    pub puppet: Puppet,
    pub canvas_size: Vec2,
    pub raster: Option<DecodedImage>,
    pub warnings: Vec<String>,
}

/// Auto-detect and import a layered PSD (`8BPS`), a ZIP-packaged `.puppet` archive (`PK\x03\x04`),
/// or a PNG/JPEG raster image.
pub fn import_bytes(default_name: &str, bytes: &[u8]) -> Result<ImportedPuppet, ImportError> {
    if bytes.starts_with(b"8BPS") {
        import_psd_bytes(default_name, bytes)
    } else if bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06") {
        import_puppet_archive_bytes(default_name, bytes)
    } else if image_import::detect_image_format(bytes).is_some() {
        import_image_bytes(default_name, bytes)
    } else {
        Err(ImportError::UnsupportedFormat)
    }
}

/// Import a PNG or JPEG raster image into a single-layer puppet with decoded RGBA8 pixels.
pub fn import_image_bytes(default_name: &str, bytes: &[u8]) -> Result<ImportedPuppet, ImportError> {
    image_import::parse_image_puppet(default_name, bytes)
}

/// Import a layered PSD file and auto-tag its layer hierarchy.
pub fn import_psd_bytes(default_name: &str, bytes: &[u8]) -> Result<ImportedPuppet, ImportError> {
    psd::parse_psd_puppet(default_name, bytes)
}

/// Import a ZIP-packaged `.puppet` archive (embedded PSD + rigging metadata).
pub fn import_puppet_archive_bytes(default_name: &str, bytes: &[u8]) -> Result<ImportedPuppet, ImportError> {
    puppet_archive::parse_puppet_archive(default_name, bytes)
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
