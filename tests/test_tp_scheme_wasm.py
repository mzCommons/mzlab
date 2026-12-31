"""`tp.scheme@1` in the `flowtab` .wasm (mzlab-feat-wasm, feature `flow_tab`, through Node: `flow_tp_scheme`, the function the browser calls) gives the same table and figure as the
native step of a `flow run` (its CLI route) after `tp.link@2` and `tp.network@1` over the synthetic identity series of `tools/feat_synthetic.py`. The scheme itself is tested in
`crates/mzlab-feat/tests/scheme.rs`. Skipped on a machine without cargo, wasm-bindgen, node or numpy; in CI a missing tool FAILS `test_the_tools_are_there_in_ci` and numpy is required."""
import csv
import io
import json
import shutil
import subprocess
import sys
from xml.etree import ElementTree

import pytest
from cargo_util import CI, ROOT, build, cli, run, wasm_leg, wasm_module

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

NAMES = ["SIN_blank", "SIN_dark", "SIN_t0", "SIN_t05min", "SIN_t10min", "SIN_t20min"]
PARENT = {"formula": "C22H31N3O4S", "rt": 1.0}
RULES = ROOT / "TP_Mine" / "data" / "regole_tp_3.json"
# an amide with no sulfur: the groups of its structure (`grafo/1`, what `parent_of` builds from the SMILES and the page from `molkit.analyse`) decide the reactions from the parent
SMILES = "CCN(CC)C(=O)c1ccc(OC)cc1"
STRUCTURE = {"format": "grafo/1", "groups": ["alpha_ch_hetero", "amide", "aromatic_ring", "ether", "n_alkyl", "o_alkyl"]}
NODE = """const w = require(process.argv[1] + '/mzlab_feat_wasm.js'), fs = require('fs');
const [dir, params, tp, network, levels, rules, structure] = process.argv.slice(1), read = f => f ? fs.readFileSync(f) : new Uint8Array(0);
try { process.stdout.write(w.flow_tp_scheme(params, read(tp), read(network), read(levels), read(rules), read(structure))); }
catch (e) { process.stdout.write('ERROR ' + String(e)); }"""
# the page asks the molkit .wasm for the evidence with the `structure` of each row (the flowtab one has no structure graph): `flow_tp_evidence`, as `flow run` writes it
EVIDENCE = """const w = require(process.argv[1] + '/mzlab_mol_wasm.js'), fs = require('fs');
try { process.stdout.write(w.flow_tp_evidence(fs.readFileSync(process.argv[2]))); }
catch (e) { process.stdout.write('ERROR ' + String(e)); }"""


def sample(n, i):
    kind, t = ("blank", None) if n.endswith("blank") else ("dark", None) if n.endswith("dark") else ("t0", 0) if n.endswith("t0") else ("sample", {"t05min": 5, "t10min": 10, "t20min": 20}[n.split("_")[1]])
    return {"compound": "", "concentration": None, "file": n + ".mzML", "istd": False, "note": "", "injection_order": i + 1, "replicate": 1, "series": "", "sha256": "", "time": t,
            "time_confirmed": False, "time_min": t, "kind": kind, "blank_kind": None, "concentration_unit": None, "time_unit": "min"}


def plan(params=None, parent=False):
    return {"format": "mzflow/2", "inputs": [{"name": n + ".mzML", "type": "raw"} for n in NAMES] + [{"name": "samples.json", "type": "samples"}, {"name": "parent.json", "type": "structure"}, {"name": "parent_s.json", "type": "structure"}],
            "steps": [{"id": "idx", "step": "index.mzidx@1", "in": {"source": ["file:" + n + ".mzML" for n in NAMES]}},
                      {"id": "det", "step": "features.detect@1", "in": {"index": ["idx.index"]}},
                      {"id": "ali", "step": "features.align@1", "in": {"peaks": ["det.peaks"]}},
                      {"id": "gap", "step": "features.gapfill@1", "in": {"table": "ali.table", "index": ["idx.index"]}},
                      {"id": "gen", "step": "tp.generate@1", "in": {"parent": "file:parent.json"}},
                      {"id": "lnk", "step": "tp.link@2", "in": {"table": "gap.table", "samples": "file:samples.json", "parent": "file:parent.json", "index": ["idx.index"], "hypotheses": "gen.hypotheses"}, "params": {"min_score": -3}},
                      {"id": "net", "step": "tp.network@1", "in": {"tp": "lnk.tp", "table": "lnk.tp", "samples": "file:samples.json"}},
                      {"id": "sch", "step": "tp.scheme@1", "in": {"tp": "lnk.tp", "network": "net.network", **({"parent": "file:parent_s.json"} if parent else {})}, **({"params": params} if params else {})}]}


