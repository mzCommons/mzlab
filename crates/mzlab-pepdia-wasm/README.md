# mzlab-pepdia-wasm

The `.wasm` `pepdia` of the site: `quant dia` (`mzlab_core::pepdia::route`, [docs/agenti/peptide-dia.md](../../docs/agenti/peptide-dia.md)) over the `.mzidx` of one or more runs. A worker of its own loads it, because an extraction takes minutes and more than 1 GB; the memory goes back when the worker ends.
