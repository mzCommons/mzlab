"""`table.background@1` in the `flowtab` .wasm (mzlab-feat-wasm, feature `flow_tab`, through Node: `flow_background`, the function the browser calls) gives the same bytes as the
native step of a `flow run` (the step has no command of its own: `mzlab-cli flow run` is its CLI route) on the same `.mzfeat` of the synthetic unit-resolution files of `tools/lr_synthetic.py`,
with and without a samples file, fed with the `contaminanti.json` the site serves. The levels are tested in `crates/mzlab-feat/tests/background.rs`. Skipped on a machine without cargo,
wasm-bindgen, node or numpy; in CI (GITHUB_ACTIONS) a missing tool FAILS `test_the_tools_are_there_in_ci` and numpy is required, so the wasm leg never goes quiet."""
import json
import sys
from pathlib import Path

import pytest
from jsonschema import Draft202012Validator

from cargo_util import CI, build, cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

NAMES = ["LR_bench-noise-s1.mzML", "LR_bench-blank-s1.mzML", "LR_bench-s1.mzML"]
LISTS = ROOT / "mzlab/web/contaminanti.json"
NODE = """const w = require(process.argv[1] + '/mzlab_feat_wasm.js'), fs = require('fs');
const [dir, params, table, samples, lists, hits, keys, levels, spectra] = process.argv.slice(1);
const read = p => (p ? fs.readFileSync(p) : new Uint8Array(0));
try { process.stdout.write(w.flow_background(params, fs.readFileSync(table), read(samples), fs.readFileSync(lists), read(hits), read(keys), read(levels), read(spectra))); }
catch (e) { process.stdout.write('ERROR ' + String(e)); }"""


@pytest.fixture(scope="module")
def work(tmp_path_factory):
    try:
        import numpy  # noqa: F401
    except ImportError:
        if CI:
            pytest.fail("numpy must be installed in CI: tools/lr_synthetic.py needs it")
        pytest.skip("numpy not available")
    d = tmp_path_factory.mktemp("background")
    import lr_synthetic
    lr_synthetic.make(d, 1)
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", "--no-default-features", "--features", "flow_tab")))
    build("-p", "mzlab-cli")
    # spectrum evidence: every row id has a best hit that is in the invented set, so every row matched by mass is mass+spectrum
    (d / "hits.json").write_text(json.dumps({"format": "candidates/1", "algorithm": "spectral_entropy", "hits": [{"query": str(i), "name": "Invented", "inchikey": "AAAAAAAAAAAAAA-UHFFFAOYSA-N", "score": 0.9, "shared": 5} for i in range(1, 500)]}), encoding="utf-8")
    (d / "keys.json").write_text(json.dumps({"format": "contaminants/1", "entries": [["AAAAAAAAAAAAAA", ["environment"]]]}), encoding="utf-8")
    (d / "levels.json").write_text(json.dumps({"format": "annot/1", "rows": [{"id": str(i), "level": "2a", "name": "Invented"} for i in range(1, 500)]}), encoding="utf-8")
    names = [str(d / n) for n in NAMES]
    out = cli("sample", "table", *names).stdout
    (d / "samples.json").write_text(out[out.index("{"):], encoding="utf-8")
    base = {"format": "mzflow/2", "inputs": [{"name": n, "type": "raw"} for n in NAMES] + [{"name": "samples.json", "type": "samples"}, {"name": "hits.json", "type": "candidates"}, {"name": "keys.json", "type": "report"}, {"name": "levels.json", "type": "annot"}],
            "steps": [{"id": "idx", "step": "index.mzidx@1", "in": {"source": ["file:" + n for n in NAMES]}},
                      {"id": "det", "step": "features.detect@1", "in": {"index": ["idx.index"]}},
                      {"id": "ali", "step": "features.align@1", "in": {"peaks": ["det.peaks"]}},
                      {"id": "gap", "step": "features.gapfill@1", "in": {"table": "ali.table", "index": ["idx.index"]}},
                      {"id": "bg", "step": "table.background@1", "in": {"table": "gap.table", "samples": "file:samples.json"}, "params": {"da": 5.0}},
                      {"id": "bp", "step": "table.background@1", "in": {"table": "gap.table"}, "params": {"da": 5.0, "polarity": "pos"}},
                      {"id": "bm", "step": "table.background@1", "in": {"table": "gap.table", "hits": "file:hits.json", "keys": "file:keys.json"}, "params": {"da": 5.0, "polarity": "pos"}},
                      {"id": "bi", "step": "table.background@1", "in": {"table": "gap.table", "levels": "file:levels.json"}, "params": {"da": 5.0, "polarity": "pos"}}]}
    (d / "plan.json").write_text(json.dumps(base), encoding="utf-8")
    cli("flow", "run", str(d / "plan.json"), "--in", str(d), "--out", str(d / "run"))
    return d


