# Desktop app: open data files with mzLab

Issues #6127, #9271. One window, «Open data files with mzLab»: a row for each maker with its file types, the program that opens them now and a switch, and one button that turns all on. It opens from the settings, and as a question at a start of the app. Nothing changes before the user turns something on. The site has no equivalent: a browser page cannot register itself for the desktop. There is no CLI route either: it is a setting of the installed window app.

## Files
- `crates/mzlab-desktop/src/assoc.rs`: the kinds and their groups (`KINDS`; a new entry of `fileAssociations` must get a group or be left out on purpose, `tests/assoc.rs`), the table of the page (`Table`), `Standing` for the question (only the usual kinds, `ASKED`).
- `assoc_os.rs`: `seen`, `set`, `open_settings`, `follow` for the system. `assoc_linux.rs` (compiled and tested everywhere), `assoc_mac.rs`, `assoc_win.rs`: the work.
- `open.rs`: `assoc_get` (the table; with `start` only `due`), `assoc_answer {answer, ids}` (`on` and `off` change the groups and give the new table, `left`: the kinds that are not as asked; `mai`, `no`, `settings`).
- `config.json`: `opened_by` keeps the program that had each type (Linux, macOS); `risposta` ends the question (`si` at the first choice, `mai`).
- Page: `mzlab/web/predefinito.js` (`DESKDEF`), `predefinito-dialogo.js` (`DESKDEFDLG`), keys `predef.*`, test `tests_e2e/e2e_predefinito.py` with simulated Tauri. A newer page in an older app (a table without `groups`) asks for the update of the app.

## What a switch does
The switch shows what the system answers after the change, never what was asked.
- **Linux**: user files only. On: `mimeapps.list` names mzLab, `~/.local/share/mime/packages/mzlab.xml` (the file of the package) defines the types; `.raw` has a content rule, so a photo is not taken by name. Off: the program that had the type, or no choice. An AppImage gets its own `.desktop` file that claims only the types turned on; a new AppImage points it at itself when the old one is gone (`follow_appimage`). Without a `.desktop` file and without an AppImage the window says how to install.
- **macOS**: Launch Services (`LSSetDefaultRoleHandlerForContentType`). The Finder sees only the last extension: `.wiff.scan` is the `scan` type, and `.raw` is a type that macOS declares for camera photos, so the row says that photos go with it. Off: the program that had the type, else another that opens it; without any, mzLab keeps the type and the window says so.
- **Windows**: the user's registry (`Software\Classes`).
  A type without a sealed choice of the user (`UserChoice`) changes at once. For the others Windows lets only the user decide: the window names them and opens the page of mzLab in the default apps (`ms-settings:defaultapps?registeredAppUser=mzLab`, Windows 11; the general page in Windows 10), for which the app registers its `Capabilities`. Back in the window, the switches are read again.
  `<class>_backup` holds the program that had the type, `mzLab_choice` the choice (`1`, `0`). The portable copy writes the classes too. A Store install has a private registry: there only the settings page.

## What the installers do
- `.deb`: `linux/mzlab-mime.xml` (installed in `/usr/share/mime/packages`) defines the types that the `.desktop` file claims; without it an mzML is plain XML and another program opens it. The package depends on `desktop-file-utils`: without its trigger no program is registered for a type (seen on a bare Ubuntu 22.04). `linux/main.desktop` is the Tauri template plus `%F`: files selected together start one process.
- Windows: `windows/associations.nsh` (NSIS hooks). A type that another program owns, for the user or for the machine, stays with it and mzLab is in "Open with"; a free type opens with mzLab; a choice made in the app (`mzLab_choice`) wins over both at an update; the uninstall leaves no empty value and removes the `Capabilities`.
- Windows: `windows/close-app.nsh` takes the place of the template's step that closes a running mzLab. The template closes by force every program that has `mzlab.exe` open, services of Windows too. Ours closes only mzLab, waits for the others and gives up before it changes anything. It must stay the first step of both hooks (#9153).
- Check with the real packages: `crates/mzlab-desktop/tests/installer_check.py` (step of `desktop.yml`, not in the publishing calls): last release, new build over it, a file opened by its type, uninstall.
- `.raw` folders (Waters), Agilent `.D` and Bruker `.d` cannot be associated by any system: the text says so.

