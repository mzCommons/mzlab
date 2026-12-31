# Flow queue

`mzlab-cli flow queue [JOBS.json] [--job JSON]... --out DIR [--in FOLDER]... [--dry-run] [--json]` (`crates/mzlab-cli/src/flow_queue.rs`, `flowqueue/1`): several studies one after the other. MCP tool `flow_queue`.

- **A job** is `{"name": "...", "args": [...]}`. `args` are the words of `flow batch`, or of `flow sweep` when they hold `--vary`. `name` (a-z, 0-9, `-`, `_`) is its folder `DIR/<name>`, the same rule as a kept run of the page.
- **The list** is `{"jobs": [...]}` (`"schema": "flowjobs/1"` optional). `--job` adds one job on the command line: MCP has no tool that writes the list.
- **Files**: a file of the list is a relative name under the folder of the list or of `--in`, as for a plan (`fence::below`). A file of `--job` is named as on a command line. Through MCP both stay inside `--root`.
- `--out`, `--json`, `--dry-run`, `--fresh`, `--workers`, `--budget-mb`, `--max-runtime` and `--progress` belong to the queue.
- **One job at a time**: a queue never needs more memory than its largest job. Two at once would have to share the memory budget, so it is not done.
- **Checked first**: the words of every job are read before the first starts. A mistake there (unknown option, a name used twice, a path outside) exits 2 and runs nothing. What only the run can tell (a missing file, a value the plan refuses) fails that job alone.
- A step an earlier job has done with the same files and parameters is taken from its folder (`Request::lent`, as the trials of `flow sweep`).
- `DIR/queue.json` is written after each job. States: `complete`, `partial` (results written, a file or a group failed), `error`, `stopped`, `not processed`, `planned` (dry run). Exit code as `flow sweep`: 9 a stop, else 6, 4, 1, then the highest.
- Resume: the same command again. Every job runs again and takes its finished steps from the cache.
- Tests: `flow_queue_tests.rs`, `crates/mzlab-cli/tests/mcp_flow_parity.rs` (`a_queue_of_studies`).

## Site and app
"Add study" on the Flow page while a run goes on (`flow/lazy/flow-button-queue.js`, the same code in both): the settings open above the run, without "Compare values" and the first look, and Start is "Add to queue".
- The study of the settings is the last batch (`""`), the added ones are the kept runs `queue-2`, `queue-3`, with `F.batch.start(request, {run, label})`. One at a time, for the memory.
- Each study keeps its files, molecule, parameters and libraries. Its files must still be open in Data when it starts, or it fails.
- The list (from the second study on) has one state per study and takes one out: a waiting one does not run, the running one stops and the next starts. Cancel on the bar of the run stops all.
- The list is kept in the page: closing it drops the studies not yet run. The results stay: "Last results" reads the runs again (`U.queue.last`). A new comparison or a plain run removes them.
- Test: `tests_e2e/e2e_flow_queue.py` (needs cargo and wasm-bindgen).
