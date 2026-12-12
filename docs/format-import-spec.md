# Layered Artwork Import Specification

This document describes PuppetCraft's clean-room importer architecture in `puppetcraft-rig::import` and its `puppet.import` engine command in `puppetcraft-engine`.

## Supported Input Formats

`puppetcraft_rig::import::import_bytes` only parses formats backed by public specifications or PuppetCraft's own open `.puppetcraft` format:

| Format | Magic Bytes | Importer | Reference |
| --- | --- | --- | --- |
| Layered PSD (v1) | `8BPS` | `import::psd::parse_psd_puppet` | Public PSD File Format Specification (`8BPS` v1) |

## PSD Layer Auto-Rigging (`import::psd`)

1. **Header & Canvas**: Reads `8BPS` v1 width and height into `Puppet.canvas_size`.
2. **Layer Hierarchy**: Reads layer records in reverse (PSD stores bottom-to-top) and reconstructs nested `PuppetLayer` groups using `lsct`/`lsdk` section divider tags (`1`/`2` = group open, `3` = bounding divider). Supports both Pascal names and UTF-16 `luni` Unicode names.
3. **Layer Properties**: Extracts visibility (`flags & 0x02 == 0`), normalized opacity (`opacity / 255.0`), and bounding box (`Rect` in document pixel coordinates).
4. **Independence Prefix**: Strips leading `+` from layer names and sets `PuppetLayer.independent = true` so the layer warps independently from its parent.
5. **Auto-Tagging**: Infers `PartTag`s from clean layer names (e.g., `Head`, `Left/Right Eye`, `Left/Right Eye Range`, `Left/Right Pupil`, `Left/Right Blink`, `Left/Right Eyebrow`, `Mouth`, `Neutral Mouth`, `Body`/`Torso`, `Left/Right Arm`, `Left/Right Leg`).

## Engine Integration

The `puppet.import` command in `puppetcraft-engine`:
- Enforces `AccessPolicy::check_read` before reading from disk.
- Pushes an undo snapshot before appending the imported `Puppet` to the active scene.
- Returns structured JSON metadata (`puppet_id`, `name`, `canvas_width`, `canvas_height`, `layer_count`, `pin_count`, `swap_set_count`, `warnings`) for GUI, CLI, and MCP callers.
