# Guided Flow

Flow is one view (`flow`, section `#v-flow`) between Data and Drawing. Its tab (`#flow-start`) is written in `index.html`, so the header keeps its width
from the first paint (`e2e_primo_disegno`, `e2e_corsivo_avvio`). `flowPage()` in `tpmine-loader.js` makes the section at the start:

- `#flow-page`: the title, Advanced (`#flow-advanced`) and `#flow-guided`, where the settings, the run and the results follow each other.
- `#flow-canvas`: the canvas tool `flow`, opened once and kept. While it is open `<html>` has the class `flow-canvas` and the header shows only
  Back to Flow (`#flow-back`), full screen and the window buttons: in the desktop app the header moves the window.

The address is `#/flow`: a reload, Back and Forward open the page again (`stato.js` has the names, `flowPage()` opens it when the start address asks for it).

`?flow=0` (or `mzlab.dev.flow` = `0`) hides Advanced and stops the idle download. The page stays.

Data checkboxes select open files. Trace visibility is the fallback for files without a Data checkbox. The page follows them until Start;
after that the run and the results stay, also when the user goes to Data and back. The page loads the five flow-button scripts on demand.
`#flow-review` is a `<dialog>` that is never modal: it is part of the page, and the settings and the results read its `open`, `close()` and `close` event.
`close()` ends the visit: after a run it drops the results. To leave the page use `setView`, not `close()`.
The settings and the results share one row of five steps (`flow-button-steps.js`, `#flow-step-files|find|align|identify|export`): a tab list with one
panel below. A card says what its step will do and, after the run, what it found. During the run the same cards are a list that follows the step events of the batch (`U.steps.progress`). The panels hold the forms of the canvas (`F.form`) on the plan the engine made.
An edit becomes a `--set` line (`INSTANCE.NAME=VALUE`), so the engine makes and checks the plan again; a value that a line cannot hold needs the canvas.
Before the run the plan has only automatic values and these lines: Reset drops the lines.
**One plan with the canvas** (`flow-button-canvas.js`, `U.canvas.link`, #6798). Advanced puts the plan of the group on the canvas (`F.current`: plan, `samplesJson`, `parents`; Undo there gives back the earlier plan); `#flow-group` in the header picks the group when there are more.
Back to Flow compares it with what was put there. Changed values that lines can hold become `--set` lines. Anything else (steps, wiring, inputs, sample list) makes `{ plan, texts }` for that group, sent as `plans` of the batch request: the engine runs it as it is (`flow batch --plan`, [batch](flow-batch.md)) and the page never builds it again.
The page finds the group of a custom plan by its raw files, not by its id, because the ids follow the files checked. Two groups have the same files when these hold both polarities: then the polarity the plan writes tells them apart (`sameSide` of `flow-web-batch.js`). `flowbatch/1` marks the group with `own_plan`. Its forms are hidden, its cards say Custom plan, and Use the automatic plan or Reset drops it.
Start keeps the choices of the visit in memory (`keep` and `recall` of `flow-button-dialog.js`): the next visit with the same file names starts from them. A page reload forgets them.

The installed libraries of Identify (`flow-button-libraries.js`) are the ones the engine chooses for each ion mode of the files with MS2 (`installed-libs/1`, `flow_installed_choose`), at most 16 with the files of the user.
All are on by default. In the request an installed library has the text `installed:ID`, its SHA-256 and its size: the plan names it as `flow batch --lib` does, and its bytes leave the library worker only when a step or an open row reads them. `mzlab-libs` and the closing of the Libraries window read the list again.

The molecule of Identify (`flow-button-tp.js`) is the `tp` of the batch request. The page sends the text and the records of the archive that have exactly this name, as
`flow batch --tp` does. The engine says how it read them (`tp.state`) and what each group does (`tp.status`). The text waits for Enter, Tab or a pick. A change of molecule drops the `--set` lines of the TP steps.
After the run the page reads the table of `tp.link` (`<run>/<id>.mzfeat`, kept by `flow-web-batch.js`): the rows of the group table with their role. A failed group, or a partial one whose molecule is not in the files, shows the text of its `problem`; the partial one keeps its table.

A result can also come from a file or from the last batch (`T.guidedOpen`, [package](flow-package.md)): the head of the page has the two buttons, and `load` of `flowGuide` ends the open visit first. During a run they are off.
The results of SIRIUS and GNPS2 come in through Identify (`flow-button-programs.js`, [package](flow-package.md)).

An edit invalidates the previous preview. Only a successful current preflight enables Start.

The engine supplies file facts, roles, exclusions, steps, values and keys.
See [batch](flow-batch.md) and [attribution](attrib.md).
The UI reads the group table in OPFS using the existing table module. No new Wasm module.
The result keeps engine order and displays one expanded signal at a time.
The open row draws its evidence with `flow-button-traces.js`: `row_traces/2` from the indexes in OPFS, the charts of the feature table (`TPRIGA.parts`), and `LIB.mirror` for the library
spectrum. `worker-flow-mirror.js` holds the libraries of the run in memory and answers with a `libmatch/1`; the page shows its pairs and no second score. Test: `tests_e2e/e2e_flow_row_evidence.py`.
In a narrow window the result table scrolls sideways in its own focusable region (`.flow-table`) and its numbers and headers stay whole. The open row stays in view (`.flow-detail`).
"Back to default" is shown only beside a value that the user changed: `flow-form.js` gets this from `own` (`edited`, `reset`), because the plan of the engine writes every value.

The synthetic test in tests_e2e/e2e_flow_button.py isolates the interface from the engine; e2e_flow_nascosto.py checks the page, the canvas and the opt-out on the site.
In the other tests a click on the Flow tab goes on to the canvas (`tests_e2e/lib_flow_page.py`); a test of the page clicks `#flow-start`.
For batch parity use tests_e2e/e2e_flow_web_batch.py. The synthetic test does not exercise native storage.
