# mzPeak (HUPO-PSI draft 0.9) on a minimal Parquet reader

Feature `mzpeak` of `crates/mzlab-lettori` (`src/mzpeak/`); the site has it in the module `aperti`, with every open format (`wasm-join.md`). App and CLI carry it through `tutte`. Reader contract and loading: `readers-module.md`. Read only: the writer waits until the specification is final (`docs/studies/RAW_ACCESS_STUDY.md`).

## The draft is pinned
- The version this reader is written for is `DRAFT = "0.9"` in `mzpeak/mod.rs` (the specification pages and the example files of HUPO-PSI/mzPeak of December 2026). The UI says it where it lists the formats (`err.file.notAccepted`, the file association of the app).
- An archive that says another version, or none, is opened with what can be read. The problem is written as the userParam `mzPeak note` of `<run>` in the mzML we write (`note_of`); nothing is refused for its version.

## Damaged archives (`mzpeak/damage.rs`)
- An archive opens with what can be read, and the read is partial (`Losses::members`, CLI exit 3): a member that the index lists and the archive lacks gives `warn.file.memberMissing`; a member whose bytes do not match the CRC-32 of the ZIP gives `warn.file.checksum`, because a changed byte can give wrong values that still decode. The `mzPeak note` names the members.
- Without the table of the spectra the arrays say how many scans there were (`Signal::entities`): 0 of N read, never 0 of 0. A damaged member that does not open is left out; when nothing is left to read, its error is the answer. The error of a member with a good checksum stays an error.
- The checksum reads each member once at opening, in pieces of 1 MB. A folder has no checksum: there only a missing file is seen.
- The page: the module gives the cause with the read report (`LETTORI_MOD.causes`), the row of the loading and the chip of the file list show it (`conv.row.checksum`, `conv.row.memberMissing`), also after a reload (`lossStore` in `lr.js`). «Open folder» takes every extension that a family opens alone (`OK` in `cartella-carica.js`).

## The Parquet reader (`crates/mzlab-parquet`)
- Written from the Apache Parquet format specification: no Arrow, no C library, no memory map (`ruzstd` and `flate2` only, both features that a build can turn off). Read by byte ranges from a `Source`, so a file in OPFS is never loaded whole. Every size comes from the file and is checked against `Limits` first (`Error::Memory`), never trusted for an allocation.
- Carried: PLAIN, RLE and bit-packed hybrid, RLE_DICTIONARY, DELTA_BINARY_PACKED, DELTA_LENGTH_BYTE_ARRAY, DELTA_BYTE_ARRAY, BYTE_STREAM_SPLIT; data pages v1 and v2; codecs UNCOMPRESSED, SNAPPY, GZIP, ZSTD, LZ4_RAW; nested lists with definition and repetition levels; footer statistics (row group bounds).
- Not carried (each an `Error::Unsupported`): encryption, the codecs LZO, Brotli and Hadoop LZ4, the old bit-packed level encoding.
- Files: `lib.rs` (`ParquetFile`, `Source`, `Limits`), `meta.rs` (footer, schema flattened to leaves), `thrift.rs`, `column.rs` (pages to `Column`), `rle.rs`, `delta.rs`, `snappy.rs` (also LZ4 blocks), `codec.rs`.
- Tests: `crates/mzlab-parquet/tests/encodings.rs` on pyarrow files in `tests/data` (`python3 tests/mzpeak_fixtures.py parquet` writes them again); cut and changed files never panic. Against pyarrow, every column of every official example matched value by value.

