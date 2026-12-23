"""The public list of the known file versions: its shape, and that the tool lets nothing of the private register out (invented rows)."""
import json
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import known_formats as kf  # noqa: E402

VERSIONS = [
    {"formato": "maker-x", "segno": "versione", "valore": "7", "stato": "provata", "confronto": "sì", "fonte": "secret_run.raw"},
    {"formato": "maker-x", "segno": "versione", "valore": "8 e oltre", "stato": "vicina", "confronto": "no", "fonte": "secret_run.raw"},
]
MODELS = [{"formato": "maker-x", "modello": "Model B", "registro": "B", "fonte": "secret_folder"}, {"formato": "maker-x", "modello": "Model A", "registro": "A", "fonte": ""}]


def test_only_the_public_columns_come_out():
    doc = kf.build(VERSIONS, MODELS)
    assert doc["formats"] == [{"id": "maker-x", "models": ["Model A", "Model B"], "marks": [
        {"mark": "version", "value": "7", "state": "known"}, {"mark": "version", "value": "8", "state": "nearest", "and_above": True}]}]
    assert "secret" not in kf.text(doc) and json.loads(kf.text(doc)) == doc


def test_a_mark_with_no_english_word_stops_the_tool():
    with pytest.raises(KeyError):
        kf.build([VERSIONS[0] | {"segno": "nuovo segno"}], [])


def test_the_list_in_the_repository_is_as_the_tool_writes_it():
    text = kf.OUT.read_text(encoding="utf-8")
    doc = json.loads(text)
    assert doc["schema"] == "known-formats/1" and kf.text(doc) == text
    for f in doc["formats"]:
        assert set(f) == {"id", "marks", "models"} and all(set(m) <= {"mark", "value", "state", "and_above"} for m in f["marks"])
        assert {m["mark"] for m in f["marks"]} <= set(kf.MARKS.values()) and {m["state"] for m in f["marks"]} <= set(kf.STATES.values())
