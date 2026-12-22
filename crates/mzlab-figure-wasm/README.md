# mzlab-figure-wasm

wasm-bindgen bridge of the figure files (`mzlab_core::figure_scene` and `figure_tiff`): PDF, SVG and TIFF, the bytes `mzlab-cli figure` writes.
A `.wasm` of its own (`figure`), loaded by the export worker of `mzlab/web/figure-scene.js`. Errors are JSON `{"error_key","params"}` strings.
