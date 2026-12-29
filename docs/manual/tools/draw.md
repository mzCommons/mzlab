# Draw molecules

The Drawing view holds the Ketcher chemical editor, for molecules, fragments and transformation pathways.

![The Drawing view with one structure, its formula and exact mass under it, and the side panel on the left](../img/draw.png)

## What it adds to Ketcher

- The formula and the monoisotopic mass under each structure.
- The Δm above each arrow, the mass difference between the two structures it joins.
- An XIC of a drawn structure opens with the same window as everywhere else.
- A dashed bond at the end of a chain is an open end, for a polymer. It has no letter, on the page and in the exported pictures, and it is `*` in the SMILES. With two open ends the label gives the repeat unit, such as (C2H4)n, and its mass.
- "Editor tools" chooses which Ketcher tools are visible.
- "Labels" (in the Editor menu, below the panel; "Drawing labels" in Search) chooses what is written on the drawing: formula, mass with its decimals, Δm on the arrows.

## Saving

Export the drawing as PNG, JPEG, SVG, MOL, SDF or `.ket` (Ketcher's own format, to edit it again). The drawing is kept in the browser and comes back when you reopen the page.

Structures can also be checked and labelled from the command line (`mzlab-cli mol check`, `mzlab-cli mol label`, `mzlab-cli mol draw`).

## Side panel

The panel beside the editor follows the molecule you draw or select. Its formula and exact mass are at the top. Ctrl/⌘+B hides the panel and brings it back.

- "Molecule" gives the charge, the average molar mass, the DBE (rings plus double bonds) and the nitrogen rule. It also gives estimates (TPSA, hydrogen bonds, logP, logS; a solubility estimate higher than any compound can reach is shown as a dash), the theoretical isotope pattern and the composition by mass. A drawing mistake is written here.
- "Reactivity" shows [where the molecule may react](draw-reactivity.md), with the Fukui indices.

"PubChem" searches that site for the molecule. "BioTransformer" copies the SMILES and opens the site. "MassBank" only opens the site.

## Tools in the palette

The last buttons of the palette, on the left of the canvas, are "Bond cuts", "Mechanism", "Scheme" and "Groups". A click uses the tool in the icon. Right-click the button, hold it or click its corner to see the others.

- [Bond cuts and mechanism](draw-pieces.md).
- "Scheme" has the reaction arrows and the text above and below them. "Several steps arrow" draws an arrow with two heads in line. It moves, stretches and is erased as one arrow.
- "Groups" has the brackets and the variable bond, for a group in an unknown position. It also draws the common polymers: PE, PP, PVC, PS and PET.

## Editor menu

"Editor", at the bottom of the panel, holds the cards you use now and then. The command palette (Ctrl or Cmd K) finds them too:

- "Labels": what is written on the drawing.
- [Drawing check and stereodescriptors](draw-check.md).
- [Substructure search](draw-search.md).
