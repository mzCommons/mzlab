"""Two copies of the notebook joined field by field by the dates in `_f` (nb-pendiente.js, run by node): the flush of a tab that closed gives back the fields it changed later,
never an older value of the others; a reset or an older version has one date for all. Run: python3 -m pytest tests/test_nb_join.py"""
import json, shutil, subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def test_each_field_keeps_its_later_value():
    assert shutil.which("node"), "node is required for this test (CI has it)"
    r = subprocess.run(["node", str(ROOT / "tests" / "nb_join_node.mjs")], capture_output=True, text=True, timeout=60)
    assert r.returncode == 0, r.stderr
    out = json.loads(r.stdout)
    got = out["closed_tab"]
    assert out["peek"] == "b2" and (got["drawIon"], got["drawName"], got["ui"], got["ket"]) == ("a2", "b2", 1, "k")
    assert got["_t"] == 50 and got["_f"] == {"*": 5, "drawIon": 50, "ui": 20, "drawName": 40} and out["removed"] == 0
    assert "ket" not in out["deleted"] and out["deleted"]["drawIon"] == "a2"
    assert out["arrived"] is None and out["after_reset"] is None and out["own"] is None
    assert out["old_newer"] == {"_t": 70, "ui": 9} and out["old_older"] is None
    assert out["stamp"] == [{"*": 7, "ui": 9}, {"*": 7, "ui": 9, "ket": 11}]
