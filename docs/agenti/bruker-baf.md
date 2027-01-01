# Bruker BAF reader (`.d` with `analysis.baf`)

`crates/mzlab-lettori/src/brukerbaf/` (feature `brukerbaf`; the site has it in the module `bruker`). Registry entry `bruker-baf`: Q-TOF instruments before the timsTOF (micrOTOF, maXis, impact, compact) and FT-ICR (apex, solariX, scimaX). It reads `analysis.baf` and, beside it, `calibration.sqlite` or `Calibrator.ami`, and what the LC measured (`chromatography-data.sqlite`: `bruker.md`, "The LC"); nothing else in the folder is opened. A folder that also has `analysis.tdf` or `analysis.tsf` belongs to `bruker` (`bruker.md`).

The layout and the calibration rules follow an open description (OpenReadout, corrected in rawbridge; `LICENSE-OPENREADOUT`). Do not take code from `rtms` (GPL-3) or from readers without a license.

## File
- A chain of records: `u32` length (whole record), `u32` tag `0xBFA0xxxx`, payload; several hold a chain of the same kind (`records.rs`). The first record points at the summary table (sum and maximum of the lines of each spectrum: the TIC and the base peak, as the maker gives them) and at the trailer index (`offsets.rs`).
- A run whose data file has another name than `analysis.baf` (seen in a public deposit) is read when `analysis.baf_idx` is there and one `.baf` besides `extension.baf` lies beside it (`runfolder::renamed_baf`, and the same rule in `agilent-d.js`). The mzML names the real file, so the choice is on record. With two candidates, or no index, nothing is guessed.
- First record overwritten (`salvage.rs`): the first segment (else spectrum) is found by its marker and the chain is walked from it; of the acquisition header only the entries that still fill its end are kept (reference calibrations, variables), so start time and instrument strings are missing. Each spectrum has its own calibration. The read is partial with cause `warn.bruker.startDamaged`.
- No trailer (an unfinished run, a copy cut short): the chain is walked. Spectra before the cut are read; the rest is counted as lost (`TRUNCATED`). How many there were comes from `analysis.baf_idx`, a file of its own that lists every record (`offsets::listed`): the summary table is near the end of `analysis.baf` and is lost with it. Without the index the number lost is not known: the read is partial with cause `warn.file.cutUnknown` and no count. A spectrum record that does not add up is counted (`SPECTRUM_DAMAGED`); damaged points are an error of that spectrum, never an empty one.
- The acquisition header holds the start time with its offset, the strings (instrument, software, method, sample) and the definitions of the variables (name, words, unit); each segment and each spectrum hold values by variable id.

## Points (`blocks.rs`)
- Profile: `float32`, zlib of `float32`, or one of two packed codings of whole numbers (classes `0xEE77`, exponential Golomb `0xBCA2`). The coding is told by the block, never guessed. In `0xBCA2` seven zeros and a one come before a whole 32-bit sample, not a delta (a step over 2032 counts, and the first sample always), and 15 zeros and a one close the block: a block that does not end there is refused.
- A profile wins over the lines of the same spectrum, as in msconvert; lines are used when there is no profile or it holds only zeros. The lines beside a profile are listed in `not_carried.rs`.
- Zero samples between two zeros are left out (`without_gaps`): a Q-TOF spectrum is up to a million samples, nearly all zero, and writing them made a 3 MB run a mzML of gigabytes. msconvert writes them: the number of points differs, the samples above zero do not.

## m/z (`calib.rs`)
- Kinds 3 (residual polynomial; the first programs wrote a record of 56 bytes without it) and 10 are times of flight, solved for √(m/z); modes 4 and 5 are FT-ICR (5, seen on a scimaX, has a term in 1/m² and the shift with the other sign). Any other kind is `err.file.brukerDamaged`: no mass is guessed.
- Temperature: `TOF_SwitchTempCompensation` says if the constants move with the two detector temperatures; the reference with the same `t0` in the header gives the drift. A file that does not say it is read without compensation and carries a warning (`meta.missing`).
- FT-ICR: the state's laws (models 4 and 5) give the mode and `C1`–`C3`; the axis of frequencies stays that of the spectrum record. On a public solariX run the frequency axis matches msconvert exactly once msconvert's own offset (it adds `C4`, the low frequency of a narrow-band run, which gives an isotope spacing far from 1) is taken away.
- `calibration.sqlite` (DataAnalysis 5 and later; `bruker.md`, "Recalibration") comes first: its last state has a law for each spectrum number, temperature inside. msconvert uses it also beside a `Calibrator.ami` with other constants (tried on a copy with the two made different). A state that leaves a spectrum out, or a damaged file, is not used and is said as below.
- Without it `Calibrator.ami` replaces the constants of the acquisition when it holds one of the same kind, delay and step. When it holds a row of as many calibrations as spectra (a lock mass), each spectrum takes its own (`one_each`). Its container is not decoded: calibrations are found by their constants.
- A `Calibrator.ami` that is there and cannot be used (empty, cut: bytes 8-11 are the length of what follows the 12 of the header; over 64 MB; no calibration like the first spectrum's) is never silent: nothing of it is applied, the m/z are those of the acquisition and the read is partial with cause `warn.bruker.recalibration` (`Losses::with_lost_recalibration`: exit 3, `read_report`, a note on the row of the page). No file at all, or an FT-ICR, says nothing.
- A `Calibrator.ami` that only repeats the reference calibration of the acquisition header (kind 2 or 12, same delay, step, t0, k and q as the reference of the first spectrum) is a run that nobody recalibrated: no warning, the m/z are those of the acquisition.
- The field `m/z calibration` of the method says which was used: `acquisition`, `calibration.sqlite, one for each spectrum`, `Calibrator.ami`, or `Calibrator.ami, one for each spectrum`.
- `libm::exp`, not the one of the system: the same bits in the site and in the app.

## Spectra (`row.rs`)
- Names: `TOF MS`, `TOF MS2 m/z@energy`, `TOF bbCID MS2 @energy`, `TOF isCID MS2 @energy`, `FTICR MS`. Scan modes 4 and 5 (in-source and broad-band CID) without a precursor are MS2 with the whole scan range as window and no selected ion, as msconvert writes them.
- Dissociation: the word of `MSMS_FragmentationMode_Act`, in-source CID by the scan mode. A Q-TOF whose file has no such variable (older programs) has only its collision cell: CID, as msconvert writes it. An FT-ICR is left unnamed. A timsTOF (`.tdf`, `.tsf`) words none either and is CID too (`bruker/extra.rs`), but not a timsOmni.
- `scan=N` is the number in the file; the order is by time.

## Checks
- `tests/bruker_baf.rs`, unit tests and `robustness_bruker_keys.rs` run on `tests/common_baf` (a writer of BAF files with invented numbers); `tests/test_lettori_parita_baf.py` compares the module with the CLI byte for byte.
- Against files written with the maker's library (FT-ICR profiles, micrOTOF-Q, maXis impact with and without lock mass): same spectra, levels, intensities, and m/z equal within the precision of the reference. A maXis 4G run opens with no reference to compare.
- Not seen: MS3, negative ions with a reference, ETD, `Calibrator.ami` on an FT-ICR (ignored: the maker's own database does not apply it).
