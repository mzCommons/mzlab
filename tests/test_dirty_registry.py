"""dirty-registry.js (run by node with a fake Tauri): the quit guard follows the sum of the unsaved areas, and the quit question depends on how many are dirty."""
import json
import shutil
import subprocess
from pathlib import Path

MJS = Path(__file__).resolve().parent / "dirty_registry_node.mjs"


def test_guard_and_quit_question_follow_the_dirty_areas():
    assert shutil.which("node"), "node is required for this test (CI has it); install it, the test is never skipped"
    out = json.loads(subprocess.run(["node", str(MJS)], check=True, capture_output=True, encoding="utf-8").stdout)
    assert out[0] == ["quit_guard:true", "add:beforeunload"], "the first dirty area arms the guard"
    assert out[1] == [], "a second dirty area changes nothing"
    assert out[2] == ["many:a+b", "quit_confirmed", "destroy"], "two dirty areas: one shared question"
    assert out[3] == ["own:a", "quit_confirmed", "destroy"], "one dirty area: its own question"
    assert out[4][-3:] == ["many:c", "quit_confirmed", "destroy"], "one dirty area without its own question: the shared question lists it"
    assert out[5] == ["quit_guard:false", "remove:beforeunload"], "all clean: released"
    assert out[6] == ["quit_confirmed", "destroy"], "a clean quit asks nothing"
    assert out[7].count("many:a+b") == 1 and out[7].count("destroy") == 1, "two quit requests at once: one question"
    assert out[8] == ["quit_jobs_ask", "stay"], "the close button with jobs running: the window stays and only the jobs are asked about"
    assert out[9][-1] == "quit_jobs_ask" and "stay" not in out[9], "the close button with nothing running and nothing unsaved: it closes"
    assert out[10] == ["quit_jobs_ask", "stay", "many:c", "quit_jobs_ok:false"], "cancel close must rearm the next job warning"
    assert out[11] == ["many:c", "quit_jobs_ok:false"], "cancel application quit must also rearm the warning"
