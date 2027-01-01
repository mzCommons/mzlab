# Download mzLab

mzLab runs in the browser with nothing to install: <https://mzcommons.github.io/mzlab/>. For a first installation, open the [latest stable release](https://github.com/mzCommons/mzlab/releases/latest). Under **Assets**, look for your platform. Here `<version>` stands for the release number without the leading `v`.

## Desktop app
- **Windows, Intel or AMD**: `mzLab-<version>-Windows.exe`
- **Windows on ARM** (Snapdragon PCs): `mzLab-<version>-Windows-ARM64.exe` (native; the file above also works there, only slower)
- **Windows, Intel or AMD, no internet on that PC**: `mzLab-<version>-Windows-offline.exe` (from release 1.3.0), see [below](#no-internet-on-that-computer)
- **Mac, Apple silicon and Intel**: `mzLab-<version>-Mac.dmg` (one file for both chips)
- **Linux, Intel or AMD (x86_64)**: `mzLab-<version>-Linux.AppImage` or `mzLab-<version>-Linux.deb`
- **Linux ARM64**: no app yet, use the browser version or the command line

Download `SHA256SUMS` from the same release. Then [check your file](#check-the-download-optional) and open the app: [Mac](#open-the-app-on-a-mac-unsigned), [Windows or Linux](#windows-and-linux). The `.sig` files are for the updater. They are not installers.

When a release includes a build attestation, you can also check its origin with the GitHub CLI. Replace `FILE` with the downloaded filename in `gh attestation verify "FILE" --repo mzCommons/mzlab`.

## Command line
On the same release page, look for `mzlab-cli-<system>-<chip>` on Linux and macOS, or `mzlab-cli-windows-<chip>.exe` on Windows. Choose `x86_64` for Intel or AMD and `aarch64` for ARM64. [Check the file](#check-the-download-optional) before running it. If the release lists a compressed copy, take that one, it is about a third of the size: `.tar.xz` on Linux and macOS (unpack it with `tar -xf FILE.tar.xz`), `.zip` on Windows.

On Linux and macOS, download and review the [installer](../../tools/install.sh), then run `sh install.sh` from its folder. It checks `SHA256SUMS` and installs in `~/.local/bin`. The app also provides `mzlab cli`. The Linux `.deb` installs `mzlab-cli` for servers without a desktop. See [Use with Claude](../use-with-claude.md).

## No internet on that computer

Download one file on a computer that is online, check it, and copy it to a USB stick.

- **Windows, Intel or AMD**: `mzLab-<version>-Windows-offline.exe`. It holds Microsoft Edge WebView2, which the normal installer downloads when the PC lacks it. If the PC already has WebView2, the normal installer also works offline.
- **Mac**: the normal `.dmg`.
- **Linux**: the `.AppImage`. The `.deb` can need packages from the network. If the AppImage asks for FUSE, run it with `--appimage-extract-and-run`.

Download `mzLab-libraries-<version>.zip` from the same release. In the desktop app, press **Libraries**. On the **Spectra** tab, select **Install from file…** and pick the ZIP file.

### Behind a proxy
In many universities and companies the network goes through a proxy. After version 1.3.0 the app and the command line use the proxy of Windows or macOS, or the variables `HTTPS_PROXY` and `NO_PROXY`, and they trust the certificates installed on the computer. A proxy set by an automatic script (PAC) or with a separate login is not supported: ask your IT office for a direct address.

## Preview builds

Only for testing changes from `main`: [app-prebuilt](https://github.com/mzCommons/mzlab/releases/tag/app-prebuilt) replaces its files up to three times a day when the app changes. Check the commit and date in the notes. In these filenames, `latest` means the latest **preview**.

- **Mac** (Apple silicon and Intel, one file): `mzLab-latest-Mac.dmg`
- **Windows, Intel or AMD**: `mzLab-latest-Windows.exe`
- **Windows on ARM** (Snapdragon PCs): `mzLab-latest-Windows-ARM64.exe`
- **Linux, Intel or AMD (x86_64)**: `mzLab-latest-Linux.AppImage` or `mzLab-latest-Linux.deb`. On Linux ARM64 use the browser version or the command line.

[Check and open the preview](#check-the-download-optional) with its own `SHA256SUMS`.

## Check the download (optional)

Before opening a file, compare its SHA-256 with the line for its exact name in `SHA256SUMS` from the same build. In the download folder, replace `FILE` with the downloaded filename.

- Mac: `shasum -a 256 "FILE"`
- Windows PowerShell: `Get-FileHash -Algorithm SHA256 -LiteralPath "FILE"`
- Linux: `sha256sum "FILE"`

If the hashes differ, stop. Download the file and checksums again from the same build. If the warning persists, report it privately via [Security](https://github.com/mzCommons/mzlab/security/advisories/new).

## Open the app on a Mac (unsigned)

mzLab has no Apple signature yet, so macOS blocks the first start. Do these steps only for a file from the official release page.

1. Compare the checksum of the `.dmg` with `SHA256SUMS`, as described above. If it differs, stop.
2. Open the `.dmg` and drag mzLab into **Applications**.
3. Open mzLab. If macOS blocks it, go to **System Settings > Privacy & Security** and choose **Open Anyway**. On macOS 14 or earlier you can also **right-click** the app and choose **Open**.
4. If macOS says that the app **is damaged** and the checksum was right, the cause is the missing signature. Run this command in Terminal, then open mzLab again: `xattr -dr com.apple.quarantine /Applications/mzLab.app`. It removes the download mark from mzLab only.

If macOS says that the app contains malware or will damage your computer, stop, move it to the Trash and [report it](https://github.com/mzCommons/mzlab/security/advisories/new). On a computer of your organization, ask its administrator first.

## Windows and Linux

- **Windows**: open the verified `.exe`. If SmartScreen warns about an unrecognized app, choose **More info** to review the file. Select **Run anyway** only if you trust it and your organization permits it. Smart App Control, a different protection of Windows 11, blocks programs without a known signature and has no **Run anyway**. If it blocks mzLab, use the [browser version](https://mzcommons.github.io/mzlab/): you do not have to turn the protection off.
- **Linux**: install the `.deb` with your package manager, or make the AppImage executable with `chmod +x "FILE"` and run `"./FILE"`. Substitute the actual filename in both commands.

### Linux: an empty window or a crash when changing theme

If you previously set `WEBKIT_DISABLE_DMABUF_RENDERER=1` for an empty window, this setting can make mzLab quit when you switch between light and dark themes. Close mzLab and try the default renderer for one launch:

- **Debian package** — `env -u WEBKIT_DISABLE_DMABUF_RENDERER mzlab`
- **AppImage** — `env -u WEBKIT_DISABLE_DMABUF_RENDERER "./FILE"` (replace `FILE` with the AppImage filename)

If this works, remove the setting from your mzLab launcher. These commands leave other applications unchanged.

Some graphics drivers, especially NVIDIA on Wayland, can leave the window empty. If the default renderer still shows an empty window, try the [browser version](https://mzcommons.github.io/mzlab/) and [report the problem](https://github.com/mzCommons/mzlab/issues/new/choose). Include your graphics card, driver version and whether you use Wayland or X11.

## Remove mzLab

Your data files are never touched.

- **Windows**: **Settings > Apps > Installed apps**, then mzLab and **Uninstall**. Tick the box about the application data to remove settings and saved sessions too.
- **Mac**: move mzLab from **Applications** to the Trash. Settings and saved sessions are in `~/Library/Application Support/io.github.freeesta.mzlab`, temporary files in `~/Library/Caches/io.github.freeesta.mzlab`.
- **Linux**: remove the `mz-lab` package, or delete the AppImage. Settings and saved sessions are in `~/.local/share/io.github.freeesta.mzlab`, temporary files in `~/.cache/io.github.freeesta.mzlab`. If you made the AppImage the program for your files, delete `~/.local/share/applications/mzlab.desktop` too.
- **USB stick**: delete the folder of the program. Everything is in it.

## Source and license
<https://github.com/mzCommons/mzlab>, MIT license. Cite mzLab with the DOI [10.5281/zenodo.24946752](https://doi.org/10.5281/zenodo.24946752).

For third-party terms, see the [component licenses](../licenses/THIRD-PARTY-LICENSES.md) and [generated notices](../licenses/THIRD-PARTY-NOTICES.txt).
