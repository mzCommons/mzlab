#!/usr/bin/env python3
"""Portable mzLab for Windows 7 and 8.1: the local server (`mzlab-cli serve`), the release site and a launcher in one zip.

The app itself needs Windows 10 (Rust's normal target, WebView2). The page does not: Firefox 115 ESR and Supermium run it on Windows 7.
Usage: win7_package.py build            the .exe, from Linux (needs rust-src and gcc-mingw-w64-i686)
       win7_package.py check EXE        every imported function exists in Windows 7 (exit 1 if not)
       win7_package.py zip EXE SITE OUT the package"""
import os
import struct
import subprocess
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
# 32-bit: one program for both kinds of Windows 7, so nobody has to know which one the PC has.
TARGET = "i686-win7-windows-gnu"
# One port for good: the browser keeps settings and opened files by address, port included.
PORT = 8757
# The folder that every Firefox writes in ProgramData.
SHARED = "Mozilla-1de4eec8-1241-4177-a864-e594e8d1fb38"
# Mozilla's own link to the newest 115 ESR, 32 bit.
FIREFOX = "https://download.mozilla.org/?product=firefox-esr115-latest-ssl&os=win&lang=en-US"
# System libraries of Windows 7. An `api-ms-win-*` set or combase.dll is not among them: the program would not start.
DLLS = {"advapi32.dll", "bcrypt.dll", "crypt32.dll", "kernel32.dll", "msvcrt.dll", "ntdll.dll", "ole32.dll", "secur32.dll", "shell32.dll", "user32.dll", "userenv.dll", "ws2_32.dll"}
# Functions that Windows 8 or later added to those same libraries and that Rust programs import.
NEWER = {"CreateFile2", "GetCurrentThreadStackLimits", "GetOverlappedResultEx", "GetSystemTimePreciseAsFileTime", "GetTempPath2W", "PrefetchVirtualMemory",
         "ProcessPrng", "SetThreadDescription", "GetThreadDescription", "WaitOnAddress", "WakeByAddressAll", "WakeByAddressSingle"}

LAUNCHER = f"""@echo off
rem mzLab on Windows 7 and 8.1. The page is served to this PC only. remove.cmd deletes what Firefox leaves outside this folder.
setlocal
cd /d "%~dp0"
set "HERE=%~dp0"
set "URL=http://127.0.0.1:{PORT}/"
set "LOG=%HERE%report.txt"
echo mzLab for Windows 7, %DATE% %TIME% > "%LOG%"
ver >> "%LOG%"
echo processor %PROCESSOR_ARCHITECTURE% %PROCESSOR_ARCHITEW6432% >> "%LOG%"
"%HERE%mzlab-cli.exe" --version >> "%LOG%" 2>&1
if errorlevel 1 (
  echo mzlab-cli did not start >> "%LOG%"
  echo mzLab did not start. Keep the file report.txt.
  pause
  exit /b 1
)
set "FOX=%HERE%browser\\core\\firefox.exe"
if exist "%FOX%" goto ready
rem Mozilla's own option: it unpacks the browser, installs nothing and asks for no administrator. It fails on a quoted folder, hence a relative one.
for /f "delims=" %%F in ('dir /b "Firefox Setup*.exe" 2^>nul') do (
  echo Preparing Firefox, about one minute...
  start "" /wait "%%F" /ExtractDir=browser
)
if exist "%FOX%" goto ready
echo no browser: "Firefox Setup" is missing or was not unpacked >> "%LOG%"
echo Put the file "Firefox Setup ... esr.exe" in this folder, then start mzLab again.
pause
exit /b 1
:ready
echo browser ready >> "%LOG%"
rem Noted once, for remove.cmd: which places of Firefox were not there before.
if not exist "%HERE%data" (
  mkdir "%HERE%data"
  if not exist "%AppData%\\Mozilla" echo x > "%HERE%new-settings"
  if not exist "%ProgramData%\\{SHARED}" echo x > "%HERE%new-shared"
  reg query HKCU\\Software\\Mozilla >nul 2>&1 || echo x > "%HERE%new-registry"
)
copy /y "%HERE%firefox-settings.js" "%HERE%data\\user.js" >nul
start "mzLab server" /min "%HERE%mzlab-cli.exe" serve "%HERE%site" --port {PORT}
ping -n 6 127.0.0.1 >nul
start "" /wait "%FOX%" -no-remote -profile "%HERE%data" %URL%
rem Firefox can hand over to a second process: it is closed only when the lock of its profile can be deleted.
:open
ping -n 3 127.0.0.1 >nul
del "%HERE%data\\parent.lock" >nul 2>&1
if exist "%HERE%data\\parent.lock" goto open
echo browser closed >> "%LOG%"
taskkill /f /im mzlab-cli.exe >nul 2>&1
"""

# Deletes only what the first start noted as new: a Firefox already on the PC keeps its settings.
REMOVER = f"""@echo off
setlocal
cd /d "%~dp0"
if exist data\\parent.lock del data\\parent.lock >nul 2>&1
if exist data\\parent.lock (
  echo Close Firefox first, then start this again.
  pause
  exit /b 1
)
if exist new-settings rmdir /s /q "%AppData%\\Mozilla"
if exist new-shared rmdir /s /q "%ProgramData%\\{SHARED}"
if exist new-registry reg delete HKCU\\Software\\Mozilla /f >nul
del new-settings new-shared new-registry >nul 2>&1
echo Done. Now delete this folder.
pause
"""

