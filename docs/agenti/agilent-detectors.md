# Agilent ChemStation detectors: `.uv` and `.ch` beside the scans of a `.D`

Reader: `crates/mzlab-core/src/agilent/detector.rs`. The files lie at the top of the folder, beside `data.ms` or `MSD1.MS` (`reader_lc.rs`, `detector_files`). They go with every signal of an LC/MSD run (`agilent-lcmsd.md`). A `.D` with only these files, and a `.ch` or `.uv` alone, open too: a sample with no scans (`run.rs`). The layouts were worked out on public files; no code of another reader was used.

The first byte is the length of the version, then the version as text. Heads and traces are big-endian, UV records little-endian. Texts are UTF-16 after a length byte.

| File | Version | Data | Times |
|---|---|---|---|
| `dad1.uv` | 131 | from 0x1000, a record per spectrum | in each record, u32 ms |
| `.ch` of an LC | 130 | from 0x1800, blocks of differences | i32 ms at 0x11A and 0x11E, first and last point |
| `.ch` of a GC | 181 | from 0x1800, second differences | f32 ms at the same places; the end is one step after the last point |
| `.ch` of a GC | 179 | from 0x1800 to the end, f64 little-endian | f32 ms, first and last point |
| `.uv` | 31 | from 0x200, a record per spectrum | in each record, u32 ms |
| `.ch` | 8, 30 | as 130 | as 130 |
| `.ch` | 81 | as 181 | as 181 |

- **Older heads** (versions of one or two digits): texts have one byte a character. The points start at (u32 at 0x108 - 1) blocks of 512 bytes. Unit at 0x244, description at 0x254, zero at 0x27C, factor at 0x284. A 31 has its factor at 0x13E. Version 8 has no factor of its own and none was seen in a real file.
- **Step**: two u16 at 0x101A (0x212 in the older heads), seconds as the first divided by the second. With the first and the last time it says how many points there should be. So a cut file of any version keeps the points it has at their times. A head without a step needs a whole file.

- **`.uv` record**: u16 67, u16 length, u32 time, u16 first, last and step wavelength in twentieths of nm, 8 bytes, then i16 differences between neighbours. -32768 is followed by the value in full (i32). Count at 0x116, factor f64 at 0xC0D, unit at 0xC15. A table of the times follows the last record.
- **130**: byte 0x10, a count, i16 differences; -32768 is followed by the value in full (i32). The difference runs on from block to block. Two zero bytes end it.
- **181**: i16 changes of slope; 32767 is followed by the value in full in 6 bytes and the slope starts again from 0. Some files end with a word that is no point.
- **179**: the u32 at 0x116 counts blocks of the file, not points.
- **All `.ch`**: unit at 0x104C, description at 0x1075 (`DAD A, Sig=...`), zero at 0x1274 and factor at 0x127C (f64). The trace is named after the file, then the description: `DAD1A: Sig=260,4 Ref=off`.
- A pressure (`bar`, `psi`) goes to pascal.
- **Checked** on 13 public files against rainbow: number of points, first, last, highest value and sum, for 30, 31, 130, 131, 179 and 181. No file of version 8 was found.
- **Not read**: any other version. The method document names it.

## OpenLab CDS 2: `.dx` (`reader/dx.rs`)
One injection, a zip with every file stored. The folder of the sequence (`.sirslt`, `.rslt`) holds one `.dx` for each. Checked on ten public runs against rainbow: every trace, the UV sums and the scans are the same.
- `<id>.CH` is a 179 and `<id>.UV` a 131. The name of the channel comes from the head (`DAD1A,Sig=...`), so the reader gives each file the name it has in a `.D`.
- `<id>.IT` holds the readings of the instrument (pressure, flow, temperature). It has the head of a 179. From 0x1800 come pairs of f64 little-endian: time in ms, value in counts of the factor at 0x127C. The time at 0x11E, divided by 1000, is the number of points.
- A UV record of kind 70 holds f64 values instead of differences. Those of a `.dx` are multiplied by the factor of the head twice (`detector.rs`, `scale_twice`). The unit of the traces of the same detector proves it.
- `injection.acmd` (XML, the last file) says the sample, the vial, the method and the time. Its list of signals is left out of the method document, because each file says the same of itself.
- With a mass spectrometer `MSData/` holds the small files of `AcqData` and the scans are **beside** the zip: `run.MSScan.bin`, `run.MSPeak.bin`, at times `run.MSProfile.bin`. `mzlab-lettori/src/pair.rs` (`others_in_dir`) and `imzml-pair.js` bring them along. A `.dx` without them gives its traces and the row says `warn.file.memberMissing`.
- Schema 2.1 of `MSScan.xsd` declares an optional `PadBytes` that the records do not have.
- A cut `.dx` gives the files before the cut, and of the last one the points it has.
- `.UVD` beside a `.UV` in a `.dx` is its index (a 10-byte entry per spectrum: block offset, time in ms, wavelength count), with no data of its own, so it is not read.
- **Not read**: the second diode array of a run (a second `.UV`) and the results of the integration (`.acaml`, `.rx`). A `.dx` that is a JCAMP-DX text goes to its reader (`jcamp.md`), which the module `agilent` carries too, because the page picks the module by the name.

## What the program does with them
- `dad1.uv` is the UV matrix of the other makers (`Reader::dad_data`, `dad.md`), with its total as the trace `DAD TWC`. With `conv.dad` its spectra go into the mzML. On the site the `agilent` module writes that mzML, because the engine has no `uv-out`. No detector delay there, as for Waters and Shimadzu.
- A MassHunter GC writes the same trace in `AcqData/FID1.cg` too. The two are equal point by point: only that one is kept, with the unit of the `.ch`.
- A cut or damaged file never stops the read. Every version keeps what reads. The row says `warn.raw.detectorLost`, the method document says which file and how much.

## MassHunter: `AcqData/DAD1.sd` and `DAD1.sp` (`dad_spectra.rs`)
Little-endian, 68 bytes of head each.
- `.sd`: at 68 u32 1, a number of the module, 164 (where the records begin), the count; f64 first and last wavelength; 64 bytes that say how axis and values are stored (always the same, another layout is not decoded).
- A record of the `.sd` is 80 bytes: u32 number, f64 minutes, f64 mean of the values, f64 step (nm), u32 1, u64 offset in the `.sp`, u32 bytes, u32 points, f64 first and last wavelength, f64 first and last value.
- A spectrum of the `.sp`: f64 first wavelength, f64 step, then the values (f64, mAU).
- The matrix and the trace `DAD TWC` are as for `dad1.uv`; the total is the mean by the points. The `.sp` is read when the matrix is asked for. A cut pair gives the spectra it holds, with `warn.raw.detectorLost`.
- Checked on three public runs against the MSConvert mzML: times, wavelengths and values of every spectrum.

Tests: `detector_tests.rs`, `tests/agilent_module_traces.rs`, `tests/agilent_datams.rs`, `external_parity_agilent.rs`, `e2e_agilent_gc_datams.py` (`write_lcmsd_uv` of `tools/agilent_sintetico.py`).
