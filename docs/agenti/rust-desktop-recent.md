# Desktop app: recent files and folders

Current state of the list of what the app opened last (`crates/mzlab-desktop`). App only: no `.wasm` or CLI leg (the site keeps its files in OPFS).

- **Code**: `crates/mzlab-desktop/src/recent.rs`, pure rules and the file; no window system. Tests: `recent_tests.rs`.
- **File**: `recent.json` in the data folder: entries `{paths, kind (file|folder), opened}`, newest first, at most 12 (`CAP`).
  A missing or damaged file is an empty list, never an error.
- **Rules**: the paths of an entry are sorted, so one dialog or drop of the same files is one entry whatever the order; adding the same
  set again moves it to the top; the 13th drops the oldest.
- **For the page** (`Recent::view`): name, number of files, parent folder name, date, `missing` (any path gone); never the full path.
- **Noted** (`recent_cmd.rs::note`): the files of the system dialog, a drop, the folder dialog and an entry opened again; only paths that exist.
  Files of the remembered data folder are not noted (they have their own list).
- **Commands**: `recent_list` (names only), `recent_open {i}` (registers the paths like the dialog and returns the stubs; a path that is gone
  is an error), `recent_remove {i}`, `recent_clear`.
- **Page**: `mzlab/web/recent-list.js` (loaded by `desktop-shim.js`) draws «Recent» under the drop area of the start page, nothing when empty; a
  missing entry is greyed with «not found» and a × to remove it; «Clear recent» empties it; redrawn when the window gets focus
  and at the event `recent-changed`, which `note` sends after a drop or a dialog. `i` is a place in the list of the app: a click asks the list again and takes the place
  of the entry it shows (`place`), since every opening moves the entries. Texts: `lang/en/recent.js`.
- **Tests**: `crates/mzlab-desktop/tests/e2e_shim_recent.py` (fake Tauri: drawn, opens, removes, clears; in `desktop.yml`).
- **macOS menu**: File > Open Recent (`menu.rs`: `fill_recent`, `refresh_recent`, ids `recent.open.N` and `recent.clear`), redrawn whenever the list changes;
  a missing file is greyed, «Clear Menu» empties it. A choice registers the files (`recent_cmd::open_from_menu`) and sends them to the page as the
  `recent-opened` event, which `recent-list.js` hands over like a drop. Test: the `recent-opened` step of `e2e_shim_recent.py` (the menu itself is not run in CI).
- **The system's list** (`recent_os.rs`): what `note` gets also goes to the menu of the Dock icon (macOS, `NSDocumentController`, main thread) and to the
  jump list of the taskbar button (Windows, `SHAddToRecentDocs`, a thread of its own), at most ten files of one opening. The system shows only files
  that are still there, and on Windows only types the installed app is registered for. A choice comes back like a double click (`open.rs`).
- **Clearing the system's list**: «Clear recent» empties this app's list only (`clearRecentDocuments`, `IApplicationDestinations::RemoveAllDestinations`).
  Never call `SHAddToRecentDocs` with no path: it empties the list of every program. An entry removed with × stays in the system's list.
- **Portable mode** adds nothing to the system's list: it leaves no trace on the computer.
- **Checks**: `tests/e2e_smoke.py` `check_jump_list` (Windows job: the files reach the recent files of Windows). By hand (issue #6939): the Dock menu
  and the jump list themselves, a choice in each, and «Clear recent».
