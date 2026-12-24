"""`pfas/1`, the answer of `mzlab-cli table pfas`, is served by `mzlab-cli schema` and the real output on the invented feature table and negative-ion MS2 of `test_pfas_wasm.py` respects it
(with and without MS2 files). The byte parity with the `.wasm` is `test_pfas_wasm.py`; the numbers are `crates/mzlab-feat/tests/pfas.rs`."""
import json

from jsonschema import Draft202012Validator

from cargo_util import ROOT, cli
from test_pfas_wasm import TABLE, mzml


def schema():
    return json.loads((ROOT / "docs/schemi/pfas-1.json").read_text(encoding="utf-8"))


def test_the_schema_is_valid_and_served():
    s = schema()
    Draft202012Validator.check_schema(s)
    assert s["$id"] == "pfas/1"
    assert json.loads(cli("schema", "pfas/1").stdout) == s
    assert "pfas/1" in {x["name"] for x in json.loads(cli("schema", "--list").stdout)["schemas"]}


def test_the_output_respects_the_schema(tmp_path):
    (tmp_path / "t.csv").write_text(TABLE, encoding="utf-8")
    (tmp_path / "s.mzML").write_text(mzml(), encoding="utf-8")
    v = Draft202012Validator(schema())
    for extra in (["--ms2", str(tmp_path / "s.mzML")], []):
        doc = json.loads(cli("table", "pfas", str(tmp_path / "t.csv"), *extra, "--json").stdout)
        v.validate(doc)
        assert doc["features"][0]["formula"] == "C8F15O2"
        assert (doc["features"][0]["ms2"] is None) == (not extra)
        assert doc["features"][2]["formula"] is None and doc["features"][2]["labelled"]["formula"] == "[13C]4C4F15O2"
