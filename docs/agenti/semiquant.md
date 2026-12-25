# Semi-quantitative estimate (`quant semi`, step `quant.semi_estimate`)

Tier 2 of `docs/studies/SEMIQUANT_STUDY.md`: a rough concentration with an interval for every feature, anchored on standards the user measured. Never a calibrated value.

- Engine: `crates/mzlab-feat/src/flow_semi.rs` (`estimate`, `estimate_json`). One function for the CLI (`quant_semi_cmd.rs`, `flow_semi.rs`), the site (`flow_semi` of the `flowtab` module, `flow/lazy/flow-web-semi.js`) and the app. Tests: `flow_semi_tests.rs`, `quant_semi_cmd_tests.rs`, `test_flowtab_semi_wasm.py`.
- Inputs: the `.mzfeat` table (area of a row = mean of its measured files) and a CSV `id,conc` (`,`, `;` or tab; decimal comma with the last two; the row that is the standard, its concentration, > 0; at least 2 with a peak). Parameter `unit`: a label only.
- Model: `ln(area / conc)` of each standard against the retention time. A straight line from 5 standards on, the median below (warning `warn.flow.semi.few`). Estimate = `area / factor`. Interval: 90 % prediction interval with Student t (`conc_estimate_low/high`, `conc_estimate_factor` = high / estimate).
- Domain: `conc_estimate_domain` is `outside` when the retention time is out of the range of the standards. The estimate is still written.
- Columns: `conc_estimate`, `conc_estimate_low`, `conc_estimate_high`, `conc_estimate_factor`, `conc_estimate_model` (`rt-line`, `median`, `standard`), `conc_estimate_domain`, `conc_estimate_unit`. Standard rows have no estimate.
- Check in the model text (`semiquant/1`): `leave_one_out` (n, median fold error, share of held-out standards inside their interval; each held out of the model of the estimates, so 5 standards are checked on lines of 4); null under 3 standards.
- Licences (step 0, 15 Dec 2026): no code or table of MS2Quant was copied (no licence on the repository). No table of other people's data is inside. Tier 1 (structure model) is open until a redistributable training set exists.
- Site (`SEMIQUANT-REPORT`, part 1): the panel «Feature table» of the 2D map has a short field `row, concentration` per standard and a unit; «Estimate» adds `quant.semi_estimate` to the plan Flow runs and shows the estimate with its interval, the standards marked, a note that it is not calibrated, and the CSV (`mappa-tabella-semi.js`; the same bytes as `mzlab-cli flow run`, test `e2e_mappa_semi.py`). The plan the panel downloads needs `standards.csv` beside the files.
- Next: the estimate in the TP card (a new slot of `feature-slots/1`).
