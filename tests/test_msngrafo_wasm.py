"""The msngrafo .wasm gives the same bytes as `mzlab-cli msn graph` (the same core functions) on the public synthetic infusion, through Node.
Skipped without cargo, wasm-bindgen or node."""
import json
import shutil
import subprocess
import urllib.parse
from pathlib import Path

import pytest
from cargo_util import build, build_example, cli, cli_argv, example, run, wasm_leg

ROOT = Path(__file__).resolve().parents[1]
ROOT_WARNINGS = ("warn.msngrafo.badFormula", "warn.msngrafo.polarity", "warn.msngrafo.rootMissing")   # about the ion of the root, the only ones the cases list
ROOT_CASES = json.loads((ROOT / "tests" / "data" / "msn_root" / "cases.json").read_text(encoding="utf-8"))
OPTION_CASES = json.loads((ROOT / "tests" / "data" / "msn_root" / "options.json").read_text(encoding="utf-8"))
SEARCH_CASES = json.loads((ROOT / "tests" / "data" / "msn_root" / "search.json").read_text(encoding="utf-8"))
MZML = ROOT / "tests" / "golden" / "ref" / "msntree_rotta" / "msn.mzML"
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    d = tmp_path_factory.mktemp("msngrafo")
    build("--target", "wasm32-unknown-unknown", "-p", "mzlab-msngrafo-wasm")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), "target/wasm32-unknown-unknown/release/mzlab_msngrafo_wasm.wasm")
    build_example("mzlab-core", "mzidx")
    example("mzlab-core", "mzidx", str(MZML), str(d / "msn.mzidx"))
    return d


@pytest.mark.parametrize("query,args", [
    ("", []),
    ("formula=C14H15N3O5%2B&ppm_formula=10", ["--formula", "C14H15N3O5+"]),
    ("formula=C14H15N3O5%2B&choices=%5B%7B%22mz%22%3A177.0546%2C%22formula%22%3A%22C9H8NO2%2B%22%7D%5D", ["--formula", "C14H15N3O5+", "--pick", "177.0546=C9H8NO2+"]),
    ("formula=C14H15N3O5%2B&smiles=CCOC%28%3DO%29c1c%5BnH%5Dc2ccccc12&structures=n3", ["--formula", "C14H15N3O5+", "--smiles", "CCOC(=O)c1c[nH]c2ccccc12", "--structures", "n3"]),
    ("formula=C14H15N3O5%2B&smiles=CCOC%28%3DO%29c1c%5BnH%5Dc2ccccc12&structures=3&struct_ppm=5", ["--formula", "C14H15N3O5+", "--smiles", "CCOC(=O)c1c[nH]c2ccccc12", "--structures", "3", "--struct-ppm", "5"]),
    ("formula=C14H14N3O5%2BH&loss_groups=1", ["--formula", "C14H14N3O5+H", "--loss-groups"]),
    ("formula=C14H15N3O5%2B&loss_groups=1", ["--formula", "C14H15N3O5+", "--loss-groups"]),
])
def test_wasm_and_cli_give_the_same_graph(pkg, query, args):
    got = run("node", str(ROOT / "tests" / "msngrafo_wasm_node.js"), str(pkg / "pkg"), str(pkg / "msn.mzidx"), str(MZML), query).stdout
    want = cli("msn", "graph", str(MZML), *args).stdout
    assert got + "\n" == want  # the command line ends its output with a newline
    assert '"schema":"msn-graph/1"' in got
    assert ('"structures":{' in got) == ("structures=" in query)
    assert ('"loss_groups":{' in got) == ("loss_groups=" in query)


