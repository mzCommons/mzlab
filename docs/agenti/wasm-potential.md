# WebAssembly potential: what we build, what we leave on the table
Target: up-to-date desktop browsers (Chrome/Edge, Firefox, desktop Safari) and the desktop app; no phones or iPads.

## 1. Summary
The site's bottleneck is size, not compatibility. `opt-level = "z"` stays the `release` profile of the `.wasm` files, with `opt-level = 3` on the hot crates (§2): on real code (Chromium, 4 vCPU) O3 reads an HR mzML 1.5× faster, indexes it 1.4× faster and does peak picking 2.7× faster, with bit-identical results; O3 on everything would cost +32-37 % on the engine.
SIMD128 is worth +5-15 % (all target browsers support it), zlib-rs instead of miniz 1.5-2× on inflate; both in use. Module compile times are negligible (10-19 ms per module, even at O3). Wasm threads, memory64 and relaxed SIMD are not worth it (§7).

## 2. How we build (audit)
- **Toolchain**: stable Rust pinned in `rust-toolchain.toml`, only `wasm32-unknown-unknown`, no nightly and no `-Zbuild-std`. `wasm-bindgen` with `--target web`. `wasm-opt` = binaryen from the official GitHub tarball with a pinned SHA-256 (`tools/wasm_opt.sh`; the npm `wasm-opt` package is only the fallback if the tarball is unusable).
- **Profile** (`Cargo.toml`): `release` = `opt-level = "z"`, `lto = true` (fat), `codegen-units = 1`, `panic = "abort"`; per-package `opt-level = 3` on `mzlab-core`, `mzlab-picchi`, `quick-xml`, `base64`, `zlib-rs`, `miniz_oxide`, `sha1`, `sha2`, `opentfraw` (each entry with its measurement in the comment). No `strip` (not needed: `wasm-opt` removes the `name` section, 352 KB out of 850 KB in the bench; no DWARF). `desktop` and `cli` inherit with `opt-level = 3`, but do not build `.wasm`.
- **wasm-opt**: `-Oz --enable-bulk-memory --enable-sign-ext --enable-mutable-globals --enable-nontrapping-float-to-int --enable-reference-types --enable-multivalue --enable-simd`; the readers add `--converge --low-memory-unused --vacuum --dae …` (−2.5 %).
- **Active target features** (`rustc --print cfg --target wasm32-unknown-unknown`): `bulk-memory`, `multivalue`, `mutable-globals`, `nontrapping-fptoint`, `reference-types`, `sign-ext` (target defaults, not chosen by us). **Turned on by `.cargo/config.toml`**: `simd128` (`+simd128`, all modules). **Off**: `extended-const`, `tail-call`, `exception-handling`, `relaxed-simd`, `atomics`. No `-C target-cpu`. `.cargo/config.toml` sets initial memory 32 MB, maximum 4 GiB and `+simd128`.
- **zlib-rs**: backend of `flate2` in `mzlab-core`, `mzlab-lettori`, `mzlab-cli`, `mzlab-desktop` (read and write; `conversion/1` declares `compressore`).
- **Loading**: `rust-supervisor.js` `compileOnce` uses `WebAssembly.compileStreaming` and passes the same `WebAssembly.Module` to the workers (engine, `idx-worker.js` pool); the `sw.js` service worker keeps the files in cache (cache first, per site version). Files are read from OPFS with a read-only `SyncAccessHandle` (`lettura-sync.js`), one JS → wasm memory copy per block.
- **Parallelism**: no `SharedArrayBuffer` (no COOP/COEP on GitHub Pages); message-based worker pools (`idxpool`, `createFeatPool`, size from `hardwareConcurrency`). The desktop app uses the **native** engine (`rayon`, `opt-level = 3`): the levers in this file concern only the site.
- **Split and ceilings** (`wasm-caps.md`): one module per group, loaded on demand; ceiling = measurement × 1.10, only downward. The ceilings keep `z` as the base: that is where speed is lost.

