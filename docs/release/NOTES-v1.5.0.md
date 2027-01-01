## Check these results again

These defects of 1.4.3 and earlier are corrected, and a few numbers changed. If your work met one of these points, open the files again and repeat it.

**If you saved results with 1.4.3, compute these again:**

- feature tables and areas from high-resolution runs, ion mobility mzML and runs with slow MS1 scans;
- areas and intensities from SCIEX `.wiff` files and from Bruker TSF runs with profile data only;
- masses, formulas and names from Waters folders with a temperature correction, from doubly or multiply charged ions and from Flow;
- every result from Shimadzu GC-MS `.qgd` files;
- UV areas from mzML files written by MSConvert or ThermoRawFileParser;
- screening reports against the regulatory lists.

### Areas and feature tables

- **Feature table, high resolution.** A strong peak could be missing when the slope after it had more points than its top.
- **Peaks with two tops of the same height.** Automatic integration at high resolution could split them into two peaks, each with part of the area.
- **Slow MS1 scans (more than 2 s apart).** Narrow peaks of three points were missed. Feature tables now have more rows: a few percent on public Orbitrap runs, up to 50% on one low-resolution SCIEX file.
- **Repeated transitions.** In peak tables, two repeated transitions could share one channel name. Now each has its own number (`#1`, `#2`, `#3`), so some names differ from 1.4.3. The rows and areas are the same. If you match channels by name in a spreadsheet or a script, check the match.
- **Gap filling at high resolution.** When a signal lasted minutes (a tail, a background ion), some files had an empty cell for it, the blank too. A contaminant could then pass the blank filter. Compare the series again.
- **Ion mobility mzML with one spectrum per drift time.** This form comes from MSConvert without «Combine ion mobility scans», and from SONAR. Chromatograms, areas and features were wrong.
- **Statistics panel with an imported table.** A file with no column in the table was counted as a file where nothing was found.

### Masses, times, formulas and names

- **`.cdf` files.** Some chromatograms opened with wrong retention times and no warning: empty time values, a time unit written as "time in minutes" read as seconds, or an interval that the file did not give. In files with a packed scan index, a scan could get the points of another.
- **Waters folders that ask for a temperature correction.** mzLab did not apply it, so the m/z values could be off by tens of ppm, with no warning.
- **Waters continuum runs with a lock mass.** Scans stored as measured are now corrected on the reference of the folder, so their m/z can move by about 12 ppm from 1.4.3. `--lock-mass off` gives the old values.
- **Doubly charged ions in grouped results.** Some were named `[M+H]+` or `[M-H]-`, with about half of their mass.
- **Parent adduct in Flow.** An adduct in the file of the parent that mzLab did not know was read as `[M+H]+`, so the mass of the parent was wrong.
- **Transformation products in Flow.** The search left out some formulas in the alphabetical order of the reaction names. Run it again: more known products are listed.
- **N-oxides written `n(=O)`.** A structure typed or loaded in this form got one hydrogen too many, so its formula and mass were wrong.
- **Regulatory lists and screening report.** Some salts and some tin and nickel compounds had a wrong mass or formula. Some legal limits were wrong or unreadable. Glyphosate was not screened in the US drinking-water list.
- **Damaged Agilent folders.** Masses could move by some ppm, or a spectrum could be empty, with no warning.
- **MS2 formulas of multiply charged ions.** Every fragment was read with the charge of the precursor, so a singly charged fragment could get a formula of twice its mass.
- **Neutral losses on spectra.** They were computed from the precursor rounded to one decimal.
- **logP and polar surface area.** For a nitro group or an N-oxide they depended on how the structure was drawn. Saved drawings of some structures lost their stereochemistry.
- **Library search of a scan that isolated the M+1 ion.** The right compound scored low and could be missed.
- **Stereoisomers in a library.** A row of the Libraries tab could show the structure of another isomer, and a level 1 identification could carry the name of one isomer and the InChIKey of another.
- **Ion ratios in "Calibration".** A quantifier could lose its check, or show the check of another isomer.
- **Sample series.** Samples of different series with the same times and replicate names were pooled in PCA and in the comparison with the reference.
- **Replicate numbers.** `mzlab-cli sample table` could give two files of one set the number 2.

### Intensities and other values

