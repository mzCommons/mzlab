# Run Flow

Open files in Data or on the Flow page. With no file open, **Try example files** on the Flow page opens the list of the examples. A hidden trace stays in the batch if its file is checked.

The page shows the run as five steps: Files, Find peaks, Align, Identify and Export. Select a step to see its settings below. When the files have at least two different times, **Preview** appears under the settings: the peak height of the molecule relative to time zero (without a molecule, the total signal of each file) and the signals that are new or gone at each time.

1. Select Flow, between Data and Drawing. **Files** shows the files checked in Data. Clear a box to leave a file out.
2. Keep Automatic or choose a preset. Check the groups and the role of each file. The role is the one of the **Sample table**; if you did not set one there, Flow reads it in the name of the file. You can change the table with this page open. A file that cannot run is named with the reason. Start is off while no file can run. An infusion of the parent acquired with another LC method or instrument than the series stays with it: Flow uses it only for the MSn spectra of the parent. A pooled or QC file of another method is left out. A GC-MS file with electron ionization often does not say its ion mode: Flow runs it as positive and says so. If another file does not say it, the page asks, and the answer stays in the record of the run.
3. To change a setting, open its step. The step then says how many settings you changed. Reset goes back to the automatic values.
   In **Align** you can leave out the signals that the blank also shows, and the ones that do not repeat in the QC files. The first rule needs a file with the role blank, the second one three QC files. After the run the page says how many signals are left out, and **Show them too** brings them back in the table. The CSV has only the signals that stay.
   An empty field with **from the files** is measured in each file during the run. Write a number to use it for every file.
   **m/z tolerance** in **Find peaks** is for finding the signals, aligning them and filling the gaps. A step that has its own value in Advanced keeps it.
4. Open **Identify** to choose the libraries. Without a library the signals get no name: the page says so, before and after the run, and **Choose a library** opens this step. **Installed libraries** lists the ones on your computer that fit the ion mode of the files, with their size. All of them are searched: clear a box to leave one out.
   **Libraries** opens the Libraries window, where you download a library (with its size) or add a file of your own. A new library appears in the list when it is ready. A plan can omit the match step for incompatible data.
   With accurate-mass files you can also check **Possible formulas**, **Known contaminants** and **Chlorine and bromine**, or **Select all**. The number is the largest distance in ppm from the measured mass. Contaminants and isotope patterns have a tab of their own in the results. If a signal has an MS2 spectrum (data-dependent, targeted or independent acquisition), Flow also compares the fragments of its most intense spectrum with each formula and uses them for the order. A formula also moves up when the fragment formulas it gives are found under other compounds of the study too. With five fragments or more it also adds formulas that the MS1 search did not list, for example with fluorine, when the fragments support them; a signal can then list up to 25 formulas. A signal without MS2 keeps the order from the MS1 spectrum. After the run, the page of a compound lists the best five, each with its mass error, its share of the score and, with MS2, the number of fragment peaks it explains. With MS2 the page also says how often a first formula like this one is right: a probability from 10 to 90 %, measured on public mixtures of small molecules. Several formulas often fit one mass, so a formula from this list never becomes the name of the signal.
   **Rising and falling signals** needs samples at two times or more. **Values to check** finds areas, widths and masses that look wrong. Both have their tabs in the results.
   **Suspect lists** takes your own lists of compounds, as CSV or `.mzsus`: **Add list…** chooses the files and **Example CSV** downloads one to fill in. A CSV has a column `inchikey` or `smiles`, and one of `formula` or `mass` (neutral). It can also have `name`, `rt` and `fragments`. Flow looks for them by mass. After the run the tab **Suspects** has the signals that fit, and the page of a compound lists its suspects.
   A CSV row can also be a polymer. Flow then looks for its short chains, and no signal of the polymer itself is needed. Write `smiles` with two open ends (`*CC(Cl)*`) or `repeat_unit` (`C2H3Cl`), and the chain lengths in `n` (`3-12`).
   `ends` takes the two ends of the chain, as in `H/OH;H/acid`. A group is written as a formula. The words `alkene`, `carbonyl` and `acid` mean a change of the last atom of the chain. If the column is empty, Flow tries all the pairs of `H`, `OH`, `alkene`, `carbonyl` and `acid`. `loss` takes a molecule that the chain can lose, up to three times (`HCl`) or up to the number you write (`HCl:5`).
   Many chains can fit one mass. A signal is stronger evidence when three or more lengths elute in order: the page of the compound then says **in a series** and gives the lengths.
   **Regulatory lists** looks up each compound that a library names. The tab **On lists** has the ones found. **Choose…** selects the lists.
   To look for transformation products (TP), select **One molecule** under **What to look for** and write it in **Molecule to study**: a name from the list or a formula. The page says how it read the molecule and from which m/z the search starts. **All signals** compares the files without a molecule.
   Choose the ion if the automatic one is not right. Under **Reactions** select **Degradation** (with what the water holds: nitrate or nitrite, chlorine or bromide, ozone) or **Metabolism**.
   Under **Chromatography** say how the column separates: **Reversed phase** (a later product is less polar), **HILIC** (a later product is more polar), or **Other** and **Unknown**, where the retention time judges no product. **Auto** reads the column text and the gradient of the method of the files (two lines show the column as the file writes it and the range of its %B; today only Waters files name the column), and takes Unknown when they say nothing clear, so the retention time judges no product. A column you type wins.
   **One polymer** starts the search from a repeat unit, a range of chain lengths and, if you want, the end groups and a molecule that the chain can lose. It needs high-resolution files. If the roles and times of the files are right, check the box to add the kinetics. The table then says how each signal goes over time (**Course**) and what supports each product (**Evidence**).
