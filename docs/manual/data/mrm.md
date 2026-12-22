# MRM transitions

"+ MRM transitions" opens the precursor > fragment traces of the MRM files, for example a quantifier and a qualifier transition of the same compound.

![MRM traces of the example calibration standards](../img/mrm.png)

## Integrating MRM traces

Drag over a peak: all visible files (up to 12 when the panel opens) are integrated in the same window, and one Ctrl/⌘+Z undoes the whole drag. Without quantifier and qualifier names in the file, the two transitions shown are the first two with the same Q1.

The "Manual integrations" table then appears below the panels, with the areas and the concentrations of the standards. Export it to Excel, or open the calibration line from it. See [Peak integration](integration.md).

"Ion ratio" in the table compares the ratio of the two transitions in each file with the median ratio of the standards. It shows two separate checks: the older bands of Decision 2002/657 (±20 to 50 %, by relative intensity) and the ±40 % of Regulation 2021/808. A pass is not proof of compliance.

## Smoothing

In MRM smoothing starts off (in Full Scan it starts on). Areas are always computed on the raw signal; smoothing changes only the drawing. With many points across a peak it adds nothing; with few points it can round the peak too much.
