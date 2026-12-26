# Runs with no mass spectra: `.arw`, `.cmbx`, `.prm`, `.dat`, `.res` and the others

A file with the traces of an LC or a GC and no mass spectra is a sample with zero scans. Its traces have a name and a unit, and a diode array gives its matrix (`Reader::dad_data`, `dad.md`).

| File | Program | Reader | `.wasm` module | Guide |
|---|---|---|---|---|
| `.arw` | Empower, Millennium (Waters) | `empower-arw`, `mzlab-lettori/src/traces/empower.rs` | `misc` | below |
| `.cmbx` | Chromeleon 7 (Thermo Fisher, Dionex) | `chromeleon-cmbx`, `mzlab-lettori/src/traces/chromeleon/` | `misc` | below |
| `.prm` | Clarity (DataApex) | `clarity-prm`, `mzlab-lettori/src/traces/clarity.rs` | `misc` | below |
| `.dat`, `.dat.asc` | EZChrom Elite (Agilent, also sold by Hitachi and VWR) | `ezchrom`, `mzlab-lettori/src/traces/ezchrom.rs` | `thermo` | below |
| `.res`, or the `.zip` of an export | UNICORN (Cytiva, GE Healthcare) | `unicorn`, `mzlab-lettori/src/traces/unicorn/` | `misc` | below |
| `.unt`, `.u2` | HyStar 3 (Bruker) | `bruker-lc`, `mzlab-lettori/src/bruker/lc_only.rs` | `bruker` | `bruker.md`, "HyStar 3" |
| `.ch`, `.uv`, or a `.D` folder of them | ChemStation (Agilent) | `agilent-d`, `mzlab-core/src/agilent/run.rs` | `agilent` | `agilent-detectors.md` |
| `.dx`, also with its mass spectra beside it | OpenLab CDS 2 (Agilent) | `agilent-dx`, `mzlab-core/src/agilent/reader/dx.rs` | `agilent` | `agilent-detectors.md`, "OpenLab CDS 2" |
| `.gcd`, or an `.lcd` with no masses | GCsolution, LabSolutions (Shimadzu) | `shimadzu`, `mzlab-lettori/src/shimadzu/lss.rs` | `shimadzu` | `shimadzu.md`, "Detectors" |

`mzlab-lettori/src/traces/mod.rs` is the reader the first six share: a format gives a `Source` (the names of its samples, the traces of one of them, what the file says of it) and `TraceReader` does the rest. The traces of a sample are read when it is opened. A new format of this kind needs only its `Source`.

Rules for all of them:
- A pressure goes to pascal, an absorbance in AU to mAU. Other units stay as they are.
- A damaged part leaves the others. The row says `warn.raw.detectorLost` with the number of traces not read whole.
- A file that gives nothing is refused: `err.file.traces` with the reason (the first five of the table), or the key of its maker.

## `.arw` (Empower)
A text the user exports. No code of another reader was used.
- Lines end with CR, LF or both. Fields are divided by tabs, texts are in quotes, the encoding is Latin-1.
- The first lines are optional and the user chooses them. Either one line has the names and the next the values, or each line has a name and its value. All go in the method document. `Channel` names the trace, or else `Detector`.
- A trace has a line per point: minutes, value. The unit is not in the file unless the user exports `Det. Units`.
- A matrix has a line that starts with `Wavelength` and gives the nm, a line `Time`, then a line per spectrum: minutes, values in AU.
- A decimal comma is read as a point.
- The last line of a file that does not end with a line end may lack digits: it is left out and the row says so.
- Sony cameras use `.arw` for photos. A file with a zero byte in its first 4096 is not taken.

## `.cmbx` (Chromeleon 7)
A backup of a sequence. The layout comes from the public documentation of rainbow and from the files. No code was copied. Checked on two public backups with 38 injections: one channel of an injection equals the CDF export of the maker's program, point by point.
- The file is a zip. The first file is a `.cmd` with the items of the sequence. Then come the raw files, one for each channel, and `header.xml` at the end, which says the raw file of each id. A copy that lost the end still opens: the files are found from their own heads and a raw file from the time in its id (`2024\01\02\101112013.raw` is `3_101112013.raw`).
- **`.cmd`** (`items.rs`): a protocol-buffer message. Field 18 is the head of an item, 19 its body, in the same order. Head: type at 3.3, id at 5, id of the parent at 6. The types used are `Sequence`, `Injection` and `Signal`.
- A signal: name at 28, id of the raw data at 5.6, number of points at 5.3.4, unit at 5.3.6.3, quantity at 5.3.6.4. An injection: name at 28, position at 19.5, volume at 19.6 (µL), time at 19.7.1, methods at 40.
- Every injection is a sample, in the order of the times. Its detectors come first, then the curves of the instrument (pressure, temperature, flow).
- **Raw file** (`points.rs`): sections of a tag of 8 bytes, a length (`u64`, with these 16 bytes) and a body of about a minute.
  - `PtsDDCmp`: four numbers (version, 0, bytes unpacked, bytes packed), a byte for the size of the window, an LZMA2 stream (`lzma2.rs`). It unpacks to pairs of `f64`: minutes, value.
  - `PtsLDiff`: the first time (`f64`), then numbers: version, points per minute, the two terms of the ratio that scales the values, the first value, the steps from one value to the next. A zero with a minus sign ends it.
  - A number has 6 bits in its first byte and 7 in each of the others, the lowest first. Bit 7 says that another byte follows, bit 6 of the first byte is the sign.
