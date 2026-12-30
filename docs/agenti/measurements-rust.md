# Measurements of the Rust engines and modules (continuation of `measurements.md`)
Rust flow, ion families, origin of an ion, map, composition, spectra, peaks, HR/DDA, features, gestures, readers, `desktop` profile, TPs.

## Rust flow (`tests_e2e/e2e_lr.py`, "MISURA" line)
Cloud container (Chromium 1194), 2 synthetic Full Scan files (`tools/dati_sintetici.py`), one round. "start→page ready" = from opening the address to the start screen; "opening" = from loading the two files to the first TIC drawn.

| flow | start→page ready (s) | opening (s) |
|---|---|---|
| Rust | 0.46 | 1.3 |

Opening in Rust costs building the index, about 0.7 s (worker start, 0.2 s of computation per file, in parallel). Without `indexList` (the synthetic files) the scan reads 1 MB for every spectrum and every synchronous `Blob` read in OPFS costs about 1 ms: `idxread::Windowed` serves the small reads from a 1 MB window and the scan keeps its own buffer (688 reads of 1 MB → 5). With real files (hundreds of MB, normally with `indexList`) not measured.
Progressive opening and early TIC: when the scan table is extracted (~0.05-0.1 s), the worker emits `early_tic` in the progress event. The page shows the provisional TIC at once and answers `api/chrom` requests without waiting for the `.mzidx` to complete. When the index ends, the provisional trace is replaced with exact parity.

## Ion families per file (`cargo run --release -p mzlab-feat --example families -- FILE.mzidx [--truth verita.json]`, 4 CPUs, `analyse_families` only)
Synthetic identity series (9672 features in `t05min`): 0.03 s, correct families 98.9 % (bases with the correct family 181/183), ISF 12/13, adducts 31/31, false ISF declared ISF 0/13, NH4 left open 8/8. Three Orbitrap files of about 80 MB (index 54-56 MB): 141 208 features → 119 317 families in 0.76 s (the noisiest file), 77 197 → 65 645 in 0.32 s, 79 560 → 67 594 in 0.32 s. Two thirds of the time go into reading the traces (`traces::gather` scans almost the whole peak table) and the candidates' m/z windows.

## "Where does this ion come from?" (`api/origin`, `cargo test --release -p mzlab-core --test origin_parity` and `tools/origin_reference.py`, native, real and synthetic LR data, one report with 200 bootstraps, 400 shifts, 25 candidates)
| Engine | Time per report (ms) |
|---|---|
| Rust (`origin::origin_report`) | 80-90 |

The time includes ROI, traces, profile similarity with permutation p-value, bootstrap report, kinetics, roles and candidates. In the browser (WebAssembly) not measured here. Parity: same indices and counts, numbers equal within 1e-9, identical Monte Carlo p-values (same `default_rng`).

## RT×m/z map and marked points (`api/map`, `mapsnap`, `mappunti`, `mappunti3d`; `cargo test --release -p mzlab-core --test map_parity -- --nocapture` and `tools/map_reference.py`, native, three real Full Scan files)
| Request | Rust (ms) |
|---|---|
| whole map (first request, cold) | 12 |
| whole map with background (median along the run) | 22 |
| difference with `ref` and `norm=max` | 12 |
| region with zoom 120 × 100 | 2.7 |
| snap, point measures, 3D points (300 points) | 0.1-6 |

In the browser (synthetic, two files of 2.4 MB, first request of each route, `e2e_lr`): whole map 54 ms, with background 102, region 36, snap 7, points 26, 3D points 22; page start 1.3 s. Parity: cells and points bit for bit equal; of the 3D points cut at `max` the sets are compared by intensity (numpy picks at random among equal intensities).

## Compatible formulas (`api/composition`, `cargo test --release -p mzlab-core --test composition_route_parity -- --nocapture` and `tools/composition_route_reference.py`, native) and XIC from a formula (`api/subxic`, `--test subxic_parity` and `tools/subxic_reference.py`, two real Orbitrap files of 80 MB)
| Request | Rust (ms) |
|---|---|
| composition with element ranges (C 0-20, H 0-40, N 0-5, O 0-8, S 0-2) | 0.1-2.5 |
| composition with the base ranges | 5-7 |
| composition with isotope peaks and fragments | 0.5-2.4 |
| XIC from a formula, 24 000 subformulas at ±5 ppm | 100-220 |
| XIC from a formula, 26 000 subformulas at ±10 ppm | 140-280 |
| XIC from a formula, 480 subformulas | 9-45 (the time is that of loading the peak table) |

