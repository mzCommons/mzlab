# Shimadzu Axima (`.run` with `.raw` and `.cal`)

`crates/mzlab-lettori/src/axima.rs` (feature `axima`, `.wasm` module `misc`, registry entry `axima-run`). The MALDI instruments of the Axima series, made by Kratos for Shimadzu, write a spectrum as a set of files with one name. The layout was worked out from public files: there is no published description.

## The files
- `.run` (settings), `.raw` (counts) and `.cal` (calibration) are needed. Without one: `err.file.aximaSet`. `.cor`, `.lbl`, `.stats`, `.uap` and `.master_run` are not read.
- The `.run` leads. `pair.rs` finds the others (`others_in_dir`) for the CLI and the app, `imzml-pair.js` for the page. A `.raw` or a `.cal` beside its `.run` is no run of its own; a `.raw` alone goes to the readers of Thermo; when none takes it, `axima_alone.rs` recognises the counts and names the files they lack.
- `.run` and `.cal` start with three lines of text: the kind with its version, a path, the local date.

## Counts (`.raw`)
32-bit integers, little endian. With the highest bit set, the rest says how many counts follow. Without it, the number is that of points at zero. The zero before and after each group stays in the spectrum, the others are left out. The file ends with a group of none (`00 00 00 80`). The counts of an Axima Performance have the same layout.

## Masses (`.cal`)
- After `03 02 00 00 00 04 00 00 00` there are two blocks of 12 doubles. Each has a, b, c for m/z = a t² + b t + c, with t the number of the point, then the ends of the overlap of the two curves (650 and 750) and its range. The last number of the second is above zero in the 76 public files looked at (`Calibration::whole`): zero or missing, the end of the `.cal` did not arrive, the masses may be wrong and the spectrum counts as damaged.
- The first curve is used up to the end of the overlap, the second from there. The m/z the maker's program writes on its labels (`.lbl`) are the same within 0.1 points.

## Settings (`.run`, version 13)
Places are counted from the end of the three lines: profiles added at 4, instrument at `0x3E2`, start in seconds since 1970 (UTC) at `0x400`, number of points at `0x4C3`, the ions chosen in turn at `0x7BB` (32-bit floats, -1 for none). Two ions make an MS3 spectrum, and the last is its precursor. The polarity is the first word of the name of the tuning. For another version only the points and the masses are read.

A `.raw` with fewer points than the settings say is a spectrum not read whole.

## Checks
- `tests/axima.rs` and the fuzz target `lettori_axima` use `tests/common_axima`, with invented numbers. `tests/test_lettori_parita_axima.py`: the module and the CLI write the same mzML. Browser: `tests_e2e/e2e_axima.py`.
- 30 public spectra of an Axima Resonance, MS to MS3, both polarities: every point equals a separate reading, 97 of 98 labels lie on the point of their peak.
- Not seen: Axima CFR, Performance, Confidence and Assurance, and versions of the `.run` other than 13.
