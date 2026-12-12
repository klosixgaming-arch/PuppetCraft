use std::collections::HashMap;
use std::io::Read;

use flate2::read::GzDecoder;
use puppetcraft_geom::Vec2;

use super::lua_table::{LuaTable, LuaValue, parse_lua_value};
use super::psd::parse_psd_puppet;
use super::zip_reader::read_zip_entries;
use super::{ImportError, ImportedPuppet, slugify_id, strip_independence_prefix};
use crate::{MeshOptions, PartTag, PuppetLayer, RigPin, SwapSet, TriggerDef, WarpMode};

const ROPE_MAGIC: &[u8] = b"Rope10LM";
const GZIP_MAGIC: &[u8] = &[0x1f, 0x8b, 0x08];

/// Clean-room importer for ZIP-packaged `.puppet` archives containing an embedded PSD and optional
/// `Rope10LM` rigging metadata.
pub fn parse_puppet_archive(default_name: &str, bytes: &[u8]) -> Result<ImportedPuppet, ImportError> {
    let entries = read_zip_entries(bytes)?;

    let psd_entry = entries.iter().find(|e| e.name.to_ascii_lowercase().ends_with(".psd")).ok_or(ImportError::MissingArtwork)?;

    let mut puppet_name = default_name.to_owned();
    let mut warnings = Vec::new();

    if let Some(info_entry) = entries.iter().find(|e| e.name == "_archive_info" || e.name.ends_with("/_archive_info")) {
        let text = String::from_utf8_lossy(&info_entry.data);
        match parse_lua_value(&text) {
            Ok(LuaValue::Table(info)) => {
                if let Some(root_path) = info.get_str("rootPuppetPPath") {
                    if let Some(leaf) = root_path.rsplit('/').next().filter(|s| !s.is_empty()) {
                        puppet_name = leaf.to_owned();
                    }
                }
            }
            Ok(_) => {}
            Err(err) => warnings.push(format!("skipped _archive_info metadata: {err}")),
        }
    }

    let mut imported = parse_psd_puppet(&puppet_name, &psd_entry.data)?;
    imported.warnings.append(&mut warnings);

    if let Some(rope_entry) = entries.iter().find(|e| e.name.ends_with("projectdata.rope")) {
        apply_rope_metadata(&rope_entry.data, &mut imported);
    }

    Ok(imported)
}

fn apply_rope_metadata(rope_bytes: &[u8], imported: &mut ImportedPuppet) {
    let blobs = extract_gzip_lua_tables(rope_bytes);
    for table in blobs {
        if table.tag.as_deref() != Some("Puppet") {
            continue;
        }
        apply_puppet_blob(&table, imported);
    }
}

fn extract_gzip_lua_tables(rope_bytes: &[u8]) -> Vec<LuaTable> {
    let mut tables = Vec::new();
    let mut pos = 0;

    while let Some(rel) = find_subslice(&rope_bytes[pos..], ROPE_MAGIC) {
        let rec_start = pos + rel + ROPE_MAGIC.len();
        let next_rel = find_subslice(&rope_bytes[rec_start..], ROPE_MAGIC);
        let rec_end = next_rel.map_or(rope_bytes.len(), |r| rec_start + r);
        let record = &rope_bytes[rec_start..rec_end];

        if let Some(gz_offset) = find_subslice(record, GZIP_MAGIC) {
            let mut decoder = GzDecoder::new(&record[gz_offset..]);
            let mut text = String::new();
            if decoder.read_to_string(&mut text).is_ok() {
                if let Ok(LuaValue::Table(tbl)) = parse_lua_value(&text) {
                    tables.push(tbl);
                }
            }
        }
        pos = rec_end;
    }

    tables
}

