# Flow results: filters and download

`flow/lazy/flow-button-find.js` (`U.find`) is a bar above the table with text, m/z, RT, area, and MS2 and trend; it says how many rows of the tab are left and one click clears it. Which rows pass and the bytes of the CSV and of the workbook come from the engine (`flow-results/1`, `mzlab_feat::flow_results`, op `results` of the package module), the same as `mzlab-cli flow results`: one line per compound, the words of the run and `datafile:F:area|height|feature_state` as mzmine. The download takes the shown rows or all of them. Test: `e2e_flow_find.py`.

Labels: `flow.find.*` in `mzlab/web/lang/en/flow-files.js`. CLI: `mzlab-cli flow results` (`crates/mzlab-cli/src/flow_results_cmd.rs`).
