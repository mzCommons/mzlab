"""tp.generate with BioTransformer lists, then tp.link@2 and tp.filter@2 on its registry, in the browser: the calls of the page (`tp_generate`, `tp_link_evidence`,
`tp_link_interp`, `tp_refilter` of the hr and interp .wasm of mzlab-feat-wasm and `tp_hypotheses` of molkit through Node, tests/link_biot_wasm_node.js) give the bytes (the `.mzfeat`, the
`tp-pairing/1` notes and the `tp-hypotheses/1`) of `mzlab-cli flow run` (the engine of the app's
`flow/run` route) over the synthetic identity series with `tests/dati/biotransformer_output.csv` and a list that names one of its products. The native half and the
provenance of the product row: crates/mzlab-cli/src/flow_link_biot_tests.rs. Skipped on a machine without cargo, wasm-bindgen or node, never in CI."""
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

import pytest
from cargo_util import cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
RULES = ROOT / "TP_Mine" / "data" / "regole_tp_3.json"
NAMES = ["SIN_blank", "SIN_dark", "SIN_t0", "SIN_t05min", "SIN_t10min", "SIN_t20min"]
# the list of crates/mzlab-cli/src/flow_link_biot_tests.rs (MINE): a product of the series a rule explains too
MINE = "Metabolite ID,Molecular formula,Reaction,Enzyme(s),Biosystem,Precursor ID\nSYN0001,C22H26N2O5S,Oxidative deamination,CYP3A4,Human,parent\n"

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


def sample(n, i):
    kind, t = ("blank", None) if n.endswith("blank") else ("dark", None) if n.endswith("dark") else ("t0", 0) if n.endswith("t0") else ("sample", int(n.split("_t")[1][:-3]))
    return {"compound": "", "concentration": None, "file": n + ".mzML", "istd": False, "note": "", "injection_order": i + 1, "replicate": 1, "series": "", "sha256": "", "time": t,
            "time_confirmed": False, "time_min": t, "kind": kind, "blank_kind": None, "concentration_unit": None, "time_unit": "min"}


def plan(link=None):
    inputs = [{"name": n + ".mzML", "type": "raw"} for n in NAMES] + [{"name": "samples.json", "type": "samples"}, {"name": "parent.json", "type": "structure"},
                                                                       {"name": "out.csv", "type": "structure"}, {"name": "mine.csv", "type": "structure"}]
    steps = [{"id": "idx", "step": "index.mzidx@1", "in": {"source": ["file:" + n + ".mzML" for n in NAMES]}},
             {"id": "det", "step": "features.detect@3", "in": {"index": ["idx.index"]}},
             {"id": "ali", "step": "features.align@1", "in": {"peaks": ["det.peaks"]}},
             {"id": "gap", "step": "features.gapfill@1", "in": {"table": "ali.table", "index": ["idx.index"]}},
             {"id": "gen", "step": "tp.generate@1", "in": {"parent": "file:parent.json", "imported": ["file:out.csv", "file:mine.csv"]}},
             {"id": "lnk", "step": "tp.link@2", "in": {"table": "gap.table", "samples": "file:samples.json", "parent": "file:parent.json", "index": ["idx.index"], "hypotheses": "gen.hypotheses"}, **({"params": link} if link else {})},
             {"id": "flt", "step": "tp.filter@2", "in": {"tp": "lnk.tp", "hypotheses": "gen.hypotheses"}}]
    return {"format": "mzflow/2", "inputs": inputs, "steps": steps}


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    """The modules of the page: the default build of mzlab-feat-wasm (the hr calls), its `interp` one and `molkit`, as the prebuilt jobs make them."""
    d = tmp_path_factory.mktemp("wasm")
    for name, extra in [("hr", []), ("interp", ["--no-default-features", "--features", "interp"])]:
        wasm = wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", *extra, runner=run)
        run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / name), str(wasm))
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "molkit"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-mol-wasm", runner=run)))
    return d


def bytes_of_both(pkg, tmp_path, parent, link=None, monkeypatch=None, late_t0=0.0):
    """The plan run by the CLI and by the calls of the page for `parent`; the folder of the page, whose files have the bytes of the CLI ones.
    `late_t0`: minutes added to every scan time of the file of time zero, which then ran late."""
    subprocess.run([sys.executable, str(ROOT / "tools" / "feat_synthetic.py"), str(tmp_path / "s"), "--only", "identita"], check=True, cwd=ROOT, capture_output=True)
    d = tmp_path / "run"
    (d / "work").mkdir(parents=True)
    for n in NAMES:
        shutil.copy(tmp_path / "s" / "identita" / (n + ".mzML"), d / (n + ".mzML"))
    if late_t0:
        late = d / "SIN_t0.mzML"
        late.write_text(re.sub(r'(scan start time" value=")([0-9.]+)(")', lambda m: f"{m[1]}{float(m[2]) + late_t0:.6f}{m[3]}", late.read_text(encoding="utf-8")), encoding="utf-8")
    # no sample for the dark control (its name proposes the role) and one for a file the series lacks (left out): the pairing output has both notes
    rows = [sample(n, i) for i, n in enumerate(NAMES) if not n.endswith("dark")] + [{**sample("SIN_t05min", len(NAMES)), "file": "SIN_gone.mzML"}]
    (d / "samples.json").write_text(json.dumps({"samples": rows, "schema": "samples/1"}), encoding="utf-8")
    (d / "parent.json").write_text(json.dumps(parent), encoding="utf-8")
    shutil.copy(ROOT / "tests" / "dati" / "biotransformer_output.csv", d / "out.csv")
    (d / "mine.csv").write_text(MINE, encoding="utf-8")
    (d / "plan.json").write_text(json.dumps(plan(link)), encoding="utf-8")
    cli("flow", "run", str(d / "plan.json"), "--in", str(d), "--out", str(d / "work"))
    site = tmp_path / "site"
    site.mkdir()
    recipe = json.dumps({"layers": []})
    for key, var in [("parent_rt", "PARENT_RT"), ("mass_unc", "MASS_UNC")]:
        if key in (link or {}):
            monkeypatch.setenv(var, str(link[key]))
    run("node", str(ROOT / "tests" / "link_biot_wasm_node.js"), str(pkg / "hr"), str(pkg / "interp"), str(pkg / "molkit"), str(RULES), str(d), str(site), recipe, *NAMES)
    for name in ["gen.json", "lnk.mzfeat", "lnk.pairing.json", "flt.json"]:
        assert (site / name).read_bytes() == (d / "work" / name).read_bytes(), name
    return site


