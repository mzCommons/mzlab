# Peptide search (`peptide-search/1`)

Engine: `crates/mzlab-core/src/pepsearch.rs` and `pepsearch/`. It finds the peptides of a FASTA file in the MS2 spectra of a data-dependent run, and says how often it is wrong. The command is `search peptides`, the window «Peptide search». The masses come from `peptide` ([peptide.md](peptide.md)); nothing is written twice. Peptides with an N-glycan: [glycopeptide-search.md](glycopeptide-search.md).

| File | What |
|---|---|
| `fasta.rs`, `digest.rs` | the proteins, the rules of seven enzymes |
| `database.rs` | each peptide once, by mass, with its decoy |
| `settings.rs`, `masses.rs`, `place.rs` | what is asked, masses as numbers, where variable modifications can go |
| `matching.rs` | the best match of each spectrum |
| `fdr.rs` | error rates of spectra and of peptides |
| `locate.rs` | the chance of each modification site |
| `spectra.rs` | the MS2 scans of an index: which are searched, profile to centroids, resolution |
| `asked.rs`, `route.rs` | the request, its defaults, the answer `peptide-search/1` (`docs/schemi/peptide-search-1.json`) |
| `table.rs` | the two CSV tables, always made from the JSON: a page saves them without another search |

Use: `Fasta::read`, `Database::new`, `Database::search(spectra, threads)`, `confidence(hits)`, `Database::site_chances`. `MODEL` names the rules below. Change it when a rule, a default or the score changes, and save it with each result together with the `Settings`.

## Where it runs
- CLI and MCP: `search peptides FILE --fasta F` (`peptide_search_cmd.rs`). Progress on stderr. Fewer threads give the same bytes.
- App: `lr_pepsearch` {name, fid, query} (`rpc_pepsearch.rs`), with a reader of its own, so the engine goes on answering. `_at` says how far it is, `_stop` ends it, `_csv` makes a table.
- Site: `pepsearch` `.wasm`, in a worker of its own for each search (`rust-pepsearch.js` starts it, `pepsearch-worker.js` runs it): a search takes minutes and hundreds of MB, and both go away with the worker. One thread.
- Page: `peptide-search.js`, a tab of `#refdlg` (`QQQRef.open("psea")`), keys `psea.*`. A closed window does not stop the search. It draws 500 rows; the CSV has all.
- One search at a time: a new one stops the one before (`err.load.cancelled`).
- Tests: `route_tests.rs`, `parity_pepsearch.rs` (app = core), `tests/test_pepsearch_wasm.py` (site = CLI), `e2e_peptide_search.py`. The run is invented: `tests/pepsearch_data.py` writes it.
- Request: `enzyme`, `missed`, `length`, `fixed`, `variable`, `maxvar`, `prec`, `frag`, `isotopes`, `charges`, `series`, `depth`, `minions`, `q`, `decoys`, `format`, `table`. A tolerance that is not given follows the resolution of the run and has `auto: true` in the answer. A run without survey scans (a conversion with MS2 only) takes the resolution of its MS2 scans for the precursor too: give `prec` when the survey was sharper.

## Rules
- FASTA: the accession is the first word. `*` ends a chain. An entry with a character that is not a residue, or with no residue, is left out and named in `damaged`. Entries that are already decoys (`DECOY`, `REV_`, `XXX_`...) are left out and counted: the search makes its own.
- Digestion: both ends are cuts of the enzyme. The first methionine is there or gone. Peptides with B, X or Z are left out and counted. I, L and J are one residue: a peptide lists all the proteins that hold any of the forms.
- Modifications: `Oxidation@M`, `Phospho@S,T,Y`, `Acetyl@protein:N-term`, with the names of the peptide notation. A variable one never goes on a site that has a fixed one. Up to 4 on a peptide.
- Decoy: the peptide reversed, with the residue of the cut left in its place. When that is a peptide of the list, up to 30 fixed shuffles are tried. A peptide with no decoy (`AAAAAAK`) is left out and counted. The modifications follow their residues, so a peptide and its decoy always have the same mass and the same number of forms.
- Score: `-ln(P) + 10 ln(1 + I)`. P is the binomial probability to find as many ions by chance, with the 8 tallest peaks of each 100 m/z; I is the share of their intensity that the ions explain. Only ions inside the measured range count.
- One match for each spectrum, target or decoy. At the same score the decoy wins; then fewer 13C, fewer modifications, the order of the list. `ties` names the other peptides with the same score, `next` is the score of the best other peptide.
- Error rate: (decoys + 1) / targets, equal scores together, and the q-value from it. For peptides, each peptide first competes with its own decoy (Lin et al. 2022, 10.1021/acs.jproteome.2c00282). A peptide here is its sequence: the modifications are not told apart.
- Site chance: the binomial of every way to place the same modifications, each as 1/P over the sum (as the PTM score, 10.1016/j.cell.2006.09.026, and phosphoRS, 10.1021/pr200611n).
- Sites told apart: one ion met by chance is enough to bring the chance to 0.999, so a way the spectrum does not separate from the best one gets the same chance: two sites at 0.5 mean "one of these two". Separated means three ions or more for the best way among those that differ, at least one of them with the modification, plus one for each heavier ion of the other way.
- The lighter ions alone are no proof: an ion that lost its phosphate as HPO3 has the same mass. Two sites side by side differ by two ions only, so they are always a group.

