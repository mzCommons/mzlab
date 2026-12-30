# Area of a feature row

How `features.detect` measures the area of a row, and `features.gapfill` the one of a filled cell. Measurements of `area_from`: `mzfeat-tests.md`.

- **Area of a row, `area_from` of `features.detect`**: `channel` (default of the unit profile) = Σy·dt of the points of the 4 ppm channel segment that found the row (`trace.rs`, dt = median interval); `window` (`QParams::area_window`) = Σy·dt of the `quality.rs` trace between `scan_lo` and `scan_hi` (formula of the `resolve.rs` pieces).
- `area_from` = `xic` (default at HR, `Recipe::default()`; `QParams::area_xic`) = trapezoid of the same trace on the true RTs of the scans (`quality::trapezoid`), like the chromatogram XIC. In the `Debug` only if on; valid for every algorithm; measurements in `mzfeat-tests.md`.
- **`area_base`** (`peak_base.rs`, `QParams::area_foot`, `FillParams::foot`): `foot` (default from `features.detect@3`) = signed trapezoid of the quality trace above the background, whatever `area_from` says, the same for detected rows, pieces and filled cells.
- The background of a side = median of the 10 scans beyond the limit, never above the mean of 5 points at the limit; from the apex outwards the limit is where the mean of 5 scans comes within half the noise of the line; at most 4 rounds. A side where the file ends, or where the signal rises again (by more than 5% of the height and 3 times the noise: a neighbour), or where it is still above 40% of the height over the lowest signal around (`CUT`: a valley whose rise the noise hides; the peak must stand out of the noise over it), takes the background of the other;
  with a neighbour on both sides it is the lowest mean of 5 scans in the trace. The row keeps its edges.
- `area_base` = `zero`: down to zero, with the area of `area_from`; plans saved at version 1 or 2 keep it (`flow/migrate.rs`).
- `area_from` acts only with `area_base=zero`; `cells` of `batch/1` then names it, and says `xic` with `foot`.
- At high resolution a family takes the name of its ion with the largest total area (`famalign.rs`, `reference`), so another area rule can change the ion of a row.
- At unit resolution the areas of one peak cut in two rows trade between them once the background is out: `shared_out` of `lrscreen_dedup.rs` lets such rows merge although r <= -0.5.
- The constants of the unit profile (`Recipe::for_index_in`: the Dig, `tp.link`) need `min_sigma` (`LR_DIG_MIN_SIGMA`) with `foot`: without that gate the noise rows seem to grow and match by chance (#7700).
- **Broad rows** (`gapfill/flat.rs`, #9380): the top of a tail or a hump of minutes stands at a different time in each file, so one signal can be several rows. A cell that `own.rs` leaves empty takes the signal in the minutes of its row when the data are at high resolution, the row is at least 0.5 min wide (median of its files) and the signal there is flat (median at least half of its highest point).
  The cell is `CELL_FILLED`, so a blank with the same signal no longer reads "absent". Two pieces of one signal can then show the same area in one file: each row says what is in its minutes. Rows, detected cells, narrow rows and unit resolution do not change.
