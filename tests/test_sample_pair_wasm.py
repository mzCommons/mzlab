"""The pairing check of `mzlab-cli sample pair --json` in the site: the lazy .wasm `search` (crates/mzlab-search-wasm, `samples_pair`, the call
rust-rolewords.js makes for `api/samples/pair`, the «Check pairing» button of the Flow sample grid) answers tests/dati/sample_pair.json byte for byte,
like the app (crates/mzlab-desktop/tests/parity_sample_pair.rs), and the CLI prints the same bytes and exit code over the same samples file. Skipped
without cargo, wasm-bindgen or node on a machine, never in CI."""
import json
import subprocess
from pathlib import Path

import pytest
from cargo_util import build, cli_argv, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    d = tmp_path_factory.mktemp("samplepair")
    build("-p", "mzlab-cli")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-search-wasm")))
    return d / "pkg"


def test_the_wasm_answers_the_fixture_and_the_cli_prints_the_same_bytes(pkg, tmp_path):
    fx = json.loads((ROOT / "tests" / "dati" / "sample_pair.json").read_text(encoding="utf-8"))
    assert len(fx["cases"]) >= 3 and {c["exit"] for c in fx["cases"]} == {0, 1}
    for c in fx["cases"]:
        site = run("node", "tests/samplepair_wasm_node.js", str(pkg), json.dumps(c["request"], ensure_ascii=False)).stdout
        assert site == c["answer"], c["name"]
        samples = tmp_path / "samples.json"
        samples.write_bytes(c["request"]["samples"].encode("utf-8"))
        flags = [x for r in c["roles"] for x in ("--role", r)]
        r = subprocess.run(cli_argv("sample", "pair", str(samples), *c["files"], *flags, "--json"), cwd=ROOT, capture_output=True, encoding="utf-8")
        assert (r.returncode, r.stdout) == (c["exit"], site + "\n"), c["name"]


def test_a_request_without_samples_is_a_keyed_error(pkg):
    r = subprocess.run(["node", "tests/samplepair_wasm_node.js", str(pkg), '{"files":["a.mzML"]}'], cwd=ROOT, capture_output=True, encoding="utf-8")
    assert r.returncode == 1 and json.loads(r.stderr)["error_key"] == "error.badSamples", r.stderr
