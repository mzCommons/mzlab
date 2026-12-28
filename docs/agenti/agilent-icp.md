# Agilent ICP-MS runs

Code: `crates/mzlab-core/src/agilent/icp.rs`, called by `reader.rs` for a `.d` with `AcqData/MSTS_XSpecific.xml` or a device named `ICP…`. The site reads it with the module `agilent`. Tests: `crates/mzlab-core/tests/agilent_icp.rs`, `tests/test_agilent_icp.py`, both on invented counts (`tools/agilent_sintetico.py`, `write_icp`).

MassHunter for ICP-MS writes one batch folder `.b` with a `.d` for each sample. A `.d` has no `MSPeak.bin` and no `MSScan.xsd`. The layout was worked out from public runs of a 7700 and of an 8900, each with the CSV of the maker's program inside. No code of another reader is used.

## Files
- `AcqData/MSScan.bin`: the head of every MassHunter run (`i32` at 88: where the records start), then a record of 136 bytes for each sweep over the list of masses. The fields are `SCAN_FIELDS` and `SPECTRUM_FIELDS` in the code. A folder that has an xsd is read by it when its records agree with the blocks.
- `AcqData/MSProfile.bin`: a block for each sweep, 28 bytes for each mass: all the masses (`f32`), then three columns of `f64`. The first two are the counts and were always equal. The third is about 10,000 to 80,000 in every run seen and does not follow the counts, so it is not read.
- `AcqData/MSTS_XSpecific.xml`: for each time segment the masses with the element and the accumulation time in seconds.
- `MSTS_XAddition.xml`, beside `AcqData`, only from a triple quadrupole: `ScanType` (`SingleQuad` or `MS_MS`) and the pair of m/z of each mass. The blocks and `MSTS_XSpecific.xml` of these instruments hold 1, 2, 3 in place of the masses.
- `AcqData/MSScan_XSpecific.bin` repeats the masses with a flag that was always 1. It is not read.

## Batch order

A `.b` folder can contain a UTF-8 `BatchLog.csv` of up to 2 MiB. The first occurrence of each run in the “File Name” column sets the order of the matching `.d` folders. Only the last component of a path is matched, ignoring case. Paths in the log are never opened. A run absent from the log stays after the listed runs, in its previous relative order. A missing log or a log without matching runs leaves the usual order intact. Explicit CLI inputs keep their order.

## What is written
- The intensities are counts divided by the accumulation time: counts per second, as in the CSV. When a time is missing the whole run stays in counts, and a note says so.
- A run in time gives one chromatogram for each mass, with TIC and BPC: `SIM SIC Q1=56 dwell=100 polarity=positive name=Fe`, or `SRM SIC Q1=75 Q3=91 …` in `MS_MS`. With several segments (the steps of the tune) the id has `segment=`. A mass listed twice in a segment has `transition=2`.
- One or a few sweeps over a longer list are centroid spectra instead (`Method::traced`: fewer than 10 sweeps, and not more sweeps than masses).
- The unit of the chromatograms in the mzML is MS:1000814, counts per second.

## Damaged and cut runs
- A sweep whose block is cut, has the wrong size or holds a value that is not a finite positive number is left out and counted.
- A triple quadrupole without `MSTS_XAddition.xml` opens with 1, 2, 3 as m/z and the elements, and a note says so.

## Checks
- 15 public runs (7700, 8900 in both modes) against their CSV: every time and every value is the same to the digits of the CSV.
- Not seen: a run with several tune steps, a spectrum acquisition, saturated counts. `.b` folders: give one run, or convert the whole folder.
