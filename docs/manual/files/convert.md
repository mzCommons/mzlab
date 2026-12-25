# Convert to mzML

mzLab converts instrument files (Thermo `.raw`, SCIEX `.wiff`, Agilent `.D` and the other [formats it reads](formats.md)) to mzML, in the browser, in the desktop app and from the command line. The three write the same bytes.

## In the site and the app

Load the instrument files, then use "Save converted mzML" on a file or "Download all the mzML files". Large files are converted in blocks; each row shows its progress.

Every mzML mzLab writes is indexed (`indexedmzML`, with the offsets of every spectrum and its checksum), so other programs can jump to any scan without reading the whole file.

## From the command line

```
mzlab-cli file convert run.raw --out converted
```

`--out` is the folder that receives the mzML files, one per run or sample; mzLab creates it if it is missing.

`--report` writes what was converted and what was skipped; `--dry-run` checks the input without writing anything (it still needs `--out`). See [mzlab-cli](../cli/index.md).

## Save as mzPeak

mzPeak is the new open format of HUPO-PSI, made for large files that a program reads in parts. It is still a draft: mzLab writes version 0.9, and a later version may not open the same way. Keep the original file.

- In the site and the app: "mzPeak" in the download menu of a converted file, or "Save as mzPeak" in the menu of an mzML file in Data (right click).
- From the command line: `mzlab-cli file mzpeak run.mzML --out folder`. It takes mzML and instrument files.

The three write the same bytes. Every m/z, time and intensity keeps its value and its number type. mzLab opens an `.mzpeak` like any other file, and `mzlab-cli file convert` turns it back into mzML.

## Validate an mzML

"Validate mzML" (and `mzlab-cli file validate FILE.mzML`) checks the structure, the PSI-MS vocabulary terms and units and, for indexed files, the offsets and the SHA-1 checksum. Each problem is one line with its place in the file; warnings do not stop the file from opening.
