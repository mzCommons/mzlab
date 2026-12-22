# The one combobox (`combobox.js`, `COMBO`)

Every text field of the page that shows suggestions uses `COMBO.attach(input, options)`. It is a classic script loaded on demand: `loadScript("combobox.js")`
(an ES module such as `molecules-field.js` waits for it with a top-level `await`). It is an ARIA 1.2 combobox with a listbox. There is no `<datalist>`.
The component has no reading logic. The caller gives the rows; what a text means stays in Rust (`read/1`, `search/1`).

## Callers
| Field | File | Rows from |
|---|---|---|
| Search box (Ctrl/Cmd+K) | `paletta.js` | `RICERCA`, `BARRA.commands` (`query` pushes them with `show`) |
| Question dialog `ask(title, value, {suggest})` | `explore.js` | the `suggest` object of the caller (`rows`, `text`) |
| Name under a formula field | `iso-form.js`, `xic-nomi.js` | `LISTENOMI.read` (engine, `read/1` kind `name`) |
| Groups of Draw brackets | `disegno-parziali.js` | `groupSuggest` |
| Molecule search, Quick draw | `molecules-field.js`, `disegno-cerca.js` | `molecules-archive.js` `search` |

## Keys (the same everywhere)
- ↑ ↓ move the mark and wrap round. With the list closed they open it.
- Enter uses the marked row. With no marked row the key goes on to the page (the dialog, the Draw button).
- Esc closes the list only; rows still on their way do not open it afterwards. A second Esc clears the field. In a `<dialog>` the second Esc closes the dialog instead (owner's rule: everything closes with Esc; `clearOnEsc` overrides). The search box keeps its own Esc: it closes the whole box (`before` hook).
- Tab accepts the marked row and the focus stays in the field. The search box uses `tab: "mark"`: Tab and Shift+Tab move the mark, because a pick there runs a command. On a result with actions Tab or → opens them instead (`search-actions.md`).
- A click or a tap on a row picks it; the field keeps the focus.

## Options (all optional except one of `rows`, `query`)
`rows(q)` rows for the trimmed text, with the part from `[` on cut away (the adduct). `query(text, api)` the free form: return the rows, or call `api.show(rows)` yourself.
`render(row, li)` fills a row (default: `name` and `formula`). A row `{heading, act: {label, run}}` is a title, with a small button at its end when `act` is there;  `{dis: "reason"}` a grey row that does nothing.
`text(row)` what a pick writes. `pick(row, i)` replaces the default pick; return `"keep"` to keep the list open. `kind` names the history. `min`, `delay`.
`count(n)` and `none` are what a screen reader hears. `list`, `status`, `optionId(i)`, `id`, `cls`, `label` reuse the elements and ids a page already has. `autoMark`, `tab`, `before(e)`, `blur` (a list the component made stays when the field loses the focus: closing it would move the buttons under the click; a list the page gave closes).

## Handle
`show(rows, {lead, pending})`, `close()`, `mark(i)`, `chip(text)`, `error(message, {from, to})` (null clears), `remember(text)`, `refresh()`, `reset()`, `detach()`, `list`, `rows`, `index`.

## Chip and note
A line under the field (`.combo-line`, hidden when empty) holds a chip that says what the text was read as ("Formula", "Ion", from the engine's row) and one calm note in the style of `campi.js` (`.campo-msg`, `role=status`). The bad part of the text is marked in the note. The note never blocks and goes at the next key.

## History
With `kind`, the last 10 picked texts of that kind stay in `localStorage` (`mzlab.combo.<kind>`). They are listed when the field is empty and the user presses ↓ or deletes the text. Without storage the page works the same. Never saved in session files.

## Tests
`tests_e2e/e2e_combobox.py` (the component alone), `e2e_ask_contaminante.py`, `e2e_xic_nomi.py`, `e2e_parziali.py`, `e2e_molecules_dropdown.py`, `e2e_molecules_ui.py`, `e2e_disegno_cerca.py`, `e2e_ricerca*.py`, `e2e_paletta_primo_uso.py`.
