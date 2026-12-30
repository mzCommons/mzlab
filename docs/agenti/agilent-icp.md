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

## The older `.icp` of the ICP-MS ChemStation
Code: `crates/mzlab-lettori/src/rare/icpchem.rs` (reader `agilent-icp`, module `misc`). Tests: `crates/mzlab-lettori/tests/icpchem.rs`, on invented files (`common_rare::icp`). The 7500 and the instruments before it write a `.d` with `DATA01.ICP`. The layout was worked out from public runs of a 7500, each with its CSV. Numbers are little endian.

- Header: `01 32 00 00`, then `ICP-MS DATA` with its length before it. The strings are those of a `data.ms`: sample 0x18, comment 0x56, operator 0x94, date 0xb2, inlet 0xda, method 0xe4, model and serial number 0x142.
- `u32` at 0x104 is the place of the table of the sweeps, at 0x108 that of the first sweep, both in words of two bytes counted from 1. `u32` at 0x116 is the number of sweeps.
- From 0x2f2, 24 bytes for each mass of the method: `u16` mass, one byte, the element. The `f32` at 12 is not known and is told as not carried.
- A sweep: `u16` words, `f64` seconds, `u16` words of the masses, `u16` kind (1 in every run seen), `u16` 0, `u16` number of masses, the highest point (`u16`, `f32`). Then 10 bytes for each mass: `u16` m/z in twentieths, `f32` seconds on it, `f32` counts. Six bytes and the total (`f32`) close it.
- The table has 20 bytes for each sweep: `u32` place, `f64` time, `f32` duration, `f32` total. When it is cut away the sweeps are read one after the other.
- Traces and spectra follow the rule above. A sweep that is damaged is left out and counted, and so is a list of masses that only one sweep has.
- `acqinfo.icp`, beside the data, holds the tuning and is not read. A second data file of a `.d` is named in the metadata and not read.
- Checks: 5 public runs, every time and every value the same as in the CSV. Not seen: a spectrum acquisition, a run with several tune steps. The licence of the runs does not allow copies, so they are not in the library.

## Qtegra `.imexp`
Not readable. An export of a LabBook is a container in pages of 4 KiB. The bytes of the pages have no structure (compressed data would show headers), and two files of different laboratories start some pages with the same bytes, always in multiples of 16: a block cipher with one key. mzLab does not go around encryption. `refusal.rs` answers `err.file.qtegra` (`formati-noti.js` on the page): export the LabBook as CSV.
