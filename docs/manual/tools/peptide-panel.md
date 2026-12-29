# Peptide panels (SRM and PRM)

"Peptide panel" measures the peptides of a list in the runs you have open. Open the runs, then find it from the search box (Ctrl/⌘+K).

1. "Peptide list…" takes a CSV with one row for each transition. "Example" saves a small one to fill in.
2. "Calibration…" is optional: a CSV with the name of each calibration run and its amount.
3. "Measure" reads the runs. A tick beside each run, under "Runs", leaves it in or out.

## The list

| Column | Needed | Meaning |
|---|---|---|
| `peptide` | yes | the peptide in [ProForma](peptide.md), such as `AGLTSVEK` |
| `charge` | yes | charge of the precursor |
| `ion` | yes | `y7`, `b3`, `y7^2` for two charges, `y4-H3PO4` for a loss |
| `rt`, `window` | no | expected time and width of the window, minutes |
| `quantifier` | no | `1` on the ions to quantify with. With none marked, all of them count |
| `amount` | no | amount of the labelled peptide added to each run |
| `q1`, `q3` | no | the m/z of the method, when they are not the computed ones |

To use a labelled standard, write the same peptide twice, once with its label: `AGLTSVEK[Label:13C(6)15N(2)]`. The two are measured between the same two times, and the labelled one is the standard.

## The result

Each row is a peptide and each column a run. "Show" switches between the amount, the ratio to the standard and the area.

- With calibration runs, the amount is read on a line fitted to them. Choose a value to see the range and R² of the line.
- Without them, the amount is the ratio times the `amount` of the labelled peptide.
- Choose a value to see its ions, with the area, the S/N and how far the share of each ion is from its reference.

A red "!" marks a doubt, and its tooltip says which one. Common ones:

| Doubt | What to check |
|---|---|
| ion too high | another compound may add to that transition |
| ion missing | the ion should be there, judging from the others |
| another peak is almost as good | mzLab may have chosen the wrong peak: narrow the window |
| few points across the peak | the cycle is too slow for the peak |
| below the calibration | the amount is outside the range of your standards |

mzLab removes nothing because of a doubt. "Different shape" and the doubts on shares come up only when the difference is larger than the number of ions explains. In a weak peak at the level of the background, "different shape" often means that part of the signal is not your peptide.

"CSV" saves every ion of every run. Its column `counted` is the number of ions in the peak, empty when the trace does not show the size of one ion.

## What was compared

The areas and the ratios were compared with public data that their authors had integrated in Skyline. On a QTRAP 5500 set, 99% of the areas were within 20%. On a TSQ Altis set the figure was 85%: its peaks have a wide foot, and the two programs do not always cut it at the same place. Thirteen PRM runs of four studies were compared too. mzLab chose the same peak for 132 of 135 peptides, and 39 of 41 ratios to the labelled standard were within 15%. PRM areas of the two programs are not comparable when the scans are saved as profiles, because mzLab takes the tallest point of an ion and Skyline adds the points of its profile.

The window does not draw the peaks. To look at them, use the MRM panel or an extracted chromatogram.

From the command line, `mzlab-cli quant peptides --targets list.csv *.mzML` gives the same numbers as JSON, and `--format csv` as a table. See the [command reference](../cli/ref-quant.md).
