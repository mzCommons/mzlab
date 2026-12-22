# Substructure search and evidence colors

## Substructure search

The card looks for the drawn moiety in a list of structures. A hit is a candidate, never an identification.

![The substructure search card: the query is a phenol and the catalogue lists the candidates that contain it.](../img/draw-search.png)

- The query is the selection, or the whole drawing when nothing is selected.
- "Where to search": the catalogue of the program, or "My list", a file (SDF, a SMILES list, or a CSV with a `smiles` column) that stays on your computer.
- "Stereo must match" includes the stereochemistry.
- "Search" lists the candidates. "Show" draws one on the canvas with the matched atoms selected; "Back to my drawing" puts yours back.
- "Data table" gives all candidates with the matched atoms, and the entries that could not be read with the reason.

Command line: `mzlab-cli mol search`; `mzlab-cli mol find` looks up a compound by name, formula or mass.

## Evidence colors

The card paints on the drawing the parts that other results point to. It appears when a result asks for it: "Show" of the substructure search colors the moiety, and the [fragmentation graph](../hr/ms2.md#precursor-tree-and-fragmentation-graph) colors a cut.

![The evidence colors on a drawing, with the legend that names each layer.](../img/draw-evidence.png)

- blue: the moiety (the substructure searched);
- green: reactive sites;
- vermilion: cuts supported by peaks.

A layer that cannot be applied is skipped, with the reason. "Data table" lists each color with its label and its atoms or bonds. "Remove colors" clears them.

Command line: `mzlab-cli mol hilite`.
