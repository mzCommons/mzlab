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

## Ion mobility

For a file with ion mobility (timsTOF, or an mzML with mobility values), the "Ion mobility" button above the spectrum opens a map of m/z against 1/K₀ or drift time. The map covers the time window and the m/z zoom of the spectrum. Click an ion, or type its m/z, to see its mobilogram: two tops at one m/z can be two isomers. Type the charge of the ion to get its collision cross section (CCS), computed for nitrogen at 305 K. "Table" gives the values. From the command line use `mzlab-cli trace mobility`, or `mzlab-cli ion ccs` for a CCS without a file.

The feature table can show the mobility and the CCS of every row. Open the files of the table in Data and press "Mobility and CCS" above the table. Each row is read at its peak, in the file where its area is largest. A row without a charge gets no CCS. If you know the charge, type it in "z if unknown" and press the button again. From the command line use `mzlab-cli table mobility`.

The spectrum shows the data; naming a compound from it is your decision. At unit resolution an m/z is a candidate, not an identification.
