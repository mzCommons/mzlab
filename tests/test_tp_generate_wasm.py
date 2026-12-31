"""tp.generate@1 in the browser: `tp_generate` of the mzlab-feat-wasm .wasm (through Node) gives the bytes of `mzlab-cli flow run` for a formula parent, with the defaults and with the
optional formula filter (`formula_filter`, `filter_steps`, `m2_tol`, `m2_ref`), and the filtered registry carries the `filter` block that the default one lacks.
Skipped on a machine without cargo, wasm-bindgen or node, never in CI."""
import json
import os
import subprocess
from pathlib import Path

import pytest
from cargo_util import cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
RULES = ROOT / "TP_Mine" / "data" / "regole_tp_3.json"
PARENT = "C13H24N4O3S"

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()
# a user rule file: one edited rule, so the generations are easy to read
OWN = json.dumps({"format": "regole_tp", "version": 3, "default_profile": "mine", "profiles": {"mine": {"name": "mine", "rules": [
    {"id": "my_oxidation", "formula_delta": "+O", "max_steps": 3, "prediction_level": 2, "source": "lit:my paper", "rt_direction": "more_polar"},
    {"id": "my_loss", "formula_delta": "-H2", "max_steps": 2, "prediction_level": 3, "source": "class:mine", "rt_direction": "free"}]}}})
PARAMS = [{}, {"max_steps": 1}, {"formula_filter": True}, {"formula_filter": True, "filter_steps": 1, "m2_tol": 0.05, "m2_ref": 0.1},
          {"max_steps": 3, "generation_log": True}, {"max_steps": 3, "max_per_generation": 4}]


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    d = tmp_path_factory.mktemp("hr")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", runner=run)))
    return d / "pkg"


def wasm(pkg, params, rules=RULES):
    return run("node", str(ROOT / "tests" / "tp_generate_node.js"), str(pkg), str(rules), PARENT, json.dumps(params)).stdout


def native_parent(tmp_path, parent):
    """`flow run` of tp.generate over a parent file with the text `parent`."""
    (tmp_path / "parent.txt").write_text(parent, encoding="utf-8")
    plan = {"format": "mzflow/2", "inputs": [{"name": "parent.txt", "type": "structure"}],
            "steps": [{"id": "g", "step": "tp.generate@1", "in": {"parent": "file:parent.txt"}, "params": {}}]}
    (tmp_path / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
    cli("flow", "run", str(tmp_path / "plan.json"), "--in", str(tmp_path), "--out", str(tmp_path / "out"))


def native(tmp_path, params, own=None):
    (tmp_path / "parent.txt").write_text(PARENT + "\n", encoding="utf-8")
    inputs, wired = [{"name": "parent.txt", "type": "structure"}], {"parent": "file:parent.txt"}
    if own is not None:
        (tmp_path / "rules.json").write_text(own, encoding="utf-8")
        inputs.append({"name": "rules.json", "type": "transform"})
        wired["rules"] = "file:rules.json"
    plan = {"format": "mzflow/2", "inputs": inputs,
            "steps": [{"id": "g", "step": "tp.generate@1", "in": wired, "params": params}]}
    (tmp_path / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
    out = tmp_path / "out"
    cli("flow", "run", str(tmp_path / "plan.json"), "--in", str(tmp_path), "--out", str(out))
    return (out / "g.json").read_text(encoding="utf-8")


@pytest.mark.parametrize("params", PARAMS, ids=["defaults", "max_steps", "filter", "filter_set", "generation_log", "cap"])
def test_wasm_and_cli_give_the_same_bytes(pkg, tmp_path, params):
    got = wasm(pkg, params)
    assert got == native(tmp_path, params)
    assert ('"filter":{' in got) == bool(params.get("formula_filter"))
    assert ('"generations":{' in got) == bool(params.get("generation_log") or params.get("max_per_generation"))


def test_a_user_rule_file_gives_the_same_bytes_in_the_wasm_and_the_cli(pkg, tmp_path):
    rules = tmp_path / "own_rules.json"
    rules.write_text(OWN, encoding="utf-8")
    params = {"max_steps": 3, "generation_log": True}
    got = wasm(pkg, params, rules)
    assert got == native(tmp_path, params, OWN)
    assert '"rules":["my_oxidation","my_loss"]' in got
    assert got != wasm(pkg, params)


RECORD = json.dumps({"schema": "raw-isotopes/1", "results": [
    {"file": "a.raw", "observed": None},
    {"file": "dark.raw", "observed": {"r1": {"r": 0.3, "sigma": 0.02}, "r2": {"r": 0.25, "sigma": 0.01}}}]})


def test_an_observed_m2_record_gives_the_same_bytes_in_the_wasm_and_the_cli(pkg, tmp_path):
    """The `isotopes` input: the record's R2 is `m2_ref`, with its file and sigma in the filter block, the same in the wasm and the CLI."""
    (tmp_path / "parent.txt").write_text(PARENT + "\n", encoding="utf-8")
    (tmp_path / "iso.json").write_text(RECORD, encoding="utf-8")
    params = {"formula_filter": True}
    plan = {"format": "mzflow/2", "inputs": [{"name": "parent.txt", "type": "structure"}, {"name": "iso.json", "type": "structure"}],
            "steps": [{"id": "g", "step": "tp.generate@1", "in": {"parent": "file:parent.txt", "isotopes": "file:iso.json"}, "params": params}]}
    (tmp_path / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
    cli("flow", "run", str(tmp_path / "plan.json"), "--in", str(tmp_path), "--out", str(tmp_path / "out"))
    native_text = (tmp_path / "out" / "g.json").read_text(encoding="utf-8")
    site = subprocess.run(["node", str(ROOT / "tests" / "tp_generate_node.js"), str(pkg), str(RULES), PARENT, json.dumps(params)], cwd=ROOT,
                          capture_output=True, encoding="utf-8", check=True, env={**os.environ, "ISOTOPES": str(tmp_path / "iso.json")}).stdout
    assert site == native_text
    assert '"m2_source":"observed","m2_file":"dark.raw","m2_sigma":0.01' in site
    assert site != wasm(pkg, params)


def test_an_unknown_adduct_of_the_parent_is_refused_by_name_in_the_wasm_and_the_cli(pkg, tmp_path):
    """Never [M+H]+ in its place: `tp_parent` (the first call of the page) and `tp_generate` throw the key and the name the CLI reports."""
    bad = json.dumps({"formula": PARENT, "adduct": "[M+XYZ]+"})
    ask = "const w = require(process.argv[1]); try { w.tp_parent(process.argv[2]); } catch (e) { process.stdout.write(String(e)); }"
    calls = [["node", "-e", ask, str(pkg / "mzlab_feat_wasm.js"), bad], ["node", str(ROOT / "tests" / "tp_generate_node.js"), str(pkg), str(RULES), bad, "{}"]]
    page, generate = (subprocess.run(c, cwd=ROOT, capture_output=True, encoding="utf-8") for c in calls)
    assert json.loads(page.stdout) == {"error_key": "err.adduct.unknown", "params": {"adduct": "[M+XYZ]+"}}
    assert generate.returncode and "err.adduct.unknown" in generate.stderr and "[M+XYZ]+" in generate.stderr
    with pytest.raises(subprocess.CalledProcessError) as failed:
        native_parent(tmp_path, bad)
    assert "err.adduct.unknown" in str(failed.value) and "[M+XYZ]+" in str(failed.value)
