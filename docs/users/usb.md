# Running mzLab from a USB stick

Portable mode keeps the settings, the recent files list and the cache on the stick. Nothing is left on the PC. It needs a release newer than 1.2.0, no internet and no administrator rights.

## How it works
Put an empty file named `portable` next to the program. Start the program. mzLab makes a folder `data` next to it and uses it for everything it saves. Your data files stay where they are.

Format the stick as exFAT. All three systems read and write it, and it holds files larger than 4 GB, which FAT32 does not. Close mzLab and eject the stick before you pull it out.

You can also set `MZLAB_PORTABLE=1` for one run. `MZLAB_PORTABLE=0` turns portable mode off, even with the file present.

The portable app updates itself like the installed one: the new program takes the place of the old one on the stick and the `data` folder stays. Keep the stick plugged in until the app has opened again. A stick locked against writing cannot be updated: the app says so and gives the link to the download.

If the stick is read-only, mzLab uses the normal folders of the PC.

## Linux
1. Copy the `.AppImage` from the [Releases](https://github.com/mzCommons/mzlab/releases) page to the stick.
2. Make an empty file `portable` in the same folder.
3. Run the AppImage. If Linux says "permission denied", the stick does not allow programs to start: this happens with FAT32, and on some computers with every stick. Use exFAT, or copy the AppImage and the file `portable` to a folder of the computer. It needs a recent system (glibc 2.35, WebKitGTK 4.1); see the [requirements](../agenti/requirements.md).

## macOS
1. Copy `mzLab.app` to the stick.
2. Make an empty file `portable` in the same folder as the `.app`, not inside it. The app finds it also when macOS opens a freshly downloaded app from a hidden folder.
3. Open the app. If the Mac blocks it, follow the [steps for the Mac](download.md#open-the-app-on-a-mac-unsigned).

## Windows
1. Download `mzLab-<version>-Windows-portable.zip` from the [Releases](https://github.com/mzCommons/mzlab/releases) page and unzip it on the stick.
2. Open the folder `mzLab` and start `mzlab.exe`. The file `portable` is already inside.
3. The PC needs Microsoft Edge WebView2. Windows 11 and most Windows 10 PCs have it.

If the PC has no WebView2 and you cannot install it, put a copy on the stick (about 600 MB):
1. On a PC with internet open the [WebView2 page](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) of Microsoft. Under **Fixed Version** choose the newest version and `x64`, then download the `.cab` file.
2. Make a folder `webview2` next to `mzlab.exe`.
3. Open a Command Prompt in the folder of the `.cab` file and run `expand FILE.cab -F:* E:\mzLab\webview2` with your own file name and path. Do not unpack it with the File Explorer: some folders would be lost.

mzLab finds the copy at the next start. This copy does not update itself: replace it now and then with a newer one. It does not work from a network folder.

## Older PCs
Windows 7, Windows 8.1 and old Linux systems cannot run the app.
- **Windows 7 and 8.1**: use the [site](https://mzcommons.github.io/mzlab/) in Firefox 115 ESR, the last Firefox for these systems. Chrome and Edge stop at version 109 there: some colours are missing. For a PC with no internet use the [trial package](#windows-7-with-no-internet-trial). The steps for the stick below do not work on Windows 7.
- **Old Linux**: use the site, or the command line program, which has no dependencies.

To run the site from the stick with no internet:
1. Unzip the `*-sito.zip` of the release and copy the command line program to the stick.
2. Run `mzlab-cli serve SITE_FOLDER --open`. The command needs a release newer than 1.2.0. It prints an address that starts with `http://127.0.0.1:`.
3. Use mzLab in the browser at that address. Press Ctrl+C in the window to stop.

The server answers only to this PC and writes nothing. The browser must be recent (Chrome or Edge 111, Firefox 111, Safari 16.4).

### Windows 7 with no internet (trial)
This package is not tried yet on a real Windows 7 PC. We tested it only in a program that imitates Windows 7. It needs a release newer than 1.4.1.
1. Download `mzLab-<version>-Windows7-trial.zip` from the [Releases](https://github.com/mzCommons/mzlab/releases) page and unzip it.
2. Download [Firefox 115 ESR](https://download.mozilla.org/?product=firefox-esr115-latest-ssl&os=win&lang=en-US) and put the file in the folder `mzLab`. It is only unpacked there, not installed.
3. Copy the folder to the Windows 7 PC and start `mzLab.cmd`. The first start takes about a minute. If Firefox asks to save data, choose **Allow**. Close Firefox to stop.
4. To remove mzLab start `remove.cmd`, then delete the folder.

You do not need administrator rights. Please [tell us how it goes](https://github.com/mzCommons/mzlab/issues/8711) and add the file `report.txt` from the folder.

Not tested on a real stick yet. If something is written outside the stick, please [report it](https://github.com/mzCommons/mzlab/issues/new/choose).
