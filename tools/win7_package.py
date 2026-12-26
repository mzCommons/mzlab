#!/usr/bin/env python3
"""Portable mzLab for Windows 7 and 8.1: the local server (`mzlab-cli serve`), the release site and a launcher in one zip.

The app itself needs Windows 10 (Rust's normal target, WebView2). The page does not: Firefox 115 ESR and Supermium run it on Windows 7.
Usage: win7_package.py build            the .exe, from Linux (needs rust-src and gcc-mingw-w64-x86-64)
       win7_package.py check EXE        every imported function exists in Windows 7 (exit 1 if not)
       win7_package.py zip EXE SITE OUT the package"""
import os
import struct
import subprocess
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TARGET = "x86_64-win7-windows-gnu"
# One port for good: the browser keeps settings and opened files by address, port included.
PORT = 8757
# System libraries of Windows 7. An `api-ms-win-*` set or combase.dll is not among them: the program would not start.
DLLS = {"advapi32.dll", "bcrypt.dll", "crypt32.dll", "kernel32.dll", "msvcrt.dll", "ntdll.dll", "ole32.dll", "secur32.dll", "shell32.dll", "user32.dll", "userenv.dll", "ws2_32.dll"}
# Functions that Windows 8 or later added to those same libraries and that Rust programs import.
NEWER = {"CreateFile2", "GetCurrentThreadStackLimits", "GetOverlappedResultEx", "GetSystemTimePreciseAsFileTime", "GetTempPath2W", "PrefetchVirtualMemory",
         "ProcessPrng", "SetThreadDescription", "GetThreadDescription", "WaitOnAddress", "WakeByAddressAll", "WakeByAddressSingle"}

LAUNCHER = f"""@echo off
rem mzLab on Windows 7 and 8.1. The page is served to this PC only. Close the small "mzLab server" window to stop.
setlocal
set "HERE=%~dp0"
set "URL=http://127.0.0.1:{PORT}/"
start "mzLab server" /min "%HERE%mzlab-cli.exe" serve "%HERE%site" --port {PORT}
ping -n 3 127.0.0.1 >nul
if exist "%HERE%browser\\chrome.exe" (
  start "" "%HERE%browser\\chrome.exe" --user-data-dir="%HERE%data" --app=%URL%
  goto :eof
)
for %%B in ("%ProgramFiles%\\Supermium\\chrome.exe" "%LocalAppData%\\Supermium\\Application\\chrome.exe") do if exist %%B (
  start "" %%B --app=%URL%
  goto :eof
)
for %%B in ("%ProgramFiles%\\Mozilla Firefox\\firefox.exe" "%ProgramFiles(x86)%\\Mozilla Firefox\\firefox.exe") do if exist %%B (
  start "" %%B %URL%
  goto :eof
)
start "" %URL%
"""

README = """mzLab for Windows 7 and 8.1 (64-bit)

1. Install Firefox 115 ESR or Supermium. Internet Explorer cannot open mzLab.
2. Unzip this folder on the disk and double-click mzLab.cmd.
3. To stop, close the page and the small window "mzLab server".

Your files stay on this PC. No internet is needed.
"""


def imports(data: bytes) -> dict[str, list[str]]:
    """{library in lower case: names} from the import table of a 64-bit PE file."""
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    if data[pe:pe + 4] != b"PE\0\0" or struct.unpack_from("<H", data, pe + 24)[0] != 0x20B:
        raise ValueError("not a 64-bit Windows program")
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
    table = struct.unpack_from("<I", data, pe + 24 + 112 + 8)[0]
    entry = at(table) if table else None
    while entry is not None:
        names, _, _, library, first = struct.unpack_from("<IIIII", data, entry)
        if not library:
            break
        found, cell = out.setdefault(text(library).lower(), []), at(names or first)
        while value := struct.unpack_from("<Q", data, cell)[0]:
            found.append(f"#{value & 0xFFFF}" if value >> 63 else text((value & 0x7FFFFFFF) + 2))
            cell += 8
        entry += 20
    return out


def missing_in_win7(table: dict[str, list[str]]) -> list[str]:
    """The imports that would stop the program at start on Windows 7."""
    return sorted(f"{lib}: {name}" for lib, names in table.items() for name in names if lib not in DLLS or name in NEWER)


def build() -> int:
    env = dict(os.environ, RUSTC_BOOTSTRAP="1")   # the target has no prebuilt std: it is built here (-Zbuild-std)
    low = TARGET.replace("-", "_")
    env.setdefault(f"CC_{low}", "x86_64-w64-mingw32-gcc")   # cc would take the compiler of this machine
    env.setdefault(f"AR_{low}", "x86_64-w64-mingw32-ar")
    return subprocess.call(["cargo", "build", "-Zbuild-std=std,panic_abort", "--locked", "--profile", "cli", "--target", TARGET, "-p", "mzlab-cli"], cwd=ROOT, env=env)


def package(exe: Path, site: Path, out: Path) -> None:
    if not (site / "index.html").is_file():
        raise SystemExit(f"{site}: no index.html, not the release site")
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        z.write(exe, "mzLab/mzlab-cli.exe")
        z.writestr("mzLab/mzLab.cmd", LAUNCHER.replace("\n", "\r\n"))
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
