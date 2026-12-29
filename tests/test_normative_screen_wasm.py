"""Both regulatory screening paths give the same bytes in WebAssembly as in a native `flow run`: `screen.suspects` (`flow_screen_suspects`) and
`annot.regulatory` (`flow_regulatory`), both of the `attributio-all` .wasm, on the invented 6-row package of `crates/mzlab-cli/tests/data/normative_screen/`.
The native run and its inputs come from the Rust test `both_paths_run_in_one_plan_for_the_wasm_parity`. Skipped without cargo, the wasm32 target, wasm-bindgen or node."""
import json
import os
import subprocess
from pathlib import Path

import pytest
from cargo_util import wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

NODE = """
const fs = require('fs');
const [attr, dir] = process.argv.slice(2);
const a = require(attr);
const prov = JSON.parse(fs.readFileSync(dir + '/prov.json'));
const read = f => fs.readFileSync(dir + '/' + f);
const pkg = read('normative.mzsus');
const imp = read('imp.mzsus');
const pack = fs_ => Buffer.concat(fs_.flatMap(f => { const h = Buffer.alloc(8); h.writeBigUInt64LE(BigInt(f.length), 0); return [h, f]; }));
const names = JSON.stringify({ suspects: ['normative.mzsus', 'polymer.csv'], imported: ['imp.mzsus'] });
const s = a.flow_screen_suspects(JSON.stringify(prov.activity.s.params), read('table.mzfeat'), names, pack([pkg, read('polymer.csv'), imp]), new Uint8Array(0), new Uint8Array(0), read('samples.json'));
const r = a.flow_regulatory(JSON.stringify(prov.activity.r.params), read('annot.json'), pkg, JSON.stringify(['imp.mzsus']), pack([imp]), read('table.mzfeat'), read('samples.json'));
fs.writeFileSync(dir + '/s.wasm.json', s); fs.writeFileSync(dir + '/r.wasm.json', r);
"""


def run(*a, env=None):
    return subprocess.run(a, cwd=ROOT, check=True, capture_output=True, env=env)


@pytest.fixture(scope="module")
def made(tmp_path_factory):
    root = tmp_path_factory.mktemp("normscreen")
    out = root / "run"
    run("cargo", "test", "--locked", "-q", "-p", "mzlab-cli", "--lib", "both_paths_run_in_one_plan_for_the_wasm_parity",
        env={**os.environ, "MZLAB_PARITA_NORMATIVE": str(out)})
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(root / "a"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-attributio-wasm", "--features", "all", runner=run)))
    (root / "run.js").write_text(NODE)
    run("node", str(root / "run.js"), str(root / "a" / "mzlab_attributio_wasm.js"), str(out))
    return out


def test_mass_path_has_the_bytes_of_flow_run(made):
    native = (made / "s.json").read_bytes()
    assert b"Polyx n=2 (" in native and b'"memberships":[{"list"' in native and b'"matrix":"river"' in native and (made / "s.wasm.json").read_bytes() == native


def test_structure_path_has_the_bytes_of_flow_run(made):
    native = (made / "r.json").read_bytes()
    assert b'"match":"InChIKey"' in native and b'"matrix":"river"' in native and (made / "r.wasm.json").read_bytes() == native
    assert {l["id"] for l in json.loads(native)["regulatory"]["lists"]} == {"T_LIST_A", "T_LIST_C"}
