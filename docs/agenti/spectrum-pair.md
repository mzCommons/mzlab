# Two spectra compared or subtracted

One sample MS2 against one standard MS2, without a library (`crates/mzlab-lib`). Matching against libraries: [spectral-match.md](spectral-match.md).

## 1. Two spectra against each other
`spectrum compare FILE [FILE_B]` (`spectrum-compare/1`, `mzlab-lib/src/speccmp.rs`) scores one sample MS2 against one standard MS2 without a library.
- Both are the nominal-mass bins of `/api/spectrum?rebin=nominal`, matched with `scores::match_peaks` (`--set tol=DA`, default 0 = the same bin) and scored with `scores::cosine_from_pairs`.
- `--a-mz-offset` / `--b-mz-offset` (`DA` or `auto:MZ[@RT]`, as `spectrum get --bin nominal --mz-offset`) go to the route as `mzoff=`: each side's offset is taken off before its bins, so a sample and a standard of different calibrations share bins. Each side block of the document carries `mz_offset_da` and `mz_offset` (the route's evidence, `auto` included); stderr logs them per side.
- The document lists the matched ions with both intensities, the ions each side lacks and the collision energy of each (a warning when they differ by more than `ce_tol`, default 0.5 eV).
- The CLI, the app (`speccompare` op) and the site (`spectrum_compare` in `librerie`) call the same function on the two route answers.
- **Site card** (`mzlab/web/spettro-confronto.js`, lazy module; menu entry "Compare with another MS2 spectrum…" of a non-HR MS2 spectrum, registered in `libreria.js`). Test: `tests_e2e/e2e_spettro_confronto.py`.
  - Side A is the panel's selection, side B the same in another file of the tab. A side is a file, a precursor (one of those the file lists in `ms2_exps`), a time window in minutes and an optional m/z offset (Da or `auto:MZ[@RT]`, as `--a-mz-offset`); `tol` and `ce_tol` are optional (empty = the engine default, logged in the document).
  - The offset goes as `mzoff=` in the side's route query (the route reads and checks it; empty sends nothing, so the answer is the one without an offset). The card lists the offset each side used from `mz_offset_da` and `mz_offset`: for `auto` the ion, the scans, the spread, the status and the engine's warning when the ion was not found or wide.
  - JS fetches `api/spectrum?...&rebin=nominal` per side and hands the two answers to the engine: the `compare` command of `libreria-worker.js` (`spectrum_compare` of the `librerie` .wasm) on the site, the `speccompare` rpc in the app. It only draws the document.
  - The collision energies of a side come from the file's `ms2_exps` for that precursor (the CLI reads the scans of the window): a precursor measured at several energies in the file gives `warn.spectrum.ceMixed` on the site even when the window holds one.
  - **Mirror** (`mirror` in the card, a canvas of its own): A above the axis, B below, each as a share of its own base peak, from `matched`, `only_a` and `only_b` of the document. Matched ions are one colour (`--lv1`) with a dot on the tip and a line between the two bars; ions only one side has are thinner in `--lv3b`, so width and the dot tell them apart as well as hue. The data table is `TDATI`'s (`T` on the canvas, or its button); the drawn bars are in `canvas.dataset.bars` for the test.

## 2. One spectrum minus another
`spectrum residual FILE [FILE_B]` (`residual/1`, `mzlab-lib/src/specresid.rs`) takes the scaled MS2 of side B off side A: what a known compound leaves unexplained in a mixed or chimeric spectrum.
- The sides are those of `spectrum compare` (same flags, same route answers, same warnings). A bin of A pairs one-to-one with a bin of B at the same place or shifted by the precursor difference (rounded; `--set shift=DA` overrides it), closest first, direct before shifted.
- The scale is the least squares of the pairs whose ratio A/B is at most `shared_ratio` times the lower median ratio, so one large shared fragment does not pull it up; `--set scale=` fixes it.
- Each peak of A is `explained` (left 0), `shared` (above `shared_ratio` times the scaled reference: the excess stays) or `left` (no pair). `left_fraction` under `min_left` (default 0.2) sets `search_offered` false.
- The CLI, the app (`specresidual` op) and the site (`spectrum_residual` in `librerie`, worker command `residual`) call the same function. Parity: `crates/mzlab-desktop/tests/parity_spectrum_residual.rs`, wasm leg `tests/test_spectrum_residual_wasm.py`.
- **Site**: the «A − B» button of the compare card loads `mzlab/web/spettro-residuo.js`: the peaks of A with the explained part muted and the left part in the colour of its class, a table (`TDATI` too), and «Search the remainder», which opens «Identification» (`LIBWIN.whatIs` with the peaks) on the left intensities; greyed with its reason when `search_offered` is false.
