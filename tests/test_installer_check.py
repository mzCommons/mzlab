"""The installer check (crates/mzlab-desktop/tests/installer_check.py) and its place in desktop.yml: what can be proved without installing anything."""
import os
import pathlib
import subprocess
import sys
import time

import pytest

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
    assert "timeout-minutes:" in step


@pytest.mark.parametrize("app_quits", [True, False])
def test_a_process_left_behind_does_not_hold_the_check(tmp_path, monkeypatch, app_quits):
    """The app starts a process that keeps its output open for 40 s: `launch` answers when the app ends, or at its limit."""
    monkeypatch.syspath_prepend(str(TOOL.parent))
    from e2e_smoke import launch
    app = tmp_path / "app.py"
    app.write_text("import subprocess, sys, time\nsubprocess.Popen([sys.executable, '-c', 'import time; time.sleep(40)'])\n"
                   f"print('from the app', file=sys.stderr, flush=True)\ntime.sleep({0 if app_quits else 40})\n", encoding="utf-8")
    start = time.monotonic()
    code, tail = launch(pathlib.Path(sys.executable), [app], dict(os.environ, MZLAB_SMOKE=str(tmp_path / "report.json")), 20 if app_quits else 3)
    assert (code, "from the app" in tail) == (0 if app_quits else None, True)
    assert time.monotonic() - start < 100          # the list of programs takes a while on Windows


def test_a_check_that_hangs_says_where_and_does_not_hold_the_job(tmp_path, monkeypatch, capfd):
    """A child that never ends: `watch` gives its lines, its stack and the programs, and answers at the limit."""
    monkeypatch.syspath_prepend(str(TOOL.parent))
    from installer_check import watch
    child = tmp_path / "child.py"
    child.write_text("import faulthandler, time\nfaulthandler.dump_traceback_later(1)\nprint('new version: starts')\n\ndef waits_here():\n    time.sleep(300)\n\nwaits_here()\n", encoding="utf-8")
    start = time.monotonic()
    assert watch([sys.executable, str(child)], 3) == 1
    assert time.monotonic() - start < 100          # the list of programs takes a while on Windows
    out = capfd.readouterr().out
    assert "new version: starts" in out and "in waits_here" in out and "not over after 3 s" in out and "child.py" in out.split("Programs since its start:")[1]


def test_the_exit_code_and_every_line_of_the_check_come_through(tmp_path, monkeypatch, capfd):
    monkeypatch.syspath_prepend(str(TOOL.parent))
    from installer_check import watch
    assert watch([sys.executable, "-c", "print('one'); print('two'); raise SystemExit(1)"], 30) == 1
    assert capfd.readouterr().out.splitlines() == ["one", "two"]
    assert watch([sys.executable, "-c", "pass"], 30) == 0
