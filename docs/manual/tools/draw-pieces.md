# Bond cuts, mechanism and formula analysis

## Bond cuts

In the "Fragments" tab, press "Cut line" and draw a line across the bonds to break (two bonds of a ring too), or select them and right-click. The formula and mass appear under each piece. They are candidates.

![A drawing cut across one bond, with the formula and mass under each of the two pieces.](../img/draw-cut.png)

"Cleavage" chooses what each piece is:

- homolytic: one electron each, so radicals;
- heterolytic: a cation and an anion (it needs a cut that gives two pieces);
- "+H shorthand": one H each.

Esc leaves the cut line.

Command line: `mzlab-cli mol cut`.

## Mechanism

The card is in the "Scheme" tab. Draw with curved arrows where the electrons go. The check only says whether each arrow starts at a lone pair, a bond or a radical and ends at an atom or a bond, not whether the mechanism is right.

![The mechanism card with one half-head arrow drawn and listed as well formed.](../img/draw-mech.png)

- "Arrow head": full for a pair, half (fishhook) for one electron.
- "Arrow": drag from a lone pair, bond or radical to the atom or bond it reaches.
- "Lone pairs": click an atom to show 1, 2 or 3 lone pairs, then none. "Radical cation" adds a + charge and a radical.
- "Start from selection" and "End from selection" draw an arrow from the keyboard.
- "Arrows drawn" lists every arrow and says "well formed" or names the problem (no lone pair or radical at the start, two atoms that are not bonded, a start and end in the same place). "Remove" deletes an arrow.

Command line: `mzlab-cli mol mech`.

## Formula analysis

The card is in the "Structure" tab. With one molecule drawn or selected, it gives the average molecular weight and draws the theoretical isotope pattern of the formula, with its data table. The composition by mass is in a folded box. The formula and the exact masses are in the summary above the tabs, so the card does not repeat them. The pattern is theory, not a spectrum.

Command line: `mzlab-cli mol anal`.
