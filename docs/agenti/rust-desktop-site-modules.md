# Site modules in the desktop app

The app ships the page of the site without `static/wasm/`, `wasm-feat/` and `wasm-lettori/` (`desktop.yml` builds only `wasm-lib/`). A page script that loads one of them has a `MZLAB_DESKTOP` branch to a native route, or a reason why the app never needs it. `tests/test_app_wasm_guard.py` fails on a new script that has neither.

| Script (page) | Site module | In the app |
|---|---|---|
| `qualita.js` (`window.QUALITA`: quality, detection, labels, one-click integration, edges, noise, area, window ends, flat window, background, front, main peak) | engine `.wasm` through `peaks-worker.js` | `rpc` op `peaks` (`rpc_peaks.rs`): the page sends the export name and its arguments (`peaks-kernel.js`); same bodies in `mzlab_core::peakq::page_kernels` / `page_kernels_text` |
| `esporta-dati.js`, `importa-dati.js` (export and import of all data) | engine `.wasm` `zip` / `unzip` in `esporta-dati-worker.js` | routes `zip` and `unzip` of `protocol.rs` (`mzlab_core::zip`); the worker keeps only op `opfs` and loads the engine on first zip |
| the atoms behind the matched peaks of a library candidate | `msngrafo` of `wasm-feat/` (`rust-msngrafo.js fragAtoms`) | `rpc` op `fragatoms` (`mzlab_feat::chem::peak_atoms`) |
| `infusione-grafo-apri.js` (open a saved fragmentation graph without its view) | `msngrafo` of `wasm-feat/` (`rust-msngrafo.js msnCompleta`) | `rpc` op `msncomplete` (`mzlab_core::msngraph::completa`) |
| `disegno-frammenti.js`, `disegno-verifica.js`, `libreria-normative.js`, `libreria-corpo.js` | `wasm-feat/`, `wasm-lib/` | their own app routes |
| `rust-worker.js` and what only it imports (`rust-worker-lab.js`, `una-passata.js`, `idx-worker.js`, `idx-aiuto.js`, `impronta-worker.js`, `rust-raw.js`, `rust-masscal.js`, ...) | engine, `wasm-feat/` | not loaded: `prepare.py` puts `desktop-worker.js` in place of `rust-worker.js` |
| `rust-bridge.js`, `browser.js` | engine `.wasm` compile and preload hint | unused: the native worker answers `ready`; one 404 |
| `carica-modulo.js` (`LETTORI_MOD`) | `wasm-lettori/` | the app reads vendor files with its native readers |

The rpc kernels take numbers as JSON; NaN, the infinities and -0 travel as text, so the native kernel gets the bits the `.wasm` one gets. Parity: unit tests of `rpc_peaks.rs` (bits of every answer against the core body) and the step "peak measures without site modules" of `crates/mzlab-desktop/tests/e2e_shim.py`.