def wasm(work, params, samples=None, hits=None, keys=None, levels=None, spectra=None):
    return run("node", "-e", NODE, str(work / "pkg"), json.dumps(params), str(work / "run" / "gap.mzfeat"), str(samples) if samples else "", str(LISTS), str(hits) if hits else "", str(keys) if keys else "", str(levels) if levels else "", str(spectra) if spectra else "").stdout


def test_the_step_of_the_flow_and_the_wasm_write_the_same_bytes(work):
    got = wasm(work, {"da": 5.0}, work / "samples.json")
    assert not got.startswith("ERROR"), got
    assert (work / "run" / "bg.json").read_text(encoding="utf-8") == got
    plain = wasm(work, {"da": 5.0, "polarity": "pos"})
    assert (work / "run" / "bp.json").read_text(encoding="utf-8") == plain
    doc = json.loads(got)
    assert doc["schema"] == "background/1" and doc["resolution"] == "unit"
    # unit resolution: no row gets a verdict from its m/z alone
    assert all(r["bg_level"] in ("", "mass+blank", "mass+series") for r in doc["rows"])
    assert json.loads(plain)["blank_files"] is False
    schema = json.loads((ROOT / "docs/schemi/background-1.json").read_text(encoding="utf-8"))
    Draft202012Validator.check_schema(schema)
    assert json.loads(cli("schema", "background/1").stdout) == schema
    for text in (got, plain):
        assert not list(Draft202012Validator(schema).iter_errors(json.loads(text)))


def test_the_same_error_key_in_the_wasm(work):
    got = wasm(work, {"polarity": "both"})
    assert got.startswith("ERROR") and "error.stats.param" in got, got


def test_the_spectrum_evidence_is_the_same_bytes_in_the_wasm(work):
    got = wasm(work, {"da": 5.0, "polarity": "pos"}, hits=work / "hits.json", keys=work / "keys.json")
    assert not got.startswith("ERROR"), got
    assert (work / "run" / "bm.json").read_text(encoding="utf-8") == got
    doc = json.loads(got)
    assert doc["rows"] and all(r["bg_level"] == "mass+spectrum" and r["bg_ms2"] == "matches" for r in doc["rows"]), got
    assert doc["summary"]["mass+spectrum"] == len(doc["rows"])
    assert not list(Draft202012Validator(json.loads((ROOT / "docs/schemi/background-1.json").read_text(encoding="utf-8"))).iter_errors(doc))


def test_the_identities_are_the_same_bytes_in_the_wasm(work):
    got = wasm(work, {"da": 5.0, "polarity": "pos"}, levels=work / "levels.json")
    assert not got.startswith("ERROR"), got
    assert (work / "run" / "bi.json").read_text(encoding="utf-8") == got
    doc = json.loads(got)
    assert doc["rows"] and all(r["bg_identity"] == "Invented" and r["bg_identity_level"] == "2a" and r["bg_level"] == "" for r in doc["rows"]), got
    assert not list(Draft202012Validator(json.loads((ROOT / "docs/schemi/background-1.json").read_text(encoding="utf-8"))).iter_errors(doc))


def test_the_spectra_are_the_same_bytes_in_the_wasm(work):
    plan = json.loads((work / "plan.json").read_text(encoding="utf-8"))
    (work / "ms2.mgf").write_text("BEGIN IONS\nPEPMASS=274.27406\nRTINSECONDS=60\n88.0757 100\nEND IONS\n", encoding="utf-8")
    plan["inputs"].append({"name": "ms2.mgf", "type": "spectra"})
    plan["steps"].append({"id": "bs", "step": "table.background@1", "in": {"table": "gap.table", "spectra": "file:ms2.mgf"}, "params": {"da": 5.0, "polarity": "pos"}})
    (work / "plan_ms2.json").write_text(json.dumps(plan), encoding="utf-8")
    cli("flow", "run", str(work / "plan_ms2.json"), "--in", str(work), "--out", str(work / "run_ms2"))
    got = wasm(work, {"da": 5.0, "polarity": "pos"}, spectra=work / "ms2.mgf")
    assert not got.startswith("ERROR"), got
    assert (work / "run_ms2" / "bs.json").read_text(encoding="utf-8") == got


def test_hits_without_the_set_are_the_same_error(work):
    got = wasm(work, {"da": 5.0}, hits=work / "hits.json")
    assert got.startswith("ERROR") and "err.flow.port.missing" in got, got
