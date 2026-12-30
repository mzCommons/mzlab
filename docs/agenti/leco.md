# LECO reader (`.peg`, `.smp`: Pegasus GC-MS and GCxGC-MS)

`crates/mzlab-lettori/src/leco/` (feature `leco`, in the `.wasm` module `misc`). Registry entry `leco`. ChromaTOF writes these files. The format is not public and none of its data is encrypted. The layout was worked out from public files, two of them with the netCDF export of ChromaTOF. No code of another reader is used.

Numbers are little endian.

## Which file is what
| Start | What |
|---|---|
| `Hs&S`, or `Is&S` (ChromaTOF 4.60) | a `.peg`: integer masses |
| `CE C0 C0 1E`, then `u32` at 6 = o, not 0 | a `.smp` of ChromaTOF 4: at o the four letters `.peg`, then a whole `.peg` |
| the same, with o = 0 | a `.smp` of ChromaTOF 5: profiles, in the part that starts with `SATRFACT` |

## `.peg` (`peg.rs`)
- `u32` at 12: start of the matrix. At 16: its end. At 24: the size of the file. The last 8 bytes are the date of the run (`f64`, days from 1899-12-30, local time). A date of zeros is the end of a copy that did not arrive: the run is told as cut, and the masses after the last byte that is not zero are left out.
- The matrix has 4 bytes, then a row for each integer mass, with one `u16` for each spectrum. The highest 3 bits are a scale: value = low 13 bits × 8^scale.
- After the rows each spectrum has a status: 4 bytes, 2 in the older files, 14 in one file. The file does not state the number of spectra: it is the whole number that fits the size and is nearest to time × rate.
- `CItrSegment` in the header, 2 bytes later: start and end of the run (`f64`, s), first mass and number of masses (`u16`), spectra per second and detector voltage (`f64`). The `u16` 8 bytes before the name is the number of segments. More than one was never seen and is refused.
- Before it, 40 bytes ahead of the last `f64` pair 1.8 and 17: the time of the first spectrum, s.
- GCxGC: a `u32` 1 when the modulator is on, `00 00 01 00 64 00`, the period (`f64`, s), -1 (`f64`), then hot and cold time of the two stages (`u32`, ms). The period is in `method/1`, in the scan header and in the mzML as `modulation time (s)`. With the modulator off nothing is said.

## `.smp` of ChromaTOF 5 (`blob.rs`, `vector.rs`)
Places from `SATRFACT`:

| Offset | Type | What |
|---|---|---|
| 28, 36 | `u64` | table of the spectra, index of the tiles |
| 56 | `u64` | spectra |
| 72, 76, 80 | `u32` | samples per second, first bin, bins |
| 84, 88 | `u32` | bins of a pulse, pulses of a spectrum: their product over the samples per second is the time of a spectrum |
| 96, 104, 112 | `f64` | m/z = c0 + c1 t + c2 t², t the flight time in ns |
| 120 | `u64` | start of the run, FILETIME, UTC |
| 136 | `f64` | time of the first spectrum, s |
| 152, 160, 168 | `u64` | bins and spectra of a tile (133, 100), number of tiles |

- The table has two `f64` for each spectrum: total and highest point.
- The index has 12 bytes for each tile: products (`u32`) and place (`u64`), then the end of the last one. The last tile of each axis takes what is left. On the disk the tiles of the same bins follow each other for 50 rows, so a tile ends at the next place in order of place.
- A tile is a sum of products. For each one: words of the two vectors (`u32`, `u32`) and a step (`f32`), then the vectors. Point = Σ step² × along the time × along the bins.
- `vector.rs` says how a vector is packed. Three rules are easy to miss: a minus zero ends the vector, a value whose bits do not fit in the words ends it too, and what is not reached is zero.
- The points differ a little from those of the instrument, because the maker's packing loses some. In four files the highest point of every spectrum is the one of the table within 6 parts in a million, and the total within 6 parts in 100,000.

## What is written
- `.peg`: centroid spectra at integer masses, without the zeros. New `.smp`: the peaks of each profile (`mzlab_core::centroids`, widths from 8 spectra of the run, never under 4 steps: the slow side of a peak was taken for a second one), with their areas, those nearer than a width joined, and the mzML says so (`MS:1000035`). The profile is 25 to 100 times as many numbers: 25 MB of file asked the browser for 1.9 GB. `scan_profile` gives it, so `file convert --peaks profile` writes it.
- `scan=N`, MS1, positive (electron ionization, as in the netCDF exports).
- The analyzer is written `mass analyzer type` with the text `TOF`, not `time-of-flight`: mzLab takes that term for high resolution (10 ppm), and a Pegasus has unit resolution. `scantable/resolution.rs` looks at the peaks, so a sharp run is still found.
- TIC and BPC: from one pass over the matrix, or from the table.
- The vocabulary has a term for `.peg` and none for `.smp`.

## Damaged and cut files
- A cut `.peg` or old `.smp` loses the highest masses of every spectrum. All the spectra are there, the warning says that the file ends early, and `masses in the file` says how many are left.
- A cut new `.smp`: spectra with no tile are left out. Those with only some of their masses are given, and `spectra with every mass` counts the others.
- Before publishing the index, the reader decodes one row at a time. A broken product invalidates its row. For complete profiles, a total or maximum outside the table tolerance (1 % plus rounding) invalidates that spectrum alone. The index retains original scan IDs and times across gaps. Reading profiles again costs a second pass with one row cached.
- A copy in text mode is repaired (`textcopy.rs`).
- Anything else that does not add up is `err.file.lecoDamaged`.

## Checks
- `tests/leco.rs`, `src/leco/vector_tests.rs`, `reader_mutations.rs` and the fuzz target `lettori_leco` use `tests/common_leco`, a writer with invented numbers. `tests/test_lettori_parita_leco.py` compares the module with the CLI byte for byte. Browser: `tests_e2e/e2e_leco.py`.
- A `.peg`, its `.smp` and the netCDF of the same run: the same times and masses. The export is the same signal after the smoothing and the baseline of ChromaTOF, so the intensities are not the same numbers.
- A new `.smp` and its netCDF: the same times. The export has the peaks of the maker's program; of those above 1 % of the highest one, 99.98 % are among the peaks of mzLab (one spectrum in 20 looked at), at a median of 2 mDa. The areas of mzLab are 10 % larger (median).
- Other public files, from 2006 to 2025, were read whole with no export to compare.
- Not seen: Pegasus HRT, negative ions, chemical ionization, runs with more than one segment. In the new `.smp` the period of the modulator was not found.