fn apply_puppet_blob(blob: &LuaTable, imported: &mut ImportedPuppet) {
    let is_root = blob.get_bool("_isRootInPuppetFile").unwrap_or(false);

    if is_root {
        if let Some(opts) = blob.get_table("_tOptions") {
            imported.puppet.mesh_options = parse_mesh_options(opts);
        }
        if let Some(trigger_col) = blob.get_table("_oTriggerCollection") {
            let mut swap_sets = parse_swap_sets(trigger_col);
            imported.puppet.swap_sets.append(&mut swap_sets);
        }
    }

    let target_segments = blob.get_table("_originatingSkinPPath0").and_then(|p| p.get_str("p")).map(extract_layer_path_segments).unwrap_or_default();

    let locations = parse_tagged_locations(blob);
    let mut pins = Vec::new();
    let mut root_handle_tags = Vec::new();
    if let Some(origin) = blob.get_table("_origin") {
        collect_handles(origin, &locations, true, &mut pins, &mut root_handle_tags);
    }

    if let Some(layer) = find_layer_mut(&mut imported.puppet.root, &target_segments) {
        for tag in root_handle_tags {
            layer.add_tag(tag);
        }
        for pin in pins {
            if !layer.pins.iter().any(|existing| existing.name == pin.name && existing.position == pin.position) {
                layer.pins.push(pin);
            }
        }
    }

    // Apply binding-level metadata (tags, independence, opacity, visibility) to matching PSD layers.
    if let Some(bindings) = blob.get_table("_idaBindings").and_then(|b| b.get_table("_aIDArray")) {
        for entry in bindings.positional().filter_map(LuaValue::as_table) {
            let Some(binding) = entry.get_table("v") else { continue };
            let Some(ppath) = binding.get_table("_ppath").and_then(|p| p.get_str("p")) else { continue };
            let segments = extract_layer_path_segments(ppath);
            if segments.is_empty() {
                continue;
            }
            if let Some(layer) = find_layer_mut(&mut imported.puppet.root, &segments) {
                if let Some(active) = binding.get_bool("_active") {
                    layer.visible = active;
                }
                if let Some(opacity) = binding.get_f64("_opacity") {
                    layer.opacity = opacity.clamp(0.0, 1.0) as f32;
                }
                if let Some(warp_with_parent) = binding.get_bool("_warpWithParent") {
                    if !warp_with_parent {
                        layer.independent = true;
                    }
                }
                if let Some(tags_tbl) = binding.get_table("_tTags") {
                    for (tag_key, _) in tags_tbl.keyed() {
                        if let Some(tag) = map_external_tag_key(tag_key) {
                            layer.add_tag(tag);
                        }
                    }
                }
            }
        }
    }
}

fn parse_mesh_options(opts: &LuaTable) -> MeshOptions {
    let mut out = MeshOptions::default();
    if let Some(mode) = opts.get_str("warpWith") {
        out.warp_mode = if mode.eq_ignore_ascii_case("auto") { WarpMode::Auto } else { WarpMode::Contour };
    }
    if let Some(exp) = opts.get_f64("expansion") {
        out.expansion = exp as f32;
    }
    if let Some(cw) = opts.get_f64("causewayWidth") {
        out.causeway_width = cw as f32;
    }
    if let Some(area) = opts.get_f64("minTriangleAreaHint") {
        out.min_triangle_area_hint = area as f32;
    }
    out
}

fn parse_swap_sets(trigger_col: &LuaTable) -> Vec<SwapSet> {
    let mut sets = Vec::new();
    let Some(groups) = trigger_col.get_table("_idaTriggerGroups").and_then(|g| g.get_table("_aIDArray")) else {
        return sets;
    };

    for entry in groups.positional().filter_map(LuaValue::as_table) {
        let group_id = entry.get_str("id").unwrap_or("swap-set");
        let Some(group) = entry.get_table("v") else { continue };

        let default_trigger_id = group.get_str("_defaultTriggerID").map(ToOwned::to_owned);
        let allow_multiple_latches = group.get_bool("_bAllowMultipleLatches").unwrap_or(false);
        let mut triggers = Vec::new();

        if let Some(tr_arr) = group.get_table("_idaTriggers").and_then(|t| t.get_table("_aIDArray")) {
            for tr_entry in tr_arr.positional().filter_map(LuaValue::as_table) {
                let tr_id = tr_entry.get_str("id").unwrap_or("trigger");
                let Some(tr) = tr_entry.get_table("v") else { continue };
                let name = tr.get_str("_sUiName").unwrap_or(tr_id).to_owned();
                let key = tr.get_str("_triggerKey").filter(|k| !k.is_empty()).map(ToOwned::to_owned);
                let latch = tr.get_f64("_triggerLatch").is_some_and(|v| v >= 1.0);
                triggers.push(TriggerDef { id: slugify_id(tr_id), name, key, latch, target_layer_ids: Vec::new() });
            }
        }

        sets.push(SwapSet {
            id: slugify_id(group_id),
            name: group_id.to_owned(),
            default_trigger_id: default_trigger_id.map(|s| slugify_id(&s)),
            allow_multiple_latches,
            triggers,
        });
    }

    sets
}

fn parse_tagged_locations(blob: &LuaTable) -> HashMap<String, Vec2> {
    let mut out = HashMap::new();
    if let Some(locs) = blob.get_table("_tTaggedLocations") {
        for (name, val) in locs.keyed() {
            if let Some(coords) = val.as_table() {
                let mut nums = coords.positional().filter_map(LuaValue::as_f64);
                if let (Some(x), Some(y)) = (nums.next(), nums.next()) {
                    out.insert(name.to_owned(), Vec2::new(x as f32, y as f32));
                }
            }
        }
    }
    out
}

