# Agilent ChemStation detectors: `.uv` and `.ch` beside the scans of a `.D`

Reader: `crates/mzlab-core/src/agilent/detector.rs`. The files lie at the top of the folder, beside `data.ms` or `MSD1.MS` (`reader_lc.rs`, `detector_files`). They go with every signal of an LC/MSD run (`agilent-lcmsd.md`). The layouts were worked out on public files; no code of another reader was used.

The first byte is the length of the version, then the version as text. Heads and traces are big-endian, UV records little-endian. Texts are UTF-16 after a length byte.

| File | Version | Data | Times |
|---|---|---|---|
| `dad1.uv` | 131 | from 0x1000, a record per spectrum | in each record, u32 ms |
| `.ch` of an LC | 130 | from 0x1800, blocks of differences | i32 ms at 0x11A and 0x11E, first and last point |
| `.ch` of a GC | 181 | from 0x1800, second differences | f32 ms at the same places; the end is one step after the last point |
| `.ch` of a GC | 179 | from 0x1800, f64 little-endian, count u32 at 0x116 | f32 ms, first and last point |

- **`.uv` record**: u16 67, u16 length, u32 time, u16 first, last and step wavelength in twentieths of nm, 8 bytes, then i16 differences between neighbours. -32768 is followed by the value in full (i32). Count at 0x116, factor f64 at 0xC0D, unit at 0xC15. A table of the times follows the last record.
- **130**: byte 0x10, a count, i16 differences; -32768 is followed by the value in full (i32). The difference runs on from block to block. Two zero bytes end it.
- **181**: i16 changes of slope; 32767 is followed by the value in full in 6 bytes and the slope starts again from 0. The head has no count, but the step is a whole number of ms: another one means a cut file.
- **All `.ch`**: unit at 0x104C, description at 0x1075 (`DAD A, Sig=...`), zero at 0x1274 and factor at 0x127C (f64). The trace is named after the file, then the description: `DAD1A: Sig=260,4 Ref=off`.
- **Not read**: other versions (8, 30, 31, 81), for want of a file. The method document names the version.

## What the program does with them
- `dad1.uv` is the UV matrix of the other makers (`Reader::dad_data`, `dad.md`), with its total as the trace `DAD TWC`. With `conv.dad` its spectra go into the mzML. On the site the `agilent` module writes that mzML, because the engine has no `uv-out`. No detector delay there, as for Waters and Shimadzu.
- A MassHunter GC writes the same trace in `AcqData/FID1.cg` too. The two are equal point by point: only that one is kept, with the unit of the `.ch`.
- A cut or damaged file never stops the read. A `.uv` and a 179 keep what reads; a 130 or 181 cut short has no length to place its points on, so it is left out. The row says `warn.raw.detectorLost`, the method document says which file and how much.

Tests: `detector_tests.rs`, `tests/agilent_datams.rs`, `external_parity_agilent.rs`, `e2e_agilent_gc_datams.py` (`write_lcmsd_uv` of `tools/agilent_sintetico.py`).
