# Read the twelve Flow reports

Start with the attribution table. Choose a question below. Check the sample roles, method versions, units and exclusions before you compare results. All examples use invented data.

The available calculations depend on the build. A report name in the list only tells you that the program recognizes the request. A readiness result lists missing inputs. Look for the calculated result before quoting a number. If the result is missing, do not treat it as zero.

## Check the run

| Report | Example | What can go wrong |
|---|---|---|
| Blank and carry-over | Sample areas 8 and 12 have a median of 10. A solvent blank of 2 gives a sample to blank ratio of 5. | A zero blank makes the ratio undefined. A missing blank gives no comparison. Check injection order before attributing a signal to carry-over. |
| Quality | Two controls with responses 9 and 11 have a mean of 10 and a sample coefficient of variation of about 14.1%. | One control cannot give a sample deviation. A zero mean gives no coefficient. Do not pool control types or batches. |
| Coverage | A quantification limit of 2 in the measured solution becomes 6 in the sample at threefold dilution. A threshold of 5 in the same units falls below that limit. | Detection alone cannot establish quantification. Check the approved limits, matrix, calibration range and decision rule. An interval touching the threshold gives no decision. |

## Count independent samples

| Report | Example | What can go wrong |
|---|---|---|
| Occurrence | Of 24 samples, 20 support detection and 8 have a detection. Report 8 of 20. If 19 support quantification and 5 have a measured value, report 5 of 19 separately. | A repeated injection is not a new sample. A missing transition cannot establish absence. A suspect signal is not a confirmed identity. |
| Paired comparison | Before and after values of 4 and 2 give a change of −2 and an after to before ratio of 0.5. | A zero starting value gives no ratio. An unmatched sample has no paired change. Check the pair ID and direction. Two observations do not establish a rate law. |
| Mixtures | Within 20 jointly eligible samples, A occurs in 10 and B in 12. Independence predicts 6 joint detections. The observed count is 8. | Different coverage changes the denominator. No shared samples means no comparison. Check for truncated lists. Joint detection does not establish a common source. |
| Fingerprints | Two replicate profiles with the same complete values have distance zero on the same scale. | A missing entry is not zero. Check scaling and constant columns. If every group uses a different batch, the plot cannot separate group and batch effects. |

## Compare runs and evidence

| Report | Example | What can go wrong |
|---|---|---|
| Campaigns | In one campaign, values of 3 and 6 both meet a limit of 2. A second campaign has one value below 5 and one at 8. At the shared limit of 5, each campaign has 1 of 2. | Keep original counts. Do not pool incompatible matrices or methods. An unknown interval that crosses the common limit cannot be classified. |
| Emerging signals | With comparable measurements, an absent signal followed by two detections first appears on visit 2 and recurs once. | If visit 1 did not acquire that channel, the first detection does not establish a new signal. Review competing matches and blank changes. |
| Follow-up | Three alerts refer to two distinct unresolved questions. A repeat that addresses both covers two questions. | Duplicate alerts do not add weight. Check remaining sample, acquisition mode and capacity before reviewing any proposed list. A proposal does not start an instrument. |
| Library revisions | Scores of 0.8 and 0.6 become 0.8 and 0.8 for the same source spectrum under the same search settings. The top result is tied. | A missing archive is not a search with no hits. Check preprocessing and revision keys. Review the former decision when evidence changes. |
| Method agreement | For the same two aliquots, one method gives 6 and 8 and the second gives 5 and 7 in the same unit. The mean difference, first minus second, is +1. | Check the common calibration range. Raw areas cannot establish agreement. A censored value may support a binary comparison without a numerical difference. Two pairs give little evidence about variability. |

## Keep the evidence

Keep the plan, table, run record and report settings together. Record the unit and the numerator and denominator for each frequency. Retain row and file identifiers so a reviewer can find the contributing signal after sorting the table.

If a result is partial, inspect the excluded files and the sample counts for that report. If a calculation fails, check its settings and required sources before repeating it. Do not discard other valid results.

See [Export and report](export.md) and [Quantify with MRM](quantify-mrm.md).
