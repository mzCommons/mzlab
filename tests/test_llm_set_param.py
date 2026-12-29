"""The assistant sets a parameter of the plan (flow/lazy/flow-llm-tools.js) on the real registry: every parameter of every step can be set, and a wrong value is refused with what the
parameter takes, without a change of the plan. The catalogue sent to the model no longer lists the parameters, so this refusal is where it learns the limits. Needs node."""
import json
import os
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
pytestmark = pytest.mark.skipif(not shutil.which("node") and not os.environ.get("GITHUB_ACTIONS"), reason="node not available")


def test_a_wrong_value_is_refused_and_every_parameter_can_be_set():
    r = subprocess.run(["node", str(ROOT / "tests" / "llm_set_param_node.js")], capture_output=True, encoding="utf-8", cwd=ROOT, check=False)
    assert r.returncode == 0, r.stderr[-2000:]
    n = json.loads(r.stdout)
    assert n["steps"] > 50 and n["set"] > 300 and n["refused"] > n["set"]
