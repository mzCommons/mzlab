# Chromatograms (TIC, BPC)

A chromatogram panel shows the TIC (sum of all ions in each scan) or the BPC (the most intense ion of each scan) of every visible file. Retention time runs across in minutes, intensity up.

![TIC of the example Full Scan files with the cursor line and the spectrum below](../img/chromatogram.png)

## Pick a time

- A click moves the dashed cursor line to that time; the spectrum panel shows that scan.
- Dragging picks a range: the spectrum becomes the average of its scans.
- A double click, or Enter, opens the spectrum at that time in a new panel.

Under the pointer a small box shows the time. With more than two files ticked in the list, it also names the files. With one trace, the panel bar shows the intensity.

## See which ion makes a peak

Pass the pointer over a peak of the TIC or BPC. A shaded area shows the ion that makes the peak and every other time where that ion appears, on the same scale. A background ion that stays high all along the run is not chosen. Where nothing rises above the noise, no area is drawn.

With the arrow keys or on a touch screen, the area follows the dashed cursor line and the m/z of the ion is written beside it. Esc removes it. The command line gives the same ion with `mzlab-cli trace tic-ion FILE --rt MIN`.

## Scroll through the scans

With the cursor on the chromatogram, ← and → move one scan; held down they scroll at about 15 scans per second. Shift + ← → jumps 5 scans. Space starts and stops automatic scrolling, from the cursor to the end or back and forth inside a selected range; Esc or a click stops it. Watching the spectrum while you pass over a peak shows which ions rise and which fall.

The padlock ("Lock y scale") is in the panel bar when a spectrum is the active panel. It locks the intensity axis while you scroll, so the same peak keeps the same height.

## Options

| Option | What it does |
|---|---|
| Smoothing | changes the drawing only; areas are always computed on the raw signal |
| Overlaid, stacked, cascaded | all traces on one baseline, one row per file, or each trace shifted from the one before |
| Peaks | labels with the RT of each peak |
| Log scale | shows weak signals next to strong ones |
| Correction | none, subtract another file (a blank), subtract the average of a stretch without peaks, automatic background, or a baseline fitted under the peaks (flat window, polynomial, arPLS) |

"Amplify region…" (right click) draws a range of the chromatogram larger, so that a weak peak is visible beside a strong one.

## Zoom

Drag with the magnifier over the range to enlarge it; Ctrl (⌘ on a Mac) + wheel zooms around the pointer. The button next to the magnifier returns to the full view. On a trackpad, pinch to zoom the time and use two fingers sideways to pan.

Integration is done on an XIC, an MRM trace or a UV trace at one wavelength, not on the TIC: see [Peak integration](integration.md).

## Layouts

Save panel layout writes the arrangement of the open panels (kind, trace, m/z, ranges, options) to a small file. No data and no file path go into it. Apply panel layout reads such a file on the current file or on every open file of the view; a panel a file cannot show is skipped and listed. The command line checks a layout with `mzlab-cli layout check`.