@pytest.mark.parametrize("case", ROOT_CASES, ids=[c["name"] for c in ROOT_CASES])
def test_the_page_and_the_command_line_make_the_same_root_from_a_formula_and_an_adduct(pkg, case):
    # the query is the one flow-web-msn.js builds; crates/mzlab-cli/src/flow_msngraph_tests.rs runs the plan of the same cases
    query = json.loads(run("node", str(ROOT / "tests" / "flow_msn_root_node.js"), json.dumps([case["params"]])).stdout)[0]
    got = run("node", str(ROOT / "tests" / "msngrafo_wasm_node.js"), str(pkg / "pkg"), str(pkg / "msn.mzidx"), str(MZML), query).stdout
    assert got + "\n" == cli("msn", "graph", str(MZML), *(["--formula", case["ion"]] if case["ion"] else [])).stdout
    assert [w["key"] for w in json.loads(got)["warnings"] if w["key"] in ROOT_WARNINGS] == case["warnings"]


@pytest.fixture(scope="module")
def flow_run(tmp_path_factory):
    """One plan with the graph, the table and the library of every case: the folder of its results by the command line and the URLs the page asks for."""
    d = tmp_path_factory.mktemp("msnflow")
    shutil.copy(MZML, d / "msn.mzML")
    steps = []
    for i, c in enumerate(OPTION_CASES):
        steps += [{"id": f"g{i}", "step": "spectra.msn_graph@2", "in": {"source": "file:msn.mzML"}, "params": c["params"]},
                  {"id": f"m{i}", "step": "msn.table_export@1", "in": {"graph": f"g{i}.graph"}, "params": {"view": "modifications"}},
                  {"id": f"n{i}", "step": "msn.table_export@1", "in": {"graph": f"g{i}.graph"}, "params": {"view": "nodes"}},
                  {"id": f"l{i}", "step": "msn.library_export@1", "in": {"graph": f"g{i}.graph"}, "params": {}}]
    plan = d / "plan.json"
    plan.write_text(json.dumps({"format": "mzflow/2", "inputs": [{"name": "msn.mzML", "type": "mzml"}], "steps": steps}), encoding="utf-8")
    cli("flow", "run", str(plan), "--in", str(d), "--out", str(d / "run"))
    return d / "run", json.loads(run("node", str(ROOT / "tests" / "flow_msn_root_node.js"), "plan", str(plan)).stdout)


@pytest.mark.parametrize("i", range(len(OPTION_CASES)), ids=[c["name"] for c in OPTION_CASES])
def test_the_page_and_the_command_line_run_the_same_plan_with_every_option(pkg, flow_run, i):
    out, asked = flow_run
    for step, ext in (("g", ".json"), ("m", ".csv"), ("n", ".csv"), ("l", ".msp")):
        path, _, query = asked[f"{step}{i}"].partition("?")
        got = run("node", str(ROOT / "tests" / "msngrafo_wasm_node.js"), str(pkg / "pkg"), str(pkg / "msn.mzidx"), str(MZML), query, *(["export"] if path.endswith("/export") else [])).stdout
        want = next(out.rglob(f"{step}{i}{ext}")).read_bytes().decode("utf-8")
        assert got + ("\n" if step == "g" else "") == want, step


