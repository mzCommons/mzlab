# Quantify with MRM

Goal: areas and concentrations from triple-quadrupole MRM files, with standards of known concentration.

1. Name the files with the concentration. mzLab reads the concentration of a standard from the file name (for example `std_2.4ppm.mzML` in the example set). Name the standards before loading them.
2. Load the files. Standards, blanks and samples together. The MRM files form their own group in "Files" ([Load your files](../start/load.md)).
3. Open the transitions. "+ MRM transitions" draws the quantifier and the qualifier of the compound for every visible file ([MRM transitions](../data/mrm.md)).
4. Integrate all files at once. Drag over the peak: every visible file (up to 12 when the panel opens) is integrated in the same window, and one Ctrl/⌘+Z undoes the whole drag. Adjust a single file by dragging its bars.
5. Check the noise. Drag a zone without peaks to mark the noise: the S/N column appears for every trace ([Peak integration](../data/integration.md#signal-to-noise)). State the S/N definition in your report.
6. Read the table. "Manual integrations", below the panels, lists file, RT, area, height, S/N and the concentration of each standard.
7. Fit the calibration line. "Calibration line from the standards of the sample table" opens the Calibration window: choose the model and the weight, look at the accuracy of each standard, and read the amount in each sample ([Calibration line](../data/integration.md#calibration-line)).
8. Download. Both the table of areas and the calibration save as Excel files (.xlsx), if you prefer to fit the line in another program.

Areas are always computed on the raw signal, whatever smoothing you chose for the drawing. For many series, [`mzlab-cli`](../cli/index.md) integrates the same traces from a script.

A full walk-through on the example files, with the command-line version and a script for a short video, is in the [MRM tutorial](https://github.com/mzCommons/mzlab/blob/main/docs/users/tutorial-mrm.md).
