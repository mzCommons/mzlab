# Bruker timsTOF reader (`.d` with `analysis.tdf` or `analysis.tsf`)

`crates/mzlab-lettori/src/bruker/` (feature `bruker`, `.wasm` module `bruker`, ceiling 524 288 B; measured after `wasm_opt -Oz`: 416 514 B with `ruzstd`). Registry entries: `bruker-tdf` (members `x.d/analysis.tdf` + `analysis.tdf_bin`) and `bruker-tsf` (`analysis.tsf` + `analysis.tsf_bin`); a `-wal` next to the database, if present, is read (the last confirmed frame wins).
- `analysis.baf` (Q-TOF before the timsTOF, FT-ICR) has its own reader, `bruker-baf`, and its own module: `docs/agenti/bruker-baf.md`. The MALDI samples of the flex series (`fid` with `acqus`, or the `.mcf` containers of flexImaging): `docs/agenti/bruker-flex.md`. The same containers of an FT-ICR: `docs/agenti/bruker-mcf.md`. The ion traps (`analysis.yep`): `docs/agenti/bruker-yep.md`.
- Bruker folders without `analysis.tdf`/`.tsf`/`.baf`/`.yep` that the module does not read are recognized (`Forse`, `legacy_key` in `tdf_helpers.rs`) to say what they are: `ser` or `fid` directly in the `.d` folder without the settings of an FT-ICR (`docs/agenti/bruker-ftms.md`) → `err.file.brukerFtms`, a `fid` next to `acqu`/`acqus` that is not of the flex series (NMR) → `err.file.brukerFlex`; the first says what is missing.
- The page gives the same key to such a folder (`BrukerD.toModulo` in `agilent-d.js`).
- A database without its `_bin`, a `_bin` without its database or a database that is not SQLite (empty or cut copy) are `Forse`: `open` gives `err.file.brukerNoBin` (`name` = folder, `file` = the missing file) or the SQLite error with key; the page does the same count (`BrukerD.missing` in `agilent-d.js`).
- A frame of the index that names an absent or unusable row of `MzCalibration` (`MzCal::validate`): its m/z cannot be computed, so its spectrum leaves the index on opening and is counted (`Lettore::missing`, cause `warn.bruker.noCalibration`, `BrukerReader::uncalibrated`), the rest is read; only a run in which no frame is left is `err.file.brukerCalibration` (`frame` = `Frames.Id`).
- A damaged or cut `.tdf`/`.tsf` or `_bin`, or one with an unread layout (SQLite page, zstd block), is `err.file.brukerDamaged` when it stops the run: the warning text does not show the reader's detail (`detail`, written by the CLI after the key). A damaged auxiliary table (`GlobalMetadata`, `TimsCalibration`, `PropertyDefinitions`, `GroupProperties`) keeps the rows read before the damage and is flagged in `Data::damaged` and in `method/1.warnings` as `meta.damaged`; the run is read.
- A frame whose block does not decode (zstd, sizes) leaves the spectrum without points and counted, and is worth 0 in the BPC (`traces.rs`), never the whole run. The count comes from reading the spectra (`readers::Skips`): a BPC requested alone does not count it.
- Damaged pages or records of the database (`sqlite_min/walk.rs`, `tolerant` mode that `open` turns on): a page that cannot be read or does not add up (type, count, cycle) is left out with what depends on it, a record that does not decode is left out alone; they are counted per table (`Sqlite::left_out`) and go into `method/1.warnings` («table T, P damaged pages and R damaged records left out»).
- Zeros at the end of the database: a blank page, a table whose text has a NUL, and a record whose last number is all zero bytes are damaged. SQLite writes 0 as a value without bytes in a column with a type, so only tables whose columns all have one are checked (`Table::typed`).
  The frames of a lost page are not in the index. Losses (`tables::unlisted`, `warn.file.damaged`): for the tables that list spectra, at least one per page or record; for `Frames` the numbers missing from its sequence when they are more. Strict mode stays the default of `Sqlite`.
- Cut `*_bin` and frames without calibration together: `losses` keeps the cause `warn.file.brukerCutBin` and counts both; the spectra without calibration are also counted in `method/1.warnings` (`meta.damaged`, `BrukerHeader::uncalibrated`), so both causes are stated.

