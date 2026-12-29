# Peptide search

This tool looks for the peptides of a protein list in the MS2 spectra of a data-dependent run, and gives the rate of wrong matches.

1. Open the run. Any format that mzLab opens will do, if it has MS2 spectra.
2. Open "Peptide search" from the search box (Ctrl/⌘+K). With a high-resolution file it is also in the "Formulas" menu.
3. Choose the proteins, a `.fasta` or `.fasta.gz` file (UniProt gives both), then press "Search".

You can close the window while it works. "Stop" ends the search.

## Settings

- **Enzyme**: trypsin, trypsin/P, Lys-C, Arg-C, Glu-C, Asp-N or chymotrypsin.
- **Fixed** modifications are on every residue of that kind, such as `Carbamidomethyl@C` after iodoacetamide.
- **Variable** modifications may be there or not. Write the name, `@` and the residues, with `;` between two of them: `Phospho@S,T,Y; Oxidation@M`. For the start of the protein write `Acetyl@protein:N-term`. Each one makes the search longer.
- **Precursor** and **Fragments**, under "More settings", are the tolerances. Left empty, they follow the resolution of the file: 10 and 20 ppm at high resolution, 0.5 Da at unit resolution. The line above the results says which ones were used.
- **False, %** is the highest share of wrong matches you accept, 1% to start with.

## Results

"Peptides" lists each sequence once, "Spectra" each spectrum that has a match. A click on a scan number shows that scan.

- **q, %** is the share of wrong matches in the list down to that row. mzLab measures it with decoys, sequences that do not exist in nature, which it makes itself. Spectra and peptides have separate values.
- **Score** says how unlikely the matched fragments are by chance.
- **Sites** says where each variable modification is, with its probability. Two sites at 50% mean that the spectrum does not tell which of the two it is.
- "+1 with the same score" beside a peptide means that another sequence explains the spectrum equally well. Point at it to read which.

The share is calculated as (decoys + 1) / matches, so a list with fewer than 100 matches cannot reach 1%. For a simple sample, raise the limit and read the spectra.

"CSV" saves the table on screen with all its rows. "JSON" saves the whole answer: settings, version, counts of what was left out, and the SHA-256 of the run and of the FASTA file.

## What it does not do

- It searches positive MS2 spectra with a narrow window. Negative and DIA spectra are left out and counted.
- Both ends of a peptide must be cuts of the enzyme (or the ends of the protein).
- It does not group peptides into proteins. A peptide lists every protein that holds it. For the groups and their amounts use [Proteins](proteins.md).
- Losses of the fragments, such as phosphoric acid, are not searched.

On three public runs, checked with proteins of another species, the rate of wrong matches stayed between 0.8% and 1.3% with 1% asked. ETD, enzymes other than trypsin and labelled samples have not been tested on measured spectra.

From the command line:

```
mzlab-cli search peptides run.raw --fasta human.fasta.gz --set 'variable=Phospho@S,T,Y;Oxidation@M'
```

`--format csv` gives the table. See the [command reference](../cli/ref-search.md).
