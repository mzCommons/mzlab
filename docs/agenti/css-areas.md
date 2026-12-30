# App style sheet: one file per area

The app style sheet is split into one file per area, so two UI changes in different areas touch different files and the chats that edit them do not queue on one claim. The browser applies the same rules in the same order as one file would.

## How it works
- `index.html` links the parts in this order, then `app.css` last. The order IS the cascade: a rule in a later file wins over an equal rule in an earlier one, exactly as inside one file.
- The parts are cut at rule boundaries, so joining them in link order gives the whole sheet. `tests/css_all.py` does that join for the tests that read the css text (`app_css()`).
- `app.css` stays last on purpose: the desktop app puts `desktop-titlebar.css` right after the `app.css` link (`crates/mzlab-desktop/prepare.py`, `src/update.rs`), so it must follow every other part.
- The sources link the parts as plain `<link>` tags, never `@import` (a request chain delays the first paint). The built site and the app serve ONE `static/app.css`: `tools/css_join.py` (called by `tools/build_site.py`) joins the parts in link order and links only that, because the first paint counts its render-blocking requests (`e2e_budget_avvio`, cap 15, never raised). So a new part costs no request.
- `tests/test_css_areas.py`: every `app*.css` is linked once, `app.css` is last, each part is whole rules and under 24,000 B, no `@import`.
- A `# covers: mzlab/web/app.css` line in an e2e also covers every `mzlab/web/app-*.css` part (`tools/verifica_aree.py`).

## Areas
| File | What is in it |
|---|---|
| `app-base.css` | fonts, tokens, light/dark/tint/high-contrast variables, page basics, first header rules |
| `app-cards.css` | cards, toasts, settings sections, drop area, nav tabs (older blocks) |
| `app-sidebar.css` | Data view layout with the side panel: docked, sheet, drag zones |
| `app-header.css` | header toolbar, command palette, header menu, side panel header |
| `app-side-panels.css` | touch and field floors, Losses, QA/QC and Statistics panels, file list rows, group drag |
| `app-panels.css` | close X, panel zoom bars, data dialogs, mass calibration, spectrum header |
| `app-draw.css` | Draw page: editor frame, export dialog, touch sizes |
| `app-touch-map.css` | loading screen, XIC rows, touch and pen, map header, soft keyboard |
| `app-phone.css` | phone card, table viewer, narrow-screen header, the Flow page and its steps |
| `app-flow-results.css` | Flow: the parameters of a run, the page of one compound, trends of the table, the bar of a run at work |
| `app-flow-grid.css` | Flow: the table of the results, the card beside it and the row of tools over it |
| `app-dialogs.css` | peak detection, loading table, preset columns, m/z calculator, adducts and losses, MSn tree |
| `app-landing.css` | work area states, landing and drop zone, file list on touch, drop anywhere |
| `app-data-toolbar.css` | second toolbar of Data, tick boxes, Draw touch targets, provisional TIC |
| `app-spectrum.css` | MS2 card, paste chip, map cursor, mark/snap/sight control, panel file chooser |
| `app-pbar.css` | shared panel bar, phone bar, panel number, header of the Data/Drawing tabs |
| `app-files-panel.css` | Files panel opening options and the file browser surface |
| `app-examples.css` | groups and group titles of the example files menu |
| `app.css` | last: header polish, spacing scale and late overrides |

## Rules for a change
- Reserve (`cloud_claims.py`) the part you edit, not the whole set. A rule belongs in the part of the area it styles.
- A new area, or a part over 24,000 B: add `app-<area>.css`, link it in `index.html` before `app.css`, add a row here. A new part comes after the earlier parts and before `app.css`: its rules beat equal-specificity rules of the earlier parts, but not those of `app.css`. A rule that must beat `app.css` goes in `app.css` or needs a more specific selector.
- Change the rule that is there: a second rule with the same selector further down leaves the first one dead, and `tests/test_css_repeats.py` fails on it (and on a `var(--name)` nobody defines). Spacing uses the one scale `--sp-1..4` (2, 4, 6, 8 px) of `app-base.css`.
- Looking for a rule: `git grep -Fn 'selector' -- 'mzlab/web/app*.css'` (`-F`: a selector such as `.x[hidden]` has brackets).
- If a merge of main conflicts because your branch still edits the old, whole `app.css`: list your edits with `git diff origin/main...<your-branch> -- mzlab/web/app.css`, take main's `app.css`, find each hunk's selector in the parts with the grep above, and apply it to the part whose declarations and `@media` context match the hunk (a selector can appear in several parts). A selector your hunk adds is not in the parts yet: put it in the part of its area.
