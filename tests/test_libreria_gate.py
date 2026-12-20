"""Gate of the library worker (mzlab/web/libreria-package.js, run by node): "Identify all" and other searches never run while a same-name replace frees a handle."""
import json
import shutil
import subprocess
from pathlib import Path

import pytest

JS = Path(__file__).resolve().parent / "libreria_gate_node.js"
pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")


def test_replace_waits_for_searches_and_later_searches_wait_for_it():
    out = json.loads(subprocess.run(["node", str(JS)], check=True, capture_output=True, encoding="utf-8").stdout)
    log = out["log"]
    assert log[:2] == ["s1:start", "s2:start"]                  # searches share the gate
    assert log.index("replace:start") > max(log.index("s1:end"), log.index("s2:end"))
    assert log.index("s3:start") > log.index("replace:end")     # the replace went first
    assert out["failed"] and log[log.index("after-error:start"):][:2] == ["after-error:start", "after-error:end"]


def test_download_swap_waits_for_searches_and_fails_when_the_folder_changed():
    out = json.loads(subprocess.run(["node", str(JS)], check=True, capture_output=True, encoding="utf-8").stdout)
    assert out["swapAfterSearch"] and out["folderFailed"]
    assert "swap2:start" not in out["log"] and out["log"][-2:] == ["after-folder:start", "after-folder:end"]
