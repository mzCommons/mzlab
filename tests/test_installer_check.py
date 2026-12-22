"""The installer check (crates/mzlab-desktop/tests/installer_check.py) and its place in desktop.yml: what can be proved without installing anything."""
import os
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
TOOL = ROOT / "crates/mzlab-desktop/tests/installer_check.py"


def test_it_does_not_install_outside_ci(tmp_path):
    pkg = tmp_path / "x.deb"
    pkg.write_bytes(b"")
    env = {k: v for k, v in os.environ.items() if k != "GITHUB_ACTIONS"}
    r = subprocess.run([sys.executable, str(TOOL), "--installer", str(pkg)], capture_output=True, text=True, env=env)
    assert r.returncode == 2 and "--here" in r.stderr


def test_the_workflow_runs_it_but_never_in_a_publishing_call():
    steps = (ROOT / ".github/workflows/desktop.yml").read_text(encoding="utf-8").split("\n      - ")
    step = next(s for s in steps if "crates/mzlab-desktop/tests/installer_check.py --installer" in s)
    assert "if: ${{ !inputs.published }}" in step
    assert all(system in step for system in ("Linux)", "Windows)", "macOS)"))
