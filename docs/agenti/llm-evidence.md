# The evidence of a row and the shortlist (`row_evidence`, `row_shortlist`)
Code: `crates/mzlab-feat/src/row_evidence.rs` (the join), `row_evidence/read.rs` (library matches and formulas), `row_evidence/shortlist.rs`; `row_evidence_json` in `crates/mzlab-ops/src/run/table/products.rs`; page `flow/lazy/flow-llm-evidence.js` (`F.llmEvidence`). Schema `docs/schemi/row-evidence-1.json`. General guide: `llm.md`.

- The join reads `tptab/1`, `candidates/1` and `formulas/1` by the id of the row. It makes no score, name, structure or site. The structural evidence of the products (`tp-evidence/1`, issue 8984) is another document.
- One record per row, under 1.5 KB. A source without the row is `null`. A measured zero stays 0. `sources` tells a source that was not given from one that has nothing.
- `link`: `NAME#/hits/3` is a JSON pointer in the document given under that name (the file for the command line, the step id on the page); `tptab/1#id=7` is a row of `table products`.
- `agreement` compares the neutral formula of the change (`interp/1`) with the one of the best library match. For the parent it compares with its ion, one H apart at most. An analogue (another precursor mass) is `not_comparable`.
- An `insilico` hit is a prediction of the table itself, so it is no library match.

## Shortlist
- Rows considered without ids: products, rows formed and not explained, the parent, controls and fragments that a rule or an MS2 ties to the parent, and each row with a library match.
- Reasons, the first that applies: `in_source`, `blank`, `dark`, `t0`, `no_evidence`, `formula_far` (under half of the heavy atoms shared with the parent, and no hypothesis), `same_ion`. The limits are in the answer.
- `same_ion` keeps the parent, then the surest kinship, a library match, the largest area. Rows the library names apart both stay.
- `keep` puts rows back. Nothing is written in the table or in the results.

## On the page
- The documents come from the steps `table.match`, `formula.ms1` and `formula.ms2` of the plan: the file this browser kept (`mzlab/flow/<id>.json`), else the item in the Results. A file older than the table is from another run, and it is left out.
- The card draws the engine's answer. "Put back" and "Leave out" ask the engine again. The choice lasts for the session of the table, and the next `row_shortlist` of the assistant respects it.
- Both tools need the consent for the rows.

Proof: `row_evidence_tests.rs`, `table_evidence_cmd_tests.rs`, `tests/test_feat_table_wasm.py`, `crates/mzlab-desktop/tests/feat.rs`, `tests/test_llm_tool_handlers.py`, `tests_e2e/e2e_llm_libraries.py`.
