"""A hung e2e says where it waits before it is killed: the line of the test (tests_e2e/lib_stuck.py), also inside the greenlet of the synchronous Playwright."""
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import verifica


@pytest.mark.skipif(not sys.platform.startswith("linux"), reason="the state of the processes is read from /proc")
def test_a_hung_test_names_its_line(tmp_path):
    d = tmp_path / "tests_e2e"
    d.mkdir()
    (d / "e2e_x.py").write_text(
        f"import sys, time; sys.path.insert(0, {str(ROOT / 'tests_e2e')!r}); import lib_stuck\n"
        "def inner():\n    yield 1      # waits here\n"
        "class greenlet: pass      # as the one of Playwright: a frame of its own, not on the stack of the main thread\n"
        "it = inner(); next(it); g = greenlet(); g.gr_frame = it.gi_frame\nprint('ready', flush=True)\ntime.sleep(60)\n", encoding="utf-8")
    rc, out, _ = verifica.sh([sys.executable, str(d / "e2e_x.py")], tmp_path / "x.log", 4)
    assert rc == 124 and "ready" in out and "TIMEOUT after 4 s" in out
    assert "STUCK AT" in out and "e2e_x.py:3 yield 1" in out and "e2e_x.py:7 time.sleep(60)" in out, out
