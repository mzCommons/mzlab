# «Identify in library» in the spectrum header (21 Dec 2026)

- Every MS², MS³ and MSⁿ spectrum panel has the button in its header; a survey spectrum never has it. It is not a row of the button registry: `ms2Prepare` in `mzlab/web/spettro.js` loads the lazy module `mzlab/web/spettro-ident.js` with the first such panel, and the module makes the `<button data-a="libid">` itself, before «⋯», and keeps its icon, texts and state (`paint`). So only a small hook weighs on start-up (`tests/test_peso_avvio.py`). Load it with `loadScript("m:...")`, never `import()`, which breaks the start-up packs.
- Grey (`aria-disabled`) with its reason when no library is installed or the spectrum has no precursor. A click still opens the libraries to download one, or the candidates window (`LIB.whatIs` for
  HR, `LIB.searchFrom` for LR). It sets its own `aria-disabled` and title, not `needs`, because the click must still act.
- With a library installed the first answer shows inside the button, after the word, with no click: the best name and its entropy score, the tooltip the cosine and the library. It is
  `LIB.call("match", { top: 1, noCont: true })`, the document of `spectrum match FILE --scan NO --ms-level N` (so CLI and MCP already give the same answer), run in the library worker. A new scan waits
  250 ms; a stale answer is dropped. `noCont` skips the contaminant key file, which the quick answer does not need. The event `mzlab-libs` (add, remove, download) makes every open panel ask again.
  `spettro.js` calls `SPIDENT.sync(p)` after each drawing.
- When the panel is narrow the word goes first (class `hd-ico`, `panel-header.js`); the button itself never goes into «⋯».
- Spectrum list view: the `m/z` header is neutral, rows are compact (touch keeps 44 px), the intensity shows 3 decimals; copy and CSV keep 5 (`data-full` of the cell, `TABPICCHI.indexedRows(p, 3)`).
- Tests: `tests_e2e/e2e_ident_header.py`, `e2e_spectrum_list.py`, `e2e_spectrum_list_sources.py`.
