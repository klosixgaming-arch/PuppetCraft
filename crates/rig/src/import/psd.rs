use puppetcraft_geom::{Rect, Vec2};

use super::{ImportError, ImportedPuppet, infer_tags_from_layer_name, slugify_id, strip_independence_prefix};
use crate::{LayerPixels, MeshOptions, Puppet, PuppetLayer};

const MAX_LAYER_PIXELS: usize = 4096 * 4096;

#[derive(Debug, Clone)]
struct ChannelMeta {
    id: i16,
    data_len: usize,
}

#[derive(Debug, Clone)]
struct RawPsdLayer {
    name: String,
    visible: bool,
    opacity: f32,
    bounds: Rect,
    width: u32,
    height: u32,
    channels: Vec<ChannelMeta>,
    pixels: Option<LayerPixels>,
    section_divider: Option<u32>,
}

/// Clean-room binary parser for Photoshop Document (`8BPS` v1) layer hierarchy and bounding boxes.
pub fn parse_psd_puppet(default_name: &str, bytes: &[u8]) -> Result<ImportedPuppet, ImportError> {
    let mut cursor = Cursor::new(bytes);

    let sig = cursor.read_bytes(4)?;
    if sig != b"8BPS" {
        return Err(ImportError::InvalidPsd("missing 8BPS signature".to_owned()));
    }
    let version = cursor.read_u16()?;
    if version != 1 {
        return Err(ImportError::InvalidPsd(format!("unsupported PSD version {version} (expected 1)")));
    }
    cursor.skip(6)?; // reserved
    let _channels = cursor.read_u16()?;
    let height = cursor.read_u32()?;
    let width = cursor.read_u32()?;
    let depth = cursor.read_u16()?;
    let color_mode = cursor.read_u16()?;

    let canvas_size = Vec2::new(width as f32, height as f32);

    // Color mode data section
    let color_mode_len = cursor.read_u32()? as usize;
    cursor.skip(color_mode_len)?;

    // Image resources section
    let image_resources_len = cursor.read_u32()? as usize;
    cursor.skip(image_resources_len)?;

    // Layer and mask information section
    let layer_mask_len = cursor.read_u32()? as usize;
    let mut warnings = Vec::new();
    let mut raw_layers = Vec::new();

    if layer_mask_len > 0 {
        let layer_mask_end = cursor.pos().checked_add(layer_mask_len).ok_or_else(|| ImportError::InvalidPsd("layer section overflow".to_owned()))?;
        let layer_info_len = cursor.read_u32()? as usize;
        if layer_info_len > 0 {
            let layer_count_signed = cursor.read_i16()?;
            let layer_count = usize::from(layer_count_signed.unsigned_abs());
            raw_layers.reserve(layer_count);

            for _ in 0..layer_count {
                let top = cursor.read_i32()?;
                let left = cursor.read_i32()?;
                let bottom = cursor.read_i32()?;
                let right = cursor.read_i32()?;

                let channel_count = usize::from(cursor.read_u16()?);
                let mut channels = Vec::with_capacity(channel_count);
                for _ in 0..channel_count {
                    let ch_id = cursor.read_i16()?;
                    let ch_len = cursor.read_u32()? as usize;
                    channels.push(ChannelMeta { id: ch_id, data_len: ch_len });
                }

                let blend_sig = cursor.read_bytes(4)?;
                if blend_sig != b"8BIM" {
                    return Err(ImportError::InvalidPsd("invalid layer blend signature".to_owned()));
                }
                cursor.skip(4)?; // blend mode key
                let opacity_u8 = cursor.read_u8()?;
                let _clipping = cursor.read_u8()?;
                let flags = cursor.read_u8()?;
                let _filler = cursor.read_u8()?;

                let extra_len = cursor.read_u32()? as usize;
                let extra_start = cursor.pos();
                let extra_end = extra_start.checked_add(extra_len).ok_or_else(|| ImportError::InvalidPsd("extra data overflow".to_owned()))?;

                // Layer mask data
                let mask_len = cursor.read_u32()? as usize;
                cursor.skip(mask_len)?;

                // Blending ranges data
                let blending_len = cursor.read_u32()? as usize;
                cursor.skip(blending_len)?;

                // Pascal string layer name padded to a multiple of 4 bytes
                let name_len = usize::from(cursor.read_u8()?);
                let name_bytes = cursor.read_bytes(name_len)?;
                let mut name = String::from_utf8_lossy(name_bytes).into_owned();
                let pad = (4 - ((1 + name_len) % 4)) % 4;
                cursor.skip(pad)?;

                // Additional layer information blocks (lsct section divider, luni unicode name)
                let mut section_divider = None;
                while cursor.pos() + 12 <= extra_end {
                    let add_sig = cursor.read_bytes(4)?;
                    if add_sig != b"8BIM" && add_sig != b"8B64" {
                        break;
                    }
                    let add_key = cursor.read_bytes(4)?;
                    let add_len = cursor.read_u32()? as usize;
                    let block_start = cursor.pos();
                    let block_end = block_start.checked_add(add_len).ok_or_else(|| ImportError::InvalidPsd("additional info overflow".to_owned()))?;
                    if block_end > extra_end {
                        break;
                    }
                    if (add_key == b"lsct" || add_key == b"lsdk") && add_len >= 4 {
                        section_divider = Some(cursor.read_u32()?);
                    } else if add_key == b"luni" && add_len >= 4 {
                        let char_count = cursor.read_u32()? as usize;
                        if char_count.saturating_mul(2) <= add_len.saturating_sub(4) {
                            let mut utf16 = Vec::with_capacity(char_count);
                            for _ in 0..char_count {
                                utf16.push(cursor.read_u16()?);
                            }
                            let decoded = String::from_utf16_lossy(&utf16);
                            let trimmed = decoded.trim_end_matches('\0');
                            if !trimmed.is_empty() {
                                name = trimmed.to_owned();
                            }
                        }
                    }
                    cursor.seek(block_end)?;
                    if add_len % 2 == 1 && cursor.pos() < extra_end {
                        cursor.skip(1)?;
                    }
                }

                cursor.seek(extra_end)?;

                let visible = (flags & 0x02) == 0;
                let opacity = f32::from(opacity_u8) / 255.0;
                let bounds = Rect { min: Vec2::new(left as f32, top as f32), max: Vec2::new(right as f32, bottom as f32) };
                let layer_w = right.saturating_sub(left).max(0) as u32;
                let layer_h = bottom.saturating_sub(top).max(0) as u32;

                raw_layers.push(RawPsdLayer {
                    name,
                    visible,
                    opacity,
                    bounds,
                    width: layer_w,
                    height: layer_h,
                    channels,
                    pixels: None,
                    section_divider,
                });
            }

            // Channel image data follows all layer records in identical layer & channel order.
            if depth == 8 && color_mode == 3 {
                for layer in &mut raw_layers {
                    decode_layer_channels(&mut cursor, layer);
                }
            }
        }
        let _ = layer_mask_end;
    } else {
        warnings.push("PSD contains no layer records; created empty root puppet".to_owned());
    }

    let root = build_layer_tree(default_name, &raw_layers);
    let puppet = Puppet {
        id: slugify_id(default_name),
        name: default_name.to_owned(),
        canvas_size: Some(canvas_size),
        mesh_options: MeshOptions::default(),
        swap_sets: Vec::new(),
        root,
        behaviors: crate::behavior::default_behaviors(),
    };

    Ok(ImportedPuppet { puppet, canvas_size, warnings })
}

