# Known contaminants

![The Known contaminants panel: search by m/z, the built-in lists and the matches](../img/contaminants.png)

The "Contaminants" tab of the "Libraries" window holds the lists of contaminants and known background substances: the built-in laboratory contaminants and the suspect lists you load. The built-in ones are the known contaminants of LC-MS, the additives of plastics, rubber and polymers, and the products of personal care, cleaning and the lab. Search them by m/z, name or formula.

## Plastic additives

The list "Plastic additives" has antioxidants and their breakdown products, light stabilisers, slip agents, plasticisers, flame retardants, rubber chemicals and antistatic agents. It includes the ethoxylated alkylamines with chains from C8 to C18 and 2 to 4 ethylene oxide units. Each entry says what the substance is used for and where its data come from.

A row of a feature table that matches one of them gets a tag. It is not removed: the additive can be what you study. A match of the mass is a possible identity, not a proof. When a row has an MS2 spectrum, the tag in the feature table uses it. In a Flow plan, you can connect the MS2 spectra to the background step. mzLab then says how many published fragments of the ethoxylated alkylamines each spectrum has. Isomers can give the same fragments.

## Check a list of assignments

"Check assignments…" checks a table of assignments that you wrote by hand. Paste it, or open a CSV or TSV file, with the columns `name`, `ion`, `mz` and `formula` or `smiles`. The report lists problems line by line, such as a mass outside the tolerance or a structure that gives a different formula. Your table is not changed. On the command line use `mzlab-cli table check`.

## Unit resolution

The search is by nominal m/z (±0.5 Da by default, sorted by closeness). At low resolution many compounds match a list by chance. A homologous series makes a match more likely (PEG: Δ44 Da, siloxanes: Δ74 Da, solvent clusters). No flag appears on unit-resolution spectra by itself: right click on a peak and choose "Check contaminant".

## High resolution

The search is in ppm (5 ppm, for example). When the pointer is over a peak, the line "Compatible with a known contaminant" appears if a list entry matches. "Mark them on HR spectra" labels the matches on the spectrum.

## Your own lists

"Add list…" loads a CSV file with your suspects, such as a NORMAN suspect list; "Download template" gives an empty file with the right columns. They stay in the browser and are searched together with the built-in lists.
