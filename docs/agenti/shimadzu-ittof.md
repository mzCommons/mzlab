# Shimadzu LCMS-IT-TOF `.lcd` (folder `ittof/` of the module `shimadzu`)

Code: `crates/mzlab-lettori/src/shimadzu/ittof/`. It gives MS1 and dependent MS2 as profiles, of both polarities. The container and the other families are in `shimadzu.md`; the UV spectra of the same file are read by `pda.rs`.
A file is told as IT-TOF when `TTFL Raw Data/MS Raw Data` holds bytes, not by the storage alone. No other program that reads the format was found: the layout was learned from public files (PRIDE PXD025121, CC0) and one private file.

## Streams
- `TTFL Raw Data/Data Index`: 16 bytes per spectrum, u32 offset of the block first. `MS Raw Data`: the blocks.
- **Head of a block**, 256 bytes: number at 0, cycle at 4, start of the cycle in ms at 8, time of the scan in ms at 12, event (u16, from 0) at 16, polarity (u16, 0 positive, 1 negative) at 20, MS level (u16) at 22, precursor charge at 49 (0 = not known), samples of the axis at 144, flight time of the first sample at 148, scale of the counts (u16) at 154, number of words at 164, total (u64) at 168, precursor m/z x 10,000 at 176.
  The precursor counts only above level 1: a survey scan has another number there. The scale is 128, or more when the highest count would not fit in 16 bits.
- **Words** of 16 bits after the head: a word below 0x8000 is a run of that many empty samples; with the top bit, the number of counts that follow. The samples must add up to the axis and the counts times the scale to the total, else the spectrum is counted as lost.
- **Calibration**: `TTFL Tuning/Tuning Result 01` holds a table per polarity, positive at byte 3022, negative 4334 bytes later: 32 u32 with the m/z x 100,000 of the tuning ions (sodium trifluoroacetate clusters, 0 = free place), then 32 f64 with their flight times in samples. The square root of m/z is the least-squares parabola in the flight time. `Tuning Result 00` and `02` were equal to `01` in every file seen.
- `TTFL Instrument Param/MS Parameter`: events of 6144 bytes from 18144, with number at 0, polarity at 10, level at 14 and the m/z range (i32 x 10,000) at 24 and 28.
- `File Property` is binary, as in a `.qgd`, with other offsets (`prop.rs`, `LCMSSOLUTION`).

## How it was checked
- m/z: the file states none, so the curve was chosen against the peak lists that the maker's software had exported from five of the public runs (more than 26,000 peaks). The parabola leaves an overall median within about 1 ppm in each run; a line, a cubic, a spline and polynomials in m/z were worse. Single peaks scatter by about 10 ppm, because a centroid depends on how it is taken.
- Counts, times and precursors: the total of the file is the sum of the counts in every spectrum tried. The mzML of two whole runs equals a separate reading in Python, spectrum by spectrum.
- msconvert does not read these files, so there is no mzML to compare with.

## Not known
The chain of an MS3 (no file tried), the collision energy, the isolation width. The charge at 49 agrees only partly with the charge a protein search gives later, so it is the instrument's own guess.

## Tests
`cargo test -p mzlab-lettori --features shimadzu`: `ittof/tests.rs`, `tests/shimadzu_ittof.rs` on the containers of `tests/common/shimadzu_ittof.rs` (invented numbers), the damaged copies of `robustness_shimadzu.rs`, the session parity of `external_parity_shimadzu.rs`. Page: `tests_e2e/e2e_shimadzu.py` with `tools/shimadzu_sintetico.py`.
Module size: the IT-TOF reader brings `lettori-shimadzu` to 396,021 B (local build), inside the tolerance of its cap. The module and the CLI wrote the same mzML, byte for byte, from two real files.
