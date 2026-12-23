# User documentation (`docs/manual/`)

The public documentation of mzLab, one page per function, published beside the program at https://mzcommons.github.io/mzlab/docs/. English, plain Markdown; the only script is the search box.

## Files
- `docs/manual/SUMMARY.md`: sections and page order of the sidebar; every page is listed once (the build fails otherwise).
- `docs/manual/<area>/<page>.md`: the pages (`start/`, `guides/` (step-by-step jobs), `data/`, `hr/`, `tools/`, `files/`, `cli/`, `about/`); `index.md` is the overview that lists everything.
- `docs/manual/search.js`: the search box, built by the script itself in the header (the pages read the same without it). The index `search-data.js` is written by the build from `tools/manual_search.py` (one entry per heading: page, anchor, title, heading, plain text; about 125 KB; the entries of the generated `cli/ref-*` pages keep their heading and the first 400 characters of text; a test caps the index at 150,000 B). CSP: `script-src 'self'`, nothing fetched. Keys: `/` focuses, arrows and Enter pick, Esc closes. Test: `tests_e2e/e2e_docs_search.py` (builds the docs itself, no site build).
- `docs/manual/manual.css`: the Slate theme colours of the site (light) and its dark colours; no web font.
- `docs/manual/framed.js`: the pages in the side panel (class `framed`): one row with Contents and search, the theme of the program, other sites in a new tab. In the head and not deferred, so the first paint does not wait for the search index.
- `docs/manual/img/*.png`: screenshots, only from `tools/manual_shots.py` (the example files of `mzlab/web/esempi/`, 1400 px, scale 1; the series views and the Draw cards come from `tools/manual_shots_hr.py` and `tools/manual_shots_draw.py` with invented data, because the examples have no feature table and one structure each). Never drawn or edited by hand.

## Build
- `python3 tools/build_manual.py --out site/docs` (step "Build the documentation" of the `assemble` job of `pages.yml`, after the manifest check: the docs are not in `static/manifest.json`, so neither the offline copy nor the app updater carry them). `--check` writes nothing.
- `docs/manual/cli/reference.md` and `ref-<family>.md` are generated: `python3 tools/manual_cli.py` writes them from `mzlab-cli commands --json` (`--check` tells if they are stale; `tests/test_manual_cli.py` fails then). The `flow` and `llm` commands are left out of the reference (`tools/manual_cli.py`); the Flow page comes with #6269. A new command family needs a line in `FAMILIES` and a line in `SUMMARY.md`.
- Markdown subset (`tools/manual_md.py`): headings, paragraphs, `-`/`1.` lists of one level, fenced code, pipe tables, `>` notes, a line with only an image = figure with caption, inline code, bold, italic, links. Raw HTML is escaped. Links are written to the `.md` source and served as `.html`.
- Checks (also `tests/test_manual.py`, in the docs-only selection of `tools/ci_solo_doc.py`): pages vs `SUMMARY.md`, links and `#anchors` between pages, images present, and `WORDS`: the old name mzFlow, SignPath, the university name, comparisons with other software ("better than"). Never weaken the list to make a page pass.
- Coverage: `tools/manual_coverage.py` (run by `build_manual.py` and `tests/test_manual.py`) fails when a `cmd.<id>.name` of `mzlab/web/lang/en/commands.js` is named on no page. A command whose toolbar item has `feature: "X"` is skipped while `X` is off by default in `features.js`. A new command: add its name to the table of `tools/search.md`.
- `pages.yml` builds on a push that touches `docs/manual/**`.

## Content rules
- Describe what the interface and `mzlab-cli` do now, in the words of the interface (`mzlab/web/lang/en/`). No real data: m/z, RT and formulas in examples are invented and say so.
- Flow is in the main menu since #6307: the pages name it and say that its results are still being validated. Its own page is #6269. Never write mzFlow.
- A new user-visible function gets its page or its line in the right page, and a line in `index.md`.

## Links from the program
The «i» popup (`help.js`, key `help.header.docs`) and the start page row `#dlrow` (`files.docs.btn`) are on (`docs: true` in `sito.js`). On the site they open a panel beside the data (`docs-panel.js`, same-origin frame on `docs/`); the desktop app opens the absolute URL, because the pages are not in its package. In the panel `framed.js` marks the page `framed`: one row (contents, search), the theme of the program, other sites in a new tab. On a narrow page the list of pages comes after the text.
- Style: `docs/agenti/writing-style.md` (grep the words and the em dash before pushing a page).
