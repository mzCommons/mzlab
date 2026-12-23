# mzlab-specions-wasm

wasm-bindgen bridge of `api/specions` (`mzlab_core::specpeak::ions`, docs/agenti/infusion-graph.md): the ions of a mean spectrum, a row each, over the `.mzidx` in OPFS;
the bytes are those of `mzlab-cli spectrum ions`. A lazy `.wasm` of its own, next to `specpeak`: fetched by `mzlab/web/rust-raw.js` when the peak table of a mean spectrum opens.
Errors are JSON `{"error_key","params"}` strings.
