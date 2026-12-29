# Proteins from peptides (`protein-quant/1`)

Engine: `crates/mzlab-core/src/proteins.rs` and `proteins/`. From one or more data-dependent runs and a FASTA file: which proteins the peptides prove, how often a group is wrong, and how much of each there is in every run, without labels. The peptides come from the peptide search ([peptide-search.md](peptide-search.md)). Command: `quant proteins`; window: «Proteins».

| File | What |
|---|---|
| `groups.rs` | the groups: `infer(&[Evidence]) -> Inference` |
| `picked.rs` | the error rate of the groups |
| `lfq.rs` | abundance in each run: `factors`, `profile` |
| `areas.rs` | the areas of the peptide ions, one pass over the survey scans |
| `study.rs` | several runs as one study: `Study::new`, `add` for each run, `finish` |
| `out.rs` | the answer `protein-quant/1` as JSON |
| `terms.rs`, `mzid.rs`, `mztab.rs` | mzIdentML 1.2.0 and mzTab 1.0 for proteomics |

`infer` and `lfq` take plain tables (proteins, score, target or decoy; areas by run), so another search can use them. `MODEL` names the rules below: change it when a rule or a default changes.

## Rules
- A run is a sample. Fractions of a sample are not joined, and replicates are not declared: each run has its own number.
- Tolerances that are not given are chosen for each run, as in the peptide search. The error rates of spectra, peptides and groups are counted over all the runs together: the wrong ones of each run add up, the right ones are found again.
- Groups: proteins with the same peptides are one group, with all their accessions. The fewest groups that explain every peptide are kept. A protein whose peptides are all in kept groups is not proved. It is listed as `explained`: `whole` when one group has them all, else it takes more than one.
- Targets and decoys go through the same rules, apart. A group is judged by the best peptide of its own, never by a shared one.
- Error rate: each group first competes with its own decoy, and at the same score the decoy wins (picked groups: 10.1074/mcp.M114.046995, 10.1016/j.mcpro.2022.100437). Then (decoys + 1) / targets, apart for the groups with one peptide of their own and for the others: nearly all wrong groups are of the first kind, and in one list their errors hide among the sure ones. `protq` is the highest rate listed (0.01). A short list cannot reach 1 %: a kind with fewer than 100 groups lists none at 1 %, give a higher `protq`.
- `own` peptides are in no other group; `only` counts those that are in no other protein at all, the explained ones included.
- Areas: the sum of the first three isotopes, within the precursor tolerance around the computed m/z moved by the median error of the run. The trace goes from 2 min before the first spectrum of the ion to 2 min after the last. The peak must hold one of its spectra, or be within 0.1 min of it. Forms that differ only in the site of a modification are one ion.
- Factors: the runs are brought to the same level by the median ratio of the ions each two runs share. This assumes that most proteins do not change: `normalize=none` turns it off.
- Abundance: the principle of MaxLFQ (10.1074/mcp.M113.031591). Median log ratio of the common ions for each two runs, least squares over all the pairs, scaled to the total signal. Only peptides of one group count. `common` is how many ions two runs must share (1). `sum` is the plain sum of the areas: it depends on which peptides were found.
- What is missing is `null`, never 0: a run without a spectrum of the ion has no area, and a run with no ion in common with the others has no abundance.

Request: the keys of `search peptides`, and `protq`, `normalize` (`median`, `none`), `common`.

## Exports
Both are written from the same results, with the version of mzLab, the settings, the SHA-256 of the FASTA file and the spectrum ids of the maker. `exports` in the JSON names the version of each format and the fields it has no place for.

- mzIdentML: peptides, sites with their chances, groups with same-set, sub-set and subsumable proteins. No amounts: the format has none.
- mzTab 1.0 (type Quantification, mode Complete), which is not the mzTab-M of the feature tables. Each run is an assay and a study variable. The plain sums, the factors and the scans left out have no place in it.

## How it was checked
Rules and defaults were chosen on six runs of PXD001819 (yeast with 48 known human proteins, 12.5 and 25 fmol, LTQ Orbitrap). The limits were written in #8902 before the runs below were opened, and the rules did not change after.

