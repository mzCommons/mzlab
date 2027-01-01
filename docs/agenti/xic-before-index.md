# XIC before the index: a mass chromatogram read straight from the scans of a vendor file

While the `.mzidx` of a vendor file (`.raw`, `.wiff`, `.d`, ...) is still being built, an XIC is answered from the reader: the scans of the wanted level are decoded, the points inside each window are summed per scan, and the trace fills from the left. The numbers are those of the index, bit for bit, so when the index is ready the view asks the index and nothing moves. Study: the Thermo open study (9 December 2026).

## Why the numbers are the index's
- `mzlab_core::readerxic` (`Walker`, `piece`, `Trace`) builds every row with the row code of the index builder (`mzidx_reader::row`, `cut`, `Skips`), so level, polarity and time are the row's, not the scan's. A scan whose index entry names another level is not decoded.
- Section rule: a scan of polarity 0 belongs to `+` and to `-`; `pol: None` is the whole level (`Routes::pol`).
- Window rule: `centre - tol ..= centre + tol` compared on the STORED m/z. The survey (MS1) section of a high-resolution file stores m/z and intensity as `f32` (`Table::hr1`, a vote over all survey rows: `scantable::hr_of`), so both sums (`f64` and `f32`) are kept for level 1 and the vote picks one when read (`Trace::hr`); a partial trace uses the rows read so far.
- Sum order: stored m/z ascending, equal m/z in scan order (a scan with unsorted m/z is sorted stably, `sortc::by`), starting from 0.0, as `Index::sum_window`. `Trace::rounded` rounds as `Routes::xic_into` (rt 4 decimals, y 1).
- `Walker` reads once per reader what every piece needs (the level of each index entry, the header of the table): a reader that gives many pieces keeps it, else each piece pays the whole scan index again (30 times slower in the browser).
- Readers are opened with the SHA-1 of the members marked as not wanted (`upload::without_sha1`): left unset, the header of the table reads the whole file for it, once per reader.
- `Trace::push` takes pieces in file order only: a partial trace is always a prefix of the whole one.
- Tests: `crates/mzlab-core/tests/reader_xic.rs` (fake reader: every level and polarity part, equal m/z, out-of-range m/z, empty scans, unsorted m/z, HR and not HR, prefix, many readers = one). Bench with the bit check on a real file: `cargo run --release --example raw_xic_times --features thermo -p mzlab-core -- FILE.raw [--mz M,..] [--tol DA] [--level N] [--threads N] [--no-warm] [--no-index]`.

## Native: every core, the disk read in order
`readerxic_par::Job` (native only): one reader per thread, ranges of `step_of(n)` scans handed out by a shared counter, pieces joined in order under a mutex (`State`: `trace`, `total`, `error`, `done`; `stop` cancels at the next range). `Warm` reads the byte span of each range in 1 MiB blocks in file order before its scans are decoded (and stops doing so when the first block comes at memory speed): on a cold external disk scattered scan reads are an order of magnitude slower than one ordered read, so the job never reads cold scans one by one.

## Worker op `natxic` (site and app, same answer)
`natxic {name, mz, tol | windows: [[mz, tol], ...] (1 to 10), level, pol}` → doubles `[state (0 reading, 1 whole), scans read, scans total]` then `n, rt(n), y(n)` per window (`readerxic::Trace::answer`; every window in one pass over the scans); no bytes when `name` is not a vendor sample being loaded or its index exists (the caller then asks `idxxicbin`). The question is kept by key (8 questions, oldest dropped), so asking again returns the trace so far.
- App: `crates/mzlab-desktop/src/nat_xic.rs` (`State::nat_xic`, threads `idxbuild::pool_size()`, `Warm` on the member paths; `natxicstop`). Test `crates/mzlab-desktop/tests/nat_xic.rs` (bytes equal `idxxicbin` after `lr_index`, Thermo and Agilent synthetic).
- Site: `mzlab/web/xic-nativo.js` runs the op `xic` of `idx-worker.js` on a worker BESIDE the index pool (job `side: true` of `idxpool.js`: it takes no place and does not wait while every builder writes an index; the dropped files are read in cached 1 MiB blocks, `blocks`) (`NativeXic` of `crates/mzlab-wasm/src/natives_xic.rs`: one worker, steps of 128 scans, the points posted every 100 ms); `tic-nativo.js` owns it, `rust-worker.js` answers `natxic`. No new `.wasm` module: `NativeXic` lives in the engine module.
- Page bridge: `MZLAB_RUST.nativeXic(name, windows, level, pol)` → `{done, read, total, traces: [{rt, y}]}` or `null` (`rust-nativo-pagina.js`).