@pytest.fixture(scope="module")
def tree_search(pkg, tmp_path_factory):
    """One plan with a search of the MSn library for every case, after two graphs: the texts of the command line and the queries of the page. Invented library: the
    infusion itself, the same with its peaks 0.015 Da away, and the same with the precursor away too."""
    d = tmp_path_factory.mktemp("msnsearch")
    shutil.copy(MZML, d / "msn.mzML")
    ion = "C14H15N3O5+"
    lib = json.loads(lib_call(pkg, "formula=" + urllib.parse.quote(ion), "-")["library"])
    first = json.dumps(lib["entries"][0])
    for name, moved in (("STD-0002", 0.0), ("STD-0003", 0.015)):
        e = json.loads(first)
        e["id"], g = name, e["graph"]
        for n in g["nodes"]:
            n["mz"] = round(n["mz"] + (moved if n["id"] in g["roots"] else 0.015), 5)
        for s in g["spectra"]:
            for p in s["peaks"]:
                p["mz"] = round(p["mz"] + 0.015, 5)
        lib["entries"].append(e)
    (d / "lib.json").write_text(json.dumps(lib), encoding="utf-8")
    steps = [{"id": "other", "step": "spectra.msn_graph@2", "in": {"source": "file:msn.mzML"}, "params": {"formula": ion, "low_mz": 150}},
             {"id": "g", "step": "spectra.msn_graph@2", "in": {"source": "file:msn.mzML"}, "params": {"formula": ion}}]
    steps += [{"id": f"s{i}", "step": "spectra.match@1", "algorithm": "tree", "in": {"query": "g.graph", "library": "file:lib.json"}, "params": c["params"]} for i, c in enumerate(SEARCH_CASES)]
    plan = d / "plan.json"
    plan.write_text(json.dumps({"format": "mzflow/2", "inputs": [{"name": "msn.mzML", "type": "mzml"}, {"name": "lib.json", "type": "library"}], "steps": steps}), encoding="utf-8")
    cli("flow", "run", str(plan), "--in", str(d), "--out", str(d / "run"))
    asked = json.loads(run("node", str(ROOT / "tests" / "flow_msn_root_node.js"), "search", str(plan), str(d / "lib.json")).stdout)
    return d / "lib.json", [next((d / "run").rglob(f"s{i}.json")).read_bytes().decode("utf-8") for i in range(len(SEARCH_CASES))], asked


@pytest.mark.parametrize("i", range(len(SEARCH_CASES)), ids=[c["name"] for c in SEARCH_CASES])
def test_the_page_and_the_command_line_search_the_library_with_every_option(pkg, tree_search, i):
    lib, want, asked = tree_search
    got = run("node", str(ROOT / "tests" / "msngrafo_wasm_node.js"), str(pkg / "pkg"), str(pkg / "msn.mzidx"), str(MZML), asked[f"s{i}"], "search", str(lib)).stdout
    assert got == want[i]


def test_every_option_of_the_library_search_changes_its_answer(tree_search):
    texts = dict(zip([c["name"] for c in SEARCH_CASES], tree_search[1], strict=True))
    assert texts["a peak window of zero is the default one"] == texts["no parameter: the defaults of the step"]
    assert len(set(texts.values())) == len(texts) - 1
    options = json.loads(texts["no parameter: the defaults of the step"])["options"]
    assert (options["tol_mz"], options["min_evidence"], options["top"], options["precursor_ppm"]) == (0.02, 1, 5, 10)


def test_the_whole_structure_and_the_molfile_are_the_same_in_cli_and_wasm(pkg, tmp_path):
    mol = tmp_path / "x.mol"
    mol.write_bytes(b"\n  mzlab\n\n  1  0  0  0  0  0  0  0  0  0999 V2000\n    0.0000    0.0000    0.0000 C   0  0\nM  END\n")   # bytes: text mode would write CRLF on Windows and only the command line would see it
    smiles = "CCOC(=O)c1c[nH]c2ccccc12"
    q = "formula=C14H15N3O5%2B&smiles=" + "CCOC%28%3DO%29c1c%5BnH%5Dc2ccccc12" + "&structures=all&molfile=" + urllib.parse.quote(mol.read_bytes().decode("utf-8"))
    got = run("node", str(ROOT / "tests" / "msngrafo_wasm_node.js"), str(pkg / "pkg"), str(pkg / "msn.mzidx"), str(MZML), q).stdout
    want = cli("msn", "graph", str(MZML), "--formula", "C14H15N3O5+", "--smiles", smiles, "--structures", "all", "--molfile", str(mol)).stdout
    assert got + "\n" == want
    doc = json.loads(got)
    assert doc["options"]["molfile"].startswith("\n  mzlab")
    assert isinstance(doc["structures_all"], list) and list(doc)[-1] == "view" and list(doc)[-2] == "structures_all"


