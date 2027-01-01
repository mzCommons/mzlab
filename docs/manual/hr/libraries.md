# Spectral libraries

"MS² search" in the toolbar (in Search: "Spectrum search with the libraries") looks for the MS² spectrum on screen in the spectral libraries you loaded, and lists the candidates with their scores. Press "Search", with "Exact" or "Analog". To search every MS² of the file, right click on the chromatogram and choose "Identify all MS² of file…".

## Loading a library

Libraries of MS² spectra in MSP, MGF, JSON or MassBank record format live in one folder and are indexed once. mzLab looks nowhere else and sends nothing. To load, download or choose them with any file open, low resolution included, press "Libraries" in the toolbar: the window opens on its "Spectra" tab. NIST `.lib` and mzVault files cannot be read: export them as MSP first (in NIST MS Search: Library Export, MSP format).

## Reading the results

Each candidate has its scores (entropy and cosine) and the count of matched peaks; a click draws it as a mirror plot under your spectrum. Drag across the plot to zoom on a range of m/z, hold Ctrl (Cmd on a Mac) and turn the wheel, and double click or press "Whole spectrum" to see it all again; a click on a peak keeps its m/z, its height and the difference from the precursor in a label beside it. Analog search also matches peaks after the shift of the precursor, for compounds close to a library entry. Isomers can have almost the same spectrum: compare the retention time with a standard.

Sometimes the instrument isolates the M+1 peak of a compound and not M. Its fragments then have isotope peaks that a library spectrum lacks, and the scores are low even for the right compound. mzLab adds these isotope peaks to their fragments before the comparison, and shows the scores as measured under the candidate. The chip "Window on M+1" says that this happened. When another scan of the same peak isolated M, the button beside the chip opens it.

To put two measured spectra of a unit-resolution file side by side, see [Compare two MS2 spectra](ms2.md#compare-two-ms2-spectra).

From the command line, `mzlab-cli msn lib search` and `mzlab-cli spectrum compare` give the scores as JSON.

## GC-MS (EI) spectra

An electron ionisation scan has no precursor. With a GC-MS file open, "Spectrum search with the libraries" searches the full scan on screen against the EI spectra of the loaded libraries. The list is ordered by the Stein composite score; "Reverse" ignores the peaks that only your scan has. If you know the retention index of the peak, type it: candidates far from it score lower, down to half. Candidates with no measured index lose a quarter. The window next to it leaves out the candidates outside the range. To get EI spectra, download "mzLab GC-EI" or open your own library.

You can also let mzLab compute the retention index. Inject a standard of n-alkanes with the same GC method, open that file too, and choose it under "Alkane run". mzLab finds the alkanes, shows how many it found and the first and last one, and gives each peak its index (van den Dool and Kratz, for a temperature programme). The search uses that index unless you type another. The table of integrations gets a column "RI". A peak eluting before the first alkane or after the last one has no index. In the command line the same thing is `peak alkanes`, and `--alkanes` of `peak table` and `spectrum match`, which also offer the Kovats formula for isothermal runs.

## Correcting an MSP library

"Edit an MSP file…" in the library window opens an MSP file, or the spectra you saved in "My lab", and lists its records. The last column says what is wrong in each one: no precursor, a precursor that does not agree with formula and adduct, no polarity, a wrong number of peaks, peaks out of order.

- "Correct" repairs what leaves no doubt, such as the order of the peaks or a polarity that the adduct gives. A precursor that disagrees with its formula is shown with the expected value, and you decide which of the two to change.
- "Remove duplicates" leaves out a record that repeats a better one. Two collision energies of a compound are not duplicates.
- Click a name to change the fields of that record or to leave it out.

Your file is never changed: you save a new one, or add the result to the libraries. The fields mzLab does not use stay in it. From the command line the same function is `mzlab-cli lib edit`.

## Where the mzLab libraries come from

The libraries that mzLab offers for download are built from free public sources. [How the mzLab libraries are built](library-build.md) lists the sources, the licenses and the counts.
