# mzlab-estimate-wasm

wasm-bindgen bridge of `estimate/1` (`mzlab_core::estimates::route`): the detection parameters measured on several files put together, as `mzlab-cli estimate` writes them.
A `.wasm` of its own (`estimate`), loaded by `mzlab/web/rust-worker.js` at the first `lr_estimate`. Errors are JSON `{"error_key","params"}` strings.
