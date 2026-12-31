"""tools/release_auto.py: the next step of a release on recorded facts, what each step does (with a GitHub that only records), the switch words, and a bump of a copy
of the real version files."""
import datetime as dt
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

import pytest
import yaml

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import gate_release  # noqa: E402
import release_auto as ra  # noqa: E402
import release_bump as rb  # noqa: E402
import versione  # noqa: E402

NOW = "2026-12-15T21:00:00Z"      # 22:00 in Rome
C, MAIN, HEAD = "c" * 40, "a" * 40, "e" * 40


def changes(fixed=12, added=0, version="4.5.7"):
    return {"version": version, "sections": {"Added": ["x"] * added, "Changed": [], "Fixed": ["x"] * fixed}}


def night(conclusion="success", created="2026-12-15T08:40:00Z", n=70):
    return {"id": n, "status": "completed", "conclusion": conclusion, "created_at": created, "url": f"https://x/runs/{n}", "sha": C}


def again(conclusion="success", created="2026-12-15T12:00:00Z", n=71, of=70, status="completed"):
    return {**night(conclusion, created, n), "status": status, "sha": HEAD, "of": of}


def issue(state="open", key=None, closed="2026-12-15T10:00:00Z", reason="completed", number=5):
    return {"number": number, "title": "t", "state": state, "closed_at": closed if state == "closed" else None, "reason": reason if state == "closed" else None, "key": key}


def branch(version="4.5.7", date="2026-12-15T20:00:00Z", **runs):
    """`runs`: conclusion of a check by the name of its file without `.yml` and with `_`; "going" = still running, None = never started. The others are green."""
    out = {}
    for name in ra.CHECKS:
        c = runs.get(name[:-4].replace("-", "_"), "success")
        if c:
            out[name] = {"status": "in_progress" if c == "going" else "completed", "conclusion": None if c == "going" else c, "url": f"https://x/{name}"}
    return {"version": version, "sha": HEAD, "date": date, "runs": out}


def facts(**over):
    f = {"now": NOW, "switch_file": "on\n", "switch_var": "", "main_sha": MAIN, "last": {"tag": "v4.5.6", "published_at": "2026-12-14T21:30:00Z"}, "landed": True,
         "branches": [], "stops": [], "night": night(), "reds": [], "product": {MAIN: [], HEAD: []}, "changelog": changes()}
    return f | over


def test_a_tested_commit_and_enough_changes_open_a_release():
    s = ra.decide(facts())
    assert (s["do"], s["version"], s["sha"]) == ("open", "4.5.7", C)


@pytest.mark.parametrize("over, words", [
    ({"switch_file": "off\n"}, "switched off by docs/release/AUTO"),
    ({"switch_var": "off"}, "variable MZLAB_RELEASE_AUTO"),
    ({"switch_file": "pause-until 2026-12-15\n"}, "paused"),
    ({"switch_file": "maybe\n"}, "expected on, off"),
    ({"landed": False}, "no section 4.5.6"),
    ({"night": None}, "no finished night"),
    ({"night": night(created="2026-12-14T02:17:00Z")}, "h old"),
    ({"stops": [issue()]}, "held by #5"),
    ({"candidate_has_last": False}, "older than the changelog of 4.5.6"),
    ({"last": {"tag": "v4.5.6", "published_at": "2026-12-15T09:00:00Z"}}, "one release a day"),
    ({"changelog": None}, "nothing new"),
    ({"changelog": changes(fixed=0)}, "nothing new"),
    ({"changelog": changes(fixed=9)}, "9 changes since 4.5.6"),
    ({"now": "2026-12-15T17:30:00Z"}, "ready to start"),
])
def test_every_wait_says_why(over, words):
    s = ra.decide(facts(**over))
    assert s["do"] == "nothing" and words in s["reason"]


def test_one_change_goes_out_after_three_days():
    old = {"tag": "v4.5.6", "published_at": "2026-12-12T20:00:00Z"}
    assert ra.decide(facts(changelog=changes(fixed=1), last=old))["do"] == "open"


