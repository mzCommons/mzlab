# Extracted ions (XIC)

An XIC is the chromatogram of one m/z: it shows when that ion leaves the column. Peaks are integrated on XICs, not on the TIC.

![An XIC panel extracted from a spectrum peak](../img/xic.png)

## Extract an ion

- From a spectrum: right click on a peak, then "Extract XIC".
- From the toolbar: "XIC", then type an m/z window (from … to …) or a neutral formula with its adduct. From a formula mzLab computes the m/z of the adduct and puts the window around it; you can edit it in "Range".
- From the map, the calculator or Drawing: the window is the same wherever you open it from.

## The window

At unit resolution the window is about one m/z unit wide (n − 0.2 to n + 0.8 by default, the same unit cell that makes the peak in the spectrum), because that is what the instrument resolves. For high-resolution files the window is set in ppm, in Settings.

## Several ions

More ions can share one panel: a solid line for the first file, dashes for the others. "Split" puts them in separate panels.

Next: [Peak integration](integration.md).
