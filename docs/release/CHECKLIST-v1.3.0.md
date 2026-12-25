# Release checklist v1.3.0

Copy to `CHECKLIST-v1.3.0.md` (same folder), tick every box with `[x]`: `tools/gate_release.py` refuses the tag while one is still open.

## Maps
- [x] `python3 tools/indice.py --verify` is green; `graphify-out` updated if present
- [x] every area file of `docs/agenti/` is cited in §5 of `CLAUDE.md`  (CLAUDE.md is now only `@AGENTS.md`; checked instead by `gate_release.py`: every area file has its row in INDICE.md)

## Guides for agents
- [x] every step of `mzlab-cli flow steps` has its row in `docs/agenti/cli.md`
- [x] `docs/agenti/for-agents.md` and `llms.txt` (if it exists) cite only existing commands

## Guides for us
- [x] `CLAUDE.md` and `docs/agenti/` describe the current state (no «now…», «it used to be…»)  (checked only `docs/agenti/release.md`, by search for those words; other area files not read again)
- [x] `docs/agenti/release.md` mirrors `release.yml`  (every job of release.yml is named in release.md, `packaging` added; steps not compared line by line)

## Readmes of everything
- [x] every crate has a non-empty `README.md`  (written for `mzlab-dad-wasm`, `mzlab-mobility-wasm`, `mzlab-parquet` and `mzlab-rawsynth`)
- [x] the root `README.md` and `CITATION.cff` are up to date  (CITATION.cff has 1.3.0 and the date; README names no old version)

## Versions (checked by the gate)
- [x] `python3 tools/versione.py` is green (Cargo.toml, tauri.conf.json, CITATION.cff, `.zenodo.json`)

## Release notes (checked by the gate)
- [x] `CHANGELOG.md` has the section `## [1.3.0]` in English, with no leftover «Unreleased»
- [x] `python3 tools/versione.py --note v1.3.0` prints the notes (many PRs: write the short text for users in `docs/release/NOTES-v<X.Y.Z>.md`)