Parity: same candidates in the same order and numbers within 1e-9 for `composition`; identical rows, order and numbers for `subxic` (also on the real files). In the browser not measured.

## Profile spectra (`api/spectrum` and `api/spectra` of a profile LR file; `cargo test --release -p mzlab-core --test profile_parity -- --nocapture` and `tools/profile_reference.py`, native; `e2e_lr` in the browser, synthetic file of 400 scans)
| Request | Native Rust (ms) | Browser Rust (ms) |
|---|---|---|
| spectrum of a window of 14 scans | 4-9 | 38 |
| average spectrum of the whole run | 4-5 | 27 |
| 11 single scans | 8-9 | 31 |
| 60 single scans | 29-30 | 85 |
| one single scan | 4-5 (one read of the whole index) | – |

Parity: same peaks, same line with the zeros put back, numbers within 1e-9; the points are summed on the grid `rint(m/z / step)` with the step read from twenty scans in the middle of the run, as `Item._step`; if none of them has more than 20 points (a converter that omits zero bins, like the `.wiff` reader) the step comes from the scans of the section that have them (up to twenty, the shortest interval).
Step of sparse profiles (product MS2 and EPI of the 3200 QTRAP: few points per scan, none above 20): common spacing larger than the intervals inside the scans (`sparse_step`: the largest `short / k`, k up to 8, of which every interval is a multiple within 5 %) or, if no scan has two points, of the intervals between the distinct m/z of the section; the 0.06 bin remains even without two close bins (`profile_sparse.rs`, `wiff_sparse_spectrum.rs`). A single point gets a zero at ±step (`pad_zeros`), so its line is visible.

## Ion traces without a sort per channel (`channels::Cells`; `det_phases`, one high-resolution index, one core, 5 rounds, 3 alternated launches, best, same SHA-256)
| Pass | Before | After |
|---|---|---|
| strong peaks (`run::detect`) | 0.93 s | 0.70 s |
| weak candidates (`run::detect_weak`) | 0.96 s | 0.76 s |

Tried with it and dropped: in the weak pass, no quality measure for the rows that are not candidates (strong, too few points): −1 to −2 %, inside the noise.

## Base of a peak (PEAK-BASE-ONCE, `peak_base::Around`)
The running means, the lowest of them and the noise are taken once per peak, not in each of up to five rounds. `features` on 8 dense HR DDA mzML (4 vCPU cloud, `cli` profile, 2 alternated runs, mean, `main` 5d3a8f0): 10.8 s before, 9.7 s after; CPU 36.7 and 32.1 s. Same CSV by `cmp`, same bits on 400,000 random traces.

## Peak detectors and quality measures (`peakq.rs` against `peaks::detect_peaks`, native, release, mean of 20 rounds, synthetic 15 min trace with three Gaussian peaks and noise)
| Trace points | CWT (ms) | prominence + local minimum (ms) | quality measures (µs per peak) |
|---|---|---|---|
| 2000 | 5.9 | 0.20 | 2.3 |
| 20 000 | 54 | 9.3 | 20 |

The CWT is the default method (edge and area parity with Python in `golden.rs`); the prominence mode costs a tenth and separates double peaks where the CWT merges them (synthetic tests in `peakq.rs`: partly resolved double, shoulder, tail, noise only).

## Median by selection (SELECT-ROBUST, `sortc::nth`)
Pivot from scattered places for a slice of 64 elements or more, and a partition with no branch on the data; before = `main` 5d3a8f0, one core, invented values, same results.

| data | before | after |
|---|---|---|
| 30 random values, native / Node 22 | 435 / 468 ns | 175 / 208 ns |
| 300 random values, native / Node 22 | 3.9 / 4.1 µs | 1.3 / 1.5 µs |
| bell of 20,000 points, native | 36 ms | 0.07 ms |
| `features` on 4 dense HR DDA mzML, `cli`, 4 vCPU cloud, 6 alternated runs, median (CPU), on top of PEAK-BASE-ONCE | 5.4 s (17.1) | 5.0 s (15.6) |

