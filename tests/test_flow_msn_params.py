"""Flow in the browser: every parameter of `spectra.msn_graph` reaches the engine (flow/lazy/flow-web-msn.js), and the steps after a graph ask for the graph they are linked to.
The texts are compared with those of the command line in tests/test_msngrafo_wasm.py. Needs node."""
import json
import shutil
import subprocess
import urllib.parse
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
STEP = next(s for s in json.loads((ROOT / "docs/schemi/steps-cli-1.json").read_text(encoding="utf-8")) if s["id"] == "spectra.msn_graph")
PARAMS = STEP["params"]["properties"]
# a name is looked up in a list the browser does not read: the page refuses it (err.flow.msn.molecule)
REFUSED = {"molecule"}
VALUE = {"boolean": True, "string": "C2H6O", "number": 7, "integer": 1}
# what a parameter needs to count: the option it belongs to
WITH = {"adduct": {"formula": "C2H6O"}, "cutoff_q": {"rules": True}, "loss_tol_mda": {"rules": True}, "loss_ppm": {"interpret": True},
        "h_max": {"breaks": True}, "max_bonds": {"breaks": True}, "struct_ppm": {"breaks": True}}
pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node not available")


def node(*args):
    return subprocess.run(["node", str(ROOT / "tests/flow_msn_root_node.js"), *args], capture_output=True, encoding="utf-8", check=False)


def queries(params):
    r = node(json.dumps(params))
    assert r.returncode == 0, r.stderr[-2000:]
    return json.loads(r.stdout)


@pytest.mark.parametrize("name", [n for n in PARAMS if n not in REFUSED])
def test_every_parameter_of_the_step_reaches_the_engine(name):
    value = "100=C2H6O" if name == "pick" else VALUE[PARAMS[name]["type"]]
    without, with_it = queries([WITH.get(name, {}), {**WITH.get(name, {}), name: value}])
    assert without != with_it, f"{name} is ignored in the page: add it to graphQuery"


def test_a_name_without_a_formula_is_refused():
    r = node(json.dumps([{"molecule": "ethanol"}]))
    assert r.returncode != 0 and "err.flow.msn.molecule" in r.stderr


@pytest.mark.parametrize("pick", ["100", "x=C2H6O", "100=C2H6O,"])
def test_a_choice_the_command_refuses_is_refused_in_the_page(pick):
    r = node(json.dumps([{"pick": pick}]))
    assert r.returncode != 0 and "err.flow.param.type" in r.stderr


def test_the_steps_after_a_graph_ask_for_the_graph_they_are_linked_to(tmp_path):
    graph = lambda i, f: {"id": i, "step": "spectra.msn_graph@2", "params": {"formula": f, "interpret": True, "rules": True, "structures": "all", "smiles": "CCO"}}
    after = lambda i, step, g: {"id": i, "step": step, "in": {"graph": g + ".graph"}}
    (tmp_path / "plan.json").write_text(json.dumps({"steps": [graph("a", "C2H6O"), graph("b", "C3H8O"), after("t", "msn.table_export@1", "b"), after("l", "msn.library_export@1", "b"), after("u", "msn.table_export@1", "a")]}), encoding="utf-8")
    r = node("plan", str(tmp_path / "plan.json"))
    assert r.returncode == 0, r.stderr[-2000:]
    q = {k: dict(urllib.parse.parse_qsl(u.partition("?")[2])) for k, u in json.loads(r.stdout).items()}
    assert {k: v["formula"] for k, v in q.items()} == {"a": "C2H6O", "b": "C3H8O", "t": "C3H8O", "l": "C3H8O", "u": "C2H6O"}
    # the table has a column for the name of a loss; the library file has nothing of the optional keys
    assert q["t"]["interpret"] == "1" and "structures" not in q["t"]
    assert not {"interpret", "rules", "structures", "smiles"} & set(q["l"])
