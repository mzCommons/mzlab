# Search box: row actions and pinned searches (`search-actions.js`)

Interface only. The rows and their values come from the engine (`search/1`, `ricerca.js`); `search-actions.js` (lazy, `loadScript`, global `SEARCHACT`) adds what the user can do with a row.
`paletta.js` wires it into the one combobox (`combobox.js`). No shortcut here is one the browser or the app menu uses.

## Keys (also read by a screen reader: the field has an `aria-description`)
- **Tab** or **→** on a marked result (caret at the end of the text) opens the actions of that row in the list. On a row without actions Tab moves the mark as before.
- **↑ ↓** move over the actions, **Enter** or a click runs one and closes the box. **←** goes back to the results, on the same row. **Esc** closes the whole box (everything closes with Esc).
- Typing again leaves the actions.

## Actions (only those that fit the row)
| Action | When |
|---|---|
| Copy m/z | the row has an m/z (as the row shows it: whole number in low resolution) |
| Copy formula | the row has a formula |
| Copy as text line | formula, adduct and m/z: `C9H8O4 [M-H]- 179.0350` |
| Extract ion chromatogram / Open in Extract ions | formula or m/z, and scan files open |
| Mark on the open spectrum | m/z, and a spectrum open |
| Open PubChem | a name or a formula (new tab, `noopener`; PubChem is a link only) |
| Copy this group as a table | the group has two or more compound, ion or loss rows |
Not done: «add note to feature» (features have no notes in the page) and «add to the target list of Extract ions» as a list kept between openings (the dialog's rows are the list: «Open in Extract ions» puts the ion there). Open both as an issue when features get notes.

## Group title
A group of compound, ion or loss rows has a small **Copy** button on its title: the group as TSV, header line `kind	name	formula	adduct	m/z	detail`, one line per row (tabs and line breaks inside a cell become spaces). Commands, jumps and «where» rows are not in it.

## Pinned searches
The **☆** at the right of the field pins the typed text (★ = pinned; a second press unpins). Up to 10, kept in `localStorage["mzlab.pal.pins"]` of this browser or app, never in a session file. When the field is empty the box lists them first under «Pinned searches».
Enter on one puts it in the field and searches. Tab or → on one opens: Search it, Move up, Move down, Remove pin (reorder and removal need no mouse).

## Commands only the search lists (`search-commands.js`)
Lazy, loaded at the first opening of the box. «help», «save» and «compare» find `help` (About box), `keys` (shortcuts), `savechart` (Download menu of the active panel) and `compare` (two files: both shown; more: the file chooser). They are put first in `BARRA.commands`, so with the same score they come before the others. Their reasons (`why.two`, `why.chart`) are added to `NEEDS`.
In the engine «xic 364», «eic 364» and «extract ion 364» read as «m/z 364», and «M+H 363.07» gives the ion of that neutral mass (`read.rs`, `formula::for_adduct_mass`).

## Tests
`tests/test_search_actions.py` (text line, TSV, pins, order, limit), `tests_e2e/e2e_search_actions.py` (Tab on an ion row, «Copy m/z» in the clipboard, text line, ←, group TSV, pin survives a reload, move, remove). The existing `e2e_ricerca*.py` keep the rest of the box.
