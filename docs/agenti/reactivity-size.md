# Local reactivity: size, speed and licence of the engine (REACTIVITY-SIZE, #5275)
The Fukui map in Draw needs a GFN2-xTB single point for three charge states. The feasibility run in #5275 used OCC.js 0.10.1 (37.13 MB raw, 11.49 MB gzip, about 705 ms start and 487 ms for three states, no result without cross-origin isolation). **Choice (the careful one): use the engine already in the repo, `crates/mzlab-chem` (all logic in Rust, one engine for site, app and CLI), and do not ship OCC.js.** The numbers below are measured here, on one machine, and are not a guarantee.

## Engine against native xTB on fixed geometries
`crates/mzlab-chem/tests/xtb_671_fixed.rs` runs `System::new` and three `solve` calls (charge 0, +1, -1, gas phase, no geometry step) on the seven geometries of `fukui-xtb-reference.md` and compares with the xTB 6.7.1 charge files and the printed `--vfukui` table (data: `crates/mzlab-feat/tests/data/fukui_xtb.txt`).
- Largest atomic charge difference 9.1e-5 (aspirin-sized molecule, 21 atoms). Largest index difference 5.2e-4, which is the rounding of the three printed decimals.
- All states converge, also the anions of water, ammonia and methane that xTB calls unstable.
- Test limits: 2e-4 for charges, 1e-3 for indices. Geometries are invented (RDKit and MMFF), no instrument data.

## Size and speed (18 Dec 2026, 4 cores, Chromium of the container, local server)
| | OCC.js (feasibility run) | `chem` `.wasm` of mzLab |
|---|---|---|
| Code and data, raw | 37.13 MB | 654,761 B after wasm-opt (CI: 649,478 B, cap 655,360 B) |
| gzip | 11.49 MB (-1) | 337,175 B (-1), 309,568 B (-9) |
| Start (fetch, compile, instantiate) | about 705 ms | 13-20 ms on a local server (a network adds the transfer) |
| Three states, 21 atoms, gas | about 487 ms | native 58 ms; in Chromium, `reactivity` of aspirin with one conformer: 147-220 ms first call, 75 ms next calls (ETKDG geometry included) |
| Cross-origin isolation | needed, or `setNumThreads(1)` | not needed: one thread, no shared memory |
| Memory | not measured | wasm memory 32 MiB after the calls; native peak 13 MB for all seven cases |

Water (ALPB) with four conformers: 183-187 ms. Native timing: `cargo test --release -p mzlab-chem --test xtb_671_fixed -- --nocapture`. Chromium timing: build with `tools/cargo_wasm.sh`, `wasm-bindgen --target web`, `tools/wasm_opt.sh`, then call `reactivity(smiles, opts)` in a page. The existing limits in `tests_e2e/e2e_chem_tempo.py` (carbamazepine 5 s, valsartan 15 s) stay.

## Licences
All of it is already listed in `docs/licenses/THIRD-PARTY-LICENSES.md`: sci-form (MIT, parameters and integrals), dxtb and tad-mctc (Apache-2.0, formulas taken over and cited), the ALPB water table (numbers of a published paper, cited). OCC.js and its data would need a new check; this choice avoids it.

## The density view in the module (22 Dec 2026)
`fukui_view` (density maps, drawing to 3D shape) adds 1.7 kB to the module: local build 680,229 B before, 681,888 B after, cap 655,360 B with the 5 % tolerance. The room comes from the extended Hückel fallback, which calls the parts of sci-form instead of `solve_eht` and its support notes (about 10 kB), fewer `format!` calls and `mzlab-core` built at `opt-level = "z"` for this module only (`tools/cargo_wasm.sh`).

## What is still open
- A check on a real tablet.
