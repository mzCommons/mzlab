# Release checklist v1.5.0

Draft, kept off `main` until the release is decided: with every box ticked on `main` the automatic release can publish by itself. Open boxes are checked on the release commit.

## Maps
- [x] `python3 tools/indice.py --verify` is green; `graphify-out` updated if present
- [x] every area file of `docs/agenti/` is cited in §5 of `CLAUDE.md`

## Guides for agents
- [x] every step of `mzlab-cli flow steps` has its row in `docs/agenti/cli.md`
- [x] `docs/agenti/for-agents.md` and `llms.txt` (if it exists) cite only existing commands

## Guides for us
- [ ] `CLAUDE.md` and `docs/agenti/` describe the current state (no «now…», «it used to be…»)
- [ ] `docs/agenti/release.md` mirrors `release.yml`

## Readmes of everything
- [x] every crate has a non-empty `README.md`
- [ ] the root `README.md` and `CITATION.cff` are up to date

## Versions (checked by the gate)
- [x] `python3 tools/versione.py` is green (Cargo.toml, tauri.conf.json, CITATION.cff, `.zenodo.json`)

## Release notes (checked by the gate)
- [ ] `CHANGELOG.md` has the section `## [X.Y.Z]` in English, with no leftover «Unreleased»
- [ ] `python3 tools/versione.py --note vX.Y.Z` prints the notes (many PRs: write the short text for users in `docs/release/NOTES-v<X.Y.Z>.md`)

## Controls of a medium release (owner, 26 Dec 2026)
- [ ] a whole night run of `main` is green, and its commit holds #10278 and the Flow column-name fix
- [ ] the four checks red on 31 Dec pass on that commit (e2e_flow_button, e2e6, e2e_pannello_vuoto, e2e_misti)
- [ ] public TSF run compared with msconvert, and the Bruker reader tests, on the release branch
- [ ] `python3 tools/release_left.py --branch release/1.5` has nothing without a decision
