# ELEMENT reader (`.dat`, sector field ICP-MS of Thermo)

`crates/mzlab-lettori/src/element/` (feature `element`, in the `.wasm` module `thermo`, with EZChrom: every reader of a `.dat` must be in one module). Registry entry `thermo-element`. The ELEMENT, ELEMENT 2 and ELEMENT XR write these files. The format is not public. The layout was worked out from public files and from what extractdat, a free program, does with them. No code of it is used.

## File (`scans.rs`)
Numbers are `u32`, little endian. The file starts with `CHdrFile` in UTF-16, the class of its header. Many programs write a `.dat`: the content decides, never the name.

- Header, numbers from byte 16: 33 is the place of the index of the scans, 39 their number, 40 the start (seconds from 1970, UTC).
- A scan is a header of 47 numbers, then words. Numbers 3, 4 and 5 are 13, 14 and 15, number 7 is 188 (its length). These find a scan, also when the index is cut away. Then: 9 number, 12 ACF (analog to counts), 19 time in ms, 27 resolution, 31 scale of the accelerating voltage, 34 FCF (Faraday to counts).
- The top four bits of a word say what it is:

| Bits | What |
|---|---|
| 1 | a reading: flag (4 bits), detector (4 bits: 0 analog, 1 counting, 8 Faraday), exponent (4 bits), value (16 bits); the signal is value × 2^exponent |
| 2 | mass the magnet is set to, × 2^18 |
| 3 | time of a channel, µs |
| 4 | accelerating voltage; m/z = magnet × scale × 1000 / voltage |
| 8 | end of a mass |
| F | end of the scan |

- A flag that is not 0 marks a reading as not valid: the counter was switched off, or the signal was over its limit.

## What is written
- One chromatogram for each mass and detector: `SIM SIC Q1=206.9759 name=pulse`, `analog` or `faraday`. A run in more than one resolution adds it to the name (`pulse R300`).
- A point is the mean of the readings of a scan. Readings marked as not valid are left out and counted in `method/1`.
- The detectors stay apart and are not converted. The units are `counts per second`, `analog counts` and `faraday counts`. ACF and FCF of the first scan are in `element:run`.
- The m/z is the one of the magnet and the voltage. The names of the isotopes are in the `.inf` and `.met` beside the file, which are not read. A `.dat` opens alone or with its `.inf`.

## Damaged and cut files
- A scan that is not whole gives the masses before the damage. The file then has `meta.truncated` with the scans read and announced.
- A file with no scan is `err.file.elementDamaged`.

## Checks
- `tests/element.rs`, `reader_mutations.rs` and the fuzz target `lettori_element` use `tests/common_element`, a writer with invented numbers. `tests/test_lettori_parita_element.py` compares the module with the CLI byte for byte. Browser: `tests_e2e/e2e_isodat.py`.
- 1,572 public files against a second decoding written for the check: all equal. 131 of them against extractdat: all equal.
- Not seen: files of the first ELEMENT, scans over a mass range with many channels, and an export of the maker to compare with.
- The app does not register `.dat` with the system.
