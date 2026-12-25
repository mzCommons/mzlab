"""Two independent clones compete for a task without a shared filesystem."""
import subprocess
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import cloud_claims as c


def test_two_clones_cannot_both_start(tmp_path, monkeypatch):
    remote = tmp_path / "remote"
    subprocess.run(["git", "init", "--bare", "-q", str(remote)], check=True)
    a, b = tmp_path / "a", tmp_path / "b"
    for path in a, b:
        path.mkdir()
        monkeypatch.setattr(c, "ROOT", path)
        c.git("init", "-q")
        c.git("config", "user.name", "Test")
        c.git("config", "user.email", "test@example.org")
        c.git("remote", "add", "origin", str(remote))
    claims = {}
    c.reserve(claims, "X", "work", "Claude", ["src"], 4, {})
    c.publish(None, claims)
    head, stale = c.read()
    stale["X"]["checkout"] = c.checkout_id()
    monkeypatch.setattr(c, "ROOT", a)
    base, first = c.read()
    first["X"]["checkout"] = c.checkout_id()
    c.publish(base, first)
    monkeypatch.setattr(c, "ROOT", b)
    with pytest.raises(subprocess.CalledProcessError):
        c.publish(head, stale)
    _, latest = c.read()
    assert latest == first
    with pytest.raises(SystemExit):
        c.check(latest, "work", ["src/a"], c.checkout_id())


def test_exclusive_paths_and_expiry():
    claims = {}
    c.reserve(claims, "X", "x", "Claude", ["src/file"], 1, {})
    claims["X"]["checkout"] = "one"
    c.check(claims, "x", ["src/file"], "one")
    for path in ["src", "src/file", "src/file/sub"]:
        with pytest.raises(SystemExit):
            c.reserve(claims, "Y", "y", "Codex", [path], 1, {})
    c.reserve(claims, "Z", "z", "Codex", ["lib"], 1, {12: {"lib/a"}})  # open PR: warning only
    c.reserve(claims, "Y", "y", "Codex", ["src/file2"], 1, {})
    with pytest.raises(SystemExit):
        c.check(claims, "x", ["other"], "one")
    with pytest.raises(SystemExit):
        c.check(claims, "other", ["src/file"], "two")
    claims["X"]["expires"] = 0
    with pytest.raises(SystemExit):
        c.check(claims, "x", ["src/file"], "one")


def test_slots_count_tasks_not_agents(monkeypatch):
    monkeypatch.setenv("MZLAB_CLAIM_SLOTS", "13")
    claims = {}
    for i in range(3):
        c.reserve(claims, f"a{i}", f"a{i}", "Copilot", [f"a{i}"], 1, {})  # one agent, several tasks
    for i in range(9):
        c.reserve(claims, f"b{i}", f"b{i}", "Codex", [f"b{i}"], 1, {})
    with pytest.raises(SystemExit):
        c.reserve(claims, "d", "d", "Copilot", ["d"], 1, {})
    claims["a0"]["expires"] = 0  # expired leases free slots
    c.reserve(claims, "d", "d", "Copilot", ["d"], 1, {})


def test_default_slots_are_thirty_six(monkeypatch):
    monkeypatch.delenv("MZLAB_CLAIM_SLOTS", raising=False)
    claims = {}
    for i in range(36):
        c.reserve(claims, f"t{i}", f"t{i}", "Codex", [f"p{i}"], 1, {})
    with pytest.raises(SystemExit):
        c.reserve(claims, "x", "x", "Codex", ["px"], 1, {})


def test_last_ten_slots_are_for_codex(monkeypatch):
    monkeypatch.delenv("MZLAB_CLAIM_SLOTS", raising=False)
    claims = {}
    for i in range(26):
        c.reserve(claims, f"t{i}", f"t{i}", "Claude", [f"p{i}"], 1, {})
    with pytest.raises(SystemExit):  # the limit holds for the coordinator too
        c.reserve(claims, "x", "x", "Claude", ["px"], 1, {})
    for i in range(10):
        c.reserve(claims, f"c{i}", f"c{i}", "Codex", [f"q{i}"], 1, {})
    with pytest.raises(SystemExit):
        c.reserve(claims, "y", "y", "Codex", ["py"], 1, {})


def test_codex_claims_do_not_use_the_other_slots(monkeypatch):
    monkeypatch.delenv("MZLAB_CLAIM_SLOTS", raising=False)
    claims = {}
    for i in range(10):
        c.reserve(claims, f"c{i}", f"c{i}", "Codex", [f"q{i}"], 1, {})
    for i in range(26):  # Codex holding 10 does not shrink the 26 for the others
        c.reserve(claims, f"t{i}", f"t{i}", "Claude", [f"p{i}"], 1, {})


