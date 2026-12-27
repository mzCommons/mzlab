# SMS reader (`.sms`, ion traps of Varian)

`crates/mzlab-lettori/src/xms/sms.rs`, beside the reader of the `.xms` files (feature `xms`, `.wasm` module `bruker`). Registry entry `varian-sms`. MS Workstation wrote these files for the GC ion traps, Saturn and 4000 series. The format is not public. The layout was worked out from two public runs of one instrument, each with an mzML of another program beside it. No code of another reader is used.

## File
Numbers are little endian. The container is that of `.xms` (`varian-xms.md`): the file starts with `1C 00 09 03`, then `SATURNWS`, and the directory is at byte 38. Parts used: `MSData`, `InjectionLog` (name of the sample, text at byte 6), `ModAttr.*` (program and its version, text at 2 and 0x52), `Method.0017.*` (names of the segments, 649 bytes from one to the next, the first at 54).

The head of `MSData` has 66 bytes:

| Offset | Type | What |
|---|---|---|
| 0x10, 0x14 | `u32` | start and end of the acquisition, seconds from 1970, UTC |
| 0x18 | `u16` | number of segments |
| 0x1E | `u32` | number of scans |
| 0x22, 0x26 | `u32` | scan with the highest total, and that total |
| 0x2A, 0x2E | `u32` | first and last segment, from the start of `MSData` |
| 0x32, 0x36 | `u32` | first and last record of a scan |
| 0x3A, 0x3E | `u32` | peaks of the first and of the last scan |

- A segment has 55 bytes: number (`u16`), start and end in minutes (`f64` at 2 and 10), first and last scan (`u32` at 19 and 23), longest ionization in µs (`u32` at 35).
- A scan is a record of 39 bytes: length and offset of its peaks (`u32` at 0 and 4), number (`u32` at 8), time in minutes (`f64` at 12), ionization time in µs (`u16` at 20), total (`u32` at 22), highest and lowest mass (`u16` at 26 and 28), base peak in tenths of m/z (`u16` at 30) and its counts (`u32` at 32), segment (`u16` at 36).
- The peaks are pairs of numbers: the step from the mass before, in tenths of m/z, and the counts. A pair of zeros closes the scan. The two high bits of the first byte of a number say how many bytes follow it (0 to 3). The other bits are the number, high byte first.

## What is written
- Every scan is a centroid MS1 spectrum (`scan=N`), with its range and its ion injection time. The scans before the filament goes on are in the file with no peaks, and stay.
- TIC and BPC. The segments of the method go in `method/1`.
- The polarity and the ion source are unknown: no part that says them was found.

## Not known
- MS/MS and selected ion scans were in no public file. The kind of a scan and its precursor are not decoded: `not_carried` says so in every conversion.
- Results, compounds and spectra of the maker's program (`PeakTable`, `MSResults`) are not read.

## Damaged and cut files
As for `.xms`, with the same key `err.file.xmsDamaged`: a scan that is not whole is left out and counted, and a cut file keeps the scans before the cut. The number of a record is never 0 and the pair of zeros is the end of the peaks: a block of zeros is a damaged scan. The parts after the scans can be missing.

## Checks
- `tests/sms.rs`, `reader_mutations.rs` and the fuzz target `lettori_xms` use `tests/common_xms/sms.rs`, a writer with invented numbers. `tests/test_lettori_parita_xms.py` compares the module with the CLI byte for byte. Browser: `tests_e2e/e2e_xms.py`.
- Two public runs, every scan: the same masses, counts and times as the mzML beside them. The total and the base peak of each record match its peaks.
