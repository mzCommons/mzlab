# Series views for high resolution

These views work on a feature table and on several files, and they are in "Series statistics" (command "Series statistics" in [Search](../tools/search.md)). They appear in high-resolution mode. Every result is a candidate with its evidence; the program does not say what an ion is.

## Feature table

This section does not look for features: it works on a table you bring. To build one in mzLab, use the feature table button of the [RT-m/z map](../data/map.md), the Flow view or [`mzlab-cli features`](../cli/features.md). Import the CSV or TSV export of your feature table (one area column per file), or type a list of ions as `m/z; RT`, one per line. Each ion is then measured in every open file with the same integration as the chromatogram. Files without a column in the table get area 0 and are named under the table. Click a row to see the time profile of the ion.

![The feature table section with six ions given as m/z and retention time.](../img/hr-feature-table.png)

## Blank subtraction

Threshold = blank level × factor. A feature is kept if at least N non-blank files are above its threshold, and both lists, kept and discarded, stay visible.

![Blank subtraction with factor 3: five features kept and one discarded, each with its blank level and threshold.](../img/hr-blank.png)

- Factor: the multiplier of the blank level.
- Blank level: the maximum or the mean of the blanks.
- Minimum detections: N.
- "Apply" writes the summary, for example "12 features kept, 4 discarded".

A file counts as a blank when its "Type" in the sample metadata says so. Without a blank the section asks you to mark one.

## Exploratory PCA

An overview of the samples, not a test: without replicates it says nothing "significant". The filters come first (above the blank, above the intensity threshold, present in at least k samples), then the transform (log2 or none) and the scaling (Pareto, auto or none). "Auto" gives every feature the same variance and, with few samples, inflates the noise.

![The exploratory PCA of eight samples and a blank: variance explained, sample scores with a line in time order, and the start of the feature loadings.](../img/hr-pca.png)

At least 5 samples that are not blanks or dark files are needed. "Compute the PCA" shows the features left after each filter, the variance explained, the sample scores and the feature loadings. Replicates share a color and a 95 % ellipse, and a line joins the samples in time order. Missing values are replaced by 1/5 of the feature minimum, and the count is shown.

## Kendrick mass defect

Ions that differ by a whole number of repeating units (CF2 in the PFAS, CH2, C2F4, CF2O) have the same Kendrick mass defect (KMD) and sit on one horizontal line.

![The Kendrick view of seven CF2 homologues on one horizontal line, with the candidate series and the table of ions.](../img/hr-kendrick.png)

1. Load the feature table.
2. Choose the repeating unit or type its exact mass.
3. Set the KMD window in mDa and the minimum number of members.
4. Press "Compute".

The plot shows the Kendrick mass against the KMD, and the table lists each candidate series with its members, the steps (1 is consecutive units, 2 means a member is missing), the KMD span and the Spearman ρ between mass and RT. Click a point or a row to open the XIC and the time profile.

## PFAS: MD/C and diagnostic fragments

For every ion of the feature table, the view looks for a candidate formula with fluorine (at least 3 F; C 1-30, H 0-10, O 0-6, N 0-1, S 0-1), computes the mass per carbon (m/C) and the mass defect per carbon (MD/C), and searches the MS2 for fragments and neutral losses typical of PFAS.

![The PFAS view: MD/C against m/C, squares for the ions with evidence in the MS2, and the table of candidate formulas.](../img/hr-pfas.png)

- "Formulas (ppm)" and "MS2 (ppm)" are the two tolerances; "Smallest peak (%)" drops weak MS2 peaks.
- The plot puts MD/C against m/C. Squares have at least one piece of evidence in the MS2, circles none; the color is the series of the Kendrick plot.
- The table gives the candidate formula with a small mass error and few rings and double bonds, because PFAS chains are saturated. It also gives how many candidates are left (at high resolution several formulas can fit), the fragments, the losses (Δm) and the CF2 pairs. Evidence is the diagnostic fragments plus the neutral losses, plus 1 if there are peaks a CF2 apart.
- "Possible labeled standard" replaces the formula of an ion that may be an internal standard labeled with 13C. The ion elutes with the same compound without 13C, or it loses 13CO2 in the MS2. A standard with neither sign still gets an unlabeled formula.
- The view looks at up to 5000 ions. In a longer table it takes the ions with the largest area, and a note says how many.

An open high-resolution file with MS2 is needed for the evidence. Click a point or a row to open the XIC and the MS2 scan.

## Difference from the reference

For every feature of the table: how far it stands above the reference, with the ratio, the log2FC, the shape in time and the replicates. By default the reference is the files at time 0, the blanks and the dark files; you can tick other files, set the factor (threshold = reference ×), the pseudocount (auto or a number) and the minimum. The page says which reference it used and how it was chosen. They are numbers to sort and filter: the shape label is not a verdict.
