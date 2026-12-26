# XMS reader (`.xms`, triple quadrupoles of Varian and Bruker)

`crates/mzlab-lettori/src/xms/` (feature `xms`, in the `.wasm` module `bruker`: Bruker took these instruments over from Varian, and a run may lie in a `.d` folder). Registry entry `varian-xms`. MS Workstation writes these files. The format is not public. The layout was worked out from public files, two of them with the CDF export of the maker's program. No code of another reader is used.

## File (`parts.rs`)
Numbers are little endian. The file starts with `1C 00 B0 04`. A directory follows at byte 38, with 50 bytes for each part: start and end (`u32`), number (`u16`), two times (`u32`), name (32 bytes). The reader uses two parts, `MSData` and `LogFile`.

The head of `MSData` has 0xA26 bytes:

| Offset | Type | What |
|---|---|---|
| 0x20, 0x24 | `u32` | start and end of the acquisition, seconds from 1970, UTC |
| 0x28 | `u16` | number of segments |
| 0x2E | `u32` | number of scans |
| 0x39E | UTF-16 | name of the sample |
| 0xA0E, 0xA16, 0xA1E | `u64` | where the segments, the records of the scans and the peaks start, from the start of `MSData` |

## Segments, scans and peaks (`scans.rs`)
- A segment is a time window of the method. All have the same size: (scans − segments) / number. Byte 18 has the number of its events. Events are 242 bytes each from byte 199.
- An event: kind (`u16` at 22, odd for negative ions), collision energy (`f64` at 186, negative for positive ions), polarity (`f64` at 210, 1 for positive ions). When the two signs of the polarity disagree, the polarity is unknown.
- A scan is a record of 282 bytes: length and offset of its peaks (`u32` at 0 and 4), number (`u32` at 12), time in minutes (`f64` at 16), total (24), the window of Q1 (32, 40) and of Q3 (48, 56), highest peak (270), segment from 1 (`u16` at 92), event from 0 (`u16` at 94).
- A peak has 17 bytes: m/z and intensity (`f64`), then a flag that was always 0.
- A window narrower than 2 m/z holds one ion: its middle. A window of zeros means that the quadrupole is not a filter.

## What is written
- A scan over a range is a centroid spectrum (`scan=N`). The filter line says the kind: `Q1 scan`, `Q3 scan`, `product ion`, `precursor ion`, `neutral loss`.
- One transition or one ion is a chromatogram (`traces.rs`). A scheduled method lists a transition again in every segment that measures it: it stays one chromatogram. A transition listed twice in the same segment gives a second one, with `transition=2` in its id.
- With spectra, TIC and BPC take the scans of the lowest MS level. In a run of transitions the TIC is the total of each cycle.
- `log.rs` reads `LogFile`, lines of 64 bytes: model, serial number, program, ion source and the settings, which go in `method/1`. The tune tables and the history of the file are left out.
- The vocabulary has a term for the instruments but none for the file format, so the mzML names the scan numbers only.

## Damaged and cut files
- A scan whose record or peaks are not whole is left out and counted. A file cut among the peaks keeps the scans before the cut. The peaks of every scan are checked when the file opens, so a scan written over with zeros is counted there and not found empty later.
- Anything else that does not add up is `err.file.xmsDamaged`.

## Checks
- `tests/xms.rs`, `reader_mutations.rs` and the fuzz target `lettori_xms` use `tests/common_xms`, a writer with invented numbers. `tests/test_lettori_parita_xms.py` compares the module with the CLI byte for byte. Browser: `tests_e2e/e2e_xms.py`.
- Two public EI runs against the CDF of the maker's program: the same scans, times, masses and intensities.
- One public ESI run of scheduled transitions in both polarities opens whole. There is no export of it to compare with.
- Not seen: files of the Varian 300-MS, product, precursor and neutral loss scans, single ion events, profile data. The older `.sms` files of the ion traps have their own guide, `varian-sms.md`.
- The table of the compounds (`PeakTable`) is not read.