def test_mixed_push_checks_non_deleted_branch(monkeypatch):
    monkeypatch.setenv("MZLAB_CLOUD", "1")
    hook = Path(__file__).resolve().parents[1] / "tools/hook_pre_push.sh"
    zero = "0" * 40
    ref = f"(delete) {zero} refs/heads/old {zero}\nHEAD {zero[:-1]}1 refs/heads/wrong {zero}\n"
    r = subprocess.run(["sh", str(hook)], input=ref, text=True, capture_output=True, cwd=hook.parent)
    assert r.returncode != 0 and "assigned branch" in r.stderr


def test_own_branch_pr_is_skipped(monkeypatch):
    rows = [{"number": 1, "head": {"ref": "mine"}}, {"number": 2, "head": {"ref": "other"}}]
    monkeypatch.setattr(c.pr_queue, "pages", lambda url: rows if url.startswith("pulls?state") else [{"filename": "f" + url.split("/")[1]}])
    assert set(c.pr_queue.open_files("mine")) == {2}


def test_session_that_may_push_only_claude_branches_uses_the_second_store(tmp_path, monkeypatch):
    remote = tmp_path / "remote"
    subprocess.run(["git", "init", "--bare", "-q", str(remote)], check=True)
    hook = remote / "hooks" / "pre-receive"
    hook.write_text('#!/bin/sh\nwhile read old new ref; do [ "$ref" = refs/heads/agent-claims ] && { echo denied >&2; exit 1; }; done\nexit 0\n')
    hook.chmod(0o755)
    work = tmp_path / "w"
    work.mkdir()
    monkeypatch.setattr(c, "ROOT", work)
    c.git("init", "-q")
    c.git("config", "user.name", "Test")
    c.git("config", "user.email", "test@example.org")
    c.git("remote", "add", "origin", str(remote))
    claims = {}
    c.reserve(claims, "X", "claude/x", "Claude", ["src/a"], 4, {})
    c.publish(None, claims)
    heads, got = c.read()
    assert list(heads) == ["refs/heads/claude/agent-claims"] and got["X"]["_store"] == "refs/heads/claude/agent-claims"
    # the claim can be started and released in its own store, and its files stay reserved for others
    with pytest.raises(SystemExit):
        c.reserve(got, "Y", "y", "Codex", ["src/a/b"], 4, {})
    got["X"]["checkout"] = c.checkout_id()
    c.publish(heads, got)
    heads, got = c.read()
    assert got["X"]["checkout"] == c.checkout_id()
    del got["X"]
    c.publish(heads, got)
    assert c.read()[1] == {}


def test_prune_frees_only_merged_claims():
    claims = {}
    for t in "abc":
        c.reserve(claims, t, t, "Codex", [t], 1, {})
    claims["a"]["expires"] = 0  # expired alone keeps its path hold
    assert c.prune(claims, merged={"b"}) == ["b"]
    assert sorted(claims) == ["a", "c"]
    with pytest.raises(SystemExit):
        c.reserve(claims, "x", "x", "Codex", ["a"], 1, {})
    c.reserve(claims, "b", "b", "Codex", ["b"], 1, {})  # merged: path and slot are free


def test_merged_needs_a_merge_after_the_claim(monkeypatch):
    claims = {"a": dict(branch="a", created=1000), "old": dict(branch="old")}
    rows = {"a": [dict(state="closed", merged_at="2026-01-01T00:00:00Z")]}
    monkeypatch.setattr(c.pr_queue, "pages", lambda q: rows["a"] if "%3Aa" in q else [])
    assert c.merged_tasks(claims) == {"a"}  # old claim without created time is never judged
    claims["a"]["created"] = 2 ** 40  # claim made after that merge: not evidence
    assert c.merged_tasks(claims) == set()


def test_transact_rereads_and_reapplies_after_a_lost_race(monkeypatch):
    seen, pushes = [], []

    def fake_read():
        seen.append(1)
        return {}, {}

    def fake_publish(heads, claims):
        pushes.append(dict(claims))
        if len(pushes) == 1:
            raise subprocess.CalledProcessError(1, "git push", "", "! [rejected] (fetch first)")

    monkeypatch.setattr(c, "read", fake_read)
    monkeypatch.setattr(c, "publish", fake_publish)
    monkeypatch.setattr(c.time, "sleep", lambda s: None)
    c.transact(lambda claims: claims.update(x=1) or True)
    assert len(seen) == 2 and pushes == [{"x": 1}, {"x": 1}]  # second try re-applied on a fresh read


