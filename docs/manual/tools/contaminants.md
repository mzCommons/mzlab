# Known contaminants

![The Known contaminants panel: search by m/z, the built-in lists and the matches](../img/contaminants.png)

"Libraries ▸ Contaminants" in the toolbar opens the lists of contaminants and known background substances: the built-in laboratory contaminants and the suspect lists you load. The built-in ones are the known contaminants of LC-MS, the additives of plastics, rubber and polymers, and the products of personal care, cleaning and the lab. Search them by m/z, name or formula.

## Unit resolution

The search is by nominal m/z (±0.5 Da by default, sorted by closeness). At low resolution chance coincidences are frequent: a nominal match is only a clue. Look for homologous series too (PEG: Δ44 Da, siloxanes: Δ74 Da, solvent clusters). No flag appears on unit-resolution spectra by itself: right click on a peak and choose "Check contaminant".

## High resolution

The search is in ppm (5 ppm, for example). When the pointer is over a peak, the line "Compatible with a known contaminant" appears if a list entry matches. "Mark them on HR spectra" labels the matches on the spectrum.

## Your own lists

"Add list…" loads a CSV file with your suspects, such as a NORMAN suspect list; "Download template" gives an empty file with the right columns. They stay in the browser and are searched together with the built-in lists.
