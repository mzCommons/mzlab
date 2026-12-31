# Guided Flow

Flow is one view (`flow`, section `#v-flow` inside `#v-data`) between Data and Drawing. Its tab (`#flow-start`) is written in `index.html`, so the header keeps its width
from the first paint (`e2e_primo_disegno`, `e2e_corsivo_avvio`). `flowPage()` in `tpmine-loader.js` makes the section at the start:

- `#flow-page`: the title, Open (`#flow-open`), Advanced (`#flow-advanced`) and `#flow-guided`, where the settings, the run and the results follow each other. The open settings or results have their own title: `headed()` hides
  the one of the page and puts its buttons in that row.
- `#flow-canvas`: the canvas tool `flow`, opened once and kept. While it is open `<html>` has the class `flow-canvas` and the header shows only
  Back to Flow (`#flow-back`), full screen and the window buttons: in the desktop app the header moves the window.

The side panel of Data stays on the page: the same element with the same files, ticks and widths (`dock()` of `barra.js` puts it on the Files tool and gives Data its tool back). In Flow a tick there puts a file in the run
(`flow-button-ticks.js`, `U.ticks`); in Data the same tick shows it in the charts. The two choices are apart: Data shows one file at the start, a run takes them all. `<html>` has the class `in-flow`. The start page and the tablet and phone drawer work as in Data.

The address is `#/flow`: a reload, Back and Forward open the page again (`stato.js` has the names, `flowPage()` opens it when the start address asks for it).

`?flow=0` (or `mzlab.dev.flow` = `0`) hides Advanced and stops the idle download. The page stays.

