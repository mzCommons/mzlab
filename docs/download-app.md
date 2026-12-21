# Download the latest app

For a first installation, use the [latest stable release](https://github.com/mzCommons/mzlab/releases/latest). [Choose the file for your computer](../DOWNLOAD.md#desktop-app) and download `SHA256SUMS` from the same release.

Testing changes from `main`? Use the separate [app-prebuilt downloads](../DOWNLOAD.md#preview-builds). The verification and first-open steps below apply to either build.

## Check the download (optional)

Before opening a file, compare its SHA-256 with the line for its exact name in `SHA256SUMS` from the same build. In the download folder, replace `FILE` with the downloaded filename.

- Mac: `shasum -a 256 "FILE"`
- Windows PowerShell: `Get-FileHash -Algorithm SHA256 -LiteralPath "FILE"`
- Linux: `sha256sum "FILE"`

If the hashes differ, stop. Download the file and checksums again from the same build. If the warning persists, report it privately via [Security](https://github.com/mzCommons/mzlab/security/advisories/new).

## Open the app on a Mac (unsigned)

1. Open the verified `.dmg` and drag mzLab into **Applications**.
2. Open mzLab. On older versions of macOS, you can **right-click** the app and choose **Open**.
3. For an unidentified developer warning, use **System Settings > Privacy & Security > Open Anyway** only if you trust the download and your organization permits it.

If macOS reports damage or malware, stop. Do not remove quarantine with `xattr -dr com.apple.quarantine` to bypass that warning.

## Windows and Linux

- **Windows** — Open the verified `.exe`. If SmartScreen warns about an unrecognized app, choose **More info** to review the file. Select **Run anyway** only if you trust it and your organization permits it.
- **Linux** — Install the `.deb` with your package manager, or make the AppImage executable with `chmod +x "FILE"` and run `"./FILE"`. Substitute the actual filename in both commands.

## For maintainers
Built by `.github/workflows/app-main.yml`; see `docs/agenti/release.md`. Apple signing and notarisation are the owner's later decision.

Installer art: `tools/make_installer_art.py` draws the Mac window background (`dmg-background.png`, `@2x`) and the Windows sidebar and header images (`windows-*.bmp`, `bundle.windows.nsis`). Mac installer window: `bundle.macOS.dmg` in `crates/mzlab-desktop/tauri.conf.json` sets the size and the icon positions for local builds; on CI Tauri skips the Finder styling, so `desktop.yml` rebuilds the `.dmg` with dmgbuild (`tools/dmg_settings.py`, same layout; the Tauri `.dmg` stays if that step fails); the mounted volume takes the app icon. The `.dmg` file itself always shows the system's generic disk-image icon in Finder: a custom file icon lives in an extended attribute that a browser download drops, so nothing in the build can change it. Keep file names with hyphens and no spaces: GitHub turns spaces in asset names into dots.
