# UIMF reader (`.uimf`, ion mobility runs of PNNL)

`crates/mzlab-lettori/src/uimf/` (feature `uimf`, in the `.wasm` module `bruker`, which has the same SQLite reader). Registry entry `uimf`. The format is described by its authors in the open UIMF Library (ECL-2.0) and by uimfpy (BSD-3). The reader is written new: no code of either is used.

## File (`tables.rs`)
- One SQLite database, read by `bruker/sqlite_min`. `seek.rs` adds two reads: the first columns of every row without the overflow pages (the list of the scans), and the rows of a range of numbers (the scans of one frame).
- Parameters have two layouts. Old: `Global_Parameters` (one row) and `Frame_Parameters` (one row for each frame). New: `Global_Params` (name, value), `Frame_Param_Keys` and `Frame_Params`. A file may hold both: the new one wins.
- `Frame_Scans` has one row for each scan with ions: frame, scan, counts and `Intensities`.
- `TOFIntensityType` other than `ADC` is refused: the authors describe 16-bit and float counts, and no such file was found.

## Points (`points.rs`)
- `Intensities` is LZF, then `i32`: a positive number is the count of the next bin, a negative one skips that many bins, a zero is an empty bin.
- `m/z = (CalibrationSlope · (bin · BinWidth / 1000 − TOFCorrectionTime / 1000 − CalibrationIntercept))²`. A bin before the time zero has no m/z and is left out. The coefficients `a2` to `f2` describe a residual error and are not applied, as in the library; they are zero in every file seen.
- Drift time in ms: `AverageTOFLength · scan / 10⁶`. A multiplexed frame that was not decoded (`MPBitOrder` above 0, `Decoded` not 1) has none.

## What is written
- One frame is one profile spectrum: the counts of its scans added bin by bin, with a zero on each side of a peak. The mzML also holds the points of the single scans with their drift time (`MS:1003007`), as for timsTOF and the Agilent 6560.
- `FrameType`: 0 and 1 are MS, 2 is MS/MS (no precursor is written in the file), 3 is calibration, 4 is a prescan. The TIC and BPC take the MS frames.
- The polarity is not in the file. The start of an old run may be negative: its first frame is then put at zero.
- A frame with no calibration is counted as missing (`BRUKER_NO_CALIBRATION`).

## Damaged and cut files
- A damaged page takes only the frames with rows on it (`Sqlite::heads` returns the ranges it could not read), and they are counted. A frame that lost some of its parameters is left out too. A damaged table of the run parameters or of their names refuses the file: every m/z needs them.
- `TIC` of a row is the sum of its counts, exactly in every file seen: a scan with another sum makes its frame a damaged spectrum.

## Checks
- `tests/uimf.rs` and `robustness_bruker_keys.rs` use `tests/common_uimf`, a writer of both layouts with invented numbers. `tests/test_lettori_parita_uimf.py` compares the module with the CLI byte for byte. Browser: `tests_e2e/e2e_uimf.py`.
- Against msconvert, which writes one spectrum for each scan: the same points and counts in every frame, m/z within 0.06 ppm (its masses have 32 bits). Its drift time differs by one factor for the whole run: msconvert corrects it to a pressure of 4 torr, mzLab gives the measured time.
- Four more public files have no reference. Their counts equal those of a separate decoder.
- Not seen: `TDC` and `FOLDED` counts, a negative-mode run, residual coefficients that are not zero.
