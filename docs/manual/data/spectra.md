# Mass spectra

The spectrum panel shows the ions present at the time chosen on the chromatogram, or their average over a dragged range. m/z runs across, intensity up. The panel title gives the time and the file.

![Spectrum of one scan with the peak labels](../img/spectrum.png)

## Reading and zooming

Hover a peak to read its m/z and intensity; a click copies the m/z. Drag to zoom into an m/z range, double click to go back. A double click (or double tap) on the numbers of one axis puts back that axis only.

## Right click on a peak

- Extract its XIC, or add it to an existing XIC panel.
- Annotate it, copy its value, or measure the distance to another peak.
- "Isotope pattern of formula…": compare the peak with the pattern of a formula you propose (circles mark M, M+1, M+2 and so on).
- "Check contaminant": look the m/z up in the [known contaminants](../tools/contaminants.md).
- With high-resolution files: generate formulas for the peak, deconvolve its charges, or open an MS² panel beside the spectrum.

On an MS² spectrum the menu is shorter: "Formulas", "Losses" and the library search are at the top, the rest is under "More tools".

## Options

- Overlay the files: the spectra of all visible files. By default the spectrum shows one file at a time, because many overlaid spectra are hard to read.
- MS1 / MS² and precursor, for product ion and data-dependent files.
- Correction: subtract a background spectrum, from another time range or from the blank.
- Plot or List: the drawing, or the table of the peaks.
- "Options…" in the right-click menu: labels, decimals, the maximum of the intensity axis and the drawing style.

The spectrum shows the data; naming a compound from it is your decision. At unit resolution an m/z is a candidate, not an identification.