def test_transact_does_not_retry_other_push_errors(monkeypatch):
    monkeypatch.setattr(c, "read", lambda: ({}, {}))
    def denied(heads, claims):
        raise subprocess.CalledProcessError(1, "git push", "", "permission denied")
    monkeypatch.setattr(c, "publish", denied)
    with pytest.raises(subprocess.CalledProcessError):
        c.transact(lambda claims: True)


def test_stale_push_covers_server_side_ref_races():
    err = lambda text: subprocess.CalledProcessError(1, "git push", "", text)
    assert c.stale_push(err("! [remote rejected] x (cannot lock ref 'refs/heads/a': incorrect old value provided)"))
    assert c.stale_push(err("! [rejected] x (fetch first)"))
    assert not c.stale_push(err("permission denied"))


def test_describe_has_stable_keys_and_states():
    claims = {}
    c.reserve(claims, "a", "a", "Codex", ["a"], 1, {})
    c.reserve(claims, "b", "b", "Claude", ["b"], 1, {})
    claims["b"]["checkout"] = "w"
    claims["a"]["expires"] = 0
    rows = {r["task"]: r for r in c.describe(claims)}
    assert rows["a"]["state"] == "expired" and rows["a"]["expires_in"] < 0
    assert rows["b"]["state"] == "active" and rows["b"]["age"] >= 0
    assert set(rows["a"]) == {"task", "owner", "branch", "state", "paths", "store", "age", "seen_ago", "stale", "expires_in", "notes", "handoff_to"}


def test_stale_means_not_renewed_for_half_the_lease():
    claims = {}
    c.reserve(claims, "a", "a", "Codex", ["a"], 2, {})
    now = claims["a"]["seen"]
    row = lambda t: c.describe(claims, now=t)[0]
    assert not row(now + 3600)["stale"]  # exactly half
    assert row(now + 3601)["stale"]
    claims["a"]["seen"] = now + 3600  # a renewal resets the clock
    assert not row(now + 3601)["stale"]
    claims["a"]["expires"] = 0
    assert not row(now + 9999)["stale"] and row(now + 9999)["expires_in"] < 0
    assert c.describe({"a": dict(branch="a", owner="x", paths=[], expires=100)}, now=100.25)[0]["expires_in"] == -1


def test_renew_by_branch_is_a_heartbeat(monkeypatch):
    import argparse
    claims = {}
    c.reserve(claims, "a", "work", "Codex", ["a"], 1, {})
    claims["a"]["seen"] -= 100
    claims["a"]["checkout"] = "me"
    monkeypatch.setattr(c, "checkout_id", lambda: "me")
    parser = argparse.ArgumentParser()
    ns = lambda **kw: argparse.Namespace(**{"action": "renew", "task": None, "branch": "work", "hours": 4, **kw})
    assert c.act(ns(), parser, claims) is True
    assert claims["a"]["seen"] >= claims["a"]["created"] and claims["a"]["expires"] > claims["a"]["created"] + 3600
    monkeypatch.setattr(c, "checkout_id", lambda: "other")
    with pytest.raises(SystemExit):
        c.act(ns(), parser, claims)  # a foreign clone cannot keep the lease alive
    assert c.act(ns(task="a"), parser, claims) is True  # the coordinator renews by task ID from any clone
    with pytest.raises(SystemExit):
        c.act(ns(branch="nowhere"), parser, claims)
    del claims["a"]["checkout"]
    monkeypatch.setattr(c, "checkout_id", lambda: "me")
    with pytest.raises(SystemExit):
        c.act(ns(), parser, claims)  # an unstarted claim has no clone to heartbeat from


def test_notes_are_short_single_line_and_capped():
    cl = dict(branch="b", owner="x", paths=[])
    c.add_note(cl, "  tests\n pass  ", "Claude")
    assert cl["notes"][0]["text"] == "tests pass"
    for i in range(8):
        c.add_note(cl, f"n{i}", "Claude")
    assert len(cl["notes"]) == c.NOTES_KEPT and cl["notes"][-1]["text"] == "n7"
    for bad in ("", "x" * (c.NOTE_MAX + 1)):
        with pytest.raises(SystemExit):
            c.add_note(cl, bad, "Claude")


