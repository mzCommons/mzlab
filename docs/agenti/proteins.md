# Proteins from peptides (`protein-quant/1`)

Engine: `crates/mzlab-core/src/proteins.rs` and `proteins/`. From one or more data-dependent runs and a FASTA file: which proteins the peptides prove, how often a group is wrong, and how much of each there is in every run, or in every sample of a TMT, iTRAQ or SILAC mixture. The peptides come from the peptide search ([peptide-search.md](peptide-search.md)). Command: `quant proteins`; window: «Protein amounts».

| File | What |
|---|---|
| `groups.rs` | the groups: `infer(&[Evidence]) -> Inference` |
| `picked.rs` | the error rate of the groups |
| `lfq.rs` | abundance in each run: `factors`, `profile` |
| `areas.rs` | the areas of the peptide ions, one pass over the survey scans |
| `label.rs`, `design.rs`, `mixture.rs` | the reagents and heavy forms, what is in each channel, the impurities of the reagents |
| `reporter.rs`, `silac.rs` | the amounts of a peptide ion in each channel: from the reporter ions, from the survey scans |
| `study.rs` | several runs as one study: `Study::new`, `add` for each run, `finish` |
| `out.rs` | the answer `protein-quant/1` as JSON |
| `terms.rs`, `mzid.rs`, `mztab.rs` | mzIdentML 1.2.0 and mzTab 1.0 for proteomics |

`infer` and `lfq` take plain tables (proteins, score, target or decoy; areas by run), so another search can use them. `MODEL` names the rules below: change it when a rule or a default changes.

## Rules
- Without a label a run is a sample. Fractions of a sample are not joined, and replicates are not declared: each run has its own number.
- Tolerances that are not given are chosen for each run, as in the peptide search. The error rates of spectra, peptides and groups are counted over all the runs together: the wrong ones of each run add up, the right ones are found again.
- Groups: proteins with the same peptides are one group, with all their accessions. The fewest groups that explain every peptide are kept. A protein whose peptides are all in kept groups is not proved. It is listed as `explained`: `whole` when one group has them all, else it takes more than one.
- Targets and decoys go through the same rules, apart. A group is judged by the best peptide of its own, never by a shared one.
- Error rate: each group first competes with its own decoy, and at the same score the decoy wins (picked groups: 10.1074/mcp.M114.046995, 10.1016/j.mcpro.2022.100437). Then (decoys + 1) / targets, apart for the groups with one peptide of their own and for the others: nearly all wrong groups are of the first kind, and in one list their errors hide among the sure ones. `protq` is the highest rate listed (0.01). A short list cannot reach 1 %: a kind with fewer than 100 groups lists none at 1 %, give a higher `protq`.
- `own` peptides are in no other group; `only` counts those that are in no other protein at all, the explained ones included.
- Areas: the sum of the first three isotopes, within the precursor tolerance around the computed m/z moved by the median error of the run. The trace goes from 2 min before the first spectrum of the ion to 2 min after the last. The peak must hold one of its spectra, or be within 0.1 min of it. Forms that differ only in the site of a modification are one ion.
- Factors: the runs are brought to the same level by the median ratio of the ions each two runs share. This assumes that most proteins do not change: `normalize=none` turns it off.
- Abundance: the principle of MaxLFQ (10.1074/mcp.M113.031591). Median log ratio of the common ions for each two runs, least squares over all the pairs, scaled to the total signal. Only peptides of one group count. `common` is how many ions two runs must share (1). `sum` is the plain sum of the areas: it depends on which peptides were found.
- What is missing is `null`, never 0: a run without a spectrum of the ion has no area, and a run with no ion in common with the others has no abundance.

- `reference` takes the factors only from the proteins with a text in their accession. It is refused when none has it, and with `normalize=none`.

Request: the keys of `search peptides`, and `protq`, `normalize` (`median`, `none`), `common`, `reference`, `label`, `design`, `impurities`, `purity`.

## Labels
Two workflows, kept apart. `label` adds the masses of the reagent to the search: fixed for reporters, on the N-terminus and lysine; for SILAC each peptide is searched light and heavy.

| | Reporters: `tmt6`, `tmt10`, `tmt11`, `tmtpro16`, `tmtpro18`, `itraq4`, `itraq8` | Precursors: `silac:K8+R10`, `silac:K4+R6,K8+R10`, `silac:K4,K8` |
|---|---|---|
| Read in | MS3 when the run has them, else the MS2 of the peptide | survey scans |
| Needs | high-resolution reporter scans: a run without them is refused (`err.proteins.reporters`) | high-resolution survey scans |
| Impurities | `impurities`, the certificate of the lot; iTRAQ has the table of its maker; TMT without one is not corrected | the overlap of the isotopes of the forms, from the formula |
| `purity` | share of the isolated signal that is the peptide, in the survey scan before: 0.5 | share of the traces the forms explain: 0.7 |

- Samples: `design` is a table with the columns `channel`, `sample` and if wanted `file`, `plex`, `role` (`sample`, `bridge`, `blank`). Runs with one `plex` are fractions of one mixture and add up. Without `file` all the runs are one mixture. A channel without a line is not used. A blank has areas, but no factor and no abundance.
- Impurities are removed by non-negative least squares over the channels of a scan. A channel that comes to nothing is `null`.
- Mixtures are compared only through a `bridge`, the same material in each, protein by protein (10.1074/mcp.M116.065524). Without one each keeps its own level, and `bridged` is false.
- SILAC: the traces of all the forms give one common peak shape, found in three rounds. The amount of a form is the slope of its isotope traces on that shape. A form counts only when its own trace, with the part of the others removed, follows the shape with a correlation of 0.7: a heavy form that is not there is `null`.
- Abundance: the median pair ratios used without labels, over the samples.
- `low` marks a sample with less than a tenth of the usual signal of its mixture: probably an empty channel.
- Reporters in MS2 also hold those of the peptides isolated together, so every ratio comes out smaller than it is. It is reported, never corrected.

