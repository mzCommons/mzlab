# The workspace

mzLab has three views: Data, Flow and Drawing. Data holds the plots. [Flow](#flow) turns a series of files into one table of signals. Drawing holds the chemical editor ([Draw molecules](../tools/draw.md)).

## The toolbar

The bar at the top of Data opens the tools in a side panel next to the plots, which narrow to make room:

| Button | What it opens |
|---|---|
| Files | the list of loaded files |
| Libraries | one window with the [spectral libraries](../hr/libraries.md), the lists of [known contaminants](../tools/contaminants.md) and the regulatory lists |
| Adducts & losses | adducts, neutral losses (Δm) and the calculator |
| Periodic table | exact masses, isotopic abundances, a formula builder |
| Scan | **Header of the scan** and **List of the scans**. With high-resolution data, the menu also includes **Precursor tree** and **Fragmentation graph**. |
| Formulas | **Elemental composition**, **Isotope simulation**, **Peptide**, **Peptide search**, **Protein amounts** and **DIA peptides** with high-resolution data |
| MS² search | a search for spectra in the libraries |
| Search | commands and tools by name (Ctrl/⌘+K) |
| New session ("New" in a narrow window) | **Close the files** keeps drawings, libraries and settings. **Restart app** also loads mzLab again from scratch. To delete all stored data, use **Forget everything** in the settings (gear). |

Use the arrow beside **Scan** or **Formulas** to choose a tool. The main button shows or hides the tool marked with a check. For peptide masses and fragments, choose **Peptide**. To match a FASTA file against MS² spectra, choose **Peptide search**. To compare the amount of proteins between runs, choose **Protein amounts**. For the peptides of DIA or SWATH runs, choose **DIA peptides**.

In a narrow window, look for individual tools under **Chemistry** or **More**, or type their names in [Search](../tools/search.md). The button at the far left (Ctrl/⌘+B) shows or hides the side panel.

## The file list

Each row is a file, with its color in the plots. The list has one group per acquisition mode (Full Scan, SIM, DDA, DIA, PRM, MRM, MSn and others): plots never mix different experiments, and each type has its own block of plots. "Groups" changes the grouping, for example to instrument, folder, matrix, time or role. "Sample table" opens the table where you correct the role, the time and the concentration of each file.

- The tick shows or hides a file in the plots (Shift+click ticks a range).
- A click on the row makes it the active file, the one used by the spectrum, the scan list and the map.
- Ctrl/⌘+click adds or removes a file from the visible ones; a double click on the name shows only that file.
- A right click renames the file, moves it to a group or changes its color. For an mzML it also validates it and saves it as mzML, MGF or mzPeak ([Convert to mzML](../files/convert.md)).
- The arrows next to the file menu, or ← and →, move to the previous or next file.

## Panels

The row above the plots opens new panels below the others: "+ Chromatogram", "+ Spectrum", "+ RT-m/z map" and, with MRM files, "+ MRM transitions". High-resolution files also have "Cell" and, with MS2 scans, "MSn tree". "XIC" in the bar above the plots extracts an ion. "Method" at the right shows the acquisition method. Each panel closes with ×.

- Drag the handle at the left of a panel title onto another panel to put the two side by side. A click on the handle opens a menu, and Alt + arrows move the panel.
- The bar above the plots holds zoom, smoothing, log scale, integration and XIC. The header of each panel holds background correction, range, download (image, figure, or data as Excel or CSV) and enlarge.
- A right click on a plot lists the actions for that point: extract an ion, integrate, annotate, open a spectrum.

## Flow

Flow finds the signals in several files, matches them between the files and, with a library, looks for their names. [What is validated](https://github.com/mzCommons/mzlab/blob/main/docs/users/validation.md) says how its feature tables were tested.

1. Open the files in Data and keep the tick on the ones to use.
2. Open Flow. The page shows five steps: "Files", "Find peaks", "Align", "Identify" and "Export". Click a step to see its settings.
3. In "Files", untick a file to leave it out. Leave "Preset" on "Automatic", or choose the one for your data. The page shows the groups of files and the role of each file, for example sample or t0.
4. Change a setting only if you need to. The step then says how many settings you changed, and "Reset" goes back to the automatic values. A field that says "from the files" is measured in each file during the run.
5. In "Identify", "Libraries" opens the Libraries window, where you download a library or add a file of your own. To look for the transformation products of one molecule, choose "One molecule" and type its name or formula in "Molecule to study".
6. Press "Start". The steps show how far the run is. You can go back to Data meanwhile: a message tells you when Flow has finished.
7. Under "Flow results" the same steps show what they found, for example how many signals and how many of them have a name. Click a name in the table to open its card, with the chromatogram and the area in each file. Click a column heading to sort.
8. Open "Export" and save the results you need. "New run" clears them and keeps your settings.

"Advanced" opens the canvas, where you build the chain of steps yourself or start from a template. It has a column for each step of the page. "Back to Flow" closes the canvas. The canvas keeps its own chain, apart from the settings of the Flow page.

"Compare values" runs Flow once for each value of a setting, and "Add study" queues another study while a run goes on. The [Flow guide](https://github.com/mzCommons/mzlab/blob/main/docs/users/flow-button.md) explains every step, the search for transformation products and its limits.

On the command line, `mzlab-cli flow auto` and `mzlab-cli flow batch` do the same work: see the [list of commands](../cli/index.md).

## Settings

The gear opens Settings: light or dark theme and its color tint, font, text size and chart colors. With high-resolution files it also has the HR tolerance (the ppm window of the XICs) and the number of decimals. Spectral libraries are in **Libraries**. "Reset to defaults" puts everything back.

## The information button

The "i" in the header opens "About mzLab": the version, the guided tour, "Documentation" (these pages: beside your data on the website, in your web browser from the desktop app), "Help & contact" (ask a question, offer a file, report a bug, make a suggestion), "Cite mzLab", which copies the citation with its DOI, the legal notes and, on the website, the download of the desktop app.
