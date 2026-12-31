# What is validated

This page says which functions of mzLab have an independent check and which do not. A row says "checked" only when the evidence file shows a comparison with a second tool or a known answer. Numbers live in the generated tables, so this page does not copy them.

Until a row is "checked", confirm the numbers that go into a thesis or a paper with your instrument software.

| Function | How it was checked | Status | Evidence |
|---|---|---|---|
| Vendor file readers (Thermo, SCIEX, Agilent, Waters, Shimadzu, Bruker) | Public files opened, and part of them compared with the mzML of an independent converter. Each row of the table gives the outcome and the proof. | partly | [reader coverage](../reader-coverage.md) |
| Files read only in part (new versions, damaged bytes) | Altered copies of library files. A damaged scan is counted and never silent. | partly | [tolerance sweep](../reader-tolerance.md) |
| mzML read from other projects | Public mzML files of other projects compared with pyteomics. | partly | [mzML corpus](../mzml-corpus.md) |
| mzML written by mzLab | Files checked against the PSI schema with a validation script. The official Java validator is not run. | partly | [validation script](../../tools/mzml_out_validate.py) |
| mzPeak written by mzLab | Archives from synthetic files of each vendor checked every week with the validator of the format: no errors. The format is a draft. | partly | [validation script](../../tools/mzpeak_out_validate.py) |
| MRM integration and calibration | Tests on synthetic data with a known answer. No comparison with instrument software yet. Peptide transitions were compared with Skyline (see below). | not yet | [MRM tutorial](tutorial-mrm.md) |
| Feature detection (non-targeted, high resolution) | Synthetic runs with a known truth. No comparison with MZmine or MS-DIAL on a public mixture yet. | partly | [feature validation](../agenti/mzfinder-validation.md) |
| Library search (MS2) | Not compared with another search tool. | not yet | [libraries](../agenti/libraries.md) |
| In silico fragmentation and isotopes | Not compared with another tool. | not yet | [in silico](../agenti/insilico.md) |

## Workflows for omics studies

Several checks against public data had acceptance limits written before the last files were opened. Where a limit was missed, the row says so.

| Function | How it was checked | Status | Evidence |
|---|---|---|---|
| Quality control report of a feature table | Synthetic study with a known drift, blanks and gaps. No comparison with another program. | partly | [test study](../../crates/mzlab-feat/tests/qc_study.rs) |
| Targeted metabolite panels over batches | Engine tests and public series with calibrators and labelled standards ([results](https://github.com/mzCommons/mzlab/issues/8890#issuecomment-8213292801)). No public panel passed every acceptance rule. | partly | [quant targets](../agenti/quant-targets.md) |
| Names and formulas of unknowns (DDA, DIA) | Public mixtures of standards. Names are less reliable in negative mode. | partly | [known limits](../manual/about/limits.md) |
| Lipid names and structural levels, MZmine import | Invented panels of names with a known answer. No real MZmine lipid export and no instrument check. | partly | [lipid structure](lipid-structure.md) |
| Lipid fragment evidence and competing names | Public standards and non-lipid decoys ([results](https://github.com/mzCommons/mzlab/issues/8894#issuecomment-8209818811)). Too few sure names in several classes to bound the error. Chains are not proved in positive mode. | partly | [spectral match](../agenti/spectral-match.md) |
| Lipid amounts per class | Invented mixture and a public reference plasma. Absolute values depend on the method. | partly | [lipid amounts](lipid-amounts.md) |
| Suspect screening across matrices | Public matrix series and absent compounds as controls ([results](https://github.com/mzCommons/mzlab/issues/8896#issuecomment-8228472108)). A match on mass alone is not evidence of presence. | partly | [suspects](../agenti/suspects.md) |
| Ranking of transformation products and parent links | One public study not used before ([results](https://github.com/mzCommons/mzlab/issues/8897#issuecomment-8229077027)). The result was negative: most products had no row. | not yet | [TP engine](../agenti/mzfeat-tp.md) |
| Ion images | Public images compared with pyimzML and with the pixel tables of the makers. | checked | [ion image](../agenti/ion-image.md) |
| Peptide masses and fragments | Pyteomics, Unimod and annotated public spectra. x and z ions and labelled peptides were not measured. | checked | [peptides](../agenti/peptide.md) |
| Peptide transitions (SRM, PRM) | Public sets compared with Skyline. Some area and ratio limits were missed, mostly in PRM. | partly | [peptide panels](../agenti/peptide-panel.md) |
| Peptide search in DDA runs | Public runs compared with Comet and Sage, error measured with foreign proteins. Not measured with ETD or other enzymes. | checked | [peptide search](../agenti/peptide-search.md) |
| Protein groups and label-free amounts | Public mixtures compared with known amounts and MaxQuant. Two limits were missed; the error rate of the groups was corrected afterwards. | partly | [proteins](../agenti/proteins.md) |
| TMT, iTRAQ and SILAC ratios | Public sets with known ratios. Two limits were missed. | partly | [proteins](../agenti/proteins.md) |
| Peptides and proteins in DIA runs | Public runs compared with DIA-NN and OpenSWATH. Two limits were missed. | partly | [DIA](../agenti/peptide-dia.md) |
| Glycan compositions | Masses against glypy, public glycan spectra. Few large glycans in the independent set. | partly | [glycans](../agenti/glycan.md) |
| N-glycopeptides | Public runs compared with pGlyco 2 and a multi-laboratory study. Three limits were missed. | partly | [glycopeptide search](../agenti/glycopeptide-search.md) |
| Joining several analyses of one study | Tests on invented tables. Declared batches and proteomics with lipidomics were never tried on real studies. | partly | [study join](../agenti/study.md) |

The status changes only when a new evidence file is added to the repository.
