"""A test that hangs is named in the log before the job reaches its time limit (30 minutes): `faulthandler_timeout` of pyproject.toml prints the stack."""
import importlib.util
import subprocess
import sys


def test_the_limit_is_below_the_one_of_the_job(pytestconfig):
    assert 0 < float(pytestconfig.getini("faulthandler_timeout")) <= 900


def test_a_worker_names_the_test_that_hangs(tmp_path):
    worker = ["-n", "1"] if importlib.util.find_spec("xdist") else []       # the CI has it
    (tmp_path / "test_x.py").write_text("import time\ndef test_stuck(): time.sleep(3)\n", encoding="utf-8")
    r = subprocess.run([sys.executable, "-m", "pytest", "-q", *worker, "-p", "no:cacheprovider", "-o", "faulthandler_timeout=1", "test_x.py"],
                       cwd=tmp_path, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=120)
    assert r.returncode == 0 and "in test_stuck" in r.stdout + r.stderr
