# Extracted ions (XIC)

An XIC is the chromatogram of one m/z: it shows when that ion leaves the column. Peaks are integrated on XICs, not on the TIC.

![An XIC panel extracted from a spectrum peak](../img/xic.png)

## Extract an ion

- From a spectrum: right click on a peak, then "Extract XIC of m/z …". The "XIC" button of the panel bar asks for an m/z and a tolerance.
- From a chromatogram: "XIC" in the panel bar opens "Extract ion (XIC)…". Type an m/z, a range (`250.8-251.5`), or a neutral formula or compound name with its adduct, and choose the files. From a formula mzLab computes the m/z of the adduct and puts the window around it.
- From an MS² spectrum: click a fragment, then "XIC". The trace uses only the scans of that precursor, and the trace of the precursor in MS1 is drawn with it. Each trace has its own row, drawn to its own maximum (NL), so a weak fragment stays readable; "overlaid" puts them on one scale. Choose another fragment to add it to the same panel. In a DIA file the fragments of an isolation window are drawn alone, because the window is not one ion. `mzlab-cli raw ms2 xic --points` gives the same numbers.
- "Range" in the header of the XIC panel changes the two ends of the window.
- From the map, the calculator or Drawing: the window is the same wherever you open it from.

## The window

At unit resolution the window is about one m/z unit wide (n − 0.2 to n + 0.8 by default, the same unit cell that makes the peak in the spectrum), because that is what the instrument resolves. For high-resolution files the window is set in ppm, in Settings. At the default value (5) it follows the data. On centroid files mzLab measures how far the m/z of the same ion moves from one scan to the next, and takes that, from 5 ppm up to 30 ppm; Orbitrap and FT-ICR files stay at 5 ppm. When the run is too short to measure it, a time-of-flight file gets 20 ppm and other instruments 5 ppm. On profile files the window is the width of the peaks of the file (often 30 to 50 ppm on a time-of-flight instrument). A narrower window cuts part of the signal. The window in use is written with the trace, and a value you set yourself is never changed.

## Several ions

More ions can share one panel: a solid line for the first file, dashes for the others. "Split" puts them in separate panels.

Next: [Peak integration](integration.md).
