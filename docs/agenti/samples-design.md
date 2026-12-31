# Design checks of `samples::validate` (FLOW-STUDY-PARENT, #9068)

Engine side of the check of the experimental design before TP inference. Code: `crates/mzlab-core/src/samples/validate.rs` (groups, controls) and `validate_design.rs` (per file and per group quantities). Tests: `crates/mzlab-core/tests/samples_design.rs`. The words of the codes are the pages' (`flow/lazy/flow-meta-grid.js` `MSG`, `TP_Mine/js/34_pipeline_run.js` `WARN`).

## Groups
- A group is one `series` of one `experiment_id` on one `reactor_id`, named by at least one treated sample. A file that names none of the three is shared by every group; a group that names nothing takes every file only when it is the only group. A control of another experiment or reactor is no control: `noControls`, `noT0`, `noBlank`, `noDark`, `onePoint`, `replicates` are read per group.
- A warning of a group carries `series`, and `experiment` and `reactor` in the JSON when they are set.

## What counts
- A re-injection that stands behind a first injection (`injections`) is no time point and no replicate.
- A wash (`blank_kind` = `wash`) is no reference blank: a group whose blanks are all washes gets `washBlankOnly` (warning) instead of `noBlank`, and counts as having no blank for `noControls`.

## Quantities (free columns, names read without regard to case)
- Dilution: `dilution`, `dilution_factor`, `dilution factor`. Volume: `volume`, `injection_volume`, `injection volume`, `volume_ul`.
- `dilutionInvalid`, `volumeInvalid` (error, on the file, `column` set): the value is no finite positive number. An empty text is the same as no column.
- `dilutionMixed`, `volumeMixed` (warning, on the group): some samples and time zeros have the column and others do not.

## Polarity per scan
- `FileSummary.polarity_mixed` and `file_data.polarity_mixed` (JSON key written only when true) say that the scans of the file have both polarities; the polarity of the sample stays empty. `mixedPolarity` (warning, on the file).

## Files compared with each other (`validate_files.rs`)
- Per experiment (a file that names none is in all of them), warnings on the file with the field in `column`: `instrumentMixed`, `methodMixed` (name without folder, any case) and `rangeMixed` (less than half of the wider m/z range in common) among the samples, time zeros, blanks and dark controls of one polarity; `concUnitMixed` (a mass unit, an amount unit or none) among all the files with a concentration.
- The value most files have is the reference, the first one on a tie; each file that departs from it gets the finding. What a header does not say is never a difference.
- `number_replicates` counts inside one `experiment_id`; `number` of `mzlab/web/samples-doc.js` does the same.

## One call (`check`, `sample-check/1`)
- `samples::check({"samples","file"?})`: `from_file`, then `validate3`, in one document with `status` (`ok`, `warnings`, `blocked`). Same bytes from `mzlab-cli sample check SAMPLES.json [FILE...] --json`, the site (`api/samples/check`) and the app. Without `file` it checks the table alone.
- `from_file` gives an entry to the one row its SHA-256 (or name) fits. A key that fits several rows, and a second file for one row, stay in `unmatched`: every key is resolved before anything is written.

## In the page
- **Conflicts in the load table** (`samples-conflicts.js`, lazy, `SAMPCONF`; `e2e_sample_conflicts`): with two files or more `api/samples/check` compares them; a file that differs from its experiment (instrument, method, m/z range, concentration unit, same sample twice, polarities that disagree) has a focusable mark in the cell concerned. Nothing is changed or refused.

## Not here
Ranking of parents, manual choices and the suspension of dependent steps belong to Flow (`crates/mzlab-feat`); this layer only gives the findings.
