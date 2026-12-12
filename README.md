<h1 align="center">PuppetCraft</h1>

<p align="center">
  <b>Lightweight, real-time 2D character animation studio; an open-source, clean-room puppetry and live performance app built in 100% pure Rust.</b>
</p>

<p align="center">
  A native 2D puppet rigging, live face-tracking, microphone lip-sync, and take-recording editor
  with an <code>egui</code> stage and headless CLI/MCP automation. Built following the ArtCraft
  suite conventions and clean-room standards.
</p>

<p align="center">
  <img alt="Status: early alpha" src="https://img.shields.io/badge/status-early%20alpha-dac604?style=flat-square">
  <img alt="Written in pure Rust" src="https://img.shields.io/badge/pure-Rust-b7410e?style=flat-square&logo=rust&logoColor=white">
  <img alt="License: MIT OR Apache-2.0" src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-555555?style=flat-square">
</p>

## Goals

- **100% Pure Rust & Lightweight**: Native `egui`/`eframe` desktop app with zero JavaScript, Electron, Tauri, or webview overhead and a small, permissively licensed dependency tree.
- **2D Puppet Rigging**: Layered artwork import (PSD/SVG/PNG), part tagging (head, eyes, pupils, blinks, mouth, limbs), pins/handles, mesh deformation, and secondary physics.
- **Live Performance Capture**: Real-time webcam face/pose tracking and microphone audio viseme lip-sync, plus keyboard triggers and draggers.
- **Pure Evaluation & Oracle Rendering**: Pure document evaluation (`puppetcraft-doc`) paired with a CPU oracle renderer (`puppetcraft-render`) for deterministic testing and exports.
- **Automation-First**: Every editing action is a registered engine command accessible via GUI, CLI, and sandboxed MCP (`puppetcraft-cli`).

## Workspace layout

```text
crates/geom     L0  Vec2, Transform2D, Rect, mesh math
crates/rig      L1  Puppet hierarchy, part tags, pins, deformation rig
crates/lipsync  L1  Real-time audio viseme classification and mouth-shape mapping
crates/capture  L1  Face and pose tracking input abstraction
crates/doc      L2  Document model, scenes, takes, triggers, pure timeline evaluation
crates/render   L3  CPU oracle renderer (layered puppet rasterization, RGBA framebuffers)
crates/engine   L4  Session, undo/redo, command registry, VFS access policy, .puppetcraft format
crates/cli      L5  puppetcraft-cli (headless commands, mcp with mandatory read/write roots)
src/            L6  egui/eframe shell: app, menus, stage, rig/record/stream panels, theme
```

## Quick start

```bash
# Configure repository git hooks (blocks accidental commits to main)
git config core.hooksPath scripts/git-hooks

# Run the desktop shell
cargo run

# Run the headless CLI
cargo run -p puppetcraft-cli -- commands

# Run tests and lints
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

## Contributing & Rules

PuppetCraft follows the ArtCraft clean-room, licensing, architecture, and agent contribution standards. See:

- [AGENTS.md](AGENTS.md) — Craft repository rules, workspace layers, and verification checks
- [CONTRIBUTING.md](CONTRIBUTING.md) — Branching, commit conventions, and pull request workflow
- [docs/roadmap.md](docs/roadmap.md) — Feature milestones and status
- [docs/development.md](docs/development.md) — Local build setup and testing

## License

Dual-licensed under either of:

- [MIT License](LICENSE-MIT)
- [Apache License, Version 2.0](LICENSE-APACHE)

at your option. See [NOTICE](NOTICE) and [ATTRIBUTION.md](ATTRIBUTION.md) for third-party attributions.