The page takes every open file. The list under the Files card (`flow-button-files.js`, `U.files`) has the same ticks as that list and shows the role and time of each (`flow-button-roles.js`: a change writes the sample table, and Ctrl+Z in the settings takes back only the changes made there, `U.undoKeys`). The names in that list select files for one role or time (`U.several`): one step to undo, apart from the ticks. The page follows the open files until Start;
after that the run and the results stay, also when the user goes to Data and back. The page loads the flow-button scripts on demand.
`#flow-review` is a `<dialog>` that is never modal: it is part of the page, and the settings and the results read its `open`, `close()` and `close` event.
`close()` ends the visit: after a run it drops the results. To leave the page use `setView`, not `close()`.
The settings and the results share one row of five steps (`flow-button-steps.js`, `#flow-step-files|find|align|identify|export`): a tab list with one
panel below. A card says what its step will do and, after the run, what it found. During the run the same cards are a list that follows the step events of the batch (`U.steps.progress`). The panels hold the forms of the canvas (`F.form`) on the plan the engine made.
An edit becomes a `--set` line (`INSTANCE.NAME=VALUE`), so the engine makes and checks the plan again; a value that a line cannot hold needs the canvas.
Before the run the plan has only automatic values and these lines: Reset drops the lines.
**The cards of the settings** (`flow-button-picks.js`, `U.picks`, #9445): the main choice of a step is on its card, in a grid laid over the tab list because a tab holds no control. RT gap writes `ali.rt_gap`, Automatic drops the edits of Find peaks, Identify presses the
answers of `U.molecule`. Only Identify has a box to switch it off (no molecule, library or line of its steps is sent): the engine needs Align for its table and the results read the one of Export. The box of the molecule is one element, moved to the panel that is open. `#flow-preview` calls `U.preview(box, { files, request, doc, plans })` after
each check of the plan and shows when it answers true. The styles are in `flow-button-setup-css.js`. Test: `e2e_flow_setup.py`.
**One plan with the canvas** (`flow-button-canvas.js`, `U.canvas.link`, #6798). Advanced puts the plan of the group on the canvas (`F.current`: plan, `samplesJson`, `parents`; Undo there gives back the earlier plan); `#flow-group` in the header picks the group when there are more.
The canvas runs on the files of that group: `S.groups` keeps the open files the page left out (`F.leftOut` of `flow-fix.js`, used by the live run of the site and by the app), and a file opened later goes in. Test: `e2e_flow_files_choice.py`.
The plan of the page can come after Advanced is open (large files, a slow computer): it goes on a canvas nobody used yet; one edited or run there (`S.ran`) stays. A plan file opened while the files are read waits in `QTOOLS.guidedPlan` again when the settings close before taking it.
Back to Flow compares it with what was put there. Changed values that lines can hold become `--set` lines. Anything else (steps, wiring, inputs, sample list) makes `{ plan, texts }` for that group, sent as `plans` of the batch request: the engine runs it as it is (`flow batch --plan`, [batch](flow-batch.md)) and the page never builds it again.
The page finds the group of a custom plan by its raw files, not by its id, because the ids follow the files checked. Two groups have the same files when these hold both polarities: then the polarity the plan writes tells them apart (`sameSide` of `flow-web-batch.js`). `flowbatch/1` marks the group with `own_plan`. Its forms are hidden, its cards say Custom plan, and Use the automatic plan or Reset drops it.
A parent time picked in the results (`parentChoices`) makes such a plan with a `choice`: its time and its `basis`, the files of the group with role and time, and the molecule. When the basis changes, `expire` takes the time back (the plan too, if it held nothing else) and the page says so. A result of other samples cannot give its time to a new plan. Test: `e2e_flow_parent_choice.py`.
The end of the settings, by Start or by a change of files, keeps their choices in memory (`keep` and `recall` of `flow-button-dialog.js`): the next settings that share a file start from them. A page reload forgets them.
While files are opening (`refresh()` of `flowGuide`) the first settings wait for all of them, with a count and a button to go on with the ready ones. Open settings are not touched; the title row says how many files Start leaves out (`guide.more`). When all are open the settings are made once more.

The two rules of Align (`flow-button-rows.js`, `U.rows`) are the lines `flt.blank_ratio` and `flt.qc_cv_max` of `sets` (`flow/auto_rows.rs`): off with the reason when no group has the files, and the note of the engine beside them when one group cannot use a rule. The table of the results comes from `gap` or `tp.link`, which keep every row: the page hides the ones that `flt.json` does not list. Test: `e2e_flow_align_rows.py`.
The tick of Identify is the line `frm.tol_ppm` (the step `formula.ms1` of `hrms` and `dia`, off at unit resolution). The page of a compound finds its formulas in `frm.json` by m/z and RT (the search for products numbers the rows again); they are never a name or a level. Off removes every `frm.` line. Test: `e2e_flow_formulas.py`.
Two more ticks of the same list: `bkg.ppm` (`table.background`, the known contaminants) and `hal.ppm` (`table.halogen`, the isotopes of chlorine and bromine and the homologous series; the list beside it writes `hal.series` when the unit is not CH2 and CF2, `KMDCALC.field`). `flow-button-traits.js` (`U.traits`) finds the row in `bkg.json` and `hal.json` by m/z and RT: words under the name, a tab, a line in the page of the compound. Select all ticks the ones the files allow. Test: `e2e_flow_traits.py`.
**Course and evidence** (`flow-button-course.js`, `U.course`, #8267): with a molecule and confirmed times the run has `tpo.json` (`kinetic-class/1`) and `tpe.json` (`pillars/1`), and the table the columns Course and Evidence with a tab for each course. The ticks `trd.min_fold` (`trend/1`, two times
or more) and `pls.width_max` (`plausible/1`) work in every group: without a class the trend gives the word of Course; the values to check are a tab and a line under the name. The rows are found by their place in the table and checked by m/z and RT. The page of a compound has the same words with the
reasons.
**Conditions** (`flow-button-conditions.js`, `U.conditions`, #9285): without times the Files step has the condition of each treated file and the table a column with one mark per condition and the tab Only in treated; [conditions](flow-conditions.md). Test: `e2e_flow_conditions.py`.
**Order and Score** (`flow-button-order.js`, `U.order`, #8754): the TP tab opens by score, best first, the molecule on top; the Score column is drawn only when the nodes of `rete/1` carry `score` (the best formula fitted to the row, `tp.score`). A click on the head goes back to the order of the network (step, then m/z) and a second one to the score. The score orders, it is not a probability: its scale does not carry from one study to another. The export is unchanged (by peak). Test: `e2e_flow_order.py`.
The nodes also carry `loss` (glucuronide or sulfate lost in the MS2, no weight): the compound page shows it as a note (#8755).
**The panel of Find peaks** (#9445): the noise floor, the peak width and the minimum height are in view (`FIND` of `flow-button-steps.js`, `first` of `F.form`), every other field is under «More». Beside them, the base peak chromatogram of the time zero with a line at the heights typed (`trace` of `flow-button-dialog.js`, `U.figures.levels`).

**One m/z tolerance** (`flow-button-tolerance.js`, `U.tolerance`): the field on top of Find peaks writes `det.mz_tol`, `ali.ppm`, `gap.ppm` (at unit resolution `ali.tol_da`, `gap.tol_da`) and counts as one setting. The fields it stands for are not in the forms; a step with a value typed in
Advanced keeps it and shows its field. Test of both: `e2e_flow_course.py`.
The suspect lists (`flow-button-suspects.js`, `U.suspects`) go in the request as libraries with `kind` `suspects`; the match of the MS2 spectra never sees them. The rows of `sus.json`, found by m/z and RT, have a tab, a line under the name and a list in the page of the compound; the signal keeps its name. Test: `e2e_flow_suspects.py`.
The regulatory lists (`flow-button-lists.js`, `U.lists`, the step `annot.regulatory` as `reg`) are on when a library names the compounds and grey with the reason otherwise. They go in the request as libraries with `kind` `lists`: the package first, then the imported ones. The lists ticked in the Libraries window become `reg.lists` and `reg.include`.
`reg.json` is the `annot/1` of `lvl.json` with the lists of each name, so the table keeps reading `lvl.json`. A row takes its lists by ID and name, or by the name alone when one compound has it. Test: `e2e_flow_lists_polarity.py`.
**Both polarities** (`flow-button-pairs.js`, `U.pairs`): when the batch has `pairs`, a row says that the other polarity shows its compound; the page of the compound has the ion, the m/z and the RT there, and Export has the CSV. A pair finds its rows by ID, m/z and RT. Groups with one preset have their polarity in the name (`U.words.signs`, read from their plans when nothing is paired). A saved result has one group and no pairs.
The Export step (`flow-button-export.js`, `U.saves`) is one list: each file with what it is for. Test: `e2e_flow_export.py`.

With a molecule (#7801) `tp.link` adds rows and numbers all of them again, so nothing made on `gap` fits its table. The CSV of the page is `tpc`, made on `tpl.tp`, with the column `tp_status`; with a rule of Align it reads `tpv`, the same rule on that table, and the page hides the rows by `tpv.json`.
`csv` stays for a run whose `tp.link` stops. `batch.json` names the last CSV that was written.

**A saved plan** (`#flow-open` with a `.json`): `tpmine-loader.js` puts the file in `QTOOLS.guidedPlan` and sends `flowplan`; `planFile` of the link takes it, also when it was opened before its files. A group that reads one of its files gets the difference as `--set` lines, or runs it as its own plan. For other files `borrow` takes only the parameters of the steps with the same id and version, never the polarity, and the page names the steps left out.

The installed libraries of Identify (`flow-button-libraries.js`) are the ones the engine chooses for each ion mode of the files with MS2 (`installed-libs/1`, `flow_installed_choose`), at most 16 with the files of the user.
All are on by default. In the request an installed library has the text `installed:ID`, its SHA-256 and its size: the plan names it as `flow batch --lib` does, and its bytes leave the library worker only when a step or an open row reads them. `mzlab-libs` and the closing of the Libraries window read the list again.

**What to look for** (`flow-button-tp.js`, `U.molecule`) is the first question of the settings: all signals, or the transformation products of one molecule. The box takes a name, a formula or the m/z of an ion.
An m/z has no formula, so it predicts nothing: the list offers the molecules whose ion fits it (0.5 Da at unit resolution, else 10 ppm), and without a pick the results open on the search of that m/z.
The example files propose their own molecule (`EXAMPLES`). The set of reactions (Reactions: photocatalysis, the default, metabolism, or photolysis with nitrate or nitrite) is `profile` of the `tp` option; the default is not sent. The page lists the sets of `regole_tp_3.json` that are not frozen (`PROFILES`; `tests/test_flow_tp_profiles.py` keeps the list equal to the file). The answer of the user stays when files are added or removed (`answered`), until Reset or a reload.

The molecule is the `tp` of the batch request. The page sends the text and the records of the archive that have exactly this name, as
`flow batch --tp` does. The engine says how it read them (`tp.state`) and what each group does (`tp.status`). The text waits for Enter, Tab or a pick. A change of molecule drops the `--set` lines of the TP steps.
After the run the page reads the table of `tp.link` (`<run>/<id>.mzfeat`, kept by `flow-web-batch.js`): the rows of the group table with their role. A failed group, or a partial one whose molecule is not in the files, shows the text of its `problem`; the partial one keeps its table.
At unit resolution the search is `tp.dig_lr`: it writes its proposals in a file of its own and leaves the table as it is. At high resolution the products are the nodes of `tp.network` (`rete/1`: `tp_name`, `net_change`). `U.rows.proposals` gives each row its proposal (at unit resolution by `table_row`, checked by RT).
At unit resolution the formula is `tentative`: the table, the head of the page of a compound and the copied name carry the label (`TP 362`) and the measured difference in Da; the formula, its change, its rule and the elements the parent does not have wait under «Tentative formula». The formula of the molecule stays, because the user gave it.
A run on a molecule opens on its products, the parent first; the other signals are under All. After a run on all signals one button leads back to the molecule box. The m/z search takes ppm, or Da at unit resolution.

A result can also come from a file or from the last batch (`T.guidedOpen`, [package](flow-package.md)): the head of the page has the two buttons, and `load` of `flowGuide` ends the open visit first. During a run they are off.
The results of SIRIUS and GNPS2 come in through Identify (`flow-button-programs.js`, [package](flow-package.md)).

Export shows the parameters of the finished run as a table and saves its methods as a workbook (`flow-button-methods.js`, [methods](methods-sheet.md)). `whenOpen(id, job)` of the row of steps runs a job the first time a panel opens.

An edit invalidates the previous preview. Only a successful current preflight enables Start.

The engine supplies file facts, roles, exclusions, steps, values and keys.
See [batch](flow-batch.md) and [attribution](attrib.md).
The UI reads the group table in OPFS using the existing table module. No new Wasm module.
The result keeps engine order and opens one signal at a time.
What needs a raw file that is still closed waits with `U.programs.whenOpened(place, again)`.
A row opens a page of its own inside the results (`flow-button-compound.js`, class `flow-single` on the dialog hides the table). Each datum stands there once; a part without data is not drawn. The other ions come from `ion_groups` (`ionnet/1`), matched by m/z and RT because the search for products numbers the rows again.

`flow-button-structures.js` shows the structures a product can have (`tp-structures/1` with `pieces`, made by `worker-flow-structures.js` on the site) for a [M+H]+ or [M-H]- row with a formula, an MS2 of its own and the SMILES of the parent. It draws the MS2 over the one of the parent (`figures.annotated`), the drawing (`draw-image/1`, whose `atoms_px` and `bonds` link atoms and peaks), the structures kept and the table of the peaks.
Where no drawing can be shown, the Structure cell of a product says the net change of the neutral formula (`proposal.net`, the same text as the Δm/z column) or "Same formula", with the reason in its tooltip; a dash only when the engine states no change or the formula is tentative (#9071). It is a net change of composition, never a reaction or a site.

It replaces `.flow-ms2` and `.flow-zone`; `.flow-zone` (`tp.position`, high resolution only) stays when there is no such answer, or when the two methods point at different parts, which the page says.
Its drawings are SVG (`flow-button-figures.js`). `flow-button-traces.js` reads `row_traces/2` from the indexes in OPFS and draws the library
spectrum with `LIB.mirror`. `worker-flow-mirror.js` holds the libraries of the run in memory and answers with a `libmatch/1`; the page shows its pairs and no second score. Tests: `tests_e2e/e2e_flow_row_evidence.py`, `tests_e2e/e2e_flow_compound.py`.
In a narrow window the result table scrolls sideways in its own focusable region (`.flow-table`) and its numbers and headers stay whole.
"Back to default" is shown only beside a value that the user changed: `flow-form.js` gets this from `own` (`edited`, `reset`), because the plan of the engine writes every value.

The synthetic test in tests_e2e/e2e_flow_button.py isolates the interface from the engine; e2e_flow_nascosto.py checks the page, the canvas and the opt-out on the site.
In the other tests a click on the Flow tab goes on to the canvas (`tests_e2e/lib_flow_page.py`); a test of the page clicks `#flow-start`.
For batch parity use tests_e2e/e2e_flow_web_batch.py. The synthetic test does not exercise native storage.
