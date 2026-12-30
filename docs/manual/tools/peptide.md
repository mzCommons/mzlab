# Peptides

Press **Ctrl+K** (**⌘+K** on Mac), type `peptide` and select **Peptide**. You can use it without opening a file.

With a high-resolution file open, choose the arrow beside **Formulas**, then **Peptide**. If **Formulas** is hidden, look under **Chemistry**. For a FASTA database search, choose [**Peptide search**](peptide-search.md) instead.

![Formulas menu with Peptide between Isotope simulation and Peptide search](../img/formulas-menu.png)

The Peptide window gives the mass of a peptide, its m/z at each charge, its isotopes and the fragments to expect in an MS2 spectrum.

Write the residues with one letter each and every modification in brackets after its residue. The notation is [ProForma](https://github.com/HUPO-PSI/ProForma), the standard of the Proteomics Standards Initiative.

| Text | Meaning |
|---|---|
| `PEPT[Phospho]IDEK` | phosphorylated threonine |
| `[Acetyl]-SAGK` | acetyl on the first amine |
| `SAGM[+15.995]K` | a modification known only by its mass |
| `[Phospho]?SAGTEK` | one phosphate, site unknown |
| `<[Carbamidomethyl]@C>ACDCK` | the same modification on every C |
| `SAGK/2` | the ion with two charges |

- **Fragmentation** picks the series: b and y for CID, with a for HCD; c, y, z• and z' for ETD. z' has one hydrogen more than z•, and measured ETD spectra often show both.
- **Fragment charge up to**: left empty, it is one less than the charge of the peptide.
- **Losses** adds the fragments without water, without ammonia or without a part of a modification, such as the phosphoric acid of phosphoserine.
- **Isotopes** are listed from 1% of the tallest peak. The command goes down to 0.1%.
- "Copy" takes the table as you see it. "CSV" saves the fragments of all the forms.

A peptide with an unknown site stands for more than one form. Choose the form above the table: the fragments in bold are given by some of the forms only, so they are the ones to look for in the spectrum.

mzLab does not predict intensities. It refuses crosslinked peptides, two peptides in one text, metal adducts and glycan compositions, and says which part it does not read.

The masses were compared with public CID, HCD and ETD spectra. Three things have not been tested on measured spectra: x ions, labelled peptides and the losses of phosphorylated peptides.

From the command line, `mzlab-cli ion peptide 'PEPT[Phospho]IDEK/2'` gives the same numbers as JSON, and `--format csv` the table of the fragments. See the [command reference](../cli/ref-ion.md).
