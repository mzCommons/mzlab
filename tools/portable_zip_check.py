"""Check of the Windows portable zip on the runner (PORTABLE-REST, #5852): unzip it into a fresh folder, start the REAL program from there
with the same start check as the installer (e2e_smoke.py) and report what the run left beside the program.

    python3 tools/portable_zip_check.py ZIP [--timeout 180]

Gates: the zip holds `mzLab/mzlab.exe` and the `portable` marker, and the program started from the unzipped folder passes the start check.
Reported only, never a gate: whether the runner has a system WebView2 (a hosted runner has one, so the "PC without WebView2" case is NOT proved here)
and the files the run wrote in `data/`. Exit 0 ok, 1 failed, 2 missing zip."""
import argparse
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SMOKE = ROOT / "crates" / "mzlab-desktop" / "tests" / "e2e_smoke.py"
NEEDED = ("mzLab/mzlab.exe", "mzLab/portable")
WEBVIEW2_KEYS = (
    r"HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
    r"HKLM\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
)


def missing(names) -> list:
    """Entries the zip must hold and does not."""
    return [n for n in NEEDED if n not in set(names)]


def system_webview2() -> str:
    """'yes', 'no' or 'unknown' (not Windows): is a system WebView2 runtime registered. Information only."""
    if sys.platform != "win32":
        return "unknown"
    for key in WEBVIEW2_KEYS:
        r = subprocess.run(["reg", "query", key, "/v", "pv"], capture_output=True, text=True)
        if r.returncode == 0:
            return "yes"
    return "no"


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("zip")
    ap.add_argument("--timeout", type=int, default=180)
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
        # the program's WebView2 helper processes can still hold files of data/webview when the folder is removed (WinError 32 on 20 Dec):
        # the check is already decided by then, so a folder that cannot be deleted is left in the runner's temp, never a failure
        with tempfile.TemporaryDirectory(prefix="mzlab-portable-", ignore_cleanup_errors=True) as tmp:
            zf.extractall(tmp)
            home = Path(tmp) / "mzLab"
            print(f"system WebView2 on this runner: {system_webview2()}")
            r = subprocess.run([sys.executable, str(SMOKE), "--app", str(home / "mzlab.exe"), "--timeout", str(a.timeout)])
            data = home / "data"
            print("data/ after the run:", sorted(str(p.relative_to(data)) for p in data.rglob("*"))[:40] if data.is_dir() else "absent")
            return 0 if r.returncode == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
