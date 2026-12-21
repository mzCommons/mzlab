# Download mzLab

mzLab runs in the browser with nothing to install: <https://mzcommons.github.io/mzlab/>. The desktop app and the command-line tool are on the [latest release](https://github.com/mzCommons/mzlab/releases/latest).

## Desktop app
- **Windows, Intel or AMD**: `mzLab-<version>-Windows.exe`
- **Windows on ARM** (Snapdragon PCs): `mzLab-<version>-Windows-ARM64.exe` (native; the file above also works there, only slower)
- **Mac, Apple silicon and Intel**: `mzLab-<version>-Mac.dmg` (one file for both chips)
- **Linux, Intel or AMD (x86_64)**: `mzLab-<version>-Linux.AppImage` or `mzLab-<version>-Linux.deb`
- **Linux ARM64**: no app yet, use the browser version or the command line

`SHA256SUMS` on the release page lists the checksum of every file. Your files never leave your computer. Opening the app the first time on a Mac or on Windows: [`docs/download-app.md`](docs/download-app.md).

## Command line
`mzlab-cli-<system>-<chip>` for Linux, macOS and Windows (Intel/AMD and ARM64 each), on the same release page; it needs no app. Linux and Mac: `curl -fsSL https://raw.githubusercontent.com/mzCommons/mzlab/main/tools/install.sh | sh` (checks `SHA256SUMS`, installs in `~/.local/bin`). Windows: `curl.exe -LO` the file and `SHA256SUMS`, then compare `Get-FileHash`. A Mac file saved with a browser needs `xattr -d com.apple.quarantine FILE` once. The app contains the same program: `mzlab cli ...`. Use it with Claude: [`docs/use-with-claude.md`](docs/use-with-claude.md). The Linux `.deb` also installs `mzlab-cli`, which runs on a server with no desktop (`mzlab cli` needs the desktop libraries of the app).

## Source and license
<https://github.com/mzCommons/mzlab>, MIT license. Cite mzLab with the DOI [10.5281/zenodo.24946752](https://doi.org/10.5281/zenodo.24946752).
