## Check these results again

- **Flow, more than one run in the same folder.** If you ran a Flow analysis more than once in the same output folder, with the desktop app or the command line, on a `.wiff` file that holds several samples, run it again: the results of the second run can be wrong. The site was not affected.
- **Areas change.** An area is now the peak above the background beside it. This applies to Flow, to the feature table under the 2D map, to «Integrate every peak shown», to the MRM targets of the command line (`quant.targets`) and to UV peaks. The automatic smoothing changes too. Integrate a whole series again with 1.3.0 before you compare its areas. In Flow, `area_base=zero` gives the former areas, and a plan saved before keeps them.
- **Triple quadrupole full scans.** The feature table no longer fills with noise, so it has far fewer rows. Very weak peaks can leave it.
- **High-resolution files in profile mode, mostly Orbitrap.** Run Flow, the feature tables and `file convert --peaks mzlab` again if you compared samples. In a few files of a series, the heights could be about 7 times lower than in the others, with no warning. In files with few isolated peaks, Flow could merge the ions of one Da into one.
- **Bruker MALDI spectra (flex) opened on the website before this version.** For some calibrations the m/z was off by almost one percent, with a warning. Open those files again.
- **Concentrations in a unit other than mg/L.** Some units in an imported sample table (ng/mL, ppb, ug/L, pg/mL, nM) and in file names (pg/mL, µg/mL, mg/mL, nM) were read as mg/L, with no message. If you used one, check the concentrations and calculate the results again.
- **Ion ratio of MRM targets.** A sample with no peak could pass the check, and a good one could fail when a standard had no peak. Run the check again.
- **mzTab-M files of two or more series, or of several times.** All the samples were in one group, so the mean of each group was wrong. Export them again.
- **SIRIUS files (`.ms`).** Those saved from an MS² spectrum had no MS1 isotope pattern in any version since 1.0.0. Export them again.
- **GC-MS libraries of your own.** Some files write the ionisation as `EI+`, and the search skipped them. Import those libraries again.

## Transformation products in one click

Flow has its own page, between Data and Drawing. You open the files, type the name of the parent molecule and press one button.

- mzLab reads the noise and the mass accuracy from your files and chooses the settings. You can change each one, and the record of the run says who set it.
- Every signal that forms during the experiment is ranked by how well its formula fits a product of the parent, also when no rule predicts it.
- Each product has a page with its ions, its MS² spectrum, its curve over time and the reasons for its level. A scheme shows how the products come from the parent.
- For each product you see when it reaches its maximum, in half-lives of the parent.
- Flow also works on MRM files with no transition table, and on series that contain positive and negative files.
- You can save a result as one file and open it again. The methods go to an Excel workbook. Flow also reads the feature tables of mzMine, MS-DIAL and GNPS2.

## Files that now open

- SCIEX TripleTOF, ZenoTOF and X500 (`.wiff`), with SWATH and MRM-HR scans.
- Bruker micrOTOF, maXis, impact, compact, apex and solariX (`analysis.baf`), and flex MALDI-TOF spectra.
- Shimadzu LCMS-9030 and LCMS-IT-TOF (`.lcd`).
- Agilent 6560 ion mobility, `.uimf` files, and the UV detectors of ChemStation runs.
- The diode array of Thermo `.raw` files, with the UV map, the spectra and the peak purity.
- mzPeak files (draft 0.9).
- Methods from Waters MassLynx (`.EXP`), Shimadzu (`.lcm`) and Agilent (`.m`), and Thermo sequences (`.sld`).

A damaged or incomplete file opens with what can be read, and a notice says what is missing. In the browser, files over 4 GB open too.

## Library search and MS²

- The Libraries window offers the packages that fit the open files. After the download, the search you had started runs again by itself.
- GC-MS spectra have their own search in the Libraries tab, with an optional retention index.
- «Identify in library» is in the header of each MS² panel, and the best match appears beside it.
- «What is it?» shows why a level was proposed and how much of the isolation window lay on the precursor. You can compare two or three close candidates peak by peak.
- «Identify all the MS2» has filters and marks to accept, reject or review a match later.
- From an MS² spectrum, the XIC button draws the chosen fragments together with their precursor.

## Charts, tables and drawing

- XIC panels show the same window in every file and compare the areas of samples and blanks.
- The feature table marks known background ions, and one click hides the likely ones.
- The file list groups the runs by type of acquisition: DDA, DIA, PRM, MRM or full scan.
- In Drawing, a Reactivity tab shows where a molecule is likely to react.
- The documentation opens beside your data, from the (i) button.

## Desktop app

- There is a Windows installer for a PC with no internet, and the portable version can carry WebView2 on the USB stick.
- The app updates itself. Version 1.2.0 may not offer this update. If it does not, use the installer in the table above.
- «Reopen last session» brings back the integrations, the notes, the panels and the drawing, also after a crash.
- After you say yes, mzLab becomes the program that opens `.mzML`, Thermo `.raw` and `.wiff` files with a double click.

## Known limits

- **Two series with the same times.** If the sample list holds two or more series that share their times, three results average them as replicates of one: `table kinetics`, the kinetics chart on the card of a feature, and the replicate CV of the quality report ([#8129](https://github.com/mzCommons/mzlab/issues/8129)). Version 1.2.0 does the same, and the correction comes right after 1.3.0. Until then use the product table of Flow or the `table.stats` step, which keep the series apart.
- **«Possible co-isolation» on a clean peak.** For ions with sulfur, the share of the precursor can be too low when the instrument also fragmented the M+2 peak ([#8131](https://github.com/mzCommons/mzlab/issues/8131)).

## No longer in mzLab

- The aquatic hazard step of Flow and its toxicity readers.
- The Series QA/QC panel is hidden in this version. The same measures are in the command line, with `mzlab-cli peak qc`.

The [full list of changes](https://github.com/mzCommons/mzlab/blob/v1.3.0/CHANGELOG.md) also has the smaller corrections.
