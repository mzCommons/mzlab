"""tools/ci_night_plan.py: the whole night, some e2e by name, or only the reds of a past run, read from the logs of its jobs."""
import json
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import ci_night_plan as c  # noqa: E402

T = "2026-12-01T00:00:00.0000000Z "


def job(name, conclusion="failure", i=1):
    return {"id": i, "name": name, "conclusion": conclusion}


def plan(jobs, log=""):
    return c.reds(jobs, lambda j: "".join(T + x + "\n" for x in (log if isinstance(log, str) else log[j["id"]]).splitlines()))


def test_the_whole_night_has_every_part_once():
    p = c.full()
    for o, n in c.PARTS.items():
        for v in {x["python"] for x in p["pytest"] if x["os"] == o}:
            assert [x["part"] for x in p["pytest"] if (x["os"], x["python"]) == (o, v)] == [f"{k}/{n}" for k in range(1, n + 1)]
    assert {x["browser"] for x in p["browser"]} == {"firefox", "webkit", "chromium"}
    assert [x["part"] for x in p["completa"]] == [f"{k}/5" for k in range(1, 6)]


def test_named_tests_run_on_every_browser_and_on_the_complete_site():
    p = c.named(" e2e_b.py, e2e_a")
    assert p["pytest"] == [] and {x["only"] for x in p["browser"] + p["completa"]} == {"e2e_a,e2e_b"}
    for bad in ("", "x", "e2e_a;ls", "$(e2e)"):
        with pytest.raises(SystemExit):
            c.named(bad)


def test_a_named_test_that_needs_an_optional_module_runs_only_on_the_complete_site():
    p = c.named("e2e_disegno_sottostruttura")
    assert p["browser"] == [] and p["completa"] == [{"part": "named", "only": "e2e_disegno_sottostruttura"}]
    p = c.named("e2e_disegno_sottostruttura,e2e_a")
    assert {x["only"] for x in p["browser"]} == {"e2e_a"} and p["completa"][0]["only"] == "e2e_a,e2e_disegno_sottostruttura"


def test_the_red_e2e_of_all_the_parts_go_in_one_job():
    p = plan([job("completa (1/5)", i=1), job("completa (3/5)", i=2), job("completa (4/5)", "success", 3)],
             {1: "- OK   e2e_ok   3 s\n- FAIL e2e_b   12 s  passed alone\n- FAIL e2e_a   9 s", 2: "- FAIL e2e_b   12 s\n- KNOWN e2e_k"})
    assert p == {"pytest": [], "browser": [], "completa": [{"part": "reds", "only": "e2e_a,e2e_b"}]}


def test_a_job_whose_reds_are_not_known_runs_whole():
    p = plan([job("completa (2/5)", "cancelled"), job("completa (1/5)"), job("pytest (macos-latest, 3.11, a)", "cancelled"), job("pytest (windows-latest, 3.14, 2/3)", "timed_out"),
              job("browser (macos-latest, webkit)", "cancelled")], "- FAIL syntax   1 s\n- FAIL e2e_a   1 s")
    assert p["completa"] == [{"part": "2/5", "only": ""}, {"part": "1/5", "only": ""}]
    assert [(x["part"], x["tests"]) for x in p["pytest"]] == [("1/2", "tests"), ("2/3", "tests")]
    assert p["browser"] == [{"os": "macos-latest", "browser": "webkit", "only": ""}]


def test_red_unit_tests_run_by_file():
    p = plan([job("pytest (windows-latest, 3.11, 1/3)"), job("sito (core)")], "FAILED tests/test_b.py::t[a b] - x\nFAILED tests/test_b.py::u\nERROR tests/test_a.py::v\n x FAILED tests/test_no.py::t")
    assert p["pytest"] == [{"os": "windows-latest", "python": "3.11", "part": "1/1", "tests": "tests/test_a.py tests/test_b.py"}]


def test_the_readers_are_compared_every_whole_night_and_again_after_a_red():
    assert c.full()["compare"] and "compare" not in c.named("e2e_a")
    assert plan([job("readers against the last version")])["compare"]
    assert "compare" not in plan([job("readers against the last version", "success"), job("completa (1/5)")])
    text = (ROOT / ".github/workflows/notte.yml").read_text(encoding="utf-8")
    assert f"name: {c.COMPARE}\n" in text and "release_compare.py run" in text


def test_the_outputs_and_the_refusals(tmp_path, monkeypatch):
    out = tmp_path / "o"
    monkeypatch.setenv("GITHUB_OUTPUT", str(out))
    monkeypatch.setenv("SOLO", "e2e_a")
    monkeypatch.setenv("REDS_OF", "")
    assert c.main() == 0
    got = dict(x.split("=", 1) for x in out.read_text().splitlines())
    assert got["pytest"] == "" and json.loads(got["completa"]) == {"include": [{"part": "named", "only": "e2e_a"}]}
    monkeypatch.setenv("REDS_OF", "7")
    with pytest.raises(SystemExit):          # both
        c.main()
    monkeypatch.setenv("SOLO", "")
    monkeypatch.setattr(c, "of_run", lambda run: {"pytest": [], "browser": [], "completa": []})
    with pytest.raises(SystemExit, match="no red job"):
        c.main()


def test_the_workflow_takes_its_matrices_from_the_plan():
    y = (ROOT / ".github/workflows/notte.yml").read_text(encoding="utf-8")
    for k in ("pytest", "browser", "completa"):
        assert f"fromJSON(needs.plan.outputs.{k})" in y and f"needs.plan.outputs.{k} != ''" in y
    assert "${{ inputs.reds_of }}" in y and "REDS_OF: ${{ inputs.reds_of }}" in y


def test_the_browsers_of_the_night_take_the_site_of_the_job_sito():
    """Each built every .wasm again and Windows, from an empty cache, passed its time limit; a red `sito` must not hide their own reds."""
    import yaml
    jobs = yaml.safe_load((ROOT / ".github" / "workflows" / "notte.yml").read_text(encoding="utf-8"))["jobs"]
    for name in ("browser", "completa"):
        job = jobs[name]
        assert "sito" in job["needs"]
        assert any(str(s.get("uses", "")).startswith("actions/download-artifact@") and s["with"].get("pattern") == "wasm-*" for s in job["steps"]), name
    assert "!cancelled()" in jobs["browser"]["if"] and "needs.sito" not in jobs["browser"]["if"]
    assert "outputs.browser" in jobs["sito"]["if"]      # a run of named browser tests needs the site too
