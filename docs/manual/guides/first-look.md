# First look at a run

Goal: open the files of one analysis and understand what they hold, before you extract or integrate anything.

1. Open the [site](https://mzcommons.github.io/mzlab/) or the [desktop app](../start/open.md). To follow along with sample data, choose **Try example files** and then **Full Scan**. Wait for five files to load, then go to step 3.
2. If you have your own files, drop them onto the window or click **browse**. For an Agilent `.D` folder, choose **Open folder**. For SCIEX `.wiff` files, include the matching `.wiff.scan` files. See [File formats](../files/formats.md) and [Load your files](../start/load.md).
3. Find your files in the [Files panel](../start/workspace.md). On a narrow screen, select **Files (5)** to open it. The number reflects how many files you loaded. Files are grouped by acquisition mode. In the Full Scan example, leave one file ticked, then tick a second file to compare their traces.
4. Look at the chromatogram. The TIC shows everything that reached the detector, the BPC the most intense ion at each moment. Overlay the files to see whether they behave alike ([Chromatograms](../data/chromatograms.md)).
5. Open a spectrum. Click the chromatogram at a time of interest: the spectrum of that scan appears. Drag over a range to average it ([Mass spectra](../data/spectra.md)).
6. Press **Ctrl+K** (**⌘+K** on Mac), type `method` and choose **Acquisition method**. Check the ionisation mode and scan ranges, then press **Esc** to return to the plots. See [Method and file details](../data/method.md).

You now know which experiments the files contain and where the interesting times are. Next: [Find a compound](find-compound.md) or, for MRM files, [Quantify with MRM](quantify-mrm.md).
