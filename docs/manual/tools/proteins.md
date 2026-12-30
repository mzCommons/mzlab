# Proteins

This tool finds the proteins of several data-dependent runs and measures how much of each there is: in every run, or in every sample of a TMT, iTRAQ or SILAC mixture.

1. Open the runs. Any format that mzLab opens will do, if it has MS2 spectra. Without a label, one run is one sample.
2. Open "Protein amounts" from the search box (Ctrl/⌘+K). With a high-resolution file it is also in the "Formulas" menu.
3. Untick the runs you do not want, such as blanks.
4. If the samples were labelled, choose the label. See [Labels](#labels).
5. Choose the proteins, a `.fasta` or `.fasta.gz` file (UniProt gives both), then press "Find and measure".

You can close the window while it works. "Stop" ends the study.

## Labels

"Label" lists TMT, TMTpro, iTRAQ and SILAC. Below it, write the name of the sample in each channel and what it is:

- **sample**: compared with the others.
- **bridge**: the same material in every mixture. mzLab needs it to compare samples of different mixtures.
- **blank**: a channel without a sample. It is measured, not compared.
- **not used**: left out.

With several runs, tick "The runs are fractions of one mixture" if they are. Otherwise each run is a mixture of its own with the same channels. For anything else, load the table as a CSV with "Channel table", with the columns `channel`, `sample`, `file`, `plex` and `role`.

**TMT and iTRAQ** amounts come from the reporter ions, which need high-resolution scans. Two things make their ratios smaller than they are:

- The reagents are not pure. Load the certificate of your lot with "Reagent impurities": a CSV with a line for each channel, and columns such as `-1` and `+1` in percent. For iTRAQ mzLab has the table of the maker.
- Other peptides are isolated together with the one you want. mzLab leaves out a peptide when less than half of the isolated signal is its own. Some effect stays when the reporters are read in MS2; it is much smaller in MS3. In public mixtures with known amounts, a protein at one tenth read 0.12 to 0.14 in MS3 and 0.20 to 0.30 in MS2; a protein at one half read 0.49 to 0.54 and 0.56 to 0.67.

**SILAC** amounts come from the survey scans, where the light and heavy forms of a peptide leave the column together. A form that does not follow the same peak is not measured: you see "none", never zero.

## Settings

The enzyme, the modifications and the tolerances are those of [Peptide search](peptide-search.md), and both windows share them. These are under "More settings":

- **False proteins, %** is the highest share of wrong protein groups you accept, 1% to start with.
- **Shared peptides, at least** is how many peptide ions two runs must have in common before mzLab compares them.
- **Bring runs to the same level** corrects the amount injected. It assumes that most proteins do not change. Turn it off for runs of different samples, such as a pull-down and its control.
- **Level from proteins with** takes that correction only from the proteins with this text in their name, for example `_HUMAN` when another species was added.
- **Own signal, at least %** leaves out a labelled peptide with too much of other peptides in it: 50% for TMT and iTRAQ, 70% for SILAC.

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
- Without a label, fractions of one sample are not joined. There is no test between groups of samples.
- It does not read low-resolution reporter ions, two kinds of label in one sample, or labelled data-independent runs.
- A peptide shared by two groups counts for neither amount.

From the command line:

```
mzlab-cli quant proteins control_1.raw control_2.raw treated_1.raw treated_2.raw --fasta human.fasta.gz --mztab study.mzTab
```

With a label, the samples are in a table:

```
mzlab-cli quant proteins mix_1.raw mix_2.raw --fasta human.fasta.gz --label tmtpro16 --design samples.csv --impurities lot.csv --format csv
```

`--format csv` gives the table. See the [command reference](../cli/ref-quant.md).
