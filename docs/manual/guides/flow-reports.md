# Read the twelve Flow reports

## Check which files enter the run

In **Data**, choose **Try example files** and then **Full Scan**. Wait for all five files to load. Open **Flow**, choose **Identify** and select **All signals** under **What to look for** to compare the samples without specifying a parent molecule.

In **Identify**, find **Installed libraries**. Choose **Libraries** to see which libraries are available. Press **Esc** to return to **Identify**. The Full Scan examples have no MS2 spectra to compare with a library, so you can continue without installing one.

Return to **Files**. Hiding a trace in Data leaves the file in the run. To exclude it, clear the tick beside **FullScan-5min.mzML** in Flow. The summary changes to **4 of 5 open files**. Select the file again to restore all five.

![Flow shows All 5 open files with the five Full Scan examples selected.](../img/flow-start.png)

Open **Sample table** to check times and roles in **Data**. Choose **Flow** to return to the run settings, then choose **Export** and expand **Optional reports**. Select **Blanks and carry-over** to read what it compares. On narrow screens, look below the selected report. This comparison requires a blank. After the run, check the report for missing inputs.

## Read the results

Check roles, units, methods and exclusions in the attribution table. Readiness lists missing inputs. Quote only calculated results. Missing values differ from zero.

| Report | Example with invented data | Check |
|---|---|---|
| Blank and carry-over | Median of 8 and 12 = 10. Blank 2 gives ratio 5. | Zero blank gives no ratio. Check injection order. |
| Quality | Controls 9 and 11 give mean 10 and sample CV 14.1%. | Separate batches. One control gives no sample deviation. |
| Coverage | Threefold dilution raises a limit from 2 to 6. | A threshold of 5 falls below it. |
| Occurrence | Of 24 samples, 20 qualify. Report 8 detections in 20. | Count repeats once. Count quantified samples separately. |
| Paired comparison | From 4 to 2, change −2, ratio 0.5. | Match pair IDs. Zero start gives no ratio. |
| Mixtures | In 20 samples, A occurs 10 times and B 12. Expect 6 joint detections if independent. | Use samples eligible for both. Co-occurrence cannot prove a common source. |
| Fingerprints | Identical complete profiles give zero distance. | Check scaling and batch effects. |
| Campaigns | Of 3 and 6, only 6 exceeds the shared limit of 5. | Keep counts. Compare compatible methods. |
| Emerging signals | Absent, then detected twice. First detection at visit 2. | Check channel coverage at visit 1. |
| Follow-up | One repeat can answer two questions from three alerts. | Deduplicate. Check volume. |
| Library revisions | Scores 0.8 and 0.6 become tied at 0.8. | Match spectrum and settings. Keep both revision IDs. |
| Method agreement | Pairs (6, 5) and (8, 7) give mean difference +1. | Check calibration and units. Two pairs tell little about variation. |

## Tables and charts

Select an injection to open its trace. Its file must be open in Data. In the run chart a ring marks a control with a reason, a cross one without a value. Add limits, pairs, aliquots and the table of a second instrument with a report inputs file (JSON).

For library revisions choose the new library file, with the raw files open in Data.

## When a report has gaps

One report that cannot run does not stop the others.

| The page shows | Do this |
|---|---|
| Supply input | Open the line. It names the missing field. |
| Give the analytes to compare | Add `targets` to the report inputs. |
| No usable measurements | Check roles, sample IDs and exclusions. |
| No shared sample that counts | Give each sample a site, and use one method. |
| No more memory | Run `mzlab-cli flow report`, or use fewer rows. |

Occurrence, coverage and campaigns need calibrated quantities with approved limits. An area alone never gives a detection rate. Every saved report lists the injections it left out, with the reason.

## Check a methods text against the run

The command `mzlab-cli flow report RUN --facts` lists the parameters, versions and libraries of a run. Write your methods text from this list.

Then use `mzlab-cli flow report RUN --check methods.md`. It names each number of your text that the run does not have, with its line. Check yourself that each number stands beside the right parameter.

The assistant in Flow does the same check. It shows a methods text only when every number is in the run. Select "Save .md" to keep the text.

## Save an inclusion list from the follow-up plan

Follow-up lists the injections that answer the most open questions. A second table lists the other candidates, each with its reason.

1. Open an MS2 action and read its targets. Check the m/z, the charge and the time window.
2. Tick "I reviewed these targets".
3. Select "Save inclusion list (CSV)".

Each action has its own list, for one injection. mzLab sends nothing to the instrument. Import the file in the software of your instrument.

Save the plan, settings, file and row IDs. Check exclusions in partial results. See [Export and report](export.md) and [Quantify with MRM](quantify-mrm.md).
