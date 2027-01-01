# Series views for high resolution

These views work on a feature table and on several files, and they are in "Series statistics" (command "Series statistics" in [Search](../tools/search.md)). They appear in high-resolution mode.

## Feature table

This section works on a table you bring. To build one in mzLab, use the feature table button of the [RT-m/z map](../data/map.md), the Flow view or [`mzlab-cli features`](../cli/features.md). Import the CSV or TSV export of your feature table (one area column per file), or type a list of ions as `m/z; RT`, one per line. Each ion is then measured in every open file with the same integration as the chromatogram. An open file without a column in the table is left out of the blank subtraction, the comparison with the reference and the PCA, and each of these sections names it. A re-injection of a sample (the `reinjection` column of an imported sample table) is not a replicate: with its first injection in the table, these three sections leave it out and name it. Click a row to see the time profile of the ion.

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

The PCA shows which samples are alike. It gives no p-values. The filters come first (above the blank, above the intensity threshold, present in at least k samples), then the transform (log2 or none) and the scaling (Pareto, auto or none). "Auto" gives every feature the same variance and, with few samples, inflates the noise.

![The exploratory PCA of eight samples and a blank: variance explained, sample scores with a line in time order, and the start of the feature loadings.](../img/hr-pca.png)

At least 5 samples that are not blanks or dark files are needed. "Compute the PCA" shows the features left after each filter, the variance explained, the sample scores and the feature loadings. Replicates share a color and a 95 % ellipse, and a line joins the samples in time order. Missing values are replaced by 1/5 of the feature minimum, and the count is shown.

## Kendrick mass defect

Ions that differ by a whole number of repeating units (CF2 in the PFAS, CH2, C2H4O in the ethoxylates, C3H4O2 in lactic acid oligomers) have the same Kendrick mass defect (KMD) and sit on one horizontal line.

![The Kendrick view of seven CF2 homologues on one horizontal line, with the candidate series and the table of ions.](../img/hr-kendrick.png)

1. Load the feature table.
2. Choose the repeating unit. "Other formula" opens a field for any formula, for example C2H4O. "All in the list" tries every unit of the list.
3. Set the KMD window in mDa, the minimum number of members and the charge. At charge 2 the ions of a series are half a unit apart in m/z.
4. Press "Compute".

The plot shows the Kendrick mass against the KMD, and the table lists each candidate series with its members, the steps (1 is consecutive units, 2 means a member is missing), the KMD span and the Spearman ρ between mass and RT. Click a point or a row to open the XIC and the time profile.

A series is never wider than the KMD window. Where ions of close KMD go on for longer than that, mzLab cuts them where the fewest close ions are separated, and an ion at one end can stay out so that the others remain together.

With "All in the list" the table has one row for each series: its unit, the members, the m/z range, the steps and the ρ. Click a row to see that series in the plot. A series whose ions are all in a longer series of another unit is listed once: every second member of a CF2 series is also one C2F4 apart. The series are candidates. A text that is not a formula gives an error and nothing is computed.

At charge 1, three or more doubly charged ions that are a whole unit apart also make a candidate. If the series is there at charge 2 with twice the members, the ions are doubly charged.

In Flow, the tick "Chlorine and bromine, homologous series" of Identify has the same list. It asks for a rising RT, with at most one missing member between two ions (none for CH2 and CF2). In a plan, `table.kmd` takes the unit in `unit` and `table.halogen` in `series`: `C2H4O`, or `all`.

## PFAS: MD/C and diagnostic fragments

For every ion of the feature table, the view looks for a candidate formula with fluorine (at least 3 F; C 1-30, H 0-10, O 0-6, N 0-1, S 0-1), computes the mass per carbon (m/C) and the mass defect per carbon (MD/C), and searches the MS2 for fragments and neutral losses typical of PFAS.

![The PFAS view: MD/C against m/C, squares for the ions with evidence in the MS2, and the table of candidate formulas.](../img/hr-pfas.png)

- **Chlorine.** The MS1 of the same files can show a second peak 1.997 above the ion (³⁷Cl). At about 0.32 of the ion it means one chlorine, at about 0.65 two. The ratio has to stay the same along the peak, otherwise it is another ion. The formula is then searched again with them, and the answer of `table pfas` (`chlorine`) keeps the ratio and the formula it replaced.
- **Phosphorus** is not searched. The formula of an ion that contains phosphorus (for example a phosphate ester) is wrong. Give your own elements on the command line: `--set elements=C:1-30,H:0-20,F:3-40,O:0-6,P:1-2`.
- "Formulas (ppm)" and "MS2 (ppm)" are the two tolerances (an MS2 ion also matches within 2 mDa, which is more than 5 ppm at low m/z); "Smallest peak (%)" drops weak MS2 peaks. A fragment heavier than its ion (times the charge) is not counted: with wide windows it comes from another ion.
- The plot puts MD/C against m/C. Squares have at least one piece of evidence in the MS2, circles none; the color is the series of the Kendrick plot.
- The table gives the candidate formula with a small mass error and few rings and double bonds, because PFAS chains are saturated. It also gives how many candidates are left (at high resolution several formulas can fit), the fragments, the losses (Δm) and the CF2 pairs. Evidence is the diagnostic fragments plus the neutral losses, plus 1 if there are peaks a CF2 apart.
- "Possible labeled standard" replaces the formula of an ion that may be an internal standard labeled with 13C. The ion elutes with the same compound without 13C, or it loses 13CO2 in the MS2. A standard with neither sign still gets an unlabeled formula.
- The view looks at up to 5000 ions. In a longer table it takes the ions with the largest area, and a note says how many.

An open high-resolution file with MS2 is needed for the evidence. Click a point or a row to open the XIC and the MS2 scan.

## Difference from the reference

For every feature of the table: how far it stands above the reference, with the ratio, the log2FC, the shape in time and the replicates. By default the reference is the files at time 0, the blanks and the dark files; you can tick other files, set the factor (threshold = reference ×), the pseudocount (auto or a number) and the minimum. The page says which reference it used and how it was chosen. Use these numbers to sort and filter the table.
