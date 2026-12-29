# Use SIRIUS and GNPS2 with a Flow result

After a high-resolution run on the [Flow page](flow-button.md), open **Identify** and go to **SIRIUS and GNPS2**.

1. For SIRIUS 6, select **Save for SIRIUS (.ms)**. For GNPS2, select **Save MS2 spectra (.mgf)**. For feature-based molecular networking in GNPS2, select **Save areas for GNPS2 (.csv)** too.
2. Run the other program on your side. In the desktop app, **Send to SIRIUS** adds the spectra to the SIRIUS 6 that is open on the same computer, with your account logged in there. mzLab starts no search and sends nothing to a server: you start the search in SIRIUS.
3. Select **Add results of SIRIUS or GNPS2** and choose the result tables, all together:

| Program | Files |
|---|---|
| SIRIUS 6 | `structure_identifications.tsv`, `formula_identifications.tsv`, `canopus_structure_summary.tsv`, `spectral_matches.tsv` |
| GNPS2 | `merged_results_with_gnps.tsv` |

In the desktop app you can skip the SIRIUS files: when the search in SIRIUS has finished, select **Read results from SIRIUS**. mzLab takes the best formula, structure and compound classes of each row from the open project.

Each result goes to its row by the row ID that mzLab wrote in the exported files. Use the tables made from the same Flow result: another run can give other row IDs. The page says how many results found their row and names the IDs that did not.
The names stand under the signal and in its detail, with the program, the score, the shared peaks and the compound class. The filter **SIRIUS and GNPS2** shows only these rows. The name and the level given by mzLab do not change: a structure from SIRIUS is a prediction, and a GNPS2 match with a mass difference is a similar compound.
New files replace the earlier ones, and **Remove these results** takes them away. **Save result** keeps them in the [result file](flow-result-file.md).

From the command line: `mzlab-cli table attrib TABLE.mzfeat --return FILE... --out TABLE.hits.json` (`--from-sirius` in place of the files asks the open SIRIUS), then `mzlab-cli flow save RUNDIR --out FILE.flowpkg`.
