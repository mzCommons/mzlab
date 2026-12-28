# Desktop app: open data files with mzLab by default

Issue #6127. The app asks once, with a clear choice, whether mzLab should open `.mzML`, Thermo `.raw`, `.wiff` and `.wiff.scan` files on a double click. Only Yes changes anything. The site has no equivalent: a browser page cannot register itself for the desktop. There is no CLI route either: it is a setting of the installed window app.

## Files
- `crates/mzlab-desktop/src/assoc.rs`: the kinds offered (`KINDS`, same MIME types as `fileAssociations` of `tauri.conf.json`, checked by `tests/assoc.rs`), the answer type and the Linux part.
- `assoc_os.rs`: `apply` and `standing` per system. `assoc_mac.rs`: the only `unsafe` (four Launch Services calls, strings released).
- `open.rs`: commands `assoc_get` (adds `standing`; `start: true` counts a start and returns `due`), `assoc_answer` (`si` does the setting and returns what was done), `assoc_reset`.
- `opening.rs`: `record_opening` (alternate openings from outside) and `record_launch` (2nd and 8th start). `risposta` in `config.json` (`si` or `mai`) ends the question. Never asked when `standing` is `default`.
- Page: `mzlab/web/predefinito.js` (`DESKDEF`), keys `predef.*`, test `tests_e2e/e2e_predefinito.py` with simulated Tauri.

## What Yes does
- Linux: user files only. `mimeapps.list` gets the default for the four types. `~/.local/share/mime/packages/mzlab.xml` defines the types; `.raw` also has a content rule (the Thermo header), so a photo `.raw` is not taken by name. A running AppImage gets its own `.desktop` file, written again at each Yes; the one inside the mounted image (`APPDIR`) does not count as installed. After Yes, a start of a new AppImage points that file at itself when the old AppImage is gone (`follow_appimage`). Without a `.desktop` file and without an AppImage the page shows the steps.
- macOS: Launch Services (`LSSetDefaultRoleHandlerForContentType`), only for a dynamic type (`dyn.…`): nobody else declares it. A type another program declares is left alone and listed (`partial`), with the Finder steps. macOS sees only the last extension, so `.wiff.scan` is the `scan` type.
- Windows: no program may set itself as default. `ms-settings:defaultapps` is opened and the user confirms. Nothing is written to the registry; the installer already registers the types.

## What the installers do
- `.deb`: `linux/mzlab-mime.xml` (installed in `/usr/share/mime/packages`) defines the types that the `.desktop` file claims; without it an mzML is plain XML and another program opens it. The package depends on `desktop-file-utils`: without its trigger no program is registered for a type (seen on a bare Ubuntu 22.04). `linux/main.desktop` is the Tauri template plus `%F`: files selected together start one process.
- Windows: `windows/associations.nsh` (NSIS hooks). A type that another program owns, for the user or for the machine, stays with it and mzLab is in "Open with"; a free type opens with mzLab; the uninstall leaves no empty value.
- Windows: `windows/close-app.nsh` takes the place of the template's step that closes a running mzLab. The template closes by force every program that has `mzlab.exe` open, services of Windows too. Ours closes only mzLab, waits for the others and gives up before it changes anything. It must stay the first step of both hooks (#9153).
- Check with the real packages: `crates/mzlab-desktop/tests/installer_check.py` (step of `desktop.yml`, not in the publishing calls): last release, new build over it, a file opened by its type, uninstall.
- `.raw` folders (Waters), Agilent `.D` and Bruker `.d` cannot be associated by any system: the text says so.

## Not proven in the cloud
Only Linux runs here (`tests/assoc.rs`, in a temporary home). The macOS and Windows code is type-checked for both targets (`cargo check --target`), not run. By hand on a Mac: Yes with the app in `/Applications`, then double click a `.mzML`, a `.wiff` and a `.raw`; a photo RAW must still open in its own program; `standing` is `default` afterwards, so the question does not come again.

## Opening from outside
`src/opening.rs`, pure logic, test `tests/opening.rs`; Tauri glue in `open.rs` and `startup.rs`; page `mzlab/web/predefinito.js`, `DESKDEF`, test `tests_e2e/e2e_predefinito.py`.

- Extensions, a single source: `mzlab_lettori::estensioni()` (`apertura::file_extensions`, without the `.d` folders); the filter of `pick_files`, `is_openable` and `bundle.fileAssociations` of `tauri.conf.json` (mzML, mzXML, raw, wiff, lcd, qgd, cdf, and `scan` for the companion `.wiff.scan`; not `.nc`) derive from it;
- Associations: `rank` (tauri-utils 2.10.1, `LSHandlerRank`): `Editor`+`Default` for raw, wiff, lcd, qgd (vendor formats, no other common program claims them), `Viewer`+`Default` for mzML and mzXML, `Viewer`+`Alternate` for cdf and `scan` (generic: never default, never `Owner`). Only Yes in the notice (`predef.*`) sets the default app, as the system allows: `desktop-default-app.md`.
- Opening from the system: `plan_from_paths`: `X.wiff.scan` opens the `.wiff` beside it (same folder, case-insensitive), a `.wiff` brings its `.wiff.scan` along, `.wiff.scan` without `.wiff` and stray `.scan` files are refused (`Plan.refused`, `take_opened` → `refused`): the page says why (`predef.scan.needs.wiff`), nothing opens; `mzlab x.wiff.scan` = same function; the site has no equivalent (the browser does not see neighbouring files).
- Drawings (`.ket`): associated (`opening::DRAWING`); `take_opened` separates them (`is_drawing`) and gives them in `drawings`; `predefinito.js` opens Drawing with `TPDraw.load`. Saving = the editor's export (asks where). `.mol`, `.sdf`, `.smi` never claimed.
- Check: `tests/opening.rs` compares the configuration file with the list. Folders (`.D`, `.d`, Waters `.raw`): no OS associates them (macOS only with a "package" UTI, which would break the Thermo `.raw`); they open from `mzlab <folder>`, second instance, "Open with"/icon (`is_folder_dataset`), same queue as "Open".
- `.mzml.gz` opens from the dialog (filter `gz`) and from the system but has no association of its own (compound extension); `.mzxml.gz` and `.mea.gz` do the same.
- Single instance: `tauri-plugin-single-instance` 2.5.4 (first plugin, feature `app` only) passes argv and current folder of a second launch (Windows, Linux) to the open window; argv at cold start; `RunEvent::Opened` on macOS.
- The paths (existing files of the registry, `.d`/`.raw` folders, `.ket`) go into the `Pending` queue; event `mzlab-open` and command `take_opened` register them like the files of the choice window and open them in the Data view (`MZLAB_TOFILE` of the shim). Files arrive in the side list (`tests_e2e/e2e_predefinito.py`, step `opened_files_reach_the_side_list`, with simulated Tauri).
- `record_opening` counts the openings from outside and asks on alternate ones, `record_launch` at the 2nd and 8th start, until `risposta` in `config.json` (`si` | `mai`) closes it. Commands `assoc_get`, `assoc_answer` (`si`/`mai`/`no`; `si` does the setting), `assoc_reset`. Modal `<dialog>` (Yes; Not now; Don't ask again), row «Open data files with mzLab» in the settings. What Yes does per system: `desktop-default-app.md`.
