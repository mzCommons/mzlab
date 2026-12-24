# The changed sites of a run against the reactivity of its parent

A transformation-product paper asks whether the positions the products changed are the reactive ones. mzLab held the two halves apart: `tp.position` says which classes of sites of the parent the MS2 of a product is compatible with (`sites/1`), and the Reactivity tab of Drawing gives the condensed Fukui functions of a structure (`reatt/1`, `docs/agenti/reactivity.md`). `fukui-sites/1` joins them into one table. Code: `crates/mzlab-feat/src/interp/fukui_sites.rs`, command `crates/mzlab-cli/src/mol_fukui_sites_cmd.rs`.

## What it is
`mzlab-cli mol fukui-sites SITES.json --reactivity REATT.json [--out PATH] [--json]`. The default output is the table, one line per class of a row:

`row_id,transform,confidence,class_kind,status,atoms,f_minus_mean_pred,rank_pred,ranks,caveat,method`

A change is written `+O`, so every text cell goes through the spreadsheet-formula guard (`mzlab_core::csv_safe`): the cell is `'+O` in the file and `strip_guard` takes the `'` off again on read.

`--json` gives `fukui-sites/1` (`docs/schemi/fukui-sites-1.json`) with the f(-) of every atom of every class. The inputs are the two outputs of one run: `sites/1` from the step `tp.position` and `reatt/1` from the step `structure.reactivity` on the same parent, so the atom numbers are the same heavy-atom indices in both.

## What it decides: nothing
Every number is a prediction. The object is `kind: prediction` and every column carries the suffix `_pred`. The classes, their order and their `status` are copied from `sites/1` unchanged, no row is dropped for its reactivity and no level is touched (the sublevel stays the one `tp.position` gave). The chemist reads the rank beside the status; the program never turns a rank into evidence.

- `f_minus_mean_pred` is the mean f(-) of the heavy atoms of the class.
- `rank_pred` ranks the classes of that row by that mean, 1 = the most reactive. The ranks are dense and two classes within 0.005 share a rank (`prior::TIE`); `ranks` says how many ranks that row has, so a single class is always `1` of `1`.
- `method` is the method of the `reatt/1` with its solvent, as `prior` writes it in `posiz/1`.

## Which changes have a prediction
f(-) answers an electrophilic attack, so only the changes made by one: hydroxylation (`aromatic_oh`, `aliphatic_oh`), N-oxide and S-oxide. A halogenation (`aromatic_cl`, `aromatic_br`) takes the same index with `caveat` set: the rule is not checked against experiments here. Any other change (a dealkylation, a loss) has no prediction and its row is left out of the table: the table says what the reactivity can be compared with, not what the run found.

The same rule, with the same classes, decides the `prior` of `posiz/1` (`crates/mzlab-feat/src/chem/positions/prior.rs`), and both read the `reatt/1` through `reatt_values`.

## Parity
`tests/dati/fukui_sites.json` (the object and the table, from the synthetic `fukui_sites_input.json` and `fukui_sites_reatt.json` on a textbook molecule): CLI `crates/mzlab-cli/src/mol_fukui_sites_cmd_tests.rs`, app `crates/mzlab-desktop/tests/fukui_sites.rs` (route `feat/interp/fukui_sites`, `csv: true` for the table), site `tests/test_fukui_sites_wasm.py` (`fukui_sites` of the `interp` `.wasm`). Core: `crates/mzlab-feat/src/interp/fukui_sites_tests.rs`.

## Limits
One quantity (f(-)) and one geometry: the `reatt/1` the run computed, conformer and solvent included. A class whose atoms are not all in the record is refused (`error.fukuisites.sites`, reason `atom`) instead of being half filled. The page has no button yet: the table comes from the command and from the app route.
