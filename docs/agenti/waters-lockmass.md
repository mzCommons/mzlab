# Lock mass of a Waters `.raw` folder

Code: `crates/mzlab-lettori/src/waters/lockmass.rs` (the ratios in `src/lockratio.rs`, shared with `.uep`). Tests: `tests/waters_lockmass.rs`.

## What is already corrected
- A centroid scan with bit 0x40 of its index mark (0x4C, 0x5C) is stored with the correction of the acquisition: it is never corrected again.
- Checked on two real runs with known compounds: the sample scans sit within a few ppm while the reference function is 50 to 100 ppm off. The reference function keeps the peak as measured.
- ProteoWizard `lockmassRefiner` does correct those scans again (known compounds move by the whole error of the reference). Do not use it as the truth for 0x4C data.
- The `Use lock mass correction` column of `_FUNCnnn.STS` is 0 in every real file looked at, corrected ones too: it says nothing.

## What mzLab corrects
- Only the continuum scans stored as measured (bit 0x10 set, 0x40 clear; mark 0x18), in a folder with a reference function (bit 7 of the subtype).
- Reference m/z: the `Lock Mass` of `_extern.inf` when it is there, else leucine enkephalin (556.2766 or 554.2620) or, in positive mode, Glu-fibrinopeptide B (785.8421): the one with the strongest peak within 0.5 m/z in at least half the reference scans. A peak under 10 % of the base peak of its scan does not count (a phosphate-cluster spray gave a false one).
- Measure: centroid of the whole peak (points above 2 % of its height), three scans summed, outliers over 100 ppm from the median dropped; between measures a straight line, outside them the nearest (`Ratios`).
- The same numbers as `lockmassRefiner` on a continuum run, within 0.2 ppm once the reference m/z is the same.
- Nothing is corrected, with a notice, when no reference peak is found or `_extern.inf` says `LockSprayType: Do not apply correction`.

## Choice and record
- `Reader::leave_lock_mass` (CLI `--lock-mass off`, the «Scan functions» submenu, the Flow param `lock_mass`) gives the m/z as measured.
- The mzML run has `lock mass correction` = `applied` or `off`; each corrected scan header has `lock mass correction (ppm)`; `calibration.lock_mass` of `method/1` says the median ppm, the reference m/z and its function.
