# Layered Artwork & `.puppet` Archive Import Specification

This document describes PuppetCraft's clean-room importer architecture in `puppetcraft-rig::import` and its `puppet.import` engine command in `puppetcraft-engine`.

## Supported Input Formats

`puppetcraft_rig::import::import_bytes` auto-detects input format by magic bytes:

| Format | Magic Bytes | Importer |
|---|---|---|
| Layered PSD (v1) | `8BPS` | `import::psd::parse_psd_puppet` |
| ZIP-packaged `.puppet` archive | `PK\x03\x04` | `import::puppet_archive::parse_puppet_archive` |
| PNG raster image | `\x89PNG\r\n\x1a\n` | `import::image_import::parse_image_puppet` |
| JPEG raster image | `\xFF\xD8\xFF` | `import::image_import::parse_image_puppet` |
| WAV audio (`RIFF`/`WAVE`) | `RIFF....WAVE` | `puppetcraft_lipsync::audio::import_audio_bytes` |
| AIFF audio (`FORM`/`AIFF`) | `FORM....AIFF` | `puppetcraft_lipsync::audio::import_audio_bytes` |

## PSD Layer Auto-Rigging (`import::psd`)

1. **Header & Canvas**: Reads `8BPS` v1 width and height into `Puppet.canvas_size`.
2. **Layer Hierarchy**: Reads layer records in reverse (PSD stores bottom-to-top) and reconstructs nested `PuppetLayer` groups using `lsct`/`lsdk` section divider tags (`1`/`2` = group open, `3` = bounding divider). Supports both Pascal names and UTF-16 `luni` Unicode names.
3. **Layer Properties**: Extracts visibility (`flags & 0x02 == 0`), normalized opacity (`opacity / 255.0`), and bounding box (`Rect` in document pixel coordinates).
4. **Independence Prefix**: Strips leading `+` from layer names and sets `PuppetLayer.independent = true` so the layer warps independently from its parent.
5. **Auto-Tagging**: Infers `PartTag`s from clean layer names (e.g., `Head`, `Left/Right Eye`, `Left/Right Eye Range`, `Left/Right Pupil`, `Left/Right Blink`, `Left/Right Eyebrow`, `Mouth`, `Neutral Mouth`, `Body`/`Torso`, `Left/Right Arm`, `Left/Right Leg`).

## `.puppet` Archive Schema (`import::puppet_archive`)

A `.puppet` file is a standard ZIP archive (Store or Deflate) containing:

- **Embedded artwork (`*.psd`)**: Parsed first to establish the base layer tree, bounds, and canvas size.
- **Archive descriptor (`_archive_info`)**: Optional Lua-style key-value table providing the root puppet path (`rootPuppetPPath`) for display naming.
- **Project rigging log (`projectdata.rope`)**: Optional append-only binary log delimited by `Rope10LM` headers containing gzip-compressed (`0x1f 0x8b 0x08`) Lua-style `Puppet{...}` tables.

### Handle, Tag, Trigger & Mesh Mapping

Each `Puppet{...}` record targets a layer via `_originatingSkinPPath0.p` (path segments after `.psd/`):

- **Handles & Locations**: `_origin` holds a recursive `Handle` tree (`_sName`, `_locationTag.name_`, `_tTags`, `_aChildren`). Location names resolve to 2D local coordinates in `_tTaggedLocations` and map to `RigPin` entries (`name`, `position`, `draggable`, `tags`).
- **Semantic Tags**: Dotted tag keys on handles and bindings are mapped by canonical suffix (e.g. `Head`, `LeftPupil`, `LeftElbow`, `Draggable`) onto PuppetCraft's `PartTag` enum.
- **Bindings**: `_idaBindings._aIDArray` entries apply per-layer visibility (`_active`), opacity (`_opacity`), independence (`_warpWithParent == false`), and explicit tags onto matching PSD layers.
- **Mesh Options**: Root `_tOptions` maps `warpWith` (`contour` / `auto`), `expansion`, `causewayWidth`, and `minTriangleAreaHint` into `Puppet.mesh_options`.
- **Swap Sets & Triggers**: Root `_oTriggerCollection._idaTriggerGroups` maps trigger groups and latches into `Puppet.swap_sets` (`SwapSet` / `TriggerDef`).

## Engine Integration

The `puppet.import` command in `puppetcraft-engine`:
- Enforces `AccessPolicy::check_read` before reading from disk.
- Pushes an undo snapshot before appending the imported `Puppet` to the active scene.
- Returns structured JSON metadata (`puppet_id`, `name`, `canvas_width`, `canvas_height`, `layer_count`, `pin_count`, `swap_set_count`, `warnings`) for GUI, CLI, and MCP callers.
