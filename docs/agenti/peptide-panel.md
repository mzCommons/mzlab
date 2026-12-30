# Targeted peptide panels

Engine: `crates/mzlab-core/src/peptide_panel.rs` and `peptide_panel/`. It reads a list of transitions, finds one peak for each peptide in an SRM or PRM run, and measures every transition between the same two times. The masses come from the peptide engine (`peptide.md`).

`route.rs` answers with `peptide-panel/1` (`docs/schemi/peptide-panel-1.json`) or CSV, the same bytes in `mzlab-cli quant peptides`, its MCP tool, the app (`rpc_lr.rs`) and the site (POST `api/peptide_panel`, op `lr_peptide_panel`). The page is `mzlab/web/peptide-panel.js`, in the reference window, opened from Search.

The work has two halves, so that the engine `.wasm` does not carry the tables of the peptides. `Session::request` lists the precursors and products; `target_traces::answer` reads them in a run and gives the traces as bytes; `Session::add` measures them and keeps only the results. In the site the first half is in the engine and the second in the lazy module `peppanel` (`rust-peptide-panel.js` joins them).

| File | What |
|---|---|
| `list.rs` | the list, the light and labelled pairs |
| `../target_traces.rs` | the traces of a run: its SRM chromatograms, or built from the MS2 scans |
| `traces.rs` | the trace of each transition among them |
| `pick.rs` | the peak of a peptide and its limits |
| `measure.rs`, `shares.rs` | areas, ratio to the standard, flags |
| `chance.rs` | the size of one ion in a trace, and what chance alone explains |
| `curve.rs` | ratio to amount with `calib::fit`, and whether it is inside the standards |
| `route.rs`, `route/out.rs` | the request, the runs, the JSON and the CSV |

## The list
CSV with a header. `peptide` (ProForma), `charge` and `ion` (`y7`, `y7^2`, `y7-H3PO4`) are needed. Optional: `rt` and `window` (min, whole width), `quantifier`, `amount` (of the labelled standard), `q1`, `q3` (a shifted value of the method, used only to find the trace). A row that cannot be used is `err.peptidePanel.row` with its line and the reason.

Two peptides are light and labelled versions of one when residues, charge and modified sites are the same once every isotope is read as its element. A label written only as a mass (`K[+8.0142]`) is not recognised. The most labelled version is the standard. A peptide with an open site (`[Phospho]?`) is refused.

## Rules we chose
- **Peak**: each transition with a peak within half a width of the same time adds the logarithm of its signal over noise, up to 3. A transition of the analyte counts half of one of the standard. The highest sum wins. So a very tall foreign peak in one transition does not win over several that agree.
- **Limits**: those of the leading transition, cut where it is down to 1 % of its height. The same for all transitions, light and labelled.
- **Area**: counts x s above a straight line between the background at the two ends.
- **Ratio**: summed areas of the transitions found in both versions, the quantifiers when the list names some. `clean` leaves out the flagged ones. Nothing is dropped from `value`.
- **Share**: each transition is compared with the labelled standard of the same run, or with the runs of a pure standard (`Shares::of`). The scale is the median, so one interference among three or more is named (`ShareHigh`, `ShareLow`). With two transitions both are `ShareUnclear`.
- **Chance**: a flag on shape, share, shift or a missing ion needs two things: the difference is over its limit, and over 3 times what the number of ions and the noise explain. The size of one ion comes from the trace: the step between its values when they lie on a ladder, else the middle height of the points alone between two zeros, else unknown, and then only the noise counts. `counted` gives the ions of each peak. Areas, ratios and peaks do not depend on it.
- **Missing**: under the noise limit where the other transitions say twice that limit.
- **PRM**: a scan counts for a peptide when its isolation window holds the precursor. The intensity is the tallest centroid within the ppm given.
- Defaults are in `Params`. A flag never removes a value.

