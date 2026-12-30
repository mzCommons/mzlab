"""tools/ci_union.py: the pull requests that are ready, tested together with the main of now, on real git repositories and an invented GitHub."""
import json
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import ci_union as u  # noqa: E402

YML = (ROOT / ".github/workflows/union.yml").read_text(encoding="utf-8")


def node(n, checks, *, draft=False, mergeable="MERGEABLE", union=None):
    ctx = [{"__typename": "CheckRun", "name": k, "status": "COMPLETED" if v else "IN_PROGRESS", "conclusion": v, "startedAt": t} for k, v, t in checks]
    if union:
        ctx.append({"__typename": "StatusContext", "context": "union", "state": union[0], "description": union[1], "createdAt": "2026-01-01T00:00:00Z"})
    return {"number": n, "isDraft": draft, "mergeable": mergeable, "headRefOid": f"{n:040d}", "autoMergeRequest": None,
            "commits": {"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": ctx}}}}]}}


OK = [("a", "SUCCESS", "1"), ("b", "SKIPPED", "1")]


def test_ready_needs_every_required_check_and_reads_the_newest_run():
    nodes = [node(1, OK), node(2, OK[:1]), node(3, [("a", "FAILURE", "1"), OK[1]]), node(4, [("a", None, "1"), OK[1]]), node(5, OK, draft=True),
             node(6, OK, mergeable="CONFLICTING"), node(4827, OK), node(7, [("a", "CANCELLED", "1"), *OK[1:], ("a", "SUCCESS", "2")]),
             node(8, [("a", "SUCCESS", "1"), *OK[1:], ("a", "FAILURE", "2")]), node(9, [*OK, ("not required", "FAILURE", "1")])]
    assert [p["n"] for p in u.ready(nodes, {"a", "b"})] == [1, 7, 9]
    assert u.ready(nodes, set()) == []          # an unreadable list of required checks makes nothing ready


def picked(*nodes, main="f" * 40):
    return [p["n"] for p in u.choose(u.ready(list(nodes), {"a", "b"}), main)]


def test_choose_splits_a_red_batch_and_tries_a_red_one_alone_only_on_a_new_main():
    assert picked(*[node(n, OK) for n in range(1, 12)]) == list(range(1, u.MAX + 1))
    marked = [node(n, OK, union=("PENDING", "split 2: red with main")) for n in (1, 2, 3, 4)]
    assert picked(*marked, node(5, OK)) == [1, 2]
    assert picked(*marked[:1], node(5, OK, union=("PENDING", "split 0: red"))) == [1]
    bad = node(6, OK, union=("FAILURE", "red with main ffffffff, alone in the round"))
    assert picked(bad, node(7, OK)) == [7]
    assert picked(bad) == []
    assert picked(bad, main="e" * 40) == [6]


def test_it_does_nothing_until_union_is_required(monkeypatch, tmp_path, capsys):
    monkeypatch.setattr(u, "open_prs", lambda: [node(1, OK)])
    monkeypatch.setattr(u, "required", lambda: {"a", "b"})
    monkeypatch.setenv("GITHUB_OUTPUT", str(tmp_path / "out"))
    monkeypatch.chdir(ROOT)
    u.main(["pick", "--prs", ""])
    assert "count=0\n" in (tmp_path / "out").read_text() and "not a required check" in capsys.readouterr().out


def git(d, *a):
    return subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *a], cwd=d, check=True, capture_output=True, text=True).stdout.strip()


@pytest.fixture
def repos(tmp_path):
    """origin with three branches from an old main: `use` and `field` are fine alone and break together, `clash` conflicts with `use`; main moved on since."""
    o = tmp_path / "origin"
    o.mkdir()
    git(o, "init", "-q", "-b", "main")
    git(o, "config", "uploadpack.allowAnySHA1InWant", "true")
    git(o, "config", "uploadpack.allowFilter", "true")
    (o / "lib.py").write_text("def entry(name):\n    return name\n")
    (o / "calls.py").write_text("from lib import entry\n")
    git(o, "add", ".")
    git(o, "commit", "-qm", "0")
    heads = {}
    for name, file, text in (("use", "calls.py", 'from lib import entry\nentry("x")\n'), ("field", "lib.py", "def entry(name, terms):\n    return name, terms\n"),
                             ("clash", "calls.py", "from lib import entry as e\n")):
        git(o, "checkout", "-q", "-b", name, "main")
        (o / file).write_text(text)
        git(o, "commit", "-qam", name)
        heads[name] = git(o, "rev-parse", "HEAD")
    git(o, "checkout", "-q", "main")
    (o / "new.txt").write_text("main moved\n")
    git(o, "add", ".")
    git(o, "commit", "-qm", "1")
    return o, heads


def clone(o, d):
    subprocess.run(["git", "clone", "-q", "--depth=1", f"file://{o}", str(d)], check=True, capture_output=True)
    git(d, "config", "user.name", "t")
    git(d, "config", "user.email", "t@t")
    return d


