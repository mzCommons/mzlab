# Carry-over along the injection order (`quant carryover`, `carryover/1`)

For each ion of an area table and each blank of a `samples/1`, the area left in the blank against the last injection before it that is not a blank, in percent. A measure only: no row is removed, filtered or corrected.

## Code
- Engine: `crates/mzlab-core/src/samples/carryover.rs` (`carryover`, `Report::json`, `Report::csv`, `route`), op `carryover` of `samples::route_all` (not of `route_finder`: the mzFinder `.wasm` does not carry it).
- CLI: `crates/mzlab-cli/src/quant_carryover_cmd.rs`, entry in `cmd/quant.rs`: `mzlab-cli quant carryover AREAS.csv --samples FILE [--set threshold_pct=N] [--json] [--dry-run] [--out PATH]`.
- App: op `lr_samples` with `cop` `carryover` (`samples::route_app`). Site: `api/samples/carryover` in the `rotte` `.wasm` (`samples` export), the same bytes.
- Page: the bars button of the card «Integrations» (`integrazioni-manuali.js` `carryBtn`) loads `carryover.js` (module, lazy) and shows a dialog with the table and a CSV download; it sends the windows of the transitions (`api/manint`) and of the traces (`api/mantraces`) as two tables.
- The button is grey with its reason in the tooltip while no open file is a Blank, or no blank comes after a file that is not one (roles = the sample table, `SAMPLES_DOC`).

## Rules
- Order: `injection_order` when every sample has a place of its own (`order_source` = `injection_order`). Otherwise `unknown`: every blank is listed with `position` 0, no `previous` and reason `order_unknown`, never paired by the order of the list.
- The names never give a place (`samples::propose` writes 0); a place that the user wrote is kept. A CSV without the column keeps the order of its rows; with the column, an empty cell is 0. The plan of Flow has a note, and the drift correction stops with `error.drift.noOrder`.
- The card of the page sends place 0 for every file: the list is not the order of the run. The dialog says that the carry-over is not computed. `quant carryover` computes it from a sample table with `injection_order`.
- A blank = role `blank` (any `blank_kind`: solvent, procedure, wash); every other role is a loaded injection. `position` counts the blanks since that injection (1, 2, ...). A blank before any injection: `previous` null, reason `no_previous`.
- Table columns (header case ignored; `,`, `;` or tab): `area` (required), `file` (else `sample`), `id` (else `channel` and `label` joined by ` / `), optional `state` (else `detected` with an area, `absent` without). Skip manual totals with empty bounds. A sample named `sum` with measured bounds is an injection. Match repeated windows by their bounds. For duplicate keys the first row wins and the report counts the rest in `duplicates`.
- Match full paths before basenames and stems. Supply `sub_sample` when a literal filename could also be a `file@sub_sample` shortcut. Keep quoted spaces in names. Unmatched files appear in `unmatched_files`.
- `carryover_pct` = blank area / previous area x 100, 2 decimals; none, with `reason`, when the table has no row (`not_in_table`), the previous injection has no peak (`previous_absent`) or area 0 (`previous_zero`), or the blank has none (`blank_absent`). The states of both cells are kept (a `forced` blank stays forced).
- `threshold_pct` (`--set`, 0 to 1000, default off): compare the unrounded percentage before exporting two decimals. For a positive percentage, a shortfall of at most twice machine epsilon times that percentage counts as equality to absorb floating-point error. A value of 0.996% stays below a 1% threshold. Rows at or over the threshold get `flag` true. off = no `flag` key and an empty `flag` cell. Out of range: `err.carryover.param` (exit 2). A table that cannot be read: `err.carryover.table` (exit 3); a bad samples file `error.badSamples` (exit 3); a missing file exit 4.
- `--dry-run`: `carryover-plan/1` (order, ids, every blank with its position and previous injection), no area read. `format: "csv"` in the request gives the CSV (`CSV_HEAD`), the page's download and the CLI's default output.

## Tests
`crates/mzlab-core/src/samples/carryover_tests.rs` (golden `tests/data/carryover/carryover.json`, `MZLAB_UPDATE_CARRYOVER=1`), `crates/mzlab-cli/src/quant_carryover_cmd_tests.rs` (CLI `--json` = route bytes, exit codes, plan), `crates/mzlab-desktop/tests/parity_carryover.rs` (app = core = `.wasm`, run by `tests/test_parita_rotte_app.py`), `tests_e2e/e2e_carryover.py` (the button, the dialog, the numbers of the engine).
Synthetic sequence: S1, B1, B2, S2, W1 (wash) with invented areas.