def test_the_page_calls_give_the_bytes_of_the_plan(pkg, tmp_path):
    site = bytes_of_both(pkg, tmp_path, {"formula": "C22H31N3O4S", "rt": 1.0})
    notes = json.loads((site / "lnk.pairing.json").read_text(encoding="utf-8"))
    assert notes["schema"] == "tp-pairing/1"
    assert [(n["action"], n["file"], n["role"]) for n in notes["pairing"]] == [("left_out", "SIN_gone.mzML", "sample"), ("proposed", "SIN_dark.mzML", "dark")]
    assert b"BioTransformer; reaction=Oxidative deamination" in (site / "lnk.mzfeat").read_bytes()


def test_a_parent_inside_the_row_of_another_ion_gives_the_same_bytes(pkg, tmp_path):
    """No time in the parent file and no row of the series has its ion as reference (crates/mzlab-cli/src/flow_link_member_tests.rs): the family member is a row of its own."""
    site = bytes_of_both(pkg, tmp_path, {"formula": "C21H29N3O3S"})
    # the parent is the reference ion of its own row, so the table needs no `parent_mz` of another ion
    assert b'"parent_mz"' not in (site / "lnk.mzfeat").read_bytes()


def test_the_places_of_the_products_have_the_same_bytes(pkg, tmp_path):
    """With a structure of the parent the run writes `tp-hypotheses.json` beside the table; the page makes the same file in `molkit`."""
    site = bytes_of_both(pkg, tmp_path, {"formula": "C22H31N3O4S", "smiles": "CCCCCCOc1ccc(NC(=O)Nc2ccc(S(=O)(=O)NCCC)cc2)cc1", "rt": 1.0})
    made = (site / "lnk.tp-hypotheses.json").read_bytes()
    assert made == (tmp_path / "run" / "work" / "lnk.tp-hypotheses.json").read_bytes()
    # this series has no MS2 of a product, so no row is assessed; the assessment itself is tested in `chem::tp_structures`
    assert made.startswith(b'{"schema":"tp-hypotheses/1","rows":{')


def test_the_parent_time_of_the_step_gives_the_same_bytes(pkg, tmp_path, monkeypatch):
    """`parent_rt` replaces the time of the parent file, on the page and in the plan."""
    bytes_of_both(pkg, tmp_path, {"formula": "C22H31N3O4S", "rt": 9.0}, {"parent_rt": 1.0}, monkeypatch)


def test_the_mass_uncertainty_of_the_step_gives_the_same_bytes(pkg, tmp_path, monkeypatch):
    """`mass_unc` widens the window of the parent and ranks its candidates by mass error, on the page and in the plan."""
    bytes_of_both(pkg, tmp_path, {"formula": "C22H31N3O4S", "rt": 1.0}, {"mass_unc": 2.5}, monkeypatch)


def test_a_time_read_in_a_raw_file_gives_the_same_bytes(pkg, tmp_path, monkeypatch):
    """The file of time zero ran 0.12 min late: the time of its peak fits no row of the aligned table, and the run takes the row of that peak (`by` is `raw`). The record has the same bytes
    in the plan and on the page, with and without a mass uncertainty."""
    site = bytes_of_both(pkg, tmp_path, {"formula": "C22H31N3O4S", "rt": 9.0}, {"parent_rt": 1.32}, monkeypatch, late_t0=0.12)
    choice = json.loads((site / "lnk.pairing.json").read_text(encoding="utf-8"))["parent_choice"]
    assert (choice["by"], choice["raw_rt"]) == ("raw", 1.32)
    monkeypatch.undo()
    site = bytes_of_both(pkg, tmp_path / "unc", {"formula": "C22H31N3O4S", "rt": 9.0}, {"parent_rt": 1.32, "mass_unc": 2.0}, monkeypatch, late_t0=0.12)
    choice = json.loads((site / "lnk.pairing.json").read_text(encoding="utf-8"))["parent_choice"]
    assert (choice["by"], choice["unc_ppm"], abs(choice["ppm"]) < 2.0) == ("raw", 2, True)
