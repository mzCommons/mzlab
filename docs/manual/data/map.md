# RT-m/z map

The map draws every ion of a file as an image: retention time across, m/z up, intensity as colour. Compounds appear as spots. The map shows the data; it does not identify anything.

![RT-m/z map of an example Full Scan file](../img/map.png)

## Moving around

| Gesture | Action |
|---|---|
| Wheel | zoom on both axes around the pointer (Shift: RT only, Alt: m/z only) |
| Drag a box | enlarge that region |
| ⤢, 0 or Backspace | whole view |
| Ctrl/⌘+Z | undo the last action |
| M | sight on or off |
| L | lock the sight |
| ? | list of every gesture |

The zoom is real: after a moment the region is computed again with finer bins.

## The sight

The sight is a crosshair that reads file, scan, RT, m/z and intensity. Next to the map it shows the spectrum of that scan (same m/z axis), and below it the XIC of that m/z (same RT axis). Holding Shift while you move keeps the sight on one row or one column. "Mark" records the point with its number, RT and m/z in a table.

A right click opens the menu: extract the XIC or the spectrum into a new panel, lock the sight, reset the zoom.

## 2D and 3D

The 3D view draws the same data as a surface you rotate by dragging; it opens on the whole file. To pick an area or extract an XIC, use the 2D view. "Automatic background" removes the lines present all along the run.

## Comparing two files

"Correction ▸ Subtract file" shows the difference between the file on screen and another: orange where the file shown is more intense, blue where the other is. It is a quick way to see what appears with a treatment. If the two files have very different intensities, normalize them to their maximum first.
