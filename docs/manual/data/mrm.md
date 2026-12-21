# MRM transitions

"+ MRM" opens the precursor > fragment traces of the MRM files, for example a quantifier and a qualifier transition of the same compound.

![MRM traces of the example calibration standards](../img/mrm.png)

## Integrating MRM traces

Drag over a peak: all visible files (up to 12 when the panel opens) are integrated in the same window, and one Ctrl/⌘+Z undoes the whole drag. Without quantifier and qualifier names in the file, the two transitions shown are the first two with the same Q1.

Then open the integration table from the table icon of the panel: areas, and the concentrations of the standards read from the file names. Export it to Excel. See [Peak integration](integration.md).

## Smoothing

In MRM smoothing starts off (in Full Scan it starts on). Areas are always computed on the raw signal; smoothing changes only the drawing. With many points across a peak it adds nothing; with few points it can round the peak too much.
