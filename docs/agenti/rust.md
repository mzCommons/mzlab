# Rust engine (`crates/`)
Editing rule: this file states how the Rust engine is, verified against the code; rewrite the line a change makes false, never add history, dates or PR numbers.
Keep it in English and under 16 000 bytes: a new module gets its detail in its own header or area file, here at most a word in the crate line.

Module-level detail lives in the code (module headers) and in the area files listed at the end; to find a module: `python3 tools/indice.py` then `grep -n '<name>' docs/agenti/mappa.md`.

## What runs where
- One engine, two targets: the site runs the crates as `.wasm` inside Web Workers (`static/wasm*/`); the desktop app and `mzlab-cli` run the same crates natively (mmap, threads, no wasm caps). Every function exists in both, with a byte-for-byte parity test (AGENTS.md).
- Crate boundaries are checked from `Cargo.lock` (`tests/test_crate_boundaries.py`): only `mzlab-cli` and `mzlab-desktop` reach a network crate; `mzlab-core` uses only `mzlab-picchi`, `mzlab-rawsynth` and `opentfraw`; only `mzlab-desktop` builds on `mzlab-cli`; nothing builds on `mzlab-desktop`.
- Python (`mzlab/`, `tools/*_reference.py`, `tools/golden.py`) is only the reference of the parity tests: a new computation is written in Rust; Python changes only to fix a bug the parity found.
- Rust returns i18n keys and parameters (`error.rs`, JSON `{error, error_key, params}` at the bridge), never user text.

