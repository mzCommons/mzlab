# Quality bench of the Flow presets

`tools/bench/flow_*.py`, `tests/test_bench_flow.py` (P9, #6270). It answers one question: with no value touched, how good is the table of `flow auto` + `flow run`? The pre-registration and the reports on real data are in the private repository.

**`python3 tools/bench/flow_suite.py OUT --set dev|test [--param I.N=V]`** (needs `target/release/mzlab-cli`; about 30 s) writes the series, runs the CLI, writes `OUT/report.json` (`flow-quality/1`) and prints the medians.

- `flow_series.py`: synthetic series with their answer (`flow-truth/1`). `dilution`: 2 blanks and 6 levels x 3. `yeast`: 12C/13C pairs, 1 blank and 3 injections. Each as Orbitrap (0.8 ppm, counts from 3e3) and Q-TOF (3 ppm, offset per file, counts from 15). MS1 only.
- `run_flow.py FOLDER OUT`: `flow auto`, then `flow run` of each group, also on real files. `flow.json` keeps exit codes, seconds, peak memory and any value set by hand.
- `flow_quality.py TABLE TRUTH`: coverage, linearity (mean relative residual under 20 % from area = k x level), 12C/13C pairs, unexplained rows. The definitions are in the header of the file. A filled cell is never a detection.
- `masscube_quality.py TABLE FOLDER [--file NAME]`: the public files of the MassCube paper (doi 10.5281/zenodo.14159704; `Synthetic_data_benchmarking.zip` 27 MB, `Experimental_data_benchmarking.zip` 57 MB). Inserted single and double peaks by the authors' rule; on a real file the share of the peaks several programs agree on (run it also with `--set ali.mode=ion`, since the preset table joins adducts and fragments in one row).
- `dilution_quality.py TABLE... FOLDER STANDARDS.csv`: the public dilution and 12C/13C series of PR002464 (Metabolomics Workbench, doi 10.21228/M84R7C, CC BY-NC-ND: never copy its files here). Standards found, linear rows, labelled pairs, each beside what a minimal reader sees in the raw points. Read `raw_linear` first: the plasma series is not linear in the files themselves. ST004504 is out: its file names do not match the contents (`labels`).
- `flow_names.py RUN_DIR STANDARDS.csv [--absent]`: the names of `table.match` on standards of known identity: right first, right in the first five, wrong, no name, no row. `--absent` scores a run whose library has none of them: every name on a standard is false. To make that library, remove by InChIKey and also the records without one that have the formula of a standard. A library made with the same standards on the same instrument proves nothing.
- `flow_large.py make|run`: time, processor, memory, folder size and table hash of `flow batch` on 1, 10 and 100 files, cold and warm. The series are varied copies of one real file: they measure cost, not quality. Nothing else may run on the computer.

Rules:
- Seeds 1-3 are for development. Seeds 7, 11 and 13 only measure: the suite refuses `--param` on them. Choose a preset value on `dev`, then run `test` once.
- A preset changes only if coverage, linearity and pairs fall by no more than 2 points in every series and the unexplained rows stay under 1 %.
- The heights and errors of the synthetic instruments are assumptions. A good number here does not replace real files.
