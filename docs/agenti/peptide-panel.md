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
- **Missing**: under the noise limit where the other transitions say twice that limit.
- **PRM**: a scan counts for a peptide when its isolation window holds the precursor. The intensity is the tallest centroid within the ppm given.
- Defaults are in `Params`. A flag never removes a value.

## How it was checked
Three public sets of PRIDE that the authors integrated in Skyline. The limits were written in #8900 before the held-out sets were opened. Compared: transitions over 5 times the noise. The first set was used to choose the rule of the 1 %.

| Set | Same peak | Area: median difference, within 20 % | Ratio: median difference, within 15 % |
|---|---|---|---|
| Limits | 97 % | 5 %, 90 % | 5 %, 90 % |
| PXD035159, 48 h, QTRAP 5500, 6 runs (development) | 98.7 % | 1.5 %, 99.1 % | 1.0 %, 99.1 % |
| PXD035159, 72 h, 6 runs (held out) | 98.7 % | 1.0 %, 99.1 % | 0.7 %, 98.7 % |
| PXD072595, TSQ Altis Plus, 9 calibrator runs (held out) | 99.1 % | 0.6 %, **85.1 %** | 0.7 %, **88.2 %** |
| PXD052971, Q Exactive, PRM, 1 run (held out) | 18 of 18 | **64 %, 0 %** | **7.0 %, 5 of 6** |

The bold values miss the limit:
- **TSQ Altis**: the peaks have a wide foot in front, and the two programs do not always cut it in the same place. For the standards whose limits agree within 0.1 min, 99.7 % of the areas are within 20 %. The ratios that differ belong to light peptides under a tenth of the standard.
- **PRM areas**: mzLab takes the tallest centroid, Skyline sums the profile points. The areas differ by one common factor (0.36). Without it, 95 % are within 20 %. Do not mix areas of the two programs.
- **PRM ratios**: six pairs only, too few to conclude. One of the 19 peptides has no peak in mzLab.

## Limits
- In traces with few ions the noise between the peaks is nearly zero, so the signal over noise looks high and `Shape` and share flags come up for chance reasons. On the TSQ Altis set `Shape` marks 82 % of the light transitions found at the two lowest calibrators and 28 % at the highest. The number of ions is not used yet.
- When two peaks are nearly as good, `SecondPeak` says so. In PXD035159 one peptide differs in all the runs, and the authors' own choice changes from run to run.
- No retention time alignment: the window of the list must hold the peak.
- No confidence interval of an amount.
