# Sample table as a file (`samples/1` in and out)

`mzlab-core/src/samples/import.rs` and `export.rs`: the same bytes in the site, the app and the CLI.

## Import (`import`, `samples/import.rs`)
- `samples(op="import", {"text", "separator"?, "files":[{"name","sha256"?}] | "samples": <samples/1>})` → `sample-import/1` `{report, samples, schema}` (schema `docs/schemi/sample-import-1.json`): a CSV/TSV of file -> sample name (`sample_id`), role (`kind`) and `group` laid over the samples the names propose (or over the given `samples/1`).
- Headers: `file`, `sample`, `role`, `group`, the web export's and the clocks (`--help`); others are logged, or with `add_columns` become free columns. A number, date, time or concentration cell that says `NA`, `n.a.`, `n.d.` or `missing` states a missing value (`missing` of samples/1); an empty cell changes nothing. Two headers that write one value (`temp` and `temp (K)`, `concentration` and `dose`) are `error.badCsv`.
- The table the site saved up to 1.4.3 (the eight fixed columns, then English labels, no `#` line) is read by `import_web.rs`: each label goes to its field or preset column, and a column named like one of them becomes `NAME column` (only with `add_columns`). Tests `samples3/import_web.rs`.
- A `provenance` cell speaks for the values its row states; a value kept because its column is ignored, absent or empty keeps its own source.
- Role words: every role of the model, `wash`/`solvent`/`procedure` (a `blank` of that kind), `control`, `standard`. A row matches a file by exact name, then case, then without the extension (`match:case`, `match:stem` in `choices`); a key that fits two files is `ambiguous` and nothing is guessed.
- Findings are reported, never refused: `unmatched_rows`, `unmatched_files`, `duplicates` (the first row is kept, `conflict` says whether they disagree), `unknown_roles` (the role of the name stays), `shared_names` (evidence: one sample in two polarities); `status` is `partial` if any but `shared_names` is present. `choices` logs each automatic choice with its value before and after.
- `sample import` rows: `row` is the record number of the CSV (the header is row 1, empty lines are not counted). CLI `sample import` (`cli-agenti.md`); tests `crates/mzlab-core/tests/samples3/import.rs` and `import_edges.rs` (BOM, CRLF, quoted breaks, repeated headers, paths), `crates/mzlab-cli/src/samples_import_tests.rs`, `.wasm` = app in `parity_routes.rs` (`sample_steps`).

## Export (`export`, `samples/export.rs`)
- `samples(op="export", {"samples": <samples/1>, "separator"?})` → `{"text"}`: the table of the site, the app and `sample export` (same bytes). The mzmine names first, then each other field some file holds, then the free columns (`name (unit)` or the name; `extra:name`, always that column, when some field is read from the name); a `#` line declares their types, a `provenance` column holds where values came from. Importing an unchanged table changes nothing.
- The Data view reads and writes its table through these two operations (`mzlab/web/samples-io.js`, which only maps the columns of the loading table).
