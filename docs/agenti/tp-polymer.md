# TP search that starts from a polymer (#9298)

A polymer parent is a set of chains (repeat unit, end groups, range of n), not one molecule. The reaction rules are applied to each oligomer and the products are looked for in the files.

- **Command**: `mzlab-cli flow auto FILES --tp '*CC(Cl)*' --tp-n 3-8 [--tp-ends 'H/OH;H/acid'] [--tp-loss HCl:1]`. `--tp-unit C2H3Cl` gives the unit as a formula. Same flags in `flow batch`. In the page: the third answer of «What to look for» (`flow-button-tp.js` `polymerFields`, test `tests_e2e/e2e_flow_polymer.py`).
- **Parent file**: `parent.json` has a `polymer` member (`name`, `smiles` or `unit`, `n`, `ends`, `loss`). `tp.generate` reads it in the native engine and in the browser module (`tp_generate`, same bytes: `tests/test_tp_polymer_wasm.py`).
- **Engine**: `crates/mzlab-feat/src/hypo/chains.rs`. The oligomers come from `flow_screen_suspects/polymer.rs` (`Row::entries_by`), so the chain labels are those of `screen.suspects`: `Polyx n=4 (H, OH) −HCl`. A product is `<chain label> > <rule>`.
- **Limits**: 5,000 products in all (`chains::MOST`), a share per chain, fewest steps first. `generations.chains` and `generations.chains_cut` say how many chains and how many products were cut. Errors: `err.tp.polymer`, `err.tp.polymerLimit`.
- **Filter**: each chain has its own M+2/M check from its own formula (`m2_source: chain_formula`), so a polymer with Cl keeps its isotope pattern after HCl loss. Formula only: the rules that need groups do not apply.
- **Same formula, several chains**: one hypothesis keeps the first label and lists the others in `alternatives`.
- **Plan**: `tp.generate`, `tp.suspects`, `features.union`, `quant.targets`, `tp.chains`. No `tp.link`, `tp.filter`, network or kinetics, so no decay curve and no row of the parent is needed. High resolution only. Low resolution gets status `no_parent`; MRM is "not acquired".
- **Reading the result**: `tpm.csv` / `tpm.json` (`tp.chains@1`, `mzlab_feat::tp_chains`, `tp-chains/1`): one row per chain name and product with `n`, ends, loss, reaction, state and area per file. A `hit` needs S/N `min_sn` (10) and `min_points` (7); a weaker detected peak is `weak`. Rows are joined to their targets through `union/1`.
- **Series**: per family (reaction, loss, ends), three or more hits whose RT only rises or only falls with `n`. Sorted simplest first; `own` counts members no earlier series has, so `own: 0` is the same signals read another way (a chain less one unit has the formula of a product of the chain).
- **Tests**: `crates/mzlab-feat/tests/hypo_chains.rs`, `crates/mzlab-cli/src/flow_auto_polymer_tests.rs`, `tests/test_tp_polymer.py` (invented files).
