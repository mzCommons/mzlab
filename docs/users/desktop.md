# Installing the desktop app

The desktop app shows the same page as the site in a window, with a native calculation engine that opens large files faster. The site works without it. Files stay on your computer, as on the site. The window opens filling the screen it was last on.

## Where to get it
From the [Releases](https://github.com/mzCommons/mzlab/releases) page of the repository: macOS (`.dmg`, Apple Silicon and Intel), Windows (`.exe`) and Linux (AppImage and `.deb`). The newest build of the code, not a numbered release, is on the `app-prebuilt` page ([how to open it](download.md#check-the-download-optional)).

## Installing
- **Windows**: open the `.exe` and follow the steps. If "Windows protected your PC" (SmartScreen) appears, choose **More info → Run anyway**, only if the file comes from the Releases page of the official repository.
- **macOS**: open the `.dmg` and drag mzlab into Applications. If the Mac blocks the first start or says the app is damaged, follow the [steps for the Mac](download.md#open-the-app-on-a-mac-unsigned).
- The app asks if a double click on a data file should open mzLab. To change it later, open the settings (gear icon) and select **Choose…** beside **"Open data files with mzLab"**. The window lists the file types by maker and says which program opens them now. Turn a maker on with its switch, or all with **"Open all with mzLab"**; turning it off gives the types back. Where Windows or macOS asks you to confirm, mzLab says how. Folders such as `.d` or Waters `.raw` cannot open with a double click: drag them into mzLab.
- Check that the file matches the `SHA256SUMS` of the release, if present.

## Updating
The app looks for updates when it starts and always goes straight to the latest version. In the settings (gear icon), **"Check for updates"** looks at once.
- New pages download in the background and are shown from the next start. The app takes only the files that changed, compressed, from the official site `https://mzcommons.github.io/mzlab/`, and checks their SHA-256 hash.
- A new version of the app also downloads in the background. One restart brings the new version and the new pages.
  - **No file open**: the app says so for ten seconds and relaunches by itself on the new version. **"Keep working"** stops it until the next start.
  - **A file open, a drawing or a running job**: the app never restarts by itself. A small "New version available" label shows at the bottom right. The new version is installed when you close the app, or at once with **"Install and relaunch"** in the box the label opens.
  - If the new version does not start, the previous one comes back by itself. Settings, the list of recent files and "Reopen last session" stay as they were.
  - The computer asks for your password when mzLab was installed from the `.deb` or is in a folder of the administrator. A Mac app opened inside its disk image installs the new version in the Applications folder: from then on open that one.
  - On battery saving (Light mode) nothing is downloaded until you click.
  - If the notice has only a download link (a program built by yourself, a disk locked against writing), it says why: install the new version from the Releases page by hand.
  - During lessons the [version freeze](teachers.md#version-freeze-during-lessons) applies.

## Problems
If the app does not start, try the site in a browser and report the problem with an [issue](https://github.com/mzCommons/mzlab/issues/new/choose) (operating system and version, no laboratory data).