## The reader (`mzpeak/`, `ENTRY` id `mzpeak`, extension `.mzpeak`)
- An archive is an uncompressed ZIP (`container.rs`, by its central directory; a compressed member is refused) or a folder of the same files: `riconosci` takes a member `mzpeak_index.json` or the ZIP signature under the extension. The index names the members by `entity_type` and `data_kind`; the default names are used when it does not list one.
- The metadata tables (`spectra_metadata`, `_scans`, `_precursors`, `_selected_ions`, `chromatograms_metadata`) are held in memory (`table.rs`) and become an mzML text (`head.rs`, `spectra.rs`, `child.rs`, `chroms.rs`; every column is decoded once, never per spectrum) whose arrays are placeholders (MS:1002841). The same hook as for mzMLb (`np_rewrite::Externals`, `fill.rs`) puts the arrays of ONE spectrum back, read from the signal files (`signal.rs`), so a big file is never expanded. `open::mzml_numpress::open_data` does the rest.
- Signal files (`spectra_data` profile, `spectra_peaks` centroid, `chromatograms_data`): the array index is JSON in the Parquet footer (`spectrum_array_index`). Point layout: one row per point. Chunk layout: one row per chunk, with basic (MS:1000576), delta (MS:1003089) numpress linear (MS:1002312) and grid (MS:1003826) encodings and secondary arrays as lists, numpress bytes or a grid (`second.rs`).
- Grid encoding (`grid.rs`): a chunk row stores a model, its parameters and unsigned 32-bit indices (differences on the chunk axis, absolute on any other array). Models: linear (MS:1003824), square root (MS:1003825) and the two timsTOF ones of the official example, mobility (MS:9999001) and m/z (MS:9999002, a quadratic or cubic flight time that is inverted). An unknown model, a wrong count of parameters or a value that is not a number is an error that names the model, as the specification asks of a reader.
- Null marking and zero-run stripping (transforms MS:1003902 and MS:1003901): a null pair flanks each profile peak. The nulls are filled with the spacing of their neighbours (`nulls.rs`: the second median, or the quadratic model `polynomial_delta_coordinate_interpolation_parameters` for a lone point) and the intensity next to a null is zero, so a profile spectrum has the points the mzML of the same run has, except long runs of zeros that the file does not store.
- Optical (UV) spectra (`wavelength_spectra_metadata`, `wavelength_spectra_data`, `mzpeak/optical.rs`): each becomes an `MS:1000804` spectrum after the scans, never a scan.
- The matrix of the optical spectra comes from `open/mzml_uv.rs`, which serves every file of the numpress reader (numpress and zstd mzML, mzMLb, mzPeak): `scantable` keeps where those spectra are (`Table::optical`), and one spectrum at a time is read by the scan parser with its wavelengths in the place of the m/z.
- The map, the UV spectrum and the wavelength trace then come from `Reader::dad_data` (`dad.md`), and the mzML has the spectra with `conv.dad=true` (always in the page). A spectrum on another wavelength grid than the first is left out. In the `.wasm` the writer of UV spectra is the core feature `uv-out`.
- Ion mobility: a mobility array of a frame stays in the mzML text, and `open/mzml_frame.rs` makes `SpectrumExtra::frame` of it (points by m/z, equal m/z in the order of the file, kind of the array kept). The spectrum shown adds the points of equal m/z, as for a timsTOF. `ion_mobility_value` and `ion_mobility_type` of a scan or a selected ion become a cvParam. The numpress, gz and mzMLb readers share this code (feature `mobility`).
- Auxiliary arrays (`auxiliary.rs`): the arrays in the row of a spectrum or chromatogram. Uncompressed, zlib, numpress and zstd bytes are read. Charge and signal-to-noise arrays keep their term, any other becomes a named array (MS:1000786) with its name. They take the place of the columns when the signal file has no points for the row.
- An auxiliary array that cannot stand beside the points (another length, not numbers, an unknown compression, a second array of one kind, any array of an optical spectrum) is named in the `mzPeak note`, with the reason.
- The entries of a Parquet list are `item` (Arrow, the specification) or `element` (pyarrow today): `Table::load` takes both.
- Profile or centroid per spectrum comes from `spectrum_representation`; the mzML written keeps it.

## Limits
- An extra array of a frame that has equal m/z is left out of the mzML: it has one value per m/z, not per point.
- The mobility of a selected ion is written only through its scan; when the two differ it is a userParam.
- The `checksum` of the index is not read.
- The intensity unit written with a UV spectrum is mAU, as for the other formats: the unit of the file is not compared with it.
- Unknown CURIEs are named from a small local table (`names.rs`), not from the CV of the engine.

## Tests
- `crates/mzlab-lettori/tests/mzpeak_read.rs` on the pyarrow archives of `tests/data/mzpeak` (`python3 tests/mzpeak_fixtures.py` writes them again; values by formula): point layout with null marking, chunk layout, grid encoding, an unpacked folder, a version this reader was not written for, damaged and cut copies, a missing table, a changed byte in each member, a drift time for each point (`synth_mobility`), auxiliary arrays (`synth_aux`; no official example has one).
- The official examples (HUPO-PSI/mzPeak, commit 638597a) have no licence file, so they are in the private data repository (`dati/formati/aperti/mzPeak_ufficiali_psi`), where the tests find them (`MZLAB_DATI`; `MZPEAK_EXAMPLES=<folder>` wins). `small.mzpeak` and `small.chunked.mzpeak` are compared scan by scan with `small.mzML` (level, retention time, polarity, id, precursor, non-zero points, the TIC), `diaPASEF.grid.mzpeak` with its plain twin `diaPASEF.ref.mzpeak` (m/z within 1e-9, equal intensities and mobilities; no mzML of that run exists); the other examples open.
- UV: `crates/mzlab-lettori/tests/uv_spectra.rs` (`synth_uv.mzpeak`, a numpress and a zstd mzML, the official example with UV when it is there).
- Parity: `tests/test_lettori_parita.py`, `tests/test_lettori_parita_damaged.py` (module in Node = CLI, byte for byte).