## HR spectrum and DDA table (`cargo test -p mzlab-core --test hr_parity --release -- --nocapture`, same machine, one round)
Two synthetic Orbitrap DDA files (`tools/hr_reference.py`, ~15.000 MS1 peaks per scan); native `Routes::handle`/`spectrum_exact` from the index. Parity ≤1e-9 relative on all values against the reference. Times in ms per request:

| request | ms |
|---|---|
| `api/dda` | 0.7 |
| `api/spectrum` MS1, window of 12 s (about 20 scans) | 2.0 |
| `api/spectrum` MS1, whole file | 59 |
| `api/spectrum` MS2, whole file | 0.9 |
| `api/spectrum` MS2 with precursor | 0.2 |
| `api/spectrum` MS1, a single scan (reads the mzML) | 1.5 |

## Feature detection (`cargo run --release -p mzlab-feat --example feat -- FILE.mzidx...`, native, 13 real Orbitrap files of about 80 MB with 3.8 M MS1 peaks each)
1 259 216 features in total, the same as `features.detect` file by file; 0.5-0.7 s and 62-78 MB peak per file; two runs and a budget of 8 MB (peak 42-43 MB) give the same SHA-256.

## Map gestures (`python3 tools/bench_map.py lr,hrc,hrp --wd DIR`, headless Chromium 4 CPUs, WASM engine, synthetic files)
- First map: LR 1500×500 791 ms, HRC 3000×3000 (9 M peaks) 6332 ms (native 254 ms). Sharp after wheel: 176 ms LR, 249 ms HR; RT-only zoom in HR 1617 ms. Warm file switch: 211 ms LR, 441 ms HR. Frames during the wheel p95 33-50 ms. HR WASM peak 175 MB.
- Accelerated colour rendering (`grafici.js`, `mapImage`): 32-bit writing with `Uint32Array` (`buf32` and `tab32`) and sampling at 10 000 cells for the 99.5th percentile: `ImageData` generation on a 600×901 grid reduced from 314 ms to 52 ms (6× faster), warm file switch on HRC ≤ 50 ms.

## Reader modules (`tools/build_lettori_wasm.sh`, after `wasm_opt -Oz`)
- `.wasm` of mzFinder and of the readers: measures, caps (a merged module has a group cap, not the per-module ones) and separate build in `docs/agenti/wasm-caps.md`. The engine `.wasm` weighs 1 439 240 B (without the Thermo reader, which lives in the `thermo` module).
- Memory of the `thermo` module (`tools/bench_raw.py`, initial memory 32 MB) on the 595 MB DDA BAF (56 061 scans): after `open` 33.5 MB (`open` 1.0 s), after `indice` 48.0 MB (186 ms, JSON of 13.7 MB), peak of all steps 122 MB (`to_mzml` 21.8 s); on smaller files 44.4 MB for 7 952 scans and 85.1 MB for 16 524.

## `desktop` profile (`Cargo.toml`, `opt-level = 3` against `"z"`)
- `mzlab_wasm.wasm` with `cargo build --locked --release --target wasm32-unknown-unknown -p mzlab-wasm`: SHA-256 `d5cca2b7…d00da` with and without the profile (identical). Native `.raw` times with `raw_times` and the `desktop` profile (595 MB DDA): table 8.33 → 5.30 s, `.mzidx` 7.07 → 3.59 s, mzML 13.99 → 12.15 s.

## Table and `.mzidx` with one decode (rows straight from `Spectrum`)
- `upload::index_reader` decodes every scan only once for the table and the first pass of `build`, with no mzML head and no re-read; later passes only if the budget is exceeded. `.mzidx` byte-for-byte identical to the road via mzML (`tests/mzidx_rows_direct.rs`). SHA-1 of the head not in the index path (`index_reader` uses the SHA-256 already computed). Weight of `mzlab_wasm.wasm` before `wasm-opt`: 3 438 828 B.
- Pass 1 memory efficiency: the MS1 groups of HR files keep `Peak<f32>` (12 B instead of 24 B), passing them to the reserve already rounded, halving the memory footprint during grouping and reducing the build peak RSS.
- LTO of the `desktop` profile (synthetic `mzidx_times`, 570 MB): `lto = "fat"` table + `.mzidx` 4.41 s, build 99 s; `"thin"` 4.16 s, 68 s: difference within the noise, so `lto = true` stays as in `release`.
- Times on real data (BAF, LAB-A, PXD077492, `.wiff`, `.D`) are measured locally with `cargo run --release --example raw_times -p mzlab-core -- FILE.raw` (phase "table + .mzidx (one call)"); targets: table ≤ 1.3 s and `.mzidx` ≤ 3 s on the BAF. Without real data: `cargo run --release --example mzidx_times -p mzlab-core`.
- Fast mzML (`examples/mzml_times.rs`, native, 4 CPUs, synthetic centroid mzML of 452.7 MB, 44 000 scans, 28.3 M peaks, browser budget of 64 MB): `.mzidx` without reserve 67.7 s (18 passes) → with reserve 11.6 s (1 pass), same 950.6 MB; reading all peaks 3.5 s, `prepare` 2.9 s (without the whole-file SHA-1).
- mzML writing (`examples/mzml_write.rs`, 2000 scans × 5000 peaks): zlib 1 149.0 MB in 1.60 s, zlib 3 148.6 MB in 3.22 s, zlib 6 148.6 MB in 3.61 s, numpress 67.8 MB in 1.28 s. Engine `.wasm` 1 469 691 B after bindgen and `wasm-opt`.

