"""The BP4NTA sheet: `bp4nta_sheet` of the `flowstat` .wasm (crates/mzlab-feat-wasm, feature flow_stat, through Node) gives the bytes of `mzlab-cli flow bp4nta` on the synthetic
record of tests/data/mzrun and on the pfas/1 that `table pfas` writes for the invented table and MS2 of test_pfas_wasm.py, as JSON and CSV, and the same error key on a refusal;
the output respects docs/schemi/bp4nta-1.json. The rules are tested in crates/mzlab-core/src/bp4nta/tests.rs. Skipped on a machine without cargo, wasm-bindgen or node; in CI
(GITHUB_ACTIONS) a missing tool FAILS `test_the_tools_are_there_in_ci`."""
import json

import pytest
from jsonschema import Draft202012Validator

from cargo_util import ROOT, CommandError, build, cli, run, wasm_leg, wasm_module
from test_pfas_wasm import TABLE, mzml

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()
RECORD = ROOT / "tests" / "data" / "mzrun" / "record.mzrun.json"
PRESET = ROOT / "tests" / "data" / "mzrun" / "preset.mzrun.json"


@pytest.fixture(scope="module")
def made(tmp_path_factory):
    d = tmp_path_factory.mktemp("bp4nta")
    (d / "t.csv").write_text(TABLE, encoding="utf-8")
    (d / "s.mzML").write_text(mzml(), encoding="utf-8")
    (d / "notes.json").write_text(json.dumps({"chromatography": "invented C18, 10 min"}), encoding="utf-8")
    pkg = d / "pkg"
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(pkg), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", "--no-default-features", "--features", "flow_stat")))
    build("-p", "mzlab-cli")
    (d / "p.json").write_text(cli("table", "pfas", str(d / "t.csv"), "--ms2", str(d / "s.mzML"), "--json").stdout, encoding="utf-8")
    return d, pkg


def web(made, record, pfas="-", notes="-", min_fragments=2, fmt="json"):
    _, pkg = made
    return run("node", str(ROOT / "tests" / "bp4nta_wasm_node.js"), str(pkg), str(record), str(pfas), str(notes), str(min_fragments), fmt).stdout


@pytest.mark.parametrize("fmt", ["json", "csv"])
def test_the_wasm_and_the_cli_write_the_same_bytes(made, fmt):
    d, _ = made
    native = cli("flow", "bp4nta", str(RECORD), "--pfas", str(d / "p.json"), "--fields", str(d / "notes.json"), "--format", fmt).stdout.rstrip("\n")
    got = web(made, RECORD, d / "p.json", d / "notes.json", fmt=fmt).rstrip("\n")
    assert not got.startswith("ERROR"), got
    assert got == native


def test_the_pfas_rows_come_from_table_pfas_and_the_output_respects_the_schema(made):
    d, _ = made
    schema = json.loads((ROOT / "docs/schemi/bp4nta-1.json").read_text(encoding="utf-8"))
    Draft202012Validator.check_schema(schema)
    assert json.loads(cli("schema", "bp4nta/1").stdout) == schema
    v = Draft202012Validator(schema)
    for extra in ([], ["--pfas", str(d / "p.json")], ["--pfas", str(d / "p.json"), "--min-fragments", "9"]):
        doc = json.loads(cli("flow", "bp4nta", str(RECORD), *extra).stdout)
        v.validate(doc)
        assert doc["counts"]["filled"] + doc["counts"]["missing"] == len(doc["fields"])
    rows = json.loads(web(made, RECORD, d / "p.json"))["pfas"]["rows"]
    assert [r["id"] for r in rows] == ["1", "2", "3"] and rows[1]["pfas_level"] is None
    assert all(r["pfas_level"] in ("4", "5b", None) and r["reasons"] for r in rows)
    assert "possible internal standard labelled with 13C" in rows[2]["reasons"]


def test_a_preset_is_the_same_refusal_on_both_sides(made):
    got = web(made, PRESET)
    assert got.startswith("ERROR") and "err.bp4nta.input" in got
    with pytest.raises(CommandError) as e:
        cli("flow", "bp4nta", str(PRESET), "--json")
    assert e.value.returncode == 4 and "err.bp4nta.input" in e.value.stdout
