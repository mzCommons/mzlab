"""canon() and isDirty() of mzlab/web/disegno-pulito.js (run by node): the «unsaved changes» state of Draw compares a stable text of the canvas, not event counts."""
import json
import shutil
import subprocess
from pathlib import Path

MJS = Path(__file__).resolve().parent / "disegno_pulito_node.mjs"


def test_dirty_state_compares_a_stable_text_of_the_canvas():
    assert shutil.which("node"), "node is required for this test (CI has it); install it, the test is never skipped"
    out = json.loads(subprocess.run(["node", str(MJS)], check=True, capture_output=True, encoding="utf-8").stdout)
    assert out == [True, False, "not json", False, True, False, True, False, True, False, False, True, True, False, True]


def test_desktop_quit_guard_follows_the_dirty_state_and_lets_a_clean_quit_through():
    out = json.loads(subprocess.run(["node", str(MJS.with_name("disegno_pulito_quit_node.mjs"))], check=True, capture_output=True, encoding="utf-8").stdout)
    assert out[0] == ["quit_guard:true", "quit_guard:false"], "held while dirty, released once saved"
    assert out[1] == ["quit_confirmed", "destroy"], "a clean canvas: no question, the exit goes through"
