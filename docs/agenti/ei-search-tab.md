# GC-MS (EI) search in the «Libraries» tab (`ident-ei.js`, LIB-EI-SEARCH-UI)

An electron ionisation scan has no precursor. The tab searches the full scan on screen with `libmatch_req` and `ei: true`, as `mzlab-cli spectrum match --set ei=true` does.
- **Which files**: the scan filters say it (the word `EI`), or without filters the source of the header (`ei` of `api/fileinfo`, `ei.rs`); `EI_FILES.ask` is the one question of the page. `amdis-azione.js` probes each file once and gives `EI_FILES.any()`; `barra.js` opens the tab for a low-resolution session only when it is true (`lr` of the command, `why.hrEi` otherwise) and gives it the wide panel.
- **What differs**: a retention-index row (value and window) in place of the chromatography; columns «Score» (Stein composite, the order) and «Reverse»; no analog mode, precursor, Δ, loss labels, purity, flags or next steps. The index typed belongs to one spectrum, the window stays.
- **Libraries**: one that states another technique than `gc_ei` is off; one that states none is on, and the engine leaves its LC entries out.
- **Retention index of a hit** (`ri` of `libmatch/1`, `{library, delta, spectrum_score}`, EI only, #6522): the second line of a candidate gives the library index, Δ and the score without it (`riOf`). An entry with no index keeps its spectrum score, so it can stand above one whose index is near but not equal; the line says so.
- **Which records are EI** (`parse/rec.rs`): the ionisation field, a catalogue field of NIST/AMDIS, `GC-EI` in the instrument type, or `EI` in `Comments` (our AMDIS export). With `Spectrum_type` MS or MS1 a stated precursor is dropped: `ei_ranges` reads only entries with none. The InChIKey of the empty InChI is no key (`Library::meta`, `inchikey_of`).
- **Damaged libraries** (LIB-SKIPPED-UI): `skipped` of `libmatch/1` becomes the line `#idn-skip` above the candidates, for LC and EI searches.
- **Not done**: the button «Identify in library» in the header of a spectrum (`spettro-ident.js`) is still for MS² only.
- Test: `e2e_ident_ei`. The line of the damaged libraries is tested with the field added to the engine's answer; the engine's half is in `crates/mzlab-lib`.