def test_union_holds_what_is_red_only_together(repos, tmp_path, monkeypatch, capsys):
    o, heads = repos
    nodes = [node(i, OK) | {"headRefOid": heads[k]} for i, k in enumerate(("use", "clash", "field"), 1)]
    monkeypatch.setattr(u, "open_prs", lambda: nodes)
    monkeypatch.setattr(u, "required", lambda: {"a", "b", "union"})
    monkeypatch.setenv("RUNNER_TEMP", str(tmp_path))
    monkeypatch.setenv("GITHUB_OUTPUT", str(tmp_path / "out"))
    monkeypatch.chdir(clone(o, tmp_path / "base"))
    u.main(["pick", "--prs", ""])
    out = dict(line.split("=", 1) for line in (tmp_path / "out").read_text().splitlines())
    assert [p["n"] for p in json.loads(out["prs"])] == [1, 3] and out["count"] == "2" and out["more"] == "true"
    assert "#2: conflict" in capsys.readouterr().out
    # another machine: main without history, plus the patch
    d = clone(o, tmp_path / "check")
    monkeypatch.chdir(d)
    u.main(["apply", str(tmp_path / "union.patch")])
    assert git(d, "rev-parse", "HEAD^") == out["base"] and git(d, "status", "--porcelain") == ""
    assert (d / "new.txt").exists()
    r = subprocess.run([sys.executable, "calls.py"], cwd=d, capture_output=True, text=True)
    assert "missing 1 required positional argument" in r.stderr


@pytest.fixture
def github(monkeypatch):
    """main and the statuses it was given; auto-merge answers a green status as GitHub does."""
    g = {"main": "base", "status": [], "comments": 0, "merges": True, "old": ""}
    monkeypatch.setenv("GITHUB_REPOSITORY", "o/r")
    monkeypatch.setenv("RUN_URL", "https://example.org/run")
    monkeypatch.setattr(u, "head", lambda: g["main"])
    monkeypatch.setattr(u, "status", lambda p, s, t: g["status"].append((p["n"], s, t)))
    monkeypatch.setattr(u.subprocess, "run", lambda *a, **k: None)

    def merged(p):
        if g["merges"]:
            g["main"] = f"m{p['n']}"
        return g["main"] if g["merges"] else ""

    def sh(*a, **k):
        if "/comments" in a[2]:
            g["comments"] += 1
        return g["old"]
    monkeypatch.setattr(u, "merged", merged)
    monkeypatch.setattr(u, "sh", sh)
    return g


PRS = [{"n": n, "sha": f"{n}"} for n in (1, 2, 3)]


def states(g):
    return [(n, s) for n, s, _ in g["status"]]


def test_a_green_batch_merges_one_after_the_other(github):
    u.green(PRS, "base")
    assert states(github) == [(1, "success"), (2, "success"), (3, "success")]


def test_nothing_is_called_green_on_a_main_it_was_not_tested_with(github):
    u.green(PRS, "older")
    assert github["status"] == []
    github["merges"] = False          # GitHub did not merge the first: the others were tested with it
    u.green(PRS, "base")
    assert states(github) == [(1, "success"), (1, "pending")]


def test_a_red_batch_is_split_and_a_red_one_alone_is_told_once(github):
    u.red(PRS, "base")
    assert states(github) == [(1, "pending"), (2, "pending"), (3, "pending")] and all(t.startswith("split 1:") for *_, t in github["status"])
    assert github["comments"] == 0
    u.red(PRS[:1], "f" * 40)
    assert github["status"][-1][1] == "failure" and "main ffffffff" in github["status"][-1][2] and github["comments"] == 1
    github["old"] = "failure"
    u.red(PRS[:1], "f" * 40)
    assert github["comments"] == 1


def test_the_code_of_a_pull_request_runs_without_a_write_token():
    check = YML.split("\n  check:", 1)[1].split("\n  finish:", 1)[0]
    assert "permissions:" not in check and "github.token" not in check and check.count("persist-credentials: false") == check.count("actions/checkout@")
    assert YML.split("\njobs:")[0].count("permissions:\n  contents: read\n") == 1
    finish = YML.split("\n  finish:", 1)[1]
    assert "union.patch" not in finish and "download-artifact" not in finish


def test_the_quick_checks_of_the_union():
    for tool in ("controlla.py", "indice.py --verify", "controlla_tsc.py", "ci_quick_tests.py --run", "controlla_rust.py", "wasm32-wasip1 -p mzlab-cli"):
        assert tool in YML, tool
    # the two .wasm near their tolerance are built and measured with the commands of the site
    site = (ROOT / ".github/workflows/sito-rust.yml").read_text(encoding="utf-8")
    for row in (r.strip() for r in YML.splitlines() if "tools/cargo_wasm.sh build" in r or "tools/wasm_opt.sh" in r):
        assert row in site, row
    # the filters of the shared totals still name the tests that hold them
    assert "--lib -- catalog llm_tools_tests::the_ cmd::mcp::tests_schema" in YML
    src = ROOT / "crates/mzlab-cli/src"
    for f, test in (("catalog_tests.rs", "the_whole_listing_is_compact_and_the_path_listing_is_full"), ("llm_tools_tests.rs", "the_catalog_a_provider_gets_is_short_and_has_no_union_at_the_root"),
                    ("cmd/mcp/tests_schema.rs", "the_tool_list_stays_under_100_kb")):
        assert f"fn {test}()" in (src / f).read_text(encoding="utf-8"), test
    names = {w: (ROOT / f".github/workflows/{w}.yml").read_text(encoding="utf-8").split("\nname: ", 1)[1].split("\n")[0].strip() for w in ("test", "rust", "sito-rust")}
    assert f"workflows: [{', '.join(names.values())}]" in YML
