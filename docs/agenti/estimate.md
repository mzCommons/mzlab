# `estimate`: detection parameters measured on the data (AU-6, slice 1)

`mzlab-cli estimate FILE... [--axis da|ppm] [--polarity +|-] [--sample ID] [--emit-set PLAN.json] [--json] [--out PATH]`
(`estimate_cmd.rs`; engine `mzlab_core::estimates::route`, schema `estimate/1`, `docs/schemi/estimate-1.json`).

## What it does
`estimate/1` (this command, singular: many files put together) is not `estimates/1` (plural: one file, the output of the Flow step `features.estimate`, which the files of `estimate/1` carry).
- Each file is measured by the per-file engine of `features.estimate@1` (`run_estimate::estimate_of`, the same function `flow run` and the site call): `estimates/1`.
  It measures what the detection reads: a profile file the recipe centroids (`lrscreen::centroids_of`) is measured on its centroids, and so is the parameter panel (`run_preview::preview`).
  The proposed `noise.floor` is the floor the detection takes from the same noise (`params_height::with_detection_floor`: at most 3 times the mode, or the mode on unit-resolution profile scans), so it never passes `min_height`.
- The aggregate gives, per value (`noise_floor`, `min_height`, `ppm`, `da`, `fwhm`, `cycle`, `rt_tol`, `dead`, `defect`), the median over the files with min, max, points and the per-file figures.
- The plan parameters those values would set (`params`): `INSTANCE.NAME=VALUE` for `--set`, the value now in the plan (`current`), the measure (`from`), the rule and the evidence. Nothing is written to a plan.
  Without a plan the instance is the last part of the step id (`detect`, `align`, `gapfill`); with `--emit-set PLAN.json` it is the id of each instance of the step in that plan, and the output is the `--set` lines with the evidence as a comment.
- Mapping (`estimates.rs`, `TARGETS`): `noise_floor` -> `features.detect.floor`, `features.gapfill.floor`; `min_height` -> `features.detect.min_height`; `defect` -> `features.detect.mass_defect`; `ppm` -> `features.align.ppm`, `features.gapfill.ppm` (ppm axis); `da` -> `features.align.tol_da`, `features.gapfill.tol_da` (Da axis); `rt_tol` -> `features.gapfill.rt_tol`; `fwhm` -> `features.detect.peak_width_s` and (with `cycle`) `features.detect.min_points`; `dead` -> `tp.dig_lr.rt_min` (Da axis). Proposed values are the median to 4 significant figures.
- `fwhm` is in minutes and `peak_width_s` is a pair in seconds of CentWave only (the same rule as `llm params` R-width-1): the proposal is `[0.5, 2]` times the median FWHM in seconds, its `unit`, `min` and `max` are seconds too, and the `--set` line writes the pair `low,high`.
  With a plan only an instance that names `algorithm` centwave gets it; the others (`masstrace` is the default) are in `skipped` with reason `algorithm` and their `instance`.
  Without a plan the line is printed for the default instance `detect` and its rule says `centwave only`. The other algorithms have no width parameter (`min_width` is already a multiple of the FWHM).
