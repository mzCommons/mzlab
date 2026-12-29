# Glycopeptide search

This search looks for peptides that carry an N-glycan in the MS2 spectra of a data-dependent run. It says three things for each spectrum, and how sure each of them is: the peptide, the glycan composition, and the place of the glycan.

1. Open the run and the "Peptide search" window (Ctrl/⌘+K, "peptide search").
2. In "Look for" choose "N-glycopeptides".
3. Choose the glycans. "Human" and "Mammal, with NeuGc" are made by mzLab. "File…" reads your list, one composition on each line, such as `Hex5HexNAc4NeuAc2` or `HexNAc(4)Hex(5)NeuAc(2)`.
4. Choose the proteins, then press "Search".

A glycan that is not in the list is not found, and a similar one may take its place. Choose the list that fits your sample.

The other settings are those of the [peptide search](peptide-search.md).

## Results

- **Peptide q, %** and **Glycan q, %** are two separate shares of wrong matches. The limit you set holds for each of them.
- **Glycan** is a composition: it says how many hexoses, not which ones or how they are linked. "+1 possible" means that another composition explains the spectrum about as well. Point at it to read which.
- **Site** is the place in the peptide, with what says so:
  - "by rule": only one asparagine follows N-X-S/T. The rule gives the site, not the spectrum.
  - "4 ions": several places were possible, and four fragments point to this one.
  - "open": the spectrum does not tell. You see all the places that remain.

HCD spectra often leave the site open, because the glycan falls off the fragments. EThcD spectra keep it.

"CSV" saves the table on screen, "JSON" the whole answer.

## What it does not do

- O-glycans.
- Two glycans on one peptide. The search may give their sum as one composition.
- Spectra without marker ions of the sugars (m/z 138 and 204), such as CID and ETciD.
- Sulfate, phosphate and metal adducts, unless your list has them.

## How well it works

We compared it with published results on three files it had never seen, from yeast, mouse liver and human serum.

- Peptides: the same as the other program in at least 99.7% of the spectra that both explain (yeast and liver).
- Compositions: the same in 100% (yeast), 96% (liver) and 95% (serum). We had asked for 97% in liver, so check the compositions that matter. The usual doubt is one NeuGc against a hexose with a fucose, or one NeuAc against two fucoses, when the instrument picked an isotope and not the first peak.
- Spectra: it accepts 94% (yeast) and 64% (liver) of the spectra that the other program explains, and others that the other program leaves out. A glycopeptide that is missing here may still be in the sample.
- Sites: with every asparagine allowed, the ions chose 145 sites and all of them follow N-X-S/T.

It was tested on Orbitrap data only.

From the command line:

```
mzlab-cli search glycopeptides run.raw --fasta human.fasta.gz --glycans human --format csv
```

See the [command reference](../cli/ref-search.md).
