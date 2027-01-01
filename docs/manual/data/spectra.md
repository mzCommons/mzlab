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

## Glycan compositions

"Glycan compositions…" in the right-click menu of a high-resolution spectrum lists the numbers of each type of monosaccharide that fit an ion. Choose the adducts, the derivatization, the reducing end and the residues to look for. On an MS² spectrum the table also says which residues the fragments show, and a click on a composition lists its fragments. Different compositions can have the same mass, and some have the same atoms: the table keeps them all. A residue that you do not list is never proposed, so "the only composition" means the only one among the residues searched. The method was checked on public spectra, but for large glycans an independent check is still missing. Sequence, branching and linkages are not determined. In the CLI use [ion glycan](../cli/ref-ion.md#ion-glycan).

## Direct infusion

A file recorded by direct infusion (syringe, flow injection, nanospray) opens on the mean spectrum of the whole run. The XIC is off, because no compound is separated in time. mzLab recognises a run with MS1 scans only when the file name says so (for example "infusion" or "syringe") or when the method has no LC and the run is short. "Peak table" gives one row per ion, and the same table comes from the command line with [spectrum ions](../cli/ref-spectrum.md#spectrum-ions).

In a flow injection run the sample is a short plug in a stream of solvent. Right click on the chromatogram and choose "Injection spectrum": mzLab finds the plug nearest to the click, averages its scans and subtracts a stretch of the stream before it. The times of that stretch are in the header of the spectrum, where you can change them. The peak table then lists the ions of the plug only. An ion that does not rise over the stream is left out. In the CLI, [spectrum injections](../cli/ref-spectrum.md#spectrum-injections) lists the plugs and `spectrum ions --injection 1` gives the ions of the first.

## Options

- Overlay the files: the spectra of all visible files. By default the spectrum shows one file at a time, because many overlaid spectra are hard to read.
- MS1 / MS² and precursor, for product ion and data-dependent files.
- Correction: subtract a background spectrum, from another time range or from the blank.
- Plot or List: the drawing, or the table of the peaks.
- "Peak table": the peaks in a window, to copy or to download as CSV. For the mean of several scans it also says in how many scans each ion is, how much its intensity moves (RSD), its charge and its isotope.
- "Options…" in the right-click menu: labels, decimals, the maximum of the intensity axis and the drawing style.

## Ion images

A MALDI or DESI imaging file has one spectrum for each point of the sample. For such a file the "Ion image" button above a chromatogram or an XIC shows the sample as a picture: the total ion current, or the m/z of the XIC. Type another m/z and its window to see where that ion is. "÷ TIC" divides each pixel by its total ion current; "Table" then keeps the intensity before the division in its own column. When an imzML file states the size of its pixels, or a Bruker folder says where the target was at each of them, the picture has the proportions of the sample. A file with several sections (3D, or a depth profile) has the list "Section", and shows one at a time. A file without retention times opens its image by itself.

Click a pixel, or move with the arrow keys, to see its spectrum. A pixel that was not acquired has no colour. The top of the scale is the 99.5th percentile, so that a few very strong pixels do not hide the rest. "Table" gives the values and "PNG" saves the picture, with the ion, the window and the normalization written inside the file. In the CLI use `trace image`.

A DESI run of a triple quadrupole (MRM) has no spectra. Its picture shows one transition, or the sum of all: choose it in the list of the box. A click on a pixel moves the cursor of the chromatogram to its time.

mzLab reads the position of the pixels from imzML files, Bruker flexImaging and timsTOF MALDI folders, and Waters folders with a stage (DESI).

## Ion mobility

For a file with ion mobility (timsTOF, Waters or Agilent ion mobility, or an mzML with mobility values), the "Ion mobility" button above the spectrum opens a map of m/z against 1/K₀ or drift time, over the time window and the m/z zoom of the spectrum. Click an ion, or type its m/z, to see its mobilogram: two tops at one m/z can be two isomers. Type its charge to get the collision cross section (CCS). From 1/K₀ it is the one in nitrogen at 305 K. From a drift time it needs the calibration of the instrument: mzLab uses the one the run folder carries (Waters `mob_cal.csv`, Agilent 6560 `OverrideImsCal.xml`), and without it gives no CCS. "Table" gives the values. Drag up or down on the map to choose a band of mobility, or type its two ends. A second plot then shows only the ions of that band: the chromatogram of the ion you chose, or the spectrum when no ion is chosen. In the CLI use `trace mobility`, or `ion ccs` without a file.

For every row of a feature table, open its files in Data and press "Mobility and CCS" above the table. A row is read in the file where its area is largest. A row without a charge has no CCS: type the charge in "z if unknown".

Two isomers can have one m/z and one retention time and still separate by mobility. Press "Split isomers" above the table: a row whose ion has two or more separate tops becomes one row for each top, with its part of the area in every file. "Undo split" brings the first table back, "Save table" downloads the new one. All files with a peak of that row must be open in Data. A row for which one of them has no mobility stays whole, and the line under the button says so.
