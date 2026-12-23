# Installing the desktop app

The desktop app shows the same page as the site in a window, with a native calculation engine that opens large files faster. It is **not required**: the site works on its own. Files stay on your computer, as on the site.

## Where to get it
From the [Releases](https://github.com/mzCommons/mzlab/releases) page of the repository: macOS (`.dmg`, Apple Silicon and Intel), Windows (`.exe`) and Linux (AppImage and `.deb`). The newest build of the code, not a numbered release, is on the `app-prebuilt` page ([how to open it](../../DOWNLOAD.md#check-the-download-optional)).

## Installing
- **Windows**: open the `.exe` and follow the steps. If "Windows protected your PC" (SmartScreen) appears, choose **More info → Run anyway**, only if the file comes from the Releases page of the official repository.
- **macOS**: open the `.dmg` and drag mzlab into Applications. If the app is not signed, on first launch hold Ctrl and click the icon, then **Open → Open**; alternatively System Settings → Privacy & Security → **Open Anyway**.
- Check that the file matches the `SHA256SUMS` of the release, if present.

## Updating
In the settings (gear icon) there is **"Check for updates"**; the app also checks when it starts.
- A change to the page only downloads the files that changed, from the official site `https://mzcommons.github.io/mzlab/`, and checks their SHA-256 hash.
- When a new version of the app itself is out, also a completely new one, mzLab downloads and checks it in the background and installs it: there is nothing to download from a web page.
  - **No file open**: the app says so for ten seconds and relaunches by itself on the new version. **"Not now"** stops it until the next start.
  - **A file open, a drawing or a running job**: nothing happens by itself. The new version is installed when you close the app, or at once with **"Install and relaunch"**.
  - If the new version does not start, the previous one comes back by itself. Settings, the list of recent files and "Reopen last session" stay as they were.
  - The computer asks for your password when mzLab was installed from the `.deb` or is in a folder of the administrator. A Mac app opened inside its disk image installs the new version in the Applications folder: from then on open that one.
  - On battery saving (Light mode) nothing is downloaded until you click.
  - **"Test builds"** in the settings (off at the start) also installs the builds made between two releases, up to three a day: the newest changes, less tested. The next release takes their place.
  - If the notice has only a download link (a program built by yourself, a disk locked against writing), it says why: install the new version from the Releases page by hand.
  - During lessons the [version freeze](teachers.md#version-freeze-during-lessons) applies.

## Problems
If the app does not start, try the site in a browser and report the problem with an [issue](https://github.com/mzCommons/mzlab/issues/new/choose) (operating system and version, no laboratory data). Best-effort support.
