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
- Check with the real packages: `crates/mzlab-desktop/tests/installer_check.py` (step of `desktop.yml`, not in the publishing calls): last release, new build over it, a file opened by its type, uninstall.
- `.raw` folders (Waters), Agilent `.D` and Bruker `.d` cannot be associated by any system: the text says so.

## Not proven in the cloud
Only Linux runs here (`tests/assoc.rs`, in a temporary home). The macOS and Windows code is type-checked for both targets (`cargo check --target`), not run. By hand on a Mac: Yes with the app in `/Applications`, then double click a `.mzML`, a `.wiff` and a `.raw`; a photo RAW must still open in its own program; `standing` is `default` afterwards, so the question does not come again.
