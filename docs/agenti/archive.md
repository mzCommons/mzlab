# `flow archive`: one ZIP per run, readable without mzLab (`archive/1`)

A finished `flow run` folder becomes ONE deterministic ZIP to keep with a thesis or a paper. Owner decision of 6 Dec 2026 (long-term readability); CLI only by owner waiver of the parity rule: no site or app counterpart.
Code: `crates/mzlab-cli/src/archive_cmd.rs` (arguments, hashes, writing), `archive_gather.rs` (what goes in), `archive_vendor.rs` (`--vendor`, `.mzML.gz`), `archive_text.rs` (README, manifest, `archive/1`); `crates/mzlab-core/src/mzmlwrite/reindex.rs` (index of a plain mzML).
Tests: `archive_cmd_tests.rs` (same bytes, members, dry run, exit codes), `mzmlwrite/tests_reindex.rs`, `tests/test_flow_archive.py` (Python `zipfile` alone: every manifest hash, every mzML index offset and checksum).

## Command
- `mzlab-cli flow archive RUNDIR --out FILE.zip [--in FILE|FOLDER...] [--vendor] [--dry-run] [--force] [--json]`. `RUNDIR` is the `--out` of `flow run` (`plan.json` and `prov.json` needed). The plan's inputs are found as `flow run` finds them: by name in the `--in` paths, else in the folder that holds `RUNDIR`; each must have the SHA-256 the plan names.
- `--vendor` (off by default) also keeps the original files of every converted input as they are under `inputs/vendor/` (a `.wiff` with its `.wiff.scan`, every file of a `.d` or `.raw` folder), kind `vendor`, the note naming the format and its maker; they are kept even when the conversion fails. Without it, or with no converted input, the archive's bytes are the same as before.
- `--dry-run` lists the members and what is left out; it converts, indexes, exports and hashes nothing, so those `bytes` and every `sha256` are null.
- The archive is written under a temporary name beside it and moved into place when whole; an existing one is `err.pack.exists` (exit 6) unless `--force`. The work folder `.NAME.mzarchive-work` beside it is removed.
- Exit: 0 done; 1 written but an input or table left out (`left_out`); 2 usage; 3 `plan.json` or `prov.json` not JSON; 4 `RUNDIR`, `plan.json` or `prov.json` missing; 6 output; 8 a member's bytes changed between its hash and its copy (`err.pack.growing`). `flow archive` is a verdict command: `archive/1` stays on stdout with exit 1.

## Contents (archive order: `README.txt`, `MANIFEST.sha256`, then by path)
- `inputs/`: an indexed mzML whose index is right is kept as it is (its SHA-256 is the run's).
  A plain mzML, or one whose index is wrong, gets an index (`plain_to_indexed`: the `<mzML>` element byte for byte, offsets, `indexListOffset`, SHA-1 `fileChecksum` as `MzmlWriter::indicizzato` writes them; checked with `mzml_validate::check_written`; if that fails the input is kept as it is and `input.index` is left out).
  An `.mzML.gz` is unzipped (every gzip member) and then kept or given an index like a plain mzML (`inputs/NAME.mzML`, the note starts `unzipped from gzip`).
  A vendor file or folder goes through `file convert` with its defaults (one sample: `inputs/NAME.mzML`, several: `inputs/NAME/SAMPLE.mzML`). Any other input (samples, structures, lists) is kept as it is. The vendor files themselves are stored only with `--vendor`.
- `tables/`: each top-level `*.mzfeat` of the run as the page's CSV (`full`) and mzTab-M (`mztab`), through `flow_export::export_file`, with the plan's `samples` input or, without one, the roles the page proposes from the file names (logged). A table without data files (the ions to look for of `tp.suspects`) has nothing to export: it stays in `run/`, its note says so, and it is not left out.
- `run/`: every top-level file of the run folder as it is; subfolders (the step cache) are `run.folder`, hidden and `.part` files `run.temporary` (not partial).
- `schemas/`: every embedded JSON schema (`mzlab-cli schema --list`).
- `README.txt`: plain English, what each file is and which standard it follows (mzML 1.1, CSV RFC 4180, mzTab-M 2.0, JSON RFC 8259, JSON Schema 2020-12, ZIP, SHA-256), how to check the hashes (`sha256sum -c`, `shasum -a 256 -c`, PowerShell `Get-FileHash`), what was left out, and the citation of mzLab.
- `MANIFEST.sha256`: `HASH  PATH` per member except itself, in archive order.
- The ZIP is the `pack` stream (`mzlab_core::pack`, one part): stored entries, fixed DOS date, ZIP64 when needed. Same run folder and inputs: same bytes.

## `archive/1`
`schema`, `dry_run`, `archive` (file name, never a path of the machine), `bytes`, `sha256`, `files` [`path`, `kind` (`text|input|table|run|schema|vendor`), `bytes`, `sha256`, `from`, `note`], `left_out` [`path`, `reason`, `detail`]; reasons `input.missing|twice|sha256|unreadable|convert|index`, `table.export`, `run.folder|temporary`. Schema `docs/schemi/archive-1.json`.
