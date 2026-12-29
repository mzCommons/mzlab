# Proteins from peptides (`protein-quant/1`)

Engine: `crates/mzlab-core/src/proteins.rs` and `proteins/`. From one or more data-dependent runs and a FASTA file: which proteins the peptides prove, how often a group is wrong, and how much of each there is in every run, without labels. The peptides come from the peptide search ([peptide-search.md](peptide-search.md)). There is no command and no window yet: they are the second part of #8902.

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
- Error rate: each group first competes with its own decoy, and at the same score the decoy wins (picked groups: 10.1074/mcp.M114.046995, 10.1016/j.mcpro.2022.100437). Then (decoys + 1) / targets. `protq` is the highest rate listed (0.01). A short list cannot reach 1 %: with fewer than 100 groups give a higher `protq`.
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

## Not covered
Transfer of identifications between runs, fractions, labels (#8903), negative mode, half-specific peptides, a test of significance between conditions.
