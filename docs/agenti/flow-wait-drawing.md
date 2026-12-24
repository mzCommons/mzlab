# The drawing of a Flow run that goes on

The bar and the cards of the wait are in `flow-live.md` ("The page of Flow during a run").

Below the cards `flow-button-signals.js` (`U.signals`) draws what the detection found: one chromatogram (TIC) for each file, grey until its signals are known, then in the colour of the file with a dot on each of its strongest signals. When every
detection has ended the chromatograms go one over the other. The numbers are `signals/1` (`mzlab_feat::signals`, the largest areas in the order of their time): `F.batch.signals(group, files, most)` reads them from the `.mzfeatf` of each file, in the
site with `flow_signals` of the `hr` module, in the app with `flow/batch/signals`; the command is `mzlab-cli flow signals FILE.mzfeatf`. A file is asked for only when the count of the files read changes. A run without `features.detect` has no
drawing, above 16 files there are no separate rows, and with reduced motion nothing sweeps.

Tests: `check_drawing` of `tests_e2e/lib_flow_drawing.py`, `signals_tests.rs`, `flow_signals_cmd_tests.rs`, `parity_flow_batch.rs`.
