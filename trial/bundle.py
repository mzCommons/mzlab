"""Trial only: the published 1.4.0 program in a new installer, without compiling. bundle.py: old.exe (the hooks of this branch) and fixed.exe (trial/fix)"""
import os, shutil, subprocess, sys
from pathlib import Path
root = Path(__file__).resolve().parents[1]; app = root / "crates/mzlab-desktop"
sys.path.insert(0, str(app / "tests"))
import installer_check as c  # noqa: E402
exe = c.install(Path("setup.exe").resolve())
for d in ("release",):
    (root / "target" / d).mkdir(parents=True, exist_ok=True); shutil.copy(exe, root / "target" / d / "mzlab.exe")
c.uninstall(exe); c.forget_folder()
for name in ("old", "fixed"):
    if name == "fixed":
        for f in (root / "trial/fix").iterdir():
            shutil.copy(f, app / "windows" / f.name)
        if os.environ.get("KIND"):
            shutil.copy(root / f"trial/fix-{os.environ['KIND']}/close-app.nsh", app / "windows/close-app.nsh")
    shutil.rmtree(root / "target/release/bundle", ignore_errors=True)
    subprocess.run("npx --yes @tauri-apps/cli@2.13.1 bundle --bundles nsis --features app --no-sign", shell=True, check=True, cwd=app, env=dict(os.environ, NSIS_PATH="none", CI="true"))
    got, = (root / "target/release/bundle/nsis").glob("*-setup.exe")
    shutil.copy(got, root / f"{name}.exe"); print(name, got.name, got.stat().st_size, flush=True)
