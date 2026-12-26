# Isodat reader (`.dxf`, `.cf`, `.did`, `.caf`, `.scn`)

`crates/mzlab-lettori/src/isodat/` (feature `isodat`, in the `.wasm` module `thermo`). Registry entry `thermo-isodat`. Isodat is the program of the Thermo isotope-ratio instruments (MAT 252 and 253, Delta, 253 Ultra). The format is not public. The layout was worked out from public files. The values were compared with those that isoreader (GPL) gives for the same files. No code of it is used.

| File | What | Traces |
|---|---|---|
| `.dxf`, `.cf` (older) | continuous flow: GC or EA in front | one for each collector of each gas |
| `.did`, `.caf` (older) | dual inlet: standard and sample in turn | one for each collector, `standard` and `sample` apart; a point is a read |
| `.scn` | the collectors against the clock, the high voltage or the magnet | one for each collector |

## File (`parts.rs`)
The file is a chain of objects, as the MFC library of Windows writes them. Numbers are little endian. A text is `FF FE FF`, its length and UTF-16. The first object of a class is `FF FF`, a version, the length of the class name and the name. A later one is a number of two bytes that counts all objects before it, so a reader that starts in the middle cannot use it. For this reason the parts are found by what they hold.

- **Recognised** by the first class, `CFileHeader` or `CScanStorage`, whatever the name. A `.dxf` is also an AutoCAD drawing. A file with the right name and a damaged start is taken when its first 64 KB hold objects of the format.
- **Points** (`flow.rs`): rows of an `f32` abscissa (seconds) and one `f64` for each collector, in mV. A `.dxf` has them twice, `OrigDataBlock` (acquired) and `RawDataBlock` (evaluated, first in the file). The acquired ones are read. The others fill in when the first are cut. A `.cf` has `Trace Data <gas>`. `Ratio Data` beside it is computed, and left out.
- **Collectors** (`cups.rs`): after the points of a gas, or as labels (`Mass 44`), or in the configurations of `CEvalIntegrationUnitHWInfoStore`. That list also has the resistor (`f64`, ohm) and the number of the cup.
- **Reads of a dual inlet** (`inlet.rs`): zero, 2, clock of the computer in ms, zero, version, number of collectors, then the values (`f64`). The clock starts again after 49 days. A `.did` names its reads (`Standard Pre`, `Sample 0`). A `.caf` does not: its first read by the clock is the standard, though it is stored with the sample.
- **Scans** (`scan.rs`): the abscissa is ms for `Clock`, else steps. For the high voltage, `CPlotRange` has the first and last value in kV. The date is in the last 20 bytes.
- **Peak table** (`table.rs`): before each peak, one record for each ion: flags, mass, version 1 to 3, number of the peak, then start, background, top, height, end and areas. The cells follow: label, format, gas, unit, reference, bytes of the value. The standards after the last peak have cells with the same labels: a repeated label ends the row.
- **Sequence line** (`info.rs`): a list of objects in `.dxf` and `.did`, a grid with a row of names and a row of values in `.cf` and `.caf`. A cut grid is not used, because only the number of its cells tells a name from a value.

## What is written
- Traces are chromatograms of kind `SIC`, with the id `SIM SIC Q1=44 name=CO2` and the unit `mV`. No spectra.
- A scan against the voltage or the magnet is no run in time. Its traces are `analog`, the id says the axis (`cup 1 m/z 44 against High Voltage (KV)`), and `method/1` has the warning `meta.notDecoded`.
- `method/1.fields`: `isodat:<gas>` (m/z, cup and resistor of each collector), `isodat:peak <gas> <number>` (the peak table), `isodat:cycle <n>` and `isodat:standard <n>` (results of a dual inlet), `isodat:sequence`, `isodat:messages`, `isodat:run` (H3 factor, integration time). Names and free texts are marked `identity`, so an mzML leaves them out by default. Numbers stay.
- mzLab does not compute delta values. It shows the ones of Isodat.

## Damaged and cut files
- A cut table keeps the points before the cut. Missing points, gases, reads or tail give `meta.truncated`.
- A `.dxf` ends with the numbers 1 and 2, a `.did` with 1 and 1, a `.cf` with its grid, a `.caf` with its rows of results, a `.scn` with its date.
- A file with no points is `err.file.isodatDamaged`.

## Checks
- `tests/isodat.rs`, `reader_mutations.rs` and the fuzz target `lettori_isodat` use `tests/common_isodat`, a writer with invented numbers. `tests/test_lettori_parita_isodat.py` compares the module with the CLI byte for byte. Browser: `tests_e2e/e2e_isodat.py`.
- 32 public files of 5 kinds against isoreader: the same traces, peak tables, results of the cycles, sequence lines, H3 factors and integration times. In one peak isoreader gives `Is Ref.?` of the next one; here it is the one of the file.
- Not seen: files of Qtegra (another program), `.imexp`, runs with more than one configuration of the resistors.
- The app does not register these extensions with the system: `.dxf` belongs to drawing programs and `.caf` to audio ones.
