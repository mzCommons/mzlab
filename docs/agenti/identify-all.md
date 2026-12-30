# Identify all the MS2: review of the rows

The window of `libreria-finestra.js` («Identify all»). Row, sort and fold: `libreria-tutti-riga.js`. Excel and background: `libreria-tutti.js`. Matching: [spectral-match.md](spectral-match.md).

- **Windows** (`winOf`): the precursor in ppm as the survey scans read it, the fragments as the MS2 scans do (0.01 Da; 0.5 Da for ion-trap MS2). A file that
  states no polarity is searched in both. The «Identification» of a row starts from the same windows.
- **Filters** (`libreria-triage.js` `passes`): text (name, formula, InChIKey, precursor m/z), entropy at least, shared peaks at least, library, named
  compounds only, decision. They choose which rows are listed. Levels, scores and order never change, and nothing is accepted automatically.
- **Background**: the contaminant flag of a row is read in the library of its best hit, one library open at a time (`contRows`, `libreria-match.js`), so there is
  no limit on the installed libraries. A set of the engine holds 16 (`libset::MAX_LIBS`). Flags that could not be read are counted in the summary line.
- **Decisions**: `A` accept, `X` reject, `S` second look on the focused row, or the buttons of the row (over the page) and of the bar (docked). The same
  mark again clears it. Colour, sign and text say the same thing. A folded row (×N) takes one decision, for its best scan.
- **Storage**: each change is a `library-reviews/1` event in the session ledger of the «Assign» button (`libreria-registro.js`), with the scan, the
  library entry, the scores and the thresholds. There is no second format. The ledger holds `assigned`, `rejected`, `provisional` and `cleared`.
- **Memory**: the state of the table is kept per open file while the page is open (scan + library + entry). A new search that proposes another entry for
  that scan starts undecided. Closing the file or the page clears it, as for «Assign»: save the ledger or the Excel to keep it.
- **Excel**: a `Decision` column in both exports. «Accepted only» writes the accepted rows, and the parameters sheet says which rows were exported.
- **Narrow windows**: under 900 px the three buttons of a row stand in a column. Docked, the row shows only its decision, under the level.
- **Keys**: over the page the arrows move the focus and Enter opens the row. Docked, the arrows select and the detail follows.
- **Speed**: the MS2 come in blocks of 60 (`api/scanbin`). For one request the worker reads ahead in windows of 256 KiB (`rust-read-ahead.js`), because a read of its
  own for each scan cost more than the scan. The peaks go to the library worker as two number arrays (`pack` in `libreria-tutti.js`); `searchAll` also takes queries with `peaks` pairs.
- **CLI**: matching is `spectrum match` and the Flow step `spectra.match`. The decision is a human act on the page, so it has no command.

Test: `tests_e2e/e2e_ident_triage.py` (`MZLAB_TRIAGE_SHOTS=DIR` saves the screenshots), `tests_e2e/e2e_ident_windows.py`.
