"""The reader of the regulatory package in WebAssembly (`normative_listings` of crates/mzlab-feat-wasm, feature `finder_edge`) gives the same `listings` JSON, byte for
byte, as the native `mzlab-cli db normative listings`, on the package that `normative pack` writes from the committed lists. A file without the extension is refused by both.
Skipped without cargo, the wasm32 target, wasm-bindgen or node."""
import subprocess
from pathlib import Path

import pytest
from cargo_util import build, cli_bin, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

NODE = """
const fs = require('fs');
const w = require(process.argv[2]);
const raw = fs.readFileSync(process.argv[3]);
try { process.stdout.write(w.normative_listings(raw)); } catch (e) { process.stderr.write('ERR ' + (e && e.message)); process.exit(3); }
"""


def run(*a, check=True):
    return subprocess.run(a, cwd=ROOT, check=check, capture_output=True)


@pytest.fixture(scope="module")
def built(tmp_path_factory):
    root = tmp_path_factory.mktemp("normwasm")
    build("-p", "mzlab-cli", runner=run)
    pkg = root / "pkg"
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(pkg), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", "--no-default-features", "--features", "finder_edge", runner=run)))
    (root / "run.js").write_text(NODE)
    out = root / "package"
    run(str(cli_bin()), "db", "normative", "pack", "mzlab/data/regulatory", str(out))
    return root, pkg / "mzlab_feat_wasm.js", out


def test_listings_json_is_the_same_in_wasm_and_native(built):
    root, wasm, out = built
    native = run(str(cli_bin()), "db", "normative", "listings", str(out)).stdout
    got = run("node", str(root / "run.js"), str(wasm), str(out / "normative.mzsus")).stdout
    # the CLI ends every stdout document with a newline; the wasm returns the value without it: the same JSON bytes otherwise
    assert len(native) > 100_000 and native.endswith(b"\n") and got + b"\n" == native


def test_file_without_listings_is_refused_by_both(built, tmp_path):
    root, wasm, out = built
    v1 = bytearray((out / "normative.mzsus").read_bytes())
    v1[24:28] = bytes(4)             # flags: no listings
    f = tmp_path / "v1.mzsus"
    f.write_bytes(v1)
    n = run(str(cli_bin()), "db", "normative", "listings", str(f), check=False)
    w = run("node", str(root / "run.js"), str(wasm), str(f), check=False)
    assert n.returncode != 0 and w.returncode == 3 and b"no listings" in w.stderr and b"no listings" in n.stderr