def test_a_small_minor_goes_by_itself_and_a_large_one_waits_for_its_checklist():
    assert ra.decide(facts(changelog=changes(added=ra.SMALL_MINOR, version="4.6.0")))["do"] == "open"
    large = changes(added=ra.SMALL_MINOR + 1, version="4.6.0")
    s = ra.decide(facts(changelog=large))
    assert s["do"] == "stop" and "CHECKLIST-v4.6.0.md" in s["body"]
    assert ra.decide(facts(changelog=large, checklist_ready=True))["do"] == "open"
    assert ra.decide(facts(changelog=large, stops=[issue("closed", s["key"], reason="not_planned")]))["do"] == "nothing"      # told once
    assert ra.SMALL_MINOR == gate_release.SMALL_MINOR


def test_a_red_night_needs_its_cause_and_a_green_second_run():
    red = {"night": night("failure")}
    s = ra.decide(facts(**red))
    assert (s["do"], s["key"]) == ("stop", "night:70") and "https://x/runs/70" in s["body"] and "<!-- release-auto night:70 -->" in s["body"]
    assert ra.decide(facts(**red, stops=[issue(key="night:70")]))["do"] == "nothing"
    told = {**red, "stops": [issue("closed", "night:70")]}
    s = ra.decide(facts(**told))
    assert (s["do"], s["key"], s["sha"]) == ("reds", "70", MAIN)
    assert ra.decide(facts(**told, reds=[again(None, status="in_progress")]))["do"] == "nothing"
    s = ra.decide(facts(**told, reds=[again()]))
    assert (s["do"], s["sha"]) == ("open", HEAD)
    s = ra.decide(facts(**told, reds=[again("failure")]))
    assert (s["do"], s["key"]) == ("stop", "night:71")
    both = [issue("closed", "night:70"), issue("closed", "night:71", "2026-12-15T13:00:00Z", number=6)]
    assert ra.decide(facts(**red, reds=[again("failure")], stops=both))["do"] == "reds"
    assert ra.decide(facts(**red, reds=[again(created="2026-12-15T14:00:00Z", n=72), again("failure")], stops=both))["sha"] == HEAD


def test_red_tests_alone_prove_nothing_when_the_product_changed():
    """A version went out on a commit that no whole night had seen: only the red tests of an older night had run on it."""
    told = {"night": night("failure"), "stops": [issue("closed", "night:70")]}
    other = {MAIN: ["mzlab/web/tabs.js"], HEAD: ["mzlab/web/tabs.js"]}
    for over in ({"reds": [again()]}, {"reds": []}, {"reds": [again()], "product": {}}):
        s = ra.decide(facts(**{"product": other, **told, **over}))
        assert (s["do"], s["sha"]) == ("night", MAIN), over
    s = ra.decide(facts(**told, product=other, night_going="https://x/runs/80"))
    assert s["do"] == "nothing" and "https://x/runs/80" in s["reason"]
    s = ra.decide(facts(**told, product=other, now="2026-12-15T17:30:00Z"))
    assert s["do"] == "nothing" and "20:00" in s["reason"]
    assert ra.decide(facts(stops=[issue("closed")], product=other))["do"] == "night"      # green, then a defect was corrected
    assert ra.decide(facts(product=other))["sha"] == C      # the commit of a green night needs nothing more


def test_what_counts_as_the_product(monkeypatch):
    def answer(*names, status="ahead"):
        monkeypatch.setattr(ra, "api", lambda path: {"status": status, "files": [{"filename": n} for n in names]})
        return ra.product_changes("o/r", C, HEAD)
    assert answer("tests/test_x.py", "tests_e2e/e2e_x.py", "docs/agenti/x.md", "docs/release/AUTO", "crates/mzlab-core/tests/x.rs", "crates/mzlab-cli/src/flow_level_tests.rs", "CHANGELOG.md") == []
    for n in ("mzlab/web/tabs.js", "crates/mzlab-core/src/lib.rs", "Cargo.lock", "tools/build_site.py", ".github/workflows/release.yml", "docs/users/x.md"):
        assert answer(n, "tests/test_x.py") == [n]
    assert answer(*[f"tests/test_{i}.py" for i in range(ra.COMPARE_MAX)])      # cut: unknown is a change
    assert answer(status="diverged")
    assert ra.product_changes("o/r", C, C) == []


