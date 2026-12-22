# MS2 views

## MS2 scans of one precursor

In a data-dependent file the MS2 scans of the same precursor can be browsed from the MS² panel: the buttons ‹ and ›, "Previous MS² of this precursor" and "Next MS² of this precursor", show the position (i/n) and move along the scans of that precursor. Shift+click moves to the previous or next scan in time, like the arrow keys. The triangles on the spectrum mark the MS2 scans (command "Scan markers on spectrum"), and a click on a marked peak opens its MS² scan (command "Open MS² scan of peak").

## Compare two MS2 spectra

This works on the MS² spectra of unit-resolution files. Right-click the spectrum and choose "Compare with another MS2 spectrum…". Each side, A and B, has a file, a precursor m/z and a retention time (a single time or a range from and to). Two options adjust the comparison:

![Two windows of the same MS2 ion compared: the cosine, a mirror plot and the table of matched ions.](../img/ms2-compare.png)

- "m/z offset" takes some Da off one side, or measures it on a known ion with `auto:MZ@RT`. The offset used is written in the result.
- "Bin tolerance" is the largest distance between two bin centres that still match; 0 is the same bin. "Collision energy tolerance" gives a warning when the two spectra differ by more.

"Compare" gives the cosine, the number of matched bins, a mirror plot (A above, B below, matched ions joined by lines) and the lists "Matched ions", "Only in A" and "Only in B" with their intensities. A sample with no MS2 scans says so.

## Precursor tree and fragmentation graph

For an MSn infusion file, "Precursor tree" shows the precursor tree of the file, and "Fragmentation graph" draws the graph of an ion you give as a formula (with charge or adduct) or choose from a molecule. "Show graph" draws it. The neutral losses are named with their mass, ppm error and confidence (high, medium or low), and when you enter a structure the graph lists which bond breaks fall within the m/z window. These are clues for reading the fragments, not an identification, and they change with the chosen formula and the energy. The same graph is available on the command line as [msn](../cli/ref-msn.md).
