# Labelled text reader (JEOL `.jpf` and `.jsp`, JCAMP-DX)

`crates/mzlab-lettori/src/jcamp/` (feature `jcamp`, in the `.wasm` module `misc`, the small formats rarely met: with it `aperti` went over its cap). Registry entry `jcamp`, extensions `.jpf`, `.jsp`, `.jdx`, `.dx`, `.jcamp`. JCAMP-DX is the open format of IUPAC (Lampen et al., Appl. Spectrosc. 1994, 48, 1545 for mass spectrometry). `.jpf` and `.jsp` are what MassCenter of JEOL exports: the same lines, with labels of its own.

`.jsp` is also the ending of Java Server Pages: a file so named that begins with a tag is refused as a web page (`refusal.rs`). The desktop app does not offer to open `.jsp` with a double click, for the same reason. No code of another reader is used.

`.dx` is also the ending of other files, first of all of OpenLab, so on the site the module `agilent` reads a `.dx` of both. A file is taken only when its first label is `TITLE`, `JCAMP-DX` or `JEOL-DX`.

## Labels and blocks (`text.rs`)
- A line is `##NAME=value`. Names are compared in capitals, without spaces, `-`, `/`, `_` and the first dot. `$$` starts a comment. A value can go on in the next lines.
- `TITLE` (or `JEOL-DX`) starts a new block and forgets the labels before it.
- The points follow `DATA` (JEOL), `XYDATA`, `XYPOINTS`, `PEAK TABLE` or `DATA TABLE`, as pairs `(XY..XY)`. Spaces, tabs, commas and semicolons part the numbers. `XFACTOR` and `YFACTOR` are applied.
- The file is read in blocks (`lines.rs`): the index keeps the place of the points, not the points.
- A block is a mass spectrum when `DATA TYPE` says so. With no `DATA TYPE` it needs m/z units or a scan number. A file with only other blocks (NMR, IR) is `err.file.notMass`, with the kind it states.
- Packed points, `(X++(Y..Y))`, are not used for mass spectra: `err.file.exchangeDamaged`, with the form in the detail.

## What is written
- One scan per spectrum, `scan=N`, MS level 1, points in order of m/z. A library lists its peaks by height.
- Profile or centroid: `DATA TYPE` when it says it (`Mass Profile Spectrum`), else the points. The highest point of a profile has two near neighbours at equal distance. `PEAK TABLE` alone proves nothing: programs write profiles under it.
- Time: `RETENTION TIME`, in minutes when the text says `min`, else in seconds; or the page of an `NTUPLES` block (`PAGE=T=`). With no time in the file the mzML has none, and the reader says so (`no_times`).
- Labels equal in every spectrum describe the run (instrument, ion source, date, and `method/1`). The others stay with their spectrum as user parameters: a library keeps there the name of each compound.
- `OWNER` and `ORIGIN` go only in the identity fields of the method.

## Damaged and cut files
- A block ends with `##END=`. A file that ends without it was cut, or has zeros there: the last spectrum read counts as short (`Blocks::mark`). Some programs never write it: many blocks with no `##END=` at all, or one spectrum with all the points it states, say nothing.
A spectrum with fewer points than `NPOINTS`, or with a word among its points, keeps the points before and is counted as not read whole. A spectrum with no point is left out and counted.

## Checks
- `tests/jcamp.rs`, `reader_mutations.rs` and the fuzz target `lettori_jcamp` use `tests/common_jcamp`, with invented numbers. `tests/test_lettori_parita_jcamp.py` compares the module with the CLI byte for byte. Browser: `tests_e2e/e2e_jcamp.py`.
- 18 public `.jsp` of JMS-T100LC and JMS-T100LP (NIST) give every point their `NPOINTS` states.
- 22 public files (11 `.jpf` of JMS-T100GC instruments, 11 JCAMP-DX of three archives, one with 356 spectra) give the same points as a separate reading of their text.
- Not seen: a `.jpf` with more than one spectrum, `NTUPLES` from a real LC-MS run, MS2 labels. The binary runs of JEOL instruments are not read: export them as CDF or mzML.
