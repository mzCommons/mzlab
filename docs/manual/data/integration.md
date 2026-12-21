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

The table icon in the panel header opens the integrations: file, RT, area, height, S/N and, for standards, the concentration read from the file name. "Download" saves it as an Excel file (.xlsx) for kinetics or calibration curves.

Every area is computed on the raw signal, whatever smoothing the plot shows. Ctrl/⌘+Z undoes the last integration.
