## Check these results again

- **Flow, more than one run in the same folder.** If you ran a Flow analysis more than once in the same output folder, with the desktop app or the command line, on a `.wiff` file that holds several samples, run it again: the results of the second run can be wrong. The site was not affected.
- **Areas change.** An area is now the peak above the background beside it. This applies to Flow, to the feature table under the 2D map, to «Integrate every peak shown», to the MRM targets of the command line (`quant.targets`) and to UV peaks. The automatic smoothing changes too. Integrate a whole series again with 1.3.0 before you compare its areas. In Flow, `area_base=zero` gives the former areas, and a plan saved before keeps them, except for MRM transitions (see the next point).
- **MRM areas in Flow.** The areas of the transitions step differ from those of 1.2.0 for two reasons. The background under a peak is no longer counted, and a jagged peak is measured whole, where 1.2.0 could stop at a ripple. On public MRM files, peaks with S/N above 100 are about 1% lower, and nine in ten stay within 10%. Peaks with S/N from 10 to 100 are about 5% lower. Weaker peaks are often 30% lower, and some change much more. Two peaks that touch are divided at the same point in every sample. `baseline=zero` counts the background again, but the new limits of the peak stay, also in a plan saved with 1.2.0. Do not mix areas of the two versions in one calibration line.
- **Triple quadrupole full scans.** The feature table no longer fills with noise, so it has far fewer rows. Very weak peaks can leave it.
- **High-resolution files in profile mode, mostly Orbitrap.** Heights are now true peak heights. In files with few points per peak they are about 4 times lower than before. Run Flow, the feature tables and `file convert --peaks mzlab` again on the whole series before you compare samples. Before, a few files of a series could also differ from the others by about 7 times, with no warning, and in files with few isolated peaks Flow could merge the ions of one Da into one.
- **SCIEX and Thermo triple quadrupoles, some models.** Scheduled MRM of the Triple Quad 7500 gave wrong traces. On a Thermo TSQ, two transitions with the same product mass could end up in one trace, with wrong areas for both.
- **Files moved in the list or removed from it.** Until you reloaded the page, some panels could show the data of another file: the UV spectrum and its table, the pump pressure, the isolation window and the precursor of an MS² spectrum. A saved work is right when you open it again. If you exported a UV table or a figure, or searched an MS² spectrum in the library, after such a change, do it again.
- **Waters SELECT SERIES Cyclic IMS files.** Almost every MS² spectrum had the wrong precursor, and the survey scans were not read as MS1. Open those files again and repeat the work made on them.
- **Kinetics and comparison with time zero.** A window with no peak, or the time zero of another series, could enter the fit of a rate. Two series with the same times were averaged as replicates of one. Real products that were absent at time zero could be called background. Run these steps again.
- **Isolation purity of an MS² spectrum.** A clean spectrum that includes the M+2 peak was read as co-isolated. Its purity can go up.
- **Bruker MALDI spectra (flex) opened on the website before this version.** For some calibrations the m/z was off by almost one percent, with a warning. Open those files again.
- **SCIEX QSTAR files (`.wiff`) opened on the website before this version.** The masses could be off by one unit or more. In runs of about 2003-2006 with the spectra inside the `.wiff`, they were 14 to 26 ppm too low, or about four times too high. Open those files again and repeat the work made on them.
- **Concentrations in a unit other than mg/L.** Some units in an imported sample table (ng/mL, ppb, ug/L, pg/mL, nM) and in file names (pg/mL, µg/mL, mg/mL, nM) were read as mg/L, with no message. File names such as `Cal1_10ppb` were read as 1.1 ppb. If you used one of these, check the concentrations and calculate the results again.
- **Ion ratio of MRM targets.** A sample with no peak could pass the check, and a good one could fail when a standard had no peak. Run the check again.
- **mzTab-M files of two or more series, or of several times.** All the samples were in one group, so the mean of each group was wrong. Export them again.
- **SIRIUS files (`.ms`).** Those saved from an MS² spectrum had no MS1 isotope pattern in any version since 1.0.0. Export them again.
- **GC-MS libraries of your own.** Some files write the ionisation as `EI+`, and the search skipped them. Import those libraries again.

## Transformation products in one click

Flow has its own page, between Data and Drawing. You open the files, type the name of the parent molecule and press one button.

