"""avanza().set() of mzlab/web/avanzamento.js (run by node): a non-finite fraction must not poison the forward-only maximum of the bar."""
import json
import shutil
import subprocess
from pathlib import Path

import pytest

MJS = Path(__file__).resolve().parent / "avanzamento_node.mjs"
pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")


def test_non_finite_fraction_is_indeterminate_and_does_not_poison_max():
    out = json.loads(subprocess.run(["node", str(MJS)], check=True, capture_output=True, encoding="utf-8").stdout)
    assert out == [
        ["0.2", "20", "scaleX(0.2)"],
        ["NaN", None, "scaleX(0)"],            # indeterminate, not "NaN"
        ["0.5", "50", "scaleX(0.5)"],           # a finite value resumes: max was not poisoned
        ["Infinity", None, "scaleX(0)"],
        ["null", None, "scaleX(0)"],
        ["undefined", None, "scaleX(0)"],
        ["0.4", "50", "scaleX(0.5)"],           # still forward only
    ]
