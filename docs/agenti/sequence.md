# Thermo sequence file (`.sld`)

Reader: `crates/mzlab-core/src/sequence.rs` (`sequence::read`, `sequence::to_json`). It gives the document `sequence/1` (schema `docs/schemi/sequence-1.json`).
CLI: `mzlab-cli file sequence FILE.sld` (`crates/mzlab-cli/src/sequence_cmd.rs`).
App: rpc op `sequence` (`crates/mzlab-desktop/src/rpc_sequence.rs`, parity test `parity_sequence.rs`).
Site and app (`shim/own-files.js`): a `.sld` dropped on the page is no sample (`SEQUENCES` in `drop-unico.js`): alone it opens the Sequence window (`mzlab/web/sequence-window.js`); with other files or in a folder it is only kept, behind the «Sequence» button of the Files panel. The window reads it through `api/sequence` (lazy .wasm `search`, `crates/mzlab-search-wasm`, `rust-sequence.js`); tests `tests/test_sequence_wasm.py`, `tests_e2e/e2e_sequence.py`.
Study: Thermo sequence and method files (private).

## Run order (`run_order/1`)
`sequence::run_order` (`sequence_run.rs`, schema: `run_order` in `docs/schemi/file_method-1.json`): the row of one run by file name, the nearest blank and standard before and after (roles from the row names; the `.sld` has no decoded sample type), and the injection volume or instrument method the row plans differently from the run's `method/1` (the run is what happened).
CLI: `file method FILE --sequence X.sld` (key `run_order`). Site and app: op `sequence` with `run`; the Method window shows it when a sequence came with the files (`SEQUENCE.runRows`).

## Layout (versions 63, 64, 66)
- 1356-byte header as in a `.raw`: magic `01 A1`, `Finnigan`, version u32 at 36, two 112-byte audit tags, a 1028-byte UTF-16 tag.
- Table: row count (u32), 96 bytes of column description (**not decoded**), five names (Study, Client, Laboratory, Company, Phone), sixteen table strings, the row count again (the two counts must agree), then the rows. The file ends with the last row.
- Row = the `SeqRow` of the `.raw` (`vendor/opentfraw/src/seq_row.rs`): 3 u32 (the middle one is the row number; it is **not unique** in a file), a 12-byte UTF-16 vial, five f64 (injection volume, sample weight, sample volume, ISTD amount, dilution), 14 length-prefixed UTF-16 texts, two more texts, one u32, fifteen more texts.
- Texts by position: 2 sample id, 3 comment, 4 to 8 user labels, 9 instrument method, 10 processing method, 11 raw file, 12 data folder, 13 vial. The 12-byte vial holds six characters, so the text of slot 13 is the whole vial.

## Rules
- Versions 57 to 66 are read; 63, 64 and 66 are checked on files, the others say so in a `meta.notDecoded` warning and `origin.verified` is false. Any other version is `err.file.sldVersion` (never guessed).
- Not decoded, kept by count and SHA-1 in `fields`: the column description (always), the numbers of the row heads and the eighteen unnamed texts per row (only when one holds something), bytes after the last row.
- A file cut inside the rows keeps the rows read and a `meta.truncated` warning (`read.rows_read` against `rows_declared`); cut before the first row (rows declared, none read) it is `err.file.sldCut`; a table that declares no row is valid and empty; not a sequence `err.file.notSld`.
- An empty text is absent from the document; so is a number that is not finite (a `meta.notDecoded` warning says so), never `null`.

## Open points
- Which of the sixteen table strings is the plate type (slot 0 in the files seen) and what the column description says.
- The meaning of the unnamed row numbers and texts (one of the last texts is a long text in version 66 rows).
- Fixtures are synthetic (`sequence_tests.rs` writes a file byte by byte). The three real sequences of the library were used only to pin the layout; they hold lab data and stay out of the repository.
