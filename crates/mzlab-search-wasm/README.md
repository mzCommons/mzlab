# mzlab-search-wasm

wasm-bindgen bridge of the routes that read a short text or a list of names and touch no raw file: the search box, the reader of typed text, the lists of reference ions, the roles, fields and pairing of sample names and the Thermo sequence. `mzlab-cli` and the app answer the same routes.
One `.wasm` (`search`), loaded at the first of these requests by the `rust-*.js` files of `mzlab/web/`. Errors are JSON `{"error_key","params"}` strings.