## 3. Measurements
Bench: a test crate outside the repository with the real `mzlab-core` functions (`mzml::read`, `upload::prepare` + `mzidx::build_mzml_to_vec`, `Routes::xic_raw`, `centroids::centroids`, `peaks::detect_peaks`, `composition::compose`, `entropy::entropy_similarity`, `flate2` inflate). Files: synthetic profile HR mzML of 87 MB (1200 MS1 × 400 profile peaks, 900 MS2, zlib) and `B_FullMass-t15` from `tools/dati_sintetici.py` (2.5 MB, LR). Median of 5 runs (Chromium) or 3 (Node). Outputs bit-identical in all variants (checksums to 17 digits).

**Chromium, ms** (base = `z` + `-Oz` on everything):

| work | base | O3 | O3+SIMD | O3+SIMD+zlib-rs | gain |
|---|---|---|---|---|---|
| HR mzML read 87 MB | 1146 | 778 | 671 | 618 | ×1.86 |
| HR `.mzidx` index | 4542 | 3278 | 3002 | 2744 | ×1.66 |
| LR mzML read | 19.8 | 13.2 | 11.1 | 10.3 | ×1.9 |
| LR index | 54.8 | 41.8 | 38.5 | 38.2 | ×1.43 |
| 50 XIC + peaks (AsLS) LR | 223 | 83 | 81 | 80 | ×2.8 |
| centroids 100 HR scans | 2737 | 2499 | 2527 | 2527 | ×1.08 |
| 200 elemental compositions | 3724 | 3419 | 3424 | 3315 | ×1.12 |
| inflate 64 MB | 621 | 416 | 396 | 307 | ×2.0 |
| 200 XIC from the HR index | 51 | 51 | 49 | 51 | = |
| entropy 300×300 MS2 | 1159 | 1186 | 1129 | 1277 | = |

**Node (older V8), ms**: base → O3: HR read 1599 → 979, HR index 6209 → 3623, centroids 6823 → 2356 (×2.9), LR peaks 301 → 89, compositions 6792 → 3539, inflate 822 → 426; zlib-rs alone on `z`: inflate 822 → 353, HR index 6209 → 4446. Chrome's V8 recovers part of the `z` gap (wasm inlining); a less aggressive engine (Firefox, Safari: not measured, not installed here) is probably between the two.

**Size** (bytes after `wasm-opt -Oz`, gzip -9 in parentheses):

| module | `z` | O3 on everything | O3 only on hot crates¹ |
|---|---|---|---|
| `mzlab-wasm` engine | 1 765 995 (766 236) | 2 419 539 (+37 %) | 2 336 860 (+32 %) |
| HR `mzlab-feat-wasm` | 1 287 826 (564 255) | 1 557 979 (+21 %) | 1 324 332 (+2.8 %) |
| Attributio `all` | 1 392 870 (599 771) | 1 928 195 (+38 %) | 1 403 170 (+0.7 %) |
| bench (hot code only) | 451 523 | 534 719 (+18 %) | 534 330 |

