# FAIMS voltages (#4958, #7310)

A FAIMS run can switch between compensation voltages. The filter of each scan says which one (`cv=-45.00`).

- **Channels**: each voltage is a channel of its own (`idxscan::faims_cv`), in the page, the app and the CLI.
- **Features**: an ion passes at some of the voltages only, so its trace over all the survey scans is a saw. `Index::survey_of` gives the surveys of one cycle as one: the mean of their times, the sum of their intensities, the first scan as number (`mzlab-core/src/idxcycle.rs`). An area is the sum over the voltages.
- **A cycle ends** at a voltage it already has, at a scan with no voltage, at another polarity or at another kind of survey (the filter without its voltage differs). A file with one voltage or none is read as before, with the same bytes.
- **What belongs to one scan** reads `Index::own_of`, where each scan keeps its place: the purity of an MS2 and the ions in its window use the survey of its own voltage. `survey_places` gives the place of each scan in the joined surveys.
- **A spectrum of a joined survey** can hold an ion once per voltage: `merge_close` makes it one peak (5 ppm). A new reader of peaks one by one must do the same when `Section::joins()`.
- **ADAP** keeps one point per scan, the highest: there the trace is the highest voltage, not the sum.

Tests: `idxcycle_tests.rs`, `mzlab-feat/tests/faims_cycle.rs`.
