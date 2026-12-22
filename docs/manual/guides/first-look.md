# First look at a run

Goal: open the files of one analysis and understand what they hold, before you extract or integrate anything.

1. Open mzLab. Use the [site](https://mzcommons.github.io/mzlab/) or the desktop app ([Open mzLab](../start/open.md)). To try it without your own data, choose "Try example files".
2. Load the files. Drop them anywhere in the window, or click the drop area. mzML, Thermo `.raw`, SCIEX `.wiff` (with its `.wiff.scan`) and Agilent `.D` folders open directly ([File formats](../files/formats.md), [Load your files](../start/load.md)).
3. Read the file list. The "Files" panel groups the files by acquisition mode: Full Scan, SIM, DDA, MRM and others. Each type has its own plots, because mixing them would mislead. Tick or untick a file to show or hide it ([The workspace](../start/workspace.md)).
4. Look at the chromatogram. The TIC shows everything that reached the detector, the BPC the most intense ion at each moment. Overlay the files to see whether they behave alike ([Chromatograms](../data/chromatograms.md)).
5. Open a spectrum. Click the chromatogram at a time of interest: the spectrum of that scan appears. Drag over a range to average it ([Mass spectra](../data/spectra.md)).
6. Check the method. "Method" shows how the file was acquired: ionisation mode, scan ranges, transitions ([Method and file details](../data/method.md)).

You now know which experiments the files contain and where the interesting times are. Next: [Find a compound](find-compound.md) or, for MRM files, [Quantify with MRM](quantify-mrm.md).