## `.mzidx` rounds with the scratch (`limbench`, native, synthetic profile `tools/mzml_grande.py OUT 2000 20000`: 40 M peaks, 550 MB; N=10 per case, alternated)
Median (min-max) and max RSS, without → with `ROUND_MAX` (32 MB): 64 MB 2684 (2574-2757) → 2601 (2531-2717) ms, 47 → 47 MB; 192 MB 2886 (2834-3062) → 2566 (2523-2899) ms, 111 → 48 MB; 1024 MB 2944 (2912-2999) → 2706 (2659-2861) ms, 527 → 249 MB (pass 1 keeps `budget / 4`). One pass only in every case, identical index SHA.

## LR Dig with several conditions (`cargo test --release -p mzlab-finder-lr-wasm --test lr_groups -- --ignored --nocapture scale`, `N=20` or `N=40`, native, 4 CPUs, synthetic files of `tests/data/groups/`)
20 files (3 conditions, blank, standard): indices 90 ms, pipeline + Dig 130 ms, `summary` with `gruppi` 2 ms, memory peak 8.1 MB. 40 files (6 conditions, blank, standard, 2 more replicates): 170-195 ms, 240-300 ms, 3 ms, 11.3 MB. Ratio 40/20: time 1.9-2.3×, memory 1.4×. `finder-lr.wasm` without `wasm-opt`: 2 055 819 bytes with the conditions (+6.8 % over 1 925 570 without).
- One alignment against one Dig per condition (`--ignored --nocapture one_alignment_against_one_per_condition`, 38 files, 6 conditions, 3 runs): one alignment 235-279 ms and 90 rows; six Digs 236-252 ms in all and 540 rows (each product once per condition, nothing to compare across them).
- Row merge (`lr/merge.rs`, m/z index against the pairwise loop, crowded random table, native): 2 000 rows 1.0 ms against 12.2 ms (49 merges each), 20 000 rows 32 ms against 1.21 s (3 427 merges each).
- Browser (headless Chromium, site built without `wasm-opt`, 2 files per condition: t0 and t10): Dig from "Run" to the table, 20 files (10 conditions) 0.9-1.9 s (median 1.3 s), 40 files (20 conditions) 2.4-2.9 s (median 2.4 s): ratio 1.8× (single tests 1.5-2.7×, short and noisy times). Browser memory peak during the Dig 770-840 MB with 20 files, 850-915 MB with 40 (1.03-1.1×). First draw of the "Compare conditions" view 38-67 ms.

## MS2 links of a long series (ENGINE-MS2LINK-FAST, `ms2links`)
The rows are in m/z order, so a scan looks only at those in its window, and the last link of each row is kept, not searched. The step `features.ms2_link` alone in a plan of 38 dense HR DDA mzML (4 vCPU cloud, `cli` profile, `main` 5d3a8f0): 10.6 and 11.2 s before, 3.2 s after; `lnk.json` identical by `cmp`. What is left is the SHA-256 of the indexes and the JSON.

## Interpretation of the TPs on real data (`tools/valida/tp_timololo.py`)
Metrics (numbers only in the private repository): literature TPs in view, concordant regions, position disagreements to review, new candidates, decoy FDR (`decoys.survived / decoys.rules`), null distribution of the margin, agreement with the mzmine gold (if the list is there).

