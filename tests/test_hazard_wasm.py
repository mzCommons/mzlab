"""`annot.hazard` gives the same bytes in WebAssembly as in a native `flow run`: `flow_hazard` of the `attributio-all` .wasm against the output of the plan of the
Rust test `the_step_runs_in_a_plan_and_writes_the_record_of_the_text_function` (invented snapshots). Skipped without cargo, the wasm32 target, wasm-bindgen or node."""
import os
import subprocess
from pathlib import Path

import pytest
from cargo_util import wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

NAMES = ["compound_registry.csv", "registry_members.csv", "ecotox_curated.csv", "ecotox_structures.csv", "ecotox_values.csv", "ecosar_endpoints.csv"]
NODE = """
const fs = require('fs');
const [attr, dir, names] = process.argv.slice(2);
const a = require(attr), list = JSON.parse(names);
const parts = list.flatMap(n => { const b = fs.readFileSync(dir + '/' + n), h = Buffer.alloc(8); h.writeBigUInt64LE(BigInt(b.length), 0); return [h, b]; });
fs.writeFileSync(dir + '/h.wasm.json', a.flow_hazard('{}', fs.readFileSync(dir + '/annot.json'), names, Buffer.concat(parts)));
"""


def run(*a, env=None):
    return subprocess.run(a, cwd=ROOT, check=True, capture_output=True, env=env)


def test_the_wasm_writes_the_bytes_of_flow_run(tmp_path):
    out = tmp_path / "run"
    run("cargo", "test", "--locked", "-q", "-p", "mzlab-cli", "--lib", "the_step_runs_in_a_plan_and_writes_the_record_of_the_text_function",
        env={**os.environ, "MZLAB_PARITA_HAZARD": str(out)})
    wasm = wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-attributio-wasm", "--features", "all", runner=run)
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(tmp_path / "a"), str(wasm))
    (tmp_path / "run.js").write_text(NODE)
    import json
    run("node", str(tmp_path / "run.js"), str(tmp_path / "a" / "mzlab_attributio_wasm.js"), str(out), json.dumps(NAMES))
    native = (out / "h.json").read_bytes()
    assert b'"hazard":{"step":"annot.hazard@1"' in native and (out / "h.wasm.json").read_bytes() == native
