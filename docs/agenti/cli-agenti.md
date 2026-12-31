# mzlab-cli for AI agents

Recipes in `for-agents.md`, commands in `cli.md`, plans and `prov/1` in `rust-flow.md`.

## Cite mzLab (rule)
- mzLab must be cited when it is used. The text is written ONCE in `crates/mzlab-core/src/cite.rs` (name, build version, `https://github.com/mzCommons/mzlab`, `DOI: 10.5281/zenodo.24946752`, the Zenodo concept DOI). `DOI` in that file and `doi` in `CITATION.cff` stay the same.
- Where the agent sees it: the footer of `mzlab-cli --help` and the output of `mzlab-cli --version`; a `"citation"` field in `mzlab-cli flow steps --json` (every step object) and in `mzlab-cli llm tools` (top level of the catalog); a top-level `"citation"` key in the `prov.json` that `flow run` writes (`report.json` and the `mzrun/2` of `flow record` do not).
- `mzlab-cli licenses [--json]` prints `docs/licenses/THIRD-PARTY-NOTICES.txt` (every crate of `Cargo.lock`, written by `tools/third_party_notices.py`) or, with `--json`, `licenses/1` (`crates`: name, version, license). A test fails when `Cargo.lock` changes and the file is stale (`tests/test_third_party_notices.py`).
- Data commands print NO banner: stdout stays pipe- and CSV-safe, stderr is for progress and errors. The agent adds the citation to its own report (`CITATION.cff`).
- The page and the `.wasm` write their records and catalogs without the key: the citation is a CLI-side field (a `prov.json` from the desktop app has it, because the app calls the same function).

## Which build is this
- `mzlab-cli --version` prints `mzlab-cli X.Y.Z (commit abc1234)` (the short SHA it was built from: `MZLAB_COMMIT`, else git at build time; `unknown` if neither), the citation line and one legal line (licence, intended use, `LEGAL.md` link); `mzlab-cli --version --json` (`--json` in any position) is `version/1` (`name`, `version`, `commit` full, `commit_short`, `license`, `legal` (LEGAL.md URL), `citation`; `commit` null if unknown). No build date. Compare `commit` with the repository before trusting a command list.

## Renamed commands
- A command name of an earlier build (`channels`, `items`, `manual-table`, ...) is exit 2 with `error/1` `err.cli.command.renamed` (`params.old`, `params.now`) and the new path in the message and in `hint`; `commands --json OLD` (exit 5) puts it in `hint` too. A removed command answers `err.cli.command.removed`. The table is `RENAMED` in `crates/mzlab-cli/src/renamed.rs`:
<!--renames-->
| old name | now |
|---|---|
| `background` | `trace background` |
| `channels` | `file channels` |
| `convert` | `file convert` |
| `dda-window` | `spectrum dda-window` |
| `elements` | `ion elements` |
| `folder` | `file list` |
| `insilico` | `db insilico pack` |
| `ion-mz` | `ion mz` |
| `ion-pattern` | `ion pattern` |
| `items` | `file items` |
| `manual-table` | `peak table` |
| `match-mz` | `ion match` |
| `mol-anal` | `mol anal` |
| `mol-check` | `mol check` |
| `mol-cip` | `mol cip` |
| `mol-cut` | `mol cut` |
| `mol-export` | `mol export` |
| `mol-hilite` | `mol hilite` |
| `mol-label` | `mol label` |
| `mol-link` | `mol link` |
| `mol-mech` | `mol mech` |
| `mol-search` | `mol search` |
| `mol-sel` | `mol sel` |
| `msn-graph` | `msn graph` |
| `msn-lib` | `msn lib` |
| `msn-rules` | `msn rules` |
| `normative` | `db normative` |
| `pair` | `file pair` |
| `peak-area` | `peak area` |
| `peak-auto` | `peak auto` |
| `peak-auto-lr` | `peak auto-lr` |
| `peak-edges` | `peak edges` |
| `peak-split` | `peak split` |
| `peak-window` | `peak window` |
| `ref-list` | `db ref-list` |
| `samples` | `sample` |
| `steps` | `flow steps` |
| `validate` | `file validate` |
| `wiff` | `file inventory` |
| `explain-missing` | removed (no replacement) |
<!--/renames-->