## Interp `.wasm` (`tools/build_feat_wasm.sh`, `cargo build --release --target wasm32-unknown-unknown -p mzlab-feat-wasm --no-default-features --features interp`)
After `wasm-bindgen --target web` and `wasm-opt -Oz` (binaryen from npm): 496 569 B after `wasm-opt` (388 039 B without the sites and the drawing): above the gate of 470 000 B and below the cap of 512 000 B, which does not rise; the MSn tree is built by `interp` itself, an accepted exception: `interp` must not grow beyond this, and any new weight is paid first by moving the tree into `finder_msn`. The other `.wasm` files do not change weight.
Tabui click and mzTab-M: `measurements.md`, "Validated exports and click".
Viewer gestures, site and native: `tools/bench_viewer.py`; table in `fast-viewer.md`.

## Spectral libraries: `libset_bench` (native, 1 million synthetic spectra, `cargo run --release -p mzlab-lib --example libset_bench -- 1000000 unit|hr [libraries]`)
hr, 1 library: identity 0.06 ms/query warm (0.28 cold); analogs 51 ms; hybrid open search with flat accumulators 49–52 ms against 138 ms for the pair-based version (×2.8). unit, 1 library: identity 1.4 ms (1.7 cold); analogs 73–93 ms; hybrid open 77–106 ms (the machine varies) against 207–230 ms pair-based (×2.1–2.8). unit, 3 libraries of 1M each merged: identity 1.5 ms, hybrid open 70–81 ms per library searched.

## `run-report/2` report of a large run (`mzlab-cli flow report RUNDIR`)
A dense synthetic HR file (`synthetic_data_large.py --files 1 --scans 12000 --compounds 20000`): the `features.group` step writes a 631 MB `ionnet/1` (7.5 million "MS1 correlation" edges: with fewer than `min_corr_samples` files every co-eluting pair is an edge). `run_report_build` reads from each `.json` only the members it uses (`json::parse_members`, the other values checked but not built): 2.0 s and 636 MB peak RSS (reading every member: 9.1 s and 5 581 MB); `run-report/2` byte-for-byte identical on three folders (1, 2 and 24 files).

## Facts of the files before a plan (FLOW-PLAN-PARALLEL, `flow_facts::read_all`)
`flow auto` and `flow batch` read the files together, with the readers of `flow run`. Dense HR DDA mzML, 4 vCPU cloud, `cli` profile, `main` 5d3a8f0, same JSON by `cmp`: `flow auto` of 8 files 8.2 s before, 2.8 s after (CPU 10.6 and 9.7 s).

## Spectral libraries: "Load folder…" (`tools/bench_librerie_cartella.py`)
Synthetic folder (`tools/librerie_cartella_sintetica.py`: NIST MSP of 110 000 spectra, 29 MB, 4 mixes, 733 other files), Chromium Linux, `mzlab-lib-wasm`, 6 alternated rounds with and without the change, median. No long task on the main thread (the import runs in the worker). The `.mzlib` produced is identical by `cmp`.

| step | before | after | % |
|---|---|---|---|
| large MSP, `LIB.add` (`Importer.finish` re-reads the records from the scratch only once: 110 509 OPFS calls → 0) | 2647 ms | 2319 ms | −12 % |
| whole folder (9 files read, 733 ignored) | 3182 ms | 2858 ms | −10 % |
| optimised `.wasm` | 494 207 B | 495 492 B | +0.26 % |

Phases of the large file without the change: `push` (reading and cleaning) 0.94 s, `finish` (sorting, index, writing) 1.17 s, SHA-256 in JS 0.19 s; scan and folder list ≤ 50 ms. `opt-level 3` on `mzlab-lib`: `push` −35 %, but `.wasm` +23.7 %, discarded.

`Aligned` weak tier and final sort (100,000 rows, release, 4 vCPU; `cargo test -p mzlab-feat --release --lib -- --ignored --nocapture measure`): `append_unheld` 100,000 + 100,000 ions x 50 files 22.8 s → 0.06 s (m/z index built once); `sort_rows` 100,000 x 200 files 0.32 s, +402 MB peak (2.0 x the table) → 0.08 s, +1 MB (in-place column permutation).

