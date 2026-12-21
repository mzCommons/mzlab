# Periodic table

"Periodic table" in the toolbar opens the table of the elements with their exact masses and isotopic abundances: monoisotopic masses from OpenChemLib, atomic weights from Ketcher, IUPAC abundances.

![The periodic table with the isotopes of carbon and the formula builder](../img/periodic-table.png)

- A click on an element shows its isotopes with mass, abundance and the mass difference from the lightest one.
- "Build a formula" adds the elements you click to a formula; choose an adduct and read the total m/z next to it. "Clear" starts again.

The same values drive the [isotope patterns](../hr/formulas.md) and the [calculator](calculator.md). From the command line, `mzlab-cli ion elements` gives the table as JSON.
