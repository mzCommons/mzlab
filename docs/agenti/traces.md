# Runs with no mass spectra: `.arw`, `.cmbx` and the others

A file with the traces of an LC or a GC and no mass spectra is a sample with zero scans. Its traces have a name and a unit, and a diode array gives its matrix (`Reader::dad_data`, `dad.md`).

| File | Program | Reader | `.wasm` module | Guide |
|---|---|---|---|---|
| `.arw` | Empower, Millennium (Waters) | `empower-arw`, `mzlab-lettori/src/empower.rs` | `aperti` | below |
| `.cmbx` | Chromeleon 7 (Thermo Fisher, Dionex) | `chromeleon-cmbx`, `mzlab-lettori/src/chromeleon/` | `aperti` | below |
| `.unt`, `.u2` | HyStar 3 (Bruker) | `bruker-lc`, `mzlab-lettori/src/bruker/lc_only.rs` | `bruker` | `bruker.md`, "HyStar 3" |
| `.ch`, `.uv`, or a `.D` folder of them | ChemStation (Agilent) | `agilent-d`, `mzlab-core/src/agilent/run.rs` | `agilent` | `agilent-detectors.md` |
| `.dx`, also with its mass spectra beside it | OpenLab CDS 2 (Agilent) | `agilent-dx`, `mzlab-core/src/agilent/reader_dx.rs` | `agilent` | `agilent-detectors.md`, "OpenLab CDS 2" |
| `.gcd`, or an `.lcd` with no masses | GCsolution, LabSolutions (Shimadzu) | `shimadzu`, `mzlab-lettori/src/shimadzu/lss.rs` | `shimadzu` | `shimadzu.md`, "Detectors" |

`mzlab-lettori/src/traces.rs` is the reader the first three share: a format gives a `Source` (the names of its samples, the traces of one of them, what the file says of it) and `TraceReader` does the rest. The traces of a sample are read when it is opened. A new format of this kind needs only its `Source`.

Rules for all of them:
- A pressure goes to pascal, an absorbance in AU to mAU. Other units stay as they are.
- A damaged part leaves the others. The row says `warn.raw.detectorLost` with the number of traces not read whole.
- A file that gives nothing is refused: `err.file.traces` with the reason (`.arw`, `.cmbx`), or the key of its maker.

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

Tests: `tests/traces_only.rs` (files built by `tests/common_traces/mod.rs`, invented values), `chromeleon/lzma2_tests.rs`, `reader_mutations.rs`, `tests/test_lettori_parita_traces.py` (site and CLI write the same bytes), `tests_e2e/e2e_traces.py`.
