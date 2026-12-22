# mzlab-agilentm-wasm

wasm-bindgen bridge of the Agilent method folders `*.m` outside any run (`mzlab_core::agilent::quant`): their `method/1` document and its check against the open run, the rows `mzlab-cli method check` writes.
A `.wasm` of its own (`agilentm`), loaded when the first folder is dropped or picked, by `mzlab/web/rust-metodo.js`. Errors are JSON `{"error_key","params"}` strings.
