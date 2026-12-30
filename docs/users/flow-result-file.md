# Save a Flow result and open it again

After a run on the [Flow page](flow-button.md), open **Export** and select **Save result**. You get one `.flowpkg` file for the group: the table, the names and levels, your decisions, the results of SIRIUS and GNPS2 that you added, the settings, the sample list and the record of the run. Raw files stay out and the rest is compressed, so the file is small. A file saved by this version does not open in mzLab 1.4.2 and older: update mzLab on the other computer.
Select **Open…** at the top of the page, or drop the file on the browser window, to see the same table again on any computer. The desktop app has the same button, and `mzlab-cli flow open` reads the file too.
If the raw files are not open in Data, the page names them. The table is complete without them. Only the traces need them.
**Last results** shows the results of the last run in this browser, also after you close or reload the page. The next run replaces them, so save a result that you want to keep.
**Export** also shows the parameters of the run, each with its default and its source. **Save methods (Excel)** gives them as a workbook for your methods section, with the files, libraries, versions and references.
A stopped run has no complete record and cannot be saved as one file. Its single outputs can.

## Tables of mzMine, MS-DIAL, GNPS2 and mzTab-M

**Open…** also takes the feature table of another program. Select all its files together: the mzMine or MS-DIAL table, with its annotations, its MGF and the GNPS2 results if you have them. GNPS2 results need the mzMine table they came from. An mzTab-M 2 file (`.mztab`), the open format that MS-DIAL and other programs write, opens alone.

The page first shows what it read, what is left out and what is kept in the file without a column in the table. If the table does not state the ion mode, choose it there. Then select **Show results**. Open a row to see the ID that the other program gave it. Names from the other program have no mzLab level. The signals and spectra of the raw files do not open.

From the command line: `mzlab-cli flow import quant.csv --out result.flowpkg`. Add `--dry-run` first to see what the table loses.
