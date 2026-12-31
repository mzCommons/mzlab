# Conditions of a study without times (`table.conditions@1`, `conditions/1`)
For treated files against controls (materials, light with a catalyst, stress tests, doses) where no file has a time. It answers two questions for each row: in which conditions it is, and whether the controls of that condition show it too. Engine `mzlab_feat::flow_conditions`; native step `flow_tablecmp.rs` (`conditions_job`), browser `flow_conditions` and `flow_conditions_csv` of the `flowtab` `.wasm`, instance `cnd` of every preset.

## Rules
- **Found** = a detected or forced peak. A filled cell is never a find; its area still counts in the mean.
- **Condition**: `NAME=file,file;NAME=file` (`conditions`, `*` and `?` allowed), else the `series` of `samples/1`, else one condition without a name. A treated file that no condition names is in the choice `no_condition`.
- **Controls**: roles `t0`, `blank`, `dark` and the files of `controls`. For each role a condition uses its own, else the ones no condition owns. The ratio is mean area / control level: the mean of the blanks when the controls are all blanks (a blank without a peak counts as 0), else the largest control. With procedural blanks, the other blanks are not read.
- **States**: `treated_only`, `present` (no control exists), `in_control`, `control_not_measured`, `absent`, `not_measured`. Not measured and absent are never the same.
- Several times in one condition: the time with the largest mean among those where the row is found.
- A plain ratio (`factor`, default 3), no pseudocount, no test, no probability. One file per condition is enough. Every row stays.

## Plan
`auto_conditions.rs` settles `cnd` (`"when": "conditions"` in `flow-presets-1.json`). A group with times has no `cnd` unless a `cnd.*` line asks, so its results keep the same bytes. Without times and without `series` the names of the files make a proposal: replicates join, the words all names share go, a control whose name starts the name of a condition belongs to it (`PE_dark` to `PE_light`). The plan then has `cnd.conditions`, `cnd.controls` (names such as `untreated`), `cnd.proposed=true` and a note.
A `--set cnd.conditions=...` line is no proposal. A group without controls and without replicates has no step.
One line goes to every group of a batch: each group keeps the names it has and a note lists the others. A file lost during the run leaves the conditions of a custom plan too (`batch_own.rs`).

## Page
`flow-button-conditions.js`: `U.conditionFields` (Files: a field per treated file, the list of conditions with their controls, Confirm) writes the `cnd.*` lines with `, ; = *` of a file name as `?`; `U.conditions` (results: a column with one mark per condition, area and ratio on demand with `U.course.inspect`, the tab Only in treated, a line in the page of a compound). Rows are matched by place, m/z and RT, else by m/z and RT, because `tp.link` numbers them again.

## Tests
`crates/mzlab-feat/tests/conditions.rs`, `auto_conditions_tests.rs`, `batch_own_tests.rs`, `flow_conditions_tests.rs`, `flow_auto_rows_tests.rs`, `tests/test_conditions_wasm.py` (site and command, same bytes), `tests_e2e/e2e_flow_conditions.py`.

## Comparing with a variable

- **`table.covariate@1` (every feature against one variable)**: a Flow step (CLI: `mzlab-cli flow run PLAN`, `--set INSTANCE.variable=pH`). `samples` is required: `unit` (default `reactor_id`) names the independent sample, `variable` is `concentration` or a number column. Ports `report` = `covariate/1` (`docs/schemi/covariate-1.json`) and `sheet` (the points as CSV). On the site the report opens as a table (`flow/lazy/flow-views-covariate.js`, test `e2e_flow_covariate_view.py`).
  One point per unit (mean over times of the mean over injections); controls, unconfirmed phases and units without the variable are listed in `excluded`.
  Strata = condition and phase, then polarity when both are there (never pooled; the two polarities of a sample are one unit) and LC-MS method when one polarity has several (`methods` = `together` pools them; method and instrument come from `file_data`).
  Spearman rho, permutation p, Fisher z interval, Benjamini-Hochberg over every estimate; descriptive only below 5 units, with a constant side or with units sampled at different times. A text column is compared by category instead (Kruskal-Wallis by permutation, `effect` = H/(n-1), `categories` in the report; a category needs 2 units).
  **A variable that changes inside most units** (`design` = `within`, `covariate_design.rs`): each unit is a path over its times. `rho` is the repeated-measures correlation (as `rmcorr`) of the ranks inside each unit, `p` shuffles inside the units, `points` carry the time. Descriptive below 3 units with 3 observations where the variable moves, or when the variable follows time (`variable_time_rho` 0.9 or more). The page draws one path per unit.
  Reference numbers from scipy and pingouin: `covariate_reference_tests.rs`.
  Engine `mzlab_feat::covariate`, text `flow_covariate`, executor `flow_tablecmp.rs`, `.wasm` `flowtab` (`run_covariate.rs`), browser `flow-web-stat.js`; parity `tests/test_covariate_wasm.py`.

## Removal by phase

On the site `removal/1` opens as a table (`flow/lazy/flow-views-removal.js`, shared `flow-sortable.js`, test `e2e_flow_removal_view.py`).

- **`table.removal@1` (removal of every feature in each reactor)**: a Flow step (CLI: `mzlab-cli flow run PLAN`). `samples` is required: `reactor_id`, a confirmed `phase` and the two clocks (`sample import`). Ports `report` = `removal/1` (`docs/schemi/removal-1.json`) and `sheet` (CSV).
  The ratios are those of `samples::photocatalysis` on the areas of the table (`relative_signal`): apparent adsorption against the initial file of the reactor, light removal against the adsorbed one, total against the initial. No ratio from a missing, zero or gap-filled area, or from two files that could both be a baseline.
  Engine `mzlab_feat::flow_removal`, executor `flow_tablecmp.rs`, `.wasm` `flowtab` (`run_removal.rs`), browser `flow-web-stat.js`; tests `crates/mzlab-feat/tests/removal.rs`, `tests/test_removal_wasm.py` (site and command, same bytes).
  The time courses of the results shade the dark part and say where it ends (`U.course.boundary`, confirmed phases only; `e2e_flow_trend_point.py`).
- The kinetic and trend steps read a confirmed phase (`flow_phase_cols.rs`): `light` on `irradiation_time`; `parallel_dark` and `blank` as those controls; `initial` and `adsorption` out; `adsorbed` marked at irradiation 0 is light zero unless the series and reactor have their own.
