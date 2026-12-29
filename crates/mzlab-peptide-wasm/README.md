# mzlab-peptide-wasm

wasm-bindgen bridge of `ion peptide` (`mzlab_core::peptide::route`, docs/agenti/peptide.md): one call takes the text of a peptide and gives `peptide/1` or the CSV of its
fragments. A `.wasm` of its own, fetched when the «Peptide» window first asks (`mzlab/web/peptide.js`, op `lr_peptide` of `rust-worker.js`).
