# T2D reader (`.t2d`, MALDI TOF/TOF of AB SCIEX)

`crates/mzlab-lettori/src/t2d/` (feature `t2d`, in the `.wasm` module `bruker`: it has the inflate and the precursor writer already, and the `sciex` module would grow by 49 kB). Registry entry `sciex-t2d`. The format is not public. The layout and the calibration were worked out from public files and from what the maker's programs wrote of the same spectra. No code of another reader is used.

## File (`spectrum.rs`)
One file holds one spectrum: a header of 484 bytes, a zlib stream, a tail of 28 bytes. All numbers are little endian.

| Offset | Type | What |
|---|---|---|
| 0x00 | 8 bytes | `F1 B6 A4 00 34 12 5A A5` in every file |
| 0xBC | `i32` | serial number of the instrument |
| 0xC0 | `i16` | 1 linear, 2 reflector, 3 MS/MS |
| 0xC8, 0xCC | `i32` | number of points, bytes of the stream |
| 0xD0, 0xD8 | `f64` | flight time of the first point and between two points (ns) |
| 0x100, 0x104 | `i32` | laser shots, sub-spectra |
| 0x108 | block | the calibration the instrument started from |
| 0x15C | block | the calibration in use |
| 484 | stream | the counts, `f32` |

A calibration block is `i16` equation, `i16` number of coefficients, then the coefficients `c0`, `c1`, ... as `f64`.

## Flight time to m/z
With `s = √c1 · (t − c0)` and `x = √(m/z)`:
- equation 1, three coefficients (MS): `s = x · (1 − c2 · x)`;
- equation 3, four coefficients (MS/MS): `s = x · (1 − c2 / √c3 · x)`, where `c3` is the m/z of the precursor.

Points before `c0` have no m/z and are left out. Another equation, or a calibration that gives falling masses, refuses the file. The block in use is the right one: where a peak list of the maker could tell the two apart, its error was several times smaller than that of the first block.

## What is written
- A run of one profile spectrum, level 1 or 2. The native id is `file=SRC1`, as the PSI vocabulary asks for this format.
- The file states no polarity, no date and no model: they are left out. The serial number is written. For MS/MS the way the ion broke is not stated either (gas in the cell or not), so the activation is the parent term `MS:1000044`.
- `method/1` has the mode, the shots, the times and the calibration in use.
- The total ion current is the sum of the points. The header has another number (0xE8) that does not equal this sum, by a factor that changes with the acquisition: it is not used.

## Damaged and cut files
- A file cut inside its stream opens with the points before the cut. Its spectrum counts as declared and not read (`TRUNCATED`).
- A stream that lacks only its checksum, or a part of it, gives every point, with the same notice: what the checksum would confirm is not there.
- A copy of the right length that ends with zeros is read as the copy cut where they start: unpacked, the zeros would give counts nobody measured.
- Anything else that does not add up is `err.file.t2dDamaged`.

## Checks
- `tests/t2d.rs`, `reader_mutations.rs` and `fuzz_readers.rs` use `tests/common_t2d`, a writer with invented numbers. `tests/test_lettori_parita_t2d.py` compares the module with the CLI byte for byte.
- Against files of the maker's programs: three reflector spectra equal their mzXML (the same counts, m/z within 0.06 ppm, the 32 bits of that file); three linear spectra equal the exported text within its decimals; the peaks of MS/MS spectra from three data sets fall on the exported peak lists within a few ppm.
- Not seen: the PSD equation of older instruments, and a file with another first word.