## Crates (workspace in `Cargo.toml`; `vendor/opentfraw` and `vendor/sci-form-embed` are excluded)
- `mzlab-core`: the engine. mzML reader (`mzml*.rs`, quick-xml, base64, flate2 with `zlib-rs`), mzML writer (`mzmlwrite/`), `.mzidx` builder and readers (`mzidx*.rs`, `idx*.rs`), every `api/...` route of the page (`*route*.rs`, `fileroutes.rs`, `hrroutes.rs`, `lr.rs`, `iteminfo.rs`, …).
- `mzlab-core`, continued: chemistry (`elements.rs`, `composition.rs`, `isoscore.rs`, `subformulas.rs`), statistics (`stats.rs`, `statmat.rs`, `pca.rs`), centroiding (`centroids/`), maps, the MSn tree and graph (`msntree_build.rs`, `msntree.rs`, `msngraph/`), method readers (`metodo*.rs`), the memory budget (`budget_auto.rs`), the Flow step descriptors (`step/`).
- `mzlab-core` features: `thermo` (default; the `.raw` reader via `vendor/opentfraw`), `precursori`, `mappa-dad` (default), `estesi`, `sciex`, `valida`, `indice`. The engine `.wasm` (`mzlab-wasm`) turns off `thermo` and `estesi`: vendor readers reach the page through the readers modules (`readers-module.md`).
- `mzlab-picchi`: peak picking, signal processing, compact sorts (`sortc`); its own crate so it builds at opt-level 3. `mzlab-core` re-exports its modules under the same paths (`mzlab_core::sortc`, …).
- `mzlab-wasm`: wasm-bindgen bridge of `mzlab-core` (`Engine`, one slot per opened file); runs ONLY in a Web Worker (`rust-worker.js`).
- `mzlab-lettori` + `mzlab-lettori-wasm`: vendor-format readers, one `.wasm` per family (`aperti`, `andi`, `thermo`, `agilent`, `sciex`, `waters`, `shimadzu`, `bruker`, `valida`), loaded on demand; never in the engine `.wasm` (`tests/test_lettori_wasm.py`). See `readers-module.md`.
- `mzlab-lib` + `mzlab-lib-wasm`: spectral libraries (MSP/MGF/MassBank/JSON parsers, `.mzlib`, Flash indexes, scores); used only by `libreria-worker.js` (`libraries.md`).
- `mzlab-feat` + `mzlab-feat-wasm`, `-table-wasm`, `-grafo-wasm`, `-import-wasm`, `mzlab-attributio-wasm`, `mzlab-finder-lr-wasm`: feature detection, tables, mzFinder and Attributio (`mzfeat.md`, `attributio*.md`, `wasm-caps.md`).
- Other `.wasm` bridges, one per lazily loaded module (`crates/mzlab-*-wasm`: `flowcal`, `flowkin`, `mol`, `parent`, `msnfigura`, `normative`, `pack`, `raw`, `rotte`, `ticfondo`), each with its purpose in its `lib.rs` header; `mzlab-ops`: the native orchestration of the engines shared by browser bridge, CLI and app.
- `mzlab-msngrafo-wasm`, `mzlab-msnregole-wasm`: the MSn fragmentation graph and its structure rules, separate `.wasm` loaded on first use (`msn graph.md`).
- `mzlab-chem` + `mzlab-chem-wasm`: 3D geometry from SMILES and reactivity (`reatt/1`), administrator mode only.
- `mzlab-mol`: the `mol/1` structure record (SMILES/CXSMILES, molfile, deterministic JSON, core hash); in no `.wasm` (`mol.md`).
- `mzlab-target`: target and suspect lists (RFC 4180 CSV). `mzlab-llm` + `-wasm`: the assistant's tool catalog and streams.
- `mzlab-rawsynth`: the one writer of synthetic Thermo `.raw` files (invented numbers, valid head checksum) for tests and benches; a dev-dependency only, never in the product or a `.wasm` (#5895). Its `set` (example `write_set`) is about ten small files, one per layout; `tools/raw_layout_check.py FILE.raw` walks the blocks of an instrument file or a synthetic one with the same rules (`tests/layout.rs`), `tools/rawsynth_msconvert.py` compares them with msconvert where Docker runs (#5895 step 3).
- `mzlab-cli`: the native command line and the Flow runner (`flow.rs` registry, one `flow_*.rs` per step; `cli.md`, `cli-passi.md`, `rust-flow.md`, `rust-step.md`). Never in a WASM graph.
- `mzlab-desktop`: the Tauri v2 app, the page behind `mzlab://` with a native engine (`rust-desktop.md`).

## Rules enforced by CI and tests
- **Lint** (`python3 tools/controlla_rust.py`, job `rust-lint` of `rust.yml`): clippy on the whole workspace (`--all-targets`) and `cargo fmt --check` against `tools/clippy_base.json`, which can only shrink. A new lint in a file, or a file fmt no longer accepts, is red. `--update` rewrites the base and refuses if anything got worse; `--only-fmt` is the fmt half (pre-push hook via `pre_pr.py`).
- Parsing modules carry `#[warn(clippy::unwrap_used, clippy::indexing_slicing, clippy::cast_possible_truncation)]` on their `mod` line in `mzlab-core/src/lib.rs`; a new parsing module gets the same line.
- `cargo machete` (same job): a dependency no source names is removed from its `Cargo.toml`.
- **No std sorts in `mzlab-core`** (`crates/mzlab-core/clippy.toml` disallows `slice::sort*`: ~2.5 KB of `.wasm` per call site). Use `sortc::slice_by`, `slice_by_key`, `slice_ord`; floats with `sortc::asc_nan_last` / `desc_nan_last` (NaN last), not `partial_cmp(..).unwrap_or(Equal)`. `mzlab-feat` and `mzlab-chem` use the `sortc::SortC` trait methods (`sortc_by`, `sortc_by_key`, `sortc`); `mzlab-lib` and `mzlab-feat-wasm` use `mzlab_picchi::sortc` (`by`, `any_by`, `SortC`).
- The std sorts that stay carry `#[allow(clippy::disallowed_methods)]` and the reason: measured hot spots (std ~2× faster) and the `partial_cmp(..).unwrap_or(Equal)` cases where a NaN makes the order partial and changing the algorithm would change results (`statref.rs`, `statmat.rs`, `pca.rs`).
- **WASM graph is pure Rust**: `rust-wasm` fails if `cargo tree -e no-dev --target wasm32-unknown-unknown` of `mzlab-wasm`, `mzlab-lib`, `mzlab-lib-wasm`, `mzlab-feat`, `mzlab-feat-wasm`, `mzlab-feat-table-wasm`, `mzlab-flowcal-wasm` or `mzlab-feat-grafo-wasm` contains `memmap2`, `zstd-sys`, `libz-sys` or `cc`. Zstandard is always `ruzstd`; `memmap2` only in `mzlab-desktop`.
- **No relaxed SIMD** in build files (`tests/test_guardie_regole.py`). Every `.wasm` is built with `+simd128` (`.cargo/config.toml`), one binary with no fallback; the page checks support with `WebAssembly.validate` in `capacita.js`.
- **Mass constants** `ELECTRON`, `PROTON`, `PROTON_6DP` (the rounded value of the golden data and the Python reference) and `C13_STEP` are written only in `mzlab-core/src/elements.rs`; other files import them by name (`test_guard_mass_constants_only_in_elements`).
- **Memory** (`memory.md`, `tests/test_guardie_memoria.py` in `rust-wasm-guardie`): the peak linear memory of each phase on the synthetic series stays under `tools/guardie_memoria.json` + 10 %; an exported WASM function returning a whole `Vec<u8>` is refused unless listed in `tools/api_byte_ammesse.txt` (new outputs write to a `WriteAt` sink; `tools/controlla.py`).
- **Size caps** of every `.wasm` (bytes after `wasm-opt`, via `tools/wasm_opt.sh`): the `limit_*` variables of `tools/build_feat_wasm.sh` and `tools/build_lettori_wasm.sh`, the library cap in the build steps of `pages.yml`; numbers and margins in `wasm-caps.md`. A build over its cap is red.
- **Determinism**: the same synthetic Flow gives the same SHA-256 natively and as WASI (`tests/test_flow_determinismo.py`, job `rust-det`, on main only). On a pull request `rust-lint` checks that the CLI compiles for `wasm32-wasip1`.
- **Dependencies**: `cargo deny` (`deny.toml`: licences and sources) blocks when manifests, lockfile, `vendor/` or `deny.toml` change; RustSec advisories run daily in `advisories.yml`, outside the PR checks.
- **`unsafe`**: `#![forbid(unsafe_code)]` in `mzlab-core`, `mzlab-wasm`, `mzlab-lib`, `mzlab-lib-wasm`, `mzlab-feat`, `mzlab-feat-wasm`, `mzlab-feat-table-wasm`, `mzlab-flowcal-wasm`, `mzlab-flowkin-wasm`, `mzlab-attributio-wasm`; the only `unsafe` in the workspace is in `mzlab-desktop`: `Mmap::map` in `src/mapped.rs` the SIGBUS guard of mapped files in `src/mapped_guard.rs`, and `GetDriveTypeW` in `src/mapped_volume.rs`.
- Readers and converters (`mzlab-lettori`, `mzlab-core::mzmlwrite`, CLI, `vendor/opentfraw`) may use `unsafe` only in a small isolated module (SIMD, mmap, decoding), never in the browser build: crate `forbid` → `deny`, module `#[allow(unsafe_code)]`, and per block a `SAFETY:` comment, a test, a fuzz target and a comparison with the safe version.
- `rust-ok` is the only required name for the protected `main`: it is green when every Rust job passed, or when `changes` found no Rust path (then the jobs are skipped). `rust.yml` has no path filter for this reason.

## Build profiles and memory
- Toolchain pinned in `rust-toolchain.toml` (with the `wasm32-unknown-unknown` target); `Cargo.lock` is committed. `.wasm` and `pkg/` are never committed: `pages.yml` builds them into `site/static/`.
- `release`: `opt-level = "z"`, LTO, one codegen unit, `panic = "abort"` (a panic kills the instance; the JS supervisor restarts the worker, and two deaths in a minute make the page ask for a reload). `mzlab-core`, `mzlab-picchi`, `quick-xml`, `base64`, `zlib-rs`, `miniz_oxide` build at opt-level 3 (measured with `tools/banco_wasm.py`). `desktop` and `cli` profiles inherit `release` at opt-level 3; `desktop` has `panic = "unwind"` (macOS web view, `panic_exit.rs`) and a hook that still ends the app on a panic.
- WASM memory: 32 MB initial, 4 GiB maximum (`.cargo/config.toml`; it reserves nothing). The working budget is chosen by `mzlab-core::budget_auto` (`memory.md`). Large allocations use `try_reserve` and fail with an i18n key, never abort.
- Numbers: m/z `f64`, intensity `f32` (an array is read only at the width it needs), entropy `f64`.

## Parity with the Python reference
- Pattern: `crates/<crate>/tests/<name>_parity.rs` compares the Rust output with `tools/<name>_reference.py` (JSON compared leaf by leaf, tolerance stated in the test). Without python3 and numpy the test is skipped; `MZLAB_GOLDEN_STRICT=1` turns the skip into a failure.
- Small references are committed in `tests/golden/ref/` (`componenti`, `composizione`, `composizione_rotta`, `msntree`, `msntree_rotta`, `statistica`, `statmat`, `stats`) and need no python3; rewrite them with `python3 tools/create_golden_ref.py [name]` only after a deliberate change of the reference. The big ones (maps, origin, example indexes) are written by the test into a temporary folder.
- Golden reader data: `crates/mzlab-core/tests/golden.rs` against `tests/golden/` (edge indices identical, then areas 1e-4, m/z 1e-6, entropy 1e-9). `python3 tools/golden.py --verify` checks, `--synthetic DIR` writes the synthetic mzML the Rust tests read, `--create` only when the reference changes on purpose (it also rewrites `esempio_*` with format-only differences: commit only the file you meant).
- A value out of tolerance is different logic: fix the logic, never widen the tolerance.
- Traps for bit-identical results: Python ≥ 3.12 `sum()` on floats is Neumaier-compensated, so where Python uses `sum()` Rust uses `pysum`; `ndarray.sum()` is pairwise (`stats.rs`); numpy's `default_rng(seed)` is reproduced bit for bit by `rng.rs` (`Pcg64`, SeedSequence, Lemire bounded ints); `jsonb.rs` writes NaN as `null`; rounding is `elements::round_half_up`; `statmat::svd`/`eigh` match numpy up to the sign of eigenvectors, which the caller fixes.
- Tests without a Python reference (e.g. `peakq.rs`) prove themselves on synthetic traces in their `tests` module.
- Python with no Rust equivalent: `ion_shift` and `expand` of `mzlab/chem/contaminants.py` (catalogue `mzlab/chem/contaminants.json`, PEG/PPG/siloxane series), to port with a parity test; the validation gates and metrics of `tools/valida/` (`metriche.py`, `cancello_misure.py`, `lr_criteri.py`, `isotopologhi.py`) and the endpoints `p1`…`p5` of `tools/bench/metriche.py` stay Python, since they are dev tools that check the engine from outside.

## Speed
- A speed gain counts, even a few percent, when measured beyond the noise (repeated, median, same result) with small readable code: the PR gives the % on the step and on the total and adds a row to `measurements-speed.md`.
- A dependency for speed is accepted if it gains ≥ 3 % measured on its target, has a permissive licence (`cargo deny`) and the PR shows the Cargo lines and the before/after numbers.
- Load time of a file: `cargo run --release --example load -- FILE.mzML`; other timing examples sit in `crates/mzlab-core/examples/*_tempi.rs`; WASM benches across browsers: `tools/banco_wasm.py` (`banco-wasm.yml`).

## Build and test
- Native: `cargo test --release -p mzlab-core` (or `-p <crate>`); CI splits the workspace into `rust` (mzlab-feat), `rust-core` (core, lettori, lib, mol, target), `rust-misc-a` (Attributio, chem, llm), `rust-misc-b` (the rest).
- WASM: `cargo build --release --target wasm32-unknown-unknown -p mzlab-wasm`; check the graph with `cargo tree -e no-dev --target wasm32-unknown-unknown -p mzlab-wasm`.
- Before pushing: `python3 tools/pre_pr.py`; full: `python3 tools/verifica.py` (`--no-e2e` without the browser).
- The site with the real `.wasm`: `sito-rust.yml` (PRs touching `crates/`, the page or the build; by hand with `workflow_dispatch` and `solo=e2e_lr,e2e13,…`). It is not required, and it is the engine's test bench when the container cannot build the `.wasm`.
- Page-side debugging: `MZLAB_TRACE` (an array defined on `window` before loading) records rpc and fetch with timings; every route served by `lr.js` gives the same JSON as Python (`e2e_lr.py`).

## Area files
- Engine in the page, `api/...` routes, Thermo `.raw`: `rust-routes.md`. `.mzidx` builder and the site's worker pool: `rust-mzidx.md`, format in `mzidx.md`.
- Readers modules: `readers-module.md`. Memory and budget: `memory.md`. `.wasm` caps: `wasm-caps.md`. Measures: `measurements-rust.md`, `measurements-speed.md`.
- Desktop app: `rust-desktop.md` (mzFinder native: `rust-desktop-finder.md`). Flow: `rust-flow.md` (`mzflow/2`, `prov/1`), `rust-step.md` (`step/1`), `cli.md`.
- `mol/1`: `mol.md`. Libraries: `libraries.md`. Features: `mzfeat.md`. MSn graph: `msn graph.md`.

## Code written twice (rules)
- **Consolidate without growing**: a shared JS helper goes into a startup file that everyone already loads (`numeri.js`, `html-sicuro.js`, `i18n.js`), never into a new startup file. A function moved into `mzlab-core` is free in the modules that already link it, but brings JSON and formatting into those that did not use it: run `tools/ci_wasm_dimensioni.py` before and after, the caps do not rise. Every replacement in Rust keeps the bytes wherever a golden datum or a parity test pins them.
- **Not duplicates** (checked): the Python references (`mzlab/*.py`, `tools/*_reference.py`), the JS glue (`rust-worker.js`, `rust-bridge.js`, `flow/lazy/flow-web-*.js`), the parabola centroid of `composizione.js` against the gaussian one of `crates/mzlab-core/src/centroids/emit.rs`, `deconvolve/old/` (frozen reference of the tests), `attributio/review/isotopes.rs` (separate on purpose); desktop and `.wasm` share the routes of `mzlab_core::routes::Routes`.
