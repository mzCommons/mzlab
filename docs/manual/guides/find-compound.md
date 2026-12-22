# Find a compound

Goal: decide whether a known compound is in the sample, and look at its spectrum.

1. Compute its m/z. Open the calculator in "Adducts & losses", type the formula and read the m/z of the adducts ([Calculator, adducts and losses](../tools/calculator.md)). In the example, C15H10O5 in positive mode gives the [M+H]+ ion.
2. Extract the ion. In the panel bar choose "XIC" and type an m/z, a range, or the formula with its adduct. At unit resolution the window is about one m/z unit wide; with high-resolution files it is a ppm window ([Extracted ions](../data/xic.md)).
3. Compare files. Overlay the XIC of the sample, the blank and the standard. A peak at the same retention time in the standard and the sample, and not in the blank, is the first evidence.
4. Read the spectrum at the peak. Click the apex: the spectrum shows the molecular ion and its neighbours. In high resolution, "Formulas" lists candidate elemental compositions with their mass error and, for a formula and adduct, draws the simulated isotope pattern over the spectrum ([Formulas and isotopes](../hr/formulas.md)).
5. Look at the fragments. If the file has MS² scans, open the spectrum of the fragmentation scan and compare it with a library with "MS² search" ([Spectral libraries](../hr/libraries.md)). The neutral losses in "Adducts & losses" give Δm between peaks.
6. Integrate. When the identity is clear, drag over the peak or use automatic integration ([Peak integration](../data/integration.md)).

mzLab shows the evidence: the mass error, the isotope match, the library score. The decision is yours.
