"""The page of the app that starts again when one of its own files did not come (crates/mzlab-desktop/shim/start-again.js), run in node on a fake window.
The real window does it in crates/mzlab-desktop/tests/e2e_smoke.py (`check_start_again`)."""
import json
import subprocess
from pathlib import Path

MJS = Path(__file__).with_name("start_again_node.mjs")


def test_a_lost_file_starts_the_page_again_three_times_and_then_the_app_says_so():
    out = json.loads(subprocess.run(["node", str(MJS)], check=True, capture_output=True, encoding="utf-8").stdout)
    gone = "static/i18n.js?v=1"
    assert out["windows"] == out["mac"] == [[ms, [gone, "reload"], "page_again", "reload"] for ms in (200, 1000, 3000)] + [[["page_missing", gone]]]
    # lost without an error of its element: seen at the end of the load. A good start clears the count, and a file lost later is not its business
    assert out["quiet"] == [[200, ["static/i18n.js", "reload"], "page_again", "reload"], "1", [], {}]
    assert out["other"] == [] and out["style"] == [200, ["static/app.css", "reload"], "page_again", "reload"]
    assert out["nostore"] == [["page_missing", "static/i18n.js"]]        # no count: never a loop
    assert out["blank"] == []
