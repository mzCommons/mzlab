# RT-m/z map

The map draws every ion of a file as an image: retention time across, m/z up, intensity as color. Compounds appear as spots.

![RT-m/z map of an example Full Scan file](../img/map.png)

## Moving around

| Gesture | Action |
|---|---|
| Ctrl/⌘ + wheel | zoom on both axes around the pointer; the wheel alone scrolls the page |
| Shift + wheel, Alt + wheel | zoom RT only, zoom m/z only |
| Drag a box | enlarge that region |
| ⤢, 0 or Backspace | whole view |
| Ctrl/⌘+Z | undo the last action |
| M | sight on or off |
| L | lock the sight |
| ? | list of every gesture |

After a moment the enlarged region is computed again with finer bins.

## The sight

The sight is a crosshair that reads file, scan, RT, m/z and intensity. It is off at the start: press "sight" in the panel bar, or M with the map in use. Next to the map it shows the spectrum of that scan (same m/z axis), and below it the XIC of that m/z (same RT axis). Holding Shift while you move keeps the sight on one row or one column. "mark" (or "Mark point" in the right-click menu) records the point with its number, RT and m/z in a table.

A right click opens the menu: extract the XIC or the spectrum into a new panel, lock the sight, reset the zoom.

## 2D and 3D

The 3D view draws the same data as a surface you rotate by dragging; it opens on the whole file. Right-click in the 3D view for **From above** (key 1), **Side RT** (key 2) and **Side m/z** (key 3). To pick an area or extract an XIC, use the 2D view. "Automatic background" removes the lines present all along the run.

## Feature table

The feature table button of the map detects the peaks of the open files, aligns them across files and fills the gaps. It works at unit resolution and at high resolution. You see and set the parameters before it runs, and you can download them as a plan to repeat the run. Each row is a feature with its m/z, RT and area in every file.

## Comparing two files

"Subtract file", in the menu of the "Background correction" button, shows the difference between the file on screen and another: orange where the file shown is more intense, blue where the other is. It is a quick way to see what appears with a treatment. If the two files have very different intensities, normalize them to their maximum first.