## `spectra.ms2` with a feature table (`FeatureIndex`, release build, 4 vCPU, synthetic scans and table, one file)
Scans x rows, without the table / with it, before -> after: 20,000 x 12,000: 0.89 / 7.59 s -> 0.92 / 0.90 s; 50,000 x 20,000: 2.24 / 29.55 s -> 2.36 / 2.22 s; 100,000 x 50,000: 4.52 / 139.4 s (31x) -> 4.54 / 4.50 s (0.99x). Numbers parsed once, rows ordered by m/z, binary search of the precursor window; MGF bytes identical (FNV hash) at all three sizes. Same scan x row pattern, not measured: `flow_screen_suspects/evidence.rs` (`fragments_of`) and `dia.rs`.

## Text exports of the table (`export.rs`, `export_mztab.rs`; release, 4 vCPU, synthetic table, `cargo run --release -p mzlab-feat --example export_mem -- ROWS FILES EXPORT`)
Rows go straight into the output (`write_sig8`/`write_fix` in `export_write.rs`, no `String` per cell, buffer reserved once from the first 64 rows), bytes unchanged. 100,000 x 200 (table 405 MB), time, peak growth over the table: `csv_semicolon` 7.2 s, +1,995 MB -> 3.1 s, +311 MB (0.95 x its 326 MB text); `xlsx_rows` 3.8 s, +2,029 MB -> 2.2 s, +496 MB (519 MB text); `csv_full` 12.9 s -> 6.3 s; `quant` 5.4 s -> 2.6 s; mzTab 12.1 s -> 5.4 s (peak = text). 20,000 x 50: `csv_semicolon` 0.39 s, +120 MB -> 0.16 s, +16 MB.

In pieces (EXPORT-STREAM, `export_mem ... stream`: the `_to` writer into a file, as the flow exports and the `.wasm` `export_table` sink do), 100,000 x 200: `csv_semicolon` +311 MB -> +1 MB (4.0 s -> 3.7 s), `xlsx_rows` +496 MB -> +1 MB, same FNV of the bytes. The one-`String` form stays for the tests.

The app's `feat/table` `export` (EXPORT-STREAM-APP, `cargo test -p mzlab-desktop --release --lib -- --ignored --nocapture export_peak`, `MZLAB_EXPORT_PEAK=string|parts`), same table, `csv_semicolon`: one `String` +743 MB -> file in pieces read by 8 MiB ranges +405 MB (the decoded table, as in the site and the CLI), 3.9 s -> 5.2 s with the reads.

## One spectrum decoded on the calling thread (`mzml::parse_one`; `mzlab-cli msn graph`, `cli` profile, 4 vCPU cloud, 7 alternated runs, best, same stdout)
`mzml::parse` starts up to three helper threads per call: right for a file, a loss for one `<spectrum>`. `source.rs` and the numpress reader use `parse_one`.

| Command | Before | After |
|---|---|---|
| `msn graph`, synthetic infusion of 27 MB (`synthetic_data_msn.msn_infusion`, 3000 rounds) | 3.44 s | 0.86 s |

The quantitation steps (QUANT-STEPS-ONCE), 10 HR DDA files and tens of thousands of targets, `cli` profile, 4 vCPU, each step alone: `quant.targets` 26 → 11.5 s (targets with the same trace share its peaks, no sort to refuse the quantum), `quant.kinetics` 5.4 → 3.2 s (point rows written without a tree). Same bytes. Tried without gain: `solve_band` with rolling rows (its time is the divisions).

## Record of a browser run (FLOW-RUN-TAIL)
Chromium, 3 workers, 4 vCPU, public 13-file DDA series, a TP plan, the published `.wasm` of main 4717655bd on both sides. The record (`prov/1`, `run-report/2`, the plan) took 8.1 to 8.8 s after the last step; the SHA-256 of each file and the facts of each detection are now asked when the job ends.
The tail is 5.9 to 6.5 s; `prov.json`, `report.json` and `plan.json` are the same text (the commit field apart) and the 32 files have the same SHA-256.

Second part: the tail was 4.4 s, 1.8 s of it for the facts of the 13 estimates (asked at the end) and 2.3 s for `record_run_report`, sent every `.json` output (163 MB) though the engine reads only the members of `OUTPUT_KEYS`. Estimates are now asked when their step ends; the report gets only the documents that hold those members or formats (`READ_BY_REPORT`). Tail 4.4 to 2.2 s (median of 5 alternated runs), whole run 63.1 to 62.1 s (noise 3 to 5 s), same 32 files.

