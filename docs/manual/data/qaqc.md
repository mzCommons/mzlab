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

## Quality control of a feature table

The checks above follow one ion. For a [feature table](../cli/features.md) the engine writes two JSON documents that cover every feature. In both, `id` is the first column of the exported table and the measured areas stay as they are.

The quality control report comes from [`table qc`](../cli/ref-table.md#table-qc):

```
mzlab-cli table qc features.mzfeat --samples samples.json
```

`samples.json` is the output of [`sample table`](../cli/ref-sample.md#sample-table): it says which files are blanks and QC files and in what order they were injected. `--view` takes the output of the Flow step `table.filter` and reports only the features it keeps.

The report (`qc/2`) has, for each file, its type and injection order, the number of peaks found, filled and missing, and the total area. For the features:

- `filled_qc`: features whose QC areas include filled gaps. `qc_n` is the number of QC areas and `filled` the number of filled ones.
- `blank_peaks`: features with a peak in a blank. The entry gives the highest blank peak and the injection before that blank. `carryover_pct` is the blank area divided by the area in that injection, in percent. `column` and `previous_column` count the files from 0.

A high `carryover_pct` in the first blank after a concentrated sample, and a low one in the next blank, points to carryover. A similar area in every blank points to a contaminant of the solvent or the system. The previous injection is the previous file of the table: if you left a file out, the percentage refers to the wrong injection.

In the site and the app, Flow shows this list above the feature table as "Possible carryover", highest percentage first. A click on a feature opens its row.

The Flow step "Correct drift" (`table.drift`) writes one factor per feature and file from the QC files of each batch. Multiply the area by the factor to get the corrected area. A batch needs at least 5 QC files, one of them first and one last (blanks and dark controls do not count), otherwise the step stops and names the batch. The document lists:

- `cv_before` and `cv_after`: the variation of the QC areas of each feature, in percent, before and after the correction. The value is `null` with fewer than 3 QC areas; `cv_after` is also `null` when a QC area has no factor.
- `uncorrected`: features with areas that got no factor, by batch.

| `reason` | What happened | What to do |
|---|---|---|
| `too_few_qc` | The feature has too few QC peaks in the batch: 3 are needed for the line, 5 for the local curve (LOESS). | Fill the gaps of the table, or leave the feature out of comparisons between batches. |
| `outside_qc` | The file was injected before the first or after the last QC peak of the feature. | Check why the feature is missing in that QC file. |
| `curve_not_positive` | The curve through the QC areas falls to zero or below. | Look for a QC area far from the others. |

Flow shows the uncorrected areas as "Areas not corrected", above the feature table of the run and in the result of the step.

`cv_after` is measured on the same QC files that make the curve, so it is lower than the variation of an independent sample. To test the correction, enter one QC file as a sample and compare its corrected area with the other QC files.
