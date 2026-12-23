# Quality control of a series (QA/QC)

QA/QC stands for quality assurance and quality control: the checks that show whether the instrument stayed stable along a series.

"Series QA/QC" (the QA/QC button in the toolbar, or [Search](../tools/search.md)) follows one ion along the open files, in the order they were loaded. It works on full-scan and SIM files, at unit and high resolution; MRM files have the [peak table](mrm.md) instead.

## Set the sample types

Each open file has a type: sample, blank, QC, standard or dark control. mzLab proposes it from the file name. Correct it in the list if the name says something else.

## Follow a control ion

1. Type the m/z or the formula of an internal standard, or of an ion you know is in every file.
2. Type its expected retention time. The peak is the highest point within ± 0.5 min of it; "± RT (min)" changes this window.
3. Press "Add".

The area is that of the peak alone, in counts × s, with the same limits and baseline as "Integrate" on the chromatogram. A star marks a file where no limits were found, because the peak is close to the noise or has few scans: there the area is that of the whole RT window.

The table gives the RT of each file, its shift from the expected one (ΔRT), the area, and the area divided by the median of the files that are neither blank nor dark. High-resolution files also have the m/z error in ppm. A dash means that the ion was not found in that file. Two small plots show the shift and the relative area along the series.

Above the table you find:

- the variation of the area (CV) over the samples, and over the QC files alone when there are at least two;
- the RT drift in minutes per file, from three files on;
- the mean and the largest m/z error, at high resolution.

At high resolution, an ion added as "internal standard" can also normalize the time profile in "Series statistics".

## Compare with the blanks

"Sample/blank ratio" divides the area of an ion in each file by its mean area in the blanks, and says which files reach 3:1 or 10:1. An ion that no blank contains is "absent from the blank". With a [feature table](../hr/series.md) loaded, "All features of the table" does the same for every feature.

## Save the results

"Study report (HTML)" and "Study report (JSON)" write a report with these measures, the instrument, the processing parameters and the SHA-256 of every file.

From the command line, [`mzlab-cli peak qc`](../cli/ref-peak.md#peak-qc) gives the same measures as JSON:

```
mzlab-cli peak qc blank.mzML run1.mzML qc1.mzML --mz 364.4 --rt 14.3 --da 0.5 --ratio
```
