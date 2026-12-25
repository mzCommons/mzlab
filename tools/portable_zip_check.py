"""Check of the Windows portable zip on the runner (PORTABLE-REST, #5852): unzip it into a fresh folder, start the REAL program from there
with the same start check as the installer (e2e_smoke.py) and report what the run left beside the program.

    python3 tools/portable_zip_check.py ZIP [--timeout 180] [--own-webview]

--own-webview puts a fixed WebView2 runtime in `mzLab/webview2/` first (two pinned NuGet packages, SHA-256 checked, used only here and never shipped) and
gates that the window was drawn by it: the profile in `data/webview` names the version of the web view that made it.

Gates: the zip holds `mzLab/mzlab.exe` and the `portable` marker, the program takes the libraries it imports from System32 only, and the program started from the unzipped folder passes the start check.
Reported only, never a gate: whether the runner has a system WebView2 (a hosted runner has one, so the "PC without WebView2" case is NOT proved here)
and the files the run wrote in `data/`. Exit 0 ok, 1 failed, 2 missing zip."""
import argparse
import hashlib
import struct
import subprocess
import sys
import tempfile
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SMOKE = ROOT / "crates" / "mzlab-desktop" / "tests" / "e2e_smoke.py"
NEEDED = ("mzLab/mzlab.exe", "mzLab/portable")
# older than the runtime of the runners on purpose: a version that comes back from the profile says which of the two ran
OWN_VERSION = "157.0.4341.60"
OWN_PACKAGES = {
    "webview2.runtime.x64": "48290f6c72dc991cc7170b8b033ae10d1ba589f915d4c084de2fc3bc29b7050d",
    "webview2.runtime.x64.core": "9917a8ab9f3c45720f00f3706751e0e72fd47e8921e31a1234ed26b8a51f95d2",
}
IN_PACKAGE = "contentFiles/any/any/WebView2/"
WEBVIEW2_KEYS = (
    r"HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
    r"HKLM\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
)


def missing(names) -> list:
    """Entries the zip must hold and does not."""
    return [n for n in NEEDED if n not in set(names)]


def load_flags(exe: bytes) -> int:
    """DependentLoadFlags of a 64-bit Windows program (load configuration directory of its header); 0 when it sets none."""
    pe = struct.unpack_from("<I", exe, 0x3C)[0]
    count, optional = struct.unpack_from("<H", exe, pe + 6)[0], struct.unpack_from("<H", exe, pe + 20)[0]
    rva = struct.unpack_from("<I", exe, pe + 24 + 112 + 10 * 8)[0]
    for i in range(count if rva else 0):
        size, at, raw_size, raw = struct.unpack_from("<4I", exe, pe + 24 + optional + i * 40 + 8)
        if at <= rva < at + max(size, raw_size):
            return struct.unpack_from("<H", exe, raw + rva - at + 78)[0]
    return 0


def system_webview2() -> str:
    """'yes', 'no' or 'unknown' (not Windows): is a system WebView2 runtime registered. Information only."""
    if sys.platform != "win32":
        return "unknown"
    for key in WEBVIEW2_KEYS:
        r = subprocess.run(["reg", "query", key, "/v", "pv"], capture_output=True, text=True)
        if r.returncode == 0:
            return "yes"
    return "no"


def unpack(package: Path, sha: str, dest: Path) -> int:
    """Checks the package and writes its runtime files under `dest`: how many."""
    with open(package, "rb") as f:
        got = hashlib.file_digest(f, "sha256").hexdigest()
    if got != sha:
        raise SystemExit(f"{package.name}: SHA-256 {got}, expected {sha}")
    n = 0
    with zipfile.ZipFile(package) as z:
        for i in z.infolist():
            if i.filename.startswith(IN_PACKAGE) and not i.is_dir():
                to = dest / i.filename[len(IN_PACKAGE):]
                to.parent.mkdir(parents=True, exist_ok=True)
                to.write_bytes(z.read(i))
                n += 1
    return n


def add_webview(home: Path, tmp: Path) -> None:
    for name, sha in OWN_PACKAGES.items():
        p = tmp / f"{name}.nupkg"
        urllib.request.urlretrieve(f"https://api.nuget.org/v3-flatcontainer/{name}/{OWN_VERSION}/{name}.{OWN_VERSION}.nupkg", p)
        print(f"{name} {OWN_VERSION}: {unpack(p, sha, home / 'webview2' / OWN_VERSION)} files")
        p.unlink()


def used_version(data: Path) -> str:
    """The version of the web view that made the profile in `data/webview`, or ''."""
    f = data / "webview" / "EBWebView" / "Last Version"
    return f.read_text(encoding="utf-8").strip() if f.is_file() else ""


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("zip")
    ap.add_argument("--timeout", type=int, default=180)
    ap.add_argument("--own-webview", action="store_true")
    a = ap.parse_args()
    z = Path(a.zip)
    if not z.is_file():
        print(f"missing zip: {z}", file=sys.stderr)
        return 2
    with zipfile.ZipFile(z) as zf:
        lost = missing(zf.namelist())
        if lost:
            print(f"zip lacks {lost}", file=sys.stderr)
            return 1
        if load_flags(zf.read(NEEDED[0])) != 0x800:
            print("the program takes its libraries from its own folder too (build.rs: DEPENDENTLOADFLAG)", file=sys.stderr)
            return 1
        # the program's WebView2 helper processes can still hold files of data/webview when the folder is removed (WinError 32 on 20 Dec):
        # the check is already decided by then, so a folder that cannot be deleted is left in the runner's temp, never a failure
        with tempfile.TemporaryDirectory(prefix="mzlab-portable-", ignore_cleanup_errors=True) as tmp:
            zf.extractall(tmp)
            home = Path(tmp) / "mzLab"
            print(f"system WebView2 on this runner: {system_webview2()}")
            if a.own_webview:
                add_webview(home, Path(tmp))
            r = subprocess.run([sys.executable, str(SMOKE), "--app", str(home / "mzlab.exe"), "--timeout", str(a.timeout)])
            data = home / "data"
            print("data/ after the run:", sorted(str(p.relative_to(data)) for p in data.rglob("*"))[:40] if data.is_dir() else "absent")
            print(f"web view of the window: {used_version(data) or 'unknown'}")
            if a.own_webview and used_version(data) != OWN_VERSION:
                print(f"the window did not use the web view beside the program ({OWN_VERSION})", file=sys.stderr)
                return 1
            return 0 if r.returncode == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