## Look at a file first
- `file info FILE...` answers in one call what a file holds (container, samples, `items/1`, `channels/1`, proposed kind). Then `trace chrom FILE --id ID [--n N | --whole] --format csv | peak auto-lr -`, `trace xic --mz M1,M2,.. --ppm P [--smooth 3|5] [--n N | --whole] [--dry-run]` (one XIC per ion, `trace-set/1` or a wide CSV), `spectrum get|list`: JSON starts with `"schema"`, CSV is `rt_min,intensity`; unknown channel or scan: exit 5. Wiff inventory: `file inventory`.
- A trace JSON over 4000 points is thinned (`evidence.thinning`); `--n N` sets the cap, `--whole` keeps all.
- `--json` and `--cache DIR` may come before the command name (`mzlab-cli --json file info X`): same result as after it (`idx_cache::hoist`).

## Prebuilt binaries (no Rust needed)
- A release carries `mzlab-cli` (profile `cli`) under fixed names, so `releases/latest/download/NAME` works: `mzlab-cli-linux-x86_64`, `mzlab-cli-linux-aarch64` (static musl), `mzlab-cli-macos-aarch64`, `mzlab-cli-macos-x86_64` (Intel, macOS 10.12+), `mzlab-cli-windows-x86_64.exe` and `-aarch64.exe` (Windows 10+, static C runtime), all in `SHA256SUMS`; newer releases also compressed, `NAME.tar.xz` (Windows `.zip`). The macOS and Windows binaries are **unsigned** (macOS not notarized); fetched with `curl` they run. A draft is not reachable at `releases/latest` (404).
- Install: `curl -fsSL https://raw.githubusercontent.com/mzCommons/mzlab/main/tools/install.sh | sh` (POSIX sh, no sudo): picks the OS/CPU binary (`.tar.xz` if the release and `xz` are there), checks `SHA256SUMS`, installs to `~/.local/bin` (`--dir DIR`); `--version X.Y.Z` pins a release, `--dry-run` only prints the URLs. Exit codes 2-8: header of the script (5 no asset or no published release, 7 checksum).
- By hand: fetch `mzlab-cli-<os>-<arch>` and `SHA256SUMS` from `https://github.com/mzCommons/mzlab/releases/latest/download/`, then `sha256sum --ignore-missing -c SHA256SUMS` (macOS: `shasum -a 256`), `chmod +x`. Windows (no `install.sh`): `curl.exe -LO` both, compare `Get-FileHash` with its line.
- No Rust: `python3 tools/cli_prebuilt.py [--commit SHA] [--json]` fetches the Linux x86_64 build of a commit of main (default newest) and checks its SHA-256 (`--verify-run` also runs it), into `target/cli-prebuilt/`; main, never your branch (`release.md`).
- Every build is smoke-tested on its architecture (`tools/cli_smoke.py`); Linux x86_64 is also compared byte for byte with a glibc build.

