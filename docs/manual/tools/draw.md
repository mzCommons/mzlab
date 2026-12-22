# Draw molecules

The Drawing view holds the Ketcher chemical editor, for molecules, fragments and transformation pathways.

![The Drawing view with one structure, its formula and exact mass under it, and the analysis cards on the left](../img/draw.png)

## What it adds to Ketcher

- The formula and the monoisotopic mass under each structure.
- The Δm above each arrow, the mass difference between the two structures it joins.
- An XIC of a drawn structure opens with the same window as everywhere else.
- "Editor tools" chooses which Ketcher tools are visible.
- "Labels" (in the Editor menu, below the panel; "Drawing labels" in Search) chooses what is written on the drawing: formula, mass with its decimals, Δm on the arrows.

## Saving

Export the drawing as PNG, JPEG, SVG, MOL, SDF or `.ket` (Ketcher's own format, to edit it again). The drawing is kept in the browser and comes back when you reopen the page.

Structures can also be checked and labelled from the command line (`mzlab-cli mol check`, `mzlab-cli mol label`, `mzlab-cli mol draw`).

## Side cards

The cards beside the editor work on the structure on the canvas, and each has a command in `mzlab-cli mol`. Ctrl/⌘+B hides them, so the canvas takes the whole window, and brings them back. The cards you use now and then ("Labels", "Substructure search", "Drawing check" and "Stereodescriptors (CIP)") are in the Editor menu at the bottom of the panel, and in the command palette (Ctrl or Cmd K) while you draw:

- [Check and stereodescriptors](draw-check.md): "Drawing check" and "Stereodescriptors (CIP)".
- [Substructure search and evidence colors](draw-search.md): "Substructure search" and "Evidence colors".
- [Cuts, mechanism and formula](draw-pieces.md): "Bond cuts" ("Fragments" tab), "Mechanism" ("Scheme" tab) and "Formula analysis" ("Structure" tab).
- [Reactivity](draw-reactivity.md): where the molecule may react, with the Fukui indices.
