# Development Guide

## Prerequisites

- Rust toolchain (`rust-version = "1.85"`, edition 2024)
- Optional: `cargo-deny` (`cargo install cargo-deny --locked`) for dependency licence and source checks
- On Linux desktop builds (`egui`/`eframe`): `libxkbcommon-dev`, `libwayland-dev`, `libx11-dev`, `libgl1-mesa-dev`

## Git hooks

Configure the repository hooks so `main` stays protected and changes land via pull requests:

```bash
git config core.hooksPath scripts/git-hooks
```

## Common commands

```bash
# Format check
cargo fmt --check

# Run all unit and architecture tests
cargo test --workspace

# Run Clippy with warnings denied
cargo clippy --workspace --all-targets -- -D warnings

# Run dependency licence/ban/source policy checks
cargo deny check licenses bans sources

# Launch the GUI shell
cargo run

# Run the headless CLI
cargo run -p puppetcraft-cli -- commands
```

## Build footprint

`Cargo.toml` sets `incremental = false` and `debug = "line-tables-only"` in `[profile.dev]` to keep `target/` small and rebuilds fast across the workspace.
