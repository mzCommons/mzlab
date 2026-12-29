# The methods of a run as a workbook and as a table (`flow report --sheet`, `--tables`)

What a methods section needs, as tables and not as prose (owner, 24 Dec 2026). Engine
`crates/mzlab-feat/src/methods/sheets.rs` (`methods_sheets`, `methods_workbook`, `methods_tables`), workbook writer
`crates/mzlab-core/src/xlsx.rs`, command `mzlab-cli flow report RUNDIR --sheet BOOK.xlsx [--samples S.json]`
(`crates/mzlab-cli/src/flow_report.rs`). It is a command and not a Flow step: the compact list of the steps is
at its byte cap, and a run already writes the record the workbook is made from. The prose of
`report.methods@1` stays as it is.

## Site, app and CLI
- `--tables` (instead of `--sheet`) gives the same sheets as JSON, `methods-sheets/1` (`docs/schemi/`): `sheets` with `name` and
  `rows`, the first row being the header. A number stays a number, an empty cell is `null`.
- Site: `flow_methods_sheet` and `flow_methods_tables` of the `.wasm` `flowtab` (`run_methods.rs`, feature `flow_methods`), called by
  `worker-flow-package.js`. A module of its own: inside `flowtab` it goes over the cap (+7.4 %), inside `flowpkg` it is +31 %.
- App: route `flow/methods?op=sheet|tables` (`crates/mzlab-desktop/src/flow_methods.rs`), body = the packed `report.json` and `samples.json`.
- Page: `flow-button-methods.js`, in Export of a finished run, one block for each group. The table is the first sheet: a line for each
  step, the parameter with the name of its form, the value, the default, where the value comes from and its proof. The filters keep the
  values the user changed, the ones the plan set or the ones measured on the files. The engine starts when Export opens (`whenOpen` of `flow-button-steps.js`).
  Without the `run-report/2` of the run the button is off and says why. A table of another program has no run here, so no block.

## A methods text with only the numbers of the run
Engine `crates/mzlab-feat/src/methods/check.rs`. `facts(run, samples)` is Markdown: every parameter, the versions, the library files and the
rows at each level. `check(run, samples, written)` gives `methods-check/1`: `ok`, how many `numbers` it read and `unknown`, each number that is not in the
facts with its line. A word with a digit (a version, a hash, a file name) must be written as in the facts. `0.05` and `0.050` are one number.
The check says that a number is in the record, not that it stands beside the right parameter: the reader checks that.
- CLI: `flow report RUNDIR --facts` and `flow report RUNDIR --check TEXT.md [--samples S.json]`. A text with an unknown number gives exit 3 and the document
  under `report` of the `error/1`.
- Site: `flow_methods_facts`, `flow_methods_check` of `flowtab`. App: `flow/methods?op=facts|check` (the text is `text.md` in the pack).
- Assistant: tool `methods_text` (`flow/lazy/flow-llm-quality.js`). Without a text it returns the facts. A text that fails the check is not shown. One that passes
  is a card with "Save .md". Beside it, `series_qc` gives `series-qc/1` and the `ui_show` arguments that open the plots of the rows it names.

## Inputs
- `run`: the `run-report/2` record of the run. Another schema is `err.run_report.prov`.
- `samples` (optional): the `samples/1` of its files. Without it the role, time and condition columns stay empty.
- The `step/1` registry the run used, passed by the caller as text (`registry_json`), never read from a
  second table: it gives every parameter its default and its unit. The CLI passes `flow::steps()`, the page
  the descriptor lists it ships. Without it the default, source and unit columns stay empty.

