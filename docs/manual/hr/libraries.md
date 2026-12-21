# Spectral libraries

"Libraries" (in Search: "MS² search with the libraries") searches every MS² of the active file in the spectral libraries you loaded, and lists the candidates with their scores.

## Loading a library

Libraries of MS² spectra in MSP, MGF, JSON or MassBank record format live in one folder and are indexed once. mzLab looks nowhere else and sends nothing. To load, download or choose them with any file open, low resolution included, use "Spectral libraries" in Search. NIST `.lib` and mzVault files cannot be read: export them as MSP first (in NIST MS Search: Library Export, MSP format).

## Reading the results

Each MS² gets its candidates with the score and the matched peaks. Analog search also matches peaks after the shift of the precursor, for compounds close to a library entry. These are candidates by spectral similarity, not identifications: the decision is yours.

To look at two spectra side by side, the spectrum comparison draws a mirror plot, one spectrum above and one below, with the matched ions joined.

From the command line, `mzlab-cli msn lib search` and `mzlab-cli spectrum compare` give the scores as JSON.

## Where the mzLab libraries come from

The libraries that mzLab offers for download are built from free public sources. [How the mzLab libraries are built](library-build.md) lists the sources, the licences and the counts.
