# Feature tables from the command line

`mzlab-cli features` runs the feature detection of mzLab on a series of files and writes the aligned feature table as CSV: one row per feature (m/z, RT, area in every file), after peak detection, alignment across files and gap filling.

```
mzlab-cli features t0.mzML t5.mzML t15.mzML t30.mzML --out features.csv
```

Several files form a series, in the order given. Each file is processed in parallel; the alignment and gap filling use all of them.

The input can be mzML or any other single file mzLab reads (`.raw`, `.wiff`, `.mzXML` and so on).

## Parameters

- `--preset auto|pos|neg` picks the polarity; `auto` (the default) reads it from the files.
- `--params FILE.json` gives the parameters as JSON, with the keys `polarity`, `mode`, `floor`, `min_height`, `min_points`, `ppm`, `rt_tol`, `fill`, `dedup_overlap`, `preset`.
- `--centroid auto|on|off` and `--report PATH` control unit-resolution data and write what was done.
- `--sample`, `--mz-offset` and `--rt-ref` choose the sample of a file that holds several, correct a known m/z shift and set the reference of the retention-time alignment.
- `--dry-run` prints the plan (`features-plan/1`) and writes nothing.

Retention-time drift between files is corrected for high-resolution data. At unit resolution (quadrupole and QTRAP full scan) a drift larger than the RT tolerance (`rt_tol`) may stay uncorrected, without a warning, and one compound can come out as two rows: check the chromatograms and use `--rt-ref` with an ion that every file holds.

## Outputs

- `--out` with a `.csv` path writes there; with a folder it writes `features.csv` in it (`--out results/` makes the folder); without it the table goes to stdout.
- `--notes PATH` writes the notes of the run (`features-notes/1`): every automatic choice the engine made, with its reason. Without the flag the notes go beside `--out`.
- The samples are proposed from the file names (role, time, group), as in the site.

## Next steps

- `mzlab-cli table compare` and `table kinetics` work on one or more feature tables.
- `mzlab-cli table spectra` writes the MS2 spectra of the rows for GNPS2 (`.mgf`) or SIRIUS (`.ms`).
- `mzlab-cli table mobility` adds the ion mobility and the CCS of every row. With `--isomers NEW.mzfeat` it also writes a table with one row for each isomer that the mobility separates.
- `mzlab-cli quant union` joins the tables of several series into one target list for `quant targets`.
- `mzlab-cli quant ion-ratio --targets` checks the qualifier ions of GC-MS SIM or full-scan files against the standards. In the target list, give the ions of a compound the same `compound` and the role `quantifier` or `qualifier`.
- `mzlab-cli estimate` proposes parameters from the files.

Each command has `--help` with its flags and exit codes.