¹ `[profile.release.package.<crate>] opt-level = 3` for `mzlab-core`, `miniz_oxide`, `quick-xml`, `base64`: in the bench it gives the same speed as O3 on everything; in the engine almost all the code is `mzlab-core`, so it weighs the same as O3.
- **`wasm-opt` level**: does not change speed (O3 + `-Oz` = O3 + `-O3` within noise, 535 vs 537 KB): only rustc's `opt-level` matters. Keep `-Oz`.
- **O2 / Os**: O2 like O3 (slower centroids, 547 KB); Os in between (499 KB, HR read 1168 ms in Node). Not worth it.
- **SIMD128 (auto-vectorization)**: −1.5 % size with `z`, +0.6 % with O3; +5-15 % on read and index, none on the rest. Consistent with `optimizations-tried.md` (22/10, 20 LR Full Scan: 9.1 vs 9.3 s): the gain is small but free.
- **zlib-rs** (`zlib-rs` feature of `flate2`): +42-43 KB (+8 %) on the bench; inflate ×1.35-2.3, HR index −9 % (Chromium).
- **SHA crates** (`sha1`, `sha2` at O3 in the `release` profile; `upload::Passata` fingerprints of a file while it is copied into OPFS): SHA-256 + SHA-1 on 64 MB ×1.68 in Node (774 → 461 ms) and ×1.34 in Chromium (654 → 489 ms), median of 9, `tools/banco_wasm.py` variant `sol_hash`, identical check value; ±1 KB per module. With 300 MB in Chromium the hash (2030 ms) remains slower than the copy into OPFS (1511 ms): copy + hash 2156 ms, so the copy waits for the hash.
- **Recent binaryen against the npm one**: same size (−0.1 %), same speed, `wasm-opt` **8× faster** (1.5 vs 12.8 s for the bench).
- **Compile and instance** (Chromium, `compileStreaming`, median of 5, cold, no HTTP cache): engine 14-19 ms, HR 11-14 ms, Attributio 11-14 ms at `z` and at O3; synchronous `new WebAssembly.Module` 4-8 ms; instance < 1 ms. V8 compiles with Liftoff and optimizes in the background: the "heavy module compile cost" does not exist at our sizes; only the download matters (+205-225 KB gzip for the engine at O3, once: then `sw.js`).
- **Worker pool** (Chromium, 4 vCPU, O3 module, independent jobs): 1, 2, 4 workers in 444, 449, 456 ms (scales ×4), 8 workers 941 ms. Parallelism across files is already there and scales linearly up to the cores.

## 4. Browser support (webassembly.org/features.json)
| feature | Chrome | Firefox | Safari | for us |
|---|---|---|---|---|
| bulk memory, sign-ext, mutable globals, nontrapping, multivalue, reference types | ≤ 96 | ≤ 79 | 15 | already on (target defaults) |
| SIMD128 | 91 | 89 | 16.4 | yes |
| extended-const | 114 | 112 | 17.4 | yes, free, no gain |
| tail calls | 112 | 121 | 18.2 | useless (Rust does not generate them by itself) |
| exception handling (exnref) | 137 | 131 | 18.4 | no: needs `panic = "unwind"` → `-Zbuild-std` |
| relaxed SIMD | 114 | 145 | flag only | **no**: results differ across CPUs (FMA, min/max, dot) → breaks determinism |
| threads + atomics | 74 | 79 | 14.1 | the browser has it; COOP/COEP and stable Rust are missing (§7) |
| memory64 | 133 | 134 | Technology Preview only | no |
| multi-memory | 120 | 125 | no | no |
| JS String Builtins | 130 | 134 | 26.2 | not used by `wasm-bindgen` |
| WasmGC | 119 | 120 | 18.2 | **not needed by Rust** (own linear memory) |

**SIMD128 alone sets the minimum**: Chrome/Edge ≥ 91, Firefox ≥ 89, Safari ≥ 16.4; the declared minimum browsers are in §8.

## 5. Levers in use
- **SIMD128**: `+simd128` compilation on all modules, a single binary; LLVM auto-vectorization does not reassociate floating-point sums without fast-math: identical outputs (measured). A browser without SIMD128 shows `error.noSimd` (`capacita.js`).
- **O3 on the hot crates** (§2): the biggest lever (§3); the price is size and ceilings, not compilation.
- **zlib-rs** (`flate2` backend): inflate ×1.35-2.3, HR index −9 %, +43 KB per module that reads mzML.
- **binaryen** from the GitHub tarball: same size as the npm one, `wasm-opt` 8× faster.
- **Packages**: `ruzstd` for Bruker; `rayon` native only.

