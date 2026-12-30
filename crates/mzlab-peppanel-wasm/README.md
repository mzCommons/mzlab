# mzlab-peppanel-wasm

wasm-bindgen bridge of `quant peptides` (`mzlab_core::peptide_panel::route`, docs/agenti/peptide-panel.md): `PeptidePanel` takes the list, gives the engine its request for
the traces, measures the answer of each run and writes `peptide-panel/1` or CSV. A `.wasm` of its own, fetched when the «Peptide panel» window first measures
(`mzlab/web/rust-peptide-panel.js`, op `lr_peptide_panel`).