def test_after_a_defect_is_corrected_the_release_starts_from_newer_code():
    solved = [issue("closed")]
    assert ra.decide(facts(stops=solved))["sha"] == MAIN
    assert ra.decide(facts(stops=[issue("closed", reason="not_planned")]))["sha"] == C
    assert ra.decide(facts(stops=[issue("closed", closed="2026-12-15T07:00:00Z")]))["sha"] == C      # the night came later
    assert ra.decide(facts(branches=[branch()], stops=[issue("closed", closed="2026-12-15T20:30:00Z")]))["do"] == "drop"


def test_the_open_branch_waits_starts_publishes_or_stops():
    assert ra.decide(facts(branches=[branch()]))["do"] == "publish"
    assert ra.decide(facts(branches=[branch(desktop="going")]))["do"] == "nothing"
    s = ra.decide(facts(branches=[branch(rust=None)]))
    assert (s["do"], s["workflows"]) == ("start", ["rust.yml"])
    assert ra.decide(facts(branches=[branch(rust=None, date="2026-12-15T20:50:00Z")]))["do"] == "nothing"      # GitHub may still be starting it
    assert "ready, held by #5" in ra.decide(facts(branches=[branch()], stops=[issue()]))["reason"]
    s = ra.decide(facts(branches=[branch(release="failure", rust="going")]))
    assert s["do"] == "stop" and "https://x/release.yml" in s["body"] and s["version"] == "4.5.7"
    assert ra.decide(facts(branches=[branch(release="failure")], stops=[issue(key=s["key"])]))["do"] == "nothing"
    closed = issue("closed", s["key"], closed="2026-12-15T19:00:00Z")
    assert ra.decide(facts(branches=[branch(release="failure")], stops=[closed]))["do"] == "drop"


def test_a_rerun_that_turned_green_keeps_the_branch():
    key = f"release:4.5.7:{HEAD[:12]}"
    assert ra.decide(facts(branches=[branch()], stops=[issue("closed", key, closed="2026-12-15T20:40:00Z")]))["do"] == "publish"


def test_a_published_version_comes_back_to_main_then_its_branch_goes():
    out = {"last": {"tag": "v4.5.7", "published_at": "2026-12-15T20:30:00Z"}, "branches": [branch()]}
    assert ra.decide(facts(**out, landed=False))["do"] == "land"
    late = {**out, "last": {"tag": "v4.5.7", "published_at": "2026-12-15T12:00:00Z"}, "landed": False}
    s = ra.decide(facts(**late))
    assert (s["do"], s["key"]) == ("stop", "land:4.5.7")
    assert ra.decide(facts(**late, stops=[issue(key="land:4.5.7")]))["do"] == "land"      # goes on trying
    assert ra.decide(facts(**out))["do"] == "clean"


class GitHub:
    """Records what is written; `table`: start of the path -> answer of a read."""

    def __init__(self, monkeypatch, **table):
        self.table, self.sent = table, []
        monkeypatch.setattr(ra, "api", self)

    def __call__(self, path, method="GET", body=None):
        if method == "GET":
            return next(v for k, v in self.table.items() if f"/{k}" in path)
        self.sent.append((method, path.removeprefix(f"repos/{ra.REPO}/"), body))
        return {"number": 9}

    def started(self):
        return {p.split("/")[2]: (b["ref"], b["inputs"]) for m, p, b in self.sent if p.endswith("/dispatches")}


def test_open_starts_every_check_and_a_draft_only(monkeypatch):
    hub = GitHub(monkeypatch)
    monkeypatch.setattr(ra, "cut", lambda sha, version, branch: HEAD)
    ra.act(ra.decide(facts()))
    runs = hub.started()
    assert set(runs) == set(ra.CHECKS) and {ref for ref, _ in runs.values()} == {"release/4.5.7"}
    assert runs["release.yml"][1] == {"versione": "4.5.7", "conferma": "4.5.7", "pubblica": "false"} and runs["test.yml"][1] == {}


