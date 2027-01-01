# Load your files

Drag the files onto any part of the window, or click "browse" in the drop area. "Open folder" loads every file of a folder. "Open link" gets public files: paste the address of a Zenodo record, a DOI or a code (PXD, MSV, MTBLS, ST), tick the files you want and open them. For a `.zip`, "Look inside" lists its files, and only the ones you tick are downloaded. A USI (`mzspec:PXD…:FILE:scan:N`) opens the file at that scan. The site reads Zenodo, PRIDE, MetaboLights and Metabolomics Workbench. The desktop app also reads MassIVE and Figshare. To add files later, select + at the top of the file list.

To explore mzLab without your own files, select "Try example files" in the Files sidebar, then choose "Full Scan" to load five synthetic files. On a phone, "Try example files" appears below "Open folder" and "Open link".

To send somebody to a public record, write its code after the address of the site: `https://mzcommons.github.io/mzlab/?open=PXD000001`. The "Open link" window opens with the code in the field. Nothing is downloaded until the person presses "List files".

![The Data page with Try example files on the left and Open folder and Open link below the drop area](../img/start.png)

## What you can load

- `.mzML` files, one or many at once: one file per treatment time, the blank, the standards.
- Instrument files directly: Thermo `.raw`, SCIEX `.wiff` with its `.wiff.scan` (drop both, with the same name), Agilent `.D` folders, Waters, Shimadzu and Bruker files, and the other formats listed in [File formats](../files/formats.md).
- A `.zip` that holds any of these files.
- The SCIEX `.dam`, Waters `.EXP` or Shimadzu `.lcm` method, next to the data, to compare the method settings with what the file holds.

## The file table

The type of experiment (Full Scan, SIM, DDA, MRM and others) is read from the file content. From the file name mzLab proposes the role (sample, blank, standard), the time (`t15` = 15 min) and, for standards, the concentration (`std_0.5ppm`). Without a unit, a number that may mean two values (`STD_05`, `STD_12_5`, `STD_10_1`) is left empty and mzLab asks for it. Check these values in the table and correct the wrong ones there. With your own files nothing is drawn until you click one. The example files open with the first file on screen; tick the others to add them.

## The sample table

**Sample table**, under the file list, shows one row for each file with its role and time. **Columns…** adds columns such as batch, matrix, dilution factor or your own. **Phases and times**, in the same window, sets the phase of each file (for example dark adsorption or irradiation), its reactor and its two durations.

**Import CSV/TSV** reads a table with a `filename` column. It lists what would change and the rows that match no open file; **Apply metadata** writes the values, and Undo takes them back. The column `role` takes sample, blank, dark, infusion, standard or qc. `NA`, `n.a.`, `n.d.` or `missing` mark a value as missing. An empty cell keeps the value the file had. New columns are added if you leave the box ticked.

To save the table, press Ctrl/⌘+K, choose **Series statistics** and open **Sample metadata**: **Export TSV** writes your values, **Download template** gives a table to fill in. On the command line, [`sample import`](../cli/ref-sample.md#sample-import) and [`sample export`](../cli/ref-sample.md#sample-export) read and write the same table.

A ⚠ in the table marks a file whose instrument, method, m/z range or concentration unit differs from the rest of its experiment, the same sample listed twice, or two polarities of a sample that disagree. Nothing is changed.

## Large files

On the site, files above 50 MB are not copied into memory: they stay on disk and are read in blocks. Above 300 MB the browser does not keep them across a reload, so you load them again after reopening the page. The desktop app has no such limit. For high-resolution data, centroided files (the vendor's peak picking) are much lighter than profile files: see [High-resolution files](../hr/files.md).

## What is kept

The session, drawings and progress stay in the browser's storage and come back when you reopen the page on the same computer and browser. "New session" in the header asks what to clear: "Close the files" keeps drawings, libraries and settings, "Restart app" also loads mzLab again from scratch. "Forget everything", in the settings (gear), removes everything stored: copies of files, drawings, saved molecules, libraries and settings. Files you saved yourself are not touched. See [Privacy](../about/privacy.md).
