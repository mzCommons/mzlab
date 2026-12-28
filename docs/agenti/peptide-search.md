# Peptide search (`peptide-search/1`)

Engine: `crates/mzlab-core/src/pepsearch.rs` and `pepsearch/`. It finds the peptides of a FASTA file in the MS2 spectra of a data-dependent run, and says how often it is wrong. No command, page or `.wasm` module uses it yet: they are the next part of #8901, after the peptide command of #8899. The masses come from `peptide` ([peptide.md](peptide.md)); nothing is written twice.

| File | What |
|---|---|
| `fasta.rs`, `digest.rs` | the proteins, the rules of seven enzymes |
| `database.rs` | each peptide once, by mass, with its decoy |
| `settings.rs`, `masses.rs`, `place.rs` | what is asked, masses as numbers, where variable modifications can go |
| `matching.rs` | the best match of each spectrum |
| `fdr.rs` | error rates of spectra and of peptides |
| `locate.rs` | the chance of each modification site |

Use: `Fasta::read`, `Database::new`, `Database::search(spectra, threads)`, `confidence(hits)`, `Database::site_chances`. `MODEL` names the rules below. Change it when a rule, a default or the score changes, and save it with each result together with the `Settings`.

## Rules
- FASTA: the accession is the first word. `*` ends a chain. An entry with a character that is not a residue, or with no residue, is left out and named in `damaged`. Entries that are already decoys (`DECOY`, `REV_`, `XXX_`...) are left out and counted: the search makes its own.
- Digestion: both ends are cuts of the enzyme. The first methionine is there or gone. Peptides with B, X or Z are left out and counted. I, L and J are one residue: a peptide lists all the proteins that hold any of the forms.
- Modifications: `Oxidation@M`, `Phospho@S,T,Y`, `Acetyl@protein:N-term`, with the names of the peptide notation. A variable one never goes on a site that has a fixed one. Up to 4 on a peptide.
- Decoy: the peptide reversed, with the residue of the cut left in its place. When that is a peptide of the list, up to 30 fixed shuffles are tried. A peptide with no decoy (`AAAAAAK`) is left out and counted. The modifications follow their residues, so a peptide and its decoy always have the same mass and the same number of forms.
- Score: `-ln(P) + 10 ln(1 + I)`. P is the binomial probability to find as many ions by chance, with the 8 tallest peaks of each 100 m/z; I is the share of their intensity that the ions explain. Only ions inside the measured range count.
- One match for each spectrum, target or decoy. At the same score the decoy wins; then fewer 13C, fewer modifications, the order of the list. `ties` names the other peptides with the same score, `next` is the score of the best other peptide.
- Error rate: (decoys + 1) / targets, equal scores together, and the q-value from it. For peptides, each peptide first competes with its own decoy (Lin et al. 2022, 10.1021/acs.jproteome.2c00282). A peptide here is its sequence: the modifications are not told apart.
- Site chance: the binomial of every way to place the same modifications, each as 1/P over the sum (as the PTM score, 10.1016/j.cell.2006.09.026, and phosphoRS, 10.1021/pr200611n).

Not covered: half-specific and free digestion, open search, neutral losses of the fragments, two peptides in one spectrum, protein inference and the error rate of proteins, z' ions until #8899 is on main. Labelled residues with a, c, x or z ions are refused (`err.pepsearch.setting`, `series`).

## How it was checked
Public runs, read outside the repository. The numbers are totals. Other programs: Comet 2024.01 (E-value) and Sage 0.14.7, same FASTA and same settings, error rate computed with the same formula.

Two files were used to choose the score and the defaults: a QE HCD run of human cells (PXD001468) and an LTQ Orbitrap Velos run of yeast with 48 known proteins (PXD001819, ion trap CID). The limits were written before the other files were opened. The first score (the hyperscore of X!Tandem) passed at high resolution and failed on the ion trap run, with 69 % of the spectra of Comet; that run then became one of the two above and another run of the same study took its place.

A second human run and the two libraries of the table had been read with the first score too; nothing was chosen on them. With the final score that run gives 0.9 % and 0.8 %, 99.8 %, and 95 % (24,515 against 25,676).

| Limit | Held-out result |
|---|---|
| error at 1 % asked, at most 1.5 % | human cells: 1.1 % of spectra, 0.8 % of peptides. Yeast, ion trap: 1.3 % and 1.3 % |
| same sequence as Comet, at least 99 % of the common spectra | human cells: 99.7 %. Yeast, ion trap: 99.6 % |
| at least 90 % of the spectra of Comet | human cells: 97 % (19,274 against 19,828). Yeast, ion trap: 105 % (14,445 against 13,701) |
| phosphorylation sites given at 0.95 or more, at most 1 % wrong | 4 wrong of 1,228 in one library (0.3 %), **7 of 125 in another (5.6 %): failed** |

Error measured with foreign proteins (*Arabidopsis*) added to the FASTA: combined estimate of Wen et al. 2025, 10.1038/s41592-025-02719-x.

Sites: synthetic phosphopeptide libraries with a known site (PXD000138, HCD). All the wrong ones are one residue away from the true site, in peptides where that neighbour can carry the group too, and their chance was over 0.99. So **a chance over 0.99 is not an error rate of 1 %** when two possible sites touch each other: the binomial counts every peak that is not one of these ions as random noise. phosphoRS on the spectra both programs identify: 1 wrong of 73 and 15 of 896; here 2 of 75 and 3 of 890.

Time and memory, 4 threads: 58,487 spectra against the human proteome (2.4 million peptides), 17 s and 470 MB.

Not measured: ETD, other enzymes than trypsin, labelled samples, timsTOF, files with unknown charges.
