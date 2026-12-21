"""The site's restore_transport must reproduce the native slim library before indexing."""
import hashlib
import subprocess
from pathlib import Path

from cargo_util import example_argv, wasm_leg, wasm_module
from librerie_zstd import encode
from test_librerie_slim_wasm import msp

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg("zstd")

NODE = """
const fs = require("node:fs"), assert = require("node:assert/strict");
const [dir, path, size, hash] = process.argv.slice(1);
const w = require(dir + "/mzlab_lib_wasm.js");
const data = fs.readFileSync(path), output = Buffer.alloc(+size);
const read = (offset, n) => data.subarray(offset, offset+n);
const write = (offset, bytes) => output.set(bytes, offset);
w.restore_transport(data.length, read, write, +size, hash);
assert.throws(() => w.restore_transport(data.length, read, () => { throw Error("cancel"); }, +size, hash));
data[56] ^= 1;
assert.throws(() => w.restore_transport(data.length, read, write, +size, hash));
process.stdout.write(output);
"""


def test_transport_matches_native_slim(tmp_path):
    src, slim, packed = (tmp_path / name for name in ("library.msp", "slim.mzlib", "download.bin"))
    src.write_text(msp(1500), encoding="utf-8")
    subprocess.run(example_argv("mzlab-lib", "build", str(src), str(slim), "--slim"), cwd=ROOT, check=True)
    data = slim.read_bytes()
    packed.write_bytes(encode(data))
    assert packed.stat().st_size < len(data)
    wasm = wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-lib-wasm")
    pkg = tmp_path / "pkg"
    subprocess.run(["wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(pkg), str(wasm)], check=True)
    actual = subprocess.check_output(["node", "-e", NODE, str(pkg), str(packed), str(len(data)), hashlib.sha256(data).hexdigest()])
    assert actual == data
