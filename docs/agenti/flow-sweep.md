# Flow sweep

`mzlab-cli flow sweep FILE... --out DIR --vary INSTANCE.NAME=V1,V2 [--vary ...] [--one-at-a-time] [--dry-run] [--json]` (`crates/mzlab-cli/src/flow_sweep.rs`, `flowsweep/1`): `flow batch` once for each combination of parameter values, and what changes in the results. It takes every option of `flow batch` (`flow_batch_args.rs`) but `--plan`, which does not take values.

- **Values** (`mzlab_core::flow::sweep`): a list, a range `A:B:STEP`, or both; `auto` sets nothing, so the default or the estimate from the files counts. `;` separates the values when one is a pair. `algorithm` and `preset` are names too. A value equal to another counts once.
- **Trials**: every combination, or with `--one-at-a-time` the plan as it is (`base`) and then each value alone. At most `--max-trials` (100).
- **Folder of a trial**: the values it sets (`det.min_height=1000_gap.rt_tol=0.2`, `base` for none), so it does not change when values are added. A name that a disk could refuse or confuse (other characters, upper case, over 80 characters) ends with 8 digits of its SHA-256. The folder is the one of `flow batch` with the same `--set`: `flow results`, `flow report` and `flow save` read it.
- **Checked first**: all the plans are compiled before the first trial starts. A wrong value ends with exit 2 or 3 and no file.
- **Shared steps** (`flow_cache.rs`, `Reuse::from`, `Cache::borrow_from`): a job whose `cache_key` is in the index of another trial takes its files as hard links (a copy where the disk has no links), then the checks of an own entry run (SHA-256, lineage). Every output is written whole and renamed, so a later run in one trial never changes another. With `--fresh` only the trials this command has run count.
- `steps` of the document counts the steps of all the trials and the different ones (`sweep::work`), before anything runs: a step is the same when its group, instance, parameters and inputs are, back to the files. A repeat of the command can compute less, never more.
- **Comparison** (`mzlab_feat::flow_sweep`): the rows are those of `flow results` without its left-out rows. A row of a trial goes to the nearest feature of the trials before within `--match-ppm` (5; at unit resolution `--match-da` 0.3) and `--match-rt` (0.2 min), one to one, the nearest pair first; a transition also needs the same product ion. A feature keeps the m/z and RT of the first trial that has it. A product counts in a trial when its role there is `product`.
- `in_all` counts the features of every trial that has a table, `in_one` those of one trial. `only_here` is 0 when only one trial has a table. `same_as` names an earlier trial with the same rows: the value changed nothing.
- Files: `sweep.json`, `sweep.csv` (one line per trial and group), `compare/<group>.csv` (one line per feature, `area:<trial>` the largest area over the files, empty when it was not found; with products `role:<trial>`). No times in them.
- **Exit code**: 9 a stop, else 6, 3, 1, 5 of the trials. A trial not reached keeps its folder as it was; the same command resumes.
- The document counts and never says which value is right.
- Tests: `flow_sweep_tests.rs` of the three crates.

## On the Flow page (site and app)

"Compare values" under the settings (`flow/lazy/flow-button-sweep.js`): a parameter of the plan and its values, more lines for more parameters.
- `sweep_trials` and `sweep_work` of the `flowplan` .wasm give the trials and the count; every plan is compiled before Start. Not with a plan of the canvas, as `--plan` in the command.
- Trial `k` is the kept run `compare-<k>` (`F.batch.start(..., { run })`, `flow-batch.md`). The shared steps come from the store of the runs.
- After each trial the `results` op of the package route with `{"format":"points"}` gives the rows the comparison reads. At the end the op `sweep` (`flow_sweep_page.rs`) writes `sweep.json`, `sweep.csv` and `compare/*.csv`, the bytes of the command.
- They stay in `comparison.json` in the folder of `compare-1`: "Last results" shows it again. The next comparison or plain run takes its place.
- Cancel: the trials not reached are `stopped`, the code is 9, the others are compared.
- Test: `tests_e2e/e2e_flow_sweep.py`.
