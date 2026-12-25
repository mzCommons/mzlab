# Why is an ion missing (`why-missing/1`, FLOW-WHY-MISSING, #7936)

A search by m/z or formula that finds no row in the results of Flow gets one sentence: the FIRST step where the signal stops, with the deciding number and its limit. Nothing runs again and no row changes. The engine reads only what the run kept.

## The cases (`case` of the answer)
1. `no_signal`: no signal in the index of any file at this m/z, within the tolerance.
2. `below_floor`: a signal under the noise floor (`est-<file>.json`, `noise.floor`) or under the minimum height (`min_height.value`); `setting` names the step and parameter (`det.floor`, `det.min_height`).
3. `not_a_peak`: a trace above both limits, but no peak in the detections. `not_aligned`: a peak in the detections of a file that alignment did not turn into a row.
4. `other_group`: the ion is a member (adduct, isotope or fragment) of another row: `group_row` names it. The answer shows the swallowed ion and does not change the group (#7902 is the fix).
5. `filtered`: the row is in the table but `flt.json` does not list it: the rule (blank, QC CV, minimum detected, ...) with its value and limit, from `origin.spec` of `flt.json`.
6. `not_candidate`: a row of All that is not a candidate product (control, in-source fragment, unexplained): its score against `SCORE_MIN`.
7. `present`: a row that nothing hides. `undecided`: the kept files do not tell; `missing` lists what was lacking (`index`, `detections`).

When the plan kept a list of hypotheses (`tpg.json`) the sentence adds that the plan did not look for this mass; the ion of `parent.json` counts as looked for.

## Where it runs (one engine, four doors)
- Engine: `crates/mzlab-feat/src/why/` (`route` over a `Kept` trait: `signal` from the `.mzidx`, `peaks` from the `.mzfeatf`). Tests: `crates/mzlab-feat/tests/why.rs`, synthetic files for each case.
- CLI and MCP: `mzlab-cli flow missing RUNDIR (--mz M | --formula F) [--adduct A] [--ppm P] [--rt MIN] [--json]` (`flow_why.rs`); the MCP tool comes from the CLI catalog. Exit 0 answered, 2 usage, 4 unreadable, 6 other. Files read from the folder: the table (`--table`, else `gap.mzfeat`, else the only `.mzfeat`), `est-*.json`, `idx-*.mzidx`, `det-*.mzfeatf`, `flt.json`, `tpg.json`, `parent.json`.
- Site: `flow_why` of the module `hr` (`crates/mzlab-feat-wasm/src/run_why.rs`), called from the worker op `flow_why` (`TP_Mine/files/feat-worker.js`, `pool.ident("feat", "flow_why", ...)`); a file the run did not keep is given with no size. Why `hr`: it already carries the index reader and the formula code, so the function costs +38.6 KB there (+1.9 %, cap unchanged); in `table` it was +28.5 KB over a module already above its cap, in `flowstat` +140 KB.
- App: `feat/table` `why` (`crates/mzlab-desktop/src/feat_why.rs`), pool `rowWhy` of `feat-desktop-pool.js`; the detections travel as base64.
- Page: `why()` in `flow/lazy/flow-button-result.js`; the sentence replaces «No matching ions»; when it names a row a button shows that row, and when a setting decided a button opens Advanced.
- Parity: `tests/test_flow_why_wasm.py` (`.wasm` and CLI give the same bytes); page: `tests_e2e/e2e_flow_why_missing.py`. Schema: `docs/schemi/why-missing-1.json`.

## Limits
- The button of the setting opens Advanced (the plan, where the step is); it does not select the step.
- A result saved without its index or detections answers `undecided` and names what is missing.
