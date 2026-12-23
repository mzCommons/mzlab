# Cycles of surveys: FAIMS voltages and mass ranges (#4958, #7310, #7709, #7710)

A FAIMS run can switch between compensation voltages. The filter of each scan says which one (`cv=-45.00`).

- **Channels**: each voltage is a channel of its own (`idxscan::faims_cv`), in the page, the app and the CLI.
- **Features**: an ion passes at some of the voltages only, so its trace over all the survey scans is a saw. `Index::survey_of` gives the surveys of one cycle as one: the mean of their times, the sum of their intensities, the first scan as number (`mzlab-core/src/idxcycle.rs`). An area is the sum over the voltages.
- **A cycle ends** at a voltage it already has, at a scan with no voltage, at another polarity or at another kind of survey (the filter without its voltage differs). A file with one voltage or none is read as before, with the same bytes.
- **Mass ranges in turn** (two SIM scans with their own windows, a survey in two halves) are cycles too: an ion is in one of the ranges, so its trace is zero at every second scan. `by_range` reads the ranges from the filters: same kind, less than a quarter in common, and at least a third of the scans join (else the ranges are stretches of the run). In the small part that two ranges share, a point is the sum of both scans. A run that also takes full scans in turn keeps the rule of `scanturn`.
- **What belongs to one scan** reads `Index::own_of`, where each scan keeps its place: the purity of an MS2 and the ions in its window use the survey of its own voltage. `survey_places` gives the place of each scan in the joined surveys.
- **A spectrum of a joined survey** can hold an ion once per voltage: `merge_close` makes it one peak (5 ppm). A new reader of peaks one by one must do the same when `Section::joins()`.
- **Traces** (XIC, TIC, base peak, areas, `raw xic`, `raw ms2 xic`) follow the same cycles: `Index::trace_cycles` is the section, `trace_joins` the cycle of each scan. An XIC is read scan by scan and its points are joined after (`join_points`), so the index, the sweep and the scans read without an index give the same bits. A filter or a channel keeps one voltage, with a point for each of its scans. The answers list the voltages that were added (`voltages`, `mass_ranges`).
- **A click on an XIC** asks `/api/nearest_scan` with the ion (`mz`, `tol`): it gets the scan of that cycle where the ion is highest, not the nearest scan, where it may not pass.
- **ADAP** keeps one point per scan, the highest: there the trace is the highest voltage, not the sum.

Tests: `idxcycle_tests.rs`, `tests/faims_trace.rs`, `mzlab-feat/tests/faims_cycle.rs`.
