# Glycopeptide search (`glycopeptide-search/1`)

Engine: `crates/mzlab-core/src/pepsearch/glyco.rs` and `glyco/`. It finds the N-glycopeptides of a FASTA file and a list of compositions in the MS2 spectra of a data-dependent run. It answers three questions one by one: which peptide, which composition, which asparagine. Digestion, decoy peptides, masses and spectra are those of the [peptide search](peptide-search.md); the compositions are those of [glycan.md](glycan.md).

| File | What |
|---|---|
| `composition.rs` | the lists of compositions, what a Y ion keeps, the decoy compositions |
| `matching.rs` | the readings of a spectrum: marker ions, peptide, composition |
| `calibration.rs` | the mass error of the run, which chooses between compositions of nearly the same mass |
| `site.rs` | which asparagine the ions choose |
| `route.rs`, `table.rs` | the answer (`docs/schemi/glycopeptide-search-1.json`), its two CSV tables |

`MODEL` names the rules below. Change it when a rule, a default or the score changes. All needs the feature `ms2annot` of `mzlab-core`.

## Where it runs
It is `peptide_search` with `of=glycopeptides` in the request, so it runs wherever the peptide search does and with the same progress, stop and CSV: `lr_pepsearch` in the app, the `pepsearch` `.wasm` in the site. The CLI and MCP have a command of their own, `search glycopeptides`. In the page it is «Look for: N-glycopeptides» in the «Peptide search» window.

More in the request: `glycans` (`human`, `mammal` or the text of a list), `motif` (`NXS/T`, `NXS/T/C`, `N`). Other defaults than the peptide search: length 6-40, charges 2-6, isotopes 3, depth 12, series `b,c,y,z.` (c and z are used only in spectra made with electrons).

Tests: `glyco/tests.rs`, `glycopeptide_search_cmd_tests.rs`, `parity_pepsearch.rs` (app = core), `tests/test_pepsearch_wasm.py` (site = CLI, schema), `e2e_peptide_search.py`. The run is invented: `tests/glycopepsearch_data.py` writes it, and `true.json` says what each scan is.

## Rules
- Compositions: `human` and `mammal` are made by rule (high mannose, hybrid and complex up to five arms; `mammal` has NeuGc too). A list has one composition on each line; Fuc is dHex; `%` and `#` open a comment. The answer keeps the SHA-256 of the names.
- Sites: N-X-S/T, X not proline, read in the protein, so the residues after the peptide count. `motif=N` takes every asparagine: use it to test the sites, not to find more.
- A spectrum is read only if it shows two HexNAc marker ions or more. NeuAc and NeuGc ions must agree with the composition when they are strong or absent.
- Isotope peaks are joined before the tallest peaks are chosen. Marker ions do not count for the peptide.
- A composition needs two ions of the core. Its score is the binomial of the Y ions, that of the peptide the binomial of b, y, c and z ions, both as in the peptide search.
- Mass error: the sure matches of the run give its middle and width. A reading more than 5 widths away is out, the others pay for their distance. This separates NeuAc1 from dHex2 one 13C away, as far as the instrument does.
- Decoys: the peptide reversed, and a composition with the same core whose mass and ions beyond the core are 1 to 30 Da more. If the core moved too, a wrong composition on the right peptide would never look like a decoy.
- `peptide_q` and `glycan_q` are two error rates. A match is listed when both are inside `q`. They are never joined into one number.
- `composition`: `open` when others score within 3.0 of the match, and they are listed. `single` says only that no other composition **of the list** is near.
- `site`: `rule` when one asparagine only follows the motif: no ion was asked. `ions` when three ions or more speak for this site beyond those for any other, one of them at least with a part of the glycan. Otherwise `open`, with the sites that remain. A b or y ion without the glycan is no proof: it has just lost it.

Not covered: O-glycopeptides; two glycans on one peptide (their sum may be given as one composition); the structure and the linkages; spectra without marker ions (ETciD, CID); the HCD and EThcD spectra of one precursor taken together; adducts, sulfate and phosphate when they are not in the list; the abundance.

## How it was checked
Public runs, read outside the repository, with totals only. Three files were used to choose the rules: yeast mix2-1 (PXD005565), mouse heart 4 (PXD005413), human serum file B of the HUPO glycoproteomics study (PXD024101). The limits were written before the other files were opened, and no rule was changed after.

Comparisons: the published results of pGlyco 2 (10.1038/s41467-017-00535-2) for yeast and mouse; for serum, the spectra on which three teams or more of the study gave the same answer (10.1038/s41592-021-01309-x). Neither is the truth: they are other programs.

Controls at 1 % asked: proteins of *Arabidopsis* added to the FASTA, and compositions the sample cannot make (mammal glycans in yeast, a pentose in mouse). Sites: every asparagine offered with `motif=N`, on peptides with two or more; the true one is that of the sequon.

| Limit, written before | Yeast mix2-2 (PXD005565) | Mouse liver 4 (PXD005553) | Human serum file A (PXD024101) |
|---|---|---|---|
| foreign proteins at most 1.5 % | 0.5 % | 0 | not measured |
| impossible compositions at most 2 % | 0.4 % | 0.4 % | not measured |
| same peptide as pGlyco 2, at least 99 % of the common spectra | 100 % of 668 | 99.7 % of 2,150 | |
| same peptide and composition, at least 97 % | 100 % | **95.9 %: failed** | |
| at least 75 % of the spectra of pGlyco 2 | 94 % (668 of 713) | **64 %: failed** (2,150 of 3,364) | |
| same answer as three teams or more, at least 95 % | | | **94.9 %: failed** (131 of 138) |
| sites chosen by the ions, at most 1 % wrong | 0 of 55 | 0 of 90 | none chosen |

In all, 1,321 spectra passed here in yeast and 2,608 in liver.

Two failures are of the composition, not of the peptide, and `composition` said `single` for almost all of them: **`single` is not a proof**.
- Liver: 73 of the 89 differences are one NeuGc here against Hex1dHex1 there. Their masses are one 13C apart, less 0.017 Da. The spectra show NeuGc ions, but the answers differ in how many NeuGc there are, and the ions do not count them. Which program is right is not known.
- Serum: NeuAc1 against dHex2, with the 13C of the precursor off by one or two.

The third is of completeness: 616 more liver spectra of pGlyco 2 have a match here that does not pass 1 %, the others have none.

When the composition matters, look at the isotope pattern of the precursor in the survey scan. The search does not.

The 5,485 ETciD spectra of the serum file gave no match at all: they have no marker ions.

Seen in the files used to choose the rules:
- 167 sites chosen by the ions with every asparagine offered, none wrong. 1,197 others stayed open: collisions strip the glycan from b and y ions, so most HCD spectra do not choose.
- The first decoy compositions moved the core too. They let 4.3 % of impossible glycans into yeast at 1 % asked; the ones above 0.7 %.
- Serum gives few peptide ions at low collision energy: about half of the spectra the teams name have the same best answer here, a quarter pass 1 %.

Time, 4 threads: 69,771 spectra against the yeast proteome (61,024 peptides with a site) and 640 compositions, 24 s and 890 MB.

Not measured: instruments other than Orbitraps, enzymes other than trypsin, plants and insects, enriched sulfated or phosphorylated glycans, sites against synthetic glycopeptides.
