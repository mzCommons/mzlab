# Read the twelve Flow reports

Start with the attribution table. Check roles, units, method versions and exclusions. A readiness check lists missing inputs. Only quote a calculated result. Keep missing values separate from zero.

| Report | Example with invented data | Check |
|---|---|---|
| Blank and carry-over | Areas 8 and 12 give median 10. A blank of 2 gives ratio 5. | A zero blank gives no ratio. Check injection order. |
| Quality | Controls 9 and 11 give a mean of 10 and a sample CV of 14.1%. | Separate batches. One control gives no sample deviation. |
| Coverage | A limit of 2 becomes 6 after threefold dilution. | A threshold of 5 is below this limit. |
| Occurrence | Of 24 samples, 20 qualify and 8 have detections. Report 8 of 20. | Count repeats once. Use a separate count for quantification. |
| Paired comparison | From 4 to 2 gives a change of −2 and a ratio of 0.5. | Match pair IDs. A zero start gives no ratio. |
| Mixtures | A occurs in 10 of 20 and B in 12 of 20. Expect 6 joint detections under independence. | Use samples eligible for both. Joint detection cannot prove a common source. |
| Fingerprints | Identical complete profiles have distance zero. | Check scaling and batch effects. |
| Campaigns | Values 3 and 6 give one result above a shared limit of 5. | Keep original counts. Compare compatible methods. |
| Emerging signals | Absence then two detections gives first detection on visit 2. | Check channel coverage on visit 1. |
| Follow-up | One repeat can resolve two questions behind three alerts. | Remove duplicates. Check sample volume. |
| Library revisions | Scores 0.8 and 0.6 become tied at 0.8. | Use the same spectrum and settings. Keep both revision IDs. |
| Method agreement | Paired results 6 versus 5 and 8 versus 7 give mean difference +1. | Check calibration and units. Two pairs give little evidence about variability. |

## Read the blank and quality tables

Blank and carry-over opens two tables. The first compares the sample area with each blank type. The second lists each blank after a loaded injection and the residual signal in percent. A dash means no value. The note says why.

Batch quality opens a run chart and three tables. The chart shows one signal against the injection order. A ring marks a control with a reason. A cross marks a control without a value. The shaded band covers the samples between two controls with a reason. Select a signal in a table to draw it. Limits apply only when you supply them.

Select an injection to open its trace. The file must be open in Data.

## Read the reports that compare samples

These reports need more inputs, such as limits, pairs or aliquots. Add them with a report inputs file (JSON).

- Coverage says if the method can detect and quantify at your threshold, then gives the decision. A value whose uncertainty crosses the threshold stays inconclusive.
- Paired samples lists the effect for each signal and each pair. A sample at time zero can be the "before".
- Fingerprint shows first if groups and batches overlap. If each batch holds one group, a difference between groups can be a difference between batches.
- Campaigns gives the rate at each campaign's own limit and at a common limit. The second table lists every sample.
- Method agreement plots the difference against the mean. The dashed lines are the mean difference and the limits of agreement. The two methods can come from two instruments: add the table of the second one, with its samples and results, under `tables` in the report inputs file.

Keep the plan, settings, file and row IDs. Review exclusions for partial results. See [Export and report](export.md) and [Quantify with MRM](quantify-mrm.md).
