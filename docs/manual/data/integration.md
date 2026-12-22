# Peak integration

You integrate on an XIC or an MRM trace. The TIC, the BPC and PDA traces cannot be integrated, because they sum many compounds.

## Automatic

Click the automatic integration icon in the panel bar, or right click and choose "Integrate: automatic". First choose the file in the menu next to the icons: the trace you clicked, all files, or one file. mzLab proposes the edges of the peak; drag the bars to move them.

![An XIC peak integrated: the two edge bars and the area above the peak](../img/integration.png)

## Manual

Choose the manual integration icon and drag over the interval. In MRM panels a drag integrates every visible file in the same window.

## Signal-to-noise

S/N is the peak height above the baseline divided by the standard deviation of the residuals around a straight line fitted in a noise zone you choose. Drag a zone without peaks on the plot: the noise is marked once per trace and applies to every file, and the S/N column appears by itself. A drift is not counted as noise.

This is not the peak-to-peak definition. Compare S/N values only when they use the same definition, and state the one you used in your report.

## The table of areas

After the first integration the "Manual integrations" table appears below the panels: file, RT, area, height, S/N and, for standards, the concentration. "Download xlsx" saves it for Excel, "Download CSV" as text, and "Copy table" puts it on the clipboard. Options add the chromatographic parameters and the peak quality measures.

## Calibration line

With at least two files marked as Standard with a concentration, "Calibration line from the standards of the sample table" opens the Calibration window. It fits a linear or quadratic line, with a weight (1/x, 1/x² and others), through zero or not, on area or height, and with an internal standard if you have one. It shows the equation, R², LOD and LOQ, the accuracy of each standard and the amount in each sample. A result outside the range of the standards is marked. To leave a standard out you must write the reason, which goes in the log of the Excel file.

"Carry-over in the blanks after each file" measures the area left in each blank as a percentage of the injection before it.

Every area is computed on the raw signal, whatever smoothing the plot shows. Ctrl/⌘+Z undoes the last integration.