@pytest.fixture(scope="module")
def work(tmp_path_factory):
    try:
        import numpy  # noqa: F401
    except ImportError:
        if CI:
            pytest.fail("numpy must be installed in CI: tools/feat_synthetic.py needs it")
        pytest.skip("numpy not available")
    d = tmp_path_factory.mktemp("scheme")
    subprocess.run([sys.executable, str(ROOT / "tools" / "feat_synthetic.py"), str(d / "ser"), "--only", "identita"], cwd=ROOT, check=True, capture_output=True)
    for n in NAMES:
        shutil.copy2(d / "ser" / "identita" / (n + ".mzML"), d / (n + ".mzML"))
    (d / "samples.json").write_text(json.dumps({"samples": [sample(n, i) for i, n in enumerate(NAMES)], "schema": "samples/1"}), encoding="utf-8")
    (d / "parent.json").write_text(json.dumps(PARENT), encoding="utf-8")
    (d / "parent_s.json").write_text(json.dumps({"smiles": SMILES}), encoding="utf-8")
    (d / "structure.json").write_text(json.dumps(STRUCTURE), encoding="utf-8")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", "--no-default-features", "--features", "flow_tab")))
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "mol"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-mol-wasm")))
    build("-p", "mzlab-cli")
    (d / "plan.json").write_text(json.dumps(plan()), encoding="utf-8")
    cli("flow", "run", str(d / "plan.json"), "--in", str(d), "--out", str(d / "run"))
    return d


def wasm(work, params=None, network=True, structure=False):
    out = run("node", "-e", NODE, str(work / "pkg"), json.dumps(params or {}), str(work / "run" / "lnk.mzfeat"), str(work / "run" / "net.json") if network else "", "", str(RULES), str(work / "structure.json") if structure else "").stdout
    assert not out.startswith("ERROR"), out
    made = json.loads(out)
    # the evidence of the page: the flowtab one plus the `structure` of each row from the molkit .wasm
    base = made["evidence"]
    made["evidence"] = run("node", "-e", EVIDENCE, str(work / "mol"), str(work / "run" / "lnk.mzfeat")).stdout
    assert not made["evidence"].startswith("ERROR"), made["evidence"]
    assert [{k: v for k, v in r.items() if k != "structure"} for r in json.loads(made["evidence"])["rows"]] == json.loads(base)["rows"]
    return made


def native(folder):
    return {key: (folder / ("sch." + ext)).read_text(encoding="utf-8")
            for key, ext in (("csv", "csv"), ("svg", "svg"), ("evidence", "json"))}


def test_the_step_of_the_flow_and_the_wasm_write_the_same_bytes(work):
    got = wasm(work)
    assert json.loads(got["evidence"])["schema"] == "tp-evidence/1"
    assert got == native(work / "run")
    rows = list(csv.DictReader(io.StringIO(got["csv"])))
    assert rows and any(r["main"] == "yes" for r in rows), got["csv"]
    # every product is placed by at most one arc
    mains = [r["to_row"] for r in rows if r["main"] == "yes"]
    assert len(mains) == len(set(mains))


def test_every_arc_drawn_gives_the_same_bytes_in_the_flow_and_the_wasm(work):
    (work / "plan_all.json").write_text(json.dumps(plan({"arcs": "all"})), encoding="utf-8")
    cli("flow", "run", str(work / "plan_all.json"), "--in", str(work), "--out", str(work / "run_all"))
    assert wasm(work, {"arcs": "all"}) == native(work / "run_all")


def test_the_structure_of_the_parent_gives_the_same_bytes_in_the_flow_and_the_wasm(work):
    (work / "plan_s.json").write_text(json.dumps(plan(parent=True)), encoding="utf-8")
    cli("flow", "run", str(work / "plan_s.json"), "--in", str(work), "--out", str(work / "run_s"))
    got = wasm(work, structure=True)
    assert got == native(work / "run_s")
    # an amide has no sulfur: no S-oxidation is named from the parent, whatever the structure says about the other rules
    assert "S-oxidation" not in "".join(r["reaction"] for r in csv.DictReader(io.StringIO(got["csv"])) if r["from"] == "Parent")


def test_without_the_network_no_arc_comes_from_it(work):
    rows = csv.DictReader(io.StringIO(wasm(work, network=False)["csv"]))
    assert not [r for r in rows if "network" in r["source"].split("+")[1:]]


def test_the_figure_is_well_formed_and_loads_nothing(work):
    root = ElementTree.fromstring(native(work / "run")["svg"])
    assert root.tag.endswith("svg") and root.get("viewBox") and "href" not in native(work / "run")["svg"]


def test_the_columns_are_those_of_the_schema_served_by_the_cli(work):
    s = json.loads((ROOT / "docs/schemi/tp-scheme-1.json").read_text(encoding="utf-8"))
    assert json.loads(cli("schema", "tp-scheme/1").stdout) == s
    assert native(work / "run")["csv"].splitlines()[0].split(",") == [c["name"] for c in s["x-columns"]]