fn collect_handles(handle: &LuaTable, locations: &HashMap<String, Vec2>, is_origin: bool, pins: &mut Vec<RigPin>, origin_tags: &mut Vec<PartTag>) {
    let name = handle.get_str("_sName").unwrap_or("Handle");
    let loc_name = handle.get_table("_locationTag").and_then(|l| l.get_str("name_"));
    let pos = loc_name.and_then(|n| locations.get(n)).copied().unwrap_or(Vec2::ZERO);

    let mut tags = Vec::new();
    let mut draggable = false;
    if let Some(tag_tbl) = handle.get_table("_tTags") {
        for (k, _) in tag_tbl.keyed() {
            if let Some(mapped) = map_external_tag_key(k) {
                if mapped == PartTag::Draggable {
                    draggable = true;
                }
                if !tags.contains(&mapped) {
                    tags.push(mapped);
                }
            }
        }
    }

    if is_origin {
        for &tag in &tags {
            if !origin_tags.contains(&tag) {
                origin_tags.push(tag);
            }
        }
        // Record non-zero user origin or explicitly tagged/draggable origin handles as pins.
        if pos != Vec2::ZERO || draggable {
            pins.push(RigPin { name: name.to_owned(), position: pos, fixed: false, draggable, tags });
        }
    } else if !tags.is_empty() || pos != Vec2::ZERO {
        pins.push(RigPin { name: name.to_owned(), position: pos, fixed: false, draggable, tags });
    }

    if let Some(children) = handle.get_table("_aChildren") {
        for child in children.positional().filter_map(LuaValue::as_table) {
            collect_handles(child, locations, false, pins, origin_tags);
        }
    }
}

/// Extract clean PSD layer path segments following the `.psd/` portion of a serialized path.
fn extract_layer_path_segments(ppath: &str) -> Vec<String> {
    let lower = ppath.to_ascii_lowercase();
    let Some(idx) = lower.find(".psd") else {
        return Vec::new();
    };
    let rest = &ppath[idx + 4..];
    rest.split('/')
        .filter(|s| !s.is_empty())
        .map(|s| {
            let (clean, _) = strip_independence_prefix(s);
            clean.to_owned()
        })
        .collect()
}

fn find_layer_mut<'a>(root: &'a mut PuppetLayer, segments: &[String]) -> Option<&'a mut PuppetLayer> {
    let mut current = root;
    for seg in segments {
        let next = current.children.iter_mut().find(|c| c.name.eq_ignore_ascii_case(seg))?;
        current = next;
    }
    Some(current)
}

/// Map dotted external semantic tag keys by their canonical suffix into PuppetCraft's `PartTag`.
#[must_use]
pub fn map_external_tag_key(key: &str) -> Option<PartTag> {
    let suffix = key.rsplit('.').next()?;
    match suffix {
        "Head" => Some(PartTag::Head),
        "LeftEyebrow" => Some(PartTag::LeftEyebrow),
        "RightEyebrow" => Some(PartTag::RightEyebrow),
        "LeftEye" => Some(PartTag::LeftEye),
        "RightEye" => Some(PartTag::RightEye),
        "LeftPupilRange" => Some(PartTag::LeftEyeRange),
        "RightPupilRange" => Some(PartTag::RightEyeRange),
        "LeftPupil" => Some(PartTag::LeftPupil),
        "RightPupil" => Some(PartTag::RightPupil),
        "LeftBlink" => Some(PartTag::LeftBlink),
        "RightBlink" => Some(PartTag::RightBlink),
        "Mouth" | "MouthsParent" => Some(PartTag::Mouth),
        "NeutralMouth" => Some(PartTag::NeutralMouth),
        "LeftElbow" => Some(PartTag::LeftElbow),
        "RightElbow" => Some(PartTag::RightElbow),
        "LeftWrist" => Some(PartTag::LeftWrist),
        "RightWrist" => Some(PartTag::RightWrist),
        "LeftKnee" => Some(PartTag::LeftKnee),
        "RightKnee" => Some(PartTag::RightKnee),
        "LeftAnkle" => Some(PartTag::LeftAnkle),
        "RightAnkle" => Some(PartTag::RightAnkle),
        "LeftHeel" => Some(PartTag::LeftHeel),
        "RightHeel" => Some(PartTag::RightHeel),
        "LeftToe" => Some(PartTag::LeftToe),
        "RightToe" => Some(PartTag::RightToe),
        "Draggable" => Some(PartTag::Draggable),
        _ => None,
    }
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}
