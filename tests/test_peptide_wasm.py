"""The peptide calculation in the site: the lazy .wasm `peptide` (crates/mzlab-peptide-wasm, `peptide`, the call rust-worker.js makes for `api/peptide`) answers
tests/data/peptide/route.json byte for byte, the file that the app and the core are held to (crates/mzlab-desktop/tests/parity_peptide.rs), and `mzlab-cli ion peptide`
prints the same bytes. The wasm leg must fail, not skip, in CI when its tools are missing (the canary below)."""
import json
import subprocess
from pathlib import Path

import pytest
from cargo_util import cli_bin, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()
CASES = json.loads((ROOT / "tests" / "data" / "peptide" / "route.json").read_text(encoding="utf-8"))["cases"]


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    d = tmp_path_factory.mktemp("peptide")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-peptide-wasm")))
    return d / "pkg"


def test_the_wasm_answers_the_fixture_byte_for_byte(pkg):
    for c in CASES:
        r = subprocess.run(["node", "tests/peptide_wasm_node.js", str(pkg), c["request"]], cwd=ROOT, capture_output=True, encoding="utf-8")
        if c["answer"] is not None:
            assert r.returncode == 0 and r.stdout == c["answer"], c["request"]
        else:
            assert r.returncode == 1 and r.stderr == c["error"], c["request"]


def test_the_command_prints_the_same_bytes():
    cli = cli_bin()
    for c in CASES:
        if c["answer"] is None:
            continue
        q = json.loads(c["request"])
        args = [str(cli), "ion", "peptide", q.pop("seq"), "--format", q.pop("format", "json")]
        for k, v in q.items():
            args += ["--set", f"{k}={v}"]
        r = subprocess.run(args, cwd=ROOT, capture_output=True, encoding="utf-8")
        assert r.returncode == 0 and r.stdout.rstrip("\n") == c["answer"].rstrip("\n"), c["request"]
