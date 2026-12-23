"""The Microsoft Store package on a Windows runner: the .msix of tools/store_msix.py is signed with a certificate made here, installed for this user and
started as a user of the Store starts it, by its command alias.

    python crates/mzlab-desktop/tests/store_check.py --msix target/store/mzLab-X.Y.Z-x64.msix

Gates: `mzlab cli mcp --list-tools --json` answers; the window opens a file (report of src/smoke.rs); inside the package the update commands answer
`store` and `none`, because the Store alone brings new versions. Nothing is sent to the Store. The certificate is trusted by this machine only while the
check runs. Needs administrator rights and the Windows SDK: it refuses to run outside CI without --here. Exit 0 ok, 1 failed, 2 cannot run."""
import argparse
import json
import os
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tools"))
from e2e_smoke import write_lr  # noqa: E402
from store_msix import makeappx  # noqa: E402

NS = "{http://schemas.microsoft.com/appx/manifest/foundation/windows10}"
WANT = ["store", "none"]          # update_check, selfupdate_check (src/smoke.rs, `updates`)


def powershell(script: str) -> str:
    """The Windows PowerShell of the system: the Appx module of PowerShell 7 does not load on every runner."""
    env = {k: v for k, v in os.environ.items() if k.upper() != "PSMODULEPATH"}
    r = subprocess.run(["powershell", "-NoProfile", "-NonInteractive", "-Command", "$ErrorActionPreference='Stop'; $ProgressPreference='SilentlyContinue'; " + script],
                       capture_output=True, text=True, env=env)
    if r.returncode:
        raise RuntimeError(f"PowerShell: {(r.stderr or r.stdout).strip()[-1500:]}")
    return r.stdout.strip()


def check(alias: Path, tmp: Path, timeout: float) -> list[str]:
    fails = []
    r = subprocess.run([str(alias), "cli", "mcp", "--list-tools", "--json"], capture_output=True, text=True, encoding="utf-8", timeout=120)
    if r.returncode or '"tools"' not in r.stdout:
        fails.append(f"the command line of the package: exit code {r.returncode}, {r.stdout[:200]!r} {r.stderr[-500:]!r}")
    lr, report = tmp / "Full scan 1.mzML", tmp / "report.json"
    write_lr(lr)
    env = dict(os.environ, MZLAB_SMOKE=str(report), MZLAB_SMOKE_TIMEOUT=str(int(timeout)), MZLAB_SMOKE_FILES="1")
    try:
        subprocess.run([str(alias), str(lr)], env=env, capture_output=True, timeout=timeout + 60)
    except subprocess.TimeoutExpired:
        return fails + ["the program of the package did not quit"]
    if not report.exists():
        return fails + ["no report from the window of the package"]
    got = json.loads(report.read_text(encoding="utf-8"))
    print(json.dumps(got), file=sys.stderr)
    if not got.get("ok"):
        fails.append("the file did not open in the package")
    updates = [json.loads(u).get("status") for u in got["state"].get("updates", [])]
    if updates != WANT:
        fails.append(f"the update commands answer {updates}, not {WANT}")
    return fails


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--msix", required=True, type=Path)
    ap.add_argument("--timeout", type=float, default=180)
    ap.add_argument("--here", action="store_true", help="really install on this computer, outside CI")
    a = ap.parse_args()
    if sys.platform != "win32" or not a.msix.is_file():
        print(f"needs Windows and the package {a.msix}", file=sys.stderr)
        return 2
    if not (os.environ.get("GITHUB_ACTIONS") or a.here):
        print("this installs a package and trusts a certificate on this computer: add --here to do it outside CI", file=sys.stderr)
        return 2
    who = ET.parse(a.msix.parent / "layout" / "AppxManifest.xml").getroot().find(f"{NS}Identity")
    name, publisher = who.get("Name"), who.get("Publisher")
    # not the TEMP of the user: it is in AppData, where Windows keeps the files that a package writes in a folder of their own
    base = os.environ.get("RUNNER_TEMP") or str(a.msix.resolve().parent)
    thumb = ""
    with tempfile.TemporaryDirectory(prefix="mzlab-store-", dir=base, ignore_cleanup_errors=True) as t:
        tmp = Path(t).resolve()
        cer = tmp / "check.cer"
        try:
            thumb = powershell(f"(New-SelfSignedCertificate -Type Custom -KeyUsage DigitalSignature -Subject '{publisher}' -CertStoreLocation Cert:\\CurrentUser\\My "
                               "-TextExtension @('2.5.29.37={text}1.3.6.1.5.5.7.3.3','2.5.29.19={text}')).Thumbprint")
            powershell(f"Export-Certificate -Cert Cert:\\CurrentUser\\My\\{thumb} -FilePath '{cer}' | Out-Null; "
                       f"Import-Certificate -FilePath '{cer}' -CertStoreLocation Cert:\\LocalMachine\\TrustedPeople | Out-Null")
            subprocess.run([str(Path(makeappx()).with_name("signtool.exe")), "sign", "/fd", "SHA256", "/sha1", thumb, str(a.msix)], check=True)
            powershell(f"Add-AppxPackage -Path '{a.msix.resolve()}'")
            family = powershell(f"(Get-AppxPackage -Name '{name}').PackageFamilyName")
            fails = check(Path(os.environ["LOCALAPPDATA"]) / "Microsoft" / "WindowsApps" / family / "mzlab.exe", tmp, a.timeout)
        except (RuntimeError, OSError, subprocess.SubprocessError) as e:
            fails = [f"{type(e).__name__}: {e}"]
        finally:
            powershell(f"Get-AppxPackage -Name '{name}' | Remove-AppxPackage")
            if thumb:
                powershell(f"Remove-Item Cert:\\LocalMachine\\TrustedPeople\\{thumb}, Cert:\\CurrentUser\\My\\{thumb} -ErrorAction SilentlyContinue")
    for f in fails:
        print(f"FAIL: {f}", file=sys.stderr)
    print("Store package check: " + ("FAILED" if fails else "ok"))
    return 1 if fails else 0


if __name__ == "__main__":
    raise SystemExit(main())
