# Guide for teachers

## In short
- mzLab is a website: students open <https://mzcommons.github.io/mzlab/> on a computer or tablet, with nothing to install and no account. A [desktop app](desktop.md) with the same look is also available.
- The Data view does not mark which peak is a TP: students work it out from the chromatograms and the spectra. The Flow view can search for TPs, so leave it out if finding them is the exercise. mzLab can fit a calibration line from the standards; if the exercise is to do that by hand, ask for the areas and the line in Excel. At unit resolution, different compounds can have the same m/z: ask students to support a name with the MS2 spectrum.
- The interface is in English.
- The first visit downloads the calculation engine, so a network connection is needed (in class, have students open the site before the lesson).

## Before the lesson
1. Try the site with the **example files** ("Try example files") and with your own data.
2. Ask students to open the site once beforehand: after the first load the browser keeps most of it.
3. SCIEX `.wiff` files open directly together with their `.wiff.scan`. Other `.wiff` files: the [reader coverage](../reader-coverage.md) lists the instruments that were tried. If yours does not open, convert it with ProteoWizard MSConvert or the SCIEX converter on Windows (profile mode is preferred). Try your own files before the lesson.
4. **Student and laboratory data are never published**: they do not belong in issues, forums or public repositories.

## Version freeze during lessons
The site is updated at every approved change. So that everyone sees the same program in class, this rule applies:

- **During teaching weeks** (the dates are in the course calendar kept by the maintainers) the version is **frozen**: only bug fixes are published, no new features and no interface changes.
- **Outside lessons** publishing is normal; a minor version is released before each laboratory semester.
- Teachers tell the maintainers the dates of their courses (with a "question" issue) **at least two weeks ahead**, so that the freeze covers them.
- The site always shows the latest published version. If you need to say exactly which version you used (for an exam, for instance), export a table: its first line (`# mzLab …`) or its "Provenance" sheet names the version, the build and the date. Cite them together with the software. A release has no separate build.

## If a problem blocks the lesson
Reloading the page (hard reload: Ctrl+Shift+R) fixes most "outdated site" cases. If it persists, switch to the desktop app or another browser, and report the problem with an [issue](https://github.com/mzCommons/mzlab/issues/new/choose) without attaching data. A reply can take a few weeks, so keep a fallback ready for important lessons (desktop app installed beforehand, example files).

## Citing and reusing
The code is MIT-licensed. To cite the program use [`CITATION.cff`](../../CITATION.cff) (GitHub's "Cite this repository" button). Third-party material has the licenses listed in [`THIRD-PARTY-LICENSES.md`](../licenses/THIRD-PARTY-LICENSES.md).
