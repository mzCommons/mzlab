# The page of Flow during a run

## The bar and the cards

`flow-button-wait.js` (`U.wait`) shows one bar `#flow-running` (percentage, the step at work with the line of `F.nameOf`, Cancel) and the five cards as a list. The bar stands above the cards and moves to the other pages while the user is
there. `track` holds the numbers and has no DOM: the percentage is the share of the steps that ended and of the files already read, each step by the time it takes (`TIMES`) and each group by its files. It never goes back and stops at 99
until the results are drawn. The events of `F.batch.start` carry `frac`, the part of the files a running step has read (`flow-live.js`, `flow-batch-desktop.js`).

`TIMES` comes from DDA series of 11 files (app, 3 workers) and 13 files (browser): `quant.targets` 14, `tp.link` 12, `quant.kinetics` 6, `table.kinetic_class` and detection 3, the rest 2 or less; the searches in libraries (4) are not
measured yet. Of the steps at work the bar names one that already counts before one that may wait for its files.

A step without a count moves only the strip of its card; the light on the bar and the edge of the card (`flow-glint`, `flow-breathe`, app-phone.css) move all the time and never touch the number, and stand still with reduced motion. Export
is done after the other cards, also when the table is written before the searches end.

## The drawing

Below the cards `flow-button-signals.js` (`U.signals`) holds what is known and `flow-button-map.js` (`U.map`) draws it on one canvas, in three stages of real run data:

1. During detection, one chromatogram (TIC) for each file, grey until its signals are known, then in the colour of the file with a dot on each of its strongest signals. The numbers are `signals/1` (`mzlab_feat::signals`):
   `F.batch.signals(group, files, most)` reads them from the `.mzfeatf` of each file (site: `flow_signals` of the `hr` module; app: `flow/batch/signals`; command `mzlab-cli flow signals FILE.mzfeatf`).
2. With the aligned table (stage `groups`), the dots move up into a retention time by m/z map and the chromatograms stay at the bottom.
3. With the possible products, thin lines of the interface blue go from the parent to the largest ones and fade; a wide canvas also shows the area by sample of the parent and of the last product. At high resolution the
   products come with `tp.link` (stage `products`); at unit resolution only with `tp.dig_lr` near the end (stage `dig`, its `tpd.json`). Labels are masses only.

The stages come through `onStage`: the site reads them in `flow-web-batch.js`, the app reads the files that the run writes in `<group>/run/` (`flow-batch-desktop.js`). The time correction of the alignment is not read, so it is not drawn.
A run without `features.detect` has no drawing, above 16 files there are no separate rows, and with reduced motion each stage is drawn at once, without movement.

Tests: `tests/test_flow_wait.py`, `check_run` of `tests_e2e/e2e_flow_button.py`, `check_activity` and `check_drawing` of `tests_e2e/lib_flow_drawing.py`, `signals_tests.rs`, `flow_signals_cmd_tests.rs`, `parity_flow_batch.rs`.
