# Bruker miniTDF folders (ProteoScape export)

A miniTDF folder holds the spectra ProteoScape exports from a timsTOF run. It is not an acquisition: there is no `analysis.tdf`. Reader: `crates/mzlab-lettori/src/bruker/minitdf.rs` (id `bruker-minitdf`, module `bruker`), tables and blocks in `minitdf_tables.rs`. MSConvert cannot open these folders, so the checks below are against the values the folder itself holds.

## Files

| Name ends with | What it holds |
|---|---|
| `.ms2spectrum.parquet` | one row per product spectrum: id, time, precursor, offset of its block |
| `.msframe.parquet` | one row per survey frame: id, time, polarity, offset, summed intensity |
| `.ms2spectrum.bin`, `.msframe.bin` | the blocks of the two tables |
| `.mzcalib.parquet` | `Axis`, the m/z of each flight-time index (f64 little endian in a binary column) |
| `.globalmetadata.parquet` | instrument and acquisition facts, as key and value |
| `.timscalib.parquet` | `Axis`, the 1/K0 of each mobility scan (f64 little endian, descending) |

A folder is a run when it has one of the two spectrum tables with its `.bin`. Either table alone is enough. A table without its `.bin` is refused with the name of the missing file.

## Blocks

`u32` length (header included), `u32` count (peaks for a product spectrum, mobility scans for a survey frame), then one zstd frame. The decompressed words are stored by rank of their bytes over the whole buffer (all first bytes, then all second bytes, and so on).

- Product spectrum: `count` m/z as `f64`, then `count` intensities as `f32`.
- Survey frame: `count + 1` header words (words 1 to `count` hold twice the number of peaks of each scan), then pairs of flight-time delta and intensity. The index restarts at each scan. The m/z of a peak is `Axis[cumulative delta + 1]`.

The reader sums the scans of a survey frame into one spectrum.

The mzML holds the points before the sum, one for each m/z and scan, with the 1/K0 of each (`MS:1003008`), as for a `.tdf` run: scan `s` of the block, from 0, takes `Axis[s]` (on the public sample the intensity-weighted scan of strong precursors matches their `ooK0`, median difference 0.00 scans).

Without a calibration that covers the scans the summed points are written and the gap is listed. 
On the public sample the sums equal `SummedIntensities`, and the m/z of the strongest precursors fall within about 1 ppm of the survey peaks (about 6 ppm with the index shifted by one).

## What the mzML holds

Ids are `frame=N` and `precursor=N`, ordered by time with the survey first. The precursor has selected m/z, charge, intensity and collision energy, and the scan has 1/K0 (`MS:1002815`). No isolation window is written because the export does not hold one. The polarity of a product spectrum is that of the frame at the same time. A block past the end of its file is left out and counted.

Not carried: the averaged m/z and other columns with no place in mzML.

## Tests

`crates/mzlab-lettori/tests/bruker_minitdf.rs` on the invented folder of `tests/common_minitdf`; site and CLI byte parity in `tests/test_lettori_parita.py` (`bruker_mini`); folder grouping in `tests/test_bruker_d.py`.
