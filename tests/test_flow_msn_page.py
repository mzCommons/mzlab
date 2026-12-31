"""The MSn spectra of the parent on the page of the Flow compound (tests/flow_msn_node.js). Needs node."""
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]


@pytest.mark.skipif(shutil.which("node") is None, reason="node not available")
def test_the_reader_and_the_section_of_the_msn_spectra_of_the_parent():
    r = subprocess.run(["node", str(ROOT / "tests" / "flow_msn_node.js")], capture_output=True, text=True, check=False)
    assert r.returncode == 0 and r.stdout.strip() == "ok", r.stderr[-2000:]
