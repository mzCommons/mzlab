# Flow batch

The `flow batch` command of `crates/mzlab-cli` (next to `flow auto` and `flow run` in `cli-flow.md`).

**`flow batch FILE... --out DIR [--preset P] [--lib F] [--set I.N=V] [--workers N] [--budget-mb N] [--max-runtime T] [--fresh] [--dry-run] [--json]`** (`flow_batch.rs`, `flow_batch_doc.rs`, `flowbatch/1`): runs the groups of `flow auto` in `DIR/<group>/run` (the cache and run folder of `flow run`) and writes `DIR/batch.json`.
- A per-file job that fails (`ErrorRecord::files` names the inputs; not in `prov/1`) takes its file out: the group is run again on the other files (`flow auto` on them, same options) and ends `partial`. Every file has a state (`done`, `error` with `step` and `error_key`, `not processed`); the same command again redoes only the files that failed and the alignment they change (`retry.then`).
- One file: the plan keeps `ali` and `gap` (`gap` also merges duplicate rows), so the table has the same columns; `rt_warp` is off by default, so nothing is corrected or filled (`table.one_file`).
- `cells` names the unit (counts x s), the algorithm and `area_from` of the area. `preflight` has the input size, the budget of one job and, once run, the alignment memory (`mem` of `prov/1`). No times in the document: the same bytes for any `--workers`.
- Cancel = `--max-runtime` (or Ctrl-C): running jobs finish, none starts, the lock and memory go; exit 9, the groups and files not reached are `not processed`. Exit 1: a file or a group failed; 3: a plan fails the check. A file `file info` cannot read is `left_out` (`unreadable`). Tests: `flow_batch_tests.rs`.
- MRM group: `features.mrm` and `export.table_csv`, no transition list asked (`flow-mrm.md`); the step reads the whole group in one job, so a damaged file is named by its error (`file`), taken out and the group ends `partial`. `rt_correction` is `none: MRM`.

