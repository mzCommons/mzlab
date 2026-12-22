# Guided Flow

Flow is one view (`flow`, section `#v-flow`) between Data and Drawing. Its tab (`#flow-start`) is written in `index.html`, so the header keeps its width
from the first paint (`e2e_primo_disegno`, `e2e_corsivo_avvio`). `flowPage()` in `tpmine-loader.js` makes the section at the start:

- `#flow-page`: the title, Advanced (`#flow-advanced`) and `#flow-guided`, where the settings, the run and the results follow each other.
- `#flow-canvas`: the canvas tool `flow`, opened once and kept. While it is open `<html>` has the class `flow-canvas` and the header shows only
  Back to Flow (`#flow-back`), full screen and the window buttons: in the desktop app the header moves the window.

`?flow=0` (or `mzlab.dev.flow` = `0`) hides Advanced and stops the idle download. The page stays.

Data checkboxes select open files. Trace visibility is the fallback for files without a Data checkbox. The page follows them until Start;
after that the run and the results stay, also when the user goes to Data and back. The page loads the three flow-button scripts on demand.
`#flow-review` is a `<dialog>` that is never modal: it is part of the page, and the settings and the results read its `open`, `close()` and `close` event.
`close()` ends the visit: after a run it drops the results. To leave the page use `setView`, not `close()`.
An edit invalidates the previous preview. Only a successful current preflight enables Start.

The engine supplies file facts, roles, exclusions, steps, values and keys.
See [batch](flow-batch.md) and [attribution](attrib.md).
The UI reads the group table in OPFS using the existing table module. No new Wasm module.
The result keeps engine order and displays one expanded signal at a time.

The synthetic test in tests_e2e/e2e_flow_button.py isolates the interface from the engine; e2e_flow_nascosto.py checks the page, the canvas and the opt-out on the site.
In the other tests a click on the Flow tab goes on to the canvas (`tests_e2e/lib_flow_page.py`); a test of the page clicks `#flow-start`.
For batch parity use tests_e2e/e2e_flow_web_batch.py. The synthetic test does not exercise native storage.
