# Download the latest app

The desktop app built from the newest `main`, for Mac, Windows (Intel/AMD and ARM64) and Linux (x86_64), is on one page that is rebuilt up to three times a day (06:07, 12:07 and 18:07 UTC) when the app changed:
<https://github.com/mzCommons/mzlab/releases/tag/app-prebuilt>

It is a pre-release called `app-prebuilt`: **not a release of mzLab** and never "latest". Numbered versions (1.0.0 and later) are on the [Releases](https://github.com/mzCommons/mzlab/releases) page. Its notes say which commit and which date the files come from. The web part of an installed app also refreshes itself from the site; only the native part needs a new download. To hear when a newer build exists, turn on "Newer builds" in the app's Settings (once a day, nothing is downloaded by itself).

Choose your file:
- **Mac** (Apple silicon and Intel, one file): `mzLab-latest-Mac.dmg`
- **Windows, Intel or AMD**: `mzLab-latest-Windows.exe`
- **Windows on ARM** (Snapdragon PCs): `mzLab-latest-Windows-ARM64.exe`
- **Linux, Intel or AMD (x86_64)**: `mzLab-latest-Linux.AppImage` or `mzLab-latest-Linux.deb`. On Linux ARM64 use the browser version or the command line.

The files are not signed or notarised yet, so the system warns the first time. Your files never leave your computer.

## Open the app on a Mac (unsigned)
1. Open the `.dmg` and drag mzLab into **Applications**.
2. In **Applications**, **right-click** (or Control-click) mzLab and choose **Open**, then **Open** again in the dialog. Do this once; afterwards it opens normally.
3. If macOS says the app "is damaged" or "cannot be opened", open **Terminal** and run: `xattr -dr com.apple.quarantine /Applications/mzLab.app`, then open the app again.
4. Another way: **System Settings > Privacy & Security**, scroll down, **Open Anyway** next to the message about mzLab.

## Windows and Linux
- Windows: if SmartScreen says "Windows protected your PC", click **More info**, then **Run anyway**.
- Linux: `chmod +x mzLab-latest-Linux.AppImage`, then run it; or install the `.deb` with your package manager.

## Check the download (optional)
`SHA256SUMS` on the same page lists the checksum of each file: `shasum -a 256 -c SHA256SUMS` on a Mac or Linux.

## For maintainers
Built by `.github/workflows/app-main.yml`; see `docs/agenti/release.md`. Apple signing and notarisation are the owner's later decision.

Installer art: `tools/make_installer_art.py` draws the Mac window background (`dmg-background.png`, `@2x`) and the Windows sidebar and header images (`windows-*.bmp`, `bundle.windows.nsis`). Mac installer window: `bundle.macOS.dmg` in `crates/mzlab-desktop/tauri.conf.json` sets the size and the icon positions for local builds; on CI Tauri skips the Finder styling, so `desktop.yml` rebuilds the `.dmg` with dmgbuild (`tools/dmg_settings.py`, same layout; the Tauri `.dmg` stays if that step fails); the mounted volume takes the app icon. The `.dmg` file itself always shows the system's generic disk-image icon in Finder: a custom file icon lives in an extended attribute that a browser download drops, so nothing in the build can change it. Keep file names with hyphens and no spaces: GitHub turns spaces in asset names into dots.
