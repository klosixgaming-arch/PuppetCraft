# Contributing to PuppetCraft

PuppetCraft follows the ArtCraft clean-room, architecture, and code quality standards documented in [AGENTS.md](AGENTS.md).

## Workflow

1. Enable the repository git hooks so `main` stays protected:
   ```bash
   git config core.hooksPath scripts/git-hooks
   ```
2. Create a topic branch using a standard prefix: `feat/<name>`, `fix/<name>`, `docs/<name>`, or `chore/<name>`.
3. Keep each pull request focused on a single issue or feature.
4. Use Conventional Commits for commit subjects and PR titles (for example, `feat(rig): add mesh pin deformation`).
5. Run the local quality gates before opening a PR:
   ```bash
   cargo fmt --check
   cargo test --workspace
   cargo clippy --workspace --all-targets -- -D warnings
   cargo deny check licenses bans sources
   ```

## Core rules

- **100% Rust**: No handwritten JavaScript, TypeScript, Electron, Tauri, or webview wrappers.
- **No `unsafe`**: `unsafe_code = "forbid"` applies across the entire workspace.
- **Permissive licences only**: Dependencies must comply with `deny.toml` (`MIT`, `Apache-2.0`, `BSD-*`, `ISC`, `Zlib`, etc.).
- **Clean-room**: Never copy proprietary code, assets, or wording, and do not read GPL/LGPL/AGPL sources.
- **Layered architecture**: Keep `src/architecture_tests.rs` passing; lower crates must never depend on higher layers or UI crates.
