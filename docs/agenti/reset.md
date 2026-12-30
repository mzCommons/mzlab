# Browser reset: what is left and how to measure
Entry points: the question of "New session" offers "Close the files" (`removeAllFiles`; address `?reset=files`) and "Restart app" (`run("restart")`: the files mode, then the app caches and the worker when `static/build.json` answers, so offline keeps its copy);
"Forget everything" is in the settings (`QQRESET.forgetAll()`, asks, then `run("all")`).
In the app both entries of the question also call `session_forget` (last session and kept indexes).
In the app "Close the files" is `run("files")`: no Undo, and nothing left for a later start.
Also the error-banner reset (`window.qqHardReset()`, the same full wipe as `run("all")`). How it works: `data-3200.md` ("Reset vero"); here only the residue and the measuring tools.

## Start guard (browser only)
- `reset.js` (loaded first) sets a timer at load. After 20 s (`?guardia=<ms>` in tests) with `AVVIO` neither `ready` nor `failed`, `QQRESET.guard()` shows the bar `#avvio-guardia` (`role=alert`). It leaves by itself when the start ends.
- Two buttons: «Refresh the app copy» (`run("engine")`: app caches and worker go, files and preferences stay) and «Forget everything» (`run("all")`).
- It reads `navigator.locks.query()`. When this page waits for an `mzlab-*` lock that another client holds, the text says to close the other mzLab tabs: the buttons would not help against a live tab.
- The milder recovery has an address too: `?reset=engine`.
- The app has no service worker and starts `ready`: no guard there.
- Test: `e2e_guardia_avvio` (an engine .wasm that never arrives, old cache and worker in the profile, a lock held by a second tab).

## What is left
- **Forget everything** and **qqHardReset**: OPFS only `mzlab/` with empty `conv/ feat/ files/ idx/ tiles/ warm/` (recreated by the new page); `mzlab_lab` recreated empty (`kv:1` if a second tab was indexing); caches only `mzlab-app-<version>` (sometimes `mzlab-big-*` from idle prefetch); localStorage only keys written by the new page (`mzlab.launches`, `mzlab.migrated`, `mzlab.bar.*`, `mzlab.memBudget.log`).
- **Files**: kept are `librerie`, `mzlab-libs`, `mzlab-libdir`, the preferences, the user lists (`user_lists:1`) and molecules (`molecules:1`) and the caches that do not start with `mzlab-big-` (also `mzlab-app-*` and foreign caches); the invented folder and database are removed; `kv` is rebuilt (2-3 rows); `conv/ files/ idx/ warm/` stay in `mzlab/`.
- The session marker `mzlab.session` is absent at the start of the new page with all three entry points. After "all" the new page reloads once for isolation (`isolateOnce`) unless it is already `crossOriginIsolated`; "files" reloads once.
- Run-to-run spread is large only where the service worker unregister or a second indexing tab is involved (a second tab indexing makes the OPFS wipe retry for about 2 s).

## How to measure
- `python3 tools/prepara_sito.py` (builds the `.wasm` engine too; `tools/build_site.py` alone is not enough), then `python3 tests_e2e/misura_reset.py [--rep 3] [--only all_a_50,files_b_50] [--out FILE] [-v]`, then delete `site/`. It prints one JSON line per run and a table (median/max); it asserts nothing. `verifica.py` runs only `e2e*.py`, so CI never launches it.
- Probe `tests_e2e/lib_reset.py`: `seed(pg, n)` creates `n` filler files in `mzlab/files` and `mzlab/idx`, an invented folder and database, `librerie`, `mzlab-libs`/`mzlab-libdir`, one list, one molecule, three caches and three preferences; `probe(ctx)` wraps, for timing only, `removeEntry`, `deleteDatabase`, `caches.delete`, `unregister`, `qqEngineStop`, `QQRESET.run`/`last`, the `setItem` calls made during `QQ_RESETTING`, `lr_clear` and `qqReady`; `state(pg)` lists OPFS, databases and rows per store, caches, localStorage, service workers and `storage.estimate()`.
- Binding calls made while the page unloads are lost: the probe also keeps its log in sessionStorage (`__rs.prev`) and the next page sends it again.
- Variants (50 files): a = idle engine, filler files only; a2 = two example files open; b = the same tab indexes a large synthetic mzML (~33 MB, `tests_e2e/mzml_grande.py`); c = a second tab open and idle; d = a second tab indexing; e = user lists read once (`LISTE.ready()`).
- "Total" = click to `qqReady` of the new page. A new page in a second-tab variant (c, d) is not `crossOriginIsolated`, so its total has no isolation reload.
- WebKit and Firefox are not available in the container (Chromium only).

## Delete everything in the app
`run("all")` keeps the run mark (`mzlab.run`), so the reloaded page is not a cold start and `?riparti=1` reaches the engine: no last session, kept index or recent file stays. «Forget everything» forgets what the site forgets: the saved molecules, the keys of the assistant and the last Flow results (`lr_clear` without scope, `Store::forget_user`), and the chosen folders and settings of `config.json` (`forget_settings`; `opened_by` stays, it gives file types back). Files the user saved, the library folder and the data folder included, are never touched.

## Last session (desktop app)
At a cold start the page sends `lr_clear` with `keep: true`. Before the store is cleared the engine writes the run that ends to `last-session.json` of the data folder: its files
(`session_last.rs`: registration order, a native sample by all its member files, the app's own files left out) and its work (`session_work.rs`: `files.json` and `kv.json` as they were, so the
notebook with integrations, notes, panels, drawing). A run that held no file leaves the earlier session and only puts its drawing beside it: «Reopen last drawing» sends `lr_drawing_back`. When the file cannot be written `lr_clear` answers `stay`: nothing is cleared. `reset.js` puts the choices of localStorage aside in `mzlab.last.choices`.
The app still starts empty. Under the examples the start page shows «Reopen last session» with the number and the names of its files (`shim/session-last.js`; more than 12: the first ten and «Show all N»): a click sends `lr_session_back`, puts the choices back and
loads the page again, so the session opens as after a reload. A drawing made in the new run wins. A `last-session.json` of a version before 1.3 has only paths: `session_reopen` registers them.
Only one session is kept: a later run that held other files replaces it. Files that are gone are never a message on the start page: with none left the page opens as the first time (the button comes back if the files do), with some left the tooltip of the button names the others.

What stays in every run (`KEEP_LS`, and the main database without its files): settings, the user's lists and contaminant rows, the levels and tags of features, the names typed in the FAIR and
review forms. Tests: `crates/mzlab-desktop/tests/e2e_shim_reopen.py`, real window killed with SIGKILL: `e2e_window_reopen.py`.
