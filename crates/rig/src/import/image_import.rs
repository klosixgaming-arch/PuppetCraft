use image::ImageFormat;
use puppetcraft_geom::{Rect, Vec2};

use super::{DecodedImage, ImportError, ImportedPuppet, infer_tags_from_layer_name, slugify_id, strip_independence_prefix};
use crate::{MeshOptions, Puppet, PuppetLayer};

const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";
const JPEG_MAGIC: &[u8] = &[0xFF, 0xD8, 0xFF];

/// Detect whether `bytes` begins with a supported raster image signature (PNG or JPEG).
#[must_use]
pub fn detect_image_format(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.starts_with(PNG_MAGIC) {
        Some(ImageFormat::Png)
    } else if bytes.starts_with(JPEG_MAGIC) {
        Some(ImageFormat::Jpeg)
    } else {
        None
    }
}

/// Decode a PNG or JPEG image into RGBA8 pixels and wrap it as a single-layer `Puppet`.
pub fn parse_image_puppet(default_name: &str, bytes: &[u8]) -> Result<ImportedPuppet, ImportError> {
    let format = detect_image_format(bytes).ok_or(ImportError::UnsupportedFormat)?;
    let decoded = image::load_from_memory_with_format(bytes, format).map_err(|e| ImportError::InvalidImage(e.to_string()))?;
    let rgba_img = decoded.to_rgba8();
    let (width, height) = rgba_img.dimensions();
    let rgba = rgba_img.into_raw();

    let canvas_size = Vec2::new(width as f32, height as f32);
    let (clean_name, independent) = strip_independence_prefix(default_name);
    let display_name = if clean_name.is_empty() { "Image Layer" } else { clean_name };

    let mut image_layer = PuppetLayer::new(format!("{}-1", slugify_id(display_name)), display_name);
    image_layer.independent = independent;
    image_layer.bounds = Some(Rect::from_min_size(Vec2::ZERO, canvas_size));
    for tag in infer_tags_from_layer_name(display_name) {
        image_layer.add_tag(tag);
    }

    let mut root = PuppetLayer::new("root", display_name);
    root.bounds = Some(Rect::from_min_size(Vec2::ZERO, canvas_size));
    root.children.push(image_layer);

    let puppet = Puppet {
        id: slugify_id(display_name),
        name: display_name.to_owned(),
        canvas_size: Some(canvas_size),
        mesh_options: MeshOptions::default(),
        swap_sets: Vec::new(),
        root,
    };

    Ok(ImportedPuppet { puppet, canvas_size, raster: Some(DecodedImage { width, height, rgba }), warnings: Vec::new() })
}
