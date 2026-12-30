# Formulas and isotopes

Search lists both tools under "High resolution", as "Elemental composition" and "Isotope simulation". A right click on a spectrum peak opens them with that m/z.

## Elemental composition

Give an m/z and mzLab lists candidate formulas with their mass error, the evidence for each (observed isotopes, rules) and the parameters used. The list is ordered by the evidence and keeps every candidate. For an adduct ion, formulas whose neutral molecule would be a radical (an odd number of electrons) come after the others.

## Isotope pattern

Give a formula and an adduct: mzLab simulates the isotope pattern at the resolution of the instrument and draws it over the spectrum, so you can compare M+1, M+2 and the chlorine or bromine clusters with what was measured.

![The isotope pattern of a formula, drawn as boxes over the measured peaks, each box labelled with its theoretical and measured abundance](../img/isotope-pattern.png)

The same calculations are available from the command line (`mzlab-cli ion formula`, `mzlab-cli ion pattern`).
