# The workspace

mzLab has two views, Data and Drawing. Data holds the plots; Drawing holds the chemical editor ([Draw molecules](../tools/draw.md)).

## The toolbar

The bar at the top of Data opens the tools in a side panel next to the plots, which narrow to make room:

| Button | What it opens |
|---|---|
| Files | the list of loaded files |
| Adducts & losses | adducts, neutral losses (Δm) and the calculator |
| Contaminants | the built-in lists of known contaminants |
| Periodic table | exact masses, isotopic abundances, a formula builder |
| Scan, Formulas, Libraries | with high-resolution files: scan header and list, elemental composition and isotopes, library search |
| Search | everything else (Ctrl/⌘+K) |
| New | a new session |

The button at the far left (Ctrl/⌘+B) shows or hides the side panel. The tools that are not in the bar are in [Search](../tools/search.md).

## The file list

Each row is a file, with its colour in the plots. The list has one group per experiment type (Full Scan, MS², MRM, SIM): plots never mix different experiments, and each type has its own block of plots.

- The tick shows or hides a file in the plots (Shift+click ticks a range).
- A click on the row makes it the active file, the one used by the spectrum, the scan list and the map.
- Ctrl/⌘+click adds or removes a file from the visible ones; a double click on the name shows only that file.
- A right click renames the file or changes its colour.
- The arrows next to the file menu, or ← and →, move to the previous or next file.

## Panels

The row above the plots opens new panels below the others: "+ Chromatogram", "+ Spectrum", "+ RT-m/z map" and, with MRM files, "+ MRM transitions". "XIC" in the panel bar extracts an ion. "Method" at the right shows the acquisition method. Each panel closes with ×.

- Drag the handle at the left of a panel title onto another panel to put the two side by side. A click on the handle opens a menu, and Alt + arrows move the panel.
- The panel bar holds smoothing, background correction, integration, Download (image, or data for Excel) and full screen.
- A right click on a plot lists the actions for that point: extract an ion, integrate, annotate, open a spectrum.

## Settings

The gear opens Settings: light or dark theme and its colour tint, text size, accessibility options, the ppm window of high-resolution XICs, spectral libraries, and the guided tour.

## The information button

The "i" in the header shows the version, a link to this documentation, the download of the desktop app and "How to cite", which copies the citation with its DOI.