## Not proven on real computers
`tests/assoc.rs` runs the Linux part in a temporary home; the unit tests of `assoc_win.rs` and `assoc_mac.rs` use the real registry and Launch Services of the CI runners, with invented types. By hand: on a Mac with the app in `/Applications`, turn Thermo on, double-click a `.raw`, turn it off, open a photo; on Windows 11, a type that already has a chosen program (settings page, then back); an AppImage and the `.deb` on a desktop.

## Opening from outside
`src/opening.rs`, pure logic, test `tests/opening.rs`; Tauri glue in `open.rs` and `startup.rs`; page `mzlab/web/predefinito.js`, `DESKDEF`, test `tests_e2e/e2e_predefinito.py`.

- Extensions, a single source: `mzlab_lettori::estensioni()` (`apertura::file_extensions`, without the `.d` folders); the filter of `pick_files`, `is_openable` and `bundle.fileAssociations` of `tauri.conf.json` (mzML, mzXML, raw, wiff, lcd, qgd, cdf, and `scan` for the companion `.wiff.scan`; not `.nc`) derive from it;
- Associations: `rank` (tauri-utils 2.10.1, `LSHandlerRank`): `Editor`+`Default` for raw, wiff, lcd, qgd (vendor formats, no other common program claims them), `Viewer`+`Default` for mzML and mzXML, `Viewer`+`Alternate` for cdf and `scan` (generic: never default, never `Owner`). The default app changes only in the window above.
- Opening from the system: `plan_from_paths`: `X.wiff.scan` opens the `.wiff` beside it (same folder, case-insensitive), a `.wiff` brings its `.wiff.scan` along, `.wiff.scan` without `.wiff` and stray `.scan` files are refused (`Plan.refused`, `take_opened` → `refused`): the page says why (`predef.scan.needs.wiff`), nothing opens; `mzlab x.wiff.scan` = same function; the site has no equivalent (the browser does not see neighbouring files).
- Drawings (`.ket`): associated (`opening::DRAWING`); `take_opened` separates them (`is_drawing`) and gives them in `drawings`; `predefinito.js` opens Drawing with `TPDraw.load`. Saving = the editor's export (asks where). `.mol`, `.sdf`, `.smi` never claimed.
- Check: `tests/opening.rs` compares the configuration file with the list. Folders (`.D`, `.d`, Waters `.raw`): no OS associates them (macOS only with a "package" UTI, which would break the Thermo `.raw`); they open from `mzlab <folder>`, second instance, "Open with"/icon (`is_folder_dataset`), same queue as "Open".
- `.mzml.gz` opens from the dialog (filter `gz`) and from the system but has no association of its own (compound extension); `.mzxml.gz` and `.mea.gz` do the same.
- Single instance: `tauri-plugin-single-instance` 2.5.4 (first plugin, feature `app` only) passes argv and current folder of a second launch (Windows, Linux) to the open window; argv at cold start; `RunEvent::Opened` on macOS.
- The paths (existing files of the registry, `.d`/`.raw` folders, `.ket`) go into the `Pending` queue; event `mzlab-open` and command `take_opened` register them like the files of the choice window and open them in the Data view (`MZLAB_TOFILE` of the shim). Files arrive in the side list (`tests_e2e/e2e_predefinito.py`, step `opened_files_reach_the_side_list`, with simulated Tauri).
- `record_opening` counts the openings from outside and asks on alternate ones, `record_launch` at the 2nd and 8th start, until `risposta` in `config.json` closes it; never when the usual kinds already open with mzLab.
