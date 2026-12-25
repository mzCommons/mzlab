# Charge deconvolution of one spectrum (`spectrum get --deconvolve`, `spec-deconv/1`)

One function, `mzlab_core::specdeconv::deconvolve_text(request)`, answers the same bytes in the three places (as `ion fit`, `isotope-fit.md`):
- CLI: `spectrum get FILE (--rt A[,B] | --scan N) --deconvolve [--set max_charge=6,tol_ppm=5,min_rel=0.5,min_peaks=2,polarity=pos|neg] [--format csv]` (`spectrum_deconv.rs`). The lines are the ones `spectrum get` reads (`mzml_route` first, then the index), `mode` is the file's (`iteminfo::hr_profile`), `polarity` the level's scans unless `--set`. A flag of `spectrum get`, not a command of its own: the compact `commands --json` is at its byte guard. Not with `--minus`, `--bin`, `--peak`, `--sum`, `--id`.
- app: rpc op `specdeconv` (`request`). Site: `spec_deconv` of the lazy `.wasm` `spectrum` (`crates/mzlab-spectrum-wasm`, manifest key `specdeconv`, loaded at the first use), op `specdeconv` of `libreria-worker.js`.
- Interface: spectrum right click «Deconvolve charges» (`spec.deconv`, only on a high-resolution spectrum), `spec-deconv.js` (`SPECDC`): the table under the header (click a row: zoom on the cluster), «Labels» writes `z=2 · M …` notes on the monoisotopic peaks (ordinary notes, `dc: true`, one undo step), «Download CSV» is the engine's `"format":"csv"`.
- Parity: `crates/mzlab-desktop/tests/parity_spec_deconv.rs` (app = function = CLI on a synthetic FTMS mzML, the `.wasm` through `tests/test_spec_deconv_wasm.py` and `tests/specdeconv_wasm_node.js`); engine tests `crates/mzlab-core/tests/specdeconv.rs` (z = 1, 2, 3 within 2 ppm, both polarities). Schema `docs/schemi/spec-deconv-1.json`.

- Resolution (`specres.rs`): with the profile line in the request (`pmz`, `py`; the CLI passes them when the scan is profile) the answer adds `resolution`, one `{mz, fwhm, r}` per kept peak, m / FWHM from the line at half the apex (linear interpolation). No profile line: no member. It feeds the label field «resolution» (the charge field reads `clusters`).

## What it does
1. Peaks above `min_rel` % of the base peak, sorted by m/z.
2. Grouping: `mzlab_core::isogroup::group`, the rule of the feature table (`mzlab_feat::isotopes::group` calls the same code): each peak takes its best lighter parent one 13C step (or a +2 step: 13C2, 34S, 37Cl, 81Br) divided by the charge above it, within `tol_ppm`, with a ratio the averagine of that neutral mass allows. Peaks go in m/z order, so the half or third step of a charge 2 or 3 claims the parent before the whole step of charge 1.
3. A cluster is a group with at least `min_peaks` peaks; its lightest peak is the monoisotopic one. `neutral_mass` = (mono_mz - H+) x z (+ H+ in negative mode); `intensity` the sum; each peak's `step` and its error in ppm against mono + step x 1.00336 / z.
4. `score`: the cosine of the abundance per step against the averagine of the neutral mass (`isogroup::averagine_nominal`), over the steps either holds (the expected ones above 1 % count too). Evidence, not a verdict.
5. Points with no usable m/z (not finite, <= 0, above 100,000) or intensity are left out before the base peak is taken; `tol_ppm` above 1,000 is refused. Refusals: `"mode":"unit"` `err.deconv.unit` (exit 1); unknown member `err.deconv.param`, bad value `err.deconv.value` (exit 2); unreadable points `err.deconv.input` (exit 4).

Out of scope: whole-run protein deconvolution, top-down; a given formula instead of the averagine is `ion fit`.