fn build_layer_tree(root_name: &str, raw_layers: &[RawPsdLayer]) -> PuppetLayer {
    let mut stack: Vec<PuppetLayer> = vec![PuppetLayer::new("root", root_name)];
    let mut counter: usize = 0;

    // PSD stores layers bottom-to-top; iterate in reverse for top-to-bottom hierarchy.
    for raw in raw_layers.iter().rev() {
        match raw.section_divider {
            Some(3) => {
                // Bounding section divider closes the current group in top-down traversal.
                if stack.len() > 1 {
                    if let Some(finished) = stack.pop() {
                        if let Some(parent) = stack.last_mut() {
                            parent.children.push(finished);
                        }
                    }
                }
            }
            Some(1 | 2) => {
                counter += 1;
                let layer = make_puppet_layer(raw, counter);
                stack.push(layer);
            }
            _ => {
                counter += 1;
                let layer = make_puppet_layer(raw, counter);
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(layer);
                }
            }
        }
    }

    while stack.len() > 1 {
        if let Some(finished) = stack.pop() {
            if let Some(parent) = stack.last_mut() {
                parent.children.push(finished);
            }
        }
    }

    stack.pop().unwrap_or_else(|| PuppetLayer::new("root", root_name))
}

fn make_puppet_layer(raw: &RawPsdLayer, index: usize) -> PuppetLayer {
    let (clean_name, independent) = strip_independence_prefix(&raw.name);
    let display_name = if clean_name.is_empty() { raw.name.as_str() } else { clean_name };
    let id = format!("{}-{index}", slugify_id(display_name));
    let mut layer = PuppetLayer::new(id, display_name);
    layer.visible = raw.visible;
    layer.independent = independent;
    layer.opacity = raw.opacity;
    if raw.bounds.width() > 0.0 || raw.bounds.height() > 0.0 {
        layer.bounds = Some(raw.bounds);
    }
    layer.pixels = raw.pixels.clone();
    for tag in infer_tags_from_layer_name(display_name) {
        layer.add_tag(tag);
    }
    layer
}

