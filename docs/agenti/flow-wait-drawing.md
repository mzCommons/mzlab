# The page of Flow during a run

## The bar and the cards

`flow-button-wait.js` (`U.wait`) shows one bar `#flow-running` (percentage, the step at work with the line of `F.nameOf`, Cancel) and the five cards as a list. The bar stands above the cards and moves to the other pages while the user is
there. `track` holds the numbers and has no DOM: the percentage is the share of the steps that ended and of the files already read, each step by the time it takes (`TIMES`) and each group by its files. It never goes back and stops at 99
until the results are drawn. The events of `F.batch.start` carry `frac`, the part of the files a running step has read (`flow-live.js`, `flow-batch-desktop.js`).

`TIMES` comes from DDA series of 11 files (app, 3 workers) and 13 files (browser): `quant.targets` 24, `tp.link` and `quant.kinetics` 12, `table.kinetic_class` 5, detection 3, the rest 2 or less; the searches in libraries (4) are not
measured yet. Of the steps at work the bar names one that already counts before one that may wait for its files.

A step without a count moves only the strip of its card; the light on the bar and the edge of the card (`flow-glint`, `flow-breathe`, app-phone.css) move all the time and never touch the number, and stand still with reduced motion. Export
is done after the other cards, also when the table is written before the searches end.

## The drawing

Below the cards `flow-button-signals.js` (`U.signals`) draws what the detection found: one chromatogram (TIC) for each file, grey until its signals are known, then in the colour of the file with a dot on each of its strongest signals. When every
detection has ended the chromatograms go one over the other. The numbers are `signals/1` (`mzlab_feat::signals`, the largest areas in the order of their time): `F.batch.signals(group, files, most)` reads them from the `.mzfeatf` of each file, in the
site with `flow_signals` of the `hr` module, in the app with `flow/batch/signals`; the command is `mzlab-cli flow signals FILE.mzfeatf`. A file is asked for only when the count of the files read changes. A run without `features.detect` has no
drawing, above 16 files there are no separate rows, and with reduced motion nothing sweeps.

Tests: `tests/test_flow_wait.py`, `check_run` of `tests_e2e/e2e_flow_button.py`, `check_activity` and `check_drawing` of `tests_e2e/lib_flow_drawing.py`, `signals_tests.rs`, `flow_signals_cmd_tests.rs`, `parity_flow_batch.rs`.