## Module files
- `sqlite_min.rs`, `sqlite_schema.rs`, `sqlite_wal.rs`: read-only SQLite 3 reader without an SQL engine (no `rusqlite`). Table b-tree pages (5, 13) and index pages (2, 10, for `WITHOUT ROWID` tables, with reordered columns: primary key first), overflow, WAL log. Iterative walk with every pointer, length, depth and page count passed through `Limiti`; a page already seen or a cycle is an error, not an infinite loop.
- SQLite overflow: a chain that returns to a page, or a cell that declares more bytes than the file's pages hold, is `err.file.brukerDamaged` (`tests/robustness_sqlite_overflow.rs`), never the same value copied over again.
- `block.rs`: `tdf_bin` blocks. `zstd()` uses `ruzstd` only after reading the window and size announced by the zstd frame header (the ceiling is `Limiti.byte`) and requires the exact expected size. A block starts with `u32` length, `u32` number of scans (`ns`), then the data.
- `calib.rs`: m/z calibration. `tables.rs`: database tables. `spectra.rs`: spectrum slicing (`stretches`: the scan ranges merged and passed to the per-scan offsets `Picchi::inizio`; `summed`: merge by TOF index, 11-bit radix of 1024 points). Bench: `examples/bruker_bench.rs` (`measurements-formats.md`). `tsf.rs`: TSF blocks. `header.rs`: `method/1` and mzML header. `tdf.rs`: `ENTRY`, `BrukerReader`. `lc.rs`: the traces and the diode array of the LC.

## Tables read
`Frames`, `Precursors`, `PasefFrameMsMsInfo`, `DiaFrameMsMsWindows`, `DiaFrameMsMsInfo`, `PrmFrameMsMsInfo`, `PrmTargets`, `FrameMsMsInfo`, `MzCalibration`, `TimsCalibration`, `GlobalMetadata`, `Properties`, `PropertyDefinitions`, `GroupProperties`. A missing table has no rows (not an error). Every key of `GlobalMetadata` ends up in `fields` (origin `bruker:global`); operator, serials, paths, folders, computer and user are marked `identity`.

## Blocks (`Frames.TimsId` = offset in `tdf_bin`)
- Compression 2 (`TimsCompressionType`, zstd): inside the zstd, `ns + 2·np` `u32` words written in 4 byte planes (all the 0 bytes, then the 1 bytes, ...). The first `ns` are the header (scan `s` has `word[s+1]/2` peaks, the last one the rest of `NumPeaks`); then pairs (TOF index delta, intensity). The accumulator starts at `u32::MAX`: the first TOF index of a scan is delta−1.
- An unknown `TimsCompressionType` (any value but 1 and 2, TDF only; a missing key stays 2) is settled at opening (`guess.rs`).
  The layouts 2 then 1 try the first three frames with points and the checks of the block (zstd size, scan count, peak counts).
  The first that passes them all reads the run, and `method/1.warnings` gets `meta.versionGuessed` naming the value and the layout.
  None passing is `err.file.brukerDamaged` at opening (the detail names the value), not at the first frame of a long conversion.
  Test: `tests/bruker_compression_guess.rs`. A TDF schema newer than `NEWEST_SCHEMA` (3.8) is read by table and column name and gets the same `meta.versionGuessed`; a TSF has its own numbers and no note.
- Compression 1: `ns+1` `u32` offsets, then for each scan an LZF stream of `i32` words: a negative word skips |v| TOF indices, a non-negative one is an intensity at the current index, which then advances by 1. The number of scans is the one written in the block (the whole ramp, e.g. 985), not the one in the `Frames` table.
- Cut `*_bin` (interrupted copy): on opening `tagliati` (`tdf_helpers.rs`) flags the frames whose block does not end inside the file (a block ends where the next begins; only the header of the last one that starts in the file is read); their spectra leave the index, `Lettore::missing` counts them and the rest is read (TIC, BPC, mzML, `.mzidx`). `Reader::losses` gives declared, read and the cause `warn.file.brukerCutBin` (`tdf::CUT_BIN`), written in `conversion/1` of the mzML by the module and by the CLI (which exits with 3).
- TSF: `u32` length of the whole block (header included, as in the TDF), `u32` size of the zstd lines; the lines are `NumPeaks` TOF positions `f64` then `NumPeaks` intensities `f32`; the profile fills the rest of the block: zstd, `DigitizerNumSamples` `u32` samples, byte-transposed (all the lowest bytes first).
- TSF TIC: `Frames.SummedIntensities` for every frame, in the index and as `total ion current` of the spectrum in the mzML (the figure msconvert writes; the profile samples add up to another one), so opening does not decode for it. A BAF takes its totals from the file too; the MS1 points of a TDF add up to the table's raw figure. The index build still decodes each profile once; `ruzstd` is a patched copy (`crates/vendor/ruzstd/`) because the profiles are mostly zeros.
  The profile wins over the lines, as in msconvert and in the BAF; a sample is kept if it or a neighbour is nonzero. Lines are used when there is no profile, it holds only zeros or it cannot be unpacked. Against msconvert on a public fleX run: same points, intensities and m/z. Measured on 85 frames of a public MALDI deposit: every block ends at offset + first size; read as «profile size» it made the MS1 frames look cut (`warn.file.brukerCutBin`, 0 spectra).