- **SCIEX `.wiff` files.** In 1.4.3 a few points at the start of scan windows had a wrong intensity, up to 6 or 7 times, so peak areas change too. In our check they now match MSConvert. In QTRAP runs, scans whose windows start at the same mass were also left out and the file was called damaged. In a few spectra a mass differed by 0.001.
- **Bruker timsTOF TSF runs with profile data.** Some frames had wrong intensities, with no warning.
- **Shimadzu GC-MS `.qgd` files.** Every intensity included a fixed zero level of the instrument, so intensities, TIC and MRM traces were too high. Damaged record times could also cut the run.
- **UV in mzML from other converters.** UV spectra and traces written by MSConvert or ThermoRawFileParser were 1000 times too large. UV spectra written by mzR and Spectra were counted as mass scans.
- **Binned spectra.** With `--bin`, and in "Compare two MS² spectra", counts could go into the neighbouring bin. With `--bin 0.1` on unit-resolution data a bin could read several times its true value.
- **CAD traces in mzML written by MSConvert from Thermo files.** The values were a million times too small. UV counts of an unknown scale were named mAU.
- **Thermo `.raw`.** An EThcD spectrum could be read as two precursors with no charge. The segment and event numbers of the scan filter were swapped. A damaged block of scan values was read as zero injection time and no charge.
- **Spectrum commands and XIC tables.** Spectra of both polarities could be mixed, and an exported XIC table could name another window than the one read.
- **UV spectra in exported mzML.** Other programs could lose their retention time or read mAU as AU.
- **Thermo `.raw` with ultraviolet photodissociation.** The time of the light was shown and exported as a collision energy.
- **mzXML files.** The FAIMS voltage and the isolation width of some writers were lost.
- **MGF files written by other programs.** Precursor, time, MS level or polarity could be lost, and `300,5` was read as 300.

### Data left out

- **SCIEX runs with a `.wiff.scan` larger than 4 GB.** The spectra after the first 4 GB were left out, with the warning "damaged file".
- **Traces read from mzPeak.** TIC, UV, CAD and pressure could be all zeros when the run had traces in more than one unit.
- **Files read only in part.** The warning could be missing in feature tables, estimates and Flow runs, and for a Waters folder without its mass calibration.
- **timsTOF broadband or in-source CID.** These runs were listed as PRM with a precursor mass that did not exist.
- **Waters UNIFI exports.** Most scans could be missing.
- **Shimadzu files.** Q-TOF ions at the edge of the mass range were dropped. MRM traces lost their collision energy and compound name. A damaged file could put points at time 0.
- **Agilent 6560 All Ions runs with ion mobility.** The fragment spectra had no precursor window and no collision energy.
- **Two samples with one name.** On the site, a sample of a second file with the same name (`Blank`) was not listed. Two samples of a file with detector traces only could show the traces of each other.
- **Files copied only in part.** Several formats now say that something is missing. Some had opened with wrong masses, empty spectra or MS2 shown as MS1.
- **Damaged mzML.** One damaged spectrum could make mzLab refuse the whole file. Now only that spectrum is left out.

## Known problems

These are not corrected in 1.5.0. They will be corrected in 1.5.1.

- **XIC window on time-of-flight profile files.** The default window of 5 ppm cuts each peak and keeps a small part of the signal, with no warning. Set a wider window.
- **Mean spectrum of high-resolution centroid data.** One ion can show as two lines, each with a part of its intensity. The strongest line can be the one that is split.
- **Feature table with retention time drift.** When two files differ by more than 0.1 min, one compound can become two rows, and the empty cells can be filled at the wrong time.
- **Feature table.** A strong peak can stay hidden, because it is read as the dimer of another ion.
- **UV matrix of mzML files compressed with numpress.** The `dad` commands of the CLI and of the MCP server can give only a part of the UV matrix, with no warning. Version 1.4.3 does the same.
- **Waters runs with a lock mass, in the command line, as `.mzML.gz` or as mzML compressed with numpress.** The lock mass scans are counted as sample scans, with no warning, so the peak list and the areas are wrong. Version 1.4.3 does the same. Unpack the `.gz` first, export without numpress, or use the website (#10751).
- **Thermo `.raw` with a lost scan index.** mzLab says that the MS level of its scans is not known. When you convert such a file to mzML and open the mzML, every scan is shown as MS1, with no warning. Keep the `.raw`.
- **Desktop app, quitting.** If you choose «Quit» while jobs run and then cancel at the question about unsaved work, the next quit does not ask about running jobs.
- **Saved work with a hand-set XIC window.** When you open it again, the XIC goes back to 5 ppm, but its title still shows your window. Set the window again after opening.

## Sample tables saved with 1.4

- **A column of your own called `type`, `role` or `kind`.** It is kept as your column. If one of its cells names another role than `sample_type` in the same row, for example `blank` beside `sample`, the import stops and names both columns. Version 1.4.3 opened such a table. Correct the cell, or rename your column, and import it again.

## Also fixed

- **Desktop app, "Reopen last session".** The mzML files of the folder shown on the start page were not listed, and a notice said they were not there.
- **Sample table.** After the browser was reopened, the stored concentrations of the standards were not shown.
- **MS levels above 3.** Titles and exports called them MS³.
- **Report and calibration labels.** 100% could read 1% in a tooltip, and a chart axis could repeat a label.
