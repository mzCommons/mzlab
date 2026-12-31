# Grouped ions of a product (TP-GROUPED-IONS, #10226)

The table "per family" joins an ion, its isotopologues, adducts and in-source fragments in one row; the row holds the cells of its reference ion only. `tp/2` key `ions` and the `ions` of each `rete/1` node list them for the parent and for every accepted product with more than one ion, so the page of a product can say what was joined and which ion stands for it.

- Code: `crates/mzlab-feat/src/grouped_ions.rs` (`TpBlock::add_grouped_ions`), called by `evidence_sources_to` after the rows of the families are added (`run_evid.rs`). Writing and reading of the key: the same file (called from `tp/meta.rs`). Nodes: `network/layout.rs`, `network/json.rs`. Page: `flow/lazy/flow-button-compound.js` (closed part "Grouped ions"), fed by `proposal.ions` of `flow-button-rows.js`.
- The ion that stands for the row (`main`) is the reference ion; a parent that is a member of its row is represented by the ion at `parent_mz`.
- Area: the reference ion has the largest area of the row over the files. The other ions are looked up in the table of the same files "per ion" (m/z within 3 ppm, RT within 0.05 min, the nearest in RT), the largest area over the files; without that table (a table that is per ion already, an MRM series) only the reference ion has an area. Areas of different ions are never added.
- Adduct name: for an ion of role adduct, the m/z step to the reference ion is tried against the singly charged adducts of the polarity (5 ppm); the name is written on that ion and on the reference ion. No match, no name.
- No score, status, row or order depends on the list: the key is output only. Old files without it open as before.
- A table "per ion" has no members: its adducts are separate rows. `tp::score` joins the rows of one compound seen under several adducts (#10103) and records (joined row, row it joined) in `TpBlock::joined`; `add_grouped_ions` turns each into an ion of the kept row, with the adduct it was read as and the area of its own row. `joined` is read once and never stored.
- Not covered: the unit-resolution search (`tp.dig_lr`) has one ion per row and no list.
