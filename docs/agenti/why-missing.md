# Why is an ion missing (`why-missing/1`, FLOW-WHY-MISSING, #7936)

A search by m/z or formula that finds no row in the results of Flow gets one sentence: the FIRST step where the signal stops, with the deciding number and its limit. Nothing runs again and no row changes. The engine reads only what the run kept.

## The cases (`case` of the answer)
1. `no_signal`: no signal in the index of any file at this m/z, within the tolerance.
2. `below_floor`: a signal under the noise floor or the minimum height the detection RAN with (`used`: read from the recipe in the header of the `.mzfeatf`, so a value typed by the user or fixed by a preset counts; the estimates `est-<file>.json` only when the recipe does not say); `setting` names the step and parameter (`det.floor`, `det.min_height`).
3. `not_a_peak`: a trace above both limits, but no peak in the detections. `not_aligned`: a peak in the detections of a file that alignment did not turn into a row: a side lobe of a much stronger ion (`setting` = `ali.drop_artefacts`), else the nearest row within 3 tolerances and 0.3 min (`row`).
4. `other_group`: the ion is a member (adduct, isotope or fragment) of another row: `group_row` names it. The answer shows the swallowed ion and does not change the group (#7902 is the fix).
5. `filtered`: the row is in the table but `flt.json` does not list it (`tpv.json` for the table of `tp.link`, which numbers its rows again): the rule (blank, QC CV, minimum detected, ...) with its value and limit, from `origin.spec` of `flt.json`.
6. `not_candidate`: a row of All no formula explains: its score against `SCORE_MIN`. A row as strong in a control is `filtered`, with the control and how many times its area the treated files have.
7. `present`: a row that nothing hides. `undecided`: the kept files do not tell; `missing` lists what was lacking (`index`, `detections`).

When the plan kept a list of hypotheses (`tpg.json`) the sentence adds that the plan did not look for this mass; the ion of `parent.json` (with its adduct) counts as looked for.

The window is in ppm (5) or, when the detection read the m/z in Da (unit resolution), in Da (0.5): `query.da` says it and the sentence too. At unit resolution a window in ppm finds nothing: 5 ppm of m/z 300 is 0.0015 Da.

## Where it runs (one engine, four doors)
- Engine: `crates/mzlab-feat/src/why/` (`route` over a `Kept` trait: `signal` from the `.mzidx`, `peaks` from the `.mzfeatf`). Tests: `crates/mzlab-feat/tests/why.rs` (each case) and `why_run.rs` (what the run used), synthetic files.
- CLI and MCP: `mzlab-cli flow missing RUNDIR (--mz M | --formula F) [--adduct A] [--ppm P | --da D] [--rt MIN] [--json]` (`flow_why.rs`); the MCP tool comes from the CLI catalog. Exit 0 answered, 2 usage, 4 unreadable, 6 other. Files read from the folder: the table (`--table`, else the one of `tp.link` as on the page, else `gap.mzfeat`, else the only `.mzfeat`), `est-*.json`, `idx-*.mzidx`, `det-*.mzfeatf`, `flt.json`, `tpv.json`, `tpg.json`, and `samples.json` and `parent.json` also beside the folder, where `flow batch` writes them.
- Site: `flow_why` of the module `hr` (`crates/mzlab-feat-wasm/src/run_why.rs`), called from the worker op `flow_why` (`TP_Mine/files/feat-worker.js`, `pool.ident("feat", "flow_why", ...)`); a file the run did not keep is given with no size. The detections of a run stay in the store of the live session (`mzlab/flow/live/<key>.mzfeatf`): `F.batch.read` finds `run/det-<file>.mzfeatf` there by `batch.detections.json`, which `flow-web-batch.js` writes beside the folder of the batch.
- Why `hr`: it already carries the index reader and the formula code, so the function costs +38.6 KB there (+1.9 %, cap unchanged); in `table` it was +28.5 KB over a module already above its cap, in `flowstat` +140 KB.
- App: `feat/table` `why` (`crates/mzlab-desktop/src/feat_why.rs`), pool `rowWhy` of `feat-desktop-pool.js`, reached by `F.batch.tables()` (`flow-batch-desktop.js`), which gives the engine the table first; the detections travel as base64.
- Page: `why()` in `flow/lazy/flow-button-result.js`; the sentence replaces «No matching ions»; when it names a row a button shows that row. When a setting decided, a button starts the settings of a new run and opens Advanced on it: `U.goal` {group, step, param}, which `flow-button-canvas.js` takes when the canvas shows the plan of the group; `S.reveal` of `flow-shell.js` selects the step, opens «More» if the field is there and gives it the focus. The button is off, with the reason, while the files of the result are not open in Data.
- Parity: `tests/test_flow_why_wasm.py` (`.wasm` and CLI) and `why_as_the_command` of `crates/mzlab-desktop/tests/parity_flow_batch.rs` (app and CLI), both with the detections. Page: `tests_e2e/e2e_flow_why_missing.py` (site and app, stand-in engine) and the step `aimed` of `e2e_flow_one_plan.py` (real engine). Schema: `docs/schemi/why-missing-1.json`.

## Limits
- A result saved without its index or detections answers `undecided` and names what is missing.
