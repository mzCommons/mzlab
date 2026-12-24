# Quick guide for students

mzLab lets you look at the LC-MS data of experiment 3 and search for transformation products (TPs). The Data view does not mark which peak is a TP: you work it out from the chromatograms and the spectra. At unit resolution, different compounds can have the same m/z, so look at the MS2 spectrum before you give a peak a name.

## Opening the program
1. Open <https://mzcommons.github.io/mzlab/> in a recent browser (Chrome, Edge, Firefox or Safari) on a computer or tablet. Nothing to install.
2. The first time, the browser downloads the calculation engine (a few tens of seconds, a network connection is needed); afterwards it is kept and later visits are faster.
3. On a smartphone, use a computer or tablet for Data and Drawing.

## Loading data
- Drag the `.mzML` files (and the `.dam` method file, if you have it) onto any part of the window, or use "Load more files", and check times and types in the file table.
- No files at hand: "Try example files".
- SCIEX `.wiff` files open directly: drop the `.wiff` together with its `.wiff.scan` (same name) and the site makes one mzML per sample, which you can download with the arrow next to it in the file list ("Save converted mzML"). Other `.wiff` files: the [reader coverage](../reader-coverage.md) lists the instruments that were tried. If yours does not open, convert it with ProteoWizard MSConvert or the SCIEX converter on Windows (profile mode is preferred).
- Your files never leave your computer (see [Privacy](privacy.md)).

## What you find
- Data: chromatograms (TIC, XIC, MRM), MS and MS2 spectra, RT×m/z map, peak integration with an exportable table, calibration lines.
- Drawing: a chemical editor for molecules and transformation pathways.
- Flow: chains of steps for feature tables. You do not need it for the experiment.
- The "i" button at the top opens the information and the guided tour, which shows the main controls.

## When something goes wrong
- Slow or battery-powered computer: mzLab turns on a light mode by itself (nothing to set) when the battery is low (under 25 % and not charging), when the browser saves data, or on a computer with 2 GB of memory or 2 cores or fewer. It then prepares files only when you open them.
- Reload the page: session and drawings are restored.
- If the site looks outdated, hard-reload (Ctrl+Shift+R, or Cmd+Shift+R on Mac).
- Note the steps that lead to the problem and the browser you use, then report it with an [issue](https://github.com/mzCommons/mzlab/issues/new/choose), without attaching laboratory data. During lessons, ask your teacher first.
