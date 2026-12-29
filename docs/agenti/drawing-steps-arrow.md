# The arrow for several steps in Draw

- **What it is** (`disegno-steps-arrow.js`, test `e2e_draw_steps_arrow`): two Ketcher arrows `open-angle` in line, same length, the second from the head of the first. They are found by position (`stepPairs`), so the `.ket` holds nothing special and Indigo writes the usual SMILES, RXN and CDXML. Ketcher's `retrosynthetic` arrow is another thing: it means retrosynthesis.
- **Drawing**: `[data-scheme-arrow=steps]` turns on Ketcher's own arrow tool; when the arrow is done `editor.update` splits it in the same history step. A click on any `reaction-arrow-*` button of Ketcher goes back to plain arrows.
- **One object**: `joinSteps` wraps `editor.selection` (one half selects both), `findItem` (the middle head is no end to pull) and `update` (an outer end pulled puts the middle back; one half erased takes the other). The extra change is an operation of the same action (`place`): it runs last, and first on the way back. Copy the points (`copy`): Ketcher moves them in place.
- **Readers**: use `wholeArrows` or `pickedArrow` instead of `struct.rxnArrows` where a pair counts as one (Δm, reaction labels).
