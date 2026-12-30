# mzlab-proteins-wasm

The `.wasm` `proteins` of the site: `quant proteins` (`mzlab_core::proteins`, [docs/agenti/proteins.md](../../docs/agenti/proteins.md)) over the `.mzidx` of several runs. `mzlab/web/pepsearch-worker.js` loads it in a worker of its own, because a study can take minutes and hundreds of MB; the memory goes back when the worker ends.
