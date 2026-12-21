# Known contaminants

![The Known contaminants panel: search by m/z, the built-in lists and the matches](../img/contaminants.png)

"Contaminants" opens the lists of contaminants and known background substances: the built-in laboratory contaminants and the suspect lists you load.

## Unit resolution

The search is by nominal m/z (±0.5 Da by default, sorted by closeness). At low resolution chance coincidences are frequent: a nominal match is only a clue. Look for homologous series too (PEG: Δ44 Da, siloxanes: Δ74 Da, solvent clusters). No flag appears on unit-resolution spectra by itself: right click on a peak and choose "Search contaminant lists…".

## High resolution

The search is in ppm (5 ppm, for example). When the pointer is over a peak, the line "Compatible with a known contaminant" appears if a list entry matches.

## Your own lists

Load CSV files with your suspects, such as a NORMAN suspect list. They stay in the browser and are searched together with the built-in lists.
