use puppetcraft_geom::Vec2;

use super::{ImportError, ImportedPuppet, infer_tags_from_layer_name, slugify_id, strip_independence_prefix};
use crate::{MeshOptions, Puppet, PuppetLayer};

const MAX_SVG_BYTES: usize = 32 * 1024 * 1024;
const MAX_NESTING_DEPTH: usize = 64;

/// Clean-room bounded SVG layered puppet importer (W3C SVG 1.1 / 2.0 public specification).
/// Extracts `viewBox` / `width` / `height` and nested `<g id="...">` layer groups.
pub fn parse_svg_puppet(default_name: &str, bytes: &[u8]) -> Result<ImportedPuppet, ImportError> {
    if bytes.len() > MAX_SVG_BYTES {
        return Err(ImportError::InvalidSvg("SVG exceeds 32 MiB limit".to_owned()));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| ImportError::InvalidSvg("SVG is not valid UTF-8".to_owned()))?;
    let Some(svg_start) = text.find("<svg") else {
        return Err(ImportError::InvalidSvg("missing <svg> root element".to_owned()));
    };

    let mut canvas_size = Vec2::new(512.0, 512.0);
    let mut root = PuppetLayer::new("root", default_name);
    let mut stack: Vec<PuppetLayer> = Vec::new();
    let mut counter = 0_usize;

    let mut cursor = svg_start;
    while let Some(rel_lt) = text[cursor..].find('<') {
        let tag_start = cursor + rel_lt;
        let Some(rel_gt) = text[tag_start..].find('>') else {
            break;
        };
        let tag_end = tag_start + rel_gt;
        let raw_tag = text[tag_start + 1..tag_end].trim();
        cursor = tag_end + 1;

        if raw_tag.is_empty() || raw_tag.starts_with('!') || raw_tag.starts_with('?') {
            continue;
        }
        if raw_tag.starts_with("svg") && raw_tag.as_bytes().get(3).is_none_or(|b| b.is_ascii_whitespace()) {
            if let Some(size) = parse_svg_dimensions(raw_tag) {
                canvas_size = size;
            }
            continue;
        }

        if raw_tag.starts_with("/g") && raw_tag.as_bytes().get(2).is_none_or(|b| b.is_ascii_whitespace()) {
            if let Some(finished) = stack.pop() {
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(finished);
                } else {
                    root.children.push(finished);
                }
            }
            continue;
        }

        if raw_tag.starts_with('g') && raw_tag.as_bytes().get(1).is_none_or(|b| b.is_ascii_whitespace() || *b == b'/') {
            if stack.len() >= MAX_NESTING_DEPTH {
                return Err(ImportError::InvalidSvg("SVG group nesting exceeds maximum depth".to_owned()));
            }
            let self_closing = raw_tag.ends_with('/');
            counter += 1;
            let raw_name =
                extract_attr(raw_tag, "inkscape:label").or_else(|| extract_attr(raw_tag, "id")).unwrap_or_else(|| format!("Group {counter}"));
            let (clean_name, independent) = strip_independence_prefix(&raw_name);
            let mut layer = PuppetLayer::new(format!("{}-{counter}", slugify_id(clean_name)), clean_name);
            layer.independent = independent;
            layer.visible = !is_hidden_style(raw_tag);
            if let Some(op) = extract_attr(raw_tag, "opacity").and_then(|v| v.parse::<f32>().ok()) {
                layer.opacity = op.clamp(0.0, 1.0);
            }
            for tag in infer_tags_from_layer_name(&raw_name) {
                layer.add_tag(tag);
            }

            if self_closing {
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(layer);
                } else {
                    root.children.push(layer);
                }
            } else {
                stack.push(layer);
            }
        }
    }

    while let Some(unfinished) = stack.pop() {
        if let Some(parent) = stack.last_mut() {
            parent.children.push(unfinished);
        } else {
            root.children.push(unfinished);
        }
    }

    let puppet = Puppet {
        id: slugify_id(default_name),
        name: default_name.to_owned(),
        canvas_size: Some(canvas_size),
        mesh_options: MeshOptions::default(),
        swap_sets: Vec::new(),
        root,
        behaviors: crate::behavior::default_behaviors(),
    };

    Ok(ImportedPuppet { puppet, canvas_size, warnings: Vec::new() })
}

fn parse_svg_dimensions(tag: &str) -> Option<Vec2> {
    if let Some(vb) = extract_attr(tag, "viewBox") {
        let nums: Vec<f32> = vb.split(|c: char| c.is_ascii_whitespace() || c == ',').filter_map(|s| s.parse::<f32>().ok()).collect();
        if nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0 {
            return Some(Vec2::new(nums[2], nums[3]));
        }
    }
    let w = extract_attr(tag, "width").and_then(|s| parse_px_number(&s));
    let h = extract_attr(tag, "height").and_then(|s| parse_px_number(&s));
    match (w, h) {
        (Some(w), Some(h)) if w > 0.0 && h > 0.0 => Some(Vec2::new(w, h)),
        _ => None,
    }
}

fn parse_px_number(raw: &str) -> Option<f32> {
    raw.trim().trim_end_matches("px").trim().parse::<f32>().ok()
}

fn is_hidden_style(tag: &str) -> bool {
    if extract_attr(tag, "display").is_some_and(|v| v.eq_ignore_ascii_case("none")) {
        return true;
    }
    if extract_attr(tag, "visibility").is_some_and(|v| v.eq_ignore_ascii_case("hidden")) {
        return true;
    }
    extract_attr(tag, "style").is_some_and(|s| s.to_ascii_lowercase().contains("display:none") || s.to_ascii_lowercase().contains("display: none"))
}

fn extract_attr(tag: &str, name: &str) -> Option<String> {
    let mut search = tag;
    while let Some(pos) = search.find(name) {
        let before_ok = pos == 0 || search.as_bytes()[pos - 1].is_ascii_whitespace();
        let after = &search[pos + name.len()..];
        let trimmed = after.trim_start();
        if before_ok {
            if let Some(after_eq) = trimmed.strip_prefix('=') {
                let val_part = after_eq.trim_start();
                let quote = val_part.chars().next()?;
                if quote == '"' || quote == '\'' {
                    let rest = &val_part[1..];
                    let end = rest.find(quote)?;
                    return Some(rest[..end].to_owned());
                }
            }
        }
        search = &search[pos + name.len()..];
    }
    None
}
