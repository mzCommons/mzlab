# Adducts and ester hydrolysis in the TP score (#10103, #10104)

Part of `docs/agenti/mzfeat-tp.md`. Code: `crates/mzlab-feat/src/tp/score_adducts.rs`, rules in `TP_Mine/data/regole_tp_3.json`.

## Adducts
Adducts (`tp/score_adducts.rs`, #10103): a row is read as the ion of every adduct the parent shows, not only the plain one. The parent shows an adduct (`[M+Na]+`, `[M+NH4]+`, `[M+K]+`; `[M-H]-`, `[M+Cl]-`, `[M+HCOO]-`) when a row at that m/z (5 ppm) sits at its retention time (`isf_rt`) with an area of at least `SHOWN_SHARE` (3 %) of the strongest ion of the parent in any file, or when the row of the parent holds it as an adduct member.
The first adduct is the one of the hypotheses (the plain ion unless `--tp-adduct` asks another); a parent that shows one ion is read as before, byte for byte. The neutral formulas of a row are searched under each adduct, the same parts and weights score them, and the adduct of the best formula is written on the candidate (`adduct`, only when it is not the plain ion; the ion formula carries it).
For a row read under another adduct than the first the shared fragments and neutral losses of the MS2 are not compared with the parent and the share explained is not computed (a sodiated ion does not fragment like a protonated one): they count as for a row with no MS2. The ranking no longer stops when the hypotheses were made as another adduct than the plain one.

One compound seen under two adducts is one product: rows with the same best neutral formula, retention times within `isf_rt` and different adducts keep the row with the largest area; the other keeps its formula and adduct as evidence and is not counted (only when no rule or list explains it). Proofs: `score_adducts_tests.rs`.

## Ester hydrolysis
Ester hydrolysis (#10104, `photocatalysis` and so also `metabolism_I_II` and `nitrate_photolysis`): `ester_deacylation_*` = loss of an acyl group and a hydrogen back (acetyl `-C2H2O`, propionyl `-C3H4O`, acryloyl `-C3H2O`, methacryloyl `-C4H4O`, benzoyl `-C7H4O`), the mono-ester of a diester among them, and `ester_to_acid_methyl` / `_ethyl` (`-CH2`, `-C2H4`).
With the structure they need the group `ester`; without it the `*_formula` rules apply for acetyl, acryloyl and methacryloyl only (level 4, so the cap of a generation cuts them first; acryloyl and methacryloyl need at least 4 oxygens, a diester). Each id is in the evidence of the row (`label` of the hypothesis). Cost on the golden parents: +8, +5 and +33 hypotheses of 179, 126 and 160. Proofs: `tests/hypo_ester_hydrolysis.rs`.
