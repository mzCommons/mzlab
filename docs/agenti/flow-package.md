# Flow package (`flowpkg/1`) and the CSV of the attribution table

A Flow result saved as one file and opened again with nothing lost (FLOW-EXCHANGE, #6268; plan: P7 of the Flow button). Code: `crates/mzlab-ops/src/flowpkg.rs` (package), `flowpkg/long.rs` (CSV/TSV). The attribution table itself is `attrib/1` (#6264); this code reads its text only.
`flow archive` (`archive.md`) is another thing: a ZIP for people without mzLab, with the raw data inside. A package is small, has no raw data and opens in mzLab.

## The package
- A stored ZIP: `manifest.json`, then the members by path. Same members, same bytes, in any order given.

| Role | Path | Checked |
|---|---|---|
| `plan` (needed) | `plan.json` | `mzflow/2`; its SHA-256 is the `plan_sha256` of the record |
| `prov` (needed) | `prov.json` | `prov/1`: parameters, versions, fingerprints |
| `table` (one or more) | `tables/NAME.mzfeat` | kept byte for byte |
| `attrib` | `attrib/NAME.json` | `attrib/1` of the table with the same stem: key map, evidence, decisions; every decision has its row |
| `samples`, `report` | `samples.json`, `report.json` | `samples/1`, `run-report/2` |
| `tp`, `output` | `tp/NAME`, `outputs/NAME` | kept, not read |

- The manifest lists path, role, size and SHA-256 of each member, and the `inputs` of the run (the `file:` entities of `prov/1`: name, size, SHA-256, `scan`).
- Raw files are never inside. `info` takes the SHA-256 of the files at hand and answers `flowpkg-info/1`: `linked` for each input and `traces` `all`, `some` or `none`. Without the raw files everything else opens; only the traces need them. A renamed raw file is still linked, a changed one is not.
- The checks are the same when writing and reading. A member that is missing, changed or not listed refuses the package. A later format is `error.newerFormat`.
- Limit: the whole package is in memory, 2 GB at most (`zip::zip_stored`).

## The CSV or TSV
UTF-8, decimal point, unit in the column name (`rt_min`, `area_counts_s`). An empty cell is a file with no peak; `0` is a measured zero. Every text passes `csv_safe` (a leading `'` before `=`, `+`, `-`, `@`), so a spreadsheet runs no name as a formula.
- `areas`: one row per table row, one area column per file (two files with one name get their `file_uid` in the header).
- `cells`: one line per row and file, with the state word. `candidates`: the name shown (rank 1), then its alternatives. `decisions`: one line per decision.
- `fbmn`: `row ID`, `FEATURE_ID`, `SCANS` (the same integer, as the FBMN bundle writes it) and `row_uid`.

## Route
`flowpkg::route(op, params, body)`: `write` (members packed as `zip::unpack` reads them, named by path), `read` (back to packed members), `info` (`{"have":[sha256]}`), `long` (`{"kind":...,"tab":bool}`, body = `attrib/1`). Site: lazy `.wasm` `flowpkg`, worker op `flow_package`. App: `flow/package`.
Errors: `err.pack.flowRead|flowHash|flowMissing|flowMember|flowPlan|flowDecision|flowKind`, `err.pack.path|duplicate` (CLI exit 3).
Tests: `flowpkg/tests.rs`, `tests/test_flow_package_wasm.py` (`.wasm` = native, Python `zipfile` and `csv` read it back), `crates/mzlab-desktop/tests/flow_package.rs` (app = engine).

## Not done yet (#6268)
- The row in `parity.md` and the module in the shared build of `tools/ci_prebuilt.py` (both files are reserved by other tasks; the test builds the module by itself).
- The CLI commands (the compact catalog has 27 B of room until #6315), so no MCP tool yet.
- The Save and Open buttons of the Flow page (FLOW-BUTTON, #6269).
