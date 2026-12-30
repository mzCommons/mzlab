# Peptides from DIA runs (`peptide-dia/1`)

Engine: `crates/mzlab-core/src/pepdia.rs` and `pepdia/`. It looks for known precursors in a data-independent run, says how often it is wrong and gives their areas. The precursors come from a spectral library or from a FASTA file. Command `quant dia`, window "DIA peptides" in the site and in the app. MS2 pseudo-spectra of small molecules are another thing: [dia.md](dia.md).

| File | What |
|---|---|
| `assay.rs`, `library.rs` | a precursor with its fragments and those of its decoy; the table of transitions |
| `windows.rs`, `peaks.rs`, `ground.rs` | the isolation windows, the peaks of one window at a time, the work shared among threads |
| `candidates.rs` | the places in time where a precursor may be, and 21 measures of each |
| `first.rs`, `calibrate.rs`, `retention.rs` | what the run is like: m/z errors, peak width, elution times |
| `learn.rs`, `judge.rs` | one score, who wins of a pair, two precursors on the same fragments |
| `measure.rs` | the area of each fragment |
| `free.rs`, `counts.rs`, `choose.rs` | without a library |
| `run.rs`, `together.rs` | the whole extraction; several runs |
| `merged.rs` | several runs without a library: the common library, and the error rates of the first look |
| `proteins.rs` | the protein groups, with `infer` and `lfq` of [proteins.md](proteins.md) |
| `asked.rs`, `route.rs`, `table.rs` | the settings, the answer, the four tables |

Use: `route::extraction(runs, query, known, threads, step)`, which the command, the site and the app call. Inside: `Library::read`, `Routes::peptide_dia(assays, params, step)`, `Routes::peptide_dia_free(database, params, step)`, `together(assays, reports, limit)`. For several runs without a library: each run free, `First::of` on the results, `peptide_dia` on each run with that library, `together`, then `First::rates`. `MODEL` names the rules below. Change it when one of them changes.

## Inputs
- A run with isolation windows that come back 20 times or more: fixed, variable or overlapping, positive mode, high resolution, profile or centroid. Any other run is refused (`err.pepdia.noDia`).
- A library as text with tabs or commas, one line for each fragment, with the column names of OpenSWATH, DIA-NN, Spectronaut or PeakView. Its own decoys are left out: the engine makes them. Entries that cannot be used are counted by reason (`Library::left`).
- Not covered: ion mobility, MS2 at unit resolution, windows that move during the run, labelled samples, neutral losses.

## Rules
- Fragments: b and y, number 3 or more, at most 12 for a precursor and at least 4. An m/z that does not fit its own name is left out.
- Decoy: the sequence reversed with the last residue in its place; a fixed shuffle when that is a peptide of the list. Same mass, same window, same expected time, same fragment names.
- Peaks: the traces are sums of centroids. Profile scans are centroided with a threshold of 1.2 times the noise, not the usual 3. A TOF counts few ions for a fragment, and with 3 a quarter of the precursors of the SCIEX runs had none left.
- The run is read twice. The first look takes a part of the precursors with wide tolerances, and gives the m/z error, the tolerance, the peak width and the curve between the times of the library and those of the run.
- Score: a linear discriminant learned on the run (as mProphet, 10.1038/nmeth.1584). The precursors are in three parts, and each part is scored with weights learned on the other two.
- A precursor competes with its decoy. Error rate: (decoys + 1) / targets among the winners, and the q-value from it.
- Two precursors with the same fragments at the same time are one peptide seen twice. The best keeps the place and the other goes to its next candidate, or away (`Report::shared`).
- Area: between the feet of the shape that the fragments share. The median of the trace outside the peak is taken off. What a fragment has above 1.5 times the shared shape is of another peptide: it is cut and its share is in `Area::cut`.
- Without a library: the b and y ions of all the peptides of a window are counted in every scan, and the best scans of each peptide are its candidates. The fragments are the ones the run shows there, chosen in the same way for a peptide and for its decoy. The expected time comes from the residues, learned on the sure peptides of the same run.
- Several runs: a precursor has one error rate for the experiment, from its best score. Its quantity is the sum of the same 3 fragments in every run, those that follow the others best in all the runs together. A run where it is not accepted has no quantity. Without a library it keeps the higher of two error rates, that of the first look and that with the common library: the second alone is too low, because the library holds only what was found once.
- Proteins: the sequences under the error rate asked, targets and decoys (a decoy has the proteins of its peptide), make the groups of [proteins.md](proteins.md), with its error rate (`protq`), its factors (`normalize`) and its profiles (`common`). The areas are the quantities of the precursors. Only the proteins get the factors: a precursor keeps the quantity as measured.

The number of threads does not change the result.

## Where it runs
- CLI: `quant dia` (`quant_dia_cmd.rs`), schema `docs/schemi/peptide-dia-1.json`.
- Site: `mzlab/web/peptide-dia.js` asks `lr_dia`; `rust-pepsearch.js` starts a worker for each extraction (`pepsearch-worker.js`, `.wasm` `pepdia`). One processor.
- App: `rpc_pepdia.rs`, with all the processors. `lr_pepsearch_at` and `lr_pepsearch_stop` serve this too.
- The CSV tables are made from the JSON answer (`lr_dia_csv`), so saving never reads the runs again. `scan` is the number of the MS2 scan at the top of the peak: the window opens it.