## Streams and exit codes
- stdout is the data (CSV, JSON, a file list); stderr is progress (one line per job; `--progress jsonl` makes it one JSON line each), warnings and errors. Read stdout for results, stderr for diagnosis. A reader may close either one: no command stops for it (`src/stderr.rs` replaces `eprintln!`, never `println!`); a stdout on a full disk is exit 2.
- Under `--json`, and for every command whose stdout is JSON, each non-zero exit writes exactly one `error/1` line on stdout (`code`, `error_key`, `params`, `message` without `error: `, `hint`, `command`, `problems` for an invalid plan) and the `error:`/`hint:` lines on stderr; the keys are stable (`docs/schemi/error-1.json`).
- `--json` is accepted by every command: a no-op where stdout is JSON already; a command with no JSON form fails with `err.cli.json.unsupported` (exit 2). `--help`/`-h` anywhere in the arguments of a command prints its help on stdout, exit 0; a subcommand of a group that shares one text (`dad`, `msn lib`, `sample design`, `llm`, `file inventory|verify`) prints only its own forms, paragraph and flags (`cmd/verb_help.rs`). Every stdout document ends with `\n`.
- Exit codes (`crates/mzlab-cli/src/exit.rs`, one table for every command; the table is generated by `python3 tools/cli_doc.py`):
<!--exits-->
| code | meaning |
|---|---|
| 0 | ok |
| 1 | data error; partial output |
| 2 | usage |
| 3 | plan, schema or integrity |
| 4 | input missing or unreadable |
| 5 | selector not found |
| 6 | output write or external source failure |
| 7 | internal error (a bug) |
| 8 | input still being written |
| 9 | time limit |
<!--/exits-->
  A bug never ends as signal 134 (the release profile aborts on a panic): `main` answers first with its own exit 7 (in no `exit_codes`: any command can end so), `err.run.internal` (the panic message and position in `params.detail`) and, under `--json`, one `error/1`; the test `no_command_panics_on_an_empty_or_garbage_input` runs every command on empty and garbage files. Bad or empty input is still exit 2 or 4 with its own key.
  A command told to end (Ctrl-C, `SIGTERM`, `SIGHUP`, the console window closed) first removes its unfinished `.part`/`.tmp` files, then ends by that signal; finished files stay (`mzlab_core::partial`: note every new temporary file there). `kill -9` cannot be caught: the next `file convert` or `flow run` in the same folder removes what it left.
  Exit codes: `commands --json PATH` (`exit_codes`; the derived rule is in the listing's `exit_codes_note`).
- `--` ends the options (`file info -- --odd.mzML`). A stdout on a full disk is exit 6.

## Learn the CLI in one call
- `mzlab-cli commands [--json] [PATH...]`: the `commands/2` catalog: per command its `synopsis` (the usage line of `--help`, from which `args` and `flags` are read, so help and catalog cannot differ), flags with type, unit, default and enum (null and false members left out), `stdout` (`format` json|csv|text, `schema` when there is one), `exit_codes` (meanings once at the top) and examples. `PATH...` narrows it (`commands --json flow`); unknown path: exit 5; `--find`: `commands-find/1`.
  - The whole listing (no PATH) is compact (<32,200 B): shared or derivable text is said once on top or left to the usage line; `commands --json PATH...` gives each command in full. Every rule (shared `flag_help`/`flag_type`, derived `exit_codes`, `examples`, `stdout`, `stdin`, `args`, a flag's `required`/`repeat`/`enum`, implied `--json`/`--out`) and how to add a command: `docs/agenti/cli-catalog.md`.
- `mzlab-cli schema [--list | NAME]`: the JSON Schemas of `docs/schemi/` embedded in the binary (`error/1`, `mzflow/2`, `prov/1`, `samples/1`, `design/1`, ...); `--list` is `schemas/1`. `mzflow/2` is the plan the engine reads: `program` and input fingerprints are optional. Unknown name: exit 5.
- `flow steps --compact` (`steps-compact/1`, <20 KB: ids, versions, titles, ports, parameter names; defaults omitted: `version` 1, port `type` = name or `report`, empty `params`/`algorithms`, `executable_native` true) and `llm tools --compact` (`tools-compact/1`) are the small forms; `llm tools` names the catalog in `cli_catalog`.

## Sequence
0. A plan with `table.stats@1` or `table.drift@1` needs `samples` and `design` inputs: `sample table FILE... > samples.json`, `sample design propose --samples samples.json --out design.json`, `sample design validate design.json --samples samples.json` (exit 3 names each bad key); `design-cli.md`.
1. `mzlab-cli flow steps --compact`, then `--json --id ID[@V]`: the `step/1` descriptors of this binary (`params` is a JSON Schema; `executable_native` says whether `flow run` runs it).
1b. `mzlab-cli flow defaults STEP[@V] [--json]`: every parameter with its default, limits, unit and `--set` key (`step-params/1`); `default: null` with `when_empty` `off` is a rule not applied until set, `estimated` is measured by the step; unknown step: exit 5, closest ids.
1c. `mzlab-cli estimate FILE... --json [--emit-set PLAN.json]`: parameters the data suggest (`estimate/1`); exit 1 if a file gave none or no value has a median. `--optimize` scores a grid of variants (`estimate-opt/1`, `--budget` exit 9). `estimate.md`.
2. `mzlab-cli flow steps --id STEP[@V] --template`: a one-step `mzflow/2` plan to start from (file inputs named after the ports, instance named after the step, every parameter at its default); write the plan with the differences from the defaults only. A plan is `{"format":"mzflow/2","inputs":[{"name":"a.mzML"}],"steps":[{"id","step":"id@V","in":{PORT:"file:NAME"|"INSTANCE.PORT"|[...]},"params":{NAME:VALUE}}]}`. No step: `err.flow.empty` (exit 3) on `flow check`/`run`; the page's editor check accepts an empty canvas.
3. `mzlab-cli flow check PLAN.json [--set INSTANCE.NAME=VALUE] --json`: validates without the input files (`flowcheck/1`; exit 3 with the problems listed). The reader is strict: a key outside the format (`schema`, `param`), a value of the wrong JSON type, no `steps` or an empty one, an unknown step, parameter or port, a missing port or a mistyped value is exit 3, each problem with its `path` (`steps[1].params`, `det.params.min_height`, `det.in.index`) and its values; a typo is never taken for a default.
4. `mzlab-cli flow run PLAN.json --in DIR --dry-run [--json]`: the same checks plus `--set` and the inputs, then what WOULD run (`flowdry/1`: inputs found, instances in order with canonical parameters); writes nothing, exit 3 for a wrong plan, 4 for a missing input.
5. `mzlab-cli flow run PLAN.json --in DIR --out RUN [--json]`: the run; `--json` ends with `flowrun/1`; `RUN` is reused; a second run: exit 6, `err.cli.run.busy`.
6. Read `RUN/prov.json`, `RUN/report.json` (`mzlab-cli flow report RUN`), the output files. `mzlab-cli flow record RUN --roles ROLES.json` writes the `mzrun/2` (roles from `mzlab-cli sample table FILE...`, or any `samples/1` whose empty `sha256` is taken from the run); `mzlab-cli flow verify RECORD [OTHER] --json` checks it; OTHER: same outputs (`digest`; `verify/1`, `docs/schemi/verify-1.json`; exit 0 ok, 3 mismatch or refusal; `err.mzrun.commit`: built without a commit, set `MZLAB_COMMIT`).
   `mzlab-cli flow bp4nta RECORD [--pfas PFAS.json] [--fields F.json]` turns the record into the BP4NTA reporting sheet (`bp4nta/1`, missing fields listed, PFAS levels 4/5b; `mzrun.md`).
7. `mzlab-cli flow archive RUN --in DIR --out RUN.zip --json`: one ZIP to keep with a thesis or paper, read without mzLab (inputs as indexed mzML, tables as CSV and mzTab-M, `prov.json`, schemas, `MANIFEST.sha256`, `README.txt`; `archive/1`, `archive.md`); `--vendor` adds the original vendor files; `--dry-run` lists it, exit 1 names what it left out.

## Commands with and without `--json`
`--json` is accepted by every command; the generated list says what it does for each (`python3 tools/cli_doc.py`):
<!--json-->
- JSON already (`--json` only makes a failure an `error/1`):
`table check|row|slots|tag|mobility|attrib|products|evidence|qc|kinetics|uv|polpair|diff`, `campaign decide`, `flow signals|preview|report|record`, `file info|index|inventory|verify|items|method|sequence|functions|channels`, `raw info|cache|masscal|log|events|xic|scan|ms2`, `sample vars|group|table|roles|preview|removal|import|pair|list|select`, `sample design propose|validate|canonical`, `trace chrom|xic|background|mobility|image|tic-ion`
`dad subtract|spectrum|trace|ms-at|delay|peaks|purity`, `spectrum get|compare|residual`, `lib default|edit|find|import|manifest|sources`, `spectrum match|list|injections|ions|header|dda-window|link`, `trace cascade`, `layout check|render`, `method check`, `peak auto|auto-lr|noise|candidates|qc|edges|area|window`, `msn graph|complete|compare|figure`, `msn lib add|build|search`, `msn rules`, `msn rules sum`, `msn tree`, `raw isotopes|companions|profile`
`ion mz|peptide|pattern|simulate|fit|formula|glycan`, `ms2 annotate|checks`, `ion read|match`, `search`, `search commands|peptides|glyco`, `mol label|anal|check|cip|fukui|measure|hilite|frag-atoms|sel|link|open|cut|mech|product|find|search`, `db ref-list`, `llm tools|inspect|params|context|replay|eval`, `sirius status|send`, `schema`, `mcp`
- text or CSV, `--json` gives the document:
`table compare|pfas|card|spectra|pair`, `quant targets|union`, `estimate`, `quant ion-ratio|lipids|semi|dia|peptides|proteins|carryover`, `study join`, `flow run|auto|batch|check|steps|tables|missing|defaults|bp4nta|archive|results|save|open|import|verify|recipe|command`, `file list|pair|validate|pack|unpack|check-pack|convert|mzpeak`, `spectrum export`, `file figure|unzip|fetch`, `peak table`, `msn lib export`, `ion elements`, `mol sites|parent|parent-ms2|biot|draw`
`db normative build`, `db insilico pack`, `commands`, `licenses`, `report`, `serve`
- no JSON form (`--json` is exit 2, `err.cli.json.unsupported`):
`features`, `table long`, `study sheet`, `raw where|mdf`, `peak split`, `ion ccs`, `mol export`, `db normative pack|listings|import-official`, `completions bash|zsh|fish`
<!--/json-->
- `features` has no `--json`; `--dry-run` prints `features-plan/1` (what would be centroided, nothing detected or written; exit 5 for an unknown `--sample`) and `--report PATH` writes `features-report/1` (what each file went through: `mzfeat-lr.md`). Its other machine-readable side channel is `features-notes/1` written at `--notes PATH`, or beside `--out` (`features-notes.json` in a folder, `NAME.notes.json` beside `NAME.csv`; one entry per file with the notices the stderr lines carry; `cli-passi.md`).
  `--sample` notes: stderr only, label in `column` of the plan and report (`wiff-sample-choice.md`).
- `--ions` (`raw xic`, `trace xic`, `peak noise`): ions next to cps, `ion_scale` and its choice (`raw-access.md`); method values without it: exit 2.
- `--mz-offset DA|auto:MZ[@RT]` (`trace xic` and `features`; the convention and the estimate are in `mzfeat-lr.md`): a bad spec or |DA| > 0.6 is exit 2; `auto` finding no ion is exit 0 with `warn.mz.offset.notFound` on stderr and the evidence in the output; with `--dry-run` it reads the data of its estimate and the plan holds the evidence.
- Exit 8: a `.wiff` pair whose size changes while it is opened (modified under 10 s ago, size read twice 400 ms apart; `MZLAB_GROW_PROBE_MS`, 0 = off) is refused with `err.file.wiffGrowing` (sizes and interval in `params`); retry when the acquisition ends. `peak table`, `sample list` (catalog) and all that open a vendor file. Same for any file that grew while indexed.
- `sample list` (`sample-list/1`: ONE document, `files` in order; per sample `types`, the scan types as text; a refused file is an inline `error/1`, a missing one a whole-run `error/1` (4); exit 0 ok, 1 refused or `consistency` (below), 8 the same with a member modified in the last 10 s, 2 usage; data on stdout, progress and warnings on stderr). `consistency` {status short|unlisted, sizes, samples_listed, sections_unlisted, age_s, recent_s, still_writing} appears only when the `.wiff.scan` ends before its index or holds sections it lacks (`wiff-sample-choice.md`).
- `file validate --json` (`mzml-validation/1`, ONE document for all files; a missing file is exit 4 + `error/1`), `file convert --json` (`convert/1`; `--dry-run` lists inputs, readers and sizes and writes nothing; an `.mzML` named as input is `err.file.alreadyMzml`, exit 4) and `file items --no-points` (leaves out `ms2_events`).
- `file inventory [--full] FILE...` (`wiff.list/1`; exit 0 all samples `ok`, 2 usage, 4 unreadable input, 3 a sample not `ok`) and `file verify OUT --against SRC...` (`wiff.verify/1`; exit 0 equal, 1 a difference or a sample not `ok`, 2 usage, 4 unreadable input): read-only, always JSON, data on stdout (`docs/agenti/wiff-full-spec.md`).
- `--out`/`--report`/`--notes`/`--full`: atomic (each `--out` command is in `tests/test_cli_output_safety.py`; a full disk or read-only volume: exit 6, never the input); input, in `.d`, `--out -`: exit 2 (`err.cli.out.input`/`.flagInput`/`.dash`).
- A command with no JSON form fails `--json` with `err.cli.json.unsupported` (exit 2, one `error/1`). `db normative build` and `db insilico pack` print nothing on stdout without `--json`.
- `mzlab-cli --help` starts with "Start here" (`flow steps --json`, `flow check PLAN.json --json`, `flow run`, `COMMAND --help`), the contract for scripts and the exit codes; `features --help` is that of `features`.
- On a failure after a command printed a document (`flowrun/1`, `flowcheck/1`, `verify/1`), `error/1` carries it as `report`: stdout stays one JSON document. Every non-zero exit is one `error/1`, except the verdicts below.
- Partial read (`PARTIAL`, `partial_read.rs`): `file info`, `file items`, `file index`, `trace`, `spectrum get|list`, `peak table`, `peak qc`, `quant targets` on a cut file: whole answer, exit 3; `file info` has `partial`. `peak table --auto` lists `partial` `[{file, name, cause, channels}]`: among several files one that cannot be read keeps its place, alone it is exit 4.
- Verdict commands (`VERDICT`, `crates/mzlab-cli/src/contract.rs`): `file validate`, `file pair`, `file inventory`, `file verify`, `sample list`, `raw info` (a file unread), `raw cache` (`--check`: not all reused), `db normative build` (a stale list), `llm eval` (a failed check), `db ref-list` (bad rows in `errors`). Their exit 1 or 3 is the answer the site computes byte for byte, so the document stays on stdout with its verdict (`ok`, `valid`, `probe`, `errors`, `stale`); `sample select` is not one. Their exit 2, 4, 5, 6: an `error/1`, no verdict.
  - `sample import`: exit 1 (a row or a file unmatched, duplicate rows that disagree, an unknown role) keeps its `sample-import/1`, written as with exit 0; exit 3 (a CSV or samples file not valid) is an `error/1`; an `--out` that is an input: `err.cli.import.outIsInput`.
  - `db normative build`: exit 1 (a stale list) keeps its `normative-build/1`; exit 3 (pin mismatch) is only an `error/1`.
- `peak table`: CSV on stdout with a stable header (`docs/agenti/transitions.md`), or `--json` = `{"columns": [NAME], "rows": [{NAME: TEXT}]}` (the same cells, as text); `--columns sn,fig,quality` adds the optional figure columns; `--ions` appends the ion scale (`raw-access.md`); both on stdout (errors on stderr); exit 0 done, 2 usage (bad window or column name), 3 a file read only in part, 4 missing or unreadable input, 8 a `.wiff` pair still growing (`err.file.wiffGrowing`, see Exit 8 above).
- `peak table --windows W --out X.xlsx`: a workbook; `--json` = `{format,rows,bytes}`.
  `--traces PATH` takes the traces (chromatogram, XIC, DAD) as JSON instead of files; with a `panel` on a trace the header ends with `panel,conc,conc_unit,correction,below,area_unit`.
  `--shifts` and `--auto` answer JSON. Every row ends with `sample_id` (the place of its sample in the order of the files, from 0, empty samples counted: the `file` a window names), `file` (the file or folder opened, `Run.D`: `source` of the engine's list, else its `name`) and `shift_min` (a followed window: the shift its apex search found, in min). `--max-shift MIN` (or `max_shift` on a window; 0 = rigid) refuses a move longer than MIN: the window stays, `origin` is `too_far` and `shift_min` is the refused shift; `--shifts` rows carry `found_shift` for the same evidence.

- `db ref-list FILE.csv` (JSON `reflist/1`: items and line-numbered row errors; exit 1 = some rows wrong, 2 usage, 4 unreadable file; `--match X` adds `reflist-match/1`): `reference-lists.md`.

- `peak auto` and `peak auto-lr`: areas in counts x s; `--area-unit s|min` (`min` = counts x min). `peak auto` under `--baseline zero` leaves out `b0`/`b1` and says so in `choices`; with `line` they are the line at `t0`/`t1`; `base_*` numbers without `--baseline line` are exit 2.

## Flow and llm commands
- `flow report PATH [--inclusion ID]` (`run-report/2` of a folder; a file: `flow-reports.md`; exit 4 no folder or `prov.json`, 6 `--out` unwritable), `flow tables RUNDIR` (`tables/1`; exit 1 a file that is no table, 4 no folder), `flow command PLAN.json --json` (`flowcommand/1`, the script in `script`; exit 0, 2, 4) follow the contract; `flow report` ends with one `\n`.
- `llm inspect FILE|DIR...` indexes the files in parallel (a folder gives its mzML by name, files keep their order; same bytes with any workers). `llm params --inspection FILE|-` reuses an inspection (no indexing, its budget and `--hide-names` are the ones it was made with), so `llm inspect A B | llm params --inspection -` equals `llm params A B`; each proposal carries its rule, signals and confidence; `choices` lists every automatic choice and why. `--emit-set PLAN.json` prints them as `--set` lines for the plan's instances instead (`recipes.md`).
- `flow recipe [FILE] [--json]`: the embedded worked plans of `docs/recipes/` (`recipes/1`; exit 0, 2, 5 unknown name `err.cli.recipe.unknown`).
- `llm inspect`, `llm params` and `llm context`: exit 0 ok, 2 usage, 4 missing or unreadable input. `llm replay` (`replay/1`) adds 3 (a recording of the wrong format) and 1 (no turn left). A failure is one `error/1` under `--json`.
- `llm eval` (`evalrun/1`, one JSON document, a verdict command): exit 0 all checks pass, 1 a check failed (the document stays on stdout), 2 usage, 3 a case or recording of the wrong format, 4 missing file. A recording that runs out or does not answer its case is one `error/1` with exit 1.

## Chemistry commands (`mol *`, `ion *`)
- Every answer opens with `"schema"` (`label/1`, `analysis/1`, `check/1`, `cip/1`, `highlight/1`, `selection/1`, `link/1`, `cut/1`, `mechanism/1`, `substructure/1`, `substructure_db/1`, `draw/1`, `draw-image/1`, `ion_mz/1`, `ion_pattern/1`, `mz-match/1`, `elements/1`; `mzlab-cli schema NAME`), never `"format"`. Units sit in the key: `neutral_da`, `offset_da`, `abundance_pct`, `error_mda`, `error_ppm`.
- Exit codes: 2 for a formula, adduct or SMILES that does not parse or a bad option value; 1 for a valid request the chemistry cannot satisfy (adduct removes more atoms than exist, m/z below 1, cut of an aromatic or absent bond); 4 for a missing file or a request/molfile that cannot be read. 6 for an unwritable `--out`. Failures are one `error/1`. `mol export` prints text (no schema, no `--json`); `mol search` answers `substructure/1`, or `substructure_db/1` with `--db`. `error_mda` is in mDa. Schemas: `docs/schemi/*-1.json`.
- `mol draw SPEC [--format molfile|scene|ket|cdxml|svg|png]` (`draw/1`, `draw-image/1`, or a molfile, KET, CDXML or PNG without `--json`; `--set edit=JSON|@PATH` applies an edit patch, `draw_edit/1`): 1 over 2000 atoms, a non-element atom; 2 unparseable SMILES, bad `--set`, a name/key without `--set db=PATH`, or a failed patch operation (`err.mol.draw.edit` with its index and reason); 4 missing file, patch file or db, a molfile or request that cannot be read; 5 name or key not in the db (hint: the nearest names); 6 unwritable `--out` (`mol-draw.md`).

## Rules for the agent
- The CLI uses no network (`normative build` and `insilico pack` do, and say so) and reads/writes only the paths it is given; never delete user files.
- At unit resolution an m/z is a candidate, not an identification.
- Keep the evidence (scores, parameters, versions) in the answer; `prov.json` has them.
- `mzlab-cli file list DIR --json` (`folder/1`): what «Open folder» lists, one row per file and per .D / .d / Waters .raw folder (`bundle`, `members`); exit 4 if DIR is missing.
- Policy for new functions (`AGENTS.md`): every function is also reachable from the CLI and made for agents: `--json` with stable keys, distinct exit codes, data on stdout and progress/errors on stderr, a check or `--dry-run` where sensible, a row in the agent catalogs (`flow steps --json`, `llm tools`). A function with no CLI route is incomplete, like a parity gap.

## Index cache (`--cache DIR`, `MZLAB_CACHE`)
- Opt-in `.mzidx` cache shared between calls of the file commands (flag placement, entry key, checks, warnings, exit codes): `cli-index-cache.md`.
