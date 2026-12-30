# Bruker FT-ICR with the signal alone (`.d` with `ser` or `fid`)

`crates/mzlab-lettori/src/brukerftms/` (feature `brukerftms`, `.wasm` module `misc`, registry entry `bruker-ftms`). An apex or solariX writes the signal of each spectrum (the transient) in `ser`, or in `fid` for one spectrum. `analysis.baf` has the spectra computed from it: a folder with one belongs to `bruker-baf` (`docs/agenti/bruker-baf.md`). A folder without it (an imaging run set not to keep the spectra, a copy that lost the file) is computed here. An imaging run with an empty `ser` keeps its spectra in `.mcf` containers: `bruker-mcf.md`.

## The files
- `<name>.m/apexAcquisition.method` (XML) is needed: without it `err.file.brukerFtms`. With more than one such folder the first by name counts, in the reader, the page (`BrukerD.APEX`) and the identity of the file (`identity.rs`).
- `scan.xml` or `ImagingInfo.xml`, one entry for each signal: minutes, total, highest point, name of the spot. Without a list the time is unknown, and the totals come from the spectra when they are 16 or fewer.
- `SampleInfo.xml`, the line of the sequence: the start of the acquisition. Without it the run was started by hand or from a MALDI plate, and its settings were saved at that moment: their date is taken. With a sequence the settings can be weeks older.
- `chromatography-data.sqlite`: what the LC measured, as for the other Bruker runs (`bruker.md`, "The LC").

## From the signal to the spectrum
The signals follow one another, `TD` integers of 32 bits each, little endian, 2 × `SW_h` values a second. For each one:
1. Weights by `WDW`: 0 none, 1 exponential (`LB`), 2 Gauss (`LB`, `GB`, highest weight 1), 3 sine bell (`SSB`), 4 squared sine bell. With u the share of the signal and T its seconds, the Gauss weight is exp(π·LB·T·(u - GB)² / (2·GB)). Any other number is read as a sine bell.
2. Zeros up to twice the size of the spectrum of the maker's program (`SI`), or four times `TD`.
3. The magnitude of the Fourier transform. The point k has the frequency f = k · 2 · `SW_h` / length.
4. The masses, by the form of the calibration (`Calmet`, the modes 4 and 5 of `bruker-baf.md`). Form 4: f = ML1/m - ML2. Form 5: f = ML1/m + ML3/m² + ML2, with the shift written with the other sign. Any other form is refused. Points outside `MW_low`-`MW_high` are left out.

`fft.rs` is a real transform in double precision, and one spectrum is in memory at a time. A run of more than 16 signals keeps the points above 4 times the median of their part of the spectrum, with 4 neighbours on each side: whole spectra of millions of points would not fit in a mzML. The method of the file says the window, the lengths, the constants and what was kept.

## What the settings say
- The source is MALDI when the line `LC Mode` says so: the line `Source` keeps the one for liquids.
- Level 2 needs an isolation and something that breaks the ions (CID, ECD, IRMPD, ETD). The precursor, the width and the energy are those of the method. A run that chooses its ions by itself (Auto MS/MS) does not say them here: `not_carried.rs`.
- Detection other than `Broadband` is refused: its signal is mixed with a carrier, and the frequencies are not those of the ions.
- A last signal cut short is computed from what is left when that is a quarter or more. The read is partial.
- Signals that end with 128 zeros or more are read as cut there (`written`): the runs of zeros in a real signal are much shorter.
- A method or a list of the scans whose root element is not closed was cut: the spectra are read and the cause is `warn.file.settingsCut`. In a real method the constants of the masses come before `TD`, so a cut that takes them is an error.

## Checks
- `tests/bruker_ftms.rs` and the fuzz target `lettori_brukerftms` use `tests/common_ftms`, with invented ions: the masses, and the heights against the definition of the transform. `tests/test_lettori_parita_ftms.py`: the module and the CLI write the same mzML. Browser: `tests_e2e/e2e_bruker_ftms.py`.
- Eleven public folders that have both the signal and `analysis.baf` (solariX, ESI and MALDI, one signal each): the same points as the maker's spectra, m/z equal to the last digit and heights within 0.01 % (sine bell, squared sine bell and Gauss; both forms of the calibration).
- Not seen: a real run of many signals (LC, imaging), the `ser` of an apex before the solariX with other names for the settings, two-dimensional runs, narrowband.