# Settings of the private Firefox profile: no first-run pages, no reports to Mozilla, no updates, no question about the default browser.
SETTINGS = """user_pref("browser.aboutwelcome.enabled", false);
user_pref("browser.shell.checkDefaultBrowser", false);
user_pref("browser.startup.homepage_override.mstone", "ignore");
user_pref("startup.homepage_welcome_url", "");
user_pref("datareporting.policy.dataSubmissionEnabled", false);
user_pref("datareporting.healthreport.uploadEnabled", false);
user_pref("toolkit.telemetry.enabled", false);
user_pref("app.normandy.enabled", false);
user_pref("app.update.auto", false);
user_pref("app.update.service.enabled", false);
user_pref("network.captive-portal-service.enabled", false);
user_pref("network.connectivity-service.enabled", false);
user_pref("browser.sessionstore.resume_from_crash", false);
"""

README = f"""mzLab for Windows 7 and 8.1, 32 or 64 bit

TRIAL VERSION: not tried yet on a real Windows 7 PC. Tell us how it goes and add the file report.txt:
https://github.com/mzCommons/mzlab/issues/8711

1. Copy this folder to the disk.
2. On a PC with internet download Firefox 115 ESR and put the file in this folder. It is only unpacked here, not installed.
   {FIREFOX}
3. Double-click mzLab.cmd. If Firefox asks to save data, choose Allow. Close Firefox to stop.

No internet and no administrator rights. To remove mzLab start remove.cmd, then delete the folder.
"""


def imports(data: bytes) -> dict[str, list[str]]:
    """{library in lower case: names} from the import table of a PE file, 32 or 64 bit."""
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    wide = struct.unpack_from("<H", data, pe + 24)[0] == 0x20B
    if data[pe:pe + 4] != b"PE\0\0" or not wide and struct.unpack_from("<H", data, pe + 24)[0] != 0x10B:
        raise ValueError("not a Windows program")
    count, opt = struct.unpack_from("<H", data, pe + 6)[0], struct.unpack_from("<H", data, pe + 20)[0]
    sections = [struct.unpack_from("<IIII", data, pe + 24 + opt + 40 * i + 8) for i in range(count)]

    def at(rva: int) -> int:
        for size, start, raw, offset in sections:
            if start <= rva < start + max(size, raw):
                return rva - start + offset
        raise ValueError(f"address {rva:#x} is in no section")

    def text(rva: int) -> str:
        o = at(rva)
        return data[o:data.index(b"\0", o)].decode("ascii")

    out: dict[str, list[str]] = {}
    table = struct.unpack_from("<I", data, pe + 24 + (112 if wide else 96) + 8)[0]
    entry = at(table) if table else None
    while entry is not None:
        names, _, _, library, first = struct.unpack_from("<IIIII", data, entry)
        if not library:
            break
        found, cell = out.setdefault(text(library).lower(), []), at(names or first)
        form, step, by_number = ("<Q", 8, 63) if wide else ("<I", 4, 31)
        while value := struct.unpack_from(form, data, cell)[0]:
            found.append(f"#{value & 0xFFFF}" if value >> by_number else text((value & 0x7FFFFFFF) + 2))
            cell += step
        entry += 20
    return out


def missing_in_win7(table: dict[str, list[str]]) -> list[str]:
    """The imports that would stop the program at start on Windows 7."""
    return sorted(f"{lib}: {name}" for lib, names in table.items() for name in names if lib not in DLLS or name in NEWER)


def build() -> int:
    env = dict(os.environ, RUSTC_BOOTSTRAP="1")   # the target has no prebuilt std: it is built here (-Zbuild-std)
    low = TARGET.replace("-", "_")
    env.setdefault(f"CC_{low}", "i686-w64-mingw32-gcc")   # cc would take the compiler of this machine
    env.setdefault(f"AR_{low}", "i686-w64-mingw32-ar")
    return subprocess.call(["cargo", "build", "-Zbuild-std=std,panic_abort", "--locked", "--profile", "cli", "--target", TARGET, "-p", "mzlab-cli"], cwd=ROOT, env=env)


def package(exe: Path, site: Path, out: Path) -> None:
    if not (site / "index.html").is_file():
        raise SystemExit(f"{site}: no index.html, not the release site")
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        z.write(exe, "mzLab/mzlab-cli.exe")
        z.writestr("mzLab/mzLab.cmd", LAUNCHER.replace("\n", "\r\n"))
        z.writestr("mzLab/remove.cmd", REMOVER.replace("\n", "\r\n"))
        z.writestr("mzLab/firefox-settings.js", SETTINGS)
        z.writestr("mzLab/README.txt", README.replace("\n", "\r\n"))
        for f in sorted(p for p in site.rglob("*") if p.is_file()):
            z.write(f, f"mzLab/site/{f.relative_to(site).as_posix()}")


def main(args: list[str]) -> int:
    if args == ["build"]:
        return build()
    if len(args) in (2, 4) and args[0] == {2: "check", 4: "zip"}[len(args)]:
        exe = Path(args[1])
        if bad := missing_in_win7(imports(exe.read_bytes())):
            print("not in Windows 7:", *bad, sep="\n  ", file=sys.stderr)
            return 1
        if args[0] == "zip":
            package(exe, Path(args[2]), Path(args[3]))
        return 0
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
