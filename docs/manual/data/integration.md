# Peak integration

You integrate on an XIC, an MRM trace or a UV trace at one wavelength ([XWC](uv.md)). The TIC, the BPC and the total UV trace cannot be integrated, because they sum many compounds.

## Automatic

Click the automatic integration icon in the panel bar, or right-click the plot and choose "Integrate: automatic" under "More panel actions" if the menu is long.

- In an MRM or SIM panel with fixed targets, click the peak on the trace you want. mzLab picks the nearest trace. There is no trace selector.
- In an XIC with several traces, use the selector beside the icons to integrate the clicked trace, all traces or one file. Then click the peak. For a single trace, just click the peak.

Drag the two bars to adjust the proposed peak edges.

![An XIC peak integrated: the two edge bars and the area above the peak](../img/integration.png)

## Manual

Choose the manual integration icon and drag over the interval. In MRM panels no icon is needed: a drag integrates one transition in every visible file, in the same window ([MRM transitions](mrm.md)).

## Where the area starts

A peak is measured from its base: the straight line between its two edges. The background under it, chemical noise in a mass trace or solvent in a UV trace, is no part of the area. The table names the baseline of each peak.

To change it for one peak, press B on it, or right click and choose "Baseline…": the line between the edges, zero, or a line you set. On an MRM or SIM peak, click the dot at one of its edges instead and choose "Follow the curve", "To zero" or "Manual". To change it for every new peak, choose it under "New integrations" in the peak detection settings. Peaks you had already integrated keep their numbers.

## Signal-to-noise

The table always has an "S/N" column, with the noise measured on the whole trace. On a UV or analog trace the height is the one above the line between the edges and the noise the one between close points, so a baseline that drifts does not count. To measure it on a stretch you choose:

1. Tick "S/N" above the table. The column "S/N (noise zone)" appears.
2. Press "choose the noise zone" on a row, then drag over a stretch without peaks on the plot. A gray band marks it.
3. The zone belongs to that file. To use it for all, right click on the integrated peak and choose "More panel actions ▸ Share noise region across trace files".

This S/N is the peak height above the baseline divided by the standard deviation of the residuals around a straight line fitted in the zone, so a drift is not counted as noise.

The peak-to-peak definition gives other values. State in your report which definition you used.

## The table of areas

After the first integration the "Integrations" table appears below the panels: file, RT, area, height, S/N and, for standards, the concentration. The xlsx button saves it for Excel, "Download CSV" as text, and "Copy table" puts it on the clipboard. Options add the chromatographic parameters and the peak quality measures. For GC-MS files, choosing an alkane run in the [library search](../hr/libraries.md#gc-ms-ei-spectra) adds the retention index in a column "RI".

## Calibration line

With at least two files marked as Standard with a concentration, "Calibration" above the table opens a window that fits a linear or quadratic line, with a weight (1/x, 1/x² and others), through zero or not, on area or height, and with an internal standard if you have one. It shows the equation, R², LOD and LOQ, the accuracy of each standard and the amount in each sample. A result outside the range of the standards is marked. The ICH limits come from the scatter of the points around the line; with a weight, from the scatter at the lowest standard. A warning says when they are not reliable, for example with very few standards. To leave a standard out you must write the reason, which goes in the log of the Excel file.

Under each line, mzLab counts the standards and the QC samples whose calculated amount is close to the nominal one: within 15%, or 20% for the lowest standard, as in the ICH M10 guideline. A standard you left out counts as outside. The same line gives the bias and the spread (CV) of the QCs, the signal of the worst blank as a percentage of the lowest standard, and the spread of the internal standard. A high value does not change the result: you decide if the batch is good.

If the files come from several batches, write the batch of each file in the "Batch" column of the sample table (button "Columns"). The "Batches" menu then lets you fit one line for all, or one for each batch with its own standards. Choose one line each when the response of the instrument changed between batches. A batch without standards gets no amounts. "QC across batches" compares the QCs of the same level in all the batches.

For recovery, open "Spiked samples". Choose the file of the matrix with a known amount added, type that amount, and choose the file of the same matrix without it. Both files must be open, integrated and not standards. Under each line, mzLab then shows the recovery: the amount found minus the amount in the matrix, over the amount added. It gives no pass or fail.

Three signs point to a signal you cannot trust. mzLab shows a message for each and keeps every amount:

- **The highest standard reads low.** mzLab fits a straight line to the other standards and reads the highest one on it. Below 85%, the detector may be saturated, or the analyte may add to the signal of the internal standard. Leave that standard out, or choose a quadratic line. This check needs a linear fit and at least three levels below the highest.
- **The blank is high.** Its signal is more than 20% of the lowest standard.
- **The ion ratio is off.** With "Ion ratio" on in the "Integrations" table, mzLab counts the amounts whose [ion ratio](mrm.md) is within ±40% of the one in the standards. A result outside it may have another compound under the peak, or a quantifier that is saturated while the qualifier is not. Amounts below the lowest standard are not counted. The message goes with the quantifier: for MRM transitions, for SIM ions whose quantifier has "quant" in its name or shares its name with the qualifier, and for a table of `quant targets`.

A sample that saturates the detector can still read inside the range of the standards. Without a qualifier, mzLab cannot tell: dilute the sample and measure it again.

"Carry-over in the blanks after each file" measures the area left in each blank as a percentage of the injection before it.

Every area is computed on the raw signal, whatever smoothing the plot shows. Ctrl/⌘+Z undoes the last integration.