| Held-out runs | Limit | Found | |
|---|---|---|---|
| PXD000279, *E. coli* with UPS1 or UPS2, 4 + 4, Q Exactive: groups against the MaxQuant table of the deposit | 90 % | 102 % | passed |
| same: background, median log2 ratio | 0 ± 0.1 | -0.007 | passed |
| same: background within 0.5 of 0 | 90 % | 94.0 % (MaxQuant 95.3 %) | passed |
| same: background, median CV of the replicates | 15 % | 9.4 and 9.6 % (MaxQuant 15.1 and 12.2 %) | passed |
| same: known proteins, median distance from the true log2 ratio | 0.5 | 1.10 | **missed** |
| same: that distance against MaxQuant, 28 common proteins | 1.1 times | 1.06 times | passed |
| PXD001819, 5 against 50 fmol, 3 + 3: background, median log2 ratio | 0 ± 0.1 | -0.015 | passed |
| same: background within 0.5 of 0 | 90 % | 95.4 % | passed |
| same: background, median CV | 15 % | 2.5 and 3.3 % | passed |
| same: known proteins, median distance from the true log2 ratio (3.32) | 0.5 | 0.24 | passed |
| PXD001468, one HEK293 run with the proteins of *Arabidopsis* added: wrong groups at 1 % asked | 1.5 % | 1.64 % (44 of 4,705 foreign) | **missed** |

The last line is why the groups with one peptide of their own got their own rate (`protein-quant/2`, #9473). The other lines were measured with `protein-quant/1`.

- The first miss is an offset of the samples: proteins at the same nominal amount in UPS1 and UPS2 differ by about 1 in log2 for mzLab and for MaxQuant alike. Two of the 30 known proteins are far off for mzLab alone. Their nominal amount in UPS2 is a hundredth or less: probably another ion was measured in their place.
- The second is an upper estimate, N(1 + 1/r)/total with r foreign proteins for each true one (10.1038/s41592-025-02719-x). With the rule of then, PXD000279 gave 1.62 % and the yeast runs 1.27 %.

### Error rate of the groups
The rule was chosen on one run of PXD001468, two of PXD000279 and two of PXD001819. The limit (1.5 % at 1 % asked, *Arabidopsis* added) was written in #9473 before three runs of PXD028735 (Orbitrap, data-dependent), not used for proteins before, were opened.

| Run | wrong groups, one list for all | apart (now) | groups listed |
|---|---|---|---|
| human | 1.68 % | 0.58 % | 3,768 to 3,661 |
| *E. coli* | 2.11 % | 0.13 % | 1,101 to 886 |
| yeast | 1.34 % | 0.44 % | 2,650 to 2,484 |

On the eight runs of PXD000279 (*E. coli* with UPS, FASTA of *E. coli* and the UPS proteins) the groups are 2,244 against 2,246 of the MaxQuant table (2,284 with one list for all). The limit was 90 %.

The price is in the last column, and it is all groups with one peptide. In the *E. coli* run none of them is left: too many of them are wrong for any to be given at 1 %.

- No protein had a zero: what has no area is `null`.
- mzIdentML and mzTab of six runs: valid for the official XSD and for jmzTab 3 (no message at level Info). pyteomics, OpenMS and jmzTab read the same groups, ions and spectra as the JSON.
- mzLab does not carry identifications from one run to another: 83 % of the background values of PXD000279 are there, against 95 % in the MaxQuant table.
- Time and memory, 4 processors: 8 Q Exactive runs in 175 s with 1.1 GB, 6 LTQ runs in 74 s with 0.8 GB. The `.wasm` has one thread: 40 s for each LTQ run.
- Not tried on measured data: enzymes other than trypsin, timsTOF, several samples with different proteins.

## Where it runs
- CLI and MCP: `crates/mzlab-cli/src/protein_cmd.rs`.
- App: `crates/mzlab-desktop/src/rpc_proteins.rs`, on the board of the peptide search: one search or study at a time. The two exports of the last study stay in memory, compressed.
- Site: the lazy `.wasm` `proteins` (`crates/mzlab-proteins-wasm`) in the worker of the peptide search (`mzlab/web/pepsearch-worker.js`, asked by `rust-pepsearch.js`), one thread. The exports are kept as Blobs until the next study.
- Window: `mzlab/web/protein-quant.js`. The settings of the search are those of `peptide-search.js`, in both windows.
- Tests: `tests/test_proteins_wasm.py` and `parity_proteins.rs` on the invented runs of `tests/proteins_data.py`, whose ratios are known; `tests_e2e/e2e_protein_quant.py`.

## Not covered
Transfer of identifications between runs, fractions, labels (#8903), negative mode, half-specific peptides, a test of significance between conditions.
