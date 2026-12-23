"""A saved run searched with a new library in the browser: `flow_library_revision` of the `attributio` .wasm (through Node) gives the text of the native engine, which the CLI and the app
call too (`crates/mzlab-cli/src/flow_report_libraries_tests.rs`, `crates/mzlab-desktop/tests/parity_flow_library.rs`). Invented spectra only.
Skipped without cargo, wasm-bindgen or node on a local machine; in CI it fails instead."""
import json
import os
import subprocess
from pathlib import Path

from cargo_util import run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


def test_the_browser_gives_the_text_of_the_engine(tmp_path):
    subprocess.run(["cargo", "test", "--release", "--locked", "-q", "-p", "mzlab-feat", "--features", "flow_formula", "--lib", "the_packed_form_gives_the_same_text"],
                   cwd=ROOT, check=True, env={**os.environ, "FLOW_LIBRARY_PARITY": str(tmp_path)})
    wasm = wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-attributio-wasm", "--features", "all")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(tmp_path / "pkg"), str(wasm))
    run("node", str(ROOT / "tests" / "flow_library_node.js"), str(tmp_path / "pkg"), str(tmp_path / "body"), str(tmp_path / "out"))
    got = (tmp_path / "out").read_text(encoding="utf-8")
    assert got == (tmp_path / "expected").read_text(encoding="utf-8")
    doc = json.loads(got)
    assert doc["schema"] == "library-revision/1" and doc["search"]["baseline"] == "archived"
