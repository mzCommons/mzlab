# Run Flow

Open files in Data. Check the files to include in the Data table. A hidden trace stays in the batch if its file is checked.

1. Select Flow, between Data and Drawing. The page shows the files checked in Data. Clear a box to leave a file out.
2. Keep Automatic or choose a preset. Check the groups, roles and excluded files.
3. To supply a local library, select an MSP or MGF file. A plan can omit the match step for incompatible data.
4. Select Save plan for a group to keep its plan. Keep its inputs separately.
5. Select Start. Cancel stops the run. A partial group can have results for only some files.
   You can work in Data during the run. A message tells you when Flow has finished and opens the results.
6. Check the group status. Save the batch report and the available outputs before you select New run. New run clears the results from the page.
   Select a signal to inspect its stable key, alternatives and file states. Show more adds up to 100 rows.

## Every step and setting

Select Advanced to open the canvas. It fills the window. Add steps, change every setting and save the plan there.
Main steps and All steps set how much of the plan the canvas shows. Back to Flow closes the canvas and keeps its plan.
The canvas has its own plan. A change there does not change the settings on the Flow page.

## Limits

The batch engine cannot search for transformation products (TP). The TP box stays off. The TP filter shows only signals already marked as products in the table.

An absent area is shown as a dash. Zero is a measured value. A filled peak does not count as a detection.

## Optional reports

Flow opens the attribution table by default. Expand **Optional reports** in settings to select reports for each group. You can also select them after the run. Choose **Run selected reports** to apply a changed selection. Cancel stops the optional work and keeps the previous evidence visible.

Each report lists missing inputs. Expand an input to see what to supply. **Add report inputs (JSON)** selects a local supplement for this group. Run the reports again to use it. The supplement can contain the samples, columns, quantities, known background and report settings described in the [report input format](../agenti/flow-reports.md). Only selected reports run. The table and run record always come from the group. If a run has no record, rerun it with complete inputs.

Older offline builds may show only input checks. **Inputs ready** describes the available data. A method may still have too few observations to produce a result. Expand **Results and methods** where available to inspect the engine's counts, denominators and method. A partial or failed report does not remove other results.

In **Source evidence**, filter by signal name or row key. The count shows matching rows out of all rows. Open a row for injection states, measured areas and exclusions. Select a linked injection to open its file in Data. Return to Flow to see the same results without repeating the analysis. Export filtered evidence to keep the current order, filter and source keys across all matching pages. Full report JSON and the run manifest are separate downloads.
