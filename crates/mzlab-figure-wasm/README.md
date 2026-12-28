# mzlab-figure-wasm

wasm-bindgen bridge of the figure files (`mzlab_core::figure_scene` and `figure_tiff`): PDF, SVG, PowerPoint and TIFF, the bytes `mzlab-cli figure` writes.
With them the SVG of the RT x m/z cascade (`cascade-figure/1`), the bytes of `mzlab-cli trace cascade --figure`.
A `.wasm` of its own (`figure`), loaded by the export worker of `mzlab/web/figure-scene.js` and, for the cascade, by the worker of the engine. Errors are JSON `{"error_key","params"}` strings.
