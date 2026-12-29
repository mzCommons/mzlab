# Reactivity (Fukui indices)

The Reactivity tab of the Drawing view shows where a molecule may react. mzLab computes it on your computer when you open the tab.

![The Reactivity tab beside a drawn phenol: the value of each atom for f⁻, the scale and the atoms with the highest values](../img/draw-reactivity.png)

## Read the picture

Choose the index above the picture:

| Index | What changes | Sites it points to |
|---|---|---|
| f⁻ | the molecule gives away an electron | likely sites for an electrophile |
| f⁺ | the molecule takes an electron | likely sites for a nucleophile |
| f⁰ | mean of the two | likely sites for a radical |

- "2D" is the flat drawing. The larger and darker the disc, the higher the value of that atom, from its Mulliken charges. The three highest atoms have their name and value. Point at any atom to read its value.
- "3D" shows the same discs as balls on the 3D shape. Drag to turn it. The cloud marks where the density of the index is highest: orange is positive, violet is negative, and the level is under the picture. It holds 40% of the positive density. Hydrogens on carbon and their part of the cloud are not shown.
- "Density" shows the index as electron density, summed through the molecule along the view.
- "Highest atoms" lists the three heavy atoms with the highest values. The number after the symbol is the position of the atom in the structure.

The colours of each index run up to its own highest value, which is written at the end of the scale. To compare two indices, compare the numbers and not the colours.

## Save it

"Copy image", "PNG" and "SVG" give the picture with its title, scale and method. "CSV" lists every atom, hydrogens included, with the three indices, the charge and the 3D coordinates.

## How it is computed

mzLab builds up to 12 3D shapes of the drawn molecule and keeps the one with the lowest GFN2-xTB energy. It then computes the molecule with one electron more and one less on that shape. The stereo that you draw is kept. If the drawing leaves a center open, mzLab chooses one form and says so.

- "Use water" repeats the calculation in implicit water.
- "Use my 3D file…" takes your own SDF or MOL file with all the hydrogens, as it is.
- Above 45 heavy atoms the calculation starts only when you press "Calculate".

The molecule must be neutral, without radicals, and made of H, C, N, O, F, Si, P, S, Cl, Br or I.

Some small molecules do not hold one more electron. For these f⁺ and f⁰ are less reliable, and the tab says so.

The calculation uses the molecule alone. The other reagent, steric hindrance and pH can move the reaction to another site.

## From the command line

`mzlab-cli mol fukui` gives the same numbers as JSON. With `"volume": true` in the request it also gives the two densities in space, for a 3D viewer of your own: see [mzlab-cli mol](../cli/ref-mol.md).
