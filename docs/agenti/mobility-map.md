# Ion mobility: map and mobilogram (`api/mobility`)
Engine: `crates/mzlab-core/src/mobility_map.rs` (route, JSON, CSV) and `mobility_axis.rs` (the mobility axis). The same `route` runs in the site (lazy `.wasm` `mobility`, crate `mzlab-mobility-wasm`, loaded by `mzlab/web/rust-mobility.js`), in the app (op `mobility` of `rpc.rs`) and in `mzlab-cli trace mobility` (`mobility_cmd.rs`).

## Request
- `level` (1), `rt0`, `rt1` in minutes (default the whole run). A window between two scans takes the nearest scan. The polarity shown filters the scans.
- With `mz`: the mobilogram of that ion. Half window `tol` in Da, else `ppm` (20).
- Without `mz`: the map. `mz0`, `mz1` (default the m/z range of the level), `nmz` columns (600, at most 2000), `nmob` rows (300, at most 1000).

## Axis
- One row per step of the ramp: equal mobilities of the scans are one row. Rows closer than half a step are one row, so a drift of the calibration between frames does not split them.
- A map with more steps than `nmob` groups an equal number of steps per row (`steps`). `mob` holds the mobility of each row. The rows are not evenly spaced in 1/K0: place a value between rows with `mob`, never with the two ends alone.
- One axis has one unit: `k0` (1/K0, V s/cm2) or `ms` (drift time). Scans of another unit are left out.

## Answer
- `mobility-map/1`: `unit`, `level`, `rt0`, `rt1`, `scans`, `mz0`, `mz1`, `nmz`, `nmob`, `steps`, `sum`, `mob`, `data` (`nmob` rows of `nmz` float32, little-endian, base64). The intensity of a cell is the sum of its points over the scans. `sum` is the sum of the spectra in the m/z range.
- `mobilogram/1`: `unit`, `level`, `rt0`, `rt1`, `scans`, `mz`, `tol`, `apex` (`mob`, `y`, or null), `mob`, `y`.
- CSV (`--format csv`): the cells that are not empty (m/z at the centre of the cell), or every step of a mobilogram.
- Errors: `err.mobility.none` (no scan of the window has a mobility), `err.dad.msNoLevel`, `err.request.badValue` with `name`.

## Sources
- An mzML with a mobility array, or with one mobility per scan, is read from the file by offset (`Scansioni::mobility_points`). The points are those before the sum of equal m/z.
- A timsTOF `.d` folder gives its frame to the app and the CLI (`bruker.md`). The site converts the folder to mzML first and reads that.

## Interface
`mzlab/web/ims-map.js`, loaded by the action `imob` of a spectrum panel (MS1). A file without mobility keeps the button, grey with the reason (`NEEDS.ims`). The box covers the plot of the panel: the map for the time window and the m/z zoom of the spectrum, the mobilogram beside it on the same axis. A click on the map or a typed m/z gives the mobilogram of that ion. An empty field gives the sum of the map. The box follows the spectrum (`sync` from `picchi.js`). The colours are those of the RT map (`mapPal`), square root scale, full at the 99.5th percentile.

## Tests
- `cargo test -p mzlab-core --test mobility_mzml`, `--lib mobility`; `cargo test -p mzlab-cli --lib mobility`.
- App = `.wasm`: `crates/mzlab-desktop/tests/parity_mobility.rs` (`tests/test_parita_rotte_app.py`).
- Site = CLI, and the box: `tests_e2e/e2e_mobility_map.py`.