def test_a_version_that_cannot_be_written_says_so_in_an_issue(monkeypatch):
    hub = GitHub(monkeypatch)

    def cut(*a):
        raise ra.Refused("FAIL README of every crate")
    monkeypatch.setattr(ra, "cut", cut)
    ra.act(ra.decide(facts()))
    assert not hub.started() and "FAIL README" in hub.sent[-1][2]["body"] and hub.sent[-1][2]["labels"] == [ra.LABEL]


def test_publish_takes_only_the_draft_of_the_checked_commit(monkeypatch):
    step = ra.decide(facts(branches=[branch()]))
    draft = {"id": 3, "tag_name": "v4.5.7", "draft": True, "target_commitish": HEAD}
    hub = GitHub(monkeypatch, releases=[draft], pulls=[])
    ra.act(step)
    assert hub.sent[0] == ("PATCH", "releases/3", {"draft": False, "make_latest": "true"})
    assert hub.started() == {"pages.yml": ("main", {}), "store.yml": ("v4.5.7", {"versione": "4.5.7"}), "packaging.yml": ("v4.5.7", {"tag": "v4.5.7"}), "swh.yml": ("v4.5.7", {"dry_run": "false"})}
    # the way back to main opens with the release, not at the next run
    back = [body for method, path, body in hub.sent if path == "pulls"]
    assert [(b["head"], b["base"]) for b in back] == [("release/4.5.7", "main")]
    for wrong in ([], [draft | {"target_commitish": C}], [draft | {"draft": False}]):
        hub = GitHub(monkeypatch, releases=wrong)
        with pytest.raises(ra.Refused):
            ra.act(step)
        assert not hub.sent


def test_land_merges_only_the_checked_commit_and_a_stop_carries_the_label(monkeypatch):
    out = {"last": {"tag": "v4.5.7", "published_at": "2026-12-15T20:30:00Z"}, "branches": [branch()], "landed": False}
    hub = GitHub(monkeypatch, pulls=[])
    ra.act(ra.decide(facts(**out)))
    assert hub.sent[0][2]["head"] == "release/4.5.7" and hub.sent[1][1] == "pulls/9/merge" and hub.sent[1][2]["sha"] == HEAD
    hub = GitHub(monkeypatch)
    ra.act(ra.decide(facts(night=night("failure"))))
    assert hub.sent[-1][1] == "issues" and hub.sent[-1][2]["labels"] == [ra.LABEL]