fn decode_layer_channels(cursor: &mut Cursor<'_>, layer: &mut RawPsdLayer) {
    let pixel_count = (layer.width as usize).saturating_mul(layer.height as usize);
    let can_decode = pixel_count > 0 && pixel_count <= MAX_LAYER_PIXELS && !layer.channels.is_empty();
    let mut r_plane: Option<Vec<u8>> = None;
    let mut g_plane: Option<Vec<u8>> = None;
    let mut b_plane: Option<Vec<u8>> = None;
    let mut a_plane: Option<Vec<u8>> = None;

    for ch in &layer.channels {
        let Ok(ch_bytes) = cursor.read_bytes(ch.data_len) else {
            return;
        };
        if !can_decode || ch_bytes.len() < 2 {
            continue;
        }
        let compression = u16::from_be_bytes([ch_bytes[0], ch_bytes[1]]);
        let payload = &ch_bytes[2..];
        let decoded = match compression {
            0 => {
                if payload.len() >= pixel_count {
                    Some(payload[..pixel_count].to_vec())
                } else {
                    None
                }
            }
            1 => decode_packbits_plane(payload, layer.width as usize, layer.height as usize),
            _ => None,
        };
        if let Some(plane) = decoded {
            match ch.id {
                0 => r_plane = Some(plane),
                1 => g_plane = Some(plane),
                2 => b_plane = Some(plane),
                -1 => a_plane = Some(plane),
                _ => {}
            }
        }
    }

    if let (Some(r), Some(g), Some(b)) = (r_plane, g_plane, b_plane) {
        let mut rgba = Vec::with_capacity(pixel_count.saturating_mul(4));
        for i in 0..pixel_count {
            rgba.push(r[i]);
            rgba.push(g[i]);
            rgba.push(b[i]);
            rgba.push(a_plane.as_ref().map_or(255, |a| a[i]));
        }
        layer.pixels = Some(LayerPixels { width: layer.width, height: layer.height, rgba });
    }
}

fn decode_packbits_plane(payload: &[u8], width: usize, height: usize) -> Option<Vec<u8>> {
    let counts_bytes = height.checked_mul(2)?;
    if payload.len() < counts_bytes {
        return None;
    }
    let mut out = Vec::with_capacity(width.checked_mul(height)?);
    let mut offset = counts_bytes;

    for row in 0..height {
        let row_len = usize::from(u16::from_be_bytes([payload[row * 2], payload[row * 2 + 1]]));
        let row_end = offset.checked_add(row_len)?;
        if row_end > payload.len() {
            return None;
        }
        let row_start_len = out.len();
        let mut p = offset;
        while p < row_end && out.len() - row_start_len < width {
            let header = payload[p] as i8;
            p += 1;
            if header >= 0 {
                let count = (header as usize) + 1;
                if p + count > row_end {
                    return None;
                }
                let take = count.min(width - (out.len() - row_start_len));
                out.extend_from_slice(&payload[p..p + take]);
                p += count;
            } else if header != -128 {
                let count = (1 - i32::from(header)) as usize;
                if p >= row_end {
                    return None;
                }
                let val = payload[p];
                p += 1;
                let take = count.min(width - (out.len() - row_start_len));
                out.extend(std::iter::repeat_n(val, take));
            }
        }
        while out.len() - row_start_len < width {
            out.push(0);
        }
        offset = row_end;
    }
    Some(out)
}

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn pos(&self) -> usize {
        self.pos
    }

    fn seek(&mut self, pos: usize) -> Result<(), ImportError> {
        if pos > self.data.len() {
            return Err(ImportError::InvalidPsd("unexpected end of PSD data".to_owned()));
        }
        self.pos = pos;
        Ok(())
    }

    fn skip(&mut self, len: usize) -> Result<(), ImportError> {
        let next = self.pos.checked_add(len).ok_or_else(|| ImportError::InvalidPsd("offset overflow".to_owned()))?;
        self.seek(next)
    }

    fn read_bytes(&mut self, len: usize) -> Result<&'a [u8], ImportError> {
        let end = self.pos.checked_add(len).ok_or_else(|| ImportError::InvalidPsd("offset overflow".to_owned()))?;
        if end > self.data.len() {
            return Err(ImportError::InvalidPsd("unexpected end of PSD data".to_owned()));
        }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn read_u8(&mut self) -> Result<u8, ImportError> {
        Ok(self.read_bytes(1)?[0])
    }

    fn read_u16(&mut self) -> Result<u16, ImportError> {
        let b = self.read_bytes(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    fn read_i16(&mut self) -> Result<i16, ImportError> {
        let b = self.read_bytes(2)?;
        Ok(i16::from_be_bytes([b[0], b[1]]))
    }

    fn read_u32(&mut self) -> Result<u32, ImportError> {
        let b = self.read_bytes(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_i32(&mut self) -> Result<i32, ImportError> {
        let b = self.read_bytes(4)?;
        Ok(i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
}
