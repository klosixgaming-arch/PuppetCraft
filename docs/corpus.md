# Clean-Room Test Corpus Guide

PuppetCraft follows the ArtCraft clean-room standard (`standards/clean-room.md`) for all format importers and test fixtures.

## Rules for Format Importers

1. **Public specifications**: Formats with public specifications (`8BPS` v1 PSD, W3C SVG, WAV, AIFF, PNG) may be implemented directly from their public specs and tested with synthetic in-memory fixtures.
2. **PuppetCraft native format (`.puppetcraft`)**: PuppetCraft's own open JSON project/puppet format is fully specified in this repository and requires no external corpus.
3. **External / proprietary archive formats (e.g. `.puppet`)**: Must **not** be implemented from remembered internal field names or unverified assumptions. Support requires an open-licensed test corpus created under `standards/clean-room.md` §4.3:
   - Created by a human contributor who holds a licence for the authoring tool.
   - Contains only the contributor's own original minimal geometric artwork (zero third-party fonts, stock art, templates, presets, or personal data).
   - Released under an approved open licence (`MIT`, `Apache-2.0`, or `CC0-1.0`) in a dedicated corpus repository (e.g. `PuppetCraft-corpus`).
   - Referenced here via a pinned manifest (`tests/corpus.tsv`: `name`, `url`, `sha256`, `licence`) so tests fetch it on demand rather than committing third-party binaries.

## Planned Manifest Format (`tests/corpus.tsv`)

```tsv
name	url	sha256	licence
```

Once an open corpus is published and linked, importers may implement only the structure evidenced by that corpus, citing each fixture in module documentation.
