# Optional Flow reports

`mzlab_feat::flow_reports` checks inputs for twelve optional reports. The result describes readiness. It contains no statistical estimate or final attribution decision. The existing table `report/2` and folder `run-report/2` keep their readers and writers.

## Entry points

- Run `mzlab-cli flow report request.json [--out result.json]`. A file is a request, a folder is a run. `--inputs` says the same and is still read.
- Run `mzlab-cli flow report FILE --inclusion ID [--out list.csv]` for the list of one MS2 action. FILE is a request or a saved result. See [the follow-up plan](#the-follow-up-plan-and-its-inclusion-lists).
- The MCP tool `flow_report` accepts `{"args":["request.json"],"flags":{"inputs":true}}`. Keep the file inside the MCP root. The server retains its sharing policy and size limits. Only tables mode returns the whole document within its size limit.
- In the lazy `flowtab` module use `new ReportSession()`, call `run(bytes)` for each UTF-8 request and call `free()` when done. Native clients can keep a `flow_reports::Cache`. Both call the same Rust code. The picker is separate.

## Engine boundary

Keep the readiness graph and cache keys in flowtab. The registry declares each
report once. Native callers can pass the projected inputs and the settings
for one report to `report_payload(id, inputs, settings)`. A registered stub
returns null. An unknown ID returns an error. Readiness alone never produces
a statistical result.

In the browser every engine is in the lazy module `flowtab`.
File metadata can supply method and instrument. Sample columns can supply
missing values and qc_kind. The projection omits empty fields. The optional
request object `known_background` maps each row_uid to evidence with a
nonempty source. Unknown rows fail validation. Engines read this map beside
`inputs.files`. Never join it by position. Method affects blank and quality
keys. Instrument and qc_kind affect quality. Background evidence affects blank.

## Browser limits for a dense coverage grid

Run `python3 tools/bench_flow_reports.py --flowtab DIR --chromium PATH --chunked`
with the optional engine build. Chromium runs offline. The fixture has 1,000 files,
one detected cell per file and row, and no quantitative calibration. It exercises
the missing-evidence path. The input is synthetic projected JSON. The experiment
excludes file reading, readiness, table rendering and other report engines.

One local Chromium 156.0.8078.79 run used the 129,267-byte optimized module
(SHA-256 `c233a70e8fdb56cec213515717b7ffaa7e5d508dedcc46ce1f1c20a6fd4d7c9f`).
Each trial starts a fresh worker. Elapsed time covers the bridge call, including
serialization, without module load. Linear memory is the size after the call.
It excludes JavaScript strings and browser overhead.

| Rows | Cells | Input characters | Elapsed | Linear memory |
|---:|---:|---:|---:|---:|
| 10 | 10,000 | 1,283,833 | 374 ms | 32 MiB |
| 100 | 100,000 | 11,731,843 | 3,061 ms | 273.75 MiB |
| 5,000 | 5,000,000 | 580,576,843 | No call | 32 MiB at initialization |

**The single-document path fails at this scale.** Chromium throws
`RangeError: Invalid string length` while joining the 5,000 rows before
the engine call. A synthetic split into 50 independent coverage calls of
100 rows in one worker took 37.33 seconds including input assembly. Peak sampled
linear memory was 273.75 MiB. The harness discarded each result after checking
its schema marker. Total output was 2,016,055,640 characters. This measures a
possible transport strategy only. Reports that need all rows require their own
aggregation checks. Do not join these outputs into one JavaScript string.

For cancellation, the harness terminates the 100-row worker five milliseconds
after receiving its call-start message. No result is accepted. A new worker
processed 10 rows in 121 ms. This tests worker replacement. It does not measure
the time to reclaim memory or demonstrate cooperative cancellation inside Rust.

## Request

Send `{"schema":"flow-report-input/1","reports":{}}` for the registry only. Each entry gives an id, version and required inputs. To select nodes, set `reports` to an object such as `{"blank":{},"quality":{},"follow_up":{}}`. Supply these sibling fields.

| Field | Content |
|---|---|
| `attrib` | The `attrib/1` table. Keep cells in the order of its files. |
| `samples` | A `samples/1` document with exactly one entry for each file. Preserve file names and the values used to derive file keys. |
| `provenance` | The originating `prov/1` or `run-report/2` document. Keep it with the run. The report stores the SHA-256 of its canonical JSON. |
| `columns` | Optional map from `aliquot`, `injection`, `pair` or `campaign` to text columns of the samples. Defaults to the same names. The file key identifies an injection without an explicit key. |
| `quantities` | Optional object keyed by row UID and then file UID. A missing entry gives no quantitative evidence. |
| `tables` | Optional map from a name to another table of the same run: `attrib`, `samples` and, when needed, `columns` and `quantities`. Only `agreement` reads it. |

Each quantity specifies `validity` (valid, invalid or missing), `censor` (none, below_detection or below_quantification), `unit`, `limit_source`, `method_version`, `lod` and `loq`. Both limits must be finite and nonnegative. The detection limit cannot exceed the quantification limit. Give a finite `value` for a valid uncensored result. Give an `exclusion` for invalid or missing values. The engine never substitutes zero or a fraction of a limit.

A node can reference external inputs in its settings. For example, `{"libraries":{"sources":{"library_before":"revision-a","library_after":"revision-b"}}}` identifies two library revisions. Use stable content keys for `threshold`, `history`, `methods` and library references. The registry checks that a key is supplied. It does not open the resource or check method compatibility. A reference cannot supply a missing sample or blank.

## Result

`flow-reports/1` stores the registry, shared inputs and selected nodes in registry order. Read cells by file UID and rows by row UID. The original numeric row id joins measures to rows. Duplicate or stale joins and malformed common data fail the request. Name, level and evidence key link to the source attribution. Keep the original table for the alternatives and full evidence.

The first original injection by order and file key represents each physical sample. A lone reinjection can represent it. Other injections retain their measurements with a technical exclusion. Controls, blanks and samples without an ID stay out of the independent sample set. A wash is not a reference blank. Apply both the file exclusion and the cell detection exclusion. An acquired absent signal can enter the search denominator. Filled and targeted areas do not establish detection. A measured zero remains numeric.

`ready` means that the declared inputs are present. `partial` lists missing prerequisites or marks incomplete measurements. `unavailable` means no usable measurements, no required sample or no available prerequisite. Invalid node settings give `failed` without stopping other nodes. Inspect the cells and file exclusions for the scope. Readiness does not guarantee enough pairs, groups or observations for a particular statistic.

The cache retains one result per node. Keys cover the model and node versions, projected sample and table data, provenance and canonical node settings. Only nodes that use limits depend on quantities. Editing a note or changing the order of object keys leaves the scientific bytes unchanged. The shared projection is rebuilt per request. The cache holds no raw data and runs no integration.

## Check the twelve reports together

Build the CLI and the lazy web module `flowtab` from the same revision. Install Playwright and Chromium. Run this check with the directory containing the generated JavaScript and WebAssembly files. Use `--chromium PATH` for a system browser.

```sh
python3 tools/parity_flow_reports.py --cli target/debug/mzlab-cli --flowtab wasm-feat/flowtab
```

The check uses a temporary folder and a synthetic measured zero. No instrument file or live server is needed. It compares the saved CLI bytes with MCP in tables mode and Chromium with one and four workers. Each browser worker keeps a single session for five requests.

1. Load the registry without an attribution table. Expect twelve entries and no selected result.
2. Select all entries in reverse order. Check the sample, aliquot, file and evidence links. Follow-up has its sample. Blank review lacks a blank. Library comparison lacks both revisions.
3. Give library comparison an empty revision key. Only that node fails. The other eleven nodes and the shared inputs must stay identical.
4. Select follow-up alone. Its answer must match the earlier answer.
5. Restore the original selection. Compare the entire answer byte for byte.

This checks readiness and failure isolation. It does not validate statistical estimates, the desktop interface, the picker or saved run packages. Test each engine with its own reference data before marking it complete.

Each worker sends the
readiness JSON from `ReportSession.run` to `flow_report_payloads`. Read each
result under `nodes[].payload`. The sixth request uses synthetic blanks,
quality controls and a calibrated sample. It requires actual blank rows,
a quality series and a coverage decision.

## Opening the evidence of a result

`flow/lazy/flow-evidence.js` is the one function every report uses to show the evidence of a result: `QTOOLS.guided.evidence.kinds({file, mz})` lists what can be opened for an injection and `open({kind, file, mz, q3, rt, adduct})` opens it (`evidence.at(file, row)` makes the argument from a row of the attribution table) in the Data view with the app's own panels. `xic` is the XIC of the m/z of the row in that file with the cursor on the RT of the row, `spectrum` the spectrum at that RT, `qc` the QC trace of the file (its TIC view) with the cursor at that RT.

- A file with full scan and MS2 is open as parts (`name#MS1`, `name#MS2`). The name of the file means its MS1 part, of the polarity of the adduct when it has both.
- In a file of transitions `xic` is the channel whose two masses agree with the row. Without such a channel the page says so. It has no spectrum.
- A file that is not ticked in the list is ticked. A second click goes back to the panel already open.
- The page's `const` names (`E`, `getMrm`, `trKey`) are not properties of `window`: a stub that sets `window.E` hides this. `tests_e2e/e2e_flow_report_live.py` runs in the real page.

The injections table of the evidence list shows these buttons for each injection. A file that is not open, or open twice, offers nothing: it is never guessed. Without an m/z only the QC trace is offered.

The module loads on first use, like `flow-button-reports.js`. Guides used: Modern Web Guidance `responsive-table`, `accessibility`. Test: `tests_e2e/e2e_flow_button_reports.py` (desktop and tablet, both orientations, touch, dark, forced colours, 200 % zoom on desktop).

## The choice of the reports

`U.reportChoice` of `flow/lazy/flow-button-reports.js` lists the reports as questions (`flow.ask.*`). A second worker asks for the readiness of all twelve (`check` in the message, `op=ready` of `flow/reports` in the app): no report runs. The ones without a missing need come first, the others say what they need and where to give it, one the engine calls `unavailable` is grey, one with part of its data can still run.
The candidates and the targets, which the engine does not report as missing, and the library search are added by the page. A new need wants `flow.ask.need.<id>` and `flow.report.supply.<id>`. Test: `e2e_flow_report_choice.py`.

## A saved report, a stopped run, a slow network

- "Full report JSON" is the engine's answer plus `places` (`row_uid`, `mz`, `q3`, `rt`, `adduct`), so the evidence opens from the file too. "Open a saved report (JSON)" shows it without a worker. A file without `places` offers only the QC trace.
- Cancel terminates the worker, in the site and in the app (same page, same worker). The last report stays.
- A new order or filter goes to the page of the open row.
- A part whose script did not load says so and offers "Try again". A run that the engine refuses shows the words of its error.

## The tables and charts of the reports

`flow/lazy/flow-report-tables.js` draws the payload of `blank` and `quality` and holds the table; `flow/lazy/flow-report-studies.js` draws
`coverage`, `paired`, `fingerprint`, `campaigns` and `agreement`; `flow/lazy/flow-report-counts.js` draws `occurrence` and `mixtures`.
Each file loads with the first report that needs it. It computes nothing: every number and every reason code is the engine's, and
`flow.report.why.<code>` gives the words of a code (a code without words is shown as it is).

A report gets a view of its own in two steps: one line in `VIEWS` of `flow-button-reports.js` (report id, lazy file), and in that file
`QTOOLS.guided.reportViews.<id> = (host, payload, c) => …`. `QTOOLS.guided.reportKit` gives it the table, the names and the reason words.

- Blanks: one line per signal, group and blank type with usable injections, then one line per blank for the carry-over.
- Quality: the signals by group of controls, the controls, the intervals between controls, the injections without group or order.
- Run chart: response, RT, mass error or calibration residual against the injection order. The corrected response is a series of its own.
  A control without a value breaks the line and leaves a cross. The band covers the samples of an interval with a reason.
- An injection opens its XIC, or its QC trace when the row has no m/z, with `flow-evidence.js`. A file that is not open is plain text.

- Coverage: one line per signal and injection, with detection, quantification and decision apart.
- Paired: the effect by signal, then each pair. A signal that the TP chain linked shows its candidate, read from the attribution table.
- Fingerprints: the overlap of groups and batches comes first, then scores, distances, the signals that make each distance, loadings.
- Campaigns: rates at the own, common and higher limit, then every sample behind them. Without `targets` the page asks for them.
- Agreement: difference against mean, agreement by analyte, then each pair of aliquots. Both injections of a pair open.
  Two groups of a run (a triple quadrupole and a high-resolution one) have a table each and are never merged: put the second in `tables` of the
  request and name it in the settings, `"tables":{"<method version>":"<name>"}`. A method without a name is in the main table. Pairs match on
  matrix and aliquot; row, unit and `file_methods` stay explicit. The result of the other reports does not depend on `tables`.

A sample at 0 minutes has the role `t0`, a control for most reports. In `paired` (explicit pair and group) and in `agreement`
(explicit aliquot and method) it counts as the sample it is.

- Occurrence: the counts by analyte and by site, matrix, period and method, each with its own denominator, then every sample behind them.
- Mixtures: each pair of analytes, then its counts by stratum. The engine compares only samples with a site: without `samples.<id>.site`
  in the settings every pair has `no_common_coverage`.

A report that failed keeps its `reason`: `invalid_settings`, `engine_error` (inputs it cannot use) or `error.memoryBudget` (too many rows for
the memory of the target: half of 192 MB in the browser, half of 1 GB in the CLI and the app). The page gives the words of each.

Except for `places`, the JSON of the page, of `mzlab-cli flow report --inputs` and of the app is the one output: the tables are a view of it.
A new reason code in an engine needs its words in `mzlab/web/lang/en/flow-button.js` (`flow-revision.js` for the library revision).
Tests: `tests_e2e/e2e_flow_report_tables.py` draws `result.json`, `studies_result.json`, `joined_result.json` and `counts_result.json` of `tests/data/flow_reports/`, which
`crates/mzlab-feat/tests/flow_report_tables.rs` compares with the engine. After a change of the engine, write it again with
`mzlab-cli flow report --inputs`, from the `request.json` of the same prefix in that folder.

## Results kept between two runs

The dialog keeps one worker until it closes, a run is cancelled or fails, or a minute passes. The worker holds a `ReportSession` (readiness)
and a `PayloadSession` (results of the engines, `flow_reports/payload/cache.rs`). After one setting changes, only that report runs again.
A result is reused only for the same inputs, settings, status and version; the cache computes the digests itself. It keeps one result per report,
up to 512 KiB each, for requests up to 16 MiB: above that every report runs again. The CLI, MCP and the app run once and keep nothing.
`report/2` and `run-report/2` are not touched by these reports.

## The follow-up plan and its inclusion lists

`follow_up.rs` ranks the candidate injections of the request. `reports.follow_up.candidates` holds them, with their stock, cost and questions.
It never writes a file and never talks to an instrument. A recommended `ms2` action keeps its checked `targets`: `row_uid`, `name`, `mz`, `charge`
when given, `start_min` and `end_min`. A target is a row of the table, so it needs no TP study. A charge that is not a whole number of 1 or more
rejects the action with `invalid_target`.

`follow_list.rs` turns one action into a list, with the columns of every mzLab inclusion list (`inclusion_row.rs`). Rules:

- One list for one action. An action is one injection with its own cycle capacity, so two actions are never joined.
- Only an id in `ranked` has a list. A rejected action gives `err.flow.followUp.action`, another kind of action gives `err.flow.followUp.ms2`.
- A target without a charge gets 1. The note holds the action, the name of the row and its open questions.
- Rows are in order of start time, then m/z. Equal rows are written once.

`flow/lazy/flow-report-follow.js` draws the plan. The button of a list stays off until the user ticks "I reviewed these targets".
The worker of the reports writes the list with `flow_follow_inclusion` of the `flowtab` module. The CLI writes the same bytes with `--out`.
Tests: `crates/mzlab-feat/tests/flow_follow_list.rs`, `tests_e2e/e2e_flow_report_follow.py` and `tools/parity_flow_reports.py`.
All three read `tests/data/flow_reports/follow_request.json`, `follow_result.json` and `follow_msms.csv`.
