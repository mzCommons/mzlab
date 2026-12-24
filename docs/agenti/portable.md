# Portable mode (USB stick)

Part of #5553 (`PORTABLE-DATA-DIR`). Code: `crates/mzlab-desktop/src/portable.rs`.

- On: a file named `portable` beside the program (the `.exe`, the AppImage, or the folder of the `.app`), or `MZLAB_PORTABLE=1`. `MZLAB_PORTABLE=0` forces it off.
- Then settings, `window.json`, `look.json`, `recent.json`, the session, the self-update files and the engine cache live in `data/` beside the program; the web view files go to `data/webview`.
- Self-update is off in portable mode: it would replace the program on the stick. Update by replacing the files.
- A stick that cannot be written falls back to the system folders, so nothing breaks on a locked stick.
- Not measurable from the cloud: the "nothing written outside the stick" check needs a real stick; the AppImage and the `.app` with the marker need a real PC and Mac.

## Windows zip (PORTABLE-WIN-ZIP)
- `desktop.yml` makes `mzlab-portable.zip` (`mzLab/mzlab.exe` + empty `portable`) on the x64 Windows job and keeps it in the `mzlab-desktop-Windows` artifact. It is not a release asset yet: that needs a name in `tools/note_release.py` and a line in `release.yml`.
- A fixed WebView2 runtime is not bundled: Microsoft gives no permanent link with a hash, the zip would grow by about 300 MB, and a copy inside a release gets no security updates. The user adds it (`docs/users/usb.md`); for a PC that is never online there is also the offline installer (#4791).
- `portable::runtime_in` finds it in `webview2/` or in one folder inside (the shape of the `.cab`), ignores a copy without its program and a network path, and `main` sets `WEBVIEW2_BROWSER_EXECUTABLE_FOLDER`. `grant_runtime` gives the read rights that Windows 10 wants from version 120 on (`icacls`, once for each place).
- Proof: `portable_zip_check.py --own-webview`, in the nightly `desktop.yml` and in runs by hand, starts the zip with a pinned older runtime and reads its version back from the profile. Not proved: Windows 10, a FAT stick, a real PC without WebView2.
