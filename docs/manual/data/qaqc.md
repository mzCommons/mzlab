# Quality control of a series (QA/QC)

QA/QC stands for quality assurance and quality control: the checks that show whether the instrument stayed stable along a series. mzLab follows one ion, for example an internal standard, in every file and compares its retention time, area and m/z.

**Not visible in the program yet.** The QA/QC panel is part of mzLab, but the site and the app do not show it for now. The command line gives the same measures today:

```
mzlab-cli peak qc blank.mzML run1.mzML qc1.mzML --mz 364.4 --rt 14.3 --da 0.5 --ratio
```

All the options are in [`mzlab-cli peak qc`](../cli/ref-peak.md#peak-qc). It reads full-scan and SIM files, at unit and high resolution; MRM files have the [peak table](mrm.md) instead.

## What it measures

For each file:

- the retention time and its shift from the expected one;
- the area of the peak, in counts × s, with the same limits and baseline as "Integrate" on the chromatogram;
- the area divided by the median of the files that are neither blank nor dark;
- the m/z error in ppm, at high resolution.

For the series:

- the variation of the area (CV) over the samples, and over the QC files alone when there are at least two;
- the RT drift in minutes per file, from three files on;
- the mean and the largest m/z error, at high resolution.

The type of each file (sample, blank, QC, standard, dark control) comes from its name; `--roles` sets it by hand.

## Compare with the blanks

`--ratio` divides the area of the ion in each file by its mean area in the blanks, and says which files reach 3:1 (`--thr 10` for 10:1).
