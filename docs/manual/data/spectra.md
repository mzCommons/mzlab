# Mass spectra

The spectrum panel shows the ions present at the time chosen on the chromatogram, or their average over a dragged range. m/z runs across, intensity up. The panel title gives the time and the file.

![Spectrum of one scan with the peak labels](../img/spectrum.png)

## Reading and zooming

Hover a peak to read its m/z and intensity; a click copies the m/z. Drag to zoom into an m/z range, double click to go back. A double click (or double tap) on the numbers of one axis puts back that axis only.

## Right click on a peak

- Extract its XIC, or add it to an existing XIC panel.
- Annotate it.
- "Isotope pattern of formula…": compare the peak with the pattern of a formula you propose (circles mark M, M+1, M+2 and so on).
- "Search contaminant lists…": look the m/z up in the [known contaminants](../tools/contaminants.md).

## Options

- Overlay the files: the spectra of all visible files. By default the spectrum shows one file at a time, because many overlaid spectra are hard to read.
- MS1 / MS² and precursor, for product ion and data-dependent files.
- Background: subtract a background spectrum, from another time range or from the blank.
- Range: an m/z range to show; empty means everything.

The spectrum shows the data; naming a compound from it is your decision. At unit resolution an m/z is a candidate, not an identification.
