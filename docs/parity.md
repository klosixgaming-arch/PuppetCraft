# Headless-Reach Parity Matrix

Every user-facing operation in PuppetCraft is backed by a deterministic `puppetcraft_engine::Session` command so the CLI, MCP server, and desktop UI share one source of truth.

| Area | UI Action / Control | Engine Command ID | CLI / MCP | Status |
|---|---|---|---|---|
| Project | New Project | `doc.new` | Yes | Parity |
| Project | Open Project | `doc.open` | Yes | Parity |
| Project | Save Project | `doc.save` | Yes | Parity |
| Project | Rename Project | `doc.set_title` | Yes | Parity |
| Project | Crash-Recovery Autosave | `autosave.write` / `autosave.recover` / `autosave.discard` | Yes | Parity |
| Project | Recent Projects | `recent.list` / `recent.record` / `recent.clear` | Yes | Parity |
| Edit | Undo / Redo | `edit.undo` / `edit.redo` | Yes | Parity |
| Puppet | Import PSD / SVG | `puppet.import` | Yes | Parity |
| Puppet | Validate Rig Diagnostics | `puppet.validate` | Yes | Parity |
| Scene | New Scene / Add Puppet | `scene.new` / `scene.add_puppet` | Yes | Parity |
| Scene | Take Snapshot (PNG) | `scene.snapshot` | Yes | Parity |
| Scene | Export PNG Sequence | `scene.export_sequence` | Yes | Parity |
| Timeline | Playhead / Work Area / Markers | `timeline.seek` / `timeline.work_area` / `timeline.marker` | Yes | Parity |
| Timeline | Record / Mute / Split Take | `timeline.record` / `timeline.mute` / `timeline.split` | Yes | Parity |
| Lip Sync | Compute from Audio (WAV/AIFF) | `lipsync.compute` | Yes | Parity |
| Lip Sync | Compute from Transcript (SRT/VTT) | `lipsync.from_transcript` | Yes | Parity |
| Triggers | Fire Trigger / Swap Set | `trigger.fire` | Yes | Parity |
| UI | Command Palette (`Ctrl+Shift+P`) | Enumerates `Session::commands()` | Desktop | Parity |
| UI | Theme Presets & `--lang pseudo` | `ThemeFile` + `Catalog` | Desktop | Parity |
| UI | Headless Stage Screenshot | `--screenshot <path>` -> `scene.snapshot` | CLI / Desktop | Parity |
