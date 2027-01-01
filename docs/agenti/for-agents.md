# mzLab for external agents (`mzlab-cli`): install `tools/install.sh` (prebuilt) or build `cargo build --profile cli -p mzlab-cli` (`target/cli/`), never `--release` (size-optimised, for the `.wasm`)

Before writing any script, ask the CLI: `mzlab-cli commands --find TASK WORDS --json` (`commands-find/1`: the top five commands and Flow steps, each with a one-line `example`, `see_also` and, where a loop of calls has a one-call equivalent, `bulk`). If you are about to call one command once per file, ion or trace, or to write Python for a table, a filter or a figure, look here first:

| task | one call |
|---|---|
| what a folder holds | `file list DIR --json`; per `.wiff` sample: `file inventory`, `sample list` |
| convert with sample names | `sample list FILE --json` (numbers and names), then `file convert FILE... --out DIR --sample LIST --json`: one `NAME-ID.mzML` per sample |
| write mzPeak or MS/MS as MGF; repair an mzML | `file mzpeak\|mgf\|mzml FILE... --out DIR --json` (`mzpeak-write/1`): from mzML or raw files (`mzml`: an mzML) |
| roles (blank, QC, standard, dark control, time) | `sample table FILE... > samples.json` (`tp.dig_lr`/`tp.link` take the role of a file's name when the samples lack it, logged on stderr; preview: `sample pair samples.json FILE...`); roles and names from a lab CSV: `sample import META.csv DIR --dry-run`, then without it; design: `sample design propose`; a plan whose step has no `samples` input fails `flow check`/`flow run` (exit 3) with a hint naming these commands |
| profile or centroid, ion counts, m/z grid, mass offset of a file | `raw info FILE... [--offset-ion MZ@RT]` (`raw-info/1`); cache: `raw cache FILE... --cache DIR`; lock mass: `raw masscal FILE`; instrument log (pressure, spray voltage): `raw log FILE --series ID`; its messages: `raw events FILE` |
| peaks sit a fraction of a Da off (mass shift, m/z calibration), or the UV trace lags the MS | m/z: `trace xic`, `raw xic` or `features` with `--mz-offset DA\|auto:MZ@RT` (measured per file on a known ion; evidence: `raw info FILE --offset-ion MZ@RT`); many files and polarities: `quant targets --offset auto`; UV against MS: `dad delay FILE` (evidence) then `--offset MIN` of `dad ms-at` / `dad peaks` |
| is there a peak at this m/z and time, in each file (verdict, rule, upper limit); its time course per series | `raw xic FILE... --mz LIST --rt A,B` (`raw-xic/1`); `--ions`: ions next to cps (factor: method dwell, `--set`, else 1 / quantum); `raw profile ... --samples S.json` (`shape` per series) |
| what is in a window's spectrum and not in the background (net per bin, ratio, verdict) | `raw scan FILE... --rt A,B` (`raw-scan/1`), `--bin 0.1`, `--top N`, `--full DIR`; or `spectrum get --minus-rt A,B,C,D` |
| MS2 by precursor (list, spectrum, XIC), scans with a fragment | `raw ms2 list\|spectrum\|xic\|find FILE` (`raw-ms2/1`) |
| where an m/z is, per file (apex, MS2) | `raw where FILE... --mz X` (`raw-where/1`) |
| do M+1 and M+2 fit this formula, within counting error (observed ratios with sigma, z score, carbon range, interference) | `raw isotopes FILE... --mz M --rt A,B [--formula F --adduct A] [--figure PATH]` (`raw-isotopes/1`; `--figure` SVG); pattern alone: `ion pattern`; vs a spectrum: `ion fit` |
| which masses rise and fall with this one (adducts, losses) | `raw companions FILE... --mz M --rt A,B` (`raw-companions/1`) |
| which formulas fit this exact m/z, from the raw spectrum (centroid, S/N cut, M+1/M, minimum fit) | `ion formula MZ --spectrum F [--ms2 F] --set cent=max --set sn=3` (`prep` names what was applied) |
| which noise floor, minimum height, ppm or RT tolerance fit my files (before choosing a threshold) | `estimate FILE... --axis da\|ppm --emit-set PLAN.json` (`estimate/1`: median, range, evidence, the `--set` lines); limits: `flow defaults STEP` |
| which centwave `peak_width_s` or `tp.dig_lr` `rt_min` (end of the dead volume) fit my files | `estimate FILE... --emit-set PLAN.json`: `peak_width_s` is half to twice the median FWHM in seconds (instances with `algorithm` centwave only), `rt_min` is the dead time (unit axis); `skipped` says why a line is missing |
| do my files drift in retention time, should I turn on `rt_warp` | `estimate FILE... --json`: `drift` (per file: matched anchors, shifts) and the `rt_warp=piecewise` lines in `params`; nothing is applied |
| how high is the blank per m/z band (a noisy low-mass region) | `estimate FILE... --samples SAMPLES.json --json`: `blank` (per band: median over the blank files, range, `vs_typical`; roles from the file or the names); evidence only |
| do my unit-resolution files need the `nominal` profile (low-mass products lost, one ion in two rows) | `estimate FILE... --axis da --json`: `hints` names `--set detect.preset=nominal` with the shares behind it (`files[].nominal`); `features --report` adds `nominal_hint`; nothing is applied |
| which features appear in both polarities ([M+H]+ with [M-H]-, by neutral mass and RT; acids) | `table pair POS NEG --json` or Flow step `features.pair` (`pair/1`); `polarity-pair.md` |
| one target list from the feature tables of several series (conditions, replicates, polarities) | `quant union` or Flow step `features.union` (`union/1`); then `quant targets` over every file |
| is this MS2 spectrum credible: how many scans and ions it rests on | `spectrum get FILE --rt A,B --ms-level 2 --sum`: `evidence.sum` (scans, cps, ions from the fill time each scan states, quantum; `--fill-ms T` overrides it or supplies a missing one); the mean of a window hints at it |
| the ions of a direct infusion | `spectrum ions FILE`: a row per ion with its mean, scans, RSD, charge, isotope (`spectrum-ions/1`); FIA: `spectrum injections` |
| the spectrum of a chromatographic peak of a product ion, background of both sides subtracted (window found for you) | `spectrum get FILE --rt A,B --ms-level 2 --precursor MZ --peak auto [--set factor=2,side_min=0.3,gap_min=0.05,tol_ppm=5]`: at any level (unit, profile, high resolution); `evidence.peak` (apex, FWHM, window, sides, background, `cell`, `n_scans`, `total_ions`, verdict); no apex: verdict `no_apex`, no points |
| a fragment of unit-resolution (or HR profile) data split between two integers (106.7 and 107.0): one nominal-mass bin per ion, with the m/z offset taken off first | `spectrum get FILE --rt A,B --bin nominal [--mz-offset DA\|auto:MZ@RT]` (`spectrum-bins/1`: `bin`, centre of mass `mz`, `counts`, `points`; the rule and the offset are in the document and on stderr); `--bin 0.1` for tenths; also with `--minus BLANK` (both sides binned, then subtracted: no residue at the wrong bin) and `--sum` |
| non-targeted feature table | `features FILE... --out table.csv`, or a plan `index.mzidx` → `features.detect` → `features.align` → `features.gapfill` |
| feature table of MRM files, no list needed | Flow step `features.mrm`, or `flow auto` / `flow batch` on the files |
| target list of SIM ions / SRM transitions, area and S/N in every file | Flow step `chrom.transitions` (parameter `transitions` = CSV `name;q1;q3;...`) |
| every peak of every channel of every file | `peak table FILE... --auto` (all files); hand windows: `--windows W` (the `--auto --out W.json` object or a list; none: exit 3 `err.manint.windows`) |
| list of targets (m/z + RT window) in many full-scan files: area, S/N, state per file and target | `quant targets FILE... --targets T.csv --json` (`quant-targets/1`; `--ions` adds area, height and S/N in ions with each file's factor); never one `peak auto-lr` per target and file; one list for many series: `quant union` |
| a `.wiff` holding several samples (which ones, how to choose, one column per sample) | `sample list FILE --json` for the ids, then `quant targets --sample LIST` or `features --sample LIST`; without `--sample` the first sample is read and stderr says so |
| RT drift between files | `trace xic`, `features` `--rt-ref MZ@RT` |
| an internal standard or a known ion along a series: RT drift, area CV, ppm error, sample/blank ratio | `peak qc FILE... --mz M --rt MIN [--ppm P \| --da D] [--ratio]` (`qaqc/1`; roles from the names or `--roles`) |
| XICs of many ions or of every mass of a range (never one call per mass), then their peaks | `trace xic FILE --mz M1,M2,...` (no window: that of the file, 5 ppm on centroids, the width of the peaks on a profile, 0.5 Da at unit resolution) or `--sweep LO:HI:STEP --da 0.3 --out F.json` per file (`raw xic` for a verdict per file and mass), then `peak table --traces A.json --traces B.json --auto`; the trace in ions too: `trace xic ... --ions` (`--scan-type`, `--set dwell_ms=..`), and `peak noise TRACE.csv --ions` for its S/N in ions; the whole table in ions: `peak table --traces ... --windows W --ions` |
| is this peak real, detected or only integrated (forced), a peak in a blank, which S/N | the `state` word: `quant targets` (column and log `decisions`), `peak table FILE... --auto` (`state` beside `sn`) or `--windows ... --columns state`, `raw xic` (verdict, ion counts), `chrom.transitions`; vocabulary `value-states.md` |
| a target list in every file; weak noise peaks forced in blanks or matrix (state `detected`/`forced`/`absent`, S/N and shape gates) | `quant targets --targets T FILE... --blank-pattern 'blank*' --min-sn 5 --set min_half=3 --log log.json`; the log `decisions` lists the evidence of every forced row |
| how well a sample's MS2 matches a standard's, ions matched and left over, collision energies | `spectrum compare FILE [FILE_B] --a-rt MIN --b-rt MIN --a-precursor MZ [--a-mz-offset DA|auto:MZ[@RT]] [--b-mz-offset ..] [--set tol=DA,ce_tol=EV]` (`spectrum-compare/1`: `cosine`, `matched` with both intensities, `only_a`, `only_b`, `ce` of each, a warning when they differ, `mz_offset_da` of each side) |
| what compound a MS2 spectrum is, from spectral libraries (`.mzlib`), with entropy and cosine, matched peaks and the library peaks | `spectrum match FILE (--rt MIN \| --scan NO) --lib PATH... [--mode exact\|analog] [--set tol=T,tol_unit=ppm|da,frag_da=F,top=15,analogs=false]` or `--spectrum SPEC.json` (`libmatch/1`: `compounds[]` best first, each with `spectra[]` and the `pairs` a mirror plot draws; `confidence` is null: the level is `annot.level`); site tab = app = CLI bytes |
| one spectrum as MGF, MSP, MassBank record, SIRIUS `.ms` or AMDIS library | `spectrum export FILE --format mgf|msp|massbank|sirius|amdis (--rt MIN | --scan NO) [--adduct A] [--set N=V]` or `--spectrum SPEC.json` (sirius also `{features}`); `--json`: `spectrum-export/1` (`text`, `adduct.source`, `errors`, `warnings`); `--options [FILE]`: adducts, MassBank type; site = app bytes; an unchosen adduct is the polarity's, said; exit 1: incomplete record |
| blank threshold, replicates, QC CV; drop what a blank (carryover, contaminant, matrix blank) also shows | Flow step `table.filter` (`blank_ratio`, `blank_subtract`, ... `counts.blank` says how many it dropped); by ratio: `table compare`; flag them on an inclusion list: `export.inclusion` with `table` and `samples`; one spectrum: `spectrum get --minus`; `features` says on stderr when file names look like blanks |
| PFAS evidence for a feature table (formula, m/C, MD/C, diagnostic fragments, losses, CF2 ladder in MS2) | `mzlab-cli table pfas TABLE --ms2 FILE.mzML --json` (`pfas/1`; `--dry-run` = `pfas-plan/1`); levels: `flow bp4nta REC --pfas P` |
| which features rise and fall, only rise, only fall or stay background in a time course, with tmax and t1/2, max/T0, max/blank, treated/dark | Flow step `table.kinetic_class` (`mzlab-cli flow run PLAN --out RUN --set k.factor=3`): `kinetic-class/1`, one class per feature and condition, no row removed |
| everything one feature of a `.mzfeat` knows (summaries, identity, a cell per file), its XIC in every file, MS1 at the apex, MS2 | `table row T.mzfeat --id N [--traces --index DIR]`: `row/2`, then `row_traces/2` on the next line (`schema row/2`); `--id 3,1,2|all --traces --index DIR --out T.mztraces`: the `row_traces_set/1` file a phone reads (`schema row_traces_set`); id not in the table: exit 5 |
| Row MS2, also by hand | `features.ms2_link`; `spectrum link` |
| which parts of one feature (structure, XIC, kinetics, MS2, isotopes, UV, SIM) the table already has, and what fills the rest | `table slots T.mzfeat --id N`: `feature-slots/1`, per slot `state`, `source` or `fill`. UV spectrum, blank, co-elution: `table uv` |
| correlated ions, isotopes, adducts of one compound | Flow step `features.group`; one ion: `ion pattern`, `ion match`; HR charges: `spectrum get --deconvolve` |
| centroid profile spectra | Flow step `spectra.centroid` |
| products of a parent, unit resolution (kinetics) | Flow step `tp.dig_lr`: ONE run over the whole series (all files); other settings: rerun with `--set` (cached) |
| kinetic LR campaign: names, roles, targets, products per condition | the 9-call recipe of `recipes.md`; the plan: `flow recipe kinetic-lr` |
| a whole TP study (A direct, class, suspect, union with origin, kinetics) as one plan | `flow recipe tp-study` (`recipes.md`); also the "TP study" template of the Flow tab |
| hypotheses of the products, up to 3 generations, your own rule file | Flow step `tp.generate` (as a table: `tp.suspects`; `--set g.max_steps=3`, `rules` port, `max_per_generation`, `generation_log`; `mzfeat-tp.md`) |
| BioTransformer: input file of the parent, its output as hypotheses with provenance | `mol biot SPEC`, `mol biot OUT.csv`, then `tp.generate` `imported` input (`biotransformer.md`) |
| a compound by name, synonym, formula or mass (pesticides, pharmaceuticals, contaminants) | `mol find dimethomorph`; with your own saved compounds `mol find NAME --user mine.csv` (each hit has a `level`) |
| structure picture (SVG, PNG, CDXML, KET, molfile) | `mol draw SMILES --format svg --out a.svg`; pathway: Flow step `tp.network` |
| calibration curve, LOD, LOQ | Flow step `quant.curve` |
| rough concentration and interval of each feature from my standards (lipids: `quant lipids`) | `quant semi TABLE.mzfeat --standards S.csv` or Flow step `quant.semi_estimate` (`docs/agenti/semiquant.md`) |
| first-order rate constant k of a time series, with UV injection check | Flow step `quant.kinetics` (`docs/agenti/kinetics-series.md`) |
| export | `export.table_csv`, `export.mztab`, `export.annotations`, `export.fbmn_bundle` (steps); `peak table --columns sn,fig,quality` |
| provenance | `flow record RUN --roles roles.json`, `flow verify`, `flow bp4nta` (BP4NTA); `prov.json` is in every run; one ZIP to keep: `flow archive RUN --out a.zip` |

A Flow step runs from the shell too: `mzlab-cli flow steps --id ID --template > plan.json`, edit, `flow check plan.json --json`, `flow run plan.json --in DIR --out RUN`.


For an agent running on the user's computer (Claude Code, Claude Cowork or others) and using mzLab without the page: it prepares an `mzflow/2` plan, checks it, runs it and reads the results with `mzlab-cli`. Build with `--profile cli` (first line). Full command rules: `cli.md`; plans and `prov/1`: `rust-flow.md`; `step/1` steps: `rust-step.md`. Choices and open proposals: `llm-choices.md`.

## Installation
- Linux (x86_64, aarch64; static, any distro), macOS (arm64, Intel) and 64-bit Windows 10+, unsigned outside Linux: every published release carries a prebuilt `mzlab-cli` and `SHA256SUMS`. Install in one line, no sudo, checked against `SHA256SUMS` before it is copied: `curl -fsSL https://raw.githubusercontent.com/mzCommons/mzlab/main/tools/install.sh | sh` (writes `~/.local/bin/mzlab-cli`, prints its `--version`; `sh -s -- --dir DIR`, `--version X.Y.Z`, `--dry-run`; exit codes and manual fetch: `cli-agenti.md`, "Prebuilt binaries").
- Any other system, no published release yet (exit 5), or a build of your own commit: from source with Rust, `cargo build --profile cli -p mzlab-cli` (binary `target/cli/mzlab-cli`; or `cargo install --path crates/mzlab-cli --profile cli` to put it in the PATH). The same CLI compiles for `wasm32-wasip1` and runs a plan under node with `tools/wasi_run.mjs`.

## Recommended sequence
0. **Learn the CLI**: `mzlab-cli commands --find TASK WORDS --json` (the commands and steps for a task), `mzlab-cli commands --json` (every command, flag, output schema, exit code), `mzlab-cli schema NAME` (any JSON Schema), `mzlab-cli flow steps --compact` (the steps in a few KB).
1. **Steps and parameters**: `mzlab-cli flow steps --json [--id ID]` prints the `step/1` descriptors of the binary you will use, with `executable_native`; the same `step/1` are in `docs/schemi/steps-1.json`, `steps-attributio-1.json`, `steps-tabui-1.json`, `steps-cli-1.json` (one JSON line per step; `params` is a JSON Schema with `default`, `minimum`, `maximum`, `enum`). A step without a native executor (list `BUCHI`, see `cli-passi.md`) makes the plan be rejected with `err.flow.step.native`.
2. **Plan**: an `mzflow/2` file with `inputs` (file names) and `flow steps` (`id` of the instance, `step` = `id@version`, `in` = `file:NAME` or `instance.port`, optional `algorithm`, `preset`, `params` with only the differences from the default).
3. **Check without writing**: `mzlab-cli flow check PLAN.json [--set ...] --json` checks the plan without the inputs (`flowcheck/1`, code 3 with the problems); `mzlab-cli flow run PLAN.json --in FOLDER --dry-run` checks plan, `--set` and inputs and prints the inputs found and the instances in order with the canonical parameters; code 3 = invalid plan (one `instance.port:key` line per problem on stderr), 4 = missing input; with `--json` on stdout `flowdry/1`.
4. **Run**: `mzlab-cli flow run PLAN.json --in FOLDER --out RUN [--set INSTANCE.NAME=VALUE ...] [--workers N]`; progress on stderr, one line per job (`--progress jsonl`: one JSON line per job).
5. **Outcome**: with `--json` on stdout `flowrun/1` (status, times and SHA-256 of the files of each instance) or `error/1` (`error_key`, `params`, `hint`); exit code 0 all done, 1 some instance in error (the other outputs are written), 2 wrong usage, 3 invalid plan, 4 missing input or different SHA-256.
6. **Results**: in `RUN` one file per port (`<instance>.<ext>`), `plan.json` (canonical plan with the `--set`), `prov.json` (`prov/1`) and `report.json` (`run-report/2`: status, times and parameters of each instance); `mzlab-cli flow report RUN` rewrites the `run-report/2`. `mzlab-cli flow tables RUN --json` lists its feature tables, one `tables/1` entry per `.mzfeat` (rows, files, polarity, the step that made it).
7. **Fix**: rerun in the same `RUN` with other `--set`: the cache redoes only the steps that change (`cached` in `prov/1`); `--fresh` redoes everything.

**Loop hint**: the 10th `peak auto-lr`, or `flow run` of a plan with `tp.dig_lr`, from one parent process (a script or shell loop) prints `note.cli.repeat.targets` or `note.cli.repeat.dig` on stderr once, naming the one call (`quant targets`, one Dig run); stdout and exit code never change.
The count is a file per parent and command in the temp folder (`MZLAB_STATE_DIR`; atomic appends; a pause over 10 min starts again; a day-old file is swept).
The parent is tagged by id and start time: `/proc` on Unix, the process creation time on Windows (`repeat_hint_win.rs`); elsewhere there is no tag and no hint.
`MZLAB_NO_HINTS` set to any value silences it (`repeat_hint.rs`, tests `repeat_hint_tests.rs`, `tests/repeat_hint.rs`).

The same hint (`note.cli.repeat.xic`, `note.cli.repeat.rawxic`) comes at the 10th one-mass `trace xic` or `raw xic` of a loop and names `--mz M1,M2,...` / `--sweep LO:HI:STEP` (a list or a sweep is never counted).

Plans run one by one have a family each (`Rule::steps`, first match wins, `tp.dig_lr` first), counted apart:
`quant.targets` (`quant targets FILE... --targets T.csv`, key `targets`),
`chrom.transitions` (`peak table FILE... --auto`, `note.cli.repeat.peaks`),
`features.detect`/`features.table`/`features.align` (one `flow run PLAN --in FOLDER`, or `features FILE...`, `note.cli.repeat.features`),
`convert.mzml`/`import.raw`/`spectra.centroid` (`file convert INPUT... --out FOLDER`, `note.cli.repeat.convert`).
A plan of no family is never counted. To add a family: a `Rule` with its `steps`, its lang key and context line, and a case in `tests/repeat_hint.rs`.

## Six chains (tested)
Chains 1-5 follow; the sixth, a whole kinetic LR campaign from vendor files to the kinetics per condition, is `recipes.md` (test: `crates/mzlab-cli/src/workflow_kinetic_tests.rs`). Each chain is a test on synthetic data in `crates/mzlab-cli/src/workflow_tests.rs` or that file: every call exits 0 and the call count below is asserted. Add `--cache DIR` (or `MZLAB_CACHE`) to the file commands of a chain that reads the same files twice; `file index FILE...` builds the indexes first (`cli-index-cache.md`).
1. Unknown folder to a CSV (7 calls): `file list DIR --json`; `llm inspect DIR > inspection.json`; `llm params --inspection inspection.json`; `flow steps --compact`; `sample table FILE... > samples.json`; `flow check PLAN.json --json`; `flow run PLAN.json --in DIR --out RUN --json` (the plan ends with `export.table_csv@1`).
2. Reproducible run (5): `sample table FILE... > roles.json`; `flow check PLAN.json`; `flow run PLAN.json --in DIR --out RUN`; `flow record RUN --roles roles.json --out RUN/run.mzrun.json`; `flow verify RUN/run.mzrun.json --json`.
3. Trace to peaks (3): `file channels FILE` (take the `id`); `trace chrom FILE --id ID --format csv > trace.csv`; `peak auto-lr trace.csv`. Areas in a series: trust `peak table --windows W --columns state,engine` (`area_pos` = auto-lr `area`, `sn_engine` = `sn`; `area` there is signed, `snr` its own S/N; `--json` `definitions`).
4. Statistics (5): `sample table FILE... > samples.json`; `sample design propose --samples samples.json --out design.json`; `sample design validate design.json --samples samples.json`; `flow check PLAN.json`; `flow run PLAN.json --in DIR --out RUN` (a `table.stats@1` plan with the `table`, `samples` and `design` inputs).
5. Vendor folder triage (5): `file list DIR --json`; `sample list FILE... --json`; `file convert FILE... --out OUT --dry-run --json`; `file convert FILE... --out OUT --json`; `file validate OUT/*.mzML --json`. For a `.wiff`, `file pair FILE --json` comes after the listing and `sample select FILE --sample LIST --json` before the conversion.

## Example (the basic chain on mzML files)
```json
{"format":"mzflow/2","inputs":[{"name":"s_t000.mzML","type":"raw"},{"name":"s_t010.mzML","type":"raw"},{"name":"s_t030.mzML","type":"raw"}],"steps":[
{"id":"idx","step":"index.mzidx@1","in":{"source":["file:s_t000.mzML","file:s_t010.mzML","file:s_t030.mzML"]}},
{"id":"det","step":"features.detect@3","in":{"index":["idx.index"]}},
{"id":"ali","step":"features.align@1","in":{"peaks":["det.peaks"]}},
{"id":"gap","step":"features.gapfill@1","in":{"table":"ali.table","index":["idx.index"]}}]}
```
The same plan is `BASE` of `crates/mzlab-cli/src/flow_run_tests.rs`. A parameter is changed without touching the file, for example `--set det.polarity=-1` or `--set det.min_height=5000`; `--set det.algorithm=centwave` chooses the wave model (parameters `ppm`, `peak_width_s`, `snr` only with that algorithm); a `planned` algorithm of the descriptor (today `threshold` of `features.detect`) gives `err.flow.algorithm.unavailable`; the name of a unique instance can be the step id.

Table by families and table by ions: two `features.align` on the same `det.peaks`, the second with `"params":{"mode":"ion"}` (or `--set ion.mode=ion`); the detect is shared. In family mode an ion absorbed into the parent's family (ISF, adduct) has no row and appears only among the members; in ion mode it has its own row with the areas per sample.
For the ion table of a series with RT drift between samples (TiO2, about 0.2 min) use `ion.mode=ion`, `ion.rt_warp=piecewise` and `ion.rt_gap=0.3`: on the 12-file series the rows in view go from 235 to 134 and the median rank from 31 to 20.5. It does not hold for the family table: with the same values it loses products (absorbed as members), there the default values stay.
The recipe is tested only on the high-resolution TiO2 series: on the flufenacet demo (default HR recipe) `rt_warp=piecewise` and `rt_gap=0.3` halve the rows (families 11 195 -> 3 537, ions 13 910 -> 4 135) but two of the three documented products move away and the view goes from 1 to 0 rows: do not apply it to another series without testing it with the expected-ion check.

## Learn the format, then check before running (tested: `flow_template_tests.rs`)
1. `mzlab-cli flow steps --compact` (ids, ports, parameter names), then `mzlab-cli flow defaults features.detect --json` for the defaults, limits, units and `--set` keys of one step (a rule that is off when empty has `default: null`).
2. `mzlab-cli flow steps --id features.detect@3 --template > plan.json`: a valid one-step plan; add the steps and links you need (`"in":{"index":["idx.index"]}`) and change only the parameters you want.
3. `mzlab-cli flow check plan.json --json`: exit 3 names every problem with its `path`, e.g. `det.params.min_hight` (unknown parameter), `det.params.min_height` (wrong type), `det.in.index` (missing port), `steps[1].param` (a key the format does not have). `flow run plan.json --in DIR --dry-run` repeats the check with the inputs and prints what WOULD run; it never writes.

## Several ions from many full-scan files, then their peaks
`trace xic --mz M1,M2,..` answers every ion of the list in one call per file (one index load, the scans shared; `--sweep LO:HI:STEP` for a regular grid): `--json` (default) is a `trace-set/1`. `peak table --traces` reads those files, one sample per file and one channel per ion, and `--auto` integrates every peak of every ion in every file in ONE call (tested on the demo `FullScan-*.mzML`, `traces_in_tests.rs`):
```sh
for f in t0 t5 t10; do mzlab-cli trace xic FullScan_$f.mzML --mz 364.4,194.2 --da 0.3 --out xic_$f.json; done
mzlab-cli peak table --traces xic_t0.json --traces xic_t5.json --traces xic_t10.json --auto > peaks.json   # {"windows","log","groups","unmatched"}
```
`peak auto-lr` is one trace (two CSV columns); never call it once per ion or file. SIM/SRM files: `peak table FILE... --auto` reads their channels directly; a target list with S/N: step `chrom.transitions`. At unit resolution give the window in Da (`--da 0.3`), in ppm for high resolution. After a plan run, `mzlab-cli flow report RUN` writes the `run-report/2` of the run.

## Rules for the agent
- No shell (Claude Desktop, Cowork): `mzlab-cli mcp --root FOLDER` serves these commands as MCP tools; setup: `mcp.md`.
- The CLI uses no network and reads and writes only in `--in` and `--out`; do not delete user files: the run folder is the only place to write.
- At unit resolution an m/z is a candidate, not an identification; the identification steps require `hr` data.
- Every run is reproducible: same plan and same inputs give the same bytes with 1 or N `--workers`.
