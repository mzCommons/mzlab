"""tools/ci_pytest_hang.py: a Node program that never ends is named in the log and ended, so its test fails; a short one is left alone."""
import importlib.util
import os
import shutil
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
NODE = shutil.which("node")
pytestmark = pytest.mark.skipif(not Path("/proc/self/stat").exists() or not NODE, reason="needs /proc and Node")
TESTS = '''
import subprocess

def test_short():
    subprocess.run(["node", "-e", "setTimeout(() => {}, 200)"], check=True, capture_output=True)

def test_stuck():
    subprocess.run(["node", "-e", "setInterval(() => {}, 1000)"], check=True, capture_output=True)
'''


@pytest.mark.parametrize("args", [[], ["-n", "2"]] if importlib.util.find_spec("xdist") else [[]])     # the CI has xdist
def test_a_node_program_that_never_ends_is_named_and_ended(tmp_path, args):
    (tmp_path / "test_sample.py").write_text(TESTS, encoding="utf-8")
    env = dict(os.environ, PYTHONPATH=str(ROOT / "tools"), MZLAB_NODE_LIMIT="3", PATH=f"{Path(NODE).parent}{os.pathsep}{os.environ['PATH']}")
    env.pop("PYTEST_ADDOPTS", None)
    r = subprocess.run([sys.executable, "-m", "pytest", "-q", "-p", "ci_pytest_hang", "-p", "no:cacheprovider", *args, "test_sample.py"], cwd=tmp_path, env=env,
                       capture_output=True, text=True, encoding="utf-8", timeout=120)
    log = r.stdout + r.stderr
    assert r.returncode == 1 and "1 failed, 1 passed" in log, log
    assert "Node still running after 3 s in test_sample.py::test_stuck" in r.stderr, log
    assert "command: node -e setInterval" in r.stderr and "thread " in r.stderr, log


def test_the_node_of_the_tests_compiles_nothing_with_maglev():
    """A background compile job can hold process.exit() for ever on Node 24 (tests/node_i18n.js)."""
    hot = "const f = (a, b) => { let s = 0; for (let j = 0; j < 50; j++) s += a * j ^ b; return s; }; for (let i = 0; i < 2e5; i++) f(i, 3); console.log('done')"
    r = subprocess.run(["node", "--trace-opt", "-e", hot], check=True, capture_output=True, encoding="utf-8")
    assert "done" in r.stdout and "MAGLEV" not in r.stdout