## Page: the «XIC m/z» field of the provisional TIC
`mzlab/web/xic-provvisorio.js` (`createXicProv`, owned by `tic-provvisorio.js`; `tic-provisional.md`): when the file of the provisional TIC is a vendor sample, the panel header has an «XIC m/z» field (hidden until the page marks the file as a vendor sample, `sync`).
- Enter opens an XIC panel under the TIC (`tab: "pre"`, series from `_pre`, one per ion), polled every 120 ms, with its status («Reading … %»). Entries split by «;» (at most 10): an m/z, or a formula or name with an optional adduct (default `[M+H]+`) read as «Extract ions» reads it (`XICNOMI.row`), taken at its exact m/z with the ppm window.
- A click on a peak of the early spectrum (`#scanprov`, the tallest point within 5 px) adds its m/z (ppm window) to the ions asked so far (`XP.add`).
- Window: a value with fewer than two decimals takes the unit window of every XIC (`xicWin`), one with two or more takes ± the ppm of «Display options» (`UIP.hrPpm`, 1 to 50). The trace of the panel is `{mz, w}` in Da, so after the index `api/xicbin` is asked the same window.
- At the first layout `adopt` turns the panel into a plain XIC panel of the file's tab (same object and canvas), placed under the panels of the layout. Keys `load.xprov.*`. Test: `tests_e2e/e2e_xic_provvisorio.py`.

## CLI: `raw xic` and `raw profile` with no index
`mzlab-cli raw xic FILE...` on a vendor file with no `--cache` (nowhere to keep an index) reads the scans and builds none: `crates/mzlab-cli/src/raw_xic_direct.rs` → `mzlab_core::rawxic::reader::direct` (`rawxic_reader.rs`).
- It shares with the index route the judge, `row_json` and `members_json`; the probe of the ion quantum is rebuilt from the same scans in the same order (`probe`, as `rawinfo::probe_index`), and the SHA-256 is the one the index would record (`upload::set_sha256`, taken by a second thread while the scans are read).
- The document is byte for byte the index route's. `--ions`, `--mz-offset auto:`, an mzML, a file read only in part (`State::lost`) and any run with a cache go through the index as before. Every `raw` command on a file read in part keeps exit 0, lists the loss in `warnings` and says it on stderr (`partial_warnings`, `partial_read::finish`). Tests: `reader_xic.rs::raw_xic_without_an_index_is_the_route_of_the_index`, `crates/mzlab-cli/src/raw_xic_direct_tests.rs`.

## Not done
On the site the reader of a `.raw` opens in about a second per 10 000 scans before the first point (the `thermo` module reads the trailer of every scan through the page's file reads); natively the open is a few hundredths of a second. The spectrum before the index and the earlier TIC are other rows (`RAW-SCAN-BEFORE-INDEX`, `RAW-OPEN-PREVIEW`). The «Extract ions» window still waits for the index. The MS level stays the survey level: an XIC panel takes its level from the file (`f.lv`), so a provisional MS2 trace would change when the file opens. Cold-disk times are measured on Linux only.

## MS2 of a DIA run
The level-2 trace of a DIA run has one point per cycle (`faims.md`), and only the index knows that a run is DIA. Where the scans read show several windows, wide ones or many that come back (`Trace::needs_index`), `natxic` answers as if nothing had been read and `raw xic` with no index takes the index route.

## Runs with full and SIM scans in turn (`scanturn.rs`)
GC-MS Scan/SIM, Orbitrap full MS with targeted SIM. The XIC, TIC and base peak of level 1 hold one type of scan: the full scans, or the SIM scans where only they have signal. A stretch with SIM scans alone stays in every trace; a run in time segments is untouched. The reader (`Trace::one`) and the index (`Routes::xic_raw`) apply the same rule, so an XIC has fewer points than `xic_len`.
- A scan is SIM when its filter text says `SIM`. A scan with the term `MS:1000582` (or the mark of a reader) and no filter text gets the filter `SIM` in the scan table (`scantable::table_filter`): msconvert writes Agilent runs so. The mzML we write gets no filter from it.
- `evidence.scan_type` of `trace xic` says which type (`full`, `sim`). `--id CHANNEL` (`api/xic?channel=`) picks the scans by hand.
- One question in one type: `Routes::in_type` puts a view of the section in place of the level, so the probe, sweep, scan count and mean are those of a file without the other scans. `raw xic` chooses per mass (`scan_type` of the row), `raw isotopes` by M, `raw companions` takes the full scans.
- Means (`api/spectrum`, `raw scan`, `api/specsum`, `api/specpeak`): the full scans of the window, or its SIM scans when it has no other. A channel or a scan number still picks its own. `i0`, `i1`, `n` stay places in the whole level.
- The feature finder reads the full scans (`Index::survey_of`, `join_run`); the scan before an MS2 may still be a SIM scan. The map draws every scan of the level.
