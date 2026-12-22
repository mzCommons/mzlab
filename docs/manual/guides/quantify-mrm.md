# Quantify with MRM

Goal: areas and concentrations from triple-quadrupole MRM files, with standards of known concentration.

1. Name the files with the concentration. mzLab reads the concentration of a standard from the file name (for example `MRM-Std-2.4ppm.mzML` in the example set). Name the standards before loading them.
2. Load the files. Standards, blanks and samples together. The MRM files form their own group in "Files" ([Load your files](../start/load.md)).
3. Show the files. The panel with the quantifier and the qualifier opens by itself, with one file on screen. Tick the box of the MRM group in "Files" to show them all ([MRM transitions](../data/mrm.md)).
4. Integrate all files at once. In the "Transitions" menu leave only the quantifier ticked, then drag over the peak: every visible file (up to 12 when the panel opens) is integrated in the same window. One Ctrl/⌘+Z undoes the whole drag. "Same window on all channels" in the right-click menu adds the qualifier. Adjust a single file by dragging its bars.
5. Check the noise. The S/N of the table uses the whole trace; tick "S/N" to measure it on a zone without peaks that you choose ([Peak integration](../data/integration.md#signal-to-noise)). State the S/N definition in your report.
6. Read the table. "Manual integrations", below the panels, lists file, RT, area, height, S/N and the concentration of each standard. Type a name in the Name column and press Enter: the same peak gets it in every file. Alt+Enter names it in that file only.
7. Fit the calibration line. "Calibration line from the standards of the sample table" opens the Calibration window: choose the model and the weight, look at the accuracy of each standard, and read the amount in each sample ([Calibration line](../data/integration.md#calibration-line)). mzLab keeps these choices with your work: they stay when you correct a peak or reload the page.
8. Download. Both the table of areas and the calibration save as Excel files (.xlsx), if you prefer to fit the line in another program.

Areas are always computed on the raw signal, whatever smoothing you chose for the drawing. For many series, [`mzlab-cli`](../cli/index.md) integrates the same traces from a script.

A full walk-through on the example files, with the command-line version and a script for a short video, is in the [MRM tutorial](https://github.com/mzCommons/mzlab/blob/main/docs/users/tutorial-mrm.md).
