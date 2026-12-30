# Combine several analyses of one study

You measured the same samples in more than one way, for example metabolites,
lipids and proteins. mzLab joins the tables by sample. Then it shows which
features of two tables move together.

## What you need

1. One table for each analysis, as CSV or TSV. Either one column for each
   sample, or a column `sample` and a column `value`.
2. A sample sheet. mzLab writes it for you to fill in.

## In the site and in the app

1. Open Flow and choose "Combine analyses…".
2. Choose your tables. Press "Download the sample sheet".
3. Fill in `sample_id`. The same sample has the same ID in every table. Fill in
   `batch`, `group`, `subject_id`, `time` and `unit` if they apply. Leave
   `sample_id` empty for a column that is not a sample.
4. Choose the filled sheet and press "Combine".

## From the command line

```
mzlab-cli study sheet metabolites.csv proteins.csv --out samples.csv
mzlab-cli study join metabolites.csv proteins.csv --samples samples.csv --json
mzlab-cli study links metabolites.csv proteins.csv --samples samples.csv --adjust batch,subject
```

## What you get

- How many samples are in every table, and which are not.
- IDs that look alike, such as `S1` and `s-1`. mzLab never joins them.
- Lines that disagree on the subject or the group of one sample. That sample is
  left out.
- For each table, whether batch and group can be told apart.
- With two tables or more, the Spearman correlation of each pair of features,
  the q value (Benjamini-Hochberg over all pairs), and how many pairs pass when
  the samples are shuffled.

"Remove before comparing" takes away the differences between batches, between
groups or between subjects. With "Subject", only the changes within each
subject are compared. You need at least two samples of each subject.

## What it does not tell you

The pairs are not validated. We checked the method on two public studies that it
had not seen, with limits set beforehand, and both checks failed. Use the pairs as
hints and verify them. The screen, the CSV and the JSON say this too.

A correlation is not a cause, and mzLab gives no biological reading. If each
batch holds only one group, no method can separate the two. Replicates of one
sample in one table are averaged. A table with several values of one feature in
one column is kept as separate features.