## Tests
`library_tests.rs`, `measure_tests.rs`, `run_tests.rs`, `together_tests.rs`, `proteins_tests.rs`, `route_tests.rs`; `tests/test_pepdia_wasm.py`, `parity_pepdia.rs`, `tests_e2e/e2e_peptide_dia.py`. The two runs in `tests/data/pepdia` are invented; `tests/pepdia_data.py` writes them.

## How it was checked
Public runs, read outside the repository; the numbers are totals. The rules were chosen on five runs. The limits were written in the issue before the other files were opened. The library is that of three species of PXD002952 (46,052 precursors). Other programs: DIA-NN 1.8.1 on the same files with the same library, and the OpenSWATH tables the authors of PXD002952 deposited.

**Orbitrap (PXD028735, Q Exactive HF-X), files not opened before**

| Limit | Result |
|---|---|
| human sample, no library, true error at most 1.5 % at 1 % asked | 1.2 % of 22,031 precursors |
| the same with the library, foreign peptides that share no end with a human protein, at most 1.5 % | 0.6 % (DIA-NN 0.8 %) |
| the same, all the foreign peptides, no limit set | 2.7 % of 11,801 (DIA-NN 2.2 % of 12,079) |
| same peak as DIA-NN, at least 98 % | 99.6 % of 11,345 |
| precursors found, at least 85 % of DIA-NN | 98 % |
| library moved by 60 m/z, at most 0.1 % accepted | none |
| two mixtures, yeast within 0.2 of 1 (log2) | 1.03 with the library, 1.02 without |
| *E. coli* within 0.3 of -2 | -2.15 and -2.15 |
| human precursors wrong by more than 2 times, at most 5 % | 4.8 % and 3.9 % |
| three injections, median CV at most 15 % | **missed**: 20 % and 18 % with the library, 19 % and 20 % without. After each run is divided by its median: 14 %, 16 %, 15 % and 17 % |
| precursors quantified in all three, at least 75 % | 83 % and 77 % with the library, 98 % and 95 % without |
| one thread or four | same result |

True error: proteins of yeast and *E. coli* beside the human ones, combined estimate of Wen et al. 2025, 10.1038/s41592-025-02719-x. Two human runs read together without a library give 1.1 %. The medians of the three injections differ by up to 1.4 times: the amount on the column changes. The quantities of the precursors are not corrected for it, the abundances of the proteins are.

Most of the foreign peptides found with the library differ from a human one in a few residues at one end, and so have half of its fragments. DIA-NN takes them too.

**Proteins, same Orbitrap files.** No limit was written for them before. The error rate of the groups first came out at 4.8 % for 1 % asked, because the decoys found without a library had no protein and did not count. They count now: 1.6 % of 3,049 groups (16 foreign ones).

| Two mixtures, three injections each | Library | FASTA |
|---|---|---|
| yeast minus human, 1 expected (log2) | 1.00 | 1.04 |
| *E. coli* minus human, -2 expected | -2.17 | -2.19 |
| human proteins wrong by more than 2 times | 3.3 % | 1.2 % |
| median CV of the three injections | 9 % | 9 % |
| groups | 4,008 | 4,061 |

`normalize` puts the median precursor at no change. Here the two other species change, so every ratio moves by the same amount: 0.24 with the library, 0.12 without (log2).

**TripleTOF 5600 (PXD002952, HYE124, 32 fixed windows), six files not opened before, with the library**

| Limit | Result |
|---|---|
| precursors found, at least 90 % of OpenSWATH | 101 to 109 % (20,951 to 23,565 a run) |
| same peak as OpenSWATH, at least 98 % | 98.1 to 98.4 % |
| precursors found, at least 85 % of DIA-NN (one run) | 89 % |
| same peak as DIA-NN, at least 98 % (one run) | 99.1 % |
| yeast within 0.2 of 1 (log2) | 0.91 (OpenSWATH 0.95) |
| *E. coli* within 0.3 of -2 | -1.78 (OpenSWATH -1.82) |
| human precursors wrong by more than 2 times, at most 5 % | 0.6 % |
| three injections, median CV at most 15 % | 7 % and 7 % |
| precursors quantified in all three, at least 75 % | **missed by little**: 71 % and 74 % (OpenSWATH 74 % and 76 %, with its alignment) |

The proteins of the same runs: 4,364 groups, yeast 0.89, *E. coli* -1.74, median CV 5 %. Without a library, one run gives 7,151 precursors and another 8,471, in 6 minutes and 2.4 GB each. That is a third of what the library finds: on this instrument use a library.

Time and memory, 4 threads, one Orbitrap run: 13 s and 1.3 GB with the library, 60 s and 1.8 GB with the FASTA file of three species.

## Limits
- A precursor at less than 1 m/z from the edge of its window is accepted less often: 38 % of the library on one run, against 60 % inside.
- In a narrow mixture with few precursors (fewer than about 60 sure ones) the tolerances and the times of the library are not calibrated.
- The index of a profile TOF run is much larger than the file. The SCIEX runs here were first converted to mzML with the centroids of mzLab.
