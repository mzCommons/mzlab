"""quota-lotto.js asks the browser to keep more only for a batch that may not fit, and never waits for ever (HUGE-OTHER-BROWSERS)."""
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent


@pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")
def test_a_large_batch_asks_the_browser_for_more_room():
    r = subprocess.run(["node", str(ROOT / "tests" / "quota_persist_node.mjs")], capture_output=True, text=True, check=False, cwd=ROOT)
    assert r.returncode == 0, (r.stdout + r.stderr)[-2500:]
