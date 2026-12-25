"""Position of the spectrum ruler labels (mzlab/web/spettro-righello.js, `RIGHELLO.layout`), checked in Node by tests/spettro_righello_node.js."""
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def test_ruler_layout():
    r = subprocess.run(["node", str(ROOT / "tests/spettro_righello_node.js"), str(ROOT / "mzlab/web/spettro-righello.js")], capture_output=True, encoding="utf-8")
    assert r.returncode == 0 and r.stdout.strip() == "ok", r.stderr[-1500:]
