# Open ends of a chain in Draw

- **Open ends** (`disegno-open-ends.js`, test `e2e_draw_open_ends`): a dashed bond (type 8) from a chain to a bare `C` or `*` is the open end of a polymer. No label on the canvas (`show` of Ketcher's atom, wrapped), `*` in SMILES and molfile, `*` for `label/1` (so no formula of a closed molecule). The `.ket` never changes.
  Pictures: with a dashed bond or a `*` Indigo writes `[#6]` on every carbon, so `pictureEnds` sends a wavy single bond and puts the dashes back in the SVG.
  In the canvas and MOL the dashed bond stays type 8. An attachment point also stops the formula. A dashed bond between two lone atoms is no open end.
  `.sdf`, formula analysis and InChI refuse an open chain with a message.
