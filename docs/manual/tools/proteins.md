# Proteins

This tool finds the proteins of several data-dependent runs and measures how much of each there is in every run, without labels.

1. Open the runs. Any format that mzLab opens will do, if it has MS2 spectra. One run is one sample.
2. Open "Proteins, label-free" from the search box (Ctrl/⌘+K). With a high-resolution file it is also in the "Formulas" menu.
3. Untick the runs you do not want, such as blanks.
4. Choose the proteins, a `.fasta` or `.fasta.gz` file (UniProt gives both), then press "Find and measure".

You can close the window while it works. "Stop" ends the study.

## Settings

The enzyme, the modifications and the tolerances are those of [Peptide search](peptide-search.md), and both windows share them. Three more are under "More settings":

- **False proteins, %** is the highest share of wrong protein groups you accept, 1% to start with.
- **Shared peptides, at least** is how many peptide ions two runs must have in common before mzLab compares them.
- **Bring runs to the same level** corrects the amount injected. It assumes that most proteins do not change. Turn it off for runs of different samples, such as a pull-down and its control.

## Results

"Proteins" has one row for each group. Proteins with the same peptides cannot be told apart, so they are one group with all their names.

- The columns with the name of a run hold the amount in that run. Compare them along a row. Two proteins in the same run cannot be compared well this way.
- "none" means that the protein was not measured in that run. It is not a zero: the protein may be there, below what the run could see.
- **Peptides** gives those of this group alone, then all of them. mzLab uses only the first ones for the amount.
- **q, %** is the share of wrong groups in the list down to that row, measured with decoys.

"Peptide ions" has the area of each ion in every run. "Runs" shows how many spectra were used, and the factor that brought each run to the same level. A factor far from the others deserves a look at that run.

Groups proved by one peptide are wrong far more often than the others, so their share of wrong groups is counted apart. In a small study they may all be left out.

The share is calculated as (decoys + 1) / groups, so a list with fewer than 100 groups cannot reach 1%. For a simple sample, raise the limit.

On public runs checked with proteins of another species, 1% asked gave at most 0.6% of wrong groups.

## Files for other programs

- **CSV**: the proteins or the peptide ions with all their rows, and more numbers for each run.
- **JSON**: the whole answer, with the settings, the version and the SHA-256 of the files.
- **mzIdentML** 1.2: spectra, peptides, sites of the modifications and protein groups. The format has no place for amounts.
- **mzTab** 1.0 for proteomics: groups, peptide ions and spectra, with the amounts. It is not the mzTab-M of the feature tables.

## What it does not do

- A peptide seen in one run is not looked for in the others when they have no spectrum of it.
- Fractions of one sample are not joined, and there is no test between groups of samples.
- Labels (SILAC, TMT, iTRAQ) are not read.
- A peptide shared by two groups counts for neither amount.

From the command line:

```
mzlab-cli quant proteins control_1.raw control_2.raw treated_1.raw treated_2.raw --fasta human.fasta.gz --mztab study.mzTab
```

`--format csv` gives the table. See the [command reference](../cli/ref-quant.md).