def test_complete_adds_the_view_with_the_same_bytes_in_cli_and_wasm(pkg, tmp_path):
    full = cli("msn", "graph", str(MZML), "--formula", "C14H15N3O5+").stdout
    doc = json.loads(full)
    assert list(doc)[-1] == "view" and doc["view"]["algorithm"] == "best-path/1"
    old = tmp_path / "old.json"
    old.write_text(full[:full.index(',"view":')] + "}", encoding="utf-8")
    via_cli = cli("msn", "complete", str(old)).stdout
    via_wasm = run("node", str(ROOT / "tests" / "msngrafo_wasm_node.js"), str(pkg / "pkg"), str(pkg / "msn.mzidx"), str(MZML), str(old), "completa").stdout
    assert via_cli == full and via_wasm + "\n" == full
    notgraph = tmp_path / "x.json"
    notgraph.write_text('{"schema":"msn-lib/1"}', encoding="utf-8")
    r = subprocess.run(["node", str(ROOT / "tests" / "msngrafo_wasm_node.js"), str(pkg / "pkg"), str(pkg / "msn.mzidx"), str(MZML), str(notgraph), "completa"], capture_output=True, encoding="utf-8")
    assert r.returncode != 0 and "err.msngrafo.badGraph" in r.stderr


def test_the_atoms_behind_the_peaks_are_the_same_bytes(pkg):
    fixture = ROOT / "tests" / "data" / "frag_atoms" / "analog.json"     # the command line and the app are checked on the same file, in Rust
    got = run("node", str(ROOT / "tests" / "msngrafo_wasm_node.js"), str(pkg / "pkg"), str(pkg / "msn.mzidx"), str(MZML), str(fixture), "atoms").stdout
    assert got == json.loads(fixture.read_text(encoding="utf-8"))["answer"]


def test_the_groups_behind_the_losses_of_a_product_are_the_bytes_of_the_cli(pkg, tmp_path):
    fx = json.loads((ROOT / "tests" / "data" / "tp_structures" / "cases.json").read_text(encoding="utf-8"))
    cases = [c for c in fx["cases"] if c["request"].get("loss_groups")]
    assert cases
    for case in cases:
        rq = case["request"]
        asked = json.dumps({k: rq[k] for k in ("product", "ms2", "positive", "resolution") if k in rq})
        got = run("node", str(ROOT / "tests" / "msngrafo_wasm_node.js"), str(pkg / "pkg"), str(pkg / "msn.mzidx"), str(MZML), asked, "lossgroups").stdout
        mark = ',"loss_groups":'
        assert case["answer"].endswith(got + "}") and mark + got + "}" in case["answer"], case["about"]   # the key of `mzlab-cli mol product`, the same bytes


def test_a_bad_number_is_a_keyed_error(pkg):
    r = subprocess.run(["node", str(ROOT / "tests" / "msngrafo_wasm_node.js"), str(pkg / "pkg"), str(pkg / "msn.mzidx"), str(MZML), "ppm_formula=abc"], capture_output=True, encoding="utf-8")
    assert r.returncode != 0 and "err.request.badNumber" in r.stderr


@pytest.mark.parametrize("fmt,clean", [("csv", False), ("mgf", False), ("msp", True), ("csv", True)])
def test_wasm_and_cli_give_the_same_export(pkg, fmt, clean):
    q = f"format={fmt}" + ("&clean=1" if clean else "")
    got = run("node", str(ROOT / "tests" / "msngrafo_wasm_node.js"), str(pkg / "pkg"), str(pkg / "msn.mzidx"), str(MZML), q, "export").stdout
    want = cli("msn", "graph", str(MZML), "--export", fmt, *(["--clean"] if clean else [])).stdout
    assert got == want and got.strip()


def lib_call(pkg, query, lib):
    node = ["node", str(ROOT / "tests" / "msngrafo_wasm_node.js"), str(pkg / "pkg"), str(pkg / "msn.mzidx"), str(MZML), query, "lib", lib]
    return json.loads(run(*node).stdout)