5. In **Export**, select Save plan for a group to keep its plan. Keep its inputs separately.
6. Select Start. The five steps show which one is running and which file it is on. Cancel stops the run. A partial group can have results for only some files.
   After a partial run the page says **Partial results** and names each omitted file with the reason. Select **Retry with the same settings** to run it again.
   You can work in Data during the run. A message tells you when Flow has finished and opens the results.
7. The same five steps now show the results: files done, peaks found, signals in every file, signals with a name and files to save. The table is below; see [The table of results](#the-table-of-results).
   With accurate-mass files in both polarities, the tab **Both polarities** has the compounds that both show, and **Export** has their pairs.
   Open **Export** to save the batch report and the outputs before you select New run. Each file has a line that says what it is for. With a molecule, the column `tp_status` of the CSV says what each row is. The mzTab-M file has the areas and not the names. The files that each step wrote are under **Files of the single steps**. New run clears the results from the page and keeps your settings, libraries and molecule while the files are the same. Reset goes back to the automatic values.

## Compare values

To see what a setting changes, open **Compare values** under the settings. Choose a **Parameter**, for example **Minimum height**, and write its **Values**: a list (`1e6, 1e7`), a range (`first:last:step`) or both. `auto` is the value of the plan. **Add parameter** adds another one, and **Runs** tries every combination or one value at a time. The page says how many runs it makes and how many steps they share. Then select Start. This does not work with a custom plan of the canvas.

One table gives the features, products, named signals and signals with MS² of each run, and what no other run has. **Open** shows the results of a run, **Back to the comparison** returns and **Save sweep.csv** saves the table. On the command line use `mzlab-cli flow sweep FILE... --vary det.min_height=1e6,1e7 --out DIR`.

## Queue several studies

While a run goes on, **Add study** opens the settings again. Choose the files, the molecule and the values, then select **Add to queue**. The studies run one after the other, each with its own settings, and a study that fails does not stop the next ones. The queue lists the state of each study: **Cancel** stops a study that is waiting, **Open** shows its results and **Back to the queue** returns. On the command line, `mzlab-cli flow queue` runs a list of jobs in the same way.

## The table of results

With a molecule the table opens on the tab **TP** (the molecule and its products); **All** has every signal and **With a name** only the ones Flow could name. Other tabs appear when the run has something for them.

Each row has the name of the signal (without one, its m/z and retention time), the m/z, **Δm/z** from the molecule with the formula of the change, the retention time, the highest sample, a small curve of the areas over the time of the samples (**Trend**, from zero to the largest area of the row; samples without a time have a bar for each file; two experiments at the same times have a curve each) and in how many files it was found. **Level** is there only when a row has a level. With a blank, the table also has the mean of the blanks and **Ratio**, the highest sample divided by the mean blank; each polarity is compared with its own blanks. Signals at least 3 times above the blank then come first, unless the run has a molecule.

- With a molecule, **Structure** draws it for each product. The light area is what stays (**Kept**); the outline is where the change can be (**Possible site**). A row without marks has no zone that the spectra support.
- At unit resolution, **Δm/z** has one decimal, like the m/z. A product without a proven formula shows the loss or gain of the molecule that fits the nominal mass: the formula when only one fits, else **n possible**, with the list in the tooltip. They are proposals, not assignments.
- Select a column heading to sort; select it again to reverse the order, and a third time to remove it.
- **Columns** shows or hides columns, for example **Largest area**, **Ion** and **MS²**. The browser remembers the choice.
- **Search**, **Level** and **More filters** (RT, m/z, area, MS², trend) reduce the rows. With a blank there is a filter on the ratio too.
- **Export** saves the table as CSV or Excel, with the rows shown or all of them. On the command line, `mzlab-cli flow results` does the same.

A wide table scrolls sideways; the name and the m/z stay in place. **Show more** adds up to 100 rows. After a search for products, a note beside the name says what the name does not: a possible product, a signal also in the controls, a signal not explained.

## The card and the page of a compound

Select a name to open its card beside the table (under it on a narrow window). The card shows the chromatogram in every sample, the mass spectrum at the chosen time, the area over time, where the molecule changed when the data say it, and the areas by file. Click the chromatogram to change the time of the spectrum. The arrows go to the next row and **×** or Escape closes the card. Drag the bar between table and card to resize them.

**All details** opens the full page of the compound; **Results** or Escape goes back. The page shows only what the data have:

- the m/z, the retention time and, for a product, its difference from the molecule and the reaction;
- **Chromatogram**: the signal in every sample on one scale, with the integrated peak shaded;
- **MS²**: the spectrum against the one of the molecule, or against the library, with the shared peaks in colour;
- **Where it changed**: the part of the molecule that the MS² points at (high resolution only);
- **Area over time**, **Areas** and **Isotopes** of the formula, measured and expected;
- other formulas, other ions, retention time and known molecules, closed until you select them.

The small buttons copy a value, the table or a figure. **Copy** takes the facts of the compound. **Open in Data** shows the XIC of every file.

The drawings come from the indexes of your files. If they are missing, the page names the files to open in Data. A result that you open again does not carry the library: run Flow again to see the library spectrum. A row of an MRM run is a transition, and its chromatogram is in Data.

Before you start, each file says whether it has MS2 spectra. A library search needs them.

## Every step and setting

Select Advanced to open the canvas. It fills the window and shows the plan of the page. Add steps, change every setting and save the plan there. If the files make more than one group, choose the group next to **Back to Flow**.

Select **Open…** at the top of the page to use a saved plan again. If its files are open, Flow runs that plan. If other files are open, Flow takes its settings for them and names the steps it could not use.
The canvas has the five columns of the page. Select a card to see and change its settings on the right. Use Add step under a column to tick the steps you want, or Select all, and add them together. A grey step says what it needs. With a molecule, the step **Transformation scheme** draws how the products come from it: Export then has the figure and the table (CSV). Templates, the list of steps and the command for the terminal are under More. Undo gives back what the canvas had before.
Select **Back to Flow** to return. A changed value becomes a setting of the page. A larger change, such as a new step or another sample list, makes a **custom plan** for that group: Start runs it as you built it, and the settings of the page do not change it. **Use the automatic plan** drops it.
Files are chosen on the page. A file that the custom plan does not read is left out and named. With some added steps, a run in the browser has no complete record and cannot be saved as one file. Its single outputs can.

## Parent ions in MS²

The step **Parent ions in MS²** looks for the fragment ions of the molecule in every MS² scan of the run, also in the scans of other precursors. In Advanced, select **Add step** under **Identify**, open **More steps** and tick **Parent ions in MS²**.

Open **Inputs of this step**. In the site, disconnect the centroided spectra and add your data files as the runs: with centroided spectra the step says that it needs the desktop app. Write the ions in **Parent ions**, separated by commas, or connect a table that holds an infusion of the parent, and the strongest peaks of its MS² are used. A run before the treatment is optional: its own scans are taken out of the search.

The card lists the groups of scans that hold the ions, with retention time, m/z, difference from the molecule and the ions kept and moved. It gives the number of groups that chance finds when the ions are moved, and draws the parent for each group: a light area where the structure stays, an outline where the change can be. It is evidence only and changes no score.

## Limits

The search for transformation products needs the signal of the molecule in the files. Without it the table stays, with no products, and the page says why. MRM files get no search. For unit-resolution files the proposed products are saved in a separate file. Different compounds can have the same m/z there: confirm a product with its MS2 spectrum or a standard.

The table shows the highest area of each signal among the samples. An area is the peak alone: the background beside it is taken out, in measured and in filled values. Open the row for the area in every file. An absent area is shown as a dash. Zero is a measured value. A filled peak does not count as a detection.

## Optional reports

Flow opens the attribution table by default. Open **Export** and expand **Optional reports** in settings to select reports for each group. You can also select them after the run. Choose **Run selected reports** to apply a changed selection. Cancel stops the optional work and keeps the previous evidence visible.

Each report lists missing inputs. Expand an input to see what to supply. **Add report inputs (JSON)** selects a local supplement for this group. Run the reports again to use it. The supplement can contain the samples, columns, quantities, known background and report settings described in the [report input format](../agenti/flow-reports.md). Only selected reports run. The table and run record always come from the group. If a run has no record, rerun it with complete inputs.

Older offline builds may show only input checks. **Inputs ready** describes the available data. A method may still have too few observations to produce a result. Expand **Results and methods** where available to inspect the engine's counts, denominators and method. A partial or failed report does not remove other results.

In **Source evidence**, filter by signal name or row key. The count shows matching rows out of all rows. Open a row for injection states, measured areas and exclusions. Select a linked injection to open its file in Data. Return to Flow to see the same results without repeating the analysis. Export filtered evidence to keep the current order, filter and source keys across all matching pages. Full report JSON and the run manifest are separate downloads. **Open a saved report (JSON)** shows a downloaded report again without a new run. Its **XIC**, **Spectrum** and **QC trace** buttons work when the files are open in Data.
