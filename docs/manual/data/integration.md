# Peak integration

You integrate on an XIC or an MRM trace. The TIC, the BPC and PDA traces cannot be integrated, because they sum many compounds.

## Automatic

Click the automatic integration icon in the panel bar, or right click and choose "More panel actions ▸ Integrate: automatic". A menu appears next to the icons: the trace you click, all traces, or one file. Then click the peak. mzLab proposes the edges; drag the bars to move them.

![An XIC peak integrated: the two edge bars and the area above the peak](../img/integration.png)

## Manual

Choose the manual integration icon and drag over the interval. In MRM panels no icon is needed: a drag integrates one transition in every visible file, in the same window ([MRM transitions](mrm.md)).

## Signal-to-noise

The table always has an "S/N" column, with the noise measured on the whole trace. To measure it on a stretch you choose:

1. Tick "S/N" above the table. The column "S/N (noise zone)" appears.
2. Press "choose the noise zone" on a row, then drag over a stretch without peaks on the plot. A gray band marks it.
3. The zone belongs to that file. To use it for all, right click on the integrated peak and choose "More panel actions ▸ Share noise region across trace files".

This S/N is the peak height above the baseline divided by the standard deviation of the residuals around a straight line fitted in the zone, so a drift is not counted as noise.

This is not the peak-to-peak definition. Compare S/N values only when they use the same definition, and state the one you used in your report.

## The table of areas

After the first integration the "Manual integrations" table appears below the panels: file, RT, area, height, S/N and, for standards, the concentration. The xlsx button saves it for Excel, "Download CSV" as text, and "Copy table" puts it on the clipboard. Options add the chromatographic parameters and the peak quality measures.

Type a name in the Name column and press Enter: the same peak gets it in every file. Alt+Enter names it in that file only. When you change a window that "Integrate peaks in all selected files" found, its Origin changes from "Automatic" to "Drawn".

## Calibration line

With at least two files marked as Standard with a concentration, "Calibration line from the standards of the sample table" opens the Calibration window. It fits a linear or quadratic line, with a weight (1/x, 1/x² and others), through zero or not, on area or height, and with an internal standard if you have one. It shows the equation, R², LOD and LOQ, the accuracy of each standard and the amount in each sample. A result outside the range of the standards is marked. To leave a standard out you must write the reason, which goes in the log of the Excel file. mzLab keeps these choices with your work: they stay when you correct a peak or reload the page.

"Carry-over in the blanks after each file" measures the area left in each blank as a percentage of the injection before it.

Every area is computed on the raw signal, whatever smoothing the plot shows. Ctrl/⌘+Z undoes the last integration.
