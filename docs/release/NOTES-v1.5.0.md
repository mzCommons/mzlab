## Check these results again

These defects of 1.4.3 and earlier are corrected. If your work met one of them, open the files again and repeat it.

- **`.cdf` files.** Some chromatograms opened with wrong retention times and no warning: empty time values, a time unit written as "time in minutes" read as seconds, or an interval that the file did not give. In files with a packed scan index, a scan could get the points of another.
- **SCIEX runs with a `.wiff.scan` larger than 4 GB.** The spectra after the first 4 GB were left out, with the warning "damaged file".
- **Gap filling at high resolution.** When a signal lasted minutes (a tail, a background ion), some files had an empty cell for it, the blank too. A contaminant could then pass the blank filter. Compare the series again.
- **Library search of a scan that isolated the M+1 ion.** The right compound scored low and could be missed.
- **Stereoisomers in a library.** A row of the Libraries tab could show the structure of another isomer, and a level 1 identification could carry the name of one isomer and the InChIKey of another.
- **Bruker timsTOF TSF runs with profile data.** Some frames had wrong intensities, with no warning.
- **mzXML files.** The FAIMS voltage and the isolation width of some writers were lost.
- **MGF files written by other programs.** Precursor, time, MS level or polarity could be lost, and `300,5` was read as 300.
- **Thermo `.raw` with ultraviolet photodissociation.** The time of the light was shown and exported as a collision energy.
- **Sample series.** Samples of different series with the same times and replicate names were pooled in PCA and in the comparison with the reference.
- **Ion ratios in "Calibration".** A quantifier could lose its check, or show the check of another isomer.
- **Files copied only in part.** Several formats now say that something is missing. Some had opened with wrong masses, empty spectra or MS2 shown as MS1.
