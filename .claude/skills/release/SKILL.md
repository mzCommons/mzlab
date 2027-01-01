---
name: release
description: How to prepare an mzLab release up to the draft, consistent with docs/agenti/release.md. The coordinator publishes it; a worker chat never does.
---
# Release preparation

Most versions go out by themselves (`docs/agenti/release.md`, 3d): this page is for a large one, or for a start by hand. A red one waits in an issue with the label `release-blocker`: find the cause, correct it on `main`, close the issue.

Read `docs/agenti/release.md` first; it is the source of truth. If this skill and that file differ, follow the file and say so.

1. Only for an X.Y.0 with more than 20 `Added` lines: copy `docs/release/CHECKLIST-TEMPLATE.md` to `CHECKLIST-<version>.md` in the same folder and tick each box only after checking it. A patch or a small minor needs no checklist file; the gate logs `skipped`.
2. Run `python3 tools/changelog_prs.py --dry-run`, then without `--dry-run`: it moves the "Unreleased" entries, the files of `docs/release/changelog.d` (removed) and the `## Changelog` lines of the merged PRs into `## [X.Y.Z] - YYYY-MM-DD`, and proposes the version; fix the `missing` PRs by hand (English; Added / Changed / Fixed; the page of the release links it and shows only the entries marked `**Check again:**` or `**Known problem:**`). Preview: `python3 tools/versione.py --note vX.Y.Z`.
3. Set the same `X.Y.Z` in `Cargo.toml`, `crates/mzlab-desktop/tauri.conf.json` and `CITATION.cff`; check with `python3 tools/versione.py` (and `--tag vX.Y.Z`). Version change touches the golden data: regenerate with `MZLAB_UPDATE_GOLDEN=1 python3 tools/verifica.py --only <test>`.
4. `python3 tools/gate_release.py` must print OK (cli.md rows, INDICE citations, crate READMEs, code map, versions agree, CHANGELOG section; for X.Y.0 also the checklist all ticked).
5. DOI and `date-released` in `CITATION.cff` and `.zenodo.json` per `docs/zenodo.md`; the DOI line in `crates/mzlab-core/src/cite.rs` goes together.
6. Merge the release PR through the Coordinator (`coordinator` skill). Then a dry run: `.github/workflows/release.yml` via `workflow_dispatch` on `main` with the version left empty builds everything and publishes nothing.
7. Real start: `workflow_dispatch` with the version typed twice (`versione` and `conferma`), or a `vX.Y.Z` tag. The result is a **draft** release.
8. A worker chat never publishes: it stops at the draft. The Coordinator publishes by merging a PR with `docs/release/RELEASE` = `X.Y.Z publish` (`release-start.yml`), or presses Publish itself. The coordinator checks the draft and publishes it (owner's standing authorisation, 8 Dec 2026, no click needed from the owner), then does the Zenodo and Software Heritage steps (`docs/agenti/release.md`).