def test_the_library_gets_an_entry_once(pkg, tmp_path):
    import json as _j
    q = "formula=C14H15N3O5%2B&ppm_formula=10"
    a = lib_call(pkg, q, "-")
    assert a["duplicate"] is False and a["library"].startswith('{"schema":"msn-lib/1"')
    f = tmp_path / "msnlib.json"
    f.write_bytes(a["library"].encode("utf-8"))   # bytes: text mode would turn every \n into CRLF on Windows
    again = lib_call(pkg, q, str(f))
    assert again["duplicate"] is True and again["library"] == a["library"]
    # the file is valid JSON and its entry holds the graph the route gives
    doc = _j.loads(a["library"])
    got = run("node", str(ROOT / "tests" / "msngrafo_wasm_node.js"), str(pkg / "pkg"), str(pkg / "msn.mzidx"), str(MZML), q).stdout
    assert doc["entries"][0]["graph"] == _j.loads(got) and doc["entries"][0]["id"] == "STD-0001"


def test_a_graph_without_an_ion_or_a_foreign_file_is_a_keyed_error(pkg, tmp_path):
    node = ["node", str(ROOT / "tests" / "msngrafo_wasm_node.js"), str(pkg / "pkg"), str(pkg / "msn.mzidx"), str(MZML)]
    r = subprocess.run(node + ["", "lib", "-"], capture_output=True, encoding="utf-8")
    assert r.returncode != 0 and "err.msnlib.noIon" in r.stderr
    bad = tmp_path / "x.json"
    bad.write_text("[1]", encoding="utf-8")
    r = subprocess.run(node + ["formula=C14H15N3O5%2B", "lib", str(bad)], capture_output=True, encoding="utf-8")
    assert r.returncode != 0 and "err.msnlib.bad" in r.stderr


@pytest.mark.parametrize("query,key", [
    ("structures=n3", "err.msngrafo.noSmiles"),
    ("smiles=CCO&structures=n99", "err.msngrafo.badNode"),
    ("smiles=C%28%28&structures=n3", "err.msngrafo.badSmiles"),
    ("smiles=CCO&structures=n3&struct_ppm=abc", "err.request.badNumber"),
])
def test_the_cleavages_errors_are_keyed(pkg, query, key):
    r = subprocess.run(["node", str(ROOT / "tests" / "msngrafo_wasm_node.js"), str(pkg / "pkg"), str(pkg / "msn.mzidx"), str(MZML), query], capture_output=True, encoding="utf-8")
    assert r.returncode != 0 and key in r.stderr


def test_a_tiny_budget_is_the_same_calm_refusal_in_cli_and_wasm(pkg):
    # the spectra of a consensus over the budget (`budget_mb` of the page, `--budget-mb` of the command line) end in error.memoryBudget, phase msnGraph
    r = subprocess.run(["node", str(ROOT / "tests" / "msngrafo_wasm_node.js"), str(pkg / "pkg"), str(pkg / "msn.mzidx"), str(MZML), "budget_mb=0.0001"], capture_output=True, encoding="utf-8")
    assert r.returncode != 0 and '"error_key":"error.memoryBudget"' in r.stderr and '"fase":"msnGraph"' in r.stderr, r.stderr[-800:]
    c = subprocess.run(cli_argv("msn", "graph", str(MZML), "--budget-mb", "0.0001"), cwd=ROOT, capture_output=True, encoding="utf-8")
    assert c.returncode != 0 and "error.memoryBudget, fase=msnGraph" in c.stderr, c.stderr[-800:]
    stima = r.stderr.split('"stima_mb":"')[1].split('"')[0]
    assert f"about {stima} MB" in c.stderr
    big = run("node", str(ROOT / "tests" / "msngrafo_wasm_node.js"), str(pkg / "pkg"), str(pkg / "msn.mzidx"), str(MZML), "budget_mb=64").stdout
    assert big == run("node", str(ROOT / "tests" / "msngrafo_wasm_node.js"), str(pkg / "pkg"), str(pkg / "msn.mzidx"), str(MZML), "").stdout
