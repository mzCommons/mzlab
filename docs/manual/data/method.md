# Method and file details

## Acquisition method

With a file open, press **Ctrl+K** (**⌘+K** on Mac), type `method` and choose **Acquisition method**. This works even when the toolbar is narrow.

The window shows what the instrument measured, including the experiment type (Q1, EMS, MS², MRM), instrument, polarity, mass range, MRM transitions and the method parameters. With a SCIEX `.dam`, Waters `.EXP` or Shimadzu `.lcm` method loaded next to the data, its settings are compared with what the file holds.

## Scan header and scan list

With a high-resolution file open, choose the arrow beside **Scan**. The dot marks the current view. Press **Esc** to close the menu without changing it.

![Scan menu with Header of the scan selected above List of the scans, Precursor tree and Fragmentation graph](../img/scan-menu.png)

- **Header of the scan** shows the details recorded for the scan under the cursor.
- **List of the scans** shows each scan with its time, level, precursor and polarity.
- **Precursor tree** and **Fragmentation graph** open the [MS² tools](../hr/ms2.md#precursor-tree-and-fragmentation-graph).

![The list of the scans of a high-resolution file beside its chromatogram and spectrum](../img/scan-list.png)

For a high-resolution file, open **Search** (Ctrl/⌘+K) and choose **File and instrument**. This opens **Method** with details about the instrument, software and run.

## MSn experiments

Data-dependent files list their MSn experiments in the "MSn tree" window, grouped by precursor. With MS3 or higher there are two tabs: the list of experiments and the tree of precursors and fragments.
