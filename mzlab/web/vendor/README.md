# Third-party code shipped with mzLab (works offline)

- `ketcher/` : Ketcher 3.18.0 (EPAM Systems), Apache-2.0, standalone build (Indigo in WebAssembly, no server).
  Built from the npm packages ketcher-react, ketcher-core and ketcher-standalone with Vite; React 18 (MIT) is bundled.
  Source: https://github.com/epam/ketcher  License: ketcher/LICENSE.txt
- `openchemlib.js` : OpenChemLib JS 9.25.1 (Zakodium / Actelion), BSD-3-Clause. Used for formula and exact mass
  of the structures drawn in Ketcher. Source: https://github.com/cheminfo/openchemlib-js  License: openchemlib.LICENSE
  Built by `tools/libro/editor/build.mjs` (esbuild); licences: `libro/LICENSE-milkdown.txt`, `libro/LICENSE-katex.txt`. Contains no text of the Libro.

## Hand changes to the Ketcher build (redo them after every rebuild; SEC-DRAW-FRAME-ORIGIN)
- `ketcher/assets/index-CVWz0NsB.js`: the Indigo `new Worker(url, opts)` call starts the worker from a `blob:` module (`import "<url>"`) when `self.origin === "null"`, that is when the editor runs in a frame without `allow-same-origin`. Same-origin frames keep the plain call.
- `ketcher/assets/index-CVWz0NsB.js`: `python3 tools/ketcher_fast_edit.py` (repeatable) makes an edit redraw only the atoms that depend on it and stops Raphael from turning a path into text again for every path of its list (DRAW-EDIT-SPEED).
- `ketcher/assets/index-CVWz0NsB.js`: `python3 tools/ketcher_on_demand.py` (repeatable) loads the macromolecules editor only when a monomer is made, and says so when that file or the 3D viewer cannot be had (DRAW-RARE-PARTS).
- Not a hand change: `disegno-testo.js` rewrites texts with non-ASCII characters before every picture, because this Indigo counts their styled parts in bytes. When a new Ketcher is taken, run `tests_e2e/e2e_draw_text_export.py` without it.
- Not a hand change: `disegno-open-ends.js` hides the label at the open end of a chain and gives Indigo a wavy bond in place of a dashed one, because this Indigo writes `[#6]` on the carbons of a query. When a new Ketcher is taken, run `tests_e2e/e2e_draw_open_ends.py`.
- `ketcher/opaque-shim.js` (new, loaded first by `ketcher/index.html`): gives Ketcher in-memory `localStorage` and `sessionStorage` when the browser refuses them in an opaque origin.