def test_the_workflows_a_release_starts_take_those_inputs():
    """A renamed input or a removed manual start would be seen only on the night of a release."""
    for name, inputs in {"test.yml": [], "rust.yml": [], "sito-rust.yml": [], "desktop.yml": [], "release.yml": ["versione", "conferma", "pubblica"], "notte.yml": ["reds_of"],
                         "pages.yml": [], "store.yml": ["versione"], "packaging.yml": ["tag"], "swh.yml": ["dry_run"]}.items():
        on = yaml.safe_load((ROOT / ".github/workflows" / name).read_text(encoding="utf-8"))[True]
        have = (on["workflow_dispatch"] or {}).get("inputs", {})
        assert set(inputs) <= set(have), name
        assert not [k for k, v in have.items() if v.get("required") and k not in inputs], name
    release = yaml.safe_load((ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8"))["jobs"]
    assert "compare" in release["bozza"]["needs"]


def test_exit_codes_from_recorded_facts(tmp_path, capsys):
    p = tmp_path / "f.json"
    p.write_text(json.dumps(facts()), encoding="utf-8")
    assert ra.main(["--facts", str(p), "--json"]) == 0
    assert json.loads(capsys.readouterr().out)["version"] == "4.5.7"
    p.write_text(json.dumps(facts(changelog=None)), encoding="utf-8")
    assert ra.main(["--facts", str(p)]) == 3
    with pytest.raises(SystemExit) as e:
        ra.main(["--facts", str(p), "--act"])
    assert e.value.code == 2


def test_cut_pushes_one_commit_with_the_version_and_leaves_the_tree_alone(tmp_path, monkeypatch):
    """The real cut on a small repository with a bare remote: the branch is the tested commit plus one, main and the working tree do not move."""
    def git(*a, cwd):
        return subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@example.org", *a], cwd=cwd, check=True, capture_output=True, text=True).stdout.strip()
    far, here = tmp_path / "far.git", tmp_path / "here"
    git("init", "-q", "--bare", "-b", "main", str(far), cwd=tmp_path)
    git("init", "-q", "-b", "main", str(here), cwd=tmp_path)
    (here / "tools").mkdir()
    (here / "docs/release").mkdir(parents=True)
    (here / "tools/versione.py").write_text("")
    (here / "docs/release/AUTO").write_text("off")
    (here / "V").write_text("old")
    git("add", "-A", cwd=here)
    git("commit", "-q", "-m", "a", cwd=here)
    git("remote", "add", "origin", str(far), cwd=here)
    git("push", "-q", "origin", "main", cwd=here)
    tested = git("rev-parse", "HEAD", cwd=here)
    (here / "docs/release/CHECKLIST-v4.6.0.md").write_text("- [x] a")      # merged after the tested commit
    monkeypatch.setattr(ra, "ROOT", here)
    monkeypatch.setattr(ra, "write", lambda tree, new, date, source: (tree / "V").write_text(new))
    head = ra.cut(tested, "4.6.0", "release/4.6.0")
    assert git("rev-parse", "release/4.6.0", cwd=far) == head and git("rev-parse", f"{head}^", cwd=far) == tested == git("rev-parse", "main", cwd=far)
    assert git("show", "--name-only", "--format=%s", head, cwd=far).split() == ["Release", "4.6.0", "V", "docs/release/CHECKLIST-v4.6.0.md"]
    assert (here / "V").read_text() == "old" and len(git("worktree", "list", cwd=here).splitlines()) == 1


def test_a_pause_ends_the_day_after():
    assert ra.switch_state("pause-until 2026-12-13\n# comment\n", "", dt.date(2026, 12, 13))[0] is False
    assert ra.switch_state("pause-until 2026-12-13\n", "", dt.date(2026, 12, 14)) == (True, "on")
    assert ra.switch_state("", "", dt.date(2026, 12, 14)) == (True, "on")


def test_the_committed_switch_is_valid():
    text = (ROOT / "docs/release/AUTO").read_text(encoding="utf-8")
    assert "expected on, off" not in ra.switch_state(text, "", dt.date(2030, 1, 1))[1]


def test_bump_rewrites_every_version_file_once(tmp_path):
    files = [f for f, _ in rb.PATTERNS] + [".zenodo.json", "Cargo.lock"]
    for f in set(files):
        (tmp_path / f).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(ROOT / f, tmp_path / f)
    old = versione.versioni(tmp_path)["Cargo.toml"]
    lock_before = (tmp_path / "Cargo.lock").read_text(encoding="utf-8")
    changed = rb.bump(tmp_path, old, "9.9.9", "2030-01-02")
    assert "Cargo.lock" in changed and "mzlab/web/lr.js" in changed
    assert versione.controlla(tmp_path, "v9.9.9") == []
    for f, _ in rb.PATTERNS:
        assert "9.9.9" in (tmp_path / f).read_text(encoding="utf-8"), f
    assert 'window.MZLAB_BUILD = "9.9.9+dev"' in (tmp_path / "mzlab/web/version.js").read_text(encoding="utf-8")
    assert 'date-released: "2030-01-02"' in (tmp_path / "CITATION.cff").read_text(encoding="utf-8")
    lock = (tmp_path / "Cargo.lock").read_text(encoding="utf-8")
    # only workspace crates move: every registry crate keeps its bytes
    assert lock.count('version = "9.9.9"') == len(re.findall(rb.LOCK.format(v=re.escape(old)), lock_before)) > 10
    assert 'source = "registry' in lock and lock.count("source = ") == lock_before.count("source = ")
    with pytest.raises(ValueError):
        rb.bump(tmp_path, old, "9.9.10", "2030-01-02")  # the old version is gone: no silent half bump
