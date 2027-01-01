# Ion mobility: map, mobilogram and band (`api/mobility`)
Engine: `crates/mzlab-core/src/mobility_map.rs` (route, JSON, CSV), `mobility_band.rs` (one band of the ramp) and `mobility_axis.rs` (the mobility axis). The same `route` runs in the site (manifest key `mobility` of the lazy `.wasm` `raw`, `crates/mzlab-raw-wasm/src/mobility.rs`, loaded by `mzlab/web/rust-mobility.js`), in the app (op `mobility` of `rpc.rs`) and in `mzlab-cli trace mobility` (`mobility_cmd.rs`).

## Request
- `level` (1), `rt0`, `rt1` in minutes (default the whole run). A window between two scans takes the nearest scan. The polarity shown filters the scans.
- With `mz`: the mobilogram of that ion. Half window `tol` in Da, else `ppm` (20).
- With `mz` and `z` (the charge, its sign does not matter) the apex has its CCS. `gas` is `N2` (default), `He`, `Ar`, `CO2` or a mass in Da, `temp` a temperature in K (305). The charge is never guessed: without `z` there is no CCS.
- Without `mz`: the map. `mz0`, `mz1` (default the m/z range of the level), `nmz` columns (600, at most 2000), `nmob` rows (300, at most 1000).
- With `of=trace`: the chromatogram of the ion `mz` (every ion without it) from the points with `mob0` <= mobility <= `mob1`. With `of=spectrum`: the spectrum of the same band, in `mz0`..`mz1`. An end that is not given is open. In the CLI `--band A,B`, with `--mz` the trace, without it the spectrum.

## Axis
- One row per step of the ramp: equal mobilities of the scans are one row. Rows closer than half a step are one row, so a drift of the calibration between frames does not split them.
- A map with more steps than `nmob` groups an equal number of steps per row (`steps`). `mob` holds the mobility of each row. The rows are not evenly spaced in 1/K0: place a value between rows with `mob`, never with the two ends alone.
- One axis has one unit: `k0` (1/K0, V s/cm2) or `ms` (drift time). Scans of another unit are left out.

## Answer
- `mobility-map/1`: `unit`, `level`, `rt0`, `rt1`, `scans`, `mz0`, `mz1`, `nmz`, `nmob`, `steps`, `sum`, `mob`, `data` (`nmob` rows of `nmz` float32, little-endian, base64). The intensity of a cell is the sum of its points over the scans. `sum` is the sum of the spectra in the m/z range.
- `mobilogram/1`: `unit`, `level`, `rt0`, `rt1`, `scans`, `mz`, `tol`, with `z` also `z`, and `gas`, `temp` or `calibration`; `apex` (`mob`, `y`, `width`, `ccs`, or null), `mob`, `y`. The apex is the highest step, not a fit. `width` is the full width at half height, null when the signal does not go under the half on both sides. A drift time in ms has a `ccs` only when the run carries its calibration.
- `mobility-trace/1`: the head, `mz` and `tol` of the ion, `mob0`, `mob1` (null = open), `rt`, `y`: one value for each scan with a mobility. The bands of a ramp add up to the trace without a band, and that to the sums of the spectra.
- `mobility-spectrum/1`: the head, `mob0`, `mob1`, `mz`, `y`. Points within 2 ppm of the first of a group are added at their weighted mean m/z: the temperature moves the masses of a frame by less, and two bins of the detector are farther apart. A peak keeps one point per bin, as the spectrum shown.
- CSV (`--format csv`): the cells that are not empty (m/z at the centre of the cell), every step of a mobilogram, or the points of a band.
- Errors: `err.mobility.none` (no scan of the window has a mobility), `err.dad.msNoLevel`, `err.request.badValue` with `name`.

## CCS
`crates/mzlab-core/src/ccs.rs`, the Mason-Schamp equation: `CCS = 3/16 (2 pi / (mu k T))^(1/2) z e / (N0 K0)`, `mu` the reduced mass of the ion (`mz` times `z`) and the gas, `N0` the number density at 273.15 K and 101325 Pa. `mzlab-cli ion ccs` (`ccs/1`) computes the CCS from 1/K0 or 1/K0 from the CCS without a file. In the site and the app the charge field of the box asks for it.

A drift time has a CCS when the run carries its calibration (`ccs::Curve`): `CCS = coefficient (t + t0)^exponent z / sqrt(mu)`, `t` in ms, `mu` in Da with nitrogen. A Waters folder with `mob_cal.csv` does (`waters.md`), and an Agilent 6560 folder with a single-field calibration in `OverrideImsCal.xml` (`agilent-ims.md`).
- The curve goes with the points: `Frame::curve`, `SpectrumPoints::curve`, and 24 bytes after the block of `mobility_frames::pack`. `encode_extra` and the mzML do not carry it, so an mzML converted from the folder has drift times and no CCS.
- `mobilogram/1` then has `calibration` in place of `gas` and `temp`. `mobility-rows/1` has `calibration`, `row-mobility/1` has `calibrations` by file: each file uses its own, and `gas` and `temp` have no part in those rows.
- The mass is that of the ion, `mz` times `z`. ProteoWizard passes the m/z to the Waters library as if it were the mass, so its CCS of an ion with more than one charge is another number.
- A time below `-t0` has no CCS. A time outside the standards has one, extrapolated as the Waters library does.

