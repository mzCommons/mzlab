# High-resolution files

Orbitrap and Q-TOF files hold survey scans (MS1) and fragmentation scans (MS²) in the same run. mzLab opens them with the same views as unit-resolution data, with a few differences.

![High-resolution spectrum with m/z to four decimals](../img/hr-spectrum.png)

## What changes

- Spectra show m/z to four decimals; hovering a peak gives the exact m/z and intensity.
- The menu "all types" of the chromatogram chooses the scans it draws: the survey, or one type of MS² scan. The pin keeps a spectrum from following the cursor.
- A triangle on a peak marks an ion that was fragmented. A click on the peak opens its MS² spectrum in the panel below.
- XIC windows are set in ppm, in Settings, not in Da.
- Hovering a peak shows "Compatible with a known contaminant" when its m/z matches a list within the tolerance.

## Profile or centroid

Centroided data (the vendor's peak picking) are the right input and are much lighter than profile data. With MSConvert (ProteoWizard) from a Thermo file:

```
msconvert file.raw --mzML --zlib --filter "peakPicking vendor msLevel=1-"
```

To make a file lighter, keep only a time interval (`--filter "scanTime [600,1500]"`, in seconds) or the most intense peaks of each scan (`--filter "threshold count 300 most-intense"`). mzLab can also convert instrument files itself: see [Convert to mzML](../files/convert.md).

## Large files

On the site, files above 50 MB stay on disk and are read in blocks. The desktop app reads them with its native engine and is faster on large runs.
