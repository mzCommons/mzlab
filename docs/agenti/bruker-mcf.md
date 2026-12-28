# Bruker FT-ICR with the spectra in `.mcf` containers (`.d` with `Storage.mcf_idx` and no `analysis.baf`)

`crates/mzlab-lettori/src/brukerflex/` `icr.rs` and `icr_header.rs` (feature `brukerflex`, `.wasm` module `bruker`, registry entry `bruker-mcf`). An imaging run of a solariX (a scimaX has not been seen) written by ftmsControl can keep its spectra in the containers of flexImaging: the `.d` has `Storage.mcf_idx`, `<guid>_N.mcf` with their `_idx`, and an empty `ser`. The layout of the containers and of their blobs is that of `bruker-flex.md`, "Containers of flexImaging". Worked out on two public images (CC BY); no code of another reader was used.

## Which reader takes a folder
- `analysis.baf`, `.tdf`, `.tsf` or `.yep` beside the containers: the reader of that file. The containers of such a run can hold results alone.
- `ser` or `fid` with something inside and the method of the acquisition: `bruker-ftms` computes the spectra from the signal (`bruker-ftms.md`).
- Otherwise the containers, when `pAcqProgName` in `MetaDataString` of `Storage.mcf_idx` has "ftms" in it. `DataSources.ProgramName` says "unknown" there. The page has the same rule (`BrukerFlex.filled` in `agilent-d.js`).

## What an FT-ICR run has of its own
- `MetadataId` (`Storage.mcf_idx`) names the numbers of the tables `MetaDataInt`, `MetaDataDouble` and `MetaDataString`. For the run: instrument, program and version, start, operator, method. For each spectrum, in the index of its container: `pTic` and `pIntMax` (sum and largest of its lines), `pRT` (seconds), `pPolarity` (0 positive, 1 negative), `pMSLevel` (0 for MS), `pHighResMass` (the ion broken), `pSpotNo` (`R00X012Y034`: region, column, row). So opening reads the indexes alone, no spectrum.
- Blob 258, the profile: `Intensities` is 32-bit floats packed by zlib, `UncompressedPoints` of them. Their number and their largest (`MaxIntensity`) must be those declared, or the spectrum is `err.file.brukerDamaged`. The maker's data reduction leaves zeros between the peaks: long stretches are left out, as for a BAF.
- Blob 257, the lines: `Indexes` (fractional points of the profile) and `Intensities`. Read when a run has no profile.
- Blob 262, the steps of the MSn: not read. Object 513: the instrument, with its whole serial number.
- Calibration (object 516, tied to its spectrum by `Relations`): `Transformator` has `calibMode` (4 or 5), `alpha`, `beta`, `frequencyHigh`, `frequencyWidth` and `size`. They are c1, c2, c3, the highest frequency and the number of points of `Calibration::ft` (`brukerbaf/calib.rs`), the law of the FT-ICR BAF. The point 0 has the highest frequency. A spectrum with no calibration takes ML3, ML2, ML1, `SW_h`, `SI` and `Calmet` of its parameters, which repeat the same numbers. Another mode is refused: no mass is guessed.

## Losses
A spectrum with a blob past the end of its file is out of the index and counted as lost (`TRUNCATED`), and the others are read. A container that is missing is `err.file.brukerNoBin` with its name.

## Checks
- `tests/bruker_mcf.rs` on `tests/common_mcf/icr.rs`, a writer of runs with invented numbers; `tests/test_lettori_parita_flex.py` compares the module with the CLI byte for byte; `tests/test_bruker_d.py` has the rule of the page.
- `peaks.sqlite` beside the two images holds the peaks the instrument found in each spectrum. The law at their fractional points gives their m/z within 3e-5 ppm. The top of a parabola on the three highest points of every peak of the mzML is within 0.003 ppm and 0.001 % of them.
- Not seen: MS/MS, positive ions, `calibMode` 4, a run of lines alone, an LC run, and a folder with both `analysis.baf` and containers to compare the two.
