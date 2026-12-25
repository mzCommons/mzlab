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
| MRM integration and calibration | Tests on synthetic data with a known answer. No comparison with Skyline or instrument software yet. | not yet | [MRM tutorial](tutorial-mrm.md) |
| Feature detection (non-targeted, high resolution) | Synthetic runs with a known truth. No comparison with MZmine or MS-DIAL on a public mixture yet. | partly | [feature validation](../agenti/mzfinder-validation.md) |
| Library search (MS2) | Not compared with another search tool. | not yet | [libraries](../agenti/libraries.md) |
| In silico fragmentation and isotopes | Not compared with another tool. | not yet | [in silico](../agenti/insilico.md) |

The status changes only when a new evidence file is added to the repository.
