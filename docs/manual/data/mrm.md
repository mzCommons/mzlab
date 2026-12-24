# MRM transitions

MRM files open with a panel of their precursor > fragment traces, for example a quantifier and a qualifier transition of the same compound. With one file each transition has its color. With several files each file has its color, as in the file list, and the line width tells the transitions apart (with more than six transitions the color stays that of the transition). "+ MRM transitions" adds another panel. If the file has a UV detector, its trace opens from the menu of the transitions: see [UV detector](uv.md).

![MRM traces of the example calibration standards](../img/mrm.png)

## Integrating MRM traces

Drag over a peak: one transition, the one whose trace is nearest to the point where the drag starts, is integrated in the same window in all visible files (up to 12 when the panel opens). One Ctrl/⌘+Z undoes the whole drag. For the other transition, right click on the integrated peak and choose "Same window on all channels". If another MRM panel shows the other transition of the same compound, it is integrated there too. To be sure of the transition, leave only that one ticked in the "Transitions" menu. Without quantifier and qualifier names in the file, the two transitions shown are the first two with the same Q1.

The "Integrations" table then appears below the panels, with the areas and the concentrations of the standards. Export it to Excel, or open the calibration line from it. See [Peak integration](integration.md).

"Ion ratio" above the table needs both transitions integrated. It compares the ratio of the two transitions in each file with the median ratio of the standards. It shows two separate checks: the older bands of Decision 2002/657 (±20 to 50 %, by relative intensity) and the ±40 % of Regulation 2021/808. Both texts also ask for a matching retention time, which this check does not test. SIM ions have a ratio too, when their windows have the same name; add "quant" to the name of the quantifier, or mzLab takes the most intense ion.

## Smoothing

In MRM smoothing starts off (in Full Scan it starts on). Areas are always computed on the raw signal; smoothing changes only the drawing. With many points across a peak it adds nothing; with few points it can round the peak too much.
