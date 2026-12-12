# PuppetCraft Roadmap

This roadmap is a living guideline for milestones and architecture, not a fixed schedule.

## M0 — Foundation (Current)
- [x] Pure-Rust layered workspace (`geom`, `rig`, `lipsync`, `capture`, `doc`, `render`, `engine`, `cli`, `egui` shell)
- [x] Architecture layer tests (`src/architecture_tests.rs`), `unsafe_code = "forbid"`, `deny.toml`, git hooks, and CI
- [ ] Basic `.puppetcraft` project save/load through `AccessPolicy`

## M1 — Puppet Rigging & Artwork Import
- [ ] Layered PNG/SVG/PSD puppet import
- [ ] Part tagging UI (Head, Eyes, Pupils, Blinks, Eyebrows, Mouth visemes, Limbs)
- [ ] Pins, handles, stick constraints, and 2D triangle mesh deformation
- [ ] CPU oracle layered puppet renderer (`puppetcraft-render`)

## M2 — Live Lip-Sync & Face Tracking
- [ ] Live microphone input + viseme classifier (`puppetcraft-lipsync`)
- [ ] Webcam face landmark & blink/head-pose capture driver (`puppetcraft-capture`)
- [ ] Keyboard triggers, swap sets, and mouse/touch limb draggers

## M3 — Recording, Timeline & Streaming
- [ ] Multi-track take recording and blending (`puppetcraft-doc`)
- [ ] Secondary motion physics (dangle, breathing, squash/stretch)
- [ ] Virtual camera / OBS output and transparent video export
- [ ] Full MCP server implementation in `puppetcraft-cli`
