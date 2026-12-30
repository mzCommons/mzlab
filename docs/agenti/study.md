# Several analyses of one study (`study/1`)

Engine: `crates/mzlab-feat/src/study/`. Commands `study sheet|join|links`; the dialog "Combine analyses" of the Flow page (`flow/lazy/flow-button-study.js`). The site calls `flow_study` of the `flowtab` `.wasm` (a rare function that brings its own code, next to the other statistics and reports); the app's `flow/import` takes the operations `study.*` (`study::or_import`); in both the `polarity` slot carries the options. Manual: [combine-analyses.md](../users/combine-analyses.md).

| File | What |
|---|---|
| `read.rs` | the sheet (`layer,column,sample_id` + `subject_id,group,time,batch,unit`) and the wide or long tables |
| `join.rs` | samples, conflicts, look-alike IDs, batch against group, replicate means |
| `link.rs` | Spearman with the factors removed, BH, shuffled controls |
| `text.rs` | the template, `study/1` JSON and the CSV exports |

## Rules
- Nothing is matched by guess: `layer` is the file name, `column` the exact header (or `sample` value). The same `sample_id` is the same sample.
- A sample whose lines disagree on subject, group or time is left out and listed. Batch belongs to a table, so one sample may have one batch in each.
- Replicates of one sample in one table are averaged the same way in any order of the sheet: sorted, added exactly, scaled when huge (#9947).
- Missing (empty, NA, text that is no number) stays missing; 0 is a measured zero. Units come from the sheet, the table or a `table long` header; a feature with two units is not compared.
- Confidence columns (`level`, `score`, `q_value`...) are carried as `column=value`, never merged.
- Association: average ranks of the two features over the shared samples, residuals of both on the dummies of the factors (batch of each table, group, subject), `df = n - rank(design) - 1`, t test. BH over every test of every pair of tables. A shuffle permutes table B inside the combined levels of the factors; `samples_a_shuffle_can_move` says how much that control can show.
- Limits: 2,000,000 feature pairs; shuffles are reduced above 40,000,000 tests in total; 5,000 pairs listed.

## How it was checked
The preregistered checks on two external held-out public studies failed (report in the private repo): every list of pairs carries `external_validation: not_passed` (JSON, CSV column, dialog warning, `study links` help). Remove it only after a new held-out check passes.

`tests/test_study.py` compares r, p and q with `tools/study_reference.py` (numpy least squares, numerical t tail) on `tests/data/study`; `crates/mzlab-feat/tests/study.rs` covers mismatched IDs, paired samples, confounded batch and missing values; the app parity is in `crates/mzlab-desktop/tests/flow_import.rs`, the page in `tests_e2e/e2e_flow_study.py`.
