# The workspace

mzLab has three views: Data, Drawing and Flow. Data holds the plots. Drawing holds the chemical editor ([Draw molecules](../tools/draw.md)). Flow runs a chain of steps on the open files, for example to build a feature table, and has ready-made templates. The results of Flow are still being validated, so check them against your own.

## The toolbar

The bar at the top of Data opens the tools in a side panel next to the plots, which narrow to make room:

| Button | What it opens |
|---|---|
| Files | the list of loaded files |
| Libraries | a menu with the [spectral libraries](../hr/libraries.md) and the lists of [known contaminants](../tools/contaminants.md) |
| Adducts & losses | adducts, neutral losses (Δm) and the calculator |
| Periodic table | exact masses, isotopic abundances, a formula builder |
| Scan | the header of the scan and the list of the scans; with high-resolution files also the precursor tree and the fragmentation graph |
| Formulas, MS² search | with high-resolution files: elemental composition and isotopes, library search |
| Search | everything else (Ctrl/⌘+K) |
| New session ("New" in a narrow window) | an empty session: "Files" closes the files, "Full reset" also removes what the browser has stored |

The button at the far left (Ctrl/⌘+B) shows or hides the side panel. The tools that are not in the bar are in [Search](../tools/search.md).

## The file list

Each row is a file, with its color in the plots. The list has one group per acquisition mode (Full Scan, SIM, DDA, DIA, PRM, MRM, MSn and others): plots never mix different experiments, and each type has its own block of plots. "Groups" changes the grouping, for example to instrument, folder, matrix, time or role. "Sample table" opens the table where you correct the role, the time and the concentration of each file.

- The tick shows or hides a file in the plots (Shift+click ticks a range).
- A click on the row makes it the active file, the one used by the spectrum, the scan list and the map.
- Ctrl/⌘+click adds or removes a file from the visible ones; a double click on the name shows only that file.
- A right click renames the file, moves it to a group, changes its color or validates the mzML.
- The arrows next to the file menu, or ← and →, move to the previous or next file.

## Panels

The row above the plots opens new panels below the others: "+ Chromatogram", "+ Spectrum", "+ RT-m/z map" and, with MRM files, "+ MRM transitions". With high-resolution files the second one is "+ Mass spectrum". "XIC" in the panel bar extracts an ion. "Method" at the right shows the acquisition method. Each panel closes with ×.

- Drag the handle at the left of a panel title onto another panel to put the two side by side. A click on the handle opens a menu, and Alt + arrows move the panel.
- The panel bar holds smoothing, background correction, integration, Download (image, figure, or data as Excel or CSV) and full screen.
- A right click on a plot lists the actions for that point: extract an ion, integrate, annotate, open a spectrum.

## Settings

The gear opens Settings: light or dark theme and its color tint, font, text size and chart colors. With high-resolution files it also has the HR tolerance (the ppm window of the XICs), the number of decimals and the spectral libraries. "Reset to defaults" puts everything back.

## The information button

The "i" in the header opens "About mzLab": the version, the guided tour, "Help & contact" (ask a question, offer a file, report a bug, make a suggestion), "Cite mzLab", which copies the citation with its DOI, the download of the desktop app and the legal notes.
