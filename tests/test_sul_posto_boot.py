"""Start after a reload with a file read in place (mzlab/web/rust-sul-posto.js), run by node with a fake OPFS whose index is still held for a moment. Node is required: the test fails, it never skips."""
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def test_the_index_goes_also_when_it_is_still_held():
    r = subprocess.run(["node", str(ROOT / "tests" / "sul_posto_boot_node.mjs")], capture_output=True, text=True, check=False)
    assert r.returncode == 0, (r.stdout + r.stderr)[-3000:]
    assert r.stdout.strip() == "ok"
