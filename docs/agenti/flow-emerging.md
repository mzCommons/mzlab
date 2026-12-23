# Emerging signals: proposed tracks

`mzlab_feat::flow_reports::emerging_map` proposes the history the emerging-signals report reads (`settings.mappings`). The report itself (`emerging.rs`) still needs explicit mappings; this step builds them from one attrib/1 table.

## Entry points

- `mzlab-cli flow report --inputs request.json --map [--out tracks.json]`. The request is `{attrib, files, settings}`: the attrib/1 table, `inputs.files` of the readiness document that `flow report --inputs` gives for the same table (campaign, role, exclusion) and the settings.
- Desktop route `flow/reports` with `{"op":"map"}` and the request as body. Site: `flow_report_map(request)` in the `.wasm` `flowemerging`, loaded when the report is opened. It is a module of its own because `flowreports` is near its cap; the engine is about 14 KB, the rest is the JSON reader every module carries.

## Request and answer

- `settings.campaigns` lists the campaigns in time order. Optional: `mz_ppm` (5), `rt_min` (0.3), `blank_ratio` (1/3), `drift` (true or false, declared by the chemist after the quality report), `spectra` (row_uid to `spectrum_ref` and `spectrum`). The campaign of a file comes from the `campaign` column of the request, as in the other reports.
- Answer `emerging-map/1`: `shifts` (retention shift of each campaign against the first, the median over rows seen in both; under three rows the shift is 0), `tracks` (`track_id`, `rows`, `match`, `max_mz_ppm`, `max_rt_min`) and `mappings`, ready for `settings.mappings`.

## Rules

- Two rows are one track when they have the same polarity, m/z within `mz_ppm`, aligned retention time within `rt_min` and were never detected in the same campaign. Closeness alone proposes, nothing is merged in the table.
- `track_id` is `t:` and the smallest `row_uid` of the track, so the order of rows and files does not change it.
- When two rows that fit each other overlap in a campaign the track stays together with `match` `ambiguous` and every other row as an alternative. The report then calls the track unassessable.
- Evidence is only what was checked: `adduct` when all rows carry the same adduct label, `spectrum` when a spectrum was supplied. Isotope evidence and spectrum similarity between rows are not computed yet, so a track without an adduct label or a spectrum is `insufficient_evidence` in the report.
- `background` comes from the blank ratio of the row; `drift` only from `settings.drift`. Without it the report names `missing_controls`.