## Kinetic fit by blocks of four rows (FLOW-STUDY-REUSE)
`FormBank` fit and resampling (`mzlab-feat`), 100 synthetic profiles of eight points (a few with a missing point, four shapes), 32 bootstrap draws, seed 9072, `release` profile, 4 vCPU, 5 alternated runs of 40 repeats, median. Before = `main` eab3e025. Fit of the 100 profiles 2284 → 1374 µs (−40 %), fit and 32 draws of each 73.1 → 51.8 ms (−29 %). Same bits: a hash of every form, rate, scale and sum of squares is equal, and a test compares the blocks with one row at a time on random banks.
The search over the bank is bound by the chain of a row (eight dependent sums, then divisions), not by the number of operations. Four rows now run side by side, each sum in the same order as before, and the scale is solved for the winning row of a group only. Taking the scale out of the loop alone gave no gain.

## Cache invalidation (FLOW-STUDY-REUSE)
`flow_cache_invalid_tests.rs` changes one thing at a time in a synthetic kinetic series (areas, then kinetics) and reads `probe_plan` before each run. A sample role or the UV links file: areas reused, kinetics run. The parent (targets file) or a raw file: both run. A kinetics parameter: areas reused. The cache keeps the last entry of a step, so going back to an earlier input runs the steps again, to the same bytes.

## Checksums of the index cache (INDEX-SUM-FAST)
`file index FILE --cache DIR`, private library files, `cli` profile, 4 vCPU **without SHA instructions** (a processor with them gains less), best of 3 alternated runs; the first build is one run. Before = `main` c2f29198e; the entry checksum in pieces on several threads (`idx_sum.rs`), the SHA-1 of the source on its own thread (`hashio.rs`). Same `.mzidx` bytes (the Waters one checked against `main` a5a8cef77, whose reader changed in between).

| File | Index already there | First build |
|---|---|---|
| mzML, 0.9 GB (index 1.1 GB) | 19.5 → 11.0 s | 35.0 → 23.3 s |
| Thermo `.raw`, 0.9 GB | 14.7 → 8.1 s | 30.6 → 21.9 s |
| SCIEX TOF pair, 70 MB (index 0.4 GB) | 4.2 → 1.3 s | 10.0 → 6.9 s |
| Waters `.raw`, 0.2 GB | 3.2 → 1.8 s | 6.7 → 5.2 s |

What is left is the SHA-256 of the source, the name of the entry: one stream, it cannot be split.

## Rows of the interpretation read from one opening (TP-ROWS-ONE-OPEN)
The steps that read `interp/1` row by row opened the `.mzfeat` twice per row, and its meta grows with the rows. Series of 10 HR DDA files, a few thousand interpreted rows, `cli` profile, 4 vCPU, the other steps already made, before = `main` 91fc8c05: `tp.network` 43 → 0.1 s, `tp.position` 42 → 0.1 s, `tp.filter` 37 → 0.2 s, the whole `flow run` 48 → 4 s. Same bytes.

## Peak engine of the targeted quantitation (FLOW-TP-LINK-SPEED)
Series of 13 HR DDA files (public timolol series), one molecule, about ten thousand hypothesis targets, `cli` profile, 4 vCPU, the step alone (its files removed), 5 alternated runs, median, before = `main` e0b979c9. `quant.targets` 17.7 → 13.8 s (−22 %), peak memory 1290 → 1396 MB; `tp.link` 9.6 → 9.5 s (not touched). Same bytes in both. On a few thousand traces of this series the engine alone goes from 371 to 243 µs a trace, same output bits.
Where it was: tens of thousands of distinct traces, 90 % of the CPU in the peak engine. `ground` (noise, threshold, AsLS baseline) 55–65 %, the Savitzky–Golay pass 17–20 %, maxima 5 %. What changed, all bit-identical: `noise_level` returns 0 when over half of the steps are 0; `threshold_noise` decides before it builds its vectors; the sharp and the narrow smoothing share one pass when they have the same width; `round` skips 0; the interior of `savgol_d` is summed by tap over blocks of 256 points (same order of additions per point).
Left: `tp.link` is not the engine. About 34 % is the second per-ion fill (`family_ions`), 25 % `interp::build`, 21 % the evidence sources. Restricting the second fill to the rows that are needed is not exact: the other rows change what the fill gives. The AsLS solve (`solve_band`) is still about a sixth of the engine.