- **Not read**: the spectra of a diode array (`SpectraField`, 3D) and a Thermo `.raw` inside the backup. They count as detectors not read and the method document names them. No public file with a diode array was found.

## `.prm` (Clarity)
The layout comes from the public documentation of rainbow and from the files. Checked on four public runs: the signals equal the CDF export of the program, with the same count, first, last and highest value and unit.
- Bytes `5A A5`, a head of 0x100 bytes, then an archive that starts with the text `Root`. A text is `FF FE FF`, a count of characters (longer counts after `FF`), UTF-16.
- A value is a byte with the length of its name, the name, a byte for the type, the value: 1 `i32`, 2 `f64`, 3 text, 4 bytes after their `u32` length, 5 the same packed with gzip, 6 a date (`f64`, days from 30 December 1899). The reader takes the values in their order and does not build the tree.
- **A detector**: `RAWData6` (packed `f32`), `RAWSize` (points), `MinTicks` (points per minute), then `DetName`. `CountOfDetectors` says how many there are.
- **Units**: `BaseUnitValid`, `BaseUnit` and `CoefToBase` come before the `Name` of the detectors they serve, and serve every `Name` up to the next `BaseUnitValid`.
- **A curve of the instrument**: sections `Time` and `Signal`, each with an `Array` of `f64`, then the unit and `AxisName`.
- **Diode array**: `WaveFrom`, `WaveTo`, `SampleRate` (spectra per second), `SPoints`, `TPoints`, `DataFloat` (packed `f32`, a spectrum after the other).
- The run starts at the `Date` before the line of the log of type 19716. `RTFComments` is the last value of a whole file.

## `.dat` and `.asc` (EZChrom Elite)
The names of the streams come from the documentation of yadg, the layout from the files. Checked on two public runs: each trace of the `.dat` equals the `.asc` of the program within the rounding of the multiplier.
- `.dat` is an OLE container. `Chrom Header`: the start at byte 8 (`f64`, days), then from byte 16 texts with a byte for their length: method, sample, version of the program, user.
- `Detector Trace Handler` tells the traces: the key (`0`, `100`), the number 1 (`u32`), the name, the seconds between two points (`f32`), the unit, the value of a count (`f32`).
- `Detector Data/Detector <key> Trace`: the count of points at byte 4, `i32` counts from byte 20. The step and the value of a count come again 20 bytes after them.
- **Not read**: `3D Data`, the spectra of a diode array (56 bytes when there are none). They count as a detector not read. A cut `.dat` that lost the directory of the container is refused.
- `.asc` has lines of a name and a value for each trace (tabs or commas), then the counts, one in each line, a trace after the other. `Sampling Rate:` is in points per second.
- Both are in the module `thermo`. The site chooses the module by the name of the file, so every reader of a `.dat` must be in one module, which tells them by their content.

## `.res` and `.zip` (UNICORN)
The layout comes from the descriptions of PyCORN and from the files. Checked on one public `.res` and five public exports.
- **`.res`** (versions 3 to 5, `res.rs`): bytes `11 47 11 47`, `UNICORN` at 24, the user at 118. The list of blocks goes from byte 686 to the number at byte 12, 344 bytes each: the kind (bytes 6 and 7), a name at 8, then from 304 the size, a number not used, the address, and where its rows start.
- A block has axes of 78 bytes from byte 6: name at 4, unit at 44, factor (`f64`) at 62. A row of a curve is two `i32`, volume and value. The time is the row by the factor of the first axis.
- Fractions, injections and the log have rows of 180 bytes: minutes, ml (`f64`), text. They go in the method document.
- **`.zip`** (versions 6 and 7, `zip.rs`): `Result.xml`, an XML for each chromatogram, and for each curve a zip in the zip (`Chrom.1_1_True`) with `CoordinateData.Amplitudes` and `.Volumes`: `f32`, bare or as an array of .NET (22 bytes, the count, `0B`). Zeros may follow the end of the inner zip.
- Each chromatogram is a sample. A curve against the volume gets the times at which those volumes passed, from a curve that has both.
- Such an archive means something only whole: `file unzip`, the site and the app write it as `NAME.Result` (`zipread/result.rs`, `zip-open.md`), and this is the file the reader opens.

Tests: `tests/traces_only.rs` (files built by `tests/common_traces/mod.rs`, invented values), `chromeleon/lzma2_tests.rs`, `reader_mutations.rs`, `tests/test_lettori_parita_traces.py` (site and CLI write the same bytes), `tests_e2e/e2e_traces.py`.

## On the Data page
A file with no scans has the engine kind `pda` or `analog`. The page shows both as the experiment type `trace` (`esperimenti.js`, `ESP.tipo`): read from the file, never picked by hand. It opens on one chromatogram with the first signal (`ESP.segnale`: diode array, first detector, pressure). When none of the files shown has the signal of the panel, the panel goes to the first signal of the first file (`rawSeries`). A diode array also has its map and, with a double click, its UV spectrum. The browser test is `tests_e2e/e2e_traces.py`.
