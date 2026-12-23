"""Notebook double failure (nb-pendiente.js + nb-non-salvato.js, run by node): when the engine write is not confirmed AND localStorage refuses the pending copy,
the page arms the leave prompt and shows a notice with «Try again»; one failure alone, or a confirmed write, stays silent."""
import json
import shutil
import subprocess
from pathlib import Path

MJS = Path(__file__).with_name("nb_lost_node.mjs")


def test_double_failure_arms_the_prompt_and_offers_a_retry():
    assert shutil.which("node"), "node is required for this test (CI has it); install it, the test is never skipped"
    out = json.loads(subprocess.run(["node", str(MJS)], check=True, capture_output=True, encoding="utf-8").stdout)
    assert out["engine_confirms"] == {"calls": ["add:beforeunload", "remove:beforeunload"], "dirty": [], "notice": []}, "engine confirms in time: no notice"
    assert out["both_fail"] == {"calls": ["add:beforeunload"], "dirty": ["notebook"], "notice": ["nb-lost"]}, "both stores fail: prompt armed and notice shown"
    assert out["stale_answer"]["dirty"] == ["notebook"], "a late answer for an older write does not clear it"
    assert out["retry_still_failing"]["dirty"] == ["notebook"] and out["retry_still_failing"]["state"] == "nb.lost.still", "a retry that fails says so"
    assert out["retry_ok"] == {"calls": ["remove:beforeunload"], "dirty": [], "notice": []}, "a retry that a store takes releases the prompt and removes the notice"
    assert out["quits"] == 2, "in the app the page answers the close button and Quit, once each, also when Draw was never opened"
    assert out["again"] == 2, "Try again calls the page save once per click"
    assert out["copy_only"] == {"calls": [], "dirty": [], "notice": []}, "the pending copy alone is enough: silent"
    assert out["late_ok"]["dirty"] == [] and out["late_ok"]["notice"] == [], "an engine confirmation clears the state"
    assert out["copy"] == {"name": "mzLab-notebook.json", "data": {"_t": 200, "ui": {"files": []}, "ket": "current"}, "dirty": ["notebook"]}
    assert out["downloadError"] == "nb.lost.copyFailed"
    assert out["refused_copy_kept"] == {"calls": [], "dirty": [], "notice": []}, "the engine refused, the copy is there: silent"
    assert out["refused_copy_dropped"] == {"calls": ["add:beforeunload"], "dirty": ["notebook"], "notice": ["nb-lost"]}, "a copy the browser dropped later counts as lost"
