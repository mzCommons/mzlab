# Open mzLab

## In the browser

Open [mzcommons.github.io/mzlab](https://mzcommons.github.io/mzlab/) in a recent Chrome, Edge, Firefox or Safari, on a computer or a tablet. There is nothing to install. The first visit downloads about 18 MB in all, most of it in the background while you work; after that the page also works without internet.

You can install the site as an app: in Chrome or Edge use "Install" in the address bar, in Safari "Add to Dock" or "Add to Home Screen". On a phone, use a computer or a tablet for the Data, Drawing and Flow views.

Chromium-based browsers get the most testing. Firefox and Safari pass the essential automated tests.

## The desktop app

The desktop app shows the same page in a window, with a native engine that opens large files faster. It is optional: the site works on its own.

Download it from the [latest release](https://github.com/mzCommons/mzlab/releases/latest):

| System | File |
|---|---|
| Windows | `mzLab-<version>-Windows.exe` |
| Windows on ARM | `mzLab-<version>-Windows-ARM64.exe` |
| Mac (Apple silicon and Intel) | `mzLab-<version>-Mac.dmg` |
| Linux | `mzLab-<version>-Linux.AppImage` or `.deb` |

`SHA256SUMS` on the release page lists the checksum of every file.

Windows may show "Windows protected your PC" the first time: choose "More info", then "Run anyway", but only for a file downloaded from the official release page. On a Mac, if the app is blocked, choose "Open Anyway" in System Settings, Privacy & Security. If the Mac says the app is damaged, follow the [steps for the Mac](https://github.com/mzCommons/mzlab/blob/main/docs/users/download.md#open-the-app-on-a-mac-unsigned).

The app checks for updates when it starts and from "Check for updates" in Settings. An update of the page downloads only the files that changed and checks their SHA-256 hash. A new version of the app is downloaded in the background too: with no file open the app relaunches on it by itself, otherwise it is installed when you close the app. If a new version does not start, the previous one is put back.

## The command line

`mzlab-cli` is on the same release page, one file per system. See [mzlab-cli](../cli/index.md).

## The guided tour

The first time you open mzLab it offers a short tour on an example file. You can replay it from the "i" button (About mzLab) with "Replay tour". High-resolution files have a tour of their own.

To see a whole study on the example files, open "Try example files" and choose "Follow the story": it goes from the parent and its products in Full Scan to MS2, the MRM calibration line and high resolution. You can leave it at any step and go on later from the "i" button.
