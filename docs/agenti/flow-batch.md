# Flow batch

The `flow batch` command of `crates/mzlab-cli` (next to `flow auto` and `flow run` in `cli-flow.md`).

**`flow batch FILE... --out DIR [--sample LIST] [--preset P] [--lib F] [--set I.N=V] [--workers N] [--budget-mb N] [--max-runtime T] [--fresh] [--dry-run] [--json]`** (`flow_batch.rs`, `flowbatch/1`): runs the groups of `flow auto` in `DIR/<group>/run` (the cache and run folder of `flow run`) and writes `DIR/batch.json`.
- A container with several samples (a `.wiff`) is planned whole: each sample is an input `NAME@ID` and a column (`flow_facts.rs`; `--sample LIST` chooses). In `samples/1` a sample has the name of its column (`readers::label`) and no SHA-256, because all of them share the one of the container; its role comes from the sample name. A sample that acquired nothing, or that cannot be read, is left out alone and is in `skipped`. The same bytes under two names count once per sample. On the site each sample is already a file of its own in Data.
- A per-file job that fails (`ErrorRecord::files` names the inputs; not in `prov/1`) takes its file out: the group is run again on the other files (`flow auto` on them, same options) and ends `partial`. Every file has a state (`done`, `error` with `step` and `error_key`, `not processed`); the same command again redoes only the files that failed and the alignment they change (`retry.then`).
- One file: the plan keeps `ali` and `gap` (`gap` also merges duplicate rows), so the table has the same columns; `rt_warp` is off by default, so nothing is corrected or filled (`table.one_file`).
- `cells` names the unit (counts x s), the algorithm and `area_from` of the area. `preflight` has the input size, the budget of one job and, once run, the alignment memory (`mem` of `prov/1`). No times in the document: the same bytes for any `--workers`.
- Cancel = `--max-runtime` (or Ctrl-C): running jobs finish, none starts, the lock and memory go; exit 9, the groups and files not reached are `not processed`. Exit 1: a file or a group failed; 3: a plan fails the check. A file `file info` cannot read is `left_out` (`unreadable`). Tests: `flow_batch_tests.rs`.
- TP option: `--tp MOLECULE` (with `--tp-adduct`, `--tp-max`, `--tp-confirmed`) is read as in `flow auto` (`flow_tp_args.rs`). The document has `tp` (how the molecule was read) and, per group, the `tp` of `flowauto/1`; each group folder holds `parent.json` next to `samples.json`, an input of its plan, and a group run again keeps the molecule. A molecule that is ambiguous, unknown or impossible runs the groups without TP, exit 5. Without `--tp` the bytes do not change.
- Only steps of the TP option fail (`tp.steps` of the group: `tp.link` stops with `err.flow.link.parent` if no row is near the molecule): the group is `partial`: `table` is there, `problem` names the step with the values of the error (`params`), exit 1.
- A step that the table does not need fails (the MS2 spectra or the library search of a DIA group, `extra` in `batch.rs`): the group is `partial`, with its table and the `problem` of that step.
- MRM group: `features.mrm` and `export.table_csv`, no transition list asked (`flow-mrm.md`); the step reads the whole group in one job, so a damaged file is named by its error (`file`), taken out and the group ends `partial`. `rt_correction` is `none: MRM`.

## Core and site
Which files go on after a failure and the bytes of `flowbatch/1` are `mzlab_core::flow::batch` (`batch.rs`, `batch_json.rs`). The CLI runs the steps with `flow run`; the page runs them in the live session of the Flow page and reports each run to `FlowBatch` of the `flowplan` `.wasm`; with the TP option it is `FlowBatch.with_tp(..., tp_json)` of the `flowtp` module, whose `group(k)` also gives `parent` (the text of `parent.json`, written next to `samples.json`).

`flow/lazy/flow-web-batch.js` gives the Flow button (#6269) functions and no UI:
- `FLOW.batch.fromData(names?)`: the files open in Data with their facts, `{ files, unreadable }`. The name, SHA-256 and size come from the index in OPFS.
- `FLOW.batch.preflight(request)`: the `flowbatch/1` of `--dry-run` (`doc`, `json`) and one row per group: `input_mb`, `budget_mb`, `workers`, `detect` (the file whose detection asks for the most memory) and `high_mb`. `align` stays null until the detections exist, as in the CLI.
  When `detect.mb` is over `high_mb` (the most the browser can give), the Flow page names the file and both numbers and points to the desktop app. Start stays on.
- `FLOW.batch.start(request, { onEvent, askMore })`: runs the groups one after the other. It answers `doc`, `json` and the text files of each group, and writes `batch.json` and `<group>/run/` in the OPFS folder `mzlab/flow/batch/`. `<group>/run/` has the files of the steps with `plan.json`, `prov.json` and `report.json` (`flow-web-prov.js`), `samples.json` and `parent.json` stay beside it, as the CLI writes them. A stopped group, or one with a step the record does not cover, has no record (`record` is null). `onEvent` gets the step events of `flow:web-step` with `group`, `k` and `of`.
  A start empties that folder first, and each pass of a group empties its own: after a run it holds only the files of that run.
- `FLOW.batch.retry(o)`: the last request again. What is done comes from OPFS.
- `FLOW.batch.cancel()`: no job starts, the workers of the running jobs are closed and their memory goes with them. `start` then resolves with the groups `stopped`.

A caller without the Flow page loads the package first: `await QTOOLS.ensure(); const { F } = await QTOOLS.flowBoot(QTOOLS.ctx); F.goLate(); await F.whenLate;`.

The browser does not do every step (`table.match` with some libraries, `spectra.ms2` of an mzML that is not open). A step it leaves to a computer ends the group `partial`, with `problem` `err.flow.unavailable` and the table as it is. While a batch runs the live session does not follow the plan of the Flow page. Tests: `batch_tests.rs`, `tests/test_flowplan_wasm.py` (bytes of the CLI), `tests_e2e/e2e_flow_web_batch.py` (a run, partial, retry, cancel).

## Desktop app
In the app the files and their indexes belong to the native engine, not to OPFS. `flow/lazy/flow-batch-desktop.js` takes the place of `preflight`, `start`, `retry`, `cancel`, `running` and `read` of `F.batch`; the plans still come from the compiler of the page. The engine is the one of `flow batch` (`flow_batch_page.rs`), so the output folder has the same bytes.
- Routes (`crates/mzlab-desktop/src/flow_batch.rs`): `flow/batch/room` (budget and workers), `start`, `events` (step events since a number), `cancel`, `read` (8-byte little-endian size, then a piece of at most 8 MB).
- The outputs are in `mzlab-flow/batch` of the app folder. A file of a maker waits for the mzML that the queue of the app writes, and the run reads that mzML.
- A file whose name on disk is not its name in the page (a sample of a `.wiff`, the second of two files with one name) is given as a link with the name of the page (`batch-files`).
- `cancel` stops the running jobs too: their files are `not processed`, and a new start reuses what was finished.
- `F.batch.read(path)` gives an output of the last batch: from OPFS on the site, from the folder of the engine in the app. The table, the package (`flow-button-package.js`) and "last results" read with it.
- Test: `crates/mzlab-desktop/tests/parity_flow_batch.rs` (the folder of the app against the one of the command, byte for byte).