## How it was checked
Public sets of PRIDE that the authors integrated in Skyline, compared with `tools/peptide_skyline.py`. The limits were written in #8900 before the held-out sets were opened. Compared: transitions over 5 times the noise. The first set was used to choose the rule of the 1 %.

| Set | Same peak | Area: median difference, within 20 % | Ratio: median difference, within 15 % |
|---|---|---|---|
| Limits | 97 % | 5 %, 90 % | 5 %, 90 % |
| PXD035159, 48 h, QTRAP 5500, 6 runs (development) | 98.7 % | 1.5 %, 99.1 % | 1.0 %, 99.1 % |
| PXD035159, 72 h, 6 runs (held out) | 98.7 % | 1.0 %, 99.1 % | 0.7 %, 98.7 % |
| PXD072595, TSQ Altis Plus, 9 calibrator runs (held out) | 99.1 % | 0.6 %, **85.1 %** | 0.7 %, **88.2 %** |
| PXD052971, Q Exactive, PRM, 1 run (held out) | 18 of 18 | **64 %, 0 %** | **7.0 %, 5 of 6** |

Twelve more PRM runs, with the areas after one common factor for each run:

| Set | Same peak | Area: median difference, within 20 % | Ratio: median difference, within 15 % |
|---|---|---|---|
| PXD060874, Orbitrap Fusion Lumos, 6 runs | 40 of 42 | 1.2 %, 92 % | no pair with both versions |
| PXD044766, Orbitrap Exploris 480, 3 calibrators and 1 sample | 64 of 64 | 4 %, **66 %** | 3.4 %, 24 of 25 |
| PXD076154, Orbitrap Fusion Lumos, 2 runs | 10 of 10 | 5.0 %, **84 %** | **6.2 %**, 10 of 10 |

The bold values miss the limit:
- **TSQ Altis**: the peaks have a wide foot in front, and the two programs do not always cut it in the same place. For the standards whose limits agree within 0.1 min, 99.7 % of the areas are within 20 %. The ratios that differ belong to light peptides under a tenth of the standard.
- **PRM areas**: mzLab takes the tallest centroid, Skyline sums the profile points. The areas differ by one common factor (0.36). Without it, 95 % are within 20 %. Do not mix areas of the two programs.
- **PXD044766**: the factor is 0.26 for the peptides scanned at one resolution and 0.39 for the others, because a profile peak has fewer points at low resolution. With one factor for each peptide 93 % of the areas are within 20 %. The ratios, from pairs scanned alike, do not change.
- **PXD076154**: with one factor for each peptide 91 % of the areas are within 20 %. The ratios are lower than those of the authors, by 6 % in the middle.
- **PRM ratios of PXD052971**: six pairs only. One of the 19 peptides has no peak in mzLab.

The flags were chosen on the 48 h set with its peaks made weaker: each ion was kept with a probability from 1/3 to 1/100.

| Check | Limit | Before | Now |
|---|---|---|---|
| Thinned to 1/100: transitions clean at full signal that get `Shape` | 2 % | 27 % | 1.5 % |
| The same, each share flag | 2 % | 1.6 % | 0.2 % |
| Thinned: one transition doubled, 100 ions or more | found in 90 % | | 96 to 100 % |
| 72 h (held out): share flags on transitions with 1,000 ions or more | the same | 27 | 27 |
| TSQ Altis (held out): `Shape` on the light transitions of the two lowest calibrators | 10 % | 82 % | **76 %** |

The last row misses its limit, and the rule was not changed after it. Many of those peaks have hundreds of ions, so chance does not explain their shape: at that level the background of the sample is as high as the peptide.

## Limits
- `Shape` marks many weak peaks in a complex sample (table above). It says that the peak is not only the peptide, not that the area is useless.
- When two peaks are nearly as good, `SecondPeak` says so. In PXD035159 one peptide differs in all the runs, and the authors' own choice changes from run to run.
- No retention time alignment: the window of the list must hold the peak.
- No confidence interval of an amount.
