# The ion of a TIC peak (`api/tic_ion`)
Passing over a TIC or BPC shades the XIC of the ion that makes the current rise at that time. Where nothing rises, nothing is drawn.

- **Engine**: `crates/mzlab-core/src/tic_ion.rs` (`Routes::tic_ion`, schema `tic-ion/1`). It reads the file through `Routes`, so the site (`mzml_route`, no new export), the app (`mzmlroute`) and `mzlab-cli trace tic-ion FILE --rt MIN[,MIN..]` (`tic_ion_cmd.rs`) give the same bytes.
- **Rule**: four widths of peak (0.05, 0.1, 0.2 and 0.4 min). For each one the TIC itself must rise above its scan-to-scan noise, else the answer is `"none":"tic"` and no ion is read. Then the 30 strongest ions of the three scans at that time are compared: the median of the three scans less the higher of the medians of the two sides. The largest rise wins if it is at least half of its own height, five times the noise of its sides and half of the noise of the TIC. A wider window replaces a narrower one only with a rise 1.3 times as large. No winner is `"none":"ion"`.
- **Why not the base peak**: a background ion can be the strongest one all along the run. The rule and its limits were fixed before the check on other files; the study is in the private repository (title "Passing over the TIC: which ion to show").
- **Speed**: a flat TIC stops before any trace. The ions are taken from the strongest, and the search ends when no remaining ion is tall enough to win.
- **`hr=0`**: nominal masses, window from -0.2 to +0.8. High resolution uses 10 ppm, at least 1 mDa.
- **Page**: `mzlab/web/tic-ion.js` (`window.TICION`, loaded at the first pass over a chromatogram). It asks for the ion, then its trace (`xicBin`). It keeps 2000 answers and 64 traces, with one request in flight. Under the pointer the m/z is not written: the box holds the time alone (owner, 28 Dec 2026). The shade is an overlay canvas, so the chromatogram is not drawn again.
- **Keys and touch**: with ← → or a finger the shade follows the cursor line (`cursorLine` in `scroll.js`) and its m/z is written beside it. Esc takes it away. The handle of the cursor line says the ion in `aria-valuetext`.
- **Where it is off**: log or normalised scale, cascade, a TIC of an m/z range or with a filter, traces without spectra.
- **Tests**: `tic_ion_tests.rs`, `tic_ion_cmd_tests.rs`, `parity_routes.rs`, `tests_e2e/e2e_tic_ion.py`.