## Rows of a feature table (`row-mobility/1`)
- With `ions` (a JSON list of `[id, mz, rt0, rt1, z]`, `z` 0 = not known) `api/mobility` answers `mobility-rows/1`: `[id, mobility, width, ccs]` for each ion with a signal, as its mobilogram gives them (`mobility_rows.rs`). A scan is read once and dropped when no later window needs it.
- The table's side is `crates/mzlab-feat/src/row_mobility.rs` (`.wasm` `table` `table_mobility`, `feat/table` `mobility`, `mzlab-cli table mobility`). `ask` gives the ions of each file: a row is read in the file where its area is largest (a detected peak before a filled one), over its peak there. `join` makes the document from the answers.
- The charge is that of the table. `z` is the charge the user gives for the rows that have none, and the document repeats it. A row without a charge has a mobility, no CCS and `why: charge`; a drift time without a calibration has `why: unit`.
- The document lives beside the table, never in the `.mzfeat`. It is the `mobility` key of a view spec: the CSV full and the sheet get `mobility_k0` (or `mobility_ms`), `mobility_width`, `ccs`, before `tags`. A view without it keeps its bytes and its digest.
- An ion of the request can have a band after its charge, `lo, hi` (null = open): only the points with lo <= mobility < hi are read. With `area=1` a row of the answer goes on with the area, the height and the time of the apex of its chromatogram in the window. With `tops=1` it ends with the list of the ends between the separate tops (`mobility_tops.rs`), empty for one top.
- Page: `TP_Mine/js/37_feature_mobility.js` (`PIPEMOB`), button "Mobility and CCS" of the Feature table. It reads the files open in Data that have a mobility, found by name, 300 ions at a time. The document stays for the session of the view only.

## Isomers: one row for each top
`mzlab-cli table mobility --isomers NEW.mzfeat`, and the button "Split isomers" of the Feature table. Engine: `crates/mzlab-feat/src/row_split.rs`, reached through the same route as the rows (ops `parts` and `split` of `row_mobility::route`).
- A top is separate when the smoothed mobilogram (Gaussian, sigma 0.3 % of the mobility) goes down to `valley` (0.3) of the lower of two tops or less, and the top is at least `top` (0.1) of the highest. It must be seen in three scans and in enough points (their weighted number is 8 or more), so the noise of a weak ion is not split. The end between two bands is the lowest step.
- First reading: each row in the file where it is largest, with `tops=1`. Second reading: only the rows with more than one top, in every file with a peak, the whole ion and its bands. Only the frames under those peaks are read.
- The area of a cell is shared by the areas of the bands, so the new rows add up to the old one. The height and the S/N follow the height of the band. The RT moves by the distance between the apex of the band and that of the whole ion. A file without a point in a band has no peak there (`absent`).
- A row stays whole when a file with its peak was not given or has no signal (`whole` in the document). Such a share is never guessed.
- The new table has two more columns, `mob_lo` and `mob_hi` (NaN = open): the band of each row. A table that was not split has none, and its bytes do not change. A row with a band is read in its band by "Mobility and CCS" and is not split again.
- The new table keeps the recipe, the files, the members, the summaries and the isotope marks of the row. The block `tp/2`, the kinetic classes and the graph of the proofs are not copied: they name old rows. Split first, then run those steps.
- The chromatogram drawn for a row is still that of the whole ion. The map of the spectrum shows one band of it.
- With no row to split the new table is the old one, byte for byte.

## Sources
- An mzML with a mobility array, or with one mobility per scan, is read from the file by offset (`Scansioni::mobility_points`). The points are those before the sum of equal m/z.
- An mzPeak, mzMLb, numpress or gz mzML gives its frames through its reader (`SpectrumExtra::frame`), in the site too. The array says the unit: `k0`, `ms` or none.
- The site reads an mzPeak, an mzMLb, a `.uimf`, a `.mbi`, an Agilent ion-mobility `.d`, a Waters ion-mobility `.raw` and a timsTOF `.d` in place too: the readers module gives a scan with the mobility of its points as one block of bytes (`mobility_frames::pack`, the form of the transport, export `frame`) and the module `mobility` reads it back (`Frames`). No mzML is written for it: that of a 240 MB folder takes 1 GB of the browser's storage.
- A timsTOF `.d` folder gives its frame to the app and the CLI (`bruker.md`). A run where only the MS1 scans have it is told by the first scan with points (`source::point_mobility`).

## Interface
`mzlab/web/ims-map.js`, loaded by the action `imob` of a spectrum panel (MS1). A file without mobility keeps the button, grey with the reason (`NEEDS.ims`). The box covers the plot of the panel: the map for the time window and the m/z zoom of the spectrum, the mobilogram beside it on the same axis.

A click on the map or a typed m/z gives the mobilogram of that ion. An empty field gives the sum of the map. With a charge the status line has the CCS of the apex, the gas and the temperature. A drag on the map or the two fields choose a band (`ims-band.js`). A second plot under the map (beside it when the box is lower than 420 px) then shows the spectrum of the band on the m/z axis of the map, or with an ion its chromatogram in the band, half a minute on each side of the window: the whole run would read every frame.

The box follows the spectrum (`sync` from `picchi.js`). The colours are those of the RT map (`mapPal`), square root scale, full at the 99.5th percentile.

## Tests
- `cargo test -p mzlab-core --test mobility_mzml`, `--lib mobility`; `cargo test -p mzlab-cli --lib mobility`.
- App = `.wasm`: `crates/mzlab-desktop/tests/parity_mobility.rs` (`tests/test_parita_rotte_app.py`).
- Site = CLI, and the box: `tests_e2e/e2e_mobility_map.py`.
- Isomers: `crates/mzlab-feat/tests/row_split.rs`, `cargo test -p mzlab-core --lib mobility_map::tops`.
- Rows: `crates/mzlab-feat/tests/row_mobility.rs`, `table_mobility_cmd_tests.rs`, `tests/test_feat_slots_wasm.py` (`.wasm` = engine), `feat_tags/mod.rs` (app = engine), `tests_e2e/e2e_tabui_mobility.py`.
