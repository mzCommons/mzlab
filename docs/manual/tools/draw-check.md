# Drawing check and stereodescriptors

## Drawing check

The card is in the Editor menu at the bottom of the panel. It looks for mistakes in what is drawn: valence, charges, isotopes and wedges. It does not look at spectra. A wrong valence gives a wrong number of hydrogens, and so a wrong formula and mass.

![The drawing check card with one valence mistake and its explanation.](../img/draw-check.png)

- "Check drawing" runs the check; "Check again after every change" keeps it running while you draw.
- Each remark is a "Mistake" or a "Note" with the problem, why it matters and the next step ("Why?"), and selects its atoms on the canvas.
- Typical remarks: a valence that does not match the charge, a charge of 2 or more on one atom of C, N, O, S, P or a halogen, a mass number that no nuclide has, an aromatic ring that cannot be written with alternating bonds, a wedge on a double or triple bond.

Command line: `mzlab-cli mol check` ([reference](../cli/ref-mol.md)).

## Stereodescriptors (CIP)

The card gives the R/S of the centres and the E/Z of the double bonds that the drawing defines with wedges and geometry, by the Cahn-Ingold-Prelog rules. "Show R/S and E/Z" lists them, and a click on a label selects its atoms.

![The CIP card listing S for one centre and E for one double bond.](../img/draw-cip.png)

Mass spectrometry cannot tell these stereoisomers apart: the labels describe the drawing. No descriptors are given for a drawing with generic (query) atoms or bonds, for an aromatic ring that cannot be written with alternating double bonds, or for a drawing of more than 400 atoms.

Command line: `mzlab-cli mol cip`.
