# Bond cuts and mechanism

## Bond cuts

Click the scissors in the palette on the left of the canvas and draw a line across the bonds to break (two bonds of a ring too), or select them and right-click. The formula and mass appear under each piece. They are candidates. The other commands are in the menu of the scissors: click its corner, or right-click it. With one bond selected, the side panel shows the two ions of that cut and "Apply cut"; "All cuts…" lists every bond.

![A drawing cut across one bond, with the formula and mass under each of the two pieces.](../img/draw-cut.png)

The same menu chooses what each piece is, and starts the line:

- "Homolytic": one electron each, so radicals;
- "Heterolytic": a cation and an anion (it needs a cut that gives two pieces);
- "+H shorthand": one H each.

Esc leaves the cut line.

Command line: `mzlab-cli mol cut`.

## Mechanism

Click the curved arrow in the palette. Its menu has the other commands, and the side panel lists the arrows you draw. Draw with curved arrows where the electrons go. The check only says whether each arrow starts at a lone pair, a bond or a radical and ends at an atom or a bond, not whether the mechanism is right.

![The mechanism card with one half-head arrow drawn and listed as well formed.](../img/draw-mech.png)

- The arrow is full for a pair, half (fishhook) for one electron: drag from a lone pair, bond or radical to the atom or bond it reaches.
- "Lone pairs": click an atom to show 1, 2 or 3 lone pairs, then none. "Radical cation" adds a + charge and a radical.
- "Start from selection" and "End from selection" draw an arrow from the keyboard.
- "Arrows drawn" lists every arrow and says "well formed" or names the problem (no lone pair or radical at the start, two atoms that are not bonded, a start and end in the same place). "Remove" deletes an arrow.

Command line: `mzlab-cli mol mech`.

## Formula analysis

The "Molecule" tab of the side panel gives the average molar mass, the theoretical isotope pattern with its data table, and the composition by mass. The pattern is theory, not a spectrum.

Command line: `mzlab-cli mol anal`.
