# The methods workbook of a run (`flow report --sheet`)

What a methods section needs, as tables and not as prose (owner, 24 Dec 2026). Engine
`crates/mzlab-feat/src/methods/sheets.rs` (`methods_sheets`, `methods_workbook`), workbook writer
`crates/mzlab-core/src/xlsx.rs`, command `mzlab-cli flow report RUNDIR --sheet BOOK.xlsx [--samples S.json]`
(`crates/mzlab-cli/src/flow_report.rs`). It is a command and not a Flow step: the compact list of the steps is
at its byte cap, and a run already writes the record the workbook is made from. The prose of
`report.methods@1` stays as it is.

The browser export and the route of the app come with the download control of the Flow page (#7794), which
also picks the `.wasm` module: inside `flowtab` the workbook costs about 43 kB and takes that module over its
cap, and `flowpkg` would need a cap 22 % above its own, more than the 10 % a new function may raise
(`wasm-caps.md`). Whoever adds it measures the module and sets the cap in the same PR.

## Inputs
- `run`: the `run-report/2` record of the run. Another schema is `err.run_report.prov`.
- `samples` (optional): the `samples/1` of its files. Without it the role, time and condition columns stay empty.
- The `step/1` registry the run used, passed by the caller as text (`registry_json`), never read from a
  second table: it gives every parameter its default and its unit. The CLI passes `flow::steps()`, the page
  the descriptor lists it ships. Without it the default, source and unit columns stay empty.

## The seven sheets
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
- The workbook is the same bytes wherever it is written: the sheets are built once in Rust and the parts are
  stored by `zip::zip_stored` with a fixed date.
- Tests: `crates/mzlab-feat/src/methods/sheets_tests.rs` (where each value comes from, the join with the
  sample list, the parts of the workbook) and `crates/mzlab-cli/src/flow_report_tests.rs` (the file the command
  writes for a real run folder is the workbook of the engine with this registry, and every parameter row of
  that run knows where its value comes from).
