# Ion image of an imaging run (`api/ionimage`)
Engine: `crates/mzlab-core/src/ion_image.rs` (`Routes::ion_image_route`, JSON, CSV). It needs only the index (a run of transitions: see below). The same function runs in the site (`ion_image` of the lazy `.wasm` `raw`), in the app (`rawinfo::handle`) and in `mzlab-cli trace image` (`image_cmd.rs`).

## PNG export

Use `mzlab-cli trace image FILE --format png --out map.png` or MCP `trace_image` with the file in `args` and `{"format":"png","out":"map.png"}` in `flags`. Both write the same PNG and return its format and byte count as JSON. The image uses the default viridis scale of the viewer, with the first row at the top. Missing pixels are transparent. A measured zero has the lowest colour. The physical step of each axis sets the aspect ratio in millimetres. Use the JSON or CSV output for quantitative work.

## Where a scan lies
- A reader says the place of a scan with two parameters of `SpectrumExtra::params` (`scantable::place`). `PIXEL` holds the pixel numbers, under the names the open formats give to IMS:1000050 and IMS:1000051. `STAGE` holds the place of the stage in mm.
- imzML: the `position x` and `position y` of the spectrum. Bruker flexImaging: the name of the spot, `R00X012Y034`. timsTOF: `XIndexPos` and `YIndexPos` of `MaldiFrameInfo` (`bruker/per_frame.rs`), not for `MaldiApplicationType` `SingleSpectra`. Waters: `Aim X Position` and `Aim Y Position` of the `.STS`, not for the lock mass.
- The parameters are written in the mzML that mzLab makes, so a converted file keeps its image.
- `scantable/pixels.rs` puts the places in the member `pixels` of `run` in the index: `{"unit":"px"|"mm","xy":float32 pairs in base64}`, NaN for a scan without a place. Only a file with places has the member. The index of any other file keeps its bytes.
- An item of such a file has `pixels: true` (`items/1`).

## Request
- `mz` with `tol` (Da) or `ppm` (20). Without `mz` the image is the total ion current.
- `level`: default the lowest level whose scans have a place. `precursor`: the product-ion scans within 0.01 of it. `norm=tic` divides each scan by its total ion current.

## A run of transitions (MRM of a DESI source)
- Such a run has no scans. Its traces give the places: `Aim X Position function=N` and `Aim Y Position function=N` of the Waters reader, one point for each point of the transitions of function N. They are in the mzML that mzLab writes too.
- `api/ionimage?tr=ID` takes the `id` of `api/mrm`; `tr=all` sums the transitions of the function; `norm=tic` divides by that sum. In the CLI `--id srm:Q1>Q3`, or no option for the sum.
- `ion_image/traces.rs`: `trace_places` reads the traces, `places_image` makes the answer. The app and the CLI run both (`trace_image`). On the site the engine reads a maker's file in place, so `Engine::trace_places` gives the points and `trace_image` of `raw` draws them.
- A point that a transition does not have is a hole, not 0. `level`, `mz` and `tol` are null, `transition` says what the image is of, `rt` is the time of each pixel. The item has `pixels: true` as well.

## Raster
- Pixel numbers: the step is the greatest common divisor of the distances, because some files number every second pixel.
- Stage: the step is the median move from scan to scan along the axis. A place goes to the nearest cell.
- Several scans of one pixel (regions that overlap, repeated passes) give their mean. The longest side has at most 2500 cells.
- `ion-image/1`: `docs/schemi/ion-image-1.json`. `data` is NaN where nothing was acquired, which is not the same as 0. `scan` is the first scan of the pixel.
- Errors: `err.image.none` (the file says no place), `err.dad.msNoLevel`, `err.request.badValue`.

## Interface
`mzlab/web/ion-image.js`, loaded by the action `ionimg` of a chromatogram or an XIC. Without an imaging file the button is grey with the reason (`NEEDS.pixels`). An MRM panel has the button too: there the list of the transitions takes the place of the m/z, and a click moves the cursor to the time of the pixel, because the run has no spectra.

`imageSync` (`spettro.js`) keeps the box on its panel. It also opens the box once in place of the empty chart of a file without times.

The image shows the file selected in the list, or the first imaging file. Both axes have one scale. The colours are those of the RT map (`mapPal`), linear, full at the 99.5th percentile. A click or an arrow key shows the spectrum of the pixel.

## Checks
- Against pyimzML on two public images (504 and 1581 spectra): total ion current and two ions, with and without `norm=tic`. The largest relative difference is 1.1e-7, the rounding of a 32-bit number.
- timsTOF: two public MALDI images in the library (MassIVE MSV000088438, without and with ion mobility). Every pixel is at its place of `MaldiFrameInfo`, and its total is the one of `Frames` (`docs/agenti/bruker.md`), also when it is the sum of the peaks of a window over the whole range.
- Transitions: against the table the maker's software exported for the public DESI run of the private library (Zenodo 10807654). Four transitions, 63,070 pixels: every value equal within the rounding of the table to whole counts.
- `cargo test -p mzlab-core --lib ion_image`, `cargo test -p mzlab-cli --lib image_cmd`, `mzlab-lettori` tests `bruker_pixels`, `bruker_flex_containers`, `waters_stage`.
- App = CLI: `crates/mzlab-desktop/tests/parity_ion_image.rs`. Site = CLI, and the box: `tests_e2e/e2e_ion_image.py`.

Not done: the mean spectrum of a region, several ions in one picture, the picture over a photo of the sample.
