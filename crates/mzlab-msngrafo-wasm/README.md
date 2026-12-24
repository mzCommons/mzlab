# mzlab-msngrafo-wasm

wasm-bindgen bridge of `mzlab_core::msngraph`: the `.mzidx` and mzML of an MSn infusion give the fragmentation graph `msn-graph/1`; `expectations` gives the structure
rules of a SMILES, `src/figure.rs` the SVG or HTML figure (`msn.figure@1`) and the page of one feature (`feature-card/1`).
One `.wasm`, loaded by the engine worker on the first request of the graph, by the Flow pool on the first `msn.figure` and by the Card button.
Area files: `docs/agenti/msn-graph.md`, `docs/agenti/msn-manual.md`.