- mzLab reads the noise and the mass accuracy from your files and chooses the settings. You can change each one, and the record of the run says who set it.
- Every signal that forms during the experiment is ranked by how well its formula fits a product of the parent, also when no rule predicts it.
- Each product has a page with its ions, its MS² spectrum, its curve over time and the reasons for its level. A scheme shows how the products come from the parent.
- For each product you see when it reaches its maximum, in half-lives of the parent, and whether it rises, falls or does both.
- The table shows one row per formula. One click brings back one row per peak.
- When a search finds nothing, mzLab says at which step the signal was lost and why.
- Flow joins the positive and the negative files of a run, and looks up the named compounds in the regulatory lists you choose.
- Flow also works on MRM files with no transition table.
- You can save a result as one file and open it again. The methods go to an Excel workbook. Flow also reads the feature tables of mzMine, MS-DIAL and GNPS2.

## Files that now open

- SCIEX TripleTOF, ZenoTOF and X500 (`.wiff`), with SWATH and MRM-HR scans and the precursor of each MS² spectrum. SCIEX methods with several periods open too, except TOF and IDA runs.
- Bruker micrOTOF, maXis, impact, compact, apex, solariX and scimaX (`analysis.baf`), and flex MALDI-TOF spectra.
- Shimadzu LCMS-9030 and LCMS-IT-TOF (`.lcd`), and the profile scans of the LCMS-2020.
- Thermo TSQ Quantum, DSQ II and ITQ runs, and timsTOF runs of otofControl 6.
- Agilent 7200 GC Q-TOF runs, Agilent 6560 ion mobility, `.uimf` files, and the UV detectors of ChemStation runs.
- The diode array of Thermo `.raw` files, with the UV map, the spectra and the peak purity.
- The UV spectra, the pressure and the temperatures beside a Bruker run. A run recalibrated after the acquisition opens with its new masses.
- `.mzML` files that declare the ISO-8859-1 or windows-1252 encoding, such as those OpenMS writes. The website refused them.
- mzPeak files (draft 0.9). mzLab also writes them. Keep the original file, because the format is still a draft.
- Methods from Waters MassLynx (`.EXP`), Shimadzu (`.lcm`) and Agilent (`.m`), and Thermo sequences (`.sld`).

A damaged or incomplete file opens with what can be read, and a notice says what is missing. A file that has the name of another format opens as what it is. In the browser, files over 4 GB open too.

## Library search and MS²

- The Libraries window offers the packages that fit the open files. After the download, the search you had started runs again by itself.
- The default libraries include PFAS spectra of NIST DIMSpec, confirmed with reference standards.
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
- «Follow the story» is a guided tour of the example files, from the parent and its products to the calibration line.
- After a reload, panels keep their order, and closed panels and unticked files stay as you left them. The areas of a file you have hidden stay when you remove the last one shown.
- Works saved with 1.2.0 open with their areas, sample types and times, also on another computer.
- The website is lighter: 30 program modules instead of 73, about 23 MB instead of 39 MB.
- Files with both polarities take about half the room once opened.

## Desktop app

- There is a Windows installer for a PC with no internet, and the portable version can carry WebView2 on the USB stick.
- If the page of the app stops, or does not load at the start, it loads again and the open files come back.
- On a Mac, an update downloads only the version for your processor, about half the size.
- The app updates itself. Version 1.2.0 may not offer this update. If it does not, use the installer in the table above.
- «Reopen last session» brings back the integrations, the notes, the panels and the drawing, also after a crash.
- After you say yes, mzLab becomes the program that opens `.mzML`, Thermo `.raw` and `.wiff` files with a double click.

## Known problems

- **Some SCIEX QSTAR runs of 2003 (`.wiff`).** A run whose method lists the pump first opens as an MRM run, with transitions that have no mass and with no spectra. Convert those files with MSConvert and open the mzML ([#8687](https://github.com/mzCommons/mzlab/issues/8687)). Corrected in the next version.
- **Waters `.raw` folders whose calibration was changed in MassLynx after the run.** The change is not applied and mzLab gives no warning. In the file where we found it the m/z were up to 33 ppm off. To check a file, open `_HEADER.TXT` in the `.raw` folder and look for `Cal Modification`: without that line the file is not affected. SIR and MRM channels are not affected. Until the next version, convert an affected file with MSConvert and open the mzML ([#8745](https://github.com/mzCommons/mzlab/issues/8745)).
- **Imaging files (`.imzML`).** The file opens but its spectra are empty. The next version reads them, with the `.ibd` file beside the `.imzML` ([#8549](https://github.com/mzCommons/mzlab/pull/8549)).

## No longer in mzLab

- The aquatic hazard step of Flow and its toxicity readers.
- The Series QA/QC panel is hidden in this version. The same measures are in the command line, with `mzlab-cli peak qc`.

The [full list of changes](https://github.com/mzCommons/mzlab/blob/v1.3.0/CHANGELOG.md) also has the smaller corrections.
