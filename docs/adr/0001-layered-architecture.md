# ADR 0001: Layered Pure-Rust Workspace Architecture

## Status

Accepted

## Context

PuppetCraft is a lightweight, 100% pure-Rust real-time 2D character animation studio modelled after the ArtCraft suite conventions. To keep compile times fast, prevent UI coupling in core logic, and allow headless CLI/MCP automation to drive every feature, the codebase needs strict dependency boundaries.

## Decision

The repository is organized as a Cargo workspace with strictly increasing layers:

- **L0 (`puppetcraft-geom`)**: 2D vectors, transforms, rectangles, and mesh math.
- **L1 (`puppetcraft-rig`, `puppetcraft-lipsync`, `puppetcraft-capture`)**: Puppet rigging data, audio viseme classification, and face/pose capture traits.
- **L2 (`puppetcraft-doc`)**: Project/scene model and pure frame evaluation.
- **L3 (`puppetcraft-render`)**: Deterministic CPU oracle renderer.
- **L4 (`puppetcraft-engine`)**: Session, undo/redo, registered commands, and filesystem access policy.
- **L5 (`puppetcraft-cli`)**: Headless CLI and MCP entry point.
- **L6 (`src/`)**: Native `egui`/`eframe` desktop shell.

`src/architecture_tests.rs` enforces that every crate depends only on strictly lower layers and that no crate below `src/` depends on `egui`, `eframe`, or `winit`. `unsafe_code = "forbid"` is enforced workspace-wide.