def test_handoff_offer_accept():
    import argparse
    claims = {}
    c.reserve(claims, "a", "work", "Codex", ["a"], 1, {})
    claims["a"]["checkout"] = "w"
    parser = argparse.ArgumentParser()
    ns = lambda action, **kw: argparse.Namespace(**{"action": action, "task": "a", "paths": [], "owner": None, "to": None, "branch": None, "hours": 4, **kw})
    assert c.act(ns("note", paths=["next:", "tests"], owner="Codex"), parser, claims)
    with pytest.raises(SystemExit):
        c.act(ns("handoff", owner="Claude", to="Claude"), parser, claims)  # only the current owner offers
    c.act(ns("handoff", owner="Codex", to="Claude"), parser, claims)
    assert c.describe(claims)[0]["handoff_to"] == "Claude"
    with pytest.raises(SystemExit):
        c.act(ns("accept", owner="Antigravity"), parser, claims)  # only the named owner accepts
    with pytest.raises(SystemExit):
        c.act(ns("accept", owner="Claude", branch="replaced"), parser, claims)  # the claim moved since it was reviewed
    c.act(ns("accept", owner="Claude"), parser, claims)
    assert claims["a"]["owner"] == "Claude" and "checkout" not in claims["a"] and "handoff" not in claims["a"]
    assert c.describe(claims)[0]["state"] == "reserved" and c.describe(claims)[0]["notes"] == ["next: tests"]


def test_shared_files_never_block_another_reservation_or_check():
    """help_snapshot, the contract tables and the generated CLI pages are touched by almost every CLI PR: a reservation of one does not stop another PR."""
    shared = ["crates/mzlab-cli/tests/data/help/help_snapshot.txt", "docs/manual/cli/ref-file.md", "docs/agenti/cli-agenti.md", "crates/mzlab-cli/src/contract_tests.rs"]
    claims = {}
    c.reserve(claims, "A", "a", "Codex", shared + ["src/a.rs"], 1, {})
    claims["A"]["checkout"] = "one"
    c.reserve(claims, "B", "b", "Claude", shared + ["src/b.rs"], 1, {7: {"docs/manual/cli/ref-file.md"}})
    claims["B"]["checkout"] = "two"
    c.check(claims, "b", shared + ["src/b.rs"], "two")
    # the exemption is only for the shared files: a private file, or a directory that holds only private ones, still blocks
    with pytest.raises(SystemExit):
        c.reserve(claims, "C", "c", "Claude", ["src/a.rs"], 1, {})
    with pytest.raises(SystemExit):
        c.reserve(claims, "D", "d", "Claude", ["src"], 1, {})
    # a reservation made only of shared files is never blocked, including a new family page
    c.reserve(claims, "E", "e", "Claude", ["docs/manual/cli/ref-trace.md", "docs/manual/cli/ref-new-family.md"], 1, {})


def test_the_wildcard_matches_only_files_of_the_manual_directory():
    import pr_queue
    assert pr_queue.shared("docs/manual/cli/ref-file.md") and pr_queue.shared("crates/mzlab-cli/src/contract_tests.rs")
    assert all(pr_queue.shared(f) for f in ("tools/tipi/pagina.json", "tools/tipi/moduli.json", "tools/tipi/worker.json", "crates/mzlab-core/src/lib.rs", "CHANGELOG.md", "docs/agenti/wasm-caps-log.md"))
    assert not pr_queue.shared("crates/mzlab-feat/src/lib.rs") and not pr_queue.shared("tools/tipi/base_errori.json")
    assert not pr_queue.shared("docs/manual/cli/ref-x/notes.md") and not pr_queue.shared("docs/manual/ref-file.md") and not pr_queue.shared("docs/manual/cli/glossary.md")


def test_the_local_preflight_guard_lets_a_shared_file_through_another_claim(tmp_path):
    import json, sqlite3, time
    import agent_checkpoint
    db = tmp_path / "claims.sqlite"
    con = sqlite3.connect(db)
    con.execute("CREATE TABLE claims (task TEXT, paths TEXT, expires REAL)")
    con.executemany("INSERT INTO claims VALUES (?, ?, ?)", [("A", json.dumps(["docs/manual/cli/ref-file.md", "src/a.rs"]), time.time() + 99), ("B", json.dumps(["docs/manual/cli/ref-file.md"]), time.time() + 99)])
    con.commit(); con.close()
    agent_checkpoint.guard(db, "B", ["docs/manual/cli/ref-file.md"])
    with pytest.raises(SystemExit):
        agent_checkpoint.guard(db, "B", ["src/a.rs"])