## m/z (`MzCalibration`, `ModelType` 1)
`t = DigitizerDelay + DigitizerTimebase·tof`. With `k = 1e6/√C1`, `u = t − C0 + C2·C4`, `s = 2u / (k + √(k² + 4·C2·u))`, `m/z = s² − C4`. No centering shift. Per-frame temperature correction: `m/z · (1 − 1e-6·(dC1·(T1frame − T1cal) + dC2·(T2frame − T2cal)))`. Non-finite constants or `C1 ≤ 0` give an error with a key, not numbers.

`ModelType` 2 (otofControl 6 and later, #8328): the same law without the shift `C4` (`C3` and `C4` repeat `C0` and `C2`), then the temperature factor, then `m/z − P(m/z)`.
`C5` and `C6` are the m/z of the first and of the last calibrant, `C7` the number of coefficients of `P`, `C8` and the next ones the coefficients, the constant first. Past an edge of the range the
correction is `P(edge)·exp(−d²)`, `d` the distance in m/z: the residual of a BAF run (`brukerbaf/calib.rs`, `residual`). Checked on two public runs: every m/z of msconvert within 1e-7 ppm.

## Intensity
They are raw counts (those of the block). `SummedIntensities` and `MaxIntensity` of the `Frames` table are normalized to 100 ms: the TIC of the index is `SummedIntensities·AccumulationTime/100`. Equal TOF indices in the same spectrum are summed (msconvert leaves them as separate points: same sums).
- LC program (`hystar.rs`): `lc` of the `method/1` from `*.m/hystar.method`, XML as text inside XML. Read: `GradientItem` (seconds, µL/min, share of B from 0 to 1) and `OvenTemperature` of a nanoElute. The page passes the file under its own path (`BrukerD.HYSTAR` in `agilent-d.js`).
- Chromatograms: TIC (MS1 from `Frames`, MS2 summed from the points: when the spectrum is decoded, else at the call of `index`; probe, mzML, `conversion/1` and the SRM test ask for `index_without_tic`, and the index build and the provisional TIC for `index_rows`, without decoding frames: `crates/mzlab-lettori/tests/bruker_without_tic.rs`, `bruker_index_threads.rs`).
- BPC: the maximum of the 32-bit intensities of every survey spectrum; the reader keeps the maximum of every spectrum already decoded (`maxima`, `traces.rs`), so the BPC after a full round (`.mzidx` index, mzML) decodes no frame again. Test: `bpc_equal_before_and_after_the_round_trip` (`tests/robustness_bruker.rs`).

## Spectra
- `MsMsType` 0 (MS1): one frame is one spectrum, summed over the mobility ramp.
  It keeps one point per TOF bin, so a peak is 3 to 5 points under a centroid label. The reader leaves them (the views and the mzML are the file).
  The detection of features joins them: `centroids/bins.rs` finds the bin (`distance / sqrt(m/z)` is one number) and `centroids/bins_index.rs` gives an index of the joined peaks, made a block at a time. Nothing the size of the run is held: the table takes longer (three times on a 240 MB folder), not more memory.
- 8 (DDA-PASEF): one spectrum per (frame, precursor), rows of the same pair merged, scans summed, with isolation (`IsolationMz`, `IsolationWidth`) and CE; order: first scan of the window (like msconvert). In the `<precursor>` of the mzML the selected ion is `MonoisotopicMz` (or `LargestPeakMz`), the window center `IsolationMz` and the charge `Charge` of `Precursors` (a charge of 0 or empty is not written); test `tests/bruker_precursor.rs`.
- 9 (diaPASEF): one spectrum per window of the group (`DiaFrameMsMsInfo` → `DiaFrameMsMsWindows`) and per cycle.
  A quadrupole that moves while the ramp runs (synchro-PASEF) has a window per mobility scan: hundreds of MS2 spectra a frame, of a few points each. The list, the mzML and the index keep them.
  Flow asks `Reader::join_moving_windows` first (`sweep.rs`): consecutive windows of a frame whose centre moves by at most a quarter of the width are joined while the centres span at most half of it.
  An ion nearer to the middle of a joined window was then isolated in all of its scans. The window goes from the lowest to the highest edge, the energy is the mean, the id is `frame=2 window=1-12`; no point is lost.
  `flow auto` and `flow batch` read the facts of the file on the joined windows too (`idx_cache::joining`), unless `--cache` is given: the cache keeps the index of the file.
  `prov.json` says `moving_windows` with the spectra before and after. Plain diaPASEF is not touched. Tests: `sweep_tests.rs`, `tests/bruker_sweep.rs`, `flow_centroid_sweep_tests.rs`.
- 10 (PRM-PASEF): one spectrum per row of `PrmFrameMsMsInfo`.
- Other types: one spectrum per frame, level 2 if `FrameMsMsInfo` exists.
- Scan ranges are half-open [start, end), from 0. The filter strings contain neither «SRM», «MRM» nor «CRM» (so they are not mistaken for triple-quadrupole traces).
- The mobility of each point does not enter the engine: only the mzML has it (see Ion mobility). In `fields` of every spectrum are the TIMS scan range and its 1/K0 range.

## Ion mobility (`TimsCalibration`, `ModelType` 2)
`V = C2 + (C3 − C2)/C1·(n − C0 − C4)` and `1/K0 = 1/(C6 + C7/V)` (V·s/cm²), with `n` the 0-based scan of the ramp (`mobility.rs`). In negative mode `C2` and `C3` are negative and `V` is taken without its sign (#8329); `CollisionEnergy` is negative too, and is read as a size. `Frames.TimsCalibration` names the row of each frame.
- Leaving out `C0` (1 in every file seen) moves every value by one scan. Check the offset with `Precursors.ScanNumber` and combined spectra; some old public per-scan mzML files are one scan off.
- `SpectrumExtra::frame` (`mzmlwrite/frame.rs`) carries the points before the sum, one per TOF index and scan, sorted by m/z, with the 1/K0 of each. The mzML holds them with the array `MS:1003008`, 32-bit floats (short logged floats with `--numpress`, error under 1e-4). The engine, TIC, BPC and XIC of the `.d` use the sum. A frame that does not add up to the spectrum given (filtered points, centroids) is ignored.
- A spectrum cut from a frame has `MS:1002815` in its `<scan>`: at `Precursors.ScanNumber` for DDA-PASEF, else at the middle of its scan range.
- No usable row (missing table, another model, constants that give no positive 1/K0 along the ramp) or TSF: the summed points are written. A TDF run then has the warning `meta.notDecoded` with the count of frames, and `conversion/1` lists the gap.
- Cost, measured on a whole DDA-PASEF run: about 3 characters of mzML a point for the mobility (2 with `--numpress`), and more points than the sum: the file grows by about 70%. Conversion time did not change much. 64-bit mobility would take a quarter more; a higher zlib level gains 1%.
- Read back (`mzml/peaks_mobility.rs`, any mzML with a mobility array and ascending m/z): points of equal m/z are added, so XIC, BPC and features equal those of the `.d`. `Mobility::apart` keeps the points of the file.
- Not done: maps, CCS.

## Recalibration (`recal.rs`, #8330)
DataAnalysis, MetaboScape and TASQ write `calibration.sqlite` beside the run. Each row of `CalibrationState` is a state; the last `Id` is the one the Bruker programs and msconvert use, and the reader too.
- `FrameMzCalibrationMapping` names the row of `FrameMzCalibration` of each frame: `ModelType` and `C0`.. as in `MzCalibration`, with the temperature already inside (no `T1`, `dC1`). `DigitizerConstants` has the time base of the state. `TimsCalibrationMapping` and `TimsCalibration` do the same for 1/K0.
- `method/1` says the state (`bruker:CalibrationState`: date and program) and the constants in use. The file is among the sources of the mzML.
- A file that does not open, or a state without a usable mass law for a frame, changes nothing: the masses are those of the acquisition and the run says `warn.bruker.recalibration`, as for a `Calibrator.ami`. A file with no state says nothing.
- A BAF run has the same file, with a law for each spectrum number: `bruker-baf.md`.

## The LC (`lc.rs`, for `bruker-baf` too)
HyStar 4 and later writes what the LC measured in `chromatography-data.sqlite`, beside the mass data.
- `TraceSources` names each trace (`Pressure - [bar]`: name and unit; `Unit` is a code: 2 µL/min, 3 bar, 4 %, 5 °C, 9 mAU, used only when the name has no unit). `TraceChunks` holds the points in blocks: `Times` in seconds (64 bit) and `Intensities` (32 bit), little-endian. A trace with no block is not listed. `Type` 1 is a mass chromatogram, which the mass data give already: left out. `Type` 3 is an optical signal, also when it has no unit (Agilent driver). One Thermo driver writes every point three times: equal points count once.
- `SpectrumSources` is the diode array (`XAxis` in nm, 64 bit) and `Spectra` its rows (`Time` in seconds, 32-bit values in mAU): `Reader::dad_data`, `DAD TWC` and the routes of `dad.md`. With two detectors that have spectra the first is read and the other is counted.
- The traces follow TIC and BPC. A pressure goes to pascal; two devices with the same trace name get `#` and the number of the trace.
- `TimeOffset` was 0 in every file seen and is not applied; msconvert does not apply it either.
- What does not decode (a block of odd length, a spectrum of another length, a damaged page, a file that is no database) is counted as a detector not read whole (`Losses::with_detectors`, `warn.raw.detectorLost`): the scans are always read. A `-wal` of this file is not read.
- Checked on two public Q-TOF runs: every trace equal to msconvert, point by point; msconvert does not write the UV spectra. The layout is the same in the files of 14 public studies (HyStar 4.1 to 6.3; Elute, Agilent, Dionex, Thermo and Waters pumps).

### HyStar 3: `.unt` and `.u2` (`unt.rs`, `u2.rs`)
Older runs (`analysis.baf`, `analysis.yep`) have the same data in two files of any name beside the mass data. They open alone too (`lc_only.rs`, `traces.md`). Both start with `#BFALCCHROM#`. Little endian. Worked out from the files, no code of another reader used.
- **`.unt`**, the traces. The head has 0x45C8 bytes. Blocks of `f32` follow, each with 40 bytes after it: what it holds (`u16` at 0), its rate (`f64` at 8), its values (`u32` at 20), then `f64` 1 and -1, which never change and mark the end of a block. A block of times (minutes) serves the blocks after it.
- What a block holds: 0x10 times of the mass data, 0x20, 0x40 and 0x101 other times, 0x02 and 0x80 UV (mAU), 0x102 to 0x104 pump pressure (bar), 0x105 flow, 0x106 to 0x109 %A to %D. 0x04 is the mass trace, left out.
- Head: channels from 0x1ED0, 584 bytes each (type `u32`, 1 for UV; name at 0x20, a wavelength as `254` or `254.000000`). A channel that measured nothing has one zero at time zero and is left out. Detector at 0xC60. Program of the pump: rows at 0x3490, what each sets at 0x37B8 (2 is the flow), values at 0x3940.
- The file does not say the unit of the flow, and pumps write mL/min or µL/min. The program is in mL/min: the unit is given only when the measured flow agrees with it.
- The pump is read more often than it answers: of the points at one time the last is kept.
- **`.u2`**, the diode array. Values per spectrum `u32` at 0x24, unit at 0x40, spectra `u32` at 0x154, detector at 0x1CC. The wavelengths (`f32`) start at 0x700; only the first ones, positive and rising, are real. Records from 0x4700: time (`u32`, ms), size (`u16`), first value (`i32`), then `i16` steps. Each value is the one before **minus** its step, in 0.01 mAU. Checked against the UV trace of the `.unt` of the same run.
- A `.u2` with a head alone (0x1C00 bytes) is a run without a diode array: no trace and no notice.
- Checked on eight public runs of ion traps and Q-TOFs.

## Index build (speed)
- Each frame is decoded once (`tdf_rows.rs`). The app and the command line decode on the threads of `mzidx_par` (4 cores or more, same bytes), the site on decoder workers (`index-helpers.md`).
- A run of over 500,000 spectra stays on one thread (Synchro-PASEF: each decoder would list every spectrum again; 18.9 s and 2.9 GB against 16.5 s and 1.6 GB).
- Measured on 4 vCPU, before and after: diaPASEF 1.1 GB 52 s to 30 s, TSF imaging 2.5 s to 1.4 s, 83,000 spectra 3.4 s to 2.8 s.
- The site reads the `.d` through the module and does not use threads. The engine asks it for `index_rows` (no frame decoded for a sum) until the scans are read, so no frame is decoded twice there either (`external.rs`).

## Method and header
`method/1` from `GlobalMetadata`, `Properties` and the calibrations (`MzCalibration`, `TimsCalibration`); `mzml_header` with `Header::run_params` = `("mzLab method/1", document)`, instrument, serial, software, `startTimeStamp` and SHA-1 of `analysis.tdf` (TDF only); components quadrupole + time-of-flight + microchannel-plate detector (the file does not name them), from which the scan table reads high resolution (`hr1`, test `a_timstof_is_high_resolution`).

## Tests
- `cargo test -p mzlab-lettori --features bruker`: unit tests (varint, columns, calibration, TSF) and `tests/robustness_bruker.rs` (SQLite and `tdf_bin` built in the test: confirmed WAL, unconfirmed and with wrong checksum, `WITHOUT ROWID`, page cycle, long varints, fake zstd and with a huge window, lying peak counts, truncations at every step, `tdf_bin` cut inside a frame, BAF, Agilent folder); `tests/test_lettori_parita.py` (`test_a_partial_bruker_folder_equals_cli`): same mzML from the module and from the CLI for a cut folder.
- `tests/bruker_data.rs` (real data with `MZLAB_DATI`, skipped without it): comparison with the msconvert mzML (`combineIonMobilitySpectra`) on a DDA-PASEF run and an MRM one with compression 1: maximum difference 0.07 ppm on m/z, same intensity sums; a clean diaPASEF folder; the synthetic folders of timsrust; every point of the mzML we write against the combined reference, 1/K0 equal in 32 bits.
- `tests/bruker_mobility.rs` (invented data): the 1/K0 of each point, the sum equal to the spectrum shown, output without a usable law.
- Page: `tests/test_bruker_d.py` (node): a `.d` folder with `analysis.tdf` goes to the `bruker` family, a `.D` with `AcqData` to `agilent`; in `lettori-famiglie.js` the `bruker` row comes before `agilent` and decides from the members (`analysis.tdf`, `analysis.tsf`, `analysis.baf`), never from the extension. `agilent-d.js` (`BrukerD`) sends the folder to the module with `LETTORI_MOD.stand`.

## Not verified
- Compression 2 has no reference mzML: it is checked only against `Precursors.LargestPeakMz` (a few ppm) and by reading real folders (DDA, MRM, diaPASEF with WAL).
- TSF: m/z equal to that of Bruker's `.mgf` on one sample, and on an MS1 MALDI frame every peak of the vendor peak list found within 0.1 ppm; mobility not verified.
- Ion mobility: other `ModelType` values of `TimsCalibration` (none seen), and any correction by `Frames.Pressure`, which is not applied.
- BAF is not read (it needs the Bruker SDK).
- TIC of the index: the factor `AccumulationTime/100` assumes `SummedIntensities` is normalized to 100 ms in every schema version; it is not verified on all versions (no synthetic file or document decides it), so the rule stays this one.
- A folder of any name with `analysis.tdf`/`.tsf`/`.baf`/`.yep` is a run too, called `NAME.D`: `runfolder::RUN_FILES`, `folder::holds_run` and `lost_suffix` (app, CLI), `agMain` (site).
- Site: a `.d` folder with `analysis.tdf`/`.tsf` is a native sample (`BrukerD.toModulo` in `agilent-d.js`, `famigliaEsterna` names `bruker`).
  Its members are copied into OPFS as they are and the engine reads them through the module: no mzML in OPFS, it is written on "Download .mzML". Without the engine the module converts as before.
  Parity: `external_parity_bruker.rs` (mzML, index rows, chromatograms through the session = linked reader, synthetic PASEF folder).
  Browser: `tests_e2e/e2e_bruker_native.py` on the committed folder `tests_e2e/fixtures/bruker_pasef/` (`MZLAB_WRITE_FIXTURE=1` rewrites it).
