# Peptides from DIA runs

This tool looks for peptides in data-independent runs (DIA, SWATH), gives the rate of wrong ones and measures their areas. It needs a list of what to look for: a spectral library, or a FASTA file with the proteins.

1. Open the runs of one study. Each one needs isolation windows that come back during the whole run, at high resolution.
2. Open "DIA peptides" from the search box (Ctrl/⌘+K).
3. Choose the library or the FASTA file, tick the runs, then press "Extract".

You can close the window while it works. "Stop" ends it.

## Library or FASTA

- A **library** is a table of transitions, `.tsv` or `.csv`, plain or `.gz`, as OpenSWATH, DIA-NN, Spectronaut or PeakView write it. The extraction takes seconds to a minute for each run.
- With a **FASTA file** each run shows which peptides are there and which fragments they give. Then all the runs are read with the peptides found in any of them. It takes several times longer.

Decoys in the library or in the FASTA file are left out: mzLab makes its own.

## Settings

- **False, %** is the highest share of wrong precursors you accept, 1% to start with.
- **Fragments** and **Precursor** are the widest tolerances, 20 and 15 ppm. mzLab measures the mass error of each run and narrows them.
- **Enzyme**, **Fixed** and **Variable** modifications count only with a FASTA file. They are written as in [Peptide search](peptide-search.md).
- **False proteins, %** is the highest share of wrong protein groups in the list, 1% to start with. With fewer than 100 groups raise it.
- **Shared precursors, at least**: how many precursors two runs must share before a protein is compared.
- **Bring runs to the same level** corrects the amount injected, for the proteins only. It assumes that most proteins do not change. Turn it off for different samples, such as a pull-down and its control.

## Results

Each row is a precursor: a peptide with its charge.

- **q, %** is the share of wrong precursors in the list down to that row, for all the runs together. The value for the sequence is in the files you save.
- The columns with the names of the runs hold the **quantity**: the sum of the areas of three fragments, the same three in every run. The background and what other peptides add are taken off. "none" means that the precursor was not sure in that run; it is not a zero.
- A click on a quantity shows the MS2 scan at the top of that peak.

"Proteins" lists the protein groups: proteins with the same peptides are one group. The columns with the names of the runs hold the amount in each run. Compare them along a row, not between two proteins. "Runs" shows what mzLab found out about each run: the mass error, the tolerance used, the width of a peak and the factor of the level.

"CSV" saves the precursors, or the proteins when they are on screen. "Areas" has a line for each precursor in each run, with the times and the area of every fragment. "Library" saves the precursors found as a library, to read other runs with. "JSON" saves the whole answer, with the settings, the version and the SHA-256 of the files.

The quantities of the precursors are those measured: a run with more sample has larger ones. The amounts of the proteins are at the same level, unless you turn that off.

## What it does not do

- Ion mobility (diaPASEF), low-resolution MS2 and windows that move during the run are not read.
- A precursor at less than 1 m/z from the edge of its window is found less often.
- A peptide of another species that differs from yours in a few residues at one end can take its place: they share half of the fragments.

From the command line:

```
mzlab-cli quant dia run1.raw run2.raw --library library.tsv --format csv
```

See the [command reference](../cli/ref-quant.md).