## Exports
Both are written from the same results, with the version of mzLab, the settings, the SHA-256 of the FASTA file and the spectrum ids of the maker. `exports` in the JSON names the version of each format and the fields it has no place for. With a label an assay of mzTab is a sample, with its reagent as a PSI-MS term.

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

### Labels
Rules and defaults were chosen on other runs of the same deposits. The limits are in #8903, written before the runs below were opened. A ratio is the median over the protein groups of a species, spread is 1.4826 x the median absolute deviation in log2.

| Held-out runs | Limit | Found | |
|---|---|---|---|
| PXD020815, yeast in human, TMTpro in MS3 with FAIMS: 1/2, 1/4, 1/10, 1/20 | 0.45 to 0.56, 0.21 to 0.32, at most 0.17, 0.12 | 0.49 to 0.52, 0.25 to 0.27, 0.12 to 0.13, 0.07 to 0.08 | passed |
| same: human against 1, spread | 5 %, 0.25 | 1 %, 0.17 | passed |
| same, MS3 with real-time search: the same ratios | the same | 0.51 to 0.54, 0.27 to 0.29, 0.13 to 0.14, 0.08 to 0.09 | passed |
| same: human against 1, spread | 5 %, 0.25 | 3 %, 0.28 | **missed** |
| same, TMTpro in MS2, two instruments: 1/2, 1/4, 1/10, 1/20 | at most 0.70, 0.50, 0.38, 0.33 | 0.56 to 0.67, 0.33 to 0.46, 0.20 to 0.30, 0.16 to 0.24 | passed |
| same: human against 1, spread | 5 %, 0.35 | 3 %, 0.25 | passed |
| PXD003640, iTRAQ 8, *E. coli* 2.5:1, windows of 2 and 0.7 Da: pairs without human peptides | 2.0 to 3.0 | 2.3 to 2.7 | passed |
| same: pairs with human peptides beside them | 1.3 to 2.6 | 1.4 to 1.8 | passed |
| same: human signal in channels without human | 10 % | 9.4 % | passed |
| PXD036799, two TMTpro mixtures joined by a bridge: median, spread, off by more than 2 times | 0.05, 0.20, 3 % | 0.02, 0.14, 1.4 % | passed |
| same, against the peptide table of the authors: correlation of the log ratios | 0.95 | 0.94 and 0.93 | **missed** |
| same: middle difference | 0.05 | 0.03 | passed |
| PXD039580, SILAC 70:15:15 and 20:40:40: medium and heavy to light (true 0.21 and 2) | 30 % | 0.19 and 0.17, 1.98 and 1.72 | passed |
| same: medium to heavy, spread, off by more than 2 times | 20 %, 0.35, 8 % | 12 %, 0.25, 5.2 % | passed |
| same, against the MaxQuant tables of the deposit: correlation, middle difference | 0.90, 0.20 | 0.95, 0.18 | passed |
| PXD007145, SILAC, yeast 1:4:10 in human 1:1:1, two runs: 4 and 10 | 3 to 5, 7 to 13 | 3.9 and 4.3, 8.7 and 9.3 | passed |
| same: human against 1 | 10 % | 1 % | passed |
| MSV000095236, a light sample searched with a heavy form: heavy amount among the ions with a light one | 5 % | 3.2 % (706 of 21,863) | passed |
- First miss: in that run MS3 was made almost only for yeast, so few human peptides stand behind each group.
- Second miss: the difference sits in the one or two almost empty yeast channels of each mixture. The authors probably corrected the impurities of their lot; its certificate is not in the deposit.
- TMT 6 has no held-out run. TMT 10, TMT 11, TMTpro 18, iTRAQ 4 and other SILAC forms were tried on invented data only.
- Time and memory, 4 processors: 80 s for a one-hour TMTpro run of 0.6 GB, 5 minutes for a SILAC run of 1.6 GB, 6.5 minutes for two TMTpro mixtures of 1.1 GB each. The peak was 1.1, 1.3 and 2.1 GB (limit 6).

## Where it runs
- CLI and MCP: `crates/mzlab-cli/src/protein_cmd.rs`.
- App: `crates/mzlab-desktop/src/rpc_proteins.rs`, on the board of the peptide search: one search or study at a time. The two exports of the last study stay in memory, compressed.
- Site: the lazy `.wasm` `proteins` (`crates/mzlab-proteins-wasm`) in the worker of the peptide search (`mzlab/web/pepsearch-worker.js`, asked by `rust-pepsearch.js`), one thread. The exports are kept as Blobs until the next study.
- Window: `mzlab/web/protein-quant.js`; the label, its channels and the two tables are in `protein-label.js`. The settings of the search are those of `peptide-search.js`, in both windows.
- Tests: `tests/test_proteins_wasm.py` and `parity_proteins.rs` on the invented runs of `tests/proteins_data.py`, whose ratios are known; `tests_e2e/e2e_protein_quant.py`.

## Not covered
Transfer of identifications between runs, fractions without a label, two kinds of label in one sample, reporters at low resolution, data-independent runs with labels, TMTpro 32 and 35, NeuCode, negative mode, half-specific peptides, a test of significance between conditions.
