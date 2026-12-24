"""The methods of a run in the browser: `flow_methods_sheet` and `flow_methods_tables` of the flowmethods .wasm (through Node) give the bytes of
`mzlab-cli flow report --sheet` and `--tables` for the same run folder, and the JSON follows `docs/schemi/methods-sheets-1.json`. Invented values only.
Skipped without cargo, wasm-bindgen or node on a local machine; in CI it fails instead."""
import json
from pathlib import Path

import pytest
from cargo_util import cli, run, wasm_leg, wasm_module
from jsonschema import Draft202012Validator

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

PEAKS = "100.1 10\n150.2 100\n200.3 40\n"
MGF = f"BEGIN IONS\nTITLE=q1\nPEPMASS=300.5\nCHARGE=1+\nRTINSECONDS=60\n{PEAKS}END IONS\n"
MSP = f"NAME: Invented\nPRECURSORMZ: 300.5\nPRECURSORTYPE: [M+H]+\nIONMODE: Positive\nNum Peaks: 3\n{PEAKS}\n"
PLAN = {"format": "mzflow/2", "inputs": [{"name": "q.mgf", "type": "spectra"}, {"name": "lib.msp", "type": "library"}],
        "steps": [{"id": "m", "step": "spectra.match@1", "in": {"query": "file:q.mgf", "library": "file:lib.msp"}}]}
SAMPLES = {"schema": "samples/1", "samples": [{"file": "q.mgf", "kind": "sample"}]}


@pytest.fixture(scope="module")
def package(tmp_path_factory):
    d = tmp_path_factory.mktemp("flowmethods")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"),
        str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", "--no-default-features", "--features", "flow_methods")))
    return d / "pkg"


@pytest.mark.parametrize("with_samples", [False, True])
def test_the_wasm_gives_the_bytes_of_the_cli(package, tmp_path, with_samples):
    for name, text in (("q.mgf", MGF), ("lib.msp", MSP), ("plan.json", json.dumps(PLAN)), ("samples.json", json.dumps(SAMPLES))):
        (tmp_path / name).write_text(text)
    folder, samples = tmp_path / "run", tmp_path / "samples.json"
    cli("flow", "run", str(tmp_path / "plan.json"), "--in", str(tmp_path), "--out", str(folder))
    (tmp_path / "report.json").write_text(cli("flow", "report", str(folder)).stdout)
    (tmp_path / "steps.json").write_text(cli("flow", "steps", "--json").stdout)
    extra = ["--samples", str(samples)] if with_samples else []
    cli("flow", "report", str(folder), "--sheet", str(tmp_path / "cli.xlsx"), *extra)
    tables = cli("flow", "report", str(folder), "--tables", *extra).stdout
    run("node", str(ROOT / "tests" / "flow_methods_node.js"), str(package), str(tmp_path / "report.json"), str(samples) if with_samples else "",
        str(tmp_path / "steps.json"), str(tmp_path / "web.xlsx"), str(tmp_path / "web.json"))
    assert (tmp_path / "web.xlsx").read_bytes() == (tmp_path / "cli.xlsx").read_bytes()
    assert (tmp_path / "web.json").read_text() == tables.removesuffix("\n")   # the CLI ends its output with one newline
    doc = json.loads(tables)
    schema = json.loads((ROOT / "docs/schemi/methods-sheets-1.json").read_text())
    assert not [e.message for e in Draft202012Validator(schema).iter_errors(doc)]
    header, *rows = doc["sheets"][0]["rows"]
    assert rows and {r[header.index("source")] for r in rows} <= {"default", "not the default", "estimated from the data", "no default"}
