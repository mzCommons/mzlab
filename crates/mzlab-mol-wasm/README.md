# mzlab-mol-wasm

wasm-bindgen bridge of the functions on a structure (`mzlab_feat::chem`): checks, CIP, descriptors, substructures, export and drawings on the `mol/1` record of
`mzlab-mol`; labels, analysis, cuts, cleavages and positions of `chem::graph` (`src/graph.rs`); the parent card `parent/1` of the Flow.
One `.wasm` (`wasm-feat/molkit/`), loaded at the first of them by `mzlab/web/draw-kit.js`, the Flow and mzFinder; `mzlab-cli mol ...` and the app (`feat/grafo`) give the same bytes.
Area files: `docs/agenti/drawing.md`, `docs/agenti/mzfeat-wasm.md`, `docs/agenti/parent-card.md`.
