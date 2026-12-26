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
- [x] every crate has a non-empty `README.md`  (checked by the gate; written for `mzlab-bridge`)
- [x] the root `README.md` and `CITATION.cff` are up to date  (CITATION.cff has 1.3.0 and the date; README names no old version)

## Versions (checked by the gate)
- [x] `python3 tools/versione.py` is green (Cargo.toml, tauri.conf.json, CITATION.cff, `.zenodo.json`)

## Release notes (checked by the gate)
- [x] `CHANGELOG.md` has the section `## [1.3.0]` in English, with no leftover «Unreleased»
- [x] `python3 tools/versione.py --note v1.3.0` prints the notes (read again on 25 Dec; many PRs: write the short text for users in `docs/release/NOTES-v<X.Y.Z>.md`)

## Runs before the release (26 Dec 2026)
Branch `release/1.3`. No test was skipped and no threshold was changed.

First candidate, be3e7c2741:
- `notte.yml` 51915209984: 33 of 33 jobs green. `desktop.yml` 51915212067 and the dry run of `release.yml` 51918296865: green.
- `notte.yml` 51918294830, first attempt: 3 jobs red, 4 browser tests.
  - `e2e18` and `e2e19` on Firefox: the browser writes a note on a bounce tracker and the tests took it for an error of the page (#8587).
  - `e2e_calcolatori_garbage`: it read the page while a background task still changed it (#8622).
  - `e2e_flow_insilico`: it cut the network while a request was still open (#8622, #8657). Cause reproduced and found by exclusion. The address of the request is not in the GitHub log. The coordinator accepted this as an exception.
- Same run, the red jobs started once more: 1 job red, 2 other browser tests, both corrected in #8644.
  - `e2e28`: it measured the width of the page before the page had followed the new window size.
  - `e2e_flow_web`: it removed a table that the page still held open.

Second candidate, ac13301da4, not published (six corrections picked from `main`: #8590, #8622, #8587, #8634, #8644, #8645):
- `notte.yml` 51939927695: 33 of 33 green at the first attempt.
- `notte.yml` 51939925553: 32 of 33 green, then 33 of 33. The job `pytest (macos-latest, 3.11, 3/4)` (160593171257) had 34 failed, 19 errors and 2245 passed. Its log has «Input/output error (os error 5)» 54 times, «disk I/O error» of SQLite, .wasm files that could not be read and programs that could not be executed. «No space left» never appears. Cause not reproduced. The coordinator accepted one new start as an exception: green (160622642017). The same job was green at the first attempt in 51939927695.
- `desktop.yml` 51939929783: green after one new start of `build (Windows ARM64)` (160588660672). GitHub lost the machine during «App self-update» and kept no log. Cause not known. Four files of the page that are also in the app had changed since be3e7c2741: `qqq-db.js`, `liste.js`, `lettori-modulo.js`, `tavola-periodica.js`. The new start ran the same step with the same files: green in 9 minutes (160640793819).
- Dry run of `release.yml` 51939950996: green. It does not run «App self-update» on Windows ARM64.
- `release.yml` 51966089165: cancelled before its publishing step. No tag, installer or page of 1.3.0 was public. Reason: the site gave wrong masses, with no warning, for `.wiff` files of SCIEX QSTAR instruments of about 2003-2006 (#8685).

Published commit, dc6fa7e2c7 (picked from `main`: #8686 for the QSTAR masses, #8662 and #8664 for two browser tests, then the notes):
- The coordinator asked for one full `notte.yml` and one `desktop.yml`, not two, because the program changes only in the reader of old SCIEX TOF files.
- `.wiff` files converted to mzML by the program before and after #8686: 104 converted by both, 103 with the same bytes. The other one is an old QSTAR run, which had to change. Nine more files are refused by both versions in the same way.
- `notte.yml` 51977351127: 33 of 33 green at the first attempt.
- `desktop.yml` 51977353335: green at the first attempt on every system.
- `release.yml` 51988498653: green at the first attempt, published on 26 Dec 2026 at 19:25 UTC. The 40 files of the release were downloaded again: size and SHA-256 are right.
- Known problem left in the notes: QSTAR runs of 2003 that are read as MRM (#8687).
