"""A red job of a pull request must turn a required check red (22 Dec 2026: 23 of 86 pull requests were merged in one night with a red check that was not required).
The gates of test.yml and sito-rust.yml are run here as the shell runs them; tools/ci_other_run.py stands for desktop.yml."""
import re
import subprocess
import sys
from pathlib import Path

import pytest
import yaml

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import ci_other_run as c  # noqa: E402


SHA = "a" * 40


def jobs(name):
    return yaml.safe_load((ROOT / ".github/workflows" / name).read_text(encoding="utf-8"))["jobs"]


def gate(job, results, outputs=None):
    """Runs the first step of the gate `job` with the results of its `needs`; every need must be read, or a red of it would pass."""
    step, env = job["steps"][0], {}
    def fill(text):
        def value(m):
            need, what = m.group(1), m.group(2)
            assert need in job["needs"], f"{need} is read but not in needs"
            return results[need] if what == "result" else (outputs or {}).get(what.removeprefix("outputs."), "")
        return re.sub(r"\$\{\{ needs\.([\w-]+)\.([\w.]+) \}\}", value, text)
    env = {k: fill(str(v)) for k, v in step.get("env", {}).items()}
    return subprocess.run(["bash", "-e", "-c", fill(step["run"])], env={"PATH": "/usr/bin:/bin", **env}, capture_output=True).returncode == 0


@pytest.mark.skipif(sys.platform == "win32", reason="the gates run on Linux runners")
@pytest.mark.parametrize("changed, green", [("success", True), ("skipped", True), ("failure", False), ("cancelled", False)])
def test_a_red_e2e_of_the_changed_files_turns_the_required_browser_check_red(changed, green):
    job = jobs("test.yml")["browser"]
    base = {"browser-site": "success", "browser-shard": "success"}
    assert gate(job, {**base, "e2e-cambiati": changed}) is green
    assert not gate(job, {**base, "browser-shard": "failure", "e2e-cambiati": "success"})
    assert gate(job, {"browser-site": "success", "browser-shard": "skipped", "e2e-cambiati": "skipped"}, {"doc": "doc"})


@pytest.mark.skipif(sys.platform == "win32", reason="the gates run on Linux runners")
def test_a_red_sito_e2e_turns_the_required_sito_wasm_check_red():
    job = jobs("sito-rust.yml")["sito-wasm"]
    builds = ["sito-wasm-core", "sito-wasm-feat-a", "sito-wasm-feat-b"]
    ok = {"sito-changes": "success", **dict.fromkeys(builds, "success"), "sito-e2e": "success"}
    assert gate(job, ok, {"run": "true"})
    for bad in ("failure", "cancelled", "skipped"):
        assert not gate(job, {**ok, "sito-e2e": bad}, {"run": "true"})
    assert gate(job, {"sito-changes": "success", **dict.fromkeys([*builds, "sito-e2e"], "skipped")}, {"run": "false"})
    assert not gate(job, ok, {"run": ""})


def test_the_browser_check_waits_for_the_desktop_run_of_a_pull_request():
    step = [s for s in jobs("test.yml")["browser"]["steps"] if "ci_other_run.py desktop.yml" in s.get("run", "")]
    assert len(step) == 1 and "pull_request" in step[0]["if"] and "continue-on-error" not in step[0]


def fake(*answers):
    """One list of runs (status, conclusion) per question, the last one repeated."""
    left = list(answers)
    def get(path):
        assert "head_sha=" + SHA in path and "event=pull_request" in path
        now = left.pop(0) if len(left) > 1 else left[0]
        if isinstance(now, Exception):
            raise now
        return {"workflow_runs": [{"id": i, "head_sha": SHA, "status": s, "conclusion": e} for i, (s, e) in enumerate(now)]}
    return get


def test_it_waits_for_the_end_and_reads_the_newest_run():
    slept = []
    assert c.wait("w.yml", SHA, fake([], OSError("502"), [("in_progress", None)], [("completed", "failure"), ("completed", "success")]), slept.append)
    assert len(slept) == 3
    assert not c.wait("w.yml", SHA, fake([("completed", "success"), ("completed", "failure")]), slept.append)
    assert not c.wait("w.yml", SHA, fake([("completed", "cancelled")]), slept.append)


def test_no_run_or_no_end_is_red():
    slept = []
    assert not c.wait("w.yml", SHA, fake([]), slept.append)
    assert sum(slept) == c.GRACE
    slept.clear()
    assert not c.wait("w.yml", SHA, fake([("in_progress", None)]), slept.append)
    assert sum(slept) == c.LIMIT
