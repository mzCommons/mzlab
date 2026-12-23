# Save a Flow result and open it again

After a run on the [Flow page](flow-button.md), open **Export** and select **Save result**. You get one `.flowpkg` file for the group: the table, the names and levels, your decisions, the results of SIRIUS and GNPS2 that you added, the settings, the sample list and the record of the run. Raw files stay out, so the file is small.
Select **Open a result…** at the top of the page, or drop the file on the browser window, to see the same table again on any computer. The desktop app has the same button, and `mzlab-cli flow open` reads the file too.
A feature table of mzMine, MS-DIAL or GNPS2 can become the same kind of file: `mzlab-cli flow import quant.csv --out result.flowpkg`. Add `--dry-run` first to see what the table loses.
If the raw files are not open in Data, the page names them. The table is complete without them. Only the traces need them.
**Last results** shows the results of the last run in this browser, also after you close or reload the page. The next run replaces them, so save a result that you want to keep.
A stopped run has no complete record and cannot be saved as one file. Its single outputs can.
