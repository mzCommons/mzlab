"""The TP dialog of Flow passes on the pump program of the method of the open files (tests/flow_tp_method.js). Needs node."""
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]


@pytest.mark.skipif(shutil.which("node") is None, reason="node not available")
def test_the_dialog_passes_on_the_method_of_the_first_file_that_has_a_program():
    r = subprocess.run(["node", str(ROOT / "tests" / "flow_tp_method.js")], capture_output=True, text=True, check=False)
    assert r.returncode == 0, r.stderr[-2000:]
    assert r.stdout.strip() == "ok"
