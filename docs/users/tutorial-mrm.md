# Tutorial: quantify one compound from MRM files

You will open four calibration standards and a few samples, integrate one compound in all of them, build the calibration line, and keep the table. It takes about 15 minutes. The same job from the command line follows, for scripts and AI assistants.

The files are the MRM example set of the site (`MRM-Std-*` and `MRM-Sample-*`): a SCIEX 3200 QTRAP run in unit resolution, ESI positive, one compound followed by two transitions, 364.1 → 194.1 (quantifier) and 364.1 → 152.1 (qualifier). The files are CC0 and ship with the site, so anyone can repeat every step. A public MRM dataset named by its accession is not in this tutorial yet; it will replace these files when its row is on main.

You need a recent browser and nothing else. Your files, and these, never leave your computer.

## In the browser

1. Open <https://mzcommons.github.io/mzlab/>.
2. Click "Try example files" and pick the low-resolution MRM group. The nine files load together, with the first one on screen: four standards (0.6, 2.4, 7.2 and 18 ppm) and five samples taken from 0 to 30 minutes of treatment.
3. Look at the file table. The concentration of each standard and the time of each sample come from the file names. If a value is wrong, correct it before you go on.
4. Tick the box of the MRM group in "Files". The panel now draws the quantifier and the qualifier of every file, one color per transition.

   ![MRM traces of the example standards](../manual/img/mrm.png)

5. Check the peak. Both transitions should peak at the same time (about 14.3 min here). A qualifier that peaks elsewhere means the quantifier is not your compound.
6. In the "Transitions" menu of the panel leave only 364.1 > 194.1 ticked, the quantifier. Drag across the peak, from just before it to just after it (14.2 to 14.55 min). Every visible file is integrated in the same window. If one file needs another window, drag its bars. Ctrl/⌘+Z undoes the whole drag. To add the qualifier, tick it again, right click on the integrated peak and choose "Same window on all channels".
7. Tick "S/N" above the table and press "choose the noise zone" on a row. Then drag a stretch with no peak: the column "S/N (noise zone)" gets its value. The zone belongs to that file; "Share noise region across trace files" (right click on the peak, under "More panel actions") gives it to all.
8. Read the "Manual integrations" table below the panels. Each row has the file, the apex RT, the area, the height, the S/N and the concentration of the standards.

   ![An integrated peak and the table of areas](../manual/img/integration.png)

9. Check the apex RT of each standard. A shift of a few seconds is normal; a jump of half a minute is a wrong peak.
10. Click the xlsx button above the table. You get an Excel file with the areas.
11. Click "Calibration line from the standards of the sample table". The Calibration window fits the area of the four standards against their concentration; choose the model and the weight. Report the equation and R². Look at the accuracy of each standard before you trust the line: at the lowest standard a curve can bend. You can also fit the line in Excel, R or Python from the file of step 10.
12. Read the amount in each sample in the same window. Keep only results inside the range of the standards (0.6 to 18 ppm here) and say so in the report.
13. Write down what a reader needs to repeat the work: the mzLab version (the "i" button), the transitions, the integration window, the S/N definition, and that areas come from the raw signal, whatever smoothing you chose for the drawing.
14. [Cite mzLab](../manual/about/cite.md).

## From the command line

Use the same files and the same window. Each command writes data on stdout and progress or errors on stderr, and `--json` gives stable keys. Run them in the folder that holds the files.

1. List the channels of a file. The ids of the transitions are in the answer.

   ```
   mzlab-cli file channels MRM-Std-2.4ppm.mzML
   ```

2. Let the engine find the peaks of all four standards. This is a first look: it also lists the small peaks outside the compound's window, which you do not integrate.

   ```
   mzlab-cli peak table MRM-Std-0.6ppm.mzML MRM-Std-2.4ppm.mzML MRM-Std-7.2ppm.mzML MRM-Std-18ppm.mzML --auto --json
   ```

3. Write your window to a file. `a` and `b` are the edges in minutes, `"baseline":"edges"` draws the baseline between them as the browser does (without it the area goes down to zero), `file` is the position of the file in the list above (0 is the first) and `tr` the transition (0 is the quantifier).

   ```
   echo '{"windows":[{"file":0,"tr":0,"a":14.2,"b":14.55,"baseline":"edges"},{"file":1,"tr":0,"a":14.2,"b":14.55,"baseline":"edges"},{"file":2,"tr":0,"a":14.2,"b":14.55,"baseline":"edges"},{"file":3,"tr":0,"a":14.2,"b":14.55,"baseline":"edges"}]}' > window.json
   ```

4. Integrate the windows. The table is CSV with area, height, S/N and the apex RT of each file.

   ```
   mzlab-cli peak table MRM-Std-0.6ppm.mzML MRM-Std-2.4ppm.mzML MRM-Std-7.2ppm.mzML MRM-Std-18ppm.mzML --windows window.json --out areas.csv
   ```

5. Fit the line from `areas.csv` with the tool you like. The concentrations are in the file names; the areas are in the `area` column.
6. Check the exit code of every step (0 is success, 2 a usage error, 4 an unreadable file) and keep `--json` output next to your results. `mzlab-cli commands --json` lists every command and flag.

## Script for a 3-minute video

One line per scene, in order.

1. 0:00. The start page: "Try example files", MRM group. Say that nothing is uploaded.
2. 0:15. The nine files in the table; point at the concentration read from the file name.
3. 0:30. Tick the MRM group: quantifier and qualifier, same apex.
4. 0:50. Leave the quantifier alone in "Transitions" and drag over the peak; all files integrate at once. Undo and redo with Ctrl/⌘+Z.
5. 1:15. Tick "S/N", choose the noise zone, drag a stretch of baseline.
6. 1:30. Scroll to the table; show the apex RT column and the areas.
7. 1:50. Open the Calibration window from the table; show the line and the accuracy of the standards.
8. 2:20. Read the amount in a sample; show that it falls inside the standards.
9. 2:35. The same job in a terminal with `peak table --windows`: same areas.
10. 2:50. The "i" button: the version and "Cite mzLab". End on the citation.

## Check yourself

The areas from the browser and from `peak table` come from the same engine and must agree for the same window and the same baseline. If they do not, compare the start and end columns first (the browser moves each edge to a measured point), then the baseline.