- `cycle` (median spacing of the MS1 scans of the file's polarity, minutes; the `cycle` member of `estimates/1`, `scanstats::ms1_cycle_min`) gives `min_points` as R-pts-1 of `llm params` does: half of median FWHM over median cycle, whole, at least 3, unit `points`; its `min` and `max` are the extreme FWHM at the median cycle. Every algorithm takes it. Without a `cycle` (fewer than two MS1 scans) it is `skipped` (`noValue`).
- Sparse MS1 (`Params::points_needed`, #9602): with the default `min_points` 5 and MS1 scans more than 2 s apart, a trace whose apex is at least 20 times `min_height` needs 3 points. A `min_points` set by the user holds. Weaker short traces stay out: on public runs they were mostly not found again in a run with denser scans.
- `dead` (the end of the void front, minutes) sets `tp.dig_lr.rt_min`, the end of the dead volume of the unit-resolution series (`dead_factor` x it is where the apex may start); on the ppm axis it is `skipped` (`axis`), as `llm params` R-win-1 does.
- The `rule` of each proposal names the group that fed it (polarity, axis, number of files). `points` is evidence (peaks behind a ppm, Da or fwhm value), never the weight of the median: every file counts once.
- `current` is what the plan writes for the instance; when it does not and the instance names a preset that writes the parameter (`unit` `tol_da=0.5`, `orbitrap` `ppm=5`, `hr`/`nominal` `floor` and `min_height`; `lr` and `unit` leave both to the files), the preset value. `current_from` says which: `plan`, `preset`, or null (neither). Only a preset the plan names counts, never one picked by default. The proposal stays the measure.
- `skipped` says why a parameter is not proposed: `axis` (it is for the other axis), `noValue` (not measured), `noInstance` (the plan has no instance of the step), `algorithm` (an instance, named in `instance`, does not say the algorithm of the parameter).

## The nominal-resolution hint (`hints`)
- On a unit-axis file whose recipe has not the `nominal` profile, `features.estimate` runs one more detection with the profile's values (`mzlab_feat::nominal_hint::signature`, `nominal_note.rs`) and writes the `nominal` member of `estimates/1`: `rows` (candidate rows after the profile's grid merge), `between` and `between_share` (rows under `height_now` and over `height_nominal`: low-mass products the `lr` height drops), `split` and `split_share` (ions on both grids farther apart than `reach_now` and within `reach_nominal`: one ion in two rows), the cuts and `hint`.
- `hint` is true when a share reaches its cut: `hint_between` (default 0.1) or `hint_split` (default 0.05), advanced parameters of `features.estimate` (`--set` in a plan; both are printed in the member). High-resolution files and recipes that already name the profile have no `nominal` member.
- `estimate/1` carries `hints`: one entry per `features.detect` instance (`det.preset=nominal`, with `files` of `of` showing it and the median shares) and the note `note.estimate.nominal`; the table and `--emit-set` print it as a line that says it is not applied. It is never in `params`: the profile stays the user's choice (`mzfeat-lr.md`). The Pipeline panel of the site and of the app shows the member's numbers under the profile switch (`mzfeat-wasm-panel.md`).

## RT drift between files (`drift`)
- Each file's `estimates/1` carries `anchors`: its 40 strongest features as `[m/z, apex RT, height]` (`params_drift::anchors_json`). The aggregator (`estimates_drift.rs`) takes the file with most anchors as the reference and matches each of its anchors in every other file: same m/z (0.5 Da on the Da axis, 10 ppm on ppm), one feature within `search` minutes (default 1), no rival of at least half its height, and no isomer of the anchor in the reference window.
- Per file `drift.files[]`: `anchors` matched, `moved` (anchors shifted by `moved` minutes or more, default 0.1), `rivals` left out, and the `median`, `min` and `max` of RT in the file minus RT in the reference. A file with fewer than 3 matched anchors is `few` and counts for nothing; one with at least 3 moved anchors is `drifts`, the others `steady`.
- Files that drift give `INSTANCE.rt_warp=piecewise` in `params` (`from` drift, `evidence` text) for every instance of `features.union` and `features.align` in the plan (`union` and `align` without one); `--emit-set` prints it with the evidence as a comment.
- Curved drift: a drifting file is curved when its shifts spread (max minus min) at least `drift.curve.spread_ratio` (1) times the larger of |median| and `moved`: then `features.align` gets `loess` instead, or `ransac` when rivals are `drift.curve.rival_share` (0.25) or more of rivals plus matched anchors over the curved files; the evidence prints those counts and `features.union` keeps `piecewise` (its only warp). 
- Never applied; `drift` is `null` with fewer than two files that carry anchors. `moved` and `search` are the optional `drift` object of the request (`{"min", "search"}`) and are printed in the member; the CLI sets them with `--moved MIN` and `--search MIN` (above 0, else `err.cli.estimate.drift`, exit 2).
- The RT correction itself (curve fitted on anchors found with a coarse alignment) is `rtwarp.rs`; the quant `rt_ref` measures one internal reference per file (`quant-targets.md`); `estimate` does not propose one, since a non-targeted series has no named reference (the user names it: `rt_ref` of `features.align`, `mzfeat-broad.md`).

## Blank level per m/z band (`blank`)
- `features.estimate` writes `bands` in each file's `estimates/1` when `band_width` (Da, 0 = off, the step default) is written: the features of the file cut into bands of that width, `rows` of `[lower edge, features, median height]` (`params_bands.rs`). `estimate` always asks for it: `--band-width DA` (default 50, 1 to 1000; a bad value is `err.cli.estimate.bandWidth`, exit 2).
- `blank` (`estimates_blank.rs`, route `estimate_blank`, not in `estimate_set`): the files whose role is `blank` (`--samples SAMPLES.json`, a `samples/1`, else proposed from the names; `roles` says which) give per band the median over those files of their band medians, with `min`, `max`, `files`, `features` and `vs_typical` (the band median over the median of all bands: a noisy low band stands out).
- Evidence only: no step has a per-band blank level or floor, so `params` gets no line and `choices` says so; with no blank file `bands` is empty and `choices` says that. A missing samples file is exit 4, one that is not `samples/1` exit 2.
- Parity: app op `lr_estimate_blank`, `estimate_blank` of the `hr` `.wasm`, `estimates_blank::route` in the CLI: `parity_estimate_blank.rs` and `tests/test_estimate_blank_wasm.py` hold them to `tests/dati/estimate_blank_answers.json` (regenerate with `cargo run -p mzlab-core --example estimate_blank_answers -- tests/dati/estimate_blank_bodies.json`).

## Choices that are logged (`choices`, `left_out`, `notes`)
- Files that do not agree on polarity and axis: the group most files share gives the values; the others are in `left_out`; note `warn.estimate.mixed`.
- Fewer than 3 files: the values are given with `note.estimate.fewFiles`, never refused.
- An estimate is a measurement of THESE files, not a setting; the user decides.

## Exit codes
0 done, 1 a file gave no estimate or an error (the others are answered), or no value has a median, 2 usage, 3 the plan is not a plan (`err.flow.shape`, `err.flow.json`), 4 a file or the plan is missing, 5 unknown sample, 6 output not written.

## Parity
What ships: the aggregator in the lazy `estimate` `.wasm` (`estimate_set`) and the app op `lr_estimate`; the page calls them only for the estimate quoted on the parameter proposals (`llm-params.md`), since the site has no command line (its Flow runs `features.estimate` per file in `hr`). The `.wasm` leg of `parity_estimate.rs` only runs with `MZLAB_WASM_PKG`, which `tests/test_parita_rotte_app.py` sets after building the module; a plain `cargo test` skips it.
`hints` and the note come from `estimates_hint.rs`, the same Rust in the three. `lr_estimate` (app, `rpc_lr.rs`) and `estimate_set` (`estimate` `.wasm`) take `{"files": [estimates/1 or {file, error}], "plan": mzflow/2 or null}` and give the same bytes as the CLI core (the CLI adds `citation`): `parity_estimate.rs`. The per-file `estimates/1` is the Flow step `features.estimate` in the site (`hr`). Tests: `estimate_cmd_tests.rs`.

## With `llm params`
`mzlab-cli llm params FILE... --estimate` quotes the aggregate of this command on every rule proposal that sets the same step parameter (`llm-params.md`, "The estimate quoted next to a proposal"); the rule texts of `llm params` live in `params_rules::TARGETS`.

## `--optimize` (PARAM-OPTIMIZE): try variants, score the tables
`mzlab-cli estimate FILE...
--optimize [--files N] [--budget TIME] [--weights NAME=N,...] [--json]` (`crates/mzlab-feat/src/estimate_opt/`: `mod.rs`, `score.rs`, `out.rs`; schema `estimate-opt/1`): detection and alignment on a subset (`--files`, default 4: the first blank, the first QC, the rest evenly spread, the rule and the files are in the answer) for a grid around the measured values: the measured ones, floor x0.5/1/2 times min_height x0.25/0.5/1/2, then one at a time the tolerance (ppm axis only, x0.5 and x2) and `min_points` 3 and 8.
Every trial is printed, ranked, with its components: rows (over the most rows of any trial), share of rows with good shape (the S/N, shape and points gates), share in an isotope group, share found in a blank, median QC RSD; the score is their weighted sum (blank and QC CV take away; weights `rows shape iso blank cv`, all 1, printed).
A component that does not exist (no blank, no QC pair) is `null`.
The best trial is given as `--set` lines; nothing is applied.
The files of a trial run in parallel and the trials one after the other, so the answer is the same for any number of workers.
`--budget` stops between trials (the measured trial always runs): exit 9, the answer under `report` of the `error/1`.
Tests: `estimate_opt/tests.rs`, `tests/test_estimate_optimize.py`.
The grid, the subset, the components and the answer live in `mzlab_feat::estimate_opt` (`plan_text`, `parts_text`, `render_text`); the CLI only reads the files and runs the trials. The site runs them from «Variants» of the map's feature table panel (`data-map-feature-table.md`).

## Not in this slice (follow-ups)
none from the drift (the curve limits are fixed numbers printed in `drift.curve`, not `--set` flags).
