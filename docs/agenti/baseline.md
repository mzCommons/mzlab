# The floor of aquatic toxicity of a structure (`baseline/1`)

A product found today, with a candidate structure that no record names, used to get nothing: ECOSAR works by file exchange (`ecosar.md`) and `annot.hazard` reads curated snapshots. This route is what mzLab may state about such a structure on its own: the concentration below which it cannot be harmless, from its logP and one published equation. Nothing of anyone's model is bundled, nothing is downloaded. Code: `crates/mzlab-feat/src/hypo/baseline.rs` (feature `sub`), command `crates/mzlab-cli/src/mol_baseline_cmd.rs`.

## What the number is
`fish_96h_lc50_mg_l` is the fish 96-h LC50 that the non-polar narcosis equation gives for the Crippen logP of the structure:

- log LC50(mol/L) = -0.846 logKow - 1.390, times the molar mass for mg/L. Veith, G.D., Call, D.J., Brooke, L.T. (1983), *Structure-toxicity relationships for the fathead minnow,* Pimephales promelas: *narcotic industrial chemicals*, Can. J. Fish. Aquat. Sci. 40, 743-748 (n = 58, r² 0.92). The coefficients as published; the same equation is in the JRC review of narcosis models.
- logKow is our own Crippen logP (`mzlab_mol::Mol::descriptors`, the heaviest component of a salt or a mixture), so it is a prediction on top of a prediction. Both are named in the provenance.
- Every value is `kind: "prediction"`, and the columns end in `_pred`.

**It is a floor.** Narcosis is what a molecule does by dissolving in a membrane; a compound that reacts with something, or acts on a receptor, is more toxic than this, never less. So the number answers "at least this toxic", and the `alerts` say when it is the wrong number to quote.

## Domain
`domain` is `in` only within the domain of the equation; otherwise there is no value and `domain` says why:

| value | when |
|---|---|
| `in` | logP ≤ 5 and MW ≤ 1000 |
| `logp_above_5` | the acute cutoff of this kind of QSAR: above it the compound cannot reach a lethal dissolved concentration in a 96-h test |
| `mw_above_1000` | uptake is taken as negligible |
| `no_structure` | the SMILES does not read, or an element has no weight |

## Alerts
The groups looked for are substructure queries (`mzlab_mol::SubQuery`), each with what it means for the floor. They follow the Verhaar classes (class 2 polar narcosis, classes 3-4 reactive and specifically acting) without claiming to assign one:

| group | query | means |
|---|---|---|
| phenol or aryl O | `Oc1ccccc1` | polar narcosis: a few times more toxic than the floor |
| aromatic N | `Nc1ccccc1` | polar narcosis |
| epoxide | `C1CO1` | reacts or acts on a target |
| Michael acceptor | `C=CC=O` | the same |
| organophosphorus ester | `OP(=O)O` | the same |
| carbamate | `OC(=O)N` | the same |
| isothiocyanate | `N=C=S` | the same |
| nitrile | `C#N` | the same |

The query is the pattern, not a classification: an aryl ether or ester matches "phenol or aryl O", and an anilide matches "aromatic N". A group found is a reason to doubt the floor, nothing more; a structure with no group is not thereby a narcotic.

## Steps
1. `mzlab-cli mol baseline STRUCTURES.csv [--table TABLE.csv [--id COL]] [--out PATH] [--json]`. The structures table is read as in `mol ecosar`: a SMILES column, an optional ID column, a row with no ID is `s<line>`, rows left out (`no_smiles`, `bad_smiles`, `duplicate_id`) are listed with their line and reach standard error as `note:` lines. Both read it with `ecosar_io::structures_of`.
2. Without `--table` the answer is `baseline/1` on standard output (`docs/schemi/baseline-1.json`): per structure the logP, the molecular weight, the estimate, the domain, the alerts and the provenance.
3. With `--table` the table comes back as comma-separated text with `baseline_fish_lc50_mg_l_pred`, `baseline_logp_pred` and `baseline_provenance` added, matched on the ID column; a row no structure names keeps its cells empty, and a structure with no row is named on standard error. A table that already has one of the three columns is refused (`error.baseline.exists`).
4. Errors: `error.baseline.request|empty|columns|none|table_id|exists`.

## Parity
`tests/dati/baseline.json` (the estimate and the joined table over `baseline_structures.csv` and `baseline_table.csv`, invented values): CLI `crates/mzlab-cli/src/mol_baseline_cmd_tests.rs`, app `crates/mzlab-desktop/tests/baseline.rs` (`feat/grafo` kind `baseline`), site `tests/test_baseline_wasm.py` (`baseline` of the molkit `.wasm`). Core: `crates/mzlab-feat/tests/baseline.rs`.

## Limits
- One species and one endpoint: fish 96-h LC50. A daphnid and an algae baseline are published too and are not here yet.
- The value does not feed `annot.hazard`: its tiers are a record of someone's assessment (`ecosar.md`), and where this estimate belongs among them is #7822.
- No page button yet: the route exists in the CLI, the app and the site engine, and the untargeted window offers only the ECOSAR exchange (#7821).
