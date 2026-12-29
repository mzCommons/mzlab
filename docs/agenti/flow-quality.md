# Quality bench of the Flow presets

`tools/bench/flow_*.py`, `tests/test_bench_flow.py` (P9, #6270). It answers one question: with no value touched, how good is the table of `flow auto` + `flow run`? The pre-registration and the reports on real data are in the private repository.

**`python3 tools/bench/flow_suite.py OUT --set dev|test [--param I.N=V]`** (needs `target/release/mzlab-cli`; about 30 s) writes the series, runs the CLI, writes `OUT/report.json` (`flow-quality/1`) and prints the medians.

- `flow_series.py`: synthetic series with their answer (`flow-truth/1`). `dilution`: 2 blanks and 6 levels x 3. `yeast`: 12C/13C pairs, 1 blank and 3 injections. Each as Orbitrap (0.8 ppm, counts from 3e3) and Q-TOF (3 ppm, offset per file, counts from 15). MS1 only.
- `run_flow.py FOLDER OUT`: `flow auto`, then `flow run` of each group, also on real files. `flow.json` keeps exit codes, seconds, peak memory and any value set by hand.
- `flow_quality.py TABLE TRUTH`: coverage, linearity (mean relative residual under 20 % from area = k x level), 12C/13C pairs, unexplained rows. The definitions are in the header of the file. A filled cell is never a detection.
- `masscube_quality.py TABLE FOLDER [--file NAME]`: the public files of the MassCube paper (doi 10.5281/zenodo.14159704; `Synthetic_data_benchmarking.zip` 27 MB, `Experimental_data_benchmarking.zip` 57 MB). Inserted single and double peaks by the authors' rule; on a real file the share of the peaks several programs agree on (run it also with `--set ali.mode=ion`, since the preset table joins adducts and fragments in one row).
- `dilution_quality.py TABLE... FOLDER STANDARDS.csv`: the public dilution and 12C/13C series of PR002464 (Metabolomics Workbench, doi 10.21228/M84R7C, CC BY-NC-ND: never copy its files here). Standards found, linear rows, labelled pairs, each beside what a minimal reader sees in the raw points. Read `raw_linear` first: the plasma series is not linear in the files themselves. ST004504 is out: its file names do not match the contents (`labels`).
- `flow_names.py RUN_DIR STANDARDS.csv [--absent]`: the names of `table.match` on standards of known identity: right first, right in the first five, wrong, no name, no row. `--absent` scores a run whose library has none of them: every name on a standard is false. To make that library, remove by InChIKey and also the records without one that have the formula of a standard. A library made with the same standards on the same instrument proves nothing.
- `flow_suspects.py OUT --set dev|test`: `screen.suspects` on spiked, contaminant, carried-over and absent suspects, in two matrices and two batches (about 40 s for six series). Its limits were written before the first run: recovery 90 % in each matrix, 95 % of the contaminants with a blank fold under 3, at most 2 % of the spiked ones under it, carry-over within 1 point.
  - Engine of 28 Dec 2026, test seeds: recovery 97-100 %, contaminants 95-100 %, spiked 0 %, carry-over within 0.2 points; 14-22 % of the absent suspects have a hit by mass alone (level 5). Strong spikes only: weak ones are in `flow_suite.py`. Matrix effect and variation are read from the areas by the bench, not by mzLab.
- `flow_mixtures.py STANDARDS.csv LIBRARY.msp OUT --dda FOLDER --run NAME=FOLDER` (`flow-mixtures/1`, #8891): the same questions on a real public series of standards in mixtures of known composition, in DDA and in DIA. The time of each standard comes from the file of its mixture. Every series runs twice, with the library and with the library without the standards, where every name is false. Names, isomers, crowded windows, place of the right formula.
   - `--negative` reads [M-H]-. A CSV with an `rt` column (times of the authors, checked against the files and the blanks) serves a series whose mixtures are not published.
  - Mixtures 2, 4, 6 and 8 of the series (MetaboLights MTBLS1108) are held out: they are run once, after the limits are written. Results in the private report.
  - Orbitrap with [M-H]- (MetaboLights MTBLS2207, HILIC, DDA and DIA, limits written first; numbers in the private report): **right names first do not reach the limit**. Wrong names are isomers of the same formula, some at level 2a. Causes of missing names: MS2 of small acids with no library fragment, matches under the score and shared-fragment cuts (needed: without them the control without the records gets worse), narrow peaks at the column front with MS1 about 3 s apart (#9602), ions folded into a coeluting row (#9603).
  - Not measured: low concentrations in DDA (no public series found).
- `flow_identity.py OUT --set dev|test` (`flow-identity/1`, #8891; about 2 min): how far names, formulas and ion labels can be trusted, separately in DDA and in DIA. `identity_series.py` writes one invented mixture as both (1 blank, 3 injections, Orbitrap and Q-TOF) with a library of its known molecules and 400 others: known, isomer pairs, coeluting pairs, weak (missing in the last injection), without a record, without a record but with an isomer that has one. It adds `formula.ms1` and `formula.ms2` to the preset. The limits (`LIMITS`) were chosen on `dev`; exit 1 names those that do not hold.
  - Engine of 28 Dec 2026, test seeds, no value touched. Names: right in the first five 98-100 %, right first 98-100 % of the names given, no name on a molecule without a record. On the dev seeds one of 660 got one, at a sure level.
  - Right formula first, MS1 with MS2: Orbitrap 85-92 %, in the first five 98-100 %. Q-TOF 14-70 % and 39-87 %: the files have an m/z offset of a few ppm that nothing corrects before the formula search. Read a Q-TOF formula as a list, or calibrate first.
  - One limit does not hold, sodium and ammonium ions joined to their molecule in `dda-qtof-7` (66 %, least 85 %): one injection is about 14 ppm from the others, `features.align` keeps two rows for a third of the molecules, and their ions stay apart.
  - Isomers with the same fragments: both are listed, but in a third to three quarters of the rows the level is sure of one of them (2a). Read the second name.
  - The spectra are clean and the fragments of the library are the ones of the molecule: real names are fewer (see the private report on standards).
- `flow_tp.py score RUN_DIR TRUTH.json`: the products `flow auto --tp` proposes against known ones: right formula first, in the first five, another formula, no formula, formed but not linked, inside the row of another ion, no row; also the shown products that are false whatever the truth. `flow_tp.py etplib` writes the truth of the public series ETPlib (electrochemical cell after the column, doi 10.5281/zenodo.22960737 and 10.5281/zenodo.22960106, CC BY 4.0) from the raw points.
  - Its files hold both polarities, which `flow auto` leaves out: keep the positive scans first. Roles: `kind` of `samples.json` = `t0` for 0 mV, `blank` for `blank_0V`, `sample` with times 1, 2, 3 for 1000, 2500 and -1500 mV; then write the new SHA-256 of `samples.json` in the plan.
  - Development Mix6, Mix2, Mix4; test Mix5, Mix1, Mix3 (once per version). The formulas are the authors' (accurate mass, not standards). Products leave the cell with the retention time of the parent, so nothing here tests the rules of retention time or of kinetics.
  - Engine of 23 Dec 2026, no value touched, test mixtures: 97 visible products of 31 parents, 32 within the one-step rules, 24 of those proposed with the right formula first; 6 are inside the row of another ion. The limit of the total is the rules, not the table.
- `flow_large.py make|run`: time, processor, memory, folder size and table hash of `flow batch` on 1, 10 and 100 files, cold and warm. The series are varied copies of one real file: they measure cost, not quality. Nothing else may run on the computer.

Rules:
- Seeds 1-3 are for development. Seeds 7, 11 and 13 only measure: the suite refuses `--param` on them. Choose a preset value on `dev`, then run `test` once.
- A preset changes only if coverage, linearity and pairs fall by no more than 2 points in every series and the unexplained rows stay under 1 %.
- The heights and errors of the synthetic instruments are assumptions. A good number here does not replace real files.

## Comparing synthetic studies

Run `python3 tools/bench/flow_compare.py BASE/report.json CANDIDATE/report.json`. The two `flow-quality/1` reports must use the same split and matching tolerances. Archive both source reports and any failed attempts. Keep retry records separately. The comparison rejects incomplete, failed or duplicate series, altered compound counts and parameters on the held-out split. A report cannot establish that a held-out set has never been used before.

The `flow-comparison/1` JSON lists versions and parameters in baseline, candidate order. Each series shows raw counts, percentage-point changes, candidate failures, wall and CPU seconds and peak memory in MB. Coverage, linearity and isotope pair recovery use all reference compounds as denominator. Missing cell share is the complement of detected cells among covered compounds in positive-level dilution injections. It is null for yeast and for zero coverage. Timing and missingness are descriptive.

Exit 0 means every series meets the rules above, 1 means at least one regression or too many unexplained candidate rows, and 2 means invalid input with a diagnostic on stderr. This comparison does not establish performance on independent experimental data.

## Comparing real studies

`tools/bench/flow_study.py` runs two CLI builds on the series of a frozen protocol and compares them study by study.

```
python3 tools/bench/flow_study.py run tools/bench/studies/pr002464-1.json SERIES_ID MZML_FOLDER STANDARDS.csv OUT --base OLD_CLI --candidate NEW_CLI
python3 tools/bench/flow_study.py compare tools/bench/studies/pr002464-1.json OUT
```

- The protocol (`flow-study-protocol/1`) holds the series, their split (`dev`, `test`, `holdout`) and the limits of each instrument. Write and commit it before any result. After a result it never changes: a new question needs a new protocol with a new id.
- `run` writes `OUT/SERIES_ID.json`, also when a side fails, and never overwrites one. Run a series again only for a cause outside mzLab, and keep the first file.
- `compare` prints one block per series: standards found, linear rows, labelled pairs, versions, failures, cells, seconds and peak memory. A series fails when a share falls by more than 2 points, and on `holdout` also when the new build is under a limit. A missing series fails, and so does a run that ends with an error; if its table was written, the numbers are still shown.
- `cells` counts only the points where the raw file shows the ion. `filled` is never added to `detected`.
- `STANDARDS.csv` has `name,formula`, from the design sheet of the project. Each series needs the MS1 runs of vials 1-12, 23, 24 and 39-41 of one batch. Vial 39 is injected twice: take the first injection, the second one has fragment scans and `flow auto` puts it in a group of its own.
- A held-out series is held out once. After a change of preset or engine made with these results in view, choose a new series.
- The series are MS1 only and high resolution. They say nothing about Q1, MRM, DIA or annotation. Numbers and reports stay in the private repository.
