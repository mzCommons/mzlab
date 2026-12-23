# Emerging signals: proposed tracks

`mzlab_feat::flow_reports::emerging_map` proposes the history the emerging-signals report reads (`settings.mappings`). The report itself (`emerging.rs`) still needs explicit mappings; this step builds them from one attrib/1 table.

## Entry points

- `mzlab-cli flow report --inputs request.json --map [--out tracks.json]`. The request is `{attrib, files, settings}`: the attrib/1 table, `inputs.files` of the readiness document that `flow report --inputs` gives for the same table (campaign, role, exclusion) and the settings.
- Desktop route `flow/reports` with `{"op":"map"}` and the request as body. Site: `flow_report_map(request)` in the `.wasm` `flowemerging`, loaded when the report is opened. It is a module of its own because `flowreports` is near its cap; the engine is about 14 KB, the rest is the JSON reader every module carries.

## Request and answer

- `settings.campaigns` lists the campaigns in time order. Optional: `mz_ppm` (5), `rt_min` (0.3), `blank_ratio` (1/3), `drift` (true or false, declared by the chemist after the quality report), `versions` (campaign to `method` and `sensitivity`, copied to each mapping; without them the report flags `missing_metadata`), `spectra` (row_uid to `spectrum_ref` and `spectrum`). The campaign of a file comes from the `campaign` column of the request, as in the other reports.
- Answer `emerging-map/1`: `shifts` (retention shift of each campaign against the first, the median over rows seen in both; under three rows the shift is 0), `tracks` (`track_id`, `rows`, `match`, `max_mz_ppm`, `max_rt_min`) and `mappings`, ready for `settings.mappings`.

## Rules

- Two rows are one track when they have the same polarity, m/z within `mz_ppm`, aligned retention time within `rt_min` and were never detected in the same campaign. Closeness alone proposes, nothing is merged in the table.
- `track_id` is `t:` and the smallest `row_uid` of the track, so the order of rows and files does not change it.
- When two rows that fit each other overlap in a campaign the track stays together with `match` `ambiguous` and every other row as an alternative. The report then calls the track unassessable.
- Evidence is only what was checked: `adduct` when all rows carry the same adduct label, `spectrum` when a spectrum was supplied. Spectra supplied for several rows of a track are compared (entropy similarity, `spectrum_similarity` default 0.7, `spectrum_mz_da` default 0.02): `spectrum` counts only when they agree, and the track says `spectrum_check` and `spectrum_similarity`. Isotope evidence between rows is not computed (attrib/1 carries no isotope pattern), so a track without an adduct label or a spectrum is `insufficient_evidence` in the report.
- Isotope patterns (#7481): `settings.isotopes[row_uid].peaks` is a list of `[m/z, intensity]` members of the row. Patterns of the rows of a track agree when they have the same number of members, the same spacing (`isotope_mz_da`, 0.01) and the same intensity of each member as a fraction of the first (`isotope_ratio`, 0.25 relative). The track says `isotope_check` (`agree`, `differ`, `single`, `none`); `isotope` evidence is added unless it is `differ`. A row with no pattern gives nothing; nothing is made up.
- `background` comes from the blank ratio of the row; `drift` only from `settings.drift`. Without it the report names `missing_controls`.

## The page

- The report inputs file of the Optional reports dialog carries `{"reports":{"emerging":{"campaigns":["a","b"],"drift":false,"versions":{"a":{"method":"m1","sensitivity":"s1"}}}}}`. `worker-flow-reports.js` runs the readiness, calls `flow_report_map` of the `flowemerging` module with the `inputs.files` of that answer, then runs the report again on the mappings (`sources.history` is `proposed:` and the SHA-256 of the mappings) and sends the proposal back with the result. Without the campaigns the report shows how to give them; with `mappings` in the inputs they are used as they are.
- `flow-button-reports.js` stores the proposal in the payload (`proposal`), so it is saved with `flow-reports.json`. `flow-report-emerging.js` draws three tables on the table of `flow-report-tables.js`: the tracks, what each campaign saw (rows that also fit, correspondence, aligned RT) and the list to acquire again with a CSV. Nothing is computed there.
- Tests: `tests_e2e/e2e_flow_report_emerging.py` draws `tests/data/flow_reports/emerging_result.json` with the tracks of `emerging_map.json`; `emerging_map_tests.rs` keeps the three files fresh (`MZLAB_UPDATE_FIXTURES=1` writes them). Checked once with the real worker and the real `flowtab`, `flowreports` and `flowemerging` modules: the proposal equals `emerging_map.json`.
