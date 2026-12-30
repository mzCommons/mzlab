# mzlab-pepsearch-wasm

The `.wasm` `pepsearch` of the site: `search peptides` (`mzlab_core::pepsearch::route`, [docs/agenti/peptide-search.md](../../docs/agenti/peptide-search.md)) over the `.mzidx` of a run. `mzlab/web/pepsearch-worker.js` loads it in a worker of its own, because a search can take minutes and hundreds of MB; the memory goes back when the worker ends.
