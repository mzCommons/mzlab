# mzlab-functions-wasm

wasm-bindgen bridge of `mzlab_core::functions`: `functions_list` gives the `functions/1` text of an index, `functions_apply` writes the user's readings (`2=ms2`) in it. Loaded on the first request, by `mzlab/web/rust-functions.js`. Errors are JSON `{"error_key","params"}` strings. See `docs/agenti/functions.md`.
