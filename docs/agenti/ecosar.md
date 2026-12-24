# ECOSAR by file exchange

mzLab runs nothing of ECOSAR, bundles none of its models and calls no network. The user runs ECOSAR on a list mzLab writes and hands the result file back; the predictions join a table as columns marked as predictions. Code: `crates/mzlab-feat/src/hypo/ecosar_io.rs` (list, result reader, `ecosar_text`), `ecosar_read.rs` (`ecosar/1`, the join), `crates/mzlab-cli/src/mol_ecosar_cmd.rs`.

## Steps
1. **Input list**: `mzlab-cli mol ecosar STRUCTURES.csv [--out in.csv] [--json]`. The table (CSV or TSV) has a SMILES column and an optional ID column (`id`, `name`, `feature`, `compound`, `tpid`, ...). Output `ID,SMILES`. A row with no ID is `s<line>`; rows left out are listed with their file line (`no_smiles`, `bad_smiles` = a comma, quote or line break in the SMILES, `duplicate_id`) in `skipped` and as `note:` lines on stderr. `--json` gives `ecosar-input/1`.
2. **Run ECOSAR** outside mzLab and export its result as CSV. The column layout is not checked against a real run: the reader is header driven (case and punctuation ignored) and takes `ID` (or `Name`, `CAS Number`, else `SMILES`), `Organism`, `End Point`, `Concentration (mg/L)`, optional `Duration` and `ECOSAR Class`. A file without those columns is refused (`error.ecosar.columns`).
3. **Predictions**: `mol ecosar --read result.csv` prints `ecosar/1`: per structure the lowest acute value (fish or daphnid LC50, green algae EC50) and the lowest chronic value (ChV of the three) with the endpoint that gave it (`acute_basis`), the provenance text, and every endpoint row read (`used` says whether it can give a column). Rows left out: `no_id`, `no_value` (`NES` and other non-numbers). Every value is a QSAR prediction (`kind: prediction`), never a measurement.
4. **Column of the table**: `--table T.csv [--id COL]` adds `ecosar_acute_mg_l_pred`, `ecosar_chronic_mg_l_pred`, `ecosar_provenance` to the rows matched on the ID (default: the first id-like column). The table is written back as comma-separated text; rows with no prediction stay empty; result IDs with no row are `unmatched` (and `note:` lines). A table that already has one of the three columns is refused (`error.ecosar.exists`).

## Choices logged in the output
The lowest value of the rows read is the column (stated in `*_basis` and in the provenance); other organisms (mysid, earthworm) stay in `endpoints` with `used: false`.

## Parity
`tests/dati/ecosar.json` (list, predictions, joined table; synthetic `ecosar_structures.csv`, `ecosar_output.csv`, `ecosar_table.csv`): CLI `crates/mzlab-cli/src/mol_ecosar_cmd_tests.rs`, app `crates/mzlab-desktop/tests/ecosar.rs` (`feat/grafo` kind `ecosar`), site `tests/test_ecosar_wasm.py` (`ecosar` of the `molkit` `.wasm`). Core: `crates/mzlab-feat/tests/ecosar_io.rs`.

## Page
The untargeted feature tables window (`TP_Mine/js/31_untarget_ecosar.js`, buttons in the export bar of `28_untarget_export.js`): «ECOSAR input» sends `id,smiles` of the features in scope (all, or only the filtered ones) with the SMILES of their best candidate; the ID is the feature key (`POS:12`), unique over both polarities; a row left out is named by its key.
«ECOSAR results...» joins the picked file to the export columns of the same features with `id: "key"` and shows the predictions (marked as QSAR predictions), `skipped` with the file line and `unmatched`; «Download table with predictions» saves the engine's `table`.
Site: `ecosar` of molkit; app: `feat/grafo` kind `ecosar`. Proof: `tests_e2e/e2e_untarget_ecosar.py` (synthetic `ecosar_output.csv` with the table's keys).

## Limits
A structure that no record names, and that the user has not run through ECOSAR, gets the floor of its aquatic toxicity from `mol baseline` instead (`baseline.md`): one published equation on its logP, no model of anyone else.
The predictions are not added as columns of the on-screen table: they are listed under the bar and saved in the joined file. The `annot.hazard` T4 route keeps reading `ecosar_endpoints.csv` of the Attributio snapshot; imported predictions do not feed it.

## Flow step `annot.hazard`
- `annot.hazard@1` (`tiers`) is `mzlab_feat::flow_hazard::hazard_text`: one function for `flow run` (`hazard_job`) and the browser (`flow_hazard` of `attributio-all`, `flow-web-suspects.js`).
- Inputs: `annot` (`annot/1`) and the `snapshots` port, CSV files taken by name. Required: `compound_registry.csv`, `registry_members.csv`. Optional: `ecotox_curated.csv`, `ecotox_structures.csv`, `ecotox_values.csv`, `ecosar_endpoints.csv`.
- Parameter `campaign` limits the registry members to one campaign.
- A row with a `name` gets `hazard` (record of `tox/hazard.rs`; level 3 adds the candidate-structure caveat), a row without one `hazard: null`.
- The `hazard` block lists each snapshot read with its SHA-256, and the coverage counts.
- Errors `err.flow.hazard.missing|snapshot|annot`. Tests `flow_hazard_tests.rs`, `tests/test_hazard_wasm.py`.
