# Aquatic hazard step `annot.hazard`

- `annot.hazard@1` (`tiers`) is `mzlab_feat::flow_hazard::hazard_text`: one function for `flow run` (`hazard_job`) and the browser (`flow_hazard` of `attributio-all`, `flow-web-suspects.js`).
- Inputs: `annot` (`annot/1`) and the `snapshots` port, CSV files taken by name. Required: `compound_registry.csv`, `registry_members.csv`. Optional: `ecotox_curated.csv`, `ecotox_structures.csv`, `ecotox_values.csv`, `ecosar_endpoints.csv`.
- Parameter `campaign` limits the registry members to one campaign.
- A row with a `name` gets `hazard` (record of `tox/hazard.rs`; level 3 adds the candidate-structure caveat), a row without one `hazard: null`.
- The `hazard` block lists each snapshot read with its SHA-256, and the coverage counts.
- Errors `err.flow.hazard.missing|snapshot|annot`. Tests `flow_hazard_tests.rs`, `tests/test_hazard_wasm.py`.
