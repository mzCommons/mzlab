# mzlab-spectrum-wasm

wasm-bindgen bridge of five questions on one spectrum, each one JSON request and one document, the bytes of `mzlab-cli` and of the app:

- `iso_fit`, `iso_fit_bytes`: the isotope pattern of a formula, `iso-fit/1` (`docs/agenti/isotope-fit.md`), loaded by `mzlab/web/libreria-worker.js`;
- `spec_deconv`: the charge deconvolution, `spec-deconv/1` (`docs/agenti/spectrum-deconv.md`), loaded by the same worker;
- `ms2_annotate`: the formulas of MS2 peaks, `ms2-annot/1` (`docs/agenti/ms2-annotate.md`), loaded by `mzlab/web/rust-ms2annot.js`;
- `glycan`: the glycan compositions of an ion, `glycan/1` (`docs/agenti/glycan.md`), loaded by `mzlab/web/rust-glycan.js`;
- `query_checks`: the checks of a library query, `querychecks/1` (`docs/agenti/query-checks.md`), loaded by `mzlab/web/rust-querychk.js`.

One `.wasm`, fetched on the first of these requests. Errors are JSON `{"error_key","params"}` strings.
