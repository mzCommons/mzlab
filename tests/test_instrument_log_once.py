"""registro-serie.js (run by node with a fake engine): the instrument log of a file is asked once while files are added to the list one by one. Every step makes new file
objects, and asking again for each of them made the opening of N files send about 8 N requests (OPEN-MANY-LOG-ONCE)."""
import json
import shutil
import subprocess
from pathlib import Path

MJS = Path(__file__).resolve().parent / "instrument_log_once_node.mjs"


def test_each_file_is_asked_once():
    assert shutil.which("node"), "node is required for this test (CI has it); install it, the test is never skipped"
    out = json.loads(subprocess.run(["node", str(MJS)], check=True, capture_output=True, encoding="utf-8").stdout)
    assert sorted(u for u in out["grown"] if "metodo" in u) == [f"api/metodo?k={k}" for k in range(4)], "one method per file, not one per file and step"
    assert len(out["grown"]) == 8, "and one try of its first series"
    assert out["known"] == [True, ["s:A", "s:B", "s:C"], 4] and out["again"] == [], "the next objects of the same files know the answer at once"
    assert out["moved"] == [4, ["s:C", "s:A"]], "when the indexes change the files are asked again"
    assert out["failed"] is False and out["retried"] == [2, True], "a failed read is not kept"
