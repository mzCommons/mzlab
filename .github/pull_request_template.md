## What changes
<!-- one or two lines: the area touched and why -->

## Before the push
- [ ] Area: I read the area file (docs/agenti/INDICE.md) and touched only what my prompt says
- [ ] Any refresh justified by a verified conflict or required GitHub branch update. No rebase. `python3 tools/pre_pr.py` green
- [ ] Parity: the function exists in the site (`.wasm` + OPFS) and in the app (native + CLI) with a byte-for-byte parity test, or the real technical limit is stated below
- [ ] CLI route for agents: `--json` with stable keys, distinct exit codes, data on stdout and progress on stderr, listed in the agent catalogs
- [ ] English only (code, comments, docs, tests, messages, commit and PR text); user-facing text through `lang/` keys
- [ ] No real data and no forbidden surnames; synthetic data only; no value from `mzlab-dati` in code, tests, commits or this text
- [ ] Generated files regenerated with their tool (never by hand)
- [ ] Risks: this PR does NOT touch Cargo.toml/Cargo.lock, `.github/workflows/` (except `test.yml` and `stat-ci.yml`), `.wasm` files, the CSP, `crates/mzlab-desktop/` — or I listed them below

## Changelog
<!-- Do not edit CHANGELOG.md: this line is enough; a longer text goes in a file, python3 tools/changelog_fragment.py "Fixed: ...".
     One line for users, plain English, no file names, no real data: `Added: ...`, `Changed: ...`, `Fixed: ...`, or `None` for internal work (CI, tests, docs, refactors) -->

## Risks
<!-- empty if none -->

## Linked work
<!-- For tracked work, put one plain line in the body with only the IDs covered here, e.g. Queue IDs: TASK-A, TASK-B -->
<!-- Link each issue on its own line. Use Refs #NUMBER for groups and partial work. Name what remains. Use Closes #NUMBER only for a fully delivered single-task issue targeting main. -->
