"""The step/1 descriptors of the identification chain (package attributio, crates/mzlab-feat/src/steps/ident*.rs), exported to
docs/schemi/steps-attributio-1.json by the Rust test `steps_attributio`. Each one must validate against the draft contract of the workflow study."""
import json
import re
from pathlib import Path

import pytest
from jsonschema import Draft202012Validator

ROOT = Path(__file__).resolve().parents[1]
CONTRACT = json.loads((ROOT / "docs/studies/workflow/contract.schema.json").read_text())
STEPS = json.loads((ROOT / "docs/schemi/steps-attributio-1.json").read_text())
RECORDS = json.loads((ROOT / "docs/schemi/records-1.json").read_text())
IDS = ["spectra.chimeric", "formula.ms1", "formula.ms2", "formula.classes", "spectra.match", "spectra.insilico", "rt.predict",
       "annot.level", "screen.suspects", "annot.regulatory"]


def refs(step):
    return step.get("references", []) + [r for a in step.get("algorithms", []) for r in a.get("references", [])]


@pytest.mark.parametrize("step", STEPS, ids=IDS)
def test_descriptor_validates_against_the_contract(step):
    v = Draft202012Validator({**CONTRACT, "$ref": "#/$defs/step"})
    errors = sorted(v.iter_errors(step), key=lambda e: list(e.path))
    assert not errors, [f"{list(e.path)}: {e.message}" for e in errors]


def test_the_nine_steps_in_order_and_all_need_high_resolution():
    assert [s["id"] for s in STEPS] == IDS
    for s in STEPS:
        assert s["package"] == "attributio" and s["schema"] == "step/1"
        # spectra.match also runs on unit-resolution spectra (precursor_da)
        if s["id"] == "spectra.match":
            continue
        assert any(p.get("requires", {}).get("resolution") == ["hr"] for p in s["in"].values()), s["id"]


def test_the_default_algorithm_exists():
    for s in STEPS:
        if s.get("algorithms"):  # screen.suspects has one method and no algorithm choice
            assert s["default_algorithm"] in [a["id"] for a in s["algorithms"]], s["id"]


def test_references_have_the_shape_of_the_study():
    # a key names one paper; two algorithms may cite it, each for its own reason
    cited = [(r["citation_key"], r["doi"], r["note"]) for s in STEPS for r in refs(s)]
    assert len(cited) == len(set(cited)) and cited
    assert len({k for k, _, _ in cited}) == len({d for _, d, _ in cited}) == len({(k, d) for k, d, _ in cited})
    for s in STEPS:
        for r in refs(s):
            assert re.fullmatch(r"10\.\d{4,9}/\S+", r["doi"]), r
            assert re.fullmatch(r"[a-z]+\d{4}[a-z]+", r["citation_key"]), r
            assert r["note"]


def test_every_algorithm_of_the_chain_is_written():
    status = {a["id"]: a["status"] for s in STEPS for a in s.get("algorithms", [])}
    assert status["library_deconvolution"] == "available"
    assert [k for k, v in status.items() if v == "planned"] == []


def test_the_shared_records_are_the_data_types_of_the_steps():
    assert [r["dataType"] for r in RECORDS] == ["candidates", "annot"]
    used = {p["type"] for s in STEPS for p in [*s["in"].values(), *s["out"].values()]}
    assert {r["dataType"] for r in RECORDS} <= used
    for r in RECORDS:
        names = [f["name"] for f in r["fields"]]
        assert len(names) == len(set(names)) and r["fields"]


def test_every_error_key_is_a_string_of_the_code():
    sources = "\n".join(p.read_text(errors="ignore") for p in (ROOT / "crates").rglob("*.rs"))
    for s in STEPS:
        for key in s["errors"]:
            assert f'"{key}"' in sources, (s["id"], key)
