# High-resolution files

Orbitrap and Q-TOF files hold survey scans (MS1) and fragmentation scans (MS²) in the same run. mzLab opens them with the same views as unit-resolution data, with a few differences.

![High-resolution spectrum with m/z to four decimals](../img/hr-spectrum.png)

## What changes

- Spectra show m/z to four decimals; hovering a peak gives the exact m/z and intensity.
- The menu "all types" of the chromatogram chooses the scans it draws: the survey, or one type of MS² scan. The pin keeps a spectrum from following the cursor.
- A dot on a peak marks an ion that was fragmented, and a row above the spectrum has one button per precursor, in m/z order. The panel below opens with the MS² spectrum of the first one, or of the tallest ion fragmented nearby. A click on another peak opens its MS² spectrum.
- XIC windows are set in ppm, in Settings, not in Da.
- Hovering a peak shows "Compatible with a known contaminant" when its m/z matches a list within the tolerance.

**MZmine lipids.** Import a feature table with its annotations CSV. Two `matchedlipid` rows for one ID remain separate in `import.json` under `table.lipidAnnotations`. Each keeps its source row, name, level, score and adduct. The zero-based `featureIndex` is null for missing or repeated IDs. `shorthand` is the standard name at the level the source supports: `PC 16:0/18:1` reported as a molecular species reads `PC 16:0_18:1`. These are source reports, not confirmed structures. With a CSV of internal standards the import window also gives [amounts by class](https://github.com/mzCommons/mzlab/blob/main/docs/users/lipid-amounts.md), absolute or relative.

The feature table alone also works, but MZmine writes only the first lipid of each feature there, so add the annotations CSV to get every candidate. A lipid with the same name and adduct in both files is one entry: `comment` then says if MZmine matched it on the precursor mass only, and `tableRow`, `tableColumns` and `tableValues` hold the cells of the feature table. If the names differ, for example `PC 34:1` and `PC 16:0_18:1`, both entries stay.

## Profile or centroid

Centroided data (the vendor's peak picking) are the right input and are much lighter than profile data. With MSConvert (ProteoWizard) from a Thermo file:

```
msconvert file.raw --mzML --zlib --filter "peakPicking vendor msLevel=1-"
```

To make a file lighter, keep only a time interval (`--filter "scanTime [600,1500]"`, in seconds) or the most intense peaks of each scan (`--filter "threshold count 300 most-intense"`). mzLab can also convert instrument files itself: see [Convert to mzML](../files/convert.md).

## A lock mass read as MS2 or MS1, or the other way round

A Waters file converted to mzML can hold a lock mass that the file does not declare. mzLab then recognises it from the scans and leaves it out of the MS2 data. If the reading is wrong for your file, right-click the file in the list, open "Scan functions" and choose "Function 2: MS2" or "Function 2: lock mass". A lock mass written as MS1 is corrected the same way ("Function 3: MS1" or "Function 3: lock mass"). The row marked "(automatic)" goes back to the reading of mzLab. The choice stays with the file, and Flow uses it too. From the command line: `mzlab-cli file functions run.mzML --function 2=ms2`.

## Large files

On the site, files above 50 MB stay on disk and are read in blocks. The desktop app reads them with its native engine and is faster on large runs.
