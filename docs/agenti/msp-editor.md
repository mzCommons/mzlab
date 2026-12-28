# MSP library editor (`msp-edit/1`)

Checks an MSP library, corrects it, filters it, takes the duplicates out and writes it again. The source file is never changed.

- Engine: `crates/mzlab-lib/src/mspedit.rs` (`MspDoc::read`, `run(plan)` gives the document and the text), `mspedit/record.rs` (one record: its lines and what they mean), `mspedit/plan.rs` (the plan, the filters, the peak cleaning), `mspedit/dups.rs`. Schema `docs/schemi/msp-edit-1.json`; the plan is its `$defs/plan`. A key that the plan does not know is `err.msp.plan`.
- A record keeps its lines. An edit replaces or adds one line, so fields that mzLab does not know and the texts of the peaks stay. The records are cut and read by the same code as an import (`parse/one.rs`).
- `fix` does only what leaves no doubt: peak order, peak count, decimal commas, a polarity that the adduct states, a missing precursor that formula and adduct give. A precursor that disagrees with its formula (`precursor_off`: 20 ppm, at least 0.01, never finer than the digits written) is listed with the `expected` value and is not changed: which of the two is wrong is for the user to say.
- Duplicates: same compound (first block of the InChIKey, else the name), adduct, polarity and collision energy, precursor within 20 ppm or 0.01, entropy similarity of at least 0.95. The record with more filled fields stays, then the one with more peaks. Two collision energies are two spectra.
- The order is fixed: edits, `fix`, filters, peak cleaning, duplicates. Each change (`why`) and each record left out is in `rows`.
- Three halves: `MspEditor` of the libraries `.wasm` (worker command `mspedit`, `libreria-msp.js`; window `libreria-editor.js`, button in the Library window), the `mspedit` op of the app, `mzlab-cli lib edit` (and its MCP tool). The site and the app work on a `.msp` of the user or on "My lab"; saving "My lab" writes the text of each kept record into its item (`msp` of `mzlab.mylab.spectra`) and indexes the library again.
- Limits: 256 MB of text, all in memory. 60,000 records (40 MB) take about 17 s in the `.wasm`, in the worker.
- Tests: `mspedit_tests.rs`, `lib_edit_cmd_tests.rs`, `crates/mzlab-desktop/tests/parity_mspedit.rs`, `tests/test_mspedit_wasm.py`, `tests_e2e/e2e_msp_editor.py`.
