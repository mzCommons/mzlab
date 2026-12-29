"""The methods and the results of a run in the browser: `flow_methods_sheet` and `flow_methods_tables` of the flowtab .wasm (through Node) give the bytes of
`mzlab-cli flow report --sheet` and `--tables` for the same run folder, and the JSON follows `docs/schemi/methods-sheets-1.json`. A run that found transformation
products gets the two sheets of its results in front of the methods, in the browser and in the CLI alike. Invented values only.
Skipped without cargo, wasm-bindgen or node on a local machine; in CI it fails instead."""
import json
import sys
from pathlib import Path

import pytest
from cargo_util import cli, run, wasm_leg, wasm_module
from jsonschema import Draft202012Validator

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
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
        str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", "--no-default-features", "--features", "flow_tab")))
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
    facts = cli("flow", "report", str(folder), "--facts", *extra).stdout
    (tmp_path / "methods.md").write_text(facts)    # the facts themselves are a text with no number of its own
    checked = cli("flow", "report", str(folder), "--check", str(tmp_path / "methods.md"), *extra).stdout
    tables = cli("flow", "report", str(folder), "--tables", *extra).stdout
    run("node", str(ROOT / "tests" / "flow_methods_node.js"), str(package), str(tmp_path / "report.json"), str(samples) if with_samples else "",
        str(tmp_path / "steps.json"), "", str(tmp_path / "web.xlsx"), str(tmp_path / "web.json"),
        str(tmp_path / "methods.md"), str(tmp_path / "web.md"), str(tmp_path / "web.check"))
    assert (tmp_path / "web.md").read_text().rstrip("\n") == facts.rstrip("\n") and "spectra.match" in facts
    assert (tmp_path / "web.check").read_text() == checked.removesuffix("\n") and json.loads(checked)["ok"]
    assert (tmp_path / "web.xlsx").read_bytes() == (tmp_path / "cli.xlsx").read_bytes()
    assert (tmp_path / "web.json").read_text() == tables.removesuffix("\n")   # the CLI ends its output with one newline
    doc = json.loads(tables)
    schema = json.loads((ROOT / "docs/schemi/methods-sheets-1.json").read_text())
    assert not [e.message for e in Draft202012Validator(schema).iter_errors(doc)]
    assert [s["name"] for s in doc["sheets"]][:1] == ["Parameters"]    # a run with no product has the methods alone
    header, *rows = doc["sheets"][0]["rows"]
    assert rows and {r[header.index("source")] for r in rows} <= {"default", "not the default", "estimated from the data", "no default"}


# a parent that decays and one product that grows, both in two files: enough for `tp.link` to write a table of products
PARENT = {"formula": "C12H17NO2", "smiles": "CCN(CC)C(=O)c1ccc(OC)cc1", "rt": 6.1}
IONS = [(208.1332, 6.10, 0.06), (224.1281, 4.85, 0.06)]
TP_PLAN = {"format": "mzflow/2",
           "inputs": [{"name": "t0.mzML", "type": "raw"}, {"name": "t30.mzML", "type": "raw"},
                      {"name": "samples.json", "type": "samples"}, {"name": "parent.json", "type": "structure"}],
           "steps": [{"id": "idx", "step": "index.mzidx@1", "in": {"source": ["file:t0.mzML", "file:t30.mzML"]}},
                     {"id": "det", "step": "features.detect@3", "in": {"index": ["idx.index"]}, "params": {"floor": 3000, "min_height": 7000, "min_sigma": 0}},
                     {"id": "ali", "step": "features.align@1", "in": {"peaks": ["det.peaks"]}},
                     {"id": "gap", "step": "features.gapfill@1", "in": {"table": "ali.table", "index": ["idx.index"]}, "params": {"floor": 3000}},
                     {"id": "gen", "step": "tp.generate@1", "in": {"parent": "file:parent.json", "index": ["idx.index"]}},
                     {"id": "lnk", "step": "tp.link@2", "in": {"table": "gap.table", "samples": "file:samples.json", "parent": "file:parent.json",
                                                               "index": ["idx.index"], "hypotheses": "gen.hypotheses"}}]}

def test_the_products_of_a_run_are_the_same_sheets_in_the_browser_and_in_the_cli(package, tmp_path):
    np = pytest.importorskip("numpy")
    import dati_sintetici as ds
    for name, (parent, product) in (("t0.mzML", (3.0e7, 0.0)), ("t30.mzML", (6.0e6, 9.0e6))):
        ions = [(mz, rt, sg, a) for (mz, rt, sg), a in zip(IONS, (parent, product))]
        ds.hr_series(tmp_path / name, np.random.default_rng(7), ions, rt_end=9.0, cyc=0.05)
    (tmp_path / "parent.json").write_text(json.dumps(PARENT))
    (tmp_path / "plan.json").write_text(json.dumps(TP_PLAN))
    folder, samples = tmp_path / "run", tmp_path / "samples.json"
    # the roles and the times come from the names, as a user gets them: `t0` is the control, `t30` the sample at 30 min
    samples.write_text(cli("sample", "table", str(tmp_path / "t0.mzML"), str(tmp_path / "t30.mzML")).stdout)
    cli("flow", "run", str(tmp_path / "plan.json"), "--in", str(tmp_path), "--out", str(folder))
    (tmp_path / "report.json").write_text(cli("flow", "report", str(folder)).stdout)
    (tmp_path / "steps.json").write_text(cli("flow", "steps", "--json").stdout)
    # the CLI finds the table of `tp.link` in the folder; the browser is given the same `tptab/1`
    (tmp_path / "products.json").write_text(cli("table", "products", str(folder / "lnk.mzfeat"), "--samples", str(samples)).stdout)
    cli("flow", "report", str(folder), "--sheet", str(tmp_path / "cli.xlsx"), "--samples", str(samples))
    tables = cli("flow", "report", str(folder), "--tables", "--samples", str(samples)).stdout
    run("node", str(ROOT / "tests" / "flow_methods_node.js"), str(package), str(tmp_path / "report.json"), str(samples),
        str(tmp_path / "steps.json"), str(tmp_path / "products.json"), str(tmp_path / "web.xlsx"), str(tmp_path / "web.json"))
    assert (tmp_path / "web.xlsx").read_bytes() == (tmp_path / "cli.xlsx").read_bytes()
    assert (tmp_path / "web.json").read_text() == tables.removesuffix("\n")
    doc = json.loads(tables)
    schema = json.loads((ROOT / "docs/schemi/methods-sheets-1.json").read_text())
    assert not [e.message for e in Draft202012Validator(schema).iter_errors(doc)]
    names = [s["name"] for s in doc["sheets"]]
    assert names[:2] == ["Products", "Kinetics (areas)"]
    header, *rows = doc["sheets"][0]["rows"]
    assert len(rows) >= 2    # the parent and its product
    assert "+O" in {r[header.index("change")] for r in rows}
    # the course starts at the time 0, from the t0 of the run: the parent is there at its largest, the product is not
    kinetics = doc["sheets"][1]["rows"]
    assert kinetics[0][2:] == ["t = 0 min", "t = 30 min"]
    assert any(r[2] > r[3] for r in kinetics[1:]) and any((r[2] or 0) < r[3] for r in kinetics[1:]), kinetics
