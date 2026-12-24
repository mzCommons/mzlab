# mzlab-filemethod-wasm

wasm-bindgen bridge of the routes on the method of a file and on how it is read: `file method`, the ion-scale values of a method, the Agilent method folders `*.m`, the correction of a Waters function and the detection parameters of several files. `mzlab-cli` and the app answer the same routes.
One `.wasm` (`filemethod`), loaded at the first of these requests by the `rust-*.js` files of `mzlab/web/`. Errors are JSON `{"error_key","params"}` strings.
