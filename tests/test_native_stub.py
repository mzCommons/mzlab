"""The stub of a native sample (mzlab/web/rust-nativo.js) is told from an mzML by its head, whatever its size."""
import shutil
import subprocess
from pathlib import Path

import pytest

MODULE = Path(__file__).resolve().parents[1] / "mzlab" / "web" / "rust-nativo.js"

SCRIPT = """
import { readStub, MAGIC } from %r;
const members = Array.from({ length: 1000 }, (_, i) => ({ name: `Run.raw/extra${i}.txt`, store: `nat~Run~extra${i}.txt`, size: 2 }));
const stub = JSON.stringify({ mzlab: MAGIC, ds: "Run", c: 0, id: 1, centroid: false, members, size: 2000 });
const got = await readStub(new Blob([stub]));
const mzml = await readStub(new Blob([`<?xml version="1.0"?><mzML>${" ".repeat(200000)}</mzML>`]));
const json = await readStub(new Blob([JSON.stringify({ other: 1, mzlab: "none", pad: "x".repeat(100) })]));
console.log(JSON.stringify([stub.length > 65536, got && got.members.length, mzml, json]));
"""


@pytest.mark.skipif(not shutil.which("node"), reason="node is not installed")
def test_a_stub_over_64_kb_is_still_a_stub(tmp_path):
    script = tmp_path / "stub.mjs"
    script.write_text(SCRIPT % MODULE.as_uri())
    out = subprocess.run(["node", str(script)], capture_output=True, text=True, check=True, timeout=60).stdout
    assert out.strip() == "[true,1000,null,null]"
