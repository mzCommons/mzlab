# Flow package (`flowpkg/1`) and the CSV of the attribution table

A Flow result saved as one file and opened again with nothing lost (FLOW-EXCHANGE, #6268; plan: P7 of the Flow button). Code: `crates/mzlab-ops/src/flowpkg.rs` (package), `flowpkg/long.rs` (CSV/TSV). The attribution table itself is `attrib/1` (#6264); this code reads its text only.
`flow archive` (`archive.md`) is another thing: a ZIP for people without mzLab, with the raw data inside. A package is small, has no raw data and opens in mzLab.

## The package
- A ZIP: `manifest.json`, then the members by path. Same members, same bytes, in any order given.
- Members are deflated (level 6, `zip::zip_deflated`, `miniz_oxide`: same bytes on every build) unless that makes them no smaller. The reader also opens the stored packages of mzLab up to 1.4. An entry gives no more bytes than it declares, and all of them together no more than 2 GB (#9376). mzLab up to 1.4.2 cannot open a deflated package (`err.pack.flowRead`).

| Role | Path | Checked |
|---|---|---|
| `plan` (needed) | `plan.json` | `mzflow/2`; its SHA-256 is the `plan_sha256` of the record |
| `prov` (needed) | `prov.json` | `prov/1`: parameters, versions, fingerprints |
| `table` (one or more) | `tables/NAME.mzfeat` | kept byte for byte |
| `attrib` | `attrib/NAME.json` | `attrib/1` of the table with the same stem: key map, evidence, decisions; every decision has its row |
| `tags` | `tags/NAME.json` | `tags/1`: the user's tags on the rows of the table with the same stem |
| `hits` | `hits/NAME.json` | `candidates/1`: the results of SIRIUS and GNPS2 for the table with the same stem (`table attrib --return`) |
| `samples`, `report` | `samples.json`, `report.json` | `samples/1`, `run-report/2` |
| `tp`, `output` | `tp/NAME`, `outputs/NAME` | kept, not read. The molecule of a search for products (the `structure` input of the record) is `outputs/parent.json`: the page takes its name from there |

- The manifest lists path, role, size and SHA-256 of each member, and the `inputs` of the run (the `file:` entities of `prov/1`: name, size, SHA-256, `scan`).
- Raw files are never inside. `info` takes the SHA-256 of the files at hand and answers `flowpkg-info/1`: `linked` for each input and `traces` `all`, `some` or `none`. Without the raw files everything else opens; only the traces need them. A renamed raw file is still linked, a changed one is not.
- The checks are the same when writing and reading. A member that is missing, changed or not listed refuses the package. A later format is `error.newerFormat`.
- Limit: the whole package is in memory, 2 GB of members at most.

## The CSV or TSV
UTF-8, decimal point, unit in the column name (`rt_min`, `area_counts_s`). An empty cell is a file with no peak; `0` is a measured zero. Every text passes `csv_safe` (a leading `'` before `=`, `+`, `-`, `@`), so a spreadsheet runs no name as a formula.
- `areas`: one row per table row, one area column per file (two files with one name get their `file_uid` in the header).
- `cells`: one line per row and file, with the state word. `candidates`: the name shown (rank 1), then its alternatives. `decisions`: one line per decision.
- `fbmn`: `row ID`, `FEATURE_ID`, `SCANS` (the same integer, as the FBMN bundle writes it) and `row_uid`.

## Commands
`crates/mzlab-cli/src/flow_package_cmd.rs`, `table_long_cmd.rs`; MCP has them from the catalog.
- `flow save RUNDIR --out FILE.flowpkg [--samples F] [--dry-run] [--force] [--json]`: takes what `prov.json` names in the run folder, never a scan file, an index or the peaks of one file. A file whose SHA-256 is not the one of the record is `err.pack.flowChanged` (exit 3).
- It builds the `attrib/1` of the final table (`final_table` of the plan, else the last `.mzfeat` made, the one with the products when a molecule was given) and of every table that has `TABLE.attrib.json` (decisions, from `table attrib`) or `TABLE.identities.json` (the list of `--identities`) beside it. `TABLE.tags.json` (from `table tag`) and `TABLE.hits.json` (from `table attrib --return`) go in with their table. A decision made on another evidence of its row stays out, with a note.
- `flow open FILE [--out DIR] [--in PATH...] [--force] [--json]`: checks the package and answers `flowpkg-info/1`; `--in` links the raw files by SHA-256. `--out` writes a run folder: the attribution comes back as its decisions and its identities, the tags as `TABLE.tags.json`, the results of other programs as `TABLE.hits.json`, so `table attrib`, `flow tables` and `flow report` work there, and `flow save` gives the same bytes again.
- `table long FILE --kind K [--table NAME] [--tsv] [--out PATH]`: the CSV of an `attrib/1` or of a package.
- One rule for which files go in and what comes back: `flowpkg/folder.rs` (`gather`, `save`, `unfold`). The caller only reads the files and builds the attribution (`Build`). The attribution of the final table also gets the names of the run (its one `annot/1` output); it is made without them when that sets fewer decisions aside.
- `flowpkg-info/1` says what to open first: `shown` (the attribution of the final table) and `problem` (the first step that failed).

## A table of another program
`crates/mzlab-feat/src/import/flow.rs` (run folder), `import/loss.rs` (loss report); the readers are the ones of `import::build`. #6275.
- `flow import FILE... --out FILE.flowpkg [--polarity P] [--dry-run] [--force] [--json]`: an mzMine full table, an FBMN quant table, an MS-DIAL alignment or an mzTab-M 2 file, with its MGF, annotations, IIN edges and GNPS2 files, told by their columns. The files in any order give the same bytes.
- The result is a run folder: a plan with no step, a record with one activity `table.import@1`, `import.mzfeat`, `samples.json`, `import.identities.json` and `import.json`; `flowpkg` packs it like any other.
- Row ids follow the order of every table (m/z, RT). `import.json` (`flow-import/1`) has the external id of each row (`rows`) and all that the reader took (`table`): MS2, scores, structures, edges, groups.
- Nothing is made up: height, width and apex time stay empty, a name has no level, an analogue is never the name. mzMine states give detected or filled; MS-DIAL and FBMN do not say it, so an area is `detected` and the report says so (`cell_state`). MS-DIAL gives the roles, the class and the injection order.
- **mzTab-M 2** (`import/mztab.rs`; other versions are refused), the subset read: a feature per `SMF` row (id, m/z, RT, `abundance_assay`, adduct, `opt_assay[n]_cell_state` of mzLab); a file with no `SMF` is refused. Names: the ones of the `SML` first (each item of a `|` list), then the ones only its `SME` rows have, by rank, with score, ppm and `spectra_ref`. `MTD`: run (the sample name), assay, polarity, study variable (the group, when there is more than one), unit. A unit that is not an area is said (`unit`), the other metadata are counted (`metadata`).
- A name MS-DIAL gives without an MS2 (`w/o MS2`, `Low score`) is not taken (`no_ms2_names`).
- Checked on the 17 examples of version 2 in the repository of the format: every m/z, RT and abundance equal to a reader written apart.
- `loss` is shown before saving (`--dry-run`, `report` of the route). Each item: `code` (stable), `count`, `kept` (true = in `import.json`, no column for it in the table; false = lost), `names` (the columns not read, the files not used).
- Raw files have no SHA-256 in these tables: the traces do not open.
- Route `flow::route(op, polarity, body)`, `op` `report` or `folder` (the body of `save`), `lipids` or `lipids.csv` (the body also holds the member `lipids/standards.csv`). Site: `.wasm` `import`, `flow_import`. App: `flow/import`. Page: `flow-button-import.js`, below. mzLab does not write the SME yet.
- **Lipid amounts by class** (`import/lipid_amounts.rs`, `lipid_standards.rs`; #8895, first part): `lipid-amounts/1` from the table and a CSV of internal standards. CLI `quant lipids`, op `lipids`, page `flow-button-lipids.js` (shown when the report has the loss `lipid_evidence`). For people: `docs/users/lipid-amounts.md`.
  - `lipid_amounts/extra.rs` (#8895, second part): M+2 overlap (flag only) and amounts by acyl chain; `rsd` of the standards is repeated on the results.
  The key is `shorthand` (`lipid_structure.rs`); a feature is counted once whatever its number of names. `result` is `absolute` only with a standard of the class in a convertible unit.
  Tests: `tests/lipid_amounts.rs` (invented mixture), `tests/test_flow_import_wasm.py` (site = CLI). Missing: isotope overlap (#8894), uncertainty and calibration per batch (#8890), a real sample.

## In the page
`flow/lazy/flow-button-package.js`, on demand; the work is in `worker-flow-package.js`. The app shows the same page with the same `.wasm`.
- **A table of another program** (`flow-button-import.js`): "Open a result…" takes all its files at once. The report comes first (`op: "import"`, `what: "report"`), with the ion mode when the table does not state it. Then `what: "result"` gives the package, which opens like a saved one. An open row shows the external ID. The SIRIUS and GNPS2 block and the traces need raw files, so an imported table has neither. e2e: `e2e_flow_import_table.py`.
- **Save result** (Export, one per group with a record) reads the run folder of the group in OPFS and calls `flow_package_save`, which asks the `table` `.wasm` for the attribution: the bytes are those of `flow save` on that folder.
- **Open…** (`#flow-open`; a `.json` is a plan, see flow-button.md; also a `.flowpkg` dropped on the site: `drop-unico.js` sends the event `flowpkg`) shows the packaged `attrib/1` as it is. Nothing is computed again, and saving it gives the same file. The search by mass reads the packaged table of the same stem. `info` gets the SHA-256 of the files in Data; the inputs that are not there are named.
- **Last results** (`#flow-last`) reads `mzlab/flow/batch/` as the last batch left it. It is offered when `batch.json` is there and no results are in view.
- **SIRIUS and GNPS2** (Identify, `flow-button-programs.js`) saves the MS2 as one MGF for both programs (`FEATURE_ID` = row id) and the area table of FBMN, then reads the result tables of the two programs with `return` ([attribution](attrib.md)).
  The answer is kept as `TABLE.hits.json` in the run folder, so **Last results** and **Save result** have it. It stands beside the row (a small line, the detail, a filter) and never enters `attrib/1`: no name, level or evidence hash changes, so no decision is dropped.
  New files replace the earlier ones. Ids that the table does not have, and rows with another m/z when the engine reports them, are warnings. mzLab before this role refuses a package that has it (`err.pack.path`).

## Route
`flowpkg::route(op, params, body)`: `save` (app and native: the packed files of a run folder, `../samples.json` beside it; in the browser it is `flow_package_save`), `write` (members packed as `zip::unpack` reads them, named by path), `read` (back to packed members), `info` (`{"have":[sha256]}`), `long` (`{"kind":...,"tab":bool}`, body = `attrib/1`). Site: lazy `.wasm` `flowpkg`. App: `flow/package`.
Errors: `err.pack.flowRead|flowHash|flowMissing|flowMember|flowPlan|flowDecision|flowKind`, `err.pack.path|duplicate` (CLI exit 3); CLI only: `err.pack.flowChanged` (3), `err.pack.flowTable` (5), `err.pack.exists` (6).
Tests: `flowpkg/tests.rs`, `tests/test_flow_package_wasm.py` (`.wasm` = native, Python `zipfile` and `csv` read it back), `crates/mzlab-desktop/tests/flow_package.rs` (app = engine), `crates/mzlab-cli/src/flow_package_cmd_tests.rs` (a real run saved, opened and saved again).
Page: `tests_e2e/e2e_flow_save_open.py`.