## The two sheets of the results
A run that found transformation products gets them in front of the methods: whoever opens the workbook wants
the products first. Engine `crates/mzlab-feat/src/methods/results.rs` (`result_sheets`), from the `tptab/1` of
the run, the same bytes `table products` writes. No `tptab/1` (a run with no products, or a caller that has
none) and there is no sheet: the workbook is the seven of the methods.
1. **Products**: feature, m/z, RT, change, neutral and ion formula, mass error in ppm, status, kinship with the
   parent, what explains the row, files with a peak, largest area and height, time of the maximum, that time
   over the half-life of the parent, whether it is still rising at the last time, and the t0 and the blank. The
   codes of the block `tp/2` are written as words (`product`, `formed, not explained`, `probable`,
   `rule, MS2`), never as numbers.
2. **Kinetics (areas)**: one row per feature and one column per treated file of the run, with the area the run
   measured (0 = no peak in the file). The title has the time, the series when the run has two or more, and the
   replicate when two files share both. The t0 is a control, not a time of the course, so it has no column.

The structure of a product and its reactivity are not here yet: the structure of a generated hypothesis is
only its formula (#7768).

## The seven sheets of the methods
1. **Parameters**: step, step version, instance, algorithm, preset, parameter, file, value, unit, default,
   source, evidence. The source is `estimated from the data` when the step measured the value (the evidence
   is its proof) and `default` when the value is the one of the preset or of the descriptor. For any other
   value it is the `origin` of the record (`mzrun.md`): `changed by you` for a `--set` or an edit in the page,
   `set by the plan` for what the automatic plan or a template wrote. A record of an earlier version has no
   origin: `not the default`, or `no default` when the descriptor has none. A step whose files did not all use
   the same value (`by_file`) gets one row per file, with the file named.
2. **Files**: the data files with their type, size and SHA-256, and from the sample list the role, blank
   kind, time, series, replicate, polarity, matrix, batch, sample, concentration, injection order and date.
3. **Libraries**: the libraries and other lists the run read, each with its SHA-256.
4. **Versions**: engine name, version, commit, platform, target, `rustc`, lock fingerprint, plan fingerprint,
   results digest, total time, and one row per module with its SHA-256.
5. **Steps**: instance, step, version, algorithm, preset, state, seconds, memory, warnings, error key and the
   fingerprint of the parameters.
6. **Levels**: the rows counted at each identification level, the automatic ones apart from the decided ones.
7. **References**: the papers of every step and algorithm that ran, then the citation of mzLab.

Numbers stay numbers in the sheet; a cell the run has nothing for stays empty, never a placeholder.

## Rules
- The thresholds of the identification levels are parameters of `annot.level`, so they are already rows of
  the Parameters sheet; the Levels sheet counts rows and states nothing about them.
- Every column of a prediction keeps the `_pred` suffix of the engine that made it, and a number of the run
  stays the number of the run: the workbook rounds for the eye (six decimals on an m/z, three on a time) and
  rounds nothing else.
- The CLI finds the table of the products by the instance of the step `tp.link` in the record of the run
  (`lnk.mzfeat` for the template of `flow recipe`). The page finds the same table in the folder of the run or
  in the saved result and sends it only for the workbook: the app reads its products itself (`table.mzfeat` in
  the body of the route `flow/methods`), the worker of the site asks the module `table` for the `tptab/1` and
  gives it to `flowtab` (the fourth argument of the two `.wasm` exports).
- The workbook is the same bytes wherever it is written: the sheets are built once in Rust and the parts are
  stored by `zip::zip_stored` with a fixed date.
- Tests: `crates/mzlab-feat/src/methods/sheets_tests.rs` (where each value comes from, the join with the
  sample list, the parts of the workbook) and `crates/mzlab-cli/src/flow_report_tests.rs` (the file the command
  writes for a real run folder is the workbook of the engine with this registry, and every parameter row of
  that run knows where its value comes from), `tests/test_flow_methods_wasm.py` (`.wasm` = CLI),
  `crates/mzlab-desktop/tests/flow_methods.rs` (app = engine) and `tests_e2e/e2e_flow_methods.py` (the page: table, filters, the file saved = CLI).