## 6. Open levers
- **Real LTO on the site** (§10): with `crate-type = ["cdylib", "rlib"]` cargo discards `lto = true`; `cargo rustc --crate-type cdylib` restores it. Adopted for every site module since 15 Dec 2026 and for the engine since PR 5445 (engine 2,729,787 → 2,425,243 B, −11.2 %); the old bench worry ("200 XIC" +9-27 %) did not hold: Chromium XIC ratio 1.000, same output (#5457 review).
- **O3 on the readers**: among the readers only `opentfraw` is at 3.
- **One large file across several workers**: across files the pool already scales ×4; within ONE large file, without threads, the index could be split by scan ranges across the pool workers (separate study if real files call for it).

## 7. Discarded paths
Wasm threads, memory64, relaxed SIMD, exception handling, explicit SIMD, `DecompressionStream`, double build, O2/Os, `wasm-opt` levels other than `-Oz`, `wasm32v1-none`, `-Zbuild-std`, `Module` cache in IndexedDB, `simd-json`: one line each, with the numbers, in `optimizations-tried.md`, section "WebAssembly: leve scartate".

## 8. Decisions in force
- **One build only, the fast one**: SIMD128 on, `opt-level = 3` where time is spent, recent binaryen `-Oz` for size, no fallback. Two builds would cost a second round of `sito-wasm-*` (~600 s of CPU in CI per PR), double the bytes in `site/` and double the e2e tests.
- **Declared minimum browsers** (the only place that fixes them): Chrome/Edge 111, Firefox 121, Safari 16.4. The engine requires SIMD128, OPFS and synchronous handles (`capacita.js`), `DecompressionStream` needs Firefox 113, `:has()` Chrome 105 and Firefox 121. Below the floor the code has no fallbacks for `ResizeObserver`, `IntersectionObserver`, `MutationObserver`.
- **Ceilings**: in `wasm-caps.md` (measurement × 1.10 rounded to 4 KiB); raising them for O3 requires the measurement in the same PR.
- **binaryen from GitHub** instead of npm (the npm `wasm-opt` package is frozen and has per-platform packages): tarball with pinned SHA-256 (`tools/wasm_opt.sh`).

## 9. How to redo the measurements
The bench (`tools/banco_wasm.py`, crate `tools/banco_wasm/`) builds the same crate in the variants `base` (`z`, `-Oz`), `o3`, `o3simd`, `o3simd_zrs`, `mix` and runs it in Node (`initSync`) and in Chromium (Playwright, `compileStreaming`) with the synthetic 87 MB HR mzML generated by `mzmlwrite` (fixed seed) and `B_FullMass-t15` from `dati_sintetici.py`. Each variant must give the same checksums; timings are compared only on the same machine, median of 5 runs.
In the cloud the bench does not run (`tools/wasm_opt.sh` only in CI): the `banco-wasm.yml` workflow (`workflow_dispatch` only, inputs `varianti` and `giri`) launches it in CI on a branch and writes the timing table in the run summary; one branch at a time (to compare two branches, launch it twice).

## 10. Link with real LTO
With `crate-type = ["cdylib", "rlib"]` cargo discards `lto = true`: the site modules are linked without LTO. `cargo rustc --crate-type cdylib` builds only the cdylib and LTO runs. The bench has the variants `lto1` and `lto16` (same profile and same `-O3` as `site_z`, 1 or 16 codegen units), to compare with `site_z`.
Measurements (4 vCPU, Chromium and Node, median of 5 runs, same checksums in all variants; ms, base = `site_z`). Bench size after `wasm-opt -O3`: 656 055 B → 600 914 (`lto1`) → 579 129 (`lto16`).

| work | Chromium base | `lto1` | `lto16` | Node base | `lto1` | `lto16` |
|---|---|---|---|---|---|---|
| HR mzML read | 742.7 | 757.9 | 651.2 | 837.7 | 840.5 | 816.8 |
| HR index | 3376.3 | 3428.9 | 3227.6 | 3670.3 | 3658.6 | 3522.8 |
| 200 XIC from the HR index | 22.9 | 27.3 | 25.0 | 23.4 | 29.8 | 26.1 |
| centroids 100 HR scans | 1076.3 | 1048.3 | 1068.5 | 1069.3 | 1034.6 | 1080.8 |
| 50 XIC + HR peaks | 24.2 | 21.7 | 21.8 | 20.7 | 21.5 | 21.4 |
| entropy 300×300 MS2 | 611.8 | 636.7 | 612.7 | 659.6 | 612.7 | 619.2 |
| LR mzML read | 19.5 | 18.3 | 15.6 | 20.7 | 18.4 | 19.8 |
| LR index | 51.0 | 42.8 | 45.2 | 47.7 | 44.0 | 47.4 |
| 200 XIC from the LR index | 2.8 | 2.5 | 2.7 | 2.7 | 2.7 | 2.9 |
| 50 XIC + peaks (AsLS) LR | 40.9 | 37.8 | 58.0 | 48.8 | 46.4 | 44.5 |
| 200 compositions | 2683.8 | 2707.4 | 2753.9 | 2682.5 | 2717.7 | 2692.3 |
| inflate 64 MB | 333.1 | 330.7 | 305.5 | 327.0 | 314.1 | 336.6 |
| SHA-256 + SHA-1 64 MB | 492.3 | 517.7 | 563.7 | 555.5 | 505.9 | 557.2 |

"200 XIC from the HR index" is slower than `base` in both variants and in both engines (+9-27 %); jobs under 30 ms fluctuate by a few ms between runs.

**Readers modules (Dec 2026): adopted.** `MZLAB_WASM_CDYLIB=1` makes `tools/cargo_wasm.sh build` a `cargo rustc --crate-type cdylib`; `tools/build_lettori_wasm.sh` and `tools/build_misura_ci.sh` set it for every site module; the engine joined in PR 5445 (the XIC regression above did not show in the A/B of #5457). After `wasm-opt`, same bytes out and same speed in Node (`tools/bench_raw.py`): thermo −8.9 %, aperti −8.0 %, sciex −8.4 %, waters −9.1 %, andi −9.8 %, bruker −6.3 %, agilent, shimadzu, valida and wiffwrite −3 to −8 %.

## 11. Codegen units 1, 2, 4, 8, 16 (WASM-CGU-HOT-SPLIT, #5529, 16 Dec 2026)
Question of #5457: codegen-units 16 makes the engine 5.7 % smaller and the cold build 2x faster, but the first bench said some jobs got up to 31 % slower. Same source, same binaryen (`@motore`), `lto = true`, `cdylib` only (`MZLAB_WASM_CDYLIB=1`). Variants `lto1 lto2 lto4 lto8 lto16` of `tools/banco_wasm.py` (`CDYLIB_UNITS`); 4 vCPU cloud, medians of 7 rounds, Node 22 and Chromium 158, check values identical in all five.

Engine (`mzlab-wasm`, optimised bytes / gzip -9): 1 unit 2,430,717 / 1,052,941; 2 units 2,320,781 (-4.5 %) / 1,027,594 (-2.4 %); 4 units 2,322,093 (-4.5 %) / 1,028,809 (-2.3 %); 16 units 2,292,755 (-5.7 %) / 1,019,489 (-3.2 %).

Bench crate (`sol_core`, the jobs of §9; ratio = 1 unit / variant, above 1 is faster; Chromium in brackets):

| job | 2 units | 4 | 8 | 16 |
|---|---|---|---|---|
| mzML HR read | 1.17 (1.31) | 1.13 (1.28) | 1.11 (1.30) | 1.10 (1.27) |
| mzidx HR | 1.09 (1.15) | 1.09 (1.14) | 1.02 (1.12) | 1.02 (1.08) |
| 200 XIC HR index (35 ms) | 0.97 (0.95) | 1.00 (0.94) | 0.98 (0.97) | 0.99 (0.97) |
| centroids 100 HR scans | 1.01 (0.98) | 1.00 (0.99) | 0.99 (0.98) | 0.99 (0.96) |
| entropy 300x300 | 1.01 (0.99) | 1.02 (0.99) | 0.95 (0.97) | 1.01 (0.99) |
| mzidx LR | 0.97 (1.07) | 1.01 (1.02) | 0.98 (0.94) | 0.93 (0.86) |
| 200 compositions | 1.02 (0.99) | 1.03 (0.97) | 1.04 (0.96) | 1.02 (0.93) |
| inflate 64 MB | 1.04 (1.00) | 1.03 (0.96) | 1.01 (1.01) | 1.01 (0.99) |
| SHA-256 + SHA-1 64 MB | 1.00 (1.01) | 0.99 (1.00) | 0.98 (1.02) | 1.01 (1.01) |

- The regressions of the first bench (inflate x0.69, centroids x0.85, 200 XIC x0.82) do not reproduce on this crate. The three jobs under 3 ms (200 XIC LR, 50 XIC + peaks LR and HR) move 10-30 % between two runs of the same binary, so they cannot carry the 5 % gate.
- 16 units loses on mzidx LR in Chromium (x0.86) and on compositions (x0.93); 2 units stays within 5 % on every job above 10 ms in Node and Chromium. Cold build of the engine: about 3 min at 1 unit, much less at 16.
- Verdict: 2 units keeps most of the gain (-4.5 % bytes, -2.4 % gzip) without a job slower than the noise. Not applied here: `codegen-units` is in the shared `release` profile, and a change moves every `.wasm` and its cap. Follow-up issue WASM-CGU-2-ADOPT. Per-crate `[profile.release.package.*] codegen-units` was not needed.
- **Adopted for the engine** (WASM-CGU-2-ADOPT, #5603, 16 Dec 2026): `tools/cargo_wasm.sh` sets `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=2` for `-p mzlab-wasm` only; the shared `release` profile keeps one unit for native builds.
  - Libraries module with two units: 677,599 -> 686,538 B (+1.3 %, CI, over its tolerance), so the other modules stay at one unit until each has its own CI line.
  - Real engine after the `.wiff` move: 2,218,084 -> 2,153,391 B (-2.9 %), gzip 955,408 -> 944,387 (-1.2 %), local, same binaryen. CI line with two units: 2,151,926 B.
  - Node, same 80 MB synthetic HR mzML, median of 5, three alternating rounds: `prepare_upload` 453-601 ms at one unit, 475-504 ms at two; `build_mzidx` 1253-1379 vs 1267-1325 ms; identical stats text.
  - Caps follow the CI size lines.

## 12. Codegen units per module (WASM-CGU-2-PER-MODULE, #5704, 17 Dec 2026)
- `python3 tools/banco_cgu.py` builds every module of `tools/moduli/` with one and with two units (own target directory each, wasm-bindgen, wasm-opt with the module's set) and writes bytes and gzip. 72 modules; the engine was done in §11.
- Rule: two units when the module shrinks by more than 1 % and its gzip does not grow. 33 modules pass; the 5 best are filemethod -9.0 %, specdeconv -8.3 %, methodview -7.3 %, msngrafo -7.1 %, ion -6.5 %. The other 39 grow or gain too little (hr +0.1 %, finder-lr +1.3 %, msnfigura +1.7 %, flowkin +1.7 %, attributio-all +0.9 %, librerie +1.0 %) and stay at one unit. `lettori-wiffwrite` and `raw` shrink 1.2 % in bytes but their gzip grows: they stay at one unit too.
- `tools/cargo_wasm.sh` lists the chosen modules; the readers and the finder modules are told apart by their features.
- Speed: not measured module by module. The jobs are the same `mzlab-core` code that §11 timed with two units on the engine (no job slower than the noise); the bench of one module needs its own browser rounds, left to the next pass if a module shows a slow job in CI.
- Local sizes. Caps follow the CI lines; no cap is changed here. Full table: the PR body.

## 13. Libraries with LTO; units on the search box are not a stable gain (WASM-WEIGHT-TRIM, 22 Dec 2026)
- **`librerie` had no LTO.** Its build line in the site workflows and in `tools/prepara_sito.py` lacked `MZLAB_WASM_CDYLIB=1` (section 10). As the cdylib alone: 732,666 -> 663,395 B (-9.5 %). More units grow it (2: +0.8 %, 16: +3.6 %), so it stays at one. `desktop.yml` still uses a plain `cargo build` without `wasm-opt`.
- Check in Node, both builds: 6,000 synthetic spectra, import, verify, identity, best, analogues and match, 8 alternated rounds. Same answers. The best time of every job is 5 to 15 % lower with LTO; the medians move both ways within the noise. No browser timing.
- **Discarded: four units on `search`, `calc`, `ion`.** On one commit they were 5 to 6 % smaller than with two; 20 commits later they were 1.2 to 1.6 % larger. The sizes move by about 13 kB with the way the code splits into units. Measure a unit count on two different commits before adopting it.
- **Discarded: a lower `opt-level` for `mzlab-core`** (adopted later for `calc`, section 14). With `z` calc, search and ion are 22 % smaller but up to 20 % slower; with `s` 12 % smaller and about 8 % slower. Same answers in both.
- **Still over the cap, inside the tolerance:** `chem` (233 kB are data tables that the results need). Local sizes. No cap is changed here; the caps follow the CI lines.

## 14. `mzlab-core` at `z` in `textread` and `calc` (WASM-NEAR-CAP, #7064, 22 Dec 2026)
- Both were over their cap and inside the tolerance; `textread` had 3 kB left. Local builds, `mzlab-core` at 3 -> `z`: `textread` 177,558 -> 150,503 B, `calc` 290,108 -> 239,667 B. No cap is changed.
- Time in Node, median of 41, same answers. Filter over 20,000 rows: 17-24 -> 29-34 ms. One ion: 0.015 -> 0.025 ms. One calculation of the search box: 0.1 -> 0.14 ms. Section 13 discarded `z` because it is slower; the ratio is real, but on one short text it is under 0.1 ms.
- `s` gives less room (167,350 and 268,745 B). Not adopted for `rolewords` (228,147 -> 192,210 B): it is under its cap, and 1,000 sample names take twice as long (7 -> 14 ms). No browser timing.

## 15. `mzlab-core` at `z` in `flowplan` and `flowtp` (FLOWPLAN-UNDER-CAP, 22 Dec 2026)
- `flowplan` passed its tolerance on `main` (357,498 B, 356,966 allowed) after a longer message of `flow auto` (#7154, +906 B). `flowtp`, the same package with the feature `tp`, was inside the tolerance.
- Local builds, 3 -> `z`: `flowplan` 357,498 -> 271,461 B (cap 339,968), `flowtp` 406,064 -> 311,615 B (cap 393,216). No cap is changed.
- Time in Node, median of 41 (9 for the long lists), same answers. Plan of 3 files: 3-4 -> 4-5 ms. 300 files: 23 -> 30 ms. 1,000 files: 42 -> 57 ms. With a molecule, 3 files: 4.4 -> 5.5 ms. The plan runs once per press of the button. `FlowBatch` was not timed. No browser timing.

## 16. `mzlab-core` at `z` in two reader modules (READERS-WASM-ROOM, 23 Dec 2026)
- Local builds of one commit, 3 -> `z`: `lettori-shimadzu` 396,648 -> 348,394 B (cap 385,024), `lettori-sciexmetodo` 225,914 -> 190,562 B (cap 221,184). No cap is changed.
- Time in Node on the private real files, best of 4 to 7 runs, sum over the files. Shimadzu to mzML, 16 files (15 convert, one is refused by both builds): 3.61 -> 3.83 s (+6 %), same mzML. Method of a SCIEX file, 88 files: 407 -> 433 ms (+6 %), same documents. No browser timing.
- No gain on `flowstat` (525,815 -> 525,511 B). `flowtab` goes from 598,116 (CI) to 559,112 B; not adopted, its time was not measured.
- To try a level by hand, edit the `case` of `tools/cargo_wasm.sh`. A `--config` written after the subcommand makes cargo drop the one that `cargo_wasm.sh` sets before it, and the size comes out too large.

## 17. `mzlab-core` at `s` in the two Thermo readers (THERMO-WASM-CAP, 23 Dec 2026)
- `lettori-thermo` and `lettori-thermo-cold` passed their tolerance on `main` after #7338 and #7326. Local builds of one commit, 3 -> `s`: 792,045 -> 734,556 B (cap 741,376) and 927,140 -> 856,473 B (cap 876,544). No cap is changed. `z` gives 679,592 B for the first.
- Same answers on 24 private real files (index, every scan, method, header, traces) and the same mzML.
- Time in Node, sum over the files, best of 4 runs, `s` (`z`): every scan +46 % (+41 %), about 1.5 microseconds each; method +4 % (+43 %); file header +4 % (+26 %); open -4 % (+6 %). Conversion to mzML +4.5 % with `s`, best of 2.
- Time in Chromium with `s`, from the choice of the file to the open page, median of 4: 3.4 -> 3.5 s, 4.1 -> 4.2 s and 2.7 -> 2.8 s for three files, inside the spread of the runs. `z` was not timed there.

## 18. Std sorts taken out of the engine (WASM-ENGINE-ROOM, 23 Dec 2026)
- The engine with #7440 was 2,302,751 B, 3 kB under its tolerance. Five copies of the std sort and one map are gone: 2,274,789 B (-27,962 B, local builds of one commit). No cap is changed.
- The median of a map column selects instead of sorting; the difference of two spectra uses `order_by_f64`; the tile keys use `sortc`; two small `BTreeMap` are not built with `collect`, which brings a sort of its own.
- Same results. Native time, best of 9 to 15: median of 1,000 columns of 1,000 values 17.9 -> 3.6 ms, difference of 100,000 lines 5.8 -> 4.3 ms, 4,000 tile keys 0.09 -> 0.35 ms. No browser timing.
- **Discarded: a shared hasher for the `HashMap`s.** The growth code of a map is about 1.6 kB per type with or without SipHash inside; the engine grew by 5 kB.

## 19. `mzlab-core` at `s` in the HDF5 reader (WASM-CAPS-ROUND, 23 Dec 2026)
- `lettori-hdf5` passed its tolerance on `main` by 351 B after three merges of one day. Local builds of one commit, 3 -> `s`: 645,471 -> 609,005 B (cap 614,400). No cap is changed.
- Same mzML from six synthetic files and two public examples (mzMLb and mz5). Conversion in Node, best of 5 rounds of 60: not slower on any of them.

## 20. `mzlab-core` at `s` in the Agilent reader (READ-AGILENT-IMS, 23 Dec 2026)
- With the ion-mobility runs the module passed its tolerance. Local builds of one commit, 3 -> `s`: 643,545 -> 590,655 B (cap 606,208). No cap is changed.
- Same mzML from two ion-mobility test runs and a public DDA run. Conversion in Node, best of 5: 40 -> 42 ms, 50 -> 54 ms, 1,572 -> 1,571 ms.

## 21. `mzlab-core` at `s` in four more modules (WASM-CAPS-ROUND, 23 Dec 2026)
- All were over their cap and inside the tolerance, and #7454 leaves them apart. No cap is changed. Local builds of one commit, 3 -> `s`: `lettori-waters` 404,533 -> 384,664 B, `hr` 1,999,421 -> 1,951,292, `formula` 521,681 -> 508,574, `mobility` 294,604 -> 283,053. `lettori-waters` and `formula` are back under their caps; `hr` (+0.3 %) and `mobility` (+0.2 %) stay just over, inside the tolerance.
- `formula` also builds three maps of the isotope ladder without `collect` (-7 kB); its two sizes above both have that.
- Same answers in Node: `lettori-waters` on private real files (index, scans, method, traces, mzML), the others on the calls below.
- Time in Node, `s` over 3, best of 3 to 9: `lettori-waters` 1.04 (scans 1.13); `hr` detection 0.96 on two real files; a mobility map 1.06; the formulas of 120 ions 1.10 (0.83 -> 0.92 s with wide limits). No browser timing.
- **Measured before the joins of #7454, not adopted here** (size at `s`, time in Node over 3): `bruker` -5 % (1.03), `mzpeak` -5 % (0.99), `sciex-cold` -6 % (1.03), `flowtab` -3 %, `flowstat` -4 %, `rolewords` -9 % (1,000 names 19 -> 23 ms), `manions` -7 % (not timed). Same answers. A joined module must be measured again.
- **Not adopted:** `lettori-sciex` (scans 1.87), so a module joined with it stays at 3; `z` for `formula` (1.40). `flowreports` grows with both levels; `flowpkg` stays 942 B over with `s`. `chem` is #7222.
