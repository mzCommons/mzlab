# Search and the command list

In **Data**, choose **Search** or press **Ctrl+K** (**⌘+K** on Mac). In a narrow window the toolbar can wrap onto a second row. The shortcut works even when the tool you want is out of sight.

You can search for:

- a number: an m/z is matched against adducts, neutral losses and [known contaminants](contaminants.md), each candidate with its error;
- `xic` before the number (`xic 317.1642`): the ion chromatogram of that m/z;
- an adduct with a neutral mass (`M+H 363.07`): the m/z of that ion and its chromatogram;
- a formula: its mass and the m/z of its adducts;
- a compound name of three letters or more, with or without an adduct (`caffeine M+Na`): the ion, its chromatogram and its rows in the table, from the compound catalogue and the contaminant lists;
- a command or a tool: every tool that is not in the toolbar is listed here by name and by keyword, for example "Isotope simulation", "List of the scans" and "Close all panels". A command shows only when it can act: "Reset layout" needs two panels side by side.

Use the up and down arrows to select a result. Press **Enter** to open it or **Esc** to dismiss the list. Mass matches show the error and tolerance.

## Try a command without opening a file

Type `peptide` and choose **Peptide** to [calculate masses and fragments from a sequence](peptide.md). For a list of transitions across SRM or PRM runs, open the runs and choose [**Peptide panel**](peptide-panel.md) instead.

![Search results for peptide with Peptide selected above Peptide panel](../img/search.png)

## Commands by name

Each command is listed under the name the box shows. The commands of a panel work on the panel in use, and those of the 3D view ("From above", "Side RT", "Side m/z") only while it is open.

### Adding panels

| Command | What it does |
|---|---|
| Add chromatogram | Opens a chromatogram panel below the others. |
| Add spectrum | Opens a mass spectrum panel below the others. |
| Add RT-m/z map | Opens the [RT-m/z map](../data/map.md), where each pixel is an m/z at a given RT. |
| Extract ion (XIC)… | Opens the [XIC](../data/xic.md) form. |
| Add MRM transitions | Opens a panel with the [MRM transitions](../data/mrm.md). |

### Layout

| Command | What it does |
|---|---|
| Panel on left, Panel on right | Moves the side panel to the left (Alt+Shift+←) or to the right (Alt+Shift+→). |
| Show or hide side panel | Shows or hides the side panel (Ctrl/⌘+B). |
| Place panel side by side | Puts the panel in use beside another one, in the same row. |
| Move panel up, Move panel down | Moves the panel in use one row up or down. |
| Panel at full width | The panel in use leaves its row and takes the whole width. |
| Equal widths | Gives the side-by-side panels of the row the same width. |

### Chromatograms and spectra

| Command | What it does |
|---|---|
| Smoothing of active chart | Smooths the active chromatogram. |
| Automatic integration in all panels | Turns the automatic peak integration on or off in every chromatogram panel. |
| Save figure or data of active chart… | Opens the download menu of the chart: picture, figure, Excel, CSV. |
| Display options | Sets the m/z decimals, the labels and the scale of the active chart. |
| Scan markers on spectrum | Shows or hides the MS² scan triangles on the active spectrum. |
| Remove contaminants from spectrum | Removes contaminant peaks from the active spectrum. |
| Open MS² scan of peak | Opens the MS² scan of the peak chosen with the right button. |
| Show gradient (%B) on chromatogram | Draws the %B gradient over the active chromatogram, with its axis on the right. |
| Show pressure on chromatogram | Draws the pump pressure over the active chromatogram, with its axis on the right. |
| Precursor tree | Shows the precursor tree of an MSn infusion file. |

### RT-m/z map

| Command | What it does |
|---|---|
| XIC from map | Opens the XIC of the sight's m/z in a new panel. |
| Spectrum from map | Opens the spectrum of the scan closest to the sight in a new panel. |
| Lock sight, Unlock sight | Freezes the sight where it is, so that the XIC and the spectrum stay (L); the second name frees it. |
| Mark point, Unmark point | Marks the point with its number, RT and m/z in the table, or removes the mark. |
| Reset zoom | Puts the axes back on the data range (0, Home or a double click). |
| From above | Looks straight down on the RT × m/z plane (key 1). |
| Side RT | Shows intensity against RT, like a chromatogram (key 2). |
| Side m/z | Shows intensity against m/z, like a spectrum (key 3). |
| Zoom out | Zooms the map out (key −, or the wheel). |
| Copy coordinates | Copies RT, m/z and intensity of the sight as text. |

### Series

| Command | What it does |
|---|---|
| Subtract reference (blank or t0) | Subtracts the reference from every file. |
| Series statistics | Opens the metadata, the time profile of an ion, the blank subtraction and the PCA. |
| Compare files in same chart… | With two files open, shows both in the charts; with more, opens the list of files to tick. |
| Study report | Writes a printable HTML report with the files, the instrument and the parameters. |

### Help

| Command | What it does |
|---|---|
| Help and about | Opens the box with the guided tour, the documentation, the contacts and the citation. |
| Keyboard shortcuts | Lists the keys that work in the page. |
