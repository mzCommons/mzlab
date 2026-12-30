# Several analyses of one study (`study/1`)

Engine: `crates/mzlab-feat/src/study/`. Commands `study sheet|join`; the dialog "Combine analyses" of the Flow page (`flow/lazy/flow-button-study.js`). The site calls `flow_study` of the `flowtab` `.wasm` (a rare function that brings its own code, next to the other statistics and reports); the app's `flow/import` takes the operations `study.*` (`study::or_import`). Manual: [combine-analyses.md](../users/combine-analyses.md).

| File | What |
|---|---|
| `read.rs` | the sheet (`layer,column,sample_id` + `subject_id,group,time,batch,unit`) and the wide or long tables |
| `join.rs` | samples, conflicts, look-alike IDs, batch against group, replicate means |
| `text.rs` | the template, `study/1` JSON and the CSV export |

## Rules
- Nothing is matched by guess: `layer` is the file name, `column` the exact header (or `sample` value). The same `sample_id` is the same sample.
- A sample whose lines disagree on subject, group or time is left out and listed. Batch belongs to a table, so one sample may have one batch in each.
- Replicates of one sample in one table are averaged the same way in any order of the sheet: sorted, added exactly, scaled when huge (#9947).
- Missing (empty, NA, text that is no number) stays missing; 0 is a measured zero. Units come from the sheet, the table or a `table long` header; a feature with two units is counted as mixed.
- Confidence columns (`level`, `score`, `q_value`...) are carried as `column=value`, never merged.

## No associations between tables
Rank correlations between the features of two tables were built and removed (#8907, 30 Dec 2026): the preregistered checks on two external public studies failed, and in both the two analyses of the deposit did not agree enough to serve as truth (report in the private repo, `validazione/studio-unito/`). Bring them back only with a rule written before the data, a data-quality criterion and studies never seen.

`tests/test_study.py` checks the command line and `crates/mzlab-feat/tests/study.rs` mismatched IDs, confounded batch and missing values, on `tests/data/study`; the app parity is in `crates/mzlab-desktop/tests/flow_import.rs`, the page in `tests_e2e/e2e_flow_study.py`.