Not covered: half-specific and free digestion, open search, neutral losses of the fragments, two peptides in one spectrum. Proteins, their error rate and their amounts: [proteins.md](proteins.md). Labelled residues with a, c, x or z ions are refused (`err.pepsearch.setting`, `series`).

## How it was checked
Public runs, read outside the repository. The numbers are totals. Other programs: Comet 2024.01 (E-value) and Sage 0.14.7, same FASTA and same settings, error rate computed with the same formula.

Two files were used to choose the score and the defaults: a QE HCD run of human cells (PXD001468) and an LTQ Orbitrap Velos run of yeast with 48 known proteins (PXD001819, ion trap CID). The limits were written before the other files were opened. The first score (the hyperscore of X!Tandem) passed at high resolution and failed on the ion trap run, with 69 % of the spectra of Comet; that run then became one of the two above and another run of the same study took its place.

A second human run had been read with the first score too; nothing was chosen on it. With the final score that run gives 0.9 % and 0.8 %, 99.8 %, and 95 % (24,515 against 25,676).

| Limit | Held-out result |
|---|---|
| error at 1 % asked, at most 1.5 % | human cells: 1.1 % of spectra, 0.8 % of peptides. Yeast, ion trap: 1.3 % and 1.3 % |
| same sequence as Comet, at least 99 % of the common spectra | human cells: 99.7 %. Yeast, ion trap: 99.6 % |
| at least 90 % of the spectra of Comet | human cells: 97 % (19,274 against 19,828). Yeast, ion trap: 105 % (14,445 against 13,701) |
| phosphorylation sites given at 0.95 or more, at most 1 % wrong | third rule: 1 wrong of 1,608 (0.1 %), in 8 libraries. **Two rules before it failed**, see below |

Error measured with foreign proteins (*Arabidopsis*) added to the FASTA: combined estimate of Wen et al. 2025, 10.1038/s41592-025-02719-x.

Sites: synthetic phosphopeptide libraries with a known site (PXD000138, HCD). Counted: spectra with one phosphate, two or more possible sites and a known true one.

| Rule | Sure and wrong, files used to choose it | Sure and wrong, files not opened before |
|---|---|---|
| binomial alone | none in library 1 | 4 of 1,228 in library 10, 7 of 125 in library 5 (5.6 %): failed. Later 97 of 1,192 in library 3 (8 %) |
| two ions, three when all are lighter | 0 of 2,869 (libraries 1 to 6 and 10) | 120 of 5,388 (2.2 %; 7 to 9, 11, 13 to 16): failed. 106 are in library 15, all from lighter ions alone |
| three ions, one with the modification (now) | 0 of 4,175 (all the above) | 1 of 1,608 (20, 25, 30, 40, 50, 70, 80, 90) |

The price: in these last eight libraries 3,800 of 5,408 spectra get a group and not one site. The true site is in the group in all of them but one. Two of the eight, 20 and 70, gave no spectrum to count. The share of single sites changes a lot with the library: 1,080 of 1,508 in number 50, 3 of 299 in number 40.

Time and memory, 4 threads: 58,487 spectra against the human proteome (2.4 million peptides), 17 s and 470 MB.

Not measured: ETD, other enzymes than trypsin, labelled samples, timsTOF, files with unknown charges.
