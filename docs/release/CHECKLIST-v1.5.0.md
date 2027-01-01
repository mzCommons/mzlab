# Release checklist v1.5.0

Release branch `release/1.5`: the commit of the night run of 1 January 2027 (6ceea5cf9), with #10655, the import of sample tables saved with 1.4 (#10539), the manual (#10374), two agent docs (#10647) and the version.

## Maps
- [x] `python3 tools/indice.py --verify` is green; `graphify-out` updated if present
- [x] every area file of `docs/agenti/` is cited in `docs/agenti/INDICE.md` (gate)

## Guides for agents
- [x] every step of `mzlab-cli flow steps` has its row in `docs/agenti/cli.md` (gate)
- [x] `docs/agenti/for-agents.md` and `llms.txt` (if it exists) cite only existing commands (gate)

## Guides for us
- [x] `AGENTS.md` and `docs/agenti/` describe the current state (#10647)
- [x] `docs/agenti/release.md` mirrors `release.yml`, job by job (#10647)

## Readmes of everything
- [x] every crate has a non-empty `README.md` (gate)
- [x] the root `README.md` and `CITATION.cff` are up to date

## Versions (checked by the gate)
- [x] `python3 tools/versione.py` is green (Cargo.toml, tauri.conf.json, CITATION.cff, `.zenodo.json`)

## Release notes (checked by the gate)
- [x] `CHANGELOG.md` has the section `## [1.5.0]` in English, with no leftover «Unreleased»
- [x] `python3 tools/versione.py --note v1.5.0` prints the notes of `docs/release/NOTES-v1.5.0.md`

## Controls of a medium release (owner, 26 Dec 2026)
- [x] the whole night run 53121856942 of `main` is green, and its commit holds #10278 and #10287
- [x] the four checks red on 31 Dec pass in that run (e2e_flow_button, e2e6, e2e_pannello_vuoto, e2e_misti)
- [x] public TSF runs compared with msconvert: same spectra, masses and intensities
- [x] the results of 1.5.0 compared with 1.4.3 on the release branch: every difference is explained
- [x] `python3 tools/release_left.py --branch release/1.5` has nothing without a decision
