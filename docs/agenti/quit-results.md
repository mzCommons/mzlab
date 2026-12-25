# Quit and unsaved work: survey of the areas

Part of APP-QUIT-RESULTS (issue #5169, list #4789). It records which areas of the page hold work that a quit or a reload could lose,
and which already keep it safe. The shared registry of unsaved areas (next PR) starts from this list. Checked on `main` by reading the code; no real window was driven.

## Today

| Area | Where the work lives | Quit or reload behaviour | Gap |
|---|---|---|---|
| Draw (structure editor) | Ketcher state in the page; saved only by an export or a name in the notebook | Dirty flag in `disegno-pulito.js`; app: `quit_guard` + `quit-requested` question (Save, Do not save, Cancel); site: `beforeunload` while dirty | None for Draw itself. It is the only area that asks. |
| Running jobs (conversion, index, feature, Flow) | Engine | App: `quit-jobs` question (`quit-jobs.js`, `quit_guard.rs`); site: `beforeunload` while a job runs (`progresso.js`) | Asked as a separate question before the Draw one. |
| Notebook (labels, sample roles, options) | IndexedDB through the engine worker; `nb-pendiente.js` keeps the last flush in `localStorage` until the engine confirms | Autosaved. A reload that kills the write is repaired at the next load. | Only when the engine does not confirm AND localStorage refuses the pending copy: then a dirty area (`nb-non-salvato.js`) arms the prompt and a notice offers «Try again». Not covered: a debounced save that fails while the storage is full. |
| Dialogs with typed fields (`data-track`: new column, FAIR metadata) | Dialog fields | Outside click, X or Esc asks (`dialog-comune.js`) | Not covered by quit: a quit with such a dialog open loses the text. Low value; list only. |
| Bench 2b decision form (`TP_Mine/js/52_attributio_banco.js`) | Ticked proofs and the typed decision, in the form until «Save» | Nothing asked. «Save» writes `feature_decisions.csv`, the notebook and the `.mzflow`. | Ticked proofs lost on quit. Second entry of the registry (PR 3 of #5169). |
| Pipeline recipe and feature tags (`TP_Mine/js/34_pipeline_run.js`, `37_feature_tags.js`) | Notebook (`nbSave`) | Autosaved with the notebook | None: do not ask. |
| Flow plan changed by hand in Advanced (`flow-page.js`) | The page, until «Save plan» | Entry `flow` of the registry (`F.unsaved`): dirty while the plan differs from the one the page or a file gave; Undo back to it, «Save plan» and Reset end it. | The choices of the settings page alone are not covered (`flow-button.md`). |
| Integration edits (`integrazioni-manuali.js`, `integra-valli.js`) | Notebook | Autosaved. The app starts empty: «Reopen last session» gives them back (`reset.md`) | None. |
| Figure and table exports | Download is the product | Nothing to lose before the export is chosen | None. |

## Rules for the registry

- An area enters only if its work is lost on quit and no autosave keeps it. Autosaved areas are never asked.
- Each entry gives: area name (a lang key), a `dirty()` test and a `save()` that resolves true when the work is safe.
- The question lists the dirty areas with Save, Do not save, Cancel. Draw goes first; the other areas follow in registration order.
- The site arms one `beforeunload` from the same registry. The browser words that prompt, so it cannot list areas.

## Ways a quit arrives (app)

- Close button, and «Quit» of the Mac menu (`menu.rs` closes the window): the page answers `onCloseRequested`. `mountQuit` must be called by every module that registers an area.
- macOS, Dock, AppleEvent and log out: `quit_mac.rs` adds `applicationShouldTerminate:` to the delegate of tao, which lacks it. With something to lose the quit is refused and the page asks.
- Real window check on every system: `crates/mzlab-desktop/tests/e2e_quit.py` with `smoke_quit.rs` (`MZLAB_SMOKE_QUIT`): «Cancel» keeps the app, «Don't save» ends it.

## Not verified

- The dialog and integration rows come from reading the code. A real window check (Mac, Windows, Linux) is listed in APP-REAL-WINDOW-CHECKS.
- No other area was found that holds unsaved work. If one turns up, add a row here and an entry to the registry.
