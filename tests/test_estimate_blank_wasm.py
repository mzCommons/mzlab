"""`estimate_blank` of the hr .wasm (the blank level per m/z band of `estimate`) gives the bytes of tests/dati/estimate_blank_answers.json, the answers the app and the core give
(crates/mzlab-desktop/tests/parity_estimate_blank.rs). Fails, never skips, in CI when cargo, wasm-bindgen or node is missing."""
import json
from pathlib import Path

from cargo_util import run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / "tests" / "dati"

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


def test_the_wasm_gives_the_committed_answers(tmp_path):
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(tmp_path), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", "--no-default-features", "--features", "detect")))
    out = run("node", str(ROOT / "tests" / "estimate_blank_node.js"), str(tmp_path), str(DATA / "estimate_blank_bodies.json")).stdout
    assert json.loads(out) == json.loads((DATA / "estimate_blank_answers.json").read_text(encoding="utf-8"))
