"""The Microsoft Store package on a Windows runner: the .msix of tools/store_msix.py is signed with a certificate made here, installed for this user and
started as a user of the Store starts it, by its command alias.

    python crates/mzlab-desktop/tests/store_check.py --msix target/store/mzLab-X.Y.Z-x64.msix [--kit report.xml]

Gates: `mzlab cli mcp --list-tools --json` answers; the window opens a file (report of src/smoke.rs); inside the package the update commands answer
`store` and `none`, because the Store alone brings new versions. With --kit the Windows App Certification Kit of Microsoft tests the package too: a required
test that fails is a failure here. Nothing is sent to the Store, and the .msix given is not changed (a copy is signed). The certificate is trusted by this machine
only while the check runs. Needs administrator rights and the Windows SDK: it refuses to run outside CI without --here. Exit 0 ok, 1 failed, 2 cannot run."""
import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tools"))
from e2e_smoke import write_lr  # noqa: E402
from store_msix import sdk_tool  # noqa: E402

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


def kit_results(report: str) -> list[tuple[str, str, bool, list[str]]]:
    """The tests of a report of the certification kit: name, result in capitals, optional or not, messages."""
    out = []
    for test in ET.fromstring(report).iter("TEST"):
        said = [m.get("TEXT", "").strip() for m in test.iter("MESSAGE")]
        out.append((test.get("NAME", "?"), (test.findtext("RESULT") or "").strip().upper(), test.get("OPTIONAL", "").upper() == "TRUE", said))
    return out


def certification_kit(msix: Path, report: Path) -> list[str]:
    """Runs appcert.exe, which installs the package by itself, and prints every test. Its own exit code does not tell a failed test from a passed one."""
    kit = Path(os.environ.get("ProgramFiles(x86)", r"C:\Program Files (x86)")) / "Windows Kits" / "10" / "App Certification Kit" / "appcert.exe"
    if not kit.is_file():
        return [f"the certification kit is not on this machine: {kit}"]
    report.parent.mkdir(parents=True, exist_ok=True)
    report.unlink(missing_ok=True)
    subprocess.run([str(kit), "reset"], capture_output=True, timeout=120)
    r = subprocess.run([str(kit), "test", "-appxpackagepath", str(msix), "-reportoutputpath", str(report.resolve())], capture_output=True, text=True, errors="replace", timeout=1500)
    if not report.is_file():
        return [f"no report from the certification kit: exit code {r.returncode}, {(r.stdout + r.stderr).strip()[-1500:]!r}"]
    tests, fails = kit_results(report.read_text(encoding="utf-8-sig")), []
    for name, result, optional, said in tests:
        print(f"kit: {result or 'NO RESULT'}{' (optional)' if optional else ''}: {name}" + "".join(f"\n     {m}" for m in said))
        if result == "FAIL" and not optional:
            fails.append(f"certification kit, {name}: {'; '.join(said)[:600]}")
    return fails if tests else ["the report of the certification kit has no test"]


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--msix", required=True, type=Path)
    ap.add_argument("--timeout", type=float, default=180)
    ap.add_argument("--kit", type=Path, metavar="REPORT.xml", help="run the Windows App Certification Kit too and keep its report here (some minutes)")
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
        cer, msix = tmp / "check.cer", tmp / a.msix.name
        shutil.copyfile(a.msix, msix)
        try:
            thumb = powershell(f"(New-SelfSignedCertificate -Type Custom -KeyUsage DigitalSignature -Subject '{publisher}' -CertStoreLocation Cert:\\CurrentUser\\My "
                               "-TextExtension @('2.5.29.37={text}1.3.6.1.5.5.7.3.3','2.5.29.19={text}')).Thumbprint")
            powershell(f"Export-Certificate -Cert Cert:\\CurrentUser\\My\\{thumb} -FilePath '{cer}' | Out-Null; "
                       f"Import-Certificate -FilePath '{cer}' -CertStoreLocation Cert:\\LocalMachine\\TrustedPeople | Out-Null")
            subprocess.run([sdk_tool("signtool"), "sign", "/fd", "SHA256", "/sha1", thumb, str(msix)], check=True)
            powershell(f"Add-AppxPackage -Path '{msix}'")
            family = powershell(f"(Get-AppxPackage -Name '{name}').PackageFamilyName")
            fails = check(Path(os.environ["LOCALAPPDATA"]) / "Microsoft" / "WindowsApps" / family / "mzlab.exe", tmp, a.timeout)
            if a.kit:
                powershell(f"Get-AppxPackage -Name '{name}' | Remove-AppxPackage")
                fails += certification_kit(msix, a.kit)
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
